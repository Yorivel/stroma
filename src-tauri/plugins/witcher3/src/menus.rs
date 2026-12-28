//! The game's lists of keys (`input.xml`, `hidden.xml` among its menus): a mod with keys of its own brings a whole copy with
//! them in it, or a text with the lines to put in. The game's own file gets what each mod adds, so an older copy takes
//! nothing out of it. The mods' other menus are files of their own.

use std::collections::BTreeMap;
use std::path::Path;

use stroma_game_api::order::arrange;
use stroma_game_api::{io, is_under, Content, Made, Making, ModFile, Result};

use stroma_game_api::text::text_of;

const FOLDER: &str = r"bin\config\r4game\user_config_matrix\pc";
const LISTS: [&str; 2] = ["input.xml", "hidden.xml"];

/// Whether several mods' files at `path` are merged.
pub fn is_merged(path: &str) -> bool {
    is_under(path, FOLDER) && LISTS.iter().any(|list| path[FOLDER.len() + 1..].eq_ignore_ascii_case(list))
}

/// A key a mod adds: its line, by its id, and the group it is in (id, and the group's own tag).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    id: String,
    line: String,
    group: Option<(String, String)>,
}

/// The value of `name` in `tag`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        rest = &rest[at + name.len()..];
        let value = rest.trim_start().strip_prefix('=').map(str::trim_start).and_then(|v| v.strip_prefix('"'));
        if let (true, Some(value)) = (before.is_some_and(char::is_whitespace), value) {
            return value.split('"').next();
        }
    }
    None
}

/// `text` without its comments.
fn without_comments(text: &str) -> String {
    let mut parts = text.split("<!--");
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        kept.push_str(part.split_once("-->").map_or("", |(_, after)| after));
    }
    kept
}

/// The keys in `text`: a whole list, or lines out of one.
fn keys(text: &str) -> Vec<Key> {
    let (text, mut all, mut group) = (without_comments(text), Vec::new(), None);
    for part in text.split('<').skip(1) {
        let Some((tag, _)) = part.split_once('>') else { continue };
        let tag = tag.split_whitespace().collect::<Vec<_>>().join(" ");
        match tag.split([' ', '/']).next().unwrap_or_default() {
            "Group" => group = attribute(&tag, "id").map(|id| (id.to_owned(), format!("<{tag}>"))),
            "" if tag == "/Group" => group = None,
            "Var" => {
                if let Some(id) = attribute(&tag, "id") {
                    let line = format!("<{}/>", tag.trim_end_matches('/').trim_end());
                    all.push(Key { id: id.to_owned(), line, group: group.clone() });
                }
            }
            _ => {}
        }
    }
    all
}

/// The game's list `own` with the `added` keys, each in its group.
fn with(own: &str, added: &[Key]) -> String {
    let newline = if own.contains("\r\n") { "\r\n" } else { "\n" };
    let mut groups: BTreeMap<&str, (Option<&str>, Vec<&str>)> = BTreeMap::new();
    for key in added {
        let (id, tag) = key.group.as_ref().map_or(("", None), |(id, tag)| (id.as_str(), Some(tag.as_str())));
        groups.entry(id).or_insert_with(|| (tag, Vec::new())).1.push(&key.line);
    }
    let mut text = own.to_owned();
    for (id, (tag, lines)) in groups {
        let lines = |indent: &str| lines.iter().flat_map(|line| [indent, line, newline]).collect::<String>();
        // (loose lines go where the game has its first group)
        let start = text
            .match_indices("<Group")
            .map(|(at, _)| at)
            .find(|&at| id.is_empty() || text[at..].split('>').next().and_then(|tag| attribute(tag, "id")) == Some(id));
        let end = start.and_then(|start| text[start..].find("</VisibleVars>").map(|at| start + at));
        if let Some(end) = end {
            let line = text[..end].rfind('\n').map_or(0, |at| at + 1);
            text.insert_str(line, &lines("\t\t\t"));
        } else if let (Some(tag), Some(end)) = (tag, text.rfind("</UserConfig>")) {
            let group = format!(
                "\t{tag}{newline}\t\t<VisibleVars>{newline}{}\t\t</VisibleVars>{newline}\t</Group>{newline}",
                lines("\t\t\t")
            );
            text.insert_str(end, &group);
        }
    }
    text
}

/// Puts the game's lists with the mods' keys into `making`.
///
/// # Errors
/// A list that can't be read.
pub fn make(game: &Path, files: &[ModFile], making: &mut Making) -> Result<()> {
    for list in LISTS {
        let path = format!(r"{FOLDER}\{list}");
        let source = game.join(&path);
        if !source.is_file() {
            continue;
        }
        let bytes = std::fs::read(&source).map_err(io("read", &source))?;
        let own = text_of(&bytes);
        let known: Vec<Key> = keys(&own);
        // (by the mods' order: of two that add one key the later's is used)
        let mut brought = Vec::new();
        for file in files {
            let name = file.path.rsplit('\\').next().unwrap_or(file.path).to_ascii_lowercase();
            // (a text with lines to put in, wherever the mod has it; what isn't one has no such lines)
            let is_text = name.split('.').next_back() == Some("txt") && !name.contains("readme");
            let its = file.path.eq_ignore_ascii_case(&path)
                || is_text && name.contains("hidden") == (list == "hidden.xml") && !is_under(file.path, "content");
            for copy in file.copies.iter().filter(|_| its) {
                let text = std::fs::read(&copy.source).map_err(io("read", &copy.source))?;
                brought.push((copy.order, copy.over, keys(&text_of(&text))));
            }
        }
        brought.sort_by_key(|(order, ..)| *order);
        let brought: Vec<&Key> = arrange(brought.len(), |a, b| brought[a].1.contains(&brought[b].0))
            .into_iter()
            .flat_map(|at| &brought[at].2)
            .collect();
        let mut added: Vec<Key> = Vec::new();
        for key in brought {
            if known.iter().any(|own| own.id == key.id) {
                continue;
            }
            match added.iter_mut().find(|other| other.id == key.id) {
                Some(other) => other.clone_from(key),
                None => added.push(key.clone()),
            }
        }
        // (also with nothing to add: a mod's older copy of the list doesn't take the game's keys away)
        if added.is_empty() && !files.iter().any(|file| file.path.eq_ignore_ascii_case(&path)) {
            continue;
        }
        let mut content = if bytes.starts_with(b"\xEF\xBB\xBF") { b"\xEF\xBB\xBF".to_vec() } else { Vec::new() };
        content.extend(with(&own, &added).into_bytes());
        making.made.push(Made { path: path.clone(), content: Content::Bytes(content), from: vec![path] });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::ModCopy;

    const OWN: &str = "<UserConfig>\r\n\t<Group id=\"PCInput\" tags=\"keybinds\">\r\n\t\t<VisibleVars>\r\n\t\t\t<!-- <Var id=\"No\"/> -->\r\n\t\t\t<Var builder=\"Input\" id=\"Jump\"/>\r\n\t\t\t<Var id=\"New\"/>\r\n\t\t</VisibleVars>\r\n\t</Group>\r\n</UserConfig>";

    #[test]
    fn each_mods_keys_come_into_the_games_list() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join(FOLDER).join("input.xml");
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, OWN).unwrap();
        // (a whole copy of an older list, one with a group of its own, and lines in a text)
        let old = OWN.replace("\t\t\t<Var id=\"New\"/>\r\n", "\t\t\t<Var id=\"Horse\"  actions=\"a;b\" />\r\n");
        let grouped = "<Group id=\"Hidden\" builder=\"Input\"><VisibleVars><Var id=\"Secret\"/></VisibleVars></Group>";
        let lines = "Put this into input.xml:\n<Var id=\"Loose\"/>\n<Var id=\"Jump\" changed=\"1\"/>";
        let put = |name: &str, text: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let copy = |order, source| ModCopy { order, from: "Mod", source, over: &[] };
        let path = format!(r"{FOLDER}\input.xml");
        let files = [
            ModFile { path: &path, copies: vec![copy(0, put("1", &old)), copy(1, put("2", grouped))] },
            ModFile { path: r"Mods\modA\input.xml.part.txt", copies: vec![copy(2, put("3", lines))] },
        ];
        let mut making = Making::default();
        make(tmp.path(), &files, &mut making).unwrap();
        let [made] = &making.made[..] else { panic!("{making:?}") };
        let Content::Bytes(text) = &made.content else { panic!("{made:?}") };
        let hidden = "\t<Group id=\"Hidden\" builder=\"Input\">\r\n\t\t<VisibleVars>\r\n\t\t\t<Var id=\"Secret\"/>\r\n\t\t</VisibleVars>\r\n\t</Group>\r\n</UserConfig>";
        let more = "<Var id=\"New\"/>\r\n\t\t\t<Var id=\"Loose\"/>\r\n\t\t\t<Var id=\"Horse\" actions=\"a;b\"/>\r\n";
        let expected = OWN.replace("<Var id=\"New\"/>\r\n", more).replace("</UserConfig>", hidden);
        assert_eq!(String::from_utf8_lossy(text), expected);
        assert!(is_merged(&path) && !is_merged(&format!(r"{FOLDER}\modA.xml")));
    }
}
