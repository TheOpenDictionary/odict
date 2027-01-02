//! Asking a dictionary questions: looking terms up, splitting text into the
//! terms it is made of, listing terms, and full-text search.
//!
//! Every query works on a dictionary read from XML
//! ([`Dictionary`](crate::schema::Dictionary)) and on a compiled one
//! ([`ArchivedDictionary`](crate::archive::ArchivedDictionary)).

pub mod lexicon;
pub mod lookup;
pub mod rank;
pub mod resolve;
pub mod split;

#[cfg(feature = "search")]
pub mod search;

#[cfg(feature = "tokenize-latin")]
pub mod tokenize;
