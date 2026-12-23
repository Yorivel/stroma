//! A mod's text files, read and saved for the mod window's editor (#54).
//!
//! **Which copy:** the game changes its copy of a mod's file in `Game Output`, and reads that one from then on. So the
//! editor opens it too, when there is one ([`TextView::output`]); the mod's own stays as it is.
//!
//! **Encoding:** a file is saved as it was read: UTF-8 (with its mark or without), UTF-16, or Windows' Western one for
//! older files. Each byte of those has its character there, so a file in another such encoding comes back unchanged.
//!
//! **Edited files** are recorded in `Mod.toml` ([`Edited`]) with the hash of the mod's own version. An update of the mod
//! keeps the user's where the new version's is that same file; where its author changed it, the user is asked
//! ([`GameSetup::edits_in_question`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::mod_files::{inside, list, shown_path};
use super::mod_info::{self, Edited};
use super::GameSetup;
use crate::error::{io, Error, Result};
use crate::files::{self, Document as _, FolderName};

/// The largest file the editor opens.
const LARGEST: u64 = 20 << 20;

/// How a text file's characters are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

/// A text file as the editor gets it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextView {
    pub text: String,
    pub encoding: Encoding,
    /// It is the copy in `Game Output`.
    pub output: bool,
    /// Tells whether the file on the disk is still the one read.
    pub stamp: String,
}

/// What 0x80 to 0x9F are in Windows-1252 (the five it leaves free: the control characters of those numbers).
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’',
    '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// The text in `bytes` and how it is kept; none when they aren't text.
fn decode(bytes: &[u8]) -> Option<(String, Encoding)> {
    let utf16 = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let (pairs, rest) = bytes.as_chunks::<2>();
        rest.is_empty().then(|| String::from_utf16(&pairs.iter().map(|p| read(*p)).collect::<Vec<_>>()).ok()).flatten()
    };
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] => Some((String::from_utf8(rest.to_vec()).ok()?, Encoding::Utf8Bom)),
        [0xff, 0xfe, rest @ ..] => Some((utf16(rest, u16::from_le_bytes)?, Encoding::Utf16Le)),
        [0xfe, 0xff, rest @ ..] => Some((utf16(rest, u16::from_be_bytes)?, Encoding::Utf16Be)),
        _ if bytes.contains(&0) => None,
        _ => Some(std::str::from_utf8(bytes).map_or_else(
            |_| {
                let character = |b: &u8| match b {
                    0x80..=0x9f => WINDOWS_1252[usize::from(b - 0x80)],
                    _ => char::from(*b),
                };
                (bytes.iter().map(character).collect(), Encoding::Windows1252)
            },
            |text| (text.to_owned(), Encoding::Utf8),
        )),
    }
}

/// `text` as it is kept in `encoding` (a character Windows-1252 doesn't have: the whole file in UTF-8).
fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    let utf16 = |mark: [u8; 2], write: fn(u16) -> [u8; 2]| {
        mark.into_iter().chain(text.encode_utf16().flat_map(write)).collect::<Vec<u8>>()
    };
    match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [&[0xef, 0xbb, 0xbf], text.as_bytes()].concat(),
        Encoding::Utf16Le => utf16([0xff, 0xfe], u16::to_le_bytes),
        Encoding::Utf16Be => utf16([0xfe, 0xff], u16::to_be_bytes),
        Encoding::Windows1252 => text
            .chars()
            .map(|c| {
                if let Some(at) = WINDOWS_1252.iter().position(|w| *w == c) {
                    return u8::try_from(at + 0x80).ok();
                }
                u8::try_from(u32::from(c)).ok().filter(|b| !(0x80..=0x9f).contains(b))
            })
            .collect::<Option<Vec<u8>>>()
            .unwrap_or_else(|| text.as_bytes().to_vec()),
    }
}

/// Hash of a file's content.
fn hash(bytes: &[u8]) -> String {
    files::hex(&Sha256::digest(bytes))
}

/// Reads the text file at `file` for the editor (`shown`: its name in the refusals): too large or not text, refused.
pub fn read_text(file: &Path, shown: &str) -> Result<TextView> {
    let refused = |reason: &str| Error::refused("File", shown, reason);
    if std::fs::metadata(file).map_err(io("read", file))?.len() > LARGEST {
        return Err(refused("it is too large for the editor"));
    }
    let bytes = std::fs::read(file).map_err(io("read", file))?;
    let (text, encoding) = decode(&bytes).ok_or_else(|| refused("it isn't a text file"))?;
    Ok(TextView { text, encoding, output: false, stamp: hash(&bytes) })
}

/// Saves `text` over the file at `file` that was read with `stamp` (none: whatever is there is written over). Answers
/// with its stamps before and after; none: it changed on the disk since, and nothing was saved.
pub fn save_text(file: &Path, text: &str, encoding: Encoding, stamp: Option<&str>) -> Result<Option<(String, String)>> {
    let before = std::fs::read(file).map_err(io("read", file))?;
    if stamp.is_some_and(|stamp| stamp != hash(&before)) {
        return Ok(None);
    }
    let bytes = encode(text, encoding);
    files::write_atomic(file, &bytes)?;
    Ok(Some((hash(&before), hash(&bytes))))
}

/// The file of the mod folder `dir` that is `shown` to the game, as it is named on the disk (it may be hidden).
fn on_disk(dir: &Path, shown: &str) -> Option<PathBuf> {
    let plain = dir.join(shown);
    if plain.is_file() {
        return Some(plain);
    }
    let found = list(dir, &[]).ok()?.into_iter().find(|f| !f.dir && files::same_name(&shown_path(&f.path), shown))?;
    Some(dir.join(found.path))
}

impl GameSetup {
    /// The copy of a mod's file that the game reads: `Game Output`'s when it has one, else the mod's own.
    fn text_file(&self, name: &FolderName, path: &str) -> Result<(PathBuf, bool)> {
        let own = self.mods_dir().join(name).join(inside(path)?);
        // (a file in a mod's part is the game's without the part's folder)
        let parts = self.mod_info(name).part;
        let in_game = match path.split_once('\\') {
            Some((folder, rest)) if parts.iter().any(|p| files::same_name(&p.folder, folder)) => rest,
            _ => path,
        };
        let output = self.output_dir().join(in_game);
        Ok(if output.is_file() { (output, true) } else { (own, false) })
    }

    /// Reads a mod's text file.
    pub fn mod_text(&self, name: &str, path: &str) -> Result<TextView> {
        let (file, output) = self.text_file(&self.existing_mod(name)?, path)?;
        Ok(TextView { output, ..read_text(&file, &shown_path(path))? })
    }

    /// Saves a mod's text file, the copy that was read, whose `stamp` it had (none: whatever is on the disk is written
    /// over). Answers with the new stamp; none: the file changed on the disk since, and nothing was saved.
    pub fn save_mod_text(
        &self,
        name: &str,
        path: &str,
        text: &str,
        encoding: Encoding,
        stamp: Option<&str>,
    ) -> Result<Option<String>> {
        let name = self.existing_mod(name)?;
        let (file, output) = self.text_file(&name, path)?;
        let Some((before, after)) = save_text(&file, text, encoding, stamp)? else { return Ok(None) };
        // (Mod.toml itself is Stroma's record, corrected by hand: an update writes it anew)
        if !output && !files::same_name(path, mod_info::FILE) {
            self.record_edit(&name, &shown_path(path), &before, &after)?;
        }
        log::info!("{name}: saved {}{path}", if output { "Game Output's " } else { "" });
        Ok(Some(after))
    }

    /// Records in `Mod.toml` that the user changed a file from `before` to `after` (back to the mod's own version: no
    /// longer edited).
    fn record_edit(&self, name: &FolderName, path: &str, before: &str, after: &str) -> Result<()> {
        let mut info = self.mod_info_to_change(name)?;
        let at = info.edited.iter().position(|e| files::same_name(&e.file, path));
        match at {
            Some(at) if info.edited[at].original == after => drop(info.edited.remove(at)),
            None if before != after => {
                info.edited.push(Edited { file: path.to_owned(), original: before.to_owned() });
            }
            _ => return Ok(()),
        }
        info.write(&self.mods_dir().join(name).join(mod_info::FILE))
    }

    /// The files of the installed mod `name` the user edited that are to be asked about before `new` (its new version,
    /// not in place yet) replaces it: those its author changed or took out; all of them when `new` is the same version.
    pub fn edits_in_question(&self, name: &FolderName, new: &Path, same_version: bool) -> Vec<String> {
        let dir = self.mods_dir().join(name);
        let mut asked = self.mod_info(name).edited;
        asked.retain(|e| {
            let Some(mine) = on_disk(&dir, &e.file).and_then(|file| std::fs::read(file).ok()).map(|b| hash(&b)) else {
                return false;
            };
            let there = in_version(new, e, &mine).map(|(_, hash)| hash);
            there.as_ref() != Some(&mine) && (same_version || there.as_ref() != Some(&e.original))
        });
        asked.into_iter().map(|e| e.file).collect()
    }

    /// Puts the files the user edited in the installed mod `name` into `new`, its new version, but those in `drop`.
    /// Answers with the edits `new` has now, for its `Mod.toml`.
    pub(super) fn carry_edits(&self, name: &FolderName, new: &Path, drop: &[String]) -> Result<Vec<Edited>> {
        let dir = self.mods_dir().join(name);
        let mut kept = Vec::new();
        for edit in self.mod_info(name).edited {
            let Some(from) = on_disk(&dir, &edit.file).filter(|_| !drop.contains(&edit.file)) else { continue };
            let mine = std::fs::read(&from).map(|b| hash(&b)).map_err(io("read", &from))?;
            let there = in_version(new, &edit, &mine);
            let file = there.as_ref().map_or_else(|| edit.file.clone(), |(file, _)| file.clone());
            let to = new.join(inside(&file)?);
            // (a new version laid out of the mod's own files has the user's already)
            let original = there.map(|(_, hash)| hash).filter(|hash| *hash != mine);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(io("create", parent))?;
            }
            if to.exists() {
                // (it may be a link to the archive's unpacked one)
                std::fs::remove_file(&to).map_err(io("replace", &to))?;
            }
            std::fs::copy(&from, &to).map_err(io("copy", &from))?;
            kept.push(Edited { original: original.unwrap_or(edit.original), file });
        }
        Ok(kept)
    }
}

/// The file of the mod's version in `new` that is the edited one, with its hash: at the same path, else the only one of
/// its name that is the same as the mod's own was, or as the user's is (`mine`: its folder may be another now).
fn in_version(new: &Path, edit: &Edited, mine: &str) -> Option<(String, String)> {
    let hash_of = |path: &str| std::fs::read(new.join(path)).ok().map(|b| hash(&b));
    if let Some(hash) = hash_of(&edit.file) {
        return Some((edit.file.clone(), hash));
    }
    let name = |path: &str| path.rsplit('\\').next().unwrap_or_default().to_owned();
    let mut same =
        list(new, &[]).ok()?.into_iter().filter(|f| !f.dir && files::same_name(&name(&f.path), &name(&edit.file)));
    let found = same.by_ref().find_map(|f| {
        let hash = hash_of(&f.path)?;
        (hash == edit.original || hash == mine).then_some((f.path, hash))
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(files: &[(&str, &[u8])]) -> (tempfile::TempDir, GameSetup, FolderName) {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        let name = FolderName::new("A").unwrap();
        crate::testing::files(&setup.mods_dir().join(&name), files);
        (tmp, setup, name)
    }

    #[test]
    fn a_file_is_saved_in_the_encoding_it_had() {
        for bytes in [
            &b"plain \xc3\xa9"[..],
            b"\xef\xbb\xbfmark",
            b"\xff\xfeA\0\xe9\0",
            b"\xfe\xff\0A",
            b"caf\xe9 \x93a\x94 \x81",
        ] {
            let (text, encoding) = decode(bytes).unwrap();
            assert_eq!(encode(&text, encoding), bytes, "{text}");
        }
        assert_eq!(decode(b"caf\xe9 \x80").unwrap(), ("café €".into(), Encoding::Windows1252));
        assert_eq!(encode("日本", Encoding::Windows1252), "日本".as_bytes());
        assert!(decode(b"MZ\0\x01").is_none() && decode(b"\xff\xfeA").is_none());
    }

    #[test]
    fn an_edit_is_recorded_until_it_is_undone() {
        let (_tmp, setup, name) = setup(&[("bin64\\a.ini", b"x=1\r\n")]);
        let read = setup.mod_text("a", "bin64\\a.ini").unwrap();
        assert_eq!((read.text.as_str(), read.output), ("x=1\r\n", false));
        let save = |text: &str, stamp: Option<&str>| {
            setup.save_mod_text("A", "bin64\\a.ini", text, read.encoding, stamp).unwrap()
        };
        assert!(save("x=2\r\n", Some(&read.stamp)).is_some());
        assert_eq!(save("x=3\r\n", Some(&read.stamp)), None, "changed since it was read");
        assert_eq!(setup.mod_text("A", "bin64\\a.ini").unwrap().text, "x=2\r\n");
        assert_eq!(setup.mod_info(&name).edited, [Edited { file: "bin64\\a.ini".into(), original: hash(b"x=1\r\n") }]);
        assert!(save("x=1\r\n", None).is_some());
        assert_eq!(setup.mod_info(&name).edited, []);
        assert!(setup.mod_text("A", "..\\B\\x.ini").is_err());
    }

    #[test]
    fn the_games_own_copy_is_the_one_edited() {
        let (_tmp, setup, name) =
            setup(&[("Part\\a.ini", b"mod"), ("Mod.toml", b"parts = \"modules\"\n[[part]]\nfolder = \"Part\"\n")]);
        crate::testing::files(&setup.output_dir(), &[("a.ini", b"played")]);
        let read = setup.mod_text("A", "Part\\a.ini").unwrap();
        assert_eq!((read.text.as_str(), read.output), ("played", true));
        setup.save_mod_text("A", "Part\\a.ini", "mine", read.encoding, Some(&read.stamp)).unwrap().unwrap();
        assert_eq!(std::fs::read(setup.output_dir().join("a.ini")).unwrap(), b"mine");
        assert_eq!(std::fs::read(setup.mods_dir().join("A\\Part\\a.ini")).unwrap(), b"mod");
        assert_eq!(setup.mod_info(&name).edited, []);
    }

    #[test]
    fn an_update_keeps_edits_the_author_didnt_touch_and_asks_about_the_others() {
        let (tmp, setup, name) = setup(&[("same.ini", b"1"), ("new.ini", b"1"), ("gone.ini", b"1")]);
        for file in ["same.ini", "new.ini", "gone.ini"] {
            setup.save_mod_text("A", file, "mine", Encoding::Utf8, None).unwrap();
        }
        setup.hide_mod_files("A", &["same.ini".into()], true).unwrap();
        let version = |dir: &str| {
            let new = tmp.path().join(dir);
            crate::testing::files(&new, &[("same.ini", b"1"), ("new.ini", b"2")]);
            new
        };
        let new = version("one");
        assert_eq!(setup.edits_in_question(&name, &new, false), ["new.ini", "gone.ini"]);
        assert_eq!(setup.edits_in_question(&name, &new, true).len(), 3);

        let files = |edits: &[Edited]| edits.iter().map(|e| e.file.clone()).collect::<Vec<_>>();
        assert_eq!(
            files(&setup.carry_edits(&name, &new, &["new.ini".into(), "gone.ini".into()]).unwrap()),
            ["same.ini"]
        );
        assert_eq!(std::fs::read(new.join("same.ini")).unwrap(), b"mine");
        assert_eq!(std::fs::read(new.join("new.ini")).unwrap(), b"2");

        let new = version("two");
        let kept = setup.carry_edits(&name, &new, &[]).unwrap();
        assert_eq!(files(&kept), ["same.ini", "new.ini", "gone.ini"]);
        assert_eq!(kept[1].original, hash(b"2"), "what the new version has, for the next update");
        assert_eq!(std::fs::read(new.join("gone.ini")).unwrap(), b"mine");
    }
}
