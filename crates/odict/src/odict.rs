/* -------------------------------------------------------------------------- */
/*                               DictionaryFile                               */
/* -------------------------------------------------------------------------- */

use std::path::PathBuf;

use rkyv::util::AlignedVec;

use crate::{schema::ArchivedDictionary, version::SemanticVersion};

#[derive(Clone, Debug)]
pub struct OpenDictionary {
    pub(crate) signature: String,
    pub(crate) version: SemanticVersion,
    pub(crate) path: Option<PathBuf>,
    /// The archived dictionary. Private, so that it can only be set by
    /// [`OpenDictionary::new`], which checks it.
    bytes: AlignedVec,
}

impl OpenDictionary {
    /// Checks that `bytes` hold a dictionary, and wraps them.
    ///
    /// This is the only place the bytes are checked. Checking reads all of
    /// them, which takes about a second for a large dictionary, so
    /// [`OpenDictionary::contents`] doesn't repeat it.
    pub(crate) fn new(
        signature: String,
        version: SemanticVersion,
        bytes: AlignedVec,
    ) -> crate::Result<Self> {
        rkyv::access::<ArchivedDictionary, rkyv::rancor::Error>(&bytes)?;

        Ok(Self {
            signature,
            version,
            path: None,
            bytes,
        })
    }

    /// The archived dictionary, as it is stored before compression.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn signature(&self) -> &str {
        &self.signature
    }

    pub fn path(&self) -> &Option<PathBuf> {
        &self.path
    }

    pub fn version(&self) -> &SemanticVersion {
        &self.version
    }

    pub fn size(&self) -> crate::Result<u64> {
        if let Some(path) = &self.path {
            if let Ok(metadata) = std::fs::metadata(path) {
                return Ok(metadata.len());
            }
        }

        let bytes = self.to_bytes()?;

        Ok(bytes.len().try_into()?)
    }

    pub fn contents(&self) -> crate::Result<&ArchivedDictionary> {
        // SAFETY: `new` checked these bytes, and nothing can change them
        // afterwards: the field is private and no method writes to it. A clone
        // holds the same bytes at the same alignment, because `AlignedVec`
        // aligns every buffer it allocates.
        Ok(unsafe { rkyv::access_unchecked::<ArchivedDictionary>(&self.bytes) })
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use rkyv::util::AlignedVec;

    use crate::{compress::compress, schema::Dictionary, CompressOptions, OpenDictionary};

    const XML: &str = r#"<dictionary name="Test">
        <entry term="run"><ety><sense pos="v"><definition value="To move fast" /></sense></ety></entry>
        <entry term="ran" see="run" />
    </dictionary>"#;

    fn dictionary() -> OpenDictionary {
        Dictionary::from_str(XML).unwrap().build().unwrap()
    }

    #[test]
    fn content_that_is_not_a_dictionary_is_rejected_when_it_is_opened() {
        let good = dictionary();
        let mut garbage = AlignedVec::new();
        garbage.extend_from_slice(&[0xff; 256]);

        assert!(
            OpenDictionary::new(good.signature.clone(), good.version.clone(), garbage).is_err()
        );
    }

    #[test]
    fn a_file_with_damaged_content_fails_to_load() {
        // Keeps the header of a real file and swaps its content for bytes that
        // decompress, but aren't a dictionary.
        let file = dictionary().to_bytes().unwrap();
        let version_length = u64::from_le_bytes(file[5..13].try_into().unwrap()) as usize;
        let content = compress(&[0xff; 256], CompressOptions::default()).unwrap();

        let mut damaged = file[..13 + version_length].to_vec();
        damaged.extend_from_slice(&(content.len() as u64).to_le_bytes());
        damaged.extend_from_slice(&content);

        assert!(OpenDictionary::from_bytes(&file).is_ok());
        assert!(OpenDictionary::from_bytes(&damaged).is_err());
    }

    #[test]
    fn a_clone_reads_the_same_contents() {
        let original = dictionary();
        let clone = original.clone();
        drop(original);

        let contents = clone.contents().unwrap();
        assert_eq!(
            contents.name.as_deref().map(|name| name.as_str()),
            Some("Test")
        );
        assert_eq!(contents.lexicon(), ["ran", "run"]);
    }
}
