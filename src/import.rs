/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! One-time import of the settings of an installed Tilix. Only reads them.

use gio::prelude::*;

use crate::{bookmark, settings};

const GLOBAL_ID: &str = "com.gexperts.Tilix.Settings";
const KEYBINDINGS_ID: &str = "com.gexperts.Tilix.Keybindings";
const PROFILE_LIST_ID: &str = "com.gexperts.Tilix.ProfilesList";
const PROFILE_ID: &str = "com.gexperts.Tilix.Profile";
const PROFILES_PATH: &str = "/com/gexperts/Tilix/profiles/";

/// Pairs of Tilix's settings and ours, or None if Tilix is not installed.
fn pairs() -> Option<Vec<(gio::Settings, gio::Settings)>> {
    let source = gio::SettingsSchemaSource::default()?;
    let profile_schema = source.lookup(PROFILE_ID, true)?;
    let list = settings::foreign(PROFILE_LIST_ID)?;
    let mut pairs = vec![
        (settings::foreign(GLOBAL_ID)?, settings::global()),
        (settings::foreign(KEYBINDINGS_ID)?, settings::keybindings()),
    ];
    for uuid in list.strv("list") {
        let path = format!("{PROFILES_PATH}{uuid}/");
        let theirs = gio::Settings::new_full(
            &profile_schema,
            None::<&gio::SettingsBackend>,
            Some(path.as_str()),
        );
        pairs.push((theirs, settings::profile(&uuid)));
    }
    Some(pairs)
}

/// Whether there is an installed Tilix with settings that someone changed.
pub fn available() -> bool {
    bookmark::can_import()
        || pairs().is_some_and(|pairs| {
            pairs.iter().any(|(theirs, _)| {
                let keys = theirs.settings_schema().map(|s| s.list_keys());
                let mut keys = keys.into_iter().flatten();
                keys.any(|key| theirs.user_value(&key).is_some())
            })
        })
}

/// Copies everything that was changed in Tilix. Our own profiles stay.
pub fn run() {
    report(bookmark::import(), "bookmarks");
    let (Some(pairs), Some(their_list)) = (pairs(), settings::foreign(PROFILE_LIST_ID)) else {
        return;
    };
    for (theirs, ours) in &pairs {
        copy(theirs, ours);
    }
    let our_list = settings::profile_list();
    let mut uuids: Vec<String> = their_list
        .strv("list")
        .iter()
        .map(|u| u.to_string())
        .collect();
    for uuid in our_list.strv("list") {
        if !uuids.iter().any(|u| *u == uuid.as_str()) {
            uuids.push(uuid.to_string());
        }
    }
    let uuids: Vec<&str> = uuids.iter().map(String::as_str).collect();
    report(our_list.set_strv("list", uuids), "list");
    report(
        our_list.set_string("default", &their_list.string("default")),
        "default",
    );
    gio::Settings::sync();
}

fn copy(theirs: &gio::Settings, ours: &gio::Settings) {
    let (Some(their_schema), Some(our_schema)) = (theirs.settings_schema(), ours.settings_schema())
    else {
        return;
    };
    for key in their_schema.list_keys() {
        let Some(value) = theirs.user_value(&key) else {
            continue;
        };
        // Another version of Tilix may have other keys or allow other values.
        if our_schema.has_key(&key) && our_schema.key(&key).range_check(&value) {
            report(ours.set_value(&key, &value), &key);
        }
    }
}

fn report(result: Result<(), impl std::fmt::Display>, key: &str) {
    if let Err(error) = result {
        glib::g_warning!("tilix-rs", "Could not import '{key}': {error}");
    }
}
