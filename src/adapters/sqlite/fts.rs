//! FTS5 keyword search.

use rusqlite::{Connection, params};

use super::storage;
use crate::domain::{NoteId, SearchFilter};
use crate::error::{Error, Result};

/// Runs a prebuilt FTS5 `query` over live (not soft-deleted) notes matching `filter`, ranked by
/// BM25. Only ids and scores are needed for ranking.
///
/// # Arguments
/// * `conn` - open database connection.
/// * `query` - prebuilt FTS5 match expression.
/// * `filter` - optional `updated_at` range (after inclusive, before exclusive).
/// * `limit` - maximum number of hits.
///
/// # Returns
/// `(note id, bm25 score)` pairs, best (lowest score) first.
///
/// # Errors
/// * [`Error::InvalidInput`] - `limit` exceeds `i64::MAX`.
/// * [`Error::Storage`] - the SQLite query fails, including FTS5 syntax errors in `query`.
pub fn search(conn: &Connection, query: &str, filter: &SearchFilter, limit: usize) -> Result<Vec<(NoteId, f64)>> {
    let sql_limit = i64::try_from(limit).map_err(|_| Error::InvalidInput("limit too large".into()))?;
    if limit > 0 && (filter.updated_after.is_some() || filter.updated_before.is_some()) {
        return search_dated(conn, query, filter, limit);
    }
    let mut stmt = conn
        .prepare_cached(
            "SELECT notes_fts.rowid, bm25(notes_fts) \
             FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid \
             WHERE notes_fts MATCH ?1 AND n.deleted_at IS NULL \
             AND (?2 IS NULL OR n.updated_at >= ?2) AND (?3 IS NULL OR n.updated_at < ?3) \
             ORDER BY rank LIMIT ?4",
        )
        .map_err(storage)?;
    stmt.query_map(params![query, filter.updated_after, filter.updated_before, sql_limit], |r| {
        Ok((NoteId(r.get(0)?), r.get(1)?))
    })
    .map_err(storage)?
    .collect::<rusqlite::Result<_>>()
    .map_err(storage)
}

fn search_dated(conn: &Connection, query: &str, filter: &SearchFilter, limit: usize) -> Result<Vec<(NoteId, f64)>> {
    let mut stmt = conn
        .prepare_cached(
            "SELECT notes_fts.rowid, bm25(notes_fts) \
             FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid \
             WHERE notes_fts MATCH ?1 AND n.deleted_at IS NULL \
             AND (?2 IS NULL OR n.updated_at >= ?2) AND (?3 IS NULL OR n.updated_at < ?3)",
        )
        .map_err(storage)?;
    let rows = stmt
        .query_map(params![query, filter.updated_after, filter.updated_before], |r| Ok((NoteId(r.get(0)?), r.get(1)?)))
        .map_err(storage)?;

    // FTS5's rank sorter breaks BM25 ties by ascending match rowid.
    let compare = |a: &(NoteId, f64), b: &(NoteId, f64)| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0));
    // ponytail: sorted insertion shifts up to limit hits, so revisit with a heap if depth grows.
    let mut hits = Vec::new();
    for hit in rows {
        let hit = hit.map_err(storage)?;
        if hits.len() == limit {
            if !compare(&hit, &hits[limit - 1]).is_lt() {
                continue;
            }
            hits.pop();
        }
        let index = hits.partition_point(|existing| compare(existing, &hit).is_lt());
        hits.insert(index, hit);
    }
    Ok(hits)
}
