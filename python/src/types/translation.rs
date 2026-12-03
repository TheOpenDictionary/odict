use pyo3::prelude::*;

/// A translation of a word, definition, or example into another language.
#[pyclass(from_py_object)]
#[derive(Debug, Clone)]
pub struct Translation {
    /// The target language as a BCP 47 tag (e.g. `"fr"`, `"zh-Hant"`).
    #[pyo3(get)]
    pub bcp47: String,

    /// The translated text.
    #[pyo3(get)]
    pub value: String,
}

#[pymethods]
impl Translation {
    #[new]
    pub fn new(bcp47: String, value: String) -> Self {
        Self { bcp47, value }
    }
}

impl From<odict::schema::Translation> for Translation {
    fn from(t: odict::schema::Translation) -> Self {
        Self {
            bcp47: t.bcp47.to_string(),
            value: t.value,
        }
    }
}
