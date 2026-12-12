//! One module per editable thing. Each target builds a `Plan` (no writes) and the
//! `Hub` applies it. Targets never write files themselves.

pub mod keybinds;
pub mod menu_ext;
pub mod shell_json;
pub mod shell_toml;
pub mod theme;
