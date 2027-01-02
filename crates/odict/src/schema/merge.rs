//! Dictionary merging operations for ODict.
//!
//! This module provides functionality to combine multiple dictionaries into a single
//! dictionary, preserving unique entries and avoiding duplicates.
//!
//! # Overview
//!
//! The merge operations allow you to:
//! - Merge a single dictionary into another
//! - Merge multiple dictionaries at once
//! - Preserve unique entries (no duplicates)
//!
//! # Examples
//!
//! ## Merging Two Dictionaries
//!
//! ```rust,no_run
//! use odict::schema::Dictionary;
//!
//! let mut dict1 = Dictionary::from_path("dict1.xml")?;
//! let dict2 = Dictionary::from_path("dict2.xml")?;
//!
//! // Merge dict2 into dict1
//! dict1.merge(&dict2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Merging Multiple Dictionaries
//!
//! ```rust,no_run
//! use odict::schema::Dictionary;
//!
//! let mut main_dict = Dictionary::from_path("main.xml")?;
//! let dict2 = Dictionary::from_path("dict2.xml")?;
//! let dict3 = Dictionary::from_path("dict3.xml")?;
//!
//! // Merge multiple dictionaries at once
//! main_dict.merge_multi(vec![&dict2, &dict3]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::schema::Dictionary;

impl Dictionary {
    /// Merge multiple dictionaries into this dictionary.
    ///
    /// This is a convenience method that calls [`merge`](Dictionary::merge) for each
    /// dictionary in the provided vector. Entries are processed in order, and
    /// duplicates are automatically filtered out.
    ///
    /// # Arguments
    ///
    /// * `dictionaries` - A vector of dictionary references to merge
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use odict::schema::Dictionary;
    ///
    /// let mut main_dict = Dictionary::from_path("main.xml")?;
    /// let dict2 = Dictionary::from_path("dict2.xml")?;
    /// let dict3 = Dictionary::from_path("dict3.xml")?;
    ///
    /// main_dict.merge_multi(vec![&dict2, &dict3]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// Returns the terms of the entries that were left out, as
    /// [`merge`](Self::merge) does.
    pub fn merge_multi(&mut self, dictionaries: Vec<&Dictionary>) -> Vec<String> {
        dictionaries
            .into_iter()
            .flat_map(|src| self.merge(src))
            .collect()
    }

    /// Merge another dictionary into this dictionary.
    ///
    /// This method adds every entry from the source dictionary whose term this
    /// dictionary doesn't have yet. When both have an entry for a term, this
    /// dictionary's entry is kept, because a term can only have one entry.
    ///
    /// # Returns
    ///
    /// The terms of the source entries that were left out although they differ
    /// from the entry that was kept, so that callers can report what was
    /// lost. Entries that are the same in both dictionaries are not listed.
    ///
    /// # Arguments
    ///
    /// * `dictionary` - The source dictionary to merge from
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use odict::schema::Dictionary;
    ///
    /// let mut dict1 = Dictionary::from_path("dict1.xml")?;
    /// let dict2 = Dictionary::from_path("dict2.xml")?;
    ///
    /// // Merge dict2 into dict1
    /// dict1.merge(&dict2);
    ///
    /// // dict1 now contains all unique entries from both dictionaries
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Performance
    ///
    /// The merge operation has O(n) complexity where n is the number of entries
    /// in the source dictionary. Each entry is checked for existence before insertion.
    pub fn merge(&mut self, dictionary: &Dictionary) -> Vec<String> {
        let mut skipped = Vec::new();

        for entry in dictionary.entries.iter() {
            match self.entries.get(entry.term.as_str()) {
                None => {
                    self.entries.insert(entry.clone());
                }
                Some(kept) if kept != entry => skipped.push(entry.term.clone()),
                Some(_) => {}
            }
        }

        skipped
    }
}
