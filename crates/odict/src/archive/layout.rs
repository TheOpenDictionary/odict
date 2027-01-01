//! The root of an `.odict` file: what it stores, and how it is written and
//! opened.
//!
//! The decompressed content of a file is an 8-byte header that names this
//! layout, followed by one rkyv archive whose root is [`Compiled`].

use rkyv::{
    api::serialize_using,
    ser::Serializer,
    util::{with_arena, AlignedVec},
    with::{Map, MapNiche},
};

use super::{
    fingerprint,
    intern::{Interner, InterningAdapter},
    links::{AtPosition, LinkingAdapter},
    terms::{TermList, Terms},
};
use crate::{
    schema::{Dictionary, Entry, ID},
    Error, Result,
};

/// Identifies the archive layout, and precedes the archive in the payload of
/// every `.odict` file. The last byte is the layout version. The letters are
/// historical: the layout was first called the term graph.
const ARCHIVE_HEADER: &[u8; 8] = b"ODTG\0\0\0\x01";

/// What an `.odict` file stores.
///
/// It borrows the entries, so compiling doesn't copy them.
#[derive(rkyv::Archive, rkyv::Serialize)]
pub struct Compiled<'a> {
    pub id: ID,
    pub name: Option<String>,
    /// A hash of the dictionary this was compiled from, from
    /// [`fingerprint::of`]. A search index stores the one it was
    /// built from, which is how a search can tell that its index is for
    /// another version of the dictionary.
    pub(crate) fingerprint: u64,
    /// Every term, sorted: those with entries and the stubs.
    pub(crate) terms: Terms,
    /// The entry for each of `terms`, in the same order. Stubs have none.
    ///
    /// While compiling, an entry comes with its position, which is where its
    /// links are measured from. The position isn't stored: in a file, it is
    /// the index of the slot.
    #[rkyv(with = Map<MapNiche<AtPosition>>)]
    pub(crate) entries: Vec<Option<(u32, &'a Entry)>>,
}

/// A compiled dictionary, as it is stored.
pub type ArchivedDictionary = ArchivedCompiled<'static>;

/// Lists every term of a dictionary, sorted.
fn sorted_terms(dictionary: &Dictionary) -> Vec<&str> {
    let mut terms: Vec<&str> = Vec::with_capacity(dictionary.entries.len());
    for entry in dictionary.entries.iter() {
        terms.push(entry.term.as_str());
        terms.extend(entry.references().map(|term| term.as_ref()));
    }
    terms.sort_unstable();
    terms.dedup();
    terms
}

/// Serializes a dictionary as the content of an `.odict` file.
pub(crate) fn serialize(dictionary: &Dictionary) -> Result<AlignedVec> {
    let sorted = TermList::new(dictionary);

    let terms = Terms::new(&sorted)
        .ok_or_else(|| Error::Other("the dictionary has too many terms".into()))?;

    // One slot per term, stubs included, so that an entry's position is its
    // term's. `Terms::new` has made sure that every position fits in a `u32`.
    let entries = (0u32..)
        .zip(&sorted)
        .map(|(position, term)| Some((position, dictionary.entries.get(*term)?)))
        .collect();

    let compiled = Compiled {
        id: dictionary.id.clone(),
        name: dictionary.name.clone(),
        fingerprint: fingerprint::of(dictionary)?,
        terms,
        entries,
    };

    // Where a link's target is. An entry's own position needs no search.
    let position_of = |term: &str| u32::try_from(sorted.binary_search(&term).ok()?).ok();

    let archive = with_arena(|arena| {
        let mut serializer = LinkingAdapter::new(
            InterningAdapter::new(
                Serializer::new(AlignedVec::<16>::new(), arena.acquire(), ()),
                Interner::<String>::default(),
            ),
            position_of,
        );
        serialize_using::<_, rkyv::rancor::Error>(&compiled, &mut serializer)?;
        Ok(serializer.into_serializer().into_serializer().into_writer())
    })
    .map_err(Error::InvalidBuffer)?;

    let mut content = AlignedVec::with_capacity(ARCHIVE_HEADER.len() + archive.len());
    content.extend_from_slice(ARCHIVE_HEADER);
    content.extend_from_slice(&archive);
    Ok(content)
}

/// Accesses the archive in the decompressed content of an `.odict` file.
pub(crate) fn access(content: &[u8]) -> Result<&ArchivedDictionary> {
    Ok(rkyv::access::<ArchivedDictionary, rkyv::rancor::Error>(
        strip_header(content)?,
    )?)
}

/// Fails if the content doesn't start with the header of this layout, which
/// is how a file that an earlier release wrote is told apart.
pub(crate) fn check_header(content: &[u8]) -> Result<()> {
    strip_header(content).map(|_| ())
}

fn strip_header(content: &[u8]) -> Result<&[u8]> {
    content
        .strip_prefix(ARCHIVE_HEADER)
        .ok_or(Error::UnsupportedLayout)
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;
    use crate::OpenDictionary;

    #[test]
    fn content_without_the_header_is_rejected() {
        let mut compiled = Dictionary::from_str(r#"<dictionary><entry term="a" /></dictionary>"#)
            .unwrap()
            .build()
            .unwrap();
        assert!(compiled.content.starts_with(ARCHIVE_HEADER));
        assert!(OpenDictionary::from_bytes(compiled.to_bytes().unwrap()).is_ok());

        let mut archive = AlignedVec::new();
        archive.extend_from_slice(&compiled.content[ARCHIVE_HEADER.len()..]);
        compiled.content = archive;

        assert!(matches!(
            OpenDictionary::from_bytes(compiled.to_bytes().unwrap()),
            Err(Error::UnsupportedLayout)
        ));
    }
}
