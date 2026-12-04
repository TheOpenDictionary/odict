use napi_derive::napi;

/// One governed argument of a valency pattern (ADR-0007).
#[napi(object)]
pub struct Argument {
    /// `subject`, `object`, or the role of a generic `arg` (e.g. `complement`).
    pub role: String,
    /// A sub-type of the role, e.g. `direct` or `indirect`.
    pub qualifier: Option<String>,
    /// The governed case as a UD `Case` value, e.g. `Dat`.
    pub case: Option<String>,
    /// The governed adposition (an entry reference), e.g. `on`.
    pub adposition: Option<String>,
    /// The governed clause type, e.g. `Inf`.
    pub clause: Option<String>,
    /// The argument's thematic role, e.g. `recipient`.
    pub thematic: Option<String>,
    /// Whether the argument may be omitted.
    pub optional: bool,
    /// Selectional restrictions, e.g. `human`.
    pub selection: Vec<String>,
}

/// A valency pattern (ADR-0007): the arguments a sense governs and how they are marked.
#[napi(object)]
pub struct Valency {
    pub arguments: Vec<Argument>,
}

impl From<odict::schema::Valency> for Valency {
    fn from(v: odict::schema::Valency) -> Self {
        Self {
            arguments: v
                .arguments
                .iter()
                .map(|slot| {
                    let a = slot.argument();
                    Argument {
                        role: slot.role().to_string(),
                        qualifier: a.qualifier.as_ref().map(|q| q.to_string()),
                        case: a.case.clone(),
                        adposition: a.adposition.as_ref().map(|e| e.to_string()),
                        clause: a.clause.clone(),
                        thematic: a.thematic.as_ref().map(|t| t.to_string()),
                        optional: a.optional,
                        selection: a.selections().into_iter().map(|s| s.to_string()).collect(),
                    }
                })
                .collect(),
        }
    }
}
