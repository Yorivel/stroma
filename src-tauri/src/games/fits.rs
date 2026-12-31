//! The enabled mods' files that don't work with the installed version of the game (Skyrim's SKSE plugins, #99): the game's
//! plugin tells them ([`GamePlugin::unfit`]); and those whose place in the game's folder is taken (`taken_places.rs`). The mod list flags their mods, and a launch asks before it starts with one it
//! hasn't asked about yet ([`Accepted`]).

use std::path::Path;

use serde::{Deserialize, Serialize};
use stroma_game_api::{GamePlugin, ModFile, PageFile, Unfit};
use stroma_vfs::Layer;

use crate::error::Result;
use crate::files::Document;
use crate::games::ManagedGame;
use crate::library::load_order::{Entry, LoadOrder};
use crate::library::GameSetup;
use crate::nexus::files::{ModFile as PageModFile, Update};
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
    /// It isn't used because the game's folder has another in its place, whatever the version.
    pub taken: bool,
    /// What puts it right. None: nothing Stroma knows, or the profile's mods weren't looked at for it ([`find`] does).
    pub fix: Option<Fix>,
    /// The page on Nexus Mods that has the right one.
    #[serde(skip)]
    page: Option<u64>,
    /// What it is known by once accepted: the fault without what changes with the other mods.
    #[serde(skip)]
    known_by: String,
}

/// What puts a [`Misfit`] right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fix {
    /// This mod of the profile, which is off.
    SwitchOn {
        #[serde(rename = "mod")]
        name: String,
    },
    /// The file for the game's version from this page on Nexus Mods, in place of the mod `replace` of the same page.
    Get { page: u64, replace: Option<String> },
    /// Taking what lies there out of the game's folder.
    CheckFiles,
}

/// The pages on Nexus Mods whose files go by the version of the installed game ([`GamePlugin::pages_by_version`]).
pub struct ByVersion {
    plugin: &'static dyn GamePlugin,
    version: String,
}

impl ByVersion {
    /// None: the game has no such pages, or its version can't be told.
    pub fn of(plugin: Option<&'static dyn GamePlugin>, folder: &Path) -> Option<Self> {
        let plugin = plugin.filter(|p| !p.pages_by_version().is_empty())?;
        Some(Self { plugin, version: crate::desktop::exe_version(&folder.join(plugin.game().exe))? })
    }

    /// Whether `page` is one of them.
    pub fn covers(&self, page: u64) -> bool {
        self.plugin.pages_by_version().contains(&page)
    }

    /// The file of `files`, all of the page's, for the installed version. None: the page has none (yet).
    pub fn file<'a>(&self, page: u64, files: &'a [PageModFile]) -> Option<&'a PageModFile> {
        // (what its author archived isn't given any more; what is neither, as a list for mod authors, isn't the mod)
        let mut files: Vec<_> =
            files.iter().filter(|f| matches!(f.category.as_str(), "MAIN" | "OLD_VERSION")).collect();
        files.sort_by_key(|f| std::cmp::Reverse((f.date, f.file_id)));
        let told: Vec<_> = files
            .iter()
            .map(|f| PageFile {
                name: &f.name,
                about: f.description.as_deref().unwrap_or_default(),
                main: f.category == "MAIN",
            })
            .collect();
        self.plugin.file_for(page, &self.version, &told).map(|at| files[at])
    }

    /// Whether the file `installed` of such a page has an update: only one for the installed version is.
    pub fn update(&self, page: u64, files: &[PageModFile], installed: u64) -> Update {
        let Some(mine) = files.iter().find(|f| f.file_id == installed) else { return Update::Unknown };
        // (an extra the page still has isn't the mod)
        let is_mod = mine.category == "MAIN" || !mine.current();
        match self.file(page, files).filter(|_| is_mod) {
            Some(file) if file.date > mine.date => Update::Available { file_id: file.file_id, by_hand: false },
            _ => Update::Current,
        }
    }
}

/// What of `files`, the mods of `layers`' as `plugin` gets them, doesn't work with the game installed in `folder`. None:
/// nothing, or it can't be told.
pub fn among(plugin: Option<&dyn GamePlugin>, folder: &Path, files: &[ModFile], layers: &[Layer]) -> Option<Misfits> {
    let plugin = plugin?;
    let version = crate::desktop::exe_version(&folder.join(plugin.game().exe))?;
    let mut unfit = if plugin.judges_versions() { plugin.unfit(folder, &version, files) } else { Vec::new() };
    unfit.sort_by_key(|u| u.order); // (as the mod list has them)
    let of = |order: usize| session::owner(&layers[order]).to_owned();
    let misfit = |u: Unfit| {
        let of = u.order.map(of);
        let known_by = format!("{}: {} {}", of.as_deref().unwrap_or("(no mod)"), u.file, u.why);
        Misfit { of, file: u.file, why: u.why + &u.needed, taken: false, fix: None, page: u.page, known_by }
    };
    let taken = super::taken_places::find(plugin, folder, files).into_iter().map(|t| {
        let why = if t.is_extra {
            "isn't used: the game's own folder has another one, which the game loads first"
        } else {
            "isn't used: the game loads the one it came with before the mods' files are there"
        };
        let fix = t.is_extra.then_some(Fix::CheckFiles);
        let (of, why) = (of(t.order), why.to_owned());
        Misfit {
            known_by: format!("{of}: {} {why}", t.file),
            of: Some(of),
            file: t.file,
            why,
            taken: true,
            fix,
            page: None,
        }
    });
    let files: Vec<_> = unfit.into_iter().map(misfit).chain(taken).collect();
    let version = version.strip_suffix(".0").unwrap_or(&version).to_owned();
    (!files.is_empty()).then_some(Misfits { version, files })
}

/// The same for the enabled mods of `order`, the profile's, with what puts each right ([`Fix`]).
pub fn find(
    managed: &ManagedGame,
    order: &LoadOrder,
    folder: &Path,
    plugin: &dyn GamePlugin,
) -> Result<Option<Misfits>> {
    Ok(find_in(managed, order, &session::read(&managed.setup, order, folder, Some(plugin))?, folder, plugin))
}

/// [`find`] among `mods`, those of `order` as they were just read.
pub fn find_in(
    managed: &ManagedGame,
    order: &LoadOrder,
    mods: &session::Mods,
    folder: &Path,
    plugin: &dyn GamePlugin,
) -> Option<Misfits> {
    let (setup, layers) = (&managed.setup, &mods.layers);
    let over = session::wins_over(order, layers);
    let mut misfits = among(Some(plugin), folder, &session::mod_files(&mods.index, layers, &over), layers);
    for misfit in misfits.iter_mut().flat_map(|m| &mut m.files) {
        let Some(page) = misfit.page else { continue };
        let of_page = order.entries.iter().filter_map(|entry| match entry {
            Entry::Mod { name, enabled, .. } => {
                (managed.page_of(name, &setup.mod_info(name)) == Some(page)).then(|| (name.to_string(), *enabled))
            }
            Entry::Separator { .. } => None,
        });
        misfit.fix = Some(fix(page, misfit.of.as_deref(), of_page.collect()));
    }
    misfits
}

/// What puts right a misfit of the mod `of` (none: something is missing) for which `page` has the right file. `there`: the
/// profile's mods from that page, and whether each is on.
fn fix(page: u64, of: Option<&str>, there: Vec<(String, bool)>) -> Fix {
    let (on, off): (Vec<_>, Vec<_>) = there.into_iter().partition(|(_, on)| *on);
    let on = on.into_iter().map(|(name, _)| name).rfind(|name| of.is_none_or(|of| of == name));
    match off.into_iter().next_back() {
        // (nothing of it is on, so what is off may be the right one: if not, the next check says so)
        Some((name, _)) if of.is_none() && on.is_none() => Fix::SwitchOn { name },
        // (a mod that only brings such a file among others stays)
        _ => Fix::Get { page, replace: on },
    }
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
                .map(|f| Misfit {
                    of: None,
                    file: (*f).to_owned(),
                    why: "is old".into(),
                    taken: false,
                    fix: None,
                    page: None,
                    known_by: (*f).to_owned(),
                })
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
    fn what_puts_a_misfit_right_goes_by_the_mods_of_its_page() {
        let there = |mods: &[(&str, bool)]| mods.iter().map(|(name, on)| ((*name).to_owned(), *on)).collect();
        let get = |replace: Option<&str>| Fix::Get { page: 1, replace: replace.map(str::to_owned) };
        let on = |name: &str| Fix::SwitchOn { name: name.to_owned() };
        assert_eq!(fix(1, None, there(&[])), get(None));
        assert_eq!(fix(1, None, there(&[("Old", false), ("New", false)])), on("New"), "the lower one");
        assert_eq!(fix(1, None, there(&[("There", true), ("Off", false)])), get(Some("There")), "it is on and no use");
        assert_eq!(fix(1, Some("SKSE"), there(&[("SKSE", true), ("Off", false)])), get(Some("SKSE")));
        assert_eq!(fix(1, Some("Big Pack"), there(&[])), get(None), "the pack has other files too");
    }

    #[test]
    fn an_update_is_for_the_installed_version() {
        let plugin = crate::plugins::for_steam(489_830).unwrap();
        let at = |version: &str| ByVersion { plugin, version: version.to_owned() };
        let file = |id: u64, category: &str, about: &str| PageModFile {
            file_id: id,
            name: "Skyrim Script Extender (SKSE64) Steam".into(),
            version: None,
            category: category.into(),
            date: id,
            group_id: None,
            changelog_text: Vec::new(),
            description: Some(format!("Compatible with Skyrim Special Edition {about} from Steam")),
            size: None,
        };
        let files = [
            file(1, "OLD_VERSION", "1.6.1170"),
            file(3, "OLD_VERSION", "1.6.1170"),
            file(4, "ARCHIVED", "1.7.104"),
            file(5, "MAIN", "1.7.104"),
        ];
        let update = |version: &str, installed| at(version).update(30379, &files, installed);
        let available = |file_id| Update::Available { file_id, by_hand: false };
        assert_eq!(update("1.6.1170.0", 1), available(3), "not the newest, which is for 1.7.104");
        assert_eq!(update("1.6.1170.0", 3), Update::Current);
        assert_eq!(update("1.7.104.0", 3), available(5));
        assert_eq!(update("1.7.104.0", 4), available(5));
        assert_eq!(update("1.7.105.0", 5), Update::Current, "none is out yet");
        assert_eq!(update("1.7.104.0", 9), Update::Unknown);
        assert!(at("1").covers(32444) && !at("1").covers(1));
    }

    #[test]
    fn only_a_game_with_a_version_is_judged() {
        let folder = Path::new("nowhere");
        assert_eq!(among(None, folder, &[], &[]), None);
        assert_eq!(among(Some(&stroma_crimson_desert::PLUGIN), folder, &[], &[]), None);
        let skyrim = crate::plugins::for_steam(489_830).unwrap();
        assert!(skyrim.judges_versions());
        assert_eq!(among(Some(skyrim), folder, &[], &[]), None, "a game without its exe has no version");
    }
}
