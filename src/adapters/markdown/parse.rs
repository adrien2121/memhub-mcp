//! Frontmatter parsing for basic-memory Markdown notes.

use crate::domain::NewNote;

/// Removes frontmatter from the body and uses its title or the filename stem.
pub fn parse(text: &str, stem: &str) -> NewNote {
    let (front, body) = split(text);
    let mut title = None;
    for line in front.lines() {
        let Some((key, value)) = line.split_once(':') else { continue };
        let value = unquote(value);
        if key == "title" && !value.is_empty() {
            title = Some(value.to_string());
        }
    }
    NewNote { title: title.unwrap_or_else(|| stem.to_string()), body: body.to_string() }
}

/// Splits a file into frontmatter and body after dropping a leading UTF-8 BOM. Frontmatter
/// exists only when the text starts with a `---` line, has a closing `---` line (LF or CRLF
/// endings, trailing spaces allowed), and every non-blank line between them is a `key: value`
/// line or a `- item` list line; otherwise the leading `---` is a thematic break. Blank lines
/// after the closing line are dropped.
///
/// # Arguments
/// * `text` - Whole file contents.
///
/// # Returns
/// `(frontmatter, body)`; frontmatter is empty and body is all of `text` (without BOM) when
/// there is no valid frontmatter block.
fn split(text: &str) -> (&str, &str) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split_inclusive('\n');
    let Some(open) = lines.next().filter(|l| l.trim_end() == "---") else { return ("", text) };
    let rest = &text[open.len()..];
    let mut start = 0;
    for line in lines {
        if line.trim_end() == "---" {
            let front = rest[..start].trim_end_matches(['\r', '\n']);
            if !front.lines().all(is_front_line) {
                break;
            }
            return (front, rest[start + line.len()..].trim_start_matches(['\r', '\n']));
        }
        start += line.len();
    }
    ("", text)
}

/// Tells whether `line` can belong to a frontmatter block: blank, a `- item` list line, or
/// `key: value` with a non-blank key.
///
/// # Arguments
/// * `line` - One frontmatter line without its line ending.
///
/// # Returns
/// `true` when the line fits the frontmatter grammar.
fn is_front_line(line: &str) -> bool {
    let line = line.trim_end();
    let item = line.trim_start();
    if line.is_empty() || item.starts_with("- ") {
        return true;
    }
    line.split_once(':').is_some_and(|(key, _)| !key.trim().is_empty())
}

/// Trims whitespace and removes one pair of matching surrounding double or single quotes.
///
/// # Arguments
/// * `s` - Raw frontmatter value.
///
/// # Returns
/// The trimmed value without its enclosing quotes, borrowed from `s`.
fn unquote(s: &str) -> &str {
    let s = s.trim();
    for q in ['"', '\''] {
        if let Some(inner) = s.strip_prefix(q).and_then(|s| s.strip_suffix(q)) {
            return inner;
        }
    }
    s
}
