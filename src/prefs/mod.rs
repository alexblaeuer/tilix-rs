/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The preferences window.

mod bookmarks;
mod form;
mod lists;
mod pages;
mod profile_editor;
mod shortcuts;
pub mod title_entry;

use std::cell::{OnceCell, RefCell};

use gio::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use self::form::report;
pub use self::shortcuts::show_overview;
use crate::window::dialogs;
use crate::{profile, settings};

const SHORTCUTS: &str = "Shortcuts";
const ENCODING: &str = "Encoding";
/// Name of the stack page with the profile editor.
const PROFILE: &str = "Profile";

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Preferences {
        pub list: gtk::ListBox,
        pub stack: gtk::Stack,
        /// Pages of the application, in the order of their rows.
        pub pages: RefCell<Vec<&'static str>>,
        /// UUID, row and name label of each profile, in the order of the rows.
        pub profiles: RefCell<Vec<(String, gtk::ListBoxRow, gtk::Label)>>,
        /// Profile in the editor.
        pub shown_profile: RefCell<Option<String>>,
        pub remove: gtk::Button,
        pub search: gtk::ToggleButton,
        pub actions: gio::SimpleActionGroup,
        pub global: OnceCell<gio::Settings>,
        pub profile_list: OnceCell<gio::Settings>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Preferences {
        const NAME: &'static str = "TilixPreferences";
        type Type = super::Preferences;
        type ParentType = gtk::Window;
    }

    impl ObjectImpl for Preferences {}
    impl WidgetImpl for Preferences {}
    impl WindowImpl for Preferences {}
}

glib::wrapper! {
    pub struct Preferences(ObjectSubclass<imp::Preferences>)
        @extends gtk::Window, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Native,
            gtk::Root, gtk::ShortcutManager;
}

/// A place in the preferences.
pub enum Page<'a> {
    Encoding,
    /// The profile with this UUID.
    Profile(&'a str),
}

/// The window with the preferences, if it is open.
pub fn window(app: &gtk::Application) -> Option<Preferences> {
    let mut windows = app.windows().into_iter();
    windows.find_map(|w| w.downcast::<Preferences>().ok())
}

/// Shows the preferences, on a certain page if one is given.
pub fn show(app: &gtk::Application, page: Option<Page>) {
    let window = window(app).unwrap_or_else(|| Preferences::new(app));
    match page {
        Some(Page::Profile(uuid)) => {
            window.select_profile(uuid);
        }
        Some(Page::Encoding) => window.select_page(ENCODING),
        None => {}
    }
    window.present();
}

impl Preferences {
    fn new(app: &gtk::Application) -> Self {
        let window: Self = glib::Object::builder()
            .property("application", app)
            .property("default-width", 940)
            .property("default-height", 720)
            .build();
        let imp = window.imp();
        let _ = imp.global.set(settings::global());
        let _ = imp.profile_list.set(settings::profile_list());
        window.add_actions();
        window.build_ui();
        window.imp().profile_list().connect_changed(
            None,
            glib::clone!(
                #[weak]
                window,
                move |_, _| window.load_profiles()
            ),
        );
        window.load_profiles();
        imp.list.select_row(imp.list.row_at_index(0).as_ref());
        window
    }

    fn build_ui(&self) {
        let imp = self.imp();
        let header = gtk::HeaderBar::new();
        imp.search.set_icon_name("system-search-symbolic");
        imp.search.set_tooltip_text(Some("Search shortcuts"));
        header.pack_end(&imp.search);
        self.set_titlebar(Some(&header));

        imp.list.set_selection_mode(gtk::SelectionMode::Browse);
        imp.list.add_css_class("navigation-sidebar");
        imp.list.connect_row_selected(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, row| {
                if let Some(row) = row {
                    window.show_row(row);
                }
            }
        ));
        self.add_pages();

        let add = gtk::Button::builder()
            .icon_name("list-add-symbolic")
            .tooltip_text("Add profile")
            .action_name("profile.add")
            .build();
        imp.remove.set_icon_name("list-remove-symbolic");
        imp.remove.set_tooltip_text(Some("Delete profile"));
        let buttons = gtk::Box::builder()
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .margin_end(6)
            .css_classes(["linked"])
            .build();
        buttons.append(&add);
        buttons.append(&imp.remove);

        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&imp.list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .width_request(220)
            .build();
        side.append(&scrolled);
        side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        side.append(&buttons);
        imp.stack.set_hexpand(true);
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        content.append(&side);
        content.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        content.append(&imp.stack);
        self.set_child(Some(&content));
        self.add_css_class("tilix-preferences");
    }

    fn add_pages(&self) {
        let imp = self.imp();
        let global = imp.global();
        let wayland = WidgetExt::display(self).backend().is_wayland();
        let (shortcuts, search) = shortcuts::page(global);
        imp.search
            .bind_property("active", &search, "search-mode-enabled")
            .bidirectional()
            .build();
        for (name, page) in [
            ("Global", pages::global(global).upcast::<gtk::Widget>()),
            ("Appearance", pages::appearance(global).upcast()),
            ("Quake", pages::quake(global, wayland).upcast()),
            ("Bookmarks", bookmarks::page().upcast()),
            (SHORTCUTS, shortcuts.upcast()),
            (ENCODING, pages::encoding(global).upcast()),
            ("Advanced", pages::advanced(global).upcast()),
        ] {
            imp.stack.add_named(&page, Some(name));
            let label = gtk::Label::builder().label(name).xalign(0.0).build();
            imp.list.append(&label);
            imp.pages.borrow_mut().push(name);
        }
        let title = gtk::Label::builder()
            .label("Profiles")
            .xalign(0.0)
            .css_classes(["heading", "dim-label"])
            .build();
        let row = gtk::ListBoxRow::builder()
            .child(&title)
            .selectable(false)
            .focusable(false)
            .activatable(false)
            .build();
        imp.list.append(&row);
    }

    fn add_actions(&self) {
        let actions = &self.imp().actions;
        let add = |name: &str, run: fn(&Self, &str)| {
            let action = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
            action.connect_activate(glib::clone!(
                #[weak(rename_to = window)]
                self,
                move |_, uuid| {
                    if let Some(uuid) = uuid.and_then(|v| v.str()) {
                        run(&window, uuid);
                    }
                }
            ));
            actions.add_action(&action);
        };
        add("delete", |window, uuid| window.confirm_delete(uuid));
        add("clone", |window, uuid| {
            window.created(profile::duplicate(uuid));
        });

        let new = gio::SimpleAction::new("add", None);
        new.connect_activate(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_, _| window.created(profile::create(profile::NEW_NAME))
        ));
        actions.add_action(&new);

        // The menu shows this one as a mark at the profile that is the default.
        let current = profile::default_uuid().to_variant();
        let default = gio::SimpleAction::new_stateful("default", Some(current.type_()), &current);
        default.connect_activate(|_, uuid| {
            if let Some(uuid) = uuid.and_then(|v| v.str()) {
                report(profile::set_default(uuid));
            }
        });
        actions.add_action(&default);
        self.insert_action_group("profile", Some(actions));

        self.imp().remove.connect_clicked(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| {
                let shown = window.imp().shown_profile.borrow().clone();
                if let Some(uuid) = shown {
                    window.confirm_delete(&uuid);
                }
            }
        ));
    }

    // Profiles

    /// Lists the profiles again and keeps the selection where it was.
    fn load_profiles(&self) {
        let imp = self.imp();
        let default = profile::default_uuid();
        if let Some(action) = imp.actions.lookup_action("default") {
            action.change_state(&default.to_variant());
        }
        let old = imp.profiles.take();
        let selected = imp.list.selected_row();
        let selected = old
            .iter()
            .position(|(_, row, _)| Some(row) == selected.as_ref())
            .map(|index| (index, old[index].0.clone()));
        for (_, row, _) in &old {
            imp.list.remove(row);
        }
        let profiles = profile::all();
        if let Some(action) = imp.actions.lookup_action("delete") {
            let action = action.downcast::<gio::SimpleAction>();
            action
                .expect("made in add_actions()")
                .set_enabled(profiles.len() > 1);
        }
        for profile in profiles {
            let (row, label) = self.profile_row(&profile.uuid, profile.uuid == default);
            imp.list.append(&row);
            imp.profiles.borrow_mut().push((profile.uuid, row, label));
        }
        if let Some((index, uuid)) = selected
            && !self.select_profile(&uuid)
        {
            // It was deleted: go to the one before it.
            let row = imp.profiles.borrow();
            let row = row.get(index.saturating_sub(1)).map(|p| p.1.clone());
            imp.list.select_row(row.as_ref());
        }
    }

    fn profile_row(&self, uuid: &str, is_default: bool) -> (gtk::ListBoxRow, gtk::Label) {
        let label = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let id = uuid.to_owned();
        settings::profile(uuid)
            .bind("visible-name", &label, "label")
            .get()
            .mapping(move |stored, _| Some(profile::display_name(&id, stored.str()?).to_value()))
            .build();
        let menu = gio::Menu::new();
        let edit = gio::Menu::new();
        edit.append(Some("Delete"), Some(&format!("profile.delete::{uuid}")));
        edit.append(Some("Clone"), Some(&format!("profile.clone::{uuid}")));
        menu.append_section(None, &edit);
        let default = gio::Menu::new();
        default.append(
            Some("Use for new terminals"),
            Some(&format!("profile.default::{uuid}")),
        );
        menu.append_section(None, &default);
        let button = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .tooltip_text("Profile menu")
            .has_frame(false)
            .menu_model(&menu)
            .build();
        let mark = gtk::Image::from_icon_name("object-select-symbolic");
        mark.set_tooltip_text(Some("Used for new terminals"));
        mark.set_visible(is_default);
        let line = form::line(&[label.upcast_ref(), mark.upcast_ref(), button.upcast_ref()]);
        let row = gtk::ListBoxRow::builder().child(&line).build();
        label.connect_label_notify(glib::clone!(
            #[weak(rename_to = window)]
            self,
            #[weak]
            row,
            move |_| {
                if row.is_selected() {
                    window.update_title();
                }
            }
        ));
        (row, label)
    }

    fn select_page(&self, name: &str) {
        let index = self.imp().pages.borrow().iter().position(|p| *p == name);
        let row = index.and_then(|i| self.imp().list.row_at_index(i as i32));
        self.imp().list.select_row(row.as_ref());
    }

    /// Selects a profile and says whether it exists.
    fn select_profile(&self, uuid: &str) -> bool {
        let row = self.imp().profiles.borrow();
        let row = row.iter().find(|(id, ..)| id == uuid);
        let row = row.map(|(_, row, _)| row.clone());
        if let Some(row) = &row {
            self.imp().list.select_row(Some(row));
        }
        row.is_some()
    }

    /// Shows a new profile, or that it could not be saved.
    fn created(&self, uuid: Result<String, glib::BoolError>) {
        match uuid {
            Ok(uuid) => {
                self.load_profiles();
                self.select_profile(&uuid);
            }
            Err(error) => dialogs::error(
                Some(self),
                "Could not create the profile",
                &error.to_string(),
            ),
        }
    }

    fn confirm_delete(&self, uuid: &str) {
        let profiles = self.imp().profiles.borrow();
        let profile = profiles.iter().find(|(id, ..)| id == uuid);
        let Some((uuid, _, label)) = profile.filter(|_| profiles.len() > 1) else {
            return;
        };
        let question = format!("Are you sure you want to delete '{}'?", label.label());
        let uuid = uuid.clone();
        drop(profiles);
        dialogs::confirm(
            Some(self),
            "Delete Profile",
            &question,
            "Delete",
            "prompt-on-delete-profile",
            None,
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                move || {
                    report(profile::delete(&uuid));
                    window.load_profiles();
                }
            ),
        );
    }

    // Selection

    fn show_row(&self, row: &gtk::ListBoxRow) {
        let imp = self.imp();
        let page = usize::try_from(row.index());
        let page = page.ok().and_then(|i| imp.pages.borrow().get(i).copied());
        if let Some(page) = page {
            imp.stack.set_visible_child_name(page);
            imp.shown_profile.replace(None);
        } else {
            let uuid = imp.profiles.borrow();
            let uuid = uuid.iter().find(|(_, r, _)| r == row);
            let Some(uuid) = uuid.map(|(uuid, ..)| uuid.clone()) else {
                return;
            };
            if imp.shown_profile.borrow().as_ref() != Some(&uuid) {
                self.show_profile(&uuid);
            }
        }
        imp.search.set_active(false);
        imp.search.set_visible(page == Some(SHORTCUTS));
        imp.remove
            .set_sensitive(page.is_none() && imp.profiles.borrow().len() > 1);
        self.update_title();
    }

    /// Builds the editor for a profile. It opens on the same tab as before.
    fn show_profile(&self, uuid: &str) {
        let imp = self.imp();
        let editor = profile_editor::editor(uuid, imp.global());
        if let Some(old) = imp.stack.child_by_name(PROFILE) {
            let tab = old.downcast_ref::<gtk::Notebook>();
            editor.set_current_page(tab.and_then(gtk::Notebook::current_page));
            imp.stack.remove(&old);
        }
        imp.stack.add_named(&editor, Some(PROFILE));
        imp.stack.set_visible_child_name(PROFILE);
        imp.shown_profile.replace(Some(uuid.to_owned()));
    }

    fn update_title(&self) {
        let imp = self.imp();
        let row = imp.list.selected_row();
        let profiles = imp.profiles.borrow();
        let profile = profiles.iter().find(|(_, r, _)| Some(r) == row.as_ref());
        let title = match profile {
            Some((_, _, label)) => format!("Profile: {}", label.label()),
            None => {
                let page = imp.stack.visible_child_name().unwrap_or_default();
                format!("Preferences: {page}")
            }
        };
        self.set_title(Some(&title));
    }
}

impl imp::Preferences {
    fn global(&self) -> &gio::Settings {
        self.global.get().expect("set in new()")
    }

    fn profile_list(&self) -> &gio::Settings {
        self.profile_list.get().expect("set in new()")
    }
}
