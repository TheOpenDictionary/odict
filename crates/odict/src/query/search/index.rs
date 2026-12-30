use std::{ffi::OsStr, fs::create_dir_all, fs::remove_dir_all, path::PathBuf};
use tantivy::{doc, tokenizer::TextAnalyzer, Index};

use crate::{
    archive::{fingerprint, ArchivedDictionary, EntryHandle},
    config::DEFAULT_CONFIG_DIR,
    format::preview::PreviewOptions,
    schema::{Dictionary, Entry},
};

use super::constants::{CUSTOM_TOKENIZER, DEFAULT_TOKENIZER};
use super::schema::{FIELD_DEFINITIONS, FIELD_TERM, SCHEMA};

pub type IndexItemCallback = dyn Fn(usize, &str) + Send + Sync;

pub struct IndexOptions {
    pub memory: usize,
    pub dir: PathBuf,
    pub overwrite: bool,
    pub tokenizer: TextAnalyzer,
    pub cb_on_item: Box<IndexItemCallback>,
}

pub fn get_default_index_dir() -> PathBuf {
    DEFAULT_CONFIG_DIR.join(".idx")
}

impl Default for IndexOptions {
    fn default() -> Self {
        Self {
            memory: 50_000_000,
            overwrite: false,
            tokenizer: DEFAULT_TOKENIZER.to_owned(),
            dir: get_default_index_dir(),
            cb_on_item: Box::new(|_, _| {}),
        }
    }
}

impl IndexOptions {
    pub fn tokenizer<T>(mut self, tokenizer: T) -> Self
    where
        TextAnalyzer: From<T>,
    {
        self.tokenizer = tokenizer.into();
        self
    }

    pub fn overwrite(mut self, overwrite: bool) -> Self {
        self.overwrite = overwrite;
        self
    }

    pub fn memory(mut self, memory: usize) -> Self {
        self.memory = memory;
        self
    }

    pub fn dir<P: AsRef<OsStr> + ?Sized>(mut self, dir: &P) -> Self {
        self.dir = PathBuf::from(dir);
        self
    }

    pub fn on_item<F>(mut self, callback: F) -> Self
    where
        F: Fn(usize, &str) + Send + Sync + 'static,
    {
        self.cb_on_item = Box::new(callback);
        self
    }
}

impl AsRef<IndexOptions> for IndexOptions {
    fn as_ref(&self) -> &IndexOptions {
        self
    }
}

/// What a dictionary has to offer to be indexed and searched. Both kinds of
/// dictionary do, so [`index`] and [`search`](super::search) are written once.
pub(super) trait Indexable: Sync {
    fn id(&self) -> &str;

    /// What an index built from this dictionary records as its source.
    fn fingerprint(&self) -> crate::Result<u64>;

    /// Every entry's term, with the text that is searched for it.
    fn documents(&self) -> impl Iterator<Item = (&str, String)>;

    /// The entry that a search result names.
    fn entry(&self, term: &str) -> crate::Result<Option<Entry>>;
}

impl Indexable for Dictionary {
    fn id(&self) -> &str {
        self.id.as_str()
    }

    /// This reads the whole dictionary each time. A compiled dictionary has
    /// the same value stored in it.
    fn fingerprint(&self) -> crate::Result<u64> {
        fingerprint::of(self)
    }

    fn documents(&self) -> impl Iterator<Item = (&str, String)> {
        self.entries.iter().map(|entry| {
            (
                entry.term.as_str(),
                entry.preview(PreviewOptions::default()),
            )
        })
    }

    fn entry(&self, term: &str) -> crate::Result<Option<Entry>> {
        Ok(self.resolve(term).cloned())
    }
}

impl EntryHandle<'_> {
    /// The text that is indexed for the entry, read without deserializing it.
    fn preview(&self, options: PreviewOptions) -> String {
        self.entry.preview(options)
    }
}

impl Indexable for ArchivedDictionary {
    fn id(&self) -> &str {
        self.id.as_str()
    }

    fn fingerprint(&self) -> crate::Result<u64> {
        Ok(self.fingerprint())
    }

    fn documents(&self) -> impl Iterator<Item = (&str, String)> {
        self.iter_entries()
            .map(|entry| (entry.term, entry.preview(PreviewOptions::default())))
    }

    fn entry(&self, term: &str) -> crate::Result<Option<Entry>> {
        self.resolve(term)
    }
}

pub(super) fn index<D: Indexable + ?Sized>(
    dictionary: &D,
    options: &IndexOptions,
) -> crate::Result<()> {
    let index_path = options.dir.join(dictionary.id());

    if options.overwrite && index_path.exists() {
        remove_dir_all(&index_path)?;
    }

    if !index_path.exists() {
        create_dir_all(&index_path)?;
    }

    let index = Index::create_in_dir(&index_path, SCHEMA.to_owned())?;

    index
        .tokenizers()
        .register(CUSTOM_TOKENIZER, options.tokenizer.clone());

    let mut index_writer = index.writer(options.memory)?;

    for (i, (term, definitions)) in dictionary.documents().enumerate() {
        let document = doc!(
          *FIELD_TERM => term,
          *FIELD_DEFINITIONS => definitions
        );

        if index_writer.add_document(document).is_ok() {
            (options.cb_on_item)(i, term);
        }
    }

    // The fingerprint is saved together with the documents, so an
    // index never has one without the other.
    let mut commit = index_writer.prepare_commit()?;
    commit.set_payload(&index_fingerprint(dictionary)?);
    commit.commit()?;
    index_writer.wait_merging_threads()?;

    Ok(())
}

impl Dictionary {
    /// Builds the full-text index that [`search`](Self::search) reads.
    pub fn index<Options: AsRef<IndexOptions>>(&self, options: Options) -> crate::Result<()> {
        index(self, options.as_ref())
    }
}

impl ArchivedDictionary {
    /// Builds the full-text index that [`search`](Self::search) reads.
    pub fn index<Options: AsRef<IndexOptions>>(&self, options: Options) -> crate::Result<()> {
        index(self, options.as_ref())
    }
}

/// A dictionary's fingerprint, as it is written in an index.
pub(super) fn index_fingerprint<D: Indexable + ?Sized>(dictionary: &D) -> crate::Result<String> {
    Ok(format!("{:016x}", dictionary.fingerprint()?))
}

/// The fingerprint of the dictionary that an index was built from. `None`
/// if it was built by a release that didn't record one.
pub(super) fn indexed_fingerprint(index: &Index) -> Option<String> {
    index.load_metas().ok()?.payload
}
