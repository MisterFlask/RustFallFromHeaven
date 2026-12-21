# Battle tactics (retired)

**Retired 2026-11-21 (the owner's decision).** Squads the player arranges by hand
(docs/ENGAGEMENTS.md, "Squads") do a tactic's two jobs, who fights and where each stands, for the
defence as for the attack. What survives is the default tactic, Line: it was the auto formation,
which still arranges every Auto squad (docs/ENGAGEMENTS.md, "Where the units stand"). This file
records what was tried, what it measured and why it went.

Nothing of the tactics is left in the code. `Army::tactic`, `City::garrison_tactic`,
`data/json/battle_tactics.jsonc`, the `army_tactic` and `garrison_tactic` commands, the AI's
`tactics.rs`, the lab's `tactic:` and `dtactic:` words and `battles_tactics.py` went with save
format 60. The full spec and every matrix are in this file's git history (before 2026-12-21).

## Why they were tried

In November 2026 the attacker could drag its units on the battle plan's board before every attack,
and the defender and the AI always fought in the auto formation. Careful play meant arranging a
grid for each attack, and nothing could be prepared for a defence. The owner's direction was
"doctrines before grids": an army, and a city's garrison, had one standing tactic, changed rarely
(a change took effect at the start of the owner's next turn), and every battle was arranged by it.
Built 2026-11-10.

## What they were

A side then committed about 8 of its units from a larger pool, so a tactic chose both who fought
(selection) and where each stood (placement). A **guard** is a unit that strikes or charges, a
**support** unit any other.

| Tactic | Selection | Placement | Meant for |
|---|---|---|---|
| Line (the default) | one unit of each kind, then the kinds in the auto formation's order | each unit in the first row of its rank order with room | a mixed army against an enemy not scouted |
| Charge | chargers first, not one of each kind | the chargers take the front row first | a mounted army in the open |
| Volley | one guard for each lane, then the support units, then the other guards | as Line | many archers or mages behind a screen |
| Vanguard | as Line | heroes and units of level 4 or more in the middle row, each behind a guard that is no veteran, when there are enough such guards to cover the front | carrying veterans through a battle won anyway |
| Square (dropped 2026-11-10, never shipped) | as Line | each lane filled front to rear: a guard, a support unit, a guard | keeping the support out of reach |

## What was measured

All of it was measured on 2026-11-10 with three rounds a battle, twice today's HP, a +100% charge
in the first round and up to 8 slots a side, so it does not describe battles today
(docs/ENGAGEMENTS.md, "One round, half the HP"). The round robin was 72 conditions (four armies,
three tech levels, 8 and 12 units, three grounds), 400 battles a matchup, the same army on both
sides. A score is the net share of HP in percent, the mean of attacking and defending.

Mean score against Line:

| | Open | Forest | Walls | Conditions beating Line / losing to it (of 72) |
|---|---|---|---|---|
| Charge | -1.4 | -5.5 | -0.7 | 25 / 31 |
| Volley | +5.5 | -4.8 | +1.0 | 25 / 16 |
| Vanguard | -1.6 | -3.7 | -0.8 | 0 / 15 |
| Square | -13.5 | -16.3 | -8.2 | 4 / 67 |

By army, against Line (open / forest / walls):

| | Melee with archers and mages | Mounted | Ranged | With a hero and veterans |
|---|---|---|---|---|
| Charge | -4.5 / -14.0 / -3.0 | -0.4 / +15.3 / -1.2 | +2.2 / -28.1 / -0.7 | -2.9 / +4.6 / +2.2 |
| Volley | +13.2 / +8.1 / +4.7 | 0 / 0 / 0 | +2.2 / -28.1 / -0.4 | +6.5 / +0.8 / -0.2 |
| Vanguard | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | -6.3 / -15.0 / -3.3 |
| Square | -13.3 / -21.4 / -15.6 | -6.6 / -11.9 / -5.6 | -30.5 / -17.1 / -8.6 | -3.7 / -14.8 / -3.0 |

- **The largest gains came from selection.** Charge's best result (+26.9, the early mounted army in a
  forest) filled 6 slots with Horsemen where Line took the archers. Volley's (+32.7, a late melee
  army of 12 in the open) took both mages and both archers where Line left a mage out. The ranged
  army lost 28.1 in a forest in both, its archers left out or its three guards too few to screen.
- **Vanguard cost HP and saved veterans.** In the battles its side won, its veterans fell 7.6% of
  the time against 19.0% in Line (0.40 of Line's). The bar was half of Line's in every army size
  and ground; it missed at 8 units behind walls (9.5% against 16.3%, 0.58) and shipped with that
  recorded.
- **Square** put its rear guards where they act once instead of twice, on a narrower front. It lost
  to every other tactic on every ground.

**The AI hardly used them.** It chose Charge for an army at least 60% chargers with at most 25%
support, Volley for one with at least two support units, 25% support and a guard for every lane,
else Line. Over 8 games of 250 turns, armies spent 94.4% of their turns in Line, 3.5% in Charge and
2.1% in Volley, and garrisons 99.6% in Line; Line was 96.1% of the battle sides counted. Few AI
stacks (at most 8 units) met either test.

## What became of the open ideas

- A grid of the player's own is a hand-set squad.
- Tactics of a civilization's own, scouting an enemy's tactic, and ordering reinforcements to fit a
  tactic lapsed with the tactics.
