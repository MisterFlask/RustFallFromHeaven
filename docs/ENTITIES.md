# Entities: every unit, building and spell, what it does, how to play it, how the AI uses it

An inventory of the game's entities, assembled in the entities sprint (2026-10-22) and refreshed
since: every unit (334), building (170), spell (319) and project (39; the 21 world rituals are
entries of spells.md) in the game data, each with what it does in the rules, what using it well looks
like for a player, and how far the AI uses it, judged from the code (no games were played for it).
Not here: the Wonders of the barbarian strongholds and what they unlock (`data/json/cards/`;
docs/STRONGHOLD_WONDERS.md, docs/CARDS.md). The entries are in three files:

| File | What |
|---|---|
| [`entities/units.md`](entities/units.md) | units: civilians and constructs, melee, archery, mounted, recon, siege, arcane, disciples, naval, beasts, heroes, great people, summons, equipment, animals, barbarian, event and special units |
| [`entities/buildings.md`](entities/buildings.md) | city buildings, national and world wonders, buildings no city can build (palaces, granted and spell-made), projects and rituals |
| [`entities/spells.md`](entities/spells.md) | sphere spells, world spells, unit, hero, religion and civilization spells, abilities |

Each file's "Currency" note says at which commit its entries were last checked and what was not
re-traced to the code. Rules and AI change; when an entry and the game disagree, the game is right,
and the entry is out of date. The live source for what an entity does is its help text (`ffh-play`,
`crates/ffh-play/src/view/help/`, ports of C++ `CvGameTextMgr`), which is built from the same
tables; the live source for the AI is `crates/ffh-ai` (docs/AI.md). "The AI" here is `ffh-ai`, the
game's AI. `ffh-cppai`, the port of the FFH2 0.41 C++ AI kept for comparison (docs/CPPAI.md), is not
covered.

How the inventory was made: the help, strategy and effects texts of every entry come from the
`data` query of `ffh-play agent`; the fields from the game data (`data/json`); the rules' Python
effects from `crates/ffh-core/src/ffh/` (the ports of FFH2's spell and event Python); the AI's use
from reading `crates/ffh-ai`, with every place that names the entity's type string.
`tools/entity_facts.py` writes those facts as one sheet per entity; its AI lines re-implement the
AI's filters (the production roles, the fields the building value reads, the spells `magic.rs`
models, FfH's spell terms), described below so they can be checked against the code.

**Keeping it current.** When the rules or the AI change, regenerate the sheets at the old and the
new commit and diff them: the entities whose sheet changed are the entries to revisit
(`B=$(tools/agents/build-rev.sh <rev>)`, then `tools/entity_facts.py --bin $B/ffh-play --out DIR`).
An AI change that names an entity, or changes a valuation below, should update its entries and the
summary. The script's AI lines do not know battle spells, auras or bound summons, which they report
as "never cast by the generic choice" or by FfH's terms; nor `code_effects.rs` or the route keys
among the building values; nor the caster corps. Read those entries' AI from the code.

## Summary

| File | Entries | Directed | Valued | Partial | Incidental | Unused | Not an AI choice |
|---|---|---|---|---|---|---|---|
| [units](entities/units.md) | 334 | 32 | 108 | 51 | 51 | 9 | 83 |
| [buildings and projects](entities/buildings.md) | 188 | 43 | 86 | 21 | 8 | 7 | 23 |
| [spells](entities/spells.md) | 320 | 37 | 94 | 54 | 38 | 66 | 31 |
| all | 842 | 112 | 288 | 126 | 97 | 82 | 137 |

Each file opens with the same table by section. Read the grades as how much of an entity the code
can use, not as how often it shows up in games: a Valued unit behind a tech the AI rarely
researches is still rare, and several Directed world spells have AI timings that seldom open (each
entry says so). Units and spells that only the barbarians have are graded by how the barbarian AI
uses them.

## Coverage (R7)

This inventory is the coverage report of docs/AI_ARCHITECTURE.md's R7: a report of the entities the
AI's classifiers do not reach, not a failing test. Read from the summary above: 82 entities are
Unused and 97 Incidental (179 of 842), and 126 Partial; the 112 Directed ones have
logic that names them or their kind.

Since Phase 8 (2026-12-07; docs/AI_ARCHITECTURE.md, section 8) the content modules' logic enters the
generic AI only through the extension points of `crates/ffh-ai/src/ext.rs` (docs/AI.md, "Where
content and probes enter"), so a Directed entity played by a content module is found from its point.
Directed entities whose play is the generic AI's own (settlers and workers, siege engines,
transports, great people, the Siege Workshop) have no point: their names sit in the generic modules
counted below. The points are a job generator (world spells, rituals, the Khazad's tunnels), a
demand generator (a civilization's units and buildings, the strongholds' units: the `cards_*.rs`
files), a decision override, an executor (a civilization's or a stronghold's unit) or a value term.
R2 asks that entity names stay in content modules. Counted on 2026-12-07 (string literals of type
names, `"UNIT_..."`, `"TECH_..."`, ..., on the non-test code lines of `crates/ffh-ai/src`): 156
distinct names in the 36 content modules (`civs/`, `traits.rs`, the cards, world spells and rituals,
`lanun_khazad.rs`, `sea_ice.rs`; the probes name none), and 142 in 15 generic modules:
`code_effects.rs` 42 (the buildings whose effects the rules implement in code), `tech_plan.rs` 34
(FfH's per-civilization beelines), `magic.rs` 26, `victory.rs` 15, `workers.rs` 12, `production.rs`
8 (rituals and the hero promotion), `campaign.rs` 5 (the conqueror drive), `casting.rs`,
`finance.rs`, `governor.rs` and `research.rs` 2 each, `casters.rs`, `mana.rs`, `prices.rs` and
`unflagged.rs` 1 each. Those are the names a later move takes behind a point; when an AI change adds
a name, it adds it to a content module and registers the point.

## What the inventory shows

The patterns that recur across many entries (each entry gives its own case).

**Casters.** Until 2026-10-22 most civilizations never had arcane casters: nothing valued the Mage
Guild that Adepts need. Now a caster corps (`casters.rs`) gives every civilization of three or more
cities whose mana makes a sphere worth having a city mage for every four cities and war wizards at
war, five at most, and builds the guild; leaders with the Arcane or Summoner trait and four
civilizations (`civs::unique_casters`) keep more. Adepts study at home until they can become Mages,
and research and the upgrade budget favor that. What still comes rarely is the top: a level-6 Mage,
Strength of Will, and Reagents together make an Archmage, which nothing plans for as a whole.

**Careers.** Since 2026-12-20 a land unit's levels buy one primary and one specialty
(docs/PROMOTIONS.md), and only arcane units learn spheres, two each. The AI picks by what its stack
lacks, what the unit's stats gain, and for a sphere the spell of the first rank with a share of the
second's (`units::promotion_value`, `magic::promotion_value`); the third rank's spells and summons
count for nothing in the choice. Consequences for the entries: priests, Druids, vampires, and heroes
of other unit combats stay at the sphere rank they are born with, and nothing gives Subdue
Animal.

**Valuations blind to the main effect.**
- The generic building value reads yields, commerce, culture, happiness, health, specialists,
  experience, guards, and a few more fields, and `code_effects.rs` the code effects of 19 buildings
  (the golem workshops, the Chancel of Guardians, the Cave of Ancestors, the Planar Gate, the
  Warrens, ...). What neither reads decides many buildings: free resources (palaces' mana, the Mines of
  Gal-Dur's iron, the Brewing House's ale), free promotions, and golden ages. (Free techs, sea yields,
  free buildings in every city, bonuses to specialists, and experience in every city are read since
  December 2026: docs/AI_LOG.md.)
- Summons are valued by their type's attack rating, typed attack included (`casting::summon_value`,
  `magic::summon_value`): mana affinity (10 of the 24 summons), the Tower of the Elements' Strong,
  and copied promotions are not seen. Bound summons join their casters' battles with no valuation at
  the time.
- Unit power counts the attack and defense ratings (the sheet plus typed attack), moves, first
  strikes, withdrawal, collateral, and city bonuses, never free promotions, abilities, or
  immortality, and the Defense role ignores `no_defensive_bonus` (the War Tortoise outranks the
  Crossbowman as a garrison). Units reached by upgrade at a minimum level (Immortal, Ogre Warchief,
  Vampire Lord, the high priests) come only when a stronger target is blocked: `units::upkeep` takes
  the upgrade with the most raw power.

**FfH's spell terms, where `magic.rs` does not reach.** Abilities, world spells and Python-only
spells keep `casting::ffh_value`, which often reduces to the spell's `ai_weight`:
- flat weights decide whatever the situation: Wonder's 300 every turn, every Take X (promotion) at
  50, Call Blizzard turning our own land to tundra, Steal's 50 (since 2026-12-23 Wonder and Steal
  wait where they could start a war we have not planned, `casting::unplanned_war`);
- costs that happen in Python are not counted: Form Wolf Pack kills two wolves for a flat 100 and is
  always cast, while Add to Wolf Pack, which sets `sacrifice_caster`, is worth -200 and never cast;
- `units::promotion_value` never returns less than 1, so a removed promotion always costs at least
  1: Release from Cage and the Potion of Restoration are worth -1 and never cast (so was Rebuild
  Barnaxus until `civs/luchuirp.rs` valued it, 2026-12-23),
  and every allowed Take X (unit) pick-up is always cast;
- Declare Nationality is worth 49, so units with hidden nationality give it up at their first end of
  turn: Veil of Night is undone within a turn, and the Nightwatch, Shadowriders, Alazkan (who keeps
  it only while Mirror is worth more) and the Black Wind lose theirs;
- before an attack, the caster's reserve is its best end-of-turn value (`magic::cast_phases`); when
  that is FfH's value it is on a larger scale than the hit points strike values are in, so
  Wonder, Domination and Resurrection casters sit strikes out. City spells, terraforming, and permanent summons are worth 0 before a strike.

**Spells kept from the AI.** 62 of the 319 spells have `allow_ai` off and stay out of the generic
casting (`casting::castable_spells`; until 2026-10-27 the rules refused them to AI players). Named
logic casts four: Arena Battle, the Altar's Sacrifice, Wane, and Kidnap. The AI never casts the
others: every Explore Lair (its units destroy the lairs they can and never explore one, so it gets
almost no items or lair rewards), the Found Temple spells, the Scorpion Clan hires, Buy a Slave,
Sing, Taunt, Sprint, Hide, Split Commander, Promote Settlement, Open Chest, the Take X (building)
spells, the crews, Flesh Golem growth, and the Khazad's Battering Ram.

**Missions the AI never issues.** Its construct orders are a great person's shrine, the first
two stages of the Altar of the Luonnotar, a building of Supplies, and an idle animal's cage
(`units::great_person`, `victory::altar_work`, `units::supplies`, `units::cage_beasts`): the Academy
(Great Sage), the Command Post, and the Spider Pen are never
built; the Balseraphs' Freaks do build Freak Shows (`civs/balseraphs.rs`). No trade missions. A Great Bard gives a Great Work only for a culture lifeboat
(`victory::great_work`). It pillages only under a Raiders leader (`traits.rs`), in a crusade
(`crusade.rs`), and with barbarian ships (`warships::barbarian`).

**Units the AI owns but does not command.** Units keep the AI type they were created with. Captured
animals and the Pact of the Nilhorn's giants keep `UNITAI_ANIMAL` and roam like
barbarian animals (but only the barbarians' own cast Create Den, which makes the caster a barbarian:
`casting::gives_itself_away`). Production trains 15 of the 23 recon units only as attackers
(their default `UNITAI_EXPLORE` bars the Defense role and their AI types lack `EXPLORE`), and the
tier-3 priests of the Overlords and the Empyrean only as garrisons (the other four are trained as
priests at war, `production::priest`).

**The lifeboat wonders.** The Tower of Mastery and the Altar of the Luonnotar are the goal of a
civilization that prepares a lifeboat of its own (docs/AI.md, "Victory pursuit"; the owner's
decision, 2026-12-14): the five towers and the altar stages are Directed. No unit builds a mana node
(the owner's decision, 2026-11-29): a sphere's resource on our land counts once its sphere's
technology is known (the owner's decision; no route needed, the default), and a node the Wellspring
places or a unique site counts at once (default), so the mana-gated wonders and spheres come with
the land, a palace, a trade or the Wellspring.

**Unique content.** Under the owner's rule that civilizations use their own mechanics, the gaps that
remain are mostly buildings whose distinctive effect is not seen; the Illians build all six of their
rituals on purpose (`civs/illians.rs`). Heroes are trained reliably but play as army units: only Loki and
Corlindale move as casters, Govannon walks to those he can teach (`casters::govannon`), and the other
caster heroes fight in the stacks.

## Worth a follow-up

The AI gaps that remain of those the writers ranked highest, in a rough order of value for the cost
(each entry named has the details; none of these was measured here, and docs/AI_LOG.md lists related
attempts):

1. **Hidden nationality**: value Declare Nationality at 0 unless a reason holds (Veil of Night,
   Nightwatch, Shadowrider, the Black Wind), then use the deniable raids.
2. **Owned animals**: put them on an army AI type.
3. **Free promotions and golden ages** in the building value (Ride of the Nine Kings, Tower of
   Eyes, the Wayfarer's Cairn), and the casters a free Mage Guild allows (Catacomb Libralus).
4. **The pre-strike reserve**: compare strike values with a reserve on the same scale (Wonder,
   Domination, Resurrection), and value Wonder by the enemies around.
5. **The third rank of a sphere** in the choice of one (`magic::promotion_value`): the strongest
   summons are not seen.
6. **Lairs**: an explore decision (Explore Lair has `allow_ai` off, which is the AI's to apply).
7. **Equipment**: give items to the unit they suit and fetch them (the Pieces of Barnaxus too).
8. **Rituals** valued by their effect (Samhain, The Deepening).
9. **Great people**: the Academy, trade missions, lightbulbing where they stand.

Built since the list was made: sea experience and sea production in the building value (the
Shipyard, 2026-12-23), the culture of a new city's buildings (`valuation::border_points`),
casters for every civilization (`casters.rs`), the code effects of unique buildings
(`code_effects.rs`), city spells under threat (`magic.rs`, `city_spell_threat`), naval combat
(`warships.rs`), and votes (`council.rs`).

## Stale or wrong text found

Found while writing; the entries follow the code:
- docs/AI_LOG.md, "Manes added to cities": FfH's value of Add to City is now -400 at level 1, not
  -250 (same conclusion).
- Help and strategy texts that disagree with the rules' Python: Bane Divine (kills disciples), Citadel of Light (fire
  damage, no Fireball), Herald's Call, Feed, Call of the Grave, and Tower of
  Necromancy.
- `data/text/en.tsv`: several texts hold a U+0092 character for an apostrophe.

## How to read an entry

```
### Axeman (`UNIT_AXEMAN`)
*Melee, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 1 move · Bronze Working, a Training Yard · every civilization but ...*

**What it does.** The rules: strength, abilities, what is special, effects that live in Python.

**Playing it well.** What an expert player does with it: when it is worth its cost, how to use
it, what it counters and what counters it, what it combines with.

**AI: Valued.** How the AI gets it (which production step, which valuation) and how it uses it
(which role, which spell choice), and what that misses, with the code that decides.
```

Grades (how fully the AI uses the entity, read from the code; for a unit, getting it and using
it both count, and the weaker of the two decides):

| Grade | Meaning |
|---|---|
| **Directed** | ffh-ai has logic for this entity's own mechanic (it names the type, or a rule written for its kind: shrines, siege engines, rituals, world-spell timing) and uses it on purpose. |
| **Valued** | No logic of its own, but the generic valuation sees what the entity is for: it is built, trained or cast for its main effect. |
| **Partial** | The AI gets or uses it, but its valuation misses a main part of what it does (a building whose effect is a free promotion or lives in Python; a unit trained for its strength whose abilities go unused; a spell cast for a flat weight whatever the situation). |
| **Incidental** | The AI has it only as a by-product: an upgrade, an early fallback build, a flat AI weight with no reason behind it, a unit the rules hand it. Nothing in the AI decides to get it for its effect. |
| **Unused** | A player could use it; the AI never does: ffh-ai keeps spells with `allow_ai` off out (`casting::castable_spells`), its value is always 0, no production role takes it, it is excluded on purpose, or it needs something the AI never does. |
| **Not an AI choice** | There is no decision for the AI to make about getting it: the rules give it, place it or swap it themselves (palaces in the first city, items dropped when their holder dies, animals and barbarian units, heroes and units an event, ritual or other civilization's arrival creates). Unlike Unused, nothing is being left on the table; the entry says how the AI handles the unit or building once it has one. |

## How the AI gets and uses entities

Every entry's "AI" paragraph refers to the machinery below. Function names are given as
`file::function` (in `crates/ffh-ai/src/`), which is stable across edits; docs/AI.md describes the
same code by area, with the measurements behind each choice.

### Units: production

`production::decide` is a priority list, run when a city's queue empties (docs/AI.md, "Cities"):
a garrison when the city has none or is outmatched, or the building that upgrades its guards; the
first worker; a second defender after turn 30 (capital, cities near barbarians); a victory item when
the goal is near; an explorer from the capital while a fifth of the home landmass is unknown;
settlers (`expansion::settler_choice`); the civilization's own items (`ext::city_demand`); ships (an
assault fleet, warships, transports, a sea explorer, work boats); a unit-enabling building; defenders
up to the garrison quota; a small force against barbarians; workers; the victory goal's items; at war
**a priest** (`production::priest`: one, a second from ten attackers); **the caster corps**
(`casters::production`); a wonder in a leading city at peace; **heroes** and hero
ships; the siege operation's force (`campaign::army_choice`) and siege engines; buildings by value
(below) interleaved with the army and missionaries abroad; **casters** (`(cities + 2) / 4`, one more
for a leader with `ai_value_mage` > 100, only while a unit is affordable); **missionaries** (one at a
time, for the state religion, while a city of ours lacks it; a disciple of another religion does not
count, `production::missionaries_of`); attackers to the army target; the best
building; a project; a process.

Each unit step asks `production::best_unit(city, role)`, which takes only the units the city's
civilization has for their class (`Game::city_offers_unit`) and that the rules let it train
(`city_can_train`), and whose type passes `production::role_ok` for the role:

| Role | A unit qualifies when (`role_ok`) | Scored by (`best_unit`) |
|---|---|---|
| Defense | a *fighter* (attack rating > 0: the sheet's attack plus typed attack, a ship's strength x10; does not found cities, not a hero, default AI not `UNITAI_MAGE`) whose `UnitAIs` list holds `CITY_DEFENSE`, `CITY_COUNTER`, `ATTACK` or `COUNTER`, default AI not `EXPLORE` | city defense (`type_city_defense`): defense rating (the attack rating if it is 0) x10, x city defense %, + first strikes; an archery unit's base x5/3 for its shooting from the back row (research's gauge too, `research::defense_goal`) |
| Attack, CityAttack | a fighter, not `only_defensive`, with `ATTACK` or `ATTACK_CITY` in `UnitAIs` (or an animal, which only a building trains), and not a siege engine (default AI `ATTACK_CITY`/`COLLATERAL` with bombard or collateral) | attack rating x10 (`view::type_attack_power`), + moves, first strikes, withdrawal, collateral (CityAttack: x city attack %, collateral x2) |
| Siege | a fighter with `ATTACK_CITY` or `COLLATERAL` in `UnitAIs` and bombard or collateral damage | attack power + bombard x20 + collateral x3 |
| Settler | `SETTLE` in `UnitAIs` and `found` | per turn |
| Hero / SeaHero | default AI `UNITAI_HERO` or the Hero promotion for free; attack rating > 0, or a born caster (Corlindale; not at sea) | as Attack |
| Mage | default AI `UNITAI_MAGE`, or `WARWIZARD` in `UnitAIs` | 100 + moves x10 + tier x50 |
| Priest | default AI `UNITAI_MEDIC`, no minimum level, the Divine promotion for free, and a spell of its religion the AI casts that hurts, summons or blesses (not the Overlords' or the Empyrean's) | as Mage |
| Explore / SeaExplore | `EXPLORE` in `UnitAIs` (at sea: attack rating > 0 and `EXPLORE_SEA` or `ATTACK_SEA`) | moves x10 + tier x50 (at sea: moves x60 + attack rating, + 50 for `EXPLORE_SEA`) |
| Transport | a ship with cargo space for land units and no special cargo | cargo x100 + moves x30 + attack rating / 2 |
| Missionary (`best_missionary`) | `MISSIONARY` in `UnitAIs` and it spreads the state religion | the first that qualifies |

The unit's `ai_weight` is added to the power. Military roles score power squared per turn of
production (`power^2 / (turns + 4)`), so a stronger unit wins unless it is much dearer; free
promotions, spells and abilities do not count in the power (only the attack and defense ratings,
typed attack included, moves, first strikes, withdrawal, collateral, bombard and city bonuses
do). Units with
`min_level` above 0 cannot be trained (the rules: `city_can_train` refuses them to every player);
they come by upgrade. Optional units
are trained only while one more is affordable (`economy::can_afford_unit`). A unit that passes no
role is never trained by the generic steps; only a civilization step that names it
(`civs/*.rs`) can train it.

Buildings that gate units (`prereq_building`, `prereq_building_class`) are built for them by four
paths only: `production::enabler_building` (a defender or attacker at least a third better, or a
third better per hammer, than the city's best by the power of the Defense, Attack or CityAttack role,
in at most half the cities, within 20 turns, where no
connected city already shares the training; and the Calabim's first Governor's Manor);
`campaign::siege_building` (the Siege Workshop in the most productive city when the siege
operation wants engines and no city can train one); `casters::caster_building` (the Mage Guild for
the caster corps, in a productive city when no city has one); and `civs::unique_casters` (the Amurites,
Clan of Embers, Doviello and Svartalfar: casters up to `(cities + 2) / 2` from the most productive
city, which first builds the Mage Guild for the Amurites' and Svartalfar's Adepts; the Shamans
need none). Otherwise a gating building comes only from its own value.

Research toward units: `research::tech_value` counts a better defender or attacker against the
military pressure it sees, the first arcane unit, the first transport. Limited, religious, hero, and
upgrade-only units are left out of that (`research::unit_available`) and, since 2026-12-19, valued as
specialists instead (`research::unlocks`): by what the best of them adds over the troops we have,
more for each veteran that could upgrade into it, and only where a city could field it (technologies,
limits, building, resources, religion). `civs::unique_unit_tech_value` adds 1500 for a tech that
completes a unique unit of the civilization (its tech and its building's).

### Units: in the field

`units::play` gives every group one decision a turn by its head unit's role (`units::role_of`,
from the unit's AI type, set by production when it trains the unit, or its default AI):

| Role | Default AI types | What it does |
|---|---|---|
| Settler | `SETTLE`, or `found` | `expansion::settler`: to the best reachable site with an escort, overseas by transport |
| Worker | `WORKER` (the Worker, the Mud Golem, the Pioneer, the Slave) | `workers::worker` (docs/WORKS.md; the workers' AI: docs/AI.md) |
| Garrison | `CITY_DEFENSE`, `CITY_COUNTER`, `CITY_SPECIAL` | fills the city that most needs a defender, fortifies |
| Army | any other unit that fights (the `_` branch, `UnitInfo::fights`: an attack or defense rating above 0, typed attack included, so the Lightning Elemental is one; `ATTACK`, `ATTACK_CITY`, `COLLATERAL`, `COUNTER`, `RESERVE`, `PILLAGE`, `FEASTING`, ...) | `military::army`: merge into stacks, attack what it can beat, heal, defend cities in peril, escort settlers, the siege operation (`campaign.rs`: gather, march, strike), hunt barbarians and animals |
| Explorer | `EXPLORE` | reveal the land and goody huts one safe turn at a time, then join the army |
| Great person | `PROPHET`, `ARTIST`, `SCIENTIST`, `GENERAL`, `MERCHANT`, `ENGINEER` | a Prophet builds the next Altar stage when a lifeboat can be prepared; a Bard gives a Great Work for a culture lifeboat; a shrine in a holy city of ours; an Engineer rushes a wonder; else lightbulb (`MISSION_DISCOVER`), join as a specialist, start a golden age |
| Missionary | `MISSIONARY` | spreads its religion in our cities that lack it; abroad, once our holy city of it has its shrine, in a foreign city within reach (`units::abroad_religion`, `abroad_city`; `e7e43789`) |
| Caster | `MAGE`, `WARWIZARD`, `TERRAFORMER`, `MANA_UPGRADE`, `MEDIC`; heroes that cannot attack | `casters::play`: one terraformer, city mages, and war wizards with the stacks, Adepts at home until they can become Mages; `magic::caster_target`: with the stack nearest the operation's target, to the units its lasting blessings are for, to the cities its city spells are for, to land to terraform; else the most threatened city (`MANA_UPGRADE`, the node builder's type until no unit built nodes, 2026-11-29, takes a caster role as any other: `casters::play`) |
| Animal | `ANIMAL` | attacks what it can beat, else roams (barbarian and animal players) |
| Transport, sea explorer | ships | `naval::transport` (settlers overseas, amphibious assaults), `naval::sea_explore` |
| Naval | other sea units (warships, sea summons, idle transports and finished sea explorers; for the barbarians their ships and sea animals) | `warships::play`: heal, attack ships they beat, escort, attack together, blockade a besieged city's sea, guard, gather, close an enemy's seas, hold a guard post (docs/NAVAL.md); the barbarians' `warships::barbarian`: attack, hunt, pillage, wander |
| Other | units with nothing to do (no attack or defense, no builds) | hold |

The role comes from the unit's AI type: production sets it to the step's (Defense trains a
`CITY_DEFENSE` garrison, Attack and Siege an `ATTACK`/`ATTACK_CITY` army unit, Explore an explorer,
Mage a caster), upgrades keep it, summons are created on `UNITAI_ATTACK` (`unit_cast_create_unit`;
at sea the Naval role plays them), and units the rules create otherwise (captures, events, rituals,
gifts) take their default AI: a captured animal stays `UNITAI_ANIMAL` and roams like a barbarian
one.

Missions the AI never issues: espionage, trade missions (Great Merchants lightbulb, join or start
golden ages instead), air missions, ranged attacks. It pillages only for a Raiders leader
(`traits.rs`), in a crusade (`crusade.rs`) and with barbarian ships (`warships::barbarian`); its
fleets blockade by holding and closing seas (`warships::play`, docs/NAVAL.md), not by a mission.
Every unit of the AI takes its career (`units::promotion_value`: among the unit's own offers, what
few of its stack have, what its stats gain from the growth, and the spells a sphere opens; ships and
other old-menu promotions by their stat changes and effects) and is upgraded when gold allows
(`units::upkeep`: the best upgrade by power, keeping a reserve of 20 + 3 per city, twice that for
non-garrisons). A bankrupt empire scraps surplus garrisons and its weakest field units
(`empire::disband`; heroes never).

### Buildings

A building is built through these paths:

1. **The generic value** (`production::generic_building_value`, step 9-10 of `decide`; also what
   research uses for the techs that open buildings): points per turn, a hammer being worth 15,
   then score = value x 100 / (turns + 3), only buildings within 50 turns (12 while the city grows
   toward a settler). It reads these fields and nothing else:

   | Field (`data/json/buildings.jsonc`) | Weight |
   |---|---|
   | yields: flat, modifiers, global modifiers, from resources the city has, a water tile worked | production 15, commerce 7 a point (modifiers on the city's rate; global ones x cities up to 8 / 2); food by the citizens it grows within the horizon (`valuation::food_points`, `food_kept_points`) |
   | commerce: flat, modifiers, global modifiers, per citizen, per 10 of the Armageddon counter | gold 8, research 9, culture 4, espionage 1 a point |
   | culture, again | the plots the next border level adds and its citizens would work (`valuation::border_points`), or what the culture lifeboat pays for it in the bid's city (`victory_culture_points`) |
   | happiness, area, global, state religion's, from resources the city has | the citizen each point lets work where the cap binds within the horizon (`valuation::happiness_points`); area and global ones also x30 / x50 per other city |
   | health, area, global, from resources the city has | the food each point saves where the cap binds within the horizon (`valuation::health_points`) |
   | specialist slots, free specialist, great people points and rate | slots x15 x (population - 4, 0-8); free specialist 120; great people points 40 |
   | city defense | /2, x3 under threat |
   | a better guard type | (ranks gained) x guard cap x 35, doubled in an exposed city; guard muster x2 |
   | experience (all, unit combats up to 4, land units), military production, what unlocked units get | by the city's production |
   | trade routes and their pay (`caravans::building_value`) | a route at what one of our routes pays now (70 a commerce); the pay percent of the routes from the city |
   | free techs | the mean research left on the techs it could learn, over the horizon (`valuation::free_tech_points`) |
   | worker speed, maintenance, healing, `ai_weight` | maintenance saved as gold (`valuation::gold_points`), more as the reserve runs out |
   | leader favourites | +300 for the leader's favorite wonder, +400 for the class of its early or late one |

   Everything else a building does is invisible to it: free resources (including the mana of the
   palaces and many wonders), free promotions, religion spread, shrine commerce, specialist yields and
   commerce, resource-based modifiers, golden ages, spell resistance,
   war weariness, and every effect that lives in the rules' code, except those of the 19 buildings
   `code_effects.rs` values on the same scale (copies, experience, promotions, summons, siege effects,
   terrain, free units) and of the strongholds' buildings (`ext::building_terms`). A building whose
   value is 0 or less is never chosen by this path; after Writing a city always has a process to
   fall back on, so a building with no value is not built at all (before it, `production::fallback`
   builds the quickest building the city can construct, whatever its value).
2. **Unit-gating buildings**: `production::enabler_building`, `campaign::siege_building`,
   `casters::caster_building`, `civs::unique_casters`, the Grigori's Infirmary (see Units: production).
3. **Victory pursuit** (`victory::production`; docs/AI.md, "Victory pursuit"): a civilization
   preparing a lifeboat of its own builds two lesser towers in its best cities and the Tower of
   Mastery in one; the final Altar of the Luonnotar where the Consecrated altar stands; for a
   culture bid, culture buildings and wonders in the bid's city (by `building_culture`: flat
   culture and culture % only), else the culture process. The Armageddon ending's lifeboats
   after 100 are `ending.rs`'s (the `Lifeboat` goal).
4. **Civilization hooks** (`civs::building_value`): until 2026-10-27 the Clan of Embers' Warrens
   was the only building valued by name; `code_effects.rs` values it now.
   **Fortification** (`fortify.rs`, a demand): a city whose forecast against the hostile stacks
   in sight improves enough with its next guard-upgrading building (Palisade, Walls) builds it.
5. **Great people** (`units::great_person`): a Great Prophet of a civilization that can prepare a
   lifeboat builds the Altar's next stage (`victory::altar_work`); a Great Prophet (or Bard, Sage,
   Merchant) builds a shrine (a building with `HolyCity` and `GlobalReligionCommerce`) in a holy
   city of ours; an Engineer rushes a world or national wonder a city is building. No other building
   is built by a great person.
6. **City spells** (`magic::turn_value`, `magic::caster_target`): the buildings spells create
   are valued as a quarter of their building value, with the enemies in sight counted as its threat;
   a caster that keeps a `requires_caster` building stays in its city.

The Palace is never built unless the capital was lost (`production::building_allowed`).
Wonders go through the same generic value as any building, at peace in the more productive cities
first (`production::wonder_slot`).

### Spells

Every AI cast goes through the rules' `unit_can_cast`, plus the AI-only conditions some `req*`
functions keep (docs/AI_ONLY_RULES.md, A2). Until 2026-10-27 `unit_can_cast` refused spells with
`allow_ai` off to AI players; now `casting::castable_spells` keeps them out of the generic casting,
and only named logic casts the few it has (`unflagged.rs`: Sacrifice; `civs/balseraphs.rs`:
Arena Battle; `civs/sidar.rs`: Wane; `civs/svartalfar.rs`: Kidnap; docs/PORTING.md, "A spell's
`bAllowAI` is the AIs' to apply").

- **Battle spells** (2026-11-05; docs/ENGAGEMENTS.md, "Battle spells"): a caster's damage spell,
  heal and charm are cast in its formation battles, never on the map, by a unit with SPELL
  actions, which needs magic above 0 (`engagement/stats.rs`); since 2026-12-10 a unit of magic 0
  that holds a sphere (Bambur, Mardero, the Priests of Winter, Luridus, Chalid, the Firebow, the
  Radiant Guard, golems with Fire II) casts one of them once as its innate spell as the battle opens,
  at 15% of its attack as magic (`ENGAGEMENT_INNATE_MAGIC_PERCENT`); the AI values each it knows
  at a flat 80 (`magic::spell_worth`) and `magic::combat_caster` sends a caster that knows one
  with the stack. Wonder's outcomes and the Wonder-only spells are worth 0 and refused on the map.
- **Bound summons and auras** (2026-12-08; docs/PORTING.md, "Bound summons", "Spells without
  micromanagement"): the temporary summon spells are never cast on the map; their summons join the
  caster's battles, where each of the caster's attacks orders every one of them to attack once
  (since 2026-12-20: docs/ENGAGEMENTS.md, "Summons"), and the AI's attack decisions read the rules'
  forecast, which includes them. The aura spells (Haste, Courage, Loyalty, Regeneration, Fair Winds,
  Shadowwalk, Flaming Arrows, Poisoned Blade) are never cast; `Game::player_sync_auras` applies
  them.

- **End of the turn** (`casting::end_turn`, every unit of the player): the best spell by
  `magic::choose_turn_spell` (below); when nothing is worth casting by it, FfH's own choice
  (`casting::choose_spell`, a port of `CvUnit::chooseSpell`), then a buff (`casting::buff_cast`: the
  spell whose added promotions have the highest `ai_weight`), then a summon (`casting::summon_cast`,
  when an enemy is within the summon's moves). Summons cast this way attack at once
  (`casting::summons_attack`).
- **FfH's terms** (`casting::ffh_value`): summons by their attack rating (/ 10, x100 a unit,
  `casting::summon_value`) when an enemy is near, damage x10
  per enemy in range (minus own and neutral units), added promotions by the caster's promotion
  value, removed ones minus, unit conversion (new type's `casting::unit_value`, attack power + half
  the defense power + `ai_weight`, minus the old's), created building (its
  building value), feature or improvement +10, dispel, population x50, gold cost -4 a gold,
  immobility, the caster's sacrifice (minus level x power), halved when resistable, + `ai_weight`.
  A spell none of whose terms apply and whose `ai_weight` is 0 is worth 0 and is never cast by
  this choice. `ai_weight_city` and `ai_weight_war` are not read. `units::promotion_value` never
  returns less than 1, so a removed promotion always counts at least -1 (a cure of a curse too),
  and an added one at least +1.
- **`magic.rs`** (every civilization but the barbarians, `magic::enabled`) values in hit points what
  a spell does to the units it reaches, for the spells it models (`magic::understood`: not a world
  spell, not an ability but one that summons, and with damage, a summon, a promotion added or removed, immobility, a
  dispel, a created building, or one of the Python spells it models: Crush, Pillar of Fire, Destroy
  Undead, Domination, Heal, Earthquake, Spring, Scorch, Vitalize, Recruit, Recruit Mercenary, Sanctify, Hastur's Razor). At the end of the turn
  it values damage and curses on the enemies that can reach us, summons that attack, lasting
  blessings, short ones by the defense they add, healing, terraforming and city spells; the spells
  it does not model keep FfH's terms there. Before attacks (`magic::before_attack`, from
  `campaign::strike` and `military::assault`) every caster within two plots of the target is offered
  every castable spell but the world spells, abilities included, valued by what it does to the units
  there (`magic::attack_value`): what weakens the defenders, then summons, then blessings on the
  attackers. A caster casts there only what is worth more than its best end-of-turn value
  (`cast_phases`' reserve); when that best is a spell `magic.rs` does not model, the reserve is
  FfH's value, on a larger scale than hit points, so such a caster rarely casts before an attack.
- **World spells** (`global`): since 2026-11-11 each comes with a completion of its
  civilization's repeatable world ritual (docs/CARDS.md, "World rituals"), and since 2026-11-12
  takes effect at the completion; `world_spells::ready` and `world_spells::expert_moment` decide
  when the AI starts the ritual (FfH's AI-only timing, moved out of the rules; Into the Mist for a
  war or at 60 units).
- **Civilization hooks** (`civs::spell_value`, `civs::turn`, `civs::unit`): Calabim Feast and Gift
  Vampirism, Clan of Embers For the Horde and Rantine's Convert City, Doviello slave upgrades,
  Luchuirp Golden Hammers, Bannor Recruit, Balseraphs Loki's Disrupt and Arena Battle, Infernal
  Manes (Add to City), Sidar Wane, Svartalfar Kidnap; Govannon's Teach Spellcasting
  (`casters::govannon`) and Resurrection (`casting::resurrect`).
- **Casters**: each chooses two spheres by the spells they open (`magic::promotion_value`,
  `magic::spell_worth`), and is moved by its role in the corps (`casters::play`) and
  `magic::caster_target`. Trained by the caster corps (`casters::production`),
  `civs::unique_casters`, and production's caster step (the Infernals get a Mage Guild free in every
  city). No unit builds a mana node (the owner's decision, 2026-11-29); research values a sphere's
  technology by the deposits of its spheres we own (`mana::tech_value`).

### Projects

`production::best_project` takes a project with `ai_weight` > 0, within 40 turns, at
`weight x 100 / (turns + 5)`, only when no building is worth building; it skips seven rituals left to
dedicated logic (Samhain, The Deepening, The Draw, Stir from Slumber, Bane Divine, Glory Everlasting, Purge the
Unfaithful), and the Ascension in a captured city. The Illians build their rituals, from Samhain to Ascension, in their two most
productive cities (`civs/illians.rs`), a Tolerant leader The White Hand and Stir from Slumber in a
captured Illian city (`captured_ritual` there), and the Sheaim and Elohim their Elegy and Hallowing once a
game (`civs::own::first_ritual`).
