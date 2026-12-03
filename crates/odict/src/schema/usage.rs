//! Lexicographic usage labels (ADR-0003): the `<usage>` container, a sibling of
//! `<morphology>`, structured by **TEI Lex-0**'s curated `@type` sub-axes and
//! valued by **LexInfo** (addressed by `@valueDatcat` URI).
//!
//! Mirrors ADR-0002's shape: known sub-axes serialize as named-element sugar
//! (`<socioCultural>`, `<domain>`, …) over one open model; the open tail uses
//! generic `<usg type="…">`. `<geographic>` is the one inverted axis — its
//! `@bcp47` is authoritative (it has IANA, a machine vocabulary the others
//! lack) and the element text is an optional display label.

use crate::{serializable, serializable_enum};

use super::Bcp47;

serializable! {
    /// A usage value with an optional `@valueDatcat` (LexInfo/CCR URI). For a
    /// known value the bare text resolves via odict's well-known-values
    /// registry, so `@valueDatcat` is only needed to pin an open-tail value.
    #[derive(Default)]
    pub struct UsageValue {
        #[serde(rename = "@valueDatcat", default, skip_serializing_if = "Option::is_none")]
        pub value_datcat: Option<String>,
        #[serde(rename = "$text", default)]
        pub value: String,
    }
}

serializable! {
    /// Diatopic usage (ADR-0003): `@bcp47` is authoritative for matching
    /// ("filter by region" = subtag membership); the text is an optional
    /// human-readable display label (and the only readable form for a
    /// private-use tail like `und-x-gl-…`).
    #[serde(rename = "geographic")]
    pub struct Geographic {
        #[serde(rename = "@bcp47")]
        pub bcp47: Bcp47,
        #[serde(rename = "$text", default, skip_serializing_if = "String::is_empty")]
        pub display: String,
    }
}

serializable! {
    /// The open-tail generic usage marker `<usg type="…">` for an unknown
    /// sub-axis (must-not-drop).
    #[serde(rename = "usg")]
    pub struct GenericUsage {
        #[serde(rename = "@type")]
        pub r#type: String,
        #[serde(rename = "@valueDatcat", default, skip_serializing_if = "Option::is_none")]
        pub value_datcat: Option<String>,
        #[serde(rename = "$text", default)]
        pub value: String,
    }
}

serializable! {
    /// One child of `<usage>`: a known TEI Lex-0 sub-axis (named-element sugar),
    /// `<geographic>`, or a generic `<usg>`.
    #[repr(u8)]
    pub enum UsageChild {
        #[serde(rename = "socioCultural")]
        SocioCultural(UsageValue),
        #[serde(rename = "domain")]
        Domain(UsageValue),
        #[serde(rename = "temporal")]
        Temporal(UsageValue),
        #[serde(rename = "frequency")]
        Frequency(UsageValue),
        #[serde(rename = "attitude")]
        Attitude(UsageValue),
        #[serde(rename = "normativity")]
        Normativity(UsageValue),
        #[serde(rename = "geographic")]
        Geographic(Geographic),
        #[serde(rename = "usg")]
        Usg(GenericUsage),
    }
}

impl UsageChild {
    /// The TEI Lex-0 sub-axis name (its `@type` / element name).
    pub fn category(&self) -> &str {
        match self {
            UsageChild::SocioCultural(_) => "socioCultural",
            UsageChild::Domain(_) => "domain",
            UsageChild::Temporal(_) => "temporal",
            UsageChild::Frequency(_) => "frequency",
            UsageChild::Attitude(_) => "attitude",
            UsageChild::Normativity(_) => "normativity",
            UsageChild::Geographic(_) => "geographic",
            UsageChild::Usg(g) => g.r#type.as_str(),
        }
    }
}

serializable! {
    /// The usage axis (ADR-0003) on a `Sense` or `LexicalRelation`.
    #[derive(Default)]
    #[serde(rename = "usage")]
    pub struct Usage {
        #[serde(rename = "$value", default, skip_serializing_if = "Vec::is_empty")]
        pub children: Vec<UsageChild>,
    }
}

impl Usage {
    /// The text values declared under a given sub-axis (e.g. all `<domain>`s),
    /// in document order.
    pub fn values(&self, category: &str) -> Vec<&str> {
        self.children
            .iter()
            .filter(|c| c.category() == category)
            .map(|c| match c {
                UsageChild::Geographic(g) => g.display.as_str(),
                UsageChild::Usg(g) => g.value.as_str(),
                UsageChild::SocioCultural(v)
                | UsageChild::Domain(v)
                | UsageChild::Temporal(v)
                | UsageChild::Frequency(v)
                | UsageChild::Attitude(v)
                | UsageChild::Normativity(v) => v.value.as_str(),
            })
            .collect()
    }

    /// The diatopic (`<geographic>`) labels — `@bcp47` is authoritative.
    pub fn geographic(&self) -> Vec<&Geographic> {
        self.children
            .iter()
            .filter_map(|c| match c {
                UsageChild::Geographic(g) => Some(g),
                _ => None,
            })
            .collect()
    }
}

serializable_enum! {
    /// Refines a `<lexical>` relation `kind` into a LexInfo sub-type *of the
    /// relation* without losing the coarse kind (ADR-0003): e.g.
    /// `kind="abbreviation" qualifier="acronym"`. Per-axis by design — a
    /// `<semantic>` relation has its own qualifier set (ADR-0004) — so illegal
    /// (kind, qualifier) pairs stay unrepresentable.
    pub enum LexicalQualifier {
        Acronym,
        Initialism,
        Clipping,
        Contraction,
        #[strum(to_string = "{0}")]
        #[serde(untagged)]
        Other(String),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::de::from_str;

    #[test]
    fn named_sub_axes_and_open_tail_parse() {
        let xml = r#"<usage>
            <socioCultural>slang</socioCultural>
            <domain>medicine</domain>
            <domain>law</domain>
            <usg type="someNewAxis">x</usg>
        </usage>"#;
        let usage: Usage = from_str(xml).unwrap();
        assert_eq!(usage.values("socioCultural"), vec!["slang"]);
        // multi-value = repeated elements
        assert_eq!(usage.values("domain"), vec!["medicine", "law"]);
        // open tail keyed by @type
        assert_eq!(usage.values("someNewAxis"), vec!["x"]);
    }

    #[test]
    fn geographic_bcp47_is_authoritative_text_is_display() {
        let xml = r#"<usage><geographic bcp47="en-GB">British</geographic></usage>"#;
        let usage: Usage = from_str(xml).unwrap();
        let geo = usage.geographic();
        assert_eq!(geo.len(), 1);
        assert_eq!(geo[0].bcp47.as_str(), "en-GB");
        assert_eq!(geo[0].display, "British");
    }

    #[test]
    fn open_tail_value_can_be_pinned_with_value_datcat() {
        let xml =
            r#"<usage><usg type="x" valueDatcat="https://example.org/cat/foo">foo</usg></usage>"#;
        let usage: Usage = from_str(xml).unwrap();
        match &usage.children[0] {
            UsageChild::Usg(g) => {
                assert_eq!(
                    g.value_datcat.as_deref(),
                    Some("https://example.org/cat/foo")
                );
            }
            _ => panic!("expected generic usg"),
        }
    }
}
