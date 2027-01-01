//! Neighbour scoring and three-list fusion on an in-memory database.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rusqlite::Connection;

use super::neighbour_scores;
use crate::adapters::sqlite::{notes, schema};
use crate::app::fuse::fuse;
use crate::domain::{NewNote, NoteId};

/// Proves link edges weigh 1 per direction, the seed itself and
/// non-candidates are excluded, code-span and `#fragment|alias` forms parse as specified, and the
/// graph list flips the fused order of two near-tied notes.
#[test]
fn neighbours_rerank_candidates_only() {
    let mut conn = Connection::open_in_memory().unwrap();
    schema::migrate(&mut conn).unwrap();
    let note = |title: &str, body: &str| NewNote { title: title.into(), body: body.into() };
    for n in [
        note("A", "links [[B]]"),               // id 1, seed
        note("B", "[[A]] and `[[C]]` in code"), // id 2
        note("C", "[[A#Section|alias]]"),       // id 3
        note("D", "[[A]]"),                     // id 4
        note("E", "[[A]]"),                     // id 5, not a candidate
    ] {
        notes::create(&conn, &n, &[], false).unwrap();
    }
    let candidates = [NoteId(1), NoteId(2), NoteId(3), NoteId(4)];
    let graph = neighbour_scores(&conn, &[NoteId(1)], &candidates).unwrap();
    assert_eq!(graph, [(NoteId(2), 2.0), (NoteId(3), 1.0), (NoteId(4), 1.0)]);
    // Keyword and vector lists rank 4 > 3 > 2 > 1 with 3 and 2 near-tied; the graph list lifts 2 above 3.
    let kw = [(NoteId(4), 3.0), (NoteId(3), 1.2), (NoteId(2), 1.0), (NoteId(1), 0.5)];
    let vec = [(NoteId(4), 0.9), (NoteId(3), 0.7), (NoteId(2), 0.68), (NoteId(1), 0.6)];
    let ids = |v: &[i64]| v.iter().map(|&i| NoteId(i)).collect::<Vec<_>>();
    assert_eq!(fuse(&[(&kw[..], 0.5), (&vec[..], 0.5)]), ids(&[4, 3, 2, 1]));
    assert_eq!(fuse(&[(&kw[..], 0.4), (&vec[..], 0.4), (&graph[..], 0.2)]), ids(&[4, 2, 3, 1]));
}
