//! The one error type.

use std::io;
use std::path::PathBuf;

/// Everything that can go wrong in attic.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AtticError {
    /// A file system call on `path` failed.
    #[error("{path}: {source}")]
    Io {
        /// The path the call was about.
        path: PathBuf,
        /// What the OS said.
        source: io::Error,
    },
    /// The database failed or holds something this build cannot read.
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    /// The database was written by a newer attic.
    #[error(
        "the database is from a newer attic (schema {found}, this build reads up to {supported})"
    )]
    DbTooNew {
        /// The schema version found.
        found: i64,
        /// The newest version this build reads.
        supported: i64,
    },
    /// The config file is invalid.
    #[error("{path}: {message}")]
    Config {
        /// The config file.
        path: PathBuf,
        /// What is wrong with it.
        message: String,
    },
    /// Moving `path` to the Trash failed.
    #[error("could not move {path} to the Trash: {message}")]
    Trash {
        /// The path that stayed put.
        path: PathBuf,
        /// Why.
        message: String,
    },
    /// Deleting `path` for good was refused before anything was touched.
    #[error("attic will not delete {path} for good: {reason}")]
    Refused {
        /// The path that stayed put.
        path: PathBuf,
        /// Why.
        reason: String,
    },
    /// An external command (`launchctl`, `osascript`, ...) failed.
    #[error("{program}: {message}")]
    Command {
        /// The program run.
        program: String,
        /// Its error or stderr.
        message: String,
    },
}

/// `Result` with [`AtticError`].
pub type Result<T> = std::result::Result<T, AtticError>;

impl AtticError {
    /// An [`AtticError::Io`] for `path`.
    pub fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        AtticError::Io {
            path: path.into(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_path_and_the_reason() {
        let e = AtticError::Refused {
            path: PathBuf::from("/h/x"),
            reason: "it is a symlink".into(),
        };
        assert_eq!(
            e.to_string(),
            "attic will not delete /h/x for good: it is a symlink"
        );
    }
}
