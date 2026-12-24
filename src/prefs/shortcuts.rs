/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The page to change keyboard shortcuts, and the window that shows them.

use std::cell::RefCell;
use std::rc::Rc;

use gio::prelude::*;
use gtk::gdk::{Key, ModifierType};
use gtk::prelude::*;

use super::form::{keep_alive, report};
use crate::actions::ACTIONS;
use crate::settings::SHORTCUT_DISABLED;
use crate::window::dialogs;
use crate::{profile, settings};

/// Nautilus no longer lets extensions set a shortcut.
const UNSUPPORTED: &str = "nautilus-open";

/// How many shortcuts the overview shows below one title.
const MAX_GROUP: u32 = 10;

/// The modifiers of accelerators, apart from Shift.
const STRONG: ModifierType = ModifierType::CONTROL_MASK
    .union(ModifierType::ALT_MASK)
    .union(ModifierType::SUPER_MASK)
    .union(ModifierType::META_MASK)
    .union(ModifierType::HYPER_MASK);

/// A setting that holds a shortcut.
struct Shortcut {
    label: String,
    group: &'static str,
    settings: gio::Settings,
    key: &'static str,
}

impl Shortcut {
    fn accelerator(&self) -> Option<(Key, ModifierType)> {
        gtk::accelerator_parse(self.settings.string(self.key))
    }

    fn store(&self, accelerator: &str) {
        report(self.settings.set_string(self.key, accelerator));
    }
}

fn group(key: &str) -> &'static str {
    match key.split_once('-').map(|(prefix, _)| prefix) {
        Some("app") => "Application",
        Some("win") => "Window",
        Some("session") => "Session",
        _ => "Terminal",
    }
}

fn all_shortcuts() -> Vec<Rc<Shortcut>> {
    let keybindings = settings::keybindings();
    let actions = ACTIONS.iter().filter(|a| a.key != UNSUPPORTED);
    let actions = actions.map(|action| Shortcut {
        label: action.label.to_owned(),
        group: group(action.key),
        settings: keybindings.clone(),
        key: action.key,
    });
    let profiles = profile::all().into_iter().map(|profile| Shortcut {
        settings: settings::profile(&profile.uuid),
        label: profile.name,
        group: "Profile",
        key: "shortcut",
    });
    actions.chain(profiles).map(Rc::new).collect()
}

struct Page {
    list: gtk::ListBox,
    /// In the order of the rows.
    shortcuts: RefCell<Vec<Rc<Shortcut>>>,
    change: gtk::Button,
    reset: gtk::Button,
}

/// The page, and the search bar that belongs above it.
pub fn page(global: &gio::Settings) -> (gtk::Box, gtk::SearchBar) {
    let page = Rc::new(Page {
        list: gtk::ListBox::builder()
            .activate_on_single_click(false)
            .build(),
        shortcuts: RefCell::default(),
        change: gtk::Button::with_label("Change…"),
        reset: gtk::Button::builder()
            .icon_name("edit-undo-symbolic")
            .tooltip_text("Restore default shortcut for this action")
            .build(),
    });
    let entry = gtk::SearchEntry::builder().hexpand(true).build();
    let search = gtk::SearchBar::builder().child(&entry).build();
    search.connect_entry(&entry);
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&page.list)
        .has_frame(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let enabled = gtk::CheckButton::with_label("Enable shortcuts");
    global
        .bind("accelerators-enabled", &enabled, "active")
        .build();
    super::form::enable_if(global, "accelerators-enabled", &page.list);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    buttons.append(&page.change);
    buttons.append(&page.reset);
    enabled.set_hexpand(true);
    enabled.set_halign(gtk::Align::End);
    buttons.append(&enabled);
    let root = dialogs::content_box();
    root.append(&search);
    root.append(&scrolled);
    root.append(&buttons);

    page.list.set_header_func(glib::clone!(
        #[weak]
        page,
        move |row, before| page.update_header(row, before)
    ));
    page.list.set_filter_func(glib::clone!(
        #[weak]
        page,
        #[weak]
        entry,
        #[upgrade_or]
        true,
        move |row| {
            let wanted = entry.text().to_lowercase();
            let shortcut = page.shortcut(row);
            shortcut.is_some_and(|s| s.label.to_lowercase().contains(&wanted))
        }
    ));
    entry.connect_search_changed(glib::clone!(
        #[weak]
        page,
        move |_| page.list.invalidate_filter()
    ));
    page.list.connect_row_activated(glib::clone!(
        #[weak]
        page,
        move |_, _| page.ask()
    ));
    page.list.connect_selected_rows_changed(glib::clone!(
        #[weak]
        page,
        move |_| page.update_buttons()
    ));
    page.change.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |_| page.ask()
    ));
    page.reset.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |_| {
            if let Some(shortcut) = page.selected() {
                let default = shortcut.settings.default_value(shortcut.key);
                let default = default.and_then(|v| v.get::<String>());
                page.assign(&shortcut, &default.unwrap_or_default());
            }
        }
    ));
    let profiles = settings::profile_list();
    profiles.connect_changed(
        Some("list"),
        glib::clone!(
            #[weak]
            page,
            move |_, _| page.fill()
        ),
    );
    // Changes are only reported for settings that were read before.
    let _ = profiles.strv("list");
    page.fill();
    keep_alive(&root, (page, profiles));
    (root, search)
}

impl Page {
    fn fill(&self) {
        self.list.remove_all();
        self.shortcuts.replace(all_shortcuts());
        for shortcut in self.shortcuts.borrow().iter() {
            let title = gtk::Label::builder()
                .hexpand(true)
                .xalign(0.0)
                .label(&shortcut.label)
                .build();
            let keys = gtk::Label::new(None);
            shortcut
                .settings
                .bind(shortcut.key, &keys, "label")
                .get()
                .mapping(|stored, _| Some(display(stored.str()?).to_value()))
                .build();
            let line = super::form::line(&[title.upcast_ref(), keys.upcast_ref()]);
            line.set_margin_start(18);
            line.set_margin_end(12);
            line.set_margin_top(6);
            line.set_margin_bottom(6);
            self.list.append(&line);
        }
        self.list.invalidate_headers();
        self.list.invalidate_filter();
        self.update_buttons();
    }

    fn shortcut(&self, row: &gtk::ListBoxRow) -> Option<Rc<Shortcut>> {
        // Rows can be on their way out while the list is filled again.
        let index = usize::try_from(row.index()).ok()?;
        self.shortcuts.try_borrow().ok()?.get(index).cloned()
    }

    fn selected(&self) -> Option<Rc<Shortcut>> {
        self.shortcut(&self.list.selected_row()?)
    }

    fn update_buttons(&self) {
        let selected = self.selected().is_some();
        self.change.set_sensitive(selected);
        self.reset.set_sensitive(selected);
    }

    fn update_header(&self, row: &gtk::ListBoxRow, before: Option<&gtk::ListBoxRow>) {
        let group = |row: &gtk::ListBoxRow| self.shortcut(row).map(|s| s.group);
        let current = group(row);
        if current == before.and_then(group) {
            row.set_header(gtk::Widget::NONE);
        } else {
            let title = gtk::Label::builder()
                .label(current.unwrap_or_default())
                .xalign(0.0)
                .margin_start(6)
                .margin_top(12)
                .margin_bottom(6)
                .css_classes(["heading"])
                .build();
            row.set_header(Some(&title));
        }
    }

    fn window(&self) -> Option<gtk::Window> {
        self.list.root().and_downcast()
    }

    /// Asks for new keys for the selected shortcut.
    fn ask(self: &Rc<Self>) {
        let Some(shortcut) = self.selected() else {
            return;
        };
        let title = shortcut.label.clone();
        let page = Rc::downgrade(self);
        capture(self.window().as_ref(), &title, move |accelerator| {
            if let Some(page) = page.upgrade() {
                page.assign(&shortcut, accelerator);
            }
        });
    }

    /// Stores a shortcut. If something else uses it, asks whether to take it away.
    fn assign(&self, shortcut: &Rc<Shortcut>, accelerator: &str) {
        let wanted = gtk::accelerator_parse(accelerator);
        let shortcuts = self.shortcuts.borrow();
        let other = shortcuts
            .iter()
            .find(|s| !Rc::ptr_eq(s, shortcut) && wanted.is_some() && s.accelerator() == wanted);
        let Some(other) = other else {
            return shortcut.store(accelerator);
        };
        let question = gtk::Label::builder()
            .label(format!(
                "The shortcut {} is already assigned to {}.\n\
                 Disable the shortcut for the other action and assign here instead?",
                display(accelerator),
                other.label
            ))
            .build();
        let content = dialogs::content_box();
        content.append(&question);
        let (shortcut, other) = (shortcut.clone(), other.clone());
        let accelerator = accelerator.to_owned();
        dialogs::dialog(
            self.window().as_ref(),
            "Overwrite Existing Shortcut",
            "Overwrite",
            &content,
            move || {
                other.store(SHORTCUT_DISABLED);
                shortcut.store(&accelerator);
            },
        )
        .present();
    }
}

/// How a stored shortcut is shown.
fn display(accelerator: &str) -> String {
    match gtk::accelerator_parse(accelerator) {
        Some((key, modifiers)) => gtk::accelerator_get_label(key, modifiers).into(),
        None => "Disabled".to_owned(),
    }
}

/// Waits for a key combination in a window of its own.
fn capture(parent: Option<&gtk::Window>, title: &str, done: impl Fn(&str) + 'static) {
    let content = dialogs::content_box();
    content.append(&gtk::Label::new(Some(&format!(
        "Press the new shortcut for “{title}”."
    ))));
    content.append(&super::form::dim_label(
        "Escape cancels, Backspace switches the shortcut off.",
    ));
    let window = gtk::Window::builder()
        .title("Set Shortcut")
        .modal(true)
        .destroy_with_parent(true)
        .resizable(false)
        .child(&content)
        .build();
    window.set_transient_for(parent);
    let keys = gtk::EventControllerKey::new();
    // Before the shortcuts of the application get to see the keys.
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(glib::clone!(
        #[weak]
        window,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |controller, key, _, state| {
            let event = controller.current_event();
            let event = event.and_then(|e| e.downcast::<gtk::gdk::KeyEvent>().ok());
            let consumed = event.map_or(ModifierType::empty(), |e| e.consumed_modifiers());
            let (key, modifiers) = normalize(key, state, consumed);
            let accelerator = match (key, modifiers.is_empty()) {
                (Key::Escape, true) => None,
                (Key::BackSpace, true) => Some(SHORTCUT_DISABLED.into()),
                _ if gtk::accelerator_valid(key, modifiers) && !types_text(key, modifiers) => {
                    Some(gtk::accelerator_name(key, modifiers))
                }
                _ => return glib::Propagation::Stop,
            };
            window.close();
            if let Some(accelerator) = accelerator {
                done(&accelerator);
            }
            glib::Propagation::Stop
        }
    ));
    window.add_controller(keys);
    // Lets combinations through that the desktop uses itself.
    window.connect_map(|window| {
        if let Some(toplevel) = window.surface().and_downcast::<gtk::gdk::Toplevel>() {
            toplevel.inhibit_system_shortcuts(None::<&gtk::gdk::Event>);
        }
    });
    window.present();
}

/// Turns a key event into the form that accelerators are stored in, as
/// GtkCellRendererAccel does.
fn normalize(key: Key, state: ModifierType, consumed: ModifierType) -> (Key, ModifierType) {
    let mut modifiers = state & (STRONG | ModifierType::SHIFT_MASK) & !consumed;
    let lower = match key {
        Key::ISO_Left_Tab => Key::Tab,
        _ => key.to_lower(),
    };
    if lower != key {
        modifiers |= ModifierType::SHIFT_MASK;
    }
    (lower, modifiers)
}

/// Keys that produce text stay with the terminal unless there is a modifier.
fn types_text(key: Key, modifiers: ModifierType) -> bool {
    !modifiers.intersects(STRONG) && key.to_unicode().is_some()
}

/// Shows all shortcuts, grouped as in Tilix.
pub fn show_overview(app: &gtk::Application) {
    let window = gtk::ShortcutsWindow::builder()
        .modal(true)
        .destroy_with_parent(true)
        .build();
    let mut section: Option<(&str, gtk::ShortcutsSection)> = None;
    let mut open_group: Option<(&str, gtk::ShortcutsGroup)> = None;
    let mut group_size = 0;
    for action in ACTIONS.iter().filter(|a| a.key != UNSUPPORTED) {
        let name = match group(action.key) {
            "Window" => "Application",
            name => name,
        };
        if section.as_ref().is_none_or(|(n, _)| *n != name) {
            let new = gtk::ShortcutsSection::builder()
                .section_name(name.to_lowercase())
                .title(name)
                .max_height(MAX_GROUP + 2)
                .build();
            window.add_section(&new);
            section = Some((name, new));
            open_group = None;
        }
        // GTK does not split groups, so large ones would need a tall screen.
        if group_size == MAX_GROUP || open_group.as_ref().is_none_or(|(n, _)| *n != action.group) {
            group_size = 0;
            let new = gtk::ShortcutsGroup::builder().title(action.group).build();
            if let Some((_, section)) = &section {
                section.add_group(&new);
            }
            open_group = Some((action.group, new));
        }
        let accels = app.accels_for_action(&action.detailed_name());
        let shortcut = gtk::ShortcutsShortcut::builder()
            .title(action.label)
            .build();
        if let Some(accel) = accels.first() {
            shortcut.set_accelerator(Some(accel));
        }
        if let Some((_, group)) = &open_group {
            group.add_shortcut(&shortcut);
            group_size += 1;
        }
    }
    window.set_transient_for(app.active_window().as_ref());
    window.present();
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: ModifierType = ModifierType::CONTROL_MASK;
    const SHIFT: ModifierType = ModifierType::SHIFT_MASK;

    #[test]
    fn shift_is_kept_for_letters_and_tab() {
        let none = ModifierType::empty();
        assert_eq!(
            normalize(Key::T, CTRL | SHIFT, SHIFT),
            (Key::t, CTRL | SHIFT)
        );
        assert_eq!(normalize(Key::t, CTRL, none), (Key::t, CTRL));
        assert_eq!(
            normalize(Key::ISO_Left_Tab, CTRL | SHIFT, SHIFT),
            (Key::Tab, CTRL | SHIFT)
        );
        // Shift is part of what makes this key.
        assert_eq!(
            normalize(Key::exclam, CTRL | SHIFT, SHIFT),
            (Key::exclam, CTRL)
        );
    }

    #[test]
    fn typing_keys_need_a_modifier() {
        assert!(types_text(Key::a, SHIFT));
        assert!(types_text(Key::Return, ModifierType::empty()));
        assert!(!types_text(Key::a, CTRL));
        assert!(!types_text(Key::F5, ModifierType::empty()));
        assert!(!types_text(Key::Insert, SHIFT));
    }
}
