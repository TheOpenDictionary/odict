//! The list of a compiled dictionary's terms.
//!
//! Every term is stored once, sorted, and a term is known by its position in
//! that order. This module answers two questions: which term is at a position
//! ([`ArchivedTerms::get`]), and at which position is a term
//! ([`ArchivedTerms::position`]).
//!
//! # What is stored
//!
//! For the terms `cat`, `dog` and `étude`:
//!
//! ```text
//! text     "catdogétude"   the terms, one after another, with nothing between
//! lengths  [3, 3, 6]       how many bytes each term takes, in the same order
//! ```
//!
//! That is all it takes to read the terms from the first to the last: take 3
//! bytes, then 3, then 6. It is not enough to jump to the term at position
//! 100,000, because where a term starts is the sum of every length before it.
//!
//! # Blocks
//!
//! So the terms are divided into blocks of [`TERMS_PER_BLOCK`] terms, and for
//! the first term of each block a [`Block`] says where to start reading:
//!
//! ```text
//! position   0 .. 15      16 .. 31     32 .. 47     ...
//!            └ block 0    └ block 1    └ block 2
//! ```
//!
//! - **The term at a position** is in block `position / 16`. Start reading
//!   where that block starts and skip `position % 16` terms.
//! - **The position of a term** takes two steps. A binary search over the
//!   blocks finds the one block that can hold the term, by comparing the term
//!   with each block's first term. Then the 16 terms of that block are read
//!   one by one.
//!
//! A block also keeps the first 8 bytes of its first term (its
//! [`Block::prefix`]), so most steps of the binary search compare 8 bytes
//! that sit next to each other instead of reading the text.
//!
//! # Why not one offset per term
//!
//! A start offset for every term would make both questions simpler to answer,
//! and would take 4 bytes per term. A length takes 1 byte for nearly every
//! term and compresses well, and a block costs 16 bytes for 16 terms.

use std::{cmp::Ordering, ops::Range};

/// How many terms a block covers.
const TERMS_PER_BLOCK: usize = 16;

/// Every term of a dictionary, sorted. See the [module](self) for the layout.
///
/// Fields are archived in this order, so reordering them or changing their
/// types changes the file format. Renaming them doesn't.
#[derive(Debug, Default, rkyv::Archive, rkyv::Serialize)]
pub struct Terms {
    count: u32,
    /// The terms, one after another.
    text: String,
    /// The length of each term in bytes, written by [`write_length`].
    lengths: Vec<u8>,
    /// Where to start reading for every [`TERMS_PER_BLOCK`]th term.
    blocks: Vec<Block>,
}

/// Where the first term of a block is.
#[derive(Debug, rkyv::Archive, rkyv::Serialize)]
struct Block {
    /// Where the term starts in [`Terms::text`].
    text_offset: u32,
    /// Where the term's length starts in [`Terms::lengths`].
    lengths_offset: u32,
    /// How the term starts.
    prefix: Prefix,
}

/// The first bytes of a term, followed by zeros if it is shorter.
///
/// Two prefixes are in the same order as their terms, or are equal. So
/// comparing prefixes settles which of two terms comes first, unless the
/// prefixes are equal.
type Prefix = [u8; 8];

fn prefix_of(term: &[u8]) -> Prefix {
    let mut prefix = Prefix::default();
    let shared = term.len().min(prefix.len());
    prefix[..shared].copy_from_slice(&term[..shared]);
    prefix
}

/// Appends a length as LEB128: seven bits per byte, lowest first, with the
/// top bit set on every byte but the last. A length under 128 takes one byte.
fn write_length(mut length: usize, lengths: &mut Vec<u8>) {
    while length >= 0x80 {
        lengths.push(length as u8 | 0x80);
        length >>= 7;
    }
    lengths.push(length as u8);
}

/// Reads one length that [`write_length`] wrote, and returns it with the
/// bytes that follow it.
fn read_length(lengths: &[u8]) -> Option<(usize, &[u8])> {
    let mut length = 0;
    let mut shift = 0;
    let mut rest = lengths;
    loop {
        let (byte, after) = rest.split_first()?;
        rest = after;
        length |= usize::from(byte & 0x7f).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            return Some((length, rest));
        }
        shift += 7;
    }
}

impl Terms {
    /// `sorted` has to be in ascending order, without repeats.
    ///
    /// Returns `None` if there are more terms, or more text, than the 32-bit
    /// counts and offsets can hold.
    pub fn new<'a>(sorted: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut terms = Terms::default();
        for term in sorted {
            let starts_a_block = (terms.count as usize).is_multiple_of(TERMS_PER_BLOCK);
            if starts_a_block {
                terms.blocks.push(Block {
                    text_offset: terms.text.len().try_into().ok()?,
                    lengths_offset: terms.lengths.len().try_into().ok()?,
                    prefix: prefix_of(term.as_bytes()),
                });
            }
            write_length(term.len(), &mut terms.lengths);
            terms.text.push_str(term);
            terms.count = terms.count.checked_add(1)?;
        }
        Some(terms)
    }
}

/// Reads terms one after another from some point in the list. Each item is
/// where a term is in the text.
struct Reader<'a> {
    /// Where the next term starts in the text.
    text_offset: usize,
    /// The lengths of the next term and of every term after it.
    lengths: &'a [u8],
}

impl Iterator for Reader<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Range<usize>> {
        let (length, rest) = read_length(self.lengths)?;
        self.lengths = rest;
        let term = self.text_offset..self.text_offset.checked_add(length)?;
        self.text_offset = term.end;
        Some(term)
    }
}

impl ArchivedTerms {
    pub fn len(&self) -> usize {
        self.count.to_native() as usize
    }

    /// Every term, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        let from_the_start = Reader {
            text_offset: 0,
            lengths: &self.lengths,
        };
        from_the_start
            .take(self.len())
            .map_while(|term| self.text.as_str().get(term))
    }

    /// The term at a position.
    pub fn get(&self, position: usize) -> Option<&str> {
        if position >= self.len() {
            return None;
        }
        let block = position / TERMS_PER_BLOCK;
        let term = self.read_from(block)?.nth(position % TERMS_PER_BLOCK)?;
        self.text.as_str().get(term)
    }

    /// Where a term is, if it is one of the terms.
    pub fn position(&self, term: &str) -> Option<usize> {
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

    /// Starts reading at the first term of a block.
    fn read_from(&self, block: usize) -> Option<Reader<'_>> {
        let block = self.blocks.get(block)?;
        Some(Reader {
            text_offset: block.text_offset.to_native() as usize,
            lengths: self
                .lengths
                .get(block.lengths_offset.to_native() as usize..)?,
        })
    }

    /// The only block that can hold a term: the last one whose first term is
    /// not after it. Returns `None` if the term comes before every term.
    fn block_for(&self, term: &[u8]) -> Option<usize> {
        let text = self.text.as_bytes();
        let prefix = prefix_of(term);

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
}

#[cfg(test)]
mod tests {
    use rkyv::util::AlignedVec;

    use super::*;

    fn archive(terms: &[String]) -> AlignedVec {
        let terms = Terms::new(terms.iter().map(|term| term.as_str())).unwrap();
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
            assert_eq!(archived.get(position), Some(term.as_str()));
        }
        assert_eq!(archived.get(terms.len()), None);
    }

    #[test]
    fn every_term_is_found_at_its_position() {
        let terms = sample();
        let bytes = archive(&terms);
        let archived = access(&bytes);

        for (position, term) in terms.iter().enumerate() {
            assert_eq!(archived.position(term), Some(position), "{term}");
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
            assert_eq!(archived.position(term), None, "{term}");
        }
    }

    #[test]
    fn an_empty_list_has_no_terms() {
        let bytes = archive(&[]);
        let archived = access(&bytes);

        assert_eq!(archived.len(), 0);
        assert_eq!(archived.get(0), None);
        assert_eq!(archived.position("a"), None);
        assert_eq!(archived.iter().count(), 0);
    }
}
