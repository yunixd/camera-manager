#!/bin/sh
# Test for update-formula.sh.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
rev=0123456789abcdef0123456789abcdef01234567

sh scripts/update-formula.sh 9.8.7 "$rev" "$tmp/out.rb"
grep -qx '      tag:      "v9.8.7",' "$tmp/out.rb"
grep -qx "      revision: \"$rev\"" "$tmp/out.rb"
# Nothing else differs from the template
[ "$(diff packaging/camera-manager.rb "$tmp/out.rb" | grep -c '^>')" = 2 ]

# Bad input must not produce a formula
! sh scripts/update-formula.sh '1.0"; x' "$rev" "$tmp/bad.rb" 2>/dev/null
! sh scripts/update-formula.sh 9.8.7 short "$tmp/bad.rb" 2>/dev/null
[ ! -e "$tmp/bad.rb" ]

# An older release must not replace a newer formula
printf '      tag:      "v10.0.0",\n' > "$tmp/newer.rb"
sh scripts/update-formula.sh 9.8.7 "$rev" "$tmp/newer.rb" >/dev/null
grep -qx '      tag:      "v10.0.0",' "$tmp/newer.rb"
# The same or an older formula is replaced
printf '      tag:      "v9.8.6",\n' > "$tmp/older.rb"
sh scripts/update-formula.sh 9.8.7 "$rev" "$tmp/older.rb"
grep -qx '      tag:      "v9.8.7",' "$tmp/older.rb"
echo "update-formula: ok"
