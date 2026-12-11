//! Moving what the user chose to the Trash, and telling the store it is gone.
//! The only code in attic that moves or removes user files.

mod finder;
mod moving;

pub use finder::FinderTrasher;
pub use moving::{RecordingTrasher, TrashOutcome, Trasher, move_to_trash};
