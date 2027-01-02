//! Tools Stroma fetches instead of shipping, into `%APPDATA%\Stroma\Tools\` (#5): 7-Zip, which unpacks rar archives
//! (zip and 7z are built in), and the lists of games' own paths their plugins name ([`NameList`], #62).
//!
//! 7-Zip: Stroma takes `7z.exe`, `7z.dll` and 7-Zip's licence out of 7-Zip's own x64
//! installer, downloaded from 7-Zip's releases and checked against a pinned SHA-256; nothing of the installer is run
//! (it is a 7z archive behind a small exe, which Stroma reads itself). As MO2, which ships the same `7z.dll` for its
//! archives.
//!
//! When: right after setting up (any start without it, in the background), and when a rar archive is installed
//! without it. The status bar shows it meanwhile ("Setting up 7-Zip: Downloading (45%)", `progress.rs`).

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use stroma_game_api::packed::NameList;

use crate::error::{io, Error, Result};
use crate::progress;

/// 7-Zip's x64 installer: where it is and its SHA-256 (a new 7-Zip is a new pin, made by hand).
const SEVEN_ZIP_URL: &str = "https://github.com/ip7z/7zip/releases/download/26.06/7z2606-x64.exe";
const SEVEN_ZIP_SHA256: &str = "9b697f65ecc2d9b0152f5ee96d72dde522a7827690349d9307935dacf40f42ec";

/// What Stroma takes from it: the command-line 7-Zip, the library that holds its formats (rar's among them), and
/// its licence (which goes with them).
const SEVEN_ZIP_FILES: &[&str] = &["7z.exe", "7z.dll", "License.txt"];

/// The status bar's task while 7-Zip is fetched.
const TASK: &str = "7-zip";
const TITLE: &str = "Setting up 7-Zip";

/// The tools: where they go, and one fetch at a time.
pub struct Tools {
    /// `%APPDATA%\Stroma\Tools\`.
    pub(crate) folder: PathBuf,
    pub(crate) http: reqwest::Client,
    pub(crate) busy: tokio::sync::Mutex<()>,
}

impl Tools {
    /// The tools kept in `folder` (the user data's `Tools\`).
    pub fn new(folder: PathBuf) -> Result<Self> {
        let http = crate::net::client().map_err(|e| Error::seven_zip("starting", e.to_string()))?;
        Ok(Self { folder, http, busy: tokio::sync::Mutex::new(()) })
    }

    fn seven_zip_dir(&self) -> PathBuf {
        self.folder.join("7-Zip")
    }

    /// Whether 7-Zip is there.
    pub fn has_seven_zip(&self) -> bool {
        SEVEN_ZIP_FILES.iter().all(|f| self.seven_zip_dir().join(f).is_file())
    }

    /// 7-Zip's `7z.exe`, fetched first if it isn't there. [`Error::Stopped`] once `stop` is set: the next one who needs
    /// it fetches it anew.
    pub async fn seven_zip(&self, app: &AppHandle, stop: Option<&AtomicBool>) -> Result<PathBuf> {
        const LOOK_AGAIN: Duration = Duration::from_millis(100);
        let fetched = async {
            let _busy = self.busy.lock().await;
            if self.has_seven_zip() {
                return Ok(());
            }
            let _shown = Shown(app);
            progress::report(app, TASK, TITLE, Some("Downloading".into()));
            self.fetch_seven_zip(app).await
        };
        let stopped = async {
            while !stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
                tokio::time::sleep(LOOK_AGAIN).await;
            }
        };
        tokio::select! {
            result = fetched => result?,
            () = stopped => return Err(Error::Stopped),
        }
        Ok(self.seven_zip_dir().join("7z.exe"))
    }

    async fn fetch_seven_zip(&self, app: &AppHandle) -> Result<()> {
        let fail = |e: reqwest::Error| Error::seven_zip("downloading", e.without_url().to_string());
        let installer = crate::net::download(&self.http, SEVEN_ZIP_URL, |p| {
            progress::report(app, TASK, TITLE, Some(format!("Downloading ({p}%)")));
        })
        .await
        .map_err(fail)?;
        if format!("{:x}", Sha256::digest(&installer)) != SEVEN_ZIP_SHA256 {
            return Err(Error::seven_zip("checking the download", "it isn't the 7-Zip Stroma expects: it was deleted"));
        }
        progress::report(app, TASK, TITLE, Some("Installing".into()));
        let dir = self.seven_zip_dir();
        tauri::async_runtime::spawn_blocking(move || {
            let taken = take_files(&installer, SEVEN_ZIP_FILES).map_err(|e| Error::seven_zip("installing", e))?;
            std::fs::create_dir_all(&dir).map_err(io("create", &dir))?;
            for (name, bytes) in taken {
                crate::files::write_atomic(&dir.join(name), &bytes)?;
            }
            Ok::<_, Error>(())
        })
        .await
        .map_err(|e| Error::seven_zip("installing", e.to_string()))??;
        log::info!("7-Zip set up in {}", crate::error::shown(&self.seven_zip_dir()));
        Ok(())
    }
}

/// Setting up 7-Zip in the status bar, for as long as this is held.
struct Shown<'a>(&'a AppHandle);

impl Drop for Shown<'_> {
    fn drop(&mut self) {
        progress::done(self.0, TASK);
    }
}

// --- A game's list of its own paths (#62): fetched when the Conflicts view first needs it, kept as the zip it comes in
// (`Names\<its SHA-256's start>.zip`, 30 MB for Cyberpunk 2077 against 170 MB unpacked), and read through for the
// hashes asked, which are kept for the rest of the run.
impl Tools {
    /// Where `list` is kept.
    pub fn names_file(&self, list: &NameList) -> PathBuf {
        self.folder.join("Names").join(format!("{}.zip", &list.sha256[..16]))
    }

    /// Fetches `list` (for `game`, as the status bar names it) unless it is there.
    pub async fn fetch_names(&self, app: &AppHandle, game: &str, list: &NameList) -> Result<()> {
        let _busy = self.busy.lock().await;
        let file = self.names_file(list);
        if file.is_file() {
            return Ok(());
        }
        let tool = format!("{game}'s file names");
        let title = format!("Setting up {tool}");
        let task = "names";
        progress::report(app, task, &title, Some("Downloading".into()));
        let fetched = crate::net::download(&self.http, &list.url, |p| {
            progress::report(app, task, &title, Some(format!("Downloading ({p}%)")));
        })
        .await;
        progress::done(app, task);
        let bytes = fetched.map_err(|e| Error::tool(&tool, "downloading", e.without_url().to_string()))?;
        if format!("{:x}", Sha256::digest(&bytes)) != list.sha256 {
            return Err(Error::tool(
                &tool,
                "checking the download",
                "it isn't the list Stroma expects: it was dropped",
            ));
        }
        std::fs::create_dir_all(file.parent().unwrap_or(&self.folder)).map_err(io("create", &self.folder))?;
        crate::files::write_atomic(&file, &bytes)?;
        log::info!("{tool} set up in {} (from {})", crate::error::shown(&file), list.source);
        Ok(())
    }
}

// --- LOOT's masterlists (#116): `LOOT\<game>.yaml`, asked for again once a day when the Plugins view needs it. GitHub is told
// which one is there, so nothing is downloaded while it is the same.
impl Tools {
    /// The list from `url` for `game` (its app id), and why it couldn't be asked for again, when it couldn't. `again`: also
    /// when it was asked for within a day.
    ///
    /// # Errors
    /// There is none yet, and it can't be fetched.
    pub async fn masterlist(&self, url: &str, game: u32, again: bool) -> Result<(PathBuf, Option<String>)> {
        const TOOL: &str = "LOOT's list";
        const FRESH: Duration = Duration::from_hours(24);
        let _busy = self.busy.lock().await;
        let file = self.folder.join("LOOT").join(format!("{game}.yaml"));
        // (which list it is, by its address and the server's name for its version; written whenever it was asked for)
        let mark = file.with_extension("etag");
        // (one that can't be read is fetched whole, whatever the server says of its version)
        let is_whole = crate::loot::open(&file).is_ok();
        let known = std::fs::read_to_string(&mark).ok().filter(|_| is_whole);
        let tag = known.as_deref().and_then(|k| k.split_once('\n')).filter(|(of, _)| *of == url).map(|(_, tag)| tag);
        let asked = std::fs::metadata(&mark).and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
        if !again && tag.is_some() && asked.is_some_and(|ago| ago < FRESH) {
            return Ok((file, None));
        }
        let fetch = async {
            let mut request = self.http.get(url);
            if let Some(tag) = tag.filter(|tag| !tag.is_empty()) {
                request = request.header(reqwest::header::IF_NONE_MATCH, tag);
            }
            let response = request.send().await?.error_for_status()?;
            if response.status() == reqwest::StatusCode::NOT_MODIFIED {
                return Ok(None);
            }
            let tag = response.headers().get(reqwest::header::ETAG).and_then(|t| t.to_str().ok());
            let tag = tag.unwrap_or_default().to_owned();
            Ok::<_, reqwest::Error>(Some((response.text().await?, tag)))
        };
        let fetched = match fetch.await {
            Ok(Some((text, tag))) => match crate::loot::Masterlist::read(&text) {
                Ok(_) => Ok(Some((text, tag))),
                Err(why) => Err(format!("what came isn't the list: {why}")),
            },
            Ok(None) => Ok(None),
            Err(e) => Err(e.without_url().to_string()),
        };
        match fetched {
            Ok(new) => {
                let tag = new.as_ref().map_or(tag.unwrap_or_default(), |(_, tag)| tag);
                std::fs::create_dir_all(self.folder.join("LOOT")).map_err(io("create", &self.folder))?;
                if let Some((text, _)) = &new {
                    crate::files::write_atomic(&file, text.as_bytes())?;
                    log::info!("{TOOL} for {game} fetched ({} bytes)", text.len());
                }
                crate::files::write_atomic(&mark, format!("{url}\n{tag}").as_bytes())?;
                Ok((file, None))
            }
            Err(why) if is_whole => {
                log::warn!("{TOOL} for {game} not fetched, the one there stays: {why}");
                Ok((file, Some(why)))
            }
            Err(why) => Err(Error::tool(TOOL, "downloading", why)),
        }
    }
}

/// The names in the list at `file` (a zip with the list `member`: `path,hash` lines) of `hashes`; those it hasn't are
/// left out. A list that can't be read names nothing (logged).
pub fn names(file: &Path, member: &str, hashes: &[u64]) -> std::collections::HashMap<u64, String> {
    use std::collections::{HashMap, HashSet};
    use std::io::BufRead;
    use std::sync::{Mutex, PoisonError};

    /// Per list: the names found, and every hash looked for (the list was read for them).
    type Known = (HashMap<u64, String>, HashSet<u64>);
    static KNOWN: Mutex<Option<HashMap<PathBuf, Known>>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let (named, looked) = known.get_or_insert_with(HashMap::new).entry(file.to_owned()).or_default();
    let wanted: HashSet<u64> = hashes.iter().copied().filter(|h| !looked.contains(h)).collect();
    if !wanted.is_empty() {
        let mut read = || -> std::result::Result<(), String> {
            let zip = std::fs::File::open(file).map_err(|e| e.to_string())?;
            let mut zip = zip::ZipArchive::new(std::io::BufReader::new(zip)).map_err(|e| e.to_string())?;
            let mut list = std::io::BufReader::with_capacity(1 << 20, zip.by_name(member).map_err(|e| e.to_string())?);
            let mut line = Vec::new();
            let mut left = wanted.len();
            while left > 0 && list.read_until(b'\n', &mut line).map_err(|e| e.to_string())? > 0 {
                let text = line.trim_ascii_end();
                if let Some(at) = text.iter().rposition(|&b| b == b',') {
                    let hash = std::str::from_utf8(&text[at + 1..]).ok().and_then(|h| h.parse::<u64>().ok());
                    if let Some(hash) = hash.filter(|h| wanted.contains(h) && !named.contains_key(h)) {
                        named.insert(hash, String::from_utf8_lossy(&text[..at]).into_owned());
                        left -= 1;
                    }
                }
                line.clear();
            }
            Ok(())
        };
        match read() {
            Ok(()) => looked.extend(wanted),
            Err(e) => log::warn!("the list of file names {} can't be read: {e}", crate::error::shown(file)),
        }
    }
    hashes.iter().filter_map(|h| named.get(h).map(|n| (*h, n.clone()))).collect()
}

/// Starts the tools for this run: managed for the commands, and 7-Zip fetched in the background if it is missing (a
/// first start, or its folder removed).
pub fn start(app: &tauri::App, folder: PathBuf) {
    match Tools::new(folder) {
        Ok(tools) => {
            let missing = !tools.has_seven_zip();
            app.manage(tools);
            if missing {
                let app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = app.state::<Tools>().seven_zip(&app, None).await {
                        log::warn!("{} (tried again when a rar archive is installed)", e.log_line());
                    }
                });
            }
        }
        Err(e) => log::error!("no tools: {e}"),
    }
}

/// The 7z archive's start: `7z` and four bytes no exe stub begins with.
const SIGNATURE: &[u8] = b"7z\xBC\xAF\x27\x1C";

/// Takes the files `names` (at the archive's top) out of a 7z archive behind an exe, as a 7z installer is. Each
/// place the 7z signature appears is tried until one opens.
pub(crate) fn take_files(installer: &[u8], names: &[&str]) -> std::result::Result<Vec<(String, Vec<u8>)>, String> {
    let mut last = "no 7z archive in it".to_owned();
    for start in installer.windows(SIGNATURE.len()).enumerate().filter(|(_, w)| *w == SIGNATURE).map(|(i, _)| i) {
        let reader =
            sevenz_rust2::ArchiveReader::new(Cursor::new(&installer[start..]), sevenz_rust2::Password::empty());
        let mut reader = match reader {
            Ok(r) => r,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        let mut taken = Vec::new();
        reader
            .for_each_entries(|entry, data| {
                if let Some(name) = names.iter().find(|n| **n == entry.name()) {
                    let mut bytes = Vec::new();
                    data.read_to_end(&mut bytes)?;
                    taken.push(((*name).to_owned(), bytes));
                }
                Ok(taken.len() < names.len())
            })
            .map_err(|e| e.to_string())?;
        return match names.iter().find(|n| !taken.iter().any(|(t, _)| t == *n)) {
            Some(missing) => Err(format!("{missing} isn't in it")),
            None => Ok(taken),
        };
    }
    Err(last)
}

/// Unpacks `archive` into `into` with 7-Zip's `7z.exe` (`seven_zip`), without a window; `stop` ends it. A
/// password-protected archive fails (nothing asks for its password).
pub fn extract(seven_zip: &Path, archive: &Path, into: &Path, stop: Option<&AtomicBool>) -> Result<()> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const LOOK_AGAIN: Duration = Duration::from_millis(50);

    let name = archive.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let action = || format!("unpacking \"{name}\"");
    let failed = |e: std::io::Error| Error::seven_zip(action(), e.to_string());
    let mut child = std::process::Command::new(seven_zip)
        .args(["x", "-y", "-bso0", "-bsp0", "-sccUTF-8"])
        .arg(format!("-o{}", into.display()))
        .arg("--") // (the archive's name is never read as a switch)
        .arg(archive)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(failed)?;
    // (read as it comes: with its pipe full it would wait forever)
    let said = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut said = Vec::new();
            let _ = pipe.read_to_end(&mut said);
            said
        })
    });
    let status = loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            break status;
        }
        if stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
            // (waited for: its files can only be deleted once it is gone)
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::seven_zip(action(), "cancelled"));
        }
        std::thread::sleep(LOOK_AGAIN);
    };
    // (7-Zip's exit codes: 0 done, 1 done with warnings, 2 and up failed)
    let said = said.and_then(|s| s.join().ok()).unwrap_or_default();
    let said = String::from_utf8_lossy(&said);
    let said = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    match status.code() {
        Some(0) => Ok(()),
        Some(1) => {
            log::warn!("7-Zip, {}: {said}", action());
            Ok(())
        }
        code => Err(Error::seven_zip(
            action(),
            if said.is_empty() { format!("it stopped with code {}", code.unwrap_or(-1)) } else { said },
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 7z archive behind bytes standing in for the installer's exe, the signature among them once.
    fn installer(files: &[(&str, &str)]) -> Vec<u8> {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        std::fs::create_dir(&src).unwrap();
        for (name, text) in files {
            std::fs::write(src.join(name), text).unwrap();
        }
        let archive = dir.path().join("a.7z");
        sevenz_rust2::compress_to_path(&src, &archive).unwrap();
        let mut bytes = b"MZ stub ".to_vec();
        bytes.extend_from_slice(SIGNATURE);
        bytes.extend_from_slice(b" not an archive ");
        bytes.extend(std::fs::read(archive).unwrap());
        bytes
    }

    #[test]
    fn takes_the_named_files_out_of_an_installer() {
        let bytes = installer(&[("7z.exe", "exe"), ("7z.dll", "dll"), ("License.txt", "lgpl"), ("7zFM.exe", "fm")]);
        let mut taken = take_files(&bytes, SEVEN_ZIP_FILES).unwrap();
        taken.sort();
        let names: Vec<_> = taken.iter().map(|(n, b)| (n.as_str(), String::from_utf8_lossy(b).into_owned())).collect();
        assert_eq!(names, [("7z.dll", "dll".into()), ("7z.exe", "exe".into()), ("License.txt", "lgpl".into())]);
    }

    #[test]
    fn names_come_from_the_list_and_a_name_it_lacks_stays_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("names.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
        zip.start_file("paths.csv", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut zip, b"base\\a.mesh,11\r\nbase\\b.xbm,22\r\nbroken line\r\n").unwrap();
        zip.finish().unwrap();
        let found = names(&file, "paths.csv", &[22, 33]);
        assert_eq!(found.into_iter().collect::<Vec<_>>(), [(22, "base\\b.xbm".to_owned())]);
        // (asked again: from what was kept, the list read only for the new hash)
        assert_eq!(names(&file, "paths.csv", &[11, 22]).len(), 2);
    }

    #[test]
    fn a_missing_file_or_no_archive_fails() {
        let bytes = installer(&[("7z.exe", "exe"), ("License.txt", "lgpl")]);
        assert_eq!(take_files(&bytes, SEVEN_ZIP_FILES).unwrap_err(), "7z.dll isn't in it");
        assert!(take_files(b"MZ just an exe", SEVEN_ZIP_FILES).is_err());
    }
}
