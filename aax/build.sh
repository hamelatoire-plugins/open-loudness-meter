#!/usr/bin/env bash
# Builds target/aax/unsigned/<name>.aaxplugin, a universal AAX plugin, from the universal CLAP.
# Run `cargo xtask bundle-universal loudness --release` first, and set AAX_SDK_ROOT to the AAX SDK
# from Avid. macOS only (aax/build.ps1 builds the Windows one).
#
# The result is ad-hoc signed, which only Pro Tools Developer accepts. aax/sign.sh signs it with
# PACE's wraptool for the retail Pro Tools.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)

if [[ -z "${AAX_SDK_ROOT:-}" || ! -f "$AAX_SDK_ROOT/Interfaces/AAX.h" ]]; then
  echo "Set AAX_SDK_ROOT to the AAX SDK from Avid (the folder holding Interfaces/AAX.h)" >&2
  exit 1
fi

name=$(sed -nE 's/^name = "(.*)"/\1/p' "$root/bundler.toml" | head -n 1)
version=$(sed -nE '/^\[package\]/,/^\[/ s/^version = "(.*)"/\1/p' "$root/Cargo.toml" | head -n 1)
clap="$root/target/bundled/$name.clap"
if [[ ! -d "$clap" ]]; then
  echo "$clap is missing. Run: cargo xtask bundle-universal loudness --release" >&2
  exit 1
fi

build="$root/target/aax/build"
cmake -S "$root/aax" -B "$build" -G "Unix Makefiles" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_OSX_ARCHITECTURES="arm64;x86_64" \
  -DCMAKE_OSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-10.13}" \
  -DAAX_SDK_ROOT="$AAX_SDK_ROOT" \
  -DPLUGIN_CLAP="$clap" -DPLUGIN_NAME="$name" -DPLUGIN_VERSION="$version"
cmake --build "$build" --config Release --target loudness_aax -j "$(sysctl -n hw.ncpu)"

plugin=$(find "$build" -name "$name.aaxplugin" -type d -prune | head -n 1)
out="$root/target/aax/unsigned"
rm -rf "$out/$name.aaxplugin"
mkdir -p "$out"
cp -R "$plugin" "$out/"
codesign --force --deep --sign - "$out/$name.aaxplugin"
echo "Built target/aax/unsigned/$name.aaxplugin ($version), unsigned"
