//! Files and search (VS Code `platform/files`, `base/common/glob.ts`,
//! `workbench/services/search`, `base/common/fuzzyScorer.ts`). No UI.
#![forbid(unsafe_code)]

pub mod fuzzy;
pub mod glob;
pub mod ops;
pub mod search;
pub mod tree;
pub mod watcher;

/// Reads a file as text: UTF-8 (with or without BOM), UTF-16 LE/BE with BOM, else Latin-1.
/// Returns the text and the encoding label shown in the status bar.
pub fn read_text(path: &std::path::Path) -> std::io::Result<(String, &'static str)> {
    let bytes = std::fs::read(path)?;
    Ok(decode(&bytes))
}

pub fn decode(bytes: &[u8]) -> (String, &'static str) {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return (String::from_utf16_lossy(&u), "UTF-16 LE");
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return (String::from_utf16_lossy(&u), "UTF-16 BE");
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_string(), if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) { "UTF-8 with BOM" } else { "UTF-8" }),
        Err(_) => (bytes.iter().map(|&b| b as char).collect(), "Windows 1252"),
    }
}

/// Binary detection like VS Code's: a NUL byte in the first 512 bytes.
pub fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(512).any(|&b| b == 0)
}

/// Language id from a file name (VS Code language contributions, built in here and
/// extended at run time by extension manifests).
pub fn language_for(path: &std::path::Path) -> &'static str {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    match name.as_str() {
        "dockerfile" => return "dockerfile",
        "makefile" | "gnumakefile" => return "makefile",
        "cargo.lock" => return "toml",
        _ => {}
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "typescriptreact",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "javascriptreact",
        "py" | "pyw" => "python",
        "go" => "go",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "cs" => "csharp",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "json" | "code-workspace" => "json",
        "jsonc" => "jsonc",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "md" | "markdown" => "markdown",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" => "scss",
        "sh" | "bash" | "zsh" => "shellscript",
        "ps1" | "psm1" => "powershell",
        "bat" | "cmd" => "bat",
        "sql" => "sql",
        "lua" => "lua",
        "rb" => "ruby",
        "php" => "php",
        "xml" | "svg" | "csproj" => "xml",
        "ini" | "cfg" => "ini",
        "swift" => "swift",
        "dart" => "dart",
        "zig" => "zig",
        _ => "plaintext",
    }
}
