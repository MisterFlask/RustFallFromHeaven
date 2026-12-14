# Entities: every unit, building and spell, what it does, how to play it, how the AI uses it

An inventory of the game's entities, assembled in the entities sprint (2026-10-22): every unit (325
then, 334 at `cc57295`), building (170), spell (267 then, 320 now) and project (17 then, 39 now: the
21 world rituals are entries of spells.md) in the game data, each with what it does in the
rules, what using it well looks like for a player, and how far the AI uses it, judged from the
code (no games were played for it). The entries are in three files:

| File | What |
|---|---|
| [`entities/units.md`](entities/units.md) | units: civilians and constructs, melee, archery, mounted, recon, siege, arcane, disciples, naval, beasts, heroes, great people, summons, equipment, animals, barbarian, event and special units |
| [`entities/buildings.md`](entities/buildings.md) | city buildings, national and world wonders, buildings no city can build (palaces, granted and spell-made), projects and rituals |
| [`entities/spells.md`](entities/spells.md) | sphere spells, world spells, unit, hero, religion and civilization spells, abilities |

The facts are as of commit `cc57295` (master, 2026-12-10) for the list of entries, every land
unit's header stats, and the entries each file's "Currency" note names (the battle spells, bound
summons, auras, Wonder-only spells, the `bAllowAI` 0 spells' AI, crime, routes, guards, lifeboat
wonders, the buildings `code_effects.rs` values, the entries whose sheet showed a rules
change, all of units.md, and in spells.md every section; `HEAD` has only doc commits since
`cc57295`). The prose and AI grades of the other entries (buildings.md outside the entries its
note names) are as of `dd4bd0f` (master, 2026-10-22) and predate formation battles, city guards, squads and
the Phase 8 AI; and in the refreshed files a unit-specific rule that the battle, sheet and naval
work did not touch (in spells.md, a Python map effect as FFH2 described it) was not re-traced to
the code. Rules and AI change; when an entry and
the game disagree, the game is right, and the entry is out of date. The live source for what an
entity does is its help text (`ffh-play`, `crates/ffh-play/src/view/help/`, ports of C++
`CvGameTextMgr`), which is built from the same tables; the live source for the AI is
`crates/ffh-ai` (docs/AI.md). "The AI" here is `ffh-ai`, the game's AI. `ffh-cppai`, the port of the
FFH2 0.41 C++ AI kept for comparison (docs/CPPAI.md), is not covered.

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
summary. The script's AI lines (as of `cc57295`) do not know battle spells, auras or bound
summons, which they report as "never cast by the generic choice" or by FfH's terms; nor
`code_effects.rs` or the route keys among the building values. Read those entries' AI from the
code. The refresh to `cc57295` diffed the sheets of `dd4bd0f` (generated with the script of
`663d12de`, the commit that added it) and `cc57295`.

## Summary

| File | Entries | Directed | Valued | Partial | Incidental | Unused | Not an AI choice |
|---|---|---|---|---|---|---|---|
| [units](entities/units.md) | 334 | 27 | 111 | 58 | 35 | 19 | 84 |
| [buildings and projects](entities/buildings.md) | 188 | 14 | 65 | 32 | 15 | 32 | 30 |
| [spells](entities/spells.md) | 321 | 38 | 97 | 53 | 37 | 75 | 21 |
| all | 843 | 79 | 273 | 143 | 87 | 126 | 135 |

Each file opens with the same table by section. Read the grades as how much of an entity the code
can use, not as how often it shows up in games: a Valued unit behind a tech the AI rarely
researches is still rare, and several Directed world spells have AI timings that seldom open (each
entry says so). Units and spells that only the barbarians have are graded by how the barbarian AI
uses them.

## Coverage (R7)

This inventory is the coverage report of docs/AI_ARCHITECTURE.md's R7: a report of the entities
the AI's classifiers do not reach, not a failing test. Read from the summary above: 126 entities
are Unused and 87 Incidental (213 of 843), and 143 Partial; the 79 Directed ones have logic that
names them or their kind (counted as the entries give them at `cc57295`; the grades of units.md
and of spells.md were re-checked then, the others not since `dd4bd0f`, see the as-of
note above).

Since Phase 8 (2026-12-07; docs/AI_ARCHITECTURE.md, section 8) the content modules' logic
enters the generic AI only through the extension points of `crates/ffh-ai/src/ext.rs` (docs/AI.md,
"Where content and probes enter"), so a Directed entity played by a content module is found from
its point. Directed entities whose play is the generic AI's own (settlers and workers, siege
engines, transports, great people, the Siege Workshop) have no point: their names sit in the
generic modules counted below. The points are a job generator (world
spells, rituals, the Khazad's tunnels), a demand generator (a civilization's units and buildings,
the cards' units), a decision override, an executor (a civilization's or card's unit) or a value
term. R2 asks that entity names stay in content modules. Counted on 2026-12-07 (string literals of
type names, `"UNIT_..."`, `"TECH_..."`, ..., on the non-test code lines of `crates/ffh-ai/src`):
156 distinct names in the 36 content modules (`civs/`, `traits.rs`, the cards, world spells and
rituals, `lanun_khazad.rs`, `sea_ice.rs`; the probes name none), and 142 in 15 generic modules:
`code_effects.rs` 42 (the buildings whose effects the rules implement in code), `tech_plan.rs` 34
(FfH's per-civilization beelines), `magic.rs` 26, `victory.rs` 15, `workers.rs` 12,
`production.rs` 8 (rituals and the hero promotion), `campaign.rs` 5 (the conqueror drive),
`casting.rs`, `finance.rs`, `governor.rs` and `research.rs` 2 each, `casters.rs`, `mana.rs`,
`prices.rs` and `unflagged.rs` 1 each. Those are the names a later move takes behind a point;
when an AI change adds a name, it adds it to a content module and registers the point.

## What the inventory shows

The patterns that recur across many entries (each entry gives its own case), as found at
`dd4bd0f` (2026-10-22). Since then: `code_effects.rs` (2026-10-27) values the code effects of 19
buildings (the golem workshops, the Chancel of Guardians, the Cave of Ancestors, the Planar Gate,
the Warrens, ...); the rules no longer refuse `bAllowAI` 0 spells to AI players (2026-10-27: ffh-ai
keeps them out, `casting::castable_spells`, and casts Arena Battle, Sacrifice, Wane and Kidnap by
their own logic); the Mystic (`UNIT_APPRENTICE`, 2026-12-01) is an arcane unit that needs only an
Elder Council; land units fight formation battles with stat sheets (docs/ENGAGEMENTS.md), and the
sphere damage spells are battle spells (2026-11-05); summons are bound to their casters and join
their battles, and the aura spells are never cast (2026-12-08); routes replaced trade routes
(docs/TRADE.md); the Tower of Mastery and the Altar of the Luonnotar win nothing (2026-12-06,
lifeboat wonders; within reach since 2026-12-13: one mana for each lesser tower, three altar
stages, no cultural victory, docs/ARMAGEDDON_ENDING.md); crime is gone; missionaries go abroad and the AIs vote in the councils
(`e7e43789`, 2026-10-22, just after `dd4bd0f`); the warships play every ship that is not a
transport, worker or explorer (2026-11-10/11, `warships.rs`, docs/NAVAL.md); and land units have
no strength (2026-11-21, docs/UNIT_STATS.md): the AI's unit power reads attack and defense
ratings, which count typed attack. The items below that those changes touch are history, each
marked where it applies.

**Most civilizations never get arcane casters.** Adepts need a Mage Guild in the training city.
The guild has no field the building value reads (value 0), `production::enabler_building` takes
only defenders and attackers, and the generic caster step comes after every building worth
building, so only `civs::unique_casters` builds one (Amurites, Svartalfar); the Doviello and Clan
Shamans need none and every Infernal city gets a free guild. Every other civilization has Adepts,
Mages and Archmages only in a captured city that kept its guild (the Catacomb Libralus, which
gives guilds everywhere, itself needs one). Casters that do exist are used well (`magic.rs`), and
casters also come from heroes, priests and unique units; but most of the 72 sphere spells, Valued
in themselves, have no AI caster in most games. (Training casters by what their spells are worth
was tried and lost wins: docs/AI_LOG.md, "Casters through a Mage Guild".)

**Valuations blind to the main effect.**
- The generic building value reads yields, commerce, happiness, health, specialists, experience
  and a few more fields. What it does not read decides many buildings: free buildings in every city
  (the Guild of Hammers' Forges, the Catacomb Libralus' guilds, The Nexus, the Tower of Eyes, the
  Grand Menagerie: valued at their token culture), free resources (palaces' mana, the Mines of
  Gal-Dur's iron, the Brewing House's ale), free promotions, golden ages, free techs, global
  experience, sea yields and sea experience (the Shipyard is worth 0), and every effect in Python
  (on a unit built: the golem workshops, the Asylum, the Chancel of Guardians). Only 5 of the 30
  world wonders have their main effect read.
- Its new-city culture term never applies (it reads `CommerceChanges`; buildings keep their
  culture in `ObsoleteSafeCommerceChanges`), so a Monument is worth 80 instead of 380.
- City-spell buildings are valued as if the city were not threatened (`building_value(g, c, b, 0)`
  in `magic.rs`): Wall of Stone is worth 3 and never draws a caster to a besieged city.
- Summons are valued by their type's base strength: mana affinity (10 of the 24 summons), the Tower
  of the Elements' Strong and copied promotions are not seen; the Djinn (strength 1 plus one per
  mana) looks worthless. Since: a summon is valued by its type's attack rating, typed attack
  included (`casting::summon_value`, `magic::summon_value`); affinity and Strong are still unseen,
  and the bound summons (2026-12-08) join their casters' battles with no valuation.
- `magic::promo_pct` reads `iCombatPercentDefense` for defense, a field the rules never apply (they
  apply `iCombatPercent` to attack and defense): Shield of Faith, Withered, Enraged and Puppet are
  misvalued. Resolved by the stat sheets: `promo_pct` reads a promotion's defense percent
  (`combat_percent_defense`, from `stat_changes`), which the rules now apply.
- Unit power counts the attack and defense ratings (since 2026-11-21: the sheet plus typed attack;
  before, strength and damage types), moves, first strikes, withdrawal, collateral and city
  bonuses, never free promotions, abilities or immortality, and the Defense role ignores
  `bNoDefensiveBonus` (the War Tortoise outranks the Crossbowman as a garrison). Units reached by
  upgrade at a minimum level (Immortal, Ogre Warchief, Vampire Lord, the high priests) come only
  when a stronger target is blocked: `units::upkeep` takes the upgrade with the most raw power.

**FfH's spell terms, where `magic.rs` does not reach.** Abilities, world spells and Python-only
spells keep `casting::ffh_value`, which often reduces to the spell's `iAIWeight`:
- flat weights decide whatever the situation: Create Puppet's 1000 (Loki's Entertain never fires),
  Wonder's 300 every turn, every Take X (promotion) at 50, Call Blizzard turning our own land to
  tundra, Steal (which can start a war), Hastur's Razor;
- costs that happen in Python are not counted: Form Wolf Pack kills two wolves for a flat 100 and is
  always cast, while Add to Wolf Pack, which sets `bSacrificeCaster`, is worth -200 and never cast;
- `units::promotion_value` never returns less than 1, so a removed promotion always costs at least
  1: Rebuild Barnaxus, Release from Cage and the Potion of Restoration are worth -1 and never cast,
  and every allowed Take X (unit) pick-up is always cast;
- Declare Nationality is worth 49, so units with hidden nationality give it up at their first end of
  turn: Veil of Night is undone within a turn, and the Nightwatch, Shadowriders, Alazkan (who keeps
  it only while Mirror is worth more) and the Black Wind lose theirs;
- before an attack, the caster's reserve is its best end-of-turn value (`magic::cast_phases`); when
  that is FfH's value it is on a larger scale than the hit points strike values are in, so dragons
  never breathe fire before a strike, and Wonder, Domination and Resurrection casters sit strikes
  out. 27 of the 61 spells `magic.rs` models are worth 0 before a strike (Haste, Blur, Courage,
  Regeneration, city spells, terraforming, permanent summons).

**Rules that refuse the AI.** 57 of the 267 spells have `bAllowAI` 0 and are never cast by an AI:
every Explore Lair (the AI's units destroy the lairs they can and never explore one, so it gets
almost no items or lair rewards), the Found Temple spells, the Scorpion Clan hires, Arena Battle,
Buy a Slave, Sing, Taunt, Sprint, Hide, Split Commander, Promote Settlement, Open Chest, the Take X
(building) spells, the crews and Flesh Golem growth.

**Missions the AI never issues.** The only construct order is a great person's shrine: the Academy
(Great Sage), the Command Post, the two Altar of the Luonnotar stages before the final one, the
animal cages and pens (so the Grand Menagerie) and the Freak Show are never built. No trade
missions, no hurrying but a Great Engineer's wonder rush, no pillage, no great works (the Great
Bard's was for the cultural victory, gone since 2026-12-13), no missionaries abroad, no voting (no Council resolution ever passes
among AIs: the Smugglers' Port and the Gambling Ring never come). Since `e7e43789` (2026-10-22)
missionaries go abroad (`units::abroad_religion`, `production::abroad_targets`) and the AIs vote
and propose (`council.rs`); a leader with the Raiders trait (`traits.rs`), a crusade
(`crusade.rs`) and barbarian ships (`warships::barbarian`) pillage.

**Units the AI owns but does not command.** Units keep the AI type they were created with:
summons are created on `UNITAI_ATTACK` (army units; at sea Naval, which holds: a summoned Kraken
never moves); captured animals, Wild Hunt wolves, Hunter-event animals and the Pact of the
Nilhorn's giants keep `UNITAI_ANIMAL` and roam like barbarian animals (an AI's captured Bear or
Lion Pride alone on unowned land casts Create Den and becomes a barbarian with a new lair);
`units::role_of` ignores damage-type strength, so a Lightning Elemental (0 base strength) holds.
Barbarian sea units hold too (Sea Serpent, Giant Tortoise, Leviathan, the Sailor's Dirge): there is
no naval combat logic for anyone. Since: the warships (2026-11-10/11) play every sea unit of the
Naval role, a summoned Kraken included (`warships::play`), and the barbarians' ships and sea
animals (`warships::barbarian`); `UnitInfo::fights` counts typed attack (stat sheets), so the
Lightning Elemental is an army unit. Owned animals still roam (Wild Hunt, gone since 2026-11-11,
no longer makes wolves). Production trains 15 of the 23 recon units only as attackers (their
default `UNITAI_EXPLORE` bars the Defense role and their `UnitAIs` lack `EXPLORE`), and the six
tier-3 priests only as garrisons.

**Victory goals the AI no longer pursues.** The Tower of Mastery and the Altar of the Luonnotar are
never the AI's own goal (`victory::plan_ours`, `3041631`, the owner's decision): the five towers
and the altar stages are Unused. No unit builds a mana node (the owner's decision, 2026-11-29): a
sphere's resource on our land counts once its sphere's technology is known (the owner's decision;
no route needed, the default), and a node the Wellspring places or a unique site counts at once
(default), so the mana-gated wonders and spheres come with the land, a palace, a trade or the
Wellspring.

**Unique content.** Under the owner's rule that civilizations use their own mechanics, the gaps
that remain are mostly unique buildings and rituals: of 22 unique city buildings only the Warrens
is valued by name, 5 are never built (the three Luchuirp golem workshops, the Cave of Ancestors,
the Planar Gate) and 10 are built without their distinctive effect being seen; of the Illians' six
rituals two are built on purpose; heroes are trained reliably but play as army units (only Loki
and Corlindale move as casters, and caster heroes with an attack rating fight in the stacks).

## Worth a follow-up

The AI gaps the writers ranked highest, in a rough order of value for the cost (each entry named has
the details; none of these was measured here, and docs/AI_LOG.md lists related attempts):

1. **The new-city culture term**: read `obsolete_safe_commerce_change` (Monument and early culture
   buildings; one line).
2. **Hidden nationality**: value Declare Nationality at 0 unless a reason holds (Veil of Night,
   Nightwatch, Shadowrider, the Black Wind), then use the deniable raids.
3. **Units the AI owns**: put owned animals and sea summons on an army AI type (and stop owned
   animals casting Create Den); count damage-type strength in `units::role_of`. Partly built:
   `units::role_of` counts typed attack (`UnitInfo::fights`, stat sheets) and sea summons play as
   warships (2026-11-11); owned animals still roam and cast Create Den.
4. **`FreeBuilding` and one-shot effects** in the building value (Guild of Hammers, Catacomb
   Libralus, The Nexus, Tower of Eyes; golden ages, free techs, global experience).
5. **Casters for every civilization**: a Mage Guild where casters are wanted (the earlier attempt
   lost wins; its log entry says why).
6. **The pre-strike reserve**: compare strike values with a reserve on the same scale (dragons,
   Wonder, Domination, Resurrection), and value Wonder by the enemies around.
7. **Summon strength** as the rules will make it (affinity, Strong). Superseded: summons are
   bound to their casters and fight in their battles (2026-12-08), and the AI's attacks read the
   rules' forecast, which includes them.
8. **Lairs**: an explore decision (Explore Lair is `bAllowAI` 0; since 2026-10-27 that is the
   AI's to apply, not a rules refusal).
9. **Equipment**: give items to the unit they suit and fetch them; Rebuild Barnaxus (worth -1).
10. **Unique buildings and rituals** valued by their effect (golem workshops, Cave of Ancestors,
    Samhain, The Deepening). Built for the buildings: `code_effects.rs` (2026-10-27).
11. **City spells under threat** (Wall of Stone), **Earthquake** next to the target only,
    **`promo_pct`'s defense field** (resolved by the stat sheets), **Dispel Magic** that can undo
    our own mana node.
12. **Great people**: the Academy, trade missions, lightbulbing where they stand.
13. **Naval combat**, then the Shipyard and its ships. Naval combat built: the warships
    (2026-11-10/11, `warships.rs`, docs/NAVAL.md); the generic value still reads no sea
    experience, so the Shipyard is worth 0 there.
14. **Votes** (`choose_election`, `diplo_vote` keep the controller defaults). Built: `council.rs`
    (`e7e43789`, 2026-10-22).

## Stale or wrong text found

Found while writing; the entries follow the code:
- docs/AI.md, "Generic gaps": said the generic production never builds `PrereqBuilding` buildings
  (fixed by `b6faa0a`; corrected in this sprint).
- `crates/ffh-ai/src/civs/amurites.rs`: says Arcane Lacuna is never cast (an expert moment times it
  now); `world_spells::expert_moment`'s comment repeats the help's Religious Fervor (the port puts a
  priest in every city).
- docs/AI_LOG.md, "Manes added to cities": FfH's value of Add to City is now -400 at level 1, not
  -250 (same conclusion).
- Help and strategy texts that disagree with the rules' Python: Sacrifice at the Pyre (summons Fire
  Elementals, no research), Bane Divine (kills disciples), Glory Everlasting (also undead), The
  Deepening (temporary terrain), Citadel of Light (fire damage, no Fireball), Herald's Call,
  Feed, Call of the Grave, Religious Fervor, Aquae Sucellus (cures only Diseased), Tower of
  Necromancy, Tower of the Elements.
- `data/text/en.tsv:11226`: a U+0092 character for the apostrophe in "Syliven's".

## How to read an entry

```
### Axeman (`UNIT_AXEMAN`)
*Melee, tier 2 · 60 hammers · 4/4, 1 move · Bronze Working, a Training Yard · every civilization but ...*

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
| **Unused** | A player could use it; the AI never does: ffh-ai keeps its `bAllowAI` 0 spells out (`casting::castable_spells`), its value is always 0, no production role takes it, it is excluded on purpose, or it needs something the AI never does. |
| **Not an AI choice** | There is no decision for the AI to make about getting it: the rules give it, place it or swap it themselves (palaces in the first city, the Dwarven Vault stages by the treasury, items dropped when their holder dies, animals and barbarian units, heroes and units an event, ritual or other civilization's arrival creates). Unlike Unused, nothing is being left on the table; the entry says how the AI handles the unit or building once it has one. |

## How the AI gets and uses entities

Every entry's "AI" paragraph refers to the machinery below. Function names are given as
`file::function` (in `crates/ffh-ai/src/`), which is stable across edits; docs/AI.md describes the
same code by area, with the measurements behind each choice.

### Units: production

`production::decide` is a priority list, run when a city's queue empties (docs/AI.md, "Cities"):
a defender when the city has none or is outmatched; a second defender after
turn 30 (capital, cities near barbarians); a victory item (culture) when the goal is 30 turns away; an
explorer from the capital while a fifth of the home landmass is unknown; settlers
(`expansion::settler_choice`); the civilization's own items (`civs::production`); an amphibious
assault fleet; a transport for a settler waiting in port; a sea explorer; a
unit-enabling building; defenders up to the garrison quota; a small mobile force;
the victory goal's items (culture); **heroes**; hero ships; the siege operation's force
(`campaign::army_choice`) and siege engines; buildings by value (below); the army interleave;
**casters** (`(cities + 2) / 4`, one more for a leader with `iAIValueMage` > 100, only while a unit
is affordable); **missionaries** (one at a time, for the state religion, while a city of ours
lacks it); attackers to the army target; the best building; a project; a process.

Each unit step asks `production::best_unit(city, role)`, which takes only the units the city's
civilization has for their class (`Game::city_offers_unit`) and that the rules let it train
(`city_can_train`), and whose type passes `production::role_ok` for the role:

| Role | A unit qualifies when (`role_ok`) | Scored by (`best_unit`) |
|---|---|---|
| Defense | a *fighter* (attack rating > 0: the sheet's attack plus typed attack, a ship's strength x10; does not found cities, not a hero, default AI not `UNITAI_MAGE`) whose `UnitAIs` list holds `CITY_DEFENSE`, `CITY_COUNTER`, `ATTACK` or `COUNTER`, default AI not `EXPLORE` | city defense (`type_city_defense`): defense rating (the attack rating if it is 0) x10, x city defense %, + first strikes |
| Attack, CityAttack | a fighter, not `bOnlyDefensive`, with `ATTACK` or `ATTACK_CITY` in `UnitAIs` (or an animal, which only a building trains), and not a siege engine (default AI `ATTACK_CITY`/`COLLATERAL` with bombard or collateral) | attack rating x10 (`view::type_attack_power`), + moves, first strikes, withdrawal, collateral (CityAttack: x city attack %, collateral x2) |
| Siege | a fighter with `ATTACK_CITY` or `COLLATERAL` in `UnitAIs` and bombard or collateral damage | attack power + bombard x20 + collateral x3 |
| Settler | `SETTLE` in `UnitAIs` and `bFound` | per turn |
| Hero / SeaHero | default AI `UNITAI_HERO` or the Hero promotion for free; attack rating > 0, or a born caster (Corlindale; not at sea) | as Attack |
| Mage | default AI `UNITAI_MAGE`, or `WARWIZARD` in `UnitAIs` | 100 + moves x10 + tier x50 |
| Explore / SeaExplore | `EXPLORE` in `UnitAIs` (at sea: attack rating > 0 and `EXPLORE_SEA` or `ATTACK_SEA`) | moves x10 + tier x50 (at sea: moves x60 + attack rating, + 50 for `EXPLORE_SEA`) |
| Transport | a ship with cargo space for land units and no special cargo | cargo x100 + moves x30 + attack rating / 2 |
| Missionary (`best_missionary`) | `MISSIONARY` in `UnitAIs` and it spreads the state religion | the first that qualifies |

The unit's `iAIWeight` is added to the power. Military roles score power squared per turn of
production (`power^2 / (turns + 4)`), so a stronger unit wins unless it is much dearer; free
promotions, spells and abilities do not count in the power (only the attack and defense ratings,
typed attack included, moves, first strikes, withdrawal, collateral, bombard and city bonuses
do). Units with
`iMinLevel` above 0 cannot be trained (the rules: `city_can_train` refuses them to every player);
they come by upgrade. Optional units
are trained only while one more is affordable (`economy::can_afford_unit`). A unit that passes no
role is never trained by the generic steps; only a civilization step that names it
(`civs/*.rs`) can train it.

Buildings that gate units (`PrereqBuilding`, `PrereqBuildingClass`) are built for them by three
paths only: `production::enabler_building` (a defender or attacker at least a third better, or a
third better per hammer, than the city's best, in at most half the cities, within 20 turns);
`campaign::siege_building` (the Siege Workshop in the most productive city when the siege
operation wants engines and no city can train one); and `civs::unique_casters` (the Amurites,
Clan of Embers, Doviello and Svartalfar: casters up to `(cities + 2) / 2` from the most productive
city, which first builds the Mage Guild for the Amurites' and Svartalfar's Adepts; the Shamans
need none). Otherwise a gating building comes only from its own value.

Research toward units: `research::tech_value` counts a better defender or attacker against the
military pressure it sees, the first arcane unit, the first transport; `civs::tech_value` adds
1500 for a tech that completes a unique unit of the civilization (its tech and its building's).

### Units: in the field

`units::play` gives every group one decision a turn by its head unit's role (`units::role_of`,
from the unit's AI type, set by production when it trains the unit, or its default AI):

| Role | Default AI types | What it does |
|---|---|---|
| Settler | `SETTLE`, or `bFound` | `expansion::settler`: to the best reachable site with an escort, overseas by transport |
| Worker | `WORKER` (the Worker, the Mud Golem, the Pioneer, the Slave) | `workers::worker` (docs/WORKS.md; the workers' AI: docs/AI.md) |
| Garrison | `CITY_DEFENSE`, `CITY_COUNTER`, `CITY_SPECIAL` | fills the city that most needs a defender, fortifies |
| Army | any other unit that fights (the `_` branch, `UnitInfo::fights`: an attack or defense rating above 0, typed attack included, so the Lightning Elemental is one; `ATTACK`, `ATTACK_CITY`, `COLLATERAL`, `COUNTER`, `RESERVE`, `PILLAGE`, `FEASTING`, ...) | `military::army`: merge into stacks, attack what it can beat, heal, defend cities in peril, escort settlers, the siege operation (`campaign.rs`: gather, march, strike), hunt barbarians and animals |
| Explorer | `EXPLORE` | reveal the land and goody huts one safe turn at a time, then join the army |
| Great person | `PROPHET`, `ARTIST`, `SCIENTIST`, `GENERAL`, `MERCHANT`, `ENGINEER` | a great work for a culture victory; a shrine in a holy city of ours; an Engineer rushes a wonder; else lightbulb (`MISSION_DISCOVER`), join as a specialist, start a golden age |
| Missionary | `MISSIONARY` | spreads its religion in our cities that lack it; abroad, once our holy city of it has its shrine, in a foreign city within reach (`units::abroad_religion`, `abroad_city`; `e7e43789`) |
| Caster | `MAGE`, `WARWIZARD`, `TERRAFORMER`, `MANA_UPGRADE`, `MEDIC`; heroes that cannot attack | `magic::caster_target`: with the stack nearest the operation's target, to the units its lasting blessings are for, to the cities its city spells are for, to land to terraform; else the most threatened city (`MANA_UPGRADE`, the node builder's type until no unit built nodes, 2026-11-29, takes a caster role as any other: `casters::play`) |
| Animal | `ANIMAL` | attacks what it can beat, else roams (barbarian and animal players) |
| Transport, sea explorer | ships | `naval::transport` (settlers overseas, amphibious assaults), `naval::sea_explore` |
| Naval | other sea units (warships, sea summons, idle transports and finished sea explorers; for the barbarians their ships and sea animals) | `warships::play`: heal, attack ships they beat, escort, attack together, blockade a besieged city's sea, guard, gather, close an enemy's seas, hold a guard post (docs/NAVAL.md); the barbarians' `warships::barbarian`: attack, hunt, pillage, wander |
| Other | units with nothing to do (no attack or defense, no builds) | hold |

The role comes from the unit's AI type: production sets it to the step's (Defense trains a
`CITY_DEFENSE` garrison, Attack and Siege an `ATTACK`/`ATTACK_CITY` army unit, Explore an explorer,
Mage a caster), upgrades keep it, summons are created on `UNITAI_ATTACK` (`unit_cast_create_unit`; at sea the Naval role plays them),
and units the rules create otherwise (captures, events, rituals, gifts) take their default AI: a
captured animal stays `UNITAI_ANIMAL` and roams like a barbarian one.

Missions the AI never issues: espionage, trade missions (Great Merchants lightbulb, join
or start golden ages instead), air missions, ranged attacks. It pillages only for a Raiders leader
(`traits.rs`), in a crusade (`crusade.rs`) and with barbarian ships (`warships::barbarian`); its
fleets blockade by holding and closing seas (`warships::play`, docs/NAVAL.md), not by a mission. Every unit of the AI is
promoted (`units::promotion_value`: stat changes as a share of the unit's own stats, defense
twice for garrisons, typed attack points x4, moves for field units, first strikes, healing, spell damage for casters, and the spells a sphere opens) and upgraded when gold
allows (`units::upkeep`: the best upgrade by power, keeping a reserve of 20 + 3 per city, twice
that for non-garrisons). A bankrupt empire scraps surplus garrisons and its weakest field units
(`empire::disband`; heroes never).

### Buildings

A building is built through these paths:

1. **The generic value** (`production::generic_building_value`, step 9-10 of `decide`; also what
   research uses for the techs that open buildings): points per turn, a hammer being worth 15,
   then score = value x 100 / (turns + 3), only buildings within 50 turns (12 while the city grows
   toward a settler). It reads these fields and nothing else:

   | XML | Weight |
   |---|---|
   | `YieldChanges`, `YieldModifiers`, `GlobalYieldModifiers` | food 20, production 15, commerce 7 a point (modifiers on the city's rate; global ones x cities up to 8 / 2) |
   | `CommerceChanges` + `ObsoleteSafeCommerceChanges`, `CommerceModifiers`, `GlobalCommerceModifiers` | gold 8, research 9, culture 4, espionage 1 a point. A bonus for flat culture in a new city (x150, up to 3, culture level 1 or less, up to 120 hammers) reads `CommerceChanges` only, and every buildable building keeps its culture in `ObsoleteSafeCommerceChanges` (only the unbuildable Freak Show has culture in `CommerceChanges`), so it never applies: a Monument is worth 80, not 380 |
   | `iHappiness`, `iAreaHappiness`, `iGlobalHappiness`, `iStateReligionHappiness` (with a `StateReligion`), `BonusHappinessChanges` (resources the city has) | 180 a face at the cap, 100 one below, 35 otherwise; area and global ones also x30 / x50 per other city |
   | `iHealth`, `iAreaHealth`, `iGlobalHealth`, `BonusHealthChanges` | 120 at the cap, 60 within 2, 20 otherwise |
   | `SpecialistCounts`, `iFreeSpecialist`, `iGreatPeopleRateChange`, `iGreatPeopleRateModifier` | slots x15 x (population - 4, 0-8); free specialist 120; great people points 40 |
   | `iDefense` | /2, x6 under threat |
   | `iExperience`, `UnitCombatFreeExperiences` (up to 4), `DomainFreeExperiences` (land only), `iMilitaryProductionModifier` | by the city's production |
   | `iTradeRoutes`, `iCoastalTradeRoutes`, `iTradeRouteModifier` (since the routes, 2026-11-21: `caravans::building_value`) | a route at what one of our routes pays now (20 a commerce); the pay percent of the routes from the city |
   | `iFoodKept`, `iWorkerSpeedModifier`, `iMaintenanceModifier`, `iHealRateChange`, `iAIWeight` | food kept by the food rate; maintenance saved as gold (80, 160 when short) |
   | leader favourites | +300 for the leader's `FavoriteWonder`, +400 for its `iFavoriteEarlyWonder`/`iFavoriteLateWonder` class |

   Everything else a building does is invisible to it: free resources (`FreeBonus`, including the
   mana of the palaces and many wonders), free promotions (`FreePromotion`,
   `bApplyFreePromotionOnMove`), religion spread, shrine commerce, specialist yields and commerce,
   sea plot yields, resource-based modifiers, free techs, golden ages, the Armageddon counter,
   spell resistance, war weariness, and every effect that lives in Python, except the 19 buildings
whose code effects `code_effects.rs` values on the same scale (since 2026-10-27: copies,
experience, promotions, summons, siege effects, terrain, free units). A building whose
   value is 0 or less is never chosen by this path; after Writing a city always has a process to
   fall back on, so a building with no value is not built at all (before it, `production::fallback`
   builds the quickest building the city can construct, whatever its value).
2. **Unit-gating buildings**: `production::enabler_building`, `campaign::siege_building`,
   `civs::unique_casters`, the Grigori's Infirmary (see Units: production).
3. **Victory pursuit** (`victory::production`): for a cultural victory, culture buildings and
   wonders in the cities nearest legendary (by `building_culture`: flat culture and culture %
   only), else the culture process; silent since 2026-12-13, when the cultural victory was
   dropped (`culture_eta` estimates nothing), until the AI is taught to raise a city for the
   culture lifeboat. The code also has branches for the Tower of Mastery (the five
   towers) and the Altar of the Luonnotar (the final altar); `victory::plan_ours` dropped them
   (`3041631`, the owner's decision, 2026-10-21: solitaire victories), and since 2026-12-06 neither
   is a victory (docs/ARMAGEDDON_ENDING.md: lifeboat wonders), so `tower_eta` and `altar_eta`
   estimate nothing and no rival is a target for them. The Armageddon ending's lifeboats are
   `ending.rs`'s (the `Lifeboat` goal).
4. **Civilization hooks** (`civs::building_value`): until 2026-10-27 the Clan of Embers' Warrens
   was the only building valued by name; `code_effects.rs` values it now.
   **Fortification** (`fortify.rs`, a demand): a city whose forecast against the hostile stacks
   in sight improves enough with its next guard-upgrading building (Palisade, Walls) builds it.
5. **Great people** (`units::great_person_build`): a Great Prophet (or Bard, Sage, Merchant) builds
   a shrine (a building with `HolyCity` and `GlobalReligionCommerce`) in a holy city of ours; an
   Engineer rushes a world or national wonder a city is building. No other building is built by a
   great person.
6. **City spells** (`magic::turn_value`, `magic::caster_target`): the buildings spells create
   (`CreateBuildingType`) are valued as a quarter of their building value; a caster that keeps a
   `bRequiresCaster` building stays in its city.

The Palace (`bCapital`) is never built unless the capital was lost (`production::building_allowed`).
Wonders go through the same generic value as any building (no city is chosen to build them; the
first city whose queue empties and finds one worth it starts it).

### Spells

Every AI cast goes through the rules' `unit_can_cast`, plus the AI-only conditions some `req*`
functions keep (docs/AI_ONLY_RULES.md, A2). Until 2026-10-27 `unit_can_cast` refused spells with
`bAllowAI` 0 to AI players; now `casting::castable_spells` keeps them out of the generic casting,
and only named logic casts the few it has (`unflagged.rs`: Sacrifice; `civs/balseraphs.rs`:
Arena Battle; `civs/sidar.rs`: Wane; `civs/svartalfar.rs`: Kidnap; docs/PORTING.md, "A spell's
`bAllowAI` is the AIs' to apply").

- **Battle spells** (2026-11-05; docs/ENGAGEMENTS.md, "Battle spells"): a caster's damage spell,
  heal and charm are cast in its formation battles, never on the map, by a unit with SPELL
  actions, which needs magic above 0 (`engagement/stats.rs`); since 2026-12-10 a unit of magic 0
  that holds a sphere (Bambur, Mardero, the Priests of Winter, Luridus, Chalid, the Firebow, the
  Radiant Guard, golems with Fire II) casts one of them once as its innate spell as the battle opens,
  at half its attack as magic (docs/ENGAGEMENTS.md, "Battle spells"); the AI values each it knows
  at a flat 80 (`magic::spell_worth`) and `magic::combat_caster` sends a caster that knows one
  with the stack. Wonder's outcomes and the Wonder-only spells are worth 0 and refused on the map.
- **Bound summons and auras** (2026-12-08; docs/PORTING.md, "Bound summons", "Spells without
  micromanagement"): the temporary summon spells are never cast on the map; their summons join
  the caster's battles, and the AI's attack decisions read the rules' forecast, which includes
  them. The aura spells (Haste, Courage, Loyalty, Regeneration, Fair Winds, Shadowwalk, Flaming
  Arrows, Poisoned Blade) are never cast; `Game::player_sync_auras` applies them.

- **End of the turn** (`casting::end_turn`, every unit of the player): the best spell by
  `magic::choose_turn_spell` (below); when nothing is worth casting by it, FfH's own choice
  (`casting::choose_spell`, a port of `CvUnit::chooseSpell`), then a buff (`casting::buff_cast`: the
  spell whose added promotions have the highest `iAIWeight`), then a summon (`casting::summon_cast`,
  when an enemy is within the summon's moves). Summons cast this way attack at once
  (`casting::summons_attack`).
- **FfH's terms** (`casting::ffh_value`): summons by their attack rating (/ 10, x100 a unit,
  `casting::summon_value`) when an enemy is near, damage x10
  per enemy in range (minus own and neutral units), added promotions by the caster's promotion
  value, removed ones minus, unit conversion (new type's `casting::unit_value`, attack power + half
  the defense power + `iAIWeight`, minus the old's), created building (its
  building value), feature or improvement +10, dispel, population x50, gold cost -4 a gold,
  immobility, the caster's sacrifice (minus level x power), halved when resistable, + `iAIWeight`.
  A spell none of whose terms apply and whose `iAIWeight` is 0 is worth 0 and is never cast by
  this choice. `iAIWeightCity` and `iAIWeightWar` are not read. `units::promotion_value` never
  returns less than 1, so a removed promotion always counts at least -1 (a cure of a curse too),
  and an added one at least +1.
- **`magic.rs`** (every civilization but the barbarians, `magic::enabled`) values in hit points
  what a spell does to the units it reaches, for the spells it models (`magic::understood`: not a
  world spell, not an ability, and with damage, a summon, a promotion added or removed,
  immobility, a dispel, a created building, or one of the Python spells it models: Crush, Pillar
  of Fire, Destroy Undead, Domination, Heal, Earthquake, Spring, Scorch, Vitalize, Recruit). At the
  end of the turn it values damage and curses on the enemies that can reach us, summons that
  attack, lasting blessings, short ones by the defense they add, healing, terraforming and city
  spells; the spells it does not model keep FfH's terms there. Before attacks (`magic::before_attack`, from
  `campaign::strike` and `military::assault`) every caster within two plots of the target is
  offered every castable spell but the world spells, abilities included, valued by what it does
  to the units there (`magic::attack_value`): what weakens the defenders, then summons, then
  blessings on the attackers. A caster casts there only what is worth more than its best
  end-of-turn value (`cast_phases`' reserve); when that best is a spell `magic.rs` does not model,
  the reserve is FfH's value, on a larger scale than hit points, so such a caster rarely casts
  before an attack (a dragon's Breathe Fire holds about 600 next to an enemy).
- **World spells** (`bGlobal`): since 2026-11-11 each comes with a completion of its
  civilization's repeatable world ritual (docs/CARDS.md, "World rituals"), and since 2026-11-12
  takes effect at the completion; `world_spells::ready` and `world_spells::expert_moment` decide
  when the AI starts the ritual (FfH's AI-only timing, moved out of the rules; Into the Mist for a
  war or at 60 units).
- **Civilization hooks** (`civs::spell_value`, `civs::turn`, `civs::unit`): Calabim Feast and Gift
  Vampirism, Clan of Embers For the Horde and Rantine's Convert City, Doviello slave upgrades,
  Luchuirp Golden Hammers, Bannor Recruit, Balseraphs Loki's Disrupt and Arena Battle, Infernal
  Manes (Add to City), Sidar Wane, Svartalfar Kidnap; Govannon's Teach Spellcasting
  (`casters::govannon`) and Resurrection (`casting::resurrect`).
- **Casters**: promoted toward the spheres whose spells they can cast (`magic::promotion_value`,
  `magic::spell_worth`); moved by `magic::caster_target`. The AI trains casters only through the
  caster step of production and `civs::unique_casters`; no AI builds a Mage Guild for its own sake
  (its value is 0; the Infernals get one free in every city). No unit builds a mana node (the
  owner's decision, 2026-11-29); research values a sphere's technology by the deposits of its
  spheres we own (`mana::tech_value`).

### Projects

`production::best_project` takes a project with `iAIWeight` > 0, within 40 turns, at
`weight x 100 / (turns + 5)`, only when no building is worth building; it skips six rituals left to
dedicated logic (Samhain, The Draw, Stir from Slumber, Bane Divine, Glory Everlasting, Purge the
Unfaithful). The Illians build The White Hand and Stir from Slumber in their most productive city
as soon as they can (`civs/illians.rs`).
