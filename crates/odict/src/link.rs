//! How the schema structs are archived inside a compiled dictionary.
//!
//! A compiled dictionary keeps every term once, in one list. The schema structs
//! hold terms by name, so two of their fields are archived differently:
//!
//! - an entry's own term is not archived at all ([`Headword`]), because the
//!   entry's place in the dictionary already says which term it is;
//! - a reference to another term ([`AsLink`]) is archived as the distance to
//!   that term.
//!
//! Neither means anything without the dictionary, so both directions need
//! help. The serializer has to know where each term is ([`Linking`]), and the
//! deserializer has to turn places back into names ([`Resolving`]).

use core::{alloc::Layout, error::Error, fmt, ptr::NonNull};

use rkyv::{
    rancor::{fail, Fallible, Source, Strategy},
    ser::{sharing::SharingState, Allocator, Positional, Sharing, Writer},
    vec::{ArchivedVec, VecResolver},
    with::{ArchiveWith, DeserializeWith, SerializeWith},
    Archive, Archived, Deserialize, Place, Serialize,
};

use indexmap::IndexSet;

use crate::intern::Interning;

/// A serializer that knows where every term is stored.
pub trait Linking<E = <Self as Fallible>::Error> {
    /// Starts the entry for a term. Links are measured from it until the next
    /// entry starts.
    fn enter(&mut self, term: &str) -> Result<(), E>;

    /// The distance from the current entry to a term.
    fn link(&mut self, term: &str) -> Result<i32, E>;
}

/// A deserializer that knows which entry it is reading.
pub trait Resolving<E = <Self as Fallible>::Error> {
    /// The term of the entry being read.
    fn headword(&self) -> Result<&str, E>;

    /// The term at a distance from the entry being read.
    fn term(&self, distance: i32) -> Result<&str, E>;
}

impl<S: Linking<E> + ?Sized, E> Linking<E> for Strategy<S, E> {
    fn enter(&mut self, term: &str) -> Result<(), E> {
        S::enter(self, term)
    }

    fn link(&mut self, term: &str) -> Result<i32, E> {
        S::link(self, term)
    }
}

impl<D: Resolving<E> + ?Sized, E> Resolving<E> for Strategy<D, E> {
    fn headword(&self) -> Result<&str, E> {
        D::headword(self)
    }

    fn term(&self, distance: i32) -> Result<&str, E> {
        D::term(self, distance)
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

/// Leaves an entry's term out of the archive, and tells the serializer that
/// the links that follow start at this entry.
///
/// The term has to be the first field of the entry, because fields are
/// serialized in order.
#[derive(Debug)]
pub struct Headword;

impl ArchiveWith<String> for Headword {
    type Archived = ();
    type Resolver = ();

    fn resolve_with(_: &String, _: Self::Resolver, _: Place<Self::Archived>) {}
}

impl<S> SerializeWith<String, S> for Headword
where
    S: Linking + Fallible + ?Sized,
{
    fn serialize_with(term: &String, serializer: &mut S) -> Result<Self::Resolver, S::Error> {
        serializer.enter(term)
    }
}

impl<D> DeserializeWith<(), String, D> for Headword
where
    D: Resolving + Fallible + ?Sized,
{
    fn deserialize_with(_: &(), deserializer: &mut D) -> Result<String, D::Error> {
        Ok(deserializer.headword()?.to_string())
    }
}

/// Archives the name of a term as its distance from the entry that names it.
///
/// Related terms tend to be near each other in a dictionary, so distances
/// repeat and compress better than positions.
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
        Ok(deserializer.term(distance.to_native())?.to_string())
    }
}

/// Adds the positions of a dictionary's terms to a serializer.
pub(crate) struct LinkingAdapter<S, F> {
    serializer: S,
    position_of: F,
    /// The position of the entry being serialized.
    source: i64,
}

impl<S, F> LinkingAdapter<S, F> {
    /// `position_of` returns where a term is stored, if it is.
    pub fn new(serializer: S, position_of: F) -> Self {
        Self {
            serializer,
            position_of,
            source: 0,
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
    fn enter(&mut self, term: &str) -> Result<(), E> {
        match (self.position_of)(term) {
            Some(position) => self.source = position.into(),
            None => fail!(InvalidLink),
        }
        Ok(())
    }

    fn link(&mut self, term: &str) -> Result<i32, E> {
        let distance = (self.position_of)(term).map(|target| i64::from(target) - self.source);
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

/// Archives an ordered set as a plain list.
///
/// A set is archived with its hash table, which costs space and is only worth
/// it for sets that are searched in compiled dictionaries.
#[derive(Debug)]
pub struct AsList;

impl<T: Archive> ArchiveWith<IndexSet<T>> for AsList {
    type Archived = ArchivedVec<T::Archived>;
    type Resolver = VecResolver;

    fn resolve_with(set: &IndexSet<T>, resolver: Self::Resolver, out: Place<Self::Archived>) {
        ArchivedVec::resolve_from_len(set.len(), resolver, out);
    }
}

impl<T, S> SerializeWith<IndexSet<T>, S> for AsList
where
    T: Serialize<S>,
    S: Fallible + Allocator + Writer + ?Sized,
{
    fn serialize_with(set: &IndexSet<T>, serializer: &mut S) -> Result<Self::Resolver, S::Error> {
        ArchivedVec::serialize_from_iter::<T, _, _>(set.iter(), serializer)
    }
}

impl<T, D> DeserializeWith<ArchivedVec<T::Archived>, IndexSet<T>, D> for AsList
where
    T: Archive + core::hash::Hash + Eq,
    T::Archived: Deserialize<T, D>,
    D: Fallible + ?Sized,
{
    fn deserialize_with(
        list: &ArchivedVec<T::Archived>,
        deserializer: &mut D,
    ) -> Result<IndexSet<T>, D::Error> {
        list.iter()
            .map(|item| item.deserialize(deserializer))
            .collect()
    }
}
