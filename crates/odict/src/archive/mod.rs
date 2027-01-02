//! How a dictionary is stored in an `.odict` file.
//!
//! A file keeps every term once, in one sorted list, and stores entries as
//! the same structs that are read from XML. Only this module knows about
//! blocks, distances and the rkyv plumbing behind them. The rest of the crate
//! sees a term's position at most, as a number that identifies the term.
//!
//! - `io`: what is wrapped around the archive in a file: the signature, the
//!   version and the compressed content.
//! - `compression`: compressing and decompressing that content.
//! - `version`: the version a file was written by.
//! - `dictionary`: the file's root struct, and writing and opening it.
//! - `terms`: the sorted term list and its blocks.
//! - `links`: how an entry's term and its references are stored as
//!   distances, and read back as names.
//! - `entries`: reading entries from a compiled dictionary.
//! - `fingerprint`: the hash that ties a search index to the dictionary it
//!   was built from.
//! - `intern`: storing a string that is repeated once.
//! - `serializer`: the rkyv serializer that writes links and interned strings.
//!
//! # The words these modules use
//!
//! - **Term**: a headword, or a word that an entry refers to. Every term is
//!   stored once, in `ArchivedDictionary::terms`, sorted.
//! - **Position**: where a term is in that sorted list. Terms are found by
//!   name with a binary search, and by position directly.
//! - **Entry**: what the dictionary says about a term.
//! - **Entry slot**: `ArchivedDictionary::entries` has one slot per term, in the
//!   order of the terms. A term and its entry share a position, so nothing has to
//!   record which entry belongs to which term.
//! - **Stub**: a term that an entry refers to but that has no entry of its
//!   own. Its slot is empty: it has a name, and nothing can be looked up. A
//!   stub takes up a position like any other term, which is what lets a link
//!   point at it.
//! - **Link**: a reference from an entry to a term: a `see`, a `lemma` or a
//!   form.
//! - **Distance**: how a link is stored. It is the position of the term the
//!   link names, minus the position of the entry that holds the link. See
//!   `links.rs` for how distances are written and read.
//! - **Handle** (`EntryHandle`): a stored entry together with its position
//!   and its dictionary, which is what it takes to turn distances back into
//!   names. Code in the crate reads a term, a rank or a link through a
//!   handle without copying the entry. Everything public returns an owned
//!   `Entry`.
//!
//! # An example
//!
//! ```xml
//! <entry term="run">
//!   <ety><sense>
//!     <form term="ran" />
//!     <form term="running" />
//!   </sense></ety>
//! </entry>
//! <entry term="ran" see="run" />
//! <entry term="sprint" see="run" />
//! ```
//!
//! compiles to four terms and their slots:
//!
//! ```text
//! position  term     slot   links, as distances
//! 0         ran      entry  see "run": +1 (forward)
//! 1         run      entry  form "ran": -1, form "running": +1
//! 2         running  empty  (a stub: named by "run", no entry of its own)
//! 3         sprint   entry  see "run": -2 (backward)
//! ```
//!
//! Reading "sprint" back: its handle is at position 3, the stored distance
//! of its `see` is -2, and the term at position 1 is "run".

mod compression;
mod dictionary;
mod entries;
pub(crate) mod fingerprint;
mod intern;
pub(crate) mod io;
mod links;
mod serializer;
mod terms;
pub mod version;

pub use compression::CompressOptions;
pub use dictionary::ArchivedDictionary;
pub(crate) use dictionary::{access, serialize};
pub(crate) use entries::{deserialize_archived, EntryHandle};
pub(crate) use intern::Intern;
pub(crate) use links::{invalid_link, AsLink};
