//! The collections of effects `ReShade`'s setup offers (`EffectPackages.ini`), for the effects a preset turns on and the game
//! doesn't have. They go into the `ReShade` mod, so every profile has them.

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::path::Path;

use super::ini::Ini;
use crate::error::{Error, Result};
use crate::files::{self, name_key, same_name};

/// The header nearly every effect needs, of the collection the setup marks as required.
const HEADER: &str = "reshade.fxh";

/// A collection of effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// Its name, and what its maker says of it.
    pub name: String,
    pub about: String,
    /// Its archive.
    pub url: String,
    effects: Vec<String>,
    denied: Vec<String>,
    /// Where its effects and its textures go, beside `ReShade`'s DLL.
    shaders: String,
    textures: String,
    required: bool,
    /// The setup ticks it by itself: what a new `ReShade` starts with.
    pub is_usual: bool,
}

impl Package {
    /// Whether the game has all its effects already (`there`: as for [`for_effects`]).
    pub fn is_in(&self, there: &BTreeSet<String>) -> bool {
        let has = |effect: &String| there.iter().any(|path| path.rsplit('\\').next() == Some(&name_key(effect)));
        let mut wanted = self.effects.iter().filter(|one| !self.denied.iter().any(|no| same_name(no, one))).peekable();
        wanted.peek().is_some() && wanted.all(has)
    }
}

/// The collections in the setup's `list`.
pub fn packages(list: &Ini) -> Vec<Package> {
    let read = |(_, keys): (&str, std::collections::BTreeMap<&str, &str>)| {
        let names = |key: &str| -> Vec<String> {
            let value = keys.get(key).copied().unwrap_or_default();
            value.split(',').map(|name| name.trim().to_owned()).filter(|name| !name.is_empty()).collect()
        };
        let place = |key: &str, else_: &str| {
            let path = keys.get(key).copied().unwrap_or(else_).replace('/', r"\");
            let path = path.trim_start_matches(r".\").trim_end_matches('\\').to_owned();
            let is_plain = path.split('\\').all(|part| !part.contains(':') && !matches!(part, "" | "." | ".."));
            (is_plain && name_key(&path).starts_with("reshade-shaders")).then_some(path)
        };
        let url = keys.get("DownloadUrl").filter(|url| url.starts_with("https://"))?;
        Some(Package {
            name: keys.get("PackageName").unwrap_or(url).to_string(),
            about: keys.get("PackageDescription").copied().unwrap_or_default().to_owned(),
            url: (*url).to_owned(),
            effects: names("EffectFiles"),
            denied: names("DenyEffectFiles"),
            shaders: place("InstallPath", r"reshade-shaders\Shaders")?,
            textures: place("TextureInstallPath", r"reshade-shaders\Textures")?,
            required: keys.get("Required") == Some(&"1"),
            is_usual: keys.get("Required").or(keys.get("Enabled")) == Some(&"1"),
        })
    };
    list.sections().into_iter().filter_map(read).collect()
}

/// The collections of `all` to get for the `missing` effects besides those already `chosen`, and the effects that none has. `there`: the files of
/// `reshade-shaders` the game has ([`in_shaders`]).
pub fn for_effects<'a>(
    all: &'a [Package],
    chosen: Vec<&'a Package>,
    missing: &[String],
    there: &BTreeSet<String>,
) -> (Vec<&'a Package>, Vec<String>) {
    let (mut get, mut unknown) = (chosen, Vec::new());
    let named = |names: &[String], effect: &str| names.iter().any(|name| same_name(name, effect));
    for effect in missing {
        match all.iter().find(|one| named(&one.effects, effect) && !named(&one.denied, effect)) {
            Some(one) if get.contains(&one) => {}
            Some(one) => get.push(one),
            None => unknown.push(effect.clone()),
        }
    }
    if !get.is_empty() && !there.iter().any(|path| path.ends_with(HEADER)) {
        get.extend(all.iter().find(|one| one.required && !get.contains(one)));
    }
    (get, unknown)
}

/// The path of the game's file `path` in the folder for shaders of the DLL's folder `beside`, by [`name_key`]; None: it lies
/// elsewhere.
pub fn in_shaders(beside: &str, path: &str) -> Option<String> {
    let key = name_key(path);
    let inside = key.strip_prefix(&name_key(beside))?.trim_start_matches('\\');
    inside.starts_with(r"reshade-shaders\").then(|| inside.to_owned())
}

/// Puts the collection's archive `bytes` into the folder `into` (the one the DLL is in), as the setup does: its folder "Shaders"
/// (else the first with effects) and its folder "Textures" (else the first with pictures). What the game has already (`there`)
/// stays as it is, and programs are left out. Answers with how many files it has put there.
pub fn unpack(bytes: &[u8], package: &Package, into: &Path, there: &mut BTreeSet<String>) -> Result<usize> {
    let broken = |why: String| Error::tool("ReShade", format!("unpacking {}", package.name), why);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| broken(e.to_string()))?;
    let names: Vec<String> = zip.file_names().filter_map(|name| name.ok().map(std::borrow::Cow::into_owned)).collect();
    let names: Vec<String> = names.into_iter().filter(|name| !name.ends_with('/')).collect();
    let mut put = 0;
    let kinds: [(&str, &[&str], &str); 2] = [
        ("shaders", &[".fx"], &package.shaders),
        ("textures", &[".png", ".jpg", ".jpeg", ".dds", ".bmp", ".tga"], &package.textures),
    ];
    for (called, ends, to) in kinds {
        let Some(from) = folder(&names, called, ends) else { continue };
        for name in &names {
            let Some(inside) = name.strip_prefix(&from) else { continue };
            let parts: Vec<&str> = inside.split(['/', '\\']).collect();
            let plain = parts.iter().all(|part| !part.contains(':') && !matches!(*part, "" | "." | ".."));
            let file = parts.last().copied().unwrap_or_default();
            if !plain || is_program(file) || package.denied.iter().any(|denied| same_name(denied, file)) {
                continue;
            }
            let path = format!(r"{to}\{}", parts.join(r"\"));
            let key = name_key(&path);
            // (an effect twice, in two folders, is compiled and listed twice)
            let has_effect = super::presets::ends_in(&key, "fx")
                && there.iter().any(|had| had.rsplit('\\').next() == key.rsplit('\\').next());
            if has_effect || there.contains(&key) {
                continue;
            }
            let mut content = Vec::new();
            let mut entry = zip.by_name(name).map_err(|e| broken(e.to_string()))?;
            entry.read_to_end(&mut content).map_err(|e| broken(e.to_string()))?;
            files::create_dirs(into.join(&path).parent())?;
            files::write_atomic(&into.join(&path), &content)?;
            there.insert(key);
            put += 1;
        }
    }
    Ok(put)
}

/// The folder among the `names` of an archive that is `called` so, the uppermost, else the uppermost with a file ending as one of
/// `ends`; with a `/` at its end.
fn folder(names: &[String], called: &str, ends: &[&str]) -> Option<String> {
    let ending = |name: &str| ends.iter().any(|end| name.to_lowercase().ends_with(end));
    let mut dirs: BTreeSet<(usize, &str)> = BTreeSet::new();
    for name in names {
        dirs.extend(name.match_indices('/').map(|(at, _)| (name[..at].matches('/').count(), &name[..=at])));
    }
    let is_called =
        |dir: &str| dir.trim_end_matches('/').rsplit('/').next().is_some_and(|last| same_name(last, called));
    let holds = |dir: &str| {
        names.iter().any(|name| name.strip_prefix(dir).is_some_and(|inside| !inside.contains('/') && ending(inside)))
    };
    let found = dirs.iter().find(|(_, dir)| is_called(dir)).or_else(|| dirs.iter().find(|(_, dir)| holds(dir)));
    found.map(|(_, dir)| (*dir).to_owned())
}

fn is_program(file: &str) -> bool {
    const ENDS: [&str; 12] =
        ["exe", "dll", "asi", "addon", "addon32", "addon64", "bat", "cmd", "ps1", "vbs", "js", "msi"];
    file.rsplit_once('.').is_some_and(|(_, end)| ENDS.iter().any(|known| end.eq_ignore_ascii_case(known)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const LIST: &str = "[00]\nRequired=1\nPackageName=Standard\nDownloadUrl=https://a/slim.zip\nEffectFiles=UIMask.fx\n\
        [01]\nPackageName=Otis\nInstallPath=.\\reshade-shaders\\Shaders\\OtisFX\nTextureInstallPath=.\\reshade-shaders\\Textures\\OtisFX\n\
        DownloadUrl=https://a/otis.zip\nEffectFiles=DOF.fx, Haze.fx\nDenyEffectFiles=Haze.fx\n\
        [02]\nPackageName=Elsewhere\nInstallPath=..\\..\\x\nDownloadUrl=https://a/b.zip\n[03]\nPackageName=Plain\nDownloadUrl=http://a/b.zip\n";

    #[test]
    fn the_collections_with_the_missing_effects_are_found() {
        let all = packages(&Ini::parse(LIST));
        assert_eq!(all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Standard", "Otis"]);
        let missing = ["dof.fx".to_owned(), "Haze.fx".to_owned()];
        let (get, unknown) = for_effects(&all, Vec::new(), &missing, &BTreeSet::new());
        assert_eq!(
            get.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["Otis", "Standard"],
            "its headers come along"
        );
        assert_eq!(unknown, ["Haze.fx"]);
        let there = BTreeSet::from([r"reshade-shaders\shaders\reshade.fxh".to_owned()]);
        assert_eq!(for_effects(&all, Vec::new(), &missing, &there).0.len(), 1);
    }

    #[test]
    fn a_collection_goes_where_the_setup_puts_it() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let files = [
            "OtisFX-master/Shaders/DOF.fx",
            "OtisFX-master/Shaders/Haze.fx",
            "OtisFX-master/Shaders/sub/a.fxh",
            "OtisFX-master/Shaders/evil.addon64",
            "OtisFX-master/Shaders/../../up.fx",
            "OtisFX-master/Textures/b.png",
            "OtisFX-master/README.md",
            "OtisFX-master/Shaders/Mine.fx",
        ];
        for file in files {
            zip.start_file(file, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"x").unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let (tmp, all) = (tempfile::tempdir().unwrap(), packages(&Ini::parse(LIST)));
        let mut there = BTreeSet::from([r"reshade-shaders\shaders\mine.fx".to_owned()]);
        assert_eq!(unpack(&bytes, &all[1], tmp.path(), &mut there).unwrap(), 3);
        let mut put: Vec<String> = files::files_in(tmp.path())
            .unwrap()
            .iter()
            .map(|(path, _)| path.strip_prefix(tmp.path()).unwrap().display().to_string())
            .collect();
        put.sort();
        let at = r"reshade-shaders\";
        assert_eq!(
            put,
            [
                format!(r"{at}Shaders\OtisFX\DOF.fx"),
                format!(r"{at}Shaders\OtisFX\sub\a.fxh"),
                format!(r"{at}Textures\OtisFX\b.png")
            ]
        );
    }
}
