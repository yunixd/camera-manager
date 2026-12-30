#!/bin/sh
# Usage: update-cask.sh VERSION SHA256 OUTPUT
# Writes the cask for one release, using packaging/camera-manager.rb as template.
set -eu
version=$1
sha=$2
output=$3
template="$(dirname "$0")/../packaging/camera-manager.rb"

echo "$version" | grep -qxE '[0-9]+\.[0-9]+\.[0-9]+' || {
  echo "error: not a version: $version" >&2
  exit 1
}
echo "$sha" | grep -qxE '[0-9a-f]{64}' || {
  echo "error: not a SHA-256: $sha" >&2
  exit 1
}
# Re-running an old release must not downgrade the cask
if [ -f "$output" ]; then
  current=$(sed -n 's/^  version "\(.*\)"$/\1/p' "$output")
  newest=$(printf '%s\n%s\n' "$current" "$version" |
    sort -t. -k1,1n -k2,2n -k3,3n | tail -n1)
  if [ "$newest" != "$version" ]; then
    echo "keeping $current, which is newer than $version"
    exit 0
  fi
fi
sed -e "s/^  version \".*\"/  version \"$version\"/" \
  -e "s/^  sha256 \".*\"/  sha256 \"$sha\"/" \
  "$template" > "$output"
