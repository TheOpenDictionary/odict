//! Stores references between terms as positions instead of names.
//!
//! [`EntryRef`](crate::schema::EntryRef) holds the name of a term. With
//! [`AsLink`] it is archived as the position of that term in the compiled
//! dictionary: its entry's place among the entries or, for a term without an
//! entry, its place among the stubs that follow them.
//!
//! A position means nothing without the dictionary it belongs to, so both
//! directions need help. The serializer has to know where each term is
//! ([`Linking`]), and the deserializer has to turn a position back into a name
//! ([`Resolving`]).

use core::{alloc::Layout, error::Error, fmt, ptr::NonNull};

use rkyv::{
    rancor::{fail, Fallible, Source, Strategy},
    ser::{sharing::SharingState, Allocator, Positional, Sharing, Writer},
    with::{ArchiveWith, DeserializeWith, SerializeWith},
    Archived, Place,
};

use crate::intern::Interning;

/// A serializer that knows where every term is stored.
pub trait Linking<E = <Self as Fallible>::Error> {
    /// The position of a term.
    fn link(&mut self, term: &str) -> Result<u32, E>;
}

/// A deserializer that knows which term is stored at a position.
pub trait Resolving<E = <Self as Fallible>::Error> {
    /// The term at a position.
    fn term(&self, link: u32) -> Result<&str, E>;
}

impl<S: Linking<E> + ?Sized, E> Linking<E> for Strategy<S, E> {
    fn link(&mut self, term: &str) -> Result<u32, E> {
        S::link(self, term)
    }
}

impl<D: Resolving<E> + ?Sized, E> Resolving<E> for Strategy<D, E> {
    fn term(&self, link: u32) -> Result<&str, E> {
        D::term(self, link)
    }
}

#[derive(Debug)]
pub(crate) struct UnknownTerm;

impl fmt::Display for UnknownTerm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a reference names a term that the dictionary doesn't store"
        )
    }
}

impl Error for UnknownTerm {}

/// Archives the name of a term as its position in the dictionary.
#[derive(Debug)]
pub struct AsLink;

impl ArchiveWith<String> for AsLink {
    type Archived = Archived<u32>;
    type Resolver = u32;

    fn resolve_with(_: &String, link: Self::Resolver, out: Place<Self::Archived>) {
        out.write(Archived::<u32>::from_native(link));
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

impl<D> DeserializeWith<Archived<u32>, String, D> for AsLink
where
    D: Resolving + Fallible + ?Sized,
{
    fn deserialize_with(link: &Archived<u32>, deserializer: &mut D) -> Result<String, D::Error> {
        Ok(deserializer.term(link.to_native())?.to_string())
    }
}

/// Adds the positions of a dictionary's terms to a serializer.
pub(crate) struct LinkingAdapter<S, F> {
    serializer: S,
    position_of: F,
}

impl<S, F> LinkingAdapter<S, F> {
    /// `position_of` returns where a term is stored, if it is.
    pub fn new(serializer: S, position_of: F) -> Self {
        Self {
            serializer,
            position_of,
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
    fn link(&mut self, term: &str) -> Result<u32, E> {
        match (self.position_of)(term) {
            Some(position) => Ok(position),
            None => fail!(UnknownTerm),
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
