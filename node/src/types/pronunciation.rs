use napi_derive::napi;

use super::language_tag::LanguageTag;
use super::media_url::MediaURL;

#[napi(object)]
pub struct Pronunciation {
    /// The language and notation, e.g. `zh-Latn-pinyin` (ADR-0001).
    pub lang: Option<LanguageTag>,
    pub value: String,
    pub media: Vec<MediaURL>,
}

impl From<odict::schema::Pronunciation> for Pronunciation {
    fn from(pronunciation: odict::schema::Pronunciation) -> Self {
        Self {
            lang: pronunciation.lang.map(LanguageTag::from),
            value: pronunciation.value,
            media: pronunciation
                .media
                .into_iter()
                .map(MediaURL::from)
                .collect(),
        }
    }
}
