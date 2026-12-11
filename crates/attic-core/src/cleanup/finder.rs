//! Moving a path to the Trash through Finder.

use std::path::Path;

use ::trash::TrashContext;
use ::trash::macos::{DeleteMethod, TrashContextExtMacos};

use super::moving::Trasher;
use crate::kernel::{AtticError, Result};

/// Asks Finder, so "Put Back" works afterwards. The first use may make
/// macOS ask permission to control Finder.
#[derive(Debug, Clone, Copy, Default)]
pub struct FinderTrasher;

impl Trasher for FinderTrasher {
    fn trash(&self, path: &Path) -> Result<()> {
        let mut context = TrashContext::default();
        context.set_delete_method(DeleteMethod::Finder);
        context.delete(path).map_err(|e| AtticError::Trash {
            path: path.to_path_buf(),
            message: e.to_string(),
        })
    }
}
