/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! An entry for titles, with a menu that inserts variables.

use gtk::prelude::*;

/// Which variables make sense in a title.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Scope {
    Terminal,
    Session,
    Window,
}

const HELP_URL: &str = "https://gnunn1.github.io/tilix-web/manual/title/";

type Variables = &'static [(&'static str, &'static str)];

const TERMINAL: Variables = &[
    ("Title", "title"),
    ("Icon title", "iconTitle"),
    ("ID", "id"),
    ("Directory", "directory"),
    ("Hostname", "hostname"),
    ("Username", "username"),
    ("Columns", "columns"),
    ("Rows", "rows"),
    ("Process", "process"),
    ("Status.Read-Only", "status.readonly"),
    ("Status.Silence", "status.silence"),
    ("Status.Input-Sync", "status.input-sync"),
];

const SESSION: Variables = &[
    ("Terminal count", "terminalCount"),
    ("Terminal number", "terminalNumber"),
    ("Active terminal title", "activeTerminalTitle"),
];

const WINDOW: Variables = &[
    ("Application name", "appName"),
    ("Session name", "sessionName"),
    ("Session number", "sessionNumber"),
    ("Session count", "sessionCount"),
];

/// Wraps an entry together with the menu.
pub fn with_variables(entry: &gtk::Entry, scope: Scope) -> gtk::Box {
    let menu = gio::Menu::new();
    for (section_scope, title, variables) in [
        (Scope::Terminal, "Terminal", TERMINAL),
        (Scope::Session, "Session", SESSION),
        (Scope::Window, "Window", WINDOW),
    ] {
        if section_scope > scope {
            continue;
        }
        let section = gio::Menu::new();
        for (label, name) in variables {
            section.append(Some(label), Some(&format!("title.insert::{name}")));
        }
        menu.append_section(Some(title), &section);
    }
    let help = gio::Menu::new();
    help.append(Some("Help"), Some("title.help"));
    menu.append_section(None, &help);

    let button = gtk::MenuButton::builder()
        .icon_name("pan-down-symbolic")
        .tooltip_text("Insert a variable")
        .menu_model(&menu)
        .build();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    line.add_css_class("linked");
    line.append(entry);
    line.append(&button);

    let actions = gio::SimpleActionGroup::new();
    actions.add_action_entries([
        gio::ActionEntry::builder("insert")
            .parameter_type(Some(glib::VariantTy::STRING))
            .activate(glib::clone!(
                #[weak]
                entry,
                move |_: &gio::SimpleActionGroup, _, name| {
                    let Some(name) = name.and_then(|v| v.str()) else {
                        return;
                    };
                    let mut position = entry.position();
                    entry.insert_text(&format!("${{{name}}}"), &mut position);
                    entry.grab_focus_without_selecting();
                    entry.set_position(position);
                }
            ))
            .build(),
        gio::ActionEntry::builder("help")
            .activate(glib::clone!(
                #[weak]
                entry,
                move |_: &gio::SimpleActionGroup, _, _| {
                    let window = entry.root().and_downcast::<gtk::Window>();
                    let launcher = gtk::UriLauncher::new(HELP_URL);
                    launcher.launch(window.as_ref(), gio::Cancellable::NONE, |result| {
                        if let Err(error) = result {
                            glib::g_warning!("tilix-rs", "Could not open the help: {error}");
                        }
                    });
                }
            ))
            .build(),
    ]);
    line.insert_action_group("title", Some(&actions));
    line
}
