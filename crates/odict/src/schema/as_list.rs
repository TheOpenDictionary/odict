use indexmap::IndexSet;
use rkyv::{
    rancor::Fallible,
    ser::{Allocator, Writer},
    vec::{ArchivedVec, VecResolver},
    with::{ArchiveWith, DeserializeWith, SerializeWith},
    Archive, Deserialize, Place, Serialize,
};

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
