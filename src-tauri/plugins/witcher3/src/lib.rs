//! The Witcher 3's game plugin for Stroma. What goes where is in the game's file (`witcher3.toml`, read by [`Described`]);
//! what a file can't say is here:
//!
//! - [`order`]: the mods' load order, given to the game for the run;
//! - [`scripts`]: the scripts several mods change, made into one ([`stroma_red_scripts`]), and those made for an earlier version of the
//!   game brought to this one ([`versions`]);
//! - [`menus`]: the mods' keys in the game's own lists of keys;
//! - [`loose`]: what mods change in the game's settings and menus that lie loose in its folder;
//! - [`bundles`]: the packed files that several mods have;
//! - [`tables`]: the packed XML and CSV files that several mods change, made into one.

use std::path::Path;

use stroma_game_api::described::{merge_into, Described, Own};
use stroma_game_api::{io, subfolders, Clashes, Making, ModFile, ModOrder, Progress, Result, Unfit};

pub mod bundles;
pub mod caches;
mod facts;
pub mod loose;
pub mod menus;
pub mod natives;
pub mod order;
pub mod saves;
pub mod scripts;
pub mod settings;
pub mod tables;
pub mod versions;

/// The game's file.
const FILE: &str = include_str!("../witcher3.toml");

/// The plugin.
///
/// # Errors
/// The game's file can't be read (a mistake in it).
pub fn plugin() -> std::result::Result<Described, String> {
    Ok(Described::read(FILE)?.with(Own {
        make: Some(make),
        place: Some(place),
        whole: None,
        variants: None,
        there: None,
        shares: Some(|path| menus::is_merged(path) || loose::is_merged(path)),
        ordered: Some(loose::is_merged),
        in_save: Some(saves::mods),
        merges_scripts: true,
        clashes: Some(clashes),
        unfit: Some(unfit),
        packed: Some(|game, files| bundles::contests(files, &tables::merged(game, files))),
        order: Some(ModOrder { list: order::LIST, place: order::place, off: order::off, with: order::with }),
    }))
}

/// What the game gets that no mod has: merged scripts, its lists of keys, and the load order.
fn make(game: &Path, files: &[ModFile], into: &Path, progress: Progress) -> Result<Making> {
    let mut making = Making::default();
    let folders = order::folders(files);
    progress(0.1, "Merging scripts")?;
    let merged = scripts::make(game, files, &folders, into.parent().unwrap_or(into), &mut making)?;
    progress(0.7, "Merging tables")?;
    let merged = tables::make(game, files, &folders, &mut making) || merged;
    progress(0.8, "Adding the mods' keys")?;
    menus::make(game, files, &mut making)?;
    loose::make(game, files, &mut making)?;
    let (wanted, whole) = settings::wanted(files);
    making.settings = wanted;
    making.told.extend(whole);
    if !folders.is_empty() {
        making.outside.push((order::LIST, order::list(&folders, merged)));
    }
    Ok(making)
}

/// Where the mods' scripts, tables, settings and menus contradict each other.
fn clashes(game: &Path, files: &[ModFile], kept: &Path) -> Clashes {
    let mut all = scripts::clashes(game, files, kept);
    match tables::clashes(game, files) {
        Ok(found) => all.found.extend(found),
        Err(e) => all.unread.push(e.to_string()),
    }
    let loose = loose::clashes(game, files);
    all.found.extend(loose.found);
    all.unread.extend(loose.unread);
    all
}

/// The mods whose scripts the game can't use.
fn unfit(game: &Path, _: &str, files: &[ModFile]) -> Vec<Unfit> {
    let scripts = facts::of_mods(files);
    let mut all = scripts::unfit(game, &scripts);
    all.extend(scripts::twice(game, files, &scripts));
    all.extend(natives::unfit(game, files, &scripts));
    all
}

/// Puts a mod's folder that lies at the top of its archive (`modName\content`), or a DLC's, into `Mods` or `dlc`; what is in
/// `root`, as Mod Organizer 2's Root Builder has it, to the top; and what is only the inside of a mod's folder into one.
fn place(root: &Path) -> Result<()> {
    for name in subfolders(root)? {
        if name.eq_ignore_ascii_case("root") {
            merge_into(&root.join(&name), root)?;
        }
    }
    // (a folder around it all whose name happens to start as a mod's: `Modern Menus 1.2`)
    if let [only] = &subfolders(root)?[..] {
        let dir = root.join(only);
        let inside = subfolders(&dir)?;
        let known = |name: &String| {
            let name = name.to_ascii_lowercase();
            ["mods", "dlc", "bin"].contains(&name.as_str()) || name.starts_with("mod") || name.starts_with("dlc")
        };
        let around = !["mods", "dlc", "bin", "content"].iter().any(|own| only.eq_ignore_ascii_case(own));
        if around && inside.iter().any(known) && !inside.iter().any(|name| name.eq_ignore_ascii_case("content")) {
            merge_into(&dir, root)?;
        }
    }
    for name in subfolders(root)? {
        let (lower, dir) = (name.to_ascii_lowercase(), root.join(&name));
        let has_content = subfolders(&dir)?.iter().any(|inside| inside.eq_ignore_ascii_case("content"));
        let into = ["mod", "dlc"]
            .into_iter()
            .zip(["Mods", "dlc"])
            .find(|(start, into)| lower.starts_with(start) && !lower.eq_ignore_ascii_case(into));
        if let Some((_, into)) = into.filter(|_| has_content) {
            merge_into(&dir, &root.join(into).join(&name))?;
        } else if lower == "content" && is_inside_of_a_mod(&dir)? {
            merge_into(&dir, &root.join("Mods").join(name_for(&dir)?).join("content"))?;
        }
    }
    let mods = root.join("Mods");
    let inside = if mods.is_dir() { subfolders(&mods)? } else { Vec::new() };
    // (what a mod's folder brings for the game's own ones, for the user to copy there: Friendly HUD's menus)
    for name in &inside {
        for own in ["bin", "dlc"] {
            let dir = mods.join(name).join(own);
            if dir.is_dir() {
                merge_into(&dir, &root.join(own))?;
            }
        }
    }
    // (settings to paste, beside the mod's folder or by the path of the user's: into it, so they come along)
    let Some(first) = inside.first().map(|name| mods.join(name)) else { return Ok(()) };
    for from in [root.to_owned(), root.join(r"Documents\The Witcher 3")].iter().filter(|dir| dir.is_dir()) {
        for entry in std::fs::read_dir(from).map_err(io("read", from))?.flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            if path.is_file() && settings::target(&name.to_string_lossy()).is_some() {
                let to = first.join(&name);
                if !to.exists() {
                    std::fs::rename(&path, &to).map_err(io("move", &path))?;
                }
            }
        }
    }
    Ok(())
}

/// Whether the `content` folder at `dir` is a mod's, not the game's (which has `content0` in it).
fn is_inside_of_a_mod(dir: &Path) -> Result<bool> {
    let there = std::fs::read_dir(dir).map_err(io("read", dir))?.flatten();
    Ok(there.map(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase()).any(|name| {
        name == "scripts" || [".bundle", ".store", ".cache", ".w3strings"].iter().any(|end| name.ends_with(end))
    }))
}

/// A name for the folder of a mod that brings none, always the same for the same files.
fn name_for(dir: &Path) -> Result<String> {
    let mut names: Vec<(String, u64)> = std::fs::read_dir(dir)
        .map_err(io("read", dir))?
        .flatten()
        .map(|entry| {
            let size = entry.metadata().map_or(0, |facts| facts.len());
            (entry.file_name().to_string_lossy().to_lowercase(), size)
        })
        .collect();
    names.sort();
    let all: Vec<String> = names.into_iter().map(|(name, size)| format!("{name} {size}")).collect();
    Ok(format!("modUnnamed_{:08x}", stroma_game_api::packed::hash(&all.join("\n")) & 0xFFFF_FFFF))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::{GamePlugin, ModCopy, Settled};

    /// What `files` become when they are installed.
    fn laid_out(files: &[&str]) -> Vec<String> {
        let tmp = tempfile::tempdir().unwrap();
        for file in files {
            let path = tmp.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        plugin().unwrap().prepare(tmp.path()).unwrap();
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
    fn a_mods_folders_go_where_the_game_looks() {
        assert_eq!(
            laid_out(&[r"modA\content\a.bundle", r"dlcA\content\b.bundle"]),
            [r"Mods\modA\content\a.bundle", r"dlc\dlcA\content\b.bundle"]
        );
        assert_eq!(laid_out(&[r"Modern Menus 1.2\modA\content\a.ws"]), [r"Mods\modA\content\a.ws"]);
        assert_eq!(
            laid_out(&[r"Mods\modA\content\a.ws", r"root\bin\x64_dx12\a.dll"]),
            [r"Mods\modA\content\a.ws", r"bin\x64_dx12\a.dll"]
        );
        assert_eq!(
            laid_out(&["add_to_input.settings", r"modA\content\a.ws", "readme.txt"]),
            [r"Mods\modA\add_to_input.settings", r"Mods\modA\content\a.ws", "readme.txt"]
        );
        assert_eq!(
            laid_out(&[r"modA\bin\config\a.xml", r"modA\content\a.ws", r"Documents\The Witcher 3\input.settings"]),
            [r"Mods\modA\content\a.ws", r"Mods\modA\input.settings", r"bin\config\a.xml"]
        );
        let unnamed = laid_out(&[r"content\scripts\local\a.ws"]);
        assert!(unnamed[0].starts_with(r"Mods\modUnnamed_"), "{unnamed:?}");
        assert_eq!(unnamed, laid_out(&[r"content\scripts\local\a.ws"]));
        assert_eq!(laid_out(&[r"content\content0\a.bundle"]), [r"content\content0\a.bundle"]);
    }

    #[test]
    fn scripts_are_merged_and_the_load_order_is_told() {
        let tmp = tempfile::tempdir().unwrap();
        let put = |name: &str, text: &str| {
            let path = tmp.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        let own = "function A()\n{\n\tx = 1;\n\ty = 2;\n}\n";
        put(r"content\content0\scripts\game\a.ws", own);
        let one = put("1", &own.replace("x = 1", "x = 10"));
        let two = put("2", &own.replace("x = 1", "x = 11").replace("y = 2", "y = 20"));
        let file = |path, order, source: &std::path::PathBuf| ModFile {
            path,
            copies: vec![ModCopy { order, from: "Mod", source: source.clone(), over: &[] }],
        };
        let (a, b) = (r"Mods\modA\content\scripts\game\a.ws", r"mods\modB\content\Scripts\game\a.ws");
        let mut files = vec![file(a, 0, &one), file(b, 1, &two), file(r"Mods\modA\content\scripts\new.ws", 0, &one)];
        let plugin = plugin().unwrap();
        let made = plugin.make(tmp.path(), &files, &tmp.path().join("Made"), &|_, _| Ok(())).unwrap();
        assert_eq!(made.made.len(), 1);
        assert_eq!(made.made[0].path, r"Mods\mod0000_StromaMerged\content\scripts\game\a.ws");
        let expected = own.replace("x = 1", "x = 11").replace("y = 2", "y = 20").replace('\n', "\r\n");
        assert_eq!(made.made[0].content, stroma_game_api::Content::Bytes(expected.into_bytes()));
        let [(list, text)] = &made.outside[..] else { panic!("{:?}", made.outside) };
        assert_eq!(*list, order::LIST);
        let text = String::from_utf8_lossy(text);
        let place = |name: &str| text.find(name).unwrap();
        assert!(place("Merged") < place("modB") && place("modB") < place("modA"), "{text}");

        let clashes = plugin.clashes(tmp.path(), &files, tmp.path());
        let [clash] = &clashes.found[..] else { panic!("{clashes:?}") };
        assert_eq!((clash.gets.as_str(), clash.instead.as_str()), ("x = 11;\ny = 20;", "x = 10;\ny = 2;"));
        assert_eq!((clash.won.order, clash.lost.order, clash.settled), (1, 0, Settled::Later));
        assert_eq!(clash.at.as_deref(), Some("A, line 3"));
        let [together] = &clashes.together[..] else { panic!("{clashes:?}") };
        assert_eq!((together.file.as_str(), &together.orders[..]), (r"game\a.ws", &[1, 0][..]));

        // (what Script Merger made of both stays in use, whatever it left out)
        let both = put("3", &own.replace("x = 1", "x = 10").replace("y = 2", "y = 20"));
        files.push(file(r"Mods\mod0000_MergedFiles\content\scripts\game\a.ws", 2, &both));
        let made =
            |files: &[ModFile]| plugin.make(tmp.path(), files, &tmp.path().join("Made"), &|_, _| Ok(())).unwrap();
        assert_eq!((made(&files).made, made(&files).told), (vec![], vec![]));
        assert_eq!(plugin.clashes(tmp.path(), &files, tmp.path()), Clashes::default());
        // (a mod it was made without goes in, and loses where they contradict each other)
        let later = put("4", &own.replace("x = 1", "x = 12").replace("}\n", "\tz = 3;\n}\n"));
        files.push(file(r"Mods\modC\content\scripts\game\a.ws", 3, &later));
        let now = made(&files);
        let expected = own.replace("x = 1", "x = 10").replace("y = 2;\n", "y = 20;\n\tz = 3;\n").replace('\n', "\r\n");
        assert_eq!(now.made[0].content, stroma_game_api::Content::Bytes(expected.into_bytes()));
        assert!(now.told[0].starts_with("The merged scripts in Mod were made without Mod."), "{:?}", now.told);
        let clashes = plugin.clashes(tmp.path(), &files, tmp.path()).found;
        let orders: Vec<_> = clashes.iter().map(|clash| (clash.won.order, clash.lost.order)).collect();
        assert_eq!(orders, [(2, 3)]);
    }

    /// How long each look at a real list's mods takes, twice; and what of the other mods is in a merge the list brings.
    /// `STROMA_W3_GAME`: the game; `STROMA_W3_LIBRARY`: Stroma's folder for it, only read; `STROMA_W3_KEPT`: a folder to write in.
    #[test]
    #[ignore = "needs the game and a library"]
    fn real_times() {
        let folder = |name: &str| std::path::PathBuf::from(std::env::var_os(name).unwrap());
        let (game, library, kept) = (folder("STROMA_W3_GAME"), folder("STROMA_W3_LIBRARY"), folder("STROMA_W3_KEPT"));
        let order = std::fs::read_to_string(library.join(r"Profiles\Default\Load order.toml")).unwrap();
        let mods: Vec<String> = order
            .split("[[entry]]")
            .filter(|entry| entry.contains("enabled = true"))
            .filter_map(|entry| Some(entry.split_once("mod = \"")?.1.split_once('"')?.0.to_owned()))
            .collect();
        let without = std::env::var("STROMA_W3_WITHOUT").unwrap_or_default();
        let mut found: std::collections::BTreeMap<String, (String, Vec<(usize, std::path::PathBuf)>)> =
            std::collections::BTreeMap::new();
        for (order, name) in mods.iter().enumerate().filter(|(_, name)| **name != without) {
            let root = library.join("Mods").join(name);
            let mut folders = vec![root.clone()];
            while let Some(dir) = folders.pop() {
                for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        folders.push(path);
                    } else {
                        let inside = path.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
                        let one = found.entry(inside.to_lowercase()).or_insert_with(|| (inside, Vec::new()));
                        one.1.push((order, path));
                    }
                }
            }
        }
        let copy = |(order, source): &(usize, std::path::PathBuf)| ModCopy {
            order: *order,
            from: &mods[*order],
            source: source.clone(),
            over: &[],
        };
        let files: Vec<ModFile> =
            found.values().map(|(path, copies)| ModFile { path, copies: copies.iter().map(copy).collect() }).collect();
        println!("{} mods, {} files", mods.len(), files.len());
        for round in 1..=2 {
            let mut since = std::time::Instant::now();
            let mut took = |what: &str| {
                println!("{round}: {what} {:?}", since.elapsed());
                since = std::time::Instant::now();
            };
            let all = scripts::clashes(&game, &files, &kept);
            took(&format!("script clashes ({})", all.found.len()));
            let all = tables::clashes(&game, &files).unwrap();
            took(&format!("table clashes ({})", all.len()));
            let _ = loose::clashes(&game, &files);
            took("loose clashes");
            let merged = tables::merged(&game, &files);
            took("tables merged, for the bundles");
            let all = bundles::contests(&files, &merged);
            took(&format!("bundles ({})", all.len()));
            let _ = unfit(&game, "", &files);
            took("unfit");
            let made = make(&game, &files, &kept.join("Made"), &|_, _| Ok(())).unwrap();
            took(&format!("all of a launch ({} files)", made.made.len()));
            if round == 1 {
                println!("told: {}\nnotes: {}", made.told.join("\n  "), made.notes.join("\n  "));
            }
        }
        // (a mod's lines that the game's own script hasn't, and how many of them the merge has)
        let lines = |path: &Path| -> std::collections::HashSet<String> {
            let text = stroma_game_api::text::text_of(&std::fs::read(path).unwrap());
            text.lines().map(stroma_red_scripts::merge::plain).filter(|line| line.len() > 3).collect()
        };
        for file in files.iter().filter(|file| file.path.to_lowercase().contains(r"mod0000_mergedfiles\")) {
            let lower = file.path.to_lowercase();
            let Some((_, name)) = lower.split_once(r"\content\scripts\") else { continue };
            let own = game.join(r"content\content0\scripts").join(name);
            let its = lines(file.source());
            println!("{name}: the game's own is {}there", if own.is_file() { "" } else { "not " });
            let own = if own.is_file() { lines(&own) } else { std::collections::HashSet::new() };
            for other in files.iter().filter(|other| other.path.to_lowercase() != lower) {
                if other.path.to_lowercase().ends_with(&format!(r"\content\scripts\{name}")) {
                    let more: Vec<String> = lines(other.source()).difference(&own).cloned().collect();
                    let there = more.iter().filter(|line| its.contains(*line)).count();
                    println!("    {}: {there} of {} lines", other.copies.last().unwrap().from, more.len());
                }
            }
        }
    }
}
