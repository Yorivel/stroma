//! The game's tables that mods bring changed copies of in their bundles (`gameplay\\items\\def_item_weapons.xml`, the weather's
//! `.csv`): the game takes the first mod's alone. What several mods change goes into one copy, line by line ([`merge_lines`]),
//! in a bundle in Stroma's folder that comes first. The game takes a bundle only with a `metadata.store` beside it
//! that lists what is in it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use stroma_game_api::packed::hash;
use stroma_game_api::{io, Clash, ClashSide, Content, Made, Making, ModFile, Result, Settled};

use crate::bundles::{self, Stored};
use stroma_game_api::text::text_of;

use crate::merge::{merge_lines, Merged};
use crate::order::{self, split, Folder, MERGED};

/// Where the game has its own.
const OWN: &str = r"content\content0\bundles";
/// The bundle Stroma makes.
const BUNDLE: &str = "blob0.bundle";

/// A mod's copy of a table.
struct Copy<'a> {
    /// The place of its folder.
    place: usize,
    order: usize,
    /// The bundle: its game path, and where it is.
    path: &'a str,
    source: &'a Path,
    stored: Stored,
    version: bundles::Version,
}

/// A table that was put together.
struct Ready<'a> {
    name: String,
    copies: Vec<Copy<'a>>,
    merged: Merged,
    bytes: Vec<u8>,
    /// The game's bundle that has its own.
    from: String,
}

/// The tables that mods have in different versions, each with the copies, the first one's winning. Of one that a merging
/// program put together there is only its copy.
fn tables<'a>(files: &'a [ModFile<'a>], folders: &[Folder]) -> Result<BTreeMap<String, Vec<Copy<'a>>>> {
    let mut found: BTreeMap<String, Vec<Copy>> = BTreeMap::new();
    for file in files.iter().filter(|file| file.path.to_ascii_lowercase().ends_with(".bundle")) {
        let place =
            split(file.path).and_then(|(name, _)| folders.iter().position(|one| one.name.eq_ignore_ascii_case(name)));
        let (Some(place), Some(copy)) = (place, file.copies.last()) else { continue };
        let its = bundles::known(&copy.source, bundles::read).map_err(io("read", &copy.source))?;
        for packed in its.iter().filter(|packed| is_table(&packed.path)) {
            let Some(stored) = packed.stored else { continue };
            let (order, path, version) = (copy.order, file.path, packed.version);
            let copy = Copy { place, order, path, source: &copy.source, stored, version };
            found.entry(packed.path.clone()).or_default().push(copy);
        }
    }
    found.retain(|_, copies| {
        copies.sort_by_key(|copy| copy.place);
        copies.dedup_by_key(|copy| copy.place);
        !order::is_merged(&folders[copies[0].place].name) && copies.iter().any(|copy| copy.version != copies[0].version)
    });
    Ok(found)
}

fn is_table(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, end)| ["xml", "csv"].contains(&end))
}

/// The game's own of the tables `wanted`, each with its bundle. (Those with the tables are small, and looked at first.)
fn own(game: &Path, wanted: &HashSet<&str>) -> Result<HashMap<String, (PathBuf, Stored)>> {
    let mut bundles: Vec<(u64, PathBuf)> = std::fs::read_dir(game.join(OWN))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|end| end.eq_ignore_ascii_case("bundle")))
        .filter_map(|entry| Some((entry.metadata().ok()?.len(), entry.path())))
        .collect();
    bundles.sort();
    let mut found = HashMap::new();
    for (_, path) in bundles {
        if found.len() == wanted.len() {
            break;
        }
        for packed in bundles::known(&path, bundles::read).map_err(io("read", &path))?.iter() {
            if let Some(stored) = packed.stored.filter(|_| wanted.contains(packed.path.as_str())) {
                found.entry(packed.path.clone()).or_insert_with(|| (path.clone(), stored));
            }
        }
    }
    Ok(found)
}

/// The tables that several mods change, put together. One that the game hasn't, that can't be read, or in which the changes
/// don't go together, isn't among them: the mods' order decides over it.
///
/// # Errors
/// A bundle can't be read now: what it changes would be missing.
fn ready<'a>(game: &Path, files: &'a [ModFile<'a>], folders: &[Folder]) -> Result<Vec<Ready<'a>>> {
    let tables = tables(files, folders)?;
    if tables.is_empty() {
        return Ok(Vec::new());
    }
    let mut own = own(game, &tables.keys().map(String::as_str).collect())?;
    let each = tables.into_iter().filter_map(|(name, copies)| {
        let (path, stored) = own.remove(&name)?;
        let its = text_of(&bundles::content(&path, stored).ok()?);
        let bytes: Vec<Vec<u8>> =
            copies.iter().map(|copy| bundles::content(copy.source, copy.stored).ok()).collect::<Option<_>>()?;
        let texts: Vec<String> = bytes.iter().map(|bytes| text_of(bytes)).collect();
        let is_xml = name.rsplit_once('.').is_some_and(|(_, end)| end == "xml");
        let sound = |made: &str| !is_xml || is_sound(made) || !is_sound(&its);
        let merged = merge_lines(&its, &texts.iter().map(String::as_str).collect::<Vec<_>>(), sound)?;
        let bytes = as_in(&bytes[0], &merged.text);
        let from = format!(r"{OWN}\{}", path.file_name()?.to_string_lossy());
        Some(Ready { name, copies, merged, bytes, from })
    });
    Ok(each.collect())
}

/// `text` in the encoding of `other`.
fn as_in(other: &[u8], text: &str) -> Vec<u8> {
    match other {
        [0xFF, 0xFE, ..] => [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
        [0xEF, 0xBB, 0xBF, ..] => [&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat(),
        // (an old editor's: every byte a letter)
        _ if std::str::from_utf8(other).is_err() => {
            text.chars().map(|letter| u8::try_from(u32::from(letter)).unwrap_or(b'?')).collect()
        }
        _ => text.as_bytes().to_vec(),
    }
}

/// Whether each element of the XML `text` ends where it has to, and has no attribute twice.
fn is_sound(text: &str) -> bool {
    let (mut open, mut rest) = (Vec::new(), text);
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let past = |rest: &str, end: &str| rest.find(end).map(|at| at + end.len());
        let skipped = if rest.starts_with("<!--") {
            past(rest, "-->")
        } else if rest.starts_with("<?") {
            past(rest, "?>")
        } else if rest.starts_with("<!") {
            past(rest, ">")
        } else {
            let Some((name, closed, long)) = element(rest) else { return false };
            if let Some(name) = name.strip_prefix('/') {
                if open.pop() != Some(name) {
                    return false;
                }
            } else if !closed {
                open.push(name);
            }
            Some(long)
        };
        let Some(skipped) = skipped else { return false };
        rest = &rest[skipped..];
    }
    open.is_empty()
}

/// The element that `text` starts with: its name (`/name` where it ends), whether it is closed at once, and its length. None:
/// it is broken.
fn element(text: &str) -> Option<(&str, bool, usize)> {
    let (mut quote, mut names, mut from) = (None, Vec::new(), 1);
    for (at, letter) in text.char_indices().skip(1) {
        match (quote, letter) {
            (Some(open), _) if open == letter => (quote, from) = (None, at + 1),
            (None, '"' | '\'') => {
                quote = Some(letter);
                names.push(text[from..at].trim().trim_end_matches('=').trim_end().rsplit(char::is_whitespace).next()?);
            }
            (None, '<') => return None,
            (None, '>') => {
                let inside = &text[1..at];
                let once: HashSet<&&str> = names.iter().collect();
                let name = inside.split(|c: char| c.is_whitespace()).next()?.trim_end_matches('/');
                let name = if inside.starts_with('/') { inside.trim_end() } else { name };
                return (once.len() == names.len()).then_some((name, inside.ends_with('/'), at + 1));
            }
            _ => {}
        }
    }
    None
}

/// The tables that Stroma puts together, by their paths.
pub fn merged(game: &Path, files: &[ModFile]) -> BTreeSet<String> {
    let ready = ready(game, files, &order::folders(files)).unwrap_or_default();
    ready.into_iter().map(|table| table.name).collect()
}

/// Puts the bundle with the merged tables into `making`; whether there are any.
pub fn make(game: &Path, files: &[ModFile], folders: &[Folder], making: &mut Making) -> bool {
    let ready = ready(game, files, folders).unwrap_or_else(|e| {
        making
            .notes
            .push(format!("The tables that several mods change weren't put together, so only one mod's count: {e}"));
        Vec::new()
    });
    if ready.is_empty() {
        return false;
    }
    let mut from: Vec<String> = ready.iter().map(|table| table.from.clone()).collect();
    from.sort();
    from.dedup();
    let tables: Vec<(&str, &[u8])> = ready.iter().map(|table| (table.name.as_str(), &table.bytes[..])).collect();
    let (bundle, store) = pack(&tables);
    for (name, bytes) in [(BUNDLE, bundle), ("metadata.store", store)] {
        making.made.push(Made {
            path: format!(r"Mods\{MERGED}\content\{name}"),
            content: Content::Bytes(bytes),
            from: from.clone(),
        });
    }
    true
}

/// Where the mods contradict each other in the tables that are put together.
///
/// # Errors
/// A mod's bundle can't be read now.
pub fn clashes(game: &Path, files: &[ModFile]) -> Result<Vec<Clash>> {
    let mut all = Vec::new();
    for table in ready(game, files, &order::folders(files))? {
        let side = |at: usize| ClashSide { order: table.copies[at].order, path: table.copies[at].path.to_owned() };
        for clash in &table.merged.clashes {
            let (first, others) = (&clash.mods[0], &clash.mods[1..]);
            for other in others {
                let (won, lost) = (side(first.0), side(other.0));
                if won.order == lost.order {
                    continue; // (one mod's own folders)
                }
                all.push(Clash {
                    file: table.name.clone(),
                    at: Some(format!("line {}", clash.line)),
                    gets: first.1.clone(),
                    instead: other.1.clone(),
                    settled: if won.order > lost.order { Settled::Later } else { Settled::First },
                    lost,
                    won,
                });
            }
        }
    }
    Ok(all)
}

/// A row of numbers.
fn numbers(all: &[u32]) -> Vec<u8> {
    all.iter().flat_map(|number| number.to_le_bytes()).collect()
}

/// A number of things, as the game writes it: six bits in the first byte, seven in each one more; none is 0x80.
fn count(number: usize) -> Vec<u8> {
    if number == 0 {
        return vec![0x80];
    }
    let bits = |number: usize, mask: usize| u8::try_from(number & mask).unwrap_or_default();
    let (mut all, mut rest) = (vec![bits(number, 0x3f)], number >> 6);
    if rest > 0 {
        all[0] |= 0x40;
    }
    while rest > 0 {
        let more = if rest >> 7 > 0 { 0x80 } else { 0 };
        all.push(bits(rest, 0x7f) | more);
        rest >>= 7;
    }
    all
}

/// Something's size or place in the files made here, which are small.
fn small(size: usize) -> u32 {
    u32::try_from(size).unwrap_or(u32::MAX)
}

/// A bundle of version 5 with these files, by their paths, as they are; and its `metadata.store` of version 7.
fn pack(files: &[(&str, &[u8])]) -> (Vec<u8>, Vec<u8>) {
    let head = 0x20 + 0x130 * files.len();
    let (mut rows, mut data, mut places) = (Vec::new(), Vec::new(), Vec::new());
    for (path, content) in files {
        let (place, size) = (head + data.len(), small(content.len()));
        let mut row = path.as_bytes().to_vec();
        row.resize(0x110, 0);
        row.extend((place as u64).to_le_bytes());
        let mut sum = flate2::Crc::new();
        sum.update(content);
        row.extend(numbers(&[size, size, sum.sum(), 0, 0, 0]));
        rows.extend(row);
        places.push(place);
        data.extend(*content);
        data.resize(data.len().next_multiple_of(16), 0);
    }
    let mut bundle = b"POTATO70".to_vec();
    bundle.extend(numbers(&[small(head + data.len()), 0, small(rows.len())]));
    bundle.extend(5_u16.to_le_bytes());
    bundle.extend(small(head).to_le_bytes());
    bundle.resize(0x20, 0);
    let store = store(files, &places, data.len(), head);
    (([bundle, rows, data].concat()), store)
}

/// The `metadata.store` for one bundle. It has: the largest size; the names (the bundle's, the paths, the folders'); the files;
/// where each is; the bundles; the folders; which file is in which folder; and the files by their paths' hashes. Of most, the
/// first one is empty.
fn store(files: &[(&str, &[u8])], places: &[usize], size: usize, head: usize) -> Vec<u8> {
    let mut names: Vec<u8> = [&[0], BUNDLE.as_bytes(), &[0]].concat();
    let mut paths = Vec::new();
    for (path, _) in files {
        paths.push(names.len());
        names.extend(path.bytes().chain([0]));
    }
    // (each folder: its name's place, and the folder it is in)
    let (mut folders, mut known) = (vec![(names.len(), 0)], HashMap::from([(String::new(), 0)]));
    names.push(0);
    let (mut inside, mut hashes) = (Vec::new(), Vec::new());
    for (at, ((path, _), place)) in files.iter().zip(&paths).enumerate() {
        let (mut here, mut parent) = (String::new(), 0);
        for part in path.split('\\').rev().skip(1).collect::<Vec<_>>().into_iter().rev() {
            here = here + part + "\\";
            parent = *known.entry(here.clone()).or_insert_with(|| {
                folders.push((names.len(), parent));
                names.extend(part.bytes().chain([0]));
                folders.len() - 1
            });
        }
        inside.extend(numbers(&[small(at + 1), small(parent), small(place + here.len())]));
        hashes.push((hash(path), at as u64 + 1));
    }
    hashes.sort_unstable();
    let largest = small(files.iter().map(|(_, content)| content.len()).max().unwrap_or_default());
    let mut all = [b"\x03VTM".as_slice(), &numbers(&[7, largest, largest])].concat();
    all.extend(count(names.len()));
    all.extend(names);
    all.extend(count(files.len() + 1));
    all.extend([0; 32]);
    for (at, ((_, content), path)) in files.iter().zip(&paths).enumerate() {
        let size = small(content.len());
        all.extend(numbers(&[small(*path), 0, size, size, small(at + 1), 0, 0, 0]));
    }
    all.extend(count(files.len() + 1));
    all.extend([0; 24]);
    for (at, ((_, content), place)) in files.iter().zip(places).enumerate() {
        all.extend((*place as u64).to_le_bytes());
        all.extend(numbers(&[small(content.len()), 0, small(at + 1), 1]));
    }
    all.extend(count(2));
    all.extend([0; 24]);
    all.extend((size as u64).to_le_bytes());
    all.extend(numbers(&[small(head), 1, 1, small(files.len())]));
    all.extend(count(0));
    all.extend(count(folders.len()));
    all.extend(folders.iter().flat_map(|(name, parent)| numbers(&[small(*name), small(*parent)])));
    all.extend(count(files.len()));
    all.extend(inside);
    all.extend(count(hashes.len()));
    all.extend(hashes.iter().flat_map(|(hash, file)| [hash.to_le_bytes(), file.to_le_bytes()].concat()));
    all
}

#[cfg(test)]
mod tests {
    use stroma_game_api::ModCopy;

    use super::*;

    const GAME: &str = "<a>\n\t<b one=\"1\" two=\"2\"/>\n\t<c>\n\t\t<d x=\"1\"/>\n\t</c>\n\t<e y=\"1\"/>\n</a>\n";

    #[test]
    fn elements_have_to_end_and_attributes_are_there_once() {
        assert!(is_sound(GAME));
        assert!(is_sound("<?xml version=\"1.0\"?>\n<!-- <x> -->\n<a t='>' >text</a >"));
        for broken in ["<a>", "<a></b>", "<a b=\"1\" b=\"2\"/>", "<a b=\"1\"", "<a <b/>/>", "</a>", "<!-- "] {
            assert!(!is_sound(broken), "{broken}");
        }
    }

    #[test]
    fn a_bundle_made_here_is_read_as_the_games_are() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("blob0.bundle");
        let (bundle, store) = pack(&[(r"items\a.xml", b"one"), (r"items\more\b.xml", &[7; 40]), ("c.csv", b"")]);
        std::fs::write(&path, bundle).unwrap();
        let read = bundles::read(&path).unwrap();
        let found: Vec<_> = read.iter().map(|one| (one.path.as_str(), one.version.0)).collect();
        assert_eq!(found, [(r"items\a.xml", 3), (r"items\more\b.xml", 40), ("c.csv", 0)]);
        assert_eq!(bundles::content(&path, read[1].stored.unwrap()).unwrap(), [7; 40]);
        assert!(store.starts_with(b"\x03VTM\x07\0\0\0\x28\0\0\0"));
        assert_eq!(
            [count(0), count(5), count(78), count(9000)],
            [vec![0x80], vec![5], vec![0x4e, 1], vec![0x68, 0x8c, 1]]
        );
    }

    #[test]
    fn what_mods_change_of_a_table_goes_into_one() {
        let tmp = tempfile::tempdir().unwrap();
        let name = r"items\a.xml";
        let put = |path: &str, text: &str| {
            let path = tmp.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, pack(&[(name, text.as_bytes())]).0).unwrap();
            path
        };
        put(r"content\content0\bundles\xml.bundle", GAME);
        let paths = [r"Mods\modA\content\blob0.bundle", r"Mods\modB\content\blob0.bundle"];
        let with = |texts: [String; 2]| {
            let sources = [put("1.bundle", &texts[0]), put("2.bundle", &texts[1])];
            let copies = |order: usize| vec![ModCopy { order, from: "Mod", source: sources[order].clone(), over: &[] }];
            let files = [0, 1].map(|at| ModFile { path: paths[at], copies: copies(at) });
            let mut making = Making::default();
            let any = make(tmp.path(), &files, &order::folders(&files), &mut making);
            let merged = merged(tmp.path(), &files);
            assert_eq!(
                (any, bundles::contests(&files, &merged).len()),
                (!merged.is_empty(), usize::from(merged.is_empty()))
            );
            let text = making.made.first().map(|made| {
                let Content::Bytes(bytes) = &made.content else { panic!() };
                let path = tmp.path().join("made.bundle");
                std::fs::write(&path, bytes).unwrap();
                text_of(&bundles::content(&path, bundles::read(&path).unwrap()[0].stored.unwrap()).unwrap())
            });
            (text.map(|text| text.replace("\r\n", "\n")), clashes(tmp.path(), &files).unwrap())
        };
        // (two attributes of one element, and an element more)
        let one = GAME.replace("one=\"1\"", "one=\"5\"");
        let two = GAME.replace("two=\"2\"", "two=\"6\"").replace("\t</c>", "\t\t<d x=\"2\"/>\n\t</c>");
        let both = two.replace("one=\"1\"", "one=\"5\"");
        assert_eq!(with([one.clone(), two]), (Some(both), vec![]));
        // (the lower mod in the list wins where they contradict each other)
        let (text, clashes) = with([one, GAME.replace("one=\"1\"", "one=\"7\"")]);
        assert_eq!(text, Some(GAME.replace("one=\"1\"", "one=\"7\"")));
        assert_eq!((clashes.len(), clashes[0].at.as_deref()), (1, Some("line 2")));
        assert_eq!((clashes[0].won.order, clashes[0].file.as_str()), (1, name));
        // (lines below each other: only where both change one is it contested)
        let lines =
            |d: &str, e: &str| GAME.replace("\t\t<d x=\"1\"/>\n", &format!("\t\t<d x=\"{d}\"/>\n\t\t<e z=\"{e}\"/>\n"));
        put(r"content\content0\bundles\xml.bundle", &lines("1", "1"));
        let one = lines("5", "5").replace("\t<c>", "\t<c k=\"5\">");
        let (text, clashes) = with([one, lines("1", "7")]);
        assert_eq!((text, clashes.len()), (Some(lines("5", "7").replace("\t<c>", "\t<c k=\"5\">")), 1));
        put(r"content\content0\bundles\xml.bundle", GAME);
        // (together they are no XML any more: the order decides over the whole)
        let open = GAME.replace("\t<c>\n", "\t<c>\n\t<f>\n").replace("\t<e y=\"1\"/>", "\t</f>\n\t<e y=\"1\"/>");
        let gone = GAME.replace("\t</c>\n", "\t</c>\n\t</f>\n");
        assert_eq!(with([open, gone]).0, None);
    }
}
