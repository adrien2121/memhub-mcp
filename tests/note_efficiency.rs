//! Recovery, edit and overwrite contracts on a real database.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use memhub_mcp::app::notes::NoteService;
use memhub_mcp::domain::{EditOp, NewNote};
use memhub_mcp::ports::store::{EmbeddingQueue, NoteRecords, NoteStore};

fn note(title: &str, body: &str) -> NewNote {
    NewNote { title: title.into(), body: body.into() }
}

#[test]
fn overwrite_reindexes_only_changed_text_once() -> Result<(), Box<dyn std::error::Error>> {
    // Given an observer with the same firing condition as the FTS trigger.
    let store = common::store("fts_edits")?;
    let path = std::env::temp_dir().join(format!("memhub-mcp_fts_edits_{}/m.db", std::process::id()));
    let db = rusqlite::Connection::open(path)?;
    db.execute_batch(
        "CREATE TABLE updates (id INTEGER);
         CREATE TRIGGER count_updates AFTER UPDATE OF title, body ON notes BEGIN
             INSERT INTO updates VALUES (new.id);
         END;",
    )?;
    let first = store.create(&note("Title", "apple"), &[], false)?;
    // When title and body change independently, together, or neither.
    for (version, title, body, count) in
        [(2, "Title", "apple", 0), (3, "TITLE", "apple", 1), (4, "TITLE", "pear", 2), (5, "Title", "banana", 3)]
    {
        let edited = store.create(&note(title, body), &[], true)?;
        // Then only changes to indexed text fire the trigger, once per overwrite.
        assert_eq!(
            (edited.id, edited.version, edited.title.as_str(), edited.body.as_str()),
            (first.id, version, title, body)
        );
        if body == "apple" {
            assert_eq!(edited.updated_at, first.updated_at);
        }
        assert_eq!(db.query_row("SELECT count(*) FROM updates", [], |r| r.get::<_, i64>(0))?, count);
    }
    assert_eq!(
        db.query_row("SELECT rowid FROM notes_fts WHERE notes_fts MATCH 'banana'", [], |r| r.get::<_, i64>(0))?,
        first.id.0
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM notes_fts WHERE notes_fts MATCH 'apple OR pear'", [], |r| r
            .get::<_, i64>(0))?,
        0
    );
    Ok(())
}

#[test]
fn only_missing_nonblank_notes_are_recovered_in_id_order() -> memhub_mcp::error::Result<()> {
    // Given missing bodies interleaved with blank and already chunked notes.
    let store = common::store("missing_in_order")?;
    let first = store.create(&note("z", "\0text"), &[], false)?;
    for (i, body) in ["", "   ", "\u{2060}\u{feff}\0\t"].iter().enumerate() {
        store.create(&note(&i.to_string(), body), &[], false)?;
    }
    let svc = NoteService::new(Arc::clone(&store) as Arc<dyn NoteStore>, Some(common::embedder("m", 8).0), None);
    svc.write(note("complete", "already chunked"), false)?;
    let last = store.create(&note("a", "  x  "), &[], false)?;
    // When recovery scans live notes.
    let missing = store.chunkless_notes()?;
    // Then it returns just the two missing notes, including text after NUL.
    assert_eq!(missing, vec![first.id, last.id]);
    Ok(())
}

#[test]
fn unchanged_edits_advance_version_without_waking_drainer() -> memhub_mcp::error::Result<()> {
    // Given a stored section and a wake counter.
    let store = common::store("unchanged_wakes")?;
    let n = store.create(&note("a", "# A\ntext\n"), &[], false)?;
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let svc = NoteService::new(
        store,
        None,
        Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        })),
    );
    // When each edit preserves the same body.
    let mut version = n.version;
    for op in [
        EditOp::Append(String::new()),
        EditOp::ReplaceBody(n.body.clone()),
        EditOp::ReplaceSection { heading: "A".into(), content: "text\n".into() },
    ] {
        let edited = svc.edit(n.id, version, op)?;
        version += 1;
        assert_eq!((edited.version, edited.updated_at, &edited.body), (version, n.updated_at, &n.body));
    }
    // Then only a subsequent changed body triggers a wake.
    assert_eq!(wakes.load(Ordering::Relaxed), 0);
    svc.edit(n.id, version, EditOp::Append("tail".into()))?;
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    Ok(())
}
