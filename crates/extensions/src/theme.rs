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
            t.rules.push(TokenRule {
                scopes: scopes.split(',').map(|s| s.trim().to_string()).collect(),
                foreground: parse_hex(fg),
                bold: false,
                italic: false,
            });
        }
        t
    }

    /// Default dark theme: the Open World palette (Open-Build `brand/tokens.json`).
    pub fn default_dark() -> Theme {
        Theme::from_palette(
            "Open World Escuro",
            true,
            &[
                ("openWorld.accentInk", "#6EA2F7"),
                ("openWorld.surface", "#22252A"),
                ("openWorld.windowBackground", "#0B0C0E"),
                ("openWorld.accent", "#4287F5"),
                ("openWorld.cardBorder", "#23272E"),
                ("openWorld.accentSubtle", "#1D3658"),
                ("foreground", "#B3B8C2"),
                ("focusBorder", "#4287F599"),
                ("editor.background", "#101214"),
                ("editor.foreground", "#F2F4F7"),
                ("editorLineNumber.foreground", "#5D646F"),
                ("editorLineNumber.activeForeground", "#B3B8C2"),
                ("editor.selectionBackground", "#1D3658"),
                ("editor.lineHighlightBackground", "#16181D"),
                ("editor.findMatchBackground", "#44341D"),
                ("editor.findMatchHighlightBackground", "#44341D99"),
                ("editorCursor.foreground", "#4287F5"),
                ("editorWhitespace.foreground", "#2D3239"),
                ("editorIndentGuide.background1", "#2D3239"),
                ("editorWidget.background", "#191B1F"),
                ("editorWidget.border", "#2D3239"),
                ("editorError.foreground", "#F37C84"),
                ("editorWarning.foreground", "#F2B74A"),
                ("editorInfo.foreground", "#6EA2F7"),
                ("editorGutter.addedBackground", "#36C976"),
                ("editorGutter.modifiedBackground", "#4287F5"),
                ("editorGutter.deletedBackground", "#F05C66"),
                ("sideBar.background", "#16181D"),
                ("sideBar.foreground", "#B3B8C2"),
                ("sideBarTitle.foreground", "#868C98"),
                ("sideBarSectionHeader.background", "#16181D"),
                ("activityBar.background", "#0B0C0E"),
                ("activityBar.foreground", "#F2F4F7"),
                ("activityBar.inactiveForeground", "#868C98"),
                ("activityBar.activeBorder", "#4287F5"),
                ("activityBarBadge.background", "#1864DC"),
                ("statusBar.background", "#0B0C0E"),
                ("statusBar.foreground", "#868C98"),
                ("statusBar.debuggingBackground", "#1864DC"),
                ("statusBarItem.remoteBackground", "#1864DC"),
                ("statusBarItem.remoteForeground", "#FFFFFF"),
                ("titleBar.activeBackground", "#0B0C0E"),
                ("titleBar.activeForeground", "#B3B8C2"),
                ("tab.activeBackground", "#22252A"),
                ("tab.inactiveBackground", "#101214"),
                ("tab.activeForeground", "#F2F4F7"),
                ("tab.inactiveForeground", "#868C98"),
                ("tab.activeBorderTop", "#4287F5"),
                ("tab.border", "#101214"),
                ("editorGroupHeader.tabsBackground", "#101214"),
                ("panel.background", "#101214"),
                ("panel.border", "#23272E"),
                ("panelTitle.activeForeground", "#F2F4F7"),
                ("panelTitle.activeBorder", "#4287F5"),
                ("terminal.background", "#101214"),
                ("terminal.foreground", "#B3B8C2"),
                ("list.activeSelectionBackground", "#1D3658"),
                ("list.hoverBackground", "#22252A"),
                ("list.highlightForeground", "#6EA2F7"),
                ("input.background", "#101214"),
                ("input.border", "#2D3239"),
                ("input.foreground", "#F2F4F7"),
                ("quickInput.background", "#191B1F"),
                ("button.background", "#1864DC"),
                ("button.foreground", "#FFFFFF"),
                ("badge.background", "#1864DC"),
                ("badge.foreground", "#FFFFFF"),
                ("descriptionForeground", "#868C98"),
                ("scrollbarSlider.background", "#454A5499"),
                ("gitDecoration.modifiedResourceForeground", "#F2B74A"),
                ("gitDecoration.untrackedResourceForeground", "#36C976"),
                ("gitDecoration.deletedResourceForeground", "#F37C84"),
                ("gitDecoration.addedResourceForeground", "#36C976"),
                ("minimap.background", "#101214"),
                ("debugIcon.breakpointForeground", "#F05C66"),
                ("editor.stackFrameHighlightBackground", "#44341D"),
            ],
            &[
                ("comment", "#868C98"),
                ("string", "#36C976"),
                ("constant.numeric", "#F78C45"),
                ("constant.language", "#6EA2F7"),
                ("keyword", "#6EA2F7"),
                ("keyword.control", "#946EED"),
                ("storage.type", "#6EA2F7"),
                ("entity.name.function", "#F2B74A"),
                ("entity.name.type", "#2BBDEE"),
                ("entity.name.tag", "#6EA2F7"),
                ("variable", "#F2F4F7"),
                ("support.type.property-name", "#B3B8C2"),
                ("punctuation", "#B3B8C2"),
                ("markup.heading", "#6EA2F7"),
                ("entity.name.macro", "#FF75FA"),
            ],
        )
    }

    /// Default light theme: the Open World palette, light variant.
    pub fn default_light() -> Theme {
        Theme::from_palette(
            "Open World Claro",
            false,
            &[
                ("openWorld.accentInk", "#0C61E9"),
                ("openWorld.surface", "#ECEEF2"),
                ("openWorld.windowBackground", "#E6E9EE"),
                ("openWorld.accent", "#0C61E9"),
                ("openWorld.cardBorder", "#D6DAE1"),
                ("openWorld.accentSubtle", "#DCE8FC"),
                ("foreground", "#596273"),
                ("focusBorder", "#4287F599"),
                ("editor.background", "#FFFFFF"),
                ("editor.foreground", "#161A22"),
                ("editorLineNumber.foreground", "#A3ABB8"),
                ("editorLineNumber.activeForeground", "#596273"),
                ("editor.selectionBackground", "#E6EFFF"),
                ("editor.lineHighlightBackground", "#F5F7FA"),
                ("editor.findMatchBackground", "#FFF4DB"),
                ("editor.findMatchHighlightBackground", "#FFF4DB99"),
                ("editorCursor.foreground", "#4287F5"),
                ("editorWhitespace.foreground", "#E3E7ED"),
                ("editorIndentGuide.background1", "#E3E7ED"),
                ("editorWidget.background", "#FFFFFF"),
                ("editorWidget.border", "#E3E7ED"),
                ("editorError.foreground", "#C9131F"),
                ("editorWarning.foreground", "#8F600A"),
                ("editorInfo.foreground", "#0C61E9"),
                ("editorGutter.addedBackground", "#36C976"),
                ("editorGutter.modifiedBackground", "#4287F5"),
                ("editorGutter.deletedBackground", "#F05C66"),
                ("sideBar.background", "#F7F8FA"),
                ("sideBar.foreground", "#596273"),
                ("sideBarTitle.foreground", "#7B8493"),
                ("sideBarSectionHeader.background", "#F7F8FA"),
                ("activityBar.background", "#E6E9EE"),
                ("activityBar.foreground", "#161A22"),
                ("activityBar.inactiveForeground", "#7B8493"),
                ("activityBar.activeBorder", "#4287F5"),
                ("activityBarBadge.background", "#1864DC"),
                ("statusBar.background", "#E6E9EE"),
                ("statusBar.foreground", "#7B8493"),
                ("statusBar.debuggingBackground", "#1864DC"),
                ("statusBarItem.remoteBackground", "#1864DC"),
                ("statusBarItem.remoteForeground", "#FFFFFF"),
                ("titleBar.activeBackground", "#E6E9EE"),
                ("titleBar.activeForeground", "#596273"),
                ("tab.activeBackground", "#ECEEF2"),
                ("tab.inactiveBackground", "#FFFFFF"),
                ("tab.activeForeground", "#161A22"),
                ("tab.inactiveForeground", "#7B8493"),
                ("tab.activeBorderTop", "#4287F5"),
                ("tab.border", "#FFFFFF"),
                ("editorGroupHeader.tabsBackground", "#FFFFFF"),
                ("panel.background", "#FFFFFF"),
                ("panel.border", "#D6DAE1"),
                ("panelTitle.activeForeground", "#161A22"),
                ("panelTitle.activeBorder", "#4287F5"),
                ("terminal.background", "#FFFFFF"),
                ("terminal.foreground", "#596273"),
                ("list.activeSelectionBackground", "#DCE8FC"),
                ("list.hoverBackground", "#ECEEF2"),
                ("list.highlightForeground", "#0C61E9"),
                ("input.background", "#F7F8FA"),
                ("input.border", "#E3E7ED"),
                ("input.foreground", "#161A22"),
                ("quickInput.background", "#FFFFFF"),
                ("button.background", "#1864DC"),
                ("button.foreground", "#FFFFFF"),
                ("badge.background", "#1864DC"),
                ("badge.foreground", "#FFFFFF"),
                ("descriptionForeground", "#7B8493"),
                ("scrollbarSlider.background", "#C7CFDB99"),
                ("gitDecoration.modifiedResourceForeground", "#8F600A"),
                ("gitDecoration.untrackedResourceForeground", "#207947"),
                ("gitDecoration.deletedResourceForeground", "#C9131F"),
                ("gitDecoration.addedResourceForeground", "#207947"),
                ("minimap.background", "#FFFFFF"),
                ("debugIcon.breakpointForeground", "#F05C66"),
                ("editor.stackFrameHighlightBackground", "#FFF4DB"),
            ],
            &[
                ("comment", "#7B8493"),
                ("string", "#207947"),
                ("constant.numeric", "#F67D2C"),
                ("constant.language", "#0C61E9"),
                ("keyword", "#0C61E9"),
                ("keyword.control", "#7D4ED0"),
                ("storage.type", "#0C61E9"),
                ("entity.name.function", "#8F600A"),
                ("entity.name.type", "#1595D1"),
                ("entity.name.tag", "#0C61E9"),
                ("variable", "#161A22"),
                ("support.type.property-name", "#596273"),
                ("punctuation", "#596273"),
                ("markup.heading", "#0C61E9"),
                ("entity.name.macro", "#7D4ED0"),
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
        assert_eq!(t.token_style("keyword.control.rust").unwrap().foreground, parse_hex("#946EED"));
        assert_eq!(t.token_style("keyword.other").unwrap().foreground, parse_hex("#6EA2F7"));
        assert_eq!(parse_hex("#3994BCB3"), Some([0x39, 0x94, 0xBC, 0xB3]));
    }
}
