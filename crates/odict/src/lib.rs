//! ODict: a fast, portable dictionary file format.
//!
//! - [`schema`]: what a dictionary is made of (`Dictionary`, `Entry`,
//!   `Sense`…), read from XML.
//! - [`archive`]: how a dictionary is stored in an `.odict` file.
//! - [`OpenDictionary`]: a compiled dictionary in memory, and building,
//!   opening and saving one.
//! - [`query`]: lookups, splitting, tokenizing and search.
//! - [`relationships`]: how terms are connected to each other.
//! - [`mod@format`]: writing entries as JSON, Markdown, HTML, SQL and XML.
//! - `remote`: downloading dictionaries (with the `http` feature).

#[cfg(feature = "config")]
pub mod config;

#[cfg(feature = "alias")]
pub mod alias;

#[cfg(feature = "http")]
pub mod remote;

#[cfg(feature = "markdown")]
mod md;

pub mod archive;
mod error;
mod ext;
mod open;

pub mod format;
pub mod fs;
pub mod query;
pub mod relationships;
pub mod schema;

pub use rkyv::option::ArchivedOption;

pub use self::archive::CompressOptions;
pub use self::error::*;
pub use self::ext::*;
pub use self::open::{LoadOptions, OpenDictionary};

/* -------------------------------------------------------------------------- */
/*                 The paths these modules had before they moved              */
/* -------------------------------------------------------------------------- */

pub use self::archive::version;
pub use self::format::preview;
pub use self::query::{lexicon, lookup, rank, resolve, split};
pub use self::schema::{merge, validate};

pub mod compile {
    pub use crate::open::CompilerOptions;
}

#[cfg(feature = "http")]
pub use self::remote as download;

#[cfg(feature = "search")]
pub use self::query::search::{self, *};

#[cfg(feature = "tokenize-latin")]
pub use self::query::tokenize;
