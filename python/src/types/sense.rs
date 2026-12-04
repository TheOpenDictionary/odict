use either::Either;
use odict::schema::DefinitionType;
use pyo3::prelude::*;

use super::{
    definition::Definition,
    group::Group,
    lexical::LexicalRelation,
    morphology::Morphology,
    semantic::SenseRelation,
    translation::Translation,
    usage::{usage_labels, UsageLabel},
};

/// A word sense — a specific meaning grouped by part of speech.
///
/// Senses represent distinct meanings of a word under a given etymology.
/// Each sense has optional UD morphology (part of speech and features) and
/// contains definitions (or definition groups),
/// along with optional tags, translations, and inflected forms.
#[pyclass(from_py_object)]
#[derive(Debug, Clone)]
pub struct Sense {
    /// The UD morphology layer (ADR-0002): UPOS, xpos and features, or `None`.
    #[pyo3(get)]
    pub morphology: Option<Morphology>,
    /// Usage labels (ADR-0003): register, domain, region, …
    #[pyo3(get)]
    pub usage: Vec<UsageLabel>,
    /// Optional lemma reference linking to another entry.
    #[pyo3(get)]
    pub lemma: Option<String>,
    /// Definitions or definition groups under this sense.
    #[pyo3(get)]
    pub definitions: Vec<Either<Definition, Group>>,
    /// Tags for categorizing or filtering this sense.
    #[pyo3(get)]
    pub tags: Vec<String>,
    /// Translations of this sense into other languages.
    #[pyo3(get)]
    pub translations: Vec<Translation>,
    /// Typed links to related entries (ADR-0003): inflections, derivations,
    /// variants, … (formerly `forms`).
    #[pyo3(get)]
    pub lexical: Vec<LexicalRelation>,
    /// Typed meaning relations to other entries (ADR-0004): synonyms,
    /// antonyms, hypernyms, …
    #[pyo3(get)]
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
                    DefinitionType::Definition(def) => Either::Left(def.into()),
                    DefinitionType::Group(group) => Either::Right(group.into()),
                })
                .collect(),
            tags: sense.tags,
            translations: sense.translations.into_iter().map(|t| t.into()).collect(),
            lexical: sense.lexical.into_iter().map(Into::into).collect(),
            semantic: sense.semantic.into_iter().map(Into::into).collect(),
        }
    }
}
