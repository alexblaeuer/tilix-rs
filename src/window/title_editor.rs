/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The title in the header bar, which turns into an entry when clicked.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gio::prelude::*;
use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::Window;
use crate::prefs::title_entry::{Scope, with_variables};

const LABEL: &str = "label";
const EDIT: &str = "edit";

impl Window {
    /// The title before variables are replaced.
    pub(super) fn title_template(&self) -> String {
        let own = self.imp().title_override.borrow().clone();
        own.unwrap_or_else(|| self.global().string("app-title").into())
    }

    pub(super) fn title_editor(&self) -> gtk::Stack {
        let label = gtk::Label::builder()
            .single_line_mode(true)
            .ellipsize(gtk::pango::EllipsizeMode::Start)
            .css_classes(["title"])
            .build();
        self.bind_property("title", &label, "label")
            .sync_create()
            .build();
        let entry = gtk::Entry::builder().width_chars(40).build();
        let editor = with_variables(&entry, Scope::Window);
        editor.set_valign(gtk::Align::Center);
        let stack = gtk::Stack::new();
        stack.set_hhomogeneous(false);
        stack.add_named(&label, Some(LABEL));
        stack.add_named(&editor, Some(EDIT));

        self.watch_title_clicks(&label, &stack, &entry);

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            #[weak]
            entry,
            #[weak]
            stack,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| {
                match key {
                    gdk::Key::Return | gdk::Key::KP_Enter => {
                        let title = Some(String::from(entry.text()));
                        // As in Tilix, an empty title brings back the default.
                        let default = window.global().string("app-title");
                        let title = title.filter(|t| !t.is_empty() && *t != default.as_str());
                        window.imp().title_override.replace(title);
                        window.queue_update();
                    }
                    gdk::Key::Escape => {}
                    _ => return glib::Propagation::Proceed,
                }
                window.finish_title(&stack);
                glib::Propagation::Stop
            }
        ));
        entry.add_controller(keys);

        // Includes the menu with the variables.
        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave(glib::clone!(
            #[weak]
            stack,
            move |_| stack.set_visible_child_name(LABEL)
        ));
        editor.add_controller(focus);
        stack
    }

    fn finish_title(&self, stack: &gtk::Stack) {
        stack.set_visible_child_name(LABEL);
        self.focus_terminal();
    }

    /// Waits after a click, because a second one maximizes the window.
    fn watch_title_clicks(&self, label: &gtk::Label, stack: &gtk::Stack, entry: &gtk::Entry) {
        let waiting: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
        let stop = |waiting: &RefCell<Option<glib::SourceId>>| {
            if let Some(source) = waiting.take() {
                source.remove();
            }
        };
        let click = gtk::GestureClick::new();
        click.connect_pressed(glib::clone!(
            #[strong]
            waiting,
            move |_, _, _, _| stop(&waiting)
        ));
        click.connect_released(glib::clone!(
            #[weak(rename_to = window)]
            self,
            #[weak]
            stack,
            #[weak]
            entry,
            move |click, presses, _, _| {
                let state = click.current_event_state();
                let needs_control = window.global().boolean("control-click-titlebar");
                if presses != 1 || needs_control && !state.contains(gdk::ModifierType::CONTROL_MASK)
                {
                    return;
                }
                let time = gtk::Settings::default().map_or(400, |s| s.gtk_double_click_time());
                let source = glib::timeout_add_local_once(
                    Duration::from_millis(time.max(0) as u64),
                    glib::clone!(
                        #[strong]
                        waiting,
                        move || {
                            waiting.take();
                            entry.set_text(&window.title_template());
                            stack.set_visible_child_name(EDIT);
                            entry.grab_focus();
                        }
                    ),
                );
                waiting.replace(Some(source));
            }
        ));
        label.add_controller(click);
    }
}
