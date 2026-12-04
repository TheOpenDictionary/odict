use napi::bindgen_prelude::*;

use odict::schema::DefinitionType;

use super::{
    definition::Definition, form::Form, group::Group, morphology::Morphology,
    translation::Translation, valency::Valency,
};

#[napi(object)]
pub struct Sense {
    /// The UD morphology layer (ADR-0002): UPOS, xpos and features.
    pub morphology: Option<Morphology>,
    pub lemma: Option<String>,
    pub definitions: Vec<Either<Definition, Group>>,
    pub tags: Vec<String>,
    pub translations: Vec<Translation>,
    pub forms: Vec<Form>,
    /// Valency patterns (ADR-0007): governed arguments and their marking.
    pub valency: Vec<Valency>,
}

impl From<odict::schema::Sense> for Sense {
    fn from(sense: odict::schema::Sense) -> Self {
        Sense {
            morphology: sense.morphology.map(Into::into),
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
            forms: sense.forms.into_iter().map(|f| f.into()).collect(),
            valency: sense.valency.into_iter().map(Into::into).collect(),
        }
    }
}
