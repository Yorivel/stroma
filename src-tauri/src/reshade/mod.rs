//! `ReShade` for every game (#80): one mod in the game's list that Stroma keeps up to date.
//!
//! - The mod holds `ReShade`'s DLL, the effects that were downloaded ([`shaders`]), and the settings a profile starts with. Its
//!   `Mod.toml` says that it is the one ([`InMod`]). Everything else about it is as with any mod.
//! - Where it goes in a game: [`place`]. Where it comes from, and how it is checked: [`site`].
//! - Its settings and presets are each profile's own: [`presets`].
//! - [`BANNER_OFF`]: a small ASI mod of Stroma's own (crate `stroma-reshade-banner`) that hides what `ReShade` shows at the start.

pub mod ini;
pub mod place;
pub mod presets;
pub mod shaders;
pub mod site;

use std::path::Path;

use serde::{Deserialize, Serialize};
use stroma_vfs::launch::Mapping;
use stroma_vfs::{image, Index, Layer};

use crate::error::Result;
use crate::files::{self, Document, FolderName};
use crate::games::taken_places::asked_at_start;
use crate::library::load_order::{Entry, LoadOrder};
use crate::library::mod_info::{self, ModInfo};
use crate::library::GameSetup;

/// Its page.
pub const PAGE: &str = "https://reshade.me";
/// What its mod is called when it is installed.
const NAME: &str = "ReShade";
/// The add-on that hides its banner, beside its DLL.
pub const BANNER_OFF: &str = "StromaReShadeBanner.asi";

/// That add-on, for a 64-bit game or a 32-bit one.
pub fn banner_off(is_64: bool) -> &'static [u8] {
    if is_64 {
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaReShadeBanner.dll"))
    } else {
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaReShadeBanner.x86.dll"))
    }
}

/// Which of its two builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Build {
    /// The one its maker signs. It doesn't load add-ons.
    #[default]
    Standard,
    /// With all add-ons; for games without an anti-cheat.
    Addon,
}

/// What `Mod.toml` says of the mod that holds `ReShade`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct InMod {
    /// Its DLL, in the mod.
    pub file: String,
    /// Its build.
    #[serde(default)]
    pub build: Build,
}

impl InMod {
    /// The folder its DLL is in ("": the top).
    pub fn beside(&self) -> &str {
        self.file.rsplit_once('\\').map_or("", |(folder, _)| folder)
    }

    /// What is beside its DLL called `name`.
    pub fn with(&self, name: &str) -> String {
        presets::join(self.beside(), name)
    }
}

/// Whether the file is `ReShade`'s DLL, whatever its name.
pub fn is_reshade(file: &Path) -> bool {
    crate::desktop::exe_product_name(file).is_some_and(|name| name.eq_ignore_ascii_case("ReShade"))
}

/// The game's mod that holds `ReShade`, if Stroma installed one.
pub fn of(setup: &GameSetup) -> Result<Option<(FolderName, InMod)>> {
    let of = |name: FolderName| Some((setup.mod_info(&name).reshade?, name));
    Ok(setup.mod_names()?.into_iter().find_map(of).map(|(its, name)| (name, its)))
}

/// The one that is on in `order`.
fn on_in(setup: &GameSetup, order: &LoadOrder) -> Option<(FolderName, InMod)> {
    order.entries.iter().find_map(|entry| match entry {
        Entry::Mod { name, enabled: true, .. } => Some((name.clone(), setup.mod_info(name).reshade?)),
        _ => None,
    })
}

/// What the game in `game` opens in the profile's folder (`profile`) instead of beside its exe, while `order` has `ReShade` on.
/// Nothing where the profile's settings can't be read: the game then gets the mods', and the log says why.
pub fn mappings(
    setup: &GameSetup,
    order: &LoadOrder,
    profile: &Path,
    game: &Path,
    mods: (&Index, &[Layer]),
) -> Vec<Mapping> {
    let Some((name, its)) = on_in(setup, order) else { return Vec::new() };
    let presets = presets::Presets { profile, beside: its.beside(), mods };
    presets.mappings(game, name.as_str()).unwrap_or_else(|e| {
        log::warn!("the profile's ReShade settings aren't used: {}", e.log_line());
        Vec::new()
    })
}

/// What is installed: the DLL for `its` place, in `version`, with the settings a profile starts with.
#[derive(Debug)]
pub struct New<'a> {
    /// Where it goes, and its build.
    pub its: InMod,
    /// The version.
    pub version: &'a str,
    /// The DLL.
    pub dll: &'a [u8],
    /// The first `ReShade.ini`.
    pub settings: &'a str,
    /// The add-on that hides its banner, if it is wanted.
    pub banner_off: Option<&'a [u8]>,
}

/// Makes the mod. Answers with its name; no list has it yet.
pub fn install(setup: &GameSetup, new: &New) -> Result<FolderName> {
    let name = setup.free_mod_name(&FolderName::new(NAME)?)?;
    let made = setup.staging_place();
    let put = || -> Result<()> {
        let beside = made.join(new.its.beside());
        files::create_dirs([&beside])?;
        files::write_atomic(&made.join(&new.its.file), new.dll)?;
        files::write_atomic(&beside.join(presets::SETTINGS), new.settings.as_bytes())?;
        if let Some(asi) = new.banner_off {
            files::write_atomic(&beside.join(BANNER_OFF), asi)?;
        }
        let info = ModInfo {
            version: Some(new.version.to_owned()),
            author: Some("crosire".to_owned()),
            description: Some("Effects over the picture of any game. Stroma keeps it up to date.".to_owned()),
            page: Some(PAGE.to_owned()),
            installed: Some(crate::library::install::now()),
            reshade: Some(new.its.clone()),
            ..ModInfo::default()
        };
        info.write(&made.join(mod_info::FILE))?;
        let to = setup.mods_dir().join(&name);
        files::create_dirs(to.parent())?;
        files::rename(&made, &to).map_err(crate::error::io("move", &made))
    };
    if let Err(e) = put() {
        let _ = std::fs::remove_dir_all(&made);
        return Err(e);
    }
    log::info!("{}: ReShade {} ({:?}) installed as {name}", setup.dir.display(), new.version, new.its.build);
    Ok(name)
}

/// Puts the `dll` in `version` and `build` into the mod `name`, in the place of the one there, which reshade.me still has.
pub fn replace(setup: &GameSetup, name: &FolderName, dll: &[u8], version: &str, build: Build) -> Result<()> {
    let info = setup.mod_info_to_change(name)?;
    let Some(its) = info.reshade.clone() else {
        return Err(crate::error::Error::refused("Mod", name.as_str(), "it isn't the ReShade that Stroma installed"));
    };
    let to = setup.mods_dir().join(name).join(&its.file);
    files::create_dirs(to.parent())?;
    files::write_atomic(&to, dll)?;
    let info = ModInfo { version: Some(version.to_owned()), reshade: Some(InMod { build, ..its }), ..info };
    info.write(&setup.mods_dir().join(name).join(mod_info::FILE))?;
    log::info!("{name}: ReShade {version} ({build:?}) is in");
    Ok(())
}

/// Adds the add-on that hides the banner to the mod `name`, or takes it out (`asi`: none).
pub fn hide_banner(setup: &GameSetup, name: &FolderName, its: &InMod, asi: Option<&[u8]>) -> Result<()> {
    let file = setup.mods_dir().join(name).join(its.with(BANNER_OFF));
    match asi {
        Some(asi) => files::write_atomic(&file, asi),
        None => files::missing_ok(std::fs::remove_file(&file)).map(drop).map_err(crate::error::io("remove", &file)),
    }
}

/// The names its DLL can have in a game's folder.
pub const DLLS: [&str; 7] =
    ["dxgi.dll", "d3d9.dll", "d3d10.dll", "d3d11.dll", "d3d12.dll", "opengl32.dll", "ddraw.dll"];

/// A `ReShade` in the game's own folder, put there without Stroma.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct InGame {
    /// Its path there.
    pub path: String,
    /// The game loads it in the place of the mod's. Else both run.
    pub instead: bool,
}

/// The `ReShade` in the game's own `folder` that gets in the way of the one at `place`, whose DLL is `ours` once it is installed.
/// One of the same name does where it is among what `exe` starts with: Windows has loaded it before the mods' files are there
/// (`games/taken_places.rs`). Else the mod's stands in for it.
pub fn in_game(folder: &Path, exe: &str, place: &InMod, ours: Option<&Path>) -> Option<InGame> {
    let there = folder.join(&place.file);
    let (_, name) = place.file.rsplit_once('\\').unwrap_or(("", &place.file));
    let asks = || asked_at_start(&folder.join(exe)).contains(&name.to_lowercase());
    let is_ours = || {
        ours.and_then(|ours| image::build(ours).ok())
            .is_some_and(|ours| image::build(&there).is_ok_and(|its| its == ours))
    };
    if is_reshade(&there) && asks() && !is_ours() {
        return Some(InGame { path: place.file.clone(), instead: true });
    }
    let others = DLLS.iter().map(|dll| place.with(dll)).filter(|path| !files::same_name(path, &place.file));
    let path = others.into_iter().find(|path| is_reshade(&folder.join(path)))?;
    Some(InGame { path, instead: false })
}

/// The other mods among `layers` that have a `ReShade`, in the folder `beside` the game's exe.
pub fn others(layers: &[Layer], ours: Option<&str>, beside: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for layer in layers.iter().filter(|layer| Some(crate::session::owner(layer)) != ours) {
        let has = DLLS.iter().any(|dll| is_reshade(&layer.dir.join(presets::join(beside, dll))));
        let owner = crate::session::owner(layer);
        if has && !all.iter().any(|known| known == owner) {
            all.push(owner.to_owned());
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_installed_and_updated_as_a_mod() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path());
        setup.create_folders().unwrap();
        let its = InMod { file: r"bin\x64\dxgi.dll".into(), build: Build::Standard };
        let new =
            New { its: its.clone(), version: "6.9.0", dll: b"old", settings: "[GENERAL]\n", banner_off: Some(b"asi") };
        let name = install(&setup, &new).unwrap();
        assert_eq!(of(&setup).unwrap(), Some((name.clone(), its.clone())));
        let dir = setup.mods_dir().join(&name);
        std::fs::create_dir_all(dir.join(r"bin\x64\reshade-shaders")).unwrap();
        std::fs::write(dir.join(r"bin\x64\reshade-shaders\mine.fx"), "x").unwrap();
        replace(&setup, &name, b"new", "6.9.1", Build::Addon).unwrap();
        assert_eq!(std::fs::read(dir.join(&its.file)).unwrap(), b"new");
        assert!(dir.join(r"bin\x64\reshade-shaders\mine.fx").is_file(), "nothing else is touched");
        let info = setup.mod_info(&name);
        assert_eq!((info.version.as_deref(), info.reshade.map(|r| r.build)), (Some("6.9.1"), Some(Build::Addon)));
        hide_banner(&setup, &name, &its, None).unwrap();
        hide_banner(&setup, &name, &its, None).unwrap();
        assert!(!dir.join(r"bin\x64").join(BANNER_OFF).exists());
        assert!(replace(&setup, &setup.new_mod("Other").unwrap(), b"x", "1", Build::Standard).is_err());
    }
}
