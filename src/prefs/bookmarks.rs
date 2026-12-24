/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The page with the bookmarks.

use std::rc::Rc;

use gtk::prelude::*;

use super::form::line;
use crate::bookmark::dialogs::{add, edit, icon_button};
use crate::bookmark::{self, BookmarkList, Show, report};

pub fn page() -> gtk::Box {
    let page = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_top(18)
        .margin_bottom(6)
        .margin_start(18)
        .margin_end(18)
        .build();
    let bookmarks = BookmarkList::new(Show::Editable);
    page.append(&bookmarks.scrolled());

    let add_button = icon_button("list-add-symbolic", "Add bookmark");
    let edit_button = icon_button("document-edit-symbolic", "Edit bookmark");
    let delete_button = icon_button("list-remove-symbolic", "Delete bookmark");
    let unselect_button = icon_button("edit-clear-symbolic", "Unselect bookmark");
    let import_button = gtk::Button::with_label("Import from Tilix");
    let buttons = line(&[
        add_button.upcast_ref(),
        edit_button.upcast_ref(),
        delete_button.upcast_ref(),
        unselect_button.upcast_ref(),
    ]);
    buttons.set_spacing(0);
    buttons.add_css_class("linked");
    page.append(&line(&[buttons.upcast_ref(), import_button.upcast_ref()]));

    // The buttons own the list, which only knows itself weakly.
    let list = bookmarks.clone();
    add_button.connect_clicked(move |button| {
        let weak = Rc::downgrade(&list);
        let folder = list.selected().filter(|b| b.children().is_some());
        add(
            window(button).as_ref(),
            None,
            Some(list.place_for_new()),
            move |id| {
                if let Some(list) = weak.upgrade() {
                    if let Some(folder) = &folder {
                        list.set_expanded(folder.id, true);
                    }
                    list.select(id);
                }
            },
        );
    });
    let list = bookmarks.clone();
    edit_button.connect_clicked(move |button| {
        if let Some(bookmark) = list.selected() {
            edit(window(button).as_ref(), &bookmark);
        }
    });
    let list = bookmarks.clone();
    delete_button.connect_clicked(move |button| {
        if let Some(bookmark) = list.selected() {
            delete(window(button), &bookmark);
        }
    });
    let list = bookmarks.list.clone();
    unselect_button.connect_clicked(move |_| list.unselect_all());
    import_button.connect_clicked(|button| {
        report(window(button).as_ref(), bookmark::import());
    });
    bookmarks.list.connect_row_activated(glib::clone!(
        #[weak]
        edit_button,
        move |_, _| edit_button.emit_clicked()
    ));

    let weak = Rc::downgrade(&bookmarks);
    let update = move || {
        let selected = weak
            .upgrade()
            .is_some_and(|b| b.list.selected_row().is_some());
        for button in [&edit_button, &delete_button, &unselect_button] {
            button.set_sensitive(selected);
        }
        import_button.set_visible(bookmark::can_import());
    };
    update();
    bookmarks.on_selection(update);
    page
}

fn window(button: &gtk::Button) -> Option<gtk::Window> {
    button.root().and_downcast()
}

/// Deletes a bookmark. Asks before that if it is a folder with something in it.
fn delete(window: Option<gtk::Window>, bookmark: &bookmark::Bookmark) {
    let id = bookmark.id;
    if bookmark.children().is_none_or(<[_]>::is_empty) {
        return report(window.as_ref(), bookmark::remove(id));
    }
    let alert = gtk::AlertDialog::builder()
        .modal(true)
        .message(format!("Delete the folder “{}”?", bookmark.name))
        .detail("The bookmarks in it are deleted too.")
        .buttons(["Cancel", "Delete"])
        .cancel_button(0)
        .default_button(1)
        .build();
    let parent = window.clone();
    alert.choose(parent.as_ref(), gio::Cancellable::NONE, move |answer| {
        if answer == Ok(1) {
            report(window.as_ref(), bookmark::remove(id));
        }
    });
}
