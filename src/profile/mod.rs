/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Profiles. Creating, cloning and deleting them follows in a later milestone.

use gio::prelude::*;

use crate::settings;

/// UUID of the profile Tilix ships with.
const BUILT_IN_UUID: &str = "2b7c4080-0ddd-46c5-8f23-563fd3ba789d";

/// UUID of the profile new terminals use. Falls back to the built-in one.
pub fn default_uuid() -> String {
    let uuid = settings::profile_list().string("default");
    if uuid.is_empty() {
        BUILT_IN_UUID.to_owned()
    } else {
        uuid.into()
    }
}
