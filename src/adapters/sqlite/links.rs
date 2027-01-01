//! Wikilink rows (`note_links`): derived from bodies on every write, backfilled by schema migration 5.

mod neighbours;
#[cfg(test)]
mod tests;

pub use neighbours::neighbour_scores;

use rusqlite::{Connection, params};

use super::storage;
use crate::domain::{NoteId, wikilink_targets};
use crate::error::Result;

/// Replaces the wikilink targets of note `id` with those parsed from `body`. Call inside the
/// write transaction.
///
/// # Arguments
/// * `conn` - the write transaction's connection.
/// * `id` - the note whose links are replaced.
/// * `body` - the note's current body.
///
/// # Errors
/// * [`crate::error::Error::Storage`] - a SQLite statement fails.
pub(crate) fn set_links(conn: &Connection, id: NoteId, body: &str) -> Result<()> {
    conn.execute("DELETE FROM note_links WHERE note_id = ?1", [id.0]).map_err(storage)?;
    insert(conn, id, &wikilink_targets(body)).map_err(storage)
}

/// Inserts `targets` as wikilink rows for `id`, ignoring exact duplicates.
///
/// # Arguments
/// * `conn` - the connection.
/// * `id` - the note the links belong to.
/// * `targets` - the wikilink targets.
///
/// # Errors
/// Any `rusqlite` error from the insert.
fn insert(conn: &Connection, id: NoteId, targets: &[String]) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare_cached("INSERT OR IGNORE INTO note_links(note_id, target) VALUES (?1, ?2)")?;
    for t in targets {
        stmt.execute(params![id.0, t])?;
    }
    Ok(())
}

/// Schema migration that adds `note_links` (fifth entry of the migration list, schema version 5)
/// and backfills it from every note body. Runs inside the migration transaction.
///
/// # Arguments
/// * `conn` - the connection being migrated.
///
/// # Errors
/// Any `rusqlite` error from the DDL, the read or an insert.
pub(super) fn add_note_links(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE note_links(note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE, target TEXT NOT NULL COLLATE NOCASE, PRIMARY KEY(note_id, target)) WITHOUT ROWID; CREATE INDEX note_links_target ON note_links(target, note_id);",
    )?;
    let mut read = conn.prepare("SELECT id, body FROM notes")?;
    let mut rows = read.query([])?;
    while let Some(r) = rows.next()? {
        let (id, body): (i64, String) = (r.get(0)?, r.get(1)?);
        insert(conn, NoteId(id), &wikilink_targets(&body))?;
    }
    Ok(())
}
