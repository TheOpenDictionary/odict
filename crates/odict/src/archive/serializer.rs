//! The serializer that a dictionary is compiled with.

use core::{alloc::Layout, ptr::NonNull};

use rkyv::{
    rancor::{fail, Source},
    ser::{
        allocator::ArenaHandle, sharing::SharingState, Allocator, Positional, Serializer, Writer,
    },
    util::AlignedVec,
};

use super::{
    intern::{Interner, Interning},
    links::{InvalidLink, Linking},
};

/// An rkyv serializer that also stores repeated strings once ([`Interning`])
/// and knows where every term is stored ([`Linking`]).
pub(super) struct DictionarySerializer<'a, F> {
    inner: Serializer<AlignedVec, ArenaHandle<'a>, ()>,
    interner: Interner<String>,
    position_of: F,
    /// The position of the entry being serialized.
    current_entry: i64,
}

impl<'a, F> DictionarySerializer<'a, F> {
    /// `position_of` returns where a term is stored, if it is.
    pub(super) fn new(arena: ArenaHandle<'a>, position_of: F) -> Self {
        Self {
            inner: Serializer::new(AlignedVec::new(), arena, ()),
            interner: Interner::default(),
            position_of,
            current_entry: 0,
        }
    }

    pub(super) fn into_writer(self) -> AlignedVec {
        self.inner.into_writer()
    }
}

impl<F, E> Linking<E> for DictionarySerializer<'_, F>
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

impl<F, E: Source> Interning<String, E> for DictionarySerializer<'_, F> {
    fn start_interning(&mut self, value: &String) -> SharingState {
        Interning::<String, E>::start_interning(&mut self.interner, value)
    }

    fn finish_interning(&mut self, value: &String, pos: usize) -> Result<(), E> {
        self.interner.finish_interning(value, pos)
    }
}

unsafe impl<F, E: Source> Allocator<E> for DictionarySerializer<'_, F> {
    unsafe fn push_alloc(&mut self, layout: Layout) -> Result<NonNull<[u8]>, E> {
        unsafe { self.inner.push_alloc(layout) }
    }

    unsafe fn pop_alloc(&mut self, ptr: NonNull<u8>, layout: Layout) -> Result<(), E> {
        unsafe { self.inner.pop_alloc(ptr, layout) }
    }
}

impl<F> Positional for DictionarySerializer<'_, F> {
    fn pos(&self) -> usize {
        self.inner.pos()
    }
}

impl<F, E: Source> Writer<E> for DictionarySerializer<'_, F> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), E> {
        self.inner.write(bytes)
    }
}
