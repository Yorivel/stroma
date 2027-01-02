//! "Report a Problem..." (#69): what a report about Stroma needs, in one `.zip` the user puts into GitHub's bug form.
//!
//! The reports are public, so the texts go through [`Hidden`] before anybody sees them: the user's folders, the names of
//! Windows' and Nexus Mods' accounts and of the PC, and what could sign somebody in. The user sees each text as it is packed
//! and leaves out what they don't want to send. Nothing is sent from here.

use std::fmt::Write as _;
use std::io::{Seek, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use serde::Serialize;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::error::{io, Error, Result};
use crate::games::steam::SteamApp;
use crate::games::{fits, ManagedGame, Outside};
use crate::library::load_order::{Entry, LoadOrder};
use crate::user_data::settings::Settings;

/// Of a log this much goes in, its end: GitHub takes up to 25 MB, and what went wrong is at the end.
const LOG_BYTES: u64 = 1 << 20;

/// A crash log older than this has nothing to do with what is reported.
const CRASH_DAYS: u64 = 14;

/// One text of the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    /// What it is, for the interface.
    pub id: &'static str,
    /// Its name in the `.zip`.
    pub file: &'static str,
    /// What goes in.
    pub text: String,
}

impl Part {
    /// The part with what was read; what couldn't be is said in its place, as that may be the very problem.
    pub fn new(id: &'static str, file: &'static str, text: Result<String>) -> Self {
        Self { id, file, text: text.unwrap_or_else(|e| format!("This couldn't be read: {e}\n")) }
    }
}

/// What a report doesn't say.
#[derive(Debug, Default)]
pub struct Hidden {
    /// Folders by what stands for them, the longest first.
    folders: Vec<(Vec<char>, String)>,
    /// Names, and what stands for each.
    names: Vec<(Vec<char>, &'static str)>,
}

impl Hidden {
    /// Hides where `folder` is: `label` stands for it.
    pub fn folder(&mut self, folder: &Path, label: &str) {
        let folder = plain(&folder.to_string_lossy().chars().collect::<Vec<_>>());
        let end = folder.iter().rposition(|c| *c != '\\').map_or(0, |at| at + 1);
        if end > 2 {
            self.folders.push((folder[..end].to_vec(), label.to_owned()));
            self.folders.sort_by_key(|(folder, _)| std::cmp::Reverse(folder.len()));
        }
    }

    /// Hides `name` wherever it stands as a word of its own. (One letter is no name: it would take every "a" out.)
    pub fn name(&mut self, name: &str, label: &'static str) {
        let name: Vec<char> = name.trim().chars().collect();
        if name.len() > 1 {
            self.names.push((name, label));
            self.names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        }
    }

    /// `text` without what it must not say.
    pub fn hide(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            let line: Vec<char> = line.replace(r"\\?\", "").chars().collect();
            out.extend(self.without_names(&without_keys(&self.without_folders(&line))));
        }
        out
    }

    fn without_folders(&self, line: &[char]) -> Vec<char> {
        let mut out = Vec::with_capacity(line.len());
        let mut at = 0;
        while at < line.len() {
            let in_word = at > 0 && line[at - 1].is_alphanumeric();
            if in_word || !begins_path(&line[at..]) {
                out.push(line[at]);
                at += 1;
                continue;
            }
            let end = at + path_end(&line[at..]);
            out.extend(self.shown(&plain(&line[at..end])));
            at = end;
        }
        out
    }

    /// The path that `path` starts with (words may follow it), as the report has it.
    fn shown(&self, path: &[char]) -> Vec<char> {
        for (folder, label) in &self.folders {
            if starts_with(path, folder) && path.get(folder.len()).is_none_or(|c| !c.is_alphanumeric()) {
                return label.chars().chain(path[folder.len()..].iter().copied()).collect();
            }
        }
        let last = path.iter().rposition(|c| *c == '\\').map_or(0, |at| at + 1);
        let rest = &path[last..];
        // (a file's name says what it is about; a last folder's says something of the user, also one with a dot in it)
        let is_file = (1..rest.len()).any(|at| rest[at] == '.' && is_known_ending(&rest[at + 1..]));
        let mut shown: Vec<char> = "<folder>".chars().collect();
        if is_file {
            shown.push('\\');
            shown.extend(rest);
        } else if path.last() == Some(&'\n') {
            shown.push('\n');
        }
        shown
    }

    fn without_names(&self, line: &[char]) -> Vec<char> {
        let mut out = Vec::with_capacity(line.len());
        let mut at = 0;
        while at < line.len() {
            let is_start = at == 0 || !line[at - 1].is_alphanumeric();
            let found = self.names.iter().find(|(name, _)| {
                is_start
                    && starts_with(&line[at..], name)
                    && line.get(at + name.len()).is_none_or(|c| !c.is_alphanumeric())
            });
            if let Some((name, label)) = found {
                out.extend(label.chars());
                at += name.len();
            } else {
                out.push(line[at]);
                at += 1;
            }
        }
        out
    }
}

/// Whether a file's ending that a log of Stroma's or a game's may name starts `text` (words may follow it).
fn is_known_ending(text: &[char]) -> bool {
    const KNOWN: &str = " 7z 7zz archive asi backup bak ba2 bat bin bk2 bsa bundle bundles cache cfg cmd css csv dat db dds dll dmp \
        dzip esl esm esp ess exe fos fx fxh gz html ico ini jpeg jpg js json lnk log lua manifest md mohidden mp4 msi nif old \
        ogg otf pak pamt paz pdb pex png psc py pyw rar redscript reds sav script ska skse skse64 stromabackup stromatheme svg \
        swf sys tar tmp toml tsv ttf tweak txt ucas url usm utoc vdf w2scripts w2strings w3strings wav webp wem ws xl xml yaml \
        yml zip ";
    let ending: String = text.iter().take_while(|c| c.is_alphanumeric()).collect();
    !ending.is_empty() && KNOWN.contains(&format!(" {} ", ending.to_lowercase()))
}

/// Whether `text` starts with `what`, in any case.
fn starts_with(text: &[char], what: &[char]) -> bool {
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    text.len() >= what.len() && text.iter().zip(what).all(|(a, b)| same(*a, *b))
}

/// Whether a full path starts here: `C:\`, `C:/`, `\\server\`.
fn begins_path(text: &[char]) -> bool {
    match text {
        // (`c://` would be a web address' or a protocol's)
        [drive, ':', '\\', ..] => drive.is_ascii_alphabetic(),
        [drive, ':', '/', next, ..] => drive.is_ascii_alphabetic() && *next != '/',
        ['\\', '\\', server, ..] => server.is_alphanumeric(),
        _ => false,
    }
}

/// Where the path that `text` starts with ends at the latest: at what no path has in it. Spaces are in many, so words that
/// follow are taken for part of it.
fn path_end(text: &[char]) -> usize {
    let after =
        (2..text.len()).find(|i| matches!(text[*i], '"' | '<' | '>' | '|' | '*' | '?' | ':' | '\r' | '\n' | '\t'));
    match after {
        // (another path's drive)
        Some(end) if text[end] == ':' && end > 3 && begins_path(&text[end - 1..]) => end - 1,
        Some(end) => end,
        None => text.len(),
    }
}

/// A path with single backslashes only (Rust's own way to show one doubles them).
fn plain(path: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(path.len());
    for (i, c) in path.iter().enumerate() {
        let c = if *c == '/' { '\\' } else { *c };
        // (the two of a server's path stay)
        if c != '\\' || i < 2 || out.last() != Some(&'\\') {
            out.push(c);
        }
    }
    out
}

/// What a web address or a header could sign somebody in with, hidden. Nothing is to log one (docs/RULES.md): this is for the
/// day something does.
fn without_keys(line: &[char]) -> Vec<char> {
    const NAMES: [&str; 6] = ["key=", "token=", "user_id=", "code=", "apikey: ", "bearer "];
    let mut out = Vec::with_capacity(line.len());
    let mut at = 0;
    while at < line.len() {
        let found = NAMES.iter().map(|n| n.chars().collect::<Vec<_>>()).find(|name| starts_with(&line[at..], name));
        let Some(name) = found else {
            out.push(line[at]);
            at += 1;
            continue;
        };
        out.extend(&line[at..at + name.len()]);
        at += name.len();
        let value = line[at..].iter().take_while(|c| c.is_alphanumeric() || "-_.~+/%=".contains(**c)).count();
        if value > 0 {
            out.extend("<hidden>".chars());
        }
        at += value;
    }
    out
}

/// The end of the log at `path`, whole lines.
pub fn end_of(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).map_err(io("read", path))?;
    let length = file.metadata().map_err(io("read", path))?.len();
    let from = length.saturating_sub(LOG_BYTES);
    file.seek(SeekFrom::Start(from)).map_err(io("read", path))?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut bytes).map_err(io("read", path))?;
    if from > 0 {
        let first = bytes.iter().position(|b| *b == b'\n').map_or(bytes.len(), |at| at + 1);
        bytes.drain(..first);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Stroma, this PC and what of the settings isn't as it comes.
pub fn of_stroma(version: &str, webview: Option<&str>, settings: &Settings) -> String {
    let yes = |is: bool| if is { "yes" } else { "no" };
    let build = if cfg!(debug_assertions) { " (development build)" } else { "" };
    let mut text = format!("Stroma: {version}{build}\n");
    for (name, value) in [("Windows", crate::desktop::windows_version().as_deref()), ("WebView2", webview)] {
        let _ = writeln!(text, "{name}: {}", value.unwrap_or("not known"));
    }
    let _ = writeln!(text, "Runs as administrator: {}", yes(crate::desktop::drops_are_blocked()));
    text += "\nSettings that were changed:\n";
    let values = toml::Table::try_from(settings).unwrap_or_default();
    let mut changed = settings.set.iter().filter_map(|key| Some((key, values.get(key)?))).peekable();
    if changed.peek().is_none() {
        text += "  none\n";
    }
    for (key, value) in changed {
        let _ = writeln!(text, "  {key} = {value}");
    }
    text
}

/// The game and how it is set up. `app`: as Steam has it installed.
pub fn of_game(managed: &ManagedGame, app: Option<&SteamApp>, order: &LoadOrder) -> String {
    let yes = |is: bool| if is { "yes" } else { "no" };
    let plugin = managed.plugin();
    let mut text = format!("\nGame: {}\n", app.map_or(managed.name.as_str(), |app| &app.name));
    let _ = writeln!(text, "Stroma starts it with mods: {}", yes(plugin.is_some()));
    if let Some(app) = app {
        let version = plugin.and_then(|p| crate::desktop::exe_version(&app.folder.join(p.game().exe)));
        let _ = writeln!(text, "Version: {}", version.as_deref().unwrap_or("not known"));
        let _ = writeln!(text, "Steam's build: {}", app.build_id.as_deref().unwrap_or("not known"));
        let drive = |path: &Path| path.components().next().map(|c| c.as_os_str().to_ascii_uppercase());
        let _ =
            writeln!(text, "On the same drive as its mods: {}", yes(drive(&app.folder) == drive(&managed.setup.dir)));
    } else {
        text += "Steam doesn't have it installed\n";
    }
    let outside = match managed.outside() {
        Outside::On => "on",
        Outside::Off => "off",
        Outside::Unasked => "not decided",
        Outside::Unsupported => "not for this game",
    };
    let _ = writeln!(text, "Mods Outside Stroma: {outside}");
    if let (Some(app), Some(plugin)) = (app, plugin) {
        match fits::find(managed, order, &app.folder, plugin) {
            Ok(None) => {}
            Ok(Some(misfits)) => {
                text += "\nDoesn't work with the installed game:\n";
                for misfit in misfits.files {
                    let of = misfit.of.map_or_default(|name| format!(" ({name})"));
                    let _ = writeln!(text, "  {}{of} {}", misfit.file, misfit.why);
                }
            }
            Err(e) => {
                let _ = writeln!(text, "\nWhat fits the game couldn't be looked at: {e}");
            }
        }
    }
    text
}

/// The open profile's mods in their order, with their versions and pages.
pub fn mod_list(managed: &ManagedGame, order: &LoadOrder) -> String {
    let (setup, profile) = (&managed.setup, managed.profile());
    let mods = || order.entries.iter().filter(|e| e.separator().is_none());
    let on = mods().filter(|e| matches!(e, Entry::Mod { enabled: true, .. })).count();
    let mut text =
        format!("{on} of {} mods are on. Where two have the same file, the lower one wins.\n", mods().count());
    if setup.lock_of(profile).locked {
        text += "The list is locked.\n";
    }
    if !order.rules.is_empty() {
        let _ = writeln!(text, "Rules that say otherwise: {}", order.rules.len());
    }
    text.push('\n');
    let mut place = 0;
    for entry in &order.entries {
        let Entry::Mod { name, enabled, .. } = entry else {
            let _ = writeln!(text, "--- {}", entry.name());
            continue;
        };
        place += 1;
        let info = setup.mod_info(name);
        let _ = write!(text, "{} {place:>4}  {name}", if *enabled { "[x]" } else { "[ ]" });
        if let Some(version) = &info.version {
            let _ = write!(text, " | {version}");
        }
        if let Some((domain, page)) = managed.nexus_domain().zip(info.nexus_id) {
            let _ = write!(text, " | https://www.nexusmods.com/{domain}/mods/{page}");
        }
        let changed = info.edited.len() + info.moved.len();
        if changed > 0 {
            let _ = write!(text, " | {changed} changed by hand");
        }
        if !setup.mods_dir().join(name).is_dir() {
            text += " | its folder is missing";
        }
        text.push('\n');
    }
    text
}

/// What the game's last run with mods did; None: it has no log.
pub fn game_log(managed: &ManagedGame) -> Option<Result<String>> {
    if !crate::game_log::exists(&managed.setup) {
        return None;
    }
    let lines = crate::game_log::read(&managed.setup, 0).map(|part| part.lines);
    Some(lines.map(|lines| lines.iter().map(|l| format!("[{}] {}", l.level, l.message)).collect::<Vec<_>>().join("\n")))
}

/// The newest crash log the game left in the last days; None: none, or Stroma knows of no such logs of this game's.
pub fn crash_log(managed: &ManagedGame) -> Option<Result<String>> {
    let days = std::time::Duration::from_secs(CRASH_DAYS * 24 * 60 * 60);
    let path = crate::crash::last(managed, std::time::SystemTime::now().checked_sub(days)?)?;
    Some(end_of(&path))
}

/// Writes `parts` as a new `.zip` in `folder`.
///
/// # Errors
/// It can't be written.
pub fn pack(parts: &[&Part], folder: &Path) -> Result<PathBuf> {
    let to = folder.join(format!("Stroma report {}.zip", crate::clock::stamp()));
    let failed = |e: zip::result::ZipError| Error::Io { action: "write", path: to.clone(), source: e.into() };
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for part in parts {
        zip.start_file(part.file, SimpleFileOptions::default()).map_err(failed)?;
        // (Windows' line ends: Notepad and the like show them everywhere)
        let text = part.text.replace("\r\n", "\n").replace('\n', "\r\n");
        zip.write_all(text.as_bytes()).map_err(io("write", &to))?;
    }
    let bytes = zip.finish().map_err(failed)?.into_inner();
    std::fs::create_dir_all(folder).map_err(io("create", folder))?;
    crate::files::write_atomic(&to, &bytes)?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden() -> Hidden {
        let mut hidden = Hidden::default();
        hidden.folder(Path::new(r"D:\Our Games\StromaLibrary"), "<library>");
        hidden.folder(Path::new(r"D:\Our Games\StromaLibrary\Skyrim\Downloads\"), "<downloads>");
        hidden.folder(Path::new(r"C:\Users\Jörg K\AppData\Roaming\Stroma"), "<Stroma's data>");
        hidden.name("Jörg K", "<user>");
        hidden.name("jkpc", "<PC>");
        hidden
    }

    #[test]
    fn folders_are_named_by_what_they_are_or_not_at_all() {
        let of = |text: &str| hidden().hide(text);
        assert_eq!(
            of(r"read d:\our games\stromalibrary\Skyrim\Mods\A b\x.esp"),
            r"read <library>\Skyrim\Mods\A b\x.esp"
        );
        assert_eq!(of(r#"from "D:/Our Games/StromaLibrary/Skyrim/Downloads/a.7z""#), r#"from "<downloads>\a.7z""#);
        assert_eq!(of(r#""C:\\Users\\Jörg K\\AppData\\Roaming\\Stroma\\User""#), r#""<Stroma's data>\User""#);
        assert_eq!(of(r"D:\Our Games\StromaLibrary2\x.txt"), r"<folder>\x.txt", "another folder");
        assert_eq!(
            of("can't write E:\\Private things\\My list.txt: access denied\n"),
            "can't write <folder>\\My list.txt: access denied\n"
        );
        assert_eq!(of("E:\\Private things\\Letters: access denied"), "<folder>: access denied");
        assert_eq!(of("gone: E:\\Mods\\Jane Doe v1.2"), "gone: <folder>", "a dot makes no file");
        assert_eq!(of("E:\\Mods\\Jane.Doe: access denied"), "<folder>: access denied");
        assert_eq!(of("E:\\Mods\\Look 1.2.ESP: access denied"), "<folder>\\Look 1.2.ESP: access denied");
        assert_eq!(of("gone: E:\\Private things\\Letters\nnext"), "gone: <folder>\nnext");
        assert_eq!(of(r"\\?\C:\Users\Jörg K\x.ini -> \\nas\home\Jörg\y.ini"), r"<folder>\x.ini -> <folder>\y.ini");
        assert_eq!(of(r"E:\a\b.txt to F:\c\d.txt"), r"<folder>\b.txt to <folder>\d.txt");
    }

    #[test]
    fn names_go_where_they_are_words() {
        let of = |text: &str| hidden().hide(text);
        assert_eq!(of("held by JÖRG K on JKPC, not jkpcs"), "held by <user> on <PC>, not jkpcs");
        let mut short = Hidden::default();
        short.name("a", "<user>");
        assert_eq!(short.hide("a mod"), "a mod");
    }

    #[test]
    fn nothing_that_signs_in_stays_and_the_rest_does() {
        let of = |text: &str| hidden().hide(text);
        assert_eq!(
            of("nxm://skyrim/mods/1/files/2?key=aB-9_z&expires=5&user_id=77"),
            "nxm://skyrim/mods/1/files/2?key=<hidden>&expires=5&user_id=<hidden>"
        );
        assert_eq!(of("Authorization: Bearer abc.def"), "Authorization: Bearer <hidden>");
        let plain =
            "[2027-01-02][12:29:34][INFO][stroma_lib] asked https://api.nexusmods.com/v1: 2 of 3, mods\\a.esp\r\n";
        assert_eq!(of(plain), plain);
    }

    #[test]
    fn a_long_logs_end_goes_in_from_a_whole_line_on() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("stroma.log");
        let lines = (0..200_000).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n") + "\n";
        std::fs::write(&log, &lines).unwrap();
        let end = end_of(&log).unwrap();
        assert!(end.len() as u64 <= LOG_BYTES && end.len() as u64 > LOG_BYTES - 20);
        assert!(end.starts_with("line ") && end.ends_with("line 199999\n"));
        assert!(end_of(&dir.path().join("none.log")).is_err());
    }

    #[test]
    fn the_pack_holds_what_was_shown() {
        let dir = tempfile::tempdir().unwrap();
        let part = Part::new("log", "Stroma.log", Ok("one\ntwo\n".into()));
        let failed = Part::new("mods", "Mod list.txt", Err(Error::not_found("profile", "P")));
        let to = pack(&[&part, &failed], &dir.path().join("Reports")).unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(to).unwrap()).unwrap();
        let mut read = |name: &str| std::io::read_to_string(zip.by_name(name).unwrap()).unwrap();
        assert_eq!(read("Stroma.log"), "one\r\ntwo\r\n");
        assert!(read("Mod list.txt").starts_with("This couldn't be read: "));
    }
}
