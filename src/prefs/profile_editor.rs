/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The pages with the settings of one profile.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gio::prelude::*;
use gtk::prelude::*;

use super::form::{Form, dim_label, keep_alive, line, report};
use super::title_entry::{Scope, with_variables};
use super::{lists, pages};
use crate::encoding::ENCODINGS;
use crate::profile::scheme::{self, ColorScheme};
use crate::window::dialogs;
use crate::{profile, settings};

const COLOR_NAMES: [&str; 8] = [
    "Black",
    "Red",
    "Green",
    "Orange",
    "Blue",
    "Purple",
    "Turquoise",
    "Grey",
];

const ERASE_BINDINGS: &[(&str, &str)] = &[
    ("auto", "Automatic"),
    ("ascii-backspace", "Control-H"),
    ("ascii-delete", "ASCII DEL"),
    ("delete-sequence", "Escape sequence"),
    ("tty", "TTY"),
];

pub fn editor(uuid: &str, global: &gio::Settings) -> gtk::Notebook {
    let profile = settings::profile(uuid);
    let notebook = gtk::Notebook::builder()
        .show_border(false)
        .scrollable(true)
        .build();
    for (title, page) in [
        ("General", general(uuid, &profile)),
        ("Command", command(&profile)),
        ("Color", color(&profile, global)),
        ("Scrolling", scrolling(&profile)),
        ("Compatibility", compatibility(&profile)),
        ("Badge", badge(&profile)),
        ("Advanced", advanced(&profile)),
    ] {
        notebook.append_page(&page, Some(&gtk::Label::new(Some(title))));
    }
    notebook
}

/// Two number fields with their units and a button that resets both.
fn pair(form: &Form, title: &str, fields: [(&'static str, &str, f64, f64, f64); 2]) {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for (key, unit, min, max, step) in fields {
        line.append(&form.spin(key, min, max, step));
        line.append(&dim_label(unit));
    }
    let reset = gtk::Button::with_label("Reset");
    let keys = fields.map(|field| field.0);
    let settings = form.settings.clone();
    reset.connect_clicked(move |_| {
        for key in keys {
            settings.reset(key);
        }
    });
    line.append(&reset);
    form.row(title, &line);
}

fn general(uuid: &str, profile: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(profile);
    let name = gtk::Entry::builder().hexpand(true).build();
    let uuid = uuid.to_owned();
    profile
        .bind("visible-name", &name, "text")
        .mapping(move |stored, _| Some(profile::display_name(&uuid, stored.str()?).to_value()))
        .build();
    form.row("Profile name", &name);
    let title = form.entry("terminal-title");
    form.row("Terminal title", &with_variables(&title, Scope::Terminal));

    form.heading("Text Appearance");
    pair(
        &form,
        "Terminal size",
        [
            ("default-size-columns", "columns", 16.0, 511.0, 1.0),
            ("default-size-rows", "rows", 4.0, 511.0, 1.0),
        ],
    );
    pair(
        &form,
        "Cell spacing",
        [
            ("cell-width-scale", "width", 1.0, 2.0, 0.1),
            ("cell-height-scale", "height", 1.0, 2.0, 0.1),
        ],
    );
    form.row("Margin", &form.spin("draw-margin", 0.0, 256.0, 4.0));
    let modes = [
        ("never", "Never"),
        ("focused", "Focused"),
        ("unfocused", "Unfocused"),
        ("always", "Always"),
    ];
    form.row("Text blink mode", &form.choice("text-blink-mode", &modes));
    form.font("use-system-font", "font", "Choose A Terminal Font");
    form.row(
        "Word-wise select chars",
        &form.entry("select-by-word-chars"),
    );

    form.heading("Cursor");
    let shapes = [
        ("block", "Block"),
        ("ibeam", "IBeam"),
        ("underline", "Underline"),
    ];
    form.row("Cursor", &form.choice("cursor-shape", &shapes));
    let modes = [("system", "System"), ("on", "On"), ("off", "Off")];
    form.row(
        "Cursor blink mode",
        &form.choice("cursor-blink-mode", &modes),
    );

    form.heading("Notification");
    let bells = [
        ("none", "None"),
        ("sound", "Sound"),
        ("icon", "Icon"),
        ("icon-sound", "Icon and sound"),
    ];
    form.row("Terminal bell", &form.choice("terminal-bell", &bells));
    form.into_page()
}

fn command(profile: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(profile);
    form.check("login-shell", "Run command as a login shell");
    form.check(
        "use-custom-command",
        "Run a custom command instead of my shell",
    );
    let entry = form.entry("custom-command");
    form.enable_if("use-custom-command", &entry);
    let label = form.row("Command", &entry);
    form.enable_if("use-custom-command", &label);
    let actions = [
        ("close", "Exit the terminal"),
        ("restart", "Restart the command"),
        ("hold", "Hold the terminal open"),
    ];
    form.row("When command exits", &form.choice("exit-action", &actions));
    form.into_page()
}

fn scrolling(profile: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(profile);
    form.check("show-scrollbar", "Show scrollbar");
    form.check("scroll-on-output", "Scroll on output");
    form.check("scroll-on-keystroke", "Scroll on keystroke");
    let limit = form.inverted_check("scrollback-unlimited", Some("Limit scrollback to:"));
    let lines = form.spin("scrollback-lines", 256.0, f64::from(i32::MAX), 256.0);
    form.enable_unless("scrollback-unlimited", &lines);
    form.wide(&line(&[limit.upcast_ref(), lines.upcast_ref()]));
    form.into_page()
}

fn compatibility(profile: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(profile);
    for (title, key) in [
        ("Backspace key generates", "backspace-binding"),
        ("Delete key generates", "delete-binding"),
    ] {
        form.row(title, &form.choice(key, ERASE_BINDINGS));
    }
    let names: Vec<(&str, String)> = ENCODINGS
        .iter()
        .map(|(name, region)| (*name, format!("{name} {region}")))
        .collect();
    let entries: Vec<(&str, &str)> = names.iter().map(|(n, t)| (*n, t.as_str())).collect();
    form.row("Encoding", &form.choice("encoding", &entries));
    let widths = [("narrow", "Narrow"), ("wide", "Wide")];
    form.row(
        "Ambiguous-width characters",
        &form.choice("cjk-utf8-ambiguous-width", &widths),
    );
    form.into_page()
}

fn badge(profile: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(profile);
    let text = form.entry("badge-text");
    form.row("Badge", &with_variables(&text, Scope::Terminal));
    let positions = [
        ("northwest", "Northwest"),
        ("northeast", "Northeast"),
        ("southwest", "Southwest"),
        ("southeast", "Southeast"),
    ];
    form.row("Badge position", &form.choice("badge-position", &positions));
    form.font("badge-use-system-font", "badge-font", "Choose A Badge Font");
    form.into_page()
}

fn advanced(profile: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(profile);
    form.heading("Notify New Activity");
    form.note(
        "A notification can be raised when new activity occurs after a specified period of \
         silence.",
    );
    form.check("notify-silence-enabled", "Enable by default");
    let threshold = form.spin("notify-silence-threshold", 0.0, 3600.0, 60.0);
    let unit = dim_label("(seconds)");
    form.row(
        "Threshold for continuous silence",
        &line(&[threshold.upcast_ref(), unit.upcast_ref()]),
    );
    pages::links_and_triggers(&form);
    form.heading("Automatic Profile Switching");
    form.note(
        "Profiles are automatically selected based on the values entered here. Values are \
         entered using a username@hostname:directory format. Either the hostname or directory \
         can be omitted but the colon must be present. Entries with neither hostname or \
         directory are not permitted.",
    );
    let places = gtk::Label::builder().xalign(0.0).wrap(true).build();
    profile
        .bind("automatic-switch", &places, "label")
        .get()
        .mapping(|stored, _| Some(stored.get::<Vec<String>>()?.join("\n").to_value()))
        .build();
    profile
        .bind("automatic-switch", &places, "visible")
        .get()
        .mapping(|stored, _| Some((stored.n_children() > 0).to_value()))
        .build();
    form.wide(&places);
    pages::edit_button(&form, lists::edit_places);
    form.into_page()
}

// Colors

fn color(profile: &gio::Settings, global: &gio::Settings) -> gtk::ScrolledWindow {
    let form = Form::new(profile);
    let schemes = SchemeChooser::new(profile);
    form.row(
        "Color scheme",
        &line(&[schemes.choice.upcast_ref(), schemes.export.upcast_ref()]),
    );
    form.heading("Color palette");
    form.wide(&palette(&form));

    form.heading("Options");
    form.check(
        "use-theme-colors",
        "Use theme colors for foreground/background",
    );
    form.check("bold-is-bright", "Show bold text in bright colors");
    let transparency = form.scale("background-transparency-percent", 0.0, 100.0);
    pages::enable_with_transparency(global, &transparency);
    form.row("Transparency", &transparency);
    form.row(
        "Unfocused dim",
        &form.scale("dim-transparency-percent", 0.0, 100.0),
    );
    form.heading("More colors");
    form.wide(&more_colors(&form));
    let page = form.into_page();
    keep_alive(&page, schemes);
    page
}

fn palette(form: &Form) -> gtk::Grid {
    let grid = color_grid();
    for (column, key, title) in [
        (0, "background-color", "Background"),
        (3, "foreground-color", "Foreground"),
    ] {
        let button = form.color(key, &format!("Select {title} Color"));
        form.enable_unless("use-theme-colors", &button);
        grid.attach(&button, column, 0, 1, 1);
        grid.attach(&start_label(title), column + 1, 0, 2, 1);
    }
    for (index, name) in COLOR_NAMES.iter().enumerate() {
        let column = if index < 4 { 0 } else { 3 };
        let row = index as i32 % 4 + 1;
        let normal = form.list_color("palette", index, &format!("Select {name} Color"));
        let light = form.list_color("palette", index + 8, &format!("Select {name} Light Color"));
        grid.attach(&normal, column, row, 1, 1);
        grid.attach(&light, column + 1, row, 1, 1);
        let label = start_label(name);
        label.set_margin_end(24);
        grid.attach(&label, column + 2, row, 1, 1);
    }
    grid
}

/// Colors that are only used if switched on. Tilix has them in a popover.
fn more_colors(form: &Form) -> gtk::Grid {
    let grid = color_grid();
    grid.attach(&dim_label("Text"), 1, 0, 1, 1);
    grid.attach(&dim_label("Background"), 2, 0, 1, 1);
    for (row, (title, switch, foreground, background)) in [
        (
            "Cursor",
            "cursor-colors-set",
            "cursor-foreground-color",
            Some("cursor-background-color"),
        ),
        (
            "Highlight",
            "highlight-colors-set",
            "highlight-foreground-color",
            Some("highlight-background-color"),
        ),
        ("Bold", "bold-color-set", "bold-color", None),
        ("Badge", "badge-color-set", "badge-color", None),
    ]
    .into_iter()
    .enumerate()
    {
        let row = row as i32 + 1;
        let check = gtk::CheckButton::with_label(title);
        form.settings.bind(switch, &check, "active").build();
        grid.attach(&check, 0, row, 1, 1);
        let button = form.color(foreground, &format!("Select {title} Foreground Color"));
        form.enable_if(switch, &button);
        grid.attach(&button, 1, row, 1, 1);
        if let Some(background) = background {
            let button = form.color(background, &format!("Select {title} Background Color"));
            form.enable_if(switch, &button);
            grid.attach(&button, 2, row, 1, 1);
        }
    }
    grid
}

fn color_grid() -> gtk::Grid {
    gtk::Grid::builder()
        .column_spacing(6)
        .row_spacing(6)
        .build()
}

fn start_label(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).build()
}

/// Selects a color scheme. The profile stores only colors, so the scheme shown
/// is the one with the same colors, or "Custom".
struct SchemeChooser {
    profile: gio::Settings,
    schemes: RefCell<Vec<ColorScheme>>,
    choice: gtk::DropDown,
    export: gtk::Button,
    /// Set while the program changes the selection or the colors, not the user.
    updating: Cell<bool>,
}

impl SchemeChooser {
    fn new(profile: &gio::Settings) -> Rc<Self> {
        let this = Rc::new(Self {
            profile: profile.clone(),
            schemes: RefCell::default(),
            choice: gtk::DropDown::from_strings(&[]),
            export: gtk::Button::with_label("Export"),
            updating: Cell::new(false),
        });
        this.load();
        this.choice.connect_selected_notify(glib::clone!(
            #[weak]
            this,
            move |_| this.selected()
        ));
        this.export.connect_clicked(glib::clone!(
            #[weak]
            this,
            move |_| this.ask_where_to_export()
        ));
        profile.connect_changed(
            None,
            glib::clone!(
                #[weak]
                this,
                move |_, _| this.show_current()
            ),
        );
        this
    }

    fn load(&self) {
        let schemes = scheme::load_all();
        let mut names: Vec<&str> = schemes.iter().map(|s| s.name.as_str()).collect();
        names.push("Custom");
        self.updating.set(true);
        self.choice.set_model(Some(&gtk::StringList::new(&names)));
        self.updating.set(false);
        self.schemes.replace(schemes);
        self.show_current();
    }

    fn show_current(&self) {
        if self.updating.get() {
            return;
        }
        let current = ColorScheme::from_profile(&self.profile);
        let schemes = self.schemes.borrow();
        let position = schemes.iter().position(|s| s.same_colors(&current));
        self.updating.set(true);
        self.choice
            .set_selected(position.unwrap_or(schemes.len()) as u32);
        self.updating.set(false);
        self.export.set_sensitive(position.is_none());
    }

    fn selected(&self) {
        if self.updating.get() {
            return;
        }
        let schemes = self.schemes.borrow();
        if let Some(scheme) = schemes.get(self.choice.selected() as usize) {
            self.updating.set(true);
            report(scheme.apply_to(&self.profile));
            self.updating.set(false);
            self.export.set_sensitive(false);
        } else {
            // "Custom" keeps the colors as a starting point.
            self.export.set_sensitive(true);
        }
    }

    fn ask_where_to_export(self: &Rc<Self>) {
        let folder = glib::user_config_dir().join("tilix-rs/schemes");
        let window = self.export.root().and_downcast::<gtk::Window>();
        if let Err(error) = std::fs::create_dir_all(&folder) {
            let detail = format!("{}: {error}", folder.display());
            return dialogs::error(window.as_ref(), "Could not create the folder", &detail);
        }
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("All JSON Files"));
        filter.add_pattern("*.json");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder()
            .title("Export Color Scheme")
            .initial_folder(&gio::File::for_path(&folder))
            .initial_name("Custom.json")
            .filters(&filters)
            .build();
        let this = Rc::downgrade(self);
        dialog.save(
            window.clone().as_ref(),
            gio::Cancellable::NONE,
            move |file| {
                // An error means that nothing was selected.
                let Some((this, path)) = this.upgrade().zip(file.ok().and_then(|f| f.path()))
                else {
                    return;
                };
                let mut scheme = ColorScheme::from_profile(&this.profile);
                let name = path.file_stem().map(|n| n.to_string_lossy());
                scheme.name = name.unwrap_or_default().into_owned();
                match std::fs::write(&path, scheme.to_json()) {
                    Ok(()) => this.load(),
                    Err(error) => dialogs::error(
                        window.as_ref(),
                        "Could not save the color scheme",
                        &format!("{}: {error}", path.display()),
                    ),
                }
            },
        );
    }
}
