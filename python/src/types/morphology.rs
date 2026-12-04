use pyo3::prelude::*;

/// A language-specific part of speech (ADR-0002 `<xpos>`) and the tagset that defines it.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Xpos {
    /// URI naming the tagset that defines `value`, or `None` if unknown.
    #[pyo3(get)]
    pub scheme: Option<String>,
    /// The language-specific tag, e.g. `"v5b"`.
    #[pyo3(get)]
    pub value: String,
}

/// A UD feature in canonical form (ADR-0002), e.g. `Number[psor]=Sing,Plur`.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Feature {
    /// The UD feature name, e.g. `"Number"`.
    #[pyo3(get)]
    pub name: String,
    /// The layer of a layered feature (e.g. `"psor"`), or `None`.
    #[pyo3(get)]
    pub layer: Option<String>,
    /// The feature's values, e.g. `["Sing"]`.
    #[pyo3(get)]
    pub values: Vec<String>,
}

/// The UD morphology layer (ADR-0002): UPOS, language-specific POS and features.
#[pyclass(from_py_object)]
#[derive(Clone, Debug)]
pub struct Morphology {
    /// Universal part of speech (UD UPOS), e.g. `"NOUN"`, or `None`.
    #[pyo3(get)]
    pub pos: Option<String>,
    /// Language-specific parts of speech.
    #[pyo3(get)]
    pub xpos: Vec<Xpos>,
    /// UD features.
    #[pyo3(get)]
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
