//! Lexical relations (ADR-0003): odict's typed cross-entry pointer, formerly
//! `<form>`/`Form`. Renamed `<lexical>`/`LexicalRelation` to ground it in
//! OntoLex `vartrans`/LexInfo `LexicalRelation` and retire the collision with
//! TEI's inline `<form>` (an entirely different, inline-realization model).
//!
//! A `<lexical>` is a self-closing typed pointer to another entry by headword.
//! The relation `kind` is deliberately **coarse** — the fine "which" lives on
//! the linked form's own `<morphology>`/`<usage>` (ADR-0002), never restated
//! here — refined only by an optional `@qualifier` for sub-types that are a
//! property *of the relation* itself.

use crate::serializable;
use crate::serializable_enum;

use super::{EntryRef, LexicalQualifier, Morphology, Note, Usage};

serializable_enum! {
    /// The coarse category of a lexical link (ADR-0003), self-interpreting at
    /// the LexInfo/OntoLex version the edition pins. `Conjugation`/`Inflection`
    /// merged into one `Inflection` (verb-vs-other is already in UPOS); gained
    /// `Homophone`/`Homograph`/`Homonym` (LexInfo `lexicalRel` — form/sound
    /// identity, not meaning, so `<lexical>` not `<semantic>`).
    pub enum LexicalKind {
        Inflection,
        Derivation,
        Variant,
        Abbreviation,
        Compound,
        Homophone,
        Homograph,
        Homonym,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

serializable! {
    /// A typed lexical relation to another entry (ADR-0003) — formerly `Form`.
    #[serde(rename = "lexical")]
    pub struct LexicalRelation {
        #[serde(rename = "@kind", default, skip_serializing_if = "Option::is_none")]
        pub kind: Option<LexicalKind>,

        /// Refines `kind` into a LexInfo sub-type (e.g. `abbreviation` +
        /// `acronym`) without losing the coarse relation.
        #[serde(rename = "@qualifier", default, skip_serializing_if = "Option::is_none")]
        pub qualifier: Option<LexicalQualifier>,

        #[serde(rename = "@term")]
        pub term: EntryRef,

        /// The linked form's inline morphology cell (ADR-0002) — an N-cell
        /// paradigm is N lightweight `<lexical>` children, not N entries.
        #[serde(default, rename = "morphology", skip_serializing_if = "Option::is_none")]
        pub morphology: Option<Morphology>,

        /// Per-form usage (e.g. a regional variant's `<geographic>`).
        #[serde(default, rename = "usage", skip_serializing_if = "Option::is_none")]
        pub usage: Option<Usage>,

        /// A short applicability hint (ADR-0003) — never a gloss. The only home
        /// for "when is this spelling used" when the link points at a gloss-less
        /// form (which has no Entry of its own to carry it).
        #[serde(default, rename = "note", skip_serializing_if = "Option::is_none")]
        pub note: Option<Note>,

        #[serde(default, rename = "tag", skip_serializing_if = "Vec::is_empty")]
        pub tags: Vec<String>,
    }
}
