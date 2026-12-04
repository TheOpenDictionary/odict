use pyo3::prelude::*;

use super::media_url::MediaURL;

/// A pronunciation entry for a word or etymology.
///
/// Represents how a word is pronounced, labelled by a BCP 47 tag that names
/// both the language and the notation (e.g. `cmn-Latn-pinyin`, `en-fonipa`),
/// with optional audio media.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Pronunciation {
    /// The BCP 47 tag carrying language and notation (e.g. `"cmn-Latn-pinyin"`).
    #[pyo3(get)]
    pub bcp47: String,

    /// The pronunciation notation string.
    #[pyo3(get)]
    pub value: String,

    /// Audio media URLs for this pronunciation.
    #[pyo3(get)]
    pub media: Vec<MediaURL>,
}

impl From<odict::schema::Pronunciation> for Pronunciation {
    fn from(p: odict::schema::Pronunciation) -> Self {
        Self {
            bcp47: p.bcp47.to_string(),
            value: p.value,
            media: p.media.into_iter().map(|m| m.into()).collect(),
        }
    }
}
