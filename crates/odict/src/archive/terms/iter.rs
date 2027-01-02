use std::ops::Range;

use crate::archive::terms::{blocks::BlockOffset, leb128::read_length, ArchivedTerms};

/// Reads terms one after another from some point in the list. Each item is
/// where a term is in the text.
pub(super) struct TermsReader<'a> {
    /// Where the next term starts in the text.
    text_offset: usize,
    /// The lengths of the next term and of every term after it.
    lengths: &'a [u8],
}

impl<'a> TermsReader<'a> {
    pub(super) fn new(text_offset: usize, lengths: &'a [u8]) -> Self {
        Self {
            text_offset,
            lengths,
        }
    }
}

impl Iterator for TermsReader<'_> {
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
    /// Starts reading at the first term of a block.
    pub(super) fn read_from(&self, block: BlockOffset) -> Option<TermsReader<'_>> {
        let block = self.blocks.get(block)?;
        let text_offset = block.text_offset.to_native() as usize;
        let lengths = self
            .lengths
            .get(block.lengths_offset.to_native() as usize..)?;

        Some(TermsReader::new(text_offset, lengths))
    }
}
