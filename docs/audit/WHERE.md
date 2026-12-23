# Where the audit is

Started 2026-12-23 03:54 UTC; ends by 2026-12-25 03:54 UTC. Branch `claude/determined-brown-vunjc5`.
The checks are described in docs/AUDIT.md, the findings are in `findings.jsonl` (one JSON object a line).
Baseline (before any fix): `a4e298d1`.

- Step 1 done: every check finds its known cases on `a4e298d1` plus the instruments, and none flags the two correct civics.
- Step 2, round 1 (static leads, F101-F216), and round 2 (first game batch, F301-F372) are fixed, gated, and on master (round 2: `09240e25`, 2026-12-23 07:27 UTC).
- Round 3 (check 3, F373-F410) is on master (`06607025`, 2026-12-23 07:55 UTC).
- Round 4 (the reading sweep, F501-F1187) is fixed; its gate runs on branch `audit-r4` (same content as an ancestor of this branch). Ship it when it passes and mark its findings fixed.
- Round 5 (24-game batch, F1188-F1277) and round 6 (events, doom cards, Carcosa, F1278-F1294) are written; one gate covers both.
- 36 stress games on round 2's code: the dead-player, range, cast, and unit breaches are gone. Four kinds left (class counts, a vassal's win, a muster, two Doviello) are being traced.
- Next: 24 usage games of that batch (idle Settlers, never-chosen entities) against the round 1 batch; check 11 (`tools/audit/force.py`) on what checks 7-10 flag and a random sample, with the newest build; then repeat from the static checks.
- A finding's `status` is `open`, `fixed`, `owner's call`, `refuted`, `unsure`, or `duplicate of`. Only `open` ones wait for a fix.
