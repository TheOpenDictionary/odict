use super::Bcp47;
use crate::serializable;

serializable! {
  #[derive(Default)]
  #[serde(rename = "translation")]
  pub struct Translation {
    /// Target language as a BCP 47 tag (ADR-0001). Accepts the legacy `@lang`
    /// attribute as a deprecated input alias.
    #[serde(rename = "@bcp47", alias = "@lang")]
    pub bcp47: Bcp47,

    #[serde(rename = "@value")]
    #[rkyv(with = crate::intern::Intern)]
    pub value: String,
  }
}
