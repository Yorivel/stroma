//! The backups made on this PC (Back Up..., `crate::backup`): a `.zip` goes where the user says, so where that was is
//! noted for the Storage page (`User\Backups.toml`). One that was moved or deleted since stays listed as not found, until
//! the user takes it off the list; nothing here touches the file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::files::{same_name, Document};

/// The list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Backups {
    /// The backups, the newest first.
    pub backup: Vec<Backup>,
}

/// A backup made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Backup {
    /// The `.zip`.
    pub file: String,
    /// The game's name.
    pub game: String,
    /// The library it was in, by its id.
    pub library: String,
    /// When it was made, in seconds since 1970.
    pub made: u64,
}

impl Backups {
    /// Adds backups just made, each in place of an older one in the same file.
    pub fn note(path: &Path, made: Vec<Backup>) -> Result<()> {
        let mut list = Self::read_to_change(path)?;
        list.backup.retain(|b| !made.iter().any(|m| same_name(&m.file, &b.file)));
        list.backup.splice(0..0, made);
        list.write(path)
    }

    /// Takes `file` off the list.
    pub fn forget(path: &Path, file: &str) -> Result<()> {
        let mut list = Self::read_to_change(path)?;
        list.backup.retain(|b| !same_name(&b.file, file));
        list.write(path)
    }
}

impl Document for Backups {
    const HEADER: &'static str =
        "Where the backups made with Back Up... went, for the Storage page. Safe to delete: the
backups themselves stay where they are.";
    const NOTES: &'static [(&'static str, &'static str)] = &[("made", "In seconds since 1970.")];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_is_listed_once_until_it_is_taken_off() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Backups.toml");
        let made = |file: &str, made| Backup { file: file.into(), game: "G".into(), library: "L".into(), made };
        Backups::note(&path, vec![made("D:\\a.zip", 1)]).unwrap();
        Backups::note(&path, vec![made("D:\\b.zip", 2), made("d:\\A.zip", 2)]).unwrap();
        let files = |path| Backups::read_or_default(path).backup.into_iter().map(|b| b.file).collect::<Vec<_>>();
        assert_eq!(files(&path), ["D:\\b.zip", "d:\\A.zip"]);
        Backups::forget(&path, "D:\\B.zip").unwrap();
        assert_eq!(files(&path), ["d:\\A.zip"]);
    }
}
