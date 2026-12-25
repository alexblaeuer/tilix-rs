/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The search bar above a terminal.

use gio::prelude::*;
use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::menus::return_focus;
use super::{TerminalPane, regex};

#[derive(Default)]
pub struct Search {
    pub revealer: gtk::Revealer,
    pub entry: gtk::SearchEntry,
    /// The choices in the menu, which belong to this terminal.
    pub options: gio::SimpleActionGroup,
}

impl Search {
    fn option(&self, name: &str) -> bool {
        let state = self.options.action_state(name);
        state.and_then(|s| s.get()).unwrap_or(false)
    }
}

impl TerminalPane {
    pub(super) fn build_search(&self) {
        let search = &self.imp().search;
        self.add_search_options();

        search.entry.set_max_width_chars(30);
        // A terminal cannot be narrower than its search bar.
        search.entry.set_width_chars(1);
        search.entry.connect_search_changed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.update_search()
        ));
        let keys = gtk::EventControllerKey::new();
        // Before the entry, which has its own use for some of them.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, modifiers| {
                match key {
                    gdk::Key::Return | gdk::Key::KP_Enter => {
                        pane.find(modifiers.contains(gdk::ModifierType::SHIFT_MASK));
                    }
                    gdk::Key::Escape => pane.show_search(false),
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            }
        ));
        search.entry.add_controller(keys);

        let menu = gio::Menu::new();
        for (label, name) in [
            ("Match case", "match-case"),
            ("Match entire word only", "entire-word"),
            ("Wrap around", "wrap-around"),
            ("Match as regular expression", "match-regex"),
        ] {
            menu.append(Some(label), Some(&format!("search.{name}")));
        }
        let options = gtk::MenuButton::builder()
            .icon_name("pan-down-symbolic")
            .tooltip_text("Search options")
            .menu_model(&menu)
            .focus_on_click(false)
            .build();
        let entry = search.entry.downgrade();
        return_focus(&options, move || {
            if let Some(entry) = entry.upgrade() {
                entry.grab_focus();
            }
        });
        let entry = linked(&[search.entry.upcast_ref(), options.upcast_ref()]);

        let button = |icon: &str, tooltip: &str, action: &str| {
            gtk::Button::builder()
                .icon_name(icon)
                .tooltip_text(tooltip)
                .action_name(action)
                .focus_on_click(false)
                .build()
        };
        // Up is towards older output, which Tilix calls previous.
        let up = button("go-up-symbolic", "Find previous", "terminal.find-previous");
        let down = button("go-down-symbolic", "Find next", "terminal.find-next");
        let arrows = linked(&[up.upcast_ref(), down.upcast_ref()]);
        let middle = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        middle.append(&entry);
        middle.append(&arrows);

        let close = button(
            "window-close-symbolic",
            "Close search box",
            "terminal.toggle-find",
        );
        close.set_has_frame(false);
        let bar = gtk::CenterBox::new();
        bar.add_css_class("tilix-search");
        bar.set_center_widget(Some(&middle));
        bar.set_end_widget(Some(&close));
        search.revealer.set_child(Some(&bar));
        // It needs its full width even while it is closed.
        search.revealer.set_visible(false);
        search.revealer.connect_child_revealed_notify(|revealer| {
            revealer.set_visible(revealer.reveals_child() || revealer.is_child_revealed());
        });
        self.append(&search.revealer);
    }

    fn add_search_options(&self) {
        let search = &self.imp().search;
        let global = self.global();
        for (name, key) in [
            ("match-case", "search-default-match-case"),
            ("entire-word", "search-default-match-entire-word"),
            ("match-regex", "search-default-match-as-regex"),
            ("wrap-around", "search-default-wrap-around"),
        ] {
            let state = global.boolean(key).to_variant();
            let action = gio::SimpleAction::new_stateful(name, None, &state);
            action.connect_change_state(glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |action, state| {
                    if let Some(state) = state {
                        action.set_state(state);
                        pane.update_search();
                    }
                }
            ));
            search.options.add_action(&action);
        }
        self.search_setting_changed();
        self.insert_action_group("search", Some(&search.options));
        // So that Ctrl+Shift+G does something sensible before the first search.
        self.vte()
            .search_set_wrap_around(search.option("wrap-around"));
    }

    /// Applies `always-use-regex-in-search`, which fixes one of the options.
    pub(super) fn search_setting_changed(&self) {
        let always = self.global().boolean("always-use-regex-in-search");
        let default = self.global().boolean("search-default-match-as-regex");
        let action = self.imp().search.options.lookup_action("match-regex");
        if let Some(action) = action.and_downcast::<gio::SimpleAction>() {
            action.set_enabled(!always);
            action.change_state(&(always || default).to_variant());
        }
    }

    pub(super) fn show_search(&self, show: bool) {
        let search = &self.imp().search;
        if show {
            search.revealer.set_visible(true);
        }
        search.revealer.set_reveal_child(show);
        if show {
            search.entry.grab_focus();
        } else {
            self.vte().grab_focus();
        }
        if let Some(action) = self.actions().lookup_action("toggle-find") {
            let action = action.downcast::<gio::SimpleAction>();
            action
                .expect("made in add_actions()")
                .set_state(&show.to_variant());
        }
    }

    pub(super) fn find(&self, forward: bool) {
        // The entry waits a moment before it reports what was typed.
        self.update_search();
        let vte = self.vte();
        let search = |forward| {
            if forward {
                vte.search_find_next()
            } else {
                vte.search_find_previous()
            }
        };
        if !search(forward) && !vte.search_get_wrap_around() {
            // Stays at the last match instead of losing it.
            search(!forward);
        }
    }

    fn update_search(&self) {
        let search = &self.imp().search;
        let vte = self.vte();
        vte.search_set_wrap_around(search.option("wrap-around"));
        let text = search.entry.text();
        let regex = if text.is_empty() {
            Ok(None)
        } else {
            let pattern = pattern(
                &text,
                search.option("match-regex"),
                search.option("entire-word"),
            );
            let case = if search.option("match-case") {
                0
            } else {
                regex::PCRE2_CASELESS
            };
            vte4::Regex::for_search(&pattern, regex::PCRE2_BASE | case).map(Some)
        };
        match regex {
            Ok(regex) => {
                vte.search_set_regex(regex.as_ref(), 0);
                search.entry.remove_css_class("error");
                search.entry.set_tooltip_text(None);
            }
            Err(error) => {
                vte.search_set_regex(None, 0);
                search.entry.add_css_class("error");
                let message = format!("Not a valid regex: {}", error.message());
                search.entry.set_tooltip_text(Some(&message));
            }
        }
    }
}

fn linked(widgets: &[&gtk::Widget]) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    line.add_css_class("linked");
    for widget in widgets {
        line.append(*widget);
    }
    line
}

fn pattern(text: &str, is_regex: bool, entire_word: bool) -> String {
    let text = if is_regex {
        text.to_owned()
    } else {
        glib::Regex::escape_string(text).into()
    };
    if entire_word {
        format!(r"\b(?:{text})\b")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        assert_eq!(pattern("a.b", true, false), "a.b");
        assert_eq!(pattern("a.b", false, false), r"a\.b");
        assert_eq!(pattern("a|b", true, true), r"\b(?:a|b)\b");
    }
}
