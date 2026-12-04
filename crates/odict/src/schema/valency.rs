//! Syntactic valency: a `<valency>` container on `<sense>` (ADR-0007).
//!
//! Government (case/adposition/clause marking of arguments) grounded in lemon's
//! synsem module for structure and LexInfo/VerbNet for the role/selection
//! vocabulary — markers reuse UD `Case` (a `String` value, ADR-0002) and
//! `EntryRef` rather than minting. Coarse syntactic role is the child element
//! name (`<subject>`/`<object>`, open tail `<arg role="…">`); object sub-types
//! go to `@qualifier`; the filler type is repeated typed `<selection>` children;
//! the thematic role is `@thematic`.
//!
//! `<selection>` representation: modeled as `Vec<SelectionRestriction>`, a tiny
//! struct wrapping the typed `Selection` enum as `$text` (mirroring
//! `morphology::FeatValue`). quick-xml cannot deserialize a *bare* untagged enum
//! as element text (`data did not match any variant of untagged enum`), but it
//! round-trips fine when the enum is the `$text` field of a struct — the
//! disjunction round-trip test is the arbiter, and it passes with this shape.
//! (Typed enums as *attributes* — `@thematic`/`@qualifier` — need no wrapper.)

use crate::{serializable, serializable_enum};

use super::EntryRef;

serializable_enum! {
    /// Refines a coarse `<object>` into a LexInfo sub-type (ADR-0007), reusing
    /// the ADR-0004 `@qualifier` mechanism: `direct`/`indirect`. `prepositional`
    /// is not written — it is implied by `@adposition`.
    pub enum RoleQualifier {
        Direct,
        Indirect,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

serializable_enum! {
    /// A VerbNet selectional restriction — the filler *type* of an argument
    /// (ADR-0007). Typed (never freeform) so a client can localize
    /// `<selection>human</selection>` from its own catalogue. Disjunction =
    /// multiple `<selection>` children. `Other` tail = must-not-drop.
    pub enum Selection {
        Human,
        Animate,
        Concrete,
        Location,
        Abstract,
        Time,
        Organization,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

serializable_enum! {
    /// A VerbNet thematic role — the semantic role an argument bears (ADR-0007),
    /// carried by `@thematic` (one per argument, theta-criterion). `Other` tail =
    /// must-not-drop.
    pub enum ThematicRole {
        Agent,
        Patient,
        Theme,
        Experiencer,
        Recipient,
        Beneficiary,
        Instrument,
        Location,
        Source,
        Goal,
        Stimulus,
        Cause,
        Attribute,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

serializable! {
    /// A single `<selection>` child wrapping a typed `Selection` as element text
    /// (mirrors `morphology::FeatValue`). The wrapper exists because quick-xml
    /// won't deserialize a bare untagged enum as element text.
    #[serde(rename = "selection")]
    pub struct SelectionRestriction {
        #[serde(rename = "$text")]
        pub value: Selection,
    }
}

serializable! {
    /// The payload of one argument slot (ADR-0007): the governing marker(s), the
    /// filler type(s), and the thematic role. The coarse syntactic role is the
    /// enclosing `ArgumentSlot` variant (element name), not a field here — except
    /// the generic `<arg>` tail, whose syntactic role is in `@role`.
    #[derive(Default)]
    pub struct Argument {
        /// The syntactic role — only used by the generic `<arg>` tail
        /// (oblique/adverbial/predicative). Absent on `<subject>`/`<object>`.
        #[serde(rename = "@role", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub role: Option<String>,

        /// Refines an `<object>` (`direct`/`indirect`); recovers the precise
        /// LexInfo role name at export.
        #[serde(rename = "@qualifier", default, skip_serializing_if = "Option::is_none")]
        pub qualifier: Option<RoleQualifier>,

        /// The governed case — a UD `Case` VALUE as text (e.g. `Dat`),
        /// matching how morphology stores feature values.
        #[serde(rename = "@case", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub case: Option<String>,

        /// The governing adposition (preposition/particle) as an `EntryRef`
        /// (lemon `marker → LexicalEntry`); resolved opportunistically.
        #[serde(rename = "@adposition", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::MapNiche<rkyv::with::AsBox>)]
        pub adposition: Option<EntryRef>,

        /// A clausal-complement marker (`infinitive`, `that`, …).
        #[serde(rename = "@clause", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub clause: Option<String>,

        /// The VerbNet thematic role (one per argument).
        #[serde(rename = "@thematic", default, skip_serializing_if = "Option::is_none")]
        pub thematic: Option<ThematicRole>,

        /// lemon's `optional` boolean (default false = obligatory).
        #[serde(rename = "@optional", default, skip_serializing_if = "std::ops::Not::not")]
        pub optional: bool,

        /// The filler type(s) — typed VerbNet selectional restrictions.
        /// Disjunction = multiple `<selection>` children.
        #[serde(default, rename = "selection", skip_serializing_if = "Vec::is_empty")]
        pub selection: Vec<SelectionRestriction>,
    }
}

impl Argument {
    /// The filler type(s) as typed `Selection` values, in document order.
    pub fn selections(&self) -> Vec<&Selection> {
        self.selection.iter().map(|s| &s.value).collect()
    }
}

serializable! {
    /// One argument of a valency pattern (ADR-0007): the coarse syntactic role is
    /// the element name — `<subject>`/`<object>`, or the open tail `<arg role="…">`
    /// (oblique/adverbial/predicative).
    #[repr(u8)]
    pub enum ArgumentSlot {
        #[serde(rename = "subject")]
        Subject(Argument),
        #[serde(rename = "object")]
        Object(Argument),
        #[serde(rename = "arg")]
        Arg(Argument),
    }
}

impl ArgumentSlot {
    /// The coarse syntactic role: the element name, or the `<arg>` tail's
    /// `@role` (mirrors `UsageChild::category`).
    pub fn role(&self) -> &str {
        match self {
            ArgumentSlot::Subject(_) => "subject",
            ArgumentSlot::Object(_) => "object",
            ArgumentSlot::Arg(a) => a.role.as_deref().unwrap_or("arg"),
        }
    }

    /// The argument payload, regardless of slot kind.
    pub fn argument(&self) -> &Argument {
        match self {
            ArgumentSlot::Subject(a) | ArgumentSlot::Object(a) | ArgumentSlot::Arg(a) => a,
        }
    }
}

serializable! {
    /// One valency *pattern* on a `Sense` (ADR-0007). Repeatable — alternations
    /// (dative shift; "rely on" vs "V that") are separate `<valency>` instances.
    #[derive(Default)]
    #[serde(rename = "valency")]
    pub struct Valency {
        #[serde(rename = "$value", default, skip_serializing_if = "Vec::is_empty")]
        pub arguments: Vec<ArgumentSlot>,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::de::from_str;
    use quick_xml::se::to_string;

    #[test]
    fn object_with_case_and_selection() {
        let xml = r#"<valency><object case="Dat"><selection>human</selection></object></valency>"#;
        let v: Valency = from_str(xml).unwrap();
        assert_eq!(v.arguments.len(), 1);
        match &v.arguments[0] {
            ArgumentSlot::Object(a) => {
                assert_eq!(a.case.as_deref(), Some("Dat"));
                assert_eq!(a.selections(), vec![&Selection::Human]);
            }
            other => panic!("expected object, got {other:?}"),
        }
    }

    #[test]
    fn object_with_adposition_entry_ref() {
        let xml = r#"<valency><object adposition="on"/></valency>"#;
        let v: Valency = from_str(xml).unwrap();
        match &v.arguments[0] {
            ArgumentSlot::Object(a) => {
                assert_eq!(a.adposition.as_deref(), Some("on"));
            }
            other => panic!("expected object, got {other:?}"),
        }
    }

    #[test]
    fn disjunctive_selection_round_trips_typed() {
        let xml = r#"<valency><object><selection>human</selection><selection>concrete</selection></object></valency>"#;
        let v: Valency = from_str(xml).unwrap();
        match &v.arguments[0] {
            ArgumentSlot::Object(a) => {
                assert_eq!(
                    a.selections(),
                    vec![&Selection::Human, &Selection::Concrete]
                );
            }
            other => panic!("expected object, got {other:?}"),
        }
        // Full serialize → deserialize round trip proves typed values survive.
        let serialized = to_string(&v).unwrap();
        let reparsed: Valency = from_str(&serialized).unwrap();
        assert_eq!(reparsed, v);
    }

    #[test]
    fn subject_and_object_with_thematic_roles() {
        let xml = r#"<valency><subject thematic="agent"/><object case="Acc" thematic="theme"/></valency>"#;
        let v: Valency = from_str(xml).unwrap();
        assert_eq!(v.arguments.len(), 2);
        match &v.arguments[0] {
            ArgumentSlot::Subject(a) => assert_eq!(a.thematic, Some(ThematicRole::Agent)),
            other => panic!("expected subject, got {other:?}"),
        }
        match &v.arguments[1] {
            ArgumentSlot::Object(a) => {
                assert_eq!(a.case.as_deref(), Some("Acc"));
                assert_eq!(a.thematic, Some(ThematicRole::Theme));
            }
            other => panic!("expected object, got {other:?}"),
        }
    }

    #[test]
    fn generic_arg_tail_carries_syntactic_role() {
        let xml = r#"<valency><arg role="oblique" case="Loc" thematic="location"/></valency>"#;
        let v: Valency = from_str(xml).unwrap();
        match &v.arguments[0] {
            ArgumentSlot::Arg(a) => {
                assert_eq!(a.role.as_deref(), Some("oblique"));
                assert_eq!(a.case.as_deref(), Some("Loc"));
                assert_eq!(a.thematic, Some(ThematicRole::Location));
            }
            other => panic!("expected arg, got {other:?}"),
        }
        assert_eq!(v.arguments[0].role(), "oblique");
    }

    #[test]
    fn unknown_selection_folds_to_other_never_dropped() {
        let xml = r#"<valency><object><selection>vehicle</selection></object></valency>"#;
        let v: Valency = from_str(xml).unwrap();
        match &v.arguments[0] {
            ArgumentSlot::Object(a) => {
                assert_eq!(
                    a.selections(),
                    vec![&Selection::Other("vehicle".to_string())]
                );
            }
            other => panic!("expected object, got {other:?}"),
        }
    }
}
