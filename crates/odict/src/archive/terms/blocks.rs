use super::prefix::Prefix;

pub(super) type BlockOffset = usize;

/// How many terms a block covers.
pub(super) const TERMS_PER_BLOCK: usize = 16;

/// Where the first term of a block is.
#[derive(Debug, rkyv::Archive, rkyv::Serialize)]
pub(super) struct TermsBlock {
    /// Where the term starts in [`Terms::text`](super::Terms::text).
    pub text_offset: u32,
    /// Where the term's length starts in [`Terms::lengths`](super::Terms::lengths).
    pub lengths_offset: u32,
    /// How the term starts.
    pub prefix: Prefix,
}
