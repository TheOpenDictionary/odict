use super::etymon::EtymologicalRelation;
use super::pronunciation::Pronunciation;
use super::sense::Sense;

#[napi(object)]
pub struct Etymology {
    pub id: Option<String>,
    pub pronunciations: Vec<Pronunciation>,
    pub description: Option<String>,
    /// The import stratum, e.g. a Sino-Japanese reading layer (ADR-0005).
    pub stratum: Option<String>,
    /// Where the word came from (ADR-0005).
    pub etymons: Vec<EtymologicalRelation>,
    /// Words in other languages that came from it (ADR-0005).
    pub descendants: Vec<EtymologicalRelation>,
    pub senses: Vec<Sense>,
}

impl From<odict::schema::Etymology> for Etymology {
    fn from(ety: odict::schema::Etymology) -> Self {
        Self {
            id: ety.id,
            pronunciations: ety.pronunciations.into_iter().map(Into::into).collect(),
            description: ety.description,
            stratum: ety.stratum,
            etymons: ety.etymons.into_iter().map(Into::into).collect(),
            descendants: ety.descendants.into_iter().map(Into::into).collect(),
            senses: ety.senses.into_iter().map(|s| s.into()).collect(),
        }
    }
}
