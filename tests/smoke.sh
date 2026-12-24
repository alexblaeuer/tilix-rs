#!/bin/sh
# Starts the real app on a virtual display and checks what its child sees.
# Never touches the desktop: settings are in memory, the runtime directory is
# temporary, and the private D-Bus cannot start services. A bus that can would
# launch portals that try to mount over those of the real session.
# Usage: tests/smoke.sh [path to binary]
set -eu
bin=$(realpath "${1:-target/debug/tilix-rs}")
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
export GSETTINGS_BACKEND=memory GDK_BACKEND=x11 GSK_RENDERER=cairo GTK_A11Y=none
export SMOKE_OUT="$out"
unset WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS
export XDG_RUNTIME_DIR="$out/runtime"
mkdir -m 700 "$XDG_RUNTIME_DIR"
cat >"$out/bus.conf" <<EOF
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=$out</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF

run() { timeout 20 dbus-run-session --config-file="$out/bus.conf" -- xvfb-run -a "$bin" "$@" >>"$out/log" 2>&1; }
fail() { echo "FAIL: $1"; cat "$out/log"; exit 1; }

# The window closes when its child ends, which also ends the app.
run -w /usr -x sh -c 'printf "%s\n" "$TILIX_ID" "$PWD" "$(pwd)" "$TERM" "$1" >"$SMOKE_OUT/child"; stty size >"$SMOKE_OUT/size"' sh 'two words' ||
    fail "app did not exit cleanly after its child ended"
[ "$(sed -n 1p "$out/child" | wc -c)" -eq 37 ] || fail "TILIX_ID is not a UUID"
[ "$(sed -n 2,3p "$out/child" | tr '\n' ' ')" = "/usr /usr " ] || fail "wrong directory"
[ "$(sed -n 5p "$out/child")" = "two words" ] || fail "arguments were split"
[ "$(cat "$out/size")" = "24 80" ] || fail "size is $(cat "$out/size"), not 24 80"

# A session file as Tilix writes it. Each terminal reports and ends.
cat >"$out/session.json" <<EOF
{"version": "1.0", "type": "Session", "name": "Smoke", "width": 800, "height": 500, "synchronizedInput": false,
 "child": {"type": "Paned", "orientation": 0, "position": 50, "ratio": 0.5,
  "child1": {"type": "Terminal", "profile": "gone", "directory": "/usr", "overrideCommand": "sh -c 'sleep 1; pwd >$out/left'"},
  "child2": {"type": "Terminal", "profile": "gone", "directory": "/etc", "overrideCommand": "sh -c 'sleep 1; pwd >$out/right'"}}}
EOF
run -s "$out/session.json" || fail "app did not exit cleanly after the session ended"
[ "$(cat "$out/left" "$out/right" | tr '\n' ' ')" = "/usr /etc " ] || fail "session was not restored"
if run -s "$out/session.json" -w /usr; then fail "--session with --working-directory was accepted"; fi
if grep -E 'CRITICAL|WARNING' "$out/log"; then fail "GTK reported problems"; fi
echo "smoke test passed"
