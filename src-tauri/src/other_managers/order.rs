//! The game's own order of its mods, where it has one ([`stroma_game_api::ModOrder`]: The Witcher 3's `mods.settings`): it, not the other
//! manager's list, said which mod won. An imported profile keeps the list, as it is what the user knows, and gets rules
//! where the two say otherwise about mods that have something in common.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use stroma_game_api::GamePlugin;

use super::{OtherProfile, Setup, Target};
use crate::error::Result;
use crate::files::{self, FolderName};
use crate::library::load_order::LoadOrder;
use crate::library::rules::{Rule, Scope};
use crate::session::{self, owner};

/// The game's list of mods as `profile` had it: its own copy, or for the profile in use the game's.
pub fn list_of(setup: &Setup, profile: &OtherProfile, into: &Target) -> Option<Vec<u8>> {
    let order = into.judge.plugin?.mod_order()?;
    let name = order.list.rsplit('\\').next()?;
    let own: Option<PathBuf> = profile.dir.as_ref().map(|dir| dir.join(name));
    let shared = crate::profile_folders::real(order.list).into_iter();
    let shared = shared.filter(|_| setup.main.as_ref() == Some(&profile.name));
    own.into_iter().chain(shared).find_map(|list| std::fs::read(list).ok())
}

/// Gives the profile `made` the rules with which its mods win as the game's `list` said.
pub fn follow_games_order(into: &Target, made: &str, list: Option<&[u8]>) -> Result<()> {
    let judge = into.judge;
    let (Some(plugin), Some(folder), Some(list)) = (judge.plugin, judge.game, list) else { return Ok(()) };
    let Some(own) = plugin.mod_order() else { return Ok(()) };
    let made = FolderName::new(made)?;
    let mut order = into.game.saved_load_order(&made)?;
    // (a rule can take others along: looked at again until the two say the same)
    for _ in 0..5 {
        let place = |path: &str| (own.place)(list, path);
        let rules = missing(&meets(into, &order, plugin, folder)?, place);
        let rules: Vec<Rule> = rules.into_iter().filter(|rule| !order.rules.contains(rule)).collect();
        if rules.is_empty() {
            break;
        }
        log::info!("import: {made}: {} rules, as the game's own order says", rules.len());
        for rule in rules {
            order.set_rule(rule, None);
        }
        into.game.save_load_order(&made, &order)?;
    }
    Ok(())
}

/// A mod's name, and its file that others meet.
type Side = (String, String);

/// Where the mods of `order` contradict each other: the mods' files that do in each place, the one that wins first.
fn meets(into: &Target, order: &LoadOrder, plugin: &dyn GamePlugin, folder: &Path) -> Result<Vec<Vec<Side>>> {
    let (index, layers) = session::compile(into.game, order, folder, Some(plugin))?;
    let over = session::wins_over(order, &layers);
    let files = session::mod_files(&index, &layers, &over);
    let side = |layer: usize, path: String| (owner(&layers[layer]).to_owned(), path);
    let packed = plugin.packed(folder, &files, &[]).into_iter();
    let mut all: Vec<Vec<Side>> =
        packed.map(|contest| contest.archives.into_iter().map(|a| side(a.order, a.path)).collect()).collect();
    let mut clashing: BTreeMap<String, Vec<Side>> = BTreeMap::new();
    for clash in plugin.clashes(folder, &files, &into.game.generated_dir()).found {
        let sides = clashing.entry(clash.file).or_default();
        for side in [clash.won, clash.lost].map(|its| side(its.order, its.path)) {
            if !sides.contains(&side) {
                sides.push(side);
            }
        }
    }
    all.extend(clashing.into_values());
    Ok(all)
}

/// The rules that are needed for mods that meet to win in the order of their `place`.
fn missing(meets: &[Vec<Side>], place: impl Fn(&str) -> Option<usize>) -> Vec<Rule> {
    let mut wrong: BTreeSet<(&str, &str)> = BTreeSet::new();
    for sides in meets {
        for (at, (now, its)) in sides.iter().enumerate() {
            for (other, theirs) in &sides[at + 1..] {
                let ahead = matches!((place(its), place(theirs)), (Some(now), Some(other)) if other < now);
                if ahead && !files::same_name(now, other) {
                    wrong.insert((other, now));
                }
            }
        }
    }
    // (mods with several folders can each be ahead of the other: the list's order stays)
    let once = wrong.iter().filter(|(a, b)| !wrong.contains(&(*b, *a)));
    once.map(|(winner, loser)| Rule {
        winner: (*winner).to_owned(),
        loser: (*loser).to_owned(),
        scope: Scope::Archives,
    })
    .collect()
}
