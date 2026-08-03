use std::{
    collections::{HashSet, VecDeque},
    convert::TryFrom,
};

use indexmap::{set::MutableValues, IndexSet};
use petgraph::{graph::NodeIndex, visit::EdgeRef, Directed, Graph};

use crate::{
    schema::{
        DefinitionType, Dictionary, Entry, EntryRef, Etymology, Form, FormKind, MediaURL,
        PartOfSpeech, Pronunciation, Sense, Translation, ID,
    },
    Error, Result,
};

type TermGraph = Graph<NodePayload, Relation, Directed, u32>;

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
pub struct ExperimentalCompiledDictionary {
    pub id: ID,
    pub name: Option<String>,
    pub terms: IndexSet<String>,
    graph: TermGraph,
}

#[derive(Clone, Debug)]
pub struct TermRelationship<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub relation: &'a Relation,
}

graph_serializable! {
    pub struct ExperimentalArchive {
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
        pub rank: Option<u32>,
        pub etymologies: Vec<EtymologyPayload>,
        pub media: Vec<MediaURL>,
    }
}

graph_serializable! {
    pub struct EtymologyPayload {
        pub id: Option<String>,
        pub pronunciations: Vec<Pronunciation>,
        pub senses: Vec<SensePayload>,
        pub description: Option<String>,
    }
}

graph_serializable! {
    pub struct SensePayload {
        pub pos: PartOfSpeech,
        pub definitions: Vec<DefinitionType>,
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
            tags: Vec<String>,
        },
    }
}

impl ExperimentalCompiledDictionary {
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
            graph[source].entries.push(EntryPayload::from_entry(entry));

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

    pub fn graph(&self) -> &TermGraph {
        &self.graph
    }

    pub fn archive(&self) -> Result<ExperimentalArchive> {
        Ok(ExperimentalArchive {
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

    pub fn reconstruct(&self) -> Result<Dictionary> {
        self.archive()?.reconstruct()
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
                    matches!(edge.weight(), Relation::Redirect { .. })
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

pub fn is_serialized_archive(bytes: &[u8]) -> bool {
    bytes.starts_with(ARCHIVE_HEADER)
}

pub(crate) fn deserialize(bytes: &[u8]) -> Result<Option<Dictionary>> {
    let Some(archive) = bytes.strip_prefix(ARCHIVE_HEADER) else {
        return Ok(None);
    };
    let archived = rkyv::access::<ArchivedExperimentalArchive, rkyv::rancor::Error>(archive)?;
    let archive = rkyv::deserialize::<ExperimentalArchive, rkyv::rancor::Error>(archived)?;
    Ok(Some(archive.reconstruct()?))
}

impl EntryPayload {
    fn from_entry(entry: &Entry) -> Self {
        Self {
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
    pub fn from_graph(graph: &TermGraph) -> Result<PortableGraph> {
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

impl ExperimentalArchive {
    pub fn serialize(&self) -> Result<rkyv::util::AlignedVec<8>> {
        crate::intern::serialize_interned::<_, rkyv::rancor::Error>(self)
            .map_err(Error::InvalidBuffer)
    }

    pub fn reconstruct(&self) -> Result<Dictionary> {
        let mut entries = IndexSet::new();
        for (term_index, node) in self.graph.nodes.iter().enumerate() {
            let term = self
                .terms
                .get_index(term_index)
                .ok_or_else(|| Error::Other("term graph node has no term".into()))?;
            for payload in &node.entries {
                entries.insert(Entry {
                    term: term.clone(),
                    see_also: None,
                    etymologies: payload
                        .etymologies
                        .iter()
                        .map(EtymologyPayload::reconstruct)
                        .collect(),
                    media: payload.media.clone(),
                    rank: payload.rank,
                });
            }
        }
        for edge in &self.graph.edges {
            let source_term = self.term_at(edge.source)?.clone();
            let target = EntryRef::new(self.term_at(edge.target)?.clone());
            let entry = entries
                .get_full_mut2(source_term.as_str())
                .map(|(_, entry)| entry)
                .ok_or_else(|| Error::Other("relationship source has no entry".into()))?;
            match &edge.relation {
                Relation::Redirect { .. } => entry.see_also = Some(target),
                Relation::Lemma {
                    etymology_ordinal,
                    sense_ordinal,
                    ..
                } => {
                    Self::sense_mut(entry, *etymology_ordinal, *sense_ordinal)?.lemma =
                        Some(target);
                }
                Relation::Form {
                    etymology_ordinal,
                    sense_ordinal,
                    kind,
                    tags,
                    ..
                } => {
                    Self::sense_mut(entry, *etymology_ordinal, *sense_ordinal)?
                        .forms
                        .push(Form {
                            kind: kind.clone(),
                            term: target,
                            tags: tags.clone(),
                        });
                }
            }
        }
        Ok(Dictionary {
            id: self.id.clone(),
            name: self.name.clone(),
            entries,
        })
    }

    fn term_at(&self, index: u32) -> Result<&String> {
        self.terms
            .get_index(usize::try_from(index)?)
            .ok_or_else(|| Error::Other("term graph edge endpoint is out of range".into()))
    }

    fn sense_mut(entry: &mut Entry, etymology: u32, sense: u32) -> Result<&mut Sense> {
        entry
            .etymologies
            .get_mut(usize::try_from(etymology)?)
            .and_then(|etymology| {
                etymology
                    .senses
                    .get_index_mut2(usize::try_from(sense).ok()?)
            })
            .ok_or_else(|| Error::Other("term graph relationship locator is out of range".into()))
    }
}

impl EtymologyPayload {
    fn reconstruct(&self) -> Etymology {
        Etymology {
            id: self.id.clone(),
            pronunciations: self.pronunciations.clone(),
            senses: self.senses.iter().map(SensePayload::reconstruct).collect(),
            description: self.description.clone(),
        }
    }
}

impl SensePayload {
    fn reconstruct(&self) -> Sense {
        Sense {
            pos: self.pos.clone(),
            lemma: None,
            definitions: self.definitions.clone(),
            tags: self.tags.clone(),
            translations: self.translations.clone(),
            forms: Vec::new(),
        }
    }
}
