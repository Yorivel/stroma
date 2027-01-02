//! A profile's mods, made ready for the game (docs/ARCHITECTURE.md, "What happens at a launch").
//!
//! 1. [`read`]: the profile's enabled mods (load order, then `Game Output\` on top) compiled into the virtual file system's
//!    index (`stroma-vfs`), which wins each path. The Conflicts view and the Explorer show the same one ([`compile`]).
//! 2. [`prepare`]: what the plugin makes from the mods' files ([`make`](stroma_game_api::GamePlugin::make)) lies over them, and all
//!    of it is written into `Generated\`, where `StromaVFS.dll` reads it in the game. The game's folder isn't touched.
//!
//! **A session** is how mods reached Crimson Desert before the virtual file system did, and is still there for a game with neither
//! a folder DLL nor an exe that Stroma starts itself. No supported game is one. Every path then needs another way into the
//! game: the plugin's loader serves it ([`serves`](stroma_game_api::GamePlugin::serves)), or it is put there
//! ([`deploys`](stroma_game_api::GamePlugin::deploys)).
//!
//! - [`build`] sorts the paths by that.
//! - [`deploy`]: those files copied into the game's folder, a game file in the way set aside, and the folder's file list
//!   taken; all of it recorded in `Generated\Session.toml` before anything is written, so a session cut short (a crash,
//!   a power cut) is undone by the next [`end`].
//! - [`end`]: the deployed files taken out (one the game changed goes to `Game Output\`), the files set aside put back, and
//!   every file that is new in the game's folder moved to `Game Output\` (paths kept), as MO2's overwrite folder
//!   collects them. The game's folder is as it was.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stroma_game_api::{mod_of, step, Content, GamePlugin, Made, Making, ModCopy, ModFile, Progress, Start, PART};
use stroma_vfs::launch::Mapping;
use stroma_vfs::{made, Index, Layer, Side};

use crate::clash_news::Between;
use crate::error::{io, Error, Result};
use crate::files::{self, name_key, same_name, Document, FolderName};
use crate::games::packed_marks::Brought;
use crate::library::check::Judge;
use crate::library::load_order::{Entry, LoadOrder};
use crate::library::mod_info::{self, PartsChoice as _};
use crate::library::rules::{Rule, Rules};
use crate::library::GameSetup;
use crate::steps::Steps;

/// The session's record in `Generated\`.
const RECORD: &str = "Session.toml";
/// The compiled index in `Generated\`, as `stroma_vfs::stored` writes it.
pub const INDEX: &str = "Index.bin";
/// The folder in `Generated\` for what the plugin makes from the mods of the index [`INDEX`] (another index, named
/// `Launch Index.bin`, has `Launch Files`).
const MADE: &str = "Files";
/// Where game files a mod replaces wait in `Generated\` during a session.
const SET_ASIDE: &str = "Set Aside";

/// The name of the layer with what the game wrote, above every mod.
pub const OUTPUT: &str = "Game Output";

/// The layers of the profile's `order`: each enabled mod (its files; a mod with parts: its own files, then each part
/// it uses), in load order, then `Game Output\` above them all.
pub fn layers(setup: &GameSetup, order: &LoadOrder) -> Vec<Layer> {
    let mut layers = Vec::new();
    for entry in &order.entries {
        let Entry::Mod { name, enabled: true, choice, .. } = entry else { continue };
        let dir = setup.mods_dir().join(name);
        if !dir.is_dir() {
            continue; // (a mod folder gone: the mod list says so)
        }
        let info = setup.mod_info(name);
        let parts = info.parts();
        let mut skip = vec![mod_info::FILE.to_owned()];
        skip.extend(info.picture.clone());
        if let Some(parts) = &parts {
            skip.extend(parts.list.iter().map(|p| p.folder.clone()));
        }
        layers.push(Layer { name: name.to_string(), dir: dir.clone(), target: String::new(), skip });
        if let Some(parts) = parts {
            let used = match parts.resolve(choice.as_ref()) {
                crate::library::load_order::Choice::Modules(on) => on,
                crate::library::load_order::Choice::Variant(v) => vec![v],
            };
            for part in used {
                let name = format!("{name}{PART}{part}");
                layers.push(Layer { name, dir: dir.join(&part), target: String::new(), skip: Vec::new() });
            }
        }
    }
    let output = setup.output_dir();
    if output.is_dir() {
        layers.push(Layer { name: OUTPUT.into(), dir: output, target: String::new(), skip: Vec::new() });
    }
    layers
}

/// Leaves the game's exe out of the `layers` that have one of their own, and names their mods with it. The exe that runs is
/// the game's (Stroma or Steam starts it), and it reads its own file: given a mod's in its place, a copy protection ends it
/// (Steam's: "Application load error"). Not where a mod's loader starts the exe, which gets the one the mods bring.
fn leave_out_the_exe(layers: &mut [Layer], plugin: Option<&dyn GamePlugin>) -> Vec<(String, &'static str)> {
    let Some(plugin) = plugin.filter(|p| !matches!(p.start(), Start::Exe { through: [_, ..], .. })) else {
        return Vec::new();
    };
    let exe = plugin.game().exe;
    let mut mods: Vec<(String, &str)> = Vec::new();
    for layer in layers.iter_mut().filter(|l| l.dir.join(exe).is_file()) {
        layer.skip.push(exe.to_owned());
        if !mods.iter().any(|(name, _)| name == owner(layer)) {
            mods.push((owner(layer).to_owned(), exe));
        }
    }
    mods
}

/// Leaves out the `layers` of parts that need the game's DLC where it isn't installed, and names them. (A whole mod that
/// does is left out before: [`GameSetup::without_broken`].)
fn leave_out_dlc_parts(setup: &GameSetup, layers: &mut Vec<Layer>, judge: Judge) -> Vec<String> {
    let mut left = Vec::new();
    if judge.lacks_dlc() {
        layers.retain(|layer| {
            let Some((name, part)) = layer.name.split_once(PART) else { return true };
            let Ok(name) = FolderName::new(name) else { return true };
            let needs = setup.mod_info(&name).part.iter().any(|p| p.needs_dlc && p.folder == part);
            if needs {
                left.push(layer.name.clone());
            }
            !needs
        });
    }
    left
}

/// What a launch builds.
#[derive(Debug)]
pub struct Built {
    /// The game paths put into the game's folder for the session, with the file each comes from.
    pub deployed: Vec<(String, PathBuf)>,
    /// How many paths the plugin's loader serves.
    pub served: usize,
    /// The game paths nothing can put into the game yet (no virtual file system, no loader for them).
    pub unserved: Vec<String>,
}

/// Compiles the profile's mods over the game's `folder` and writes the index into `Generated\` (`profile` is the
/// profile's folder, as [`prepare`] has it).
pub fn build(
    setup: &GameSetup,
    order: &LoadOrder,
    profile: &Path,
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
) -> Result<Built> {
    let index = prepare(setup, order, profile, folder, plugin, INDEX, &|_, _| Ok(()))?.index;
    let (mut deployed, mut served, mut unserved) = (Vec::new(), 0, Vec::new());
    for file in index.files() {
        if plugin.is_some_and(|p| p.deploys(&file.path)) {
            deployed.push((file.path.clone(), file.source.clone()));
        } else if plugin.is_some_and(|p| p.serves(&file.path)) {
            served += 1;
        } else {
            unserved.push(file.path.clone());
        }
    }
    Ok(Built { deployed, served, unserved })
}

/// A profile's mods, ready for the game.
#[derive(Debug)]
pub struct Prepared {
    /// Who wins each path.
    pub index: Index,
    /// What the index is made of.
    pub layers: Vec<Layer>,
    /// The broken mods left out, what of the others the plugin couldn't use, and their files nothing can bring into the
    /// game, in words for the user.
    pub notes: Vec<String>,
    /// What else there is to know about them ([`new_to_tell`]).
    pub told: Vec<String>,
    /// Where they contradict each other, as far as making them ready showed it.
    pub clashes: Vec<Between>,
    /// What the game has to be started with for them, besides its usual arguments.
    pub arguments: Vec<&'static str>,
    /// What the mods want in the game's settings: a launch puts it in ([`crate::mod_settings`]).
    pub settings: Vec<stroma_game_api::Setting>,
    /// The mods that bring each file, for the marks of the game's own ones ([`crate::games::packed_marks`]).
    pub brought: Brought,
}

/// What the user was told about a game's mods at a launch: each thing once.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Told {
    told: std::collections::BTreeSet<String>,
    clashes: std::collections::BTreeSet<String>,
}

impl files::Document for Told {
    const HEADER: &'static str =
        "What Stroma told you about the mods when it started the game: it tells each once. Safe to delete (it tells it again).";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("told", "The messages."),
        ("clashes", "The places where two mods contradict each other: the mod that wins, the other one, the file, and what each has."),
    ];
}

/// `Generated\Told.toml`'s name.
const TOLD: &str = "Told.toml";

/// What of `told` ([`Prepared::told`]) the user wasn't told before.
pub fn new_to_tell(setup: &GameSetup, told: &[String]) -> Vec<String> {
    let before = Told::read_or_default(&setup.generated_dir().join(TOLD));
    told.iter().filter(|one| !before.told.contains(*one)).cloned().collect()
}

/// Those of `clashes` ([`Prepared::clashes`]) the user wasn't told before.
pub fn new_clashes(setup: &GameSetup, clashes: &[Between]) -> Vec<Between> {
    let before = Told::read_or_default(&setup.generated_dir().join(TOLD));
    clashes.iter().filter(|one| !before.clashes.contains(&one.what)).cloned().collect()
}

/// Keeps that the user was told `new` ([`new_to_tell`]) and `clashes`: only once they get to see it.
pub fn keep_told(setup: &GameSetup, new: Vec<String>, clashes: &[Between]) {
    if new.is_empty() && clashes.is_empty() {
        return;
    }
    let path = setup.generated_dir().join(TOLD);
    let mut told = Told::read_or_default(&path);
    told.told.extend(new);
    told.clashes.extend(clashes.iter().map(|one| one.what.clone()));
    if let Err(e) = told.write(&path) {
        log::warn!("what was told isn't kept, so it will be told again: {e}");
    }
}

/// Writes what the plugin made (`made`) into `dir`, and removes what an earlier launch left there.
fn write_made(made: &[Made], dir: &Path, progress: Progress) -> Result<()> {
    let mut keep = HashSet::new();
    for (done, file) in made.iter().enumerate() {
        // (from here on it isn't stopped: files half written would no longer fit the index beside them)
        let _ = step(progress, [0.0, 1.0], done, made.len(), "Writing the prepared files");
        let path = dir.join(&file.path);
        match &file.content {
            Content::Bytes(bytes) if std::fs::read(&path).ok().as_ref() == Some(bytes) => {}
            Content::Bytes(bytes) => files::write_atomic(&path, bytes)?,
            Content::Same(source) => files::stand_in(source, &path)?,
            Content::Copy(source) => files::copy_of(source, &path)?,
            Content::Made(other) => files::stand_in(&dir.join(other), &path)?,
        }
        keep.insert(name_key(&file.path));
    }
    if dir.is_dir() {
        for old in game_paths(dir)?.into_iter().filter(|p| !keep.contains(&name_key(p))) {
            let old = dir.join(old);
            std::fs::remove_file(&old).map_err(io("remove", &old))?;
        }
    }
    Ok(())
}

/// Gets the profile's mods (`order`) ready for the game in `folder`: compiled ([`compile`]), what the plugin makes from
/// them written into `Generated\` as a layer over them all, and the index written there as `name`, with which of the
/// game's files that was made from (`stroma_vfs::made`: after a game update the mods wait for the next launch), and
/// the profile's own saves and settings beside it (`profile` is its folder; `profile_folders::write`). `progress` is
/// told how far it is, and what it does.
pub fn prepare(
    setup: &GameSetup,
    order: &LoadOrder,
    profile: &Path,
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
    name: &str,
    progress: Progress,
) -> Result<Prepared> {
    progress(0.0, "Reading the mods")?;
    prepare_read(setup, read(setup, order, folder, plugin)?, profile, folder, plugin, name, progress)
}

/// [`prepare`] for `mods` that were just read ([`read`]): nothing may have changed them since.
pub fn prepare_read(
    setup: &GameSetup,
    mods: Mods,
    profile: &Path,
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
    name: &str,
    progress: Progress,
) -> Result<Prepared> {
    // (the parts of the work, roughly by how long they take)
    const COMPILED: f32 = 0.1;
    const MADE_ALL: f32 = 0.8;
    let Mods { order, mut index, mut layers, mut left, mut steps } = mods;
    steps.go_on();
    no_clash(setup, &index, &layers)?;
    let mut brought = brought_by(&index, &layers);
    let making = |done: f32, doing: &str| progress(COMPILED + done * (MADE_ALL - COMPILED), doing);
    let dir = setup.generated_dir().join(name.replace(INDEX, MADE));
    let Making { made, unready, unused, notes, mut told, clashes, arguments, outside, folders, settings } = match plugin
    {
        Some(plugin) => {
            let over = wins_over(&order, &layers);
            plugin.make(folder, &mod_files(&index, &layers, &over), &dir, &making)?
        }
        None => Making::default(),
    };
    // (a file that goes elsewhere than it lies in its mod)
    for file in &made {
        let Content::Same(source) = &file.content else { continue };
        if let Some(layer) = layers.iter().rfind(|layer| source.starts_with(&layer.dir)) {
            brought.entry(file.path.clone()).or_default().insert(owner(layer).to_owned());
        }
    }
    let clashes = crate::clash_news::between(&clashes, &order, &layers);
    steps.done("have the plugin make files");
    progress(MADE_ALL, "")?; // (the last time it can be stopped: nothing is written yet)
    let from: std::collections::BTreeSet<&str> = made.iter().flat_map(|m| &m.from).map(String::as_str).collect();
    let stamps = made::describe(folder, from).map_err(io("read", folder))?;
    write_made(&made, &dir, &|done, doing| progress(MADE_ALL + done * (1.0 - MADE_ALL), doing))?;
    steps.done("write them");
    // (a stale list of the game's packs, laid over the game's own, could keep it from finding its files)
    for layer in layers.iter_mut().filter(|_| !unready.is_empty()) {
        layer.skip.extend(unready.iter().cloned());
    }
    // (only that mod's: another may have a good one at the same place)
    for layer in &mut layers {
        let inside = unused.iter().filter_map(|file| file.strip_prefix(&layer.dir).ok());
        layer.skip.extend(inside.map(|file| file.to_string_lossy().into_owned()));
    }
    if !made.is_empty() {
        log::info!("{}: {} file(s) made from the mods' into {}", setup.dir.display(), made.len(), dir.display());
        let over = Layer { name: "Generated".into(), dir: dir.clone(), target: String::new(), skip: Vec::new() };
        layers.push(over);
    }
    if !made.is_empty() || !unready.is_empty() || !unused.is_empty() {
        index = compile_layers(setup, &layers, &order.rules, folder, plugin)?;
        steps.done("compile it again");
    }
    // (that file itself, not the one standing in for it: a copy on a drive without hard links)
    for file in &made {
        if let Content::Made(other) = &file.content {
            index.point(&file.path, dir.join(other));
        }
    }
    let path = setup.generated_dir().join(name);
    files::write_atomic(&path, &index.to_bytes())?;
    made::write(&path, &stamps).map_err(io("write the game's files' times beside", &path))?;
    steps.done("write the index");
    let listed = plugin
        .and_then(GamePlugin::plugin_files)
        .zip(plugin.map(|p| p.game().exe))
        .map(|(files, exe)| crate::plugin_files::write(files, folder, &order, (&index, &layers), (exe, &path)));
    let crate::plugin_files::Written { maps: mut first, notes: plugin_notes, told: of_plugins } =
        listed.transpose()?.unwrap_or_default();
    told.extend(of_plugins);
    first.extend(stand_ins(outside, plugin, folder, &path, name)?);
    first.extend(crate::reshade::mappings(setup, &order, profile, folder, (&index, &layers)));
    for (real, inside) in &folders {
        let to = folder.join(inside).to_string_lossy().into_owned();
        let from = crate::profile_folders::real(real).into_iter();
        first.extend(from.map(|from| Mapping {
            from: from.to_string_lossy().into_owned(),
            to: to.clone(),
            file: false,
        }));
    }
    crate::profile_folders::write(plugin, profile, first, &path)?;
    steps.done("write the lists beside it");
    log::info!("{}: {name} made in {steps}", setup.dir.display());
    let _ = progress(1.0, "");
    left.extend(notes);
    left.extend(plugin_notes);
    if let Some(first) = unready.first() {
        let (files, they) = if unready.len() == 1 { ("file", "it goes") } else { ("files", "they go") };
        left.push(format!(
            "{} {files} of the mods can't reach the game (the first: {first}): Stroma doesn't know where {they}, or \
             can't use the kind.",
            unready.len()
        ));
    }
    Ok(Prepared { index, layers, notes: left, told, clashes, arguments, settings, brought })
}

/// The files the plugin makes for places outside the game's folder (`outside`: each place and its bytes), written beside the index
/// at `path`, called `name`, and laid over the real ones.
fn stand_ins(
    outside: Vec<(&'static str, Vec<u8>)>,
    plugin: Option<&dyn GamePlugin>,
    folder: &Path,
    path: &Path,
    name: &str,
) -> Result<Vec<Mapping>> {
    let mod_order = plugin.and_then(GamePlugin::mod_order);
    let mut maps = Vec::new();
    for (real, bytes) in outside {
        let bytes = with_users(mod_order.as_ref(), real, folder, bytes);
        let file = real.rsplit('\\').next().unwrap_or(real);
        let own = path.with_file_name(name.replace(INDEX, file));
        files::write_atomic(&own, &bytes)?;
        let to = own.to_string_lossy().into_owned();
        maps.extend(crate::profile_folders::real(real).into_iter().map(|real| Mapping {
            from: real.to_string_lossy().into_owned(),
            to: to.clone(),
            file: true,
        }));
    }
    Ok(maps)
}

/// The mods that bring each file of `index`, `Game Output` left out.
fn brought_by(index: &Index, layers: &[Layer]) -> Brought {
    let of = |file: &stroma_vfs::Provided| {
        let mods = file.losers.iter().chain([&file.winner]).map(|&layer| owner(&layers[layer]).to_owned());
        (file.path.clone(), mods.filter(|name| !same_name(name, OUTPUT)).collect())
    };
    index.files().map(of).collect()
}

/// `made`, the plugin's own of the file at `real`; the game's list of mods with what the user's own says of those in the game's
/// `folder` itself.
fn with_users(order: Option<&stroma_game_api::ModOrder>, real: &str, folder: &Path, made: Vec<u8>) -> Vec<u8> {
    let Some(order) = order.filter(|order| order.list == real) else { return made };
    let users = crate::profile_folders::real(real).into_iter().find_map(|real| std::fs::read(real).ok());
    users.map_or_else(|| made.clone(), |users| (order.with)(&made, &users, folder))
}

/// The enabled mods of `order` that bring programs (ASI plugins, DLLs): the ones a game update breaks, as they are
/// written for one version of its code.
pub fn mods_with_code(setup: &GameSetup, order: &LoadOrder) -> Result<Vec<String>> {
    let mut mods = Vec::new();
    for layer in layers(setup, order).into_iter().filter(|l| l.dir != setup.output_dir()) {
        let code = |path: &String| {
            let end = path.rsplit('.').next().unwrap_or_default();
            ["asi", "dll"].iter().any(|code| end.eq_ignore_ascii_case(code))
        };
        let name = owner(&layer).to_owned();
        if !mods.contains(&name) && game_paths(&layer.dir)?.iter().any(code) {
            mods.push(name);
        }
    }
    Ok(mods)
}

/// The index a launch builds of the enabled mods of `order` over the game in `folder` (a broken mod left out, as a
/// launch leaves it out), with its layers: what the Conflicts view and the Explorer show.
pub fn compile(
    setup: &GameSetup,
    order: &LoadOrder,
    folder: &Path,
    plugin: Option<&dyn stroma_game_api::GamePlugin>,
) -> Result<(stroma_vfs::Index, Vec<Layer>)> {
    let Mods { index, layers, .. } = read(setup, order, folder, plugin)?;
    Ok((index, layers))
}

/// The enabled mods of a profile, read and compiled ([`read`]): a launch looks at them for what doesn't fit and then plays
/// them, without reading all of it twice (#150).
#[derive(Debug)]
pub struct Mods {
    /// The load order without the broken ones.
    order: LoadOrder,
    pub index: Index,
    pub layers: Vec<Layer>,
    /// What was left out, in words for the user.
    left: Vec<String>,
    steps: Steps,
}

/// Reads the enabled mods of `order` over the game in `folder` ([`compile`]).
pub fn read(setup: &GameSetup, order: &LoadOrder, folder: &Path, plugin: Option<&dyn GamePlugin>) -> Result<Mods> {
    let mut steps = Steps::begin();
    let judge = Judge { plugin, game: Some(folder) };
    let (order, mut left) = setup.without_broken(order, judge);
    steps.done("look for broken mods");
    let mut layers = layers(setup, &order);
    let parts = leave_out_dlc_parts(setup, &mut layers, judge);
    left.extend(
        parts.iter().map(|part| format!("{part} was left out. It needs the game's DLC, which isn't installed.")),
    );
    left.extend(leave_out_the_exe(&mut layers, plugin).into_iter().map(|(name, exe)| {
        format!("{name}: its {exe} isn't used, as Stroma starts the game's own. Delete it from the mod to not be told again.")
    }));
    steps.done("list what is on");
    let index = index_of(&layers, &order.rules, folder, plugin)?;
    steps.done("compile the index");
    Ok(Mods { order, index, layers, left, steps })
}

/// The index of `layers` over the game in `folder`, with `rules` in it (not where the plugin merges the mods' files and all of
/// them count); where `plugin` says that only a file's name counts, with one mod's copies of each name.
fn index_of(layers: &[Layer], rules: &[Rule], folder: &Path, plugin: Option<&dyn GamePlugin>) -> Result<Index> {
    let mut index = Index::compile(folder, layers).map_err(io("read the mods for", folder))?;
    let mods = &mods_of(layers);
    let rules = rules_over(rules, layers, mods);
    let order = |copies: &[(usize, &str)]| {
        let of_mods: Vec<(usize, &str)> = copies.iter().map(|&(layer, path)| (mods[layer], path)).collect();
        let order = rules.arrange(&of_mods)?;
        // (a mod's own files and its parts stay together, in their own order)
        let its = |of: usize| (0..layers.len()).filter(move |&layer| mods[layer] == of);
        Some(order.into_iter().flat_map(its).collect())
    };
    if rules.any_loose() {
        index.arrange(layers, |path| plugin.is_none_or(|p| !p.shares(path) || p.ordered(path)), &order);
    }
    if let Some(plugin) = plugin {
        index.one_of_each_name(layers, |path| plugin.by_name(path), |at| mods[at], &order);
    }
    Ok(index)
}

/// Each layer's mod: the first layer that is of it.
pub fn mods_of(layers: &[Layer]) -> Vec<usize> {
    let mut first = std::collections::HashMap::new();
    layers.iter().enumerate().map(|(at, layer)| *first.entry(owner(layer)).or_insert(at)).collect()
}

/// `rules` over the mods of `layers` ([`mods_of`]). Game Output is no mod: a rule can't hide what the game wrote from it.
pub fn rules_over(rules: &[Rule], layers: &[Layer], mods: &[usize]) -> Rules {
    let layer_of = |name: &str| layers.iter().position(|layer| same_name(owner(layer), name));
    Rules::over(rules, |name| layer_of(name).filter(|_| !same_name(name, OUTPUT)).map(|at| mods[at]))
}

/// The mod a layer is of.
pub fn owner(layer: &Layer) -> &str {
    mod_of(&layer.name)
}

/// For each of `layers`, the layers of the mods `order`'s rules let its mod win over with all its files, or inside packed
/// files.
pub fn wins_over(order: &LoadOrder, layers: &[Layer]) -> Vec<Vec<usize>> {
    let mods = mods_of(layers);
    let rules = rules_over(&order.rules, layers, &mods);
    let over = |layer: usize| (0..layers.len()).filter(|&l| rules.in_archives(mods[layer], mods[l])).collect();
    (0..layers.len()).map(over).collect()
}

/// The mods' files as the plugin gets them: each path of `index` with every layer's copy, and the layers each layer's
/// mod wins over ([`wins_over`]).
pub fn mod_files<'a>(index: &'a Index, layers: &'a [Layer], over: &'a [Vec<usize>]) -> Vec<ModFile<'a>> {
    let copy = |order: usize, source: PathBuf| ModCopy { order, from: &layers[order].name, source, over: &over[order] };
    let of = |file: &'a stroma_vfs::Provided| ModFile {
        path: &file.path,
        copies: (file.losers.iter().map(|&l| copy(l, layers[l].dir.join(&file.path))))
            .chain([copy(file.winner, file.source.clone())])
            .collect(),
    };
    index.files().map(of).collect()
}

/// `layers` compiled with `rules` over the game's `folder`: refused when a path is a file in one place and a
/// folder in another (each logged).
fn compile_layers(
    setup: &GameSetup,
    layers: &[Layer],
    rules: &[Rule],
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
) -> Result<Index> {
    let index = index_of(layers, rules, folder, plugin)?;
    no_clash(setup, &index, layers)?;
    Ok(index)
}

/// Refuses an `index` of `layers` in which a path is a file in one place and a folder in another (each logged).
fn no_clash(setup: &GameSetup, index: &Index, layers: &[Layer]) -> Result<()> {
    for c in index.clashes() {
        log::warn!(
            "mod list: {} is a file in one place and a folder in another ({:?} / {:?})",
            c.path,
            c.file,
            c.folder
        );
    }
    if let Some(clash) = index.clashes().first() {
        let side = |s: Side| match s {
            Side::Game => "the game's folder".to_owned(),
            Side::Layer(i) => format!("\"{}\"", layers[i].name),
        };
        let more = index.clashes().len() - 1;
        return Err(Error::refused(
            "Mod list",
            setup.dir.display().to_string(),
            format!(
                "{} is a file in {} but a folder in {}{}: change one of them (the log lists every clash)",
                clash.path,
                side(clash.file),
                side(clash.folder),
                if more > 0 { format!(", and {more} more like it") } else { String::new() }
            ),
        ));
    }
    Ok(())
}

/// A session's record (`Generated\Session.toml`): what [`end`] undoes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Session {
    /// The game's folder.
    pub game: PathBuf,
    /// The files put into it: game path, and its size and modified time as written (a change means the game wrote it).
    pub deployed: Vec<(String, u64, u64)>,
    /// The game's own files set aside for the session (game paths).
    pub set_aside: Vec<String>,
    /// The folders made for deployed files (removed again when left empty), deepest last.
    pub made: Vec<String>,
    /// Every file in the game's folder before the session (as [`name_key`] of its game path).
    pub before: Vec<String>,
    /// Where what the game wrote goes: the Game Output of the profile it plays, which may not be the one open when the
    /// session ends (none in a record of an earlier version: the shared one).
    pub output: Option<PathBuf>,
}

impl Document for Session {
    const HEADER: &'static str = "A game session Stroma started: what it put into the game's folder, to take out again
when the game ends. Stroma reads this at the next launch if it couldn't finish (a crash). Don't edit it.";
}

/// Puts the built files into the game's `folder` for a session (see the module notes).
pub fn deploy(setup: &GameSetup, folder: &Path, built: &Built) -> Result<Session> {
    let record = setup.generated_dir().join(RECORD);
    if record.exists() {
        return Err(Error::refused("Session", setup.dir.display().to_string(), "the last one isn't finished"));
    }
    let output = Some(setup.output_dir());
    let mut session = Session { game: folder.to_owned(), before: game_files(folder)?, output, ..Session::default() };
    let before: HashSet<&String> = session.before.iter().collect();
    for (path, _) in &built.deployed {
        if before.contains(&name_key(path)) {
            session.set_aside.push(path.clone());
        }
        let mut dir = Path::new(path).parent();
        while let Some(d) = dir.filter(|d| !d.as_os_str().is_empty()) {
            if !folder.join(d).is_dir() {
                let d = d.display().to_string();
                if !session.made.contains(&d) {
                    session.made.push(d);
                }
            }
            dir = d.parent();
        }
    }
    session.made.sort_by_key(|d| d.matches('\\').count());
    session.write(&record)?; // (first: what follows is undone from it)
    for path in &session.set_aside {
        move_file(&folder.join(path), &setup.generated_dir().join(SET_ASIDE).join(path))?;
    }
    for (path, source) in &built.deployed {
        let to = folder.join(path);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(io("create", parent))?;
        }
        std::fs::copy(source, &to).map_err(io("copy", source))?;
        let (size, modified) = stamp(&to).map_err(io("read", &to))?;
        session.deployed.push((path.clone(), size, modified));
        session.write(&record)?;
    }
    log::info!(
        "session: {} file(s) put into {}, {} set aside",
        built.deployed.len(),
        folder.display(),
        session.set_aside.len()
    );
    Ok(session)
}

/// What [`end`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ended {
    /// Files the session put in, taken out again.
    pub removed: usize,
    /// Files the game wrote or changed, now in `Game Output\` (game paths).
    pub output: Vec<String>,
}

/// Ends the game's session, if one is recorded (see the module notes). None: there was none.
pub fn end(setup: &GameSetup) -> Result<Option<Ended>> {
    let record = setup.generated_dir().join(RECORD);
    let Some(session) = Session::read(&record)? else { return Ok(None) };
    let folder = &session.game;
    let output_dir = session.output.clone().unwrap_or_else(|| setup.shared_output_dir());
    let mut ended = Ended::default();
    let deployed: HashSet<String> = session.deployed.iter().map(|(p, ..)| name_key(p)).collect();
    for (path, size, modified) in &session.deployed {
        let at = folder.join(path);
        match stamp(&at) {
            Ok(now) if now == (*size, *modified) => {
                std::fs::remove_file(&at).map_err(io("remove", &at))?;
                ended.removed += 1;
            }
            Ok(_) => {
                move_file(&at, &output_dir.join(path))?;
                ended.output.push(path.clone());
            }
            Err(_) => {} // (gone already: the game or the user removed it)
        }
    }
    for path in &session.set_aside {
        let aside = setup.generated_dir().join(SET_ASIDE).join(path);
        if aside.is_file() {
            move_file(&aside, &folder.join(path))?;
        }
    }
    let before: HashSet<&String> = session.before.iter().collect();
    for path in game_paths(folder)? {
        let key = name_key(&path);
        if !before.contains(&key) && !deployed.contains(&key) {
            move_file(&folder.join(&path), &output_dir.join(&path))?;
            ended.output.push(path);
        }
    }
    for dir in session.made.iter().rev() {
        let _ = std::fs::remove_dir(folder.join(dir)); // (only when empty)
    }
    let _ = std::fs::remove_dir_all(setup.generated_dir().join(SET_ASIDE));
    std::fs::remove_file(&record).map_err(io("remove", &record))?;
    ended.output.sort_by_key(|p| name_key(p));
    log::info!("session ended: {} file(s) taken out, {} into Game Output", ended.removed, ended.output.len());
    for path in &ended.output {
        log::info!("session ended: Game Output gets {path}");
    }
    Ok(Some(ended))
}

/// Every file in `folder`, as [`name_key`] of its path inside it.
fn game_files(folder: &Path) -> Result<Vec<String>> {
    Ok(game_paths(folder)?.iter().map(|p| name_key(p)).collect())
}

/// Every file in `folder`, as its path inside it.
fn game_paths(folder: &Path) -> Result<Vec<String>> {
    let found = crate::files::files_in(folder)?;
    Ok(found.iter().map(|(path, _)| path.strip_prefix(folder).unwrap_or(path).display().to_string()).collect())
}

/// A file's size and modified time (seconds since 1970).
fn stamp(path: &Path) -> std::io::Result<(u64, u64)> {
    let meta = std::fs::metadata(path)?;
    let modified = crate::clock::secs(meta.modified()?);
    Ok((meta.len(), modified))
}

/// Moves a file to `to` (its folder made; a file there replaced; another drive: copied, then removed).
pub(crate) fn move_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(io("create", parent))?;
    }
    if std::fs::rename(from, to).is_err() {
        std::fs::copy(from, to).map_err(io("copy", from))?;
        std::fs::remove_file(from).map_err(io("remove", from))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long each step of a compile takes on a real library: the game's folder in it is `STROMA_LIBRARY`, the game
    /// `STROMA_GAME` (its Steam app id `STROMA_APP_ID`), the profile `STROMA_PROFILE`.
    #[test]
    #[ignore = "reads a real library"]
    fn real_times() {
        let var = |name: &str| std::env::var(name).unwrap();
        let (setup, folder) = (GameSetup::at(var("STROMA_LIBRARY")), PathBuf::from(var("STROMA_GAME")));
        let plugin = crate::games::plugin_for(var("STROMA_APP_ID").parse().unwrap());
        for _ in 0..2 {
            let start = std::time::Instant::now();
            let at = |what: &str| println!("{:>6} ms {what}", start.elapsed().as_millis());
            let order = setup.saved_load_order(&setup.existing_profile(&var("STROMA_PROFILE")).unwrap()).unwrap();
            at("the order");
            let judge = Judge { plugin, game: Some(&folder) };
            let (order, left) = setup.without_broken(&order, judge);
            at("the broken ones");
            let mut layers = layers(&setup, &order);
            at("the layers");
            leave_out_dlc_parts(&setup, &mut layers, judge);
            leave_out_the_exe(&mut layers, plugin);
            at("the DLC and the exe");
            let index = index_of(&layers, &order.rules, &folder, plugin).unwrap();
            at("the index");
            let print = {
                // (the whole of it, to compare before and after a change to how it is made)
                use std::hash::{DefaultHasher, Hash, Hasher};
                let mut hasher = DefaultHasher::new();
                format!("{index:?}").hash(&mut hasher);
                hasher.finish()
            };
            println!("{} files, {} layers, {} left out: {print:x}", index.files().count(), layers.len(), left.len());
        }
    }

    /// What a game's mods come to in a real library, to compare with another way of putting them in order: each file's
    /// path and the file the game gets for it, written to `STROMA_OUT`. The library's game folder is `STROMA_LIBRARY`,
    /// the game `STROMA_GAME` (its Steam app id `STROMA_APP_ID`).
    #[test]
    #[ignore = "reads a real library"]
    fn real_winners() {
        let var = |name: &str| std::env::var(name).unwrap();
        let setup = GameSetup::at(var("STROMA_LIBRARY"));
        let plugin = crate::games::plugin_for(var("STROMA_APP_ID").parse().unwrap());
        let (order, _) = setup.load_order(&setup.existing_profile("Default").unwrap()).unwrap();
        let start = std::time::Instant::now();
        let game = PathBuf::from(var("STROMA_GAME"));
        let ready = prepare(
            &setup,
            &order,
            &setup.profiles_dir().join(crate::library::FIRST_PROFILE),
            &game,
            plugin,
            "Test Index.bin",
            &|_, _| Ok(()),
        )
        .unwrap();
        println!("ready in {:?}; {:#?}", start.elapsed(), ready.notes);
        let lines: Vec<String> = ready.index.files().map(|f| format!("{}\t{}", f.path, f.source.display())).collect();
        std::fs::write(var("STROMA_OUT"), lines.join("\n")).unwrap();
    }

    /// Every file under `root` with its text, sorted.
    fn contents(root: &Path) -> Vec<(String, String)> {
        let mut all: Vec<_> = game_paths(root)
            .unwrap()
            .into_iter()
            .map(|p| {
                let text = std::fs::read_to_string(root.join(&p)).unwrap();
                (p, text)
            })
            .collect();
        all.sort();
        all
    }

    struct Bin64;
    impl GamePlugin for Bin64 {
        fn game(&self) -> &stroma_game_api::Game {
            &stroma_crimson_desert::GAME
        }
        fn deploys(&self, path: &str) -> bool {
            stroma_game_api::is_under(path, "bin64")
        }
    }

    #[test]
    fn a_module_that_needs_the_dlc_is_left_out_without_it() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(&game, &[("bin64\\game.exe", "exe")]);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let info = "parts = \"modules\"\n[[part]]\nfolder = \"Ship\"\nneeds-dlc = true\n[[part]]\nfolder = \"Town\"\n";
        let files = [("Mod.toml", info), ("Ship\\bin64\\a.asi", ""), ("Town\\bin64\\b.asi", "")];
        crate::testing::files(&setup.mods_dir().join("Pack"), &files);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("Pack", true).unwrap();
        let judge = Judge { plugin: Some(&stroma_crimson_desert::PLUGIN), game: Some(&game) };
        let left = || {
            let mut layers = layers(&setup, &order);
            let left = leave_out_dlc_parts(&setup, &mut layers, judge);
            (left, layers.iter().filter(|layer| layer.name.contains(PART)).count())
        };
        assert_eq!(left(), (vec![format!("Pack{PART}Ship")], 1));
        std::fs::create_dir_all(game.join("dlc\\dlc_01")).unwrap();
        assert_eq!(left(), (vec![], 2));
    }

    #[test]
    fn a_session_leaves_the_game_folder_as_it_was_and_keeps_what_the_game_wrote() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(
            &game,
            &[("bin64\\game.exe", "exe"), ("bin64\\dinput8.dll", "game's own"), ("data\\a.pak", "pak")],
        );
        let vanilla = contents(&game);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::files(
            &mods.join("Loader"),
            &[("bin64\\dinput8.dll", "loader"), ("bin64\\scripts\\x.asi", "asi"), ("Mod.toml", "")],
        );
        crate::testing::files(&mods.join("Off"), &[("bin64\\off.asi", "off")]);
        crate::testing::files(&mods.join("Packed"), &[("files\\gamedata\\x.xml", "xml")]);
        crate::testing::files(&setup.output_dir(), &[("bin64\\x.ini", "kept from last time")]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("Loader", true).unwrap();
        order.set_enabled("Packed", true).unwrap();

        let built =
            build(&setup, &order, &setup.profiles_dir().join(crate::library::FIRST_PROFILE), &game, Some(&Bin64))
                .unwrap();
        let deployed: Vec<_> = built.deployed.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(deployed, ["bin64\\dinput8.dll", "bin64\\scripts\\x.asi", "bin64\\x.ini"]);
        assert_eq!(built.unserved, ["files\\gamedata\\x.xml"]);
        assert!(setup.generated_dir().join(INDEX).is_file());

        deploy(&setup, &game, &built).unwrap();
        assert!(setup.generated_dir().join(RECORD).exists());
        assert!(deploy(&setup, &game, &built).is_err(), "one session at a time");
        assert_eq!(std::fs::read_to_string(game.join("bin64\\dinput8.dll")).unwrap(), "loader");
        // The game runs: an ASI rewrites its ini, writes a log, and the game a crash dump.
        std::fs::write(game.join("bin64\\x.ini"), "changed by the ASI, longer").unwrap();
        crate::testing::files(&game, &[("bin64\\scripts\\x.log", "log"), ("crash.dmp", "dump")]);

        let ended = end(&setup).unwrap().unwrap();
        assert_eq!(ended.removed, 2);
        assert_eq!(ended.output, ["bin64\\scripts\\x.log", "bin64\\x.ini", "crash.dmp"]);
        assert_eq!(contents(&game), vanilla, "the game's folder is as it was");
        assert_eq!(
            std::fs::read_to_string(setup.output_dir().join("bin64\\x.ini")).unwrap(),
            "changed by the ASI, longer"
        );
        assert!(!setup.generated_dir().join(RECORD).exists());
        assert_eq!(end(&setup).unwrap(), None);
    }

    #[test]
    fn what_the_plugin_cant_use_stays_out_of_the_game() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(&game, &[("meta\\0.papgt", "the game's"), ("bin64\\game.exe", "")]);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let stale = &[("0036\\0.paz", ""), ("meta\\0.papgt", "an old one"), ("bin64\\x.asi", "")];
        crate::testing::files(&setup.mods_dir().join("Pack"), stale);
        let profile = FolderName::new(crate::library::FIRST_PROFILE).unwrap();
        let mut order = setup.load_order(&profile).unwrap().0;
        order.set_enabled("Pack", true).unwrap();
        let folder = setup.profiles_dir().join(crate::library::FIRST_PROFILE);
        let plugin = Some(&stroma_crimson_desert::PLUGIN as &dyn GamePlugin);
        let ready = prepare(&setup, &order, &folder, &game, plugin, INDEX, &|_, _| Ok(())).unwrap();
        assert_eq!(ready.index.files().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["bin64\\x.asi"]);
        assert!(ready.notes.iter().any(|n| n.contains("2 files")), "{:?}", ready.notes);
    }

    #[test]
    fn the_game_never_gets_a_mods_exe_in_place_of_its_own() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(&game, &[("System\\witcher.exe", "the game's"), ("SkyrimSE.exe", "the game's")]);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let brings = &[("system\\Witcher.exe", "a mod's"), ("System\\a.dll", ""), ("SkyrimSE.exe", "a mod's")];
        crate::testing::files(&setup.mods_dir().join("Total Conversion"), brings);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("Total Conversion", true).unwrap();
        let profile = setup.profiles_dir().join(crate::library::FIRST_PROFILE);

        let witcher = crate::plugins::for_steam(20_900);
        let ready = prepare(&setup, &order, &profile, &game, witcher, INDEX, &|_, _| Ok(())).unwrap();
        assert!(ready.index.file("System\\witcher.exe").is_none());
        assert!(ready.index.file("System\\a.dll").is_some(), "the rest of the mod stays");
        assert!(ready.notes.iter().any(|n| n.starts_with("Total Conversion: its System\\witcher.exe")));
        assert!(compile(&setup, &order, &game, witcher).unwrap().0.file("System\\witcher.exe").is_none());

        // (SKSE's loader starts Skyrim's: the one the mods bring counts)
        let skyrim = crate::plugins::for_steam(489_830);
        assert!(compile(&setup, &order, &game, skyrim).unwrap().0.file("SkyrimSE.exe").is_some());
    }

    /// Makes one file from the game's `data\\a.pak` while a mod has `data\\x.txt`.
    struct Makes;
    impl GamePlugin for Makes {
        fn game(&self) -> &stroma_game_api::Game {
            &stroma_crimson_desert::GAME
        }
        fn make(&self, _: &Path, files: &[ModFile], _: &Path, _: Progress) -> stroma_game_api::Result<Making> {
            let Some(file) = files.iter().find(|f| f.path == "data\\x.txt") else { return Ok(Making::default()) };
            let copies =
                file.copies.iter().map(|c| format!("{} {}", c.from, std::fs::read_to_string(&c.source).unwrap()));
            let made = stroma_game_api::Made {
                path: file.path.into(),
                content: Content::Bytes(copies.collect::<Vec<_>>().join(", ").into()),
                from: vec!["data\\a.pak".to_owned()],
            };
            let moved = stroma_game_api::Made {
                path: "data\\moved.txt".into(),
                content: Content::Same(file.copies[0].source.clone()),
                from: Vec::new(),
            };
            // (one mod's file that can't be used)
            let unused = file.copies.iter().filter(|c| std::fs::read(&c.source).unwrap() == b"bad");
            let unused = unused.map(|c| c.source.with_file_name("z.txt")).collect();
            // (a script mod's: a copy it writes into, which is what the game gets)
            let of = |path: &str, content| stroma_game_api::Made { path: path.into(), content, from: Vec::new() };
            let own = of("own\\x.txt", Content::Copy(file.copies[0].source.clone()));
            let given = of("data\\given.txt", Content::Made(own.path.clone()));
            Ok(Making { made: vec![made, moved, own, given], unused, ..Making::default() })
        }
    }

    #[test]
    fn a_file_that_cant_be_used_leaves_the_place_to_the_other_mods() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(&game, &[("data\\a.pak", "pak")]);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&setup.mods_dir().join("A"), &[("data\\x.txt", "a"), ("data\\Z.txt", "good")]);
        crate::testing::files(&setup.mods_dir().join("B"), &[("data\\x.txt", "bad"), ("data\\Z.txt", "bad")]);
        let profile = FolderName::new(crate::library::FIRST_PROFILE).unwrap();
        let mut order = setup.load_order(&profile).unwrap().0;
        order.set_enabled("B", true).unwrap();
        let folder = setup.profiles_dir().join(crate::library::FIRST_PROFILE);
        let source = |order: &LoadOrder| {
            let ready = prepare(&setup, order, &folder, &game, Some(&Makes), INDEX, &|_, _| Ok(())).unwrap();
            ready.index.file("data\\z.txt").map(|file| std::fs::read_to_string(&file.source).unwrap())
        };
        assert_eq!(source(&order), None);
        order.set_enabled("A", true).unwrap();
        assert_eq!(source(&order).as_deref(), Some("good"));
    }

    #[test]
    fn what_the_plugin_makes_wins_until_the_game_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(&game, &[("data\\a.pak", "pak")]);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&setup.mods_dir().join("A"), &[("data\\x.txt", "a"), ("data\\y.txt", "a")]);
        crate::testing::files(&setup.output_dir(), &[("data\\x.txt", "the game's")]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("A", true).unwrap();
        let name = crate::folder_dll::LAUNCH_INDEX;
        let index = prepare(
            &setup,
            &order,
            &setup.profiles_dir().join(crate::library::FIRST_PROFILE),
            &game,
            Some(&Makes),
            name,
            &|_, _| Ok(()),
        )
        .unwrap()
        .index;
        let made = setup.generated_dir().join("Launch Files\\data\\x.txt");
        assert_eq!(index.file("data\\x.txt").unwrap().source, made);
        assert_eq!(std::fs::read_to_string(&made).unwrap(), "A a, Game Output the game's");
        assert_eq!(std::fs::read_to_string(made.with_file_name("moved.txt")).unwrap(), "a");
        let own = setup.generated_dir().join("Launch Files\\own\\x.txt");
        assert_eq!(index.file("data\\given.txt").unwrap().source, own, "the very file the script writes into");
        std::fs::write(&own, "the script's").unwrap();
        assert_eq!(std::fs::read_to_string(setup.mods_dir().join("A\\data\\x.txt")).unwrap(), "a", "the mod's stays");
        let written = setup.generated_dir().join(name);
        assert_eq!(std::fs::read(&written).unwrap(), index.to_bytes());
        assert_eq!(stroma_vfs::made::changed(&written, &game), None);
        crate::testing::files(&game, &[("data\\a.pak", "another pak")]);
        assert_eq!(stroma_vfs::made::changed(&written, &game).as_deref(), Some("data\\a.pak"));

        // Stopped before it writes: what was prepared before stays whole.
        crate::testing::files(&setup.mods_dir().join("A"), &[("data\\x.txt", "new")]);
        let profile = setup.profiles_dir().join(crate::library::FIRST_PROFILE);
        let stop = |done: f32, _: &str| if done < 0.8 { Ok(()) } else { Err(stroma_game_api::Error::Stopped) };
        let stopped = prepare(&setup, &order, &profile, &game, Some(&Makes), name, &stop);
        assert!(matches!(stopped, Err(Error::Stopped)));
        assert_eq!(std::fs::read_to_string(&made).unwrap(), "A a, Game Output the game's");
        assert_eq!(std::fs::read(&written).unwrap(), index.to_bytes());

        order.set_enabled("A", false).unwrap();
        std::fs::remove_dir_all(setup.output_dir()).unwrap();
        prepare(
            &setup,
            &order,
            &setup.profiles_dir().join(crate::library::FIRST_PROFILE),
            &game,
            Some(&Makes),
            name,
            &|_, _| Ok(()),
        )
        .unwrap();
        assert!(!made.exists(), "what isn't made any more goes");
        assert_eq!(stroma_vfs::made::changed(&written, &game), None);
    }

    #[test]
    fn a_name_that_is_a_file_and_a_folder_stops_the_build() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(&game, &[("bin64\\game.exe", "exe")]);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&setup.mods_dir().join("A"), &[("bin64\\scripts", "a file")]);
        crate::testing::files(&setup.mods_dir().join("B"), &[("bin64\\scripts\\x.asi", "b")]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("A", true).unwrap();
        order.set_enabled("B", true).unwrap();
        let error =
            build(&setup, &order, &setup.profiles_dir().join(crate::library::FIRST_PROFILE), &game, Some(&Bin64))
                .unwrap_err()
                .to_string();
        assert!(error.contains(r#"bin64\scripts is a file in "A" but a folder in "B""#), "{error}");
    }

    #[test]
    fn a_session_cut_short_is_undone_from_its_record() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::files(&game, &[("bin64\\game.exe", "exe")]);
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&setup.mods_dir().join("A"), &[("bin64\\a.asi", "a")]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("A", true).unwrap();
        let built =
            build(&setup, &order, &setup.profiles_dir().join(crate::library::FIRST_PROFILE), &game, Some(&Bin64))
                .unwrap();
        deploy(&setup, &game, &built).unwrap();
        // (Stroma ends here: a crash. The next start ends the session from its record.)
        assert_eq!(end(&setup).unwrap().unwrap().removed, 1);
        assert_eq!(contents(&game), [("bin64\\game.exe".to_owned(), "exe".to_owned())]);
    }
}
