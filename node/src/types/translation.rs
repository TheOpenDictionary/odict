#[napi(object)]
pub struct Translation {
    /// Target language as a BCP 47 tag (ADR-0001).
    pub bcp47: String,
    pub value: String,
}

impl From<odict::schema::Translation> for Translation {
    fn from(translation: odict::schema::Translation) -> Self {
        Self {
            bcp47: translation.bcp47.to_string(),
            value: translation.value,
        }
    }
}
