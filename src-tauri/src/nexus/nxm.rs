//! "Mod Manager Download" links: the site's button opens `nxm://<game>/mods/<mod>/files/<file>?key=..&expires=..`
//! in the registered mod manager. The key and expiry let a free account download that one file; Premium accounts
//! may download without them. Collection links (`nxm://<game>/collections/<slug>/revisions/<n>`) are read too, for
//! later.

use crate::error::{Error, Result};

/// What a link points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// One file of a mod.
    File(FileLink),
    /// A collection's revision.
    Collection {
        /// The game's domain name.
        game: String,
        /// The collection's slug.
        slug: String,
        /// The revision.
        revision: u64,
    },
}

/// A mod file link.
#[derive(Clone, PartialEq, Eq)]
pub struct FileLink {
    /// The game's domain name on Nexus (`crimsondesert`).
    pub game: String,
    /// The mod's id.
    pub mod_id: u64,
    /// The file's id.
    pub file_id: u64,
    /// The download key and its expiry (free accounts), if the link has them.
    pub key: Option<(String, u64)>,
}

impl std::fmt::Debug for FileLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileLink")
            .field("game", &self.game)
            .field("mod_id", &self.mod_id)
            .field("file_id", &self.file_id)
            .field("key", &self.key.as_ref().map(|_| "..")) // (never the key)
            .finish()
    }
}

impl FileLink {
    /// The API path of this file's download links (with the key when the link has one).
    pub fn download_link_path(&self) -> String {
        let base = format!("/v1/games/{}/mods/{}/files/{}/download_link.json", self.game, self.mod_id, self.file_id);
        match &self.key {
            Some((key, expires)) => {
                let query: String = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("key", key)
                    .append_pair("expires", &expires.to_string())
                    .finish();
                format!("{base}?{query}")
            }
            None => base,
        }
    }
}

/// Reads a link.
///
/// # Errors
///
/// When it isn't an `nxm://` link of a known shape.
pub fn parse(link: &str) -> Result<Link> {
    let bad = |why: &str| Error::nexus("reading a download link", why.to_owned());
    let url = url::Url::parse(link.trim()).map_err(|_| bad("not a link"))?;
    if url.scheme() != "nxm" {
        return Err(bad("not an nxm:// link"));
    }
    // (a name, as Nexus's domain names and slugs are: it goes into the API's path, which `..` or `%2e` would steer)
    let name = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let game = url.host_str().filter(|g| name(g)).ok_or_else(|| bad("no game"))?.to_ascii_lowercase();
    let parts: Vec<&str> = url.path_segments().map_or_default(|s| s.filter(|p| !p.is_empty()).collect());
    let number = |s: &str| s.parse::<u64>().map_err(|_| bad("a number that isn't one"));
    match parts.as_slice() {
        ["mods", mod_id, "files", file_id] => {
            let get = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
            let key = match (get("key"), get("expires")) {
                (Some(key), Some(expires)) if !key.is_empty() => Some((key, number(&expires)?)),
                _ => None,
            };
            Ok(Link::File(FileLink { game, mod_id: number(mod_id)?, file_id: number(file_id)?, key }))
        }
        ["collections", slug, "revisions", revision] if name(slug) => {
            Ok(Link::Collection { game, slug: (*slug).to_owned(), revision: number(revision)? })
        }
        _ => Err(bad("a link Stroma doesn't know")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_free_accounts_file_link() {
        let link =
            parse("nxm://crimsondesert/mods/4029/files/8302437?key=Ab-1&expires=1795000000&user_id=5").expect("a link");
        let Link::File(file) = link else { panic!("a file link") };
        assert_eq!((file.game.as_str(), file.mod_id, file.file_id), ("crimsondesert", 4029, 8_302_437));
        assert_eq!(file.key, Some(("Ab-1".to_owned(), 1_795_000_000)));
        assert_eq!(
            file.download_link_path(),
            "/v1/games/crimsondesert/mods/4029/files/8302437/download_link.json?key=Ab-1&expires=1795000000"
        );
        assert!(!format!("{file:?}").contains("Ab-1"));
    }

    #[test]
    fn a_premium_link_and_a_collection() {
        let Link::File(file) = parse("nxm://CrimsonDesert/mods/1/files/2").expect("a link") else { panic!("file") };
        assert_eq!((file.game.as_str(), file.key), ("crimsondesert", None));
        assert_eq!(
            parse("nxm://crimsondesert/collections/abc123/revisions/4").expect("a link"),
            Link::Collection { game: "crimsondesert".into(), slug: "abc123".into(), revision: 4 }
        );
    }

    #[test]
    fn refuses_what_isnt_one() {
        for link in [
            "https://nexusmods.com",
            "nxm://crimsondesert/mods/x/files/2",
            "nxm://crimsondesert/other",
            "nxm:",
            // (names that would steer the API's path)
            "nxm://../mods/1/files/2",
            "nxm://%2e%2e/mods/1/files/2",
            "nxm://crimsondesert/collections/%2e%2e/revisions/1",
            "nxm://crimsondesert/collections/a%2Fb/revisions/1",
        ] {
            assert!(parse(link).is_err(), "{link}");
        }
    }
}
