# Porting status

The rules port is complete: every rules function of the FFH2 0.41 DLL and rules Python is ported
(no `todo!()` is left in `ffh-core`), and an audit wave has compared every `ffh-core` file and the
`ffh-data` loaders line by line with the C++/Python. Per-class function maps live in
`docs/porting/*.md`; the AI (new code) is described in `docs/AI.md`.

Legend: **done** = fully ported and tested; **ported + audited** = every function ported, then
re-read against the original in the audit wave (see "Audit and stress testing" below).

## Data (ffh-data, CvInfos.cpp read functions)

| Module | Classes | Status |
|---|---|---|
| infos/game.rs | Commerce, GameSpeed, World, Climate, SeaLevel, Handicap, GameOption, Goody, Hurry, Upkeep, CultureLevel, Victory, Process, Emphasize | done, audited |
| infos/game.rs | Diplomacy (+ DiplomacyResponse): the leaders' lines, presentation only (ffh-play `view/speech.rs`) | done |
| infos/civics.rs | Specialist, Religion, Corporation, CivicOption, Civic, Vote, VoteSource, EspionageMission, Project, Tech | done, audited |
| infos/unit.rs | Unit, UnitClass, Promotion, Spell, Build, SpecialUnit, Automate, Command, Mission | done, audited |
| infos/building.rs, civ.rs | Building, BuildingClass, SpecialBuilding, Trait, Civilization, LeaderHead | done, audited |
| infos/terrain.rs, basic.rs | Yield, Terrain, Feature, BonusClass, Bonus, Improvement, Route + 12 basic | done, audited |
| infos/event.rs | Event, EventTrigger | done, audited |
| defines (GlobalDefines) | generated `defines_gen.rs` | done, audited (unlisted text defines read as -1, see DATA.md) |

## Rules engine (ffh-core)

| C++ | Rust | Status |
|---|---|---|
| CvRandom | rng.rs | done (bit-exact, parity-tested) |
| CvStructs.h | structs.rs | done |
| CvDefines.h | defs.rs | done |
| CvMap / CvPlot / CvArea / CvPlotGroup | map.rs, plot/, area.rs, plot_group.rs | ported + audited ([map.md](porting/map.md)) |
| CvUnit | unit/ | ported + audited ([unit.md](porting/unit.md)) |
| CvCity | city/ | ported + audited ([city.md](porting/city.md)) |
| CvPlayer | player/ | ported + audited ([player.md](porting/player.md)) |
| CvTeam / CvSelectionGroup / CvDeal | team/, group/, deal.rs | ported + audited ([team_group_deal.md](porting/team_group_deal.md)) |
| CvGame / CvGameCoreUtils / CvMapGenerator | game/, utils.rs, path.rs, mapgen/ | ported + audited ([game.md](porting/game.md)); `FAStar` (exe) re-implemented in path.rs |
| CvPlayerAI::AI_foundValue (+ bonus values) | found_value.rs | ported + audited (rules need it: start plots, barbarian cities); `AI_baseBonusVal` cached and reset as in C++ |
| CvCityAI::AI_assignWorkingPlots | governor.rs | new code: C++ rules-visible steps kept, choice by the governor |
| CvFractal | mapgen/fractal.rs | done (bit-exact, parity-tested) |
| Map scripts (BTS Fractal.py, FFH2 Erebus/Creation; Marches, new) | mapscript.rs, mapscript/erebus.rs, mapscript/marches.rs, mapscript/marches/layout.rs | Fractal, native Erebus and Erebus Terra (Old World starts, smaller resource-rich New World), and Marches (this game's own: homelands, marches, wilds, far shores planned in the rules' units); geography and coverage in MAPGEN.md |

## Python (ffh-core/src/ffh)

| Python | Status |
|---|---|
| XML call-expression parser | done (ffh/pycall.rs) |
| CvSpellInterface.py | done, audited (spells_a.rs, spells_b.rs: 242 callbacks) |
| CvEventManager.py (rules handlers) | done, audited (events.rs) |
| CustomFunctions.py | done, audited (custom.rs; AI war policy and UI functions excluded; the `exploreLair*` functions in lairs.rs, each tier split into a read-only outcome list and its effect, shared with the odds the interface shows) |
| CvGameUtils.py (enabled callbacks: cannotDoCivic, cannotConstruct, cannotResearch, getBuildingCostMod, canBuild, cannotTrain, ...) | done, audited (game_utils.rs) |
| CvRandomEventInterface.py | done, audited (random_events_a.rs, random_events_b.rs; the callbacks no XML references were removed, see "Changes from FFH2") |
| ScenarioFunctions.py | out of scope (scenarios are not the base game) |

## Audit and stress testing

**Audit wave.** Every `ffh-core` file group and the `ffh-data` loaders were compared line by line
with the original (conditions, constants, defaults, rounding, RNG order, side effects, FfH
blocks); `git log --grep audit` lists the commits. Most groups had no findings. Fixes:

- `CvTeam::setHasTech` / `CvPlayer::chooseTech`: the free-tech popups only reach human players; AI
  players pick research in their own turn (no free tech for AI from Python `chooseTech`).
- Random events: the Iron Orb free tech is for humans only; the Pron events use the player-level
  attitude.
- `spellRoar` stops on a NULL unit, like the Python.
- No `AI_chooseResearch` while research is disabled (FfH Stasis).
- `AI_reset` also clears the `AI_baseBonusVal` cache.
- Text defines not listed in `SetPostGlobalsGlobalDefines` (e.g. `FLOOD_PLAINS_FEATURE`) read as -1
  like C++, so flood plains are removed when a city is founded, as in the original DLL.

**Stress runs.** `ffh-stress` (see README) played about 1,400 AI games over the settings matrix
(game speeds, handicaps, start eras, world sizes, 2 to 35 civs, climates, sea levels, options, teams,
victories), also on a build with debug assertions and overflow checks, with bookkeeping
cross-checks (cities, units, groups, areas, teams) every 5 turns. Debug assertions that the C++
itself violates became `// C++ quirk:` notes, the values kept as in C++: war symmetry for
players added mid-game, shared (`bTeamShare`) building counts for team members added mid-game,
specialist-commerce counts that can go negative, and world wonder created counts above
`iMaxGlobalInstances` (FfH's equipment wonder Syliven's Perfect Lyre is counted as created again
each time a unit drops it in a city; found by the `ffh-play soak` human games). (The city-radius
and blockade counts that went negative were fixed by the November 2026 review: "Bookkeeping that
went wrong", below.)

## Not ported (by design)

- C++ AI (CvUnitAI, CvCityAI, CvPlayerAI, CvTeamAI, CvSelectionGroupAI, CvGameAI) and
  the Python AI hooks (`AI_chooseTech`, `AI_chooseProduction`, `AI_MageTurn`,
  `CustomFunctions.warScript`, ...): replaced by the new AI in `ffh-ai`. A port of them for
  head-to-head comparison lives in `crates/ffh-cppai` (docs/CPPAI.md; not the game's AI).
- UI, graphics, sound, networking, Python screens, worldbuilder, replays. The help texts of
  `CvGameTextMgr` are ported for the human client, in ffh-play (`src/view/help/`, docs/HUMAN.md
  "Help.").

## Changes from FFH2

- **Feudalism retired** (2026-12-20). Once ordinary vassalage moved to Code of Laws,
  this branch ended in a handful of specialized rewards. Vampires remain the Calabim
  Champion replacement and require Bronze Working and a Governor's Manor (Code of Laws).
  Royal Guards require Stirrups, Aristocracy and either Horses or Nightmares. Drama unlocks
  the Hall of Kings. Taxation adds two production at the Remnants of Patria. Honor permits
  permanent alliances when enabled. Code of Laws gates the Oath of Fealty card and the
  Fugitive event. Other research prices are unchanged.
  Format 96 keeps a disabled slot to preserve indices and accepts format 95 saves. Loading
  removes the old research and Inspiration entries, returns unfinished team progress once as
  overflow and applies the alliance and tile effects according to the new prerequisites.

- **[Promotions and veterancy](PROMOTIONS.md).** Land units choose a primary archetype and
  a contextual specialty. Arcane casters choose two available mana spheres. Growth follows
  the primary automatically. A martial upgrade that loses eligibility reopens the primary
  and preserves the specialty. The unit’s race, combat class and primary determine its
  figure. Tier and weapon metal have separate marks. Bound creatures attack on their
  wizard’s orders. Save format 97 preserves the fighter’s appearance for battle replays
  and reads formats 95 and 96.

- **The AI prices the gold it gives instead of capping it** (the owner's decision, 2026-12-10;
  ffh-ai, docs/AI.md "Resources and gold"): `AI_maxGoldTrade` is gone. The AI counts one-off gold
  it gives at what it costs it: its spare gold at its deal percentage, the gold it needs dearer
  the deeper the deal reaches into it (up to 4 times at its floor), none below its floor (the
  Khazad's vault level). Its own tributes, war bribes and resource purchases pay what that price
  affords, and a human's request for its gold is judged at that price. The trade screen offers
  either side's whole treasury; gold per turn is unchanged. No rules change.
- **Innate battle spells** (the owner's decision, 2026-12-10; docs/ENGAGEMENTS.md, "Battle
  spells"): a unit that knows a battle spell (damage, heal, charm or hex) but has no SPELL action
  (magic 0: the Firebow, the Seraph, the Radiant Guard, Ratha, Bambur, the Vampires, the Death
  Knight, Chalid, Corlindale, Loki, Mardero, the Priests of Winter, the Druids, Donal, the Royal
  Guard, the Succubus, the Devout, the Sphener, Arthendain, Yvain, Luridus, the Ritualist, the
  Profane, golems with the Blasting Workshop's Fire II, and any unit a promotion gives a sphere)
  casts ONE spell once as each land formation battle opens, for no action, on either side: of what
  it knows the highest tier; within a tier a charm or hex before a damage spell before a heal; then
  the lower id. A damage spell is cast with the unit's attack at `ENGAGEMENT_INNATE_MAGIC_PERCENT`
  (15, a new define; 50 at first, lowered in the battle lab the same day) standing in for its magic; a heal heals the most hurt ally (nothing when no
  ally is hurt); a charm or hex is cast with the casters' charms. Before, these spheres did nothing
  in a battle (since 2026-11-05 a unit cast battle spells only with SPELL actions, so with magic
  above 0). The opening casts (Contingency's and the innate ones) go by speed, the faster first
  (Contingency's went in fighter order). No saved state changes.
- **The Battering Ram fights as a melee unit** (the owner's decision, 2026-12-09): in a formation
  battle it strikes twice from the front row and once from the middle or the rear, and prefers the
  front, as the melee units do; it used to bombard from the back (the siege engines' rows). It is
  still a siege unit everywhere else: its unit combat, its bombard of a city's guards (rate 25) and
  how it is made (a Khazad melee unit in a forest, with Engineering) are unchanged.
- **Large angels and demons** (2026-11-27 and 2026-12-08; `units.jsonc`): Basium, the Repentant
  Angel, the Herald, the Seraph, the Ophanim, the Sphener, Hyborem and the Pit Beast are large
  units (`large`: two cells of a squad), their stat sheets raised to match (Hyborem 90 HP, attack
  and defence 100, armor 2; the Pit Beast 90 HP, attack 70, defence 60), with attack patterns of
  their own (Basium, the Seraph, Hyborem and the Pit Beast cleave, the Ophanim tramples, the Herald
  volleys, the Sphener's heal sweeps); their `power` and `asset` values rose with them. The other
  angels (the Angel, the Valkyrie, the Angel of Death, the Einherjar, Brigit) stay one cell.
- **Bound summons** (the owner's decisions, 2026-12-08; docs/ENGAGEMENTS.md, "Summons"): a
  caster uses exactly one summon, bound to it: its strongest by default, the one its owner binds on
  the unit panel (Bind, at no move or cast), none once released (Release). It keeps its automatic
  battle spells beside it. The summon is drawn standing with its caster on the map (glowing, in the
  squad's cells its battles call it into) and on the squad board, takes no orders, costs no upkeep
  and is never attacked apart from its caster; it joins each of the caster's battles at full health,
  and one that falls is gone until its owner's next turn. In FFH2 a summon was cast each turn as a
  map unit with a duration. Save format 88.
- **Spells without micromanagement** (the owner's decisions, 2026-12-08: combat spells part of
  combat, summons a unit in each of the caster's battles, non-combat spells without buffing units
  one by one). Combat spells and battle summons were already so (docs/ENGAGEMENTS.md, "Battle
  spells", "Summons"); what changed:
  - **Summons stand in the squad's places** (docs/ENGAGEMENTS.md, "Summons"). A battle's summons
    fill the places its committed units leave free; `ENGAGEMENT_SUMMON_EXTRA_SLOTS` (2 places a
    side beyond the squad) is gone. A squad keeps its casters' summons' places free
    (`Game::unit_squad_place_cost`: a caster takes 1 place plus 1 per summon, 2 for a large one,
    at most the squad's places), in the auto formation, auto-sort, a commissioned army's deal, a
    unit's arrival and a hand move; upkeep and muster count units as before.
  - **The Summoner trait doubles a caster's summons** (new trait key `summon_multiplier`, 2), on
    the map (Raise Skeleton, Summon Treant: `create_unit_num`) and in battle, times Twincast's 2.
    Summoner's Bond (+50% HP, attack, defence, magic and magic defence on its summons, 2026-11-05)
    and the trait key `summon_promotion` are gone, and with them the AI's 3/2 on a Summoner's
    summons (`summon_turns`). Wonder's creatures and the Hall of Mirrors' copies get nothing from
    the trait.
  - **Stack buffs are auras** (new spell key `aura`, keyword Aura): Haste, Courage, Loyalty,
    Regeneration, Fair Winds, Shadowwalk, Flaming Arrows and Poisoned Blade are never cast. At the
    end of its owner's units' turn every caster that knows one gives its promotion to each unit of
    its owner on its tile that the spell would affect (its immunities, the promotion's unit
    combats), until the next turn (`Game::player_sync_auras`, `unit/auras.rs`; `Unit::aura_promotions`
    records what an aura gave, so a promotion from elsewhere is never taken back). The AI's
    `haste_march` is gone.
  - **Buffs a battle charm replaced are Wonder's only** (new spell key `wonder_only`): Enchanted
    Blade (Keen Edge), Rust (Corrode), Dance of Blades (Wild Edge), Blur (Shadow Veil), Stoneskin
    (Stone Ward), Slow (Chill), Valor (Aegis), Charm Person (Daze, Confusion), Blinding Light and
    Mutation are cast by no unit; the map's Wonder still casts them. The AI values them at 0.
  Save format 87.

- **"No City Flipping From Culture" also stops Loki's Disrupt from converting a city** (2026-12-08).
  Disrupt takes a city once its owner's culture there reaches 0, which is a peaceful flip from
  culture; FFH2 converted it whatever the option. With the option on, Disrupt still adds the
  hurry anger and lowers the culture, and the city stays its owner's. Found when a 150-turn
  always-peace test game lost 5 of the human's cities to an AI's Loki; the test games now set the
  option (`crates/ffh-play/tests/common`, `STEADY`).
- **A city that changes owner keeps a guard squad; mustered guards come weak** (the owner's
  decision, 2026-12-06: "if it was flipped by culture or other peaceful means [it starts with town
  guards]; if conquered, the town guards should exist but be extremely weak (and town guards in
  general should respawn at low health and begin healing once the town is no longer under
  siege)"; docs/SIEGES.md, "A change of owner"). Before, a city whose owner changed lost its
  guards and started with none. Now the old owner's guards are removed as before and the new
  owner's city gets a squad of the city's guard type at once:
  - **a conquest** (a unit taking the city): the full squad (`city_guard_cap`) at
    `GUARD_CONQUEST_HP_PERCENT` (10) of their HP;
  - **a flip** (a culture revolt, a vote's Assign City, a spell, a card's or event's new
    civilization): the full squad, whole;
  - **a hand-over** (a gift, a deal's city, a liberation, a master's transfer to its vassal, a
    vassal formed of one's own cities, a capitulation into a puppet, a crusade's dissolution or a
    loan general's spoils, and the hand-overs at a capture: Give and Form to a vassal, the Gift to
    its liberation player, a crusade's return to its victim or borrower) **(default,
    2026-12-07)**: the old squad as it stood, each guard keeping its damage, with its muster
    progress. A hand-over makes no guard and heals none, so passing a city on cannot restock a
    besieged city or make a conquered city's weak squad whole.

  A guard the muster makes comes at `GUARD_MUSTER_HP_PERCENT` (25) of its HP. Weak guards heal by
  the usual rule: not while the city is besieged (unless a port's harbour is open), then a guard's
  heal rate a turn. Occupation still stops the muster **(default)**; a founded city's squad is
  whole as before; barbarian cities follow the same rules; the Free City Charter still gives Wall
  Guards at once, whole. Soldiers still do not fight in the guards' squad (the owner's decision,
  no change). A guard is made on its city's plot without a move's effects (`unit_set_xy`, as a
  battle's summons): it pushes out or captures no unit, takes no city and sets off no
  improvement's or feature's move effect, so a culture revolt to an enemy still kills the old
  owner's units in the city (FFH2's rule) rather than the new squad capturing or withdrawing them.
- **The Armageddon ending replaces most victories** (docs/ARMAGEDDON_ENDING.md; the owner's
  design, built 2026-12-06). FFH2's Tower of Mastery, Altar of the Luonnotar, religious and
  score victories are gone; the victories are conquest (at any time), domination and cultural
  (until the counter reaches 100), the turn limit's, and the ending's two. At 100 the counter
  stops, a timer starts (100 turns at Normal), and Carcosa rises, held by the Infernals (a new
  Infernal civilization if none is alive; since 2026-12-08, the owner's ruling: until then a
  neutral garrison held it). Carcosa can never be razed, traded or given away. Whoever holds a
  lifeboat (Carcosa, the Tower of Mastery's city, the final Altar's city, the most legendary city
  at 100) when the timer runs out wins, several civilizations together; if no civilization that
  can win that way holds one, the Infernals, the Scorched Host, the Sheaim and the civilization
  of Hyborem's Contract (a new ritual) win (until 2026-12-08: when the last lifeboat was razed,
  at once); vassals never win; a game can end with no winner. Hyborem is summoned at 75 if
  nobody has summoned him. The Tower and the final Altar each add 20 to the counter when built.
  The Infernals, the Sheaim and the Contract's civilization can raze their own cities. The turn
  limit is the doom clock plus the timer (400 turns at Normal, 268 Quick; FFH2: 690 and 480),
  and at it the Elohim win if in the game, else the highest score. The AI plays the ending
  since 2026-12-07 (`ffh-ai` `ending.rs`; docs/AI.md, "The Armageddon ending").
- **The lifeboat wonders are within reach, and there is no cultural victory** (the owner's
  ruling, 2026-12-13; docs/ARMAGEDDON_ENDING.md, "The lifeboats within reach", with the
  measurements). FFH2 priced the Tower, the Altar and Legendary culture as game-winning feats of
  a 690-turn game; here the counter reaches 100 by turn 300, and no AI game came near any of them.
  - *A building's listed resources are "some of"* (`BuildingInfo::prereq_or_bonuses` with
    `prereq_or_bonuses_needed`, `ConstructRefusal::OrBonus`): FFH2 required every one. Only the
    four lesser towers list any: each needs two of its four mana spheres, the Tower of
    Divination three (the owner, 2026-12-14: its free technology is the strongest of the four
    effects; from 2026-12-13 to then any one sphere was enough. FFH2: all four, 16 for the Tower
    of Mastery, which "Fixed mana resources" below made impossible: a map's deposits hold 7-11
    of the 16). No palace's mana gives the Tower of Divination its three, five give one of the
    other towers its two, and none gives two towers theirs.
  - *The Tower of Mastery needs any two of the four lesser towers*
    (`BuildingInfo::prereq_any_building_classes` with `prereq_any_building_classes_needed`,
    `PlayerConstructRefusal::AnyBuildingClasses`; the owner, 2026-12-14). FFH2: all four.
  - *Costs.* The lesser towers 800 hammers, as in FFH2 (300 from 2026-12-13 to 2026-12-14);
    the Tower of Mastery 1,200 at Arcane Lore (4,000 at Strength of Will); the final Altar
    1,200 at Righteousness (4,000 at Omniscience).
  - *The Tower of the Elements gives four guardians* (the owner, 2026-12-14): an Air, an Earth,
    a Fire and a Water Elemental, each Held in its city (`ev_building_built`,
    `TOWER_OF_THE_ELEMENTS_GUARDIANS`). FFH2: one of the four at random. At 800 hammers one
    guardian and Strong for elementals were worth about 300.
  - *The Altar has three stages* (FFH2: seven): the Altar and the Consecrated altar (Priesthood,
    with the effects FFH2's fourth stage had), each made by a Great Prophet, then the final
    altar. The Anointed, Blessed, Divine and Exalted stages are removed.
  - *The Tower of Mastery gives one of every mana sphere* (`BuildingInfo::free_mana_spheres`:
    the 17 spheres with a node, not Ice). FFH2's Tower did nothing but win.
  - *The culture lifeboat* is the most cultured city at 100 of those at Influential culture or
    above (`armageddon::CULTURE_LIFEBOAT_LEVEL`; it was Legendary, ten times as much).
  - *`VICTORY_CULTURAL` is removed* (FFH2: three Legendary cities).
- **Quick is the default game speed** (the owner's decision, 2026-12-04): a new game, the
  new-game screen, `ffh` (`stats`, `autoplay`, `bench`), `ffh-stress` and the soak start at
  `GAMESPEED_QUICK` (FFH2's default was Normal) unless a speed is given (`--speed`, the screen's
  Speed). Quick is FFH2's own speed, unchanged: growth, production, research and the rest at 67%,
  480 turns to the time limit (Normal 690). It is also the baseline for testing and AI
  measurement: runs that give no speed play Quick, so measurements from before 2026-12-04 (at
  Normal) are not comparable turn for turn with later ones. Constants documented "at normal
  speed" stay so; the rules scale them by the game speed as before.
- **Squad size progression (3 -> 4 -> 5), Militia starting squads, Palace Guards, and gated Mystics/Menders** (the owner's decisions, 2026-12-01; docs/START.md, docs/EARLY_UNITS.md, docs/SIEGES.md, docs/ENGAGEMENTS.md, docs/BARBARIANS.md):
  - **Squad size unlocks with technology:** squads start at `ENGAGEMENT_SQUAD_PLACES_BASE` (3) places (`Game::team_squad_places` / `player_squad_places`), grow to 4 at **Warfare** (`squad_places_change: 1`; cost 320, freed from requiring Bronze Working so only Education is needed), and grow to `ENGAGEMENT_SQUAD_PLACES` (5) at **Military Strategy** (`squad_places_change: 1`; removed from the Artifice Doctrine, cost raised 480 -> 1400, requires Warfare and Philosophy). Commissions (`4 * player_squad_places`: 12 -> 16 -> 20 places), city garrisons, raid-war squad counts, and city guard caps scale with the owner's squad size. Barbarians keep `BARBARIAN_BAND_SIZE` (3 -> 4 -> 5 by turn).
  - **Militia (`UNIT_MILITIA` / `UNITCLASS_MILITIA`):** starting-squad-only melee unit (cost -1, HP 60, ATK 20, DEF 20, MDEF 15, upgrades to `UNITCLASS_WARRIOR`). Every playable civilization now starts with one 3-unit field squad of 2 Militia + 1 civ-flavored unit (Slinger by default; Mender for Bannor/Elohim/Malakim; Mystic for Amurites/Sheaim; Scout for Hippus/Clan of Embers/Svartalfar). `INITIAL_BASE_FREE_UNITS` is lowered 9 -> 7 (FFH2's 4 + 3 starting squad units).
  - **Palace Guard (`UNIT_PALACE_GUARD` / `UNITCLASS_PALACE_GUARD`):** capital guard type (rank 3, HP 60, ATK 35, DEF 35, MDEF 28), inherited by every `BUILDINGCLASS_PALACE` building from the class's default building. Sits above Town Guard (rank 1) and Palisade Guard (rank 2), and below Wall Guard (rank 4, bumped from 3) and Treant Guard (rank 5, bumped from 4). Every city's guard cap is `player_squad_places(owner).min(CITY_GUARDS)` (barbarians: `barbarian_band_size().min(CITY_GUARDS)`).
  - **Tier-1 backliners renamed and attached to utility buildings:** `UNIT_APPRENTICE` is displayed as **Mystic** and requires `BUILDINGCLASS_ELDER_COUNCIL` (the Calabim lack Elder Council and therefore cannot train Mystics); `UNIT_NOVICE` is displayed as **Mender** and both Mender and Lightbringer require `BUILDINGCLASS_HERBALIST`; Slinger stays ungated.
- **Every starting player begins with a squad of five tier-1 units** (the owner's idea,
  2026-11-29: an immediate experience of combat; the details delegated; docs/START.md; revised to
  a 3-unit Militia squad on 2026-12-01 above). A
  civilization's kit, its field squad, is `start_squads` in data/json/civilizations.jsonc: by
  default 3 Warriors, a Slinger and an Apprentice; eight civilizations have their own (a Novice for
  the Bannor, two Apprentices for the Amurites and Sheaim, four Warriors and no Apprentice for the
  Khazad and the Doviello, Scouts for the Hippus, the Clan of Embers and the Svartalfar). The units
  are created on the starting plot, for a human as for an AI, as the 1st Group
  (`player_init_start_squads`, unit AI attack), only at game setup: players that enter later get
  none. FFH2's free Warrior (the Khazad's two) is gone; the Settler, the Scout and the other free
  units stay. `INITIAL_BASE_FREE_UNITS` is 9 (FFH2: 4), so the five cost no upkeep at any
  handicap. Armies whose units were all killed are dropped before a new army is named.
  **The home squad is removed** (2026-11-30, the lead's default with the city guards, accepted in
  advance by the owner): from 2026-11-29 a second squad of five city-defense units (by default 3
  Warriors, a Slinger and a Novice) started as the 1st Group and garrisoned the capital, and
  `INITIAL_BASE_FREE_UNITS` was 14; now the capital's five Town Guards hold it (docs/SIEGES.md),
  so no capital starts with ten defenders. AI: the field squad hunts and gives the settlers'
  escorts, and the army a war needs counts a squad more (`diplomacy::army_needed_for_war`); the
  first capital's keep of five (`units::capital_keep`) went with the home squad. Measured with the
  two squads, 16 AI games to turn 200 against master before the
  squads, the tier-1 units and the dens (docs/START.md, "The whole package"): military units 12.2
  against 4.2 at turn 25 and 27.2 against 20.6 at turn 200; cities and technologies about the same;
  civilization cities taken by barbarians 19 against 40; cities civilizations took from each other
  78 against 51, and 4 of the 96 starting civilizations eliminated against none.
- **A guarded den near every start; clearing a den pays gold** (2026-11-29, with the starting
  squads, so that they have something to fight: a lone animal is no fight for a squad, and a
  neighbour's squad at parity is one the attacker loses; docs/MAPGEN.md, "Start dens"). At setup
  every starting player gets a Lion Den (a Bear Den on tundra and snow) at plot distance 3 from its
  starting plot (4, then 5, when none fits) and a walk of at least 3 steps, on the same landmass,
  off resources, revealed to it (`place_start_dens`); none under No Barbarians or No Lairs. Its pack
  never leaves it (the improvement's `den_guards`: Lions; a Bear and Wolves; the handicap's
  `start_den_guards` places 2 of them up to Noble, 3 from Prince; unit AI city defence, and ffh-ai
  holds a barbarian garrison unit on a lair, the Goblin Forts' archers too). A unit that destroys a
  lair by entering it gains its owner the improvement's `clear_gold` (40 for the two dens, human or
  AI; FFH2 paid nothing): that also pays for the dens barbarian Lions and Bears make. In the lab one
  starting squad takes two Lions every time and loses 0.07 to 0.24 units, three Lions in 90-99% of
  attacks for 0.17 to 0.62 units.
- **Barbarians set out in bands sized by the turn** (the owner's decision, 2026-11-29: "have barbs
  start arriving in groups tuned to the turn number"; docs/BARBARIANS.md). A band is barbarian land
  units on one plot, one group and one squad. Its size is `BARBARIAN_BAND_SIZE` (3 since
  2026-12-01; 2 until 2026-11-30, then 4: below) up to the first
  barbarian turn, one more every `BARBARIAN_BAND_TURNS` (40, scaled by the speed's `barb_percent`)
  turns after it, at most `BARBARIAN_BAND_MAX` (5) and a squad's places (`ENGAGEMENT_SQUAD_PLACES`):
  at Noble and Normal speed, with the size of 3, 3 from turn 35, 4 from 75, 5 from 115. FFH2 made every barbarian unit singly. Three
  sources, each making FFH2's number of units in expectation:
  the wilderness spawn (`create_barbarian_units`) makes whole bands only, of `min(size, the area's
  quota)` units, when the area lacks that many (`max(1, (needed / 6 + 1) / n)` bands a turn; FFH2
  made `needed / 6 + 1` single units), one front type and one back type drawn per band;
  a lair whose unit is not an animal spawns a band of its unit at its chance divided by the size
  (FFH2: one unit at the full chance; animal dens are unchanged);
  a barbarian city's raiders wait in the city until they are a band, then leave together (ffh-ai:
  the barbarian player is always the AI's). Ships and animals still come singly, as do the units
  other rules make (werewolves, Explore Lair's results, the Armageddon's). A band judges an attack
  on the rules' forecast of its squad against the defenders' and attacks at 50%, as lone barbarians
  do on their duel odds. Over 16 games of 200 turns against the rules before (with bands starting
  at 2): civilization cities
  barbarians took or razed 35 against 37; non-animal barbarian units alive at turn 200, 42 a game
  against 32.5 (about 6 of them waiting in their cities; bands live longer than single raiders);
  bands of 4 attacked a civilization city 20 times, took it 4 times and wiped its defending squad
  14 times.
- **Barbarian bands start at 4** (the owner's decision, 2026-11-30: "increase the squad size of
  barbarians, to perhaps 4 at the start"; docs/BARBARIANS.md), with the city guards (below):
  `BARBARIAN_BAND_SIZE` 2 -> 4, `BARBARIAN_BAND_TURNS` 40 and `BARBARIAN_BAND_MAX` 5 unchanged, so
  4 until the first barbarian turn + 39, then 5. Lairs of non-animals spawn fours at a quarter of
  the chance. Not measured in games yet. (Back to 3 on 2026-12-01 with the squad size
  progression, above: 3, then 4, then 5.)
- **City guards replace Sentinels** (the owner's decision, 2026-11-30; docs/SIEGES.md). Every city
  has a guard squad of up to five guards, real units of a type set by its wall building (Town
  Guard; Palisade Guard with a Palisade; Wall Guard with Walls or a Wall of Stone; the Living
  Walls' Treant Guard). FFH2 has no such units. What differs from FFH2:
  - free defenders: a city is founded with a full squad (`city_guard_cap`: its owner's squad
    places, 3 to 5 since 2026-12-01, at most `CITY_GUARDS` 5; a barbarian city's, the band
    size), a city whose owner changes gets a squad of its
    own (a conquest's full at 10% HP, a flip's full and whole, a hand-over's the old squad as it
    stood; 2026-12-06 and 2026-12-07, above), and a
    city musters one, at 25% HP, every 2 turns while not occupied and not besieged
    (`GUARD_MUSTER_PERCENT` 50, plus the buildings' `guard_muster_change`); guards are never trained;
  - immovable and bound to their city: they never move, attack, sally, upgrade or join an army,
    and are never captured or converted;
  - no upkeep (a free unit each), no XP given or gained, not counted for power, score, military
    happiness or the barbarians' density;
  - the no-defender anger (`city_no_military_percent_anger`) ends with a living guard **(default)**;
  - guards fight last: a squad made only of guards defends only when no other squad on the plot
    can fight; their HP, defence and magic defence grow with the city's defence;
  - bombard: each guard takes the bombard rate, less the walls' bombard defence and
    `guard_ranged_resist`, with no floor, so a bombard can kill a guard (soldiers as before, never
    below 50%);
  - muster and the type change wait while the city is besieged; a besieged port with an open
    harbour musters at half the rate.
  Gone with the Sentinels: `UNIT_SENTINEL`, the buildings' `sentinels`, `SENTINEL_REPAIR_PERCENT`,
  the field's Sentinels (`battle_sentinels`, `battle_sentinel_defense`), `shots_at_walls`, and the
  Sentinels' interception and "Sentinels first" targeting; `damage_vs_walls` is `damage_vs_guards`,
  `sentinel_ranged_resist` is `guard_ranged_resist`, `sentinel_unit` is the building's
  `guard_unit`, `sentinel_repair_change` is `guard_muster_change`. Measured in the lab and in played
  games (docs/SIEGES.md, "Measured").
- **The cards' guard effects** (2026-11-30, with the city guards; docs/CARDS.md): the Bastion
  gives the defenders of its plot +50% defence (`battle_defender_defense`, the larger of it and an
  improvement's `engagement_defense`) in place of its Sentinels **(default)**; the Cairn has
  `engagement_defense` 75 (was 50 and a Sentinel) **(default)**; Fire Arrows keep +100% damage to
  guards only; the Powder Charge kills every guard of an adjacent city at war, with no battle
  **(default)**; the Siege Colossus's first pass is a plain BOMBARD; the Arcane Fortress's guards
  take 50% less from bombards, BOMBARD and SHOOT; the Living Walls make the city's guards Treant
  Guards; the Free City Charter's building has Wall Guards, +50 muster and +50% defence, and the
  new Free City's guards are mustered at once **(default)**; the Halo, the Whisperer, the Last Stand Hymn, the Unconquered City and
  the Font of Rebirth treat a guard as any unit.
- **A unit that changes hands leaves a ship that does not** (a fix, 2026-11-29; `unit_convert`).
  FFH2's `CvUnit::convert` puts the new unit aboard the old unit's transport, whoever owns it.
  Here it boards that transport only when the transport is its own team's, as boarding asks of
  every unit; otherwise it stands on the plot (in boats at sea). Units pass to another player
  where they stand: a seceding city's garrison (The Sundering), the units of a city passed to a
  vassal or formed into one. One aboard a ship in port stayed aboard its old owner's ship, went
  where the ship went, and entered each plot as an arriving unit of its own team. Once the two
  were at war, the ship's move into a city killed the ship (it cannot defend in a city) in the
  middle of its own move: a crash, found in an AI game. Left as in FFH2: a unit that could not
  stand on its plot without the ship (at sea, a unit that uses no boats: one turned barbarian)
  stays aboard, and a converted transport keeps its cargo, whoever owns it (TODO.md, "Units
  aboard another team's ship").
- **Mages and recon units are army units** (the owner's decision, 2026-11-29; docs/ARMIES.md
  "Army units").
  `unit_type_is_army_unit` accepts every land unit with an attack and a unit combat but animals,
  heroes and the Caravan (it refused `UNITCOMBAT_ADEPT` and `UNITCOMBAT_RECON`): adepts, mages and
  recon units serve in armies and garrisons, stand in their body's squads, follow a waypoint to an
  army and are counted by Upgrade all; a lone scout is a one-unit army. A recon army in an invested
  city is held and starves with the city (docs/SIEGES.md). (Until supply lines were removed the same
  day, an army of recon units only needed no supply line.) A consequence: a caravan's guard tier (`route_guard_tier`: the highest tier of army unit its
  origin can train) counts mages and recon units. The owner's direction, not built: mages and recon
  units get their functions in and out of combat from specific promotions. AI: explorers and lone
  mages play as before (`join_main_army` skips them; an explorer overseas is no army waiting for a
  ship, `stranded::may_wait_overseas`); the main army's size counts fighters, not arcane
  casters. No saved state.
- **Tier-1 roots of the archer, mage and priest lines; the Scout hunts casters and healers**
  (2026-11-29: the owner's idea of primitive versions of those lines, so that early squads are not
  all Warriors; the details delegated; docs/EARLY_UNITS.md "Tier-1 roots"). Three unit types
  trainable from the start, with no technology or building: the **Slinger** (`UNIT_SLINGER`, archer,
  25 hammers: 80 HP, attack 25, defence 20; shoots 1 / 2 / 2; +30% damage to melee units; upgrades
  to the Archer), the **Apprentice** (`UNIT_APPRENTICE`, arcane, 30: the Adept's sheet and rows
  without Channeling I, so no sphere and only the magic bolt in a battle, no experience over time,
  no free promotion pick; upgrades to the Adept, its experience kept) and the
  **Novice** (`UNIT_NOVICE`, disciple, 30: 70 HP, attack 20, defence 10; the Disciples' rows at heal
  45%; no religion and none spread; upgrades to the Disciple of a religion its owner can train). The
  Lightbringer is the Malakim's unit of the Novice's class (`UNITCLASS_LIGHTBRINGER` is gone): the
  Novice's rows, heal and cost (30, was 60), its Sentry kept. The Grigori have no Novice, the
  barbarians only the Slinger, the Mercurians none of the three. Create Puppet needs Channeling I.
  The tier-1 units of the Scout's class (Scout, Goblin, Scorpion Clan Goblin) deal +75% damage to
  adepts and disciples and attack them first. The Warrior keeps both its upgrades. Why these
  numbers (the HP above are before the halving of the same day, "One-round battles, half the HP"
  below: the Slinger has 40, the Novice 35): a squad has 5 places on 3 lanes, so five Warriors stand 3 in front and 2 behind, and a
  back-row unit has to beat that fourth and fifth Warrior. Versions scaled down from tier 2 did not
  (the lab, 3 Warriors and 2 of the unit against 5 Warriors, 200 battles a matchup, net share of HP:
  a Slinger at attack 20 -6.1, the old Lightbringer for everyone -10.6, an Adept at two thirds
  -6.0). As built, the round robin of all 126 squads of five (`battles_squads.py specs OUT opening`,
  10 battles a matchup, open land) has no dominant squad: its equilibrium mixes five squads that
  hold all five unit types, and 3 Axemen with 2 Archers beat it by 29 points. AI: Warriors as
  before; while its best attacker is tier 1, the fourth and fifth of every five attackers it trains
  are back-row units (`production::back_row_unit`).
- **A map type of this game's own: Marches** (docs/MAPGEN.md, "Marches";
  `crates/ffh-core/src/mapscript/marches.rs`, `marches/layout.rs`). Offered next to Fractal, Erebus
  and Erebus Terra (`setup.map_script: "Marches"`; Fractal stays the default). The map is planned
  in the rules' units before it is drawn: a homeland per civilization, marches between neighbours
  (hot or wide by `march_reach`, 8 plots), wilds, planned seas, far shores at the
  ship-range tiers, ridges with passes, rivers through the passes. The civilizations have home data
  of this game's own: `home_biome` and `home_coast` in `civilizations.jsonc` (a civilization with
  one starts in that terrain, or on the coast). On this map type each civilization starts on the best
  city site (`player_ai_found_value` with `starting_loc` false) within 2 steps of its planned
  capital that keeps the capital's river and coast; after the engine's normalizers, the starts
  below 80% of the median site value are lifted by single changes on their fat cross (a food
  resource, a mana sphere, barren land to Plains, Plains to Grass, Forest, Hills; docs/MAPGEN.md,
  "Marches"). The engine's start normalizers that would undo the plan (move starts, add rivers or
  lakes, remove peaks or bad terrain) are skipped, goody huts and lairs are kept 3 steps from the
  starts, and a far-shore resource the start normalizer leaves on a starting landmass outside a
  start's fat cross is replaced by a luxury. The map wraps east–west (not north–south): the ocean
  runs across the seam and no land crosses it (docs/MAPGEN.md, "The ocean wraps east–west"), so
  the circumnavigation bonus (`circumnavigation_available`: the first team to see all the way
  round gets a free sea move) can be won on it, as on Fractal (which wraps east–west). Other map
  types are unchanged.
- **Technology is in no deal** (the owner's decision, 2026-11-28; docs/EMPIRE.md section 10: tech
  trading "pushes toward everyone being able to do the same kinds of stuff"). `TRADE_TECHNOLOGIES`
  is never a trade item: no player, human or AI, vassal or master, offers, asks for, gives or
  demands a technology, nor puts one in a peace treaty (`player_can_trade_item` refuses it, and a
  deal holding one is not made, forced or not: `deal_add_trades`). FFH2's
  `GAMEOPTION_NO_TECH_TRADING` is the rule, and both it and `GAMEOPTION_NO_TECH_BROKERING` are gone
  from the data, the generated enum (`tools/gen_enums.py` `REMOVED_MEMBERS`; the options after them
  move down two), the new-game screen and the text. Gone with them: the brokering state
  (`Team::no_trade_tech`, `canResearch`'s `bTrade`), the techs' `bTrade` and `bTechTrading`
  (Trade's "Enables Technology Trading" line, `Team::tech_trading_count`, `isTechTrading`), the
  Develop Secret Codes resolution's trade limit (`bNoOutsideTechTrades`, `Game::no_outside_tech_trades`;
  the resolution keeps its free Great Sage), the memories a tech trade wrote
  (`MEMORY_TRADED_TECH_TO_US`, `MEMORY_RECEIVED_TECH_FROM_ANY`: their types stay, nothing records
  them), the trade screen's technology rows, and the AI's tech swaps, tech offers to humans, tech
  gifts to weaker allies (`give_help`), tech-trade discipline and technology prices; a war bribe
  and peace reparations are paid in gold. Kept: the research discount for technologies known
  civilizations hold (`TECH_COST_TOTAL_KNOWN_TEAM_MODIFIER`), technologies from events, goody huts,
  great people and cards, and every vassal rule. Left in the data, read only by the C++ AI
  benchmark: the leaders' and handicaps' tech-trade values, the techs' `iAITradeModifier` and
  `CONTACT_TRADE_TECH`. Save format 69.
- **Trade routes are established by hand and carried by caravans** (the owner's design,
  2026-11-21; docs/TRADE.md, `crates/ffh-core/src/trade/`). Civ4's trade routes are gone: no city
  fills slots with the best-paying partners (`updateTradeRoutes`, `City::trade_route`,
  `trade_cities`, the profit rules `getBaseTradeProfit`, `totalTradeModifier` with its population,
  capital and peace-turn terms, and the defines `MAX_TRADE_ROUTES`, `THEIR_POPULATION_TRADE_PERCENT`,
  `CAPITAL_TRADE_MODIFIER`, `FOREIGN_TRADE_MODIFIER`, `FOREIGN_TRADE_FULL_CREDIT_PEACE_TURNS`,
  `OUR_POPULATION_TRADE_MODIFIER` and its offset, `TRADE_PROFIT_PERCENT`,
  `IGNORE_PLOT_GROUP_FOR_TRADE_ROUTES`). A player has `INITIAL_TRADE_ROUTES` (now 2; FFH2 1) routes
  plus its techs', civics' and buildings' `trade_routes` and the votes', more from coastal cities by
  `coastal_trade_routes`; a city is the origin of 1 plus its buildings' `trade_routes`. A Caravan
  (`UNIT_CARAVAN`, cost 60, unlocked at Cartography, every civilization) in a city of its owner establishes a route
  to a revealed city of its owner or of a player it may trade with (open borders, vassal or master,
  no war, no no-foreign-trade civic), over a path of the route's own (roads 3, land 6, water 4 in
  range and not in a closed sea). Two caravans carry it, moving at the end of their owner's turn by
  12 path points, taking no orders; it pays from the first arrival: effective length (in full to 8
  plots, at half to 24) x the two populations x 500 / 100 hundredths, +25% foreign, +25% over water,
  the origin's `trade_route_modifier` (and `foreign_trade_route_modifier`), +2% growth a turn to
  +50%; each living caravan half to the origin, 50% of that to the destination, as trade yield
  (rounded to the nearest whole). A caravan killed gives its killer 10 turns of its pay (not the
  barbarians), halves the growth and re-forms after 10 turns; a war between the two owners seizes
  the caravans on the enemy's land, sets growth to 0 and closes the route. A route closes while its
  destination fails these tests and ends when dissolved, its origin is lost or its destination is
  destroyed. A route's path never enters the land of a team at war with its owner. A caravan of
  a foreign route may carry one of its owner's resources (chosen at the order, changed by a refit
  that uses up another Caravan): while it lives and the route runs, the owner exports a copy and
  the destination's owner imports it, as a deal's resource (it cannot be traded on), and the
  caravan's half pays +50%, or +150% while the recipient has no copy apart from caravans (the
  oldest route's caravan only). The Great Merchant's trade mission reads 25%
  (`TRADE_MISSION_PERCENT`) of one caravan's pay of a route from the city to the capital (plot
  distance, growth 0) in place of the old profit, so its gold stays about where FFH2's was.
- **Raids; fields are not pillaged** (the owner's design, 2026-11-21; docs/RAIDS.md,
  `crates/ffh-core/src/raid.rs`). A land army at war on an enemy city's countryside may take the
  standing Raid order (`Station::Raid`): its moves end and its
  units do not besiege the city. At the end of the city owner's turn its guard (garrison and army
  squads) sallies against each raiding plot by its posture (`City::sally`: Never, Favoured: the
  forecast wins at least 600 per mille, Always), one battle per enemy squad there, fought from the
  city in the fields (open ground, no terrain or fortification terms, no moves or attack spent,
  nobody advances); raiders that lose are pushed back and their orders end. Raiders left take
  50% of the city's production and commerce (10% when every raiding plot was sallied against) as
  gold, split between the armies, raised by the pillage gold modifier; 5 overrun turns strip the
  countryside for 15 turns. A field (an improvement marked `field` in `improvements.jsonc`, or
  what it grows into) on a city's countryside can no longer be pillaged (its road still can).
- **The raid war: a limited war** (the owner's design, 2026-11-28; docs/RAIDS.md, section 13,
  `crates/ffh-core/src/raid_war.rs`). Besides a war (of conquest) a team may declare a raid war
  (`team_declare_raid`): a war with a flag, in which no city of the other side is attacked,
  engaged, bombarded, struck from range, besieged or entered (no city changes hands), nothing is
  pillaged on the other side's land, and no war weariness accrues. A player's order the raid war
  alone refuses (an attack or a move onto such a city, a pillage of the other side's land; a
  bombard of such a city **(default)**) asks to declare war instead, then goes on (2026-11-29). More than `RAID_WAR_SQUADS` (2)
  squads of a side on the other's land at the end of its turn make it a war declared by that
  side; a war declared on it does too. It ends with a peace treaty, or after
  `RAID_WAR_QUIET_TURNS` (8) turns with no squad of either side on the other's land, followed by
  a truce of `RAID_WAR_TRUCE_TURNS` (10). Powder Charge and Siege Lines need a war of conquest.
  Save format 75.
- **Casus belli; war weariness by a war's standing; defensive pacts** (2026-11-29;
  docs/RAIDS.md, section 14; `crates/ffh-core/src/casus_belli.rs`). A team holds a casus belli
  against another: `Raided`, given to the side a raid war is declared on without one, holding
  while the raid war lasts and `CASUS_BELLI_RAID_TURNS` (20, **default**) turns after it ends
  without a war. A raid declared with one is a reprisal **(default)**: the declaring side keeps
  its casus belli, and the target's side gains none. A war of conquest uses both sides' casus
  belli.
  - **War weariness by the war's standing.** In FFH2 weariness came from fighting, whoever had
    declared. Now the declarer's side is `Unprovoked` without a casus belli and `Justified` with
    one, and the target's side is `Defending`. `Justified` and `Defending` accrue
    `WAR_WEARINESS_JUSTIFIED_PERCENT` (50%, **default**) of FFH2's amounts, `Unprovoked` all of
    them. Wars nobody chose (the always-war option, the barbarians) are as in FFH2.
  - **Defensive pacts.** Only the root target's partners join a declaration, and only when the
    declarer holds no casus belli. The target's pacts survive the war. Only a declarer without a
    casus belli loses its own pacts. In FFH2 every war ended the target's pacts and the
    declarer's, and every declaration of the cascade brought in pact partners.
  - Save format 77.
- **Heroes return after they die; Resurrection brings back other units** (the owner's decision,
  2026-11-21; `crates/ffh-core/src/unit/fallen.rs`). A hero (a unit with the Hero promotion)
  killed by harm (its HP to 0: a battle, a spell's damage) returns to its owner's capital (its
  first city without one; it waits while there is none) 15 turns later at normal speed, scaled to
  the game speed, with its promotions, experience and level, at 25% health and with one more Wound. A
  Wound is the Wounded promotion, counted once per Wound for the rest of the game: -20% attack,
  -20% defense, -10% magic and -20% magic defense each, about one Combat promotion's worth.
  Losing the promotion (an effect that removes it) heals every Wound. A hero lost another way
  (upgraded, disbanded, captured, its civilization destroyed) is gone as before; a lent hero
  returns to its lender. FfH's immortality comes first: an immortal hero is reborn at once,
  spending it, and recovers on its next death. The Hero promotion no longer gives 1 XP a turn
  (to 100): its only purpose was levelling heroes without risking them. **Resurrection** (Life
  III, still 7 turns' delay) no longer brings back the civilization's dead hero: its caster
  chooses one of its civilization's units that died by harm in the last 20 turns (scaled to the
  speed), not a hero, a summon, equipment or a unit with an instance limit, which returns on the
  caster's plot with its promotions and experience; a captured unit is not remembered. Call of
  the Faithful and the Shrine of the Champion count a recovering hero as alive. The AI risks
  heroes more: the group's attacker rule takes a hero at 60% odds (FfH: 85%), and the AI's
  precious-unit bar for heroes is 60% plus 1% a level and 5% a Wound, at most 90% (was 85% plus
  1% a level, at most 99%); it casts Resurrection from a city on its most valuable dead unit of
  cost 60 or level 3 and more.
- **Land units have no strength** (docs/UNIT_STATS.md, section 10; the owner's decision,
  2026-11-21). `iCombat` and `iCombatDefense` are gone from every land unit; the stat sheet is the
  only source of its attack and defence, and the rules that read strength read the sheet's
  ratings (ATK, DEF, the higher of the two) on its scale, ten a strength point. Ships keep
  strength and the naval duel. Typed attack and affinities are in points (x10). What plays
  differently, for the 120 land units whose sheet is not their old strength x10 and for the
  rounding: Ira -30 ATK and DEF after a fight its opponent survives, while ATK < 320 (FfH: -3
  strength under 32); the Repentant Angel -50 while ATK > 50 (-5 above 5); a Flesh Golem +10 ATK
  (DEF) when the merged unit's is higher (+1 strength), its trophy at ATK 150 (15); defensive
  strike and spell damage resistance take DEF / 5 (2 x defence strength); the Fear check
  `(rating - the source's) / 10 + 20 + levels` (strengths), its source the highest rating;
  Kidnap's chance ATK x 8 / 10 % (strength x 8); Domination's target rating + (100 - resist)
  (10 x strength); Pillar of Fire's and the Citadel event's targets half the ratings (5 x
  strength); Rantine's Convert City, The Cull's order, the best land unit and upgrade
  picks by rating; the AI-only gates of Commander Join (rating above 50) and Take
  Equipment (rating more than 20 above the holder's). Crusade and loan **force** (was strength)
  is the rating with the combat bonus, shown on the sheet's scale (an Axeman's 40, was 4).
  Save format 59.
- **Fixed mana resources.** Map generation assigns every ordinary mana deposit a uniformly
  random sphere from the 17 standard node types, using the map RNG after start normalization
  and far-shore placement. Same seed, same resources. Ice remains special to Letum Frigus.
  Earth Mana, Fire Mana, and the other spheres are resources before any improvement is built;
  a caster builds only the matching node to connect them, with the existing technology and
  trade requirements. Pillaging and rebuilding never change the resource. Dispel Magic only
  removes unit promotions; the Mana Grafting card and spell are removed. Nodes discovered
  during play (lairs, Rites of Oghma) also get random, fixed spheres. Unique mana features and
  Wellspring keep their existing sphere or creation choice. The AI connects the resources it
  owns and values their technology, rather than choosing a sphere to turn raw mana into.
  Saves using the removed card's data tables are rejected by the existing data fingerprint.
- **Mana needs no node** (the owner, 2026-11-29: building a node "just feels like busywork";
  "Don't require the mana node to have stuff built on it, just block off other improvements and
  have the mana node grant whatever its thing is at the relevant magic tech"; "we can remove the
  ability to build mana nodes anywhere, ever"). This replaces the "a caster builds only the
  matching node" part of the entry above. Code: `crates/ffh-core/src/mana.rs`.
  - A mana sphere's resource on a plot a player owns counts for that player once its team knows
    the sphere's technology, with no improvement: Elementalism (Air, Earth, Fire, Water),
    Alteration (Body, Enchantment, Nature), Necromancy (Chaos, Death, Entropy, Shadow), Divination
    (Law, Life, Mind, Spirit, Sun), Sorcery (Metamagic). These are the technologies the node
    builds needed; `tech_free` in bonuses.jsonc.
  - No unit builds a node: the 17 `BUILD_MANA_*` builds are gone, from the data and from the
    casters' units.
  - A plot with a mana resource takes no improvement (`ImprovementRefusal::Mana`). A route can
    still be built on it.

  What the owner's words left open, settled as the build's defaults **(default)**:
  - No route either. The mana counts anywhere in the owner's borders. Its plot is usually on no
    trade network, so the mana is tallied per player (`Player::land_mana`) and counted at the
    capital, as imports are: a city not connected to the capital does not have it, and a player
    with no capital has none.
  - A node or a unique site waives the technology. Where an improvement that connects the mana
    stands on the plot (the node a Wellspring places; the Pyre of the Seraphic, the Broken
    Sepulcher, the Mirror of Heaven, the Standing Stones, the Tomb of Sucellus), the mana counts
    whatever the sphere's technology, as it did before, and now with no route. So a Wellspring
    still gives its mana at once.
  - Fire and Death still need Knowledge of the Ether in every case (`tech_city_trade`, as in
    FFH2); Elementalism and Necromancy come after it.
  - The 17 node improvements stay in the data for the Wellspring and are permanent: a node is
    not pillaged (there is no build to put it back).
  - An improvement already on a plot that gains mana (a discovery) stays.
  - A city on a mana plot has that mana from the sphere's technology, like any plot of its
    owner (before: at once, as a city has any resource under it).
  - The five mana flare events (`EVENTTRIGGER_FLARE_*_NODE`) happen at a plot of the player
    whose mana counts (`plot_can_trigger`), not at a node. Nature's flare can now put New Forest
    on the mana's own plot, and Fire's can burn it: no node build has cleared it.
  - Ice (Letum Frigus) is not a sphere with a technology and works as before, through its site.

  Save format 80.

Every way the port's rules differ from FFH2 0.41, so the starting point can be reconstructed.
Matching FFH2 is not a requirement (CLAUDE.md, "FFH2 is the starting point"): this list records
the differences; it does not ask for them to be undone.

The rules as they stood before the first sweeping rules change are the tag `classic-1`, which
stays playable at https://misterflask.github.io/RustFallFromHeaven/classic/ (docs/WEB.md, "The
classic site"); the changes below up to that tag are its differences from FFH2.

**This game's own systems** (after `classic-1`: the owner's design spec "FfH Culture Actions &
Army Combat", 2026-10-29). They were game options until 2026-11-05 (engagement combat until
2026-11-03); the owner's decision made them part of every game, so FFH2's rules without them are
no longer playable side by side. Save format 16 removed the last three options and the crusade
flag.

- **Assaults: pressing on at a city** (the owner's decision, 2026-11-29; docs/ENGAGEMENTS.md,
  "Pressing on at a city"). A unit that attacked a city, and lives, may attack it again the same
  turn at no movement: `ENGAGEMENT_ASSAULT_BATTLES` (3) battles against it a turn, each an ordinary
  battle (the player: Press on after a battle; the AI: its attack test again). Only the first costs
  the attack; Blitz keeps its extra attack for another plot. The Thunderhead Tower strikes an
  assault's first battle only. One battle never took a defended city (0 in 400); pressing on, a
  squad with an edge takes an unwalled one in 48 to 76% of turns, a walled one in 4.5%.
- **One-round battles, half the HP** (the owner's decision, 2026-11-29; docs/ENGAGEMENTS.md, "One
  round, half the HP"). A formation battle is one round (`ENGAGEMENT_ROUNDS` 2 -> 1), and every unit's stat sheet HP is halved, rounded half up (a frontline unit
  120 -> 60, a large one 180 -> 90, the Sentinel 100 -> 50; the cards' units likewise). Why:
  battles are half as long to watch; the same share of an army falls, since a battle's hits are
  halved with the HP (an even hit still takes 20 HP: three kill a frontline unit, six did); speed
  counts for more. What was tied to round 1 or to a round's boundary was re-cut:
  `ENGAGEMENT_CHARGE_BONUS` 100 -> 50, over the whole battle (measured: it keeps the mounted
  squads' margin where it was); units wading a river (no `bRiver`) act at their speed less
  `ENGAGEMENT_WADING_SPEED_PENALTY` (6), never below 0, for the battle, in place of 50% damage in
  round 1 (`ENGAGEMENT_WADING_PERCENT` gone); the Trench's attacker hits 80% for the battle (60% in
  round 1); the Moat and the Fog hold melee and shots in the first pass (`hold_melee_passes`,
  `hold_shot_passes`), the Siege Colossus bombards in the first pass (`engage_first_pass`), war
  drums' speed and the Whisperer's madness last the first pass (each was round 1); every fighter
  casts one charm or hex it knows as the battle opens, for no action, and its SPELL actions are
  its damage spell or heal (it cast each with a SPELL action before, none in the last round); the
  Lullaby is cast so too; the Abjurer ends the enemy's charms at the start of the second pass
  (round 2); `round_percent` is `pass_percent` (the same values by pass); the Templar heals the ally
  behind 10 HP after the first pass (20 at each round's end); `ENGAGEMENT_MISSILE_PERCENT` 50 -> 25
  and a ship's shore fire half a SHOOT hit; `ENGAGEMENT_HILLS_ATTACKER_PERCENT` 85 -> 75 (an edge
  compounds less in one round: measured, it keeps the hills where they were). Unchanged: base damage, heals, armor, first strikes,
  Wardance, the Spellsword, the Sentinels' rule, the hits that are a percent of max HP (the
  defensive strike, the Thunderhead Tower, the Halo). The balance lab has a ground word `river`.
  (Sentinels were replaced by city guards on 2026-11-30: docs/SIEGES.md.)

- **Squads; frontage gone; the ground's own rules** (the owner's decision, 2026-11-21;
  docs/ENGAGEMENTS.md, "Squads" and "The ground"). Every land fighting unit stands in a squad: a
  grid of 3 rows by 3 lanes holding `ENGAGEMENT_SQUAD_PLACES` (5) places, a large unit 2, kept
  between battles. Armies and garrisons are divided into squads, Auto (the auto formation) until
  the player hand-sets one; a new unit joins the first squad with room and a free cell in its best
  row, else forms a squad of one; auto-sort deals chosen squads into as few as hold them. One
  battle is one squad against one squad (it was up to 8 units a side, 10 on open land, 6 in forest,
  jungle and on hills): the order names the attacking squad (else the strongest); the defenders
  field, of the squads that fought the fewest battles this turn, the one with the best result over
  `ENGAGEMENT_DEFENSE_PICK_RUNS` (6) battles on a private RNG. With the same day's result rule (a
  lost battle outside a city pushes every defender on the plot back), one squad's lost battle moves
  the whole stack off the plot, its reserve squads too. Frontage goes: no slots by terrain,
  feature or hills (`iEngagementSlotsChange`, `ENGAGEMENT_SLOTS_*` gone), no river slots, no slot
  cost for a city's Sentinels (they stood in the defender's front cells on top of its squad,
  displacing its units to the nearest free cell, until the city guards replaced them on
  2026-11-30: docs/SIEGES.md), no Trench slot
  cut. The ground's lines instead: in a forest or jungle stabs deal 150% and large units 75%; on
  open flat land large units deal 120%; on hills the attacker's charges lose the first-round bonus;
  a marsh stops charges and large units deal 75%; an attacker crossing a river deals 50% in round 1
  with its units that do not cross rivers freely (`bRiver`); the Trench makes the attacker's hits
  60% in round 1 (`engagement_attacker_first_round_percent`). Battle tactics are retired (squads
  do their work). The proposal's longer battles on open ground were not built: battles last two
  rounds everywhere (the owner's decision of the same day). Save format 57.

- **Formation battles last two rounds** (the owner's decision, 2026-11-21; was three):
  `ENGAGEMENT_ROUNDS` 3 -> 2. A battle ends after its second round, or earlier when a side has no
  unit left on the field. Fewer units fall per attack, so a held plot or city takes more attacks.
  A unit's third `round_percent` value no longer applies (the Berserker, Balor, Brujah, Circle of
  Urd and Clockwork Golem ramp 110/130/150 and now reach 130); a one-round hold (the Moat's) now
  covers half the battle. Saves are unaffected (the rule is data). (One round since 2026-11-29:
  "One-round battles, half the HP" above.)

- **Lair exploration: choose between two results** (the owner's decision, 2026-11-14).
  Ordinary, epic and event-triggered explorations keep their category roll, then offer two
  distinct random results from that category. The second draw excludes every copy of the
  first result; the other list weights and grace restrictions stay the same. Big bad offers
  have different monsters and show their rolled promotion and number/type of henchmen.
  The human chooses in a blocking, journaled decision; the AI prefers smaller threats or
  lasting rewards. Only the selected result is applied, including its lair-destruction
  chance. Movement and experience still finish once per exploration. Preview probabilities
  describe the first offer; the final result and lair survival depend on the player's choice.

- **World spells: no held charge; cast at completion** (the owner's decision, 2026-11-12: "Instead
  of letting it be held, we simply do not allow the next turn until the player spends the ritual
  (if it's targeted); if it's not targeted, the world spell activates immediately"; save format 39;
  docs/CARDS.md "World rituals"). A completed world ritual no longer leaves a charge in its city.
  A world spell with no target (Warcry, Rally, Worldbreak and eleven more) takes effect at the
  completion, for every player, through a unit of the owner as its nominal caster (pending until
  the owner has a unit and the spell's requirement holds; the caster's unit class is not
  required: Divine Retribution and Hyborem's Whisper no longer need Basium or Hyborem). A world
  spell with a target (Wellspring, The Delve, Raging Seas, Frozen Passage, The Cull) becomes the
  owner's pending cast, kept by the player (a captured city no longer takes it): a human cannot end
  the turn while it has a valid target; with none, the turn ends and the cast stays pending. The
  ritual is not started again while its cast is pending. Why: a charge held for later was a
  stockpile of a spell; now the ritual is the decision, and its spell is spent when it completes.
- **Every project is a Ritual** (the owner's decision, 2026-11-12: "Rituals ... cannot be
  delayed-without-loss-of-production or hurried with money (slaves is fine)";
  `ffh-core/src/ffh/rituals.rs`, docs/CARDS.md "World rituals"). Every project (FFH2's 17, such
  as Rites of Oghma, Genesis and Bane Divine, and the 21 world rituals) is a ritual, under two
  rules that were the world rituals' alone the day before: a ritual with production that is not
  its city's first build (taken off the queue, or put behind another order) loses all its
  production in that city (in FFH2 a project's production waited in the city); and a gold hurry is
  refused while the city's first build is a ritual. In turn every ritual can be hurried with
  population (Slavery), and a great person's hurry (a Great Engineer) adds its production to one;
  in FFH2 neither hurried a project, and the world rituals of 2026-11-11 refused every hurry and
  every one-step addition of production (now a Soul Forge's or a Great Engineer's production goes
  into a world ritual as into any build). An empire order does not go in
  front of any ritual in progress. Why: a ritual is a commitment of the city that builds it, which
  money cannot shortcut; its rules are told once, as the keyword `Ritual`'s reminder text.
- **A ritual in production is seen by everyone** (the owner's request, 2026-11-17; save format 43;
  `ffh-core/src/ffh/rituals.rs` `sync_ritual_sight`). While a city's first build is a ritual (any
  project), its plot is visible to every living team: +1 to the plot's visibility count of each
  team (no radius), so seeing it the first time reveals the plot and meets its owner, as any sight
  does. It ends when the project leaves the head of the queue (completed, removed, put behind
  another order) or the city is destroyed or changes hands. In FFH2 a project was seen only by
  those who saw the city. Why: a ritual is a commitment every rival should see coming, and can
  answer; the map, the minimap and the city's tooltip show it.
- **Frozen Passage replaces Stasis** (the Illians' world spell; the owner's decision, 2026-11-11;
  save format 38; `ffh-core/src/ffh/world_ritual_spells/illians.rs`). Stasis (`SPELL_STASIS`,
  `spellStasis`) is removed: it took 20 turns of production and research from every other player,
  barbarians included, which removed all play from every rival, a human's included. Frozen Passage
  (`SPELL_FROZEN_PASSAGE`, ritual `PROJECT_RITUAL_FROZEN_PASSAGE`, cost 150) reshapes the map
  instead: cast at a water plot the caster's team has seen within 5 plots of its owner's borders
  or of Sea Ice, it turns every water plot within 2 plots of it into **Sea Ice**
  (`Plot::sea_ice`), for good: a flat land plot of snow that loses its feature, improvement and
  route and keeps its resource, yields nothing (no city works it), takes no city, improvement,
  route or feature, and whose terrain does not change; land units cross it at a cost of 1; ships
  do not enter it, but a ship the water froze under stays and leaves to the water next to it, and
  its cargo may unload. **Break ice**, new: an order of ships, not a spell (the owner's decision,
  2026-12-17; it was the spell Icebreak, `SPELL_ICEBREAK`, until then; save format 93): any ship,
  at an adjacent Sea Ice plot with no unit on it (or the Sea Ice it stands on, alone), needing no
  movement points, refused to a ship held in place; the ship is held 2 turns
  (`BREAK_ICE_TURNS`, `Unit::breaking_ice` keeps the plot; `Game::unit_break_ice`); when the hold
  ends, if the plot is still Sea Ice and no unit other than the ship stands there, the plot is
  water again (Coast next to land that is not Sea Ice, else Ocean). Being an order, the spell-only
  conditions no longer apply to it: no "has cast" state is set or needed, and spell immunity and a
  player's disabled spellcasting do not stop it (the last never did: Icebreak was an ability). The
  engine's `disable_production` / `disable_research` timers stay (nothing sets them now).
- **World rituals** (docs/CARDS.md, "World rituals"; the owner's decision, 2026-11-11; save format
  37): a civilization's world spell is no longer cast once a game, free. Each of the 21 has a
  ritual, a repeatable project of the spell's civilization (`PROJECT_RITUAL_<NAME>`, `world_ritual`;
  Divine Retribution the Mercurians', Hyborem's Whisper the Infernal's) needing the spell's tech;
  cost 100, or 150 for Sanctuary, Revelry, Hyborem's Whisper, Worldbreak, Divine Retribution,
  Frozen Passage, Raging Seas and River of Blood; each completion by the player doubles the next cost
  (no cap on the count). A completion leaves a charge in its city; the charge is the empire's: any
  unit meeting the spell's other requirements casts the spell while a city of the owner holds a
  charge, and the cast spends it. A captured or destroyed city loses its charges. A player holds at
  most one charge and builds the ritual in one city at a time. As every ritual since 2026-11-12
  (below, "Every project is a Ritual"), its production is lost when it is taken off the head of
  its city's queue, and it is not hurried with gold. Every player is told when one begins, is
  abandoned or completes. The Sanctuary's is not built while the Elohim's Sanctuary holds.
  `GAMEOPTION_NO_WORLD_SPELLS` forbids the rituals too. Birthright Regained, which in FFH2 let the
  world spell be cast again, undoes one doubling of the ritual's cost and needs a completion
  (`Player::world_ritual_refunds`); `FEAT_GLOBAL_SPELL` is no longer read or written. Why: a world
  spell becomes a recurring decision with a price, which every player sees coming.
- **Calabim: The Tithe replaces River of Blood** (the owner's design, 2026-11-11; save format 38;
  `ffh/world_ritual_spells/small.rs`). River of Blood took 2 population from every city above 2 of
  every other civilization and gave 2 to each Calabim city, a blow with no target and no answer.
  Now Name the Tithe (an action of the empire, `world_action`) names one rival the Calabim have met
  and are at war with or may declare war on, and declares the war; Ritual: The Tithe (cost 150)
  is built only while a living rival is named, and every player sees it begin. At completion each
  city of that rival larger than 2 loses 2 population, and each Calabim unit with the Vampire
  promotion gains max(1, D / 2) experience (D the population lost); the name is spent. Peace with
  the rival or its death cancels the ritual: its order leaves the queue, its production is lost,
  and nothing doubles. Why: one named victim, at war, announced by its ritual, so it can be
  answered.
- **Doviello: The Cull replaces Wild Hunt** (the owner's design, 2026-11-11). Wild Hunt made a
  wolf for every combat unit. The Cull (Ritual: The Cull, cost 60; the charge spent by any unit)
  targets a plot with 2 or more of the caster's owner's land units with strength: the weaker half
  (by base strength, then experience, then unit id; rounded down) is killed, and the survivors
  share the killed units' experience plus 5 for each, the remainder one each to the strongest.
- **Luchuirp: Upgrade replaces Gifts of Nantosuelta** (the owner's design, 2026-11-11; save format
  38). Gifts left a Golden Hammer in each city. Ritual: Upgrade (cost 100, Masonry) has no spell:
  at completion each golem the Luchuirp own (the Golem promotion) gains a stack of Reinforced
  (`Unit::reinforced`), +10% maximum HP each in a battle (`unit_engage_max_hp`; the damage, a
  percentage, carries over). Golems built later do not have it; a conversion keeps it only into
  another golem. The duel combat outside battles (ships, air) still counts 100 HP: golems do not
  fight there. The Golden Hammer (`EQUIPMENT_GOLDEN_HAMMER`) and its two spells stay in the data,
  unreachable: no rule makes a Golden Hammer now.
- **Amurites: Wellspring replaces Arcane Lacuna** (the owner's design, 2026-11-11). Arcane Lacuna
  denied every other player its spells for 20 turns and gave the Amurites' adepts experience.
  Wellspring (Ritual: Wellspring, cost 100) targets a land plot in the Amurites' borders with no
  resource, city or improvement, not a peak, and a typed mana (one of the 17 with a node): the plot
  gains that mana resource and its node, permanently. `Player::disable_spellcasting` stays in the
  engine, unused by the data.
  **Placed by the player, not cast by a unit** (the owner's decision, 2026-11-12): Wellspring no
  longer needs an arcane (Adept-line) unit, nor any unit: the player places it with the charge
  (`SpellInfo::place_on_charge`, `Game::player_place`: the charge spent, the cast counted and
  announced, the node placed; no unit loses its action, no miscast). No unit can cast it. The
  human's placement opens by itself when the ritual completes (docs/HUMAN.md, "World rituals").
  **Ritual: Wellspring needs Knowledge of the Ether** (the owner's decision, 2026-11-12;
  `tech_prereq` in projects.jsonc). Fire and Death nodes count only once the team knows it
  (`tech_city_trade`; the other 15 typed manas need no tech), so a Wellspring before it could
  place a node that gave nothing. A charge held from before (an old save) is still placed, the tech
  or not. The production list shows the ritual disabled, `Requires Knowledge of the Ether.`

- **Raging Seas is a storm the Lanun steer; Mother Lode is replaced by The Delve** (the owner's
  decision, 2026-11-11; save format 38). Raging Seas (FFH2: 75 cold damage, two draws, to every
  non-Lanun unit next to water in the world, and a 26% chance to wreck each non-Lanun coastal
  improvement) is cast at a water plot the Lanun have seen: a storm over the plots within 2 plots
  of it for 15 turns, one per player at a time; at the start of each Lanun turn each unit of
  another team in it, at sea or on land next to water, takes 20 cold damage (`unit_do_damage`; land
  units at most to 75% damage, ships can sink). Steer the Storm (a world action of any Lanun unit)
  moves its centre up to 2 plots, onto water, once a turn. Mother Lode (25 gold a mine, a 10% chance
  for each flat Khazad plot to become a hill) is gone; its ritual is Ritual: The Delve (cost 100,
  Mining), whose spell, cast by a Khazad land unit on a hill in Khazad borders, joins that hill to
  another within 10 plots by a permanent tunnel (`Game::delves`); Enter the Delve takes any
  player's land unit with all its moves across it, ending its turn, when no unit at war with it
  holds the far end and it could enter that plot. Why: a whole-world, untargeted effect no one could
  answer becomes a thing on the map the Lanun aim and everyone sees; Mother Lode's one-off payout
  becomes a permanent change to the map.

- **Armies** (docs/ARMIES.md; not an option since 2026-11-05, the owner's decision: every game has it, the AI-only ones too; older saves do not load): land combat units (not mages, recon units,
  heroes, summons or animals: animals since 2026-11-10) serve in named armies, kept one selection group each, or in a city's
  garrison. A trained unit appears in the city that trained it (an army unit in its garrison).
  A city may have a waypoint (2026-11-23, the owner's decision): a plot, or one of its owner's
  armies (a fleet for a coastal city's ships); a unit it trains that can follow it gets an ordinary
  go-to order there, is in no army or garrison on the way, and joins the army (or the oldest army on
  the plot, or a garrison) on arrival; any order its owner gives it ends the waypoint. In a governed
  city only the empire orders' units follow. Form, split, join and merge, garrison, rename, disband
  (a go-to to the nearest garrison), upgrade all. Save format 9 (2026-10-31) replaced the invisible
  transit, "Reinforce to N" and the governed cities' feed mode of formats 6-8 with requisition and
  marching recruits (an army's orders at the front of picked cities' queues, recruits moved by the
  rules and out of their owner's hands); format 68 (2026-11-23) removed them for waypoints: the measurements showed no benefit in conquest, about one recruit in twelve died
  on the way, half the requisition orders were withdrawn, and the player lost control of units and
  queue entries (docs/AI_LOG.md, "Requisition and marching recruits").
- **Muster** (docs/MUSTER.md, section 3; the owner's design, 2026-12-01; save format 81): a land
  army standing in a city of its owner (not besieged, not in occupation) takes the Muster order
  with units picked from what that city can train. Each pick is a lead order of that city's queue,
  paid by that city, in a governed city and in a city run by hand alike, and its unit joins the
  army when trained instead of going to the garrison or the city's waypoint. A move order, the
  army leaving the city or the city's loss ends the muster and withdraws its unfinished picks; no
  roster is kept. Ordinary queue orders for soldiers are unchanged.
- **The soldiers' upkeep curve** (docs/MUSTER.md, section 4; 2026-12-01; save format 82): for
  every player but the barbarians, each counted soldier (a land army unit) past a flat allowance
  of 35 (`SOLDIER_ALLOWANCE`) costs 1 gold per turn more than the one before (`n` past it cost
  `n × (n + 1) / 2`), added to FFH2's unit upkeep, which is unchanged, and multiplied by the
  handicap's unit cost percents with it. Not counted: each city's garrison up to one squad (5
  places) and each commissioned army up to 20 places. Measured on 48 AI games before it was fixed
  (the table in that section): no AI civilization passes 35 before turn 150, two to four in a
  hundred from turn 200.
- **Military State is the military civic** (docs/MUSTER.md, section 5; 2026-12-01): it loses
  FFH2's `free_units_population_percent` 20 and gives **commissions**: 2, plus 1 per 3 cities
  (`COMMISSION_BASE`, `COMMISSION_CITIES`; the civics' flag `commissions`). Its owner gives a
  commission to a land army and takes it back at will. A commissioned army is left out of the
  curve up to 4 squads (20 places), musters from the pool, has its squads formed at each battle
  and has its soldiers promoted automatically. Adopting the civic commissions the largest armies
  up to the cap. Leaving it drops every commission, and those armies are groups again.
  Losing cities removes no commissions.
- **Squads, groups and armies** (2026-12-21, docs/MUSTER.md sections 2 and 7). Under Military State
  only an army's (a commissioned army's) squads are formed by the game. Groups that are not armies
  and city garrisons keep squads their owner can arrange, Auto until then, as under any civic. This
  makes the civic slightly stronger: from 2026-12-20 until then it made every squad without a hero
  automatic, so a group past the cap on armies lost its squads for nothing. On screen a squad is 1
  to 5 soldiers who battle together, a group is units that move together, and an army is a group
  whose squads the game forms; `commission` is only the code's word. Default names in older saves
  become `Nth Group` (`Nth Army` for an army).
- **Hero squads** (2026-12-20, docs/MUSTER.md section 7). Heroes have hand-set squads under every
  civic. The player can assign ordinary soldiers to a hero on the same tile, an army's too, move
  them between cells or release them. Companions retain their parent affiliation while together
  and fight with their hero only. If the forces march separately the regular
  soldiers keep the army's identity and commission. Older saves with heroes
  in automatic lines open with separate hero formations.
- **The muster pool** (docs/MUSTER.md, section 6; 2026-12-01): a commissioned army's Muster is
  paid by every city of its owner: while it has unfinished picks each city gives 30% of its
  production (`MUSTER_POOL_PERCENT`; less when the picks need less), spent the same turn on the
  oldest muster first, nothing kept. The unit is still created as trained by the city the army
  stands in. It cannot be hurried. A city in disorder, an outpost and a city on a process give
  nothing.
- **Battle squads of a commissioned army** (docs/MUSTER.md, section 7; 2026-12-01): a
  commissioned army keeps no squads. Each battle deals it one squad from its units that can
  fight it: the composition of auto-sort's first squad (so a front row whenever it has a guard),
  the units that fought the fewest battles this turn first, then the healthiest.
  Assign heroes and companions before filling the automatic line. Every unit
  counts the battles it fought this turn (`Unit::fought`). A raided city's
  sallies count the hero squad once and round the remaining army places up
  to whole squads of the player's current size.
- **Automatic promotion** (docs/MUSTER.md, section 8; 2026-12-01): a soldier of a commissioned
  army takes its promotions as soon as they are ready, by its owner's controller's choice (the
  AI's `best_promotion`, for a human through the advisor), and cannot be promoted by hand. Arcane
  casters and heroes keep hand-picked promotions.
- **Aristocracy** (2026-12-19, docs/EMPIRE.md 4.1). The owner's military alternative to City
  States. Governors and automated workers run the economy, so the civic no longer rewards
  choosing a particular tile improvement. Remove both farm changes (−1 food, +2 commerce) and
  the AI cottage ban. On loading older saves remove that exact farm delta once, preserving other
  civics. Each owned full city covers up to two soldiers' ordinary upkeep anywhere. This leaves
  the soldiers' curve and Military State's commissions intact. Connected cities share the
  training requirement for regular troops from Training Yards, Archery Ranges, Stables and
  Hunting Lodges. The recruiting city still pays for and trains its own troops.
- **Governors** (docs/GOVERNORS.md; every game has them, the AI-only ones too; the rules of
  2026-11-10, the owner's design "Governors and army requisition" (its requisition removed
  2026-11-23), which replaced the first rules of 2026-10-29: four directly ruled cities, a bench, profiles, numeric traits, a swap penalty and
  cooldown). Who runs cities (the owner's decision of 2026-11-21): under
  City States and Aristocracy (the civics' `governed`, which replaced `direct_rule`) every city is
  governed, the capital included, and adopting one hands every city over; under any other civic a
  city is run by hand until its owner hands it to a governor, and the owner takes it back at will,
  city by city, at no cost (the `govern_city` command); a city gained is run by hand, and leaving
  a governed civic changes no city. (From 2026-11-10 to 2026-11-21 Despotism and God King ran
  every city by hand and every other government governed every city.) The AI governs every city
  unless its government is Despotism or God King, as the rules made it do before.
  A governed city has a role (Growth, Research, Commerce, Culture, Garrison, Production), proposed
  from the owner's up to two empire priorities (until 2026-12-10 also from its building tiers of
  the role's four key buildings, its "suitability", removed with the tiers); the player may
  overrule it with any role. Its
  governor (no name or trait since 2026-11-18; no modifiers) builds it; the
  player places only empire orders there (any unit, wonders, palaces, rituals), ahead of the
  governor's choice. Settlers, wonders, palaces and rituals are no longer forbidden in governed
  cities. Hand-run civics cost more with size: Despotism city-count maintenance +25% -> +40%; God
  King distance maintenance +10% -> +25% and city-count maintenance +30% (new). A governed city's
  cultural channel is its owner's (2026-10-30). Save format 30.
- **Houses removed** (the owner, 2026-11-28; docs/EMPIRE.md, section 11): from 2026-11-21 a
  civilization's cities were grouped into Houses of up to four under a minor leader its owner
  picked among three (a foreign House also offered an outsider of the owner's own civilization),
  each with a religion, a sympathy for another civilization and a perk; the leader's opinion of the
  ruler was happiness in the House's cities (+2 Friendly to -4 Furious, and -3 more under an
  outsider), and a perk (a trait of tier 1 to 3) applied in them while the House was not Furious.
  All of it is gone in every game: the records, the pick, the happiness, the outsider's -3, the
  perks' application, the `HOUSE_*` defines, the AI's war term, the screens. Why, in the owner's
  words: "I don't like how those play out in practice. Too fussy and low impact, or annoying if
  high impact." The 42 perk traits (`TRAIT_PERK_*`) stay in the data, applied by nothing
  (docs/ROLLED_PERKS.md), and the minor leaders stay for colonies and breakaway factions; the
  Houses' names list (`governor_names.jsonc`) went with them. Save format 70. (The Houses of
  2026-11-21 had replaced Houses as vassal civilizations: grants, the Crown's limit of three
  cities, tribute, the levy, splits, requests, ultimatums, break-aways, courting; and cultural
  channels, both removed on 2026-11-21: git history of docs/PERSONS.md and docs/CULTURE.md.
  Their history: git history of docs/HOUSES.md.)
- **Culture** is the engine's own rules (FFH2's, with the changes listed here): borders, culture
  levels, foreign-culture anger, revolt and flip, the culture victory. There are no cultural
  channels: Court, Guard and Spread Religion were removed on 2026-11-21 (save format 62), Foment
  Revolt and the per-city channels on 2026-11-20, the cultural queue of timed actions on
  2026-10-30.
- **Vassals open at Code of Laws** (the owner's decision, 2026-11-28; docs/EMPIRE.md section 7,
  docs/VASSALS.md): `vassal_trading` moved from Feudalism (cost 1400) to Code of Laws (cost 320), so
  vassal agreements and capitulation come with the technology that opens Aristocracy. Why:
  vassals become the way most governments grow large, and should be there when an empire does.
- **Vassals are permanent** (the owner's decision, 2026-11-28; docs/EMPIRE.md section 7,
  docs/VASSALS.md): FFH2's vassal revolt (`CvTeam::canVassalRevolt`, `Team::vassal_power`,
  `Team::master_power`, four defines; save format 71) is removed, and a deal holding a vassal
  agreement or a surrender is cancelled by neither party (`deal_is_uncancelable_vassal_deal`;
  FFH2 let a vassal that asked cancel it after 10 turns). No war starts between a vassal and its
  master, a forced one included, and a lapsed resource in a vassal deal ends alone. The bond ends
  when either is eliminated, or, as in FFH2, when the master becomes a vassal itself. Why (the
  owner): vassals are "functionally part of the team in a permanent subservient role"; there was
  never a real route to a vassal winning.
- **A vassal of your own cities replaces colonies** (the owner's decision, 2026-11-28; docs/EMPIRE.md
  section 7, docs/VASSALS.md section 4): FFH2's `splitEmpire` made a vassal of a player's cities on
  another landmass (two or more, one colony a landmass, never the capital's). Now a player forms a
  vassal of any cities it picks, at least `VASSAL_MIN_CITIES` (3), never its capital, with no
  technology and no landmass condition (`player_form_vassal`; `canSplitEmpire`, `canSplitArea` and
  `getSplitEmpirePlayer` are gone). The cities' land units pass with them (heroes excepted), and
  only the cities' own plots' culture moves, not the landmass's. Why (the owner): an answer to
  spiraling maintenance costs, and the way most governments grow large.
- **The conqueror is asked before the conquest's losses** (2026-11-28; docs/VASSALS.md section
  5): FFH2's `acquireCity` took the citizen and rolled the buildings first, then asked a human to
  keep, raze or return the city (`BUTTONPOPUP_RAZECITY`). Now the conqueror's controller is asked
  once, about the city as it stands (still the old owner's), with what Keep would cost
  (`ConqueredCityQuestion`), and the answer drives the acquisition. Keep, Raze and Return lose what
  they lost. An AI's raze decision is still taken after the losses (`raze_conquered_city`). Why:
  Form and Give must be chosen before anything is lost, and a player choosing should see the city
  it is choosing about.
- **A captured city forms a vassal** (the owner's rule, 2026-11-28; docs/VASSALS.md 5.2-5.3): a
  conqueror may pass a captured city at once, intact (no citizen and no capturable building lost,
  no occupation turns), to a new vassal of the old owner's civilization (with the old owner's techs
  and culture), or give it to an existing vassal of that civilization. Why (the owner): puppet
  states are thematic. (A first version held the city until the war ended; built and dropped the
  same day.)
- **A capitulation passes to the puppet** (the owner's decision, 2026-11-28; docs/VASSALS.md 5.4):
  a civilization that capitulates to a master with a vassal of its civilization does not become a
  vassal: its cities pass whole to that vassal, with its techs and the land units in its cities,
  and it is eliminated. `Player::absorbed_by`, save format 74. Why (the owner): "if the old civ
  capitulates the whole civ ends up with the new vassal instead of the old owner."
- **Vassals are plain vassals**, FFH2's (2026-11-21; superseded in part 2026-12-01 below): no
  House, levy or record, and techs are not shared between master and vassal; maintenance is FFH2's
  distance, city-count and colony maintenance (with vassal cities excluded from master
  maintenance).
- **Vassal control, tribute, auto resources, palace mana, and diplomatic bloc** (the owner's
  decisions, 2026-12-01; docs/VASSALS.md section 6, save format 84):
  - *Always AI, no victory, one diplomatic bloc*: vassals cannot win any victory, are always
    AI-controlled, never push back on mandates, and conduct no independent third-party diplomacy
    (`player_can_contact`, `player_can_trade_item`); open borders cascade across the bloc and the
    raid-war 2-squad cap is shared across master + vassals (vassals never escalate raid wars on
    their own).
  - *Palace mana is never tradeable and never flows from vassals* (`player_palace_mana_bonuses`,
    `player_get_num_tradeable_bonuses`): protects civilization identity and prevents farming free
    palace mana via vassals.
  - *Spare resources and spare map-node mana flow automatically* (`vassals_sync_resources`): each
    vassal keeps 1 copy and passes excess non-palace copies to its master automatically.
  - *Commerce tribute (10% / 0%)*: vassals on `Economy` or `Steady` pay 10% of commerce per turn to
    their master (split at empire level by master's sliders); vassals on `Mobilize` pay 0% so they
    can fund a military buildup.
  - *Mandates, war/raid toggles, waypoints, and city transfer*: masters direct each vassal with
    `Economy`/`Steady`/`Mobilize` mandates, `Conquest` and `Raid` offense toggles, optional map
    waypoints (`Assault`, `Defend`, `Support`, `Raid`), and intact city transfer (`Give city…`),
    with live `Unready`/`Ready`/`Overweight` military readiness visibility.
- **Kuriotates settlements are cities of radius 1** (the owner's decisions of 2026-11-20):
  - *A settlement* is a city of radius 1 (9 plots) under every other rule: FFH2's -75% on every
    yield, its bans on training, building, projects, processes, hurrying and conscripting, its
    exemption from city maintenance (distance and number of cities) and civic upkeep, and its
    divisor of 8 as the city a new religion founds in are gone. The cap stays: past it (3 full
    cities on a standard map) a city founded, taken or raised from an outpost is a settlement.
    The cap counts the player's own full cities (`player_full_cities`).
  - *No more city-or-settlement question*: FFH2 asked a human Kuriotates player
    (`BUTTONPOPUP_CONFIRMSETTLEMENT`); below the cap a city is always a full city (radius 3).
  Why: settlements were land markers that took plots from the full cities and built nothing
  (the owner: "regular cities but radius one").
- **The memory of wrongs** (the owner's decisions of 2026-11-18; docs/AI.md, "Relations"):
  - *A declared war fades*: every leader forgets a `MEMORY_DECLARED_WAR` at 1 in 50 a turn
    (`memory_decays`; FFH2's leaders never did).
  - *A new memory*: `MEMORY_TOOK_CITY` ("took our cities": a city taken in battle, recorded by its
    former owner in `player_acquire_city` with conquest; not a trade or a card) at -150, fading at
    1 in 50, in every leader but the barbarians' (the cards' leaders and the minor leaders
    included). `MEMORY_SPLIT_HOUSE` and `MEMORY_COURTED_HOUSE` stay as memory types in the data
    (the leaders' files list them); nothing records them since 2026-11-21.
  - *The decay is a rule*: the memory part of C++ `CvPlayerAI::AI_doCounter` runs in every
    player's turn (`player_do_memory_decay`, game RNG; the C++ AI port's copy is removed).
  - *ffh-ai reads these two memories* (it read none): each a term of the relation, `count x
    percent / 100` halved to its scale (2 a step, rounded away from zero), capped at -3: a
    declared war -2, two -3; a city taken -1, two -2, four -3.
  Why: the AI forgot a war the turn it ended and minded no conquest. Save format 50.
- **Battle tactics** (docs/TACTICS.md; 2026-11-09, the owner's direction "doctrines before grids"):
  every army has a standing battle tactic, and every city one for its garrison (`battle_tactics.jsonc`:
  Line, Charge, Volley, Vanguard; four tactics). A side's auto formation in every battle, attacking or
  defending, is arranged by the tactic of the army (or garrison) most of its units belong to: which
  units take the slots and where the kinds of units stand. Line is the auto formation as it was
  (every army, garrison and the barbarians start and stay in it unless changed), so battles of
  armies in Line play as before. A change takes effect at the start of the owner's next turn; a new
  army takes the tactic of the body most of its units came from, a city that changes hands goes back
  to Line. Save format 28. **Retired 2026-11-21** with the squads (above, "Squads; frontage gone"):
  `battle_tactics.jsonc` is gone, and every Auto squad is arranged as Line was (docs/TACTICS.md).
- **Supply lines: added, then removed** (docs/SUPPLY.md). Added 2026-11-10 (the owner's design):
  every army outside its owner's borders needed a supply line over land to a city or a ship of its
  team within a budget; cut, it was hungry (no healing), then starving (HP lost, less damage
  dealt). It replaced the armies' first supply rule (within `ARMY_SUPPLY_RANGE` of the trade network, which
  only paused recruits). Save format 29. **Removed 2026-11-29** (the owner's decision: complicated,
  and lines drawn across the map that rarely mattered): there is no army supply rule of any kind,
  an army in the field heals as FFH2's units do, and nothing gives a reason to build roads behind a
  campaign. The `ARMY_SUPPLY_RANGE` rule does not come back. Save format 79
  (`Army::unsupplied_turns` gone).
- **Armies held in an invested city** (the owner's decision, 2026-11-23; docs/SIEGES.md, "Armies
  held in an invested city"): a land unit of a land army standing in an invested city of its team
  leaves the city only to attack until the investment ends. Kept when supply lines were removed
  **(default)**.
- **Starving invested garrisons** (docs/SIEGES.md, "Investment and garrison starvation"): a saved
  city counter advances under at least 3 visible non-animal adjacent enemy land soldiers and half
  its physical defending force, rounded up. An open harbour prevents it. Two turns of Hunger
  (`SIEGE_HUNGER_TURNS`) block all healing; later turns take 10% HP down to 25% and reduce battle
  damage by 25%. Applies to every physical unit in the city but its guards (Sentinels until
  2026-11-30). One relieved
  turn pauses the counter; two consecutive ones reset it. Counter and relief progress survive
  capture. Previews name a withdrawal's effect; commands ask before ending an investment past
  Hunger. AI investing forces hold, garrisons can sortie, and local armies respond to invested
  cities. Save format 42; older saves are not converted. Kept as a siege rule when supply lines
  were removed (2026-11-29) **(default)**; `SUPPLY_HUNGER_TURNS` became `SIEGE_HUNGER_TURNS`.
- **A bump keeps a land unit connected to home** (2026-11-10; kept as a rule of its own when supply
  lines were removed, 2026-11-29 **(default)**):
  `jumpToNearestValidPlot` (the bump of a unit standing where it may no longer be: a peace, a
  border change, a stack it may not share) moves a land unit whose owner has a city on its
  landmass only to a plot connected over land to a city of its owner (flooded from those cities
  through the plots the bump may use), and to its owner's nearest city there when there is none.
  FFH2 took the nearest valid plot, which could be a pocket closed by other players' borders, from
  which an army could reach no other plot (under supply lines it also starved there). Other units are bumped as in FFH2.
- **The sea, phase 1: range, boats, wear** (docs/NAVAL.md, section 3; 2026-11-10, the owner's
  direction). *Range*: a team's ports are the cities next to water of its players, its vassals and
  master and the teams it has open borders with (none at war); a water plot is in range within 8
  water steps of one (Optics and Astronomy +4 each). A ship or a unit in boats out of range at its
  owner's turn start loses 15% of its full HP (this kills) and does not heal; the barbarians,
  animals, cargo and a team with no city are exempt. The Galley and the Trireme lose their ocean
  ban. *Boats*: once its team knows Sailing, a player's land unit (excluding barbarians and animals)
  may enter water in boats without a transport. It moves one water plot a turn (the Lanun two), landing ends its
  moves, it defends with strength 1 and no modifier (no first strikes, withdrawal or defensive
  strike), cannot attack or enter a plot with an enemy unit or city, cannot attack onto water from
  land, does not heal, fortify, cast, build, pillage or found, sees 1 plot (a land unit at sea,
  carried or not), and is never captured. FFH2 let only a human's land unit step onto its ship at
  sea. *Wear*: a player's warship
  outside a port city of its team for more than 10 of its owner's turn starts loses 5% strength a
  turn (at most 50%) until a turn start in port. Save format 33.
- **The sea, phase 2: named seas, Patrol, who holds a sea** (docs/NAVAL.md, sections 4 and 5;
  2026-11-11, the owner's direction). *Seas*: when the map is made, every water area of at least 6
  plots is cut into named seas of about 40 plots (map RNG; names from `sea_names.jsonc`). *Patrol*
  replaces Civ4's blockade: the plunder mission is renamed Patrol and is open to any player's warship
  in a sea outside a city, in its own borders too (FFH2: a ship with `bPillage`, outside its team's
  borders, not on fresh water); `SHIP_BLOCKADE_RANGE`, the blockade of the plots within 3 of the
  ship and the trade-route gold a blockading ship took from cities near it at its turn start
  (`collectBlockadeGold`) are gone. A team's strength in a sea is its warships' on Patrol there; a
  sea is closed to a team when an enemy (a ship of hidden nationality: everyone's enemy) has
  strength there and at least twice the team's. In a closed sea the team cannot work the water plots
  and its trade does not cross them; a coastal city all of whose seas are closed is blockaded.
  *Interception*: a group that steps onto a plot of a sea where an enemy patrols is attacked once
  by that enemy's strongest ship on Patrol there with at least 50% odds (a duel, the ship does not
  move; each ship once a turn). *A port under siege* with an open harbour heals its units and repairs
  its Sentinels at half the city's rate (FFH2 and docs/SIEGES.md before: none; since 2026-11-30 it
  heals and musters its guards at half the rate, docs/SIEGES.md). *Shore fire*: before round 1 of a battle on land, up
  to 3 warships with a bombard rate per side on the water next to it fire once each (once a turn),
  a SHOOT hit each that never takes a unit below 1 HP. Save format 34.
- **The sea, phase 3: fleets** (docs/NAVAL.md, section 7; 2026-11-11, the owner's direction). A
  player's warships and ships with cargo room serve in named fleets ("1st Fleet"), the armies'
  container at sea (`Army::domain`): kept in one group, formed, split, joined, merged, renamed,
  disbanded (the ships sail to the nearest port, then belong to no fleet), a coastal city's
  waypoint (its ships sail to the fleet), upgrade all;
  no battle tactic, no garrison (a ship in port in no fleet is simply a ship; a lone ship at sea is a
  one-ship fleet). A fleet holds a standing order the rules carry out: Patrol of a sea (it sails
  there and patrols) or Escort of an army or group (it moves onto its target's water plot after each
  of the target's steps when it can reach it that turn); a move order ends it. An army carried by
  ships stays one army and lands as one group (Civ4 put each boarded unit in a group of its own).
  Save format 35.
- **The sea, phase 4: far shores, outposts, lanes** (docs/NAVAL.md, section 9; 2026-11-11, the
  owner's direction). *Far shores*: after the starts are normalized, when the map has a land area
  with no start and at least 8 plots, every Gems, Silk and Incense on a starting landmass (outside
  a start's city radius) moves to a far-shore plot that can hold it, and each far shore gets a raw
  mana node per 40 plots (at least one); map RNG. *Outposts*: founded by the Settler
  (`MISSION_FOUND` with data1 1; the separate Colonist unit was removed on 2026-11-29), on a coastal site off the
  capital's landmass: population 2 at most, radius 1 (borders at culture level 1 at most), builds
  nothing, no governor, no maintenance, not counted in the number-of-cities costs (maintenance,
  civic upkeep, anarchy, the Kuriotates' limit), never a capital; a player left
  with outposts only is eliminated; captured, it stays an outpost; raised to a city for 150 gold
  (times the speed's construct percent). *Lanes*: at its owner's turn start an outpost's lane to the
  nearest non-outpost city of its owner is traced; while cut or missing the outpost and its plots
  are off the trade network, the holders of the cutting sea share 8 gold a turn, and after 5 turns
  it starves (-1 population a turn, to 1; no port). An open lane through a sea where an enemy
  patrols without holding it pays that enemy 4 gold a turn. An open lane carries its owner's trade
  over the water. Save format 36.
- **Engagement combat** (docs/ENGAGEMENTS.md; not an option since 2026-11-03, the owner's
  decision: `GAMEOPTION_ENGAGEMENTS` was removed, every game fights it, the AI-only ones too, with or
  without armies; older saves do not load): a land attack is a **formation battle** (revision 4,
  the owner's Ogre Battle-style engagements, 2026-10-31), not a duel. Each side has its slots (10 a
  side on open land, fewer on rough ground and against a walled city's Sentinels; slots went with
  the squads, 2026-11-21) and a grid of three rows by
  `max(2, ceil((slots + 2) / 3))` lanes; the attacker stands in the formation its order gives (the
  player's) or the rules' auto formation, the defender in the auto formation; large units (giants,
  elephants, dragons, golems, treants, ...) fill two cells and have 150% HP. Units take one of eight
  roles (Frontline, Screen, Flanker, Assassin, Archer, Siege, Arcane, Divine) that say what they do
  from each row (strike, charge, stab, shoot, bombard, cast, heal) with their speed, dodge and crits;
  units of tier 4 and heroes act once more. Fear sits units out and defensive strikes open the
  battle (reserves included), then one round of passes (three rounds until 2026-11-21, two until 2026-11-29, above), fastest first (first strikes are speed),
  every hit landing at once: melee reaches the front of a lane, shots, spells and stones its back,
  stabs anyone, a cavalry charge anyone in the field (+50% over the battle; twice as hard in the first round until 2026-11-29), each unit
  takes the units within a lane of it first, then the kill on offer or the most hurt; misses, crits
  and knock-backs; collateral damage splashes its hits on the target's neighbours (Barrage
  strengthens it, Drill's protection weakens it); a withdrawal
  replaces a killing hit (never a city's defenders). The ground: a city halves the attacker's
  arrows, a forest or jungle halves arrows and stones and stops flanking, hills weaken the
  attacker's hits and strengthen the defender's arrows; the plot's own defence (cover, hills,
  walls, culture) no longer adds to the defenders' strength. The plot falls only when no defender
  is left on it: then the launching group moves in (a city is captured); otherwise nobody moves.
  Kill credit per kill (G2) and the post-battle effects as for a duel's winner; no Fear rout.
  Stances are gone. Ships and air units keep the duel; missiles strike one unit (at half a
  battle's hit, against the plot's own defence, as before the formation battles). Save format 10.
  (Who wins and when the plot falls changed on 2026-11-21: the next entry.)
- **A battle has a loser; the losing defenders are pushed back** (the owner's rules, 2026-11-21;
  docs/ENGAGEMENTS.md, "The engagement", step 6). The loser is found by the first of three rules
  that tells the sides apart: (1) a side all of whose units in the battle fell loses; (2) the side
  with more units fallen loses; (3) the side that lost more HP loses (every one of its units' HP
  when the engagement began less its HP at the end: a fallen unit's all of it, a withdrawn one's
  all it had left, as its withdrawal took the place of a killing hit; heals in the battle taken
  back; a city's Sentinels, which count in this rule only, on the defender's side, until the city
  guards, units like any other, replaced them on 2026-11-30; the opening's
  defensive strikes and pre-battle damage included); none: no loser. (The first version that day
  had rule 3 alone; it let a line that wiped out wounded defenders lose.) When the defenders lost outside a city, every defender left on the plot (the
  line's survivors, those that sat out, the reserve) is pushed back to a plot next to it, the
  farthest from the attacker's plot among those it could withdraw to, a group together with its
  non-combatants; one with nowhere to go stays. The plot falls only when the defenders lost and
  none of them is left: then the launching group moves in. Otherwise nobody moves, even on a plot
  the battle emptied (the attackers lost: the next attack walks in). In a city nobody is pushed
  back, and the city falls as before when no defender is left, but only to a won battle. Before:
  there was no winner by damage, and the plot fell whenever no defender was left. Why: the
  owner's design, a battle won or lost by what each side lost. The preview and the AI's
  forecasts use the same rule (the chance to win, and the plot falls); the winner of a battle for
  the Dawn Vow is the side that did not lose. A unit that withdraws before taking damage counts
  as losing all it had, so a fast raider cannot win by chipping a stack and escaping. Save formats
  57 and 58.
- **Unit stats** (docs/UNIT_STATS.md; the owner's design, 2026-11-05). Every land unit type has a
  stat sheet (`stats`: HP, attack, defence, magic, magic defence, accuracy, evasion, crit, speed),
  and promotions name the stats they change (`stat_changes`: points and percentages). A physical
  hit is attack against defence, a spell magic against magic defence; the chance to hit is the
  hitter's accuracy less the target's evasion and the kind's, the crit chance the hitter's own.
  Roles keep their rows, home row, auto-pick place and anti-flank; their A%, Dv%, HP, speed, dodge
  and crit bonus became each unit's sheet, which reproduces the old numbers, and
  `ENGAGEMENT_MISS_PERCENT`, `_CRIT_PERCENT` and `_LARGE_HP_PERCENT` are gone. The strength outside
  land battles (ships, the rules that read strength, the AI's power estimates) is unchanged. What
  plays differently from day one: (1) a spell in a battle is the caster's magic against the
  target's magic defence, which take only the units' own percentages (no fortification, terrain,
  city, unit-combat, Homeland or Stigmata terms), and the target's resistance to the spell's damage
  type reduces it; (2) a promotion's or an effect's flat strength gives 10 points of attack or
  defence a strength point whatever the role (it was scaled by the role's percent), typed strength
  too; (3) a promotion's spell damage percentage raises magic in a battle, and its attack
  percentage no longer raises a caster's spells (Combat I gives +5% magic, not +20%); (4)
  Formation, which makes a Frontline unit a Screen, gives +10% defence and magic defence and -1
  speed (the Screen's Dv 110% and speed 3 before), its +10% now summed with the other percentages.
  Save format 15.
- **Place bonuses count on both sides of a battle** (the owner's rule, 2026-11-05;
  docs/UNIT_STATS.md). In a formation battle a defender's fortification, city defence, hills,
  feature and terrain defence also raise its attack on the blows it deals back, and an attacker's
  city, hills, feature and terrain attack against the plot also raise its defence on the blows it
  takes. In the duel each was on one strength only (the defender's on its defence, the attacker's
  on its attack). Why: both sides hit in a formation battle, and the place promotions (City Raider,
  City Garrison, Guerilla, Woodsman, Defensive) were worth about half of an always-on promotion
  when they counted one way. A missile's strike and the naval duel keep the one-sided terms.
- **The unit stats content pass** (the owner's approval, 2026-11-05; docs/UNIT_STATS.md section 7,
  docs/STATS_CONTENT.md). Every land unit's magic defence, accuracy, evasion, crit and a caster's
  magic now follow its role and kind instead of the day-one values derived from the old roles
  (HP, attack, defence and speed unchanged): magic defence a share of defence (Frontline 75%,
  casters 250%, ...), flankers EVA 15, assassins EVA 20 and CRIT 30 with their free Marksman,
  archers ACC 95, casters' magic 110% of their attack. Promotions gained battle stats: Drill I-IV
  +5 ACC and +10 CRIT, Flanking I-III +8 EVA, Marksman +10 ACC and +20 CRIT, Magic Resistance
  +75% MDEF, Hero +5 ACC, +5 CRIT and +20% MDEF, the Combat line +10% MAG (from +5%), and the
  races (Dwarves +10% DEF and MDEF, -5 EVA; Elves +5 ACC and EVA; Orcs +10% HP, -5 ACC; ...).
  Why: units of a role were clones, and the takeable promotions are balanced against each other.
  Spells outside battles keep FfH's damage bonus: a promotion's `spell_damage_modify` is its own
  key again, apart from its battle magic.
- **Sieges and Sentinels** (docs/SIEGES.md; the owner's design, 2026-11-04). A city with walls
  (Palisade, Walls, Wall of Stone: `iSentinels`) has two Sentinels, wall sections that fight in the
  defender's front row with `UNIT_SENTINEL`'s values (weak blows, 100 HP), their HP and Dv grown by
  the city's defence. They cost each side a slot (the city's defence no longer costs the attacker
  any), intercept the arrows and spells aimed down their lanes, are bombarded first by siege, give
  no XP, and count for capture: a walled city falls only when they are breached, and a walled city
  with no soldiers fights with them. A city with an enemy land unit next to it is besieged: its
  units get no heal from the city and its Sentinels do not repair (10% a turn otherwise); walls
  built under siege start breached, a conquered city's are breached. A bombard hits the Sentinels
  (its rate less the walls' bombard defence, in percent of their HP) and the soldiers (half that,
  never below half their HP), no longer the city's defence. Each kill's XP is shared equally by the
  killing side's units in the battle (it was shared by damage dealt). Save format 14. (Sentinels
  were replaced by city guards on 2026-11-30: above, "City guards replace Sentinels", and
  docs/SIEGES.md.)
- **Gifts and demands** (`crates/ffh-core/src/tribute.rs`; the owner's design, 2026-11-03). A
  deal proposed from the diplomacy screen in which the proposer only gives is a gift, one in which
  it only takes is a demand. The receiver of a gift and the payer of a demand record it with its
  value in their trade points for 30 turns (`Player::tributes`, save format 13). Gifts raise the
  receiver's relations with the giver by one per tier of value (150 points; 150 per era of the
  game until eras went, 2026-11-10; at most +3); each paid demand lowers the payer's by one, and
  the payer pays no other demand of the same player for 10 turns. An AI pays a demand when it asks no more than a tier per half of
  its own power that the demander has beyond it (the demander at 1.5 times its power or more,
  with a city within 16 plots of one of its own by land), less what it paid that player in the
  last 30 turns (ffh-ai `diplomacy::max_extorted`). Before, the AI accepted every gift with no
  effect on its attitude, and refused every demand. The AI's own one-sided deals (help to an ally,
  a vassal's offer) and those of events and loans record nothing.
- **Standing deals are cancelled as in Civ4** (2026-11-03). A deal that goes on (resources,
  gold per turn, open borders, pacts) may be cancelled by either side once
  `PEACE_TREATY_LENGTH` (10) turns have passed: the human from the diplomacy screen
  (`cancel_deal`), and an AI from twice that when it would no longer make the deal (C++
  `AI_doDiplo`: with a human, when it now dislikes them, prepares a war on them, is no longer
  pleased enough for open borders, would no longer pay a demand, or gets less than it gives, each
  side valued as its loss; with another AI, when a trade denial now applies, which ffh-core's
  rules denials make rare). Before, nothing could cancel a deal in the port: the human had no way
  to, and ffh-ai never did. A loan's payment runs with its loan.

- **City perks** (docs/SPECIALTIES.md; 2026-11-15): replaces the building-tier rolls.
  Buildings use their Standard versions. At Developing culture (index 3, 100 at Normal speed),
  every city, including the capital, offers three random eligible perks; the owner picks
  one permanent effect. Chosen entries are excluded from later offers while enough unused
  entries remain. If the eligible pool is exhausted, unused entries are offered first, with
  repeats filling the three choices. Captured cities keep their perk, which counts against
  their new owner's draws. The revised pool has 16 entries. The owner removed the seven plot-yield,
  Mobility I, free-upkeep, reliable missionary and coastal trade entries, and added typed mana
  (type rolled and disclosed with the offer) and double growth capped by happiness. Drafting grants
  one extra draft every 10 turns without unhappiness; gold rushing needs no civic. Offers and trained-unit provenance are saved (format 41); older saves
  are not converted. The building tiers themselves (their data, the 276 tier variants of the
  buildings, each city's tiers, the tier rules of the civilization buildings and the governors'
  role suitability) were removed on 2026-12-10 (the owner: "we retired all suitability, delete
  it"); play did not change, every city having been Standard since 2026-11-15.

- **Battle spells** (docs/ENGAGEMENTS.md, "Battle spells"; the owner's decisions, 2026-11-05).
  Fire II's Fireball and Air II's Maelstrom are cast only in formation battles, by their caster's
  spell actions in place of the magic bolt: fire or lightning damage (cut by the target's
  resistance) with the 50% splash on adjacent units, as the other damage spells known in battle.
  They are no longer cast on the map (FFH2: Fireball summoned a missile that struck a plot and
  died; Maelstrom did 15 lightning damage, to 30%, to the units within 2 plots). A unit with magic
  that knows a battle spell casts it in place of each attack (strikes, charges, stabs, shots,
  bombards), in every row; a healer keeps its rows. Meshabber, Mary and Auric Ascended, the
  heroes with a battle spell of their own, have a caster's magic (110% of their attack) and cast
  it in place of their strikes. The battle spell needs its religion (Ring of Flames the Ashen
  Veil's, Crown of Brilliance the Empyrean's). The Arcane Barge, a ship, keeps its Fireball as an
  ability of its class (`SPELL_FIREBALL_BARGE`, the missile); the Wonder spell still summons the
  missile it summoned (`UNIT_FIREBALL`). New spell key `battle_only`; one new spell, so saves made
  before do not load.
- **Workers under the governed civics** (docs/WORKS.md; docs/EMPIRE.md, sections 5 and 6; the
  owner's decision, 2026-11-28). Workers improve the land as in FFH2 (the cities' work crews of
  2026-11-09 to 2026-11-28 are gone: docs/WORKS.md, "History"). This game's own: under a civic with
  `governed` (City States, Aristocracy) every worker of its player (unit key `worker`: the Worker,
  the Mud Golem, the Pioneer, the Work Boat; not the Slave) is automated (`AUTOMATE_BUILD`) and its
  owner cannot take it off: adopting such a civic automates them all with one message
  (`City States: workers are automated.`), a worker gained is automated, and the owner's orders
  about its work, its moves and its automation are refused with that text (`crates/ffh-core/src/workers.rs`);
  it may still be disbanded, cast its spells, be promoted, upgraded or gifted. Leaving the civic
  changes no worker. A governed city's governor trains no Worker or Work Boat: they are the
  player's empire orders (docs/GOVERNORS.md). Soldiers build nothing, as in FFH2: the cards' builds
  (Siege Lines, Canal Locks, Wayside Shrines, Trench, the Trading Post) are workers' builds.
  Fields (the improvements marked `field`) are raided through their city, not pillaged: see the
  Raids entry above. Save format 69 (the crews' state removed).

- **The decks / True Wonders** (docs/CARDS.md, docs/EXILED_CARDS.md; save format 92):
  - **True Wonders in barbarian strongholds** (2026-12-17; replaced great-person cards, suits, and
    `SPELL_DISCOVER_CARD`). At map generation (`place_wonder_strongholds`), `(alive_civs + 2).clamp(3, 12)`
    barbarian strongholds of Tiers I, II, and III spawn across the map with garrison-locked
    defenders (`UNITAI_CITY_DEFENSE`), each housing one unique persistent True Wonder (`City::wonder`,
    drawn from the 53 active Wonders in [the roster](STRONGHOLD_WONDERS.md); 30 one-shot world spells/new-civ spawners and 20
    Tier C cards are exiled to `docs/EXILED_CARDS.md`). Any True Wonder that unlocks a National or
    World Wonder building (`wonder_building`) is pre-built directly inside its stronghold, cannot
    be built elsewhere while placed, and is always preserved on capture (firing on-acquisition
    hooks such as the site reveal from Dome of the Second Sky). Holding the city grants its wonder tech to a
    non-barbarian team; losing or razing the city revokes it (and reverts any civic gated on it). Card techs are
    never researched or traded.
    A stronghold trains only what refills the garrison it was founded with, and never the
    Acheron or Tumtum (2026-12-18, a default of the AI work, not the owner's decision; docs/CARDS.md
    section 1): as a barbarian city it had trained FfH2's barbarian list without end from turn 0.
    A stronghold changes hands only by capture (2026-12-19; docs/CARDS.md section 1). In FFH2 a
    barbarian city revolts to the civilization whose culture leads on its plot, with no garrison
    test; a stronghold never revolts, Loki's Disrupt never flips one and Hyborem's Whisper never
    gives one (the card spell Cultural Annexation, not in the data now, could not either;
    defaults of the 2026-12-19 review, on the owner's direction that a stronghold need some
    commitment: 54 of 90 strongholds taken in 24 games had needed no fight). Rantine's
    Convert City still takes one and consumes him (the owner's rule, 2026-12-19); converting any
    other barbarian city leaves him alive, as in FFH2.
    its own flag, never the civilization's world spell. Some spells are cast at a distance (a plot, city, unit, player or
    option chosen). Each card is listed in docs/CARDS.md section 5.
  - **The Armageddon deck.** FFH2's fixed Armageddon events become cards dealt face down to the
    counter's slots (10, 20, ... 90, 100) on the first turn: one card a slot, a chain's stages in
    the later slots they name. FFH2's events are cards: Blight 30, the Four Horsemen 40-50-60-70
    as one chain, Hellfire 80, Wrath 90, Apocalypse 100. They no longer all come in every game.
    A card is shown to everyone when the counter is within 5 of its slot and plays when the
    counter reaches it. FFH2's message at 10 (`EVENTTRIGGER_ARMAGEDDON`) is gone.
  - **The doom clock** (the owner's decision, 2026-11-21): the Armageddon counter also rises
    with time, by its limit spread evenly over 300 turns at Normal speed (scaled by the speed's
    `victory_delay_percent`: 201 Quick, 450 Epic, 900 Marathon), each game turn before the deck is
    checked (`doom_clock_tick`, `deck/doom.rs`). FFH2 had no timed rise: the counter moved only
    on events, and AI games reached 1-13 by turn 300 (12 games, 4 civilizations, Small map), so
    most of the deck never played. Now the clock alone brings it to 100 (the deck's ending) by
    turn 300; events bring that sooner, and only what lowers the counter puts it off. The
    counter's tooltip gives the clock's rate (`doom_clock_calc`).
    With it, only the players of the game's start raise the counter's limit
    (`GLOBAL_COUNTER_LIMIT_PER_PLAYER`, `player_init`): in FFH2 every player born later raised it
    too, which lowered the counter's percentage, and the deck's own civilizations, the Sundering's
    factions and revolts (4 civilizations alive at the start, up to 18 by turn 300) held the
    counter at 57-84 at turn 300 with the clock running.
  - **No random events.** The weighted roll for a random event each turn is gone, and with it
    every random event and quest. The triggers rules code fires (the Adaptive and Insane traits,
    lairs, Aeron's Chosen, alignment picks) still fire. Crime, which only enabled random
    events, is gone: the global and city crime, the crime of buildings, votes and events, and the
    triggers' crime thresholds (a new city no longer draws two random numbers for it).
  - **The cards' rules** (one line a card: suit, band, needs; docs/CARDS.md section 5 has their
    status and section 2 the data keys they added):
    - *Wall of the Kings* (Engineer, II, Engineering; world wonder): land units at war with the
      owner, and barbarians, end their move when they enter its borders from outside (the path
      finder knows it).
    - *Harbor Chain* (Engineer, II, Sailing; coastal building): ships at war with the city's
      owner, and barbarian ships, cannot enter the water plots next to the city.
    - *Siege Lines* (Engineer, II, Construction; worker build): only next to a city of a civ at
      war with the builder, also in that civ's land; the holder's units on it heal as in their own
      city.
    - *Powder Charge* (Engineer, III, Blasting Powder; national unit, 2): Detonate next to a city
      of a civ at war with living guards kills every guard of that city, with no battle, and uses
      the Charge up (it breached the Sentinels until 2026-11-30).
    - *Prize Courts* (Merchant, II, Sailing; national building): the owner's ships capture an
      enemy ship they defeat half the time.
    - *Hall of Judgment* (Prophet, the Order, Orders from Heaven; national building): the owner's
      conquests keep every capturable building and lose no population.
    - *Causeway* (Engineer, I, Fishing): Work Boats build a dam on a Coast plot next to land
      (the boat is used up); land units walk onto and over it, with +50% defence there; ships
      cannot enter it.
    - *Canal Locks* (Engineer, II, Engineering): Workers dig a canal on a land plot in their
      borders next to water or another canal; ships enter it unless it is in the land of a civ at
      war with them, and cannot defend there.
    - *Mountaineering* (Engineer, II, Engineering): the holder's land units enter peaks at 3 moves,
      with +50% defence and sight 3 there.
    - *Ferries* (Engineer, I, Fishing): the holder's land units cross a one-plot strait (water
      with land on two opposite sides) as land.
    - *Wheeled City* (Engineer, III, Mithril Working; building): Pack Up turns a city (not the
      capital or a holy city) into a City Caravan keeping its name, population and buildings
      (its culture, religions and stores are lost); Unpack refounds it within 12 plots of
      where it packed up. The caravan cannot fight and is destroyed when captured.
    - *Forest Paths* (Prophet, I, Way of the Forests): in the holder's borders its units cross
      forest and jungle as open ground; enemies that start their turn in such a plot there have a
      move less (never below one).
    - *Wayside Shrines* (Prophet, I, Priesthood; worker build on a route, also outside the
      borders): the holder's units on it heal as in their own city.
    - *False Colours* (Prophet, evil, II, Deception): the Masker (national unit, 2) raises false
      colours over the owner's units on its plot until their next turn; under them they may attack
      units of a civ at peace on land without a declaration (not vassals, masters, barbarians or
      crusade hosts). The war is declared at the battle, whose defenders have no fortification and
      no defensive strikes; the colours are spent by that battle.
    - *Astral Leap* (Sage, III, Pass Through the Ether; world spell at a plot): cast by a unit in
      one of your cities at a visible land plot with no unit or city of another team; the city's
      units that can enter it move there with no moves left (not an attack).
    - *Seal of Binding* (Sage, III, Strength of Will; world spell at a unit): a world unit or hero
      you see, of a civ at war with you or of the barbarians, cannot move, attack or cast for 20
      turns; it still defends.
    - *Masque of the Red Death* (Bard, evil, III, Malevolent Designs; world spell at a city): a
      city you see of a civ at war with you, of 2 or more population, loses half its population.
    - *Purchase Charter* (Merchant, III, Mercantilism; world spell at a city): buy a city of a civ
      you have met and are at peace with, within 6 plots of your borders, of 5 or less population,
      not a capital, holy city or world-wonder city, for 100 gold a population and 2 gold a hammer
      of its buildings; the owner gets the gold and -4 attitude toward you.
    - *Cultural Annexation* (Bard, II, Philosophy; world spell at a city): a foreign city, not a
      capital, within 3 plots of your borders, where your culture is at least 30% of its plot's,
      joins you as in a culture flip; the owner gets -4 attitude toward you.
    - *Transmutation Charter* (Merchant, II, Alteration; world spell at a choice): a resource on a
      plot of yours becomes another of its group (strategic, luxury or food; water for water, land
      for land).
    - *Bazaar of Wonders* (Merchant, III, Mercantilism; world spell at a city): a city of yours
      building a world wonder (not a victory wonder) completes it at once, for 3 gold a hammer it
      still needs.
    - *Call of the Faithful* (Prophet, III, Theology; world spell): the state religion's heroes
      that no player has alive join you, in its holy city if yours, else your capital.
    - *Grand Order* (Merchant, III, Guilds; world spell): each city's current unit or non-wonder
      building gets up to 10 turns of the city's production, completing it if enough.
    - *Mammon's Bargain* (Merchant, evil, II, Currency; world spell): +1500 gold and +10 to the
      Armageddon counter.
    - *Thunderhead Tower* (Sage, II, Elementalism; building): at the start of every battle at its
      city, after the morale check and the defensive strikes, each attacking unit in the rear row
      loses 30% of its max HP, less its lightning resistance, never below 1 HP.
    - *Arcane Fortress* (Sage, III, Arcane Lore; national wonder, never captured): its city's
      guards take 50% less damage from map bombards and from Bombard and Shoot in battle
      (`guard_ranged_resist`; its Sentinels until 2026-11-30).
    - *Elemental Forge* (Sage, II, Elementalism; buildings): a city builds a Fire Forge (needs
      Fire mana) or a Storm Forge (needs Air mana), not both; the units it trains deal fire or
      lightning damage with their physical attack (cut by the target's resistance) and are immune
      to that element.
    - *Living Walls* (Prophet, the Fellowship of Leaves, Way of the Forests; national building):
      its city's guards are Treant Guards (HP 90, attack 100, defence 30), still grown by the
      city's defence (until 2026-11-30 its Sentinels had the Treant's HP and attack).
    - *Templar* (Prophet, the Order, Orders from Heaven; promotion for Crusaders): at the end of
      each battle round the unit heals the nearest ally behind it 20 HP; immune to fear.
    - *Herald of Agares* (Prophet, the Ashen Veil, Malevolent Designs; one per player): a tier 4
      demon with Fear, trained in a city with the Ashen Veil.
    - *Siege Ballista* (Engineer, II, Mathematics; tier 2): Bombard Pierce from the middle and rear
      rows, combat limit 100, no collateral damage; upgrades to the Cannon.
    - *Trench* (Engineer, I, Mining; any worker, on the Fort's terrains or hills in its borders):
      the attacker of its plot has 3 fewer battle slots (the minimum still applies).
    - *Moat* (Engineer, I, Masonry; building): in the first battle at its city each game turn, the
      attacker's Strike, Charge and Stab in round 1 are spent.
    - *Siege Colossus* (Engineer, III, Machinery; one per player, tier 4, large): Bombard in round
      1, then Strike with Trample from the front, +100% damage to guards (`damage_vs_guards`); it
      bombards cities up to 2 plots away, and a city it bombards counts as besieged until its next
      turn (its guards do not heal or muster).
    - *The Unconquered City* (Bard, II, Code of Laws; building, never captured): while its city has
      never changed hands, its defenders (its guards among them) deal 50% more damage.
    - *Last Stand Hymn* (Bard, II, Drama; building): in a battle at its city, once half the
      defender's units in the battle have fallen, the rest deal double damage.
    - *Wardance* (Bard, II, Bronze Working; promotion for melee units of level 5): the unit's
      first Strike or Charge each round cleaves.
    - Map generation draws no random number for a card's improvement that never appears, so the
      cards leave the generated maps as they were.
    - *Starmetal Meteor* (Sage, II, Astronomy; world spell at a plot): a land plot you see within
      6 plots of your borders, not a peak, with no city, improvement, or unit or resource you see,
      loses its feature and gains Mithril.
    - *Anointed Champion* (Bard, II, Arete; world spell at a unit): a unit of yours that can fight,
      not a hero or a summon, becomes a hero and gains the experience for two more promotions.
    - *Legacy of Kings* (Bard, II, Philosophy; world spell at a choice): your leader gains one of
      the ten common traits it lacks, for good (the Adaptive and Insane swaps keep it).
    - *Evoker* (Sage, II, Sorcery; promotion, casters of level 4): its damage spells deal 50% more;
      it casts no charm, hex or heal.
    - *Abjurer* (Sage, II, Alteration; promotion, casters of level 4): while it is on the field the
      enemy's hexes (Madness and Gravity Well included) do not reach its side, and the enemy's
      charms end at the start of rounds 2 and 3.
    - *Spellsword* (Sage, II, Alteration; six promotions, melee units of level 3, one each): its
      first strike each round is its spell, cast with half its attack as its magic.
    - *Gravity Well* (Sage, II, Alteration; promotion, casters with Earth I): in the line when the
      battle starts, it turns the enemy's charges into strikes for the battle.
    - *The Whisperer* (Prophet, the Octopus Overlords, Message from the Deep; national unit, 2):
      in round 1 the enemy unit with the highest attack hits its own side.
    - *Halo* (Prophet, the Empyrean, Honor; promotion, disciples of level 3): once a battle its
      heal brings back the first of its side to fall, at 25% HP.
    - *Spellbreaker* (Sage, II, Alteration; promotion, melee units of level 2): +100% damage to
      summoned units and illusions; its hits end the target's charms and the effect of its
      dispellable promotions for the battle.
    - *Contingency* (Sage, II, Sorcery; two promotions for mages, one held at a time, spent when it
      fires): Strike (a defending mage casts its damage spell before round 1) or Recall (a killing
      hit sends the mage to its capital with 1 HP).
    - *Battlemage* (Sage, III, Arcane Lore; promotion, mages of level 5): its damage spells hit the
      whole target row, and from the front row it casts as many spells as from its best row.
    - *Lullaby of Ceridwen* (Bard, II, Philosophy; the Lutist, national unit, 2): its hex makes each
      enemy unit in the enemy's rearmost row in use skip its next action.
    - *Illusory Host* (Bard, III, Strength of Will; the Host Illusionist): its first spell action
      puts 4 illusory soldiers in its side's free cells; they do not act, die to any spell's hit and
      exist only in the battle.
    - *Familiars* (Sage, I, Mysticism; national unit, 4): bound to the highest-level caster in its
      stack, it takes the first spell or shot aimed at that caster in battle; the caster gains 1
      XP a turn while they share a plot.
    - *Homunculus Vats* (Sage, I, Alteration; national building): trains the Homunculus (national,
      3), which takes one of 18 promotions each teaching one sphere I battle spell.
    - A charm or hex aimed at the "rear" lands on the side's rearmost row in use; a unit holds at
      most one battle-spell promotion and one strike-spell promotion.
    - **Civilizations born mid-game** (docs/CARDS.md section 6): a card's new civilization gets a
      new player slot (`Game::add_player_slot`: no card waits for a free one), knows its founder's techs but the
      cards, and is its founder's vassal (under No Vassal States, or with a founder that is a
      vassal, it signs open borders and a defensive pact instead). No other war or peace is forced:
      its leanings are attitude modifiers. Like every civilization it is at war with the
      barbarians on both sides.
    - *The Patrian Awakening* (Sage, III, Arcane Lore; world spell): the Patrians, two cities (the
      first beside the Remnants of Patria when no civilization owns them), Mage Guilds in every
      city, casters trained at level 3 with Channeling II; the Archon leads them; +4 toward the
      caster.
    - *Founding of the Dawn Knights* (Prophet, the Order, good, Righteousness; world spell): a good
      order of two cities with four Dawn Knights (Paladin strength, its own uncapped class) and the
      Grand Master; its units heal fully after a battle won against evil civilizations; +4 toward
      good civilizations.
    - *The Fey Court Awakens* (Prophet, the Fellowship of Leaves, Commune with Nature; world spell):
      the Fey Court in the largest unclaimed forest, with Satyrs, Fawns, Treants and the Erlking;
      its units have +50% defence and +2 first strikes in forest.
    - *The Condottieri Free State* (Merchant, III, Mercantilism; world spell): the Free Companies,
      with 6 Mercenaries, 1000 gold and the Captain-General; they have +100% gold and buy units at
      2 gold a hammer left under any civic.
    - *Free City Charter* (Engineer, II, Construction; world spell at a city): one of your cities
      other than the capital becomes the Free City of its name, an independent civilization (not a
      vassal) with your land units in it, a Wall of Stone, a full guard squad of Wall Guards at
      once and one more each turn (3 Sentinels until 2026-11-30), and +50% defence for the units
      fighting in it; +4 toward you.
    - *Mirror Colony* (Sage, III, Pass Through the Ether; world spell): two cities of yours on the
      largest unclaimed region; a Mirror Gate in your capital and the first of them, through which
      a land unit steps between your gate cities that hold no enemy unit (its moves spent).
    - **The AI's attitude counts the rules' attitude modifiers** (`ai_attitude_extra`, at half: FFH's
      4 is about a step, the AI's step is 2): the Infernal Pact's +4 toward its founder and the
      cards' modifiers now change what the AI thinks.
    - *Pioneers* (Engineer, I, Crafting; national unit, 4): a worker with three times the work rate;
      captured, it becomes a Worker.
    - *Gold Standard* (Merchant, III, Mercantilism; Economy civic): its player buys units at 2 gold a
      hammer left with the gold hurry, under any Labor civic (the Condottieri's rate); -20%
      research.
    - *Beast Market* (Merchant, I, Hunting; building): the city trains Bears (75), Lions (50) and
      Tigers (75).
    - *Admiralty* (Merchant, II, Sailing; national building, water cities) and *Academy of War*
      (Bard, II, Military Strategy; national building): ships, or land units, trained there start
      with 5 experience.
    - *Elemental Foundry* (Sage, II, Elementalism; national building): trains Air, Earth, Fire and
      Water Elementals at 300 where its owner has that mana, one of each, then at 500%.
    - *Magocracy* is a Government civic available with Sorcery alone. Its adopter gains
      +10% research in all cities. Arcane units cost 50% less and other units cost 25% more.
      Format 94 credited the research bonus once for existing adopters in format 93 saves.
      Magocracy no longer appears in strongholds.
      Loading a save with the former Wonder removes the Wonder and its team unlock but
      preserves the city, its garrison, and the saved technology indices. Rulers using
      Magocracy keep it with Sorcery and return to Despotism otherwise.
    - *Golems of the Earthmother* (Prophet, the Runes of Kilmorph, Mithril Working): the Mithril
      Golem needs no Armageddon counter and costs 600.
    - *Trading Post* (Merchant, II, Trade; worker build): only outside every border, 3 plots or more
      from every city; its plot and the land plots around it are its builder's territory whatever
      the culture, until it is pillaged.
    - *Font of Rebirth* (Prophet, II, Priesthood, not drawn by evil players; building): the first
      time a land unit of its owner would die in a battle within 3 plots, it is carried to the city
      at 10% HP instead; a second death is final.
    - *Spire of the Archmagi* (Sage, II, Sorcery; national building): each unit trained there takes
      one sphere I promotion it can acquire, its owner's choice.
    - *Mana Grafting* was removed when mana resources became fixed (see above).
    - *Stoicism* (Sage, II, Philosophy; Cultural Values civic): war weariness causes no unhappiness;
      -15% culture.
    - *Maponos's Cradle* (Prophet, I, Agriculture; national building): +2 food, and every 20 turns a
      free Settler (a Worker when no city site is free within 10 plots).
    - *Agares's Well* (Prophet, evil, II, Way of the Wicked; national building): its owner picks one
      of 17 mana resources for the city; +3 to the Armageddon counter when built.
    - *Paymaster* (Merchant, III, Guilds; national unit, 1): Buy Out takes an adjacent enemy unit
      (not a hero or a world unit) for three times its hammer cost in gold.
    - *Muster* (Bard, II, Military Strategy; a process): 1 experience per 30 hammers, spread over the
      city's units.
    - *Sing the Stones* (Bard, II, Drama; world spell): every City Ruins your team has seen within
      3 plots of your borders, where you could found a city, becomes a city of yours of size 3.
    - *Dragon's Oath* (Bard, III, Animal Mastery; world spell): Sylvarith, a dragon of your own (one
      in the world, large, 180 HP, 150/120, Drifa's movement, Breath Fire, no Fear), joins you in
      your capital; it can be called again once it is dead.
    - *Call the Leviathan* (Prophet, the Octopus Overlords, Message from the Deep; world spell at a
      coastal city): the Leviathan comes, or a Kraken while a Leviathan lives.
    - *Judgment of Junil* (Prophet, good, II, Orders from Heaven; world spell at a player): a war
      with the civilization named ends, and a 20-turn truce holds: neither can declare war on the
      other or its vassals, defensive pacts, vassals and votes cannot start it, and their units
      are not enemies.
    - *Earthshaper's Decree* (Engineer, III, Machinery; world spell): every unimproved land plot you
      own gets the Workers' best improvement there that keeps its feature and resource (one that
      connects its resource first).
    - *The Second Sky* (Sage, I, Calendar; national wonder): when built, your team sees every plot
      with a mana resource, a unique feature, a lair or a goody hut; recon units trained there have
      +1 sight.
    - *The Plagiarist's Lens* (Sage, III, Arcane Lore; world spell at a choice): your team learns a
      card a civilization you have met knows; each civilization that knows it gets -2 attitude
      toward you, for good.
    - *Weather Engine* (Engineer, III, Machinery; ritual, 300, repeatable): each completion leaves a
      charge, spent on Blizzard (no healing, a move less), Storm (Shoot and Bombard deal half
      damage) or Fog (no Shoot in round 1; units hidden from afar) over 5 plots around a plot within
      10 of the city, for this turn and the next 5.
    - *Tidecall of Danalin* (Prophet, II, Message from the Deep; ritual, 150, coastal cities):
      its charge turns a flat land plot within 3 plots of the city, next to water, into Coast.
    - *Pillar of Dawn* (Prophet, the Empyrean, Righteousness; ritual, 500, each completion costs
      twice the last): for 10 turns your units within 5 plots of the city heal fully each turn.
    - *Rite of the Necropolis* (Prophet, III, Malevolent Designs, not drawn by good players; world
      spell): the Necropolis rises on the three City Ruins nearest the caster's capital, three cities
      of size 2 with Walls and Pyre Zombies, led by the Lich-Prince; +4 toward the caster, -4 toward
      good civilizations, not a vassal. The living units killed in a land battle on its land rise as
      its Pyre Zombies.
    - *Wake the Hill Clans* (Engineer, I, Mining; world spell): two cities on a hill site with 6
      unowned hills or peaks around it, with Hill Giants and Thrumm; the caster's vassal; +1
      production on its plots on hills.
    - *The Usurper's Crown* (Bard, III, Rage; world spell at a player): a civilization of 8 or more
      cities loses the third of them farthest from its capital to a usurper of its own civilization
      (with their buildings and garrisons) led by a hero; +4 toward the caster, -6 toward the
      parent.
    - *Oath of Fealty* (Merchant, II, Code of Laws; world spell at a player): a civilization at war
      with the caster, of a third of its power or less, makes peace and becomes its vassal.
    - *Call the Aifon* (Merchant, II, Sailing; world spell): two cities on an ocean coast of the
      largest unowned region; the Deep Mother (a Kraken) leads them, and their land units walk on
      water; the caster's vassal.
    - **Civilizations born without a founder** (the Armageddon cards below) know every tech that at
      least half the civilizations' teams know, and are played by the AI.
    - *Sanctified Steel* (Prophet, II, Priesthood; building): the melee, beast and disciple units
      its city trains have Demon Slaying and Undead Slaying.
    - *Shieldbearer* (Engineer, II, Bronze Working; promotion, melee units of level 3): in the front
      row it takes the shots, stones and damage spells aimed down its lanes, at 50% less damage.
    - *Fire Arrows* (Engineer, I, Archery; promotion, archers): +100% damage to guards
      (`damage_vs_guards`; until 2026-11-30 its shots also hit the standing Sentinels first).
    - *War Drums* (Bard, I, Festivals; the War Drummer, national unit, 2): while it fights, its side
      is immune to fear and has +1 speed in round 1.
    - *Leviathan Harpoons* (Merchant, II, Optics; promotion, ships): double naval damage against sea
      beasts and the largest ships; its ship captures the Kraken and the Leviathan it defeats.
    - *Runeguard* (Engineer, II, Construction; national unit, 4): in battle immune to spell damage,
      charms and hexes.
    - *Witch-Hunter* (Prophet, II, Priesthood; national unit, 3): a stabber with +100% damage to
      adepts and disciples, which it attacks first; immune to hexes.
    - *Gryphon Riders* (Bard, II, Animal Handling; national unit, 4, needs a Stable): flying, it
      cannot end a turn over water, and its charge works as in the open on any ground.
    - *The Gilded Legion* (Merchant, III, Mercantilism; national building): its city chooses a
      civilization it has met and trains that civilization's units at 150% cost.
    - *Cairn Golem* (Engineer, I, Masonry; national unit, 3): Raise the Cairn turns it into a
      permanent Cairn on a hill: +75% defence for the defender in battles there (+50% and a
      Sentinel until 2026-11-30), sight
      3 for units on it.
    - *Automatons* (Engineer, III, Mithril Working; national unit, 6): not alive (immune to fear),
      immune to charms and hexes in battle, no experience, healing only in a city with a Forge.
    - *Bastion* (Engineer, III, Machinery; one per player, cannot attack): when its plot is
      attacked, its side's units have +50% defence (`battle_defender_defense`; two more Sentinels
      at +100% HP and defence until 2026-11-30).
    - *Lantern of Lugus* (Prophet, good, I, Ancient Chants; the Dawnbringer, national unit, 2): an archer whose shots deal holy damage; it sees invisible units within 2
      plots.
    - *Orrery of Ceridwen* (Sage, II, Astronomy; world wonder): its city has +2 research per 10
      points of the Armageddon counter, and its owner sees the next two Armageddon cards before
      they are revealed.
  - **The Armageddon cards** (the counter's slot; each is dealt to its slot or not, docs/CARDS.md
    section 4). A card that brings barbarians is dealt again under No Barbarians. The Lairs
    Deepen, The Second Sun, The Twilight of the Gods, The Gathering and The Godless Age were cut
    by the owner (2026-11-08).
    - *The Wild Awakens* (20): every lair spawns three of its units at once (Barrow, Bear Den,
      Goblin Fort, Hellfire, Lion Den, Ruins), unless another civilization's unit stands on it.
    - *The Sea Recedes* (30): a stretch of sea named at the reveal (the open coast within 7 plots
      of the coast plot with the most of it, at least 10 plots); its unimproved Coast outside city
      radii becomes Grassland, its sea resources go, its ships move to the nearest water.
    - *Volcanic Spring* (40): a hill within 3 plots of each of the six largest cities, named at
      the reveal, becomes flat land with a Volcano; within 1 plot of it units lose half their max
      HP, improvements (not permanent ones) are destroyed and cities lose 2 population; the plots
      next to it give +1 food from then on.
    - *Werewolf Moon* (40): three barbarian Ravenous Werewolves next to each civilization's
      largest city; every barbarian Wolf and Wolf Pack becomes a Greater Werewolf.
    - *The Blade Returns* (50): if no Godslayer is in the world, it appears on the unowned land
      plot farthest from any city, guarded by four barbarian Greater Werewolves.
    - *The Sky Falls* (80): the ten largest cities lose 2 population (never below 1), and the units
      in them half their max HP; in each, half of the land plots of its work radius (rounded
      down; not the city's plot, peaks, water, other cities or Crater) become Crater, a new
      terrain (2026-11-08): hills with no improvement, feature or resource (routes stay), no
      yields; no improvement can be built on it (mines neither) and no city works it.
    - *The Long Night* (100, lasting): -1 food on every plot; units heal each turn only in cities.
    - *The Scaled Kingdom* (30): a new civilization of lizardmen rises in the largest unowned region
      of jungle and marsh: three cities and the Slitherking; its units move through jungle and marsh
      as open ground with +50% defence there; -2 toward the civilizations near its cities.
    - *The Brood* (30, then 50): a Spider Nest, a lair of Baby Spiders, appears in each of the three
      largest unowned forest regions; at 50 each nest still standing becomes a city of the Brood,
      with Giant Spiders (60 hammers for it) and the Spider Queen.
    - *The Falling of the Wings* (60; replaces the Court of Mammon, 2026-12-05): the Scorched Host,
      Bhall's fallen seraphim (evil), descends on the best free site within 4 plots of the borders
      of the civilization holding the most holy cities (ties: most cities of its state religion,
      then largest population), without a founder: a size-3 walled capital surrounded by Flames
      (+5 Armageddon counter), Sariel (flying Fire-affinity hero), two Cinder Angels (replaces
      Champion; requires Iron Working, no Iron; upgrades at level 4 to flying cleaving Ashen Seraphs
      replacing Berserker, national limit 4), two Longbowmen, a Settler, a Worker, and 200 gold. Its
      leader is Iconoclast (agnostic, +100% pillaging gold, -50% upgrade cost) and Charismatic; its
      land units bear Bhall's Brand (Fire immune, +15 Fire attack, +35% vs. Demons). Normal city
      growth (no Fallow or Manes; the Infernals keep all evil-dead Manes). The Pyre spawns
      `max(1, pop / 3)` Cinder Angels in its capital whenever any city is razed (+1 if razed by the
      Host, +1 per holy city) and 1 Cinder Angel whenever the Host kills a non-summoned Demon or
      Angel; pillaging, winning a field battle, or razing a city ignites Flames; its cities purge
      every religion (+1 Cinder Angel and +2 counter per purged or razed holy city). Mutual -6
      attitude with the Infernals and the Mercurians, -4 toward Good civilizations, and +2 with the
      Clan of Embers.
    - *The Sundering* (90, sharing the slot with Wrath; the owner's design, 2026-11-08): every
      civilization with more than 3 cities and a capital (not the Sheaim, the Infernals, the
      barbarians or crusade Hosts) loses the quarter of its cities farthest from its capital
      (rounded down, at least one; ties to the lower city id). They secede as a new faction of the
      same civilization type, released as the Usurper's Crown releases (buildings, culture, land
      garrisons; heroes stay), the most populous its capital, named "<civilization> of <capital>".
      Its leader is drawn from the available preferred minor leaders of its civilization
      (`preferred_breakaway`, the owner's decision, 2026-11-15), before unused major or legacy
      minor leaders. Each of the 21 original civilizations has ten preferred minor leaders.
      Each has personal traits, an alignment, a backstory and a portrait.
      Availability checks do not draw RNG, and a leader ever in play is not reused.
      Generic city revolts, Sovereign City and colonial releases use the same preference;
      their new faction takes its chosen leader's alignment. The Usurper's Crown keeps its
      dedicated civilization and hero. The definitions in `cards/zz_minor_leaders.jsonc` and
      `cards/zzz_minor_leaders.jsonc` append the minor leaders in order and preserve earlier indices.
      Saves from before this addition can load when their leader list is an exact prefix of
      the current list and every other data fingerprint matches; no state-layout change.
      A civilization with no free
      leader does not split (so the card-born civilizations never do). The faction knows its
      parent's techs (not its cards), has met who its parent has met, is nobody's vassal and at
      peace (a Barbarian-trait leader's at peace with the barbarians too), with -4 attitude
      between it and its parent both ways. The AI plays it. Part of its parent's army
      defects to it (2026-11-15, the owner's decision, replacing a grant of new units): land combat
      units nearest its capital, up to the seceded share of the parent's cities times the parent's
      military strength, not heroes, not a city's last unit, never leaving it stronger than its
      parent. Played only when a civilization splits.
    - **The Infernal Pact is FFH2's again** (2026-11-08): the first team to learn it brings the
      Infernals whatever the Armageddon deck did (batch B8 had made them come once a game, by the
      Pact or the card). Whoever brings them, they do not learn their patron's cards.

**Balance** (after `classic-1`, each the owner's decision)

- **Unit roles in engagements** (2026-11-06; the owner's target: every unit of every tier has a
  place in some lineup and every formation has one that beats it; docs/UNIT_ROLES.md, which lists
  every value). New battle levers in the rules (docs/ENGAGEMENTS.md): attack patterns per row
  (volley, pierce, sweep, cleave, trample; a sweeping heal heals a row), damage against and
  resistance to unit combats as damage multipliers (`damage_vs`, `resist_vs`, and against large
  units and walls), flat armor and armor piercing, pursuit (no withdrawal from its hits), a unit's own
  heal power, target preference, damage by round; and the auto formation places two large units
  side by side in a row of 4 lanes (it left the second a row back, and a fourth out). The unit values
  that use them, tuned in the balance lab: archers and longbowmen against melee (longbowmen also
  against mounted, in volleys), mounted raiders against back-line units, hunters, rangers and
  crossbowmen against mounted, Formation +50% damage to and -50% from mounted (free on the
  Phalanx, now the Guard: attack 90, defence 130, armor), the Champion and Immortal as armored
  lines, trampling chariots and knights, cleaving berserkers that grow stronger each round,
  piercing bolts and faster casters with a ward against arrows, sweeping heals and stronger healers,
  siege engines against walls and large units, assassins and marksmen that go for casters and
  healers first. Costs: Chariot 120 to 100, War Elephant 90 to 100, Horse Archer 120 to 150, Ranger
  150 to 120. Defines: `ENGAGEMENT_HILLS_ATTACKER_PERCENT` 75 to 85, `ENGAGEMENT_BOLT_PERCENT` 60
  to 80, new `ENGAGEMENT_VOLLEY_PERCENT`, `_PIERCE_`, `_SWEEP_`, `_CLEAVE_`, `_TRAMPLE_`. The AI
  values the new promotion keys (Formation's) when it promotes.

- **Sphere spells in battle** (2026-11-06; the owner's request: adepts that matter in a battle, and
  battle spells beyond Fire II; docs/ENGAGEMENTS.md, "Battle spells", lists them). 25 new spells,
  cast only in formation battles: every sphere I gives an adept one (Firebolt, Shock, Wave,
  Thornlash, Flare and Grave Touch deal damage; Life's Mend heals; the other eleven are charms on
  the caster's side or hexes on the enemy's, for the battle: Quicken, Keen Edge, Hold the Line,
  Tremor, Shadow Veil, Battle Hymn, Wild Edge, Corrode, Daze, Ward, Chill), and seven spheres II
  give a mage a stronger one (Tidal Surge, Sunburst, Death Grip, Frost Lance, Stone Ward, Bramble
  Snare, Healing Light). A caster casts each charm it knows with its first spell actions, then its
  damage spell, or its heal when an ally is hurt by half the heal; its damage spell is the one with
  the most output (power times its pattern's extra targets), then the most damage. The map spells
  that only dealt damage are battle spells now, as Maelstrom: Entropy III's Wither, Mary's
  Contagion, the Empyrean's Crown of Brilliance (no longer cast on the map). The magic bolt is back
  at 60% (`ENGAGEMENT_BOLT_PERCENT`, 80 since the unit roles). New spell keys `battle_power`,
  `battle_pattern`, `battle_heal`, `battle_charm`; new spells, so saves made before do not load.
  The AI counts a caster with any battle spell (a charm or heal too) as one that marches with the
  army.

- **Sphere III in battle; Wonder's roll** (2026-11-06; the owner's request; docs/ENGAGEMENTS.md,
  "Battle spells"). Each sphere III gives an archmage a battle spell: 15 new battle-only spells
  (Firestorm, Chain Lightning, Deluge, Solar Wrath, Finger of Death, Wrath of the Wild; Restoration,
  a heal; Surge, Runeblades, Aegis, Quake, Nightfall, Exaltation, Confusion, Disjunction, charms and
  hexes on a whole side), Snowfall a battle power and splash of its own (still a map spell), and
  Wither a hex on the enemy side in place of its damage. Chaos III's Wonder, still a map spell,
  is a caster's damage spell in a battle before any other: each cast rolls one of 10 outcomes by
  weight (strong damage, a heal, charms and hexes on a side; one in 18 a backfire, one in 18
  nothing), new battle-only spells known by no unit. A caster casts no charm of a lower sphere
  tier than its damage spell (an archmage with Firestorm skips Hold the Line), the highest sphere
  first, and none in the battle's last round (it cast every one in id order, in any round). New spell
  key `battle_wonder`; new spells, so saves made before do not load.

- **Buff spells that pay** (2026-11-06; the owner's request: whether casters do better without
  knowing a buff spell; docs/UNIT_ROLES.md, section 9). In the spells lab, Battle Hymn and Tremor
  barely paid, and Mend, Healing Light, Restoration, Bramble Snare and Nightfall did not pay or
  cost next to Fire's damage spell. Now: Battle Hymn own side +5% damage and +10 accuracy (+20
  accuracy); Tremor +5% taken and -2 speed (-1); Chill +5% taken; Bramble Snare +15% taken (+10);
  Nightfall also -10% taken; Mend 68 (60), Healing Light 80 (70), Restoration 130 (110). Every
  charm, hex and heal now pays, with its sphere alone and next to Fire.

- **Recon units fight from any row** (2026-11-06; the Ogre Battle 64 Valkyrie pattern; this game's
  engagement combat, docs/ENGAGEMENTS.md, not FFH2's). The 20 recon unit types that do not stab
  (the Scout, Hunter, Ranger, Beastmaster and their kin; the assassins with Marksman keep their
  stabs) strike twice from the front row, as before, and shoot once from the middle and once from
  the rear (they struck once from each: a strike reaches the front enemy of a lane, a shot its
  backmost unit). They prefer the middle row, then the front, then the rear (`engage_row_order`):
  with room the auto formation puts them in the middle, behind the line, where they shoot at the
  enemy's archers, casters and siege. Their kind is now a shot, so Formation no longer makes them
  anti-flanking, and the auto formation takes them among the shooters. Stat sheets unchanged.
  The AI needs nothing new: its formations are the auto formation.

- **A national unit's limit is a price** (2026-11-06; `NATIONAL_UNIT_OVER_LIMIT_COST_PERCENT` in
  `rules_defines.jsonc`, a new unit class key `hard_limit`). FFH2's national classes (most
  tier-4 units, 4 per player each) stopped at the limit; now the limit is how many a player trains at
  the normal cost, and each one past it costs 500% (`player_get_production_needed_unit`; the
  units alive count, so a unit still in production costs 500% once others of its class are
  finished, and fewer alive bring the normal cost back). Upgrading into such a class pays the
  same price (the upgrade's gold follows the production cost). Meant as a sink for late-game
  production that is not more economy: rich cities turn spare hammers into army quality instead of
  every building and half their worth in gold. The price does not climb past 500%, so the sink
  never runs out. The casters' classes keep FFH2's limit (`hard_limit`: the Archmage, the Druid and
  the seven High Priests, units that start with Channeling): one more caster is more spells a
  turn, which no battle slot limits. World units (heroes) are unchanged. The AI trains one with
  spare production (docs/AI.md, "Production", step 11). Measured on seeds 3-8 (4 AIs, small map,
  500 turns): on master no civilization held more than 4 of a national class; with the price, a
  civ held 1-10 national units past the old limit at the end of every game (the Bannor of seed 7
  11 Paladins and 7 Berserkers), all after turn 400, when tier 4 arrives in these games.

- **The Summoner trait makes summons much stronger** (superseded 2026-12-08: it doubles a
  caster's summons instead, "Spells without micromanagement" above) (2026-11-05; `traits.jsonc`, a new trait key
  `summon_promotion`). Every unit a spell of a Summoner leader's units summons (temporary or
  lasting, a puppet too) gets the new `PROMOTION_SUMMONERS_BOND`: +50% HP, attack, defence, magic
  and magic defence. FFH2's Summoner gave its summons a turn more (`iSummonDuration` 1) and its
  adepts the Summoner promotion (their summons with Combat I), and FFH2's Python gave a Summoner's
  Wonder creatures and Hall of Mirrors copies more turns (2 for 1; 5 for 3, by tier); none of that
  is the trait's now (the Summoner promotion stays a hero's): those creatures and copies get the
  Bond too. Keelyn, Tebryn, Os-Gabella and Hyborem have it (and
  Malchavic, who leads no civilization). One new promotion: saves made before do not load.

- **A caster's summons fight in its battles, not on the map** (2026-11-09, the owner's decisions of
  2026-11-05; docs/ENGAGEMENTS.md, "Summons"). The temporary summon spells (`SpellInfo::battle_summon`,
  derived: a temporary land unit that can fight, not a missile: Summon Air, Earth, Fire, Ice and
  Water Elemental, Aurealis, Balor, Djinn, Einherjar, Mistform, Pit Beast, Sand Lion, Spectre and
  Wraith, Create Puppet and Loki's) are no longer cast on the map. Every committed unit that knows
  one calls its strongest into each battle it fights, on either side (twice with Twincast), within
  `ENGAGEMENT_SUMMON_EXTRA_SLOTS` (2) slots a side beyond its committed units (since 2026-12-08:
  in the squad's free places, "Spells without micromanagement" above), in free cells near
  its caster; the summon is a real unit made as the spell made it (summon perks, copied promotions,
  the Summoner's Bond) and leaves the game after the battle, before the result (a plot whose last
  defenders were summons falls). It shares no battle XP. FFH2's summons lasted a turn on the map
  and attacked or covered the stack there. Lasting summons (Raise Skeleton, Summon Tiger and
  Treant, Graft Flesh, the Kraken), missiles (Breathe Fire, the Barge's Fireball), the Floating Eye,
  Sever, Wonder's creatures and Hall of Mirrors stay as they were.
- **A unit created on a kill fights on in the battle** (2026-11-09, the owner's decision of
  2026-11-05). `UnitCreateFromCombat` (the Air Elemental's Lightning Elemental, Ars's Wraith, the
  werewolves' and the Wolf Pack's) is rolled in the battle on the kill (`Engagement create`, the
  same chance), and the unit enters the field in a free cell near its creator (up to two a creator
  and battle); with no room it is made after the battle, as before. A unit a summon created leaves
  with it after the battle; one a unit of the map created stays.
- **Extension I and II are gone** (2026-11-09; `promotions.jsonc`, Loki's free promotion). Their
  only effect was their caster's summons' moves on the map (Mobility I and II), and summons no longer
  move on the map. Save format 22.

- **The palace gives +3 production instead of +1** (all 21 civilization palaces, `buildings.jsonc`;
  2026-11-01). Meant to speed up the early game without a second starting settler. Measured on
  seeds 1-24 (6 AIs, standard map, 300 turns) against the old palace: production +46% at turn 25;
  cities per civ 2.2 -> 2.7 at turn 100, 5.1 -> 6.1 at turn 200 and 7.0 -> 7.35 at turn 300;
  population +13% and FFH2 score +10% at turn 300. The AI spends the early hammers on units before
  settlers, so cities at turn 50 barely move (1.01 -> 1.06). Wars are more frequent (2.8 -> 4.0
  per game) and cities taken from other civs about double (3.2 -> 6.25 per game). Two starting
  settlers were also tried and reached about the same end state. They brought barbarian cities from
  turn 1 (`createBarbarianCities` starts once civs average two cities), and civs lost 21 cities to
  barbarians by turn 100 instead of 12.
- **Unique features double research on a tech** (2026-11-05). Each of the 17 unique features names
  a tech (`tech_research_bonus`, `tech_research_percent: 100` in `improvements.jsonc`). While the
  feature is inside the borders of a living member of a team, that team's players research the tech
  at double rate (`player_calculate_research_modifier` multiplies its modifier by 2, so commerce
  research and overflow on it count double; lump grants such as a Great Sage's are not affected).
  The cost is unchanged. It is checked every turn, so the bonus follows the tile when it changes
  hands, and progress is kept. Bonuses on one tech do not add up (the largest counts). Meant to
  make the features worth long-term planning and border fights; the techs are medium to large and
  form paths. Yggdrasil: Commune with Nature; Tomb of Sucellus: Divine Essence; Mirror of Heaven:
  Theology; Seven Pines: Religious Law; Standing Stones: Mithril Working; Guardian of Pristin
  Pass: Engineering; Broken Sepulcher: Malevolent Designs; Pyre of the Seraphic: Fanaticism;
  Odio's Prison: Rage; Letum Frigus: Sorcery; Maenalus: Arcane Lore; Bradeline's Well: Strength
  of Will; Maelstrom: Pass Through the Ether; Ring of Carcer: Astronomy; Dragon Bones: Animal
  Mastery; Remnants of Patria: Taxation; Pool of Tears: Medicine. The AI compares techs by research
  left at the rate it gets (`tech_plan::effective_left`) and values city sites with an unclaimed
  feature in reach a quarter higher per feature (`sites::research_feature_bonus`).
- **No eras** (the owner's decision, 2026-11-10: "era" is purged from the game, and later-era
  starts with it; save format 31). FFH2 had three progress eras (Ancient, Classical, Medieval)
  whose growth, train, construct, create, research, build, improvement and great-people
  percents were all 100 and whose barbarian, animal and goody gates were never set, plus seven
  religion eras (ERA_RUNE ... ERA_COUN) that Civ4 used for city art: adopting a state religion
  overwrote the player's era with one of them (`onBeginPlayerTurn`), so every rule that read the
  era as progress jumped when a civilization took a religion (the gift tier, revolt strength,
  the card band, the AI handicap's per-era factors). Gone: `EraInfo` and `eras.jsonc`,
  `EraType`, `Player::current_era`, `Game::current_era`, `GameSetup::era` / `start_era` and
  every era key of the data (techs' `era`, buildings' `free_start_era` / `max_start_era`,
  `STANDARD_ERA`, the handicaps' `ai_per_era_modifier`, the trigger texts' era column, the era
  text keys); the 100% multiplications; everything a later start granted (free techs below the
  start era, starting gold, defense units, free population and buildings, the start turn, the
  "starting" religion and corporation techs, the later eras' advanced-start points); the
  new-game screen's Era, `ffh --era`, `ffh-stress`'s era matrix, `ffh-play soak --era`. A
  new-game request that still sends `era` is accepted and the key ignored. What replaced each use:
  - **Gift tier:** a flat 150 trade points per tier (`tribute::GIFT_TIER`).
  - **Revolt strength:** +1 per adjacent plot the culture's owner holds (was era + 1).
  - **The handicap's per-era AI factor:** deleted (0 at every difficulty).
  - **Anarchy:** the first era's 50% is `ANARCHY_LENGTH_PERCENT` (rules_defines.jsonc);
    **advanced start:** the first era's 600 points are `ADVANCED_START_POINTS`.
  - **Cards:** each card's band (1-3, its old era) is `band` in its card file; the deck deals
    from the lowest band that still holds cards of the suit (after the alignment filters), with
    the same single draw: the deck is dealt in band order, whatever the player's progress.
  - **Tech score** (the score's knowledge share): a tech's base research cost / 100, at least 1
    (was era + 1).
  - **Bonus value** (`AI_baseBonusVal`, used by found values): the era-distance scaling of the
    units, buildings and projects a resource enables is deleted.
  - **`canBuild`'s `bTestEra`** (always false in the rules) is gone; with `test_visible` a build
    whose tech is unknown passes (it used to fail two eras ahead).
  - **The AI** (ffh-ai): the leader's early tech hints and animal training buildings stop at
    `research::LATE_GAME_TECHS` (36) known techs, cards not counted, where the Medieval techs
    began in AI games (6 seeds, standard settings, before the change: median 37); advanced
    start's improvement target and the Plagiarist's Lens pick use no era (the Lens takes the
    highest card band). The C++ AI benchmark (ffh-cppai) reads `defs::tech_stage` (0, 1, 2 at
    5 and 36 known techs) where it read the player's era; its terms that were constant in the
    first three eras are dropped.
  - Start normalization's "city trade tech no later than the start era" filter is dropped: no
    bonus it affected is a normalize bonus or yields food.
- **36 game options removed** (the owner's request, 2026-11-10: no switch without a reason to
  exist; save format 32). Each was off in every game; its option-off behaviour is now the rule and
  its option-on branch is deleted, with its entry in `game_options.jsonc`, its text keys and its
  `GameOptionType` member (`tools/gen_enums.py` `REMOVED_MEMBERS`).
  - **Read by nothing in the rules or this game's AI:** Aggressive AI, Living World
    (DOUBLE_EVENTS), New Random Seed on Reload, Adventure Mode and the twenty world-builder
    scenario flags (WB_AGAINST_THE_GREY ... WB_LOAD_SCREEN; scenarios are out of scope). The one
    read, WB_THE_SPLINTERED_COURT in the Parith event's trigger, is taken as off.
  - **Scenario-only, never offered on the new-game screen:** No Projects, No Healing for Humans,
    No Inflation, No Maintenance, No War Weariness, Always Open Borders, Always Raze.
  - **Locked or meaningless here:** Lock Modified Assets (its admin-password draws in
    `CvGame::init`), Choose Religions (PICK_RELIGION, locked off by FFH's `CvGame::isOption`; with
    it went the controller's `choose_religion`, ffh-play's religion decision and the tech help's
    "a Religion"), Random Personalities (locked off likewise; its personality draw in
    `CvPlayer::init` is gone).
  - **AI rule exemptions:** AI No Building Requirements and AI No Minimum Levels: the AI plays by
    the rules a human does (a unit with a minimum level is never trained; barbarians still skip
    the prerequisite building of a unit).
- **No "No Hyborem or Basium" option** (the owner's decision, 2026-12-08: it added nothing;
  save format 89). `GAMEOPTION_NO_HYBOREM_OR_BASIUM` (FFH2's "Compact Enforced") is gone: the
  Infernals and the Mercurians can always enter the game (the Infernal Pact, the Mercurian Gate,
  Hyborem at 75), and the Armageddon ending always has Infernals to hold Carcosa.
- **No advanced start, no espionage** (the owner's request, 2026-11-10: no switch without a
  reason to exist; save format 32). A default game plays as before.
  - **`GAMEOPTION_ADVANCED_START` is gone**, and the advanced-start subsystem with it: no game
    could use it (`ffh-play` refused it: there is no advanced-start interface). Gone: the
    point economy (`CvPlayer::doAdvancedStartAction` and the unit, city, population, culture,
    building, improvement, route, tech and visibility costs), `AdvancedStartAction`,
    `Player::advanced_start_points`, `GameSetup::num_advanced_start_points`,
    `CvGame::isInAdvancedStart`, the forced peace of `initDiplomacy`, the advanced-start branches
    of `initFreeUnits`, `doHolyCity`, city founding (Creative's free border pop), `canResearch`,
    `countOwnedBonuses`, `verifyAlive` and `AI_foundValue`, and the AI's `advanced_start.rs`.
    Left in the data, unread by the rules: the `ADVANCED_START_*` defines (but
    `ADVANCED_START_CITY_COST` and `ADVANCED_START_POPULATION_COST`, which still price a
    settler's extra cost), the handicaps' and world sizes' point modifiers, and the units',
    buildings', improvements', routes', techs' and features' advanced-start costs.
  - **`GAMEOPTION_NO_ESPIONAGE` is gone**, its "on" behaviour unconditional, and the espionage
    code with it: FFH2 locked the option on (`CvGame::isOption`), so no game ever had
    espionage. What stays is what the option did: the espionage commerce slot exists (arrays
    keep four commerces) but its slider is held at 0 and its rate counts as culture
    (`getCommerceRate`); culture levels cost `NO_ESPIONAGE_CULTURE_LEVEL_MODIFIER` more; spies
    and units with espionage points cannot be trained, given as a tech's free unit or set as a
    great-people rate; an event that gives espionage points (or takes them from another player)
    cannot happen. Gone: espionage points (spending weights, accumulation, the points against
    each team and ever earned, the history), the missions (`canDoEspionageMission`, their
    costs and effects, `canSpiesEnterBorders`, the spy destroy/bribe checks), infiltrate and
    espionage unit missions, spy interception, counterespionage, the cities' espionage
    visibility, espionage unhappiness and espionage defense. The spy-flagged units' BtS
    actions (sabotage, destroy, steal plans) are not this option's and stay (no unit in the
    data is a spy). Left in the data, unread by the rules: `espionage_missions.jsonc` (one
    mission), the `ESPIONAGE_*` defines and `USE_SPIES_NO_ENTER_BORDERS`, the buildings'
    espionage defense, the leaders' espionage weight; the events' and units' espionage points
    are still read (to refuse them).
- **Inspiration replaces the doctrines** (2026-12-05; `player/inspiration.rs`, the `INSPIRATION_*`
  defines in `rules_defines.jsonc`, the keyword `KEYWORD_INSPIRED`). The doctrines (research paths,
  2026-11-09 to 2026-12-05) had each player commit, in practice on turn 1, to one of seven paths
  whose techs it then researched 100% faster for the rest of the game; a civilization's path was
  known before the map was seen (the Doviello always went Steel). The owner's direction
  (2026-12-05): the best strategy is to be worked out again through the game, not decided on turn
  1. The rule now:
  - Windows: the first opens 25 turns into the game, each lasts 50 turns (`INSPIRATION_FIRST_TURN`,
    `INSPIRATION_WINDOW_TURNS`, scaled by the game speed's `growth_percent`, as the crusades'
    turn counts are). When one opens, each living civilization with a city draws its own 3
    Inspired techs (`INSPIRATION_COUNT`) with the game's random numbers, at the start of its turn.
  - An Inspired tech and every unknown tech still needed to reach it (its chain) research
    `INSPIRATION_PERCENT` (100) percent faster until the next window; with a unique feature's
    bonus on the same tech both apply, multiplied. A tech whose alternative prerequisites are all
    unknown has all of them in the chain; once one is known the others leave it. Research done is
    kept when a window closes. There is nothing to choose: the player decides which sprint to
    run, if any.
  - What can be drawn: an unknown tech the player can ever research, not a religion's tech (one
    that founds a religion or needs a state religion) and with none in its chain (the religions
    stay a race of their own), and not one of the player's Inspired techs of the window before.
    Two techs of one draw share no direct prerequisite (known or not) and no tech of their
    chains, so neither is on the way to the other. No branches: what a draw offers is sized by
    the research left on the way to each tech, so a deep tech comes up once its prerequisites
    are known and a shallow one otherwise.
  - The draw prefers techs whose way costs `INSPIRATION_BAND_MIN_PERCENT` to
    `INSPIRATION_BAND_MAX_PERCENT` (15-45) of a window's turns of the player's total commerce at
    the Inspired rate (total commerce averaged over its last 10 turns, so the sliders on the turn
    of the draw change nothing); it takes the others, nearest the band first, only when the band
    holds too few compatible techs. A draw can hold fewer than 3 techs when nothing else fits.

  The owner's decisions (2026-12-05): per player; 3 techs; turn 25, then every 50 turns; a tech
  and its prerequisite chain; no branches, sizes by the research left; no two with the same
  prerequisite; a different three each window. My defaults, open to the owner: the
  15-45% band and its commerce measure, the speed scaling, the exclusion of religion techs and of
  chains through one, that "the same prerequisite" counts known prerequisites too, and that only
  the last window's drawn techs (not their chains) are barred from the next draw. The tech tree
  keeps the seven bands as layout only (`tech_lanes.jsonc`, the paths' old lists; no rule). The AI has
  no step of its own for it yet; its research score counts the faster research (docs/AI.md,
  "Inspiration"). The human sees the draw in the turn report, the top bar and the tech tree (docs/HUMAN.md).
  Saves: format 85 (`Player::inspired`, `inspired_window`, `inspired_before`).
- **Prerequisites changed** (2026-11-09, made for the doctrines and kept): Divine Essence needs
  Theology and Fanaticism (was Theology and Mithril Working, which put 16,000 beakers of Steel
  before Faith's last tech) and Animal Mastery needs Feral Bond alone (was also Iron Working).
- **A withdrawing unit never enters another team's city** (2026-11-09,
  `unit_withdrawl_to_nearest_valid_plot`). In FFH2 a unit pushed off its plot (an enemy unit
  arriving there) could step into an adjacent empty enemy city and take it. A city being founded
  next to a goody hut met it: its culture claimed the hut, the hut gave a unit on a plot held by a
  barbarian, and the barbarian, pushed off, took the half-built city (a crash: seed 16, 5 civs,
  small map, with the research paths, since replaced by Inspiration, off). The unit now withdraws elsewhere, or dies when it has
  nowhere else to go.
- **The Skirmisher, an early national unit** (added 2026-11-06; **removed 2026-11-29**, superseded
  by the tier-1 roots, `docs/EARLY_UNITS.md`, "Tier-1 roots"). `UNITCLASS_SKIRMISHER` and
  `UNIT_SKIRMISHER` were an early national archer (2 per player at 50 hammers, then 500%) added
  before the archer, arcane and disciple lines had tier-1 roots. The two AI fixes introduced with it
  remain for all national units: unit choice weighs a national unit at the over-limit price once its
  units alive and in production fill the limit, and a settler's escort is never one (`docs/AI.md`,
  "Production" and "Settlers and escorts"). The Slinger continues to use its sprite asset
  (`unit_skirmisher.png`).

**Container order and path finding**

- **Per-owner object lists iterate in creation order.** C++ keeps units, cities, selection groups
  and plot groups (and deals and areas) in `FFreeListTrashArray`s, which iterate in slot order and
  reuse freed slots LIFO; after deletions the two orders differ. This changes only the order of
  RNG draws across a player's cities/units (e.g. the `CvPlayer::doTurn` city loop, unit and group
  turn loops, Python `getUnitList` loops, disband draws) and first-match tie-breaks among equal
  values (`CvCity::updateTradeRoutes`, `killGoldenAgeUnits`). No player-visible rule changes, so
  slot order is deliberately not emulated. Ids are never reused.
- **Diplomatic vote containers** do reproduce the C++ ids and slot order (`doVoteResults` order);
  a new vote takes the highest free slot, which differs from the C++ free list only if a vote
  waits an extra turn and two votes are added in one later turn. `clearSecretaryGeneral` reads
  uninitialized data in C++; the port uses id 0.
- **Path finding** re-implements the exe's closed-source `FAStar` as the A* Explorer algorithm
  over the DLL's own callbacks. Its tie-breaking is deterministic but cannot match the exe: lowest
  total cost first, ties to the most recently opened node, children in `DirectionType` order;
  finders with NULL callbacks cost 1 per step with a `stepDistance`/0 heuristic (only
  reachability and the closed set are used). Details in the `path.rs` module comment.

**No rules caches written by reads** (2026-10-28: C++ fidelity is no longer a goal in itself; `&self`
now means read-only, so a read can never change a later result or the save bytes)

- **Every path search is fresh.** C++ `FAStar`'s `bReuse` continued the previous search tree
  (not refreshed when the game changed), and `CvSelectionGroup::getPathFirstPlot` /
  `getPathEndTurnPlot` read "the last path generated by any group" back from the global finder.
  Here a group search returns its path (`Game::group_find_path` -> `GroupPath`), and the
  finders are scratch storage, not saved. Results can differ from a reused search only in ties
  between equal-cost paths. `CvPlayer::countUnimprovedBonuses` floods the border finder once
  instead of searching per plot (same answers).
- **`AI_baseBonusVal` is computed when asked** (C++ cached it per player until the next
  `AI_updateBonusValue`, each turn, so a value could lag behind the player's cities and techs, and
  the first read in a turn decided what later reads saw). Feeds `AI_foundValue` (start plots,
  barbarian cities, the AI's sites).
- **City ranks are computed when asked** (`findPopulationRank`, `findBaseYieldRateRank`,
  `findYieldRateRank`, `findCommerceRateRank`; C++ cached them in `mutable` members cleared by
  `invalidate*RankCache`, and a cache could be stale). They feed `getLargestCityHappiness` and
  the great-person city choice. Save format 3.

**Add and remove are symmetric** (2026-10-28; `crates/ffh-core/tests/add_remove.rs` adds and
removes every promotion and building and compares the saves)

- **A building's Armageddon-counter and magic-resistance effects are undone when it goes**
  (`iModifyGlobalCounter`, `iGlobalResistModify`, `iGlobalResistEnemyModify`). C++ applied them
  again on removal, so a captured or destroyed wonder (Tower of Alteration, the counter wonders)
  doubled its effect instead of ending it.
- **A radius building's city goes back to its own radius when the building goes** (3 for a full
  Kuriotates city, else 2); C++ set 2.
- **A city whose radius shrinks stops working the plots outside it.** C++ compared the radii after
  assigning the new one, so its loop never ran and the city kept citizens on plots it no longer had.

**Unreachable content removed** (2026-10-28): the 138 random-event callbacks of
CvRandomEventInterface.py that no FFH2 XML references (stock BtS events: Gold Rush, Influenza,
the Crusade, Blessed Sea, Holy Mountain, Tsunami, ...) were ported and are now deleted; the rules
could never run them.
- **`getCombatOdds`** uses IEEE single precision with the same operations as the source types; the
  original ran on the x87 FPU, so rounding at a 0.5/1000 edge could differ in rare cases (it only
  feeds AI pillage decisions and the combat log).

**Decisions that were popups or AI calls**

- **Controller decisions.** Every C++ AI decision and human popup that rules code waits on goes
  through `Controller` for every player: random-event choices (`choose_event`), diplomatic votes
  and elections (`diplo_vote`, `choose_election`), research and free techs, production,
  conquered cities, trade acceptance (`consider_offer`). Event texts are stored as English
  templates; messages go to the game log.
- **`getTradeDenial`**: the rules-based denials (war/peace feasibility of vassal and surrender
  deals, peace or war with a third team) are ported; the C++ AI's own judgement (attitude, worst
  enemy, valuations, power, victory threats) reads as no denial. Whether an AI accepts a deal is
  `Controller::consider_offer`.
- **Headless.** No active player: mission timers stay 0 and combat is always quick (no
  animation delay); "active player" UI branches never run.
- **Team attitude value** (`CvTeamAI::AI_getAttitudeVal`, used to pick the worst enemy) averages
  the controller's `AttitudeType` (0-4) instead of the C++ raw attitude score.
- **Barbarian city founding unit**: C++ asks `CvCityAI::AI_bestUnitAI(UNITAI_CITY_DEFENSE)`
  (then ATTACK) for the free units of a new barbarian city; the port uses the city's conscript
  unit, the same stand-in FfH itself uses in `CvPlot::setOwner`.
- **Barbarian slot**: the exe (not the DLL) gives it `BARBARIAN_CIVILIZATION` /
  `BARBARIAN_LEADER` and an AI slot status; `GameSetup::standard` does the same.

**AI policy and AI bookkeeping not run by the rules**

- **AI-only Python restrictions are AI policy, not rules.** FFH2's CvGameUtils
  `cannotTrain`, `cannotConstruct`, `cannotCreate`, `cannotResearch` and `canBuild`
  contain `if not pPlayer.isHuman(): ...` branches that stop *AI* players from
  building/researching certain things (e.g. more than one scout, airships, religion
  techs the leader dislikes; in `canBuild`: no forts, no farms under Fallow, workshops need
  Guilds, no cottages under Aristocracy, no windmills under Arete). These encode the old AI's
  build policy, so they are not rules (`py_can_build` always answers -1); `ffh-ai` applies the
  `canBuild` bans itself except for the retired Aristocracy cottage ban. All branches that
  apply to every player are ported.
- **World spells have the same requirements for every player** (user decision, 2026-10-18).
  FFH2's `req*` functions of 20 of the 21 world spells (`CvSpellInterface.py`) add AI-only
  conditions under `if pPlayer.isHuman() == False:` -- Stasis, Legends, Rally, River of Blood and
  Gifts of Nantosuelta at 5 cities, Warcry at war with 25 units, Veil of Night at peace with 25,
  Wild Hunt at war with 20, Into the Mist at 40 units, Sanctuary, March of the Trees and Divine
  Retribution at war with two teams, Raging Seas at war with a fleet worth more than 10 (since 2026-11-11 the AI casts the reworked spell at war with a civilization), Ardor at
  5 great people, Revelry at 25 population, Religious Fervor with 5 cities of the state religion,
  For the Horde with 60 barbarian units, Mother Lode at 10 mines (the spell is gone since 2026-11-11), Arcane Lacuna with 7 typed mana
  bonuses on the map, Worldbreak at an Armageddon counter of 50. They are the old AI's timing for
  its once-a-game spell, not rules: the port drops them from the rules, and ffh-ai applies the
  same conditions as its default timing (`world_spells::ready`), so the move alone changes no AI
  game. Hyborem's Whisper had none.
- **A spell's `bAllowAI` is the AIs' to apply** (user decision, 2026-10-27). C++ `CvUnit::canCast`
  refuses a spell without `bAllowAI` (57 of the 267) to every AI player. That is the old AI's
  policy -- spells it could not value -- not a rule, so `unit_can_cast` no longer checks it: the
  rule is the same for every player. Each AI applies it: ffh-ai's generic casting keeps such
  spells out (`casting::castable_spells`) and casts only those it has logic for (Arena Battle,
  Sacrifice Altar, Wane, Kidnap: `ffh-ai/src/unflagged.rs`); the C++ AI port keeps C++'s check
  (`ffh-cppai`, `ai_can_cast`). With the other 53 kept out, no AI game changes until a spell's
  logic is added.
- **AI-only branches in the other spells' requirements are kept** (for now). Unlike CvGameUtils,
  the `isHuman() == False` checks in the other CvSpellInterface `req*` functions are ported as
  written: they decide whether a spell is castable at all for AI players. They are AI policy like
  the world spells' (docs/AI_ONLY_RULES.md, with every other AI-only branch of the rules).
- **`CustomFunctions.warScript`/`dogpile`** (AI war declarations called from
  `onBeginPlayerTurn` for AI players) are AI behaviour and are replaced by the new
  AI's diplomacy.
- **Omitted AI calls** (marked `// AI:` in the code): `AI_doFavoriteReligion` is ported
  (`player_ai_do_favorite_religion`) but not run from `doTurn`, so `favorite_religion` stays unset
  and `canConvert`'s AI-only favorite-religion restriction never applies; `AI_nowHasTech`
  (re-choose production after a tech) is omitted; the AI spell casting before `groupAttack`
  (`AI_DirectDamageCast`, `AI_SummonCast`, `AI_BuffCast`) is omitted from the rules (ffh-ai casts
  before its own attacks: `magic::before_attack`, docs/AI.md "Spellcasting"); `CvUnit::found`'s
  `isUnitAllowedPermDefense` conversion (CvUnitAI bookkeeping) is omitted. The rules call
  `Controller::hook` (`AiHook`) where C++ made these calls (`PlayerTurnSephi`, `NowHasTech`,
  `GroupAttackSpells`, ...): ffh-ai does nothing there; the C++ AI benchmark (ffh-cppai) runs
  them, so in its games `favorite_religion` is set.

**Game score (user decision: the score measures relative success)**

- **The score is a share of the world, not FFH2's `calculateScore`** (details, rationale and the
  held-out evidence: `docs/SCORE.md`). A civ's score is the average of its shares of the world's
  people (city sizes), land (owned land plots) and knowledge (its team's tech score, research cost / 100 per
  tech (era + 1 until 2026-11-10), counted once per team and split among the members by
  population), in basis points:
  alive civs always sum to 10000 and score at least 1 (largest-remainder rounding); dead players
  and barbarians score 0. A vassal keeps half of its people and land and its master's leader gets
  the rest (a total-conserving version of `getPopScore`/`getLandScore`'s half credit). Integer
  only (`Game::world_scores`, `game/turn.rs`). FFH2's formula is kept only as
  `player_legacy_score` for tools; no rule reads it. The final/victory variants of
  `getScoreComponent` (Hall of Fame, replays: not ported) were removed. Save format 2.
  Player-visible effects:
  - **Time victory** goes to the team with the largest share of the world at max turns (a tie
    still means no winner). In the 26 time-victory games of the score dataset the winner changed
    in 10.
  - **Score victory**: `target_score` is in basis points of the world (5000 = half); 0 = off.
  - **Scored land follows a plot that turns between water and land** (2026-11-21): a plot owned
    long enough to count for the score enters scored land when it becomes land and leaves it when
    it sinks (`plot_set_plot_type_with`). `CvPlot::setPlotType` changed only the total land, so a
    scored water plot made land was subtracted, when its owner lost it, from scored land it had
    never been added to, and a sunk one stayed counted.
  - **Ranks** (`updateScore`, ties to the higher index) follow the new score, and with them
    Ascension's Godslayer target, the switch-civs random event (rank 1 human) and the Cut Losers,
    High to Low and Flexible Difficulty challenge options.
  - **Barbarian-trait war** (a human Barbarian-trait civ at 1.5x the rank-1 player's score):
    identical up to turn 100, somewhat more frequent mid-game (a player leads the runner-up by
    1.5x in 6/11/11/14% of snapshots at turns 150/200/300/500, against 3/8/6/11% with FFH2's
    score).
  - The score is also marked dirty when land plots, vassals or team membership change (FFH2's
    score only read the lagged land score).

**Small differences**

- **Players are added mid-game without a limit** (the owner's decision, 2026-11-08). FFH2 sizes
  its player arrays at 35 civ slots, and a civilization that appears mid-game (`addPlayerAdvanced`:
  the Infernal Pact, the Mercurian Gate, `formEmpire`'s events; BtS colonies) needs a slot no
  civilization has used, else nothing happens (the colony recycles a dead player's). Here such a
  civilization, a card's civilization and a crusade Host each get a new slot
  (`Game::add_player_slot`, docs/ARCHITECTURE.md): none of them fails or is withheld for lack of
  a slot (the Split City and Sovereign City events, the cards' "Needs a free player slot", a
  crusade that found no Host slot), a colony never takes over a dead civilization's slot, and the
  barbarians still move last in a turn.

- **No civilization trains another's unique units** (user decision: an FFH2 bug). FFH2's
  `canTrain` checks a unit with `UpgradeCiv` (the Kuriotates Centaurs, the Clan of Embers' Ogres,
  Goblins and Wolf Riders, the Calabim Vampires and Brujah, the Infernal Balor) only against that
  civilization's line, so any city could train them; FFH2's city screen and AI never asked, since
  they walk the city civilization's unit per class. `city_can_train` now admits such a unit only
  as the city's (or its owner's) civilization's unit for its class, like every other unit.
  `canUpgrade` is unchanged, so a unit with `UpgradeCiv` still upgrades along its civilization's
  line in anyone's hands (a captured Centaur to a Centaur Archer), as `UpgradeCiv` intends.
- **`deleteCity` clears the plots' working-city references** to the dead city (C++ leaves them,
  but `getWorkingCity()` then returns NULL, which is equivalent).
- **Python `getUnitPlayerID`** (CustomFunctions) finds any unit by id; the original only found
  units whose per-player slot was below the unit count, so some lair events silently failed.
- **Unspecified C++ evaluation order** (two RNG draws in one expression) follows MSVC x86:
  call arguments right to left, binary operands left to right (see CLAUDE.md).
- **`convert` never makes a unit its own transport.** `initUnit` places a new unit before its free
  promotions, so the Kuriotates Airship (a land unit that flies by its free Flying promotion, with
  room for land units) made by upgrading a Frigate at sea boards that Frigate; `convert` then hands
  the Frigate's cargo, the Airship included, to the Airship, which in FFH2 becomes its own
  transport (`isHiddenNationality` then recurses without end; FFH2's AI never got there, as
  `cannotTrain` keeps AI players from Airships, but a human could). The port takes the new unit
  off the unit it replaces first: the Airship stays on the water plot with the Frigate's cargo.
- **A unit dies once.** FFH2's `onUnitKilled` gifts the Infernals two Manes when a unit of the
  Council of Esus, the Ashen Veil or the Octopus Overlords (or with Death I or Entropy I) dies,
  and the Mercurians an Angel for a unit of the Empyrean, the Order or the Runes of Kilmorph (or
  their own); each rises in a random city of theirs. When that is the city the unit dies in (one
  that changed hands with an enemy unit inside: `CvPlot::setOwner` kills it there), the newcomer
  captures the dying unit (`setXY`), which kills it again: FFH2 runs that kill in full, its event
  included (more Manes, which capture it again; each gift comes at 100 - 3 x civilizations alive
  percent, so with few civilizations left this goes hundreds deep), and the outer kills then go on
  with the deleted unit. In the port a kill of a unit whose own death event is running does
  nothing: the event gifts its units once, and the unit dies in the first kill, captured if the
  newcomer captured it (`Game::dying`). Seed 8210 with the Calabim forced and their spellcasting
  off panicked on the deleted unit at turn 495: a city flipped to the Infernals by culture with an
  Ashen Veil worker inside.

**Crusades and allied loans (docs/CRUSADE.md; a ruleset flag, off by default, until 2026-11-05:
the owner's decision made them part of every game, the AI-only ones too)**

- Not FFH2: crusade Hosts (temporary AI players that own lent units and fight one war) take a
  player slot of their own (a freed Host slot, else a new one: `Game::add_player_slot`), a passed
  `VOTE_FORCE_WAR` calls the voting members to pledge forces instead of declaring war for them
  ("dedicate or defy": refusing defies the resolution at the deadline), lending declares war on the
  target, lent units earn their lender contribution when they kill or die, and dissolution drafts
  the Host's cities and gold by contribution. Allied loans are small, agreed, time-limited crusades,
  priced freely by the rest of the deal (an ongoing payment runs as long as the loan). Save
  formats 11 and 12; 16 removed the flag (`CrusadeRules::enabled`).

**Bookkeeping that went wrong** (2026-11-09, a code review; each a counter or event C++ got wrong
that no player chooses):

- **A civilization born mid-game waits for its turn** (Infernals, Mercurians, `formEmpire`, the
  cards' civilizations, crusade Hosts): C++ `setAlive` starts a turn when none is active, which in a
  sequential game is the case during `doTurn` and every player's end-of-turn processing, so the
  newborn (and the players after it, the barbarians included) played that game turn twice.
- **A unit killed by spell damage dies once** (`doDamage`): C++ killed it again after
  `changeDamage` had, reporting `onUnitKilled` twice (two Manes, Angels, Soul Forge production...).
- **Razing or capturing a city undoes its Armageddon-counter buildings once**: `CvCity::kill`
  subtracted them on top of the building removal, which undoes them since "Add and remove are
  symmetric".
- **An abandoned unit** (state-religion units, Hard-limited classes) leaves the team and player unit
  class counts and the extra unit cost once; C++ took it off twice, so a civ could later build past
  a class limit.
- **City-radius counts follow the radius**: a city whose radius grows or shrinks (Kuriotates
  cities, radius buildings) updates the counts of the plots that enter or leave it, and a shrinking
  city hands the plots that leave its radius back to their best city. C++ left the counts, so a
  radius-3 city that died took 15 plots below zero for good (they no longer counted as in any city's
  radius), and the plots stayed worked by the city that lost them.
- **Losing hidden nationality** moves a blockade only for a blockading ship (C++ updated the counts
  for any ship, leaving -1 on every peaceful team's water in range, which cancelled a later blockade).
- **A summon made in a vassal's land** does not lower the owner's count of units outside its
  borders (C++ tested only the plot's team, unlike `setXY`, so the count drifted down).
- **A unit sent to a capital that does not exist stays where it is** (Escape, Wonder's teleport,
  Kidnap, the Amurite and Malakim pilgrimage events): the Python sent it to (-1, -1), off the map,
  and its next turn failed.
- **Stoicism and war weariness**: a war weariness ended while Stoicism hid it is cleared, instead of coming back when Stoicism ends.
- **Crusade Hosts are not counted as civilizations** in the domination land threshold, the
  domination population runner-up and the barbarians' free-tech rate (docs/CRUSADE.md said so).
- **A player added to an existing team counts once** in its member count (Mercurians,
  `formEmpire` with a team): C++ counted it twice. The count feeds the trade rules'
  one-member test (it also divided the vassal cities in maintenance, removed below).
- **Vassals cost their master nothing** (the owner's decision, 2026-11-24): a vassal's cities no
  longer count in the master's number-of-cities maintenance (BTS added them, divided among the
  master team's members, capped by the handicap's maximum). The vassal-states pedia says so.
- **Governors' military need** counts a war with a rival whose city is near, not any war (every
  civ is at war with the barbarians, so every nearby rival read as a war).
- **An army disbanding into a city that is lost** becomes an army again (it stayed "disbanding"
  for good).

**Human play (ffh-play; docs/PLAY_DESIGN.md §10)**

- Leaders have lines for each civilization they speak to (`data/text/barks.md`, new writing, not
  FFH2's), mixed with FFH2's own diplomacy lines; the new-game screen's "Vanilla experience" keeps
  FFH2's alone. Presentation only.

- Human popups whose rules answer can be deferred are answered at the next control point, as in
  C++: production, events, diplomatic votes, elections (ffh-core keeps the secretary's selection
  until the human answers `election`), the research popup.
- Free tech and keep/raze/disband are answered during the rules call that raises them (C++ shows
  the free tech popup later; keep/raze is immediate there too).
- A conquered city's question (keep, raze, return it to its liberation player, form or give it to
  a vassal: `ConqueredCityQuestion`) and the disband popup are separate decisions.
- Commands are applied only when no human group is busy; the exe's automatic end of turn (when
  nothing is left to move) is not ported: the human ends the turn.
- Automated and FfH AI-controlled human units are moved by the advisor AI
  (`Controller::update_automated_group`, ffh-ai `automation.rs`); FfH's `AUTOMATE_TERRAFORMING`
  is not ported: such a group skips its turn.

## Porting conventions (historical reference)

Mirroring the C++ is no longer a goal (the owner's decision, 2026-10-28): echoing the C++ closely
was the method for the initial port, which is complete (zero `todo!()` macros remain in `crates/`).
Restructure ported code, its C++-shaped APIs, and its quirks whenever that makes present code or
future changes more correct or clearer (the `// C++ quirk:` notes and C++ names in doc comments are
a map of where the code came from, not a constraint). The conventions below describe how the ported
codebase is laid out and how to inspect the original FFH2 reference sources when needed.

### Reference source (read-only, NOT in this repo)

`tools/fetch-reference.sh [REF_DIR]` clones the pinned sources (default `/home/user/ref`):

- `<REF_DIR>/ffh2/CvGameCoreDLL/*.cpp|h` -- FFH2 0.41 DLL source
- `<REF_DIR>/ffh2/Assets/python/**` -- FFH2 rules Python (spells, events, ...)
- `<REF_DIR>/ffh2/Assets/XML/**` -- original XML (schemas: `*Schema.xml`)

When checking original FFH2 behaviour, read the C++/Python directly -- never rely on memory.

### Naming conventions (C++ -> Rust, `ffh-data`)

- Each `CvFooInfo` is `FooInfo`; table `data.foos: IdxVec<FooType, FooInfo>`.
- Field name = C++ getter name without `get`/`is`, snake_case:
  `getPrereqAndTech()` -> `prereq_and_tech`, `isAnimal()` -> `animal`,
  `getYieldChange(i)` -> `yield_change` (an array).
- C++ `int` holding an enum/type with -1 = none -> `Option<XType>`.
- Dense per-type arrays (`m_piFoo` sized `GC.getNumXInfos()`) -> `IdxVec<XType, T>`.
  2D arrays -> `IdxVec<XType, [i32; YieldType::NUM]>` or nested `IdxVec`/`Vec`.
- Yields -> `[i32; YieldType::NUM]` (3), commerces -> `[i32; CommerceType::NUM]` (4).
- Python callback strings (`PyResult`, `PyRequirement`, ...) -> `String`.
- Hard-coded C++ enum values are consts: `UnitAIType::UNITAI_ATTACK`,
  `DomainType::DOMAIN_LAND`, `YieldType::YIELD_FOOD` (see `enums.rs`, generated).
- Global defines: `data.defines.max_hit_points` (generated `defines_gen.rs`; one
  field per define, lowercase name). Text defines listed in C++ `SetPostGlobalsGlobalDefines` are
  resolved type indices (i32, -1 = none; other text defines read as -1) -- convert with `opt_from_i32`.
- Type names hard-coded in C++/Python: `data.t::<PromotionType>("PROMOTION_HERO")`
  (panics if unknown) or `data.ty::<T>(..)` (Option). Cache in hot paths.
- Data files (`data/json/*.jsonc`, docs/DATA.md) are read by `Rd` (`crates/ffh-data/src/registry.rs`),
  one method per kind of value, each with the default an absent key takes: `rd.int_or("key", def)`
  (`GetChildXmlValByName`), `rd.rf::<XType>("key")` (a type name: `FindInInfoClass`),
  `rd.pairs_int::<XType>("key", def)` (`SetVariableListTagPair`; also `pairs_bool`, `pairs_string`,
  `pairs_ref`), `rd.yields("key")`, `rd.commerces("key")`, `rd.ref_list_fixed`. A key is the Civ4
  tag without its `i`/`b`/`f` prefix, in snake_case (`iCombatDefense` -> `combat_defense`). Absent
  ints default to 0 unless `int_or(key, d)` is used. Loading warns about unread keys.

### Rules engine conventions (`ffh-core`)

`Game` (`game.rs`) owns all state: `d: &'static GameData`, `setup` (CvInitCore),
`map` (CvMap: plots + areas), `players`/`teams` (`IdxVec<PlayerId|TeamId, _>`, sized
to this game), slabs `units`/`cities`/`groups`/`plot_groups`/`deals`
(global, keyed by never-reused ids; per-owner id lists live on `Player`),
`soren_rand`/`map_rand` (`CvRandom`), `log`, `controllers`, plus CvGame's own members.

- Methods of class `CvFoo` are `impl Game` methods named `<foo>_<method>` taking the object id
  first: `CvUnit::canMoveInto(pPlot, bAttack)` ->
  `fn unit_can_move_into(&self, u: UnitId, plot: PlotIdx, attack: bool) -> bool`.
  Prefixes: `unit_` (`UnitId`), `city_` (`CityId`), `player_` (`PlayerId`), `team_` (`TeamId`),
  `plot_` (`PlotIdx`), `group_` (`GroupId`), `area_` (`AreaId`), `plot_group_` (`PlotGroupId`),
  `deal_` (`DealId`), `map_` (`CvMap`), none for `CvGame`. C++ `const` -> `&self`, else `&mut self`.
- Trivial getters/setters (`return m_iFoo;`, `m_iFoo = iNewValue;` with no side effects) are fields
  (`self.units[u].damage`), not methods. Anything with logic, clamping, or side effects is a method.
- Struct fields: `m_iFooBar` -> `foo_bar: i32`; `m_bFoo` -> `foo: bool`; enum members ->
  `Option<XType>` (or `XType` if never NONE); `m_paiFoo` dense by X -> `IdxVec<XType, i32>`;
  per-player/per-team arrays -> `IdxVec<PlayerId|TeamId, T>`; `IDInfo` -> `Option<UnitId|CityId>`;
  `CLinkList<IDInfo>` -> `Vec<UnitId>` (ordered); coordinates stay `x: i32, y: i32`.
- Pointers: `CvPlot*` -> `PlotIdx`/`Option<PlotIdx>`, `CvUnit*` -> `UnitId`/`Option<UnitId>`,
  `CvCity*` -> `CityId`/`Option<CityId>`, `CvArea*` -> `AreaId`, `CvSelectionGroup*` -> `GroupId`.
- Globals: `GET_PLAYER(e)` -> `self.players[e]`; `GET_TEAM(t)` -> `self.teams[t]`;
  `GC.getMapINLINE().plotINLINE(x, y)` -> `self.map.plot_xy(x, y)` (Option, wraps);
  `GC.getXInfo(e)` -> `self.d.xs[e]`; `GC.getDefineINT("X")` -> `self.d.defines.x`;
  `getSorenRandNum(n, "s")` -> `self.soren_rand_num(n, "s")`; `MAX_PLAYERS` loops ->
  `self.player_ids()`; `BARBARIAN_PLAYER` -> `self.barbarian_player()`.
- Iterating a player's units/cities/groups while mutating: clone the id list first
  (`for u in self.players[p].units.clone()`), and re-check `self.units.contains(u)`
  if the loop body can destroy units.
- AI calls inside rules code:
  * decisions (`AI_conquerCity`, `AI_chooseResearch`, `AI_chooseEvent`, ...) ->
    `self.controller(p).<method>(self, ..)` (`controller.rs`);
  * AI bookkeeping state read/written by rules (memory counts, war plans, war success,
    contact counters, unit AI type, group flag, mission AI) -> plain fields;
  * citizen assignment (`AI_assignWorkingPlots`, etc.) -> `self.city_assign_working_plots(c)` in
    `governor.rs`;
  * other AI (`AI_*Value`, `AI_update`, `AI_doTurn`, auto-cast...) -> omitted (`// AI: <call>`).
- Python callbacks (`CvEventReporter::*`, `PyResult`/`PyRequirement` spells, `CvGameUtils` hooks)
  live in `crate::ffh::*`.
- UI/graphics/sound/network -> omitted (messages may go to `self.log.msg(turn, Some(p), || text)`).
  `GC.getGameINLINE().getActivePlayer()` -> `self.active_player` (`None` headless);
  `gDLL->GetAutorun()` -> `self.autorun`.
- `CvPlayerAI::AI_getAttitude` -> `self.player_ai_get_attitude(p, other, forced)`.
- `CvPlayerAI::AI_foundValue` ->
  `self.player_ai_found_value(p, x, y, min_rival_range, starting_loc, &[])` (`found_value.rs`).
- Saved games (`crates/ffh-core/src/save/`): every state struct reachable from `Game` is saved by
  exhaustive destructuring (`persist_struct!` in `save/state.rs` and `save/battle.rs`; `Game` in
  `save/mod.rs`). Adding a field breaks the build until it is added to its save list (in declaration
  order); bump `save::FORMAT_VERSION`. New field types need a `Persist` impl (`save/io.rs`).

### Python porting conventions (`ffh-core/src/ffh/`)

FFH2 Python talked to the DLL through `Cy*` wrappers (`CyUnit`, `CyCity`, `CyPlayer`, ...):
- `pUnit.getX()` -> `self.units[u].x`; `pUnit.setHasPromotion(e, True)` ->
  `self.unit_set_has_promotion(u, e, true)`; `pPlayer.initUnit(..)` -> `self.player_init_unit(..)`.
- `gc.getInfoTypeForString('PROMOTION_X')` -> `self.d.t::<PromotionType>("PROMOTION_X")`
  (hoist out of loops). `gc.getDefineINT('X')` -> `self.d.defines.x`.
- `CyMap().plot(x, y)` -> `self.map.plot_xy(x, y)` (`None` off-map; port NULL-plot defaults explicitly).
- `CyGame().getSorenRandNum(n, "s")` -> `self.soren_rand_num(n, "s")`.
- Python 2 integer `/` floors (`crate::ffh::game_utils::py_div`); `%` on negatives follows Python
  (`rem_euclid` for positive divisors). `range(a, b)` -> `a..b`.
- `PyPlayer(i).getUnitList()` / `getCityList()` -> clone the id lists from `self.players[p]`.
- UI-only calls (`CyInterface().addMessage`, popups, sounds, `CyEngine` effects) -> omitted (or
  `self.log.msg`); human-only popup choices -> controller decision.
- Callback names in data are dispatched through `PyCall` (`ffh/pycall.rs`); every referenced name
  must resolve (verified by tests).

## Next steps

1. **A controller hook** for the remaining rules-side stand-in: the barbarian city defender
   (`AI_bestUnitAI`; the city's conscript unit stands in, `player/cities.rs`). (The favorite
   religion, `AI_doFavoriteReligion`, is reached through `Controller::hook`,
   `AiHook::PlayerTurnSephi`, and run by ffh-cppai only. `confirm_settlement`, Kuriotates
   `BUTTONPOPUP_CONFIRMSETTLEMENT`, was built and then removed with the question, 2026-11-20.
   Save/load is built: `crates/ffh-core/src/save/`, docs/ARCHITECTURE.md "Saved games".
   Scenarios are out of scope.)
2. **AI quality**: see `docs/AI.md` for the current AI and its known gaps.
3. Keep the stress matrix green after rules changes (`ffh-stress batch --matrix all`, also on the
   checked build).
