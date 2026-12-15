//! What Stroma makes from the mods' files before the game starts, so that each reaches the game the way its own
//! files do:
//!
//! - **Texts** in the packs' form: a byte order mark, CRLF line ends, no `<?xml ...?>` declaration (the game reads its
//!   own XML, CSS and HTML so, and other forms wrongly or not at all).
//! - **The texture tables** (`meta\0.pathc`, and each DLC's): they give every packed texture's header and first sizes,
//!   which the game then believes over the file itself, so a mod's texture of another size or format turns to noise.
//!   Without its row in the table, the game reads a texture's own header. The row of each texture a mod replaces is
//!   left out.
//! - **Textures saved by GIMP** put its name where the game reads the first sizes: cleared.

use std::collections::HashSet;
use std::path::Path;

use stroma_game_api::{io, Error, Made, ModFile, Result};

use crate::place::{self, Place};

/// The base game's texture table.
const TABLE: &str = r"meta\0.pathc";
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// Makes them for `files` (the mods' files as they win their paths) over the game in `game`.
///
/// # Errors
/// A file that can't be read, or a texture table laid out in a way this version doesn't know.
pub fn make(game: &Path, files: &[ModFile]) -> Result<Vec<Made>> {
    let mut made = Vec::new();
    let mut textures = HashSet::new();
    for file in files.iter().filter(|f| place::of(f.path) == Place::Packed) {
        let extension = file.path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
        let read = || std::fs::read(file.source).map_err(io("read", file.source));
        let xml = extension.ends_with("xml"); // (`.xml`, `.pac_xml`, `.app_xml` ...)
        let content = if extension == "dds" {
            textures.insert(texture_key(file.path));
            if made_by_gimp(file.source)? {
                Some(without_gimp(read()?))
            } else {
                None
            }
        } else if xml || ["css", "html", "thtml"].contains(&extension.as_str()) {
            packs_form(&read()?, xml)
        } else {
            None
        };
        made.extend(content.map(|content| Made { path: file.path.to_owned(), content, from: Vec::new() }));
    }
    if textures.is_empty() {
        return Ok(made);
    }
    for table in tables(game)? {
        // (a mod may bring a table of its own)
        let own = files.iter().find(|f| f.path.eq_ignore_ascii_case(&table));
        let source = own.map_or_else(|| game.join(&table), |f| f.source.to_path_buf());
        let bytes = std::fs::read(&source).map_err(io("read", &source))?;
        let Some(content) = without_rows(&bytes, &textures) else {
            let reason =
                "its layout isn't the one this version of Stroma knows (a game update?), so the mods' textures \
                          can't be prepared";
            return Err(Error::Refused { what: "Game file", name: table, reason: reason.into() });
        };
        if content != bytes {
            let from = if own.is_some() { Vec::new() } else { vec![table.clone()] };
            made.push(Made { path: table, content, from });
        }
    }
    Ok(made)
}

/// `text` in the packs' form; None when it is already.
fn packs_form(text: &[u8], xml: bool) -> Option<Vec<u8>> {
    if text.starts_with(b"\xFF\xFE") || text.starts_with(b"\xFE\xFF") {
        return None; // (UTF-16: not a text of the game's kind, left as it is)
    }
    let mut body = text.strip_prefix(BOM).unwrap_or(text);
    if xml && body.trim_ascii_start().starts_with(b"<?xml") {
        if let Some(end) = memchr::memmem::find(body, b"?>") {
            body = body[end + 2..].trim_ascii_start();
        }
    }
    let mut out = Vec::with_capacity(body.len() + body.len() / 32 + BOM.len());
    out.extend_from_slice(BOM);
    let mut before = 0;
    for &byte in body {
        if byte == b'\n' && before != b'\r' {
            out.push(b'\r');
        }
        out.push(byte);
        before = byte;
    }
    (out != text).then_some(out)
}

/// Whether the texture at `path` carries GIMP's name in its header.
fn made_by_gimp(path: &Path) -> Result<bool> {
    use std::io::Read as _;
    let mut header = [0; 40];
    match std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut header)) {
        Ok(()) => Ok(header.starts_with(b"DDS ") && header.ends_with(b"GIMP-DDS")),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(io("read", path)(e)),
    }
}

/// The texture with the 16 bytes the game takes for its first sizes cleared.
fn without_gimp(mut texture: Vec<u8>) -> Vec<u8> {
    if let Some(sizes) = texture.get_mut(32..48) {
        sizes.fill(0);
    }
    texture
}

/// The texture tables the game has: its own and each DLC's.
fn tables(game: &Path) -> Result<Vec<String>> {
    let dlcs = stroma_game_api::subfolders(&game.join("dlc"))?;
    let dlcs = dlcs.into_iter().map(|dlc| format!(r"dlc\{dlc}\{TABLE}"));
    Ok(std::iter::once(TABLE.to_owned()).chain(dlcs).filter(|t| game.join(t).is_file()).collect())
}

/// The table without the rows of `textures` (their [`texture_key`]s); None when it isn't laid out as known:
///
/// ```text
/// u32 x 7   0, 0, a header's size, headers, rows, shared keys, bytes of their names
/// headers   the textures' DDS headers, each kind once
/// keys      u32 per row, sorted
/// rows      20 bytes each: header number, 0xFFFF or a range of the shared keys, four sizes
/// shared    24 bytes each, then their names: textures whose keys are equal (16 in the whole game)
/// ```
///
/// Nothing in it names a row by its number, so leaving one out moves nothing else. A shared key's row stays: another
/// texture needs it.
fn without_rows(table: &[u8], textures: &HashSet<u32>) -> Option<Vec<u8>> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(table.get(at..at + 4)?.try_into().ok()?));
    let field = |i: usize| u32_at(i * 4).map(|v| v as usize);
    let (header, headers, rows, shared, names) = (field(2)?, field(3)?, field(4)?, field(5)?, field(6)?);
    let keys_at = header.checked_mul(headers)?.checked_add(28)?;
    let rows_at = keys_at.checked_add(rows.checked_mul(4)?)?;
    let rest_at = rows_at.checked_add(rows.checked_mul(20)?)?;
    let end = rest_at.checked_add(shared.checked_mul(24)?)?.checked_add(names)?;
    if header != 148 || end != table.len() || !table[28..keys_at].chunks(header).all(|h| h.starts_with(b"DDS ")) {
        return None;
    }
    let stays: Vec<bool> = (0..rows)
        .map(|i| {
            let row = rows_at + i * 20;
            let shared = table[row + 2..row + 4] != [0xFF, 0xFF];
            Some(shared || !textures.contains(&u32_at(keys_at + i * 4)?))
        })
        .collect::<Option<_>>()?;
    let mut out = table[..keys_at].to_vec();
    let left = u32::try_from(stays.iter().filter(|&&s| s).count()).ok()?;
    out[16..20].copy_from_slice(&left.to_le_bytes());
    for (part, size) in [(&table[keys_at..rows_at], 4), (&table[rows_at..rest_at], 20)] {
        for (row, _) in part.chunks(size).zip(&stays).filter(|(_, stays)| **stays) {
            out.extend_from_slice(row);
        }
    }
    out.extend_from_slice(&table[rest_at..]);
    Some(out)
}

/// A texture's key in the tables: the hash of its game path, lower case, `/` in front and between its parts (checked
/// against every texture in the packs 0000, 0009 and 0012).
fn texture_key(path: &str) -> u32 {
    let path = format!("/{}", path.replace('\\', "/").to_ascii_lowercase());
    hash(path.as_bytes(), 0x000C_5EDE)
}

/// Bob Jenkins' `hashlittle` (lookup3, public domain), which the game's files use for names.
#[allow(clippy::many_single_char_names)] // (as lookup3 names them)
fn hash(bytes: &[u8], seed: u32) -> u32 {
    let start = 0xDEAD_BEEF_u32.wrapping_add(u32::try_from(bytes.len()).unwrap_or(u32::MAX)).wrapping_add(seed);
    let (mut a, mut b, mut c) = (start, start, start);
    // (the `i`th word of 12 bytes, what is missing at the end zero)
    let word = |part: &[u8], i: usize| {
        (0..4).fold(0, |all, k| all | u32::from(part.get(i * 4 + k).copied().unwrap_or(0)) << (8 * k))
    };
    let mut rest = bytes;
    while rest.len() > 12 {
        let (part, after) = rest.split_at(12);
        a = a.wrapping_add(word(part, 0));
        b = b.wrapping_add(word(part, 1));
        c = c.wrapping_add(word(part, 2));
        for rotate in [[4, 6, 8], [16, 19, 4]] {
            a = a.wrapping_sub(c) ^ c.rotate_left(rotate[0]);
            c = c.wrapping_add(b);
            b = b.wrapping_sub(a) ^ a.rotate_left(rotate[1]);
            a = a.wrapping_add(c);
            c = c.wrapping_sub(b) ^ b.rotate_left(rotate[2]);
            b = b.wrapping_add(a);
        }
        rest = after;
    }
    if rest.is_empty() {
        return c;
    }
    a = a.wrapping_add(word(rest, 0));
    b = b.wrapping_add(word(rest, 1));
    c = c.wrapping_add(word(rest, 2));
    c = (c ^ b).wrapping_sub(b.rotate_left(14));
    a = (a ^ c).wrapping_sub(c.rotate_left(11));
    b = (b ^ a).wrapping_sub(a.rotate_left(25));
    c = (c ^ b).wrapping_sub(b.rotate_left(16));
    a = (a ^ c).wrapping_sub(c.rotate_left(4));
    b = (b ^ a).wrapping_sub(a.rotate_left(14));
    (c ^ b).wrapping_sub(b.rotate_left(24))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table with a row per path, the rows in `shared` marked as sharing their key.
    fn table(paths: &[&str], shared: &[&str]) -> Vec<u8> {
        let mut rows: Vec<(u32, [u8; 20])> = paths
            .iter()
            .map(|p| {
                let mut row = [7; 20];
                row[2..4].copy_from_slice(if shared.contains(p) { &[0, 2] } else { &[0xFF, 0xFF] });
                (texture_key(p), row)
            })
            .collect();
        rows.sort_unstable();
        let mut out = Vec::new();
        for value in [0, 0, 148, 1, u32::try_from(rows.len()).unwrap(), 1, 6] {
            out.extend(value.to_le_bytes());
        }
        out.extend(b"DDS ");
        out.extend([1; 144]);
        out.extend(rows.iter().flat_map(|(key, _)| key.to_le_bytes()));
        out.extend(rows.iter().flat_map(|(_, row)| row));
        out.extend([2; 24]);
        out.extend(b"/a.dds");
        out
    }

    #[test]
    fn names_hash_as_the_game_does() {
        // (lookup3's own examples)
        assert_eq!(hash(b"", 0), 0xDEAD_BEEF);
        assert_eq!(hash(b"Four score and seven years ago", 0), 0x1777_0551);
        assert_eq!(hash(b"Four score and seven years ago", 1), 0xCD62_8161);
    }

    #[test]
    fn a_replaced_textures_row_is_left_out() {
        let textures: HashSet<u32> = ["ui\\A.dds", "ui\\shared.dds", "ui\\new.dds"].map(texture_key).into();
        let before = table(&["ui/a.dds", "ui/b.dds", "ui/shared.dds"], &["ui/shared.dds"]);
        let after = without_rows(&before, &textures).expect("(laid out as known)");
        assert_eq!(after, table(&["ui/b.dds", "ui/shared.dds"], &["ui/shared.dds"]));
        assert_eq!(without_rows(&after, &textures), Some(after.clone()), "nothing left to do");
        assert_eq!(without_rows(&before[1..], &textures), None);
        assert_eq!(without_rows(b"", &textures), None);
    }

    #[test]
    fn a_text_gets_the_packs_form() {
        let form = |text: &str, xml| packs_form(text.as_bytes(), xml).map(|t| String::from_utf8(t).unwrap());
        assert_eq!(
            form("<?xml version=\"1.0\"?>\n<a>\r\n</a>\n", true).as_deref(),
            Some("\u{feff}<a>\r\n</a>\r\n"),
            "its declaration dropped"
        );
        assert_eq!(form("\u{feff}a {}\r\n", false), None, "already so");
        assert_eq!(form("a {}", false).as_deref(), Some("\u{feff}a {}"));
        assert_eq!(packs_form(b"\xFF\xFEa\0", true), None);
    }

    #[test]
    fn what_a_mod_list_needs_is_made() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, mods) = (tmp.path().join("game"), tmp.path().join("mod"));
        let put = |path: &Path, content: &[u8]| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        };
        put(&game.join(TABLE), &table(&["ui/a.dds", "ui/b.dds"], &[]));
        put(&game.join(r"dlc\dlc_01\meta\0.pathc"), &table(&["ui/c.dds"], &[]));
        put(&mods.join("a.dds"), &[b"DDS ".as_slice(), &[1; 28], b"GIMP-DDS", &[1; 100]].concat());
        put(&mods.join("x.css"), b"a {}\n");
        put(&mods.join("x.bin"), b"a\n");
        let sources = ["a.dds", "x.css", "x.bin"].map(|f| mods.join(f));
        let paths = [r"ui\A.dds", r"ui\x.css", r"ui\x.bin"];
        let mut files: Vec<ModFile> =
            paths.iter().zip(&sources).map(|(path, source)| ModFile { path, source }).collect();
        files.push(ModFile { path: "readme.txt", source: &sources[1] }); // (nothing to the game)

        let made = make(&game, &files).unwrap();
        let paths: Vec<&str> = made.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths, [r"ui\A.dds", r"ui\x.css", TABLE], "the DLC's table needs no change");
        assert_eq!(made[0].content, [b"DDS ".as_slice(), &[1; 28], &[0; 16], &[1; 92]].concat());
        assert_eq!(made[2].content, table(&["ui/b.dds"], &[]));
        assert_eq!(made[2].from, [TABLE]);
        assert!(make(&game, &files[1..2]).unwrap().iter().all(|m| m.path != TABLE), "no textures, no table");

        put(&game.join(TABLE), b"another layout");
        assert!(make(&game, &files).unwrap_err().to_string().contains("layout"));
    }

    /// On the game itself: `STROMA_GAME_EXE` names its exe. Run after each game update (`--ignored`).
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_games_tables_are_known() {
        let exe = std::env::var("STROMA_GAME_EXE").expect("STROMA_GAME_EXE names the game's exe");
        let game = Path::new(&exe).ancestors().nth(2).expect("(in bin64)");
        let textures = HashSet::from([texture_key(r"character\texture\phm_00_nude_00_0001.dds")]);
        for (table, rows) in tables(game).expect("(read)").into_iter().zip([1, 0]) {
            let bytes = std::fs::read(game.join(&table)).expect("(read)");
            assert_eq!(without_rows(&bytes, &HashSet::new()).as_deref(), Some(&bytes[..]), "{table} is as known");
            let changed = without_rows(&bytes, &textures).expect("known");
            assert_eq!(bytes.len() - changed.len(), rows * 24, "{table}");
        }
    }
}
