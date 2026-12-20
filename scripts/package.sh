#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -nE 's/^version *= *"([0-9.]+)".*/\1/p' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
target=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
cargo test --offline --locked --release --target x86_64-unknown-linux-gnu
cargo build --offline --locked --release --target "$target"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p dist "$stage/NOIVARD"
sdk=${WEBVIEW2_PACKAGE:-"$stage/sdk.zip"}
if [[ ! -f "$sdk" ]]; then
  curl --fail --location --proto '=https' --retry 3 'https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.2903.40/microsoft.web.webview2.1.0.2903.40.nupkg' -o "$sdk"
fi
echo "ef128016dd1e51c59178c827ed5b8aa3322c57afa8675d930f8109505542ad74  $sdk" | sha256sum -c
unzip -jq "$sdk" build/native/x64/WebView2Loader.dll LICENSE.txt NOTICE.txt -d "$stage/NOIVARD"
cp "target/$target/release/noivard.exe" dist/NOIVARD.exe
cp dist/NOIVARD.exe README.md "$stage/NOIVARD/"
printf '%s %s %s\n' "$version" "$(stat -c %s dist/NOIVARD.exe)" "$(sha256sum dist/NOIVARD.exe | cut -d' ' -f1)" >dist/update.txt
archive="$PWD/dist/NOIVARD-Browser-$version-Win64.zip"
(cd "$stage"; zip -q -r "$stage/build.zip" NOIVARD)
mv "$stage/build.zip" "$archive"
