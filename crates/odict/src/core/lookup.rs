//! Advanced dictionary lookup operations for ODict.
//!
//! This module provides sophisticated search capabilities over dictionaries with
//! configurable matching strategies, redirect following via see_also links, and
//! case-insensitive fallback options. It supports both single and batch lookups
//! with parallel processing for optimal performance.
//!
//! # Overview
//!
//! The lookup system offers multiple layers of functionality:
//!
//! ## Matching Strategies
//! - **Exact matching**: Direct term-to-entry mapping
//! - **Split strategy**: Progressive substring matching for compound terms
//!
//! ## Advanced Features
//! - **Redirect following**: Automatic traversal of see_also links with cycle protection
//! - **Case-insensitive fallback**: Automatic retry with lowercase when exact match fails
//! - **Parallel processing**: Concurrent lookup of multiple queries for performance
//! - **Configurable limits**: Control redirect depth and matching behavior
//!
//! ## Performance Characteristics
//! - Single lookups: O(1) average case for exact matches
//! - Split strategy: O(n²) worst case where n is query length
//! - Parallel lookups: Scales with available CPU cores
//! - Memory efficient: Zero-copy results with lifetime management
//!
//! # Examples
//!
//! ## Basic Exact Lookup
//!
//! ```rust
//! use odict::{OpenDictionary, LookupOptions};
//!
//! let dict = OpenDictionary::from_path("dictionary.odict")?;
//! let archived = dict.contents()?;
//!
//! let queries = vec!["hello"];
//! let results = archived.lookup(&queries, LookupOptions::default())?;
//!
//! for result in results {
//!     println!("Found: {}", result.entry.term.as_str());
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Advanced Lookup with Options
//!
//! ```rust
//! use odict::{OpenDictionary, LookupOptions, LookupStrategy};
//!
//! let dict = OpenDictionary::from_path("dictionary.odict")?;
//! let archived = dict.contents()?;
//!
//! let options = LookupOptions::default()
//!     .insensitive(true)           // Enable case-insensitive fallback
//!     .follow(3)                   // Follow up to 3 redirects
//!     .strategy(LookupStrategy::Split(2)); // Split to minimum 2 chars
//!
//! let queries = vec!["Hello", "compound-word"];
//! let results = archived.lookup(&queries, options)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Handling Redirects
//!
//! ```rust
//! use odict::{OpenDictionary, LookupOptions};
//!
//! let dict = OpenDictionary::from_path("dictionary.odict")?;
//! let archived = dict.contents()?;
//!
//! let options = LookupOptions::default().follow(5);
//! let queries = vec!["abbreviation"]; // Might redirect to full form
//! let results = archived.lookup(&queries, options)?;
//!
//! for result in results {
//!     if let Some(redirect_from) = result.directed_from {
//!         println!("'{}' redirected from '{}'",
//!                  result.entry.term.as_str(),
//!                  redirect_from.term.as_str());
//!     }
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Split Strategy for Compound Terms
//!
//! ```rust
//! use odict::{OpenDictionary, LookupOptions, LookupStrategy};
//!
//! let dict = OpenDictionary::from_path("dictionary.odict")?;
//! let archived = dict.contents()?;
//!
//! // This will try "compound-word", then "compound", then "word"
//! let options = LookupOptions::default()
//!     .strategy(LookupStrategy::Split(3)); // Minimum 3 characters
//!
//! let queries = vec!["compound-word"];
//! let results = archived.lookup(&queries, options)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
use crate::{
    graph::{ArchivedDictionary, EntryView},
    schema::{Dictionary, Entry},
};

use rayon::prelude::*;
use std::marker::{Send, Sync};

/// Strategy for matching query terms against dictionary entries.
///
/// This enum defines the different approaches available for finding matches
/// when performing dictionary lookups. Each strategy has different performance
/// characteristics and use cases.
#[derive(Debug, PartialEq, Clone)]
pub enum LookupStrategy {
    /// Match queries exactly against entry terms.
    ///
    /// This is the fastest strategy, performing direct hash map lookups.
    /// It requires the query to exactly match an entry term (case-sensitive
    /// unless the `insensitive` option is enabled).
    ///
    /// **Performance**: O(1) average case
    /// **Use case**: When you know the exact term you're looking for
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::{LookupStrategy, LookupOptions};
    ///
    /// let options = LookupOptions::default()
    ///     .strategy(LookupStrategy::Exact);
    /// ```
    Exact,

    /// Split the query into progressively smaller substrings down to `min_length`,
    /// attempting to match each substring from left to right.
    ///
    /// This strategy is useful for compound words or when you want to find
    /// partial matches. It starts with the full query and progressively
    /// shortens it from the right until a match is found or the minimum
    /// length is reached.
    ///
    /// **Performance**: O(n²) worst case where n is query length
    /// **Use case**: Compound words, partial matching, morphological analysis
    ///
    /// # Algorithm
    ///
    /// For a query "compound-word" with min_length=3:
    /// 1. Try "compound-word" (full query)
    /// 2. Try "compound-wor", "compound-wo", etc.
    /// 3. Try "compound" (if found, move to next segment)
    /// 4. Try "word", "wor" (down to min_length)
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::{LookupStrategy, LookupOptions};
    ///
    /// // Split down to minimum 3 characters
    /// let options = LookupOptions::default()
    ///     .strategy(LookupStrategy::Split(3));
    /// ```
    Split(usize),
}

/// Configuration options for dictionary lookup operations.
///
/// This struct provides fine-grained control over lookup behavior, including
/// redirect following, matching strategies, and case sensitivity. All options
/// have sensible defaults for common use cases.
///
/// # Default Behavior
///
/// - **No redirect following**: Prevents infinite loops and improves performance
/// - **Exact matching**: Most predictable and fastest lookup strategy
/// - **Case-sensitive search**: Preserves linguistic distinctions
///
/// # Examples
///
/// ## Basic Usage
///
/// ```rust
/// use odict::LookupOptions;
///
/// // Use all defaults
/// let options = LookupOptions::default();
/// ```
///
/// ## Custom Configuration
///
/// ```rust
/// use odict::{LookupOptions, LookupStrategy};
///
/// let options = LookupOptions::default()
///     .follow(5)                           // Follow up to 5 redirects
///     .insensitive(true)                   // Enable case-insensitive fallback
///     .strategy(LookupStrategy::Split(2)); // Split strategy with min length 2
/// ```
#[derive(Debug, Clone)]
pub struct LookupOptions {
    /// Whether to follow see_also links until finding an entry with etymologies.
    pub follow: bool,
    pub strategy: LookupStrategy,

    /// Whether to fall back to case-insensitive search if exact match fails.
    ///
    /// When enabled, if an exact (case-sensitive) match fails, the system
    /// will automatically retry with a lowercase version of the query.
    /// This is useful for handling user input that may have incorrect
    /// capitalization.
    ///
    /// **Note**: The fallback only occurs if the lowercase version differs
    /// from the original query, preventing unnecessary duplicate lookups.
    pub insensitive: bool,
}

impl AsRef<LookupOptions> for LookupOptions {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl Default for LookupOptions {
    /// Construct default lookup options with safe, predictable settings.
    ///
    /// The default configuration prioritizes safety and performance:
    /// - **No redirect following**: Prevents infinite loops and improves performance
    /// - **Exact matching strategy**: Most predictable and fastest lookup method
    /// - **Case-sensitive search**: Preserves linguistic distinctions
    ///
    /// # Returns
    ///
    /// A new `LookupOptions` instance with default settings.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::LookupOptions;
    ///
    /// let options = LookupOptions::default();
    /// assert_eq!(options.follow, None);
    /// assert_eq!(options.strategy, odict::LookupStrategy::Exact);
    /// assert_eq!(options.insensitive, false);
    /// ```
    fn default() -> Self {
        Self {
            follow: false,
            strategy: LookupStrategy::Exact,
            insensitive: false,
        }
    }
}

impl LookupOptions {
    pub fn follow(mut self, follow: bool) -> Self {
        self.follow = follow;
        self
    }

    /// Set the matching strategy for query processing.
    ///
    /// The strategy determines how queries are matched against dictionary entries.
    /// Different strategies have different performance characteristics and use cases.
    ///
    /// # Arguments
    ///
    /// * `strategy` - The [`LookupStrategy`] to use for matching
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::{LookupOptions, LookupStrategy};
    ///
    /// // Use exact matching (fastest)
    /// let exact = LookupOptions::default()
    ///     .strategy(LookupStrategy::Exact);
    ///
    /// // Use split strategy for compound words
    /// let split = LookupOptions::default()
    ///     .strategy(LookupStrategy::Split(3));
    /// ```
    pub fn strategy(mut self, strategy: LookupStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    /// Enable or disable case-insensitive fallback matching.
    ///
    /// When enabled, if an exact (case-sensitive) match fails, the system
    /// automatically retries with a lowercase version of the query. This is
    /// useful for handling user input with incorrect capitalization.
    ///
    /// # Arguments
    ///
    /// * `insensitive` - Whether to enable case-insensitive fallback
    ///
    /// # Performance Impact
    ///
    /// - Minimal impact when exact matches succeed
    /// - Adds one additional lookup when exact match fails and query contains uppercase
    /// - No additional lookup if the query is already lowercase
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::LookupOptions;
    ///
    /// // Enable case-insensitive fallback
    /// let options = LookupOptions::default().insensitive(true);
    ///
    /// // This will try "Hello" first, then "hello" if not found
    /// // let results = dict.lookup(&["Hello"], options)?;
    /// ```
    pub fn insensitive(mut self, insensitive: bool) -> Self {
        self.insensitive = insensitive;
        self
    }
}

/// Result of a dictionary lookup operation.
///
/// This struct encapsulates the result of a successful lookup, including
/// the matched entry and optional redirect information. It provides context
/// about how the match was found, which is useful for understanding the
/// lookup path and handling redirects.
///
/// # Generic Parameter
///
/// * `E` - The entry type: `&Entry` for a [`Dictionary`], and an owned
///   [`Entry`] for a compiled dictionary
///
/// # Examples
///
/// ## Basic Usage
///
/// ```rust
/// use odict::{OpenDictionary, LookupOptions};
///
/// let dict = OpenDictionary::from_path("dictionary.odict")?;
/// let archived = dict.contents()?;
/// let queries = vec!["hello"];
/// let results = archived.lookup(&queries, LookupOptions::default())?;
///
/// for result in results {
///     println!("Found: {}", result.entry.term.as_str());
///
///     if let Some(redirect_from) = result.directed_from {
///         println!("  (redirected from: {})", redirect_from.term.as_str());
///     }
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ## Checking for Redirects
///
/// ```rust
/// use odict::{OpenDictionary, LookupOptions};
///
/// # fn example(results: Vec<odict::LookupResult<odict::schema::Entry>>) {
/// for result in results {
///     match result.directed_from {
///         Some(original) => {
///             println!("'{}' is an alias for '{}'",
///                      original.term.as_str(),
///                      result.entry.term.as_str());
///         }
///         None => {
///             println!("Direct match: {}", result.entry.term.as_str());
///         }
///     }
/// }
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LookupResult<E> {
    /// The matched dictionary entry.
    ///
    /// This is the final entry that was found, either through direct matching
    /// or by following redirects. It contains all the linguistic data
    /// (definitions, etymologies, pronunciations, etc.) for the term.
    pub entry: E,

    /// The entry that originally directed to this match via see_also links.
    ///
    /// This field is `Some(entry)` when the result was found by following
    /// a redirect chain, containing the entry that started the redirect.
    /// It's `None` for direct matches without any redirects.
    ///
    /// # Use Cases
    ///
    /// - Displaying "redirected from" information to users
    /// - Understanding alias relationships in the dictionary
    /// - Debugging lookup paths and redirect chains
    /// - Analytics on which redirects are commonly followed
    pub directed_from: Option<E>,
}

/* -------------------------------------------------------------------------- */
/*                                   Methods                                  */
/* -------------------------------------------------------------------------- */

/// Adds a term to the terms a lookup has been through, and fails if it was
/// already one of them, because the redirects then lead in a circle.
fn visit(path: &mut Vec<String>, term: &str) -> crate::Result<()> {
    if path.iter().any(|visited| visited == term) {
        let mut chain = path.clone();
        chain.push(term.to_string());
        return Err(crate::Error::RedirectLoop(chain.join(" -> ")));
    }

    path.push(term.to_string());

    Ok(())
}

/// A dictionary that lookups can search.
///
/// There are two: a [`Dictionary`], which holds its entries in memory, and a
/// compiled [`ArchivedDictionary`], which reads them from the bytes of a file.
/// The steps of a lookup are the same for both and are written once, in the
/// functions below. This trait is the little they need from a dictionary.
trait Searchable: Sync {
    /// How this dictionary hands out one of its entries without copying it.
    type Found<'a>: Copy + Send
    where
        Self: 'a;

    /// The entry for exactly this term.
    fn find<'a>(&'a self, term: &str) -> Option<Self::Found<'a>>;

    /// The term an entry redirects to, if it is a redirect: it has a `see`
    /// and no etymologies of its own. The target's entry comes with it when
    /// the dictionary can get to it without a search.
    fn redirect<'a>(
        &'a self,
        entry: Self::Found<'a>,
    ) -> crate::Result<Option<Redirect<'a, Self::Found<'a>>>>;
}

/// Where a redirect leads: the term, and its entry if it is already known.
type Redirect<'a, E> = (&'a str, Option<E>);

impl Searchable for Dictionary {
    type Found<'a> = &'a Entry;

    fn find<'a>(&'a self, term: &str) -> Option<&'a Entry> {
        self.resolve(term)
    }

    /// The target is only known by name, so its entry has to be looked up.
    fn redirect<'a>(&'a self, entry: &'a Entry) -> crate::Result<Option<Redirect<'a, &'a Entry>>> {
        Ok(entry.redirect_target().map(|term| (term, None)))
    }
}

impl Searchable for ArchivedDictionary {
    type Found<'a> = EntryView<'a>;

    fn find<'a>(&'a self, term: &str) -> Option<EntryView<'a>> {
        self.view(term)
    }

    /// A compiled entry links to its target, so the target's entry is found
    /// without a search.
    fn redirect<'a>(
        &'a self,
        entry: EntryView<'a>,
    ) -> crate::Result<Option<Redirect<'a, EntryView<'a>>>> {
        entry.redirect()
    }
}

/// Finds the entry for a term, then follows its redirects if `follow` is set.
///
/// If the term has no entry and `insensitive` is set, the term is tried again
/// in lowercase.
///
/// `path` holds the terms that redirects have led through so far. It is how a
/// circle of redirects is noticed.
fn find_entry<'a, S: Searchable + ?Sized>(
    source: &'a S,
    follow: bool,
    insensitive: bool,
    query: &str,
    directed_from: Option<S::Found<'a>>,
    path: &mut Vec<String>,
) -> crate::Result<Option<LookupResult<S::Found<'a>>>> {
    visit(path, query)?;

    let result = match source.find(query) {
        Some(entry) => follow_entry(source, follow, insensitive, entry, directed_from, path),
        None if insensitive => {
            let lowercase = query.to_lowercase();

            if lowercase == query {
                Ok(None)
            } else {
                // A failure on this second try counts as no match
                let retry =
                    find_entry(source, follow, insensitive, &lowercase, directed_from, path);
                Ok(retry.ok().flatten())
            }
        }
        None => Ok(None),
    };

    path.pop();

    result
}

/// Follows an entry's redirect, if it has one and `follow` is set. Otherwise
/// the entry itself is the result.
///
/// `path` holds the terms that led to the entry, the entry's own term included.
fn follow_entry<'a, S: Searchable + ?Sized>(
    source: &'a S,
    follow: bool,
    insensitive: bool,
    entry: S::Found<'a>,
    directed_from: Option<S::Found<'a>>,
    path: &mut Vec<String>,
) -> crate::Result<Option<LookupResult<S::Found<'a>>>> {
    let redirect = if follow {
        source.redirect(entry)?
    } else {
        None
    };

    let Some((target_term, target)) = redirect else {
        return Ok(Some(LookupResult {
            entry,
            directed_from,
        }));
    };

    // Results name the entry that the first redirect started from
    let directed_from = directed_from.or(Some(entry));

    // The target's entry isn't known, so look the term up
    let Some(target) = target else {
        return find_entry(
            source,
            follow,
            insensitive,
            target_term,
            directed_from,
            path,
        );
    };

    visit(path, target_term)?;

    let result = follow_entry(source, follow, insensitive, target, directed_from, path);

    path.pop();

    result
}

/// Splits a query into the longest pieces that have entries, from left to
/// right. A piece of `threshold` characters or fewer that has no entry is
/// skipped.
fn split_query<'a, S: Searchable + ?Sized>(
    source: &'a S,
    query: &str,
    options: &crate::split::SplitOptions,
) -> crate::Result<Vec<LookupResult<S::Found<'a>>>> {
    let crate::split::SplitOptions {
        threshold,
        follow,
        insensitive,
    } = options;

    let chars: Vec<_> = query.chars().collect();
    let mut results = Vec::new();
    let mut start = 0;
    let mut end = chars.len();

    while start < end {
        let piece: String = chars[start..end].iter().collect();
        let mut path = Vec::new();

        match find_entry(source, *follow, *insensitive, &piece, None, &mut path)? {
            Some(result) => {
                results.push(result);
                start = end;
                end = chars.len();
            }
            None if end - start <= *threshold => {
                start = end;
                end = chars.len();
            }
            None => end -= 1,
        }
    }

    Ok(results)
}

/// Looks one query up. If nothing matches it whole and the strategy is
/// [`LookupStrategy::Split`], the query is split instead.
fn lookup_query<'a, S: Searchable + ?Sized>(
    source: &'a S,
    query: &str,
    options: &LookupOptions,
) -> crate::Result<Vec<LookupResult<S::Found<'a>>>> {
    let LookupOptions {
        follow,
        strategy,
        insensitive,
    } = options;

    let mut path = Vec::new();

    if let Some(result) = find_entry(source, *follow, *insensitive, query, None, &mut path)? {
        return Ok(vec![result]);
    }

    match strategy {
        LookupStrategy::Exact => Ok(vec![]),
        LookupStrategy::Split(min_length) => {
            let split_options = crate::split::SplitOptions::default()
                .threshold(*min_length)
                .follow(*follow)
                .insensitive(*insensitive);

            split_query(source, query, &split_options)
        }
    }
}

/// Runs one of the functions above over every query, in parallel, and
/// gathers the results.
fn for_each_query<Query, R>(
    queries: &[Query],
    run: impl Fn(&str) -> crate::Result<Vec<R>> + Sync,
) -> crate::Result<Vec<R>>
where
    Query: AsRef<str> + Sync,
    R: Send,
{
    let per_query = queries
        .par_iter()
        .map(|query| run(query.as_ref()))
        .collect::<crate::Result<Vec<_>>>()?;

    Ok(per_query.into_iter().flatten().collect())
}

impl Dictionary {
    /// Lookup multiple queries in parallel.
    ///
    /// Each query is processed independently with the provided options.
    /// Matches come back without a guaranteed order, and borrow their entries
    /// from the dictionary.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::{Dictionary, LookupOptions, LookupStrategy};
    /// # fn demo(dict: &Dictionary) -> odict::Result<()> {
    /// let queries = vec!["hello", "world"];
    /// let options = LookupOptions::default()
    ///     .insensitive(true)
    ///     .strategy(LookupStrategy::Exact);
    /// let results = dict.lookup(&queries, options)?;
    /// # Ok(())
    /// # }
    /// ```
    #[allow(clippy::ptr_arg)] // a slice would do, but this is the published signature
    pub fn lookup<'a, Query, Options>(
        &'a self,
        queries: &Vec<Query>,
        options: Options,
    ) -> crate::Result<Vec<LookupResult<&'a Entry>>>
    where
        Query: AsRef<str> + Send + Sync,
        Options: AsRef<LookupOptions> + Send + Sync,
    {
        for_each_query(queries, |query| lookup_query(self, query, options.as_ref()))
    }

    /// Splits each query into the longest terms that have entries.
    #[allow(clippy::ptr_arg)] // a slice would do, but this is the published signature
    pub fn split<'a, Query, Options>(
        &'a self,
        queries: &Vec<Query>,
        options: Options,
    ) -> crate::Result<Vec<LookupResult<&'a Entry>>>
    where
        Query: AsRef<str> + Send + Sync,
        Options: AsRef<crate::split::SplitOptions> + Send + Sync,
    {
        for_each_query(queries, |query| split_query(self, query, options.as_ref()))
    }
}

impl ArchivedDictionary {
    /// Lookup multiple queries in parallel.
    ///
    /// Each query is processed independently with the provided options, and
    /// every match is returned as an owned [`Entry`]. Matches come back
    /// without a guaranteed order.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::{OpenDictionary, LookupOptions, LookupStrategy};
    /// # fn demo(dict: &odict::OpenDictionary) -> odict::Result<()> {
    /// let archived = dict.contents()?;
    /// let queries = vec!["hello", "world"];
    /// let options = LookupOptions::default()
    ///     .insensitive(true)
    ///     .strategy(LookupStrategy::Exact);
    ///
    /// for result in archived.lookup(&queries, options)? {
    ///     println!("{}", result.entry.term);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[allow(clippy::ptr_arg)] // a slice would do, but this is the published signature
    pub fn lookup<Query, Options>(
        &self,
        queries: &Vec<Query>,
        options: Options,
    ) -> crate::Result<Vec<LookupResult<Entry>>>
    where
        Query: AsRef<str> + Send + Sync,
        Options: AsRef<LookupOptions> + Send + Sync,
    {
        deserialize_results(self.lookup_views(queries, options)?)
    }

    /// Like [`lookup`](Self::lookup), but returns each match as an
    /// [`EntryView`] that reads the entry in place.
    ///
    /// Nothing is copied, so this is several times faster than `lookup` when
    /// the matches are only inspected, filtered or counted. Call
    /// [`EntryView::deserialize`] on the ones you want to keep.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use odict::LookupOptions;
    /// # fn demo(dict: &odict::OpenDictionary) -> odict::Result<()> {
    /// let archived = dict.contents()?;
    ///
    /// for result in archived.lookup_views(&vec!["run"], LookupOptions::default())? {
    ///     let view = result.entry;
    ///     println!("{} has {} etymologies", view.term(), view.entry().etymologies.len());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[allow(clippy::ptr_arg)] // the same signature as `lookup`
    pub fn lookup_views<Query, Options>(
        &self,
        queries: &Vec<Query>,
        options: Options,
    ) -> crate::Result<Vec<LookupResult<EntryView<'_>>>>
    where
        Query: AsRef<str> + Send + Sync,
        Options: AsRef<LookupOptions> + Send + Sync,
    {
        for_each_query(queries, |query| lookup_query(self, query, options.as_ref()))
    }

    /// Splits each query into the longest terms that have entries, and
    /// returns every match as an owned [`Entry`].
    #[allow(clippy::ptr_arg)] // a slice would do, but this is the published signature
    pub fn split<Query, Options>(
        &self,
        queries: &Vec<Query>,
        options: Options,
    ) -> crate::Result<Vec<LookupResult<Entry>>>
    where
        Query: AsRef<str> + Send + Sync,
        Options: AsRef<crate::split::SplitOptions> + Send + Sync,
    {
        deserialize_results(self.split_views(queries, options)?)
    }

    /// Like [`split`](Self::split), but returns each match as an
    /// [`EntryView`] that reads the entry in place.
    #[allow(clippy::ptr_arg)] // the same signature as `split`
    pub fn split_views<Query, Options>(
        &self,
        queries: &Vec<Query>,
        options: Options,
    ) -> crate::Result<Vec<LookupResult<EntryView<'_>>>>
    where
        Query: AsRef<str> + Send + Sync,
        Options: AsRef<crate::split::SplitOptions> + Send + Sync,
    {
        for_each_query(queries, |query| split_query(self, query, options.as_ref()))
    }
}

/// Turns matches in a compiled dictionary into owned entries.
fn deserialize_results(
    results: Vec<LookupResult<EntryView<'_>>>,
) -> crate::Result<Vec<LookupResult<Entry>>> {
    let deserialize = |result: &LookupResult<EntryView<'_>>| {
        Ok(LookupResult {
            entry: result.entry.deserialize()?,
            directed_from: result
                .directed_from
                .map(|entry| entry.deserialize())
                .transpose()?,
        })
    };

    // Threads only pay off when there is a batch to share between them
    match results.len() {
        0..=8 => results.iter().map(deserialize).collect(),
        _ => results.par_iter().map(deserialize).collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use crate::{lookup::LookupOptions, schema::Dictionary};

    #[test]
    fn test_lookup_follow_limit() {
        // Create a dictionary with a chain of redirects: alias1 -> alias2 -> target
        let xml = r#"
        <dictionary>
            <entry term="target">
                <ety>
                    <sense pos="n">
                        <definition value="The final destination" />
                    </sense>
                </ety>
            </entry>
            <entry term="alias2" see="target" />
            <entry term="alias1" see="alias2" />
        </dictionary>
        "#;

        let dict = Dictionary::from_str(xml).unwrap();

        // Test with follow=false (no following)
        let result = dict
            .lookup(&vec!["alias1"], LookupOptions::default().follow(false))
            .unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].entry.term, "alias1");
        assert!(result[0].directed_from.is_none());

        // Test with follow=true (follows until entry with etymologies found)
        // Should follow alias1 -> alias2 -> target and stop at target since it has etymologies
        let result = dict
            .lookup(&vec!["alias1"], LookupOptions::default().follow(true))
            .unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].entry.term, "target");
        assert!(result[0].directed_from.is_some());
        assert_eq!(result[0].directed_from.unwrap().term, "alias1");

        // Test starting from alias2 should also reach target
        let result = dict
            .lookup(&vec!["alias2"], LookupOptions::default().follow(true))
            .unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].entry.term, "target");
        assert!(result[0].directed_from.is_some());
        assert_eq!(result[0].directed_from.unwrap().term, "alias2");
    }

    #[test]
    fn test_lookup_redirect_loop_detection() {
        // Create a dictionary with circular redirects: loop1 -> loop2 -> loop1
        let xml = r#"
        <dictionary>
            <entry term="loop1" see="loop2" />
            <entry term="loop2" see="loop1" />
        </dictionary>
        "#;

        let dict = Dictionary::from_str(xml).unwrap();

        // Test that circular redirects are detected and return an error
        let result = dict.lookup(&vec!["loop1"], LookupOptions::default().follow(true));

        assert!(result.is_err());

        let error_message = result.unwrap_err().to_string();

        assert_eq!(
            error_message,
            "Redirect loop detected: loop1 -> loop2 -> loop1"
        );

        assert!(error_message.contains("loop1"));
        assert!(error_message.contains("loop2"));
    }

    #[test]
    fn test_lookup_redirect_case_insensitive() {
        // Create a dictionary with redirects where case differs in queries
        let xml = r#"
        <dictionary>
            <entry term="target">
                <ety>
                    <sense pos="n">
                        <definition value="The final destination" />
                    </sense>
                </ety>
            </entry>
            <entry term="alias" see="target" />
        </dictionary>
        "#;

        let dict = Dictionary::from_str(xml).unwrap();

        // Test case insensitive redirect following with uppercase query
        let result = dict
            .lookup(
                &vec!["ALIAS"],
                LookupOptions::default().follow(true).insensitive(true),
            )
            .unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].entry.term, "target");
        assert!(result[0].directed_from.is_some());
        assert_eq!(result[0].directed_from.unwrap().term, "alias");

        // Test case insensitive redirect following with mixed case query
        let result = dict
            .lookup(
                &vec!["Alias"],
                LookupOptions::default().follow(true).insensitive(true),
            )
            .unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].entry.term, "target");
        assert!(result[0].directed_from.is_some());
        assert_eq!(result[0].directed_from.unwrap().term, "alias");

        // Test that case sensitive mode doesn't find mismatched case
        let result = dict
            .lookup(
                &vec!["ALIAS"],
                LookupOptions::default().follow(true).insensitive(false),
            )
            .unwrap();

        assert_eq!(result.len(), 0);

        // Test that exact case match works in case sensitive mode
        let result = dict
            .lookup(
                &vec!["alias"],
                LookupOptions::default().follow(true).insensitive(false),
            )
            .unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].entry.term, "target");
    }
}
