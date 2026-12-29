//! How the terms of a dictionary are related.
//!
//! A `see`, a `lemma` and a form each relate two terms. This module names
//! those relationships and finds the ones connected to a term. How they are
//! stored is in [`crate::archive`].

use crate::{schema::FormKind, Result};

// Compiled dictionaries used to be defined here, and are still exported from
// here so that existing imports keep working.
pub use crate::archive::{ArchivedCompiled, ArchivedDictionary, Compiled, CompiledResolver};

#[derive(Clone, Debug)]
pub struct TermRelationship<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub relation: Relation,
}

/// The kind of a link between two terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    Redirect,
    Lemma,
    Form {
        kind: Option<FormKind>,
        tags: Vec<String>,
    },
}

impl ArchivedDictionary {
    /// Finds every relationship that is reachable from a term, in either
    /// direction. Returns `None` if the dictionary doesn't mention the term.
    ///
    /// Files don't store incoming links, so this reads the whole dictionary.
    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        let Some(start) = self.position_of(term) else {
            return Ok(None);
        };

        let mut groups = Groups::new(self.term_count());
        for entry in self.iter_entries() {
            for (link, _) in entry.links() {
                groups.join(entry.position(), entry.position_at(link)?);
            }
        }

        let group = groups.find(start);
        let mut relationships = Vec::new();
        for entry in self.iter_entries() {
            if groups.find(entry.position()) != group {
                continue;
            }
            for (link, kind) in entry.links() {
                relationships.push(TermRelationship {
                    source: entry.term,
                    target: entry.term_at(link)?,
                    relation: kind.relation()?,
                });
            }
        }

        Ok(Some(relationships))
    }
}

/// Connected groups of terms. Each term is known by its position, and each
/// group by the position of one of its terms.
struct Groups(Vec<usize>);

impl Groups {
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
