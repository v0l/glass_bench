#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
skill=${SKILL:-skills/glass-bench/SKILL.md}
parts=${PARTS:-docs/parts.md}
examples=crates/glass_bench/examples
fail=0
complain() { echo "$1"; fail=1; }

[ -f "$skill" ] || { echo "skill not found: $skill"; exit 1; }
table=$(grep -E '^\|' "$skill" || true)

while IFS='|' read -r _ module crate _; do
  module=$(echo "$module" | tr -d '` ')
  crate=$(echo "$crate" | tr -d ' ')
  grep -qF "\`$crate::$module\`" <<<"$table" || complain "module not in the component table: $crate::$module"
done < <(grep -E '^\| `[a-z_]+` \| (core|ui|widgets) \|' "$parts")

known() {
  grep -rqw --include='*' -- "$1" crates Cargo.toml 2>/dev/null && return 0
  grep -rqw --exclude-dir=tests -- "$1" scripts 2>/dev/null
}
while IFS= read -r span; do
  span=${span//\`/}
  if [[ $span =~ ^(core|ui|widgets)::([a-z_]+)$ ]]; then
    c=${BASH_REMATCH[1]}
    m=${BASH_REMATCH[2]}
    [ -e "crates/$c/src/$m.rs" ] || [ -d "crates/$c/src/$m" ] || complain "unknown module: $span"
    continue
  fi
  for word in $(grep -oE '[A-Za-z_][A-Za-z0-9_]{2,}' <<<"$span"); do
    known "$word" || complain "identifier not found in crates, scripts or Cargo.toml: $word"
  done
done < <(grep -oE '`[^`]+`' <<<"$table" | sort -u)

in_block=0
file=
block=
while IFS= read -r line; do
  if [ $in_block = 0 ]; then
    if [[ $line =~ ^\`\`\`rust[[:space:]]+([A-Za-z0-9_./-]+)$ ]]; then
      in_block=1
      file=${BASH_REMATCH[1]}
      block=
    elif [[ $line =~ ^\`\`\`rust$ ]]; then
      complain "rust snippet without a file name"
    elif [[ $line =~ ^\`\`\` ]]; then
      in_block=2
    fi
  elif [ $in_block = 2 ]; then
    [[ $line =~ ^\`\`\`$ ]] && in_block=0
  else
    if [[ $line =~ ^\`\`\`$ ]]; then
      in_block=0
      if [ ! -f "$examples/$file" ]; then
        complain "snippet names a missing example: $file"
      elif [[ $(cat "$examples/$file") != *"$block"* ]]; then
        complain "snippet is not verbatim from $file"
      fi
    else
      block+="$line"$'\n'
      block=${block%$'\n'}$'\n'
    fi
  fi
done <"$skill"

if grep -nP '[\x{2013}\x{2014}]' "$skill" >/dev/null; then complain "em or en dash in the skill"; fi
if grep -nE '#[0-9]+' "$skill" >/dev/null; then complain "tracker number in the skill"; fi
a1="tv"; a2="home"; a3="jelly"
if grep -niE "${a1}bench|${a2}bench|${a3}fin|plex|emby" "$skill" >/dev/null; then complain "app name in the skill"; fi

[ $fail = 0 ] && echo "check-skill: ok ($(grep -cE '^\| `(core|ui|widgets)::' "$skill") component rows)"
exit $fail
