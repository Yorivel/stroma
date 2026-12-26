//! A profile's conflict rules (#89): which mod wins over which, for all its files, a folder, a single file, or inside
//! packed files. The mod list's order stays the baseline; a rule puts the one mod right behind the other for the files
//! it is about ([`stroma_game_api::order`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use stroma_game_api::order::arrange;
use stroma_vfs::name::normalize;

use crate::files::{name_key, same_name};

/// "`winner` wins over `loser`", for the files `scope` says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawRule", into = "RawRule")]
pub struct Rule {
    /// The mod that wins.
    pub winner: String,
    /// The mod it wins over.
    pub loser: String,
    /// Where.
    pub scope: Scope,
}

impl std::fmt::Display for Rule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { winner, loser, scope } = self;
        write!(f, "{winner} wins over {loser}")?;
        match scope {
            Scope::Mod => Ok(()),
            Scope::Folder(path) | Scope::File(path) => write!(f, " for {path}"),
            Scope::Archives => write!(f, " inside archives"),
        }
    }
}

/// The files a rule is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// All files both mods have.
    Mod,
    /// Those in this folder of the game's (and in the folders in it).
    Folder(String),
    /// This one (its path in the game's folder).
    File(String),
    /// Those inside packed files, where the game has an order of its own for them.
    Archives,
}

impl Scope {
    /// Whether it is about the loose file at `path` (both as [`name_key`]).
    pub fn covers(&self, path: &str) -> bool {
        match self {
            Self::Mod => true,
            Self::Folder(folder) => path.strip_prefix(folder.as_str()).is_some_and(|rest| rest.starts_with('\\')),
            Self::File(file) => file == path,
            Self::Archives => false,
        }
    }

    /// The more it says exactly, the more it counts: a file over a folder, a folder over the one it is in.
    fn precision(&self) -> usize {
        match self {
            Self::Mod => 0,
            Self::Archives => 1,
            Self::Folder(folder) => folder.len(),
            Self::File(_) => usize::MAX,
        }
    }

    pub fn key(&self) -> Self {
        match self {
            Self::Folder(path) => Self::Folder(name_key(path)),
            Self::File(path) => Self::File(name_key(path)),
            other => other.clone(),
        }
    }
}

/// A rule as the file has it: `winner`, `loser`, and `folder`, `file` or `archives = true` unless it is for all files.
#[derive(Serialize, Deserialize)]
struct RawRule {
    winner: String,
    loser: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    archives: bool,
}

impl TryFrom<RawRule> for Rule {
    type Error = String;

    fn try_from(raw: RawRule) -> Result<Self, String> {
        let path = |path: &str| match normalize(path) {
            path if path.is_empty() => Err("a rule's folder or file needs a path in the game's folder".to_owned()),
            path => Ok(path),
        };
        let scope = match (raw.folder, raw.file, raw.archives) {
            (None, None, false) => Scope::Mod,
            (Some(folder), None, false) => Scope::Folder(path(&folder)?),
            (None, Some(file), false) => Scope::File(path(&file)?),
            (None, None, true) => Scope::Archives,
            _ => return Err("a rule has a folder, a file or archives, not several of them".into()),
        };
        if same_name(&raw.winner, &raw.loser) {
            return Err(format!("a rule needs two mods, not {} twice", raw.winner));
        }
        Ok(Self { winner: raw.winner, loser: raw.loser, scope })
    }
}

impl From<Rule> for RawRule {
    fn from(rule: Rule) -> Self {
        let (folder, file, archives) = match rule.scope {
            Scope::Mod => (None, None, false),
            Scope::Folder(path) => (Some(path), None, false),
            Scope::File(path) => (None, Some(path), false),
            Scope::Archives => (None, None, true),
        };
        Self { winner: rule.winner, loser: rule.loser, folder, file, archives }
    }
}

impl Rule {
    /// Whether it is about the same files of the same two mods, whichever of them wins.
    pub fn is_about_the_same(&self, other: &Self) -> bool {
        let mods = |a: &str, b: &str| same_name(&self.winner, a) && same_name(&self.loser, b);
        self.scope.key() == other.scope.key()
            && (mods(&other.winner, &other.loser) || mods(&other.loser, &other.winner))
    }
}

/// A profile's rules over the mods of a launch, by the mods' numbers.
#[derive(Debug, Default)]
pub struct Rules(Vec<Known>);

#[derive(Debug)]
struct Known {
    /// Its place among the rules given.
    at: usize,
    winner: usize,
    loser: usize,
    scope: Scope,
}

impl Rules {
    /// `rules` over `mods` (their names, each with its number): those of other mods don't count, nor two that say the
    /// opposite of each other.
    pub fn over<'a>(rules: &[Rule], mods: impl Fn(&str) -> Option<usize> + 'a) -> Self {
        let known = |(at, rule): (usize, &Rule)| {
            let opposed = |other: &Rule| rule.is_about_the_same(other) && !same_name(&rule.winner, &other.winner);
            if rules.iter().any(opposed) {
                return None;
            }
            Some(Known { at, winner: mods(&rule.winner)?, loser: mods(&rule.loser)?, scope: rule.scope.key() })
        };
        Self(rules.iter().enumerate().filter_map(known).collect())
    }

    /// Whether any is about loose files.
    pub fn any_loose(&self) -> bool {
        self.0.iter().any(|rule| rule.scope != Scope::Archives)
    }

    /// Whether mod `a` is to win over mod `b`, by the most exact of the rules between the two that `counts`.
    fn lets(&self, a: usize, b: usize, counts: impl Fn(&Scope) -> bool) -> bool {
        self.between(a, b, counts).is_some_and(|rule| rule.winner == a)
    }

    /// The most exact of the rules between mods `a` and `b` that `counts`.
    fn between(&self, a: usize, b: usize, counts: impl Fn(&Scope) -> bool) -> Option<&Known> {
        let between = |rule: &&Known| [(a, b), (b, a)].contains(&(rule.winner, rule.loser)) && counts(&rule.scope);
        self.0.iter().filter(between).max_by_key(|rule| rule.scope.precision())
    }

    /// Whether mod `a` is to win over mod `b` inside packed files.
    pub fn in_archives(&self, a: usize, b: usize) -> bool {
        self.lets(a, b, |scope| matches!(scope, Scope::Mod | Scope::Archives))
    }

    /// The rule (its place among those given) by which mod `winner` wins over `loser`: one between the two, or, where the list
    /// alone would let `loser` win, one that puts `winner` behind another of the mods that have the file. `copies`: them, each
    /// with its path; None: it is inside archives. None: no rule does.
    pub fn deciding(&self, winner: usize, loser: usize, copies: Option<&[(usize, &str)]>) -> Option<usize> {
        let counts = |a: usize, b: usize, scope: &Scope| match copies {
            Some(copies) => copies.iter().any(|(of, path)| (*of == a || *of == b) && scope.covers(&name_key(path))),
            None => matches!(scope, Scope::Mod | Scope::Archives),
        };
        let direct = self.between(winner, loser, |scope| counts(winner, loser, scope));
        if direct.is_some() || winner > loser {
            return direct.filter(|rule| rule.winner == winner).map(|rule| rule.at);
        }
        let there = |of: usize| copies.is_some_and(|copies| copies.iter().any(|(m, _)| *m == of));
        let its = |rule: &&Known| rule.winner == winner && there(rule.loser) && counts(winner, rule.loser, &rule.scope);
        self.0.iter().find(its).map(|rule| rule.at)
    }

    /// The mods of `copies` (each a mod and its path; one file, or files that are the same one to the game) in the order they
    /// win, the last over all. They are given the lowest first. None: no rule changes it.
    pub fn arrange(&self, copies: &[(usize, &str)]) -> Option<Vec<usize>> {
        let mut mods: Vec<usize> = Vec::new();
        for (of, _) in copies {
            if !mods.contains(of) {
                mods.push(*of);
            }
        }
        if !self.0.iter().any(|rule| mods.contains(&rule.winner) && mods.contains(&rule.loser)) {
            return None;
        }
        let paths: BTreeSet<(usize, String)> = copies.iter().map(|(of, path)| (*of, name_key(path))).collect();
        let over = |a: usize, b: usize| {
            let (a, b) = (mods[a], mods[b]);
            self.lets(a, b, |scope| paths.iter().any(|(of, path)| (*of == a || *of == b) && scope.covers(path)))
        };
        let order = arrange(mods.len(), over);
        (!order.is_sorted()).then(|| order.into_iter().map(|at| mods[at]).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rule: `A>C`, with the folder, file (`=path`) or `archives` it is for after a space.
    fn rule(says: &str) -> Rule {
        let (mods, scope) = says.split_once(' ').unwrap_or((says, ""));
        let (winner, loser) = mods.split_once('>').unwrap();
        let scope = match scope {
            "" => Scope::Mod,
            "archives" => Scope::Archives,
            path => path.strip_prefix('=').map_or(Scope::Folder(path.into()), |file| Scope::File(file.into())),
        };
        Rule { winner: winner.into(), loser: loser.into(), scope }
    }

    /// The order of the mods A, B and C for a file they all have.
    fn order(rules: &[&str], path: &str) -> String {
        let rules: Vec<Rule> = rules.iter().map(|says| rule(says)).collect();
        let rules = Rules::over(&rules, |name| "ABC".find(&name.to_uppercase()));
        let order = rules.arrange(&[(0, path), (1, path), (2, path)]).unwrap_or(vec![0, 1, 2]);
        order.into_iter().map(|at| char::from(b"ABC"[at])).collect()
    }

    #[test]
    fn a_rule_counts_where_it_says() {
        assert_eq!(order(&["a>C"], "x.dds"), "BCA");
        assert_eq!(order(&["A>C Textures\\Sky"], "textures\\sky\\x.dds"), "BCA");
        assert_eq!(order(&["A>C Textures\\Sky"], "textures\\skyline\\x.dds"), "ABC", "another folder");
        assert_eq!(order(&["A>C =textures\\X.dds"], "Textures\\x.dds"), "BCA");
        assert_eq!(order(&["A>C =textures\\x.dds"], "textures\\y.dds"), "ABC");
        assert_eq!(order(&["A>C archives"], "x.dds"), "ABC");
        assert_eq!(order(&["A>Off"], "x.dds"), "ABC", "a mod that is off");
    }

    #[test]
    fn the_most_exact_rule_counts() {
        let rules = ["A>C", "C>A textures", "A>C textures\\sky", "C>A =textures\\sky\\x.dds"];
        assert_eq!(order(&rules, "meshes\\x.nif"), "BCA");
        assert_eq!(order(&rules, "textures\\x.dds"), "ABC");
        assert_eq!(order(&rules, "textures\\sky\\y.dds"), "BCA");
        assert_eq!(order(&rules, "textures\\sky\\x.dds"), "ABC");
        assert_eq!(order(&["A>C textures", "C>A Textures"], "textures\\x.dds"), "ABC", "opposites: neither counts");
        assert_eq!(order(&["A>C", "A>C textures", "C>A textures"], "textures\\x.dds"), "BCA", "what is left does");
    }

    #[test]
    fn inside_archives_a_rule_for_them_counts_over_one_for_the_mod() {
        let wins = |rules: &[&str]| {
            let rules: Vec<Rule> = rules.iter().map(|says| rule(says)).collect();
            let rules = Rules::over(&rules, |name| "ABC".find(name));
            (rules.in_archives(0, 2), rules.in_archives(2, 0))
        };
        assert_eq!(wins(&["A>C"]), (true, false));
        assert_eq!(wins(&["A>C", "C>A archives"]), (false, true));
        assert_eq!(wins(&["A>C textures", "A>C =x.archive"]), (false, false), "its order is of whole archives");
    }

    #[test]
    fn where_names_count_a_rule_for_one_place_of_the_two_does() {
        let rules = Rules::over(&[rule("A>B one")], |name| "AB".find(name));
        assert_eq!(rules.arrange(&[(0, "one\\x.dds"), (1, "two\\x.dds")]), Some(vec![1, 0]));
        assert_eq!(rules.arrange(&[(0, "two\\x.dds"), (1, "two\\x.dds")]), None);
    }

    #[test]
    fn the_rule_that_decides_is_told() {
        let rules = [rule("A>C textures"), rule("A>C"), rule("B>A archives")];
        let known = Rules::over(&rules, |name| "ABC".find(name));
        let by = |winner, loser, path: &str| {
            let copies = [(0, path), (1, path), (2, path)];
            known.deciding(winner, loser, Some(&copies)).map(|at| rules[at].to_string())
        };
        assert_eq!(by(0, 2, "textures\\x.dds").as_deref(), Some("A wins over C for textures"), "the most exact one");
        assert_eq!(by(0, 2, "x.dds").as_deref(), Some("A wins over C"));
        assert_eq!(by(0, 1, "x.dds").as_deref(), Some("A wins over C"), "over the one in between by it too");
        assert_eq!(by(2, 1, "x.dds"), None, "the list says that");
        assert_eq!(known.deciding(1, 0, None), Some(2));
        assert_eq!(known.deciding(2, 1, None), None);
    }

    #[test]
    fn a_rule_is_written_and_read_in_plain_words() {
        let all = ["A>B", "A>B textures\\sky", "A>B =textures\\x.dds", "A>B archives"].map(rule);
        for its in &all {
            let text = toml::to_string(its).unwrap();
            assert_eq!(toml::from_str::<Rule>(&text).unwrap(), *its, "{text}");
        }
        assert_eq!(toml::to_string(&all[3]).unwrap(), "winner = \"A\"\nloser = \"B\"\narchives = true\n");
        let read = |more: &str| toml::from_str::<Rule>(&format!("winner = 'A'\nloser = 'B'\n{more}"));
        assert_eq!(read("folder = 'textures/sky/'").unwrap().scope, Scope::Folder("textures\\sky".into()));
        for wrong in ["folder = ''", "folder = 'x'\nfile = 'y'", "loser = 'a'"] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        assert!(toml::from_str::<Rule>("winner = 'A'\nloser = 'a'").is_err());
    }
}
