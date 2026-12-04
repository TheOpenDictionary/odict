use internal::ToEnumWrapper;
use pyo3::prelude::*;

use super::{enums::EnumWrapper, morphology::Morphology};

/// An inflected or alternate form of a word.
///
/// Forms represent morphological variants such as plurals, conjugations,
/// or other inflections.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Form {
    /// The inflected form text.
    #[pyo3(get)]
    pub term: String,

    /// The kind of form (e.g. plural, past tense), or `None`.
    #[pyo3(get, set)]
    pub kind: Option<EnumWrapper>,

    /// The form's UD features (ADR-0002), e.g. `Number=Plur`, or `None`.
    #[pyo3(get)]
    pub morphology: Option<Morphology>,

    /// Tags for categorizing this form.
    #[pyo3(get)]
    pub tags: Vec<String>,
}

impl From<odict::schema::Form> for Form {
    fn from(form: odict::schema::Form) -> Self {
        Self {
            term: form.term.to_string(),
            kind: form.kind.map(|k| k.to_enum_wrapper().into()),
            morphology: form.morphology.map(Into::into),
            tags: form.tags,
        }
    }
}
