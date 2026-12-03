use structural_convert::StructuralConvert;

use super::{attestation::Attestation, note::Note, Example};

#[derive(StructuralConvert)]
#[convert(from(odict::schema::Definition))]
#[napi(object)]
pub struct Definition {
    pub id: Option<String>,
    pub value: String,
    pub examples: Vec<Example>,
    /// Dated, sourced evidence (ADR-0006).
    pub attested: Vec<Attestation>,
    pub notes: Vec<Note>,
}
