//! The fingerprint of a dictionary: a hash of everything in it.
//!
//! Compiling stores the fingerprint of the source in the file, and a search
//! index records the one it was built from. A search compares the two, which
//! is how it can tell that its index is for another version of the
//! dictionary.

use crate::{schema::Dictionary, Result};

/// Hashes what is written to it with 64-bit FNV-1a.
///
/// The hash is stored in compiled dictionaries and in search indexes, so it
/// has to give the same answer in every release. The standard library's
/// hasher doesn't promise that.
struct Fnv1a(u64);

impl std::io::Write for Fnv1a {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Hashes a dictionary's ID, name and entries, in order.
///
/// Two dictionaries with the same fingerprint have the same content, as far
/// as a 64-bit hash can tell. This reads the whole dictionary; a compiled
/// one has the value stored in it.
pub(crate) fn of(dictionary: &Dictionary) -> Result<u64> {
    let mut hasher = Fnv1a(0xcbf2_9ce4_8422_2325);
    serde_json::to_writer(&mut hasher, dictionary)?;
    Ok(hasher.0)
}
