# Tilix-rs

A port of the [Tilix](https://github.com/gnunn1/tilix) tiling terminal emulator from D and GTK 3 to Rust and GTK 4.
It uses its own application and settings IDs, so it installs beside Tilix.

**Status:** milestone 7 of 8. Tiling, sessions, profiles, preferences, search, links, safe pasting, synchronized input, triggers, badges, notifications, bookmarks, passwords and quake mode work; installation and Flatpak come next. See [PARITY.md](PARITY.md).

## Build and run

Needs Rust 1.92, GTK 4.14, VTE 0.76 and GLib 2.80 or newer. On Ubuntu 24.04:

    sudo apt install libgtk-4-dev libvte-2.91-gtk4-dev libglib2.0-dev-bin
    cargo run

Settings are under Preferences in the window menu. For `gsettings`, give it the schema directory that the build creates:

    dir=$(dirname "$(ls -t target/debug/build/tilix-rs/*/out/gschemas.compiled | head -1)")
    p=io.github.alexblaeuer.TilixRs.Profile:/io/github/alexblaeuer/TilixRs/profiles/2b7c4080-0ddd-46c5-8f23-563fd3ba789d/
    gsettings --schemadir "$dir" set $p background-transparency-percent 15

## Test

    cargo test
    tests/smoke.sh      # needs xvfb-run and dbus-run-session

## License

MPL-2.0, like Tilix.
