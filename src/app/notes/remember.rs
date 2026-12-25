//! `remember` on [`NoteService`]: versionless create-or-append, idempotent per request key.

use super::NoteService;
use crate::app::note_checks::{check_body, check_title};
use crate::domain::{NewNote, Note, Remember};
use crate::error::{Error, Result};

/// How often `remember` re-reads and retries when a concurrent write changed the note first.
const ATTEMPTS: usize = 5;

/// Joins an existing body and appended text with a newline, unless the body is empty or already
/// ends with one.
///
/// # Arguments
/// * `body` - Existing body.
/// * `text` - Text to append.
///
/// # Returns
/// The combined body.
fn appended(body: &str, text: &str) -> String {
    if body.is_empty() || body.ends_with('\n') { format!("{body}{text}") } else { format!("{body}\n{text}") }
}

impl NoteService {
    /// Saves `note.body` under `note.title` with no version: appends it on a new line to the live
    /// note with that title (adding `note.tags` to its tags), or creates the note. If another write
    /// changes the note in between, re-reads and retries. A `key` already used for a live note
    /// writes nothing and returns that note, so a retried call never appends twice.
    ///
    /// # Arguments
    /// * `key` - Client request key, unique per save and resent unchanged on retry.
    /// * `note` - Title, text to append and tags to add.
    ///
    /// # Returns
    /// The stored note.
    ///
    /// # Errors
    /// * [`Error::InvalidInput`] - The key or title is blank, or the title is over 200 characters.
    /// * [`Error::TooLarge`] - The resulting body exceeds the size limit.
    /// * [`Error::Embedder`] - Tokenising the body fails.
    /// * [`Error::Storage`] - The store fails, or the note kept changing for every attempt.
    pub fn remember(&self, key: &str, note: &NewNote) -> Result<Note> {
        if key.trim().is_empty() {
            return Err(Error::InvalidInput("request_key is empty".into()));
        }
        check_title(&note.title)?;
        for _ in 0..ATTEMPTS {
            let saved = match self.store.read_by_title(&note.title)? {
                None => {
                    check_body(&note.body)?;
                    self.store.remember(key, Remember::Create(note), &self.chunks(&note.body)?)
                }
                Some(cur) => {
                    let body = appended(&cur.body, &note.body);
                    check_body(&body)?;
                    let mut tags = cur.tags;
                    tags.extend(note.tags.iter().cloned());
                    tags.sort();
                    tags.dedup();
                    let write =
                        Remember::Append { id: cur.id, expected_version: cur.version, body: &body, tags: &tags };
                    self.store.remember(key, write, &self.chunks(&body)?)
                }
            };
            match saved {
                Err(Error::Conflict { .. } | Error::NotFound | Error::VersionMismatch { .. }) => {}
                other => {
                    self.embed_pending();
                    return other;
                }
            }
        }
        Err(Error::Storage(format!("note kept changing during {ATTEMPTS} attempts; retry")))
    }
}
