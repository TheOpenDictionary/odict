use napi_derive::napi;

/// A BCP 47 language tag and its parsed subtags (ADR-0001).
#[napi(object)]
pub struct LanguageTag {
    /// The whole tag in canonical casing, e.g. `zh-Latn-pinyin`.
    pub tag: String,
    /// The primary language subtag, e.g. `zh`.
    pub language: String,
    /// The script subtag, e.g. `Latn`.
    pub script: Option<String>,
    /// The region subtag, e.g. `GB` in `en-GB`.
    pub region: Option<String>,
    /// The variant subtags, which usually name a notation, e.g. `pinyin`.
    pub variants: Vec<String>,
}

impl From<odict::schema::LanguageTag> for LanguageTag {
    fn from(tag: odict::schema::LanguageTag) -> Self {
        let locale = tag.locale();
        Self {
            tag: tag.into(),
            language: locale.id.language.to_string(),
            script: locale.id.script.map(|s| s.to_string()),
            region: locale.id.region.map(|r| r.to_string()),
            variants: locale.id.variants.iter().map(|v| v.to_string()).collect(),
        }
    }
}
