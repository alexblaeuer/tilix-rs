/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Makes shells report their directory to the terminal.
//!
//! VTE has a script for this in /etc/profile.d, which Debian, Ubuntu and Arch only
//! load in login shells. Other bash shells get a command for their first prompt
//! that loads it. Tilix leaves this to the user.

use std::path::Path;

use crate::host;

/// Arch uses the second name, and some systems have both.
const VTE_SCRIPTS: [&str; 2] = ["/etc/profile.d/vte-2.91.sh", "/etc/profile.d/vte.sh"];

/// ~/.bashrc may put commands of its own around this one.
const PROMPT_COMMAND: &str = r#"PROMPT_COMMAND=eval "$TILIX_RS_INIT""#;

/// The script replaces PROMPT_COMMAND, so what else is in there is put back. The
/// exit status stays as it is for the commands of the user. Without `unset`, the
/// programs in the terminal would inherit the variables.
const INIT: &str = r#"TILIX_RS_INIT=__tilix_rs_osc7() { local status=$?; declare -F __vte_osc7 >/dev/null && __vte_osc7; return $status; }
__tilix_rs_init='eval "$TILIX_RS_INIT"'
__tilix_rs_commands=("${PROMPT_COMMAND[@]//"$__tilix_rs_init"/__tilix_rs_osc7}")
for __tilix_rs_init in /etc/profile.d/vte-2.91.sh /etc/profile.d/vte.sh; do
[ -r "$__tilix_rs_init" ] && . "$__tilix_rs_init" && break
done
unset PROMPT_COMMAND TILIX_RS_INIT
PROMPT_COMMAND=("${__tilix_rs_commands[@]}")
unset __tilix_rs_init __tilix_rs_commands
__tilix_rs_osc7"#;

fn shell_name(shell: &str) -> &str {
    shell.rsplit('/').next().unwrap_or(shell)
}

/// Variables that make a shell which is not a login shell load the script of VTE.
pub fn environment(shell: &str) -> Vec<String> {
    // Somebody who exports a PROMPT_COMMAND wants to have that one.
    if shell_name(shell) != "bash" || std::env::var_os("PROMPT_COMMAND").is_some() {
        return Vec::new();
    }
    vec![PROMPT_COMMAND.to_owned(), INIT.to_owned()]
}

/// The file that a shell reads at its start and the lines to add there, for shells
/// that the script of VTE supports.
pub fn manual_setup(shell: &str) -> Option<(&'static str, String)> {
    // The script only keeps the commands that are there if they are in an array.
    let (file, keep_commands) = match shell_name(shell) {
        "bash" => ("~/.bashrc", "    declare -a PROMPT_COMMAND\n"),
        "zsh" => ("~/.zshrc", ""),
        _ => return None,
    };
    let script = VTE_SCRIPTS
        .into_iter()
        .find(|script| host::is_file(Path::new(script)))?;
    let lines = format!("if [ -n \"$VTE_VERSION\" ]; then\n{keep_commands}    . {script}\nfi");
    Some((file, lines))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::process::{Command, Stdio};

    use super::*;

    /// What an interactive bash with this ~/.bashrc prints for `input`.
    fn bash(name: &str, bashrc: &str, input: &str) -> String {
        let file = std::env::temp_dir().join(format!("tilix-rs-{}-{name}", std::process::id()));
        fs::write(&file, bashrc).unwrap();
        let variables = [PROMPT_COMMAND, INIT].map(|v| v.split_once('=').unwrap());
        let mut child = Command::new("bash")
            .args(["--noprofile", "--rcfile"])
            .arg(&file)
            .arg("-i")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("TERM", "xterm-256color")
            .env("VTE_VERSION", "7600")
            .envs(variables)
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        fs::remove_file(&file).unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    fn has_script() -> bool {
        let found = VTE_SCRIPTS.iter().any(|script| Path::new(script).exists());
        if !found {
            eprintln!("skipped: VTE's script is not installed");
        }
        found
    }

    /// How often the shell reported this directory.
    fn reports(output: &str, directory: &str) -> usize {
        let ends = |part: &&str| {
            part.split('\x1b')
                .next()
                .is_some_and(|uri| uri.trim_start_matches(|c| c != '/') == directory)
        };
        output.split("]7;file://").skip(1).filter(ends).count()
    }

    #[test]
    fn bash_reports_its_directory() {
        if !has_script() {
            return;
        }
        let output = bash("plain", "", "cd /usr\n");
        assert_eq!(reports(&output, "/"), 1, "{output:?}");
        assert_eq!(reports(&output, "/usr"), 1, "{output:?}");
    }

    #[test]
    fn commands_of_the_user_stay() {
        if !has_script() {
            return;
        }
        let configurations = [
            r#"PROMPT_COMMAND="echo mine; $PROMPT_COMMAND""#,
            r#"PROMPT_COMMAND="$PROMPT_COMMAND; echo mine""#,
            "PROMPT_COMMAND+=('echo mine')",
            r#"PROMPT_COMMAND=('echo mine' "${PROMPT_COMMAND[@]}")"#,
        ];
        for (number, bashrc) in configurations.iter().enumerate() {
            let output = bash(&format!("user{number}"), bashrc, "cd /usr\n");
            assert_eq!(output.matches("mine").count(), 2, "{bashrc}: {output:?}");
            assert_eq!(reports(&output, "/usr"), 1, "{bashrc}: {output:?}");
        }
        let replaced = bash("replaced", "PROMPT_COMMAND='echo mine'", "cd /usr\n");
        assert_eq!(replaced.matches("mine").count(), 2, "{replaced:?}");
    }

    #[test]
    fn manual_setup_works_and_keeps_commands() {
        let Some((_, lines)) = manual_setup("/bin/bash") else {
            return;
        };
        let bashrc = format!("PROMPT_COMMAND='echo mine'\n{lines}\n");
        let output = bash("manual", &bashrc, "cd /usr\n");
        assert_eq!(output.matches("mine").count(), 2, "{output:?}");
        assert_eq!(reports(&output, "/usr"), 1, "{output:?}");
    }

    #[test]
    fn exit_status_stays() {
        let bashrc = r#"PROMPT_COMMAND="$PROMPT_COMMAND; echo status=\$?""#;
        let output = bash("status", bashrc, "(exit 7)\n");
        assert!(output.contains("status=7"), "{output:?}");
    }

    #[test]
    fn programs_do_not_inherit_the_variables() {
        let output = bash("inherit", "", "env\n");
        assert!(output.contains("VTE_VERSION=7600"), "{output:?}");
        assert!(!output.contains("PROMPT_COMMAND"), "{output:?}");
        assert!(!output.contains("TILIX_RS"), "{output:?}");
    }

    #[test]
    fn only_bash_and_zsh_have_a_manual_setup() {
        assert!(environment("/usr/bin/zsh").is_empty());
        assert_eq!(manual_setup("/usr/bin/fish"), None);
        if has_script() {
            assert_eq!(manual_setup("/bin/bash").unwrap().0, "~/.bashrc");
            assert_eq!(manual_setup("/usr/bin/zsh").unwrap().0, "~/.zshrc");
        }
    }
}
