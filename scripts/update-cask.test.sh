#!/bin/sh
# Test for update-cask.sh.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
sha=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef

sh scripts/update-cask.sh 9.8.7 "$sha" "$tmp/out.rb"
grep -qx '  version "9.8.7"' "$tmp/out.rb"
grep -qx "  sha256 \"$sha\"" "$tmp/out.rb"
# Nothing else differs from the template
[ "$(diff packaging/camera-manager.rb "$tmp/out.rb" | grep -c '^>')" = 2 ]

# Bad input must not produce a cask
! sh scripts/update-cask.sh '1.0"; x' "$sha" "$tmp/bad.rb" 2>/dev/null
! sh scripts/update-cask.sh 9.8.7 short "$tmp/bad.rb" 2>/dev/null
[ ! -e "$tmp/bad.rb" ]

# An older release must not replace a newer cask
printf '  version "10.0.0"\n' > "$tmp/newer.rb"
sh scripts/update-cask.sh 9.8.7 "$sha" "$tmp/newer.rb" >/dev/null
grep -qx '  version "10.0.0"' "$tmp/newer.rb"
# The same or an older cask is replaced
printf '  version "9.8.6"\n' > "$tmp/older.rb"
sh scripts/update-cask.sh 9.8.7 "$sha" "$tmp/older.rb"
grep -qx '  version "9.8.7"' "$tmp/older.rb"
echo "update-cask: ok"
