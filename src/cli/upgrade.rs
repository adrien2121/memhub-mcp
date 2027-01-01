//! Deterministic, verified upgrades of standalone installations.
mod release;

use crate::{
    config::Config,
    daemon,
    error::{Error, Result},
    ipc,
    relay::spawn,
};
use std::{fs, io, path::Path, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

fn signal(config: &Config) -> std::path::PathBuf {
    config.lock_path().with_added_extension("upgrade")
}

// A crash releases the lock. An abandoned file alone never shuts down a daemon.
pub(crate) fn stopping(config: &Config) -> bool {
    fs::File::open(signal(config)).is_ok_and(|f| matches!(f.try_lock(), Err(fs::TryLockError::WouldBlock)))
}

async fn stop(config: &Config) -> Result<fs::File> {
    if let Some(parent) = config.db_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let request = fs::File::options().read(true).write(true).create(true).truncate(false).open(signal(config))?;
    request.try_lock().map_err(io::Error::from)?;
    // Wake the accept loop, then wait until the daemon finishes its WAL checkpoint.
    drop(ipc::connect(&config.socket_path).await);
    for _ in 0..200 {
        match daemon::lock(config) {
            Err(Error::Io(e)) if e.kind() == io::ErrorKind::ResourceBusy => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            result => return result,
        }
    }
    Err(Error::InvalidInput("database busy, stop older daemons or writing jobs before upgrading".into()))
}

async fn health(config: &Config, version: &str) -> Result<()> {
    let mut stream = spawn::wait_for_daemon(&config.socket_path, Duration::from_secs(20)).await?;
    stream.write_all(br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"upgrade","version":"1"}}}
"#).await?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).await?;
    let msg: serde_json::Value = serde_json::from_str(&line).map_err(io::Error::other)?;
    let info = &msg["result"]["serverInfo"];
    if info["name"] != "memhub-mcp" || info["version"] != version {
        return Err(Error::InvalidInput("unexpected daemon after upgrade".into()));
    }
    Ok(())
}

fn integrity(path: &Path) -> Result<i64> {
    let db = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| Error::Storage(e.to_string()))?;
    let status: String =
        db.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|e| Error::Storage(e.to_string()))?;
    if status != "ok" {
        return Err(Error::Storage(status));
    }
    db.query_row("SELECT count(*) FROM notes", [], |r| r.get(0)).map_err(|e| Error::Storage(e.to_string()))
}

fn with_backup(db: &Path, install: impl FnOnce() -> Result<()>) -> Result<()> {
    let parent = db.parent().ok_or_else(|| Error::InvalidInput("invalid database path".into()))?;
    let dir = tempfile::Builder::new().prefix("memhub-upgrade-").tempdir_in(parent)?;
    let backup = dir.path().join("backup.db");
    let before = if db.try_exists()? {
        super::backup::backup(db, &backup)?;
        integrity(&backup)?
    } else {
        0
    };
    let path = dir.keep();
    if backup.exists() {
        eprintln!("Recovery copy (removed on success): {}", backup.display());
    }
    install()?;
    if integrity(db)? < before {
        return Err(Error::Storage("note count decreased during upgrade".into()));
    }
    fs::remove_dir_all(path)?;
    Ok(())
}

/// Installs the newest stable release, skipping equal or older versions.
///
/// # Errors
/// Returns an error on download, verification, backup, installation or startup failure.
pub fn run(config: &Config) -> Result<()> {
    let Some((version, release)) = release::latest()? else {
        println!("Already up to date ({})", env!("CARGO_PKG_VERSION"));
        return Ok(());
    };
    let exe = std::env::current_exe()?;
    let dir = tempfile::tempdir_in(exe.parent().ok_or_else(|| io::Error::other("no install directory"))?)?;
    let staged = release::stage(dir.path(), &version, release)?;
    let runtime = tokio::runtime::Runtime::new()?;
    let lock = runtime.block_on(stop(config))?;
    with_backup(&config.db_path, || {
        self_replace::self_replace(staged)?;
        drop(lock);
        spawn::launch(&exe)?;
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(25), health(config, &version.to_string()))
                .await
                .map_err(io::Error::other)?
        })
    })?;
    println!("Upgraded memhub-mcp to {version}");
    Ok(())
}

#[test]
fn cleanup_requires_successful_health_and_integrity() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("test.db");
    rusqlite::Connection::open(&db)?.execute_batch("CREATE TABLE notes(body); INSERT INTO notes VALUES ('saved')")?;
    with_backup(&db, || Ok(()))?;
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    assert!(with_backup(&db, || Err(Error::Storage("startup failed".into()))).is_err());
    assert!(with_backup(&db, || Ok(fs::write(&db, b"broken")?)).is_err());
    let mut count = 0;
    for entry in fs::read_dir(dir.path())? {
        let path = entry?.path();
        if path.is_dir() {
            let copy = rusqlite::Connection::open(path.join("backup.db"))?;
            assert_eq!(copy.query_row("SELECT body FROM notes", [], |r| r.get::<_, String>(0))?, "saved");
            count += 1;
        }
    }
    assert_eq!(count, 2);
    Ok(())
}
