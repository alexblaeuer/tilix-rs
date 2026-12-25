#!/bin/bash
# Runs the app in its own GNOME Shell and uses it with a simulated mouse and keyboard.
# Never touches the desktop: every check has a new home, settings and D-Bus, on a
# headless Wayland display or a virtual X11 one.
# Usage: tests/ui/run.sh [wayland|x11] [CHECK...]     such as: tests/ui/run.sh x11 tiling
# Without arguments it runs everything on both. Results and screenshots are in
# target/ui-tests. Needs GNOME Shell, Xvfb, and Python with PyGObject and Pillow.
set -u
here=$(dirname "$(realpath "$0")")
repo=$(realpath "$here/../..")
out=$repo/target/ui-tests

one() {
    mode=$1 name=$2 S=$out/$1-$2
    rm -rf "$S"
    mkdir -p "$S/home/.local/share/dbus-1/services"
    # Short, since the path of a socket has a limit.
    R=$(mktemp -d /tmp/tilix-ui-XXXXXX)
    trap 'rm -rf "$R"' EXIT
    mkdir -m 700 "$R/run"
    # The system bus is private too. Only what a check installs can be started.
    for bus in session system; do
        cat >"$R/$bus.conf" <<END
<busconfig><type>session</type><listen>unix:tmpdir=$R</listen>
$([ $bus = session ] && echo "<servicedir>$S/home/.local/share/dbus-1/services</servicedir>")
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
END
    done
    env -i PATH="$PATH" LANG=en_US.UTF-8 USER="$USER" LOGNAME="$USER" SHELL=/bin/bash \
        HOME="$S/home" XDG_RUNTIME_DIR="$R/run" XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE="$mode" \
        GSETTINGS_BACKEND=keyfile GSETTINGS_SCHEMA_DIR="$out/schemas" \
        PYTHONPATH="$here" PYTHONUNBUFFERED=1 PYTHONDONTWRITEBYTECODE=1 \
        S="$S" MODE="$mode" REPO="$repo" \
        timeout -k 5 120 dbus-run-session --config-file="$R/system.conf" -- \
        bash -c 'export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS; exec "$@"' _ \
        dbus-run-session --config-file="$R/session.conf" -- \
        python3 "$here/checks/$name.py" >"$S/result" 2>&1
    code=$?
    { echo "== $mode $name: $([ $code = 0 ] && echo ok || echo "FAILED ($code)")"; grep -v '^dbus-daemon\|^libEGL\|^Ensure your X\|^$' "$S/result"; } >"$S/report"
    cat "$S/report"
    return $code
}
if [ "${1:-}" = --one ]; then
    one "$2" "$3"
    exit
fi

modes="wayland x11"
case ${1:-} in wayland | x11) modes=$1; shift ;; esac
[ $# -gt 0 ] || set -- $(cd "$here/checks" && ls ./*.py | sed 's|./||; s|\.py$||')
mkdir -p "$out/schemas"
glib-compile-schemas --strict --targetdir="$out/schemas" "$repo/data" || exit 1
[ -x "$repo/target/debug/tilix-rs" ] || { echo "Please run 'cargo build' first" >&2; exit 1; }
# Four at once: more of them use up the inotify instances of the user.
for check; do for mode in $modes; do echo "$mode $check"; done; done | xargs -P4 -L1 "$here/run.sh" --one
code=$?
[ $code = 0 ] && echo "All UI checks passed" || echo "Some UI checks FAILED"
exit $code
