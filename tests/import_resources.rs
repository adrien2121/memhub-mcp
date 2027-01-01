//! Resource limits on synchronous CLI operations.

use memhub_mcp::adapters::markdown;
use std::process::Command;

#[cfg(unix)]
#[test]
fn wide_walk() -> std::io::Result<()> {
    // Given a process with fewer descriptors than sibling folders.
    if std::env::var_os("MEMHUB_TEST_LOW_FD").is_none() {
        let result = Command::new("sh")
            .args(["-c", r#"ulimit -n 32 && exec "$1" --exact wide_walk"#, "sh"])
            .arg(std::env::current_exe()?)
            .env("MEMHUB_TEST_LOW_FD", "1")
            .status()?;
        assert!(result.success());
        return Ok(());
    }
    let root = std::env::temp_dir().join(format!("memhub_walk_{}", std::process::id()));
    let mut expected = Vec::new();
    for i in 0..64 {
        let dir = root.join(format!("{i:02}"));
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("note.md");
        std::fs::write(&path, "body")?;
        expected.push(path);
    }

    // When walking the tree.
    let walk = markdown::walk(&root).map_err(std::io::Error::other)?;
    std::fs::remove_dir_all(root)?;

    // Then all siblings are visited in sorted output order.
    assert_eq!(walk.failed, 0);
    assert_eq!(walk.files, expected);
    Ok(())
}

#[test]
fn backup_needs_no_tokio_workers() -> Result<(), Box<dyn std::error::Error>> {
    // Given a database and a worker count Tokio would reject.
    let dir = std::env::temp_dir().join(format!("memhub_backup_{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let source = dir.join("source.db");
    rusqlite::Connection::open(&source)?.execute("CREATE TABLE notes(id INTEGER)", [])?;

    // When the synchronous backup runs.
    let output = Command::new(env!("CARGO_BIN_EXE_memhub-mcp"))
        .env("TOKIO_WORKER_THREADS", "0")
        .env("MEMHUB_MCP_DB_PATH", &source)
        .arg("backup")
        .arg(dir.join("copy.db"))
        .output()?;
    std::fs::remove_dir_all(dir)?;

    // Then runtime initialization cannot interfere with backup.
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    Ok(())
}

#[test]
fn markdown_read_uses_the_relative_path() -> Result<(), Box<dyn std::error::Error>> {
    // Given a relative path with a folder and a fallback title.
    let root = std::env::temp_dir().join(format!("memhub_read_{}", std::process::id()));
    let rel = std::path::Path::new("folder/note.md");
    std::fs::create_dir_all(root.join("folder"))?;
    std::fs::write(root.join(rel), "body")?;

    // When reading through the public API.
    let note = markdown::read(&root, rel)?;
    std::fs::remove_dir_all(root)?;

    // Then the path supplies the title.
    assert_eq!(note.title, "note");
    Ok(())
}
