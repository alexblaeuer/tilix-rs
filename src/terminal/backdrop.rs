/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! The badge and the margin line behind the text of a terminal.
//!
//! VTE has to leave its background to this widget for that, which it only does
//! while there is something to show.

use std::cell::{Cell, OnceCell, RefCell};

use gtk::gdk::RGBA;
use gtk::pango::{self, FontDescription, SCALE};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{graphene, gsk};
use vte4::prelude::*;

use super::TerminalPane;
use super::appearance::parse_color;
use crate::title;

const SPACE: f32 = 10.0;
const MARGIN_DASHES: [f64; 2] = [2.0, 4.0];
const MARGIN_CONTRAST: f32 = 0.4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    badge: String,
    color: Option<RGBA>,
    font: Option<FontDescription>,
    bottom: bool,
    right: bool,
    /// Column of the margin line.
    margin: Option<i32>,
    margin_color: Option<RGBA>,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Backdrop {
        pub vte: OnceCell<glib::WeakRef<vte4::Terminal>>,
        pub look: RefCell<Look>,
        pub background: Cell<Option<RGBA>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Backdrop {
        const NAME: &'static str = "TilixBackdrop";
        type Type = super::Backdrop;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Backdrop {}

    impl WidgetImpl for Backdrop {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.obj().draw(snapshot);
        }
    }
}

glib::wrapper! {
    pub struct Backdrop(ObjectSubclass<imp::Backdrop>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for Backdrop {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl Backdrop {
    pub fn set_terminal(&self, vte: &vte4::Terminal) {
        let _ = self.imp().vte.set(vte.downgrade());
    }

    fn is_used(&self) -> bool {
        let look = self.imp().look.borrow();
        !look.badge.is_empty() || look.margin.is_some()
    }

    fn set_look(&self, look: Look) {
        if *self.imp().look.borrow() != look {
            self.imp().look.replace(look);
            self.queue_draw();
        }
    }

    /// Programs can change the background color.
    fn follow_background(&self, vte: &vte4::Terminal) {
        let color = Some(vte.color_background_for_draw());
        if self.is_used() && self.imp().background.replace(color) != color {
            self.queue_draw();
        }
    }

    fn draw(&self, snapshot: &gtk::Snapshot) {
        let vte = self.imp().vte.get().and_then(glib::WeakRef::upgrade);
        let Some((vte, true)) = vte.map(|vte| (vte, self.is_used())) else {
            return;
        };
        let Some(area) = vte.compute_bounds(self) else {
            return;
        };
        snapshot.append_color(&vte.color_background_for_draw(), &area);
        let look = self.imp().look.borrow();
        if let Some(column) = look.margin {
            let x = area.x() + (vte.char_width() * i64::from(column)) as f32;
            if x < area.x() + area.width() {
                let line = gsk::PathBuilder::new();
                line.move_to(x + 0.5, area.y());
                line.line_to(x + 0.5, area.y() + area.height());
                let stroke = gsk::Stroke::new(1.0);
                stroke.set_dash(&MARGIN_DASHES.map(|d| d as f32));
                let color = look.margin_color.unwrap_or(RGBA::WHITE);
                snapshot.append_stroke(&line.to_path(), &stroke, &color);
            }
        }
        self.draw_badge(snapshot, &look, &area);
    }

    /// Puts the badge into its quarter of the terminal.
    fn draw_badge(&self, snapshot: &gtk::Snapshot, look: &Look, area: &graphene::Rect) {
        let width = area.width() / 2.0 - 2.0 * SPACE;
        let height = area.height() / 2.0 - 2.0 * SPACE;
        if look.badge.is_empty() || width <= 0.0 || height <= 0.0 {
            return;
        }
        let layout = self.create_pango_layout(Some(&look.badge));
        layout.set_font_description(look.font.as_ref());
        layout.set_width(width as i32 * SCALE);
        layout.set_wrap(pango::WrapMode::WordChar);
        if look.right {
            layout.set_alignment(pango::Alignment::Right);
        }
        let mut x = area.x() + SPACE;
        let mut y = area.y() + SPACE;
        if look.right {
            x += area.width() / 2.0;
        }
        if look.bottom {
            let text_height = layout.pixel_size().1 as f32;
            y += area.height() / 2.0 + (height - text_height).max(0.0);
        }
        snapshot.save();
        snapshot.push_clip(&graphene::Rect::new(x, y, width, height));
        snapshot.translate(&graphene::Point::new(x, y));
        snapshot.append_layout(&layout, &look.color.unwrap_or(RGBA::WHITE));
        snapshot.pop();
        snapshot.restore();
    }
}

impl TerminalPane {
    /// The badge of the profile or its replacement, before variables are filled in.
    pub(super) fn badge_template(&self) -> String {
        let custom = self.imp().badge_override.borrow().clone();
        custom.unwrap_or_else(|| self.profile().string("badge-text").into())
    }

    pub(super) fn update_backdrop(&self) {
        let imp = self.imp();
        let profile = self.profile();
        let foreground = imp.foreground.get();
        let color = if profile.boolean("badge-color-set") {
            parse_color(&profile.string("badge-color"))
        } else {
            foreground
        };
        let font = if profile.boolean("badge-use-system-font") {
            self.vte().font().map(|mut font| {
                font.set_size(font.size() * 2);
                font
            })
        } else {
            Some(FontDescription::from_string(&profile.string("badge-font")))
        };
        let position = profile.string("badge-position");
        let margin = Some(profile.int("draw-margin")).filter(|m| *m > 0 && imp.show_margin.get());
        imp.backdrop.set_look(Look {
            badge: title::expand(&self.badge_template(), |name| self.variable(name)),
            color,
            font,
            bottom: position.starts_with("south"),
            right: position.ends_with("east"),
            margin,
            margin_color: foreground.map(|color| contrast(color, MARGIN_CONTRAST)),
        });
        let used = imp.backdrop.is_used();
        if imp.backdrop_used.replace(used) != used {
            self.vte().set_clear_background(!used);
            self.vte().queue_draw();
            imp.backdrop.queue_draw();
        }
    }

    pub(super) fn follow_background(&self) {
        self.imp().backdrop.follow_background(self.vte());
    }

    pub(super) fn toggle_margin(&self) {
        let imp = self.imp();
        imp.show_margin.set(!imp.show_margin.get());
        self.update_backdrop();
    }
}

/// A darker shade of light colors and a lighter one of dark colors.
fn contrast(color: RGBA, amount: f32) -> RGBA {
    let brightness = color.red() * 0.299 + color.green() * 0.587 + color.blue() * 0.114;
    let part = |value: f32| {
        if brightness > 0.5 {
            value * (1.0 - amount)
        } else {
            value + (1.0 - value) * amount
        }
    };
    RGBA::new(
        part(color.red()),
        part(color.green()),
        part(color.blue()),
        1.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_moves_to_the_middle() {
        assert_eq!(contrast(RGBA::WHITE, 0.4), RGBA::new(0.6, 0.6, 0.6, 1.0));
        assert_eq!(contrast(RGBA::BLACK, 0.4), RGBA::new(0.4, 0.4, 0.4, 1.0));
    }
}
