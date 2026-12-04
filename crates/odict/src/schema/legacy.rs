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

use serde::Deserialize;

use super::{
    DefinitionType, EntryRef, Form, MorphChild, Morphology, Sense, Translation, Upos, Valency, Xpos,
};

/// The `xpos` scheme for values of the removed 117-variant `PartOfSpeech` enum
/// (ADR-0002, "the migrated legacy enum at `…/legacy/v2`").
pub const LEGACY_POS_SCHEME: &str = "https://odict.org/schemes/morphology/legacy/v2";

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

    #[serde(default, rename = "morphology")]
    morphology: Option<Morphology>,
    #[serde(rename = "@lemma", default)]
    lemma: Option<EntryRef>,
    #[serde(default, rename = "$value")]
    definitions: Vec<DefinitionType>,
    #[serde(default, rename = "tag")]
    tags: Vec<String>,
    #[serde(default, rename = "translation")]
    translations: Vec<Translation>,
    #[serde(default, rename = "form")]
    forms: Vec<Form>,
    #[serde(default, rename = "valency")]
    valency: Vec<Valency>,
}

impl From<SenseInput> for Sense {
    fn from(input: SenseInput) -> Self {
        let SenseInput {
            pos,
            morphology,
            lemma,
            definitions,
            tags,
            translations,
            forms,
            valency,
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

        Sense {
            morphology,
            lemma,
            definitions,
            tags,
            translations,
            forms,
            valency,
        }
    }
}
