//! What a texture (`.dds`) says about its own first sizes.
//!
//! The game keeps the stored lengths of a texture's first four sizes in its header, where the format has room to spare, and
//! believes them: lengths that aren't the file's turn it to noise. Image tools put their name there (GIMP), and some
//! programs that take a texture out of the packs unpack it but leave the packed lengths. Without lengths (all 0) the
//! game goes by the picture's size.

use std::io::Read as _;
use std::path::Path;

use stroma_game_api::{io, Result};

/// Where the four lengths are.
const LENGTHS: std::ops::Range<usize> = 32..48;
/// What GIMP writes there.
const MARK: &[u8] = b"GIMP-DDS";
const HEADER: usize = 128;
/// The header of newer formats, after the first.
const NEWER: usize = 20;

/// Whether the texture at `path` has lengths in its header that aren't its own.
///
/// # Errors
/// It can't be read.
pub(crate) fn is_mistaken(path: &Path) -> Result<bool> {
    let file = std::fs::File::open(path).map_err(io("open", path))?;
    let len = file.metadata().map_err(io("read", path))?.len();
    let mut header = Vec::new();
    file.take((HEADER + NEWER) as u64).read_to_end(&mut header).map_err(io("read", path))?;
    Ok(header.starts_with(b"DDS ") && header.len() >= HEADER && is_wrong(&header, len))
}

/// The texture without them.
pub(crate) fn without_lengths(mut texture: Vec<u8>) -> Vec<u8> {
    if let Some(lengths) = texture.get_mut(LENGTHS) {
        lengths.fill(0);
    }
    texture
}

fn is_wrong(header: &[u8], len: u64) -> bool {
    let said = &header[LENGTHS];
    if said.iter().all(|&b| b == 0) {
        return false;
    }
    let word = |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
    let Some(sizes) = sizes(header, word) else { return said.starts_with(MARK) };
    let is_same = (0..4).all(|n| u64::from(word(LENGTHS.start + n * 4)) == sizes.get(n).copied().unwrap_or_default());
    // (one as the packs have it, its first sizes still packed, is shorter: its lengths are right)
    let start = if &header[84..88] == b"DX10" { HEADER + NEWER } else { HEADER };
    !is_same && (len >= start as u64 + sizes.iter().sum::<u64>() || said.starts_with(MARK))
}

/// The length of each of the picture's sizes, unpacked; None for a format that isn't known here.
fn sizes(header: &[u8], word: impl Fn(usize) -> u32) -> Option<Vec<u64>> {
    let (height, width, depth, count) = (word(12), word(16), word(24), word(28));
    let block = match &header[84..88] {
        b"DXT1" | b"ATI1" | b"BC4U" | b"BC4S" => 8,
        b"DXT2" | b"DXT3" | b"DXT4" | b"DXT5" | b"ATI2" | b"BC5U" | b"BC5S" => 16,
        // (of the numbers in the newer header: BC1 and BC4; BC2, BC3, BC5, BC6 and BC7)
        b"DX10" if header.len() >= HEADER + NEWER => match word(HEADER) {
            70..=72 | 79..=81 => 8,
            73..=78 | 82..=84 | 94..=99 => 16,
            _ => return None,
        },
        _ => return None,
    };
    // (a volume or several pictures in one: not looked at)
    let several =
        depth > 1 || word(112) != 0 || header.len() >= HEADER + NEWER && &header[84..88] == b"DX10" && word(140) > 1;
    let blocks = |side: u32, n: u32| u64::from((side >> n).max(1).div_ceil(4));
    (!several && count <= 16).then(|| (0..count.max(1)).map(|n| blocks(width, n) * blocks(height, n) * block).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DXT1 picture of 16 x 8 with three sizes: 64, 16 and 8 bytes.
    fn texture(lengths: [u32; 4], len: usize) -> Vec<u8> {
        let mut all = vec![0; HEADER + len];
        all[..4].copy_from_slice(b"DDS ");
        for (at, value) in [(12, 8_u32), (16, 16), (28, 3)] {
            all[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        all[84..88].copy_from_slice(b"DXT1");
        all[LENGTHS].copy_from_slice(&lengths.map(u32::to_le_bytes).concat());
        all
    }

    #[test]
    fn only_lengths_that_arent_the_files_are_mistaken() {
        let tmp = tempfile::tempdir().unwrap();
        let mistaken = |bytes: &[u8]| {
            let path = tmp.path().join("a.dds");
            std::fs::write(&path, bytes).unwrap();
            is_mistaken(&path).unwrap()
        };
        assert!(!mistaken(&texture([0; 4], 88)), "it says none");
        assert!(!mistaken(&texture([64, 16, 8, 0], 88)), "they are right");
        assert!(mistaken(&texture([40, 16, 8, 0], 88)), "unpacked, with the packed lengths");
        assert!(!mistaken(&texture([40, 16, 8, 0], 64)), "still packed");
        let mut gimp = texture([0; 4], 88);
        gimp[LENGTHS].copy_from_slice(b"GIMP-DDS version");
        assert!(mistaken(&gimp));
        assert!(mistaken(&gimp[..150]), "whatever its length");
        assert!(!mistaken(&without_lengths(gimp)));
        assert!(!mistaken(b"DDS 1"), "none at all");
        let mut unknown = texture([1; 4], 88);
        unknown[84..88].copy_from_slice(&[0; 4]);
        assert!(!mistaken(&unknown), "a format it doesn't know");
    }
}
