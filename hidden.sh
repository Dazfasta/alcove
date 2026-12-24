#!/bin/sh
# runs "$@" on a private, invisible screen
mutter --headless --wayland --no-x11 --virtual-monitor ${SCREEN:-1240x800} --wayland-display=nook-wl >/dev/null 2>&1 &
M=$!; for i in $(seq 50); do [ -S "$XDG_RUNTIME_DIR/nook-wl" ] && break; sleep 0.1; done
WAYLAND_DISPLAY=nook-wl GDK_BACKEND=wayland DISPLAY= "$@"; r=$?; kill $M; wait $M 2>/dev/null; exit $r
