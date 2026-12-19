//! Games whose anti-cheat may ban for mods (#59): the list Stroma ships as data (`data\anti-cheat.toml`: games by
//! store id, and the anti-cheats' files to look for in any game's folder). Stroma warns before adding such a game and
//! before its first launch with mods; the player may accept the risk, once per game (`Game.toml`'s
//! `anti-cheat-accepted`). The core knows no game: the list is data.

use std::path::Path;
use std::sync::LazyLock;

use serde::Deserialize;

/// The list, as shipped.
const LIST: &str = include_str!("../data/anti-cheat.toml");

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct List {
    #[serde(default)]
    anti_cheat: Vec<AntiCheat>,
    #[serde(default)]
    game: Vec<Listed>,
}

/// An anti-cheat found by its files.
#[derive(Debug, Deserialize)]
struct AntiCheat {
    name: String,
    files: Vec<String>,
}

/// A game known to ban for mods.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Listed {
    #[expect(dead_code, reason = "names the entry for whoever reads the file")]
    name: String,
    steam_app_id: u32,
    why: String,
}

static READ: LazyLock<List> = LazyLock::new(|| {
    toml::from_str(LIST).unwrap_or_else(|e| {
        log::error!("the anti-cheat list can't be read: {e}");
        List::default()
    })
});

/// Why playing a game with mods may cost its account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Risk {
    /// What was found: the anti-cheat's name, or the game's when it is listed without one found.
    pub what: String,
    /// The warning's reason.
    pub why: String,
}

/// The risk of the Steam game `app_id` installed in `folder`: listed, or an anti-cheat found in its folder.
pub fn risk(app_id: u32, folder: &Path) -> Option<Risk> {
    let list = &*READ;
    let found = found(list, folder);
    if let Some(listed) = list.game.iter().find(|g| g.steam_app_id == app_id) {
        let what = found.map_or_else(|| "an anti-cheat".to_owned(), |a| a.name.clone());
        return Some(Risk { what, why: listed.why.clone() });
    }
    found.map(|a| Risk {
        what: a.name.clone(),
        why: format!("{} is in its folder: it may ban accounts for programs loaded into the game.", a.name),
    })
}

/// The first anti-cheat whose files are in `folder` or a folder right inside it.
fn found<'a>(list: &'a List, folder: &Path) -> Option<&'a AntiCheat> {
    let names = |dir: &Path| -> Vec<(String, bool)> {
        std::fs::read_dir(dir).map_or_else(
            |_| Vec::new(),
            |entries| {
                entries.flatten().map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path().is_dir())).collect()
            },
        )
    };
    let top = names(folder);
    let mut all = top.clone();
    for (name, _) in top.iter().filter(|(_, dir)| *dir) {
        all.extend(names(&folder.join(name)));
    }
    list.anti_cheat.iter().find(|a| a.files.iter().any(|f| all.iter().any(|(n, _)| *n == f.to_lowercase())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::touch;

    #[test]
    fn the_shipped_list_reads() {
        let list: List = toml::from_str(LIST).unwrap();
        assert!(!list.anti_cheat.is_empty() && !list.game.is_empty());
    }

    #[test]
    fn a_listed_game_or_an_anti_cheat_in_its_folder_is_a_risk() {
        let tmp = tempfile::tempdir().unwrap();
        let (plain, eac, listed) = (tmp.path().join("Plain"), tmp.path().join("Eac"), tmp.path().join("Listed"));
        touch(&plain, &["bin/game.exe"]);
        touch(&eac, &["Game/EASYANTICHEAT/settings.json", "Game/eldenring.exe"]);
        touch(&listed, &["game.exe", "BattlEye/BEClient.dll"]);
        assert_eq!(risk(1, &plain), None);
        let found = risk(1, &eac).unwrap();
        assert_eq!(found.what, "Easy Anti-Cheat");
        assert!(found.why.starts_with("Easy Anti-Cheat is in its folder"), "{}", found.why);
        assert_eq!(risk(730, &plain).unwrap().what, "an anti-cheat");
        let both = risk(359_550, &listed).unwrap();
        assert_eq!(both.what, "BattlEye");
        assert!(both.why.starts_with("BattlEye bans"), "{}", both.why);
    }
}
