use crate::schema::{LexicalKind, LexicalQualifier, LexicalRelation};
use serde::Serialize;

use super::{usage_items, EntryRefJSON, MorphologyJSON, NoteJSON, UsageItemJSON};

/// A typed lexical relation (ADR-0003), formerly `FormJSON`.
#[derive(Serialize, PartialEq, Eq)]
pub struct LexicalRelationJSON {
    pub term: EntryRefJSON,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<LexicalKind>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<LexicalQualifier>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub morphology: Option<MorphologyJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub usage: Vec<UsageItemJSON>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<NoteJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl From<LexicalRelation> for LexicalRelationJSON {
    fn from(rel: LexicalRelation) -> Self {
        Self {
            term: rel.term.into(),
            kind: rel.kind,
            qualifier: rel.qualifier,
            morphology: rel.morphology.as_ref().map(MorphologyJSON::from),
            usage: rel.usage.as_ref().map(usage_items).unwrap_or_default(),
            note: rel.note.map(Into::into),
            tags: rel.tags,
        }
    }
}
