//! A game's tools (#65): programs the user runs for it from Stroma, as VS Code's Run and Debug runs launch
//! configurations. They are kept in `<Game>\Tools.toml`, which travels with the library; the game's own exe is always
//! the first tool and isn't written there.
//!
//! A tool's program is written one of three ways, so the file works on another PC: `%GAME%\...` (in the game's
//! install folder, wherever Steam put it on this PC), a path relative to the game's library folder (`Mods\<Mod>\...`,
//! a tool mod's), or a full path (a program installed on its own). A tool that "sees the mods" runs through Stroma's
//! file system as the game does, and what it writes lands in Game Output, or in the mod it was given as its output
//! (#56); one that doesn't runs as it is.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use stroma_game_api::{KnownTool, ToolPlace};

use super::check::Judge;
use super::made_with::MadeWith;
use super::GameSetup;
use crate::error::{io, Error, Result};
use crate::files::{self, same_name, Document, FolderName};

/// The tools file's name, in the game's library folder.
pub const FILE: &str = "Tools.toml";
/// How a tool's program in the game's install folder starts.
pub const GAME_PREFIX: &str = "%GAME%";
/// The game's folder of mods, in a tool's arguments (its program and start folder are written relative to the library).
pub const MODS_PREFIX: &str = "%MODS%";

/// One tool, as the window has it (camelCase; the file spells its keys as [`FileTool`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// Its name in the Tools view.
    pub name: String,
    /// The program (see the module comment for the three ways).
    pub exe: String,
    /// What it is given, as a command line writes it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub arguments: String,
    /// The folder it starts in (the same three ways); empty: its own folder.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start_in: String,
    /// It runs through Stroma's file system, seeing the game's folder with the mods.
    #[serde(default = "yes")]
    pub sees_mods: bool,
    /// The mod (its folder name) that what it writes goes into, seeing the mods; empty: Game Output.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
}

const fn yes() -> bool {
    true
}

/// A [`Tool`] as `Tools.toml` writes it (kebab-case keys, as every file of Stroma's).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct FileTool {
    name: String,
    exe: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    arguments: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    start_in: String,
    #[serde(default = "yes")]
    sees_mods: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    output: String,
}

impl From<FileTool> for Tool {
    fn from(t: FileTool) -> Self {
        let FileTool { name, exe, arguments, start_in, sees_mods, output } = t;
        Self { name, exe, arguments, start_in, sees_mods, output }
    }
}

impl From<Tool> for FileTool {
    fn from(t: Tool) -> Self {
        let Tool { name, exe, arguments, start_in, sees_mods, output } = t;
        Self { name, exe, arguments, start_in, sees_mods, output }
    }
}

/// `Tools.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct ToolsFile {
    #[serde(default, rename = "tool")]
    tools: Vec<FileTool>,
}

impl Document for ToolsFile {
    const HEADER: &'static str =
        "This game's tools: programs Stroma runs for it from the Tools view (the game itself is always
the first one and isn't listed here). Edit it while Stroma is closed.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("name", "Its name in the Tools view."),
        (
            "exe",
            "The program: %GAME%\\... in the game's own folder (wherever it is installed on this PC), a path in this
game's library folder (Mods\\<Mod>\\...), or a full path.",
        ),
        ("arguments", "What it is given, as on a command line; %GAME% is the game's folder."),
        ("start-in", "The folder it starts in, written the same ways; left out: the program's own folder."),
        (
            "sees-mods",
            "true: it sees the game's folder with the mods, and what it writes goes to Game Output (as the game).
false: it runs as it is.",
        ),
        (
            "output",
            "The mod (its folder name) that what it writes goes into, when it sees the mods; left out: Game Output.",
        ),
    ];
}

/// The game's tools, in the order they are listed (the game's own not among them). A broken file is an error: it is
/// the user's work.
pub fn tools(setup: &GameSetup) -> Result<Vec<Tool>> {
    Ok(ToolsFile::read(&setup.dir.join(FILE))?.unwrap_or_default().tools.into_iter().map(Tool::from).collect())
}

/// Writes the game's tools.
pub fn save(setup: &GameSetup, tools: &[Tool]) -> Result<()> {
    for tool in tools {
        if tool.name.trim().is_empty() || tool.exe.trim().is_empty() {
            return Err(Error::refused("Tool", &tool.name, "it needs a name and a program"));
        }
    }
    ToolsFile { tools: tools.iter().cloned().map(FileTool::from).collect() }.write(&setup.dir.join(FILE))
}

/// The one of the `known` tools that the program `exe` is.
pub fn known_as<'a>(known: &'a [KnownTool], exe: &str) -> Option<&'a KnownTool> {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    known.iter().find(|k| k.programs.iter().any(|p| same_name(p, file)))
}

/// The finished mod that a known tool makes in a folder of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Makes {
    pub folder: PathBuf,
    /// The file in it that only a finished run leaves.
    pub last: Option<String>,
    /// It makes it from the start each time.
    pub anew: bool,
}

/// What the tool at `exe` [`Makes`]; None: it is no `known` tool that does.
pub fn makes(known: &[KnownTool], exe: &Path) -> Option<Makes> {
    let known = known_as(known, &exe.to_string_lossy())?;
    let folder = exe.parent()?.join(known.makes.as_ref()?);
    Some(Makes { folder, last: known.last.clone(), anew: known.anew })
}

/// The mod that the finished mod of `tool` becomes: the one chosen for what it writes, else one named after it. That
/// mod is replaced whole, so not one that another tool of the `list` writes into, or that the tool itself is in.
pub fn made_into(list: &[Tool], tool: &Tool) -> String {
    let shared = list.iter().any(|t| !same_name(&t.name, &tool.name) && same_name(&t.output, &tool.output));
    if tool.output.is_empty() || shared || is_in(&tool.exe, &tool.output) {
        return format!("{} Output", tool.name);
    }
    tool.output.clone()
}

/// Whether the program written as `exe` is one of the mod `name`'s files.
fn is_in(exe: &str, name: &str) -> bool {
    let mut parts = exe.split(['\\', '/']);
    parts.next().is_some_and(|mods| same_name(mods, "Mods")) && parts.next().is_some_and(|own| same_name(own, name))
}

impl Makes {
    /// Where its folder waits while the tool makes a new one.
    fn aside(&self) -> PathBuf {
        let mut name = self.folder.file_name().unwrap_or_default().to_owned();
        name.push(" (before)");
        self.folder.with_file_name(name)
    }

    /// Moves what an earlier run left in the folder out of the way, as the tool would only write over a part of it. Of
    /// two, the one that is whole is kept.
    pub fn set_aside(&self) -> Result<()> {
        if !super::mod_files::has_files(&self.folder) {
            return Ok(());
        }
        let aside = self.aside();
        let whole = self.last.as_ref().is_none_or(|last| self.folder.join(last).is_file());
        if aside.is_dir() && !whole {
            return std::fs::remove_dir_all(&self.folder).map_err(io("clear", &self.folder));
        }
        if aside.is_dir() {
            std::fs::remove_dir_all(&aside).map_err(io("clear", &aside))?;
        }
        std::fs::rename(&self.folder, &aside).map_err(io("set aside", &self.folder))
    }

    /// The run is over: what was set aside goes when the new one is `whole`, and comes back when there is none.
    pub fn run_ended(&self, whole: bool) {
        let aside = self.aside();
        if !aside.is_dir() {
            return;
        }
        let done = if whole {
            std::fs::remove_dir_all(&aside)
        } else if super::mod_files::has_files(&self.folder) {
            return; // (half a one: the last whole one stays beside it)
        } else {
            let _ = std::fs::remove_dir_all(&self.folder); // (at most empty folders)
            std::fs::rename(&aside, &self.folder)
        };
        if let Err(e) = done {
            log::warn!("{} can't be put in order: {e}", aside.display());
        }
    }
}

/// Puts the finished mod in `made` (see [`makes`]) among the mods as `name`: a new one, or in the place of the one of that
/// name, which goes to the Recycle Bin. The folder is gone then, and the tool's own files go into that mod from now on.
/// Whether it is new.
pub fn take_made(setup: &GameSetup, tool: &str, made: &Path, name: &FolderName, judge: Judge) -> Result<bool> {
    let mut list = tools(setup)?;
    if list.iter().any(|t| same_name(&t.name, tool) && is_in(&t.exe, name)) {
        return Err(Error::refused("Tool", tool, format!("{name} is the mod it is in itself")));
    }
    let new = !setup.has_mod(name);
    let staged = setup.stage_own_folder(made, judge)?;
    if let Some(trouble) = &staged.look().trouble {
        return Err(Error::refused("Tool", tool, format!("the mod it made is no use to the game. {}", trouble.why)));
    }
    setup.finish(staged, name, false)?;
    if let Some(made) = MadeWith::take(setup, tool) {
        setup.edit_mod_info(name, |info| info.made_with = Some(made))?;
    }
    if let Some(tool) = list.iter_mut().find(|t| same_name(&t.name, tool)).filter(|t| !same_name(&t.output, name)) {
        tool.output = name.to_string();
        save(setup, &list)?;
    }
    // (the mod is in: what stays of the folder would be offered again, no more)
    if let Err(e) = std::fs::remove_dir_all(made) {
        log::warn!("{} can't be cleared: {e}", made.display());
    }
    log::info!("{tool}: what it made is the mod {name} now");
    Ok(new)
}

/// The tool the program written as `exe` is: a `known` one with its name and arguments, else named after its file.
/// Whether it is known.
pub fn of_program(known: &[KnownTool], exe: String) -> (Tool, bool) {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(&exe);
    let found = known_as(known, &exe);
    let name = found.map_or_else(|| file.rsplit_once('.').map_or(file, |(stem, _)| stem), |k| &k.name).to_owned();
    let tool = Tool {
        name,
        exe,
        arguments: found.map_or_default(|k| k.arguments.clone()),
        start_in: String::new(),
        sees_mods: true,
        output: String::new(),
    };
    (tool, found.is_some())
}

/// The `known` tools among the mod `name`'s files, each by the first of its programs that is there.
fn known_in(setup: &GameSetup, known: &[KnownTool], name: &str) -> Result<Vec<Tool>> {
    let all = files::files_in(&setup.mods_dir().join(name))?;
    // (the one furthest up: xEdit keeps a second copy in a folder without its scripts)
    let named = |k: &KnownTool| {
        let rank = |path: &Path| {
            let name = path.file_name()?.to_string_lossy();
            Some((path.components().count(), k.programs.iter().position(|p| same_name(p, &name))?))
        };
        all.iter().filter_map(|(path, _)| Some((rank(path)?, path))).min().map(|(_, path)| path)
    };
    let programs = known.iter().filter_map(named);
    // (in the library, never in the game's folder: no game folder needed)
    Ok(programs.map(|path| of_program(known, written(setup, Path::new(""), path)).0).collect())
}

/// The archive's folder with the program of one of the `known` tools that stay in a folder of their own; None: it has none.
pub fn own_folder(known: &[KnownTool], files: &[super::mod_files::FileView]) -> Option<String> {
    let is_one = |file: &str| {
        let mut all = known.iter().filter(|k| k.place == ToolPlace::Own).flat_map(|k| &k.programs);
        all.any(|p| same_name(p, file))
    };
    let folders = files.iter().filter(|f| !f.dir).filter_map(|f| {
        let (folder, file) = f.path.rsplit_once('\\').unwrap_or(("", &f.path));
        is_one(file).then_some(folder)
    });
    folders.min_by_key(|folder| folder.split('\\').count() - usize::from(folder.is_empty())).map(str::to_owned)
}

/// The `known` tools the mod `name` brought join the game's tools; the names of those that weren't there yet.
pub fn add_known(setup: &GameSetup, known: &[KnownTool], name: &str) -> Result<Vec<String>> {
    if known.is_empty() {
        return Ok(Vec::new());
    }
    let mut list = tools(setup)?;
    let mut added = Vec::new();
    for mut tool in known_in(setup, known, name)? {
        if list.iter().any(|t| same_name(&t.exe, &tool.exe)) {
            continue;
        }
        let (base, mut n) = (tool.name.clone(), 2);
        while list.iter().any(|t| same_name(&t.name, &tool.name)) {
            tool.name = format!("{base} {n}");
            n += 1;
        }
        added.push(tool.name.clone());
        list.push(tool);
    }
    if !added.is_empty() {
        save(setup, &list)?;
    }
    Ok(added)
}

/// The `known` tools installed on this PC that aren't among the game's yet; `game` is its install folder.
pub fn installed(setup: &GameSetup, known: &[KnownTool], game: &Path) -> Result<Vec<Tool>> {
    let list = tools(setup)?;
    let place = |path: &String| {
        let (root, rest) = path.split_once('\\')?;
        let root = if root == GAME_PREFIX { game.to_owned() } else { crate::desktop::known_folder(root)? };
        Some(root.join(rest)).filter(|exe| exe.is_file())
    };
    let there = known.iter().filter_map(|k| k.installed.iter().find_map(place));
    let there = there.map(|exe| of_program(known, written(setup, game, &exe)).0);
    Ok(there.filter(|tool| !list.iter().any(|t| same_name(&t.exe, &tool.exe))).collect())
}

/// What a tool is given: its `arguments` split, with the game's folder and that of its mods where they name them.
pub fn arguments(setup: &GameSetup, tool: &Tool, game: &Path) -> Vec<String> {
    let (folder, mods) = (game.to_string_lossy(), setup.mods_dir());
    let (folder, mods) = (folder.trim_end_matches('\\'), mods.to_string_lossy());
    let given = split_arguments(&tool.arguments).into_iter();
    given.map(|a| a.replace(GAME_PREFIX, folder).replace(MODS_PREFIX, &mods)).collect()
}

/// `text` with each mention of the folder `dir` as `new`, whatever its slashes and case; not of one whose name goes on.
pub fn with_path(text: &str, dir: &str, new: &str) -> String {
    let dir = dir.trim_end_matches(['\\', '/']);
    let same = |a: u8, b: u8| a.eq_ignore_ascii_case(&b) || (matches!(a, b'\\' | b'/') && matches!(b, b'\\' | b'/'));
    let (mut out, mut rest) = (String::new(), text);
    while let Some(first) = rest.chars().next() {
        let bytes = rest.as_bytes();
        let named = !dir.is_empty()
            && bytes.len() >= dir.len()
            && bytes.iter().zip(dir.as_bytes()).all(|(a, b)| same(*a, *b))
            && match bytes.get(dir.len()) {
                None | Some(b'\\' | b'/' | b'"') => true,
                // (in quotes, a space is part of the name: "Body 2")
                Some(b' ') => out.matches('"').count() % 2 == 0,
                Some(_) => false,
            };
        if named {
            out.push_str(new);
            rest = &rest[dir.len()..];
        } else {
            out.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    out
}

/// A mod renamed `old` -> `new`: the tools that name it (a program or start folder in it, their arguments, or it as their output) name
/// the new one. The file is written only when something changed.
pub fn rename_mod(setup: &GameSetup, old: &str, new: &str) -> Result<()> {
    let mut list = tools(setup)?;
    let (from, to) = (format!("{}\\{old}", super::MODS_DIR), format!("{}\\{new}", super::MODS_DIR));
    let moved = |path: &mut String| {
        // (`get`: the cut may fall inside a letter of more than one byte, in another path)
        let inside = path.get(..from.len()).is_some_and(|head| head.eq_ignore_ascii_case(&from))
            && matches!(path.as_bytes().get(from.len()), None | Some(b'\\' | b'/'));
        if inside {
            *path = format!("{to}{}", &path[from.len()..]);
        }
        inside
    };
    let mut changed = false;
    for tool in &mut list {
        changed |= moved(&mut tool.exe);
        changed |= moved(&mut tool.start_in);
        let [from, to] = [old, new].map(|name| format!("{MODS_PREFIX}\\{name}"));
        let arguments = with_path(&tool.arguments, &from, &to);
        changed |= arguments != tool.arguments;
        tool.arguments = arguments;
        if tool.output.eq_ignore_ascii_case(old) {
            new.clone_into(&mut tool.output);
            changed = true;
        }
    }
    if changed {
        save(setup, &list)?;
    }
    Ok(())
}

/// Where `path` (a tool's program or start-in folder) is on this PC: `game` is the game's install folder.
pub fn resolve(setup: &GameSetup, game: &Path, path: &str) -> PathBuf {
    let path = path.trim();
    let after_prefix = path
        .get(..GAME_PREFIX.len())
        .filter(|head| head.eq_ignore_ascii_case(GAME_PREFIX))
        .map(|_| path[GAME_PREFIX.len()..].trim_start_matches(['\\', '/']));
    match after_prefix {
        Some(inside) => game.join(inside),
        None if Path::new(path).is_absolute() => PathBuf::from(path),
        None => setup.dir.join(path),
    }
}

/// How `path` (a program picked on this PC) is written in the tools file: in the game's install folder as
/// `%GAME%\...`, in the game's library folder relative to it, else in full.
pub fn written(setup: &GameSetup, game: &Path, path: &Path) -> String {
    let inside = |base: &Path| {
        let (path, base) = (path.to_string_lossy(), base.to_string_lossy());
        let base = base.trim_end_matches('\\');
        (path.len() > base.len()
            && path.as_bytes()[base.len()] == b'\\'
            && path[..base.len()].eq_ignore_ascii_case(base))
        .then(|| path[base.len() + 1..].to_owned())
    };
    if let Some(rest) = inside(game) {
        format!("{GAME_PREFIX}\\{rest}")
    } else if let Some(rest) = inside(&setup.dir) {
        rest
    } else {
        path.to_string_lossy().into_owned()
    }
}

/// A command line's arguments split as Windows programs split theirs (`CommandLineToArgvW`'s rules, simplified):
/// spaces separate, double quotes group, `\"` is a quote.
pub fn split_arguments(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut any) = (false, false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
                any = true;
            }
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut current));
                    any = false;
                }
            }
            c => {
                current.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Vec<KnownTool> {
        let one = |name: &str, programs: &[&str], arguments: &str| KnownTool {
            name: name.into(),
            programs: programs.iter().map(ToString::to_string).collect(),
            arguments: arguments.into(),
            place: ToolPlace::Own,
            installed: vec![format!(r"%GAME%\{}", programs[0])],
            makes: (name == "Sort").then(|| "Sort_Output".into()),
            last: None,
            anew: false,
            reads: Vec::new(),
        };
        vec![one("Edit", &["Edit64.exe", "Edit.exe"], r#"-x -D:"%GAME%\Data""#), one("Sort", &["Sort.exe"], "")]
    }

    #[test]
    fn a_known_program_gets_its_name_and_arguments() {
        let (tool, is_known) = of_program(&known(), r"Mods\A\bin\EDIT.exe".into());
        assert!(is_known);
        assert_eq!((tool.name.as_str(), tool.sees_mods), ("Edit", true));
        let setup = GameSetup::at("D:\\StromaLibrary\\A Game");
        assert_eq!(arguments(&setup, &tool, Path::new(r"C:\A Game")), ["-x", r"-D:C:\A Game\Data"]);
        let (tool, is_known) = of_program(&known(), r"Mods\A\My.Tool.exe".into());
        assert_eq!((tool.name.as_str(), tool.arguments.as_str(), is_known), ("My.Tool", "", false));
    }

    #[test]
    fn a_new_mods_known_tools_join_the_list_once() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        crate::testing::files(
            &setup.mods_dir(),
            &[("Tools\\Edit.exe", ""), ("Tools\\x\\Edit64.exe", ""), ("Tools\\Sort.exe", ""), ("Tools\\Other.exe", "")],
        );
        save(&setup, &[tool("sort", r"C:\Mine\Sort.exe")]).unwrap();
        assert_eq!(add_known(&setup, &known(), "Tools").unwrap(), ["Edit", "Sort 2"]);
        let list: Vec<_> = tools(&setup).unwrap().into_iter().map(|t| t.exe).collect();
        assert_eq!(list, [r"C:\Mine\Sort.exe", r"Mods\Tools\Edit.exe", r"Mods\Tools\Sort.exe"]);
        assert_eq!(add_known(&setup, &known(), "Tools").unwrap(), [""; 0], "(there already)");
    }

    #[test]
    fn what_a_tool_made_becomes_a_mod_and_the_next_one_takes_its_place() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        save(&setup, &[tool("Sort", r"Mods\Sort\Sort.exe"), tool("Edit", r"Mods\Sort\Edit.exe")]).unwrap();
        let exe = setup.mods_dir().join("Sort").join("SORT.exe");
        assert_eq!(makes(&known(), &exe.with_file_name("Edit.exe")), None);
        let made = makes(&known(), &exe).unwrap().folder;
        assert_eq!(made, setup.mods_dir().join("Sort").join("Sort_Output"));
        let name = FolderName::new("Sort Output").unwrap();
        for (file, new) in [("a.txt", true), ("b.txt", false)] {
            crate::testing::files(&made, &[(file, "x")]);
            assert_eq!(take_made(&setup, "Sort", &made, &name, Judge::default()).unwrap(), new);
            let files: Vec<_> = setup.mod_files("Sort Output").unwrap().into_iter().map(|f| f.path).collect();
            assert_eq!(files, [file], "the last run's are gone");
            assert!(!made.exists());
            assert_eq!(tools(&setup).unwrap()[0].output, "Sort Output");
        }
        // (nothing the game reads: the mod there stays, and so does the folder)
        std::fs::create_dir_all(&made).unwrap();
        assert!(take_made(&setup, "Sort", &made, &name, Judge::default()).is_err());
        assert_eq!((made.exists(), setup.mod_files("Sort Output").unwrap().len()), (true, 1));
    }

    #[test]
    fn what_a_tool_made_never_takes_the_place_of_a_mod_that_holds_more() {
        let of = |name: &str, exe: &str, output: &str| Tool { output: output.into(), ..tool(name, exe) };
        let list = [
            of("TexGen", r"Mods\DynDOLOD\TexGen.exe", "LOD"),
            of("DynDOLOD", r"Mods\DynDOLOD\DynDOLOD.exe", "lod"),
            of("Sort", r"Mods\Sort\Sort.exe", "sort"),
            of("Edit", r"C:\Edit\Edit.exe", "Edits"),
            of("New", r"Mods\New\New.exe", ""),
        ];
        let into: Vec<_> = list.iter().map(|tool| made_into(&list, tool)).collect();
        assert_eq!(into, ["TexGen Output", "DynDOLOD Output", "Sort Output", "Edits", "New Output"]);

        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&setup.mods_dir(), &[("Sort\\Sort.exe", ""), ("Sort\\Sort_Output\\a.txt", "")]);
        save(&setup, &list[2..3]).unwrap();
        let made = setup.mods_dir().join("Sort\\Sort_Output");
        assert!(take_made(&setup, "Sort", &made, &FolderName::new("Sort").unwrap(), Judge::default()).is_err());
        assert!(setup.mods_dir().join("Sort\\Sort.exe").is_file() && made.is_dir());
    }

    #[test]
    fn what_an_earlier_run_left_is_out_of_the_way_of_the_next() {
        let tmp = tempfile::tempdir().unwrap();
        let makes = Makes { folder: tmp.path().join("Out"), last: Some("done.esp".into()), anew: true };
        let there = || {
            let mut files: Vec<_> = files::files_in(tmp.path()).unwrap().into_iter().collect();
            files.sort_by(|a, b| a.0.cmp(&b.0));
            files
                .into_iter()
                .map(|(p, _)| p.strip_prefix(tmp.path()).unwrap().display().to_string())
                .collect::<Vec<_>>()
        };
        let run = |made: &[&str]| {
            makes.set_aside().unwrap();
            assert!(!makes.folder.exists());
            crate::testing::files(&makes.folder, &made.iter().map(|name| (*name, "")).collect::<Vec<_>>());
            makes.run_ended(made.contains(&"done.esp"));
        };
        run(&["old.dds", "done.esp"]);
        run(&[]);
        assert_eq!(there(), [r"Out\done.esp", r"Out\old.dds"], "a run that made nothing: the last one is back");
        run(&["half.dds"]);
        run(&["half 2.dds"]);
        assert_eq!(
            there(),
            [r"Out\half 2.dds", r"Out (before)\done.esp", r"Out (before)\old.dds"],
            "the whole one is kept"
        );
        run(&["new.dds", "done.esp"]);
        assert_eq!(there(), [r"Out\done.esp", r"Out\new.dds"]);
    }

    #[test]
    fn a_tools_own_folder_is_the_one_furthest_up() {
        let folder = |paths: &[&str], known: &[KnownTool]| {
            let tmp = tempfile::tempdir().unwrap();
            crate::testing::files(tmp.path(), &paths.iter().map(|p| (*p, "")).collect::<Vec<_>>());
            own_folder(known, &super::super::mod_files::list(tmp.path(), &[]).unwrap())
        };
        assert_eq!(folder(&[r"E 1\More\Edit64.exe", r"E 1\Edit.exe"], &known()).as_deref(), Some("E 1"));
        assert_eq!(folder(&["Sort.exe", r"a\Edit.exe"], &known()).as_deref(), Some(""));
        assert_eq!(folder(&["Other.exe"], &known()), None);
        let of_the_game: Vec<_> = known().into_iter().map(|k| KnownTool { place: ToolPlace::Game, ..k }).collect();
        assert_eq!(folder(&["Sort.exe"], &of_the_game), None);
    }

    #[test]
    fn an_installed_tool_is_offered_until_it_is_in_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let (setup, game) = (GameSetup::at(tmp.path().join("Library")), tmp.path().join("Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&game, &[("Sort.exe", "")]);
        let found = installed(&setup, &known(), &game).unwrap();
        assert_eq!(found.iter().map(|t| t.exe.as_str()).collect::<Vec<_>>(), [r"%GAME%\Sort.exe"]);
        save(&setup, &found).unwrap();
        assert_eq!(installed(&setup, &known(), &game).unwrap(), []);
    }

    fn tool(name: &str, exe: &str) -> Tool {
        Tool {
            name: name.into(),
            exe: exe.into(),
            arguments: String::new(),
            start_in: String::new(),
            sees_mods: true,
            output: String::new(),
        }
    }

    #[test]
    fn a_renamed_mod_is_followed_by_the_tools_naming_it() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path());
        let mut editor = tool("Editor", "Mods\\CyberCAT\\CyberCAT.exe");
        editor.start_in = "mods\\cybercat".into();
        editor.output = "CyberCAT".into();
        // (the length of "Mods\\CyberCAT" ends inside a letter of this one)
        let abroad = tool("Abroad", "D:\\aПрограммы\\x.exe");
        assert!(!abroad.exe.is_char_boundary("Mods\\CyberCAT".len()));
        let list = vec![editor, tool("Other", "Mods\\CyberCAT Extra\\x.exe"), abroad];
        save(&setup, &list).unwrap();
        rename_mod(&setup, "CyberCAT", "Save Editor").unwrap();
        let now = tools(&setup).unwrap();
        assert_eq!(now[0].exe, "Mods\\Save Editor\\CyberCAT.exe");
        assert_eq!(now[0].start_in, "Mods\\Save Editor");
        assert_eq!(now[0].output, "Save Editor");
        assert_eq!(now[1..], list[1..], "another mod whose name starts the same stays");
    }

    #[test]
    fn tools_are_kept_readable_in_the_games_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path());
        assert!(tools(&setup).unwrap().is_empty(), "no file: no tools");
        let mut editor = tool("Save Editor", "Mods\\CyberCAT\\CyberCAT.exe");
        editor.arguments = "--profile \"My Saves\"".into();
        editor.sees_mods = false;
        let list = vec![tool("WolvenKit", "C:\\Tools\\WolvenKit\\WolvenKit.exe"), editor];
        save(&setup, &list).unwrap();
        assert_eq!(tools(&setup).unwrap(), list);
        let text = std::fs::read_to_string(tmp.path().join(FILE)).unwrap();
        assert!(text.starts_with("# This game's tools"), "a commented header");
        assert!(text.contains("# Its name in the Tools view."), "notes above the settings");
        assert!(!text.contains("start-in"), "an empty start folder is left out");
        let one = "[[tool]]\nname = \"x\"\nexe = \"x.exe\"\n";
        std::fs::write(tmp.path().join(FILE), one).unwrap();
        assert!(tools(&setup).unwrap()[0].sees_mods, "seeing the mods is the default");
        assert!(save(&setup, &[tool(" ", "x.exe")]).is_err(), "a tool needs a name");
    }

    #[test]
    fn a_tools_program_is_found_on_this_pc_and_written_to_travel() {
        let setup = GameSetup::at("D:\\StromaLibrary\\Cyberpunk 2077");
        let game = Path::new("C:\\Steam\\steamapps\\common\\Cyberpunk 2077");
        let resolved = |p: &str| resolve(&setup, game, p).to_string_lossy().into_owned();
        assert_eq!(
            resolved("%GAME%\\bin\\x64\\x.exe"),
            "C:\\Steam\\steamapps\\common\\Cyberpunk 2077\\bin\\x64\\x.exe"
        );
        assert_eq!(resolved("%game%/tools/y.exe"), "C:\\Steam\\steamapps\\common\\Cyberpunk 2077\\tools/y.exe");
        assert_eq!(resolved("Mods\\Tool\\t.exe"), "D:\\StromaLibrary\\Cyberpunk 2077\\Mods\\Tool\\t.exe");
        assert_eq!(resolved("E:\\Apps\\z.exe"), "E:\\Apps\\z.exe");

        let write = |p: &str| written(&setup, game, Path::new(p));
        assert_eq!(write("C:\\steam\\steamapps\\common\\Cyberpunk 2077\\bin\\x.exe"), "%GAME%\\bin\\x.exe");
        assert_eq!(write("D:\\StromaLibrary\\Cyberpunk 2077\\Mods\\T\\t.exe"), "Mods\\T\\t.exe");
        assert_eq!(
            write("C:\\Steam\\steamapps\\common\\Cyberpunk 2077 Extra\\a.exe"),
            "C:\\Steam\\steamapps\\common\\Cyberpunk 2077 Extra\\a.exe",
            "(a neighbour's name)"
        );
        assert_eq!(write("E:\\Apps\\z.exe"), "E:\\Apps\\z.exe");
    }

    #[test]
    fn arguments_are_split_as_a_command_line() {
        assert_eq!(split_arguments(""), Vec::<String>::new());
        assert_eq!(split_arguments("-a  -b"), ["-a", "-b"]);
        assert_eq!(split_arguments("--dir \"C:\\My Games\" -x"), ["--dir", "C:\\My Games", "-x"]);
        assert_eq!(split_arguments("\"\" end"), ["", "end"], "an empty quoted argument stays");
        assert_eq!(split_arguments("say \\\"hi\\\""), ["say", "\"hi\""]);
    }
}
