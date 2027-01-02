/// The first bytes of a term, followed by zeros if it is shorter.
///
/// Two prefixes are in the same order as their terms, or are equal. So
/// comparing prefixes settles which of two terms comes first, unless the
/// prefixes are equal.
pub(super) type Prefix = [u8; 8];

pub(super) fn prefix_of(term: &[u8]) -> Prefix {
    let mut prefix = Prefix::default();
    let shared = term.len().min(prefix.len());
    prefix[..shared].copy_from_slice(&term[..shared]);
    prefix
}
