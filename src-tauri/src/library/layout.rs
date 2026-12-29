//! Which of an archive's files make up the mod, and where they go (#55): the folder that is the game's, the files left
//! out, and those put elsewhere. Stroma finds it by itself where it can (`install.rs`); otherwise the user sorts them,
//! and `Mod.toml` keeps how ([`super::mod_info::ModInfo::layout`]), so an update is sorted the same way.

use serde::{Deserialize, Serialize};

use crate::files::same_name;

/// An archive's layout. Paths are the archive's, `\` between parts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// The folder whose contents go into the game's folder (empty: the archive itself).
    pub root: String,
    /// The files and folders in it that aren't in the mod.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<String>,
    /// The files and folders put elsewhere, wherever they are in the archive.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<Moved>,
}

/// A file or folder put elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    pub from: String,
    /// Its path in the game's folder.
    pub to: String,
}

/// What stands for the one folder around everything in an archive, which often has the mod's version in its name.
const WRAPPER: &str = "*";

/// What is left of `path` inside `folder` (empty: they are the same); None when it isn't in it.
pub fn inside<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let mut rest = path;
    for name in folder.split('\\').filter(|n| !n.is_empty()) {
        let (first, after) = rest.split_once('\\').unwrap_or((rest, ""));
        if !same_name(first, name) {
            return None;
        }
        rest = after;
    }
    Some(rest)
}

/// `rest` in the folder `folder` (either may be empty).
pub fn join(folder: &str, rest: &str) -> String {
    [folder, rest].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("\\")
}

impl Layout {
    /// The layout that only takes the folder `root`.
    pub fn of(root: String) -> Self {
        Self { root, ..Self::default() }
    }

    /// The layout that puts everything into the game's folder `folder`; what is in a folder of that name already stays there.
    pub fn all_in(folder: &str) -> Self {
        let into = |from: &str| Moved { from: from.to_owned(), to: folder.to_owned() };
        Self { moved: vec![into(""), into(folder)], ..Self::default() }
    }

    /// Where the archive's file at `path` goes in the game's folder; None: it isn't in the mod. What is said of the
    /// innermost folder around it counts.
    pub fn place(&self, path: &str) -> Option<String> {
        let depth = |folder: &str| folder.split('\\').filter(|n| !n.is_empty()).count();
        let root = inside(path, &self.root).map(|rest| (depth(&self.root), 0, Some(rest.to_owned())));
        let without = self.without.iter().filter_map(|f| inside(path, f).map(|_| (depth(f), 1, None)));
        let moved = self
            .moved
            .iter()
            .filter_map(|m| inside(path, &m.from).map(|rest| (depth(&m.from), 2, Some(join(&m.to, rest)))));
        root.into_iter().chain(without).chain(moved).max_by_key(|(depth, kind, _)| (*depth, *kind))?.2
    }

    /// Each path of the archive it names.
    pub fn paths(&self) -> impl Iterator<Item = &String> {
        [&self.root].into_iter().chain(&self.without).chain(self.moved.iter().map(|m| &m.from))
    }

    /// With `change` made to each path of the archive it names.
    fn each(&self, change: impl Fn(&str) -> String) -> Self {
        Self {
            root: change(&self.root),
            without: self.without.iter().map(|p| change(p)).collect(),
            moved: self.moved.iter().map(|m| Moved { from: change(&m.from), to: m.to.clone() }).collect(),
        }
    }

    /// It as `Mod.toml` keeps it: `wrapper`, the one thing at the archive's top, by a `*`.
    pub fn kept(&self, wrapper: Option<&str>) -> Self {
        let Some(wrapper) = wrapper else { return self.clone() };
        self.each(|path| match inside(path, wrapper) {
            Some(rest) if !path.is_empty() => join(WRAPPER, rest),
            _ => path.to_owned(),
        })
    }

    /// A kept one for an archive whose one thing at the top is `wrapper`; None: this archive hasn't one, and it did.
    pub fn of_kept(&self, wrapper: Option<&str>) -> Option<Self> {
        if wrapper.is_none() && self.paths().any(|p| inside(p, WRAPPER).is_some() && !p.is_empty()) {
            return None;
        }
        Some(self.each(|path| match (inside(path, WRAPPER), wrapper) {
            (Some(rest), Some(wrapper)) if !path.is_empty() => join(wrapper, rest),
            _ => path.to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout {
            root: "Sword 1.2\\Black".into(),
            without: vec!["Sword 1.2\\Black\\docs".into()],
            moved: vec![
                Moved { from: "Sword 1.2\\extra.ini".into(), to: "bin64\\extra.ini".into() },
                Moved { from: "Sword 1.2\\Black\\docs\\keep".into(), to: "ui".into() },
            ],
        }
    }

    #[test]
    fn the_innermost_says_where_a_file_goes() {
        let at = |path: &str| layout().place(path);
        assert_eq!(at("Sword 1.2\\Black\\bin64\\x.asi").as_deref(), Some("bin64\\x.asi"));
        assert_eq!(at("sword 1.2\\black\\x.css").as_deref(), Some("x.css"));
        assert_eq!(at("Sword 1.2\\Blacker\\x.css"), None);
        assert_eq!(at("Sword 1.2\\Black\\docs\\a.txt"), None);
        assert_eq!(at("Sword 1.2\\Black\\docs\\keep\\a.css").as_deref(), Some("ui\\a.css"));
        assert_eq!(at("Sword 1.2\\extra.ini").as_deref(), Some("bin64\\extra.ini"));
        assert_eq!(Layout::default().place("a\\b").as_deref(), Some("a\\b"));
    }

    #[test]
    fn a_kept_one_fits_an_update_with_another_folder_around_it() {
        let kept = layout().kept(Some("Sword 1.2"));
        assert_eq!(kept.root, "*\\Black");
        let new = kept.of_kept(Some("Sword 1.3")).unwrap();
        assert_eq!((new.root.as_str(), new.moved[0].from.as_str()), ("Sword 1.3\\Black", "Sword 1.3\\extra.ini"));
        assert_eq!(kept.of_kept(None), None);
        let plain = Layout::of("Black".into());
        assert_eq!(plain.kept(None).of_kept(None), Some(plain.clone()));
        assert_eq!(Layout::default().kept(Some("Sword 1.2")), Layout::default());
    }
}
