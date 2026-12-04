use pyo3::prelude::*;

use super::usage::{usage_labels, UsageLabel};

/// A typed meaning relation from a sense to another entry (ADR-0004).
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct SenseRelation {
    /// The related entry's headword.
    #[pyo3(get)]
    pub term: String,
    /// `synonym`, `antonym`, `hypernym`, `hyponym`, `holonym`, `meronym`, or a
    /// custom value. `None` means a generic related term.
    #[pyo3(get)]
    pub kind: Option<String>,
    /// A sub-type of `kind`, e.g. `approximate` or `part`.
    #[pyo3(get)]
    pub qualifier: Option<String>,
    /// URI of the relation's data category, if given.
    #[pyo3(get)]
    pub value_datcat: Option<String>,
    /// Where the relation holds, e.g. a dialectal synonym's region.
    #[pyo3(get)]
    pub usage: Vec<UsageLabel>,
}

impl From<odict::schema::SenseRelation> for SenseRelation {
    fn from(r: odict::schema::SenseRelation) -> Self {
        Self {
            term: r.term.to_string(),
            kind: r.kind.map(|k| k.to_string()),
            qualifier: r.qualifier.map(|q| q.to_string()),
            value_datcat: r.value_datcat,
            usage: usage_labels(r.usage),
        }
    }
}
