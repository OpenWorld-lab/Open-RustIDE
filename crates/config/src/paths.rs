//! Where Open RustIDE keeps user data (VS Code: `%APPDATA%\Code\User`, `~/.config/Code/User`,
//! `~/Library/Application Support/Code/User`).

use std::path::PathBuf;

pub fn user_data_dir() -> PathBuf {
    // Lets checks and screenshots run against an empty profile instead of the person's own.
    if let Some(d) = std::env::var_os("OPEN_RUSTIDE_DATA_DIR") {
        return PathBuf::from(d);
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("Open RustIDE")
}

pub fn user_settings_file() -> PathBuf {
    user_data_dir().join("User").join("settings.json")
}

pub fn user_keybindings_file() -> PathBuf {
    user_data_dir().join("User").join("keybindings.json")
}

pub fn state_file() -> PathBuf {
    user_data_dir().join("state.json")
}

/// User extensions folder (`~/.open-rustide/extensions`, like `~/.vscode/extensions`).
pub fn extensions_dir() -> PathBuf {
    // An isolated profile keeps its own extensions too.
    if let Some(d) = std::env::var_os("OPEN_RUSTIDE_DATA_DIR") {
        return PathBuf::from(d).join("extensions");
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    home.join(".open-rustide").join("extensions")
}
