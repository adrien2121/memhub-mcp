//! Single-sequence BGE graph. The offsets in the embedded graph are valid only for these weights.
use super::err;
use crate::error::Result;
use rten::{Model, ModelOptions, NodeId, RunOptions, ThreadPool, ValueView};
use std::{fs, path::Path, sync::Arc};
pub(crate) const SHA: &str = "6c9c6101a956d62dfb5e7190c538226c0c5bb9cb27b651234b6df063ee7dbfe4";

pub(super) struct Bge {
    model: Model,
    nodes: [NodeId; 4],
    options: RunOptions,
}

impl Bge {
    pub(super) fn load(onnx: &Path, threads: usize) -> Result<Self> {
        // RTen resolves external tensors beside the graph. Pin the file before verifying it.
        let temp = &mut tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temp.permissions(fs::Permissions::from_mode(0o700));
        }
        let dir = temp.tempdir().map_err(err)?;
        let weights = dir.path().join("weights.data");
        let source = onnx.canonicalize().map_err(err)?;
        if fs::hard_link(&source, &weights).is_err() {
            // The temporary directory may be on a different filesystem.
            fs::copy(&source, &weights).map_err(err)?;
        }
        if weights.is_symlink() || super::identity::sha256(&weights)? != SHA {
            return Err(err("BGE weights changed during load"));
        }
        let graph = dir.path().join("bge.onnx");
        let mut compressed = flate2::read::GzDecoder::new(&include_bytes!("bge.graph.gz")[..]);
        std::io::copy(&mut compressed, &mut fs::File::create(&graph).map_err(err)?).map_err(err)?;
        let mut opts = ModelOptions::with_ops(rten::op_registry!(
            Add,
            Cast,
            Concat,
            DequantizeLinear,
            Div,
            DynamicQuantizeLinear,
            Erf,
            Gather,
            MatMul,
            MatMulInteger,
            Mul,
            Pow,
            ReduceMean,
            Reshape,
            Shape,
            Slice,
            Softmax,
            Sqrt,
            Sub,
            Transpose,
            Unsqueeze
        ));
        // SAFETY: setup replaces weights by rename. Removing the temporary names leaves mappings valid.
        let model = unsafe { opts.prepack_weights(true).load_mmap(graph) }.map_err(err)?;
        let id = |name| model.node_id(name).map_err(err);
        let nodes = [id("input_ids")?, id("attention_mask")?, id("token_type_ids")?, id("last_hidden_state")?];
        let options =
            RunOptions::default().with_thread_pool(Some(Arc::new(ThreadPool::with_num_threads(threads.max(1)))));
        Ok(Self { model, nodes, options })
    }

    pub(super) fn embed(&self, tokens: &[u32]) -> Result<Vec<f32>> {
        let ids = tokens.iter().map(|&id| i32::try_from(id).map_err(err)).collect::<Result<Vec<_>>>()?;
        let n = ids.len();
        if !(1..=512).contains(&n) {
            return Err(err("BGE requires 1 to 512 tokens"));
        }
        let [input, mask, types, out] = self.nodes;
        let inputs = vec![
            (input, ValueView::from_shape([1, n], &ids).map_err(err)?.into()),
            (mask, ValueView::from_shape([1, n], &[1i32; 512][..n]).map_err(err)?.into()),
            (types, ValueView::from_shape([1, n], &[0i32; 512][..n]).map_err(err)?.into()),
        ];
        let [y] = self.model.run_n(inputs, [out], Some(self.options.clone())).map_err(err)?;
        let (shape, mut data) = y.into_shape_vec::<f32, 3>().map_err(err)?;
        if shape != [1, n, 384] {
            return Err(err("unexpected BGE output shape"));
        }
        data.truncate(384);
        Ok(data)
    }
}
