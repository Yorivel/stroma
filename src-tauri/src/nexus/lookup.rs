//! Which Nexus Mods file an archive is (#5), for the install dialog and `Mod.toml`, three ways, best first:
//!
//! 1. **Its hash:** the archive's MD5 asked of Nexus's GraphQL API (`fileHash`), which needs no sign-in and answers
//!    the file (id, version), its mod page (id, name, latest version, endorsements, picture) and the game.
//! 2. **A download's notes:** MO2 leaves `<archive>.meta` beside a download (`modID=`, `fileID=`, `version=`,
//!    `name=` (the file's) and `modName=` (the page's) under `[General]`). Only those keys are read; the rest (its download address carries a key) isn't.
//! 3. **Its file name:** Nexus names downloads `<name> <mod id> <version> <date>T<time>Z <key>` (older ones
//!    `<name>-<mod id>-<version>-<unix time>`).
//!
//! The last two work offline and need nothing from Nexus; they give the mod's id (and perhaps the version) only.

use std::io::Read;
use std::path::Path;

use md5::{Digest, Md5};
use serde::Serialize;

use super::client::Client;
use crate::error::{io, Result};

/// How an archive was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    /// Nexus knows its MD5.
    Hash,
    /// The download's `.meta` notes.
    Meta,
    /// Its file name.
    FileName,
}

/// What is known of an archive's Nexus Mods file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub by: By,
    /// The mod page's id (the number in its address).
    pub mod_id: u64,
    /// The file's id on that page.
    pub file_id: Option<u64>,
    /// The mod page's name.
    pub mod_name: Option<String>,
    /// The file's own name, as its download is named before the mod's id (`DamiElf - 01 - Body`).
    pub file_name: Option<String>,
    /// This file's version.
    pub file_version: Option<String>,
    /// The mod page's version now (a newer file may be there).
    pub latest_version: Option<String>,
    pub endorsements: Option<u64>,
    /// The mod page's picture, and its small copy.
    pub picture_url: Option<String>,
    pub thumbnail_url: Option<String>,
    /// It has adult content: its pictures show as the account has it ([`super::adult`]).
    pub adult: bool,
    /// The game's Nexus name (`crimsondesert`), for the page's address.
    pub game_domain: Option<String>,
    /// Its page is public and has the file: it can be downloaded.
    #[serde(skip)]
    pub offered: bool,
}

impl Found {
    fn offline(by: By, mod_id: u64) -> Self {
        Self {
            by,
            mod_id,
            file_id: None,
            mod_name: None,
            file_name: None,
            file_version: None,
            latest_version: None,
            endorsements: None,
            picture_url: None,
            thumbnail_url: None,
            adult: false,
            game_domain: None,
            offered: false,
        }
    }
}

/// The MD5 of a file, as lower-case hex.
pub fn md5_of(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).map_err(io("open", path))?;
    let mut hasher = Md5::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let n = file.read(&mut buffer).map_err(io("read", path))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Asks Nexus which file has this MD5, keeping only answers for `game_domain`'s game. None: Nexus doesn't know it.
pub async fn by_hash(client: &Client, md5: &str, game_domain: &str) -> Result<Option<Found>> {
    Ok(all_by_hash(client, md5, game_domain).await?.into_iter().next())
}

/// Every file of `game_domain`'s game Nexus has with this MD5 (one archive uploaded twice is two).
pub async fn all_by_hash(client: &Client, md5: &str, game_domain: &str) -> Result<Vec<Found>> {
    Ok(all_by_hashes(client, &[md5.to_owned()], game_domain).await?.pop().unwrap_or_default())
}

/// [`all_by_hash`] for several MD5s, in order: up to [`HASH_BATCH`] in one request (as aliases of one query).
pub async fn all_by_hashes(client: &Client, md5s: &[String], game_domain: &str) -> Result<Vec<Vec<Found>>> {
    const FIELDS: &str =
        "modFile { fileId version category mod { modId status name version endorsements pictureUrl thumbnailUrl adultContent \
                          game { domainName } } }";
    let mut all = Vec::with_capacity(md5s.len());
    for batch in md5s.chunks(HASH_BATCH) {
        let params: Vec<String> = (0..batch.len()).map(|i| format!("$m{i}: String!")).collect();
        let asks: Vec<String> =
            (0..batch.len()).map(|i| format!("h{i}: fileHash(md5: $m{i}) {{ {FIELDS} }}")).collect();
        let query = format!("query({}) {{ {} }}", params.join(", "), asks.join(" "));
        let variables: serde_json::Map<String, serde_json::Value> =
            batch.iter().enumerate().map(|(i, md5)| (format!("m{i}"), md5.clone().into())).collect();
        let answer = client.graphql("looking up a file", &query, variables.into(), None).await?;
        for i in 0..batch.len() {
            let hits = answer.pointer(&format!("/h{i}")).and_then(|f| f.as_array()).cloned().unwrap_or_default();
            all.push(hits.iter().filter_map(|hit| found_in(hit, game_domain)).collect());
        }
    }
    Ok(all)
}

/// How many MD5s one lookup request asks for.
const HASH_BATCH: usize = 20;

/// One of `fileHash`'s answers, if it is a file of `game_domain`'s game.
fn found_in(hit: &serde_json::Value, game_domain: &str) -> Option<Found> {
    let file = hit.get("modFile")?;
    let page = file.get("mod")?;
    let domain = page.pointer("/game/domainName").and_then(|d| d.as_str())?;
    if !domain.eq_ignore_ascii_case(game_domain) {
        return None;
    }
    let text = |v: Option<&serde_json::Value>| v.and_then(|v| v.as_str()).map(str::to_owned);
    Some(Found {
        by: By::Hash,
        mod_id: page.get("modId")?.as_u64()?,
        file_id: file.get("fileId").and_then(serde_json::Value::as_u64),
        mod_name: text(page.get("name")),
        file_name: None,
        file_version: text(file.get("version")),
        latest_version: text(page.get("version")),
        endorsements: page.get("endorsements").and_then(serde_json::Value::as_u64),
        picture_url: text(page.get("pictureUrl")),
        thumbnail_url: text(page.get("thumbnailUrl")),
        adult: page.get("adultContent").and_then(serde_json::Value::as_bool).unwrap_or_default(),
        game_domain: Some(domain.to_owned()),
        offered: page.get("status").and_then(|s| s.as_str()) == Some("published")
            && !matches!(file.get("category").and_then(|c| c.as_str()), None | Some("REMOVED" | "DELETED")),
    })
}

/// What the archive's `.meta` notes or its file name say, without asking Nexus. The notes win, but for the file's
/// own name and version, which the file name gives as Nexus wrote them (MO2 writes versions out to four numbers).
pub fn offline(archive: &Path) -> Option<Found> {
    let named = from_file_name(archive);
    match from_meta(archive) {
        Some(found) => {
            let (file_name, file_version) = named.map_or((None, None), |n| (n.file_name, n.file_version));
            Some(Found {
                file_name: file_name.or(found.file_name.clone()),
                file_version: file_version.or(found.file_version.clone()),
                ..found
            })
        }
        None => named,
    }
}

/// Where an archive's notes are: MO2's `<archive>.meta`, which Stroma writes too.
pub fn notes_file(archive: &Path) -> std::path::PathBuf {
    let mut path = archive.as_os_str().to_owned();
    path.push(".meta");
    path.into()
}

fn notes_of(archive: &Path) -> Option<String> {
    std::fs::read_to_string(notes_file(archive)).ok()
}

/// What an archive's notes have for `key`.
pub fn noted_of(archive: &Path, key: &str) -> Option<String> {
    noted(&notes_of(archive)?, key)
}

/// What `notes` have for `key`.
fn noted(notes: &str, key: &str) -> Option<String> {
    notes.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_owned()).filter(|v| !v.is_empty())
    })
}

/// The game an archive's notes say it is for, by its Nexus name (`crimsondesert`), when that isn't `domain`'s.
pub fn for_another_game(archive: &Path, domain: &str) -> Option<String> {
    /// MO2 writes its own short name of a game; these aren't Nexus's.
    const SHORT: [(&str, &str); 4] = [
        ("skyrimse", "skyrimspecialedition"),
        ("skyrimvr", "skyrimspecialedition"),
        ("enderalse", "enderalspecialedition"),
        ("falloutnv", "newvegas"),
    ];
    let named = noted_of(archive, "gameName")?.to_ascii_lowercase();
    let game = SHORT.iter().find(|(short, _)| *short == named).map_or(named, |(_, nexus)| (*nexus).to_owned());
    (!game.eq_ignore_ascii_case(domain)).then_some(game)
}

/// Its notes: `modID=`, `fileID=`, `version=`, `name=`, `modName=` (nothing else is read).
fn from_meta(archive: &Path) -> Option<Found> {
    let text = notes_of(archive)?;
    let value = |key: &str| noted(&text, key);
    let mod_id = value("modID")?.parse().ok().filter(|&id| id > 0)?;
    Some(Found {
        file_id: value("fileID").and_then(|id| id.parse().ok()).filter(|&id| id > 0),
        mod_name: value("modName"),
        file_name: value("name"),
        file_version: value("version"),
        ..Found::offline(By::Meta, mod_id)
    })
}

/// A Nexus download's file name: `<name> <id> <version> <yyyy-mm-dd>T<hh-mm>Z <key>`, or the older
/// `<name>-<id>-<version>-<unix time>` (a `1_` before it: a second download of the same file).
fn from_file_name(archive: &Path) -> Option<Found> {
    let stem = archive.file_stem()?.to_string_lossy();
    let stem = stem.split_once('_').filter(|(n, _)| n.bytes().all(|b| b.is_ascii_digit())).map_or(&*stem, |(_, s)| s);
    let words: Vec<&str> = stem.split(' ').collect();
    let is_id = |w: &str| !w.is_empty() && w.len() <= 7 && w.bytes().all(|b| b.is_ascii_digit());
    let is_date = |w: &str| w.len() >= 17 && w.as_bytes()[4] == b'-' && w.as_bytes()[10] == b'T' && w.ends_with('Z');
    if let Some(i) = (1..words.len().saturating_sub(2)).find(|&i| is_id(words[i]) && is_date(words[i + 2])) {
        return Some(Found {
            file_name: Some(words[..i].join(" ")),
            file_version: Some(words[i + 1].to_owned()),
            ..Found::offline(By::FileName, words[i].parse().ok()?)
        });
    }
    let parts: Vec<&str> = stem.split('-').collect();
    let time = parts.last()?;
    if parts.len() >= 4 && time.len() == 10 && time.bytes().all(|b| b.is_ascii_digit()) {
        let i = (1..parts.len() - 2).find(|&i| is_id(parts[i]))?;
        let version = parts[i + 1..parts.len() - 1].join(".");
        return Some(Found {
            file_name: Some(parts[..i].join("-")),
            file_version: Some(version),
            ..Found::offline(By::FileName, parts[i].parse().ok()?)
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nexus_file_names_old_and_new() {
        let found =
            |name: &str| from_file_name(Path::new(name)).map(|f| (f.mod_id, f.file_version.unwrap_or_default()));
        let named = |name: &str| from_file_name(Path::new(name)).and_then(|f| f.file_name);
        assert_eq!(
            named("1_DamiElf - 01 - Body 3364 2.4.3 2026-11-07T01-34Z LVZD4oP7W.zip").as_deref(),
            Some("DamiElf - 01 - Body")
        );
        assert_eq!(
            named("Kylus Dagger Sheath Standalone-2153-1-1-1778507168.zip").as_deref(),
            Some("Kylus Dagger Sheath Standalone")
        );
        assert_eq!(
            found("True Double Jump 4162 1.0.9c 2026-11-30T21-54Z IYBnKb3ZX.zip"),
            Some((4162, "1.0.9c".into()))
        );
        assert_eq!(found("True Double Jump 1.0 4162 1 2026-11-08T22-00Z QnWuyN2Sq.zip"), Some((4162, "1".into())));
        assert_eq!(
            found("1_DamiElf - 01 - Body - Classic Thighs 3364 2.4.3 2026-11-07T01-34Z LVZD4oP7W.zip"),
            Some((3364, "2.4.3".into()))
        );
        assert_eq!(found("Kylus Dagger Sheath Standalone-2153-1-1-1778507168.zip"), Some((2153, "1.1".into())));
        assert_eq!(found("Smaller Crosshair.zip"), None);
        assert_eq!(found("Mod 2.0 final.zip"), None);
    }

    #[test]
    fn reads_only_the_ids_and_names_of_a_meta_file() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("Cool Mod.zip");
        std::fs::write(
            dir.path().join("Cool Mod.zip.meta"),
            "[General]\ngameName=crimsondesert\nmodID=4029\nfileID=21000\nurl=\"https://example.invalid/?key=x\"\nname=Outfit Manager 0.8.4\nmodName=Outfit Manager\nversion=0.8.4\n",
        )
        .unwrap();
        let found = offline(&archive).unwrap();
        assert_eq!((found.by, found.mod_id, found.file_id), (By::Meta, 4029, Some(21000)));
        assert_eq!(for_another_game(&archive, "crimsondesert"), None);
        assert_eq!(for_another_game(&archive, "witcher").as_deref(), Some("crimsondesert"));
        assert_eq!(for_another_game(&dir.path().join("No notes.zip"), "witcher"), None);
        let from_mo2 = dir.path().join("SkyUI.7z");
        std::fs::write(dir.path().join("SkyUI.7z.meta"), "[General]\ngameName=SkyrimSE\nmodID=12604\n").unwrap();
        assert_eq!(for_another_game(&from_mo2, "skyrimspecialedition"), None);
        assert_eq!((found.mod_name.as_deref(), found.file_version.as_deref()), (Some("Outfit Manager"), Some("0.8.4")));
        // (a Nexus file name beside notes: its own name and version as Nexus wrote them, the rest from the notes)
        let archive = dir.path().join("Smaller Crosshair 719 1.2 2026-11-13T13-56Z yz2XUgbgZ.zip");
        std::fs::write(
            dir.path().join("Smaller Crosshair 719 1.2 2026-11-13T13-56Z yz2XUgbgZ.zip.meta"),
            "modID=719\nfileID=21036\nversion=1.2.0.0\n",
        )
        .unwrap();
        let found = offline(&archive).unwrap();
        assert_eq!((found.by, found.file_id, found.file_version.as_deref()), (By::Meta, Some(21036), Some("1.2")));
        assert_eq!(found.file_name.as_deref(), Some("Smaller Crosshair"));
    }

    #[test]
    fn md5_of_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, "abc").unwrap();
        assert_eq!(md5_of(&path).unwrap(), "900150983cd24fb0d6963f7d28e17f72");
    }
}
