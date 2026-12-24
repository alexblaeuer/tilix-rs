/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The list of sessions with their pictures that slides over the window.

use std::cell::{Cell, OnceCell, RefCell};

use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::Window;
use crate::session::Session;
use crate::terminal::dnd;

const PICTURE_WIDTH: i32 = 200;
const PICTURE_HEIGHT: i32 = 130;

/// A session with the parts of its row that change.
pub struct Row {
    session: Session,
    name: gtk::Label,
    count: gtk::Label,
    new_output: gtk::Image,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Sidebar {
        pub revealer: gtk::Revealer,
        pub list: gtk::ListBox,
        /// Fills the rest of the window to notice clicks outside.
        pub outside: gtk::Box,
        pub rows: RefCell<Vec<Row>>,
        pub window: OnceCell<glib::WeakRef<Window>>,
        pub open: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Sidebar {
        const NAME: &'static str = "TilixSidebar";
        type Type = super::Sidebar;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for Sidebar {}
    impl WidgetImpl for Sidebar {}
    impl BoxImpl for Sidebar {}
}

glib::wrapper! {
    pub struct Sidebar(ObjectSubclass<imp::Sidebar>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl Sidebar {
    pub fn new(window: &Window) -> Self {
        let sidebar: Self = glib::Object::new();
        let imp = sidebar.imp();
        let _ = imp.window.set(window.downgrade());

        let scrolled = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&imp.list)
            .build();
        scrolled.add_css_class("tilix-sidebar");
        imp.revealer.set_child(Some(&scrolled));
        imp.outside.set_hexpand(true);
        sidebar.append(&imp.revealer);
        sidebar.append(&imp.outside);
        sidebar.set_visible(false);
        sidebar.set_on_right(false);

        imp.revealer.connect_child_revealed_notify(glib::clone!(
            #[weak]
            sidebar,
            move |revealer| {
                if !revealer.is_child_revealed() && !sidebar.is_open() {
                    sidebar.set_visible(false);
                    // Pictures keep their sessions drawing while they exist.
                    sidebar.clear();
                }
            }
        ));
        let click = gtk::GestureClick::new();
        click.connect_pressed(glib::clone!(
            #[weak]
            sidebar,
            move |_, _, _, _| sidebar.close()
        ));
        imp.outside.add_controller(click);
        imp.list.connect_row_activated(glib::clone!(
            #[weak]
            sidebar,
            move |_, row| sidebar.choose(row.index())
        ));
        let keys = gtk::EventControllerKey::new();
        // Before the list, which uses some of these keys itself.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            sidebar,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| sidebar.key_pressed(key)
        ));
        sidebar.add_controller(keys);
        sidebar
    }

    fn window(&self) -> Option<Window> {
        self.imp().window.get()?.upgrade()
    }

    pub fn is_open(&self) -> bool {
        self.imp().open.get()
    }

    pub fn set_on_right(&self, right: bool) {
        let imp = self.imp();
        let (transition, first) = if right {
            (
                gtk::RevealerTransitionType::SlideLeft,
                imp.outside.upcast_ref::<gtk::Widget>(),
            )
        } else {
            (
                gtk::RevealerTransitionType::SlideRight,
                imp.revealer.upcast_ref(),
            )
        };
        imp.revealer.set_transition_type(transition);
        self.reorder_child_after(first, gtk::Widget::NONE);
    }

    pub fn open(&self) {
        self.imp().open.set(true);
        self.rebuild();
        self.set_visible(true);
        self.imp().revealer.set_reveal_child(true);
        self.focus_current();
    }

    pub fn close(&self) {
        self.imp().open.set(false);
        self.imp().revealer.set_reveal_child(false);
        if let Some(window) = self.window() {
            window.sidebar_closed();
        }
    }

    fn focus_current(&self) {
        let list = &self.imp().list;
        let current = self.window().and_then(|w| w.current_session());
        let index = self.position(current.as_ref());
        if let Some(row) = index.and_then(|i| list.row_at_index(i)) {
            list.select_row(Some(&row));
            row.grab_focus();
        }
    }

    fn position(&self, session: Option<&Session>) -> Option<i32> {
        let rows = self.imp().rows.borrow();
        let index = rows.iter().position(|row| Some(&row.session) == session)?;
        i32::try_from(index).ok()
    }

    fn choose(&self, index: i32) {
        let row = usize::try_from(index).ok();
        let session = row.and_then(|i| self.imp().rows.borrow().get(i).map(|r| r.session.clone()));
        if let (Some(window), Some(session)) = (self.window(), session) {
            self.close();
            window.show_session(&session);
        }
    }

    fn key_pressed(&self, key: gdk::Key) -> glib::Propagation {
        if key == gdk::Key::Escape {
            self.close();
            return glib::Propagation::Stop;
        }
        // 1 to 9 are the first sessions, 0 is the tenth.
        if let Some(digit) = key.to_unicode().and_then(|c| c.to_digit(10)) {
            self.choose(if digit == 0 { 9 } else { digit as i32 - 1 });
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn clear(&self) {
        self.imp().rows.take();
        self.imp().list.remove_all();
    }

    /// Shows the current state. Rows are only replaced if the sessions changed,
    /// so that a title update does not end a drag.
    pub fn update(&self) {
        if !self.is_open() {
            return;
        }
        let sessions = self.window().map(|w| w.sessions()).unwrap_or_default();
        let shown: Vec<Session> = self
            .imp()
            .rows
            .borrow()
            .iter()
            .map(|r| r.session.clone())
            .collect();
        if shown != sessions {
            self.rebuild();
            self.focus_current();
        }
        for (index, row) in self.imp().rows.borrow().iter().enumerate() {
            let name = row.session.display_name();
            row.name.set_text(&format!("{}  {name}", index + 1));
            row.new_output.set_visible(row.session.has_new_output());
            super::show_count(&row.count, &row.session.messages());
        }
    }

    fn rebuild(&self) {
        self.clear();
        let Some(window) = self.window() else { return };
        let current = window.current_session();
        let rows = window
            .sessions()
            .into_iter()
            .map(|session| {
                let (widget, row) = self.new_row(&session, current.as_ref() == Some(&session));
                self.imp().list.append(&widget);
                row
            })
            .collect();
        self.imp().rows.replace(rows);
        self.update();
    }

    fn new_row(&self, session: &Session, current: bool) -> (gtk::ListBoxRow, Row) {
        let picture = gtk::Picture::new();
        picture.set_size_request(PICTURE_WIDTH, PICTURE_HEIGHT);
        picture.set_can_shrink(true);
        picture.add_css_class("tilix-sidebar-picture");
        if current {
            // The visible session is shown live.
            picture.set_paintable(Some(&gtk::WidgetPaintable::new(Some(session))));
        } else {
            picture.set_paintable(session.thumbnail().as_ref());
        }
        let label = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(20)
            .hexpand(true)
            .xalign(0.0)
            .build();
        let new_output = gtk::Image::from_icon_name("insert-text-symbolic");
        new_output.set_tooltip_text(Some("New output"));
        let count = gtk::Label::builder().css_classes(["tilix-count"]).build();
        let close = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text("Close session")
            .has_frame(false)
            .focus_on_click(false)
            .build();
        close.connect_clicked(glib::clone!(
            #[weak]
            session,
            move |_| {
                if let Some(window) = session.window() {
                    window.confirm_close_session(&session);
                }
            }
        ));
        let caption = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        caption.append(&label);
        caption.append(&new_output);
        caption.append(&count);
        caption.append(&close);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 3);
        content.append(&picture);
        content.append(&caption);
        let row = gtk::ListBoxRow::builder().child(&content).build();

        let weak = session.downgrade();
        dnd::add_drag_source(
            &row,
            gtk::PropagationPhase::Bubble,
            glib::clone!(
                #[strong]
                weak,
                #[weak]
                picture,
                #[upgrade_or_default]
                move |_| Some((weak.upgrade()?, picture))
            ),
            move || {
                if let Some(session) = weak.upgrade()
                    && let Some(window) = session.window()
                {
                    window.detach_session(&session);
                }
            },
        );
        let target = dnd::drop_target();
        target.connect_drop(glib::clone!(
            #[weak(rename_to = sidebar)]
            self,
            #[weak]
            session,
            #[upgrade_or]
            false,
            move |_, value, _, _| {
                if let (Some(window), Ok(dragged)) = (sidebar.window(), value.get::<Session>()) {
                    window.move_session_to(&dragged, &session);
                }
                true
            }
        ));
        row.add_controller(target);
        let parts = Row {
            session: session.clone(),
            name: label,
            count,
            new_output,
        };
        (row, parts)
    }
}
