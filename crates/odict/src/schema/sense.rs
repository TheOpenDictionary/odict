use std::hash::Hash;

use rkyv::with::{AsBox, MapNiche};

use crate::schema::{LexicalRelation, Translation};
use crate::serializable;

use super::{Definition, EntryRef, Group, Morphology, SenseRelation, Upos, Usage};

/// Creates a `SenseSet` from a list of elements.
///
/// This macro provides a convenient way to create a `SenseSet` (which is a type alias for `IndexSet<Sense>`)
/// with pre-allocated capacity based on the number of elements provided.
///
/// # Examples
///
/// ```ignore
/// use odict::senseset;
/// use odict::schema::Sense;
///
/// let set = senseset![sense1, sense2, sense3];
/// ```
#[macro_export]
macro_rules! senseset {
    ($($value:expr,)+) => { senseset!($($value),+) };
    ($($value:expr),*) => {
        {
            const CAP: usize = <[()]>::len(&[$({ stringify!($value); }),*]);
            let mut set = $crate::schema::SenseSet::with_capacity(CAP);
            $(
                set.insert($value);
            )*
            set
        }
    };
}

serializable! {
  #[repr(u8)]
  pub enum DefinitionType {
    #[serde(rename = "group")]
    Group(Group),

    #[serde(rename = "definition")]
    Definition(Definition),
  }
}

serializable! {
  #[derive(Default)]
  #[serde(rename = "sense", from = "super::legacy::SenseInput")]
  pub struct Sense {
    /// The UD morphology layer (ADR-0002): UPOS + xpos + features. Replaces the
    /// former `@pos` enum (UPOS now lives in `morphology.pos`).
    #[serde(default, rename = "morphology")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub morphology: Option<Morphology>,

    /// The usage axis (ADR-0003): register/domain/style labels, structured by
    /// TEI Lex-0 + LexInfo. A sibling of `morphology`.
    #[serde(default, rename = "usage")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,

    #[serde(rename = "@lemma")]
    #[rkyv(with = MapNiche<AsBox>)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lemma: Option<EntryRef>,

    #[serde(default, rename = "$value")]
    pub definitions: Vec<DefinitionType>,

    #[serde(default, rename = "tag")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[rkyv(with = rkyv::with::Map<crate::intern::Intern>)]
    pub tags: Vec<String>,

    #[serde(default, rename = "translation")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub translations: Vec<Translation>,

    /// Typed lexical relations to other entries (ADR-0003) — formerly `<form>`.
    #[serde(default, rename = "lexical")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lexical: Vec<LexicalRelation>,

    /// Typed lexico-semantic relations to other entries (ADR-0004): the
    /// `SenseRelation` twin of `lexical`, on the OntoLex meaning axis.
    #[serde(default, rename = "semantic")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub semantic: Vec<SenseRelation>,
  }
}

impl Sense {
    /// The sense's UPOS (ADR-0002), or `None` when no `<morphology pos="…">` was
    /// declared. This is the sense's identity within an etymology's `SenseSet`.
    pub fn upos(&self) -> Option<Upos> {
        self.morphology.as_ref().and_then(|m| m.pos)
    }

    /// The UPOS as a display string (empty when no POS is declared) — for
    /// human-facing output (markdown, pretty-print, SQL column).
    pub fn pos_label(&self) -> String {
        self.upos().map(|p| p.to_string()).unwrap_or_default()
    }
}

impl Hash for Sense {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.upos().hash(state);
    }
}

impl Hash for ArchivedSense {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.morphology
            .as_ref()
            .and_then(|m| m.pos.as_ref())
            .hash(state);
    }
}
