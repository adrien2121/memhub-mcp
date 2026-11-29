//! Tests for `SSL_CERT_FILE` handling in setup's download trust anchors.

use std::ffi::OsStr;
use std::path::PathBuf;

use ureq::tls::RootCerts;

use super::fetch::{download, root_certs};
use crate::error::{Error, Result};

/// A self-signed P-256 CA certificate (CN=t), valid until 2126.
const PEM: &str = "-----BEGIN CERTIFICATE-----
MIIBbjCCARWgAwIBAgIUQ06YQGpoiIfM58aBhHcg73DlvG8wCgYIKoZIzj0EAwIw
DDEKMAgGA1UEAwwBdDAgFw0yNjExMjkxODE2MTlaGA8yMTI2MTEwNTE4MTYxOVow
DDEKMAgGA1UEAwwBdDBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABMu2lp2mNlz9
50dHXEOdj0P2Eij0UiysJZdfn+3HLlBPWqRgtj+31L1v93yJ5QDrkzo8r2hIkAP7
1C+v72NsE/OjUzBRMB0GA1UdDgQWBBQHw5mrOD1Fku66x9GvuiZ3KztMuzAfBgNV
HSMEGDAWgBQHw5mrOD1Fku66x9GvuiZ3KztMuzAPBgNVHRMBAf8EBTADAQH/MAoG
CCqGSM49BAMCA0cAMEQCIE9LwRO9Z3eh7mcY21Kk9riSuqQxjTnCHRddP2hagRLC
AiBgkwcFVMycOnVXeut+j/xdoUoHAo3sfw51WjXysyIGig==
-----END CERTIFICATE-----
";

/// Writes `contents` to a process-unique temp file named after `tag`.
fn temp_file(tag: &str, contents: &str) -> Result<PathBuf> {
    let path = std::env::temp_dir().join(format!("memhub-fetch-{tag}-{}.pem", std::process::id()));
    std::fs::write(&path, contents)?;
    Ok(path)
}

/// Proves an unset `SSL_CERT_FILE` selects the OS trust store via the platform verifier.
#[test]
fn unset_uses_platform_verifier() -> Result<()> {
    assert!(matches!(root_certs(None)?, RootCerts::PlatformVerifier));
    Ok(())
}

/// Proves a PEM bundle in `SSL_CERT_FILE` becomes the exact trusted root set.
#[test]
fn pem_bundle_is_loaded() -> Result<()> {
    let path = temp_file("ok", PEM)?;
    let roots = root_certs(Some(path.as_os_str()));
    std::fs::remove_file(&path)?;
    assert!(matches!(roots?, RootCerts::Specific(c) if c.len() == 1));
    Ok(())
}

/// Proves a missing `SSL_CERT_FILE` path fails with an error naming the variable and path.
#[test]
fn missing_file_is_reported() {
    let res = root_certs(Some(OsStr::new("/nonexistent/memhub.pem")));
    assert!(
        matches!(&res, Err(Error::Io(e)) if e.to_string().contains("SSL_CERT_FILE /nonexistent/memhub.pem")),
        "{res:?}"
    );
}

/// Proves a file without any certificate is rejected rather than trusting nothing.
#[test]
fn empty_bundle_is_rejected() -> Result<()> {
    let path = temp_file("empty", "not a pem\n")?;
    let res = root_certs(Some(path.as_os_str()));
    std::fs::remove_file(&path)?;
    assert!(matches!(&res, Err(Error::Io(e)) if e.to_string().contains("no certificates")), "{res:?}");
    Ok(())
}

/// Proves `download` reads `SSL_CERT_FILE` from the environment and fails before any network
/// access. The parent re-runs this test in a child process with the variable set, avoiding
/// process-global `set_var`.
#[test]
fn download_reads_ssl_cert_file_env() -> Result<()> {
    if std::env::var_os("MEMHUB_FETCH_CHILD").is_some() {
        let res = download("https://example.invalid/");
        assert!(
            matches!(&res, Err(Error::Io(e)) if e.to_string().contains("SSL_CERT_FILE /nonexistent/memhub.pem")),
            "{res:?}"
        );
        return Ok(());
    }
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, m)| m);
    let status = std::process::Command::new(std::env::current_exe()?)
        .args([&format!("{module}::download_reads_ssl_cert_file_env"), "--exact"])
        .env("MEMHUB_FETCH_CHILD", "1")
        .env("SSL_CERT_FILE", "/nonexistent/memhub.pem")
        .status()?;
    assert!(status.success(), "child test failed: {status}");
    Ok(())
}
