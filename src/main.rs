/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! Tilix-rs, a tiling terminal emulator.

mod actions;
mod app;
mod background;
mod bookmark;
mod cli;
mod csv;
mod encoding;
mod host;
mod import;
mod password;
mod prefs;
mod profile;
mod session;
mod settings;
mod shell;
mod terminal;
mod thumbnail;
mod title;
#[cfg(feature = "update-check")]
mod update;
mod vte_info;
mod window;

use std::path::Path;

use gio::prelude::*;

fn main() -> glib::ExitCode {
    let mut args = cli::fold_command(std::env::args().collect());
    // Works without a display, so it is handled before GTK starts.
    if args[1..].iter().any(|a| a == "-v" || a == "--version") {
        print_versions();
        return glib::ExitCode::SUCCESS;
    }
    // D-Bus starts us in the root directory, but terminals should open at home.
    if args[1..].iter().any(|a| a == "--gapplication-service")
        && std::env::current_dir().is_ok_and(|directory| directory == Path::new("/"))
        && let Err(error) = std::env::set_current_dir(glib::home_dir())
    {
        eprintln!("Could not go to the home directory: {error}");
    }
    glib::set_prgname(Some(settings::APP_ID));
    let instance = cli::Instance::from_args(&args);
    // So that `--action` acts on the terminal it is used in.
    if let Ok(uuid) = std::env::var("TILIX_ID") {
        args.insert(1, format!("--{}={uuid}", cli::TERMINAL_UUID));
    }
    if let Some(token) = activation_token() {
        args.insert(1, format!("--{}={token}", cli::ACTIVATION_TOKEN));
    }
    app::new(&instance).run_with_args(&args)
}

/// What the desktop gave us to come to the front on Wayland. GTK takes it out of the
/// environment before `main`, but forgets it if the launch is handed over to a running
/// instance. The kernel still has the environment that we started with.
fn activation_token() -> Option<String> {
    let environment = std::fs::read("/proc/self/environ").ok()?;
    let mut variables = environment.split(|byte| *byte == 0);
    let token = variables.find_map(|v| v.strip_prefix(b"XDG_ACTIVATION_TOKEN="))?;
    String::from_utf8(token.to_vec()).ok()
}

fn print_versions() {
    let (major, minor, micro) = vte_info::version();
    println!("Versions");
    println!("\tTilix-rs version: {}", env!("CARGO_PKG_VERSION"));
    println!("\tVTE version: {major}.{minor}.{micro}");
    println!(
        "\tGTK version: {}.{}.{}",
        gtk::major_version(),
        gtk::minor_version(),
        gtk::micro_version()
    );
}
