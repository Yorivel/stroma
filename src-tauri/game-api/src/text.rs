//! The text files that games and mods bring, in the encodings there are.

/// The text in `bytes`: UTF-8, UTF-16 with its mark, or an old editor's, where every byte is a letter.
#[must_use]
pub fn text_of(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
            String::from_utf16_lossy(&units)
        }
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => std::str::from_utf8(bytes)
            .map_or_else(|_| bytes.iter().map(|&byte| char::from(byte)).collect(), str::to_owned),
    }
}

/// Whether two lines of settings (`name = value`) give the same value: letters' case, spaces, ways to write a number, and a note after the value aside.
#[must_use]
pub fn same_value(one: &str, other: &str) -> bool {
    let value = |line: &str| {
        let value = line.split_once('=').map_or("", |(_, value)| value);
        let note = [" #", " ;", " //", "\t#", "\t;", "\t//"].iter().filter_map(|sign| value.find(sign)).min();
        value[..note.unwrap_or(value.len())].trim().to_lowercase()
    };
    let (one, other) = (value(one), value(other));
    one == other
        || one.parse::<f64>().ok().zip(other.parse::<f64>().ok()).is_some_and(|(a, b)| a.to_bits() == b.to_bits())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_value_can_be_written_in_ways() {
        assert!(same_value("a = 1.0", "A=1 ; as before") && same_value("a=TRUE", "a=true"));
        assert!(!same_value("a=1", "a=2") && !same_value("a=x;y", "a=x"));
    }

    #[test]
    fn a_text_is_read_in_the_encodings_there_are() {
        let utf16: Vec<u8> =
            [0xFF, 0xFE].into_iter().chain("a\u{e9}".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        for bytes in [&utf16[..], "a\u{e9}".as_bytes(), b"\xEF\xBB\xBFa\xC3\xA9", b"a\xE9"] {
            assert_eq!(text_of(bytes), "a\u{e9}");
        }
    }
}
