use pyo3::prelude::*;

use super::Translation;

/// A romanization or other transliteration of a term (ADR-0005).
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Transliteration {
    /// The transliteration's language and notation as a BCP 47 tag.
    #[pyo3(get)]
    pub bcp47: String,
    /// The transliterated text.
    #[pyo3(get)]
    pub value: String,
}

/// A typed etymological link to a word in another language (ADR-0005): an
/// `<etymon>` (where the word came from) or a `<descendant>` (where it went).
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct EtymologicalRelation {
    /// `"inheritance"`, `"borrowing"`, `"cognate"`, `"calque"`, `"doublet"`, …
    /// a custom value, or `None`.
    #[pyo3(get)]
    pub kind: Option<String>,
    /// A sub-type of `kind`, e.g. `"learned"`.
    #[pyo3(get)]
    pub qualifier: Option<String>,
    /// The other word's language (and notation) as a BCP 47 tag.
    #[pyo3(get)]
    pub bcp47: String,
    /// The other word.
    #[pyo3(get)]
    pub term: String,
    /// URI of the relation's data category, if given.
    #[pyo3(get)]
    pub value_datcat: Option<String>,
    /// Transliterations of `term`.
    #[pyo3(get)]
    pub transliterations: Vec<Transliteration>,
    /// Glosses of `term`.
    #[pyo3(get)]
    pub translations: Vec<Translation>,
}

macro_rules! from_relation {
    ($src:ty) => {
        impl From<$src> for EtymologicalRelation {
            fn from(e: $src) -> Self {
                Self {
                    kind: e.kind.map(|k| k.to_string()),
                    qualifier: e.qualifier.map(|q| q.to_string()),
                    bcp47: e.bcp47.to_string(),
                    term: e.term,
                    value_datcat: e.value_datcat,
                    transliterations: e
                        .transliterations
                        .into_iter()
                        .map(|t| Transliteration {
                            bcp47: t.bcp47.to_string(),
                            value: t.value,
                        })
                        .collect(),
                    translations: e.translations.into_iter().map(Into::into).collect(),
                }
            }
        }
    };
}

from_relation!(odict::schema::Etymon);
from_relation!(odict::schema::Descendant);
