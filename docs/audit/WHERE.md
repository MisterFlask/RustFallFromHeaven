# Where the audit is

Started 2026-12-23 03:54 UTC; ends by 2026-12-25 03:54 UTC. Branch `claude/determined-brown-vunjc5`.
The checks are described in docs/AUDIT.md, the findings are in `findings.jsonl` (one JSON object a line).
Baseline (before any fix): `a4e298d1`.

- Step 1 (build the checks): in progress.
- Step 1 done: every check finds its known cases on `a4e298d1` plus the instruments, and none flags the two correct civics.
- Step 2: gate running on `fa7f90ec`; merge to master once it passes.
- Step 3-6, round 1: the static leads (checks 1, 2, 4, 7, 10) are triaged and refuted (`findings.jsonl`), their fixes are in the tree and NOT YET COMPILED OR TESTED.
- Running: `ffh effects` over everything, the stress batch with `FFH_AUDIT=collect`. Next: the reading sweep over the entity sheets.
