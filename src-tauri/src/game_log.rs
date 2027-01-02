//! A game's log in the Output view: what its last run with mods did (the session log, `stroma_vfs::access`), or a
//! tool's that saw them, in words and with the mods' names.
//!
//! The session log has no times and names a file's layer by its number only: whose file it was is in the index the run
//! played. Stroma leaves that alone while the game runs, so an index written after the log's last line isn't it.

use std::io::{ErrorKind, Read as _, Seek as _, SeekFrom};
use std::path::Path;

use serde::Serialize;
use stroma_vfs::access::{self, Event};
use stroma_vfs::stored::Stored;

use crate::error::{io, Result};
use crate::folder_dll::{LAUNCH_INDEX, LOG};
use crate::library::GameSetup;
use crate::logging::KEEP_LINES;
use crate::session::{INDEX, OUTPUT};

/// One line of a game's log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// As in Stroma's own log (`logging::LogLine`).
    pub level: &'static str,
    /// What happened.
    pub message: String,
}

/// What a game's log says from a place in it on.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Part {
    /// Its lines, the last [`KEEP_LINES`] of them.
    pub lines: Vec<Line>,
    /// Where the next read goes on (a line still being written is left for it).
    pub end: u64,
    /// The log is another run's than the one read before: these lines are from its start.
    pub afresh: bool,
}

/// Whether the game has a log to show.
pub fn exists(setup: &GameSetup) -> bool {
    setup.generated_dir().join(LOG).is_file()
}

/// The game's log from byte `from` on; nothing while there is none.
///
/// # Errors
/// It can't be read.
pub fn read(setup: &GameSetup, from: u64) -> Result<Part> {
    let path = setup.generated_dir().join(LOG);
    let mut file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Part { afresh: from > 0, ..Part::default() }),
        Err(e) => return Err(io("read", &path)(e)),
    };
    let length = file.metadata().map_err(io("read", &path))?.len();
    let afresh = length < from;
    let from = if afresh { 0 } else { from };
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(from)).map_err(io("read", &path))?;
    file.read_to_end(&mut bytes).map_err(io("read", &path))?;
    bytes.truncate(bytes.iter().rposition(|b| *b == b'\n').map_or(0, |at| at + 1));
    let mut events = access::read(&String::from_utf8_lossy(&bytes));
    let events = events.split_off(events.len().saturating_sub(KEEP_LINES));
    let opened = events.iter().any(|e| matches!(e, Event::Opened { .. }));
    let indexes = if opened { indexes(setup, &path) } else { Vec::new() };
    let from_whom = |layer: usize, path: &str| from_whom(setup, &indexes, layer, path);
    let lines = events.into_iter().map(|event| line(event, from_whom)).collect();
    Ok(Part { lines, end: from + bytes.len() as u64, afresh })
}

/// The indexes the run of the `log` may have played: the default profile's and the launched one's, where no newer than
/// it.
fn indexes(setup: &GameSetup, log: &Path) -> Vec<Vec<u8>> {
    let written = |path: &Path| path.metadata().and_then(|m| m.modified()).ok();
    let Some(last) = written(log) else { return Vec::new() };
    let paths = [INDEX, LAUNCH_INDEX].map(|name| setup.generated_dir().join(name));
    let played = paths.iter().filter(|path| written(path).is_some_and(|at| at <= last));
    played.filter_map(|path| std::fs::read(path).ok()).collect()
}

/// Whose file `path` of `layer` was; None when the `indexes` don't know, or don't agree.
fn from_whom(setup: &GameSetup, indexes: &[Vec<u8>], layer: usize, path: &str) -> Option<String> {
    let outputs = setup.output_dirs();
    let hits = indexes.iter().filter_map(|bytes| Stored::new(bytes).ok()?.file(path));
    let mut names = hits.filter(|hit| hit.layer as usize == layer).map(|hit| {
        let source = String::from_utf16_lossy(&hit.source);
        let source = Path::new(&source);
        if outputs.iter().any(|output| source.starts_with(output)) {
            return Some(OUTPUT.to_owned());
        }
        let mod_folder = source.strip_prefix(setup.mods_dir()).ok()?.components().next()?;
        Some(mod_folder.as_os_str().to_string_lossy().into_owned())
    });
    let first = names.next()??;
    names.all(|name| name.as_ref() == Some(&first)).then_some(first)
}

/// `event` in words.
fn line(event: Event, from_whom: impl Fn(usize, &str) -> Option<String>) -> Line {
    let (level, message) = match event {
        Event::Began(program) => ("info", format!("{program} started with the mods")),
        Event::Opened { layer, path } => match from_whom(layer, &path) {
            Some(name) => ("info", format!("Opened {path} from {name}")),
            None => ("info", format!("Opened {path}")),
        },
        Event::Deleted(path) => ("info", format!("Deleted {path}")),
        Event::Restored(path) => ("info", format!("Made {path} again")),
        Event::Asi { name, loaded } => match loaded.trouble(&name) {
            // (the game runs with another one, not without)
            Some(trouble) => (if loaded == access::Loaded::Theirs { "warning" } else { "error" }, trouble),
            None => ("info", format!("Loaded {name}")),
        },
        Event::Loader { ok: true, text } => ("info", format!("The loader {text}")),
        Event::Loader { ok: false, text } => ("error", format!("The loader: {text}")),
        Event::Step { part: false, done: [done, of], .. } if done >= of => ("info", "Nothing more to mount".to_owned()),
        // (how far one step is comes many times over: for those who look closer)
        Event::Step { part, done: [done, of], doing } => {
            let doing = if doing.is_empty() { "Mounting the mods" } else { &doing };
            (if part { "debug" } else { "info" }, format!("{doing} ({done} of {of} done)"))
        }
        Event::Mounted(what) => ("info", format!("In the game: {what}")),
    };
    Line { level, message }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_vfs::{Index, Layer};

    fn messages(part: &Part) -> Vec<&str> {
        part.lines.iter().map(|l| l.message.as_str()).collect()
    }

    #[test]
    fn a_run_is_told_in_words_with_the_mods_names_and_read_on_from_where_it_was() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let setup = GameSetup::at(tmp.path().join("Alba"));
        crate::testing::touch(&setup.mods_dir(), &["Gamma\\data\\a.txt"]);
        let game = tmp.path().join("Game");
        std::fs::create_dir_all(&game).expect("(made)");
        std::fs::create_dir_all(setup.generated_dir()).expect("(made)");
        assert_eq!(read(&setup, 0).expect("read"), Part::default());
        assert!(!exists(&setup));

        let dir = setup.mods_dir().join("Gamma");
        let layer = Layer { name: "Gamma".into(), dir, target: String::new(), skip: Vec::new() };
        let index = Index::compile(&game, &[layer]).expect("compiled").to_bytes();
        std::fs::write(setup.generated_dir().join(LAUNCH_INDEX), &index).expect("written");
        let log = setup.generated_dir().join(LOG);
        let cut_short = "0\tdata\\b";
        let first = access::step(0, 1, "Loading X.asi")
            + &access::asi("X.asi", &access::Loaded::No(String::new()))
            + &access::step(1, 1, "");
        access::tell(
            &log,
            &(first + &access::opened(0, "data\\A.txt") + &access::opened(3, "data\\a.txt") + cut_short),
        );
        let part = read(&setup, 0).expect("read");
        assert_eq!(
            messages(&part),
            [
                "Loading X.asi (0 of 1 done)",
                "X.asi didn't load",
                "Nothing more to mount",
                "Opened data\\A.txt from Gamma",
                "Opened data\\a.txt", // (another layer than the index has: not the run's)
            ]
        );
        assert_eq!(part.lines[1].level, "error");

        access::tell(&log, ".txt\n");
        let next = read(&setup, part.end).expect("read");
        assert_eq!((messages(&next), next.afresh), (vec!["Opened data\\b.txt"], false));

        std::fs::write(&log, access::mounted("3 packed files")).expect("written");
        let other = read(&setup, next.end).expect("read");
        assert_eq!((messages(&other), other.afresh), (vec!["In the game: 3 packed files"], true));
    }

    #[test]
    fn an_index_made_after_the_run_names_nobody() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let setup = GameSetup::at(tmp.path());
        std::fs::create_dir_all(setup.generated_dir()).expect("(made)");
        let log = setup.generated_dir().join(LOG);
        access::tell(&log, &access::opened(0, "a.txt"));
        let index = setup.generated_dir().join(INDEX);
        std::fs::write(&index, "x").expect("written");
        let at = |path: &Path, seconds: u64| {
            let file = std::fs::File::options().write(true).open(path).expect("open");
            file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds)).expect("set");
        };
        at(&log, 100);
        at(&index, 101);
        assert_eq!(indexes(&setup, &log).len(), 0);
        at(&index, 99);
        assert_eq!(indexes(&setup, &log).len(), 1);
    }
}
