/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! A dialog to edit lists of rows: custom links, triggers and the places that
//! switch to a profile.

use std::cell::RefCell;
use std::rc::Rc;

use gio::prelude::*;
use gtk::prelude::*;

use super::form::report;
use crate::csv;
use crate::window::dialogs;

const TRIGGER_ACTIONS: &[&str] = &[
    "UpdateState",
    "ExecuteCommand",
    "SendNotification",
    "UpdateTitle",
    "PlayBell",
    "SendText",
    "InsertPassword",
    "UpdateBadge",
    "RunProcess",
];

struct Column {
    title: &'static str,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Choice(&'static [&'static str]),
    Check,
}

/// What a list holds. The first column says what to match; rows where it is
/// empty are left out.
struct Format {
    title: &'static str,
    columns: &'static [Column],
    /// Checks the first column.
    validate: fn(&str) -> Result<(), String>,
}

const LINKS: Format = Format {
    title: "Edit Custom Links",
    columns: &[
        Column {
            title: "Regex",
            kind: Kind::Text,
        },
        Column {
            title: "Command",
            kind: Kind::Text,
        },
        Column {
            title: "Case Insensitive",
            kind: Kind::Check,
        },
    ],
    validate: valid_regex,
};

const TRIGGERS: Format = Format {
    title: "Edit Triggers",
    columns: &[
        Column {
            title: "Regex",
            kind: Kind::Text,
        },
        Column {
            title: "Action",
            kind: Kind::Choice(TRIGGER_ACTIONS),
        },
        Column {
            title: "Parameter",
            kind: Kind::Text,
        },
    ],
    validate: valid_regex,
};

const PLACES: Format = Format {
    title: "Automatic Profile Switching",
    columns: &[Column {
        title: "Match",
        kind: Kind::Text,
    }],
    validate: valid_place,
};

fn valid_regex(text: &str) -> Result<(), String> {
    glib::Regex::new(
        text,
        glib::RegexCompileFlags::DEFAULT,
        glib::RegexMatchFlags::DEFAULT,
    )
    .map(|_| ())
    .map_err(|error| error.message().to_owned())
}

fn valid_place(text: &str) -> Result<(), String> {
    if text.len() > 1 && text.contains(['@', ':']) {
        Ok(())
    } else {
        Err("enter username@hostname:directory".to_owned())
    }
}

pub fn edit_links(settings: &gio::Settings, near: &impl IsA<gtk::Widget>) {
    edit_csv(settings, near, "custom-hyperlinks", &LINKS);
}

pub fn edit_triggers(settings: &gio::Settings, near: &impl IsA<gtk::Widget>) {
    edit_csv(settings, near, "triggers", &TRIGGERS);
}

fn edit_csv(
    settings: &gio::Settings,
    near: &impl IsA<gtk::Widget>,
    key: &'static str,
    format: &'static Format,
) {
    let lines = settings.strv(key);
    let rows = lines.iter().map(|line| csv::split(line)).collect();
    let settings = settings.clone();
    edit(near, format, rows, move |rows| {
        let lines: Vec<String> = rows.iter().map(|row| csv::join(row)).collect();
        report(settings.set(key, &lines));
    });
}

pub fn edit_places(settings: &gio::Settings, near: &impl IsA<gtk::Widget>) {
    const KEY: &str = "automatic-switch";
    let places = settings.strv(KEY);
    let rows = places.iter().map(|s| vec![s.to_string()]).collect();
    let settings = settings.clone();
    edit(near, &PLACES, rows, move |rows| {
        report(settings.set(KEY, rows.concat()));
    });
}

enum CellWidget {
    Text(gtk::Entry),
    /// With the values of the list, which may include one we do not know.
    Choice(gtk::DropDown, Vec<String>),
    Check(gtk::CheckButton),
}

impl CellWidget {
    fn new(kind: Kind, value: &str) -> Self {
        match kind {
            Kind::Text => Self::Text(gtk::Entry::builder().text(value).hexpand(true).build()),
            Kind::Choice(known) => {
                let mut values: Vec<String> = known.iter().map(|v| (*v).to_owned()).collect();
                if !value.is_empty() && !known.contains(&value) {
                    values.push(value.to_owned());
                }
                let titles: Vec<&str> = values.iter().map(String::as_str).collect();
                let choice = gtk::DropDown::from_strings(&titles);
                // A new row starts with the first action. Tilix leaves it empty and
                // then fails to save.
                let position = values.iter().position(|v| v == value).unwrap_or(0);
                choice.set_selected(position as u32);
                Self::Choice(choice, values)
            }
            Kind::Check => Self::Check(
                gtk::CheckButton::builder()
                    .active(value == "true")
                    .halign(gtk::Align::Center)
                    .build(),
            ),
        }
    }

    fn widget(&self) -> &gtk::Widget {
        match self {
            Self::Text(entry) => entry.upcast_ref(),
            Self::Choice(choice, _) => choice.upcast_ref(),
            Self::Check(check) => check.upcast_ref(),
        }
    }

    fn value(&self) -> String {
        match self {
            Self::Text(entry) => entry.text().into(),
            Self::Choice(choice, values) => {
                let value = values.get(choice.selected() as usize);
                value.cloned().unwrap_or_default()
            }
            Self::Check(check) => check.is_active().to_string(),
        }
    }
}

struct Table {
    format: &'static Format,
    list: gtk::ListBox,
    /// Cells of each row, in no particular order.
    cells: RefCell<Vec<(gtk::ListBoxRow, Vec<CellWidget>)>>,
    /// Keep the columns aligned with their titles.
    sizes: Vec<gtk::SizeGroup>,
    errors: gtk::Label,
    delete: gtk::Button,
    up: gtk::Button,
    down: gtk::Button,
    /// Set as soon as the dialog around the table exists.
    apply: glib::WeakRef<gtk::Widget>,
}

fn edit(
    near: &impl IsA<gtk::Widget>,
    format: &'static Format,
    rows: Vec<Vec<String>>,
    apply: impl Fn(Vec<Vec<String>>) + 'static,
) {
    let content = dialogs::content_box();
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let mut sizes = Vec::new();
    for column in format.columns {
        let title = gtk::Label::builder()
            .label(column.title)
            .xalign(0.0)
            .hexpand(matches!(column.kind, Kind::Text))
            .css_classes(["heading"])
            .build();
        header.append(&title);
        let size = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        size.add_widget(&title);
        sizes.push(size);
    }
    header.set_margin_start(6);
    header.set_margin_end(6);
    let list = gtk::ListBox::new();
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&list)
        .has_frame(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(250)
        .vexpand(true)
        .build();
    let button = |icon: &str, tooltip: &str| {
        gtk::Button::builder()
            .icon_name(icon)
            .tooltip_text(tooltip)
            .build()
    };
    let add = button("list-add-symbolic", "Add");
    let table = Rc::new(Table {
        format,
        list,
        cells: RefCell::default(),
        sizes,
        errors: gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .css_classes(["error"])
            .build(),
        delete: button("list-remove-symbolic", "Delete"),
        up: button("pan-up-symbolic", "Move up"),
        down: button("pan-down-symbolic", "Move down"),
        apply: glib::WeakRef::new(),
    });
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    buttons.add_css_class("linked");
    for button in [&add, &table.delete, &table.up, &table.down] {
        buttons.append(button);
    }
    content.append(&header);
    content.append(&scrolled);
    content.append(&buttons);
    content.append(&table.errors);
    for row in &rows {
        table.add_row(row);
    }

    // The handlers are weak: `table` belongs to the accept button below.
    let connect = |button: &gtk::Button, run: fn(&Rc<Table>)| {
        let table = Rc::downgrade(&table);
        button.connect_clicked(move |_| {
            if let Some(table) = table.upgrade() {
                run(&table);
            }
        });
    };
    connect(&add, |table| {
        let row = table.add_row(&[]);
        table.list.select_row(Some(&row));
        table.focus_first_cell(&row);
        table.update();
    });
    connect(&table.delete, |table| table.delete_selected());
    connect(&table.up, |table| table.move_selected(-1));
    connect(&table.down, |table| table.move_selected(1));
    let weak = Rc::downgrade(&table);
    table.list.connect_selected_rows_changed(move |_| {
        if let Some(table) = weak.upgrade() {
            table.update();
        }
    });

    let parent = near.root().and_downcast::<gtk::Window>();
    let accepted = table.clone();
    let window = dialogs::dialog(
        parent.as_ref(),
        format.title,
        "Apply",
        &content,
        move || apply(accepted.values()),
    );
    window.set_default_width(640);
    table.apply.set(window.default_widget().as_ref());
    table.update();
    window.present();
}

impl Table {
    fn add_row(self: &Rc<Self>, values: &[String]) -> gtk::ListBoxRow {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.set_margin_top(3);
        line.set_margin_bottom(3);
        let mut cells = Vec::new();
        for (index, column) in self.format.columns.iter().enumerate() {
            let value = values.get(index).map_or("", String::as_str);
            let cell = CellWidget::new(column.kind, value);
            line.append(cell.widget());
            self.sizes[index].add_widget(cell.widget());
            if let (0, CellWidget::Text(entry)) = (index, &cell) {
                let table = Rc::downgrade(self);
                entry.connect_changed(move |_| {
                    if let Some(table) = table.upgrade() {
                        table.update();
                    }
                });
            }
            cells.push(cell);
        }
        let row = gtk::ListBoxRow::builder()
            .child(&line)
            .activatable(false)
            .build();
        // A click into an entry does not select the row by itself.
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(glib::clone!(
            #[weak(rename_to = list)]
            self.list,
            #[weak]
            row,
            move |_| list.select_row(Some(&row))
        ));
        row.add_controller(focus);
        self.list.append(&row);
        self.cells.borrow_mut().push((row.clone(), cells));
        row
    }

    fn rows(&self) -> impl Iterator<Item = gtk::ListBoxRow> {
        (0..).map_while(|index| self.list.row_at_index(index))
    }

    fn values_of(&self, row: &gtk::ListBoxRow) -> Vec<String> {
        let cells = self.cells.borrow();
        let cells = cells.iter().find(|(r, _)| r == row);
        cells.map_or_else(Vec::new, |(_, c)| c.iter().map(CellWidget::value).collect())
    }

    fn values(&self) -> Vec<Vec<String>> {
        let rows = self.rows().map(|row| self.values_of(&row));
        rows.filter(|values| !values[0].is_empty()).collect()
    }

    fn focus_first_cell(&self, row: &gtk::ListBoxRow) {
        let cells = self.cells.borrow();
        let first = cells.iter().find(|(r, _)| r == row).map(|(_, c)| &c[0]);
        let Some(widget) = first.map(|cell| cell.widget().clone()) else {
            return;
        };
        // The new row has to be on screen first.
        glib::idle_add_local_once(move || {
            widget.grab_focus();
        });
    }

    fn delete_selected(&self) {
        let Some(row) = self.list.selected_row() else {
            return;
        };
        let index = row.index();
        self.list.remove(&row);
        self.cells.borrow_mut().retain(|(r, _)| *r != row);
        let next = self.list.row_at_index(index);
        let next = next.or_else(|| self.list.row_at_index(index - 1));
        self.list.select_row(next.as_ref());
        self.update();
    }

    fn move_selected(&self, offset: i32) {
        let Some(row) = self.list.selected_row() else {
            return;
        };
        let index = row.index() + offset;
        if index < 0 || self.list.row_at_index(index).is_none() {
            return;
        }
        // Otherwise the row still counts as selected and cannot be selected again.
        self.list.unselect_row(&row);
        self.list.remove(&row);
        self.list.insert(&row, index);
        self.list.select_row(Some(&row));
        self.update();
    }

    /// Updates the buttons and says what is wrong with the rows.
    fn update(&self) {
        let selected = self.list.selected_row().map(|row| row.index());
        let last = self.rows().count() as i32 - 1;
        self.delete.set_sensitive(selected.is_some());
        self.up.set_sensitive(selected.is_some_and(|i| i > 0));
        self.down.set_sensitive(selected.is_some_and(|i| i < last));
        let mut errors = Vec::new();
        for (index, row) in self.rows().enumerate() {
            let values = self.values_of(&row);
            if !values[0].is_empty()
                && let Err(error) = (self.format.validate)(&values[0])
            {
                errors.push(format!("Row {}: {error}", index + 1));
            }
        }
        self.errors.set_visible(!errors.is_empty());
        self.errors.set_label(&errors.join("\n"));
        if let Some(apply) = self.apply.upgrade() {
            apply.set_sensitive(errors.is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation() {
        assert!(valid_regex(r"(\d+)").is_ok());
        assert!(valid_regex("(").is_err());
        assert!(valid_place("host:/tmp").is_ok());
        assert!(valid_place("root@").is_ok());
        assert!(valid_place("host").is_err());
        assert!(valid_place(":").is_err());
    }
}
