//! Compiled dictionaries, read as a graph of terms.
//!
//! An `.odict` file stores the same structs that are read from XML. Every entry
//! is a node, and every `see`, `lemma` and form is a link to another term. A term
//! that is linked to but has no entry is a stub: it has a name and nothing else.

use std::collections::HashMap;

use rkyv::util::AlignedVec;

use crate::{
    intern::serialize_interned,
    preview::PreviewOptions,
    schema::{ArchivedEntry, ArchivedEntryRef, Dictionary, Entry, FormKind},
    Error, Result,
};

pub use crate::schema::ArchivedDictionary;

/// Identifies the archive layout, and precedes the archive in the payload of
/// every `.odict` file. The last byte is the layout version.
const ARCHIVE_HEADER: &[u8; 8] = b"ODTG\0\0\0\x01";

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

/// An entry in a compiled dictionary.
///
/// This pairs a stored entry with its dictionary. Use
/// [`EntryView::deserialize`] to get a complete [`Entry`].
#[derive(Clone, Copy)]
pub struct EntryView<'a> {
    pub term: &'a str,
    entry: &'a ArchivedEntry,
}

impl std::fmt::Debug for EntryView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.entry.fmt(f)
    }
}

impl<'a> EntryView<'a> {
    fn new(entry: &'a ArchivedEntry) -> Self {
        Self {
            term: entry.term.as_str(),
            entry,
        }
    }

    pub fn rank(&self) -> Option<u32> {
        self.entry.rank.as_ref().map(|rank| rank.to_native())
    }

    /// The term this entry redirects to, if any.
    pub fn see_also(&self) -> Result<Option<&'a str>> {
        Ok(self.entry.see_also.as_ref().map(|term| term_of(term)))
    }

    pub fn preview(&self, options: PreviewOptions) -> String {
        self.entry.preview(options)
    }

    /// The term to continue with when following redirects.
    pub(crate) fn redirect_target(&self) -> Result<Option<&'a str>> {
        if !self.entry.etymologies.is_empty() {
            return Ok(None);
        }
        Ok(self.see_also()?.filter(|term| !term.is_empty()))
    }

    pub fn deserialize(&self) -> Result<Entry> {
        deserialize_archived(self.entry)
    }

    /// Every link that starts at this entry, in source order.
    fn links(&self) -> Result<Vec<(&'a str, Relation)>> {
        let mut links = Vec::new();
        if let Some(target) = self.entry.see_also.as_ref() {
            links.push((term_of(target), Relation::Redirect));
        }
        let senses = self.entry.etymologies.iter().flat_map(|e| e.senses.iter());
        for sense in senses {
            if let Some(target) = sense.lemma.as_ref() {
                links.push((term_of(target), Relation::Lemma));
            }
            for form in sense.forms.iter() {
                let relation = Relation::Form {
                    kind: form
                        .kind
                        .as_ref()
                        .map(|kind| deserialize_archived::<FormKind>(kind))
                        .transpose()?,
                    tags: form.tags.iter().map(|tag| tag.to_string()).collect(),
                };
                links.push((term_of(&form.term), relation));
            }
        }
        Ok(links)
    }
}

fn term_of(link: &ArchivedEntryRef) -> &str {
    link
}

/// Serializes a dictionary as the content of an `.odict` file.
pub(crate) fn serialize(dictionary: &Dictionary) -> Result<AlignedVec> {
    let archive =
        serialize_interned::<_, rkyv::rancor::Error>(dictionary).map_err(Error::InvalidBuffer)?;
    let mut content = AlignedVec::with_capacity(ARCHIVE_HEADER.len() + archive.len());
    content.extend_from_slice(ARCHIVE_HEADER);
    content.extend_from_slice(&archive);
    Ok(content)
}

/// Accesses the archive in the decompressed content of an `.odict` file.
pub(crate) fn access(content: &[u8]) -> Result<&ArchivedDictionary> {
    Ok(rkyv::access::<ArchivedDictionary, rkyv::rancor::Error>(
        strip_header(content)?,
    )?)
}

pub(crate) fn strip_header(content: &[u8]) -> Result<&[u8]> {
    content
        .strip_prefix(ARCHIVE_HEADER)
        .ok_or(Error::UnsupportedLayout)
}

impl ArchivedDictionary {
    /// Iterates over every entry, in source order.
    pub fn iter_entries(&self) -> impl Iterator<Item = EntryView<'_>> {
        self.entries.iter().map(EntryView::new)
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Gets the entry for a term. Stubs have none.
    ///
    /// For case-insensitive matching and redirects, see the
    /// [`lookup`](crate::core::lookup) module.
    pub fn resolve(&self, term: &str) -> Option<EntryView<'_>> {
        self.entries.get(term).map(EntryView::new)
    }

    pub fn deserialize(&self) -> Result<Dictionary> {
        deserialize_archived(self)
    }

    /// Finds every relationship that is reachable from a term, in either
    /// direction. Returns `None` if the dictionary doesn't mention the term.
    ///
    /// Files don't store incoming links, so this reads the whole dictionary.
    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        // Entries get the first nodes, and stubs follow as they are met.
        let mut nodes = HashMap::new();
        for entry in self.iter_entries() {
            nodes.insert(entry.term, nodes.len());
        }
        let mut links = Vec::new();
        for (source, entry) in self.iter_entries().enumerate() {
            for (target, relation) in entry.links()? {
                let next = nodes.len();
                let node = *nodes.entry(target).or_insert(next);
                links.push((source, entry.term, node, target, relation));
            }
        }
        let Some(&start) = nodes.get(term) else {
            return Ok(None);
        };

        let mut groups = Groups::new(nodes.len());
        for (source, _, target, ..) in &links {
            groups.join(*source, *target);
        }
        let group = groups.find(start);

        let mut relationships = Vec::new();
        for (node, source, _, target, relation) in links {
            if groups.find(node) == group {
                relationships.push(TermRelationship {
                    source,
                    target,
                    relation,
                });
            }
        }

        Ok(Some(relationships))
    }
}

/// Connected groups of nodes, each identified by one of its nodes.
struct Groups(Vec<usize>);

impl Groups {
    fn new(nodes: usize) -> Self {
        Self((0..nodes).collect())
    }

    fn find(&mut self, mut node: usize) -> usize {
        while self.0[node] != node {
            self.0[node] = self.0[self.0[node]];
            node = self.0[node];
        }
        node
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a] = b;
    }
}

fn deserialize_archived<T>(archived: &T::Archived) -> Result<T>
where
    T: rkyv::Archive,
    T::Archived: rkyv::Deserialize<T, rkyv::api::high::HighDeserializer<rkyv::rancor::Error>>,
{
    rkyv::deserialize::<T, rkyv::rancor::Error>(archived)
        .map_err(|e| Error::Deserialize(e.to_string()))
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;
    use crate::OpenDictionary;

    #[test]
    fn terms_are_stored_once() {
        let compiled = Dictionary::from_str(
            r#"<dictionary>
                <entry term="a-rather-long-headword" />
                <entry term="b" see="a-rather-long-headword" />
                <entry term="c" see="a-rather-long-headword" />
            </dictionary>"#,
        )
        .unwrap()
        .build()
        .unwrap();
        let occurrences = compiled
            .content
            .windows("a-rather-long-headword".len())
            .filter(|window| *window == b"a-rather-long-headword")
            .count();

        assert_eq!(occurrences, 1);
    }

    #[test]
    fn content_without_the_header_is_rejected() {
        let mut compiled = Dictionary::from_str(r#"<dictionary><entry term="a" /></dictionary>"#)
            .unwrap()
            .build()
            .unwrap();
        assert!(compiled.content.starts_with(ARCHIVE_HEADER));
        assert!(OpenDictionary::from_bytes(compiled.to_bytes().unwrap()).is_ok());

        let mut archive = AlignedVec::new();
        archive.extend_from_slice(&compiled.content[ARCHIVE_HEADER.len()..]);
        compiled.content = archive;

        assert!(matches!(
            OpenDictionary::from_bytes(compiled.to_bytes().unwrap()),
            Err(Error::UnsupportedLayout)
        ));
    }
}
