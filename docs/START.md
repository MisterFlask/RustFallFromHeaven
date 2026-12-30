# The start: what every player begins with

This game's own rule, not FFH2's (the owner's idea, the details decided by the lead, 2026-11-29;
changed 2026-11-30 and 2026-12-01): every player that starts the game at turn 0 starts with **one
squad of three tier-1 units** (2 Militia + 1 civilization-flavored unit), the field squad, beside
its Settler, so that formation battles (docs/ENGAGEMENTS.md) are part of the game from the first
turns without saturating the early marginal value of training Warriors. The Militia (`UNIT_MILITIA`,
attack and defense 20 against a Warrior's 30, untrainable in cities, upgrades to Warrior) holds
the front row; the backliner is a Slinger, Mystic, Mender, or Scout (docs/EARLY_UNITS.md,
"Tier-1 roots").

**2026-12-01: 3-unit Militia starting squads and Palace Guards** (the owner's decision). Squad
sizes now start at 3 (`ENGAGEMENT_SQUAD_PLACES_BASE`) and unlock to 4 at Warfare and 5 at Military
Strategy (docs/ENGAGEMENTS.md). Starting field squads dropped from 5 Warriors-led units to 3
Militia-led units (`INITIAL_BASE_FREE_UNITS` 9 -> 7), and capitals get Palace Guards (rank 3,
35/35) while non-capital cities start with Town Guards (rank 1, 20/20; docs/SIEGES.md).

**2026-11-30: the home squad is removed** (the lead's default, accepted in advance by the owner,
who may overrule it). Until then a player started with two squads, a home squad of five
city-defense units that garrisoned the capital and the field squad. Every city now has a guard
squad from its founding (docs/SIEGES.md), so the capital's guards take the home squad's place.

## What a player starts with

- **The civilization's free units** (`free_unit_classes`, FFH2's `<FreeUnitClasses>`), less the
  Warriors: the Settler, the Scout (two for the Ljosalfar, none for the Khazad), the Malakim's
  Lightbringer, the Doviello's Lucian. FFH2's free Warrior (the Khazad's two) stands in the squad
  now.
- **The field squad** (`start_squads` in data/json/civilizations.jsonc: a list of squads, one a
  civilization now): a list of unit classes filling the base squad size
  (`ENGAGEMENT_SQUAD_PLACES_BASE`, 3; the Doviello 2 Militia, their squads hold one fewer). A class is the civilization's own unit (`civ_unit`: the
  Clan of Embers' Goblin, the Malakim's Lightbringer); a class the civilization lacks is skipped.
- **The Arcane trait's Adept** (since 2026-12-28; `starting_unit_class` in data/json/traits.jsonc,
  `player_init_trait_units`): one, on the starting plot, in a group of its own, never multiplied. It
  chooses its first sphere once the capital's Palace gives mana.
- **The handicap's units** as before: the starting defense, worker and explore units of the
  handicap and, for an AI, its AI extras (`ai_starting_defense_units` and the like). The Deity AI
  multiplier (`ai_starting_unit_multiplier`) multiplies the civilization's free units, not the
  squad, nor a world unit (Lucian).

- **A map with strongholds.** The barbarian strongholds that hold the Wonders are founded and
  staffed after the players' units, at least 8 plots from every starting plot (docs/MAPGEN.md,
  "Strongholds").

**The settings a game opens with.** The new-game screen offers six opponents on the Marches,
Standard size, temperate, low sea, with a new random seed each time (the owner's choice,
2026-12-05), at Quick speed (the default since 2026-12-04). Tests, bots, and omitted setup fields
start from `NewGame::new` instead. The measurements below were taken before those changes.

## The first turns

Since 2026-12-17 (`2d284fcf`, "Turn-0 building fork, worker pacing, den gold, and 4 root-tech
wonders"):

- **Three buildings need no technology**: the Monument (50 hammers; it was 60, at Ancient Chants),
  the Herbalist (55, +1 health; it was 90, at Agriculture), and the Palisade (40; it also gives
  +15% military production). The Elder Council (60, +2 research) comes at Ancient Chants (it was
  Mysticism), and the Granary costs 75 (it was 120).
- **Cheaper early technologies**: Agriculture, Ancient Chants, and Exploration 50 (80), Crafting 70
  (120), Masonry 110 (140), Calendar 120 (160), Animal Husbandry 130 (180), Mining 140 (200).
- **The Road needs no technology and the Camp comes at Exploration** (docs/WORKS.md).
- **A World Wonder at each root technology**, each with +1 Great Person point a turn:

| Wonder | Technology | Cost | Effect | Great Person | +50% production with each of |
|---|---|---|---|---|---|
| Standing Stones | Ancient Chants | 240 | a free Monument in every city, +4 culture | Prophet | Marble, Ivory |
| Patrian Kiln | Crafting | 240 | +2 production, +50% worker speed, +2 culture | Engineer | Gold, Wine |
| First Hearth | Agriculture | 240 | +2 food, +2 culture; +1 health and +1 population in every city | Merchant | Wheat, Cow |
| Wayfarer's Cairn | Exploration | 240 | units trained here get Mobility I and Sentry, recon units +3 XP; +2 culture | Merchant | Deer, Fur |

  **Dear, with resources that say whose they are** (2026-12-28, the owner's idea): they cost 150-160
  at +100% with each resource. Now 240 at +50% each, so with one resource a wonder costs about what
  it did with none, and with both 120. The Heron Throne (Fishing, 375; Marble, Fish) follows the
  same rule. The production list and the tech inspector show each resource as a chip: lit when
  connected, dashed when in the borders and not connected, dim otherwise (`view/speeds.rs`,
  `assets/app/speeds.js`).

- **Clearing a start den pays 75 gold** (it was 40; docs/MAPGEN.md, "Start dens").

Costs are at Normal speed. None of this has been measured in games.

## The kits

| Civilization | Field squad | Why |
|---|---|---|
| Default (Luchuirp, Kuriotates, Sidar, Lanun, Balseraphs, Calabim, Illians, Ljosalfar, Grigori, Khazad) | 2 Militia, Slinger | the standard kit |
| Doviello | 2 Militia | squads that hold one fewer (docs/PORTING.md) |
| Bannor, Elohim, Malakim | 2 Militia, Mender (Lightbringer for Malakim) | disciples and healers |
| Amurites, Sheaim | 2 Militia, Mystic | mages |
| Hippus, Clan of Embers, Svartalfar | 2 Militia, Scout (Goblin for Clan of Embers) | riders, raiders, and recon |

The home squads removed on 2026-11-30 were 3 Warriors with a Slinger and a Novice (the Elohim: 2
Novices; the Ljosalfar and the Grigori: 2 Slingers), created with `UNITAI_CITY_DEFENSE` as the
first army and released into the capital's garrison.

**None:** the Mercurians and the Infernals (they enter later, with units of their own), the
barbarians, `CIVILIZATION_RANDOM` (a pick, resolved to a civilization before the start), and the
civilizations the cards found (data/json/cards/*.jsonc): none of them is playable, so none can be
a starting civilization.

## The first soldiers

Each of the first 6 soldiers a player trains in a game costs 5 hammers less at Normal speed
(2026-12-30, the owner's decision; `FIRST_SOLDIERS`, `FIRST_SOLDIER_DISCOUNT`), before the game speed
and the other percentages: a Warrior 15 instead of 20 (Quick: 10 instead of 13). With squads the first
one or two soldiers add little, so the way to a full squad is shorter.

- A soldier is an army unit, as for upkeep (docs/MUSTER.md): Scouts count, Workers and heroes do not.
- The count is of soldiers trained (`Player::soldiers_trained`), not of soldiers alive: losing an army
  does not bring the price back, and keeping a small army does not keep it. The starting squad and
  other free units use none of it.
- A flat amount rather than a percentage, so that there is no gain in saving it for costly units.
- The city's build list shows it on each soldier: `First soldiers: −3 (6 left)`.
- AI players have it too; barbarians do not. A save from before format 119 has none left.

**The AI's capital keeps a soldier in the opening** (`production::capital_soldier_due`): a guards-only
capital falls to a starting squad with 3 more Warriors 95% of the time, which now takes 30 hammers at
Quick. In turns 5 to 59 an AI's capital trains one soldier after its first Worker if it has none, and
keeps it: an exception to the rule that a city whose guards meet its quota keeps none.

## Creation

`player_init_free_units` (crates/ffh-core/src/player/start.rs), after the civilization's free
units, calls `player_init_start_squads`: the field squad's units are created on the player's
**starting plot**, for a human as for an AI (no scatter, no random draw), formed into one army
(`army_form` without its sync), then the armies are synced and the army's squads auto-sorted
(`squad_auto_sort_body`), so it stands as one Auto squad with its two Militia in the front row. The
field squad is named the **1st Group** and is the player's first group; the other starting units get
their one-unit groups at that sync, after it. In the code every such group is an `Army`; the player
reads "Group" for a land group and "Army" only once it is formed into one under Military State
(docs/MUSTER.md), when a default name changes with it.

- **Unit AI**: the field squad's units are created with `UNITAI_ATTACK`, for every player (the AI
  reads it; for a human it matters only under automation).
- **The capital's defence** is its guard squad: the first city is founded with a Palace and starts
  with Palace Guards matching the owner's squad size (3 at start; docs/SIEGES.md).
- **Only at game setup**: `init_free_units` runs once, for the players alive with no units and no
  cities. Players that enter later (the Infernals, the Mercurians, a vassal split off, a card's new
  civilization, `add_player`) create their own units elsewhere and get no squads.
- **Saved state**: none new (armies, squads and unit AI types are saved already).
- `regenerate_map` syncs every player's armies and squads after killing the units, so no army is
  left without units. The army sync and `army_form` first drop the armies whose units were all
  killed since the last sync, before a new army takes the first free name (so after the starting
  units are killed, as many tests do, a new one is the "1st Group" again). The groups the squads'
  units were created in, left empty by the forming, are removed.
- What runs after `init_free_units` in `set_initial_items` and `game_init` (the AI's found-value
  hook, `init_events`, `ev_game_start`) reads units and plots only; nothing there reads armies or
  squads, and the stress batch and the test suite found no problem with them existing before
  turn 0.

## What the player sees

On turn 0 the Settler and the 1st Group stand on the starting plot (the Scout and the other free
units where they were placed before: a human's around the plot, an AI's on it). The unit panel
lists the four units of the plot; Squads… shows the group as one squad of three (3/3), its two
Militia in the front row; the Military screen lists the 1st Group and the Scout's one-unit group. When
the Settler founds the capital, its three Palace Guards stand in it.
The capital's guard squad shows as any city's does (docs/SIEGES.md, "What the player sees of a
guard squad"). No text or tutorial named the starting Warrior.

**Supply before the first city.** Until supply lines were removed (2026-11-29, docs/SUPPLY.md) a
player with no city had no supply rule, so the starting armies needed no line however long the
Settler walked. There is no supply rule now, before the first city or after.

## Upkeep

`INITIAL_BASE_FREE_UNITS` is 7 (FFH2: 4; 14 while there were two squads, 9 while the field squad
had five units): the three units of the field squad are free, so no handicap starts in deficit (a
Deity player, 1 free unit from its handicap, would otherwise pay gold a turn from turn 1). A city's
guards cost no upkeep at all (docs/SIEGES.md). The define is read only by `player_init`
(`base_free_units`).

## The AI

Ad hoc, not gated on results (docs/AI.md, "How AI changes are checked"). The intent: the capital
is held by its Palace Guards; the field squad hunts (the start den, animals), escorts the first
settlers and garrisons the new cities.

- **No home squad.** Until 2026-11-30 the home squad, an army of city-defense units, was released
  into the capital's garrison the turn after the city was founded, and `units::capital_keep` kept
  five garrison units in the first capital. Both are gone with the home squad; the generic release
  of an army whose units are all city-defense units into the garrison of its own city
  (`armies::turn`) stays.
- **The field squad is one army-role stack** (its head an attack unit): `military::merge_here`
  merges only attack-AI units, so not the garrison. It hunts with the standard `hunt` (animals, barbarians, lairs near its
  cities); the settlers take an escort from it when it stands in the city they leave
  (`escort_on_plot`), and the escort becomes the new city's garrison, as with any field unit.
  When it is away, the city trains an escort as before (`expansion::prepare_escorts`).
- **The capital's guards are its garrison.** The garrison quota counts a city's guards
  (`production::garrison`, docs/SIEGES.md, "AI"), so the capital trains no garrison unit while its
  Palace Guards meet the quota, and `military::army`'s step for a city without a garrison
  (`JobKind::GarrisonFill`: a fighter turned into its garrison) does not take a unit of the field
  squad.

## Measured (100 turns, seeds 1-6, 6 civilizations, small map)

These tables and the two sections after them were measured with the rule of 2026-11-29 (two
squads, the home squad in the capital, no guards); the numbers are kept as a record. The rule of
2026-11-30 (one squad, the Town Guards) was measured in the guards' guardrail (docs/SIEGES.md,
"Measured": 16 games, 200 turns): no civilization of the 96 was dead at turn 25 or 50, as on
master; cities, population and techs at turns 25 and 50 are master's within a tenth; the mobile
fighters a civilization has at turn 25 are 6.9 (master, with the home squad: 12.0).

`ffh stats --civs 6 --turns 100 --at 10,25,50,100`, the base being the fork point (the measuring
fields only). "Starting fighters" are the units created on turn 0 that fight (the squads, the
Scout and the handicap's extras): the home squad's five are among those in the capital.
"Military units gone" counts units killed, disbanded or upgraded. Reported, not tuned on.

| Measure | Base | New |
|---|---|---|
| capital garrison, t10 (mean per civ) | 1.36 | 5.56 |
| capital garrison, t25 | 1.47 | 5.56 |
| capital garrison, t50 | 2.28 | 5.56 |
| capital garrison, t100 | 3.32 | 6.03 |
| starting fighters capital / other city / field, t10 (mean) | 1.1 / 0.0 / 0.9 | 7.1 / 0.0 / 3.8 |
| starting fighters, t25 | 1.1 / 0.0 / 0.9 | 7.2 / 0.0 / 3.6 |
| starting fighters, t50 | 1.1 / 0.0 / 0.8 | 7.9 / 0.0 / 2.8 |
| starting fighters, t100 | 0.7 / 0.3 / 0.5 | 5.2 / 2.2 / 2.0 |
| cities per civ, t50 | 1.00 | 1.06 |
| cities per civ, t100 | 2.73 | 2.57 |
| cities lost to barbarians by t100 (total, 36 civs) | 1 | 1 |
| cities lost to civilizations by t100 (total) | 3 | 3 |
| eliminated by t100 | 0 | 0 |
| military units gone by t25 (total) | 9 | 6 |
| gold, t25 (mean) | 49 | 79 |
| research slider, t25 (mean %) | 100 | 100 |
| unit upkeep, t25 (mean gold a turn) | 0.00 | 0.03 |
| military units, t50 (mean) | 5.5 | 13.6 |
| military units, t100 (mean) | 9.2 | 16.1 |
| techs, t100 (mean) | 7.4 | 7.2 |

Read: the capitals hold their five through turn 100; about two of the field squad's units stand
idle in the capital most of the time (no target in reach) and two to three are in the field; by
turn 100 two have gone to garrison new cities. Expansion is about where it was (the first second
city still comes after turn 50 on this map).

## The whole package (16 games, 200 turns)

`ai_metrics.py --seeds 1-16 --turns 200`, six civilizations, standard map: master before the
starting squads, the tier-1 units and the start dens (97c0d1b5) against the three together, with
the AI's readiness below. Reported; the readiness is the one thing changed on it.

| Measure | Before | With the package |
|---|---|---|
| military units per civilization, turn 25 / 100 / 200 | 4.2 / 9.3 / 20.6 | 12.2 / 15.2 / 27.2 |
| cities per civilization, turn 100 / 200 | 2.7 / 5.4 | 2.8 / 5.6 |
| technologies per civilization, turn 200 | 14.6 | 15.8 |
| civilization cities taken by barbarians | 40 | 19 |
| barbarian cities taken by civilizations | 48 | 34 |
| cities civilizations took from each other | 51 | 78 |
| wars declared / peace made | 55 / 33 | 90 / 73 |
| wars in progress at turn 100 / 150 / 200 (all games) | 2 / 4 / 22 | 7 / 13 / 17 |
| players eliminated (of them starting civilizations, of 96) | 0 (0) | 10 (4) |
| players in the games by turn 200 (vassals formed) | 115 | 130 |
| milliseconds a turn | 29.9 | 35.0 |

Read: the world is more warlike and wars come earlier (none before turn 50 either way: the AI's
war gate); barbarians take half the cities they took. More vassal players exist, and each joins
its master's wars, so the count of wars overstates the change; the cities taken do not.

**The AI's war readiness** (`diplomacy::army_needed_for_war`). The field squad's five are attack
units and `army_size` counts them, so the need of FFH2's days (4 + half the cities of each side,
at most 14) was met almost from the start: on the same games the AI declared 100 wars for 62
cities taken, 0.62 a war against 0.93 before. The need counts a squad more (4 + 5 + half the
cities of each side, still at most 14): 90 wars for 78 cities, 0.87 a war. Since the 3-unit squads
(2026-12-01) the squad counted is the player's squad size (`player_squad_places`, 3 to 5).

**An all-in rush from the start** (docs/PROBES.md: the Rush probe with its two-city gate lowered
to one in a scratch build, slot 0, 8 seeds each as the Hippus and the Ljosalfar, against the
standard AI in the same seat). It first declares at turn 74 and 80 (standard: 153 and 112), takes
1.1 and 1.5 cities, eliminates a player in about half its games, and at turn 200 has 2.0 and 2.5
cities against 7.0 and about half the share: against the standard AI, which keeps its five in the
capital, the rush does not pay. A human rushing is not measured.

## Open points for the owner

- **A human's rush.** Measured in the lab before 2026-11-30: a city held by a full squad was never
  taken in a turn by two squads; held by 2 or 3 units it fell 97-100% of the time. Every city now
  has a full guard squad (its owner's squad size, 3 to 5) from its founding; the lab's lines of
  five Town Guards against a starting field squad (docs/SIEGES.md, "Measured": taken in 74%) are
  the nearest measurement. Nothing here
  measures a human taking an AI's city.
- **Barbarians arrive in bands** since 2026-11-29 (docs/BARBARIANS.md): several units on one
  plot, one group and one squad, 3 at first (`BARBARIAN_BAND_SIZE`; 2 until 2026-11-30, then 4
  until 2026-12-01), one more every 40 turns of barbarian activity (Normal speed), at most 5, from
  all three sources: the wilderness spawns whole bands, a lair of non-animals spawns a band
  at its chance divided by the band's size, and a barbarian city's raiders muster in the city
  until they are a band. Animal dens and ships still give single units.
- **The defender's squad pick** (docs/ENGAGEMENTS.md, "Squads") compares losses in sum, so a
  stack with a lone straggler squad fields the straggler, loses, and the whole stack is pushed
  off the plot. Since 2026-12-30 auto-sort leaves one when the
  units are one more than fill the squads (docs/ENGAGEMENTS.md, "Squads", has the trade).

## Tests

`crates/ffh-data/tests/start_squads.rs` (the kits, who has none, no Warrior left among the free
units, the upkeep define), `crates/ffh-core/tests/start_squads.rs` (the army on the starting plot
for a human and an AI seat, its unit AI, one Auto squad with its two Militia in front, a save, a player
added later gets none, a killed army's name is free again). The AI's test of the home squad
(`the_capital_keeps_its_home_squad`) went with it.
Their names since 2026-11-30: in ffh-data `every_playable_civilization_has_one_squad_it_can_field`,
`the_kits`, `who_has_none`, `the_upkeep_allowance_covers_the_squad` (`INITIAL_BASE_FREE_UNITS` 7);
in ffh-core `every_start_has_one_squad_on_its_plot`,
`one_army_and_the_capital_founded_with_its_guards`, `a_save_keeps_the_squads`,
`a_player_entering_later_gets_none`, `killed_starting_units_leave_no_army_names_taken`.
