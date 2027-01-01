"""Regenerate the embedded graph with Python + onnx from the pinned model.onnx."""
import gzip
import hashlib
from pathlib import Path
import sys
import onnx
from onnx import helper, external_data_helper as external

raw = Path(sys.argv[1]).read_bytes()
if hashlib.sha256(raw).hexdigest() != "6c9c6101a956d62dfb5e7190c538226c0c5bb9cb27b651234b6df063ee7dbfe4":
    raise ValueError("Expected pinned BGE-small INT8 model")
model = onnx.load_from_string(raw)
graph = model.graph
for tensor in graph.initializer:
    if tensor.data_type in (2, 3) and len(tensor.raw_data) >= 1024:
        offset = raw.index(tensor.raw_data)
        external.set_external_data(tensor, "weights.data", offset, len(tensor.raw_data))
        tensor.ClearField("raw_data")
for name, dims in (("heads", [0, 0, 12, 32]), ("merge", [0, 0, 384])):
    graph.initializer.append(helper.make_tensor(name, onnx.TensorProto.INT64, [len(dims)], dims))
for node in graph.node:
    if node.op_type == "Reshape" and "/attention/self/" in node.name:
        node.input[1] = "merge" if node.name.endswith("_3") else "heads"
used = {"last_hidden_state"}
kept = []
for node in reversed(graph.node):
    if used.intersection(node.output):
        used.update(node.input)
        kept.append(node)
del graph.node[:]
graph.node.extend(reversed(kept))
Path(__file__).with_name("bge.graph.gz").write_bytes(gzip.compress(model.SerializeToString(), mtime=0))
