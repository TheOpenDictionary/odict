use napi_derive::napi;

use super::Example;

/// A TEI-style date (ADR-0006): the verbatim text plus normalized bounds.
#[napi(object)]
pub struct Date {
    /// Normalized ISO 8601 (proleptic Gregorian) point, e.g. `0720`.
    pub when: Option<String>,
    pub not_before: Option<String>,
    pub not_after: Option<String>,
    /// Confidence: `high`, `medium` or `low`.
    pub cert: Option<String>,
    /// The date as written in the source, in its own calendar.
    pub value: String,
}

impl From<odict::schema::Date> for Date {
    fn from(d: odict::schema::Date) -> Self {
        Self {
            when: d.when,
            not_before: d.not_before,
            not_after: d.not_after,
            cert: d.cert.map(|c| c.to_string()),
            value: d.value,
        }
    }
}

/// Dated, sourced evidence for a definition (ADR-0006).
#[napi(object)]
pub struct Attestation {
    pub id: Option<String>,
    /// The bibliographic citation, verbatim.
    pub source: Option<String>,
    /// The specific edition or manuscript the quotation is drawn from.
    pub witness: Option<String>,
    pub date: Option<Date>,
    /// The quotation, if any.
    pub example: Option<Example>,
}

impl From<odict::schema::Attestation> for Attestation {
    fn from(a: odict::schema::Attestation) -> Self {
        Self {
            id: a.id,
            source: a.source,
            witness: a.witness,
            date: a.date.map(Into::into),
            example: a.example.map(Into::into),
        }
    }
}
