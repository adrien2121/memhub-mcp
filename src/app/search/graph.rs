//! Graph list for hybrid fusion: one-hop neighbours of the top fused notes, scored by the store.

use std::collections::BTreeSet;

use super::SearchService;
use crate::app::fuse::fuse;
use crate::domain::NoteId;
use crate::error::Result;

/// Notes taken from the top of the keyword+vector fusion as expansion seeds.
const SEEDS: usize = 10;

impl SearchService {
    /// Sets the weight of the graph list, 0.0..=1.0; 0 turns expansion off. The keyword and vector
    /// lists share the rest equally.
    ///
    /// # Arguments
    /// * `weight` - Graph weight from config.
    ///
    /// # Returns
    /// The service with the weight applied.
    pub fn with_graph_weight(mut self, weight: f64) -> Self {
        self.graph_weight = weight;
        self
    }

    /// Builds the graph list: fuses `kw` and `vec` equally, takes the top [`SEEDS`] as seeds, and asks
    /// the store for neighbour scores over the union of both lists. Only notes in that union are
    /// returned, so expansion re-ranks and never adds a note.
    ///
    /// # Arguments
    /// * `kw` - Keyword list, higher is better.
    /// * `vec` - Vector list, higher is better.
    ///
    /// # Returns
    /// `(note, score)` for candidates with a neighbour score above 0; empty when the weight is 0 or
    /// there is no seed.
    ///
    /// # Errors
    /// * [`Error::Storage`](crate::error::Error::Storage) - The store fails.
    pub(super) fn graph_list(&self, kw: &[(NoteId, f64)], vec: &[(NoteId, f64)]) -> Result<Vec<(NoteId, f64)>> {
        if self.graph_weight <= 0.0 {
            return Ok(Vec::new());
        }
        let seeds: Vec<NoteId> = fuse(&[(kw, 0.5), (vec, 0.5)]).into_iter().take(SEEDS).collect();
        if seeds.is_empty() {
            return Ok(Vec::new());
        }
        let candidates: BTreeSet<NoteId> = kw.iter().chain(vec).map(|&(n, _)| n).collect();
        let ids: Vec<NoteId> = candidates.iter().copied().collect();
        let scores = self.store.neighbour_scores(&seeds, &ids)?;
        Ok(scores.into_iter().filter(|(n, _)| candidates.contains(n)).collect())
    }
}
