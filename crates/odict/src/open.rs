//! A compiled dictionary in memory: building one, opening one and saving it.
//!
//! [`OpenDictionary`] holds the decompressed content of an `.odict` file.
//! There are three ways to get one:
//!
//! - [`Dictionary::build`] compiles a dictionary that was read from XML.
//! - [`OpenDictionary::from_bytes`] and [`OpenDictionary::from_path`] open a
//!   compiled dictionary.
//! - [`OpenDictionary::load`] takes a name, which can be a remote dictionary
//!   such as `wiktionary/eng`, an alias or a path.
//!
//! [`OpenDictionary::contents`] gives access to what is stored, and
//! [`OpenDictionary::to_bytes`] and [`OpenDictionary::to_disk`] save it.
//!
//! ```no_run
//! use odict::{schema::Dictionary, OpenDictionary};
//!
//! let mut compiled = Dictionary::from_path("dictionary.xml")?.build()?;
//!
//! compiled.to_disk("dictionary.odict")?;
//!
//! let opened = OpenDictionary::from_path("dictionary.odict")?;
//! let entry = opened.contents()?.resolve("hello")?;
//! # Ok::<(), odict::Error>(())
//! ```

use std::{
    fs::{canonicalize, File},
    io::Write,
    path::{Path, PathBuf},
};

use rkyv::util::AlignedVec;

use crate::{
    archive::{
        self,
        container::{self, CompressOptions, SIGNATURE, VERSION},
        version::SemanticVersion,
        ArchivedDictionary,
    },
    schema::Dictionary,
};

#[derive(Clone, Debug)]
pub struct OpenDictionary {
    pub(crate) signature: String,
    pub(crate) version: SemanticVersion,
    pub(crate) path: Option<PathBuf>,
    pub(crate) content: AlignedVec,
}

impl OpenDictionary {
    pub fn signature(&self) -> &str {
        &self.signature
    }

    /// The file this dictionary was opened from or last saved to.
    pub fn path(&self) -> &Option<PathBuf> {
        &self.path
    }

    /// The version of the library that compiled this dictionary.
    pub fn version(&self) -> &SemanticVersion {
        &self.version
    }

    /// The size of this dictionary as a file, in bytes.
    pub fn size(&self) -> crate::Result<u64> {
        if let Some(path) = &self.path {
            if let Ok(metadata) = std::fs::metadata(path) {
                return Ok(metadata.len());
            }
        }

        let bytes = self.to_bytes()?;

        Ok(bytes.len().try_into()?)
    }

    /// What the dictionary stores, read in place.
    pub fn contents(&self) -> crate::Result<&ArchivedDictionary> {
        archive::access(&self.content)
    }
}

/* -------------------------------------------------------------------------- */
/*                                    Build                                   */
/* -------------------------------------------------------------------------- */

impl Dictionary {
    /// Compiles this dictionary.
    ///
    /// Fails with [`Error::DuplicateTerms`](crate::Error::DuplicateTerms) if
    /// two entries share a term.
    ///
    /// A `see`, `lemma` or form that names a term without an entry is not an
    /// error. Use [`Dictionary::unresolved_references`] to find those.
    pub fn build(&self) -> crate::Result<OpenDictionary> {
        self.require_unique_terms()?;

        Ok(OpenDictionary {
            signature: String::from_utf8_lossy(SIGNATURE).to_string(),
            version: VERSION.clone(),
            path: None,
            content: archive::serialize(self)?,
        })
    }
}

/* -------------------------------------------------------------------------- */
/*                                    Open                                    */
/* -------------------------------------------------------------------------- */

impl OpenDictionary {
    /// Opens a compiled dictionary from the bytes of an `.odict` file.
    ///
    /// Fails if the bytes aren't an `.odict` file
    /// ([`Error::InvalidSignature`](crate::Error::InvalidSignature)), if a
    /// version of the library that this one isn't compatible with wrote them
    /// ([`Error::Incompatible`](crate::Error::Incompatible)), or if a release
    /// from before the current layout did
    /// ([`Error::UnsupportedLayout`](crate::Error::UnsupportedLayout)).
    pub fn from_bytes<T>(data: T) -> crate::Result<OpenDictionary>
    where
        T: AsRef<[u8]>,
    {
        let (version, content) = container::read(data.as_ref())?;

        archive::check_header(&content)?;

        Ok(Self {
            signature: String::from_utf8_lossy(SIGNATURE).to_string(),
            version,
            path: None,
            content,
        })
    }

    /// Opens a compiled dictionary from an `.odict` file, and remembers the
    /// path.
    pub fn from_path<P: AsRef<Path>>(path: P) -> crate::Result<OpenDictionary> {
        let buffer = crate::fs::read_to_bytes(&path)?;
        let mut result = Self::from_bytes(&buffer)?;
        result.path = Some(path.as_ref().to_path_buf());
        Ok(result)
    }
}

/* -------------------------------------------------------------------------- */
/*                                    Load                                    */
/* -------------------------------------------------------------------------- */

/// Where [`OpenDictionary::load_with_options`] looks for a dictionary.
#[derive(Clone)]
pub struct LoadOptions<'a> {
    #[cfg(feature = "alias")]
    alias_manager: crate::alias::AliasManager,
    #[cfg(feature = "http")]
    downloader: crate::remote::DictionaryDownloader<'a>,
    #[cfg(feature = "config")]
    config_dir: PathBuf,
    phantom: std::marker::PhantomData<&'a ()>,
}

impl<'a> Default for LoadOptions<'a> {
    fn default() -> Self {
        LoadOptions {
            #[cfg(feature = "config")]
            config_dir: crate::config::DEFAULT_CONFIG_DIR.to_path_buf(),
            #[cfg(feature = "alias")]
            alias_manager: crate::alias::AliasManager::default(),
            #[cfg(feature = "http")]
            downloader: crate::remote::DictionaryDownloader::default(),
            phantom: std::marker::PhantomData,
        }
    }
}

impl<'a> LoadOptions<'a> {
    #[cfg(feature = "alias")]
    pub fn with_alias_manager(mut self, manager: crate::alias::AliasManager) -> Self {
        self.alias_manager = manager;
        self
    }

    #[cfg(feature = "config")]
    pub fn with_config_dir<D: AsRef<std::ffi::OsStr> + ?Sized>(mut self, dir: &D) -> Self {
        self.config_dir = PathBuf::from(dir);

        #[cfg(feature = "alias")]
        if self.alias_manager.config_dir.is_none() {
            self.alias_manager.config_dir = Some(self.config_dir.clone());
        }

        #[cfg(feature = "http")]
        if self.downloader.options.config_dir.is_none() {
            self.downloader.options.config_dir = Some(self.config_dir.clone());
        }

        self
    }

    #[cfg(feature = "http")]
    pub fn with_downloader(mut self, downloader: crate::remote::DictionaryDownloader<'a>) -> Self {
        self.downloader = downloader;
        self
    }
}

impl OpenDictionary {
    /// Opens a dictionary by name. The name is tried as a remote dictionary
    /// (`dictionary/language`, with the `http` feature), then as an alias
    /// (with the `alias` feature), then as a path.
    pub async fn load_with_options<'a>(
        name: &str,
        #[allow(unused_variables)] options: LoadOptions<'a>,
    ) -> crate::Result<OpenDictionary> {
        #[cfg(feature = "http")]
        match OpenDictionary::from_remote_with_downloader(name, options.downloader).await {
            Ok(dictionary) => {
                return Ok(dictionary);
            }
            // If the name is invalid, skip
            Err(crate::Error::InvalidDictionaryName(_)) => {}
            Err(e) => {
                return Err(e);
            }
        }

        #[cfg(feature = "alias")]
        match OpenDictionary::from_alias_with_manager(name, options.alias_manager) {
            Ok(dictionary) => {
                return Ok(dictionary);
            }
            // If no alias found, skip
            Err(crate::Error::AliasNotFound(_)) => {}
            Err(e) => {
                return Err(e);
            }
        }

        OpenDictionary::from_path(name)
    }

    pub async fn load(name: &str) -> crate::Result<OpenDictionary> {
        Self::load_with_options(name, LoadOptions::default()).await
    }
}

/* -------------------------------------------------------------------------- */
/*                                    Save                                    */
/* -------------------------------------------------------------------------- */

/// How a dictionary is written as a file.
#[derive(Default)]
pub struct CompilerOptions {
    pub compress_options: CompressOptions,
}

impl AsRef<CompilerOptions> for CompilerOptions {
    fn as_ref(&self) -> &CompilerOptions {
        self
    }
}

impl CompilerOptions {
    pub fn with_compression(mut self, compress_options: CompressOptions) -> Self {
        self.compress_options = compress_options;
        self
    }
}

impl OpenDictionary {
    /// The bytes of this dictionary as an `.odict` file.
    pub fn to_bytes(&self) -> crate::Result<Vec<u8>> {
        self.to_bytes_with_options(CompilerOptions::default())
    }

    pub fn to_bytes_with_options<Options: AsRef<CompilerOptions>>(
        &self,
        options: Options,
    ) -> crate::Result<Vec<u8>> {
        container::write(&self.content, &options.as_ref().compress_options)
    }

    /// Writes this dictionary to an `.odict` file, replacing any file that is
    /// there, and remembers the path.
    pub fn to_disk<P: AsRef<Path>>(&mut self, path: P) -> crate::Result<()> {
        self.to_disk_with_options(path, CompilerOptions::default())
    }

    pub fn to_disk_with_options<Options: AsRef<CompilerOptions>, P: AsRef<Path>>(
        &mut self,
        path: P,
        options: Options,
    ) -> crate::Result<()> {
        let buf = self.to_bytes_with_options(options)?;
        let mut file = File::create(&path)?;

        file.write_all(&buf)?;
        file.flush()?;

        self.path = canonicalize(path)?.to_str().map(PathBuf::from);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::LoadOptions;

    #[test]
    fn test_config_set() {
        let path = PathBuf::from("some/config/dir");
        let options = LoadOptions::default().with_config_dir(&path);

        assert_eq!(options.downloader.options.config_dir, Some(path.clone()));
        assert_eq!(options.alias_manager.config_dir, Some(path.clone()));
    }
}
