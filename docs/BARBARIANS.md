# Barbarians: how they arrive and how they play

How the barbarian player gets its units, what a barbarian band is, and how the barbarian AI plays
one. The bands are this game's rule (the owner's decision, 2026-11-29: "have barbs start arriving
in groups tuned to the turn number"; the details decided by the lead in two rounds). Bands start
at 3 units since 2026-12-01, when squads start at 3 places (docs/ENGAGEMENTS.md, "Squads"); they
started at 4 on 2026-11-30 (the owner's decision: "increase the squad size of barbarians, to
perhaps 4 at the start"; 2 before), when every city got a guard squad (docs/SIEGES.md).
The strongholds that hold the Wonders are this game's too (below). Everything else here is FFH2's.

**The rule: barbarians set out in bands, whatever raised them.** The mass is FFH2's (no more
barbarian units are made than FFH2's rules make, in expectation); they arrive together. Animals
and ships stay single.

## Four factions

Since 2026-12-30 (the owner's decision: "break up the barbarian civ into multiple factions"), FFH2's one
barbarian player is four, each a player and a team of its own (`Game::wild_players`), with its own name,
colour and flag:

| Faction | Its units | At peace with |
|---|---|---|
| **Barbarians** | orcs, lizardmen, skeletons and the other lairs' bands, barbarian cities and strongholds, ships | leaders with the Barbarian trait, but the Infernals' |
| **Animals** | the early wildlife, everything from animal dens | nobody |
| **Devils** | demons the world sends (Balors, Pit Beasts), the Horsemen, the Avatar of Wrath, the demons a seal's event lets loose, Hellfire's Champions | the Infernals |
| **Seal Guardians** | whatever guards a seal, the last one included (docs/ARMAGEDDON_EVENTS.md) | nobody |

- **Whose a unit is** follows from its type (`Game::wild_player_for`): an animal is the Animals', a unit born a
  demon the Devils', any other the Barbarians'. A guard is the Guardians' whatever its type, until the event ends.
- **Peace** (`Game::team_wild_ally`): each civilization starts at peace with one faction at most. The rule that
  ends it is the old one: from turn 20 the faction declares war on a human player with 1.5 times the score of
  the second. The Sheaim are at war with the Devils like anybody else.
- **The factions never fight one another** and are at peace together. In the code, `player_is_barbarian` and
  `team_is_barbarian` mean any of the four.
- **A lair is the faction's of what it spawns** (`Game::plot_lair_faction`), and only who is at war with that
  faction clears or explores it. So a leader with the Barbarian trait clears animal dens, and the Infernals
  clear the Barbarians' lairs.
- **Only the Barbarians hold cities.** One the others take is handed to them (`horde_after_city_acquired`).
- **As many units as before.** The density rules below count the four factions together
  (`Game::area_wild_units`), as they counted the one.
- **Saves before format 117** get the three new factions when loaded; units already on the map stay barbarian.

Below, "barbarians" covers all four where it speaks of density, and the Barbarians elsewhere.

## Where barbarian units come from

- **Animals first** (`Game::create_animals`): while the civilizations have fewer than 1.5 cities
  each, or before the first barbarian turn (the handicap's `barbarian_creation_turns_elapsed`,
  scaled by the game speed's `barb_percent`: turn 35 at Noble and Normal speed), the world gets
  animals, not barbarians. Animals come one at a time.
- **The wilderness** (`Game::create_barbarian_units`): each turn, for every area, FFH2's density
  rule: `quota = unowned plots / unowned_tiles_per_barbarian_unit` (the handicap's; halved under
  Raging Barbarians), `needed = quota - the barbarians' non-animal units in the area` (the
  barbarian cities' guards and the strongholds' garrisons are not counted, so neither lowers the
  number of bands: `area_city_guards`, `city/guards.rs`). Water areas
  get ships one at a time (`needed / 6 + 1`, each on its own plot), as in FFH2. **Land areas get
  whole bands** (below).
- **Lairs** (`plot_do_turn`): an improvement with a `spawn_unit_type` rolls "Spawn Unit" each
  turn at the handicap's `lair_spawn_rate` (scaled by the speed's `train_percent`), when the area's
  unowned plots per barbarian unit (animals counted, the barbarian cities' guards and the
  strongholds' garrisons not) exceed `TILES_PER_SPAWN` (6; 12 for an animal) and no other unit
  stands on it. **A lair of non-animals spawns a band**; an animal den one animal, as in FFH2. Other
  callers of `plot_spawn_lair_unit` (the doom card, Explore Lair's results, the start dens' packs)
  are unchanged.
- **Barbarian cities** train their own units (FFH2's `BarbCityProduction`). **Their raiders
  muster** in the city and set out as a band (the barbarian AI, below). A stronghold is the
  exception (below).
- **Strongholds**: barbarian cities that hold a Wonder, founded before turn 0, two more than there
  are civilizations (3 to 12; docs/MAPGEN.md, "Strongholds"). It
  trains no raiders, only what refills the garrison it was founded with, and never the list's unique
  units (a default of 2026-12-18; before it, strongholds trained raiders without end from turn 0).
  It never revolts to culture as another barbarian city does. Garrisons by tier and how one changes
  hands: docs/CARDS.md, section 1.

The lairs and the barbarian cities are where most barbarians come from: the lairs' gate lets
them fill an area to one barbarian per 6 unowned plots, the wilderness quota is one per 50 (at
Noble), so the wilderness quota is usually full and the wilderness spawns little after its first
turns (see "Measured").

## Bands

A band is several barbarian land units on one plot, as one selection group and one squad
(docs/ENGAGEMENTS.md, "Squads"), its size growing with the turn.
`crates/ffh-core/src/game/barbarian_bands.rs`; tests in `crates/ffh-core/tests/barbarian_bands.rs`.

**Size** (`Game::barbarian_band_size`), from three defines in data/json/rules_defines.jsonc:

| Define | Value | What |
|---|---|---|
| `BARBARIAN_BAND_SIZE` | 3 (2 until 2026-11-30, 4 on 2026-11-30; lowered to 3 on 2026-12-01 with base squad size 3) | a band's size on the first barbarian turn (and before it) |
| `BARBARIAN_BAND_TURNS` | 40 | turns (Normal speed, scaled by `barb_percent`) for each unit more |
| `BARBARIAN_BAND_MAX` | 5 | the largest band (never more than `ENGAGEMENT_SQUAD_PLACES`) |

`size = BAND_SIZE + (elapsed turns - first barbarian turn) / (BAND_TURNS x barb_percent / 100)`,
clamped to `BAND_SIZE` .. min(`BAND_MAX`, squad places). At Noble and Normal speed: 3 until turn
74, 4 from 75 to 114, 5 from 115. A later handicap starts later (Settler: turn 50, so 4 from 90
and 5 from 130). The speed scales both: at Quick, the default, the first barbarian turn is 23, with
4 from 49 and 5 from 75; at Marathon it is 3 until turn 299, 4 from 300, 5 from 460. The
measurements in this file are at Normal speed.

### The wilderness: whole bands

`barbarian_bands_this_turn(needed, quota, size) -> (bands, n)`: a band is `n = min(size, quota)`
units. When `needed >= n` (and `n >= 1`) the area gets `max(1, (needed / 6 + 1) / n)` bands this
turn, each of exactly `n` units (FFH2's `needed / 6 + 1` units a turn, in whole bands); otherwise
none. No partial band, and no band of one unless the area's whole quota is one (a small island).

**What a wilderness band is made of** (`Game::create_barbarian_band`, `barbarian_band_rows`): a
band of `n` has `(n - 1) / 2` back units when `n >= 3` (3 -> 1, 4 -> 1, 5 -> 2) and the rest
front units. One front type and one back type are drawn per band with FFH2's draw (over the unit
classes in order, each valid type draws `1 + rand(1000)` "Barb Unit Selection", +200 with
`UNITAI_ATTACK`; valid: the barbarians can train it, it attacks and is not defensive only, not a
world unit, of the land domain, its bonuses' trade techs known): the front among the valid types
whose first rank preference (`engage_row_order`) is the front row, the back among the others.
With no valid back type the band is all front units; with no valid front type, all back units.

**The draws, in order** (determinism): the band's plot (`map_sync_rand_plot`: not visible to a
civilization, next to land, passable, at least `MIN_BARBARIAN_STARTING_DISTANCE` from units, as a
single unit's plot is found), then the front type, then the back type (drawn only when the band
has back units or no front type was found).

### Lairs: a band at the chance divided by its size

A lair of non-animals (a Barrow's Skeletons, a Goblin Fort's goblins, the Ruins' Lizardmen,
Hellfire's Champions) spawns `size` units of its unit type (`Game::plot_spawn_lair_band`), at the
chance divided by the band's size: `chance = lair_spawn_rate x 10000 / train_percent / size`, the
same single "Spawn Unit" roll in the same place, so the same number of units in expectation. The
gate (unowned plots per barbarian unit above `TILES_PER_SPAWN`, no other unit on the lair) is
unchanged. Before the first barbarian turn the size is `BARBARIAN_BAND_SIZE`: lairs spawn threes
at a third of the chance from turn 0 (intended; pairs at half the chance until 2026-11-30, fours at
a quarter on 2026-11-30).

### One group, one squad

Whatever made it, a band's units are made with unit AI `UNITAI_ATTACK` and joined into the first
one's group, which the first unit made heads (a front unit for a wilderness band; the group's own
order would put a unit that withdraws or does collateral damage first): `Game::barbarian_band_of`.
The barbarians' squads are then synced and the plot's loose squads auto-sorted, so a band stands
as one squad (the barbarians have no armies; units arrive in their best row, and four of one front
type would otherwise stand in two squads). Nothing new is saved: a band is units in a group.

## How the barbarian AI plays a band

`crates/ffh-ai/src/units.rs` (`barbarian`, `is_band`, `band_goes`, `band_hunt_target`,
`is_raiders`, `muster`, `musters_in_city`). A band is a barbarian group with two or more land
fighters (not animals: they never group).

- **It decides as a squad.** A band decides its attack on an adjacent plot and its hunt target on
  the rules' battle forecast (`forecast::forecast`, 20 battles, the engagement played on a private
  RNG): it attacks when the plot falls or the defending line is wiped out with at least 50% (the
  barbarians' aggression kept), and hunts the first of its best three targets (nearest first, as
  before) that it would attack on its next turn. An attack whose power is under a quarter of the
  defenders' is declined without a forecast. A lone barbarian decides on its head's duel odds, as
  in FFH2. A Horseman or the Avatar of Wrath decides as a band even alone.
- **A city: on the trade** (2026-12-01, with the city guards). A battle is one round, so a city's
  guards are never wiped out in one, and the test above would never send a band at a city
  again. On a city's plot a band also attacks when the forecast's trade favours it
  (`forecast::Est::trade_favours`): the defenders are expected to lose units, at least as many as
  the band, and the band less than half of its own. One attack a turn, as before: a band does not
  press on. It decides again each turn, and the city it stands next to is besieged, so its guards
  neither heal nor return (docs/SIEGES.md). A band's hunt now takes enemy cities as targets by the
  same test (before, the hunt skipped cities, and a band reached one only by walking past it)
  **(default)**. Tests (`units::tests`): a band of three Skeletons attacks a city held by three Town
  Guards, not one held by three Palisade Guards, and not one with four Axemen in it.
- **The muster (barbarian cities).** The barbarians' raiders (army-role groups of land units that
  fight: not animals, not garrisons) on one plot join into one group while they fit in a squad's
  places (a large unit counting two), lone units and bands alike; only units with their full moves
  join (a group whose members have different moves left would keep the turn from ending). A raider
  group standing in a barbarian city with fewer units than the turn's band size, and room left in
  its squad, waits there: no hunt, no wander, no attack out; it defends the city if attacked. With
  the turn's size reached it sets out as one band. Garrison units (`UNITAI_CITY_DEFENSE`) are not
  raiders and are untouched. In the field nothing waits: a lone raider or a short band plays as
  before, and joins the raiders it shares a plot with.
- **It stays together.** Nothing in the barbarian player's play splits a group: barbarians never
  reach the civilizations' stack merging and splitting (`military::army` hands a barbarian group to
  `units::barbarian` first), the casters' stack-leaving and the wounded's heal split are not run for
  them. The rules can move a band's units one at a time (a bump off land a unit may not stand on, a
  withdrawal, a push-back with no plot for the whole group); the muster puts them back together
  when they share a plot with their full moves.
- **The standard AI's answer** is unchanged and reads a band as a stack: production's barbarian
  term (`local_threat`) sums the visible threat's power within 3 plots, so a band counts as its
  units; the field stacks' hunt (`military::hunt`) and attacks decide on the forecast of the
  squads, and the hunt's rough filter counts the target's units.

## A band against a city's guards

Every city has a guard squad from its founding (docs/SIEGES.md): a new city's Town Guards are what
a band meets first. Since 2026-12-01 a squad holds its owner's squad places (3 at the start, 4 with
Warfare, 5 with Military Strategy; a barbarian city's, the band size), at most `CITY_GUARDS` (5)
(`city_guard_cap`); the lab and games below were played with five guards and bands starting at 4.
The battles lab (2026-12-01, `ffh battles`, the rules as built, 300 runs a line:
a new city with no culture and no soldiers, `guards`), the band's squad fighting three battles;
taken / repulsed / held, and the units lost on average:

| Guards | Band | Taken | Repulsed | Held | Band lost | Guards lost |
|---|---|---|---|---|---|---|
| 5 Town Guards | 4 Skeletons (a Barrow) | 23% | 28% | 48% | 2.9 | 3.5 |
| 5 Town Guards | 5 Skeletons (from turn 75) | 90% | 0% | 10% | 1.6 | 4.9 |
| 5 Town Guards | 4 Goblins (a Goblin Fort) | 0% | 97% | 3% | 4.0 | 0.3 |
| 5 Town Guards | 4 Lizardmen (the Ruins) | 0% | 68% | 32% | 3.7 | 0.5 |
| 5 Town Guards | 4 Warriors | 12% | 55% | 33% | 3.4 | 3.0 |
| 5 Town Guards | 3 Warriors, 1 Archer | 9% | 68% | 23% | 3.5 | 2.8 |
| 5 Town Guards | 4 Axemen | 67% | 2% | 31% | 1.8 | 4.5 |
| 5 Palisade Guards | 4 Skeletons | 0% | 98% | 2% | 4.0 | 1.0 |
| 5 Palisade Guards | 5 Skeletons | 8% | 36% | 55% | 3.9 | 2.7 |
| 5 Palisade Guards | 4 Axemen | 3% | 71% | 25% | 3.6 | 2.3 |

The lab's three battles are an assault in one turn (the squad presses on). A barbarian band does
not press on: it attacks once a turn while the forecast's trade favours it ("How the barbarian AI
plays a band"), and the city it stands next to is besieged, so the guards it killed do not return
and the wounded do not heal while it stays; three turns of a band are close to the lab's three
battles, with the city's owner free to answer between them. A single battle never takes the city
(100% held on every line): four Skeletons kill 1.3 Town Guards and lose 0.8 in it. The Walls'
guards and the larger squads are in docs/SIEGES.md, "Measured".

Played games (the guardrail of docs/SIEGES.md, "Measured": 16 games, 200 turns): barbarians took
32 cities from civilizations with bands of (4, 40, 5) against the guards (39 on master with bands
of (2, 40, 5) and no guards; 18 before the band's city test was changed), and civilizations took
53 barbarian cities (38 on master).

## What the player is told

- The keyword **Band** (data/json/keywords.jsonc `KEYWORD_BAND`): "Barbarian units that spawn
  together and fight as one squad. Starts at 3 units, +1 every 40 turns (Normal speed), up to 5."
  The numbers are the defines' (a test in `crates/ffh-play/tests/keywords.rs`
  compares them).
- A lair of non-animals says `Spawns a Band of Skeleton units until eliminated` in its
  tooltip and help (`view/improvement_help.rs`), with the Band reminder in the tooltip's side box;
  an animal den keeps its line (`Spawns Lion barbarian units until eliminated`). Every lair now
  sends its effects with the data (before, only those with a clear gold did), so a lair's tooltip
  shows them.
- A band on the map shows as any stack does: one force tag and its units in the plot tooltip.

Screenshots (`node tools/barbarian-bands-shots.mjs --bin <built>/ffh-play`, staged by
`ffh-play stage barbarian-band`: a band of four made by the rules' band code two plots from the
human's capital, and a Barrow near it, on turn 4 of a duel; HD-2D, deviceScaleFactor 2):
docs/shots/barbarian-bands/band-map.png, band-tooltip.png, lair-tooltip.png.

## Measured

16 games, 200 turns, 6 civilizations, standard Fractal map, Noble, Normal speed
(`ai_metrics.py --seeds 1-16 --turns 200 --at 25,50,100,150,200`): master at f6917ac2 (base)
against the bands with `BARBARIAN_BAND_TURNS` 40 (the shipped value) and 25 (2, 25, 5: 3 from turn
60, 4 from 85, 5 from 110). Reported, not tuned on. (Round 1's tables, of the rule before lairs
and cities made bands, are in git history.) These tables and "Why 40 turns" below were measured
with bands starting at 2, (2, 40, 5), and cities without guards, before the change of 2026-11-30 (bands start at 4; city guards, docs/SIEGES.md); the numbers are kept as a
record.
The bands of (4, 40, 5) against cities with guards: "A band against a city's guards" above and
docs/SIEGES.md, "Measured".

| Measure | Base | Bands (2, 40, 5) | Bands (2, 25, 5) |
|---|---|---|---|
| barbarian units (animals included), turn 25 / 50 / 100 / 150 / 200 | 24 / 25 / 35 / 38 / 42 | 26 / 26 / 41 / 48 / 52 | 26 / 26 / 42 / 53 / 58 |
| non-animal barbarian units alive, turn 50 / 100 / 150 / 200 (mean a game) | 7.2 / 21.1 / 27.0 / 32.5 | 7.9 / 25.4 / 35.8 / 42.0 | 7.9 / 26.4 / 41.4 / 47.6 |
| barbarian cities, turn 100 / 200 (mean a game) | 1.1 / 3.4 | 1.4 / 3.2 | 1.6 / 3.9 |
| cities per civilization, turn 100 / 200 | 2.7 / 5.6 | 2.9 / 5.8 | 2.8 / 5.8 |
| military units per civilization, turn 100 / 200 | 15.2 / 26.9 | 15.2 / 28.1 | 15.3 / 27.9 |
| technologies per civilization, turn 200 | 15.6 | 16.0 | 15.8 |
| civilization cities taken by civilizations | 43 | 59 | 62 |
| barbarian cities taken by civilizations | 31 | 38 | 32 |
| civilization cities taken by barbarians | 27 | 27 | 23 |
| cities destroyed / wars / eliminated | 66 / 79 / 4 | 68 / 74 / 1 | 34 / 81 / 3 |
| of the destroyed, razed by barbarians / by civilizations | 10 / 43 | 8 / 49 | 3 / 25 |
| civilization cities barbarians took or razed | 37 | 35 | 26 |
| ms a turn, `ffh bench` alone, seed 1 (two rounds) | 60.6, 57.6 | 40.8, 40.0 | 33.6, 38.4 |
| ms a turn, `ffh bench` alone, seed 3 (two rounds) | 31.9, 30.4 | 27.6, 26.9 | 25.7, 28.4 |

The games differ from the first lair spawn on (lairs spawn pairs from turn 0), so the timings
compare different games; the bands do not make turns slower.

**The bands** (a throwaway trace over the same games; "city" is a mustered band leaving its city):

| Set out | (2, 40, 5) | (2, 25, 5) |
|---|---|---|
| wilderness, by size 1 / 2 / 3 / 4 / 5 | 33 / 46 / 5 / 2 / 0 | 38 / 31 / 16 / 2 / 0 |
| lairs, by size 2 / 3 / 4 / 5 | 102 / 16 / 8 / 0 | 88 / 16 / 12 / 15 |
| barbarian cities, by size 3 / 4 / 5 | 13 / 42 / 22 | 1 / 23 / 51 |
| wilderness, by 25-turn bucket from turn 50 | 48 / 16 / 5 / 8 / 5 / 4 | 45 / 13 / 11 / 8 / 10 / 0 |
| lairs, by bucket from turn 0 | 48 / 28 / 26 / 11 / 6 / 7 / 0 / 0 | 48 / 28 / 24 / 9 / 9 / 10 / 3 / 0 |
| barbarian cities, by bucket from turn 75 | 6 / 21 / 29 / 13 / 8 | 6 / 15 / 23 / 17 / 14 |
| battles in which band units attacked a civilization city, by attacking squad size | 1: 3, 2: 3, 3: 4, 4: 60, 5: 6 (and one of 9 with summons) | 1: 5, 2: 11, 3: 20, 4: 21, 5: 29, 6: 1 |
| of them taking the city | 3: 2, 4: 4, 5: 3, 9: 1 | 1: 1, 2: 2, 3: 2, 4: 2, 5: 4, 6: 1 |
| band units killed / civilization units killed by band units | 433 / 269 | 472 / 284 |
| city musters that set out; turns waited mean / median / max | 77; 25.8 / 23 / 67 | 75; 30.3 / 27 / 90 |
| still mustering at turn 200 (all games) | 45 groups, 93 units | 56 groups, 124 units |

**Lone barbarians.** Units that still set out alone: wilderness bands of one, 33 (38) over the 16
games: areas whose whole quota is one (small islands). Lone raiders seen in the field were
otherwise either the survivors of a band (127; 126) or units no band rule made (387; 375),
nearly all made outside cities and lairs by other rules: Ravenous Werewolves (92), Werewolves
(38) and Greater Werewolves (26), the Goblin Fort's Scorpion Clan archers (49), Spectres (37) and
Wraiths (21), Warriors (23), the Orthus (16), plague units (Buboes, Yersinia), Stephanos; and 39
made on a lair's plot by its Explore Lair results (Lizardmen, Champions, Skeletons, goblins). They
trickle; the spawn rules do not.

**The mass check.** Non-animal barbarian units at turn 200: 32.5 a game in the base, 42.0 with
(2, 40, 5), 47.6 with (2, 25, 5): +29% and +46%. Part of it is the muster: 5.8 (7.8) units a
game are waiting in their cities at turn 200 and would have been in the field, where most raiders
die. The rest (about 3.7 a game; 7.4 with 25) is more than longer-lived bands seem to explain: a
lair's gate is checked before a band is made, so a band of four or five can overshoot the
`TILES_PER_SPAWN` density by its size, and a wilderness band of `n` is made when `needed >= n`
rather than in the single units of FFH2. Not retuned.

**The standard AI against bands of 4 and 5** (2, 40, 5): bands of 4 attacked a civilization city
in 20 battles (taken 4, the line cleared 14, held 2) and lost 1 unit for 17 of the defenders';
bands of 5 in 6 (taken 3) for no loss. In the field, bands of 4 and 5 won 35 of 36 attacks. The
civilizations attacked bands of 4 in 33 battles (from a city 11, in the field 22: 18 won, 13 held,
2 repulsed), killing 37 band units for 26 of their own; bands of 5 in 9 (7 won), 17 for 7. Their
cities and stacks answer bands, at a cost; nothing broke outright.

**Why 40 turns** (the lead's choice between the two, 2026-11-29, with bands starting at 2). With 40 a band stays about a fifth of a
civilization's army through the game (military units per civilization: 12 at turn 25, 13 at 50, 15
at 100, 20 at 150, 27 at 200, against bands of 2, 2, 3, 4, 5), and the cities barbarians took or
razed stay level with the base (35 against 37). With 25 the bands are a full squad from turn 110,
but they muster longer and more of the barbarians wait in their cities, and barbarians took or
razed fewer cities (26): bigger bands sooner was less pressure, not more. More pressure is a
matter of how often bands come (the handicaps' `lair_spawn_rate` and
`unowned_tiles_per_barbarian_unit`), which this change left as FFH2 has them.

## Rerunning with other values

The three numbers are data: edit `BARBARIAN_BAND_SIZE`, `BARBARIAN_BAND_TURNS`,
`BARBARIAN_BAND_MAX` in data/json/rules_defines.jsonc. Without a rebuild: copy a build output's
`data/` to a scratch directory, edit the define there, and run the build's `bin/ffh` with
`FFH_DATA_DIR` set to that directory (a wrapper script like the build's own `ffh`; the run cache
keys on the data's content). Then, against the base:

```
B=$(tools/agents/build-rev.sh origin/master --bins ffh)
python3 crates/ffh-cli/scripts/ai_metrics.py --bin $B/ffh --seeds 1-16 --turns 200 \
    --at 25,50,100,150,200 --jobs 3 --out base.json
python3 crates/ffh-cli/scripts/ai_metrics.py --bin <scratch>/ffh --seeds 1-16 --turns 200 \
    --at 25,50,100,150,200 --jobs 3 --out bands.json --compare base.json
```

In the events line, `civ<-barb` counts barbarian cities civilizations took and `barb<-civ`
civilization cities barbarians took. The band counts above came from a throwaway trace (a line per
band made, by source; per battle; per capture; per mustering group and band leaving a city; per
barbarian unit made; per barbarian group at the end of the barbarian turn), not kept.

## Open points

- **Bands of 3 from the start** (2026-12-01; 4 on 2026-11-30) against guard squads of the
  owner's squad places are not measured in games yet (above, "Measured").
- **Mass** (measured with bands of 2): +29% (+46% with 25 turns) non-animal barbarian units at turn 200, part of it the
  muster's waiting units, part the overshoot of bands past the density gates (above).
- **Musters wait long**: a barbarian city's raiders waited 26 turns on average (30 with 25), and
  at turn 200 about 6 (8) units a game were still waiting.
- **Lone barbarians** from other rules (werewolves, the Goblin Fort's archers, spectres and
  wraiths, Explore Lair's results) still come one at a time and play alone unless they meet.
- **Ships** still come one at a time; animals too.
- **Bands do not press on at a city** (docs/ENGAGEMENTS.md, "Pressing on at a city"; merged the
  same day as the bands, after the games above were played): a band attacks a city once a turn, as
  the games above have it. The civilizations do press on, against barbarian cities too.
