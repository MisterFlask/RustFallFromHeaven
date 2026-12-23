#!/bin/sh
# ai-force.sh: one position, one option forced for one player, against the same game as the AI
# plays it (`ffh force`; docs/AUDIT.md, check 11).
#
#   tools/ai-force.sh --bin DIR (--seed S --turn T | --save FILE) --player P --choice KIND:TYPE
#                     [--turns N] [--rolls R] [--grant-tech TECH_X].. [--when decision|now]
#                     [--out DIR] [run options: --civs N --size WORLDSIZE_X ...]
#   tools/ai-force.sh --bin DIR (--seed S --turn T | --save FILE) --player P --list KIND
#
# Plays seed S to turn T (run options as `ffh stats`; default 6 civs on a standard map), then
# resumes the save for N turns (default 35) twice: as the AI plays, and with the option forced.
# Prints the forced branch turn by turn, what was forced when, and both ends side by side. P is a
# player's number or its civilization. --rolls R (default 1) does it for R reseeds and prints means
# and a paired t instead (tools/audit/force.py). --list KIND prints the options of the AI's next
# decision of that kind with its values. `ffh force` alone prints its usage; the kinds and places
# are in crates/ffh-cli/src/force.rs. DIR is a build output (`tools/agents/build-tree.sh --bins ffh`).
set -e
usage() { sed -n '2,16p' "$0"; exit 2; }
BIN= SEED= TURN= FROM= PLAYER= CHOICE= KIND= TURNS=35 ROLLS=1 WHEN= OUT= GRANT= EXTRA=
while [ $# -gt 0 ]; do
  case "$1" in -h|--help) usage ;; esac
  [ $# -ge 2 ] || { echo "ai-force.sh: $1: a value" >&2; exit 2; }
  case "$1" in
    --bin) BIN=$2 ;;
    --seed) SEED=$2 ;;
    --turn) TURN=$2 ;;
    --save) FROM=$2 ;;
    --player) PLAYER=$2 ;;
    --choice) CHOICE=$2 ;;
    --list) KIND=$2 ;;
    --turns) TURNS=$2 ;;
    --rolls) ROLLS=$2 ;;
    --when) WHEN=$2 ;;
    --out) OUT=$2 ;;
    --grant-tech) GRANT="$GRANT --grant-tech $2" ;;
    *) EXTRA="$EXTRA $1 $2" ;;
  esac
  shift 2
done
[ -n "$BIN" ] && [ -n "$PLAYER" ] && [ -n "$CHOICE$KIND" ] || usage
[ -n "$FROM" ] || { [ -n "$SEED" ] && [ -n "$TURN" ]; } || { echo "ai-force.sh: --seed S --turn T, or --save FILE" >&2; exit 2; }
RUN=${EXTRA:---civs 6 --size WORLDSIZE_STANDARD}
HERE="$(dirname "$0")"
SLOT="$HERE/agents/slot.sh"
if [ -n "$FROM" ]; then NAME=$(basename "$FROM" .ffhsave); else NAME="s$SEED-t$TURN"; fi
OUT=${OUT:-${TMPDIR:-/tmp}/ffh-force/$NAME}
mkdir -p "$OUT"
SAVE=$FROM
if [ -z "$SAVE" ]; then
  SAVE="$OUT/fork.ffhsave"
  "$SLOT" "$BIN/ffh" save "$SAVE" --to-turn "$TURN" --seed "$SEED" $RUN >/dev/null
fi

if [ -n "$KIND" ]; then
  exec "$SLOT" "$BIN/ffh" force "$SAVE" --player "$PLAYER" --list "$KIND" $GRANT
fi
if [ "$ROLLS" -gt 1 ]; then
  # A list of one case for force.py, written by python: names need no quoting then.
  python3 - "$OUT/case.json" "$SAVE" "$PLAYER" "$CHOICE" "$TURNS" "$WHEN" $GRANT <<'PY'
import json
import os
import sys
out, save, player, choice, turns, when, *grant = sys.argv[1:]
case = {"save": os.path.abspath(save), "player": player, "choice": choice, "turns": int(turns), "grant": [g for g in grant if g != "--grant-tech"]}
if when:
    case["when"] = when
with open(out, "w", encoding="utf-8") as f:
    json.dump([case], f)
PY
  exec python3 "$HERE/audit/force.py" cases --bin "$BIN" --out "$OUT" --rolls "$ROLLS" "$OUT/case.json"
fi
exec "$SLOT" "$BIN/ffh" force "$SAVE" --player "$PLAYER" --choice "$CHOICE" --turns "$TURNS" ${WHEN:+--when "$WHEN"} $GRANT --pair
