/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Tells the normal screen of a terminal from the one of full-screen programs.
//!
//! VTE does not say which one it shows; Tilix needs a patched VTE for that. These
//! rules come from watching VTE 0.76 with common programs:
//! - Only the normal screen ever has scrollback.
//! - Each screen counts its rows on its own, so that the row of the cursor jumps
//!   when a program changes the screen. On the normal one it never gets smaller.
//! - Full-screen programs read single keys. So do some that only print lines,
//!   which is why this comes last.

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;
use super::process::{self, Foreground};

#[derive(Clone, Copy, Debug)]
struct View {
    /// Rows in total and on one page.
    rows: i64,
    page: i64,
    columns: i64,
    cursor_row: i64,
}

/// Clearing the scrollback moves the cursor down by this much at most: the line
/// with the command and a prompt of two lines.
const CLEARED_ROWS: i64 = 3;

/// Where the cursor can be on the normal screen while there is no scrollback.
#[derive(Clone, Copy, Debug)]
struct Range {
    first: i64,
    last: i64,
}

#[derive(Default, Debug)]
pub struct Screen {
    /// None if there is no telling.
    expected: Option<Range>,
    /// The cursor when there was scrollback the last time, until that is gone.
    scrolled_row: Option<i64>,
    /// The scrollback went away, but not by clearing it. It is back when the other
    /// screen is gone.
    is_other: bool,
    columns: i64,
    /// A program reads single keys. Before it ends it stops that, but is still on
    /// its own screen.
    reads_keys: bool,
    pub is_normal: bool,
}

impl Screen {
    fn update(&mut self, view: View, foreground: impl FnOnce() -> Foreground) {
        if self.columns != view.columns {
            // Wrapping the lines again gives them new numbers.
            *self = Self {
                columns: view.columns,
                is_other: self.is_other,
                reads_keys: self.reads_keys,
                ..Self::default()
            };
        }
        let row = view.cursor_row;
        if view.rows > view.page {
            *self = Self {
                columns: view.columns,
                scrolled_row: Some(row),
                is_normal: true,
                ..Self::default()
            };
            return;
        }
        let foreground = foreground();
        if foreground == Foreground::Shell {
            *self = Self {
                columns: view.columns,
                expected: Some(Range {
                    first: row - view.page,
                    last: row + 2 * view.page,
                }),
                is_normal: true,
                ..Self::default()
            };
            return;
        }
        if let Some(before) = self.scrolled_row.take() {
            self.is_other = !(before..=before + CLEARED_ROWS).contains(&row);
            // A page of lines, and another one that `reset` leaves out.
            self.expected = Some(Range {
                first: before,
                last: row + 2 * view.page,
            });
        }
        self.reads_keys |= foreground == Foreground::Keys;
        let expected = self
            .expected
            .is_none_or(|range| (range.first..=range.last).contains(&row));
        self.is_normal = expected && !self.is_other && !self.reads_keys;
    }
}

impl TerminalPane {
    /// Looks at the terminal after a change. Returns whether it shows the normal
    /// screen.
    pub(super) fn update_screen(&self) -> bool {
        let imp = self.imp();
        let adjustment = imp.scrolled.vadjustment();
        let view = View {
            rows: (adjustment.upper() - adjustment.lower()).round() as i64,
            page: adjustment.page_size().round() as i64,
            columns: self.vte().column_count(),
            cursor_row: self.vte().cursor_position().1,
        };
        let mut screen = imp.screen.borrow_mut();
        screen.update(view, || match (self.vte().pty(), imp.child_pid.get()) {
            (Some(pty), Some(pid)) => {
                process::foreground_kind(&pty, pid, !self.runs_custom_command())
            }
            _ => Foreground::Shell,
        });
        screen.is_normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(rows: i64, cursor_row: i64) -> View {
        View {
            rows,
            page: 24,
            columns: 80,
            cursor_row,
        }
    }

    fn check(screen: &mut Screen, view: View, foreground: Foreground) -> bool {
        screen.update(view, || foreground);
        screen.is_normal
    }

    #[test]
    fn programs_in_a_new_terminal() {
        let mut screen = Screen::default();
        assert!(check(&mut screen, view(24, 0), Foreground::Shell));
        assert!(!check(&mut screen, view(24, 23), Foreground::Keys));
        assert!(check(&mut screen, view(24, 1), Foreground::Shell));
        assert!(check(&mut screen, view(24, 5), Foreground::Lines));
    }

    #[test]
    fn a_program_that_is_about_to_end() {
        let mut screen = Screen::default();
        assert!(!check(&mut screen, view(24, 23), Foreground::Keys));
        assert!(!check(&mut screen, view(24, 23), Foreground::Lines));
        assert!(check(&mut screen, view(24, 1), Foreground::Shell));
        assert!(check(&mut screen, view(24, 2), Foreground::Lines));
    }

    #[test]
    fn remote_programs_make_the_row_jump() {
        let mut screen = Screen::default();
        assert!(check(&mut screen, view(200, 199), Foreground::Lines));
        assert!(!check(&mut screen, view(24, 10), Foreground::Lines));
        assert!(!check(&mut screen, view(24, 190), Foreground::Lines));
        assert!(check(&mut screen, view(200, 199), Foreground::Lines));
    }

    #[test]
    fn remote_programs_with_similar_rows() {
        let mut screen = Screen::default();
        assert!(check(&mut screen, view(66, 65), Foreground::Lines));
        assert!(!check(&mut screen, view(24, 74), Foreground::Lines));
        assert!(!check(&mut screen, view(24, 66), Foreground::Lines));
        assert!(check(&mut screen, view(67, 66), Foreground::Lines));
    }

    #[test]
    fn clearing_is_not_a_jump() {
        let mut screen = Screen::default();
        assert!(check(&mut screen, view(200, 199), Foreground::Lines));
        assert!(check(&mut screen, view(24, 201), Foreground::Lines));
        assert!(check(&mut screen, view(24, 220), Foreground::Lines));
        assert!(!check(&mut screen, view(24, 30), Foreground::Lines));
        assert!(check(&mut screen, view(24, 221), Foreground::Lines));
    }

    #[test]
    fn a_new_width_starts_over() {
        let mut screen = Screen::default();
        assert!(check(&mut screen, view(200, 199), Foreground::Lines));
        let narrow = View {
            columns: 40,
            ..view(24, 5)
        };
        assert!(check(&mut screen, narrow, Foreground::Lines));
    }
}
