//! What a conflict rule (#89, `library/rules.rs`) comes to, before it is saved: the files its two mods share, and every file
//! the game would get from another mod with it. Found as the Conflicts view finds them, once with the rule and once
//! without.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use stroma_game_api::packed::By;
use stroma_game_api::{ClashSide, GamePlugin};

use crate::conflicts::{clashes, packed_contests, told_whole};
use crate::error::Result;
use crate::files::{name_key, same_name};
use crate::library::load_order::LoadOrder;
use crate::library::rules::{Rule, Scope};
use crate::library::GameSetup;
use crate::session::{self, owner};

/// What says who wins a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Decided {
    /// The mod list, with the rules.
    List,
    /// The mod list, between files at different paths that are one to the game: of the rules, only those for whole mods.
    Mods,
    /// The archives' order: of whole archives, with the rules for whole mods.
    Archives,
    /// The game's plugins, or a loose file over an archive: no rule does.
    Plugins,
}

/// A file the rule is or could be about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleFile {
    /// Its path in the game's folder, or inside the archives (or, when none of them says that, the winning archive's).
    pub path: String,
    pub decided: Decided,
    /// Both mods of the rule have it.
    pub shared: bool,
    /// It is one of those the rule is for (its folder, its file, inside archives).
    pub covered: bool,
    /// The mod the game gets it from now.
    pub before: String,
    /// The one it would get it from.
    pub after: String,
}

/// A file several mods have: who wins it, and all who have it.
struct Contested {
    path: String,
    decided: Decided,
    winner: String,
    mods: Vec<String>,
    /// Its loose copies' paths, as [`name_key`] gives them.
    paths: Vec<String>,
}

/// The files `rule` is about in `order` over the game in `folder` (`instead`: the rule it takes the place of), by path.
pub fn files(
    setup: &GameSetup,
    order: &LoadOrder,
    (folder, plugin): (&Path, Option<&dyn GamePlugin>),
    names: Option<(&Path, &str)>,
    rule: &Rule,
    instead: Option<&Rule>,
) -> Result<Vec<RuleFile>> {
    let mut with = order.clone();
    with.set_rule(rule.clone(), instead);
    let now = contested(setup, order, (folder, plugin), names)?;
    let mut then = contested(setup, &with, (folder, plugin), names)?;
    let scope = rule.scope.key();
    let mut found: Vec<RuleFile> = now
        .into_iter()
        .filter_map(|(key, now)| {
            let after = then.remove(&key).map_or_else(|| now.winner.clone(), |then| then.winner);
            let has = |name: &str| now.mods.iter().any(|m| same_name(m, name));
            let shared = has(&rule.winner) && has(&rule.loser);
            // (of files at different paths, the rule's two mods can have theirs at one: a rule about it counts there)
            let of = |name: &str| {
                let paths = now.mods.iter().zip(&now.paths).filter(|(m, _)| same_name(m, name));
                paths.map(|(_, path)| path).collect::<Vec<_>>()
            };
            let theirs = of(&rule.loser);
            let same: Vec<_> = of(&rule.winner).into_iter().filter(|path| theirs.contains(path)).collect();
            let at_one = now.decided == Decided::Mods && !same.is_empty();
            (shared || after != now.winner).then_some(RuleFile {
                decided: if at_one { Decided::List } else { now.decided },
                shared,
                covered: match now.decided {
                    _ if at_one => same.iter().any(|path| scope.covers(path)),
                    Decided::List => now.paths.iter().any(|path| scope.covers(path)),
                    Decided::Mods | Decided::Archives => matches!(scope, Scope::Mod | Scope::Archives),
                    Decided::Plugins => false,
                },
                path: now.path,
                before: now.winner,
                after,
            })
        })
        .collect();
    found.sort_by_cached_key(|file| name_key(&file.path));
    Ok(found)
}

/// Every file several mods have, by what it is known by: its path (its name, where only that counts), or its hash in the
/// archives.
fn contested(
    setup: &GameSetup,
    order: &LoadOrder,
    (folder, plugin): (&Path, Option<&dyn GamePlugin>),
    names: Option<(&Path, &str)>,
) -> Result<BTreeMap<(String, u64), Contested>> {
    let (index, layers) = session::compile(setup, order, folder, plugin)?;
    let mod_of = |layer: usize| owner(&layers[layer]).to_owned();
    let mut found = BTreeMap::new();
    let mut add = |key: (String, u64), path: String, decided: Decided, mods: Vec<String>, paths: Vec<String>| {
        let winner = mods[0].clone();
        if mods.iter().any(|m| *m != winner) {
            found.insert(key, Contested { path, decided, winner, mods, paths });
        }
    };
    let shared = |path: &str| plugin.is_some_and(|p| p.shares(path));
    let over = session::wins_over(order, &layers);
    let clashes = clashes(plugin, setup, folder, &session::mod_files(&index, &layers, &over)).found;
    let whole = told_whole(&clashes);
    // (each such file's sides, its winner first)
    let mut told: BTreeMap<String, Vec<&ClashSide>> = BTreeMap::new();
    for clash in clashes.iter().filter(|c| c.at.is_none() && !shared(&c.lost.path)) {
        told.entry(name_key(&clash.file)).or_insert_with(|| vec![&clash.won]).push(&clash.lost);
    }
    for (key, sides) in told {
        let one = sides.iter().all(|side| same_name(&side.path, &sides[0].path));
        let paths = sides.iter().map(|side| name_key(&side.path)).collect();
        let decided = if one { Decided::List } else { Decided::Mods };
        add((key, 0), sides[0].path.clone(), decided, sides.iter().map(|side| mod_of(side.order)).collect(), paths);
    }
    let ruled = |path: &str| !shared(path) || plugin.is_some_and(|p| p.ordered(path));
    for file in index.conflicts().filter(|f| ruled(&f.path) && !whole.contains(&f.path.to_lowercase())) {
        let others = file.losers.iter().copied().chain(file.named.iter().map(|(layer, _)| *layer));
        let mods = std::iter::once(file.winner).chain(others).map(mod_of).collect();
        let by_name = plugin.is_some_and(|p| p.by_name(&file.path));
        let known_by = if by_name { file.path.rsplit('\\').next().unwrap_or_default() } else { &file.path };
        let paths = std::iter::once(&file.path).chain(file.named.iter().map(|(_, path)| path)).map(|p| name_key(p));
        add((name_key(known_by), 0), file.path.clone(), Decided::List, mods, paths.collect());
    }
    let (packed, _) = packed_contests((&index, &layers, &[]), order, folder, plugin, names)?;
    for contest in packed {
        let Some(first) = contest.archives.first() else { continue };
        let decided = if matches!(first.by, By::Order | By::List) { Decided::Archives } else { Decided::Plugins };
        let mods = contest.archives.iter().map(|holder| mod_of(holder.order)).collect();
        add(
            (String::new(), contest.hash),
            contest.name.unwrap_or_else(|| first.path.clone()),
            decided,
            mods,
            Vec::new(),
        );
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FolderName;

    #[test]
    fn files_at_other_paths_that_are_one_to_the_game_are_told_and_only_a_rule_for_all_reaches_them() {
        /// Every mod's `.dds` is one file to the game, the last mod's its.
        struct One;
        impl GamePlugin for One {
            fn game(&self) -> &stroma_game_api::Game {
                &stroma_crimson_desert::GAME
            }
            fn clashes(&self, _: &Path, files: &[stroma_game_api::ModFile], _: &Path) -> stroma_game_api::Clashes {
                let side = |f: &stroma_game_api::ModFile| ClashSide { order: f.copies[0].order, path: f.path.into() };
                let (mut lost, mut won) = (side(&files[0]), side(&files[1]));
                if files[0].copies[0].over.contains(&won.order) {
                    std::mem::swap(&mut lost, &mut won);
                }
                let (gets, instead, settled) = (String::new(), String::new(), stroma_game_api::Settled::Later);
                let clash = stroma_game_api::Clash {
                    file: "ui\\x.dds".into(),
                    at: None,
                    gets,
                    instead,
                    lost,
                    won,
                    settled,
                    used: None,
                };
                stroma_game_api::Clashes { found: vec![clash], ..Default::default() }
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::touch(&setup.mods_dir(), &["Alpha\\ui\\a.dds", "Beta\\ui\\b.dds"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["Alpha", "Beta"] {
            order.set_enabled(name, true).unwrap();
        }
        let told = |scope| {
            let rule = Rule { winner: "Alpha".into(), loser: "Beta".into(), scope };
            let game = tmp.path().join("Game");
            let files = files(&setup, &order, (&game, Some(&One)), None, &rule, None).unwrap();
            files.into_iter().map(|f| (f.decided, f.shared, f.covered, f.after)).collect::<Vec<_>>()
        };
        assert_eq!(told(Scope::Mod), [(Decided::Mods, true, true, "Alpha".to_owned())]);
        assert_eq!(told(Scope::Folder("ui".into())), [(Decided::Mods, true, false, "Beta".to_owned())]);
    }

    #[test]
    fn a_rule_for_a_folder_counts_between_two_mods_at_one_path_though_a_third_has_the_file_elsewhere() {
        /// All `.dds` are one file to the game: each path's winner, the last path's first.
        struct One;
        impl GamePlugin for One {
            fn game(&self) -> &stroma_game_api::Game {
                &stroma_crimson_desert::GAME
            }
            fn clashes(&self, _: &Path, files: &[stroma_game_api::ModFile], _: &Path) -> stroma_game_api::Clashes {
                let sides = |f: &stroma_game_api::ModFile| {
                    f.copies.iter().map(|c| ClashSide { order: c.order, path: f.path.into() }).collect::<Vec<_>>()
                };
                let mut all: Vec<_> = files.iter().rev().flat_map(sides).collect();
                let won = all.pop().unwrap();
                let clash = |lost| stroma_game_api::Clash {
                    file: "ui\\x.dds".into(),
                    at: None,
                    gets: String::new(),
                    instead: String::new(),
                    lost,
                    won: won.clone(),
                    settled: stroma_game_api::Settled::Later,
                    used: None,
                };
                stroma_game_api::Clashes { found: all.into_iter().map(clash).collect(), ..Default::default() }
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::touch(&setup.mods_dir(), &["Alpha\\ui\\a.dds", "Beta\\ui\\a.dds", "Gamma\\ui\\b.dds"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["Alpha", "Beta", "Gamma"] {
            order.set_enabled(name, true).unwrap();
        }
        let game = tmp.path().join("Game");
        let told = |loser: &str, folder: &str| {
            let rule = Rule { winner: "Alpha".into(), loser: loser.into(), scope: Scope::Folder(folder.into()) };
            let files = files(&setup, &order, (&game, Some(&One)), None, &rule, None).unwrap();
            files.into_iter().map(|f| (f.decided, f.covered, f.after)).collect::<Vec<_>>()
        };
        assert_eq!(told("Beta", "ui"), [(Decided::List, true, "Alpha".to_owned())]);
        assert_eq!(told("Beta", "sky"), [(Decided::List, false, "Beta".to_owned())]);
        assert_eq!(told("Gamma", "ui"), [(Decided::Mods, false, "Beta".to_owned())]);
    }

    #[test]
    fn a_rules_files_are_told_before_it_is_saved() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("Alpha"), &["sky\\a.dds", "b.dds", "own.dds"]);
        crate::testing::touch(&mods.join("Beta"), &["sky\\a.dds", "c.dds"]);
        crate::testing::touch(&mods.join("Gamma"), &["Sky\\A.dds", "b.dds", "c.dds"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["Alpha", "Beta", "Gamma"] {
            order.set_enabled(name, true).unwrap();
        }
        let game = tmp.path().join("Game");
        let told = |order: &LoadOrder, rule: &Rule, instead: Option<&Rule>| -> Vec<String> {
            let files = files(&setup, order, (&game, None), None, rule, instead).unwrap();
            files.iter().map(|f| format!("{} {}>{} {}", f.path, f.before, f.after, f.shared)).collect()
        };
        let rule = |winner: &str, loser: &str, scope| Rule { winner: winner.into(), loser: loser.into(), scope };
        let sky = rule("Alpha", "Gamma", Scope::Folder("sky".into()));
        assert_eq!(told(&order, &sky, None), ["b.dds Gamma>Gamma true", "sky\\a.dds Gamma>Alpha true"]);
        let all = rule("Alpha", "Gamma", Scope::Mod);
        assert_eq!(told(&order, &all, None), ["b.dds Gamma>Alpha true", "sky\\a.dds Gamma>Alpha true"]);
        order.rules.push(all.clone());
        assert_eq!(told(&order, &sky, Some(&all))[0], "b.dds Alpha>Gamma true", "in the other one's place");
        order.rules.push(rule("Gamma", "Beta", Scope::Mod));
        let back = rule("Beta", "Gamma", Scope::Mod);
        assert_eq!(told(&order, &back, None)[0], "c.dds Gamma>Beta true", "the opposite rule goes");
    }
}
