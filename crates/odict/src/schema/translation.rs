use crate::serializable;

serializable! {
  #[derive(Default)]
  #[serde(rename = "translation")]
  pub struct Translation {
    #[serde(rename = "@lang")]
    pub lang: String,

    #[serde(rename = "@value")]
    #[rkyv(with = crate::archive::intern::Intern)]
    pub value: String,
  }
}
