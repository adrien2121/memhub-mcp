//! MCP note tools: remember, read, edit, delete.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};

mod args;

use args::{EditArgs, IdArgs, ReadArgs, RememberArgs};

use super::server::{MemoryServer, Receipt, failure};
use crate::domain::{EditOp, NewNote, NoteId};
use crate::error::Error;

#[tool_router(router = notes_router, vis = "pub(crate)")]
impl MemoryServer {
    /// `remember` tool: appends text to the note with the title, or creates it, with no version,
    /// on a blocking worker; a repeated request key writes nothing.
    ///
    /// # Arguments
    /// * `a` - Title, text, request key.
    ///
    /// # Returns
    /// A JSON [`Receipt`] (`id`, `version`, `updated_at`), or an `isError` result with the note
    /// service's error message (invalid input, body too large, storage failure).
    #[tool(
        description = "Save to memory: appends text on a new line to the note with this title, or creates the note. Keep each resulting note within 150 Unicode characters, including caveats. Returns {id, version, updated_at}."
    )]
    async fn remember(&self, Parameters(a): Parameters<RememberArgs>) -> CallToolResult {
        let notes = self.notes.clone();
        let note = NewNote { title: a.title, body: a.text };
        self.call(move || notes.remember(&a.request_key, &note).map(Receipt::from)).await
    }

    /// `read_note` tool: fetches one note by id or by title (case-insensitive).
    ///
    /// # Arguments
    /// * `a` - Exactly one of `id` or `title`.
    ///
    /// # Returns
    /// The full note as JSON, or an `isError` result if both or neither selector is given,
    /// the note does not exist, or the read fails.
    #[tool(description = "Read a note by id or by title. Returns body and version.")]
    async fn read_note(&self, Parameters(a): Parameters<ReadArgs>) -> CallToolResult {
        let notes = self.notes.clone();
        match (a.id, a.title) {
            (Some(id), None) => self.call(move || notes.read_id(NoteId(id))).await,
            (None, Some(title)) => self.call(move || notes.read_title(&title)).await,
            _ => failure(Error::InvalidInput("give exactly one of id or title".into()).to_string()),
        }
    }

    /// `edit_note` tool: applies one edit operation to a note, guarded by optimistic versioning.
    ///
    /// # Arguments
    /// * `a` - Note id, the version the client last read, and exactly one operation
    ///   (`replace_body`, `append` or `replace_section`).
    ///
    /// # Returns
    /// A JSON [`Receipt`] for the new version, or an `isError` result if not exactly one
    /// operation is given, the version does not match, the note or heading is missing, or the
    /// edit is invalid.
    #[tool(
        description = "Edit a note at expected_version with exactly one of replace_body, append or replace_section. Keep the resulting body within 150 Unicode characters, including caveats. Split longer material into separate notes. Returns {id, version, updated_at}."
    )]
    async fn edit_note(&self, Parameters(a): Parameters<EditArgs>) -> CallToolResult {
        let op = match (a.replace_body, a.append, a.replace_section) {
            (Some(body), None, None) => EditOp::ReplaceBody(body),
            (None, Some(text), None) => EditOp::Append(text),
            (None, None, Some(s)) => EditOp::ReplaceSection { heading: s.heading, content: s.content },
            _ => {
                let msg = "give exactly one of replace_body, append or replace_section";
                return failure(Error::InvalidInput(msg.into()).to_string());
            }
        };
        let notes = self.notes.clone();
        self.call(move || notes.edit(NoteId(a.id), a.expected_version, op).map(Receipt::from)).await
    }

    /// `delete_note` tool: permanently deletes a note and purges its text.
    ///
    /// # Arguments
    /// * `a` - Id of the note to delete.
    ///
    /// # Returns
    /// The JSON string `"deleted"`, or an `isError` result if the note does not exist or the
    /// delete fails.
    #[tool(description = "Delete a note permanently; its text is purged immediately.")]
    async fn delete_note(&self, Parameters(a): Parameters<IdArgs>) -> CallToolResult {
        let notes = self.notes.clone();
        self.call(move || notes.delete(NoteId(a.id)).map(|()| "deleted")).await
    }
}
