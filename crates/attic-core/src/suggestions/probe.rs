//! The questions suggestions ask about a path, and the answers that need no
//! outside help: none, remembered, or canned for tests. Spotlight and git are
//! in `system_probe`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The APFS local snapshots on the disk (Time Machine's and macOS's own).
/// Deleted files keep their space until a snapshot holding them is thinned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalSnapshots {
    /// How many there are.
    pub count: usize,
    /// When the oldest was taken, as unix seconds.
    pub oldest: i64,
}

impl LocalSnapshots {
    /// Whole days from the oldest snapshot to `now`, never negative.
    pub fn oldest_days(&self, now: i64) -> i64 {
        (now - self.oldest).max(0) / 86_400
    }
}

/// Facts about a path that are too slow to gather for every scanned file.
pub trait Probe {
    /// When the path was last used, as unix seconds, if anything knows.
    fn last_used(&self, path: &Path) -> Option<i64>;
    /// Whether a git repository at or up to three levels below `path` has
    /// uncommitted changes, a stash, or commits on any local branch that no
    /// remote has, or `path` sits inside a repository and has changed or
    /// untracked files there.
    fn repo_has_unsaved_work(&self, path: &Path) -> bool;
    /// The local snapshots on the disk, or `None` when there are none or
    /// nothing could say (ADR-011).
    fn local_snapshots(&self) -> Option<LocalSnapshots> {
        None
    }
}

/// Answers nothing; for callers that only need sizes and ranks.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProbe;

impl Probe for NoProbe {
    fn last_used(&self, _: &Path) -> Option<i64> {
        None
    }

    fn repo_has_unsaved_work(&self, _: &Path) -> bool {
        false
    }
}

/// Remembers another probe's answers for `ttl`, so redrawing the same
/// suggestions doesn't spawn `mdls` and `git` again.
pub struct CachedProbe<P> {
    inner: P,
    ttl: Duration,
    last_used: RefCell<HashMap<PathBuf, (Instant, Option<i64>)>>,
    unsaved: RefCell<HashMap<PathBuf, (Instant, bool)>>,
    snapshots: RefCell<Option<(Instant, Option<LocalSnapshots>)>>,
}

impl<P: Probe> CachedProbe<P> {
    /// Caches `inner`'s answers for `ttl`.
    pub fn new(inner: P, ttl: Duration) -> Self {
        CachedProbe {
            inner,
            ttl,
            last_used: RefCell::default(),
            unsaved: RefCell::default(),
            snapshots: RefCell::default(),
        }
    }

    /// The wrapped probe.
    pub fn inner(&self) -> &P {
        &self.inner
    }
}

fn cached<T: Copy>(
    cache: &RefCell<HashMap<PathBuf, (Instant, T)>>,
    ttl: Duration,
    path: &Path,
    ask: impl FnOnce() -> T,
) -> T {
    if let Some((at, value)) = cache.borrow().get(path)
        && at.elapsed() < ttl
    {
        return *value;
    }
    let value = ask();
    cache
        .borrow_mut()
        .insert(path.to_path_buf(), (Instant::now(), value));
    value
}

impl<P: Probe> Probe for CachedProbe<P> {
    fn last_used(&self, path: &Path) -> Option<i64> {
        cached(&self.last_used, self.ttl, path, || {
            self.inner.last_used(path)
        })
    }

    fn repo_has_unsaved_work(&self, path: &Path) -> bool {
        cached(&self.unsaved, self.ttl, path, || {
            self.inner.repo_has_unsaved_work(path)
        })
    }

    fn local_snapshots(&self) -> Option<LocalSnapshots> {
        if let Some((at, value)) = *self.snapshots.borrow()
            && at.elapsed() < self.ttl
        {
            return value;
        }
        let value = self.inner.local_snapshots();
        *self.snapshots.borrow_mut() = Some((Instant::now(), value));
        value
    }
}

/// A probe with canned answers, for tests.
#[derive(Debug, Clone, Default)]
pub struct FakeProbe {
    /// `last_used` answers.
    pub last_used: HashMap<PathBuf, i64>,
    /// Paths for which `repo_has_unsaved_work` is true.
    pub unsaved: HashSet<PathBuf>,
    /// The `local_snapshots` answer.
    pub snapshots: Option<LocalSnapshots>,
}

impl Probe for FakeProbe {
    fn last_used(&self, path: &Path) -> Option<i64> {
        self.last_used.get(path).copied()
    }

    fn repo_has_unsaved_work(&self, path: &Path) -> bool {
        self.unsaved.contains(path)
    }

    fn local_snapshots(&self) -> Option<LocalSnapshots> {
        self.snapshots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_age_is_whole_days_and_never_negative() {
        let s = LocalSnapshots {
            count: 2,
            oldest: 1_000_000,
        };
        assert_eq!(s.oldest_days(1_000_000 + 2 * 86_400 + 5), 2);
        assert_eq!(s.oldest_days(1_000_000 + 86_399), 0);
        assert_eq!(s.oldest_days(500), 0);
    }

    #[test]
    fn cached_probe_asks_for_snapshots_once_until_it_expires() {
        struct Counting(std::cell::Cell<u32>);
        impl Probe for Counting {
            fn last_used(&self, _: &Path) -> Option<i64> {
                None
            }
            fn repo_has_unsaved_work(&self, _: &Path) -> bool {
                false
            }
            fn local_snapshots(&self) -> Option<LocalSnapshots> {
                self.0.set(self.0.get() + 1);
                Some(LocalSnapshots {
                    count: 1,
                    oldest: 7,
                })
            }
        }
        let cached = CachedProbe::new(
            Counting(std::cell::Cell::new(0)),
            std::time::Duration::from_secs(60),
        );
        for _ in 0..3 {
            assert_eq!(cached.local_snapshots().map(|s| s.count), Some(1));
        }
        assert_eq!(cached.inner().0.get(), 1);
        let expiring =
            CachedProbe::new(Counting(std::cell::Cell::new(0)), std::time::Duration::ZERO);
        expiring.local_snapshots();
        expiring.local_snapshots();
        assert_eq!(expiring.inner().0.get(), 2);
        assert_eq!(NoProbe.local_snapshots(), None);
    }

    #[test]
    fn cached_probe_asks_once_per_path() {
        struct Counting(std::cell::Cell<u32>);
        impl Probe for Counting {
            fn last_used(&self, _: &Path) -> Option<i64> {
                self.0.set(self.0.get() + 1);
                Some(5)
            }
            fn repo_has_unsaved_work(&self, _: &Path) -> bool {
                self.0.set(self.0.get() + 1);
                true
            }
        }
        let cached = CachedProbe::new(
            Counting(std::cell::Cell::new(0)),
            std::time::Duration::from_secs(60),
        );
        for _ in 0..3 {
            assert_eq!(cached.last_used(Path::new("/a")), Some(5));
            assert!(cached.repo_has_unsaved_work(Path::new("/a")));
        }
        assert_eq!(cached.inner().0.get(), 2);
        let expiring =
            CachedProbe::new(Counting(std::cell::Cell::new(0)), std::time::Duration::ZERO);
        expiring.last_used(Path::new("/a"));
        expiring.last_used(Path::new("/a"));
        assert_eq!(expiring.inner().0.get(), 2);
    }
}
