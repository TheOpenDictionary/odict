//! Lexicon extraction operations for ODict dictionaries.
//!
//! This module provides functionality to extract sorted lists of terms (lexicons)
//! from dictionaries. A lexicon represents all the headwords/terms available
//! in a dictionary, sorted alphabetically.
//!
//! # Overview
//!
//! The lexicon functionality allows you to:
//! - Extract all terms from a dictionary as a sorted list
//! - Get a quick overview of dictionary contents
//! - Generate word lists for analysis or display
//!
//! # Examples
//!
//! ## Extracting a Lexicon from a Dictionary
//!
//! ```rust,no_run
//! use odict::schema::Dictionary;
//!
//! let dict = Dictionary::from_path("dictionary.xml")?;
//! let terms = dict.lexicon();
//!
//! // Print all terms in alphabetical order
//! for term in terms {
//!     println!("{}", term);
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Working with Archived Dictionaries
//!
//! ```rust,no_run
//! use odict::OpenDictionary;
//!
//! let dict = OpenDictionary::from_path("dictionary.odict")?;
//! let archived = dict.contents()?;
//! let terms = archived.lexicon();
//!
//! println!("Dictionary contains {} terms", terms.len());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::schema::{ArchivedDictionary, Dictionary};

impl Dictionary {
    /// Extract a sorted lexicon (list of terms) from the dictionary.
    ///
    /// Returns every term that has an entry, in alphabetical order.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use odict::schema::Dictionary;
    ///
    /// let dict = Dictionary::from_path("dictionary.xml")?;
    /// let lexicon = dict.lexicon();
    ///
    /// // Print first 10 terms
    /// for term in lexicon.iter().take(10) {
    ///     println!("{}", term);
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Performance
    ///
    /// This sorts the terms, so it takes O(n log n) for n entries.
    pub fn lexicon(&self) -> Vec<&str> {
        let mut terms: Vec<&str> = self
            .entries
            .iter()
            .map(|entry| entry.term.as_str())
            .collect();
        terms.sort();
        terms
    }
}

impl ArchivedDictionary {
    /// Extract a sorted lexicon (list of terms) from the dictionary.
    ///
    /// Returns every term that has an entry, in alphabetical order. A compiled
    /// dictionary stores its terms sorted, so nothing is sorted here and no
    /// entry is deserialized.
    pub fn lexicon(&self) -> Vec<&str> {
        self.iter_entries().map(|entry| entry.term).collect()
    }
}
