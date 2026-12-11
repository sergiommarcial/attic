//! The parts of attic that don't need a terminal or launchd, as domain
//! contexts (ADR-007). Each context is a folder with one public entry.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![warn(missing_docs)]

pub mod alerts;
pub mod cleanup;
pub mod inventory;
pub mod kernel;
pub mod service;
pub mod suggestions;
pub mod watching;
