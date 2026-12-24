/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The password manager. The passwords are in the keyring of the desktop.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::rc::Rc;

use gio::prelude::*;
use gtk::prelude::*;
use oo7::{Item, Keyring, XDG_SCHEMA_ATTRIBUTE};

use crate::settings;
use crate::window::dialogs;

/// Tells our passwords from those of other programs, Tilix included.
const SCHEMA: &str = "io.github.alexblaeuer.TilixRs.Password";

/// What we show. The password itself stays in the keyring until it is needed.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    id: String,
    name: String,
}

// The keyring

async fn open() -> oo7::Result<Keyring> {
    let keyring = Keyring::host().await?;
    // The desktop asks the user if that is necessary.
    if keyring.is_locked().await? {
        keyring.unlock().await?;
    }
    Ok(keyring)
}

async fn items(keyring: &Keyring) -> oo7::Result<Vec<(String, Item)>> {
    let schema = HashMap::from([(XDG_SCHEMA_ATTRIBUTE, SCHEMA)]);
    let mut items = Vec::new();
    for item in keyring.search_items(&schema).await? {
        if let Some(id) = item.attributes().await?.remove("id") {
            items.push((id, item));
        }
    }
    Ok(items)
}

async fn find(id: &str) -> oo7::Result<Option<Item>> {
    let items = items(&open().await?).await?;
    Ok(items.into_iter().find(|(i, _)| i == id).map(|(_, i)| i))
}

async fn entries() -> oo7::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for (id, item) in items(&open().await?).await? {
        let name = item.label().await?;
        entries.push(Entry { id, name });
    }
    entries.sort_by_key(|e| (e.name.to_lowercase(), e.id.clone()));
    Ok(entries)
}

async fn create(name: String, password: String) -> oo7::Result<()> {
    let id = glib::uuid_string_random();
    let attributes = HashMap::from([
        (XDG_SCHEMA_ATTRIBUTE, SCHEMA),
        ("id", id.as_str()),
        ("description", "Tilix-rs Password"),
    ]);
    let keyring = open().await?;
    keyring
        .create_item(&name, &attributes, password.as_str(), false)
        .await
}

async fn change(id: String, name: String, password: String) -> oo7::Result<()> {
    if let Some(item) = find(&id).await? {
        item.set_label(&name).await?;
        item.set_secret(password.as_str()).await?;
    }
    Ok(())
}

async fn delete(id: String) -> oo7::Result<()> {
    match find(&id).await? {
        Some(item) => item.delete().await,
        None => Ok(()),
    }
}

async fn password(id: String) -> oo7::Result<Option<String>> {
    let Some(item) = find(&id).await? else {
        return Ok(None);
    };
    let secret = item.secret().await?;
    Ok(String::from_utf8(secret.as_bytes().to_vec()).ok())
}

// The dialog

struct Manager {
    window: glib::WeakRef<gtk::Window>,
    list: gtk::ListBox,
    status: gtk::Label,
    buttons: [gtk::Button; 3],
    entries: RefCell<Vec<Entry>>,
    /// The entries that the rows stand for.
    shown: RefCell<Vec<Entry>>,
    filter: RefCell<String>,
    loaded: Cell<bool>,
}

thread_local! {
    /// A trigger can ask again and again while the user is still choosing.
    static IS_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Lets the user select a password, and manage them. `selected` gets the text to
/// type.
pub fn show(parent: Option<&impl IsA<gtk::Window>>, selected: impl Fn(&str) + 'static) {
    if IS_OPEN.replace(true) {
        return;
    }
    let content = dialogs::content_box();
    let search = gtk::SearchEntry::new();
    content.append(&search);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let list = gtk::ListBox::new();
    list.set_activate_on_single_click(false);
    list.set_selection_mode(gtk::SelectionMode::Browse);
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&list)
        .has_frame(true)
        .hexpand(true)
        .vexpand(true)
        .min_content_width(300)
        .min_content_height(200)
        .build();
    line.append(&scrolled);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let buttons = ["New", "Edit", "Delete"].map(gtk::Button::with_label);
    for button in &buttons {
        column.append(button);
    }
    line.append(&column);
    content.append(&line);
    let status = gtk::Label::builder()
        .wrap(true)
        .xalign(0.0)
        .max_width_chars(40)
        .css_classes(["dim-label"])
        .build();
    content.append(&status);
    let enter = gtk::CheckButton::with_label("Include return character with password");
    let global = settings::global();
    global
        .bind("password-include-return", &enter, "active")
        .build();
    content.append(&enter);

    // Filled in later, since the manager has to know the dialog. It only does so
    // weakly, or neither would go away.
    let manager: Rc<RefCell<Option<Rc<Manager>>>> = Rc::default();
    let parent_window = parent.map(|p| p.clone().upcast::<gtk::Window>());
    let selected = Rc::new(selected);
    let accepted = glib::clone!(
        #[strong]
        manager,
        move || {
            let entry = manager.borrow().as_ref().and_then(|m| m.selected());
            let Some(entry) = entry else { return };
            let (parent, selected) = (parent_window.clone(), selected.clone());
            glib::spawn_future_local(async move {
                match password(entry.id).await {
                    Ok(Some(password)) => {
                        let global = settings::global();
                        let enter = global.boolean("password-include-return");
                        selected(&(password + if enter { "\r" } else { "" }));
                    }
                    Ok(None) => {
                        let detail = "It is no longer in the keyring, or not a text.";
                        dialogs::error(parent.as_ref(), "Could not read the password", detail);
                    }
                    Err(error) => {
                        let detail = error.to_string();
                        dialogs::error(parent.as_ref(), "Could not read the password", &detail);
                    }
                }
            });
        }
    );
    let window = dialogs::dialog(parent, "Insert Password", "Apply", &content, accepted);
    let this = Rc::new(Manager {
        window: window.downgrade(),
        list,
        status,
        buttons,
        entries: RefCell::default(),
        shown: RefCell::default(),
        filter: RefCell::default(),
        loaded: Cell::new(false),
    });
    manager.replace(Some(this.clone()));
    this.connect(&window, &search);
    window.connect_destroy(|_| IS_OPEN.set(false));
    window.present();
    search.grab_focus();
    this.run(async { Ok(()) });
}

impl Manager {
    fn connect(self: &Rc<Self>, window: &gtk::Window, search: &gtk::SearchEntry) {
        let filter = Rc::downgrade(self);
        let select = Rc::downgrade(self);
        dialogs::connect_search(
            search,
            window,
            move |text| {
                if let Some(manager) = filter.upgrade() {
                    manager.filter.replace(text.to_lowercase());
                    manager.show_entries();
                }
            },
            move |offset| {
                if let Some(manager) = select.upgrade() {
                    manager.select_relative(offset);
                }
            },
        );
        let weak = Rc::downgrade(self);
        self.list.connect_selected_rows_changed(move |_| {
            if let Some(manager) = weak.upgrade() {
                manager.update();
            }
        });
        let window = window.downgrade();
        self.list.connect_row_activated(move |_, _| {
            if let Some(accept) = window.upgrade().and_then(|w| w.default_widget()) {
                accept.activate();
            }
        });
        let run: [fn(&Rc<Self>); 3] = [Self::add, Self::edit, Self::delete];
        for (button, run) in self.buttons.iter().zip(run) {
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(manager) = weak.upgrade() {
                    run(&manager);
                }
            });
        }
        self.update();
    }

    fn selected(&self) -> Option<Entry> {
        let index = self.list.selected_row()?.index();
        self.shown.borrow().get(index as usize).cloned()
    }

    fn select_relative(&self, offset: i32) {
        let current = self.list.selected_row().map_or(-1, |row| row.index());
        if let Some(row) = self.list.row_at_index((current + offset).max(0)) {
            self.list.select_row(Some(&row));
        }
    }

    fn update(&self) {
        let selected = self.selected().is_some();
        let [new, edit, delete] = &self.buttons;
        new.set_sensitive(self.loaded.get());
        edit.set_sensitive(selected);
        delete.set_sensitive(selected);
        let window = self.window.upgrade();
        if let Some(accept) = window.and_then(|w| w.default_widget()) {
            accept.set_sensitive(selected);
        }
    }

    fn show_entries(&self) {
        let selected = self.selected();
        self.list.remove_all();
        let filter = self.filter.borrow();
        let entries = self.entries.borrow();
        let shown = entries
            .iter()
            .filter(|e| e.name.to_lowercase().contains(filter.as_str()));
        let shown: Vec<Entry> = shown.cloned().collect();
        for entry in &shown {
            let label = gtk::Label::builder()
                .label(&entry.name)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .margin_top(4)
                .margin_bottom(4)
                .margin_start(6)
                .margin_end(6)
                .build();
            self.list.append(&label);
        }
        let index = selected.and_then(|s| shown.iter().position(|e| e.id == s.id));
        self.shown.replace(shown);
        let row = self.list.row_at_index(index.unwrap_or(0) as i32);
        self.list.select_row(row.as_ref());
        self.update();
    }

    fn set_status(&self, text: &str) {
        self.status.set_text(text);
        self.status.set_visible(!text.is_empty());
    }

    /// Does something in the keyring and lists what is there afterwards.
    fn run(self: &Rc<Self>, work: impl Future<Output = oo7::Result<()>> + 'static) {
        let weak = Rc::downgrade(self);
        self.set_status(if self.loaded.get() {
            ""
        } else {
            "Opening the keyring…"
        });
        glib::spawn_future_local(async move {
            let result = match work.await {
                Ok(()) => entries().await,
                Err(error) => Err(error),
            };
            let Some(manager) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(entries) => {
                    manager.entries.replace(entries);
                    manager.loaded.set(true);
                    manager.set_status("");
                }
                Err(error) => {
                    glib::g_warning!("tilix-rs", "Keyring: {error}");
                    manager.set_status(&format!("The keyring did not work: {error}"));
                }
            }
            manager.show_entries();
        });
    }

    fn add(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        ask_password(
            self.window.upgrade().as_ref(),
            "Add Password",
            "",
            move |name, password| {
                if let Some(manager) = weak.upgrade() {
                    manager.run(create(name, password));
                }
            },
        );
    }

    fn edit(self: &Rc<Self>) {
        let Some(entry) = self.selected() else { return };
        let weak = Rc::downgrade(self);
        let name = entry.name.clone();
        ask_password(
            self.window.upgrade().as_ref(),
            "Edit Password",
            &name,
            move |name, password| {
                if let Some(manager) = weak.upgrade() {
                    manager.run(change(entry.id.clone(), name, password));
                }
            },
        );
    }

    /// Asks first, unlike Tilix, since there is no way back.
    fn delete(self: &Rc<Self>) {
        let Some(entry) = self.selected() else { return };
        let alert = gtk::AlertDialog::builder()
            .modal(true)
            .message(format!("Delete the password “{}”?", entry.name))
            .buttons(["Cancel", "Delete"])
            .cancel_button(0)
            .default_button(1)
            .build();
        let weak = Rc::downgrade(self);
        alert.choose(
            self.window.upgrade().as_ref(),
            gio::Cancellable::NONE,
            move |answer| {
                if answer == Ok(1)
                    && let Some(manager) = weak.upgrade()
                {
                    manager.run(delete(entry.id.clone()));
                }
            },
        );
    }
}

fn ask_password(
    parent: Option<&gtk::Window>,
    title: &str,
    name: &str,
    accepted: impl Fn(String, String) + 'static,
) {
    let grid = gtk::Grid::builder()
        .column_spacing(12)
        .row_spacing(6)
        .build();
    let name = gtk::Entry::builder()
        .text(name)
        .width_chars(40)
        .activates_default(true)
        .build();
    let hidden = || {
        gtk::PasswordEntry::builder()
            .show_peek_icon(true)
            .activates_default(true)
            .build()
    };
    let (password, repeated) = (hidden(), hidden());
    let rows = [
        ("Name", name.upcast_ref::<gtk::Widget>()),
        ("Password", password.upcast_ref()),
        ("Confirm Password", repeated.upcast_ref()),
    ];
    for (row, (title, widget)) in rows.into_iter().enumerate() {
        let label = gtk::Label::builder().label(title).xalign(1.0).build();
        grid.attach(&label, 0, row as i32, 1, 1);
        grid.attach(widget, 1, row as i32, 1, 1);
    }
    let mismatch = gtk::Label::new(Some("Password does not match confirmation"));
    mismatch.add_css_class("dim-label");
    grid.attach(&mismatch, 1, 3, 1, 1);
    let content = dialogs::content_box();
    content.append(&grid);
    let window = dialogs::dialog(
        parent,
        title,
        "OK",
        &content,
        glib::clone!(
            #[strong]
            name,
            #[strong]
            password,
            move || accepted(name.text().into(), password.text().into())
        ),
    );
    let accept = window.default_widget().expect("set by dialog()");
    let update = glib::clone!(
        #[weak]
        name,
        #[weak]
        password,
        #[weak]
        repeated,
        #[weak]
        accept,
        move || {
            let same = password.text() == repeated.text();
            // Keeps its room, so that the dialog does not change its size.
            mismatch.set_opacity(if same { 0.0 } else { 1.0 });
            let filled = !name.text().is_empty() && !password.text().is_empty();
            accept.set_sensitive(same && filled);
        }
    );
    update();
    name.connect_changed(glib::clone!(
        #[strong]
        update,
        move |_| update()
    ));
    password.connect_changed(glib::clone!(
        #[strong]
        update,
        move |_| update()
    ));
    repeated.connect_changed(move |_| update());
    window.present();
    name.grab_focus();
}
