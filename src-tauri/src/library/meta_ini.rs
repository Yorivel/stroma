//! `meta.ini`: what Mod Organizer 2 knows about a mod, in the mod's folder. A mod folder copied from there has its Nexus
//! Mods page and file in it, which Stroma would otherwise have to be told.

use std::path::Path;

use super::mod_info::ModInfo;

const FILE: &str = "meta.ini";

/// The page, file and version the `meta.ini` in the mod folder `dir` gives; none: it has none, or names no page.
pub fn read(dir: &Path) -> Option<ModInfo> {
    let bytes = std::fs::read(dir.join(FILE)).ok()?;
    parse(&String::from_utf8_lossy(&bytes))
}

fn parse(text: &str) -> Option<ModInfo> {
    let (mut section, mut general, mut files) = ("", Vec::new(), Vec::new());
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        } else if let Some((key, value)) = line.split_once('=') {
            let pair = (key.trim(), value.trim().trim_matches('"'));
            match section {
                "General" => general.push(pair),
                "installedFiles" => files.push(pair),
                _ => {}
            }
        }
    }
    let of = |list: &[(&str, &str)], key: &str| {
        list.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| (*v).to_owned()).filter(|v| !v.is_empty())
    };
    let number =
        |list: &[(&str, &str)], key: &str| of(list, key).and_then(|v| v.parse::<u64>().ok()).filter(|&n| n > 0);
    // (other sites' mods have a number of that site's)
    if of(&general, "repository").is_some_and(|r| !r.eq_ignore_ascii_case("Nexus")) {
        return None;
    }
    let nexus_id = number(&general, "modid")?;
    // (`1\modid=107`, `1\fileid=9`: the newest entry of this page's is the file that is in)
    let nexus_file_id = files
        .iter()
        .rev()
        .filter_map(|(key, value)| Some((key.strip_suffix(r"\modid")?, value.parse::<u64>().ok()?)))
        .find(|&(_, page)| page == nexus_id)
        .and_then(|(at, _)| number(&files, &format!(r"{at}\fileid")));
    Some(ModInfo { nexus_id: Some(nexus_id), nexus_file_id, version: of(&general, "version"), ..ModInfo::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_page_and_its_file() {
        let text = "[General]\r\ngameName=Cyberpunk2077\r\nmodid=107\r\nversion=1.31.0.0\r\nrepository=Nexus\r\nnotes=\"a=b\"\r\n\r\n\
                    [installedFiles]\r\n1\\modid=107\r\n1\\fileid=55\r\nsize=1\r\n";
        let info = parse(text).unwrap();
        assert_eq!((info.nexus_id, info.nexus_file_id), (Some(107), Some(55)));
        assert_eq!(info.version.as_deref(), Some("1.31.0.0"));
        // (put together from two pages: the file of its own)
        let two = text.replace("size=1", "2\\modid=9\r\n2\\fileid=77\r\nsize=2");
        assert_eq!(parse(&two).unwrap().nexus_file_id, Some(55));
        assert_eq!(parse("[General]\nmodid=107\n").unwrap().nexus_file_id, None);
    }

    #[test]
    fn a_mod_of_no_page_has_none() {
        assert!(parse("[General]\nmodid=0\nversion=1\n").is_none());
        assert!(parse("[General]\nmodid=5\nrepository=LoversLab\n").is_none());
        assert!(parse("[Other]\nmodid=5\n").is_none());
        assert!(parse("").is_none());
    }
}
