use indexmap::IndexSet;

use crate::schema::pronunciation::Pronunciation;
use crate::serializable;

use super::sense::Sense;
use super::{Descendant, Etymon};

pub type SenseSet = IndexSet<Sense>;

serializable! {
  #[derive(Default)]
  #[serde(rename = "ety")]
  pub struct Etymology {
    #[serde(rename = "@id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
    pub id: Option<String>,

    /// The Sino-xenic-style import stratum (ADR-0005): a datcat-valued concept
    /// classification on `<ety>` (a language-independent slot), distinct from
    /// the source `@bcp47` *stage* carried on each etymon.
    #[serde(rename = "@stratum")]
    #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stratum: Option<String>,

    #[serde(default, rename = "pronunciation")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pronunciations: Vec<Pronunciation>,

    /// Typed etymological provenance (ADR-0005): the source/sibling words this
    /// entry descends from or relates to. The typed index complements the
    /// authoritative prose `@description`, never replacing it.
    #[serde(default, rename = "etymon")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub etymons: Vec<Etymon>,

    /// Cross-language descendants (ADR-0005), stored only when the reverse index
    /// cannot generate them (the ungeneratable cross-dictionary case).
    #[serde(default, rename = "descendant")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub descendants: Vec<Descendant>,

    #[serde(rename = "sense", default, with = "senses")]
    pub senses: SenseSet,

    #[serde(rename = "@description")]
    #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
  }
}

mod senses {
    use indexmap::IndexSet;
    use serde::de::Deserializer;
    use serde::ser::Serializer;
    use serde::Deserialize;

    use crate::schema::Sense;

    pub fn serialize<S>(set: &IndexSet<Sense>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_seq(set.iter())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<IndexSet<Sense>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let senses = Vec::<Sense>::deserialize(deserializer)?;
        Ok(senses.into_iter().collect())
    }
}
