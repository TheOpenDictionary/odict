use crate::serializable_enum;

serializable_enum! {
  /// *How* a form relates to the headword (ADR-0002): the relationship type UD
  /// features don't express. Morphological distinctions (`Plural`/`Singular` →
  /// `Number`, `Comparative`/`Superlative` → `Degree`) moved into `<morphology>`
  /// features; `FormKind` keeps only the relationship axis.
  pub enum FormKind {
      Conjugation,
      Inflection,
      #[strum(to_string = "{0}")]
      #[serde(untagged)]
      Other(String),
  }
}
