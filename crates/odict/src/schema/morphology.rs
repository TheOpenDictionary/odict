//! Universal Dependencies morphology layer (ADR-0002).
//!
//! Replaces the 117-variant `PartOfSpeech` enum and the unstructured `<tag>`
//! grammatical labels with the UD morphosyntactic decomposition, grouped into a
//! `<morphology>` container on `Sense`/`Form`. The container holds the three
//! CoNLL-U slots and nothing else:
//!
//! - **`pos`** — UPOS, UD's bounded 17-tag universal set (the anti-scaling move:
//!   adding a language never grows the core vocabulary).
//! - **`<xpos scheme="…">`** — language-specific POS, verbatim and lossless; the
//!   `scheme` URI names *which tagset* defines the value (an open URI namespace).
//! - **features** — structured `Feature=Value` morphology. One open `Vec<Feat>`
//!   model; universal features serialize as named-element sugar (`<gender>`,
//!   `<number>`, …), the language-specific tail as generic `<feat k="…">`.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hash;

use serde::{Deserialize, Deserializer};

use crate::{serializable, serializable_enum};

serializable_enum! {
    /// UD's bounded **17-tag** universal part-of-speech set, frozen and never
    /// extended per-language (`X` covers "other"; no escape hatch at this layer).
    #[derive(Default, Copy)]
    pub enum Upos {
        Adj,
        Adp,
        Adv,
        Aux,
        Cconj,
        Det,
        Intj,
        Noun,
        Num,
        Part,
        Pron,
        Propn,
        Punct,
        Sconj,
        Sym,
        Verb,
        #[default]
        X,
    }
}

impl Upos {
    /// Forgiving input → UPOS (ADR-0002 profile: accepts UD names case-
    /// insensitively, odict's legacy short codes, and full-word aliases).
    /// An unrecognized value maps to `X` ("other") rather than being rejected.
    pub fn parse_lenient(s: &str) -> Upos {
        match s.trim().to_ascii_lowercase().as_str() {
            "adj" | "adjective" => Upos::Adj,
            "adp" | "adposition" | "prep" | "preposition" | "postp" | "postposition" => Upos::Adp,
            "adv" | "adverb" => Upos::Adv,
            "aux" | "auxiliary" => Upos::Aux,
            "cconj" | "conj" | "conjunction" => Upos::Cconj,
            "sconj" => Upos::Sconj,
            "det" | "determiner" | "article" | "art" => Upos::Det,
            "intj" | "int" | "interjection" => Upos::Intj,
            "noun" | "n" => Upos::Noun,
            "num" | "numeric" | "number" | "numeral" => Upos::Num,
            "part" | "particle" => Upos::Part,
            "pron" | "pronoun" => Upos::Pron,
            "propn" | "proper noun" | "name" => Upos::Propn,
            "punct" | "punc" | "punctuation" => Upos::Punct,
            "sym" | "symbol" => Upos::Sym,
            "verb" | "v" => Upos::Verb,
            "x" => Upos::X,
            _ => Upos::X,
        }
    }
}

/// Deserialize the `@pos` attribute leniently (see [`Upos::parse_lenient`]).
fn deserialize_pos<'de, D>(deserializer: D) -> Result<Option<Upos>, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    Ok(Some(Upos::parse_lenient(&s)))
}

serializable! {
    /// Language-specific part of speech (CoNLL-U col 5). `scheme` names the
    /// tagset that defines `value` — an open URI namespace; absent = unknown
    /// tagset (value still preserved). Repeatable (a source-aggregating
    /// dictionary carries xpos from several tagsets on one sense).
    #[derive(Default)]
    #[serde(rename = "xpos")]
    pub struct Xpos {
        #[serde(rename = "@scheme", default, skip_serializing_if = "Option::is_none")]
        pub scheme: Option<String>,
        #[serde(rename = "$text", default)]
        pub value: String,
    }
}

serializable! {
    /// The value of a universal feature, with an optional `layer` (UD's
    /// layered-feature subtype, e.g. `Number[psor]`).
    #[derive(Default)]
    pub struct FeatValue {
        #[serde(rename = "@layer", default, skip_serializing_if = "Option::is_none")]
        pub layer: Option<String>,
        #[serde(rename = "$text", default)]
        pub value: String,
    }
}

serializable! {
    /// A language-specific (non-universal) feature: the generic `<feat k="…">`
    /// tail of the one open model.
    #[derive(Default)]
    #[serde(rename = "feat")]
    pub struct GenericFeat {
        #[serde(rename = "@k")]
        pub name: String,
        #[serde(rename = "@layer", default, skip_serializing_if = "Option::is_none")]
        pub layer: Option<String>,
        #[serde(rename = "$text", default)]
        pub value: String,
    }
}

/// Generates the `MorphChild` element enum and the universal-feature ↔ UD-name
/// mapping from one table, so the named-element sugar and the canonical-name
/// view can never drift apart.
macro_rules! morph_children {
    ($( $variant:ident = $elem:literal => $ud:literal ),+ $(,)?) => {
        #[derive(
            PartialEq, Eq, Debug, Clone,
            serde::Serialize, serde::Deserialize,
            rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,
        )]
        #[rkyv(derive(Debug, PartialEq, Eq))]
        #[repr(u8)]
        /// One child of `<morphology>`: an `<xpos>`, a universal feature
        /// (named-element sugar), or a generic `<feat>`.
        pub enum MorphChild {
            #[serde(rename = "xpos")]
            Xpos(Xpos),
            $( #[serde(rename = $elem)] $variant(FeatValue), )+
            #[serde(rename = "feat")]
            Feat(GenericFeat),
        }

        impl MorphChild {
            /// `(canonical UD feature name, layer, value)`, or `None` for `xpos`.
            fn feat_parts(&self) -> Option<(&str, Option<&str>, &str)> {
                match self {
                    MorphChild::Xpos(_) => None,
                    $( MorphChild::$variant(v) => Some(($ud, v.layer.as_deref(), v.value.as_str())), )+
                    MorphChild::Feat(g) => Some((g.name.as_str(), g.layer.as_deref(), g.value.as_str())),
                }
            }
        }
    };
}

// UD v2 universal feature inventory. Element name (lowercase) => UD canonical name.
morph_children! {
    PronType  = "prontype"  => "PronType",
    NumType   = "numtype"   => "NumType",
    Poss      = "poss"      => "Poss",
    Reflex    = "reflex"    => "Reflex",
    Foreign   = "foreign"   => "Foreign",
    Abbr      = "abbr"      => "Abbr",
    Typo      = "typo"      => "Typo",
    Gender    = "gender"    => "Gender",
    Animacy   = "animacy"   => "Animacy",
    NounClass = "nounclass" => "NounClass",
    Number    = "number"    => "Number",
    Case      = "case"      => "Case",
    Definite  = "definite"  => "Definite",
    Degree    = "degree"    => "Degree",
    VerbForm  = "verbform"  => "VerbForm",
    Mood      = "mood"      => "Mood",
    Tense     = "tense"     => "Tense",
    Aspect    = "aspect"    => "Aspect",
    Voice     = "voice"     => "Voice",
    Evident   = "evident"   => "Evident",
    Polarity  = "polarity"  => "Polarity",
    Person    = "person"    => "Person",
    Polite    = "polite"    => "Polite",
    Clusivity = "clusivity" => "Clusivity",
}

/// A canonical feature view: `(name, optional layer, sorted value-set)` — the
/// "one open model" the named elements and generic `<feat>` both project onto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feat {
    pub name: String,
    pub layer: Option<String>,
    pub values: Vec<String>,
}

serializable! {
    /// The UD morphology layer (CoNLL-U cols 4–6) on a `Sense` or `Form`.
    #[derive(Default)]
    #[serde(rename = "morphology")]
    pub struct Morphology {
        /// UPOS (col 4). `pos` is an attribute because UPOS is self-interpreting
        /// at the pinned UD version, whereas `xpos` is scheme-relative.
        #[serde(rename = "@pos", default, deserialize_with = "deserialize_pos")]
        #[serde(skip_serializing_if = "Option::is_none")]
        pub pos: Option<Upos>,

        /// `<xpos>` and feature children, in document order.
        #[serde(rename = "$value", default, skip_serializing_if = "Vec::is_empty")]
        pub children: Vec<MorphChild>,
    }
}

impl Morphology {
    /// The language-specific POS slots (`<xpos>`), in order.
    pub fn xpos(&self) -> Vec<&Xpos> {
        self.children
            .iter()
            .filter_map(|c| match c {
                MorphChild::Xpos(x) => Some(x),
                _ => None,
            })
            .collect()
    }

    /// The canonical feature view: children grouped by `(name, layer)` into
    /// sorted value-sets (the "one open model", whether written as a named
    /// element or a generic `<feat>`).
    pub fn feats(&self) -> Vec<Feat> {
        let mut map: BTreeMap<(String, Option<String>), BTreeSet<String>> = BTreeMap::new();
        for child in &self.children {
            if let Some((name, layer, value)) = child.feat_parts() {
                map.entry((name.to_string(), layer.map(str::to_string)))
                    .or_default()
                    .insert(value.to_string());
            }
        }
        map.into_iter()
            .map(|((name, layer), values)| Feat {
                name,
                layer,
                values: values.into_iter().collect(),
            })
            .collect()
    }

    /// Whether a feature carries a value (membership query over the structured
    /// model — the basis for faceted feature search).
    pub fn has_feature(&self, name: &str, value: &str) -> bool {
        self.children.iter().any(|c| {
            c.feat_parts()
                .is_some_and(|(n, _, v)| n == name && v == value)
        })
    }

    /// Export features to the CoNLL-U FEATS column form
    /// (`Case=Acc,Dat|Gender=Masc`; `_` when empty). The comma/pipe packing
    /// exists *only* at this boundary, never at rest.
    pub fn to_conllu_feats(&self) -> String {
        let feats = self.feats();
        if feats.is_empty() {
            return "_".to_string();
        }
        feats
            .iter()
            .map(|f| {
                let key = match &f.layer {
                    Some(l) => format!("{}[{}]", f.name, l),
                    None => f.name.clone(),
                };
                format!("{}={}", key, f.values.join(","))
            })
            .collect::<Vec<_>>()
            .join("|")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quick_xml::de::from_str;

    #[test]
    fn parses_upos_attribute_and_legacy_aliases() {
        let m: Morphology = from_str(r#"<morphology pos="verb"/>"#).unwrap();
        assert_eq!(m.pos, Some(Upos::Verb));
        // legacy odict short code
        let m: Morphology = from_str(r#"<morphology pos="n"/>"#).unwrap();
        assert_eq!(m.pos, Some(Upos::Noun));
        // unknown POS folds to X, never rejected
        let m: Morphology = from_str(r#"<morphology pos="zzz"/>"#).unwrap();
        assert_eq!(m.pos, Some(Upos::X));
    }

    #[test]
    fn named_features_and_generic_feat_share_one_model() {
        let xml = r#"<morphology pos="noun">
            <gender>Masc</gender>
            <number>Sing</number>
            <case>Acc</case>
            <case>Dat</case>
            <feat k="Erg">Yes</feat>
        </morphology>"#;
        let m: Morphology = from_str(xml).unwrap();
        let feats = m.feats();
        // multi-value collapses to one sorted value-set
        let case = feats.iter().find(|f| f.name == "Case").unwrap();
        assert_eq!(case.values, vec!["Acc".to_string(), "Dat".to_string()]);
        // generic feat is the same model as named elements
        assert!(m.has_feature("Erg", "Yes"));
        assert!(m.has_feature("Gender", "Masc"));
        // CoNLL-U export joins on the boundary; feats are name-sorted
        assert_eq!(
            m.to_conllu_feats(),
            "Case=Acc,Dat|Erg=Yes|Gender=Masc|Number=Sing"
        );
    }

    #[test]
    fn layered_feature_round_trips() {
        let xml = r#"<morphology><number layer="psor">Sing</number></morphology>"#;
        let m: Morphology = from_str(xml).unwrap();
        let feat = &m.feats()[0];
        assert_eq!(feat.name, "Number");
        assert_eq!(feat.layer.as_deref(), Some("psor"));
        assert_eq!(m.to_conllu_feats(), "Number[psor]=Sing");
    }

    #[test]
    fn xpos_carries_scheme_and_value() {
        let xml = r#"<morphology pos="verb"><xpos scheme="https://www.edrdg.org/jmdict">v5b</xpos></morphology>"#;
        let m: Morphology = from_str(xml).unwrap();
        let xpos = m.xpos();
        assert_eq!(xpos.len(), 1);
        assert_eq!(xpos[0].value, "v5b");
        assert_eq!(
            xpos[0].scheme.as_deref(),
            Some("https://www.edrdg.org/jmdict")
        );
        // xpos is not a feature
        assert!(m.feats().is_empty());
    }
}
