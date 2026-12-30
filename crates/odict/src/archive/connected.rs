//! Finding the entries that are connected to a term.
//!
//! An entry only stores the links that go out from it. If `ran` links to
//! `run`, nothing in `run` says so. To follow links in both directions, the
//! whole dictionary is read once, and the two ends of every link are put in
//! the same group:
//!
//! ```text
//! ran → run        {ran, run}
//! run → running    {ran, run, running}
//! sprint → dash    {sprint, dash}
//! ```
//!
//! The entries connected to `run` are then the ones in its group. Only
//! [`ArchivedDictionary::connected_relationships`] uses this. Lookups don't.

use super::{
    entries::{invalid_link, EntryHandle},
    layout::ArchivedDictionary,
};
use crate::Result;

impl ArchivedDictionary {
    /// Every entry that is connected to a term through links, in either
    /// direction and over any number of steps. Returns `None` if the
    /// dictionary doesn't mention the term.
    ///
    /// Files don't store incoming links, so this reads the whole dictionary.
    pub(crate) fn connected_entries(&self, term: &str) -> Result<Option<Vec<EntryHandle<'_>>>> {
        let Some(start) = self.terms.position(term) else {
            return Ok(None);
        };

        let mut connected = ConnectedTerms::new(self.terms.len());
        for entry in self.iter_entries() {
            for (link, _) in entry.links() {
                let target = entry.position_at(link.distance());
                connected.join(entry.position, target.ok_or_else(invalid_link)?);
            }
        }

        let group = connected.find(start);
        let entries = self
            .iter_entries()
            .filter(|entry| connected.find(entry.position) == group)
            .collect();

        Ok(Some(entries))
    }
}

/// Which terms are connected, as groups. Each term is known by its position,
/// and each group by the position of one of its terms. This is a union-find:
/// it keeps one number per term, and no map of the links.
struct ConnectedTerms(Vec<usize>);

impl ConnectedTerms {
    fn new(terms: usize) -> Self {
        Self((0..terms).collect())
    }

    /// The position that identifies the group a term is in.
    fn find(&mut self, mut term: usize) -> usize {
        while self.0[term] != term {
            self.0[term] = self.0[self.0[term]];
            term = self.0[term];
        }
        term
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a] = b;
    }
}
