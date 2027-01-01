//! One-hop neighbour scores over wikilinks, restricted to a candidate set.

use rusqlite::{Connection, params};

use super::super::storage;
use crate::domain::NoteId;
use crate::error::Result;

const SQL: &str = "\
WITH cand(id) AS (SELECT value FROM json_each(?1)),
     seed(id) AS (SELECT value FROM json_each(?2)),
     edges(note_id, w) AS (
       SELECT n.id, 1.0
         FROM note_links l JOIN seed ON seed.id = l.note_id
         JOIN notes n ON n.title = l.target AND n.deleted_at IS NULL AND n.id <> l.note_id
         JOIN cand ON cand.id = n.id
       UNION ALL
       SELECT l.note_id, 1.0
         FROM note_links l JOIN cand ON cand.id = l.note_id
         JOIN notes n ON n.title = l.target AND n.deleted_at IS NULL AND n.id <> l.note_id
         JOIN seed ON seed.id = n.id)
SELECT note_id, sum(w) AS score FROM edges GROUP BY note_id ORDER BY score DESC, note_id";

/// Scores `candidates` by wikilinks to `seeds`.
///
/// # Arguments
/// * `conn` - the connection to query.
/// * `seeds` - Notes whose neighbourhood is scored.
/// * `candidates` - The only notes that may appear in the result.
///
/// # Returns
/// `(note, score)` for every candidate scoring above 0, best first, ties by ascending id.
///
/// # Errors
/// * [`Error::Storage`](crate::error::Error::Storage) - the SQLite query fails.
pub fn neighbour_scores(conn: &Connection, seeds: &[NoteId], candidates: &[NoteId]) -> Result<Vec<(NoteId, f64)>> {
    if seeds.is_empty() || candidates.is_empty() {
        return Ok(Vec::new());
    }
    let json = |ids: &[NoteId]| format!("[{}]", ids.iter().map(|n| n.0.to_string()).collect::<Vec<_>>().join(","));
    let mut stmt = conn.prepare_cached(SQL).map_err(storage)?;
    let rows = stmt
        .query_map(params![json(candidates), json(seeds)], |r| Ok((NoteId(r.get(0)?), r.get::<_, f64>(1)?)))
        .map_err(storage)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(storage)
}
