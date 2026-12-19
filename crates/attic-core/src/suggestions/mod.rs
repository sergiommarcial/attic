//! What could be cleaned: which folders and files are worth suggesting, how
//! they are ranked, and the checks run on the ones picked.

mod known_junk;
mod picking;
mod probe;
mod system_probe;

pub use known_junk::{BETA as KNOWN_JUNK_BETA, KnownJunk, known_junk};
pub use picking::{
    LIST_LEN, MAX_NESTED, SkipReason, Skipped, Suggestion, Suggestions, Warning, assess,
    is_protected, suggest, suggest_explained,
};
pub use probe::{CachedProbe, FakeProbe, LocalSnapshots, NoProbe, Probe};
pub use system_probe::SystemProbe;
