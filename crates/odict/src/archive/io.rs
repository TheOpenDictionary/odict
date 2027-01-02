//! The outside of an `.odict` file: what is wrapped around the archive.
//!
//! A file is, in order:
//!
//! 1. the signature, the 5 bytes `ODICT`
//! 2. the length of the version, as a little-endian `u64`
//! 3. the version of the library that wrote the file, as text
//! 4. the length of the content, as a little-endian `u64`
//! 5. the content: the archive (see [`dictionary`](super::dictionary)), compressed
//!    with Brotli

use super::compression::{compress, decompress, CompressOptions};
use std::{
    io::{Cursor, Read},
    sync::LazyLock,
};

use rkyv::util::AlignedVec;

use super::version::SemanticVersion;
use crate::{Error, Result};

/// The bytes that every `.odict` file starts with.
pub(crate) const SIGNATURE: &[u8; 5] = b"ODICT";

/// The version of this library, which is written to every file. A file can
/// be read if its version is compatible with this one: see
/// [`SemanticVersion::is_compatible`].
pub(crate) static VERSION: LazyLock<SemanticVersion> =
    LazyLock::new(|| SemanticVersion::from(env!("CARGO_PKG_VERSION")));

/// Wraps the content of a dictionary as the bytes of an `.odict` file.
pub(crate) fn write(content: &[u8], options: &CompressOptions) -> Result<Vec<u8>> {
    let version = VERSION.as_bytes();
    let compressed = compress(content, options)?;

    let mut file = Vec::with_capacity(SIGNATURE.len() + 8 + version.len() + 8 + compressed.len());

    file.extend_from_slice(SIGNATURE);
    file.extend_from_slice(&(version.len() as u64).to_le_bytes());
    file.extend_from_slice(&version);
    file.extend_from_slice(&(compressed.len() as u64).to_le_bytes());
    file.extend_from_slice(&compressed);

    Ok(file)
}

/// Unwraps the bytes of an `.odict` file: the version that wrote it, and its
/// decompressed content.
///
/// Fails with [`Error::InvalidSignature`] if the bytes aren't an `.odict`
/// file, and with [`Error::Incompatible`] if this library can't read what
/// that version wrote.
pub(crate) fn read(file: &[u8]) -> Result<(SemanticVersion, AlignedVec)> {
    let mut reader = Cursor::new(file);

    let mut signature = [0; SIGNATURE.len()];
    reader.read_exact(&mut signature)?;

    if &signature != SIGNATURE {
        return Err(Error::InvalidSignature);
    }

    let version = SemanticVersion::from(read_sized(&mut reader)?);

    if !version.is_compatible(&VERSION) {
        return Err(Error::Incompatible(
            version.to_string(),
            VERSION.to_string(),
        ));
    }

    let content = decompress(&read_sized(&mut reader)?)?;

    Ok((version, content))
}

/// Reads a length, then that many bytes.
fn read_sized(reader: &mut Cursor<&[u8]>) -> Result<Vec<u8>> {
    let mut size = [0; size_of::<u64>()];
    reader.read_exact(&mut size)?;

    let mut bytes = vec![0; u64::from_le_bytes(size) as usize];
    reader.read_exact(&mut bytes)?;

    Ok(bytes)
}
