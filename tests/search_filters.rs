//! SQL-side filtering by update time.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;
use std::sync::Arc;

use memhub_mcp::adapters::sqlite::SqliteStore;
use memhub_mcp::app::search::SearchService;
use memhub_mcp::domain::{SearchFilter, SearchRequest};

/// Returns `m.db` inside a freshly recreated temp directory named after `name` and the process id.
///
/// Removes any previous directory of that name, then creates the new one on disk.
///
/// # Arguments
/// * `name` - test name used in the directory name.
///
/// # Returns
/// The path to `m.db` in that directory.
///
/// # Panics
/// Panics if the directory cannot be created.
fn db(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("memhub-mcp_filter_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("m.db")
}

/// Inserts `(title, body, updated_at)` rows directly into the database in one transaction. FTS triggers index them.
///
/// # Arguments
/// * `path` - database file to open and write to.
/// * `rows` - `(title, body, updated_at)` tuples; `updated_at` is stored as both `created_at` and `updated_at`.
///
/// # Panics
/// Panics on any SQLite error.
fn seed(path: &PathBuf, rows: &[(String, String, i64)]) {
    let mut conn = rusqlite::Connection::open(path).unwrap();
    let tx = conn.transaction().unwrap();
    for (title, body, at) in rows {
        tx.execute(
            "INSERT INTO notes(title, body, created_at, updated_at, version) VALUES (?1, ?2, ?3, ?3, 1)",
            rusqlite::params![title, body, at],
        )
        .unwrap();
    }
    tx.commit().unwrap();
}

/// Runs `query` through a keyword-only `SearchService` with `filter` and returns the matching note ids in rank order.
///
/// # Arguments
/// * `store` - store to search.
/// * `query` - search text.
/// * `filter` - search filter to apply.
///
/// # Returns
/// The note id values of the hits, capped at 10.
///
/// # Panics
/// Panics if the search fails.
fn search(store: Arc<SqliteStore>, query: &str, filter: SearchFilter) -> Vec<i64> {
    let req = SearchRequest { query: query.into(), limit: 10, filter };
    SearchService::new(store, None).search(&req).unwrap().hits.iter().map(|h| h.note_id.0).collect()
}

#[test]
fn date_below_top_500_is_found() {
    let path = db("deep");
    let store = Arc::new(SqliteStore::open_with_tokenizer(&path, "porter unicode61").unwrap());
    let mut rows: Vec<_> = (0..600).map(|i| (format!("n{i}"), "rust rust".to_owned(), 1)).collect();
    let filler = "padding words ".repeat(200);
    rows.push(("deep".into(), format!("rust {filler}"), 2));
    seed(&path, &rows);
    let unfiltered = search(store.clone(), "rust", SearchFilter::default());
    assert!(!unfiltered.contains(&601));
    let filter = SearchFilter { updated_after: Some(2), ..Default::default() };
    assert_eq!(search(store, "rust", filter), vec![601]);
}

/// Proves the update-time bounds. `updated_after: 200` includes the boundary (ids 2 and 3), `updated_before: 200` excludes it (id 1 only), and the window 150 to 250 returns id 2.
#[test]
fn date_filter_bounds() {
    let path = db("dates");
    let store = Arc::new(SqliteStore::open_with_tokenizer(&path, "porter unicode61").unwrap());
    let rows: Vec<_> = [100, 200, 300].iter().map(|&t| (format!("t{t}"), "rust".to_owned(), t)).collect();
    seed(&path, &rows);
    let sorted = |mut v: Vec<i64>| {
        v.sort_unstable();
        v
    };
    let after = SearchFilter { updated_after: Some(200), ..Default::default() };
    assert_eq!(sorted(search(store.clone(), "rust", after)), vec![2, 3]);
    let before = SearchFilter { updated_before: Some(200), ..Default::default() };
    assert_eq!(search(store.clone(), "rust", before), vec![1]);
    let window = SearchFilter { updated_after: Some(150), updated_before: Some(250) };
    assert_eq!(search(store, "rust", window), vec![2]);
}

#[test]
fn date_filtered_embeddings_skip_unrelated_chunks_and_preserve_ties() {
    // Given interleaved chunks, a tied pair, and a trap if an unrelated embedding is read.
    let path = db("vectors");
    let _store = SqliteStore::open_with_tokenizer(&path, "porter unicode61").unwrap();
    let rows = [100, 99, 102, 103, 104]
        .into_iter()
        .enumerate()
        .map(|(i, at)| (format!("n{i}"), String::new(), at))
        .collect::<Vec<_>>();
    seed(&path, &rows);
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(
        "UPDATE notes SET deleted_at = 105 WHERE id = 4;
         INSERT INTO chunks(note_id, seq, start, end, text, embedding) VALUES
         (1,0,0,1,'a',x'0000803f'), (2,0,0,1,'b',x'0000803f'), (3,0,0,1,'c',x'0000003f'),
         (1,1,1,2,'d',x'0000803f'), (4,0,0,1,'e',x'0000803f'), (5,0,0,1,'f',x'0000803f'),
         (3,1,1,2,'g',NULL);
         CREATE TEMP VIEW chunks AS SELECT id, note_id,
             CASE WHEN note_id = 2 THEN abs(-9223372036854775808) ELSE embedding END AS embedding
             FROM main.chunks;
         PRAGMA reverse_unordered_selects = ON;",
    )
    .unwrap();

    // When searching a half-open date window.
    let filter = SearchFilter { updated_after: Some(100), updated_before: Some(104) };
    let mut hits = Vec::new();
    memhub_mcp::adapters::sqlite::chunks::for_each_embedding(&conn, &filter, &mut |chunk, note, vector| {
        hits.push((note.0, chunk.0, vector.to_vec()));
    })
    .unwrap();

    // Then only live embedded matches survive, with the earliest tied chunk first per note.
    hits.sort_by_key(|hit| hit.0);
    assert_eq!(hits, [(1, 1, vec![1.0]), (1, 4, vec![1.0]), (3, 3, vec![0.5])]);
}
