# Barbarians: how they arrive and how they play

How the barbarian player gets its units, what a barbarian band is, and how the barbarian AI plays
one. The bands are this game's rule (the owner's decision, 2026-11-29: "have barbs start arriving
in groups tuned to the turn number"; the details decided by the lead). Everything else here is
FFH2's.

## Where barbarian units come from

- **Animals first** (`Game::create_animals`): while the civilizations have fewer than 1.5 cities
  each, or before the first barbarian turn (the handicap's `barbarian_creation_turns_elapsed`,
  scaled by the game speed's `barb_percent`: turn 35 at Noble and Normal speed), the world gets
  animals, not barbarians.
- **Then barbarians, by density** (`Game::create_barbarian_units`, FFH2's rule): each turn, for
  every area, `needed = unowned plots / unowned_tiles_per_barbarian_unit (the handicap's; halved
  under Raging Barbarians) - the barbarians' non-animal units in the area`. When `needed` is above
  0 the area gets units this turn. Water areas get ships one at a time, `needed / 6 + 1` of them,
  each on its own plot, as in FFH2. **Land areas get bands** (below).
- **Lairs and dens** (`plot_do_turn`; docs/MAPGEN.md, "Start dens") still spawn one unit at a
  time, and **barbarian cities** train their own units (FFH2's `BarbCityProduction`). Their units
  count toward an area's `needed`.

## Bands

A band is several barbarian land units spawned together on one plot, as one selection group and
one squad (docs/ENGAGEMENTS.md, "Squads"), its size growing with the turn.
`crates/ffh-core/src/game/barbarian_bands.rs`; tests in `crates/ffh-core/tests/barbarian_bands.rs`.

**Size** (`Game::barbarian_band_size`), from three defines in data/json/rules_defines.jsonc:

| Define | Value | What |
|---|---|---|
| `BARBARIAN_BAND_SIZE` | 2 | a band's size on the first barbarian turn |
| `BARBARIAN_BAND_TURNS` | 40 | turns (Normal speed, scaled by `barb_percent`) for each unit more |
| `BARBARIAN_BAND_MAX` | 5 | the largest band (never more than `ENGAGEMENT_SQUAD_PLACES`) |

`size = BAND_SIZE + (elapsed turns - first barbarian turn) / (BAND_TURNS x barb_percent / 100)`,
clamped to `BAND_SIZE` .. min(`BAND_MAX`, squad places). At Noble and Normal speed: 2 from turn
35, 3 from 75, 4 from 115, 5 from 155. A later handicap starts later (Settler: turn 50, so 3 from
90); a slower speed stretches both (Marathon: 2 from turn 140, 3 from 300).

**How many** (`barbarian_units_this_turn`): the density rule is unchanged, so there are as many
barbarians as before. When a land area's `needed` is above 0, this turn's units are
`max(needed / 6 + 1, size)`, never more than `needed`, in bands of `size`; the last band takes
what is left. An area that needs fewer than a band gets a smaller band (a band of one is a single
unit, as before).

**What a band is made of** (`Game::create_barbarian_band`, `barbarian_band_rows`): a band of `n`
has `(n - 1) / 2` back units when `n >= 3` (3 -> 1, 4 -> 1, 5 -> 2) and the rest front units. One
front type and one back type are drawn per band with FFH2's draw (over the unit classes in order,
each valid type draws `1 + rand(1000)` "Barb Unit Selection", +200 with `UNITAI_ATTACK`; valid:
the barbarians can train it, it attacks and is not defensive only, not a world unit, of the land
domain, its bonuses' trade techs known): the front among the valid types whose first rank
preference (`engage_row_order`) is the front row, the back among the others. With no valid back
type the band is all front units; with no valid front type, all back units.

**The draws, in order** (determinism): the band's plot (`map_sync_rand_plot`: not visible to a
civilization, next to land, passable, at least `MIN_BARBARIAN_STARTING_DISTANCE` from units, as a
single unit's plot is found), then the front type, then the back type (drawn only when the band
has back units or no front type was found).

**One group, one squad.** The units are made with unit AI `UNITAI_ATTACK`, front units first, and
joined into the first one's group, which a front unit heads (the group's own order would put a
unit that withdraws or does collateral damage first). The barbarians' squads are then synced: a
band stands as one loose squad (the barbarians have no armies), its front units in the front row.
The area's unit counts are kept by unit creation as for any unit. Nothing new is saved: a band is
units in a group.

**What the player sees.** A band shows as any stack does: one force tag on the map and its units
in the plot tooltip (`Warrior ×3`, `Archer`, `Force: 120.`, the threat line). Nothing new was
designed. Screenshots (`node tools/barbarian-bands-shots.mjs --bin <built>/ffh-play`, staged by
`ffh-play stage barbarian-band`: a band of four, made by the rules' band code two plots from the
human's capital on turn 4 of a duel): docs/shots/barbarian-bands/band-map.png and
band-tooltip.png.

## How the barbarian AI plays a band

`crates/ffh-ai/src/units.rs` (`barbarian`, `is_band`, `band_wins`, `band_hunt_target`,
`merge_bands`). A band is a barbarian group with two or more land fighters (not animals: they
never group).

- **It decides as a squad.** Before bands, a barbarian's attack on an adjacent plot was decided
  on its head's duel odds against the plot's best defender (`get_combat_odds`, at 50%), and its
  hunt target on the head's power against the strongest single unit there. Both read one unit;
  the battle is one squad against one squad. A band now decides on the rules' battle forecast
  (`forecast::forecast`, 20 battles, the engagement played on a private RNG): it attacks when the
  plot falls or the defending line is wiped out with at least 50% (the barbarians' aggression
  kept), and hunts the first of its best three targets (nearest first, as before) that it beats at
  50% on its next turn. An attack whose power is under a quarter of the defenders' is declined
  without a forecast. Lone barbarians decide as before.
- **It stays together.** Nothing in the barbarian player's play splits a group: barbarians never
  reach the stack merging and splitting of the civilizations' armies (`military::army` hands a
  barbarian group to `units::barbarian` first), the casters' stack-leaving and the wounded's heal
  split are not run for them, and barbarian garrisons are a different role (`UNITAI_CITY_DEFENSE`).
  The rules can move a band's units one at a time (a bump out of land a unit may not stand on, a
  withdrawal, a push-back with no plot for the whole group); see "Measured".
- **Bands that meet merge, within a squad.** Two bands on one plot become one when their units
  fit in a squad's places (a large unit counting two); bands too big to share a squad stay apart.
  Lone barbarians (a lair's spawn, a raider a barbarian city trains) neither join a band nor
  gather into one (see "Measured": gathering them took a third more cities, and is not this rule).
- **The standard AI's answer** is unchanged and reads a band as a stack: production's barbarian
  term (`local_threat`) sums the visible threat's power within 3 plots, so a band counts as its
  units; the field stacks' hunt (`military::hunt`) and attacks decide on the forecast of the
  squads, and the hunt's rough filter counts the target's units.

## Measured

16 games, 200 turns, 6 civilizations, standard Fractal map, Noble, Normal speed
(`ai_metrics.py --seeds 1-16 --turns 200 --at 25,50,100,150,200`): master at 5a47177f against
the bands. The games are identical until the first barbarian spawn (about turn 57: the 1.5
cities a civilization the rule waits for), so turns 25 and 50 are the same game. Reported, not
tuned on.

| Measure | Base | Bands |
|---|---|---|
| barbarian units (animals included), turn 25 / 50 / 100 / 150 / 200 | 23 / 25 / 34 / 37 / 39 | 23 / 25 / 37 / 38 / 41 |
| barbarian cities, turn 100 / 200 (mean a game) | 1.0 / 3.6 | 1.6 / 2.8 |
| cities per civilization, turn 100 / 200 | 2.7 / 5.5 | 2.7 / 5.4 |
| military units per civilization, turn 100 / 200 | 15.2 / 26.7 | 15.3 / 25.8 |
| technologies per civilization, turn 200 | 15.7 | 15.7 |
| cities taken civ<-civ / civ<-barb / barb<-civ | 61 / 42 / 33 | 81 / 40 / 25 |
| cities destroyed / wars / eliminated | 65 / 85 / 6 | 71 / 72 / 7 |
| milliseconds a turn (the runs' own timing; base partly replayed from the run cache) | 24.8 | 27.9 |

Timing: `ffh bench` alone on the machine, seed 1, 200 turns, two rounds: base 24.9 and 24.5 ms a
turn, bands 31.1 and 26.8. The games differ from turn 57 on, so this does not isolate the bands'
forecasts; a band plays at most 3 hunt forecasts and one per adjacent enemy plot a turn, 20
battles each, and few bands of two or more live at once (below), so most of the difference is
the different game. Not measured further.

**The bands themselves** (a throwaway trace over the same 16 games):

| | |
|---|---|
| bands created | 211: 154 of one unit, 55 of two, 2 of three, none of four or five |
| by turn: 50-74 / 75-99 / 100-124 / 125-149 / 150-174 / 175-199 | 60 / 48 / 38 / 36 / 19 / 10 |
| of two or more, by turn (same buckets) | 33 / 11 / 7 / 5 / 1 / 0 |
| bands that ever attacked a city | 8 (of one unit 4, of two 3, of three 1); 1 city taken, by a band of two |
| cities the barbarians took in these games | 35 by conquest, 1 of them by a band |
| bands destroyed | 205: by a field stack 124, by a garrison attacking out of its city 77, attacking a city 3, attacking in the field 1 |
| the civilizations' attacks on band units | 262 band units killed for 15 attackers lost |
| bands of two or more found in two groups at the end of a barbarian turn | 4 of 57 |

**Read: the bands are mostly not bands.** The density rule keeps an area's barbarians at its
quota, and the units of lairs, dens and barbarian cities count toward it: once an area is at its
quota, each spawn replaces the one or two units killed since, so `needed` is 1 or 2 nearly every
time and the band is that small. Bands of two come in the first 25 turns of barbarians (the first
spawn turns, when the quota is empty and the size is 2); later the size is 3 to 5 but `needed` is
not. Barbarians take as many cities as before (40 against 42), almost none of them with a band:
lone raiders from lairs and barbarian cities take them.

**Variants measured on the way** (same games; not kept):
- *Spawn only when a full band is needed* (`needed >= size`, or an area too small for one):
  211 bands -> 115, of them 51 of two, 8 of three, 1 of four, 1 of five; still mostly ones and
  twos, for the same reason. (Measured together with the next variant: its city counts are not
  the rule's.)
- *Lone barbarians gather into bands too* (any barbarian raiders meeting on a plot merge within a
  squad, in cities as well): the raiders a barbarian city trains leave it in squads of up to five;
  the barbarians took 56 civilization cities (42 base), with 12 attacks of five on cities. With
  the gathering only outside cities: 54. A squad of barbarians is what takes cities; the spawn
  rule as written rarely makes one.
- *The splits*: the 4 bands found in two groups were split by the rules, not by the barbarian
  AI: the rules move units one at a time when they bump a unit off land it may not stand on
  (`unit_jump_to_nearest_valid_plot`, each into a group of its own), when a unit withdraws from a
  battle, and when a pushed-back group has no plot for all of it. A band split that way stays
  split (lone barbarians do not gather).

## Rerunning with other values

The three numbers are data: edit `BARBARIAN_BAND_SIZE`, `BARBARIAN_BAND_TURNS`,
`BARBARIAN_BAND_MAX` in data/json/rules_defines.jsonc (no code change), build
(`W=$(tools/agents/build-tree.sh --bins ffh)`) and run the same games against the base:

```
python3 crates/ffh-cli/scripts/ai_metrics.py --bin $W/ffh --seeds 1-16 --turns 200 \
    --at 25,50,100,150,200 --jobs 3 --out bands.json --compare base.json
```

The base's games are in the run cache (`B=$(tools/agents/build-rev.sh <base> --bins ffh)`, the
same command with `--out base.json`). The band counts above came from a throwaway trace (a line
per band created, per battle, per capture and per barbarian group at the end of the barbarian
turn), not kept.

## Open points

- **The density rule leaves bands small** ("Measured"). If bands are to be squads, the spawn rule
  must make them: for example spawn only when a full band is needed, count lair and city units
  apart from the spawn quota, or spawn bands beyond the quota on a timer. Each changes how many
  barbarians there are; the lead's call.
- **Gathering lone raiders into squads** took a third more cities than anything the bands did. If
  the barbarians are to be a squad-sized threat, that is the lever that works today.
- **Rules splits** (bump, withdrawal, push-back without room) put a band's units in groups of one;
  the AI does not put them back together.
- **Ships** still come one at a time, and lairs, dens and barbarian cities still give single
  units.
- **Cost**: not isolated (the games diverge); a profile of the barbarian turn would settle it.
