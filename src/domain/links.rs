//! Wikilink targets parsed from Markdown bodies.

use std::collections::HashSet;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

/// Lists the targets of `[[Target]]` and `[[Target|alias]]` wikilinks in `body`: the text before
/// any `#` fragment, trimmed; empty targets dropped; exact duplicates kept once. Links inside code
/// spans and code blocks are not links. Embeds (`![[file]]`) are ignored.
///
/// # Arguments
/// * `body` - Markdown text.
///
/// # Returns
/// The distinct targets in order of first appearance.
pub fn wikilink_targets(body: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for event in Parser::new_ext(body, Options::ENABLE_WIKILINKS) {
        if let Event::Start(Tag::Link { link_type: LinkType::WikiLink { .. }, dest_url, .. }) = event {
            let target = dest_url.split('#').next().unwrap_or_default().trim();
            if !target.is_empty() && seen.insert(target.to_owned()) {
                out.push(target.to_owned());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::wikilink_targets;

    #[test]
    fn wikilink_targets_preserve_case_and_first_occurrence() {
        // Given repeated targets with aliases, fragments and distinct casing.
        let body = "[[Beta|first]] [[Alpha]] [[Beta#section]] [[beta]] [[Alpha|last]]";
        // When extracting targets.
        let targets = wikilink_targets(body);
        // Then exact duplicates collapse in first-seen order.
        assert_eq!(targets, ["Beta", "Alpha", "beta"]);
    }
}
