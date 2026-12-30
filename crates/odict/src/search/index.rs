use std::{ffi::OsStr, fs::create_dir_all, fs::remove_dir_all, path::PathBuf};
use tantivy::{doc, tokenizer::TextAnalyzer, Index};

use crate::{
    archive::fingerprint, archive::ArchivedDictionary, config::DEFAULT_CONFIG_DIR,
    preview::PreviewOptions, schema::Dictionary,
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

macro_rules! index {
    ($name:ident) => {
      impl $name {
        pub fn index<Options: AsRef<IndexOptions>>(
            &self,
            options: Options,
        ) -> crate::Result<()> {
            let opts = options.as_ref();
            let index_path = opts.dir.join(self.id.as_str());

            if opts.overwrite && index_path.exists() {
                remove_dir_all(&index_path)?;
            }

            if !index_path.exists() {
                create_dir_all(&index_path)?;
            }

            let index = Index::create_in_dir(&index_path, SCHEMA.to_owned())?;

            index
                .tokenizers()
                .register(CUSTOM_TOKENIZER, opts.tokenizer.clone());

            let mut index_writer = index.writer(opts.memory)?;

            for (i, entry) in self.iter_entries().enumerate() {
                let term: &str = entry.term.as_ref();
                let document = doc!(
                  *FIELD_TERM => term,
                  *FIELD_DEFINITIONS => entry.preview(PreviewOptions::default())
                );

                if index_writer.add_document(document).is_ok() {
                    let cb = options.as_ref().cb_on_item.as_ref();
                    cb(i, term);
                }
            }

            // The fingerprint is saved together with the documents, so an
            // index never has one without the other.
            let mut commit = index_writer.prepare_commit()?;
            commit.set_payload(&self.index_fingerprint()?);
            commit.commit()?;
            index_writer.wait_merging_threads()?;

            Ok(())
        }
    }
    };
}

index!(Dictionary);
index!(ArchivedDictionary);

impl Dictionary {
    /// What an index built from this dictionary records as its source.
    ///
    /// This reads the whole dictionary each time. A compiled dictionary has
    /// the same value stored in it.
    pub(super) fn index_fingerprint(&self) -> crate::Result<String> {
        Ok(as_payload(fingerprint::of(self)?))
    }
}

impl ArchivedDictionary {
    /// What an index built from this dictionary records as its source.
    pub(super) fn index_fingerprint(&self) -> crate::Result<String> {
        Ok(as_payload(self.fingerprint()))
    }
}

/// How a fingerprint is written in an index.
fn as_payload(fingerprint: u64) -> String {
    format!("{fingerprint:016x}")
}

impl crate::archive::EntryHandle<'_> {
    /// The text that is indexed for the entry, read without deserializing it.
    fn preview(&self, options: PreviewOptions) -> String {
        self.entry.preview(options)
    }
}

/// The fingerprint of the dictionary that an index was built from. `None`
/// if it was built by a release that didn't record one.
pub(super) fn indexed_fingerprint(index: &Index) -> Option<String> {
    index.load_metas().ok()?.payload
}
