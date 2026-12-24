/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Color schemes, in the same JSON format as Tilix.
//!
//! Choosing one is part of the profile editor, which comes in milestone 4.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use gtk::gdk::RGBA;
use serde_json::{Map, Value};

const PALETTE_SIZE: usize = 16;
const RESOURCE_PATH: &str = "/io/github/alexblaeuer/TilixRs/schemes";
/// Our folder and that of Tilix, below the data and configuration folders.
const FOLDERS: [&str; 2] = ["tilix-rs/schemes", "tilix/schemes"];

/// Two colors that are switched on together, for example text and background.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pair {
    pub foreground: Option<RGBA>,
    pub background: Option<RGBA>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorScheme {
    pub name: String,
    pub comment: String,
    pub use_theme_colors: bool,
    pub colors: Pair,
    pub use_highlight: bool,
    pub highlight: Pair,
    pub use_cursor: bool,
    pub cursor: Pair,
    pub use_badge: bool,
    pub badge: Option<RGBA>,
    pub use_bold: bool,
    pub bold: Option<RGBA>,
    pub palette: Vec<RGBA>,
}

impl ColorScheme {
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let root = root.as_object().ok_or("not a JSON object")?;
        let flag = |key: &str| root.get(key) == Some(&Value::Bool(true));
        let pair = |prefix: &str| {
            Ok::<_, String>(Pair {
                foreground: color(root, &format!("{prefix}foreground-color"))?,
                background: color(root, &format!("{prefix}background-color"))?,
            })
        };
        let palette = root.get("palette").and_then(Value::as_array);
        let palette = palette
            .ok_or("'palette' is missing")?
            .iter()
            .map(|value| {
                let text = value.as_str().unwrap_or_default();
                RGBA::parse(text).map_err(|_| format!("'{value}' is not a color"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if palette.len() != PALETTE_SIZE {
            return Err("Color scheme palette requires 16 colors".to_owned());
        }
        if !root.contains_key("use-theme-colors") {
            return Err("'use-theme-colors' is missing".to_owned());
        }
        Ok(Self {
            name: string(root, "name").ok_or("'name' is missing")?,
            comment: string(root, "comment").unwrap_or_default(),
            use_theme_colors: flag("use-theme-colors"),
            colors: pair("")?,
            use_highlight: flag("use-highlight-color"),
            highlight: pair("highlight-")?,
            use_cursor: flag("use-cursor-color"),
            cursor: pair("cursor-")?,
            use_badge: flag("use-badge-color"),
            badge: color(root, "badge-color")?,
            use_bold: flag("use-bold-color"),
            bold: color(root, "bold-color")?,
            palette,
        })
    }

    /// Everything Tilix writes. Tilix writes unset colors as black.
    pub fn to_json(&self) -> String {
        let mut root = Map::new();
        let mut set = |key: &str, value: Value| root.insert(key.to_owned(), value);
        set("name", self.name.as_str().into());
        set("comment", self.comment.as_str().into());
        for (key, color) in [
            ("foreground-color", self.colors.foreground),
            ("background-color", self.colors.background),
            ("highlight-foreground-color", self.highlight.foreground),
            ("highlight-background-color", self.highlight.background),
            ("cursor-foreground-color", self.cursor.foreground),
            ("cursor-background-color", self.cursor.background),
            ("badge-color", self.badge),
            ("bold-color", self.bold),
        ] {
            set(key, hex(color.unwrap_or(RGBA::BLACK)).into());
        }
        for (key, on) in [
            ("use-theme-colors", self.use_theme_colors),
            ("use-highlight-color", self.use_highlight),
            ("use-cursor-color", self.use_cursor),
            ("use-badge-color", self.use_badge),
            ("use-bold-color", self.use_bold),
        ] {
            set(key, on.into());
        }
        let palette: Vec<String> = self.palette.iter().copied().map(hex).collect();
        set("palette", palette.into());
        serde_json::to_string_pretty(&root).expect("strings and booleans always serialize")
    }

    /// Whether both look the same. Colors that are switched off do not count.
    pub fn same_colors(&self, other: &Self) -> bool {
        self.palette == other.palette
            && self.use_theme_colors == other.use_theme_colors
            // Tilix has this condition the wrong way round.
            && (self.use_theme_colors || self.colors == other.colors)
            && self.use_highlight == other.use_highlight
            && (!self.use_highlight || self.highlight == other.highlight)
            && self.use_cursor == other.use_cursor
            && (!self.use_cursor || self.cursor == other.cursor)
            && self.use_badge == other.use_badge
            && (!self.use_badge || self.badge == other.badge)
            && self.use_bold == other.use_bold
            && (!self.use_bold || self.bold == other.bold)
    }
}

fn string(root: &Map<String, Value>, key: &str) -> Option<String> {
    root.get(key)?.as_str().map(str::to_owned)
}

/// Missing and empty colors are fine, others have to be valid.
fn color(root: &Map<String, Value>, key: &str) -> Result<Option<RGBA>, String> {
    match string(root, key).filter(|text| !text.is_empty()) {
        None => Ok(None),
        Some(text) => RGBA::parse(&text)
            .map(Some)
            .map_err(|_| format!("'{text}' is not a color")),
    }
}

fn hex(color: RGBA) -> String {
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        byte(color.red()),
        byte(color.green()),
        byte(color.blue())
    )
}

/// All schemes by name: the built-in ones, those installed for Tilix or for us,
/// and the user's own. Files that are the same scheme count once.
pub fn load_all() -> Vec<ColorScheme> {
    let mut texts = Vec::new();
    let flags = gio::ResourceLookupFlags::NONE;
    for name in gio::resources_enumerate_children(RESOURCE_PATH, flags).unwrap_or_default() {
        let path = format!("{RESOURCE_PATH}/{name}");
        if let Ok(data) = gio::resources_lookup_data(&path, flags) {
            texts.push((path, String::from_utf8_lossy(&data).into_owned()));
        }
    }
    let mut bases = glib::system_data_dirs();
    bases.push(glib::user_config_dir());
    for base in bases {
        for path in FOLDERS.iter().flat_map(|f| json_files(&base.join(f))) {
            match std::fs::read_to_string(&path) {
                Ok(text) => texts.push((path.display().to_string(), text)),
                Err(error) => glib::g_warning!("tilix-rs", "{}: {error}", path.display()),
            }
        }
    }
    let mut schemes: Vec<ColorScheme> = Vec::new();
    for (path, text) in texts {
        match ColorScheme::parse(&text) {
            Ok(new) => {
                if !schemes
                    .iter()
                    .any(|s| s.name == new.name && s.same_colors(&new))
                {
                    schemes.push(new);
                }
            }
            Err(error) => glib::g_warning!(
                "tilix-rs",
                "File {path} is not a color scheme compliant JSON file: {error}"
            ),
        }
    }
    schemes.sort_by(|a, b| a.name.cmp(&b.name));
    schemes
}

fn json_files(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundled() -> Vec<ColorScheme> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/schemes");
        json_files(&folder)
            .iter()
            .map(|p| ColorScheme::parse(&std::fs::read_to_string(p).unwrap()).unwrap())
            .collect()
    }

    #[test]
    fn schemes_of_tilix_round_trip() {
        let schemes = bundled();
        assert_eq!(schemes.len(), 9);
        for scheme in schemes {
            let again = ColorScheme::parse(&scheme.to_json()).unwrap();
            assert_eq!(again.name, scheme.name);
            assert!(again.same_colors(&scheme), "{}", scheme.name);
        }
    }

    #[test]
    fn matching_ignores_colors_that_are_off() {
        let scheme = bundled().remove(0);
        let mut other = scheme.clone();
        other.name = "Other".to_owned();
        other.use_badge = false;
        let mut scheme = scheme;
        scheme.use_badge = false;
        other.badge = Some(RGBA::RED);
        assert!(scheme.same_colors(&other));

        other.colors.background = Some(RGBA::RED);
        scheme.use_theme_colors = false;
        other.use_theme_colors = false;
        assert!(!scheme.same_colors(&other));
        scheme.use_theme_colors = true;
        other.use_theme_colors = true;
        assert!(scheme.same_colors(&other));
    }

    #[test]
    fn broken_schemes_are_rejected() {
        let bad = |text: &str| ColorScheme::parse(text).unwrap_err();
        assert!(bad("[]").contains("object"));
        assert!(bad(r#"{"name":"x","use-theme-colors":true}"#).contains("palette"));
        assert!(
            bad(r##"{"name":"x","use-theme-colors":true,"palette":["#000000"]}"##).contains("16")
        );
    }

    #[test]
    fn hex_rounds() {
        assert_eq!(hex(RGBA::parse("#1A2B3C").unwrap()), "#1A2B3C");
    }
}
