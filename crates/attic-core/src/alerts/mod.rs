//! Telling the user there is something to clean: when a notification is
//! due, what it says, and how it is shown.

mod notifier;
mod osascript;
mod policy;

pub use notifier::{Notifier, RecordingNotifier};
pub use osascript::OsascriptNotifier;
pub use policy::{lowered_baseline, message, should_notify};
