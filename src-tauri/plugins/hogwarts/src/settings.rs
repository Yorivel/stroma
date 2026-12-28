//! The engine's settings that mods bring: an `Engine.ini` for the user to copy over their own, in `%LOCALAPPDATA%`. Theirs
//! isn't touched. The engine reads its settings in layers, and one of them, `Phoenix/Config/UserEngine.ini`, is there for
//! this: what the mods say is put together into it, by the mod list's order.
//!
//! TESTED in the game (build 26707981): that file is read from a `.pak`, not where it lies loose; and what the user's own
//! `Engine.ini` says counts more, as it is read after it.
//!
//! The other settings that lie loose in a mod's `Phoenix\Config` (`DefaultInput.ini`, the game's whole file in another
//! version) are packed with it, since the game wouldn't see them either.

use std::collections::BTreeMap;

use stroma_game_api::order::arrange;
use stroma_game_api::text::text_of;
use stroma_game_api::{is_under, Clash, ClashSide, Clashes, Content, Made, Making, ModCopy, ModFile, Settled, Unfit};

use crate::containers;
use crate::place::MODS;

/// Where the mods' settings files are.
pub(crate) const CONFIG: &str = r"Phoenix\Config";
/// Where the user's own are, as some mods have the folder.
pub(crate) const WRITTEN: &str = r"Phoenix\Saved\Config\WindowsNoEditor";
/// The files whose lines are put together: the user's own have these names, and the engine's layer has `User` before it.
const KINDS: [&str; 3] = ["Engine", "Input", "Scalability"];
/// The game writes this one itself, all of it, so there is no layer for it.
const REWRITTEN: &str = "GameUserSettings.ini";
/// What the made file is called: its number is higher than any that `packs` gives.
const PACKED: &str = "StromaSettings_9999999_P.pak";

/// The kind of settings the mods' file at `path` has ([`KINDS`]).
fn kind(path: &str) -> Option<&'static str> {
    let name = path.get(CONFIG.len() + 1..).filter(|_| is_under(path, CONFIG))?;
    let stem = name.get(..name.len().checked_sub(4)?).filter(|_| name.to_ascii_lowercase().ends_with(".ini"))?;
    KINDS.into_iter().find(|kind| {
        stem.eq_ignore_ascii_case(kind)
            || stem.get(..4).is_some_and(|user| user.eq_ignore_ascii_case("user"))
                && stem[4..].eq_ignore_ascii_case(kind)
    })
}

/// Whether several mods' files at `path` are made into one.
pub fn is_merged(path: &str) -> bool {
    kind(path).is_some()
}

/// What a line of settings is about, in lower case: a console variable is one thing whatever its section, the rest is by its
/// section and name.
type About = (String, String);

/// A line that a mod's file says.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    section: String,
    about: About,
    /// `+`, `-`, `.` or `!` before the name: it adds to a list or takes from it, and stands beside others of its name.
    is_part: bool,
    text: String,
}

/// The lines of a settings file, without what is the engine's own.
fn lines(text: &str) -> Vec<Line> {
    let mut section = String::new();
    let mut all: Vec<Line> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some((name, _)) = line.strip_prefix('[').and_then(|rest| rest.rsplit_once(']')) {
            name.trim().clone_into(&mut section);
            continue;
        }
        let Some((name, _)) =
            line.split_once('=').filter(|_| !section.is_empty() && !line.starts_with([';', '#', '/']))
        else {
            continue;
        };
        let bare = name.trim().trim_start_matches(['+', '-', '.', '!']);
        // (every file the game wrote starts with this list; as a line of a layer it would leave only its last folder)
        if bare.is_empty() || section.eq_ignore_ascii_case("Core.System") && bare.eq_ignore_ascii_case("Paths") {
            continue;
        }
        let is_variable = bare.contains('.');
        let about = (if is_variable { String::new() } else { section.to_lowercase() }, bare.to_lowercase());
        let new =
            Line { section: section.clone(), about, is_part: bare.len() < name.trim().len(), text: line.to_owned() };
        // (said twice in a section: the later one counts)
        if !new.is_part {
            all.retain(|old| old.is_part || old.about != new.about || !old.section.eq_ignore_ascii_case(&section));
        }
        if !all.contains(&new) {
            all.push(new);
        }
    }
    all
}

/// Whether two lines say the same: letters' case, spaces, ways to write a number, and a note after the value aside.
fn same(one: &str, other: &str) -> bool {
    let value = |line: &str| {
        let value = line.split_once('=').map_or("", |(_, value)| value);
        let note = [" #", " ;", " //", "\t#", "\t;", "\t//"].iter().filter_map(|sign| value.find(sign)).min();
        value[..note.unwrap_or(value.len())].trim().to_lowercase()
    };
    let (one, other) = (value(one), value(other));
    one == other
        || one.parse::<f64>().ok().zip(other.parse::<f64>().ok()).is_some_and(|(a, b)| a.to_bits() == b.to_bits())
}

/// A line and the mod that says it, by its place among them.
type Said = (usize, Line);

/// What the mods' files say together, the lowest first, and what one says and another says otherwise: the line, and the one that
/// counts.
fn together(files: &[Vec<Line>]) -> (Vec<Said>, Vec<(Said, Said)>) {
    let mut all: Vec<Said> = Vec::new();
    let mut lost: Vec<Said> = Vec::new();
    for (at, lines) in files.iter().enumerate() {
        for line in lines.iter().filter(|line| !line.is_part) {
            let (gone, stay) = all.into_iter().partition(|(by, old)| *by != at && old.about == line.about);
            all = stay;
            lost.extend::<Vec<_>>(gone);
            all.push((at, line.clone()));
        }
        let parts = lines.iter().filter(|line| line.is_part);
        let new: Vec<_> = parts.filter(|part| !all.iter().any(|(_, old)| old == *part)).cloned().collect();
        all.extend(new.into_iter().map(|line| (at, line)));
    }
    let clashes = lost.into_iter().filter(|(_, line)| !line.is_part).filter_map(|(at, line)| {
        let won = all.iter().rfind(|(_, won)| !won.is_part && won.about == line.about)?;
        (!same(&line.text, &won.1.text)).then(|| ((at, line), won.clone()))
    });
    let clashes = clashes.collect();
    (all, clashes)
}

/// A mod's settings file: its game path, and the file.
type Copy<'a> = (&'a str, &'a ModCopy<'a>);

/// The mods' files of each kind, whichever of its two names they have, the lowest first.
fn by_kind<'a>(files: &'a [ModFile<'a>]) -> Vec<(&'static str, Vec<Copy<'a>>)> {
    let of = |kind_: &'static str| {
        let mut found = files.iter().filter(|file| kind(file.path) == Some(kind_)).peekable();
        let first = found.next()?;
        if found.peek().is_none() {
            return Some((kind_, first.copies.iter().map(|copy| (first.path, copy)).collect()));
        }
        // (at two paths: the rules are only in the order of those at one)
        let all = std::iter::once(first).chain(found);
        let mut copies: Vec<Copy> = all.flat_map(|file| file.copies.iter().map(|copy| (file.path, copy))).collect();
        copies.sort_by_key(|(_, copy)| copy.order);
        let order = arrange(copies.len(), |a, b| copies[a].1.over.contains(&copies[b].1.order));
        Some((kind_, order.into_iter().map(|at| copies[at]).collect()))
    };
    KINDS.into_iter().filter_map(of).collect()
}

/// The lines of these files, mod by mod.
fn read(copies: &[Copy]) -> std::io::Result<Vec<Vec<Line>>> {
    copies.iter().map(|(_, copy)| Ok(lines(&text_of(&std::fs::read(&copy.source)?)))).collect()
}

/// The text of these lines, section by section.
fn text(all: &[Said]) -> Vec<u8> {
    let mut sections: Vec<(&str, Vec<&str>)> = Vec::new();
    for (_, line) in all {
        match sections.iter_mut().find(|(name, _)| name.eq_ignore_ascii_case(&line.section)) {
            Some((_, lines)) => lines.push(&line.text),
            None => sections.push((&line.section, vec![&line.text])),
        }
    }
    let mut text = "; Made by Stroma from the settings of the mods that are on.\r\n".to_owned();
    for (name, lines) in sections {
        text.extend(["\r\n[", name, "]\r\n"]);
        for line in lines {
            text.extend([line, "\r\n"]);
        }
    }
    // (the engine takes a text without the mark for an old editor's)
    if text.is_ascii() {
        text.into_bytes()
    } else {
        [b"\xEF\xBB\xBF", text.as_bytes()].concat()
    }
}

/// Packs the settings the mods bring into one file for the game.
pub fn make(files: &[ModFile], making: &mut Making) {
    let mut packed: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut unread = |from: &str, path: &str, e: std::io::Error| {
        making.notes.push(format!("{from}: {path}: can't be read: {e}"));
    };
    for (kind, copies) in by_kind(files) {
        match read(&copies) {
            Ok(all) => {
                packed.insert(format!("Phoenix/Config/User{kind}.ini"), text(&together(&all).0));
            }
            Err(e) => unread(copies[0].1.from, copies[0].0, e),
        }
    }
    let is_settings = |file: &&ModFile| {
        is_under(file.path, CONFIG)
            && file.path.to_ascii_lowercase().ends_with(".ini")
            && !file.path[CONFIG.len() + 1..].eq_ignore_ascii_case(REWRITTEN)
    };
    for file in files.iter().filter(is_settings) {
        if kind(file.path).is_none() {
            match std::fs::read(file.source()) {
                Ok(bytes) => {
                    packed.insert(file.path.replace('\\', "/"), bytes);
                }
                Err(e) => unread(file.copies[file.copies.len() - 1].from, file.path, e),
            }
        }
        making.unused.extend(file.copies.iter().map(|copy| copy.source.clone()));
    }
    if !packed.is_empty() {
        let content = Content::Bytes(containers::pak_of(&packed.into_iter().collect::<Vec<_>>()));
        making.made.push(Made { path: format!(r"{MODS}\{PACKED}"), content, from: Vec::new() });
    }
}

/// Where the mods' settings contradict each other.
pub fn clashes(files: &[ModFile]) -> Clashes {
    let mut all = Clashes::default();
    for (_, copies) in by_kind(files).into_iter().filter(|(_, copies)| copies.len() > 1) {
        let lines = match read(&copies) {
            Ok(lines) => lines,
            Err(e) => {
                all.unread.push(format!("{}: {e}", copies[0].0));
                continue;
            }
        };
        let side = |at: usize| ClashSide { order: copies[at].1.order, path: copies[at].0.to_owned() };
        all.found.extend(together(&lines).1.into_iter().map(|((at, line), (by, won))| Clash {
            file: copies[0].0.to_owned(),
            at: Some(format!("[{}] {}", line.section, line.text.split('=').next().unwrap_or_default().trim())),
            gets: won.text,
            instead: line.text,
            lost: side(at),
            won: side(by),
            settled: Settled::Later,
            used: None,
        }));
    }
    all
}

/// The settings files the game wouldn't take.
pub fn unfit(files: &[ModFile]) -> Vec<Unfit> {
    let rewritten = files.iter().filter(|file| {
        file.path.rsplit('\\').next().is_some_and(|name| name.eq_ignore_ascii_case(REWRITTEN))
            && file.path.get(..8).is_some_and(|start| start.eq_ignore_ascii_case(r"Phoenix\"))
    });
    let told = |copy: &ModCopy| Unfit {
        order: Some(copy.order),
        file: REWRITTEN.to_owned(),
        why: "is a copy of what the game's own settings menu writes: set it in the game, Stroma doesn't replace yours"
            .to_owned(),
        ..Unfit::default()
    };
    rewritten.flat_map(|file| &file.copies).map(told).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const PATH: &str = r"Phoenix\Config\Engine.ini";

    /// The mods' files at `path`, with what is in each.
    fn with<T>(path: &str, texts: &[&str], then: impl FnOnce(&[ModFile]) -> T) -> T {
        let tmp = tempfile::tempdir().unwrap();
        let copy = |(order, text): (usize, &&str)| {
            let source: PathBuf = tmp.path().join(order.to_string());
            std::fs::write(&source, text).unwrap();
            ModCopy { order, from: "Mod", source, over: &[] }
        };
        then(&[ModFile { path, copies: texts.iter().enumerate().map(copy).collect() }])
    }

    fn made(texts: &[&str]) -> String {
        let lines: Vec<_> = texts.iter().map(|text| lines(text)).collect();
        let text = String::from_utf8(text(&together(&lines).0)).unwrap();
        text.lines().skip(1).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn the_lower_mod_says_a_setting_and_the_rest_stays() {
        let one =
            "[Core.System]\nPaths=../../../Engine/Content\nPaths=%GAMEDIR%Content\n\n[SystemSettings]\n; a note\n\
                   r.A=1\nr.B=1\n[Core.Log]\n+Suppress=A\n";
        let two = "[systemsettings]\nR.B=2\n[Core.Log]\n+Suppress=A\n+Suppress=B\n";
        assert_eq!(made(&[one, two]), "[SystemSettings]|r.A=1|R.B=2|[Core.Log]|+Suppress=A|+Suppress=B");
        assert_eq!(made(&[two, one]), "[Core.Log]|+Suppress=A|+Suppress=B|[SystemSettings]|r.A=1|r.B=1");
    }

    #[test]
    fn a_console_variable_is_one_whatever_its_section() {
        let one = "[SystemSettings]\nr.Fog=0\n[/Script/Engine.Engine]\nSmooth=1\n";
        let two = "[/Script/Engine.RendererSettings]\nr.Fog=1\nSmooth=2\n";
        assert_eq!(
            made(&[one, two]),
            "[/Script/Engine.Engine]|Smooth=1|[/Script/Engine.RendererSettings]|r.Fog=1|Smooth=2"
        );
        // (one mod's own stays as it is, but what it says twice in a section)
        assert_eq!(made(&["[A]\nr.X=1\nr.X=2\n[B]\nr.X=3\n"]), "[A]|r.X=2|[B]|r.X=3");
    }

    #[test]
    fn what_differs_is_a_clash_and_only_that() {
        let texts = ["[S]\nr.A=1\nr.B=1.0\nr.C=0\n", "[S]\nr.A=2\nr.B=1 # saves memory\n", "[S]\nr.A=3\n"];
        let found = with(PATH, &texts, |files| clashes(files).found);
        let told: Vec<_> = found
            .iter()
            .map(|c| (c.at.as_deref().unwrap(), &*c.instead, c.lost.order, &*c.gets, c.won.order))
            .collect();
        assert_eq!(told, [("[S] r.A", "r.A=1", 0, "r.A=3", 2), ("[S] r.A", "r.A=2", 1, "r.A=3", 2)]);
    }

    #[test]
    fn one_kind_by_two_names_is_one() {
        let tmp = tempfile::tempdir().unwrap();
        let of = |path, order: usize, over: &'static [usize], text: &str| {
            let source = tmp.path().join(order.to_string());
            std::fs::write(&source, text).unwrap();
            ModFile { path, copies: vec![ModCopy { order, from: "Mod", source, over }] }
        };
        let gets = |over| {
            let files = [
                of(PATH, 1, &[], "[S]\nr.A=1\nr.B=1\n"),
                of(r"Phoenix\Config\UserEngine.ini", 0, over, "[S]\nr.A=0\nr.C=0\n"),
            ];
            let [(_, copies)] = &by_kind(&files)[..] else { panic!() };
            let made = String::from_utf8(text(&together(&read(copies).unwrap()).0)).unwrap();
            let found = clashes(&files).found;
            assert_eq!(found.len(), 1);
            (made.contains("r.B=1") && made.contains("r.C=0"), found[0].gets.clone())
        };
        assert_eq!(gets(&[]), (true, "r.A=1".to_owned()));
        assert_eq!(gets(&[1]), (true, "r.A=0".to_owned()), "a rule of the user's");
    }

    #[test]
    fn they_are_packed_for_the_game() {
        for (path, inside) in [
            (PATH, "phoenix/config/userengine.ini"),
            (r"Phoenix\Config\UserInput.ini", "phoenix/config/userinput.ini"),
            (r"Phoenix\Config\DefaultInput.ini", "phoenix/config/defaultinput.ini"),
        ] {
            let making = with(path, &["[S]\nr.A=1\n"], |files| {
                let mut making = Making::default();
                make(files, &mut making);
                making
            });
            let [made] = &making.made[..] else { panic!("{making:?}") };
            let Content::Bytes(bytes) = &made.content else { panic!("{made:?}") };
            let tmp = tempfile::tempdir().unwrap();
            let pak = tmp.path().join("a.pak");
            std::fs::write(&pak, bytes).unwrap();
            assert_eq!(containers::read(&pak).unwrap().keys().collect::<Vec<_>>(), [inside]);
        }
    }

    #[test]
    fn the_file_the_game_writes_itself_is_left_out_and_said() {
        with(r"Phoenix\Config\GameUserSettings.ini", &["[S]\na=1\n"], |files| {
            let mut making = Making::default();
            make(files, &mut making);
            assert_eq!(making, Making::default());
            assert_eq!(unfit(files).len(), 1);
        });
    }
}
