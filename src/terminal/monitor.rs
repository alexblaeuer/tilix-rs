/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Notices when commands end and when a quiet terminal prints again.

use std::time::{Duration, Instant};

use gio::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::{TerminalPane, process};

/// Time after a change until we look at the processes. Long enough for the shell
/// to start a command, and to go on to the next one of a list.
const CHECK_DELAY: Duration = Duration::from_millis(300);
/// Time between looks while `${process}` is on and a program runs.
const PROCESS_DELAY: Duration = Duration::from_secs(1);
const LONGEST_COMMAND: usize = 200;

impl TerminalPane {
    /// Whether the user is typing here.
    pub(super) fn has_keyboard(&self) -> bool {
        self.imp().focused.get() && self.window().is_some_and(|w| w.is_active())
    }

    /// Tells the user something about this terminal, if they are not looking.
    pub(super) fn notify_user(&self, summary: &str, body: &str) {
        if let Some(session) = self.session()
            && let Some(window) = session.window()
        {
            window.notify_user(&session, self, summary, body);
        }
    }

    pub(super) fn monitors_process(&self) -> bool {
        self.global().boolean("process-monitor")
    }

    /// Every prompt changes the contents, so nothing has to be polled for this.
    pub(super) fn check_process_later(&self) {
        if !self.imp().process_check_pending.replace(true) {
            self.after(CHECK_DELAY, |pane| {
                pane.imp().process_check_pending.set(false);
                pane.check_process();
            });
        }
    }

    fn after(&self, delay: Duration, run: impl FnOnce(&Self) + 'static) {
        glib::timeout_add_local_once(
            delay,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move || run(&pane)
            ),
        );
    }

    fn check_process(&self) {
        let imp = self.imp();
        let (Some(pty), Some(shell)) = (self.vte().pty(), imp.child_pid.get()) else {
            return;
        };
        let running = process::foreground_pid(&pty, shell);
        if self.monitors_process() {
            let name = process::active_name(&pty, shell);
            if name.is_some() && imp.process_name.replace(name.clone()) != name {
                self.queue_title_update();
            }
            if running.is_some() && !imp.process_watched.replace(true) {
                self.after(PROCESS_DELAY, |pane| {
                    pane.imp().process_watched.set(false);
                    pane.check_process();
                });
            }
        }
        let before = imp.command_running.take();
        let Some(pid) = running else {
            if let Some((_, command)) = before {
                self.command_finished(&command);
            }
            return;
        };
        let now = before.filter(|(known, _)| *known == pid).or_else(|| {
            // A copy of the shell, for a command in parentheses, only has a name.
            let command = process::command_line(pid)
                .filter(|command| process::command_line(shell).as_ref() != Some(command))
                .or_else(|| self.running_process());
            Some((pid, command.unwrap_or_default()))
        });
        imp.command_running.replace(now);
    }

    fn command_finished(&self, command: &str) {
        if self.imp().location.borrow_mut().program_ended() {
            self.location_changed();
        }
        if !self.has_keyboard() {
            let command: String = command.chars().take(LONGEST_COMMAND).collect();
            self.notify_user("Command completed", &command);
        }
    }

    // Silence

    /// Reports output that comes after a long silence, if that is switched on.
    pub(super) fn watch_silence(&self) {
        let imp = self.imp();
        let seconds = self.profile().int("notify-silence-threshold");
        if !imp.monitor_silence.get() || seconds <= 0 {
            imp.last_output.set(None);
            return;
        }
        let now = Instant::now();
        let last = imp.last_output.replace(Some(now));
        let threshold = Duration::from_secs(seconds.unsigned_abs().into());
        if last.is_none_or(|last| now.duration_since(last) <= threshold) {
            return;
        }
        // At a prompt the command has just ended, which is reported already.
        let reports_commands = self.global().boolean("notify-on-process-complete");
        if reports_commands && self.running_process().is_none() {
            return;
        }
        let row = (self.vte().cursor_position().1 - 1).max(0);
        let columns = self.vte().column_count();
        let format = vte4::Format::Text;
        let (text, _) = self.vte().text_range_format(format, row, 0, row, columns);
        let text = text.unwrap_or_default();
        self.notify_user("Terminal Activity", text.trim_end());
    }

    pub(super) fn set_monitor_silence(&self, on: bool) {
        self.imp().monitor_silence.set(on);
        self.queue_title_update();
    }
}
