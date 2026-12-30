//! Entry ranking operations for ODict dictionaries.
//!
//! This module provides functionality to analyze and extract ranking information
//! from dictionary entries. Rankings are typically used to indicate word frequency,
//! importance, or usage patterns within a dictionary.
//!
//! # Overview
//!
//! The ranking functionality allows you to:
//! - Find the minimum rank across all entries
//! - Find the maximum rank across all entries
//! - Analyze ranking distribution in dictionaries
//!
//! # Ranking System
//!
//! Rankings are optional numeric values associated with dictionary entries.
//! Lower numbers typically indicate higher frequency or importance (e.g., rank 1
//! might be the most common word). Not all entries are required to have ranks.
//!
//! # Examples
//!
//! ## Finding Rank Range
//!
//! ```rust
//! use odict::Dictionary;
//!
//! let dict = Dictionary::from_path("dictionary.xml")?;
//!
//! if let Some(min) = dict.min_rank() {
//!     println!("Highest priority rank: {}", min);
//! }
//!
//! if let Some(max) = dict.max_rank() {
//!     println!("Lowest priority rank: {}", max);
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Working with Archived Dictionaries
//!
//! ```rust
//! use odict::OpenDictionary;
//!
//! let dict = OpenDictionary::from_path("dictionary.odict")?;
//! let archived = dict.contents()?;
//!
//! match (archived.min_rank(), archived.max_rank()) {
//!     (Some(min), Some(max)) => {
//!         println!("Rank range: {} to {}", min, max);
//!     }
//!     _ => println!("No ranked entries found"),
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::{
    archive::EntryHandle,
    schema::{ArchivedDictionary, Dictionary},
};

impl EntryHandle<'_> {
    /// The entry's rank, read without deserializing the entry.
    fn rank(&self) -> Option<u32> {
        self.entry.rank.as_ref().map(|rank| rank.to_native())
    }
}

impl Dictionary {
    /// The smallest rank that any entry has, or `None` if no entry has one.
    ///
    /// This looks at every entry.
    pub fn min_rank(&self) -> Option<u32> {
        self.ranks().min()
    }

    /// The largest rank that any entry has, or `None` if no entry has one.
    ///
    /// This looks at every entry.
    pub fn max_rank(&self) -> Option<u32> {
        self.ranks().max()
    }

    fn ranks(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.iter().filter_map(|entry| entry.rank)
    }
}

impl ArchivedDictionary {
    /// The smallest rank that any entry has, or `None` if no entry has one.
    ///
    /// This looks at every entry, without deserializing them.
    pub fn min_rank(&self) -> Option<u32> {
        self.ranks().min()
    }

    /// The largest rank that any entry has, or `None` if no entry has one.
    ///
    /// This looks at every entry, without deserializing them.
    pub fn max_rank(&self) -> Option<u32> {
        self.ranks().max()
    }

    fn ranks(&self) -> impl Iterator<Item = u32> + '_ {
        self.iter_entries().filter_map(|entry| entry.rank())
    }
}
