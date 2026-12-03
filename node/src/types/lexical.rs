use napi_derive::napi;

use super::{
    morphology::Morphology,
    note::Note,
    usage::{usage_labels, UsageLabel},
};

/// A typed link to a related entry (ADR-0003), formerly `<form>`.
#[napi(object)]
pub struct LexicalRelation {
    pub term: String,
    /// `inflection`, `derivation`, `variant`, `abbreviation`, `compound`,
    /// `homophone`, `homograph`, `homonym`, or a custom value.
    pub kind: Option<String>,
    /// A sub-type of `kind`, e.g. `acronym`.
    pub qualifier: Option<String>,
    /// The related form's own UD features, e.g. `Number=Plur`.
    pub morphology: Option<Morphology>,
    pub usage: Vec<UsageLabel>,
    pub note: Option<Note>,
    pub tags: Vec<String>,
}

impl From<odict::schema::LexicalRelation> for LexicalRelation {
    fn from(l: odict::schema::LexicalRelation) -> Self {
        Self {
            term: l.term.to_string(),
            kind: l.kind.map(|k| k.to_string()),
            qualifier: l.qualifier.map(|q| q.to_string()),
            morphology: l.morphology.map(Into::into),
            usage: usage_labels(l.usage),
            note: l.note.map(Into::into),
            tags: l.tags,
        }
    }
}
