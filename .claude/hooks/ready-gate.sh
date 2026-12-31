#!/bin/bash
# PreToolUse hook (#2787): refuse to ready a pull request whose gates are not
# stamped for its head (.github/scripts/ready_gate.py says what it matches and
# lets through). Most tool calls name no pull request, so a cheap look at the
# call first keeps the Python off every Bash command.
input="$(cat)"
case "$input" in
  *ready*|*pull*|*draft*|*"pr create"*) ;;
  *) exit 0 ;;
esac
printf '%s' "$input" | exec python3 "$(dirname "$0")/../../.github/scripts/ready_gate.py"
