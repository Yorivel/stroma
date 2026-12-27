//! DMM's mod format (#5 step 3), the format Crimson Desert's mods ship in: what Stroma does to an unpacked DMM mod so
//! its folder holds the files at their game paths, as every mod in `Mods\` does.
//!
//! Learnt from the mods themselves (DMM is closed; nothing of it or of other managers is used):
//!
//! - **Wrapper folders:** `files\` (a "browser" mod's files folder), `raw\`, and 4-digit pack groups (`0012\`, the
//!   game's group a file belongs to): `files\0012\ui\hud.css` is `ui\hud.css` in the game. The group isn't needed:
//!   the game's index finds a path in whichever group holds it. A folder holding packed archives (`.pamt` / `.paz`) is
//!   a prebuilt pack: its files are taken out of it first (`prebuilt.rs`); one that can't be read stays as it is. A DLC's files (`dlc_01\gamedata\..\storeinfo.dlc_01.staticinfobody`) have the
//!   path without its folder, as its packs list them; `mods\` is where another loader reads game paths.
//! - **Metadata:** `manifest.json`, `mod.json` or `modinfo.json` at the mod's top: title, version, author,
//!   description. Read into `Mod.toml`, then dropped (every DMM mod has one: kept, they would all collide).
//! - **Packs:** `dmm_pack.json` (the same facts) at the top, each folder beside it a module: a mod of its own, with its
//!   own metadata and wrappers, switched on and off by itself; "(required)" in a module's name keeps it on.
//! - **Variants:** without a pack file, folders at the top that hold the same game paths replace each other (a body
//!   in six looks): one of them is used.
//! - **Alternatives as loose files:** `.json` files side by side that change the same places are variants too, or modules of
//!   which one of each kind can be on (`alternatives.rs`).
//! - **Mods side by side:** without a pack file, folders at the top that are each a mod (metadata, wrappers, game folders
//!   or a plugin in them) are modules. A single one of them, beside folders of pictures, is the mod.
//!
//! Modules and variants stay in their folders inside the one mod ([`Parts`]); which are used is each profile's choice.
//!
//! - **Native files:** an `.asi`, `.addon64` / `.addon` (`ReShade`) or `.dll` at a mod's top goes where DMM puts it, in
//!   `bin64\` next to the game's exe, with what belongs to it: the `.ini` files beside it, files named as it but DMM's patches (`Ship's
//!   wheel fix.json`, `Transmog_names.tsv`), and the folders beside it that aren't game paths (`fonts\`, `Outfit Manager\`: the ASI reads
//!   them next to itself). Game folders (`ui\`, `character\`), DMM's JSON patches and readmes stay.
//!   `ReShade`'s presets, whatever their names, and its `reshade-shaders\` go there too, also without a native file.
//!   A folder beside it with metadata of its own is a mod too (a plugin and its game files in one archive): its game
//!   files go to their paths, the rest is the plugin's.
//!
//! Everything else (readmes, JSON patches, `.merge` / `.patch` partial files) stays where it is, wrappers removed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use stroma_game_api::{
    are_variants, io, is_document, is_reshade_preset, subfolders, Error, Part, Parts, PartsKind, Prepared, Relations,
    Result,
};

use crate::alternatives;
use crate::partial;
use crate::prebuilt;

/// DMM's metadata files, as mods name them, the one read first first (a pack's file, then a mod's).
const METADATA: &[&str] = &["dmm_pack.json", "manifest.json", "mod.json", "modinfo.json"];

/// A pack's metadata file: the folders beside it are its modules.
const PACK: &str = "dmm_pack.json";

/// A module that is always on says so in its folder name.
const REQUIRED: &str = "(required)";

/// Folders that only wrap game paths.
const WRAPPERS: &[&str] = &["files", "raw"];

/// Another loader's folder for game paths, beside `bin64\`.
const MODS: &str = "mods";

/// The game's own folder for native files (its exe's).
const BIN64: &str = "bin64";

/// The programs and libraries in it that are the game's (version 2.07).
#[rustfmt::skip]
const GAMES_OWN: &[&str] = &[
    "amd_ags_x64.dll", "amd_fidelityfx_denoiser_dx12.dll", "amd_fidelityfx_framegeneration_dx12.dll",
    "amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll", "boost_system-vc140-mt-x64-1_68.dll",
    "boost_thread-vc140-mt-x64-1_68.dll", "cdt.dll", "cgraph.dll", "crashpad_handler.exe", "crimsondesert.exe",
    "dxcompiler.dll", "dxil.dll", "expat.dll", "gfsdk_aftermath_lib.x64.dll", "gvc.dll",
    "hermessdkcorewrapper_release.dll", "libeay32.dll", "libpng18.dll", "librdkafka.dll", "librdkafkacpp.dll",
    "libxell.dll", "libxess.dll", "libxess_fg.dll", "libzstd.dll", "ngfx_injection.dll", "nvngx_deepdvc.dll",
    "nvngx_dlss.dll", "nvngx_dlssd.dll", "nvngx_dlssg.dll", "pathplan.dll", "pers.exe", "sentry.dll",
    "sl.common.dll", "sl.deepdvc.dll", "sl.directsr.dll", "sl.dlss.dll", "sl.dlss_d.dll", "sl.dlss_g.dll",
    "sl.interposer.dll", "sl.nis.dll", "sl.nvperf.dll", "sl.pcl.dll", "sl.reflex.dll", "spirv-tools-shared.dll",
    "ssleay32.dll", "steam_api64.dll", "vicondatastreamsdk_cpp.dll", "xdot.dll", "zlib.dll",
];
/// Native files' extensions: ASI plugins, `ReShade` add-ons, libraries.
const NATIVE: &[&str] = &["asi", "addon64", "addon", "dll"];

/// The top folders of the game's packs (game 1.0.0.3576, as its indexes list them): a mod's folder named so holds
/// game paths. (Read from the game's own indexes once Stroma deploys, M3.)
pub(crate) const GAME_ROOTS: &[&str] = &[
    "actionchart",
    "aiscript",
    "character",
    "effect",
    "gamedata",
    "leveldata",
    "material",
    "miscellaneous",
    "object",
    "renderpass",
    "sequencer",
    "shadercache__",
    "sound",
    "soundcommon",
    "technique",
    "texture",
    "tree",
    "ui",
];

/// Prepares an unpacked DMM mod at `root`: its metadata read and removed, its wrapper folders flattened (in each
/// module or variant, when it has them).
///
/// # Errors
/// A file or folder that can't be read or moved, or two of the archive's folders holding the same file.
pub fn prepare(root: &Path) -> Result<Prepared> {
    prebuilt::unpack(root, |group| pack_home(root, group), |home| Ok(game_paths(home)?.into_iter().collect()))?;
    let is_pack = root.join(PACK).is_file();
    // (a mod called `UI`, its folder around `files` or `bin64`: not the game's `ui`)
    if let [only] = &subfolders(root)?[..] {
        let wraps_some = |f: &String| is_wrapper_name(&f.to_ascii_lowercase()) || f.eq_ignore_ascii_case(BIN64);
        if is_game_root(only) && subfolders(&root.join(only))?.iter().any(wraps_some) {
            unwrap(root, only, |_| Ok(()))?;
        }
    }
    let mut metadata = take_metadata(root)?;
    // (wrapper folders are never parts: a pack's are joined into it as anywhere)
    let mut folders: Vec<String> = subfolders(root)?.into_iter().filter(|f| !wraps(&root.join(f))).collect();
    if !is_pack {
        // (pictures and readmes in a folder of their own are no part of the mod)
        folders.retain(|f| has_content(&root.join(f), is_game_root(f)));
    }
    let kind = if is_pack && !folders.is_empty() {
        PartsKind::Modules
    } else if variants(root, &folders)? {
        PartsKind::Variants
    } else if folders.len() > 1 && are_mods(root, &folders)? {
        PartsKind::Modules
    } else {
        // (a single folder with nothing beside it is unwrapped where the archive's own place is kept: `install.rs`)
        let beside_others = subfolders(root)?.len() > 1;
        if let ([only], true) = (&folders[..], beside_others && are_mods(root, &folders)?) {
            unwrap(root, only, |inside| {
                let inner = take_metadata(inside)?;
                if metadata == Prepared::default() {
                    metadata = inner;
                }
                Ok(())
            })?;
        }
        flatten(root)?;
        let beside = native_to_bin64(root, &[])?;
        without_the_games(root)?;
        let mut own = if metadata == Prepared::default() { beside } else { metadata };
        own.parts = alternatives::split(root)?;
        relate(root, &mut own, &[]);
        return Ok(own);
    };
    let (mut list, mut said) = (Vec::new(), Vec::new());
    for folder in folders {
        let part = prepare_part(&root.join(&folder))?;
        let required = kind == PartsKind::Modules && folder.to_lowercase().contains(REQUIRED);
        list.push(Part { folder, description: part.description, required, one_of: None, needs_dlc: part.needs_dlc });
        said.push(part.relations);
    }
    flatten(root)?;
    // (a plugin beside them is the mod's, whichever of them is used)
    native_to_bin64(root, &list)?;
    without_the_games(root)?;
    metadata.parts = Some(Parts { kind, list });
    relate(root, &mut metadata, &said);
    Ok(metadata)
}

/// Adds what the files with a mod's changes say about other mods, and what the metadata of its parts did (`said`, in their
/// order), to what its own metadata does; without that, also the version, author and description they agree on (its title
/// is often that of one option, or of the tool that made it). It only needs a mod that each of its files, and each of its
/// parts, needs, itself aside: one of several options may be for those who have another mod.
fn relate(root: &Path, of: &mut Prepared, said: &[Relations]) {
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    let own = changes_in(root);
    let parts = of.parts.iter().flat_map(|parts| &parts.list);
    let beside: Vec<String> = parts.map(|part| part.folder.clone()).collect();
    let mut need_dlc = Vec::new();
    if !own.is_empty() {
        folders.push(together(&own));
    }
    if !own.is_empty() || holds_more(root, &beside) {
        need_dlc.push(only_with_dlc(root, &own, &beside));
    }
    files.extend(own);
    for (at, part) in of.parts.iter_mut().flat_map(|parts| &mut parts.list).enumerate() {
        let dir = root.join(&part.folder);
        let changes = changes_in(&dir);
        part.needs_dlc |= only_with_dlc(&dir, &changes, &[]);
        need_dlc.push(part.needs_dlc);
        let mut all = together(&changes);
        if let Some(said) = said.get(at) {
            add_relations(&mut all, said);
            add(&mut all.needs, &said.needs);
        }
        folders.push(all);
        files.extend(changes);
    }
    of.needs_dlc |= !need_dlc.is_empty() && need_dlc.iter().all(|needs| *needs);
    if of.title.is_none() && of.version.is_none() && of.author.is_none() && of.description.is_none() {
        let agreed = |fact: fn(&Prepared) -> &Option<String>| {
            let first = fact(files.first()?).clone();
            first.filter(|_| files.iter().all(|one| fact(one) == fact(&files[0])))
        };
        (of.version, of.author) = (agreed(|one| &one.version), agreed(|one| &one.author));
        (of.description, of.unsure) = (agreed(|one| &one.description), true);
    }
    let all = shared(&folders);
    add_relations(&mut of.relations, &all);
    add(&mut of.relations.needs, &all.needs);
    let Relations { titles, needs, after, before, conflicts } = &mut of.relations;
    for others in [needs, after, before, conflicts] {
        others.retain(|one| !titles.iter().any(|own| own.eq_ignore_ascii_case(one)));
    }
}

/// What the files with changes in the folder `dir` say of themselves.
fn changes_in(dir: &Path) -> Vec<Prepared> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path());
    files.filter_map(|path| changes_of(&path)).collect()
}

/// What the file at `path` says of itself; None: it has none of a mod's changes.
fn changes_of(path: &Path) -> Option<Prepared> {
    path.extension().filter(|end| end.eq_ignore_ascii_case("json"))?;
    let json = partial::read_json(&std::fs::read(path).ok()?)?;
    partial::changed(&json).map(|_| facts(&json))
}

/// Whether the folder `dir` is of no use without the DLC: each of its files with `changes` needs it, and there is nothing
/// else in it (but for readmes, and the folders `beside`).
fn only_with_dlc(dir: &Path, changes: &[Prepared], beside: &[String]) -> bool {
    !changes.is_empty() && changes.iter().all(|one| one.needs_dlc) && !holds_more(dir, beside)
}

/// Whether the folder `dir` holds more than files with changes and readmes, the folders `beside` aside.
fn holds_more(dir: &Path, beside: &[String]) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|entry| {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if path.is_dir() {
            return !beside.contains(&name) && has_content(&path, is_game_root(&name));
        }
        !for_people(&name, false) && changes_of(&path).is_none()
    })
}

/// What `files` say about other mods, taken together.
fn together(files: &[Prepared]) -> Relations {
    shared(&files.iter().map(|one| one.relations.clone()).collect::<Vec<_>>())
}

/// All that `each` says, but of the mods it needs only those that every one of them does.
fn shared(each: &[Relations]) -> Relations {
    let mut all = Relations::default();
    for one in each {
        add_relations(&mut all, one);
    }
    if let [first, others @ ..] = each {
        let has = |all: &[String], one: &str| all.iter().any(|each| each.eq_ignore_ascii_case(one));
        let needs = first.needs.iter().filter(|need| others.iter().all(|other| has(&other.needs, need)));
        add(&mut all.needs, &needs.cloned().collect::<Vec<_>>());
    }
    all
}

/// Adds what `more` says to `to`, but for the mods it needs.
fn add_relations(to: &mut Relations, more: &Relations) {
    add(&mut to.titles, &more.titles);
    add(&mut to.after, &more.after);
    add(&mut to.before, &more.before);
    add(&mut to.conflicts, &more.conflicts);
}

/// Adds those of `more` that `to` hasn't.
fn add(to: &mut Vec<String>, more: &[String]) {
    for one in more {
        if !to.iter().any(|known| known.eq_ignore_ascii_case(one)) {
            to.push(one.clone());
        }
    }
}

/// Where the files of the pack in `group` go: the first folder above it that isn't a wrapper or a DLC's.
fn pack_home(root: &Path, group: &Path) -> PathBuf {
    let is_mods = |dir: &&Path| {
        let name = dir.file_name().map_or_default(|n| n.to_string_lossy().to_ascii_lowercase());
        *dir == root || !(is_wrapper_name(&name) || name == "dlc")
    };
    group.ancestors().skip(1).find(is_mods).unwrap_or(root).to_owned()
}

/// Moves what is in the folder `only` up to `root`, after `first` saw to it.
fn unwrap(root: &Path, only: &str, first: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    // (out of the way first: what is in it may have its name)
    let (from, aside) = (root.join(only), root.join("Stroma unwraps"));
    std::fs::rename(&from, &aside).map_err(io("move", &from))?;
    first(&aside)?;
    keep_both_documents(&aside, root, only)?;
    merge_into(&aside, root, root)?;
    std::fs::remove_dir(&aside).map_err(io("remove", &aside))
}

/// One module or variant: its own metadata read and removed, its wrappers flattened.
fn prepare_part(dir: &Path) -> Result<Prepared> {
    let metadata = take_metadata(dir)?;
    flatten(dir)?;
    native_to_bin64(dir, &[])?;
    Ok(metadata)
}

/// Whether a folder of this name (lower case) is something else than a part: the game's, a wrapper, `bin64`.
pub(crate) fn is_known_folder(name: &str) -> bool {
    is_game_root(name) || is_wrapper_name(name) || name == BIN64 || name == MODS
}

/// Whether a folder's name is that of one of the game's own at the top (`ui`, `character`).
pub(crate) fn is_game_root(folder: &str) -> bool {
    GAME_ROOTS.iter().any(|root| root.eq_ignore_ascii_case(folder))
}

/// Whether a file of this name is for people, not the game's: as [`is_document`], but for the pages the game's interface
/// is made of (`ui\hud.html`), where it is in one of the game's folders.
fn for_people(name: &str, in_game: bool) -> bool {
    let is_page = || name.rsplit_once('.').is_some_and(|(_, end)| ["html", "htm"].contains(&&*end.to_lowercase()));
    is_document(name) && !(in_game && is_page())
}

/// Whether `dir` (`in_game`: one of the game's folders, or in one) holds more than pictures and readmes.
fn has_content(dir: &Path, in_game: bool) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() {
                has_content(&e.path(), in_game || is_game_root(&name))
            } else {
                !for_people(&name, in_game)
            }
        })
    })
}

/// Before what is in `from`, the mod's folder `named`, moves into `into`: a readme or picture both have is kept as
/// "readme (<named>).txt" too, or once when they are the same.
fn keep_both_documents(from: &Path, into: &Path, named: &str) -> Result<()> {
    for entry in std::fs::read_dir(from).map_err(io("read", from))?.flatten() {
        let (source, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        let there = into.join(&name);
        if source.is_dir() && there.is_dir() {
            keep_both_documents(&source, &there, named)?;
        } else if source.is_file() && there.is_file() && is_document(&name) {
            let bytes = |file: &Path| std::fs::read(file).map_err(io("read", file));
            if bytes(&source)? == bytes(&there)? {
                std::fs::remove_file(&source).map_err(io("remove", &source))?;
                continue;
            }
            let (stem, end) = name.rsplit_once('.').unwrap_or((&name, ""));
            let free = (1..100)
                .map(|n| if n == 1 { format!("{stem} ({named}).{end}") } else { format!("{stem} ({named} {n}).{end}") })
                .find(|free| !from.join(free).exists() && !into.join(free).exists());
            let to = from.join(free.ok_or_else(|| refused(name.clone()))?);
            std::fs::rename(&source, &to).map_err(io("move", &source))?;
        }
    }
    Ok(())
}

/// Whether `folders`, all there is of the mod at `root`, are each a mod of their own: not a game folder, but with one in
/// it, or a wrapper, metadata, or a plugin.
fn are_mods(root: &Path, folders: &[String]) -> Result<bool> {
    let known = |name: &str| GAME_ROOTS.contains(&name) || is_wrapper_name(name) || name == BIN64;
    let entries = |dir: &Path| -> Result<Vec<(String, bool)>> {
        let all = std::fs::read_dir(dir).map_err(io("read", dir))?.flatten();
        Ok(all.map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path().is_dir())).collect())
    };
    let is_native = |name: &str| name.rsplit_once('.').is_some_and(|(_, end)| NATIVE.contains(&end));
    let mut each = true;
    for folder in folders {
        each &= !known(&folder.to_lowercase())
            && entries(&root.join(folder))?.iter().any(|(name, dir)| {
                if *dir {
                    known(name)
                } else {
                    METADATA.contains(&name.as_str()) || is_native(name)
                }
            });
    }
    // (a file for the game beside them, or a wrapper: the mod starts here)
    let here = entries(root)?;
    Ok(each && !here.iter().any(|(name, dir)| if *dir { known(name) } else { !is_document(name) }))
}

/// Whether `folders` (at least two, at `root`) are variants: each holds a game path another one holds too. (Game
/// folders side by side, `character\` and `ui\`, hold different paths.) Readmes and metadata don't count;
/// with a wrapper folder among them (`0009\` and `0012\`) the mod is laid out in groups, not variants.
fn variants(root: &Path, folders: &[String]) -> Result<bool> {
    if folders.len() < 2 || subfolders(root)?.iter().any(|f| wraps(&root.join(f))) {
        return Ok(false);
    }
    // (the names of the game's folders are in its files' names: `tree\tree_01.xml`)
    let each = folders
        .iter()
        .map(|f| Ok((if is_game_root(f) { String::new() } else { f.clone() }, game_paths(&root.join(f))?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(are_variants(&each))
}

/// The game paths of the files under `dir`, lower case, as they will be once flattened (leading wrappers left out).
fn game_paths(dir: &Path) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).map_err(io("read", &at))?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let parts: Vec<String> = path
                .strip_prefix(dir)
                .unwrap_or(&path)
                .iter()
                .map(|c| c.to_string_lossy().to_lowercase())
                .skip_while(|c| is_wrapper_name(c) || c == MODS)
                .collect();
            let in_game = dir.file_name().is_some_and(|f| is_game_root(&f.to_string_lossy()))
                || parts.first().is_some_and(|first| is_game_root(first));
            if !for_people(&name, in_game) && !METADATA.contains(&name.as_str()) {
                out.insert(parts.join("/"));
            }
        }
    }
    Ok(out)
}

/// Moves the native files at `root` and what belongs to them into `root\bin64\` (see the module notes). Nothing
/// moves when there is none; the mod's `parts` stay. The metadata of a mod folder beside them, if any.
fn native_to_bin64(root: &Path, parts: &[Part]) -> Result<Prepared> {
    let mut beside = Prepared::default();
    let entries: Vec<std::fs::DirEntry> =
        std::fs::read_dir(root).map_err(io("read", root))?.collect::<std::io::Result<_>>().map_err(io("read", root))?;
    let ext = |p: &Path| p.extension().map_or_default(|e| e.to_string_lossy().to_ascii_lowercase());
    let stem = |p: &Path| p.file_stem().map_or_default(|s| s.to_string_lossy().to_lowercase());
    let native: Vec<PathBuf> = entries
        .iter()
        .map(std::fs::DirEntry::path)
        .filter(|p| p.is_file() && NATIVE.contains(&ext(p).as_str()))
        .collect();
    let is_reshade = |p: &Path| {
        if p.is_dir() {
            p.file_name().is_some_and(|name| name.eq_ignore_ascii_case("reshade-shaders"))
        } else {
            p.file_name().is_some_and(|name| name.eq_ignore_ascii_case("reshade.ini")) || is_reshade_preset(p)
        }
    };
    if native.is_empty() && !entries.iter().any(|e| is_reshade(&e.path())) {
        return Ok(beside);
    }
    let stems: BTreeSet<String> = native.iter().map(|p| stem(p)).collect();
    let is_named_after = |name: &str| {
        let after =
            |stem: &String| name.strip_prefix(stem.as_str()).is_some_and(|rest| rest.starts_with(['_', '-', '.']));
        !is_document(name) && stems.iter().any(after)
    };
    // (DMM's patches are the game's, whatever their names)
    let is_patch = |p: &Path| {
        ext(p) == "json"
            && std::fs::read(p)
                .is_ok_and(|b| partial::read_json(&b).is_some_and(|json| partial::changed(&json).is_some()))
    };
    let goes = |p: &Path| {
        let name = p.file_name().map_or_default(|n| n.to_string_lossy().to_lowercase());
        if native.is_empty() {
            is_reshade(p)
        } else if p.is_dir() && !parts.is_empty() {
            false
        } else if p.is_dir() {
            !GAME_ROOTS.contains(&name.as_str()) && !is_wrapper_name(&name) && name != BIN64
        } else {
            NATIVE.contains(&ext(p).as_str())
                || ext(p) == "ini"
                || (is_named_after(&name) || stems.contains(&stem(p))) && !is_patch(p)
        }
    };
    let bin64 = root.join(BIN64);
    std::fs::create_dir_all(&bin64).map_err(io("create", &bin64))?;
    for path in entries.iter().map(std::fs::DirEntry::path).filter(|p| goes(p)) {
        let target = bin64.join(path.file_name().unwrap_or_default());
        if path.is_dir() && METADATA.iter().any(|m| path.join(m).is_file()) {
            beside = take_metadata(&path)?;
            flatten(&path)?;
            for folder in subfolders(&path)?.iter().filter(|f| GAME_ROOTS.contains(&&*f.to_lowercase())) {
                let (from, to) = (path.join(folder), root.join(folder));
                std::fs::create_dir_all(&to).map_err(io("create", &to))?;
                merge_into(&from, &to, root)?;
                std::fs::remove_dir(&from).map_err(io("remove", &from))?;
            }
        }
        if path.is_dir() && target.is_dir() {
            merge_into(&path, &target, root)?;
            std::fs::remove_dir(&path).map_err(io("remove", &path))?;
        } else if target.exists() {
            let shown = target.strip_prefix(root).unwrap_or(&target).display().to_string();
            return Err(refused(shown));
        } else {
            std::fs::rename(&path, &target).map_err(io("move", &path))?;
        }
    }
    Ok(beside)
}

/// Takes the game's own programs and libraries out of a plugin's mod at `root` that has them all: its author packed the
/// whole folder, and the game would get those of an older version. (A mod with only some libraries is there for them.)
fn without_the_games(root: &Path) -> Result<()> {
    let bin64 = root.join(BIN64);
    let files = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir).map_or_default(|dir| dir.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
    };
    let all: Vec<PathBuf> = [root, &bin64].into_iter().flat_map(files).collect();
    let name = |p: &PathBuf| p.file_name().map_or_default(|n| n.to_string_lossy().to_ascii_lowercase());
    let is_plugin = |p: &PathBuf| p.extension().is_some_and(|end| !end.eq_ignore_ascii_case("dll") && is_native(end));
    if !all.iter().any(|p| name(p) == "crimsondesert.exe") || !all.iter().any(is_plugin) {
        return Ok(());
    }
    for path in all.iter().filter(|p| GAMES_OWN.contains(&name(p).as_str())) {
        std::fs::remove_file(path).map_err(io("remove", path))?;
    }
    Ok(())
}

fn is_native(end: &std::ffi::OsStr) -> bool {
    NATIVE.iter().any(|native| end.eq_ignore_ascii_case(native))
}

/// Reads the metadata file at `root` that comes first in [`METADATA`] (unreadable ones are skipped) and removes
/// them all, but for one with the mod's changes in it when no other file has any. (DMM finds none in it either, but there the
/// file is still to be seen.)
fn take_metadata(root: &Path) -> Result<Prepared> {
    let mut found: Vec<(usize, PathBuf)> = std::fs::read_dir(root)
        .map_err(io("read", root))?
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            METADATA.iter().position(|m| *m == name).map(|rank| (rank, e.path()))
        })
        .collect();
    found.sort();
    let metadata = found.iter().find_map(|(_, path)| std::fs::read(path).ok().and_then(|b| parse(&b)));
    let changes = |path: &Path| {
        let json = std::fs::read(path).ok().and_then(|bytes| partial::read_json(&bytes));
        json.and_then(|json| partial::changed(&json)).is_some_and(|c| !c.bytes.is_empty() || !c.tables.is_empty())
    };
    let is_about = |path: &Path| found.iter().any(|(_, about)| about == path);
    if found.iter().any(|(_, path)| changes(path)) {
        let all = std::fs::read_dir(root).map_err(io("read", root))?.flatten().map(|e| e.path());
        let mut others = all.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) && !is_about(p));
        if !others.any(|path| changes(&path)) {
            found.retain(|(_, path)| !changes(path));
        }
    }
    for (_, path) in &found {
        std::fs::remove_file(path).map_err(io("remove", path))?;
    }
    Ok(metadata.unwrap_or_default())
}

/// A metadata file's facts (JSON as DMM reads it: [`partial::read_json`]; `title`, else `name`), at its top or in a `modinfo`
/// block.
fn parse(bytes: &[u8]) -> Option<Prepared> {
    partial::read_json(bytes).map(|json| facts(&json))
}

/// [`parse`], of what was read already.
fn facts(value: &serde_json::Value) -> Prepared {
    let text_of = |key: &str| {
        [&value[key], &value["modinfo"][key]].into_iter().find_map(|v| match v {
            serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
    };
    Prepared {
        title: text_of("title").or_else(|| text_of("name")),
        version: text_of("version"),
        author: text_of("author"),
        description: text_of("description"),
        unsure: false,
        needs_dlc: partial::needs_dlc(value),
        relations: partial::relations(value),
        parts: None,
    }
}

/// Moves the contents of every wrapper folder at `root` up into `root`, until none is left (`files\0012\` takes two
/// rounds).
fn flatten(root: &Path) -> Result<()> {
    loop {
        let wrappers: Vec<PathBuf> = std::fs::read_dir(root)
            .map_err(io("read", root))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && is_wrapper(p))
            .collect();
        if wrappers.is_empty() {
            return Ok(());
        }
        for wrapper in wrappers {
            merge_into(&wrapper, root, root)?;
            std::fs::remove_dir(&wrapper).map_err(io("remove", &wrapper))?;
        }
    }
}

/// Whether `dir` is a wrapper that is taken away: not one that holds packed archives.
fn is_wrapper(dir: &Path) -> bool {
    wraps(dir) && !holds_packs(dir)
}

/// Whether `dir` is a wrapper: `files`, `raw`, a 4-digit group or a DLC's folder; `mods` when nothing but game folders and
/// wrappers are in it.
fn wraps(dir: &Path) -> bool {
    let name = dir.file_name().map_or_default(|n| n.to_string_lossy().to_ascii_lowercase());
    let known = |f: &String| {
        let f = f.to_ascii_lowercase();
        GAME_ROOTS.contains(&f.as_str()) || is_wrapper_name(&f)
    };
    is_wrapper_name(&name)
        || name == MODS && subfolders(dir).is_ok_and(|inside| !inside.is_empty() && inside.iter().all(known))
}

/// Whether a folder's name (lower case) is a wrapper's.
fn is_wrapper_name(name: &str) -> bool {
    let number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    WRAPPERS.contains(&name) || name.len() == 4 && number(name) || name.strip_prefix("dlc_").is_some_and(number)
}

fn holds_packs(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("pamt") || x.eq_ignore_ascii_case("paz"))
        })
    })
}

/// Moves everything in `from` into `into`, joining folders that are in both; a file in both is refused (two groups
/// holding the same game path: nothing says which one wins). `root` names files in the error.
fn merge_into(from: &Path, into: &Path, root: &Path) -> Result<()> {
    for entry in std::fs::read_dir(from).map_err(io("read", from))?.flatten() {
        let source = entry.path();
        let target = into.join(entry.file_name());
        if !target.exists() {
            std::fs::rename(&source, &target).map_err(io("move", &source))?;
        } else if source.is_dir() && target.is_dir() {
            merge_into(&source, &target, root)?;
            std::fs::remove_dir(&source).map_err(io("remove", &source))?;
        } else {
            let path = target.strip_prefix(root).unwrap_or(&target).display().to_string();
            return Err(refused(path));
        }
    }
    Ok(())
}

/// Two of an archive's folders hold the same file (`path`, inside the mod): it can't be laid out.
fn refused(path: String) -> Error {
    Error::Refused { what: "File", name: path, reason: "two of the archive's DMM folders hold it".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(root: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_owned()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap().flatten() {
                if e.path().is_dir() {
                    stack.push(e.path());
                } else {
                    out.push(e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        out.sort();
        out
    }

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    #[test]
    fn a_mod_folder_beside_a_plugin_gives_its_game_files() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("OutfitManager.asi", ""),
                ("Outfit Manager/manifest.json", r#"{"title":"Outfits","version":"1.2.6"}"#),
                ("Outfit Manager/files/0012/ui/xml/a.css.merge", ""),
                ("Outfit Manager/lang/en.txt", ""),
                ("fonts/ui/own.txt", ""),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        assert_eq!((meta.title.as_deref(), meta.version.as_deref()), (Some("Outfits"), Some("1.2.6")));
        assert_eq!(
            tree(dir.path()),
            [
                "bin64/Outfit Manager/lang/en.txt",
                "bin64/OutfitManager.asi",
                "bin64/fonts/ui/own.txt",
                "ui/xml/a.css.merge"
            ]
        );
    }

    #[test]
    fn flattens_files_and_groups_and_reads_the_manifest() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                (
                    "manifest.json",
                    r#"{"format":"crimson_browser_mod_v1","title":"Smaller Crosshair","author":"A","version":"1.2","files_dir":"files"}"#,
                ),
                ("files/0012/ui/hud.css", "css"),
                ("files/0009/character/a.pac_xml", "xml"),
                ("README.txt", "read me"),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        assert_eq!(meta.title.as_deref(), Some("Smaller Crosshair"));
        assert_eq!(meta.version.as_deref(), Some("1.2"));
        assert_eq!(tree(dir.path()), ["README.txt", "character/a.pac_xml", "ui/hud.css"]);
    }

    #[test]
    fn reads_modinfo_with_a_bom_and_keeps_game_paths_and_packs_it_cant_read() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("modinfo.json", "\u{feff}{\"name\":\"DamiElf\",\"version\":2.4,\"description\":\"Body\"}"),
                ("character/model/x.pac", "pac"),
                ("0036/0.pamt", "no pack"),
                ("0036/0.paz", "paz"),
                ("Kliff.json", "{\"patches\":[]}"),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        assert_eq!(
            meta,
            Prepared {
                title: Some("DamiElf".into()),
                version: Some("2.4".into()),
                author: None,
                description: Some("Body".into()),
                unsure: false,
                needs_dlc: false,
                relations: Relations { titles: vec!["DamiElf".into()], ..Relations::default() },
                parts: None,
            }
        );
        assert_eq!(tree(dir.path()), ["0036/0.pamt", "0036/0.paz", "Kliff.json", "character/model/x.pac"]);
    }

    #[test]
    fn reads_a_modinfo_block_with_comments_and_that_the_dlc_is_needed() {
        let dir = tempfile::tempdir().unwrap();
        let info =
            "{ // its facts\n\"modinfo\": {\"title\": \"Sails\", \"version\": \"2\", \"requires_dlc\": true,}, }";
        write(dir.path(), &[("mod.json", info), ("ui/hud.css", "")]);
        let meta = prepare(dir.path()).unwrap();
        assert_eq!((meta.title.as_deref(), meta.version.as_deref(), meta.needs_dlc), (Some("Sails"), Some("2"), true));
        // (a module of a pack says it for itself)
        let dir = tempfile::tempdir().unwrap();
        let needs = r#"{"title": "Ship", "requires_dlc": "dlc_01"}"#;
        write(
            dir.path(),
            &[
                ("dmm_pack.json", r#"{"modinfo": {"title": "Pack"}}"#),
                ("Ship/modinfo.json", needs),
                ("Ship/files/0012/ui/a.css", ""),
                ("Town/files/0012/ui/b.css", ""),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        assert_eq!((meta.title.as_deref(), meta.needs_dlc), (Some("Pack"), false));
        assert_eq!(meta.parts.unwrap().list.iter().map(|p| p.needs_dlc).collect::<Vec<_>>(), [true, false]);
    }

    #[test]
    fn the_files_with_the_changes_say_the_version_when_nothing_else_does() {
        let of = |files: &[(&str, &str)]| {
            let dir = tempfile::tempdir().unwrap();
            write(dir.path(), files);
            let made = prepare(dir.path()).unwrap();
            (made.title, made.version, made.author, made.unsure)
        };
        let some = |text: &str| Some(text.to_owned());
        let one = r#"{"modinfo": {"title": "Fast", "version": "1.2", "author": "A"}, "patches": []}"#;
        let two = r#"{"title": "Slow", "version": "1.2", "author": "B", "patches": []}"#;
        assert_eq!(of(&[("Fast.json", one)]), (None, some("1.2"), some("A"), true));
        assert_eq!(of(&[("Fast.json", one), ("Slow.json", two)]), (None, some("1.2"), None, true), "they agree on one");
        let about = r#"{"title": "Speeds", "author": "C"}"#;
        assert_eq!(of(&[("Fast.json", one), ("modinfo.json", about)]), (some("Speeds"), None, some("C"), false));
        assert_eq!(of(&[("Fast.json", one), ("notes.json", about)]), (None, some("1.2"), some("A"), true));
    }

    #[test]
    fn what_a_mod_says_about_others_is_read() {
        let said = |files: &[(&str, &str)]| {
            let dir = tempfile::tempdir().unwrap();
            write(dir.path(), files);
            prepare(dir.path()).unwrap().relations
        };
        let json =
            |info: &str| format!(r#"{{"modinfo": {{{info}}}, "format": 3, "targets": [{{"file": "a.pabgb"}}]}}"#);
        let texts = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>();
        let gems = json(
            r#""title": "Cheap Gems", "requires": ["Boss Gems"], "load_order": {"after": ["Shops"], "priority": 3}"#,
        );
        let bags =
            json(r#""title": "Bags", "requires": "Cheap Gems", "before": ["Shops"], "conflicts_with": ["Sacks"]"#);
        let gems_alone = said(&[("gems.json", &gems)]);
        assert_eq!((gems_alone.titles, gems_alone.needs), (texts(&["Cheap Gems"]), texts(&["Boss Gems"])));
        let both = said(&[("gems.json", &gems), ("bags.json", &bags), ("readme.json", r#"{"title": "Read"}"#)]);
        assert_eq!(both.needs, texts(&[]), "one of them does without");
        assert_eq!(
            (both.after, both.before, both.conflicts),
            (texts(&["Shops"]), texts(&["Shops"]), texts(&["Sacks"]))
        );
        let folder = said(&[("modinfo.json", r#"{"title": "Barber", "requires": "Heroine"}"#), ("ui/a.css", "")]);
        assert_eq!((folder.titles, folder.needs), (texts(&["Barber"]), texts(&["Heroine"])));
        // (a pack's modules, each with a file about itself: what all of them need, the mod does)
        let about = r#"{"title": "One", "requires": ["Heroine", "Hair"], "load_order": {"after": "Shops"}}"#;
        let pack = |other: &str| {
            said(&[
                ("dmm_pack.json", r#"{"title": "Pack"}"#),
                ("One/modinfo.json", about),
                ("One/ui/a.css", ""),
                ("Two/modinfo.json", other),
                ("Two/ui/b.css", ""),
            ])
        };
        let both = pack(r#"{"title": "Two", "requires": "heroine", "load_order": {"conflicts_with": "Sacks"}}"#);
        assert_eq!((both.titles, both.needs), (texts(&["Pack", "One", "Two"]), texts(&["Heroine"])));
        assert_eq!((both.after, both.conflicts), (texts(&["Shops"]), texts(&["Sacks"])));
        assert_eq!(pack("{}").needs, texts(&[]), "the other does without");
    }

    #[test]
    fn a_mod_whose_every_change_is_for_the_dlc_needs_it() {
        let needs = |files: &[(&str, &str)]| {
            let dir = tempfile::tempdir().unwrap();
            write(dir.path(), files);
            let made = prepare(dir.path()).unwrap();
            let parts = made.parts.map_or_default(|parts| parts.list);
            (made.needs_dlc, parts.iter().map(|part| part.needs_dlc).collect::<Vec<_>>())
        };
        let ship = r#"{"modinfo": {"requires_dlc": true}, "format": 3, "targets": [{"file": "a.pabgb"}]}"#;
        let town = r#"{"format": 3, "targets": [{"file": "b.pabgb"}]}"#;
        assert_eq!(needs(&[("ship.json", ship), ("readme.txt", "")]), (true, vec![]));
        assert_eq!(needs(&[("ship.json", ship), ("town.json", town)]), (false, vec![]));
        assert_eq!(needs(&[("ship.json", ship), ("ui/a.css", "")]), (false, vec![]), "the rest is of use without");
        let pack = |other| needs(&[("dmm_pack.json", "{}"), ("A/ship.json", ship), ("B/other.json", other)]);
        assert_eq!(pack(town), (false, vec![true, false]));
        assert_eq!(pack(ship), (true, vec![true, true]));
    }

    #[test]
    fn a_file_about_the_mod_stays_when_the_changes_are_in_it() {
        let changes =
            r#"{"modinfo": {"title": "Stacks"}, "format": 3, "targets": [{"file": "iteminfo.pabgb", "intents": []}]}"#;
        for (files, left) in [
            (&[("mod.json", changes), ("manifest.json", r#"{"title": "Stacks"}"#)][..], &["mod.json"][..]),
            (&[("mod.json", changes), ("Stacks.field.json", changes)], &["Stacks.field.json"]),
            (&[("modinfo.json", r#"{"title": "Stacks", "patches": []}"#), ("a.json", "{}")], &["a.json"]),
        ] {
            let dir = tempfile::tempdir().unwrap();
            write(dir.path(), files);
            assert_eq!(prepare(dir.path()).unwrap().title.as_deref(), Some("Stacks"));
            assert_eq!(tree(dir.path()), left);
        }
    }

    #[test]
    fn prebuilt_packs_become_the_files_in_them() {
        use crate::packs::tests::{group, old_group};
        let text = "<a/>\r\n".repeat(50);
        let look = "character/appearance/kliff.app_xml";
        // (two looks, each a pack with the game's list of packs)
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for (look_of, content) in [("Red", text.as_str()), ("Blue", "<b/>")] {
            old_group(&root.join(look_of).join("0036"), &[(look, content.as_bytes(), 0x32)]);
            write(root, &[(&format!("{look_of}/meta/0.papgt"), "old")]);
        }
        let parts = prepare(root).unwrap().parts.unwrap();
        assert_eq!((parts.kind, parts.list.len()), (PartsKind::Variants, 2));
        assert_eq!(tree(root), [format!("Blue/{look}"), format!("Red/{look}")]);
        assert_eq!(std::fs::read_to_string(root.join("Red").join(look)).unwrap(), text);

        // (what the mod has as a file too is that file's, the newest pack wins, a DLC's go to the same place)
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Mod");
        old_group(&root.join("0036"), &[(look, b"packed", 0), ("ui/a.css", b"36", 2)]);
        old_group(&root.join("0037"), &[("ui/a.css", b"37", 0)]);
        group(&root.join(r"dlc\dlc_01\0020"), &[("gamedata/x.dlc_01.paloc", b"text", 0x30)]);
        write(&root, &[(&format!("files/0009/{look}"), "loose"), ("manifest.json", r#"{"title":"Two"}"#)]);
        assert_eq!(prepare(&root).unwrap().title.as_deref(), Some("Two"));
        assert_eq!(tree(&root), [look, "gamedata/x.dlc_01.paloc", "ui/a.css"]);
        let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
        assert_eq!([read(look), read("ui/a.css"), read("gamedata/x.dlc_01.paloc")], ["loose", "37", "text"]);
    }

    #[test]
    fn a_pack_that_cant_be_taken_apart_stays_whole() {
        use crate::packs::tests::old_group;
        for (path, flags, cut) in [
            ("ui/../../../evil.css", 0, false), // (out of the mod)
            ("ui/c:evil.css", 0, false),
            ("ui/a.css", 0, true),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().join("Mod");
            old_group(&root.join("0036"), &[("ui/fine.css", b"fine", 0), (path, b"some content", flags)]);
            if cut {
                std::fs::write(root.join(r"0036\0.paz"), "fine").unwrap();
            }
            prepare(&root).unwrap();
            assert_eq!(tree(tmp.path()), ["Mod/0036/0.pamt", "Mod/0036/0.paz"], "{path}");
        }
        // (one of the game's own packs, changed: no index says what is in it)
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), &[("0009/0.paz", "")]);
        prepare(tmp.path()).unwrap();
        assert_eq!(tree(tmp.path()), ["0009/0.paz"]);
    }

    #[test]
    fn joins_groups_and_refuses_one_path_twice() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &[("0009/ui/a.css", "a"), ("0012/ui/b.css", "b")]);
        prepare(dir.path()).unwrap();
        assert_eq!(tree(dir.path()), ["ui/a.css", "ui/b.css"]);

        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &[("0009/ui/a.css", "a"), ("0012/ui/a.css", "b")]);
        let e = prepare(dir.path()).unwrap_err();
        assert_eq!(e.to_string(), "File \"ui\\a.css\": two of the archive's DMM folders hold it");
    }

    #[test]
    fn a_pack_keeps_its_modules_in_their_folders() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("dmm_pack.json", r#"{"title":"True Double-Jump","version":"1.0.9c"}"#),
                ("README.txt", "read me"),
                ("Main (required)/modinfo.json", r#"{"name":"Main","description":"Shared files"}"#),
                ("Main (required)/files/0010/actionchart/a.xml", "a"),
                ("Toggle - Kliff/Kliff.json", "{}"),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        assert_eq!(meta.title.as_deref(), Some("True Double-Jump"));
        let parts = meta.parts.unwrap();
        assert_eq!(parts.kind, PartsKind::Modules);
        assert_eq!(
            parts.list,
            [
                Part {
                    folder: "Main (required)".into(),
                    description: Some("Shared files".into()),
                    required: true,
                    one_of: None,
                    needs_dlc: false,
                },
                Part {
                    folder: "Toggle - Kliff".into(),
                    description: None,
                    required: false,
                    one_of: None,
                    needs_dlc: false
                },
            ]
        );
        assert_eq!(tree(dir.path()), ["Main (required)/actionchart/a.xml", "README.txt", "Toggle - Kliff/Kliff.json"]);
    }

    #[test]
    fn folders_holding_the_same_paths_are_variants_and_game_folders_are_not() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("modinfo.json", r#"{"title":"Body"}"#),
                ("01 - Elf/files/0009/character/body.pac", "elf"),
                ("01 - Elf/readme.txt", "elf"),
                ("02 - Human/character/body.pac", "human"),
                ("02 - Human/character/human.dds", "human"),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        let parts = meta.parts.unwrap();
        assert_eq!(parts.kind, PartsKind::Variants);
        assert_eq!(parts.list.iter().map(|p| p.folder.as_str()).collect::<Vec<_>>(), ["01 - Elf", "02 - Human"]);
        assert_eq!(
            tree(dir.path()),
            [
                "01 - Elf/character/body.pac",
                "01 - Elf/readme.txt",
                "02 - Human/character/body.pac",
                "02 - Human/character/human.dds"
            ]
        );

        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &[("character/body.pac", "a"), ("ui/hud.css", "b"), ("dmm_pack.json", "{}")]);
        assert!(prepare(dir.path()).unwrap().parts.is_some(), "a pack's folders are modules");
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &[("character/body.pac", "a"), ("ui/hud.css", "b")]);
        assert_eq!(prepare(dir.path()).unwrap().parts, None);
    }

    #[test]
    fn mods_side_by_side_are_modules_and_folders_of_pictures_nothing() {
        let parts = |files: &[(&str, &str)]| {
            let tmp = tempfile::tempdir().unwrap();
            write(tmp.path(), files);
            let prepared = prepare(tmp.path()).unwrap();
            (prepared.title, prepared.parts.map(|p| (p.kind, p.list.len())), tree(tmp.path()))
        };
        let dyes = (r"Armor Dyes\mod.json", r#"{"title": "Dyes"}"#);
        let (_, found, files) = parts(&[
            dyes,
            (r"Armor Dyes\0008\gamedata\a.x", ""),
            (r"Armor\0009\character\b.pac", ""),
            (r"Pictures\1.png", ""),
        ]);
        assert_eq!(found, Some((PartsKind::Modules, 2)));
        assert_eq!(files, ["Armor Dyes/gamedata/a.x", "Armor/character/b.pac", "Pictures/1.png"]);
        // (one of them, beside pictures: it is the mod)
        let (title, found, files) =
            parts(&[dyes, (r"Armor Dyes\files\ui\a.css", ""), (r"Pictures\1.png", ""), ("r.txt", "")]);
        assert_eq!((title.as_deref(), found), (Some("Dyes"), None));
        assert_eq!(files, ["Pictures/1.png", "r.txt", "ui/a.css"]);
        // (a readme and a picture of one name on both levels)
        let ui = (r"Dyes\ui\a.css", "");
        let (_, _, files) = parts(&[
            ui,
            (r"Dyes\r.txt", "the mod's"),
            ("r.txt", "all"),
            (r"Dyes\Pictures\1.png", "same"),
            (r"Pictures\1.png", "same"),
        ]);
        assert_eq!(files, ["Pictures/1.png", "r (Dyes).txt", "r.txt", "ui/a.css"]);
        // (variants, with pictures beside them; and nothing that says these are mods)
        let (_, found, _) = parts(&[(r"A\files\ui\a.css", ""), (r"B\files\ui\a.css", ""), (r"Pictures\1.png", "")]);
        assert_eq!(found, Some((PartsKind::Variants, 2)));
        // (the interface's pages are the game's, not readmes)
        let (_, found, _) = parts(&[(r"A\ui\hud.html", "1"), (r"B\ui\hud.html", "2"), (r"Docs\ui.html", "")]);
        assert_eq!(found, Some((PartsKind::Variants, 2)));
        assert_eq!(parts(&[(r"A\a.dds", ""), (r"B\b.dds", "")]).1, None);
        assert_eq!(parts(&[(r"A\ui\a.css", ""), (r"B\ui\b.css", ""), ("a.json", "{}")]).1, None);
    }

    #[test]
    fn a_dlcs_files_have_the_games_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let loader =
            [(r"bin64\modloader.asi", ""), (r"mods\dlc_01\gamedata\s.dlc_01.x", ""), (r"mods\gamedata\s.x", "")];
        write(tmp.path(), &loader);
        prepare(tmp.path()).unwrap();
        assert_eq!(tree(tmp.path()), ["bin64/modloader.asi", "gamedata/s.dlc_01.x", "gamedata/s.x"]);
        // (a tool's own `mods` is something else)
        let tool = tempfile::tempdir().unwrap();
        write(tool.path(), &[(r"mods\Example\ui\a.css", ""), ("Manager.exe", "")]);
        prepare(tool.path()).unwrap();
        assert_eq!(tree(tool.path()), ["Manager.exe", "mods/Example/ui/a.css"]);
    }

    #[test]
    fn a_plugins_own_files_go_with_it_also_beside_variants() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), &[("Look.asi", ""), ("Look_names.tsv", ""), ("Look_Readme.txt", ""), ("Looking.dat", "")]);
        write(
            tmp.path(),
            &[("Look_items.json", r#"{"patches":[{"game_file":"a"}]}"#), ("Look.json", r#"{"patches":[]}"#)],
        );
        write(tmp.path(), &[(r"A\0009\ui\a.css", ""), (r"B\0009\ui\a.css", "")]);
        assert_eq!(prepare(tmp.path()).unwrap().parts.unwrap().kind, PartsKind::Variants);
        let there = [
            "A/ui/a.css",
            "B/ui/a.css",
            "Look.json",
            "Look_Readme.txt",
            "Look_items.json",
            "Looking.dat",
            "bin64/Look.asi",
            "bin64/Look_names.tsv",
        ];
        assert_eq!(tree(tmp.path()), there, "DMM's patches stay where they are used");
    }

    #[test]
    fn reshade_presets_go_into_bin64_whatever_their_names() {
        let tmp = tempfile::tempdir().unwrap();
        let preset = "PreprocessorDefinitions=\nTechniques=Clarity@Clarity.fx\n";
        write(tmp.path(), &[("My Look 1.4.ini", preset), ("other.ini", "[A]"), (r"reshade-shaders\Shaders\a.fx", "")]);
        write(tmp.path(), &[(r"ui\a.css", "")]);
        prepare(tmp.path()).unwrap();
        let there = ["bin64/My Look 1.4.ini", "bin64/reshade-shaders/Shaders/a.fx", "other.ini", "ui/a.css"];
        assert_eq!(tree(tmp.path()), there);
    }

    #[test]
    fn a_plugin_packed_with_the_whole_game_folder_leaves_the_games_files_out() {
        let made = |files: &[&str]| {
            let dir = tempfile::tempdir().unwrap();
            write(dir.path(), &files.iter().map(|f| (*f, "x")).collect::<Vec<_>>());
            prepare(dir.path()).unwrap();
            tree(dir.path())
        };
        let kept = ["bin64/Mine.asi", "bin64/Mine.ini", "bin64/helper.dll"];
        let games = ["bin64/CrimsonDesert.exe", "bin64/sl.dlss.dll"];
        assert_eq!(made(&[&kept[..], &games].concat()), kept);
        assert_eq!(made(&["Mine.asi", "Mine.ini", "helper.dll", "CrimsonDesert.exe", "SL.dlss.dll"]), kept);
        assert_eq!(made(&["bin64/Mine.asi", "bin64/sl.dlss.dll"]).len(), 2, "a library it brings on purpose");
    }

    #[test]
    fn native_files_and_their_own_go_into_bin64() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("CombatEvolved.asi", "asi"),
                ("CombatEvolved.ini", "ini"),
                ("EquipEverything.ini", "ini"),
                ("CombatEvolved.json", "its settings"),
                ("Combat Evolved.json", "a DMM patch"),
                ("README.txt", "read me"),
                ("fonts/a.ttf", "font"),
                ("files/0009/character/a.pac", "pac"),
                ("ui/hud.css", "css"),
                ("bin64/helper.dll", "dll"),
            ],
        );
        prepare(dir.path()).unwrap();
        assert_eq!(
            tree(dir.path()),
            [
                "Combat Evolved.json",
                "README.txt",
                "bin64/CombatEvolved.asi",
                "bin64/CombatEvolved.ini",
                "bin64/CombatEvolved.json",
                "bin64/EquipEverything.ini",
                "bin64/fonts/a.ttf",
                "bin64/helper.dll",
                "character/a.pac",
                "ui/hud.css",
            ]
        );

        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &[("Settings.ini", "not an ASI's"), ("ui/hud.css", "css")]);
        prepare(dir.path()).unwrap();
        assert_eq!(tree(dir.path()), ["Settings.ini", "ui/hud.css"], "nothing moves without a native file");
    }
}
