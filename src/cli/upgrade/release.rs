//! Resolve one immutable release tag and verify the matching GitHub asset before execution.

use crate::cli::setup::download;
use crate::error::{Error, Result};
use semver::Version;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(serde::Deserialize)]
pub(super) struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
}

fn invalid() -> Error {
    Error::InvalidInput("invalid release version, missing asset or SHA-256 mismatch".into())
}

pub(super) fn latest() -> Result<Option<(Version, Release)>> {
    let data = download("https://api.github.com/repos/adrien2121/memhub-mcp/releases/latest")?;
    let release: Release = serde_json::from_slice(&data).map_err(|_| invalid())?;
    let version = Version::parse(release.tag_name.strip_prefix('v').ok_or_else(invalid)?).map_err(|_| invalid())?;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| invalid())?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err(invalid());
    }
    Ok((version > current).then_some((version, release)))
}

fn verify(bytes: &[u8], digest: Option<&str>) -> Result<()> {
    if Some(format!("sha256:{:x}", Sha256::digest(bytes)).as_str()) != digest {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn stage(dir: &Path, version: &Version, release: Release) -> Result<PathBuf> {
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        _ => return Err(Error::InvalidInput("no release for this platform".into())),
    };
    let stem = format!("memhub-mcp-{target}");
    let extension = if cfg!(windows) { "zip" } else { "tar.xz" };
    let name = format!("{stem}.{extension}");
    let asset = release.assets.iter().find(|a| a.name == name).ok_or_else(invalid)?;
    let url = format!("https://github.com/adrien2121/memhub-mcp/releases/download/v{version}/{name}");
    let data = download(&url)?;
    verify(&data, asset.digest.as_deref())?;
    let exe = dir.join(format!("memhub-mcp{}", std::env::consts::EXE_SUFFIX));
    #[cfg(windows)]
    std::fs::write(&exe, crate::cli::setup::extract(&url, &data, "memhub-mcp.exe")?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let archive = dir.join(name);
        std::fs::write(&archive, data)?;
        let status = Command::new("tar")
            .arg("-xJOf")
            .arg(archive)
            .arg(format!("{stem}/memhub-mcp"))
            .stdout(std::fs::File::create(&exe)?)
            .status()?;
        if !status.success() {
            return Err(Error::InvalidInput("cannot extract release with tar".into()));
        }
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700))?;
    }
    let out = Command::new(&exe).arg("--version").output()?;
    if !out.status.success() || String::from_utf8_lossy(&out.stdout).trim() != format!("memhub-mcp {version}") {
        return Err(invalid());
    }
    Ok(exe)
}

#[test]
fn rejects_missing_and_mismatched_digests() {
    assert!(verify(b"archive", None).is_err());
    assert!(verify(b"archive", Some("sha256:bad")).is_err());
    assert!(verify(b"archive", Some(&format!("sha256:{:x}", Sha256::digest(b"archive")))).is_ok());
}
