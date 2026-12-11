//! What is on the disk, as the store holds it: the database, scans, and
//! applying file system changes to it.

mod apply;
mod bookkeeping;
mod change;
mod disk;
mod entry;
mod reconcile;
mod scan;
mod store;
mod totals;

pub use apply::apply_batch;
pub use bookkeeping::Activity;
pub use change::{Change, EventBatch};
pub use disk::{DiskUsage, volume_usage};
pub use entry::{Entry, Flags, Kind};
pub use reconcile::reconcile;
pub use scan::{ScanProgress, full_scan, scan_subtree};
pub use store::{Store, Tx};
