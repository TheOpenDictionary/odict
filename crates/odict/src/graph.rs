//! The relationship graph that backs compiled dictionaries.
//!
//! Every distinct term is a node, whether or not it has an entry of its own, and
//! every `see`, `lemma` and `form` reference is a typed edge between two nodes.
//! [`TermGraph`] builds the graph from a [`Dictionary`], and
//! [`CompiledDictionary`] is the portable layout stored in `.odict` files. It keeps
//! each edge in the entry, sense or form that it comes from, so an edge only has to
//! store its target.

use std::convert::TryFrom;

use indexmap::IndexSet;
use petgraph::{graph::NodeIndex, unionfind::UnionFind, visit::EdgeRef, Directed, Graph};
use rkyv::util::AlignedVec;

use crate::{
    preview::PreviewOptions,
    schema::{
        DefinitionType, Dictionary, Entry, EntryRef, Etymology, Form, FormKind, MediaURL,
        PartOfSpeech, Pronunciation, Sense, Translation, ID,
    },
    Error, Result,
};

type Relationships = Graph<NodePayload, Relation, Directed, u32>;

/// Identifies the archive layout, and precedes the archive in the payload of
/// every `.odict` file. The last byte is the layout version.
const ARCHIVE_HEADER: &[u8; 8] = b"ODTG\0\0\0\x01";

macro_rules! graph_serializable {
    ($i:item) => {
        #[derive(
            Clone, Debug, PartialEq, Eq, rkyv::Archive, rkyv::Deserialize, rkyv::Serialize,
        )]
        #[rkyv(derive(Debug, PartialEq, Eq))]
        $i
    };
}

#[derive(Clone, Debug)]
pub struct TermGraph {
    pub id: ID,
    pub name: Option<String>,
    pub terms: IndexSet<String>,
    graph: Relationships,
    /// The node of each entry, in source order.
    entry_nodes: Vec<u32>,
}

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
        let resolve = |link: Link| {
            self.dictionary
                .term_at(link.target(self.node)?)
                .map(EntryRef::new)
        };
        let etymologies: Vec<EtymologyPayload> = deserialize_archived(&self.payload.etymologies)?;

        Ok(Entry {
            term: self.term.to_string(),
            see_also: self.see_also()?.map(EntryRef::new),
            etymologies: etymologies
                .into_iter()
                .map(|etymology| {
                    Ok(Etymology {
                        id: etymology.id,
                        pronunciations: etymology.pronunciations,
                        senses: etymology
                            .senses
                            .into_iter()
                            .map(|sense| {
                                Ok(Sense {
                                    pos: sense.pos,
                                    lemma: sense.lemma.map(resolve).transpose()?,
                                    definitions: sense.definitions,
                                    tags: sense.tags,
                                    translations: sense.translations,
                                    forms: sense
                                        .forms
                                        .into_iter()
                                        .map(|form| {
                                            Ok(Form {
                                                kind: form.kind,
                                                term: resolve(form.link)?,
                                                tags: form.tags,
                                            })
                                        })
                                        .collect::<Result<_>>()?,
                                })
                            })
                            .collect::<Result<_>>()?,
                        description: etymology.description,
                    })
                })
                .collect::<Result<_>>()?,
            media: deserialize_archived(&self.payload.media)?,
            rank: self.rank(),
        })
    }

    /// Every edge that starts at this entry, in source order.
    fn edges(&self, entry_ordinal: u32) -> Result<Vec<(usize, Relation)>> {
        let mut edges = Vec::new();
        if let Some(link) = self.payload.see_also.as_ref() {
            edges.push((
                link.target(self.node)?,
                Relation::Redirect { entry_ordinal },
            ));
        }
        for (etymology_index, etymology) in self.payload.etymologies.iter().enumerate() {
            let etymology_ordinal = u32::try_from(etymology_index)?;
            for (sense_index, sense) in etymology.senses.iter().enumerate() {
                let sense_ordinal = u32::try_from(sense_index)?;
                if let Some(link) = sense.lemma.as_ref() {
                    edges.push((
                        link.target(self.node)?,
                        Relation::Lemma {
                            entry_ordinal,
                            etymology_ordinal,
                            sense_ordinal,
                        },
                    ));
                }
                for (form_index, form) in sense.forms.iter().enumerate() {
                    let form: FormPayload = deserialize_archived(form)?;
                    edges.push((
                        form.link.target(self.node)?,
                        Relation::Form {
                            entry_ordinal,
                            etymology_ordinal,
                            sense_ordinal,
                            form_ordinal: u32::try_from(form_index)?,
                            kind: form.kind,
                            tags: form.tags,
                        },
                    ));
                }
            }
        }
        Ok(edges)
    }
}

graph_serializable! {
    /// The target of an edge, as the distance from the node the edge comes from.
    ///
    /// Related terms tend to be near each other in a dictionary, so distances
    /// repeat and compress better than node indices.
    pub struct Link(i32);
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

graph_serializable! {
    #[rkyv(archived = ArchivedDictionary)]
    pub struct CompiledDictionary {
        pub id: ID,
        pub name: Option<String>,
        pub terms: IndexSet<String>,
        /// The node for each of `terms`, in the same order.
        pub nodes: Vec<NodePayload>,
        /// The node of each entry in source order. Empty if that is already the
        /// order of `nodes`, which is always the case unless terms are repeated.
        pub entry_nodes: Vec<u32>,
    }
}

graph_serializable! {
    pub struct NodePayload {
        pub entries: Vec<EntryPayload>,
    }
}

graph_serializable! {
    pub struct EntryPayload {
        pub rank: Option<u32>,
        /// The term this entry redirects to.
        pub see_also: Option<Link>,
        pub etymologies: Vec<EtymologyPayload>,
        pub media: Vec<MediaURL>,
    }
}

graph_serializable! {
    pub struct EtymologyPayload {
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub id: Option<String>,
        pub pronunciations: Vec<Pronunciation>,
        pub senses: Vec<SensePayload>,
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub description: Option<String>,
    }
}

graph_serializable! {
    pub struct SensePayload {
        pub pos: PartOfSpeech,
        pub lemma: Option<Link>,
        pub definitions: Vec<DefinitionType>,
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub tags: Vec<String>,
        pub translations: Vec<Translation>,
        pub forms: Vec<FormPayload>,
    }
}

graph_serializable! {
    pub struct FormPayload {
        pub link: Link,
        pub kind: Option<FormKind>,
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub tags: Vec<String>,
    }
}

/// The kind of an edge, and the position in the source dictionary that it was
/// authored at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    Redirect {
        entry_ordinal: u32,
    },
    Lemma {
        entry_ordinal: u32,
        etymology_ordinal: u32,
        sense_ordinal: u32,
    },
    Form {
        entry_ordinal: u32,
        etymology_ordinal: u32,
        sense_ordinal: u32,
        form_ordinal: u32,
        kind: Option<FormKind>,
        tags: Vec<String>,
    },
}

impl TermGraph {
    pub fn from_dictionary(dictionary: Dictionary) -> Result<Self> {
        let mut terms = IndexSet::new();
        for entry in &dictionary.entries {
            terms.insert(entry.term.clone());
        }
        for entry in &dictionary.entries {
            if let Some(target) = &entry.see_also {
                terms.insert(target.0.clone());
            }
            for etymology in &entry.etymologies {
                for sense in &etymology.senses {
                    if let Some(target) = &sense.lemma {
                        terms.insert(target.0.clone());
                    }
                    for form in &sense.forms {
                        terms.insert(form.term.0.clone());
                    }
                }
            }
        }

        let mut graph = Graph::with_capacity(terms.len(), 0);
        for index in 0..terms.len() {
            let node = graph.add_node(NodePayload {
                entries: Vec::new(),
            });
            if node.index() != index {
                return Err(Error::Other("term graph node index is not stable".into()));
            }
        }

        let mut entry_nodes = Vec::with_capacity(dictionary.entries.len());
        for (entry_index, entry) in dictionary.entries.iter().enumerate() {
            let entry_ordinal = u32::try_from(entry_index)?;
            let source = Self::term_node(&terms, &entry.term)?;
            entry_nodes.push(u32::try_from(source.index())?);
            graph[source].entries.push(EntryPayload::from(entry));

            if let Some(target) = &entry.see_also {
                graph.add_edge(
                    source,
                    Self::term_node(&terms, target)?,
                    Relation::Redirect { entry_ordinal },
                );
            }

            for (etymology_index, etymology) in entry.etymologies.iter().enumerate() {
                let etymology_ordinal = u32::try_from(etymology_index)?;
                for (sense_index, sense) in etymology.senses.iter().enumerate() {
                    let sense_ordinal = u32::try_from(sense_index)?;
                    if let Some(target) = &sense.lemma {
                        graph.add_edge(
                            source,
                            Self::term_node(&terms, target)?,
                            Relation::Lemma {
                                entry_ordinal,
                                etymology_ordinal,
                                sense_ordinal,
                            },
                        );
                    }
                    for (form_index, form) in sense.forms.iter().enumerate() {
                        graph.add_edge(
                            source,
                            Self::term_node(&terms, &form.term)?,
                            Relation::Form {
                                entry_ordinal,
                                etymology_ordinal,
                                sense_ordinal,
                                form_ordinal: u32::try_from(form_index)?,
                                kind: form.kind.clone(),
                                tags: form.tags.clone(),
                            },
                        );
                    }
                }
            }
        }

        Ok(Self {
            id: dictionary.id,
            name: dictionary.name,
            terms,
            graph,
            entry_nodes,
        })
    }

    pub fn graph(&self) -> &Relationships {
        &self.graph
    }

    pub fn archive(&self) -> Result<CompiledDictionary> {
        let in_node_order = self.entry_nodes.is_sorted();

        Ok(CompiledDictionary {
            id: self.id.clone(),
            name: self.name.clone(),
            terms: self.terms.clone(),
            nodes: self.linked_nodes()?,
            entry_nodes: if in_node_order {
                Vec::new()
            } else {
                self.entry_nodes.clone()
            },
        })
    }

    /// Copies the nodes, and stores every edge in the payload it comes from.
    fn linked_nodes(&self) -> Result<Vec<NodePayload>> {
        let mut nodes = self.graph.node_weights().cloned().collect::<Vec<_>>();
        let positions = entry_positions(&self.entry_nodes, nodes.len())?;

        for edge in self.graph.edge_references() {
            let link = Link::new(edge.source().index(), edge.target().index())?;
            let (entry_ordinal, sense) = match edge.weight() {
                Relation::Redirect { entry_ordinal } => (entry_ordinal, None),
                Relation::Lemma {
                    entry_ordinal,
                    etymology_ordinal,
                    sense_ordinal,
                }
                | Relation::Form {
                    entry_ordinal,
                    etymology_ordinal,
                    sense_ordinal,
                    ..
                } => (entry_ordinal, Some((etymology_ordinal, sense_ordinal))),
            };
            let entry = positions
                .get(usize::try_from(*entry_ordinal)?)
                .and_then(|&(node, entry)| nodes.get_mut(node)?.entries.get_mut(entry))
                .ok_or_else(invalid_locator)?;
            let Some((etymology, sense)) = sense else {
                entry.see_also = Some(link);
                continue;
            };
            let etymology = usize::try_from(*etymology)?;
            let sense = usize::try_from(*sense)?;
            let sense = entry
                .etymologies
                .get_mut(etymology)
                .and_then(|etymology| etymology.senses.get_mut(sense))
                .ok_or_else(invalid_locator)?;
            match edge.weight() {
                Relation::Form { kind, tags, .. } => sense.forms.push(FormPayload {
                    link,
                    kind: kind.clone(),
                    tags: tags.clone(),
                }),
                _ => sense.lemma = Some(link),
            }
        }

        Ok(nodes)
    }

    pub fn serialize(&self) -> Result<AlignedVec> {
        let archive = self.archive()?.serialize()?;
        let mut bytes = AlignedVec::with_capacity(ARCHIVE_HEADER.len() + archive.len());
        bytes.extend_from_slice(ARCHIVE_HEADER);
        bytes.extend_from_slice(&archive);
        Ok(bytes)
    }

    fn term_node(terms: &IndexSet<String>, term: &str) -> Result<NodeIndex<u32>> {
        let index = terms
            .get_index_of(term)
            .ok_or_else(|| Error::Other(format!("missing term graph node: {term}")))?;
        Ok(NodeIndex::new(u32::try_from(index)? as usize))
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

/// Finds the node of each entry and its position in that node, given the nodes in
/// source order.
fn entry_positions(entry_nodes: &[u32], node_count: usize) -> Result<Vec<(usize, usize)>> {
    let mut entries_seen = vec![0; node_count];
    entry_nodes
        .iter()
        .map(|&node| {
            let node = usize::try_from(node)?;
            let seen = entries_seen.get_mut(node).ok_or_else(invalid_locator)?;
            let position = *seen;
            *seen += 1;
            Ok((node, position))
        })
        .collect()
}

fn invalid_locator() -> Error {
    Error::Other("term graph relationship locator is out of range".into())
}

// Links between terms are edges of the graph, so the payloads below start without
// any. `TermGraph::linked_nodes` adds them.

impl From<&Entry> for EntryPayload {
    fn from(entry: &Entry) -> Self {
        Self {
            rank: entry.rank,
            see_also: None,
            etymologies: entry
                .etymologies
                .iter()
                .map(EtymologyPayload::from)
                .collect(),
            media: entry.media.clone(),
        }
    }
}

impl From<&Etymology> for EtymologyPayload {
    fn from(etymology: &Etymology) -> Self {
        Self {
            id: etymology.id.clone(),
            pronunciations: etymology.pronunciations.clone(),
            senses: etymology.senses.iter().map(SensePayload::from).collect(),
            description: etymology.description.clone(),
        }
    }
}

impl From<&Sense> for SensePayload {
    fn from(sense: &Sense) -> Self {
        Self {
            pos: sense.pos.clone(),
            lemma: None,
            definitions: sense.definitions.clone(),
            tags: sense.tags.clone(),
            translations: sense.translations.clone(),
            forms: Vec::new(),
        }
    }
}

impl CompiledDictionary {
    pub fn serialize(&self) -> Result<AlignedVec<8>> {
        crate::intern::serialize_interned::<_, rkyv::rancor::Error>(self)
            .map_err(Error::InvalidBuffer)
    }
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
    pub(crate) fn entry(&self, term: &str) -> Option<EntryView<'_>> {
        let node = self.terms.get_index_of(term)?;
        Some(EntryView {
            term: self.terms.get_index(node)?.as_str(),
            dictionary: self,
            node,
            payload: self.nodes.get(node)?.entries.first()?,
        })
    }

    pub fn deserialize(&self) -> Result<Dictionary> {
        Ok(Dictionary {
            id: deserialize_archived(&self.id)?,
            name: self.name.as_ref().map(ToString::to_string),
            entries: self
                .entries_in_source_order()?
                .iter()
                .map(EntryView::deserialize)
                .collect::<Result<_>>()?,
        })
    }

    fn entries_in_source_order(&self) -> Result<Vec<EntryView<'_>>> {
        if self.entry_nodes.is_empty() {
            return Ok(self.iter_entries().collect());
        }
        if self.entry_nodes.len() != self.entry_count() {
            return Err(invalid_locator());
        }

        let entry_nodes = self
            .entry_nodes
            .iter()
            .map(|node| node.to_native())
            .collect::<Vec<_>>();
        entry_positions(&entry_nodes, self.nodes.len())?
            .into_iter()
            .map(|(node, position)| {
                Ok(EntryView {
                    term: self.term_at(node)?,
                    dictionary: self,
                    node,
                    payload: self
                        .nodes
                        .get(node)
                        .and_then(|node| node.entries.get(position))
                        .ok_or_else(invalid_locator)?,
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

        // Terms are joined into connected groups, each identified by its root.
        let mut groups = UnionFind::<usize>::new(self.terms.len());
        let mut edges = Vec::new();
        for (entry_index, entry) in self.entries_in_source_order()?.iter().enumerate() {
            for (target, relation) in entry.edges(u32::try_from(entry_index)?)? {
                let term = self.term_at(target)?;
                groups.union(entry.node, target);
                edges.push((
                    entry.node,
                    TermRelationship {
                        source: entry.term,
                        target: term,
                        relation,
                    },
                ));
            }
        }

        Ok(Some(
            edges
                .into_iter()
                .filter(|(node, _)| groups.equiv(*node, start))
                .map(|(_, relationship)| relationship)
                .collect(),
        ))
    }

    fn term_at(&self, node: usize) -> Result<&str> {
        self.terms
            .get_index(node)
            .map(|term| term.as_str())
            .ok_or_else(|| Error::Other("term graph node has no term".into()))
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
