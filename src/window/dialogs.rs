/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Questions the window asks.

use gio::prelude::*;
use gtk::gdk;
use gtk::prelude::*;

use super::Window;
use crate::{profile, settings};

const MARGIN: i32 = 18;

/// What is still running, grouped by window and session.
pub struct ProcessTree {
    pub label: String,
    pub children: Vec<ProcessTree>,
}

impl ProcessTree {
    pub fn leaf(label: String) -> Self {
        Self {
            label,
            children: Vec::new(),
        }
    }

    fn add_rows(&self, rows: &gtk::Box, depth: i32) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.set_margin_start(6 + depth * 18);
        row.set_margin_top(3);
        row.set_margin_bottom(3);
        if self.children.is_empty() {
            row.append(&gtk::Image::from_icon_name("utilities-terminal-symbolic"));
        }
        let label = gtk::Label::new(Some(&self.label));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        row.append(&label);
        rows.append(&row);
        for child in &self.children {
            child.add_rows(rows, depth + 1);
        }
    }
}

/// Builds a modal window with a cancel and an accept button. Escape cancels,
/// Enter accepts. The accept button is the default widget of the window.
pub fn dialog(
    parent: Option<&impl IsA<gtk::Window>>,
    title: &str,
    accept: &str,
    content: &impl IsA<gtk::Widget>,
    accepted: impl Fn() + 'static,
) -> gtk::Window {
    let window = gtk::Window::builder()
        .title(title)
        .modal(true)
        .destroy_with_parent(true)
        .child(content)
        .build();
    window.set_transient_for(parent);
    let cancel = gtk::Button::with_label("Cancel");
    let accept = gtk::Button::with_label(accept);
    accept.add_css_class("suggested-action");
    let header = gtk::HeaderBar::builder().show_title_buttons(false).build();
    header.pack_start(&cancel);
    header.pack_end(&accept);
    window.set_titlebar(Some(&header));
    window.set_default_widget(Some(&accept));

    cancel.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| window.close()
    ));
    accept.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| {
            // `accepted` may destroy the parent before GTK lets go of the dialog.
            window.set_transient_for(gtk::Window::NONE);
            window.close();
            accepted();
        }
    ));
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(glib::clone!(
        #[weak]
        window,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    ));
    window.add_controller(keys);
    accept.grab_focus();
    window
}

pub fn content_box() -> gtk::Box {
    gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(MARGIN)
        .margin_bottom(MARGIN)
        .margin_start(MARGIN)
        .margin_end(MARGIN)
        .build()
}

/// Lets a search field control a list below it: the text filters, the arrow keys
/// select, Enter accepts and Escape closes the dialog.
pub fn connect_search(
    search: &gtk::SearchEntry,
    window: &gtk::Window,
    filter: impl Fn(&str) + 'static,
    select_relative: impl Fn(i32) + 'static,
) {
    // `search-changed` comes late, so that Enter would take the old selection.
    search.connect_changed(move |search| filter(&search.text()));
    search.connect_stop_search(glib::clone!(
        #[weak]
        window,
        move |_| window.close()
    ));
    search.connect_activate(glib::clone!(
        #[weak]
        window,
        move |_| {
            if let Some(accept) = window.default_widget().filter(|w| w.is_sensitive()) {
                accept.activate();
            }
        }
    ));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        let offset = match key {
            gdk::Key::Down | gdk::Key::KP_Down => 1,
            gdk::Key::Up | gdk::Key::KP_Up => -1,
            _ => return glib::Propagation::Proceed,
        };
        select_relative(offset);
        glib::Propagation::Stop
    });
    search.add_controller(keys);
}

/// Asks a question that can be switched off for good with `setting`. If it is
/// off already, `confirmed` runs right away.
pub fn confirm(
    parent: Option<&impl IsA<gtk::Window>>,
    title: &str,
    question: &str,
    accept: &str,
    setting: &'static str,
    details: Option<&gtk::Widget>,
    confirmed: impl Fn() + 'static,
) {
    let global = settings::global();
    if !global.boolean(setting) {
        return confirmed();
    }
    let content = content_box();
    let label = gtk::Label::builder()
        .label(question)
        .wrap(true)
        .xalign(0.0)
        .build();
    content.append(&label);
    if let Some(details) = details {
        content.append(details);
    }
    let ignore = gtk::CheckButton::with_label("Do not show this again");
    // Keeps Enter on the button; on the check box it would only toggle it.
    ignore.set_focus_on_click(false);
    content.append(&ignore);
    let window = dialog(parent, title, accept, &content, move || {
        if ignore.is_active()
            && let Err(error) = global.set_boolean(setting, false)
        {
            glib::g_warning!("tilix-rs", "Could not save '{setting}': {error}");
        }
        confirmed();
    });
    window.present();
}

pub fn confirm_processes(
    parent: Option<&Window>,
    title: &str,
    processes: &[ProcessTree],
    confirmed: impl Fn() + 'static,
) {
    let rows = gtk::Box::new(gtk::Orientation::Vertical, 0);
    for process in processes {
        process.add_rows(&rows, 0);
    }
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&rows)
        .has_frame(true)
        .min_content_width(420)
        .min_content_height(120)
        .max_content_height(300)
        .propagate_natural_height(true)
        .build();
    confirm(
        parent,
        title,
        "There are processes still running as shown below, close anyway?",
        "Close Anyway",
        "prompt-on-close-process",
        Some(scrolled.upcast_ref()),
        confirmed,
    );
}

pub fn confirm_sessions(parent: &Window, confirmed: impl Fn() + 'static) {
    confirm(
        Some(parent),
        "Close Window",
        "There are multiple sessions open, close anyway?",
        "Close Anyway",
        "prompt-on-close",
        None,
        confirmed,
    );
}

/// Asks for a session name. `accepted` gets the text as typed.
pub fn session_name(parent: &Window, current: &str, accepted: impl Fn(&str) + 'static) {
    let content = content_box();
    let entry = name_entry(current);
    content.append(&entry);
    let window = dialog(
        Some(parent),
        "Change Session Name",
        "OK",
        &content,
        glib::clone!(
            #[weak]
            entry,
            move || accepted(&entry.text())
        ),
    );
    window.present();
    entry.grab_focus();
}

/// Asks for the name and the profile of a new session.
pub fn new_session(
    parent: &Window,
    name: &str,
    profile_uuid: &str,
    accepted: impl Fn(&str, &str) + 'static,
) {
    let profiles = profile::all();
    let names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
    let choice = gtk::DropDown::from_strings(&names);
    let current = profiles.iter().position(|p| p.uuid == profile_uuid);
    choice.set_selected(current.unwrap_or(0) as u32);
    let entry = name_entry(name);

    let content = content_box();
    for (title, widget) in [
        ("Name", entry.upcast_ref::<gtk::Widget>()),
        ("Profile", choice.upcast_ref()),
    ] {
        let label = gtk::Label::builder().label(title).xalign(0.0).build();
        content.append(&label);
        content.append(widget);
    }
    let window = dialog(
        Some(parent),
        "New Session",
        "OK",
        &content,
        glib::clone!(
            #[weak]
            entry,
            move || {
                if let Some(profile) = profiles.get(choice.selected() as usize) {
                    accepted(&entry.text(), &profile.uuid);
                }
            }
        ),
    );
    window.present();
    entry.grab_focus();
}

fn name_entry(text: &str) -> gtk::Entry {
    gtk::Entry::builder()
        .text(text)
        .activates_default(true)
        .width_chars(40)
        .build()
}

/// Offers to copy the settings of an installed Tilix.
pub fn offer_import(parent: &Window, answered: impl Fn(bool) + 'static) {
    let alert = gtk::AlertDialog::builder()
        .modal(true)
        .message("Import settings from Tilix?")
        .detail(
            "Copies the preferences, shortcuts and profiles you changed in Tilix. \
             Tilix keeps its own settings. This question appears only once.",
        )
        .buttons(["Don't Import", "Import"])
        .cancel_button(0)
        .default_button(1)
        .build();
    alert.choose(Some(parent), gio::Cancellable::NONE, move |answer| {
        // An error means the window went away; the next start asks again.
        if let Ok(button) = answer {
            answered(button == 1);
        }
    });
}

pub fn error(parent: Option<&impl IsA<gtk::Window>>, title: &str, detail: &str) {
    glib::g_warning!("tilix-rs", "{title}: {detail}");
    let alert = gtk::AlertDialog::builder()
        .modal(true)
        .message(title)
        .detail(detail)
        .build();
    alert.show(parent);
}
