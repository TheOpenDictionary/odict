//! Etymology relations (ADR-0005): typed provenance/kinship on `<ety>`,
//! grounded in OntoLex lemonEty's structure with a wiktextract-sourced typology
//! valued largely by odict-owned URIs (no datcat registry defines these).
//!
//! The third leaf-pointer twin's two forced extensions (ADR-0005 §catch): the
//! source word is usually neither an entry nor even in this language, so
//! `<etymon>` is the **one relation that carries `@bcp47`** (the source/sibling
//! language) and targets an **external `(bcp47, term)` literal**, not an
//! `EntryRef`. Being external it is a small *container* — it holds its own
//! `<transliteration>`/`<translation>` detail, since there is no node to read.

use crate::serializable;
use crate::serializable_enum;

use super::{Bcp47, Translation};

serializable_enum! {
    /// The provenance typology (ADR-0005), sourced from Wiktionary's etymology
    /// templates (no standard supplies it). Omitted `@kind` = the generic
    /// "derived from / from" floor (≈ wiktextract `der`), mirroring ADR-0004's
    /// omitted-kind. Refinements go to `@qualifier`; non-refining relations
    /// (semantic loan, back-formation, root) to the `Other` tail.
    pub enum EtymonKind {
        Inheritance,
        Borrowing,
        Cognate,
        Calque,
        Doublet,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

impl EtymonKind {
    /// Whether the relation is its own inverse: `cognate`/`doublet` are
    /// symmetric kinship; the rest are directional (descendant ← ancestor).
    pub fn is_symmetric(&self) -> bool {
        matches!(self, Self::Cognate | Self::Doublet)
    }
}

serializable_enum! {
    /// Refines a core `EtymonKind` without losing it (ADR-0005), the shared
    /// `@qualifier` discipline. Per-axis (distinct from Lexical/Semantic
    /// qualifiers). The IS-A test gates membership: a `learned` borrowing still
    /// *is a* borrowing (qualifier), but a semantic loan imports no form, so it
    /// is an `Other`-tail relation, not a qualifier.
    pub enum EtymonQualifier {
        Learned,
        SemiLearned,
        Orthographic,
        Adapted,
        Unadapted,
        PhonoSemantic,
        Partial,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

serializable! {
    /// The source term rendered in another script (ADR-0005): e.g. a Pinyin or
    /// romanization of the etymon. `@bcp47` carries the transliteration
    /// convention as a registered variant subtag (`…-Latn`, `pinyin`, …).
    #[serde(rename = "transliteration")]
    pub struct Transliteration {
        #[serde(rename = "@bcp47")]
        pub bcp47: Bcp47,
        #[serde(rename = "@value")]
        pub value: String,
    }
}

serializable! {
    /// An etymon (ADR-0005): a source/sibling word this entry descends from or
    /// relates to historically. A container (the external target has no node),
    /// carrying its own transliterations and translation glosses.
    #[serde(rename = "etymon")]
    pub struct Etymon {
        /// Omitted = the generic "derived from" relation.
        #[serde(rename = "@kind", default, skip_serializing_if = "Option::is_none")]
        pub kind: Option<EtymonKind>,

        #[serde(rename = "@qualifier", default, skip_serializing_if = "Option::is_none")]
        pub qualifier: Option<EtymonQualifier>,

        /// The source/sibling language (often, but not always, different from
        /// the headword's) — the one relation that carries `@bcp47`.
        #[serde(rename = "@bcp47")]
        pub bcp47: Bcp47,

        /// The source word in its native script — an external literal, not an
        /// `EntryRef` (the library resolves it to an in-dict entry only
        /// opportunistically).
        #[serde(rename = "@term")]
        pub term: String,

        #[serde(rename = "@valueDatcat", default, skip_serializing_if = "Option::is_none")]
        pub value_datcat: Option<String>,

        #[serde(default, rename = "transliteration", skip_serializing_if = "Vec::is_empty")]
        pub transliterations: Vec<Transliteration>,

        #[serde(default, rename = "translation", skip_serializing_if = "Vec::is_empty")]
        pub translations: Vec<Translation>,
    }
}

serializable! {
    /// A descendant (ADR-0005): the inverse (downward) direction, stored **only
    /// when it cannot be generated** — i.e. a cross-language (proxy for
    /// cross-dictionary) descendant odict's reverse index can't reach.
    /// Supplementary and source-populated; mirrors `Etymon`'s shape with a
    /// directional `kind` read inversely.
    #[serde(rename = "descendant")]
    pub struct Descendant {
        #[serde(rename = "@kind", default, skip_serializing_if = "Option::is_none")]
        pub kind: Option<EtymonKind>,

        #[serde(rename = "@qualifier", default, skip_serializing_if = "Option::is_none")]
        pub qualifier: Option<EtymonQualifier>,

        #[serde(rename = "@bcp47")]
        pub bcp47: Bcp47,

        #[serde(rename = "@term")]
        pub term: String,

        #[serde(rename = "@valueDatcat", default, skip_serializing_if = "Option::is_none")]
        pub value_datcat: Option<String>,

        #[serde(default, rename = "transliteration", skip_serializing_if = "Vec::is_empty")]
        pub transliterations: Vec<Transliteration>,

        #[serde(default, rename = "translation", skip_serializing_if = "Vec::is_empty")]
        pub translations: Vec<Translation>,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::de::from_str;

    #[test]
    fn etymon_carries_bcp47_external_term_and_nested_detail() {
        let xml = r#"<etymon kind="borrowing" bcp47="fa-Arab" term="تاجیک">
            <transliteration bcp47="fa-Latn" value="tājīk"/>
            <translation lang="en" value="non-Turk"/>
        </etymon>"#;
        let e: Etymon = from_str(xml).unwrap();
        assert_eq!(e.kind, Some(EtymonKind::Borrowing));
        assert_eq!(e.bcp47.as_str(), "fa-Arab");
        assert_eq!(e.term, "تاجیک");
        assert_eq!(e.transliterations.len(), 1);
        assert_eq!(e.transliterations[0].bcp47.as_str(), "fa-Latn");
        assert_eq!(e.transliterations[0].value, "tājīk");
        assert_eq!(e.translations[0].value, "non-Turk");
    }

    #[test]
    fn omitted_kind_is_the_generic_relation() {
        let e: Etymon = from_str(r#"<etymon bcp47="la" term="aqua"/>"#).unwrap();
        assert_eq!(e.kind, None);
    }

    #[test]
    fn symmetry_classification() {
        assert!(EtymonKind::Cognate.is_symmetric());
        assert!(EtymonKind::Doublet.is_symmetric());
        assert!(!EtymonKind::Borrowing.is_symmetric());
        assert!(!EtymonKind::Inheritance.is_symmetric());
    }

    #[test]
    fn qualifier_refines_borrowing() {
        let e: Etymon =
            from_str(r#"<etymon kind="borrowing" qualifier="learned" bcp47="la" term="opus"/>"#)
                .unwrap();
        assert_eq!(e.kind, Some(EtymonKind::Borrowing));
        assert_eq!(e.qualifier, Some(EtymonQualifier::Learned));
    }
}
