#!/usr/bin/env bash
# Signs target/aax/unsigned/<name>.aaxplugin with PACE's wraptool, so the retail Pro Tools loads
# it, and writes the signed plugin to target/bundled/. Run aax/build.sh first. macOS only.
#
# Needs wraptool (PACE's Eden tools, on PATH or at $WRAPTOOL) and, in the environment:
#   PACE_ACCOUNT, PACE_PASSWORD  the PACE developer account that holds the signing licence
#   PACE_WCGUID                  the wrap configuration GUID PACE issued for this plugin
#   AAX_SIGN_ID                  the Developer ID Application identity in the keychain
# WRAPTOOL_EXTRA_ARGS adds arguments, for whatever PACE's current instructions need.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)

for var in PACE_ACCOUNT PACE_PASSWORD PACE_WCGUID AAX_SIGN_ID; do
  if [[ -z "${!var:-}" ]]; then
    echo "Set $var to sign the AAX plugin" >&2
    exit 1
  fi
done
wraptool=${WRAPTOOL:-wraptool}

name=$(sed -nE 's/^name = "(.*)"/\1/p' "$root/bundler.toml" | head -n 1)
in="$root/target/aax/unsigned/$name.aaxplugin"
out="$root/target/bundled/$name.aaxplugin"
if [[ ! -d "$in" ]]; then
  echo "$in is missing. Run: ./aax/build.sh" >&2
  exit 1
fi

rm -rf "$out"
mkdir -p "$root/target/bundled"
# shellcheck disable=SC2086 # WRAPTOOL_EXTRA_ARGS is split on purpose.
"$wraptool" sign --verbose \
  --account "$PACE_ACCOUNT" --password "$PACE_PASSWORD" \
  --wcguid "$PACE_WCGUID" --signid "$AAX_SIGN_ID" \
  ${WRAPTOOL_EXTRA_ARGS:-} \
  --in "$in" --out "$out"
"$wraptool" verify --verbose --in "$out"
echo "Signed target/bundled/$name.aaxplugin"
