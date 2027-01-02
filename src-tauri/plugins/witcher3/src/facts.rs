//! What the mods' scripts say, as far as Stroma asks: kept as long as their files stay as they are. The mod list and the conflicts ask
//! after each change, about hundreds of scripts of which none or one is another.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use stroma_game_api::text::text_of;
use stroma_game_api::{at_once, ModCopy, ModFile};

use crate::natives::imported;
use crate::scripts::Names;
use stroma_red_scripts::functions;

/// A file as it was when it was read: its path, date and size.
pub(crate) type Stamp = (PathBuf, Option<SystemTime>, u64);

/// The file at `path` as it is now.
pub(crate) fn stamp(path: &Path) -> Stamp {
    let facts = std::fs::metadata(path).ok();
    let changed = facts.as_ref().and_then(|facts| facts.modified().ok());
    (path.to_owned(), changed, facts.map_or(0, |facts| facts.len()))
}

/// What a script says.
#[derive(Debug, Default)]
pub(crate) struct Facts {
    /// The classes and the functions outside of them that it changes by annotations.
    pub annotated: BTreeSet<String>,
    pub wrapped: BTreeSet<String>,
    /// The functions it adds to classes by annotations, and those within its own classes.
    pub added: BTreeSet<functions::Key>,
    pub methods: BTreeSet<functions::Key>,
    /// What it has itself.
    pub names: Names,
    /// The functions it takes from programs.
    pub imported: Vec<String>,
}

impl Facts {
    fn of(text: &str) -> Self {
        let mut names = Names::default();
        names.add(text);
        Self {
            annotated: functions::annotated(text),
            wrapped: functions::wrapped(text),
            added: functions::added(text),
            methods: functions::methods(text),
            names,
            imported: imported(text),
        }
    }
}

/// A script of a mod's: its path in the game, the mod's place, and what it says.
pub(crate) type Of<'a> = (&'a str, usize, Arc<Facts>);

/// Whether the file is a script, by its path.
pub(crate) fn is_script(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, end)| end.eq_ignore_ascii_case("ws"))
}

/// The scripts among `files` that can be read, each as the game gets it.
pub(crate) fn of_mods<'a>(files: &'a [ModFile<'a>]) -> Vec<Of<'a>> {
    /// Those that were asked for last.
    static READ: LazyLock<Mutex<HashMap<Stamp, Arc<Facts>>>> = LazyLock::new(Mutex::default);
    let known = std::mem::take(&mut *READ.lock().unwrap_or_else(PoisonError::into_inner));
    let scripts: Vec<_> = files
        .iter()
        .filter(|file| is_script(file.path))
        .filter_map(|file| Some((file.path, file.copies.last()?)))
        .collect();
    let read = |(path, copy): &(&'a str, &ModCopy)| {
        let stamp = stamp(&copy.source);
        let facts = known.get(&stamp).cloned().or_else(|| {
            // (one that can't be read is asked again the next time)
            Some(Arc::new(Facts::of(&text_of(&std::fs::read(&copy.source).ok()?))))
        });
        Some((stamp, (*path, copy.order, facts?)))
    };
    let (mut now, mut all) = (HashMap::new(), Vec::new());
    for (stamp, one) in at_once(&scripts, read).into_iter().flatten() {
        now.insert(stamp, one.2.clone());
        all.push(one);
    }
    READ.lock().unwrap_or_else(PoisonError::into_inner).extend(now);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_read_again_once_it_is_another() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.ws");
        let files = [ModFile {
            path: r"Mods\modA\content\scripts\a.WS",
            copies: vec![ModCopy { order: 3, from: "", source: path.clone(), over: &[] }],
        }];
        let functions = || {
            let all = of_mods(&files);
            all.iter().map(|(_, order, facts)| (*order, facts.names.functions.clone())).collect::<Vec<_>>()
        };
        assert_eq!(functions(), [], "it isn't there");
        for name in ["one", "three"] {
            std::fs::write(&path, format!("function {name}() {{}}")).unwrap();
            let there = vec![(3, std::iter::once(name.to_owned()).collect())];
            assert_eq!((functions(), functions()), (there.clone(), there));
        }
    }
}
