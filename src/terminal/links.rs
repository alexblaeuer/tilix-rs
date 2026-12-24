/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Finds links in the terminal and opens them.

use gio::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::location::is_local_host;
use super::{TerminalPane, regex};
use crate::window::dialogs;
use crate::{csv, shell};

/// What to do with a piece of text that matches.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Address,
    /// Needs `http://` in front.
    WebHost,
    Email,
    Custom(CustomLink),
}

/// A pattern from the settings, with the command that opens what it finds.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomLink {
    pattern: String,
    command: String,
    caseless: bool,
}

#[derive(Clone, Debug)]
pub struct Link {
    text: String,
    kind: Kind,
}

impl CustomLink {
    fn parse(line: &str) -> Option<Self> {
        let mut values = csv::split(line).into_iter();
        let pattern = values.next().filter(|p| !p.is_empty())?;
        Some(Self {
            pattern,
            command: values.next().unwrap_or_default(),
            caseless: values.next().is_some_and(|v| v == "true"),
        })
    }

    /// The whole match and its groups. A pattern that looks at the text around
    /// the match does not match again here, which leaves only the whole.
    fn groups(&self, text: &str) -> Vec<String> {
        let mut flags = glib::RegexCompileFlags::MULTILINE;
        if self.caseless {
            flags |= glib::RegexCompileFlags::CASELESS;
        }
        let regex = glib::Regex::new(&self.pattern, flags, glib::RegexMatchFlags::DEFAULT);
        let subject = glib::GString::from(text);
        let found = regex.ok().flatten().and_then(|regex| {
            let found = regex.match_(subject.as_gstr(), glib::RegexMatchFlags::DEFAULT);
            let found = found.ok().filter(|m| m.matches())?;
            let groups = (0..=regex.capture_count())
                .map(|n| found.fetch(n).map(Into::into).unwrap_or_default());
            Some(groups.collect())
        });
        found.unwrap_or_else(|| vec![text.to_owned()])
    }
}

fn compile(pattern: &str, caseless: bool) -> Result<vte4::Regex, glib::Error> {
    let caseless = if caseless { regex::PCRE2_CASELESS } else { 0 };
    vte4::Regex::for_match(pattern, regex::PCRE2_BASE | caseless)
}

thread_local! {
    /// The same for all terminals.
    static BUILT_IN: Vec<(vte4::Regex, Kind)> = [
        (regex::url_as_is(), Kind::Address),
        (regex::url_file(), Kind::Address),
        (regex::url_http(), Kind::WebHost),
        (regex::url_voip(), Kind::Address),
        (regex::email(), Kind::Email),
        (regex::NEWS_MAN.to_owned(), Kind::Address),
    ]
    .into_iter()
    .map(|(pattern, kind)| {
        let regex = compile(&pattern, true).expect("the pattern is constant and tested");
        (regex, kind)
    })
    .collect();
}

impl TerminalPane {
    /// Tells VTE what to look for. The user's own patterns come first.
    pub(super) fn load_links(&self) {
        let vte = self.vte();
        vte.match_remove_all();
        let mut kinds = Vec::new();
        let mut add = |regex: &vte4::Regex, kind: Kind| {
            let tag = vte.match_add_regex(regex, 0);
            vte.match_set_cursor_name(tag, "pointer");
            kinds.push((tag, kind));
        };
        let key = "custom-hyperlinks";
        for line in self
            .global()
            .strv(key)
            .iter()
            .chain(&self.profile().strv(key))
        {
            let Some(link) = CustomLink::parse(line) else {
                continue;
            };
            match compile(&link.pattern, link.caseless) {
                Ok(regex) => add(&regex, Kind::Custom(link)),
                Err(error) => {
                    glib::g_warning!(
                        "tilix-rs",
                        "Custom link regex '{}' has an error, ignoring: {}",
                        link.pattern,
                        error.message()
                    );
                }
            }
        }
        BUILT_IN.with(|built_in| {
            for (regex, kind) in built_in {
                add(regex, kind.clone());
            }
        });
        self.imp().link_kinds.replace(kinds);
    }

    /// The link at a place in the terminal widget. A link that the program made
    /// with OSC 8 wins over what the text looks like.
    fn link_at(&self, x: f64, y: f64) -> Option<Link> {
        if let Some(uri) = self.vte().check_hyperlink_at(x, y) {
            return Some(Link {
                text: uri.into(),
                kind: Kind::Address,
            });
        }
        let (text, tag) = self.vte().check_match_at(x, y);
        let text = text.filter(|t| !t.is_empty())?;
        let kinds = self.imp().link_kinds.borrow();
        let (_, kind) = kinds.iter().find(|(known, _)| *known == tag)?;
        Some(Link {
            text: text.into(),
            kind: kind.clone(),
        })
    }

    /// Remembers the link for the actions of the context menu.
    pub(super) fn select_link(&self, place: Option<(f64, f64)>) {
        let link = place.and_then(|(x, y)| self.link_at(x, y));
        self.imp().link.replace(link);
    }

    pub(super) fn copy_link(&self) {
        if let Some(link) = self.imp().link.borrow().as_ref() {
            WidgetExt::display(self).clipboard().set_text(&link.text);
        }
    }

    pub(super) fn open_link(&self) {
        let link = self.imp().link.borrow().clone();
        let Some(link) = link else { return };
        match &link.kind {
            Kind::Address if link.text.to_ascii_lowercase().starts_with("file:") => {
                self.open_file(&link.text);
            }
            Kind::Address => self.open_uri(&link.text),
            Kind::WebHost => self.open_uri(&format!("http://{}", link.text)),
            Kind::Email => self.open_uri(&with_mailto(&link.text)),
            Kind::Custom(custom) => self.run_custom_link(custom, &link.text),
        }
    }

    fn open_file(&self, uri: &str) {
        let (path, host) = match glib::filename_from_uri(uri) {
            Ok(file) => file,
            Err(error) => return self.link_failed(uri, &error),
        };
        if !is_local_host(host.as_deref().unwrap_or_default()) {
            return dialogs::error(
                self.window().as_ref(),
                "Remote File URI Unsupported",
                &format!("Remote file URIs are not supported with hyperlinks.\nURI was '{uri}'"),
            );
        }
        self.launch_file(&gio::File::for_path(path));
    }

    /// Opens a file or a folder with the program the desktop has for it.
    pub(super) fn launch_file(&self, file: &gio::File) {
        let uri = file.uri();
        gtk::FileLauncher::new(Some(file)).launch(
            self.window().as_ref(),
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |result| pane.launched(&uri, result)
            ),
        );
    }

    fn open_uri(&self, uri: &str) {
        let shown = uri.to_owned();
        gtk::UriLauncher::new(uri).launch(
            self.window().as_ref(),
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |result| pane.launched(&shown, result)
            ),
        );
    }

    fn launched(&self, uri: &str, result: Result<(), glib::Error>) {
        match result {
            Err(error) if !error.matches(gtk::DialogError::Dismissed) => {
                self.link_failed(uri, &error);
            }
            _ => {}
        }
    }

    fn link_failed(&self, uri: &str, error: &glib::Error) {
        dialogs::error(
            self.window().as_ref(),
            "Error Opening Match",
            &format!("Could not open match '{uri}'\n{}", error.message()),
        );
    }

    fn run_custom_link(&self, link: &CustomLink, text: &str) {
        let groups = link.groups(text);
        let command = shell::prepare(&link.command, &groups, |name| self.variable(name));
        if let Err(error) = command.run(&self.local_directory()) {
            self.link_failed(text, &error);
        }
    }
}

fn with_mailto(address: &str) -> String {
    if address.to_ascii_lowercase().starts_with("mailto:") {
        address.to_owned()
    } else {
        format!("mailto:{address}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_links_from_settings() {
        let link = CustomLink::parse(r#"BUG-(\d+),"open ""$1"", now",true"#).unwrap();
        assert_eq!(link.pattern, r"BUG-(\d+)");
        assert_eq!(link.command, r#"open "$1", now"#);
        assert_eq!(link.groups("bug-12"), ["bug-12", "12"]);
        assert_eq!(CustomLink::parse(",x,true"), None);
    }

    #[test]
    fn case_matters_unless_told() {
        let link = CustomLink::parse("(A)?b,x,false").unwrap();
        assert_eq!(link.groups("ab"), ["b", ""]);
        assert_eq!(link.groups("Ab"), ["Ab", "A"]);
    }

    #[test]
    fn groups_without_a_second_match() {
        let link = CustomLink::parse("(?<=x)a(b),x,false").unwrap();
        assert_eq!(link.groups("ab"), ["ab"]);
    }

    #[test]
    fn mail_addresses() {
        assert_eq!(with_mailto("a@b.c"), "mailto:a@b.c");
        assert_eq!(with_mailto("MAILTO:a@b.c"), "MAILTO:a@b.c");
    }

    /// VTE is stricter than GLib about patterns.
    #[test]
    fn vte_accepts_the_patterns() {
        BUILT_IN.with(|built_in| assert_eq!(built_in.len(), 6));
    }
}
