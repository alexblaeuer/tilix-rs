#!/bin/sh
# Removes what install.sh installed. Usage: ./uninstall.sh [PREFIX]
# Your settings, bookmarks and passwords stay.
set -eu
prefix=${1:-${PREFIX:-$HOME/.local}}
id=io.github.alexblaeuer.TilixRs
share=$prefix/share

echo "Removing from $prefix"
rm -f "$prefix/bin/tilix-rs" \
    "$share/glib-2.0/schemas/$id.gschema.xml" \
    "$share/metainfo/$id.metainfo.xml" \
    "$share/applications/$id.desktop" \
    "$share/dbus-1/services/$id.service" \
    "$share/icons/hicolor/scalable/apps/$id.svg" \
    "$share/icons/hicolor/symbolic/apps/$id-symbolic.svg" \
    "$share/tilix-rs/scripts/tilix-rs_int.sh" \
    "$share/nautilus-python/extensions/open-tilix-rs.py" \
    "$share/man/man1/tilix-rs.1.gz"
# Only if nothing else is in there, such as color schemes of yours.
for folder in "$share/tilix-rs/scripts" "$share/tilix-rs"; do
    [ ! -d "$folder" ] || rmdir --ignore-fail-on-non-empty "$folder"
done
if [ -d "$share/glib-2.0/schemas" ]; then
    glib-compile-schemas "$share/glib-2.0/schemas"
fi
if [ -f "$share/icons/hicolor/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -qtf "$share/icons/hicolor"
fi
