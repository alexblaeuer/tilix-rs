/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Profiles. Creating, cloning and deleting them follows in milestone 4.

pub mod scheme;

use gio::prelude::*;

use crate::settings;

/// UUID of the profile Tilix ships with.
const BUILT_IN_UUID: &str = "2b7c4080-0ddd-46c5-8f23-563fd3ba789d";

pub struct Profile {
    pub uuid: String,
    pub name: String,
}

pub fn all() -> Vec<Profile> {
    let uuids = settings::profile_list().strv("list");
    uuids
        .iter()
        .map(|uuid| Profile {
            uuid: uuid.to_string(),
            name: visible_name(uuid),
        })
        .collect()
}

pub fn exists(uuid: &str) -> bool {
    let uuids = settings::profile_list().strv("list");
    uuids.iter().any(|u| u == uuid)
}

pub fn uuid_from_name(name: &str) -> Option<String> {
    all().into_iter().find(|p| p.name == name).map(|p| p.uuid)
}

/// The built-in profile is called "Default" until someone renames it.
fn visible_name(uuid: &str) -> String {
    let name = settings::profile(uuid).string("visible-name");
    if uuid == BUILT_IN_UUID && name == "Unnamed" {
        "Default".to_owned()
    } else {
        name.into()
    }
}

/// UUID of the profile new terminals use. Falls back to the built-in one.
pub fn default_uuid() -> String {
    let uuid = settings::profile_list().string("default");
    if uuid.is_empty() {
        BUILT_IN_UUID.to_owned()
    } else {
        uuid.into()
    }
}
