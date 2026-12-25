//! Note creation (with optional overwrite by title), idempotent `remember` writes, and hard deletion.

use rusqlite::{Connection, OptionalExtension, params};

use super::super::{chunks, note_edit, now, storage};
use super::{by_id, by_title, set_tags};
use crate::domain::{ChunkId, NewChunk, NewNote, Note, NoteId, Remember};
use crate::error::{Error, Result};

/// Inserts a note with its tags and chunks, or, when `overwrite` is set and a live note with the
/// same title (case-insensitive) exists, rewrites that note in place: the title takes the new
/// casing, and the body, tags and chunks are replaced through the regular edit path (bumping its
/// version). Runs several statements; call inside a transaction so they commit atomically.
///
/// # Arguments
/// * `conn` - open database connection.
/// * `note` - title, body and tags to store.
/// * `chunks` - the body split into chunks, stored without embeddings.
/// * `overwrite` - replace a live note with the same title instead of failing.
///
/// # Returns
/// The stored note, and the ids of embedded chunks the overwrite deleted (empty for an insert).
///
/// # Errors
/// * [`Error::Conflict`] - a live note has this title and `overwrite` is false.
/// * [`Error::Storage`] - a SQLite statement fails.
pub fn create(conn: &Connection, note: &NewNote, chunks: &[NewChunk], overwrite: bool) -> Result<(Note, Vec<ChunkId>)> {
    if let Some(existing) = by_title(conn, &note.title)? {
        if !overwrite {
            return Err(Error::Conflict { existing_id: existing.id });
        }
        conn.execute("UPDATE notes SET title = ?2 WHERE id = ?1", params![existing.id.0, note.title])
            .map_err(storage)?;
        let version = existing.version;
        let existing = Note { title: note.title.clone(), ..existing };
        return note_edit::update(conn, existing, version, &note.body, &note.tags, chunks);
    }
    let t = now();
    conn.execute(
        "INSERT INTO notes(title, body, created_at, updated_at, version) VALUES (?1, ?2, ?3, ?3, 1)",
        params![note.title, note.body, t],
    )
    .map_err(storage)?;
    let id = NoteId(conn.last_insert_rowid());
    set_tags(conn, id, &note.tags)?;
    chunks::replace(conn, id, chunks)?;
    let mut tags = note.tags.clone();
    tags.sort();
    tags.dedup();
    let created = Note {
        id,
        title: note.title.clone(),
        body: note.body.clone(),
        tags,
        created_at: t,
        updated_at: t,
        version: 1,
    };
    Ok((created, Vec::new()))
}

/// Applies a `remember` write and records its request key, unless the key is already recorded:
/// then nothing is written and the note it points to is returned. Keys are deleted with their
/// note (foreign-key cascade). Call inside a transaction so the key check and the write are atomic.
///
/// # Arguments
/// * `conn` - the write transaction's connection.
/// * `key` - client request key.
/// * `write` - create the note, or store its appended body and merged tags.
/// * `chunks` - the resulting body's chunks.
///
/// # Returns
/// The stored note, and the ids of embedded chunks the append deleted.
///
/// # Errors
/// * [`Error::Conflict`] - creating, but a live note has this title.
/// * [`Error::NotFound`] - appending, but the note is gone.
/// * [`Error::VersionMismatch`] - appending, but the note changed.
/// * [`Error::Storage`] - a SQLite statement fails.
pub fn remember(conn: &Connection, key: &str, write: Remember<'_>, chunks: &[NewChunk]) -> Result<(Note, Vec<ChunkId>)> {
    let seen: Option<i64> = conn
        .query_row("SELECT note_id FROM request_keys WHERE key = ?1", [key], |r| r.get(0))
        .optional()
        .map_err(storage)?;
    if let Some(id) = seen {
        return Ok((by_id(conn, NoteId(id))?.ok_or(Error::NotFound)?, Vec::new()));
    }
    let out = match write {
        Remember::Create(note) => create(conn, note, chunks, false)?,
        Remember::Append { id, expected_version, body, tags } => {
            note_edit::edit(conn, id, expected_version, body, tags, chunks)?
        }
    };
    conn.execute("INSERT INTO request_keys(key, note_id) VALUES (?1, ?2)", params![key, out.0.id.0])
        .map_err(storage)?;
    Ok(out)
}

/// Deletes a live note row outright: the FTS trigger drops its index entry and foreign keys
/// cascade-delete its tags and chunks, so no text survives. Ids are `AUTOINCREMENT` and never reused.
///
/// # Arguments
/// * `conn` - open database connection.
/// * `id` - the note to delete.
///
/// # Errors
/// * [`Error::NotFound`] - no live note has this id.
/// * [`Error::Storage`] - the SQLite delete fails.
pub fn delete(conn: &Connection, id: NoteId) -> Result<()> {
    let n = conn.execute("DELETE FROM notes WHERE id = ?1 AND deleted_at IS NULL", [id.0]).map_err(storage)?;
    if n == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}
