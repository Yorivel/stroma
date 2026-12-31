//! The session log (docs/VFS.md milestones 4 and 5): what a program started through the VFS did with the game's
//! files, for the review after a session: which mods' files it opened (mods used, mods never touched, which side of a
//! conflict really loaded, what was read before a crash) and what it deleted.
//!
//! `StromaVFS.dll` appends a line as each thing happens and writes it to disk at once, so a crash keeps everything up
//! to that moment:
//!
//! ```text
//! began\t<program>     the file system is in that program: always the first line
//! <layer>\t<path>      a mod's file opened, the first time (layer: its position in the list given to
//!                      Index::compile)
//! deleted\t<path>      deleted (it is on the session's deleted list: hidden, nothing on disk changed)
//! restored\t<path>     made again after it was deleted (off the list)
//! asi\t<name>          an ASI mod loaded by the game's exe, or a mod's copy of a DLL it imports (ReShade's dxgi.dll)
//! asi-failed\t<name>   one Windows wouldn't load, or too late: the game's folder has a DLL of that name
//! loader\t<text>       the game plugin's loader: what it does
//! loader-failed\t<text> what it can't do, for the user to know
//! step\t<n>/<of>\t<text> the mods are being mounted: what is done now, after `n` of `of` steps (all done: no text)
//! part\t<n>/<of>\t<text> how far that step is, said by the one doing it (the plugin's loader)
//! mounted\t<text>      something of the mods is in the game, for the user ("482 packed files")
//! ```
//!
//! [`Mounting`] is the last three put together: what Stroma's window and its notice show while the game starts.
//!
//! `path` is the path in the game's folder, as the program spelt it. A last line cut short by a crash is left out on
//! reading.

use serde::Serialize;

/// Whether a mod's DLL is in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded {
    /// It is.
    Yes,
    /// Windows refused it, and why, in words (none: a log from before that was kept).
    No(String),
    /// The game had loaded another one of that name from its own folder already.
    Theirs,
}

/// One thing the log records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The file system is in a program (its file name).
    Began(String),
    /// A mod's file opened, the first time: the winning layer and the path.
    Opened {
        /// The winning layer.
        layer: usize,
        /// The path in the game's folder.
        path: String,
    },
    /// A path deleted.
    Deleted(String),
    /// A deleted path made again.
    Restored(String),
    /// An ASI mod or another DLL of a mod's loaded, or not.
    Asi {
        /// The file name.
        name: String,
        /// Whether it loaded.
        loaded: Loaded,
    },
    /// The game plugin's loader says what it does, or what it can't do.
    Loader {
        /// Whether it works.
        ok: bool,
        /// In words.
        text: String,
    },
    /// The mods are being mounted.
    Step {
        /// How far the current step is, not all of them ([`part`]).
        part: bool,
        /// How many are done, and of how many.
        done: [u32; 2],
        /// What is done now.
        doing: String,
    },
    /// Something of the mods is in the game.
    Mounted(String),
}

/// Appends `line` to the log at `path` so that those watching it (Stroma's window, its notice) are told at once:
/// Windows tells of a write when the file is closed, so a handle kept open would keep it from them.
pub fn tell(path: &std::path::Path, line: &str) {
    use std::io::Write as _;
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Whether the mods came into a program, by its log's text: not known yet (None), or it said that they stay out.
pub fn arrived(text: &str) -> Option<bool> {
    let events = read(text);
    if events.iter().any(|e| matches!(e, Event::Began(_))) {
        return Some(true);
    }
    events.iter().any(|e| matches!(e, Event::Loader { ok: false, .. })).then_some(false)
}

/// The log's line for the file system being in `program`.
pub fn began(program: &str) -> String {
    format!("began\t{program}\n")
}

/// The log's line for a mod's file at `path`, opened from `layer` (with its line end).
pub fn opened(layer: u32, path: &str) -> String {
    format!("{layer}\t{path}\n")
}

/// The log's line for `path` deleted.
pub fn deleted(path: &str) -> String {
    format!("deleted\t{path}\n")
}

/// The log's line for `path` made again after it was deleted.
pub fn restored(path: &str) -> String {
    format!("restored\t{path}\n")
}

/// The log's line for whether the ASI mod `name` is `loaded`.
pub fn asi(name: &str, loaded: &Loaded) -> String {
    match loaded {
        Loaded::Yes => format!("asi\t{name}\n"),
        // (Windows ends its messages with a line break)
        Loaded::No(why) => format!("asi-failed\t{name}\t{}\n", why.split_whitespace().collect::<Vec<_>>().join(" ")),
        Loaded::Theirs => format!("asi-theirs\t{name}\n"),
    }
}

impl Loaded {
    /// What the user is told of the DLL `name` that isn't in the game; None: it is.
    pub fn trouble(&self, name: &str) -> Option<String> {
        match self {
            Self::Yes => None,
            Self::No(why) if why.is_empty() => Some(format!("{name} didn't load")),
            Self::No(why) => Some(format!("{name} didn't load: {}", why.trim_end_matches('.'))),
            // (short enough for the notice over the game)
            Self::Theirs => Some(format!("{name} in the game's folder is used, not the mod's")),
        }
    }
}

/// The log's line for what the game plugin's loader says (not `ok`: what it can't do).
pub fn loader(ok: bool, text: &str) -> String {
    format!("{}\t{text}\n", if ok { "loader" } else { "loader-failed" })
}

/// The log's line for the mods being mounted: `doing` this now, after `done` of `of` steps. All of them done: the mods
/// are in, whatever `doing` says.
pub fn step(done: usize, of: usize, doing: &str) -> String {
    format!("step\t{done}/{of}\t{doing}\n")
}

/// The log's line for how far the current [`step`] is: what a plugin's loader that takes a while says.
pub fn part(done: usize, of: usize, doing: &str) -> String {
    format!("part\t{done}/{of}\t{doing}\n")
}

/// The log's line for something of the mods that is in the game now, in words for the user.
pub fn mounted(what: &str) -> String {
    format!("mounted\t{what}\n")
}

/// How far the mods are in a game that is starting, from its session log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mounting {
    /// Per mille.
    pub mille: u32,
    /// What is done now ("Loading x.asi").
    pub doing: String,
    /// Every step is done: nothing more will change but what the game opens.
    pub over: bool,
    /// What is in the game, in words for the user.
    pub mounted: Vec<String>,
    /// What isn't, in words for the user.
    pub failed: Vec<String>,
}

impl Mounting {
    /// What the log `text` says; None when its mounting hasn't begun.
    pub fn read(text: &str) -> Option<Self> {
        let mut mounting = None;
        let (mut steps, mut asi_mods) = ([0, 0], 0);
        let mille = |[done, of]: [u32; 2], all: u32| (all * done.min(of)).checked_div(of).unwrap_or(0);
        for event in read(text) {
            let m: &mut Self = match event {
                Event::Began(_)
                | Event::Opened { .. }
                | Event::Deleted(_)
                | Event::Restored(_)
                | Event::Loader { ok: true, .. } => continue,
                _ => mounting.get_or_insert_default(),
            };
            match event {
                Event::Step { part: false, done, doing } => {
                    steps = done;
                    m.over = done[0] >= done[1];
                    m.mille = if m.over { 1000 } else { mille(done, 1000) };
                    m.doing = doing;
                }
                Event::Step { part: true, done, doing } => {
                    m.mille = mille(steps, 1000) + mille(done, 1000 / steps[1].max(1));
                    m.doing = doing;
                }
                Event::Mounted(what) => m.mounted.push(what),
                Event::Asi { name, loaded } => match loaded.trouble(&name) {
                    Some(trouble) => m.failed.push(trouble),
                    None => asi_mods += 1,
                },
                Event::Loader { text, .. } => {
                    let mut letters = text.chars();
                    let first = letters.next().into_iter().flat_map(char::to_uppercase);
                    m.failed.push(first.chain(letters).collect());
                }
                _ => {}
            }
        }
        if let (Some(m), 1..) = (&mut mounting, asi_mods) {
            m.mounted.push(format!("{asi_mods} {}", if asi_mods == 1 { "plugin" } else { "plugins" }));
        }
        mounting
    }
}

/// The events in a log's text, in the order they happened.
pub fn read(text: &str) -> Vec<Event> {
    text.split_inclusive('\n')
        .filter_map(|line| {
            let (kind, path) = line.strip_suffix('\n')?.split_once('\t')?;
            let path = path.trim_end_matches('\r').to_owned();
            Some(match kind {
                "began" => Event::Began(path),
                "deleted" => Event::Deleted(path),
                "restored" => Event::Restored(path),
                "asi" => Event::Asi { name: path, loaded: Loaded::Yes },
                "asi-failed" => {
                    let (name, why) = path.split_once('\t').unwrap_or((&path, ""));
                    Event::Asi { name: name.to_owned(), loaded: Loaded::No(why.to_owned()) }
                }
                "asi-theirs" => Event::Asi { name: path, loaded: Loaded::Theirs },
                "loader" => Event::Loader { ok: true, text: path },
                "loader-failed" => Event::Loader { ok: false, text: path },
                "mounted" => Event::Mounted(path),
                "step" | "part" => {
                    let (done, doing) = path.split_once('\t')?;
                    let (done, of) = done.split_once('/')?;
                    let done = [done.parse().ok()?, of.parse().ok()?];
                    Event::Step { part: kind == "part", done, doing: doing.to_owned() }
                }
                layer => Event::Opened { layer: layer.parse().ok()?, path },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mods_came_in_once_a_program_says_so() {
        let gave_up = loader(false, "no list") + &step(0, 0, "");
        assert_eq!([arrived(""), arrived(&step(0, 0, ""))], [None, None]);
        assert_eq!(arrived(&gave_up), Some(false));
        assert_eq!(arrived(&(gave_up + &began("Alba.exe"))), Some(true)); // (its launcher only stayed without)
        assert_eq!(arrived(&(began("Alba.exe") + &loader(false, "one of them"))), Some(true));
    }

    #[test]
    fn a_log_reads_back_without_a_line_cut_short() {
        let text = [
            began("Alba.exe"),
            opened(0, "data\\a.txt"),
            deleted("Bin64\\x.asi"),
            restored("bin64\\X.asi"),
            asi("X.asi", &Loaded::Yes),
            asi("Y.asi", &Loaded::No("It isn't\ta program.\r\n".into())),
            asi("dsound.dll", &Loaded::Theirs),
            "asi-failed\tOld.asi\n".into(),
            loader(false, "the game changed"),
            "3\tdata\\cu".into(),
        ]
        .concat();
        assert_eq!(
            read(&text),
            [
                Event::Began("Alba.exe".into()),
                Event::Opened { layer: 0, path: "data\\a.txt".into() },
                Event::Deleted("Bin64\\x.asi".into()),
                Event::Restored("bin64\\X.asi".into()),
                Event::Asi { name: "X.asi".into(), loaded: Loaded::Yes },
                Event::Asi { name: "Y.asi".into(), loaded: Loaded::No("It isn't a program.".into()) },
                Event::Asi { name: "dsound.dll".into(), loaded: Loaded::Theirs },
                Event::Asi { name: "Old.asi".into(), loaded: Loaded::No(String::new()) },
                Event::Loader { ok: false, text: "the game changed".into() },
            ]
        );
        assert_eq!(read(""), []);
    }

    #[test]
    fn mounting_is_followed_through_the_log() {
        let mut log = began("Alba.exe") + &opened(0, "a.txt");
        let mut now = |line: String| {
            log.push_str(&line);
            Mounting::read(&log)
        };
        assert_eq!(now(String::new()), None);
        let m = now(step(0, 4, "Starting the loader")).expect("(begun)");
        assert_eq!((m.mille, m.doing.as_str(), m.over), (0, "Starting the loader", false));
        let m = now(part(1, 2, "Finding the game's lookups")).expect("(begun)");
        assert_eq!((m.mille, m.doing.as_str()), (125, "Finding the game's lookups"), "half of a quarter");
        now(mounted("3 packed files"));
        now(step(1, 4, "Loading A.asi") + &asi("A.asi", &Loaded::Yes));
        let m =
            now(step(2, 4, "Loading B.asi") + &asi("B.asi", &Loaded::No("It is damaged.".into()))).expect("(begun)");
        assert_eq!((m.mille, m.over), (500, false));
        now(step(3, 4, "Loading C.dll") + &asi("C.dll", &Loaded::Theirs));
        let m = now(step(4, 4, "")).expect("(begun)");
        assert_eq!((m.mille, m.over), (1000, true));
        assert_eq!(
            (m.mounted, m.failed),
            (
                vec!["3 packed files".into(), "1 plugin".into()],
                vec![
                    "B.asi didn't load: It is damaged".into(),
                    "C.dll in the game's folder is used, not the mod's".into()
                ]
            )
        );
        assert!(Mounting::read(&step(0, 0, "")).expect("(begun)").over, "nothing to mount");
    }
}
