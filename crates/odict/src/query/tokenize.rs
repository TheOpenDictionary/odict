use charabia::Segment;
use rayon::prelude::*;

use super::lookup::{LookupOptions, LookupResult, LookupStrategy};
use crate::{
    archive::ArchivedDictionary,
    schema::{Dictionary, Entry},
};

pub type Language = charabia::Language;
pub type TokenKind = charabia::TokenKind;
pub type Script = charabia::Script;

/* ----------------------------------------------------------------------------- */
/*                                Tokenize Options                               */
/* ----------------------------------------------------------------------------- */

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<T> {
    pub lemma: String,
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
    pub script: Script,
    pub language: Option<Language>,
    pub entries: Vec<LookupResult<T>>,
}

#[derive(Default)]
pub struct TokenizeOptions {
    /// Whether to follow see_also links until finding an entry with etymologies.
    pub follow: bool,
    // The list of languages to be considered during tokenization. Defaults to all languages supported by whatlang.
    pub allow_list: Option<Vec<Language>>,
    pub insensitive: bool,
}

impl AsRef<TokenizeOptions> for TokenizeOptions {
    fn as_ref(&self) -> &TokenizeOptions {
        self
    }
}

impl TokenizeOptions {
    pub fn follow(mut self, follow: bool) -> Self {
        self.follow = follow;
        self
    }

    pub fn allow_list(mut self, allow_list: Vec<Language>) -> Self {
        self.allow_list = Some(allow_list);
        self
    }

    pub fn insensitive(mut self, insensitive: bool) -> Self {
        self.insensitive = insensitive;
        self
    }
}

/* -------------------------------------------------------------------------- */
/*                               Implementation                               */
/* -------------------------------------------------------------------------- */

// Charabia isn't always reliable in determine what is whitespace/separator/etc
fn is_valid_token(input: &str) -> bool {
    let c: String = input
        .chars()
        .filter(|c| !c.is_ascii_punctuation() && !c.is_control() && !c.is_whitespace())
        .collect();

    !c.trim().is_empty()
}

/// Splits text into tokens, and looks each one up with `lookup`.
fn tokenize_with<T, Lookup>(
    text: &str,
    options: &TokenizeOptions,
    lookup: Lookup,
) -> crate::Result<Vec<Token<T>>>
where
    T: Send,
    Lookup: Fn(&Vec<&str>, LookupOptions) -> crate::Result<Vec<LookupResult<T>>> + Sync,
{
    text.segment_with_option(None, options.allow_list.as_deref())
        .filter(|token| !token.is_separator() && is_valid_token(token.lemma()))
        .collect::<Vec<_>>()
        .par_iter()
        .map(|token| {
            let lemma = token.lemma();
            let script = token.script;

            // Chinese and Japanese text has no spaces, so a token can be
            // several words
            let strategy = if script == Script::Cj {
                LookupStrategy::Split(1)
            } else {
                LookupStrategy::Exact
            };

            let entries = lookup(
                &vec![lemma],
                LookupOptions::default()
                    .strategy(strategy)
                    .follow(options.follow)
                    .insensitive(options.insensitive),
            )?;

            Ok(Token {
                lemma: lemma.to_string(),
                start: token.char_start,
                end: token.char_end,
                kind: token.kind,
                script,
                language: token.language,
                entries,
            })
        })
        .collect()
}

impl Dictionary {
    /// Splits text into tokens, with the entries for each one.
    pub fn tokenize<'a, Options>(
        &'a self,
        text: &str,
        options: Options,
    ) -> crate::Result<Vec<Token<&'a Entry>>>
    where
        Options: AsRef<TokenizeOptions> + Send + Sync,
    {
        tokenize_with(text, options.as_ref(), |query, lookup| {
            self.lookup(query, lookup)
        })
    }
}

impl ArchivedDictionary {
    /// Splits text into tokens, with the entries for each one.
    pub fn tokenize<Options>(
        &self,
        text: &str,
        options: Options,
    ) -> crate::Result<Vec<Token<Entry>>>
    where
        Options: AsRef<TokenizeOptions> + Send + Sync,
    {
        tokenize_with(text, options.as_ref(), |query, lookup| {
            self.lookup(query, lookup)
        })
    }
}
