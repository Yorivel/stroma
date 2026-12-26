//! The enabled mods' files that don't work with the installed version of the game (Skyrim's SKSE plugins, #99): the game's
//! plugin tells them ([`GamePlugin::unfit`]). The mod list flags their mods, and a launch asks before it starts with one it
//! hasn't asked about yet ([`Accepted`]).

use std::path::Path;

use serde::{Deserialize, Serialize};
use stroma_game_api::{GamePlugin, ModFile, Unfit};
use stroma_vfs::Layer;

use crate::error::Result;
use crate::files::Document;
use crate::library::load_order::LoadOrder;
use crate::library::GameSetup;
use crate::session;

/// What of the mods doesn't work with the installed version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Misfits {
    /// The game's version (1.7.104).
    pub version: String,
    /// Each file, or what is missing (never empty).
    pub files: Vec<Misfit>,
}

/// A file that doesn't work with the installed version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Misfit {
    /// The mod it is of. None: of none.
    #[serde(rename = "mod")]
    pub of: Option<String>,
    /// Its name.
    pub file: String,
    /// What is wrong with it, in words that go on from its name.
    pub why: String,
    /// What it is known by once accepted: the fault without what changes with the other mods.
    #[serde(skip)]
    known_by: String,
}

/// What of `files`, the mods of `layers`' as `plugin` gets them, doesn't work with the game installed in `folder`. None:
/// nothing, or the plugin can't tell.
pub fn among(plugin: Option<&dyn GamePlugin>, folder: &Path, files: &[ModFile], layers: &[Layer]) -> Option<Misfits> {
    let plugin = plugin.filter(|p| p.judges_versions())?;
    let version = crate::desktop::exe_version(&folder.join(plugin.game().exe))?;
    let mut unfit = plugin.unfit(folder, &version, files);
    unfit.sort_by_key(|u| u.order); // (as the mod list has them)
    let of = |order: usize| session::owner(&layers[order]).to_owned();
    let misfit = |u: Unfit| {
        let of = u.order.map(of);
        let known_by = format!("{}: {} {}", of.as_deref().unwrap_or("(no mod)"), u.file, u.why);
        Misfit { of, file: u.file, why: u.why + &u.needed, known_by }
    };
    let files: Vec<_> = unfit.into_iter().map(misfit).collect();
    let version = version.strip_suffix(".0").unwrap_or(&version).to_owned();
    (!files.is_empty()).then_some(Misfits { version, files })
}

/// The same for the enabled mods of `order`.
pub fn find(setup: &GameSetup, order: &LoadOrder, folder: &Path, plugin: &dyn GamePlugin) -> Result<Option<Misfits>> {
    if !plugin.judges_versions() {
        return Ok(None);
    }
    let (index, layers) = session::compile(setup, order, folder, Some(plugin))?;
    let over = session::wins_over(order, &layers);
    Ok(among(Some(plugin), folder, &session::mod_files(&index, &layers, &over), &layers))
}

/// `Generated\Accepted misfits.toml`'s name.
const FILE: &str = "Accepted misfits.toml";

/// What the user played with though it doesn't work with the game's version: a launch asks about it once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Accepted {
    version: String,
    files: Vec<String>,
}

impl Document for Accepted {
    const HEADER: &'static str =
        "The mods' files that you played with though they aren't made for the installed version of the game: Stroma
asks about each once before it starts the game. Safe to delete (it asks again).";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("version", "The game's version they were found with: another one is asked about anew."),
        ("files", "Each mod, its file and what is wrong with it."),
    ];
}

/// Whether the game may start with these `misfits`: the user says so now (`anyway`), or did before to each of them.
pub fn accept(setup: &GameSetup, misfits: &Misfits, anyway: bool) -> Result<bool> {
    let path = setup.generated_dir().join(FILE);
    let mut accepted = Accepted::read_or_default(&path);
    if accepted.version != misfits.version {
        accepted = Accepted { version: misfits.version.clone(), files: Vec::new() };
    }
    let mut new: Vec<String> = misfits.files.iter().map(|m| m.known_by.clone()).collect();
    new.retain(|file| !accepted.files.contains(file));
    if new.is_empty() {
        return Ok(true);
    }
    if anyway {
        // (another profile's stay)
        accepted.files.append(&mut new);
        accepted.write(&path)?;
    }
    Ok(anyway)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_misfit_is_asked_about_once_for_each_version() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library").join("Game"));
        setup.create_folders().unwrap();
        let misfits = |version: &str, files: &[&str]| Misfits {
            version: version.into(),
            files: files
                .iter()
                .map(|f| Misfit { of: None, file: (*f).to_owned(), why: "is old".into(), known_by: (*f).to_owned() })
                .collect(),
        };
        let accepts = |misfits: Misfits, anyway| accept(&setup, &misfits, anyway).unwrap();
        assert!(!accepts(misfits("1", &["a"]), false));
        assert!(!accepts(misfits("1", &["a"]), false), "asking isn't an answer");
        assert!(accepts(misfits("1", &["a"]), true));
        assert!(accepts(misfits("1", &["a"]), false));
        assert!(!accepts(misfits("1", &["a", "b"]), false), "a new one");
        assert!(accepts(misfits("1", &["b"]), true));
        assert!(accepts(misfits("1", &["a", "b"]), false));
        assert!(!accepts(misfits("2", &["a"]), false), "another version");
    }

    #[test]
    fn only_a_game_whose_plugin_can_tell_is_judged() {
        let folder = Path::new("nowhere");
        assert_eq!(among(None, folder, &[], &[]), None);
        assert_eq!(among(Some(&stroma_crimson_desert::PLUGIN), folder, &[], &[]), None);
        let skyrim = crate::plugins::for_steam(489_830).unwrap();
        assert!(skyrim.judges_versions());
        assert_eq!(among(Some(skyrim), folder, &[], &[]), None, "a game without its exe has no version");
    }
}
