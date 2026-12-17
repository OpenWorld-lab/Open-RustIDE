//! Color themes in VS Code's format: `colors` (workbench color ids), `tokenColors`
//! (TextMate scope rules) and `include` (a base theme file, merged under this one).
//! Open RustIDE ships its own two defaults built from a small palette; any VS Code theme file
//! from an installed extension loads through the same code.

use rustide_config::jsonc;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub type Rgba = [u8; 4];

#[derive(Clone, Debug)]
pub struct TokenRule {
    pub scopes: Vec<String>,
    pub foreground: Option<Rgba>,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub dark: bool,
    pub colors: HashMap<String, Rgba>,
    pub rules: Vec<TokenRule>,
}

pub fn parse_hex(s: &str) -> Option<Rgba> {
    let h = s.strip_prefix('#')?;
    let p = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
    match h.len() {
        3 => Some([p(0, 1)? * 17, p(1, 1)? * 17, p(2, 1)? * 17, 255]),
        4 => Some([p(0, 1)? * 17, p(1, 1)? * 17, p(2, 1)? * 17, p(3, 1)? * 17]),
        6 => Some([p(0, 2)?, p(2, 2)?, p(4, 2)?, 255]),
        8 => Some([p(0, 2)?, p(2, 2)?, p(4, 2)?, p(6, 2)?]),
        _ => None,
    }
}

impl Theme {
    pub fn color(&self, key: &str) -> Option<Rgba> {
        self.colors.get(key).copied()
    }

    /// The first color found among `keys`, else `fallback`.
    pub fn pick(&self, keys: &[&str], fallback: Rgba) -> Rgba {
        keys.iter().find_map(|k| self.color(k)).unwrap_or(fallback)
    }

    /// TextMate-style matching: a rule scope matches when it is a dot-segment prefix of the
    /// token scope; the longest matching rule scope wins, later rules win ties.
    pub fn token_style(&self, scope: &str) -> Option<&TokenRule> {
        let mut best: Option<(&TokenRule, usize)> = None;
        for r in &self.rules {
            for s in &r.scopes {
                let s = s.trim();
                let matches = scope == s || (scope.starts_with(s) && scope.as_bytes().get(s.len()) == Some(&b'.'));
                if matches && r.foreground.is_some() && best.map(|(_, l)| s.len() >= l).unwrap_or(true) {
                    best = Some((r, s.len()));
                }
            }
        }
        best.map(|(r, _)| r)
    }

    pub fn load_file(path: &Path, name: &str, ui_theme: &str) -> Result<Theme, String> {
        let mut t = Theme { name: name.to_string(), dark: ui_theme != "vs", colors: HashMap::new(), rules: Vec::new() };
        t.merge_file(path, 0)?;
        Ok(t)
    }

    fn merge_file(&mut self, path: &Path, depth: usize) -> Result<(), String> {
        if depth > 8 {
            return Err("theme include chain too deep".into());
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v = jsonc::parse(&text)?;
        if let Some(inc) = v["include"].as_str() {
            if let Some(dir) = path.parent() {
                self.merge_file(&dir.join(inc), depth + 1)?;
            }
        }
        self.merge_value(&v);
        Ok(())
    }

    pub fn merge_value(&mut self, v: &Value) {
        if let Some(type_) = v["type"].as_str() {
            self.dark = type_ != "light" && type_ != "hcLight";
        }
        if let Some(c) = v["colors"].as_object() {
            for (k, val) in c {
                if let Some(rgba) = val.as_str().and_then(parse_hex) {
                    self.colors.insert(k.clone(), rgba);
                }
            }
        }
        if let Some(rules) = v["tokenColors"].as_array() {
            for r in rules {
                let scopes: Vec<String> = match &r["scope"] {
                    Value::String(s) => s.split(',').map(|x| x.trim().to_string()).collect(),
                    Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                    _ => vec![String::new()],
                };
                let st = r["settings"]["fontStyle"].as_str().unwrap_or("");
                self.rules.push(TokenRule {
                    scopes,
                    foreground: r["settings"]["foreground"].as_str().and_then(parse_hex),
                    bold: st.contains("bold"),
                    italic: st.contains("italic"),
                });
            }
        }
    }

    fn from_palette(name: &str, dark: bool, colors: &[(&str, &str)], tokens: &[(&str, &str)]) -> Theme {
        let mut t = Theme { name: name.into(), dark, colors: HashMap::new(), rules: Vec::new() };
        for (k, v) in colors {
            if let Some(c) = parse_hex(v) {
                t.colors.insert(k.to_string(), c);
            }
        }
        for (scopes, fg) in tokens {
            t.rules.push(TokenRule { scopes: scopes.split(',').map(|s| s.trim().to_string()).collect(), foreground: parse_hex(fg), bold: false, italic: false });
        }
        t
    }

    /// Default dark theme. Workbench colors follow the values VS Code 1.151's default dark
    /// theme uses for these ids (see MECHANICS.md); token colors are Open RustIDE's palette.
    pub fn default_dark() -> Theme {
        Theme::from_palette(
            "Dark 2026",
            true,
            &[
                ("foreground", "#bfbfbf"),
                ("focusBorder", "#3994BCB3"),
                ("editor.background", "#121314"),
                ("editor.foreground", "#BBBEBF"),
                ("editorLineNumber.foreground", "#858889"),
                ("editorLineNumber.activeForeground", "#BBBEBF"),
                ("editor.selectionBackground", "#276782dd"),
                ("editor.lineHighlightBackground", "#242526"),
                ("editor.findMatchBackground", "#9E6A03"),
                ("editor.findMatchHighlightBackground", "#9E6A0366"),
                ("editorCursor.foreground", "#BBBEBF"),
                ("editorWhitespace.foreground", "#3B3C3D"),
                ("editorIndentGuide.background1", "#2A2B2C"),
                ("editorWidget.background", "#202122"),
                ("editorWidget.border", "#333536"),
                ("editorError.foreground", "#f48771"),
                ("editorWarning.foreground", "#e5ba7d"),
                ("editorInfo.foreground", "#48A0C7"),
                ("editorGutter.addedBackground", "#2EA043"),
                ("editorGutter.modifiedBackground", "#0078D4"),
                ("editorGutter.deletedBackground", "#F85149"),
                ("sideBar.background", "#191A1B"),
                ("sideBar.foreground", "#bfbfbf"),
                ("sideBarTitle.foreground", "#bfbfbf"),
                ("sideBarSectionHeader.background", "#191A1B"),
                ("activityBar.background", "#191A1B"),
                ("activityBar.foreground", "#bfbfbf"),
                ("activityBar.inactiveForeground", "#8C8C8C"),
                ("activityBar.activeBorder", "#bfbfbf"),
                ("activityBarBadge.background", "#307E9F"),
                ("statusBar.background", "#191A1B"),
                ("statusBar.foreground", "#8C8C8C"),
                ("statusBar.debuggingBackground", "#307E9F"),
                ("statusBarItem.remoteBackground", "#307E9F"),
                ("statusBarItem.remoteForeground", "#FFFFFF"),
                ("titleBar.activeBackground", "#191A1B"),
                ("titleBar.activeForeground", "#bfbfbf"),
                ("tab.activeBackground", "#121314"),
                ("tab.inactiveBackground", "#191A1B"),
                ("tab.activeForeground", "#ededed"),
                ("tab.inactiveForeground", "#8C8C8C"),
                ("tab.activeBorderTop", "#3994BC"),
                ("tab.border", "#191A1B"),
                ("editorGroupHeader.tabsBackground", "#191A1B"),
                ("panel.background", "#191A1B"),
                ("panel.border", "#2A2B2C"),
                ("panelTitle.activeForeground", "#bfbfbf"),
                ("panelTitle.activeBorder", "#3994BC"),
                ("terminal.background", "#191A1B"),
                ("terminal.foreground", "#bfbfbf"),
                ("list.activeSelectionBackground", "#FFFFFF22"),
                ("list.hoverBackground", "#FFFFFF14"),
                ("list.highlightForeground", "#48A0C7"),
                ("input.background", "#191A1B"),
                ("input.border", "#333536"),
                ("input.foreground", "#bfbfbf"),
                ("quickInput.background", "#202122"),
                ("button.background", "#297AA0"),
                ("button.foreground", "#FFFFFF"),
                ("badge.background", "#307E9F"),
                ("badge.foreground", "#FFFFFF"),
                ("descriptionForeground", "#8C8C8C"),
                ("scrollbarSlider.background", "#A8A9AA85"),
                ("gitDecoration.modifiedResourceForeground", "#E2C08D"),
                ("gitDecoration.untrackedResourceForeground", "#73C991"),
                ("gitDecoration.deletedResourceForeground", "#C74E39"),
                ("gitDecoration.addedResourceForeground", "#81B88B"),
                ("minimap.background", "#121314"),
                ("debugIcon.breakpointForeground", "#E51400"),
                ("editor.stackFrameHighlightBackground", "#ffff0033"),
            ],
            &[
                ("comment", "#6A9955"),
                ("string", "#CE9178"),
                ("constant.numeric", "#B5CEA8"),
                ("constant.language", "#569CD6"),
                ("keyword", "#569CD6"),
                ("keyword.control", "#C586C0"),
                ("storage.type", "#569CD6"),
                ("entity.name.function", "#DCDCAA"),
                ("entity.name.type", "#4EC9B0"),
                ("entity.name.tag", "#569CD6"),
                ("variable", "#9CDCFE"),
                ("support.type.property-name", "#9CDCFE"),
                ("punctuation", "#BBBEBF"),
                ("markup.heading", "#569CD6"),
                ("entity.name.macro", "#4FC1FF"),
            ],
        )
    }

    pub fn default_light() -> Theme {
        Theme::from_palette(
            "Light 2026",
            false,
            &[
                ("foreground", "#3B3B3B"),
                ("focusBorder", "#005FB8"),
                ("editor.background", "#FFFFFF"),
                ("editor.foreground", "#3B3B3B"),
                ("editorLineNumber.foreground", "#6E7681"),
                ("editorLineNumber.activeForeground", "#171184"),
                ("editor.selectionBackground", "#ADD6FF"),
                ("editor.lineHighlightBackground", "#F3F3F3"),
                ("editor.findMatchBackground", "#A8AC94"),
                ("editor.findMatchHighlightBackground", "#EA5C0055"),
                ("editorCursor.foreground", "#000000"),
                ("editorWidget.background", "#F8F8F8"),
                ("editorWidget.border", "#E5E5E5"),
                ("editorError.foreground", "#E51400"),
                ("editorWarning.foreground", "#BF8803"),
                ("editorGutter.addedBackground", "#2EA043"),
                ("editorGutter.modifiedBackground", "#005FB8"),
                ("editorGutter.deletedBackground", "#F85149"),
                ("sideBar.background", "#F8F8F8"),
                ("activityBar.background", "#F8F8F8"),
                ("activityBar.foreground", "#1F1F1F"),
                ("activityBar.inactiveForeground", "#616161"),
                ("activityBar.activeBorder", "#005FB8"),
                ("statusBar.background", "#F8F8F8"),
                ("statusBar.foreground", "#3B3B3B"),
                ("statusBarItem.remoteBackground", "#005FB8"),
                ("statusBarItem.remoteForeground", "#FFFFFF"),
                ("titleBar.activeBackground", "#F8F8F8"),
                ("tab.activeBackground", "#FFFFFF"),
                ("tab.inactiveBackground", "#F8F8F8"),
                ("tab.activeForeground", "#3B3B3B"),
                ("tab.inactiveForeground", "#868686"),
                ("tab.activeBorderTop", "#005FB8"),
                ("editorGroupHeader.tabsBackground", "#F8F8F8"),
                ("panel.background", "#F8F8F8"),
                ("panel.border", "#E5E5E5"),
                ("terminal.background", "#F8F8F8"),
                ("terminal.foreground", "#3B3B3B"),
                ("list.activeSelectionBackground", "#E8E8E8"),
                ("list.hoverBackground", "#F2F2F2"),
                ("input.background", "#FFFFFF"),
                ("input.border", "#CECECE"),
                ("quickInput.background", "#F8F8F8"),
                ("button.background", "#005FB8"),
                ("button.foreground", "#FFFFFF"),
                ("badge.background", "#005FB8"),
                ("descriptionForeground", "#616161"),
                ("gitDecoration.modifiedResourceForeground", "#895503"),
                ("gitDecoration.untrackedResourceForeground", "#007100"),
                ("gitDecoration.deletedResourceForeground", "#AD0707"),
            ],
            &[
                ("comment", "#008000"),
                ("string", "#A31515"),
                ("constant.numeric", "#098658"),
                ("constant.language", "#0000FF"),
                ("keyword", "#0000FF"),
                ("keyword.control", "#AF00DB"),
                ("storage.type", "#0000FF"),
                ("entity.name.function", "#795E26"),
                ("entity.name.type", "#267F99"),
                ("entity.name.tag", "#800000"),
                ("variable", "#001080"),
                ("support.type.property-name", "#0451A5"),
                ("markup.heading", "#800000"),
                ("entity.name.macro", "#0070C1"),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scopes() {
        let t = Theme::default_dark();
        assert_eq!(t.token_style("keyword.control.rust").unwrap().foreground, parse_hex("#C586C0"));
        assert_eq!(t.token_style("keyword.other").unwrap().foreground, parse_hex("#569CD6"));
        assert_eq!(parse_hex("#3994BCB3"), Some([0x39, 0x94, 0xBC, 0xB3]));
    }
}
