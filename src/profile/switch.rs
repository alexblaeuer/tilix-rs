/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Profiles that belong to a user, a host or a directory.

use std::path::Path;

use gio::prelude::*;

use super::uuids;
use crate::settings;
use crate::terminal::location::{Place, expand_home};

/// What `user@host:directory` asks for. Missing parts match everything.
#[derive(Debug, Default, PartialEq)]
struct Rule<'a> {
    user: &'a str,
    host: &'a str,
    directory: &'a str,
}

impl<'a> Rule<'a> {
    fn parse(text: &'a str) -> Self {
        // A directory may contain an @.
        let (address, directory) = text.split_once(':').unwrap_or((text, ""));
        let (user, host) = address.split_once('@').unwrap_or(("", address));
        Self {
            user,
            host,
            directory,
        }
    }

    fn matches(&self, place: &Place) -> bool {
        // An empty rule would take over every terminal.
        *self != Self::default()
            && (self.user.is_empty() || self.user == place.user)
            && (self.host.is_empty() || self.host == place.host)
            && (self.directory.is_empty()
                || place.directory.starts_with(expand_home(self.directory))
                // Prompts of other machines are not expanded.
                || place.directory.starts_with(Path::new(self.directory)))
    }
}

/// The first profile with a rule for this place.
pub fn find(place: &Place) -> Option<String> {
    uuids().into_iter().find(|uuid| {
        let rules = settings::profile(uuid).strv("automatic-switch");
        rules.iter().any(|rule| Rule::parse(rule).matches(place))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule<'a>(user: &'a str, host: &'a str, directory: &'a str) -> Rule<'a> {
        Rule {
            user,
            host,
            directory,
        }
    }

    /// The cases from Tilix's own test.
    #[test]
    fn parts() {
        for (text, expected) in [
            (
                "gnunn@macbook:/home/gnunn",
                ("gnunn", "macbook", "/home/gnunn"),
            ),
            ("macbook:/home/gnunn", ("", "macbook", "/home/gnunn")),
            ("@macbook:/home/gnunn", ("", "macbook", "/home/gnunn")),
            (":/home/gnunn", ("", "", "/home/gnunn")),
            ("gnunn@", ("gnunn", "", "")),
            ("@macbook", ("", "macbook", "")),
            ("macbook", ("", "macbook", "")),
            (":/a@b", ("", "", "/a@b")),
        ] {
            let (user, host, directory) = expected;
            assert_eq!(Rule::parse(text), rule(user, host, directory), "{text}");
        }
    }

    #[test]
    fn matching() {
        let place = Place {
            host: "far".into(),
            user: "root".into(),
            directory: "/srv/www/a".into(),
        };
        let matches = |text: &str| Rule::parse(text).matches(&place);
        for text in ["root@", "far", "far:/srv", "root@far:/srv/www/a", ":/"] {
            assert!(matches(text), "{text}");
        }
        for text in ["", ":", "@", "me@far", "near", ":/srv/ww", ":/srv/www/a/b"] {
            assert!(!matches(text), "{text}");
        }
    }

    #[test]
    fn home() {
        let at = |directory: &str| Place {
            directory: directory.into(),
            ..Place::default()
        };
        let home = glib::home_dir().join("x");
        assert!(Rule::parse(":~/x").matches(&at(&home.to_string_lossy())));
        assert!(Rule::parse(":~/x").matches(&at("~/x/y")));
        assert!(!Rule::parse(":~/x").matches(&at("/x")));
    }
}
