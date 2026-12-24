/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Access to the GSettings schemas. Keys, types and defaults match Tilix.

use std::path::Path;

pub const APP_ID: &str = "io.github.alexblaeuer.TilixRs";
pub const GLOBAL_ID: &str = "io.github.alexblaeuer.TilixRs.Settings";
pub const KEYBINDINGS_ID: &str = "io.github.alexblaeuer.TilixRs.Keybindings";
pub const PROFILE_ID: &str = "io.github.alexblaeuer.TilixRs.Profile";
pub const PROFILE_LIST_ID: &str = "io.github.alexblaeuer.TilixRs.ProfilesList";
pub const PROFILES_PATH: &str = "/io/github/alexblaeuer/TilixRs/profiles/";

/// Value Tilix stores for a shortcut that is switched off.
pub const SHORTCUT_DISABLED: &str = "disabled";

/// Finds a schema of ours: the installed one, or the copy made by build.rs.
pub fn schema(id: &str) -> gio::SettingsSchema {
    let default = gio::SettingsSchemaSource::default();
    if !cfg!(debug_assertions)
        && let Some(schema) = default.as_ref().and_then(|s| s.lookup(id, true))
    {
        return schema;
    }
    gio::SettingsSchemaSource::from_directory(Path::new(env!("OUT_DIR")), default.as_ref(), false)
        .ok()
        .and_then(|source| source.lookup(id, true))
        .unwrap_or_else(|| panic!("GSettings schema {id} is not installed"))
}

fn open(id: &str, path: Option<&str>) -> gio::Settings {
    gio::Settings::new_full(&schema(id), None::<&gio::SettingsBackend>, path)
}

pub fn global() -> gio::Settings {
    open(GLOBAL_ID, None)
}

pub fn keybindings() -> gio::Settings {
    open(KEYBINDINGS_ID, None)
}

pub fn profile_list() -> gio::Settings {
    open(PROFILE_LIST_ID, None)
}

pub fn profile(uuid: &str) -> gio::Settings {
    open(PROFILE_ID, Some(&format!("{PROFILES_PATH}{uuid}/")))
}

/// Opens settings that belong to the desktop, if their schema is installed.
pub fn foreign(id: &str) -> Option<gio::Settings> {
    gio::SettingsSchemaSource::default()?
        .lookup(id, true)
        .map(|_| gio::Settings::new(id))
}
