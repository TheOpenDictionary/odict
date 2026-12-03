//! Lexico-semantic sense relations (ADR-0004): typed relations between
//! *different* lexemes related in *meaning* (synonym/antonym/hypernym/…),
//! grounded in OntoLex `vartrans:SenseRelation` valued by LexInfo.
//!
//! The structural twin of ADR-0003's `<lexical>` (a `kind`+`qualifier`+`term`
//! leaf pointer on a sense) but a **separate element** because it is a distinct
//! OntoLex axis — `SenseRelation` (meaning) vs `LexicalRelation` (form). The
//! relation is **sense-attached** (synonymy is sense-specific) but
//! **entry-targeted** (no source data has sense-granular targets).

use crate::serializable;
use crate::serializable_enum;

use super::{EntryRef, Usage};

serializable_enum! {
    /// The bounded core of semantic relations (ADR-0004) — the six
    /// lexicographically central LexInfo `senseRel` individuals. There is
    /// deliberately **no `related` value**: an omitted `@kind` *is* the generic
    /// relation (LexInfo `relatedTerm`), mirroring `<lexical>`'s `Option<kind>`.
    /// Refinements (`approximateSynonym`, `partMeronym`) go to `@qualifier`, not
    /// here; the `Other` tail carries only non-refining relations.
    pub enum SenseRelationKind {
        Synonym,
        Antonym,
        Hypernym,
        Hyponym,
        Holonym,
        Meronym,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

impl SenseRelationKind {
    /// Whether the relation is its own inverse (LexInfo symmetry). `synonym` and
    /// `antonym` are symmetric; an unknown (`Other`) relation is conservatively
    /// treated as symmetric for inverse generation.
    pub fn is_symmetric(&self) -> bool {
        matches!(self, Self::Synonym | Self::Antonym | Self::Other(_))
    }

    /// The inverse relation kind (ADR-0004 §Symmetry): `hypernym`↔`hyponym`,
    /// `holonym`↔`meronym`; symmetric kinds invert to themselves. Drives the
    /// library's generated reverse index so forward and back can't disagree.
    pub fn inverse(&self) -> SenseRelationKind {
        match self {
            Self::Hypernym => Self::Hyponym,
            Self::Hyponym => Self::Hypernym,
            Self::Holonym => Self::Meronym,
            Self::Meronym => Self::Holonym,
            Self::Synonym => Self::Synonym,
            Self::Antonym => Self::Antonym,
            Self::Other(s) => Self::Other(s.clone()),
        }
    }
}

serializable_enum! {
    /// Refines a core semantic `kind` into a LexInfo sub-type without losing the
    /// coarse relation (ADR-0004): `kind="synonym" qualifier="approximate"`,
    /// `kind="meronym" qualifier="part"`. Per-axis (distinct from
    /// `LexicalQualifier`) so illegal `(kind, qualifier)` pairs stay
    /// unrepresentable. The `(kind, qualifier)` pair recomposes the exact LexInfo
    /// URI via the well-known-values registry.
    pub enum SemanticQualifier {
        Approximate,
        Part,
        Member,
        Substance,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

serializable! {
    /// A typed lexico-semantic relation to another entry (ADR-0004), element
    /// `<semantic>`. A leaf pointer — `@kind` is an attribute (one type per
    /// pointer), unlike `<usage>`'s named-element sub-axes.
    #[serde(rename = "semantic")]
    pub struct SenseRelation {
        /// Omitted = the generic relation (LexInfo `relatedTerm`).
        #[serde(rename = "@kind", default, skip_serializing_if = "Option::is_none")]
        pub kind: Option<SenseRelationKind>,

        /// Refines `kind` into a LexInfo sub-type (shared discipline with
        /// `<lexical>`, but a per-axis qualifier set).
        #[serde(rename = "@qualifier", default, skip_serializing_if = "Option::is_none")]
        pub qualifier: Option<SemanticQualifier>,

        #[serde(rename = "@term")]
        pub term: EntryRef,

        /// Pins an `Other`-tail relation to its data-category URI (must-not-drop).
        #[serde(rename = "@valueDatcat", default, skip_serializing_if = "Option::is_none")]
        pub value_datcat: Option<String>,

        /// The diatopic/register **scope of the relation** (ADR-0004), mirroring
        /// `<lexical>`'s `<usage>`. A dialectal synonym (`怨怪` is the *Hokkien*
        /// word) carries its lect/register here; for an in-dictionary target this
        /// echoes the target's own `<usage>`, but for a dangling target (a
        /// hyper-local lect word that is no headword) it is the *only* home for
        /// that fact — the alternative being a contentless stub entry. Carries
        /// exactly one relation's scope, so it stays a leaf pointer (the `@kind`
        /// attribute is still singular).
        #[serde(default, rename = "usage", skip_serializing_if = "Option::is_none")]
        pub usage: Option<Usage>,
    }
}

impl SenseRelation {
    /// The relation as seen from the target entry pointing back at `source`
    /// (ADR-0004 §Symmetry): the kind inverts, the qualifier rides through
    /// unchanged (`meronym/part` → `holonym/part`). The basis of the generated
    /// reverse index; the inverse stays virtual when the target is a dangling
    /// (out-of-dictionary) headword.
    pub fn inverse(&self, source: EntryRef) -> SenseRelation {
        SenseRelation {
            kind: self.kind.as_ref().map(SenseRelationKind::inverse),
            qualifier: self.qualifier.clone(),
            term: source,
            value_datcat: self.value_datcat.clone(),
            // The relation's diatopic scope holds in both directions (`怨怪` is a
            // Hokkien synonym of X ⇔ X is a Hokkien synonym of `怨怪`).
            usage: self.usage.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::de::from_str;

    #[test]
    fn parses_kind_and_generic_relation() {
        let r: SenseRelation = from_str(r#"<semantic kind="synonym" term="温暖"/>"#).unwrap();
        assert_eq!(r.kind, Some(SenseRelationKind::Synonym));
        assert_eq!(r.term, "温暖".into());

        // omitted @kind = the generic relation (relatedTerm)
        let r: SenseRelation = from_str(r#"<semantic term="ほかほか"/>"#).unwrap();
        assert_eq!(r.kind, None);
    }

    #[test]
    fn inverse_pairs_and_symmetry() {
        assert_eq!(
            SenseRelationKind::Hypernym.inverse(),
            SenseRelationKind::Hyponym
        );
        assert_eq!(
            SenseRelationKind::Meronym.inverse(),
            SenseRelationKind::Holonym
        );
        assert!(SenseRelationKind::Synonym.is_symmetric());
        assert!(!SenseRelationKind::Hypernym.is_symmetric());

        // qualifier rides through the inverse unchanged
        let r = SenseRelation {
            kind: Some(SenseRelationKind::Meronym),
            qualifier: Some(SemanticQualifier::Part),
            term: "hand".into(),
            value_datcat: None,
            usage: None,
        };
        let inv = r.inverse("body".into());
        assert_eq!(inv.kind, Some(SenseRelationKind::Holonym));
        assert_eq!(inv.qualifier, Some(SemanticQualifier::Part));
        assert_eq!(inv.term, "body".into());
    }

    #[test]
    fn qualifier_refines_without_losing_coarse_kind() {
        let r: SenseRelation =
            from_str(r#"<semantic kind="synonym" qualifier="approximate" term="大きい"/>"#)
                .unwrap();
        assert_eq!(r.kind, Some(SenseRelationKind::Synonym));
        assert_eq!(r.qualifier, Some(SemanticQualifier::Approximate));
    }
}
