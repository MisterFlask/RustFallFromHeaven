# What moves the Armageddon counter

Only the doom clock: 100 points over 600 turns at Normal speed, 402 at Quick. The owner ruled on
2027-01-02 that nothing else moves it, since Armageddon is averted by restoring seals, not by lowering the
counter. This file lists every source there was, how much each moved in played games, and what became of it.

## What each source did

Turn at which the counter reaches 100 (median and range; AI games, six civilizations, Standard map):

| | Normal | Quick |
|---|---|---|
| Before any cut | 285 (264-330) | 191 (168-243) |
| After the lesser sources went | 335 (293-404) | 229 (182-265) |
| Now: the clock alone | 600 | 402 |

"Before" and "after" below are before and after the lesser sources went, with the larger ones still there:

| Points of the 100, per game | Normal before | Normal after | Quick before | Quick after |
|---|---|---|---|---|
| The clock | 47.5 | 55.9 | 47.8 | 55.4 |
| Tower of Mastery and final Altar | 14.5 | 37.8 | 16.9 | 39.5 |
| Prophecy of Ragnarok's units, net | about 4.3 | 4.6 | about 3.5 | 4.3 |
| Ascension | 1.6 | 2.5 | 0.8 | 0.8 |
| Elegy, Hallowing, and Peace, net | 0.4 | -1.0 | -0.4 | 0.0 |
| Everything cut | about 31.7 | 0 | about 31.4 | 0 |

The seals came due in a bunch at the end. Median turn at each threshold, Normal:

| Counter | 20 | 30 | 40 | 50 | 60 | 70 | 80 | 90 | 100 |
|---|---|---|---|---|---|---|---|---|---|
| Before the cuts | 107 | 136 | 162 | 204 | 232 | 236 | 254 | 268 | 285 |
| After them | 119 | 179 | 235 | 246 | 250 | 286 | 295 | 306 | 335 |
| Now | 120 | 180 | 240 | 300 | 360 | 420 | 480 | 540 | 600 |

A seal fails for 30 turns. Before the cuts the four from 60 to 90 came due within 36 turns, because one +20
starts two seals at once. Now they come 60 turns apart.

Six Quick games with the final rules (seeds 1-6, checked every 20 turns) followed the clock exactly. Five
reached 100; one was won by the Endless Winter at turn 192.

**How it was measured.** 24 Quick games (seeds 1-24) and 16 Normal (seeds 1-16) before and after, the same
seeds, with every change of the counter traced to its caller, up to the turn it reached 100. One Normal game after the cuts
ended by domination at turn 303 without reaching it, and is left out of its median. In "before" a dying unit's Prophecy Mark is
counted with the Mark. These are AI games: a player who works at the counter moves it more. Nothing
here says which ending is better balanced; the samples are small for that.

## The larger sources (the owner's rulings, 2027-01-02)

| Source | Was | Now |
|---|---|---|
| The doom clock (`deck/doom.rs`) | 100 over 600 turns (Normal) | The same, and the only source. 350 turns was proposed; the owner kept 600 |
| Tower of Mastery, final Altar | +20 each | Nothing. Their cities are still lifeboats |
| Ascension | +20 | Nothing. The Endless Winter has its own 50-turn clock |
| Prophecy of Ragnarok | +1 per unit trained there while it lives | The wonder and its Prophecy Mark are gone |
| Elegy of the Sheaim | +5, repeatable | A failing seal breaks 10 turns sooner (6 at Quick) |
| Hallowing of the Elohim | -5, repeatable | A failing seal breaks 10 turns later |
| Corlindale's Peace | -10 | He still ends every war |
| The Elohim's win at the turn limit | The counter below 100 at turn 700 | Gone: the clock reaches 100 at turn 600 |
| Mammon's Bargain | +10 | Left: an exiled card, in no game (docs/EXILED_CARDS.md) |

These replace earlier rulings: the +20 of the lifeboat wonders and of the Endless Winter (2026-12-26), the
Elohim's turn-limit win (2026-12-06, 2026-12-23), Corlindale's 10 points (2026-12-31), and the Elohim's
exception on lowering the counter (docs/RESOURCE_TECHS.md, rule 6).

**How the two rituals work** (`ProjectInfo::seal_turns`, `Game::doom_move_seal`). The details are Claude's
defaults, not rulings:

- They move the failing seal closest to breaking, never the last seal at the Seven Pines.
- The Elegy can make it break at the end of the turn at the soonest.
- The Hallowing never leaves it more turns than a seal starts with (30, 20 at Quick), so Hallowings do not add up.
- Neither can be made with no seal failing, nor once the counter has reached 100: otherwise a chain of
  Hallowings could put off the ending, which waits for the last failing seal.
- Everyone is told.
- The AI makes at most one for each seal that has started to fail, when it will be done in time
  (`civs::own::seal_ritual`).

**An older save** loses the Prophecy of Ragnarok and the marks, but keeps what they had added: the counter's points,
and the city's culture, Priest slot and Great Prophet points (Claude's default).

**The turn limit** still ends a game where the counter does not rise: with the counter switched off, or a
shorter limit set by hand. The highest score wins it, alone (Claude's default).

## The lesser sources (cut)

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
- **Requirements:** Meshabber, the Mithril Golem, Bane Divine, and Glory Everlasting (70).
- **Strength:** Stigmata (+1% per 2 points).
- **Planar Gates:** speed and room (`ffh/planar_gate.rs`).
- **Hell terrain's spread** (25, 50, 75): `ffh/custom.rs`.
- **Lairs:** more demons above 40 (`ffh/lairs.rs`).
- **The Orrery of Ceridwen:** +2 research per 10 points.
- **The most cultured city** is shown to everyone from 75.
- **Event triggers** with a counter requirement: in no game.
