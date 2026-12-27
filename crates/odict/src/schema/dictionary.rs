use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use std::str::FromStr;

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

    #[serde(default, rename = "entry")]
    pub entries: EntrySet,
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
