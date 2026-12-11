//! The background service: keeps the store current from the event stream and
//! notifies when there is something worth cleaning. It wires the other
//! contexts and holds no rule of its own.

mod runner;

pub use runner::{Flow, Service};
