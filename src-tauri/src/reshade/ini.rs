//! `ReShade`'s `.ini` files: `ReShade.ini`, its presets, and the lists its setup reads. Changed in place, every other line
//! stays as it is. Keys above the first section are under the section "" (a preset's are there).

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::{io, Error, Result};

/// An `.ini`, line by line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    lines: Vec<String>,
}

/// What a line of an `.ini` is.
enum Line<'a> {
    Section(&'a str),
    Key(&'a str, &'a str),
    Other,
}

fn line(text: &str) -> Line<'_> {
    let text = text.trim();
    if text.is_empty() || text.starts_with([';', '/', '#']) {
        return Line::Other;
    }
    if let Some(name) = text.strip_prefix('[') {
        return Line::Section(name.split(']').next().unwrap_or(name).trim());
    }
    text.split_once('=').map_or(Line::Other, |(key, value)| Line::Key(key.trim(), value.trim()))
}

impl Ini {
    /// The `.ini` with this text.
    pub fn parse(text: &str) -> Self {
        Self { lines: text.trim_start_matches('\u{feff}').lines().map(str::to_owned).collect() }
    }

    /// The one at `path`.
    ///
    /// # Errors
    /// It can't be read, or isn't text in the encoding `ReShade` writes (changing it would spoil it).
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(io("read", path))?;
        let text = String::from_utf8(bytes).map_err(|_| {
            Error::refused("File", crate::error::shown(path), "it isn't text in UTF-8, as ReShade writes it")
        })?;
        Ok(Self::parse(&text))
    }

    /// Writes it to `path`, whole or not at all.
    pub fn write(&self, path: &Path) -> Result<()> {
        crate::files::write_atomic(path, self.text().as_bytes())
    }

    /// Its text.
    pub fn text(&self) -> String {
        self.lines.iter().flat_map(|line| [line.as_str(), "\n"]).collect()
    }

    /// The value of `key` in `section`, as it is written.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let mut at = "";
        self.lines.iter().find_map(|text| match line(text) {
            Line::Section(name) => {
                at = name;
                None
            }
            Line::Key(its, value) if at == section && its == key => Some(value),
            _ => None,
        })
    }

    /// The values of `key` in `section`: `ReShade` puts a comma between them, and writes one inside a value twice.
    pub fn list(&self, section: &str, key: &str) -> Vec<String> {
        const INSIDE: &str = "\u{0}";
        let value = self.get(section, key).unwrap_or_default().replace(",,", INSIDE);
        value.split(',').map(|one| one.trim().replace(INSIDE, ",")).filter(|one| !one.is_empty()).collect()
    }

    /// Sets `key` in `section` to `values` ([`Self::list`]); the section is added when it is missing.
    pub fn set(&mut self, section: &str, key: &str, values: &[String]) {
        let values: Vec<String> = values.iter().map(|one| one.replace(',', ",,")).collect();
        let new = format!("{key}={}", values.join(","));
        let mut at = "";
        // (where a key that isn't there yet goes: right under its section's name)
        let mut start = section.is_empty().then_some(0);
        for (i, text) in self.lines.iter().enumerate() {
            match line(text) {
                Line::Section(name) => {
                    at = name;
                    if name == section {
                        start = start.or(Some(i + 1));
                    }
                }
                Line::Key(its, _) if at == section && its == key => {
                    self.lines[i] = new;
                    return;
                }
                _ => {}
            }
        }
        match start {
            Some(start) => self.lines.insert(start, new),
            None => self.lines.extend([String::new(), format!("[{section}]"), new]),
        }
    }

    /// Its sections, each with its keys.
    pub fn sections(&self) -> Vec<(&str, BTreeMap<&str, &str>)> {
        let mut all: Vec<(&str, BTreeMap<&str, &str>)> = Vec::new();
        for text in &self.lines {
            match line(text) {
                Line::Section(name) => all.push((name, BTreeMap::new())),
                Line::Key(key, value) => {
                    if let Some((_, keys)) = all.last_mut() {
                        keys.insert(key, value);
                    }
                }
                Line::Other => {}
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_and_set_where_it_belongs() {
        let mut ini = Ini::parse("\u{feff}Techniques=A@a.fx,B@b.fx\n\n[GENERAL]\n; mine\nPresetPath=.\\x.ini\n\n[INPUT]\nKeyOverlay=36,0,0,0\n");
        assert_eq!(ini.get("", "Techniques"), Some("A@a.fx,B@b.fx"));
        assert_eq!(ini.get("GENERAL", "Techniques"), None);
        ini.set("GENERAL", "PresetPath", &[r".\a, b.ini".to_owned()]);
        ini.set("GENERAL", "EffectSearchPaths", &["a".to_owned(), "b".to_owned()]);
        ini.set("PROXY", "EnableProxyLibrary", &["0".to_owned()]);
        assert_eq!(ini.list("GENERAL", "PresetPath"), [r".\a, b.ini"]);
        assert_eq!(
            ini.text(),
            "Techniques=A@a.fx,B@b.fx\n\n[GENERAL]\nEffectSearchPaths=a,b\n; mine\nPresetPath=.\\a,, b.ini\n\n[INPUT]\nKeyOverlay=36,0,0,0\n\n[PROXY]\nEnableProxyLibrary=0\n"
        );
    }

    #[test]
    fn a_file_in_another_encoding_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("ReShade.ini");
        std::fs::write(&path, b"[GENERAL]\nPresetPath=.\\\xFC.ini\n").unwrap();
        assert!(Ini::read(&path).is_err());
    }
}
