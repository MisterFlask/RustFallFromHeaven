# Where the audit is

Started 2026-12-23 03:54 UTC; ends by 2026-12-25 03:54 UTC. Branch `claude/determined-brown-vunjc5`.
The checks are described in docs/AUDIT.md, the findings are in `findings.jsonl` (one JSON object a line).
Baseline (before any fix): `a4e298d1`.

- Step 1 done: every check finds its known cases on `a4e298d1` plus the instruments, and none flags the two correct civics.
- Step 2, round 1 (static leads, F101-F216), and round 2 (first game batch, F301-F372) are fixed, gated, and on master (round 2: `09240e25`, 2026-12-23 07:27 UTC).
- Round 3 (check 3, F373-F410) is on master (`06607025`, 2026-12-23 07:55 UTC).
- Rounds 4 to 7 (F501-F1297: the reading sweep, the 24-game batch, events and cards, the stress batch) passed one gate and are on master (2026-12-23, about 10:10 UTC). No fix is waiting to ship.
- Round 8 (F1299-F1316, small siblings) is on master (2026-12-23, 10:40 UTC).
- Round 9 (F1318-F1350, from games 48-71 on the round 7 build) is being fixed.
- Running: a second reading sweep over every table but events (250 sheets), and `tools/audit/force.py find` with `civic:all`, `religion:all` and `tech:all` on random positions (check 11).
- Next: gate and ship round 9; trace what the sweep and check 11 show; another usage batch on the result.
- A finding's `status` is `open`, `fixed`, `owner's call`, `refuted`, `unsure`, or `duplicate of`. Only `open` ones wait for a fix.
