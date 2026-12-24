/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Copying and pasting, with the checks before text reaches a shell.

use gio::prelude::*;
use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;
use crate::settings;
use crate::window::dialogs;

const UNSAFE_TITLE: &str = "This command is asking for Administrative access to your computer";
const UNSAFE_DETAIL: &str = "Copying commands from the internet can be dangerous. \
                             Be sure you understand what each part of this command does.";
const PREVIEW_HEIGHT: i32 = 140;

impl TerminalPane {
    pub(super) fn copy(&self, format: vte4::Format) {
        if self.vte().has_selection() {
            self.vte().copy_clipboard_format(format);
        } else if self.is_copy_on_control_c() {
            // The shortcut took the key from the program, so hand it over.
            self.here_and_synchronized(|pane| pane.feed("\x03"));
        }
        // Copying an empty selection would clear what the clipboard holds.
    }

    fn is_copy_on_control_c(&self) -> bool {
        let app = gio::Application::default().and_downcast::<gtk::Application>();
        let control_c = gtk::accelerator_parse("<Ctrl>c");
        app.is_some_and(|app| {
            ["terminal.copy", "terminal.copy-as-html"]
                .iter()
                .flat_map(|action| app.accels_for_action(action))
                .any(|accel| gtk::accelerator_parse(accel) == control_c)
        })
    }

    pub(super) fn selection_changed(&self) {
        if self.vte().has_selection() && self.global().boolean("copy-on-select") {
            self.vte().copy_clipboard_format(vte4::Format::Text);
        }
    }

    /// Pastes where the keyboard is, which can be the search box or the title.
    pub(super) fn paste_from(&self, clipboard: &gdk::Clipboard) {
        let focus = self.window().and_then(|w| GtkWindowExt::focus(&w));
        if let Some(text) = focus.and_downcast::<gtk::Text>() {
            // Fails only if the action does not exist.
            let _ = text.activate_action("clipboard.paste", None);
            return;
        }
        let advanced = self.global().boolean("paste-advanced-default");
        self.paste_to_terminal(clipboard, advanced);
    }

    pub(super) fn paste_to_terminal(&self, clipboard: &gdk::Clipboard, advanced: bool) {
        if !self.vte().is_input_enabled() {
            return;
        }
        clipboard.read_text_async(
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |text| {
                    // An error means that there is no text.
                    let Ok(Some(text)) = text else { return };
                    if advanced && text.contains('\n') {
                        pane.ask_advanced_paste(&text);
                    } else {
                        pane.check_and_paste(&text);
                    }
                }
            ),
        );
    }

    /// Pastes text as the settings say, asking first if it looks dangerous.
    pub(super) fn check_and_paste(&self, text: &str) {
        let text = if self.global().boolean("paste-strip-trailing-whitespace") {
            text.trim_end()
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        let first = self.global().boolean("paste-strip-first-char");
        let stripped = if first { without_prompt(text) } else { text }.to_owned();
        let ask =
            self.global().boolean("unsafe-paste-alert") && !self.imp().unsafe_paste_allowed.get();
        if ask && is_unsafe(text) {
            self.ask_unsafe_paste(stripped);
        } else {
            self.paste_text(&stripped);
        }
    }

    /// Pastes here and in synchronized terminals. Each decides by itself whether
    /// its program wants to know that this is a paste.
    pub(super) fn paste_text(&self, text: &str) {
        // C strings end at a zero byte.
        let text = text.replace('\0', "");
        self.here_and_synchronized(|pane| {
            pane.quietly(|vte| vte.paste_text(&text));
            pane.scroll_for_input();
        });
    }

    fn ask_unsafe_paste(&self, text: String) {
        let content = dialogs::content_box();
        add_warning(&content);
        let label = gtk::Label::builder()
            .label(text.trim_end())
            .xalign(0.0)
            .yalign(0.0)
            .selectable(true)
            .can_focus(false)
            .css_classes(["monospace"])
            .build();
        content.append(&preview(&label));
        let window = dialogs::dialog(
            self.window().as_ref(),
            "Unsafe Paste",
            "Paste Anyway",
            &content,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move || {
                    // As in Tilix, this terminal does not ask again.
                    pane.imp().unsafe_paste_allowed.set(true);
                    pane.paste_text(&text);
                    pane.grab_focus();
                }
            ),
        );
        mark_destructive(&window);
        window.present();
    }

    /// Lets the user edit several lines before pasting them.
    fn ask_advanced_paste(&self, text: &str) {
        let global = settings::global();
        let content = dialogs::content_box();
        let is_unsafe = is_unsafe(text);
        if is_unsafe {
            add_warning(&content);
        }
        let view = gtk::TextView::builder()
            .monospace(true)
            .top_margin(6)
            .bottom_margin(6)
            .left_margin(6)
            .right_margin(6)
            .build();
        view.buffer().set_text(text);
        content.append(&preview(&view));

        let title = gtk::Label::builder()
            .label("Transform")
            .xalign(0.0)
            .css_classes(["heading"])
            .build();
        content.append(&title);
        let tabs = gtk::CheckButton::with_label("Convert tabs to spaces");
        global
            .bind("advanced-paste-replace-tabs", &tabs, "active")
            .build();
        let width = gtk::SpinButton::with_range(0.0, 32.0, 1.0);
        global
            .bind("advanced-paste-space-count", &width, "value")
            .build();
        tabs.bind_property("active", &width, "sensitive")
            .sync_create()
            .build();
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.append(&tabs);
        line.append(&width);
        content.append(&line);
        let endings = gtk::CheckButton::with_label("Convert CRLF and CR to LF");
        global
            .bind("advanced-paste-replace-crlf", &endings, "active")
            .build();
        content.append(&endings);

        let window = dialogs::dialog(
            self.window().as_ref(),
            "Advanced Paste",
            "Paste",
            &content,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                #[strong(rename_to = buffer)]
                view.buffer(),
                move || {
                    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
                    let tabs = global
                        .boolean("advanced-paste-replace-tabs")
                        .then(|| global.int("advanced-paste-space-count"));
                    let endings = global.boolean("advanced-paste-replace-crlf");
                    pane.paste_text(&transform(&text, tabs, endings));
                    pane.grab_focus();
                }
            ),
        );
        if is_unsafe {
            mark_destructive(&window);
        }
        // Enter alone is for the text.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            window,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, modifiers| {
                let enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);
                if enter && modifiers.contains(gdk::ModifierType::CONTROL_MASK) {
                    window.activate_default();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            }
        ));
        view.add_controller(keys);
        window.present();
        view.grab_focus();
    }
}

fn add_warning(content: &gtk::Box) {
    for (text, class) in [(UNSAFE_TITLE, "title-4"), (UNSAFE_DETAIL, "body")] {
        let label = gtk::Label::builder()
            .label(text)
            .wrap(true)
            .max_width_chars(60)
            .xalign(0.0)
            .css_classes([class])
            .build();
        content.append(&label);
    }
}

fn preview(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .child(child)
        .has_frame(true)
        .vexpand(true)
        .min_content_width(480)
        .min_content_height(PREVIEW_HEIGHT)
        .build()
}

fn mark_destructive(dialog: &gtk::Window) {
    if let Some(button) = dialog.default_widget() {
        button.remove_css_class("suggested-action");
        button.add_css_class("destructive-action");
    }
}

/// Several lines run by themselves, so there is no chance to check them.
fn is_unsafe(text: &str) -> bool {
    text.contains("sudo") && text.contains(['\n', '\r'])
}

/// Commands on web pages often start with the prompt.
fn without_prompt(text: &str) -> &str {
    text.strip_prefix(['#', '$']).unwrap_or(text)
}

fn transform(text: &str, tab_width: Option<i32>, line_endings: bool) -> String {
    let mut text = match tab_width {
        Some(width) => expand_tabs(text, width.max(0) as usize),
        None => text.to_owned(),
    };
    if line_endings {
        text = text.replace("\r\n", "\n").replace('\r', "\n");
    }
    text
}

/// Fills up to the next multiple of `width` columns, as an editor shows it.
fn expand_tabs(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut column = 0;
    for c in text.chars() {
        match c {
            '\t' => {
                let spaces = if width == 0 {
                    0
                } else {
                    width - column % width
                };
                out.push_str(&" ".repeat(spaces));
                column += spaces;
            }
            '\n' | '\r' => {
                out.push(c);
                column = 0;
            }
            _ => {
                out.push(c);
                column += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_text() {
        assert!(is_unsafe("sudo rm x\n"));
        assert!(is_unsafe("sudo rm x\rls"));
        assert!(!is_unsafe("sudo rm x"));
        assert!(!is_unsafe("rm x\n"));
    }

    #[test]
    fn prompts() {
        assert_eq!(without_prompt("$ ls"), " ls");
        assert_eq!(without_prompt("##"), "#");
        assert_eq!(without_prompt("ls $"), "ls $");
    }

    #[test]
    fn transformations() {
        assert_eq!(transform("a\tb\n\tc", Some(4), false), "a   b\n    c");
        assert_eq!(transform("a\tb", Some(0), false), "ab");
        assert_eq!(transform("\ta\r\nb\rc\n", None, true), "\ta\nb\nc\n");
    }
}
