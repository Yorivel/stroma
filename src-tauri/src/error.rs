//! The core's error type. Every error names the file or thing it is about, so a log line or a message to the user
//! says what failed and where without more context.

use std::path::PathBuf;

/// Something the core couldn't do.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Reading or writing a file or folder failed.
    #[error("{action} {path}: {source}")]
    Io {
        /// What was being done ("reading", "creating", ...).
        action: &'static str,
        /// The file or folder.
        path: PathBuf,
        /// What the system said.
        #[source]
        source: std::io::Error,
    },

    /// A file Stroma wrote (or a person edited) isn't valid TOML of the expected shape.
    #[error("{path} isn't readable: {message}")]
    Parse {
        /// The file.
        path: PathBuf,
        /// What is wrong, from the TOML reader.
        message: String,
    },

    /// A file the user edits (Settings.toml) has a mistake: Stroma won't write over it until it is fixed (VS Code's
    /// "Unable to write into user settings").
    #[error("{path} has a mistake ({message}), so Stroma leaves it as it is: fix it, then try again")]
    Broken {
        /// The file.
        path: PathBuf,
        /// What is wrong, from the TOML reader.
        message: String,
    },

    /// A value couldn't be turned into its file's text (a bug: every value Stroma writes has a TOML form).
    #[error("{path} can't be written: {message}")]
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
        reason: &'static str,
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

    /// Something with Nexus Mods failed: the sign-in, a request, the credential store, or a link.
    #[error("Nexus Mods, {action}: {reason}")]
    Nexus {
        /// What was being done ("signing in", "reading the account", ...).
        action: &'static str,
        /// Why it failed (never a token, key or address with one).
        reason: String,
    },

    /// Stroma couldn't set up its workspace (its folder next to Stroma.exe), so there is nothing to work on.
    #[error("Stroma has no workspace: {reason}")]
    NoWorkspace {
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

    /// [`Error::Refused`].
    pub fn refused(what: &'static str, name: impl Into<String>, reason: &'static str) -> Self {
        Self::Refused { what, name: name.into(), reason }
    }
}

/// The core's result type.
pub type Result<T> = std::result::Result<T, Error>;

/// Makes an I/O error carry what was being done and to which path: `fs::read(p).map_err(io("reading", p))?`.
pub fn io(action: &'static str, path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.into();
    move |source| Error::Io { action, path, source }
}
