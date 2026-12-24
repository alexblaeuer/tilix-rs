/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The shortcut table: every key in the Keybindings schema, with its label and group.
//! Default accelerators live in the schema only.

use gtk::prelude::*;

use crate::settings;

pub struct ActionDef {
    /// Key in the Keybindings schema, such as `terminal-copy`.
    pub key: &'static str,
    #[expect(dead_code, reason = "shown by the shortcut editor in milestone 4")]
    pub label: &'static str,
    #[expect(dead_code, reason = "shown by the shortcut editor in milestone 4")]
    pub group: &'static str,
}

impl ActionDef {
    /// The GAction name: the part before the first dash is the action group.
    pub fn detailed_name(&self) -> String {
        self.key.replacen('-', ".", 1)
    }
}

const fn def(key: &'static str, label: &'static str, group: &'static str) -> ActionDef {
    ActionDef { key, label, group }
}

/// Accelerators Tilix always adds, whatever the settings say.
const FIXED_ACCELS: &[(&str, &str)] = &[
    ("terminal-paste", "<Shift><Ctrl>Insert"),
    ("terminal-paste-primary", "<Shift>Insert"),
];

#[rustfmt::skip]
pub const ACTIONS: &[ActionDef] = &[
    def("app-new-window", "Open a new window", "Application"),
    def("app-new-session", "Open a new session", "Application"),
    def("app-preferences", "Open preferences", "Application"),
    def("app-shortcuts", "Show keyboard shortcuts", "Application"),
    def("win-fullscreen", "Toggle fullscreen mode", "Window"),
    def("win-view-sidebar", "View session sidebar", "Window"),
    def("win-switch-to-next-session", "Switch to next session", "Window"),
    def("win-switch-to-previous-session", "Switch to previous session", "Window"),
    def("win-reorder-next-session", "Reorder to next session", "Window"),
    def("win-reorder-previous-session", "Reorder to previous session", "Window"),
    def("win-switch-to-session-1", "Switch to session 1", "Window"),
    def("win-switch-to-session-2", "Switch to session 2", "Window"),
    def("win-switch-to-session-3", "Switch to session 3", "Window"),
    def("win-switch-to-session-4", "Switch to session 4", "Window"),
    def("win-switch-to-session-5", "Switch to session 5", "Window"),
    def("win-switch-to-session-6", "Switch to session 6", "Window"),
    def("win-switch-to-session-7", "Switch to session 7", "Window"),
    def("win-switch-to-session-8", "Switch to session 8", "Window"),
    def("win-switch-to-session-9", "Switch to session 9", "Window"),
    def("win-switch-to-session-0", "Switch to session 10", "Window"),
    def("session-close", "Close the current session", "File"),
    def("session-save", "Save the current session", "File"),
    def("session-save-as", "Save the current session with new filename", "File"),
    def("session-open", "Open a saved session", "File"),
    def("session-add-right", "Add terminal right", "Add"),
    def("session-add-down", "Add terminal down", "Add"),
    def("session-add-auto", "Add terminal automatically", "Add"),
    def("session-resize-terminal-up", "Resize the terminal up", "Resize"),
    def("session-resize-terminal-down", "Resize the terminal down", "Resize"),
    def("session-resize-terminal-left", "Resize the terminal left", "Resize"),
    def("session-resize-terminal-right", "Resize the terminal right", "Resize"),
    def("session-name", "Edit the session name", "Other"),
    def("session-synchronize-input", "Synchronize the input", "Other"),
    def("session-switch-to-next-terminal", "Switch to next terminal", "Switch"),
    def("session-switch-to-previous-terminal", "Switch to previous terminal", "Switch"),
    def("session-switch-to-terminal-up", "Switch to the terminal up", "Switch"),
    def("session-switch-to-terminal-down", "Switch to the terminal down", "Switch"),
    def("session-switch-to-terminal-left", "Switch to the terminal left", "Switch"),
    def("session-switch-to-terminal-right", "Switch to the terminal right", "Switch"),
    def("session-switch-to-terminal-1", "Switch to terminal 1", "Switch"),
    def("session-switch-to-terminal-2", "Switch to terminal 2", "Switch"),
    def("session-switch-to-terminal-3", "Switch to terminal 3", "Switch"),
    def("session-switch-to-terminal-4", "Switch to terminal 4", "Switch"),
    def("session-switch-to-terminal-5", "Switch to terminal 5", "Switch"),
    def("session-switch-to-terminal-6", "Switch to terminal 6", "Switch"),
    def("session-switch-to-terminal-7", "Switch to terminal 7", "Switch"),
    def("session-switch-to-terminal-8", "Switch to terminal 8", "Switch"),
    def("session-switch-to-terminal-9", "Switch to terminal 9", "Switch"),
    def("session-switch-to-terminal-0", "Switch to terminal 10", "Switch"),
    def("terminal-find", "Find", "Find"),
    def("terminal-find-next", "Find next", "Find"),
    def("terminal-find-previous", "Find previous", "Find"),
    def("terminal-copy", "Copy", "Clipboard"),
    def("terminal-copy-as-html", "Copy As HTML", "Clipboard"),
    def("terminal-paste", "Paste", "Clipboard"),
    def("terminal-paste-primary", "Paste selection", "Clipboard"),
    def("terminal-advanced-paste", "Advanced paste", "Clipboard"),
    def("terminal-select-all", "Select all", "Clipboard"),
    def("terminal-unselect-all", "Unselect all", "Clipboard"),
    def("terminal-zoom-in", "Zoom in", "Zoom"),
    def("terminal-zoom-out", "Zoom out", "Zoom"),
    def("terminal-zoom-normal", "Zoom normal size", "Zoom"),
    def("terminal-scroll-up", "Scroll up", "Navigation"),
    def("terminal-scroll-down", "Scroll down", "Navigation"),
    def("terminal-page-up", "Page up", "Navigation"),
    def("terminal-page-down", "Page down", "Navigation"),
    def("terminal-previous-prompt", "Previous prompt", "Navigation"),
    def("terminal-next-prompt", "Next prompt", "Navigation"),
    def("terminal-save", "Save terminal contents", "Other"),
    def("terminal-close", "Close terminal", "Other"),
    def("terminal-maximize", "Maximize terminal", "Other"),
    def("terminal-profile-preference", "Current profile preferences", "Other"),
    def("terminal-reset", "Reset the terminal", "Other"),
    def("terminal-reset-and-clear", "Reset and clear the terminal", "Other"),
    def("terminal-read-only", "Toggle read only", "Other"),
    def("terminal-layout", "Layout options", "Other"),
    def("terminal-insert-number", "Insert terminal number", "Other"),
    def("terminal-insert-password", "Insert password", "Other"),
    def("terminal-select-bookmark", "Select bookmark", "Other"),
    def("terminal-add-bookmark", "Add bookmark", "Other"),
    def("terminal-title-style", "Cycle title style", "Other"),
    def("terminal-monitor-silence", "Monitor silence", "Other"),
    def("terminal-sync-input-override", "Override input synchronization", "Other"),
    def("terminal-file-browser", "Open file browser", "Other"),
    def("terminal-toggle-margin", "Toggle margin", "Other"),
    def("nautilus-open", "Open in Tilix", "Open"),
];

/// Accelerators for one action, given the value stored in settings.
fn accels_for(key: &str, stored: &str) -> Vec<String> {
    let mut accels = Vec::new();
    if !stored.is_empty() && stored != settings::SHORTCUT_DISABLED {
        accels.push(stored.to_owned());
    }
    for (fixed_key, accel) in FIXED_ACCELS {
        if *fixed_key == key && !accels.iter().any(|a| a == accel) {
            accels.push((*accel).to_owned());
        }
    }
    accels
}

/// Applies all shortcuts from settings to the application.
pub fn apply_shortcuts(app: &gtk::Application, keybindings: &gio::Settings) {
    for action in ACTIONS {
        let accels = accels_for(action.key, &keybindings.string(action.key));
        let accels: Vec<&str> = accels.iter().map(String::as_str).collect();
        app.set_accels_for_action(&action.detailed_name(), &accels);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn table_matches_schema() {
        let schema = settings::schema(settings::KEYBINDINGS_ID);
        let schema_keys: BTreeSet<String> =
            schema.list_keys().iter().map(|k| k.to_string()).collect();
        let table: BTreeSet<String> = ACTIONS.iter().map(|a| a.key.to_owned()).collect();
        assert_eq!(schema_keys, table);
        assert_eq!(table.len(), ACTIONS.len(), "duplicate key in table");
    }

    #[test]
    fn action_names_keep_later_dashes() {
        let copy = ACTIONS.iter().find(|a| a.key == "terminal-copy-as-html");
        assert_eq!(copy.unwrap().detailed_name(), "terminal.copy-as-html");
    }

    #[test]
    fn disabled_and_fixed_accels() {
        assert!(accels_for("terminal-reset", "disabled").is_empty());
        assert_eq!(
            accels_for("terminal-paste-primary", "<Shift>Insert").len(),
            1
        );
        assert_eq!(
            accels_for("terminal-paste", "disabled"),
            ["<Shift><Ctrl>Insert"]
        );
    }

    /// CLAUDE.md: every feature is tracked in PARITY.md.
    #[test]
    fn every_key_is_in_parity_md() {
        let parity = include_str!("../PARITY.md");
        for id in [
            settings::GLOBAL_ID,
            settings::PROFILE_ID,
            settings::PROFILE_LIST_ID,
            settings::KEYBINDINGS_ID,
        ] {
            for key in settings::schema(id).list_keys() {
                assert!(
                    parity.contains(&format!("| `{key}` |")),
                    "{key} is missing from PARITY.md"
                );
            }
        }
    }
}
