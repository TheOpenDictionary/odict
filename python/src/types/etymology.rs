use std::fmt;

use pyo3::prelude::*;

use super::etymon::EtymologicalRelation;
use super::pronunciation::Pronunciation;
use super::sense::Sense;

/// An etymology grouping for a dictionary entry.
///
/// Etymologies group together senses that share a common word origin.
/// Each etymology can have its own pronunciations and description.
#[pyclass(from_py_object)]
#[derive(Clone)]
pub struct Etymology {
    /// Optional identifier for this etymology.
    #[pyo3(get)]
    pub id: Option<String>,
    /// Pronunciations associated with this etymology.
    #[pyo3(get)]
    pub pronunciations: Vec<Pronunciation>,
    /// Optional description of the word origin.
    #[pyo3(get)]
    pub description: Option<String>,
    /// The import stratum, e.g. a Sino-Japanese reading layer (ADR-0005).
    #[pyo3(get)]
    pub stratum: Option<String>,

    /// Where the word came from (ADR-0005).
    #[pyo3(get)]
    pub etymons: Vec<EtymologicalRelation>,

    /// Words in other languages that came from it (ADR-0005).
    #[pyo3(get)]
    pub descendants: Vec<EtymologicalRelation>,

    /// The senses (meanings) under this etymology.
    #[pyo3(get)]
    pub senses: Vec<Sense>,
}

impl fmt::Debug for Etymology {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Etymology")
            .field("id", &self.id)
            .field("pronunciations", &self.pronunciations)
            .field("description", &self.description)
            .field("stratum", &self.stratum)
            .field("etymons", &self.etymons)
            .field("descendants", &self.descendants)
            .field("senses", &self.senses)
            .finish()
    }
}

impl From<odict::schema::Etymology> for Etymology {
    fn from(ety: odict::schema::Etymology) -> Self {
        Self {
            id: ety.id,
            pronunciations: ety.pronunciations.into_iter().map(Into::into).collect(),
            description: ety.description,
            stratum: ety.stratum,
            etymons: ety.etymons.into_iter().map(Into::into).collect(),
            descendants: ety.descendants.into_iter().map(Into::into).collect(),
            senses: ety.senses.into_iter().map(|s| s.into()).collect(),
        }
    }
}
