# Buildings and projects

Part of the entity inventory: what each entry does, how to play it, and how far the AI uses it. How to read the entries, the AI grades and the AI machinery they cite are in [docs/ENTITIES.md](../ENTITIES.md).

| Section | Entries | Directed | Valued | Partial | Incidental | Unused | Not an AI choice |
|---|---|---|---|---|---|---|---|
| [City buildings](#city-buildings) | 68 | 4 | 59 | 4 | 1 |  |  |
| [World wonders](#world-wonders) | 34 |  | 23 | 8 | 3 |  |  |
| [National wonders and limited buildings](#national-wonders-and-limited-buildings) | 34 | 6 | 6 | 1 |  |  | 21 |
| [Buildings no city can build (palaces, granted and spell-made)](#buildings-no-city-can-build-palaces-granted-and-spell-made) | 34 | 25 | 1 | 5 |  | 1 | 2 |
| [Projects and rituals](#projects-and-rituals) | 18 | 10 | 1 | 2 |  | 5 |  |

**Currency (2026-12-21, `06751890`).** The list of entries and every header (cost, technology) were
checked against `data/json/buildings.jsonc` and `projects.jsonc`; the effects, the unit figures
(stat sheets) and the AI paragraphs were read against the data and the code of that revision. The
grades and the table follow the entries. Counts of games quoted in the entries were measured on the
dates or in the sections they cite and were not repeated.

**Not here:** the Wonders of the barbarian strongholds and the buildings they unlock
(`data/json/cards/`; [docs/STRONGHOLD_WONDERS.md](../STRONGHOLD_WONDERS.md), docs/CARDS.md), and the
21 world rituals (spells.md).

**City defense** in these entries is a percent that makes the city's guards tougher (their HP,
defense and magic defense) and protects the city's units against missiles. It gives soldiers
fighting in formation nothing (docs/SIEGES.md, docs/ENGAGEMENTS.md).

## City buildings

### Adularia Chamber (`BUILDING_ADULARIA_CHAMBER`)
*Unique building, Luchuirp · 180 hammers · Necromancy and Shadow mana in the city · one of three golem workshops*

**What it does.** Nothing for the city itself: every unit with the Golem promotion finished in the
city gets the Hidden promotion (`ev_unit_built` in `crates/ffh-core/src/ffh/events.rs`): invisible
to other teams, +2 speed, lost as soon as the unit fights or casts. It never captures
(`never_capture`).

**Playing it well.** Worth it only in the one city that trains the Luchuirp's golems, and only
when a Shadow node feeds that city. Hidden golems walk up to a target unseen and open with an
extra 2 speed: a stack of Wood or Iron Golems can arrive next to a city before the defender
reacts, and a hidden Clockwork Golem lands its collateral first. It pairs with the Blasting
Workshop and the Pallens Engine in the same city. Elsewhere it is 180 hammers for nothing.

**AI: Valued.** Since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: Hidden for the golems trained there, at 15% of their hammers. Until then no field it has was read (value 0) and it was never built (docs/AI.md listed it among the unique content no AI used); how often it is built now is not measured.

### Adventurers' Guild (`BUILDING_ADVENTURERS_GUILD`)
*Unique building, Grigori · 120 hammers · Currency · +2 Adventurer points, +25% great people, +2 XP for land units*

**What it does.** +2 great people points toward an Adventurer (the Grigori's great person: a 20 ATK,
20 DEF hero that becomes a Hunter, Adept, Axeman, Archer, or Horseman for free), +25% great
people rate in the city, and +2 experience for every land unit trained there.

**Playing it well.** The Grigori can adopt no state religion; this is how they get their
heroes. Build it in the city that already makes great people (sages, merchants, the capital), where
the 25% compounds, and train the army there too for the 2 XP. Adventurers are worth upgrading along
the line the war needs early: heroes learn only by
fighting (docs/PORTING.md).

**AI: Valued.** The generic value reads all three effects (great people points at 40 a point,
the modifier by population, the land experience by the city's production), so it is built where
production and population are good. Each Adventurer takes a calling at once (`units::choose_calling`).

### Alchemy Lab (`BUILDING_ALCHEMY_LAB`)
*City building · 300 hammers · Sorcery · every civilization but the Ljosalfar, Hippus, Doviello, Clan of Embers, Svartalfar and Calabim*

**What it does.** +4 research and +10% research in the city, and one Sage specialist slot.

**Playing it well.** A late research building for the science cities that already have a
Library: the flat +4 is what makes it worth 300 hammers in a mid-sized city, the 10% only in a
big one. Sorcery is usually on the way for any arcane civilization, so it arrives in time for
the mid-game research push; skip it in small or production-only cities.

**AI: Valued.** All three effects are read (`production::generic_building_value`: 4 research at
9 a point, the 10% on the city's research rate, the slot from size 5), and as a research building
it counts as economy (`production::is_economy_building`), so it is built ahead of surplus army
when finances are strained. Research values Sorcery partly by it (`research::tech_value`).

### Aqueduct (`BUILDING_AQUEDUCT`)
*City building · 180 hammers · Sanitation · every civilization but the Infernal · Supplies can build it*

**What it does.** +2 health. Unlike in Civilization IV it needs no river or lake.

**Playing it well.** Build it when a city is about to hit its health cap: big food cities,
cities working flood plains, cities with Forges or Public Baths. Two health is two more working
citizens, so in a city with spare food it is one of the best mid-game buildings; in a small
healthy city it can wait.

**AI: Valued.** The +2 health is read by the citizens it lets the city support over the coming turns
(`valuation::health_points`), so it is built first where health binds. Supplies construct it when it
is the building with the most hammers they can put up (`units::supplies`).

### Archery Range (`BUILDING_ARCHERY_RANGE`)
*City building · 100 hammers · Archery · every civilization · +10% defense, opens the archer line*

**What it does.** +10% city defense and the right to train the archer line in the city: Archers (30
ATK, 30 DEF, 40 HP, speed 6, +25% city defense), Longbowmen, Crossbowmen and Marksmen, and
their civilization versions (Dwarven Slinger, Firebow, Flurry). Defender leaders build it at double
speed; Supplies can build it. The Slinger needs no building.

**Playing it well.** The back row of a squad: archers have as much attack as a Warrior and two
thirds of its HP, so they belong behind a melee front. One range in a city that trains the army is
enough. Do not build one in every city.

**AI: Valued.** Built by `production::enabler_building` where it opens a unit a third better than
the city's best, in at most half the cities and not where another city already shares the unit. An
Archer clears that bar over a Warrior: by `type_city_defense`, which counts its shooting from the back
row as research does, it is 83% better. Otherwise the generic value adds only its 10% defense (5
points, 30 under threat). Marksmen have min level 6 and come only by upgrade. docs/AI_LOG.md ("An
enabling building by strength squared per hammer") records why the rule is linear: weighted per
hammer, nobody built one.

### Arena (`BUILDING_ARENA`)
*Unique building, Balseraphs (replaces the Training Yard) · 100 hammers · Bronze Working*

**What it does.** The Balseraphs' Training Yard: it opens the same melee line (Swordsman,
Mimic, Phalanx, Immortal, Berserker) and adds the Arena Battle ability: a melee or recon unit, or
a slave, in the city fights in the arena; the city gets +1 happy for 3 turns
(`spell_arena_battle`, `crates/ffh-core/src/ffh/spells_a.rs`), and the unit has an even chance of
winning 1-6 experience and coming out at 25% damage (a slave becomes a Warrior) or of dying.
+1 happy with Nationhood.

**Playing it well.** Build it where the melee army is trained, as any Training Yard. The arena is
a cheap way to turn captured slaves into Warriors and to give spare units a gamble at experience,
and the happiness covers a city at its cap; do not send units you cannot afford to lose.

**AI: Partial.** Its own value is 0. It is built through `production::enabler_building` (a
Swordsman's 440 against cities is well over a third above a Warrior's 300), or before Writing as
`production::fallback`'s quickest building. Arena Battle has no `allow_ai` and is kept from the
generic casting, but `civs/balseraphs.rs::arena` stages games in each Arena city with an unhappy
citizen: a slave first, else a spare tier-1 unit (never Loki or another hero).

### Asylum (`BUILDING_ASYLUM`)
*Religious building, Octopus Overlords · 150 hammers · Mind Stapling, the Overlords in the city and as state religion*

**What it does.** +15% research, a Sage slot, +1 Great Prophet point, -25% war weariness, +1
unhappiness, and it opens the Lunatic (70 ATK, 40 DEF, collateral, Crazed). In `ev_unit_built`,
every living unit trained there that is not a world unit has an 11% chance to come out Crazed and
Enraged (+20% attack, -20% defense, +1 move, out of its owner's control until it fights,
unless it cannot attack).

**Playing it well.** An Overlords theocracy's research building and its Lunatic factory: Lunatics
are cheap (90 hammers) shock troops whose collateral softens stacks. Keep the Asylum out of the
city that trains the regular army, where one unit in nine goes berserk; the war weariness cut
makes it good in a long war.

**AI: Valued.** The research, the slot, the prophet point and the war weariness it ends
(`valuation::war_weariness_ended`) are read, and the unhappiness counts as a cost
(`production::generic_building_value`); the Crazed chance is not read. The
Lunatic can bring it through `production::enabler_building` (a third better per hammer than a
Champion). Nothing keeps the AI from training its army there.

### Basilica (`BUILDING_BASILICA`)
*Religious building, the Order · 200 hammers · Religious Law, the Order in the city and as state religion*

**What it does.** -40% maintenance in the city, +1 Great Commander point; +1 happy,
+3 production, and +3 gold with Social Order. It stacks with the Courthouse.

**Playing it well.** An Order state's second courthouse: worth it in the far, costly cities of a
wide empire, where 40% of the maintenance is several gold a turn, and not in the capital.

**AI: Valued.** The maintenance saving is read as gold (`valuation::gold_points`) and the commander
point at 40 (`production::generic_building_value`).

### Blasting Workshop (`BUILDING_BLASTING_WORKSHOP`)
*Unique building, Luchuirp · 120 hammers · Sorcery and Fire mana in the city · a golem workshop*

**What it does.** Every unit with the Golem promotion finished in the city gets Fire II
(`ev_unit_built`), which gives a golem an innate Fireball: cast once as each battle opens, at 15% of
the golem's attack as magic (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** The strongest of the three golem workshops: every golem trained there opens its
battles with a Fireball. Build it in the city that trains the golems, when a Fire node feeds it.
From 2026-11-05 to 2026-12-10 the promotion gave golems nothing, because battle spells were cast
only with SPELL actions, which golems lack.

**AI: Valued.** Since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: Fire II for the golems trained there, at 15% of their hammers (their innate Fireball, above). Until then its value was 0 and it was never built (docs/AI.md: unused); how often it is built now is not measured.

### Breeding Pit (`BUILDING_BREEDING_PIT`)
*Unique building, Calabim · 120 hammers · no tech · +2 food, 20% food kept, +1 unhealthiness*

**What it does.** +2 food, keeps 20% of the food box after growth, -1 health.

**Playing it well.** The Calabim's growth building, available from turn one: their vampires Feast
on population and their Governor's Manors turn unhappiness into hammers, so fast-growing
cities are the point. Build it early in food-poor cities and in the cities the vampires will
feed in; watch health.

**AI: Valued.** The food, the food kept and the health cost are all read
(`production::generic_building_value`, by the citizens they feed), so it is built early. That the
Calabim use the population (Feast, `civs/calabim.rs`) is not part of its value.

### Carnival (`BUILDING_CARNIVAL`)
*City building · 120 hammers · Festivals · every civilization · +1 happy, +20% culture, a Bard slot*

**What it does.** +1 happy, +20% culture, a Bard slot; needed for the Balseraphs' Hall of
Mirrors and Harlequin and for the animal cages (Gorilla Cage, Wolf Pen, Lion Cage, Tiger Cage).
Creative leaders build it at double speed.

**Playing it well.** An early happiness building that also feeds culture, and so borders. For the
Balseraphs it is the gate to their whole Carnival line.

**AI: Valued.** Happiness, culture modifier and slot are read
(`production::generic_building_value`). For the Balseraphs the Harlequin can also bring it through
`production::enabler_building`.

### Cave of Ancestors (`BUILDING_CAVE_OF_ANCESTORS`)
*Unique building, Amurites · 120 hammers · Sorcery · arcane units start with experience*

**What it does.** Every arcane unit (Adept combat type) finished in the city gets 1 experience
for each type of mana the city has (`ev_unit_built`). The Amurite palace alone gives three.

**Playing it well.** The Amurites' caster academy: build it in the capital or the node city that
trains Adepts, before the caster wave. Three or four free experience brings every new Adept to level
2 at once (2 XP), and a fifth mana type (5 XP) to level 3.

**AI: Valued.** Since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: the
experience per mana for the adepts trained there, weighted twice. In
47 games it was still never built with the tech in hand, so an own building is now worth at least
its cost back in 30 turns to an AI player (`civs::own::building_floor`).

### Chancel of Guardians (`BUILDING_CHANCEL_OF_GUARDIANS`)
*Unique building, Elohim · 120 hammers · Priesthood · +25% defense*

**What it does.** +25% city defense, and each unit trained there has a 20% chance of the Defensive
promotion (double fortification bonus) (`ev_unit_built`).

**Playing it well.** The Elohim's walls and recruitment depot in one; their style is to hold
cities and let others break on them. Build it in border cities and train garrisons there, where
one defender in five gets the Defensive promotion for free.

**AI: Valued.** The 25% is read like Walls (12 points, 75 under threat in `production::generic_building_value`); since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: the promotion chance on the units trained there. An own building is worth at least its cost back in 30 turns to an AI player (`civs::own::building_floor`).

### Citadel of Light (`BUILDING_CITADEL_OF_LIGHT`)
*Unique building, Malakim · 240 hammers · Sorcery · +5% defense and a self-firing fire attack*

**What it does.** +5% defense. Every turn (`ev_citadel_of_light`) it burns the plot within 2 tiles
holding the strongest visible stack of units at war with its owner (plots with neutral units are
skipped): every unit there takes 20 fire damage, never past 40% damage, and a forest or jungle there
catches fire about one time in five, which destroys its improvement (a permanent one keeps it from
burning).

**Playing it well.** A free, endless fire attack on whatever besieges the city: it softens a
siege stack every turn and keeps raiders off the improvements. Build it in frontier cities facing
a likely enemy; it does nothing in the interior.

**AI: Valued.** The 5% defense is read (2 points, 15 under threat); since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: the burning is worth 600 while the city is threatened, half (at war) or a quarter (at peace) in a city near a rival civilization, less elsewhere. docs/AI_LOG.md ("Malakim Citadel of Light") records an earlier try in frontier cities that changed nothing because the Malakim AI never researched Sorcery then. An own building is worth at least its cost back in 30 turns to an AI player (`civs::own::building_floor`).

### Command Post (`BUILDING_COMMAND_POST`)
*City building · 180 hammers · Military Strategy and an Organized leader · +20% military production, +2 XP for land units*

**What it does.** +20% production of military units, +2 experience for land units trained in
the city, +1 Great Commander point. Only Organized leaders can build it; a Great Commander can
also build it.

**Playing it well.** The Organized leader's barracks: one or two in the high-production cities
that train the army, stacked with a Training Yard line. Two experience points and a fifth more
units per hammer is a strong military city; anywhere else it is wasted.

**AI: Valued.** All three effects are read: experience and military production by the city's
production (`production::generic_building_value`), so it goes to the productive cities first. The
AI's Great Commanders do not construct it (`units::great_person_build` constructs only shrines).

### Courthouse (`BUILDING_COURTHOUSE`)
*City building · 120 hammers · Code of Laws · every civilization but the Calabim (Governor's Manor) · -40% maintenance*

**What it does.** -40% maintenance in the city; +1 happy, +3 production, and +3 gold with Social Order. Organized
leaders build it at double speed.

**Playing it well.** The answer to FfH's high city maintenance: build it first in distant and
large cities, where 40% is several gold a turn, and early in a wide empire. In a capital or a
small nearby city it can wait.

**AI: Valued.** The maintenance saved is read as gold (`valuation::gold_points`) in
`production::generic_building_value`, and it counts in a strained empire's escape research
(`finance::escape_tech`: a tech whose building would cut the empire's maintenance, counted at half,
by 3 gold or more), which makes Code of Laws the way out of a deficit.

### Demons' Altar (`BUILDING_DEMONS_ALTAR`)
*Religious building, Ashen Veil · 150 hammers · Infernal Pact, a Temple of the Veil, the Veil in the city and as state religion*

**What it does.** +1 unhappiness; units trained there get the Scourge promotion (+40% against
disciples); demons trained there get +2 experience (`ev_unit_built`); and any living unit of level
2 or more in the city can be sacrificed for 10 + level squared research toward the current tech
(`spell_sacrifice_altar`).

**Playing it well.** A Veil empire's military altar: build it in the city that trains the army
for a war against a religious enemy (Scourge is +40% against every religion's disciple units), and
use the sacrifice for veterans too damaged or obsolete to keep. Its unhappiness makes it a poor pick
anywhere else.

**AI: Partial.** The generic value reads its -1 happiness and Scourge (`production::free_promotion_points`: 3 a hammer up to 15, for the share of the units that may have it); since 2026-10-27 `code_effects.rs` values the effect the rules give it in code (+2 experience for demons trained there), which outweighs it only in a city that trains demons. A unit the AI disbands in its city is sacrificed on it (`unflagged::sacrifice`).

### Desert Shrine (`BUILDING_DESERT_SHRINE`)
*Unique building, Malakim (replaces the Pagan Temple) · 100 hammers · Mysticism*

**What it does.** The Pagan Temple (+10% culture, a Priest slot, +1 happy with Incense) plus +2
experience for every disciple trained in the city. Spiritual leaders build it at double speed.

**Playing it well.** As a Pagan Temple, plus the city to train the Malakim's religious units in:
their disciples (and the religion's temple units) start two points closer to level 2.

**AI: Valued.** Culture, slot, incense and the disciple experience are all read
(`production::generic_building_value` counts the 2 XP by the city's production and the share of its
units that are disciples: nothing while its owner has none).

### Dungeon (`BUILDING_DUNGEON`)
*City building · 160 hammers · Masonry · -25% war weariness*

**What it does.** -25% war weariness in the city.

**Playing it well.** Rarely worth it: build one in a big city that suffers war weariness in a long
war.

**AI: Valued.** Worth the citizens its 25% makes content (`valuation::war_weariness_ended`, through
`happiness_points`): nothing at peace or in a city with happiness to spare. Before Writing a city with
nothing else to do can build it as `production::fallback`'s quickest building.

### Dwarven Smithy (`BUILDING_DWARVEN_SMITHY`)
*Unique building, Khazad (replaces the Forge) · 250 hammers · Smelting · +20% hammers, +10% more with each metal*

**What it does.** +20% hammers, +10% more with each of Copper, Iron and Mithril connected (up to
+50%), an Engineer slot, -1 health, and units in the city lose the Rusted promotion. Industrious
leaders build it at double speed.

**Playing it well.** The Khazad's production core: with all three metals it is a +50% Forge.
Build it in every city with real production; the metals are reasons to fight for copper and
iron beyond the weapons.

**AI: Valued.** The 20%, the slot, the health cost and the 10% for each metal the city has are read; the
rust removal is not.
It does not open the Iron Golem (the Luchuirp's), whatever its class says. An own building is worth
at least its cost back in 30 turns to an AI player (`civs::own::building_floor`).

### Elder Council (`BUILDING_ELDER_COUNCIL`)
*City building · 60 hammers · Ancient Chants · every civilization but the Calabim · +2 research, a Sage slot*

**What it does.** +2 research and a Sage slot; needed to train the Mystic (`UNIT_APPRENTICE`,
2026-12-01). Philosophical leaders build it at double speed. Every Infernal city gets one for free.

**Playing it well.** The cheapest research there is: 60 hammers for 2 beakers pays back fast in
any city, and the Sage slot is an early source of Great Sages. Build it early in the capital and
second cities.

**AI: Valued.** The flat research and the slot are read, and as a research building it is economy
(`production::is_economy_building`), so it is built early and ahead of surplus army when finances
are strained. `production::enabler_building` also builds it for the Mystic where that unit is a
third better than the city's best.

### Forge (`BUILDING_FORGE`)
*City building · 250 hammers · Smelting · every civilization but the Khazad (Dwarven Smithy) · +25% hammers*

**What it does.** +25% hammers, an Engineer slot, +1 happy from Gold, -1 health, and units in the
city lose the Rusted promotion; the Luchuirp need it to build Iron Golems. Industrious leaders
build it at double speed; Supplies can build it. Every Infernal city gets one for free.

**Playing it well.** The production multiplier: build it in cities with 10+ base hammers, and
before the wonders and the expensive units. Mind the health; an Aqueduct or Herbalist may have to
follow.

**AI: Valued.** The 25% on the city's production, the slot, the gold happiness and the health cost
are read (`production::generic_building_value`). For the Luchuirp the Iron Golem (100 ATK against a
Wood Golem's 60) also brings it through `production::enabler_building` where Iron or Mithril is
connected.

### Gambling House (`BUILDING_GAMBLING_HOUSE`)
*City building · 200 hammers · Mathematics · +3 gold, +1 happy per 10% gold rate*

**What it does.** +3 gold, +1 happy for every 10% of the gold rate, +10% maintenance.
It costs a quarter under the Gambling Ring resolution, and a Sheaim Planar Gate in the city can
call Revelers.

**Playing it well.** A happiness building for an empire that runs a high gold rate: at 50% gold it
is +5 happy, more than any temple. An empire on full research gets little from it; the
maintenance makes it a bad pick in small far cities.

**AI: Valued.** The +3 gold is read, the extra maintenance as a cost, and the happiness at the gold
rate of the moment (`city_building_happiness`), which the finance logic sets for its own reasons. An Undercouncil member gives the Gambling Ring a small value of its
own (`council::value`).

### Governor's Manor (`BUILDING_GOVERNORS_MANOR`)
*Unique building, Calabim (replaces the Courthouse) · 180 hammers · Code of Laws · -20% maintenance, hammers from unhappiness*

**What it does.** -20% maintenance, -25% war weariness, +1 hammer for each
unhappiness in the city, even if happiness offsets it (this does not stack with the Pillar of
Chains, and gives nothing while the city runs a process), +1 unhappiness; +1 happy, +3 production, and +3 gold with Social Order; needed to train Vampires. Organized leaders
build it at double speed.

**Playing it well.** Every citizen makes at least 1 unhappiness, so the Manor gives about a hammer a
citizen whether the city is over its happiness cap or not. Build it in the largest cities first,
and where Vampires are trained.

**AI: Valued.** The generic value reads the maintenance saving, the hammers from the city's
unhappiness (its own point included) and the extra unhappiness as a cost, and the war
weariness it ends. It counts in the escape research (`finance::escape_tech`). The Calabim prioritize
the first Manor in the eligible city that can finish it soonest. This applies under governors
as well as direct rule. Later Manors compete on their ordinary merits.

### Granary (`BUILDING_GRANARY`)
*City building · 75 hammers · Agriculture · every civilization but the Infernal · 20% food kept*

**What it does.** Keeps 20% of the food box after growth, +1 health from Corn, Rice and Wheat.
Expansive leaders build it at double speed.

**Playing it well.** Good in fast-growing food cities and with the grain resources; FfH's growth
is slow enough that 20% is a real saving. In small, food-poor cities a Smokehouse or nothing.

**AI: Valued.** Food kept is read by the city's food rate and the grain health where the city has
the resource (`production::generic_building_value`).

### Grigori Tavern (`BUILDING_TAVERN_GRIGORI`)
*Unique building, Grigori (replaces the Tavern) · 250 hammers · Mercantilism · +1 route from the city, +1 Adventurer point*

**What it does.** The Tavern with an Adventurer point instead of a Bard point: the city can be the origin of 1 more
route (docs/TRADE.md), +25% pay of the routes from it, +10% maintenance, +1 Adventurer point, +1 happy with
Consumption.

**Playing it well.** As the Tavern, in the core commerce cities; for the Grigori it also feeds
their Adventurers, so pair it with the Adventurers' Guild.

**AI: Valued.** The route keys (`caravans::building_value`, docs/TRADE.md: one more route at what one of our routes pays now where we have more routes free than cities to start them, and the pay percent of the routes from the city), the great people point (40) and the maintenance cost are read.

### Grove (`BUILDING_GROVE`)
*City building · 300 hammers · Feral Bond · opens Druids and Beastmasters*

**What it does.** Needed to train Druids (Commune with Nature, Neutral alignment; for the
dwarves, Dwarven Druids, with Feral Bond and Priesthood) and Beastmasters (Animal Mastery; the Khazad's Myconid); +2 happy with Guardian
of Nature. A Sheaim Planar Gate in the city can call a Manticore.

**Playing it well.** Build one, in the city that will train the tier-4 nature units, once the techs
for them are near: by itself it does nothing.

**AI: Valued.** Its value is 0 (but for Guardian of Nature's happiness); it comes through
`production::enabler_building` when the city can train a Druid (1000 by the Attack role's power, against a Champion's 600) or a Beastmaster (1750) and the building takes 20
turns or less, and research counts those units once the Grove's tech is in
(`research::unit_available`). Before that rule, no Grove was built in 380 forced games (docs/AI.md,
"Unique units").

### Hall of Mirrors (`BUILDING_HALL_OF_MIRRORS`)
*Unique building, Balseraphs · 180 hammers · Alteration, a Carnival in the city · +1 happy, illusions*

**What it does.** +1 happy. Every turn (`ev_hall_of_mirrors`) a copy of an enemy unit standing
next to the city (the last visible one found; never an item) appears in the
city as an Illusion for 3 turns, without its items, whatever faith or civic its type needs.

**Playing it well.** A defensive building for the frontier: each turn a besieger walks up, the
city gets a free copy of it to strike back with, which costs nothing when it dies. The stronger the
enemy's units, the better the copy.

**AI: Valued.** The +1 happy is read (`production::generic_building_value`), and since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: the illusions are worth 450 while the city is threatened, less near a rival or at war, a tenth elsewhere at peace. The copies play by their unit type's default AI (`units::role_of`) for the turns they last.

### Harbor (`BUILDING_HARBOR`)
*City building · 120 hammers · Fishing, a coastal city · every civilization but the Lanun (Sea Haven) · +50% route pay*

**What it does.** +50% pay of the routes from the city (docs/TRADE.md) and +1 health from Clam, Crab and Fish. Expansive leaders
build it at double speed. (It gives no food on water tiles; the Lighthouse does.)

**Playing it well.** A trade building for coastal cities that are the origin of a good route (long,
foreign, big partners), and a health building where seafood is worked.

**AI: Valued.** The seafood health is read where the city has those resources, and since the
routes (2026-11-21) the route pay percent is too (`caravans::building_value`, docs/TRADE.md: the pay percent of the routes from the city): its main effect, worth what the
routes from the city pay (one route's pay when it has none). Before, the old trade route yield was
not read; valuing it was tried and not kept (docs/AI.md, "Value the building effects
`building_value` ignores").

### Herbalist (`BUILDING_HERBALIST`)
*City building · 55 hammers · no tech · every civilization but the Infernal · +1 health, faster healing*

**What it does.** +1 health, +1 health from Reagents, units in the city heal 10% more a turn;
needed to train the Mender (`UNIT_NOVICE`) and the Lightbringer (2026-12-01).

**Playing it well.** One of the buildings open on turn 0, for a start that wants the Mender in its
squads; later a cheap health building, and a hospital for the city where wounded stacks return.

**AI: Valued.** Health and healing are both read (`production::generic_building_value`), and
`production::enabler_building` builds it for the Mender or Lightbringer where one is a third better
than the city's best.

### Hunting Lodge (`BUILDING_HUNTING_LODGE`)
*City building · 100 hammers · Hunting · opens the recon line*

**What it does.** Needed to train Hunters, Rangers, Assassins and Hawks (and their civilization
versions: Divided Soul, Hellhound, Lizardman, Chanter, Devout, Ghost, Taskmaster); +1 health from
Deer, +1 happy from Fur. Supplies can build it.

**Playing it well.** One lodge for the recon line: Hunters clear animals early and gain levels
toward strong Rangers, and Assassins pick off adepts and disciples. Build it in a city with
deer or fur, or in the city that trains the recon units.

**AI: Valued.** The resource health and happiness are read where the city has them; otherwise it
comes through `production::enabler_building` for a Hunter, Ranger or Assassin a third better than the
city's best by the Attack role's power, which counts the moves (500 against a Warrior's 300; 875 and
962 against a Champion's 600). The Hawk passes no production role and is never trained.

### Infirmary (`BUILDING_INFIRMARY`)
*City building · 300 hammers · Medicine · every civilization but the Infernal · +3 health, faster healing*

**What it does.** +3 health and units in the city heal 25% more a turn; the Grigori need it to
train their Medics.

**Playing it well.** The late health building for the big cities, and the field hospital of the
city behind the front, where damaged stacks come back. For the Grigori it is the Medic depot:
one Infirmary in a production city is enough.

**AI: Valued.** Health (by the citizens it supports) and healing are read
(`production::generic_building_value`). The Grigori also build one on purpose: at war with 4+
attackers, if no city has one, the most productive builds it to train Medics, under a governor
(first outside the four cities that place empire orders) or by hand (`civs/grigori.rs`, `infirmary`).

### Inn (`BUILDING_INN`)
*City building · 250 hammers · Trade · +1 route from the city, faster healing*

**What it does.** The city can be the origin of 1 more route (docs/TRADE.md), +25% pay of the
routes from it, units heal 25% more a turn, +1 happy from Wine.

**Playing it well.** A commerce building for well-connected cities (coastal, on a road net with
foreign partners), and a healing stop on the way to the front; a wine city gets a face as well.

**AI: Valued.** The route keys (`caravans::building_value`, docs/TRADE.md: one more route at what one of our routes pays now where we have more routes free than cities to start them, and the pay percent of the routes from the city), the healing and the wine happiness are read
(`production::generic_building_value`).

### Jeweler (`BUILDING_JEWELER`)
*Unique building, Kuriotates · 120 hammers · Smelting · a free Jewelry resource*

**What it does.** Provides one Jewelry (a luxury: +1 happy in every connected city), +1 happy and
+10% commerce in the city with each of Gems, Gold and Pearls.

**Playing it well.** Build one, early, in any Kuriotates city: the Jewelry is a face in every city
of the empire, which matters for a civilization of few, very large cities; the commerce bonus
makes the gem or gold city the place for it.

**AI: Valued.** The happiness and commerce from its resources are read, where the city has them, not
the free Jewelry, its main effect (valuing it was tried and not kept: docs/AI.md, "Value the
building effects `building_value` ignores"); but an own building is worth at
least its cost back in 30 turns to an AI player (`civs::own::building_floor`).

### Library (`BUILDING_LIBRARY`)
*City building · 120 hammers · Writing · every civilization but the Doviello and the Clan of Embers*

**What it does.** +25% research in the city and one Sage specialist slot, +1 happy with Scholarship;
it is needed for the Great Library and the National Epic, and Philosophical leaders build it at
double speed. Supplies can build it.

**Playing it well.** Build it first where the commerce is: capital, cottage and river cities,
cities working Sages. In a 2-commerce city it is a waste of 120 hammers for a long time. Pair it
with a high research slider and with the Great Library or National Epic in the best science
city.

**AI: Valued.** The generic value reads both effects (`production::generic_building_value`: the
25% on the city's research rate at 9 a point, the specialist slot from size 5), so it is built
where research is high, ahead of the army when finances are strained (`is_economy_building`);
research values Writing by it (`research::tech_value`). That it opens the two wonders is not
valued.

### Lighthouse (`BUILDING_LIGHTHOUSE`)
*City building · 160 hammers · Sailing, a coastal city · +1 food on water tiles, +1 route from the city*

**What it does.** +1 food on every water tile the city works, and the city can be the origin of 1
more route (docs/TRADE.md); needed for the
Great Lighthouse. Organized leaders build it at double speed.

**Playing it well.** The growth building of a coastal city: with it a coast tile (1 food, 2 commerce)
feeds its own worker, so a city with many water tiles can grow on them and work coast for
commerce. Build it early in such cities.

**AI: Valued.** The water food on the tiles the city can work and the route key are both read
(`valuation::building_food`, `caravans::building_value`). Valuing the food was first tried and not
kept (docs/AI.md, "Value the building effects `building_value` ignores"); it came back with the
citizen-based food value.

### Mage Guild (`BUILDING_MAGE_GUILD`)
*City building · 120 hammers · Knowledge of the Ether · every civilization but the Doviello and the Clan of Embers · opens the Adept*

**What it does.** Needed to train Adepts (and the Infernal Imps) and for the Catacomb Libralus.
Arcane leaders build it at double speed. Every Infernal city has one for free; a Sheaim Planar
Gate in the city can call a Mobius Witch.

**Playing it well.** The door to the whole caster line (Adept, Mage, Archmage and the civilizations'
versions). One or two, in the cities with the most production (a Cave of Ancestors, a node city),
are enough for most empires; arcane civilizations want them early. A spell caster in a squad's back
row is worth the slot (docs/PROMOTIONS.md).

**AI: Directed.** Its own value is 0; the caster steps build it on purpose. An empire of three or
more cities with mana worth casting builds one in a productive city when no city can train its
casters (`casters::production`, `casters::caster_building`); a governor too builds it only while the
AI wants a caster (`casters::wants_guild`). The Amurites and the Svartalfar
(`civs::unique_casters`) and the Arcane and Summoner leaders (`traits::production`) do so earlier,
in their most productive city, on the way to a corps of (cities + 2) / 2 or more. The Doviello and
the Clan train Shamans, which need no guild, and the Infernal get one in every city. Until the
caster corps was built, no AI built a Mage Guild (docs/AI.md).

### Market (`BUILDING_MARKET`)
*City building · 60 hammers · Festivals · every civilization · +3 gold, a Merchant slot*

**What it does.** +3 gold, -1 research, a Merchant slot, +1 happy with Consumption and
with Mercantilism. Financial leaders build it at double speed.

**Playing it well.** Cheap gold for any city, the earliest fix for a strained treasury; the
research loss is small. With Consumption or Mercantilism it is also a happiness building.

**AI: Valued.** The gold, the research loss and the slot are read (`production::generic_building_value`);
as a gold building it is economy (`is_economy_building`) and comes ahead of surplus army when
finances are strained. The happiness of the civic in force is read.

### Money Changer (`BUILDING_MONEYCHANGER`)
*City building · 250 hammers · Currency · every civilization · +25% gold*

**What it does.** +25% gold and a Merchant slot. Financial leaders build it at double speed.

**Playing it well.** A gold multiplier for the cities with real gold (shrine cities, markets,
merchants), or for an empire running a high gold rate; in a city with 4 gold it is a long payback.

**AI: Valued.** The 25% on the city's gold rate and the slot are read, and it is an economy
building (`is_economy_building`).

### Monument (`BUILDING_MONUMENT`)
*City building · 50 hammers · no tech · every civilization · +2 culture*

**What it does.** +2 culture (never obsolete). Creative leaders build it at double speed.

**Playing it well.** The border pop for a new city: the first ring of land comes sooner, and a
contested border city holds its tiles. It is open from turn 0, so a capital that wants its second
ring early can start with it. Build it first in new cities that need the land, skip it where a
temple comes soon. The Standing Stones give one to every city.

**AI: Valued.** The 2 culture is read twice (`production::generic_building_value`): at 4 a point,
and by the land the city's next border growth would bring (`valuation::border_points`).

### Obsidian Gate (`BUILDING_OBSIDIAN_GATE`)
*City building · 300 hammers · Pass Through the Ether · airlift and +1 route from the city*

**What it does.** The city can airlift one land unit a turn to any city of its team (Gate Travel), and the
city can be the origin of 1 more route (docs/TRADE.md). Every Infernal city has one for free; it is lost when an Infernal city is taken. A
Sheaim Planar Gate in the city can call a Minotaur.

**Playing it well.** A late network for moving defenders between fronts: two or three gates in
the border cities and the military core let one army answer two wars. The route alone is
not worth 300 hammers.

**AI: Partial.** Only the route key is read (`caravans::building_value`). The AI never airlifts.

### Pagan Temple (`BUILDING_PAGAN_TEMPLE`)
*City building · 100 hammers · Mysticism · every civilization but the Malakim, Grigori and Illians · +10% culture, a Priest slot*

**What it does.** +10% culture, a Priest slot, +1 happy from Incense. Spiritual leaders build it at
double speed. (The Malakim have the Desert Shrine, the Illians the Temple of the Hand; the agnostic
Grigori have neither.)

**Playing it well.** An early culture and Great Prophet building with no religion needed: a Priest
in the capital speeds the first prophet for a shrine. With incense it is also a face.

**AI: Valued.** Culture, slot and incense happiness are read (`production::generic_building_value`).

### Palisade (`BUILDING_PALISADE`)
*City building · 40 hammers · no tech · +10% defense, +15% military production, Palisade Guards*

**What it does.** +10% city defense and +15% production of military units. The city's guards become
Palisade Guards (rank 2, the Warrior's sheet, over the Town Guard; docs/SIEGES.md). Defender leaders
build it at double speed; Supplies can build it. A tier I barbarian stronghold starts with one.

**Playing it well.** One of the buildings open on turn 0: the start that wants soldiers takes it for
the 15%, which keeps paying in the city that trains the army. In a border city it is the first
defense against barbarians or an early rush, for 40 hammers; Walls replace that role later. In the
capital its guards change nothing, since the Palace Guard outranks them.

**AI: Directed.** The 10% (5 points, 30 under threat) and the military production (by the city's
hammers) are read. The fortification demand (`fortify.rs`, `oracle::lost_with_building`) builds it
first in a city whose forecast against the hostile stacks in sight improves enough with its guards.

### Pallens Engine (`BUILDING_PALLENS_ENGINE`)
*Unique building, Luchuirp · 180 hammers · Divination and Sun mana in the city · a golem workshop*

**What it does.** Every unit with the Golem promotion finished in the city gets Perfect Sight
(`ev_unit_built`): it sees invisible units (and fights illusions at +50%).

**Playing it well.** A counter-pick against invisible enemies (Svartalfar, Sidar, hidden units and
illusions): a few golems with Perfect Sight in each stack stop ambushes. Build it only if those
enemies are in the game and a Sun node feeds the golem city.

**AI: Valued.** Since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: its promotion for the golems trained there, at 15% of their hammers. Until then its value was 0 and it was never built (docs/AI.md: unused); how often it is built now is not measured.

### Planar Gate (`BUILDING_PLANAR_GATE`)
*Unique building, Sheaim · 150 hammers · Knowledge of the Ether · calls planar creatures*

**What it does.** The gate gains charge every turn and calls the creature its owner set it to each
time the charge is full (`ffh/planar_gate.rs`; no roll anywhere). The Chaos Marauder needs no other
building; the rest need theirs in the same city.

| Creature | Building | Charge | Its job |
|---|---|---|---|
| Chaos Marauder | none | 90 | cheap line soldier |
| Revelers | Gambling House | 180 | scout that sees invisible units, shooter |
| Mobius Witch | Mage Guild | 180 | caster: level 4, both spheres picked by the player |
| Succubus | Public Baths | 180 | opens each battle with Daze |
| Tar Demon | Temple of the Veil | 180 | blocker, splits when killed |
| Manticore | Grove | 360 | flying attacker, 3 moves |
| Minotaur | Obsidian Gate | 360 | defender |

| Armageddon counter | Charge per turn | Creatures per gate |
|---|---|---|
| 0 | 10 | 2 |
| 50 | 15 | 2 |
| 75 | 20 | 3 |
| 100 | 25 | 3 |
| Each seal the owner broke | 5 more | 1 more |
| Armageddon has begun | twice as much (50 at 100) | 2 more (5 at 100) |

A seal counts for whoever broke it with a unit of its own (`Game::player_seals_broken`; since
2027-01-01), the last one included, and for good. One that broke by itself or that another civilization
broke counts for nobody's gates but the breaker's. Armageddon doubles the seals' charge too.

The limit is on gate creatures of all kinds together, over all the owner's gates. At the limit a gate
fills and holds its charge, so a loss is replaced on the next turn. A change of creature keeps the
charge. The charge costs the city no production, and the creatures cost no upkeep and no supply
(docs/MUSTER.md, section 4).

**Wild gates** (`ffh/wild_gate.rs`) are Sheaim gates outside their cities. One opens at the site of each
seal a Sheaim unit breaks, and one in the city Worldbreak names. A wild gate charges at the rate above
and calls a Chaos Marauder (90 charge), or 5 Minotaurs at once when Armageddon has begun (360 for the
five). It supports 2 creatures of its own (7 during Armageddon), which take no room of the city gates'.
It calls once a turn at most, onto its tile or beside it, only where its owner may enter and when it has
room for all it calls; until then it stores the charge of 2 calls (one
during Armageddon, when it calls again once 2 or fewer are left). A gate at a seal's site
closes when a combat unit of another civilization ends the turn on it with none of the Sheaim's; one in
a city when the city is destroyed or loses the Ashen Veil. Everyone who has seen the tile sees the gate.

**Playing it well.** Under the limit the cheap creatures come fastest; at it only quality counts, so
unlock the dear ones and let the Marauders die first. The Armageddon counter raises both numbers,
and so does every seal you break yourself: take the sites early, before the counter does its part.

**AI: Valued.** `code_effects.rs` values a gate by the best creature its city can call
(`summons_value`) and a building by what its creature adds; a Sheaim AI sets every gate each turn
(`gate_creature`): hammers called within 25 turns under the limit, less for a kind it already has.
How often it builds the gate at 150 hammers is not measured.

### Public Baths (`BUILDING_PUBLIC_BATHS`)
*City building · 150 hammers · Sanitation · every civilization but the Infernal · +3 happy, +1 unhealthiness*

**What it does.** +3 happy, -1 health. A Sheaim Planar Gate in the city can call a
Succubus.

**Playing it well.** The big happiness building of the classical age: three faces for 150 hammers
in a city at its cap, if the city has the health to spare (build the Aqueduct first or with it).

**AI: Valued.** Happiness and the health cost are read by the citizens they add or take away
(`valuation::happiness_points`, `valuation::health_points`), and research values Sanitation by its
happiness when cities are capped (`research::tech_value`).

### Reliquary (`BUILDING_RELIQUARY`)
*Unique building, Elohim · 100 hammers · Way of the Wise · +2 culture, a Great Prophet point, Spirit Guide*

**What it does.** +2 culture, +1 Great Prophet point, -1 health, and units trained there get the
Spirit Guide promotion: when such a unit dies it passes part of its experience to another unit.

**Playing it well.** Train the Elohim's army in the Reliquary city: veterans that die leave their
experience behind, which keeps a defensive army strong through a long war. The culture and
prophet point make it cheap to justify.

**AI: Valued.** Culture, the prophet point, the health cost and Spirit Guide
(`production::free_promotion_points`: a flat 6 a hammer up to 15, for the share of the units that may
have it) are read; an own building is worth at least its cost back in 30 turns to an AI player
(`civs::own::building_floor`).

### Sculptor's Studio (`BUILDING_SCULPTORS_STUDIO`)
*Unique building, Luchuirp (replaces the Training Yard) · 90 hammers · Construction · opens the golems*

**What it does.** +1 culture; needed to train Wood Golems (60 ATK, 60 DEF, 90 HP) and Gargoyles,
and, as the Luchuirp's Training Yard, Clockwork, Bone and Nullstone Golems; +1 happy with
Nationhood.

**Playing it well.** The Luchuirp's military building: Wood Golems at 90 hammers outclass early
axemen, but golems heal slowly (Golem: -10% healing in friendly land) and, with no combat type, have
no career: they never grow with experience, so a squad wants Dwarven Slingers behind them. Build
Studios in the cities that train the army, not in every city.

**AI: Valued.** The +1 culture alone gives it a small value, and `production::enabler_building`
builds it where it opens a better unit (a Wood Golem doubles a Warrior). Measured: Wood Golems appear in 95%
of Luchuirp games instead of 45% since the enabling buildings count `prereq_building` (docs/AI.md,
"Unique units"). Older experiments (`civs/luchuirp.rs`, docs/AI_LOG.md) found that golems held
cities worse than slingers, which the per-hammer rule now corrects.

### Sea Haven (`BUILDING_HARBOR_LANUN`)
*Unique building, Lanun (replaces the Harbor) · 90 hammers · Fishing, a coastal city · cheaper and better than the Harbor*

**What it does.** The Harbor (+50% route pay, +1 health from Clam, Crab, Fish) plus -10% maintenance
and +25% production of water units; needed for the Lanun's Boarding Party (50 ATK, 50 DEF, Boarding:
their Champion). Expansive leaders build it at double speed.

**Playing it well.** Every Lanun coastal city wants one: cheap, it fits their sea trade and their
navy, and it is where Boarding Parties and ships are built.

**AI: Valued.** The maintenance saving and the seafood health are read, so it has a small value
everywhere, and so are the route pay percent (`caravans::building_value`) and the naval production, by
the share of our units that are ships. The Boarding Party can bring it through `production::enabler_building` while the city's best
attacker is a Warrior (50 ATK against 30).

### Shipyard (`BUILDING_SHIPYARD`)
*City building · 200 hammers · Iron Working, a coastal city · +4 XP and +25% production for ships*

**What it does.** New water units get +4 experience and are built 25% faster; needed for the Queen
of the Line (strength 9, cargo 6). Aggressive leaders build it at double speed.

**Playing it well.** One Shipyard in the main port of a naval power: veteran ships win the sea
fights and the Queen of the Line is the best transport-warship. A land empire does not need one.

**AI: Valued.** `production::generic_building_value` weighs the experience and the production as it
does a land army's, times the share of our units that are ships (`code_effects::naval_share`): 0
without a fleet. `production::enabler_building` looks only at land units, so the Queen of the Line does
not bring it. Until 2026-12-23 it was worth 0 and never built.

### Siege Workshop (`BUILDING_SIEGE_WORKSHOP`)
*City building · 120 hammers · Construction · every civilization but the Ljosalfar and Svartalfar · opens siege engines and chariots*

**What it does.** Needed to train Catapults, Trebuchets (Khazad), Cannons and Dwarven Cannons,
Chariots, the Lanun War Tortoise and the Doviello War Machine. Aggressive leaders build it at
double speed. Nothing else.

**Playing it well.** One or two workshops in production cities, before the first war against a
walled neighbour: a bombard wounds the city's guards and soldiers before the assault
(docs/SIEGES.md), which is what lets a melee squad take a city. Chariots are a fast early strike
force where horses are available.

**AI: Directed.** `campaign::siege_building` builds it in the most productive city when the siege
operation wants engines and no city of ours can train one (and none is building it); it can also
come through `production::enabler_building` for a Chariot or War Tortoise a third better than the
city's best. Its own value is 0. Since the enabling buildings count `prereq_building`, every
civilization fields catapults and the Khazad Trebuchets appear in 80% of their games (docs/AI.md,
"Unique units"); before, no Siege Workshop was built in 380 forced games. The War Machine is trained
as a hero once a workshop stands, but nothing builds one for it.

### Smokehouse (`BUILDING_SMOKEHOUSE`)
*City building · 120 hammers · Animal Husbandry · every civilization but the Infernal · 20% food kept*

**What it does.** Keeps 20% of the food box after growth (like the Granary, and it stacks), +1
health from Cow, Pig, Sheep and Toads.

**Playing it well.** The livestock city's granary; worth it with two of those resources or in a
city that grows fast, otherwise later than everything else.

**AI: Valued.** Food kept by the city's food rate and the resource health are read
(`production::generic_building_value`).

### Smugglers' Port (`BUILDING_SMUGGLERS_PORT`)
*City building · 120 hammers · a coastal city and the Smuggling Ring resolution · +25% gold, +1 route from the city*

**What it does.** +25% gold, a Merchant slot, 1 more route from the city. The rules allow it only
while the player is under the Smuggling Ring (an Undercouncil resolution, `py_cannot_construct`).

**Playing it well.** A strong gold building for a coastal Undercouncil member: propose the Smuggling
Ring when you have many ports.

**AI: Incidental.** The generic value reads it (gold %, slot, route), but it can be built only under
the Smuggling Ring. AI members of the Undercouncil vote on resolutions and propose them since
`e7e43789` (`council.rs`, which gives this one a small value of its own beside its trade route); how
often it passes is not measured.

### Stable (`BUILDING_STABLE`)
*City building · 100 hammers · Horseback Riding · every civilization but the Kuriotates and the Clan of Embers · opens the mounted line*

**What it does.** Needed to train Horsemen, Horse Archers, Knights and Gryphon Riders, and their civilization
versions (Boar Rider, Camel Archer, Fyrdwell, Nyxkin, Hornguard, Bison Rider, Death Knight).
Supplies can build it. Nothing else.

**Playing it well.** One or two in cities with horses connected, for the fast units that pick off
siege, raid and catch withdrawing enemies; Horse Archers and Knights are the mid-game strike force.

**AI: Valued.** Value 0; it comes through `production::enabler_building` where it opens an attacker
a third better than the city's best by the Attack role's power, which counts moves, speed and
withdrawal (a Horseman's 816 against an Axeman's 400, a Horse Archer's 1225 against a Champion's 600) and the city has the horse the unit needs, in at most half
the cities; research counts the Hornguard and Bison Rider once the Stable's tech is in
(`research::unit_available`). Before Writing it can also be `production::fallback`'s quickest
building.

### Tailor (`BUILDING_TAILOR`)
*Unique building, Kuriotates · 140 hammers · Crafting · a free Fine Clothes resource*

**What it does.** Provides one Fine Clothes (a luxury: +1 happy in every connected city), +1 happy
and +10% commerce in the city with each of Dye, Cotton and Silk.

**Playing it well.** As the Jeweler: one early, anywhere, for a face in every city, ideally in the
city with dye, cotton or silk.

**AI: Valued.** The resource happiness and commerce are read, where the city has those resources, not the
free Fine Clothes, its main effect; but an own building is worth at least its cost back in 30 turns
to an AI player (`civs::own::building_floor`), so every Kuriotate city builds it.

### Tavern (`BUILDING_TAVERN`)
*City building · 250 hammers · Mercantilism · every civilization but the Grigori · +1 route from the city, +1 Bard point*

**What it does.** The city can be the origin of 1 more route (docs/TRADE.md), +25% pay of the
routes from it, +1 Great Bard point, +10% maintenance,
+1 happy with Consumption.

**Playing it well.** A core-city commerce building, as its strategy text says: in the big trade
cities near the capital, not in far cities whose maintenance is already high.

**AI: Valued.** The route keys (`caravans::building_value`, docs/TRADE.md: one more route at what one of our routes pays now where we have more routes free than cities to start them, and the pay percent of the routes from the city), the bard point and the maintenance cost are read.

### Tax Office (`BUILDING_TAX_OFFICE`)
*City building · 200 hammers · Taxation · +25% gold, +1 unhappiness*

**What it does.** +25% gold and +1 unhappiness.

**Playing it well.** A second gold multiplier for gold-heavy cities with a face to spare; with a
Market and Money Changer it makes a shrine or merchant city a treasury.

**AI: Valued.** The gold modifier is read on the city's gold rate and the unhappiness as a cost
(`production::generic_building_value`), so it goes to cities with gold and happiness room.

### Temple of Kilmorph (`BUILDING_TEMPLE_OF_KILMORPH`)
*Religious building, Runes of Kilmorph · 120 hammers · Way of the Earthmother, the Runes in the city · every civilization but the Grigori, and no Agnostic leader*

**What it does.** +2 gold, +20% culture, a Priest and a Merchant slot, +1 happy from Gems, +1 happy
with the Religion civic. It trains the Runes' units: the Thane of Kilmorph (the disciple, its
missionary), the Stonewarden (Priesthood) and the Paramander (Fanaticism, Copper), the last two
only with the Runes as state religion. A Stonewarden can sacrifice itself to found a temple in a
city.

**Playing it well.** Every Runes city with some culture or gold to multiply gets one; the city that
trains the Runes' units needs one. A dwarven-flavoured economy temple: gold and a merchant slot.

**AI: Valued.** Gold, culture modifier, slots and gem happiness are read
(`production::generic_building_value`). As the missionary's building it matters more than its value
says: the AI's missionary step trains only temple disciples (`production::best_missionary`), so its
state religion spreads only from cities that have this temple. Found Temple has no `allow_ai`.

### Temple of Leaves (`BUILDING_TEMPLE_OF_LEAVES`)
*Religious building, Fellowship of Leaves · 120 hammers · Way of the Forests, the Fellowship in the city · every civilization but the Grigori, and no Agnostic leader*

**What it does.** +1 health, +20% culture, a Priest and a Bard slot, +1 happy from Incense, +1 happy
with Religion; trains the Disciple of Leaves (missionary) and the Priest of Leaves (Priesthood,
state religion). Plots worked by the city triple the chance that Treants rise when an enemy at war
steps alone into an owned ancient forest of a Fellowship state (`on_move_ancient_forest`).

**Playing it well.** As any temple, and the forest defense of a Fellowship empire: keep ancient
forests around the temple cities and invaders walking through them meet Treants.

**AI: Valued.** Health, culture modifier, slots and incense are read; the Treant chance is not.
It is the missionaries' building for a Fellowship state (`production::best_missionary`).

### Temple of the Empyrean (`BUILDING_TEMPLE_OF_THE_EMPYREAN`)
*Religious building, Empyrean · 120 hammers · Honor, the Empyrean in the city · every civilization but the Grigori, and no Agnostic leader*

**What it does.** +10% research, +20% culture, two Priest slots, +1 happy from Incense, +1 happy with
Religion; trains the Ecclesiastic (missionary) and the Vicar (Priesthood, state religion).

**Playing it well.** The research temple: build it in the science cities of an Empyrean empire,
where its 10% stacks with the Library.

**AI: Valued.** Research and culture modifiers, slots and incense are read
(`production::generic_building_value`); it is the missionaries' building for an Empyrean state.

### Temple of the Hand (`BUILDING_TEMPLE_OF_THE_HAND`)
*Unique building, Illians (replaces the Pagan Temple) · 100 hammers · Mysticism · turns the land around the city to snow*

**What it does.** The Pagan Temple (+10% culture, a Priest slot, +1 happy from Incense), and when
built (`ev_building_built`) every land plot within 2 tiles of the city becomes snow for good (also one
under a temporary terrain, which no longer comes back): smoke, flames,
flood plains and scrub are removed and jungle becomes forest. Snow gives the Illians 2 food and 1 production (a
civilization yield), so grassland loses nothing, tundra and desert gain, and plains trade their
hammer for a food.

**Playing it well.** Build it early in Illian cities on tundra, desert or poor land, which it turns
into 2-food plots, and think twice in a plains-hill production site (hills stay hills). It also
wipes the city's flood plains.

**AI: Valued.** Valued as a Pagan Temple (culture, slot, incense), and since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: the snow within radius 2, valued by `code_effects::terrain_value` (it can help or hurt the city a lot).

### Temple of the Order (`BUILDING_TEMPLE_OF_THE_ORDER`)
*Religious building, the Order · 120 hammers · Orders from Heaven, the Order in the city · every civilization but the Grigori, and no Agnostic leader*

**What it does.** +20% culture, two Priest slots, +10% military production, +1 happy from
Incense, +1 happy with Religion; trains the Acolyte (missionary), the Confessor (Priesthood) and
the Crusader (Fanaticism, a metal), the last two with the Order as state religion. Donal's Recruit
raises twice as many units in a city with one.

**Playing it well.** The military temple: build it in the army cities of an Order empire, and keep
Donal's Recruit for a big city that has it.

**AI: Valued.** Culture modifier, slots, incense and the military production are read
(`production::generic_building_value`). It is named once in ffh-ai: Donal's Recruit counts double
units in a city with the temple (`magic::recruit_value`). It is the missionaries' building for an
Order state, and the Crusader can bring it through `production::enabler_building` where the best
attacker is an Axeman.

### Temple of the Overlords (`BUILDING_TEMPLE_OF_THE_OVERLORDS`)
*Religious building, Octopus Overlords · 120 hammers · Message from the Deep, the Overlords in the city · every civilization but the Grigori, and no Agnostic leader*

**What it does.** +3 culture, +20% culture, a Priest and a Sage slot, +1 happy from Incense, +1
happy with Religion; trains the Zealot (missionary), the Cultist (Priesthood) and the Stygian Guard
(Fanaticism), the last two with the Overlords as state religion. In an Overlords state, a Warrior in
the city can be turned into a Drown (30 ATK, 30 DEF and 10 unholy damage, undead, water walking) for
60 gold (`SPELL_DROWN`).

**Playing it well.** The culture temple; and the Drown conversion turns obsolete Warriors into
amphibious raiders cheaply.

**AI: Valued.** Culture, culture modifier, slots and incense are read. An AI Warrior that
does not guard the city becomes a Drown when the treasury covers the 60 gold and an upgrade's reserve
(`casting::gold_price`).

### Temple of the Veil (`BUILDING_TEMPLE_OF_THE_VEIL`)
*Religious building, Ashen Veil · 120 hammers · Corruption of Spirit, the Veil in the city · every civilization but the Grigori, and no Agnostic leader*

**What it does.** +2 research, +20% culture, a Priest and a Sage slot, +1 happy from Reagents, +1
happy with Religion; trains the Savant (missionary), the Ritualist (Priesthood) and the Beast of
Agares (Malevolent Designs), the last two with the Veil as state religion; needed for the Demons'
Altar. A Sheaim Planar Gate in the city can call a Tar Demon.

**Playing it well.** As any temple, in the cities of a Veil empire, and first in the city where the
Demons' Altar and the Beasts of Agares will come.

**AI: Valued.** Research, culture modifier, slots and reagent happiness are read; it is the
missionaries' building for a Veil state. That it opens the Demons' Altar is not read.

### Theatre (`BUILDING_THEATRE`)
*City building · 250 hammers · Drama · +3 culture, +1 happy per 10% culture rate*

**What it does.** +3 culture, a Bard slot, +1 happy from Dye, +1 happy with Consumption, and +1
happy for every 10% of the culture rate; needed for the Theatre of Dreams.

**Playing it well.** A happiness building for an empire that runs a culture slider (20-30% is 2-3
faces in every Theatre city), and 3 culture for a border city.

**AI: Partial.** The flat culture, slot, dye and Consumption happiness are read, and the happiness at
the culture rate of the moment (`city_building_happiness`); but the AI keeps the culture slider at 0 except when it bids for
the culture lifeboat (`victory::culture_slider`), so it rarely gets those faces.

### Training Yard (`BUILDING_TRAINING_YARD`)
*City building · 100 hammers · Bronze Working · every civilization but the Luchuirp, Balseraphs and Sheaim · opens the melee line*

**What it does.** Needed to train Axemen, Champions, Phalanxes, Immortals, Berserkers and their
civilization versions (Swordsman, Moroi, Mimic, Ogre, Dragon Slayer, Demagog, Balor, Brujah,
golems...); +1 happy with Nationhood. Supplies can build it; every Infernal city has one for free.
The Sheaim have none (no tier-3 melee).

**Playing it well.** The melee army's barracks: one or two in the production cities, with copper
or iron connected. Warriors upgrade into Axemen once it exists.

**AI: Valued.** Value 0, but for Nationhood's happiness where a citizen is angry; it comes through
`production::enabler_building`: against cities an Axeman (440)
is well over a third above a Warrior (300) or a Hunter (320), so cities whose best attacker of cities is
one of these build one, in at most half
the cities. Weighted per hammer as the unit choice is, a Warrior beat an Axeman and no Training Yard
was built (docs/AI_LOG.md, "An enabling building by strength squared per hammer"); the kept rule is
linear. Before Writing it can be `production::fallback`'s quickest building.

### Walls (`BUILDING_WALLS`)
*City building · 120 hammers · Masonry · +25% defense, -25% bombard damage, Wall Guards*

**What it does.** +25% city defense and 25% less damage from bombardment to the city's guards and
soldiers. The city's guards become Wall Guards (rank 4, archers with the Archer's sheet and HP 60;
docs/SIEGES.md). Defender leaders build it at double speed. Tier II and III barbarian strongholds
start with them.

**Playing it well.** For border cities before the first war, and in cities that barbarians reach:
better guards, and every guard tougher by another quarter. Interior cities never need them.

**AI: Directed.** The 25% defense is read, weakly: 12 points, 75 under threat
(`production::generic_building_value`), so a threatened city builds them quickly and a safe one
late; the bombard defense is not read. The fortification demand (`fortify.rs`) puts them first in a
city whose forecast against the hostile stacks in sight improves enough with Wall Guards.

### Warrens (`BUILDING_WARRENS`)
*Unique building, Clan of Embers · 180 hammers · Masonry · doubles the goblins trained in the city*

**What it does.** Every goblin finished in the city (Goblin, Goblin Slinger, Goblin Brawler, Goblin
Archer, Wolf Rider, Goblin Chariot) gets a free copy (`ev_unit_built`, `events::warrens_copies`), with
the city's production experience. Until 2026-12-27 every unit but world, national, siege, and naval
ones did.

**Playing it well.** Build it early in the main military city and train its goblins there: two
Brawlers for 35 hammers. Train orcs and Ogres in the other cities.

**AI: Valued.** `code_effects.rs` values the copies: half the city's production as hammers (150 a
hammer), by the goblins' share of the Clan's units, at least half. In a city with the Warrens
`production::best_unit` counts a goblin twice for its price, so the AI trains more of them there.

## World wonders

These are the wonders a city builds with hammers. The other world wonders, "Wonders" in the game's
text, stand in barbarian strongholds: a new game founds `civilizations + 2` of them (3 to 12), each
holding one card's Wonder from map generation, and whoever takes the city has the Wonder until the
city is lost ([docs/STRONGHOLD_WONDERS.md](../STRONGHOLD_WONDERS.md) lists them, docs/CARDS.md has
the rules). Where such a Wonder is itself a national or world wonder building, it stands in the
stronghold from the start, no city can build another while it stands, and it always survives
capture. Four cheap wonders on the root technologies (the First Hearth, the Patrian Kiln, the
Standing Stones and the Wayfarer's Cairn) came on 2026-12-17, so that the first turns offer a race.

What every world wonder shares on the AI side, cited in the entries below: its worth is the generic
value (`production::generic_building_value`), plus +300 for a leader's `favorite_wonder` and +400
for its favourite early or late wonder class. At peace, a city in the top third by production builds
the wonder of most value a turn that it finishes within 2 x cities + 1 turns (four times that in a
city of size 6+ making more than three hammers a citizen; `production::wonder_slot`), and emphasizes
production while it does (`production::wonder_emphasis`). Elsewhere a wonder competes with the
ordinary buildings (score = value x 100 / (turns + 3), within 50 turns, 12 while the city grows
toward a settler), but a city outside the top third of those that can build it starts one only if it
finishes within 2 x cities + 1 turns. Once one is under way, workers chop forests into it (`workers.rs`: chops go only to
settlers, workers and world wonders) and a Great Engineer rushes it when two thirds of the rush goes
in (`units::great_person_build`). A city holding world wonders is worth +300 each as a conquest
target (`campaign.rs`, city value), and the AI never razes one that holds a stronghold's Wonder.

### Aquae Sucellus (`BUILDING_AQUAE_SUCELLUS`)
*World wonder · 600 hammers · Sanitation, Life Mana connected to the city · every civilization ·
favourite of Sabathiel and Capria (Bannor)*

**What it does.** +2 health in the city and +1 in every city of its owner on the same continent;
units in the city heal 30% more a turn, and any unit there loses the Diseased promotion each turn.

**Playing it well.** A health wonder for a wide empire on one landmass: it lets every city grow
one size further without Harbors or Aqueducts. The heal bonus makes the city a good staging and
recovery point behind a front, and it cleans up plague events and Diseased units. Its real price
is the Life mana it needs in the city, which also opens Life sphere spells; without a Life node
or a Ljosalfar, Luchuirp, Malakim or Mercurian palace it is out of reach.

**AI: Valued.** The generic value reads all three numbers (local, area, in each city of the landmass by its own health cap, and heal rate) and adds +300 for
the two Bannor leaders who favour it, so a healthy-capped city with Life mana builds it.
No unit builds a mana node (2026-11-29; docs/PORTING.md, "Mana needs no node"): the AI gets the wonder when its
palace, a shrine or a Life deposit in its borders (from Divination) supplies Life mana.

### Bone Palace (`BUILDING_BONE_PALACE`)
*World wonder · 700 hammers (double speed with Marble) · Philosophy · every civilization ·
favourite of Auric Ulvin (Illians)*

**What it does.** Starts a golden age when completed, +10 culture and 2 Great Engineer points in
the city, and units in the city resist magic 50% better.

**Playing it well.** A golden age on demand at Philosophy is the reason to build it: time it for a
moment when your cities are working big tiles or when you are swapping civics (the anarchy is
covered). With Marble it costs half. The 10 culture makes it a decent early border-pusher, and the
magic resistance protects a capital from enemy curses and Domination.

**AI: Partial.** Since 2026-12-23 the golden age counts (`valuation::golden_age_points`). The generic value reads the 10 culture and the GPP (and +700 for Auric
Ulvin), so it gets built as a culture building; the golden age, its main effect,
and the magic resistance are invisible to it, and nothing times the completion.

### Catacomb Libralus (`BUILDING_CATACOMB_LIBRALUS`)
*World wonder · 600 hammers · Knowledge of the Ether, a Mage Guild in the city (not asked of the
Doviello and the Clan of Embers, who have none) · every civilization · favourite of Dain (Amurites) and
Thessa (Ljosalfar)*

**What it does.** A free Mage Guild in every city of its owner (none for the Doviello and the Clan of Embers, who have no Mage Guild), +4 research, +4 culture, one Sage
slot and 2 Great Sage points in the city.

**Playing it well.** The arcane civilizations' wonder: every city can train Adepts at once, which
turns a caster army from one guild city into an empire-wide production. Build it where the first
Mage Guild stands, in a strong production city, as soon as Knowledge of the Ether is in; for a
civilization with few casters it is only a modest research building.

**AI: Partial.** The generic value reads the research, culture, Sage slot and GPP, and the free guild
in each city at what the generic value finds a Mage Guild worth there, which leaves the casters it
allows out. It also needs a Mage Guild in the city,
which the AI builds in only a city or two, for its caster corps (the Mage Guild's entry); that city
is given the wonder even outside the four that place empire orders (`governor::other_wonder`). Once it
stands the free guilds let every city train the AI's casters (docs/AI.md, "Spellcasting").

### Celestial Compass (`BUILDING_CELESTIAL_COMPASS`)
*World wonder · 500 hammers · Astronomy · every civilization · favourite class of Varn Gosam,
Falamar and Hannah*

**What it does.** +50% production toward rituals (projects) in every city, +4 culture and 2 Great
Prophet points in the city.

**Playing it well.** Worth it only for an empire that plans rituals: the Illians' chain of winter
rituals (Samhain to Ascension), the Elohim's Hallowing, the Sheaim's Elegy, or a race for a world
ritual. Otherwise it is 500 hammers for 4 culture.

**AI: Incidental.** The generic value reads only the 4 culture and the GPP (+400 for its three
favouring leaders); the ritual bonus is not read, and the AI builds projects only when no building
is worth building (`production::best_project`). It is filler for an idle production city.

### City of a Thousand Slums (`BUILDING_CITY_OF_A_THOUSAND_SLUMS`)
*World wonder · 500 hammers · Engineering · every civilization*

**What it does.** The city works a radius-3 area (37 plots instead of 21).

**Playing it well.** Build it in a capital or a high-food city with a lot of good land beyond its
normal reach, especially under civics that reward huge cities; it effectively merges a city's
worth of extra tiles into one city's multipliers. Check happiness and health first: the extra
tiles only pay if the city can grow into them.

**AI: Valued.** `valuation::radius_points`: the plots past the city's present radius that we own (the third
ring; for a Kuriotates settlement the second and third), where they beat what the city's citizens work
without them; 0 where the inner plots are enough or none of the others is ours.
Until 2026-12-23 it was worth 0 and never built.

### Crown of Akharien (`BUILDING_CROWN_OF_AKHARIEN`)
*World wonder, equipment · 900 hammers · Arcane Lore · every civilization · favourite of Valledia
(Amurites), favourite late wonder of six more playable leaders*

**What it does.** +100% research, +2 research, +2 culture and 2 Great Sage points in its city. It
is equipment: a unit in the city can take it (Take Crown of Akharien), carrying it as a promotion
that makes it immune to spells cast on the map and to auras (not to battle spells), and drop it into another of its cities (Drop Crown of Akharien),
where the wonder stands again. A carrier that dies leaves it on its plot as an equipment unit, which enemies capture by moving onto it.

**Playing it well.** Build it in the best research city, usually the capital with a Library and
the Great Library or a Sage specialist city. Leave it there: carrying it out is worth it only to
save it from a city about to fall: its immunity does nothing in a battle.

**AI: Valued.** The generic value reads the +100% research on the city's rate, the flat research and
culture, and the GPP, plus the favourite bonus of seven leaders, so a high-research city builds it.
Taking it out of the building is not allowed to the AI (the Take spell has no `allow_ai`); an AI
unit that carries it (picked up as an equipment unit, which the AI may do) drops it in the first
city of its own it ends a turn in (`casting::ffh_value`: the building's value against a promotion
worth 1).

### Form of the Titan (`BUILDING_FORM_OF_THE_TITAN`)
*World wonder · 500 hammers (double speed with Copper) · Warfare, a unit of level 6 · every
civilization · favourite of fourteen playable leaders*

**What it does.** Every unit its owner trains in any city starts with 2 more experience points;
2 Great Commander points in the city.

**Playing it well.** For a military empire: 2 experience is level 2, so every soldier leaves its
city with its primary promotion (docs/PROMOTIONS.md), and with a Command Post it is well on the way
to the secondary. It needs a level-6 unit first, usually a hero or a veteran from the early wars.
Copper halves the cost.

**AI: Valued.** The generic value reads the 2 GPP (80) and the +2 experience in each city by the
city's hammers (at most 120 a city); many leaders also list it as a favourite.

### Grand Menagerie (`BUILDING_GRAND_MENAGERIE`)
*World wonder · 120 hammers · Festivals; a Wolf Pen, Dancing Bear, Tiger Cage, Gorilla Cage and
Lion Cage in the city · every civilization*

**What it does.** A free Carnival in every city of its owner, +2 happiness in all its cities, +8
culture and +20% culture in its city and a free Bard specialist.

**Playing it well.** Cheap for what it gives, but the five animal buildings are the work: a wolf,
bear, tiger, gorilla and lion each walk into a city that has a Carnival (the Dancing Bear does not
need one) and turn into the cages. Animals are hard to come by since the career promotions of
2026-12-20: no recon unit can pick Subdue Animal any more, and the random events that sold animals
or a Hunter with it are gone (docs/PORTING.md, "No random events"), so they come from a Satyr's
Mesmerize Animal or from the Beast Markets of the stronghold Wonder the Wild Menagerie (bears, lions
and tigers); Fellowship of Leaves priests can also summon a Tiger that stays (Summon Tiger).

**AI: Incidental.** An idle animal becomes a cage in the city it stands in (`units::cage_beasts`), but
nothing gathers the five in one city, without which the rules never let it start the wonder.

### Guild of Hammers (`BUILDING_GUILD_OF_HAMMERS`)
*World wonder · 550 hammers · Engineering · every civilization · favourite of eight playable
leaders (Garrim Gyr, Arturus Thorne and Kandros Fir above all)*

**What it does.** A free Forge in every city (+25% production and an Engineer slot each), +1
hammer from every Engineer and Great Engineer specialist in all cities, +8 culture and 2 Great
Engineer points. The Forges and the Engineers' hammers reach the teammates' cities too.

**Playing it well.** One of the strongest economy wonders for a wide empire: it saves building a
Forge in every city and pays back many times over. Build it early in the best production city once
Engineering arrives, before a rival does.

**AI: Valued.** The generic value reads the 8 culture, the GPP, the free Forge in each city that has
none (as that city values a Forge), and the hammer for each Engineer the civilization has.

### Guild of the Nine (`BUILDING_GUILD_OF_THE_NINE`)
*World wonder · 500 hammers · Currency · every civilization · favourite of Tasunke and
Rhoanna (Hippus)*

**What it does.** +25% city defense, +4 culture and a Great Commander point; and while its owner has
it, any unit in one of its cities can cast Recruit Mercenary: 180 gold for a Mercenary of the
civilization's type, which cannot move that turn.

**Playing it well.** Mercenaries turn gold into soldiers where they are needed, at once: a
treasury becomes an emergency garrison when a city is attacked, or a late push without waiting for
production. Build it if you run a gold economy or expect a defensive war.

**AI: Partial.** The generic value reads the defense (more under threat), the culture and the GPP,
so it is built now and then; nothing in its value counts the mercenaries. They are hired for a city
the enemies in sight outweigh, with gold past the reserve (`magic::mercenary_value`); the rules let an
AI cast Recruit Mercenary only with an enemy unit next to the caster and never as the Khazad.

### Hall of Kings (`BUILDING_HALL_OF_KINGS`)
*World wonder · 600 hammers (double speed with Marble) · Drama · every civilization ·
favourite of Cassiel and Ethne*

**What it does.** +2 culture from every specialist in all cities of its owner, +10 culture and 2
Great Bard points in its city.

**Playing it well.** A specialist economy's wonder (Caste System, cities working Sages and Priests):
each specialist adds culture everywhere. With Marble it is cheap culture, and a help to a city going
for the culture lifeboat (docs/ARMAGEDDON_ENDING.md).

**AI: Valued.** The generic value reads the 10 culture, the GPP and the 2 culture for each specialist
the civilization has.

### Heron Throne (`BUILDING_HERON_THRONE`)
*World wonder · 375 hammers (+50% production with Marble, +50% with Fish) · Fishing, a coastal city on 10+ water
tiles · every civilization*

**What it does.** +1 hammer on every water tile the city works, +25% city defense and +8 culture.

**Playing it well.** An early wonder for a coastal capital or a city with mostly sea tiles:
the hammer on every ocean tile turns a fishing town into a production city. Build it early with
Fishing, before the AIs' coastal cities get to it.

**AI: Valued.** The generic value reads the culture, the defense and a hammer for each water tile the
city's citizens work now. It cost 250 hammers until 2026-12-28.

### Infernal Grimoire (`BUILDING_INFERNAL_GRIMOIRE`)
*World wonder, equipment · 400 hammers · Infernal Pact · every civilization · favourite of
Hyborem*

**What it does.** One free technology when completed, and a Great Sage point; when it is
completed there is a 21% chance that a Balor of the Devils appears next to the city. It is equipment:
a unit can take it from the city (Take Infernal Grimoire) and carry it.

**Playing it well.** A free tech for 400 hammers is good value if your Infernal Pact is early;
have a strong garrison ready for the Balor. It is Hyborem's favourite, so expect the Infernals to compete for it.

**AI: Incidental.** The generic value reads the GPP (40), Hyborem's favourite (+300) and the free
tech (the mean research left on the techs it could learn, over the horizon,
`valuation::free_tech_points`); `code_effects.rs` counts the 21% Balor against it. ffh-ai never takes it
from the city (neither Take spell has `allow_ai`, `casting::castable_spells`).

### Mercurian Gate (`BUILDING_MERCURIAN_GATE`)
*World wonder · 600 hammers · Fanaticism, not in the capital, not with Ashen Veil as state
religion · not the Infernals, the Republic of Ash, the Sheaim, or the civilization of Hyborem's Contract*

**What it does.** On completion the units in the city are moved out (they stay if no tile beside it
is free) and a new player appears on
the builder's team: the Mercurians led by Basium, with Basium, a Settler, six Angels and two
Workers in the city. The new civilization is played by the builder's controller. The gate city
also gets -100% war weariness and every city -20%, +4 culture and 2 Great Prophet points.

**Playing it well.** For a good civilization it is an army of angels and a permanent ally for 600
hammers: build it in a minor city you can spare, since Basium's Convert City spell makes the gate
city the Mercurians' own, and use Basium and the Angels in your wars. Do not let an evil rival
build it.

**AI: Valued.** Built through the generic value: its `ai_weight` of 300 (FfH's flat preference),
culture and GPP, the war weariness it ends, and since 2026-10-27 the units the Mercurians join with (`code_effects.rs`). It was
built often before that (the Mercurians appeared in 76 of 120 full games measured for
`civs/mercurians.rs`). Basium then converts the gate city (Convert City, `ai_weight` 1000, which
FfH's terms cast at once). The FfH Python's ban for evil AI players is not applied
(docs/AI_ONLY_RULES.md), so an evil AI can build it.

### Mines of Gal-Dur (`BUILDING_MINES_OF_GALDUR`)
*World wonder · 700 hammers · Arete, Runes of Kilmorph in the city and as state religion · every
civilization*

**What it does.** Provides 3 Iron, three Engineer slots, a Great Engineer point, and -2 health in
the city.

**Playing it well.** Three Iron is what matters: iron weapons for every melee unit and access to
iron units for a civilization without an iron mine, and two spare Iron to trade. Build it in a big
production city that can use the Engineer slots; mind the health.

**AI: Valued.** Since 2026-12-23 the iron counts (`mana::free_bonus_value`). The generic value reads the Engineer slots (from size 5), the GPP and the -2
health, so a large Kilmorph city builds it; the Iron is invisible (free resources are not read,
and the AI's unit power ignores weapon promotions).

### Mokka's Cauldron (`BUILDING_MOKKAS_CAULDRON`)
*World wonder · 600 hammers · Necromancy, Death Mana connected to the city · every civilization*

**What it does.** A living unit of its owner (not a guard) killed in the city comes back at once as its unholy version
(the Python's undead or demon counterpart), with the Demon promotion, half damaged, its moves
spent. +2 culture.

**Playing it well.** Build it in a frontier fortress city of an evil civilization: most living defenders
lost there return once, which makes a siege of that city very expensive. It does nothing elsewhere.

**AI: Valued.** The generic value reads the 2 culture (80), and since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: our fallen back as demons are worth 200 while the city is threatened, less near a rival or at war, a tenth elsewhere at peace. No leader favours it.

### Pillar of Chains (`BUILDING_PILLAR_OF_CHAINS`)
*World wonder · 500 hammers · Taxation · every civilization · favourite of Flauros (Calabim)*

**What it does.** +1 hammer for each unhappiness in the city, even if happiness offsets it (this does not
stack with the Governor's Manor, and gives nothing while the city runs a process), civic anger is cancelled
for its owner's team, -10% war weariness in every city and +4 culture. While it stands the
Armageddon Counter is 4 higher.

**Playing it well.** An evil empire's tool: switch to the civics you want without the anger, and
put it in your largest city without a Governor's Manor: every citizen makes at least 1 unhappiness, so its hammers grow with
the city's size, over the happiness cap or not. It also pushes the Armageddon
Counter, which an evil player wants anyway.

**AI: Valued.** The generic value reads the 4 culture, the hammers from the city's unhappiness and
the civic anger and the war weariness it ends in each of our cities (and +300 for Flauros); the
Armageddon Counter is not read.

### Prophecy of Ragnarok (`BUILDING_PROPHECY_OF_RAGNAROK`)
*World wonder · 500 hammers · Way of the Wicked · every civilization · favourite of the Sheaim
leaders and Hyborem*

**What it does.** Every unit trained in the city whose unit combat the Prophecy Mark promotion lists
(not siege units, ships, or units with no unit combat: Settlers, Workers, Caravans, Hawks, most golems, Loki, and
some card units such as the Pioneer) gets it: the Armageddon
Counter rises by 1 while that unit lives and falls when it dies. +8 culture, a Priest slot, 2 Great
Prophet points.

**Playing it well.** For the Sheaim or another evil civilization racing the Armageddon Counter: make
it your unit factory, and every soldier it trains pushes the counter toward Armageddon spells and
the end of the world. A good civilization should take the city or kill its units.

**AI: Partial.** The generic value reads the culture, the Priest slot and the GPP (and +700 for the Sheaim leaders); the Prophecy Mark is invisible. FfH's AI-only rule that only evil AIs may
build it is not applied (docs/AI_ONLY_RULES.md), so good AIs build it too.

### Ride of the Nine Kings (`BUILDING_RIDE_OF_THE_NINE_KINGS`)
*World wonder · 600 hammers · Warhorses, Horse connected · every civilization · favourite of
Rhoanna*

**What it does.** Mounted units trained in its city start with 10 experience, and units trained in
or entering the city get Morale (+10% attack, defense, magic defense and city attack, which may wear
off). +4 culture, 2 Great Commander points.

**Playing it well.** The Hippus' wonder: make the city your stable, and every horseman leaves at
level 4 (10 experience), with both its promotions and three levels of growth. Stacks marching
through pick up Morale on the way to a war.

**AI: Partial.** The generic value reads the culture, the GPP and the mounted experience, all 10 of it
for the share of our units that are mounted, and Morale (`production::free_promotion_points`). No
code makes the city train the mounted units.

### Shrine of Sirona (`BUILDING_SHRINE_OF_SIRONA`)
*World wonder · 500 hammers (double speed with Marble) · Divination, Spirit Mana connected · every
civilization · favourite of Ethne*

**What it does.** Once a turn one living unit of its owner anywhere can cast Sirona's Touch to heal
15 damage. +10 culture and 2 Great Prophet points.

**Playing it well.** A free heal each turn for the hero or best unit in the field, worth most in a
long war; the 10 culture with Marble makes it a cheap culture wonder too.

**AI: Partial.** The generic value reads the 10 culture and the GPP, so it is built, but not the
heal. Sirona's Touch is cast every turn on the best fighter hurt by 15 or more
(`casting::sironas_touch`).

### Soul Forge (`BUILDING_SOUL_FORGE`)
*World wonder · 600 hammers · Malevolent Designs · every civilization · favourite of Faeryl
and Alexis*

**What it does.** Provides one Death mana; every living unit killed within one plot of the city
(either side, except city guards) adds its experience + 10 hammers to the city's production. -2 health, 2 Great
Engineer points.

**Playing it well.** Build it in a frontier city where wars will be fought: every kill around it
feeds production, and the Death mana opens Death spells and Mokka's Cauldron. Good for evil
civilizations that fight at home.

**AI: Valued.** The generic value reads the GPP and the -2 health (which can make it negative in a city at its health cap); the mana counts since 2026-12-23 (`mana::free_bonus_value`). Since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: the production from kills is worth 300 while the city is threatened, less near a rival or at war, a tenth elsewhere at peace. Its two favouring leaders add +300.

### Syliven's Perfect Lyre (`BUILDING_SYLIVENS_PERFECT_LYRE`)
*World wonder, equipment · 900 hammers · Drama · every civilization · favourite of Keelyn,
Alexis and Flauros*

**What it does.** +100% culture, +4 culture and 2 Great Bard points in its city. Equipment, like
the Crown of Akharien: a unit can take it out and drop it in another city.

**Playing it well.** Put it in the city that already makes the most culture: for its borders, or to
make it the most cultured city in the world, the culture lifeboat once the Armageddon counter
reaches 100 (docs/ARMAGEDDON_ENDING.md).

**AI: Valued.** The generic value reads the +100% culture on the city's rate and the flat culture,
by the borders they bring or, in the city of a bid for the culture lifeboat, by what the culture
slider would pay for the same (`valuation::victory_culture_points`). The AI cannot take it out of a
city; a carrier drops it in its first own city (as for the Crown of Akharien).

### Temple of Temporance (`BUILDING_TEMPLE_OF_TEMPORENCE`)
*World wonder · 650 hammers (double speed with Marble) · Religious Law · every civilization ·
favourite of five playable leaders*

**What it does.** +1 happiness in every city of its owner on the continent, +10 culture and 2
Great Bard points.

**Playing it well.** A happiness wonder for a big empire on one landmass, best with Marble. One
more citizen in every city is a lot in the mid-game.

**AI: Valued.** The generic value reads the area happiness (per city and again x30 for each other
city) and the culture, which are the wonder.

### The Eyes and Ears Network (`BUILDING_EYES_AND_EARS_NETWORK`)
*World wonder · 1500 hammers · Guilds, 5 Inns · every civilization · favourite late wonder of five leaders*

**What it does.** Each turn its owner gets every technology that at least three players it has
open borders with know (except Arete, Mind Stapling, Hidden Paths, Infernal Pact and Seafaring).

**Playing it well.** For a diplomat with open borders to most of the world: the technologies
trickle in for free for the rest of the game, which lets research go into the techs nobody else
has. Expensive; worth it only with three or more partners who are ahead of you.

**AI: Valued.** Nothing the generic value reads is on it, but since 2026-10-27 `code_effects.rs` values the effect the rules give it in code (the techs three of our open-borders partners know, `open_borders_techs_value`); its five favouring leaders (Perpentach, Jonas Endain, Sheelba, Alexis, Flauros) add +400. It needs 5 Inns. The AI does sign open borders (`diplomacy.rs`), so the effect then works for it.

### The First Hearth (`BUILDING_FIRST_HEARTH`)
*World wonder · 240 hammers (+50% production with Wheat, +50% with Cow) · Agriculture · every civilization*

**What it does.** When completed, +1 population in every city of its owner; +2 food and +2 culture
in its city, +1 health in all cities, and a Great Merchant point.

**Playing it well.** The growth opening's wonder. The free population scales with the number of
cities, but so does the risk of losing the race; the 2 food in the capital is worth having either
way. Go for it with Wheat or Cow in your borders; with both connected it is built at double speed.

**AI: Valued.** The generic value reads the food, the health, the culture, the GPP and, since
2026-12-27, the free population: in each city of ours with room under its caps, the growth it saves
(`valuation::new_citizens_points`).

### The Great Library (`BUILDING_GREAT_LIBRARY`)
*World wonder · 350 hammers (double speed with Marble) · Writing, 3 Libraries and one in the city ·
every civilization · favourite of Sandalphon, Cassiel, Valledia, and Thessa*

**What it does.** A free Sage specialist in the city, +1 research from every Sage and Great Sage in
all cities, +8 culture and 2 Great Sage points.

**Playing it well.** Build it in the capital or best research city once three Libraries stand: the
free Sage and the Sage bonus start a Great Sage farm, and the 8 culture helps early borders.

**AI: Valued.** The generic value reads the culture, the GPP, the free Sage (120, as any free
specialist) and the research for each Sage the civilization has.

### The Great Lighthouse (`BUILDING_GREAT_LIGHTHOUSE`)
*World wonder · 600 hammers · Sailing, a Lighthouse in a coastal city · every civilization ·
favourite of Falamar and Hannah*

**What it does.** +2 routes for its owner that only a coastal city can be the origin of
(docs/TRADE.md), +6 culture and 2 Great Merchant points.

**Playing it well.** For an island or coastal empire, two more routes from its ports are a large
commerce boost. Inland empires should skip it.

**AI: Valued.** The generic value reads the culture and the GPP, and the coastal routes at what
one of our routes pays (`caravans::building_value`).

### The Nexus (`BUILDING_THE_NEXUS`)
*World wonder · 600 hammers · Pass Through the Ether · every civilization*

**What it does.** A free Obsidian Gate (1 more route from the city, airlift) in every city, and a Great Sage
point.

**Playing it well.** More route origins everywhere and the ability to airlift units between cities make
it strong for a wide empire, both economically and for moving defenders.

**AI: Valued.** The generic value reads the Great Sage point (40) and the free gate in each city by
its trade route; the airlift is not read. With no leader favouring it, it is built only when nothing better remains.

### The Patrian Kiln (`BUILDING_PATRIAN_KILN`)
*World wonder · 240 hammers (+50% production with Gold, +50% with Wine) · Crafting · every civilization*

**What it does.** Its owner's workers build 50% faster; +2 hammers and +2 culture in its city, and a
Great Engineer point.

**Playing it well.** The early economy's wonder: two hammers are a good part of a young capital's
production, and faster workers pay more the more land there is to improve.

**AI: Valued.** Everything it has is read: the hammers, the worker speed (at half a point a
percent), the culture and the GPP.

### The Standing Stones (`BUILDING_STANDING_STONES`)
*World wonder · 240 hammers (+50% production with Marble, +50% with Ivory) · Ancient Chants · every civilization*

**What it does.** A free Monument in every city of its owner, +4 culture in its own and a Great
Prophet point.

**Playing it well.** The expander's wonder: every new city starts with a Monument's 2 culture and
claims its first ring without spending 50 hammers. The Prophet point starts the way to a shrine or
the Altar.

**AI: Valued.** The generic value reads the 4 culture, the GPP and the free Monument in each city that
has none (as that city values a Monument).

### The Wayfarer's Cairn (`BUILDING_WAYFARERS_CAIRN`)
*World wonder · 240 hammers (+50% production with Deer, +50% with Fur) · Exploration · every civilization*

**What it does.** Units trained in its city get Mobility I (+1 move) and Sentry (+1 sight), and
recon units there start with 3 more experience; +2 culture and a Great Merchant point.

**Playing it well.** Build it in the city that will train the army: a soldier with two moves arrives
first and chooses its fights, for the whole game. Recon units also leave it at level 2.

**AI: Partial.** The generic value reads the recon experience (by the share of our units that are
scouts), the second free promotion (Sentry,
`extra_free_promotion`, by the city's production), Mobility at the same price
(`production::free_promotion_points`), the culture and the GPP; no code makes the city train the army.

### Theatre of Dreams (`BUILDING_THEATRE_OF_DREAMS`)
*World wonder · 500 hammers · Drama, 3 Theatres and one in the city · every civilization ·
favourite of Perpentach, Ethne, Einion and Cardith*

**What it does.** +1 happiness in all cities and one more in its own, +2 culture from every Bard and
Great Bard everywhere, two Bard slots, +8 culture and 2 Great Bard points. Only a quarter of
captures keep it.

**Playing it well.** Happiness for every city and a Bard economy: run Bards in the city for Great
Bards and culture.

**AI: Valued.** The generic value reads the happiness (each other city by its own cap), the Bard slots, the
culture, the GPP and the 2 culture for each Bard the civilization has.

### Tower of Complacency (`BUILDING_TOWER_OF_COMPLACENCY`)
*World wonder · 750 hammers · Mind Stapling, Octopus Overlords in the city and as state religion ·
every civilization*

**What it does.** No unhappiness in its city, -50% maintenance there, -10% military production,
a Great Commander point.

**Playing it well.** Build it in the biggest city of an Overlords empire: happiness no longer
limits its size. The military penalty means it should not be your unit factory.

**AI: Valued.** The generic value reads the end of unhappiness (the angry citizens back at work and
the growth past the cap, `valuation::no_unhappiness_points`), the maintenance saving and the -10%
military production.

### Tower of Eyes (`BUILDING_TOWER_OF_EYES`)
*World wonder · 700 hammers · Optics · every civilization · favourite of Varn Gosam,
Amelanchier and three more leaders*

**What it does.** A free Dungeon in every city (-25% war weariness each), units
trained in its city get Sentry (+1 sight), +3 culture and a Great Commander point.

**Playing it well.** A war-weariness wonder for a long war across many cities, and better sight for
the units of its city. Usually a low priority.

**AI: Partial.** The generic value reads the 3 culture, the GPP and the free Dungeons (the citizens
each city's lower war weariness calms: nothing at peace); Sentry
counts 6 a hammer up to 15, for the share of the units that may have it
(`production::free_promotion_points`). Its five favouring leaders build it for the bonus.

## National wonders and limited buildings

### Altar of the Luonnotar (final) (`BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL`)
*National wonder, lifeboat wonder · 1200 hammers · Righteousness, the Consecrated altar in the
city · good and neutral civilizations only · never captured*

**What it does.** The third and last stage of the altar, built with hammers where the two stages
made by Great Prophets stand; it replaces the Consecrated altar. Since 2026-12-06 it wins nothing
(docs/ARMAGEDDON_ENDING.md): its completion raises the Armageddon counter by 20, and its city is a
lifeboat once the counter reaches 100. Its own effects: a golden age, +3 happiness in all cities, +3
hammers from every Priest and Great Prophet specialist, three Priest slots, +14 experience for new
disciple units and Blessed (+10 holy attack and defense, +20% against demons, lost in combat) for units trained
in or entering the city; +8 culture. Since
2026-12-27 it is a Ritual: everyone sees it coming, no gold hurries it, and done late it puts the
ending's timer back up (docs/ARMAGEDDON_ENDING.md, "Seen coming, and time to answer").

**Playing it well.** A good or neutral civilization's lifeboat: it needs two Great
Prophets spent on the stages (the second after Priesthood), then Righteousness and 1200 hammers in
that one city (until 2026-12-13: six prophets, Omniscience and 4000 hammers). Pick a high-production holy or
temple city for it early, run Priests there, and defend it: a captured altar is destroyed.

**AI: Directed.** A civilization that prepares a lifeboat of its own (docs/AI.md, "Victory
pursuit") makes it its goal once the Consecrated altar stands and Righteousness and the hammers
fit the turns left (`victory::altar_eta`): it researches only Righteousness's path, builds the
altar in the Consecrated altar's city (`victory::production`) with production emphasized, and
guards the city. In 24 Quick games no AI got that far: 20 made the first stage, 4 the second.
Once the counter reaches 100, its city is a lifeboat like any other for `ending.rs`.

### Amurite Palace (`BUILDING_PALACE_AMURITES`)
*Palace (national wonder) · given free to the first city; 160 hammers to build elsewhere with 4+
cities · Amurites (each civilization has its own) · never captured*

**What it does.** Every civilization's first city gets its palace free. It makes the city the
capital: distance maintenance counts from it (as from any government centre), +3 hammers, +8
commerce, +2 culture, +1 happiness, Palace Guards for the city (rank 3; docs/SIEGES.md), and three free resources, for the Amurites
Metamagic, Fire and Body mana. When the capital falls the rules move the palace to the best
remaining city at once (`player_find_new_capital`); with four or more cities a player may also
build it in another city to move the capital. An Earthquake or a city fire can destroy the Palace
alone: the city stays the capital, and with four or more cities it can be rebuilt there (the AI does
so only there: `production::building_allowed`).

**Playing it well.** The palace mana set a civilization's first spheres: an arcane unit chooses two
different spheres from the mana its owner has (docs/PROMOTIONS.md), so three palace manas are three
choices from the start, and a deposit adds another. A second source of the same mana gives no free
ranks (FFH2 gave a sphere for every two copies). The Amurites start with Floating Eye, Haste and, at
Channeling II, Fireball in reach. Moving the palace is rarely worth 160 hammers, except after
conquests shift the empire's centre.

**AI: Not an AI choice.** The rules give and move it; production never builds a palace while the
capital stands (`production::building_allowed`), and because the rules move it when the capital
falls, that exception almost never applies, so the AI never relocates its capital. Its mana feeds
the casters' sphere choice (`magic::promotion_value` values a sphere by the spells it opens): the
Amurite adepts' Haste and Floating Eye in docs/AI_LOG.md ("Training casters for their spells").

### Balseraphs Palace (`BUILDING_PALACE_BALSERAPHS`)
*Palace · as the Amurite Palace · Balseraphs*

**What it does.** As the Amurite Palace, with Mind, Chaos and Air mana. **Playing it well.** Mind
gives Inspiration and later Domination, Chaos gives Wild Edge in battle: a court of
illusionists and enchanters.

**AI: Not an AI choice.** As the Amurite Palace.

### Bannor Palace (`BUILDING_PALACE_BANNOR`)
*Palace · as the Amurite Palace; the class's default in the data · Bannor*

**What it does.** As the Amurite Palace, with Law, Spirit and Earth mana, and -10% war weariness
in every city. **Playing it well.** Spirit (Courage, Hope) and Law (Loyalty, Valor) fit a
crusading army; Earth gives Wall of Stone for defense.

**AI: Not an AI choice.** As the Amurite Palace.

### Bazaar of Mammon (`BUILDING_BAZAAR_OF_MAMMON`)
*National wonder · 600 hammers · Mathematics · every civilization · never captured*

**What it does.** +100% gold in the city, three Merchant slots, 2 Great Merchant points.

**Playing it well.** The gold city: build it where the commerce is highest (the capital with
cottages, a shrine city), run Merchants there, and it funds a high research slider or rushes.

**AI: Valued.** The generic value reads the +100% on the city's gold rate, the Merchant slots and
the GPP, and the building counts as an economy building (`production::is_economy_building`), so a
strained empire builds it ahead of the army interleave.

### Calabim Palace (`BUILDING_PALACE_CALABIM`)
*Palace · as the Amurite Palace · Calabim*

**What it does.** As the Amurite Palace, with Body, Law and Shadow mana, and -10% war weariness in
every city. **Playing it well.** Haste and Regeneration (Body) and Shadow Veil (Shadow) for vampire
armies.

**AI: Not an AI choice.** As the Amurite Palace.

### Clan of Embers Palace (`BUILDING_PALACE_CLAN_OF_EMBERS`)
*Palace · as the Amurite Palace · Clan of Embers*

**What it does.** As the Amurite Palace, with Fire, Nature and Body mana, and -40% war weariness in
every city. **Playing it well.** The war weariness cut suits the Clan's endless wars; Body and
Nature give Haste and Treetop Defense, Fire leads to Fireball.

**AI: Not an AI choice.** As the Amurite Palace.

### Deruptus Brewing House (`BUILDING_BREWERY`)
*National wonder · 240 hammers · Crafting, a river · every civilization (not under the Crusade
civic) · a quarter of captures keep it*

**What it does.** Provides 2 Ale (a happiness resource), +10% commerce in the city with each of
Corn, Rice and Wheat, and dwarven units (the Dwarf promotion) trained there start with 2 more
experience.

**Playing it well.** An early happiness resource for the whole network, with a spare Ale to trade.
Build it in a river city with grain; a civilization with dwarven units also makes it their
training city.

**AI: Valued.** The free Ale counts since 2026-12-23 (`mana::free_bonus_value`); the 10% commerce for each grain the city has is. Since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: +2 experience for the dwarves trained there, on the generic scale; before, its value was 0.

### Doviello Palace (`BUILDING_PALACE_DOVIELLO`)
*Palace · as the Amurite Palace · Doviello*

**What it does.** As the Amurite Palace, with Chaos, Earth and Body mana, and -40% war weariness
in every city. **Playing it well.** The war weariness cut keeps a warlike Doviello content; Body's
Haste helps their raids.

**AI: Not an AI choice.** As the Amurite Palace.

### Elohim Palace (`BUILDING_PALACE_ELOHIM`)
*Palace · as the Amurite Palace · Elohim*

**What it does.** As the Amurite Palace, with Spirit, Nature and Water mana, and +20% war
weariness in every city. **Playing it well.** A peaceful palace: Spirit's Hope and Water's Spring
build up cities, and wars cost the Elohim more happiness.

**AI: Not an AI choice.** As the Amurite Palace.

### Grigori Palace (`BUILDING_PALACE_GRIGORI`)
*Palace · as the Amurite Palace · Grigori*

**What it does.** As the Amurite Palace, with Spirit, Enchantment and Water mana, plus +15% great
people birth rate and 2 Adventurer points in the capital. **Playing it well.** The capital is the
Grigori's Adventurer farm; Enchantment's Keen Edge strengthens their front row in battle.

**AI: Not an AI choice.** As the Amurite Palace.

### Heroic Epic (`BUILDING_HEROIC_EPIC`)
*National wonder · 200 hammers (double speed with Marble) · Military Strategy, a unit of level 4 ·
every civilization · never captured*

**What it does.** +100% production of military units in the city, +4 culture and a Great Commander
point.

**Playing it well.** Your military factory: build it in the best production city with the Training
Yard and other unit buildings, and train the expensive units there.

**AI: Valued.** The generic value reads the military production modifier on the city's hammers
(100 x the city's hammers / 4: 500 in a 20-hammer city) and the culture; no code then makes that city
the one that trains the army.

### Hippus Palace (`BUILDING_PALACE_HIPPUS`)
*Palace · as the Amurite Palace · Hippus*

**What it does.** As the Amurite Palace, with a Horse, Nature mana and Air mana.
**Playing it well.** The free Horse guarantees mounted units from the first city.

**AI: Not an AI choice.** As the Amurite Palace.

### Illian Palace (`BUILDING_PALACE_ILLIANS`)
*Palace · as the Amurite Palace · Illians*

**What it does.** As the Amurite Palace, with Ice, Enchantment and Law mana. **Playing it well.**
Ice (Chill, Snowfall) is the Illians' own sphere; Enchantment adds happiness and Keen Edge.

**AI: Not an AI choice.** As the Amurite Palace.

### Infernal Palace (`BUILDING_PALACE_INFERNAL`)
*Palace · as the Amurite Palace · Infernal*

**What it does.** As the Amurite Palace, with Entropy mana, Fire mana and Iron, and more: +50%
hammers and +25% city defense in the capital, +1 gold, research and culture from every state
religion building, and no war weariness anywhere (-100%).

**Playing it well.** Hyborem's capital is a production city from the start, and the Infernals can
fight forever without war weariness; Iron arms their demons.

**AI: Not an AI choice.** As the Amurite Palace.

### Khazad Palace (`BUILDING_PALACE_KHAZAD`)
*Palace · as the Amurite Palace · Khazad*

**What it does.** As the Amurite Palace, with Earth mana, Gold and Law mana, plus +20% defense in
all cities and -10% war weariness. **Playing it well.** Gold is one more happiness resource; the
defense bonus suits a defensive style.

**AI: Not an AI choice.** As the Amurite Palace.

### Kuriotate Palace (`BUILDING_PALACE_KURIOTATES`)
*Palace · as the Amurite Palace · Kuriotates*

**What it does.** As the Amurite Palace, with Sun, Spirit and Water mana, plus +1 health in all
cities and +20% war weariness. **Playing it well.** The health helps the Kuriotates' few large
cities grow.

**AI: Not an AI choice.** As the Amurite Palace.

### Lanun Palace (`BUILDING_PALACE_LANUN`)
*Palace · as the Amurite Palace · Lanun*

**What it does.** As the Amurite Palace, with Water, Chaos and Air mana, plus +1 food on water
tiles in all cities. **Playing it well.** Coastal cities grow on the sea from the start.

**AI: Not an AI choice.** As the Amurite Palace.

### Ljosalfar Palace (`BUILDING_PALACE_LJOSALFAR`)
*Palace · as the Amurite Palace · Ljosalfar*

**What it does.** As the Amurite Palace, with Nature, Air and Life mana (Life adds health), and
+10% war weariness. **Playing it well.** Nature's Treetop Defense suits forest cities; Life mana
also opens Aquae Sucellus.

**AI: Not an AI choice.** As the Amurite Palace.

### Luchuirp Palace (`BUILDING_PALACE_LUCHUIRP`)
*Palace · as the Amurite Palace · Luchuirp*

**What it does.** As the Amurite Palace, with Enchantment, Life and Earth mana (happiness and
health), and +10% war weariness. **Playing it well.** Enchantment's Repair and Keen Edge for
golems, Earth for Wall of Stone.

**AI: Not an AI choice.** As the Amurite Palace.

### Malakim Palace (`BUILDING_PALACE_MALAKIM`)
*Palace · as the Amurite Palace · Malakim*

**What it does.** As the Amurite Palace, with Sun, Mind and Life mana, and +10% war weariness.
**Playing it well.** Sun gives Scorch (plains to desert, snow to tundra) and Sunburst, Mind
gives Inspiration.

**AI: Not an AI choice.** As the Amurite Palace.

### Mercurian Palace (`BUILDING_PALACE_MERCURIANS`)
*Palace · as the Amurite Palace · Mercurians*

**What it does.** As the Amurite Palace, with Life mana, Earth mana and Iron, plus +2 gold, +2
research and 2 more culture in the capital, +40% military production there and -50% war weariness.
**Playing it well.** The Mercurians' first city (taken over from the Mercurian Gate's builder) is
their angel factory.

**AI: Not an AI choice.** As the Amurite Palace.

### National Epic (`BUILDING_NATIONAL_EPIC`)
*National wonder · 250 hammers (double speed with Marble) · Warfare, a Library in the city (not asked
of the Doviello and the Clan of Embers, who have none) · every civilization · never captured*

**What it does.** +100% great people birth rate in the city, +4 culture and a Great Commander
point.

**Playing it well.** Put it in the city with the most specialists and great people points (the
Great Library city is the classic choice) and it doubles your great people from there.

**AI: Valued.** The generic value reads the great people modifier (by the city's population) and
the culture, which is the wonder; it does not look for the city with the most great people points.

### Sheaim Palace (`BUILDING_PALACE_SHEAIM`)
*Palace · as the Amurite Palace · Sheaim*

**What it does.** As the Amurite Palace, with Death, Chaos and Fire mana, and -10% war weariness.
**Playing it well.** Death's Raise Skeleton and Fire's Fireball are the Sheaim's summoning start.

**AI: Not an AI choice.** As the Amurite Palace.

### Shrine of the Champion (`BUILDING_SHRINE_OF_THE_CHAMPION`)
*National wonder · 250 hammers · no tech; only after the civilization's hero has been trained and
is no longer alive · every civilization with a hero (not the Doviello, Grigori or Luchuirp) ·
never captured*

**What it does.** Units trained in the city start with one free promotion pick, +5 culture and 3
Great Prophet points.

**Playing it well.** A consolation for a dead hero: a free pick opens a promotion slot early
(docs/PROMOTIONS.md), so every fighter from your military city starts with its primary, and an Adept
with its first sphere. It adds no level and no growth: the unit still has two promotions in all.
Build it in the same city as the Heroic Epic.

**AI: Partial.** Once the rules allow it, the generic value reads the culture, the GPP and the
free pick (`free_promotion_pick`, at most 90, by the city's hammers). The rules' hero table
(`cf_get_hero`) lists no hero for the Doviello, Grigori and Luchuirp, so they can never build it; the
civilizations born of cards have theirs (2026-12-23).

### Sidar Palace (`BUILDING_PALACE_SIDAR`)
*Palace · as the Amurite Palace · Sidar*

**What it does.** As the Amurite Palace, with Spirit, Enchantment and Shadow mana, plus +1 culture
from Bards, +1 research from Sages, +1 gold from Merchants and +1 hammer from Engineers (and their
great counterparts) in all cities. **Playing it well.** The Sidar's specialist economy starts with
the palace.

**AI: Not an AI choice.** As the Amurite Palace.

### Summer Palace (`BUILDING_FORBIDDEN_PALACE`)
*National wonder · 300 hammers · 8 cities · a city without a palace or the Winter Palace · every civilization · never captured*

**What it does.** A second government centre: distance maintenance in the cities near it counts
from it instead of the capital. +4 culture.

**Playing it well.** Build it in the middle of a distant cluster of cities (an overseas colony, a
conquered region), where maintenance is highest.

**AI: Valued.** The generic value reads the 4 culture and the maintenance the rules take off all our
cities with a government center there (`city_calculate_distance_maintenance_times100_with`, and the
colony maintenance likewise), so a far city wants it more. Each city decides alone, so one near the
capital can still start it first, for the culture.

### Svartalfar Palace (`BUILDING_PALACE_SVARTALFAR`)
*Palace · as the Amurite Palace · Svartalfar*

**What it does.** As the Amurite Palace, with Shadow, Nature and Mind mana, and -10% war weariness.
**Playing it well.** Shadow's Shadow Veil and Mind's Daze and Domination fit the Svartalfar's illusionists.

**AI: Not an AI choice.** As the Amurite Palace.

### Tower of Alteration (`BUILDING_TOWER_OF_ALTERATION`)
*National wonder, Tower of Mastery piece · 800 hammers · Alteration; two of Body, Life,
Enchantment, and Nature mana in the city · every civilization · never captured*

**What it does.** Its owner's units resist spells 20% better, and enemy units resist its spells 20%
less. One of the four lesser towers, of which the Tower of Mastery needs any two. Two of its four
manas are enough (since 2026-12-14; one from 2026-12-13; FFH2 required all four, 16 for the four
towers, which fixed spheres made impossible: docs/ARMAGEDDON_ENDING.md, "The lifeboats within
reach").

**Playing it well.** A must for a caster civilization fighting other casters, and a step toward the
Tower of Mastery. The Clan of Embers', Ljosalfar's and Luchuirp's palaces give its two manas; the
others take a deposit, a trade or a conquest.

**AI: Directed.** Since 2026-12-23 its spell resistance is worth a little against rivals with casters (`code_effects::spell_resistance_value`); it is also built as a piece of
the Tower of Mastery by a civilization that has the Tower for its goal and counts it among the
two lesser towers nearest to it (docs/AI.md, "Victory pursuit": `victory::tower_state`,
`victory::production`), in one of its best production cities, its technology researched first.
A captured tower is destroyed.

### Tower of Divination (`BUILDING_TOWER_OF_DIVINATION`)
*National wonder, Tower of Mastery piece · 800 hammers · Divination; three of Law, Sun, Spirit,
and Mind mana in the city · every civilization · never captured*

**What it does.** One free technology when completed; one of the four lesser towers, of which the
Tower of Mastery needs any two. It needs three of its four manas, one more than the other towers
(the owner, 2026-12-14: the free technology is the strongest of the four effects).

**Playing it well.** The free tech pays back the 800 hammers when taken late (a technology of
Arcane Lore's price or more). No palace gives its three manas: the Bannor, Kuriotates and Malakim
start with two, everyone else with one or none.

**AI: Directed.** The generic value reads the free technology (the mean research left on those it can
learn now, over the horizon: `valuation::free_tech_points`), so a city can build it for that alone.
It is also built for the Tower of Mastery when it is one of the two nearest. Needing three spheres,
it is the last the AI picks for that unless its deposits favor it.

### Tower of Mastery (`BUILDING_TOWER_OF_MASTERY`)
*National wonder, lifeboat wonder · 1200 hammers · Arcane Lore, two of the four lesser towers ·
every civilization · never captured*

**What it does.** Since 2026-12-06 it wins nothing (docs/ARMAGEDDON_ENDING.md: there is no Tower
of Mastery victory). Its completion raises the Armageddon counter by 20, and its city is a
lifeboat once the counter reaches 100. Since 2026-12-13 it gives its owner one of every mana
sphere (the 17 with a node, not Ice), lost with the Tower. Since
2026-12-27 it is a Ritual: everyone sees it coming, no gold hurries it, and done late it puts the
ending's timer back up (docs/ARMAGEDDON_ENDING.md, "Seen coming, and time to answer").

**Playing it well.** A magic empire's lifeboat: any two lesser towers (two manas of a tower's
four, three for Divination; 800 hammers each) and 1200 hammers for this one in the best city
(until 2026-12-13: all four towers, sixteen manas, 3200 and 4000 hammers, Strength of Will). It brings Armageddon 20 points nearer; build it when you can
hold its city through the ending's timer.

**AI: Directed.** Value 0 from the generic fields (neither the lifeboat flag nor the free mana is
read). It is the goal of a civilization that prepares a lifeboat of its own when its estimate
fits the turns left (docs/AI.md, "Victory pursuit": `victory::tower_eta`): the towers' techs
researched before anything else, its two lesser towers in the best cities, the Tower of Mastery in
one city with production emphasized, its city guarded. In 24 Quick games under the rules of
2026-12-14, 8 of 144 civilizations tried and 1 built it (turn 175) and held it when the timer
ran out (with four lesser towers of one sphere and 300 hammers each: 10 and 4). Once the counter reaches 100, its city is a lifeboat like any other for `ending.rs`.

### Tower of Necromancy (`BUILDING_TOWER_OF_NECROMANCY`)
*National wonder, Tower of Mastery piece · 800 hammers · Necromancy; two of Chaos, Death, Entropy,
and Shadow mana in the city · every civilization · never captured*

**What it does.** Provides one Death mana, and every undead unit of its owner, existing and new,
gets Strong (+10 attack and defense). One of the four lesser towers. (Its help also promises five
more skeletons; no rule in this game limits skeletons, so that line does nothing.)

**Playing it well.** For an undead army (the Sheaim, the Calabim, death casters): +10 on every
skeleton and spectre adds up.

**AI: Directed.** Value 0 from the generic fields; since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: Strong for our undead (now and later). Also built as a piece of the Tower of Mastery (as the Tower of Alteration).

### Tower of the Elements (`BUILDING_TOWER_OF_THE_ELEMENTS`)
*National wonder, Tower of Mastery piece · 800 hammers · Elementalism; two of Earth, Fire, Air,
and Water mana in the city · every civilization · never captured*

**What it does.** When completed, an Air, an Earth, a Fire and a Water Elemental appear in the
city, permanent and Held (since 2026-12-14; one of the four at random before), and every
elemental of its owner, existing and new, gets Strong (+10 attack and defense). One of the four
lesser towers.

**Playing it well.** Four tier-4 defenders that never leave make its city the hardest of yours
to take: build it in the city that will hold the Tower of Mastery, or in the one the enemy
wants. The guardians are not replaced when killed. For an elementalist, stronger summoned
elementals besides.

**AI: Directed.** Value 0 from the generic fields; since 2026-10-27 `code_effects.rs` values the effect the rules give it in code: Strong for our elementals (now and later) and its four free elementals (`Effect::FreeUnits`; one until 2026-12-14). The guardians join no stack, escort, or operation (2026-12-23). Also built as a piece of the Tower of Mastery (as the Tower of Alteration).

### Winter Palace (`BUILDING_WINTER_PALACE`)
*National wonder · 800 hammers (double speed with Marble) · Code of Laws, 12 cities · a city without
a palace or the Summer Palace · every civilization · never captured*

**What it does.** A third government centre (see the Summer Palace) and +10 culture.

**Playing it well.** For a very large empire: put it at the far end from the capital and the Summer
Palace.

**AI: Valued.** The 10 culture and the maintenance it ends in all our cities, as the Summer Palace.

## Buildings no city can build (palaces, granted and spell-made)

### Academy (`BUILDING_ACADEMY`)
*Granted building · no hammer cost · made by a Great Sage · every civilization*

**What it does.** +50% research and +4 culture in the city. A Great Sage in a city can spend
itself to found one there (it is one of the Sage's forced buildings).

**Playing it well.** A Great Sage turned into an Academy in the capital or the Great Library city is
a permanent +50% research; early in the game it is often worth more than the one technology a
lightbulb gives. Pair it with the Library, the Crown of Akharien and Sage specialists.

**AI: Directed.** `units::academy`: a Great Sage founds one in the city of ours where it adds the most
research (one in peril aside), when that over the turns left (100 at most at Normal speed, at today's
rate) is more than his lightbulb gives; otherwise he lightbulbs. An Academy always survives conquest.

### Altar of the Luonnotar (`BUILDING_ALTAR_OF_THE_LUONNOTAR`)
*Altar stage 1 of 3 · made by a Great Prophet · good and neutral civilizations · one per player ·
never captured*

**What it does.** The first stage of the Altar of the Luonnotar (a lifeboat wonder since 2026-12-06, no longer a victory): a Great Prophet spends
itself to found it in a city. +2 culture, a Priest slot, +2 experience for new disciple units. A
later stage, built by another Great Prophet in the same city, replaces it, and once a later stage
exists the earlier ones can no longer be built.

**Playing it well.** Only worth starting if you mean to finish: two Great Prophets and the final
1200 hammers. Choose the city once (a high-production temple city that is safe), because each
stage needs the one before in the same city. The stages themselves give modest culture and
happiness along the way.

**AI: Directed.** A Great Prophet of a civilization that prepares a lifeboat of its own makes it
in the capital (with no way there, in the next best city) before anything else it could do (`victory::altar_work`, `units::great_person`;
docs/AI.md, "Victory pursuit"). In 24 Quick games 20 of 144 civilizations made it.

### Altar of the Luonnotar (consecrated) (`BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED`)
*Altar stage 2 of 3 · made by a Great Prophet · Priesthood, the first altar in the city*

**What it does.** Replaces the first altar: +5 culture, +2 happiness in all cities, +1 hammer from
Priests and Great Prophets in all cities, two Priest slots, +8 experience for new disciples, a Great
Prophet point, and Blessed (+10 holy attack and defense, +20% against demons, lost in combat) for units trained
in or entering the city. It is what the final altar needs. (Until 2026-12-13 it was the fourth of
seven stages; the Anointed, Blessed, Divine and Exalted stages are gone.) **Playing it well.** The
second and last prophet: from here it is Righteousness and 1200 hammers, and the altar already pays
in happiness and Blessed troops.

**AI: Directed.** As the Altar of the Luonnotar: the next Great Prophet makes it where the Altar
stands, once Priesthood is known. In 24 Quick games 4 of the 20 civilizations with the Altar
got that second prophet.

### Code of Junil (`BUILDING_CODE_OF_JUNIL`)
*Shrine of the Order (world wonder) · made by a Great Prophet in the Order's holy city · every
civilization*

**What it does.** +1 gold for every city in the world that has the Order, a free Law mana, two
Priest slots and a Merchant slot, +4 culture, and 2 Great Engineer points; it spreads the
Order from its city.

**Playing it well.** Every shrine is the main payoff of founding a religion: the gold grows with
every city the religion reaches, at home and abroad, so spread it with missionaries everywhere,
including to neighbours. Settle the first Great Prophet in the holy city for it, rather than for a
lightbulb.

**AI: Directed.** `units::great_person_build` sends a Great Prophet of ours to a holy city of ours
it can reach within 20 turns and founds the shrine there, before any lightbulb (docs/AI.md: 65
shrines in 24 full games, none before the rule). The AI takes any shrine it can construct; what
the shrine yields is not weighed. Missionaries spread the state religion in our own cities
(`units::missionary`), and abroad once its holy city is ours with the shrine
(`units::abroad_religion`, since `e7e43789`), where the shrine's gold grows.

### Dancing Bear (`BUILDING_DANCING_BEAR`)
*Animal building · made by a Bear or Polar Bear (captured, or a Bear trained at a Beast Market) · every civilization · a quarter of
captures keep it*

**What it does.** +1 happiness and +3 culture; one of the five buildings the Grand Menagerie
needs. Unlike the other animal cages it needs no Carnival.

**Playing it well.** Walk a bear home and settle it into a city: a cheap happiness, and a step to
the Grand Menagerie, whose entry says where the animals come from.

**AI: Directed.** At peace, with no war in preparation, an animal standing in a city whose garrison
can spare it becomes the building (`units::cage_beasts`), one a city and turn. The AI walks no animal
to a city for it.

### Demonic Citizens (`BUILDING_DEMONIC_CITIZENS`)
*Marker building · given to every Infernal city · never captured*

**What it does.** Every city the Infernals found or take gets it (with an Elder Council, Training
Yard, Obsidian Gate, Forge and Mage Guild), an outpost only when it is raised to a city: no unhappiness, and population causes no
unhealthiness. Fires and Earthquakes never destroy it. A city that passes to another civilization loses it, in peace too.

**Playing it well.** It is why Infernal cities ignore happiness and health: grow them as far as
food allows.

**AI: Not an AI choice.** The rules place it; the AI has nothing to decide.

### Dies Diei (`BUILDING_DIES_DIEI`)
*Shrine of the Empyrean (world wonder) · made by a Great Prophet in the Empyrean's holy city*

**What it does.** As the Code of Junil, for the Empyrean: +1 gold per Empyrean city in the world,
Sun mana, a Priest and a Sage slot, +2 experience for new disciples; it also reveals all
invisible units within its owner's borders.

**Playing it well.** Besides the gold, it exposes invisible enemies inside your borders.

**AI: Directed.** As the Code of Junil; seeing invisible units is not used by any AI logic beyond
what the units see.

### Dwarf Cage (`BUILDING_DWARF_CAGE`)
*Freak-show cage · made by a Balseraph slave with the Dwarf race · Balseraphs*

**What it does.** A Balseraph slave of dwarven race in one of their cities can be added to the
Freak Show (Add to Freak Show), which consumes it: +1 happiness, +1 culture and a Great Bard point
in that city, once per city.

**Playing it well.** Turn surplus slaves into permanent happiness and culture, one cage of each race
per city; keep the slaves you need as workers.

**AI: Partial.** The spell is an ability, valued by FfH's terms (`casting::ffh_value`): the cage's
full building value plus its `ai_weight` of 30, and the sacrifice costs nothing because a slave has
no attack. So any Balseraph slave that ends its turn in one of their cities without that cage casts
it; nothing weighs the worker lost, and no code brings slaves to a city for it.

### Dwarven Vault (`BUILDING_DWARVEN_VAULT`)
*Khazad vault level · set by the rules each turn · Khazad · never captured*

**What it does.** Every turn each Khazad city gets the vault level matching the treasury's gold per
city: under 50 Empty (-2 happiness), 50-99 Low (-1), 100-149 this plain Vault (no
effect), 150-199 Stocked (+1), 200-299 Abundant (+2 and +10% hammers), 300-499 Full (+2 and +25%
hammers), 500 or more Overflowing (+3, +40% hammers and +25% great people). A city that passes to
another civilization, in peace too, loses it.

**Playing it well.** The Khazad want a fat treasury: keep the gold per city high (fewer, larger
cities help), spend in bursts, and plan expansion knowing each new city dilutes it.

**AI: Directed.** The rules set the level; the AI saves toward the highest level that repays the
missing gold within 30 turns (15 at war), and its spending leaves the current level's gold
(`civs/khazad.rs`; docs/AI.md, "Khazad").

### Dwarven Vault (Abundant) (`BUILDING_DWARVEN_VAULT_ABUNDANT`)
*Khazad vault level · 200-299 gold per city*

**What it does.** As the Dwarven Vault: +2 happiness and +10% hammers in every Khazad city.
**Playing it well.** A good level to hold in the mid-game.

**AI: Directed.** As the Dwarven Vault.

### Dwarven Vault (Empty) (`BUILDING_DWARVEN_VAULT_EMPTY`)
*Khazad vault level · under 50 gold per city*

**What it does.** As the Dwarven Vault: -2 happiness in every Khazad city. **Playing it well.**
Avoid it: an empty treasury costs every city two citizens' worth of happiness.

**AI: Directed.** As the Dwarven Vault.

### Dwarven Vault (Full) (`BUILDING_DWARVEN_VAULT_FULL`)
*Khazad vault level · 300-499 gold per city*

**What it does.** As the Dwarven Vault: +2 happiness and +25% hammers in every Khazad city.
**Playing it well.** A rich small empire lives here.

**AI: Directed.** As the Dwarven Vault.

### Dwarven Vault (Low) (`BUILDING_DWARVEN_VAULT_LOW`)
*Khazad vault level · 50-99 gold per city*

**What it does.** As the Dwarven Vault: -1 happiness in every Khazad city. **Playing it well.**
Climb out of it before growing the cities.

**AI: Directed.** As the Dwarven Vault.

### Dwarven Vault (Overflowing) (`BUILDING_DWARVEN_VAULT_OVERFLOWING`)
*Khazad vault level · 500+ gold per city*

**What it does.** As the Dwarven Vault: +3 happiness, +40% hammers and +25% great people in every
Khazad city. **Playing it well.** The top level; worth reaching with a few cities and a big
treasury.

**AI: Directed.** As the Dwarven Vault.

### Dwarven Vault (Stocked) (`BUILDING_DWARVEN_VAULT_STOCKED`)
*Khazad vault level · 150-199 gold per city*

**What it does.** As the Dwarven Vault: +1 happiness in every Khazad city. **Playing it well.**
The first positive level.

**AI: Directed.** As the Dwarven Vault.

### Elf Cage (`BUILDING_ELF_CAGE`)
*Freak-show cage · made by a Balseraph slave with the Elf or Dark Elf race · Balseraphs*

**What it does.** As the Dwarf Cage, for an elven or dark elven slave (two spells make it): +1
happiness, +1 culture, a Great Bard point. **Playing it well.** As the Dwarf Cage.

**AI: Partial.** As the Dwarf Cage.

### Freak Show (`BUILDING_FREAK_SHOW`)
*Balseraph unique building · made by a Freak · Balseraphs · never captured*

**What it does.** +1 happiness, +2 culture and a Great Bard point. A Freak (a Balseraph unit, 60
hammers, Festivals, 30 ATK, 30 DEF) in one of their cities can spend itself to found it.

**Playing it well.** A cheap happiness and culture source for every Balseraph city: a Freak costs
60 hammers, less than most buildings with the same effect.

**AI: Directed.** `civs/balseraphs.rs`: at peace, an unthreatened city without a show trains a
Freak for it, one city at a time (`show_freak`), and a Freak its city's garrison can spare builds
the show (`freak_show`).

### Gorilla Cage (`BUILDING_GORILLA_CAGE`)
*Animal building · made by a captured Gorilla in a city with a Carnival*

**What it does.** As the Dancing Bear, for a gorilla, and it needs a Carnival in the city: +1
happiness, +3 culture; part of the Grand Menagerie. **Playing it well.** As the Dancing Bear.

**AI: Directed.** As the Dancing Bear.

### Hope (`BUILDING_HOPE`)
*Spell-made building · cast by a Spirit II caster in the city (Hope) · lost when no caster there
knows it · never captured*

**What it does.** +1 happiness and +4 culture, and Courage (immune to fear, faster healing on its
plot) for units trained in or entering the city. The building disappears when no unit in the city
knows Hope.

**Playing it well.** Park a Spirit caster in a city at its happiness cap or a new city that needs
culture; it is a free temple for as long as the caster stays.

**AI: Directed.** `magic.rs` has a rule for city spells: a caster in our city casts it at the end of
the turn for a quarter of its building value (`magic::turn_value`: here the happiness, the culture
and Courage for the units trained there), casters are sent to our cities lacking it when that quarter is worth 15 or
more (`magic::caster_target`), and a caster that alone keeps it stays unless twice as much waits
elsewhere (`magic::upkeep_value`).

### Human Cage (`BUILDING_HUMAN_CAGE`)
*Freak-show cage · made by a Balseraph slave with no race*

**What it does.** As the Dwarf Cage, for a human slave (one with no racial promotion): +1
happiness, +1 culture, a Great Bard point. **Playing it well.** As the Dwarf Cage.

**AI: Partial.** As the Dwarf Cage.

### Inspiration (`BUILDING_INSPIRATION`)
*Spell-made building · cast by a Mind I caster with Channeling I (Inspiration) · lost when no caster
there knows it · never captured*

**What it does.** +2 research and a Great Sage point while a caster that knows Inspiration stays
in the city.

**Playing it well.** Cheap research from an early adept with Mind mana, best in the capital or a
Sage city; leave the adept there in peacetime.

**AI: Directed.** As Hope: valued at a quarter of its research and GPP, which brings a Mind caster
to a city lacking it and keeps it there; without the keep rule casters recast Inspiration a hundred
times a game (docs/AI.md, "Spellcasting").

### Lion Cage (`BUILDING_LION_CAGE`)
*Animal building · made by a Lion or Lion Pride (captured, or a Lion trained at a Beast Market) in a city with a Carnival*

**What it does.** As the Gorilla Cage, for a lion. **Playing it well.** As the Dancing Bear.

**AI: Directed.** As the Dancing Bear.

### Nox Noctis (`BUILDING_NOX_NOCTIS`)
*Shrine of the Council of Esus (world wonder) · made by a Great Prophet or Great Merchant in the
Council's holy city*

**What it does.** As the Code of Junil, for the Council of Esus: +1 gold per Esus city, Shadow mana,
a Bard and a Merchant slot, +2 experience for new recon units; all its owner's
units have Ambush when they attack inside its borders (docs/ENGAGEMENTS.md, "Ambush").

**Playing it well.** Fight invaders on your own land and attack first: in every battle two enemy units swap places.
It does nothing for a city that waits to be attacked.

**AI: Directed.** As the Code of Junil (a Great Merchant may found it too); the battle forecasts count the
swap.

### Orc Cage (`BUILDING_ORC_CAGE`)
*Freak-show cage · made by a Balseraph slave with the Orc race*

**What it does.** As the Dwarf Cage, for an orcish slave. **Playing it well.** As the Dwarf Cage.

**AI: Partial.** As the Dwarf Cage.

### Song of Autumn (`BUILDING_SONG_OF_AUTUMN`)
*Shrine of the Fellowship of Leaves (world wonder) · made by a Great Prophet or Great Bard in the
Fellowship's holy city*

**What it does.** As the Code of Junil, for the Fellowship of Leaves: +1 gold per Leaves city,
Nature mana, two Priest slots and a Bard slot, +4 culture, 2 Great Bard points.

**Playing it well.** The elves' natural shrine; the Nature mana also opens Treetop Defense.

**AI: Directed.** As the Code of Junil (a Great Bard may found it too, unless a bid for the culture
lifeboat sends it to perform a great work first: `victory::great_work`).

### Spider Pen (`BUILDING_SPIDER_PEN`)
*Animal building · made by a captured Giant Spider · Animal Handling*

**What it does.** Provides one Silk (a happiness resource).

**Playing it well.** A captured spider is a permanent luxury, but only a Satyr's Mesmerize Animal can
catch one (see the Grand Menagerie).

**AI: Unused.** `units::cage_beasts` builds only the animal buildings with happiness or culture.

### Stigmata on the Unborn (`BUILDING_STIGMATA_ON_THE_UNBORN`)
*Shrine of the Ashen Veil (world wonder) · made by a Great Prophet or Great Sage in the Veil's
holy city*

**What it does.** As the Code of Junil, for the Ashen Veil, but its religion commerce is +1 research
per Veil city; Entropy mana, two Priest slots and a Sage slot, +4 culture; units trained in its city
get Stigmata (+1% combat strength for every 2 points of the Armageddon Counter); while it stands the
Armageddon Counter is 5 higher.

**Playing it well.** For the Veil's evil empire: research from every Veil city and units that grow
stronger as the world ends.

**AI: Directed.** As the Code of Junil (a Great Sage may found it too); the Stigmata
promotion counts only in the building's generic value (`production::free_promotion_points`), and the
counter is not weighed.

### Tablets of Bambur (`BUILDING_TABLETS_OF_BAMBUR`)
*Shrine of the Runes of Kilmorph (world wonder) · made by a Great Prophet in the Runes' holy city*

**What it does.** As the Code of Junil, for the Runes of Kilmorph: +1 gold per Kilmorph city, Earth
mana, two Priest slots and an Engineer slot, +4 culture, 2 Great Engineer points.

**Playing it well.** The dwarves' shrine; Earth mana adds Wall of Stone and Stoneskin.

**AI: Directed.** As the Code of Junil.

### The Dragon's Hoard (`BUILDING_THE_DRAGONS_HORDE`)
*World wonder, equipment · no hammer cost · placed in the barbarian city that trains Acheron ·
favourite of Jonas Endain and Sheelba (moot: no city can build it)*

**What it does.** When a barbarian city trains Acheron the Red Dragon, the Hoard appears there. In a
barbarian city it spawns a Disciple of Acheron (a Son of the Inferno once they have Sorcery) on a
turn with a chance equal to the difficulty's lair spawn rate. For a civilization that takes the city
(it always survives capture): +4 gold, +8 culture, Gems and Gold resources, and Enchanted Blade
(+20% attack, defense and magic defense for melee) for units trained in or entering the city. It is
equipment, like the Crown of Akharien.

**Playing it well.** Killing Acheron and taking his city is one of the big prizes of the
mid-game: two luxuries, gold and an Enchanted Blade barracks. Bring a strong stack; the spawned
disciples defend it.

**AI: Not an AI choice.** The rules place it. An AI gets it by taking the city, which its
campaigns value like any wonder city (+300 a world wonder in `campaign.rs`; barbarian cities near
ours are targets); the AI cannot take it out of the building, and a carrier drops it in its first
own city.

### The Necronomicon (`BUILDING_THE_NECRONOMICON`)
*Shrine of the Octopus Overlords (world wonder) · made by a Great Prophet in the Overlords' holy
city*

**What it does.** As the Code of Junil, for the Octopus Overlords: +1 gold per Overlords city,
Water mana, two Priest slots and a Sage slot, +4 culture, 2 Great Prophet points; while it stands
the Armageddon Counter is 3 higher.

**Playing it well.** As the other shrines: spread the Overlords to collect the gold.

**AI: Directed.** As the Code of Junil.

### Tiger Cage (`BUILDING_TIGER_CAGE`)
*Animal building · made by a Tiger (captured, summoned, or trained at a Beast Market) in a city with a Carnival*

**What it does.** As the Gorilla Cage, for a tiger. **Playing it well.** As the Dancing Bear.

**AI: Directed.** As the Dancing Bear.

### Unyielding Order (`BUILDING_UNYIELDING_ORDER`)
*Spell-made building · cast by an Order caster with Channeling III and Divine (Unyielding Order) ·
lost when no caster there knows it · never captured*

**What it does.** The cast ends the city's resistance (occupation) and its hurry anger at once; the
building then gives no unhappiness at all, and -100% maintenance while
the caster stays.

**Playing it well.** The Order's tool for a freshly conquered city: no resistance, no unhappiness,
no upkeep while the priest stands there. Bring the high priest behind the army.

**AI: Partial.** As Hope (`magic::turn_value`, `caster_target`, `upkeep_value`): the value reads
the end of unhappiness and the maintenance saving, so the caster goes to a big angry city; once it
stands, it is worth what the city would lose without it. The end of resistance is not read, so the
caster is not brought to a city for it.

### Wall of Stone (`BUILDING_WALL_OF_STONE`)
*Spell-made building · cast by an Earth I caster with Channeling I (Wall of Stone) · lost when no
caster there knows it · never captured*

**What it does.** +25% city defense, -25% damage from bombardment to the city's guards and soldiers,
and Wall Guards for the city (docs/SIEGES.md), while a caster that knows it stays in the city.

**Playing it well.** An instant wall for a threatened city: send an Earth adept in before the
siege and keep it there for as long as the wall should stand.

**AI: Valued.** A quarter of its building value (`production::building_value`): the guard upgrade to
Wall Guards (35 a rank for each guard place, double in an exposed city) and the defense, which counts
six times over with enemies in sight within three tiles (`magic::city_spell_threat`). In a city
without Walls that is well over 15, so `magic::caster_target` sends an Earth caster there and it
stays; in a city that already has Wall Guards only the defense counts (3, or 18 under threat).

### Wolf Pen (`BUILDING_WOLF_PEN`)
*Animal building · made by a captured Wolf or Wolf Pack in a city with a Carnival*

**What it does.** As the Gorilla Cage, for a wolf, but only +2 culture (no happiness).
**Playing it well.** As the Dancing Bear.

**AI: Directed.** As the Dancing Bear.

## Projects and rituals

The 21 world rituals (`PROJECT_RITUAL_<NAME>`, since 2026-11-11) are entries of
[spells.md](spells.md#world-spells), under the world spells they cast (the Luchuirp's Upgrade,
which casts none, included).

### Ascension (`PROJECT_ASCENSION`)
*Illian ritual, one per game · 1650 hammers · Religious Law, Mithril Working, or Sorcery*

**What it does.** Auric Ascended (300 ATK, 300 DEF, 330 MAG and 300 cold damage, 3 moves, flying, the
Avatar promotion) joins the builder in this city, the Armageddon counter rises by 20, and
the Endless Winter begins (docs/ARMAGEDDON_ENDING.md): if Auric is alive and the builder holds this city
when Armageddon's timer runs out, the builder alone wins. Everyone is told and sees the city. The
strongest rival (a random roll plus rank, humans first; never the builder's vassal, master, or fellow
vassal, nor a crusade's Host) receives the Godslayer, the one weapon made to kill him: an AI at its
capital, a human on a random empty land tile through the Godslayer event (`ev_ascension`). Done late
it puts the ending's timer back up.

**Playing it well.** Build it in a city that is hard to reach and well walled, with the garrison ready
first: once the timer runs every rival comes for it. Auric is worth more alive at the end than any
city he takes before it.

**AI: Directed.** `civs/illians.rs` (`ritual`) builds it before any other ritual, while broke too, when it
can win and the city finishes it 15 turns before the end the AI counts on (`ascension_pays`). The others
make its city their first target after 100 (`ending.rs`). A Tolerant leader's captured Illian city never
builds it.

### Bane Divine (`PROJECT_BANE_DIVINE`)
*Ritual, one per game · 10000 hammers (double speed with Death or Entropy mana) · Malevolent Designs, Armageddon counter 70+*

**What it does.** Kills every disciple unit in the world, the builder's own included
(`ev_project_built`); Immortal units are reborn in their capital instead. It needs an
Armageddon count of 70.

**Playing it well.** A weapon of an evil empire against religious ones: every unit of the Disciple
combat type dies at once (missionaries, priests, Crusaders, Paramanders, Druids and the like).
Build it when the enemy's army leans on disciples and yours does not; with Death and Entropy mana
the cost halves.

**AI: Unused.** Excluded from `production::best_project` ("rituals with large side effects: left to
dedicated logic"), and no dedicated logic exists, so it is never built.

### Birthright Regained (`PROJECT_BIRTHRIGHT_REGAINED`)
*Ritual, one per game · 700 hammers · Omniscience · only after its builder has completed its world ritual*

**What it does.** Since world spells became repeatable rituals (2026-11-11, docs/CARDS.md, "World rituals"), it undoes one doubling of the cost of the builder's world ritual (`Player::world_ritual_refunds`; FFH2 let the world spell be cast again). The rules refuse it until the builder has completed its world ritual at least once, net of refunds (`ffh_core::ffh::world_rituals::create_refusal`).

**Playing it well.** Worth it for a civilization that repeats its world ritual (Frozen Passage, The Cull, Rally, Raging Seas, Warcry, Into the Mist): after several completions one doubling is hundreds of hammers.

**AI: Partial.** `production::best_project` takes it, in a city with no building left to build, when it
takes more hammers off the next world ritual than it costs (from the fourth completion of a ritual of 100)
and the ritual still has a use (`world_rituals::civ_gate`). Later completions it makes cheaper are not counted.

### Blood of the Phoenix (`PROJECT_BLOOD_OF_THE_PHOENIX`)
*Ritual, one per game · 1000 hammers (double speed with Life mana) · Divine Essence*

**What it does.** Gives the Immortal promotion to every living unit the builder has at that moment, city guards aside:
each comes back once at the capital after being killed (not when it is used up by its own order,
disbanded, lost to an event's choice, or deserts).

**Playing it well.** Build it with the largest army you will have, right before the decisive war:
every unit gets a second life. Units trained after it get nothing.

**AI: Partial.** Built only through `production::best_project`, in a city with no building left to
build, within 40 turns, and when the living units without the promotion cost twice its hammers or more. It
does not wait for a war.

### Hyborem's Contract (`PROJECT_HYBOREMS_CONTRACT`)
*Ritual, one in the world · 800 hammers · Infernal Pact, the Ashen Veil as state religion, the Infernals alive · not for the Infernals or the Sheaim*

**What it does.** Its builder takes the demonic side of the Armageddon ending for good (2026-12-06, docs/ARMAGEDDON_ENDING.md): when the timer runs out it can win only the demonic victory, never the mortal one (Conquest stays open to it), and it can raze its own cities. It cannot be captured or undone. It is refused in a game without the Armageddon counter, where that ending never comes.

**Playing it well.** For a Veil civilization that cannot hope to hold a lifeboat: it changes the ending from taking a lifeboat to razing the mortals' lifeboats alongside the Infernals.

**AI: Directed.** `grand_plan::contract` builds it in the most productive city of a civilization on
the way to Doom that can still win only the mortal way and holds no lifeboat. It has no `ai_weight`,
so `production::best_project` never takes it. `ending.rs` plays a civilization that has completed it
as the demonic side.

### The Raising of Carcosa (`PROJECT_RAISING_OF_CARCOSA`)
*Ritual, one in the world · 1200 hammers · Mind Stapling, the Octopus Overlords as state religion, 2 corrupted seals in the world · not for a vassal or who wins only the demonic way*

**What it does.** Carcosa rises as its builder's city, with 4 Stygian Guards and 2 more for each corrupted seal after
the second (2027-01-02, docs/ARMAGEDDON_ENDING.md): a lifeboat once Armageddon begins. Armageddon does not raise it for
the Infernals then. Not once Carcosa has risen. It leaves the Armageddon counter as it is.

**Playing it well.** It counts the world's corrupted seals, so another cult may use yours. Carcosa rises far from
every capital and everyone sees where: have an army, or a fleet, on its way.

**AI: Directed.** `grand_plan::raise_carcosa` builds it as soon as it can, in the most productive city, at peace.

### Elegy of the Sheaim (`PROJECT_ELEGY_OF_THE_SHEAIM`)
*Sheaim ritual, repeatable · 600 hammers · Way of the Wicked · +5 to the Armageddon counter*

**What it does.** Raises the Armageddon counter by 5, each time it is built. Not once Armageddon has
begun, nor in a game without the counter: nothing moves it then.

**Playing it well.** The Sheaim gain from a high counter (their Planar Gates call more creatures, and
the counter's events hurt others), so they build it repeatedly in a spare city, watching the
thresholds' disasters.

**AI: Directed.** `civs/sheaim.rs` builds it once a game in the most productive city, at peace,
in no danger of falling and within 30 turns (`own::first_ritual`); `ai_weight` 0 keeps it from
`production::best_project`.

### Genesis (`PROJECT_GENESIS`)
*Ritual, one per game · 1250 hammers (double speed with Nature mana) · Commune with Nature · not for the Illians*

**What it does.** Warms all the builder's land by one step (`cf_genesis`): snow to tundra, tundra to
plains, desert and burning sands to plains, plains, fields of perdition and broken lands to
grassland; unimproved original grassland grows forest; plot counters drop by 100 (hell terrain
recedes).

**Playing it well.** Big for an empire on poor land or one spoiled by the Armageddon's hell terrain:
every desert and tundra tile becomes farmable. Build it once the land is claimed, with Nature mana;
note that it plants forest on unimproved grassland.

**AI: Valued.** By the yields the warming adds to the land our cities can work
(`production::genesis_gain`), when a city has no building left to build. The forests are not valued.

### Glory Everlasting (`PROJECT_GLORY_EVERLASTING`)
*Ritual, one per game · 10000 hammers (double speed with Law or Life mana) · Righteousness, Armageddon counter 70+*

**What it does.** Kills every unit in the world with the Demon or the Undead promotion, the
builder's own included (`ev_project_built`); Immortal units, such as Hyborem, are reborn in their
capital instead.

**Playing it well.** A good empire's answer to the Infernal, the Sheaim's summons and undead armies:
build it when the enemy's army is mostly demons and undead, and yours is not.

**AI: Unused.** Excluded from `production::best_project` with the other dangerous rituals; no other
logic builds it.

### Hallowing of the Elohim (`PROJECT_HALLOWING_OF_THE_ELOHIM`)
*Elohim ritual, repeatable · 600 hammers · Way of the Wise · -5 to the Armageddon counter*

**What it does.** Lowers the Armageddon counter by 5 each time (it needs a counter of at least 1, and
cannot be built once Armageddon has begun, when nothing moves the counter).

**Playing it well.** The Elohim's way to hold back the Armageddon: keep a spare city on it when the
counter approaches a threshold you want to avoid.

**AI: Directed.** `civs/elohim.rs` builds it once a game, as the Sheaim their Elegy
(`own::first_ritual`).

### Nature's Revolt (`PROJECT_NATURES_REVOLT`)
*Ritual, one per game · 1000 hammers (double speed with Nature mana) · Animal Handling*

**What it does.** Every barbarian Worker becomes three Wolves, each Goblin, Scout, or Warrior three
Lions, each Lizardman or Hunter three Tigers, and each Axeman three Bears, where it stands, and every animal in the world gets Heroic Defense I
and II and Heroic Strength I and II, +20 attack and +20 defense in all (`ev_natures_revolt`).

**Playing it well.** A disruptive ritual: it floods the world with strong animals, which hurts
whoever has the most exposed land and the weakest army. Build it when your own army is strong and
your rivals are spread thin; every animal of every player gets the promotions, yours included.

**AI: Unused.** `ai_weight` 0: `production::best_project` never takes it.

### Pact of the Nilhorn (`PROJECT_PACT_OF_THE_NILHORN`)
*Ritual, one per game · 500 hammers · Cartography*

**What it does.** Three Hill Giants (70 ATK, 70 DEF, 90 HP, bombard 15, Sentry, 10 experience),
named Larry, Curly and Moe, join the builder in the city.

**Playing it well.** Cheap and early: three units of 70 ATK at Cartography are an early war party. Build it in a good
production city before anyone else does.

**AI: Directed.** At peace with the army short of units, a city that completes it within 20 turns
builds it as army units, when the giants are at least as much strength for the hammers as the attacker it
would train (`production::nilhorn_pact`); also through `production::best_project`, when a city has no
building left with a positive value. The giants serve in the army as siege units
(`units::beasts_off_animal_ai`).

### Purge the Unfaithful (`PROJECT_PURGE_THE_UNFAITHFUL`)
*Ritual, one per game · 350 hammers · Priesthood, a state religion · +3 to the Armageddon counter*

**What it does.** Removes every religion but the state religion (holy cities excepted) and their
buildings from the builder's cities; each city falls into disorder for a turn per religion
removed plus one more half the time, one less for an Order state, so even a city that loses
nothing can riot for a turn (`ev_purge_the_unfaithful`). The disorder is an occupation timer, added
to one a conquered city has already, and a turn longer in the city that completes the ritual, whose turn uses that one: the
city keeps only its innermost borders until it ends.

**Playing it well.** For a theocracy whose cities hold rival religions that cost happiness. Expect a turn or two of disorder everywhere; with only the state
religion present it buys nothing but the riots.

**AI: Unused.** Excluded from `production::best_project`; nothing else builds it.

### Rites of Oghma (`PROJECT_RITES_OF_OGHMA`)
*Ritual, one per game · 2500 hammers (double speed with Metamagic mana) · Strength of Will*

**What it does.** Places new mana deposits on random free plots of the world, each of a random
sphere (7 on a standard map; 4 on a duel map, up to 10 on a huge one) (`cf_add_bonus`).

**Playing it well.** For an arcane empire short of mana types: each type is one more sphere its
casters can choose, and the towers ask for two or three of their own. A deposit counts for whoever's
borders hold it once its owner knows the sphere's technology, with nothing to build
(docs/PORTING.md, "Mana needs no node"), so the rite pays the empire with the most land.

**AI: Unused.** `ai_weight` 0: `production::best_project` never takes it.

### Samhain (`PROJECT_SAMHAIN`)
*Illian ritual, one per game · 200 hammers · no tech*

**What it does.** Its builder starts a golden age of the normal length (since 2026-12-28), every one of
its cities gets 20 turns of +1 happiness, and barbarian frostlings appear
around the world: (civilizations alive + difficulty index - 5) groups of two Frostlings, a
Frostling Archer and a Frostling Wolf Rider (four groups with six civilizations at Noble), plus the
frostling hero Mokka (`ev_project_built`, `cf_add_unit`).

**Playing it well.** The Illians' first ritual and a cheap one: its golden age pays most with many
worked tiles, and the frostlings harass everyone, the Illians included, so build it when your cities
are grown and defended and your rivals' are not.

**AI: Directed.** `civs/illians.rs` (`ritual`) builds it at peace in one of the two most productive
cities, once there are three, after The White Hand and Stir from Slumber when those can be built; it is excluded from
`production::best_project`.

### Stir from Slumber (`PROJECT_STIR_FROM_SLUMBER`)
*Illian ritual, one per game · 600 hammers · Fanaticism*

**What it does.** Drifa the White Dragon (140 ATK, 140 DEF, 70 cold damage, 90 HP, 3 moves, first
strike, magic immune) joins the builder in the city.

**Playing it well.** The Illians' dragon, and the reason to research Fanaticism early: build it in
the best production city and open the first war with her.

**AI: Directed.** `civs/illians.rs` (`ritual`) builds it in one of the two most productive cities as
soon as the rules allow, when not broke or in danger of falling, and research heads for Fanaticism; it is
excluded from `best_project`. A Tolerant leader's captured Illian city builds it too
(`captured_ritual`), within 60 turns. Drifa plays as an army unit.

### The Deepening (`PROJECT_THE_DEEPENING`)
*Illian ritual, one per game · 600 hammers · Priesthood*

**What it does.** Cools the world for a while (`ev_the_deepening`): about a quarter of the land
plots change for 10 to 89 turns at Normal speed, scaled by the game speed's `growth_percent` (6 to 59
on Quick, 15 to 133 on Epic, 30 to 267 on Marathon): tundra to snow, grassland, marsh and plains to
tundra, desert to plains. A few of them get a Blizzard.

**Playing it well.** Snow and tundra cost every civilization food, while snow gives the Illians 2
food: build it when rivals are growing, ideally with Samhain's frostlings out, to slow everyone but
yourself.

**AI: Directed.** `civs/illians.rs` (`ritual`) builds it at peace in one of the two most productive
cities, the last of the Illian rituals; it is excluded from `production::best_project`, so neither an
Illian AI at war nor a Tolerant leader's captured Illian city builds it.

### The White Hand (`PROJECT_THE_WHITE_HAND`)
*Illian ritual, one per game · 250 hammers · Philosophy*

**What it does.** Three Priests of Winter (50 ATK, 25 DEF, 20 cold damage, Channeling I and II, Ice
I, Medic I and II, Divine), named Dumannios, Riuros and Anagantios, join the builder in the city.
From then on its owner trains Priests of Winter (120 hammers), three at a time, these included.

**Playing it well.** Three medics for 250 hammers, each opening its battles with Chill: they heal
the stacks and move Blizzards. Build it as soon as Philosophy comes, and march them with the army.

**AI: Directed.** `civs/illians.rs` (`ritual`) builds it in one of the two most productive cities as
soon as it can (not when broke or in danger of falling), and research heads for Philosophy first. Measured
before that beeline: built 0.6 a game, but late, at turns 325-372, and the priests then mostly summoned Ice Elementals (before careers, 2026-12-20: they no longer reach Ice II; docs/AI_LOG.md, "Ritual
projects"); it is back under the owner's rule that civilizations use their own mechanics. A Tolerant
leader's captured Illian city builds it too (`captured_ritual`).
