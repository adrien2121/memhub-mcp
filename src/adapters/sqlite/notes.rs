//! Note rows: the `NoteStore` CRUD half.

use rusqlite::{Connection, OptionalExtension, Row};

pub use super::note_edit::edit;
use super::storage;
use crate::domain::{Note, NoteId};
use crate::error::Result;

mod write;

pub use write::{create, delete, remember};

/// Columns selected by [`from_row`].
pub(crate) const COLUMNS: &str = "id, title, body, created_at, updated_at, version";

/// Builds a note from a row selected with [`COLUMNS`].
///
/// # Arguments
/// * `r` - a result row whose columns are exactly [`COLUMNS`], in order.
///
/// # Returns
/// The note.
///
/// # Errors
/// Any [`rusqlite::Error`] from reading or converting a column.
pub(crate) fn from_row(r: &Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: NoteId(r.get(0)?),
        title: r.get(1)?,
        body: r.get(2)?,
        created_at: r.get(3)?,
        updated_at: r.get(4)?,
        version: r.get(5)?,
    })
}

/// Reads the live (not soft-deleted) note matching a one-parameter SQL condition.
///
/// # Arguments
/// * `conn` - open database connection.
/// * `filter` - trusted SQL condition using `?1`, e.g. `id = ?1` or `title = ?1`.
/// * `key` - value bound to `?1`.
///
/// # Returns
/// The note, or `None` if no live note matches.
///
/// # Errors
/// * [`crate::error::Error::Storage`] - a SQLite query fails.
fn load_where(conn: &Connection, filter: &str, key: &dyn rusqlite::ToSql) -> Result<Option<Note>> {
    let sql = format!("SELECT {COLUMNS} FROM notes WHERE {filter} AND deleted_at IS NULL");
    conn.prepare_cached(&sql).and_then(|mut s| s.query_row([key], from_row).optional()).map_err(storage)
}

/// Reads a live note by id.
///
/// # Arguments
/// * `conn` - open database connection.
/// * `id` - the note id.
///
/// # Returns
/// The note, or `None` if it does not exist or is soft-deleted.
///
/// # Errors
/// * [`crate::error::Error::Storage`] - a SQLite query fails.
pub fn by_id(conn: &Connection, id: NoteId) -> Result<Option<Note>> {
    load_where(conn, "id = ?1", &id.0)
}

/// Reads a live note by title, case-insensitively (the `title` column is `COLLATE NOCASE`).
///
/// # Arguments
/// * `conn` - open database connection.
/// * `title` - the title to look up.
///
/// # Returns
/// The note, or `None` if no live note has this title.
///
/// # Errors
/// * [`crate::error::Error::Storage`] - a SQLite query fails.
pub fn by_title(conn: &Connection, title: &str) -> Result<Option<Note>> {
    load_where(conn, "title = ?1", &title)
}
