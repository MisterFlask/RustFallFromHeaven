# Porting status

The rules port is complete: every rules function of the FFH2 0.41 DLL and rules Python was ported,
and an audit wave compared every `ffh-core` file and the `ffh-data` loaders line by line with the
C++/Python. The game has moved on since ("Changes from FFH2" below, most of this file), and what was
replaced or removed is gone from the code. The tables record the port; per-class function maps, with
what became of each function, are in `docs/porting/*.md`; the AI (new code) is described in
`docs/AI.md`, the code as it is in `docs/ARCHITECTURE.md`.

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
| CvPlayerAI::AI_foundValue (+ bonus values) | found_value.rs | ported + audited (rules need it: start plots, barbarian cities); `AI_baseBonusVal` computed when asked (C++ caches it) |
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
- `spellRoar` stops on a NULL unit, like the Python (since 2026-12-23 it goes on, below).
- No `AI_chooseResearch` while research is disabled (FfH Stasis).
- `AI_reset` also clears the `AI_baseBonusVal` cache.
- Text defines not listed in `SetPostGlobalsGlobalDefines` (e.g. `FLOOD_PLAINS_FEATURE`) read as -1
  like C++, so flood plains are removed when a city is founded, as in the original DLL.

**Stress runs.** During the port `ffh-stress` (see README) played about 1,400 AI games over the
settings matrix
(game speeds, handicaps, start eras, world sizes, 2 to 35 civs, climates, sea levels, options, teams,
victories), also on a build with debug assertions and overflow checks, with bookkeeping
cross-checks (cities, units, groups, areas, teams) every 5 turns. Debug assertions that the C++
itself violates became `// C++ quirk:` notes, the values kept as in C++: war symmetry for
players added mid-game, shared (`bTeamShare`) building counts for team members added mid-game and
specialist-commerce counts that could go negative (both fixed on 2026-12-23: "A player added to an
existing team gets what its members have", below), and world wonder created counts above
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

Every way the port's rules differ from FFH2 0.41, so the starting point can be reconstructed.
Matching FFH2 is not a requirement (CLAUDE.md, "FFH2 is the starting point"): this list records
the differences; it does not ask for them to be undone.

The rules as they stood before the first sweeping rules change are the tag `classic-1`, which stays
playable at https://misterflask.github.io/RustFallFromHeaven/classic/ (docs/WEB.md, "The classic
site"). The systems this game added after it (the owner's design spec "FfH Culture Actions & Army
Combat", 2026-10-29, was the first) were game options until 2026-11-05 (engagement combat until
2026-11-03); the owner's decision made them part of every game, so FFH2's rules without them are
no longer playable side by side.

Entries run roughly from the newest to the oldest within each part: this game's own systems first,
then "Balance", then the differences that came with the port. A save format named in an entry is the
one its change brought in; today's is in docs/ARCHITECTURE.md, "Saved games".

**This game's own systems**

- **Only the doom clock moves the Armageddon counter** (the owner's decision, 2027-01-02; save format 139; the sizes, the
  measurements and the details are in docs/COUNTER_SOURCES.md). It reaches 100 at turn 600 at Normal and 402 at Quick, where AI
  games reached it at 285 and 191.
  - *Gone with no replacement:* the changes by founding and spreading the Ashen Veil and the Octopus Overlords, their shrines
    and the Pillar of Chains, razed cities (`RAZE_COST_*`), the deaths of good and evil civilizations, eleven heroes and demons (Basium, the Beast of
    Agares, Eidolon, Hyborem, Mardero, Meshabber, Rosier, Sariel, Sphener, Valin, Wrath), the Republic of Ash's arrival and the holy
    cities it purges or razes, the War item's kills, Rob Graveyard, Sanctify, a destroyed Necrototem, Purge the Unfaithful, Agares's Well, the random
    events (already in no game), the Tower of Mastery, the final Altar and Ascension (+20 each), and Corlindale's Peace.
    Everything else these do is as it was.
  - *The Prophecy of Ragnarok* and its Prophecy Mark are gone.
  - *The Elegy of the Sheaim* (+5 before) makes the failing seal closest to breaking break 10 turns sooner, and *the Hallowing of
    the Elohim* (-5 before) 10 turns later (6 at Quick).
  - *The Elohim* no longer win at a turn limit that comes before 100: the highest score does, alone (a default, not the owner's words).
  - A saved game keeps the points already added. One with a Prophecy of Ragnarok loses it, but its city keeps the culture, the
    Priest slot and the Great Prophet points it gave (a default).
- **Corrupted seals and the Raising of Carcosa** (2027-01-02, the owner's design; docs/ARMAGEDDON_EVENTS.md,
  "Corruption", docs/ARMAGEDDON_ENDING.md, "The Raising of Carcosa"). A civilization with the Octopus Overlords as
  state religion that knows Message from the Deep corrupts the seals it breaks: what they let loose is
  Mutated, and it gets a Great Bard. With two corrupted seals in the world, its ritual The Raising of Carcosa
  (Mind Stapling, 1,200 hammers, one in the world) has Carcosa rise as its own city, under Stygian Guards.
  Armageddon then finds Carcosa risen, and the Infernals' legion comes to their capital. Carcosa costs no city
  maintenance, whoever holds it, and does not count for the other cities'. Save format 137.
  maintenance, whoever holds it, and does not count for the other cities'. Save format 136.
- **Taking over a civilization** (the owner's design, 2027-01-02). A human who completes Hyborem's Contract is
  offered the Infernals, and one who breaks (or corrupts) the seal of the Kingdom of the Second Sun, the Court of
  Silk or the Republic of Ash is offered that civilization, to play instead of its own for the rest of the game;
  the AI plays the old one, which keeps what it has, the Contract too (`Game::ev_offer_control`, the popup of the
  Mercurian Gate). The popup compares the two: cities, land combat units, technologies, and the victory each can
  win when Armageddon ends. No offer for a seal that is restored or that breaks by itself, nor to the AI. Defaults
  the owner has not ruled on: none for a civilization that is a vassal (of another team than the human's), and none
  while the human holds another's place by Impersonate Leader (`Game::player_can_take_over`; both apply to the
  Mercurian Gate too).
- **A failed seal strengthens its civilization** (the owner's decision, 2027-01-02: "instead of failure or breakage
  resulting in war declaration"). The Kingdom of the Second Sun no longer declares war on its nearest neighbour. When
  its seal fails, broken or by itself, it gains the Defender trait, and 2 Medjay and a Solar Priest in each city; the
  Republic of Ash gains Organized, and 2 National Guards, 3 Fusiliers and a People's Cannon in its capital. The Court
  of Silk, which exists only when its seal fails, has Financial and 2 more Caravans when someone broke the seal. The
  traits and the troops are defaults, not measured.
- **The Corrupted trait** (the owner's request, 2027-01-02; save format 138). A civilization whose seal is corrupted
  (the three above) gains it beside what a broken seal gives: every unit made for it from then on, by any means and
  of any type, is Mutated (`mutates_units`, `Game::unit_init`). Those it has already are not, and a unit that is
  upgraded, changes hands or comes back from the dead is the same unit and draws no new mutations
  (`Game::unit_undo_birth_mutation`). Its cities have the Octopus Overlords from the start, and each has +2 happiness
  while they are its state religion, and only then (the owner's request, 2027-01-02; `faith_happiness`).
  The keyword Corrupted says what the trait does (save format 141). The Republic of
  Ash, whose leader is an Iconoclast, can have no state religion and so never gets the happiness. No leader has it, and the Adaptive and Insane traits cannot pick it. That it comes
  on top of the other gains is a reading of the request.
- **Prophesied Heroes** (the owner's design, 2027-01-02; save format 140; docs/ARMAGEDDON_EVENTS.md, "Prophesied
  Heroes"). Who restores a seal with the Order as state religion gains this trait while it keeps the Order: +1
  happiness in all its cities for each seal it restored so (up to 8), and Demon Slaying for all its combat units. Beside
  the trait, the most experienced unit of the squad becomes a Hero at each such seal. It gets no research for a seal it breaks.
  No leader has the trait, and the Adaptive and Insane traits cannot pick it.
- **A seal restored by a kill in battle is the victor's** (a fix, 2027-01-02). A Horseman, the Alpha, Sariel, or the
  Avatar killed in a battle restored the seal for nobody: no research, no golden age for the Elohim. The killer was
  known only when the unit's death began, not when it was over (`Doom::slain`).
- **Civilization names** (the owner's decision, 2027-01-02): each civilization has a nation, an
  adjective and a people (Hell, Infernal, Infernals; Hippus, Hippian, Hippians; Illiand, Illian,
  Illians), where FFH2 used the people's name for all three. `short_description`, `adjective` and
  `people` in the civilization's entry, and `article` for a nation that takes "the" (the Kuriotate).
  A message uses `Game::player_nation` ("at war with Hell") or "the" + `Game::player_people` ("the
  Infernals have"). Names of types (`CIVILIZATION_INFERNAL`) and the scenarios' texts are as they
  were, and so are the two rituals "Elegy of the Sheaim" and "Hallowing of the Elohim". The cards'
  civilizations (Maenalus for the Aifon, Ashborn for the Republic of Ash, ...) and which nations
  take "the" are defaults the owner has not ruled on. No rule changes.
- **A hit deals ATK - DEF** (2027-01-02, the owner's decision; save format 134; docs/SUBTRACTIVE_COMBAT.md).
  A hit in a land battle dealt `40 x ATK / (ATK + DEF)`; it deals ATK less DEF now, at least 5, and a spell MAG
  less MDEF. Every land unit has a battle sheet of its own (`battle_stats`), bonuses add points in place of
  multiplying (10% is 1 point, a matchup's 30% is 6 ATK, a charge is +10), and armor is part of DEF. Levels
  give ATK and HP, and an archetype's DEF comes once. A Duelist has 20 more evasion against melee (12 before),
  archers have a melee unit's HP, city guards grow in HP only, and no attack misses more than 75% of the time
  (95% before). Ships' duels are unchanged.
- **Dominions and Tributaries** (2027-01-02, the owner's design; docs/VASSALS.md section 1, save format
  133). FFH2's vassals all keep their own technologies. Now a vassal its master founded (of its own
  cities, of a captured city, or by a card) is a Dominion: it has one tech tree with its master, its
  research goes into its master's technology, it keeps its gold and pays no tribute. A captured
  city's Dominion therefore knows its conqueror's technologies, not its old owner's. A vassal that was
  its own civilization (a capitulation, a vassal agreement, an Oath of Fealty) is a Tributary: its
  technologies and research stay its own, and it pays the 10% tribute (0% on `Mobilize`). Why: handing
  cities to a vassal cost their research for good, so it was no way to project power, while a
  conquered civilization "was already doing its own thing".
- **A capitulation no longer passes to the master's vassal of that civilization** (2027-01-02, the
  owner's decision; it did from 2026-11-28). The capitulator becomes a Tributary beside it. Why: no
  exception in the rules. `Player::absorbed_by` is gone.

- **Lairs hold back their worst longer on slower speeds** (2027-01-02, the owner's decision). The early grace
  period, in which an explored lair's big results leave out their strongest entries, is 60 turns at Normal speed
  times the number of handicaps + 1 - the game's own, as before, and now scales by the game speed's
  `growth_percent` (40, 60, 90 and 180 on Quick, Normal, Epic and Marathon). FFH2 counted by the speed's index:
  80 on Quick, 60 on Normal, 40 on Epic, 20 on Marathon. On Quick, dangerous guardians now appear earlier.
- **The Deepening lasts longer on slower speeds** (2027-01-02, the owner's decision). It cools each tile for
  10 to 89 turns at Normal speed, as before, and both ends now scale by the game speed's `growth_percent`:
  6 to 59 turns on Quick, 15 to 133 on Epic, 30 to 267 on Marathon. FFH2 counted by the speed's index, which
  runs from Marathon to Quick, so it was longest on Quick (10 to 109) and shortest on Marathon (10 to 49).
- **No first-shot bonus for the Archer** (2027-01-01, the owner's decision). The Archer, its Scorpion Clan
  form, the Goblin Archer, the Dwarven Slinger, the Javelin Thrower and the Dawnbringer dealt 130% in a
  battle's first pass (`pass_percent`, left from battles of several rounds); their shots are all alike now and
  their attack is 40% higher (30 -> 42, 40 -> 56, 36 -> 50), which keeps their damage and kills about as they
  were in the lab. The Berserkers keep their rising damage.
- **No first strikes and no defensive strikes** (2027-01-01, the owner's decision; save format 131).
  Defensive strikes are gone with nothing in their place. First strikes were Speed in a land battle and are
  plain Speed in the data now: +2 for each and +1 for each chance one, on 41 units (the Archer 4 -> 6,
  the Horse Archer 6 -> 8, the Assassin 7 -> 9, the Spiderkin 4 -> 8) and on Drill I-IV (+1, +2, +2, +4),
  Commando (+1), Dance of Blades (+2), Hidden (+2) and Stoneskin (+6); the Fey Glamour gives +4 Speed in
  a forest. The chance ones are no longer rolled. Ships' duels have none either, so ships no longer take
  Drill I and II. Of what gave only the removed rules (defaults chosen while building it): Keen Sight and Precision are deleted, Blur
  gives +20 Evasion. False Colours denies the defenders their fortification only. An older save's units keep what they have; its
  deleted promotions and its battle reports' defensive strikes are read past.
- **Guardsman is Bodyguard** (2027-01-01, the owner's design; save format 129; docs/ENGAGEMENTS.md, "Bodyguard").
  Once per battle, a unit with it takes a hit that would kill the ally behind it. The Bannor's trait gives it to
  their melee units only (archery units had it too), so their front line protects the archers and casters behind it;
  Donal Lugh and the Royal Guard keep it. Why: it raised the chance to be the one defender of a stack and kept
  assassins off it, and a formation battle has neither, so the Bannor's trait did nothing on land. The help no
  longer says that Channeling lowers that chance or that Avatar raises it: only a duel on water reads it. The
  auto formation stands middle and rear units behind bodyguards, where changing lanes within their rows can.
- **Three routes to Auric Ascended** (2027-01-01, the owner's request: options, not one forced beeline). Any one of
  Religious Law, Mithril Working, and Sorcery allows the Ascension (Religious Law alone until then). From nothing they
  cost 4,400, 16,630, and 3,960 research. Each way has something else for the Illians: High Priests of Winter; Wilboman and
  Champions at Iron Working, then mithril; or Mages with the Palace's Ice mana. The war route was Iron Working (4,810) for
  its first hours; the owner moved it one tech on, since Wilboman is payoff enough there. From Iron Working it is 11,820
  more, so the other two stay the quicker ways to Auric for anyone. Its 1650 hammers and the Endless Winter are unchanged
  (`alternative_techs` in `projects.jsonc`, `ProjectInfo::techs`). Not Divine Essence: its way goes through Religious Law.
- **The Sidar are ghosts** (2026-12-31, the owner's request; save format 122;
  `crates/ffh-core/src/sidar.rs`). Why: they were poorly ranked (docs/AI_LOG.md, the two leader
  censuses), and only their Ghosts and Rathus were ever Hidden outside a single cast of Into the Mist.
  - **They fade** (`fades` in `civilizations.jsonc`): a unit that starts its owner's turn in the
    owner's borders becomes Hidden, unless it attacked or cast a spell in the last one (a unit that
    was attacked fades all the same). City guards do not. A unit in its own city stays visible, as ever.
  - **Into the Mist** hides every unit as before, and for `INTO_THE_MIST_TURNS` (10) turns they fade
    anywhere.
  - **Killed veterans return** (`shade_level` 4): a living unit of level 4 or more killed by harm
    (not disbanded, no hero, summon, guard, Animal, or Beast) is a Shade in the capital at the start of
    its owner's next turn, out of Resurrection's reach. At most 4 Shades not settled, those on their
    way counted; past it the unit is dead. Settled ones do not count and have no limit.
  - **Wane from level 4** (5).
  - **Settled Shades are not captured**: when their city changes hands or is destroyed they settle in
    the capital (else the largest city). Great people still go with the city. Shades settled
    before format 122 count as great people.
  - **Raiders a city cannot see** take the contested 10%, not 50% (docs/RAIDS.md, section 5): no sally
    could meet them, so Into the Mist gave the full take unopposed.
- **Power counts promotions** (2026-12-31, the owner's decision). A unit's share of its owner's and its area's
  power is its type's `power_value` times its HP and the mean of its attack and defence percentages from all it has:
  promotions, race, civilization, and growth (`Game::unit_power`, kept up to date by `unit_change_stats`). FFH2's was
  the type's value alone; this game added only the civilizations' fighter promotions and the goblins' weakness. Promotions that
  change no stat (against a kind of unit, in a city) add nothing. Save format 121 re-rates an older game.
- **A Philosophical leader's first city has a free specialist** (2026-12-31, the owner's design; `first_city_specialists`,
  `Game::city_give_first_specialists`): one of a random kind among those that give Great People points, for good, on top
  of the doubled birth rate. The trait's only effect came too late: leaders with it won 18 points less often than others
  of their civilizations (216 AI games).
- **The Grigori's Adventurers choose a calling** (2026-12-31, the owner's design: free XP for heroes is gone,
  so an Adventurer has to be good early). An Adventurer upgrades to a Hunter, Adept, Axeman, Archer, or Horseman (Adept,
  Warrior, or Scout before) for free, in its own territory, whatever its owner's technologies and buildings (`calling` in
  `units.jsonc`; `Game::unit_get_upgrade_city_for`). It has the Mettle promotion: +30% HP, attack, defence, magic, and
  magic defence, kept with Hero and its XP through every later upgrade. Those later upgrades cost and need what
  any unit's do.
- **The Amurites' casters study** (2026-12-31, the owner's design: they lean on research more than any other civilization).
  In each of their cities the two of their Adept units (`UNITCOMBAT_ADEPT`) of the highest Channeling rank give 3 research a turn for each
  rank: 3 for an Adept, 6 for a Mage, 9 for an Archmage, before the city's modifiers (`caster_research` in
  `civilizations.jsonc`; `Game::city_caster_research`). An apprentice gives none. The city screen lists it.
- **The Illians fight for the snow** (2026-12-31, the owner's design). Snow gives them 1 production as well as
  2 food. Each of their fighters (`fighter_promotion`, `GameData::civ_fighter`) has Winter's Wrath: +20% attack and
  defence on snow, on top of Winterborn's +10%, which other civilizations' units also have and which did not change.
- **Decius is an Exile** (2026-12-31, the owner's request; save format 120). A third trait beside
  Organized and Raiders: conquering the current capital of a Bannor, Calabim, or Malakim player gives
  its conqueror a golden age of the usual length, added to one under way, once a game for each of the
  three civilizations (`capital_golden_age_civilizations` of `TRAIT_EXILE`;
  `Game::player_capital_golden_age`). His own civilization counts when another player leads it. A
  capital razed or given to a vassal at its capture counts; one that changes hands by trade, culture,
  or capitulation does not. The Adaptive and Insane traits cannot pick it. The AI values such a
  capital more as a target (`campaign::city_value`).
- **Warriors and Slingers cost 20 hammers** (2026-12-30, the owner's decision; 25 before, FFH2's
  Warrior 25). The Warrior, Beastman, Bloodpet, Slinger, and Goblin Slinger; the Scout stays at 25 and
  the Goblin at 15. With squads a force needs several soldiers before it does anything: a starting
  squad takes a capital held by its three Palace Guards 1% of the time, with one more Warrior 11%,
  with two 53%, with three 95% (docs/AI_LOG.md, "Cheaper Warriors and Slingers, and full squads").
- **Each seal the Sheaim break makes their Planar Gates stronger** (2027-01-01, the owner's request): +5
  charge per turn and 1 more creature per gate for each seal the gates' owner broke with a unit of its
  own (`Game::player_seals_broken`), added to what the Armageddon counter gives. The cut of the same day
  (below, "about a third fewer") sets what a gate has without them: at counter 100, two broken seals
  bring its limit back to what it was before the cut. The wild gates charge faster by it too; their
  limits are as before. Why: how many creatures the gates call should follow from what the Sheaim do
  about the seals, not only from a counter that everybody moves.
- **The Sheaim's gates open in the world** (2026-12-30, the owner's design; save format 121). They win only
  if nobody else does, by razing every lifeboat however far, and won 2% of 84 games where the average
  civilization won 32% (docs/AI_LOG.md).
  - A seal that a Sheaim unit breaks leaves a wild gate at its site, which calls creatures there, a full
    squad of Minotaurs at once during Armageddon, until a rival's unit stands on it alone (`ffh/wild_gate.rs`; docs/entities/buildings.md, "Planar
    Gate").
  - Worldbreak opens one in any city with the Ashen Veil, and needs Sorcery. FFH2's Worldbreak burned
    every foreign city and forest by the Armageddon counter, at any time after the first turn it moved.
  - Once Armageddon has begun, every Planar Gate charges twice as fast, and one in a city supports 2 more
    creatures.
- **The Sheaim's strength is the Planar Gate** (2026-12-27, the owner's design; save format 106). FFH2's
  gate rolled each turn (6 to 15%) for a random creature among those of the city's buildings, up to
  1 to 4 of each kind per gate, and cost 300 hammers.
  - The gate now charges a fixed amount every turn and calls the creature its owner chose
    (`ffh/planar_gate.rs`; the table is in docs/entities/buildings.md, "Planar Gate"). The Armageddon
    counter speeds it by the old ratios, and the limit is 2 or 3 creatures per gate (5 during
    Armageddon), of all kinds together. The Chaos Marauder needs no Carnival. The gate costs 150 hammers.
  - Its creatures cost no upkeep, as the National Guard does not (the owner, 2027-01-01; `no_upkeep`,
    docs/MUSTER.md section 4). In 84 measured games a Sheaim empire had 51 of them at turn 250 on
    average, and up to 93; the soldiers' curve charged it about 400 gold a turn, against 14 for
    the others, and the strike disbanded its trained soldiers, as it cannot disband theirs.
    They cost no supply outside the borders either.
  - In exchange there are about a third fewer of them (the owner, the same day): each creature needs
    half as much charge again (90, 180 or 360), a gate supports 2, 2, 3 and 3 of them at counter 0, 50,
    75 and 100 and 5 during Armageddon (it was 2, 3, 4, 5 and 7), and a wild gate 7 during Armageddon
    (it was 10). Most gates were at their limit from turn 175 on, so the limit is what counts.
  - The Mobius Witch no longer rolls sixteen spheres at 10% each: it arrives at level 4 with both of
    its spheres to pick.
  - The Succubus has Mind I as well as Mind II, so it opens each battle with Daze. Charm Person, its
    job in FFH2, is a Wonder's only.
  - **A Pyre Zombie's explosion stays in its battle**: 4 fire damage to every enemy in the front row
    (`death_burst`, docs/ENGAGEMENTS.md), the Azer's too. FFH2's dealt about 9 to every unit on the
    eight tiles around, friend or foe, and set forests on fire. *Why 4* (`ffh battles`, 400 battles a
    line, open ground; share won by five Pyre Zombies attacking):

    | Explosion | v 5 Axemen | v 3 Axemen, 2 Archers |
    |---|---|---|
    | none | 59% | 40% |
    | 3 | 68% | 44% |
    | 4 (kept) | 69% | 46% |
    | 5 | 72% | 49% |
    | 8 (200 battles) | 77% | 57% |
- **The gate creatures and the Pyre Zombie have fixed roles, not archetypes** (2026-12-27, the owner's
  design; save format 109; docs/PROMOTIONS.md, "Fixed roles"). Each starts with its role, grows by it,
  and keeps its own figure; it still picks a specialty at level 3. An older save's units take the role in
  place of the archetype they had. The Mobius Witch still picks her spheres.
- **More units with one job have fixed roles** (2026-12-27, the owner's design; the same save format and
  section): the Flagbearer, the Grigori Medic, the Diseased Corpses, the Drown, the Mimic, the Angel of
  Death, the Herald of Agares, the werewolves, the dragons, the Beast of Agares, the giants and the
  animals. A creature has its role's rule from level 1, wild or not. The Grigori Medic heals in battle
  from the middle and rear rows (two actions) in place of striking.
- **The heroes and the Horsemen have fixed roles** (2026-12-27, the owner's design; save format 111;
  docs/PROMOTIONS.md, "Fixed roles"), as do the Avatar of Wrath, Ira, the Dawnbringer and the Whisperer.
  Arcane heroes still pick their spheres.
- **Siege engines draft only ranged archetypes** (2026-12-27): Harpoonist, Marksman, or Fusillade. An
  engine of an older save that was a Bulwark, a Mauler, or a Breacher chooses again.
- **Bannor drafting** (2026-12-26, `city/draft.rs`). The Bannor can draft from the start and
  choose any unit the city can train with a positive conscription value. The usual price
  applies (base production cost divided by 60, rounded down, at least 1 population). Other
  civilizations still get the highest priority unit only. Free defenders still use that
  unit regardless of city size.

  | Rules | Base drafts per turn (Standard) | Population left | Unhappiness per draft |
  |---|---:|---:|---:|
  | Other civilizations | 0 | 5 | 3 |
  | Bannor | 1 | 3 | 2 |
  | Bannor under Crusade | 3 | 2 | 0 |

  World size scales the innate allowance (at least one) separately from Military State,
  which adds its usual allowance. Switching civics keeps drafts already spent that turn
  and existing anger timers. Citizen Militia still spends its extra draft first. One draft
  per city per turn, including that extra draft. The Bannor AI drafts for cities in peril,
  starting with the greatest shortfall. It avoids stacking draft anger. During Crusade at war
  it may also turn angry citizens into attackers when upkeep permits. See `docs/HUMAN.md` for unit selection.

- **The Clan's goblins** (2026-12-27, the owner's design: the flood stays, and is made of goblins).
  The Clan of Embers had full-strength orcs, two of every unit from the Warrens, and half the world's
  barbarian orcs from For the Horde.
  - A new race, `PROMOTION_GOBLIN`: -20% attack, defense, magic, and magic defense, and none of the
    orcs' +10% HP. (A stat's penalty divides, as everywhere: 40 at -20% is 33.) A race that weakens counts in power and in the AI's ratings
    (`GameData::unit_race_power_percent`). Orcs, Lizardmen, and Ogres are as they were, and so are
    squads (5 places, an Ogre takes one).
  - Goblins: the Goblin, and the Wolf Rider, which was an orc; four new types, the Goblin Slinger
    (20 hammers; 25 until 2026-12-30), the Goblin Brawler (tier 2, Bronze Working, 35 hammers, no building; its class is the
    Clan's alone), the Goblin Archer (60), and the Goblin Chariot (tier 3, 120, no Horses; it upgrades
    to nothing). The Scorpion Clan's four units are goblins too, the barbarians' included.
  - The Warrens copy goblins only (`events::warrens_copies`). FFH2's copied every unit but world,
    national, siege, and naval ones: two Ogres, Settlers, or Workers for one.
  - A goblin counts as half a soldier on the soldiers' upkeep curve (`soldier_percent`,
    docs/MUSTER.md, section 4). Each still costs its ordinary upkeep.
  - For the Horde calls out squads that nobody commands (docs/CRUSADE.md, "The Horde").
  - A goblin captured as a slave is an orc one.
  - Saves from before format 110: their Goblins and Wolf Riders become goblins at loading.
  - *Why these numbers* (`ffh battles`, 500 battles a line, the Clan attacking on open ground; share
    won, units lost, hammers lost, ours / theirs):

    | Squads | Won | Units | Hammers |
    |---|---|---|---|
    | 5 Goblin Brawlers v 5 Axemen | 18% | 1.6 / 0.9 | 55 / 55 |
    | 5 Goblin Brawlers v 4 Axemen | 48% | 1.1 / 1.1 | 40 / 68 |
    | 5 Goblin Brawlers v 3 Axemen | 78% | 0.7 / 1.3 | 25 / 79 |
    | 3 Brawlers, 2 Goblin Archers v 3 Axemen, 2 Archers | 31% | 2.4 / 1.6 | 112 / 98 |
    | 3 Warriors, 2 Goblin Slingers v 3 Warriors, 2 Slingers | 42% | 2.0 / 1.8 | 50 / 45 |
    | 5 Wolf Riders v 5 Axemen | 89% | 0.8 / 2.0 | 50 / 118 |
    | 5 Wolf Riders v 3 Phalanxes, 2 Archers | 0% | 4.2 / 0.0 | 252 / 0 |
    | 5 Goblin Chariots v 5 Champions | 43% | 1.3 / 1.0 | 153 / 115 |

    A squad of goblins loses to an equal one and trades evenly by hammers; the Warrens make the
    trade a good one. If they are still too strong, count a goblin as two thirds of a soldier before
    touching their stats.
- **The Doviello work the tundra** (2026-12-27, the owner's go-ahead). Tundra tiles the Doviello own
  yield +1 production (`civilization_yield_*` of `TERRAIN_TUNDRA`, the field that gives the
  Illians' snow 2 food and the Malakim's desert 1 commerce). Why: their economy only had losses (no
  Library, Mage Guild or Alchemy Lab; fighters at +25% cost) and their home terrain (docs/MAPGEN.md)
  gave them nothing. Production and not food, so that their cities stay small.
  Measured in docs/AI_LOG.md, "The Doviello's tundra".
- **The Doviello plunder research** (2026-12-27, the owner's go-ahead). `plunder_research_percent` 50
  of their entry in `civilizations.jsonc`: a raid (docs/RAIDS.md, section 5) and a captured city,
  kept or razed, also give them research equal to half the gold taken, rounded down
  (`Game::plunder_research`), on the technology they research or kept for the next. Why: they build no
  Library, and this rewards what they are for. It belongs to the civilization and not to the Raiders
  trait, so both leaders have it. The number starts small; a city is stripped after 5 overrun turns
  and rests 15, so one neighbour cannot be farmed. Measured in docs/AI_LOG.md, "Every civilization on
  The Marches".
- **Arcane gives research from the first city** (2026-12-27, the owner's request). `TRAIT_ARCANE` has
  `commerce_changes` [0, 2, 0]: +2 research in every city, as Creative gives +2 culture. Why: the trait
  was Potency for the arcane units and cheap Mage Guilds, both worth nothing before Knowledge of the
  Ether. Flat, so that it is about a sixth of a leader's research at turns 50 and 100, and little by
  turn 200. A game saved before it gives its Arcane players the research on load (save format 112).
  Measured in docs/AI_LOG.md, "Every leader on The Marches".
- **Every fighter has a combat class** (2026-12-29, the owner's request). Golems, elementals, Wraiths,
  Treants, Puppets, Gargoyles, Loki, the Adventurer, the Manes and the Wonders' Lutist, War Drummer,
  Automaton, Bastion, Cairn Golem, Familiar and Treant Guard had no unit combat; they are melee
  units. That they have no career is said by `no_experience` and `no_promotions` on the type
  (docs/UNIT_STATS.md, section 11), not left to follow from the missing class. What changes in play:
  bonuses against melee units count against them (an Archer's +30%, an Assassin's -50%); auras and
  spells for melee units reach them (Warcry, Bless, Haste, and Rust); the golems and the other lasting
  ones are army units, which armies take, and which count as soldiers for upkeep and for a Caravan's
  guard tier; their shares of a kill no longer count towards a Great Commander. Why: the class was missing by
  accident of FFH2's data, and it decided rules this game added later. The Usurper's Crown and the
  Horde still call none of them.
- **Organized cities choose their perk a level earlier** (2026-12-28, the owner's request).
  `TRAIT_ORGANIZED` has `city_perk_level_change` -1: its leader's cities choose their city perk at
  culture level 2 (Fledgling: 5 culture at Quick) in place of 3 (Developing: 50). Why: the trait saved
  about 4 gold a turn at turn 100, and its leaders already held more gold than most; this pays from the
  first city and is a choice each time (docs/SPECIALTIES.md, section 2). A game saved before it offers the
  perks on its next turn.
- **Early wonders cost more and lean on resources** (2026-12-28, the owner's request; docs/START.md,
  "The first turns"). The Standing Stones, the Patrian Kiln, the First Hearth and the Wayfarer's
  Cairn cost 240 hammers (150-160) and the Heron Throne 375 (250); each of a wonder's two resources
  gives +50% production (+100%). The Standing Stones take Ivory instead of Incense, which came too
  late to help, and the Heron Throne takes Fish beside Marble. The interface shows which of them the
  player has connected or in its borders.
- **Trading Posts can be pillaged, and nothing else** (2026-12-31, the owner's request after the entry below;
  docs/RAIDS.md, section 7). The Pillage mission is back for an improvement with `pillage_gold`, which only the Trading
  Post has (10, as before): it ends the post's claim. Any land unit that can attack gives it (there is no `pillage` flag
  on units), against an owner at war; in a raid war it declares war, after a question. FFH2 pillaged any improvement
  or road. Save format 124.
- **No pillaging** (2026-12-31, the owner's request: raiding was meant to replace it; docs/RAIDS.md, section 7). The
  Pillage mission is gone, with its gold (`pillage_gold`, the promotions' `pillage_change`), the units' `pillage`
  flag, the patrolling ships' interception of a pillager, and the raid war's question about it. So ships no longer
  destroy sea improvements (they Patrol), barbarians wreck no roads or forts, the Scorched Host's pillaging ignites
  no Flames, and Hidden still ends with a fight or a spell.
  Events, air bombs, Sabotage, and units with `auto_raze` still destroy improvements. The traits' `pillaging_gold` is
  `raid_gold_modifier`: the gold of raids. A saved game loads.
- **Raids pay double** (2026-12-31, the owner's request; `RAID_GOLD_PERCENT` 200, docs/RAIDS.md, section 5). The
  raiders gain 2 gold for each production and commerce the city loses, not 1; the city loses no more than
  before, and the Raiders trait doubles it again. Why: an average city at turn 100 paid about 13 gold a turn, little
  beside the 100 commerce of a civilization.
- **Raiders gain gold for kills and raid with more squads** (2026-12-28, the owner's request).
  `TRAIT_RAIDERS` has `gold_from_kill` 3: 3 gold for each enemy unit its units kill, except animals, on
  top of a unit's own `gold_from_combat`; and `raid_war_squads` 2: its side of a raid war may have 4
  squads on the other's land at the end of a turn, not 2, before it becomes a war (docs/RAIDS.md, 13.5).
  Why: the trait's gold came only from raids and pillaging then, and its leaders are in few raids before turn
  100. 5 gold a kill measured a little better than none (docs/AI_LOG.md, "What Defender and Raiders are
  worth"); the owner chose 3 to start with.
- **Arcane gives commerce on tiles with mana** (2026-12-28, the owner's request). `TRAIT_ARCANE` has
  `mana_tile_commerce` 4: a tile with a mana resource gives its leader's cities +4 commerce when
  worked (`Game::player_mana_tile_commerce`, added in `plot_calculate_yield`). It needs neither the
  sphere's technology nor a node, since no unit builds nodes ("Mana needs no node"), and a mana tile
  takes no other improvement. Why: it rewards settling by mana, and pays before the first Adepts. A
  city site counts it (`player_ai_found_value`). A game saved before it has the yields of its Arcane
  players' tiles calculated again on load (save format 113).
- **Arcane starts with an Adept, and gives no Potency** (2026-12-28, the owner's request).
  `TRAIT_ARCANE` has `starting_unit_class` UNITCLASS_ADEPT: its leader starts the game with one Adept
  (the Clan of Embers' and the Doviello's Shaman) on the starting plot, beside the field squad
  (`Game::player_init_trait_units`). FFH2's free Potency for arcane units is gone from the trait:
  casters gain experience as every other leader's do. Why: Potency gave nothing before the first caster
  was trained, about turn 100 for an AI. Spiritual still gives its disciples Potency. Casters of a game
  saved before it keep the Potency they have, and no Adept is added to it.
- **The Seven Pines' Peace no longer halves the Armageddon Counter** (2026-12-30, the owner's request): they
  are the last seal's site, and it still ends the wars.
- **Corlindale's Peace no longer halves the Armageddon Counter** (by 10 points from 2026-12-31, not at all since
  2027-01-02).
- **The last seal takes 10 turns to restore or break** (6 on Quick; the others 3), and another unit of the
  player's on the site goes on when the one at work dies (2026-12-30, the owner's request for a showdown;
  docs/ARMAGEDDON_EVENTS.md).
- **The barbarians are four factions**: Barbarians, Animals, Devils, and Seal Guardians (2026-12-30, the owner's
  request; docs/BARBARIANS.md, "Four factions"). The Barbarian trait brings peace with the Barbarians alone, and
  the Infernals' with the Devils instead, so both now fight a seal's guards like anybody else. FFH2 has one
  barbarian player, whose animals attack even its allies. A trait leader can clear animal dens and the
  Infernals the Barbarians' lairs, which FFH2 refuses both.
- **The Elohim get half a golden age for each seal they restore, the Sheaim and the Infernals for each they
  break** (2026-12-29; the Infernals 2026-12-30; the owner's request; docs/ARMAGEDDON_EVENTS.md): the player whose own unit did it, at the
  site or by the kill (`Game::doom_end_golden_age`). Why: most games should end in the Apocalypse, and
  the civilizations it is about should have a reason to strive over it all the same.
- **Research for whoever restores or breaks a seal, and guards at every seal** (2026-12-30, the owner's
  request; docs/ARMAGEDDON_EVENTS.md section 6): 100 for the first seal, 200 for the second, to 800 for
  the eighth, for restoring any, or for breaking one at seven of the events (`Game::doom_end_research`). It replaces
  the units those gave (lair units, Drowns, Rangers, Giant Spiders, Cinder Angels, and Hellfire's
  Champions) and is added for the Horsemen. Why: a few units are soon worth little, and restoring paid
  nobody but the Elohim. Two guards now stay at the sites of the Alpha, the Horsemen, Sariel and the
  Avatar of Wrath: once those had left, their seals could be broken without a fight.
- **Samhain starts a golden age** (2026-12-28, the owner's request): of the normal length, for its
  builder, beside the happiness and the Frostlings. One turn is added for the turn that completes the
  ritual, as for a building's golden age. Why: the Illians' religious techs and rituals gave them units
  and no economy.
- **Priests of Winter are trained once The White Hand is done** (2026-12-28, the owner's request). In
  FFH2 the ritual's three were all there were. `UNIT_PRIEST_OF_WINTER` costs 120, as other priests do,
  and has `prereq_project`, a new field: the owner's team must have completed that ritual
  (`PlayerTrainRefusal::Project`; listed greyed while the ritual can still be created). Its class
  allows 3 a player (`hard_limit`), the ritual's three included, so one is trained when another dies or
  becomes a High Priest of Winter (4 of those). As the Priest now has a cost, that upgrade is priced on
  the difference, 120 hammers, instead of the High Priest's whole 240.
- **The White Hand costs 250, not 400** (2026-12-28, the owner's request): the AI finished it in 12 of
  44 games by turn 150.
- **What a crusade may be lent** (2026-12-27, crash fixes; docs/CRUSADE.md, "Lending"). No Caravans, and
  no unit standing in another team's city: the Host's copy made there captured the city. An item
  dropped by a Host unit that dies as the crusade ends lies on the ground as the barbarians' (the
  city owner's in a city) instead of staying with a player that is gone.
- **The Doviello are few and hardy** (2026-12-25, the owner's design: the opposite of the Clan of
  Embers' hordes). Three fields of their entry in `civilizations.jsonc`:
  - `squad_places_change` -1: their squads hold 2, 3 with Warfare and 4 with Military Strategy
    (`Game::player_squad_places`), and so do their cities' guards, their commissions and the free
    garrison of each city.
  - `fighter_promotion` Pack-Hardened: +35% HP, +20% attack, defence, magic and magic defence (+40% and +25% until 2026-12-31, below), on every land
    unit of theirs with an attack or a defence: casters, siege, priests, summons and city guards
    too. Of the heroes only their own, the War Machine and Lucian (`GameData::civ_fighter`).
  - `fighter_cost_percent` 25: the same units cost that much more production
    (`Game::player_unit_base_cost`). Their upgrade spells cost 25 / 50 / 100 gold (20 / 40 / 80).
  - They start with 2 Militia (no Slinger).
  - *Why these numbers* (`ffh battles`, 800 battles a line, half attacking; one unit fewer than the
    other side, open ground; share won, then units lost a battle, theirs / the other's):

    | Squads | +25% HP | +40% HP (kept) | +50% HP |
    |---|---|---|---|
    | 2 Sons of Asena, Javelin Thrower v 3 Axemen, Archer | 64% | 79%, 0.35 / 1.15 | 86% |
    | 4 Battlemasters v 5 Champions | 33% | 42%, 0.67 / 0.92 | 51% |
    | 3 Battlemasters, Javelin Thrower v 3 Champions, 2 Archers | 30% | 39%, 1.18 / 1.30 | 45% |
    | 3 Battlemasters, Shaman v 3 Champions, Adept, Archer | 22% | 35%, 1.35 / 1.19 | 47% |
    | 3 Battlemasters, Catapult v 4 Champions, Catapult | 42% | 53%, 0.60 / 0.76 | 56% |
    | Lucian, Militia v 2 Militia, Slinger (the opening) | | 31%, 0.81 / 0.86 | |

    (The +25% and +50% columns are 300 battles a line.) They win fewer battles but trade well:
    fewer units lost than killed in all but the casters' line.
  - *Toned down* (2026-12-31, the owner: "a smidge"). They won 54% of 84 games in a census of 216 whose average was
    32%, the most of any civilization, with half as much power again as the others. The same five field
    lines, 800 battles each: share won 79 / 42 / 39 / 35 / 53% before, 73 / 32 / 34 / 25 / 45% now
    (+30% and +20%: 67 / 30 / 30 / 19 / 41%).
- **The top and the bottom of the world** (2026-12-25; the owner took the proposal as made). The map
  stays flat: it wraps east-west and ends in the north and the south. "Armies go around the top,
  fleets go around the bottom."
  - *The Shelf* (The Marches; docs/MAPGEN.md, "The Shelf"): the top row is Sea Ice from end to end,
    with up to two bridges of ice down to the main continent, so land units can walk round the top
    of the world. The rules of Sea Ice are unchanged (a ship can break it). The continent's top four
    rows are tundra and snow, except in homelands. The ice is land nobody owns, so wild animals and
    barbarians may appear on it.
  - *The Rim* (every map that wraps east-west and not north-south; docs/NAVAL.md, 3.6): in the bottom
    row a ship's step east costs half and counts half against its range. A step west costs the usual.
  - *Domination* counts land without Sea Ice, on both sides of the share
    (`Game::domination_land`): nobody can settle it. This holds for the Illians' ice too.
  - The AI's ships break ice only while at war (docs/AI_LOG.md).
- **Hidden Nationality is gone** (2026-12-23, the owner's decision). The promotion, Mask, Declare
  Nationality and every rule that read them are removed: a unit always shows its owner, and
  attacks only those its team is at war with. What its holders have instead: **Ambush** (next entry)
  for the Nightwatch, the Shadowrider and Alazkan; nothing for Magnadine's Mercenary; the Mistform
  stays invisible; Pirates and Privateers earn double the gold of raided outpost lanes; no patrol
  intercepts the Black Wind; the three Hill Giants of the Pact of the Nilhorn start with 10 XP and so
  does the Guild of the Nine's Assassin **(default)**. Wild animals are still everyone's enemy, by
  being wild animals. Saves of format 95 on still load: the promotion's holders lose it.
- **Ambush** (2026-12-23; docs/ENGAGEMENTS.md, "Ambush"). When a squad with an ambusher attacks
  outside a city, two random enemy units swap places; the battle's log and replay open with it. The Shadow, the Courtesan and the Dwarven Shadow have it in place of their invisibility, with the
  Nightwatch, the Shadowrider and Alazkan. Veil of Night gives it to all its caster's units for 3 turns (it gave them
  Hidden Nationality), Nox Noctis to its owner's units in their own lands (it hid them). The three Shadows
  lose their free Marksman and stab once from any row (twice from the middle before).
- **The Council of Esus as a state religion** (2026-12-23; `council.rs`). (1) *Deniable raids*: a raid
  war its followers declare without a casus belli gives the raided side none, brings in none of its
  pact partners, and ends none of the raider's own pacts. (2) *Betrayal*: when a follower first attacks
  a foreign city that has had the Council for 10 turns, in a war of conquest, half the city's guards
  (rounded down) desert before the battle, and not again there for 10 turns; new guards muster in their
  place. (3) *Sight*: every follower sees around every city with the Council (FFH2: the holy
  city's owner). (4) Spreading it to a foreign city costs 25 gold more for each other foreign
  city that has it. The numbers are **(default)**.
- **Crazed units strike their own** (2026-12-23, the owner's decision; docs/ENGAGEMENTS.md, "Crazed
  units"). Each attack action of a Crazed unit has a 20% chance to hit the nearest unit of its own
  squad. They no longer turn Enraged over time.
- **A patrol keeps a raid war going** (2026-12-23; docs/RAIDS.md, 13.8): a ship on Patrol in a sea
  on which the other side has a port counts as a squad on its land does for the quiet end.
- **The demonic side cannot build the Mercurian Gate** (the owner's decision, 2026-12-31): not the
  Infernals, the Republic of Ash, the Sheaim, nor the civilization of Hyborem's Contract, beside FFH2's ban
  under the Ashen Veil. The Mercurians share their team's victory, so the Sheaim, who win only the demonic
  way, won the Mortal victory through them (2 of 63 AI games).
- **The Mercurians always come through a finished Mercurian Gate** (2026-12-23). FFH2 brought nobody,
  and the wonder was spent, when no tile beside the city was free; now they come, and the city's units
  stay in it. Likewise the City Split and Sovereign City events, which did nothing without a free
  tile, always form their civilization; a unit that may not stay in its city is bumped.
- **Slower XP and Withered halve combat experience exactly** (2026-12-23). They apply in hundredths
  of a point, to each unit's share of a kill, and the fraction is kept for its next gain. On whole
  points a gain of 1 stayed 1 under Slower XP and was 0 for a Withered unit. Great General
  experience counts the battle's shares before these percentages, as it did.
- **A Rocky climate raises hills and mountains on every map** (2026-12-23), as its help promises.
  Fractal and Erebus (and Erebus Terra) ignored the climate's `hill_range` and `peak_percent`; only
  The Marches had a Rocky. Other climates' maps are unchanged. The numbers: docs/MAPGEN.md.
- **A world ritual is its player's** (2026-12-23). A Tolerant leader's captured city builds its
  owner's world ritual, not its founder's (a targeted one's spell could never be cast).
- **A free promotion pick stays open until used** (2026-12-23), also on a unit without a career (a
  Homunculus, a ship). FFH2 closed it at the unit's next turn while its experience was too low.
- **A Tolerant leader's captured city keeps its founder's buildings** (2026-12-23). A captured or
  traded city's buildings become the versions it could build itself (its founder's under
  Assimilation; the owner's where the founder has none, and always for the palace). FFH2 made them
  the owner's, so the city lost its Arena for a Training Yard and could then build an Arena too.
  Free buildings of a wonder (Guild of Hammers, Catacomb Libralus) are likewise the city's version,
  and all go when the wonder does. An event that needs a building picks the city's version.
- **A building needed in the city is not asked of a civilization that has none of its class** (as in
  FFH2; its help said otherwise until 2026-12-23). The Doviello and the Clan of Embers, who have no
  Mage Guild or Library, build the Catacomb Libralus and the National Epic without one.
- **A civilization's own content needs no late tech** (2026-12-22). AI games ended around turn
  220 (before the doom clock was slowed, below). Of the 254 civilizations that survived 47 of them, 11% knew Warhorses 20 turns before the
  end, 3% Blasting Powder, 2% Machinery and Mithril Weapons, under 1% Rage, Strength of Will and
  Malevolent Designs, and none Divine Essence, Theology, Commune with Nature or Omniscience, so 33
  unique units and heroes and three of the Illians' rituals were seldom or never used. A
  civilization's own unit, hero or ritual behind one of these techs now needs that tech's
  prerequisites instead (one step further down where the prerequisite is itself out of reach). The
  units every civilization shares (Knight, Berserker, Immortal...) keep their techs, so the
  civilization's own version comes first.
  - *Warhorses -> Iron Working and Horseback Riding:* Magnadine, Herne, Dwarven Hornguard, Bison
    Rider, Death Knight, Centaur Lancer, War Tortoise, Ophanim, Repentant Angel.
  - *Machinery -> Engineering and Bowyers:* the War Machine, Clockwork Golem, Flurry.
  - *Blasting Powder -> Engineering and Iron Working:* Teutorix, and the Dwarven Cannon, which no
    longer needs Gunpowder (Blasting Powder reveals it).
  - *Rage -> Fanaticism and Iron Working:* Brujah, Circle of Urd, Balor, Seraph.
  - *Divine Essence -> Religious Law and Fanaticism:* Eurabatres and Abashi (360 -> 480 hammers),
    Vampire Lord, Skuld, Ogre Warchief, Bone Golem, Valkyrie.
  - *Mithril Weapons -> Iron Working and Engineering:* Verdandi, Stoneskin Ogre, Nullstone Golem.
  - *Commune with Nature -> Feral Bond and Priesthood:* the Lizardman and Dwarven Druids.
  - *Strength of Will -> Arcane Lore:* Luonnotar, Eater of Dreams. *Theology -> Religious Law:* High
    Priest of Winter.
  - *Upgrades from level 4* (level 6; the Vampire Lord 12): High Priest of Winter, Vampire Lord,
    Skuld, Ogre Warchief, Luonnotar, Eater of Dreams, Valkyrie. Three units in 17 civilizations
    were level 6 at turns 150 to 180.
  - *Illian rituals:* Stir from Slumber at Fanaticism for 600 hammers (Divine Essence, 900), and it
    no longer needs a player eliminated by the builder; Ascension at Religious Law (Omniscience; since
    2027-01-01 also at Mithril Working or Sorcery) for 1650 (1200, after The Draw's 900: "The Endless Winter", below).
  - *Hyborem's Whisper* (the ritual): Way of the Wicked (Malevolent Designs).
  - *Wane:* from level 5 (6). Not 4: with Apprenticeship, Conquest, a Command Post, the Form of the
    Titan and Theocracy a new Warrior is level 4, and would be a great person for its hammers.
- **Early-game pacing** (2026-12-17). What a civilization can build and research on its first
  turns is a choice between several openings instead of one, and the first turns are shorter:
  - *Cheaper first technologies:* Agriculture, Ancient Chants and Exploration 80 -> 50 beakers,
    Crafting 120 -> 70, Animal Husbandry 180 -> 130, Calendar 160 -> 120, Masonry 140 -> 110, Mining
    200 -> 140.
  - *Buildings from the start:* the Monument needs no technology (was Ancient Chants) and costs 50
    hammers (60); the Herbalist needs none (was Agriculture) and costs 55 (90). The Granary costs
    75 (120), the Elder Council comes at Ancient Chants (was Mysticism), and the Palisade gives its
    city +15% military production.
  - *Workers:* a Road needs no technology (was Exploration); Camps, and the Deer, Fur and Ivory they
    connect, come at Exploration (was Hunting).
  - *Dens* pay 75 gold when cleared (40 before; "A guarded den near every start" below).
  - *Four world wonders at the root technologies*, each faster with either of its
    resources (costs and resources since 2026-12-28: above): the Standing Stones (Ancient Chants, 150 hammers; Marble or Incense): a free Monument
    in every city of the owner; the Patrian Kiln (Crafting, 160; Gold or Wine): workers 50% faster,
    +2 production; the First Hearth (Agriculture, 160; Wheat or Cow): +1 population and +1 health in
    every city, +2 food; the Wayfarer's Cairn (Exploration, 150; Deer or Fur): Mobility I and Sentry
    free to the units its city trains, recon units trained there +3 experience. Each also gives +2
    culture (the Stones +4).
- **Feudalism retired** (2026-12-20). Once ordinary vassalage moved to Code of Laws,
  this branch ended in a handful of specialized rewards. Vampires remain the Calabim
  Champion replacement and require Bronze Working and a Governor's Manor (Code of Laws).
  Royal Guards require Stirrups, Aristocracy and either Horses or Nightmares. Drama unlocks
  the Hall of Kings. Taxation adds two production at the Remnants of Patria. Code of Laws gates the
  Fugitive event. Other research prices are unchanged.
  Format 96 keeps a disabled slot to preserve indices and accepts format 95 saves. Loading
  a format 95 save
  removes the old research and Inspiration entries, returns unfinished team progress once as
  overflow and applies the alliance and tile effects according to the new prerequisites.

- **Each archetype has a job of its own** (2026-12-23; the owner: encourage balance between the
  archetypes, each with a role the others do not fill; [docs/PROMOTIONS.md](PROMOTIONS.md), "Balance and
  roles"). Measured over every class against thirteen kinds of enemy. Juggernaut: a hit takes at most
  30 HP (30% of maximum HP). Bulwark: also 3 HP off physical hits on allies behind it. Duelist: +12
  evasion and the double accuracy roll against melee only (+15 and any physical attack). Skirmisher:
  its hits take 35 accuracy from the enemy (it gained 25 evasion). Harpoonist and Abductor: pull from
  the middle row too; the catch takes +10% damage, or skips its next action after a hit at 60%. Witch
  Hunter: +50% against arcane units (+25%). Berserker: +2% damage per 1% missing HP (+1% per 2%).
  Marksman: +10 crit. Breacher: +40% against city guards, and siege engines keep their splash in an
  assault. Reaper: another attack on its first kill, +20% against the wounded (+50%). Fusillade: no
  damage penalty (-20%). Healers no longer draw Witch Hunter or Pikeman. Growth changed for eleven of
  the fifteen. Save format 102.

- **Careers replace the promotion tree on land** (2026-12-20; [docs/PROMOTIONS.md](PROMOTIONS.md)).
  In FFH2 a unit picks one promotion a level from one long list. Now a land unit that fights picks
  two and grows by itself:
  - *Two choices:* a primary archetype at level 2 and a specialty at level 3, each from three offers
    drawn from the unit's saved birthmark (a civilization's two favoured archetypes weigh triple).
    An arcane caster picks two spheres of the mana its owner has instead; each sphere's rank follows
    the caster's Channeling. A card's promotion can still be learned after both.
  - *Growth:* every level above 1 raises the unit's stats by its primary's growth. Levels are
    awarded as the experience comes, chosen for or not, and each halves the unit's damage once.
  - *An upgrade* keeps what the new unit can still learn; an archetype it cannot is chosen again.
  - *Gone on land:* the level-up picks of FFH2's tree (Combat, Drill, City Raider, Woodsman and the
    rest: their rows stay, given free by units, traits, buildings, spells and events), and the free
    spheres an adept started with for extra copies of a mana (`onUnitCreated`). Ships keep the old
    menu. Rules that read a unit's picks stop with them: Barnaxus can no longer train the Combat
    promotions that give golems Empower, and no recon unit can learn Subdue Animal (the two events
    that gave it went with the random events) or Subdue Beasts (nothing does), so no land unit
    captures the animals and beasts it defeats (a ship with Leviathan Harpoons still takes the sea's). A Satyr's
    Mesmerize Animal still takes wild animals, and Domination any living enemy.
  - *Sphere spells:* Battle Hymn, Bramble Snare, Grave Touch, Nightfall and Quake are no longer
    known from their spheres (`taught_only` in `spells.jsonc`: a card's promotion can still teach
    one). Chaos II gives a permanent random mutation. Fair Winds no longer adds 25% withdrawal.
  - *Summons strike only on their caster's action* ("Bound summons" below), and a caster never leads
    more than two bodies in a battle, with Twincast and a Summoner's doubling together
    (`unit_command_count`).
  Save format 97 added fighter appearances to battle replays.

- **Individual recruits.** Format 99 remembers male and female variants on living units,
  fallen units and battle records. Loading formats 95 through 98 gives unnamed living recruits
  a name and appearance based on their current civilization, preserves existing names and
  historical battle logs, and consumes no game or map random draws.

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
  volleys, the Sphener's heal sweeps); their `power` and `asset` values rose with them. The Sphener and the
  Repentant Angel cost 300 hammers (240 in FFH2). The other
  angels (the Angel, the Valkyrie, the Angel of Death, the Einherjar, Brigit) stay one cell.
- **Bound summons** (the owner's decisions, 2026-12-08; docs/ENGAGEMENTS.md, "Summons"): a
  caster uses exactly one summon, bound to it: its strongest by default, the one its owner binds on
  the unit panel (Bind, at no move or cast), none once released (Release). It keeps its automatic
  battle spells beside it. The summon is drawn standing with its caster on the map (glowing, in the
  squad's cells its battles call it into) and on the squad board, takes no orders, costs no upkeep
  and is never attacked apart from its caster; it joins each of the caster's battles at full health,
  and one that falls is gone until its owner's next turn. In FFH2 a summon was cast each turn as a
  map unit with a duration. Since 2026-12-20 a summon strikes only when its caster commands it
  (docs/PROMOTIONS.md; docs/ENGAGEMENTS.md, "Summons"). Save format 88.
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
    the map (Raise Skeleton, Summon Treant: `create_unit_num`) and in battle (with Twincast too, no
    more than two bodies a caster since 2026-12-20).
    Summoner's Bond (+50% HP, attack, defence, magic and magic defence on its summons, 2026-11-05)
    and the trait key `summon_promotion` are gone, and with them the AI's 3/2 on a Summoner's
    summons (`summon_turns`). Wonder's creatures and the Hall of Mirrors' copies get nothing from
    the trait.
  - **Stack buffs are auras** (new spell key `aura`, keyword Aura): Haste, Courage, Loyalty,
    Regeneration, Fair Winds, Shadowwalk, Flaming Arrows and Poisoned Blade are never cast. At the
    start of its owner's turn, after its units heal and their promotions expire, every caster that
    knows one gives its promotion to each unit of its owner on its tile that the spell would
    affect (its immunities, the promotion's unit combats), until the next turn
    (`Game::player_sync_auras`, `unit/auras.rs`; `Unit::aura_promotions`
    records what an aura gave, so a promotion from elsewhere is never taken back). An aura also
    removes what its spell removed (Haste: Slow; since 2026-12-23). The AI's
    `haste_march` is gone.
  - **Buffs a battle charm replaced are Wonder's only** (new spell key `wonder_only`): Enchanted
    Blade (Keen Edge), Rust (Corrode), Dance of Blades (Wild Edge), Blur (Shadow Veil), Stoneskin
    (Stone Ward), Slow (Chill), Valor (Aegis), Charm Person (Daze, Confusion), Blinding Light and
    Mutation are cast by no unit; the map's Wonder still casts them. The AI values them at 0.
  Save format 87.

- **"No City Flipping From Culture" also stops Loki's Disrupt from converting a city** (2026-12-08).
  Disrupt takes a city once its owner's culture there reaches 0, which is a peaceful flip from
  culture; FFH2 converted it whatever the option. With the option on, Disrupt still adds the
  hurry anger and lowers the culture, and the city stays its owner's. Disrupt takes no more culture
  than is left (2026-12-23): FFH2 went below 0, a debt that stayed with the city. Found when a 150-turn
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
    vassal formed of one's own cities, a crusade's dissolution or a
    loan general's spoils, and the hand-overs at a capture: Give and Form to a vassal, the Gift to
    its liberation player, a crusade's return to its victim or borrower) **(default,
    2026-12-07)**: the old squad as it stood, each guard keeping its damage, with its muster
    progress. A hand-over makes no guard and heals none, so passing a city on cannot restock a
    besieged city or make a conquered city's weak squad whole.

  A guard the muster makes comes at `GUARD_MUSTER_HP_PERCENT` (25) of its HP. Weak guards heal by
  the usual rule: not while the city is besieged (unless a port's harbour is open), then a guard's
  heal rate a turn. Occupation still stops the muster **(default)**; a founded city's squad is
  whole as before; barbarian cities follow the same rules. Soldiers still do not fight in the
  guards' squad (the owner's decision,
  no change). A guard is made on its city's plot without a move's effects (`unit_set_xy`, as a
  battle's summons): it pushes out or captures no unit, takes no city and sets off no
  improvement's or feature's move effect, so a culture revolt to an enemy still kills the old
  owner's units in the city (FFH2's rule) rather than the new squad capturing or withdrawing them.
- **The Armageddon ending replaces most victories** (docs/ARMAGEDDON_ENDING.md; the owner's
  design, built 2026-12-06). FFH2's Tower of Mastery, Altar of the Luonnotar, religious and
  score victories are gone, and so is the cultural victory since 2026-12-13 (next entry); the
  victories are conquest (at any time), domination
  (until the counter reaches 100), the turn limit's, and the ending's two. At 100 the counter
  stops, a timer starts (100 turns at Normal), and Carcosa rises, held by the Infernals (a new
  Infernal civilization if none is alive; since 2026-12-08, the owner's ruling: until then a
  neutral garrison held it; since 2026-12-31 they learn the world's techs then and a legion of demons arrives
  there for them, three squads and another every 10 turns, docs/ARMAGEDDON_ENDING.md). Carcosa can never be razed, traded or given away, nor
  passed to a vassal formed at its capture or later (2026-12-28). Whoever holds a
  lifeboat (Carcosa, the Tower of Mastery's city, the final Altar's city, the most legendary city
  at 100) when the timer runs out wins, several civilizations together; if no civilization that
  can win that way holds one, the Infernals, the Republic of Ash, the Sheaim and the civilization
  of Hyborem's Contract (a new ritual, not for the Infernals or the Sheaim) win (the Sheaim could
  win by a lifeboat too until 2026-12-27; until 2026-12-08: when the last lifeboat was razed,
  at once); vassals never win; a game can end with no winner. Hyborem comes at 25
  (until 2026-12-24: at 75, if the first Infernal Pact had not brought him), once. The Tower
  and the final Altar each added 20 to the counter when built until 2027-01-02.
  The Infernals, the Sheaim and the Contract's civilization can raze their own cities. The turn
  limit is the doom clock plus the timer (700 turns at Normal, 469 Quick; FFH2: 690 and 480),
  and at it the highest score wins (until 2027-01-02 the Elohim too, if in the game). The AI plays the ending
  since 2026-12-07 (`ffh-ai` `ending.rs`; docs/AI.md, "The Armageddon ending").
- **Armageddon can be averted** (docs/ARMAGEDDON_EVENTS.md; the owner's design, built 2026-12-29).
  FFH2's Armageddon events struck and were over. Here each of the eight events (20 to 90) runs for 30
  turns (Normal) at a unique feature of the map, behind guards. A land combat unit that stands there
  for 3 turns *cleanses* it for everyone or *defiles* it, which makes it fail at once and rewards the
  defiler; the Four Horsemen, Sariel, the Alpha, and the Avatar of Wrath are cleansed by killing them.
  An event nobody ends fails, for good. With more than half cleansed, the counter's 100 starts a final
  event at Seven Pines and not Armageddon; cleansing it ends the game, won by the Elohim and the
  highest score among the others (never a vassal or a civilization of the demonic side). The Elohim
  know every event and its site from the first turn. The unique features of a game's events are always
  on its map, whatever the option without unique features says.
- **The lifeboat wonders are within reach, and there is no cultural victory** (the owner's
  ruling, 2026-12-13; docs/ARMAGEDDON_ENDING.md, "The lifeboats within reach", with the
  measurements). FFH2 priced the Tower, the Altar and Legendary culture as game-winning feats of
  a 690-turn game; here the counter reached 100 by turn 300, and no AI game came near any of them.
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
  - *The demonic side gets a lifeboat only by conquest* (the owner's ruling, 2027-01-01): it cannot
    build the Tower of Mastery or the final Altar, its cities are passed over for the culture
    lifeboat, and no trade, gift, vote, revolt, or spell gives it one
    (docs/ARMAGEDDON_ENDING.md, "Lifeboats").
- **Quick is the default game speed** (the owner's decision, 2026-12-04): a new game, the
  new-game screen, `ffh` (`stats`, `autoplay`, `bench`), `ffh-stress` and the soak start at
  `GAMESPEED_QUICK` (FFH2's default was Normal) unless a speed is given (`--speed`, the screen's
  Speed). Quick is FFH2's own speed, unchanged: growth, production, research and the rest at 67%,
  480 turns to the time limit (Normal 690). It is also the baseline for testing and AI
  measurement: runs that give no speed play Quick, so measurements from before 2026-12-04 (at
  Normal) are not comparable turn for turn with later ones. Constants documented "at normal
  speed" stay so; the rules scale them by the game speed as before.
- **The Cataclysm mode is gone** (built 2026-11-26, removed 2026-12-08 in `b070ef98`): an alternate
  ruleset in crates of its own, which changed no rule of this game.
- **Starting squads, and squads that grow with technology** (the owner's ideas and decisions,
  2026-11-29 and 2026-12-01: an immediate experience of combat; docs/START.md, docs/EARLY_UNITS.md,
  docs/SIEGES.md, docs/ENGAGEMENTS.md):
  - *Every starting player begins with one field squad of three*: 2 Militia and one unit by
    civilization (`start_squads` in `civilizations.jsonc`): a Slinger; a Mender for the Bannor, the
    Elohim and the Malakim; a Mystic for the Amurites and the Sheaim; a Scout for the Hippus, the
    Clan of Embers and the Svartalfar. It stands on the starting plot as the 1st Group
    (`player_init_start_squads`), only at game setup: a player that enters later gets none. FFH2's
    free Warrior (the Khazad's two) is gone; the Settler, the Scout and the other free units stay.
    `INITIAL_BASE_FREE_UNITS` is 7 (FFH2: 4), so the squad costs no upkeep. Armies whose units were
    all killed are dropped before a new army is named. (From 2026-11-29 to 2026-12-01 the squad was
    five tier-1 units; for its first day a second squad of five held the capital, which the city
    guards made needless. docs/START.md has the measurements.)
  - *Militia* (`UNIT_MILITIA`): melee, only in the starting squads (never trained): HP 60, attack
    and defence 20, magic defence 15; upgrades to the Warrior.
  - *A squad's places* start at 3 (`ENGAGEMENT_SQUAD_PLACES_BASE`), 4 from Warfare and 5 from
    Military Strategy (`squad_places_change`; `Game::player_squad_places`), at most
    `ENGAGEMENT_SQUAD_PLACES` (5). Warfare needs only Education (Bronze Working too in FFH2);
    Military Strategy needs Warfare and Philosophy and costs 1400 (480). An army's
    places, the raid war's squad count and a city's guards follow the owner's squad. The barbarians
    follow their band size instead (3, 4, 5 by the turn).
  - *Palace Guard* (`UNIT_PALACE_GUARD`): the capital's guards (HP 60, attack and defence 35, magic
    defence 28), between the Palisade Guard and the Wall Guard; every palace gives them.
  - *Mystics and Menders need a building:* `UNIT_APPRENTICE` is called the Mystic and needs an Elder
    Council (so the Calabim, who have none, train no Mystics); `UNIT_NOVICE` is called the Mender,
    and it and the Malakim's Lightbringer need a Herbalist. The Slinger needs nothing.
- **A guarded den near every start; clearing a den pays gold** (2026-11-29, with the starting
  squads, so that they have something to fight: a lone animal is no fight for a squad, and a
  neighbour's squad at parity is one the attacker loses; docs/MAPGEN.md, "Start dens"). At setup
  every starting player gets a Lion Den (a Bear Den on tundra and snow) at plot distance 3 from its
  starting plot (4, then 5, when none fits) and a walk of at least 3 steps, on the same landmass,
  off resources, revealed to it (`place_start_dens`); none under No Barbarians or No Lairs. Its pack
  never leaves it (the improvement's `den_guards`: Lions; a Bear and Wolves; the handicap's
  `start_den_guards` places 2 of them up to Noble, 3 from Prince; unit AI city defence, and ffh-ai
  holds a barbarian garrison unit on a lair, the Goblin Forts' archers too). A unit that destroys a
  lair by entering it gains its owner the improvement's `clear_gold` (75 for the two dens since
  2026-12-17, 40 before; human or
  AI; FFH2 paid nothing): that also pays for the dens barbarian Lions and Bears make. In the lab one
  starting squad takes two Lions every time and loses 0.07 to 0.24 units, three Lions in 90-99% of
  attacks for 0.17 to 0.62 units.
- **Barbarians set out in bands sized by the turn** (the owner's decision, 2026-11-29: "have barbs
  start arriving in groups tuned to the turn number"; docs/BARBARIANS.md). A band is barbarian land
  units on one plot, one group and one squad. Its size is `BARBARIAN_BAND_SIZE` (3) up to the first
  barbarian turn, one more every `BARBARIAN_BAND_TURNS` (40, scaled by the speed's `barb_percent`)
  turns after it, at most `BARBARIAN_BAND_MAX` (5): at Noble and Normal speed 3 from turn 35, 4 from
  75, 5 from 115. (The first size was 2, then 4 from 2026-11-30, and 3 since the squads that grow,
  2026-12-01.) FFH2 made every barbarian unit singly. Three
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
  do on their duel odds. Measured over 16 games of 200 turns against the rules before, with bands
  starting at 2: civilization cities
  barbarians took or razed 35 against 37; non-animal barbarian units alive at turn 200, 42 a game
  against 32.5 (about 6 of them waiting in their cities; bands live longer than single raiders);
  bands of 4 attacked a civilization city 20 times, took it 4 times and wiped its defending squad
  14 times.
- **City guards replace Sentinels** (the owner's decision, 2026-11-30; docs/SIEGES.md). Every city
  has a guard squad of up to five guards, real units of a type set by its buildings, the highest
  rank winning (Town Guard; Palisade Guard with a Palisade; Palace Guard in a capital; Wall Guard
  with Walls or a Wall of Stone; the Living Walls' Treant Guard). FFH2 has no such units. (From
  2026-11-04 to then a walled city had two Sentinels, wall sections that stood in the defender's
  front row.) What differs from FFH2:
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
    can fight; their HP grows with the city's defence;
  - bombard: each guard takes the bombard rate, less the walls' bombard defence and
    `guard_ranged_resist`, with no floor, so a bombard can kill a guard (soldiers as before, never
    below 50%);
  - muster and the type change wait while the city is besieged; a besieged port with an open
    harbour musters at half the rate.
    Measured in the lab and in played
    games (docs/SIEGES.md, "Measured").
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
  trainable with no technology: the **Slinger** (`UNIT_SLINGER`, archer,
  20 hammers since 2026-12-30, 25 before: 80 HP, attack 25, defence 20; shoots 1 / 2 / 2; +30% damage to melee units; upgrades
  to the Archer), the **Mystic** (`UNIT_APPRENTICE`, the Apprentice until 2026-12-01; arcane, 30, in
  a city with an Elder Council: the Adept's sheet and rows
  without Channeling I, so no sphere and only the magic bolt in a battle, no experience over time,
  no free promotion pick; upgrades to the Adept, its experience kept) and the
  **Mender** (`UNIT_NOVICE`, the Novice until 2026-12-01; disciple, 30, in a city with a Herbalist:
  70 HP, attack 20, defence 10; the Disciples' rows at heal
  45%; no religion and none spread; upgrades to the Disciple of a religion its owner can train). The
  Lightbringer is the Malakim's unit of the Mender's class (`UNITCLASS_LIGHTBRINGER` is gone): the
  Mender's rows, heal and cost (30, was 60), its Sentry kept. The Grigori have no Mender, the
  barbarians only the Slinger, the Mercurians none of the three. Create Puppet needs Channeling I.
  The tier-1 units of the Scout's class (Scout, Goblin, Scorpion Clan Goblin) deal +75% damage to
  adepts and disciples and attack them first. The Warrior keeps both its upgrades. Why these
  numbers (the HP above are before the halving of the same day, "One-round battles, half the HP"
  below: the Slinger has 40, the Mender 35): a full squad has 5 places on 3 lanes, so five Warriors
  stand 3 in front and 2 behind, and a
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
- **Raids** (the owner's design, 2026-11-21; docs/RAIDS.md,
  `crates/ffh-core/src/raid.rs`). A land army at war on an enemy city's countryside may take the
  standing Raid order (`Station::Raid`): its moves end and its
  units do not besiege the city. At the end of the city owner's turn its guard (garrison and army
  squads) sallies against each raiding plot by its posture (`City::sally`: Never, Favoured: the
  forecast wins at least 600 per mille, Always), one battle per enemy squad there, fought from the
  city in the fields (open ground, no terrain or fortification terms, no moves or attack spent,
  nobody advances); raiders that lose are pushed back and their orders end. Raiders left take
  50% of the city's production and commerce (10% when every raiding plot was sallied against) as
  gold, split between the armies, raised by the raid gold modifier; 5 overrun turns strip the
  countryside for 15 turns.
- **The raid war: a limited war** (the owner's design, 2026-11-28; docs/RAIDS.md, section 13,
  `crates/ffh-core/src/raid_war.rs`). Besides a war (of conquest) a team may declare a raid war
  (`team_declare_raid`): a war with a flag, in which no city of the other side is attacked,
  engaged, bombarded, struck from range, besieged or entered (no city changes hands), and no war weariness accrues. A player's order the raid war
  alone refuses (an attack or a move onto such a city; a
  bombard of such a city **(default)**) asks to declare war instead, then goes on (2026-11-29). More than `RAID_WAR_SQUADS` (2)
  squads of a side on the other's land at the end of its turn make it a war declared by that
  side; a war declared on it does too. It ends with a peace treaty, or after
  `RAID_WAR_QUIET_TURNS` (8) turns with no squad of either side on the other's land, followed by
  a truce of `RAID_WAR_TRUCE_TURNS` (10). The Powder Charge and Siege Lines need a war of conquest.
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
  first city without one; a ship, since 2026-12-23, to a coastal city; it waits while there is none) 15 turns later at normal speed, scaled to
  the game speed, with its promotions, experience and level, at 25% health and with one more Wound,
  without its equipment, which lies where it fell (2026-12-23: the item its type starts with came
  back with it, a second copy; nor does a hero that changes owner get back an item it has lost). A
  Wound is the Wounded promotion, counted once per Wound for the rest of the game: -20% attack,
  -20% defense, -10% magic and -20% magic defense each, about one Combat promotion's worth.
  Losing the promotion (an effect that removes it) heals every Wound. A hero lost another way
  (upgraded, disbanded, captured, its civilization destroyed) is gone as before; a lent hero
  returns to its lender. FfH's immortality comes first: an immortal hero is reborn at once,
  spending it, and recovers on its next death. The Hero promotion no longer gives 1 XP a turn
  (to 100): its only purpose was levelling heroes without risking them. **Resurrection** (Life
  III, still 7 turns' delay) no longer brings back the civilization's dead hero: its caster
  chooses one of its civilization's units that died by harm in the last 20 turns (scaled to the
  speed), not a hero, a temporary summon, a city guard, equipment or a unit with an instance limit, which returns on the
  caster's plot with its promotions and experience, even if the 20 turns run out during the delay
  (2026-12-23); a captured unit is not remembered, and a ship is offered only on water or in a
  coastal city (2026-12-23; it could come back in an inland city it never left). The Shrine of
  the Champion counts a recovering hero as alive. The AI risks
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
  and nothing changes which sphere a deposit has. (Until 2026-11-29 a caster built the matching node
  to connect one: next entry.) Dispel Magic only removes unit promotions. Nodes discovered
  during play (lairs, Rites of Oghma) also get random, fixed spheres. Unique mana features and
  Wellspring keep their existing sphere or creation choice. The AI connects the resources it
  owns and values their technology, rather than choosing a sphere to turn raw mana into.
- **Mana needs no node** (the owner, 2026-11-29: building a node "just feels like busywork";
  "Don't require the mana node to have stuff built on it, just block off other improvements and
  have the mana node grant whatever its thing is at the relevant magic tech"; "we can remove the
  ability to build mana nodes anywhere, ever"). Code: `crates/ffh-core/src/mana.rs`.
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
    on the mana's own plot, and Fire's can burn it: no node build has cleared it. (None of them
    comes up since the random events went: "No random events" below.)
  - Ice (Letum Frigus) is not a sphere with a technology and works as before, through its site.

  Save format 80.

- **Assaults: pressing on at a city** (the owner's decision, 2026-11-29; docs/ENGAGEMENTS.md,
  "Pressing on at a city"). A unit that attacked a city, and lives, may attack it again the same
  turn at no movement: `ENGAGEMENT_ASSAULT_BATTLES` (3) battles against it a turn, each an ordinary
  battle (the player: Press on after a battle; the AI: its attack test again). Only the first costs
  the attack; Blitz keeps its extra attack for another plot. One battle never took a defended city
  (0 in 400); pressing on, a
  squad with an edge takes an unwalled one in 48 to 76% of turns, a walled one in 4.5%.
- **One-round battles, half the HP** (the owner's decision, 2026-11-29; docs/ENGAGEMENTS.md, "One
  round, half the HP"). A formation battle is one round (`ENGAGEMENT_ROUNDS` 1: three rounds until
  2026-11-21, two until this), and every unit's stat sheet HP is halved, rounded half up (a
  frontline unit 120 -> 60, a large one 180 -> 90; the cards' units likewise). Why:
  battles are half as long to watch; the same share of an army falls, since a battle's hits are
  halved with the HP (an even hit still takes 20 HP: three kill a frontline unit, six did); speed
  counts for more. What was tied to round 1 now covers the battle or its first pass:
  `ENGAGEMENT_CHARGE_BONUS` 100 -> 50, over the whole battle (measured: it keeps the mounted
  squads' margin where it was); units wading a river (no `bRiver`) act at their speed less
  `ENGAGEMENT_WADING_SPEED_PENALTY` (6), never below 0, in place of 50% damage in round 1; every
  fighter
  casts one charm or hex it knows as the battle opens, for no action, and its SPELL actions are
  its damage spell or heal; `round_percent` is `pass_percent` (the same values by pass);
  `ENGAGEMENT_MISSILE_PERCENT` 50 -> 25
  and a ship's shore fire half a SHOOT hit; `ENGAGEMENT_HILLS_ATTACKER_PERCENT` 85 -> 75 (an edge
  compounds less in one round: measured, it keeps the hills where they were). Unchanged: base
  damage, heals, armor, first strikes and the hits that are a percent of max HP (the defensive
  strike, the Halo).

- **Squads; frontage gone; the ground's own rules** (the owner's decision, 2026-11-21;
  docs/ENGAGEMENTS.md, "Squads" and "The ground"). Every land fighting unit stands in a squad: a
  grid of 3 rows by 3 lanes holding its owner's squad places (3 to 5: "Starting squads" above), a
  large unit 2, kept
  between battles. Armies and garrisons are divided into squads, Auto (the auto formation) until
  the player hand-sets one; a new unit joins the first squad with room and a free cell in its best
  row, else forms a squad of one; auto-sort deals chosen squads into as few as hold them, all but
  the last full (2026-12-30). One
  battle is one squad against one squad (it was up to 8 units a side, 10 on open land, 6 in forest,
  jungle and on hills): the order names the attacking squad (else the strongest); the defenders
  field, of the squads that fought the fewest battles this turn, the one with the best result over
  `ENGAGEMENT_DEFENSE_PICK_RUNS` (6) battles on a private RNG. A side's places are those of the
  owner of the squad that fights, on a tile shared by two players too (2026-12-19). With the same
  day's result rule (a
  lost battle outside a city pushes every defender on the plot back), one squad's lost battle moves
  the whole stack off the plot, its reserve squads too. The number of units that fight no longer
  depends on the ground. The ground's lines instead: in a forest or jungle stabs deal 150% and large
  units 75%; on open flat land large units deal 120%; on hills the attacker's charges lose their
  bonus; a marsh stops charges and large units deal 75%; a river slows the attackers that wade it
  ("One-round battles" above). The standing battle tactics of 2026-11-09 (Line, Charge, Volley,
  Vanguard; docs/TACTICS.md) went with it: every Auto squad stands as the Line did. The proposal's
  longer battles on open ground were not built. Save format 57.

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
  A world spell with no target (Warcry, Rally, and twelve more, then Worldbreak too) takes effect at the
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
  route or feature, and whose terrain does not change (Scorch, Vitalize, Call Blizzard and Hellfire
  are not cast there, 2026-12-23); land units cross it at a cost of 1; ships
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
  Frozen Passage, Raging Seas and The Tithe, and 60 for The Cull; each completion by the player
  doubles the next cost (no cap on the count). A completion casts the spell or leaves the owner one
  pending cast ("World spells: no held charge" above; for the first day it left a charge in the
  city). A player builds the ritual in one city at a time. Every player is told when one begins, is
  abandoned or completes. The Sanctuary's is not built while the Elohim's Sanctuary holds.
  `GAMEOPTION_NO_WORLD_SPELLS` forbids the rituals too. Birthright Regained, which in FFH2 let the
  world spell be cast again, undoes one doubling of the ritual's cost and needs a completion
  (`Player::world_ritual_refunds`); `FEAT_GLOBAL_SPELL` is no longer read or written. Why: a world
  spell becomes a recurring decision with a price, which every player sees coming.
- **Calabim: weaker vampires** (2027-01-01, the owner's design; save format 125). Vampirism gives no
  attack or defense (FFH2: +10%; the +10% magic defense and +5 healing stay), and its units take 50%
  more holy damage, as the Undead do. A Feast gives half the experience, rounded up: 1 for every 2 of
  the city's remaining population above 2 (FFH2: 1 for each; `feast_experience`). Why: in 211
  computer-played games the Calabim won 56% of theirs, more than any other civilization,
  with armies that held 2.6 times the experience of the others' at turn 200.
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
  wolf for every combat unit. The Cull (Ritual: The Cull, cost 60; its cast made by any unit)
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
  longer needs an arcane (Adept-line) unit, nor any unit: the player places it when the ritual
  completes (`SpellInfo::place_on_charge`, `Game::player_place`: the pending cast spent, the cast
  counted and
  announced, the node placed; no unit loses its action, no miscast). No unit can cast it. The
  human's placement opens by itself when the ritual completes (docs/HUMAN.md, "World rituals").
  **Ritual: Wellspring needs Knowledge of the Ether** (the owner's decision, 2026-11-12;
  `tech_prereq` in projects.jsonc). Fire and Death nodes count only once the team knows it
  (`tech_city_trade`; the other 15 typed manas need no tech), so a Wellspring before it could
  place a node that gave nothing. The production list shows the ritual disabled, `Requires Knowledge
  of the Ether.`

- **Raging Seas is a storm the Lanun steer; Mother Lode is replaced by The Delve** (the owner's
  decision, 2026-11-11; save format 38). Raging Seas (FFH2: 75 cold damage, two draws, to every
  non-Lanun unit next to water in the world, and a 26% chance to wreck each non-Lanun coastal
  improvement) is cast at a water plot the Lanun have seen: a storm over the plots within 2 plots
  of it for 15 turns, one per player at a time; at the start of each Lanun turn each unit of
  another team in it, at sea or on land next to water, takes about 20 cold damage, less its resistance (`unit_do_damage`; land
  units at most to 75% damage, ships can sink). Steer the Storm (a world action of any Lanun unit)
  moves its centre up to 2 plots, onto water the Lanun have seen, once a turn. Mother Lode (25 gold a mine, a 10% chance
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
- **The Economy civics each have one use** (2027-01-01, the owner's design; save format 126). Before, computer
  players held Agrarianism about 180 of a game's 278 turns, Conquest and Mercantilism 3 each, and forcing either
  of those on an empire cost it 6 to 9% of its score over 45 turns.
  - *Agrarianism*, for growing early: cities need half the food to grow (`growth_food_modifier` -50). It gave
    farms +1 food and -1 production, and cities +1 health, which was worth having all game; faster growth is
    worth nothing to a grown city. Adopting or leaving it scales each city's stored food with the food it
    needs, so a change of civics grows no city by itself.
  - *Conquest*, for war: +25% production of military units, in place of the surplus food that went into them
    (`military_food_production`, now gone), which stopped the cities' growth and made no larger armies. New
    units keep +2 experience.
  - *Foreign Trade*, for living on trade: no longer -10% gold.
  - *Mercantilism*, for an economy without foreign trade: every city gets +4 food, +2 happiness, and a slot for
    each type of specialist that earns Great People points (`city_food`, `city_happiness`,
    `specialist_slots`), in place of +20% gold (worth most to whoever researches least) and +1 happiness from
    Markets. It still closes foreign routes.
- **The Labor civics each have one use** (2027-01-01, the owner's design; save format 127). Tribalism,
  Apprenticeship, Slavery, and Military State keep their rules. Caste System and Guilds were both for
  specialists, and a game's empires gained nothing measurable from most of the seven.
  - *Arete*, for making a few exceptional things: +40% production of world, team, and national wonders and of
    rituals (`wonder_production_modifier`, `ritual_production_modifier`), and mines give +2 production (were +1).
  - *Caste System*, for living off the land: farms give +1 production and cities get -50% Great People birth rate.
    It lost +1 research and +2 culture per specialist, and the unhappiness in the largest cities. Workers still
    work 50% faster.
  - *Guilds*, for built-up cities: each Market, Forge, Harbor, Inn, Tavern, and Theatre gives +2 production and +2
    gold (`guild_buildings`, `guild_building_yields`, `guild_building_commerces`, before the city's percentages),
    and military units take -15% production. It no longer lifts the limits on specialists.
  - *Conquest* (Economy) pays for its +25% military production: -25% production of buildings (wonders with
    them) and of rituals (`building_production_modifier`, `ritual_production_modifier`).
  - C++ kept a building's or a project's own modifier (`getProductionModifier`) at 0 or more, which would have made
    that penalty nothing in most cities; the city's total is what stops at 0 now.
- **Three governments worth their technologies** (2027-01-02, the owner's design; save format 132). Theocracy,
  Magocracy, and Republic come late and were almost never adopted. Aristocracy is unchanged.
  - *Theocracy*, for an empire of one faith: a city where the state religion is the only religion gives +20%
    production and commerce (`one_faith_yield_modifiers`). Wars against empires with another state religion cause no
    war weariness unhappiness (`no_religious_war_weariness`; an empire with no state religion is not one of them).
    New Disciple units get +4 experience (`unit_combat_experience`), beside the +2 every unit gets in a city with the
    state religion. A priest (a Disciple unit with Channeling II) casts Inquisition without the Inquisitor promotion
    (`priest_spells`), which since the class careers no land unit can pick: otherwise nothing could remove the other
    religions. A holy city keeps its religion, so another religion's holy city never gets the bonus.
  - *Magocracy*, for mages: +5 research from each Mage Guild and from each worked tile with mana (`guild_buildings`,
    `guild_building_commerces`, `mana_tile_research`; before the city's percentages), in place of +10% research in
    every city. Adepts still cost half, other units 25% more.
  - *Republic*, for peace: +10% commerce while at peace (`peace_commerce_modifier`). A raid war is not a war here
    (`Game::team_at_peace`).
- **Five Cultural Values with a use each** (2027-01-02, the owner's design; save format 135). In eight whole games
  before, Social Order was never run and Pacifism 5% of the time. Nationhood, Religion, Crusade, and Sacrifice the
  Weak are unchanged.
  - *Liberty*, for culture: each city's free specialist is a Bard (`free_specialists`), not one of any type. It still
    allows unlimited Bards and gives +100% culture.
  - *Scholarship*, for cities full of specialists: +2 research per specialist (was +1), beside +10% research.
  - *Social Order*, for a settled empire under the Order, with courts and defended cities: +3 production and +3 gold
    from each Courthouse and Basilica (`guild_buildings`; a Governor's Manor is a Courthouse), and +50% defense in
    every city (`all_city_defense`), which the HP of its guards follow (docs/SIEGES.md). It keeps its happiness from
    garrisons, Courthouses, and Basilicas. It comes with Orders from Heaven, the Order's own technology, in place of
    Religious Law. For a few hours (save format 135) it gave -25% city maintenance instead: still no empire ran it in
    eight games, and a larger cut would have taken the use of City States and Aristocracy. The defense is not one more
    guard, since cities had 4 to 4.75 of their 5 by the time an empire followed the Order. Save format 136.
  - *Pacifism*, for Great People early: every city gives 2 Great People points a turn toward a Great Prophet
    (`city_great_people_rates`), before the civic's +50%, which alone did nothing in a city without specialists.
  - *Consumption*, for an empire rich in resources: +1 gold in each city for each luxury it has (`luxury_commerces`,
    before the city's percentages), in place of +20% gold, which was worth most to whoever researches least. A luxury is
    a resource, except mana, that gives happiness (`mana::is_luxury`). Empires' cities had 1.3 of them each on turn
    90, 2.8 on turn 160, and 3.6 on turn 220, so it pays about 7, 27, and 45 gold a turn where 20% paid 3, 17, and 17.
  - An outpost gets none of this until it is raised to a city.
- **Theocracy comes with Priesthood** (2027-01-02, the owner's design), in place of Religious Law. Empires that ran it
  reached it on about turn 245 of 275.
- **Slavery's rush turns food into production** (2027-01-02, the owner's design; save format 130). Rushing with
  population gives 45 production a citizen (was 30), on an item with no production yet too (FFH2 gave a third less
  there, and still asks 50% more gold), and its unhappiness does not stack: each use sets the city's timer to 10
  turns, so rushes leave 1 unhappiness between them. Each one added 10 turns before, and 1 unhappiness for each 10.
  What spells (Feast, Disrupt, Inquisition) and the vote Fund Dissidents add to the same timer still stacks. A citizen
  of a size 6 city takes 30 food to grow back, so 30 production was break-even at best; an empire under Slavery rushed
  about once in 8 turns. The city perk Willing Hands needs Slavery now and gives 30 more a citizen, in place of
  rushing under any civic without unhappiness. It is not offered to an empire that can never run Slavery.
- **No favorite civics** (2027-01-02, the owner's order). Every leader had a favorite civic, which its AI
  preferred whatever the civic did for the empire. The field is gone from every leader, with the attitude it gave
  in FFH2 to those who ran it and the demand that another empire adopt it (this game's AI used neither). An AI
  now picks civics only by what they do.
- **No civic upkeep** (2027-01-02, the owner's order; save format 128). A civic cost gold by its level (low,
  medium, high), the population, and the number of cities. All of an empire's civics together took 7 to 8% of its
  commerce around turns 100 to 140 and 5% at turn 240, and a high civic only about 2% more than a low one, so the
  screen made much of a cost that decided nothing. What a civic costs is its technologies, its own drawbacks, and the
  anarchy of a change.
  The table `upkeeps.jsonc`, the civics' `upkeep`, and the handicaps' two percentages are gone. The trait Organized
  took -50% off it; it gives -25% city maintenance now (`TraitInfo::maintenance_modifier`, both the distance and the
  number of cities).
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
- **Orders to several armies and groups** (2026-12-22, docs/ARMIES.md, "Orders to several"). A
  player's order to a selection goes to each selected army and group separately. Civ4 joins the
  whole selection into one group first, which here silently merged armies, or put a squad into an
  army. An attack order is still one battle; the others follow when the tile is clear. Merging
  never ends an army: one that meets a plain group takes it in, whichever was selected.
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
  casters and heroes keep hand-picked promotions. Since 2026-12-23 a card promotion its controller
  leaves (one that would harm the unit) stays open; only a career choice is taken without one.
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
  levels, foreign-culture anger, revolt and flip. There are no cultural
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
  no occupation turns; since 2026-12-23 also none that the conqueror's own civilization has no
  version of), to a new vassal of the old owner's civilization (with the old owner's culture), or
  give it to an existing Dominion of that civilization. Why (the owner): puppet
  states are thematic. (A first version held the city until the war ended; built and dropped the
  same day.)
- **A capitulation is forced by holding the capital** (the owner's decision, 2026-12-31;
  docs/VASSALS.md section 7, save format 119): whoever holds the capital an enemy had when their war
  began for 5 turns, plus 1 for each city it still has, may demand its capitulation, which cannot be
  refused. FFH2's AI gave up on its own judgement of the war, which nobody could see or work
  towards; it no longer does, and there is no other capitulation. While the capital is held, its old
  owner becomes nobody else's vassal. Why (the owner): "an objective system by which a civ can force
  capitulation instead of just vague diplomacy modifiers". Only until the Armageddon Counter reaches
  100 (the owner, 2026-12-31): a civilization with a lifeboat ready is not forced out of the ending.
- **Vassal control, tribute, auto resources, palace mana, and diplomatic bloc** (the owner's
  decisions, 2026-12-01; docs/VASSALS.md section 6, save format 84). Dominions and Tributaries: the
  entry at the top.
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
  - *Commerce tribute (10% / 0%; since 2027-01-02 Tributaries only)*: vassals on `Economy` or `Steady` pay 10% of commerce per turn to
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
- **No army supply rule** (docs/SUPPLY.md; the owner's decision, 2026-11-29): an army in the field
  heals as FFH2's units do, wherever it is, and nothing gives a reason to build roads behind a
  campaign. From 2026-11-10 an army outside its owner's borders had needed a supply line over land,
  and before that to stand within a range of the trade network; both were removed as complicated and
  rarely decisive, and neither comes back. Save format 79.
- **Armies held in an invested city** (the owner's decision, 2026-11-23; docs/SIEGES.md, "Armies
  held in an invested city"): a land unit of a land army standing in an invested city of its team
  leaves the city only to attack until the investment ends. Kept when supply lines were removed
  **(default)**.
- **Starving invested garrisons** (docs/SIEGES.md, "Investment and garrison starvation"): a saved
  city counter advances under at least 3 visible non-animal adjacent enemy land soldiers and half
  its physical defending force, rounded up. An open harbour prevents it. Two turns of Hunger
  (`SIEGE_HUNGER_TURNS`) block all healing; later turns take 10% HP down to 25% and reduce battle
  damage by 25%. Applies to every physical unit in the city but its guards. One relieved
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
  land, does not heal, fortify, cast, build or found, sees 1 plot (a land unit at sea,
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
  sea is closed to a team when an enemy has
  strength there and at least twice the team's. In a closed sea the team cannot work the water plots
  and its trade does not cross them; a coastal city all of whose seas are closed is blockaded.
  *Interception*: a group that steps onto a plot of a sea where an enemy patrols is attacked once
  by that enemy's strongest ship on Patrol there with at least 50% odds (a duel, the ship does not
  move; each ship once a turn). *A port under siege* with an open harbour heals its units and
  musters its guards at half the city's rate (docs/SIEGES.md). *Shore fire*: before a battle on
  land, up
  to 3 warships with a bombard rate per side on the water next to it fire once each (once a turn),
  a SHOOT hit each that never takes a unit below 1 HP. Save format 34.
- **The sea, phase 3: fleets** (docs/NAVAL.md, section 7; 2026-11-11, the owner's direction). A
  player's warships and ships with cargo room serve in named fleets ("1st Fleet"), the armies'
  container at sea (`Army::domain`): kept in one group, formed, split, joined, merged, renamed,
  disbanded (the ships sail to the nearest port, then belong to no fleet), a coastal city's
  waypoint (its ships sail to the fleet), upgrade all;
  no garrison (a ship in port in no fleet is simply a ship; a lone ship at sea is a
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
- **Engagement combat** (docs/ENGAGEMENTS.md; the owner's Ogre Battle-style engagements,
  2026-10-31): a land attack is a **formation battle** between two squads, not a duel. Each side
  stands on a grid of three rows and three lanes, the attacker in the formation its order gives (the
  player's) or the rules' auto formation, the defender in its squad's; large units (giants,
  elephants, dragons, golems, treants, ...) fill two cells. A unit's kind and role (Frontline,
  Screen, Flanker, Assassin, Archer, Siege, Arcane, Divine) say what it does from each row (strike,
  charge, stab, shoot, bombard, cast, heal), its stat sheet how fast and how well;
  units of tier 4 and heroes act once more. Fear sits units out (defensive strikes opened the
  battle until 2027-01-01), then come passes, fastest first,
  every hit landing at once: melee reaches the front of a lane, shots, spells and stones its back,
  stabs anyone, a cavalry charge anyone in the field (+50%); each unit
  takes the units within a lane of it first, then the kill on offer or the most hurt; misses, crits
  and knock-backs; collateral damage splashes its hits on the target's neighbours (Barrage
  strengthens it, Drill's protection weakens it); a withdrawal
  replaces a killing hit (never a city's defenders). The ground: a city halves the attacker's
  arrows, a forest or jungle halves arrows and stones and stops flanking, hills weaken the
  attacker's hits and strengthen the defender's arrows; the plot's own defence is in the units'
  numbers ("Place bonuses" below). Who wins and when the plot falls is the next entry.
  Kill credit per kill (G2) and the post-battle effects as for a duel's winner; no Fear rout.
  Ships and air units keep the duel; missiles strike one unit. Save format 10.
- **A battle has a loser; the losing defenders are pushed back** (the owner's rules, 2026-11-21;
  docs/ENGAGEMENTS.md, "The engagement", step 6). The loser is found by the first of three rules
  that tells the sides apart: (1) a side all of whose units in the battle fell loses; (2) the side
  with more units fallen loses; (3) the side that lost more HP loses (every one of its units' HP
  when the engagement began less its HP at the end: a fallen unit's all of it, a withdrawn one's
  all it had left, as its withdrawal took the place of a killing hit; heals in the battle taken
  back; the opening's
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
- **Sieges** (docs/SIEGES.md; the owner's design, 2026-11-04). A city with an enemy land unit next
  to it is besieged: its units get no heal from the city, and its guards neither heal nor muster. A
  bombard hits the guards
  (its rate less the walls' bombard defence, in percent of their HP) and the soldiers (half that,
  never below half their HP), no longer the city's defence. A walled city with no soldiers still
  fights, with its guards. Each kill's XP is shared equally by the killing side's units in the
  battle (it was shared by damage dealt). Save format 14.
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
  one extra draft every 10 turns (Normal speed) without unhappiness, leaving 3 population; gold rushing needs no civic. Offers and trained-unit provenance are saved (format 41); older saves
  are not converted. **Rebalanced 2026-12-29** (docs/SPECIALTIES.md, section 3.6): 10 of the 16
  perks' numbers or conditions changed. The building tiers themselves (their data, the 276 tier variants of the
  buildings, each city's tiers, the tier rules of the civilization buildings and the governors'
  role suitability) were removed on 2026-12-10 (the owner: "we retired all suitability, delete
  it"); play did not change, every city having been Standard since 2026-11-15.

- **Battle spells** (docs/ENGAGEMENTS.md, "Battle spells"; the owner's decisions, 2026-11-05).
  Fire II's Fireball and Air II's Maelstrom are cast only in formation battles, by their caster's
  spell actions in place of the magic bolt: fire or lightning damage (cut by the target's
  resistance) with the 50% splash on adjacent units, as the other damage spells known in battle.
  They are no longer cast on the map (FFH2: Fireball summoned a missile that struck a plot and
  died; Maelstrom did 15 lightning damage, to 30%, to the units within 2 plots, as the map's Wonder still
  does when it draws it). A unit with magic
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
  the Mud Golem, the Work Boat; not the Slave) is automated (`AUTOMATE_BUILD`) and its
  owner cannot take it off: adopting such a civic automates them all with one message
  (`City States: workers are automated.`), a worker gained is automated, and the owner's orders
  about its work, its moves and its automation are refused with that text (`crates/ffh-core/src/workers.rs`);
  it may still be disbanded, cast its spells, be promoted, upgraded or gifted. Leaving the civic
  changes no worker. A governed city's governor trains no Worker or Work Boat: they are the
  player's empire orders (docs/GOVERNORS.md). Soldiers build nothing, as in FFH2: the Wonders'
  builds (Siege Lines, Canals, the Trading Post) are workers' builds.
  Fields (the improvements marked `field`) are raided through their city: see the
  Raids entry above. Save format 69 (the crews' state removed).

- **The decks / True Wonders** (docs/CARDS.md, docs/STRONGHOLD_WONDERS.md):
  - **Wonders in barbarian strongholds** (2026-12-17 and 2026-12-18; "True Wonder" in the code).
    When the map is made, `civilizations + 2` strongholds (3 to 12) are founded for the barbarians,
    none under No Barbarians: a quarter of them tier III and half of the rest tier II, at least one
    of each, the others tier I (`place_wonder_strongholds`). Each holds a different Wonder drawn
    from its tier's share of the 53, a card technology with a lasting effect.
    - *Holding the city is having the Wonder:* the holder's team knows its technology while it holds
      the city; losing or razing the city takes it back, with a civic it opened. A Wonder's
      technology is never researched or traded. The national or world wonder it unlocks stands in
      the stronghold already, always survives the capture and can be built nowhere else. A faith's
      Wonder spreads its religion to three of its captor's cities.
    - *The garrison* is the two archers of any barbarian city and, tier I: 2 Warriors and an Archer
      behind a Palisade; II: 2 Axemen, 2 Archers and an Adept behind Walls; III: 2 Champions, a Hill
      Giant, 2 Longbowmen and a Mage behind Walls, with a Mage Guild; population 2, 4 and 6, and the
      City Garrison and Combat promotions by tier. A stronghold trains only what refills that
      garrison, and never the Acheron or Tumtum (2026-12-18, **default**).
    - *It changes hands only by capture* (2026-12-19). In FFH2 a barbarian city revolts to the
      civilization whose culture leads on its plot, with no garrison test; a stronghold never
      revolts, Loki's Disrupt never flips one and Hyborem's Whisper never gives one (**defaults**,
      on the owner's direction that a stronghold need some commitment: 54 of 90 strongholds taken in
      24 games had needed no fight). Rantine's Convert City still takes one and consumes him (the
      owner's rule, 2026-12-19); converting any other barbarian city leaves him alive, as in FFH2.
    - *What they replaced:* from 2026-11-07 a great person could discover a card from its suit's
      deck (`SPELL_DISCOVER_CARD`), a technology its team then kept. Great people carry no cards
      now. Of the 104 cards, 53 are the Wonders, 50 are in the data but in no game ("Cards out of
      play" below) and Magocracy is an ordinary civic.
  - **The Armageddon deck.** FFH2's fixed Armageddon events become cards dealt face down to the
    counter's slots (10, 20, ... 90, 100) on the first turn: one card a slot, a chain's stages in
    the later slots they name. FFH2's events are cards: Blight 30, the Four Horsemen 40-50-60-70
    as one chain, Hellfire 80, Wrath 90, Apocalypse 100. They no longer all come in every game.
    Since 2026-12-29 each is an event with a site ("Armageddon can be averted", above). FFH2's message at 10 (`EVENTTRIGGER_ARMAGEDDON`) is gone.
  - **The doom clock** (the owner's decision, 2026-11-21): the Armageddon counter also rises
    with time, by its limit spread evenly over 600 turns at Normal speed (scaled by the speed's
    `victory_delay_percent`: 402 Quick, 900 Epic, 1800 Marathon), each game turn before the deck is
    checked (`doom_clock_tick`, `deck/doom.rs`). FFH2 had no timed rise: the counter moved only
    on events, and AI games reached 1-13 by turn 300 (12 games, 4 civilizations, Small map), so
    most of the deck never played. Now the clock alone brings it to 100 (the deck's ending) by
    turn 600; events bring that sooner, and only what lowers the counter puts it off. The
    counter's tooltip gives the clock's rate (`doom_clock_calc`).
    The clock took 300 turns until 2026-12-22, when the owner halved its rate. At 300 the clock
    gave 76 of the 100 points and AI games at Quick (201 turns) reached 100 at turn 150 at the
    median and ended at 218. At 600 they reach it at turn 228 and end at 293 (the same 47 seeds): the
    clock gives 57 points, and the rest comes sooner than the clock alone would bring it. The ending's timer keeps its
    length (`TIMER_DIVISOR` 3 to 6: 100 turns at Normal), and the turn limit is the longer clock
    plus the timer (700 turns at Normal, 469 Quick; it was 400 and 268). A save from before
    (format 99 and older) that has the old turn limit takes the new one when loaded; its counter
    stays where it is and rises at the new rate.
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
  - **Magocracy** (2026-12-19) is a Government civic that Sorcery opens: arcane units at half cost,
    other units at +25%, and research from Mage Guilds and mana tiles (+10% research in every city
    until 2027-01-02; "Three governments worth their technologies" above). It is in no stronghold (it was a card,
    then a Wonder). FFH2 has no such civic.
  - **The Wonders' rules** (the name on the map; numbers and requirements in
    docs/STRONGHOLD_WONDERS.md and the card files, the data keys in docs/CARDS.md section 2). "The
    holder" is the civilization that holds the stronghold; a unit it "opens" is trained in any of
    the holder's cities, a national unit unless said otherwise.
    - *Movement and the map.* Wall of the Kings: land units at war with the holder, and barbarians,
      end their move when they enter its borders. Labyrinth of the Wilds: the holder's units cross
      forest and jungle in its borders as open ground; enemies that start their turn in such a plot
      there have a move less (never below one). Stairway to the Peaks: the holder's land units enter
      peaks at 3 moves, with +50% defence and sight 3 there. The Ferryman's Bell: its land units
      cross a one-plot strait (water with land on two opposite sides) as land. Giant's Causeway:
      Work Boats build a Causeway on a Coast plot next to land (the boat is used up); land units
      walk over it, with +50% defence (not in another civilization's waters), and ships cannot enter it. The Great Locks: workers dig a
      Canal on a land plot in the holder's borders next to water or another canal; ships enter it
      unless it is in the land of a civilization at war with them, and cannot defend there. The
      Frontier Charter: workers build a Trading Post outside every border, 3 plots or more from
      every city; its plot and the land around it are the builder's territory whatever the culture,
      until it is destroyed. Dome of the Second Sky: its holder's team sees every mana plot, unique
      feature, goody hut and lair that spawns units (not Dungeons or Ship Wrecks); recon units trained there have +1 sight. Tower of Storms: the
      Weather Engine ritual (300, repeatable) spends each completion on a Blizzard (no healing, a
      move less), a Storm (Shoot and Bombard deal half damage) or a Fog (no Shoot in a battle's
      first pass; units hidden from afar) over 5 plots around a plot within 10 of the city, for the
      rest of the turn and the next 5.
    - *Sieges.* Siege Engineers' Guild: workers build Siege Lines next to a city of a civilization
      at war with the builder, in its land too; the holder's units on them heal as in a city.
      Sappers' Powder Mill: the Powder Charge (2) kills every guard of an adjacent city at war, with
      no battle, and is used up. Arcane Fortress: its city's guards take 50% less from bombards,
      Bombard and Shoot (`guard_ranged_resist`). Living Walls: its city's guards are Treant Guards
      (HP 90, attack 100). Brazier of the Archers: the Fire Arrows promotion, +100% damage to guards
      (`damage_vs_guards`). Forge of the Colossus: the Siege Colossus (one, tier 4, large) bombards
      in the first pass, then strikes with trample, +100% to guards; on the map it bombards a city
      up to 2 plots away, which counts as besieged until its next turn. Great Ballista Works: the
      Siege Ballista (tier 2, not national), whose Bombard pierces the lane and can kill. Junil's
      Hall of Mercy: the holder's conquests keep every capturable building and lose no population.
    - *Units.* Garden of Familiars: the Familiar (4) is bound to the highest-level caster in its
      stack that no other Familiar holds (not while its own caster is there) and, when both fight in the same squad, takes the first spell or shot aimed at it; the
      caster gains 1 XP a turn beside it. Homunculus Vats: its city trains the Homunculus (3), a caster with one
      battle spell of its owner's choice. Lantern of Lugus: the Dawnbringer (2), an archer whose
      shots deal holy damage and who sees invisible units within 2 plots. Drums of the Fearless: the
      War Drummer (2); while it fights, its side is immune to fear and has +1 speed in the first
      pass. Quarry of Walking Stones: the Cairn Golem (3) becomes a permanent Cairn on a hill: +75%
      defence for the defender there, +2 sight. Citadel of Runes: the Runeguard (4), immune in battle
      to spell damage, charms and hexes. Gryphon Eyrie: Gryphon Riders (4, with a Stable) fly,
      cannot end a turn over water, and charge any enemy on any ground. Hall of False Banners: the
      Masker (2) raises false colours over its stack for a turn: the stack may attack units of a
      civilization at peace on land with no declaration; the battle declares the war, and its
      defenders get no fortification. Shrine of Whispers: while a Whisperer
      (2) is in the line at the start, the enemy unit with the highest attack hits its own side in
      the first pass. Witch Hunters' Lodge: the Witch-Hunter (3) stabs, +100% damage to adepts and
      disciples, which it attacks first; immune to hexes. Ceridwen's Lute: the Lutist (2), whose hex
      makes the units of the enemy's rearmost row in use skip their next action. Mirror of a
      Thousand Faces: the Host Illusionist (2) puts 4 illusory soldiers in its side's free cells,
      which do not act and die to any spell (until 2026-12-23 its row had a minimum level, so no
      city could train it). Clockwork Foundry: the Automaton (6), not alive, immune
      to charms and hexes, gains no experience and heals only in a city with a Forge. Bastion
      Workshop: the Bastion (one) cannot attack; its side's units have +50% defence when its plot is
      attacked (`battle_defender_defense`). Gate of Agares: the Herald of Agares (one, in a city
      with the Ashen Veil), a tier 4 demon with Fear. Mercenaries' Treasury: the Paymaster (1) buys
      an adjacent enemy land unit, barbarians included (not a hero or a world unit), for three
      times its hammer cost. Elemental
      Foundry: its city trains Air, Earth, Fire and Water Elementals at 300 with that mana, one of
      each, then at 500%. Gilded Legion Hall: its city chooses a civilization its owner has met and
      trains that civilization's units at 150% cost. The Wild Menagerie: Beast Markets train Bears
      (75), Lions (50) and Tigers (75).
    - *Promotions* (a land unit learns them after its career, docs/PROMOTIONS.md). Court of Dancing
      Blades: Wardance (melee, level 5), whose first Strike or Charge cleaves. Hall of Shields:
      Shieldbearer (melee, level 3) takes the shots, stones and damage spells aimed down its lane, at 50% less.
      Blade of Dispelling: Spellbreaker (melee, level 2), +100% damage to temporary summons and illusions,
      whose hits end the target's charms and dispellable promotions for the battle. Spellsword
      Academy: Spellsword (melee, level 3; six spells, one each) casts its spell in place of its
      first strike, with half its attack as its magic. Halo of Resurrection: Halo (disciples that heal, level
      3) brings back the first of its side to fall, once a battle, at 25% HP. Tower of Evocation:
      Evoker (casters, level 4), +50% spell damage, no charm, hex or heal. Sanctum of Abjuration:
      Abjurer (casters, level 4): enemy hexes do not reach its side, and the enemy's charms end at
      the second pass. The Great Lodestone: Gravity Well (casters with Earth I) turns the enemy's
      charges into strikes. Codex of Contingencies: a mage holds one of two, spent when it fires:
      Strike (it casts its damage spell before the battle when its plot is attacked) or Recall (a
      killing hit sends it to the capital with 1 HP). College of Battle Magic: Battlemage (mages,
      level 5), whose damage spells hit the target's whole row, and who casts as many from the
      front. Spire of the Archmagi: a caster with Channeling I trained in its city takes one sphere I promotion of a
      mana its owner has. Harpoon of the Deep: Leviathan Harpoons (ships), double naval damage
      against sea beasts and the largest ships; the ship captures the Kraken or Leviathan it
      defeats.
    - *Cities and commerce.* Maponos's Cradle: +2 food, and a free Settler every 20 turns (a Worker
      when no city site on its landmass is free within 10 plots). Chalice of Rebirth: the Font of Rebirth, a
      building: the first time a land unit of its owner would die in a battle on land within 3 plots, it is
      carried to the city at 10% HP; a second death is final. Anvil of Fire and Storm: a Fire Forge
      (Fire mana) or a Storm Forge (Air mana), one a city: units trained there (not ships, nor units
      that learn no promotions, as Automatons and every golem but Barnaxus) deal fire or lightning
      damage with their physical attack and are immune to it. Admiralty Prize Court: the
      holder's ships capture half the ships they defeat. Orrery of Ceridwen: +2 research per 10
      points of the Armageddon counter, and its holder sees the next two Armageddon events and their sites.
    - A charm or hex aimed at the "rear" lands on the side's rearmost row in use; a unit holds at
      most one battle-spell promotion and one strike-spell promotion.
    - Map generation draws no random number for a card's improvement that never appears.
  - **Cards out of play** (docs/EXILED_CARDS.md). Fifty cards are still in the data, with their
    code, but no stronghold holds them and nothing else gives their technology: 30 one-shot world
    spells (eight of which found a new civilization), out with the great-person deck on 2026-12-17,
    and 20 lasting ones (`EXILED_WONDERS` in `deck/mod.rs`) cut on 2026-12-18 as over-gated, plain
    stat sticks, fiddly, or defences of a city that changes hands. A 105th, Mana Grafting, left the
    data when mana resources became fixed.
  - **Civilizations born mid-game** (docs/CARDS.md section 6): a new civilization gets a new player
    slot (`Game::add_player_slot`: none waits for a free one). No war or peace is forced on it: its
    leanings are attitude modifiers, and like every civilization it is at war with the barbarians.
    One born without a founder (the Armageddon cards below) knows every technology that at least
    half the civilizations' teams know, and is played by the AI.
  - **The AI's attitude counts the rules' attitude modifiers** (`ai_attitude_extra`, at half: FFH's
    4 is about a step, the AI's step is 2): the
    cards' modifiers change what the AI thinks.
  - **The Armageddon cards** (the counter's slot; each is dealt to its slot or not, docs/CARDS.md
    section 4). Since 2026-12-29 most of the harm below comes only when the event fails, each has a site
    and guards, and the Long Night is at 70: docs/ARMAGEDDON_EVENTS.md, section 6, has each event as it
    is now. A card that needs barbarians is not dealt under No Barbarians. The Lairs
    Deepen, The Second Sun, The Twilight of the Gods, The Gathering and The Godless Age were cut
    by the owner (2026-11-08).
    - *The Wild Awakens* (20): every lair spawns three of its units at once (Barrow, Bear Den,
      Goblin Fort, Hellfire, Lion Den, Ruins), unless another civilization's unit stands on it.
    - *The Sea Recedes* (30): the open coast within 7 plots of Maenalus; its unimproved Coast outside city
      radii becomes Grassland, its sea resources go, its ships move to the nearest water.
    - *Volcanic Spring* (40): a hill within 3 plots of each of the six largest cities, named
      at the start, becomes flat land with a Volcano; within 1 plot of it units lose half their max
      HP, improvements (not permanent ones) are destroyed and cities lose 2 population; the plots
      next to it give +1 food from then on.
    - *Werewolf Moon* (40): three barbarian Ravenous Werewolves next to each civilization's
      largest city; every barbarian Wolf and Wolf Pack becomes a Greater Werewolf.
    - *The Blade Returns* (50): the Godslayer appears at Letum Frigus, guarded by four barbarian
      Greater Werewolves.
    - *The Sky Falls* (80): the ten largest cities lose 2 population (never below 1), and the units
      in them half their max HP; in each, half of the land plots of its work radius (rounded
      down; not the city's plot, peaks, water, other cities or Crater) become Crater, a new
      terrain (2026-11-08): hills with no improvement, feature or resource (routes stay), no
      yields; no improvement can be built on it (mines neither) and no city works it.
    - *The Long Night* (70): -1 food on every plot; units heal each turn only in cities.
    - *The Kingdom of the Second Sun* (30, 2026-12-30). The Slitherking's lizardmen divide
      three pyramids among their cities. A conquering civilization can take each pyramid's
      bonus. Keeping all three protects the Kingdom from the Long Night, gives its capital
      +25% military production and changes its Solar Priests' opening spell. The Slitherking's
      death leaves a tomb defended by Royal Mummies.
    - *The Court of Silk* (30). A Spider Nest covers Yggdrasil. On failure the Spider Queen
      establishes a trading court. Foreign routes give the partner city a House of Silk at
      20% growth. The Court gains bonuses for distinct customers. The Seamstress and Black
      Widow exploit poison in formation battles.
    - *The Falling of the Wings* (60). The Republic of Ash brings a gunpowder expedition to an
      island it raises from the sea near the Pyre. Its Arsenal supplies food and powder. Officers drill mortal infantry. The first time
      the Republic keeps a conquered city, it raises a levy there.
      Rivals learn part of Blasting Powder from captured arms. The Republic retains its Pyre,
      religious purges, Flames, diplomacy and demonic victory condition.
      [Armageddon civilizations](ARMAGEDDON_CIVS.md) records the rules, starting forces and
      measurements. All three use the original internal civilization and event identifiers.
    - *The Sundering* (90, sharing the slot with Wrath; the owner's design, 2026-11-08): every
      civilization with more than 3 cities and a capital (not the Sheaim, the Infernals, the
      barbarians or crusade Hosts) loses the quarter of its cities farthest from its capital
      (rounded down, at least one; ties to the lower city id). They secede as a new faction of the
      same civilization type, with their buildings, culture and land garrisons (heroes stay), the
      most populous its capital, named "<civilization> of <capital>".
      Its leader is drawn from the available preferred minor leaders of its civilization
      (`preferred_breakaway`, the owner's decision, 2026-11-15), before unused major or legacy
      minor leaders. Each of the 21 original civilizations has ten preferred minor leaders.
      Each has personal traits, an alignment, a backstory and a portrait.
      Availability checks do not draw RNG, and a leader ever in play is not reused.
      Generic city revolts, Sovereign City and colonial releases use the same preference;
      their new faction takes its chosen leader's alignment. The definitions in
      `cards/zz_minor_leaders.jsonc` and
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
    - **Hyborem comes with the Armageddon counter, not the Infernal Pact** (2026-12-24, the owner's
      decision): the Infernals arrive when the counter reaches 25, once a game, and nothing else
      brings them. In FFH2 the first team to learn the Infernal Pact did (here too until then, or
      the counter at 75), so the time he had to grow hung on when somebody researched it. With that
      go FFH2's patron (its technologies, its wars, +4 attitude) and its offer to play as the
      Infernals. They know the technologies at least half of the teams know (no cards), are at war
      with nobody and at peace with the barbarians, and arrive as far as possible from every capital
      where a city can stand (`world::free_site`; any open land when there is none; not on Sea Ice since
      2026-12-31: until then they mostly came to a frozen pole and founded nothing, and had no city at turn 200
      in 80% of games). The one
      exception stands: with no Infernals alive at 100, new ones are given Carcosa
      (docs/ARMAGEDDON_ENDING.md).
    - **Hyborem's Contract needs the Infernal Pact** (2026-12-24): the technology's part in the
      ending, beside Sacrifice the Weak, now that it does not bring the Infernals.
    - **The Infernals know Guilds** (2026-12-23): they know `TECH_GUILDS`
      beside the world's techs, and can run that civic. They need no food, so every citizen can be a specialist.
    - **The Infernals know Sailing** (2026-12-25, the owner's decision), whatever the world knows: they often come to a
      small island, and with Sailing their Settlers can leave it in boats (docs/NAVAL.md, 3.2).

**Balance** (after `classic-1`, each the owner's decision)

- **Unit roles in engagements** (2026-11-06; the owner's target: every unit of every tier has a
  place in some lineup and every formation has one that beats it; docs/UNIT_ROLES.md, which lists
  every value). New battle levers in the rules (docs/ENGAGEMENTS.md): attack patterns per row
  (volley, pierce, sweep, cleave, trample; a sweeping heal heals a row), damage against and
  resistance to unit combats as damage multipliers (`damage_vs`, `resist_vs`, and against large
  units and walls), flat armor and armor piercing, pursuit (no withdrawal from its hits), a unit's own
  heal power, target preference, damage by pass. The unit values
  that use them, tuned in the balance lab: archers and longbowmen against melee (longbowmen also
  against mounted, in volleys), mounted raiders against back-line units, hunters, rangers and
  crossbowmen against mounted, Formation +50% damage to and -50% from mounted (free on the
  Phalanx: attack 90, defence 130, armor), the Champion and Immortal as armored lines, trampling
  chariots and knights, cleaving berserkers that grow stronger each pass,
  piercing bolts and faster casters with a ward against arrows, sweeping heals and stronger healers,
  siege engines against walls and large units, assassins and marksmen that go for casters and
  healers first. Costs: Chariot 120 to 100, War Elephant 90 to 100, Horse Archer and its kin (the
  Camel and Centaur Archers, Fyrdwell, Nyxkin) 120 to 150 with their withdrawal chance 35 to 25,
  Ranger 150 to 120. New defines `ENGAGEMENT_VOLLEY_PERCENT`, `_PIERCE_`, `_SWEEP_`, `_CLEAVE_`,
  `_TRAMPLE_`. The AI
  values the new promotion keys (Formation's) when it promotes.

- **Sphere spells in battle** (2026-11-06; the owner's request: adepts that matter in a battle, and
  battle spells beyond Fire II; docs/ENGAGEMENTS.md, "Battle spells", lists them). 25 new spells,
  cast only in formation battles: every sphere I gives an adept one (Firebolt, Shock, Wave,
  Thornlash, Flare and Grave Touch deal damage; Life's Mend heals; the other eleven are charms on
  the caster's side or hexes on the enemy's, for the battle: Quicken, Keen Edge, Hold the Line,
  Tremor, Shadow Veil, Battle Hymn, Wild Edge, Corrode, Daze, Ward, Chill), and seven spheres II
  give a mage a stronger one (Tidal Surge, Sunburst, Death Grip, Frost Lance, Stone Ward, Bramble
  Snare, Healing Light). (Since 2026-12-20 Battle Hymn, Grave Touch, Bramble Snare and the third
  spheres' Quake and Nightfall are no longer known from a sphere: "Careers" above.) A caster casts
  one charm or hex as the battle opens and spends its spell actions on its
  damage spell, or its heal when an ally is hurt by half the heal; its damage spell is the one with
  the most output (power times its pattern's extra targets), then the most damage. The map spells
  that only dealt damage are battle spells now, as Maelstrom: Entropy III's Wither, Mary's
  Contagion, the Empyrean's Crown of Brilliance (no longer cast on the map). The magic bolt is at
  60% (`ENGAGEMENT_BOLT_PERCENT`). New spell keys `battle_power`,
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
  first. New spell
  key `battle_wonder`; new spells, so saves made before do not load.

- **Buff spells that pay** (2026-11-06; the owner's request: whether casters do better without
  knowing a buff spell; docs/UNIT_ROLES.md, section 9). In the spells lab, Battle Hymn and Tremor
  barely paid, and Mend, Healing Light, Restoration, Bramble Snare and Nightfall did not pay or
  cost next to Fire's damage spell. Now: Battle Hymn own side +5% damage and +10 accuracy (+20
  accuracy); Tremor +5% taken and -2 speed (-1); Chill +5% taken; Bramble Snare +15% taken (+10);
  Nightfall also -10% taken; Mend 68 (60), Healing Light 80 (70), Restoration 130 (110). In that lab
  every charm, hex and heal then paid, with its sphere alone and next to Fire.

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
  Since 2026-12-23 (owner) a class at its limit replaces no lower unit: while you have four
  Knights the Chariot can be trained again (`city_available_upgrade`), as in FFH2, where a full
  class could not be trained. With another replacement still at its normal cost (the Longbowman,
  for the Archer) the lower unit stays replaced.

- **The Summoner trait** no longer does what FFH2's did (its summons a turn longer,
  `iSummonDuration` 1, and its adepts the Summoner promotion; more turns for its Wonder creatures
  and Hall of Mirrors copies): since 2026-12-08 it doubles a caster's summons ("Spells without
  micromanagement" above), after a month of making them half again as strong. Keelyn, Tebryn,
  Os-Gabella and Hyborem have it (and Malchavic, who leads no civilization); the Summoner promotion
  stays a hero's.

- **A caster's summons fight in its battles, not on the map** (2026-11-09, the owner's decisions of
  2026-11-05; docs/ENGAGEMENTS.md, "Summons"). The temporary summon spells (`SpellInfo::battle_summon`,
  derived: a temporary land unit that can fight, not a missile: Summon Air, Earth, Fire, Ice and
  Water Elemental, Aurealis, Balor, Djinn, Einherjar, Mistform, Pit Beast, Sand Lion, Spectre and
  Wraith, Create Puppet and Loki's) are no longer cast on the map. Every committed unit that knows
  one calls its bound summon into each battle it fights, on either side (twice with Twincast), in
  the squad's free places near its caster ("Bound summons" and "Spells without micromanagement"
  above); the summon is a real unit made as the spell made it (summon perks, copied promotions but
  no career) and leaves the game after the battle, before the result (a plot whose last
  defenders were summons falls). A bound Water Elemental that falls does not split in two
  (2026-12-23; the Elemental Foundry's and the Tower of the Elements' do). It shares no battle XP. FFH2's summons lasted a turn on the map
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
  hands, and progress is kept. A great reward
  from exploring an epic site (Maenalus, Bradeline's Well, Broken Sepulcher, Pyre of the Seraphic)
  destroys it, and its bonus. Bonuses on one tech do not add up (the largest counts). Meant to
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
    the first era's 600 advanced-start points are `ADVANCED_START_POINTS`, read by nothing since the
    advanced start went (below).
  - **Cards:** each card's band (1-3, its old era) is `band` in its card file; it is now the tier of
    the stronghold that can hold it.
  - **Tech score** (the score's knowledge share): a tech's base research cost / 100, at least 1
    (was era + 1).
  - **Bonus value** (`AI_baseBonusVal`, used by found values): the era-distance scaling of the
    units, buildings and projects a resource enables is deleted.
  - **`canBuild`'s `bTestEra`** (always false in the rules) is gone; with `test_visible` a build
    whose tech is unknown passes (it used to fail two eras ahead).
  - **The AI** (ffh-ai): the leader's early tech hints and animal training buildings stop at
    `research::LATE_GAME_TECHS` (36) known techs, cards not counted, where the Medieval techs
    began in AI games (6 seeds, standard settings, before the change: median 37); the Plagiarist's
    Lens pick takes the highest card band. The C++ AI benchmark (ffh-cppai) reads `defs::tech_stage`
    (0, 1, 2 at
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
- **Permanent Alliances is not offered** (2026-12-23): no AI signs one (docs/AI.md, "Diplomacy"),
  so the option changed nothing. `GAMEOPTION_PERMANENT_ALLIANCES` stays in the data with
  `visible` false.
- **No "No Hyborem or Basium" option** (the owner's decision, 2026-12-08: it added nothing;
  save format 89). `GAMEOPTION_NO_HYBOREM_OR_BASIUM` (FFH2's "Compact Enforced") is gone: the
  Infernals and the Mercurians can always enter the game (the counter at 25; the Mercurian Gate), and the Armageddon ending always has Infernals to
  hold Carcosa.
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
    data is a spy). The five units' "Can Investigate Rival City" ability (`investigate`: nothing
    offered it), its help line and field went on 2026-12-23. Left in the data, unread by the
    rules: `espionage_missions.jsonc` (one mission), the `ESPIONAGE_*` defines and
    `USE_SPIES_NO_ENTER_BORDERS`, the buildings' espionage defense, the leaders' espionage weight; the events' and units' espionage points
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
  small map). The unit now withdraws elsewhere, or dies when it has
  nowhere else to go.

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

- **A building's magic-resistance effects are undone when it goes** (and its Armageddon-counter ones, while
  buildings had them: until 2027-01-02; `iModifyGlobalCounter`, `iGlobalResistModify`, `iGlobalResistEnemyModify`). C++ applied them
  again on removal, so a captured or destroyed wonder (Tower of Alteration, the counter wonders)
  doubled its effect instead of ending it.
- **A radius building's city goes back to its own radius when the building goes** (3 for a full
  Kuriotates city, else 2); C++ set 2.
- **A city whose radius shrinks stops working the plots outside it.** C++ compared the radii after
  assigning the new one, so its loop never ran and the city kept citizens on plots it no longer had.

**Unreachable content removed** (2026-10-28): the 138 random-event callbacks of
CvRandomEventInterface.py that no FFH2 XML references (stock BtS events: Gold Rush, Influenza,
the Crusade, Blessed Sea, Holy Mountain, Tsunami, ...) were ported and then deleted; the rules
could never run them.
Those the data does have no longer come up either ("No random events" above).

**Decisions that were popups or AI calls**

- **Controller decisions.** Every C++ AI decision and human popup that rules code waits on goes
  through `Controller` for every player: event choices (`choose_event`), diplomatic votes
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
  Retribution at war with two teams, Raging Seas at war with a fleet worth more than 10, Ardor at
  5 great people, Revelry at 25 population, Religious Fervor with 5 cities of the state religion,
  For the Horde with 60 barbarian units (since 2026-12-27: with 4 cities that would send a squad), Mother Lode at 10 mines, Arcane Lacuna with 7 typed mana
  bonuses on the map, Worldbreak at an Armageddon counter of 50. They are the old AI's timing for
  its once-a-game spell, not rules: the port drops them from the rules, and ffh-ai reads those that
  still have a spell as its default timing for starting the ritual
  (`world_spells::ready_for_ritual`; a pending cast is made at once). Hyborem's Whisper had none; its
  ritual, like Rally's and For the Horde's, waits for what the spell requires (`world_rituals::civ_gate`).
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
  - **The turn limit** ("The Armageddon ending" above) goes to
    the team with the largest share of the world at max turns (a tie
    still means no winner). In the 26 time-victory games of the score dataset the winner changed
    in 10.
  - **Scored land follows a plot that turns between water and land** (2026-11-21): a plot owned
    long enough to count for the score enters scored land when it becomes land and leaves it when
    it sinks (`plot_set_plot_type_with`). `CvPlot::setPlotType` changed only the total land, so a
    scored water plot made land was subtracted, when its owner lost it, from scored land it had
    never been added to, and a sunk one stayed counted.
  - **Ranks** (`updateScore`, ties to the higher index) follow the new score, and with them
    Ascension's Godslayer target, the switch-civs event (rank 1 human) and the Cut Losers,
    High to Low and Flexible Difficulty challenge options.
  - **Barbarian-trait war** (a human Barbarian-trait civ at 1.5x the rank-1 player's score):
    identical up to turn 100, somewhat more frequent mid-game (a player leads the runner-up by
    1.5x in 6/11/11/14% of snapshots at turns 150/200/300/500, against 3/8/6/11% with FFH2's
    score). A message tells the player why (FFH2's popup), and the trait's text states the rule.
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
- **`getCombatOdds`** uses IEEE single precision with the same operations as the source types; the
  original ran on the x87 FPU, so rounding at a 0.5/1000 edge could differ in rare cases (it only
  feeds AI pillage decisions and the combat log).
- **Python `getUnitPlayerID`** (CustomFunctions) finds any unit by id; the original only found
  units whose per-player slot was below the unit count, so some lair events silently failed.
- **Unspecified C++ evaluation order** (two RNG draws in one expression) follows MSVC x86:
  call arguments right to left, binary operands left to right.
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
  ("dedicate or defy": refusing defies the resolution at the deadline), lending declares no war (it
  did until 2026-12-24: the owner's decision) but gives each team the lent units fight a casus belli
  against the lender for `CASUS_BELLI_LENT_TURNS` (20) turns after the last fight, the lender sees what
  its lent units see (save format 105), lent units earn their lender contribution when they kill or die, and dissolution drafts
  the Host's cities and gold by contribution. Allied loans are small, agreed, time-limited crusades,
  priced freely by the rest of the deal (an ongoing payment runs as long as the loan). A Host that a
  vassal lent to (or attacks) gets passage through the lands of its master and of every other vassal
  of that master as well, as open borders belong to the whole bloc; a master at war with the Host
  grants none (2026-12-18). Save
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
- **Stoicism and war weariness** (the civic is out of play: "Cards out of play" above): a war
  weariness ended while Stoicism hid it is cleared, instead of coming back when Stoicism ends.
- **Crusade Hosts are not counted as civilizations** in the domination land threshold, the
  domination population runner-up, the barbarians' free-tech rate (docs/CRUSADE.md said so), and, since
  2026-12-23, the share of the civilizations that know a technology, which cheapens it.
- **A player added to an existing team counts once** in its member count (Mercurians,
  `formEmpire` with a team): C++ counted it twice. The count feeds the trade rules'
  one-member test (it also divided the vassal cities in maintenance, removed below).
- **A player added to an existing team gets what its members have** (2026-12-23) of the team's techs
  (trade routes, health, happiness, and chopping: Trade, Currency, Medicine, Archery, and Future Tech
  each time it was learned) and of its shared wonders (free Monuments, Forges, and Mage Guilds,
  experience, coastal trade routes, ...). C++ gave it only the techs' assets, power, and score, and
  still took a lost wonder's effects from it: a count of -1, which put a free building in every city.
- **Vassals cost their master nothing** (the owner's decision, 2026-11-24): a vassal's cities no
  longer count in the master's number-of-cities maintenance (BTS added them, divided among the
  master team's members, capped by the handicap's maximum). The vassal-states pedia says so.
- **Governors' military need** counts a war with a rival whose city is near, not any war (every
  civ is at war with the barbarians, so every nearby rival read as a war).
- **An army disbanding into a city that is lost** becomes an army again (it stayed "disbanding"
  for good).
- **A disbanded group or fleet goes to the nearest city or port it can reach** (2026-12-23), not the
  nearest by distance, which it might never reach. With no way to one, Disband is refused.
- **A city that ignores food has no food shortage and no food perk** (2026-12-23). The food difference
  of a Fallow player's city is 0 (FFH2 showed it starving, though it never did), and its city perk
  offers leave out Food and Double Growth, which did nothing there.
- **A unit brought back from 0 HP in an invested city has its 25% health** (2026-12-23): an
  immortal's rebirth and a capture are not the healing the siege stops. A lent immortal hero killed
  by harm escapes home at 25% health; it arrived at 0 HP and died again.
- **A spell that only heals is not cast in an invested city** (2026-12-23), where nothing heals:
  Feed, Heal, Healing Salve, Repair and Sirona's Touch were spent for nothing, Feed with its
  Bloodpet. Heal and Healing Salve are still cast there for the ailments they cure.
- **The winner of a battle spreads its affliction** (2026-12-23). A holder of Plague Carrier, the
  Athame, Diseased or Vile Touch that kills passes Plagued, Diseased or Withered to each living enemy
  left on its victims' plot with a 51% chance (docs/COMBAT_INVENTORY.md, section 24), as the hints
  and unit texts say. FFH2's test (`canAcquirePromotion`) refused these promotions, which no unit
  can pick, so only a carrier that died infected anyone (its killer). Mary, Yersinia, Ars, the Angel
  of Death, Wraiths, and Diseased Corpses are stronger for it.
- **A Slave can be sold** (2026-12-23) for 10 gold under the Slave Trade resolution, as it promises:
  the cast check refused a spell whose only effect is its negative cost.
- **Raise the Cairn needs a place for the Cairn** (2026-12-23): a hill with no improvement, no mana,
  and no city. Elsewhere it used up the golem and built nothing.
- **Corrections of the entity audit to units and battles** (2026-12-23):
  - *A unit made again* (an upgrade, a gift, Domination: `unit_convert`) keeps no promotion an aura
    gave it past the next turn; the unit it replaces is gone for good even when both its type and a
    promotion make it immortal (it came back beside its replacement); and an AI's missionary that
    becomes a priest, soldier or Mage is no missionary any more.
  - *Blood of the Phoenix* gives Immortal to no city guard: a guard is never reborn.
  - *Any death meant as final* (a summon whose time is up, a destroyed civilization's units, a spell
    that sacrifices its caster, a Great Commander's Recruit, Rantine at a stronghold, a disbanding,
    also for want of gold or by an event, a desertion, a slave that escapes or revolts, or a unit used up by its own order: a city or outpost founded, a
    religion spread, a Great Person's or Caravan's use, a Great Commander's Join, two Wolves forming a pack, a Bloodpet fed on) is
    so too, however many times the unit is immortal. An
    Immortal sacrificed on the Demons' Altar came back in the capital, for 46 research or more a turn, and
    after Blood of the Phoenix a Settler or Great Person could be used twice.
  - *The same unit made again* (a return from death, a change of owner) also counts once among the
    units ever made, so a world unit that then deserts can be trained again; gets back no Recruiter
    or immortality it has used up, and no second free pick; and keeps its Wounds, as it does through
    an upgrade.
  - *A mutated unit* that returns from death or changes owner keeps its mutations and rolls no new ones.
    A puppet does not copy Mutated, as its help says (it was mutated anew in every battle), a Flesh
    Golem fed a mutated unit takes the unit's mutations and rolls none, and the Black Mirror's illusion has
    the caster's mutations only.
  - *A caster made again* (an upgrade, a loan and its return) keeps the summon its owner bound or released,
    and one that fell this turn stays lost until the next.
  - *Perfect Sight* gained or lost on the map (the Pallens Engine) changes what is seen from there at once,
    and the unit takes that sight with it when it leaves.
  - *A caster's sphere tiers* count the sphere's ranks alone. The first ranks of Air, Body, Ice,
    Metamagic, Mind, Nature, Shadow, Sun, and Water counted Channeling I too, so each rank was one too
    high: Sun I (Flare) kept its caster from opening with Law I's Hold the Line, and a Fire II caster
    (Fireball) opened with a rank I charm of Body, Ice, Metamagic, Mind, or Shadow, which it no longer
    does. Chalid's innate spell is Hold the Line (Flare before): a charm goes before a damage spell.
  - *A ship boarded from the shore* (Boarding Party, Guybrush) goes to the nearest water. It stood on
    its captor's land tile.
  - *A wonder's free building* (the Standing Stones' Monument) goes to no outpost until the outpost is
    raised to a city. An outpost founded before the wonder got one.
  - *An Infernal outpost* has none of the six buildings of an Infernal city (Elder Council, Training Yard,
    Obsidian Gate, Forge, Mage Guild, Demonic Citizens) until it is raised to a city. It got them when
    founded or taken.
  - *A unit that returns from death* (a hero, Resurrection) keeps no promotion an aura gave it: Poisoned
    Blade stayed for good.
  - *Brigit*, who cannot fight, is taken without a battle: her capture breaks the Ring of Carcer and earns
    the trophy, as winning a battle against her would. The Ring stayed, closed to units below level 15.
  - *A unit that needs a civic or a state religion* (Valin, the high priests, the Royal Guard) leaves
    a crusade's Host only when its lender drops it, and does not go with a faction or city of the
    Sundering or a released city whose new owner lacks it: it deserted at once.
  - *Leviathan Harpoons* capture the sea's beasts only, not a land beast in boats (docs/NAVAL.md, 3.2).
  - *A Blizzard* also stops the full healing of Sanctuary and the Pillar of Dawn, and a medic's heal
    after a battle: no healing under it, as its card says.
  - *The Airship* levels through the ships' menu; as a land unit it had a career with no choices.
  - *A Wonder's promotion* is closed to casters without a career (the Homunculus, the Host
    Illusionist, the Lich): it needs both training choices (docs/CARDS.md).
  - *An Enraged unit that cannot attack* (defensive only, or of attack 0) stays its owner's to order. FFH2 took the control off a
    count that the end of Enraged lowered again, so the unit went to the AI for good.
  - *Prize Courts* take ships only (the unit combat Boarding names), not sea animals and beasts.
  - *An Automaton without a Forge* is not healed by the Healing specialty, the Pillar of Dawn, or a
    healer in a battle either; nor does the Halo raise it there.
  - *Halo* is offered only to disciples that can heal in battle, since it acts on their heal.
  - *A Familiar* stays bound to a caster that is upgraded or otherwise becomes another unit of its owner.
  - *No route runs through the Maelstrom* once its tile is revealed, for ships and units in boats: it sinks
    or scatters what enters it. It can still be entered on purpose; automated exploration and a
    fleet's Patrol order never pick it as their goal.
  - *A Homunculus's first pick* is its spell; Combat I was offered beside it.
  - *Spellbreaker* takes from a Blessed or Flaming Arrows unit the 10 points the promotion gave, from
    attack and defence; it took 100 from attack alone.
    From a city guard it no longer takes the magic defence its city's defence gives.
  - *A Whisperer's maddened unit* hits its own side by the ordinary formula: its terrain, City Assault,
    Hero Slayer and Banishment specialties, Entropy, and a summon's growth count (not Veteran Hunter
    or Bully, which are against enemies).
  - *The Font of Rebirth* saves no city guard (it was carried out of its city) and no bound summon (it
    was neither carried nor lost for the turn).
  - *Anointed Champion* is not cast at a city guard, nor gives experience to an Automaton.
  - *Witch Hunter and Pikeman* add to what their type attacks first (an Assassin's disciples)
    instead of replacing it.
  - *Sariel* has no magic of his own (45 before): he strikes with Cleave and casts one Fireball as the
    battle opens. With it he cast in place of every strike, at half his attack.
  - *A Deity AI's* extra free units make no second Lucian (a world unit).
  - *A Flesh Golem* loses an aura's promotion it took from a unit fed to it (Add to Flesh Golem) at the
    next turn, as that unit would have. It kept it for good.
- **An attack onto a Causeway is a duel** (2026-12-23), as on any water: its +50% Tile Defense counts
  in it, except in another civilization's waters (a vassal's excepted). Its help says so, and the
  `engagement_defense` it had for formation battles, which are never fought there, is gone.
- **Adaptive does not offer a card's trait** (2026-12-23): a trait from Legacy of Kings is the leader's
  for good, so choosing it gained nothing; it is refused as his permanent trait is.
- **Capria's and Thessa's favourite wonders** (2026-12-23) name building classes (Aquae Sucellus; the
  Catacomb Libralus and the Great Library). FFH2 named buildings there, whose indices were read as
  other classes. The data check now warns about it.
- **A councilor hero's vote is in its own council** (2026-12-23): Chalid and Teutorix add their vote
  in the Overcouncil, as their help says; FFH2 counted it in the Undercouncil too.
- **The Celestial Compass speeds rituals** (2026-12-23): its +50% ritual production in all cities
  counts for every ritual, as a city's own modifier does; FFH2 kept it for spaceship projects, and
  there are none.
- **Dies Diei and Nox Noctis promise no vote** (2026-12-23): the "eligibility for diplomatic votes"
  never named a council, so it gave nothing; the flag and its help line are gone.
- **The Council of Esus's sight moves with its holy city** (2026-12-23): whoever loses the holy city
  no longer sees around the religion's cities, and its new owner does (with it as state religion).
- **Outlawed mana gives a member nothing** (2026-12-23): the units' affinity for it and Entropy's
  slower enemy healing stop while the resolution stands, and come back with its repeal or on
  leaving the Overcouncil. FFH2 stored both and left them.
- **A new capital brings the effects of its network's resources** (2026-12-23): the healing and
  discovery changes of Body, Entropy, Earth, and Razorweed follow the capital. FFH2 dropped what
  came from other cities, and the count could go below zero.
- **A Snake Pillar turning back into a farm** (2026-12-23) no longer puts its roll in place of the
  Armageddon Counter for the rest of that turn's hell spread.
- **Fair Winds has no chance to wear off** (2026-12-23): it is an aura, given or taken back at each
  of the owner's turns, so its 5% roll changed nothing.
- **Corrections of the entity audit to event hooks** (2026-12-23):
  - *The Hall of Mirrors* copies the last enemy unit it sees next to the city,
    never an unseen unit or an item lying there, and the copy has none of its type's items. FFH2's copy of
    a hero left a real second item behind. An illusion serves no faith or civic: the copy of a High Priest or
    Royal Guard deserted at its owner's next turn. Its copies and the Black Mirror's do not count among the
    units ever made, and are not reborn when their type is immortal.
  - *The fall of an illusion or a temporary unit* (Hyborem, Basium, Auric Ascended, and the monsters with a
    trophy) costs its owner no trait and is no feat, nor does a Godslayer end Auric's illusion that beat
    its bearer.
  - *The Citadel of Light's* fire spares a permanent improvement on the tile it burns; the Python tested the
    city's own tile.
  - *Purge the Unfaithful* adds its disorder to an occupation that runs. It replaced it, and so ended a
    conquered city's early.
  - *The Godslayer* lying on the map is visible, as every other item is, so whoever reaches it takes it. FFH2
    hid it from every enemy, and nobody could win it from The Blade Returns or a fallen bearer.
  - *The Endless Winter* (2026-12-26; docs/ARMAGEDDON_ENDING.md, "Winning"): Ascension
    begins a victory of its own. If Auric Ascended is alive and his civilization
    holds the city he ascended in 50 turns later (Normal; since 2026-12-29 a clock of its own, until then
    when Armageddon's timer ran out), it alone wins. In FFH2 he was only a
    unit. *The Draw* (war with every team, every city and unit halved, no diplomacy with enemies) is
    removed: it cost more than Auric was worth (in 45 AI games he came once), and a victory that
    shuts out everyone else's sets them against the Illians without it.
  - *Lifeboats are seen coming, with time to answer* (2026-12-27, the owner's decision;
    docs/ARMAGEDDON_ENDING.md, "Seen coming, and time to answer"). The Tower of Mastery and the final Altar
    of the Luonnotar are Rituals: seen by all while built, no gold hurry, production lost when set aside
    (in FFH2 they were ordinary wonders). Their start and abandonment, and Ascension's, are told to everyone.
    Completing the Tower or the Altar with fewer than 30 turns left (20 at Quick) puts Armageddon's timer back up
    to 30, once for each civilization and wonder. From a counter of 75 the most cultured city is on every map.
  - *Ascension* never gives the Godslayer to a crusade's Host, nor to the builder's vassal, master, or fellow vassal.
  - *Sacrifice* on the Demons' Altar waits until a technology is being researched: it killed the unit for nothing.
  - *Add to City* is refused in an outpost at its maximum population, and a Manes given to an AI there stays a
    unit: each was lost for no citizen.
  - *No improvement comes under a city*: hell leaves the grain there instead of a Snake Pillar (and later a
    farm), and the Mushrooms and Penguins events choose no city's tile. Penguins choose no Sea Ice either.
  - *The Hellfire card* strikes only tiles that can hold a Hellfire: not Sea Ice, where its demon Champion
    appeared without one, nor an Oasis or a Volcano.
  - *The lair portal* leads to no impassable tile (a Volcano) and into no city; an enemy's without a
    unit was captured at once. Nor do the units that rules put on a free tile beside a unit or city appear
    on an impassable one (`cf_find_clear_plot`: a lair's Dwarves and Lizardmen, the Infernal Grimoire's
    Balor; `find_clear_plot`: the maker of a den).
  - *A lair's bad results* leave out an affliction the unit has already or is immune to.
  - *An improvement with sight* (Citadel, Tower, Cairn, Mirror of Heaven) moves the sight of the units on it
    at once when it is built or lost. They took off sight they had not put on, and tiles went dark.
- **Corrections of the entity audit to cities and players** (2026-12-23):
  - *The disciple of a founded religion's tech* goes to the player that learns it. FFH2 gave one to every
    player of the learner's civilization.
  - *A city that passes to another civilization* loses its Dwarven Vault and Demonic Citizens in peace
    too: given or sold, it kept them, and their happiness, for good.
  - *The Temple of the Hand's snow is for good*, also on a tile under a temporary terrain (Thaw, The
    Deepening, Snowfall), which came back when its timer ended.
  - *The Gambling Ring* takes 75% off the Gambling House's cost, as it says; FFH2 took 50%.
  - *A council member with exactly the 25 gold* a Nightwatch or a Great Sage costs gets it; FFH2 wanted 26.
  - *Voting down a Fund Dissidents* that passed earlier causes no unrest; FFH2 caused it again.
  - *No diplomacy with enemies* (the Crusade civic) holds both ways: FFH2 let the enemy
    contact the Crusader and make peace. So a council cannot end a war on a Crusader, as it could not
    end a Crusader's; an AI's declaration of war is still spoken to him.
  - *An impersonated civilization that is destroyed* gives its player his own back at once; FFH2 ended
    his game. Nor does the timer's end move a human who is home already (High to Low).
  - *A specialist chosen by hand* does not lift the limit of its type: the governor filled any number.
  - *The Shrine of the Champion* readies only units a promotion is open to: a Worker trained there
    lost its automation and its rally order.
  - *Hope's Courage* and *a mutation's Regeneration* are the unit's own also where it had them from an aura.
  - *A Siege Colossus's siege* also holds back the city's muster from the pool: it ended before the pool
    was spent.
  - *The golems lose Barnaxus's Empower* when he dies or is lost. They kept it for good.
  - *A Spirit Guide* that dies unwounded (Bane Divine, a sunk ship) never passes its experience to itself.
  - *A nation born of a City Split* is at war with the barbarians on both sides; they left it alone.
  - *Insane* keeps the civilization's own trait, as Adaptive does. It matters only to an AI Perpentach at
    the head of another civilization (Unrestricted Leaders).
  - *Vassals of the Infernals and the Mercurians* formed of their own cities get one of their ten minor
    leaders, as everyone's do.
  - *The three neutral Infernal minor leaders* (Azhrul, Kaaras, Aethi) refuse The Order as state religion,
    as the other seven do: every Infernal city purges it.
  - *The Shrine of the Champion* knows the heroes of the ten card civilizations that have one.
  - *The Free City and the Dawn Knights' fortress* have Walls. Their Wall of Stone had no caster to keep
    it and was gone at their first turn.
- **A timer set as a city's production completes lasts its full length** (2026-12-23): the end of that
  city's turn used up one, so the Beast of Agares cost 3 turns of revolt (now 4), Samhain gave its city
  19 turns of happiness (now 20), and Purge the Unfaithful's disorder was a turn short there.
- **A crusade's Host is no civilization of its own** (2026-12-23): it is not in the list of world
  rituals, The Gilded Legion does not choose it, Name the Tithe does not name it, and Hellfire's
  Champions, Manes, Angels, and Carcosa never go to it though it has its target's civilization type.
  Nor does it win the demonic victory beside the Infernals, or at the turn limit.
  No event names it. It has none of its target's powers: the cities it holds keep their religions
  (against the Republic of Ash, the Infernals, or the Mercurians) and gain no demonic building, Dwarven
  Vault, or hell terrain, and its battles raise no Cinder Angels, Pyre Zombies, or Angels. It is not the Infernals of
  Hyborem's Contract, a team's worst enemy, or a city's liberator, and its cities cause no civic anger.
- **One City Challenge holds for spells and events** (2026-12-23): a human with a city gets no other by
  Rantine's or Basium's Convert City, Hyborem's Whisper (nor can it build the ritual), or Disrupt (its unrest and culture
  loss stay), nor by Purchase Charter or Cultural Annexation (exiled cards; No City Flipping From
  Culture stops the second as it does Disrupt).
- **Wonder spreads no hell terrain under No Hell Terrain** (2026-12-23): that draw does nothing there;
  the terrain never faded, as no turn takes it back in such a game: only Sanctify did.
- **No stronghold holds a Wonder that the game options make useless** (2026-12-23): the Orrery of
  Ceridwen without the Armageddon counter, False Colours under Always Peace or Permanent War or Peace,
  the Herald of Agares without the Ashen Veil. Another Wonder of the tier takes its place.
- **What a new vassal gets** (2026-12-23): not the stronghold Wonders its founder (or, at a capture, the
  old owner) keeps, which went with the techs for good; and High Priests, Royal Guards, Shadowriders,
  Demagogs, and Mithril Golems it cannot keep stay with the founder, as heroes do (they deserted at its first turn).
- **We Love the King Day** (2026-12-23) is announced when it starts, not when it ends too.
- **A unit an event arms has one kind of weapons** (2026-12-23): a Champion or an Axeman hired by
  Magnadine kept its city's weapons beside the event's (Bronze and Iron, +30 for +20); the best stays.
- **The Elegy of the Sheaim and the Hallowing of the Elohim need a counter that can move**
  (2026-12-23): neither can be made once Armageddon has begun or without the Armageddon counter (game
  option). Each cost 600 hammers for nothing. One in progress then leaves the queue. Nor can
  Hyborem's Contract be made without the counter: it gives only a side in an ending that never comes.
- **Corrections of the entity audit to spells** (2026-12-23):
  - *Peace* (Corlindale's and the Seven Pines') needs a war it can end: not one with a crusade's Host
    alone, nor any under Permanent War or Peace, nor under Always War one between a human and an AI,
    which was declared again at once. Both options stop Judgment of Junil's truce of a war and the
    Oath of Fealty too.
  - *A Goblin that beats a wolf* becomes one Wolf Rider after its battle, in its group and with its
    attack spent. Two wolves made two, each free to attack again.
  - *Taunt* draws every unit of a stack; FFH2 skipped the one after each that died. In a raid war it
    needs a unit that may attack the caster's plot: raiders beside its city are no targets (the cast
    was spent for nothing).
  - *Unyielding Order* ends the city's hurry anger; FFH2 took 9 turns off it, below 0 where there was
    less.
  - *A building its caster keeps* (Wall of Stone, Hope, Inspiration, Unyielding Order) stays while a
    unit that knows the spell is in the city, also one that cannot act this turn.
  - *Roar* needs a unit beside the dragon that can flee: not city guards alone. It no longer ends at a
    transport that flees with its cargo.
  - *Spells on a whole tile reach every unit that stood there*: Revelation (which could also crash the
    game), Steal, Destroy Undead, Call of the Grave, Crush, Pillar of Fire, Tsunami and a
    Pyre Zombie's explosion. FFH2 skipped a unit for each one that left the tile meanwhile: revealed,
    moved by the war the spell started, or lost with its transport.
  - *Create Den* needs an adjacent tile the animal can step to (land, passable, no unit or city). FFH2
    built the den without one, and its owner kept the animal.
  - *Blaze* is refused on a tile in Flames, where its Smoke did nothing.
  - *False Colours* needs a land unit to take them: not a ship alone. They start no war the rules bar: not
    on a civilization under a peace treaty or a truce with the attacker (nor on its vassal), and the
    spell is refused under Always Peace and Permanent War or Peace.
  - *Recruit* gives every unit it promises: a line gives the most advanced unit the civilization has, and
    where it has none, another line does. FFH2 gave nothing for a class the civilization lacks: half of a
    Khazad Great Commander's recruits.
  - *Impersonate Leader* is not cast in a barbarian city, where the Gibbon died for nothing.
  - *Vitalize* is refused on every terrain it does not change: also on Shallows and Crater, where it
    was still offered.
  - *Steal* leaves a living Barnaxus his Pieces, as taking equipment does: they built a second one. It
    also leaves an item the thief has already, which it destroyed; and a failed theft from a city
    starts the war with the city's owner. FFH2 took the owner of the last unit on the tile: a
    bystander, or the thief himself (no war).
  - *Call Blizzard's tundra* is for good, also on a tile under a temporary terrain, as the Temple of
    the Hand's snow is.
  - *A sea animal or ship* taken by Mesmerize Animal or Domination from the shore goes to the nearest
    water. It stood on the caster's land tile. A land unit taken by a caster or an attacker aboard a
    ship stays aboard, or in boats if the ship is full (an animal, which uses no boats, goes to the
    nearest land then).
  - *Earthquake and city fires* spare a stronghold's Wonder building, as its capture does: nobody could
    build it again. An Earthquake also spares an Infernal city's Demonic Citizens, as fires did already:
    nothing restores them.
  - *Taking an item from a unit* tries every bearer in the stack: with two Jade Torcs, FFH2 asked the last
    one alone and refused if it had cast.
  - *Wellspring* may be placed on a resource its player cannot see yet, which gives way to the mana, as for
    the Starmetal Meteor: the refusal gave the resource away. It is refused on Sea Ice, which takes no
    node, and the meteor on Sea Ice and Craters, where no mine can connect its Mithril.
  - *No cast starts a war the game's options forbid* (Permanent War or Peace, Always Peace): Scorch,
    Earthquake, Steal, a failed Kidnap, and damage on another's land do the rest of what they do (`Game::options_bar_new_war`).
  - *Buy Out* does not offer a unit whose state religion or civic the buyer lacks: it deserted at the
    start of the buyer's next turn, with the gold.
  - *Sanctuary* keeps others out for 30 turns and *Revelry's* golden age lasts twice the normal length: the
    end of the turn that cast them used up one.
  - *Hellfire* needs a tile that can hold one: not an Oasis, mana, or a Crater (the cast was spent).
  - *Entangle and Spores* need a unit they can hold: not on the caster's tile, nor one held already.
  - *Sprint* is refused to a unit that is Hasted already: it was only Fatigued.
  - *Feed and Open Chest* take a Bloodpet or chest that is not already spent this turn.
  - *A Mimic and a Flesh Golem* do not copy Reborn, the mark of a unit a Font of Rebirth has saved.
  - *A loaded ship keeps its Skeleton Crew* until it has room without that crew's cargo space, and a
    Galley, which has no space of its own, cannot trade that crew for Longshoremen: it ended with -1.
  - *Pillar of Fire* may set its target's forest or jungle on fire; the Python tested the corner of its
    range.
  - *Wonder* can draw Dance of Blades (67 draws), which only Wonder casts.
  - *Crown of Brilliance*, cast only in battles, gives no promotion on the map;
    `PROMOTION_CROWN_OF_BRILLANCE` stays as an empty slot for saved games.

**Human play (ffh-play; docs/PLAY_DESIGN.md §10)**

- The question before a cast that starts a war follows the spell's effects (`Game::unit_cast_wars`):
  FFH2 asked by the data's `bCausesWar` and a scan around the caster, which missed Destroy Undead,
  an Earthquake beyond the border and victims past it, and warned for Hastur's Razor, Spores and
  Rage, which start none. It says "may start a war" where a roll decides (Steal, Kidnap, Wonder).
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
   (`AI_bestUnitAI`; the city's conscript unit stands in, `player/cities.rs`).
2. **AI quality**: see `docs/AI.md` for the current AI and its known gaps.
3. Keep the stress matrix green after rules changes (`ffh-stress batch --matrix all`, also on the
   checked build).
