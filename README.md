# Tilix-rs

A port of the [Tilix](https://github.com/gnunn1/tilix) tiling terminal emulator from D and GTK 3 to Rust and GTK 4.
It uses its own application and settings IDs, so it installs beside Tilix.

**Status:** all 8 milestones are done. [PARITY.md](PARITY.md) lists every feature of Tilix 1.9.7, what differs and what was left out.

## Build and install

Needs Rust 1.95, GTK 4.14, VTE 0.76 and GLib 2.80 or newer. On Ubuntu 24.04:

    sudo apt install libgtk-4-dev libvte-2.91-gtk4-dev libglib2.0-dev-bin
    cargo build --release
    ./install.sh            # to ~/.local, or give another prefix such as /usr/local
    ./uninstall.sh          # with the same prefix; keeps your settings

At the first start it offers to copy the settings of Tilix, which stay as they are. `man tilix-rs` describes the options.

To try it without installing, use `cargo run`.

**Quake mode:** give `tilix-rs --quake` a shortcut in the keyboard settings of the desktop.

**Nautilus:** the menu entries need the package `python3-nautilus`. Run `nautilus -q` after installing.

**Flatpak:** in a sandbox the terminals run on the host, which needs `--talk-name=org.freedesktop.Flatpak`. There is no manifest yet.

## Test

    cargo test
    tests/smoke.sh      # needs xvfb-run and dbus-run-session

## License

MPL-2.0, like Tilix. The icons are under LGPL-3.0 or CC-BY-SA-3.0, see [data/icons/LICENSE](data/icons/LICENSE), and
`data/scripts/tilix-rs_int.sh` is under GPL-3.0 or later.
