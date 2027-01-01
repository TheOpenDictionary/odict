//! How the terms of a dictionary are related.
//!
//! A `see`, a `lemma` and a form each relate two terms. This module names
//! those relationships ([`Relation`], [`TermRelationship`]) and finds the ones
//! connected to a term ([`ArchivedDictionary::connected_relationships`]),
//! which is what `odict graph` prints.
//!
//! No graph is stored anywhere. An entry only stores the links that go out
//! from it: if `ran` links to `run`, nothing in `run` says so. To follow
//! links in both directions, the whole dictionary is read once, and the two
//! ends of every link are put in the same group:
//!
//! ```text
//! ran → run        {ran, run}
//! run → running    {ran, run, running}
//! sprint → dash    {sprint, dash}
//! ```
//!
//! The relationships connected to `run` are then the links of every entry in
//! its group. Lookups don't use any of this.

use crate::{
    archive::{deserialize_archived, invalid_link, ArchivedDictionary, EntryHandle},
    schema::{ArchivedEntryRef, ArchivedForm, FormKind},
    Result,
};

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
    /// direction and over any number of steps. Returns `None` if the
    /// dictionary doesn't mention the term.
    ///
    /// Files don't store incoming links, so this reads the whole dictionary.
    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        let Some(start) = self.terms.get_position(term) else {
            return Ok(None);
        };

        // Group the terms that links connect
        let mut connected = ConnectedTerms::new(self.terms.len());
        for entry in self.iter_entries() {
            for (link, _) in entry.links() {
                connected.join(entry.position, entry.target(link.distance())?);
            }
        }

        // List the links of every entry in the term's group
        let group = connected.find(start);
        let mut relationships = Vec::new();
        for entry in self.iter_entries() {
            if connected.find(entry.position) != group {
                continue;
            }
            for (link, kind) in entry.links() {
                let target = entry.target(link.distance())?;
                relationships.push(TermRelationship {
                    source: entry.term,
                    target: self.terms.term_at(target).ok_or_else(invalid_link)?,
                    relation: Relation::of(&kind)?,
                });
            }
        }

        Ok(Some(relationships))
    }
}

/// The kind of a link in a compiled entry. It borrows the form it came from,
/// so that listing links copies nothing.
pub(crate) enum StoredLink<'a> {
    Redirect,
    Lemma,
    Form(&'a ArchivedForm),
}

impl<'a> EntryHandle<'a> {
    /// Every link that starts at this entry: its `see`, then each sense's
    /// lemma and forms, in the order [`Entry::references`](crate::schema::Entry)
    /// lists them for an entry that isn't compiled.
    pub(crate) fn links(&self) -> Vec<(&'a ArchivedEntryRef, StoredLink<'a>)> {
        let mut links = Vec::new();
        if let Some(target) = self.stored.see_also.as_ref() {
            links.push((target, StoredLink::Redirect));
        }
        let senses = self.stored.etymologies.iter().flat_map(|e| e.senses.iter());
        for sense in senses {
            if let Some(target) = sense.lemma.as_ref() {
                links.push((target, StoredLink::Lemma));
            }
            for form in sense.forms.iter() {
                links.push((&form.term, StoredLink::Form(form)));
            }
        }
        links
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
