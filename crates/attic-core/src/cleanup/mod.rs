//! Moving what the user chose to the Trash, or deleting it for good, and
//! telling the store it is gone. The only code in attic that moves or removes
//! user files.

mod deleting;
mod finder;
mod moving;

pub use deleting::{
    DeleteOutcome, DeleteProgress, LEDGER_MAX_BYTES, Ledger, Refusal, Scope, delete_permanently,
    refusal,
};
pub use finder::FinderTrasher;
pub use moving::{RecordingTrasher, TrashOutcome, Trasher, move_to_trash};
