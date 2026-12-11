//! How attic learns that folders changed: the FSEvents stream, the port the
//! service reads it through, and the map that holds changes back until a
//! folder has gone quiet.

mod events;
mod fsevents;
mod pending;

pub use events::{EventSource, ScriptedEvents};
pub use fsevents::{FsEventSource, current_event_id};
pub use pending::{MAX_WAIT, Pending, QUIET};
