//! Where the mods' folders go that the game's file can't tell by their names alone:
//!
//! - script mods for UE4SS, folders with `Scripts\main.lua` in them, go into its `Mods`, and what they share into `Mods\shared`;
//! - mods in the form that the game's own mod browser installs, folders with a `.uplugin`, go into the game's `Phoenix\Mods`;
//! - blueprint mods, packed files with an actor `Mods\<their name>\ModActor`, go where UE4SS looks for them.

use std::path::{Path, PathBuf};

use stroma_game_api::described::merge_into;
use stroma_game_api::{io, subfolders, Result};

use crate::containers;
use crate::settings::{CONFIG, WRITTEN};

/// Where the game's packed files are.
pub(crate) const PAKS: &str = r"Phoenix\Content\Paks";
/// Where most packed mods go.
pub(crate) const MODS: &str = r"Phoenix\Content\Paks\~mods";
/// Where UE4SS looks for blueprint mods.
pub(crate) const LOGIC: &str = r"Phoenix\Content\Paks\LogicMods";
/// The exe's folder.
pub(crate) const EXE: &str = r"Phoenix\Binaries\Win64";
/// The mods of UE4SS since version 3.0.1; an older one has its `Mods` beside the exe.
pub(crate) const SCRIPTS: &str = r"Phoenix\Binaries\Win64\ue4ss\Mods";
/// The mods the game's own browser installs.
pub(crate) const PLUGINS: &str = r"Phoenix\Mods";

/// The name of the file in `dir` with this ending.
pub(crate) fn file_ending(dir: &Path, end: &str) -> Option<String> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|name| name.len() > end.len() && name.to_ascii_lowercase().ends_with(end) && dir.join(name).is_file())
}

/// Whether the folder `dir` is a script mod: `Scripts\main.lua`, or a program's `dlls\main.dll`.
pub(crate) fn is_script_mod(dir: &Path) -> bool {
    dir.join(r"Scripts\main.lua").is_file() || dir.join(r"dlls\main.dll").is_file()
}

/// Whether the folder `dir` is one mod to the game or to UE4SS, by its own name: it is no wrapping around the mod.
pub fn is_a_mod(dir: &Path) -> bool {
    is_script_mod(dir) || file_ending(dir, ".uplugin").is_some()
}

/// Whether the folder `dir`, called `shared`, is what script mods share, not packed mods that someone gave this name.
fn is_shared(dir: &Path) -> bool {
    let has = |end| has_file(dir, end);
    has(".lua") && !has(".pak") && !has(".utoc")
}

/// Whether there is a file with this ending in `dir` or a folder in it.
fn has_file(dir: &Path, end: &str) -> bool {
    file_ending(dir, end).is_some()
        || subfolders(dir).is_ok_and(|all| all.iter().any(|name| has_file(&dir.join(name), end)))
}

/// Whether the folder `dir`, called `Mods`, is UE4SS's.
fn is_scripts(dir: &Path) -> bool {
    dir.join("mods.txt").is_file()
        || dir.join("mods.json").is_file()
        || subfolders(dir).is_ok_and(|all| {
            all.iter().any(|name| {
                let inside = dir.join(name);
                is_script_mod(&inside) || name.eq_ignore_ascii_case("shared") && is_shared(&inside)
            })
        })
}

/// Puts what the game's file left at `root`, and what it put among the packed mods, where it belongs.
///
/// # Errors
/// A file or folder can't be read or moved.
pub fn place(root: &Path) -> Result<()> {
    // (the inside of a script mod or of a plugin, without its folder)
    if is_script_mod(root) || file_ending(root, ".uplugin").is_some() {
        let own = file_ending(root, ".uplugin");
        let place = match &own {
            Some(file) => root.join(PLUGINS).join(&file[..file.len() - ".uplugin".len()]),
            None => root.join(SCRIPTS).join(name_for(root)?),
        };
        let aside = root.join("Stroma moves");
        // (what else the archive has for the game is in its place already)
        let is_placed =
            |name: &str| own.is_none() && ["Phoenix", "Engine"].iter().any(|top| name.eq_ignore_ascii_case(top));
        for entry in std::fs::read_dir(root).map_err(io("read", root))?.flatten() {
            if is_placed(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let to = aside.join(entry.file_name());
            std::fs::create_dir_all(&aside).map_err(io("create", &aside))?;
            std::fs::rename(entry.path(), &to).map_err(io("move", entry.path()))?;
        }
        // (the game's file took its Content for the game's)
        let content = aside.join(r"Phoenix\Content");
        if own.is_some() && content.is_dir() {
            merge_into(&content, &aside.join("Content"))?;
            let _ = std::fs::remove_dir(aside.join("Phoenix"));
        }
        return merge_into(&aside, &place);
    }
    let beside = |old: bool| if old { format!(r"{EXE}\Mods") } else { SCRIPTS.to_owned() };
    let old = root.join(EXE).join("UE4SS.dll").is_file();
    let to = |dir: &Path, name: &str| {
        let is = |other: &str| name.eq_ignore_ascii_case(other);
        if is("mods") {
            Some(root.join(if is_scripts(dir) { beside(old) } else { MODS.to_owned() }))
        } else if is_script_mod(dir) || is("shared") && is_shared(dir) {
            Some(root.join(beside(old)).join(name))
        } else if file_ending(dir, ".uplugin").is_some() {
            Some(root.join(PLUGINS).join(name))
        } else {
            None
        }
    };
    // (a folder with packed files in it, whatever it is, went to the packed mods)
    for from in [root.to_owned(), root.join(MODS)] {
        for name in if from.is_dir() { subfolders(&from)? } else { Vec::new() } {
            let dir = from.join(&name);
            if let Some(to) = to(&dir, &name) {
                merge_into(&dir, &to)?;
            }
        }
    }
    settings(root)?;
    blueprint_mods(root)
}

/// Puts the engine's settings (`Engine.ini`) where [`crate::settings`] takes them from: those in the folder that the user's own
/// have, and one that is beside packed files.
fn settings(root: &Path) -> Result<()> {
    let config = root.join(CONFIG);
    let written = root.join(WRITTEN);
    if written.is_dir() {
        merge_into(&written, &config)?;
        // (the folders around it, where nothing else is in them)
        for around in [r"Phoenix\Saved\Config", r"Phoenix\Saved"] {
            let _ = std::fs::remove_dir(root.join(around));
        }
    }
    let mods = root.join(MODS);
    let mut beside = Vec::new();
    for name in if mods.is_dir() { subfolders(&mods)? } else { Vec::new() } {
        beside.push(mods.join(name).join("Engine.ini"));
    }
    beside.retain(|file| file.is_file());
    // (which of several is the user's to say)
    if let ([only], false) = (&beside[..], config.join("Engine.ini").exists()) {
        std::fs::create_dir_all(&config).map_err(io("create", &config))?;
        std::fs::rename(only, config.join("Engine.ini")).map_err(io("move", only))?;
    }
    Ok(())
}

/// Puts the packed files that UE4SS loads by their name into its folder.
fn blueprint_mods(root: &Path) -> Result<()> {
    let (paks, logic) = (root.join(PAKS), root.join(LOGIC));
    let mut folders = vec![paks];
    while let Some(dir) = folders.pop().filter(|dir| dir.is_dir()) {
        folders.extend(subfolders(&dir)?.iter().map(|name| dir.join(name)).filter(|dir| *dir != logic));
        let lists: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(io("read", &dir))?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|end| end.eq_ignore_ascii_case("utoc")))
            .collect();
        for list in lists {
            let name = list.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let actor = format!("phoenix/content/mods/{}/modactor.uasset", name.to_lowercase());
            // (of two versions of one, both stay where the user can choose: `LogicMods` has room for one of that name)
            let is_there = ["pak", "ucas", "utoc"].iter().any(|end| logic.join(format!("{name}.{end}")).exists());
            if is_there || !containers::read(&list).is_ok_and(|files| files.contains_key(&actor)) {
                continue;
            }
            std::fs::create_dir_all(&logic).map_err(io("create", &logic))?;
            for end in ["pak", "ucas", "utoc"] {
                let from = list.with_extension(end);
                if from.is_file() {
                    std::fs::rename(&from, logic.join(format!("{name}.{end}"))).map_err(io("move", &from))?;
                }
            }
        }
    }
    Ok(())
}

/// A name for the folder of a script mod that brings none, always the same for the same script.
fn name_for(dir: &Path) -> Result<String> {
    let script =
        [r"Scripts\main.lua", r"dlls\main.dll"].map(|file| dir.join(file)).into_iter().find(|file| file.is_file());
    let script = script.unwrap_or_default();
    let text = std::fs::read(&script).map_err(io("read", &script))?;
    Ok(format!("Unnamed_{:08x}", stroma_game_api::packed::hash(&String::from_utf8_lossy(&text)) & 0xFFFF_FFFF))
}

#[cfg(test)]
mod tests {
    use stroma_game_api::GamePlugin;

    /// What `files` become when they are installed.
    fn laid_out(files: &[&str]) -> Vec<String> {
        let tmp = tempfile::tempdir().unwrap();
        for file in files {
            let path = tmp.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        crate::plugin().unwrap().prepare(tmp.path()).unwrap();
        let (mut found, mut folders) = (Vec::new(), vec![tmp.path().to_owned()]);
        while let Some(dir) = folders.pop() {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    found.push(entry.path().strip_prefix(tmp.path()).unwrap().to_string_lossy().into_owned());
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn a_mods_files_go_where_the_game_looks() {
        for (from, to) in [
            (r"a_P.pak", r"Phoenix\Content\Paks\~mods\a_P.pak"),
            (r"~mods\a_P.pak", r"Phoenix\Content\Paks\~mods\a_P.pak"),
            (r"mods\A\a_P.pak", r"Phoenix\Content\Paks\~mods\A\a_P.pak"),
            (r"Male\a_P.utoc", r"Phoenix\Content\Paks\~mods\Male\a_P.utoc"),
            (r"LogicMods\a.pak", r"Phoenix\Content\Paks\LogicMods\a.pak"),
            (r"Paks\~mods\a.pak", r"Phoenix\Content\Paks\~mods\a.pak"),
            (r"Skip\Scripts\main.lua", r"Phoenix\Binaries\Win64\ue4ss\Mods\Skip\Scripts\main.lua"),
            (r"Mods\Skip\Scripts\main.lua", r"Phoenix\Binaries\Win64\ue4ss\Mods\Skip\Scripts\main.lua"),
            (r"ue4ss\Mods\Skip\enabled.txt", r"Phoenix\Binaries\Win64\ue4ss\Mods\Skip\enabled.txt"),
            (r"shared\Lib\a.lua", r"Phoenix\Binaries\Win64\ue4ss\Mods\shared\Lib\a.lua"),
            (r"Skip\dlls\main.dll", r"Phoenix\Binaries\Win64\ue4ss\Mods\Skip\dlls\main.dll"),
            ("hid.dll", r"Phoenix\Binaries\Win64\hid.dll"),
            ("Engine.ini", r"Phoenix\Config\Engine.ini"),
            (r"Saved\Config\WindowsNoEditor\Input.ini", r"Phoenix\Config\Input.ini"),
            (r"Config\DefaultInput.ini", r"Phoenix\Config\DefaultInput.ini"),
        ] {
            assert_eq!(laid_out(&[from]), [to]);
        }
        assert_eq!(
            laid_out(&["UE4SS.dll", "xinput1_3.dll", r"Mods\mods.txt"]),
            [r"Mods\mods.txt", "UE4SS.dll", "xinput1_3.dll"].map(|file| format!(r"Phoenix\Binaries\Win64\{file}"))
        );
        let plugin = [r"Phoenix\Mods\NPC\Content\Paks\WindowsNoEditor\a.pak", r"Phoenix\Mods\NPC\NPC.uplugin"];
        assert_eq!(laid_out(&[r"NPC\NPC.uplugin", r"NPC\Content\Paks\WindowsNoEditor\a.pak"]), plugin);
        assert_eq!(laid_out(&["NPC.uplugin", r"Content\Paks\WindowsNoEditor\a.pak"]), plugin);
        assert_eq!(
            laid_out(&[r"Look\a_P.pak", r"Look\Engine.ini"]),
            [r"Phoenix\Config\Engine.ini", r"Phoenix\Content\Paks\~mods\Look\a_P.pak"]
        );
        // (an `Engine.ini` for each strength: one is chosen)
        assert_eq!(
            laid_out(&[r"Full\Engine.ini", r"Light\Engine.ini"]),
            [r"Full\Phoenix\Config\Engine.ini", r"Light\Phoenix\Config\Engine.ini"]
        );
        // (packed mods in a folder that happens to be called as the script mods' own)
        for from in [r"Shared\a_P.pak", r"mods\shared\a_P.pak"] {
            let found = laid_out(&[from]);
            assert!(found[0].to_lowercase().ends_with(r"~mods\shared\a_p.pak"), "{found:?}");
        }
        let both = laid_out(&[r"Scripts\main.lua", "Look_P.pak"]);
        assert_eq!(both[1], r"Phoenix\Content\Paks\~mods\Look_P.pak");
        let placed = r"Phoenix\Content\Paks\LogicMods\Clock.pak";
        assert!(laid_out(&[r"Scripts\main.lua", placed]).contains(&placed.to_owned()), "in its place already");
        let unnamed = laid_out(&[r"Scripts\main.lua", "enabled.txt"]);
        assert!(unnamed[1].starts_with(r"Phoenix\Binaries\Win64\ue4ss\Mods\Unnamed_"), "{unnamed:?}");
        assert!(unnamed[0].ends_with(r"\Scripts\main.lua"), "{unnamed:?}");
    }
}
