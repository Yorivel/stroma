//! The game plugins (`stroma-game-api`): what Stroma knows of each game it supports. The core asks them and knows no
//! game itself (docs/ROADMAP.md, "The core knows no game").
//!
//! Stroma ships with no game plugins and will fetch a game's plugin when it finds the game (asked first). Until that
//! exists, the ones in `src-tauri\plugins\` are linked in here, and only here.

use std::sync::LazyLock;

use stroma_game_api::described::Described;
use stroma_game_api::GamePlugin;

/// The games described by a file alone (`stroma_game_api::described`).
const DESCRIBED: &[&str] = &[include_str!("../plugins/witcher.toml"), include_str!("../plugins/skyrimse.toml")];

/// The plugins linked in, read once.
static INSTALLED: LazyLock<Vec<Box<dyn GamePlugin + Send>>> = LazyLock::new(|| {
    let mut all: Vec<Box<dyn GamePlugin + Send>> = vec![Box::new(stroma_crimson_desert::CrimsonDesert)];
    let described = DESCRIBED.iter().map(|text| Described::read(text));
    let own = [
        stroma_cyberpunk2077::plugin(),
        stroma_witcher2::plugin(),
        stroma_witcher3::plugin(),
        stroma_hogwarts::plugin(),
    ];
    for game in described.chain(own) {
        match game {
            Ok(game) => all.push(Box::new(game)),
            Err(e) => log::error!("a game's file can't be read: {e}"),
        }
    }
    all
});

/// The plugins this Stroma has.
pub fn installed() -> impl Iterator<Item = &'static dyn GamePlugin> {
    INSTALLED.iter().map(|plugin| &**plugin as &dyn GamePlugin)
}

/// The names of the games they are for, in order.
pub fn names() -> Vec<&'static str> {
    let mut names: Vec<_> = installed().map(|p| p.called().unwrap_or(p.game().name)).collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// The plugin for the Steam app `app_id`, if Stroma has one.
pub fn for_steam(app_id: u32) -> Option<&'static dyn GamePlugin> {
    installed().find(|p| p.game().steam_app_id == app_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_described_game_can_be_read() {
        for text in DESCRIBED {
            Described::read(text).unwrap();
        }
        stroma_cyberpunk2077::plugin().unwrap();
        stroma_witcher2::plugin().unwrap();
        stroma_witcher3::plugin().unwrap();
        stroma_hogwarts::plugin().unwrap();
        assert_eq!(installed().count(), 5 + DESCRIBED.len());
        assert_eq!(names().len(), installed().count());
        assert!(names().contains(&"Skyrim Special Edition"), "by what Stroma calls it");
    }

    #[test]
    fn a_witcher_mods_scripts_go_beside_the_games_and_their_sources_stay_out() {
        let mod_dir = tempfile::tempdir().unwrap();
        let files = ["SaveCounter.dll", r"Scripts\gui.luc", r"Scripts source\gui.lua", r"Extra\a.lua"];
        crate::testing::touch(mod_dir.path(), &files);
        for_steam(20_900).unwrap().prepare(mod_dir.path()).unwrap();
        for file in [
            r"System\SaveCounter.dll",
            r"System\Scripts\gui.luc",
            r"Scripts source\gui.lua",
            r"Data\Override\Extra\a.lua",
        ] {
            assert!(mod_dir.path().join(file).is_file(), "{file}");
        }
    }

    #[test]
    fn a_skyrim_mods_files_go_where_the_game_looks() {
        let mod_dir = tempfile::tempdir().unwrap();
        let sorted = [
            ("My Mod.esp", r"Data\My Mod.esp"),
            ("My Mod.ini", r"Data\My Mod.ini"),
            ("My Mod_DISTR.ini", r"Data\My Mod_DISTR.ini"),
            (r"Seq\My Mod.seq", r"Data\seq\My Mod.seq"),
            (r"skse\plugins\a.dll", r"Data\SKSE\plugins\a.dll"),
            (r"Nemesis_Engine\mod\a.txt", r"Data\Nemesis_Engine\mod\a.txt"),
            ("enblocal.ini", "enblocal.ini"),
            (r"enbseries\enbbloom.fx", r"enbseries\enbbloom.fx"),
            ("skse64_loader.exe", "skse64_loader.exe"),
        ];
        for (from, _) in sorted {
            let from = mod_dir.path().join(from);
            std::fs::create_dir_all(from.parent().unwrap()).unwrap();
            std::fs::write(from, "").unwrap();
        }
        for_steam(489_830).unwrap().prepare(mod_dir.path()).unwrap();
        for (_, to) in sorted {
            assert!(mod_dir.path().join(to).is_file(), "{to}");
        }
    }

    #[test]
    fn what_skyrims_lod_tools_work_with_is_known() {
        let skyrim = for_steam(489_830).unwrap();
        let reads = |tool: &str, path: &str| skyrim.known_tools().iter().find(|t| t.name == tool).unwrap().reads(path);
        // (named in the tools' own logs)
        for path in [
            r"Data\textures\terrain\lodgen\skyrim.esm\reachtree02_000b8a74.dds",
            r"Data\textures\dyndolod\lod\trees\a.dds",
            r"Data\textures\lod\wrwoodbeam01lod.dds",
            r"Data\meshes\dlc01\lod\a_lod_0.nif",
            r"Data\meshes\lod\riften\a_lod_0.nif",
            r"Data\meshes\_resourcepack\landscape\trees\a.nif",
            "Data\\A.esp",
        ] {
            assert!(reads("DynDOLOD", path), "{path}");
        }
        for path in [
            r"Data\meshes\landscape\trees\reachtree02.nif",
            r"Data\meshes\dlc02\plants\a.nif",
            r"Data\textures\pbr\architecture\whiterun\a.dds",
            r"Data\textures\dungeons\a.dds",
        ] {
            assert!(reads("TexGen", path), "{path}");
        }
        for path in [r"Data\meshes\armor\a.nif", r"Data\textures\actors\a.dds", r"Data\scripts\a.pex"] {
            assert!(!reads("DynDOLOD", path) && !reads("TexGen", path), "{path}");
        }
    }
}
