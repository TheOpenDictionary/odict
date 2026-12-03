//! Deprecated input spellings, kept so pre-ADR sources keep compiling.
//!
//! This is step 1 of ADR-0000's deprecation lifecycle: the old spelling is
//! accepted as *input only*. It never appears in output and never changes the
//! rkyv layout, so archives are unaffected. A later edition removes it. Every
//! alias lives in this one module so that removing them is a single deletion.
//!
//! - `<sense pos="…">` (pre ADR-0002) → `<sense><morphology pos="…">`. Tokens
//!   that don't map to a UPOS are kept verbatim as an `<xpos>` in odict's
//!   legacy-enum scheme (must-not-drop).
//! - `<form kind="…" term="…">` (pre ADR-0003) → `<lexical …>`. The old
//!   `FormKind` values that were really morphology become `inflection` plus the
//!   UD feature they named (`plural` → `Number=Plur`, …, per ADR-0002).

use serde::de::IntoDeserializer;
use serde::Deserialize;

use super::{
    DefinitionType, EntryRef, FeatValue, LexicalKind, LexicalRelation, MorphChild, Morphology,
    Sense, SenseRelation, Translation, Upos, Usage, Xpos,
};

/// The `xpos` scheme for values of the removed 117-variant `PartOfSpeech` enum
/// (ADR-0002, "the migrated legacy enum at `…/legacy/v2`").
pub const LEGACY_POS_SCHEME: &str = "https://odict.org/schemes/morphology/legacy/v2";

/// The pre-ADR-0003 `<form>` element.
#[derive(Deserialize)]
pub(crate) struct LegacyForm {
    #[serde(rename = "@kind", default)]
    kind: Option<String>,
    #[serde(rename = "@term")]
    term: EntryRef,
    #[serde(rename = "tag", default)]
    tags: Vec<String>,
}

impl From<LegacyForm> for LexicalRelation {
    fn from(form: LegacyForm) -> Self {
        let feature = |child: fn(FeatValue) -> MorphChild, value: &str| Morphology {
            pos: None,
            children: vec![child(FeatValue {
                layer: None,
                value: value.to_string(),
            })],
        };

        let (kind, morphology) = match form.kind.as_deref().map(str::to_ascii_lowercase) {
            None => (None, None),
            Some(k) => match k.as_str() {
                "conjugation" | "inflection" => (Some(LexicalKind::Inflection), None),
                "plural" => (
                    Some(LexicalKind::Inflection),
                    Some(feature(MorphChild::Number, "Plur")),
                ),
                "singular" => (
                    Some(LexicalKind::Inflection),
                    Some(feature(MorphChild::Number, "Sing")),
                ),
                "comparative" => (
                    Some(LexicalKind::Inflection),
                    Some(feature(MorphChild::Degree, "Cmp")),
                ),
                "superlative" => (
                    Some(LexicalKind::Inflection),
                    Some(feature(MorphChild::Degree, "Sup")),
                ),
                other => {
                    let de: serde::de::value::StrDeserializer<serde::de::value::Error> =
                        other.into_deserializer();
                    (LexicalKind::deserialize(de).ok(), None)
                }
            },
        };

        LexicalRelation {
            kind,
            qualifier: None,
            term: form.term,
            morphology,
            usage: None,
            note: None,
            tags: form.tags,
        }
    }
}

/// Maps a legacy `<sense pos>` token onto a `<morphology>`.
fn legacy_pos(token: &str) -> Morphology {
    let pos = Upos::parse_lenient(token);
    let mut children = Vec::new();
    if pos == Upos::X && !token.trim().eq_ignore_ascii_case("x") {
        children.push(MorphChild::Xpos(Xpos {
            scheme: Some(LEGACY_POS_SCHEME.to_string()),
            value: token.trim().to_string(),
        }));
    }
    Morphology {
        pos: Some(pos),
        children,
    }
}

/// `Sense` as read from source: the current shape plus the deprecated inputs.
/// Destructured exhaustively below, so adding a field to `Sense` without adding
/// it here is a compile error.
#[derive(Deserialize)]
pub(crate) struct SenseInput {
    #[serde(rename = "@pos", default)]
    pos: Option<String>,
    #[serde(rename = "form", default)]
    forms: Vec<LegacyForm>,

    #[serde(default, rename = "morphology")]
    morphology: Option<Morphology>,
    #[serde(default, rename = "usage")]
    usage: Option<Usage>,
    #[serde(rename = "@lemma", default)]
    lemma: Option<EntryRef>,
    #[serde(default, rename = "$value")]
    definitions: Vec<DefinitionType>,
    #[serde(default, rename = "tag")]
    tags: Vec<String>,
    #[serde(default, rename = "translation")]
    translations: Vec<Translation>,
    #[serde(default, rename = "lexical")]
    lexical: Vec<LexicalRelation>,
    #[serde(default, rename = "semantic")]
    semantic: Vec<SenseRelation>,
}

impl From<SenseInput> for Sense {
    fn from(input: SenseInput) -> Self {
        let SenseInput {
            pos,
            forms,
            morphology,
            usage,
            lemma,
            definitions,
            tags,
            translations,
            mut lexical,
            semantic,
        } = input;

        // An explicit <morphology> wins; the legacy attribute only fills a gap.
        let morphology = match (morphology, pos) {
            (Some(mut m), Some(p)) if m.pos.is_none() => {
                let legacy = legacy_pos(&p);
                m.pos = legacy.pos;
                m.children.splice(0..0, legacy.children);
                Some(m)
            }
            (None, Some(p)) => Some(legacy_pos(&p)),
            (m, _) => m,
        };
        lexical.extend(forms.into_iter().map(LexicalRelation::from));

        Sense {
            morphology,
            usage,
            lemma,
            definitions,
            tags,
            translations,
            lexical,
            semantic,
        }
    }
}
