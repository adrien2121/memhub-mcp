//! Deserialized argument shapes for the note tools; each field's doc becomes its JSON schema description.

use rmcp::schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct WriteArgs {
    /// Unique title (case-insensitive).
    pub(super) title: String,
    /// One self-contained fact including caveats, at most 150 Unicode characters. Split longer notes.
    #[schemars(length(max = 150))]
    pub(super) body: String,
    /// Replace the note that already has this title instead of failing.
    #[serde(default)]
    pub(super) overwrite: bool,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub(super) struct ReadArgs {
    /// Note id; give either `id` or `title`.
    pub(super) id: Option<i64>,
    /// Note title; give either `id` or `title`.
    pub(super) title: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub(super) struct Section {
    /// Heading text, without the leading `#`s.
    pub(super) heading: String,
    /// New content under that heading.
    pub(super) content: String,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct EditArgs {
    /// Note id.
    pub(super) id: i64,
    /// Version read last; a mismatch is a conflict.
    pub(super) expected_version: i64,
    /// Replace the whole body with one self-contained fact including caveats, at most 150 characters.
    #[schemars(length(max = 150))]
    pub(super) replace_body: Option<String>,
    /// Append text. The resulting body must fit 150 characters.
    pub(super) append: Option<String>,
    /// Replace the content under a Markdown heading. The resulting body must fit 150 characters.
    pub(super) replace_section: Option<Section>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub(super) struct IdArgs {
    /// Note id.
    pub(super) id: i64,
}
