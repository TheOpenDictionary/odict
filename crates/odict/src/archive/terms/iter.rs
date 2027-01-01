use std::ops::Range;

use crate::archive::terms::{blocks::BlockOffset, ArchivedTerms};

/// Reads terms one after another from some point in the list. Each item is
/// where a term is in the text.
pub struct TermsReader<'a> {
    /// Where the next term starts in the text.
    text_offset: usize,
    /// The lengths of the next term and of every term after it.
    lengths: &'a [u8],
}

impl<'a> TermsReader<'a> {
    pub fn new(text_offset: usize, lengths: &'a [u8]) -> Self {
        Self {
            text_offset,
            lengths,
        }
    }
}

impl Iterator for TermsReader<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Range<usize>> {
        let mut length = 0;
        let mut shift = 0;
        let mut rest = self.lengths;

        // Reads one length and returns it with the bytes that follow it.
        loop {
            let (byte, after) = rest.split_first()?;

            rest = after;
            length |= usize::from(byte & 0x7f).checked_shl(shift)?;

            if byte & 0x80 == 0 {
                break;
            }

            shift += 7;
        }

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
