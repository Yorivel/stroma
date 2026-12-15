//! The session log (docs/VFS.md milestones 4 and 5): what a program started through the VFS did with the game's
//! files, for the review after a session: which mods' files it opened (mods used, mods never touched, which side of a
//! conflict really loaded, what was read before a crash) and what it deleted.
//!
//! `StromaVFS.dll` appends a line as each thing happens and writes it to disk at once, so a crash keeps everything up
//! to that moment:
//!
//! ```text
//! <layer>\t<path>      a mod's file opened, the first time (layer: its position in the list given to
//!                      Index::compile)
//! deleted\t<path>      deleted (it is on the session's deleted list: hidden, nothing on disk changed)
//! restored\t<path>     made again after it was deleted (off the list)
//! asi\t<name>          an ASI mod loaded by the game's exe
//! asi-failed\t<name>   an ASI mod Windows wouldn't load
//! loader\t<text>       the game plugin's loader: what it does
//! loader-failed\t<text> what it can't do, for the user to know
//! ```
//!
//! `path` is the path in the game's folder, as the program spelt it. A last line cut short by a crash is left out on
//! reading.

/// One thing the log records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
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
    /// An ASI mod loaded (its file name), or not when Windows refused it.
    Asi {
        /// The file name.
        name: String,
        /// Whether it loaded.
        loaded: bool,
    },
    /// The game plugin's loader says what it does, or what it can't do.
    Loader {
        /// Whether it works.
        ok: bool,
        /// In words.
        text: String,
    },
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

/// The log's line for the ASI mod `name` loaded (or refused: not `loaded`).
pub fn asi(name: &str, loaded: bool) -> String {
    format!("{}\t{name}\n", if loaded { "asi" } else { "asi-failed" })
}

/// The log's line for what the game plugin's loader says (not `ok`: what it can't do).
pub fn loader(ok: bool, text: &str) -> String {
    format!("{}\t{text}\n", if ok { "loader" } else { "loader-failed" })
}

/// The events in a log's text, in the order they happened.
pub fn read(text: &str) -> Vec<Event> {
    text.split_inclusive('\n')
        .filter_map(|line| {
            let (kind, path) = line.strip_suffix('\n')?.split_once('\t')?;
            let path = path.trim_end_matches('\r').to_owned();
            Some(match kind {
                "deleted" => Event::Deleted(path),
                "restored" => Event::Restored(path),
                "asi" => Event::Asi { name: path, loaded: true },
                "asi-failed" => Event::Asi { name: path, loaded: false },
                "loader" => Event::Loader { ok: true, text: path },
                "loader-failed" => Event::Loader { ok: false, text: path },
                layer => Event::Opened { layer: layer.parse().ok()?, path },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_reads_back_without_a_line_cut_short() {
        let text = [
            opened(0, "data\\a.txt"),
            deleted("Bin64\\x.asi"),
            restored("bin64\\X.asi"),
            asi("X.asi", true),
            loader(false, "the game changed"),
            "3\tdata\\cu".into(),
        ]
        .concat();
        assert_eq!(
            read(&text),
            [
                Event::Opened { layer: 0, path: "data\\a.txt".into() },
                Event::Deleted("Bin64\\x.asi".into()),
                Event::Restored("bin64\\X.asi".into()),
                Event::Asi { name: "X.asi".into(), loaded: true },
                Event::Loader { ok: false, text: "the game changed".into() },
            ]
        );
        assert_eq!(read(""), []);
    }
}
