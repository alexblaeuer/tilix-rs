/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The tree of bookmarks, for the preferences and the dialogs.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use gtk::gdk;
use gtk::prelude::*;

use super::{Bookmark, Place};
use crate::window::dialogs;

const INDENT: i32 = 20;

/// What the list has and allows.
#[derive(Clone, Copy, PartialEq)]
pub enum Show {
    /// Everything. Bookmarks can be dragged to other places.
    Editable,
    Everything,
    Folders,
}

struct Row {
    id: u64,
    widget: gtk::ListBoxRow,
    folder: bool,
}

pub struct BookmarkList {
    pub list: gtk::ListBox,
    show: Show,
    this: Weak<Self>,
    rows: RefCell<Vec<Row>>,
    expanded: RefCell<HashSet<u64>>,
    filter: RefCell<String>,
    /// While the rows are replaced, the selection means nothing.
    loading: Cell<bool>,
    selection_changed: RefCell<Option<Box<dyn Fn()>>>,
}

impl BookmarkList {
    pub fn new(show: Show) -> Rc<Self> {
        let list = gtk::ListBox::new();
        list.set_activate_on_single_click(false);
        let bookmarks = Rc::new_cyclic(|this| Self {
            list,
            show,
            this: this.clone(),
            rows: RefCell::default(),
            expanded: RefCell::default(),
            filter: RefCell::default(),
            loading: Cell::new(false),
            selection_changed: RefCell::default(),
        });
        let weak = Rc::downgrade(&bookmarks);
        bookmarks.list.connect_selected_rows_changed(move |_| {
            if let Some(bookmarks) = weak.upgrade() {
                bookmarks.selection_changed();
            }
        });
        if show == Show::Editable {
            // The free space below the rows stands for the end.
            let target = drop_target();
            target.connect_drop(|target, value, _, _| {
                let window = target.widget().and_then(|w| w.root()).and_downcast();
                drop_bookmark(window, value, Place::Into(None))
            });
            bookmarks.list.add_controller(target);
        }
        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(&bookmarks);
        keys.connect_key_pressed(move |_, key, _, _| {
            let expand = match key {
                gdk::Key::Right | gdk::Key::KP_Right => true,
                gdk::Key::Left | gdk::Key::KP_Left => false,
                _ => return glib::Propagation::Proceed,
            };
            if let Some(bookmarks) = weak.upgrade()
                && let Some(id) = bookmarks.selected_folder()
            {
                bookmarks.set_expanded(id, expand);
                bookmarks.focus_selected();
            }
            glib::Propagation::Stop
        });
        bookmarks.list.add_controller(keys);
        let weak = Rc::downgrade(&bookmarks);
        super::on_change(move || {
            let bookmarks = weak.upgrade();
            if let Some(bookmarks) = &bookmarks {
                bookmarks.load();
            }
            bookmarks.is_some()
        });
        bookmarks.load();
        bookmarks
    }

    /// Puts the list in a frame that scrolls.
    pub fn scrolled(&self) -> gtk::ScrolledWindow {
        gtk::ScrolledWindow::builder()
            .child(&self.list)
            .has_frame(true)
            .hexpand(true)
            .vexpand(true)
            .min_content_height(220)
            .build()
    }

    pub fn on_selection(&self, run: impl Fn() + 'static) {
        self.selection_changed.replace(Some(Box::new(run)));
    }

    fn selection_changed(&self) {
        if !self.loading.get()
            && let Some(run) = self.selection_changed.borrow().as_ref()
        {
            run();
        }
    }

    pub fn selected(&self) -> Option<Bookmark> {
        super::get(self.selected_id()?)
    }

    fn selected_id(&self) -> Option<u64> {
        let selected = self.list.selected_row()?;
        let rows = self.rows.borrow();
        rows.iter().find(|r| r.widget == selected).map(|r| r.id)
    }

    fn selected_folder(&self) -> Option<u64> {
        let id = self.selected_id()?;
        let rows = self.rows.borrow();
        rows.iter().find(|r| r.id == id && r.folder).map(|r| r.id)
    }

    /// Where a new bookmark goes: into the selected folder, or beside the selected
    /// bookmark.
    pub fn place_for_new(&self) -> Place {
        match (self.selected_folder(), self.selected_id()) {
            (Some(folder), _) => Place::Into(Some(folder)),
            (None, Some(id)) => Place::After(id),
            (None, None) => Place::Into(None),
        }
    }

    pub fn select(&self, id: u64) {
        let rows = self.rows.borrow();
        let row = rows.iter().find(|r| r.id == id).map(|r| r.widget.clone());
        // Selecting calls back.
        drop(rows);
        if let Some(row) = row {
            self.list.select_row(Some(&row));
        }
    }

    /// Selects the row after or before the selected one.
    pub fn select_relative(&self, offset: i32) {
        let current = self.list.selected_row().map_or(-1, |row| row.index());
        if let Some(row) = self.list.row_at_index((current + offset).max(0)) {
            self.list.select_row(Some(&row));
            self.scroll_to(&row);
        }
    }

    /// Scrolls without moving the keyboard to the row.
    fn scroll_to(&self, row: &gtk::ListBoxRow) {
        let Some(adjustment) = self.list.adjustment() else {
            return;
        };
        if let Some(bounds) = row.compute_bounds(&self.list) {
            let top = f64::from(bounds.y());
            adjustment.clamp_page(top, top + f64::from(bounds.height()));
        }
    }

    fn focus_selected(&self) {
        if let Some(row) = self.list.selected_row() {
            row.grab_focus();
        }
    }

    pub fn set_expanded(&self, id: u64, expand: bool) {
        let changed = if expand {
            self.expanded.borrow_mut().insert(id)
        } else {
            self.expanded.borrow_mut().remove(&id)
        };
        if changed {
            self.load();
        }
    }

    pub fn toggle(&self, id: u64) {
        let expanded = self.expanded.borrow().contains(&id);
        self.set_expanded(id, !expanded);
    }

    /// Shows only what has this text in its name, with the folders around it.
    pub fn set_filter(&self, text: &str) {
        self.filter.replace(text.to_lowercase());
        self.load();
        if text.is_empty() {
            return;
        }
        let rows = self.rows.borrow();
        let first = rows
            .iter()
            .find(|r| !r.folder || self.show == Show::Folders);
        let first = first.map(|r| r.widget.clone());
        drop(rows);
        self.list.select_row(first.as_ref());
    }

    fn load(&self) {
        let selected = self.selected_id();
        self.loading.set(true);
        self.list.remove_all();
        self.rows.borrow_mut().clear();
        super::with(|all| self.add_rows(all, 0));
        if let Some(id) = selected {
            self.select(id);
        }
        self.loading.set(false);
        self.selection_changed();
    }

    fn add_rows(&self, bookmarks: &[Bookmark], depth: i32) {
        let filter = self.filter.borrow().clone();
        for bookmark in bookmarks {
            let children = bookmark.children();
            if (self.show == Show::Folders && children.is_none()) || !matches(bookmark, &filter) {
                continue;
            }
            let expanded = !filter.is_empty() || self.expanded.borrow().contains(&bookmark.id);
            self.add_row(bookmark, depth, expanded);
            if let Some(children) = children.filter(|_| expanded) {
                self.add_rows(children, depth + 1);
            }
        }
    }

    fn add_row(&self, bookmark: &Bookmark, depth: i32, expanded: bool) {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.set_margin_start(6 + depth * INDENT);
        content.set_margin_end(6);
        content.set_margin_top(4);
        content.set_margin_bottom(4);
        let id = bookmark.id;
        let children = bookmark.children().unwrap_or_default();
        let has_rows = children
            .iter()
            .any(|c| self.show != Show::Folders || c.children().is_some());
        let arrow = gtk::Image::from_icon_name(if expanded {
            "pan-down-symbolic"
        } else {
            "pan-end-symbolic"
        });
        // Keeps its room, so that the names line up.
        arrow.set_opacity(if has_rows { 1.0 } else { 0.0 });
        if has_rows {
            let click = gtk::GestureClick::new();
            let this = self.this.clone();
            click.connect_pressed(move |click, _, _, _| {
                click.set_state(gtk::EventSequenceState::Claimed);
                let this = this.clone();
                // Not from within the row, which this replaces.
                glib::idle_add_local_once(move || {
                    if let Some(bookmarks) = this.upgrade() {
                        bookmarks.toggle(id);
                    }
                });
            });
            arrow.add_controller(click);
        }
        content.append(&arrow);
        content.append(&gtk::Image::from_icon_name(bookmark.icon()));
        let name = gtk::Label::builder()
            .label(&bookmark.name)
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        content.append(&name);
        let widget = gtk::ListBoxRow::builder().child(&content).build();
        widget.update_property(&[gtk::accessible::Property::Label(&bookmark.name)]);
        if self.show == Show::Editable {
            let row_height = |widget: &gtk::ListBoxRow| f64::from(widget.height());
            let source = gtk::DragSource::builder()
                .actions(gdk::DragAction::MOVE)
                .content(&gdk::ContentProvider::for_value(
                    &DraggedBookmark(id).to_value(),
                ))
                .build();
            widget.add_controller(source);
            let target =
                gtk::DropTarget::new(DraggedBookmark::static_type(), gdk::DragAction::MOVE);
            let folder = bookmark.children().is_some();
            let place = move |widget: &gtk::ListBoxRow, y: f64| {
                let part = y / row_height(widget).max(1.0);
                match folder {
                    true if (0.25..0.75).contains(&part) => Place::Into(Some(id)),
                    _ if part < 0.5 => Place::Before(id),
                    _ => Place::After(id),
                }
            };
            target.connect_motion(glib::clone!(
                #[weak]
                widget,
                #[upgrade_or]
                gdk::DragAction::empty(),
                move |_, _, y| {
                    mark(&widget, Some(place(&widget, y)));
                    gdk::DragAction::MOVE
                }
            ));
            target.connect_leave(glib::clone!(
                #[weak]
                widget,
                move |_| mark(&widget, None)
            ));
            target.connect_drop(glib::clone!(
                #[weak]
                widget,
                #[upgrade_or]
                false,
                move |_, value, _, y| {
                    let place = place(&widget, y);
                    mark(&widget, None);
                    drop_bookmark(widget.root().and_downcast(), value, place)
                }
            ));
            widget.add_controller(target);
        }
        self.list.append(&widget);
        self.rows.borrow_mut().push(Row {
            id,
            widget,
            folder: bookmark.children().is_some(),
        });
    }
}

/// Only our own rows accept this.
#[derive(Clone, Copy, Debug, glib::Boxed)]
#[boxed_type(name = "TilixDraggedBookmark")]
struct DraggedBookmark(u64);

fn drop_target() -> gtk::DropTarget {
    gtk::DropTarget::new(DraggedBookmark::static_type(), gdk::DragAction::MOVE)
}

fn drop_bookmark(window: Option<gtk::Window>, value: &glib::Value, place: Place) -> bool {
    let Ok(DraggedBookmark(dragged)) = value.get() else {
        return false;
    };
    // The drop has to end first, since the rows are replaced.
    glib::idle_add_local_once(move || {
        let moved = super::move_to(dragged, place).map(|_| ());
        report(window.as_ref(), moved);
    });
    true
}

/// Shows where a dragged bookmark would go.
fn mark(row: &gtk::ListBoxRow, place: Option<Place>) {
    for (class, on) in [
        ("tilix-drop-before", matches!(place, Some(Place::Before(_)))),
        ("tilix-drop-into", matches!(place, Some(Place::Into(_)))),
        ("tilix-drop-after", matches!(place, Some(Place::After(_)))),
    ] {
        if on {
            row.add_css_class(class);
        } else {
            row.remove_css_class(class);
        }
    }
}

/// `filter` is in lower case.
fn matches(bookmark: &Bookmark, filter: &str) -> bool {
    let children = bookmark.children().unwrap_or_default();
    bookmark.name.to_lowercase().contains(filter) || children.iter().any(|c| matches(c, filter))
}

pub fn report(window: Option<&gtk::Window>, result: Result<(), glib::Error>) {
    if let Err(error) = result {
        dialogs::error(window, "Could not save the bookmarks", error.message());
    }
}
