#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -nE 's/^version *= *"([0-9.]+)".*/\1/p' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
target=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc-posix}
cargo test --locked --release --target x86_64-unknown-linux-gnu
cargo build --locked --release --target "$target"
mkdir -p dist
stage=$(mktemp -d "$PWD/target-stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
sdk=${WEBVIEW2_PACKAGE:-"$stage/sdk.zip"}
if [[ ! -f "$sdk" ]]; then
  curl --fail --location --proto '=https' --retry 3 'https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.2903.40/microsoft.web.webview2.1.0.2903.40.nupkg' -o "$sdk"
fi
echo "ef128016dd1e51c59178c827ed5b8aa3322c57afa8675d930f8109505542ad74  $sdk" | sha256sum -c
unzip -jq "$sdk" build/native/x64/WebView2Loader.dll LICENSE.txt NOTICE.txt -d "$stage"
cp "${CARGO_TARGET_DIR:-target}/$target/release/noivard.exe" "$stage/NOIVARD.exe"
sha256sum "$stage/NOIVARD.exe" | cut -d' ' -f1 > dist/noivard-executable.sha256
python3 scripts/notices.py > "$stage/ThirdParty.txt"
bash installer/build.sh "$stage"
makensis -V3 "-DVERSION=$version" "-DPAYLOAD=$stage" installer/setup.nsi
sha256sum dist/NOIVARD-Setup.exe
