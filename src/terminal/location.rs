/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Where the shell in a terminal is: user, host and directory.
//!
//! Shells report host and directory with OSC 7. Triggers can fill in the rest from
//! what a prompt prints. What is known about this machine is kept while the shell
//! is on another one.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub host: String,
    pub user: String,
    pub directory: PathBuf,
}

#[derive(Debug, Default)]
pub struct Location {
    local: Place,
    remote: Option<Place>,
    /// A trigger said so while a program had the terminal, for example ssh. That
    /// ends with the program, as the shell does not report its place again.
    remote_until_exit: bool,
}

impl Location {
    pub fn current(&self) -> &Place {
        self.remote.as_ref().unwrap_or(&self.local)
    }

    pub fn local_directory(&self) -> Option<&Path> {
        let directory = self.local.directory.as_path();
        (!directory.as_os_str().is_empty()).then_some(directory)
    }

    fn current_mut(&mut self) -> &mut Place {
        self.remote.as_mut().unwrap_or(&mut self.local)
    }

    /// Takes over what the shell reported. Returns whether that is new.
    pub fn report(&mut self, host: &str, directory: PathBuf) -> bool {
        let before = self.current().clone();
        self.set_host(host);
        self.current_mut().directory = directory;
        self.remote_until_exit = false;
        *self.current() != before
    }

    /// An unknown user or directory on another host stays empty.
    fn set_host(&mut self, host: &str) {
        if is_local_host(host) {
            self.local.host = host.to_owned();
            self.remote = None;
        } else if self.remote.as_ref().is_none_or(|r| r.host != host) {
            self.remote = Some(Place {
                host: host.to_owned(),
                ..Place::default()
            });
        }
    }

    /// Takes over what a trigger found. The host comes first, since the others are
    /// about it.
    pub fn set(
        &mut self,
        host: Option<&str>,
        user: Option<&str>,
        directory: Option<&str>,
        by_program: bool,
    ) {
        if let Some(host) = host {
            self.set_host(host);
            self.remote_until_exit = by_program;
        }
        if let Some(user) = user {
            self.current_mut().user = user.to_owned();
        }
        if let Some(directory) = directory {
            let directory = if self.remote.is_some() {
                PathBuf::from(directory)
            } else {
                expand_home(directory)
            };
            self.current_mut().directory = directory;
        }
    }

    /// Called when a program ends. Returns whether that changed the place.
    pub fn program_ended(&mut self) -> bool {
        self.remote_until_exit && {
            self.remote_until_exit = false;
            self.remote.take().is_some()
        }
    }
}

pub fn is_local_host(host: &str) -> bool {
    matches!(host, "" | "localhost") || host == glib::host_name()
}

/// Replaces a tilde at the start with the home directory.
pub fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix('~') {
        Some("") => glib::home_dir(),
        Some(rest) if rest.starts_with('/') => glib::home_dir().join(&rest[1..]),
        _ => PathBuf::from(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(host: &str, user: &str, directory: &str) -> Place {
        Place {
            host: host.into(),
            user: user.into(),
            directory: directory.into(),
        }
    }

    #[test]
    fn the_local_place_survives_a_remote_one() {
        let mut location = Location::default();
        assert!(location.report("", "/home/me".into()));
        assert!(!location.report("", "/home/me".into()));
        assert!(location.report("far", "/srv".into()));
        assert_eq!(*location.current(), place("far", "", "/srv"));
        assert_eq!(location.local_directory(), Some(Path::new("/home/me")));
        assert!(location.report("localhost", "/home/me".into()));
        assert_eq!(*location.current(), place("localhost", "", "/home/me"));
    }

    #[test]
    fn triggers_add_to_it() {
        let mut location = Location::default();
        location.set(Some("far"), Some("root"), Some("~/x"), true);
        assert_eq!(*location.current(), place("far", "root", "~/x"));
        location.set(Some("far"), None, Some("/"), true);
        assert_eq!(*location.current(), place("far", "root", "/"));
        location.set(Some("other"), None, None, true);
        assert_eq!(*location.current(), place("other", "", ""));
        assert!(location.program_ended());
        assert_eq!(*location.current(), Place::default());
        assert!(!location.program_ended());
    }

    #[test]
    fn what_the_shell_itself_said_stays() {
        let mut location = Location::default();
        location.set(Some("far"), None, None, false);
        assert!(!location.program_ended());
        assert_eq!(location.current().host, "far");
        location.set(Some("far"), None, None, true);
        location.report("far", "/".into());
        assert!(!location.program_ended());
    }

    #[test]
    fn home() {
        assert_eq!(expand_home("~"), glib::home_dir());
        assert_eq!(expand_home("~/a"), glib::home_dir().join("a"));
        assert_eq!(expand_home("~other/a"), Path::new("~other/a"));
        assert_eq!(expand_home("/a~"), Path::new("/a~"));
    }
}
