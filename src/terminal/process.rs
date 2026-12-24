/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Finds out what is running in a terminal.

/// Name of the terminal's foreground process, unless that is `shell_pid`.
pub fn foreground(pty: &vte4::Pty, shell_pid: i32) -> Option<String> {
    let group = rustix::termios::tcgetpgrp(pty.fd()).ok()?;
    let pid = group.as_raw_nonzero().get();
    if pid == shell_pid {
        return None;
    }
    // The group's first process may be gone while others are still running.
    let name = std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| name_from_stat(&stat).map(str::to_owned));
    Some(name.unwrap_or_else(|| "Unknown".to_owned()))
}

/// The name is in parentheses and may contain some itself.
fn name_from_stat(stat: &str) -> Option<&str> {
    stat.get(stat.find('(')? + 1..stat.rfind(')')?)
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
}
