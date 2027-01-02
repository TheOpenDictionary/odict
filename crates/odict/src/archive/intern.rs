//! General-purpose value interning for rkyv.
extern crate alloc;

use alloc::borrow::ToOwned;
use core::{borrow::Borrow, error::Error, fmt, hash::Hash};
use rkyv::{
    rancor::{fail, Fallible, Source, Strategy},
    rc::{ArchivedRc, Flavor, RcResolver},
    ser::{sharing::SharingState, Writer},
    with::{ArchiveWith, DeserializeWith, SerializeWith},
    Archive, Deserialize, Place, Serialize, SerializeUnsized,
};
use std::collections::HashMap;

/// A general-purpose value interner.
pub(super) struct Interner<T> {
    value_to_pos: HashMap<T, Option<usize>>,
}

impl<T> Interner<T> {
    /// Returns a new, empty interner.
    fn new() -> Self {
        Self {
            value_to_pos: HashMap::new(),
        }
    }
}

impl<T> Default for Interner<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
struct NotStarted;

impl fmt::Display for NotStarted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "value was not started interning")
    }
}

impl Error for NotStarted {}

#[derive(Debug)]
struct AlreadyFinished;

impl fmt::Display for AlreadyFinished {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "value was already finished interning")
    }
}

impl Error for AlreadyFinished {}

impl<T, E> Interning<T, E> for Interner<T::Owned>
where
    T::Owned: Hash + Eq + Borrow<T>,
    T: Hash + Eq + ToOwned + ?Sized,
    E: Source,
{
    fn start_interning(&mut self, value: &T) -> SharingState {
        match self.value_to_pos.get(value) {
            None => {
                self.value_to_pos.insert(value.to_owned(), None);
                SharingState::Started
            }
            Some(None) => SharingState::Pending,
            Some(Some(pos)) => SharingState::Finished(*pos),
        }
    }

    fn finish_interning(&mut self, value: &T, pos: usize) -> Result<(), E> {
        match self.value_to_pos.get_mut(value) {
            None => fail!(NotStarted),
            Some(Some(_)) => fail!(AlreadyFinished),
            Some(x) => {
                *x = Some(pos);
                Ok(())
            }
        }
    }
}

/// A shared value interning strategy.
///
/// This trait is required to use [`Intern`].
pub(super) trait Interning<T: ?Sized, E = <Self as Fallible>::Error> {
    /// Starts interning the given value.
    fn start_interning(&mut self, value: &T) -> SharingState;

    /// Finishes interning the given value.
    ///
    /// Returns an error if the value was not pending.
    fn finish_interning(&mut self, value: &T, pos: usize) -> Result<(), E>;
}

#[derive(Debug)]
struct CyclicInternedValueError;

impl fmt::Display for CyclicInternedValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "encountered cyclic shared pointers while interning")
    }
}

impl Error for CyclicInternedValueError {}

/// Helper methods for [`Interning`].
trait InterningExt<T: ?Sized, E>: Interning<T, E> {
    /// Interns and serializes a value.
    ///
    /// Returns the position of the interned value.
    fn serialize_interned(&mut self, value: &T) -> Result<usize, <Self as Fallible>::Error>
    where
        Self: Fallible<Error = E>,
        E: Source,
        T: SerializeUnsized<Self>,
    {
        match self.start_interning(value) {
            SharingState::Started => {
                let pos = value.serialize_unsized(self)?;
                self.finish_interning(value, pos)?;
                Ok(pos)
            }
            SharingState::Pending => fail!(CyclicInternedValueError),
            SharingState::Finished(pos) => Ok(pos),
        }
    }
}

impl<S, T, E> InterningExt<T, E> for S
where
    S: Interning<T, E> + ?Sized,
    T: ?Sized,
{
}

/// The flavor type for interned values.
pub struct InternFlavor;

impl Flavor for InternFlavor {
    const ALLOW_CYCLES: bool = false;
}

/// A wrapper that pools copies of the same value to reduce serialized size.
#[derive(Debug)]
pub(crate) struct Intern;

impl<T: Archive> ArchiveWith<T> for Intern {
    type Archived = ArchivedRc<T::Archived, InternFlavor>;
    type Resolver = RcResolver;

    fn resolve_with(field: &T, resolver: Self::Resolver, out: Place<Self::Archived>) {
        ArchivedRc::resolve_from_ref(field, resolver, out);
    }
}

impl<T, S> SerializeWith<T, S> for Intern
where
    T: Serialize<S>,
    S: Interning<T> + Writer + Fallible + ?Sized,
    S::Error: Source,
{
    fn serialize_with(
        field: &T,
        serializer: &mut S,
    ) -> Result<Self::Resolver, <S as Fallible>::Error> {
        Ok(RcResolver::from_pos(serializer.serialize_interned(field)?))
    }
}

impl<T, D> DeserializeWith<ArchivedRc<T::Archived, InternFlavor>, T, D> for Intern
where
    T: Archive,
    T::Archived: Deserialize<T, D>,
    D: Fallible + ?Sized,
{
    fn deserialize_with(
        field: &ArchivedRc<T::Archived, InternFlavor>,
        deserializer: &mut D,
    ) -> Result<T, <D as Fallible>::Error> {
        field.deserialize(deserializer)
    }
}

impl<S, T, E> Interning<T, E> for Strategy<S, E>
where
    S: Interning<T, E> + ?Sized,
    T: ?Sized,
{
    fn start_interning(&mut self, value: &T) -> SharingState {
        S::start_interning(self, value)
    }

    fn finish_interning(&mut self, value: &T, pos: usize) -> Result<(), E> {
        S::finish_interning(self, value, pos)
    }
}

#[cfg(test)]
mod tests {
    use rkyv::{
        access_unchecked,
        api::serialize_using,
        deserialize,
        rancor::{Panic, ResultExt, Strategy},
        util::{with_arena, AlignedVec},
        Archive, Archived, Deserialize, Serialize,
    };

    use super::Intern;
    use crate::archive::serializer::DictionarySerializer;

    const USERS: [&str; 4] = [
        "Alice, the leader and brains behind the team",
        "Bob, bodybuilder and the muscle of the operation",
        "Carol, safe-cracker and swindler extraordinaire",
        "Dave, Jumanji master of the spirit dimension",
    ];

    type PositionOf = fn(&str) -> Option<u32>;

    fn serialize_interned<T>(value: &T) -> AlignedVec
    where
        T: for<'a> Serialize<Strategy<DictionarySerializer<'a, PositionOf>, Panic>>,
    {
        with_arena(|arena| {
            let position_of: PositionOf = |_| None;
            let mut serializer = DictionarySerializer::new(arena.acquire(), position_of);

            serialize_using::<_, Panic>(value, &mut serializer).always_ok();

            serializer.into_writer()
        })
    }

    #[test]
    fn intern_strings() {
        #[derive(Archive, Serialize, Deserialize, Debug, PartialEq)]
        struct Log {
            #[rkyv(with = Intern)]
            user: String,
            code: u16,
        }

        let mut value = Vec::new();
        for i in 0..1000 {
            value.push(Log {
                user: USERS[i % USERS.len()].to_string(),
                code: (i % u16::MAX as usize) as u16,
            });
        }

        let bytes = serialize_interned(&value);
        assert!(bytes.len() < 20_000);

        let archived = unsafe { access_unchecked::<Archived<Vec<Log>>>(&bytes) };
        for (a, b) in archived.iter().zip(value.iter()) {
            assert_eq!(*a.user, b.user);
            assert_eq!(a.code, b.code);
        }

        let deserialized = deserialize::<Vec<Log>, Panic>(archived).always_ok();
        assert_eq!(deserialized, value);
    }
}
