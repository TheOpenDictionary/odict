use rkyv::with::{AsBox, MapNiche};

use crate::serializable;

use super::EntryRef;
use super::FormKind;
use super::Morphology;

serializable! {
  #[serde(rename = "form")]
  pub struct Form {
    #[serde(rename = "@kind")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<FormKind>,

    #[serde(rename = "@term")]
    pub term: EntryRef,

    /// The UD morphology layer (ADR-0002) — a form carries features without a
    /// POS (e.g. a plural form's `Number=Plur`).
    #[serde(default, rename = "morphology")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub morphology: Option<Morphology>,

    #[serde(default, rename = "tag")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
  }
}
