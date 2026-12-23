# Where the audit is

Started 2026-12-23 03:54 UTC; ends by 2026-12-25 03:54 UTC. Branch `claude/determined-brown-vunjc5`.
The checks are described in docs/AUDIT.md, the findings are in `findings.jsonl` (one JSON object a line).
Baseline (before any fix): `a4e298d1`.

- Step 1 (build the checks): in progress.
- Step 1 done: every check finds its known cases on `a4e298d1` plus the instruments, and none flags the two correct civics.
- Step 2 and round 1 (the static leads) are fixed, gated, and on master (2026-12-23 06:1x UTC).
- Next: a fresh batch on the merged build (usage and decisions, stress with `FFH_AUDIT=collect`, `ffh effects`), the reading sweep over the entity sheets, then the leads of checks 3, 5, 6, 8, 9, 12, then check 11 on what they flag.
