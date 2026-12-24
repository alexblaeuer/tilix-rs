/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! VTE library functions that the vte4 crate only offers as raw bindings.
#![allow(unsafe_code)]

use glib::translate::from_glib_full;
use vte4::ffi;

/// Version of the VTE library in use, which may be newer than the headers.
pub fn version() -> (u32, u32, u32) {
    // SAFETY: these functions take no arguments and return constants.
    unsafe {
        (
            ffi::vte_get_major_version(),
            ffi::vte_get_minor_version(),
            ffi::vte_get_micro_version(),
        )
    }
}

/// The shell in the user's passwd entry.
pub fn user_shell() -> Option<String> {
    // SAFETY: returns NULL or a newly allocated string that we own, which is
    // what from_glib_full expects.
    unsafe { from_glib_full(ffi::vte_get_user_shell()) }
}
