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
}

/// The core's result type.
pub type Result<T> = std::result::Result<T, Error>;

/// Makes an I/O error carry what was being done and to which path: `fs::read(p).map_err(io("reading", p))?`.
pub fn io(action: &'static str, path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.into();
    move |source| Error::Io { action, path, source }
}
