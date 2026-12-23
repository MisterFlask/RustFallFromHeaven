# Where the audit is

Started 2026-12-23 03:54 UTC; ends by 2026-12-25 03:54 UTC. Branch `claude/determined-brown-vunjc5`.
The checks are described in docs/AUDIT.md, the findings are in `findings.jsonl` (one JSON object a line).
Baseline (before any fix): `a4e298d1`.

- Step 1 done: every check finds its known cases on `a4e298d1` plus the instruments, and none flags the two correct civics.
- Step 2, round 1 (static leads, F101-F216), and round 2 (first game batch, F301-F372) are fixed, gated, and on master (round 2: `09240e25`, 2026-12-23 07:27 UTC).
- Round 3 (check 3, F373-F410) is on master (`06607025`, 2026-12-23 07:55 UTC).
- Rounds 4 to 7 (F501-F1297: the reading sweep, the 24-game batch, events and cards, the stress batch) passed one gate and are on master (2026-12-23, about 10:10 UTC). No fix is waiting to ship.
- Round 8 (F1299-F1316, small siblings) is on master (2026-12-23, 10:40 UTC).
- Round 9 (F1318-F1350, from games 48-71 on the round 7 build) and the display fixes (F1351-F1355) are written and pushed on the branch; their gate (`r9b`) is running since about 11:20 UTC. Not on master yet.
- The second reading sweep (250 sheets, all tables but events) is read and refuted: 370 findings, F1356-F1725, grouped by cause. 21 decisions went to OWNER.md; the rest are round 10, being fixed since about 11:35 UTC in this worktree (uncompiled until its gate).
- Check 11, `civic:all` at turns 120 to 340, single pairs: no forced civic clearly beats the AI's pick (largest |t| 1.6; Conquest -9% output). Despotism and God King are valued thousands below the pick but measure within noise of it. `religion:all` and `tech:all` still run.
- Next: ship round 9; gate and ship round 10; another usage batch and stress games on that build; F-numbers of what they show.
- A finding's `status` is `open`, `fixed`, `owner's call`, `refuted`, `unsure`, or `duplicate of`. Only `open` ones wait for a fix.
