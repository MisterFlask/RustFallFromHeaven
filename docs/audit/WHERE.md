# Where the audit is

Started 2026-12-23 03:54 UTC; ends by 2026-12-25 03:54 UTC. Branch `claude/determined-brown-vunjc5`.
The checks are described in docs/AUDIT.md, the findings are in `findings.jsonl` (one JSON object a line).
Baseline (before any fix): `a4e298d1`.

- Step 1 done: every check finds its known cases on `a4e298d1` plus the instruments, and none flags the two correct civics.
- Step 2, round 1 (static leads, F101-F216), and round 2 (first game batch, F301-F372) are fixed, gated, and on master (round 2: `09240e25`, 2026-12-23 07:27 UTC).
- Round 3 (check 3, F373-F410) is on master (`06607025`, 2026-12-23 07:55 UTC).
- Round 4 (the reading sweep, F501-F1187: 371 open findings in 26 areas): being fixed on the branch. The decisions left to the owner are in OWNER.md.
- Next: fix what the sweep and the leads confirm, by area; rerun the 83 entities `ffh effects` could not run (the scenario was fixed), and its live events; check 11 on what checks 7-10 flag and a random sample; then repeat.
- A finding's `status` is `open`, `fixed`, `owner's call`, `refuted`, `unsure`, or `duplicate of`. Only `open` ones wait for a fix.
