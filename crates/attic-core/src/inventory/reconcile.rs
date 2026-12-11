//! Bringing the store in line with the config and with what can be read now.

use std::path::PathBuf;

use super::scan::scan_subtree;
use super::store::Store;
use crate::kernel::{Config, Result};

/// Brings the store in line with `roots` and `cfg`: roots without rows are
/// scanned, rows of dropped roots and of excluded folders are removed, and
/// folders that could not be read are read again (Full Disk Access is often
/// granted after the first scan).
///
/// # Errors
///
/// [`crate::kernel::AtticError::Db`] when the store fails.
pub fn reconcile(store: &mut Store, roots: &[PathBuf], cfg: &Config) -> Result<()> {
    for top in store.tops()? {
        if !roots.iter().any(|r| top.starts_with(r)) {
            store.remove_subtree(&top)?;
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
    for path in rescan {
        let entries = scan_subtree(&path, cfg)?;
        store.replace_subtree(&path, &entries)?;
    }
    Ok(())
}
