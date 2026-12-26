/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Typing in several terminals of a session at once.
//!
//! GTK 4 cannot replay key events as Tilix does. Instead the other terminals get
//! the text that VTE sends to the program in this one.

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;

impl TerminalPane {
    /// Whether what is typed here also goes to other terminals, and back.
    pub(super) fn is_synchronized(&self) -> bool {
        self.imp().sync_override.get()
            && self
                .session()
                .is_some_and(|session| session.is_synchronized())
    }

    /// Shows whether the session synchronizes its terminals.
    pub fn synchronization_changed(&self) {
        let on = self.session().is_some_and(|s| s.is_synchronized());
        self.imp().sync_button.set_visible(on);
        self.queue_title_update();
    }

    pub(super) fn set_sync_override(&self, take_part: bool) {
        self.imp().sync_override.set(take_part);
        self.imp().sync_button.set_tooltip_text(Some(if take_part {
            "Disable input synchronization for this terminal"
        } else {
            "Enable input synchronization for this terminal"
        }));
        self.queue_title_update();
    }

    pub(super) fn watch_input(&self) {
        self.vte().connect_commit(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_, text, size| {
                pane.note_prompt(text);
                if pane.imp().feeding.get() || is_reply(text) {
                    return;
                }
                pane.composing_done();
                if !pane.is_synchronized() {
                    return;
                }
                // Ctrl+Space sends a zero byte, which ends a C string.
                let nothing = "\0".repeat(size as usize);
                let text = if text.is_empty() { &nothing } else { text };
                pane.for_synchronized(|other| other.feed(text));
            }
        ));
    }

    /// Does something in the other terminals that take part.
    pub(super) fn for_synchronized(&self, run: impl Fn(&Self)) {
        if !self.is_synchronized() {
            return;
        }
        let panes = self.session().map(|s| s.panes()).unwrap_or_default();
        for pane in panes {
            if pane != *self && pane.is_synchronized() {
                run(&pane);
            }
        }
    }

    /// Does something here and in the other terminals that take part.
    pub(super) fn here_and_synchronized(&self, run: impl Fn(&Self)) {
        run(self);
        self.for_synchronized(run);
    }

    /// Sends text to the program in this terminal only.
    pub(super) fn feed(&self, text: &str) {
        self.quietly(|vte| vte.feed_child(text.as_bytes()));
        self.scroll_for_input();
    }

    /// Runs something that sends input without passing that on.
    pub(super) fn quietly(&self, run: impl FnOnce(&vte4::Terminal)) {
        let before = self.imp().feeding.replace(true);
        run(self.vte());
        self.imp().feeding.set(before);
    }

    pub(super) fn scroll_for_input(&self) {
        if self.profile().boolean("scroll-on-keystroke") {
            let adjustment = self.imp().scrolled.vadjustment();
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
        }
    }
}

/// Whether the terminal itself sent this: an answer to a program's question, a
/// focus change or a mouse event. Other terminals must not get those.
fn is_reply(text: &str) -> bool {
    if text.starts_with("\x1b]") || text.starts_with("\x1bP") {
        return true;
    }
    let Some(sequence) = text.strip_prefix("\x1b[") else {
        return false;
    };
    let Some(last) = sequence.chars().next_back() else {
        // Alt+[
        return false;
    };
    match last {
        _ if sequence.starts_with(['?', '>', '<', '=', 'M']) => true,
        'I' | 'O' => sequence.len() == 1,
        'c' | 'n' | 't' | 'x' | 'y' => true,
        // A cursor position, unless it is F3 with Shift, Ctrl or the like.
        'R' => {
            let modifier = sequence
                .strip_prefix("1;")
                .and_then(|rest| rest.strip_suffix('R'))
                .and_then(|number| number.parse::<u32>().ok());
            !modifier.is_some_and(|m| (2..=16).contains(&m))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_are_told_from_keys() {
        for reply in [
            "\x1b[2;2R",
            "\x1b[1;80R",
            "\x1b[?65;1;9c",
            "\x1b[>65;7600;1c",
            "\x1b[?2026;2$y",
            "\x1b[4;2$y",
            "\x1b[0n",
            "\x1b[8;24;80t",
            "\x1b[I",
            "\x1b[O",
            "\x1b[<0;10;5M",
            "\x1b[M !!",
            "\x1bP>|VTE(7600)\x1b\\",
            "\x1b]11;rgb:0000/0000/0000\x1b\\",
        ] {
            assert!(is_reply(reply), "{reply:?}");
        }
        for key in [
            "a",
            "é",
            "\r",
            "\x03",
            "\x1b",
            "\x1b[",
            "\x1bc",
            "\x1b[A",
            "\x1bOA",
            "\x1bOR",
            "\x1b[1;5C",
            "\x1b[1;2R",
            "\x1b[15~",
            "\x1b[3;5~",
            "\x1b[Z",
            "\x1b[H",
            "",
        ] {
            assert!(!is_reply(key), "{key:?}");
        }
    }
}
