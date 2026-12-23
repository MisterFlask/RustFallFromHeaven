# Where the audit is

Started 2026-12-23 03:54 UTC; ends by 2026-12-25 03:54 UTC. Branch `claude/determined-brown-vunjc5`.
The checks are described in docs/AUDIT.md, the findings are in `findings.jsonl` (one JSON object a line).
Baseline (before any fix): `a4e298d1`.

- Step 1 done: every check finds its known cases on `a4e298d1` plus the instruments, and none flags the two correct civics.
- Step 2, round 1 (static leads, F101-F216), and round 2 (first game batch, F301-F372) are fixed, gated, and on master (round 2: `09240e25`, 2026-12-23 07:27 UTC).
- Round 3 (check 3, F373-F410) is on master (`06607025`, 2026-12-23 07:55 UTC).
- Rounds 4 to 7 (F501-F1297: the reading sweep, the 24-game batch, events and cards, the stress batch) passed one gate and are on master (2026-12-23, about 10:10 UTC). No fix is waiting to ship.
- Round 8 (F1299-F1316, small siblings) is on master (2026-12-23, 10:40 UTC).
- Round 9 (F1318-F1350, from games 48-71 on the round 7 build) and the display fixes (F1351-F1355) are on master (`0ed5dac8`, 2026-12-23, about 12:10 UTC).
- The second reading sweep (250 sheets, all tables but events) is read and refuted: 370 findings, F1356-F1725, grouped by cause. 21 decisions went to OWNER.md; the rest are round 10, written and on the branch; its first gate runs since about 11:55 UTC. Ten leftovers of it are F1726-F1735.
- Check 11 is done for civics (turns 120 to 340), religions (9 pairs, too few to say anything) and techs (14 positions): nothing forced clearly beats the AI's pick. Despotism and God King are valued thousands below the pick but measure within noise of it (owner's F214, F215).
- Rounds 10 and 11 (F1356-F1754) are on master (`27576f53b`, 2026-12-23, 13:36 UTC).
- The third reading sweep (250 sheets) found 30 (F1755-F1784), the fourth game batch (seeds 48-71, round 10 build) F1785-F1799, the review of the audit's own changes F1801-F1806. Rounds 12 to 14 fix them and are on master (`f3ee7daae`, 2026-12-23, about 15:15 UTC).
- In 9 of the 24 games of that batch player 0 (Infernals or Mercurians from the start) was dead from turn 1 (F1792, our own mistake): read nothing from it about Infernal, Mercurian, or Veil content. Seeds 48-71 are being played again on the round 14 build.
- The fourth reading sweep (307 sheets, events included, round 12 build) found 18 (F1807-F1824): 12 faults, 2 for the owner, 2 refuted, 2 duplicates. Round 15 fixes them; it is on the branch (`8b69f5ea5`), its gate runs since about 15:15 UTC.
- Stress matrix, round 10 build: 24 of 36 games finished before the time limit, no crash, one known violation (F1298). The teams set and the largest maps with 31 and more players were not reached: run them on a later build.
- Running: a search for siblings of every fixed cause (47 groups, by kind of fault); check 3 over every entity on the round 12 build.
- A finding's `status` is `open`, `fixed`, `owner's call`, `refuted`, `unsure`, or `duplicate of`. Only `open` ones wait for a fix.
