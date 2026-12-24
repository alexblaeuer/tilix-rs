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
mod vte_info;
mod window;

use gio::prelude::*;

fn main() -> glib::ExitCode {
    let args = cli::fold_command(std::env::args().collect());
    // Works without a display, so it is handled before GTK starts.
    if args[1..].iter().any(|a| a == "-v" || a == "--version") {
        print_versions();
        return glib::ExitCode::SUCCESS;
    }
    glib::set_prgname(Some(settings::APP_ID));
    app::new().run_with_args(&args)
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
