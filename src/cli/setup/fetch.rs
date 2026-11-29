//! Fetching setup assets: HTTPS download and archive member extraction.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::Path;

use ureq::tls::{PemItem, RootCerts, TlsConfig};

use super::MAX_DOWNLOAD;
use crate::error::{Error, Result};

/// Chooses the TLS trust anchors for downloads.
///
/// Without `SSL_CERT_FILE`, the OS trust store is used through the platform verifier. When
/// `SSL_CERT_FILE` is set, its PEM bundle replaces the OS roots, matching OpenSSL/curl and
/// `rustls-native-certs` semantics: ureq accepts either a verifier or a root list, not both.
///
/// # Arguments
/// * `cert_file` - Value of `SSL_CERT_FILE`, if set.
///
/// # Returns
/// The root certificates to configure.
///
/// # Errors
/// * [`Error::Io`] - The bundle is unreadable, malformed, or holds no certificate.
pub(super) fn root_certs(cert_file: Option<&OsStr>) -> Result<RootCerts> {
    let Some(path) = cert_file else {
        return Ok(RootCerts::PlatformVerifier);
    };
    let label = Path::new(path).display();
    let pem = std::fs::read(path)
        .map_err(|e| io::Error::new(e.kind(), format!("SSL_CERT_FILE {label}: {e}")))?;
    let mut certs = Vec::new();
    for item in ureq::tls::parse_pem(&pem) {
        match item {
            Ok(PemItem::Certificate(c)) => certs.push(c),
            Ok(_) => {}
            Err(e) => return Err(io::Error::other(format!("SSL_CERT_FILE {label}: {e}")).into()),
        }
    }
    if certs.is_empty() {
        return Err(io::Error::other(format!("SSL_CERT_FILE {label}: no certificates")).into());
    }
    Ok(RootCerts::new_with_certs(&certs))
}

/// Downloads `url` fully into memory over HTTPS, refusing bodies over [`MAX_DOWNLOAD`] bytes.
///
/// # Arguments
/// * `url` - Pinned asset or archive URL.
///
/// # Returns
/// The response body bytes.
///
/// # Errors
/// * [`Error::Io`] - `SSL_CERT_FILE` is unusable (see [`root_certs`]), the request failed,
///   returned an error status, or the body exceeded the limit; the message is prefixed with
///   `url`.
pub(super) fn download(url: &str) -> Result<Vec<u8>> {
    let roots = root_certs(std::env::var_os("SSL_CERT_FILE").as_deref())?;
    let agent = ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().root_certs(roots).build())
        .build()
        .new_agent();
    agent
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(MAX_DOWNLOAD).read_to_vec())
        .map_err(|e| io::Error::other(format!("{url}: {e}")).into())
}

/// Pulls one member file out of a downloaded archive held in memory: a gzipped tar when `url`
/// ends in `.tgz`, otherwise a zip (also used for `.whl` wheels).
///
/// # Arguments
/// * `url` - The archive's URL; selects the format and labels errors.
/// * `archive` - The archive bytes.
/// * `member` - Exact path of the wanted file inside the archive.
///
/// # Returns
/// The member's uncompressed bytes.
///
/// # Errors
/// * [`Error::Io`] - The archive is corrupt or unreadable.
/// * [`Error::InvalidInput`] - No entry named `member` exists.
pub(super) fn extract(url: &str, archive: &[u8], member: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    if url.ends_with(".tgz") {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
        for entry in tar.entries()? {
            let mut entry = entry?;
            if entry.path()?.as_ref() == Path::new(member) {
                entry.read_to_end(&mut out)?;
                return Ok(out);
            }
        }
    } else {
        let mut zip = zip::ZipArchive::new(io::Cursor::new(archive)).map_err(io::Error::other)?;
        if let Ok(mut file) = zip.by_name(member) {
            file.read_to_end(&mut out)?;
            return Ok(out);
        }
    }
    Err(Error::InvalidInput(format!("{member} not found in {url}")))
}
