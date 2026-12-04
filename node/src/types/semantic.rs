use napi_derive::napi;

use super::usage::{usage_labels, UsageLabel};

/// A typed meaning relation from a sense to another entry (ADR-0004).
#[napi(object)]
pub struct SenseRelation {
    /// The related entry's headword.
    pub term: String,
    /// `synonym`, `antonym`, `hypernym`, `hyponym`, `holonym`, `meronym`, or a
    /// custom value. `None` means a generic related term.
    pub kind: Option<String>,
    /// A sub-type of `kind`, e.g. `approximate` or `part`.
    pub qualifier: Option<String>,
    /// URI of the relation's data category, if given.
    pub value_datcat: Option<String>,
    /// Where the relation holds, e.g. a dialectal synonym's region.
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
