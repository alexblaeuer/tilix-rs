/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Actions that run when the output matches a pattern.

use gio::prelude::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use vte4::prelude::*;

use super::TerminalPane;
use crate::{csv, shell};

const NOTIFICATION_TITLE: &str = "Tilix-rs Custom Notification";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    UpdateState,
    ExecuteCommand,
    SendNotification,
    UpdateTitle,
    PlayBell,
    SendText,
    InsertPassword,
    UpdateBadge,
    RunProcess,
}

impl Action {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "UpdateState" => Self::UpdateState,
            "ExecuteCommand" => Self::ExecuteCommand,
            "SendNotification" => Self::SendNotification,
            "UpdateTitle" => Self::UpdateTitle,
            "PlayBell" => Self::PlayBell,
            "SendText" => Self::SendText,
            "InsertPassword" => Self::InsertPassword,
            "UpdateBadge" => Self::UpdateBadge,
            "RunProcess" => Self::RunProcess,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Trigger {
    regex: glib::Regex,
    action: Action,
    parameters: String,
}

/// A trigger that waits for its turn.
#[derive(Clone, Debug)]
pub struct Found {
    trigger: Trigger,
    /// All of the text it found, then the groups.
    groups: Vec<String>,
    /// Whether a program other than the shell had the terminal.
    by_program: bool,
}

impl Trigger {
    fn parse(line: &str) -> Result<Self, String> {
        let mut values = csv::split(line).into_iter();
        let pattern = values.next().filter(|p| !p.is_empty());
        let pattern = pattern.ok_or("it has no pattern")?;
        let action = values.next().unwrap_or_default();
        let action = Action::from_name(&action).ok_or(format!("'{action}' is not an action"))?;
        let regex = glib::Regex::new(
            &pattern,
            glib::RegexCompileFlags::MULTILINE | glib::RegexCompileFlags::OPTIMIZE,
            glib::RegexMatchFlags::DEFAULT,
        );
        Ok(Self {
            regex: regex.map_err(|e| e.to_string())?.ok_or("no pattern")?,
            action,
            parameters: values.next().unwrap_or_default(),
        })
    }
}

/// Everything the triggers find in a text, in the order it appears there.
fn find(triggers: &[Trigger], text: &str) -> Vec<(Trigger, Vec<String>)> {
    let subject = glib::GString::from(text.replace('\0', ""));
    let mut all = Vec::new();
    for trigger in triggers {
        let flags = glib::RegexMatchFlags::DEFAULT;
        let Ok(found) = trigger.regex.match_(subject.as_gstr(), flags) else {
            continue;
        };
        while found.matches() {
            let start = found.fetch_pos(0).map_or(0, |(start, _)| start);
            let groups: Vec<String> = (0..=trigger.regex.capture_count())
                .map(|n| found.fetch(n).map(Into::into).unwrap_or_default())
                .collect();
            // An empty match would be found in any output.
            if !groups[0].is_empty() {
                all.push((start, (trigger.clone(), groups)));
            }
            if found.next().is_err() {
                break;
            }
        }
    }
    all.sort_by_key(|(start, _)| *start);
    all.into_iter().map(|(_, found)| found).collect()
}

/// The value of one of the `name=value;name=value` pairs. The text is split before
/// anything from the terminal gets into it.
fn parameter<'a>(parameters: &'a str, name: &str) -> Option<&'a str> {
    parameters.split(';').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key.trim() == name).then(|| value.trim())
    })
}

/// Control characters would act like keys that the user pressed.
fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

impl TerminalPane {
    /// Reads the triggers of all terminals and of this profile.
    pub(super) fn load_triggers(&self) {
        let lines = [self.global(), &self.profile()].map(|settings| settings.strv("triggers"));
        let triggers = lines.iter().flatten().filter_map(|line| {
            Trigger::parse(line)
                .inspect_err(|e| glib::g_warning!("tilix-rs", "Trigger '{line}' is left out: {e}"))
                .ok()
        });
        self.imp().triggers.replace(triggers.collect());
    }

    /// Checks what was printed on the normal screen since the last time.
    pub(super) fn check_triggers(&self) {
        let imp = self.imp();
        let vte = self.vte();
        let (column, row) = vte.cursor_position();
        let last = imp.trigger_position.get();
        let page = vte.row_count();
        let columns = imp.trigger_columns.replace(vte.column_count());
        if columns != vte.column_count() || row + page < last.0 {
            // The rows have new numbers, so there is no telling what is new.
            imp.trigger_position.set((row, column));
            return;
        }
        if (row, column) <= last {
            return;
        }
        imp.trigger_position.set((row, column));
        if imp.triggers.borrow().is_empty() {
            return;
        }
        let limit: i64 = self.global().int("triggers-lines").max(1).into();
        let (first_row, first_column) =
            if !self.global().boolean("trigger-unlimit-lines") && row - last.0 > limit {
                (row - limit, 0)
            } else {
                last
            };
        let (text, _) =
            vte.text_range_format(vte4::Format::Text, first_row, first_column, row, column);
        let found = find(&imp.triggers.borrow(), &text.unwrap_or_default());
        if found.is_empty() {
            return;
        }
        let by_program = self.running_process().is_some();
        let found = found.into_iter().map(|(trigger, groups)| Found {
            trigger,
            groups,
            by_program,
        });
        let waiting = !imp.found_triggers.borrow().is_empty();
        imp.found_triggers.borrow_mut().extend(found);
        if waiting {
            return;
        }
        // Not from within VTE's signal, since actions can change the terminal. One at
        // a time, so that many of them do not block the window.
        glib::idle_add_local(glib::clone!(
            #[weak(rename_to = pane)]
            self,
            #[upgrade_or]
            glib::ControlFlow::Break,
            move || {
                let next = pane.imp().found_triggers.borrow().front().cloned();
                let Some(found) = next else {
                    return glib::ControlFlow::Break;
                };
                pane.run_trigger(&found);
                // Only now, as an empty queue means that nothing is running.
                pane.imp().found_triggers.borrow_mut().pop_front();
                glib::ControlFlow::Continue
            }
        ));
    }

    fn run_trigger(&self, found: &Found) {
        let imp = self.imp();
        let Found {
            trigger,
            groups,
            by_program,
        } = found;
        let parameters = trigger.parameters.as_str();
        let expand = |text: &str| shell::expand(text, groups, |name| self.variable(name));
        match trigger.action {
            Action::UpdateState => {
                let value = |name| parameter(parameters, name).map(expand);
                let (host, user) = (value("hostname"), value("username"));
                let directory = value("directory");
                if host.is_some() || user.is_some() || directory.is_some() {
                    imp.location.borrow_mut().set(
                        host.as_deref(),
                        user.as_deref(),
                        directory.as_deref(),
                        *by_program,
                    );
                    self.location_changed();
                }
            }
            Action::ExecuteCommand => {
                let command = shell::prepare(parameters, groups, |name| self.variable(name));
                if let Err(error) = command.run(&self.local_directory()) {
                    glib::g_warning!("tilix-rs", "Could not run a trigger's command: {error}");
                }
            }
            Action::SendNotification => {
                let title = parameter(parameters, "title").map(expand);
                let body = parameter(parameters, "body").unwrap_or(parameters);
                if !self.has_keyboard() {
                    self.notify_user(
                        title.as_deref().unwrap_or(NOTIFICATION_TITLE),
                        &expand(body),
                    );
                }
            }
            // Variables stay in these two, so that they follow the terminal.
            Action::UpdateTitle => {
                let escaped: Vec<String> = groups
                    .iter()
                    .map(|g| glib::markup_escape_text(g).into())
                    .collect();
                let title = shell::expand(parameters, &escaped, |_| None);
                imp.title_override
                    .replace(Some(title).filter(|t| !t.is_empty()));
                self.queue_title_update();
            }
            Action::UpdateBadge => {
                let badge = shell::expand(parameters, groups, |_| None);
                imp.badge_override
                    .replace(Some(badge).filter(|t| !t.is_empty()));
                self.queue_title_update();
            }
            Action::PlayBell => WidgetExt::display(self).beep(),
            Action::SendText => {
                let groups: Vec<String> = groups.iter().map(|g| printable(g)).collect();
                let text = shell::expand(parameters, &groups, |name| {
                    self.variable(name).map(|value| printable(&value))
                });
                self.feed(&text);
            }
            Action::InsertPassword => {
                self.actions().activate_action("insert-password", None);
            }
            Action::RunProcess => self.feed_output(parameters, groups),
        }
    }

    /// Runs a command and types what it prints.
    fn feed_output(&self, parameters: &str, groups: &[String]) {
        let groups: Vec<String> = groups.iter().map(|g| printable(g)).collect();
        let command = shell::prepare(parameters, &groups, |name| {
            self.variable(name).map(|value| printable(&value))
        });
        let failed = |error| {
            glib::g_warning!("tilix-rs", "Could not run a trigger's process: {error}");
        };
        let process =
            match command.start(&self.local_directory(), gio::SubprocessFlags::STDOUT_PIPE) {
                Ok(process) => process,
                Err(error) => return failed(error),
            };
        process.communicate_utf8_async(
            None,
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to = pane)]
                self,
                move |result| match result {
                    Ok((output, _)) => pane.feed(&output.unwrap_or_default()),
                    Err(error) => failed(error),
                }
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triggers(lines: &[&str]) -> Vec<Trigger> {
        lines.iter().map(|l| Trigger::parse(l).unwrap()).collect()
    }

    #[test]
    fn settings_lines() {
        let line = r#""(\w+)@(\w+):(.*)\$",UpdateState,"username=$1;hostname=$2,x""#;
        let trigger = Trigger::parse(line).unwrap();
        assert_eq!(trigger.action, Action::UpdateState);
        assert_eq!(trigger.parameters, "username=$1;hostname=$2,x");
        assert!(Trigger::parse("(,PlayBell,").is_err());
        assert!(Trigger::parse("a,Nothing,").is_err());
        assert!(Trigger::parse(",PlayBell,").is_err());
        assert!(Trigger::parse("a,PlayBell").is_ok());
    }

    #[test]
    fn matches_in_order_with_groups() {
        let triggers = triggers(&["^b(\\d)?,PlayBell,", "a(.),SendText,x"]);
        let found = find(&triggers, "ax é\nb1\nab\nb");
        let groups: Vec<_> = found.iter().map(|(_, groups)| groups.join("|")).collect();
        assert_eq!(groups, ["ax|x", "b1|1", "ab|b", "b|"]);
    }

    #[test]
    fn empty_matches_do_not_count() {
        assert!(find(&triggers(&["x*,PlayBell,"]), "abc").is_empty());
    }

    #[test]
    fn pairs() {
        let text = "title=$1; body = a=b ;x";
        assert_eq!(parameter(text, "title"), Some("$1"));
        assert_eq!(parameter(text, "body"), Some("a=b"));
        assert_eq!(parameter(text, "x"), None);
    }

    #[test]
    fn typed_text_has_no_keys_in_it() {
        assert_eq!(printable("a\r\n\x1b[Aé\x03"), "a[Aé");
    }
}
