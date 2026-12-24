/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! A session: a group of terminals that share one page of the window.
//!
//! All panes are direct children and are placed according to the layout tree.
//! Splitting or maximizing never moves a terminal to another parent.

mod file;
mod layout;

use std::cell::{Cell, OnceCell, RefCell};
use std::path::{Path, PathBuf};

use gio::prelude::*;
use gtk::Orientation;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

pub use file::{SessionRecord, TerminalRecord};
use layout::{Arrangement, Node};
pub use layout::{Rect, Side};

use crate::terminal::TerminalPane;
use crate::window::Window;
use crate::window::dialogs::{self, ProcessTree};
use crate::{app, background, profile, settings, title};

const RESIZE_STEP: i32 = 10;
/// Space between panes.
const NARROW_GAP: i32 = 1;
const WIDE_GAP: i32 = 5;
/// How far the area that reacts to the mouse extends over the panes.
const HANDLE_REACH: i32 = 4;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Session {
        pub tree: RefCell<Option<Node<TerminalPane>>>,
        /// In order of creation, which gives them their numbers.
        pub panes: RefCell<Vec<TerminalPane>>,
        /// The most recently focused pane is last.
        pub recent: RefCell<Vec<TerminalPane>>,
        pub maximized: RefCell<Option<TerminalPane>>,
        /// One for each split, in the order the layout reports them.
        pub handles: RefCell<Vec<gtk::Box>>,
        pub uuid: OnceCell<String>,
        /// None follows the default from the settings.
        pub name: RefCell<Option<String>>,
        pub synchronized_input: Cell<bool>,
        pub extra: RefCell<serde_json::Map<String, serde_json::Value>>,
        pub filename: RefCell<Option<PathBuf>>,
        pub global: OnceCell<gio::Settings>,
        /// What the session looked like when it was last visible.
        pub thumbnail: RefCell<Option<gtk::gdk::Paintable>>,
        pub messages: RefCell<Vec<String>>,
        pub has_new_output: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Session {
        const NAME: &'static str = "TilixSession";
        type Type = super::Session;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Session {
        fn dispose(&self) {
            self.maximized.take();
            self.recent.take();
            self.tree.take();
            self.panes.take();
            self.handles.take();
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Session {
        fn measure(&self, orientation: Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let gap = self.obj().gap();
            let tree = self.tree.borrow();
            let Some(tree) = tree.as_ref() else {
                return (0, 0, -1, -1);
            };
            let minimum = tree.measure(orientation, gap, &|p| p.measure(orientation, -1).0);
            let natural = tree.measure(orientation, gap, &|p| p.measure(orientation, -1).1);
            (minimum, natural, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let session = self.obj();
            let maximized = self.maximized.borrow().clone();
            if let Some(pane) = maximized {
                pane.size_allocate(&gtk::Allocation::new(0, 0, width, height), -1);
                return;
            }
            let Some(arrangement) = session.arrange(width, height) else {
                return;
            };
            for (pane, r) in &arrangement.panes {
                pane.size_allocate(&gtk::Allocation::new(r.x, r.y, r.width, r.height), -1);
            }
            let handles = self.handles.borrow().clone();
            for (widget, handle) in handles.iter().zip(&arrangement.handles) {
                let r = handle.rect;
                let (dx, dy) = match handle.orientation {
                    Orientation::Horizontal => (HANDLE_REACH, 0),
                    _ => (0, HANDLE_REACH),
                };
                let area =
                    gtk::Allocation::new(r.x - dx, r.y - dy, r.width + 2 * dx, r.height + 2 * dy);
                widget.size_allocate(&area, -1);
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let session = self.obj();
            background::draw(
                snapshot,
                session.global(),
                session.width(),
                session.height(),
            );
            self.parent_snapshot(snapshot);
        }

        fn grab_focus(&self) -> bool {
            let pane = self.obj().active_pane();
            pane.is_some_and(|pane| pane.grab_focus())
        }
    }
}

glib::wrapper! {
    pub struct Session(ObjectSubclass<imp::Session>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Session {
    fn empty(uuid: Option<String>, name: Option<String>) -> Self {
        let session: Self = glib::Object::new();
        let imp = session.imp();
        let _ = imp
            .uuid
            .set(uuid.unwrap_or_else(|| glib::uuid_string_random().into()));
        imp.name.replace(name);
        session.add_css_class("tilix-session");
        let global = settings::global();
        for key in ["enable-wide-handle", "session-name"] {
            global.connect_changed(
                Some(key),
                glib::clone!(
                    #[weak]
                    session,
                    move |_, _| {
                        session.rebuild_handles();
                        session.title_changed();
                    }
                ),
            );
        }
        for key in background::KEYS {
            global.connect_changed(
                Some(key),
                glib::clone!(
                    #[weak]
                    session,
                    move |_, _| session.queue_draw()
                ),
            );
        }
        let _ = imp.global.set(global);
        session
    }

    /// A session with one terminal. `name` is None for the default name.
    pub fn new(name: Option<String>, terminal: &TerminalRecord) -> Self {
        Self::with_pane(name, &TerminalPane::new(terminal))
    }

    fn with_pane(name: Option<String>, pane: &TerminalPane) -> Self {
        let session = Self::empty(None, name);
        session.imp().tree.replace(Some(Node::Leaf(pane.clone())));
        session.adopt(pane);
        session.panes_changed();
        session
    }

    /// Opens a session file's content. UUIDs that are in use are replaced, since
    /// the same file can be open twice.
    pub fn from_record(record: SessionRecord, filename: &Path) -> Self {
        let uuid = record.uuid.filter(|uuid| app::find_session(uuid).is_none());
        let default_name = settings::global().string("session-name");
        let name = Some(record.name).filter(|n| !n.is_empty() && default_name != n.as_str());
        let session = Self::empty(uuid, name);
        let imp = session.imp();
        imp.synchronized_input.set(record.synchronized_input);
        imp.extra.replace(record.extra);
        imp.filename.replace(Some(filename.to_owned()));

        let mut maximized = None;
        let mut used = Vec::new();
        let tree: Result<_, std::convert::Infallible> = record.root.try_map(&mut |terminal| {
            let mut terminal = terminal.clone();
            if !profile::exists(&terminal.profile) {
                terminal.profile = profile::default_uuid();
            }
            terminal.uuid = terminal
                .uuid
                .filter(|uuid| app::find_pane(uuid).is_none() && !used.contains(uuid));
            used.extend(terminal.uuid.clone());
            let pane = TerminalPane::new(&terminal);
            if terminal.maximized {
                maximized = Some(pane.clone());
            }
            Ok(pane)
        });
        let Ok(tree) = tree;
        let panes = tree.leaves();
        imp.tree.replace(Some(tree));
        for pane in &panes {
            session.adopt(pane);
        }
        // Start in the first terminal, not in the one created last.
        if let Some(first) = panes.first() {
            session.mark_recent(first);
        }
        session.panes_changed();
        if let Some(pane) = maximized {
            session.toggle_maximized(&pane);
        }
        session
    }

    pub fn record(&self) -> Option<SessionRecord> {
        let imp = self.imp();
        let maximized = imp.maximized.borrow().clone();
        let tree = imp.tree.borrow().clone()?;
        let root: Result<_, std::convert::Infallible> = tree.try_map(&mut |pane| {
            Ok(TerminalRecord {
                maximized: maximized.as_ref() == Some(pane),
                ..pane.record()
            })
        });
        let Ok(root) = root;
        Some(SessionRecord {
            name: self.name_template(),
            uuid: Some(self.uuid().to_owned()),
            synchronized_input: imp.synchronized_input.get(),
            size: Some((self.width(), self.height())),
            root,
            extra: imp.extra.borrow().clone(),
        })
    }

    fn global(&self) -> &gio::Settings {
        self.imp().global.get().expect("set in empty()")
    }

    pub fn uuid(&self) -> &str {
        self.imp().uuid.get().expect("set in empty()")
    }

    pub fn window(&self) -> Option<Window> {
        self.root().and_downcast()
    }

    pub fn filename(&self) -> Option<PathBuf> {
        self.imp().filename.borrow().clone()
    }

    pub fn set_filename(&self, filename: PathBuf) {
        self.imp().filename.replace(Some(filename));
    }

    pub fn panes(&self) -> Vec<TerminalPane> {
        self.imp().panes.borrow().clone()
    }

    pub fn active_pane(&self) -> Option<TerminalPane> {
        self.imp().recent.borrow().last().cloned()
    }

    /// Whether typing in one terminal goes to all of them.
    pub fn is_synchronized(&self) -> bool {
        self.imp().synchronized_input.get()
    }

    pub fn set_synchronized(&self, synchronized: bool) {
        self.imp().synchronized_input.set(synchronized);
        for pane in self.panes() {
            pane.synchronization_changed();
        }
        self.title_changed();
    }

    pub fn is_maximized(&self) -> bool {
        self.imp().maximized.borrow().is_some()
    }

    // Names

    /// The name before variables are replaced.
    pub fn name_template(&self) -> String {
        let name = self.imp().name.borrow().clone();
        name.unwrap_or_else(|| self.global().string("session-name").into())
    }

    pub fn rename(&self, name: &str) {
        if !name.is_empty() {
            self.imp().name.replace(Some(name.to_owned()));
            self.title_changed();
        }
    }

    pub fn display_name(&self) -> String {
        title::expand(&self.name_template(), |name| self.variable(name))
    }

    /// Value of a title variable about this session or its active terminal.
    pub fn variable(&self, name: &str) -> Option<String> {
        let pane = self.active_pane();
        match name {
            "terminalCount" => Some(self.panes().len().to_string()),
            "terminalNumber" => Some(pane.map_or_else(String::new, |p| p.number().to_string())),
            "activeTerminalTitle" => Some(pane.map_or_else(String::new, |p| p.title().into())),
            _ => pane?.variable(name),
        }
    }

    pub fn title_changed(&self) {
        if let Some(window) = self.window() {
            window.queue_update();
        }
    }

    /// Marks the session if there is output while another one is shown.
    pub fn output_changed(&self) {
        if !self.is_mapped() && self.window().is_some() && !self.imp().has_new_output.replace(true)
        {
            self.title_changed();
        }
    }

    pub fn has_new_output(&self) -> bool {
        self.imp().has_new_output.get()
    }

    /// Notifications that came while another session was shown.
    pub fn messages(&self) -> Vec<String> {
        self.imp().messages.borrow().clone()
    }

    pub fn add_message(&self, text: &str) {
        self.imp().messages.borrow_mut().push(text.to_owned());
        self.title_changed();
    }

    /// Called when the session becomes the visible one.
    pub fn shown(&self) {
        self.imp().has_new_output.set(false);
        self.imp().messages.take();
    }

    pub fn thumbnail(&self) -> Option<gtk::gdk::Paintable> {
        self.imp().thumbnail.borrow().clone()
    }

    pub fn set_thumbnail(&self, picture: Option<gtk::gdk::Paintable>) {
        if picture.is_some() {
            self.imp().thumbnail.replace(picture);
        }
    }

    // Layout

    fn gap(&self) -> i32 {
        if self.global().boolean("enable-wide-handle") {
            WIDE_GAP
        } else {
            NARROW_GAP
        }
    }

    fn arrange(&self, width: i32, height: i32) -> Option<Arrangement<TerminalPane>> {
        let area = Rect {
            x: 0,
            y: 0,
            width,
            height,
        };
        let minimum = |pane: &TerminalPane, along| pane.measure(along, -1).0;
        let tree = self.imp().tree.borrow();
        Some(tree.as_ref()?.arrange(area, self.gap(), &minimum))
    }

    fn current_arrangement(&self) -> Option<Arrangement<TerminalPane>> {
        self.arrange(self.width(), self.height())
    }

    /// Takes a pane that is already in the tree as a child.
    fn adopt(&self, pane: &TerminalPane) {
        pane.set_parent(self);
        self.imp().panes.borrow_mut().push(pane.clone());
        pane.synchronization_changed();
        self.mark_recent(pane);
    }

    /// Removes a pane without closing it. The caller deals with an empty session.
    fn release(&self, pane: &TerminalPane) {
        let imp = self.imp();
        if imp.maximized.borrow().as_ref() == Some(pane) {
            self.toggle_maximized(pane);
        }
        let tree = imp.tree.take().and_then(|tree| tree.without(pane));
        imp.tree.replace(tree);
        imp.panes.borrow_mut().retain(|p| p != pane);
        imp.recent.borrow_mut().retain(|p| p != pane);
        pane.unparent();
        self.panes_changed();
    }

    fn mark_recent(&self, pane: &TerminalPane) {
        let mut recent = self.imp().recent.borrow_mut();
        recent.retain(|p| p != pane);
        recent.push(pane.clone());
    }

    fn panes_changed(&self) {
        let panes = self.panes();
        for (index, pane) in panes.iter().enumerate() {
            pane.set_position(index + 1, panes.len() == 1);
        }
        self.rebuild_handles();
        self.title_changed();
    }

    fn rebuild_handles(&self) {
        let old = self.imp().handles.take();
        old.iter().for_each(|handle| handle.unparent());
        // Only the number and direction of handles matter here, not the size.
        let handles = self.arrange(0, 0).map(|a| a.handles).unwrap_or_default();
        let handles = handles
            .into_iter()
            .map(|handle| self.new_handle(handle.path, handle.orientation))
            .collect();
        self.imp().handles.replace(handles);
        self.update_visibility();
    }

    fn new_handle(&self, path: layout::Path, orientation: Orientation) -> gtk::Box {
        let (across, cursor) = match orientation {
            Orientation::Horizontal => (Orientation::Vertical, "col-resize"),
            _ => (Orientation::Horizontal, "row-resize"),
        };
        let line = gtk::Separator::new(across);
        line.add_css_class("tilix-handle");
        // The line fills the gap; the rest of the handle is transparent.
        if orientation == Orientation::Horizontal {
            line.set_size_request(self.gap(), -1);
            line.set_halign(gtk::Align::Center);
        } else {
            line.set_size_request(-1, self.gap());
            line.set_valign(gtk::Align::Center);
        }
        // Along the split to its full length, across it to find the centre.
        line.set_hexpand(true);
        line.set_vexpand(true);
        let handle = gtk::Box::new(across, 0);
        handle.append(&line);
        handle.set_cursor_from_name(Some(cursor));
        handle.set_parent(self);

        let click = gtk::GestureClick::new();
        click.connect_pressed(glib::clone!(
            #[weak(rename_to = session)]
            self,
            #[strong]
            path,
            move |_, presses, _, _| {
                if presses == 2 {
                    session.change_tree(|tree| tree.even_out(&path));
                }
            }
        ));
        handle.add_controller(click);

        let drag = gtk::GestureDrag::new();
        drag.connect_drag_update(glib::clone!(
            #[weak(rename_to = session)]
            self,
            move |drag, dx, dy| {
                let (Some((x, y)), Some(widget)) = (drag.start_point(), drag.widget()) else {
                    return;
                };
                // The handle follows the pointer, so its own coordinates move too.
                let pointer = gtk::graphene::Point::new((x + dx) as f32, (y + dy) as f32);
                if let Some(pointer) = widget.compute_point(&session, &pointer) {
                    session.move_handle(&path, pointer.x() as i32, pointer.y() as i32);
                }
            }
        ));
        handle.add_controller(drag);
        handle
    }

    fn change_tree(&self, change: impl FnOnce(&mut Node<TerminalPane>)) {
        if let Some(tree) = self.imp().tree.borrow_mut().as_mut() {
            change(tree);
        }
        self.queue_allocate();
    }

    /// Puts the handle of a split under the pointer.
    fn move_handle(&self, path: &[bool], x: i32, y: i32) {
        let arrangement = self.current_arrangement();
        let handle = arrangement.and_then(|a| a.handles.into_iter().find(|h| h.path == path));
        let Some(handle) = handle else { return };
        let first = match handle.orientation {
            Orientation::Horizontal => x - handle.area.x,
            _ => y - handle.area.y,
        };
        self.set_first_size(&handle, first);
    }

    fn set_first_size(&self, handle: &layout::Handle, first: i32) {
        let size = handle.area.size(handle.orientation).max(1);
        self.change_tree(|tree| {
            if let Some(split) = tree.split_at(&handle.path) {
                split.set_ratio(f64::from(first) / f64::from(size));
            }
        });
    }

    /// Moves the nearest handle around the active pane by a step. As in Tilix,
    /// the direction is that of the handle, whichever side of it the pane is on.
    pub fn resize_active(&self, direction: Side) {
        let Some(pane) = self.active_pane().filter(|_| !self.is_maximized()) else {
            return;
        };
        let path = self
            .imp()
            .tree
            .borrow_mut()
            .as_mut()
            .and_then(|tree| tree.enclosing_split(&pane, direction.orientation()));
        let arrangement = self.current_arrangement();
        let handle = arrangement.and_then(|a| {
            let path = path?;
            a.handles.into_iter().find(|h| h.path == path)
        });
        let Some(handle) = handle else { return };
        let first = match handle.orientation {
            Orientation::Horizontal => handle.rect.x - handle.area.x,
            _ => handle.rect.y - handle.area.y,
        };
        let step = if direction.is_before() {
            -RESIZE_STEP
        } else {
            RESIZE_STEP
        };
        self.set_first_size(&handle, first + step);
    }

    fn update_visibility(&self) {
        let maximized = self.imp().maximized.borrow().clone();
        for pane in self.panes() {
            pane.set_child_visible(maximized.as_ref().is_none_or(|m| *m == pane));
        }
        for handle in self.imp().handles.borrow().iter() {
            handle.set_child_visible(maximized.is_none());
        }
        self.queue_resize();
    }

    pub fn toggle_maximized(&self, pane: &TerminalPane) {
        let imp = self.imp();
        let previous = imp.maximized.take();
        if let Some(previous) = &previous {
            previous.set_maximized(false);
        }
        if previous.as_ref() != Some(pane) && self.panes().len() > 1 {
            pane.set_maximized(true);
            imp.maximized.replace(Some(pane.clone()));
        }
        self.update_visibility();
        pane.grab_focus();
        if let Some(window) = self.window() {
            window.queue_update();
        }
    }

    // Focus

    pub fn pane_focused(&self, pane: &TerminalPane) {
        self.mark_recent(pane);
        for other in self.panes() {
            other.set_focused_style(other == *pane);
        }
        if let Some(window) = self.window() {
            window.pane_focused(pane);
        }
    }

    pub fn focus_pane(&self, pane: &TerminalPane) {
        let other_maximized = self
            .imp()
            .maximized
            .borrow()
            .as_ref()
            .is_some_and(|m| m != pane);
        if other_maximized {
            // Maximizes this one instead.
            self.toggle_maximized(pane);
        }
        pane.grab_focus();
    }

    pub fn focus_number(&self, number: usize) {
        if let Some(pane) = self.panes().get(number.wrapping_sub(1)) {
            self.focus_pane(pane);
        }
    }

    /// Moves the focus by a number of terminals in creation order, wrapping.
    pub fn focus_relative(&self, offset: isize) {
        let panes = self.panes();
        let current = self.active_pane().map_or(0, |p| p.number() - 1);
        let next = (current as isize + offset).rem_euclid(panes.len().max(1) as isize);
        if let Some(pane) = panes.get(next as usize) {
            self.focus_pane(pane);
        }
    }

    pub fn focus_direction(&self, direction: Side) {
        let next = self.active_pane().and_then(|current| {
            let arrangement = self.current_arrangement()?;
            layout::neighbor(&arrangement.panes, &current, direction)
        });
        if let Some(pane) = next {
            self.focus_pane(&pane);
        }
    }

    // Adding, moving and closing panes

    /// Splits the active pane. The new one starts in the same place.
    pub fn split(&self, side: Side) {
        let Some(active) = self.active_pane().filter(|_| !self.is_maximized()) else {
            return;
        };
        let pane = TerminalPane::new(&TerminalRecord {
            profile: active.profile_uuid(),
            directory: active.local_directory().to_string_lossy().into_owned(),
            ..TerminalRecord::default()
        });
        self.insert_pane(&pane, &active, side);
    }

    /// Adds a given terminal next to the active one, for another launch of the
    /// app. A maximized one makes room, so that the launch is not lost.
    pub fn split_with(&self, terminal: &TerminalRecord, side: Side) {
        let maximized = self.imp().maximized.borrow().clone();
        if let Some(maximized) = maximized {
            self.toggle_maximized(&maximized);
        }
        if let Some(active) = self.active_pane() {
            self.insert_pane(&TerminalPane::new(terminal), &active, side);
        }
    }

    pub fn split_auto(&self) {
        if let Some(active) = self.active_pane() {
            let wide = active.width() > active.height();
            self.split(if wide { Side::Right } else { Side::Down });
        }
    }

    fn insert_pane(&self, pane: &TerminalPane, at: &TerminalPane, side: Side) {
        self.change_tree(|tree| {
            tree.insert(at, pane.clone(), side);
        });
        self.adopt(pane);
        self.panes_changed();
        pane.grab_focus();
    }

    /// Moves a pane from this or another session next to `at`.
    pub fn take_pane(&self, pane: &TerminalPane, at: &TerminalPane, side: Side) {
        let Some(source) = pane.session() else { return };
        source.release(pane);
        TerminalPane::dropped();
        self.insert_pane(pane, at, side);
        source.leave_if_empty();
    }

    /// Moves a pane to a window of its own, if it is not alone already.
    pub fn detach_pane(&self, pane: &TerminalPane) {
        let Some(window) = self.window() else { return };
        if self.panes().len() == 1 {
            window.detach_session(self);
            return;
        }
        self.release(pane);
        self.focus_active_later();
        let session = Self::with_pane(self.imp().name.borrow().clone(), pane);
        window.open_in_new_window(&session);
    }

    /// Closes a pane whose process has ended or may be ended.
    pub fn close_pane(&self, pane: &TerminalPane) {
        let had_focus = self.active_pane().as_ref() == Some(pane);
        self.release(pane);
        if had_focus {
            self.focus_active_later();
        }
        self.leave_if_empty();
    }

    /// GTK moves the focus itself when a widget goes away; this comes after it.
    fn focus_active_later(&self) {
        glib::idle_add_local_once(glib::clone!(
            #[weak(rename_to = session)]
            self,
            move || {
                if session.is_mapped() {
                    session.grab_focus();
                }
            }
        ));
    }

    fn leave_if_empty(&self) {
        if self.panes().is_empty()
            && let Some(window) = self.window()
        {
            window.remove_session(self);
        }
    }

    pub fn confirm_close_pane(&self, pane: &TerminalPane) {
        let Some(process) = pane.running_process() else {
            return self.close_pane(pane);
        };
        dialogs::confirm_processes(
            self.window().as_ref(),
            "Close Terminal",
            &[ProcessTree::leaf(process)],
            glib::clone!(
                #[weak(rename_to = session)]
                self,
                #[weak]
                pane,
                move || {
                    // It may have ended or moved while the question was open.
                    if pane.session().as_ref() == Some(&session) {
                        session.close_pane(&pane);
                    }
                }
            ),
        );
    }

    /// Everything running in this session, or None if there are only shells.
    pub fn running_processes(&self) -> Option<ProcessTree> {
        let running: Vec<ProcessTree> = self
            .panes()
            .iter()
            .filter_map(TerminalPane::running_process)
            .map(ProcessTree::leaf)
            .collect();
        (!running.is_empty()).then(|| ProcessTree {
            label: format!("Session ({})", self.display_name()),
            children: running,
        })
    }
}
