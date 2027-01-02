use std::cmp::Ordering;
use std::ops::Deref;

use crate::schema::Dictionary;

use super::blocks::{TermsBlock, TERMS_PER_BLOCK};
use super::iter::TermsReader;
use super::leb128::write_length;

pub(in crate::archive) struct TermList<'a>(Vec<&'a str>);

impl<'a> TermList<'a> {
    pub fn new(dictionary: &'a Dictionary) -> Self {
        let mut terms: Vec<&'a str> = Vec::with_capacity(dictionary.entries.len());

        for entry in dictionary.entries.iter() {
            terms.push(entry.term.as_str());
            terms.extend(entry.references().map(|term| term.as_ref()));
        }

        terms.sort_unstable();
        terms.dedup();

        Self(terms)
    }
}

impl<'a, 'b> IntoIterator for &'b TermList<'a> {
    type Item = <&'b Vec<&'a str> as IntoIterator>::Item;
    type IntoIter = <&'b Vec<&'a str> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> Deref for TermList<'a> {
    type Target = Vec<&'a str>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Every term of a dictionary, sorted. See the [module](super) for the layout.
///
/// Fields are archived in this order, so reordering them or changing their
/// types changes the file format. Renaming them doesn't.
#[derive(Debug, Default, rkyv::Archive, rkyv::Serialize)]
pub struct Terms {
    count: u32,
    /// The terms, one after another.
    text: String,
    /// The length of each term in bytes, written by [`write_length`].
    pub(super) lengths: Vec<u8>,
    /// Where to start reading for every [`TERMS_PER_BLOCK`]th term.
    pub(super) blocks: Vec<TermsBlock>,
}

impl Terms {
    /// Returns `None` if there are more terms, or more text, than the 32-bit
    /// counts and offsets can hold.
    pub(in crate::archive) fn new(sorted: &TermList) -> Option<Self> {
        let mut terms = Terms::default();

        for term in sorted.iter().copied() {
            let count = terms.count as usize;

            if count.is_multiple_of(TERMS_PER_BLOCK) {
                terms.blocks.push(TermsBlock {
                    text_offset: terms.text.len().try_into().ok()?,
                    lengths_offset: terms.lengths.len().try_into().ok()?,
                    prefix: super::prefix::prefix_of(term.as_bytes()),
                });
            }

            write_length(term.len(), &mut terms.lengths);

            terms.text.push_str(term);
            terms.count = terms.count.checked_add(1)?;
        }

        Some(terms)
    }
}

impl ArchivedTerms {
    pub fn len(&self) -> usize {
        self.count.to_native() as usize
    }

    /// Every term, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        let from_the_start = TermsReader::new(0, &self.lengths);

        from_the_start
            .take(self.len())
            .map_while(|term| self.text.as_str().get(term))
    }

    /// The term at a position.
    pub fn term_at(&self, position: usize) -> Option<&str> {
        if position >= self.len() {
            return None;
        }

        let block = position / TERMS_PER_BLOCK;
        let term = self.read_from(block)?.nth(position % TERMS_PER_BLOCK)?;

        self.text.as_str().get(term)
    }

    /// The only block that can hold a term: the last one whose first term is
    /// not after it. Returns `None` if the term comes before every term.
    fn block_for(&self, term: &[u8]) -> Option<usize> {
        let text = self.text.as_bytes();
        let prefix = super::prefix::prefix_of(term);

        // A binary search for the first block that starts after the term.
        // Every block before `low` starts at or before the term, and every
        // block from `high` on starts after it.
        let (mut low, mut high) = (0, self.blocks.len());

        while low < high {
            let middle = low + (high - low) / 2;

            let starts_at_or_before_term = match self.blocks.get(middle)?.prefix.cmp(&prefix) {
                Ordering::Less => true,
                Ordering::Greater => false,
                // The prefixes can't tell, so compare the whole first term
                Ordering::Equal => text.get(self.read_from(middle)?.next()?)? <= term,
            };

            if starts_at_or_before_term {
                low = middle + 1;
            } else {
                high = middle;
            }
        }

        low.checked_sub(1)
    }

    /// Where a term is, if it is one of the terms.
    pub fn get_position(&self, term: &str) -> Option<usize> {
        // Text sorts the same way as its bytes, and bytes can be cut anywhere.
        let (text, term) = (self.text.as_bytes(), term.as_bytes());

        let block = self.block_for(term)?;
        let first = block * TERMS_PER_BLOCK;
        let terms_in_block = TERMS_PER_BLOCK.min(self.len().checked_sub(first)?);
        let found = self
            .read_from(block)?
            .take(terms_in_block)
            .position(|other| other.len() == term.len() && text.get(other) == Some(term))?;

        Some(first + found)
    }
}

#[cfg(test)]
mod tests {
    use rkyv::util::AlignedVec;

    use super::*;

    fn archive(terms: &[String]) -> AlignedVec {
        let sorted = TermList(terms.iter().map(|term| term.as_str()).collect());
        let terms = Terms::new(&sorted).unwrap();
        rkyv::to_bytes::<rkyv::rancor::Error>(&terms).unwrap()
    }

    fn access(bytes: &[u8]) -> &ArchivedTerms {
        rkyv::access::<ArchivedTerms, rkyv::rancor::Error>(bytes).unwrap()
    }

    /// Enough terms for several blocks, with a partly filled last one. Some
    /// blocks start with terms that only differ after their first bytes.
    fn sample() -> Vec<String> {
        let mut terms: Vec<String> = (0..100).map(|i| format!("term{i:03}")).collect();
        terms.extend((0..100).map(|i| format!("the same start {i:03}")));
        terms.insert(0, String::new());
        terms.insert(1, "\0".into());
        terms.insert(2, "a".into());
        terms.insert(3, "a\0".into());
        terms.push("étude".into());
        terms.push("長い".repeat(100));
        terms
    }

    #[test]
    fn terms_are_read_back_in_order() {
        let terms = sample();
        let bytes = archive(&terms);
        let archived = access(&bytes);

        assert_eq!(archived.len(), terms.len());
        assert_eq!(archived.iter().collect::<Vec<_>>(), terms);
        for (position, term) in terms.iter().enumerate() {
            assert_eq!(archived.term_at(position), Some(term.as_str()));
        }
        assert_eq!(archived.term_at(terms.len()), None);
    }

    #[test]
    fn every_term_is_found_at_its_position() {
        let terms = sample();
        let bytes = archive(&terms);
        let archived = access(&bytes);

        for (position, term) in terms.iter().enumerate() {
            assert_eq!(archived.get_position(term), Some(position), "{term}");
        }
    }

    #[test]
    fn other_text_is_not_found() {
        let terms = sample();
        let bytes = archive(&terms[1..]);
        let archived = access(&bytes);

        // Before the first term, between two terms, between two blocks, and
        // after the last term.
        for term in [
            "",
            "term",
            "term0005",
            "term015x",
            "term099~",
            "the same start",
            "the same start 0505",
            "長",
            "龍",
        ] {
            assert_eq!(archived.get_position(term), None, "{term}");
        }
    }

    #[test]
    fn an_empty_list_has_no_terms() {
        let bytes = archive(&[]);
        let archived = access(&bytes);

        assert_eq!(archived.len(), 0);
        assert_eq!(archived.term_at(0), None);
        assert_eq!(archived.get_position("a"), None);
        assert_eq!(archived.iter().count(), 0);
    }
}
