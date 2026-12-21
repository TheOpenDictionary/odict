use super::language_tag::LanguageTag;

#[napi(object)]
pub struct Translation {
    /// The language of the translation (ADR-0001).
    pub lang: LanguageTag,
    pub value: String,
}

impl From<odict::schema::Translation> for Translation {
    fn from(translation: odict::schema::Translation) -> Self {
        Self {
            lang: translation.lang.into(),
            value: translation.value,
        }
    }
}
