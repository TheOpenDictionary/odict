use napi_derive::napi;

use super::Translation;

/// A romanization or other transliteration of a term (ADR-0005).
#[napi(object)]
pub struct Transliteration {
    pub bcp47: String,
    pub value: String,
}

/// A typed etymological link to a word in another language (ADR-0005): an
/// `<etymon>` (where the word came from) or a `<descendant>` (where it went).
#[napi(object)]
pub struct EtymologicalRelation {
    /// `inheritance`, `borrowing`, `cognate`, `calque`, `doublet`, … or a custom value.
    pub kind: Option<String>,
    /// A sub-type of `kind`, e.g. `learned`.
    pub qualifier: Option<String>,
    /// The other word's language (and notation) as a BCP 47 tag.
    pub bcp47: String,
    pub term: String,
    pub value_datcat: Option<String>,
    pub transliterations: Vec<Transliteration>,
    pub translations: Vec<Translation>,
}

macro_rules! from_relation {
    ($src:ty) => {
        impl From<$src> for EtymologicalRelation {
            fn from(e: $src) -> Self {
                Self {
                    kind: e.kind.map(|k| k.to_string()),
                    qualifier: e.qualifier.map(|q| q.to_string()),
                    bcp47: e.bcp47.to_string(),
                    term: e.term,
                    value_datcat: e.value_datcat,
                    transliterations: e
                        .transliterations
                        .into_iter()
                        .map(|t| Transliteration {
                            bcp47: t.bcp47.to_string(),
                            value: t.value,
                        })
                        .collect(),
                    translations: e.translations.into_iter().map(Into::into).collect(),
                }
            }
        }
    };
}

from_relation!(odict::schema::Etymon);
from_relation!(odict::schema::Descendant);
