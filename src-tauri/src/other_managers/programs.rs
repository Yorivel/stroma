//! The programs of another manager's setup (Mod Organizer 2's executables), as tools of the game (`crate::library::tools`).
//!
//! - One in a mod's folder there is the copy that came along. Paths in its arguments follow it, so nothing it writes ends
//!   up in the other manager's folders. Where one can't be followed, the program is left out and named.
//! - The game itself, what starts it (SKSE, the launcher) and the other manager's own helpers aren't tools.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use stroma_game_api::{GamePlugin, Start};

use super::Target;
use crate::error::Result;
use crate::files::{self, name_key, same_name, FolderName};
use crate::library::tools::{self, GAME_PREFIX};
use crate::library::GameSetup;

/// A program of a setup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OtherProgram {
    /// Its name there.
    pub name: String,
    /// The program.
    pub exe: PathBuf,
    /// What it is given, as on a command line.
    pub arguments: String,
    /// The folder it starts in.
    pub start_in: Option<PathBuf>,
    /// The mod (its id) that what it writes goes into.
    pub output: Option<String>,
}

/// The programs of a setup.
#[derive(Debug, Clone, Default)]
pub struct OtherPrograms {
    /// They, in their order.
    pub list: Vec<OtherProgram>,
    /// The folder the setup's mods are in.
    pub mods_dir: PathBuf,
    /// The manager's own folders: a program that names one of them can't be brought along as it is.
    pub own_dirs: Vec<PathBuf>,
}

/// Where the setup's folders are in Stroma.
struct Moved<'a> {
    game: &'a GameSetup,
    folder: &'a Path,
    mods_dir: &'a Path,
    names: &'a HashMap<&'a str, FolderName>,
    /// The folder a mod of the setup starts in (`Data`).
    start: Option<&'a str>,
}

impl Moved<'_> {
    /// The folder of the mod `name`, as a mod of the setup has it: where its files start.
    fn mod_dir(&self, name: &FolderName) -> PathBuf {
        let dir = self.game.mods_dir().join(name);
        self.start.map_or_else(|| dir.clone(), |start| dir.join(start))
    }

    /// The copy of the program `exe`, which is in a mod there; it is where an install puts it (`Data\Tools\a.exe`).
    fn program(&self, exe: &Path) -> Option<PathBuf> {
        let inside = below(exe, self.mods_dir)?;
        let (id, path) = inside.split_once('\\')?;
        let name = self.names.iter().find(|(known, _)| same_name(known, id))?.1;
        let ends_so =
            |file: &Path, end: &str| name_key(&file.to_string_lossy()).ends_with(&name_key(&format!("\\{end}")));
        let all = files::files_in(&self.game.mods_dir().join(name)).ok()?;
        let found = |end: &str| {
            all.iter().map(|(file, _)| file).filter(|f| ends_so(f, end)).min_by_key(|f| f.components().count()).cloned()
        };
        // (without its first folder: `Root\`, `Data\`)
        found(path).or_else(|| found(path.split_once('\\')?.1))
    }

    /// `text` with the folders in it that are elsewhere now.
    fn arguments(&self, text: &str) -> String {
        let mut text = with_path(text, self.folder, GAME_PREFIX);
        for (id, name) in self.names {
            text = with_path(&text, &self.mods_dir.join(id), &self.mod_dir(name).to_string_lossy());
        }
        text
    }

    /// The folders of the mods that `text` names, where they are now.
    fn named(&self, text: &str) -> Vec<PathBuf> {
        let is_named = |id: &str| with_path(text, &self.mods_dir.join(id), "") != text;
        self.names.iter().filter(|(id, _)| is_named(id)).map(|(_, name)| self.mod_dir(name)).collect()
    }
}

/// `path` without the folder `dir` it is in, whatever its slashes and case.
fn below(path: &Path, dir: &Path) -> Option<String> {
    let text = |path: &Path| path.to_string_lossy().replace('/', "\\");
    let (path, dir) = (text(path), text(dir));
    let dir = dir.trim_end_matches('\\');
    let inside = path.get(..dir.len()).is_some_and(|start| same_name(start, dir));
    path.get(dir.len()..).filter(|_| inside)?.strip_prefix('\\').map(str::to_owned)
}

/// `text` with each mention of the folder `dir` as `new`, whatever its slashes and case; not of one whose name goes on.
fn with_path(text: &str, dir: &Path, new: &str) -> String {
    let dir = dir.to_string_lossy();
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

/// Whether `exe` starts the game in `folder`, or is a helper of the manager's own.
fn is_no_tool(plugin: Option<&dyn GamePlugin>, exe: &Path, folder: &Path) -> bool {
    let file = exe.file_name().unwrap_or_default().to_string_lossy();
    if same_name(&file, "Explorer++.exe") {
        return true;
    }
    let starts = plugin.is_some_and(|p| {
        let through = if let Start::Exe { through, .. } = p.start() { through } else { &[] };
        let mut through = through.iter().copied().chain([p.game().exe]);
        through.any(|path| path.rsplit('\\').next().is_some_and(|name| same_name(name, &file)))
    });
    starts || (below(exe, folder).is_some() && name_key(&file).contains("launcher"))
}

/// Adds `programs` to the game's tools; the names of those added, and of those that couldn't be brought along.
pub fn bring(
    programs: &OtherPrograms,
    into: &Target,
    folder: &Path,
    names: &HashMap<&str, FolderName>,
) -> Result<(Vec<String>, Vec<String>)> {
    let (mut added, mut left) = (Vec::new(), Vec::new());
    let plugin = into.judge.plugin;
    let known = plugin.map_or(&[][..], |p| p.known_tools());
    let start = plugin.and_then(GamePlugin::mods_start_in);
    let moved = Moved { game: into.game, folder, mods_dir: &programs.mods_dir, names, start };
    let _turn = (into.turn)();
    let mut list = tools::tools(into.game)?;
    for program in &programs.list {
        // (gone there too, or a leftover of its first start)
        if !program.exe.is_file() || is_no_tool(plugin, &program.exe, folder) {
            continue;
        }
        let in_mods = below(&program.exe, &programs.mods_dir).is_some();
        let exe = if in_mods { moved.program(&program.exe) } else { Some(program.exe.clone()) };
        let arguments = moved.arguments(&program.arguments);
        let theirs = |dir: &PathBuf| with_path(&arguments, dir, "") != arguments;
        let Some(exe) = exe.filter(|_| !std::iter::once(&programs.mods_dir).chain(&programs.own_dirs).any(theirs))
        else {
            log::warn!("import: the program {} names a folder that didn't come along", program.name);
            left.push(program.name.clone());
            continue;
        };
        let (mut tool, _) = tools::of_program(known, tools::written(into.game, folder, &windows(&exe)));
        if !arguments.is_empty() {
            tool.arguments = arguments;
        }
        if list.iter().any(|t| same_name(&t.exe, &tool.exe) && t.arguments == tool.arguments) {
            continue;
        }
        let elsewhere = |dir: &&PathBuf| program.exe.parent().is_none_or(|own| !crate::libraries::same_dir(own, dir));
        if let Some(dir) = program.start_in.as_ref().filter(elsewhere) {
            let dir = match below(dir, &programs.mods_dir) {
                Some(_) => PathBuf::from(moved.arguments(&dir.to_string_lossy())),
                None => dir.clone(),
            };
            if dir.is_dir() {
                tool.start_in = tools::written(into.game, folder, &windows(&dir));
            }
        }
        // (an empty mod to write into has no such folder yet, and many tools don't make one)
        files::create_dirs(moved.named(&program.arguments))?;
        let output = program.output.as_ref().and_then(|id| names.iter().find(|(known, _)| same_name(known, id)));
        tool.output = output.map_or_else(String::new, |(_, name)| name.to_string());
        let (base, mut n) = (program.name.clone(), 2);
        tool.name.clone_from(&base);
        while list.iter().any(|t| same_name(&t.name, &tool.name)) {
            tool.name = format!("{base} {n}");
            n += 1;
        }
        added.push(tool.name.clone());
        list.push(tool);
    }
    if !added.is_empty() {
        tools::save(into.game, &list)?;
    }
    Ok((added, left))
}

/// `path` with Windows' own slashes.
fn windows(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().replace('/', "\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_in_arguments_are_found_however_they_are_written() {
        let to = |text: &str| with_path(text, Path::new(r"C:\Mods\Body"), "X");
        assert_eq!(to(r#"-o:"c:/mods/body\out" -d C:\Mods\Body"#), r#"-o:"X\out" -d X"#);
        assert_eq!(to(r#""C:\Mods\Body 2\a""#), r#""C:\Mods\Body 2\a""#);
        assert_eq!(to(r"C:\Mods\Bodyslide é"), r"C:\Mods\Bodyslide é");
        assert_eq!(below(Path::new("c:/mods/BODY/a/b.exe"), Path::new(r"C:\Mods\Body\")).unwrap(), r"a\b.exe");
        assert!(below(Path::new(r"C:\Mods\Body"), Path::new(r"C:\Mods\Body")).is_none());
    }
}
