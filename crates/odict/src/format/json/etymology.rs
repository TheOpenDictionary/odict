use indexmap::IndexSet;

use serde::Serialize;

use crate::schema::{Descendant, Etymology, Etymon, EtymonKind, EtymonQualifier, Transliteration};

use super::{PronunciationJSON, SenseJSON, TranslationJSON};

/// A transliteration of an etymon (ADR-0005), flattened for JSON.
#[derive(Serialize, PartialEq, Eq)]
pub struct TransliterationJSON {
    pub bcp47: String,
    pub value: String,
}

impl From<Transliteration> for TransliterationJSON {
    fn from(t: Transliteration) -> Self {
        Self {
            bcp47: t.bcp47.as_str().to_string(),
            value: t.value,
        }
    }
}

/// A typed etymological provenance link (ADR-0005), flattened for JSON. Shared
/// shape for `<etymon>` and `<descendant>`.
#[derive(Serialize, PartialEq, Eq)]
pub struct EtymonJSON {
    pub bcp47: String,
    pub term: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<EtymonKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<EtymonQualifier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_datcat: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub transliterations: Vec<TransliterationJSON>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub translations: Vec<TranslationJSON>,
}

impl From<Etymon> for EtymonJSON {
    fn from(e: Etymon) -> Self {
        Self {
            bcp47: e.bcp47.as_str().to_string(),
            term: e.term,
            kind: e.kind,
            qualifier: e.qualifier,
            value_datcat: e.value_datcat,
            transliterations: e.transliterations.into_iter().map(Into::into).collect(),
            translations: e.translations.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Descendant> for EtymonJSON {
    fn from(d: Descendant) -> Self {
        Self {
            bcp47: d.bcp47.as_str().to_string(),
            term: d.term,
            kind: d.kind,
            qualifier: d.qualifier,
            value_datcat: d.value_datcat,
            transliterations: d.transliterations.into_iter().map(Into::into).collect(),
            translations: d.translations.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize, PartialEq, Eq)]
pub struct EtymologyJSON {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub stratum: Option<String>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pronunciations: Vec<PronunciationJSON>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub etymons: Vec<EtymonJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub descendants: Vec<EtymonJSON>,

    #[serde(skip_serializing_if = "indexmap::IndexSet::is_empty")]
    pub senses: IndexSet<SenseJSON>,
}

impl From<Etymology> for EtymologyJSON {
    fn from(etymology: Etymology) -> Self {
        Self {
            id: etymology.id,
            stratum: etymology.stratum,
            pronunciations: etymology
                .pronunciations
                .into_iter()
                .map(Into::into)
                .collect(),
            description: etymology.description,
            etymons: etymology.etymons.into_iter().map(Into::into).collect(),
            descendants: etymology.descendants.into_iter().map(Into::into).collect(),
            senses: etymology.senses.into_iter().map(Into::into).collect(),
        }
    }
}
