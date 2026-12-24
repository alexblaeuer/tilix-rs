/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! VTE library functions that the vte4 crate only offers as raw bindings.
#![allow(unsafe_code)]

use glib::translate::{ToGlibPtr, from_glib_full};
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

/// What the `setup-context-menu` signal of a terminal says.
#[derive(Debug, PartialEq)]
pub enum ContextMenu {
    /// About to open, at a place if the mouse was used.
    Opening(Option<(f64, f64)>),
    Closed,
}

/// Reads the argument of the `setup-context-menu` signal, which must come
/// straight from the signal handler.
pub fn context_menu(argument: &glib::Value) -> ContextMenu {
    // SAFETY: the type is checked before the cast.
    let event_context = unsafe { ffi::vte_event_context_get_type() };
    let is_context = argument.type_() == unsafe { glib::translate::from_glib(event_context) };
    if !is_context {
        return ContextMenu::Closed;
    }
    // SAFETY: the value holds a VteEventContext pointer, which is a pointer type
    // of GObject. VTE keeps the context alive while the signal runs.
    unsafe {
        let context = glib::gobject_ffi::g_value_get_pointer(argument.to_glib_none().0);
        if context.is_null() {
            return ContextMenu::Closed;
        }
        let (mut x, mut y) = (0.0, 0.0);
        let found = ffi::vte_event_context_get_coordinates(context.cast(), &mut x, &mut y);
        ContextMenu::Opening((found != glib::ffi::GFALSE).then_some((x, y)))
    }
}
