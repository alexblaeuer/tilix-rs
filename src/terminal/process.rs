/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Finds out what is running in a terminal.

use std::fs;

use rustix::termios::{LocalModes, tcgetattr, tcgetpgrp};

use crate::host;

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

/// `child` is what we started in the terminal.
fn foreground_group(pty: &vte4::Pty, child: i32) -> Option<i32> {
    if host::is_sandboxed() {
        // The terminal does not tell us about processes outside of the sandbox.
        return terminal_group_from_stat(&stat(child)?);
    }
    Some(tcgetpgrp(pty.fd()).ok()?.as_raw_nonzero().get())
}

/// The process in the foreground, unless that is `shell_pid`.
pub fn foreground_pid(pty: &vte4::Pty, shell_pid: i32) -> Option<i32> {
    foreground_group(pty, shell_pid).filter(|pid| *pid != shell_pid)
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
    let Some(pid) = foreground_group(pty, child) else {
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
pub fn active_name(pty: &vte4::Pty, child: i32) -> Option<String> {
    let group = foreground_group(pty, child)?;
    let mut pid = group;
    // Processes can come and go meanwhile, so this must not go on forever.
    for _ in 0..32 {
        let children = read(&format!("{pid}/task/{pid}/children")).unwrap_or_default();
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
    if host::is_sandboxed() {
        return host::read_proc(&format!("{pid}/cmdline")).map(|line| line.trim().to_owned());
    }
    let bytes = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let words = bytes.split(|b| *b == 0).filter(|word| !word.is_empty());
    let words: Vec<_> = words.map(String::from_utf8_lossy).collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn read(name: &str) -> Option<String> {
    if host::is_sandboxed() {
        return host::read_proc(name);
    }
    fs::read_to_string(format!("/proc/{name}")).ok()
}

fn stat(pid: i32) -> Option<String> {
    read(&format!("{pid}/stat"))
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

/// After the name come state, parent, process group, session, terminal and the
/// group that has the terminal.
fn number_from_stat(stat: &str, position: usize) -> Option<i32> {
    let rest = stat.get(stat.rfind(')')? + 1..)?;
    rest.split_whitespace().nth(position)?.parse().ok()
}

fn group_from_stat(stat: &str) -> Option<i32> {
    number_from_stat(stat, 2)
}

/// None without a terminal, which is -1.
fn terminal_group_from_stat(stat: &str) -> Option<i32> {
    number_from_stat(stat, 5).filter(|group| *group > 0)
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
        assert_eq!(
            terminal_group_from_stat("12 (a b) S 1 34 5 6 78 9"),
            Some(78)
        );
        assert_eq!(terminal_group_from_stat("12 (a) S 1 34 5 0 -1 9"), None);
    }

    #[test]
    fn this_process() {
        let pid = i32::try_from(std::process::id()).unwrap();
        assert!(command_line(pid).is_some_and(|line| line.contains("tilix")));
        assert!(name(pid).is_some());
    }
}
