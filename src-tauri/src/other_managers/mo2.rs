//! Mod Organizer 2's instances. One is a folder with a `ModOrganizer.ini`: beside the program (portable), or in
//! `%LOCALAPPDATA%\ModOrganizer\<name>\`.
//!
//! - `ModOrganizer.ini`: `[General] gameName`, `gamePath`, `selected_profile`; `[Settings] base_directory` and the
//!   folders in it (`mod_directory`, `profiles_directory`, `overwrite_directory`, `download_directory`, with `%BASE_DIR%`), when they aren't the
//!   usual `mods`, `profiles`, `overwrite`, `downloads`.
//! - `profiles\<name>\modlist.txt`: a line per mod, the one that wins first: `+` on, `-` off, `*` the game's own. A name
//!   that ends in `_separator` is a heading.
//! - `profiles\<name>\plugins.txt`: the order of a game's plugin files, as the game reads it.
//! - `profiles\<name>\settings.ini`: `LocalSettings=true` where the profile has its own of the game's settings files,
//!   beside it, `LocalSaves=true` where it has its own saves, in `saves\`.
//! - `mods\<name>\`: the files, with a `meta.ini` ([`crate::library::meta_ini`]).
//! - `[customExecutables]` in `ModOrganizer.ini`: its programs; `[custom_overwrites]` in a profile's `settings.ini`: the mod
//!   that what one of them writes goes into, by its name as in an address (`Script%20Merger`).
//! - `overwrite\`: what tools and the game wrote. It wins over every mod, so it comes along as a mod at the end.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{Line, Manager, OtherMod, OtherProfile, OtherProgram, OtherPrograms, Setup, SetupRef};
use crate::error::{Error, Result};
use crate::files;
use crate::library::meta_ini::{self, Ini};
use crate::library::mod_info::ModInfo;

/// An instance's settings.
pub const FILE: &str = "ModOrganizer.ini";
/// What a heading's name ends in.
const SEPARATOR: &str = "_separator";
/// What is in the overwrite folder, as a mod: its id, which no mod's folder can have.
const OVERWRITE: &str = "*overwrite";

/// The instances found: the global ones, and portable ones in the likely places (`X:\MO2`, `X:\Modding\MO2`).
pub fn instances() -> Vec<PathBuf> {
    let global = dirs::data_local_dir().map(|dir| dir.join("ModOrganizer")).into_iter();
    let drives = crate::desktop::fixed_drives().into_iter().map(PathBuf::from).chain(dirs::home_dir());
    let likely = |name: &String| {
        let name = name.to_lowercase();
        name.contains("mod") || name.contains("mo2") || name.contains("games")
    };
    let inside = |dir: PathBuf| {
        let names = files::subfolders(&dir).unwrap_or_default();
        names.into_iter().map(move |name| (name.clone(), dir.join(name)))
    };
    let tops = drives.flat_map(inside).filter(|(name, _)| likely(name)).map(|(_, dir)| dir);
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in global.chain(tops) {
        for at in std::iter::once(dir.clone()).chain(inside(dir).map(|(_, dir)| dir)) {
            if at.join(FILE).is_file() && !found.iter().any(|f| crate::libraries::same_dir(f, &at)) {
                found.push(at);
            }
        }
    }
    found
}

/// The instance in `dir`.
pub fn read(dir: &Path) -> Result<Setup> {
    read_with(dir, &HashMap::new(), &[])
}

/// The folder with the mods of the instance in `dir`.
pub fn mods_dir(dir: &Path) -> Result<PathBuf> {
    Ok(Folders::of(dir)?.mods)
}

/// Where the instance in `dir` has what tools and the game wrote.
pub fn overwrite_dir(dir: &Path) -> Result<PathBuf> {
    Folders::of(dir).map(|folders| folders.overwrite)
}

/// The profiles of the instance in `dir`, by name, and their folders.
pub fn profiles(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let top = Folders::of(dir)?.profiles;
    Ok(files::subfolders(&top)?.into_iter().map(|name| (name.clone(), top.join(name))).collect())
}

/// Where an instance has its things, and its settings.
struct Folders {
    ini: Ini,
    mods: PathBuf,
    profiles: PathBuf,
    overwrite: PathBuf,
    downloads: PathBuf,
}

impl Folders {
    fn of(dir: &Path) -> Result<Self> {
        let file = dir.join(FILE);
        let text = std::fs::read(&file).map_err(crate::error::io("read", &file))?;
        let ini = Ini::parse(&String::from_utf8_lossy(&text));
        let base = ini.get("Settings", "base_directory").map_or_else(|| dir.to_owned(), PathBuf::from);
        let folder = |key: &str, usual: &str| match ini.get("Settings", key) {
            Some(path) => PathBuf::from(path.replace("%BASE_DIR%", &base.display().to_string()).replace('/', "\\")),
            None => base.join(usual),
        };
        let (mods, profiles) = (folder("mod_directory", "mods"), folder("profiles_directory", "profiles"));
        let (overwrite, downloads) =
            (folder("overwrite_directory", "overwrite"), folder("download_directory", "downloads"));
        Ok(Self { ini, mods, profiles, overwrite, downloads })
    }
}

/// Whether `m` is what tools and the game wrote.
pub fn is_overwrite(m: &OtherMod) -> bool {
    m.id == OVERWRITE
}

/// The instance in `dir`, with the mods `gone` as if their folders were there still (they were moved away). `lists`: what
/// counts instead of the instance's own lists, by their files.
pub fn read_with(dir: &Path, lists: &HashMap<PathBuf, Vec<u8>>, gone: &[String]) -> Result<Setup> {
    let Folders { ini, mods: mods_dir, profiles: profiles_dir, overwrite, downloads } = Folders::of(dir)?;
    let game = ini.get("General", "gameName");
    let game = game.ok_or_else(|| Error::not_found("Game", dir.join(FILE).display().to_string()))?;
    let mut folders = files::subfolders(&mods_dir)?;
    folders.extend(gone.iter().filter(|name| !mods_dir.join(name).exists()).cloned());
    let own_dirs = vec![overwrite.clone(), profiles_dir.clone()];
    let main = ini.get("General", "selected_profile");
    let mut outputs = Vec::new();
    let mut mods: Vec<OtherMod> = Vec::new();
    let mut profiles = Vec::new();
    for name in files::subfolders(&profiles_dir)? {
        let (list, plugins) =
            (profiles_dir.join(&name).join("modlist.txt"), profiles_dir.join(&name).join("plugins.txt"));
        let own = || files::missing_ok(std::fs::read(&list)).map_err(crate::error::io("read", &list));
        let Some(text) = lists.get(&list).cloned().map_or_else(own, |text| Ok(Some(text)))? else { continue };
        let (mut lines, mut gone) = (Vec::new(), Vec::new());
        for (on, listed) in lines_of(&String::from_utf8_lossy(&text)) {
            if let Some(label) = listed.strip_suffix(SEPARATOR) {
                lines.push(Line::Separator(label.to_owned()));
                continue;
            }
            let Some(folder) = folders.iter().find(|f| files::same_name(f, listed)) else {
                gone.push(listed.to_owned());
                continue;
            };
            if !mods.iter().any(|m| m.id == *folder) {
                let dir = mods_dir.join(folder);
                let info = known(&dir, &downloads);
                mods.push(OtherMod { id: folder.clone(), name: folder.clone(), dir, info });
            }
            lines.push(Line::Mod(folder.clone(), on));
        }
        let dir = profiles_dir.join(&name);
        let own = std::fs::read(dir.join("settings.ini")).unwrap_or_default();
        let own = Ini::parse(&String::from_utf8_lossy(&own));
        if main.as_deref().is_none_or(|main| files::same_name(main, &name)) {
            outputs = own.section("custom_overwrites").map(|(program, id)| (decoded(program), id.to_owned())).collect();
        }
        let has_own = |key: &str| own.get("General", key).is_some_and(|on| on.eq_ignore_ascii_case("true"));
        let (own_settings, own_saves) = (has_own("LocalSettings"), has_own("LocalSaves"));
        let (plugins, plugin_list) = (lists.get(&plugins).cloned(), Some(plugins));
        profiles.push(OtherProfile {
            name,
            lines,
            gone,
            plugins,
            plugin_list,
            dir: Some(dir),
            own_settings,
            own_saves,
        });
    }
    if files::files_in(&overwrite).is_ok_and(|files| !files.is_empty()) {
        let name = "Overwrite (Mod Organizer 2)".to_owned();
        mods.push(OtherMod { id: OVERWRITE.into(), name, dir: overwrite, info: ModInfo::default() });
        for profile in &mut profiles {
            profile.lines.push(Line::Mod(OVERWRITE.into(), true));
        }
    }
    let name = dir.file_name().map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned());
    Ok(Setup {
        at: SetupRef { manager: Manager::Mo2, dir: dir.to_owned(), game },
        name,
        game_folder: ini.get("General", "gamePath").map(PathBuf::from),
        mods,
        profiles,
        programs: OtherPrograms { list: programs(&ini, &outputs), mods_dir, own_dirs },
        main,
    })
}

/// The settings file `text` without the line that has a Bethesda game keep its saves in Mod Organizer 2's folder, which is
/// only there while that runs; None: it has no such line. Mod Organizer 2 writes it for a profile with its own saves, into
/// the profile's settings, or into the shared ones when the profile has none of its own.
pub fn without_its_saves(text: &[u8]) -> Option<Vec<u8>> {
    let theirs = |line: &&[u8]| {
        let line = String::from_utf8_lossy(line).to_ascii_lowercase();
        line.trim_start().starts_with("slocalsavepath") && line.contains("__mo_saves")
    };
    let lines = || text.split_inclusive(|b| *b == b'\n');
    lines().any(|line| theirs(&line)).then(|| lines().filter(|line| !theirs(line)).flatten().copied().collect())
}

/// The programs `ini` lists, but those hidden there; `outputs`: the mod that one writes into, by its name.
fn programs(ini: &Ini, outputs: &[(String, String)]) -> Vec<OtherProgram> {
    let count = ini.get("customExecutables", "size").and_then(|n| n.parse::<usize>().ok()).unwrap_or_default();
    let listed = (1..=count).filter_map(|n| {
        let get = |key: &str| ini.get("customExecutables", &format!(r"{n}\{key}"));
        let name = get("title")?;
        (get("hide").as_deref() != Some("true")).then_some(())?;
        Some(OtherProgram {
            exe: PathBuf::from(get("binary")?),
            arguments: get("arguments").unwrap_or_default(),
            start_in: get("workingDirectory").map(PathBuf::from),
            output: outputs.iter().find(|(program, _)| *program == name).map(|(_, id)| id.clone()),
            name,
        })
    });
    listed.collect()
}

/// A key as Qt writes one: `%20` for a space.
fn decoded(key: &str) -> String {
    let (mut out, mut rest) = (Vec::new(), key.as_bytes());
    while let Some((&first, more)) = rest.split_first() {
        let code = more.get(..2).filter(|_| first == b'%').and_then(|hex| std::str::from_utf8(hex).ok());
        if let Some(byte) = code.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            out.push(byte);
            rest = &more[2..];
        } else {
            out.push(first);
            rest = more;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A profile's lines in Stroma's order (the last wins): whether each is on, and its name.
fn lines_of(text: &str) -> Vec<(bool, &str)> {
    let line = |line: &'_ str| -> Option<(bool, usize)> {
        match line.as_bytes().first()? {
            b'+' => Some((true, 1)),
            b'-' => Some((false, 1)),
            _ => None, // (a comment, or `*`: the game's own)
        }
    };
    let lines = text.trim_start_matches('\u{feff}').lines().map(str::trim_end);
    let mut lines: Vec<_> = lines.filter_map(|l| line(l).map(|(on, at)| (on, &l[at..]))).collect();
    lines.reverse();
    lines
}

/// What the mod folder's `meta.ini` says of it: its page, the archive it came from (by its name alone when it is in the
/// folder `downloads`), the user's comment.
fn known(dir: &Path, downloads: &Path) -> ModInfo {
    let mut info = meta_ini::read(dir).unwrap_or_default();
    if let Some(ini) = meta_ini::file(dir) {
        info.notes = ini.get("General", "comments");
        let archive = ini.get("General", "installationFile").filter(|f| !f.is_empty());
        // (an absolute path stays one when it is joined)
        let archive = archive.map(|f| downloads.join(f.replace('/', "\\")));
        info.source = archive.filter(|f| f.is_absolute() && f.is_file()).map(|f| f.display().to_string());
    }
    info
}
