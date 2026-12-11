//! What the store is told changed on disk.

use std::path::PathBuf;

/// A folder whose contents changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The folder (a file path is treated as its folder).
    pub dir: PathBuf,
    /// Everything below `dir` may have changed, not just its direct children.
    pub subtree: bool,
}

/// Changes reported together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventBatch {
    /// The changed folders.
    pub changes: Vec<Change>,
    /// The newest event id in the batch, to resume from after a restart.
    pub last_id: u64,
    /// History was lost; nothing short of rescanning every root is right.
    pub history_lost: bool,
}
