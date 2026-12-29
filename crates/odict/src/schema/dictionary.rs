use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use std::str::FromStr;

use super::{entry::Entry, id::ID};
use crate::core::validate::{duplicate_terms_message, repeated_terms};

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

/// Hashes what is written to it with 64-bit FNV-1a.
///
/// The hash is stored in compiled dictionaries and in search indexes, so it
/// has to give the same answer in every release. The standard library's
/// hasher doesn't promise that.
struct Fnv1a(u64);

impl std::io::Write for Fnv1a {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Dictionary {
    /// A hash of everything in the dictionary: its ID, its name and its
    /// entries, in order.
    ///
    /// Two dictionaries with the same fingerprint have the same content, as
    /// far as a 64-bit hash can tell. Compiling stores it in the file, so a
    /// compiled dictionary has the fingerprint of its source.
    pub(crate) fn fingerprint(&self) -> crate::Result<u64> {
        let mut hasher = Fnv1a(0xcbf2_9ce4_8422_2325);
        serde_json::to_writer(&mut hasher, self)?;
        Ok(hasher.0)
    }

    pub(crate) fn iter_entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }
}
