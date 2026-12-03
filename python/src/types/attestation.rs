use pyo3::prelude::*;

use super::Example;

/// A TEI-style date (ADR-0006): the verbatim text plus normalized bounds.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Date {
    /// Normalized ISO 8601 (proleptic Gregorian) point, e.g. `"0720"`.
    #[pyo3(get)]
    pub when: Option<String>,
    /// Normalized lower bound.
    #[pyo3(get)]
    pub not_before: Option<String>,
    /// Normalized upper bound.
    #[pyo3(get)]
    pub not_after: Option<String>,
    /// Confidence: `"high"`, `"medium"` or `"low"`.
    #[pyo3(get)]
    pub cert: Option<String>,
    /// The date as written in the source, in its own calendar.
    #[pyo3(get)]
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
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Attestation {
    /// Optional identifier.
    #[pyo3(get)]
    pub id: Option<String>,
    /// The bibliographic citation, verbatim.
    #[pyo3(get)]
    pub source: Option<String>,
    /// The specific edition or manuscript the quotation is drawn from.
    #[pyo3(get)]
    pub witness: Option<String>,
    /// When the evidence dates from.
    #[pyo3(get)]
    pub date: Option<Date>,
    /// The quotation, if any.
    #[pyo3(get)]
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
