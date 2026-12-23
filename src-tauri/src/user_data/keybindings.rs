//! `%APPDATA%\Stroma\User\Keybindings.toml`: the user's keyboard shortcuts over Stroma's own (VS Code's keybindings.json).
//! Each `[[keybinding]]` names a key and the command it runs; a command with a `-` in front takes that key away from
//! the command (a default the user doesn't want). The commands and their default keys live in the interface (its
//! command table); the core keeps the file: [`load`] / [`reload`] read it, taking every entry that fits and naming the
//! rest, and [`edit`] takes entries out and adds new ones in place, so the user's own comments and lines stay. Hand
//! edits while Stroma runs are noticed through `settings::watch`, as Settings.toml's are.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{io, Error, Result};
use crate::files::{missing_ok, write_atomic};
use crate::user_data::settings::line_of;

/// One entry of Keybindings.toml.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keybinding {
    /// The key as VS Code writes it: modifiers and key in lower case joined by `+`, a chord's two presses by a space
    /// ("ctrl+shift+m", "ctrl+k ctrl+s").
    pub key: String,
    /// The command's id ("toggle-sidebar"), or `-` and the id: the key no longer runs it.
    pub command: String,
}

impl Keybinding {
    /// The same entry as the file may write it (case and spaces don't matter to the key).
    fn same(&self, other: &Self) -> bool {
        normal(&self.key) == normal(&other.key) && self.command.trim() == other.command.trim()
    }
}

/// A key in one form: lower case, single spaces between a chord's presses.
fn normal(key: &str) -> String {
    key.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>().join(" ")
}

/// The comment at the top of a new file.
const HEADER: &str = "\
Your keyboard shortcuts, over Stroma's own: the Keyboard Shortcuts page (Ctrl+K Ctrl+S) writes here,
and you can edit it by hand too (Stroma notices at once). Each [[keybinding]] gives a key and the
command it runs:

  [[keybinding]]
  key = \"ctrl+shift+m\"
  command = \"open-mod-list\"

Two keys pressed one after the other are written with a space (\"ctrl+k ctrl+s\"). A command with a
minus in front takes that key away from it: command = \"-toggle-sidebar\". The commands' ids are on
the Keyboard Shortcuts page (right-click a row, Copy Command ID).";

/// Reads Keybindings.toml: every entry with a key and a command, and a line for each that has neither or isn't
/// TOML at all (then none apply). A missing file means no entries.
pub fn load(path: &Path) -> (Vec<Keybinding>, Vec<String>) {
    read_over(path, &[], "Stroma's own shortcuts are used")
}

/// Reads Keybindings.toml again after it changed while Stroma runs: as [`load`], except that a file that can't be
/// read or isn't TOML (mid-edit, perhaps) leaves the shortcuts as they are (`current`).
pub fn reload(path: &Path, current: &[Keybinding]) -> (Vec<Keybinding>, Vec<String>) {
    read_over(path, current, "the shortcuts stay as they were")
}

fn read_over(path: &Path, unreadable: &[Keybinding], what_then: &str) -> (Vec<Keybinding>, Vec<String>) {
    let text = match missing_ok(std::fs::read_to_string(path)) {
        Ok(Some(text)) => text,
        Ok(None) => return (Vec::new(), Vec::new()),
        Err(e) => return (unreadable.to_vec(), vec![format!("Keybindings.toml can't be read ({e}): {what_then}.")]),
    };
    let file: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(e) => {
            let problem = format!(
                "Keybindings.toml has a mistake{} ({}): {what_then}, and Stroma won't change the file until it is fixed.",
                line_of(&text, e.span()),
                e.message()
            );
            return (unreadable.to_vec(), vec![problem]);
        }
    };
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    for (name, value) in file {
        let toml::Value::Array(items) = value else {
            problems.push(format!("Keybindings.toml: \"{name}\" isn't a list of [[keybinding]] entries: left out."));
            continue;
        };
        if name != "keybinding" {
            problems
                .push(format!("Keybindings.toml: [[{name}]] isn't known (shortcuts are [[keybinding]]): left out."));
            continue;
        }
        for (i, item) in items.into_iter().enumerate() {
            match item.try_into::<Keybinding>() {
                Ok(k) if !k.key.trim().is_empty() && !k.command.trim().is_empty() => entries.push(k),
                _ => problems.push(format!(
                    "Keybindings.toml: shortcut {} needs a key and a command (key = \"ctrl+m\", command = \"...\"): left out.",
                    i + 1
                )),
            }
        }
    }
    (entries, problems)
}

/// Takes `remove` out of Keybindings.toml (the first entry matching each) and adds `add` at the end, keeping the
/// rest of the file as it is. A missing file is written with its header. A file that isn't TOML is left alone:
/// [`Error::Broken`].
pub fn edit(path: &Path, remove: &[Keybinding], add: &[Keybinding]) -> Result<()> {
    let text = missing_ok(std::fs::read_to_string(path)).map_err(io("read", path))?;
    let mut doc: toml_edit::DocumentMut = match &text {
        Some(text) => text.parse().map_err(|e: toml_edit::TomlError| Error::Broken {
            path: path.to_owned(),
            message: [line_of(text, e.span()).trim(), e.message()].join(": ").trim_start_matches(": ").to_owned(),
        })?,
        None => toml_edit::DocumentMut::new(),
    };
    if !doc.contains_key("keybinding") {
        doc.insert("keybinding", toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    }
    let Some(list) = doc["keybinding"].as_array_of_tables_mut() else {
        return Err(Error::refused(
            "file",
            "Keybindings.toml",
            "its shortcuts aren't written as [[keybinding]] entries",
        ));
    };
    for gone in remove {
        let at = (0..list.len()).find(|&i| {
            let t = list.get(i);
            let field = |name: &str| t.and_then(|t| t.get(name)).and_then(toml_edit::Item::as_str).unwrap_or_default();
            gone.same(&Keybinding { key: field("key").to_owned(), command: field("command").to_owned() })
        });
        if let Some(at) = at {
            list.remove(at);
        }
    }
    let there = |list: &toml_edit::ArrayOfTables, entry: &Keybinding| {
        list.iter().any(|t| {
            let field = |name: &str| t.get(name).and_then(toml_edit::Item::as_str).unwrap_or_default();
            entry.same(&Keybinding { key: field("key").to_owned(), command: field("command").to_owned() })
        })
    };
    for new in add {
        if there(list, new) {
            continue; // (one of it is enough: a second would only show as a second row)
        }
        let mut table = toml_edit::Table::new();
        table.insert("key", toml_edit::value(normal(&new.key)));
        table.insert("command", toml_edit::value(new.command.trim()));
        list.push(table);
    }
    let mut out = doc.to_string();
    if text.is_none() {
        let mut header = String::new();
        for line in HEADER.lines() {
            header.push_str(if line.is_empty() { "#" } else { "# " });
            header.push_str(line);
            header.push('\n');
        }
        out = format!("{header}\n{}", out.trim_start());
    }
    write_atomic(path, out.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb(key: &str, command: &str) -> Keybinding {
        Keybinding { key: key.into(), command: command.into() }
    }

    #[test]
    fn edits_keep_the_users_lines_and_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Keybindings.toml");
        assert_eq!(load(&path), (Vec::new(), Vec::new()));

        edit(&path, &[], &[kb("Ctrl+Shift+M", "open-mod-list"), kb("ctrl+b", "-toggle-sidebar")]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Your keyboard shortcuts"));
        assert_eq!(load(&path).0, vec![kb("ctrl+shift+m", "open-mod-list"), kb("ctrl+b", "-toggle-sidebar")]);

        // (one that is there already isn't written again)
        edit(&path, &[], &[kb("CTRL+shift+m", "open-mod-list")]).unwrap();
        assert_eq!(load(&path).0.len(), 2);

        // (a comment of the user's stays through an edit)
        std::fs::write(
            &path,
            text.replace("[[keybinding]]\nkey = \"ctrl+b\"", "# mine\n[[keybinding]]\nkey = \"ctrl+b\""),
        )
        .unwrap();
        edit(&path, &[kb("CTRL+SHIFT+M", "open-mod-list")], &[kb("ctrl+k ctrl+m", "open-mod-list")]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# mine"));
        assert_eq!(load(&path).0, vec![kb("ctrl+b", "-toggle-sidebar"), kb("ctrl+k ctrl+m", "open-mod-list")]);
    }

    #[test]
    fn what_doesnt_fit_is_named_and_a_broken_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Keybindings.toml");
        std::fs::write(&path, "[[keybinding]]\nkey = \"f5\"\n\n[[keybinding]]\nkey = \"f6\"\ncommand = \"refresh\"\n")
            .unwrap();
        let (entries, problems) = load(&path);
        assert_eq!(entries, vec![kb("f6", "refresh")]);
        assert_eq!(problems.len(), 1);

        std::fs::write(&path, "[[keybinding]\n").unwrap();
        let (entries, problems) = reload(&path, &[kb("f6", "refresh")]);
        assert_eq!(entries, vec![kb("f6", "refresh")]);
        assert!(problems[0].contains("on line 1"));
        assert!(matches!(edit(&path, &[], &[kb("f7", "refresh")]), Err(Error::Broken { .. })));
    }
}
