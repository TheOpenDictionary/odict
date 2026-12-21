use super::LanguageTag;
use crate::serializable;

serializable! {
  #[serde(rename = "translation")]
  pub struct Translation {
    /// The language of the translation (ADR-0001).
    #[serde(rename = "@lang")]
    pub lang: LanguageTag,

    #[serde(rename = "@value")]
    #[rkyv(with = crate::intern::Intern)]
    pub value: String,
  }
}
