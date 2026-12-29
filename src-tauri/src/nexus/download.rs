//! Downloading a mod's file from Nexus Mods (#10): the file's download links (`download_link.json`, with the key a
//! "Mod Manager Download" link carries; Premium accounts may leave it out), the first one (Nexus lists its preferred
//! server first) streamed into the game's downloads folder as `<name>.part` and renamed once whole, so a half file
//! never looks like a download. The name is the file's own (`file_name` in the file's details: the links end in an
//! id now), which carries the mod's id and version as Nexus names files: the Downloads view and the install read
//! them from it, offline.
//!
//! A slow or unsteady connection doesn't lose what came: a download cut short goes on from where it stopped (an HTTP
//! range), by itself while each try brings more, and from the `.part` left behind when the file is downloaded again
//! (after an error, or with Stroma closed in between). Once whole, the file's size is held against the one Nexus
//! lists and its MD5 against Nexus's record of the file (the lookup `lookup::all_by_hash` makes); a file that doesn't
//! match is downloaded once more from the start.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Deserialize;

use super::client::{Client, Credential};
use super::nxm::FileLink;
use super::{config, lookup};
use crate::error::{io, Error, Result};

const ACTION: &str = "downloading a file";
/// How many tries in a row may bring nothing new before the download gives up (its part stays, for the next time).
const TRIES: u32 = 5;

/// A file's details (`/v1/games/<game>/mods/<mod>/files/<file>.json`): its download's name, its size to check the
/// download, and its own name and version for the download's notes.
#[derive(Debug, Deserialize)]
struct FileDetails {
    file_name: String,
    size_in_bytes: Option<u64>,
    name: Option<String>,
    version: Option<String>,
}

/// One of a file's download links.
#[derive(Debug, Deserialize)]
struct Mirror {
    #[serde(rename = "URI")]
    uri: String,
}

/// What a download did.
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    /// The file, whole, in the folder.
    Saved(PathBuf),
    /// Told to stop: what has come of it, for the caller to keep or delete.
    Stopped(PathBuf),
}

/// How one try ended.
enum Step {
    /// The file is all there.
    Whole,
    Cancelled,
    /// The connection failed or stopped early (why): another try goes on from what came.
    CutShort(String),
}

/// What Nexus's records say of a whole download.
enum Check {
    /// Its size and MD5 are the file's.
    Confirmed,
    /// Nothing says it's wrong, nothing confirmed it (Nexus has no MD5 for it, or couldn't be asked): why.
    Unconfirmed(String),
    /// Its size or MD5 isn't the file's: why.
    Wrong(String),
}

/// Downloads the file of `link` into `dir`, telling `progress` the bytes so far and in all; `cancel` stops it
/// (what has come stays, named in the answer). A part an earlier download left goes on.
///
/// # Errors
///
/// When Nexus refuses (an expired key, a free account without one), the download server can't be reached or keeps
/// breaking off ([`TRIES`] times in a row with nothing new: what came stays for the next try), the file doesn't match
/// Nexus's twice, or the folder can't be written.
pub async fn file(
    client: &Client,
    credential: &Credential,
    link: &FileLink,
    dir: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<Done> {
    let details = format!("{}/v1/games/{}/mods/{}/files/{}.json", config::API, link.game, link.mod_id, link.file_id);
    let details: FileDetails = client.get_json(ACTION, &details, Some(credential)).await?;
    let name = crate::files::FolderName::new(&details.file_name)
        .map_err(|_| Error::nexus(ACTION, format!("a file name Windows can't take: {}", details.file_name)))?
        .to_string();
    let expected = details.size_in_bytes.filter(|&size| size > 0); // (Nexus lists 0 for some files that aren't empty)
    let to = dir.join(&name);
    let part = dir.join(format!("{name}.part"));
    std::fs::create_dir_all(dir).map_err(io("create", dir))?;

    // (a part bigger than the file can't be the start of it)
    let mut have = std::fs::metadata(&part).map_or(0, |m| m.len());
    if expected.is_some_and(|size| have > size) {
        have = 0;
    }
    if have > 0 {
        log::info!("{name}: going on from the {have} bytes downloaded before");
    }
    let whole = expected.map_or_default(|size| format!("size={size}\n"));
    let about = "A download of Stroma's that isn't whole yet: the Nexus Mods file it is, to go on with it.";
    if let Err(e) = write_notes_as(&part, about, link, &details, &whole) {
        log::warn!("{name}: it won't be offered again if it is cut off: {e}");
    }
    let mut url: Option<String> = None;
    let mut fruitless = 0;
    let mut started_over = false;
    loop {
        if url.is_none() {
            url = Some(mirror(client, credential, link).await?);
        }
        let before = have;
        let step = if expected.is_some_and(|size| have == size) {
            Step::Whole // (all of it came last time)
        } else {
            fetch(client, url.as_deref().unwrap_or_default(), &part, &mut have, expected, cancel, &mut progress).await?
        };
        match step {
            Step::Cancelled => return Ok(Done::Stopped(part)),
            Step::CutShort(why) => {
                fruitless = if have > before { 0 } else { fruitless + 1 };
                if fruitless >= TRIES {
                    return Err(Error::nexus(
                        ACTION,
                        format!("{why} ({TRIES} tries in a row; downloading it again goes on from where it stopped)"),
                    ));
                }
                log::warn!("{name}: {why}; trying again from byte {have}");
                if have == before {
                    url = None; // (a fresh link: the one used may have run out)
                }
                tokio::time::sleep(Duration::from_secs(fruitless.into())).await;
            }
            Step::Whole => match check(client, link, &part, expected).await? {
                Check::Confirmed => {
                    log::info!("{name}: size and MD5 match Nexus's record of the file");
                    break;
                }
                Check::Unconfirmed(why) => {
                    log::info!("{name}: whole ({have} bytes); not checked against Nexus: {why}");
                    break;
                }
                Check::Wrong(why) if !started_over => {
                    log::warn!("{name}: {why}; downloading it again from the start");
                    started_over = true;
                    have = 0;
                    std::fs::remove_file(&part).map_err(io("delete", &part))?;
                }
                Check::Wrong(why) => {
                    let _ = drop_part(&part);
                    return Err(Error::nexus(ACTION, format!("{why}, downloaded twice")));
                }
            },
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(Done::Stopped(part));
        }
    }
    // (off the async threads: it waits for a virus scanner that looks at the new file)
    let (from, target) = (part.clone(), to.clone());
    tauri::async_runtime::spawn_blocking(move || crate::files::rename(&from, &target))
        .await
        .map_err(std::io::Error::other)
        .and_then(|renamed| renamed)
        .map_err(io("save", &to))?;
    let _ = drop_part(&part); // (its notes)
    write_notes(&to, link, &details)?;
    Ok(Done::Saved(to))
}

/// The download's notes, `<archive>.meta` (the keys `lookup::offline` reads, as MO2 writes them): which Nexus file it
/// is, so installing it, now or offline later, knows the exact file; its name alone may be another file's (an author
/// uploading the same file again under the same name). Notes from before, about a download of the same name, go.
fn write_notes(archive: &Path, link: &FileLink, details: &FileDetails) -> Result<()> {
    let about = "Written by Stroma when it downloaded the archive beside it: the Nexus Mods file it is.";
    write_notes_as(archive, about, link, details, "")
}

fn write_notes_as(archive: &Path, about: &str, link: &FileLink, details: &FileDetails, more: &str) -> Result<()> {
    let path = lookup::notes_file(archive);
    let entry = |key: &str, value: &str| format!("{key}={}\n", value.replace(['\r', '\n'], " "));
    let notes = [
        format!("; {about}\n[General]\n"),
        entry("gameName", &link.game),
        entry("modID", &link.mod_id.to_string()),
        entry("fileID", &link.file_id.to_string()),
        entry("name", details.name.as_deref().unwrap_or_default()),
        entry("version", details.version.as_deref().unwrap_or_default()),
        more.to_owned(),
    ]
    .concat();
    std::fs::write(&path, notes).map_err(io("write", &path))
}

/// A download that isn't whole: paused, failed, or cut off with Stroma.
#[derive(Debug)]
pub struct Unfinished {
    pub part: PathBuf,
    pub mod_id: u64,
    pub file_id: u64,
    /// The file's name on Nexus Mods.
    pub name: Option<String>,
    /// The bytes that came, and those of the whole file.
    pub have: u64,
    pub size: Option<u64>,
}

/// The downloads of `domain`'s game in `dir` that aren't whole. Notes whose part is gone are taken away.
///
/// # Errors
/// The folder is there and can't be read.
pub fn unfinished(dir: &Path, domain: &str) -> Result<Vec<Unfinished>> {
    let Some(entries) = crate::files::missing_ok(std::fs::read_dir(dir)).map_err(io("read", dir))? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in entries {
        let notes = entry.map_err(io("read", dir))?.path();
        let Some(part) = notes.to_str().and_then(|n| n.strip_suffix(".part.meta")) else {
            continue;
        };
        let part = PathBuf::from(format!("{part}.part"));
        let Some(meta) = crate::files::missing_ok(std::fs::metadata(&part)).map_err(io("read", &part))? else {
            let _ = std::fs::remove_file(&notes);
            continue;
        };
        let known = lookup::offline(&part).filter(|_| lookup::for_another_game(&part, domain).is_none());
        let Some((known, file_id)) = known.and_then(|k| Some((k.file_id?, k)).map(|(id, k)| (k, id))) else { continue };
        let size = lookup::noted_of(&part, "size").and_then(|size| size.parse().ok());
        found.push(Unfinished {
            mod_id: known.mod_id,
            file_id,
            name: lookup::noted_of(&part, "name"),
            have: meta.len(),
            size,
            part,
        });
    }
    Ok(found)
}

/// Lets go of what came of a download.
///
/// # Errors
/// It is there and can't be deleted.
pub fn drop_part(part: &Path) -> std::io::Result<()> {
    crate::files::missing_ok(std::fs::remove_file(part))?;
    crate::files::missing_ok(std::fs::remove_file(lookup::notes_file(part))).map(|_| ())
}

/// The file's first download link.
async fn mirror(client: &Client, credential: &Credential, link: &FileLink) -> Result<String> {
    let url = format!("{}{}", config::API, link.download_link_path());
    let mirrors: Vec<Mirror> = client.get_json(ACTION, &url, Some(credential)).await?;
    mirrors.into_iter().next().map(|m| m.uri).ok_or_else(|| Error::nexus(ACTION, "no download link for the file"))
}

/// One try: the file from byte `have` on (all of it when the server doesn't do ranges), appended to `part`.
///
/// # Errors
///
/// Only when `part` can't be written: a failing connection is [`Step::CutShort`].
async fn fetch(
    client: &Client,
    url: &str,
    part: &Path,
    have: &mut u64,
    expected: Option<u64>,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64, u64),
) -> Result<Step> {
    use futures_util::StreamExt as _;
    use std::io::Write as _;

    let response = match client.get_stream(ACTION, url, *have).await {
        Ok(response) => response,
        // (its reason alone: what was being done is said with the last try's)
        Err(Error::Nexus { reason, .. }) => return Ok(Step::CutShort(reason)),
        Err(e) => return Ok(Step::CutShort(e.to_string())),
    };
    let resumed = *have > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    if !resumed {
        *have = 0;
    }
    let total = response.content_length().map(|rest| rest + *have).or(expected).unwrap_or(0);
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(part)
        .map_err(io("create", part))?;
    let mut stream = response.bytes_stream();
    progress(*have, total);
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Step::Cancelled);
        }
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(e) => {
                out.flush().map_err(io("write", part))?;
                return Ok(Step::CutShort(e.to_string()));
            }
        };
        out.write_all(&chunk).map_err(io("write", part))?;
        *have += chunk.len() as u64;
        progress(*have, total);
    }
    out.flush().map_err(io("write", part))?;
    Ok(if total > 0 && *have < total {
        Step::CutShort(format!("the server stopped at {} of {total} bytes", *have))
    } else {
        Step::Whole
    })
}

/// Holds a whole download against Nexus's record of the file: the size its details list, then its MD5.
async fn check(client: &Client, link: &FileLink, part: &Path, expected: Option<u64>) -> Result<Check> {
    let size = std::fs::metadata(part).map_err(io("read", part))?.len();
    if let Some(expected) = expected.filter(|&e| e != size) {
        return Ok(Check::Wrong(format!("it has {size} bytes where Nexus lists {expected}")));
    }
    let path = part.to_owned();
    let md5 = tauri::async_runtime::spawn_blocking(move || lookup::md5_of(&path))
        .await
        .map_err(|e| Error::nexus(ACTION, e.to_string()))??;
    Ok(match lookup::all_by_hash(client, &md5, &link.game).await {
        Ok(files) if files.iter().any(|f| f.file_id == Some(link.file_id)) => Check::Confirmed,
        Ok(files) if files.is_empty() => Check::Unconfirmed("Nexus has no MD5 like it".into()),
        Ok(_) => Check::Wrong("its MD5 is another file's on Nexus".into()),
        Err(e) => Check::Unconfirmed(e.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};

    /// A server for three requests: the file cut short, then the rest as a range, then (a server that can't do
    /// ranges) the whole file whatever is asked. Each request's text is sent back to the test.
    fn server(file: &'static [u8]) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let (tell, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (i, stream) in listener.incoming().take(3).enumerate() {
                let mut stream = stream.unwrap();
                let mut request = [0; 2048];
                let n = stream.read(&mut request).unwrap();
                tell.send(String::from_utf8_lossy(&request[..n]).to_lowercase()).unwrap();
                let len = file.len();
                // (each answer says it closes its connection, which it does: else the client may send the next
                // request down the closed one, a flaky "cut short" on CI)
                let answer = match i {
                    0 => [
                        format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {len}\r\n\r\n").as_bytes(),
                        &file[..40],
                    ]
                    .concat(),
                    1 => [
                        format!(
                            "HTTP/1.1 206 Partial Content\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                            len - 40
                        )
                        .as_bytes(),
                        &file[40..],
                    ]
                    .concat(),
                    _ => [
                        format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {len}\r\n\r\n").as_bytes(),
                        file,
                    ]
                    .concat(),
                };
                stream.write_all(&answer).unwrap();
            }
        });
        (url, heard)
    }

    #[test]
    fn a_download_notes_its_exact_file() {
        let dir = std::env::temp_dir().join(format!("stroma-notes-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("Gomorrah Standalone 3.0.7z");
        std::fs::write(&archive, b"x").unwrap();
        std::fs::write(dir.join("Gomorrah Standalone 3.0.7z.meta"), "modID=1\nfileID=176777\n").unwrap(); // (the earlier one)
        let link = FileLink { game: "cyberpunk2077".into(), mod_id: 23_350, file_id: 176_781, key: None };
        let details = FileDetails {
            file_name: "Gomorrah Standalone 3.0.7z".into(),
            size_in_bytes: Some(1),
            name: Some("Gomorrah Standalone 3.0".into()),
            version: Some("3.0".into()),
        };
        write_notes(&archive, &link, &details).unwrap();
        let found = lookup::offline(&archive).unwrap();
        assert_eq!((found.mod_id, found.file_id), (23_350, Some(176_781)));
        assert_eq!(found.file_version.as_deref(), Some("3.0"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_was_cut_off_is_found_again() {
        let dir = tempfile::tempdir().unwrap();
        let part = |name: &str| dir.path().join(name);
        let link = FileLink { game: "witcher".into(), mod_id: 7, file_id: 70, key: None };
        let details =
            FileDetails { file_name: "a.zip".into(), size_in_bytes: None, name: Some("A".into()), version: None };
        for name in ["a.zip.part", "gone.zip.part"] {
            write_notes_as(&part(name), "", &link, &details, "size=100\n").unwrap();
        }
        std::fs::write(part("a.zip.part"), "1234").unwrap();
        std::fs::write(part("nobody knows.zip.part"), "1").unwrap();
        assert!(unfinished(dir.path(), "crimsondesert").unwrap().is_empty(), "another game's");
        let found = unfinished(dir.path(), "witcher").unwrap();
        assert_eq!(
            found.iter().map(|f| (f.file_id, f.have, f.size)).collect::<Vec<_>>(),
            [(link.file_id, 4, Some(100))]
        );
        assert!(!part("gone.zip.part.meta").exists(), "(its part is gone)");
        drop_part(&found[0].part).unwrap();
        assert!(!part("a.zip.part").exists() && !part("a.zip.part.meta").exists());
        assert!(unfinished(&part("no folder"), "witcher").unwrap().is_empty());
    }

    #[test]
    fn a_download_cut_short_goes_on_where_it_stopped() {
        static FILE: [u8; 100] = {
            let mut bytes = [0; 100];
            let mut i: u8 = 0;
            while i < 100 {
                bytes[i as usize] = i;
                i += 1;
            }
            bytes
        };
        let (url, heard) = server(&FILE);
        let dir = std::env::temp_dir().join(format!("stroma-download-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("file.zip.part");
        let client = Client::new().unwrap();
        let cancel = AtomicBool::new(false);
        let mut have = 0;
        let mut seen = Vec::new();
        let mut fetch_once = |have: &mut u64| {
            tauri::async_runtime::block_on(fetch(&client, &url, &part, have, Some(100), &cancel, &mut |d, t| {
                seen.push((d, t));
            }))
            .unwrap()
        };
        assert!(matches!(fetch_once(&mut have), Step::CutShort(_)));
        assert_eq!(have, 40);
        assert!(!heard.recv().unwrap().contains("range:"));
        assert!(matches!(fetch_once(&mut have), Step::Whole));
        assert_eq!(have, 100);
        assert!(heard.recv().unwrap().contains("range: bytes=40-"));
        assert_eq!(std::fs::read(&part).unwrap(), FILE);
        // (a server that sends the whole file again: written over, not added to)
        have = 40;
        assert!(matches!(fetch_once(&mut have), Step::Whole));
        assert_eq!(std::fs::read(&part).unwrap(), FILE);
        assert_eq!(seen.last(), Some(&(100, 100)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Not a test: gets files for the live tests (`tools/live/README.md`) with the signed-in account. `STROMA_GET`: a file
    /// with `game/mod/file` per line; `STROMA_GET_TO`: the folder, one in it per mod.
    #[tokio::test]
    #[ignore = "downloads from Nexus Mods, for the live tests"]
    async fn get_files() {
        let named = |name| std::path::PathBuf::from(std::env::var_os(name).expect(name));
        let (wanted, to) = (std::fs::read_to_string(named("STROMA_GET")).unwrap(), named("STROMA_GET_TO"));
        let nexus = crate::nexus::Nexus::new().unwrap();
        let credential = nexus.credential().await.unwrap();
        for line in wanted.lines() {
            let parts: Vec<&str> = line.split_whitespace().next().unwrap_or("").split('/').collect();
            let [game, mod_id, file_id] = parts[..] else { continue };
            let (game, of, file_id) = (game.into(), mod_id.parse().unwrap(), file_id.parse().unwrap());
            let link = FileLink { game, mod_id: of, file_id, key: None };
            let (folder, cancel) = (to.join(mod_id), AtomicBool::new(false));
            let done = file(nexus.client(), &credential, &link, &folder, &cancel, |_, _| {}).await;
            println!("{line}: {done:?}");
        }
    }
}
