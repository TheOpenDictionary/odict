use napi_derive::napi;

/// A language-specific part of speech (ADR-0002 `<xpos>`) and the tagset that defines it.
#[napi(object)]
#[derive(Clone)]
pub struct Xpos {
    pub scheme: Option<String>,
    pub value: String,
}

/// A UD feature in canonical form (ADR-0002), e.g. `Number[psor]=Sing,Plur`.
#[napi(object)]
#[derive(Clone)]
pub struct Feature {
    pub name: String,
    pub layer: Option<String>,
    pub values: Vec<String>,
}

/// The UD morphology layer (ADR-0002): UPOS, language-specific POS and features.
#[napi(object)]
#[derive(Clone)]
pub struct Morphology {
    /// Universal part of speech (UD UPOS), e.g. `NOUN`.
    pub pos: Option<String>,
    pub xpos: Vec<Xpos>,
    pub features: Vec<Feature>,
}

impl From<odict::schema::Morphology> for Morphology {
    fn from(m: odict::schema::Morphology) -> Self {
        Self {
            pos: m.pos.map(|p| p.to_string()),
            xpos: m
                .xpos()
                .into_iter()
                .map(|x| Xpos {
                    scheme: x.scheme.clone(),
                    value: x.value.clone(),
                })
                .collect(),
            features: m
                .feats()
                .into_iter()
                .map(|f| Feature {
                    name: f.name,
                    layer: f.layer,
                    values: f.values,
                })
                .collect(),
        }
    }
}
