/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Finds out what is running in a terminal.

use std::fs;

use rustix::termios::{LocalModes, tcgetattr, tcgetpgrp};

const SHELLS: &[&str] = &[
    "ash", "bash", "csh", "dash", "elvish", "fish", "ksh", "nu", "pwsh", "sh", "tcsh", "zsh",
];

/// Programs that connect to a shell somewhere else. They pass on single keys, but
/// what they print can be lines.
const CONNECTIONS: &[&str] = &[
    "docker",
    "kubectl",
    "login",
    "machinectl",
    "mosh-client",
    "podman",
    "script",
    "ssh",
    "su",
    "telnet",
];

/// What has the terminal, as far as that says something about its screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Foreground {
    /// The shell we started.
    Shell,
    /// Something that prints lines.
    Lines,
    /// Something that handles every key itself.
    Keys,
}

fn foreground_group(pty: &vte4::Pty) -> Option<i32> {
    Some(tcgetpgrp(pty.fd()).ok()?.as_raw_nonzero().get())
}

/// The process in the foreground, unless that is `shell_pid`.
pub fn foreground_pid(pty: &vte4::Pty, shell_pid: i32) -> Option<i32> {
    foreground_group(pty).filter(|pid| *pid != shell_pid)
}

/// Name of the terminal's foreground process, unless that is `shell_pid`.
pub fn foreground(pty: &vte4::Pty, shell_pid: i32) -> Option<String> {
    let pid = foreground_pid(pty, shell_pid)?;
    // The group's first process may be gone while others are still running.
    Some(name(pid).unwrap_or_else(|| "Unknown".to_owned()))
}

/// What has the terminal. `child_is_shell` tells whether we started a shell or
/// something that may be anything.
pub fn foreground_kind(pty: &vte4::Pty, child: i32, child_is_shell: bool) -> Foreground {
    let Some(pid) = foreground_group(pty) else {
        return Foreground::Lines;
    };
    let name = name(pid).unwrap_or_default();
    let is_shell = SHELLS.contains(&name.as_str());
    if pid == child && (child_is_shell || is_shell) {
        return Foreground::Shell;
    }
    let reads_lines = tcgetattr(pty.fd()).is_ok_and(|t| {
        t.local_modes
            .intersects(LocalModes::ICANON | LocalModes::ECHO)
    });
    if reads_lines || is_shell || CONNECTIONS.contains(&name.as_str()) {
        Foreground::Lines
    } else {
        Foreground::Keys
    }
}

/// Name of the process at the end of the chain that has the terminal, for
/// example that of an editor started by a script.
pub fn active_name(pty: &vte4::Pty) -> Option<String> {
    let group = foreground_group(pty)?;
    let mut pid = group;
    // Processes can come and go meanwhile, so this must not go on forever.
    for _ in 0..32 {
        let children = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"));
        let children = children.unwrap_or_default();
        let next = children
            .split_whitespace()
            .filter_map(|child| child.parse().ok())
            .rfind(|child| *child != pid && group_of(*child) == Some(group));
        match next {
            Some(child) => pid = child,
            None => break,
        }
    }
    name(pid)
}

/// The command line of a process, with spaces between its words.
pub fn command_line(pid: i32) -> Option<String> {
    let bytes = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let words = bytes.split(|b| *b == 0).filter(|word| !word.is_empty());
    let words: Vec<_> = words.map(String::from_utf8_lossy).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn stat(pid: i32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/stat")).ok()
}

fn name(pid: i32) -> Option<String> {
    name_from_stat(&stat(pid)?).map(str::to_owned)
}

fn group_of(pid: i32) -> Option<i32> {
    group_from_stat(&stat(pid)?)
}

/// The name is in parentheses and may contain some itself.
fn name_from_stat(stat: &str) -> Option<&str> {
    stat.get(stat.find('(')? + 1..stat.rfind(')')?)
}

/// After the name come state, parent and process group.
fn group_from_stat(stat: &str) -> Option<i32> {
    let rest = stat.get(stat.rfind(')')? + 1..)?;
    rest.split_whitespace().nth(2)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_names() {
        assert_eq!(name_from_stat("12 (vim) S 1"), Some("vim"));
        assert_eq!(name_from_stat("12 (a) (b) c) S 1"), Some("a) (b) c"));
        assert_eq!(name_from_stat("12"), None);
    }

    #[test]
    fn process_groups() {
        assert_eq!(group_from_stat("12 (a) b) S 1 34 5"), Some(34));
        assert_eq!(group_from_stat("12 (a)"), None);
    }

    #[test]
    fn this_process() {
        let pid = i32::try_from(std::process::id()).unwrap();
        assert!(command_line(pid).is_some_and(|line| line.contains("tilix")));
        assert!(name(pid).is_some());
    }
}
