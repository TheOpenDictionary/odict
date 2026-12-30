use crate::serializable;

use super::example::Example;

serializable! {
  #[derive(Default)]
  #[serde(rename = "note")]
  pub struct Note {
    #[serde(default, rename = "example")]
    pub examples: Vec<Example>,

    #[serde(rename = "@id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,

    #[serde(rename = "@value")]
    #[rkyv(with = crate::archive::intern::Intern)]
    pub value: String,
  }
}
