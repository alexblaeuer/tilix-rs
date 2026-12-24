/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Pictures of widgets, for the sidebar and for drag and drop.

use gtk::{gdk, graphene, prelude::*};

/// A scaled picture of a widget as it looks now. None if it is not on screen.
pub fn capture(widget: &impl IsA<gtk::Widget>, scale: f32) -> Option<gdk::Paintable> {
    let (width, height) = (widget.width() as f32, widget.height() as f32);
    if !widget.is_mapped() || width < 1.0 || height < 1.0 {
        return None;
    }
    let picture = gtk::WidgetPaintable::new(Some(widget)).current_image();
    let snapshot = gtk::Snapshot::new();
    snapshot.scale(scale, scale);
    picture.snapshot(&snapshot, width.into(), height.into());
    snapshot.to_paintable(Some(&graphene::Size::new(width * scale, height * scale)))
}
