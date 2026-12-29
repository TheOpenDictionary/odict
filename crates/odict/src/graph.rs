//! Compiled dictionaries, read as a graph of terms.
//!
//! An `.odict` file keeps every term once, in one sorted list, and stores
//! entries as the same structs that are read from XML. Every term is a node. A
//! term that an entry refers to but that has no entry of its own is a stub: a
//! node with a name and nothing else. Every `see`, `lemma` and form is a link,
//! stored as the distance from the entry that holds it to its target.

use rkyv::{
    api::{deserialize_using, serialize_using},
    rancor::Source,
    ser::Serializer,
    util::{with_arena, AlignedVec},
    with::{InlineAsBox, Map, MapNiche},
};

use crate::{
    intern::{Interner, InterningAdapter},
    link::{InvalidLink, LinkingAdapter, Resolving},
    schema::{ArchivedEntry, ArchivedEntryRef, Dictionary, Entry, EntrySet, FormKind, ID},
    terms::Terms,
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

/// What an `.odict` file stores.
///
/// It borrows the entries, so compiling doesn't copy them.
#[derive(rkyv::Archive, rkyv::Serialize)]
pub struct Compiled<'a> {
    pub id: ID,
    pub name: Option<String>,
    /// Every term, sorted: those with entries and the stubs.
    pub(crate) terms: Terms,
    /// The entry for each of `terms`, in the same order. Stubs have none.
    #[rkyv(with = Map<MapNiche<InlineAsBox>>)]
    pub(crate) nodes: Vec<Option<&'a Entry>>,
}

/// A compiled dictionary, as it is stored.
pub type ArchivedDictionary = ArchivedCompiled<'static>;

/// An entry in a compiled dictionary.
///
/// A stored entry doesn't hold its own term or the names of the terms it
/// links to, only how far away they are, which its dictionary can turn into
/// names. This pairs the two. Use [`EntryView::deserialize`] to get a complete
/// [`Entry`].
///
/// This is private to the crate: everything public returns an [`Entry`]. Code
/// in the crate that only needs a term, a rank or a link reads them from here,
/// without deserializing the entry.
#[derive(Clone, Copy)]
pub(crate) struct EntryView<'a> {
    pub(crate) term: &'a str,
    dictionary: &'a ArchivedDictionary,
    /// Where the entry's term is among the dictionary's terms.
    node: usize,
    entry: &'a ArchivedEntry,
}

impl std::fmt::Debug for EntryView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryView")
            .field("term", &self.term)
            .field("entry", &self.entry)
            .finish_non_exhaustive()
    }
}

impl<'a> EntryView<'a> {
    /// The name of the term that one of this entry's links points to.
    pub(crate) fn term_at(&self, link: &ArchivedEntryRef) -> Result<&'a str> {
        self.target(link)
            .and_then(|node| self.dictionary.terms.get(node))
            .ok_or_else(invalid_link)
    }

    /// Follows one of this entry's links to its entry, without looking the
    /// term up. Returns `None` if the link points to a stub.
    pub(crate) fn entry_at(&self, link: &ArchivedEntryRef) -> Option<EntryView<'a>> {
        self.dictionary.entry_at_node(self.target(link)?)
    }

    fn target(&self, link: &ArchivedEntryRef) -> Option<usize> {
        self.at_distance(link.distance())
    }

    fn at_distance(&self, distance: i32) -> Option<usize> {
        self.node
            .checked_add_signed(isize::try_from(distance).ok()?)
    }

    pub(crate) fn rank(&self) -> Option<u32> {
        self.entry.rank.as_ref().map(|rank| rank.to_native())
    }

    #[cfg(feature = "search")]
    pub(crate) fn preview(&self, options: crate::preview::PreviewOptions) -> String {
        self.entry.preview(options)
    }

    /// The term to continue with when following redirects, and its entry if
    /// it has one.
    pub(crate) fn redirect(&self) -> Result<Option<(&'a str, Option<EntryView<'a>>)>> {
        let Some(link) = self.entry.see_also.as_ref() else {
            return Ok(None);
        };
        if !self.entry.etymologies.is_empty() {
            return Ok(None);
        }
        let term = self.term_at(link)?;
        Ok((!term.is_empty()).then(|| (term, self.entry_at(link))))
    }

    pub(crate) fn deserialize(&self) -> Result<Entry> {
        deserialize_using::<Entry, _, rkyv::rancor::Error>(self.entry, &mut Names(*self))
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
                        .map(deserialize_archived::<FormKind>)
                        .transpose()?,
                    tags: form.tags.iter().map(|tag| tag.to_string()).collect(),
                };
                links.push((&form.term, relation));
            }
        }
        Ok(links)
    }
}

/// Gives an entry its names back when it is deserialized.
struct Names<'a>(EntryView<'a>);

impl<E: Source> Resolving<E> for Names<'_> {
    fn headword(&self) -> std::result::Result<&str, E> {
        Ok(self.0.term)
    }

    fn term(&self, distance: i32) -> std::result::Result<&str, E> {
        let entry = &self.0;
        let term = entry
            .at_distance(distance)
            .and_then(|node| entry.dictionary.terms.get(node));
        match term {
            Some(term) => Ok(term),
            None => rkyv::rancor::fail!(InvalidLink),
        }
    }
}

/// Lists every term of a dictionary, sorted.
fn terms(dictionary: &Dictionary) -> Vec<&str> {
    let mut terms: Vec<&str> = Vec::with_capacity(dictionary.entries.len());
    for entry in dictionary.entries.iter() {
        terms.push(entry.term.as_str());
        terms.extend(entry.references().map(|term| term.as_ref()));
    }
    terms.sort_unstable();
    terms.dedup();
    terms
}

/// Serializes a dictionary as the content of an `.odict` file.
pub(crate) fn serialize(dictionary: &Dictionary) -> Result<AlignedVec> {
    let terms = terms(dictionary);
    let compiled = Compiled {
        id: dictionary.id.clone(),
        name: dictionary.name.clone(),
        terms: Terms::new(terms.iter().copied())
            .ok_or_else(|| Error::Other("the dictionary has too many terms".into()))?,
        nodes: terms
            .iter()
            .map(|term| dictionary.entries.get(*term))
            .collect(),
    };
    let position_of = |term: &str| u32::try_from(terms.binary_search(&term).ok()?).ok();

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
    /// Iterates over every entry, in term order, deserializing each one as it
    /// is reached.
    ///
    /// To read only the terms, use [`lexicon`](Self::lexicon), which doesn't
    /// deserialize anything.
    pub fn entries(&self) -> impl Iterator<Item = Result<Entry>> + '_ {
        self.iter_entries().map(|entry| entry.deserialize())
    }

    /// Iterates over every entry, in term order, without deserializing them.
    pub(crate) fn iter_entries(&self) -> impl Iterator<Item = EntryView<'_>> {
        let nodes = self.terms.iter().zip(self.nodes.iter()).enumerate();
        nodes.filter_map(move |(node, (term, entry))| {
            Some(EntryView {
                term,
                dictionary: self,
                node,
                entry: entry.as_ref()?.get(),
            })
        })
    }

    pub fn entry_count(&self) -> usize {
        self.nodes.iter().filter(|node| node.is_some()).count()
    }

    /// Gets the entry for a term. Stubs have none.
    ///
    /// Returns an error if the entry can't be deserialized, which only happens
    /// when the file is damaged.
    ///
    /// For case-insensitive matching and redirects, see the
    /// [`lookup`](crate::core::lookup) module.
    pub fn resolve(&self, term: &str) -> Result<Option<Entry>> {
        self.view(term).map(|entry| entry.deserialize()).transpose()
    }

    /// Whether a term has an entry. Unlike [`resolve`](Self::resolve), this
    /// doesn't deserialize it.
    pub fn contains(&self, term: &str) -> bool {
        self.view(term).is_some()
    }

    /// Gets the entry for a term, without deserializing it.
    pub(crate) fn view(&self, term: &str) -> Option<EntryView<'_>> {
        self.entry_at_node(self.position(term)?)
    }

    fn position(&self, term: &str) -> Option<usize> {
        self.terms.position(term)
    }

    fn entry_at_node(&self, node: usize) -> Option<EntryView<'_>> {
        let entry = self.nodes.get(node)?.as_ref()?;
        Some(EntryView {
            term: self.terms.get(node)?,
            dictionary: self,
            node,
            entry,
        })
    }

    pub fn deserialize(&self) -> Result<Dictionary> {
        let mut entries = EntrySet::with_capacity(self.nodes.len());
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
        let Some(start) = self.position(term) else {
            return Ok(None);
        };

        let mut groups = Groups::new(self.terms.len());
        for entry in self.iter_entries() {
            for (link, _) in entry.links()? {
                let target = entry.target(link).filter(|node| *node < self.terms.len());
                groups.join(entry.node, target.ok_or_else(invalid_link)?);
            }
        }

        let group = groups.find(start);
        let mut relationships = Vec::new();
        for entry in self.iter_entries() {
            if groups.find(entry.node) != group {
                continue;
            }
            for (link, relation) in entry.links()? {
                relationships.push(TermRelationship {
                    source: entry.term,
                    target: entry.term_at(link)?,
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

    fn build(xml: &str) -> OpenDictionary {
        Dictionary::from_str(xml).unwrap().build().unwrap()
    }

    #[test]
    fn terms_are_sorted_and_include_stubs() {
        let compiled = build(
            r#"<dictionary>
                <entry term="run">
                    <ety><sense lemma="move"><form term="ran" /><form term="running" /></sense></ety>
                </entry>
                <entry term="ran" see="run" />
                <entry term="sprint" see="running" />
            </dictionary>"#,
        );
        let dictionary = compiled.contents().unwrap();

        assert_eq!(
            dictionary.terms.iter().collect::<Vec<_>>(),
            ["move", "ran", "run", "running", "sprint"]
        );
        assert_eq!(dictionary.entry_count(), 3);
        assert_eq!(dictionary.lexicon(), ["ran", "run", "sprint"]);
        assert!(dictionary.view("running").is_none());
        assert!(!dictionary.contains("running"));
        assert!(dictionary.contains("run"));
    }

    #[test]
    fn links_lead_to_entries_without_a_lookup() {
        let compiled = build(
            r#"<dictionary>
                <entry term="run"><ety><sense><definition value="move fast" /></sense></ety></entry>
                <entry term="sprint" see="run" />
                <entry term="lost" see="missing" />
            </dictionary>"#,
        );
        let dictionary = compiled.contents().unwrap();

        let sprint = dictionary.view("sprint").unwrap();
        let link = sprint.entry.see_also.as_ref().unwrap();
        assert_eq!(link.distance(), -1);
        assert_eq!(sprint.entry_at(link).unwrap().term, "run");

        // A stub has a name, but no entry to follow the link to.
        let lost = dictionary.view("lost").unwrap();
        let link = lost.entry.see_also.as_ref().unwrap();
        assert_eq!(lost.term_at(link).unwrap(), "missing");
        assert!(lost.entry_at(link).is_none());
    }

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
