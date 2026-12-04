use crate::schema::{Form, FormKind};
use serde::Serialize;

use super::{EntryRefJSON, MorphologyJSON};

#[derive(Serialize, PartialEq, Eq)]
pub struct FormJSON {
    pub term: EntryRefJSON,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<FormKind>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub morphology: Option<MorphologyJSON>,

    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl From<Form> for FormJSON {
    fn from(form: Form) -> Self {
        Self {
            term: form.term.into(),
            kind: form.kind,
            morphology: form.morphology.as_ref().map(MorphologyJSON::from),
            tags: form.tags,
        }
    }
}
