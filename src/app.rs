/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The application: startup, actions and handling of further launches.

use gtk::prelude::*;

use crate::cli::{self, Instance, Options};
use crate::session::{Session, Side};
use crate::terminal::TerminalPane;
use crate::window::{Window, dialogs};
use crate::{actions, import, prefs, settings};

/// Exit code if `--action` cannot do anything.
const NO_ACTION: u8 = 2;

pub fn new(instance: &Instance) -> gtk::Application {
    // Before GTK starts, since newer versions look for icons in there only once.
    gio::resources_register_include!("tilix-rs.gresource")
        .expect("the resources are part of the program");
    let mut flags = gio::ApplicationFlags::HANDLES_COMMAND_LINE;
    if instance.new_process {
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }
    let mut id = settings::APP_ID.to_owned();
    if let Some(group) = &instance.group {
        let grouped = format!("{id}.{group}");
        if gio::Application::id_is_valid(&grouped) {
            id = grouped;
        } else {
            eprintln!("The application ID {grouped} is not valid");
        }
    }
    let app = gtk::Application::builder()
        .application_id(id)
        .flags(flags)
        .build();
    cli::add_options(&app);
    app.connect_startup(startup);
    app.connect_activate(|app| open_window(app, &Options::default()));
    app.connect_command_line(|app, command_line| match cli::parse(command_line) {
        Ok(options) => match &options.action {
            Some(action) => match run_action(app, &options, action) {
                Ok(()) => glib::ExitCode::SUCCESS,
                Err(message) => {
                    command_line.printerr_literal(&format!("{message}\n"));
                    glib::ExitCode::from(NO_ACTION)
                }
            },
            None => {
                open(app, &options);
                glib::ExitCode::SUCCESS
            }
        },
        Err(code) => glib::ExitCode::from(code),
    });
    app
}

fn startup(app: &gtk::Application) {
    load_css();
    gtk::Window::set_default_icon_name(settings::APP_ID);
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
        gio::ActionEntry::builder("preferences")
            .activate(|app: &gtk::Application, _, _| prefs::show(app, None))
            .build(),
        gio::ActionEntry::builder("shortcuts")
            .activate(|app: &gtk::Application, _, _| prefs::show_overview(app))
            .build(),
        gio::ActionEntry::builder("quit")
            .activate(|app: &gtk::Application, _, _| quit(app))
            .build(),
        gio::ActionEntry::builder("about")
            .activate(|app: &gtk::Application, _, _| show_about(app))
            .build(),
        gio::ActionEntry::builder("activate-session")
            .parameter_type(Some(glib::VariantTy::STRING))
            .activate(|_, _, uuid| {
                let uuid = uuid.and_then(|v| v.str()).unwrap_or_default();
                if let Some(session) = find_session(uuid)
                    && let Some(window) = session.window()
                {
                    window.show_session(&session);
                    window.reveal();
                }
            })
            .build(),
        gio::ActionEntry::builder("activate-terminal")
            .parameter_type(Some(glib::VariantTy::STRING))
            .activate(|_, _, uuid| {
                let uuid = uuid.and_then(|v| v.str()).unwrap_or_default();
                if let Some(pane) = find_pane(uuid)
                    && let Some(session) = pane.session()
                    && let Some(window) = session.window()
                {
                    window.show_session(&session);
                    session.focus_pane(&pane);
                    window.reveal();
                }
            })
            .build(),
    ]);

    actions::watch_shortcuts(app);
    watch_theme();
    #[cfg(feature = "update-check")]
    crate::update::start(app);
}

/// Follows the theme setting, and the desktop's dark mode where that applies.
fn watch_theme() {
    let global = settings::global();
    let desktop = settings::foreign("org.gnome.desktop.interface");
    apply_theme(&global, desktop.as_ref());
    // The closures keep both settings objects alive, which signals need.
    let keep = (global.clone(), desktop.clone());
    global.connect_changed(Some("theme-variant"), move |_, _| {
        apply_theme(&keep.0, keep.1.as_ref());
    });
    if let Some(desktop) = desktop {
        desktop.connect_changed(Some("color-scheme"), move |desktop, _| {
            apply_theme(&global, Some(desktop));
        });
    }
}

fn apply_theme(global: &gio::Settings, desktop: Option<&gio::Settings>) {
    let Some(gtk_settings) = gtk::Settings::default() else {
        return;
    };
    let dark = match global.string("theme-variant").as_str() {
        "dark" => Some(true),
        "light" => Some(false),
        _ => desktop.map(|d| d.string("color-scheme") == "prefer-dark"),
    };
    match dark {
        Some(dark) => gtk_settings.set_gtk_application_prefer_dark_theme(dark),
        None => gtk_settings.reset_property("gtk-application-prefer-dark-theme"),
    }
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
    // The quake window can be hidden.
    let shown = active.clone().filter(|w| w.is_visible());
    shown
        .or_else(|| windows().into_iter().find(|w| w.is_visible()))
        .or(active)
        .or_else(|| windows().into_iter().next())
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

/// Changes the terminals with one profile to another one.
pub fn replace_profile(old: &str, new: &str) {
    let sessions = windows().into_iter().flat_map(|w| w.sessions());
    for pane in sessions.flat_map(|s| s.panes()) {
        pane.replace_profile(old, new);
    }
}

/// Closes all windows, asking once if something is still running.
fn quit(app: &gtk::Application) {
    let others = app.clone();
    let close_all = move || {
        windows().iter().for_each(Window::close_now);
        // Such as the preferences, which would keep the application running.
        others.windows().iter().for_each(gtk::Window::close);
    };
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

/// Handles a launch. If there is a window already, the settings decide where the
/// new terminal goes.
fn open(app: &gtk::Application, options: &Options) {
    if options.preferences {
        prefs::show(app, None);
        if let Some(window) = prefs::window(app) {
            use_activation_token(&window, options);
        }
        return;
    }
    if options.quake {
        return match windows().into_iter().find(Window::is_quake) {
            Some(window) => window.toggle_quake(),
            None => open_window(app, options),
        };
    }
    let Some(window) = active_window(app) else {
        return open_window(app, options);
    };
    let mode = if options.focus_window {
        "focus-window".into()
    } else {
        settings::global().string("new-instance-mode")
    };
    let side = match mode.as_str() {
        "split-right" => Some(Side::Right),
        "split-down" => Some(Side::Down),
        _ => None,
    };
    match (mode.as_str(), side) {
        ("new-session" | "focus-window", _) if !options.sessions.is_empty() => {
            for file in &options.sessions {
                window.load_session(file);
            }
        }
        ("focus-window", _) => window.focus_terminal(),
        ("new-session", _) => window.open_session(options),
        (_, Some(side)) if options.sessions.is_empty() => window.open_split(options, side),
        _ => return open_window(app, options),
    }
    window.reveal();
    use_activation_token(&window, options);
}

/// Brings a window to the front that was open before the launch. Wayland only does
/// that with the token that the program behind the launch has asked for.
fn use_activation_token(window: &impl IsA<gtk::Window>, options: &Options) {
    let window = window.as_ref();
    if let Some(token) = &options.activation_token
        && WidgetExt::display(window).backend().is_wayland()
    {
        window.set_startup_id(token);
    }
}

/// Runs the action of a shortcut, in the terminal the launch comes from or else in
/// the active one. The options apply to terminals that this opens.
fn run_action(app: &gtk::Application, options: &Options, key: &str) -> Result<(), String> {
    let known = actions::ACTIONS.iter().find(|action| action.key == key);
    let name = known
        .map(actions::ActionDef::detailed_name)
        .ok_or_else(|| format!("There is no action '{key}'"))?;
    let pane = options.terminal.as_deref().and_then(find_pane);
    let window = pane
        .as_ref()
        .and_then(|pane| pane.session()?.window())
        .or_else(|| active_window(app));
    match (key, &window) {
        ("app-new-window", _) | ("app-new-session", None) => {
            open_window(app, options);
            return Ok(());
        }
        ("app-new-session", Some(window)) => window.open_session(options),
        ("session-add-right", Some(window)) => window.open_split(options, Side::Right),
        ("session-add-down", Some(window)) => window.open_split(options, Side::Down),
        _ => {
            if let Some(app_action) = name.strip_prefix("app.") {
                app.activate_action(app_action, None);
            } else {
                let pane = pane.or_else(|| window.as_ref()?.active_pane());
                let pane = pane.ok_or("You can only use the action parameter within Tilix-rs")?;
                pane.activate_action(&name, None)
                    .map_err(|_| format!("Could not find action '{key}'"))?;
            }
        }
    }
    if options.focus_window
        && let Some(window) = window
    {
        window.reveal();
        use_activation_token(&window, options);
    }
    Ok(())
}

fn open_window(app: &gtk::Application, options: &Options) {
    let window = Window::new(app, options);
    window.reveal();
    let global = settings::global();
    // Asked for the first window only: later ones may open during the question.
    if windows().len() != 1 {
        return;
    }
    if !global.boolean("tilix-import-offered") && import::available() {
        #[cfg(feature = "update-check")]
        let (app, parent) = (app.clone(), window.clone());
        dialogs::offer_import(&window, move |accepted| {
            if accepted {
                import::run();
            }
            if let Err(error) = global.set_boolean("tilix-import-offered", true) {
                glib::g_warning!("tilix-rs", "Could not save the import choice: {error}");
            }
            #[cfg(feature = "update-check")]
            crate::update::offer(&app, &parent);
        });
    } else {
        #[cfg(feature = "update-check")]
        crate::update::offer(app, &window);
    }
}

const REPOSITORY: &str = "https://github.com/alexblaeuer/tilix-rs";

fn show_about(app: &gtk::Application) {
    let dialog = gtk::AboutDialog::builder()
        .program_name("Tilix-rs")
        .logo_icon_name(settings::APP_ID)
        .version(env!("CARGO_PKG_VERSION"))
        .comments("A tiling terminal emulator. Unofficial port of Tilix to Rust and GTK 4, not affiliated with the Tilix project.")
        .copyright("Copyright © 2026 Alex Bläuer\nBased on Tilix, Copyright © 2020 Gerald Nunn")
        .website(REPOSITORY)
        .website_label("Tilix-rs on GitHub")
        .authors(["Alex Bläuer https://github.com/alexblaeuer"])
        .license_type(gtk::License::Mpl20)
        .modal(true)
        .build();
    dialog.add_credit_section(
        "Original application",
        &[
            "Tilix https://github.com/gnunn1/tilix",
            "Gerald Nunn",
            "The Tilix contributors https://github.com/gnunn1/tilix/blob/master/CREDITS.md",
        ],
    );
    dialog.set_transient_for(app.active_window().as_ref());
    dialog.present();
}
