//! How a dictionary is stored in an `.odict` file.
//!
//! A file keeps every term once, in one sorted list, and stores entries as
//! the same structs that are read from XML. Only this module knows about
//! blocks, distances and the rkyv plumbing behind them. The rest of the crate
//! sees a term's position at most, as a number that identifies the term.
//!
//! - `layout`: the file's root struct, and writing and opening it.
//! - `terms`: the sorted term list and its blocks.
//! - `links`: how an entry's term and its references are stored as
//!   distances, and read back as names.
//! - `entries`: reading entries from a compiled dictionary.
//! - `fingerprint`: the hash that ties a search index to the dictionary it
//!   was built from.
//!
//! The words these modules use:
//!
//! - **Term**: a headword, or a word that an entry refers to. Every term is
//!   stored once, in `Compiled::terms`, sorted.
//! - **Position**: where a term is in that sorted list. Terms are found by
//!   name with a binary search, and by position directly.
//! - **Entry**: what the dictionary says about a term. `Compiled::entries`
//!   has one slot per term, in the same order as the terms, so a term and its
//!   entry share a position.
//! - **Stub**: a term that an entry refers to but that has no entry of its
//!   own. Its slot is empty. It has a name, and nothing can be looked up.
//! - **Link**: a `see`, `lemma` or form. It is stored as a distance: the
//!   position of the term it names, minus the position of the entry that
//!   holds it. See `links.rs` for how that is written and read.
//! - **Handle** (`EntryHandle`): a stored entry together with its
//!   position and its dictionary, which is what it takes to turn distances
//!   back into names.

#[cfg(test)]
mod compatibility;
mod entries;
pub(crate) mod fingerprint;
mod layout;
pub(crate) mod links;
mod terms;

pub(crate) use entries::{deserialize_archived, invalid_link, EntryHandle, StoredLink};
pub(crate) use layout::{access, check_header, serialize};
pub use layout::{ArchivedCompiled, ArchivedDictionary, Compiled, CompiledResolver};
