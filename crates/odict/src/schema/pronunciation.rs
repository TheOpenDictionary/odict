use super::{Bcp47, MediaURL};
use crate::serializable;

serializable! {
  pub struct Pronunciation {
    /// BCP 47 / IETF language tag carrying language×notation (ADR-0001).
    /// Non-nullable; defaults to `und`. Accepts the legacy `@kind` attribute
    /// as a deprecated input alias, normalizing the 9 legacy tokens.
    #[serde(rename = "@bcp47", alias = "@kind", default)]
    #[serde(skip_serializing_if = "Bcp47::is_und")]
    pub bcp47: Bcp47,

    #[serde(rename = "@value")]
    #[rkyv(with = crate::intern::Intern)]
    pub value: String,

    #[serde(default, rename = "url")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<MediaURL>,
  }
}
