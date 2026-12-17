# Mechanics sheet — values read from VS Code 1.151.0

## Decompiling the target itself (Ghidra, Deep mode)

`VSCodeUserSetup-x64-1.151.0.exe` was opened and decompiled. It is the Inno Setup 6.4 loader:

| Function | What it does |
|---|---|
| `entry` 0x4a7f98 | Gets the offset table, opens its own file, seeks to the appended setup data, reads 64 bytes and compares them with `"Inno Setup Setup Data (6.4.0.1)"` (string at 0x4ac3ec); then reads a 0x141-byte header and `count` file entries of 0x3d bytes each, and jumps into the setup. |
| `FUN_004a1b68` 0x4a1b68 | `FindResourceW(RT_RCDATA, 11111)`; the resource must be exactly 0x2c bytes (the offset table), else abort. |
| `FUN_004a19ac` | Abort path ("setup corrupted") taken on every failed check. |

A string search of the whole program for editor names, settings and messages (`fontSize`,
`tabSize`, `settings.json`, `keybindings`, `terminal`, `git`, `Code.exe`, `PATH`) found none:
the editor is compressed inside the payload, so no editor rule can be read from this
executable's code. None of the loader's values applies to an editor's behaviour, so the build
does not change because of them. Every editor value below was read from the code the
installer unpacks (the installed copy of the same version), at the byte offsets given.

The target given was the Inno Setup installer (`VSCodeUserSetup-x64-1.151.0.exe`, Delphi
stub, packed payload). Its own code only installs files, so the editor's behaviour was read
from the installed copy of the same version (`resources/app/out/vs/workbench/workbench.desktop.main.js`,
26 MB, and `extensions/git/dist/main.js`). "Offset" is the byte offset in that file
(evidence ids are in the Craft Anything investigation). Nothing below is pasted code; Ferrite's
implementation is written from these facts.

| Value | Where it is used in Ferrite | Source |
|---|---|---|
| Editor font: `Consolas, 'Courier New', monospace` (Win), `Menlo, Monaco...` (mac), `'Droid Sans Mono'` (Linux) | `config/defaults.rs`, font loading | workbench.js 0x6353e |
| Font size 14 (12 on macOS) | `editor.fontSize` default | workbench.js 0x6353e |
| `lineHeight: 0` → fontSize × 1.35 (× 1.5 on macOS), min 8, values < 8 are multipliers | `Settings::line_height` | workbench.js 0x62ba3 (`Mzo=Wt?1.5:1.35,Pzo=8`) |
| tabSize 4, indentSize 4, insertSpaces true, detectIndentation true, trimAutoWhitespace true | `EditorOptions`, defaults | workbench.js (`a_={tabSize:4,...}`) |
| Word separators `` `~!@#$%^&*()-=+[{]}\|;:'",.<>/? `` | `text/word.rs` | workbench.js (`M2=`) |
| Cursor blink interval 500 ms | `style::CURSOR_BLINK_MS` | workbench.js 0x13eb82 |
| `editor.quickSuggestionsDelay` 10 ms, `editor.hover.delay` 300 ms | suggest / hover | workbench.js options table |
| `mouseWheelScrollSensitivity` 1, `fastScrollSensitivity` 5 (Alt) | editor scrolling | workbench.js options table |
| `stopRenderingLineAfter` 10000 | editor rendering | workbench.js options table |
| `renderWhitespace` "selection", `cursorBlinking` "blink", `wordWrap` "off" | defaults | workbench.js options table |
| `minimap.maxColumn` 120 | minimap | workbench.js |
| `files.autoSave` "off", `files.autoSaveDelay` 1000 ms | auto save | workbench.js |
| `files.exclude` `**/.git, **/.svn, **/.hg, **/.jj, **/.DS_Store, **/Thumbs.db` | explorer, search, watcher | workbench.js |
| `files.trimTrailingWhitespace` false, `files.insertFinalNewline` false | save | workbench.js |
| `search.maxResults` 20000 | text search | workbench.js 0x43ab5d (`Mge=2e4`) |
| `terminal.integrated.scrollback` 1000 | terminal screen | workbench.js |
| `workbench.editor.enablePreview` true, `workbench.sideBar.location` "left" | tabs, layout | workbench.js |
| Default color theme "Dark 2026" (`2026-dark.json`: editor #121314, chrome #191A1B, accent #3994BC) | `Theme::default_dark` | workbench.js 0x3dfeea + theme file |
| Activity bar 48 px wide, actions 48 px tall | `style.rs` | workbench.js (`ACTIVITYBAR_WIDTH=48`) |
| Status bar 22 px, 12 px font | `style.rs` | workbench.js `HEIGHT=22`, workbench.css |
| Editor tab height 35 px | `style.rs` | workbench.js `EDITOR_TAB_HEIGHT={normal:35,...}` |
| Git status = `git status -z -uall`, env `GIT_OPTIONAL_LOCKS=0` | `ferrite-git` | git/dist/main.js 0x610d8 |
| LSP/DAP base protocol `Content-Length:` framing | `ferrite-rpc` | json-language-features client bundle |

## Estimated (looked for, not confirmed)

- Explorer indent 8 px per level, list rows 22 px, breadcrumbs 22 px, title bar 30 px (VS Code's custom title bar is taller; Ferrite uses a native window frame plus a menu row).
- Minimap: 2 px per line, ~0.9 px per char, 90 px wide (VS Code derives it from scale and pixel ratio).
- Typing undo groups merge until the cursor moves (VS Code also breaks groups on other events).
- File watcher polls every 1.5 s (VS Code uses the native parcel watcher).

## Where Ferrite differs on purpose

- Text buffer: piece table with per-buffer line-feed indexes like VS Code's piece tree, but the pieces live in a vector with a lazily rebuilt line-start index (and compaction past 8192 pieces) instead of a red-black tree.
- Highlighting: built-in incremental lexers that emit TextMate scope names (any VS Code theme colours them); TextMate grammars / tree-sitter are planned.
- Extensions: manifests, themes and language configurations are read natively; running extension JavaScript is not yet available (see PLAN.md).
