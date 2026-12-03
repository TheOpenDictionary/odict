use std::ops::Deref;

use rkyv::{Archive, Deserialize as RkyvDeserialize, Serialize as RkyvSerialize};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An odict **edition** (ADR-0000): an opaque ISO 8601 year-month (`YYYY-MM`).
///
/// *Opaque* — nothing is computed from it; it is only compared and sorted.
/// *Date* — naturally chronological, never runs out of room, human-legible.
/// It pins the entire standards stack (UD, Unicode, CLDR, IANA, TEI Lex-0,
/// LexInfo, lemonety) a dictionary was canonicalized against, resolved via the
/// edition→stack manifest. Stored zero-padded so lexical ordering *is*
/// chronological ordering.
#[derive(
    PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Clone, Archive, RkyvSerialize, RkyvDeserialize,
)]
#[rkyv(derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash))]
pub struct Edition(String);

/// Why a string is not a valid / known edition.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EditionError {
    #[error("edition must be ISO 8601 year-month `YYYY-MM`, got {0:?}")]
    Malformed(String),
    #[error("unknown edition {0:?}: not in odict's edition→stack manifest")]
    Unknown(String),
}

/// The standards stack an edition pins (ADR-0000) — the contract the edition
/// carries; each per-axis ADR defers its version pinning here.
///
/// NOTE: these version pins are **provisional placeholders** taken from the
/// ADR-0000 illustration. The manifest is a maintained artifact odict ships and
/// keeps authoritative; the real per-axis versions for an edition are the
/// project's to set.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Stack {
    /// Universal Dependencies (ADR-0002).
    pub ud: &'static str,
    /// Unicode (ADR-0001 normalization).
    pub unicode: &'static str,
    /// CLDR (ADR-0001 canonicalization).
    pub cldr: &'static str,
    /// IANA language-subtag registry File-Date (ADR-0001).
    pub iana: &'static str,
    /// TEI Lex-0 (ADR-0003 usage structure).
    pub tei_lex0: &'static str,
    /// LexInfo (ADR-0003/0004 value identity).
    pub lexinfo: &'static str,
    /// lemonEty (ADR-0005 etymology structure).
    pub lemonety: &'static str,
}

/// The edition→stack manifest (ADR-0000), ordered oldest→newest. New editions
/// append; `earliest()`/`current()` read the ends.
const MANIFEST: &[(&str, Stack)] = &[(
    "2026-06",
    Stack {
        ud: "2.14",
        unicode: "15.1",
        cldr: "45",
        iana: "2024-06-04",
        tei_lex0: "0.9.x",
        lexinfo: "3.0",
        lemonety: "0.1.0",
    },
)];

impl Edition {
    /// Parse and validate a `YYYY-MM` string. This is the only constructor, so
    /// every `Edition` is a well-formed year-month.
    pub fn parse(s: &str) -> Result<Self, EditionError> {
        let malformed = || EditionError::Malformed(s.to_string());
        let (year, month) = s.split_once('-').ok_or_else(malformed)?;
        let year_ok = year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit());
        let month_ok = month.len() == 2
            && month.bytes().all(|b| b.is_ascii_digit())
            && (1..=12).contains(&month.parse::<u8>().unwrap_or(0));
        if year_ok && month_ok {
            Ok(Edition(s.to_string()))
        } else {
            Err(malformed())
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The oldest edition odict knows. An omitted `@edition` resolves here
    /// (ADR-0000: "absence of a declaration means 'old'").
    pub fn earliest() -> Edition {
        Edition(MANIFEST[0].0.to_string())
    }

    /// The newest edition odict knows. Creation tooling stamps this into fresh
    /// documents so new authoring opts into latest by default.
    pub fn current() -> Edition {
        Edition(MANIFEST[MANIFEST.len() - 1].0.to_string())
    }

    /// Whether this edition is in the manifest (the closed, validatable set).
    pub fn is_known(&self) -> bool {
        MANIFEST.iter().any(|(e, _)| *e == self.0)
    }

    /// The standards stack this edition pins, or `None` if unknown.
    pub fn stack(&self) -> Option<&'static Stack> {
        MANIFEST
            .iter()
            .find(|(e, _)| *e == self.0)
            .map(|(_, s)| s)
    }

    /// Resolve a declared edition to the effective one: omitted ⇒ earliest; a
    /// declared edition must be known (the set is closed) or this errors rather
    /// than silently passing.
    pub fn resolve(declared: Option<Edition>) -> Result<Edition, EditionError> {
        match declared {
            None => Ok(Edition::earliest()),
            Some(e) if e.is_known() => Ok(e),
            Some(e) => Err(EditionError::Unknown(e.0)),
        }
    }
}

impl Deref for Edition {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::fmt::Display for Edition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Serialize for Edition {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Edition {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Edition::parse(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_year_month_rejects_malformed() {
        assert_eq!(Edition::parse("2026-06").unwrap().as_str(), "2026-06");
        assert!(Edition::parse("2026").is_err()); // no month
        assert!(Edition::parse("2026-13").is_err()); // month out of range
        assert!(Edition::parse("2026-00").is_err()); // month out of range
        assert!(Edition::parse("2026-6").is_err()); // month not zero-padded
        assert!(Edition::parse("2026-06-01").is_err()); // day precision is noise
        assert!(Edition::parse("garbage").is_err());
    }

    #[test]
    fn orders_chronologically() {
        let p = |s| Edition::parse(s).unwrap();
        assert!(p("2025-12") < p("2026-01")); // year boundary
        assert!(p("2026-01") < p("2026-02")); // within year
        assert!(p("2026-06") == p("2026-06"));
    }

    #[test]
    fn resolves_against_the_manifest() {
        // Omitted ⇒ earliest (ADR-0000: absence means "old").
        assert_eq!(Edition::resolve(None).unwrap(), Edition::earliest());
        // A declared, known edition resolves to itself.
        let current = Edition::current();
        assert_eq!(Edition::resolve(Some(current.clone())).unwrap(), current);
        // current is never older than earliest.
        assert!(Edition::current() >= Edition::earliest());
    }

    #[test]
    fn unknown_declared_edition_is_rejected() {
        // The edition set is closed/validatable; an unknown (well-formed)
        // edition errors rather than silently passing.
        let unknown = Edition::parse("1999-01").unwrap();
        assert!(Edition::resolve(Some(unknown)).is_err());
    }

    #[test]
    fn known_edition_resolves_to_its_standards_stack() {
        let stack = Edition::current()
            .stack()
            .expect("current edition is in the manifest");
        assert!(!stack.ud.is_empty());
        assert!(!stack.lexinfo.is_empty());
        // An unknown edition has no stack.
        assert!(Edition::parse("1999-01").unwrap().stack().is_none());
    }
}
