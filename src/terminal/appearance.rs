/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Applies settings to a terminal, at creation and whenever they change.

use gio::prelude::*;
use gtk::gdk::RGBA;
use gtk::pango::{FontDescription, SCALE};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;
use crate::settings;

const PALETTE_SIZE: usize = 16;
const DEFAULT_FONT_SIZE: i32 = 10;

/// One key per group of settings that are applied together.
const PROFILE_KEYS: &[&str] = &[
    "terminal-bell",
    "allow-bold",
    "rewrap-on-resize",
    "cursor-shape",
    "cursor-blink-mode",
    "text-blink-mode",
    "bold-is-bright",
    "cell-height-scale",
    "cell-width-scale",
    "font",
    "palette",
    "show-scrollbar",
    "scroll-on-output",
    "scroll-on-keystroke",
    "scrollback-lines",
    "backspace-binding",
    "delete-binding",
    "encoding",
    "cjk-utf8-ambiguous-width",
    "select-by-word-chars",
    "terminal-title",
    "custom-hyperlinks",
    "triggers",
    "badge-text",
];

const GLOBAL_KEYS: &[&str] = &[
    "auto-hide-mouse",
    "use-overlay-scrollbar",
    "terminal-title-style",
];

impl TerminalPane {
    pub(super) fn watch_settings(&self) {
        self.global().connect_changed(
            None,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |_, key| pane.apply_global_setting(key)
            ),
        );
        if let Some(desktop) = self.desktop() {
            desktop.connect_changed(
                Some("monospace-font-name"),
                glib::clone!(
                    #[weak(rename_to = pane)]
                    self,
                    move |_, _| pane.apply_font()
                ),
            );
        }
        if let Some(gtk_settings) = gtk::Settings::default() {
            for signal in [
                "notify::gtk-theme-name",
                "notify::gtk-application-prefer-dark-theme",
            ] {
                // GtkSettings outlives the pane; `watch` drops the handler with it.
                gtk_settings.connect_closure(
                    signal,
                    false,
                    glib::closure_local!(
                        #[watch(rename_to = pane)]
                        self,
                        move |_: &gtk::Settings, _: &glib::ParamSpec| pane.apply_colors()
                    ),
                );
            }
        }
    }

    /// Uses the settings of a profile from now on. The previous settings object
    /// goes away together with its signal handler.
    pub(super) fn use_profile(&self, uuid: &str) {
        let profile = settings::profile(uuid);
        profile.connect_changed(
            None,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |_, key| pane.apply_profile_setting(key)
            ),
        );
        self.imp().profile_uuid.replace(uuid.to_owned());
        self.imp().profile.replace(Some(profile));
        for key in PROFILE_KEYS {
            self.apply_profile_setting(key);
        }
    }

    pub(super) fn apply_global_settings(&self) {
        for key in GLOBAL_KEYS {
            self.apply_global_setting(key);
        }
    }

    fn desktop(&self) -> Option<&gio::Settings> {
        self.imp().desktop.get().and_then(Option::as_ref)
    }

    fn apply_global_setting(&self, key: &str) {
        let global = self.global();
        match key {
            "auto-hide-mouse" => self.vte().set_mouse_autohide(global.boolean(key)),
            "use-overlay-scrollbar" => {
                self.imp()
                    .scrolled
                    .set_overlay_scrolling(global.boolean(key));
            }
            "terminal-title-style" | "terminal-title-show-when-single" => {
                let bar = &self.imp().title_bar;
                if global.string("terminal-title-style") == "small" {
                    bar.add_css_class("compact");
                } else {
                    bar.remove_css_class("compact");
                }
                self.update_title_bar_visibility();
            }
            "custom-hyperlinks" => self.load_links(),
            "triggers" => self.load_triggers(),
            "process-monitor" => {
                self.check_process_later();
                self.queue_title_update();
            }
            "always-use-regex-in-search" => self.search_setting_changed(),
            _ => {}
        }
    }

    pub(super) fn update_title_bar_visibility(&self) {
        let global = self.global();
        let visible = global.string("terminal-title-style") != "none"
            && (!self.imp().single.get() || global.boolean("terminal-title-show-when-single"));
        self.imp().title_bar.set_visible(visible);
    }

    fn apply_profile_setting(&self, key: &str) {
        let profile = self.profile();
        let vte = self.vte();
        match key {
            "terminal-bell" => {
                vte.set_audible_bell(matches!(
                    profile.string(key).as_str(),
                    "sound" | "icon-sound"
                ));
            }
            // VTE deprecates these three but still supports them. The bindings
            // leave them out, so they are set as properties.
            "allow-bold" | "rewrap-on-resize" => vte.set_property(key, profile.boolean(key)),
            "encoding" => {
                self.set_encoding(&profile.string(key));
                // The first time comes before there are actions.
                if let Some(action) = self.actions().lookup_action("encoding-select")
                    && let Ok(action) = action.downcast::<gio::SimpleAction>()
                {
                    action.set_state(&self.encoding().to_variant());
                }
            }
            "custom-hyperlinks" => self.load_links(),
            "triggers" => self.load_triggers(),
            "badge-text"
            | "badge-color"
            | "badge-color-set"
            | "badge-position"
            | "badge-use-system-font"
            | "badge-font"
            | "draw-margin" => self.update_backdrop(),
            "cursor-shape" => vte.set_cursor_shape(match profile.string(key).as_str() {
                "ibeam" => vte4::CursorShape::Ibeam,
                "underline" => vte4::CursorShape::Underline,
                _ => vte4::CursorShape::Block,
            }),
            "cursor-blink-mode" => vte.set_cursor_blink_mode(match profile.string(key).as_str() {
                "on" => vte4::CursorBlinkMode::On,
                "off" => vte4::CursorBlinkMode::Off,
                _ => vte4::CursorBlinkMode::System,
            }),
            "text-blink-mode" => vte.set_text_blink_mode(match profile.string(key).as_str() {
                "never" => vte4::TextBlinkMode::Never,
                "focused" => vte4::TextBlinkMode::Focused,
                "unfocused" => vte4::TextBlinkMode::Unfocused,
                _ => vte4::TextBlinkMode::Always,
            }),
            "bold-is-bright" => vte.set_bold_is_bright(profile.boolean(key)),
            "cell-height-scale" => vte.set_cell_height_scale(profile.double(key)),
            "cell-width-scale" => vte.set_cell_width_scale(profile.double(key)),
            "font" | "use-system-font" => self.apply_font(),
            "foreground-color"
            | "background-color"
            | "palette"
            | "use-theme-colors"
            | "background-transparency-percent"
            | "dim-transparency-percent"
            | "bold-color"
            | "bold-color-set"
            | "highlight-colors-set"
            | "highlight-foreground-color"
            | "highlight-background-color"
            | "cursor-colors-set"
            | "cursor-foreground-color"
            | "cursor-background-color" => self.apply_colors(),
            "show-scrollbar" => {
                // External still scrolls, it only leaves the scrollbar out.
                let policy = if profile.boolean(key) {
                    gtk::PolicyType::Automatic
                } else {
                    gtk::PolicyType::External
                };
                self.imp()
                    .scrolled
                    .set_policy(gtk::PolicyType::Never, policy);
            }
            "scroll-on-output" => vte.set_scroll_on_output(profile.boolean(key)),
            "scroll-on-keystroke" => vte.set_scroll_on_keystroke(profile.boolean(key)),
            "scrollback-lines" | "scrollback-unlimited" => {
                let lines = if profile.boolean("scrollback-unlimited") {
                    -1
                } else {
                    profile.int("scrollback-lines")
                };
                vte.set_scrollback_lines(lines.into());
            }
            "backspace-binding" => vte.set_backspace_binding(erase_binding(&profile.string(key))),
            "delete-binding" => vte.set_delete_binding(erase_binding(&profile.string(key))),
            "cjk-utf8-ambiguous-width" => {
                vte.set_cjk_ambiguous_width(if profile.string(key) == "wide" { 2 } else { 1 });
            }
            "select-by-word-chars" => vte.set_word_char_exceptions(&profile.string(key)),
            "terminal-title" => self.queue_title_update(),
            _ => {}
        }
    }

    // Deprecated in VTE, like the settings above.

    pub(super) fn encoding(&self) -> String {
        let encoding = self.vte().property::<Option<String>>("encoding");
        encoding.unwrap_or_default()
    }

    pub(super) fn set_encoding(&self, encoding: &str) {
        self.vte().set_property("encoding", encoding);
    }

    fn apply_font(&self) {
        let profile = self.profile();
        let system = profile
            .boolean("use-system-font")
            .then(|| self.desktop().map(|d| d.string("monospace-font-name")))
            .flatten();
        let name = system.unwrap_or_else(|| profile.string("font"));
        let mut font = FontDescription::from_string(&name);
        if font.size() == 0 {
            font.set_size(DEFAULT_FONT_SIZE * SCALE);
        }
        self.vte().set_font(Some(&font));
        self.update_backdrop();
    }

    pub(super) fn set_focused(&self, focused: bool) {
        self.imp().focused.set(focused);
        if self.profile().int("dim-transparency-percent") > 0 {
            self.apply_colors();
        }
    }

    fn apply_colors(&self) {
        let profile = self.profile();
        let vte = self.vte();
        let color = |key: &str| parse_color(&profile.string(key));
        let color_if = |flag: &str, key: &str| {
            if profile.boolean(flag) {
                color(key)
            } else {
                None
            }
        };

        let (foreground, background) = if profile.boolean("use-theme-colors") {
            self.theme_colors()
        } else {
            (color("foreground-color"), color("background-color"))
        };
        let foreground = foreground.unwrap_or(RGBA::WHITE);
        self.imp().foreground.set(Some(foreground));
        let transparency = profile.int("background-transparency-percent");
        let background = background
            .unwrap_or(RGBA::BLACK)
            .with_alpha(opacity(transparency));

        let dimming = if self.imp().focused.get() {
            0
        } else {
            profile.int("dim-transparency-percent")
        };
        let dimmed = |color: RGBA| dim(color, background, dimming);
        let foreground = dimmed(foreground);
        let bold = color_if("bold-color-set", "bold-color").map(dimmed);

        let palette: Vec<RGBA> = profile
            .strv("palette")
            .iter()
            .filter_map(|c| parse_color(c))
            .map(dimmed)
            .collect();
        // VTE only accepts certain palette sizes, so a broken one is not used.
        let palette: Vec<&RGBA> = if palette.len() == PALETTE_SIZE {
            palette.iter().collect()
        } else {
            Vec::new()
        };

        // Resets all other colors, so those have to follow.
        vte.set_colors(Some(&foreground), Some(&background), &palette);
        vte.set_color_bold(bold.as_ref());
        let highlight = |key| color_if("highlight-colors-set", key);
        vte.set_color_highlight(highlight("highlight-background-color").as_ref());
        vte.set_color_highlight_foreground(highlight("highlight-foreground-color").as_ref());
        let cursor = |key| color_if("cursor-colors-set", key);
        vte.set_color_cursor(cursor("cursor-background-color").as_ref());
        vte.set_color_cursor_foreground(cursor("cursor-foreground-color").as_ref());
        self.update_backdrop();
        self.follow_background();
    }

    /// Text and background color of the GTK theme.
    #[allow(deprecated)] // GTK 4 has no other way to read a named theme color.
    fn theme_colors(&self) -> (Option<RGBA>, Option<RGBA>) {
        let context = self.vte().style_context();
        (
            context.lookup_color("theme_text_color"),
            context.lookup_color("theme_base_color"),
        )
    }
}

fn opacity(transparency_percent: i32) -> f32 {
    (100 - transparency_percent.clamp(0, 100)) as f32 / 100.0
}

/// Moves a color towards white on light backgrounds and black on dark ones.
fn dim(color: RGBA, background: RGBA, percent: i32) -> RGBA {
    let light = background.red() + background.green() + background.blue() > 1.5;
    let target = if light { 1.0 } else { 0.0 };
    let amount = percent.clamp(0, 100) as f32 / 100.0;
    let part = |value: f32| value + (target - value) * amount;
    RGBA::new(
        part(color.red()),
        part(color.green()),
        part(color.blue()),
        color.alpha(),
    )
}

pub(super) fn parse_color(text: &str) -> Option<RGBA> {
    let color = RGBA::parse(text).ok();
    if color.is_none() {
        glib::g_warning!("tilix-rs", "'{text}' is not a color");
    }
    color
}

fn erase_binding(name: &str) -> vte4::EraseBinding {
    match name {
        "ascii-backspace" => vte4::EraseBinding::AsciiBackspace,
        "ascii-delete" => vte4::EraseBinding::AsciiDelete,
        "delete-sequence" => vte4::EraseBinding::DeleteSequence,
        "tty" => vte4::EraseBinding::Tty,
        _ => vte4::EraseBinding::Auto,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_in_both_tilix_formats() {
        // Pickers store 12 digits, color schemes 6.
        assert_eq!(parse_color("#CCCC00000000"), parse_color("#CC0000"));
        assert_eq!(parse_color("nonsense"), None);
    }

    #[test]
    fn dimming_fades_into_the_background() {
        let gray = RGBA::new(0.5, 0.5, 0.5, 1.0);
        assert_eq!(dim(gray, RGBA::BLACK, 50).red(), 0.25);
        assert_eq!(dim(gray, RGBA::WHITE, 50).red(), 0.75);
        assert_eq!(dim(gray, RGBA::WHITE, 0), gray);
    }

    #[test]
    fn transparency() {
        assert_eq!(opacity(0), 1.0);
        assert_eq!(opacity(15), 0.85);
        assert_eq!(opacity(400), 0.0);
    }
}
