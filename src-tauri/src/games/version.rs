//! A game's update since its mods were last played (`stroma_vfs::folder::Known`): a launch from Stroma asks before it
//! starts anything ([`updated`]), and a start outside Stroma waits while the notice asks (`notice::ask`). Either way
//! the answer to play with the mods is what moves the record on ([`accept`]), never Stroma's own work in between.

use std::path::Path;

use serde::Serialize;
use stroma_game_api::GamePlugin;
use stroma_vfs::folder::{Known, KNOWN};

use super::steam::SteamApp;
use crate::error::Result;
use crate::files::Document;
use crate::library::load_order::{Entry, LoadOrder};
use crate::library::GameSetup;

impl Document for Known {
    const HEADER: &'static str =
        "The version of the game its mods were last played with. When the game's files are no longer these, Stroma
says that the game was updated before it starts with its mods. Safe to delete (the next start isn't asked about).";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("version", "The version of the game's exe."),
        ("build", "The game's build (Steam's build id)."),
        ("files", "Files every update of the game writes anew, as they were (the last write as Windows counts it)."),
    ];
}

/// An update of a game since its mods were last played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Updated {
    /// The versions, as the game's exe says them, or else Steam's builds.
    pub from: String,
    /// The one installed now.
    pub to: String,
    /// The enabled mods that bring programs (`session::mods_with_code`): the likeliest to need an update too.
    pub mods: Vec<String>,
}

fn now(app: &SteamApp, plugin: &dyn GamePlugin) -> Known {
    Known {
        version: crate::desktop::exe_version(&app.folder.join(plugin.game().exe)),
        build: app.build_id.clone(),
        files: Known::files_now(&app.folder, &plugin.version_files()),
    }
}

/// The game's update since the mods of `order` were last played; None when there was none, no mod is enabled, or this
/// is the first version seen (recorded).
pub fn updated(
    setup: &GameSetup,
    order: &LoadOrder,
    app: &SteamApp,
    plugin: &dyn GamePlugin,
) -> Result<Option<Updated>> {
    let known = Known::read(&setup.generated_dir().join(KNOWN));
    let Some(known) = known.filter(|known| known.changed(&app.folder)) else {
        if !setup.generated_dir().join(KNOWN).is_file() {
            accept(setup, app, plugin)?;
        }
        return Ok(None);
    };
    let now = now(app, plugin);
    let same_build = known.build.is_some() && known.build == now.build; // (its files put back by Steam, say)
    if same_build || !order.entries.iter().any(|e| matches!(e, Entry::Mod { enabled: true, .. })) {
        accept(setup, app, plugin)?;
        return Ok(None);
    }
    let (from, to) = match (known.version, now.version) {
        (Some(from), Some(to)) if from != to => (from, to),
        _ => {
            let build = |b: Option<String>| b.map_or_else(|| "another build".to_owned(), |b| format!("build {b}"));
            (build(known.build), build(now.build))
        }
    };
    Ok(Some(Updated { from, to, mods: crate::session::mods_with_code(setup, order)? }))
}

/// The installed version is the one its mods are played with from now on. After an update, what `Game Output\` has of
/// the caches the game makes anew goes: it was made from the old version's files.
pub fn accept(setup: &GameSetup, app: &SteamApp, plugin: &dyn GamePlugin) -> Result<()> {
    if Known::read(&setup.generated_dir().join(KNOWN)).is_some_and(|known| known.changed(&app.folder)) {
        let outputs = setup.output_dirs(); // (the other profiles' are of the old version as well)
        let rebuilt = outputs.iter().flat_map(|output| plugin.rebuilt().iter().map(|folder| output.join(folder)));
        for old in rebuilt.filter(|old| old.is_dir()) {
            std::fs::remove_dir_all(&old).map_err(crate::error::io("remove", &old))?;
            log::info!("{}: made anew after the game's update: {}", app.name, old.display());
        }
    }
    now(app, plugin).write(&setup.generated_dir().join(KNOWN))
}

/// The managed game whose library folder is `dir`, and where Steam has it.
pub fn find(data: &crate::user_data::UserData, dir: &Path) -> Option<(super::ManagedGame, SteamApp)> {
    let game = super::all(data).into_iter().find(|g| g.setup.dir == dir)?;
    let id = game.steam_app_id()?;
    let app = super::steam::installed_apps().into_iter().find(|a| a.app_id == id)?;
    Some((game, app))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FolderName;

    #[test]
    fn an_update_is_told_until_it_is_accepted() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library").join("Game"));
        setup.create_folders().unwrap();
        let mod_dir = setup.mods_dir().join("Menu").join("bin64");
        std::fs::create_dir_all(&mod_dir).unwrap();
        std::fs::write(mod_dir.join("menu.ASI"), "").unwrap();
        std::fs::create_dir_all(setup.mods_dir().join("Look")).unwrap();
        let profile = FolderName::new(crate::library::FIRST_PROFILE).unwrap();
        let mut order = setup.load_order(&profile).unwrap().0;
        let plugin = &stroma_crimson_desert::PLUGIN;
        let mut app = SteamApp {
            app_id: plugin.game().steam_app_id,
            name: "Game".into(),
            folder: tmp.path().join("Game"),
            build_id: Some("1".into()),
            depots: Vec::new(),
            last_played: None,
        };
        let exe = app.folder.join(plugin.game().exe);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "1").unwrap();

        let told = |order: &LoadOrder, app: &SteamApp| updated(&setup, order, app, plugin).unwrap();
        assert_eq!(told(&order, &app), None, "the first version seen");
        order.set_enabled("Menu", true).unwrap();
        order.set_enabled("Look", true).unwrap();
        assert_eq!(told(&order, &app), None);
        std::fs::write(&exe, "put back").unwrap();
        assert_eq!(told(&order, &app), None, "the same build");
        std::fs::write(&exe, "an update").unwrap();
        app.build_id = Some("2".into());
        let update = Updated { from: "build 1".into(), to: "build 2".into(), mods: vec!["Menu".into()] };
        assert_eq!(told(&order, &app), Some(update.clone()));
        assert_eq!(told(&order, &app), Some(update), "until the user goes on");
        accept(&setup, &app, plugin).unwrap();
        assert_eq!(told(&order, &app), None);
    }
}
