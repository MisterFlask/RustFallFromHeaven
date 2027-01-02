# What moves the Armageddon counter

The owner (2027-01-02) is considering stripping out most things that alter the Armageddon counter, since
Armageddon is meant to be averted by restoring seals, not by lowering the counter. This file lists
every source there was, how much each moved in played games, and what was done with it.

- **Cut** below is done on the branch: each was one line among a thing's other effects.
- **Open** still moves the counter and waits for the owner. The recommendations are Claude's
  proposals, not rulings.

## The result in short

Turn at which the counter reaches 100 (median and range; AI games, six civilizations, Standard map):

| | Normal | Quick |
|---|---|---|
| Before the cuts | 285 (264-330) | 191 (168-243) |
| After the cuts | 335 (293-404) | 229 (182-265) |
| The clock alone | 600 | 402 |

The Towers of Mastery and final Altars, at +20 each, are now nearly all that is left beside the clock:

| Points of the 100, per game | Normal before | Normal after | Quick before | Quick after |
|---|---|---|---|---|
| The clock | 47.5 | 55.9 | 47.8 | 55.4 |
| Tower of Mastery and final Altar | 14.5 | 37.8 | 16.9 | 39.5 |
| Prophecy of Ragnarok's units, net | about 4.3 | 4.6 | about 3.5 | 4.3 |
| Ascension | 1.6 | 2.5 | 0.8 | 0.8 |
| Elegy, Hallowing, and Peace, net | 0.4 | -1.0 | -0.4 | 0.0 |
| Everything cut | about 31.7 | 0 | about 31.4 | 0 |

The seals come due in a bunch at the end. Median turn at each threshold, Normal:

| Counter | 20 | 30 | 40 | 50 | 60 | 70 | 80 | 90 | 100 |
|---|---|---|---|---|---|---|---|---|---|
| Before the cuts | 107 | 136 | 162 | 204 | 232 | 236 | 254 | 268 | 285 |
| After the cuts | 119 | 179 | 235 | 246 | 250 | 286 | 295 | 306 | 335 |
| The clock alone | 120 | 180 | 240 | 300 | 360 | 420 | 480 | 540 | 600 |

A seal fails for 30 turns. Before the cuts the four from 60 to 90 came due within 36 turns; after them the
four from 40 to 70 still come within 51, because one +20 starts two seals at once.

**How it was measured.** 24 Quick games (seeds 1-24) and 16 Normal (seeds 1-16) before and after, the same
seeds, with every change of the counter traced to its caller, up to the turn it reached 100. One Normal game after the cuts
ended by domination at turn 303 without reaching it, and is left out of its median. In "before" a dying unit's Prophecy Mark is
counted with the Mark. These are AI games: a player who works at the counter moves it more. Nothing
here says which ending is better balanced; the samples are small for that.

## Open: for the owner

| Source | Change | Recommendation (proposed) |
|---|---|---|
| The doom clock (`deck/doom.rs`) | 100 over 600 turns (Normal) | Keep as the only source, at a new rate: see below |
| Tower of Mastery, final Altar (`armageddon.rs`) | +20 each | Cut. It is most of what is left beside the clock, and it skips seals |
| Ascension (`armageddon.rs`) | +20 | Cut. It has its own 50-turn clock and does not wait for Armageddon |
| Prophecy of Ragnarok (Prophecy Mark) | +1 per unit trained there while it lives | Replace: its units get Stigmata instead of the Mark. Little is left of it otherwise |
| Elegy of the Sheaim | +5, repeatable | Replace: a failing seal breaks 10 turns sooner |
| Hallowing of the Elohim | -5, repeatable | Replace: a failing seal takes 10 turns longer to break |
| Corlindale's Peace | -10 | Cut; he still ends every war. The owner set the 10 on 2026-12-31, so it was not touched |
| Mammon's Bargain | +10 | Leave. An exiled card: it is in no game (docs/EXILED_CARDS.md) |

**Rulings these proposals would overturn.**

- The +20 of the Tower and the final Altar is in the ending's rules (docs/ARMAGEDDON_ENDING.md, "Before the counter
  reaches 100"), and Ascension's is part of the Endless Winter (2026-12-26).
- The Hallowing: "the Elohim keep their unique exception on lowering the counter for now" (docs/RESOURCE_TECHS.md, rule 6).
- The Elohim's turn-limit win: 2026-12-06 and 2026-12-23.
- Corlindale's 10 points: 2026-12-31.
- The clock's 600 turns: 2026-12-22.

**The +20s and the rate are one decision.** The cuts took away about 31 points a game and moved 100 by only 50 turns,
because the later end left time for more Towers and Altars. While they stay, when they are finished sets the end
as much as the clock does.

**The Elohim's turn-limit win.** They win at turn 700 if the counter is below 100. None of the 80 games came near
it. On a pure clock it cannot happen: the counter is at 100 on turn 600. Proposed: drop it, with the
AI's `HoldBack` and `Outlast` routes, and leave the Elohim the seals.

**What the Sheaim get.** They already get half a golden age, stronger Planar Gates, and a wild gate for
each seal they break. Proposed: the Elegy above, and nothing more.

**The clock's rate.** On a pure clock at today's rate the counter would take twice as long to reach 100 as it did before the
cuts. Proposed: 350 turns at Normal (235 Quick), if every other source goes. That is:

- close to the pace after the cuts (335 and 229), and to what the owner's slower clock gave on
  2026-12-22 (228 at Quick);
- a seal every 35 turns, a little over the 30 each takes, so they come one at a time.

The timer after 100 is a sixth of the clock (`TIMER_DIVISOR`), so the divisor must change with the rate to
keep it at 100 turns; the turn limit is the clock plus the timer. If the +20s stay, 600 is about right as it is.

## Cut

Points per game are net, before the cuts, Normal / Quick. A dash: not seen in the 40 games.

| Source | Change | Points per game | Why |
|---|---|---|---|
| A religion's founding: Ashen Veil, Octopus Overlords | +5, +3; undone with the holy city | 4.6 / 4.7 | Religions have effects of their own |
| Ashen Veil in a city | +1 each | 3.9 / 3.9 | As above |
| Hyborem | +5 while he lives | 2.8 / 2.9 | A hero |
| Basium | +5 while he lives | 2.0 / 1.9 | A hero |
| Sariel's arrival; Sariel | +5; +5 while he lives | 4.6 / 4.9 | The Republic of Ash is the event |
| A holy city the Republic purges or razes | +2 | 0.1 / 0.1 | It still gives a Cinder Angel |
| War (Buboes's item) | +1 per living unit killed | 3.0 / 1.3 | +30 unholy attack and defense remains |
| Stigmata on the Unborn | +5 while it stands | 2.8 / 2.8 | A shrine |
| Pillar of Chains | +4 while it stands | 2.2 / 2.4 | A wonder with three other effects |
| The Necronomicon | +3 while it stands | 0.9 / 1.0 | A shrine |
| Eidolon | +1 each while it lives | 1.7 / 1.8 | A strong unit |
| Rosier | +2 while he lives | 0.7 / 0.7 | A hero |
| Mardero | +3 while he lives | 0.7 / 0.9 | A hero |
| Meshabber | +3 while he lives | 0.2 / 0.5 | A hero; still needs the counter at 70 |
| The Avatar of Wrath | +3 while he lives | 0.4 / 0.7 | He is a seal's event |
| Beast of Agares | +1 each while it lives | 0.2 / 0.3 | Its price is 4 population and disorder |
| Sphener; Valin | -3; -2 while he lives | -0.2 / -0.2 | Heroes |
| A civilization's death | +5 good, -5 evil | -0.6 / -0.3 | Nobody does it for the counter |
| Rob Graveyard | +1 | 0.9 / 0.7 | It still finds gold, a technology, or undead |
| A city razed | +1, +1 more per citizen over 5 | 0.8 / 0.3 | Razing has its own costs |
| Sanctify | -1 for City Ruins or a Graveyard | - | It still clears hell terrain and raises an Einherjar |
| A Necrototem destroyed | -2 | - | |
| Purge the Unfaithful | +3 | - | The AI never builds it |
| Agares's Well | +3 | - | An exiled card: it is in no game |
| 26 event choices, 2 mana flares, 2 signs | -10 to +10 | - | In no game: random events are gone (docs/PORTING.md, "No random events") |

The Republic of Ash's three changes were this game's own design, not FFH2's. They can come back on their own.

On City Ruins with no hell terrain beside them, Sanctify now only removes the ruins.

## What only reads the counter (left alone)

- **The seals** (20 to 90) and the last one (100), and Hyborem's arrival (25): `deck/doom.rs`, `armageddon.rs`.
- **Requirements:** Meshabber, the Mithril Golem, Bane Divine, and Glory Everlasting (70); the Hallowing (1).
- **Strength:** Stigmata (+1% per 2 points).
- **Planar Gates:** speed and room (`ffh/planar_gate.rs`).
- **Hell terrain's spread** (25, 50, 75): `ffh/custom.rs`.
- **Lairs:** more demons above 40 (`ffh/lairs.rs`).
- **The Orrery of Ceridwen:** +2 research per 10 points.
- **The most cultured city** is shown to everyone from 75.
- **Event triggers** with a counter requirement: in no game.
