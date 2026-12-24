/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The background image behind transparent terminals.

use std::cell::RefCell;

use gio::prelude::*;
use gtk::gsk::ScalingFilter;
use gtk::prelude::*;
use gtk::{gdk, graphene};

/// Settings that change how the image looks.
pub const KEYS: [&str; 3] = [
    "background-image",
    "background-image-mode",
    "background-image-scale",
];

thread_local! {
    /// The last image that was loaded, or None if that failed.
    static CACHE: RefCell<Option<(String, Option<gdk::Texture>)>> = const { RefCell::new(None) };
}

fn texture(path: &str) -> Option<gdk::Texture> {
    if path.is_empty() {
        return None;
    }
    CACHE.with_borrow_mut(|cache| {
        if let Some((_, texture)) = cache.as_ref().filter(|(cached, _)| cached == path) {
            return texture.clone();
        }
        let texture = gdk::Texture::from_filename(path)
            .inspect_err(|error| {
                glib::g_warning!("tilix-rs", "Could not load the background image: {error}");
            })
            .ok();
        *cache = Some((path.to_owned(), texture.clone()));
        texture
    })
}

/// Draws the image from the settings, if there is one, over the whole area.
pub fn draw(snapshot: &gtk::Snapshot, global: &gio::Settings, width: i32, height: i32) {
    let Some(texture) = texture(&global.string("background-image")) else {
        return;
    };
    let area = (width as f32, height as f32);
    let image = (texture.width() as f32, texture.height() as f32);
    let bounds = graphene::Rect::new(0.0, 0.0, area.0, area.1);
    let mode = global.string("background-image-mode");
    if mode == "tile" {
        let tile = graphene::Rect::new(0.0, 0.0, image.0, image.1);
        snapshot.push_repeat(&bounds, Some(&tile));
        snapshot.append_texture(&texture, &tile);
    } else {
        let (x, y, w, h) = place(&mode, image, area);
        snapshot.push_clip(&bounds);
        snapshot.append_scaled_texture(
            &texture,
            filter(&global.string("background-image-scale")),
            &graphene::Rect::new(x, y, w, h),
        );
    }
    snapshot.pop();
}

/// GTK 4 has fewer filters than cairo.
fn filter(name: &str) -> ScalingFilter {
    match name {
        "fast" | "nearest" => ScalingFilter::Nearest,
        "best" => ScalingFilter::Trilinear,
        _ => ScalingFilter::Linear,
    }
}

/// Position and size of the image. "scale" covers the area and cuts the rest.
fn place(mode: &str, image: (f32, f32), area: (f32, f32)) -> (f32, f32, f32, f32) {
    let (w, h) = match mode {
        "stretch" => area,
        "center" => image,
        _ => {
            let ratio = (area.0 / image.0).max(area.1 / image.1);
            (image.0 * ratio, image.1 * ratio)
        }
    };
    ((area.0 - w) / 2.0, (area.1 - h) / 2.0, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes() {
        let place = |mode| place(mode, (100.0, 50.0), (200.0, 200.0));
        assert_eq!(place("scale"), (-100.0, 0.0, 400.0, 200.0));
        assert_eq!(place("stretch"), (0.0, 0.0, 200.0, 200.0));
        assert_eq!(place("center"), (50.0, 75.0, 100.0, 50.0));
    }
}
