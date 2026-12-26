# Tilix-rs

A port of the [Tilix](https://github.com/gnunn1/tilix) tiling terminal emulator from D and GTK 3 to Rust and GTK 4.
It uses its own application and settings IDs, so it installs beside Tilix.

**Unofficial:** this is an independent project, not affiliated with or endorsed by the Tilix project. Please report
problems with Tilix-rs here and not to Tilix.

**Status:** all 8 milestones are done. [PARITY.md](PARITY.md) lists every feature of Tilix 1.9.7, what differs and what was left out.

![Three terminals side by side in one window](data/screenshots/shot-tiling.png)

| Sessions in the sidebar | Colors of a profile |
|---|---|
| ![The sidebar with three sessions](data/screenshots/shot-sessions.png) | ![The color settings of a profile](data/screenshots/shot-preferences.png) |

## Install

For Ubuntu 24.04, Debian 13 and newer, on 64-bit PCs (amd64). Download the `.deb` file from the
[latest release](https://github.com/alexblaeuer/tilix-rs/releases/latest), then run this in the download folder,
with the version you downloaded:

    sudo apt install ./tilix-rs_0.1.2_amd64.deb

**Update:** at the first start, Tilix-rs asks whether it may look for new versions. If you agree, it asks GitHub once a day
and notifies you. GitHub sees your IP address, but not your version. You can change this under Preferences > Global. It never
installs anything: download the `.deb` of the new release and install it in the same way. Your
settings stay. Close all windows of Tilix-rs and start it again to use the new version.

**Remove:** `sudo apt remove tilix-rs`. This keeps your settings.

If you installed it from source before, run `./uninstall.sh` first. Otherwise that copy may start instead,
or its old settings files keep the package from starting.

At the first start it offers to copy the settings of Tilix, which stay as they are. `man tilix-rs` describes the options.

**Quake mode:** give `tilix-rs --quake` a shortcut in the keyboard settings of the desktop.

**Nautilus:** the menu entries need the package `python3-nautilus`. Run `nautilus -q` after installing.

## Build from source

Needs Rust 1.95, GTK 4.14, VTE 0.76 and GLib 2.80 or newer. On Ubuntu 24.04:

    sudo apt install libgtk-4-dev libvte-2.91-gtk4-dev libsoup-3.0-dev libglib2.0-dev-bin
    cargo build --release
    ./install.sh            # to ~/.local, or give another prefix such as /usr/local
    ./uninstall.sh          # with the same prefix; keeps your settings

To try it without installing, use `cargo run`.

For packages that a package manager updates, `cargo build --release --no-default-features` leaves out the update check and
libsoup.

**Debian package:** `packaging/build-deb.sh` packs the release build as a `.deb` in `target/deb`. It needs `dpkg-dev`
and `python3`, and adds the licenses of the Rust libraries.

**Release:** set the version in `Cargo.toml` and `data/tilix-rs.1`, add it to the metainfo file, and push a tag such as
`v0.1.0`. GitHub Actions then runs the tests, builds the package and drafts a release for you to publish.

## Test

    cargo test
    tests/smoke.sh      # needs xvfb-run and dbus-run-session
    tests/ui/run.sh     # about 10 minutes; needs GNOME Shell, Xvfb, python3-gi and python3-pil

GitHub Actions runs the first two, the lints and `cargo audit` on every pull request that is not a draft, and on `main`.

To take the screenshots again: `tests/ui/run.sh wayland screenshots`, then copy `target/ui-tests/wayland-screenshots/shot-*.png`
to `data/screenshots`.

## Made with AI

The code, tests and documentation of this port were written by Claude, an AI model from Anthropic, in Claude Code. 
The maintainer decided the scope and features, and tries the app out. Commits written this way have a `Co-Authored-By: Claude`
line, and [CLAUDE.md](CLAUDE.md) has the instructions the AI works with.

Features were tested with unit tests and by running the app in virtual desktop sessions. Not everything has been checked
on a real desktop: [PARITY.md](PARITY.md) lists what still has to be tried by hand.

## License and credits

Tilix was written by Gerald Nunn and [many contributors](https://github.com/gnunn1/tilix/blob/master/CREDITS.md). This
port is based on their code and design.

| Part | License |
|---|---|
| Everything not listed below | [MPL-2.0](LICENSE), like Tilix |
| Icons in `data/icons` | [LGPL-3.0](LICENSES/LGPL-3.0.txt) or CC-BY-SA-3.0, see [data/icons/LICENSE](data/icons/LICENSE) |
| `data/scripts/tilix-rs_int.sh` | [GPL-3.0](LICENSES/GPL-3.0.txt) or later |

The LGPL adds to the GPL, so both texts are included.
