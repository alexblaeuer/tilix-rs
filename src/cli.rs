/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Command line options.

use std::path::{Path, PathBuf};

use gio::prelude::*;
use glib::{OptionArg, OptionFlags};

use crate::profile;
use crate::session::TerminalRecord;

/// What one invocation asked for.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Options {
    pub working_directory: Option<PathBuf>,
    pub command: Option<String>,
    /// Session files to open instead of a new session.
    pub sessions: Vec<PathBuf>,
    /// UUID of the profile to use instead of the default one.
    pub profile: Option<String>,
    pub title: Option<String>,
    pub window_style: Option<String>,
    pub window_state: Option<WindowState>,
    /// Columns and rows of the first terminal.
    pub geometry: Option<(u32, u32)>,
    pub focus_window: bool,
    pub preferences: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowState {
    Maximized,
    Minimized,
    Fullscreen,
}

impl Options {
    /// The terminal these options ask for.
    pub fn terminal(&self, default_profile: impl FnOnce() -> String) -> TerminalRecord {
        let directory = self.working_directory.as_ref();
        TerminalRecord {
            profile: self.profile.clone().unwrap_or_else(default_profile),
            directory: directory.map_or_else(String::new, |d| d.to_string_lossy().into()),
            command: self.command.clone(),
            title: self.title.clone(),
            ..TerminalRecord::default()
        }
    }
}

pub fn add_options(app: &gtk::Application) {
    for (name, short, kind, description, value) in [
        (
            "working-directory",
            'w',
            OptionArg::String,
            "Set the working directory of the terminal",
            Some("DIRECTORY"),
        ),
        (
            "profile",
            'p',
            OptionArg::String,
            "Set the starting profile",
            Some("PROFILE_NAME"),
        ),
        (
            "title",
            't',
            OptionArg::String,
            "Set the title of the new terminal",
            Some("TITLE"),
        ),
        (
            "session",
            's',
            OptionArg::StringArray,
            "Open the specified session",
            Some("SESSION_NAME"),
        ),
        (
            "command",
            'e',
            OptionArg::String,
            "Execute the parameter as a command",
            Some("COMMAND"),
        ),
        (
            "maximize",
            '\0',
            OptionArg::None,
            "Maximize the terminal window",
            None,
        ),
        (
            "minimize",
            '\0',
            OptionArg::None,
            "Minimize the terminal window",
            None,
        ),
        (
            "full-screen",
            '\0',
            OptionArg::None,
            "Full-screen the terminal window",
            None,
        ),
        (
            "window-style",
            '\0',
            OptionArg::String,
            "Override the preferred window style to use, one of: normal,disable-csd,disable-csd-hide-toolbar,borderless",
            Some("WINDOW_STYLE"),
        ),
        (
            "focus-window",
            '\0',
            OptionArg::None,
            "Focus the existing window",
            None,
        ),
        (
            "geometry",
            '\0',
            OptionArg::String,
            "Set the window size; for example: 80x24 (COLSxROWS)",
            Some("GEOMETRY"),
        ),
        (
            "preferences",
            '\0',
            OptionArg::None,
            "Show the Tilix-rs preferences dialog directly",
            None,
        ),
        (
            "version",
            'v',
            OptionArg::None,
            "Show the Tilix and dependent component versions",
            None,
        ),
    ] {
        app.add_main_option(
            name,
            glib::Char::from(short as u8),
            OptionFlags::NONE,
            kind,
            description,
            value,
        );
    }
}

/// Reads the options of a local or forwarded invocation. An explicit working
/// directory wins over the directory the caller was in. Err is the exit code
/// after an invalid combination, which has been reported to the caller.
pub fn parse(command_line: &gio::ApplicationCommandLine) -> Result<Options, u8> {
    let dict = command_line.options_dict();
    let cwd = command_line.cwd();
    let sessions = dict.lookup::<Vec<String>>("session").ok().flatten();
    let sessions = sessions.unwrap_or_default();
    let text = |key: &str| {
        let value = dict.lookup::<String>(key).ok().flatten();
        value.filter(|v| !v.is_empty())
    };
    if !sessions.is_empty()
        && ["profile", "working-directory", "command"]
            .iter()
            .any(|key| dict.contains(key))
    {
        command_line.printerr_literal(
            "You cannot load a session and set a profile/working directory/execute command \
             option, please choose one or the other\n",
        );
        return Err(1);
    }
    // Tilix ignores a wrong name silently.
    let profile = text("profile").and_then(|name| {
        let uuid = profile::uuid_from_name(&name);
        if uuid.is_none() {
            command_line.printerr_literal(&format!("Ignoring as there is no profile '{name}'\n"));
        }
        uuid
    });
    let geometry = text("geometry").and_then(|value| {
        let size = parse_geometry(&value);
        if size.is_none() {
            command_line.printerr_literal(&format!(
                "Geometry string '{value}' is invalid and could not be parsed\n"
            ));
        }
        size
    });
    let window_state = [
        ("maximize", WindowState::Maximized),
        ("minimize", WindowState::Minimized),
        ("full-screen", WindowState::Fullscreen),
    ];
    let window_state = window_state.iter().find(|(key, _)| dict.contains(key));
    let requested = text("working-directory").and_then(|path| {
        let resolved = resolve_path(&path, cwd.as_deref());
        if resolved.is_dir() {
            Some(resolved)
        } else {
            command_line.printerr_literal(&format!(
                "Ignoring as '{}' is not a directory\n",
                resolved.display()
            ));
            None
        }
    });
    Ok(Options {
        sessions: sessions
            .iter()
            .map(|path| resolve_path(path, cwd.as_deref()))
            .collect(),
        working_directory: requested.or(cwd),
        command: text("command"),
        profile,
        title: text("title"),
        window_style: text("window-style"),
        window_state: window_state.map(|(_, state)| *state),
        geometry,
        focus_window: dict.contains("focus-window"),
        preferences: dict.contains("preferences"),
    })
}

/// Reads COLSxROWS, optionally followed by a position like +10-20. The position
/// is not used: GTK 4 cannot place windows.
fn parse_geometry(text: &str) -> Option<(u32, u32)> {
    let (columns, rest) = text.split_once('x')?;
    let end = rest.find(['+', '-']).unwrap_or(rest.len());
    let (rows, position) = rest.split_at(end);
    let valid = position.is_empty()
        || position.split_inclusive(['+', '-']).skip(1).count() == 2
            && position
                .split(['+', '-'])
                .skip(1)
                .all(|n| n.parse::<u32>().is_ok());
    let size = (columns.parse().ok()?, rows.parse().ok()?);
    (valid && size.0 > 0 && size.1 > 0).then_some(size)
}

/// Everything after `-e` or `-x` is the command, which GOption cannot express.
/// Folds it into a single `-e` argument and leaves earlier options alone.
pub fn fold_command(args: Vec<String>) -> Vec<String> {
    let Some(at) = args.iter().position(|a| a == "-e" || a == "-x") else {
        return args;
    };
    let rest = &args[at + 1..];
    let command = match rest {
        [] => return args,
        // A single argument is a complete command line, already quoted by the user.
        [single] => single.clone(),
        many => many
            .iter()
            .map(|a| quote_if_needed(a))
            .collect::<Vec<_>>()
            .join(" "),
    };
    let mut folded = args[..at].to_vec();
    folded.push("-e".to_owned());
    folded.push(command);
    folded
}

fn quote_if_needed(arg: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_./=:,+@%".contains(c);
    if !arg.is_empty() && arg.chars().all(plain) {
        arg.to_owned()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

/// Expands `~`, `$VAR` and `${VAR}`, then resolves against the caller's directory.
fn resolve_path(path: &str, cwd: Option<&Path>) -> PathBuf {
    let expanded = expand_vars(path, |name| std::env::var(name).ok());
    let expanded = match expanded.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            format!("{}{rest}", glib::home_dir().display())
        }
        _ => expanded,
    };
    match cwd {
        Some(cwd) => cwd.join(expanded),
        None => PathBuf::from(expanded),
    }
}

/// Unknown variables stay as they are, like in Tilix.
fn expand_vars(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let (name, len) = match after.strip_prefix('{') {
            Some(inner) => match inner.find('}') {
                Some(end) => (&inner[..end], end + 2),
                None => ("", 0),
            },
            None => {
                let end = after
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .unwrap_or(after.len());
                (&after[..end], end)
            }
        };
        match lookup(name).filter(|_| !name.is_empty()) {
            Some(value) => out.push_str(&value),
            None => out.push_str(&rest[at..at + 1 + len]),
        }
        rest = &after[len..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fold(args: &[&str]) -> Vec<String> {
        fold_command(args.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn command_swallows_the_rest() {
        assert_eq!(
            fold(&["tilix", "-w", "/tmp", "-x", "ls", "-l", "my file"]),
            ["tilix", "-w", "/tmp", "-e", "ls -l 'my file'"]
        );
    }

    #[test]
    fn single_command_is_untouched() {
        assert_eq!(
            fold(&["tilix", "-e", "ls 'a b'"]),
            ["tilix", "-e", "ls 'a b'"]
        );
        assert_eq!(fold(&["tilix", "-e"]), ["tilix", "-e"]);
        assert_eq!(fold(&["tilix"]), ["tilix"]);
    }

    #[test]
    fn folded_command_round_trips() {
        let args = ["it's", "", "a\"b", "$HOME", "ü x"];
        let mut all = vec!["tilix", "-e"];
        all.extend(args);
        let parsed = glib::shell_parse_argv(&fold(&all)[2]).unwrap();
        let parsed: Vec<_> = parsed.iter().map(|s| s.to_str().unwrap()).collect();
        assert_eq!(parsed, args);
    }

    #[test]
    fn geometry() {
        assert_eq!(parse_geometry("80x24"), Some((80, 24)));
        assert_eq!(parse_geometry("100x30+5-10"), Some((100, 30)));
        for bad in ["", "80", "0x24", "80xa", "80x24+5", "80x24+5+", "80x24+a+b"] {
            assert_eq!(parse_geometry(bad), None, "{bad}");
        }
    }

    #[test]
    fn variables() {
        let env = |n: &str| (n == "A").then(|| "/a".to_owned());
        assert_eq!(
            expand_vars("$A/x/${A}/$B/${B}/$/${", env),
            "/a/x//a/$B/${B}/$/${"
        );
        assert_eq!(expand_vars("$AB", env), "$AB");
    }

    #[test]
    fn relative_paths_use_the_callers_directory() {
        assert_eq!(
            resolve_path("sub", Some(Path::new("/x"))),
            Path::new("/x/sub")
        );
        assert_eq!(resolve_path("/y", Some(Path::new("/x"))), Path::new("/y"));
    }
}
