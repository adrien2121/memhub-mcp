//! `remember` for [`FakeStore`]: create or append once per request key.

use super::FakeStore;
use crate::domain::{NewChunk, Note, Remember};
use crate::error::{Error, Result};
use crate::ports::store::NoteRecords;

impl FakeStore {
    /// Applies `write` via `create` / `edit` and records `key`; a key recorded for a note that
    /// still exists writes nothing and returns that note.
    ///
    /// # Arguments
    /// * `key` - Request key.
    /// * `write` - Create or append.
    /// * `chunks` - Chunks (ignored by the fake).
    ///
    /// # Returns
    /// The stored note.
    ///
    /// # Errors
    /// As `create` (without overwrite) or `edit`; [`Error::Storage`] if a mutex is poisoned.
    pub(super) fn remember_once(&self, key: &str, write: Remember<'_>, chunks: &[NewChunk]) -> Result<Note> {
        let mut keys = self.keys.lock().map_err(|e| Error::Storage(e.to_string()))?;
        if let Some(&(_, id)) = keys.iter().find(|(k, _)| k == key)
            && let Some(note) = self.read_by_id(id)?
        {
            return Ok(note);
        }
        let note = match write {
            Remember::Create(note) => self.create(note, chunks, false)?,
            Remember::Append { id, expected_version, body, tags } => self.edit(id, expected_version, body, tags, chunks)?,
        };
        keys.retain(|(k, _)| k != key);
        keys.push((key.to_owned(), note.id));
        Ok(note)
    }
}
