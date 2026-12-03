use pyo3::prelude::*;

use super::language_tag::LanguageTag;
use super::media_url::MediaURL;

/// A pronunciation entry for a word or etymology.
///
/// Represents how a word is pronounced, labelled by a BCP 47 tag that names
/// both the language and the notation (e.g. `zh-Latn-pinyin`, `en-fonipa`),
/// with optional audio media.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Pronunciation {
    /// The language and notation (e.g. `zh-Latn-pinyin`), or `None`.
    #[pyo3(get)]
    pub lang: Option<LanguageTag>,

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
            lang: p.lang.map(LanguageTag::from),
            value: p.value,
            media: p.media.into_iter().map(|m| m.into()).collect(),
        }
    }
}
