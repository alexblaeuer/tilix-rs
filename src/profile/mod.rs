/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Profiles.

pub mod scheme;
pub mod switch;

use gio::prelude::*;

use crate::{app, settings};

/// UUID of the profile Tilix ships with.
const BUILT_IN_UUID: &str = "2b7c4080-0ddd-46c5-8f23-563fd3ba789d";

/// Name of a profile that nobody has named yet.
pub const NEW_NAME: &str = "Unnamed";

pub struct Profile {
    pub uuid: String,
    pub name: String,
}

/// The UUIDs of all profiles. Leaves out what cannot be part of a settings path,
/// since GSettings would end the program over it.
pub fn uuids() -> Vec<String> {
    let list = settings::profile_list().strv("list");
    let uuids = list.iter().filter(|u| is_valid(u));
    uuids.map(|u| u.to_string()).collect()
}

fn is_valid(uuid: &str) -> bool {
    !uuid.is_empty() && !uuid.contains('/')
}

pub fn all() -> Vec<Profile> {
    let profiles = uuids().into_iter().map(|uuid| Profile {
        name: visible_name(&uuid),
        uuid,
    });
    profiles.collect()
}

pub fn exists(uuid: &str) -> bool {
    uuids().iter().any(|u| u == uuid)
}

pub fn uuid_from_name(name: &str) -> Option<String> {
    all().into_iter().find(|p| p.name == name).map(|p| p.uuid)
}

fn visible_name(uuid: &str) -> String {
    display_name(uuid, &settings::profile(uuid).string("visible-name"))
}

/// The built-in profile is called "Default" until someone renames it.
pub fn display_name(uuid: &str, stored: &str) -> String {
    if uuid == BUILT_IN_UUID && stored == NEW_NAME {
        "Default".to_owned()
    } else {
        stored.to_owned()
    }
}

/// UUID of the profile new terminals use. Falls back to the built-in one.
pub fn default_uuid() -> String {
    let uuid = settings::profile_list().string("default");
    if !is_valid(&uuid) {
        BUILT_IN_UUID.to_owned()
    } else {
        uuid.into()
    }
}

pub fn set_default(uuid: &str) -> Result<(), glib::BoolError> {
    settings::profile_list().set_string("default", uuid)
}

/// Makes a profile with default settings and returns its UUID.
pub fn create(name: &str) -> Result<String, glib::BoolError> {
    let uuid = glib::uuid_string_random();
    settings::profile(&uuid).set_string("visible-name", name)?;
    let list = settings::profile_list();
    let mut uuids = list.strv("list");
    uuids.push(uuid.clone());
    list.set_strv("list", uuids)?;
    Ok(uuid.into())
}

/// Copies a profile. The shortcut stays with the original, since it can only
/// select one of them.
pub fn duplicate(uuid: &str) -> Result<String, glib::BoolError> {
    let copy = create(&format!("{} (Copy)", visible_name(uuid)))?;
    let (from, to) = (settings::profile(uuid), settings::profile(&copy));
    for key in settings::schema(settings::PROFILE_ID).list_keys() {
        if key != "visible-name"
            && key != "shortcut"
            && let Some(value) = from.user_value(&key)
        {
            to.set_value(&key, &value)?;
        }
    }
    Ok(copy)
}

/// Deletes a profile. Terminals that use it change to the default one.
pub fn delete(uuid: &str) -> Result<(), glib::BoolError> {
    let list = settings::profile_list();
    let mut uuids = uuids();
    uuids.retain(|u| u != uuid);
    let Some(first) = uuids.first() else {
        return Ok(());
    };
    if default_uuid() == uuid {
        list.set_string("default", first)?;
    }
    list.set("list", &uuids)?;
    app::replace_profile(uuid, &default_uuid());
    // GSettings cannot remove the profile itself, only its values.
    let profile = settings::profile(uuid);
    for key in settings::schema(settings::PROFILE_ID).list_keys() {
        profile.reset(&key);
    }
    Ok(())
}
