/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The label of a session in tab mode.

use std::cell::OnceCell;

use gtk::prelude::*;
use gtk::subclass::prelude::*;

use crate::session::Session;
use crate::terminal::dnd;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct TabLabel {
        pub title: gtk::Label,
        pub new_output: gtk::Image,
        pub count: gtk::Label,
        pub session: OnceCell<glib::WeakRef<Session>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TabLabel {
        const NAME: &'static str = "TilixTabLabel";
        type Type = super::TabLabel;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for TabLabel {}
    impl WidgetImpl for TabLabel {}
    impl BoxImpl for TabLabel {}
}

glib::wrapper! {
    pub struct TabLabel(ObjectSubclass<imp::TabLabel>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl TabLabel {
    pub fn new(session: &Session) -> Self {
        let label: Self = glib::Object::builder().property("spacing", 6).build();
        let imp = label.imp();
        let _ = imp.session.set(session.downgrade());
        imp.title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        imp.title.set_width_chars(12);
        imp.title.set_hexpand(true);
        imp.new_output.set_icon_name(Some("insert-text-symbolic"));
        imp.new_output.set_tooltip_text(Some("New output"));
        let close = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text("Close session")
            .has_frame(false)
            .focus_on_click(false)
            .build();
        imp.count.add_css_class("tilix-count");
        label.append(&imp.new_output);
        label.append(&imp.count);
        label.append(&imp.title);
        label.append(&close);

        close.connect_clicked(glib::clone!(
            #[weak]
            label,
            move |_| label.with_window(|window, session| window.confirm_close_session(session))
        ));
        let click = gtk::GestureClick::new();
        click.connect_pressed(glib::clone!(
            #[weak]
            label,
            move |_, presses, _, _| {
                if presses == 2 {
                    label.with_window(|window, session| window.ask_session_name(session));
                }
            }
        ));
        label.add_controller(click);
        label.set_up_drag_and_drop();
        label.update();
        label
    }

    /// GtkNotebook can drag tabs too, but on X11 a tab dropped on the desktop
    /// stays stuck there: GDK does not finish drops on the root window.
    fn set_up_drag_and_drop(&self) {
        let weak = self.downgrade();
        dnd::add_drag_source(
            self,
            gtk::PropagationPhase::Bubble,
            glib::clone!(
                #[strong]
                weak,
                move |_| {
                    let label = weak.upgrade()?;
                    let session = label.imp().session.get()?.upgrade()?;
                    Some((session, label))
                }
            ),
            move || {
                if let Some(label) = weak.upgrade() {
                    label.with_window(|window, session| window.detach_session(session));
                }
            },
        );
        let target = dnd::drop_target();
        target.connect_drop(glib::clone!(
            #[weak(rename_to = label)]
            self,
            #[upgrade_or]
            false,
            move |_, value, _, _| {
                if let Ok(dragged) = value.get::<Session>() {
                    label.with_window(|window, session| window.move_session_to(&dragged, session));
                }
                true
            }
        ));
        self.add_controller(target);
    }

    fn with_window(&self, f: impl FnOnce(&super::Window, &Session)) {
        let session = self.imp().session.get().and_then(glib::WeakRef::upgrade);
        if let Some(session) = session
            && let Some(window) = session.window()
        {
            f(&window, &session);
        }
    }

    pub fn update(&self) {
        let imp = self.imp();
        if let Some(session) = imp.session.get().and_then(glib::WeakRef::upgrade) {
            let name = session.display_name();
            imp.title.set_text(&name);
            self.set_tooltip_text(Some(&name));
            imp.new_output.set_visible(session.has_new_output());
            super::show_count(&imp.count, &session.messages());
        }
    }
}
