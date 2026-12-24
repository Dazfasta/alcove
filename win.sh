#!/bin/sh
# Builds something of Alcove for Windows, here on Linux. usage: win.sh build|test ... (needs mingw-w64-gcc and rust-src)
export PATH=/usr/bin:/bin RUSTC_BOOTSTRAP=1 CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++ AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar CFLAGS_x86_64_pc_windows_gnu="-ffile-prefix-map=$HOME=/home/user" CXXFLAGS_x86_64_pc_windows_gnu="-ffile-prefix-map=$HOME=/home/user" RUSTFLAGS="--remap-path-prefix=$HOME=/home/user -C target-feature=+crt-static"
W=$1; shift; exec cargo "$W" -Z build-std=std,panic_unwind --target x86_64-pc-windows-gnu --target-dir target/windows "$@"
