//! Workbench colors resolved from the active theme (VS Code color registry ids), and the
//! layout sizes (see docs/DECISOES.md).

use eframe::egui::Color32;
use rustide_extensions::theme::Theme;

/// Corner radii of the Open World family (Open-Build `brand/BRAND.md`, "Formas").
/// Font family name for titles: Segoe UI Semibold where present, else the UI font.
pub const SEMIBOLD: &str = "semibold";
pub fn semibold(size: f32) -> eframe::egui::FontId {
    eframe::egui::FontId::new(size, eframe::egui::FontFamily::Name(SEMIBOLD.into()))
}

pub const RADIUS_CARD: u8 = 16;
pub const RADIUS_POPOVER: u8 = 14;
pub const RADIUS_CONTROL: u8 = 10;
pub const RADIUS_BUTTON: u8 = 8;
pub const RADIUS_ROW: u8 = 6;
/// Sidebar, editor and panel are cards on the window background, `GAP` apart.
pub const GAP: f32 = 6.0;
pub const ACTIVITYBAR_WIDTH: f32 = 52.0;
pub const ACTIVITY_ACTION_HEIGHT: f32 = 44.0;
pub const STATUSBAR_HEIGHT: f32 = 28.0;
pub const STATUSBAR_FONT: f32 = 12.0;
pub const TAB_HEIGHT: f32 = 40.0;
pub const TITLEBAR_HEIGHT: f32 = 44.0;
pub const BREADCRUMBS_HEIGHT: f32 = 26.0;
pub const PANE_HEADER_HEIGHT: f32 = 28.0;
pub const LIST_ROW_HEIGHT: f32 = 26.0;
pub const UI_FONT: f32 = 13.0;
pub const SCROLLBAR_SIZE: f32 = 14.0;
pub const CURSOR_BLINK_MS: u128 = 500;

pub fn c(v: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(v[0], v[1], v[2], v[3])
}

#[derive(Clone)]
pub struct Palette {
    pub dark: bool,
    /// Window background behind the cards (title bar, activity bar, status bar).
    pub base: Color32,
    pub card_border: Color32,
    /// Raised surfaces: active tab, pressed rows, kbd chips.
    pub surface: Color32,
    pub accent: Color32,
    pub accent_subtle: Color32,
    pub accent_ink: Color32,
    pub fg: Color32,
    pub desc: Color32,
    pub focus: Color32,
    pub editor_bg: Color32,
    pub editor_fg: Color32,
    pub line_num: Color32,
    pub line_num_active: Color32,
    pub selection: Color32,
    pub line_highlight: Color32,
    pub cursor: Color32,
    pub whitespace: Color32,
    pub indent_guide: Color32,
    pub indent_guide_active: Color32,
    pub inlay_fg: Color32,
    pub inlay_bg: Color32,
    pub symbol_highlight: Color32,
    pub brackets: [Color32; 3],
    pub find_match: Color32,
    pub find_match_hl: Color32,
    pub widget_bg: Color32,
    pub widget_border: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub info: Color32,
    pub gutter_added: Color32,
    pub gutter_modified: Color32,
    pub gutter_deleted: Color32,
    pub sidebar_bg: Color32,
    pub sidebar_fg: Color32,
    pub activity_bg: Color32,
    pub activity_fg: Color32,
    pub activity_inactive: Color32,
    pub badge_bg: Color32,
    pub badge_fg: Color32,
    pub status_bg: Color32,
    pub status_fg: Color32,
    pub status_debug_bg: Color32,
    pub title_bg: Color32,
    pub title_fg: Color32,
    pub tab_active_bg: Color32,
    pub tab_active_fg: Color32,
    pub tab_inactive_fg: Color32,
    pub tabs_bg: Color32,
    pub panel_bg: Color32,
    pub panel_border: Color32,
    pub panel_title_active: Color32,
    pub terminal_bg: Color32,
    pub terminal_fg: Color32,
    pub list_active: Color32,
    pub list_hover: Color32,
    pub list_highlight: Color32,
    pub input_bg: Color32,
    pub quick_input_bg: Color32,
    pub button_bg: Color32,
    pub button_fg: Color32,
    pub scrollbar: Color32,
    pub git_modified: Color32,
    pub git_untracked: Color32,
    pub git_deleted: Color32,
    pub git_added: Color32,
    pub breakpoint: Color32,
    pub stack_frame: Color32,
    pub minimap_bg: Color32,
    pub ansi: [Color32; 16],
}

impl Palette {
    pub fn from_theme(t: &Theme) -> Palette {
        let d = t.dark;
        let g = |keys: &[&str], dark: [u8; 4], light: [u8; 4]| c(t.pick(keys, if d { dark } else { light }));
        let fg = g(&["foreground"], [0xcc, 0xcc, 0xcc, 255], [0x3b, 0x3b, 0x3b, 255]);
        let editor_bg = g(&["editor.background"], [0x1e, 0x1e, 0x1e, 255], [255, 255, 255, 255]);
        let editor_fg = g(&["editor.foreground", "foreground"], [0xd4, 0xd4, 0xd4, 255], [0, 0, 0, 255]);
        let sidebar_bg = g(&["sideBar.background", "editor.background"], [0x25, 0x25, 0x26, 255], [0xf3, 0xf3, 0xf3, 255]);
        let ansi_default: [[u8; 4]; 16] = if d {
            [
                [0x00, 0x00, 0x00, 255],
                [0xcd, 0x31, 0x31, 255],
                [0x0d, 0xbc, 0x79, 255],
                [0xe5, 0xe5, 0x10, 255],
                [0x24, 0x72, 0xc8, 255],
                [0xbc, 0x3f, 0xbc, 255],
                [0x11, 0xa8, 0xcd, 255],
                [0xe5, 0xe5, 0xe5, 255],
                [0x66, 0x66, 0x66, 255],
                [0xf1, 0x4c, 0x4c, 255],
                [0x23, 0xd1, 0x8b, 255],
                [0xf5, 0xf5, 0x43, 255],
                [0x3b, 0x8e, 0xea, 255],
                [0xd6, 0x70, 0xd6, 255],
                [0x29, 0xb8, 0xdb, 255],
                [0xe5, 0xe5, 0xe5, 255],
            ]
        } else {
            [
                [0x00, 0x00, 0x00, 255],
                [0xcd, 0x31, 0x31, 255],
                [0x10, 0x7c, 0x10, 255],
                [0x94, 0x98, 0x00, 255],
                [0x04, 0x51, 0xa5, 255],
                [0xbc, 0x05, 0xbc, 255],
                [0x05, 0x98, 0xbc, 255],
                [0x55, 0x55, 0x55, 255],
                [0x66, 0x66, 0x66, 255],
                [0xcd, 0x31, 0x31, 255],
                [0x14, 0xce, 0x14, 255],
                [0xb5, 0xba, 0x00, 255],
                [0x04, 0x51, 0xa5, 255],
                [0xbc, 0x05, 0xbc, 255],
                [0x05, 0x98, 0xbc, 255],
                [0xa5, 0xa5, 0xa5, 255],
            ]
        };
        let names = [
            "Black",
            "Red",
            "Green",
            "Yellow",
            "Blue",
            "Magenta",
            "Cyan",
            "White",
            "BrightBlack",
            "BrightRed",
            "BrightGreen",
            "BrightYellow",
            "BrightBlue",
            "BrightMagenta",
            "BrightCyan",
            "BrightWhite",
        ];
        let mut ansi = [Color32::BLACK; 16];
        for i in 0..16 {
            ansi[i] = c(t.color(&format!("terminal.ansi{}", names[i])).unwrap_or(ansi_default[i]));
        }
        Palette {
            dark: d,
            base: g(&["openWorld.windowBackground"], [0x0b, 0x0c, 0x0e, 255], [0xe6, 0xe9, 0xee, 255]),
            card_border: g(&["openWorld.cardBorder"], [0x23, 0x27, 0x2e, 255], [0xd6, 0xda, 0xe1, 255]),
            surface: g(&["openWorld.surface"], [0x22, 0x25, 0x2a, 255], [0xec, 0xee, 0xf2, 255]),
            accent: g(&["openWorld.accent"], [0x42, 0x87, 0xf5, 255], [0x0c, 0x61, 0xe9, 255]),
            accent_subtle: g(&["openWorld.accentSubtle"], [0x1d, 0x36, 0x58, 255], [0xdc, 0xe8, 0xfc, 255]),
            accent_ink: g(&["openWorld.accentInk"], [0x6e, 0xa2, 0xf7, 255], [0x0c, 0x61, 0xe9, 255]),
            fg,
            desc: g(&["descriptionForeground"], [0x9d, 0x9d, 0x9d, 255], [0x71, 0x71, 0x71, 255]),
            focus: g(&["focusBorder"], [0x00, 0x7f, 0xd4, 255], [0x00, 0x5f, 0xb8, 255]),
            editor_bg,
            editor_fg,
            line_num: g(&["editorLineNumber.foreground"], [0x85, 0x85, 0x85, 255], [0x6e, 0x76, 0x81, 255]),
            line_num_active: g(&["editorLineNumber.activeForeground", "editor.foreground"], [0xc6, 0xc6, 0xc6, 255], [0x0b, 0x21, 0x6f, 255]),
            selection: g(&["editor.selectionBackground"], [0x26, 0x4f, 0x78, 255], [0xad, 0xd6, 0xff, 255]),
            line_highlight: g(&["editor.lineHighlightBackground"], [0x28, 0x28, 0x28, 255], [0xf3, 0xf3, 0xf3, 255]),
            cursor: g(&["editorCursor.foreground", "editor.foreground"], [0xae, 0xaf, 0xad, 255], [0, 0, 0, 255]),
            whitespace: g(&["editorWhitespace.foreground"], [0x3b, 0x3a, 0x32, 255], [0xbf, 0xbf, 0xbf, 255]),
            indent_guide_active: g(
                &["editorIndentGuide.activeBackground1", "editorIndentGuide.activeBackground"],
                [0x70, 0x76, 0x80, 255],
                [0x93, 0x93, 0x93, 255],
            ),
            inlay_fg: g(&["editorInlayHint.foreground"], [0x96, 0x96, 0x96, 255], [0x6e, 0x6e, 0x6e, 255]),
            inlay_bg: g(&["editorInlayHint.background"], [0x2a, 0x2a, 0x2a, 255], [0xec, 0xec, 0xec, 255]),
            symbol_highlight: g(&["editor.wordHighlightBackground"], [0x57, 0x57, 0x57, 0x90], [0x57, 0x57, 0x57, 0x40]),
            brackets: [
                g(&["editorBracketHighlight.foreground1"], [0xff, 0xd7, 0x00, 255], [0x04, 0x31, 0xfa, 255]),
                g(&["editorBracketHighlight.foreground2"], [0xda, 0x70, 0xd6, 255], [0x31, 0x93, 0x31, 255]),
                g(&["editorBracketHighlight.foreground3"], [0x17, 0x9f, 0xff, 255], [0x7b, 0x38, 0x14, 255]),
            ],
            indent_guide: g(&["editorIndentGuide.background1", "editorIndentGuide.background"], [0x40, 0x40, 0x40, 255], [0xd3, 0xd3, 0xd3, 255]),
            find_match: g(&["editor.findMatchBackground"], [0x51, 0x5c, 0x6a, 255], [0xa8, 0xac, 0x94, 255]),
            find_match_hl: g(&["editor.findMatchHighlightBackground"], [0xea, 0x5c, 0x00, 0x55], [0xea, 0x5c, 0x00, 0x55]),
            widget_bg: g(&["editorWidget.background"], [0x25, 0x25, 0x26, 255], [0xf3, 0xf3, 0xf3, 255]),
            widget_border: g(&["editorWidget.border", "widget.border"], [0x45, 0x45, 0x45, 255], [0xc8, 0xc8, 0xc8, 255]),
            error: g(&["editorError.foreground", "errorForeground"], [0xf1, 0x4c, 0x4c, 255], [0xe5, 0x14, 0x00, 255]),
            warning: g(&["editorWarning.foreground"], [0xcc, 0xa7, 0x00, 255], [0xbf, 0x88, 0x03, 255]),
            info: g(&["editorInfo.foreground"], [0x37, 0x94, 0xff, 255], [0x1a, 0x85, 0xff, 255]),
            gutter_added: g(&["editorGutter.addedBackground"], [0x2e, 0xa0, 0x43, 255], [0x2e, 0xa0, 0x43, 255]),
            gutter_modified: g(&["editorGutter.modifiedBackground"], [0x00, 0x78, 0xd4, 255], [0x00, 0x5f, 0xb8, 255]),
            gutter_deleted: g(&["editorGutter.deletedBackground"], [0xf8, 0x51, 0x49, 255], [0xf8, 0x51, 0x49, 255]),
            sidebar_bg,
            sidebar_fg: g(&["sideBar.foreground", "foreground"], [0xcc, 0xcc, 0xcc, 255], [0x3b, 0x3b, 0x3b, 255]),
            activity_bg: g(&["activityBar.background"], [0x33, 0x33, 0x33, 255], [0x2c, 0x2c, 0x2c, 255]),
            activity_fg: g(&["activityBar.foreground"], [255, 255, 255, 255], [255, 255, 255, 255]),
            activity_inactive: g(&["activityBar.inactiveForeground"], [0x85, 0x85, 0x85, 255], [0x61, 0x61, 0x61, 255]),
            badge_bg: g(&["activityBarBadge.background", "badge.background"], [0x00, 0x7a, 0xcc, 255], [0x00, 0x5f, 0xb8, 255]),
            badge_fg: g(&["activityBarBadge.foreground", "badge.foreground"], [255, 255, 255, 255], [255, 255, 255, 255]),
            status_bg: g(&["statusBar.background"], [0x00, 0x7a, 0xcc, 255], [0xf8, 0xf8, 0xf8, 255]),
            status_fg: g(&["statusBar.foreground"], [255, 255, 255, 255], [0x3b, 0x3b, 0x3b, 255]),
            status_debug_bg: g(&["statusBar.debuggingBackground"], [0xcc, 0x66, 0x33, 255], [0xfd, 0x71, 0x6a, 255]),
            title_bg: g(&["titleBar.activeBackground"], [0x3c, 0x3c, 0x3c, 255], [0xdd, 0xdd, 0xdd, 255]),
            title_fg: g(&["titleBar.activeForeground"], [0xcc, 0xcc, 0xcc, 255], [0x33, 0x33, 0x33, 255]),
            tab_active_bg: g(&["tab.activeBackground", "editor.background"], [0x1e, 0x1e, 0x1e, 255], [255, 255, 255, 255]),
            tab_active_fg: g(&["tab.activeForeground"], [255, 255, 255, 255], [0x33, 0x33, 0x33, 255]),
            tab_inactive_fg: g(&["tab.inactiveForeground"], [0x96, 0x96, 0x96, 255], [0x8e, 0x8e, 0x8e, 255]),
            tabs_bg: g(&["editorGroupHeader.tabsBackground"], [0x25, 0x25, 0x26, 255], [0xf3, 0xf3, 0xf3, 255]),
            panel_bg: g(&["panel.background", "editor.background"], [0x1e, 0x1e, 0x1e, 255], [255, 255, 255, 255]),
            panel_border: g(&["panel.border"], [0x80, 0x80, 0x80, 0x59], [0x80, 0x80, 0x80, 0x59]),
            panel_title_active: g(&["panelTitle.activeForeground"], [0xe7, 0xe7, 0xe7, 255], [0x42, 0x42, 0x42, 255]),
            terminal_bg: g(&["terminal.background", "panel.background", "editor.background"], [0x1e, 0x1e, 0x1e, 255], [255, 255, 255, 255]),
            terminal_fg: g(&["terminal.foreground", "foreground"], [0xcc, 0xcc, 0xcc, 255], [0x33, 0x33, 0x33, 255]),
            list_active: g(&["list.activeSelectionBackground"], [0x04, 0x39, 0x5e, 255], [0x06, 0x06, 0xff, 0x20]),
            list_hover: g(&["list.hoverBackground"], [0x2a, 0x2d, 0x2e, 255], [0xe8, 0xe8, 0xe8, 255]),
            list_highlight: g(&["list.highlightForeground"], [0x2a, 0xaa, 0xff, 255], [0x00, 0x66, 0xbf, 255]),
            input_bg: g(&["input.background"], [0x3c, 0x3c, 0x3c, 255], [255, 255, 255, 255]),
            quick_input_bg: g(&["quickInput.background", "editorWidget.background"], [0x25, 0x25, 0x26, 255], [0xf3, 0xf3, 0xf3, 255]),
            button_bg: g(&["button.background"], [0x0e, 0x63, 0x9c, 255], [0x00, 0x5f, 0xb8, 255]),
            button_fg: g(&["button.foreground"], [255, 255, 255, 255], [255, 255, 255, 255]),
            scrollbar: g(&["scrollbarSlider.background"], [0x79, 0x79, 0x79, 0x66], [0x64, 0x64, 0x64, 0x66]),
            git_modified: g(&["gitDecoration.modifiedResourceForeground"], [0xe2, 0xc0, 0x8d, 255], [0x89, 0x55, 0x03, 255]),
            git_untracked: g(&["gitDecoration.untrackedResourceForeground"], [0x73, 0xc9, 0x91, 255], [0x00, 0x71, 0x00, 255]),
            git_deleted: g(&["gitDecoration.deletedResourceForeground"], [0xc7, 0x4e, 0x39, 255], [0xad, 0x07, 0x07, 255]),
            git_added: g(&["gitDecoration.addedResourceForeground"], [0x81, 0xb8, 0x8b, 255], [0x58, 0x7c, 0x0c, 255]),
            breakpoint: g(&["debugIcon.breakpointForeground"], [0xe5, 0x14, 0x00, 255], [0xe5, 0x14, 0x00, 255]),
            stack_frame: g(&["editor.stackFrameHighlightBackground"], [0xff, 0xff, 0x00, 0x33], [0xff, 0xff, 0x66, 0x73]),
            minimap_bg: g(&["minimap.background", "editor.background"], [0x1e, 0x1e, 0x1e, 255], [255, 255, 255, 255]),
            ansi,
        }
    }

    pub fn term_color(&self, col: rustide_terminal::Color, fg: bool) -> Color32 {
        use rustide_terminal::Color as C;
        match col {
            C::Default => {
                if fg {
                    self.terminal_fg
                } else {
                    self.terminal_bg
                }
            }
            C::Indexed(i) if i < 16 => self.ansi[i as usize],
            C::Indexed(i) if i < 232 => {
                let i = i - 16;
                let v = |x: u8| if x == 0 { 0 } else { 55 + x * 40 };
                Color32::from_rgb(v(i / 36), v((i / 6) % 6), v(i % 6))
            }
            C::Indexed(i) => {
                let g = 8 + (i - 232) * 10;
                Color32::from_rgb(g, g, g)
            }
            C::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        }
    }
}

/// Paints a list row background inset from the card edges, with rounded corners.
pub fn row_fill(p: &eframe::egui::Painter, r: eframe::egui::Rect, col: Color32) {
    p.rect_filled(r.shrink2(eframe::egui::vec2(6.0, 1.0)), RADIUS_ROW, col);
}

pub const CARD_RADIUS: f32 = 10.0;

/// Fills a card's body before its content is drawn.
pub fn card_bg(p: &eframe::egui::Painter, r: eframe::egui::Rect, fill: Color32) {
    p.rect_filled(r, CARD_RADIUS, fill);
}

/// Rounds a card off after its content is drawn: content is clipped to a plain rectangle,
/// so a band of the window colour just outside the rounded outline hides the square
/// corners, then a hairline border is drawn on top. The band (half the radius) stays
/// inside the `GAP` between cards.
pub fn card_finish(p: &eframe::egui::Painter, r: eframe::egui::Rect, base: Color32, border: Color32) {
    use eframe::egui::{Stroke, StrokeKind};
    let band = CARD_RADIUS * 0.5;
    p.rect_stroke(r.expand(band / 2.0), CARD_RADIUS + band / 2.0, Stroke::new(band, base), StrokeKind::Middle);
    p.rect_stroke(r, CARD_RADIUS, Stroke::new(1.0_f32, border), StrokeKind::Inside);
}

/// A keyboard shortcut drawn as small chips (`Ctrl` `P`), right-aligned at `right`.
/// Returns the width used.
pub fn kbd(p: &eframe::egui::Painter, right: eframe::egui::Pos2, keys: &str, pal: &Palette) -> f32 {
    use eframe::egui::{pos2, vec2, Align2, FontId, Rect};
    let font = FontId::proportional(11.0);
    let mut x = right.x;
    for (ci, chord) in keys.split(' ').filter(|s| !s.is_empty()).rev().enumerate() {
        if ci > 0 {
            x -= 5.0;
        }
        for part in chord.split('+').filter(|s| !s.is_empty()).rev() {
            let g = p.layout_no_wrap(part.to_string(), font.clone(), pal.desc);
            let w = (g.size().x + 10.0).max(18.0);
            let r = Rect::from_min_size(pos2(x - w, right.y - 9.0), vec2(w, 18.0));
            p.rect_filled(r, 4.0, pal.surface);
            p.text(r.center(), Align2::CENTER_CENTER, part, font.clone(), pal.desc);
            x -= w + 3.0;
        }
    }
    right.x - x
}
