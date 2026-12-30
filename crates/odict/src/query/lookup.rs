//! Looking terms up in a dictionary.
//!
//! A lookup takes a batch of queries and returns the entries that match
//! them. Each query is searched on its own, and the batch is spread over the
//! available threads:
//!
//! 1. The query is matched whole against the dictionary's terms.
//! 2. With [`LookupOptions::insensitive`], a term that has no entry is tried
//!    again in lowercase.
//! 3. With [`LookupOptions::follow`], an entry that only points to another
//!    term (it has a `see` and no etymologies of its own) is replaced by the
//!    entry it points to, through as many redirects as it takes. The match
//!    says which entry it was directed from. Redirects that go in a circle
//!    are an error, [`Error::RedirectLoop`](crate::Error::RedirectLoop).
//! 4. With [`LookupStrategy::Split`], a query that matched nothing whole is
//!    split into the longest pieces that do have entries.
//!
//! # The two kinds of dictionary
//!
//! The same search runs on both, and what differs is how a term is found and
//! what a match holds:
//!
//! - A [`Dictionary`] has its entries in memory, in a set that is hashed by
//!   term. Finding a term is one hash lookup, and a match borrows its entry:
//!   [`LookupResult<&Entry>`](LookupResult).
//! - A compiled [`ArchivedDictionary`] reads from the bytes of a file, where
//!   the terms are sorted. Finding a term is a binary search over blocks of
//!   terms, so it takes O(log n) comparisons. A redirect is stored as a link
//!   to its target, which is followed without another search. While the
//!   search runs, a match is a handle that reads the stored entry in place.
//!   Handles are private to the crate: once every query is done, the matches
//!   are copied out, and the result is an owned
//!   [`LookupResult<Entry>`](LookupResult).
//!
//! # Examples
//!
//! ## An exact lookup
//!
//! ```rust,no_run
//! use odict::{lookup::LookupOptions, OpenDictionary};
//!
//! let file = OpenDictionary::from_path("dictionary.odict")?;
//! let dictionary = file.contents()?;
//!
//! for result in dictionary.lookup(&vec!["hello"], LookupOptions::default())? {
//!     println!("Found: {}", result.entry.term);
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Case, redirects and splitting
//!
//! ```rust,no_run
//! use odict::{
//!     lookup::{LookupOptions, LookupStrategy},
//!     OpenDictionary,
//! };
//!
//! let file = OpenDictionary::from_path("dictionary.odict")?;
//! let dictionary = file.contents()?;
//!
//! let options = LookupOptions::default()
//!     .insensitive(true) // try "Hello" again as "hello"
//!     .follow(true) // go from "ran" to "run"
//!     .strategy(LookupStrategy::Split(2)); // "catdog" gives "cat" and "dog"
//!
//! for result in dictionary.lookup(&vec!["Hello", "ran", "catdog"], options)? {
//!     match result.directed_from {
//!         Some(origin) => println!("{} (from {})", result.entry.term, origin.term),
//!         None => println!("{}", result.entry.term),
//!     }
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
use crate::{
    archive::{ArchivedDictionary, EntryHandle},
    schema::{Dictionary, Entry},
};

use rayon::prelude::*;
use std::{
    borrow::Cow,
    marker::{Send, Sync},
};

/// What a lookup does with a query that matches no term whole.
#[derive(Debug, PartialEq, Clone)]
pub enum LookupStrategy {
    /// Only match a query whole. A query that isn't a term (or, with
    /// [`LookupOptions::insensitive`], isn't one in lowercase either) has no
    /// match.
    Exact,

    /// Split a query that matches nothing whole into the longest pieces that
    /// have entries, from left to right.
    ///
    /// The number is a length in characters: a piece that has no entry and is
    /// no longer than this is skipped. For "catdog" with `Split(2)`, the
    /// lookup tries "catdog", "catdo", "catd" and finds "cat", then goes on
    /// with "dog".
    ///
    /// Each piece that is tried is a search of its own, so this takes up to
    /// n² searches for a query of n characters.
    ///
    /// ```rust
    /// use odict::lookup::{LookupOptions, LookupStrategy};
    ///
    /// let options = LookupOptions::default().strategy(LookupStrategy::Split(2));
    /// ```
    Split(usize),
}

/// How a lookup treats each query. By default, a query has to match a term
/// exactly, and the entry of that term is returned as it is.
///
/// ```rust
/// use odict::lookup::{LookupOptions, LookupStrategy};
///
/// let options = LookupOptions::default()
///     .follow(true)
///     .insensitive(true)
///     .strategy(LookupStrategy::Split(2));
/// ```
#[derive(Debug, Clone)]
pub struct LookupOptions {
    /// Whether to go on from an entry that only points to another term (it
    /// has a `see` and no etymologies) to the entry it points to.
    pub follow: bool,

    /// What to do with a query that matches no term whole.
    pub strategy: LookupStrategy,

    /// Whether to try a term that has no entry again in lowercase.
    ///
    /// An exact match always wins: "Run" finds the entry "Run" if there is
    /// one, and the entry "run" only if there isn't.
    pub insensitive: bool,
}

impl AsRef<LookupOptions> for LookupOptions {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl Default for LookupOptions {
    /// Exact matches only: no redirects are followed, queries aren't split,
    /// and case matters.
    ///
    /// ```rust
    /// use odict::lookup::{LookupOptions, LookupStrategy};
    ///
    /// let options = LookupOptions::default();
    /// assert!(!options.follow);
    /// assert_eq!(options.strategy, LookupStrategy::Exact);
    /// assert!(!options.insensitive);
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
    /// Sets whether redirects are followed. See [`LookupOptions::follow`].
    pub fn follow(mut self, follow: bool) -> Self {
        self.follow = follow;
        self
    }

    /// Sets what happens to a query that matches no term whole.
    pub fn strategy(mut self, strategy: LookupStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    /// Sets whether a term without an entry is tried again in lowercase. See
    /// [`LookupOptions::insensitive`].
    pub fn insensitive(mut self, insensitive: bool) -> Self {
        self.insensitive = insensitive;
        self
    }
}

/// One match of a lookup.
///
/// `E` is how the entry is held: `&Entry`, borrowed from a [`Dictionary`], or
/// an owned [`Entry`] from a compiled dictionary.
///
/// ```rust
/// use odict::{lookup::LookupResult, schema::Entry};
///
/// fn describe(result: &LookupResult<Entry>) -> String {
///     match &result.directed_from {
///         Some(origin) => format!("{} (from {})", result.entry.term, origin.term),
///         None => result.entry.term.clone(),
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LookupResult<E> {
    /// The entry that matched. If redirects were followed, this is the entry
    /// at the end of them.
    pub entry: E,

    /// The entry that the query found first, if it redirected to `entry`.
    /// Through several redirects, this stays the first one: looking up
    /// "dash", which points to "sprint", which points to "run", gives the
    /// entry "run", directed from "dash".
    pub directed_from: Option<E>,
}

/* -------------------------------------------------------------------------- */
/*                                   Methods                                  */
/* -------------------------------------------------------------------------- */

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
    type Found<'a> = EntryHandle<'a>;

    fn find<'a>(&'a self, term: &str) -> Option<EntryHandle<'a>> {
        self.get_handle(term)
    }

    /// A compiled entry links to its target, so the target's entry is found
    /// without a search.
    fn redirect<'a>(
        &'a self,
        entry: EntryHandle<'a>,
    ) -> crate::Result<Option<Redirect<'a, EntryHandle<'a>>>> {
        entry.redirect()
    }
}

impl<'a> EntryHandle<'a> {
    /// The term to continue with when following redirects, and its entry if
    /// it has one. Like [`Entry::redirect_target`], for a compiled entry.
    fn redirect(&self) -> crate::Result<Option<Redirect<'a, EntryHandle<'a>>>> {
        let Some(link) = self.entry.see_also.as_ref() else {
            return Ok(None);
        };
        if !self.entry.etymologies.is_empty() {
            return Ok(None);
        }
        let term = self.term_at(link)?;
        Ok((!term.is_empty()).then(|| (term, self.entry_at(link))))
    }
}

/// Finds the entry for a term. This is the whole search for one term.
///
/// It goes from term to term, starting at `query`, until one has an entry to
/// return:
///
/// 1. A term that this search has already left means the redirects go in a
///    circle, which is an error.
/// 2. The term's entry is looked up, unless the redirect that led here
///    already came with it.
/// 3. If the term has no entry and `options.insensitive` is set, the search
///    goes on with the term in lowercase. Otherwise there is no match.
/// 4. If `options.follow` is set and the entry is a redirect, the search
///    goes on with the term it redirects to. Otherwise the entry is the
///    match.
///
/// A match says which entry the first redirect started from.
///
/// Once a term has been retried in lowercase, a failure counts as no match:
/// the dictionary has no entry for what was asked, and the trouble a guess
/// at another spelling runs into is not the caller's error.
fn find_entry<'a, S: Searchable + ?Sized>(
    source: &'a S,
    query: &str,
    options: &LookupOptions,
) -> crate::Result<Option<LookupResult<S::Found<'a>>>> {
    // The terms this search has left, to notice a circle of redirects
    let mut path: Vec<Cow<str>> = Vec::new();
    // The entry that the first redirect started from
    let mut directed_from = None;
    // The term to look at next, and its entry if a redirect already gave it
    let mut term = Cow::Borrowed(query);
    let mut known = None;
    // Whether a term has been retried in lowercase
    let mut lowercased = false;

    loop {
        let fail = move |error| if lowercased { Ok(None) } else { Err(error) };

        if path.contains(&term) {
            path.push(term);
            return fail(crate::Error::RedirectLoop(path.join(" -> ")));
        }

        let Some(entry) = known.take().or_else(|| source.find(&term)) else {
            if !options.insensitive {
                return Ok(None);
            }

            let lowercase = term.to_lowercase();

            if lowercase == term {
                return Ok(None);
            }

            lowercased = true;
            path.push(term);
            term = Cow::Owned(lowercase);
            continue;
        };

        let redirect = if options.follow {
            match source.redirect(entry) {
                Ok(redirect) => redirect,
                Err(error) => return fail(error),
            }
        } else {
            None
        };

        let Some((target, target_entry)) = redirect else {
            return Ok(Some(LookupResult {
                entry,
                directed_from,
            }));
        };

        directed_from = directed_from.or(Some(entry));
        path.push(term);
        term = Cow::Borrowed(target);
        known = target_entry;
    }
}

/// Splits a query into the longest pieces that have entries, from left to
/// right. A piece of `threshold` characters or fewer that has no entry is
/// skipped.
fn split_query<'a, S: Searchable + ?Sized>(
    source: &'a S,
    query: &str,
    threshold: usize,
    options: &LookupOptions,
) -> crate::Result<Vec<LookupResult<S::Found<'a>>>> {
    let chars: Vec<_> = query.chars().collect();
    let mut results = Vec::new();
    let mut start = 0;
    let mut end = chars.len();

    while start < end {
        let piece: String = chars[start..end].iter().collect();

        match find_entry(source, &piece, options)? {
            Some(result) => {
                results.push(result);
                start = end;
                end = chars.len();
            }
            None if end - start <= threshold => {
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
    if let Some(result) = find_entry(source, query, options)? {
        return Ok(vec![result]);
    }

    match options.strategy {
        LookupStrategy::Exact => Ok(vec![]),
        LookupStrategy::Split(threshold) => split_query(source, query, threshold, options),
    }
}

/// Splits one query, with the options of the public `split` methods.
fn split_with_options<'a, S: Searchable + ?Sized>(
    source: &'a S,
    query: &str,
    options: &super::split::SplitOptions,
) -> crate::Result<Vec<LookupResult<S::Found<'a>>>> {
    let lookup = LookupOptions::default()
        .follow(options.follow)
        .insensitive(options.insensitive);

    split_query(source, query, options.threshold, &lookup)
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
    /// use odict::{
    ///     lookup::{LookupOptions, LookupStrategy},
    ///     schema::Dictionary,
    /// };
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
        Options: AsRef<super::split::SplitOptions> + Send + Sync,
    {
        for_each_query(queries, |query| {
            split_with_options(self, query, options.as_ref())
        })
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
    /// use odict::{
    ///     lookup::{LookupOptions, LookupStrategy},
    ///     OpenDictionary,
    /// };
    /// # fn demo(dict: &OpenDictionary) -> odict::Result<()> {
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
        let handles = for_each_query(queries, |query| lookup_query(self, query, options.as_ref()))?;

        deserialize_results(handles)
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
        Options: AsRef<super::split::SplitOptions> + Send + Sync,
    {
        let handles = for_each_query(queries, |query| {
            split_with_options(self, query, options.as_ref())
        })?;

        deserialize_results(handles)
    }
}

/// Turns matches in a compiled dictionary into owned entries.
fn deserialize_results(
    results: Vec<LookupResult<EntryHandle<'_>>>,
) -> crate::Result<Vec<LookupResult<Entry>>> {
    let deserialize = |result: &LookupResult<EntryHandle<'_>>| {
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

    use crate::{query::lookup::LookupOptions, schema::Dictionary};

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

    #[test]
    fn a_failure_after_the_lowercase_retry_counts_as_no_match() {
        // "LOOP1" has no entry, so it is tried again as "loop1", which leads
        // in a circle
        let xml = r#"
        <dictionary>
            <entry term="loop1" see="loop2" />
            <entry term="loop2" see="loop1" />
        </dictionary>
        "#;

        let dict = Dictionary::from_str(xml).unwrap();
        let options = LookupOptions::default().follow(true).insensitive(true);

        assert!(dict.lookup(&vec!["LOOP1"], &options).unwrap().is_empty());

        let compiled = dict.build().unwrap();
        let contents = compiled.contents().unwrap();

        assert!(contents
            .lookup(&vec!["LOOP1"], &options)
            .unwrap()
            .is_empty());
        assert!(contents.lookup(&vec!["loop1"], &options).is_err());
    }
}
