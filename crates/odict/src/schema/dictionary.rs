use indexmap::IndexSet;
use serde::Deserialize;

use std::str::FromStr;

use super::{entry::Entry, id::ID};
use crate::{
    core::validate::{duplicate_terms_message, repeated_terms},
    serializable,
};

pub type EntrySet = IndexSet<Entry>;

serializable! {
  #[derive(Default)]
  #[serde(rename = "dictionary")]
  pub struct Dictionary {
    #[serde(default, rename = "@id")]
    pub id: ID,

    #[serde(rename = "@name")]
    #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    #[serde(default, rename = "entry", deserialize_with = "unique_entries")]
    pub entries: EntrySet,
  }
}

/// Reads the entries, and fails if any two share a term.
fn unique_entries<'de, D>(deserializer: D) -> Result<EntrySet, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let entries = Vec::<Entry>::deserialize(deserializer)?;
    let duplicates = repeated_terms(entries.iter().map(|entry| entry.term.as_str()));
    if !duplicates.is_empty() {
        return Err(serde::de::Error::custom(duplicate_terms_message(
            &duplicates,
        )));
    }
    Ok(entries.into_iter().collect())
}

impl FromStr for Dictionary {
    fn from_str(xml: &str) -> Result<Self, Self::Err> {
        quick_xml::de::from_str(xml).map_err(|e| crate::Error::Deserialize(e.to_string()))
    }

    type Err = crate::Error;
}

impl Dictionary {
    pub(crate) fn iter_entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }
}
