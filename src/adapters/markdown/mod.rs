//! Reads basic-memory Markdown files: YAML-ish frontmatter plus a verbatim body.

mod parse;

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::domain::NewNote;
use crate::error::{Error, Result};

pub use parse::parse;

/// Byte budget before removing frontmatter and validating the body.
const MAX_FILE_BYTES: usize = 1_048_576;

/// Result of [`walk`].
pub struct Walk {
    /// Markdown files found (prefixed with `root`), sorted lexicographically.
    pub files: Vec<PathBuf>,
    /// Subdirectories or entries that couldn't be read; each was logged on stderr and skipped.
    pub failed: usize,
}

/// Lists every `.md` file under `root` recursively, skipping any file or directory whose name
/// starts with `.` and never following symlinked directories (so link loops can't recurse);
/// used by the `import` CLI subcommand (bulk-loads basic-memory Markdown notes into the
/// database) to find the files to read.
///
/// # Arguments
/// * `root` - Directory to scan.
///
/// # Returns
/// The files found and how many unreadable subdirectories or entries were skipped.
///
/// # Errors
/// * [`Error::Io`] - `root` itself can't be read.
pub fn walk(root: &Path) -> Result<Walk> {
    let mut walk = Walk { files: Vec::new(), failed: 0 };
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if dir == root => return Err(e.into()),
            Err(e) => {
                eprintln!("failed {}: {e}", dir.display());
                walk.failed += 1;
                continue;
            }
        };
        for entry in entries {
            let (path, kind) = match entry.and_then(|e| e.file_type().map(|t| (e.path(), t))) {
                Ok(entry) => entry,
                Err(e) => {
                    eprintln!("failed {}: {e}", dir.display());
                    walk.failed += 1;
                    continue;
                }
            };
            let hidden = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'));
            if hidden {
                continue;
            }
            if kind.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                walk.files.push(path);
            }
        }
    }
    walk.files.sort();
    Ok(walk)
}

/// Reads the file at `root/rel` and parses it with [`parse`], reading at most [`MAX_FILE_BYTES`] + 1
/// bytes so an oversized file is detected without loading it whole.
///
/// # Arguments
/// * `root` - Import root directory.
/// * `rel` - File path relative to `root`.
///
/// # Returns
/// The parsed note.
///
/// # Errors
/// * [`Error::FileTooLarge`] - The file exceeds [`MAX_FILE_BYTES`] bytes; carries its size from metadata
///   (or the bytes read if metadata fails).
/// * [`Error::Io`] - The file can't be opened or read, or isn't valid UTF-8 (kind `InvalidData`).
pub fn read(root: &Path, rel: &Path) -> Result<NewNote> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(root.join(rel))?;
    file.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_FILE_BYTES {
        let len =
            std::fs::metadata(root.join(rel)).map_or(bytes.len(), |m| usize::try_from(m.len()).unwrap_or(usize::MAX));
        return Err(Error::FileTooLarge(len));
    }
    let text = String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let stem = rel.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(parse(&text, &stem))
}
