//! Stores references between terms as positions instead of names.
//!
//! [`EntryRef`](crate::schema::EntryRef) holds the name of a term. With
//! [`AsLink`] it is archived as a [`Link`]: the distance to that term's entry
//! or, for a term without an entry, its name.
//!
//! A distance means nothing without the dictionary it belongs to, so both
//! directions need help. The serializer has to know where each entry is
//! ([`Linking`]), and the deserializer has to turn a distance back into a name
//! ([`Resolving`]).

use core::{alloc::Layout, error::Error, fmt, ptr::NonNull};

use rkyv::{
    rancor::{fail, Fallible, Source, Strategy},
    ser::{sharing::SharingState, Allocator, Positional, Sharing, Writer},
    string::{ArchivedString, StringResolver},
    vec::{ArchivedVec, VecResolver},
    with::{ArchiveWith, DeserializeWith, SerializeWith},
    Archive, Deserialize, Place, Serialize,
};

use indexmap::IndexSet;

use crate::intern::{Intern, Interning};

/// A serializer that knows where every term is stored.
pub trait Linking<E = <Self as Fallible>::Error> {
    /// Starts the entry for a term. Links are measured from it until the next
    /// entry starts.
    fn enter(&mut self, term: &str) -> Result<(), E>;

    /// The distance from the current entry to the entry for a term, or `None`
    /// if the term has no entry.
    fn link(&mut self, term: &str) -> Result<Option<i32>, E>;
}

/// A deserializer that knows which term a link leads to.
pub trait Resolving<E = <Self as Fallible>::Error> {
    /// The term of the entry at a distance from the entry being read.
    fn term(&self, distance: i32) -> Result<&str, E>;
}

impl<S: Linking<E> + ?Sized, E> Linking<E> for Strategy<S, E> {
    fn enter(&mut self, term: &str) -> Result<(), E> {
        S::enter(self, term)
    }

    fn link(&mut self, term: &str) -> Result<Option<i32>, E> {
        S::link(self, term)
    }
}

impl<D: Resolving<E> + ?Sized, E> Resolving<E> for Strategy<D, E> {
    fn term(&self, link: i32) -> Result<&str, E> {
        D::term(self, link)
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

/// Archives an entry's term as usual, and tells the serializer that the links
/// that follow start at this entry.
///
/// The term has to be the first field of the entry, because fields are
/// serialized in order.
#[derive(Debug)]
pub struct Headword;

impl ArchiveWith<String> for Headword {
    type Archived = ArchivedString;
    type Resolver = StringResolver;

    fn resolve_with(term: &String, resolver: Self::Resolver, out: Place<Self::Archived>) {
        ArchivedString::resolve_from_str(term, resolver, out);
    }
}

impl<S> SerializeWith<String, S> for Headword
where
    S: Linking + Writer + Fallible + ?Sized,
    S::Error: Source,
{
    fn serialize_with(term: &String, serializer: &mut S) -> Result<Self::Resolver, S::Error> {
        serializer.enter(term)?;
        ArchivedString::serialize_from_str(term, serializer)
    }
}

impl<D: Fallible + ?Sized> DeserializeWith<ArchivedString, String, D> for Headword {
    fn deserialize_with(term: &ArchivedString, _: &mut D) -> Result<String, D::Error> {
        Ok(term.as_str().to_string())
    }
}

/// How a reference to a term is stored.
#[derive(Clone, Debug, PartialEq, Eq, rkyv::Archive, rkyv::Serialize)]
#[rkyv(derive(Debug, PartialEq, Eq))]
pub enum Link {
    /// The term has an entry, this many entries after the one that refers to
    /// it. Related terms tend to be near each other in a dictionary, so
    /// distances repeat and compress better than positions.
    Entry(i32),
    /// The term has no entry, so only its name is stored.
    Stub(#[rkyv(with = Intern)] String),
}

/// Archives the name of a term as a [`Link`].
#[derive(Debug)]
pub struct AsLink;

impl ArchiveWith<String> for AsLink {
    type Archived = ArchivedLink;
    type Resolver = (Link, LinkResolver);

    fn resolve_with(_: &String, (link, resolver): Self::Resolver, out: Place<Self::Archived>) {
        link.resolve(resolver, out);
    }
}

impl<S> SerializeWith<String, S> for AsLink
where
    S: Linking + Interning<String> + Writer + Fallible + ?Sized,
    S::Error: Source,
{
    fn serialize_with(term: &String, serializer: &mut S) -> Result<Self::Resolver, S::Error> {
        let link = match serializer.link(term)? {
            Some(distance) => Link::Entry(distance),
            None => Link::Stub(term.clone()),
        };
        let resolver = link.serialize(serializer)?;
        Ok((link, resolver))
    }
}

impl<D> DeserializeWith<ArchivedLink, String, D> for AsLink
where
    D: Resolving + Fallible + ?Sized,
{
    fn deserialize_with(link: &ArchivedLink, deserializer: &mut D) -> Result<String, D::Error> {
        Ok(match link {
            ArchivedLink::Entry(distance) => deserializer.term(distance.to_native())?.to_string(),
            ArchivedLink::Stub(term) => term.as_str().to_string(),
        })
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

    fn link(&mut self, term: &str) -> Result<Option<i32>, E> {
        let Some(target) = (self.position_of)(term) else {
            return Ok(None);
        };
        match i32::try_from(i64::from(target) - self.source) {
            Ok(distance) => Ok(Some(distance)),
            Err(_) => fail!(InvalidLink),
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
