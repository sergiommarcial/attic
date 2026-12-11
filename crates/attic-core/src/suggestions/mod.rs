//! What could be cleaned: which folders and files are worth suggesting, how
//! they are ranked, and the checks run on the ones picked.

mod picking;
mod probe;
mod system_probe;

pub use picking::{LIST_LEN, Suggestion, Suggestions, Warning, assess, is_protected, suggest};
pub use probe::{CachedProbe, FakeProbe, NoProbe, Probe};
pub use system_probe::SystemProbe;
