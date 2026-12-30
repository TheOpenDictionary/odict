//! How the terms of a dictionary are related.
//!
//! A `see`, a `lemma` and a form each relate two terms. This module names
//! those relationships and finds the ones connected to a term. How they are
//! stored is in [`crate::archive`].

use crate::{
    archive::{deserialize_archived, StoredLink},
    schema::FormKind,
    Result,
};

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
        let Some(entries) = self.connected_entries(term)? else {
            return Ok(None);
        };

        let mut relationships = Vec::new();
        for entry in entries {
            for (link, kind) in entry.links() {
                relationships.push(TermRelationship {
                    source: entry.term,
                    target: entry.term_at(link)?,
                    relation: Relation::of(&kind)?,
                });
            }
        }

        Ok(Some(relationships))
    }
}

impl Relation {
    /// The kind of a link in a compiled entry.
    fn of(link: &StoredLink<'_>) -> Result<Self> {
        Ok(match link {
            StoredLink::Redirect => Self::Redirect,
            StoredLink::Lemma => Self::Lemma,
            StoredLink::Form(form) => Self::Form {
                kind: form
                    .kind
                    .as_ref()
                    .map(deserialize_archived::<FormKind>)
                    .transpose()?,
                tags: form.tags.iter().map(|tag| tag.to_string()).collect(),
            },
        })
    }
}
