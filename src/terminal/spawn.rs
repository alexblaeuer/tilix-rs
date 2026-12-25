/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Works out what to run in a terminal and with which environment.

use std::path::Path;

use gio::prelude::*;

use super::shell_setup;
use crate::{host, settings, vte_info};

const KNOWN_SHELLS: &[&str] = &[
    "/bin/bash",
    "/usr/bin/bash",
    "/bin/zsh",
    "/usr/bin/zsh",
    "/bin/tcsh",
    "/usr/bin/tcsh",
    "/bin/ksh",
    "/usr/bin/ksh",
    "/bin/csh",
    "/bin/sh",
];

#[derive(Debug, PartialEq)]
pub struct Launch {
    pub argv: Vec<String>,
    pub flags: glib::SpawnFlags,
    /// Variables that only this program needs.
    pub environment: Vec<String>,
}

/// The user's shell: passwd entry, then $SHELL, then a list of known shells.
pub fn user_shell() -> String {
    if host::is_sandboxed() {
        return host::user_shell().unwrap_or_else(|| "/bin/sh".to_owned());
    }
    vte_info::user_shell()
        .filter(|s| Path::new(s).exists())
        .or_else(|| std::env::var("SHELL").ok().filter(|s| !s.is_empty()))
        .or_else(|| {
            let found = KNOWN_SHELLS.iter().find(|s| Path::new(s).exists());
            found.map(|s| s.to_string())
        })
        .unwrap_or_else(|| "/bin/sh".to_owned())
}

/// An explicit command wins, then the profile's custom command, then the shell.
pub fn launch(profile: &gio::Settings, command: Option<&str>) -> Result<Launch, glib::Error> {
    let custom = profile
        .boolean("use-custom-command")
        .then(|| profile.string("custom-command").to_string());
    let command = command
        .filter(|c| !c.is_empty())
        .map(str::to_owned)
        .or(custom);
    match command {
        Some(command) => command_launch(&command),
        None => {
            let (shell, login) = (user_shell(), profile.boolean("login-shell"));
            // Login shells load the script themselves.
            let environment = if login {
                Vec::new()
            } else {
                shell_setup::environment(&shell)
            };
            let launch = if host::is_sandboxed() {
                host_shell_launch(shell, login)
            } else {
                shell_launch(&shell, login)
            };
            Ok(Launch {
                environment,
                ..launch
            })
        }
    }
}

fn command_launch(command: &str) -> Result<Launch, glib::Error> {
    let argv = glib::shell_parse_argv(command)?;
    Ok(Launch {
        argv: argv
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect(),
        flags: glib::SpawnFlags::SEARCH_PATH | glib::SpawnFlags::SEARCH_PATH_FROM_ENVP,
        environment: Vec::new(),
    })
}

fn shell_launch(shell: &str, login: bool) -> Launch {
    let mut argv = vec![shell.to_owned()];
    let mut flags = glib::SpawnFlags::SEARCH_PATH_FROM_ENVP;
    if login {
        // A dash in argv[0] is how a shell learns that it is a login shell.
        argv.push(format!("-{shell}"));
        flags |= glib::SpawnFlags::FILE_AND_ARGV_ZERO;
    }
    Launch {
        argv,
        flags,
        environment: Vec::new(),
    }
}

/// Flatpak cannot set argv[0], but shells also have an option for this.
fn host_shell_launch(shell: String, login: bool) -> Launch {
    let mut argv = vec![shell];
    if login {
        argv.push("-l".to_owned());
    }
    Launch {
        argv,
        flags: glib::SpawnFlags::DEFAULT,
        environment: Vec::new(),
    }
}

/// Variables added to the environment of the child.
pub fn environment(uuid: &str, working_directory: &Path, quake: bool) -> Vec<String> {
    let mut env = vec![
        format!("TILIX_ID={uuid}"),
        // Lets the shell show the right path when it goes through symlinks.
        format!("PWD={}", working_directory.display()),
    ];
    if quake {
        env.push("TILIX_QUAKE=1".to_owned());
    }
    if settings::global().boolean("set-proxy-env") {
        env.extend(proxy_environment());
    }
    env
}

/// Proxy variables from the desktop's manual proxy settings.
fn proxy_environment() -> Vec<String> {
    let Some(proxy) = settings::foreign("org.gnome.system.proxy") else {
        return Vec::new();
    };
    if proxy.string("mode") != "manual" {
        return Vec::new();
    }
    let mut env = Vec::new();
    for (child, url_scheme, variable) in [
        ("http", "http", "http_proxy"),
        ("https", "http", "https_proxy"),
        ("ftp", "http", "ftp_proxy"),
        ("socks", "socks", "all_proxy"),
    ] {
        let scheme = proxy.child(child);
        let credentials = (child == "http" && scheme.boolean("use-authentication")).then(|| {
            (
                scheme.string("authentication-user").to_string(),
                scheme.string("authentication-password").to_string(),
            )
        });
        let url = proxy_url(
            url_scheme,
            &scheme.string("host"),
            scheme.int("port"),
            credentials,
        );
        env.extend(url.map(|url| format!("{variable}={url}")));
    }
    let ignored = proxy.strv("ignore-hosts");
    if !ignored.is_empty() {
        env.push(format!("no_proxy={}", ignored.join(Some(","))));
    }
    env
}

fn proxy_url(
    scheme: &str,
    host: &str,
    port: i32,
    credentials: Option<(String, String)>,
) -> Option<String> {
    if host.is_empty() || port == 0 {
        return None;
    }
    let escape = |s: &str| glib::Uri::escape_string(s, None, false);
    let login = match credentials {
        Some((user, _)) if user.is_empty() => String::new(),
        Some((user, password)) if password.is_empty() => format!("{}@", escape(&user)),
        Some((user, password)) => format!("{}:{}@", escape(&user), escape(&password)),
        None => String::new(),
    };
    Some(format!("{scheme}://{login}{host}:{port}/"))
}

/// Text for the bar shown when a child has ended, from its wait status.
pub fn exit_message(status: i32) -> String {
    let signal = status & 0x7f;
    match signal {
        0 => format!(
            "The child process exited normally with status {}",
            (status >> 8) & 0xff
        ),
        0x7f => "The child process was aborted.".to_owned(),
        _ => format!("The child process was aborted by signal {signal}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_shell_sets_argv_zero() {
        let launch = shell_launch("/bin/bash", true);
        assert_eq!(launch.argv, ["/bin/bash", "-/bin/bash"]);
        assert!(launch.flags.contains(glib::SpawnFlags::FILE_AND_ARGV_ZERO));
        assert_eq!(shell_launch("/bin/bash", false).argv, ["/bin/bash"]);
    }

    #[test]
    fn commands_are_split_like_a_shell() {
        assert_eq!(
            command_launch("ls 'a b' c").unwrap().argv,
            ["ls", "a b", "c"]
        );
        assert!(command_launch("ls 'a").is_err());
    }

    #[test]
    fn proxy_urls() {
        let login = |u: &str, p: &str| Some((u.to_owned(), p.to_owned()));
        assert_eq!(proxy_url("http", "h", 80, None).unwrap(), "http://h:80/");
        assert_eq!(
            proxy_url("http", "h", 80, login("me", "p@ss")).unwrap(),
            "http://me:p%40ss@h:80/"
        );
        assert_eq!(
            proxy_url("http", "h", 80, login("me", "")).unwrap(),
            "http://me@h:80/"
        );
        assert_eq!(proxy_url("http", "h", 0, None), None);
        assert_eq!(proxy_url("http", "", 80, None), None);
    }

    #[test]
    fn exit_messages() {
        assert!(exit_message(3 << 8).ends_with("status 3"));
        assert!(exit_message(9).ends_with("signal 9."));
    }
}
