//! What every context shares: configuration, paths, units, the error type.
//! It depends on no other context.

mod config;
mod error;
mod paths;
mod units;

pub use config::{Config, load_config, reload_config, roots};
pub use error::{AtticError, Result};
pub use paths::Paths;
pub use units::{age, human, now};
