#!/bin/sh
# Builds the release archive that the Homebrew cask downloads.
set -eu
cd "$(dirname "$0")/.."

version=$(node -p "require('./src-tauri/tauri.conf.json').version")
dist="$PWD/target/dist"
app="$dist/release/bundle/macos/Camera Manager.app"
zip="$dist/Camera-Manager-$version-arm64.zip"

mkdir -p "$dist"
node scripts/third-party-licenses.mjs > "$dist/THIRD_PARTY_LICENSES.txt"

# Keep local paths, which contain the user name, out of the published binary.
CARGO_TARGET_DIR="$dist" \
RUSTFLAGS="--remap-path-prefix=$PWD=/src --remap-path-prefix=$HOME=/build" \
  npm run tauri build -- --target aarch64-apple-darwin --config \
  '{"bundle":{"resources":{"../LICENSE":"LICENSE","../target/dist/THIRD_PARTY_LICENSES.txt":"THIRD_PARTY_LICENSES.txt"}}}'

app="$dist/aarch64-apple-darwin/release/bundle/macos/Camera Manager.app"
if grep -rqaF "$HOME" "$app"; then
  echo "error: the app bundle still contains the home directory path" >&2
  exit 1
fi
codesign --verify --deep --strict "$app"
rm -f "$zip"
ditto -c -k --norsrc --keepParent "$app" "$zip"
shasum -a 256 "$zip"
