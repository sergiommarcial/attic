//! The background service: keep the store current, and notify when there is
//! something worth cleaning.

use std::path::PathBuf;
use std::time::Duration;

use crate::alerts::{Notifier, lowered_baseline, message, should_notify};
use crate::inventory::{self, Store, apply_batch, full_scan};
use crate::kernel::{Config, Paths, Result, load_config, reload_config, roots};
use crate::suggestions::{LIST_LEN, NoProbe, suggest};
use crate::watching::{EventSource, Pending};

/// How often suggestions are recomputed for notifications, in seconds.
const REFRESH_EVERY: i64 = 60;
/// How long `run` waits for events before checking the clock again.
const WAIT: Duration = Duration::from_secs(30);

/// What the caller should do after a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Keep stepping.
    Continue,
    /// The roots changed; start a new service (and event stream).
    Restart,
}

/// The service loop's state. Construct it with real or fake parts.
pub struct Service<'a> {
    store: Store,
    paths: Paths,
    cfg: Config,
    roots: Vec<PathBuf>,
    events: Box<dyn EventSource + 'a>,
    notifier: &'a dyn Notifier,
    clock: &'a dyn Fn() -> i64,
    pending: Pending,
    last_refresh: Option<i64>,
    changed: bool,
}

impl<'a> Service<'a> {
    /// A service over `store`, reading the config at `paths.config` (a bad
    /// one is reported on stderr and the defaults are used).
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`] when reading the stored event id fails.
    pub fn new(
        store: Store,
        paths: Paths,
        events: Box<dyn EventSource + 'a>,
        notifier: &'a dyn Notifier,
        clock: &'a dyn Fn() -> i64,
    ) -> Result<Self> {
        let cfg = load_config(&paths);
        let roots = roots(&cfg, &paths.home);
        let stored_id = store.resume_point()?.unwrap_or(0);
        Ok(Service {
            store,
            paths,
            cfg,
            roots,
            events,
            notifier,
            clock,
            pending: Pending::new(stored_id),
            last_refresh: None,
            changed: true,
        })
    }

    /// The config in use.
    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Runs a full scan if none has finished yet.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Db`] when the store fails.
    pub fn ensure_scanned(&mut self) -> Result<()> {
        if self.store.scan_done_at()?.is_none() {
            full_scan(&mut self.store, &self.roots, &self.cfg, &mut |_| {})?;
        }
        self.reconcile()
    }

    fn reconcile(&mut self) -> Result<()> {
        inventory::reconcile(&mut self.store, &self.roots, &self.cfg)
    }

    /// Takes at most one batch of events (waiting up to `timeout`, less when
    /// a folder is about to be due), applies the folders that have been
    /// quiet long enough or have waited a minute (see [`Pending`]), then
    /// refreshes the notification state if something changed and a minute
    /// has passed. A batch with lost history and one that touches the config
    /// folder are applied at once.
    ///
    /// # Errors
    ///
    /// When the event source or the store fails.
    pub fn step(&mut self, timeout: Duration) -> Result<Flow> {
        let wait = self
            .pending
            .wait((self.clock)())
            .map_or(timeout, |w| w.min(timeout));
        let mut touches_config = false;
        if let Some(batch) = self.events.next_batch(wait)? {
            let config_dir = self.paths.config.parent();
            touches_config = batch
                .changes
                .iter()
                .any(|c| Some(c.dir.as_path()) == config_dir);
            if batch.history_lost {
                self.pending.clear(batch.last_id);
                apply_batch(&mut self.store, &self.roots, &batch, &self.cfg)?;
                self.changed = true;
            } else {
                self.pending.add(&batch, (self.clock)());
            }
        }
        let now = (self.clock)();
        let due = if touches_config {
            self.pending.take_all()
        } else {
            self.pending.take_due(now)
        };
        if let Some(batch) = due {
            apply_batch(&mut self.store, &self.roots, &batch, &self.cfg)?;
            self.changed = true;
        }
        if touches_config {
            if self.reload_config() {
                return Ok(Flow::Restart);
            }
            self.reconcile()?;
        }
        // Nothing changed, nothing to recompute: an idle machine costs no
        // queries.
        if self.changed && self.last_refresh.is_none_or(|t| now - t >= REFRESH_EVERY) {
            self.refresh(now)?;
            self.last_refresh = Some(now);
            self.changed = false;
        }
        Ok(Flow::Continue)
    }

    /// Scans if needed, then steps until the roots change.
    ///
    /// # Errors
    ///
    /// When the event source or the store fails.
    pub fn run(mut self) -> Result<()> {
        self.ensure_scanned()?;
        while self.step(WAIT)? == Flow::Continue {}
        Ok(())
    }

    /// Returns whether the roots changed.
    fn reload_config(&mut self) -> bool {
        match reload_config(&self.paths) {
            Ok(cfg) => {
                let roots = roots(&cfg, &self.paths.home);
                let changed = roots != self.roots;
                self.cfg = cfg;
                self.roots = roots;
                changed
            }
            Err(e) => {
                eprintln!("attic: {e}; keeping the previous config");
                false
            }
        }
    }

    fn refresh(&mut self, now: i64) -> Result<()> {
        let candidates = self.store.candidates(self.cfg.min_file_size)?;
        let total = suggest(
            &candidates,
            &self.paths.home,
            &self.roots,
            now,
            &NoProbe,
            LIST_LEN,
        )
        .total;
        let mut last = self.store.last_notification()?;
        if let Some(lowered) = lowered_baseline(total, last) {
            self.store.lower_notified_total(lowered)?;
            last = last.map(|(_, at)| (lowered, at));
        }
        if should_notify(total, last, now, &self.cfg) {
            if let Err(e) = self.notifier.send("attic", &message(total)) {
                eprintln!("attic: {e}");
                return Ok(());
            }
            self.store.record_notification(total, now)?;
        }
        Ok(())
    }
}
