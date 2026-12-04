use napi::bindgen_prelude::*;

use odict::schema::DefinitionType;

use super::{
    definition::Definition,
    group::Group,
    lexical::LexicalRelation,
    morphology::Morphology,
    semantic::SenseRelation,
    translation::Translation,
    usage::{usage_labels, UsageLabel},
};

#[napi(object)]
pub struct Sense {
    /// The UD morphology layer (ADR-0002): UPOS, xpos and features.
    pub morphology: Option<Morphology>,
    /// Usage labels (ADR-0003): register, domain, region, …
    pub usage: Vec<UsageLabel>,
    pub lemma: Option<String>,
    pub definitions: Vec<Either<Definition, Group>>,
    pub tags: Vec<String>,
    pub translations: Vec<Translation>,
    /// Typed links to related entries (ADR-0003), formerly `forms`.
    pub lexical: Vec<LexicalRelation>,
    /// Typed meaning relations to other entries (ADR-0004).
    pub semantic: Vec<SenseRelation>,
}

impl From<odict::schema::Sense> for Sense {
    fn from(sense: odict::schema::Sense) -> Self {
        Sense {
            morphology: sense.morphology.map(Into::into),
            usage: usage_labels(sense.usage),
            lemma: sense.lemma.map(|entry_ref| entry_ref.to_string()),
            definitions: sense
                .definitions
                .into_iter()
                .map(|def_type| match def_type {
                    DefinitionType::Definition(def) => Either::A(def.into()),
                    DefinitionType::Group(group) => Either::B(group.into()),
                })
                .collect(),
            tags: sense.tags,
            translations: sense.translations.into_iter().map(|t| t.into()).collect(),
            lexical: sense.lexical.into_iter().map(Into::into).collect(),
            semantic: sense.semantic.into_iter().map(Into::into).collect(),
        }
    }
}
