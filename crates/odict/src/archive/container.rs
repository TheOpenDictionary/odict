//! The outside of an `.odict` file: what is wrapped around the archive.
//!
//! A file is, in order:
//!
//! 1. the signature, the 5 bytes `ODICT`
//! 2. the length of the version, as a little-endian `u64`
//! 3. the version of the library that wrote the file, as text
//! 4. the length of the content, as a little-endian `u64`
//! 5. the content: the archive (see [`layout`](super::layout)), compressed
//!    with Brotli

use std::{
    io::{Cursor, Read, Write},
    sync::LazyLock,
};

use byteorder::{LittleEndian, ReadBytesExt};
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

#[derive(Debug)]
pub struct CompressOptions {
    pub quality: u32,
    pub window_size: u32,
}

impl AsRef<CompressOptions> for CompressOptions {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl CompressOptions {
    pub fn quality(mut self, quality: u32) -> Self {
        self.quality = quality;
        self
    }

    pub fn window_size(mut self, window_size: u32) -> Self {
        self.window_size = window_size;
        self
    }
}

impl Default for CompressOptions {
    fn default() -> Self {
        Self {
            quality: 8,
            window_size: 22,
        }
    }
}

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
    let size = reader.read_u64::<LittleEndian>()?;
    let mut bytes = vec![0; size as usize];

    reader.read_exact(&mut bytes)?;

    Ok(bytes)
}

fn compress(bytes: &[u8], options: &CompressOptions) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut writer =
        brotli::CompressorWriter::new(&mut buf, 4096, options.quality, options.window_size);

    writer.write_all(bytes).expect("Failed to write data");
    writer.flush().expect("Failed to flush data");

    drop(writer);

    Ok(buf)
}

fn decompress(bytes: &[u8]) -> Result<AlignedVec> {
    let mut buf = AlignedVec::new();
    let mut reader = brotli::Decompressor::new(bytes, 4096);

    std::io::copy(&mut reader, &mut buf).expect("Failed to read data");

    Ok(buf)
}
