//! What the service learns about changes on disk, whatever reports them.

use std::collections::VecDeque;
use std::time::Duration;

use crate::inventory::EventBatch;
use crate::kernel::Result;

/// A source of [`EventBatch`]es.
pub trait EventSource {
    /// The next batch, or `None` when `timeout` passes without one.
    ///
    /// # Errors
    ///
    /// When the source has failed and will deliver nothing more.
    fn next_batch(&mut self, timeout: Duration) -> Result<Option<EventBatch>>;
}

/// Hands out batches given up front, then times out. For tests.
#[derive(Debug, Default)]
pub struct ScriptedEvents {
    batches: VecDeque<EventBatch>,
}

impl ScriptedEvents {
    /// A source that yields `batches` in order.
    pub fn new(batches: Vec<EventBatch>) -> Self {
        ScriptedEvents {
            batches: batches.into(),
        }
    }
}

impl EventSource for ScriptedEvents {
    fn next_batch(&mut self, _timeout: Duration) -> Result<Option<EventBatch>> {
        Ok(self.batches.pop_front())
    }
}
