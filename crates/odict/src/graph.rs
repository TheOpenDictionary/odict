//! The relationship graph that backs compiled dictionaries.
//!
//! Every distinct term is a node, whether or not it has an entry of its own, and
//! every `see`, `lemma` and `form` reference is a typed edge between two nodes.
//! [`TermGraph`] builds the graph from a [`Dictionary`], and
//! [`CompiledDictionary`] is the portable layout stored in `.odict` files.

use std::{
    collections::{BTreeSet, HashSet},
    convert::TryFrom,
};

use indexmap::IndexSet;
use petgraph::{graph::NodeIndex, Directed, Graph};
use rkyv::util::AlignedVec;

use crate::{
    preview::PreviewOptions,
    schema::{
        DefinitionType, Dictionary, Entry, EntryRef, Etymology, Form, FormKind, MediaURL,
        PartOfSpeech, Pronunciation, Sense, Translation, ID,
    },
    Error, Result,
};

type ArchivedAdjacency = rkyv::Archived<Vec<Vec<u32>>>;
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
        for edge in self.edges()? {
            let edge = edge?;
            if matches!(edge.relation, ArchivedRelation::Redirect { .. }) {
                return self.dictionary.term_at(edge.target.to_native()).map(Some);
            }
        }
        Ok(None)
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

    fn edges(&self) -> Result<impl Iterator<Item = Result<&'a ArchivedPortableEdge>>> {
        let ordinal = self.payload.ordinal;
        Ok(self
            .dictionary
            .edges(&self.dictionary.graph.outgoing, self.node)?
            .filter(move |edge| {
                edge.as_ref()
                    .map_or(true, |(_, edge)| edge.relation.entry_ordinal() == ordinal)
            })
            .map(|edge| edge.map(|(_, edge)| edge)))
    }

    pub fn deserialize(&self) -> Result<Entry> {
        let payload = self.payload;
        let etymologies: Vec<EtymologyPayload> = deserialize_archived(&payload.etymologies)?;
        let mut see_also = None;
        // Senses are hashed and compared as a whole, so their relationships must be
        // attached before they are collected into a set.
        let mut senses = etymologies
            .iter()
            .map(|etymology| etymology.senses.iter().map(Sense::from).collect())
            .collect::<Vec<Vec<Sense>>>();

        for edge in self.edges()? {
            let edge = edge?;
            let target = EntryRef::new(self.dictionary.term_at(edge.target.to_native())?);
            match &edge.relation {
                ArchivedRelation::Redirect { .. } => see_also = Some(target),
                ArchivedRelation::Lemma {
                    etymology_ordinal,
                    sense_ordinal,
                    ..
                } => {
                    sense_mut(
                        &mut senses,
                        etymology_ordinal.to_native(),
                        sense_ordinal.to_native(),
                    )?
                    .lemma = Some(target);
                }
                ArchivedRelation::Form {
                    etymology_ordinal,
                    sense_ordinal,
                    kind,
                    tags,
                    ..
                } => {
                    sense_mut(
                        &mut senses,
                        etymology_ordinal.to_native(),
                        sense_ordinal.to_native(),
                    )?
                    .forms
                    .push(Form {
                        kind: deserialize_archived(kind)?,
                        term: target,
                        tags: tags.iter().map(|tag| tag.to_string()).collect(),
                    });
                }
            }
        }

        Ok(Entry {
            term: self.term.to_string(),
            see_also,
            etymologies: etymologies
                .into_iter()
                .zip(senses)
                .map(|(etymology, senses)| Etymology {
                    id: etymology.id,
                    pronunciations: etymology.pronunciations,
                    senses: senses.into_iter().collect(),
                    description: etymology.description,
                })
                .collect(),
            media: deserialize_archived(&payload.media)?,
            rank: self.rank(),
        })
    }
}

graph_serializable! {
    #[rkyv(archived = ArchivedDictionary)]
    pub struct CompiledDictionary {
        pub id: ID,
        pub name: Option<String>,
        pub terms: IndexSet<String>,
        pub graph: PortableGraph,
    }
}

graph_serializable! {
    pub struct PortableGraph {
        pub nodes: Vec<NodePayload>,
        pub edges: Vec<PortableEdge>,
        pub outgoing: Vec<Vec<u32>>,
        pub incoming: Vec<Vec<u32>>,
    }
}

graph_serializable! {
    pub struct PortableEdge {
        pub source: u32,
        pub target: u32,
        pub relation: Relation,
    }
}

graph_serializable! {
    pub struct NodePayload {
        pub entries: Vec<EntryPayload>,
    }
}

graph_serializable! {
    pub struct EntryPayload {
        /// Position of the entry in the source dictionary. Relations use it to
        /// identify which of a term's entries they belong to.
        pub ordinal: u32,
        pub rank: Option<u32>,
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
        pub definitions: Vec<DefinitionType>,
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub tags: Vec<String>,
        pub translations: Vec<Translation>,
    }
}

graph_serializable! {
    pub enum Relation {
        Redirect { entry_ordinal: u32 },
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
            #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
            tags: Vec<String>,
        },
    }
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

        for (entry_index, entry) in dictionary.entries.iter().enumerate() {
            let entry_ordinal = u32::try_from(entry_index)?;
            let source = Self::term_node(&terms, &entry.term)?;
            graph[source]
                .entries
                .push(EntryPayload::from_entry(entry_ordinal, entry));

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
        })
    }

    pub fn graph(&self) -> &Relationships {
        &self.graph
    }

    pub fn archive(&self) -> Result<CompiledDictionary> {
        Ok(CompiledDictionary {
            id: self.id.clone(),
            name: self.name.clone(),
            terms: self.terms.clone(),
            graph: PetGraphArchive::from_graph(&self.graph)?,
        })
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

impl EntryPayload {
    fn from_entry(ordinal: u32, entry: &Entry) -> Self {
        Self {
            ordinal,
            rank: entry.rank,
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
            definitions: sense.definitions.clone(),
            tags: sense.tags.clone(),
            translations: sense.translations.clone(),
        }
    }
}

pub struct PetGraphArchive;

impl PetGraphArchive {
    pub fn from_graph(graph: &Relationships) -> Result<PortableGraph> {
        let mut nodes = Vec::with_capacity(graph.node_count());
        for index in graph.node_indices() {
            if index.index() != nodes.len() {
                return Err(Error::Other("term graph node index has a gap".into()));
            }
            nodes.push(graph[index].clone());
        }
        let mut edges = Vec::with_capacity(graph.edge_count());
        for index in graph.edge_indices() {
            let (source, target) = graph
                .edge_endpoints(index)
                .ok_or_else(|| Error::Other("term graph edge has no endpoints".into()))?;
            edges.push(PortableEdge {
                source: u32::try_from(source.index())?,
                target: u32::try_from(target.index())?,
                relation: graph[index].clone(),
            });
        }
        let mut outgoing = vec![Vec::new(); nodes.len()];
        let mut incoming = vec![Vec::new(); nodes.len()];
        for (index, edge) in edges.iter().enumerate() {
            let edge_index = u32::try_from(index)?;
            let source = usize::try_from(edge.source)?;
            let target = usize::try_from(edge.target)?;
            let Some(source_edges) = outgoing.get_mut(source) else {
                return Err(Error::Other(
                    "term graph edge source is out of range".into(),
                ));
            };
            let Some(target_edges) = incoming.get_mut(target) else {
                return Err(Error::Other(
                    "term graph edge target is out of range".into(),
                ));
            };
            source_edges.push(edge_index);
            target_edges.push(edge_index);
        }
        Ok(PortableGraph {
            nodes,
            edges,
            outgoing,
            incoming,
        })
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
            .zip(self.graph.nodes.iter())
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
        self.graph.nodes.iter().map(|node| node.entries.len()).sum()
    }

    /// Gets the first entry for a term. Terms that are only referenced by other
    /// entries have none.
    pub(crate) fn entry(&self, term: &str) -> Option<EntryView<'_>> {
        let node = self.terms.get_index_of(term)?;
        Some(EntryView {
            term: self.terms.get_index(node)?.as_str(),
            dictionary: self,
            node,
            payload: self.graph.nodes.get(node)?.entries.first()?,
        })
    }

    pub fn deserialize(&self) -> Result<Dictionary> {
        let mut entries = self.iter_entries().collect::<Vec<_>>();
        entries.sort_by_key(|entry| entry.payload.ordinal.to_native());

        Ok(Dictionary {
            id: deserialize_archived(&self.id)?,
            name: self.name.as_ref().map(ToString::to_string),
            entries: entries
                .iter()
                .map(EntryView::deserialize)
                .collect::<Result<_>>()?,
        })
    }

    /// Finds every relationship that is reachable from a term, in either
    /// direction. Returns `None` if the dictionary doesn't mention the term.
    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        let Some(start) = self.terms.get_index_of(term) else {
            return Ok(None);
        };

        let mut nodes = HashSet::from([start]);
        let mut pending = vec![start];
        let mut connected = BTreeSet::new();
        while let Some(node) = pending.pop() {
            let outgoing = self.edges(&self.graph.outgoing, node)?;
            let incoming = self.edges(&self.graph.incoming, node)?;
            for edge in outgoing.chain(incoming) {
                let (index, edge) = edge?;
                connected.insert(index);
                for neighbor in [edge.source, edge.target] {
                    let neighbor = usize::try_from(neighbor.to_native())?;
                    if nodes.insert(neighbor) {
                        pending.push(neighbor);
                    }
                }
            }
        }

        connected
            .into_iter()
            .map(|index| {
                let edge = self.edge_at(index)?;
                Ok(TermRelationship {
                    source: self.term_at(edge.source.to_native())?,
                    target: self.term_at(edge.target.to_native())?,
                    relation: deserialize_archived(&edge.relation)?,
                })
            })
            .collect::<Result<Vec<_>>>()
            .map(Some)
    }

    /// Resolves the edges listed for a node in one of the adjacency tables.
    fn edges<'a>(
        &'a self,
        adjacency: &'a ArchivedAdjacency,
        node: usize,
    ) -> Result<impl Iterator<Item = Result<(u32, &'a ArchivedPortableEdge)>>> {
        let indices = adjacency
            .get(node)
            .ok_or_else(|| Error::Other("term graph node has no adjacency".into()))?;
        Ok(indices.iter().map(|index| {
            let index = index.to_native();
            Ok((index, self.edge_at(index)?))
        }))
    }

    fn edge_at(&self, index: u32) -> Result<&ArchivedPortableEdge> {
        self.graph
            .edges
            .get(usize::try_from(index)?)
            .ok_or_else(|| Error::Other("term graph edge is out of range".into()))
    }

    fn term_at(&self, index: u32) -> Result<&str> {
        self.terms
            .get_index(usize::try_from(index)?)
            .map(|term| term.as_str())
            .ok_or_else(|| Error::Other("term graph node has no term".into()))
    }
}

impl ArchivedRelation {
    fn entry_ordinal(&self) -> u32 {
        match self {
            Self::Redirect { entry_ordinal }
            | Self::Lemma { entry_ordinal, .. }
            | Self::Form { entry_ordinal, .. } => entry_ordinal.to_native(),
        }
    }
}

impl From<&SensePayload> for Sense {
    fn from(payload: &SensePayload) -> Self {
        Self {
            pos: payload.pos.clone(),
            lemma: None,
            definitions: payload.definitions.clone(),
            tags: payload.tags.clone(),
            translations: payload.translations.clone(),
            forms: Vec::new(),
        }
    }
}

fn sense_mut(senses: &mut [Vec<Sense>], etymology: u32, sense: u32) -> Result<&mut Sense> {
    senses
        .get_mut(usize::try_from(etymology)?)
        .and_then(|senses| senses.get_mut(usize::try_from(sense).ok()?))
        .ok_or_else(|| Error::Other("term graph relationship locator is out of range".into()))
}

fn deserialize_archived<T>(archived: &T::Archived) -> Result<T>
where
    T: rkyv::Archive,
    T::Archived: rkyv::Deserialize<T, rkyv::api::high::HighDeserializer<rkyv::rancor::Error>>,
{
    rkyv::deserialize::<T, rkyv::rancor::Error>(archived)
        .map_err(|e| Error::Deserialize(e.to_string()))
}
