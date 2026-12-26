//! The order file a tool writes (#56): one that sees the mods may write the file that says in which order the game
//! loads the mods' archives (Cyberpunk 2077's `modlist.txt`), some at every start, just to look. Left where it lands
//! it would set the order of every archive from the next launch on, unasked.
//!
//! So the file never outlives the tool: once it has ended, the file is taken out again (what was there before is put
//! back) and compared with the order the game has. Where it would change which mod wins a packed file, the user is
//! asked; Use This Order makes it the winners they can also pick by hand ([`LoadOrder::set_wins_over`], #58), so
//! there is one place that says who wins. Closing the question, or Stroma, leaves the order as it was.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stroma_game_api::packed::Contest;
use stroma_game_api::{GamePlugin, ModCopy, ModFile};

use crate::error::{io, Result};
use crate::files;
use crate::library::load_order::LoadOrder;
use crate::library::GameSetup;
use crate::session::{self, owner};

/// The tool's file while it is compared, in `Generated\`.
const TAKEN: &str = "Tool Order.txt";

/// The order file as it was before a tool started.
#[derive(Debug)]
pub struct Before {
    /// Where the tool's would be: in the folder its files go into.
    at: PathBuf,
    content: Option<Vec<u8>>,
}

impl Before {
    /// Notes the order file of `plugin`'s game in `output`, where a tool's files go; None for a game without one.
    pub fn note(plugin: &dyn GamePlugin, output: &Path) -> Result<Option<Self>> {
        let Some(path) = plugin.packed_order() else { return Ok(None) };
        let at = output.join(path);
        let content = files::missing_ok(std::fs::read(&at)).map_err(io("read", &at))?;
        Ok(Some(Self { at, content }))
    }

    /// Takes the file the tool wrote out, what was there before back in its place. None: it wrote none.
    pub fn take(self) -> Result<Option<Vec<u8>>> {
        let Some(now) = files::missing_ok(std::fs::read(&self.at)).map_err(io("read", &self.at))? else {
            return Ok(None);
        };
        match self.content {
            Some(before) if before == now => return Ok(None),
            Some(before) => files::write_atomic(&self.at, &before)?,
            None => std::fs::remove_file(&self.at).map_err(io("remove", &self.at))?,
        }
        Ok(Some(now))
    }
}

/// A mod and mods it is to win over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub name: String,
    pub over: Vec<String>,
}

/// Packed files that would come from another mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub winner: String,
    /// The mod that wins them now.
    pub loser: String,
    pub files: usize,
}

/// What using a tool's order would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Proposal {
    /// The winners to pick for it.
    pub picks: Vec<Pick>,
    /// What changes with them, the most files first.
    pub changes: Vec<Change>,
    /// Files whose winner in the tool's order no pick between whole mods gives.
    pub missed: usize,
}

/// What the order a tool wrote (`list`) would change in who wins the files inside the archives of `order`'s mods, the
/// game in `folder`. None: nothing.
pub fn proposal(
    setup: &GameSetup,
    order: &LoadOrder,
    folder: &Path,
    plugin: &dyn GamePlugin,
    list: &[u8],
) -> Result<Option<Proposal>> {
    let Some(path) = plugin.packed_order() else { return Ok(None) };
    let (index, layers) = session::compile(setup, order, folder, Some(plugin))?;
    let owner = |layer: usize| owner(&layers[layer]);
    let contests = |order: &LoadOrder| {
        let over = session::wins_over(order, &layers);
        by_hash(plugin.packed(folder, &session::mod_files(&index, &layers, &over), &[]))
    };
    let now = contests(order);

    // The tool's order says it all: the winners picked so far don't count in it.
    let taken = setup.generated_dir().join(TAKEN);
    files::write_atomic(&taken, list)?;
    let none = vec![Vec::new(); layers.len()];
    let mut with_list = session::mod_files(&index, &layers, &none);
    with_list.retain(|f| !files::same_name(f.path, &path));
    with_list
        .push(ModFile { path: &path, copies: vec![ModCopy { order: 0, from: "", source: taken.clone(), over: &[] }] });
    let wanted = by_hash(plugin.packed(folder, &with_list, &[]));
    let _ = std::fs::remove_file(&taken);

    // (winners are picked between mods, not files: a pair of mods goes the way most of their files do)
    let mut ahead: HashMap<(&str, &str), usize> = HashMap::new();
    for contest in wanted.values() {
        let winner = owner(contest.archives[0].order);
        for other in others(contest, winner, owner) {
            *ahead.entry((winner, other)).or_default() += 1;
        }
    }
    let wins = |a, b| ahead.get(&(a, b)).copied().unwrap_or(0);
    let mut picks: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (hash, contest) in &wanted {
        let winner = owner(contest.archives[0].order);
        // (Game Output is no mod: it can't be let win)
        if winner == session::OUTPUT || !now.get(hash).is_some_and(|now| changes_to(now, winner, owner)) {
            continue;
        }
        let over = picks.entry(winner).or_default();
        for other in others(contest, winner, owner) {
            let known = over.iter().any(|o| o == other);
            if other != session::OUTPUT && !known && wins(winner, other) > wins(other, winner) {
                over.push(other.to_owned());
            }
        }
    }
    let picks: Vec<Pick> = (picks.into_iter())
        .filter(|(_, over)| !over.is_empty())
        .map(|(name, over)| Pick { name: name.to_owned(), over })
        .collect();

    // What the picks really do, not what they are meant to.
    let mut picked = order.clone();
    apply(&mut picked, &picks)?;
    let then = contests(&picked);
    let mut changes: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut missed = 0;
    for (hash, contest) in &then {
        let winner = owner(contest.archives[0].order);
        if let Some(now) = now.get(hash).filter(|now| changes_to(now, winner, owner)) {
            *changes.entry((winner, owner(now.archives[0].order))).or_default() += 1;
        }
        missed += usize::from(
            wanted.get(hash).is_some_and(|wanted| changes_to(contest, owner(wanted.archives[0].order), owner)),
        );
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let mut changes: Vec<Change> = (changes.into_iter())
        .map(|((winner, loser), files)| Change { winner: winner.to_owned(), loser: loser.to_owned(), files })
        .collect();
    changes.sort_by_key(|c| std::cmp::Reverse(c.files));
    Ok(Some(Proposal { picks, changes, missed }))
}

/// Picks the winners `picks` says.
pub fn apply(order: &mut LoadOrder, picks: &[Pick]) -> Result<()> {
    picks.iter().try_for_each(|p| order.set_wins_over(&p.name, &p.over, true))
}

fn by_hash(contests: Vec<Contest>) -> BTreeMap<u64, Contest> {
    contests.into_iter().filter(|c| !c.archives.is_empty()).map(|c| (c.hash, c)).collect()
}

/// The mods in `contest` besides `winner`.
fn others<'a>(contest: &'a Contest, winner: &'a str, owner: impl Fn(usize) -> &'a str) -> Vec<&'a str> {
    let mut found: Vec<&str> = contest.archives.iter().map(|h| owner(h.order)).filter(|o| *o != winner).collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether the file of `contest` would be another one coming from `winner`: it isn't the mod that wins it, nor one
/// with the same copy (those aren't named in it).
fn changes_to<'a>(contest: &Contest, winner: &str, owner: impl Fn(usize) -> &'a str) -> bool {
    owner(contest.archives[0].order) != winner && contest.archives.iter().any(|h| owner(h.order) == winner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::packed::Holder;

    /// Archives that are lists of the files in them (`1 2`), loaded by name unless `order.txt` says else; one let win
    /// over others goes right before them.
    struct Paks;
    impl GamePlugin for Paks {
        fn game(&self) -> &stroma_game_api::Game {
            &stroma_crimson_desert::GAME
        }
        fn packed_order(&self) -> Option<String> {
            Some("paks\\order.txt".into())
        }
        fn packed(&self, _: &Path, files: &[ModFile], _: &[String]) -> Vec<Contest> {
            let read = |f: &ModFile| std::fs::read_to_string(&f.copies.last().unwrap().source).unwrap();
            let list = files.iter().find(|f| f.path == "paks\\order.txt").map_or_default(read);
            let mut paks: Vec<&ModFile> = files.iter().filter(|f| f.path != "paks\\order.txt").collect();
            paks.sort_by_key(|f| (list.lines().position(|l| f.path.ends_with(l)).unwrap_or(usize::MAX), f.path));
            for at in 0..paks.len() {
                let over = paks[at].copies[0].over;
                if let Some(to) = paks[..at].iter().position(|f| over.contains(&f.copies[0].order)) {
                    paks[to..=at].rotate_right(1);
                }
            }
            let holder = |f: &&ModFile| Holder {
                path: f.path.into(),
                order: f.copies[0].order,
                files: 1,
                by: stroma_game_api::packed::By::Order,
            };
            (1..=3)
                .map(|hash| {
                    let has = |f: &&&ModFile| read(f).split(' ').any(|n| n == hash.to_string());
                    Contest { hash, name: None, archives: paks.iter().filter(has).map(holder).collect() }
                })
                .filter(|c| c.archives.len() > 1)
                .collect()
        }
    }

    /// The mods A, B and C, each with an archive; the proposal for `list`.
    fn proposed(list: &str, picked: &[Pick]) -> Option<Proposal> {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let paks = [("A\\paks\\a.pak", "1 2"), ("B\\paks\\b.pak", "1 3"), ("C\\paks\\c.pak", "2 3")];
        crate::testing::files(&setup.mods_dir(), &paks);
        let mut order = setup.load_order(&files::FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B", "C"] {
            order.set_enabled(name, true).unwrap();
        }
        apply(&mut order, picked).unwrap();
        let found = proposal(&setup, &order, &tmp.path().join("Game"), &Paks, list.as_bytes()).unwrap();
        assert!(!setup.generated_dir().join(TAKEN).exists());
        found
    }

    fn pick(name: &str, over: &[&str]) -> Pick {
        Pick { name: name.into(), over: over.iter().map(|&o| o.into()).collect() }
    }

    #[test]
    fn a_tools_order_comes_down_to_the_winners_it_changes() {
        assert_eq!(proposed("a.pak\nb.pak\nc.pak", &[]), None, "the order there is");
        let found = proposed("a.pak\nc.pak\nb.pak", &[]).unwrap();
        assert_eq!(found.picks, [pick("C", &["B"])]);
        assert_eq!(found.changes, [Change { winner: "C".into(), loser: "B".into(), files: 1 }]);
        assert_eq!(found.missed, 0);
        // (a winner picked before that the tool's order keeps, and one it turns around)
        assert_eq!(proposed("a.pak\nc.pak\nb.pak", &[pick("C", &["B"])]), None);
        let back = proposed("a.pak\nb.pak\nc.pak", &[pick("C", &["B"])]).unwrap();
        assert_eq!(back.picks, [pick("B", &["C"])]);
    }

    /// What a tool's order (`STROMA_LIST`) would change in a real library (`STROMA_LIBRARY`, `STROMA_GAME` and
    /// `STROMA_APP_ID` as for `session::tests::real_winners`).
    #[test]
    #[ignore = "reads a real library"]
    fn real_order() {
        let var = |name: &str| std::env::var(name).unwrap();
        let setup = GameSetup::at(var("STROMA_LIBRARY"));
        let plugin = crate::games::plugin_for(var("STROMA_APP_ID").parse().unwrap()).unwrap();
        let (order, _) = setup.load_order(&setup.existing_profile("Default").unwrap()).unwrap();
        let list = std::fs::read(var("STROMA_LIST")).unwrap();
        let start = std::time::Instant::now();
        let found = proposal(&setup, &order, Path::new(&var("STROMA_GAME")), plugin, &list).unwrap();
        println!("in {:?}: {found:#?}", start.elapsed());
    }

    #[test]
    fn the_file_a_tool_wrote_is_taken_out_and_what_was_there_comes_back() {
        let tmp = tempfile::tempdir().unwrap();
        let at = tmp.path().join("paks\\order.txt");
        let note = || Before::note(&Paks, tmp.path()).unwrap().unwrap();

        let before = note();
        crate::testing::files(tmp.path(), &[("paks\\order.txt", "tool")]);
        assert_eq!(before.take().unwrap().as_deref(), Some(&b"tool"[..]));
        assert!(!at.exists());
        assert_eq!(note().take().unwrap(), None, "none written");

        crate::testing::files(tmp.path(), &[("paks\\order.txt", "mine")]);
        assert_eq!(note().take().unwrap(), None, "left as it was");
        let before = note();
        std::fs::write(&at, "tool").unwrap();
        assert!(before.take().unwrap().is_some());
        assert_eq!(std::fs::read(&at).unwrap(), b"mine");
    }
}
