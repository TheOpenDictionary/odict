//! The relationship graph that backs compiled dictionaries.
//!
//! Every distinct term is a node, whether or not it has an entry of its own, and
//! every `see`, `lemma` and `form` reference is a typed edge between two nodes.
//! [`CompiledDictionary`] is the portable layout stored in `.odict` files. It keeps
//! each edge in the entry, sense or form that it comes from, so an edge only has to
//! store its target.

use std::convert::TryFrom;

use indexmap::IndexSet;
use rkyv::util::AlignedVec;

use crate::{
    preview::PreviewOptions,
    schema::{
        DefinitionType, Dictionary, Entry, EntryRef, EntrySet, Etymology, Form, FormKind, MediaURL,
        PartOfSpeech, Pronunciation, Sense, Translation, ID,
    },
    serializable_custom, Error, Result,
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

/// An entry in a compiled dictionary.
///
/// Stored entries don't contain their own term or the names of the terms they link
/// to, only positions in the dictionary. This pairs an entry with its dictionary so
/// both can be looked up without copying. Use [`EntryView::deserialize`] to get a
/// complete [`Entry`].
#[derive(Clone, Copy)]
pub struct EntryView<'a> {
    pub term: &'a str,
    dictionary: &'a ArchivedDictionary,
    node: usize,
    payload: &'a ArchivedEntryPayload,
}

impl std::fmt::Debug for EntryView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryView")
            .field("term", &self.term)
            .field("payload", &self.payload)
            .finish_non_exhaustive()
    }
}

impl<'a> EntryView<'a> {
    pub fn rank(&self) -> Option<u32> {
        self.payload.rank.as_ref().map(|rank| rank.to_native())
    }

    /// The term this entry redirects to, if any.
    pub fn see_also(&self) -> Result<Option<&'a str>> {
        self.payload
            .see_also
            .as_ref()
            .map(|link| self.dictionary.term_at(link.target(self.node)?))
            .transpose()
    }

    pub fn preview(&self, options: PreviewOptions) -> String {
        self.payload.preview(options)
    }

    /// The term to continue with when following redirects.
    pub(crate) fn redirect_target(&self) -> Result<Option<&'a str>> {
        if !self.payload.etymologies.is_empty() {
            return Ok(None);
        }
        Ok(self.see_also()?.filter(|term| !term.is_empty()))
    }

    pub fn deserialize(&self) -> Result<Entry> {
        let term_of = |link: &ArchivedLink| {
            self.dictionary
                .term_at(link.target(self.node)?)
                .map(EntryRef::new)
        };
        let etymologies = self.payload.etymologies.iter().map(|etymology| {
            let senses = etymology.senses.iter().map(|sense| {
                let forms = sense.forms.iter().map(|form| {
                    Ok(Form {
                        kind: deserialize_archived(&form.kind)?,
                        term: term_of(&form.link)?,
                        tags: form.tags.iter().map(|tag| tag.to_string()).collect(),
                    })
                });

                Ok(Sense {
                    pos: deserialize_archived(&sense.pos)?,
                    lemma: sense.lemma.as_ref().map(term_of).transpose()?,
                    definitions: deserialize_archived(&sense.definitions)?,
                    tags: sense.tags.iter().map(|tag| tag.to_string()).collect(),
                    translations: deserialize_archived(&sense.translations)?,
                    forms: forms.collect::<Result<_>>()?,
                })
            });

            Ok(Etymology {
                id: etymology.id.as_ref().map(|id| id.to_string()),
                pronunciations: deserialize_archived(&etymology.pronunciations)?,
                senses: senses.collect::<Result<_>>()?,
                description: etymology.description.as_ref().map(|d| d.to_string()),
            })
        });

        Ok(Entry {
            term: self.term.to_string(),
            see_also: self.see_also()?.map(EntryRef::new),
            etymologies: etymologies.collect::<Result<_>>()?,
            media: deserialize_archived(&self.payload.media)?,
            rank: self.rank(),
        })
    }

    fn senses(&self) -> impl Iterator<Item = &'a ArchivedSensePayload> {
        self.payload
            .etymologies
            .iter()
            .flat_map(|etymology| etymology.senses.iter())
    }

    /// The node at the other end of every edge that starts at this entry.
    fn targets(&self) -> impl Iterator<Item = Result<usize>> + 'a {
        let node = self.node;
        let from_senses = self.senses().flat_map(|sense| {
            let forms = sense.forms.iter().map(|form| &form.link);
            sense.lemma.as_ref().into_iter().chain(forms)
        });
        self.payload
            .see_also
            .as_ref()
            .into_iter()
            .chain(from_senses)
            .map(move |link| link.target(node))
    }

    /// Every edge that starts at this entry, in source order.
    fn edges(&self) -> Result<Vec<(usize, Relation)>> {
        let mut edges = Vec::new();
        if let Some(link) = self.payload.see_also.as_ref() {
            edges.push((link.target(self.node)?, Relation::Redirect));
        }
        for sense in self.senses() {
            if let Some(link) = sense.lemma.as_ref() {
                edges.push((link.target(self.node)?, Relation::Lemma));
            }
            for form in sense.forms.iter() {
                edges.push((
                    form.link.target(self.node)?,
                    Relation::Form {
                        kind: deserialize_archived(&form.kind)?,
                        tags: form.tags.iter().map(|tag| tag.to_string()).collect(),
                    },
                ));
            }
        }
        Ok(edges)
    }
}

serializable_custom! {
    /// The target of an edge, as the distance from the node the edge comes from.
    ///
    /// Related terms tend to be near each other in a dictionary, so distances
    /// repeat and compress better than node indices.
    pub(crate) struct Link(i32);
}

impl Link {
    fn new(source: usize, target: usize) -> Result<Self> {
        let distance = i64::try_from(target)? - i64::try_from(source)?;
        Ok(Self(i32::try_from(distance)?))
    }

    /// Finds the target node, given the node the edge comes from.
    pub fn target(&self, source: usize) -> Result<usize> {
        source
            .checked_add_signed(isize::try_from(self.0)?)
            .ok_or_else(invalid_locator)
    }
}

impl ArchivedLink {
    /// Finds the target node, given the node the edge comes from.
    pub fn target(&self, source: usize) -> Result<usize> {
        Link(self.0.to_native()).target(source)
    }
}

serializable_custom! {
    #[rkyv(archived = ArchivedDictionary)]
    pub struct CompiledDictionary {
        pub id: ID,
        pub name: Option<String>,
        pub terms: IndexSet<String>,
        /// The node for each of `terms`, in the same order.
        pub(crate) nodes: Vec<NodePayload>,
        /// The node of each entry in source order. Empty if that is already the
        /// order of `nodes`, which is always the case unless terms are repeated.
        pub(crate) entry_nodes: Vec<u32>,
    }
}

serializable_custom! {
    pub(crate) struct NodePayload {
        pub entries: Vec<EntryPayload>,
    }
}

serializable_custom! {
    pub(crate) struct EntryPayload {
        pub rank: Option<u32>,
        /// The term this entry redirects to.
        pub see_also: Option<Link>,
        pub etymologies: Vec<EtymologyPayload>,
        pub media: Vec<MediaURL>,
    }
}

serializable_custom! {
    pub(crate) struct EtymologyPayload {
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub id: Option<String>,
        pub pronunciations: Vec<Pronunciation>,
        pub senses: Vec<SensePayload>,
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub description: Option<String>,
    }
}

serializable_custom! {
    pub(crate) struct SensePayload {
        pub pos: PartOfSpeech,
        pub lemma: Option<Link>,
        pub definitions: Vec<DefinitionType>,
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub tags: Vec<String>,
        pub translations: Vec<Translation>,
        pub forms: Vec<FormPayload>,
    }
}

serializable_custom! {
    pub(crate) struct FormPayload {
        pub link: Link,
        pub kind: Option<FormKind>,
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub tags: Vec<String>,
    }
}

/// The kind of an edge between two terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    Redirect,
    Lemma,
    Form {
        kind: Option<FormKind>,
        tags: Vec<String>,
    },
}

/// Finds the node of a term, adding one if the term is new.
fn node_of(terms: &mut IndexSet<String>, term: &str) -> usize {
    match terms.get_index_of(term) {
        Some(node) => node,
        None => terms.insert_full(term.to_string()).0,
    }
}

impl CompiledDictionary {
    pub(crate) fn from_dictionary(dictionary: &Dictionary) -> Result<Self> {
        // Terms with entries get the first nodes, in order of first appearance.
        // The terms that are only referenced follow, in the order the loop below
        // meets them: an entry's `see`, then each sense's lemma and forms.
        let mut terms = IndexSet::new();
        let entry_nodes = dictionary
            .entries
            .iter()
            .map(|entry| node_of(&mut terms, &entry.term))
            .collect::<Vec<_>>();
        let mut nodes = vec![
            NodePayload {
                entries: Vec::new()
            };
            terms.len()
        ];

        for (entry, &source) in dictionary.entries.iter().zip(&entry_nodes) {
            let mut link = |target: &EntryRef| Link::new(source, node_of(&mut terms, target));
            let see_also = entry.see_also.as_ref().map(&mut link).transpose()?;
            let etymologies = entry.etymologies.iter().map(|etymology| {
                let senses = etymology.senses.iter().map(|sense| {
                    let lemma = sense.lemma.as_ref().map(&mut link).transpose()?;
                    let forms = sense.forms.iter().map(|form| {
                        Ok(FormPayload {
                            link: link(&form.term)?,
                            kind: form.kind.clone(),
                            tags: form.tags.clone(),
                        })
                    });

                    Ok(SensePayload {
                        pos: sense.pos.clone(),
                        lemma,
                        definitions: sense.definitions.clone(),
                        tags: sense.tags.clone(),
                        translations: sense.translations.clone(),
                        forms: forms.collect::<Result<_>>()?,
                    })
                });

                Ok(EtymologyPayload {
                    id: etymology.id.clone(),
                    pronunciations: etymology.pronunciations.clone(),
                    senses: senses.collect::<Result<_>>()?,
                    description: etymology.description.clone(),
                })
            });

            nodes[source].entries.push(EntryPayload {
                rank: entry.rank,
                see_also,
                etymologies: etymologies.collect::<Result<_>>()?,
                media: entry.media.clone(),
            });
        }
        nodes.resize(
            terms.len(),
            NodePayload {
                entries: Vec::new(),
            },
        );

        Ok(Self {
            id: dictionary.id.clone(),
            name: dictionary.name.clone(),
            terms,
            nodes,
            entry_nodes: if entry_nodes.is_sorted() {
                Vec::new()
            } else {
                entry_nodes
                    .into_iter()
                    .map(u32::try_from)
                    .collect::<std::result::Result<_, _>>()?
            },
        })
    }

    /// Serializes the dictionary as the content of an `.odict` file.
    pub(crate) fn serialize(&self) -> Result<AlignedVec> {
        let archive = crate::intern::serialize_interned::<_, rkyv::rancor::Error>(self)
            .map_err(Error::InvalidBuffer)?;
        let mut content = AlignedVec::with_capacity(ARCHIVE_HEADER.len() + archive.len());
        content.extend_from_slice(ARCHIVE_HEADER);
        content.extend_from_slice(&archive);
        Ok(content)
    }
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

fn invalid_locator() -> Error {
    Error::Other("term graph relationship locator is out of range".into())
}

impl ArchivedDictionary {
    /// Iterates over every entry, grouped by term in order of first appearance.
    pub fn iter_entries(&self) -> impl Iterator<Item = EntryView<'_>> {
        self.terms
            .iter()
            .zip(self.nodes.iter())
            .enumerate()
            .flat_map(move |(node, (term, weight))| {
                weight.entries.iter().map(move |payload| EntryView {
                    term: term.as_str(),
                    dictionary: self,
                    node,
                    payload,
                })
            })
    }

    pub fn entry_count(&self) -> usize {
        self.nodes.iter().map(|node| node.entries.len()).sum()
    }

    /// Gets the first entry for a term. Terms that are only referenced by other
    /// entries have none.
    ///
    /// For case-insensitive matching and redirects, see the
    /// [`lookup`](crate::core::lookup) module.
    pub fn resolve(&self, term: &str) -> Option<EntryView<'_>> {
        let (node, term) = self.terms.get_full(term)?;
        Some(EntryView {
            term: term.as_str(),
            dictionary: self,
            node,
            payload: self.nodes.get(node)?.entries.first()?,
        })
    }

    pub fn deserialize(&self) -> Result<Dictionary> {
        let mut entries = EntrySet::with_capacity(self.entry_count());
        for entry in self.entries_in_source_order()? {
            entries.insert(entry.deserialize()?);
        }

        Ok(Dictionary {
            id: deserialize_archived(&self.id)?,
            name: self.name.as_ref().map(ToString::to_string),
            entries,
        })
    }

    fn entries_in_source_order(&self) -> Result<Vec<EntryView<'_>>> {
        if self.entry_nodes.is_empty() {
            return Ok(self.iter_entries().collect());
        }
        if self.entry_nodes.len() != self.entry_count() {
            return Err(invalid_locator());
        }

        // The number of entries already taken from each node.
        let mut taken = vec![0; self.nodes.len()];
        self.entry_nodes
            .iter()
            .map(|node| {
                let node = usize::try_from(node.to_native())?;
                let position = taken.get_mut(node).ok_or_else(invalid_locator)?;
                let payload = self.nodes[node]
                    .entries
                    .get(*position)
                    .ok_or_else(invalid_locator)?;
                *position += 1;

                Ok(EntryView {
                    term: self.term_at(node)?,
                    dictionary: self,
                    node,
                    payload,
                })
            })
            .collect()
    }

    /// Finds every relationship that is reachable from a term, in either
    /// direction. Returns `None` if the dictionary doesn't mention the term.
    ///
    /// Files don't store incoming edges, so this reads the whole dictionary.
    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        let Some(start) = self.terms.get_index_of(term) else {
            return Ok(None);
        };
        let entries = self.entries_in_source_order()?;

        let mut groups = Groups::new(self.terms.len());
        for entry in &entries {
            for target in entry.targets() {
                let target = target?;
                self.term_at(target)?;
                groups.join(entry.node, target);
            }
        }

        let group = groups.find(start);
        let mut relationships = Vec::new();
        for entry in &entries {
            if groups.find(entry.node) != group {
                continue;
            }
            for (target, relation) in entry.edges()? {
                relationships.push(TermRelationship {
                    source: entry.term,
                    target: self.term_at(target)?,
                    relation,
                });
            }
        }

        Ok(Some(relationships))
    }

    fn term_at(&self, node: usize) -> Result<&str> {
        self.terms
            .get_index(node)
            .map(|term| term.as_str())
            .ok_or_else(|| Error::Other("term graph node has no term".into()))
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

    fn compile(xml: &str) -> CompiledDictionary {
        CompiledDictionary::from_dictionary(&Dictionary::from_str(xml).unwrap()).unwrap()
    }

    #[test]
    fn every_term_gets_one_node() {
        let compiled = compile(
            r#"<dictionary><entry term="run" /><entry term="lost" see="missing" /></dictionary>"#,
        );

        assert_eq!(compiled.terms.len(), compiled.nodes.len());
        assert_eq!(compiled.terms.get_index_of("run"), Some(0));

        // Terms that are only referenced get a node without entries.
        let missing = compiled.terms.get_index_of("missing").unwrap();
        assert!(compiled.nodes[missing].entries.is_empty());
    }

    #[test]
    fn links_are_stored_in_the_owning_entry() {
        let compiled = compile(
            r#"<dictionary>
                <entry term="run">
                    <ety><sense pos="v" lemma="run">
                        <form term="ran" /><form term="running" />
                    </sense></ety>
                </entry>
                <entry term="sprint" see="run" />
            </dictionary>"#,
        );
        let node = |term| compiled.terms.get_index_of(term).unwrap();
        let target = |link: &Link, source| link.target(node(source)).unwrap();

        let sense = &compiled.nodes[node("run")].entries[0].etymologies[0].senses[0];
        assert_eq!(target(sense.lemma.as_ref().unwrap(), "run"), node("run"));
        assert_eq!(
            sense
                .forms
                .iter()
                .map(|form| target(&form.link, "run"))
                .collect::<Vec<_>>(),
            [node("ran"), node("running")]
        );

        let sprint = &compiled.nodes[node("sprint")].entries[0];
        assert_eq!(
            target(sprint.see_also.as_ref().unwrap(), "sprint"),
            node("run")
        );
    }

    #[test]
    fn entry_order_is_only_stored_when_terms_repeat() {
        let unique =
            compile(r#"<dictionary><entry term="b" see="a" /><entry term="a" /></dictionary>"#);
        assert!(unique.entry_nodes.is_empty());

        let repeated = compile(
            r#"<dictionary><entry term="a" see="x" /><entry term="b" /><entry term="a" see="y" /></dictionary>"#,
        );
        assert_eq!(repeated.entry_nodes, [0, 1, 0]);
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
