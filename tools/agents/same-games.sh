#!/bin/sh
# same-games.sh [--base X] [--new X] [--set quick|dev|val|all|C1,C2]
# The refactor gate of docs/AI_ARCHITECTURE.md (section 2.4): the base and the change play the
# same configs (perf-ab.sh `same`, every turn's checksum compared) under each variant:
# telemetry off, telemetry on (FFH_TELEMETRY=1, which also runs the prediction ledger's
# estimators), and each probe (docs/PROBES.md) played by every civilization. All variants run at
# once through the run cache and the CPU slots. Exit 0 only when every variant is identical.
# tests/save_resume.rs is the other half of the gate (build-tree.sh --test).
set -u
dir=$(dirname "$0")
base_args=""; new_args=""; set_name="quick"
while [ $# -gt 0 ]; do
    case "$1" in
        --base) base_args="--base $2"; shift 2 ;;
        --new) new_args="--new $2"; shift 2 ;;
        --set) set_name="$2"; shift 2 ;;
        *) echo "same-games.sh: unknown argument $1" >&2; exit 2 ;;
    esac
done
tmp=$(mktemp -d)
# Build both sides once (serially, before the variants race for the build lock).
python3 "$dir/perf_ab.py" $base_args $new_args same --set E1 > "$tmp/prebuild" 2>&1 || true
run() {  # name, env assignment (or "-")
    if [ "$2" = "-" ]; then
        python3 "$dir/perf_ab.py" $base_args $new_args same --set "$set_name" > "$tmp/$1" 2>&1
    else
        env "$2" python3 "$dir/perf_ab.py" $base_args $new_args same --set "$set_name" > "$tmp/$1" 2>&1
    fi
    echo $? > "$tmp/$1.rc"
}
run plain - &
run telemetry FFH_TELEMETRY=1 &
run rush FFH_AI_PROBE_RUSH_ONLY=ALL &
run horde FFH_AI_PROBE_HORDE_ONLY=ALL &
run turtle FFH_AI_PROBE_TURTLE_ONLY=ALL &
run expand FFH_AI_PROBE_EXPAND_ONLY=ALL &
wait
status=0
for v in plain telemetry rush horde turtle expand; do
    rc=$(cat "$tmp/$v.rc")
    [ "$rc" = 0 ] || status=1
    echo "== $v (exit $rc)"
    grep -v '^\[agents\]' "$tmp/$v" | grep -v '^perf-ab' || true
done
rm -rf "$tmp"
[ $status = 0 ] && echo "same-games: IDENTICAL in every variant" || echo "same-games: DIFFERENT (see above)"
exit $status
