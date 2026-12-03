use pyo3::{exceptions::PyValueError, prelude::*};

/// A BCP 47 language tag and its parsed subtags (ADR-0001).
///
/// Names a language and, optionally, the script, region and notation it is
/// written in, e.g. `zh-Latn-pinyin` or `en-fonipa` (IPA).
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct LanguageTag {
    /// The whole tag in canonical casing (e.g. `"zh-Latn-pinyin"`).
    #[pyo3(get)]
    pub tag: String,

    /// The primary language subtag (e.g. `"zh"`).
    #[pyo3(get)]
    pub language: String,

    /// The script subtag (e.g. `"Latn"`), or `None`.
    #[pyo3(get)]
    pub script: Option<String>,

    /// The region subtag (e.g. `"GB"` in `"en-GB"`), or `None`.
    #[pyo3(get)]
    pub region: Option<String>,

    /// The variant subtags, which usually name a notation (e.g. `["pinyin"]`).
    #[pyo3(get)]
    pub variants: Vec<String>,
}

#[pymethods]
impl LanguageTag {
    /// Parses a BCP 47 tag, raising `ValueError` if it is malformed.
    #[new]
    pub fn new(tag: &str) -> PyResult<Self> {
        odict::schema::LanguageTag::parse(tag)
            .map(Self::from)
            .map_err(|e| PyValueError::new_err(format!("invalid language tag {tag:?}: {e}")))
    }

    fn __repr__(&self) -> String {
        format!("LanguageTag('{}')", self.tag)
    }

    fn __str__(&self) -> String {
        self.tag.clone()
    }

    fn __eq__(&self, other: &Self) -> bool {
        self.tag == other.tag
    }
}

impl From<odict::schema::LanguageTag> for LanguageTag {
    fn from(tag: odict::schema::LanguageTag) -> Self {
        let locale = tag.locale();
        Self {
            tag: tag.into(),
            language: locale.id.language.to_string(),
            script: locale.id.script.map(|s| s.to_string()),
            region: locale.id.region.map(|r| r.to_string()),
            variants: locale.id.variants.iter().map(|v| v.to_string()).collect(),
        }
    }
}
