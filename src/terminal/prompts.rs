/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Going from one prompt to the next. A prompt is where the user pressed Enter.

use std::collections::BTreeSet;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;

/// Rows of prompts, with VTE's numbers that never change while lines scroll. The
/// scrollbar counts from the oldest row that is left instead.
#[derive(Debug, Default)]
pub struct Prompts {
    rows: BTreeSet<i64>,
    /// VTE's number of the first row of the scrollbar.
    first: i64,
    columns: i64,
}

impl Prompts {
    /// Follows the numbers. VTE does not tell which row is the first, but the
    /// cursor is never below the last one, and usually on it.
    fn update(&mut self, columns: i64, cursor_row: i64, rows: i64) {
        if self.columns != columns {
            // Wrapping the lines again moves everything.
            *self = Self {
                columns,
                ..Self::default()
            };
        }
        let first = cursor_row + 1 - rows;
        if first > self.first {
            self.first = first;
            self.rows = self.rows.split_off(&first);
        }
    }

    /// The place on the scrollbar to go to from `position`.
    fn target(&self, position: f64, forward: bool) -> Option<i64> {
        let mut places = self.rows.iter().map(|row| row - self.first);
        if forward {
            places.find(|place| *place as f64 > position + 0.5)
        } else {
            places.rfind(|place| (*place as f64) < position - 0.5)
        }
    }
}

impl TerminalPane {
    /// Must be called for changes of the normal screen only.
    pub(super) fn follow_rows(&self) {
        let adjustment = self.imp().scrolled.vadjustment();
        let rows = (adjustment.upper() - adjustment.lower()).round() as i64;
        self.imp().prompts.borrow_mut().update(
            self.vte().column_count(),
            self.vte().cursor_position().1,
            rows,
        );
    }

    /// Called for all input, before the program gets it.
    pub(super) fn note_prompt(&self, input: &str) {
        if input.contains('\r') && self.imp().screen.borrow().is_normal {
            let row = self.vte().cursor_position().1;
            self.imp().prompts.borrow_mut().rows.insert(row);
        }
    }

    pub(super) fn go_to_prompt(&self, forward: bool) {
        if !self.imp().screen.borrow().is_normal {
            return;
        }
        self.follow_rows();
        let adjustment = self.imp().scrolled.vadjustment();
        let target = self
            .imp()
            .prompts
            .borrow()
            .target(adjustment.value(), forward);
        // Beyond the last prompt there is still the end of the text.
        let end = if forward {
            adjustment.upper()
        } else {
            adjustment.lower()
        };
        adjustment.set_value(target.map_or(end, |row| row as f64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompts(rows: &[i64]) -> Prompts {
        Prompts {
            rows: rows.iter().copied().collect(),
            columns: 80,
            ..Prompts::default()
        }
    }

    #[test]
    fn neighbors() {
        let prompts = prompts(&[0, 10, 30]);
        assert_eq!(prompts.target(10.0, false), Some(0));
        assert_eq!(prompts.target(10.0, true), Some(30));
        assert_eq!(prompts.target(10.2, false), Some(0));
        assert_eq!(prompts.target(76.0, false), Some(30));
        assert_eq!(prompts.target(0.0, false), None);
        assert_eq!(prompts.target(30.0, true), None);
    }

    #[test]
    fn rows_leave_the_scrollback() {
        let mut prompts = prompts(&[0, 10, 30]);
        prompts.update(80, 119, 100);
        assert_eq!(prompts.target(50.0, false), Some(10));
        assert_eq!(prompts.target(10.0, false), None);
        // The cursor went up, which says nothing new.
        prompts.update(80, 105, 100);
        assert_eq!(prompts.target(50.0, false), Some(10));
    }

    #[test]
    fn a_new_width_forgets_them() {
        let mut prompts = prompts(&[0, 10]);
        prompts.update(40, 50, 51);
        assert_eq!(prompts.target(20.0, false), None);
    }
}
