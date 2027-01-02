//! The settings and menus that lie loose in the game's folder (`bin\config`), which mods bring changed copies of: the game
//! would take one mod's copy whole, with all that it says otherwise or doesn't know yet.
//!
//! - `.ini`: compared with the game's own by section and name. What each mod changes or adds goes in, and what its copy
//!   hasn't stays: the file is mostly one for an earlier version of the game. A name that a section has several times (the
//!   keys of the old controls) is a list: what a mod adds to it goes in, and what it puts something else in place of goes.
//! - the menus (`.xml`): put together as the packed tables are ([`merge_lines`]), where several mods have different copies.
//!
//! Where two mods give one setting different values, the last mod's counts, as with any loose file. The lists of keys are
//! another matter ([`crate::menus`]), and a file the game has none of is one mod's own.

use std::collections::HashMap;
use std::path::Path;

use stroma_game_api::text::{same_value, text_of};
use stroma_game_api::{
    io, is_under, Clash, ClashSide, Clashes, Content, Made, Making, ModCopy, ModFile, Result, Settled,
};

use crate::tables::{as_in, is_sound};
use stroma_red_scripts::merge::{merge_lines, Merged};

const FOLDER: &str = r"bin\config";
/// The game's own files there, by their folders.
const OWN: [(&str, &[&str]); 5] = [
    (
        "base",
        &[
            "audio.ini",
            "dlc.ini",
            "engine.ini",
            "freecamera.ini",
            "gameplay.ini",
            "gc.ini",
            "general.ini",
            "hidden.ini",
            "hud.ini",
            "localization.ini",
            "rendering.ini",
            "resources.ini",
            "visuals.ini",
        ],
    ),
    (r"platform\pc", &["base_hud.ini", "handheld_hud.ini", "platformgameplay.ini", "rendering.ini"]),
    ("r4game", &["ingameconfig.ini", "scenes.ini"]),
    (
        r"r4game\legacy\base",
        &[
            "community.ini",
            "explorations.ini",
            "gameplay.ini",
            "input_azerty.ini",
            "input_qwerty.ini",
            "input_qwertz.ini",
            "override_input_switch2.ini",
        ],
    ),
    (
        r"r4game\user_config_matrix\pc",
        &[
            "audio.xml",
            "display.xml",
            "gameplay.xml",
            "gamma.xml",
            "graphics.xml",
            "hdr.xml",
            "hud.xml",
            "localization.xml",
            "pt_optimization.xml",
        ],
    ),
];

/// Whether several mods' files at `path` are merged.
pub fn is_merged(path: &str) -> bool {
    let Some((folder, name)) =
        path.get(FOLDER.len() + 1..).filter(|_| is_under(path, FOLDER)).and_then(|inside| inside.rsplit_once('\\'))
    else {
        return false;
    };
    let mut own = OWN.iter().filter(|(own, _)| own.eq_ignore_ascii_case(folder)).flat_map(|(_, names)| *names);
    own.any(|own| own.eq_ignore_ascii_case(name))
}

/// A setting: its section and its name, in lower case.
type About = (String, String);

/// A line that says a setting, by its place in the text.
struct Said<'a> {
    at: usize,
    section: &'a str,
    name: &'a str,
    text: &'a str,
}

impl Said<'_> {
    fn about(&self) -> About {
        (self.section.to_lowercase(), self.name.to_lowercase())
    }
}

/// The section that starts in this line.
fn section(line: &str) -> Option<&str> {
    Some(line.trim().strip_prefix('[')?.rsplit_once(']')?.0.trim())
}

/// What the lines of a settings file say, without the comments.
fn said<'a>(lines: &[&'a str]) -> Vec<Said<'a>> {
    let mut here = "";
    let mut all = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let text = line.trim();
        if let Some(name) = section(text) {
            here = name;
        } else if let Some((name, _)) = text.split_once('=').filter(|_| !text.starts_with([';', '#', '/'])) {
            all.push(Said { at, section: here, name: name.trim(), text });
        }
    }
    all
}

/// The settings of a file, each with its lines.
fn by_about<'a, 'b>(all: &'b [Said<'a>]) -> HashMap<About, Vec<&'b Said<'a>>> {
    let mut found: HashMap<About, Vec<&Said>> = HashMap::new();
    for one in all {
        found.entry(one.about()).or_default().push(one);
    }
    found
}

/// A setting to which two mods give different values: what the game gets and from which mod, and what the other one says.
#[derive(Debug, PartialEq, Eq)]
struct Contested {
    /// The section and the name, as the losing mod has them.
    about: String,
    won: (usize, String),
    lost: (usize, String),
}

/// The settings file `game` with what the `mods` change in it, the last of them winning; where they contradict each other;
/// and how many changes of each count.
fn settings(game: &str, mods: &[&str]) -> (String, Vec<Contested>, Vec<usize>) {
    let newline = if game.contains("\r\n") { "\r\n" } else { "\n" };
    let own_lines: Vec<&str> = game.lines().collect();
    let own = said(&own_lines);
    let own_by = by_about(&own);
    let mods_lines: Vec<Vec<&str>> = mods.iter().map(|text| text.lines().collect()).collect();
    let mods_said: Vec<Vec<Said>> = mods_lines.iter().map(|lines| said(lines)).collect();
    let mods_by: Vec<_> = mods_said.iter().map(|all| by_about(all)).collect();
    let mut lines: Vec<Option<String>> = own_lines.iter().map(|line| Some((*line).to_owned())).collect();
    // (each new line with its section)
    let mut added: Vec<(&str, &str)> = Vec::new();
    let (mut contested, mut used) = (Vec::new(), vec![0; mods.len()]);
    let mut done: Vec<About> = Vec::new();
    let has = |all: &[&Said], line: &Said| all.iter().any(|other| same_value(other.text, line.text));
    for one in mods_said.iter().flatten() {
        let about = one.about();
        if done.contains(&about) {
            continue;
        }
        let theirs: Vec<(usize, &[&Said])> =
            mods_by.iter().enumerate().filter_map(|(by, all)| Some((by, &all.get(&about)?[..]))).collect();
        let its = own_by.get(&about).map_or(&[][..], |all| &all[..]);
        done.push(about);
        if its.len() > 1 || theirs.iter().any(|(_, all)| all.len() > 1) {
            let mut new: Vec<&Said> = Vec::new();
            for (by, all) in theirs {
                let more: Vec<&Said> = all.iter().copied().filter(|line| !has(its, line)).collect();
                if more.is_empty() {
                    continue; // (what it hasn't may be newer than it)
                }
                used[by] += 1;
                for gone in its.iter().filter(|line| !has(all, line)) {
                    lines[gone.at] = None;
                }
                for line in more {
                    if !has(&new, line) {
                        new.push(line);
                    }
                }
            }
            added.extend(new.iter().map(|line| (its.first().map_or(line.section, |own| own.section), line.text)));
            continue;
        }
        let changed: Vec<(usize, &Said)> =
            theirs.iter().map(|(by, all)| (*by, all[0])).filter(|(_, line)| !has(its, line)).collect();
        let Some((winner, won)) = changed.last() else { continue };
        for (by, line) in &changed {
            if same_value(line.text, won.text) {
                used[*by] += 1;
            } else {
                contested.push(Contested {
                    about: format!("[{}] {}", line.section, line.name),
                    won: (*winner, won.text.to_owned()),
                    lost: (*by, line.text.to_owned()),
                });
            }
        }
        match its.first() {
            Some(own) => lines[own.at] = Some(won.text.to_owned()),
            None => added.push((won.section, won.text)),
        }
    }
    (put(&own_lines, lines, &added, newline), contested, used)
}

/// The `lines` (those of the game's file `own`, changed or gone) with the `added` ones, each at the end of its section.
fn put(own: &[&str], lines: Vec<Option<String>>, added: &[(&str, &str)], newline: &str) -> String {
    let mut sections: Vec<(&str, Vec<&str>)> = Vec::new();
    for (section, line) in added {
        match sections.iter_mut().find(|(name, _)| name.eq_ignore_ascii_case(section)) {
            Some((_, its)) => its.push(line),
            None => sections.push((section, vec![line])),
        }
    }
    // (behind which of the game's lines each goes)
    let mut behind: HashMap<usize, Vec<&str>> = HashMap::new();
    let mut new = Vec::new();
    for (name, its) in sections {
        let Some(start) = own.iter().position(|line| section(line).is_some_and(|own| own.eq_ignore_ascii_case(name)))
        else {
            new.push((name, its));
            continue;
        };
        let end = own[start + 1..].iter().position(|line| section(line).is_some());
        let end = end.map_or(own.len(), |end| start + 1 + end);
        let last = (start..end).rev().find(|&at| !own[at].trim().is_empty()).unwrap_or(start);
        behind.insert(last, its);
    }
    let mut all: Vec<String> = Vec::new();
    for (at, line) in lines.into_iter().enumerate() {
        all.extend(line);
        all.extend(behind.remove(&at).into_iter().flatten().map(str::to_owned));
    }
    for (name, its) in new {
        all.extend([String::new(), format!("[{name}]")]);
        all.extend(its.into_iter().map(str::to_owned));
    }
    all.join(newline) + newline
}

/// One of the game's files with what the mods change in it.
struct Ready<'a> {
    file: &'a ModFile<'a>,
    /// None: the last mod's copy is used as it is.
    bytes: Option<Vec<u8>>,
    clashes: Vec<Clash>,
}

/// The mods' `file` put together with the game's own. None: it isn't one of those, or there is nothing to put together.
fn ready<'a>(game: &Path, file: &'a ModFile<'a>) -> Result<Option<Ready<'a>>> {
    if !is_merged(file.path) {
        return Ok(None);
    }
    let read = |path: &Path| std::fs::read(path).map_err(io("read", path));
    let texts: Vec<String> = file.copies.iter().map(|copy| Ok(text_of(&read(&copy.source)?))).collect::<Result<_>>()?;
    let source = game.join(file.path);
    let own = if source.is_file() { Some(read(&source)?) } else { None }; // (an earlier version may have no such file)
    let is_menu = file.path.to_ascii_lowercase().ends_with(".xml");
    let side = |at: usize| side(file, &file.copies[at]);
    if let Some(own) = own.as_ref().filter(|_| !is_menu) {
        let (text, contested, used) = settings(&text_of(own), &texts.iter().map(String::as_str).collect::<Vec<_>>());
        let clashes = contested.into_iter().map(|one| Clash {
            file: file.path.to_owned(),
            at: Some(one.about),
            gets: one.won.1,
            instead: one.lost.1,
            lost: side(one.lost.0),
            won: side(one.won.0),
            settled: Settled::Later,
            used: Some(used[one.lost.0]),
        });
        return Ok(Some(Ready { file, bytes: Some(as_in(own, &text)), clashes: clashes.collect() }));
    }
    if texts.iter().all(|text| *text == texts[0]) {
        return Ok(None);
    }
    // (the merge has the one that wins first)
    let first: Vec<&str> = texts.iter().rev().map(String::as_str).collect();
    let merged = own.as_ref().and_then(|own| {
        let own = text_of(own);
        merge_lines(&own, &first, |made| is_sound(made) || !is_sound(&own))
    });
    let bytes = own.as_ref().zip(merged.as_ref()).map(|(own, merged)| as_in(own, &merged.text));
    let merged =
        merged.unwrap_or_else(|| Merged::whole(first.iter().map(|_| String::new()).enumerate().collect::<Vec<_>>()));
    let mut clashes = merged.for_user(file.path, |at| side(texts.len() - 1 - at));
    for clash in &mut clashes {
        clash.settled = Settled::Later;
    }
    Ok(Some(Ready { file, bytes, clashes }))
}

fn side(file: &ModFile, copy: &ModCopy) -> ClashSide {
    ClashSide { order: copy.order, path: file.path.to_owned() }
}

/// Puts the game's settings and menus with what the mods change in them into `making`.
///
/// # Errors
/// A file that can't be read.
pub fn make(game: &Path, files: &[ModFile], making: &mut Making) -> Result<()> {
    for file in files {
        let Some(ready) = ready(game, file)? else { continue };
        making.clashes.extend(ready.clashes);
        if let Some(bytes) = ready.bytes {
            let path = ready.file.path.to_owned();
            making.made.push(Made { path: path.clone(), content: Content::Bytes(bytes), from: vec![path] });
        }
    }
    Ok(())
}

/// Where the mods contradict each other in them.
pub fn clashes(game: &Path, files: &[ModFile]) -> Clashes {
    let mut all = Clashes::default();
    for file in files {
        match ready(game, file) {
            Ok(ready) => all.found.extend(ready.map_or_default(|ready| ready.clashes)),
            Err(e) => all.unread.push(e.to_string()),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = "[Bloom]\r\n; how bright\r\nScale = 1.0\r\nOn=true\r\n\r\n[Fog]\r\nFar=100\r\nNew=1";
    const MENU: &str =
        "<Group>\r\n\t<Var id=\"A\" n=\"1\"/>\r\n\t<Var id=\"B\" n=\"1\"/>\r\n\t<Var id=\"C\"/>\r\n</Group>";

    fn made(mods: &[&str]) -> (String, Vec<Contested>, Vec<usize>) {
        settings(GAME, mods)
    }

    #[test]
    fn each_mods_changes_go_in_and_nothing_goes_out() {
        // (both are copies of an earlier version, which hadn't `New`)
        let one = "[bloom]\nScale=0.5\nOn=TRUE\n[Fog]\nFar=100.0\n";
        let two = "[Bloom]\nScale=1\nOn=true\nTint=2 ; more\n[Fog]\nFar=300\n[Sky]\nBlue=1\n";
        let three = "[Fog]\n;Far=5\nNear=3\n";
        let (text, contested, used) = made(&[one, two, three]);
        assert_eq!(
            text,
            "[Bloom]\r\n; how bright\r\nScale=0.5\r\nOn=true\r\nTint=2 ; more\r\n\r\n[Fog]\r\nFar=300\r\nNew=1\r\nNear=3\
             \r\n\r\n[Sky]\r\nBlue=1\r\n"
        );
        assert_eq!((contested, used), (vec![], vec![1, 3, 1]));
        assert_eq!(made(&[GAME]).0.trim_end(), GAME, "nothing changed");
    }

    #[test]
    fn of_two_values_the_last_mods_counts() {
        let (text, contested, used) =
            made(&["[Bloom]\nScale=2\nOn=false", "[Bloom]\nscale=3\nOn=false", "[Bloom]\nScale=1"]);
        assert_eq!(text, GAME.replace("Scale = 1.0", "scale=3").replace("On=true", "On=false") + "\r\n");
        let expected =
            Contested { about: "[Bloom] Scale".into(), won: (1, "scale=3".into()), lost: (0, "Scale=2".into()) };
        assert_eq!((contested, used), (vec![expected], vec![1, 2, 0]));
    }

    #[test]
    fn a_name_there_several_times_is_a_list() {
        let game = "[Keys]\nF=(Action=Use)\nF=(Action=Take)\nG=(Action=Go)\n";
        // (one more, one in place of another, and an older copy without one of them)
        let one = "[Keys]\nF=(Action=Use)\nF=(Action=Take)\nF=(Action=Look)\n";
        let two = "[Keys]\nF=(Action=Use)\nF=(Action=Drop)\nG=(Action=Go)\nG=(Action=Run)\n";
        let (text, contested, _) = settings(game, &[one, two, "[Keys]\nF=(Action=Take)\n"]);
        let expected = "[Keys]\nF=(Action=Use)\nG=(Action=Go)\nF=(Action=Look)\nF=(Action=Drop)\nG=(Action=Run)\n";
        assert_eq!((text.as_str(), contested), (expected, vec![]));
    }

    #[test]
    fn the_games_file_gets_the_mods_settings_and_menus() {
        let tmp = tempfile::tempdir().unwrap();
        let put = |name: &str, bytes: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let (ini, menu) = (r"bin\config\base\Visuals.ini", r"bin\config\r4game\user_config_matrix\pc\hud.xml");
        // (its encoding stays, whatever the mods have)
        put(ini, &as_in(&[0xFF, 0xFE], GAME));
        put(menu, MENU.as_bytes());
        let copy = |order: usize, name: &str, text: &str| ModCopy {
            order,
            from: "Mod",
            source: put(name, text.as_bytes()),
            over: &[],
        };
        let two = |path, one: &str, two: &str| ModFile {
            path,
            copies: vec![copy(0, &format!("one{}", path.len()), one), copy(1, &format!("two{}", path.len()), two)],
        };
        let of_menu = |from: &str, to: &str| MENU.replace(from, to);
        let files = [
            two(ini, "[Bloom]\nScale=2", "[Bloom]\nScale=3"),
            two(menu, &of_menu("\"A\" n=\"1\"", "\"A\" n=\"2\""), &of_menu("\"B\" n=\"1\"", "\"B\" n=\"3\"")),
            two(r"bin\config\base\modOwn.ini", "[A]\nb=1", "[A]\nb=2"),
        ];
        let mut making = Making::default();
        make(tmp.path(), &files, &mut making).unwrap();
        let [settings, menus] = &making.made[..] else { panic!("{making:?}") };
        let text = |made: &Made| match &made.content {
            Content::Bytes(bytes) => (bytes.starts_with(&[0xFF, 0xFE]), text_of(bytes)),
            other => panic!("{other:?}"),
        };
        assert_eq!(text(settings), (true, GAME.replace("Scale = 1.0", "Scale=3") + "\r\n"));
        let (_, both) = text(menus);
        assert!(both.contains("\"A\" n=\"2\"") && both.contains("\"B\" n=\"3\""), "{both}");
        let told = clashes(tmp.path(), &files).found;
        assert_eq!(told, making.clashes);
        let [clash] = &told[..] else { panic!("{told:?}") };
        assert_eq!((clash.at.as_deref(), clash.won.order, clash.used), (Some("[Bloom] Scale"), 1, Some(0)));
        // (what doesn't go together: the last one's whole file)
        let broken = [two(menu, &of_menu("</Group>", "\t<Var>\r\n</Group>"), &of_menu("\"C\"", "\"D\""))];
        let mut making = Making::default();
        make(tmp.path(), &broken, &mut making).unwrap();
        assert_eq!((making.made.len(), making.clashes.len(), making.clashes[0].at.as_ref()), (0, 1, None));
        assert_eq!(making.clashes[0].won.order, 1);
    }

    #[test]
    fn only_the_games_own_files_are_merged() {
        assert!(
            is_merged(r"bin\config\base\visuals.ini") && is_merged(r"Bin\Config\R4Game\user_config_matrix\pc\HUD.xml")
        );
        for other in
            [r"bin\config\base\autoloot.ini", r"bin\config\visuals.ini", r"bin\config\r4game\hud.xml", "visuals.ini"]
        {
            assert!(!is_merged(other), "{other}");
        }
    }
}
