//! The list of a compiled dictionary's terms.

use std::ops::Range;

/// How many terms share one entry in the index.
const BLOCK: usize = 16;

/// Every term of a dictionary, sorted, as one piece of text.
///
/// Terms are found with a binary search, so no hash table is stored, and they
/// have no pointer or length of their own beside them, only a byte or two in
/// `lengths`. Both would take more room in a compressed file than the terms
/// do.
#[derive(Debug, Default, rkyv::Archive, rkyv::Serialize)]
pub struct Terms {
    count: u32,
    /// The terms, one after another.
    text: String,
    /// The length of each term in bytes, as LEB128.
    lengths: Vec<u8>,
    /// Where every block of [`BLOCK`] terms starts.
    blocks: Vec<Block>,
}

/// Where a block of terms starts in the text and in the lengths.
#[derive(Debug, rkyv::Archive, rkyv::Serialize)]
struct Block {
    text: u32,
    lengths: u32,
}

impl Terms {
    /// `sorted` has to be in ascending order, without repeats.
    pub fn new<'a>(sorted: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut terms = Terms::default();
        for term in sorted {
            if terms.blocks.len() * BLOCK == terms.count as usize {
                terms.blocks.push(Block {
                    text: terms.text.len().try_into().ok()?,
                    lengths: terms.lengths.len().try_into().ok()?,
                });
            }
            let mut length = term.len();
            while length >= 0x80 {
                terms.lengths.push(length as u8 | 0x80);
                length >>= 7;
            }
            terms.lengths.push(length as u8);
            terms.text.push_str(term);
            terms.count = terms.count.checked_add(1)?;
        }
        Some(terms)
    }
}

/// Reads where terms are in the text, one after another.
struct Cursor<'a> {
    /// Where the next term starts in the text.
    start: usize,
    lengths: &'a [u8],
}

impl Iterator for Cursor<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Range<usize>> {
        let mut length = 0;
        let mut shift = 0;
        loop {
            let (byte, rest) = self.lengths.split_first()?;
            self.lengths = rest;
            length |= usize::from(byte & 0x7f).checked_shl(shift)?;
            if byte & 0x80 == 0 {
                break;
            }
            shift += 7;
        }
        let term = self.start..self.start.checked_add(length)?;
        self.start = term.end;
        Some(term)
    }
}

impl ArchivedTerms {
    pub fn len(&self) -> usize {
        self.count.to_native() as usize
    }

    /// Starts reading at a block.
    fn block(&self, block: usize) -> Option<Cursor<'_>> {
        let start = self.blocks.get(block)?;
        Some(Cursor {
            start: start.text.to_native() as usize,
            lengths: self.lengths.get(start.lengths.to_native() as usize..)?,
        })
    }

    /// The term at a position.
    pub fn get(&self, position: usize) -> Option<&str> {
        if position >= self.len() {
            return None;
        }
        let term = self.block(position / BLOCK)?.nth(position % BLOCK)?;
        self.text.as_str().get(term)
    }

    /// Where a term is, if it is one of the terms.
    pub fn position(&self, term: &str) -> Option<usize> {
        // Text sorts the same way as its bytes, and bytes can be cut anywhere.
        let (text, term) = (self.text.as_bytes(), term.as_bytes());

        // Finds the first block that starts after the term. The term can only
        // be in the block before it.
        let (mut low, mut high) = (0, self.blocks.len());
        while low < high {
            let middle = low + (high - low) / 2;
            if text.get(self.block(middle)?.next()?)? <= term {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        let block = low.checked_sub(1)?;
        let first = block * BLOCK;
        let found = self
            .block(block)?
            .take(BLOCK.min(self.len().checked_sub(first)?))
            .position(|other| other.len() == term.len() && text.get(other) == Some(term))?;
        Some(first + found)
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        let terms = Cursor {
            start: 0,
            lengths: &self.lengths,
        };
        terms
            .take(self.len())
            .map_while(|term| self.text.as_str().get(term))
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

    /// Enough terms for several blocks, with a partly filled last one.
    fn sample() -> Vec<String> {
        let mut terms: Vec<String> = (0..100).map(|i| format!("term{i:03}")).collect();
        terms.insert(0, String::new());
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
        for term in ["", "term", "term0005", "term015x", "term099~", "長", "龍"] {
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
