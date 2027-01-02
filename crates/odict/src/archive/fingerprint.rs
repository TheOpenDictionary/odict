//! The fingerprint of a dictionary: a hash of everything in it.
//!
//! Compiling stores the fingerprint of the source in the file, and a search
//! index records the one it was built from. A search compares the two, which
//! is how it can tell that its index is for another version of the
//! dictionary.

use std::{
    hash::Hasher,
    io::{self, Write},
};

use fnv::FnvHasher;

use crate::{schema::Dictionary, Result};

/// Lets `serde_json` write straight into a hasher, so the JSON is never held
/// in memory.
///
/// The hash is stored in compiled dictionaries and in search indexes, so it
/// has to give the same answer in every release. FNV-1a does; the standard
/// library's hasher doesn't promise that.
struct HashWriter(FnvHasher);

impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Hashes a dictionary's ID, name and entries, in order.
///
/// Two dictionaries with the same fingerprint have the same content, as far
/// as a 64-bit hash can tell. This reads the whole dictionary; a compiled
/// one has the value stored in it.
pub(crate) fn of(dictionary: &Dictionary) -> Result<u64> {
    let mut writer = HashWriter(FnvHasher::default());
    serde_json::to_writer(&mut writer, dictionary)?;
    Ok(writer.0.finish())
}
