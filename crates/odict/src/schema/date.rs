//! A reusable, TEI-`att.datable.w3c`-shaped date (ADR-0006).
//!
//! The human-readable rendering lives in the element text (`value`), the
//! machine-sortable value in the attributes: `@when` for an exact point,
//! `@notBefore`/`@notAfter` for a window, all normalized to proleptic
//! Gregorian ISO 8601. `@cert` marks approximation (circa / 頃 / early–mid–late).
//! Minted once here; reusable by any future dated node (etymon/edition dating).

use crate::{serializable, serializable_enum};

serializable_enum! {
    /// TEI `@cert` (from `att.global.responsibility`): the confidence in a
    /// normalized date. `low` flags a nominal, circa/頃 point. Bounded — no
    /// open tail.
    pub enum Cert {
        High,
        Medium,
        Low,
    }
}

serializable! {
    /// A TEI `att.datable.w3c`-shaped date (ADR-0006). `value` is the verbatim,
    /// source-calendar rendering (never dropped); the attributes are the
    /// best-effort normalized index over it.
    #[derive(Default)]
    #[serde(rename = "date")]
    pub struct Date {
        /// Exact point — proleptic Gregorian ISO 8601.
        #[serde(rename = "@when", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub when: Option<String>,

        /// Range lower bound (ISO 8601 Gregorian).
        #[serde(rename = "@notBefore", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub not_before: Option<String>,

        /// Range upper bound (ISO 8601 Gregorian).
        #[serde(rename = "@notAfter", default, skip_serializing_if = "Option::is_none")]
        #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
        pub not_after: Option<String>,

        /// Confidence in the normalized value (`low` = circa/頃/nominal).
        #[serde(rename = "@cert", default, skip_serializing_if = "Option::is_none")]
        pub cert: Option<Cert>,

        /// The verbatim display date, in the source's own calendar/rendering.
        #[serde(rename = "$text", default)]
        pub value: String,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::de::from_str;

    #[test]
    fn exact_point_when_and_value() {
        let d: Date = from_str(r#"<date when="1988">1988</date>"#).unwrap();
        assert_eq!(d.when.as_deref(), Some("1988"));
        assert_eq!(d.value, "1988");
        assert_eq!(d.not_before, None);
        assert_eq!(d.not_after, None);
        assert_eq!(d.cert, None);
    }

    #[test]
    fn window_with_bounds_and_cert() {
        let d: Date =
            from_str(r#"<date notBefore="0701" notAfter="0800" cert="low">8th c.</date>"#).unwrap();
        assert_eq!(d.when, None);
        assert_eq!(d.not_before.as_deref(), Some("0701"));
        assert_eq!(d.not_after.as_deref(), Some("0800"));
        assert_eq!(d.cert, Some(Cert::Low));
        assert_eq!(d.value, "8th c.");
    }
}
