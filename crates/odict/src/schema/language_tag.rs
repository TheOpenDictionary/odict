use std::{fmt, ops::Deref, str::FromStr};

use icu_locale_core::{
    subtags::{Language, Region, Script, Variants},
    Locale, ParseError,
};
use rkyv::{Archive, Deserialize as RkyvDeserialize, Serialize as RkyvSerialize};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A language tag naming a language and, optionally, the script, region and
/// notation it is written in (ADR-0001) — e.g. `en`, `zh-Latn-pinyin`,
/// `yue-Latn-jyutping`, `en-fonipa`.
///
/// The format is [BCP 47](https://www.rfc-editor.org/info/bcp47), the same
/// tags HTML's `lang` attribute uses. A `LanguageTag` can only be built
/// through [`LanguageTag::parse`] (or `FromStr`/`TryFrom`), which validates the
/// tag and stores it in canonical casing (`yue-latn-jyutping` →
/// `yue-Latn-jyutping`), so two tags are equal exactly when their strings are.
#[derive(PartialEq, Eq, Debug, Clone, Hash, Archive, RkyvSerialize, RkyvDeserialize)]
#[rkyv(derive(Debug, PartialEq, Eq, Hash))]
pub struct LanguageTag(#[rkyv(with = crate::intern::Intern)] String);

impl LanguageTag {
    /// Validates a BCP 47 tag and stores it in canonical casing.
    ///
    /// Only the syntax is checked: a well-formed tag with a subtag that isn't in
    /// the IANA registry (`ko-Latn-x-yale`, `yue-Latn-abcde`) is accepted.
    pub fn parse(tag: &str) -> Result<Self, ParseError> {
        Ok(Self(Locale::try_from_str(tag)?.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The parsed tag.
    pub fn locale(&self) -> Locale {
        // Every `LanguageTag` was validated by `parse`, and the field is private.
        Locale::try_from_str(&self.0).expect("a LanguageTag is always a valid BCP 47 tag")
    }

    /// The primary language subtag: `zh` in `zh-Latn-pinyin`.
    pub fn language(&self) -> Language {
        self.locale().id.language
    }

    /// The script subtag, if any: `Latn` in `zh-Latn-pinyin`.
    pub fn script(&self) -> Option<Script> {
        self.locale().id.script
    }

    /// The region subtag, if any: `GB` in `en-GB`.
    pub fn region(&self) -> Option<Region> {
        self.locale().id.region
    }

    /// The variant subtags, which usually name a notation: `pinyin` in
    /// `zh-Latn-pinyin`, `fonipa` (IPA) in `en-fonipa`.
    pub fn variants(&self) -> Variants {
        self.locale().id.variants
    }
}

impl FromStr for LanguageTag {
    type Err = ParseError;
    fn from_str(tag: &str) -> Result<Self, Self::Err> {
        Self::parse(tag)
    }
}

impl TryFrom<&str> for LanguageTag {
    type Error = ParseError;
    fn try_from(tag: &str) -> Result<Self, Self::Error> {
        Self::parse(tag)
    }
}

impl TryFrom<String> for LanguageTag {
    type Error = ParseError;
    fn try_from(tag: String) -> Result<Self, Self::Error> {
        Self::parse(&tag)
    }
}

impl From<LanguageTag> for String {
    fn from(tag: LanguageTag) -> Self {
        tag.0
    }
}

impl Deref for LanguageTag {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl Deref for ArchivedLanguageTag {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for LanguageTag {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LanguageTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for LanguageTag {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for LanguageTag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let tag = String::deserialize(deserializer)?;
        Self::parse(&tag)
            .map_err(|e| serde::de::Error::custom(format!("invalid language tag {tag:?}: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_canonical_casing() {
        let tag = |s| LanguageTag::parse(s).unwrap();
        assert_eq!(tag("yue-latn-jyutping").as_str(), "yue-Latn-jyutping");
        assert_eq!(tag("NAN-latn-tw").as_str(), "nan-Latn-TW");
        assert_eq!(tag("KO-Latn-X-Yale").as_str(), "ko-Latn-x-yale");
    }

    #[test]
    fn rejects_malformed_tags() {
        assert!(LanguageTag::parse("").is_err());
        assert!(LanguageTag::parse("wadegiles").is_err()); // 9-letter language subtag
        assert!(LanguageTag::parse("123").is_err());
        // Well-formed but unregistered subtags are fine.
        assert!(LanguageTag::parse("yue-Latn-abcde").is_ok());
    }

    #[test]
    fn accessors_read_the_subtags() {
        let tag = LanguageTag::parse("zh-Latn-CN-pinyin").unwrap();
        assert_eq!(tag.language().as_str(), "zh");
        assert_eq!(tag.script().unwrap().as_str(), "Latn");
        assert_eq!(tag.region().unwrap().as_str(), "CN");
        assert_eq!(tag.variants().to_string(), "pinyin");

        let bare = LanguageTag::parse("en").unwrap();
        assert_eq!(bare.script(), None);
        assert_eq!(bare.region(), None);
        assert!(bare.variants().is_empty());
    }
}
