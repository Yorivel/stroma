//! What a conflict rule (#89, `library/rules.rs`) comes to, before it is saved: the files its two mods share, and every file
//! the game would get from another mod with it. Found as the Conflicts view finds them, once with the rule and once
//! without.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use stroma_game_api::packed::By;
use stroma_game_api::GamePlugin;

use crate::conflicts::packed_contests;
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
            (shared || after != now.winner).then_some(RuleFile {
                path: now.path,
                decided: now.decided,
                shared,
                covered: match now.decided {
                    Decided::List => now.paths.iter().any(|path| scope.covers(path)),
                    Decided::Archives => matches!(scope, Scope::Mod | Scope::Archives),
                    Decided::Plugins => false,
                },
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
    for file in index.conflicts().filter(|f| !plugin.is_some_and(|p| p.shares(&f.path))) {
        let others = file.losers.iter().copied().chain(file.named.iter().map(|(layer, _)| *layer));
        let mods = std::iter::once(file.winner).chain(others).map(mod_of).collect();
        let by_name = plugin.is_some_and(|p| p.by_name(&file.path));
        let known_by = if by_name { file.path.rsplit('\\').next().unwrap_or_default() } else { &file.path };
        let paths = std::iter::once(&file.path).chain(file.named.iter().map(|(_, path)| path)).map(|p| name_key(p));
        add((name_key(known_by), 0), file.path.clone(), Decided::List, mods, paths.collect());
    }
    let (packed, _) = packed_contests((&index, &layers), order, folder, plugin, names)?;
    for contest in packed {
        let Some(first) = contest.archives.first() else { continue };
        let decided = if first.by == By::Order { Decided::Archives } else { Decided::Plugins };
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
