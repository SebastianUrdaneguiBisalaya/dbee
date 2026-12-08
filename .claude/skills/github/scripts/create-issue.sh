#!/usr/bin/env bash
# Validates an issue and, only if valid, creates it with `gh issue create`.
# Usage: create-issue.sh --title "<title>" --body-file <file>
set -euo pipefail

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
title=""; body=""
while (( $# )); do
  case "$1" in
    --title) title="${2:-}"; shift 2 ;;
    --body-file) body="${2:-}"; shift 2 ;;
    *) echo "usage: $0 --title \"<title>\" --body-file <file>" >&2; exit 2 ;;
  esac
done
[[ -n "$title" && -n "$body" ]] || { echo "usage: $0 --title \"<title>\" --body-file <file>" >&2; exit 2; }

if printf '%s\n' "$title" | grep -qiE 'co-authored-by|generated (with|by)|🤖|noreply@anthropic\.com'; then
  echo "FAILED: agent attribution is not allowed in the title" >&2; exit 1
fi
types="feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert"
[[ "$title" =~ ^(${types})(\([a-z0-9._/-]+\))?!?:\ [^[:space:]] ]] || {
  echo "FAILED: title must be 'type(scope): subject' (types: ${types//|/, })" >&2; exit 1; }

"$dir/validate-issue.sh" "$body"
"$dir/guard-gh.sh" "gh issue create"
# Capture stderr (stdout passes through) to explain sandbox failures.
rc=0
{ out="$(gh issue create --title "$title" --body-file "$body" 2>&1 1>&3 3>&-)" || rc=$?; } 3>&1
[[ -z "$out" ]] || printf '%s\n' "$out" >&2
if (( rc != 0 )) && [[ "$out" == *config*"operation not permitted"* ]]; then
  echo "HINT: sandboxed gh; run this script alone by its relative path and see references/sandbox-setup.md" >&2
fi
exit "$rc"
