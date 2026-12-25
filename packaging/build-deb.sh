#!/bin/sh
# Packs the release build as a .deb for the Debian or Ubuntu release it runs on.
# It installs on that release and on newer ones. Needs dpkg-dev and python3.
# Usage: cargo build --release && packaging/build-deb.sh
# The package goes to target/deb. DEB_MAINTAINER sets another "Name <email>".
set -eu
cd "$(dirname "$0")/.."
name=tilix-rs
url=https://github.com/alexblaeuer/alexblaeuer-tilix-rs
maintainer=${DEB_MAINTAINER:-The Tilix-rs developers <alexblaeuer@users.noreply.github.com>}
fail() { echo "$1" >&2; exit 1; }

for command in dpkg-deb dpkg-shlibdeps dpkg-architecture strip gzip cargo rustc python3; do
    command -v "$command" >/dev/null || fail "The command $command is missing (Ubuntu: dpkg-dev, binutils, python3)"
done
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
[ -n "$version" ] || fail "Cargo.toml has no version"
# A tilde sorts before the final release: 1.0.0~rc1 is older than 1.0.0.
version=$(echo "$version" | sed 's/-/~/')
arch=$(dpkg-architecture -qDEB_HOST_ARCH)

out=$PWD/target/deb
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/debian/$name
umask 022

DESTDIR=$root ./install.sh /usr
strip --strip-unneeded "$root/usr/bin/$name"

doc=$root/usr/share/doc/$name
install -Dm 644 README.md "$doc/README.md"
install -Dm 644 PARITY.md "$doc/PARITY.md"
gzip -n9 "$doc/PARITY.md"
packaging/third-party-licenses.py >"$doc/THIRD-PARTY-LICENSES.txt"
gzip -n9 "$doc/THIRD-PARTY-LICENSES.txt"
# The standard library of Rust is in the program too.
rust_notice=$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html
[ -f "$rust_notice" ] || fail "Rust's $rust_notice is missing. Use a toolchain from rustup"
install -m 644 "$rust_notice" "$doc/RUST-STANDARD-LIBRARY.html"
gzip -n9 "$doc/RUST-STANDARD-LIBRARY.html"
cat >"$doc/copyright" <<END
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: $name
Source: $url
Comment: A port of Tilix, https://github.com/gnunn1/tilix
 The program contains Rust libraries under other licenses. Their notices are in
 THIRD-PARTY-LICENSES.txt.gz and RUST-STANDARD-LIBRARY.html.gz in this folder.

Files: *
Copyright: Gerald Nunn, the Tilix contributors and the Tilix-rs developers
License: MPL-2.0

Files: data/icons/*
Copyright: The Tilix contributors and the GNOME Project
License: LGPL-3.0 or CC-BY-SA-3.0

Files: data/scripts/tilix-rs_int.sh
Copyright: 2006 Shaun McCance <shaunm@gnome.org>
 2013 Peter De Wachter <pdewacht@gmail.com>
License: GPL-3.0-or-later

License: MPL-2.0
 The full text is in /usr/share/common-licenses/MPL-2.0. The source code is at
 $url

License: LGPL-3.0 or CC-BY-SA-3.0
 The full text of the LGPL is in /usr/share/common-licenses/LGPL-3, and that of
 the other license at https://creativecommons.org/licenses/by-sa/3.0/

License: GPL-3.0-or-later
 The full text is in /usr/share/common-licenses/GPL-3.
END

# dpkg-shlibdeps finds the packages and versions of the libraries. It wants a debian folder.
printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$name" "$name" >"$work/debian/control"
depends=$(cd "$work" && dpkg-shlibdeps -O "debian/$name/usr/bin/$name" | sed -n 's/^shlibs:Depends=//p')
[ -n "$depends" ] || fail "dpkg-shlibdeps found no libraries"

mkdir "$root/DEBIAN"
size=$(du -sk --apparent-size "$root/usr" | cut -f 1)
cat >"$root/DEBIAN/control" <<END
Package: $name
Version: $version
Architecture: $arch
Maintainer: $maintainer
Installed-Size: $size
Depends: $depends, dconf-gsettings-backend | gsettings-backend
Suggests: python3-nautilus
Section: x11
Priority: optional
Homepage: $url
Description: Tiling terminal emulator
 Tilix-rs splits terminals horizontally and vertically in any arrangement, moves
 them by drag and drop, and saves arrangements to files.
 .
 It is an unofficial port of Tilix to Rust and GTK 4, and installs beside it.
END
(cd "$root" && find usr -type f -exec md5sum {} + >DEBIAN/md5sums)

# The caches of schemas, icons, menus and manuals are updated by triggers of other packages.
mkdir -p "$out"
deb=$out/${name}_${version}_$arch.deb
dpkg-deb --root-owner-group -Zxz --build "$root" "$deb"
