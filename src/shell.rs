/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Runs commands from the settings with text that comes out of a terminal.
//!
//! Tilix pastes such text into the command, so that whatever a remote machine
//! prints can end up being run. Here the shell gets it as arguments, which it
//! never reads as code.

use std::path::Path;

/// A script and the values it refers to by position.
#[derive(Debug, PartialEq)]
pub struct Command {
    pub script: String,
    pub values: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Quote {
    None,
    Single,
    Double,
}

/// Puts quotes around a word that needs them.
pub fn quote(word: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_./=:,+@%".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// Does the same for a path, where a tilde at the start keeps its meaning.
pub fn quote_path(path: &str) -> String {
    match path.strip_prefix("~/") {
        Some("") => path.to_owned(),
        Some(rest) => format!("~/{}", quote(rest)),
        None if path == "~" => path.to_owned(),
        None => quote(path),
    }
}

/// Replaces `$0` (the whole match), `$1` and so on, and `${name}` where `lookup`
/// knows the name. Each stays one word, also without quotes. Inside of single
/// quotes nothing is replaced, as the shell would not do it either.
pub fn prepare(
    template: &str,
    groups: &[String],
    lookup: impl Fn(&str) -> Option<String>,
) -> Command {
    let mut script = String::new();
    let mut values = Vec::new();
    let mut quote = Quote::None;
    let mut rest = template;
    while let Some(c) = rest.chars().next() {
        let mut length = c.len_utf8();
        match (c, quote) {
            ('\\', Quote::None | Quote::Double) => {
                length += rest[1..].chars().next().map_or(0, char::len_utf8);
            }
            ('\'', Quote::None) => quote = Quote::Single,
            ('\'', Quote::Single) => quote = Quote::None,
            ('"', Quote::None) => quote = Quote::Double,
            ('"', Quote::Double) => quote = Quote::None,
            ('$', Quote::None | Quote::Double) => {
                if let Some((value, used)) = variable(&rest[1..], groups, &lookup) {
                    values.push(value);
                    let reference = format!("${{{}}}", values.len());
                    if quote == Quote::None {
                        script.push_str(&format!("\"{reference}\""));
                    } else {
                        script.push_str(&reference);
                    }
                    rest = &rest[1 + used..];
                    continue;
                }
            }
            _ => {}
        }
        script.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    Command { script, values }
}

/// Does the same for text that is not a command, where quotes mean nothing.
pub fn expand(
    template: &str,
    groups: &[String],
    lookup: impl Fn(&str) -> Option<String>,
) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match variable(rest, groups, &lookup) {
            Some((value, used)) => {
                out.push_str(&value);
                rest = &rest[used..];
            }
            None => out.push('$'),
        }
    }
    out.push_str(rest);
    out
}

/// The value of what follows a dollar sign, and how long that is.
fn variable(
    text: &str,
    groups: &[String],
    lookup: impl Fn(&str) -> Option<String>,
) -> Option<(String, usize)> {
    let braced = text
        .strip_prefix('{')
        .and_then(|inner| Some(&inner[..inner.find('}')?]));
    let is_number = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let (name, used) = match braced {
        Some(name) => (name, name.len() + 2),
        None => {
            let end = text.find(|c: char| !c.is_ascii_digit());
            let name = &text[..end.unwrap_or(text.len())];
            (name, name.len())
        }
    };
    if is_number(name) {
        // A group that does not exist is empty, never one of our own values.
        let group = name.parse().ok().and_then(|n: usize| groups.get(n));
        return Some((group.cloned().unwrap_or_default(), used));
    }
    Some((lookup(name).filter(|_| braced.is_some())?, used))
}

impl Command {
    /// Starts the command without waiting for it.
    pub fn run(&self, directory: &Path) -> Result<(), glib::Error> {
        self.start(directory, gio::SubprocessFlags::NONE)
            .map(|_| ())
    }

    pub fn start(
        &self,
        directory: &Path,
        flags: gio::SubprocessFlags,
    ) -> Result<gio::Subprocess, glib::Error> {
        let launcher = gio::SubprocessLauncher::new(flags);
        if directory.is_dir() {
            launcher.set_cwd(directory);
        }
        let mut argv = vec!["/bin/sh", "-c", &self.script, "sh"];
        argv.extend(self.values.iter().map(String::as_str));
        let argv: Vec<&std::ffi::OsStr> = argv.into_iter().map(AsRef::as_ref).collect();
        launcher.spawn(&argv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepared(template: &str, groups: &[&str]) -> Command {
        let groups: Vec<String> = groups.iter().map(|g| (*g).to_owned()).collect();
        prepare(template, &groups, |name| {
            (name == "title").then(|| "$(id)".to_owned())
        })
    }

    /// What the shell makes of it.
    fn output(template: &str, groups: &[&str]) -> String {
        let command = prepared(template, groups);
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", &command.script, "sh"])
            .args(&command.values)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn values_are_never_code() {
        for evil in [
            "; echo x",
            "$(echo x)",
            "`echo x`",
            "\"; echo x; \"",
            "' x",
            "*",
            "a  b",
        ] {
            for template in [
                "printf %s $1",
                "printf %s \"$1\"",
                "printf %s ${1}",
                "printf %s \"${1}\"",
            ] {
                assert_eq!(output(template, &["", evil]), evil, "{template}");
            }
        }
        assert_eq!(output("printf %s ${title}", &[]), "$(id)");
    }

    #[test]
    fn paths() {
        assert_eq!(quote_path("~"), "~");
        assert_eq!(quote_path("~/"), "~/");
        assert_eq!(quote_path("~/a b"), "~/'a b'");
        assert_eq!(quote_path("~b/it's"), r"'~b/it'\''s'");
        assert_eq!(quote_path(""), "''");
    }

    #[test]
    fn single_quotes_and_escapes_stay() {
        assert_eq!(output("printf %s '$1'", &["", "a"]), "$1");
        assert_eq!(output(r"printf %s \$1", &["", "a"]), "$1");
        assert_eq!(output("printf %s \"it's $1\"", &["", "a"]), "it's a");
    }

    #[test]
    fn groups_by_number() {
        let groups: Vec<String> = (0..12).map(|n| format!("g{n}")).collect();
        let groups: Vec<&str> = groups.iter().map(String::as_str).collect();
        assert_eq!(output("printf '%s ' $0 $1 $10x", &groups), "g0 g1 g10x ");
        // Not the value that happens to be in second place.
        assert_eq!(output("printf %s-%s $0 $2", &["all"]), "all-");
    }

    #[test]
    fn text_without_a_shell() {
        let groups = ["a b".to_owned(), "$1 ${title}".to_owned()];
        let expand = |text| {
            expand(text, &groups, |name| {
                (name == "title").then(|| "T".to_owned())
            })
        };
        // Values are not looked at again.
        assert_eq!(expand("'$0' ${1} $2."), "'a b' $1 ${title} .");
        assert_eq!(expand("${title} ${x} $title $"), "T ${x} $title $");
    }

    #[test]
    fn other_variables_are_for_the_shell() {
        let command = prepared("echo $HOME ${HOME} $title $ $", &[]);
        assert_eq!(command.script, "echo $HOME ${HOME} $title $ $");
        assert!(command.values.is_empty());
    }
}
