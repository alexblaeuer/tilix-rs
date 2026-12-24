/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Opening and saving session files.

use std::path::{Path, PathBuf};

use gio::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::{Window, dialogs};
use crate::session::{Session, SessionRecord};

const EXTENSION: &str = "json";
const RECENT_FILES: &str = "recent-session-files";

impl Window {
    /// Opens a session file. Reports problems to the user.
    pub fn load_session(&self, path: &Path) {
        // A window that is not on screen yet takes its size from the file.
        let new_window = !self.is_visible() && self.sessions().is_empty();
        let available = match (self.imp().notebook.width(), self.imp().notebook.height()) {
            (0, _) | (_, 0) => self.default_size(),
            size => size,
        };
        let record = std::fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| SessionRecord::parse(&text, available));
        match record {
            Ok(record) => {
                if let Some((width, height)) = record.size.filter(|_| new_window) {
                    // The file has the size without the header bar.
                    let header = self
                        .titlebar()
                        .map_or(0, |bar| bar.measure(gtk::Orientation::Vertical, -1).1);
                    self.set_default_size(width, height + header);
                }
                self.add_session(&Session::from_record(record, path));
                self.remember_file(path, true);
            }
            Err(error) => {
                self.remember_file(path, false);
                dialogs::error(
                    Some(self),
                    "Could not load session",
                    &format!("{}\n{error}", path.display()),
                );
            }
        }
    }

    pub fn ask_files_to_open(&self) {
        let dialog = self.file_dialog("Load Session");
        dialog.open_multiple(
            Some(self),
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                move |result| {
                    // An error here means that the user cancelled.
                    let Ok(files) = result else { return };
                    for file in files.iter::<gio::File>().flatten() {
                        if let Some(path) = file.path() {
                            window.load_session(&path);
                        }
                    }
                }
            ),
        );
    }

    pub fn save_session(&self, session: &Session) {
        match session.filename() {
            Some(path) => self.write_session(session, &path),
            None => self.ask_file_to_save(session),
        }
    }

    pub fn ask_file_to_save(&self, session: &Session) {
        let dialog = self.file_dialog("Save Session");
        match session.filename() {
            Some(path) => dialog.set_initial_file(Some(&gio::File::for_path(path))),
            None => {
                let name = session.display_name().replace('/', "-");
                dialog.set_initial_name(Some(&format!("{name}.{EXTENSION}")));
            }
        }
        dialog.save(
            Some(self),
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                #[weak]
                session,
                move |result| {
                    if let Some(path) = result.ok().and_then(|file| file.path()) {
                        window.save_to_chosen(&session, path);
                    }
                }
            ),
        );
    }

    /// The file dialog has asked about overwriting `chosen`, but not about the
    /// name we make of it by adding the extension.
    fn save_to_chosen(&self, session: &Session, chosen: PathBuf) {
        let path = with_extension(&chosen);
        if path == chosen || !path.exists() {
            return self.write_session(session, &path);
        }
        let alert = gtk::AlertDialog::builder()
            .modal(true)
            .message("Replace the existing file?")
            .detail(path.display().to_string())
            .buttons(["Cancel", "Replace"])
            .cancel_button(0)
            .default_button(0)
            .build();
        alert.choose(
            Some(self),
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                #[weak]
                session,
                move |answer| {
                    if answer == Ok(1) {
                        window.write_session(&session, &path);
                    }
                }
            ),
        );
    }

    fn write_session(&self, session: &Session, path: &Path) {
        let Some(record) = session.record() else {
            return;
        };
        // Replaces the file as a whole, so a failure leaves the old one intact.
        match glib::file_set_contents(path, record.to_json().as_bytes()) {
            Ok(()) => {
                session.set_filename(path.to_owned());
                self.remember_file(path, true);
            }
            Err(error) => {
                dialogs::error(Some(self), "Could not save session", error.message());
            }
        }
    }

    fn file_dialog(&self, title: &str) -> gtk::FileDialog {
        let json = gtk::FileFilter::new();
        json.set_name(Some("JSON"));
        json.add_pattern(&format!("*.{EXTENSION}"));
        let all = gtk::FileFilter::new();
        all.set_name(Some("All Files"));
        all.add_pattern("*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&json);
        filters.append(&all);
        let dialog = gtk::FileDialog::builder()
            .title(title)
            .modal(true)
            .filters(&filters)
            .build();
        if let Some(folder) = self.imp().last_folder.borrow().as_ref() {
            dialog.set_initial_folder(Some(&gio::File::for_path(folder)));
        }
        dialog
    }

    /// Puts a file at the top of the recent ones, or drops it from the list.
    fn remember_file(&self, path: &Path, usable: bool) {
        if usable {
            let folder = path.parent().map(Path::to_owned);
            self.imp().last_folder.replace(folder);
        }
        let path = path.to_string_lossy();
        let old = self.global().strv(RECENT_FILES);
        let others = old.iter().map(|p| p.as_str()).filter(|p| *p != path);
        let files: Vec<&str> = usable
            .then_some(path.as_ref())
            .into_iter()
            .chain(others)
            .collect();
        if let Err(error) = self.global().set_strv(RECENT_FILES, files) {
            glib::g_warning!("tilix-rs", "Could not save the recent files: {error}");
        }
    }
}

fn with_extension(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|e| e == EXTENSION) {
        return path.to_owned();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(EXTENSION);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_is_added_not_replaced() {
        assert_eq!(
            with_extension(Path::new("/a/b.json")),
            Path::new("/a/b.json")
        );
        assert_eq!(
            with_extension(Path::new("/a/b.c")),
            Path::new("/a/b.c.json")
        );
        assert_eq!(with_extension(Path::new("/a/b")), Path::new("/a/b.json"));
    }
}
