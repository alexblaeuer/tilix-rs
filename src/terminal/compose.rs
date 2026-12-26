/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Removes what a dead key leaves at the cursor.
//!
//! After a dead key such as ~ the input method shows it at the cursor until the next
//! key completes the character. IBus 1.5.29 (Ubuntu 24.04) does not tell GTK 4 programs
//! when that ends, so VTE would keep drawing it over the cursor.

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib};
use vte4::prelude::*;

use super::TerminalPane;

impl TerminalPane {
    pub(super) fn watch_dead_keys(&self) {
        let keys = gtk::EventControllerKey::new();
        // Before the input method takes the keys.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| {
                pane.note_composing(key);
                glib::Propagation::Proceed
            }
        ));
        // Canceling sends no text. The input method is done with the key by now.
        keys.connect_key_released(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_, _, _, _| pane.clear_composed()
        ));
        // Not the whole pane, which has the search bar too.
        self.imp().scrolled.add_controller(keys);
    }

    fn note_composing(&self, key: gdk::Key) {
        let imp = self.imp();
        let before = imp.composing.get();
        let now = keys_composing(before, key);
        imp.composing.set(now);
        if before > 0 && now == 0 {
            imp.composed.set(true);
        }
    }

    /// Called when the user's text goes to the program, which ends the sequence.
    pub(super) fn composing_done(&self) {
        if self.imp().composing.replace(0) == 0 {
            return;
        }
        self.imp().composed.set(true);
        // Later, because the input method is still busy with the key.
        glib::idle_add_local_full(
            glib::Priority::HIGH,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                #[upgrade_or]
                glib::ControlFlow::Break,
                move || {
                    pane.clear_composed();
                    glib::ControlFlow::Break
                }
            ),
        );
    }

    /// Makes VTE reset its input method, unless the next sequence has begun.
    fn clear_composed(&self) {
        let imp = self.imp();
        if imp.composing.get() > 0 || !imp.composed.replace(false) {
            return;
        }
        // VTE has no function for only that.
        if self.vte().is_input_enabled() {
            self.vte().set_input_enabled(false);
            self.vte().set_input_enabled(true);
        }
    }
}

/// How many keys of an unfinished sequence there are after this one.
fn keys_composing(before: u32, key: gdk::Key) -> u32 {
    match key {
        gdk::Key::Escape => 0,
        gdk::Key::BackSpace => before.saturating_sub(1),
        _ if starts_sequence(key) || (before > 0 && !is_modifier(key)) => before + 1,
        _ => before,
    }
}

fn starts_sequence(key: gdk::Key) -> bool {
    key == gdk::Key::Multi_key || key.name().is_some_and(|name| name.starts_with("dead_"))
}

fn is_modifier(key: gdk::Key) -> bool {
    use gdk::Key;
    matches!(
        key,
        Key::Shift_L
            | Key::Shift_R
            | Key::Control_L
            | Key::Control_R
            | Key::Alt_L
            | Key::Alt_R
            | Key::Meta_L
            | Key::Meta_R
            | Key::Super_L
            | Key::Super_R
            | Key::Caps_Lock
            | Key::Shift_Lock
            | Key::Num_Lock
            | Key::Mode_switch
            | Key::ISO_Level3_Shift
            | Key::ISO_Level5_Shift
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gdk::Key;

    fn after(keys: &[Key]) -> u32 {
        keys.iter()
            .fold(0, |count, key| keys_composing(count, *key))
    }

    #[test]
    fn sequences_are_followed() {
        assert_eq!(after(&[Key::a, Key::BackSpace, Key::Escape]), 0);
        assert_eq!(after(&[Key::ISO_Level3_Shift, Key::dead_tilde]), 1);
        assert_eq!(after(&[Key::dead_tilde, Key::Shift_L]), 1);
        assert_eq!(after(&[Key::dead_tilde, Key::BackSpace]), 0);
        assert_eq!(after(&[Key::dead_tilde, Key::Escape]), 0);
        assert_eq!(after(&[Key::Multi_key, Key::o]), 2);
        assert_eq!(after(&[Key::Multi_key, Key::o, Key::BackSpace]), 1);
    }
}
