use std::{ffi::OsStr, path::PathBuf};

use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use tantivy::schema::Value;
use tantivy::TantivyDocument;
use tantivy::{
    collector::TopDocs, query::QueryParser, tokenizer::TextAnalyzer, Index, ReloadPolicy,
};

use crate::{
    archive::ArchivedDictionary,
    schema::{Dictionary, Entry},
};

use super::constants::{CUSTOM_TOKENIZER, DEFAULT_TOKENIZER};
use super::index::IndexOptions;

use super::{
    index::{get_default_index_dir, indexed_fingerprint},
    schema::{FIELD_DEFINITIONS, FIELD_TERM},
};

pub struct SearchOptions {
    pub dir: PathBuf,
    pub threshold: u32,
    pub autoindex: bool,
    pub limit: usize,
    pub tokenizer: TextAnalyzer,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            dir: get_default_index_dir(),
            threshold: 1,
            autoindex: false,
            limit: 10,
            tokenizer: DEFAULT_TOKENIZER.to_owned(),
        }
    }
}

impl SearchOptions {
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    pub fn autoindex(mut self, autoindex: bool) -> Self {
        self.autoindex = autoindex;
        self
    }

    pub fn tokenizer<T>(mut self, tokenizer: T) -> Self
    where
        TextAnalyzer: From<T>,
    {
        self.tokenizer = tokenizer.into();
        self
    }

    pub fn threshold(mut self, threshold: u32) -> Self {
        self.threshold = threshold;
        self
    }

    pub fn dir<P: AsRef<OsStr> + ?Sized>(mut self, dir: &P) -> Self {
        self.dir = PathBuf::from(dir);
        self
    }
}

impl AsRef<SearchOptions> for SearchOptions {
    fn as_ref(&self) -> &SearchOptions {
        self
    }
}

macro_rules! search {
    ($name:ident) => {
        impl $name {
            pub fn search<Options: AsRef<SearchOptions>>(
                &self,
                query: &str,
                options: Options,
            ) -> crate::Result<Vec<Entry>> {
                let opts = options.as_ref();
                let index_path = opts.dir.join(self.id.as_str());

                // An index answers for the dictionary it was built from. If
                // the dictionary has been compiled again since, the index
                // would match on text that is no longer there.
                let fingerprint = self.index_fingerprint()?;
                let existing = Index::open_in_dir(&index_path);
                let is_current = existing
                    .as_ref()
                    .is_ok_and(|index| indexed_fingerprint(index).as_ref() == Some(&fingerprint));

                let index = if is_current || !opts.autoindex {
                    if index_path.exists() && !is_current {
                        return Err(crate::Error::StaleIndex(
                            index_path.to_string_lossy().into_owned(),
                        ));
                    }
                    existing?
                } else {
                    self.index(
                        IndexOptions::default()
                            .dir(&opts.dir)
                            .overwrite(true)
                            .tokenizer(opts.tokenizer.clone()),
                    )?;
                    Index::open_in_dir(&index_path)?
                };

                index
                    .tokenizers()
                    .register(CUSTOM_TOKENIZER, opts.tokenizer.to_owned());

                let reader = index
                    .reader_builder()
                    .reload_policy(ReloadPolicy::OnCommitWithDelay)
                    .try_into()?;

                let searcher = reader.searcher();
                let query_parser =
                    QueryParser::for_index(&index, vec![*FIELD_TERM, *FIELD_DEFINITIONS]);
                let query_obj = query_parser.parse_query(query)?;
                let top_docs = searcher.search(
                    &query_obj,
                    &TopDocs::with_limit(opts.limit).order_by_score(),
                )?;
                let entries = top_docs
                    .par_iter()
                    .filter(|(score, _)| score >= &(opts.threshold as f32))
                    .map(|(_, doc_address)| -> crate::Result<Option<Entry>> {
                        let document: TantivyDocument = searcher.doc(*doc_address)?;
                        let term = document
                            .get_first(*FIELD_TERM)
                            .and_then(|term| term.as_str());

                        // The index only stores terms. One that was built from
                        // another version of the dictionary can name a term
                        // that is no longer here.
                        term.map(|term| self.owned_entry(term))
                            .transpose()
                            .map(Option::flatten)
                    })
                    .collect::<crate::Result<Vec<_>>>()?
                    .into_iter()
                    .flatten()
                    .collect();

                Ok(entries)
            }
        }
    };
}

impl Dictionary {
    fn owned_entry(&self, term: &str) -> crate::Result<Option<Entry>> {
        Ok(self.resolve(term).cloned())
    }
}

impl ArchivedDictionary {
    fn owned_entry(&self, term: &str) -> crate::Result<Option<Entry>> {
        self.resolve(term)
    }
}

search!(Dictionary);
search!(ArchivedDictionary);
