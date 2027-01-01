//! Live index candidate order and snapshot tests.

use super::*;

#[test]
fn live_candidates_share_a_snapshot() -> std::result::Result<(), Box<dyn std::error::Error>> {
    // Given duplicate, missing, deleted, and unembedded candidate IDs.
    let conn = Connection::open_in_memory()?;
    conn.execute_batch(
        "CREATE TABLE notes(id INTEGER PRIMARY KEY, deleted_at INTEGER);
        CREATE TABLE chunks(id INTEGER PRIMARY KEY, note_id INTEGER, embedding BLOB);
        INSERT INTO notes VALUES(1, NULL), (2, 42);
        INSERT INTO chunks VALUES(1, 1, X'0000803F'), (2, 2, X'0000803F'), (3, 1, NULL), (4, 1, X'00000040');",
    )?;
    let ids = [4, 2, 3, 99, 1, 4].map(ChunkId);
    let mut got = Vec::new();
    // When a row changes after the first visit.
    let mut changed = Ok(0);
    visit_live(&conn, &ids, &mut |id, note, v| {
        got.push((id.0, note.0, v[0]));
        if got.len() == 1 {
            changed = conn.execute("DELETE FROM chunks WHERE id = 1", []);
        }
    })?;
    // Then all live candidates reflect one ordered batch, including repeated IDs.
    assert_eq!(changed?, 1);
    assert_eq!(got, [(4, 1, 2.0), (1, 1, 1.0), (4, 1, 2.0)]);
    Ok(())
}
