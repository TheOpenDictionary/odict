use internal::ToEnumWrapper;

use super::{enums::EnumWrapper, morphology::Morphology};

#[napi(object)]
#[derive(Clone)]
pub struct Form {
    pub term: String,
    pub kind: Option<EnumWrapper>,
    /// The form's UD features (ADR-0002), e.g. `Number=Plur`.
    pub morphology: Option<Morphology>,
    pub tags: Vec<String>,
}

impl From<odict::schema::Form> for Form {
    fn from(form: odict::schema::Form) -> Self {
        Self {
            term: form.term.to_string(),
            kind: form.kind.map(|k| k.to_enum_wrapper().into()),
            morphology: form.morphology.map(Into::into),
            tags: form.tags,
        }
    }
}
