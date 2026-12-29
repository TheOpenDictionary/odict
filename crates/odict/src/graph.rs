//! Compiled dictionaries, read as a graph of terms.
//!
//! An `.odict` file keeps every term once, in one sorted list, and stores
//! entries as the same structs that are read from XML.
//!
//! The words this module uses:
//!
//! - **Term**: a headword, or a word that an entry refers to. Every term is
//!   stored once, in `Compiled::terms`, sorted.
//! - **Position**: where a term is in that sorted list. Terms are found by
//!   name with a binary search, and by position directly.
//! - **Entry**: what the dictionary says about a term. `Compiled::entries`
//!   has one slot per term, in the same order as the terms, so a term and its
//!   entry share a position.
//! - **Stub**: a term that an entry refers to but that has no entry of its
//!   own. Its slot is empty. It has a name, and nothing can be looked up.
//! - **Link**: a `see`, `lemma` or form. It is stored as a distance: the
//!   position of the term it names, minus the position of the entry that
//!   holds it. See `link.rs` for how that is written and read.
//! - **View** ([`EntryView`]): a stored entry together with its position and
//!   its dictionary, which is what it takes to turn distances back into names.

use rkyv::{
    api::{deserialize_using, serialize_using},
    rancor::Source,
    ser::Serializer,
    util::{with_arena, AlignedVec},
    with::{InlineAsBox, Map, MapNiche},
};

use crate::{
    intern::{Interner, InterningAdapter},
    link::{InvalidLink, LinkingAdapter, Resolving},
    schema::{
        ArchivedEntry, ArchivedEntryRef, ArchivedForm, Dictionary, Entry, EntrySet, FormKind, ID,
    },
    terms::Terms,
    Error, Result,
};

/// Identifies the archive layout, and precedes the archive in the payload of
/// every `.odict` file. The last byte is the layout version.
const ARCHIVE_HEADER: &[u8; 8] = b"ODTG\0\0\0\x01";

#[derive(Clone, Debug)]
pub struct TermRelationship<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub relation: Relation,
}

/// The kind of a link between two terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    Redirect,
    Lemma,
    Form {
        kind: Option<FormKind>,
        tags: Vec<String>,
    },
}

/// What an `.odict` file stores.
///
/// It borrows the entries, so compiling doesn't copy them.
#[derive(rkyv::Archive, rkyv::Serialize)]
pub struct Compiled<'a> {
    pub id: ID,
    pub name: Option<String>,
    /// A hash of the dictionary this was compiled from, from
    /// [`Dictionary::fingerprint`]. A search index stores the one it was
    /// built from, which is how a search can tell that its index is for
    /// another version of the dictionary.
    pub(crate) fingerprint: u64,
    /// Every term, sorted: those with entries and the stubs.
    pub(crate) terms: Terms,
    /// The entry for each of `terms`, in the same order. Stubs have none.
    #[rkyv(with = Map<MapNiche<InlineAsBox>>)]
    pub(crate) entries: Vec<Option<&'a Entry>>,
}

/// A compiled dictionary, as it is stored.
pub type ArchivedDictionary = ArchivedCompiled<'static>;

/// An entry in a compiled dictionary, read in place.
///
/// Getting one copies nothing, which makes it the fastest way to read a
/// compiled dictionary. [`ArchivedDictionary::view`],
/// [`ArchivedDictionary::views`], [`ArchivedDictionary::lookup_views`] and
/// [`ArchivedDictionary::split_views`] return them. The methods without
/// `view` in their names return a complete, owned [`Entry`] instead, which is
/// simpler to work with and is what most code should use.
///
/// A stored entry doesn't hold its own term or the names of the terms it
/// links to, only how far away they are, which its dictionary can turn into
/// names. A view pairs the stored entry with its dictionary:
///
/// - [`term`](Self::term) is the entry's own term.
/// - [`entry`](Self::entry) is the stored entry. Its definitions, examples
///   and so on can be read from it directly.
/// - [`term_at`](Self::term_at) and [`entry_at`](Self::entry_at) follow a
///   `see`, a `lemma` or a form's term, which are stored as links.
/// - [`deserialize`](Self::deserialize) builds the owned [`Entry`], with
///   every name filled in.
#[derive(Clone, Copy)]
pub struct EntryView<'a> {
    pub(crate) term: &'a str,
    dictionary: &'a ArchivedDictionary,
    /// Where the entry's term is among the dictionary's terms.
    position: usize,
    entry: &'a ArchivedEntry,
}

impl std::fmt::Debug for EntryView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryView")
            .field("term", &self.term)
            .field("entry", &self.entry)
            .finish_non_exhaustive()
    }
}

impl<'a> EntryView<'a> {
    /// The entry's term.
    pub fn term(&self) -> &'a str {
        self.term
    }

    /// The entry as it is stored.
    ///
    /// Its `term` is empty, and its `see_also`, each sense's `lemma` and
    /// each form's `term` are links, not names: use [`term`](Self::term) and
    /// [`term_at`](Self::term_at) for those. Everything else reads as it is.
    pub fn entry(&self) -> &'a ArchivedEntry {
        self.entry
    }

    /// The name of the term that one of this entry's links points to.
    ///
    /// The link has to come from this entry. Returns an error if it points
    /// outside the dictionary, which only happens when the file is damaged.
    pub fn term_at(&self, link: &ArchivedEntryRef) -> Result<&'a str> {
        self.term_at_distance(link.distance())
            .ok_or_else(invalid_link)
    }

    /// Follows one of this entry's links to its entry, without looking the
    /// term up. Returns `None` if the term it points to has no entry.
    pub fn entry_at(&self, link: &ArchivedEntryRef) -> Option<EntryView<'a>> {
        self.dictionary
            .entry_at_position(self.target(link.distance())?)
    }

    /// The position of the term that is `distance` terms after this entry's,
    /// if the dictionary has one there.
    fn target(&self, distance: i32) -> Option<usize> {
        let distance = isize::try_from(distance).ok()?;
        let target = self.position.checked_add_signed(distance)?;
        (target < self.dictionary.terms.len()).then_some(target)
    }

    fn term_at_distance(&self, distance: i32) -> Option<&'a str> {
        self.dictionary.terms.get(self.target(distance)?)
    }

    /// The entry's rank, if it has one.
    pub fn rank(&self) -> Option<u32> {
        self.entry.rank.as_ref().map(|rank| rank.to_native())
    }

    #[cfg(feature = "search")]
    pub(crate) fn preview(&self, options: crate::preview::PreviewOptions) -> String {
        self.entry.preview(options)
    }

    /// The term to continue with when following redirects, and its entry if
    /// it has one.
    pub(crate) fn redirect(&self) -> Result<Option<(&'a str, Option<EntryView<'a>>)>> {
        let Some(link) = self.entry.see_also.as_ref() else {
            return Ok(None);
        };
        if !self.entry.etymologies.is_empty() {
            return Ok(None);
        }
        let term = self.term_at(link)?;
        Ok((!term.is_empty()).then(|| (term, self.entry_at(link))))
    }

    /// Builds the complete, owned entry.
    pub fn deserialize(&self) -> Result<Entry> {
        deserialize_using::<Entry, _, rkyv::rancor::Error>(self.entry, &mut Names(*self))
            .map_err(|e| Error::Deserialize(e.to_string()))
    }

    /// Every link that starts at this entry: its `see`, then each sense's
    /// lemma and forms. [`Entry::relationships`] walks an entry that isn't
    /// compiled in the same order.
    fn links(&self) -> Vec<(&'a ArchivedEntryRef, StoredLink<'a>)> {
        let mut links = Vec::new();
        if let Some(target) = self.entry.see_also.as_ref() {
            links.push((target, StoredLink::Redirect));
        }
        let senses = self.entry.etymologies.iter().flat_map(|e| e.senses.iter());
        for sense in senses {
            if let Some(target) = sense.lemma.as_ref() {
                links.push((target, StoredLink::Lemma));
            }
            for form in sense.forms.iter() {
                links.push((&form.term, StoredLink::Form(form)));
            }
        }
        links
    }
}

/// The kind of a link in a compiled entry. It borrows the form it came from,
/// so that listing links copies nothing.
enum StoredLink<'a> {
    Redirect,
    Lemma,
    Form(&'a ArchivedForm),
}

impl StoredLink<'_> {
    fn relation(&self) -> Result<Relation> {
        Ok(match self {
            Self::Redirect => Relation::Redirect,
            Self::Lemma => Relation::Lemma,
            Self::Form(form) => Relation::Form {
                kind: form
                    .kind
                    .as_ref()
                    .map(deserialize_archived::<FormKind>)
                    .transpose()?,
                tags: form.tags.iter().map(|tag| tag.to_string()).collect(),
            },
        })
    }
}

/// Gives an entry its names back when it is deserialized.
struct Names<'a>(EntryView<'a>);

impl<E: Source> Resolving<E> for Names<'_> {
    fn headword(&self) -> std::result::Result<&str, E> {
        Ok(self.0.term)
    }

    fn term(&self, distance: i32) -> std::result::Result<&str, E> {
        match self.0.term_at_distance(distance) {
            Some(term) => Ok(term),
            None => rkyv::rancor::fail!(InvalidLink),
        }
    }
}

/// Lists every term of a dictionary, sorted.
fn terms(dictionary: &Dictionary) -> Vec<&str> {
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
    let terms = terms(dictionary);
    let compiled = Compiled {
        id: dictionary.id.clone(),
        name: dictionary.name.clone(),
        fingerprint: dictionary.fingerprint()?,
        terms: Terms::new(terms.iter().copied())
            .ok_or_else(|| Error::Other("the dictionary has too many terms".into()))?,
        entries: terms
            .iter()
            .map(|term| dictionary.entries.get(*term))
            .collect(),
    };
    let position_of = |term: &str| u32::try_from(terms.binary_search(&term).ok()?).ok();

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
/// is how a file from before the term graph is told apart.
pub(crate) fn check_header(content: &[u8]) -> Result<()> {
    strip_header(content).map(|_| ())
}

fn strip_header(content: &[u8]) -> Result<&[u8]> {
    content
        .strip_prefix(ARCHIVE_HEADER)
        .ok_or(Error::UnsupportedLayout)
}

fn invalid_link() -> Error {
    Error::Other(InvalidLink.to_string())
}

impl ArchivedDictionary {
    /// Iterates over every entry, in term order, deserializing each one as it
    /// is reached.
    ///
    /// To read only the terms, use [`lexicon`](Self::lexicon), which doesn't
    /// deserialize anything.
    pub fn entries(&self) -> impl Iterator<Item = Result<Entry>> + '_ {
        self.iter_entries().map(|entry| entry.deserialize())
    }

    /// Iterates over every entry, in term order, without deserializing them.
    pub fn views(&self) -> impl Iterator<Item = EntryView<'_>> {
        self.iter_entries()
    }

    pub(crate) fn iter_entries(&self) -> impl Iterator<Item = EntryView<'_>> {
        let slots = self.terms.iter().zip(self.entries.iter()).enumerate();
        slots.filter_map(move |(position, (term, entry))| {
            Some(EntryView {
                term,
                dictionary: self,
                position,
                entry: entry.as_ref()?.get(),
            })
        })
    }

    pub fn entry_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_some()).count()
    }

    /// Gets the entry for a term. Stubs have none.
    ///
    /// Returns an error if the entry can't be deserialized, which only happens
    /// when the file is damaged.
    ///
    /// For case-insensitive matching and redirects, see the
    /// [`lookup`](crate::core::lookup) module.
    pub fn resolve(&self, term: &str) -> Result<Option<Entry>> {
        self.view(term).map(|entry| entry.deserialize()).transpose()
    }

    /// Whether a term has an entry. Unlike [`resolve`](Self::resolve), this
    /// doesn't deserialize it.
    pub fn contains(&self, term: &str) -> bool {
        self.view(term).is_some()
    }

    /// Gets the entry for a term, without deserializing it. Terms that have
    /// no entry give `None`.
    pub fn view(&self, term: &str) -> Option<EntryView<'_>> {
        self.entry_at_position(self.terms.position(term)?)
    }

    fn entry_at_position(&self, position: usize) -> Option<EntryView<'_>> {
        let entry = self.entries.get(position)?.as_ref()?;
        Some(EntryView {
            term: self.terms.get(position)?,
            dictionary: self,
            position,
            entry,
        })
    }

    pub fn deserialize(&self) -> Result<Dictionary> {
        let mut entries = EntrySet::with_capacity(self.entry_count());
        for entry in self.iter_entries() {
            entries.insert(entry.deserialize()?);
        }

        Ok(Dictionary {
            id: deserialize_archived(&self.id)?,
            name: self.name.as_ref().map(|name| name.to_string()),
            entries,
        })
    }

    /// Finds every relationship that is reachable from a term, in either
    /// direction. Returns `None` if the dictionary doesn't mention the term.
    ///
    /// Files don't store incoming links, so this reads the whole dictionary.
    pub fn connected_relationships(&self, term: &str) -> Result<Option<Vec<TermRelationship<'_>>>> {
        let Some(start) = self.terms.position(term) else {
            return Ok(None);
        };

        let mut groups = Groups::new(self.terms.len());
        for entry in self.iter_entries() {
            for (link, _) in entry.links() {
                let target = entry.target(link.distance());
                groups.join(entry.position, target.ok_or_else(invalid_link)?);
            }
        }

        let group = groups.find(start);
        let mut relationships = Vec::new();
        for entry in self.iter_entries() {
            if groups.find(entry.position) != group {
                continue;
            }
            for (link, kind) in entry.links() {
                relationships.push(TermRelationship {
                    source: entry.term,
                    target: entry.term_at(link)?,
                    relation: kind.relation()?,
                });
            }
        }

        Ok(Some(relationships))
    }
}

/// Connected groups of terms. Each term is known by its position, and each
/// group by the position of one of its terms.
struct Groups(Vec<usize>);

impl Groups {
    fn new(terms: usize) -> Self {
        Self((0..terms).collect())
    }

    /// The position that identifies the group a term is in.
    fn find(&mut self, mut term: usize) -> usize {
        while self.0[term] != term {
            self.0[term] = self.0[self.0[term]];
            term = self.0[term];
        }
        term
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a] = b;
    }
}

fn deserialize_archived<T>(archived: &T::Archived) -> Result<T>
where
    T: rkyv::Archive,
    T::Archived: rkyv::Deserialize<T, rkyv::api::high::HighDeserializer<rkyv::rancor::Error>>,
{
    rkyv::deserialize::<T, rkyv::rancor::Error>(archived)
        .map_err(|e| Error::Deserialize(e.to_string()))
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;
    use crate::OpenDictionary;

    fn build(xml: &str) -> OpenDictionary {
        Dictionary::from_str(xml).unwrap().build().unwrap()
    }

    #[test]
    fn terms_are_sorted_and_include_stubs() {
        let compiled = build(
            r#"<dictionary>
                <entry term="run">
                    <ety><sense lemma="move"><form term="ran" /><form term="running" /></sense></ety>
                </entry>
                <entry term="ran" see="run" />
                <entry term="sprint" see="running" />
            </dictionary>"#,
        );
        let dictionary = compiled.contents().unwrap();

        assert_eq!(
            dictionary.terms.iter().collect::<Vec<_>>(),
            ["move", "ran", "run", "running", "sprint"]
        );
        assert_eq!(dictionary.entry_count(), 3);
        assert_eq!(dictionary.lexicon(), ["ran", "run", "sprint"]);
        assert!(dictionary.view("running").is_none());
        assert!(!dictionary.contains("running"));
        assert!(dictionary.contains("run"));
    }

    #[test]
    fn links_lead_to_entries_without_a_lookup() {
        let compiled = build(
            r#"<dictionary>
                <entry term="run"><ety><sense><definition value="move fast" /></sense></ety></entry>
                <entry term="sprint" see="run" />
                <entry term="lost" see="missing" />
            </dictionary>"#,
        );
        let dictionary = compiled.contents().unwrap();

        let sprint = dictionary.view("sprint").unwrap();
        let link = sprint.entry.see_also.as_ref().unwrap();
        assert_eq!(link.distance(), -1);
        assert_eq!(sprint.entry_at(link).unwrap().term, "run");

        // A stub has a name, but no entry to follow the link to.
        let lost = dictionary.view("lost").unwrap();
        let link = lost.entry.see_also.as_ref().unwrap();
        assert_eq!(lost.term_at(link).unwrap(), "missing");
        assert!(lost.entry_at(link).is_none());
    }

    #[test]
    fn terms_are_stored_once() {
        let compiled = Dictionary::from_str(
            r#"<dictionary>
                <entry term="a-rather-long-headword" />
                <entry term="b" see="a-rather-long-headword" />
                <entry term="c" see="a-rather-long-headword" />
            </dictionary>"#,
        )
        .unwrap()
        .build()
        .unwrap();
        let occurrences = compiled
            .content
            .windows("a-rather-long-headword".len())
            .filter(|window| *window == b"a-rather-long-headword")
            .count();

        assert_eq!(occurrences, 1);
    }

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
