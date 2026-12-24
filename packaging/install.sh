#!/bin/sh
# Installs Alcove for your user only. "./install.sh uninstall" removes it again and leaves your conversation where it is.
cd "$(dirname "$0")" || exit 1; A=io.github.dazfasta.Alcove; L="$HOME/.local"; D="${XDG_DATA_HOME:-$L/share}"
if [ "$1" = uninstall ]; then rm -f "$L/lib/alcove/alcove" "$L/bin/alcove" "$D/applications/$A.desktop" "$D/icons/hicolor/scalable/apps/$A.svg"; rmdir "$L/lib/alcove" 2>/dev/null; echo "Alcove is removed. Your conversation is still in $D/alcove"; exit; fi
[ "$(uname -m)" = x86_64 ] || { echo "This package is for ordinary 64-bit PCs (x86_64)."; exit 1; }
M=$(ldd ./alcove 2>&1 | grep -E 'not found') && { echo "This Linux is missing something Alcove needs:"; echo "$M"; echo; echo "It needs GTK 4.14 and libadwaita 1.5 or newer:"; echo "  Arch, Manjaro:  sudo pacman -S gtk4 libadwaita"; echo "  Fedora:         sudo dnf install gtk4 libadwaita"; echo "  Ubuntu, Debian: sudo apt install libgtk-4-1 libadwaita-1-0"; echo "If it says GLIBC, this package is built for a newer Linux. Tell your friend which one you have."; exit 1; }
install -Dm755 alcove "$L/lib/alcove/alcove"; mkdir -p "$L/bin"; ln -sf "$L/lib/alcove/alcove" "$L/bin/alcove"; install -Dm644 $A.svg "$D/icons/hicolor/scalable/apps/$A.svg"; mkdir -p "$D/applications"; sed "s#^Exec=.*#Exec=\"$L/lib/alcove/alcove\"#" $A.desktop > "$D/applications/$A.desktop"
update-desktop-database "$D/applications" 2>/dev/null; gtk4-update-icon-cache -q -t "$D/icons/hicolor" 2>/dev/null; echo "Done. Open Alcove from your app menu."
