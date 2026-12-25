/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Dragging terminals and sessions onto terminals, and dropping other content.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::TerminalPane;
use crate::session::{Rect, Session, Side};
use crate::{profile, thumbnail};

/// Size of the picture under the pointer, relative to the real thing.
const ICON_SCALE: f32 = 0.2;
/// Time in which the user lets go of Escape after cancelling a drag with it.
const ESCAPE_DELAY: Duration = Duration::from_millis(250);

/// Lets `widget` be the grip for dragging something out of the application's
/// windows or onto a terminal. `content` decides whether a drag starts.
pub fn add_drag_source<W, C>(
    widget: &impl IsA<gtk::Widget>,
    phase: gtk::PropagationPhase,
    content: impl Fn(&gtk::DragSource) -> Option<(C, W)> + 'static,
    dropped_outside: impl Fn() + 'static,
) where
    W: IsA<gtk::Widget>,
    C: IsA<glib::Object>,
{
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .propagation_phase(phase)
        .build();
    source.connect_prepare(move |source, _, _| {
        let (content, picture) = content(source)?;
        if let Some(icon) = thumbnail::capture(&picture, ICON_SCALE) {
            source.set_icon(Some(&icon), 0, 0);
        }
        Some(gdk::ContentProvider::for_value(&content.to_value()))
    });
    let dropped_outside = Rc::new(dropped_outside);
    source.connect_drag_cancel(move |source, drag, reason| {
        // True is for handled, so there is no animation back to where it came from.
        match reason {
            gdk::DragCancelReason::NoTarget => {
                dropped_outside();
                true
            }
            // All that Wayland tells, also after Escape.
            gdk::DragCancelReason::Error if drag.display().backend().is_wayland() => {
                if let Some(root) = source.widget().and_then(|widget| widget.root()) {
                    let dropped_outside = dropped_outside.clone();
                    unless_escaped(&root, move || dropped_outside());
                }
                true
            }
            _ => false,
        }
    });
    widget.add_controller(source);
}

/// Calls `run` soon, unless the user has just pressed Escape. The desktop keeps the
/// press for itself during a drag, but the window gets the release.
fn unless_escaped(root: &gtk::Root, run: impl FnOnce() + 'static) {
    let escaped = Rc::new(Cell::new(false));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_released(glib::clone!(
        #[strong]
        escaped,
        move |_, key, _, _| {
            if key == gdk::Key::Escape {
                escaped.set(true);
            }
        }
    ));
    root.add_controller(keys.clone());
    let root = root.downgrade();
    glib::timeout_add_local_once(ESCAPE_DELAY, move || {
        if let Some(root) = root.upgrade() {
            root.remove_controller(&keys);
        }
        if !escaped.get() {
            run();
        }
    });
}

/// Accepts the kinds of content that `add_drag_source` offers.
pub fn drop_target() -> gtk::DropTarget {
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::MOVE);
    target.set_types(&[TerminalPane::static_type(), Session::static_type()]);
    // Makes the value known before the drop, for highlighting.
    target.set_preload(true);
    target
}

impl TerminalPane {
    pub(super) fn set_up_drag_and_drop(&self) {
        let imp = self.imp();
        let detach = |pane: &glib::WeakRef<Self>| {
            let pane = pane.clone();
            move || {
                if let Some(pane) = pane.upgrade() {
                    pane.detach();
                }
            }
        };
        let weak = self.downgrade();
        add_drag_source(
            &imp.title_bar,
            // Before the menu button, which covers part of the bar.
            gtk::PropagationPhase::Capture,
            glib::clone!(
                #[strong]
                weak,
                move |_| weak.upgrade().map(|pane| (pane.clone(), pane))
            ),
            detach(&weak),
        );
        // Alt+drag moves the pane; all other drags belong to the terminal. VTE claims
        // every press, which ends other gestures of the same widget but not those of
        // its parent.
        add_drag_source(
            &imp.scrolled,
            gtk::PropagationPhase::Capture,
            glib::clone!(
                #[strong]
                weak,
                move |source| {
                    let alt = source
                        .current_event_state()
                        .contains(gdk::ModifierType::ALT_MASK);
                    let pane = weak.upgrade().filter(|_| alt)?;
                    Some((pane.clone(), pane))
                }
            ),
            detach(&weak),
        );

        imp.drop_hint.add_css_class("tilix-drop-hint");
        imp.drop_hint.set_can_target(false);
        imp.drop_hint.set_visible(false);
        imp.overlay.add_overlay(&imp.drop_hint);
        imp.overlay.connect_get_child_position(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or_default]
            move |overlay, child| {
                let side = pane.imp().drop_side.get()?;
                if child != pane.imp().drop_hint.upcast_ref::<gtk::Widget>() {
                    return None;
                }
                let whole = Rect {
                    x: 0,
                    y: 0,
                    width: overlay.width(),
                    height: overlay.height(),
                };
                let half = whole.half(side);
                Some(gdk::Rectangle::new(half.x, half.y, half.width, half.height))
            }
        ));

        let target = drop_target();
        target.connect_motion(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or]
            gdk::DragAction::empty(),
            move |target, x, y| {
                let dragged = target.value();
                let dragged = dragged.and_then(|v| v.get::<TerminalPane>().ok());
                let side = dragged
                    .filter(|dragged| pane.accepts(dragged))
                    .map(|_| pane.side_at(x, y));
                pane.show_drop_hint(side);
                gdk::DragAction::MOVE
            }
        ));
        target.connect_leave(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            move |_| pane.show_drop_hint(None)
        ));
        target.connect_drop(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or]
            false,
            move |_, value, x, y| {
                pane.show_drop_hint(None);
                if let Ok(dragged) = value.get::<TerminalPane>() {
                    if pane.accepts(&dragged)
                        && let Some(session) = pane.session()
                    {
                        session.take_pane(&dragged, &pane, pane.side_at(x, y));
                    }
                } else if let Ok(session) = value.get::<Session>()
                    && let Some(window) = pane.session().and_then(|s| s.window())
                {
                    window.attach_session(&session);
                }
                // True even if nothing moved: the drop was not outside.
                true
            }
        ));
        imp.overlay.add_controller(target);
        self.accept_content();
    }

    /// Takes files, colors and text from other programs.
    fn accept_content(&self) {
        let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
        // Files also come as text, so they are first.
        target.set_types(&[
            gdk::FileList::static_type(),
            gdk::RGBA::static_type(),
            glib::Type::STRING,
        ]);
        target.connect_drop(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or]
            false,
            move |_, value, _, _| {
                if let Ok(files) = value.get::<gdk::FileList>() {
                    pane.paste_text(&quoted_names(&files.files()));
                } else if let Ok(color) = value.get::<gdk::RGBA>() {
                    pane.set_background(color);
                } else if let Ok(text) = value.get::<String>() {
                    pane.check_and_paste(&text);
                }
                pane.vte().grab_focus();
                true
            }
        ));
        self.imp().overlay.add_controller(target);
    }

    fn set_background(&self, color: gdk::RGBA) {
        let color = profile::scheme::hex(color);
        if let Err(error) = self.profile().set_string("background-color", &color) {
            glib::g_warning!("tilix-rs", "Could not save the color: {error}");
        }
    }

    fn side_at(&self, x: f64, y: f64) -> Side {
        let overlay = &self.imp().overlay;
        Side::at_point(x, y, overlay.width().into(), overlay.height().into())
    }

    /// A pane cannot be dropped on itself or on a maximized one.
    fn accepts(&self, dragged: &TerminalPane) -> bool {
        dragged != self && self.session().is_some_and(|s| !s.is_maximized())
    }

    fn show_drop_hint(&self, side: Option<Side>) {
        let imp = self.imp();
        if imp.drop_side.replace(side) != side {
            imp.drop_hint.set_visible(side.is_some());
            imp.overlay.queue_allocate();
        }
    }
}

/// Names for a shell, each followed by a space. Files that are not on this
/// machine have only an address.
fn quoted_names(files: &[gio::File]) -> String {
    let quoted = files.iter().map(|file| {
        let name = file.path().map(|p| p.into_os_string());
        let name = name.unwrap_or_else(|| file.uri().as_str().into());
        format!("{} ", glib::shell_quote(name).to_string_lossy())
    });
    quoted.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_files_are_quoted() {
        let files = ["/tmp/a b", "/tmp/it's;x"].map(gio::File::for_path);
        assert_eq!(quoted_names(&files), "'/tmp/a b' '/tmp/it'\\''s;x' ");
    }
}
