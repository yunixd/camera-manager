#!/bin/sh
# Usage: update-formula.sh VERSION REVISION OUTPUT
# Writes the formula for one release, using packaging/camera-manager.rb as template.
set -eu
version=$1
revision=$2
output=$3
template="$(dirname "$0")/../packaging/camera-manager.rb"

echo "$version" | grep -qxE '[0-9]+\.[0-9]+\.[0-9]+' || {
  echo "error: not a version: $version" >&2
  exit 1
}
echo "$revision" | grep -qxE '[0-9a-f]{40}' || {
  echo "error: not a commit: $revision" >&2
  exit 1
}
# Re-running an old release must not downgrade the formula
if [ -f "$output" ]; then
  current=$(sed -n 's/^      tag:      "v\(.*\)",$/\1/p' "$output")
  newest=$(printf '%s\n%s\n' "$current" "$version" |
    sort -t. -k1,1n -k2,2n -k3,3n | tail -n1)
  if [ "$newest" != "$version" ]; then
    echo "keeping $current, which is newer than $version"
    exit 0
  fi
fi
sed -e "s/^      tag:      \".*\",/      tag:      \"v$version\",/" \
  -e "s/^      revision: \".*\"/      revision: \"$revision\"/" \
  "$template" > "$output"
