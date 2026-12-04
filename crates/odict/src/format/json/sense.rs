use std::hash::Hash;

use serde::Serialize;
use structural_convert::StructuralConvert;

use crate::schema::{
    DefinitionType, Morphology, SemanticQualifier, Sense, SenseRelation, SenseRelationKind, Usage,
    UsageChild,
};

use super::{DefinitionJSON, EntryRefJSON, GroupJSON, LexicalRelationJSON, TranslationJSON};

#[derive(Serialize, PartialEq, Eq, StructuralConvert)]
#[convert(from(DefinitionType))]
#[serde(tag = "type")]
pub enum DefinitionTypeJSON {
    #[serde(rename = "group")]
    Group(GroupJSON),

    #[serde(rename = "definition")]
    Definition(DefinitionJSON),
}

/// A language-specific POS slot (ADR-0002 `<xpos>`), flattened for JSON.
#[derive(Serialize, PartialEq, Eq)]
pub struct XposJSON {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    pub value: String,
}

/// A canonical feature (ADR-0002), flattened for JSON.
#[derive(Serialize, PartialEq, Eq)]
pub struct FeatJSON {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    pub values: Vec<String>,
}

/// The UD morphology layer projected onto a clean JSON shape (UPOS as a string,
/// xpos + the canonical feature view) — never the XML `$value`/`@pos` surface.
#[derive(Serialize, PartialEq, Eq)]
pub struct MorphologyJSON {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub xpos: Vec<XposJSON>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<FeatJSON>,
}

impl From<&Morphology> for MorphologyJSON {
    fn from(m: &Morphology) -> Self {
        Self {
            pos: m.pos.map(|p| p.to_string()),
            xpos: m
                .xpos()
                .into_iter()
                .map(|x| XposJSON {
                    scheme: x.scheme.clone(),
                    value: x.value.clone(),
                })
                .collect(),
            features: m
                .feats()
                .into_iter()
                .map(|f| FeatJSON {
                    name: f.name,
                    layer: f.layer,
                    values: f.values,
                })
                .collect(),
        }
    }
}

/// A single usage label (ADR-0003) flattened for JSON.
#[derive(Serialize, PartialEq, Eq)]
pub struct UsageItemJSON {
    pub category: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcp47: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_datcat: Option<String>,
}

/// Flatten a `Usage` container into a list of `(category, value, …)` items.
pub fn usage_items(usage: &Usage) -> Vec<UsageItemJSON> {
    usage
        .children
        .iter()
        .map(|c| {
            let category = c.category().to_string();
            match c {
                UsageChild::Geographic(g) => UsageItemJSON {
                    category,
                    value: g.display.clone(),
                    bcp47: Some(g.bcp47.as_str().to_string()),
                    value_datcat: None,
                },
                UsageChild::Usg(g) => UsageItemJSON {
                    category,
                    value: g.value.clone(),
                    bcp47: None,
                    value_datcat: g.value_datcat.clone(),
                },
                UsageChild::SocioCultural(v)
                | UsageChild::Domain(v)
                | UsageChild::Temporal(v)
                | UsageChild::Frequency(v)
                | UsageChild::Attitude(v)
                | UsageChild::Normativity(v) => UsageItemJSON {
                    category,
                    value: v.value.clone(),
                    bcp47: None,
                    value_datcat: v.value_datcat.clone(),
                },
            }
        })
        .collect()
}

/// A typed semantic relation (ADR-0004) flattened for JSON.
#[derive(Serialize, PartialEq, Eq)]
pub struct SenseRelationJSON {
    pub term: EntryRefJSON,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<SenseRelationKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<SemanticQualifier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_datcat: Option<String>,
}

impl From<SenseRelation> for SenseRelationJSON {
    fn from(rel: SenseRelation) -> Self {
        Self {
            term: rel.term.into(),
            kind: rel.kind,
            qualifier: rel.qualifier,
            value_datcat: rel.value_datcat,
        }
    }
}

#[derive(Serialize, PartialEq, Eq)]
pub struct SenseJSON {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub morphology: Option<MorphologyJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub usage: Vec<UsageItemJSON>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub lemma: Option<EntryRefJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub definitions: Vec<DefinitionTypeJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub translations: Vec<TranslationJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lexical: Vec<LexicalRelationJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub semantic: Vec<SenseRelationJSON>,
}

impl From<Sense> for SenseJSON {
    fn from(sense: Sense) -> Self {
        Self {
            morphology: sense.morphology.as_ref().map(MorphologyJSON::from),
            usage: sense.usage.as_ref().map(usage_items).unwrap_or_default(),
            lemma: sense.lemma.map(Into::into),
            definitions: sense.definitions.into_iter().map(Into::into).collect(),
            tags: sense.tags,
            translations: sense.translations.into_iter().map(Into::into).collect(),
            lexical: sense.lexical.into_iter().map(Into::into).collect(),
            semantic: sense.semantic.into_iter().map(Into::into).collect(),
        }
    }
}

impl Hash for SenseJSON {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.morphology
            .as_ref()
            .and_then(|m| m.pos.as_ref())
            .hash(state);
    }
}
