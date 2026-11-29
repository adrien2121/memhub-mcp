//! Pinned download URLs and SHA-256 hashes for `setup`.

/// Where a pinned file comes from and how to check it.
pub(super) struct Asset {
    /// Download URL, pinned to a fixed revision or release.
    pub url: &'static str,
    /// For a `.tgz`/`.zip`/`.whl`: SHA-256 of the download and the path inside it.
    pub archive: Option<(&'static str, &'static str)>,
    /// SHA-256 of the installed file.
    pub sha256: &'static str,
}

/// bge-small-en-v1.5 file URL at the revision recorded in the default `model_id`.
macro_rules! hf {
    ($file:literal) => {
        concat!(
            "https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/ea104dacec62c0de699686887e3f920caeb4f3e3/",
            $file
        )
    };
}

pub(super) const MODEL: Asset = Asset {
    url: hf!("onnx/model_quantized.onnx"),
    archive: None,
    sha256: "6c9c6101a956d62dfb5e7190c538226c0c5bb9cb27b651234b6df063ee7dbfe4",
};

pub(super) const TOKENIZER: Asset = Asset {
    url: hf!("tokenizer.json"),
    archive: None,
    sha256: "d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66",
};

/// onnxruntime 1.31.0 for this platform (the official PyPI wheel's library, without the GitHub
/// build's debug symbols); `None` where no official build exists (e.g. macOS x86_64).
pub(super) const ORT: Option<Asset> = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some(Asset {
        url: "https://files.pythonhosted.org/packages/e0/2b/117f94d73a3bac4276c285c47e384e1b3ea67b191aa4c7592df9d3f4a136/onnxruntime-1.31.0-cp313-cp313-macosx_14_0_arm64.whl",
        archive: Some((
            "0ba02a44acb6203040354d9a1f160e3f37a43feac7bb05caa3e0ea545efed505",
            "onnxruntime/capi/libonnxruntime.1.31.0.dylib",
        )),
        sha256: "9d2945b4de2ca594608f33b99498c8a81e6696e75da7ae9c67bc9ad3cc36c0d6",
    })
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some(Asset {
        url: "https://files.pythonhosted.org/packages/0d/ac/67ebbaab4b3083f2a6b27ee6c4aa400c7f8d6c72b5499aac7e4cd6ba74f5/onnxruntime-1.31.0-cp313-cp313-manylinux_2_28_x86_64.whl",
        archive: Some((
            "37fd78cee5160c7a43a1730ccb3682ffd880af9c9e80385d625c0c2f8b125809",
            "onnxruntime/capi/libonnxruntime.so.1.31.0",
        )),
        sha256: "21901b1b02233484b80888c16f4f5473742f796bf5528d5d0c4073dbe9802001",
    })
} else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
    Some(Asset {
        url: "https://files.pythonhosted.org/packages/8a/d0/3677fe93ec0fa3c637744aa4c3ae6ef89a93ee229cd3c5157820f267c7bd/onnxruntime-1.31.0-cp313-cp313-manylinux_2_28_aarch64.whl",
        archive: Some((
            "ad663106f6eeff3d454f24a786450459d07f30e74863851104fc1b8b3f368127",
            "onnxruntime/capi/libonnxruntime.so.1.31.0",
        )),
        sha256: "b79d2fcf36b8870f4b2da95784a6ad846c47f05511ffa7be409c79a44f9dc9a4",
    })
} else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    Some(Asset {
        url: "https://files.pythonhosted.org/packages/c4/86/05ed2056f43b27aaf12ebc592ebd9037a26bed315958cf882f43425fd469/onnxruntime-1.31.0-cp313-cp313-win_amd64.whl",
        archive: Some((
            "73e0165d58ece068c2a8a1c477c90b38e5a8adbbd399fdfdfd4bd79cbc28ff8d",
            "onnxruntime/capi/onnxruntime.dll",
        )),
        sha256: "417bed96648ef4c6b5b9df0f7518350c7315bfbda702bc29dcf6296061156c8c",
    })
} else {
    None
};
