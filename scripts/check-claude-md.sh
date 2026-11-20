#!/usr/bin/env bash
# scripts/check-claude-md.sh: lint the workspace's CLAUDE.md files and docs/claude/.
#
# Usage: scripts/check-claude-md.sh
#
# Checks:
#   1. budgets: the root CLAUDE.md at most ROOT_MAX_LINES lines and ROOT_MAX_BYTES
#      bytes, every other CLAUDE.md at most CRATE_MAX_LINES lines and
#      CRATE_MAX_BYTES bytes, and no line of any CLAUDE.md over LINE_MAX_BYTES bytes
#      (bytes as `wc -c` counts them, newline included);
#   2. every local Markdown link in a CLAUDE.md or a docs/claude/*.md resolves;
#   3. docs/claude/INDEX.md lists every docs/claude/*.md.
#
# Exit codes: 0 all checks passed, 1 a check failed.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

ROOT_MAX_LINES=150
ROOT_MAX_BYTES=16000
CRATE_MAX_LINES=100
CRATE_MAX_BYTES=20000
LINE_MAX_BYTES=1200

FAIL=0
fail() { echo "FAIL [$1] $2"; FAIL=1; }

# Every CLAUDE.md, without build output, worktrees, virtualenvs or vendored trees.
mapfile -t CLAUDE_FILES < <(find . -name CLAUDE.md \
  -not -path './target/*' -not -path './.loom/*' -not -path './.worktrees/*' \
  -not -path '*/node_modules/*' -not -path '*/.venv/*' -not -path '*/vendor/*' | sort)

if (( ${#CLAUDE_FILES[@]} == 0 )) || [[ ! -f ./CLAUDE.md ]]; then
  fail missing "./CLAUDE.md: no root CLAUDE.md found"
fi

# Check 1: budgets.
for file in "${CLAUDE_FILES[@]}"; do
  lines=$(grep -c '' "$file" || true)
  bytes=$(wc -c < "$file")
  if [[ "$file" == "./CLAUDE.md" ]]; then
    max_lines=$ROOT_MAX_LINES max_bytes=$ROOT_MAX_BYTES kind=root
  else
    max_lines=$CRATE_MAX_LINES max_bytes=$CRATE_MAX_BYTES kind=crate
  fi
  (( lines <= max_lines )) \
    || fail size "$file: $lines lines (the $kind budget is $max_lines lines)"
  (( bytes <= max_bytes )) \
    || fail size "$file: $bytes bytes (the $kind budget is $max_bytes bytes)"
  # awk's length() counts characters in a UTF-8 locale, so count bytes under LC_ALL=C;
  # +1 for the newline, as `wc -c` counts it.
  while IFS=: read -r n len; do
    fail line "$file:$n: $len bytes (the line budget is $LINE_MAX_BYTES bytes)"
  done < <(LC_ALL=C awk -v max="$LINE_MAX_BYTES" \
    'length($0) + 1 > max { print NR ":" length($0) + 1 }' "$file")
done

# Check 2: local Markdown links resolve.
LINKED_FILES=("${CLAUDE_FILES[@]}")
if [[ -d docs/claude ]]; then
  while IFS= read -r -d '' f; do LINKED_FILES+=("$f"); done < <(
    find docs/claude -maxdepth 1 -name '*.md' -print0 | sort -z)
fi
for file in "${LINKED_FILES[@]}"; do
  dir=$(dirname "$file")
  while IFS= read -r link; do
    [[ -z "$link" ]] && continue
    path="${link%%#*}"
    [[ -z "$path" ]] && continue
    target="$dir/$path"
    [[ -e "$target" ]] || fail link "$file: broken link '$link' (resolves to '$target')"
  done < <(grep -oE '\]\([^) ]+\)' "$file" \
    | sed -E 's/^\]\(//; s/\)$//' \
    | grep -Ev '^(https?://|mailto:|#|/)' || true)
done

# Check 3: docs/claude/INDEX.md lists every guide.
if [[ -d docs/claude ]]; then
  INDEX=docs/claude/INDEX.md
  if [[ ! -f "$INDEX" ]]; then
    fail index "docs/claude/ exists but $INDEX is missing"
  else
    for md in docs/claude/*.md; do
      [[ "$md" == "$INDEX" ]] && continue
      name=$(basename "$md")
      grep -qF "($name)" "$INDEX" || fail index "$md is not linked from $INDEX"
    done
  fi
fi

if (( FAIL == 0 )); then
  echo "OK: all CLAUDE.md checks passed (${#CLAUDE_FILES[@]} CLAUDE.md files)"
fi
exit "$FAIL"
