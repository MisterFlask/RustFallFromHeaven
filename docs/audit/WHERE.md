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
- The third reading sweep (250 sheets) found 30: F1755-F1784. 27 of them and F1792 are round 12, on the branch; gate `r12` runs since 13:37 UTC.
- The fourth game batch (starting seeds 48-71, round 10 build) gave F1785-F1799. In 9 of its 24 games player 0 (Infernals or Mercurians from the start) was dead from turn 1 (F1792, our own mistake): read nothing from it about Infernal, Mercurian, or Veil content until those 9 are replayed. Round 13 (F1787-F1789, F1793, F1794, F1796-F1800: the AI's ships and Settlers, governed cities) is being written.
- Running: the stress matrix on the round 10 build; so far no crash and one known violation (F1298).
- Next: ship round 12, then 13; replay the 9 games; read the events and everything a round 10-13 fix touched once more.
- A finding's `status` is `open`, `fixed`, `owner's call`, `refuted`, `unsure`, or `duplicate of`. Only `open` ones wait for a fix.
