//! How a folder's totals follow its children, and how a subtree is found by
//! its path bytes. No storage here: the store applies what these rules say.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// A path as stored: its raw bytes, whatever they are.
pub(super) fn bytes(path: &Path) -> &[u8] {
    path.as_os_str().as_bytes()
}

/// How much every folder above a changed row moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Delta {
    pub size: i64,
    pub files: i64,
    /// The new row's newest change time. Ancestors only ever rise to it.
    pub newest: i64,
}

impl Delta {
    /// A row of `old` (size, files) replaced by one of `new` (size, files,
    /// newest change time).
    pub fn replacing(old: (i64, i64), new: (i64, i64, i64)) -> Delta {
        Delta {
            size: new.0 - old.0,
            files: new.1 - old.1,
            newest: new.2,
        }
    }

    /// A row of `size` bytes and `files` files taken away. A removal leaves
    /// the newest change time alone: it bumps its own folder's time, and a
    /// time that is too new only delays a cleanup.
    pub fn removal(size: i64, files: i64) -> Delta {
        Delta {
            size: -size,
            files: -files,
            newest: 0,
        }
    }

    /// Whether nothing moves, so no ancestor needs a write.
    pub fn is_none(&self) -> bool {
        self.size == 0 && self.files == 0 && self.newest == 0
    }
}

/// The folders whose totals a change at `path` moves, nearest first.
pub(super) fn ancestors(path: &Path) -> impl Iterator<Item = &Path> {
    path.ancestors().skip(1)
}

/// Rows strictly below `root` sort between `root/` and `root0` (`0` is the
/// byte after `/`), so a byte range finds them without `LIKE`, whose `%`
/// and `_` would match inside file names.
pub(super) fn descendant_range(root: &Path) -> (Vec<u8>, Vec<u8>) {
    let mut low = bytes(root).to_vec();
    if low.last() != Some(&b'/') {
        low.push(b'/');
    }
    let mut high = low.clone();
    if let Some(last) = high.last_mut() {
        *last = b'0';
    }
    (low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replacement_moves_totals_by_the_difference() {
        let d = Delta::replacing((10, 2), (25, 5, 99));
        assert_eq!(
            d,
            Delta {
                size: 15,
                files: 3,
                newest: 99
            }
        );
    }

    #[test]
    fn a_removal_takes_the_totals_off_and_keeps_the_time() {
        let d = Delta::removal(10, 2);
        assert_eq!(
            d,
            Delta {
                size: -10,
                files: -2,
                newest: 0
            }
        );
    }

    #[test]
    fn only_a_zero_delta_is_none() {
        assert!(Delta::replacing((4, 1), (4, 1, 0)).is_none());
        assert!(!Delta::replacing((4, 1), (4, 1, 5)).is_none());
        assert!(!Delta::removal(1, 0).is_none());
    }

    #[test]
    fn ancestors_skip_the_path_itself() {
        let up: Vec<_> = ancestors(Path::new("/a/b/c")).collect();
        assert_eq!(up, [Path::new("/a/b"), Path::new("/a"), Path::new("/")]);
    }

    #[test]
    fn descendants_are_the_bytes_between_slash_and_zero() {
        let (low, high) = descendant_range(Path::new("/a/b"));
        assert_eq!(low, b"/a/b/");
        assert_eq!(high, b"/a/b0");
        let inside = |p: &[u8]| p >= low.as_slice() && p < high.as_slice();
        assert!(inside(b"/a/b/c"));
        assert!(!inside(b"/a/b"));
        assert!(!inside(b"/a/b-x"));
        assert!(!inside(b"/a/bb/c"));
    }

    #[test]
    fn the_root_folder_has_one_slash() {
        let (low, high) = descendant_range(Path::new("/"));
        assert_eq!(low, b"/");
        assert_eq!(high, b"0");
    }
}
