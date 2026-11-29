# The start: what every player begins with

This game's own rule, not FFH2's (the owner's idea, the details decided by the lead, 2026-11-29):
every player that starts the game at turn 0 starts with **two squads of five tier-1 units** beside
its Settler, so that formation battles (docs/ENGAGEMENTS.md) are part of the game from the first
turns and early squads are not all Warriors. The tier-1 units are docs/EARLY_UNITS.md's "Tier-1
roots" (the Slinger, the Apprentice, the Novice) with the Warrior and the Scout.

## What a player starts with

- **The civilization's free units** (`free_unit_classes`, FFH2's `<FreeUnitClasses>`), less the
  Warriors: the Settler, the Scout (two for the Ljosalfar, none for the Khazad), the Malakim's
  Lightbringer, the Doviello's Lucian. FFH2's free Warrior (the Khazad's two) stands in the squads
  now.
- **Two squads** (`start_squads` in data/json/civilizations.jsonc): each a list of unit classes of
  up to `ENGAGEMENT_SQUAD_PLACES` (5) places, a large unit counting two (no kit has one). A class
  is the civilization's own unit (`civ_unit`: the Doviello's Beastman, the Calabim's Bloodpet, the
  Clan of Embers' Goblin, the Malakim's Lightbringer); a class the civilization lacks is skipped.
- **The handicap's units** as before: the starting defense, worker and explore units of the
  handicap and, for an AI, its AI extras (`ai_starting_defense_units` and the like). The Deity AI
  multiplier (`ai_starting_unit_multiplier`) multiplies the civilization's free units, not the
  squads.

## The kits

The first squad is the **home squad**, the second the **field squad**.

| Civilization | Home squad | Field squad | Why |
|---|---|---|---|
| Default (Luchuirp, Kuriotates, Sidar, Lanun, Balseraphs, Calabim, Illians, Malakim) | 3 Warriors, Slinger, Novice | 3 Warriors, Slinger, Apprentice | the standard kit: a healer at home, a caster in the field (the Malakim's Novice is the Lightbringer) |
| Bannor | 3 Warriors, Slinger, Novice | 3 Warriors, Slinger, Novice | priests, not mages |
| Elohim | 3 Warriors, 2 Novices | 3 Warriors, Slinger, Apprentice | healers |
| Ljosalfar | 3 Warriors, 2 Slingers | 3 Warriors, Slinger, Apprentice | archers |
| Khazad | 3 Warriors, Slinger, Novice | 4 Warriors, Slinger | no mages; seven Warriors |
| Grigori | 3 Warriors, 2 Slingers | 3 Warriors, Slinger, Apprentice | agnostic: no Novice |
| Hippus | 3 Warriors, Slinger, Novice | 3 Warriors, 2 Scouts | riders: the Scouts become Horsemen |
| Amurites, Sheaim | 3 Warriors, Slinger, Novice | 3 Warriors, 2 Apprentices | mages |
| Doviello | 3 Warriors, Slinger, Novice | 4 Warriors, Slinger | beastmen in numbers |
| Clan of Embers | 3 Warriors, Slinger, Novice | 4 Warriors, Scout | a horde and a goblin |
| Svartalfar | 3 Warriors, Slinger, Novice | 3 Warriors, Scout, Apprentice | recon and illusion |

**None:** the Mercurians and the Infernals (they enter later, with units of their own), the
barbarians, `CIVILIZATION_RANDOM` (a pick, resolved to a civilization before the start), and the
civilizations the cards found (data/json/cards/*.jsonc): none of them is playable, so none can be
a starting civilization.

## Creation

`player_init_free_units` (crates/ffh-core/src/player/start.rs), after the civilization's free
units, calls `player_init_start_squads`: for each squad its units are created on the player's
**starting plot**, for a human as for an AI (no scatter, no random draw), formed into one army
(`army_form` without its sync), and once both are formed the armies are synced and each army's
squads auto-sorted (`squad_auto_sort_body`), so each army stands as one Auto squad with its
Warriors in the front row. The two squads are the **1st Army** and the **2nd Army** (the other
starting units get their one-unit armies at that sync, after them).

- **Unit AI**: the home squad's units are created with `UNITAI_CITY_DEFENSE`, the field squad's
  with `UNITAI_ATTACK`, for every player (the AI reads them; for a human they matter only under
  automation).
- **Only at game setup**: `init_free_units` runs once, for the players alive with no units and no
  cities. Players that enter later (the Infernals, the Mercurians, a vassal split off, a card's new
  civilization, `add_player`) create their own units elsewhere and get no squads.
- **Saved state**: none new (armies, squads and unit AI types are saved already).
- `regenerate_map` syncs every player's armies and squads after killing the units, so no army is
  left without units. The army sync and `army_form` first drop the armies whose units were all
  killed since the last sync, before a new army takes the first free name (so after the starting
  units are killed, as many tests do, a new army is the "1st Army" again). The groups the squads'
  units were created in, left empty by the forming, are removed.
- What runs after `init_free_units` in `set_initial_items` and `game_init` (the AI's found-value
  hook, `init_events`, `ev_game_start`) reads units and plots only; nothing there reads armies or
  squads, and the stress batch and the test suite found no problem with them existing before
  turn 0.

## What the player sees

On turn 0 the Settler and both armies stand on the starting plot (the Scout and the other free
units where they were placed before: a human's around the plot, an AI's on it). The unit panel
lists the eleven units of the plot; Squads… shows each army as one squad of five, its three
Warriors in the front row; the Armies screen lists the 1st Army, the 2nd Army and the Scout's
one-unit army. Screenshots (`node tools/start-squads-shots.mjs --bin <built>/ffh-play`, a new
small game, seed 3, HD-2D): docs/shots/start-squads/start-plot.png, unit-panel.png, squads.png,
armies.png. No text or tutorial named the starting Warrior.

**Supply before the first city.** A player with no city has no supply rule at all
(docs/SUPPLY.md, section 2; `Game::player_has_supply_home`): the starting armies need no line
however long the Settler walks, heal as supplied armies and never starve, and no line is drawn
for them. The Armies screen and the unit panel say `Supplied: no city founded, no supply line
needed.` for every army (the recon text gives way to it), a move's tooltip `Supplied (no city
founded)`. From the turn the first city stands the rule applies as to any army, counted from 0.

## Upkeep

`INITIAL_BASE_FREE_UNITS` is 14 (FFH2: 4): the ten units of the squads are free, so no handicap
starts in deficit (a Deity player, 1 free unit from its handicap, would otherwise pay about 7 gold
a turn from turn 1). The define is read only by `player_init` (`base_free_units`).

## The AI

Ad hoc, not gated on results (CLAUDE.md, "How AI changes are checked"). The intent: the home squad
stays in the capital as its garrison; the field squad hunts (the start den, animals), escorts the
first settlers and garrisons the new cities; nothing marches all ten off.

- **The home squad garrisons the capital.** It is an army of city-defense units, so it plays as a
  garrison group (`units::role_of`: its head is a city-defense unit) and holds the city; on the
  turn after the city is founded `armies::turn` releases it into the city's garrison (an army in
  an own city whose units are all city-defense units). Where the first settler founds a step away
  from the starting plot, the home squad walks in as a garrison group and is released the turn
  after it arrives.
- **The capital keeps a full squad while it has one** (`units::capital_keep`): garrison units do
  not leave the first capital (the capital, founded by the player within 3 plots of its starting
  plot) while it holds five or fewer, and the settlers' escort pick (`expansion::escort_on_plot`)
  takes none of those five. Placement only: production's own quota (`production::needed`) is
  unchanged, so the AI does not train up to five, it only keeps what it was given. A capital that
  moved (a new Palace) or a new capital after the first fell has the ordinary quota.
- **The field squad is one army-role stack** (its head an attack unit): `military::merge_here`
  merges only attack-AI units, so not the garrison; `production::choose` and `military::army`
  step 2 turn a fighter into the garrison only in a city without one, and the home squad already
  garrisons the capital. It hunts with the standard `hunt` (animals, barbarians, lairs near its
  cities); the settlers take an escort from it when it stands in the city they leave
  (`escort_on_plot`), and the escort becomes the new city's garrison, as with any field unit.
  When it is away, the city trains an escort as before (`expansion::prepare_escorts`).

## Measured (100 turns, seeds 1-6, 6 civilizations, small map)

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
cities of each side, still at most 14): 90 wars for 78 cities, 0.87 a war.

**An all-in rush from the start** (docs/PROBES.md: the Rush probe with its two-city gate lowered
to one in a scratch build, slot 0, 8 seeds each as the Hippus and the Ljosalfar, against the
standard AI in the same seat). It first declares at turn 74 and 80 (standard: 153 and 112), takes
1.1 and 1.5 cities, eliminates a player in about half its games, and at turn 200 has 2.0 and 2.5
cities against 7.0 and about half the share: against the standard AI, which keeps its five in the
capital, the rush does not pay. A human rushing is not measured.

## Open points for the owner

- **A human's rush.** Measured in the lab: a city held by a full squad was never taken in a turn
  by two squads; held by 2 or 3 units it fell 97-100% of the time. The AI's capital keeps five;
  its other cities start with an escort. Nothing here measures a human taking those.
- **Barbarians arrive in bands** since 2026-11-29 (docs/BARBARIANS.md): several units on one
  plot, one group and one squad, 2 at first and one more every 40 turns (Normal speed) up to 5.
  But the density rule keeps the number of barbarians as it was, and with lairs and barbarian
  cities filling an area's quota most spawns replace one or two dead units: in 16 games to turn
  200 most bands were of one or two units (docs/BARBARIANS.md, "Measured"). Lairs and dens still
  give single units, and a lone unit is still no fight for a squad.
- **The defender's squad pick** (docs/ENGAGEMENTS.md, "Squads") compares losses in sum, so a
  stack with a lone straggler squad fields the straggler, loses, and the whole stack is pushed
  off the plot. Auto-sorted stacks rarely have one; a hand-set stack can.
- **The three new units borrow sprites** (the Skirmisher's, the Adept's, the Lightbringer's).

## Tests

`crates/ffh-data/tests/start_squads.rs` (the kits, who has none, no Warrior left among the free
units, the upkeep define), `crates/ffh-core/tests/start_squads.rs` (the two armies on the starting
plot for a human and an AI seat, their unit AI, one Auto squad each with Warriors in front, a save,
a player added later gets none, a killed army's name is free again), `crates/ffh-ai/src/units.rs`
(`the_capital_keeps_its_home_squad`).
