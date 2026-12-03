use napi_derive::napi;
use odict::schema::UsageChild;

/// One usage label (ADR-0003): a TEI Lex-0 category and its value.
#[napi(object)]
#[derive(Clone)]
pub struct UsageLabel {
    /// `socioCultural`, `domain`, `temporal`, `frequency`, `attitude`,
    /// `normativity`, `geographic`, or a custom `usg` type.
    pub category: String,
    pub value: String,
    /// For `geographic`: the region as a BCP 47 tag (authoritative over `value`).
    pub bcp47: Option<String>,
    /// URI of the value's data category (e.g. a LexInfo concept), if given.
    pub value_datcat: Option<String>,
}

pub fn usage_labels(usage: Option<odict::schema::Usage>) -> Vec<UsageLabel> {
    let Some(usage) = usage else {
        return vec![];
    };
    usage
        .children
        .iter()
        .map(|child| {
            let category = child.category().to_string();
            match child {
                UsageChild::Geographic(g) => UsageLabel {
                    category,
                    value: g.display.clone(),
                    bcp47: Some(g.bcp47.to_string()),
                    value_datcat: None,
                },
                UsageChild::Usg(g) => UsageLabel {
                    category,
                    value: g.value.clone(),
                    bcp47: None,
                    value_datcat: g.value_datcat.clone(),
                },
                UsageChild::SocioCultural(v)
                | UsageChild::Domain(v)
                | UsageChild::Temporal(v)
                | UsageChild::Frequency(v)
                | UsageChild::Attitude(v)
                | UsageChild::Normativity(v) => UsageLabel {
                    category,
                    value: v.value.clone(),
                    bcp47: None,
                    value_datcat: v.value_datcat.clone(),
                },
            }
        })
        .collect()
}
