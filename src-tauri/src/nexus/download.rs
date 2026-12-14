//! Downloading a mod's file from Nexus Mods (#10): the file's download links (`download_link.json`, with the key a
//! "Mod Manager Download" link carries; Premium accounts may leave it out), the first one (Nexus lists its preferred
//! server first) streamed into the game's downloads folder as `<name>.part` and renamed once whole, so a half file
//! never looks like a download. The name is the file's own (`file_name` in the file's details: the links end in an
//! id now), which carries the mod's id and version as Nexus names files: the Downloads view and the install read
//! them from it, offline.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Deserialize;

use super::client::{Client, Credential};
use super::config;
use super::nxm::FileLink;
use crate::error::{io, Error, Result};

/// A file's details (`/v1/games/<game>/mods/<mod>/files/<file>.json`): its name is what matters here.
#[derive(Debug, Deserialize)]
struct FileDetails {
    file_name: String,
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
    /// Cancelled: nothing kept.
    Cancelled,
}

/// Downloads the file of `link` into `dir`, telling `progress` the bytes so far and in all; `cancel` stops it (the
/// part written is removed).
///
/// # Errors
///
/// When Nexus refuses (an expired key, a free account without one), can't be reached, or the folder can't be written.
pub async fn file(
    client: &Client,
    credential: &Credential,
    link: &FileLink,
    dir: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<Done> {
    use futures_util::StreamExt as _;
    use std::io::Write as _;

    const ACTION: &str = "downloading a file";
    let details = format!("{}/v1/games/{}/mods/{}/files/{}.json", config::API, link.game, link.mod_id, link.file_id);
    let details: FileDetails = client.get_json(ACTION, &details, Some(credential)).await?;
    let name = crate::files::FolderName::new(&details.file_name)
        .map_err(|_| Error::nexus(ACTION, format!("a file name Windows can't take: {}", details.file_name)))?
        .to_string();
    let url = format!("{}{}", config::API, link.download_link_path());
    let mirrors: Vec<Mirror> = client.get_json(ACTION, &url, Some(credential)).await?;
    let mirror = mirrors.first().ok_or_else(|| Error::nexus(ACTION, "no download link for the file"))?;
    let to = dir.join(&name);
    let part = dir.join(format!("{name}.part"));
    std::fs::create_dir_all(dir).map_err(io("create", dir))?;
    let response = client.get_stream(ACTION, &mirror.uri).await?;
    let total = response.content_length().unwrap_or(0);
    let mut out = std::fs::File::create(&part).map_err(io("create", &part))?;
    let mut stream = response.bytes_stream();
    let mut done = 0;
    let written = async {
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let chunk = chunk.map_err(|e| Error::nexus(ACTION, e.to_string()))?;
            out.write_all(&chunk).map_err(io("write", &part))?;
            done += chunk.len() as u64;
            progress(done, total);
        }
        out.flush().map_err(io("write", &part))?;
        Ok(true)
    }
    .await;
    drop(out);
    match written {
        Ok(true) => {
            std::fs::rename(&part, &to).map_err(io("save", &to))?;
            Ok(Done::Saved(to))
        }
        Ok(false) => {
            let _ = std::fs::remove_file(&part);
            Ok(Done::Cancelled)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}
