/// Appends a length as LEB128: seven bits per byte, lowest first, with the
/// top bit set on every byte but the last. A length under 128 takes one byte.
pub(super) fn write_length(mut length: usize, lengths: &mut Vec<u8>) {
    while length >= 0x80 {
        lengths.push(length as u8 | 0x80);
        length >>= 7;
    }
    lengths.push(length as u8);
}

/// Reads one length that [`write_length`] wrote, and returns it with the
/// bytes that follow it.
pub(super) fn read_length(lengths: &[u8]) -> Option<(usize, &[u8])> {
    let mut length = 0;
    let mut shift = 0;
    let mut rest = lengths;
    loop {
        let (byte, after) = rest.split_first()?;
        rest = after;
        length |= usize::from(byte & 0x7f).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            return Some((length, rest));
        }
        shift += 7;
    }
}
