/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The application window. It holds one terminal until tiling arrives.

use std::cell::RefCell;
use std::path::PathBuf;

use gtk::prelude::*;
use gtk::subclass::prelude::*;

use crate::cli::Options;
use crate::profile;
use crate::terminal::TerminalPane;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Window {
        pub pane: RefCell<Option<TerminalPane>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Window {
        const NAME: &'static str = "TilixWindow";
        type Type = super::Window;
        type ParentType = gtk::ApplicationWindow;
    }

    impl ObjectImpl for Window {}
    impl WidgetImpl for Window {}
    impl WindowImpl for Window {}
    impl ApplicationWindowImpl for Window {}
}

glib::wrapper! {
    pub struct Window(ObjectSubclass<imp::Window>)
        @extends gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
            gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl Window {
    pub fn new(app: &gtk::Application, options: &Options) -> Self {
        let window: Self = glib::Object::builder().property("application", app).build();
        window.add_css_class("tilix-window");
        window.set_titlebar(Some(&header_bar()));

        let pane = TerminalPane::new(
            &profile::default_uuid(),
            options.working_directory.as_deref(),
            options.command.as_deref(),
        );
        // Shortcuts look for actions on the window, not on the focused widget.
        window.insert_action_group("terminal", Some(pane.actions()));
        pane.connect_close_request(glib::clone!(
            #[weak]
            window,
            move |_| window.close()
        ));
        pane.connect_title_changed(glib::clone!(
            #[weak]
            window,
            move |pane| window.set_title(Some(&pane.title()))
        ));
        window.set_title(Some(&pane.title()));
        window.set_child(Some(&pane));
        pane.grab_focus();
        window.imp().pane.replace(Some(pane));
        window
    }

    /// Where a new window opened from this one should start.
    pub fn local_directory(&self) -> Option<PathBuf> {
        let pane = self.imp().pane.borrow();
        pane.as_ref().map(TerminalPane::local_directory)
    }
}

fn header_bar() -> gtk::HeaderBar {
    let menu = gio::Menu::new();
    menu.append(Some("New Window"), Some("app.new-window"));
    menu.append(Some("About Tilix-rs"), Some("app.about"));
    let button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Menu")
        .menu_model(&menu)
        // Keeps the keyboard in the terminal when the button is clicked.
        .focus_on_click(false)
        .build();
    let header = gtk::HeaderBar::new();
    header.pack_end(&button);
    header
}
