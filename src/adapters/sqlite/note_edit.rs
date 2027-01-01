//! Versioned note edits: body and the chunk rows they imply.

use rusqlite::{Connection, params};

use super::links;
use super::notes::by_id;
use super::{chunks, now, storage};
use crate::domain::{ChunkId, NewChunk, Note, NoteId};
use crate::error::{Error, Result};

/// Loads live note `id` and applies a versioned edit to it via `update`. Call it inside the
/// write transaction so the version check and the writes are atomic.
///
/// # Arguments
/// * `conn` - the write transaction's connection.
/// * `id` - the note to edit.
/// * `expected` - the version the caller last read.
/// * `body` - the new body.
/// * `chunks` - the new body's chunks; used only if the body changed.
///
/// # Returns
/// The edited note, and the ids of embedded chunks the edit deleted.
///
/// # Errors
/// * [`Error::NotFound`] - no live note has this id.
/// * [`Error::VersionMismatch`] - the stored version differs from `expected`.
/// * [`Error::InvalidInput`] - a chunk offset exceeds `i64::MAX`.
/// * [`Error::Storage`] - a SQLite statement fails.
pub fn edit(
    conn: &Connection,
    id: NoteId,
    expected: i64,
    body: &str,
    chunks: &[NewChunk],
) -> Result<(Note, Vec<ChunkId>)> {
    let current = by_id(conn, id)?.ok_or(Error::NotFound)?;
    update(conn, current, expected, None, body, chunks)
}

/// Applies a versioned edit to an already loaded `current` note and builds the result without
/// reading the row back. The version always goes up by one; if the body changed, chunks are
/// and wikilinks are replaced (unchanged texts keep their embeddings) and `updated_at` is set to now, while a
/// same-body edit keeps `updated_at`.
///
/// # Arguments
/// * `conn` - the write transaction's connection.
/// * `current` - the note as stored; consumed and returned updated.
/// * `title` - new title casing on overwrite, only when changed.
/// * `expected` - the version the caller last read.
/// * `body` - the new body.
/// * `chunks` - the new body's chunks; used only if the body changed.
///
/// # Returns
/// The edited note, and the ids of embedded chunks the edit deleted (empty if the body is unchanged).
///
/// # Errors
/// * [`Error::VersionMismatch`] - `current.version` differs from `expected`.
/// * [`Error::InvalidInput`] - a chunk offset exceeds `i64::MAX`.
/// * [`Error::Storage`] - a SQLite statement fails.
pub(crate) fn update(
    conn: &Connection,
    mut current: Note,
    expected: i64,
    title: Option<&str>,
    body: &str,
    chunks: &[NewChunk],
) -> Result<(Note, Vec<ChunkId>)> {
    if current.version != expected {
        return Err(Error::VersionMismatch { expected, actual: current.version });
    }
    let id = current.id;
    let mut gone = Vec::new();
    // SQLite fires UPDATE OF triggers even for identical values. Touch indexed columns only when changed.
    let changed_at = (current.body != body).then(now);
    match (title, changed_at) {
        (None, None) => conn.execute("UPDATE notes SET version = version + 1 WHERE id = ?1", [id.0]),
        (Some(name), None) => {
            conn.execute("UPDATE notes SET title = ?2, version = version + 1 WHERE id = ?1", params![id.0, name])
        }
        (None, Some(t)) => conn.execute(
            "UPDATE notes SET body = ?2, updated_at = ?3, version = version + 1 WHERE id = ?1",
            params![id.0, body, t],
        ),
        (Some(name), Some(t)) => conn.execute(
            "UPDATE notes SET title = ?2, body = ?3, updated_at = ?4, version = version + 1 WHERE id = ?1",
            params![id.0, name, body, t],
        ),
    }
    .map_err(storage)?;
    if let Some(name) = title {
        name.clone_into(&mut current.title);
    }
    if let Some(t) = changed_at {
        gone = chunks::replace(conn, id, chunks)?;
        links::set_links(conn, id, body)?;
        body.clone_into(&mut current.body);
        current.updated_at = t;
    }
    current.version += 1;
    Ok((current, gone))
}
