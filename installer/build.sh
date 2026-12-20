#!/usr/bin/env bash
set -euo pipefail
# Match the NSIS driver (x86 Unicode), independent of the x64 browser target.
out=${1:?pass the staging directory}
i686-w64-mingw32-windres -i installer/ui.rc -O coff -o "$out/ui.o"
"${SETUP_CXX:-i686-w64-mingw32-g++-posix}" \
    -std=c++17 -Os -Wall -Wextra -Werror -s -shared -static \
    -DUNICODE -D_UNICODE -D_WIN32_WINNT=0x0a00 -DNOMINMAX \
    installer/ui.cpp "$out/ui.o" -o "$out/Noivard.dll" \
    -lgdiplus -lgdi32 -lshlwapi -lcomctl32 -lshell32 -lole32 -ladvapi32
