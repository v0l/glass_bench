#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0
trim() { sed -E 's/^ +| +$//g'; }
for crate in core ui widgets game; do
  for m in $(grep -E '^pub mod [a-z_]+;' "crates/$crate/src/lib.rs" | sed -E 's/pub mod ([a-z_]+);/\1/'); do
    row=$(grep -E "^\| \`$m\` \| $crate \|" docs/parts.md || true)
    if [ -z "$row" ]; then echo "missing in docs/parts.md: $crate $m"; fail=1; continue; fi
    tests=$(echo "$row" | awk -F'|' '{print $6}' | trim)
    ok=0
    for t in $tests; do
      if [ "$t" = "self" ]; then
        grep -q '#\[test\]' "crates/$crate/src/$m.rs" && ok=1
      elif [ -f "crates/$crate/$t" ] && grep -q '#\[test\]' "crates/$crate/$t"; then
        ok=1
      fi
    done
    if [ $ok = 0 ]; then echo "no test for: $crate $m"; fail=1; fi
    shown=$(echo "$row" | awk -F'|' '{print $5}' | trim)
    file=${shown%% *}
    fn=${shown#* }
    if [ ! -f "crates/glasswork/examples/$file" ]; then echo "example not found: $file ($m)"; fail=1; continue; fi
    if [ "$fn" != "$shown" ]; then
      fn=${fn##*::}
      if ! grep -rqE "fn $fn\b" crates/glasswork/examples; then echo "gallery entry not found: $shown"; fail=1; fi
    fi
  done
done
for crate in core ui widgets game; do
  grep -E "^\| \`[a-z_]+\` \| $crate \|" docs/parts.md | awk -F'|' '{print $2}' | tr -d '` ' | while read -r m; do
    grep -qE "^pub mod $m;" "crates/$crate/src/lib.rs" || { echo "stale in docs/parts.md: $crate $m"; exit 1; }
  done || fail=1
done
exit $fail
