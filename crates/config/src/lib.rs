//! Configuration: JSON with comments, the default registry, layered settings with
//! language overrides (VS Code `platform/configuration`), and keybinding tables with
//! `when` clauses (`platform/keybinding`).
#![forbid(unsafe_code)]

pub mod defaults;
pub mod jsonc;
pub mod keybindings;
pub mod settings;
pub mod paths;

pub use keybindings::{KeyCombo, Keybindings};
pub use settings::Settings;
