/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The application: startup, actions and handling of further launches.

use gtk::prelude::*;

use crate::cli::{self, Options};
use crate::session::Session;
use crate::terminal::TerminalPane;
use crate::window::{Window, dialogs};
use crate::{actions, settings};

pub fn new() -> gtk::Application {
    let app = gtk::Application::builder()
        .application_id(settings::APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    cli::add_options(&app);
    app.connect_startup(startup);
    app.connect_activate(|app| open_window(app, &Options::default()));
    app.connect_command_line(|app, command_line| match cli::parse(command_line) {
        Ok(options) => {
            open_window(app, &options);
            glib::ExitCode::SUCCESS
        }
        Err(code) => glib::ExitCode::from(code),
    });
    app
}

fn startup(app: &gtk::Application) {
    gio::resources_register_include!("tilix-rs.gresource")
        .expect("the resources are part of the program");
    load_css();
    app.add_action_entries([
        gio::ActionEntry::builder("new-window")
            .activate(|app: &gtk::Application, _, _| {
                let active = active_window(app);
                let options = Options {
                    working_directory: active.and_then(|w| w.local_directory()),
                    ..Options::default()
                };
                open_window(app, &options);
            })
            .build(),
        gio::ActionEntry::builder("new-session")
            .activate(|app: &gtk::Application, _, _| match active_window(app) {
                Some(window) => window.new_session(),
                None => open_window(app, &Options::default()),
            })
            .build(),
        gio::ActionEntry::builder("quit")
            .activate(|app: &gtk::Application, _, _| quit(app))
            .build(),
        gio::ActionEntry::builder("about")
            .activate(|app: &gtk::Application, _, _| show_about(app))
            .build(),
    ]);

    let keybindings = settings::keybindings();
    actions::apply_shortcuts(app, &keybindings);
    // The closure keeps the settings object alive, which change signals need.
    let keep = keybindings.clone();
    keybindings.connect_changed(
        None,
        glib::clone!(
            #[weak]
            app,
            move |_, _| actions::apply_shortcuts(&app, &keep)
        ),
    );
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("../data/style.css"));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn windows() -> Vec<Window> {
    let app = gio::Application::default().and_downcast::<gtk::Application>();
    let windows = app.map(|app| app.windows()).unwrap_or_default();
    windows
        .into_iter()
        .filter_map(|w| w.downcast().ok())
        .collect()
}

/// The terminal window in use, even while one of its dialogs has the focus.
fn active_window(app: &gtk::Application) -> Option<Window> {
    let active = app.active_window().and_downcast::<Window>();
    active.or_else(|| windows().into_iter().next())
}

pub fn find_session(uuid: &str) -> Option<Session> {
    let mut sessions = windows().into_iter().flat_map(|w| w.sessions());
    sessions.find(|s| s.uuid() == uuid)
}

pub fn find_pane(uuid: &str) -> Option<TerminalPane> {
    let sessions = windows().into_iter().flat_map(|w| w.sessions());
    let mut panes = sessions.flat_map(|s| s.panes());
    panes.find(|p| p.uuid() == uuid)
}

/// Closes all windows, asking once if something is still running.
fn quit(app: &gtk::Application) {
    let close_all = || windows().iter().for_each(Window::close_now);
    let running: Vec<_> = windows()
        .iter()
        .filter_map(Window::running_processes)
        .collect();
    if running.is_empty() {
        close_all();
    } else {
        let parent = active_window(app);
        dialogs::confirm_processes(parent.as_ref(), "Close Application", &running, close_all);
    }
}

fn open_window(app: &gtk::Application, options: &Options) {
    Window::new(app, options).present();
}

fn show_about(app: &gtk::Application) {
    let dialog = gtk::AboutDialog::builder()
        .program_name("Tilix-rs")
        .version(env!("CARGO_PKG_VERSION"))
        .comments("A tiling terminal emulator. Port of Tilix to Rust and GTK 4.")
        .copyright("Based on Tilix, Copyright © 2020 Gerald Nunn")
        .license_type(gtk::License::Mpl20)
        .modal(true)
        .build();
    dialog.add_credit_section(
        "Original application",
        &["Gerald Nunn and the Tilix contributors"],
    );
    dialog.set_transient_for(app.active_window().as_ref());
    dialog.present();
}
