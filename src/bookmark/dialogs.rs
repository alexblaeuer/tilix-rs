/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Dialogs that select, add and edit bookmarks.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gio::prelude::*;
use gtk::prelude::*;

use super::list::report;
use super::{Bookmark, BookmarkList, Kind, Place, Protocol, Remote, Show};
use crate::settings;
use crate::window::dialogs;

/// Lets the user select a bookmark that is no folder, or a folder.
pub fn choose(
    parent: Option<&impl IsA<gtk::Window>>,
    folder: bool,
    accepted: impl Fn(Bookmark) + 'static,
) {
    let show = if folder {
        Show::Folders
    } else {
        Show::Everything
    };
    let bookmarks = BookmarkList::new(show);
    bookmarks
        .list
        .set_selection_mode(gtk::SelectionMode::Browse);
    let search = gtk::SearchEntry::new();
    let content = dialogs::content_box();
    content.append(&search);
    content.append(&bookmarks.scrolled());
    if !folder {
        let enter = gtk::CheckButton::with_label("Include return character with bookmark");
        let settings = settings::global();
        settings
            .bind("bookmark-include-return", &enter, "active")
            .build();
        content.append(&enter);
    }
    let title = if folder {
        "Select Folder"
    } else {
        "Select Bookmark"
    };
    let chosen = bookmarks.clone();
    let window = dialogs::dialog(parent, title, "OK", &content, move || {
        if let Some(bookmark) = chosen.selected() {
            accepted(bookmark);
        }
    });
    window.set_default_width(420);
    window.set_default_height(400);

    let accept = window.default_widget().expect("set by dialog()");
    let weak = Rc::downgrade(&bookmarks);
    let update = glib::clone!(
        #[weak]
        accept,
        move || {
            let selected = weak.upgrade().and_then(|b| b.selected());
            accept.set_sensitive(selected.is_some_and(|b| b.children().is_some() == folder));
        }
    );
    update();
    bookmarks.on_selection(update);
    let weak = Rc::downgrade(&bookmarks);
    bookmarks.list.connect_row_activated(glib::clone!(
        #[weak]
        accept,
        move |_, _| {
            if accept.is_sensitive() {
                accept.activate();
            } else if let Some(bookmarks) = weak.upgrade()
                && let Some(bookmark) = bookmarks.selected()
            {
                bookmarks.toggle(bookmark.id);
            }
        }
    ));
    let weak = Rc::downgrade(&bookmarks);
    dialogs::connect_search(
        &search,
        &window,
        glib::clone!(
            #[strong]
            weak,
            move |text| {
                if let Some(bookmarks) = weak.upgrade() {
                    bookmarks.set_filter(text);
                }
            }
        ),
        move |offset| {
            if let Some(bookmarks) = weak.upgrade() {
                bookmarks.select_relative(offset);
            }
        },
    );
    window.present();
    search.grab_focus();
}

/// Asks for a new bookmark. `suggested` fills in the form for its type. `place` is
/// where it goes; without one the user can select a folder.
pub fn add(
    parent: Option<&impl IsA<gtk::Window>>,
    suggested: Option<Kind>,
    place: Option<Place>,
    added: impl Fn(u64) + 'static,
) {
    let content = dialogs::content_box();
    let folder = Rc::new(Cell::new(None));
    if place.is_none() {
        content.append(&folder_picker(&folder));
    }
    let stack = gtk::Stack::new();
    let switcher = gtk::StackSwitcher::builder()
        .stack(&stack)
        .halign(gtk::Align::Center)
        .build();
    content.append(&switcher);
    content.append(&stack);
    let forms = [
        ("Folder", Kind::Folder(Vec::new())),
        ("Path", Kind::Path(home())),
        ("Remote", Kind::Remote(Remote::default())),
        ("Command", Kind::Command(String::new())),
    ];
    let mut start = 0;
    let mut index = 0;
    let forms = forms.map(|(title, empty)| {
        let same = |kind: &&Kind| std::mem::discriminant(*kind) == std::mem::discriminant(&empty);
        let suggestion = suggested.as_ref().filter(same);
        let form = Form::new("", suggestion.unwrap_or(&empty));
        // The name is the index of the form.
        stack.add_titled(&form.grid, Some(&index.to_string()), title);
        if suggestion.is_some() {
            start = index;
        }
        index += 1;
        form
    });
    stack.set_visible_child_name(&start.to_string());
    let forms: Rc<[Form]> = Rc::new(forms);
    let accepted = {
        let (forms, stack) = (forms.clone(), stack.clone());
        let parent = parent.map(|p| p.clone().upcast::<gtk::Window>());
        move || {
            let (name, kind) = forms[shown_form(&stack)].read();
            let bookmark = Bookmark::new(&name, kind);
            let id = bookmark.id;
            let place = place.unwrap_or(Place::Into(folder.get()));
            report(parent.as_ref(), super::add(place, bookmark));
            added(id);
        }
    };
    let window = dialogs::dialog(parent, "Add Bookmark", "OK", &content, accepted);
    let accept = window.default_widget().expect("set by dialog()");
    let weak = Rc::downgrade(&forms);
    let update = glib::clone!(
        #[weak]
        accept,
        #[weak]
        stack,
        move || {
            let valid = weak
                .upgrade()
                .is_some_and(|f| f[shown_form(&stack)].is_valid());
            accept.set_sensitive(valid);
        }
    );
    for form in forms.iter() {
        form.on_change(update.clone());
    }
    update();
    let weak = Rc::downgrade(&forms);
    stack.connect_visible_child_notify(move |stack| {
        update();
        if let Some(forms) = weak.upgrade() {
            forms[shown_form(stack)].name.grab_focus();
        }
    });
    window.set_default_width(600);
    window.present();
    forms[start].name.grab_focus();
}

fn shown_form(stack: &gtk::Stack) -> usize {
    let name = stack.visible_child_name();
    name.and_then(|n| n.parse().ok()).unwrap_or(0)
}

pub fn edit(parent: Option<&impl IsA<gtk::Window>>, bookmark: &Bookmark) {
    let form = Rc::new(Form::new(&bookmark.name, &bookmark.kind));
    let content = dialogs::content_box();
    content.append(&form.grid);
    let id = bookmark.id;
    let owner = parent.map(|p| p.clone().upcast::<gtk::Window>());
    let accepted = glib::clone!(
        #[strong]
        form,
        move || {
            let (name, kind) = form.read();
            report(owner.as_ref(), super::update(id, &name, kind));
        }
    );
    let window = dialogs::dialog(parent, "Edit Bookmark", "OK", &content, accepted);
    let accept = window.default_widget().expect("set by dialog()");
    let weak = Rc::downgrade(&form);
    let update = glib::clone!(
        #[weak]
        accept,
        move || accept.set_sensitive(weak.upgrade().is_some_and(|f| f.is_valid()))
    );
    update();
    form.on_change(update);
    window.set_default_width(600);
    window.present();
    form.name.grab_focus();
}

fn home() -> String {
    glib::home_dir().to_string_lossy().into_owned()
}

/// Shows the folder for the new bookmark, with buttons to change it.
fn folder_picker(folder: &Rc<Cell<Option<u64>>>) -> gtk::Box {
    let picker = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    picker.add_css_class("linked");
    let name = gtk::Entry::builder()
        .placeholder_text("Select Folder")
        .editable(false)
        .can_focus(false)
        .hexpand(true)
        .build();
    let choose_button = icon_button("folder-symbolic", "Select folder");
    choose_button.connect_clicked(glib::clone!(
        #[strong]
        folder,
        #[weak]
        name,
        move |button| {
            let parent = button.root().and_downcast::<gtk::Window>();
            let folder = folder.clone();
            choose(parent.as_ref(), true, move |bookmark| {
                folder.set(Some(bookmark.id));
                name.set_text(&bookmark.name);
            });
        }
    ));
    let clear = icon_button("edit-clear-symbolic", "Clear folder");
    clear.connect_clicked(glib::clone!(
        #[strong]
        folder,
        #[weak]
        name,
        move |_| {
            folder.set(None);
            name.set_text("");
        }
    ));
    picker.append(&name);
    picker.append(&choose_button);
    picker.append(&clear);
    picker
}

pub fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .build()
}

type Handler = Rc<RefCell<Option<Box<dyn Fn()>>>>;

/// The fields of one type of bookmark.
struct Form {
    grid: gtk::Grid,
    name: gtk::Entry,
    fields: Fields,
    changed: Handler,
}

enum Fields {
    Folder,
    Path(gtk::Entry),
    Command(gtk::Entry),
    Remote {
        protocol: gtk::DropDown,
        host: gtk::Entry,
        port: gtk::SpinButton,
        user: gtk::Entry,
        parameters: gtk::Entry,
        command: gtk::Entry,
    },
}

impl Form {
    fn new(name: &str, kind: &Kind) -> Self {
        let grid = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(6)
            .build();
        let row = Cell::new(0);
        let add = |title: &str, widget: &gtk::Widget| {
            let label = gtk::Label::builder().label(title).xalign(1.0).build();
            let index = row.replace(row.get() + 1);
            grid.attach(&label, 0, index, 1, 1);
            grid.attach(widget, 1, index, 1, 1);
        };
        let entry = |text: &str| {
            gtk::Entry::builder()
                .text(text)
                .activates_default(true)
                .hexpand(true)
                .build()
        };
        let name = entry(name);
        add("Name", name.upcast_ref());
        let fields = match kind {
            Kind::Folder(_) => Fields::Folder,
            Kind::Path(path) => {
                let path = entry(path);
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                line.add_css_class("linked");
                line.append(&path);
                line.append(&path_button(&path));
                add("Path", line.upcast_ref());
                Fields::Path(path)
            }
            Kind::Command(command) => {
                let command = entry(command);
                add("Command", command.upcast_ref());
                Fields::Command(command)
            }
            Kind::Remote(remote) => {
                let protocol = gtk::DropDown::from_strings(&Protocol::ALL.map(Protocol::name));
                let index = Protocol::ALL.iter().position(|p| *p == remote.protocol);
                protocol.set_selected(index.unwrap_or(0) as u32);
                add("Protocol", protocol.upcast_ref());
                let host = entry(&remote.host);
                let port = gtk::SpinButton::with_range(0.0, 65535.0, 1.0);
                port.set_value(remote.port.into());
                port.set_tooltip_text(Some("0 uses the default port"));
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                line.append(&host);
                line.append(&gtk::Label::new(Some(":")));
                line.append(&port);
                add("Host", line.upcast_ref());
                let user = entry(&remote.user);
                add("User", user.upcast_ref());
                let parameters = entry(&remote.parameters);
                add("Parameters", parameters.upcast_ref());
                let command = entry(&remote.command);
                add("Command", command.upcast_ref());
                // Only ssh can run one.
                protocol
                    .bind_property("selected", &command, "sensitive")
                    .transform_to(|_, selected: u32| {
                        Some(Protocol::ALL.get(selected as usize) == Some(&Protocol::Ssh))
                    })
                    .sync_create()
                    .build();
                Fields::Remote {
                    protocol,
                    host,
                    port,
                    user,
                    parameters,
                    command,
                }
            }
        };
        let changed = Handler::default();
        let form = Self {
            grid,
            name,
            fields,
            changed,
        };
        for entry in [Some(&form.name), form.needed()].into_iter().flatten() {
            let changed = form.changed.clone();
            entry.connect_changed(move |_| {
                if let Some(run) = changed.borrow().as_ref() {
                    run();
                }
            });
        }
        form
    }

    fn on_change(&self, run: impl Fn() + 'static) {
        self.changed.replace(Some(Box::new(run)));
    }

    /// The field that must have a text, besides the name.
    fn needed(&self) -> Option<&gtk::Entry> {
        match &self.fields {
            Fields::Folder => None,
            Fields::Path(entry) | Fields::Command(entry) => Some(entry),
            Fields::Remote { host, .. } => Some(host),
        }
    }

    fn is_valid(&self) -> bool {
        let filled = |entry: &gtk::Entry| !entry.text().trim().is_empty();
        filled(&self.name) && self.needed().is_none_or(filled)
    }

    fn read(&self) -> (String, Kind) {
        let text = |entry: &gtk::Entry| entry.text().to_string();
        let kind = match &self.fields {
            Fields::Folder => Kind::Folder(Vec::new()),
            Fields::Path(path) => Kind::Path(text(path)),
            Fields::Command(command) => Kind::Command(text(command)),
            Fields::Remote {
                protocol,
                host,
                port,
                user,
                parameters,
                command,
            } => {
                let protocol = Protocol::ALL.get(protocol.selected() as usize);
                // Enter does not leave the field, which would take over the number.
                port.update();
                Kind::Remote(Remote {
                    protocol: protocol.copied().unwrap_or_default(),
                    host: text(host).trim().to_owned(),
                    port: port.value_as_int() as u16,
                    user: text(user).trim().to_owned(),
                    parameters: text(parameters),
                    command: text(command),
                })
            }
        };
        (text(&self.name), kind)
    }
}

fn path_button(path: &gtk::Entry) -> gtk::Button {
    let button = icon_button("folder-open-symbolic", "Select Path");
    button.connect_clicked(glib::clone!(
        #[weak]
        path,
        move |button| {
            let dialog = gtk::FileDialog::builder().title("Select Path").build();
            let current = path.text();
            if !current.is_empty() {
                dialog.set_initial_folder(Some(&gio::File::for_path(&current)));
            }
            let window = button.root().and_downcast::<gtk::Window>();
            dialog.select_folder(window.as_ref(), gio::Cancellable::NONE, move |folder| {
                // An error means that nothing was selected.
                if let Some(folder) = folder.ok().and_then(|f| f.path()) {
                    path.set_text(&folder.to_string_lossy());
                }
            });
        }
    ));
    button
}
