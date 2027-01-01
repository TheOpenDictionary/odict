use std::cmp::Ordering;

use crate::archive::terms::ArchivedTerms;

use super::prefix::Prefix;

pub type BlockOffset = usize;

/// How many terms a block covers.
pub const TERMS_PER_BLOCK: usize = 16;

/// Where the first term of a block is.
#[derive(Debug, rkyv::Archive, rkyv::Serialize)]
pub struct TermsBlock {
    /// Where the term starts in [`Terms::text`].
    pub text_offset: u32,
    /// Where the term's length starts in [`Terms::lengths`].
    pub lengths_offset: u32,
    /// How the term starts.
    pub prefix: Prefix,
}

impl ArchivedTerms {
    /// The only block that can hold a term: the last one whose first term is
    /// not after it. Returns `None` if the term comes before every term.
    pub(super) fn block_for(&self, term: &[u8]) -> Option<usize> {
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
}
