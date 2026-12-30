use crate::serializable;

use super::definition::Definition;

serializable! {
  #[derive(Default)]
  #[serde(rename = "group")]
  pub struct Group {
    #[serde(rename = "@id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,

    #[serde(rename = "@description")]
    #[rkyv(with = crate::archive::intern::Intern)]
    pub description: String,

    #[serde(default, rename = "definition")]
    pub definitions: Vec<Definition>,
  }
}
