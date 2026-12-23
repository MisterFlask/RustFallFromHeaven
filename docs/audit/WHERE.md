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
- The fourth reading sweep (307 sheets, events included, round 12 build) found 18 (F1807-F1824): 12 faults, 2 for the owner, 2 refuted, 2 duplicates. Round 15 fixes them and is on master (`260f37f2e`, 2026-12-23).
- A search by cause (siblings of 1,008 findings in 47 groups) found 69 (F1825-F1893): 50 faults. Round 16 fixes them (`f8b83cf0e`), on the branch. A second search, over the causes of round 16 alone, found 14 (F1897-F1910): 11 faults, 1 duplicate, 2 refuted. Round 17 fixes them (`d473a613b`). 
- Seeds 48-71 were played again on the round 14 build, all 24 sound. Against the round 7 build: casts without effect 706 to 46 and Grigori Medics are trained again; ships idle in port 218 to 266 and idle Settlers 231 to 248, so no gain there. Its eleven leads gave 21 findings (F1911-F1931): 5 for the owner, 1 duplicate, 15 faults, which round 18 fixes (`c18a62380`). Most countable AI fixes of rounds 9 to 14 show in the records.
- Stress matrix: 24 of 36 games on the round 10 build finished before the time limit, no crash, one known violation (F1298). The 8 team games finished on the round 14 build: no crash, no violation. The largest maps with 31 and more players are not played yet.
- Check 3 ran again over all 3,503 entities on the round 12 build: nothing got worse. Its scene could not cast 115 spells, so `crates/ffh-core/tests/audit_cast` casts 105 of them in scenes of their own (the other 10 are battle spells of Wonders): 13 findings (F1932-F1944), 10 faults, round 19.
- A third search by cause (rounds 17 and 18) found 7, all faults (F1945-F1951), round 20. The three searches found 50, 11 and 7 faults.
- The first gate of rounds 16 and 17, and the first of rounds 16 to 18, each failed on two tests: a new function not in the list of rule exceptions, a race between two tests, and a test that took a finished order for lost production. No fault of the game. The next gate passed: rounds 16 to 18 are on master (`f1495b169`, 2026-12-23). Rounds 19 to 22 are on master too (`c66f8817a`, 2026-12-23): turn time median +4%, total unchanged, on 18 saves.
- A fourth search by cause found 12 faults (F1954-F1965, round 21) and a fifth 4 (F1966-F1969, round 22). The five searches found 50, 11, 7, 12 and 4.
- Running: seeds 48-71 once more, on the round 22 build, to compare idle ships, armies and Settlers with the round 14 build.
- A finding's `status` is `open`, `fixed`, `owner's call`, `refuted`, `unsure`, or `duplicate of`. Only `open` ones wait for a fix.

## Stopped here (2026-12-23, about 17:40 UTC, at the owner's word)

Everything written is on master (rounds 1 to 23); no confirmed finding waits for a fix. If the work goes on:

- The 24 games of seeds 48-71 on the round 22 build are read (check 12): Settlers idle for 20 turns or more 195 (248 on the round 14 build), casts without effect 31 (46). All 24 sound.
- Round 23 did five of the owner's decisions (F736; F214, F215, F330; F149; F143; F204, F335, F337 and the rest of that line). `docs/AI_LOG.md` has the counts of 12 games.
- Not played: the 4 largest stress maps (31 and more players).
- Not searched: siblings of round 22's causes. No full round has come up empty yet (the last search found 4).
- Not photographed: the refused Disband button, the Causeway, the unit cards of Evoker and Battlemage, the city defense chip.
- Seen, not looked into: the panel of Rites of Oghma prints its rule text twice, the second time as a quotation.
- `docs/audit/OWNER.md` has the decisions that are the owner's.
