//! What the store remembers about its own upkeep: where the event stream got
//! to, how many batches were applied, how far a scan is, and what the last
//! notification said. The `meta` keys are named here and nowhere else.

use std::path::PathBuf;
use std::str::FromStr;

use super::scan::ScanProgress;
use super::store::{Store, Tx};
use crate::kernel::Result;

const LAST_EVENT_ID: &str = "fsevents_last_id";
const APPLIED_BATCHES: &str = "applied_batches";
const SCAN_DONE_AT: &str = "full_scan_done_at";
const SCAN_PROGRESS: &str = "scan_progress";
const NOTIFIED_TOTAL: &str = "last_notified_total";
const NOTIFIED_AT: &str = "last_notified_at";

fn number<T: FromStr>(value: Option<String>) -> Option<T> {
    value.and_then(|v| v.parse().ok())
}

/// What the service has written lately. Two values are equal when nothing
/// worth redrawing happened between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity([Option<String>; 4]);

impl Tx<'_> {
    /// Records the id of the newest file system event applied.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn set_resume_point(&self, id: u64) -> Result<()> {
        self.set_meta(LAST_EVENT_ID, &id.to_string())
    }

    /// Counts one more applied batch. The resume point can stay the same
    /// across applies (it trails the oldest pending folder), so the terminal
    /// app watches this count as well to know when to redraw.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn count_applied_batch(&self) -> Result<()> {
        let applied: u64 = number(self.meta(APPLIED_BATCHES)?).unwrap_or(0);
        self.set_meta(APPLIED_BATCHES, &(applied + 1).to_string())
    }
}

impl Store {
    /// The id of the newest file system event applied, if any: where a
    /// restart replays from.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn resume_point(&self) -> Result<Option<u64>> {
        Ok(number(self.meta(LAST_EVENT_ID)?))
    }

    /// Records the resume point.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn set_resume_point(&mut self, id: u64) -> Result<()> {
        self.transaction(|tx| tx.set_resume_point(id))
    }

    /// How many batches have been applied.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn applied_batches(&self) -> Result<u64> {
        Ok(number(self.meta(APPLIED_BATCHES)?).unwrap_or(0))
    }

    /// When the last full scan finished (unix seconds), if one has. A stored
    /// value that is not a number counts as no finished scan, so the next
    /// start scans again and writes a good one.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn scan_done_at(&self) -> Result<Option<i64>> {
        Ok(number(self.meta(SCAN_DONE_AT)?))
    }

    /// How far the running scan has got, or `None` when none is running.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn scan_progress(&self) -> Result<Option<ScanProgress>> {
        let Some(line) = self.meta(SCAN_PROGRESS)?.filter(|l| !l.is_empty()) else {
            return Ok(None);
        };
        let mut parts = line.splitn(3, ' ');
        Ok(Some(ScanProgress {
            dirs: number(parts.next().map(str::to_string)).unwrap_or(0),
            bytes: number(parts.next().map(str::to_string)).unwrap_or(0),
            current: PathBuf::from(parts.next().unwrap_or("")),
        }))
    }

    /// Records how far the running scan has got.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn record_scan_progress(&mut self, progress: &ScanProgress) -> Result<()> {
        let line = format!(
            "{} {} {}",
            progress.dirs,
            progress.bytes,
            progress.current.display()
        );
        self.set_meta(SCAN_PROGRESS, &line)
    }

    /// Marks a full scan finished at `now`, and no scan running.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn finish_scan(&mut self, now: i64) -> Result<()> {
        self.transaction(|tx| {
            tx.set_meta(SCAN_PROGRESS, "")?;
            tx.set_meta(SCAN_DONE_AT, &now.to_string())
        })
    }

    /// The total and time (unix seconds) of the last notification, if one
    /// was sent.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn last_notification(&self) -> Result<Option<(u64, i64)>> {
        let total: Option<i64> = number(self.meta(NOTIFIED_TOTAL)?);
        let at: Option<i64> = number(self.meta(NOTIFIED_AT)?);
        Ok(total.zip(at).map(|(t, at)| (t.max(0) as u64, at)))
    }

    /// Lowers the baseline the next notification is measured from, after a
    /// cleanup brought the total down.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn lower_notified_total(&mut self, total: u64) -> Result<()> {
        self.set_meta(NOTIFIED_TOTAL, &total.to_string())
    }

    /// Records a notification of `total` sent at `now`.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn record_notification(&mut self, total: u64, now: i64) -> Result<()> {
        self.transaction(|tx| {
            tx.set_meta(NOTIFIED_TOTAL, &total.to_string())?;
            tx.set_meta(NOTIFIED_AT, &now.to_string())
        })
    }

    /// What the service has written lately, for a reader that wants to know
    /// when to redraw.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`].
    pub fn activity(&self) -> Result<Activity> {
        Ok(Activity([
            self.meta(LAST_EVENT_ID)?,
            self.meta(APPLIED_BATCHES)?,
            self.meta(SCAN_DONE_AT)?,
            self.meta(SCAN_PROGRESS)?,
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_time_that_is_not_a_number_counts_as_no_finished_scan() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_meta(SCAN_DONE_AT, "yesterday").unwrap();
        assert_eq!(store.scan_done_at().unwrap(), None);
        store.finish_scan(7).unwrap();
        assert_eq!(store.scan_done_at().unwrap(), Some(7));
    }
}
