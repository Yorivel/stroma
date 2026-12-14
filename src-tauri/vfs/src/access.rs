//! The access log (docs/VFS.md milestone 4): which mods' files a program started through the VFS opened, for the
//! review after a session (mods used, mods never touched, which side of a conflict really loaded, what was read
//! before a crash).
//!
//! `StromaVFS.dll` appends one line the first time a path a mod provides is opened, and writes it to disk at once, so
//! a crash keeps everything up to that moment:
//!
//! ```text
//! <layer>\t<path>
//! ```
//!
//! `layer` is the winning layer's position in the list given to [`crate::Index::compile`]; `path` is the path in the
//! game's folder as the program spelt it the first time. A last line cut short by a crash is left out on reading.

/// A path a mod provides, opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// The layer whose file was opened.
    pub layer: usize,
    /// The path in the game's folder.
    pub path: String,
}

/// The log's line for `path`, served from `layer` (with its line end).
pub fn line(layer: u32, path: &str) -> String {
    format!("{layer}\t{path}\n")
}

/// The accesses in a log's text, in the order they happened.
pub fn read(text: &str) -> Vec<Access> {
    text.split_inclusive('\n')
        .filter_map(|line| {
            let (layer, path) = line.strip_suffix('\n')?.split_once('\t')?;
            Some(Access { layer: layer.parse().ok()?, path: path.trim_end_matches('\r').to_owned() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_reads_back_without_a_line_cut_short() {
        let text = [line(0, "data\\a.txt"), line(12, "Bin64\\x.asi"), "3\tdata\\cu".to_owned()].concat();
        assert_eq!(
            read(&text),
            [Access { layer: 0, path: "data\\a.txt".into() }, Access { layer: 12, path: "Bin64\\x.asi".into() }]
        );
        assert_eq!(read(""), []);
    }
}
