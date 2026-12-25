#!/bin/sh
# runs "$@" on a private, invisible GNOME with Alcove's extension in it. Nothing of your own desktop or settings is touched.
T=$(mktemp -d) || exit 1; G=alcove-windows@dazfasta; mkdir -p "$T/data/gnome-shell/extensions/$G" "$T/config"; cp packaging/gnome/* "$T/data/gnome-shell/extensions/$G/"
export XDG_DATA_HOME="$T/data" XDG_CONFIG_HOME="$T/config" GSETTINGS_BACKEND=keyfile NO_AT_BRIDGE=1
gsettings set org.gnome.shell enabled-extensions "['$G']"; gsettings set org.gnome.shell welcome-dialog-last-shown-version 999
gnome-shell --headless --no-x11 --virtual-monitor ${SCREEN:-2560x1440} --wayland-display=${NAME:-alcove-gs} >"$T/shell.log" 2>&1 &
M=$!; for i in $(seq 100); do gdbus call --session -d org.gnome.Shell -o /io/github/dazfasta/Alcove/Windows -m io.github.dazfasta.Alcove.Windows.Of '[]' '' >/dev/null 2>&1 && break; sleep 0.2; done
SHELL_LOG="$T/shell.log" WAYLAND_DISPLAY=${NAME:-alcove-gs} GDK_BACKEND=wayland DISPLAY= "$@"; r=$?; kill $M; wait $M 2>/dev/null; rm -rf "$T"; exit $r
