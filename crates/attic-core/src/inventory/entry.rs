//! The rows the store holds: folders and files, with the facts kept about each.

use std::path::PathBuf;

/// A folder or a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A folder.
    Dir,
    /// A file.
    File,
}

/// Facts about a folder or file worth keeping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Flags(u32);

impl Flags {
    /// Holds a `CACHEDIR.TAG`: its contents can be rebuilt.
    pub const CACHEDIR: Flags = Flags(1);
    /// Holds a `.git` directory.
    pub const GIT: Flags = Flags(2);
    /// Could not be read; its size is unknown.
    pub const UNREADABLE: Flags = Flags(4);

    /// The stored form.
    pub(super) const fn bits(self) -> u32 {
        self.0
    }

    /// Flags read back from their stored form.
    pub(super) const fn from_bits(bits: u32) -> Flags {
        Flags(bits)
    }

    /// No flags.
    pub const fn empty() -> Flags {
        Flags(0)
    }

    /// Whether every flag in `other` is set.
    pub const fn contains(self, other: Flags) -> bool {
        self.0 & other.0 == other.0
    }

    /// Sets the flags in `other`.
    pub fn insert(&mut self, other: Flags) {
        self.0 |= other.0;
    }
}

/// One stored folder or file. Times are unix seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Absolute path.
    pub path: PathBuf,
    /// Folder or file.
    pub kind: Kind,
    /// Allocated bytes; for a folder, everything below it.
    pub size: u64,
    /// Files below a folder (1 for a file).
    pub files: u64,
    /// A folder's direct files under the minimum size, which have no row.
    pub small_files: u64,
    /// Their bytes.
    pub small_bytes: u64,
    /// The newest modification time at or below this entry.
    pub newest_mtime: i64,
    /// When it was last used, if Spotlight knows.
    pub last_used: Option<i64>,
    /// See [`Flags`].
    pub flags: Flags,
}
