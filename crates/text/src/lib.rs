//! Open RustIDE text core.
//!
//! The model follows the shape of VS Code's `src/vs/editor/common/model`:
//! a piece table over an immutable original buffer and an append-only added buffer
//! (`PieceTreeTextBuffer`), a text model that owns EOL, version ids and the undo stack
//! (`TextModel`), and a cursor controller that turns commands into edits (`cursor/*`).
//! Nothing here depends on a UI toolkit, so every part is unit-tested.
#![forbid(unsafe_code)]

pub mod diff;
pub mod editor;
pub mod find;
pub mod model;
pub mod piece_table;
pub mod snippet;
pub mod word;

pub use editor::{EditorOptions, EditorState};
pub use model::{Eol, Position, Selection, TextModel};
pub use piece_table::PieceTable;
