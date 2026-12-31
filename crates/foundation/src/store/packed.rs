//! Text kept compressed in a column: the replies held for later, which are long, repeat
//! themselves and are only ever read whole (#2137).

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

pub fn pack(text: &str) -> Vec<u8> {
    let mut out = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing into memory has no way to fail.
    let _ = out.write_all(text.as_bytes());
    out.finish().unwrap_or_default()
}

/// None for what is not a packed text. All of it is a cache, so a damaged one reads as
/// not there.
pub fn unpack(bytes: &[u8]) -> Option<String> {
    let mut out = String::new();
    ZlibDecoder::new(bytes).read_to_string(&mut out).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_comes_back_as_it_was_and_damage_reads_as_nothing() {
        for text in ["", "{}", "[\"æ \u{1F3AC}\"]", &"{\"a\":1}".repeat(5_000)] {
            assert_eq!(unpack(&pack(text)).as_deref(), Some(text));
        }
        assert!(pack(&"{\"a\":1}".repeat(5_000)).len() < 1_000);
        assert_eq!(unpack(b"{}"), None);
        let whole = pack("something longer than nothing");
        assert_eq!(unpack(&whole[..whole.len() / 2]), None);
    }
}
