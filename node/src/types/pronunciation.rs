use napi_derive::napi;

use super::media_url::MediaURL;

#[napi(object)]
pub struct Pronunciation {
    /// BCP 47 tag carrying language and notation (ADR-0001), e.g. `cmn-Latn-pinyin`.
    pub bcp47: String,
    pub value: String,
    pub media: Vec<MediaURL>,
}

impl From<odict::schema::Pronunciation> for Pronunciation {
    fn from(pronunciation: odict::schema::Pronunciation) -> Self {
        Self {
            bcp47: pronunciation.bcp47.to_string(),
            value: pronunciation.value,
            media: pronunciation
                .media
                .into_iter()
                .map(MediaURL::from)
                .collect(),
        }
    }
}
