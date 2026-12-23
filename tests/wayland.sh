#!/usr/bin/env bash
# Never open a real desktop in this test. Use a private bus, socket directory,
# and a single headless compositor with a known solid-color output.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]
export XDG_RUNTIME_DIR="$(mktemp -d)"
export XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config"
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=sway
export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDERER=pixman
mkdir -p "$XDG_CONFIG_HOME"/{xdg-desktop-portal,xdg-desktop-portal-wlr}
printf '[preferred]\ndefault=wlr\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf"
printf '[screencast]\nchooser_type=none\noutput_name=HEADLESS-1\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal-wlr/config"
printf 'xwayland disable\noutput HEADLESS-1 mode 1280x720 bg #00cc00 solid_color\n' > "$XDG_RUNTIME_DIR/sway.conf"
sway -c "$XDG_RUNTIME_DIR/sway.conf" &
compositor=$!
trap 'kill "$compositor" 2>/dev/null || true' EXIT
for i in {1..100}; do
  socket=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' -print -quit)
  [[ -n "$socket" ]] && break
  sleep .1
done
test -S "$socket"
export WAYLAND_DISPLAY="${socket##*/}"
dbus-update-activation-environment WAYLAND_DISPLAY XDG_RUNTIME_DIR XDG_CONFIG_HOME XDG_CURRENT_DESKTOP XDG_SESSION_TYPE
pipewire &
sleep 1
wireplumber &
sleep 2
if [[ $# == 0 ]]; then
  "$XDPW" -l DEBUG &
  backend_pid=$!
  sleep 2
  kill -0 "$backend_pid"
  REDAN_HEADLESS_TEST=1 timeout 40 cargo test --release --locked --manifest-path src-tauri/Cargo.toml wayland_portal -- --ignored --nocapture
else
  # Only use the synthetic sample on our private compositor. No Xwayland,
  # desktop clipboard manager or user screenshots are involved.
  export GDK_BACKEND=wayland
  export SWAYSOCK=$(find "$XDG_RUNTIME_DIR" -type s -name 'sway-ipc*' -print -quit)
  test -S "$SWAYSOCK"
  "$1" &
  editor=$!
  for i in {1..100}; do
    kill -0 "$editor"
    if swaymsg -t get_tree -r | grep -Eq '"name" *: *"Redan"'; then break; fi
    sleep .2
  done
  swaymsg -t get_tree -r | grep -E '"name" *: *"Redan"' >/dev/null
  sleep 3
  swaymsg '[title="^Redan$"] focus'
  wtype -s 400 -k Return -s 400
  sleep 1
  swaymsg -t get_tree -r | jq '.. | objects | select(.name? == "Redan") | {name, focused, app_id}'
  for i in {1..40}; do
    if wl-paste --list-types 2>/dev/null | grep -qx 'image/png'; then break; fi
    sleep .25
  done
  timeout 8 wl-paste --no-newline --type image/png | python3 -c '
import sys,struct
png=sys.stdin.buffer.read()
assert png[:8] == b"\x89PNG\r\n\x1a\n"
assert struct.unpack(">II",png[16:24]) == (1200,764)
print("Copied the full-resolution Redan sample over Wayland")'
  kill "$editor"
fi
