use super::{LanguageTag, MediaURL};
use crate::serializable;

serializable! {
  pub struct Pronunciation {
    /// The language and notation of the pronunciation, e.g. `zh-Latn-pinyin`
    /// or `en-fonipa` (IPA) (ADR-0001).
    #[serde(default, rename = "@lang")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<LanguageTag>,

    #[serde(rename = "@value")]
    #[rkyv(with = crate::intern::Intern)]
    pub value: String,

    #[serde(default, rename = "url")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<MediaURL>,
  }
}
