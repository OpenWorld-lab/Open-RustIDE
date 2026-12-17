//! Default settings registry. Values marked "observed" match the defaults developers already
//! know from other editors (see docs/DECISOES.md); the rest are Open RustIDE's own.

use serde_json::{json, Value};

pub struct SettingDef {
    pub key: &'static str,
    pub default: fn() -> Value,
    pub description: &'static str,
    /// Allowed values for enum settings (shown as a drop-down in the settings editor).
    pub options: &'static [&'static str],
}

macro_rules! s {
    ($k:expr, $v:tt, $d:expr) => {
        SettingDef { key: $k, default: || json!($v), description: $d, options: &[] }
    };
    ($k:expr, $v:tt, $d:expr, [$($o:expr),*]) => {
        SettingDef { key: $k, default: || json!($v), description: $d, options: &[$($o),*] }
    };
}

pub fn default_font_family() -> &'static str {
    if cfg!(windows) {
        "Consolas, 'Courier New', monospace"
    } else if cfg!(target_os = "macos") {
        "Menlo, Monaco, 'Courier New', monospace"
    } else {
        "'Droid Sans Mono', monospace"
    }
}

pub fn registry() -> Vec<SettingDef> {
    vec![
        s!("editor.fontSize", (if cfg!(target_os = "macos") { 12 } else { 14 }), "Font size in pixels."),
        SettingDef { key: "editor.fontFamily", default: || json!(default_font_family()), description: "Font family.", options: &[] },
        s!("editor.lineHeight", 0, "Line height. 0 computes it from the font size (x1.35, or x1.5 on macOS)."),
        s!("editor.tabSize", 4, "Spaces a tab equals."),
        s!("editor.insertSpaces", true, "Insert spaces when pressing Tab."),
        s!("editor.detectIndentation", true, "Detect tabSize/insertSpaces from the file."),
        s!("editor.wordWrap", "off", "How lines wrap.", ["off", "on"]),
        s!("editor.lineNumbers", "on", "Line numbers.", ["on", "off", "relative"]),
        s!("editor.cursorBlinking", "blink", "Cursor animation.", ["blink", "solid"]),
        s!("editor.cursorStyle", "line", "Cursor style.", ["line", "block", "underline"]),
        s!("editor.renderWhitespace", "selection", "Render whitespace.", ["none", "selection", "all"]),
        s!("editor.renderLineHighlight", "line", "Highlight the current line.", ["none", "line"]),
        s!("editor.minimap.enabled", true, "Show the minimap."),
        s!("editor.minimap.maxColumn", 120, "Columns the minimap renders at most."),
        s!("editor.wordSeparators", "`~!@#$%^&*()-=+[{]}\\|;:'\",.<>/?", "Characters that separate words."),
        s!("editor.autoClosingBrackets", "languageDefined", "Auto close brackets.", ["languageDefined", "never"]),
        s!("editor.quickSuggestionsDelay", 10, "Delay in ms before suggestions show."),
        s!("editor.hover.delay", 300, "Delay in ms before the hover shows."),
        s!("editor.mouseWheelScrollSensitivity", 1, "Multiplier on mouse wheel deltas."),
        s!("editor.fastScrollSensitivity", 5, "Scroll speed multiplier while holding Alt."),
        s!("editor.scrollBeyondLastLine", true, "Scroll past the last line."),
        s!("editor.stopRenderingLineAfter", 10000, "Characters after which a line stops rendering."),
        s!("editor.formatOnSave", false, "Format the file through the language server on save."),
        s!("editor.rulers", [], "Vertical rulers at these columns."),
        s!("editor.emptySelectionClipboard", true, "Copy the line when nothing is selected."),
        s!("files.autoSave", "off", "Auto save.", ["off", "afterDelay", "onFocusChange"]),
        s!("files.autoSaveDelay", 1000, "Delay in ms for afterDelay auto save."),
        s!("files.exclude", {"**/.git": true, "**/.svn": true, "**/.hg": true, "**/.jj": true, "**/.DS_Store": true, "**/Thumbs.db": true}, "Globs hidden from the explorer and search."),
        s!("files.trimTrailingWhitespace", false, "Trim trailing whitespace on save."),
        s!("files.insertFinalNewline", false, "Insert a final newline on save."),
        s!("files.eol", "auto", "Default end of line.", ["auto", "\n", "\r\n"]),
        s!("files.hotExit", "onExit", "Restore unsaved files on next start.", ["off", "onExit"]),
        s!("search.maxResults", 20000, "Most search results."),
        s!("search.exclude", {"**/node_modules": true, "**/bower_components": true, "**/*.code-search": true, "**/target": true}, "Globs excluded from search."),
        s!("search.useIgnoreFiles", true, "Respect .gitignore in search."),
        s!("terminal.integrated.scrollback", 1000, "Lines the terminal keeps."),
        s!("terminal.integrated.fontSize", 0, "Terminal font size (0 = editor's)."),
        s!("terminal.integrated.defaultProfile.windows", "PowerShell", "Shell on Windows.", ["PowerShell", "Command Prompt", "Git Bash"]),
        s!("terminal.integrated.cursorBlinking", false, "Blink the terminal cursor."),
        s!("workbench.colorTheme", "Open World Escuro", "Color theme."),
        s!("workbench.editor.enablePreview", true, "Single-click opens a preview tab."),
        s!("workbench.sideBar.location", "left", "Side bar position.", ["left", "right"]),
        s!("workbench.statusBar.visible", true, "Show the status bar."),
        s!("workbench.activityBar.visible", true, "Show the activity bar."),
        s!("window.zoomLevel", 0, "Zoom level (each step is 20%)."),
        s!("git.enabled", true, "Enable Git."),
        s!("git.path", null, "Path to the git executable."),
        s!("git.autofetch", false, "Fetch periodically."),
        s!("git.autofetchPeriod", 180, "Seconds between auto fetches."),
        s!("git.decorations.enabled", true, "Color files by status in the explorer."),
        s!("scm.diffDecorations", "all", "Show changes in the gutter.", ["all", "none"]),
        s!("lsp.enabled", true, "Start language servers."),
        s!("lsp.servers", {
            "rust": ["rust-analyzer"],
            "typescript": ["typescript-language-server", "--stdio"],
            "javascript": ["typescript-language-server", "--stdio"],
            "python": ["pyright-langserver", "--stdio"],
            "go": ["gopls"],
            "c": ["clangd"],
            "cpp": ["clangd"],
            "json": ["vscode-json-language-server", "--stdio"]
        }, "Language server command per language id."),
        s!("debug.adapters", {
            "lldb": ["lldb-dap"],
            "cppdbg": ["OpenDebugAD7"],
            "debugpy": ["python", "-m", "debugpy.adapter"],
            "node": ["js-debug-adapter"]
        }, "Debug adapter command per launch configuration type."),
    ]
}

pub fn defaults_object() -> serde_json::Map<String, Value> {
    registry().into_iter().map(|d| (d.key.to_string(), (d.default)())).collect()
}
