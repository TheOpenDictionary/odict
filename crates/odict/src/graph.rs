//! Compiled dictionaries, read as a graph of terms.
//!
//! An `.odict` file stores the same structs that are read from XML. Every term
//! is a node. The terms with an entry come first, in source order, followed by
//! the stubs: terms that an entry refers to but that have no entry of their own.
//! A `see`, `lemma` or form is a link, stored as the position of its target.

use rkyv::{
    api::{deserialize_using, serialize_using},
    rancor::Source,
    ser::Serializer,
    util::{with_arena, AlignedVec},
    with::Inline,
};

use crate::{
    intern::{Intern, Interner, InterningAdapter},
    link::{LinkingAdapter, Resolving, UnknownTerm},
    preview::PreviewOptions,
    schema::{ArchivedEntry, ArchivedEntryRef, Dictionary, Entry, EntrySet, FormKind, ID},
    Error, Result,
};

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

/// What an `.odict` file stores: a dictionary and its stubs.
///
/// It borrows the entries, so compiling doesn't copy them.
#[derive(rkyv::Archive, rkyv::Serialize)]
pub struct Compiled<'a> {
    pub id: ID,
    #[rkyv(with = rkyv::with::Map<Intern>)]
    pub name: Option<String>,
    #[rkyv(with = Inline)]
    pub(crate) entries: &'a EntrySet,
    /// The terms that are referred to but have no entry. Links count them
    /// after the entries.
    pub(crate) stubs: Vec<String>,
}

/// A compiled dictionary, as it is stored.
pub type ArchivedDictionary = ArchivedCompiled<'static>;

/// An entry in a compiled dictionary.
///
/// A stored entry refers to other terms by position, which only its dictionary
/// can turn into names. This pairs the two. Use [`EntryView::deserialize`] to get
/// a complete [`Entry`].
#[derive(Clone, Copy)]
pub struct EntryView<'a> {
    pub term: &'a str,
    dictionary: &'a ArchivedDictionary,
    entry: &'a ArchivedEntry,
}

impl std::fmt::Debug for EntryView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.entry.fmt(f)
    }
}

impl<'a> EntryView<'a> {
    fn new(dictionary: &'a ArchivedDictionary, entry: &'a ArchivedEntry) -> Self {
        Self {
            term: entry.term.as_str(),
            dictionary,
            entry,
        }
    }

    pub fn rank(&self) -> Option<u32> {
        self.entry.rank.as_ref().map(|rank| rank.to_native())
    }

    /// The term this entry redirects to, if any.
    pub fn see_also(&self) -> Result<Option<&'a str>> {
        self.entry
            .see_also
            .as_ref()
            .map(|link| self.dictionary.term_at(link))
            .transpose()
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
        deserialize_using::<Entry, _, rkyv::rancor::Error>(self.entry, &mut Names(self.dictionary))
            .map_err(|e| Error::Deserialize(e.to_string()))
    }

    /// Every link that starts at this entry, in source order.
    fn links(&self) -> Result<Vec<(&'a ArchivedEntryRef, Relation)>> {
        let mut links = Vec::new();
        if let Some(target) = self.entry.see_also.as_ref() {
            links.push((target, Relation::Redirect));
        }
        let senses = self.entry.etymologies.iter().flat_map(|e| e.senses.iter());
        for sense in senses {
            if let Some(target) = sense.lemma.as_ref() {
                links.push((target, Relation::Lemma));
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
                links.push((&form.term, relation));
            }
        }
        Ok(links)
    }
}

/// Turns positions back into names when entries are deserialized.
struct Names<'a>(&'a ArchivedDictionary);

impl<E: Source> Resolving<E> for Names<'_> {
    fn term(&self, link: u32) -> std::result::Result<&str, E> {
        match self.0.term_at_position(link as usize) {
            Some(term) => Ok(term),
            None => rkyv::rancor::fail!(UnknownTerm),
        }
    }
}

/// Serializes a dictionary as the content of an `.odict` file.
pub(crate) fn serialize(dictionary: &Dictionary) -> Result<AlignedVec> {
    let stubs = dictionary.stubs();
    let entries = dictionary.entries.len();
    let position_of = |term: &str| {
        let position = match dictionary.entries.get_index_of(term) {
            Some(entry) => entry,
            None => entries + stubs.get_index_of(term)?,
        };
        u32::try_from(position).ok()
    };
    let compiled = Compiled {
        id: dictionary.id.clone(),
        name: dictionary.name.clone(),
        entries: &dictionary.entries,
        stubs: stubs.iter().map(|term| term.to_string()).collect(),
    };

    let archive = with_arena(|arena| {
        let mut serializer = LinkingAdapter::new(
            InterningAdapter::new(
                Serializer::new(AlignedVec::<16>::new(), arena.acquire(), ()),
                Interner::<String>::default(),
            ),
            position_of,
        );
        serialize_using::<_, rkyv::rancor::Error>(&compiled, &mut serializer)?;
        Ok(serializer.into_serializer().into_serializer().into_writer())
    })
    .map_err(Error::InvalidBuffer)?;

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

fn invalid_link() -> Error {
    Error::Other("a link points outside the dictionary".into())
}

impl ArchivedDictionary {
    /// Iterates over every entry, in source order.
    pub fn iter_entries(&self) -> impl Iterator<Item = EntryView<'_>> {
        self.entries
            .iter()
            .map(move |entry| EntryView::new(self, entry))
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Gets the entry for a term. Stubs have none.
    ///
    /// For case-insensitive matching and redirects, see the
    /// [`lookup`](crate::core::lookup) module.
    pub fn resolve(&self, term: &str) -> Option<EntryView<'_>> {
        self.entries
            .get(term)
            .map(|entry| EntryView::new(self, entry))
    }

    /// The name of the term a link points to.
    pub fn term_at(&self, link: &ArchivedEntryRef) -> Result<&str> {
        self.term_at_position(link.position())
            .ok_or_else(invalid_link)
    }

    /// Follows a link to its entry. Returns `None` if it points to a stub.
    pub fn entry_at(&self, link: &ArchivedEntryRef) -> Option<EntryView<'_>> {
        self.entries
            .get_index(link.position())
            .map(|entry| EntryView::new(self, entry))
    }

    fn term_at_position(&self, position: usize) -> Option<&str> {
        match self.entries.get_index(position) {
            Some(entry) => Some(entry.term.as_str()),
            None => self
                .stubs
                .get(position - self.entries.len())
                .map(|term| term.as_str()),
        }
    }

    pub fn deserialize(&self) -> Result<Dictionary> {
        let mut entries = EntrySet::with_capacity(self.entries.len());
        for entry in self.iter_entries() {
            entries.insert(entry.deserialize()?);
        }

        Ok(Dictionary {
            id: deserialize_archived(&self.id)?,
            name: self.name.as_ref().map(|name| name.to_string()),
            entries,
        })
    }

    /// Finds every relationship that is reachable from a term, in either
    /// direction. Returns `None` if the dictionary doesn't mention the term.
    ///
    /// Files don't store incoming links, so this reads the whole dictionary.
    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        let entries = self.entries.len();
        let stub = || {
            let stub = self.stubs.iter().position(|stub| stub.as_str() == term)?;
            Some(entries + stub)
        };
        let Some(start) = self.entries.get_index_of(term).or_else(stub) else {
            return Ok(None);
        };

        let mut groups = Groups::new(entries + self.stubs.len());
        for (source, entry) in self.iter_entries().enumerate() {
            for (target, _) in entry.links()? {
                self.term_at(target)?;
                groups.join(source, target.position());
            }
        }

        let group = groups.find(start);
        let mut relationships = Vec::new();
        for (source, entry) in self.iter_entries().enumerate() {
            if groups.find(source) != group {
                continue;
            }
            for (target, relation) in entry.links()? {
                relationships.push(TermRelationship {
                    source: entry.term,
                    target: self.term_at(target)?,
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
