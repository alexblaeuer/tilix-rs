/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! What GTK 4 no longer does for windows on X11: placing them, keeping them on top
//! and showing them on all workspaces. The window manager does it when asked.

use gdk4_x11::{X11Display, X11Monitor, X11Surface};
use gtk::gdk;
use gtk::prelude::*;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux, ConnectionExt,
    EventMask, PropMode,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// How to ask the window manager for something on behalf of the user.
const SOURCE_USER: u32 = 2;

/// Distance from the left or top, or from the right or bottom if `from_end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offset {
    pub from_end: bool,
    pub distance: i32,
}

/// A window on the screen, seen through a connection of our own.
pub struct X11Window {
    connection: RustConnection,
    root: u32,
    surface: X11Surface,
    id: u32,
}

pub fn is_x11(display: &gdk::Display) -> bool {
    display.is::<X11Display>()
}

/// Monitor with the pointer.
pub fn pointer_monitor(display: &gdk::Display) -> Option<gdk::Monitor> {
    let pointer = || -> Result<(i32, i32)> {
        let (connection, screen) = x11rb::connect(Some(display.name().as_str()))?;
        let root = connection.setup().roots[screen].root;
        let pointer = connection.query_pointer(root)?.reply()?;
        Ok((pointer.root_x.into(), pointer.root_y.into()))
    };
    let (x, y) = pointer().map_err(|error| warn(&*error)).ok()?;
    monitors(display).into_iter().find(|monitor| {
        // GTK counts in pixels of the application.
        let scale = monitor.scale_factor();
        monitor.geometry().contains_point(x / scale, y / scale)
    })
}

pub fn primary_monitor(display: &gdk::Display) -> Option<gdk::Monitor> {
    Some(display.downcast_ref::<X11Display>()?.primary_monitor())
}

pub fn monitors(display: &gdk::Display) -> Vec<gdk::Monitor> {
    let monitors = display.monitors();
    monitors
        .iter::<gdk::Monitor>()
        .filter_map(|m| m.ok())
        .collect()
}

/// The part of a monitor that panels leave free.
pub fn work_area(monitor: &gdk::Monitor) -> gdk::Rectangle {
    let x11 = monitor.downcast_ref::<X11Monitor>();
    x11.map_or_else(|| monitor.geometry(), |m| m.workarea())
}

fn warn(error: &dyn std::error::Error) {
    glib::g_warning!("tilix-rs", "X11: {error}");
}

impl X11Window {
    /// Works once the window is realized.
    pub fn new(window: &impl IsA<gtk::Native>) -> Option<Self> {
        let surface = window.surface().and_downcast::<X11Surface>()?;
        let display = surface.display();
        // Our requests must come after those of GTK.
        display.sync();
        let connect = || -> Result<Self> {
            let (connection, screen) = x11rb::connect(Some(display.name().as_str()))?;
            Ok(Self {
                root: connection.setup().roots[screen].root,
                id: u32::try_from(surface.xid())?,
                connection,
                surface: surface.clone(),
            })
        };
        connect().map_err(|error| warn(&*error)).ok()
    }

    /// Runs some requests and waits until the server has them.
    fn run(&self, requests: impl FnOnce() -> Result<()>) {
        if let Err(error) = requests().and_then(|()| Ok(self.connection.sync()?)) {
            warn(&*error);
        }
    }

    fn atom(&self, name: &str) -> Result<u32> {
        let cookie = self.connection.intern_atom(false, name.as_bytes())?;
        Ok(cookie.reply()?.atom)
    }

    /// Hides the window from the lists of windows, and names its role.
    pub fn set_up(&self, role: &str) {
        self.surface.set_skip_taskbar_hint(true);
        self.surface.set_skip_pager_hint(true);
        self.run(|| {
            self.connection.change_property8(
                PropMode::REPLACE,
                self.id,
                self.atom("WM_WINDOW_ROLE")?,
                AtomEnum::STRING,
                role.as_bytes(),
            )?;
            Ok(())
        });
    }

    /// Asks the window manager, which only listens while the window is shown.
    fn ask(&self, message: &str, data: [u32; 5]) -> Result<()> {
        let event = ClientMessageEvent::new(32, self.id, self.atom(message)?, data);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.connection
            .send_event(false, self.root, mask, event)?
            .check()?;
        Ok(())
    }

    /// Sets a state such as `ABOVE`.
    pub fn set_state(&self, state: &str, on: bool) {
        self.run(|| {
            let state = self.atom(&format!("_NET_WM_STATE_{state}"))?;
            self.ask("_NET_WM_STATE", [on.into(), state, 0, SOURCE_USER, 0])
        });
    }

    /// The server tells its time when a property changes.
    fn server_time(&self) -> Result<u32> {
        let listen = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        self.connection
            .change_window_attributes(self.id, &listen)?
            .check()?;
        let property = self.atom("_TILIX_RS_TIME")?;
        self.connection.change_property8(
            PropMode::APPEND,
            self.id,
            property,
            AtomEnum::STRING,
            &[],
        )?;
        self.connection.flush()?;
        loop {
            if let Event::PropertyNotify(event) = self.connection.wait_for_event()?
                && event.atom == property
            {
                return Ok(event.time);
            }
        }
    }

    /// Gives the window the keyboard, also when the desktop would rather not since
    /// it does not know that the user asked for it.
    pub fn activate(&self) {
        self.run(|| {
            let time = self.server_time()?;
            self.surface.set_user_time(time);
            self.surface.display().sync();
            self.ask("_NET_ACTIVE_WINDOW", [SOURCE_USER, time, 0, 0, 0])
        });
    }

    /// Moves the window. The position is in pixels of the screen.
    pub fn move_to(&self, x: i32, y: i32) {
        self.run(|| {
            let place = ConfigureWindowAux::new().x(x).y(y);
            self.connection.configure_window(self.id, &place)?.check()?;
            Ok(())
        });
    }

    /// Places the visible part of the window in relation to the whole screen.
    pub fn move_to_offsets(&self, x: Offset, y: Offset) {
        self.run(|| {
            let window = self.connection.get_geometry(self.id)?.reply()?;
            let screen = self.connection.get_geometry(self.root)?.reply()?;
            // The shadow around the window: left, right, top and bottom.
            let shadow = self.connection.get_property(
                false,
                self.id,
                self.atom("_GTK_FRAME_EXTENTS")?,
                AtomEnum::CARDINAL,
                0,
                4,
            )?;
            let shadow: Vec<i32> = match shadow.reply()?.value32() {
                Some(values) => values.map(|v| v as i32).collect(),
                None => Vec::new(),
            };
            let shadow = <[i32; 4]>::try_from(shadow).unwrap_or_default();
            let place = |offset: Offset, screen: u16, size: u16, start: i32, end: i32| {
                if offset.from_end {
                    i32::from(screen) - i32::from(size) - offset.distance + end
                } else {
                    offset.distance - start
                }
            };
            let place = ConfigureWindowAux::new()
                .x(place(x, screen.width, window.width, shadow[0], shadow[1]))
                .y(place(y, screen.height, window.height, shadow[2], shadow[3]));
            self.connection.configure_window(self.id, &place)?.check()?;
            Ok(())
        });
    }
}
