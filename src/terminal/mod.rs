/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! One terminal with its title bar.

mod appearance;
mod backdrop;
mod clipboard;
mod compose;
pub mod dnd;
mod links;
pub mod location;
pub mod menus;
mod monitor;
mod process;
mod prompts;
mod regex;
mod screen;
mod search;
mod shell_setup;
mod spawn;
mod sync;
mod tools;
mod triggers;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;

use gio::prelude::*;
use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use self::backdrop::Backdrop;
use self::links::{Kind, Link};
use self::location::Location;
use self::prompts::Prompts;
use self::screen::Screen;
use self::search::Search;
use self::triggers::{Found, Trigger};
use crate::prefs::{self, Page};
use crate::session::{Session, Side, TerminalRecord};
use crate::window::Window;
use crate::{host, profile, settings, title};

const MAX_ZOOM: f64 = 5.0;
const MIN_ZOOM: f64 = 0.1;
const ZOOM_STEP: f64 = 0.1;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct TerminalPane {
        pub vte: vte4::Terminal,
        pub scrolled: gtk::ScrolledWindow,
        pub overlay: gtk::Overlay,
        pub title_label: gtk::Label,
        pub title_bar: gtk::Box,
        pub maximize_button: gtk::Button,
        pub read_only_icon: gtk::Image,
        pub new_output_icon: gtk::Image,
        pub title_button: gtk::MenuButton,
        pub sync_button: gtk::ToggleButton,
        pub search: Search,
        /// What VTE's tags for matching text stand for.
        pub link_kinds: RefCell<Vec<(i32, Kind)>>,
        /// The link under the pointer when it was last clicked.
        pub link: RefCell<Option<Link>>,
        /// Whether this terminal takes part when the session synchronizes input.
        pub sync_override: Cell<bool>,
        /// Set while we send input that the other terminals must not get.
        pub feeding: Cell<bool>,
        pub unsafe_paste_allowed: Cell<bool>,
        pub output_file: RefCell<Option<gio::File>>,
        pub bell_icon: gtk::Spinner,
        pub bell_count: Cell<u32>,
        /// The bell rang while the terminal was hidden.
        pub bell_missed: Cell<bool>,
        pub config_checked: Cell<bool>,
        pub backdrop: Backdrop,
        pub backdrop_used: Cell<bool>,
        pub show_margin: Cell<bool>,
        pub badge_override: RefCell<Option<String>>,
        /// Text color before dimming.
        pub foreground: Cell<Option<gdk::RGBA>>,
        pub screen: RefCell<Screen>,
        pub prompts: RefCell<Prompts>,
        pub triggers: RefCell<Vec<Trigger>>,
        /// The first child was started.
        pub started: Cell<bool>,
        pub found_triggers: RefCell<VecDeque<Found>>,
        /// Row and column up to which triggers have seen the output.
        pub trigger_position: Cell<(i64, i64)>,
        pub trigger_columns: Cell<i64>,
        pub location: RefCell<Location>,
        /// The profile to go back to after an automatic switch.
        pub usual_profile: RefCell<Option<String>>,
        pub process_check_pending: Cell<bool>,
        /// Whether the regular look at the process name is planned.
        pub process_watched: Cell<bool>,
        /// What runs in the foreground, with its command line.
        pub command_running: RefCell<Option<(i32, String)>>,
        pub process_name: RefCell<Option<String>>,
        pub monitor_silence: Cell<bool>,
        pub last_output: Cell<Option<Instant>>,
        pub drop_hint: gtk::Box,
        pub drop_side: Cell<Option<Side>>,
        pub actions: gio::SimpleActionGroup,
        pub uuid: OnceCell<String>,
        pub profile_uuid: RefCell<String>,
        /// Whether the keyboard goes here, for dimming.
        pub focused: Cell<bool>,
        /// Position in the order of creation within the session, from 1.
        pub number: Cell<usize>,
        /// Whether the session has no other terminals.
        pub single: Cell<bool>,
        pub title_override: RefCell<Option<String>>,
        /// Where the pointer was when it entered without having moved.
        pub entered_at: Cell<Option<(f64, f64)>>,
        /// Keys of an unfinished sequence, such as a dead key.
        pub composing: Cell<u32>,
        /// A sequence ended, and the input method may still show it.
        pub composed: Cell<bool>,
        pub child_pid: Cell<Option<i32>>,
        pub title_update_pending: Cell<bool>,
        /// Keys from a session file that this version does not use.
        pub extra: RefCell<serde_json::Map<String, serde_json::Value>>,
        pub profile: RefCell<Option<gio::Settings>>,
        pub global: OnceCell<gio::Settings>,
        pub desktop: OnceCell<Option<gio::Settings>>,
        /// Command that replaces the profile's, kept for relaunching.
        pub command: RefCell<Option<String>>,
        pub initial_directory: RefCell<PathBuf>,
        pub info_bar: RefCell<Option<gtk::Box>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TerminalPane {
        const NAME: &'static str = "TilixTerminalPane";
        type Type = super::TerminalPane;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for TerminalPane {}

    impl WidgetImpl for TerminalPane {
        fn grab_focus(&self) -> bool {
            self.vte.grab_focus()
        }
    }

    impl BoxImpl for TerminalPane {}
}

glib::wrapper! {
    pub struct TerminalPane(ObjectSubclass<imp::TerminalPane>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl TerminalPane {
    /// Creates the pane and starts its child process. An empty directory means
    /// the current one, a missing UUID a new one.
    pub fn new(record: &TerminalRecord) -> Self {
        let pane: Self = glib::Object::builder()
            .property("orientation", gtk::Orientation::Vertical)
            .build();
        let imp = pane.imp();
        let uuid = record.uuid.clone();
        let _ = imp
            .uuid
            .set(uuid.unwrap_or_else(|| glib::uuid_string_random().into()));
        let _ = imp.global.set(settings::global());
        let _ = imp
            .desktop
            .set(settings::foreign("org.gnome.desktop.interface"));
        imp.number.set(1);
        imp.single.set(true);
        imp.command.replace(record.command.clone());
        imp.title_override.replace(record.title.clone());
        imp.badge_override.replace(record.badge.clone());
        imp.extra.replace(record.extra.clone());
        imp.initial_directory
            .replace(if record.directory.is_empty() {
                std::env::current_dir().unwrap_or_else(|_| glib::home_dir())
            } else {
                PathBuf::from(&record.directory)
            });

        imp.sync_override.set(record.synchronized_input);
        pane.build_ui();
        pane.use_profile(&record.profile);
        imp.monitor_silence
            .set(pane.profile().boolean("notify-silence-enabled"));
        pane.add_actions();
        pane.set_up_menus();
        pane.watch_settings();
        pane.apply_global_settings();
        pane.set_initial_size();
        if record.read_only {
            pane.actions()
                .change_action_state("read-only", &true.to_variant());
        }
        pane.watch_terminal();
        pane.watch_clicks();
        pane.watch_input();
        pane.watch_dead_keys();
        pane.watch_bell();
        pane.set_up_drag_and_drop();
        // Later, because the child's environment depends on the window.
        pane.connect_root_notify(|pane| {
            if pane.window().is_some() && !pane.imp().started.replace(true) {
                pane.spawn();
            }
        });
        pane
    }

    /// The pane's state for a session file or for a new pane like this one.
    pub fn record(&self) -> TerminalRecord {
        let imp = self.imp();
        let usual = imp.usual_profile.borrow().clone();
        TerminalRecord {
            // An automatic switch lasts only as long as its reason.
            profile: usual.unwrap_or_else(|| self.profile_uuid()),
            directory: self.local_directory().to_string_lossy().into_owned(),
            uuid: Some(self.uuid().to_owned()),
            size: (self.width(), self.height()),
            maximized: false,
            title: imp.title_override.borrow().clone(),
            badge: imp.badge_override.borrow().clone(),
            command: imp.command.borrow().clone(),
            read_only: !imp.vte.is_input_enabled(),
            synchronized_input: imp.sync_override.get(),
            extra: imp.extra.borrow().clone(),
        }
    }

    pub fn uuid(&self) -> &str {
        self.imp().uuid.get().expect("set in new()")
    }

    pub fn profile_uuid(&self) -> String {
        self.imp().profile_uuid.borrow().clone()
    }

    fn select_profile(&self, uuid: &str) {
        if profile::exists(uuid) {
            self.use_profile(uuid);
        } else {
            glib::g_warning!("tilix-rs", "There is no profile {uuid}");
        }
    }

    /// Uses the profile that has a rule for the place the shell is at, or goes back
    /// to the usual one.
    fn switch_profile(&self) {
        let imp = self.imp();
        let found = profile::switch::find(imp.location.borrow().current());
        let uuid = match found {
            Some(uuid) => {
                let usual = imp.usual_profile.take();
                let usual = usual.unwrap_or_else(|| self.profile_uuid());
                imp.usual_profile.replace(Some(usual));
                uuid
            }
            None => match imp.usual_profile.take() {
                Some(usual) => usual,
                None => return,
            },
        };
        if uuid != self.profile_uuid() {
            self.use_profile(&uuid);
        }
        self.update_profile_action();
    }

    /// Shows the profile in the menu. While one is chosen automatically, the user
    /// cannot do it, as in Tilix.
    fn update_profile_action(&self) {
        let action = self.actions().lookup_action("profile-select");
        if let Some(action) = action.and_downcast::<gio::SimpleAction>() {
            action.set_state(&self.profile_uuid().to_variant());
            action.set_enabled(self.imp().usual_profile.borrow().is_none());
        }
    }

    /// Called when a profile is deleted, with the one that takes its place.
    pub fn replace_profile(&self, old: &str, new: &str) {
        let mut usual = self.imp().usual_profile.borrow_mut();
        if usual.as_deref() == Some(old) {
            *usual = Some(new.to_owned());
        }
        drop(usual);
        if self.profile_uuid() == old {
            self.use_profile(new);
        }
        self.switch_profile();
        self.update_profile_action();
    }

    /// The session this pane is in. Panes are its direct children.
    pub fn session(&self) -> Option<Session> {
        self.parent().and_downcast()
    }

    fn window(&self) -> Option<Window> {
        self.root().and_downcast()
    }

    pub fn number(&self) -> usize {
        self.imp().number.get()
    }

    /// Called by the session when panes come or go.
    pub fn set_position(&self, number: usize, single: bool) {
        let imp = self.imp();
        imp.number.set(number);
        imp.single.set(single);
        self.set_action_enabled("maximize", !single);
        imp.maximize_button.set_visible(!single);
        self.update_title_bar_visibility();
        self.queue_title_update();
    }

    pub fn set_maximized(&self, maximized: bool) {
        let button = &self.imp().maximize_button;
        let (icon, tooltip) = if maximized {
            ("window-restore-symbolic", "Restore")
        } else {
            ("window-maximize-symbolic", "Maximize")
        };
        button.set_icon_name(icon);
        button.set_tooltip_text(Some(tooltip));
    }

    pub fn set_focused_style(&self, focused: bool) {
        let bar = &self.imp().title_bar;
        if focused {
            bar.add_css_class("focused");
        } else {
            bar.remove_css_class("focused");
        }
    }

    fn set_read_only(&self, read_only: bool) {
        self.vte().set_input_enabled(!read_only);
        self.imp().read_only_icon.set_visible(read_only);
        self.queue_title_update();
    }

    fn set_action_enabled(&self, name: &str, enabled: bool) {
        let action = self.actions().lookup_action(name);
        if let Some(action) = action.and_downcast::<gio::SimpleAction>() {
            action.set_enabled(enabled);
        }
    }

    fn vte(&self) -> &vte4::Terminal {
        &self.imp().vte
    }

    fn profile(&self) -> gio::Settings {
        let profile = self.imp().profile.borrow().clone();
        profile.expect("set in new()")
    }

    fn global(&self) -> &gio::Settings {
        self.imp().global.get().expect("set in new()")
    }

    /// The `terminal.*` actions. The window exposes those of the focused pane.
    pub fn actions(&self) -> &gio::SimpleActionGroup {
        &self.imp().actions
    }

    fn build_ui(&self) {
        let imp = self.imp();
        imp.title_label
            .set_ellipsize(gtk::pango::EllipsizeMode::Start);
        imp.title_bar.add_css_class("tilix-terminal-title");
        let title = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        title.append(&imp.title_label);
        title.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
        imp.title_button.set_child(Some(&title));
        imp.title_button.set_has_frame(false);
        imp.title_button.set_focus_on_click(false);
        imp.title_bar.append(&imp.title_button);
        // Keeps room to click and drag, also next to a long title.
        let space = gtk::Box::builder().hexpand(true).width_request(24).build();
        imp.title_bar.append(&space);
        imp.bell_icon.set_tooltip_text(Some("Terminal bell"));
        imp.bell_icon.set_visible(false);
        imp.title_bar.append(&imp.bell_icon);
        for (image, icon, tooltip) in [
            (&imp.new_output_icon, "insert-text-symbolic", "New output"),
            (&imp.read_only_icon, "changes-prevent-symbolic", "Read-Only"),
        ] {
            image.set_icon_name(Some(icon));
            image.set_tooltip_text(Some(tooltip));
            image.set_visible(false);
            imp.title_bar.append(image);
        }
        self.set_maximized(false);
        imp.sync_button.set_icon_name("input-keyboard-symbolic");
        imp.sync_button.set_visible(false);
        self.set_sync_override(imp.sync_override.get());
        let close_button = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text("Close")
            .build();
        for (button, action) in [
            (
                imp.sync_button.upcast_ref::<gtk::Button>(),
                "terminal.sync-input-override",
            ),
            (&imp.maximize_button, "terminal.maximize"),
            (&close_button, "terminal.close"),
        ] {
            button.set_action_name(Some(action));
            button.set_has_frame(false);
            button.set_focus_on_click(false);
            imp.title_bar.append(button);
        }
        // The buttons act on this pane, focused or not.
        self.insert_action_group("terminal", Some(self.actions()));

        imp.vte.set_hexpand(true);
        imp.vte.set_vexpand(true);
        // OSC 8 links are safe to allow: nothing opens them without a click.
        imp.vte.set_allow_hyperlink(true);
        // Without this the scrolled window ignores the size in rows and columns.
        imp.scrolled.set_propagate_natural_width(true);
        imp.scrolled.set_propagate_natural_height(true);
        imp.scrolled.set_child(Some(&imp.vte));
        imp.backdrop.set_terminal(&imp.vte);
        imp.overlay.set_child(Some(&imp.backdrop));
        imp.overlay.add_overlay(&imp.scrolled);
        imp.overlay.set_measure_overlay(&imp.scrolled, true);
        // Only the main child passes on its wish for space, and the terminal is not it.
        imp.overlay.set_hexpand(true);
        imp.overlay.set_vexpand(true);

        self.append(&imp.title_bar);
        self.build_search();
        self.append(&imp.overlay);

        let click = gtk::GestureClick::builder().button(0).build();
        click.connect_pressed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |click, presses, _, _| match click.current_button() {
                gdk::BUTTON_MIDDLE if pane.global().boolean("middle-click-close") => pane.close(),
                gdk::BUTTON_PRIMARY if presses == 2 => pane.toggle_maximized(),
                _ => {
                    pane.vte().grab_focus();
                }
            }
        ));
        imp.title_bar.add_controller(click);

        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| {
                if let Some(session) = pane.session() {
                    session.pane_focused(&pane);
                }
                pane.set_focused(true);
            }
        ));
        focus.connect_leave(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.set_focused(false)
        ));
        // Includes the search bar and the menus.
        self.add_controller(focus);
    }

    fn set_initial_size(&self) {
        let profile = self.profile();
        self.set_grid_size(
            profile.int("default-size-columns").into(),
            profile.int("default-size-rows").into(),
        );
    }

    /// Sets the size in characters. Only a window that is not shown yet follows.
    pub fn set_grid_size(&self, columns: i64, rows: i64) {
        self.vte().set_size(columns, rows);
    }

    fn add_action(&self, name: &str, run: impl Fn(&Self) + 'static) {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_, _| run(&pane)
        ));
        self.actions().add_action(&action);
    }

    fn add_actions(&self) {
        self.add_action("find", |p| p.show_search(true));
        self.add_action("find-next", |p| p.find(true));
        self.add_action("find-previous", |p| p.find(false));
        self.add_toggle("toggle-find", false, Self::show_search);
        self.add_action("copy", |p| p.copy(vte4::Format::Text));
        self.add_action("copy-as-html", |p| p.copy(vte4::Format::Html));
        self.add_action("paste", |p| {
            p.paste_from(&WidgetExt::display(p).clipboard());
        });
        self.add_action("paste-primary", |p| {
            p.paste_from(&WidgetExt::display(p).primary_clipboard());
        });
        self.add_action("advanced-paste", |p| {
            p.paste_to_terminal(&WidgetExt::display(p).clipboard(), true);
        });
        self.add_action("select-all", |p| p.vte().select_all());
        self.add_action("unselect-all", |p| p.vte().unselect_all());
        self.add_action("open-link", Self::open_link);
        self.add_action("copy-link", Self::copy_link);
        self.add_action("reset", |p| {
            p.here_and_synchronized(|p| p.vte().reset(false, false));
        });
        self.add_action("reset-and-clear", |p| {
            p.here_and_synchronized(|p| p.vte().reset(true, true));
        });
        self.add_action("previous-prompt", |p| p.go_to_prompt(false));
        self.add_action("next-prompt", |p| p.go_to_prompt(true));
        self.add_action("toggle-margin", Self::toggle_margin);
        self.add_toggle(
            "monitor-silence",
            self.imp().monitor_silence.get(),
            Self::set_monitor_silence,
        );
        self.add_action("layout", Self::ask_layout_options);
        self.add_toggle("read-only", false, Self::set_read_only);
        self.add_toggle(
            "sync-input-override",
            self.imp().sync_override.get(),
            Self::set_sync_override,
        );
        self.add_action("insert-number", |p| {
            p.here_and_synchronized(|p| p.feed(&p.number().to_string()));
        });
        self.add_action("insert-password", Self::ask_password);
        self.add_action("select-bookmark", Self::ask_bookmark);
        self.add_action("add-bookmark", Self::ask_new_bookmark);
        self.add_action("save", Self::ask_file_for_output);
        self.add_action("file-browser", |p| {
            p.launch_file(&gio::File::for_path(p.local_directory()));
        });
        self.add_action("zoom-in", |p| p.zoom(ZOOM_STEP));
        self.add_action("zoom-out", |p| p.zoom(-ZOOM_STEP));
        self.add_action("zoom-normal", |p| p.vte().set_font_scale(1.0));
        self.add_action("scroll-up", |p| p.scroll(|_| -1.0));
        self.add_action("scroll-down", |p| p.scroll(|_| 1.0));
        self.add_action("page-up", |p| p.scroll(|page| -page));
        self.add_action("page-down", |p| p.scroll(|page| page));
        self.add_action("close", Self::close);
        self.add_action("maximize", Self::toggle_maximized);
        self.add_action("title-style", Self::cycle_title_style);
        self.add_action("profile-preference", |pane| {
            show_preferences(Page::Profile(&pane.profile_uuid()));
        });
        self.add_action("encoding-preference", |_| show_preferences(Page::Encoding));
        self.add_choice("profile-select", &self.profile_uuid(), |pane, uuid| {
            pane.select_profile(uuid);
            pane.profile_uuid()
        });
        self.add_choice("encoding-select", &self.encoding(), |pane, encoding| {
            pane.set_encoding(encoding);
            pane.encoding()
        });
    }

    /// Adds an action that switches something on and off.
    fn add_toggle(&self, name: &str, on: bool, run: impl Fn(&Self, bool) + 'static) {
        let action = gio::SimpleAction::new_stateful(name, None, &on.to_variant());
        action.connect_change_state(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |action, state| {
                if let Some(on) = state.and_then(|s| s.get::<bool>()) {
                    action.set_state(&on.to_variant());
                    run(&pane, on);
                }
            }
        ));
        self.actions().add_action(&action);
    }

    /// Adds an action that selects one of several values. `run` returns the value
    /// that is in use afterwards.
    fn add_choice(&self, name: &str, value: &str, run: impl Fn(&Self, &str) -> String + 'static) {
        let state = value.to_variant();
        let action = gio::SimpleAction::new_stateful(name, Some(state.type_()), &state);
        action.connect_activate(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |action, value| {
                if let Some(value) = value.and_then(|v| v.str()) {
                    action.set_state(&run(&pane, value).to_variant());
                }
            }
        ));
        self.actions().add_action(&action);
    }

    /// Changes the title style of all terminals, as in Tilix.
    fn cycle_title_style(&self) {
        let next = match self.global().string("terminal-title-style").as_str() {
            "normal" => "small",
            "small" => "none",
            _ => "normal",
        };
        if let Err(error) = self.global().set_string("terminal-title-style", next) {
            glib::g_warning!("tilix-rs", "Could not save the title style: {error}");
        }
    }

    fn toggle_maximized(&self) {
        if let Some(session) = self.session() {
            session.toggle_maximized(self);
        }
    }

    /// Closes the pane at the user's request, asking first if something runs.
    fn close(&self) {
        if let Some(session) = self.session() {
            session.confirm_close_pane(self);
        }
    }

    pub fn detach(&self) {
        if let Some(session) = self.session() {
            session.detach_pane(self);
        }
    }

    fn zoom(&self, step: f64) {
        let scale = self.vte().font_scale() + step;
        self.vte().set_font_scale(scale.clamp(MIN_ZOOM, MAX_ZOOM));
    }

    /// Scrolls by a number of rows, given the size of a page.
    fn scroll(&self, rows: impl Fn(f64) -> f64) {
        let adjustment = self.imp().scrolled.vadjustment();
        adjustment.set_value(adjustment.value() + rows(adjustment.page_size()));
    }

    fn watch_terminal(&self) {
        let vte = self.vte();
        vte.connect_child_exited(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_, status| pane.child_exited(status)
        ));
        vte.connect_window_title_changed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.queue_title_update()
        ));
        vte.connect_current_directory_uri_changed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.location_reported()
        ));
        // Follows the size in ${columns} and ${rows}: the page size is in rows,
        // and a change in width always reconfigures the adjustment.
        self.imp()
            .scrolled
            .vadjustment()
            .connect_changed(glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |_| pane.queue_title_update()
            ));
        self.imp()
            .scrolled
            .vadjustment()
            .connect_value_changed(glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |_| {
                    if pane.is_at_bottom() {
                        pane.imp().new_output_icon.set_visible(false);
                    }
                }
            ));
        vte.connect_contents_changed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.output_changed()
        ));
        vte.connect_selection_changed(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.selection_changed()
        ));
    }

    /// Shows that there is something new below the visible part.
    fn output_changed(&self) {
        let below = !self.is_at_bottom();
        self.imp().new_output_icon.set_visible(below);
        if self.update_screen() {
            self.follow_rows();
            self.check_triggers();
        }
        self.follow_background();
        self.watch_silence();
        self.check_process_later();
        self.check_configuration_later();
        if let Some(session) = self.session() {
            session.output_changed();
        }
    }

    fn is_at_bottom(&self) -> bool {
        let adjustment = self.imp().scrolled.vadjustment();
        adjustment.value() + adjustment.page_size() >= adjustment.upper() - 0.5
    }

    fn spawn(&self) {
        let imp = self.imp();
        let uuid = self.uuid();
        let mut directory = imp.initial_directory.borrow().clone();
        if !host::is_dir(&directory) {
            directory = glib::home_dir();
        }
        let launch = match spawn::launch(&self.profile(), imp.command.borrow().as_deref()) {
            Ok(launch) => launch,
            Err(error) => return self.spawn_failed(&error),
        };
        let quake = self.window().is_some_and(|w| w.is_quake());
        let mut environment = spawn::environment(uuid, &directory, quake);
        environment.extend(launch.environment);
        if host::is_sandboxed() {
            return self.spawn_on_host(&directory, &launch.argv, &environment);
        }
        let argv: Vec<&str> = launch.argv.iter().map(String::as_str).collect();
        let environment: Vec<&str> = environment.iter().map(String::as_str).collect();
        self.vte().spawn_async(
            vte4::PtyFlags::DEFAULT,
            directory.to_str(),
            &argv,
            &environment,
            launch.flags,
            || {},
            -1,
            None::<&gio::Cancellable>,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |result| match result {
                    Ok(pid) => pane.imp().child_pid.set(Some(pid.0)),
                    Err(error) => pane.spawn_failed(&error),
                }
            ),
        );
    }

    /// VTE can only start programs inside of the sandbox.
    fn spawn_on_host(&self, directory: &Path, argv: &[String], environment: &[String]) {
        let flags = vte4::PtyFlags::DEFAULT;
        let pty = match vte4::Pty::new_sync(flags, gio::Cancellable::NONE) {
            Ok(pty) => pty,
            Err(error) => return self.spawn_failed(&error),
        };
        self.vte().set_pty(Some(&pty));
        host::spawn(
            &pty,
            directory,
            argv,
            environment,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |result| match result {
                    Ok(pid) => pane.imp().child_pid.set(Some(pid)),
                    Err(error) => pane.spawn_failed(&error),
                }
            ),
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |status| pane.child_exited(status)
            ),
        );
    }

    fn spawn_failed(&self, error: &glib::Error) {
        glib::g_warning!("tilix-rs", "Could not start the child process: {error}");
        self.show_info_bar(&format!("Unexpected error occurred: {}", error.message()));
    }

    fn child_exited(&self, status: i32) {
        self.imp().child_pid.set(None);
        self.imp().command_running.take();
        match self.profile().string("exit-action").as_str() {
            "restart" => self.spawn(),
            "hold" => self.show_info_bar(&spawn::exit_message(status)),
            _ => {
                if let Some(session) = self.session() {
                    session.close_pane(self);
                }
            }
        }
    }

    /// Name of the program running in the foreground, unless it is the shell.
    pub fn running_process(&self) -> Option<String> {
        process::foreground(&self.vte().pty()?, self.imp().child_pid.get()?)
    }

    /// Shows a message over the terminal with a button to start it again.
    fn show_info_bar(&self, message: &str) {
        self.remove_info_bar();
        let label = gtk::Label::builder()
            .label(message)
            .wrap(true)
            .xalign(0.0)
            .hexpand(true)
            .build();
        let button = gtk::Button::with_label("Relaunch");
        let bar = gtk::Box::builder()
            .spacing(12)
            .valign(gtk::Align::Start)
            .css_classes(["tilix-infobar"])
            .build();
        bar.append(&label);
        bar.append(&button);
        button.connect_clicked(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| {
                pane.remove_info_bar();
                pane.spawn();
                pane.vte().grab_focus();
            }
        ));
        self.imp().overlay.add_overlay(&bar);
        self.imp().info_bar.replace(Some(bar));
        button.grab_focus();
    }

    fn remove_info_bar(&self) {
        if let Some(bar) = self.imp().info_bar.take() {
            self.imp().overlay.remove_overlay(&bar);
        }
    }

    /// Takes over directory and host that the shell reports through OSC 7.
    fn location_reported(&self) {
        let uri = self.vte().current_directory_uri();
        let place = uri.and_then(|uri| glib::filename_from_uri(&uri).ok());
        if let Some((directory, host)) = place {
            let host = host.unwrap_or_default();
            let changed = self.imp().location.borrow_mut().report(&host, directory);
            if changed {
                self.location_changed();
            }
        }
    }

    fn location_changed(&self) {
        self.queue_title_update();
        self.switch_profile();
    }

    /// The shell's directory if it is on this machine, else where it started.
    pub fn local_directory(&self) -> PathBuf {
        let location = self.imp().location.borrow();
        match location.local_directory() {
            Some(directory) => directory.to_owned(),
            None => self.imp().initial_directory.borrow().clone(),
        }
    }

    /// Value of a title variable that is about this terminal.
    pub fn variable(&self, name: &str) -> Option<String> {
        let vte = self.vte();
        let place = self.imp().location.borrow().current().clone();
        Some(match name {
            "title" => vte
                .window_title()
                .filter(|t| !t.is_empty())
                .map_or_else(|| "Terminal".to_owned(), Into::into),
            "iconTitle" => vte
                .property::<Option<String>>("icon-title")
                .unwrap_or_default(),
            "id" => self.number().to_string(),
            "directory" => place.directory.display().to_string(),
            "hostname" => place.host,
            // Only triggers can tell which user is logged in.
            "username" => place.user,
            "process" if !self.monitors_process() => "Not Enabled".to_owned(),
            "process" => {
                let name = self.imp().process_name.borrow().clone();
                name.unwrap_or_else(|| "Unknown".to_owned())
            }
            "columns" => vte.column_count().to_string(),
            "rows" => vte.row_count().to_string(),
            "status.readonly" => (!vte.is_input_enabled()).to_string(),
            "status.silence" => self.imp().monitor_silence.get().to_string(),
            "status.input-sync" => self.is_synchronized().to_string(),
            _ => return None,
        })
    }

    /// The title as shown, without markup.
    pub fn title(&self) -> glib::GString {
        self.imp().title_label.text()
    }

    /// Updates the title once things have settled. Changes come in bursts, some
    /// of them while GTK is laying out the window.
    pub(crate) fn queue_title_update(&self) {
        if self.imp().title_update_pending.replace(true) {
            return;
        }
        glib::idle_add_local_once(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move || {
                pane.imp().title_update_pending.set(false);
                pane.update_title();
            }
        ));
    }

    fn update_title(&self) {
        let custom = self.imp().title_override.borrow().clone();
        let template = custom.unwrap_or_else(|| self.profile().string("terminal-title").into());
        let markup = title::expand_markup(&template, |name| self.variable(name));
        let label = &self.imp().title_label;
        if gtk::pango::parse_markup(&markup, '\0').is_ok() {
            label.set_markup(&markup);
        } else {
            label.set_text(&title::expand(&template, |name| self.variable(name)));
        }
        self.update_backdrop();
        if let Some(session) = self.session() {
            session.title_changed();
        }
    }
}

fn show_preferences(page: Page) {
    let app = gio::Application::default().and_downcast::<gtk::Application>();
    if let Some(app) = app {
        prefs::show(&app, Some(page));
    }
}
