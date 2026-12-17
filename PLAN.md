# Ferrite — architecture and implementation plan

## What VS Code is made of (1.151.0, read from the installed app)

- **Main process** (`out/main.js`): windows, lifecycle, menus, updates; Electron.
- **Renderer / workbench** (`workbench.desktop.main.js`, 26 MB): layout parts (title, activity bar,
  side bar, editor groups, panel, status bar), the Monaco editor (piece-tree text model, view
  model, view parts), services (configuration, keybindings, themes, files, search, SCM, debug).
- **Extension host** process: runs every extension's JavaScript against the `vscode` API over an
  RPC protocol. Git, TypeScript/JSON language features and the JS debugger are extensions.
- **Pty host** (node-pty / ConPTY) for terminals, **shared process**, file **watcher** (parcel),
  ~25 native modules (sqlite, spdlog, keymapping, conpty...).

## What RSCode does (github.com/rokartur/rscode)

A 1:1 port (~400k lines of Rust) on GPUI: each Rust module mirrors a named upstream TypeScript
file and ports its tests; extensions keep running in **VS Code's own extension host on Bun**,
talking to the Rust side over upstream's RPC. Text documents are vectors of lines; terminal
screen is libghostty-vt; tree-sitter on wasm and TextMate on Oniguruma for tokens.

**Worth reusing (conceptually):** crates with one-way dependencies and no UI below the app
crate; "the UI thread never waits for a process"; upstream tests as the spec; keeping the
extension host protocol for compatibility.
**Where Ferrite does it differently / better:** a real piece table (RSCode keeps `Vec<String>`
lines) so large files edit cheaply; a smaller, independent design instead of a file-for-file
port (less coupling to upstream's churn); one native LSP and DAP client usable without any
extension; settings/keybindings/themes compatible with VS Code's formats so users can move over.

## Workspace layout (`app/`)

| Crate | Owns | VS Code counterpart |
|---|---|---|
| `ferrite-text` | piece table, text model (EOL, versions, undo/redo), cursors & edit commands, find, line diff | `editor/common/model`, `cursor`, `diff` |
| `ferrite-config` | JSONC, settings registry & layers (default/user/workspace + `[lang]`), keybindings with `when` | `platform/configuration`, `keybinding` |
| `ferrite-files` | explorer tree, globs, watcher, text search, fuzzy matching, file ops, encodings | `platform/files`, `services/search` |
| `ferrite-rpc` | Content-Length framing over child stdio, URIs, UTF-16 columns | `vscode-jsonrpc` |
| `ferrite-lsp` | LSP client (sync, diagnostics, hover, completion, definition, references, format, rename, symbols) | `vscode-languageclient` |
| `ferrite-dap` | DAP client (launch/attach, breakpoints, stepping, stack, scopes, variables, evaluate) | `contrib/debug` |
| `ferrite-git` | git CLI wrapper (status/stage/commit/diff/log/branches/pull/push) | `extensions/git` |
| `ferrite-terminal` | pty (ConPTY) + VT screen with scrollback and alternate screen | pty host + xterm.js |
| `ferrite-extensions` | extension manifests, color themes (`include`, `tokenColors`), language configurations | extension scanner, theme service |
| `ferrite-syntax` | incremental per-line tokenizer emitting TextMate scopes | `textModelTokens`, TextMate |
| `ferrite` (root) | the workbench UI on eframe/egui; the only crate that depends on the UI toolkit | `workbench/*` |

## Milestones

1. **Done in this round:** editor core with multi-cursor and VS Code edit commands; explorer,
   tabs (preview tabs), split groups, quick open, command palette, go to line; settings UI +
   JSON, keybindings with chords; themes (built-in + installed VS Code themes); search & replace
   in files; Git view with stage/unstage/discard/commit/branches/pull/push/graph and gutter diff;
   terminals; LSP features; DAP client with breakpoints, call stack, variables, debug console;
   tasks; hot exit; `--screenshot` for checks.
2. Word wrap and folding in the view model; diff editor side by side; multi-root workspaces.
3. TextMate grammars (Oniguruma or `fancy-regex`) and tree-sitter, so every language
   extension's grammar highlights exactly like VS Code.
4. **Extension host:** run VS Code extensions unchanged by hosting Node with the upstream
   `extensionHostProcess` and implementing the main-thread side of its RPC (RSCode's route),
   starting with the commands/languages/workspace/window namespaces.
5. Snippets, code actions, inlay hints, semantic tokens, peek views, outline, timeline.
6. Performance work: red-black piece tree, GPU text atlas, large-file mode; packaging & updates.
