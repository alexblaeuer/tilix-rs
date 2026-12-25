/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Smaller tools of a terminal: layout options, saving the output, the bell and
//! the warning about the shell's configuration.

use std::cell::Cell;
use std::time::Duration;

use gio::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;
use super::location::is_local_host;
use super::{shell_setup, spawn};
use crate::bookmark::{self, Kind, Remote};
use crate::prefs::title_entry::{Scope, with_variables};
use crate::window::dialogs;
use crate::{password, settings};

const BELL_TIME: Duration = Duration::from_secs(5);
const DEFAULT_OUTPUT_NAME: &str = "output.txt";
const CONFIG_HELP: &str = "https://gnunn1.github.io/tilix-web/manual/vteconfig/";
/// How long a shell gets to print its first prompt.
const CONFIG_CHECK_DELAY: Duration = Duration::from_secs(2);

thread_local! {
    /// The warning appears once for each run of the application.
    static CONFIG_WARNED: Cell<bool> = const { Cell::new(false) };
}

fn filled(text: glib::GString) -> Option<String> {
    Some(text.into()).filter(|t: &String| !t.is_empty())
}

impl TerminalPane {
    /// Asks for the title, badge and command that replace those of the profile.
    pub(super) fn ask_layout_options(&self) {
        let imp = self.imp();
        let heading = |text: &str| {
            gtk::Label::builder()
                .label(text)
                .xalign(0.0)
                .css_classes(["heading"])
                .build()
        };
        let entry = |text: &str| {
            gtk::Entry::builder()
                .text(text)
                .activates_default(true)
                .hexpand(true)
                .width_chars(30)
                .build()
        };
        let grid = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(6)
            .build();
        let default_title = self.profile().string("terminal-title");
        let current = imp.title_override.borrow().clone();
        let title = entry(current.as_deref().unwrap_or(&default_title));
        let default_badge = self.profile().string("badge-text");
        let badge = entry(&self.badge_template());
        let command = entry(imp.command.borrow().as_deref().unwrap_or_default());
        grid.attach(&heading("Active"), 0, 0, 2, 1);
        grid.attach(&label("Title"), 0, 1, 1, 1);
        grid.attach(&with_variables(&title, Scope::Terminal), 1, 1, 1, 1);
        grid.attach(&label("Badge"), 0, 2, 1, 1);
        grid.attach(&with_variables(&badge, Scope::Terminal), 1, 2, 1, 1);
        grid.attach(&heading("Session Load"), 0, 3, 2, 1);
        grid.attach(&label("Command"), 0, 4, 1, 1);
        grid.attach(&command, 1, 4, 1, 1);
        let content = dialogs::content_box();
        content.append(&grid);
        let note = gtk::Label::builder()
            .label(
                "Active options are always in effect and apply immediately.\n\
                 Session Load options only apply when loading a session file.",
            )
            .xalign(0.0)
            .css_classes(["dim-label"])
            .build();
        content.append(&note);
        let window = dialogs::dialog(
            self.window().as_ref(),
            "Layout Options",
            "OK",
            &content,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                #[strong]
                title,
                move || {
                    // Left as they are, title and badge keep following the profile.
                    let title = filled(title.text()).filter(|t| *t != default_title.as_str());
                    let badge = filled(badge.text()).filter(|b| *b != default_badge.as_str());
                    pane.imp().title_override.replace(title);
                    pane.imp().badge_override.replace(badge);
                    pane.imp().command.replace(filled(command.text()));
                    pane.queue_title_update();
                    pane.grab_focus();
                }
            ),
        );
        window.present();
        title.grab_focus();
    }

    // Assistants

    /// Types a password from the keyring.
    pub(super) fn ask_password(&self) {
        password::show(
            self.window().as_ref(),
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |text| pane.insert(text)
            ),
        );
    }

    /// Types the command of a bookmark.
    pub(super) fn ask_bookmark(&self) {
        bookmark::dialogs::choose(
            self.window().as_ref(),
            false,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |bookmark| {
                    let enter = pane.global().boolean("bookmark-include-return");
                    let end = if enter { "\r" } else { "" };
                    pane.insert(&(bookmark.terminal_command() + end));
                }
            ),
        );
    }

    fn insert(&self, text: &str) {
        self.here_and_synchronized(|pane| pane.feed(text));
        self.grab_focus();
    }

    /// Adds a bookmark for the place this terminal is at.
    pub(super) fn ask_new_bookmark(&self) {
        let place = self.imp().location.borrow().current().clone();
        let kind = if is_local_host(&place.host) {
            Kind::Path(self.local_directory().to_string_lossy().into_owned())
        } else {
            Kind::Remote(Remote {
                host: place.host,
                user: place.user,
                ..Remote::default()
            })
        };
        bookmark::dialogs::add(self.window().as_ref(), Some(kind), None, |_| {});
    }

    /// Saves the whole scrollback as text.
    pub(super) fn ask_file_for_output(&self) {
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        for (name, pattern) in [("All Text Files", "*.txt"), ("All Files", "*")] {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(name));
            filter.add_pattern(pattern);
            filters.append(&filter);
        }
        let dialog = gtk::FileDialog::builder()
            .title("Save Terminal Output")
            .modal(true)
            .filters(&filters)
            .build();
        match self.imp().output_file.borrow().as_ref() {
            Some(file) => dialog.set_initial_file(Some(file)),
            None => dialog.set_initial_name(Some(DEFAULT_OUTPUT_NAME)),
        }
        dialog.save(
            self.window().as_ref(),
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |file| {
                    // An error means that the user cancelled.
                    let Ok(file) = file else { return };
                    if let Err(error) = pane.write_output(&file) {
                        dialogs::error(
                            pane.window().as_ref(),
                            "Could not save the output",
                            error.message(),
                        );
                    }
                    pane.imp().output_file.replace(Some(file));
                }
            ),
        );
    }

    fn write_output(&self, file: &gio::File) -> Result<(), glib::Error> {
        let cancellable = gio::Cancellable::NONE;
        let stream = file.replace(None, false, gio::FileCreateFlags::NONE, cancellable)?;
        self.vte()
            .write_contents_sync(&stream, vte4::WriteFlags::Default, cancellable)?;
        stream.close(cancellable)
    }

    // Bell

    pub(super) fn watch_bell(&self) {
        self.vte().connect_bell(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |vte| {
                if vte.is_mapped() {
                    pane.show_bell();
                } else {
                    pane.imp().bell_missed.set(true);
                }
            }
        ));
        self.vte().connect_map(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| {
                if pane.imp().bell_missed.take() {
                    pane.show_bell();
                }
            }
        ));
    }

    /// Shows the bell in the title bar for a while, if the profile wants that.
    fn show_bell(&self) {
        let imp = self.imp();
        let bell = self.profile().string("terminal-bell");
        if !matches!(bell.as_str(), "icon" | "icon-sound") {
            return;
        }
        imp.bell_icon.set_visible(true);
        imp.bell_icon.start();
        let count = imp.bell_count.get().wrapping_add(1);
        imp.bell_count.set(count);
        glib::timeout_add_local_once(
            BELL_TIME,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move || {
                    // A later bell has a timer of its own.
                    if pane.imp().bell_count.get() == count {
                        pane.imp().bell_icon.stop();
                        pane.imp().bell_icon.set_visible(false);
                    }
                }
            ),
        );
    }

    // Shell configuration

    /// Shells should report their directory with OSC 7. Checks that once, some
    /// time after the first output, when the prompt is there.
    pub(super) fn check_configuration_later(&self) {
        let checked = self.imp().config_checked.replace(true);
        if checked || self.runs_custom_command() || !should_warn(self.global()) {
            return;
        }
        glib::timeout_add_local_once(
            CONFIG_CHECK_DELAY,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move || {
                    let at_prompt = pane.imp().child_pid.get().is_some()
                        && pane.running_process().is_none()
                        && pane.vte().cursor_position() != (0, 0);
                    if at_prompt
                        && pane.vte().current_directory_uri().is_none()
                        && should_warn(pane.global())
                    {
                        pane.warn_configuration();
                    }
                }
            ),
        );
    }

    pub(super) fn runs_custom_command(&self) -> bool {
        self.imp().command.borrow().is_some() || self.profile().boolean("use-custom-command")
    }

    fn warn_configuration(&self) {
        CONFIG_WARNED.set(true);
        let content = dialogs::content_box();
        content.append(&wrapped(
            "Your shell does not report its current directory. New terminals may open in the \
             wrong folder, and titles may not show the current one.",
        ));
        if let Some((file, lines)) = shell_setup::manual_setup(&spawn::user_shell()) {
            content.append(&wrapped(&format!(
                "To fix this, add these lines to the end of {file}:"
            )));
            let lines = gtk::Label::builder()
                .label(lines)
                .xalign(0.0)
                .selectable(true)
                .css_classes(["monospace"])
                .build();
            content.append(&lines);
            if !self.profile().boolean("login-shell") {
                let mut text = "Or turn on \u{201c}Run command as a login shell\u{201d} in the \
                                preferences of the profile, under Command."
                    .to_owned();
                // It loads the script first, and then this file.
                if file == "~/.bashrc" {
                    text += " This does not help if ~/.bashrc sets PROMPT_COMMAND.";
                }
                content.append(&wrapped(&text));
            }
            content.append(&wrapped("Then open a new terminal."));
        }
        content.append(&gtk::LinkButton::with_label(
            CONFIG_HELP,
            "More information in the manual of Tilix",
        ));
        let ignore = gtk::CheckButton::with_label("Do not show this message again");
        content.append(&ignore);
        let window = gtk::Window::builder()
            .title("Shell Configuration")
            .modal(true)
            .destroy_with_parent(true)
            .resizable(false)
            .build();
        window.set_transient_for(self.window().as_ref());
        let close = gtk::Button::builder()
            .label("OK")
            .halign(gtk::Align::End)
            .build();
        close.connect_clicked(glib::clone!(
            #[weak]
            window,
            move |_| window.close()
        ));
        content.append(&close);
        window.set_child(Some(&content));
        window.set_default_widget(Some(&close));
        window.connect_close_request(move |_| {
            if ignore.is_active()
                && let Err(error) = settings::global().set_boolean("warn-vte-config-issue", false)
            {
                glib::g_warning!("tilix-rs", "Could not save the choice: {error}");
            }
            glib::Propagation::Proceed
        });
        let keys = gtk::ShortcutController::new();
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("Escape"),
            Some(gtk::NamedAction::new("window.close")),
        ));
        window.add_controller(keys);
        // Before it opens, or GTK focuses the lines and selects them.
        close.grab_focus();
        window.present();
    }
}

fn wrapped(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .max_width_chars(60)
        .build()
}

fn label(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(1.0).build()
}

fn should_warn(global: &gio::Settings) -> bool {
    !CONFIG_WARNED.get() && global.boolean("warn-vte-config-issue")
}
