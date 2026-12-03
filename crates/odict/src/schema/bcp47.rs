use std::ops::Deref;

use icu_locale_core::{Locale, ParseError};
use rkyv::{Archive, Deserialize as RkyvDeserialize, Serialize as RkyvSerialize};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A BCP 47 / IETF language tag (ADR-0001).
///
/// Carries both axes of a pronunciation/translation/source language — the
/// language/topolect *and* the notation system (notation living in the
/// script/variant subtags, e.g. `cmn-Latn-pinyin`, `yue-jyutping`).
///
/// Stored as a string-backed newtype (per ADR-0001's "Considered options":
/// `icu_locale_core::LanguageIdentifier` cannot represent the `-x-` private-use
/// disambiguator and derives neither serde nor rkyv). Tags are stored in ICU's
/// syntactic canonical form (default BCP 47 casing); CLDR-data-driven
/// canonicalization (alias replacement such as `iw` → `he`) is deferred.
#[derive(PartialEq, Eq, Debug, Clone, Hash, Archive, RkyvSerialize, RkyvDeserialize)]
#[rkyv(derive(Debug, PartialEq, Eq, Hash))]
pub struct Bcp47(#[rkyv(with = crate::intern::Intern)] pub String);

/// The undetermined-language tag, used when no tag is declared.
pub const UND: &str = "und";

impl Bcp47 {
    /// The boundary constructor: normalize the 9 legacy `PronunciationKind`
    /// tokens (ADR-0001 transition window), then **validate** that the result
    /// is a well-formed BCP 47 tag. This is the single place validation
    /// happens, so the type carries the invariant *every `Bcp47` is a valid
    /// `Locale`* — making [`Bcp47::locale`] infallible.
    ///
    /// Rejects malformed syntax (e.g. an over-length primary subtag). It does
    /// **not** reject unrecognized notations: `icu_locale_core` validates the
    /// grammar, not IANA-registry membership, so an unknown-but-well-formed
    /// notation is accepted (must-not-drop, ADR-0001). A producer feeding messy
    /// source data (the wiktextract importer) is responsible for the
    /// must-not-drop fallback on genuinely malformed input — the type stays
    /// honest.
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        let normalized = normalize_legacy_tag(s.to_string());
        // Store ICU's canonical spelling (ADR-0001 "canonical form at rest"):
        // default BCP 47 casing — `yue-latn-jyutping` → `yue-Latn-jyutping` —
        // so equality is byte equality and no client re-implements it.
        let locale = Locale::try_from_str(&normalized)?;
        Ok(Bcp47(locale.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True when this is the undetermined default — used by `skip_serializing_if`
    /// so an untagged value serializes as absence ("omitted ⇒ und").
    pub fn is_und(&self) -> bool {
        self.0 == UND
    }

    /// Parse to an `icu_locale_core::Locale` at the API boundary (ADR-0001:
    /// "string-backed `Bcp47` newtype, parsed to `Locale` at the API
    /// boundary"). Infallible: the tag was validated at construction, so this
    /// is where any structured operation begins — we never hand-roll subtag
    /// parsing over the raw string.
    pub fn locale(&self) -> Locale {
        Locale::try_from_str(&self.0)
            .expect("Bcp47 invariant: validated as a well-formed tag at construction")
    }

    /// Notation/topolect membership test — "filter by notation = subtag
    /// membership, never whole-tag equality" (ADR-0001). Runs over the parsed
    /// `Locale`'s subtags (language / script / region / variants / private-use),
    /// not a string split.
    pub fn has_subtag(&self, needle: &str) -> bool {
        let loc = self.locale();
        let eq = |s: &str| s.eq_ignore_ascii_case(needle);
        eq(loc.id.language.as_str())
            || loc.id.script.is_some_and(|s| eq(s.as_str()))
            || loc.id.region.is_some_and(|r| eq(r.as_str()))
            || loc.id.variants.iter().any(|v| eq(v.as_str()))
            || loc.extensions.private.iter().any(|p| eq(p.as_str()))
    }
}

impl Default for Bcp47 {
    fn default() -> Self {
        Bcp47(UND.to_string())
    }
}

/// Maps the 9 legacy `PronunciationKind` tokens to canonical BCP 47 tags,
/// passing through anything already well-formed. Assumptive defaults
/// (`pinyin`⇒Mandarin, `yale`⇒Korean, `ipa`⇒`und`) per ADR-0001's migration.
///
/// The warning-on-assumptive-default channel is deferred to the
/// canonicalization pass (Phase G); this is the value mapping.
pub fn normalize_legacy_tag(s: String) -> String {
    let trimmed = s.trim();
    let canonical = match trimmed.to_ascii_lowercase().as_str() {
        "ipa" => "und-fonipa",
        "pinyin" => "cmn-Latn-pinyin",
        "hiragana" => "ja-Hira",
        "romaji" => "ja-Latn",
        "katakana" => "ja-Kana",
        // Yale has no IANA variant subtag, so its notation identity rides the
        // private-use disambiguator (ADR-0001 lists Yale by name). Legacy
        // odict's `Yale` meant *Korean* Yale (Wikidata Q16256856). Bare
        // `ko-Latn` would conflate it with Revised Romanization / McCune–
        // Reischauer.
        "yale" => return korean_yale(),
        "jyutping" => "yue-Latn-jyutping",
        "bopomofo" => "cmn-Bopo",
        "hepburn" => "ja-Latn-hepburn",
        "" => UND,
        _ => return trimmed.to_string(),
    };
    canonical.to_string()
}

fn korean_yale() -> String {
    // Q16256856 = "Yale romanization of Korean".
    format!(
        "ko-Latn-{}",
        encode_wikidata("Q16256856").expect("valid QID")
    )
}

/// odict-controlled authority keys for the `-x-<auth>-<id>` private-use
/// disambiguator (ADR-0001).
pub const AUTH_WIKIDATA: &str = "wd";
pub const AUTH_GLOTTOLOG: &str = "gl";

/// Encode a Wikidata entity id (`Q16256856`, `L1234`, `P31`) as a BCP 47
/// private-use subtag sequence: `x-wd-<sigil><base36(number)>` (ADR-0001
/// disambiguator, refined).
///
/// Per-authority **fixed** encoding — *not* the ADR's "verbatim, base36 on
/// overflow" (which is not self-describing: a reader can't tell a verbatim
/// decimal from a base36 string). Wikidata ids already overflow the 8-char
/// subtag limit (`Q16256856` is 9 chars), so they are *always* base36-encoded
/// with a one-char entity-type sigil (`q`/`p`/`l`), which is deterministic,
/// reversible (`decode_wikidata`), and ≤ 8 chars for any number < 36⁷ ≈ 78
/// billion. Returns `None` for an unparseable entity (e.g. lexeme sense/form
/// compounds `L1-S2`, out of scope).
pub fn encode_wikidata(entity: &str) -> Option<String> {
    let mut chars = entity.chars();
    let sigil = chars.next()?.to_ascii_lowercase();
    if !matches!(sigil, 'q' | 'p' | 'l') {
        return None;
    }
    let number: u64 = chars.as_str().parse().ok()?;
    Some(format!("x-{AUTH_WIKIDATA}-{sigil}{}", to_base36(number)))
}

/// Inverse of [`encode_wikidata`]: `x-wd-q9ofvc` (or the bare `wd-q9ofvc` /
/// `q9ofvc` id subtag) → `Q16256856`.
pub fn decode_wikidata(private_use: &str) -> Option<String> {
    // Accept the full `x-wd-…`, the `wd-…`, or the bare id subtag.
    let id = private_use
        .trim_start_matches("x-")
        .trim_start_matches(&format!("{AUTH_WIKIDATA}-"));
    let mut chars = id.chars();
    let sigil = chars.next()?.to_ascii_uppercase();
    if !matches!(sigil, 'Q' | 'P' | 'L') {
        return None;
    }
    let number = from_base36(chars.as_str())?;
    Some(format!("{sigil}{number}"))
}

impl Bcp47 {
    /// Build a tag from a base (`lang[-Script][-REGION]`) plus a **Glottolog**
    /// disambiguator (ADR-0001): `<base>-x-gl-<glottocode>`. The preferred
    /// authority for sub-ISO languoids / reconstructed proto-languages (a
    /// Glottolog family node *is* the proto-language). Glottocodes are 8 chars,
    /// so they ride the private-use tail verbatim — no base36 needed (unlike
    /// Wikidata). `None` if the result isn't a well-formed tag.
    ///
    /// ```
    /// # use odict::schema::Bcp47;
    /// let t = Bcp47::with_glottolog("sem-Latn", "semi1276").unwrap();
    /// assert_eq!(t.as_str(), "sem-Latn-x-gl-semi1276");
    /// ```
    pub fn with_glottolog(base: &str, glottocode: &str) -> Option<Self> {
        Self::parse(&format!("{base}-x-{AUTH_GLOTTOLOG}-{glottocode}")).ok()
    }

    /// Build a tag from a base plus a **Wikidata** disambiguator (ADR-0001):
    /// `<base>-x-wd-<sigil><base36>` via [`encode_wikidata`] (Wikidata ids
    /// overflow the 8-char subtag limit, so they are always base36-encoded — do
    /// not hand-write the raw QID). The fallback when Glottolog has no node.
    /// `None` for an unparseable QID or an invalid combined tag.
    ///
    /// ```
    /// # use odict::schema::Bcp47;
    /// let t = Bcp47::with_wikidata("sem-Latn", "Q1658554").unwrap();
    /// assert!(t.as_str().starts_with("sem-Latn-x-wd-q"));
    /// ```
    pub fn with_wikidata(base: &str, qid: &str) -> Option<Self> {
        Self::parse(&format!("{base}-{}", encode_wikidata(qid)?)).ok()
    }
}

fn to_base36(mut n: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

fn from_base36(s: &str) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    s.chars().try_fold(0u64, |acc, c| {
        let d = c.to_digit(36)? as u64;
        acc.checked_mul(36)?.checked_add(d)
    })
}

impl Deref for Bcp47 {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Deref for ArchivedBcp47 {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl TryFrom<String> for Bcp47 {
    type Error = ParseError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Bcp47::parse(&s)
    }
}

impl TryFrom<&str> for Bcp47 {
    type Error = ParseError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        Bcp47::parse(s)
    }
}

impl From<Bcp47> for String {
    fn from(b: Bcp47) -> Self {
        b.0
    }
}

impl AsRef<str> for Bcp47 {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Bcp47 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Serialize for Bcp47 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Bcp47 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Bcp47::parse(&s)
            .map_err(|e| serde::de::Error::custom(format!("invalid BCP 47 tag {s:?}: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_canonical_casing() {
        assert_eq!(
            Bcp47::parse("yue-latn-jyutping").unwrap().as_str(),
            "yue-Latn-jyutping"
        );
        assert_eq!(Bcp47::parse("NAN-latn-tw").unwrap().as_str(), "nan-Latn-TW");
        assert_eq!(
            Bcp47::parse("nan-x-GL-hokk1242").unwrap().as_str(),
            "nan-x-gl-hokk1242"
        );
    }

    #[test]
    fn wikidata_round_trips() {
        for entity in ["Q16256856", "Q1658554", "Q1", "P31", "L1234", "Q130000000"] {
            let encoded = encode_wikidata(entity).unwrap();
            let id_subtag = encoded.rsplit('-').next().unwrap();
            // Each private-use subtag must fit the 8-char BCP 47 limit.
            assert!(id_subtag.len() <= 8, "{entity} -> {encoded} overflows");
            assert_eq!(decode_wikidata(&encoded).as_deref(), Some(entity));
        }
    }

    #[test]
    fn korean_yale_carries_notation_identity() {
        let tag = Bcp47::parse("yale").unwrap();
        assert_eq!(tag.as_str(), "ko-Latn-x-wd-q9ofvc");
        // The full tag must be valid BCP 47 (parses to a Locale).
        let loc = tag.locale();
        assert_eq!(loc.id.language.as_str(), "ko");
        // Notation identity recoverable from the private-use subtags.
        assert_eq!(decode_wikidata("x-wd-q9ofvc").as_deref(), Some("Q16256856"));
    }

    #[test]
    fn parse_validates_at_the_boundary() {
        // Well-formed tags are accepted, including legacy-token normalization.
        assert!(Bcp47::parse("en-GB").is_ok());
        assert_eq!(Bcp47::parse("pinyin").unwrap().as_str(), "cmn-Latn-pinyin");
        assert!(Bcp47::parse("de-1901").is_ok()); // registered variant
                                                  // An UNKNOWN-but-well-formed notation is accepted (must-not-drop is
                                                  // about unrecognized notations, not malformed syntax: icu validates
                                                  // grammar, not IANA-registry membership).
        assert!(Bcp47::parse("yue-Latn-abcde").is_ok());
        // Malformed syntax is rejected at the boundary.
        assert!(Bcp47::parse("wadegiles").is_err()); // 9-char primary subtag
        assert!(Bcp47::parse("123").is_err()); // numeric primary subtag
                                               // Empty / omitted ⇒ und (valid).
        assert_eq!(Bcp47::parse("").unwrap().as_str(), UND);
    }

    #[test]
    fn locale_is_infallible_by_invariant() {
        let tag = Bcp47::parse("cmn-Latn-pinyin").unwrap();
        let loc = tag.locale(); // not a Result
        assert_eq!(loc.id.language.as_str(), "cmn");
        // Subtag membership runs over the parsed Locale, not a string split.
        assert!(tag.has_subtag("pinyin"));
        assert!(tag.has_subtag("Latn"));
        assert!(!tag.has_subtag("jyutping"));
    }
}
