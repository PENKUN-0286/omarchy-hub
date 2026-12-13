//! omarchy-hub core: everything that touches the user's Omarchy config lives here.
//! The Tauri layer must stay a thin command wrapper around this crate.

pub mod atomic;
pub mod bar;
pub mod defaults;
pub mod diff;
pub mod error;
pub mod lang;
pub mod hub;
pub mod panels;
pub mod plugins;
pub mod profiles;
pub mod paths;
pub mod source;
pub mod targets;
pub mod themes;
pub mod update;
pub mod version;

pub use error::{Error, Result};
pub use hub::{Applied, DriftPolicy, Hub, HistoryEntry, Plan};
pub use paths::Paths;
