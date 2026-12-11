//! Bringing the store in line with the config and with what can be read now.

use std::path::PathBuf;

use super::scan::scan_subtree;
use super::store::Store;
use crate::kernel::{Config, Level, Result, record_public};

/// Brings the store in line with `roots` and `cfg`: roots without rows are
/// scanned, rows of dropped roots and of excluded folders are removed, and
/// folders that could not be read are read again (Full Disk Access is often
/// granted after the first scan).
///
/// # Errors
///
/// [`crate::kernel::AtticError::Db`] when the store fails.
pub fn reconcile(store: &mut Store, roots: &[PathBuf], cfg: &Config) -> Result<()> {
    let mut dropped = 0;
    for top in store.tops()? {
        if !roots.iter().any(|r| top.starts_with(r)) {
            store.remove_subtree(&top)?;
            dropped += 1;
        }
    }
    for excluded in &cfg.excludes {
        store.remove_subtree(excluded)?;
    }
    let mut rescan: Vec<PathBuf> = Vec::new();
    for root in roots {
        if store.get(root)?.is_none() {
            rescan.push(root.clone());
        }
    }
    rescan.extend(
        store
            .unreadable()?
            .into_iter()
            .filter(|p| std::fs::read_dir(p).is_ok()),
    );
    let rescanned = rescan.len();
    for path in rescan {
        let entries = scan_subtree(&path, cfg)?;
        store.replace_subtree(&path, &entries)?;
    }
    record_public(Level::Info, &reconciled_line(dropped, rescanned));
    Ok(())
}

/// What a reconcile changed, for the log.
fn reconciled_line(dropped: usize, rescanned: usize) -> String {
    format!(
        "attic: reconciled with the config: {dropped} stored roots dropped, {rescanned} folders rescanned"
    )
}

#[cfg(test)]
mod tests {
    use super::reconciled_line;

    #[test]
    fn the_log_line_counts_what_was_dropped_and_rescanned() {
        assert_eq!(
            reconciled_line(1, 2),
            "attic: reconciled with the config: 1 stored roots dropped, 2 folders rescanned"
        );
    }
}
