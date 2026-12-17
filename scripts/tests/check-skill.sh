#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fails=0

run() { SKILL="$tmp/SKILL.md" bash scripts/check-skill.sh 2>&1; }

expect_pass() {
  if out=$(run); then echo "ok: $1"; else echo "FAIL: $1: $out"; fails=$((fails + 1)); fi
}

expect_caught() {
  if out=$(run); then
    echo "FAIL: $1 was not caught"
    fails=$((fails + 1))
  elif grep -q "$2" <<<"$out"; then
    echo "ok: $1"
  else
    echo "FAIL: $1 failed for another reason: $out"
    fails=$((fails + 1))
  fi
}

fresh() { cp skills/glass-bench/SKILL.md "$tmp/SKILL.md"; }

fresh
expect_pass "clean skill"

fresh
grep -v '^| `ui::toast` ' skills/glass-bench/SKILL.md >"$tmp/SKILL.md"
expect_caught "module row missing from the table" "module not in the component table: ui::toast"

fresh
printf '\n| group | names |\n|---|---|\n| made up | `zzz_no_such_builder` |\n' >>"$tmp/SKILL.md"
expect_caught "unknown identifier in a table" "identifier not found.*zzz_no_such_builder"

fresh
printf '\n```rust minimal.rs\nfn not_in_the_example() {}\n```\n' >>"$tmp/SKILL.md"
expect_caught "snippet that is not verbatim" "snippet is not verbatim from minimal.rs"

fresh
printf '\nA dash \xe2\x80\x94 here.\n' >>"$tmp/SKILL.md"
expect_caught "em dash" "dash in the skill"

fresh
printf '\nSee issue #1234.\n' >>"$tmp/SKILL.md"
expect_caught "tracker number" "tracker number"

fresh
printf '\nBuilt for %s%s.\n' "tv" "bench" >>"$tmp/SKILL.md"
expect_caught "app name" "app name in the skill"

exit $((fails > 0))
