//! A profile's `ReShade`: `Profiles\<Profile>\ReShade\` with `ReShade.ini` and `Presets\`. While the profile plays, `ReShade`
//! opens these in place of the ones beside the game's exe ([`mappings`]; `stroma_vfs::launch::FOLDERS_VAR`), so what is
//! changed in the game is kept there and nowhere else. In the game the presets' folder is called [`IN_GAME`].
//!
//! A preset that comes with a mod is copied there when it is picked ([`Presets::pick`]): the user's changes to it stay out of the
//! mod, and an update of the mod stays out of them. `Presets.toml` remembers where each came from.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use stroma_vfs::launch::Mapping;
use stroma_vfs::{Index, Layer};

use super::ini::Ini;
use crate::error::{io, Error, Result};
use crate::files::{self, name_key, same_name, Document, FolderName};

/// Its folder in a profile's.
pub const FOLDER: &str = "ReShade";
/// Its settings.
pub const SETTINGS: &str = "ReShade.ini";
/// The folder for presets in [`FOLDER`].
const PRESETS: &str = "Presets";
/// What that folder is called in the game, beside `ReShade`'s DLL.
pub const IN_GAME: &str = "reshade-presets";
/// Goes before the path of a mod's preset that lies in a folder of that name itself: the game gets the profile's there, so it
/// is only to be had as a copy. (No path has a colon.)
const COVERED: &str = "mod:";
/// The preset `ReShade` makes when it has none.
const FIRST: &str = "ReShadePreset.ini";
/// The keys of `ReShade.ini` that name presets.
const NAMING: [(&str, &str); 3] =
    [("GENERAL", "PresetPath"), ("GENERAL", "StartupPresetPath"), ("GENERAL", "PresetShortcutPaths")];

/// Where the presets that came with mods were copied from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Copied {
    preset: BTreeMap<String, Source>,
}

/// Where a preset came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Source {
    /// The mod.
    from: String,
    /// Its path in the game's folder.
    path: String,
    /// The SHA-256 of the mod's file as it was copied.
    original: String,
}

impl Document for Copied {
    const HEADER: &'static str =
        "Where this profile's ReShade presets came from, so Stroma can tell when a mod has a newer one. \
                                  Safe to delete (then it can't tell).";
    const NOTES: &'static [(&'static str, &'static str)] = &[(
        "preset",
        "A preset in this folder: the mod it came with, its path in the game's folder, and what it was like then.",
    )];
}

/// A preset the game can use, for the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    /// Its name.
    pub name: String,
    /// Its path in the game's folder ([`COVERED`]): what it is picked by.
    pub path: String,
    /// The mod it comes with, or came with.
    pub from: Option<String>,
    /// It is the profile's own: changes made in the game stay with it.
    pub own: bool,
    /// `ReShade` uses it.
    pub used: bool,
    /// The mod it came with has another one by now.
    pub newer: bool,
    /// The effects it turns on that the game doesn't have.
    pub missing: Vec<String>,
}

/// A profile's presets and settings, with the mods it plays.
#[derive(Debug, Clone, Copy)]
pub struct Presets<'a> {
    /// The profile's folder.
    pub profile: &'a Path,
    /// The folder `ReShade`'s DLL goes into, in the game's ("": the top).
    pub beside: &'a str,
    /// The profile's mods, compiled, with their layers.
    pub mods: (&'a Index, &'a [Layer]),
}

fn hash(path: &Path) -> Result<String> {
    Ok(files::hex(&Sha256::digest(std::fs::read(path).map_err(io("read", path))?)))
}

/// `name` in the folder `dir` ("": the top), both as the game sees them.
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!(r"{dir}\{name}")
    }
}

/// The file at `key`, a [`name_key`], ends in `.{ending}`.
pub(super) fn ends_in(key: &str, ending: &str) -> bool {
    key.rsplit_once('.').is_some_and(|(_, end)| end == ending)
}

/// The effects a preset turns on, by their files.
fn effects(preset: &Ini) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for one in preset.list("", "Techniques") {
        // (`Name@File.fx`; an old one has only the name)
        if let Some((_, file)) = one.split_once('@') {
            if !all.iter().any(|known| same_name(known, file)) {
                all.push(file.to_owned());
            }
        }
    }
    all
}

/// Every folder of `reshade-shaders` is among those that `ReShade` looks in: the downloaded effects have folders of their own.
fn look_everywhere(ini: &mut Ini) {
    for (key, folder) in [("EffectSearchPaths", "Shaders"), ("TextureSearchPaths", "Textures")] {
        let all = format!(r".\reshade-shaders\{folder}\**");
        let mut paths = ini.list("GENERAL", key);
        if !paths.iter().any(|path| same_name(path, &all)) {
            paths.push(all);
            ini.set("GENERAL", key, &paths);
        }
    }
}

impl Presets<'_> {
    fn dir(&self) -> PathBuf {
        self.profile.join(FOLDER)
    }

    fn settings(&self) -> PathBuf {
        self.dir().join(SETTINGS)
    }

    fn presets(&self) -> PathBuf {
        self.dir().join(PRESETS)
    }

    fn copied(&self) -> Copied {
        Copied::read_or_default(&self.dir().join("Presets.toml"))
    }

    /// The path in the game's folder of a preset that a setting names: relative to the DLL's folder, or the full path of one in a
    /// profile's folder (`ReShade` writes down where Windows says that the file is). None: it lies elsewhere on the PC.
    fn in_game(&self, named: &str) -> Option<String> {
        let named = named.trim_matches('"').replace('/', r"\");
        let own = format!(r"\{FOLDER}\{PRESETS}\").to_lowercase();
        if let Some(at) = name_key(&named).rfind(&own).filter(|_| Path::new(&named).is_absolute()) {
            return Some(join(self.beside, &format!(r"{IN_GAME}\{}", named.get(at + own.len()..)?)));
        }
        let inside = named.strip_prefix(r".\").unwrap_or(&named);
        (!Path::new(inside).is_absolute() && !inside.is_empty()).then(|| join(self.beside, inside))
    }

    /// How a setting names the preset at `path` in the game's folder.
    fn named(&self, path: &str) -> String {
        let inside = path.get(self.beside.len()..).unwrap_or(path).trim_start_matches('\\');
        format!(r".\{inside}")
    }

    /// The file of the profile's own preset at `path` in the game's folder.
    fn own_file(&self, path: &str) -> Option<PathBuf> {
        let folder = join(self.beside, IN_GAME) + r"\";
        let start = path.get(..folder.len()).filter(|start| same_name(start, &folder))?;
        let inside = &path[start.len()..];
        let plain = !inside.split('\\').any(|part| matches!(part, "" | "." | "..") || part.contains(':'));
        plain.then(|| self.presets().join(inside))
    }

    /// Gives the profile its `ReShade` when it has none: the `ReShade.ini` the game used so far with the preset it names, else the
    /// one in the mod `reshade`. Sets right what names a preset by where it is on the PC: the profile may be a copy, or moved.
    pub fn settle(&self, reshade: &str) -> Result<()> {
        let at = self.settings();
        if !self.presets().is_dir() {
            files::create_dirs([self.presets()])?;
        }
        if !at.is_file() {
            let path = join(self.beside, SETTINGS);
            let (_, layers) = self.mods;
            let its = |layer: &&Layer| layer.dir.join(&path).is_file();
            let of_others = layers.iter().rev().filter(its).filter(|layer| layer.name != reshade);
            let of_reshade = layers.iter().rev().filter(its).filter(|layer| layer.name == reshade);
            // (a mod's that can't be read is no reason to have none)
            let readable = |layer: &Layer| match Ini::read(&layer.dir.join(&path)) {
                Ok(ini) => Some((layer.name.clone(), ini)),
                Err(e) => {
                    log::warn!("ReShade's settings of {} aren't used: {e}", layer.name);
                    None
                }
            };
            let Some((from, mut ini)) = of_others.chain(of_reshade).find_map(readable) else { return Ok(()) };
            let named = ini.list("GENERAL", "PresetPath").first().and_then(|one| self.in_game(one));
            let preset = named.and_then(|path| self.mods.0.file(&path));
            let first = match preset {
                Some(preset) => self.copy(&preset.path)?,
                None => join(self.beside, &format!(r"{IN_GAME}\{FIRST}")),
            };
            ini.set("GENERAL", "PresetPath", &[self.named(&first)]);
            look_everywhere(&mut ini);
            ini.write(&at)?;
            log::info!("{}: ReShade's settings are its own now, from {from}", self.profile.display());
        }
        let mut ini = Ini::read(&at)?;
        let before = ini.clone();
        for (section, key) in NAMING {
            let values = ini.list(section, key);
            let right = |one: &String| match self.in_game(one) {
                Some(path) if Path::new(one).is_absolute() => self.named(&path),
                _ => one.clone(),
            };
            let now: Vec<String> = values.iter().map(right).collect();
            if now != values {
                ini.set(section, key, &now);
            }
        }
        if ini == before {
            return Ok(());
        }
        ini.write(&at)
    }

    /// What the game in `game` opens in place of the files beside its exe, for the mod `reshade`; the profile gets its own first
    /// when it has none.
    pub fn mappings(&self, game: &Path, reshade: &str) -> Result<Vec<Mapping>> {
        self.settle(reshade)?;
        let to = |real: &str, own: PathBuf, file: bool| Mapping {
            from: game.join(join(self.beside, real)).to_string_lossy().into_owned(),
            to: own.to_string_lossy().into_owned(),
            file,
        };
        Ok(vec![
            to(SETTINGS, self.settings(), true),
            to(FIRST, self.presets().join(FIRST), true),
            to(IN_GAME, self.presets(), false),
        ])
    }

    /// The mods' file that the profile's copy `source` was made of, as it is now. Another mod's at the same path isn't it, unless
    /// it is the same preset still (its mod was renamed).
    fn origin(&self, source: &Source) -> Option<&stroma_vfs::Provided> {
        let (index, layers) = self.mods;
        let file = index.file(&source.path)?;
        let is_its = same_name(crate::session::owner(&layers[file.winner]), &source.from)
            || hash(&file.source).is_ok_and(|now| now == source.original);
        is_its.then_some(file)
    }

    /// The presets there are: the profile's own, then those of its mods that it has no copy of.
    pub fn list(&self) -> Result<Vec<Preset>> {
        let (_, layers) = self.mods;
        let copied = self.copied();
        let settings = files::missing_ok(std::fs::metadata(self.settings())).map_err(io("read", self.settings()))?;
        let settings = if settings.is_some() { Ini::read(&self.settings())? } else { Ini::default() };
        let used = settings.list("GENERAL", "PresetPath").first().and_then(|one| self.in_game(one));
        let is_used = |path: &str| used.as_deref().is_some_and(|used| same_name(used, path));
        let have = self.effects();
        let missing = |file: &Path| -> Vec<String> {
            let Ok(preset) = Ini::read(file) else { return Vec::new() };
            effects(&preset).into_iter().filter(|effect| !have.contains(&name_key(effect))).collect()
        };
        let name = |path: &str| {
            let file = path.rsplit('\\').next().unwrap_or(path);
            file.rsplit_once('.').map_or(file, |(name, _)| name).to_owned()
        };
        let mut all = Vec::new();
        // (the mods' that the profile has a copy of)
        let mut taken: Vec<&str> = Vec::new();
        for (file, _) in if self.presets().is_dir() { files::files_in(&self.presets())? } else { Vec::new() } {
            if !stroma_game_api::is_reshade_preset(&file) {
                continue;
            }
            let inside = file.strip_prefix(self.presets()).unwrap_or(&file).to_string_lossy().into_owned();
            let path = join(self.beside, &format!(r"{IN_GAME}\{inside}"));
            let source = copied.preset.get(&name_key(&inside));
            let original = source.and_then(|source| self.origin(source));
            taken.extend(original.map(|file| file.path.as_str()));
            let newer = source.zip(original).is_some_and(|(s, o)| hash(&o.source).is_ok_and(|now| now != s.original));
            all.push(Preset {
                name: name(&inside),
                used: is_used(&path),
                own: true,
                newer,
                from: source.map(|source| source.from.clone()),
                missing: missing(&file),
                path,
            });
        }
        for file in self.mods_presets().filter(|file| !taken.contains(&file.path.as_str())) {
            let covered = self.own_file(&file.path).is_some();
            all.push(Preset {
                name: name(&file.path),
                used: !covered && is_used(&file.path),
                own: false,
                newer: false,
                from: Some(crate::session::owner(&layers[file.winner]).to_owned()),
                missing: missing(&file.source),
                path: if covered { format!("{COVERED}{}", file.path) } else { file.path.clone() },
            });
        }
        all.sort_by_key(|preset| (!preset.own, preset.name.to_lowercase()));
        Ok(all)
    }

    /// What opens `ReShade` in the game: a key's Windows code, then whether Ctrl, Shift and Alt go with it.
    pub fn key(&self) -> Vec<u32> {
        const HOME: [u32; 4] = [36, 0, 0, 0];
        let ini = Ini::read(&self.settings()).unwrap_or_default();
        let key: Vec<u32> = ini.list("INPUT", "KeyOverlay").iter().filter_map(|n| n.parse().ok()).collect();
        if key.len() == HOME.len() {
            key
        } else {
            HOME.to_vec()
        }
    }

    /// The mods' presets, as the game gets them.
    fn mods_presets(&self) -> impl Iterator<Item = &stroma_vfs::Provided> {
        let start = if self.beside.is_empty() { String::new() } else { name_key(self.beside) + r"\" };
        self.mods.0.files().filter(move |file| {
            let key = name_key(&file.path);
            let Some(inside) = key.strip_prefix(&start) else { return false };
            // (few folders down: a game's own folder can hold very many)
            ends_in(inside, "ini")
                && inside.matches('\\').count() <= 3
                && !inside.starts_with("reshade-shaders\\")
                && inside != "reshade.ini"
                && stroma_game_api::is_reshade_preset(&file.source)
        })
    }

    /// The effect files the game has, by [`name_key`].
    pub fn effects(&self) -> std::collections::BTreeSet<String> {
        let start = name_key(&join(self.beside, r"reshade-shaders\"));
        let keys = self.mods.0.files().map(|file| name_key(&file.path)).filter(|key| key.starts_with(&start));
        keys.filter(|key| ends_in(key, "fx")).filter_map(|key| Some(key.rsplit_once('\\')?.1.to_owned())).collect()
    }

    /// Copies the mods' preset at `path` into the profile; answers with the copy's path in the game's folder.
    fn copy(&self, path: &str) -> Result<String> {
        let (index, layers) = self.mods;
        let path = path.strip_prefix(COVERED).unwrap_or(path);
        let file = index.file(path).ok_or_else(|| Error::not_found("preset", path))?;
        let mut copied = self.copied();
        let is_of_it = |source: &Source| self.origin(source).is_some_and(|origin| origin.path == file.path);
        let known = copied.preset.iter().find(|(name, source)| is_of_it(source) && self.presets().join(name).is_file());
        if let Some((name, _)) = known {
            return Ok(join(self.beside, &format!(r"{IN_GAME}\{name}")));
        }
        let whole = path.rsplit('\\').next().unwrap_or(path);
        let name = self.free_name(whole);
        let bytes = std::fs::read(&file.source).map_err(io("read", &file.source))?;
        files::create_dirs([self.presets()])?;
        files::write_atomic(&self.presets().join(&name), &bytes)?;
        let source = Source {
            from: crate::session::owner(&layers[file.winner]).to_owned(),
            path: file.path.clone(),
            original: files::hex(&Sha256::digest(&bytes)),
        };
        copied.preset.insert(name_key(&name), source);
        copied.write(&self.dir().join("Presets.toml"))?;
        Ok(join(self.beside, &format!(r"{IN_GAME}\{name}")))
    }

    /// `ReShade` uses the preset at `path` from now on; a mod's is copied into the profile first.
    /// Answers with the path of the one it uses.
    pub fn pick(&self, path: &str, reshade: &str) -> Result<String> {
        self.settle(reshade)?;
        let own = match self.own_file(path) {
            Some(file) if file.is_file() => path.to_owned(),
            Some(_) => return Err(Error::not_found("preset", path)),
            None => self.copy(path)?,
        };
        let mut ini = if self.settings().is_file() { Ini::read(&self.settings())? } else { Ini::default() };
        ini.set("GENERAL", "PresetPath", &[self.named(&own)]);
        ini.write(&self.settings())?;
        log::info!("{}: ReShade uses the preset {own}", self.profile.display());
        Ok(own)
    }

    /// The profile's preset at `path` becomes the one its mod has now; the changed one goes to the Recycle Bin.
    pub fn take_newer(&self, path: &str) -> Result<()> {
        let gone = || Error::not_found("preset", path);
        let file = self.own_file(path).ok_or_else(gone)?;
        let name = name_key(&file.strip_prefix(self.presets()).unwrap_or(&file).to_string_lossy());
        let mut copied = self.copied();
        let source = copied.preset.get_mut(&name).ok_or_else(gone)?;
        let original = self.origin(source).ok_or_else(gone)?;
        let now = hash(&original.source)?;
        files::copy_in_place_of(&original.source, &file)?;
        source.original = now;
        copied.write(&self.dir().join("Presets.toml"))
    }

    /// Deletes the profile's own preset at `path`, to the Recycle Bin.
    pub fn delete(&self, path: &str) -> Result<()> {
        let file = self.own_file(path).ok_or_else(|| Error::not_found("preset", path))?;
        if file.is_file() {
            files::recycle(&file)?;
        }
        let mut copied = self.copied();
        let name = name_key(&file.strip_prefix(self.presets()).unwrap_or(&file).to_string_lossy());
        if copied.preset.remove(&name).is_some() {
            copied.write(&self.dir().join("Presets.toml"))?;
        }
        Ok(())
    }

    /// Copies the preset `file` from elsewhere on the PC into the profile; answers with its path in the game's folder.
    pub fn add(&self, file: &Path) -> Result<String> {
        let whole = file.file_name().unwrap_or_default().to_string_lossy();
        if !stroma_game_api::is_reshade_preset(file) {
            return Err(Error::refused("file", whole, "it isn't a ReShade preset"));
        }
        files::create_dirs([self.presets()])?;
        let name = self.free_name(&whole);
        files::write_atomic(&self.presets().join(&name), &std::fs::read(file).map_err(io("read", file))?)?;
        // (one of that name that came from a mod was deleted outside Stroma: this isn't it)
        let mut copied = self.copied();
        if copied.preset.remove(&name_key(&name)).is_some() {
            copied.write(&self.dir().join("Presets.toml"))?;
        }
        Ok(join(self.beside, &format!(r"{IN_GAME}\{name}")))
    }

    /// Gives the profile's own preset at `path` the name `to`; answers with its path then.
    pub fn rename(&self, path: &str, to: &FolderName, reshade: &str) -> Result<String> {
        self.settle(reshade)?;
        let gone = || Error::not_found("preset", path);
        let file = self.own_file(path).filter(|file| file.is_file()).ok_or_else(gone)?;
        let end = file.extension().unwrap_or_default().to_string_lossy().into_owned();
        let now = file.with_file_name(format!("{to}.{end}"));
        if now.exists() && !same_name(&now.to_string_lossy(), &file.to_string_lossy()) {
            return Err(Error::exists("preset", to.as_str()));
        }
        let inside = |file: &Path| file.strip_prefix(self.presets()).unwrap_or(file).to_string_lossy().into_owned();
        let renamed = join(self.beside, &format!(r"{IN_GAME}\{}", inside(&now)));
        files::rename(&file, &now).map_err(io("rename", &file))?;
        let mut copied = self.copied();
        if let Some(source) = copied.preset.remove(&name_key(&inside(&file))) {
            copied.preset.insert(name_key(&inside(&now)), source);
            copied.write(&self.dir().join("Presets.toml"))?;
        }
        if self.settings().is_file() {
            let mut ini = Ini::read(&self.settings())?;
            let before = ini.clone();
            for (section, key) in NAMING {
                let values = ini.list(section, key);
                let is_it = |one: &String| self.in_game(one).is_some_and(|named| same_name(&named, path));
                if values.iter().any(is_it) {
                    let now = values.iter().map(|one| if is_it(one) { self.named(&renamed) } else { one.clone() });
                    ini.set(section, key, &now.collect::<Vec<_>>());
                }
            }
            if ini != before {
                ini.write(&self.settings())?;
            }
        }
        Ok(renamed)
    }

    /// A name for a new preset of the profile: `whole`, or with a number where there is one already.
    fn free_name(&self, whole: &str) -> String {
        let (stem, end) = whole.rsplit_once('.').unwrap_or((whole, "ini"));
        let mut names = (1..).map(|n| if n == 1 { whole.to_owned() } else { format!("{stem} ({n}).{end}") });
        names.find(|name| !self.presets().join(name).exists()).unwrap_or_default()
    }

    /// The file of the preset at `path`, the profile's own or a mod's.
    pub fn file(&self, path: &str) -> Result<PathBuf> {
        let own = self.own_file(path).filter(|file| file.is_file());
        let of_mod = || Some(self.mods.0.file(path.strip_prefix(COVERED).unwrap_or(path))?.source.clone());
        own.or_else(of_mod).ok_or_else(|| Error::not_found("preset", path))
    }

    /// Has `ReShade` look for effects wherever the downloaded ones are.
    pub fn find_all_effects(&self, reshade: &str) -> Result<()> {
        self.settle(reshade)?;
        if !self.settings().is_file() {
            return Ok(());
        }
        let mut ini = Ini::read(&self.settings())?;
        let before = ini.clone();
        look_everywhere(&mut ini);
        if ini == before {
            return Ok(());
        }
        ini.write(&self.settings())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: &str = "Techniques=Bloom@Bloom.fx,LUT@LUT.fx\n[Bloom.fx]\nx=1\n";

    /// A game with two mods (a look that brings its own `ReShade.ini`, and `ReShade`) and a profile.
    struct Lab {
        tmp: tempfile::TempDir,
        index: Index,
        layers: Vec<Layer>,
    }

    impl Lab {
        fn new() -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let put = |path: &str, text: &str| {
                let at = tmp.path().join(path);
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::fs::write(at, text).unwrap();
            };
            put(r"game\bin\game.exe", "");
            put(r"Look\bin\Warm.ini", LOOK);
            put(r"Look\bin\ReShade.ini", "[GENERAL]\nPresetPath=.\\Warm.ini\nmine=1\n");
            put(r"Look\bin\other.ini", "[a]\nb=1\n");
            put(r"ReShade\bin\ReShade.ini", "[GENERAL]\n");
            put(r"ReShade\bin\reshade-shaders\Shaders\LUT.fx", "");
            std::fs::create_dir_all(tmp.path().join(r"Profiles\A")).unwrap();
            let layer = |name: &str| Layer {
                name: name.into(),
                dir: tmp.path().join(name),
                target: String::new(),
                skip: Vec::new(),
            };
            let layers = vec![layer("Look"), layer("ReShade")];
            let index = Index::compile(&tmp.path().join("game"), &layers).unwrap();
            Self { tmp, index, layers }
        }

        /// The mods as they are by now.
        fn compile(&mut self) {
            self.index = Index::compile(&self.tmp.path().join("game"), &self.layers).unwrap();
        }

        fn on<T>(&self, profile: &str, f: impl FnOnce(Presets) -> T) -> T {
            let profile = self.tmp.path().join("Profiles").join(profile);
            f(Presets { profile: &profile, beside: "bin", mods: (&self.index, &self.layers) })
        }
    }

    #[test]
    fn a_profile_starts_with_what_the_game_used() {
        let lab = Lab::new();
        let game = lab.tmp.path().join("game");
        let maps = lab.on("A", |p| p.mappings(&game, "ReShade")).unwrap();
        assert!(maps[0].file && maps[0].from.ends_with(r"game\bin\ReShade.ini"));
        assert!(!maps[2].file && maps[2].from.ends_with(r"bin\reshade-presets"));
        let ini = Ini::read(&lab.tmp.path().join(r"Profiles\A\ReShade\ReShade.ini")).unwrap();
        assert_eq!(
            (ini.get("GENERAL", "mine"), ini.get("GENERAL", "PresetPath")),
            (Some("1"), Some(r".\reshade-presets\Warm.ini"))
        );
        let all = lab.on("A", |p| p.list()).unwrap();
        assert_eq!(all.len(), 1, "the mod's own isn't listed beside its copy: {all:?}");
        assert!(all[0].own && all[0].used && !all[0].newer && all[0].from.as_deref() == Some("Look"));
        assert_eq!(all[0].missing, ["Bloom.fx"]);
    }

    #[test]
    fn a_copied_profile_uses_its_own_presets() {
        let lab = Lab::new();
        let game = lab.tmp.path().join("game");
        lab.on("A", |p| p.mappings(&game, "ReShade")).unwrap();
        // (as ReShade writes it once the preset is open)
        let (a, b) = (lab.tmp.path().join(r"Profiles\A"), lab.tmp.path().join(r"Profiles\B"));
        let at = a.join(r"ReShade\ReShade.ini");
        let mut ini = Ini::read(&at).unwrap();
        ini.set("GENERAL", "PresetPath", &[a.join(r"ReShade\Presets\Warm.ini").to_string_lossy().into_owned()]);
        ini.write(&at).unwrap();
        assert!(lab.on("A", |p| p.list()).unwrap()[0].used);
        files::copy_dir(&a, &b).unwrap();
        lab.on("B", |p| p.mappings(&game, "ReShade")).unwrap();
        let ini = Ini::read(&b.join(r"ReShade\ReShade.ini")).unwrap();
        assert_eq!(ini.get("GENERAL", "PresetPath"), Some(r".\reshade-presets\Warm.ini"));
    }

    #[test]
    fn a_mods_preset_is_copied_when_picked_and_its_newer_one_is_offered() {
        let lab = Lab::new();
        lab.on("A", |p| p.pick(r"bin\Warm.ini", "ReShade")).unwrap();
        let own = lab.tmp.path().join(r"Profiles\A\ReShade\Presets\Warm.ini");
        std::fs::write(&own, format!("{LOOK}mine=1\n")).unwrap();
        assert!(!lab.on("A", |p| p.list()).unwrap()[0].newer, "changed here, not in the mod");
        std::fs::write(lab.tmp.path().join(r"Look\bin\Warm.ini"), "Techniques=LUT@LUT.fx\n").unwrap();
        let all = lab.on("A", |p| p.list()).unwrap();
        assert!(all[0].newer);
        lab.on("A", |p| p.take_newer(&all[0].path)).unwrap();
        assert!(!lab.on("A", |p| p.list()).unwrap()[0].newer);
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "Techniques=LUT@LUT.fx\n");
        assert!(lab.on("A", |p| p.pick(r"bin\reshade-presets\..\..\x.ini", "ReShade")).is_err());
    }

    #[test]
    fn a_mods_preset_in_the_folder_the_profile_has_is_to_be_had() {
        let mut lab = Lab::new();
        let at = lab.tmp.path().join(r"Look\bin\reshade-presets\Night.ini");
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, LOOK).unwrap();
        lab.compile();
        let file = lab.tmp.path().join("Night.ini");
        std::fs::write(&file, LOOK).unwrap();
        lab.on("A", |p| p.add(&file)).unwrap();
        let nights = |lab: &Lab| {
            let all = lab.on("A", |p| p.list()).unwrap();
            all.into_iter().filter(|p| p.name.starts_with("Night")).map(|p| (p.path, p.own)).collect::<Vec<_>>()
        };
        let covered = r"mod:bin\reshade-presets\Night.ini";
        assert_eq!(nights(&lab), [(r"bin\reshade-presets\Night.ini".into(), true), (covered.into(), false)]);
        assert_eq!(lab.on("A", |p| p.file(covered)).unwrap(), at);
        assert!(lab.on("A", |p| p.delete(covered)).is_err(), "a mod's stays");
        let copy = lab.on("A", |p| p.pick(covered, "ReShade")).unwrap();
        assert_eq!(copy, r"bin\reshade-presets\Night (2).ini");
        assert!(nights(&lab).iter().all(|(_, own)| *own));
    }

    #[test]
    fn a_copy_is_of_one_mod_and_only_while_it_is_there() {
        let mut lab = Lab::new();
        lab.on("A", |p| p.pick(r"bin\Warm.ini", "ReShade")).unwrap();
        // (another mod with a preset at that path, over the first)
        let other = lab.tmp.path().join(r"Other\bin\Warm.ini");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(&other, "Techniques=LUT@LUT.fx\n").unwrap();
        let layer = Layer { name: "Other".into(), dir: lab.tmp.path().join("Other"), ..lab.layers[0].clone() };
        lab.layers.push(layer);
        lab.compile();
        let all = lab.on("A", |p| p.list()).unwrap();
        let seen: Vec<_> = all.iter().map(|p| (p.from.as_deref(), p.own, p.newer)).collect();
        assert_eq!(seen, [(Some("Look"), true, false), (Some("Other"), false, false)]);
        assert!(lab.on("A", |p| p.take_newer(&all[0].path)).is_err());
        lab.on("A", |p| p.pick(r"bin\Warm.ini", "ReShade")).unwrap();
        // (both deleted in File Explorer: the mod's is there to pick again, and a new one of the name isn't the mod's)
        let presets = lab.tmp.path().join(r"Profiles\A\ReShade\Presets");
        for name in ["Warm.ini", "Warm (2).ini"] {
            std::fs::remove_file(presets.join(name)).unwrap();
        }
        assert_eq!(lab.on("A", |p| p.list()).unwrap().len(), 1);
        let file = lab.tmp.path().join("Warm.ini");
        std::fs::write(&file, LOOK).unwrap();
        lab.on("A", |p| p.add(&file)).unwrap();
        assert_eq!(lab.on("A", |p| p.list()).unwrap()[0].from, None);
    }

    #[test]
    fn a_mods_settings_that_cant_be_read_are_passed_over() {
        let lab = Lab::new();
        std::fs::write(lab.tmp.path().join(r"Look\bin\ReShade.ini"), b"[GENERAL]\nmine=\xFC\n").unwrap();
        lab.on("A", |p| p.pick(r"bin\Warm.ini", "ReShade")).unwrap();
        let ini = Ini::read(&lab.tmp.path().join(r"Profiles\A\ReShade\ReShade.ini")).unwrap();
        assert_eq!(ini.get("GENERAL", "mine"), None);
    }

    #[test]
    fn every_setting_that_names_a_preset_follows_its_new_name() {
        let lab = Lab::new();
        let own = lab.on("A", |p| p.pick(r"bin\Warm.ini", "ReShade")).unwrap();
        let at = lab.tmp.path().join(r"Profiles\A\ReShade\ReShade.ini");
        let mut ini = Ini::read(&at).unwrap();
        let named = |names: &[&str]| names.iter().map(|n| format!(r".\reshade-presets\{n}.ini")).collect::<Vec<_>>();
        ini.set("GENERAL", "PresetPath", &named(&["Cold"]));
        ini.set("GENERAL", "StartupPresetPath", &named(&["Warm"]));
        ini.set("GENERAL", "PresetShortcutPaths", &named(&["Cold", "Warm"]));
        ini.write(&at).unwrap();
        lab.on("A", |p| p.rename(&own, &FolderName::new("Hot").unwrap(), "ReShade")).unwrap();
        let ini = Ini::read(&at).unwrap();
        assert_eq!(ini.list("GENERAL", "PresetPath"), named(&["Cold"]));
        assert_eq!(ini.list("GENERAL", "StartupPresetPath"), named(&["Hot"]));
        assert_eq!(ini.list("GENERAL", "PresetShortcutPaths"), named(&["Cold", "Hot"]));
    }

    #[test]
    fn a_preset_is_added_and_renamed() {
        let lab = Lab::new();
        let file = lab.tmp.path().join("Cold.ini");
        std::fs::write(&file, LOOK).unwrap();
        let first = lab.on("A", |p| p.add(&file)).unwrap();
        assert_eq!(first, r"bin\reshade-presets\Cold.ini");
        assert_eq!(lab.on("A", |p| p.add(&file)).unwrap(), r"bin\reshade-presets\Cold (2).ini");
        assert!(lab.on("A", |p| p.add(&lab.tmp.path().join(r"Look\bin\other.ini"))).is_err(), "no preset");
        lab.on("A", |p| p.pick(&first, "ReShade")).unwrap();
        let named = |to: &str| lab.on("A", |p| p.rename(&first, &FolderName::new(to).unwrap(), "ReShade"));
        assert!(named("Cold (2)").is_err(), "there is one already");
        assert_eq!(named("cold").unwrap(), r"bin\reshade-presets\cold.ini");
        let used: Vec<_> = lab.on("A", |p| p.list()).unwrap().into_iter().filter(|p| p.used).collect();
        assert_eq!(used.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["cold"], "it stays the one in use");
    }

    #[test]
    fn a_reshade_that_cant_be_read_is_left_alone() {
        let lab = Lab::new();
        let at = lab.tmp.path().join(r"Profiles\A\ReShade\ReShade.ini");
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, b"[GENERAL]\n\xFF").unwrap();
        assert!(lab.on("A", |p| p.pick(r"bin\Warm.ini", "ReShade")).is_err());
        assert_eq!(std::fs::read(&at).unwrap(), b"[GENERAL]\n\xFF");
    }
}
