//! The core's error type. Every error names the file or thing it is about, so a log line or a message to the user
//! says what failed and where without more context. How they read (CONTRIBUTING.md, "Errors and feedback"): a phrase
//! starting in lower case (the interface capitalises it when it shows one), files named from the folder Stroma.exe is
//! in ([`shown`]), the system's reason without its error number (that goes to the log: [`Error::log_line`]).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Something the core couldn't do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Reading or writing a file or folder failed.
    #[error("couldn't {action} {}: {}", shown(.path), reason(.source))]
    Io {
        /// What was being done ("read", "create", ...).
        action: &'static str,
        /// The file or folder.
        path: PathBuf,
        /// What the system said.
        #[source]
        source: std::io::Error,
    },

    /// The user stopped it: nothing failed.
    #[error("stopped")]
    Stopped,

    /// The Recycle Bin doesn't take a file or folder: too large for it, a drive without one (a network's), or something
    /// has it open. The interface offers to delete it for good (`files::allow_for_good`).
    #[error("couldn't move {} to the Recycle Bin: {reason}", shown(.path))]
    BinRefused {
        /// The file or folder.
        path: PathBuf,
        /// What Windows said.
        reason: String,
    },

    /// A file Stroma wrote (or a person edited) isn't valid TOML of the expected shape.
    #[error("{} isn't readable: {message}", shown(.path))]
    Parse {
        /// The file.
        path: PathBuf,
        /// What is wrong, from the TOML reader.
        message: String,
    },

    /// A file the user edits (Settings.toml) has a mistake: Stroma won't write over it until it is fixed (VS Code's
    /// "Unable to write into user settings").
    #[error("{} has a mistake ({message}), so Stroma leaves it as it is: fix it, then try again", shown(.path))]
    Broken {
        /// The file.
        path: PathBuf,
        /// What is wrong, from the TOML reader.
        message: String,
    },

    /// A value couldn't be turned into its file's text (a bug: every value Stroma writes has a TOML form).
    #[error("{} can't be written: {message}", shown(.path))]
    Serialize {
        /// The file.
        path: PathBuf,
        /// What the TOML writer said.
        message: String,
    },

    /// A name can't be used as a folder name on Windows (or is empty).
    #[error("\"{name}\" can't be used as a name: {reason}")]
    InvalidName {
        /// The name asked for.
        name: String,
        /// Why not.
        reason: &'static str,
    },

    /// Something with that name already exists.
    #[error("{what} \"{name}\" already exists")]
    Exists {
        /// What kind of thing ("profile", "separator", ...).
        what: &'static str,
        /// Its name.
        name: String,
    },

    /// Something by that name isn't there.
    #[error("{what} \"{name}\" doesn't exist")]
    NotFound {
        /// What kind of thing.
        what: &'static str,
        /// Its name.
        name: String,
    },

    /// The thing exists, but what was asked can't be done to it.
    #[error("{what} \"{name}\": {reason}")]
    Refused {
        /// What kind of thing.
        what: &'static str,
        /// Its name.
        name: String,
        /// Why not.
        reason: String,
    },

    /// A file given to install that isn't an archive Stroma installs.
    #[error("\"{name}\" isn't a mod archive: Stroma installs mods from {archives}")]
    NotAnArchive {
        /// Its file name.
        name: String,
        /// The kinds it does install (".zip and .7z archives").
        archives: String,
    },

    /// A position past the end of a list.
    #[error("can't move entry {from} to {to}: the list has {len}")]
    OutOfRange {
        /// The position moved from.
        from: usize,
        /// The position moved to.
        to: usize,
        /// The list's length.
        len: usize,
    },

    /// A separator moved in among another separator's mods (it would take them over).
    #[error("can't move separator {label} in among another separator's mods: drop it above a separator or at the end")]
    SplitsGroup {
        /// The separator moved.
        label: String,
    },

    /// Something with Nexus Mods failed: the sign-in, a request, the credential store, or a link.
    #[error("Nexus Mods, {action}: {reason}")]
    Nexus {
        /// What was being done ("signing in", "reading the account", ...).
        action: &'static str,
        /// Why it failed (never a token, key or address with one).
        reason: String,
    },

    /// Looking for, downloading or applying an update failed.
    #[error("Updates, {action}: {reason}")]
    Update {
        /// What was being done ("checking", "downloading", ...).
        action: &'static str,
        /// Why it failed.
        reason: String,
    },

    /// Setting up or using a tool Stroma fetches (`tools.rs`: 7-Zip, a game's list of paths) failed.
    #[error("{tool}, {action}: {reason}")]
    Tool {
        /// Which ("7-Zip").
        tool: String,
        /// What was being done ("downloading", "unpacking \"Mod.rar\"", ...).
        action: String,
        /// Why it failed.
        reason: String,
    },

    /// Stroma couldn't set up its data folder (`%APPDATA%\\Stroma`), so there is nothing to work on.
    #[error("Stroma has no data folder: {reason}")]
    NoUserData {
        /// Why, from when it started.
        reason: String,
    },
}

impl Error {
    /// [`Error::NotFound`].
    pub fn not_found(what: &'static str, name: impl Into<String>) -> Self {
        Self::NotFound { what, name: name.into() }
    }

    /// [`Error::Exists`].
    pub fn exists(what: &'static str, name: impl Into<String>) -> Self {
        Self::Exists { what, name: name.into() }
    }

    /// [`Error::InvalidName`].
    pub fn invalid_name(name: impl Into<String>, reason: &'static str) -> Self {
        Self::InvalidName { name: name.into(), reason }
    }

    /// [`Error::Nexus`].
    pub fn nexus(action: &'static str, reason: impl Into<String>) -> Self {
        Self::Nexus { action, reason: reason.into() }
    }

    /// [`Error::Update`].
    pub fn update(action: &'static str, reason: impl Into<String>) -> Self {
        Self::Update { action, reason: reason.into() }
    }

    /// [`Error::Tool`], for 7-Zip.
    pub fn seven_zip(action: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::tool("7-Zip", action, reason)
    }

    /// [`Error::Tool`].
    pub fn tool(tool: impl Into<String>, action: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Tool { tool: tool.into(), action: action.into(), reason: reason.into() }
    }

    /// [`Error::Refused`].
    pub fn refused(what: &'static str, name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Refused { what, name: name.into(), reason: reason.into() }
    }

    /// How bad it is, for the log (CONTRIBUTING.md, "Logging"): `Error` when something the user asked for didn't
    /// happen because something failed (a file not written), `Warn` for a service that failed (Nexus Mods), `Info` for
    /// a request refused as it should be (a name taken, the only profile).
    pub fn level(&self) -> log::Level {
        match self {
            Self::Io { .. }
            | Self::Parse { .. }
            | Self::BinRefused { .. }
            | Self::Broken { .. }
            | Self::Serialize { .. }
            | Self::NoUserData { .. } => log::Level::Error,
            Self::Nexus { .. } | Self::Update { .. } | Self::Tool { .. } => log::Level::Warn,
            Self::Stopped
            | Self::InvalidName { .. }
            | Self::Exists { .. }
            | Self::NotFound { .. }
            | Self::Refused { .. }
            | Self::NotAnArchive { .. }
            | Self::OutOfRange { .. }
            | Self::SplitsGroup { .. } => log::Level::Info,
        }
    }

    /// The error as the log has it: its message, with the system's error number when there is one (for reports).
    pub fn log_line(&self) -> String {
        match self {
            Self::Io { source, .. } => match source.raw_os_error() {
                Some(code) => format!("{self} (os error {code})"),
                None => self.to_string(),
            },
            _ => self.to_string(),
        }
    }
}

/// The folder that holds the user data folder, set once it is found ([`set_root`]): its files are named from it.
static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Files in messages are named from the folder that holds the user data folder `root`, from now on, so they start with
/// its name (`Stroma\User\Settings.toml`); a library's files are named whole (`D:\StromaLibrary\Crimson Desert\...`).
pub fn set_root(root: &Path) {
    let _ = ROOT.set(root.parent().unwrap_or(root).to_owned()); // (once: a second one doesn't happen in a run)
}

/// A path as messages show it: from the folder that holds the user data folder when it is inside it, else whole (a game's
/// folder).
pub fn shown(path: &Path) -> String {
    ROOT.get().and_then(|root| path.strip_prefix(root).ok()).unwrap_or(path).display().to_string()
}

/// The system's reason, without the " (os error 5)" Windows adds ([`Error::log_line`] keeps it).
fn reason(source: &std::io::Error) -> String {
    let text = source.to_string();
    match text.rfind(" (os error ") {
        Some(at) => text[..at].trim_end().to_owned(),
        None => text,
    }
}

/// The core's result type.
pub type Result<T> = std::result::Result<T, Error>;

impl From<stroma_game_api::Error> for Error {
    /// A game plugin's error, as the core's own.
    fn from(e: stroma_game_api::Error) -> Self {
        match e {
            stroma_game_api::Error::Io { action, path, source } => Self::Io { action, path, source },
            stroma_game_api::Error::Refused { what, name, reason } => Self::Refused { what, name, reason },
            stroma_game_api::Error::Stopped => Self::Stopped,
        }
    }
}

/// Makes an I/O error carry what was being done and to which path: `fs::read(p).map_err(io("read", p))?`.
pub fn io(action: &'static str, path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.into();
    move |source| Error::Io { action, path, source }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_io_error_reads_plainly_and_the_log_keeps_the_number() {
        let path = std::env::temp_dir().join("Stroma").join("User").join("Settings.toml");
        set_root(&std::env::temp_dir().join("Stroma"));
        let e = io("write", &path)(std::io::Error::from_raw_os_error(5));
        let shown = e.to_string();
        assert!(shown.starts_with(r"couldn't write Stroma\User\Settings.toml: "), "{shown}");
        assert!(!shown.contains("os error"), "{shown}");
        assert!(e.log_line().ends_with("(os error 5)"), "{}", e.log_line());
        assert_eq!(e.level(), log::Level::Error);
        assert_eq!(Error::exists("profile", "Default").level(), log::Level::Info);
    }
}
