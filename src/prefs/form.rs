/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Building blocks of the preference pages: widgets that are bound to a setting,
//! arranged in a grid with labels on the left.

use std::cell::Cell;

use gio::prelude::*;
use gtk::gdk::RGBA;
use gtk::pango::FontDescription;
use gtk::prelude::*;

use crate::profile::scheme;

const MARGIN: i32 = 18;

pub struct Form {
    pub settings: gio::Settings,
    grid: gtk::Grid,
    row: Cell<i32>,
}

impl Form {
    pub fn new(settings: &gio::Settings) -> Self {
        let grid = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(6)
            .margin_top(MARGIN)
            .margin_bottom(MARGIN)
            .margin_start(MARGIN)
            .margin_end(MARGIN)
            .build();
        Self {
            settings: settings.clone(),
            grid,
            row: Cell::new(0),
        }
    }

    /// The finished page, which scrolls if the window is too small for it.
    pub fn into_page(self) -> gtk::ScrolledWindow {
        gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&self.grid)
            .build()
    }

    fn next_row(&self) -> i32 {
        self.row.replace(self.row.get() + 1)
    }

    // Layout

    /// Adds a widget that takes the whole width.
    pub fn wide(&self, widget: &impl IsA<gtk::Widget>) {
        self.grid.attach(widget, 0, self.next_row(), 2, 1);
    }

    pub fn row(&self, title: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Label {
        let label = gtk::Label::builder()
            .label(title)
            .halign(gtk::Align::End)
            .build();
        let row = self.next_row();
        self.grid.attach(&label, 0, row, 1, 1);
        self.grid.attach(widget, 1, row, 1, 1);
        label.set_mnemonic_widget(Some(widget));
        label
    }

    pub fn heading(&self, text: &str) {
        let label = gtk::Label::builder()
            .label(text)
            .halign(gtk::Align::Start)
            .css_classes(["heading"])
            .build();
        if self.row.get() > 0 {
            label.set_margin_top(12);
        }
        self.wide(&label);
    }

    pub fn note(&self, text: &str) {
        let label = gtk::Label::builder()
            .label(text)
            .wrap(true)
            .max_width_chars(70)
            .xalign(0.0)
            .css_classes(["dim-label"])
            .build();
        self.wide(&label);
    }

    // Widgets

    pub fn check(&self, key: &str, title: &str) -> gtk::CheckButton {
        let check = gtk::CheckButton::with_label(title);
        self.settings.bind(key, &check, "active").build();
        self.wide(&check);
        check
    }

    /// A check button that is on while the setting is off.
    pub fn inverted_check(&self, key: &str, title: Option<&str>) -> gtk::CheckButton {
        let check = gtk::CheckButton::builder().build();
        check.set_label(title);
        let bind = self.settings.bind(key, &check, "active");
        bind.invert_boolean().build();
        check
    }

    /// A list to choose from. Each entry has the value to store and its title.
    pub fn choice<V: Clone + ToVariant>(&self, key: &str, entries: &[(V, &str)]) -> gtk::DropDown {
        let titles: Vec<&str> = entries.iter().map(|(_, title)| *title).collect();
        let values: Vec<glib::Variant> = entries.iter().map(|(v, _)| v.to_variant()).collect();
        let drop_down = gtk::DropDown::from_strings(&titles);
        drop_down.set_halign(gtk::Align::Start);
        let positions = values.clone();
        self.settings
            .bind(key, &drop_down, "selected")
            .mapping(move |stored, _| {
                let position = positions.iter().position(|value| value == stored);
                let position = position.map_or(gtk::INVALID_LIST_POSITION, |p| p as u32);
                Some(position.to_value())
            })
            .set_mapping(move |selected, _| {
                let position: u32 = selected.get().ok()?;
                values.get(position as usize).cloned()
            })
            .build();
        drop_down
    }

    pub fn spin(&self, key: &str, min: f64, max: f64, step: f64) -> gtk::SpinButton {
        let spin = gtk::SpinButton::with_range(min, max, step);
        spin.set_halign(gtk::Align::Start);
        self.settings.bind(key, &spin, "value").build();
        spin
    }

    pub fn scale(&self, key: &str, min: f64, max: f64) -> gtk::Scale {
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, 10.0);
        scale.set_draw_value(true);
        scale.set_value_pos(gtk::PositionType::Right);
        scale.set_hexpand(true);
        self.settings
            .bind(key, &scale.adjustment(), "value")
            .build();
        scale
    }

    pub fn entry(&self, key: &str) -> gtk::Entry {
        let entry = gtk::Entry::builder().hexpand(true).build();
        self.settings.bind(key, &entry, "text").build();
        entry
    }

    /// A check button for a custom font with the button that selects it.
    /// `system_key` is the setting that says to use the font of the system.
    pub fn font(&self, system_key: &str, key: &str, title: &str) {
        let dialog = gtk::FontDialog::builder().title(title).build();
        let button = gtk::FontDialogButton::new(Some(dialog));
        self.settings
            .bind(key, &button, "font-desc")
            .mapping(|stored, _| Some(FontDescription::from_string(stored.str()?).to_value()))
            .set_mapping(|font, _| {
                let font: FontDescription = font.get().ok()?;
                Some(font.to_str().to_variant())
            })
            .build();
        self.enable_unless(system_key, &button);
        let check = self.inverted_check(system_key, None);
        let line = line(&[check.upcast_ref(), button.upcast_ref()]);
        self.row("Custom font", &line);
    }

    pub fn color(&self, key: &str, title: &str) -> gtk::ColorDialogButton {
        let button = color_button(title);
        self.settings
            .bind(key, &button, "rgba")
            .mapping(|stored, _| Some(color(stored.str()?).to_value()))
            .set_mapping(|rgba, _| Some(scheme::hex(rgba.get().ok()?).to_variant()))
            .build();
        button
    }

    /// Like `color`, for one entry of a setting that holds a list.
    pub fn list_color(
        &self,
        key: &'static str,
        index: usize,
        title: &str,
    ) -> gtk::ColorDialogButton {
        let button = color_button(title);
        let settings = self.settings.clone();
        self.settings
            .bind(key, &button, "rgba")
            .mapping(move |stored, _| {
                let colors: Vec<String> = stored.get()?;
                Some(color(colors.get(index).map_or("", String::as_str)).to_value())
            })
            .set_mapping(move |rgba, _| {
                let mut colors: Vec<String> = settings.value(key).get()?;
                *colors.get_mut(index)? = scheme::hex(rgba.get().ok()?);
                Some(colors.to_variant())
            })
            .build();
        button
    }

    // Widgets that depend on another setting. Call these after binding the widget
    // itself, because GSettings binds the sensitivity too.

    pub fn enable_if(&self, key: &str, widget: &impl IsA<gtk::Widget>) {
        enable_if(&self.settings, key, widget);
    }

    pub fn enable_unless(&self, key: &str, widget: &impl IsA<gtk::Widget>) {
        let bind = self.settings.bind(key, widget.as_ref(), "sensitive");
        bind.get().no_sensitivity().invert_boolean().build();
    }
}

pub fn enable_if(settings: &gio::Settings, key: &str, widget: &impl IsA<gtk::Widget>) {
    let bind = settings.bind(key, widget.as_ref(), "sensitive");
    bind.get().no_sensitivity().build();
}

/// Widgets side by side.
pub fn line(widgets: &[&gtk::Widget]) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for widget in widgets {
        line.append(*widget);
    }
    line
}

pub fn dim_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("dim-label");
    label
}

/// Keeps something alive for as long as the widget, such as settings objects
/// with signal handlers. It must not hold the widget itself.
pub fn keep_alive(widget: &impl IsA<gtk::Widget>, value: impl Sized + 'static) {
    widget.connect_destroy(move |_| {
        let _ = &value;
    });
}

pub fn report(result: Result<(), glib::BoolError>) {
    if let Err(error) = result {
        glib::g_warning!("tilix-rs", "Could not save a setting: {error}");
    }
}

fn color(text: &str) -> RGBA {
    RGBA::parse(text).unwrap_or(RGBA::BLACK)
}

fn color_button(title: &str) -> gtk::ColorDialogButton {
    let dialog = gtk::ColorDialog::builder()
        .title(title)
        .with_alpha(false)
        .build();
    let button = gtk::ColorDialogButton::new(Some(dialog));
    button.set_tooltip_text(Some(title));
    button.set_valign(gtk::Align::Center);
    button.set_halign(gtk::Align::Start);
    button
}
