//! The relationship graph that backs compiled dictionaries.
//!
//! Every distinct term is a node, whether or not it has an entry of its own, and
//! every `see`, `lemma` and `form` reference is a typed edge between two nodes.
//! [`TermGraph`] builds the graph from a [`Dictionary`], and
//! [`CompiledDictionary`] is the portable layout stored in `.odict` files.

use std::{
    collections::{HashSet, VecDeque},
    convert::TryFrom,
};

use indexmap::IndexSet;
use petgraph::{graph::NodeIndex, visit::EdgeRef, Directed, Graph};

use crate::{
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
}

#[derive(Clone, Debug)]
pub struct TermRelationship<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub relation: &'a Relation,
}

graph_serializable! {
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

    pub fn serialize(&self) -> Result<Vec<u8>> {
        let archive = self.archive()?.serialize()?;
        let mut bytes = Vec::with_capacity(ARCHIVE_HEADER.len() + archive.len());
        bytes.extend_from_slice(ARCHIVE_HEADER);
        bytes.extend_from_slice(&archive);
        Ok(bytes)
    }

    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        let Some(index) = self.terms.get_index_of(term) else {
            return Ok(None);
        };

        let start = NodeIndex::new(index);
        let mut nodes = HashSet::from([start]);
        let mut pending = VecDeque::from([start]);
        while let Some(node) = pending.pop_front() {
            for neighbor in self.graph.neighbors_undirected(node) {
                if nodes.insert(neighbor) {
                    pending.push_back(neighbor);
                }
            }
        }

        self.graph
            .edge_references()
            .filter(|edge| nodes.contains(&edge.source()) && nodes.contains(&edge.target()))
            .map(|edge| {
                let source = self
                    .terms
                    .get_index(edge.source().index())
                    .ok_or_else(|| Error::Other("term graph edge source is out of range".into()))?;
                let target = self
                    .terms
                    .get_index(edge.target().index())
                    .ok_or_else(|| Error::Other("term graph edge target is out of range".into()))?;
                Ok(TermRelationship {
                    source,
                    target,
                    relation: edge.weight(),
                })
            })
            .collect::<Result<Vec<_>>>()
            .map(Some)
    }

    pub fn resolve_exact(
        &self,
        query: &str,
        follow: bool,
        insensitive: bool,
    ) -> Result<Option<&EntryPayload>> {
        let index = self.terms.get_index_of(query).or_else(|| {
            insensitive
                .then(|| self.terms.get_index_of(&query.to_lowercase()))
                .flatten()
        });
        let Some(index) = index else {
            return Ok(None);
        };

        let mut current = u32::try_from(index)?;
        let mut visited = HashSet::new();
        loop {
            let node = self
                .graph
                .node_weight(NodeIndex::new(usize::try_from(current)?))
                .ok_or_else(|| Error::Other("term graph node is out of range".into()))?;
            let Some(entry) = node.entries.first() else {
                return Ok(None);
            };
            if !follow || !entry.etymologies.is_empty() {
                return Ok(Some(entry));
            }
            let redirect = self
                .graph
                .edges(NodeIndex::new(usize::try_from(current)?))
                .find_map(|edge| {
                    matches!(edge.weight(), Relation::Redirect { entry_ordinal } if *entry_ordinal == entry.ordinal)
                        .then(|| u32::try_from(edge.target().index()).ok())
                        .flatten()
                });
            let Some(next) = redirect else {
                return Ok(Some(entry));
            };
            if !visited.insert(current) {
                return Err(Error::RedirectLoop(
                    self.terms
                        .get_index(usize::try_from(current)?)
                        .cloned()
                        .unwrap_or_default(),
                ));
            }
            current = next;
        }
    }

    fn term_node(terms: &IndexSet<String>, term: &str) -> Result<NodeIndex<u32>> {
        let index = terms
            .get_index_of(term)
            .ok_or_else(|| Error::Other(format!("missing term graph node: {term}")))?;
        Ok(NodeIndex::new(u32::try_from(index)? as usize))
    }
}

pub(crate) fn deserialize(bytes: &[u8]) -> Result<Dictionary> {
    let archive = bytes
        .strip_prefix(ARCHIVE_HEADER)
        .ok_or(Error::UnsupportedLayout)?;
    let archived = rkyv::access::<ArchivedCompiledDictionary, rkyv::rancor::Error>(archive)?;
    archived.reconstruct()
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
    pub fn serialize(&self) -> Result<rkyv::util::AlignedVec<8>> {
        crate::intern::serialize_interned::<_, rkyv::rancor::Error>(self)
            .map_err(Error::InvalidBuffer)
    }
}

impl ArchivedCompiledDictionary {
    pub fn reconstruct(&self) -> Result<Dictionary> {
        let mut entries = Vec::new();
        for (node_index, node) in self.graph.nodes.iter().enumerate() {
            for payload in node.entries.iter() {
                entries.push((
                    payload.ordinal.to_native(),
                    self.reconstruct_entry(node_index, payload)?,
                ));
            }
        }
        entries.sort_by_key(|(ordinal, _)| *ordinal);

        Ok(Dictionary {
            id: deserialize_archived(&self.id)?,
            name: self.name.as_ref().map(ToString::to_string),
            entries: entries.into_iter().map(|(_, entry)| entry).collect(),
        })
    }

    fn reconstruct_entry(&self, node: usize, payload: &ArchivedEntryPayload) -> Result<Entry> {
        let etymologies: Vec<EtymologyPayload> = deserialize_archived(&payload.etymologies)?;
        let mut see_also = None;
        // Senses are hashed and compared as a whole, so their relationships must be
        // attached before they are collected into a set.
        let mut senses = etymologies
            .iter()
            .map(|etymology| etymology.senses.iter().map(Sense::from).collect())
            .collect::<Vec<Vec<Sense>>>();

        for edge in self.outgoing_edges(node)? {
            let edge = edge?;
            if edge.relation.entry_ordinal() != payload.ordinal.to_native() {
                continue;
            }
            let target = EntryRef::new(self.term_at(edge.target.to_native())?);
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
            term: self.term_at(u32::try_from(node)?)?.to_string(),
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
            rank: payload.rank.as_ref().map(|rank| rank.to_native()),
        })
    }

    fn outgoing_edges(
        &self,
        node: usize,
    ) -> Result<impl Iterator<Item = Result<&ArchivedPortableEdge>>> {
        let indices = self
            .graph
            .outgoing
            .get(node)
            .ok_or_else(|| Error::Other("term graph node has no adjacency".into()))?;
        Ok(indices.iter().map(|index| {
            self.graph
                .edges
                .get(usize::try_from(index.to_native())?)
                .ok_or_else(|| Error::Other("term graph edge is out of range".into()))
        }))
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
