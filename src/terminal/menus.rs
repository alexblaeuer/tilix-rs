/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The menu of the title bar and the context menu.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gio::prelude::*;
use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;
use crate::encoding::ENCODINGS;
use crate::profile;
use crate::vte_info::{self, ContextMenu};

/// Time until GTK knows which terminal the pointer is over after a drop.
const DROP_SETTLES: Duration = Duration::from_millis(300);

thread_local! {
    static LAST_DROP: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Adds a group of entries with their labels and actions.
fn add_section(menu: &gio::Menu, entries: &[(&str, &str)]) {
    let section = gio::Menu::new();
    for (label, action) in entries {
        section.append(Some(label), Some(action));
    }
    menu.append_section(None, &section);
}

/// Adds an entry that sets the state of an action. The name can be anything.
fn add_choice(menu: &gio::Menu, name: &str, action: &str, value: &str) {
    // An underscore would mark the key that selects the entry.
    let item = gio::MenuItem::new(Some(&name.replace('_', "__")), None);
    item.set_action_and_target_value(Some(action), Some(&value.to_variant()));
    menu.append_item(&item);
}

impl TerminalPane {
    pub(super) fn set_up_menus(&self) {
        let button = &self.imp().title_button;
        button.set_create_popup_func(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |button| {
                let menu = gio::Menu::new();
                pane.add_title_entries(&menu);
                button.set_menu_model(Some(&menu));
                let vte = pane.vte().downgrade();
                return_focus(button, move || {
                    if let Some(vte) = vte.upgrade() {
                        vte.grab_focus();
                    }
                });
            }
        ));
        // VTE opens the menu itself, once for the mouse and once for the keyboard,
        // but leaves the right button to programs that use the mouse.
        self.vte().connect_local(
            "setup-context-menu",
            false,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                #[upgrade_or]
                None,
                move |arguments| {
                    pane.context_menu(vte_info::context_menu(&arguments[1]));
                    None
                }
            ),
        );
    }

    fn context_menu(&self, state: ContextMenu) {
        let set_enabled = |copy: bool, paste: bool| {
            self.set_action_enabled("copy", copy);
            self.set_action_enabled("copy-as-html", copy);
            self.set_action_enabled("paste", paste);
        };
        let ContextMenu::Opening(place) = state else {
            // The shortcuts always work, see `copy`.
            return set_enabled(true, true);
        };
        let formats = WidgetExt::display(self).clipboard().formats();
        let has_text = formats.contains_type(glib::Type::STRING)
            || formats.contain_mime_type("text/plain;charset=utf-8");
        set_enabled(
            self.vte().has_selection(),
            has_text && self.vte().is_input_enabled(),
        );

        let menu = gio::Menu::new();
        self.select_link(place);
        if self.imp().link.borrow().is_some() {
            add_section(
                &menu,
                &[
                    ("Open Link", "terminal.open-link"),
                    ("Copy Link Address", "terminal.copy-link"),
                ],
            );
        }
        menu.append_item(&split_buttons());
        add_section(
            &menu,
            &[
                ("Copy", "terminal.copy"),
                ("Copy as HTML", "terminal.copy-as-html"),
                ("Paste", "terminal.paste"),
                ("Select All", "terminal.select-all"),
            ],
        );
        if !self.imp().title_bar.is_visible() {
            let maximized = self.session().is_some_and(|s| s.is_maximized());
            let maximize = if maximized { "Restore" } else { "Maximize" };
            add_section(
                &menu,
                &[(maximize, "terminal.maximize"), ("Close", "terminal.close")],
            );
            if self.session().is_some_and(|s| s.is_synchronized()) {
                let action = "terminal.sync-input-override";
                add_section(&menu, &[("Synchronize Input", action)]);
            }
            self.add_title_entries(&menu);
        }
        self.vte().set_context_menu_model(Some(&menu));
    }

    fn add_title_entries(&self, menu: &gio::Menu) {
        add_section(
            menu,
            &[
                ("Find…", "terminal.find"),
                ("Read-Only", "terminal.read-only"),
                ("Monitor Silence", "terminal.monitor-silence"),
            ],
        );
        let assistants = gio::Menu::new();
        add_section(
            &assistants,
            &[
                ("Password…", "terminal.insert-password"),
                ("Bookmark…", "terminal.select-bookmark"),
                ("Add Bookmark…", "terminal.add-bookmark"),
            ],
        );
        let profiles = gio::Menu::new();
        profiles.append_submenu(Some("Assistants"), &assistants);
        profiles.append_submenu(Some("Profiles"), &self.profile_menu());
        menu.append_section(None, &profiles);

        let other = gio::Menu::new();
        add_section(&other, &[("Show File Browser…", "terminal.file-browser")]);
        add_section(
            &other,
            &[
                ("Save Output…", "terminal.save"),
                ("Reset", "terminal.reset"),
                ("Reset and Clear", "terminal.reset-and-clear"),
            ],
        );
        let last = gio::Menu::new();
        last.append_submenu(Some("Encoding"), &self.encoding_menu());
        last.append(Some("Layout Options…"), Some("terminal.layout"));
        other.append_section(None, &last);
        let section = gio::Menu::new();
        section.append_submenu(Some("Other"), &other);
        menu.append_section(None, &section);
    }

    fn profile_menu(&self) -> gio::Menu {
        let menu = gio::Menu::new();
        let choices = gio::Menu::new();
        for profile in profile::all() {
            let action = "terminal.profile-select";
            add_choice(&choices, &profile.name, action, &profile.uuid);
        }
        menu.append_section(None, &choices);
        add_section(&menu, &[("Edit Profile", "terminal.profile-preference")]);
        menu
    }

    fn encoding_menu(&self) -> gio::Menu {
        let menu = gio::Menu::new();
        let choices = gio::Menu::new();
        for encoding in self.global().strv("encodings") {
            let known = ENCODINGS.iter().find(|(name, _)| *name == encoding);
            if let Some((name, region)) = known {
                let label = format!("{name} {region}");
                add_choice(&choices, &label, "terminal.encoding-select", name);
            }
        }
        menu.append_section(None, &choices);
        add_section(&menu, &[("Edit Encodings", "terminal.encoding-preference")]);
        menu
    }

    /// Handles clicks that Tilix gives a meaning, before VTE sees them.
    pub(super) fn watch_clicks(&self) {
        let click = gtk::GestureClick::builder()
            .button(0)
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        click.connect_pressed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |click, presses, x, y| {
                let state = click.current_event_state();
                let handled = match click.current_button() {
                    gdk::BUTTON_PRIMARY if state.contains(gdk::ModifierType::CONTROL_MASK) => {
                        pane.select_link(Some((x, y)));
                        let found = pane.imp().link.borrow().is_some();
                        // The second click of two would open it again.
                        if found && presses == 1 {
                            pane.open_link();
                        }
                        found
                    }
                    gdk::BUTTON_MIDDLE if pastes_with_middle_button() => {
                        pane.vte().grab_focus();
                        let clipboard = WidgetExt::display(&pane).primary_clipboard();
                        let advanced = pane.global().boolean("paste-advanced-default");
                        pane.paste_to_terminal(&clipboard, advanced);
                        true
                    }
                    _ => false,
                };
                if handled {
                    click.set_state(gtk::EventSequenceState::Claimed);
                } else {
                    // Otherwise GTK would hold back the next press for us.
                    click.set_state(gtk::EventSequenceState::Denied);
                }
            }
        ));
        self.vte().add_controller(click);

        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
        );
        scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
        scroll.connect_scroll(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |scroll, _, dy| {
                let modifiers = scroll.current_event_state()
                    & (gdk::ModifierType::CONTROL_MASK
                        | gdk::ModifierType::SHIFT_MASK
                        | gdk::ModifierType::ALT_MASK);
                if modifiers != gdk::ModifierType::CONTROL_MASK
                    || !pane.global().boolean("control-scroll-zoom")
                {
                    return glib::Propagation::Proceed;
                }
                pane.zoom(-super::ZOOM_STEP * dy.signum());
                glib::Propagation::Stop
            }
        ));
        self.vte().add_controller(scroll);

        let motion = gtk::EventControllerMotion::new();
        motion.connect_enter(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_, x, y| {
                // GTK reports the terminal that was in this place before the drop.
                let dropped = LAST_DROP
                    .get()
                    .is_some_and(|at| at.elapsed() < DROP_SETTLES);
                pane.imp().entered_at.set(dropped.then_some((x, y)));
                if !dropped {
                    pane.follow_pointer();
                }
            }
        ));
        motion.connect_motion(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_, x, y| {
                let entered = pane.imp().entered_at.get();
                if entered.is_some_and(|at| at != (x, y)) {
                    pane.imp().entered_at.set(None);
                    pane.follow_pointer();
                }
            }
        ));
        motion.connect_leave(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.imp().entered_at.set(None)
        ));
        self.vte().add_controller(motion);
    }

    fn follow_pointer(&self) {
        if self.global().boolean("focus-follow-mouse") && !self.imp().focused.get() {
            self.vte().grab_focus();
        }
    }

    /// Called when a terminal is dropped somewhere, which gives it the focus.
    pub fn dropped() {
        LAST_DROP.set(Some(Instant::now()));
    }
}

/// Calls `give_focus` when the menu of a button closes, unless what was chosen
/// there has moved the keyboard already.
pub fn return_focus(button: &gtk::MenuButton, give_focus: impl Fn() + 'static) {
    let Some(popover) = button.popover() else {
        return;
    };
    let give_focus = Rc::new(give_focus);
    popover.connect_closed(glib::clone!(
        #[weak]
        button,
        move |_| {
            let give_focus = give_focus.clone();
            // The action and GTK's own change of focus come first.
            glib::idle_add_local_once(move || {
                let focus = button.root().and_then(|root| root.focus());
                if focus.is_none_or(|f| f == button || f.is_ancestor(&button)) {
                    give_focus();
                }
            });
        }
    ));
}

fn pastes_with_middle_button() -> bool {
    gtk::Settings::default().is_none_or(|s| s.is_gtk_enable_primary_paste())
}

fn split_buttons() -> gio::MenuItem {
    let section = gio::Menu::new();
    for (label, icon, action) in [
        (
            "Add Right",
            "tilix-add-horizontal-symbolic",
            "session.add-right",
        ),
        (
            "Add Down",
            "tilix-add-vertical-symbolic",
            "session.add-down",
        ),
    ] {
        let item = gio::MenuItem::new(Some(label), Some(action));
        item.set_attribute_value("verb-icon", Some(&icon.to_variant()));
        section.append_item(&item);
    }
    let item = gio::MenuItem::new_section(None, &section);
    item.set_attribute_value("display-hint", Some(&"horizontal-buttons".to_variant()));
    item
}
