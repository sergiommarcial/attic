//! The port notifications go through, and a double for tests.

use std::cell::RefCell;

use crate::kernel::Result;

/// Sends a notification.
pub trait Notifier {
    /// Shows `body` under `title`.
    ///
    /// # Errors
    ///
    /// [`crate::kernel::AtticError::Command`] when it could not be shown.
    fn send(&self, title: &str, body: &str) -> Result<()>;
}

/// Keeps what it was asked to send. For tests.
#[derive(Debug, Default)]
pub struct RecordingNotifier {
    sent: RefCell<Vec<(String, String)>>,
}

impl RecordingNotifier {
    /// Every `(title, body)` sent so far.
    pub fn sent(&self) -> Vec<(String, String)> {
        self.sent.borrow().clone()
    }
}

impl Notifier for RecordingNotifier {
    fn send(&self, title: &str, body: &str) -> Result<()> {
        self.sent.borrow_mut().push((title.into(), body.into()));
        Ok(())
    }
}
