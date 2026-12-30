//! How the schema structs are archived inside a compiled dictionary.
//!
//! A compiled dictionary keeps every term once, in one sorted list. The schema
//! structs hold terms by name, so two of their fields are archived
//! differently:
//!
//! - An entry's own term is not archived at all. An entry sits in the slot of
//!   its term, so its position already says which term it is.
//! - A reference to another term (a `see`, a `lemma`, a form) is archived as a
//!   distance: the position of the term it names, minus the position of the
//!   entry that holds it. Related terms tend to be near each other in a
//!   sorted list, so the distances are small numbers that repeat, which
//!   compresses better than names or positions.
//!
//! Neither means anything without the dictionary, so both directions need to
//! be told where they are.
//!
//! Writing: the entries are serialized one slot after another. Each comes
//! with its position ([`AtPosition`]), which the serializer is given before
//! any field of the entry is written ([`Linking::enter`]). Each reference in
//! the entry ([`AsLink`]) then asks the serializer for the distance to the
//! term it names ([`Linking::link`]).
//!
//! Reading: an entry is read through an `EntryHandle`, which knows its
//! position. `EntryHandle::deserialize` hands rkyv a deserializer that
//! wraps the handle ([`LinkTargets`]), and rkyv passes that deserializer to
//! every field as it rebuilds the entry. When it reaches a reference, it
//! calls [`AsLink`]'s `deserialize_with` with the stored distance, which asks
//! the deserializer for the term at that distance ([`Resolving::target`]).
//! The entry's own term is not part of this: the handle sets it afterwards.

use core::{alloc::Layout, error::Error, fmt, ptr::NonNull};

use rkyv::{
    boxed::{ArchivedBox, BoxResolver},
    rancor::{fail, Fallible, Source, Strategy},
    ser::{sharing::SharingState, Allocator, Positional, Sharing, Writer},
    with::{ArchiveWith, DeserializeWith, SerializeWith},
    Archived, Place, SerializeUnsized,
};

use super::entries::EntryHandle;
use crate::{intern::Interning, schema::Entry};

/// A serializer that knows where every term is stored.
pub trait Linking<E = <Self as Fallible>::Error> {
    /// Starts the entry at a position. Links are measured from it until the
    /// next entry starts.
    fn enter(&mut self, position: u32);

    /// The distance from the current entry to a term.
    fn link(&mut self, term: &str) -> Result<i32, E>;
}

/// A deserializer that knows which entry it is reading.
pub trait Resolving<E = <Self as Fallible>::Error> {
    /// The term that a link points to: the one at this distance from the
    /// entry being read.
    fn target(&self, distance: i32) -> Result<&str, E>;
}

// rkyv wraps a serializer or deserializer in a `Strategy` before it passes it
// to the fields. These two impls let the adapters below call through that
// wrapper to the one this crate supplied.
impl<S: Linking<E> + ?Sized, E> Linking<E> for Strategy<S, E> {
    fn enter(&mut self, position: u32) {
        S::enter(self, position);
    }

    fn link(&mut self, term: &str) -> Result<i32, E> {
        S::link(self, term)
    }
}

impl<D: Resolving<E> + ?Sized, E> Resolving<E> for Strategy<D, E> {
    fn target(&self, distance: i32) -> Result<&str, E> {
        D::target(self, distance)
    }
}

#[derive(Debug)]
pub(crate) struct InvalidLink;

impl fmt::Display for InvalidLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a link points outside the dictionary")
    }
}

impl Error for InvalidLink {}

/// The error for a link that points outside the dictionary, for code that
/// reads links without rkyv.
pub(crate) fn invalid_link() -> crate::Error {
    crate::Error::Other(InvalidLink.to_string())
}

/// Archives an entry that comes with its position, as the entry alone.
///
/// The position is only needed while writing: it is handed to the serializer
/// before the entry's fields are, so that every link in the entry is measured
/// from the right place. What is stored is the same as for a plain
/// `&Entry`.
#[derive(Debug)]
pub struct AtPosition;

impl ArchiveWith<(u32, &Entry)> for AtPosition {
    type Archived = ArchivedBox<Archived<Entry>>;
    type Resolver = BoxResolver;

    fn resolve_with(
        (_, entry): &(u32, &Entry),
        resolver: Self::Resolver,
        out: Place<Self::Archived>,
    ) {
        ArchivedBox::resolve_from_ref(*entry, resolver, out);
    }
}

impl<S> SerializeWith<(u32, &Entry), S> for AtPosition
where
    S: Linking + Fallible + ?Sized,
    Entry: SerializeUnsized<S>,
{
    fn serialize_with(
        (position, entry): &(u32, &Entry),
        serializer: &mut S,
    ) -> Result<Self::Resolver, S::Error> {
        serializer.enter(*position);
        ArchivedBox::serialize_from_ref(*entry, serializer)
    }
}

/// Archives the name of a term as its distance from the entry that names it.
#[derive(Debug)]
pub struct AsLink;

impl ArchiveWith<String> for AsLink {
    type Archived = Archived<i32>;
    type Resolver = i32;

    fn resolve_with(_: &String, distance: Self::Resolver, out: Place<Self::Archived>) {
        out.write(Archived::<i32>::from_native(distance));
    }
}

impl<S> SerializeWith<String, S> for AsLink
where
    S: Linking + Fallible + ?Sized,
{
    fn serialize_with(term: &String, serializer: &mut S) -> Result<Self::Resolver, S::Error> {
        serializer.link(term)
    }
}

impl<D> DeserializeWith<Archived<i32>, String, D> for AsLink
where
    D: Resolving + Fallible + ?Sized,
{
    fn deserialize_with(
        distance: &Archived<i32>,
        deserializer: &mut D,
    ) -> Result<String, D::Error> {
        Ok(deserializer.target(distance.to_native())?.to_string())
    }
}

/// The deserializer for an entry: it turns each link's stored distance back
/// into the term the link points to. `EntryHandle::deserialize` creates one
/// around the handle, and rkyv hands it to [`AsLink`] for every link in the
/// entry.
pub(crate) struct LinkTargets<'a>(pub(crate) EntryHandle<'a>);

impl<E: Source> Resolving<E> for LinkTargets<'_> {
    fn target(&self, distance: i32) -> Result<&str, E> {
        match self.0.name_at(distance) {
            Some(term) => Ok(term),
            None => fail!(InvalidLink),
        }
    }
}

/// Adds the positions of a dictionary's terms to a serializer.
pub(crate) struct LinkingAdapter<S, F> {
    serializer: S,
    position_of: F,
    /// The position of the entry being serialized.
    current_entry: i64,
}

impl<S, F> LinkingAdapter<S, F> {
    /// `position_of` returns where a term is stored, if it is.
    pub fn new(serializer: S, position_of: F) -> Self {
        Self {
            serializer,
            position_of,
            current_entry: 0,
        }
    }

    pub fn into_serializer(self) -> S {
        self.serializer
    }
}

impl<S, F, E> Linking<E> for LinkingAdapter<S, F>
where
    F: FnMut(&str) -> Option<u32>,
    E: Source,
{
    fn enter(&mut self, position: u32) {
        self.current_entry = position.into();
    }

    fn link(&mut self, term: &str) -> Result<i32, E> {
        let distance =
            (self.position_of)(term).map(|target| i64::from(target) - self.current_entry);
        match distance.map(i32::try_from) {
            Some(Ok(distance)) => Ok(distance),
            _ => fail!(InvalidLink),
        }
    }
}

unsafe impl<S: Allocator<E>, F, E> Allocator<E> for LinkingAdapter<S, F> {
    unsafe fn push_alloc(&mut self, layout: Layout) -> Result<NonNull<[u8]>, E> {
        unsafe { self.serializer.push_alloc(layout) }
    }

    unsafe fn pop_alloc(&mut self, ptr: NonNull<u8>, layout: Layout) -> Result<(), E> {
        unsafe { self.serializer.pop_alloc(ptr, layout) }
    }
}

impl<S: Positional, F> Positional for LinkingAdapter<S, F> {
    fn pos(&self) -> usize {
        self.serializer.pos()
    }
}

impl<S: Writer<E>, F, E> Writer<E> for LinkingAdapter<S, F> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), E> {
        self.serializer.write(bytes)
    }
}

impl<S: Sharing<E>, F, E> Sharing<E> for LinkingAdapter<S, F> {
    fn start_sharing(&mut self, address: usize) -> SharingState {
        self.serializer.start_sharing(address)
    }

    fn finish_sharing(&mut self, address: usize, pos: usize) -> Result<(), E> {
        self.serializer.finish_sharing(address, pos)
    }
}

impl<S, F, T, E> Interning<T, E> for LinkingAdapter<S, F>
where
    S: Interning<T, E>,
    T: ?Sized,
{
    fn start_interning(&mut self, value: &T) -> SharingState {
        self.serializer.start_interning(value)
    }

    fn finish_interning(&mut self, value: &T, pos: usize) -> Result<(), E> {
        self.serializer.finish_interning(value, pos)
    }
}
