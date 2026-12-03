use indexmap::IndexSet;
use rkyv::deserialize;

use std::str::FromStr;

use crate::{error::Error, intern::serialize_interned, serializable};

use super::{entry::Entry, id::ID, Edition};

pub type EntrySet = IndexSet<Entry>;

serializable! {
  #[derive(Default)]
  #[serde(rename = "dictionary")]
  pub struct Dictionary {
      #[serde(default, rename = "@id")]
      pub id: ID,

      /// The edition this document was canonicalized against (ADR-0000): an
      /// opaque ISO 8601 `YYYY-MM` pinning the standards stack. Omitted ⇒
      /// earliest (resolved via [`Dictionary::resolve_edition`]); the compiler
      /// stamps the resolved edition into the archive.
      #[serde(default, rename = "@edition")]
      #[serde(skip_serializing_if = "Option::is_none")]
      pub edition: Option<Edition>,

      #[serde(rename = "@name")]
      #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
      #[serde(skip_serializing_if = "Option::is_none")]
      pub name: Option<String>,

      #[serde(default, rename = "entry")]
      pub entries: EntrySet
  }
}

impl FromStr for Dictionary {
    fn from_str(xml: &str) -> Result<Self, Self::Err> {
        quick_xml::de::from_str(xml).map_err(|e| crate::Error::Deserialize(e.to_string()))
    }

    type Err = crate::Error;
}

impl Dictionary {
    pub(crate) fn serialize(&self) -> crate::Result<Vec<u8>> {
        let bytes = serialize_interned::<_, rkyv::rancor::Error>(self)?;
        Ok(bytes.to_vec())
    }

    /// Resolve the effective edition (ADR-0000): the declared `@edition`, or the
    /// earliest edition when omitted. Errors if a declared edition is unknown.
    pub fn resolve_edition(&self) -> Result<Edition, super::EditionError> {
        Edition::resolve(self.edition.clone())
    }
}

impl ArchivedDictionary {
    pub fn deserialize(&self) -> crate::Result<Dictionary> {
        let dict: Dictionary = deserialize::<Dictionary, rkyv::rancor::Error>(self)
            .map_err(|e| Error::Deserialize(e.to_string()))?;
        Ok(dict)
    }
}
