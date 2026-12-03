//! Dated, sourced evidence on `<definition>` (ADR-0006): the flattened
//! `frac:Attestation` (+ its `frac:Citation` inlined as `source`/`witness`).
//!
//! `<attested>` pairs an optional dated + sourced quotation *around* an
//! `Example`. The bare first-attestation (a date + source, no quote) and the
//! full citation (date + `<example>`) are the same construct — differing only
//! by whether an inner `<example>` is present. "First attestation" is derived
//! (`min(when)`), never a flagged slot.

use rkyv::with::{AsBox, MapNiche};

use crate::serializable;

use super::{Date, Example};

serializable! {
    /// A dated, sourced attestation/citation on a `Definition` (ADR-0006).
    #[derive(Default)]
    #[serde(rename = "attested")]
    pub struct Attestation {
        /// Stable `@id`, like `<definition>`/`<note>`.
        #[serde(rename = "@id", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub id: Option<String>,

        /// The bibliographic citation, verbatim (`frac:Citation`, flattened).
        #[serde(rename = "@source", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub source: Option<String>,

        /// The specific edition/manuscript the quote is drawn from.
        #[serde(rename = "@witness", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub witness: Option<String>,

        /// The (sortable) attestation date.
        #[serde(default, rename = "date", skip_serializing_if = "Option::is_none")]
        #[rkyv(with = MapNiche<AsBox>)]
        pub date: Option<Date>,

        /// The quotation (reuses `Example`); absent for a bare first-date.
        #[serde(default, rename = "example", skip_serializing_if = "Option::is_none")]
        #[rkyv(with = MapNiche<AsBox>)]
        pub example: Option<Example>,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::de::from_str;

    #[test]
    fn bare_first_date_without_example() {
        let xml =
            r#"<attested source="OED"><date when="1480" cert="low">ca. 1480</date></attested>"#;
        let a: Attestation = from_str(xml).unwrap();
        assert_eq!(a.source.as_deref(), Some("OED"));
        let date = a.date.expect("date present");
        assert_eq!(date.when.as_deref(), Some("1480"));
        assert_eq!(date.value, "ca. 1480");
        assert!(a.example.is_none());
    }

    #[test]
    fn full_citation_with_date_and_example() {
        let xml = r#"<attested source="1988, Andrew Radford, Transformational grammar, Cambridge University Press, page 339"><date when="1988"/><example value="Traditional dictionaries such as Hornby's (1974) …"/></attested>"#;
        let a: Attestation = from_str(xml).unwrap();
        assert_eq!(
            a.source.as_deref(),
            Some("1988, Andrew Radford, Transformational grammar, Cambridge University Press, page 339")
        );
        assert_eq!(a.date.expect("date present").when.as_deref(), Some("1988"));
        let example = a.example.expect("example present");
        assert_eq!(
            example.value,
            "Traditional dictionaries such as Hornby's (1974) …"
        );
    }

    #[test]
    fn witness_is_its_own_field() {
        let xml = r#"<attested source="日本書紀" witness="熱田本訓"><date when="0720">720</date></attested>"#;
        let a: Attestation = from_str(xml).unwrap();
        assert_eq!(a.source.as_deref(), Some("日本書紀"));
        assert_eq!(a.witness.as_deref(), Some("熱田本訓"));
    }
}
