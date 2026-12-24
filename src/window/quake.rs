/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Quake mode: a window without decoration that one command shows and hides.
//!
//! On X11 it goes to its place at the edge of a monitor. On Wayland a program
//! cannot place its windows, so that the desktop decides.

use std::time::Duration;

use gio::prelude::*;
use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::Window;
use super::x11::{self, X11Window};

const ROLE: &str = "quake";
const UNMAXIMIZE_DELAY: Duration = Duration::from_millis(100);

/// Which part of the work area the window takes, from the settings.
#[derive(Clone, Copy, Debug)]
struct Part {
    width: i32,
    height: i32,
    /// Share of the free space that is on the left.
    left: f64,
    bottom: bool,
}

impl Part {
    fn rectangle(self, area: &gdk::Rectangle) -> gdk::Rectangle {
        let width = area.width() * self.width / 100;
        let height = area.height() * self.height / 100;
        let left = f64::from(area.width() - width) * self.left;
        let top = if self.bottom {
            area.height() - height
        } else {
            0
        };
        gdk::Rectangle::new(area.x() + left as i32, area.y() + top, width, height)
    }

    fn is_everything(self) -> bool {
        self.width == 100 && self.height == 100
    }
}

impl Window {
    pub fn is_quake(&self) -> bool {
        self.imp().quake.get()
    }

    pub(super) fn set_up_quake(&self) {
        self.set_decorated(false);
        self.add_css_class("tilix-quake");
        self.connect_realize(|window| {
            if let Some(x11) = X11Window::new(window) {
                x11.set_up(ROLE);
            }
        });
        self.connect_is_active_notify(Self::quake_focus_changed);
        // Comes back with the size from before, which may be outdated.
        self.connect_maximized_notify(|window| {
            if !window.is_maximized() && window.is_visible() {
                // Until the desktop has set that size, it would win.
                glib::timeout_add_local_once(
                    UNMAXIMIZE_DELAY,
                    glib::clone!(
                        #[weak]
                        window,
                        move || {
                            let part = window.quake_part(false);
                            if window.is_visible() && !part.is_everything() {
                                window.place_quake();
                            }
                        }
                    ),
                );
            }
        });
    }

    pub(super) fn quake_setting_changed(&self, key: &str) {
        match key {
            "quake-hide-headerbar" => {
                if let Some(header) = self.imp().header.get() {
                    header.set_visible(!self.global().boolean(key));
                }
            }
            "quake-tab-position" => self.apply_settings(),
            _ if self.is_visible() => self.place_quake(),
            _ => {}
        }
    }

    /// Shows the window, wherever it is now, and gives it the keyboard.
    pub fn reveal(&self) {
        if !self.is_quake() {
            return self.present();
        }
        let hidden = !self.is_visible();
        if hidden {
            // Before the window is there, or it would change its size on the screen.
            self.set_quake_size();
        }
        self.present();
        if hidden {
            self.place_quake();
            if self.imp().quake_fullscreen.take() {
                self.fullscreen();
            }
        }
        if let Some(x11) = X11Window::new(self) {
            x11.activate();
        }
        self.focus_terminal();
    }

    pub fn toggle_quake(&self) {
        if self.is_visible() {
            self.hide_quake();
        } else {
            self.reveal();
        }
    }

    fn hide_quake(&self) {
        self.imp().quake_fullscreen.set(self.is_fullscreen());
        self.unfullscreen();
        self.set_visible(false);
    }

    fn quake_part(&self, wayland: bool) -> Part {
        let global = self.global();
        Part {
            width: if wayland {
                100
            } else {
                global.int("quake-width-percent")
            },
            height: global.int("quake-height-percent"),
            left: match global.string("quake-alignment").as_str() {
                "left" => 0.0,
                "right" => 1.0,
                _ => 0.5,
            },
            bottom: global.string("quake-window-position") == "bottom",
        }
    }

    fn quake_monitor(&self) -> Option<gdk::Monitor> {
        let display = WidgetExt::display(self);
        let monitors = x11::monitors(&display);
        if !x11::is_x11(&display) {
            return monitors.into_iter().next();
        }
        let wanted = if self.global().boolean("quake-active-monitor") {
            x11::pointer_monitor(&display)
        } else {
            let index = usize::try_from(self.global().int("quake-specific-monitor"));
            index.ok().and_then(|i| monitors.get(i).cloned())
        };
        wanted
            .or_else(|| x11::primary_monitor(&display))
            .or_else(|| monitors.into_iter().next())
    }

    /// Sets the size and returns the place, in pixels of the screen.
    fn set_quake_size(&self) -> Option<(i32, i32)> {
        let monitor = self.quake_monitor()?;
        let part = self.quake_part(!x11::is_x11(&WidgetExt::display(self)));
        if part.is_everything() {
            self.maximize();
            return None;
        }
        self.unmaximize();
        if self.is_mapped() && self.is_maximized() {
            // GTK ignores a size that it knows already. So it has to wait for the end
            // of this state, see `set_up_quake`.
            return None;
        }
        let place = part.rectangle(&x11::work_area(&monitor));
        self.set_default_size(place.width(), place.height());
        let scale = monitor.scale_factor();
        Some((place.x() * scale, place.y() * scale))
    }

    fn place_quake(&self) {
        let place = self.set_quake_size();
        let Some(x11) = X11Window::new(self) else {
            return;
        };
        if let Some((x, y)) = place {
            x11.move_to(x, y);
        }
        self.set_quake_states(&x11);
    }

    fn set_quake_states(&self, x11: &X11Window) {
        let global = self.global();
        x11.set_state("ABOVE", global.boolean("quake-keep-on-top"));
        x11.set_state("STICKY", global.boolean("quake-show-on-all-workspaces"));
    }

    fn quake_focus_changed(&self) {
        let imp = self.imp();
        // Makes an earlier wait void.
        let change = imp.quake_focus_change.get().wrapping_add(1);
        imp.quake_focus_change.set(change);
        // GNOME Shell keeps the window on one workspace once it had a dialog.
        if self.is_active()
            && let Some(x11) = X11Window::new(self)
        {
            self.set_quake_states(&x11);
        }
        if self.is_active() || !self.global().boolean("quake-hide-lose-focus") {
            return;
        }
        let delay = self.global().int("quake-hide-lose-focus-delay");
        glib::timeout_add_local_once(
            Duration::from_millis(delay.max(0) as u64),
            glib::clone!(
                #[weak(rename_to = window)]
                self,
                move || {
                    let current = window.imp().quake_focus_change.get() == change;
                    if current && window.is_visible() && !window.has_dialog() {
                        window.hide_quake();
                    }
                }
            ),
        );
    }

    /// Whether a dialog of this window is open, which has the focus instead.
    fn has_dialog(&self) -> bool {
        let windows = gtk::Window::list_toplevels();
        let mut windows = windows.into_iter().filter_map(|w| w.downcast().ok());
        windows.any(|window: gtk::Window| {
            let parent = window.transient_for();
            window.is_visible() && parent.is_some_and(|p| p == *self.upcast_ref::<gtk::Window>())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places() {
        // The second monitor, with a panel at the top.
        let area = gdk::Rectangle::new(1000, 30, 800, 570);
        let place = |width, height, left, bottom| {
            let part = Part {
                width,
                height,
                left,
                bottom,
            };
            let place = part.rectangle(&area);
            (place.x(), place.y(), place.width(), place.height())
        };
        assert_eq!(place(100, 40, 0.5, false), (1000, 30, 800, 228));
        assert_eq!(place(50, 40, 0.0, false), (1000, 30, 400, 228));
        assert_eq!(place(50, 40, 0.5, false), (1200, 30, 400, 228));
        assert_eq!(place(50, 40, 1.0, true), (1400, 372, 400, 228));
        assert_eq!(place(100, 100, 0.5, true), (1000, 30, 800, 570));
    }
}
