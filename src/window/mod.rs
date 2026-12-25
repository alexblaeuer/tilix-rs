/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The application window with its sessions.

pub mod dialogs;
mod files;
mod quake;
mod sidebar;
mod tab_label;
mod title_editor;
mod x11;

use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;

use gio::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use self::dialogs::ProcessTree;
use self::sidebar::Sidebar;
use self::tab_label::TabLabel;
pub use self::x11::Offset;
use self::x11::X11Window;
use crate::cli::{Options, WindowState};
use crate::session::{Session, Side, TerminalRecord};
use crate::terminal::menus::return_focus;
use crate::terminal::{TerminalPane, dnd};
use crate::{profile, settings, thumbnail, title};

const APP_NAME: &str = "Tilix-rs";
const THUMBNAIL_SCALE: f32 = 0.25;
/// Values of `window-state`, which are the flags of GdkWindowState in GTK 3.
const STATE_MAXIMIZED: i32 = 1 << 2;
const STATE_FULLSCREEN: i32 = 1 << 4;
const WINDOW_STYLES: [&str; 4] = [
    "normal",
    "disable-csd",
    "disable-csd-hide-toolbar",
    "borderless",
];

type SessionHandler = Box<dyn Fn(&Window, &Session)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Window {
        pub notebook: gtk::Notebook,
        pub sidebar: OnceCell<Sidebar>,
        pub session_button: gtk::ToggleButton,
        pub session_label: gtk::Label,
        /// Notifications of the sessions that are not shown.
        pub message_count: gtk::Label,
        pub session_actions: gio::SimpleActionGroup,
        pub global: OnceCell<gio::Settings>,
        pub header: OnceCell<gtk::HeaderBar>,
        pub menu_button: gtk::MenuButton,
        pub update_pending: Cell<bool>,
        /// Set once the user agreed to close, so that nothing asks again.
        pub close_confirmed: Cell<bool>,
        /// Folder of the last session file that was opened or saved.
        pub last_folder: RefCell<Option<PathBuf>>,
        /// Replaces the title from the settings in this window.
        pub title_override: RefCell<Option<String>>,
        /// This is the window in quake mode.
        pub quake: Cell<bool>,
        /// It was in full screen when it was hidden.
        pub quake_fullscreen: Cell<bool>,
        /// `--minimize` applies only once.
        pub was_minimized: Cell<bool>,
        /// Counts how often it got or lost the focus.
        pub quake_focus_change: Cell<u32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Window {
        const NAME: &'static str = "TilixWindow";
        type Type = super::Window;
        type ParentType = gtk::ApplicationWindow;
    }

    impl ObjectImpl for Window {}
    impl WidgetImpl for Window {}
    impl WindowImpl for Window {
        fn close_request(&self) -> glib::Propagation {
            if self.close_confirmed.get() {
                return self.parent_close_request();
            }
            self.obj().confirm_close();
            glib::Propagation::Stop
        }
    }
    impl ApplicationWindowImpl for Window {}
}

glib::wrapper! {
    pub struct Window(ObjectSubclass<imp::Window>)
        @extends gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
            gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl Window {
    /// A window without sessions. The caller has to add one.
    fn empty(app: &gtk::Application, style: Option<&str>, quake: bool) -> Self {
        let window: Self = glib::Object::builder().property("application", app).build();
        window.add_css_class("tilix-window");
        // GTK would take F10 even without a menu bar. It belongs to the terminal,
        // unless `menu-accelerator-enabled` gives it to our menu.
        window.set_handle_menubar_accel(false);
        let _ = window.imp().global.set(settings::global());
        window.imp().quake.set(quake);
        if quake {
            window.set_up_quake();
        }
        window.build_ui(style);
        window.add_actions();
        window.watch_settings();
        window
    }

    pub fn new(app: &gtk::Application, options: &Options) -> Self {
        let window = Self::empty(app, options.window_style.as_deref(), options.quake);
        for file in &options.sessions {
            window.load_session(file);
        }
        if window.sessions().is_empty() {
            let session = Session::new(None, &options.terminal(profile::default_uuid));
            if let (Some(size), Some(pane)) = (options.geometry, session.active_pane()) {
                pane.set_grid_size(size.columns.into(), size.rows.into());
            }
            window.add_session(&session);
        }
        if !options.quake {
            window.set_initial_state(options);
        }
        if let Some((x, y)) = options.geometry.and_then(|g| g.position) {
            window.place_when_shown(x, y);
        }
        window
    }

    /// Moves the new window to a place on the screen. Only X11 can do that.
    fn place_when_shown(&self, x: Offset, y: Offset) {
        self.connect_map(move |window| {
            // Later, when the window has its size.
            glib::idle_add_local_once(glib::clone!(
                #[weak]
                window,
                move || {
                    if let Some(x11) = X11Window::new(&window) {
                        x11.move_to_offsets(x, y);
                    }
                }
            ));
        });
    }

    fn set_initial_state(&self, options: &Options) {
        let global = self.global();
        let state = if options.geometry.is_none() && global.boolean("window-save-state") {
            global.int("window-state")
        } else {
            0
        };
        let saved = if state & STATE_MAXIMIZED != 0 {
            Some(WindowState::Maximized)
        } else if state & STATE_FULLSCREEN != 0 {
            Some(WindowState::Fullscreen)
        } else {
            None
        };
        match options.window_state.or(saved) {
            Some(WindowState::Maximized) => self.maximize(),
            // Only a window that is there can be minimized, and showing it undoes that.
            Some(WindowState::Minimized) => {
                self.connect_map(|window| {
                    if !window.imp().was_minimized.replace(true) {
                        glib::idle_add_local_once(glib::clone!(
                            #[weak]
                            window,
                            move || window.minimize()
                        ));
                    }
                });
            }
            Some(WindowState::Fullscreen) => self.fullscreen(),
            None => {}
        }
    }

    fn save_state(&self) {
        if self.is_quake() || !self.is_mapped() || !self.global().boolean("window-save-state") {
            return;
        }
        let mut state = 0;
        if self.is_maximized() {
            state |= STATE_MAXIMIZED;
        }
        if self.is_fullscreen() {
            state |= STATE_FULLSCREEN;
        }
        if let Err(error) = self.global().set_int("window-state", state) {
            glib::g_warning!("tilix-rs", "Could not save the window state: {error}");
        }
    }

    fn global(&self) -> &gio::Settings {
        self.imp().global.get().expect("set in empty()")
    }

    fn sidebar(&self) -> &Sidebar {
        self.imp().sidebar.get().expect("set in build_ui()")
    }

    // Construction

    fn build_ui(&self, style: Option<&str>) {
        let imp = self.imp();
        let header = self.header_bar();

        let notebook = &imp.notebook;
        notebook.set_scrollable(true);
        notebook.set_show_border(false);
        notebook.connect_switch_page(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, page, _| {
                // The old page is still visible here: the last chance for a picture.
                if let Some(old) = window.current_session() {
                    old.set_thumbnail(thumbnail::capture(&old, THUMBNAIL_SCALE));
                }
                if let Some(new) = page.downcast_ref::<Session>() {
                    new.shown();
                    window.session_shown(new);
                }
            }
        ));
        notebook.connect_page_added(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, _, _| window.update_tab_bar()
        ));
        notebook.connect_page_removed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, _, _| {
                window.update_tab_bar();
                // Later, since the session may be on its way to another place.
                glib::idle_add_local_once(move || window.close_if_empty());
            }
        ));
        notebook.connect_page_reordered(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, _, _| window.queue_update()
        ));

        let sidebar = Sidebar::new(self);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(notebook));
        overlay.add_overlay(&sidebar);
        self.apply_style(style, &header, &overlay);
        let _ = imp.header.set(header);
        let _ = imp.sidebar.set(sidebar);

        // Takes what is dropped beside the terminals. Without this it would count
        // as dropped outside and be detached.
        let target = dnd::drop_target();
        target.connect_drop(glib::clone!(
            #[weak(rename_to = window)]
            self,
            #[upgrade_or]
            false,
            move |_, value, _, _| {
                if let Ok(session) = value.get::<Session>() {
                    window.attach_session(&session);
                }
                true
            }
        ));
        self.add_controller(target);
    }

    /// Puts the header bar in its place. As in Tilix the style of a window does
    /// not change while it is open.
    fn apply_style(&self, style: Option<&str>, header: &gtk::HeaderBar, content: &gtk::Overlay) {
        let style = style.filter(|name| {
            let known = WINDOW_STYLES.contains(name);
            if !known {
                glib::g_warning!("tilix-rs", "'{name}' is not a window style");
            }
            known
        });
        let style = style.map_or_else(|| self.global().string("window-style"), Into::into);
        let quake = self.is_quake();
        if style == "normal" && !quake {
            self.set_titlebar(Some(header));
            self.set_child(Some(content));
            return;
        }
        header.add_css_class("tilix-embedded-headerbar");
        header.set_show_title_buttons(false);
        // The title is in the frame that the desktop draws.
        header.set_title_widget(Some(&gtk::Label::new(None)));
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        if quake {
            header.set_visible(!self.global().boolean("quake-hide-headerbar"));
            column.add_css_class("tilix-quake-frame");
        } else {
            header.set_visible(style == "disable-csd");
            self.set_decorated(style != "borderless");
        }
        content.set_vexpand(true);
        column.append(header);
        column.append(content);
        self.set_child(Some(&column));
    }

    /// Height the header bar adds to that of a session.
    fn header_height(&self) -> i32 {
        let header = self.imp().header.get().filter(|h| h.get_visible());
        header.map_or(0, |h| h.measure(gtk::Orientation::Vertical, -1).1)
    }

    fn header_bar(&self) -> gtk::HeaderBar {
        let imp = self.imp();
        let button = |icon: &str, tooltip: &str, action: &str| {
            gtk::Button::builder()
                .icon_name(icon)
                .tooltip_text(tooltip)
                .action_name(action)
                // Keeps the keyboard in the terminal.
                .focus_on_click(false)
                .build()
        };
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.append(&imp.session_label);
        imp.message_count.add_css_class("tilix-count");
        content.append(&imp.message_count);
        content.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
        imp.session_button.set_child(Some(&content));
        imp.session_button
            .set_tooltip_text(Some("View session sidebar"));
        imp.session_button.set_focus_on_click(false);
        imp.session_button.set_action_name(Some("win.view-sidebar"));
        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
        );
        scroll.connect_scroll(glib::clone!(
            #[weak(rename_to = window)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, _, dy| {
                window.show_relative(if dy < 0.0 { -1 } else { 1 });
                glib::Propagation::Stop
            }
        ));
        imp.session_button.add_controller(scroll);

        let sessions = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        sessions.add_css_class("linked");
        sessions.append(&imp.session_button);
        sessions.append(&button(
            "list-add-symbolic",
            "Create a new session",
            "app.new-session",
        ));

        let menu = gio::Menu::new();
        for section in [
            &[("New Window", "app.new-window")][..],
            &[
                ("Open…", "session.open"),
                ("Save", "session.save"),
                ("Save As…", "session.save-as"),
            ],
            &[
                ("Name…", "session.name"),
                ("Synchronize Input", "session.synchronize-input"),
                ("Detach Terminal", "session.detach-terminal"),
            ],
            &[
                ("Preferences", "app.preferences"),
                ("Keyboard Shortcuts", "app.shortcuts"),
                ("About Tilix-rs", "app.about"),
            ],
        ] {
            let items = gio::Menu::new();
            for (label, action) in section {
                items.append(Some(label), Some(action));
            }
            menu.append_section(None, &items);
        }
        imp.menu_button.set_icon_name("open-menu-symbolic");
        imp.menu_button.set_tooltip_text(Some("Menu"));
        imp.menu_button.set_menu_model(Some(&menu));
        imp.menu_button.set_focus_on_click(false);
        return_focus(
            &imp.menu_button,
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                move || window.focus_terminal()
            ),
        );

        let header = gtk::HeaderBar::new();
        header.pack_start(&sessions);
        header.pack_start(&button(
            "tilix-add-horizontal-symbolic",
            "Add terminal right",
            "session.add-right",
        ));
        header.pack_start(&button(
            "tilix-add-vertical-symbolic",
            "Add terminal down",
            "session.add-down",
        ));
        header.pack_end(&imp.menu_button);
        let find = gtk::ToggleButton::builder()
            .icon_name("edit-find-symbolic")
            .tooltip_text("Find text in terminal")
            .action_name("terminal.toggle-find")
            .focus_on_click(false)
            .build();
        header.pack_end(&find);
        header.set_title_widget(Some(&self.title_editor()));
        header
    }

    fn add_actions(&self) {
        let window = |name: &str, run: Box<dyn Fn(&Window)>| {
            self.add_action(&self.new_action(name, run));
        };
        window("menu", Box::new(|w| w.imp().menu_button.popup()));
        window("view-session-switcher", Box::new(|w| w.open_sidebar()));
        window("switch-to-next-session", Box::new(|w| w.show_relative(1)));
        window(
            "switch-to-previous-session",
            Box::new(|w| w.show_relative(-1)),
        );
        window("reorder-next-session", Box::new(|w| w.reorder_current(1)));
        window(
            "reorder-previous-session",
            Box::new(|w| w.reorder_current(-1)),
        );
        window(
            "fullscreen",
            Box::new(|w| w.set_fullscreened(!w.is_fullscreen())),
        );
        for digit in 0..10 {
            window(
                &format!("switch-to-session-{digit}"),
                Box::new(move |w| {
                    let index = number_from_digit(digit) - 1;
                    if let Some(session) = w.sessions().get(index) {
                        w.show_session(session);
                    }
                }),
            );
        }
        // Has a state so that the header bar button shows whether it is open.
        let view = gio::SimpleAction::new_stateful("view-sidebar", None, &false.to_variant());
        view.connect_activate(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, _| {
                if window.sidebar().is_open() {
                    window.sidebar().close();
                } else {
                    window.open_sidebar();
                }
            }
        ));
        self.add_action(&view);

        let actions = &self.imp().session_actions;
        let session = |name: &str, run: SessionHandler| {
            let run: Box<dyn Fn(&Window)> = Box::new(move |window| {
                if let Some(session) = window.current_session() {
                    run(window, &session);
                }
            });
            actions.add_action(&self.new_action(name, run));
        };
        session("add-right", Box::new(|_, s| s.split(Side::Right)));
        session("add-down", Box::new(|_, s| s.split(Side::Down)));
        session("add-auto", Box::new(|_, s| s.split_auto()));
        session("close", Box::new(|w, s| w.confirm_close_session(s)));
        session("name", Box::new(|w, s| w.ask_session_name(s)));
        session("open", Box::new(|w, _| w.ask_files_to_open()));
        session("save", Box::new(|w, s| w.save_session(s)));
        session("save-as", Box::new(|w, s| w.ask_file_to_save(s)));
        session(
            "switch-to-next-terminal",
            Box::new(|_, s| s.focus_relative(1)),
        );
        session(
            "switch-to-previous-terminal",
            Box::new(|_, s| s.focus_relative(-1)),
        );
        session(
            "detach-terminal",
            Box::new(|_, s| {
                if let Some(pane) = s.active_pane() {
                    pane.detach();
                }
            }),
        );
        for digit in 0..10 {
            session(
                &format!("switch-to-terminal-{digit}"),
                Box::new(move |_, s| s.focus_number(number_from_digit(digit))),
            );
        }
        for name in ["up", "down", "left", "right"] {
            let side = Side::from_name(name).expect("one of the four names");
            session(
                &format!("switch-to-terminal-{name}"),
                Box::new(move |_, s| s.focus_direction(side)),
            );
            session(
                &format!("resize-terminal-{name}"),
                Box::new(move |_, s| s.resize_active(side)),
            );
        }
        // The state follows the current session, see `update`.
        let synchronize =
            gio::SimpleAction::new_stateful("synchronize-input", None, &false.to_variant());
        synchronize.connect_activate(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, _| {
                if let Some(session) = window.current_session() {
                    session.set_synchronized(!session.is_synchronized());
                }
            }
        ));
        actions.add_action(&synchronize);
        self.insert_action_group("session", Some(actions));
    }

    fn new_action(&self, name: &str, run: Box<dyn Fn(&Window)>) -> gio::SimpleAction {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, _| run(&window)
        ));
        action
    }

    fn watch_settings(&self) {
        self.global().connect_changed(
            None,
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                move |_, key| match key {
                    "use-tabs" | "tab-position" | "sidebar-on-right" | "enable-transparency" =>
                        window.apply_settings(),
                    "app-title" => window.queue_update(),
                    _ if window.is_quake() && key.starts_with("quake-") =>
                        window.quake_setting_changed(key),
                    _ => {}
                }
            ),
        );
        for property in ["maximized", "fullscreened"] {
            self.connect_notify_local(Some(property), |window, _| window.save_state());
        }
        self.connect_is_active_notify(|window| {
            if let Some(session) = window.current_session() {
                window.withdraw_notifications(&session);
            }
        });
        self.apply_settings();
    }

    fn apply_settings(&self) {
        let global = self.global();
        let position = if self.is_quake() {
            "quake-tab-position"
        } else {
            "tab-position"
        };
        self.imp()
            .notebook
            .set_tab_pos(match global.string(position).as_str() {
                "left" => gtk::PositionType::Left,
                "right" => gtk::PositionType::Right,
                "bottom" => gtk::PositionType::Bottom,
                _ => gtk::PositionType::Top,
            });
        if global.boolean("enable-transparency") {
            self.remove_css_class("opaque");
        } else {
            self.add_css_class("opaque");
        }
        let tabs = self.uses_tabs();
        self.imp().session_button.set_visible(!tabs);
        if tabs && self.sidebar().is_open() {
            self.sidebar().close();
        }
        self.sidebar()
            .set_on_right(global.boolean("sidebar-on-right"));
        self.update_tab_bar();
    }

    fn uses_tabs(&self) -> bool {
        self.global().boolean("use-tabs")
    }

    fn update_tab_bar(&self) {
        let notebook = &self.imp().notebook;
        notebook.set_show_tabs(self.uses_tabs() && notebook.n_pages() > 1);
        self.queue_update();
    }

    // Titles and state

    /// Refreshes titles and buttons once the current burst of changes is over.
    pub fn queue_update(&self) {
        if self.imp().update_pending.replace(true) {
            return;
        }
        glib::idle_add_local_once(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move || {
                window.imp().update_pending.set(false);
                window.update();
            }
        ));
    }

    fn update(&self) {
        let imp = self.imp();
        let sessions = self.sessions();
        let number = self.current_number().unwrap_or(0);
        imp.session_label
            .set_text(&format!("{number} / {}", sessions.len()));
        for session in &sessions {
            let label = imp.notebook.tab_label(session);
            if let Some(label) = label.and_downcast::<TabLabel>() {
                label.update();
            }
        }
        self.sidebar().update();
        let messages: Vec<String> = sessions.iter().flat_map(Session::messages).collect();
        show_count(&imp.message_count, &messages);

        let Some(session) = self.current_session() else {
            return;
        };
        let title = title::expand(&self.title_template(), |name| match name {
            "appName" => Some(APP_NAME.to_owned()),
            "sessionName" => Some(session.display_name()),
            "sessionNumber" => Some(number.to_string()),
            "sessionCount" => Some(sessions.len().to_string()),
            _ => session.variable(name),
        });
        self.set_title(Some(&title));

        let synchronize = imp.session_actions.lookup_action("synchronize-input");
        if let Some(action) = synchronize.and_downcast::<gio::SimpleAction>() {
            action.set_state(&session.is_synchronized().to_variant());
        }
        let split = !session.is_maximized();
        let detach = session.panes().len() > 1 || sessions.len() > 1;
        for (name, enabled) in [
            ("add-right", split),
            ("add-down", split),
            ("detach-terminal", detach),
        ] {
            let action = imp.session_actions.lookup_action(name);
            if let Some(action) = action.and_downcast::<gio::SimpleAction>() {
                action.set_enabled(enabled);
            }
        }
    }

    // Sessions

    pub fn sessions(&self) -> Vec<Session> {
        let notebook = &self.imp().notebook;
        (0..notebook.n_pages())
            .filter_map(|i| notebook.nth_page(Some(i)).and_downcast())
            .collect()
    }

    pub fn current_session(&self) -> Option<Session> {
        let notebook = &self.imp().notebook;
        notebook.nth_page(notebook.current_page()).and_downcast()
    }

    fn current_number(&self) -> Option<u32> {
        self.imp().notebook.current_page().map(|index| index + 1)
    }

    pub fn active_pane(&self) -> Option<TerminalPane> {
        self.current_session()?.active_pane()
    }

    /// Where a new window opened from this one should start.
    pub fn local_directory(&self) -> Option<PathBuf> {
        Some(self.active_pane()?.local_directory())
    }

    pub fn add_session(&self, session: &Session) {
        let notebook = &self.imp().notebook;
        let index = notebook.append_page(session, Some(&TabLabel::new(session)));
        notebook.set_current_page(Some(index));
        session.grab_focus();
    }

    /// Creates a session like the active terminal, asking for details if the
    /// settings say so.
    pub fn new_session(&self) {
        let options = Options {
            working_directory: self.local_directory(),
            ..Options::default()
        };
        self.open_session(&options);
    }

    fn active_profile(&self) -> String {
        self.active_pane()
            .map_or_else(profile::default_uuid, |pane| pane.profile_uuid())
    }

    /// Adds what another launch of the app asked for beside the active terminal.
    pub fn open_split(&self, options: &Options, side: Side) {
        if let Some(session) = self.current_session() {
            session.split_with(&options.terminal(|| self.active_profile()), side);
        }
    }

    pub fn focus_terminal(&self) {
        if let Some(session) = self.current_session() {
            session.grab_focus();
        }
    }

    /// Adds a session with a terminal as the options describe it.
    pub fn open_session(&self, options: &Options) {
        if self.sidebar().is_open() {
            self.sidebar().close();
        }
        let terminal = options.terminal(|| self.active_profile());
        if !self.global().boolean("prompt-on-new-session") {
            return self.add_session(&Session::new(None, &terminal));
        }
        let default_name = self.global().string("session-name");
        let profile = terminal.profile.clone();
        dialogs::new_session(
            self,
            &default_name.clone(),
            &profile,
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                move |name, profile| {
                    let name = (!name.is_empty() && default_name != name).then(|| name.to_owned());
                    let terminal = TerminalRecord {
                        profile: profile.to_owned(),
                        ..terminal.clone()
                    };
                    window.add_session(&Session::new(name, &terminal));
                }
            ),
        );
    }

    pub fn show_session(&self, session: &Session) {
        let notebook = &self.imp().notebook;
        notebook.set_current_page(notebook.page_num(session));
        session.grab_focus();
    }

    fn show_relative(&self, offset: i32) {
        let notebook = &self.imp().notebook;
        let count = notebook.n_pages() as i32;
        if let Some(current) = notebook.current_page()
            && let Some(next) =
                notebook.nth_page(Some((current as i32 + offset).rem_euclid(count) as u32))
            && let Some(session) = next.downcast_ref()
        {
            self.show_session(session);
        }
    }

    /// Moves the current session by one place. As in Tilix it goes from the
    /// first place to the last, but stops at the end.
    fn reorder_current(&self, offset: i32) {
        let notebook = &self.imp().notebook;
        if let (Some(session), Some(index)) = (self.current_session(), notebook.current_page()) {
            let last = notebook.n_pages() - 1;
            let target = if offset < 0 {
                index.checked_sub(1).unwrap_or(last)
            } else {
                (index + 1).min(last)
            };
            notebook.reorder_child(&session, Some(target));
        }
    }

    /// Gives the pane that belongs to a newly shown session the shortcuts and
    /// the focus. The page itself is only mapped after this signal.
    fn session_shown(&self, session: &Session) {
        self.withdraw_notifications(session);
        if let Some(pane) = session.active_pane() {
            self.pane_focused(&pane);
        }
        if !self.sidebar().is_open() {
            glib::idle_add_local_once(glib::clone!(
                #[weak]
                session,
                move || {
                    if session.is_mapped() {
                        session.grab_focus();
                    }
                }
            ));
        }
    }

    pub fn pane_focused(&self, pane: &TerminalPane) {
        // Shortcuts look for actions on the window, not on the focused widget.
        self.insert_action_group("terminal", Some(pane.actions()));
        self.queue_update();
    }

    /// Tells the user something about a terminal: through the desktop if this window
    /// is not in use, and on the session if another one is shown.
    pub fn notify_user(&self, session: &Session, pane: &TerminalPane, summary: &str, body: &str) {
        if !self.is_active()
            && self.global().boolean("notify-on-process-complete")
            && let Some(app) = self.app()
        {
            let notification = gio::Notification::new(summary);
            notification.set_body(Some(body));
            notification.set_default_action_and_target_value(
                "app.activate-terminal",
                Some(&pane.uuid().to_variant()),
            );
            app.send_notification(Some(pane.uuid()), &notification);
        }
        if self.current_session().as_ref() != Some(session) {
            session.add_message(body);
        }
    }

    /// Takes back what the desktop shows about a session the user is looking at.
    fn withdraw_notifications(&self, session: &Session) {
        if let Some(app) = self.app().filter(|_| self.is_active()) {
            for pane in session.panes() {
                app.withdraw_notification(pane.uuid());
            }
        }
    }

    pub fn ask_session_name(&self, session: &Session) {
        dialogs::session_name(
            self,
            &session.name_template(),
            glib::clone!(
                #[weak]
                session,
                move |name| session.rename(name)
            ),
        );
    }

    /// Removes a session without asking. An empty window closes itself.
    pub fn remove_session(&self, session: &Session) {
        let notebook = &self.imp().notebook;
        notebook.remove_page(notebook.page_num(session));
    }

    pub fn confirm_close_session(&self, session: &Session) {
        let Some(processes) = session.running_processes() else {
            return self.remove_session(session);
        };
        dialogs::confirm_processes(
            Some(self),
            "Close Session",
            &[processes],
            glib::clone!(
                #[weak]
                session,
                move || {
                    if let Some(window) = session.window() {
                        window.remove_session(&session);
                    }
                }
            ),
        );
    }

    fn close_if_empty(&self) {
        if self.imp().notebook.n_pages() > 0 || self.imp().close_confirmed.get() {
            return;
        }
        if self.global().boolean("close-with-last-session") {
            self.close_now();
        } else {
            self.new_session();
        }
    }

    // Moving sessions

    /// Takes a session from another window.
    pub fn attach_session(&self, session: &Session) {
        let Some(source) = session.window() else {
            return;
        };
        if source != *self {
            source.remove_session(session);
            self.add_session(session);
        }
    }

    /// Puts a session in the place of another one in this window.
    pub fn move_session_to(&self, session: &Session, place: &Session) {
        self.attach_session(session);
        let notebook = &self.imp().notebook;
        notebook.reorder_child(session, notebook.page_num(place));
        self.queue_update();
    }

    /// Moves a session to a new window, unless it is the only one here.
    pub fn detach_session(&self, session: &Session) {
        if self.imp().notebook.n_pages() > 1 {
            session.set_thumbnail(thumbnail::capture(session, THUMBNAIL_SCALE));
            self.remove_session(session);
            self.open_in_new_window(session);
        }
    }

    pub fn open_in_new_window(&self, session: &Session) {
        let Some(app) = self.app() else { return };
        let window = Window::empty(&app, None, false);
        window.add_session(session);
        window.present();
    }

    fn app(&self) -> Option<gtk::Application> {
        self.application()
    }

    // Sidebar

    fn open_sidebar(&self) {
        if !self.uses_tabs() && !self.sidebar().is_open() {
            self.sidebar().open();
            self.set_sidebar_state(true);
        }
    }

    /// Called by the sidebar, which also closes itself.
    fn sidebar_closed(&self) {
        self.set_sidebar_state(false);
        if let Some(session) = self.current_session() {
            session.grab_focus();
        }
    }

    fn set_sidebar_state(&self, open: bool) {
        let action = self.lookup_action("view-sidebar");
        if let Some(action) = action.and_downcast::<gio::SimpleAction>() {
            action.set_state(&open.to_variant());
        }
    }

    // Closing

    /// Everything running in this window, or None if there are only shells.
    pub fn running_processes(&self) -> Option<ProcessTree> {
        let sessions = self.sessions();
        let children: Vec<ProcessTree> = sessions
            .iter()
            .filter_map(Session::running_processes)
            .collect();
        (!children.is_empty()).then(|| ProcessTree {
            label: format!("Window ({})", self.title().unwrap_or_default()),
            children,
        })
    }

    fn confirm_close(&self) {
        let close = glib::clone!(
            #[weak(rename_to = window)]
            self,
            move || window.close_now()
        );
        if let Some(processes) = self.running_processes() {
            dialogs::confirm_processes(Some(self), "Close Window", &[processes], close);
        } else if self.imp().notebook.n_pages() > 1 {
            dialogs::confirm_sessions(self, close);
        } else {
            close();
        }
    }

    /// Closes the window without asking.
    pub fn close_now(&self) {
        self.imp().close_confirmed.set(true);
        self.close();
    }
}

/// Shows how many notifications there are, with their texts as the tooltip.
fn show_count(label: &gtk::Label, messages: &[String]) {
    label.set_valign(gtk::Align::Center);
    label.set_visible(!messages.is_empty());
    label.set_text(&messages.len().to_string());
    label.set_tooltip_text(Some(&messages.join("\n\n")));
}

/// Shortcuts count from 1, and 0 stands for the tenth.
fn number_from_digit(digit: usize) -> usize {
    if digit == 0 { 10 } else { digit }
}
