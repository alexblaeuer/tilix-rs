/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The application: startup, actions and handling of further launches.

use gtk::prelude::*;

use crate::cli::{self, Options};
use crate::window::Window;
use crate::{actions, settings};

pub fn new() -> gtk::Application {
    let app = gtk::Application::builder()
        .application_id(settings::APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    cli::add_options(&app);
    app.connect_startup(startup);
    app.connect_activate(|app| open_window(app, &Options::default()));
    app.connect_command_line(|app, command_line| {
        open_window(app, &cli::parse(command_line));
        glib::ExitCode::SUCCESS
    });
    app
}

fn startup(app: &gtk::Application) {
    load_css();
    app.add_action_entries([
        gio::ActionEntry::builder("new-window")
            .activate(|app: &gtk::Application, _, _| {
                let active = app.active_window().and_downcast::<Window>();
                let options = Options {
                    working_directory: active.and_then(|w| w.local_directory()),
                    ..Options::default()
                };
                open_window(app, &options);
            })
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
