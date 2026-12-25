/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The pages with settings that apply to the whole application.

use gio::prelude::*;
use gtk::prelude::*;

use super::form::{Form, dim_label, enable_if, line, report};
use super::lists;
use super::title_entry::{Scope, with_variables};
use crate::encoding::ENCODINGS;

const SIDES: &[(&str, &str)] = &[
    ("left", "Left"),
    ("right", "Right"),
    ("top", "Top"),
    ("bottom", "Bottom"),
];

pub fn global(settings: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(settings);
    form.heading("Behavior");
    for (key, title) in [
        (
            "prompt-on-new-session",
            "Prompt when creating a new session",
        ),
        (
            "focus-follow-mouse",
            "Focus a terminal when the mouse moves over it",
        ),
        ("auto-hide-mouse", "Autohide the mouse pointer when typing"),
        (
            "middle-click-close",
            "Close terminal by clicking middle mouse button on title",
        ),
        (
            "control-scroll-zoom",
            "Zoom the terminal using <Control> and scroll wheel",
        ),
        (
            "control-click-titlebar",
            "Require the <Control> modifier to edit title on click",
        ),
        (
            "close-with-last-session",
            "Close window when last session is closed",
        ),
        ("window-save-state", "Save and restore window state"),
        (
            "always-use-regex-in-search",
            "Always search using regular expressions",
        ),
        (
            "notify-on-process-complete",
            "Send desktop notification on process complete",
        ),
    ] {
        form.check(key, title);
    }
    let modes = [
        ("new-window", "New Window"),
        ("new-session", "New Session"),
        ("split-right", "Split Right"),
        ("split-down", "Split Down"),
        ("focus-window", "Focus Window"),
    ];
    let mode = form.choice("new-instance-mode", &modes);
    let label = gtk::Label::new(Some("On new instance"));
    form.wide(&line(&[label.upcast_ref(), mode.upcast_ref()]));

    form.heading("Clipboard");
    for (key, title) in [
        ("paste-advanced-default", "Always use advanced paste dialog"),
        ("unsafe-paste-alert", "Warn when attempting unsafe paste"),
        (
            "paste-strip-first-char",
            "Strip first character of paste if comment or variable declaration",
        ),
        (
            "paste-strip-trailing-whitespace",
            "Strip trailing whitespaces and linebreak characters on paste",
        ),
        (
            "copy-on-select",
            "Automatically copy text to clipboard when selecting",
        ),
    ] {
        form.check(key, title);
    }

    #[cfg(feature = "update-check")]
    {
        form.heading("Updates");
        form.check(
            "update-check",
            "Ask GitHub once a day whether there is a new version",
        );
        form.wide(&crate::update::check_now_row());
    }
    form.into_page()
}

pub fn appearance(settings: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(settings);
    let styles = [
        ("normal", "Normal"),
        ("disable-csd", "Disable CSD"),
        ("disable-csd-hide-toolbar", "Disable CSD, hide toolbar"),
        ("borderless", "Borderless"),
    ];
    let style = form.choice("window-style", &styles);
    let hint = dim_label("Applies to new windows");
    form.row(
        "Window style",
        &line(&[style.upcast_ref(), hint.upcast_ref()]),
    );
    let styles = [("normal", "Normal"), ("small", "Small"), ("none", "None")];
    form.row(
        "Terminal title style",
        &form.choice("terminal-title-style", &styles),
    );
    form.row("Tab position", &form.choice("tab-position", SIDES));
    let variants = [("system", "Default"), ("light", "Light"), ("dark", "Dark")];
    form.row("Theme variant", &form.choice("theme-variant", &variants));
    form.row("Background image", &background_image(&form));
    let entry = form.entry("session-name");
    form.row(
        "Default session name",
        &with_variables(&entry, Scope::Session),
    );
    let entry = form.entry("app-title");
    form.row("Application title", &with_variables(&entry, Scope::Window));
    for (key, title) in [
        ("enable-transparency", "Enable transparency"),
        ("enable-wide-handle", "Use a wide handle for splitters"),
        ("sidebar-on-right", "Place the sidebar on the right"),
        (
            "terminal-title-show-when-single",
            "Show the terminal title even if it's the only terminal",
        ),
        ("use-overlay-scrollbar", "Use overlay scrollbars"),
        ("use-tabs", "Use tabs instead of sidebar"),
    ] {
        form.check(key, title);
    }
    form.into_page()
}

/// Selects the image and how it is laid out. Without transparency the image
/// would not be visible.
fn background_image(form: &Form) -> gtk::Box {
    const KEY: &str = "background-image";
    let name = gtk::Label::builder()
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .max_width_chars(30)
        .build();
    form.settings
        .bind(KEY, &name, "label")
        .get()
        .mapping(|stored, _| {
            let path = std::path::Path::new(stored.str()?);
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            Some(
                name.unwrap_or_else(|| "Select Image…".to_owned())
                    .to_value(),
            )
        })
        .build();
    let choose = gtk::Button::builder().child(&name).build();
    let settings = form.settings.clone();
    choose.connect_clicked(move |button| {
        let images = gtk::FileFilter::new();
        images.set_name(Some("All Image Files"));
        for kind in ["image/jpeg", "image/png", "image/bmp"] {
            images.add_mime_type(kind);
        }
        let all = gtk::FileFilter::new();
        all.set_name(Some("All Files"));
        all.add_pattern("*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.extend_from_slice(&[images, all]);
        let dialog = gtk::FileDialog::builder()
            .title("Select Image")
            .filters(&filters)
            .build();
        let current = settings.string(KEY);
        if !current.is_empty() {
            dialog.set_initial_file(Some(&gio::File::for_path(&current)));
        }
        let window = button.root().and_downcast::<gtk::Window>();
        let settings = settings.clone();
        dialog.open(window.as_ref(), gio::Cancellable::NONE, move |file| {
            // An error means that nothing was selected.
            if let Some(path) = file.ok().and_then(|f| f.path()) {
                report(settings.set_string(KEY, &path.to_string_lossy()));
            }
        });
    });
    let reset = gtk::Button::builder()
        .icon_name("edit-delete-symbolic")
        .tooltip_text("Reset background image")
        .build();
    let settings = form.settings.clone();
    reset.connect_clicked(move |_| settings.reset(KEY));
    let modes = [
        ("scale", "Scale"),
        ("tile", "Tile"),
        ("center", "Center"),
        ("stretch", "Stretch"),
    ];
    let mode = form.choice("background-image-mode", &modes);
    let line = line(&[choose.upcast_ref(), reset.upcast_ref(), mode.upcast_ref()]);
    form.enable_if("enable-transparency", &line);
    line
}

/// Wayland leaves the place of a window to the desktop, so that most of these
/// settings only work on X11.
pub fn quake(settings: &gio::Settings, wayland: bool) -> gtk::ScrolledWindow {
    let form = Form::new(settings);
    let x11_only = |widget: &gtk::Widget| widget.set_sensitive(!wayland);
    let x11_row = |title: &str, widget: &gtk::Widget| {
        x11_only(widget);
        x11_only(form.row(title, widget).upcast_ref());
    };
    if wayland {
        form.note("On Wayland the desktop places the window. Settings that need X11 are disabled.");
    }
    form.heading("Size");
    form.row(
        "Height percent",
        &form.scale("quake-height-percent", 10.0, 90.0),
    );
    let width = form.scale("quake-width-percent", 10.0, 100.0);
    x11_row("Width percent", width.upcast_ref());
    let alignments = [("left", "Left"), ("center", "Center"), ("right", "Right")];
    let alignment = form.choice("quake-alignment", &alignments);
    x11_row("Alignment", alignment.upcast_ref());
    form.row("Tab position", &form.choice("quake-tab-position", SIDES));
    let positions = [("top", "Top"), ("bottom", "Bottom")];
    let position = form.choice("quake-window-position", &positions);
    x11_row("Window position", position.upcast_ref());

    form.heading("Options");
    let all = form.check(
        "quake-show-on-all-workspaces",
        "Show terminal on all workspaces",
    );
    x11_only(all.upcast_ref());
    form.check("quake-hide-lose-focus", "Hide window when focus is lost");
    let delay = form.spin("quake-hide-lose-focus-delay", 50.0, 1000.0, 50.0);
    let label = gtk::Label::new(Some("Delay hiding window by (ms)"));
    let delay = line(&[label.upcast_ref(), delay.upcast_ref()]);
    delay.set_margin_start(24);
    form.enable_if("quake-hide-lose-focus", &delay);
    form.wide(&delay);
    form.check("quake-hide-headerbar", "Hide the toolbar of the window");
    for (key, title) in [
        ("quake-keep-on-top", "Keep window always on top"),
        ("quake-active-monitor", "Display terminal on active monitor"),
    ] {
        x11_only(form.check(key, title).upcast_ref());
    }
    let monitors = gtk::gdk::Display::default().map_or(0, |d| d.monitors().n_items() as i32);
    let names: Vec<(i32, String)> = std::iter::once((-1, "Primary Monitor".to_owned()))
        .chain((0..monitors).map(|n| (n, format!("Monitor {n}"))))
        .collect();
    let entries: Vec<(i32, &str)> = names.iter().map(|(n, name)| (*n, name.as_str())).collect();
    let monitor = form.choice("quake-specific-monitor", &entries);
    let label = gtk::Label::new(Some("Display on specific monitor"));
    let monitor = line(&[label.upcast_ref(), monitor.upcast_ref()]);
    monitor.set_margin_start(24);
    if wayland {
        monitor.set_sensitive(false);
    } else {
        form.enable_unless("quake-active-monitor", &monitor);
    }
    form.wide(&monitor);
    form.into_page()
}

pub fn encoding(settings: &gio::Settings) -> gtk::ScrolledWindow {
    const KEY: &str = "encodings";
    let form = Form::new(settings);
    form.heading("Encodings showing in menu:");
    for (name, region) in ENCODINGS {
        let check = gtk::CheckButton::with_label(&format!("{name} {region}"));
        let current = settings.clone();
        settings
            .bind(KEY, &check, "active")
            .mapping(move |stored, _| {
                let names: Vec<String> = stored.get()?;
                Some(names.iter().any(|n| n == name).to_value())
            })
            .set_mapping(move |active, _| {
                let mut names: Vec<String> = current.value(KEY).get()?;
                names.retain(|n| n != name);
                if active.get().ok()? {
                    names.push((*name).to_owned());
                }
                Some(names.to_variant())
            })
            .build();
        form.wide(&check);
    }
    form.into_page()
}

pub fn advanced(settings: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(settings);
    links_and_triggers(&form);
    let limit = form.inverted_check(
        "trigger-unlimit-lines",
        Some("Limit number of lines for trigger processing to:"),
    );
    let lines = form.spin("triggers-lines", 256.0, f64::from(i32::MAX), 256.0);
    form.enable_unless("trigger-unlimit-lines", &lines);
    form.wide(&line(&[limit.upcast_ref(), lines.upcast_ref()]));
    form.into_page()
}

/// Shared by the advanced pages of the application and of a profile.
pub fn links_and_triggers(form: &Form) {
    for (title, text, edit) in [
        (
            "Custom Links",
            "A list of user defined links that can be clicked on in the terminal based on \
             regular expression definitions.",
            lists::edit_links as fn(&gio::Settings, &gtk::Button),
        ),
        (
            "Triggers",
            "Triggers are regular expressions that are used to check against output text in \
             the terminal. When a match is detected the configured action is executed.",
            lists::edit_triggers,
        ),
    ] {
        form.heading(title);
        form.note(text);
        edit_button(form, edit);
    }
}

pub fn edit_button(form: &Form, edit: fn(&gio::Settings, &gtk::Button)) {
    let button = gtk::Button::builder()
        .label("Edit…")
        .halign(gtk::Align::Start)
        .build();
    let settings = form.settings.clone();
    button.connect_clicked(move |button| edit(&settings, button));
    form.wide(&button);
}

/// The transparency slider of a profile depends on a setting of the application.
pub fn enable_with_transparency(global: &gio::Settings, widget: &impl IsA<gtk::Widget>) {
    enable_if(global, "enable-transparency", widget);
}
