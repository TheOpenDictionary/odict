use pyo3::prelude::*;

use super::language_tag::LanguageTag;

/// A translation of a word, definition, or example into another language.
#[pyclass(from_py_object)]
#[derive(Debug, Clone)]
pub struct Translation {
    /// The language of the translation.
    #[pyo3(get)]
    pub lang: LanguageTag,

    /// The translated text.
    #[pyo3(get)]
    pub value: String,
}

#[pymethods]
impl Translation {
    #[new]
    pub fn new(lang: &str, value: String) -> PyResult<Self> {
        Ok(Self {
            lang: LanguageTag::new(lang)?,
            value,
        })
    }
}

impl From<odict::schema::Translation> for Translation {
    fn from(t: odict::schema::Translation) -> Self {
        Self {
            lang: t.lang.into(),
            value: t.value,
        }
    }
}
