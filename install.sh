#!/bin/sh
# Installs the release build. Usage: ./install.sh [PREFIX]
# Without a prefix it goes to ~/.local, which needs no administrator rights.
# Packagers can set DESTDIR, and then update the caches themselves.
set -eu
cd "$(dirname "$0")"
prefix=${1:-${PREFIX:-$HOME/.local}}
id=io.github.alexblaeuer.TilixRs
fail() { echo "$1" >&2; exit 1; }

case $prefix in
    *[!A-Za-z0-9/._+-]*) fail "The prefix '$prefix' has characters that do not work in desktop files" ;;
    /*) ;;
    *) fail "The prefix '$prefix' has to start with a slash" ;;
esac
[ -f target/release/tilix-rs ] || fail "Please run 'cargo build --release' first"
for command in install sed gzip glib-compile-schemas; do
    command -v "$command" >/dev/null || fail "The command $command is missing"
done

root=${DESTDIR:-}$prefix
share=$root/share
put() { install -Dm "$1" "$2" "$3"; }
# These files need the full path: the desktop may not look in ~/.local/bin.
put_with_path() {
    put 644 "$1" "$2"
    sed -i "s|^Exec=tilix-rs|Exec=$prefix/bin/tilix-rs|" "$2"
}

echo "Installing to $root"
put 755 target/release/tilix-rs "$root/bin/tilix-rs"
put 644 "data/$id.gschema.xml" "$share/glib-2.0/schemas/$id.gschema.xml"
put 644 "data/$id.metainfo.xml" "$share/metainfo/$id.metainfo.xml"
put_with_path "data/$id.desktop" "$share/applications/$id.desktop"
put_with_path "data/$id.service" "$share/dbus-1/services/$id.service"
put 644 "data/icons/scalable/apps/$id.svg" "$share/icons/hicolor/scalable/apps/$id.svg"
put 644 "data/icons/scalable/apps/$id-symbolic.svg" "$share/icons/hicolor/symbolic/apps/$id-symbolic.svg"
put 644 data/scripts/tilix-rs_int.sh "$share/tilix-rs/scripts/tilix-rs_int.sh"
put 644 data/nautilus/open-tilix-rs.py "$share/nautilus-python/extensions/open-tilix-rs.py"
put 644 data/tilix-rs.1 "$share/man/man1/tilix-rs.1"
gzip -nf "$share/man/man1/tilix-rs.1"

if [ -n "${DESTDIR:-}" ]; then
    exit
fi
glib-compile-schemas "$share/glib-2.0/schemas"
# Without a cache the icons are found anyway.
if [ -f "$share/icons/hicolor/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -qtf "$share/icons/hicolor"
fi
case ":${XDG_DATA_HOME:-$HOME/.local/share}:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}:" in
    *":$share:"* | *":$share/:"*) ;;
    *) echo "Note: add $share to XDG_DATA_DIRS, or the settings and the desktop entry are not found" ;;
esac
case ":$PATH:" in
    *":$root/bin:"*) ;;
    *) echo "Note: $root/bin is not in your PATH" ;;
esac
