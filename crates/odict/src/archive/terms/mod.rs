//! The list of a compiled dictionary's terms.
//!
//! Every term is stored once, sorted, and a term is known by its position in
//! that order. This module answers two questions: which term is at a position
//! ([`ArchivedTerms::term_at`]), and at which position is a term
//! ([`ArchivedTerms::get_position`]).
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
//! the first term of each block a [`TermsBlock`] says where to start reading:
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
//! [`TermsBlock::prefix`]), so most steps of the binary search compare 8 bytes
//! that sit next to each other instead of reading the text.
//!
//! # Why not one offset per term
//!
//! A start offset for every term would make both questions simpler to answer,
//! and would take 4 bytes per term. A length takes 1 byte for nearly every
//! term and compresses well, and a block costs 16 bytes for 16 terms.
//!
//! [`TERMS_PER_BLOCK`]: blocks::TERMS_PER_BLOCK
//! [`TermsBlock`]: blocks::TermsBlock
//! [`TermsBlock::prefix`]: blocks::TermsBlock::prefix

mod blocks;
mod iter;
mod leb128;
mod list;
mod prefix;

use list::ArchivedTerms;
pub(super) use list::{TermList, Terms};
