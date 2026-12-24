/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Command line options.

use std::path::{Path, PathBuf};

use gio::prelude::*;
use glib::{OptionArg, OptionFlags};

/// What one invocation asked for.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Options {
    pub working_directory: Option<PathBuf>,
    pub command: Option<String>,
    /// Session files to open instead of a new session.
    pub sessions: Vec<PathBuf>,
}

pub fn add_options(app: &gtk::Application) {
    app.add_main_option(
        "working-directory",
        glib::Char::from(b'w'),
        OptionFlags::NONE,
        OptionArg::String,
        "Set the working directory of the terminal",
        Some("DIRECTORY"),
    );
    app.add_main_option(
        "session",
        glib::Char::from(b's'),
        OptionFlags::NONE,
        OptionArg::StringArray,
        "Open the specified session",
        Some("SESSION_NAME"),
    );
    app.add_main_option(
        "command",
        glib::Char::from(b'e'),
        OptionFlags::NONE,
        OptionArg::String,
        "Execute the parameter as a command",
        Some("COMMAND"),
    );
    app.add_main_option(
        "version",
        glib::Char::from(b'v'),
        OptionFlags::NONE,
        OptionArg::None,
        "Show the Tilix and dependent component versions",
        None,
    );
}

/// Reads the options of a local or forwarded invocation. An explicit working
/// directory wins over the directory the caller was in. Err is the exit code
/// after an invalid combination, which has been reported to the caller.
pub fn parse(command_line: &gio::ApplicationCommandLine) -> Result<Options, u8> {
    let dict = command_line.options_dict();
    let cwd = command_line.cwd();
    let sessions = dict.lookup::<Vec<String>>("session").ok().flatten();
    let sessions = sessions.unwrap_or_default();
    if !sessions.is_empty() && (dict.contains("working-directory") || dict.contains("command")) {
        command_line.printerr_literal(
            "You cannot load a session and set a profile/working directory/execute command \
             option, please choose one or the other\n",
        );
        return Err(1);
    }
    let requested = dict
        .lookup::<String>("working-directory")
        .ok()
        .flatten()
        .and_then(|path| {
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
        command: dict.lookup::<String>("command").ok().flatten(),
    })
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
