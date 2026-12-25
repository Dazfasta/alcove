#!/bin/sh
# Makes dist/alcove-linux.tar.gz. The paths of this computer are kept out of the program.
cd "$(dirname "$0")/.." || exit 1; export PATH=/usr/bin:/bin; RUSTFLAGS="--remap-path-prefix=$HOME=/home/user" cargo build --release --target-dir target/dist || exit 1
T=$(mktemp -d); O="$T/alcove"; mkdir -p "$O" dist; cp target/dist/release/alcove packaging/install.sh data/io.github.dazfasta.Alcove.svg data/io.github.dazfasta.Alcove-symbolic.svg data/io.github.dazfasta.Alcove.desktop LICENSE "$O/"; cp -r packaging/gnome "$O/gnome"; chmod 755 "$O/install.sh"
tar --owner=0 --group=0 --sort=name -C "$T" -czf dist/alcove-linux.tar.gz alcove; rm -r "$T"; ls -l dist
