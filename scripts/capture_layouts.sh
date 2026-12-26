#!/usr/bin/env bash
# Run inside a guarded task. Requires Xvfb, ImageMagick and xdotool.
set -euo pipefail
unset WAYLAND_DISPLAY
export WIREBOND_LANG="${2:-zh}" LP_NUM_THREADS=2
out="${1:-private/captures}"
mkdir -p "$out"
cargo build --locked -p wirebond-gui
# Capture defaults without restoring the user's saved panels or scroll offsets.
XDG_DATA_HOME="$(mktemp -d)"
export XDG_DATA_HOME
trap 'rm -rf -- "$XDG_DATA_HOME"' EXIT
for view in desktop narrow; do
  export WIREBOND_WINDOW=1280x820
  if [[ $view == narrow ]]; then export WIREBOND_WINDOW=390x1250; fi
  xvfb-run -a -s "-screen 0 1440x1340x24" bash -ec '
    target/debug/wirebond-gui &
    pid=$!
    trap "kill $pid 2>/dev/null || true" EXIT
    id=$(timeout 20 xdotool search --sync --onlyvisible --pid "$pid" --name WireBondLab | head -1)
    sleep 1
    import -window "$id" "$1"
  ' bash "$out/$view.png"
done
