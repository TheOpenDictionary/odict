use pyo3::prelude::*;

use super::{
    morphology::Morphology,
    note::Note,
    usage::{usage_labels, UsageLabel},
};

/// A typed link to a related entry (ADR-0003), formerly `Form`.
///
/// Relates this sense to another entry's headword: an inflected form, a
/// derivation, a spelling variant, an abbreviation, and so on.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct LexicalRelation {
    /// The related entry's headword.
    #[pyo3(get)]
    pub term: String,
    /// `"inflection"`, `"derivation"`, `"variant"`, `"abbreviation"`, `"compound"`,
    /// `"homophone"`, `"homograph"`, `"homonym"`, a custom value, or `None`.
    #[pyo3(get)]
    pub kind: Option<String>,
    /// A sub-type of `kind`, e.g. `"acronym"`.
    #[pyo3(get)]
    pub qualifier: Option<String>,
    /// The related form's own UD features, e.g. `Number=Plur`.
    #[pyo3(get)]
    pub morphology: Option<Morphology>,
    /// Usage labels that apply to the related form (e.g. a regional variant).
    #[pyo3(get)]
    pub usage: Vec<UsageLabel>,
    /// A short note on when the form is used.
    #[pyo3(get)]
    pub note: Option<Note>,
    /// Free-form tags.
    #[pyo3(get)]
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
