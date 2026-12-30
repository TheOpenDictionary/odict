use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use std::{path::Path, str::FromStr};

use super::validate::{duplicate_terms_message, repeated_terms};
use super::{entry::Entry, id::ID};

pub type EntrySet = IndexSet<Entry>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "dictionary")]
pub struct Dictionary {
    #[serde(default, rename = "@id")]
    pub id: ID,

    #[serde(rename = "@name")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    #[serde(default, rename = "entry", deserialize_with = "unique_entries")]
    pub entries: EntrySet,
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
    /// Reads a dictionary from an XML file.
    pub fn from_path<P: AsRef<Path>>(path: P) -> crate::Result<Self> {
        Self::from_str(&crate::fs::read_to_string(path)?)
    }

    pub(crate) fn iter_entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }
}
