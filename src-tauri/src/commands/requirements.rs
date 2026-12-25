//! What mods about to be installed need besides (#90): the mods their Nexus pages list as required, and those these need,
//! that the profile doesn't have on.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::*;
use crate::nexus::pages::Page;

/// How far from mod to mod it looks.
const DEEPEST: usize = 6;

/// A mod that others need and the profile doesn't have on.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Needed {
    mod_id: u64,
    name: String,
    /// The mods that need it, by their pages' names, with what each page says about it.
    by: Vec<NeededBy>,
    /// Only mods that come with the new ones need it, not those themselves.
    indirect: bool,
    /// Every page that names it calls it optional.
    optional: bool,
    /// The installed mod from its page, which is off; None: it isn't installed.
    installed: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct NeededBy {
    name: String,
    notes: Option<String>,
}

/// What was found so far, going from the mods' pages to those of the mods they need.
#[derive(Default)]
struct Search {
    found: BTreeMap<u64, Needed>,
    /// What each page names, in its order.
    names: HashMap<u64, Vec<u64>>,
    /// The pages that were, or are about to be, read.
    asked: BTreeSet<u64>,
}

impl Search {
    /// Takes in what `pages` list (`first`: those of the mods to install), given the profile's mods from each page (`have`: whether one is on, and the first
    /// mod), and answers which pages to read next: those of missing mods that are really needed.
    fn take(&mut self, pages: &[Page], have: &HashMap<u64, (bool, String)>, first: bool) -> Vec<u64> {
        for page in pages {
            self.asked.insert(page.mod_id);
        }
        for page in pages {
            for r in &page.requirements {
                let Some(id) = r.nexus_id.filter(|&id| id != page.mod_id && !r.by_stroma) else { continue };
                let there = have.get(&id);
                if there.is_some_and(|(on, _)| *on) {
                    continue;
                }
                self.names.entry(page.mod_id).or_default().push(id);
                let needed = self.found.entry(id).or_insert_with(|| Needed {
                    mod_id: id,
                    name: r.name.clone(),
                    by: Vec::new(),
                    indirect: true,
                    optional: true,
                    installed: there.map(|(_, name)| name.clone()),
                });
                needed.indirect &= !first;
                needed.optional &= r.optional();
                needed.by.push(NeededBy { name: page.name.clone(), notes: r.notes.clone() });
            }
        }
        let next = |n: &&Needed| !n.optional && n.installed.is_none() && !self.asked.contains(&n.mod_id);
        self.found.values().filter(next).map(|n| n.mod_id).collect()
    }

    /// What `wanted` need, each after the mods it needs itself, so that they load in that order; not `wanted` themselves
    /// (two mods installed together may need each other).
    fn in_order(mut self, wanted: &[u64]) -> Vec<Needed> {
        fn visit(id: u64, names: &HashMap<u64, Vec<u64>>, seen: &mut BTreeSet<u64>, out: &mut Vec<u64>) {
            if seen.insert(id) {
                for &next in names.get(&id).into_iter().flatten() {
                    visit(next, names, seen, out);
                }
                out.push(id);
            }
        }
        let (mut seen, mut order) = (BTreeSet::new(), Vec::new());
        for &id in wanted {
            visit(id, &self.names, &mut seen, &mut order);
        }
        order.into_iter().filter(|id| !wanted.contains(id)).filter_map(|id| self.found.remove(&id)).collect()
    }
}

/// What the mods of the Nexus pages `mod_ids` need that isn't on in the profile (`profile`, else the one in use), the
/// mods those need included; each comes after what it needs itself. What Stroma does itself is left out, and so are
/// requirements that aren't mods on Nexus Mods (the mod's page lists them).
#[tauri::command]
pub async fn needed_mods(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    profile: Option<String>,
    mod_ids: Vec<u64>,
) -> Answer<Vec<Needed>> {
    let data = answer(state.user_data())?.clone();
    let (domain, have) = tauri::async_runtime::spawn_blocking(move || {
        answer((|| {
            let mut managed = ManagedGame::open(&data, &game)?;
            if let Some(profile) = profile {
                managed.show_profile(&profile)?;
            }
            let (order, _) = managed.load_order()?;
            let have = pages_of(&order, |name| managed.page_of(name, &managed.setup.mod_info(name)));
            Ok((managed.nexus_domain().map(str::to_owned), have))
        })())
    })
    .await
    .map_err(|e| e.to_string())??;
    let Some(domain) = domain else { return Ok(Vec::new()) };
    let mut search = Search::default();
    let mut next = mod_ids.clone();
    for round in 0..DEEPEST {
        if next.is_empty() {
            break;
        }
        let pages = answer(nexus.pages(&domain, &next, false).await)?;
        search.asked.extend(&next); // (a page Nexus doesn't have isn't asked for again)
        next = search.take(&pages, &have, round == 0);
    }
    Ok(search.in_order(&mod_ids))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::mod_info::Requirement;

    /// A page and what it lists: ids, with a note.
    fn page(id: u64, needs: &[(u64, &str)]) -> Page {
        let requirement = |&(id, note): &(u64, &str)| Requirement {
            name: format!("Mod {id}"),
            nexus_id: Some(id),
            notes: Some(note.to_owned()),
            by_stroma: note == "manager",
            ..Requirement::default()
        };
        let mut page: Page =
            serde_json::from_value(serde_json::json!({ "modId": id, "name": format!("Mod {id}") })).unwrap();
        page.requirements = needs.iter().map(requirement).collect();
        page
    }

    #[test]
    fn what_a_mod_needs_comes_after_what_that_needs_itself() {
        // (1 needs 3 and 2, 2 needs 3 and 1 again; 4 is only optional, 5 is on, 6 is off, 7 another mod manager)
        let have = HashMap::from([(5, (true, "Five".to_owned())), (6, (false, "Six".to_owned()))]);
        let mut search = Search::default();
        let listed = [(3, ""), (2, "Required"), (4, "Optional"), (5, ""), (6, ""), (7, "manager")];
        let next = search.take(&[page(1, &listed)], &have, true);
        assert_eq!(next, [2, 3], "not what is optional, or there");
        assert_eq!(
            search.take(&[page(2, &[(3, "v2"), (1, "")]), page(3, &[(6, "")])], &have, false),
            Vec::<u64>::new()
        );
        let needed = search.in_order(&[1]);
        let ids: Vec<u64> = needed.iter().map(|n| n.mod_id).collect();
        assert_eq!(ids, [6, 3, 2, 4]);
        assert_eq!(needed[0].installed.as_deref(), Some("Six"));
        assert_eq!(needed.iter().map(|n| n.optional).collect::<Vec<_>>(), [false, false, false, true]);
        assert_eq!(needed.iter().map(|n| n.indirect).collect::<Vec<_>>(), [false; 4], "1 names them all");
        assert_eq!(needed[1].by.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Mod 1", "Mod 2"]);
    }

    #[test]
    fn mods_installed_together_need_nothing_of_each_other() {
        let mut search = Search::default();
        assert_eq!(search.take(&[page(1, &[(2, "")]), page(2, &[(1, "")])], &HashMap::new(), true), Vec::<u64>::new());
        assert_eq!(search.in_order(&[1, 2]), Vec::<Needed>::new());
    }

    #[test]
    fn a_mod_one_page_calls_optional_and_another_needs_is_needed() {
        let mut search = Search::default();
        let next = search.take(&[page(1, &[(3, "Recommended")]), page(2, &[(3, "")])], &HashMap::new(), true);
        assert_eq!(next, [3]);
        assert!(!search.in_order(&[1, 2])[0].optional);
    }
}
