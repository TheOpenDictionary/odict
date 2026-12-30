//! Reading a compiled dictionary: its entries, and the names their links
//! stand for.
//!
//! [`ArchivedDictionary`] is the file's root as it is stored. Everything
//! public here returns an owned [`Entry`]. Inside the crate, a
//! [`EntryHandle`] reads an entry in place.

use rkyv::{api::deserialize_using, rancor::Source};

use super::{
    layout::ArchivedDictionary,
    links::{InvalidLink, Resolving},
};
use crate::{
    schema::{ArchivedEntry, ArchivedEntryRef, ArchivedForm, Dictionary, Entry, EntrySet},
    Error, Result,
};

/// A handle on an entry in a compiled dictionary: the entry as it is stored,
/// together with where it is.
///
/// A stored entry doesn't hold its own term or the names of the terms it
/// links to, only how far away they are, which its dictionary can turn into
/// names. This pairs the two. Use [`EntryHandle::deserialize`] to get a complete
/// [`Entry`].
///
/// This is private to the crate: everything public returns an [`Entry`]. Code
/// in the crate that only needs a term, a rank or a link reads them from here,
/// without deserializing the entry.
#[derive(Clone, Copy)]
pub(crate) struct EntryHandle<'a> {
    pub(crate) term: &'a str,
    dictionary: &'a ArchivedDictionary,
    /// Where the entry's term is among the dictionary's terms.
    position: usize,
    entry: &'a ArchivedEntry,
}

impl std::fmt::Debug for EntryHandle<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntryHandle")
            .field("term", &self.term)
            .field("entry", &self.entry)
            .finish_non_exhaustive()
    }
}

impl<'a> EntryHandle<'a> {
    /// The name of the term that one of this entry's links points to.
    pub(crate) fn term_at(&self, link: &ArchivedEntryRef) -> Result<&'a str> {
        self.name_at(link.distance()).ok_or_else(invalid_link)
    }

    /// Follows one of this entry's links to its entry, without looking the
    /// term up. Returns `None` if the link points to a stub.
    pub(crate) fn entry_at(&self, link: &ArchivedEntryRef) -> Option<EntryHandle<'a>> {
        self.dictionary
            .handle_at(self.position_at(link.distance())?)
    }

    /// Where this entry's term is among the dictionary's terms.
    pub(crate) fn position(&self) -> usize {
        self.position
    }

    /// The position of the term that one of this entry's links points to, if
    /// the dictionary has one there.
    pub(crate) fn position_of(&self, link: &ArchivedEntryRef) -> Option<usize> {
        self.position_at(link.distance())
    }

    /// The position of the term that is `distance` terms after this entry's,
    /// if the dictionary has one there. Every link is resolved here.
    fn position_at(&self, distance: i32) -> Option<usize> {
        let distance = isize::try_from(distance).ok()?;
        let position = self.position.checked_add_signed(distance)?;
        (position < self.dictionary.terms.len()).then_some(position)
    }

    /// The name of the term that is `distance` terms after this entry's.
    fn name_at(&self, distance: i32) -> Option<&'a str> {
        self.dictionary.terms.get(self.position_at(distance)?)
    }

    pub(crate) fn rank(&self) -> Option<u32> {
        self.entry.rank.as_ref().map(|rank| rank.to_native())
    }

    #[cfg(feature = "search")]
    pub(crate) fn preview(&self, options: crate::format::preview::PreviewOptions) -> String {
        self.entry.preview(options)
    }

    /// The term to continue with when following redirects, and its entry if
    /// it has one.
    pub(crate) fn redirect(&self) -> Result<Option<(&'a str, Option<EntryHandle<'a>>)>> {
        let Some(link) = self.entry.see_also.as_ref() else {
            return Ok(None);
        };
        if !self.entry.etymologies.is_empty() {
            return Ok(None);
        }
        let term = self.term_at(link)?;
        Ok((!term.is_empty()).then(|| (term, self.entry_at(link))))
    }

    /// Copies the entry out of the file, complete: the stored fields, with
    /// the names its links stand for, and its own term, which isn't stored.
    pub(crate) fn deserialize(&self) -> Result<Entry> {
        let mut entry =
            deserialize_using::<Entry, _, rkyv::rancor::Error>(self.entry, &mut LinkTargets(*self))
                .map_err(|e| Error::Deserialize(e.to_string()))?;
        // The stored entry doesn't hold its own term, so it comes back empty
        entry.term = self.term.to_owned();
        Ok(entry)
    }

    /// Every link that starts at this entry: its `see`, then each sense's
    /// lemma and forms, in the order [`Entry::references`] lists them for an
    /// entry that isn't compiled.
    pub(crate) fn links(&self) -> Vec<(&'a ArchivedEntryRef, StoredLink<'a>)> {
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
pub(crate) enum StoredLink<'a> {
    Redirect,
    Lemma,
    Form(&'a ArchivedForm),
}

/// The deserializer for an entry: it turns each link's stored distance back
/// into the term the link points to. rkyv hands it to `AsLink` for every
/// link in the entry.
struct LinkTargets<'a>(EntryHandle<'a>);

impl<E: Source> Resolving<E> for LinkTargets<'_> {
    fn target(&self, distance: i32) -> std::result::Result<&str, E> {
        match self.0.name_at(distance) {
            Some(term) => Ok(term),
            None => rkyv::rancor::fail!(InvalidLink),
        }
    }
}

pub(crate) fn invalid_link() -> Error {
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
    pub(crate) fn iter_entries(&self) -> impl Iterator<Item = EntryHandle<'_>> {
        let slots = self.terms.iter().zip(self.entries.iter()).enumerate();
        slots.filter_map(move |(position, (term, entry))| {
            Some(EntryHandle {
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
    /// [`lookup`](crate::query::lookup) module.
    pub fn resolve(&self, term: &str) -> Result<Option<Entry>> {
        self.get_handle(term)
            .map(|entry| entry.deserialize())
            .transpose()
    }

    /// Whether a term has an entry. Unlike [`resolve`](Self::resolve), this
    /// doesn't deserialize it.
    pub fn contains(&self, term: &str) -> bool {
        self.get_handle(term).is_some()
    }

    /// Gets the entry for a term, without deserializing it.
    pub(crate) fn get_handle(&self, term: &str) -> Option<EntryHandle<'_>> {
        self.handle_at(self.terms.position(term)?)
    }

    /// The entry of the term at a position, if that term has one.
    fn handle_at(&self, position: usize) -> Option<EntryHandle<'_>> {
        let entry = self.entries.get(position)?.as_ref()?;
        Some(EntryHandle {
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

    /// The fingerprint of the dictionary this was compiled from. See
    /// [`fingerprint`](super::fingerprint).
    pub(crate) fn fingerprint(&self) -> u64 {
        self.fingerprint.to_native()
    }
}

pub(crate) fn deserialize_archived<T>(archived: &T::Archived) -> Result<T>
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

    use crate::{schema::Dictionary, OpenDictionary};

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
        assert!(dictionary.get_handle("running").is_none());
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

        let sprint = dictionary.get_handle("sprint").unwrap();
        let link = sprint.entry.see_also.as_ref().unwrap();
        assert_eq!(link.distance(), -1);
        assert_eq!(sprint.entry_at(link).unwrap().term, "run");

        // A stub has a name, but no entry to follow the link to.
        let lost = dictionary.get_handle("lost").unwrap();
        let link = lost.entry.see_also.as_ref().unwrap();
        assert_eq!(lost.term_at(link).unwrap(), "missing");
        assert!(lost.entry_at(link).is_none());
    }

    #[test]
    fn a_dictionary_without_entries_compiles() {
        let compiled = build("<dictionary></dictionary>");
        let dictionary = compiled.contents().unwrap();

        assert_eq!(dictionary.entry_count(), 0);
        assert_eq!(dictionary.entries().count(), 0);
        assert!(dictionary.lexicon().is_empty());
        assert!(dictionary.resolve("anything").unwrap().is_none());
        assert!(dictionary.deserialize().unwrap().entries.is_empty());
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
}
