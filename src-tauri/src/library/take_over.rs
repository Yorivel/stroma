//! Taking differences between two profiles over from one into the other (#166): the interface compares them
//! (`comparelines.ts`) and says which mods, rules and plugins; what they are is read from the other profile.

use serde::Deserialize;

use super::load_order::{Entry, EntryRef, LoadOrder};
use super::rules::Rule;
use crate::error::{Error, Result};
use crate::files::same_name;
use crate::plugin_files::{self, Plugin};

/// What a profile takes over from another.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Taken {
    /// Mods that are on in the other, in its order.
    pub mods: Vec<TakenMod>,
    /// Mods it has off.
    pub off: Vec<String>,
    /// Rules it has.
    pub rules: Vec<Rule>,
    /// Rules it doesn't have.
    pub without: Vec<Rule>,
    /// Plugins that are on in the other, in its order.
    pub plugins: Vec<TakenPlugin>,
    /// Plugins it has off, or not at all.
    pub plugins_off: Vec<String>,
}

/// A mod taken over: on, with the parts the other uses.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenMod {
    /// Its name.
    pub name: String,
    /// It gets another place; otherwise it stays where it is.
    pub moves: bool,
    /// That place: right below this one (none: at the top).
    #[serde(default)]
    pub below: Option<EntryRef>,
}

/// A plugin taken over: on.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenPlugin {
    /// Its file's name.
    pub name: String,
    /// It gets another place; otherwise it stays where it is.
    pub moves: bool,
    /// That place: right behind this one (none: first of those that can move).
    #[serde(default)]
    pub below: Option<String>,
}

impl Taken {
    /// How many things are taken over, for the log.
    pub fn count(&self) -> usize {
        let plugins = self.plugins.len() + self.plugins_off.len();
        self.mods.len() + self.off.len() + self.rules.len() + self.without.len() + plugins
    }

    /// Whether plugins are among them.
    pub fn has_plugins(&self) -> bool {
        !self.plugins.is_empty() || !self.plugins_off.is_empty()
    }

    /// Changes `order` as far as its mods and rules go; `from`: the other profile's.
    ///
    /// # Errors
    /// A mod or the one it goes below isn't there any more.
    pub fn apply_to_list(&self, order: &mut LoadOrder, from: &LoadOrder) -> Result<()> {
        for name in &self.off {
            order.set_enabled(name, false)?;
        }
        for TakenMod { name, moves, below } in &self.mods {
            let is_it = |e: &Entry| e.mod_name().is_some_and(|n| same_name(n, name));
            let Some(Entry::Mod { enabled, choice, .. }) = from.entries.iter().find(|e| is_it(e)) else {
                return Err(Error::not_found("mod", name.as_str()));
            };
            let at = order.entries.iter().position(is_it).ok_or_else(|| Error::not_found("mod", name.as_str()))?;
            if let Entry::Mod { enabled: on, choice: own, .. } = &mut order.entries[at] {
                *on = *enabled;
                own.clone_from(choice);
            }
            if *moves {
                let entry = order.entries.remove(at);
                let to = match below {
                    Some(below) => order.place_above(Some(below))? + 1,
                    None => 0,
                };
                order.entries.insert(to, entry);
            }
        }
        order.remove_rules(&self.without);
        for rule in &self.rules {
            order.set_rule(rule.clone(), None);
        }
        Ok(())
    }

    /// Changes `plugins`, those of the changed list.
    ///
    /// # Errors
    /// A plugin isn't there, or it is one the game always loads itself.
    pub fn apply_to_plugins(&self, plugins: &mut Vec<Plugin>) -> Result<()> {
        // (one that went with its mod is off already)
        let there = |name: &&String| plugins.iter().any(|p| same_name(&p.found.name, name));
        let off: Vec<String> = self.plugins_off.iter().filter(there).cloned().collect();
        plugin_files::set_enabled(plugins, &off, false)?;
        for TakenPlugin { name, moves, below } in &self.plugins {
            let name = std::slice::from_ref(name);
            plugin_files::set_enabled(plugins, name, true)?;
            if *moves {
                let behind = match below {
                    Some(below) => {
                        let at = plugins.iter().position(|p| same_name(&p.found.name, below));
                        at.ok_or_else(|| Error::not_found("plugin", below.as_str()))? + 1
                    }
                    None => 0,
                };
                let above = plugins[behind..].iter().find(|p| !p.fixed && !same_name(&p.found.name, &name[0]));
                let above = above.map(|p| p.found.name.clone());
                plugin_files::move_to(plugins, name, above.as_deref())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list written as `+On -Off #Separator`, with `:Variant` after a mod that has one.
    fn list(text: &str) -> LoadOrder {
        let entry = |word: &str| {
            let (kind, rest) = word.split_at(1);
            let (name, variant) = rest.split_once(':').map_or((rest, None), |(n, v)| (n, Some(v)));
            let choice = variant.map_or(String::new(), |v| format!("variant = \"{v}\"\n"));
            match kind {
                "#" => format!("[[entry]]\nseparator = \"{name}\"\n"),
                _ => format!("[[entry]]\nmod = \"{name}\"\nenabled = {}\n{choice}", kind == "+"),
            }
        };
        toml::from_str(&text.split(' ').map(entry).collect::<String>()).unwrap()
    }
    fn shown(order: &LoadOrder) -> String {
        let word = |e: &Entry| match e {
            Entry::Separator { label } => format!("#{label}"),
            Entry::Mod { name, enabled, choice } => {
                let variant = match choice {
                    Some(super::super::load_order::Choice::Variant(v)) => format!(":{v}"),
                    _ => String::new(),
                };
                format!("{}{name}{variant}", if *enabled { '+' } else { '-' })
            }
        };
        order.entries.iter().map(word).collect::<Vec<_>>().join(" ")
    }
    fn taken(json: &str) -> Taken {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn mods_come_with_their_place_and_parts() {
        let from = list("#Top +A +B:Blue #Looks +C");
        let mut order = list("#Top +A #Looks +C -B:Red");
        let mods = r#"{"mods": [{"name": "b", "moves": true, "below": {"name": "A", "separator": false}}]}"#;
        taken(mods).apply_to_list(&mut order, &from).unwrap();
        assert_eq!(shown(&order), shown(&from));
    }

    #[test]
    fn a_mod_goes_below_a_separator_or_to_the_top() {
        let from = list("+C #Looks +A +B");
        let mut order = list("+A +B +C #Looks");
        let json = r#"{"mods": [{"name": "C", "moves": true}, {"name": "A", "moves": true, "below":
            {"name": "Looks", "separator": true}}, {"name": "B", "moves": true, "below": {"name": "A", "separator": false}}]}"#;
        taken(json).apply_to_list(&mut order, &from).unwrap();
        assert_eq!(shown(&order), shown(&from));
    }

    #[test]
    fn a_version_takes_the_others_place_and_one_that_stays_keeps_its_own() {
        let from = list("+A -A2 +B:One");
        let mut order = list("-A +A2 +B:Two");
        let json = r#"{"mods": [{"name": "A", "moves": false}, {"name": "B", "moves": false}], "off": ["A2"]}"#;
        taken(json).apply_to_list(&mut order, &from).unwrap();
        assert_eq!(shown(&order), "+A -A2 +B:One");
    }

    #[test]
    fn rules_come_and_go() {
        let rule = |winner: &str, loser: &str| serde_json::json!({ "winner": winner, "loser": loser });
        let mut order = list("+A +B");
        let taken: Taken =
            serde_json::from_value(serde_json::json!({ "rules": [rule("A", "B")], "without": [rule("B", "A")] }))
                .unwrap();
        order.rules = taken.without.clone();
        taken.apply_to_list(&mut order, &LoadOrder::default()).unwrap();
        assert_eq!((order.rules.as_slice(), taken.count()), (taken.rules.as_slice(), 2));
    }

    #[test]
    fn what_is_gone_is_said() {
        let from = list("+A");
        let mut order = list("+B");
        let json = r#"{"mods": [{"name": "A", "moves": false}]}"#;
        assert!(taken(json).apply_to_list(&mut order, &from).is_err());
    }
}
