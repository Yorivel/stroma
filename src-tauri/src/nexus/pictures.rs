//! The small pictures of mod pages, for installed mods that have none of their own (#157: mods from another manager). Each
//! is loaded once, when the interface shows the mod, and kept in the cache folder by game and page. Whether a page is adult
//! is part of its file's name, so that it stays hidden without asking Nexus again.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use super::{lock, Nexus};
use crate::error::{io, Error, Result};

/// How many pictures are loaded at once.
const AT_ONCE: usize = 6;
/// How long pages are gathered before Nexus is asked for all of them in one request.
const GATHER: Duration = Duration::from_millis(60);

/// What is being asked and loaded now.
pub(super) struct Loading {
    /// The pages wanted that weren't read this run, by game and page id.
    wanted: Mutex<BTreeSet<(String, u64)>>,
    asking: tokio::sync::Mutex<()>,
    places: tokio::sync::Semaphore,
    /// One for all of them, so that they share their connections.
    client: OnceLock<reqwest::Client>,
}

impl Default for Loading {
    fn default() -> Self {
        Self {
            wanted: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
            places: tokio::sync::Semaphore::new(AT_ONCE),
            client: OnceLock::new(),
        }
    }
}

/// The file of page `id`'s picture in `folder`.
fn file_of(folder: &Path, id: u64, adult: bool) -> PathBuf {
    folder.join(if adult { format!("{id} adult") } else { id.to_string() })
}

/// The picture kept of page `id`: empty for an adult one that may not show (`adult`), None when there is none.
fn kept(folder: &Path, id: u64, adult: bool) -> Result<Option<Vec<u8>>> {
    if file_of(folder, id, true).is_file() && !adult {
        return Ok(Some(Vec::new()));
    }
    for file in [file_of(folder, id, true), file_of(folder, id, false)] {
        match std::fs::read(&file) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(io("read", file)(e)),
        }
    }
    Ok(None)
}

/// Whether these are a picture's bytes, not the page of an error (JPEG, PNG, GIF, WebP, AVIF).
fn is_picture(bytes: &[u8]) -> bool {
    let at = |from: usize, mark: &[u8]| bytes.get(from..from + mark.len()) == Some(mark);
    at(0, b"\xff\xd8\xff") || at(0, b"\x89PNG") || at(0, b"GIF8") || at(8, b"WEBP") || at(4, b"ftypavi")
}

impl Nexus {
    /// Page `id`'s small picture, from the copy in `folder` or else from Nexus Mods. Empty when the page has none, or is
    /// adult and those may not show (`adult`).
    ///
    /// # Errors
    ///
    /// When Nexus can't be reached or doesn't answer for the page.
    pub async fn page_picture(&self, folder: &Path, domain: &str, id: u64, adult: bool) -> Result<Vec<u8>> {
        if let Some(bytes) = kept(folder, id, adult)? {
            return Ok(bytes);
        }
        let page = self.page_gathered(domain, id).await?;
        let Some(url) = page.thumbnail_url.filter(|url| url.starts_with("https://") && (adult || !page.adult)) else {
            return Ok(Vec::new());
        };
        let failed = |why: String| Error::refused("Picture", page.name.as_str(), why);
        let _place = self.pictures.places.acquire().await.map_err(|e| failed(e.to_string()))?;
        // (another file of the same page may have brought it meanwhile)
        if let Some(bytes) = kept(folder, id, adult)? {
            return Ok(bytes);
        }
        let client = if let Some(client) = self.pictures.client.get() {
            client
        } else {
            let new = crate::net::client().map_err(|e| failed(e.to_string()))?;
            self.pictures.client.get_or_init(|| new)
        };
        let bytes =
            crate::net::download(client, &url, |_| {}).await.map_err(|e| failed(e.without_url().to_string()))?;
        if !is_picture(&bytes) {
            return Err(failed("what came isn't a picture".into()));
        }
        // (it shows all the same when it can't be kept)
        if let Err(e) = crate::files::write_atomic(&file_of(folder, id, page.adult), &bytes) {
            log::warn!("{}", e.log_line());
        }
        Ok(bytes)
    }

    /// Page `id`, asked of Nexus together with the others wanted at the same moment.
    async fn page_gathered(&self, domain: &str, id: u64) -> Result<super::pages::Page> {
        let known = || lock(&self.pages).get(&(domain.to_owned(), id)).cloned();
        if let Some(page) = known() {
            return Ok(page);
        }
        lock(&self.pictures.wanted).insert((domain.to_owned(), id));
        let turn = self.pictures.asking.lock().await;
        if lock(&self.pictures.wanted).contains(&(domain.to_owned(), id)) {
            tokio::time::sleep(GATHER).await;
            let ids: Vec<u64> = {
                let mut wanted = lock(&self.pictures.wanted);
                let ids = wanted.iter().filter(|(of, _)| of == domain).map(|(_, id)| *id).collect();
                wanted.retain(|(of, _)| of != domain);
                ids
            };
            self.pages(domain, &ids, false).await?;
        }
        drop(turn);
        known().ok_or_else(|| Error::refused("Nexus Mods page", id.to_string(), "Nexus Mods gave no answer for it"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_picture_is_found_and_an_adult_one_only_when_it_may_show() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        assert_eq!(kept(folder, 1, true).unwrap(), None);
        std::fs::write(file_of(folder, 1, false), b"plain").unwrap();
        std::fs::write(file_of(folder, 2, true), b"adult").unwrap();
        assert_eq!(kept(folder, 1, false).unwrap().unwrap(), b"plain");
        assert_eq!(kept(folder, 2, false).unwrap().unwrap(), b"", "hidden, and not asked for again");
        assert_eq!(kept(folder, 2, true).unwrap().unwrap(), b"adult");
    }

    #[test]
    fn an_error_page_is_no_picture() {
        assert!(is_picture(b"\xff\xd8\xff\xe0rest") && is_picture(b"RIFF1234WEBPVP8 ") && is_picture(b"\x89PNG\r\n"));
        assert!(!is_picture(b"<!DOCTYPE html>") && !is_picture(b"") && !is_picture(b"RIFF"));
    }
}
