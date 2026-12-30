//! `%APPDATA%\Stroma\User\Themes\<name>.toml`: the user's own themes (#141), one file each, made by hand or passed on by
//! somebody. Which colours there are, and what they become, is the interface's (`themes.ts`): the core reads the files, and
//! changes single lines in them, so that comments and what Stroma doesn't know stay.
//! The settings say which one shows (`own-theme`), and the built-in one it is based on, which shows when the file is gone.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{io, Error, Result};
use crate::files::{self, missing_ok, name_key, write_atomic, FolderName};
use crate::user_data::settings::line_of;

/// One of them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThemeFile {
    /// The file's name without `.toml`, which is its id.
    pub id: String,
    /// What is in it; none: it can't be read.
    pub content: Option<toml::Table>,
    /// Why it can't.
    pub problem: Option<String>,
}

/// One line of a theme: where it is (`["side-bars", "values", "fg-icon"]`), and what it says; none: it goes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Line {
    path: Vec<String>,
    to: Option<String>,
}

const HEADER: &str = "\
# A theme for Stroma. It lies over the built-in theme that based-on names (dark-plus, light-plus, dark-hc or light-hc)
# and holds only what differs from that. Stroma's Theme Designer writes here, and you can edit it by hand too: it shows
# as soon as it is saved. Pass the file on to share the theme.
#
# Each part of the window has a few main colors, and the others follow them. One that shouldn't gets a line of its own:
#
#   [side-bars]
#   background = \"#1a2230\"
#
#   [side-bars.values]
#   fg-icon = \"#e0a868\"

name = \"\"
based-on = \"\"
";

/// Every theme in the folder `dir`, by name.
pub fn all(dir: &Path) -> Result<Vec<ThemeFile>> {
    let Some(entries) = missing_ok(std::fs::read_dir(dir)).map_err(io("read", dir))? else { return Ok(Vec::new()) };
    let mut themes = Vec::new();
    for entry in entries {
        let path = entry.map_err(io("read", dir))?.path();
        let is_theme = path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("toml")) && path.is_file();
        if let Some(id) = path.file_stem().filter(|_| is_theme) {
            themes.push(read(&path, id.to_string_lossy().into_owned()));
        }
    }
    themes.sort_by_key(|theme| name_key(&theme.id));
    Ok(themes)
}

fn read(path: &Path, id: String) -> ThemeFile {
    // (an editor may put a mark at the start, which TOML doesn't know)
    let text = std::fs::read_to_string(path).map(|text| text.trim_start_matches('\u{feff}').to_owned());
    let content = text.map_err(|e| format!("it can't be read: {e}")).and_then(|text| {
        text.parse::<toml::Table>()
            .map_err(|e| format!("it has a mistake{}: {}", line_of(&text, e.span()), e.message()))
    });
    match content {
        Ok(content) => ThemeFile { id, content: Some(content), problem: None },
        Err(problem) => ThemeFile { id, content: None, problem: Some(problem) },
    }
}

/// The file of the theme `id` in `dir`.
fn file_of(dir: &Path, id: &str) -> Result<PathBuf> {
    // (it comes from the interface: a plain name, and nothing that leads out of the folder)
    Ok(dir.join(format!("{}.toml", FolderName::new(id)?)))
}

/// Makes the theme `name` in `dir`: a copy of the one `from`, or an empty one based on `based_on`. Its id.
pub fn make(dir: &Path, name: &str, based_on: &str, from: Option<&str>) -> Result<String> {
    let name = files::label(name)?;
    let text = match from {
        Some(from) => {
            let path = file_of(dir, from)?;
            std::fs::read_to_string(&path).map_err(io("read", &path))?
        }
        None => HEADER.to_owned(),
    };
    let wanted = files::to_folder_name(&name, "Theme");
    let is_free = |id: &String| !dir.join(format!("{id}.toml")).exists();
    let mut ids = std::iter::once(wanted.to_string()).chain((2..).map(|n| format!("{wanted} {n}")));
    let id = ids.find(is_free).unwrap_or_default();
    let path = file_of(dir, &id)?;
    let line = |key: &str, to: &str| Line { path: vec![key.to_owned()], to: Some(to.to_owned()) };
    let mut lines = vec![line("name", &name)];
    if from.is_none() {
        lines.push(line("based-on", based_on));
    }
    write_atomic(&path, changed(&path, &text, &lines)?.as_bytes())?;
    Ok(id)
}

/// Changes `lines` of the theme `id` and leaves the rest as it is.
///
/// # Errors
///
/// [`Error::Broken`]: it was edited by hand and has a mistake now; nothing is written over that.
pub fn change(dir: &Path, id: &str, lines: &[Line]) -> Result<()> {
    let path = file_of(dir, id)?;
    let text = std::fs::read_to_string(&path).map_err(io("read", &path))?;
    let now = changed(&path, &text, lines)?;
    if now == text {
        return Ok(());
    }
    write_atomic(&path, now.as_bytes())
}

/// Moves the theme `id` to the Recycle Bin.
pub fn delete(dir: &Path, id: &str) -> Result<()> {
    files::recycle(&file_of(dir, id)?)
}

fn changed(path: &Path, text: &str, lines: &[Line]) -> Result<String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Error::Broken {
        path: path.to_owned(),
        message: format!("{}: {}", line_of(text, e.span()).trim(), e.message()).trim_start_matches(": ").to_owned(),
    })?;
    for Line { path, to } in lines {
        set(doc.as_table_mut(), path, to.as_deref());
    }
    Ok(doc.to_string())
}

/// Sets the value at `path` in `table`, or takes it out; a table that is empty then goes too.
fn set(table: &mut dyn toml_edit::TableLike, path: &[String], to: Option<&str>) {
    let Some((first, rest)) = path.split_first() else { return };
    if rest.is_empty() {
        match (table.get_mut(first).and_then(toml_edit::Item::as_value_mut), to) {
            (Some(value), Some(to)) => {
                // (a comment behind it stays)
                let around = value.decor().clone();
                *value = to.into();
                *value.decor_mut() = around;
            }
            (None, Some(to)) => drop(table.insert(first, toml_edit::value(to))),
            (_, None) => drop(table.remove(first)),
        }
        return;
    }
    if table.get(first).is_none_or(|item| !item.is_table_like()) {
        if to.is_none() {
            return;
        }
        let mut inner = toml_edit::Table::new();
        // (a part with only single values needs no line of its own)
        inner.set_implicit(rest.len() > 1);
        table.insert(first, toml_edit::Item::Table(inner));
    }
    if let Some(inner) = table.get_mut(first).and_then(toml_edit::Item::as_table_like_mut) {
        set(inner, rest, to);
        if inner.is_empty() {
            table.remove(first);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_is_a_theme_and_a_broken_one_says_why() {
        let dir = tempfile::tempdir().expect("made");
        assert_eq!(all(&dir.path().join("none")).expect("made"), []);
        crate::testing::files(
            dir.path(),
            &[
                ("night.toml", "\u{feff}name = \"Night\"\n[tabs]\ntext = \"#ffffff\"\n"),
                ("Broken.TOML", "name = \"x\"\n[tabs\n"),
                ("notes.txt", "not one"),
                ("folder.toml/x.txt", "not one either"),
            ],
        );
        let themes = all(dir.path()).expect("made");
        assert_eq!(themes.iter().map(|theme| theme.id.as_str()).collect::<Vec<_>>(), ["Broken", "night"]);
        assert!(themes[0].content.is_none() && themes[0].problem.as_ref().is_some_and(|why| why.contains("on line 2")));
        let night = themes[1].content.as_ref().expect("made");
        assert_eq!(night["tabs"]["text"].as_str(), Some("#ffffff"));
    }

    fn line(path: &str, to: Option<&str>) -> Line {
        Line { path: path.split('.').map(str::to_owned).collect(), to: to.map(str::to_owned) }
    }

    #[test]
    fn a_change_leaves_the_rest_of_the_file_as_it_is() {
        let dir = tempfile::tempdir().expect("made");
        let text = "# mine\nname = \"Night\"\n\n[tabs] # the row\ntext = \"#ffffff\" # white\nglow = 1\n";
        crate::testing::files(dir.path(), &[("night.toml", text)]);
        let read = || std::fs::read_to_string(dir.path().join("night.toml")).expect("made");
        change(dir.path(), "night", &[line("tabs.text", Some("#000000")), line("menus.values.fg", Some("#111111"))])
            .expect("made");
        let now = read();
        assert!(now.starts_with(&text.replace("\"#ffffff\"", "\"#000000\"")), "{now}");
        assert!(now.contains("[menus.values]\nfg = \"#111111\"") && !now.contains("[menus]"), "{now}");
        change(dir.path(), "night", &[line("tabs.text", Some("#ffffff")), line("menus.values.fg", None)])
            .expect("made");
        assert_eq!(read(), text);
        change(dir.path(), "night", &[line("pages.values.fg", None), line("nothing", None)]).expect("made");
        assert_eq!(read(), text);
    }

    #[test]
    fn a_broken_file_is_not_written_over_and_no_id_leads_out() {
        let dir = tempfile::tempdir().expect("made");
        crate::testing::files(dir.path(), &[("night.toml", "name = ")]);
        assert!(matches!(change(dir.path(), "night", &[line("name", Some("x"))]), Err(Error::Broken { .. })));
        for id in ["..\\Settings", "../Settings", "C:\\x", "", ".."] {
            assert!(change(dir.path(), id, &[]).is_err(), "{id}");
            assert!(delete(dir.path(), id).is_err(), "{id}");
        }
    }

    #[test]
    fn a_new_one_and_a_copy_get_names_of_their_own() {
        let dir = tempfile::tempdir().expect("made");
        assert_eq!(make(dir.path(), "Night: Road", "light-plus", None).expect("made"), "Night - Road");
        assert_eq!(make(dir.path(), "Night: Road", "dark-hc", None).expect("made"), "Night - Road 2");
        let text = std::fs::read_to_string(dir.path().join("Night - Road.toml")).expect("made");
        assert!(text.starts_with("# A theme for Stroma."), "{text}");
        assert!(text.ends_with("\n\nname = \"Night: Road\"\nbased-on = \"light-plus\"\n"), "{text}");
        change(dir.path(), "Night - Road", &[line("tabs.text", Some("#ffffff"))]).expect("made");
        assert_eq!(make(dir.path(), "Copy", "ignored", Some("Night - Road")).expect("made"), "Copy");
        assert!(make(dir.path(), "  ", "dark-plus", None).is_err());
        let all = all(dir.path()).expect("made");
        let copy = all.iter().find(|theme| theme.id == "Copy").and_then(|theme| theme.content.as_ref()).expect("made");
        assert_eq!((copy["name"].as_str(), copy["based-on"].as_str()), (Some("Copy"), Some("light-plus")));
        assert_eq!(copy["tabs"]["text"].as_str(), Some("#ffffff"));
    }
}
