//! What a save remembers of the game's plugins ([`stroma_game_api::PluginSaves`]): those that were loaded as it was
//! written. The game drops what a missing one brought into the world, and a save written after that has lost it, so the
//! Saves view says which are off or gone before one is loaded.
//!
//! Only a save's first part is read: its header, past the picture, and the start of its packed data, where the list is.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;
use stroma_game_api::PluginSaves;

use crate::files::same_name;
use crate::plugin_files::Plugin;

/// A plugin that a save was written with and the game wouldn't load now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Needed {
    pub name: String,
    /// It is there, but off.
    pub off: bool,
    /// The mod that is off and has it.
    pub of_mod: Option<String>,
}

/// Those of `plugins` (a save's, [`read`]) that aren't loaded with `now`, the profile's; `mod_with` finds the mod that
/// is off and has one.
pub fn needed(plugins: &[String], now: &[Plugin], mut mod_with: impl FnMut(&str) -> Option<String>) -> Vec<Needed> {
    let find = |name: &str| now.iter().find(|p| same_name(&p.found.name, name));
    let missing = plugins.iter().filter(|name| !find(name).is_some_and(|p| p.enabled || p.fixed));
    missing
        .map(|name| {
            let off = find(name).is_some();
            Needed { name: name.clone(), off, of_mod: if off { None } else { mod_with(name) } }
        })
        .collect()
}

/// The plugins that the save `file` was written with, the full ones first.
///
/// # Errors
/// It can't be read, or isn't a save in the form `kind`.
pub fn read(kind: PluginSaves, file: &Path) -> std::io::Result<Vec<String>> {
    match kind {
        PluginSaves::Skyrim => skyrim(&mut std::fs::File::open(file)?),
    }
}

fn damaged() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, "it isn't a save that Stroma can read")
}

/// Bytes read one after another; none left is an error.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> std::io::Result<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(count).ok_or_else(damaged)?;
        self.0 = rest;
        Ok(head)
    }

    fn u16(&mut self) -> std::io::Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().map_err(|_| damaged())?))
    }

    fn u32(&mut self) -> std::io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| damaged())?))
    }

    /// A text after its length.
    fn text(&mut self) -> std::io::Result<&'a [u8]> {
        let length = self.u16()?;
        self.take(length.into())
    }

    fn texts(&mut self, count: usize) -> std::io::Result<Vec<String>> {
        (0..count).map(|_| self.text().map(crate::plugin_files::text)).collect()
    }
}

/// A save of Skyrim Special Edition, as it writes them unless told otherwise in its INI (version 12, packed with LZ4).
fn skyrim(file: &mut (impl Read + Seek)) -> std::io::Result<Vec<String>> {
    const MAGIC: &[u8] = b"TESV_SAVEGAME";
    const VERSION: u32 = 12;
    const LZ4: u16 = 2;
    /// The first form of its data that lists the light plugins too.
    const WITH_LIGHT: u8 = 78;
    /// (no header comes near it, nor the list: 4,350 names of 60 letters)
    const MOST_HEADER: u32 = 64 << 10;
    const MOST_LIST: usize = 512 << 10;

    let mut start = [0u8; 17];
    file.read_exact(&mut start).map_err(|_| damaged())?;
    let mut start = Reader(&start);
    let is_one = start.take(MAGIC.len())? == MAGIC;
    let size = start.u32()?;
    if !is_one || size > MOST_HEADER {
        return Err(damaged());
    }
    let mut header = vec![0; size as usize];
    file.read_exact(&mut header).map_err(|_| damaged())?;
    let mut header = Reader(&header);
    let version = header.u32()?;
    let _number = header.u32()?;
    let _name = header.text()?;
    let _level = header.u32()?;
    let (_place, _date, _race) = (header.text()?, header.text()?, header.text()?);
    let _sex_experience_and_time = header.take(2 + 4 + 4 + 8)?;
    let (width, height) = (header.u32()?, header.u32()?);
    if version != VERSION || header.u16()? != LZ4 {
        return Err(damaged());
    }
    // (the picture, four bytes for each dot, then the sizes of the data unpacked and packed)
    let picture = i64::from(width).checked_mul(i64::from(height)).and_then(|dots| dots.checked_mul(4));
    file.seek(SeekFrom::Current(picture.and_then(|size| size.checked_add(8)).ok_or_else(damaged)?))?;
    let mut packed = Vec::new();
    file.take(MOST_LIST as u64).read_to_end(&mut packed)?;
    let data = unpacked_start(&packed, MOST_LIST);
    let mut data = Reader(&data);
    let form = data.take(1)?[0];
    let size = data.u32()?;
    let mut list = Reader(data.take(size as usize)?);
    let full = usize::from(list.take(1)?[0]);
    let mut plugins = list.texts(full)?;
    if form >= WITH_LIGHT {
        let light = usize::from(list.u16()?);
        plugins.extend(list.texts(light)?);
    }
    Ok(plugins)
}

/// Up to `most` bytes of what the LZ4 block that starts with `packed` holds: as far as `packed` goes, or makes sense.
/// (The library only unpacks a whole block, and a save's is megabytes.)
fn unpacked_start(packed: &[u8], most: usize) -> Vec<u8> {
    /// A length of 15 goes on in the bytes after it, up to one that isn't 255.
    fn length(input: &mut Reader, first: u8) -> std::io::Result<usize> {
        let mut length = usize::from(first);
        if first == 15 {
            loop {
                let more = input.take(1)?[0];
                length += usize::from(more);
                if more != 255 {
                    break;
                }
            }
        }
        Ok(length)
    }
    let mut input = Reader(packed);
    let mut out: Vec<u8> = Vec::new();
    let mut step = |out: &mut Vec<u8>| -> std::io::Result<()> {
        let token = input.take(1)?[0];
        let plain = length(&mut input, token >> 4)?;
        out.extend_from_slice(input.take(plain.min(input.0.len()))?);
        let back = usize::from(input.u16()?);
        let again = length(&mut input, token & 15)? + 4;
        let from = out.len().checked_sub(back).filter(|_| back > 0).ok_or_else(damaged)?;
        // (it may run into what it writes itself)
        for at in from..from + again.min(most) {
            out.push(out[at]);
        }
        Ok(())
    };
    while out.len() < most && step(&mut out).is_ok() {}
    out.truncate(most);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(of: &str) -> Vec<u8> {
        [&u16::try_from(of.len()).unwrap().to_le_bytes(), of.as_bytes()].concat()
    }

    /// A save with these plugins, its data packed by `pack`.
    fn save(full: &[&str], light: &[&str], pack: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let mut list = vec![u8::try_from(full.len()).unwrap()];
        list.extend(full.iter().flat_map(|name| text(name)));
        list.extend(u16::try_from(light.len()).unwrap().to_le_bytes());
        list.extend(light.iter().flat_map(|name| text(name)));
        let size = u32::try_from(list.len()).unwrap();
        let data = [&[78][..], &size.to_le_bytes(), &list, &[7; 5000]].concat();
        let header = [
            &12u32.to_le_bytes()[..],
            &3u32.to_le_bytes(),
            &text("Lydia"),
            &9u32.to_le_bytes(),
            &text("Whiterun"),
            &text("000.01.02"),
            &text("NordRace"),
            &[0; 18],
            &2u32.to_le_bytes(),
            &1u32.to_le_bytes(),
            &2u16.to_le_bytes(),
        ]
        .concat();
        let size = u32::try_from(header.len()).unwrap();
        [&b"TESV_SAVEGAME"[..], &size.to_le_bytes(), &header, &[0; 8], &[0; 8], &pack(&data)].concat()
    }

    /// An LZ4 block with everything in it as it is, but the last run, which is said again from one byte before.
    fn plainly(data: &[u8]) -> Vec<u8> {
        let plain = data.len() - 100;
        let mut packed = vec![0xFF];
        packed.extend(std::iter::repeat_n(255, (plain - 15) / 255));
        packed.push(u8::try_from((plain - 15) % 255).unwrap());
        packed.extend(&data[..plain]);
        packed.extend([1, 0, 100 - 4 - 15]);
        packed
    }

    #[test]
    fn a_save_names_the_plugins_it_was_written_with() {
        let bytes = save(&["Skyrim.esm", "Mod.esp"], &["Small.esl"], plainly);
        let plugins = skyrim(&mut std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(plugins, ["Skyrim.esm", "Mod.esp", "Small.esl"]);
        // (cut short anywhere before the list's end, or something else: an error, never half a list)
        let end = bytes.windows(9).position(|w| w == b"Small.esl").unwrap() + 4;
        for cut in [0, 5, 30, 80, end] {
            assert!(skyrim(&mut std::io::Cursor::new(&bytes[..cut])).is_err(), "{cut}");
        }
        assert!(skyrim(&mut std::io::Cursor::new(vec![0; 4000])).is_err());
    }

    #[test]
    fn what_is_said_again_is_unpacked_as_far_as_asked() {
        // ("abab...": two bytes, then ten more from two before)
        let packed = [0x26, b'a', b'b', 2, 0, 0x10, b'!', 0, 0];
        assert_eq!(unpacked_start(&packed, 100), b"abababababab!");
        assert_eq!(unpacked_start(&packed, 5), b"ababa");
        // (back to before its start: it ends there)
        assert_eq!(unpacked_start(&[0x10, b'a', 9, 0], 100), b"a");
    }

    #[test]
    fn a_save_needs_what_is_off_or_gone() {
        let plugin = |name: &str, enabled: bool, fixed: bool| Plugin {
            found: crate::plugin_files::Found { name: name.into(), file: name.into(), owner: None },
            header: crate::plugin_files::Header::default(),
            enabled,
            fixed,
            damaged: None,
        };
        let now = [plugin("Game.esm", false, true), plugin("On.esp", true, false), plugin("Off.esp", false, false)];
        let save = ["game.esm", "on.esp", "off.esp", "Other.esp", "Gone.esp"].map(String::from);
        let found = needed(&save, &now, |name| (name == "Other.esp").then(|| "A Mod".into()));
        let is =
            |name: &str, off, of_mod: Option<&str>| Needed { name: name.into(), off, of_mod: of_mod.map(Into::into) };
        assert_eq!(
            found,
            [is("off.esp", true, None), is("Other.esp", false, Some("A Mod")), is("Gone.esp", false, None)]
        );
    }
}
