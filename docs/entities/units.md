# Units

Part of the entity inventory: what each entry does, how to play it, and how far the AI uses it. How to read the entries, the AI grades and the AI machinery they cite are in [docs/ENTITIES.md](../ENTITIES.md).

| Section | Entries | Directed | Valued | Partial | Incidental | Unused | Not an AI choice |
|---|---|---|---|---|---|---|---|
| [Settlers, workers and constructs](#settlers-workers-and-constructs) | 12 | 3 | 7 |  | 1 | 1 |  |
| [Melee](#melee) | 39 | 1 | 26 | 5 | 6 |  | 1 |
| [Archery](#archery) | 11 |  | 7 | 1 | 3 |  |  |
| [Mounted](#mounted) | 21 |  | 11 | 7 | 3 |  |  |
| [Recon](#recon) | 24 | 2 | 3 | 18 | 1 |  |  |
| [Siege](#siege) | 4 | 4 |  |  |  |  |  |
| [Arcane](#arcane) | 9 | 5 | 2 |  | 2 |  |  |
| [Disciples](#disciples) | 30 |  | 20 |  | 10 |  |  |
| [Naval](#naval) | 12 | 4 | 3 | 2 | 1 | 2 |  |
| [Beasts](#beasts) | 2 |  | 1 |  |  |  | 1 |
| [Heroes](#heroes) | 47 | 5 | 21 | 11 | 1 |  | 9 |
| [Great people](#great-people) | 7 | 4 |  | 2 |  |  | 1 |
| [Summons](#summons) | 24 |  | 9 | 2 | 8 | 3 | 2 |
| [Equipment](#equipment) | 23 | 1 |  |  | 1 | 2 | 19 |
| [Animals](#animals) | 16 |  |  |  |  |  | 16 |
| [Barbarian, event and special units](#barbarian-event-and-special-units) | 54 | 4 | 1 | 1 | 14 |  | 34 |

**Currency (2026-12-21, `06751890`).** Every header (hammers, sheet, moves, technology, building,
free promotions) was checked against `data/json/units.jsonc`, and the prose and AI text of
every entry were read against the changes to the rules and the AI since `cc57295` (2026-12-10):
careers, commanded summons, the end of the cards great people held, the caster corps, and
research that values limited units. A few unit-specific mechanics in "What it does", ported from
FFH2 and untouched since, were not re-traced to the code. Counts of games were measured on the
dates or in the sections they cite and were not repeated. "Strength" means a ship's or a sea
animal's (their headers' N/N); every land unit has a stat sheet (docs/UNIT_STATS.md).

**What experience buys.** Since 2026-12-20 a land unit's levels buy a career, not FFH2's promotions
(docs/PROMOTIONS.md): a primary at level 2, one of three offers from its unit combat's pool, and a
specialty at level 3. Combat, City Raider, City Garrison, Shock, Cover, Drill, Mobility, Woodsman,
Subdue Animal, and the rest come only free with a unit type, or from a trait, a building, a
spell, or an event. Only arcane units learn spheres: two each, rising with Channeling. Any other unit
with a sphere from birth keeps it at that rank, whatever its Channeling. A type with
`no_promotions` (golems other than Barnaxus, elementals, the Adventurer) chooses nothing. Ships keep the old menu.

## Settlers, workers and constructs

### Bone Golem (`UNIT_BONE_GOLEM`)
*Construct, tier 4 · 360 hammers · HP 90, attack 130, defense 130, 1 move · Religious Law, Fanaticism, a Sculptor's Studio (the Luchuirp Training Yard) and Ivory · Luchuirp only, replaces the Immortal · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Luchuirp Immortal, but trainable: where everyone else must promote a unit to level 6 and upgrade it, the Luchuirp build golems of attack and defense 130 outright: HP 90, two cells of a formation (large), armor 4 and 50% less damage from arcane units. It is immortal (reborn in the capital at 75% damage whenever it dies, as long as a capital stands) and starts with Cannibalize (+10 hit points healed after each win over a living unit) and Golem: immune to death and poison, immune to fear, slow healing (-10 in friendly land, -5 in neutral), and with no unit combat it can never take promotions. Nothing can upgrade into it.

**Playing it well.** Four unkillable golems are the spearhead of a late Luchuirp army: put them in the front row against the strongest squad, accept the loss, and walk them back from the capital. Since they never level, their deaths cost nothing but time; keep Ivory secured, because without it no more can be built. A reborn golem comes back at 75% damage and heals slowly, so it sits out several turns: rotate the four rather than throwing them all in at once.

**AI: Valued.** A Defense and Attack fighter (`production::role_ok`), scored by its attack and defense ratings (`best_unit`), the Ivory and Studio checked by the rules' `city_can_train`; research heads for its techs as the Luchuirp's own content (`civs::own::own_tech`). It fights in the stacks and operations (`military::army`, `campaign.rs`) or garrisons. Immortality is not in its power, nor in the battle forecasts its attacks are decided on (`forecast.rs`), but the rules apply it on their own.

### Caravan (`UNIT_CARAVAN`)
*Civilian, tier 1 · 60 hammers · HP 60, attack 0, defense 30, 1 move · Cartography, no building · this game's, not FFH2's · every civilization*

**What it does.** Carries a trade route (docs/TRADE.md). Trained in any city, it is given one order, Establish route: from the city of ours it stands in to a destination its owner chooses (and, on a foreign route, each caravan's cargo: one copy of a resource of the owner). It then travels by itself and takes no orders; the route starts to pay when it arrives, and a second caravan forms in the origin, so every route has two, each paying while it lives. A caravan cannot attack, gains no experience, has no upkeep and is no army unit; killing one is an act of war (unless the killer's nationality is hidden), and its killer takes what it paid its owner last turn. A killed caravan re-forms in the origin; war between the two ends' owners seizes or closes the route.

**Playing it well.** Each route is worth its pay for as long as its caravans live, so send them along safe roads to partners you will not fight, and carry spare luxuries to the cities that pay a premium for them. Escort or reroute the ones that pass where raiders roam.

**AI: Directed.** `caravans.rs` (docs/AI.md, "Caravans"): on plan turns, with a route slot free and a plan that repays the Caravan within `REPAY_TURNS` (one hammer for one commerce), it puts a Caravan first in the origin's queue (or a safe stand-in city), then establishes the best offer by what the route pays us (`caravans::worth`, cargo by premium: `choose_cargo`), replacing its least-paying route when a new one pays `REPLACE_FACTOR` times as much. Caravans in a route are left alone by every AI loop; enemy caravans are hunt and warship targets.

### Clockwork Golem (`UNIT_CLOCKWORK_GOLEM`)
*Construct, tier 4 · 360 hammers · HP 90, attack 150, defense 90, 1 move, collateral 40 (up to 4 units, to 20%) · Engineering, Bowyers and a Sculptor's Studio · Luchuirp only, replaces the Berserker · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Luchuirp Berserker: harder-hitting (attack 150 against 110, defense 90, HP 90, two cells as a large unit) and on Engineering and Bowyers instead of Rage. In a battle its front-row strikes cleave (they also hit the front unit of each lane beside the target), its hits from the other rows splash the target's neighbours for half a hit (never below 80% of their HP), it deals 25% more damage to melee units, and its hits grow over the battle (110%, 130%, then 150% from the third pass). It is a Golem (no promotions, slow healing, immune to death, poison and fear) and cannot be upgraded into.

**Playing it well.** Put it in the front row of the squad that attacks the strongest stack or the best-defended city: its cleave and splash soften the enemy line for the Iron Golems beside it. Its defense of 90 makes it a poor defender, so it travels with Nullstone or Iron Golems. Past four each costs 500%; spend them on full enemy squads, not on lone units.

**AI: Valued.** It passes the Defense and Attack roles (`production::role_ok`; its default AI is `UNITAI_ATTACK`, so it is no `siege_engine`: it is trained as an ordinary attacker and never as siege); `best_unit` counts its collateral, double for CityAttack. The siege operation's force estimate counts its collateral (`combat_sim::simulate`); the strike itself fights squads on the rules' battle forecast (`campaign::strike_forecast`).

### Gargoyle (`UNIT_GARGOYLE`)
*Construct, tier 3 · 180 hammers · HP 60, attack 80, defense 80, 1 move, +25% city defense · Engineering and a Sculptor's Studio, 25% faster with Marble · Luchuirp only, replaces the Longbowman*

**What it does.** The Luchuirp's archer-line defender: attack and defense 80 with +25% city defense and the Defensive promotion (fortification bonus doubled), 25% more damage to melee and 50% more to mounted units in a battle, plus the Golem traits (no promotions, slow healing, immune to death, poison and fear). It never goes obsolete, and nothing upgrades into it.

**Playing it well.** Garrison a Gargoyle or two in each border city once Engineering is in; with Marble they are cheap. Unlike a Longbowman it never levels or takes a career, so against a late siege stack add a veteran defender and walls. Its main weakness is attrition: it heals slowly, so rotate damaged ones out of the front city.

**AI: Valued.** Its `UnitAIs` hold only `CITY_COUNTER` and `CITY_DEFENSE`, so it is trained only as a defender (`production::role_ok`, Defense: defense 80 x 125% in `type_city_defense`), and the Studio comes through `production::enabler_building` when a city's best defender is a third weaker. The Defensive promotion is not in its power. An earlier Luchuirp-only rule that built Studios for it (docs/AI_LOG.md, "Sculptor's Studio for the Luchuirp") lost share and was reverted; the generic path now does the same job.

### Hawk (`UNIT_HAWK`)
*Recon (air), tier 1 · 20 hammers · no strength, 3-plot recon range · Hunting and a Hunting Lodge · every civilization*

**What it does.** A flying scout carried by Rangers, Hunters and Druids: it reveals up to three plots away and sees invisible land units, but cannot fight or pillage and gives no military happiness.

**Playing it well.** Cheap insurance against invisible units: a Hawk flown from a Hunter reveals hidden units before they strike a stack or a worker, and scouts a city's garrison before the siege commits.

**AI: Unused.** No production role accepts it: its `UnitAIs` list holds only `UNITAI_UNKNOWN` (the Explore role needs `EXPLORE` there), and its `ai_weight` of -999 would sink its score anyway (`production::best_unit`). No AI ever has one, and nothing in `ffh-ai` flies air recon.

### Iron Golem (`UNIT_IRON_GOLEM`)
*Construct, tier 3 · 180 hammers · HP 90, attack 100, defense 100, 1 move · Iron Working, a Forge and Iron or Mithril · Luchuirp only, replaces the Champion*

**What it does.** The Luchuirp Champion: attack and defense 100 where a Champion has 60 (plus weapons), HP 90 and two cells (large), armor 3 and 40% less damage from mounted units, with the Golem traits (no promotions ever, slow healing, immune to death, poison and fear) but without the Champion's +25% against melee. It never goes obsolete and nothing upgrades into it.

**Playing it well.** The bulk of a Luchuirp army from the middle game: stronger than any unpromoted rival unit of its tier, and losing one costs only hammers, never a veteran. It can never become a Breacher, so bring Clockwork Golems, siege engines or casters for city assaults, and keep the Forge cities on Iron. Golems built in a city with a Blasting Workshop come with Fire II: with no magic on their sheet they have no spell rows, so each casts Fireball once as its innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells": since 2026-12-10 a unit with no spell rows casts its innate spell once as the battle opens, its damage at 15% of its attack as magic).

**AI: Valued.** Defense and Attack roles (`production::role_ok`), scored by attack per hammer (`best_unit`); the Forge comes from its own value or `production::enabler_building` (attack 100 is well over the third more it asks), and the Iron or Mithril requirement is checked there too. It fights in the army and siege operations (`military::army`, `campaign.rs`). Since it can never be promoted, `units::upkeep` has nothing to pick for it.

### Mud Golem (`UNIT_MUD_GOLEM`)
*Worker, tier 1 · 100 hammers · HP 90, attack 0, defense 20, 2 moves, work rate 150 · no tech · Luchuirp only, replaces the Worker*

**What it does.** The Luchuirp worker: it builds every improvement a Worker builds half again as fast (work rate 150 against 100), and unlike a Worker it is not built with food, so the city keeps growing while it is in the queue. It is a Golem (immune to death and poison) and a large unit with defense 20, though it cannot attack.

**Playing it well.** Build them from the capital's surplus while it grows instead of stalling on workers; two Mud Golems do the work of three Workers. Unlike Workers they are never captured, but most attackers that reach them destroy them, so keep them inside the borders and behind a garrison when barbarians roam.

**AI: Valued.** The Worker role (`production::role_ok`; `best_unit` scores workers by 100 + work rate per turn, so the golem's 150 counts) at the first-worker and worker-quota steps of `production::decide`; it works through `workers::worker` and flees danger (`workers::refuge`). That cities grow while it builds is not weighed. Measured: the Luchuirp lose 6.0 Mud Golems a game to barbarians, against 0.3-2.2 workers for the other civilizations (docs/AI.md, "Unique units in play"), a gap noted there as not fixed.

### Nullstone Golem (`UNIT_NULLSTONE_GOLEM`)
*Construct, tier 4 · 240 hammers · HP 90, attack 130, defense 130, 1 move · Iron Working, Engineering and a Sculptor's Studio, 25% faster with Marble · Luchuirp only, replaces the Phalanx · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Luchuirp Phalanx, built for defense: attack and defense 130, HP 90 and two cells (large), armor 3, Formation, a magic defense of 520 (battle spells barely scratch it), Magic Immune (no spell on the map affects it, and it resists cold, death, fire and lightning damage by half) and the Golem traits (no promotions, slow healing, immune to death, poison and fear). It loses the Phalanx's city attack bonus.

**Playing it well.** The answer to a magic-heavy neighbour: park one in each city a Sheaim, Amurite or Svartalfar army can reach, where damage spells, curses and Domination fail against it, battle casters barely hurt it, and fire or lightning summons hit it at half their bonus. In the field it holds a stack that enemy spells would otherwise strip. Past four each costs 500%, so put them where the enemy casters are.

**AI: Valued.** Trained only as a defender: its `UnitAIs` are `CITY_DEFENSE` and `RESERVE`, so `production::role_ok` gives it the Defense role and no other, and it garrisons (`units::role_of`: its default AI is `UNITAI_CITY_DEFENSE`). Its defense rating is all the AI sees; the magic immunity and magic defense are worth nothing in `type_city_defense`, and no city is picked for it by the threat of enemy casters.

### Settler (`UNIT_SETTLER`)
*Civilian, tier 1 · 120 hammers · HP 60, attack 0, defense 0, 2 moves, defends only · no tech · every civilization · built with food; double speed for Expansive leaders*

**What it does.** Founds a city. While it is built the city's food surplus goes into it and the city does not grow; captured, it becomes a Worker. The Infernals and the Mercurians receive two and one when they enter the game.

**Playing it well.** Expansion is the strongest early investment: build settlers from cities at size 3-4 with a food surplus (the food converts into hammers), chop forests into them, and send each with an escort, which becomes the new city's first defender. Settle on rivers, coasts and resources, and claim the land toward your neighbours first. Stop when maintenance outruns what new cities bring, or when the sites left are poor.

**AI: Directed.** `expansion::settler_choice` decides when (any visible threat stops it; at most (cities + 1) / 2 at once, halved at war; the city grown to 3-4 first unless at its happy cap; a slow city leaves it to a fast one) and `expansion::settler` where: the best site by `AI_foundValue` (`sites::sites`) whose risk the escort covers, with an escort trained while a site is left (`expansion::prepare_escorts`) and picked up, overseas by transport (`naval::settler_overseas`), also to a landmass where the player has cities, boarding only a ship that reaches one of the sites and asking for one only where a ship from that port could. With no site within 10 turns it looks within 30, and it passes over a site the rules give it no way to (`expansion::drop_sites_without_a_way`). A city where a settler stands with no way out trains no further one (`expansion::shut_in`). While there are more settlers than sites, those furthest from done are taken out of production (`expansion::drop_settlers_without_a_site`). Without a city it looks farther and farther from where it stands (3, 7, then 14 plots). Workers chop for it (`workers::clearing_value`). The Kuriotates settle settlements past their city limit (`civs::kuriotates`), and the Mercurians disband a settler with no site after 20 turns (`civs::mercurians`). Measured: settlers under a held threat founded 10% more cities by turn 100 and cost 7% of the techs by turn 300 (docs/AI_LOG.md, "Settlers under a threat the garrison holds").

### Slave (`UNIT_SLAVE`)
*Civilian, tier 1 · not trainable (Never) · HP 60, attack 0, defense 0, 2 moves, work rate 50 · from the Slavery civic · upgrades to the Lunatic*

**What it does.** A half-speed worker: a civilization under Slavery may turn a living, non-animal unit it defeats into a Slave. It builds everything a Worker builds at half speed, can hurry production by a little (10 base), and upgrades to the Lunatic. The Balseraphs can add it to a Freak Show (it dies and leaves a Human Cage, or for an Elf, Dark Elf, Dwarf, or Orc slave the cage of its race: +1 happiness, +1 culture, +1 Bard point; a slave of any other race cannot be added); the Doviello can turn it into a Beastman for 20 gold; with the Slave Trade resolution passed it can be sold for 10 gold.

**Playing it well.** Slaves are free labour from a war: put them on roads and mines behind the front, upgrade the extras into Lunatics once you have an Asylum, or, as the Balseraphs, cage them in your cities for happiness, culture and Bard points.

**AI: Incidental.** The AI never adopts Slavery for slaves (the civic is valued generically, `empire::civic_value`); those it gets work as workers (`units::role_of`: `UNITAI_WORKER`, `workers::worker`) and count toward the worker quota (`production::count_ai`), so production trains fewer real workers. It never hurries with them (no hurry mission outside `units::great_person_build`), never sells them (Sell a Slave is `allow_ai` off), and may upgrade them into Lunatics through `units::upkeep`. The Balseraphs' Add to Freak Show is cast by FfH's terms (the Human Cage's building value plus `ai_weight` 30, `casting::ffh_value`) whenever a slave stands in a city that can take it; the Doviello's Beastman cast only for workers beyond the quota (`civs::doviello`).

### Wood Golem (`UNIT_WOOD_GOLEM`)
*Construct, tier 2 · 90 hammers · HP 90, attack 60, defense 60, 1 move · Construction and a Sculptor's Studio · Luchuirp only, replaces the Axeman*

**What it does.** The Luchuirp's first golem: attack and defense 60 where an Axeman has 40, HP 90 and two cells (large), on Construction instead of Bronze Working, with no weapon promotions. Golem traits (no promotions, slow healing, immune to death, poison and fear) and Vulnerable to Fire (fire damage resisted at -50%).

**Playing it well.** At Construction it outclasses every other civilization's tier-2 unit, which makes it the Luchuirp's window for an early war: a stack of Wood Golems with a few catapults takes cities Axemen cannot. Keep it away from fire users (Pyre Zombies, Fireballs, the Sheaim) and train Iron Golems once Iron Working comes (a Wood Golem cannot be upgraded). As a defender it is weaker than a promoted Dwarven Slinger.

**AI: Valued.** Defense and Attack roles (`production::role_ok`), and the Studio comes through `production::enabler_building`, which compares each role's power, and that power per hammer, with the city's best: 600 against a Warrior's 300 opens it in up to half the cities. Measured: Wood Golems went from 14 to 34 a game (seeds 8201-8203) once `PrereqBuilding` buildings counted, they appear in 95% of Luchuirp games and attack twice as often as Axemen do elsewhere (docs/AI.md, "Unique units"); the Luchuirp economy paid for it (economy buildings at turn 300 23.7 -> 9.8). The fire vulnerability is not weighed.

### Worker (`UNIT_WORKER`)
*Civilian, tier 1 · 75 hammers · HP 60, attack 0, defense 0, 2 moves, work rate 100, defends only · no tech · every civilization but the Luchuirp · built with food*

**What it does.** Builds improvements and roads, clears jungle and chops forests (a chop's hammers go to the nearest city). While it is built the city's food goes into it and the city does not grow. Captured, it stays a Worker for its captor. The Doviello can turn one into a Beastman for 20 gold.

**Playing it well.** One worker per city early, more for cottage and mine economies; improve the plots the city actually works first, connect resources, and chop forests into settlers and wonders. Keep them out of reach of barbarians and enemies: a lost worker is a tempo loss and a free worker for the enemy.

**AI: Directed.** `production::decide` trains the first one once something can be improved, then more up to `production::worker_target` (one a city up to two, one more for every four worked unimproved plots, at most two more than there are cities), and the fallback up to two a city, all counted on the city's own landmass. `workers::worker` picks the best plot and build by the yield the working city needs, plans roads (`workers::road_plan`), chops only for a settler, a worker or a world wonder (`workers::clearing_value`), respects FfH's AI build bans, and flees danger (`workers::refuge`). The Doviello turn only surplus workers into Beastmen (`civs::doviello`); the elves never clear forest. Measured attempts are in docs/AI_LOG.md, "Workers and citizens".

## Melee

### Axeman (`UNIT_AXEMAN`)
*Melee, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 1 move, +10% city attack · Bronze Working and a Training Yard in the city · the axeman of ten civilizations (Bannor, Elohim, Mercurians, Khazad, Sidar, Grigori, Hippus, Clan of Embers, Infernal, Illians) and the barbarians*

**What it does.** The first real melee soldier: a third stronger than the Warrior it replaces, with a small city attack bonus, and it takes the bronze, iron and mithril weapon promotions (+10, +20, +40 attack and defense) its owner's resources give in its cities. It upgrades to the Champion or the Chariot.

**Playing it well.** The backbone of an early war: escort settlers, clear lairs and barbarian towns, and take a neighbour's capital before archers and walls come, ideally with Copper for the weapons and a few catapults for the city's guards. Build the Training Yard in one or two production cities rather than everywhere, and give the veterans the career the stack lacks: a Breacher for sieges, a Pikeman against horsemen, a Bulwark or Juggernaut to hold the front. Warriors upgrade into Axemen cheaply once the tech is in.

**AI: Valued.** Trained for the Defense and Attack roles (`production::role_ok`), scored by attack per hammer (`best_unit`); the Training Yard comes through `production::enabler_building` (440 against cities, well over a third above the Warrior's 300). It fights in stacks and siege operations (`military::army`, `campaign.rs`), or garrisons when trained as a defender; Warriors are upgraded into it when the rules allow and gold suffices (`units::upkeep`). The weapon promotions are not counted in its power.

### Balor (`UNIT_BALOR`)
*Melee, tier 4 · 240 hammers · HP 60, attack 70 +40 unholy, defense 30, 1 move · Fanaticism, Iron Working and a Training Yard · Infernal only, replaces the Berserker · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Infernal's Berserker has no collateral damage; instead it is a demon (immune to death, poison, unholy damage and fear; holy damage hurts it 25% more) with Resist Fire and Stigmata, which adds half the Armageddon counter to its attack and defense as a percentage. Its 40 unholy attack on top of 70 makes it a 110-attack striker that holy and unholy resistances blunt; like the Berserker its front-row strikes cleave, it deals 25% more damage to melee units, and its hits grow over the battle (110%, 130%, 150%). An Ashen Veil Profane calls one into each of its battles (Summon Balor, a bound summon), an Infernal Grimoire may release a barbarian one, and exploring a lair may raise one as a barbarian monster once the counter passes 40.

**Playing it well.** It grows with the end of the world: late in a game where the counter is high, a Balor out-hits anything of its tier. Use it on attack only (defense 30) and keep it away from Paladins, Angels and holy damage. The Infernals push the counter on purpose; four Balors are their late strike core.

**AI: Valued.** Defense and Attack roles (`production::role_ok`), scored by attack plus typed attack (`best_unit`); it fights as an army unit (`military::army`, `campaign.rs`). Stigmata's bonus, the counter it depends on, and the holy weakness are not in its power. A Profane's Balor is a bound summon: the rules call it into the caster's battles, with no AI decision.

### Battlemaster (`UNIT_BATTLEMASTER`)
*Melee, tier 3 · 150 hammers · HP 60, attack 60, defense 60, 1 move, +50% on tundra · Iron Working, no building · Doviello only, replaces the Champion*

**What it does.** The Doviello Champion: the same attack and defense 60, armor 3 and resistance to mounted units, without the Champion's +25% against melee, but no Training Yard needed and +50% attack and defense on tundra. A Doviello Sons of Asena becomes one for 80 gold (Upgrade to Battlemaster, Iron Working). It upgrades to the Immortal, Berserker and Phalanx lines (Skuld, Circle of Urd, Verdandi) and to the Paladin, Eidolon and Knight.

**Playing it well.** The Doviello's mid-game army: with no building to wait for, every city can train them, and on tundra, common in Doviello lands, they fight at half again their attack and defense. Convert veteran Sons of Asena with the gold spell rather than build fresh ones; the upgrade keeps their promotions.

**AI: Valued.** Defense and Attack roles (`production::role_ok`), by attack per hammer (`best_unit`); the tundra bonus is not counted. The Upgrade to Battlemaster cast is FfH's choice by its terms (`casting::ffh_value`: the Battlemaster's worth less the Sons of Asena's, 4 a gold for the 80 gold, plus `ai_weight` 100: positive, so a Sons of Asena casts it at the end of a turn when nothing is worth more); `units::upkeep` also upgrades by the generic route. Measured: before the worker-AI fix, Battlemasters spent 28% of their turns on the worker AI (docs/AI.md, "Unique units in play"); now 0%.

### Beastman (`UNIT_BEASTMAN`)
*Melee, tier 1 · 20 hammers · HP 60, attack 30, defense 30, 1 move, +20% city attack, +25% city defense · no tech · Doviello only, replaces the Warrior*

**What it does.** The Doviello Warrior with a +20% city attack bonus on top of the Warrior's city defense. It takes bronze weapons only. For 40 gold and Bronze Working it becomes a Sons of Asena (Upgrade to Son of Asena); a Doviello Worker or Slave becomes a Beastman for 20 gold. With Octopus Overlords as state religion and a Temple of the Overlords in its city it can turn into a Drown for 60 gold.

**Playing it well.** The Doviello's early rush unit: a few Beastmen take barbarian camps and a careless neighbour's first cities. Convert workers into Beastmen only in an emergency (a city about to fall, a worker about to be caught): the improvements are worth more than an attack-30 unit. Upgrade the survivors into Sons of Asena by the gold spell.

**AI: Valued.** Defense and Attack roles by attack per hammer (`production::best_unit`), and a cheap settler escort (`expansion::escort_unit` takes the cheapest unit that defends 70% as well as the best). The Upgrade to Son of Asena is cast by FfH's terms at the end of a turn (`casting::ffh_value`: worth gained 150, less 4 a gold the leader pays, nothing while the treasury covers it and an upgrade's reserve, plus `ai_weight` 50); the Drown conversion, with that reserve only (150). Beastmen made from workers fight (`units::fighters_off_worker_ai`): before that fix 558 of them sat on the worker AI (docs/AI.md, "Unique units in play"); only workers beyond their landmass's `production::worker_target` are converted (`civs::doviello`).

### Berserker (`UNIT_BERSERKER`)
*Melee, tier 4 · 240 hammers · HP 60, attack 110, defense 50, 1 move, collateral 40 (up to 4 units, to 20%) · Rage and a Training Yard · thirteen civilizations and the barbarians · national unit, 4 at the normal cost, then 500% each*

**What it does.** A shock attacker: attack 110 (defense 50). In a battle its front-row strikes cleave (they also hit the front unit of each lane beside the target), its hits from the other rows splash the target's neighbours for half a hit (never below 80% of their HP), it deals 25% more damage to melee units, and its hits grow over the battle (110%, 130%, then 150% from the third pass). It takes all weapon promotions.

**Playing it well.** Put the Berserkers in the front row of the squads that assault a stack or a city: the cleave and splash wear down the whole enemy line for the Champions and Phalanxes beside them. Protect them with a good defender in the stack: their defense is 50. Past four each costs 500%, so give them a career for the damage (Berserker, Mauler, or Breacher for cities) and heal them between fights.

**AI: Valued.** It passes Defense and Attack (`production::role_ok`), and `best_unit` counts its collateral for attackers. It is no `production::siege_engine` (its default AI is `UNITAI_ATTACK`), so neither the siege step nor the siege research takes it for a Catapult. The siege operation's force estimate counts its collateral (`combat_sim::simulate`; the strike itself fights squads on the rules' battle forecast, `campaign::strike_forecast`), and `military::assess` counts each collateral attacker extra when it weighs an assault. As a defender it counts at its defense of 50 (`type_city_defense`), so it is seldom picked as one.

### Bloodpet (`UNIT_BLOODPET`)
*Melee, tier 1 · 20 hammers · HP 60, attack 30, defense 30, 1 move, +25% city defense · no tech · Calabim only, replaces the Warrior*

**What it does.** The Calabim Warrior, identical in the field (bronze weapons, +25% city defense), and food for vampires: a unit with the Vampire promotion stacked with a Bloodpet can Feed, sacrificing it to heal by 20%. It upgrades to the Moroi (Axeman line) or the Archer.

**Playing it well.** Early garrison and escort; later, a couple of Bloodpets in a vampire's stack let it heal between a siege's battles. Upgrade the rest into Moroi, the line that becomes vampires.

**AI: Valued.** Defense and Attack roles (`production::best_unit`), escorts, early garrisons. Feed is FfH's cast (`casting::ffh_value`: only its `ai_weight` of 10) behind the rules' AI-only gate of 20+ damage on the vampire (docs/AI_ONLY_RULES.md, A2), so a hurt vampire standing with a Bloodpet eats it at the end of the turn; nothing keeps Bloodpets in the vampires' stacks for that.

### Boarding Party (`UNIT_BOARDING_PARTY`)
*Melee, tier 3 · 120 hammers · HP 60, attack 50, defense 50, 1 move, +25% against naval units · Iron Working and a Harbor · Lanun only, replaces the Champion*

**What it does.** The Lanun Champion: attack and defense 50 against the Champion's 60, but with the Boarding promotion it can attack ships in adjacent water, and a ship it defeats becomes the Lanun's. It takes all weapon promotions and upgrades on the Champion's lines.

**Playing it well.** Garrison coastal cities with them and pounce on ships that come within reach, especially loaded transports and lone frigates; a captured warship is worth more than the Boarding Party. On land it is a slightly weak Champion, so keep the real sieges for Swordsmen upgraded to it with promotions. (A ship is attacked in a naval duel, not a formation battle.)

**AI: Partial.** Its `UnitAIs` (`CITY_COUNTER`, `COUNTER`, `RESERVE`) give it only the Defense role (`production::role_ok`), so it is trained as a garrison, never as an attacker; Lanun Swordsmen become Boarding Parties by `units::upkeep`. Nothing looks for ships to board: a ship is attacked only when it happens to be next to the unit and the odds clear the bar of a garrison (`units::attack_adjacent`, 80%) or of a stack (`military::best_adjacent`). The warships' logic (`warships.rs`) plays ships only.

### Brujah (`UNIT_BRUJAH`)
*Melee, tier 4 · 240 hammers · HP 60, attack 110, defense 50, 1 move, collateral 40 (4 units, to 20%) · Fanaticism, Iron Working and a Training Yard · Calabim only, replaces the Berserker · national unit, 4 at the normal cost, then 500% each*

**What it does.** A Berserker that is also a vampire: the same sheet, cleave and splash, plus Body I, Channeling I-II, Death I and the Vampire promotion (+10% attack, defense and magic defense, faster healing). It can Feast (in a Calabim city of size 3+, a citizen dies and it gains experience equal to the city's size before the cast less 3), Feed on Bloodpets, Gift Vampirism to level 6+ units (Moroi: level 4+) on its plot and cast Raise Skeleton; Body I gives the units on its tile the Haste aura. With magic 0 it has no spell rows, so it casts Body I's Quicken once as its innate charm as the battle opens (docs/ENGAGEMENTS.md, "Battle spells": since 2026-12-10 a unit with no spell rows casts its innate spell once as the battle opens, its damage at 15% of its attack as magic).

**Playing it well.** Feast it to level fast in a city with unhappy citizens to spare, then lead stacks: the Haste aura on the march, cleave and splash on the defenders, and a Skeleton for the squad (one per unit with Death I and Channeling I), raised again when it is lost. Gift Vampirism makes veterans vampires. Past four each costs 500%; their low defense needs a defender in the stack.

**AI: Valued.** Trained by attack and collateral (`production::role_ok`: Defense, Attack). Its spells are cast by the generic casting (Haste is an aura since 2026-12-08, never cast): Raise Skeleton by `magic.rs` (a lasting skeleton is worth its attack rating while at war, `magic::summon_value`), Feast and Gift Vampirism by `civs::calabim` (Feast only in a city above its happy cap and below 30 experience; Gift by the promotion for each level 6+ unit, level 4+ Moroi, on the plot). A Moroi upgraded from a garrison stays a garrison: Brujahs spent 57% of their turns in garrisons (docs/AI.md, "Unique units in play").

### Champion (`UNIT_CHAMPION`)
*Melee, tier 3 · 120 hammers · HP 60, attack 60, defense 60, 1 move, +25% against melee · Iron Working and a Training Yard · thirteen civilizations*

**What it does.** The upgrade of Axemen and Swordsmen: attack and defense 60, +25% against melee units, armor 3 and 40% less damage from mounted units in a battle, all weapon promotions. It upgrades to the Immortal (at level 6), Berserker, Phalanx, Paladin, Eidolon and Knight. Hellfire spawns them, and the Infernals start with two.

**Playing it well.** The main conquest unit of the classical age. Take Iron for +20 attack and defense, make some Breachers for sieges and others tanks or Pikemen for field armies, and plan each veteran's upgrade: Phalanx for city assaults, Paladin or Eidolon by religion, Immortal for an undying level-6 unit.

**AI: Valued.** Defense and Attack roles by attack per hammer (`production::best_unit`), the Training Yard from `production::enabler_building`; the army's and the siege operation's main attacker (`campaign::army_choice`, CityAttack at war). Axemen and Swordsmen are upgraded into it (`units::upkeep`), and its own upgrade is the best by power when the rules allow it (an attacker's by attack: a Berserker or, at level 6, an Immortal, 110, before a Phalanx, 90; a garrison's by city defense: the Phalanx's 130 first). The +25% against melee is not counted.

### Circle of Urd (`UNIT_CIRCLE_OF_URD`)
*Melee, tier 4 · 240 hammers · HP 60, attack 110, defense 50, 1 move, collateral 40 (4 units, to 20%) · Fanaticism, Iron Working, no building · Doviello only, replaces the Berserker · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Doviello Berserker: identical in battle (sheet, cleave, splash), but it needs no Training Yard.

**Playing it well.** As the Berserker: the front-row opener of a late Doviello army, trainable in any city once its techs are in.

**AI: Valued.** As the Berserker (`production::role_ok`: Defense, Attack; its collateral counted in the force estimate, `combat_sim::simulate`).

### Demagog (`UNIT_DEMAGOG`)
*Melee, tier 3 · 60 hammers · HP 60, attack 50, defense 50, 1 move, +25% against melee · Iron Working, a Training Yard, the Crusade civic · Bannor only · leaves if Crusade ends*

**What it does.** A half-price Champion for the Bannor at war: attack and defense 50 and +25% against melee for 60 hammers, but it abandons its owner when Crusade is no longer the civic. Under Crusade each town of the Bannor without an enemy in sight also has a 20% chance a turn to spawn a Demagog and shrink to a village.

**Playing it well.** Crusade is a war footing: switch to it for a decisive war, flood the front with Demagogs, take the cities, and accept that they vanish with the peace. Do not hold Crusade in a long war you cannot win: it bans settlers and workers and eats your towns.

**AI: Valued.** Defense and Attack roles (`production::role_ok`): at half a Champion's price it often wins `best_unit`'s attack-squared-per-turn score while Crusade lasts. Crusade itself is adopted in any war by its `ai_weight` (`empire::civic_value`); holding it for won wars changed nothing measurable (`civs::bannor`, docs/AI_LOG.md, "Bannor Crusade only in won wars"). Nothing plans for the desertion when Crusade ends (the conquest flag the rules give it on creation is not read by `ffh-ai`).

### Diseased Corpses (`UNIT_DISEASED_CORPSE`)
*Melee, tier 2 · 90 hammers · HP 60, attack 40 +20 death, defense 40, 1 move · Corruption of Spirit, Ashen Veil as state religion and in the city · every civilization*

**Role.** Plague-Bearer: spreads Diseased (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** An undead melee unit (immune to death, poison and fear; holy damage hurts it 50% more) that carries the Diseased promotion and passes it on: when it kills, each living enemy left on its victims' tile has a 51% chance to catch it, and when it dies, so does its killer (-30% attack, defense and magic defense and slower healing on living units). By the data the promotion also weakens the Corpse itself by 30%. No military happiness; it upgrades to the Eidolon.

**Playing it well.** A plague cart, not a fighter: put Corpses in the first squad against the stack you are about to attack so the defenders catch Diseased, then strike with real units. Undead, golem and demon armies are immune to the disease, and a Medic II unit cures it.

**AI: Partial.** Defense and Attack roles (`production::role_ok`), and `best_unit` scores it at attack 40 + 20 death (the typed attack counts, the Diseased penalty on itself does not), so the AI overrates it as a 90-hammer attacker and never uses it to spread disease on purpose: it fights where `military::army` and the siege operation (`campaign.rs`) send attackers.

### Dragon Slayer (`UNIT_DRAGON_SLAYER`)
*Melee, tier 3 · 120 hammers · HP 60, attack 60, defense 60, 1 move, +25% against melee · Iron Working and a Training Yard · Grigori only, replaces the Champion*

**What it does.** The Grigori Champion (the same sheet, armor and +25% against melee) with Courage (immune to fear, +10 healing for units on its plot) and Dragon Slaying (+40% against dragons).

**Playing it well.** Use it as a Champion; the fear immunity matters against Spectres, Wraiths and dragons, whose Fear makes ordinary soldiers refuse to attack. Against Acheron's lair or a rival's dragon, bring Dragon Slayers.

**AI: Valued.** As the Champion (`production::best_unit`, `production::enabler_building`, `campaign.rs`). Courage and Dragon Slaying are not in its power; nothing sends it after dragons.

### Drown (`UNIT_DROWN`)
*Melee, tier 2 · 90 hammers · HP 60, attack 30 +10 unholy, defense 30 +10 unholy, 1 move · Message from the Deep, Octopus Overlords as state religion and in the city · every civilization · upgrades to the Stygian Guard*

**Role.** Drowner: abductor's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Overlords' undead infantry: attack and defense 30 plus 10 unholy to both, an Axeman's 40 in all (magic defense 22 against his 30), Undead (immune to death, poison, disease and fear), Vulnerable to Fire, and Water Walking: it walks on coast plots (not ocean) and attacks from them. No military happiness. A Warrior, Beastman, or Bloodpet in a city with a Temple of the Overlords can become one for 60 gold.

**Playing it well.** Raid along the coast without boats: Drowns cross bays and inlets to hit cities and workers from the water. They counter Diseased Corpses (immune) and are the cheapest path to Stygian Guards. Keep them away from fire.

**AI: Valued.** Defense and Attack roles (`production::role_ok`), by attack including its unholy points (`best_unit`). The rules' path finder lets it walk the coast, but nothing in `ffh-ai` plans coastal raids. A Warrior that does not guard a city is converted when the treasury covers the 60 gold and an upgrade's reserve (`casting::gold_price`).

### Flagbearer (`UNIT_FLAGBEARER`)
*Melee, tier 2 · 120 hammers · HP 60, attack 50, defense 50, 1 move · Fanaticism and the Crusade civic · Bannor only*

**Role.** Standard-Bearer: bulwark's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A Bannor standard-bearer (attack and defense 50): it starts with Morale (+10% attack, defense and magic defense, +10% city attack) and casts Morale on every living unit of ours within one plot, except animals and beasts; the promotion wears off at 10% a turn.

**Playing it well.** One Flagbearer per assault stack: cast Morale the turn before and the turn of the attack, and the whole stack fights 10% better. It is a support unit, not a front-line fighter; protect it.

**AI: Partial.** Production sees only its attack of 50 for 120 hammers (`production::best_unit`), so it rarely wins a slot: the Bannor trained one in 18% of the games they could (56%) (docs/AI.md, "Unique units in play"). Once it exists the generic casting uses it well: Morale is a blessing `magic.rs` casts on the attackers before a strike (`magic::bless`) and as a lasting blessing at the end of the turn; one in a stack casts it every turn.

### Freak (`UNIT_FREAK`)
*Melee, tier 1 · 60 hammers · HP 60, attack 30, defense 30, 1 move · Festivals · Balseraphs only*

**What it does.** A Balseraph carnival recruit with Mutated: at creation each of 23 mutation promotions (good and bad: Strong, Weak, Cannibalize, Sentry, Vulnerable to Fire and others) has a 9% chance. It takes bronze and iron weapons and upgrades to the Axeman, Hunter or Archer lines. A Freak can be spent to build a Freak Show in a city (+1 happiness, +2 culture, +1 Bard point; no city can build one otherwise).

**Playing it well.** Keep the freaks that roll strong promotions for the army and turn the weak ones into Freak Shows in your bigger cities, where the happiness and Bard points pay back the 60 hammers quickly.

**AI: Partial.** Defense and Attack roles (`production::role_ok`); its `ai_weight` of 100 adds to its score (`best_unit`, where an attack of 30 is worth 300). At peace, an unthreatened city without a Freak Show trains a Freak for one, one city at a time, and a Freak its city's garrison can spare builds the show (`civs/balseraphs.rs`, `show_freak` and `freak_show`); the others fight as army units. The rolled promotions only reach the upgrade choice (`units::upkeep`, by power).

### Grigori Medic (`UNIT_GRIGORI_MEDIC`)
*Melee, tier 3 · 180 hammers · HP 60, attack 40, defense 40, 1 move · Medicine and an Infirmary · Grigori only · upgrades to the Luonnotar (level 4)*

**Role.** Field Surgeon: physician's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A field surgeon: in battle it heals from the middle or rear row (two actions a battle) and strikes only from the front. Medic I-III (+10, +15, +20 healing for units on its plot, +20 for those next to it), Cure Disease (removes Diseased, Plagued, Withered) and Heal (20 hit points to every living unit on its plot, removes Poisoned). It may enter rival territory, cannot pillage, and takes weapons like any melee unit.

**Playing it well.** One Medic per siege stack lets the stack heal where it stands between assaults instead of walking home; with Medic III the plots around heal too. Cast Heal after the strike, and keep the Medic out of the fighting itself.

**AI: Directed.** `civs::grigori` trains it at war with a civilization once the army has 4+ attackers, one Medic for every four attackers (at most 3), as an army unit that joins the stacks. If no city has an Infirmary, the most productive that can finish one within 50 turns builds it, by hand or by its governor (`grigori::infirmary`, `civs::unit_facility`). Under governors a city outside the four that place empire orders comes first, since at war attackers go ahead of the governor's building in those four, and `governor::place_empire_orders` orders the Medic there. In the stacks Heal and Cure Disease are cast by `magic.rs` (Heal valued as the hit points it restores, `magic::py_value`). Measured: 0.9 Medics a game with no measurable effect in round 5 (docs/AI_LOG.md, "Grigori Medics at war"); later in 30% of the Grigori's games (docs/AI.md, "Unique units"), and in none of the entity audit's 48 (December 2026), before the city outside the four came first.

### Immortal (`UNIT_IMMORTAL`)
*Melee, tier 4 · 240 hammers · HP 60, attack 110, defense 90, 1 move · Divine Essence and a Training Yard · by upgrade only, from a level-6 unit · fifteen civilizations · national unit, 4 at the normal cost, then 500% each*

**What it does.** A veteran who cannot die: when killed it is reborn in the capital at 75% damage (as long as there is a capital), every time. It cannot be built; a level-6 Champion (or Battlemaster, Ogre, Mimic, Vampire, Boarding Party, Dragon Slayer, Monk) is upgraded into it.

**Playing it well.** Make your best veterans Immortals (the upgrade keeps their level and career): they can attack at poor odds, hold a doomed city, or dive behind enemy lines, and come back. Past four the upgrade is priced from 500% of the hammers, so choose the units with the most levels.

**AI: Incidental.** The AI gets it only by upgrade (`units::upkeep`, the best upgrade by power, gold allowing), and a Berserker's attack equals its 110 and, for a garrison, a Phalanx's defense of 130 outranks its 90, so when the rules allow those they can come first: an Immortal comes when they do not (tech, or the 500% price past four of a class). Immortality is not counted anywhere: the battle forecasts the strike and the field attacks are decided on (`campaign::strike_forecast`, `military::field_call`) treat it as a mortal unit.

### Lunatic (`UNIT_LUNATIC`)
*Melee, tier 3 · 90 hammers · HP 60, attack 70, defense 40, 1 move, collateral 20 (4 units, to 10%) · Mind Stapling and an Asylum (Octopus Overlords) · every civilization · upgrades to the Berserker*

**What it does.** A cheap, fragile attacker: attack 70, defense 40, no fortifying, a little collateral damage (its hits splash the target's neighbours for half a hit, never below 90% of their HP), and Crazed: each of its attack actions in a battle has a 20% chance to hit the nearest unit of its own squad instead (docs/ENGAGEMENTS.md, "Crazed units"). Slaves upgrade into Lunatics.

**Playing it well.** Expendable siege attackers at 90 hammers: a squad of Lunatics hits hardest, and its stray blows fall on other Lunatics; keep one away from a unit you want back. An Overlords civilization with slaves can upgrade them into Lunatics, then into Berserkers.

**AI: Valued.** Defense and Attack roles (`production::role_ok`), scored with its collateral (`best_unit`); the Asylum comes from its own value or `production::enabler_building` (attack 70 against an Axeman's 40 clears the third). `type_city_defense` does not know it cannot fortify, so it can be picked as a garrison where nothing better is trainable. The battle forecasts count the attacks that go wild.

### Militia (`UNIT_MILITIA`)
*Melee, tier 1 · not trainable · HP 60, attack 20, defense 20, 1 move · this game's, not FFH2's · two in every civilization's starting squad · upgrades to the Warrior*

**What it does.** Starting-squad infantry (the owner's decision, 2026-12-01; docs/START.md): every playable civilization starts with one field squad of two Militia and a third, civilization-flavoured tier-1 unit. It has the melee rows (2 strikes from the front, 1 from the middle or the rear) on a sheet two-thirds of the Warrior's (attack and defence 20 against 30, magic defence 15). It cannot be trained (cost -1); it upgrades to the Warrior.

**Playing it well.** The first squad's front row: it holds the lanes while the Slinger or Mystic behind it deals the damage, and is enough for animals and the first barbarians. Upgrade it once gold allows, or let it die in the early fights and replace it with trained Warriors.

**AI: Not an AI choice.** The rules give it at the start; the AI plays it as an army unit (`UNITAI_ATTACK`, `units::role_of`) and upgrades it to the Warrior when gold allows (`units::upkeep`).

### Mimic (`UNIT_MIMIC`)
*Melee, tier 3 · 120 hammers · HP 60, attack 50, defense 50, 1 move · Iron Working and a Training Yard · Balseraphs only, replaces the Champion*

**Role.** Shape-Thief: steals promotions (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Balseraph Champion: attack and defense 50 against 60, with the Champion's armor and resistance to mounted units but without its +25% against melee, but each time it wins it steals a random promotion the loser had and it lacks (not a career, equipment, race, weapons, Channeling III, Divine, Great Commander or Reborn).

**Playing it well.** Pick its fights at good odds (it starts at attack 50) against units born with something worth taking: a Phalanx's Formation, a Woodsman, an Aggressive leader's Combat I, a birth sphere, a blessing. Careers cannot be stolen, so a veteran is worth no more than a recruit of its type; the Mimic takes its own career as it levels. Upgrade the best ones on the Champion lines.

**AI: Valued.** As the Champion: Defense and Attack roles by attack per hammer (`production::best_unit`), the Training Yard from `production::enabler_building`, army and siege operations (`campaign.rs`). The stolen promotions come by themselves; nothing picks its fights for them.

### Moroi (`UNIT_MOROI`)
*Melee, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 1 move, +10% city attack · Bronze Working and a Training Yard · Calabim only, replaces the Axeman*

**What it does.** The Calabim Axeman, with Burning Blood: it can enrage itself (+1 move, Blitz, +20% attack and defense, wearing off at 10% a turn), at a 20% betrayal chance (the unit may go over to the barbarians). It upgrades to the Vampire (Champion line) or the Chariot, and a level-4 Moroi can receive Gift Vampirism from a vampire.

**Playing it well.** The Calabim's line toward vampires: level Moroi on barbarians, give the level-4 ones Vampirism, and upgrade the veterans into Vampires in a city with a Governor's Manor once you know Bronze Working. Burning Blood is a gamble for a decisive attack only.

**AI: Valued.** As the Axeman (`production::best_unit`, `production::enabler_building`, `units::upkeep` into the Vampire). Burning Blood is `allow_ai` off, so the AI never casts it. `civs::calabim` counts level-4+ Moroi as recipients when it values Gift Vampirism. Moroi trained as garrisons stay garrisons when upgraded (docs/AI.md, "Unique units in play").

### Ogre (`UNIT_OGRE`)
*Melee, tier 3 · 180 hammers · HP 60, attack 80, defense 80, 1 move · Iron Working and a Training Yard · Clan of Embers (and the barbarians), replaces the Champion*

**What it does.** The Clan's Champion: attack and defense 80 for 180 hammers (Orcish race; armor 3 and 40% less damage from mounted units), with all weapon promotions, and no +25% against melee. It upgrades to the Ogre Warchief, the Berserker and the Stoneskin Ogre; nothing upgrades into it. A barbarian city founded once the barbarians know Iron Working starts with an Ogre.

**Playing it well.** The Clan's heavy infantry: 20 more attack and defense than a Champion makes it the best tier-3 unit for holding a city and for breaking one. It is slow and costly, so mass it in production cities (the Warrens copy goblins only since 2026-12-27).

**AI: Valued.** Defense and Attack roles (`production::role_ok`), by attack squared per turn (`best_unit`, where its 80 outweighs its price); the Training Yard through `production::enabler_building`. It fights in the army and siege operations (`campaign.rs`) and upgrades by power (`units::upkeep`: the Stoneskin Ogre, 140, first).

### Ogre Warchief (`UNIT_OGRE_WARCHIEF`)
*Melee, tier 4 · 240 hammers · HP 60, attack 110, defense 110, 1 move · Religious Law, Fanaticism and a Training Yard · by upgrade only, from a level-4 unit · Clan of Embers (and the barbarians), replaces the Immortal · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Clan's Immortal: attack and defense 110, armor 4 and 50% less damage from arcane units, reborn in the capital at 75% damage whenever it dies.

**Playing it well.** As the Immortal, with 20 more defense: make the Clan's best level-4 Ogres Warchiefs and use them where losing a unit is otherwise unacceptable.

**AI: Incidental.** Only by upgrade (`units::upkeep`), where the Stoneskin Ogre (140) outranks it by power when the rules allow; immortality is not counted.

### Phalanx (`UNIT_PHALANX`)
*Melee, tier 4 · 240 hammers · HP 60, attack 90, defense 130, 1 move, +25% city attack · Mithril Weapons and a Training Yard · sixteen civilizations · national unit, 4 at the normal cost, then 500% each*

**What it does.** The strongest common melee unit: defense 130 and attack 90, +25% city attack, Formation (+10% defense, -1 speed, +50% damage to and 50% less from mounted units), armor 3, all weapon promotions (+40 attack and defense with Mithril).

**Playing it well.** The front row of a late army and of a city under threat: its defense and Formation hold the lanes against cavalry, and in a siege it stands in front while siege engines, casters and archers behind it soften the guards. Past four each costs 500%, so make them out of veteran Champions rather than building fresh ones when you can.

**AI: Valued.** Defense and Attack roles (`production::role_ok`): the Defense role's favourite (defense 130), and in the CityAttack role `best_unit` multiplies its attack of 90 by the city attack bonus; garrisons upgrade into it first (`units::upkeep`, by city defense). It fights in the siege operations (`campaign.rs`).

### Pyre Zombie (`UNIT_PYRE_ZOMBIE`)
*Melee, tier 2 · 60 hammers · HP 60, attack 30 +10 fire, defense 30 +10 fire, 1 move, +10% city attack · Bronze Working, no building · Sheaim only, replaces the Axeman*

**Role.** Living Pyre: explodes when killed (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Sheaim Axeman (attack and defense 30 plus 10 fire to both, an Axeman's 40): undead (immune to death, poison, disease and fear), Resist Fire. Killed in battle, it explodes: 4 fire damage (`death_burst`) to every enemy in the front row of that battle, less its fire resistance. Nothing outside the battle is hurt. No military happiness, and no upgrade.

**Playing it well.** Plain front-line troops that trade a little better than Axemen against a full front row; Archers behind a thin front row suffer less.

**AI: Valued.** Defense and Attack roles (`production::role_ok`, attack 30 + 10 fire in `best_unit`); with the Sheaim's Training Yard blocked it is their main attacker. Battle forecasts count the explosion.

### Radiant Guard (`UNIT_RADIANT_GUARD`)
*Melee, tier 2 · 90 hammers · HP 60, attack 40, defense 40, 1 move, +10% city attack · Honor, the Empyrean as state religion and in the city · every civilization · upgrades to the Champion or the Ratha*

**What it does.** The Empyrean's axeman: no building needed, it sees invisible units, and it has a free Sun II: Blinding Light is cast by no unit since 2026-12-08 (docs/PORTING.md, "Spells without micromanagement"), but with no SPELL rows it casts Sun II's Sunburst once as its innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** Escort stacks with one to catch Shadows and Assassins; otherwise an Axeman's sheet (attack and defense 40) for an Empyrean player without a Training Yard.

**AI: Valued.** Defense and Attack roles (`production::best_unit`). Blinding Light, Wonder-only, is worth 0 to the AI. Seeing invisible units is not weighed anywhere.

### Repentant Angel (`UNIT_REPENTANT_ANGEL`)
*Melee, tier 4 · 300 hammers · HP 90, attack 150 +40 holy, defense 150, 3 moves · Iron Working, Horseback Riding · by upgrade only, from a level-3 Angel · Mercurians only · national unit, 4 at the normal cost, then 500% each*

**What it does.** A three-move angel (not alive: immune to fear; resists holy and poison fully, death by half): attack 150 plus 40 holy, defense 150, HP 90, two cells (large), armor 3. It pays for its repentance: each time it defeats a living unit while its attack rating is above 50, it loses 50 attack and 50 defense for good. It can sacrifice itself at the Pyre of the Seraphic for a Ring of Flames and a Fire Elemental.

**Playing it well.** A hunter of demons and undead, which do not cost it attack: point it at Infernal and Sheaim armies, Wraiths and Balors. Against living enemies it burns out in about three kills, so spend those on targets that matter.

**AI: Incidental.** Only by upgrade from Angels (`units::upkeep`, which picks it over the Valkyrie by power: attack 190 with holy against 90). The loss against living units is not weighed, so it fights whatever the army fights; Sacrifice is `allow_ai` off.

### Skuld (`UNIT_SKULD`)
*Melee, tier 4 · 240 hammers · HP 60, attack 90, defense 90, 1 move · Religious Law, Fanaticism, no building · by upgrade only, from a level-4 unit · Doviello only, replaces the Immortal · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Doviello Immortal, needing no Training Yard: attack and defense 90, armor 4 and 50% less damage from arcane units, reborn in the capital at 75% damage when it dies.

**Playing it well.** As the Immortal: turn the Doviello's best level-4 Battlemasters into Skulds when promotions matter more than raw attack.

**AI: Incidental.** Only by upgrade (`units::upkeep`), where the Circle of Urd (attack 110) and, for a garrison, the Verdandi (defense 120) outrank it by power when the rules allow.

### Soldier of Kilmorph (`UNIT_DWARVEN_SOLDIER_RUNES`)
*Melee, tier 2 · 90 hammers · HP 60, attack 40, defense 40, 1 move · Way of the Earthmother, Runes of Kilmorph as state religion and in the city · every civilization · upgrades to the Paramander*

**What it does.** The Runes' early soldier: an axeman's attack and defense (40) with no Training Yard, the Dwarven race, and it can be spent to hurry production (45 hammers at normal speed).

**Playing it well.** For a Runes civilization that founded the religion early: defenders before Bronze Working, and hammers on legs for new cities, where a Soldier sacrificed into a monument or a worker saves many turns.

**AI: Partial.** Defense and Attack roles (`production::role_ok`, by attack per hammer: at 90 hammers it wins mainly where no Training Yard stands). It never hurries production: the only hurry mission the AI gives is a Great Engineer's wonder rush (`units::great_person_build`).

### Sons of Asena (`UNIT_SONS_OF_ASENA`)
*Melee, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 1 move, +10% city attack · Bronze Working, no building · Doviello only, replaces the Axeman*

**What it does.** The Doviello Axeman, with no Training Yard needed. Beastmen become one for 40 gold; it becomes a Battlemaster for 80 gold with Iron Working (Upgrade to Battlemaster). It upgrades to the Chariot.

**Playing it well.** The Doviello's early army: every city trains it, and the gold upgrades keep veterans growing along the Beastman, Sons of Asena, Battlemaster line. Spend the treasury on those upgrades rather than on new units.

**AI: Valued.** Defense and Attack roles (`production::best_unit`); the Upgrade to Battlemaster is cast by FfH's terms at the end of a turn (positive: worth gained 300, 320 for the gold, `ai_weight` 100; `casting::ffh_value`). A gold reserve for these upgrade spells was tried and lost: fewer Sons of Asena (docs/AI_LOG.md, "Doviello").

### Stoneskin Ogre (`UNIT_STONESKIN_OGRE`)
*Melee, tier 4 · 240 hammers · HP 60, attack 140, defense 140, 1 move, +25% city attack · Iron Working, Engineering and a Training Yard · Clan of Embers (and the barbarians), replaces the Phalanx · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Clan's Phalanx, stronger (attack and defense 140, armor 3, Formation), and starting with Stoneskin (+20 defense, +3 first strikes, which are +6 speed in a battle, half damage from every damage type) until its first battle or pillage removes it.

**Playing it well.** The strongest melee unit any civilization can train: put it in the front row of the first battle while Stoneskin's speed and defense still hold, then heal. Upgrade promoted Ogres into it.

**AI: Valued.** Defense and Attack roles (`production::role_ok`), by its 140 (`best_unit`; Stoneskin's first strikes and defense are not counted, as promotions never are); Ogres upgrade into it first (`units::upkeep`). It fights in the siege operations (`campaign.rs`).

### Stygian Guard (`UNIT_STYGIAN_GUARD`)
*Melee, tier 3 · 120 hammers · HP 60, attack 50 +20 unholy, defense 50, 1 move · Fanaticism, a Temple of the Overlords, Octopus Overlords as state religion and in the city · every civilization · upgrades to the Eidolon*

**What it does.** The Overlords' champion (attack 50 plus 20 unholy, defense 50): a demon (immune to death, poison, unholy damage and fear; holy hurts it more) with March (heals every turn, even moving, +10 healing) and Water Walking (it walks and attacks across coast plots). Drowns and Zealots upgrade into it.

**Playing it well.** A self-healing raider of coastal lands: it crosses bays without ships and keeps fighting where others must rest. Pair it with Drowns for an amphibious army without transports.

**AI: Valued.** Defense and Attack roles (`production::role_ok`, attack 50 + 20 unholy in `best_unit`); the Temple of the Overlords comes from its own value or `production::enabler_building`. March and Water Walking are not in its power, and nothing plans coastal raids.

### Swordsman (`UNIT_SWORDSMAN`)
*Melee, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 1 move, +10% city attack · Bronze Working and a Training Yard · the axeman of seven civilizations (Malakim, Kuriotates, Ljosalfar, Lanun, Amurites, Balseraphs, Svartalfar)*

**What it does.** Identical to the Axeman except that it counts 6, not 4, against a city's cultural revolt; otherwise only the art and the civilizations differ. It upgrades to the Champion (or that civilization's version: Boarding Party, Mimic) or the Chariot.

**Playing it well.** As the Axeman.

**AI: Valued.** As the Axeman (`production::role_ok`, `best_unit`, `enabler_building`, `units::upkeep`).

### Valkyrie (`UNIT_VALKYRIE`)
*Melee, tier 4 · 10 hammers · HP 60, attack 60 +30 holy, defense 60, 1 move · Religious Law, Fanaticism · by upgrade only, from a level-4 Angel · Mercurians only · national unit, 4 at the normal cost, then 500% each*

**What it does.** An immortal angel (reborn in the capital at 75% damage): attack 60 plus 30 holy, defense 60, the Angel race, and Sacrifice at a Pyre of the Seraphic. Its 10-hammer cost makes the upgrade nearly free.

**Playing it well.** An undying stack defender: put a Valkyrie in the field stacks to absorb the first attacks, every turn, at no lasting cost.

**AI: Incidental.** Only by upgrade (`units::upkeep`), where the Repentant Angel (attack 150 plus 40 holy) outranks it whenever the rules allow both, so an Angel becomes a Valkyrie only when the Angel's techs are missing or four Repentant Angels exist. Immortality is not counted; Sacrifice is `allow_ai` off.

### Vampire (`UNIT_VAMPIRE`)
*Melee, tier 3 · 180 hammers · HP 60, attack 50, defense 50, 1 move · Bronze Working and a Governor's Manor · Calabim only, replaces the Champion*

**What it does.** The Calabim's signature unit: attack and defense 50 (armor 3, resistance to mounted units) with the Vampire promotion (+10% attack, defense and magic defense, +5 healing), Body I, Channeling I-II and Death I. It Feasts (in a Calabim city of size 3+, a citizen dies, the city gets 3 turns of hurry anger, and the Vampire gains experience equal to the city's size before the cast less 3), Feeds on Bloodpets, Gifts Vampirism to level 6+ units (level 4+ Moroi) on its plot, casts Raise Skeleton, and gives the Haste aura (Body I) to the units on its tile. With no SPELL rows, it casts Body I's Quicken once as its innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells"). It upgrades to the Vampire Lord (level 4), the Brujah, Paladin, Eidolon and Knight.

**Playing it well.** Feast in big cities with unhappy citizens to level vampires quickly, spread Vampirism to your veterans, and lead with Hasted, skeleton-screened stacks. Their power is experience, not their sheet: a level-10 vampire with a few skeletons is worth a stack.

**AI: Valued.** The Calabim research Bronze Working and Code of Laws and prioritize a first Governor's Manor. A safe city trains a Vampire if the empire can afford one and has none in service or in training. A Moroi upgrade also fills this need. Feast and Gift Vampirism are valued by `civs::calabim` (Feast only above the happy cap and below 30 experience), Raise Skeleton by `magic.rs` (Haste is an aura). Vampires spent 49% of their turns in garrisons (docs/AI.md, "Unique units in play").

### Vampire Lord (`UNIT_VAMPIRE_LORD`)
*Melee, tier 4 · 240 hammers · HP 60, attack 90, defense 90, 1 move · Religious Law, Fanaticism and a Training Yard · by upgrade only, from a level-4 unit · Calabim only, replaces the Immortal · national unit, 4 at the normal cost, then 500% each*

**What it does.** An immortal vampire (reborn in the capital at 75% damage; attack and defense 90, armor 4, 50% less damage from arcane units) with Channeling III and Mind I added to the Vampire's spells, so it can also cast Inspiration (a city gets +2 research and +1 Sage point), and its innate battle spell is Mind I's Daze (-10 accuracy on the enemy side) in place of Quicken.

**Playing it well.** The end of a Feasting career: a level-4 vampire becomes an undying caster-warrior that leads every assault.

**AI: Incidental.** Only by upgrade from level 4 (`units::upkeep`), where the Brujah (attack 110 against its 90, no level needed) outranks it. Its spells are cast as the Vampire's are (`civs::calabim`, `magic.rs`; Inspiration as a city spell, a quarter of the building's value, `magic::turn_value`).

### Verdandi (`UNIT_VERDANDI`)
*Melee, tier 4 · 240 hammers · HP 60, attack 120, defense 120, 1 move, +25% city attack · Iron Working, Engineering, no building · Doviello only, replaces the Phalanx · national unit, 4 at the normal cost, then 500% each*

**What it does.** The Doviello Phalanx, needing no Training Yard.

**Playing it well.** As the Phalanx.

**AI: Valued.** As the Phalanx (`production::role_ok`, `best_unit`; Battlemasters upgrade into it first, `units::upkeep`).

### Warrior (`UNIT_WARRIOR`)
*Melee, tier 1 · 20 hammers · HP 60, attack 30, defense 30, 1 move, +25% city defense · no tech · every civilization but the Mercurians, Doviello and Calabim (and the barbarians)*

**What it does.** The starting soldier: attack and defense 30 (HP 60), +25% city defense, bronze weapons only (+10 attack and defense). It upgrades to the Axeman or the Archer. With Octopus Overlords as state religion and a Temple of the Overlords in its city it can become a Drown for 60 gold.

**Playing it well.** One per city early for happiness and against animals, escorts for the first settlers, and lair clearers with a little luck. Upgrade them to Axemen or Archers as soon as gold allows rather than building more.

**AI: Valued.** The default early defender and attacker (`production::role_ok`, `best_unit`), the cheap settler escort (`expansion::escort_unit`), and the unit that holds a new city until something better comes (`production::choose` makes a fighter in an undefended city its garrison). Upgraded by power when gold allows (`units::upkeep`); one that does not guard a city becomes a Drown when the treasury covers the 60 gold and an upgrade's reserve (`casting::gold_price`).

## Archery

### Archer (`UNIT_ARCHER`)
*Archery, tier 2 · 60 hammers · HP 40, attack 30, defense 30, 1 move, 1 first strike, +25% city and hills defense · Archery and an Archery Range in the city · every civilization but the Luchuirp, Khazad (Dwarven Slinger), Doviello and Illians (Javelin Thrower)*

**What it does.** The archer line's first real unit: it shoots from the middle and rear rows (2 shots each, 1 from the front) with attack 30 against defense 30 on 40 HP, accuracy 95 and evasion 5, deals 30% more damage to melee units and 130% in the battle's first pass, and has a first strike (+2 speed), +25% defense in cities and on hills, and a defensive strike (a 20% chance to strike each attacker for 10% damage as a battle on its plot opens). It needs no resource, draws its career from the archer pool (Harpoonist, Witch Hunter, Marksman, Skirmisher, Fusillade), and upgrades to the Longbowman, the Crossbowman or the Horse Archer.

**Playing it well.** Two per border city as soon as barbarians or neighbours stir, fortified on a hill city where possible, behind a front row of melee: it shoots the Warriors, Axemen and Horsemen that attack while they reach only the front. In the field it is the back row of a squad, not its front, so pair it with Axemen or Horsemen. Build the Archery Range in a few cities only and move the archers out; upgrade the veterans to Longbowmen rather than training new ones once Bowyers is in.

**AI: Valued.** The AI's standard defender: it passes the Defense role only (`production::role_ok`: `CITY_DEFENSE`/`CITY_COUNTER`), where its city defense power is 687 (defense 30, x5/3 for shooting from the back rows, +25%, the first strike: `production::type_city_defense`) against the Warrior's 375 and the Axeman's 400, so `best_unit`'s power squared per turn picks it over the Warrior everywhere, and over the Longbowman (825 for twice the hammers) in cities making under about 20 hammers. `production::enabler_building` builds the Archery Range for it (183% of a Warrior). Research makes Archery the defense goal under pressure (`research::defense_goal`), by the same power. It garrisons (`units::garrison_unit`), takes the career its stack lacks and its defense gains most from (`units::promotion_value`), and upgrades by city defense power to the Crossbowman, else the Longbowman (`units::upkeep`). The defensive strike is not counted in production; the battle forecasts play it.

### Arquebus (`UNIT_ARQUEBUS`)
*Archery, tier 4 · 180 hammers · HP 40, attack 100, defense 60, 1 move · Blasting Powder and Gunpowder, no building · 13 civilizations (not the Mercurians, Ljosalfar, Hippus, Doviello, Calabim, Svartalfar, Infernal, Clan of Embers)*

**What it does.** A gunpowder shooter at attack 100 and defense 60 on 40 HP (the archer rows: 2 shots from the middle and the rear), whose shots ignore armor, with a defensive strike (30% for 15%). It ignores building defenses (`ignore_building_defense`), which now matters only to a missile's cover: in a formation battle a city's walls and culture give its defenders nothing (they grow its guards: docs/SIEGES.md), so against a walled city it fights as any shooter does. It needs no Archery Range, and the Longbowman and Firebow upgrade into it.

**Playing it well.** The late back row: attack 100 for 180 hammers out-shoots every earlier archer, and armor piercing makes it the answer to golems, Champions and Phalanxes; put a front row of melee before it and siege engines for the guards. Defense 60 makes it a poor front-row unit. Secure Gunpowder early; without the resource there is no Arquebus at all.

**AI: Valued.** It passes Defense and Attack/CityAttack (`role_ok`: `ATTACK`, `CITY_DEFENSE`), with 1000 in each (`best_unit`; the city defense power has no bonus to add), which makes it a good war pick per hammer (the Knight's CityAttack power is 1100 for 240 hammers) and, in productive cities, a garrison choice once the four Crossbowmen are in. Its building-defense rule is in neither `best_unit` nor the AI's duel simulation (`combat_sim::fight`, which leaves a city's defence to its guards, as a battle does), and it changes nothing in a battle; its armor piercing is not in its power. Research values Blasting Powder by it (`research::military_value`): at a third while we have no Gunpowder, which the same tech reveals (`research/unlocks.rs::prospected`), in full once we have it.

### Crossbowman (`UNIT_CROSSBOWMAN`)
*Archery, tier 4 · 240 hammers · HP 40, attack 90, defense 78, 1 move, 1 first strike, +25% city and hills defense · Machinery and an Archery Range · national unit (4) · every civilization but the Mercurians and the Ljosalfar (Flurry)*

**What it does.** The best ordinary city defender: defense 78 and attack 90 with a first strike, +25% defense in cities and on hills, defensive strikes (40% for 20%), and bronze and iron weapons; its shots ignore armor and deal 75% more damage to mounted units. Four per player at the normal cost; while four are alive each further one costs 500% (docs/PORTING.md, "A national unit's limit is a price"), and the gold to upgrade into it follows that cost.

**Playing it well.** Put one in each city that matters (capital, wonder city, the border fortress); behind a front row and the city's guards it makes the city a siege project. Upgrade veteran Archers and Longbowmen into the four at the normal cost rather than building fresh ones, and back them with Marksmen or assassins against the stack-killers that target weak units.

**AI: Valued.** The strongest pick of the Defense role (city defense power 1787 for 240 hammers against the Longbowman's 825 for 120: `best_unit` takes it while fewer than four are alive or in production in other cities; past that `production::national_turns` counts its turns at the 500% price), and the first target of a garrison's upgrade (`units::upkeep` picks the upgrade with the most city defense). It also passes Attack (990), but the four at the normal cost usually go to garrisons first (the Defense steps come earlier in `production::decide`). It garrisons. Research values Machinery for it as a specialist, by what it adds over the defenders the empire has, where a city could train it (`research::unlocks`, since 2026-12-19).

### Dwarven Slinger (`UNIT_DWARVEN_SLINGER`)
*Archery, tier 2 · 60 hammers · HP 40, attack 30, defense 30, 1 move, 1 first strike, +25% city and hills defense · Archery and an Archery Range · Luchuirp and Khazad (replaces the Archer)*

**What it does.** The dwarven Archer: the same numbers, plus the Dwarven race (double moves on hills, 25% poison resistance). It upgrades to the Crossbowman (the dwarves have no Longbowman).

**Playing it well.** As the Archer: the early garrison of dwarven cities, best on hills where it moves freely between hill cities and forts. Since the dwarven line jumps straight from Slinger to Crossbowman, keep the veterans alive and upgrade the best four. With four Crossbowmen (the next at 500%) the city offers Slingers again.

**AI: Valued.** As the Archer (`role_ok` Defense only, power 687; garrison). Its Archery Range is the case `production::enabler_building` was written for: by strength alone the Luchuirp built Sculptor's Studios for Wood Golems and never the Range (docs/AI.md, "Unique units"); the rule compares per hammer as well, and at 687 against a Warrior's 375, or a Wood Golem's 600 for 90 hammers, the Range clears its third. It counts as a unique unit for research (`civs::unique_unit_tech_value`: Archery). Its only upgrade is the Crossbowman, so a garrison upgrades when the gold allows, at a price that follows the 500% cost while four are alive.

### Firebow (`UNIT_FIREBOW`)
*Archery, tier 3 · 120 hammers · HP 40, attack 50, defense 24, 1 move, 1 first strike, +25% city and hills defense · Bowyers and an Archery Range · Amurites (replaces the Longbowman)*

**What it does.** The Amurite longbowman has the Longbowman's sheet but defense 24 instead of 36 (the Longbowman's volleys and +25% against melee, +50% against mounted), and starts with Channeling II and Fire I. It casts nothing on the map from birth (Fire I's Blaze also needs Channeling I, which it lacks), and with no magic on its sheet it has no spell rows: in a battle it shoots, after casting Fire I's Firebolt once as its innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells": since 2026-12-10 a unit with no spell rows casts its innate spell once as the battle opens, its damage at 15% of its attack as magic). Its career is an archer's, so it never learns Fire II or another sphere. It upgrades to the Crossbowman, Marksman or Arquebus.

**Playing it well.** Use it as a Longbowman of the back row and give it an archer's career: its Fire I opens each battle with a Firebolt at 15% of its attack and does nothing on the map. Do not count on its defense alone.

**AI: Incidental.** The AI almost never trains it: it passes only the Defense role, where the Amurite Archer (687 for 60 hammers) beats it (550 for 120). It comes by the upgrade of Archers when no Crossbowman slot is open (`units::upkeep` ranks the upgrades by city defense: 1787, 550, then the Horse Archer's 528).

### Flurry (`UNIT_FLURRY`)
*Archery, tier 4 · 240 hammers · HP 40, attack 120, defense 72, 2 moves, 1 first strike, Blitz · Engineering, Bowyers and an Archery Range · national unit (4) · Ljosalfar (replaces the Crossbowman)*

**What it does.** The elven crossbowman is a strike unit, not a defender: attack 120 (defense 72), armor-piercing shots with 75% more damage to mounted units, 2 moves, a first strike, defensive strikes (40% for 20%), and Blitz from birth, so it can fight a second battle in a turn. It has no city defense bonus.

**Playing it well.** The clean-up unit: after an Archmage or catapults have wounded a stack, Flurries in the back row of a squad fight it twice in a turn, and their 2 moves let them strike from a forest two plots away and stay safe. Keep it with the stack, take Marksman or Fusillade (the Ljosalfar's favored careers), and do not waste it as a city garrison.

**AI: Partial.** Production sees its attack: it passes Defense and Attack/CityAttack (`role_ok`), with an Attack power of 1650 (attack, the second move, the first strike), among the highest of its time, and it fights as an army unit (`military::army`, `campaign.rs`). Blitz is not used: the strike takes each attacker once (`campaign::strike_forecast`: `made_attack` filters it out; only a city assault's further battles reuse it), and letting Blitz units attack again in a strike measured flat (civs/hippus.rs, docs/AI_LOG.md "Hippus Blitz units"). Research heads for its techs as the Ljosalfar's own content (`civs::own::own_tech`) and values them as a specialist's (`research::unlocks`).

### Javelin Thrower (`UNIT_JAVELIN_THROWER`)
*Archery, tier 2 · 90 hammers · HP 40, attack 40, defense 24, 1 move, 1 first strike, +25% city and hills defense · Archery, no building · Doviello and Illians (replaces the Archer)*

**What it does.** A harder-hitting, weaker-defending archer that needs no Archery Range: attack 40 and defense 24, the Archer's rows, +30% against melee and 130% in the first pass, a first strike, +25% defense in cities and on hills, defensive strikes (20% for 10%). It upgrades to the Longbowman, Crossbowman or Horse Archer.

**Playing it well.** Its point is the missing building: every new city can train its own garrison at once, which suits the Doviello and Illians' fast, building-light expansion. It is a weaker defender than an Archer for 50% more hammers, so build an Archery Range later in one or two cities for the Longbowmen and upgrade the throwers there.

**AI: Valued.** The Doviello and Illians' early defender: Defense role only (`role_ok`), power 550 for 90 hammers against the Warrior's 375 for 20, so it wins the Defense pick in cities making about 8 hammers or more. Once Bowyers is in, the Longbowman (825) is a 150% gain and `production::enabler_building` builds the Archery Range for it in up to half the cities. It counts as a unique unit for research (`civs::unique_unit_tech_value`). Garrisons are upgraded by city defense power (`units::upkeep`).

### Longbowman (`UNIT_LONGBOWMAN`)
*Archery, tier 3 · 120 hammers · HP 40, attack 50, defense 36, 1 move, 1 first strike, +25% city and hills defense · Bowyers and an Archery Range · every civilization but the Luchuirp, Khazad and Amurites (Firebow)*

**What it does.** The mid-game archer: attack 50 and defense 36, its shots from the middle and rear rows volleying (each also hits the backmost unit of the lanes beside the target), 25% more damage to melee and 50% more to mounted units, a first strike, +25% defense in cities and on hills, defensive strikes (30% for 15%), and bronze and iron weapons. It upgrades to the Crossbowman, Marksman (at level 6) or Arquebus.

**Playing it well.** The mid-game garrison: two in every threatened city, iron for the weapon bonus. Upgrading Archers is cheaper than training fresh Longbowmen. It needs a front row, so a siege still needs melee and mounted units.

**AI: Valued.** Defense role only (`role_ok`), power 825, above the Champion's 600 for the same 120 hammers. `best_unit`'s power squared per production turn (+4) prefers the Archer (687 for half the hammers) in cities making under about 20 hammers a turn, so low-production cities keep training Archers after Bowyers and productive ones train Longbowmen. Garrisons upgrade into it when the gold does not reach a Crossbowman, dearer once four are alive (`units::upkeep`), and its Archery Range is the Archer's. Research values Bowyers by its defense, more under military pressure (`research::military_value`).

### Marksman (`UNIT_MARKSMAN`)
*Archery, tier 4 · 240 hammers · HP 40, attack 110, defense 66, 1 move, 1 first strike · Precision and an Archery Range · only by upgrade from a level 6 unit · national unit (4) · every civilization but the Mercurians, Luchuirp, Khazad and Doviello*

**What it does.** A veteran sniper: attack 110 (defense 66), a first strike, defensive strikes (40% for 20%), Can See Stealth, and the Marksman promotion (+10 accuracy, +20 crit); in a battle it shoots the enemy's arcane and disciple units first, wherever they stand. It cannot be built, only upgraded from a level-6 Assassin-class unit or Longbowman-class archer.

**Playing it well.** Keep your best Longbowmen and Assassins alive to level 6 for this upgrade: a Marksman kills the mages, priests and wounded units an enemy hides in its stacks, and it sees invisible units. Escort it; it is one unit of four with nothing to replace it.

**AI: Incidental.** It cannot be trained (`min_level` 6; no production role passes, `role_ok` sees only `UNITAI_RESERVE`). It comes by `units::upkeep`: a level-6 garrison upgrades to it when the gold does not reach a Crossbowman, dearer once four are alive (its city defense power 1210 beats the Arquebus's 1000), a level-6 Assassin when the Marksman's attack power beats the Shadow's. It fights by its AI type (Garrison or Army); its targeting is the battle's own, which the battle forecasts play.

### Nightwatch (`UNIT_NIGHTWATCH`)
*Archery, tier 3 · 120 hammers · HP 40, attack 30 +20 poison, defense 18, 1 move, 1 first strike · Ambush free · Bowyers, Council of Esus in the city and as state religion · every civilization*

**What it does.** The Council of Esus's archer: attack 30 plus 20 poison (defense 18), the archer rows, a first strike and defensive strikes (30% for 15%). Ambush (docs/ENGAGEMENTS.md, "Ambush": when its squad attacks outside a city, two enemy units swap places). It needs no building, never goes obsolete and upgrades to the Assassin or the Shadowrider.

**Playing it well.** One in each attacking squad's back rows, for its Ambush; between wars it spreads the Council to the cities you mean to attack. As a garrison it is weaker than an Archer for twice the hammers. It upgrades to the Shadowrider: keep a few and level them.

**AI: Incidental.** It passes only the Defense role (`role_ok`: `CITY_DEFENSE`, `CITY_COUNTER`), where its power (693 for 120 hammers) loses to the Archer (687 for 60) and the Longbowman; it is trained only in a productive Esus city without an Archery Range. Research values it only as a specialist, by what it adds over the defenders we have, in a city that could train it (`research::unlocks`).

### Slinger (`UNIT_SLINGER`)
*Archery, tier 1 · 20 hammers · HP 40, attack 25, defense 20, 1 move · no tech or building · this game's, not FFH2's · every civilization but the Mercurians (the barbarians too) · upgrades to the Archer (the Khazad's and the Luchuirp's Dwarven Slinger)*

**What it does.** The archer line's root: it shoots from the middle and rear rows (1 shot from the front, 2 from either back row) with ATK 25, DEF 20, MDEF 18, ACC 95, EVA 5, CRIT 10 and speed 4 on 40 HP, and does 30% more damage to melee units. None of the Archer's extras: no first strike, no city or hills defence, no defensive strike, no first-pass bonus.

**Playing it well.** Two behind three Warriors make the first squad that fights in depth: the Warriors hold the front of each lane and the Slingers shoot over them, and early enemies (warriors, animals, barbarians) cannot reach them while the front stands. It is a poor garrison (no city defence); upgrade it to the Archer once an Archery Range stands.

**AI: Valued.** `production::best_unit` never picks it: by its power (attack, or city defence) it is weaker than the Warrior at the same or a higher cost. It is trained by `production::attacker_unit` (`decide`'s barbarian force and army interleave, `campaign::army_choice`): while the best attacker is a tier-1 unit, the back places of each squad's worth of attackers (the last of every three at a squad size of 3, the last two of every four or five) go to a tier-1 unit that prefers a back row and does not heal from it (`back_row_unit`: the Slinger or the Mystic, the one its owner has fewest of, the cheaper on a tie), trained with the attack AI so they march with the Warriors; the squad's auto formation puts them behind. It never passes the Defense role's pick (city defense power 330 with an archer's x5/3 against the Warrior's 375).

## Mounted

### Bison Rider (`UNIT_BISON_RIDER`)
*Mounted, tier 4 · 240 hammers · HP 50, attack 132, defense 80, 2 moves, 35% withdrawal · Iron Working, Horseback Riding and a Stable, no resource · national unit (4, the Knight class) · Doviello (replaces the Knight)*

**What it does.** The Doviello knight trades a move for raw strength: attack 132 and defense 80 against the Knight's 121/56 and 3 moves, with the Knight's trampling charge from the front row (+50% where flanking works; the hit also strikes the unit behind its target), 50% more damage to arcane, disciple and siege units and 25% more to archers, with the same 35% withdrawal and bronze, iron and mithril weapons. It needs no horses, cannot fortify, and nothing upgrades out of it.

**Playing it well.** The Doviello's late shock troops: the strongest of the knight class at 2 moves, it breaks Longbowmen in the open and survives counterattacks better than any knight thanks to its defense of 80. Put the four in your main siege stack with a catapult or two; their withdrawal keeps them alive against cities they cannot quite crack.

**AI: Valued.** It passes Defense and Attack/CityAttack (`production::role_ok`: `UNITAI_ATTACK`), with an Attack power of 1938 (attack, the second move, the withdrawal: `production::best_unit`) and 1320 against cities, the Doviello's best field unit. Its Stable (`PrereqBuilding`) comes only through `production::enabler_building` (the Stable has nothing else the generic value reads), so it appears once a city's best attacker is under three quarters of its attack; earlier attempts to build Stables for it never fired because research had not reached its tech, then Warhorses (civs/doviello.rs, docs/AI_LOG.md). Research heads for its techs as the Doviello's own content (`civs::own::own_tech`) and values them as a specialist's (`research::unlocks`), not among the mass recruits (`research::unit_available` leaves national units out). It fights as an army unit (`military::army`, `campaign.rs`); its withdrawal is played by the battle forecasts its attacks are decided on.

### Boar Rider (`UNIT_BOAR_RIDER`)
*Mounted, tier 2 · 60 hammers · HP 50, attack 44, defense 32, 2 moves, 25% withdrawal, +40% against archery units · Horseback Riding, a Stable and Pig in the city · Luchuirp and Khazad (replaces the Horseman)*

**What it does.** The dwarven horseman rides a pig: the Horseman's sheet (attack 44, defense 32, evasion 15, speed 6) and charge, one move less, no first strike, the same 25% withdrawal and +40% against archers, plus the Dwarven race (double moves on hills, 25% poison resistance). It needs Pig instead of Horse, and upgrades to the Chariot.

**Playing it well.** A mediocre unit, as its own text says. Use it for what 2 moves and withdrawal give you: pillaging, catching workers, finishing wounded units, and hitting archers in the open where its +40% matters. For real attacks the dwarves have better options (Axemen for the Khazad, golems for the Luchuirp).

**AI: Valued.** It passes Defense and Attack/CityAttack (`role_ok`); its Attack power (618: attack, the second move, withdrawal) beats a Warrior's 300 and the Axeman's 400 in peacetime Attack steps, in cities with Pig and a Stable, which `production::enabler_building` builds when it opens a unit a third stronger by that power (618 against 300 or 400). In the measurement of that rule, Luchuirp games with a Boar Rider fell from 40% to 10% (docs/AI.md, "Unique units"). The bonus against archers counts only in the battle forecasts its attacks are decided on.

### Camel Archer (`UNIT_CAMEL_ARCHER`)
*Mounted, tier 3 · 150 hammers · HP 50, attack 66, defense 48, 3 moves, 1 first strike, immune to first strikes, 25% withdrawal · Stirrups, Archery and a Stable, no resource · Malakim (replaces the Horse Archer)*

**What it does.** The Malakim horse archer is a Horse Archer that needs no horses: attack 66, defense 48, 3 moves, a charge from the front row and shots from the middle and rear (2 and 1), a first strike (+2 speed; its immunity to first strikes does nothing in a battle), 25% withdrawal and a defensive strike (20% for 10%). It cannot fortify; it upgrades to the Knight.

**Playing it well.** As the Horse Archer: the fastest useful attacker of the middle game, for picking off units in the open, raiding, and wearing down defenders thanks to its withdrawal. In the desert, where horses are rare, it is the Malakim's mobile army; keep a few as a reaction force between cities.

**AI: Valued.** As the Horse Archer: Defense and Attack/CityAttack (`role_ok`), Attack power 1225 for 150 hammers (attack, two extra moves, the first strike, the withdrawal), the best per hammer of its time, so peacetime army steps and the war's CityAttack steps (726 there) pick it wherever a Stable stands (`production::enabler_building`). Without the horse requirement the Malakim can train it in every such city. Research values Stirrups by it (`research::military_value`) and as a unique unit (`civs::unique_unit_tech_value`). It fights as an army unit (`military::army`, `campaign.rs`).

### Centaur (`UNIT_CENTAUR`)
*Mounted, tier 2 · 60 hammers · HP 50, attack 44, defense 32, 3 moves, 25% withdrawal, +40% against archery units · Horseback Riding, no building or resource · Kuriotates (replaces the Horseman)*

**What it does.** The Kuriotate horseman without the Horseman's needs: no Stable, no horses, and it can fortify (its terrain and city defense counts only against missiles). It has the Centaur race and Sprint (+1 move for the turn, not while Fatigued). No first strike, unlike the Horseman; in a battle it has the Horseman's sheet and charge. It upgrades to the Centaur Archer or Centaur Charger; no other unit can upgrade into it.

**Playing it well.** Every Kuriotate city can train it at once, so it is the early answer to barbarians across a spread-out empire: a mobile defender that fortifies on a hill or in a settlement, and a raider with 3 moves (4 with Sprint) that catches workers and settlers. Use withdrawal against strong defenders and the +40% against archers.

**AI: Partial.** Production trains it for its attack: Defense and Attack/CityAttack (`role_ok`), Attack power 742 for 60 hammers, the Kuriotates' best early attacker since it needs no building. It fights as an army unit. Sprint is never cast: the spell is `allow_ai` off. The fortifying it can do is not part of `production::type_city_defense`, nor of anything in the field logic.

### Centaur Archer (`UNIT_CENTAUR_ARCHER`)
*Mounted, tier 3 · 150 hammers · HP 50, attack 66, defense 48, 3 moves, 1 first strike, immune to first strikes, 25% withdrawal · Stirrups and Archery, no building or resource · Kuriotates (replaces the Horse Archer)*

**What it does.** A Horse Archer without the Stable and horses, which can fortify and has Sprint: attack 66, defense 48, 3 moves, the Horse Archer's charge and shots, a first strike (+2 speed; first-strike immunity does nothing in a battle), 25% withdrawal, a defensive strike (20% for 10%). It upgrades to the Knight class (the Centaur Lancer).

**Playing it well.** The core of a Kuriotate army and a fine mobile defender: fortified in a settlement it defends with its first strike, and it can ride out to kill raiders in the same turn. Sprint gives the reach to strike from four plots away.

**AI: Partial.** Its attack is valued: Defense and Attack/CityAttack (`role_ok`), Attack power 1225 for 150 hammers, which wins most army steps from Stirrups on (the Kuriotates fielded 9.7 to 11.2 a game in the measurement of docs/AI.md, "Foreign units through `UpgradeCiv`"). Sprint is `allow_ai` off, so it is never cast, and the AI does not fortify it on purpose.

### Centaur Charger (`UNIT_CENTAUR_CHARGER`)
*Mounted, tier 2 · 100 hammers · HP 50, attack 55, defense 24, 3 moves, 25% withdrawal · Trade and Construction, no building or resource · Kuriotates (replaces the Chariot)*

**What it does.** The Kuriotate chariot: attack 55, defense 24, 3 moves, a trampling charge from the front row, 25% withdrawal, Sprint and weapon promotions (bronze to mithril), without the Chariot's Siege Workshop and horses. It cannot fortify. It upgrades to the Centaur Lancer.

**Playing it well.** A hitter with withdrawal for the gap between Centaurs and Centaur Archers: attack strong defenders, retreat, let the next unit finish. It dies to any counterattack, so escort it with Centaur Archers as the strategy text says, and stop building it once Stirrups is in.

**AI: Partial.** Defense and Attack/CityAttack (`role_ok`); Attack power 928 for 100 hammers, which competes with the Centaur's 742 for 60 until Stirrups and then loses to the Centaur Archer (1225 for 150), so it is trained in a short window. Sprint is `allow_ai` off. It fights as an army unit; the field logic does not keep its defense of 24 out of reach of counterattacks.

### Centaur Lancer (`UNIT_CENTAUR_LANCER`)
*Mounted, tier 4 · 240 hammers · HP 50, attack 121, defense 56, 3 moves, 35% withdrawal · Iron Working, Horseback Riding, no building or resource · national unit (4, the Knight class) · Kuriotates (replaces the Knight)*

**What it does.** The Kuriotate knight: the Knight's attack 121 and defense 56, trampling charge, 3 moves and 35% withdrawal, without Stable or horses, with Sprint and the Centaur race; unlike the Knight it can fortify.

**Playing it well.** As the Knight: the best general-purpose unit of the late game. Four of them with Sprint reach and hit any target within four plots, and they defend themselves better than Knights since they can fortify.

**AI: Partial.** Its attack is valued: Attack power 2132 for 240 hammers (`best_unit`), among the best of the Kuriotates, trained in any city since nothing gates it, and research heads for its techs as the Kuriotates' own content (`civs::own::own_tech`). It fights as an army unit. Sprint is `allow_ai` off.

### Chariot (`UNIT_CHARIOT`)
*Mounted, tier 2 · 100 hammers · HP 50, attack 55, defense 24, 3 moves, 25% withdrawal, -25% attacking into jungle or forest · Trade, Construction, a Siege Workshop and Horse or Nightmare · every civilization but the Kuriotates, Ljosalfar and Svartalfar*

**What it does.** A strong attacker with weak defense: attack 55, defense 24, 3 moves, a trampling charge from the front row (+50% where flanking works, and the hit also strikes the unit behind its target), 25% withdrawal and the full weapon range, but it cannot fortify and has a penalty in woods. It needs both a Siege Workshop and horses, and upgrades to the Knight.

**Playing it well.** It softens strong defenders between the Horseman and the Knight: attack, withdraw, let the axes finish. Since it dies to any counter, end its turn in a city or under a strong stack. The Siege Workshop doubles as the catapult building, so build it where you build siege engines.

**AI: Incidental.** It passes Defense and Attack/CityAttack (`role_ok`), but its Attack power (928 for 100 hammers) loses per hammer to the Horseman (816 for 60) and then to the Horse Archer (1225 for 150), which need only a Stable. So it is trained only in a city that has a Siege Workshop (from `campaign::siege_building` or `production::enabler_building`) and horses but no Stable; where both buildings stand, the Horseman is the better buy until the Chariot and Horse Archer make it obsolete (`city_all_upgrades_available`), and then the Horse Archer wins. As an upgrade it is taken only when the stronger Champion or Horse Archer is not available (`units::upkeep`). It fights as an army unit.

### Death Knight (`UNIT_DEATH_KNIGHT`)
*Mounted, tier 4 · 240 hammers · HP 50, attack 88 +20 death +20 unholy, defense 32 +2 unholy, 3 moves, 35% withdrawal · Iron Working, Horseback Riding, a Stable and Horse or Nightmare · national unit (4, the Knight class) · Infernal (replaces the Knight)*

**What it does.** The Infernal knight: attack 88 plus 20 death and 20 unholy (which demons and the undead resist), defense 32, a trampling charge, 3 moves, 35% withdrawal, and free Channeling I and II, Death I and the Demon race. It casts Raise Skeleton (a permanent Skeleton, one per unit with Death I and Channeling I). Its career is a mounted unit's, so it never reaches Death II or another sphere.

**Playing it well.** A caster that rides with the army: keep one Skeleton per Death Knight, raise another when one is lost, and put them in the front row of the first squad at a city to soak its guards' hits and defensive strikes. Its defense of 32 makes it fragile in the open, so keep it in the stack, and remember that undead and demons resist its death and unholy damage.

**AI: Valued.** The strongest Attack-role power of its class (2256: attack 128 with the damage types, the moves, the withdrawal), so the Infernals train their four wherever a Stable stands (`production::enabler_building`), and research heads for its techs as the Infernals' own content (`civs::own::own_tech`). In the field it is an army unit that also casts: Raise Skeleton is a modelled lasting summon (`magic::summon_value`: worth its attack rating while at war or in danger), cast at the end of every such turn, and the skeletons fight in the stacks it raises them in.

### Dwarven Hornguard (`UNIT_HORNGUARD`)
*Mounted, tier 4 · 240 hammers · HP 50, attack 132, defense 64, 2 moves, 35% withdrawal · Iron Working, Horseback Riding and a Stable, no resource · national unit (4, the Knight class) · Luchuirp and Khazad (replaces the Knight)*

**What it does.** The dwarven knight on a rhinoceros: slower than the Knight (2 moves) but stronger (attack 132, defense 64), with its trampling charge, 35% withdrawal, mithril weapons and the Dwarven race (double moves on hills). It needs no horses.

**Playing it well.** The dwarves' best attacker until their late units: hills make up for the lost move, and attack 132 with withdrawal cracks Longbowmen. Four of them lead the siege stack behind Dwarven Cannons or Trebuchets.

**AI: Valued.** Attack power 1938 for 240 hammers (`best_unit`), the Khazad's and Luchuirp's best field attacker. Its Stable (`PrereqBuilding`) is built by `production::enabler_building` (`production::unit_building` reads `PrereqBuilding`, and the comment there names the Hornguard), and research heads for its techs, the Stable's included, as the civilization's own content (`civs::own::own_tech`). Before both, no Hornguard was ever trained: a Khazad-only Stable rule got none because research never valued its tech, then Warhorses (civs/khazad.rs, docs/AI_LOG.md "Siege Workshop and Stable for the Khazad"). It fights as an army unit (`military::army`, `campaign.rs`).

### Fyrdwell (`UNIT_FYRDWELL`)
*Mounted, tier 3 · 150 hammers · HP 50, attack 66, defense 48, 3 moves, 1 first strike, immune to first strikes, 25% withdrawal · Stirrups, Archery, a Stable and Deer in the city · Ljosalfar (replaces the Horse Archer)*

**What it does.** The elven horse archer rides deer instead of horses; otherwise it is the Horse Archer (attack 66, defense 48, 3 moves, a charge and shots, first strike, 25% withdrawal, a defensive strike), with the Elven race (+10% attack in forest, double moves in forest, -25% cold resistance). It upgrades to the Knight.

**Playing it well.** As the Horse Archer, in forests: elven lands are wooded, and double moves there make the Fyrdwell the fastest unit on its own ground. Secure Deer early; without it the Ljosalfar have no horse archer at all.

**AI: Valued.** As the Horse Archer (`role_ok` Defense and Attack/CityAttack, Attack power 1225), in the cities that have Deer and a Stable (`production::enabler_building` checks the resource before building the Stable). Research values Stirrups by it (`research::military_value`) and as a unique unit (`civs::unique_unit_tech_value`). It fights as an army unit; forest movement is used only as far as the rules' path finder uses it.

### Horse Archer (`UNIT_HORSE_ARCHER`)
*Mounted, tier 3 · 150 hammers · HP 50, attack 66, defense 48, 3 moves, 1 first strike, immune to first strikes, 25% withdrawal · Stirrups, Archery, a Stable and Horse or Nightmare · 14 civilizations (the Malakim, Kuriotates, Ljosalfar, Svartalfar have their own; not the Luchuirp, Khazad, Clan of Embers)*

**What it does.** The middle game's mobile attacker: attack 66, defense 48, 3 moves; it charges from the front row (+50% where flanking works) and shoots from the middle (2) and the rear (1), with a first strike (+2 speed; its immunity to first strikes does nothing in a battle), 25% withdrawal and a defensive strike (20% for 10%). It cannot fortify. Horsemen and Archers upgrade into it, and it upgrades to the Knight.

**Playing it well.** The flexible core of a classical army: picks off units in the open, raids improvements, catches invaders anywhere in your land in a turn, and shoots from a squad's back rows when a city's guards hold the front. Pair it with Axemen or Champions to hold the plot it ends on, since it cannot fortify.

**AI: Valued.** The best Attack-role pick per hammer of its time: power 1225 for 150 hammers (`best_unit` counts its two extra moves, the first strike and the withdrawal), and even in war's CityAttack role (726) it edges out the Champion (600 for 120) by its first strike. The Stable comes through `production::enabler_building`. It fights as an army unit (`military::army`, `campaign.rs`); its withdrawal and shots are played by the battle forecasts its attacks are decided on. Where a city has a Stable, the Defense role can make it a garrison (528, under an Archer's 687 but above a Warrior's 375), and `production::type_city_defense` does not know it cannot fortify there.

### Horseman (`UNIT_HORSEMAN`)
*Mounted, tier 2 · 60 hammers · HP 50, attack 44, defense 32, 3 moves, 1 first strike, 25% withdrawal, +40% against archery units · Horseback Riding, a Stable and Horse or Nightmare · every civilization but the Luchuirp, Khazad (Boar Rider), Kuriotates (Centaur) and Clan of Embers (Wolf Rider)*

**What it does.** The first mounted unit: attack 44, defense 32, evasion 15 and speed 6 on 50 HP; it charges from the front row (where flanking works, at any enemy on the field for 50% more damage) and deals 50% more damage to arcane, disciple and siege units; 3 moves, a first strike, 25% withdrawal and +40% against archers, but it cannot fortify. Scouts and Goblins upgrade into it; it upgrades to the Horse Archer or the Chariot.

**Playing it well.** Early mobility: kill barbarian archers in the open, escort settlers, pillage and grab workers in a war, and react to invaders anywhere in the empire. In a city its charge is a plain strike (no flanking there), so leave sieges to Axemen and catapults; upgrade to Horse Archers at Stirrups.

**AI: Valued.** Attack power 816 for 60 hammers (`best_unit`: the moves, first strike and withdrawal) makes it the AI's favourite peacetime army unit before Stirrups: it outscores the Axeman (400) in every Attack step, and the Stable is built for it once it is a third stronger than the city's best attacker by that power (816 against a Warrior's 300 or an Axeman's 400, `production::enabler_building`). In war's CityAttack role it edges the Axeman (484 against 440). It fights as an army unit, hunting barbarians and animals near our land (`military::hunt`), and upgrades to the Horse Archer by attack power (`units::upkeep`).

### Knight (`UNIT_KNIGHT`)
*Mounted, tier 4 · 240 hammers · HP 50, attack 121, defense 56, 3 moves, 35% withdrawal · Warhorses, a Stable and Horse or Nightmare · national unit (4) · 13 civilizations (the Doviello, Kuriotates, Luchuirp, Khazad, Infernal and Lanun have their own; the Mercurians and the Clan of Embers none)*

**What it does.** The medieval all-rounder: attack 121, defense 56, 3 moves, a trampling charge from the front row (the hit also strikes the unit behind its target), 50% more damage to arcane, disciple and siege units, 35% withdrawal and the full weapon range, no fortifying, four per player at the normal cost. Champions, chariots, horse archers and many others upgrade into it.

**Playing it well.** Use the four for what nothing else does: strike a stack or a weakened city from three plots away and get back, kill the siege engines an enemy brings, pillage the key resource. Upgrade veteran Horse Archers rather than training new ones.

**AI: Valued.** Attack power 2132 for 240 hammers (`best_unit`), among the best of most civilizations' rosters, so the four at the normal cost come quickly once a Stable stands (`production::enabler_building` reads its `PrereqBuilding`), and Horse Archers upgrade into it by attack power (`units::upkeep`). It fights as an army unit (`military::army`, `campaign.rs`). Research values Warhorses for it as a specialist where horses and a Stable would let a city field it, more with Horse Archers to upgrade (`research::unlocks`, since 2026-12-19).

### Nyxkin (`UNIT_NYXKIN`)
*Mounted, tier 3 · 150 hammers · HP 50, attack 66, defense 48, 3 moves, 1 first strike, immune to first strikes, 25% withdrawal · Stirrups, Archery and a Stable, no resource · Svartalfar (replaces the Horse Archer)*

**What it does.** The Svartalfar horse archer: the Horse Archer's numbers without the horse requirement, with the Elven race (+10% attack and double moves in forest). It upgrades to the Knight.

**Playing it well.** As the Horse Archer, and since it needs no resource every Svartalfar city with a Stable can train it: the dark elves' raiders, fast in their forests, for picking off units and workers while their assassins and illusionists work.

**AI: Valued.** As the Horse Archer: Defense and Attack/CityAttack (`role_ok`), Attack power 1225 for 150 hammers, the Stable from `production::enabler_building`, research for Stirrups by `research::military_value` and as a unique unit (`civs::unique_unit_tech_value`). It fights as an army unit.

### Ratha (`UNIT_RATHA`)
*Mounted, tier 2 · 180 hammers · HP 50, attack 55, defense 24, 3 moves, 25% withdrawal, +50% against recon units · Trade, Construction, the Empyrean in the city and as state religion, Horse or Nightmare · every civilization*

**What it does.** The Empyrean war chariot: Chariot numbers (attack 55, defense 24, 3 moves, 25% withdrawal, the full weapon range) without the Siege Workshop, plus Can See Stealth, +50% against recon units and Sun II (Blinding Light is cast by no unit since 2026-12-08; with no magic it has no spell rows, so it casts Sun II's Sunburst once as its innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells": since 2026-12-10 a unit with no spell rows casts its innate spell once as the battle opens, its damage at 15% of its attack as magic)).

**Playing it well.** It sees invisible units and hits recon units (assassins and shadows among them) at +50%; in a battle it charges like any chariot. It upgrades to the Knight.

**AI: Partial.** Production trains it only where it wins on attack: its Attack power (928 for 180 hammers) loses to the Horseman and Horse Archer wherever a Stable stands, so it is trained in Empyrean cities without one. Research values it only as a specialist (`research::unlocks`). Blinding Light, Wonder-only, is worth 0. Its sight of hidden units helps the stack it rides with, but nothing sends it hunting assassins.

### Royal Guard (`UNIT_ROYAL_GUARD`)
*Mounted, tier 3 · 180 hammers · HP 50, attack 44, defense 64, 3 moves · Stirrups, the Aristocracy civic, Horse or Nightmare · national unit (4) · every civilization · leaves if Aristocracy is dropped*

**What it does.** A mounted bodyguard: attack 44, defense 64, 3 moves, and it can fortify. It starts with Guardsman (attackers that target the weakest unit cannot do so in its stack, which matters only outside formation battles now) and Spirit II, which gives the Hope spell: in a city, a Hope building (+1 happiness, +4 culture, Courage for the units there) that lasts while a caster stays. It abandons a civilization that drops Aristocracy. It upgrades to the Knight.

**Playing it well.** Use it as a mobile defender: it can fortify, and its Guardsman stops no assassin in a formation battle. Or park one in a growing city to cast Hope for happiness and culture. Do not build them if you plan to leave Aristocracy.

**AI: Incidental.** It passes Defense and Attack (`role_ok`: its `UnitAIs` hold `UNITAI_ATTACK`), but its Defense power (640 for 180 hammers) loses to the Archer and Longbowman per hammer and its Attack power (660) to every horse unit, so it is trained only as a garrison where no Archery Range stands. As a garrison (its default AI) it casts Hope at the end of the turn in a city that lacks the building (`magic::turn_value`: a quarter of the building's value), and it stays as long as the garrison holds. Guardsman's protection is not valued, and the civic choice (`empire::civic_value`) does not count the guards that would leave.

### Shadowrider (`UNIT_SHADOWRIDER`)
*Mounted, tier 4 · 240 hammers · HP 50, attack 99 +20 poison, defense 72, 3 moves, 35% withdrawal, immune to defensive strikes · Warhorses, the Council of Esus in the city and as state religion, Horse or Nightmare · national unit (4) · every civilization · leaves if Esus is dropped*

**What it does.** The Council of Esus's knight: attack 99 plus 20 poison, defense 72, 3 moves, 35% withdrawal, immunity to defensive strikes, the full weapon range, Ambush (docs/ENGAGEMENTS.md, "Ambush": when its squad attacks outside a city, two enemy units swap places), and +10 attack and defense for each Shadow mana its owner has (affinity). Nightwatch upgrade into it.

**Playing it well.** Put one in each attacking squad: one ambusher is enough, and the swap may put an archer or a mage in front. Best against a careful formation in the open. Stack Shadow mana for its affinity.

**AI: Partial.** Production sees a knight: Attack power 2097 for 240 hammers (`best_unit`), trained in Esus cities with horses as an army unit, outside the Knight's count of four. Research values it only as a specialist, in cities with Esus and horses (`research::unlocks`). Auto-sort spreads the ambushers over the squads, and the battle forecasts count the swap; its affinity counts only in the attack the rules give it. The civic and religion logic does not count the units that would leave.

### War Elephant (`UNIT_WAR_ELEPHANT`)
*Mounted, tier 3 · 100 hammers · HP 75, attack 77, defense 56, 2 moves, 25% withdrawal, +50% against mounted units · Horseback Riding · only by upgrade from an Elephant of level 1+ · every civilization*

**What it does.** A tamed war beast: attack 77, defense 56 on 75 HP, a charge from the front and strikes from the middle (2) and the rear, 2 moves, 25% withdrawal, +50% against mounted units, no fortifying. It cannot be built: a wild Elephant that a Satyr's Mesmerize Animal wins over upgrades into it. Nothing gives Subdue Animal any more (see the Hunter).

**Playing it well.** If a Satyr brings you an Elephant, upgrade it: attack 77 early in the middle game beats most units of its time, and +50% against mounted units makes it the counter to Horsemen and Horse Archers. Use it as the hammer of an early stack.

**AI: Incidental.** The AI cannot train it (minimum level 1; `city_can_train`). It appears only when a Satyr captures an Elephant and `units::upkeep` upgrades it when gold allows. The turn after, it joins the army (`units::beasts_off_animal_ai`; captures are created with the default AI, `UNITAI_ANIMAL`, and upgrades keep it).

### War Tortoise (`UNIT_WAR_TORTOISE`)
*Mounted, tier 4 · 240 hammers · HP 75, attack 121, defense 152, 1 move, +50% against mounted units · Iron Working, Horseback Riding and a Siege Workshop · national unit (4, the Knight class) · Lanun (replaces the Knight)*

**What it does.** The Lanun knight is a walking fortress: attack 121, defense 152 on 75 HP, a trampling charge, 1 move, +50% against mounted units, Water Walking (it crosses water), and no fortifying. It needs a Siege Workshop and no horses.

**Playing it well.** A stack defender for amphibious wars: defense 152 holds a beachhead against counterattacks, and Water Walking lets it cross straits without a ship, escorting the attackers it protects. In a city it is weaker than its number says, because it cannot fortify.

**AI: Partial.** Production values it highly as a defender: its city defense power (1520, from defense 152) is second only to the Crossbowman's 1787 (`production::type_city_defense`), so a Lanun city with a Siege Workshop garrisons it when a Crossbowman would cost 500% (four alive or in production), although it cannot fortify there. The Siege Workshop comes from `production::enabler_building` (a 184% defender against a Longbowman) or `campaign::siege_building`; with the enabling-building rule War Tortoises appeared in 25% of Lanun games (0% before, docs/AI.md "Unique units"; an earlier Lanun-only rule had made 0.3 a game, civs/lanun.rs). Water Walking is used only as far as the rules' path finder uses it; no amphibious plan counts on it.

### Wolf Rider (`UNIT_WOLF_RIDER`)
*Mounted, tier 2 · 60 hammers · HP 50, attack 44, defense 32, 3 moves, 10% withdrawal, +40% against archery units · Horseback Riding, no building or resource · Clan of Embers and the barbarians (replaces the Horseman)*

**What it does.** A goblin on a wolf: the Horseman's sheet (attack 44, defense 32) less the goblin race's 20%, its charge, 3 moves, +40% against archers, but only 10% withdrawal and no first strike. It needs no Stable (the Clan has none). A Goblin that kills a Wolf or Wolf Pack turns into one. It upgrades to the Chariot.

**Playing it well.** The Clan's fast raiders: steal workers, pillage, and take cities left with weak defenders. Its low withdrawal makes it a poor siege softener, so use it for speed rather than attack, and turn Goblins into it by sending them against wolves early.

**AI: Valued.** Defense and Attack/CityAttack (`role_ok`), Attack power 693 for 60 hammers, which wins the Clan's peacetime Attack steps over its Axemen in any city since nothing gates it; once other civilizations' Centaurs were no longer trainable, the Clan fielded 5.9 Wolf Riders a game instead of 0 (docs/AI.md, "Foreign units through `UpgradeCiv`"). It fights as an army unit. The Goblin conversion happens only by chance, for instance when an AI Goblin explorer attacks a wolf it beats (`units::explore` attacks at 75% odds).

## Recon

### Assassin (`UNIT_ASSASSIN`)
*Recon, tier 3 · 120 hammers · HP 30, attack 60 +10 poison, defense 18, 2 moves, 1 first strike, immune to first strikes and defensive strikes, -50% city attack and defense · Poisons and a Hunting Lodge · every civilization but the Elohim, Sidar, Amurites, Balseraphs and Clan of Embers (who have their own)*

**What it does.** A back-line killer: in a battle it stabs from the middle row (2 stabs; 1 from the front or the rear) at any enemy on the field, the arcane and disciple units first, with 50% more damage to them and to archers and siege units (50% less to melee), at speed 7 and evasion 20 on 30 HP; it starts with Marksman (+10 accuracy, +20 crit), and has a first strike (+2 speed), immunity to defensive strikes and 2 moves. -50% attack and defense in cities. Illian assassins also have Whiteout (on snow: the assassin becomes invisible, +1 first strike, until it fights or casts). It upgrades to the Shadow or, at level 6, the Marksman.

**Playing it well.** Kill the mages, priests, wounded units and siege engines hiding in a stack, before your main army attacks it; it is wasted on a lone strong defender and useless against cities. Keep it moving with the army, out of reach of counterattacks (defense 18), and level it toward the Marksman upgrade.

**AI: Partial.** By its power, production can train it only in Attack steps (`production::role_ok`: its default AI `UNITAI_EXPLORE` keeps it out of the Defense role, and its `UnitAIs` lack `EXPLORE`), with a power of 962 (attack 70 with the poison, the second move, the first strike) that beats a Champion's 600 for the same price but loses to the Horse Archer, and only 385 in war's CityAttack role. The Hunting Lodge comes through `production::enabler_building` when it is a third stronger than the city's best attacker, by the same power (160% of a Champion). It is an army unit (production trains it `UNITAI_ATTACK`); its reach to the casters is the battle's own, which the forecasts its attacks are decided on play, but nothing sends it after casters on purpose. An Illian assassin casts Whiteout at the end of a turn on snow (`magic.rs` values the promotion on the caster, plus the spell's AI weight 50), and the Illians count Poisons and the Hunting Lodge's tech as own content for it (`civs/own.rs`) and keep one Assassin, trained at war and at peace whatever its power in the role (`own::own_caster`).

### Assassin (`UNIT_LIZARDMAN_ASSASSIN`)
*Recon, tier 3 · 120 hammers · HP 30, attack 60 +10 poison, defense 18, 2 moves, 1 first strike, -50% city attack and defense · Poisons and a Hunting Lodge · Clan of Embers and the barbarians (replaces the Assassin)*

**What it does.** The Clan's assassin: the Assassin (`UNIT_ASSASSIN`) with the Lizardman race (amphibious attacks, double moves and +10% in marsh, 10% poison resistance).

**Playing it well.** As the Assassin; the Clan's armies of orcs and goblins carry few casters to protect, so use it against enemy stacks with adepts and wounded units, and through marshes.

**AI: Partial.** As the Assassin (`UNIT_ASSASSIN`): Attack steps only (power 962), Hunting Lodge from `production::enabler_building`, an army unit whose reach to casters is the battle's, not sought. Against the Clan's Wolf Riders (693 for 60 hammers) it wins Attack steps only in productive cities.

### Beastmaster (`UNIT_BEASTMASTER`)
*Recon, tier 4 · 240 hammers · HP 60, attack 140, defense 140, 2 moves, -20% city attack, +50% against animals, carries one bird · Animal Mastery and a Grove · national unit (4) · every civilization but the Mercurians, Luchuirp, Khazad (Myconid) and Clan of Embers (its own)*

**What it does.** The top of the recon line: attack and defense 140, 2 moves, +50% against animals (and 75% more damage to animals and beasts in a battle, where it strikes twice from the middle row and shoots from the others), better results from tribal villages, sees hidden animals, and room for a Hawk. Its name promises more than it does since 2026-12-20: Subdue Animal is no longer picked on leveling, so it captures nothing (see the Hunter), and nothing gives Subdue Beasts. Rangers and Harlequins upgrade into it.

**Playing it well.** A field monster for its time: clear the strongest animals and barbarian beasts. It fights well in the open but poorly against cities, so let it guard and hunt while melee units take cities. The Grove costs 300 hammers for nothing else; build one, in a productive city.

**AI: Partial.** Its attack is valued: Attack steps only (`role_ok`, default AI `UNITAI_EXPLORE`), with a power of 1750 (only the knight class and a few other unique units score more), and the Grove, which has no other effect the generic value reads, comes only through `production::enabler_building` (a 300-hammer build: only a city that finishes it within 20 turns). It is an army unit hunting near our lands (`military::hunt`). The AI never trains Hawks (no production role), so the cargo slot stays empty.

### Beastmaster (`UNIT_LIZARDMAN_BEASTMASTER`)
*Recon, tier 4 · 240 hammers · HP 60, attack 140, defense 140, 2 moves, -20% city attack, +50% against animals, carries one bird · Animal Mastery and a Grove · national unit (4) · Clan of Embers and the barbarians (replaces the Beastmaster)*

**What it does.** The Clan's Beastmaster (`UNIT_BEASTMASTER`) with the Lizardman race (amphibious attacks, marsh mobility and +10% there, 10% poison resistance).

**Playing it well.** As the Beastmaster: the Clan's strongest early-medieval field unit.

**AI: Partial.** As the Beastmaster (`UNIT_BEASTMASTER`): trained in Attack steps (power 1750) once `production::enabler_building` builds a Grove, an army unit, no Hawks.

### Chanter (`UNIT_CHANTER`)
*Recon, tier 3 · 120 hammers · HP 30, attack 60 +10 poison, defense 18, 2 moves, 1 first strike, immune to first strikes and defensive strikes, -50% city attack and defense · Poisons and a Hunting Lodge · Amurites (replaces the Assassin)*

**What it does.** The Amurite assassin: the Assassin's sheet, stabs and Marksman, plus Escape, which teleports it to its capital (the rules keep an AI from casting it at 50 or more damage).

**Playing it well.** Strike deep, then Escape home before the counterattack: one Chanter in a squad can stab a mage out of an enemy stack every few turns and survive. Use Escape also to bring a wounded veteran home to heal and upgrade.

**AI: Partial.** As the Assassin (`UNIT_ASSASSIN`): Attack steps only (power 962), an army unit, its reach to casters the battle's, not sought. Escape is never cast: it is a Python-only spell `magic.rs` does not model, and FfH's terms give it nothing (`casting::ffh_value`: no term applies and its AI weight is 0).

### Courtesan (`UNIT_COURTESAN`)
*Recon, tier 4 · 240 hammers · HP 30, attack 96 +20 poison, defense 42, 2 moves, 1 first strike, immune to first strikes and defensive strikes, -25% city attack and defense · Guilds and the Council of Esus in the city · national unit (4, the Shadow class) · Balseraphs (replaces the Shadow)*

**What it does.** The Balseraph shadow: Ambush (docs/ENGAGEMENTS.md, "Ambush": when its squad attacks outside a city, two enemy units swap places), attack 96 plus 20 poison with one stab from any row at speed 7, explores rival territory, and 25% of its victories over non-animals produce a slave. As a Council of Esus unit it can Steal equipment where it stands while Esus is its owner's state religion (each item a 21% chance of war).

**Playing it well.** The counter to a stack led by High Priests or Archmages: stab the casters from any row, and take a slave. Keep them alive: with four alive, each further one costs 500%.

**AI: Partial.** Attack steps only (`role_ok`; power 1595), which it wins against most units but the Knight class and the Beastmaster, in Esus cities; research does not see it unless Esus is the state religion (`civs::unique_unit_tech_value` counts it only then, and `research::unlocks` prices it as a specialist only for a city that could train it). It is an army unit; Ambush works through the rules, not by choice, and the slaves it takes join the workers (their default AI). Steal (AI weight 50) is cast whenever its rare condition holds, but only if we are at war with the victim or plan it (`casting::unplanned_war`).

### Devout (`UNIT_DEVOUT`)
*Recon, tier 3 · 120 hammers · HP 60, attack 50, defense 50, 2 moves, immune to defensive strikes, -50% city attack and defense · Poisons and a Hunting Lodge · Elohim (replaces the Assassin)*

**What it does.** The Elohim's assassin is a pilgrim: attack and defense 50 with the recon rows (2 strikes from the middle, a shot from the front and the rear), without the poison, first strike, stabs or Marksman, but with Channeling I and Life I and the Sanctify spell, and it explores rival territory without open borders. Sanctify removes City Ruins or a Graveyard on its plot (each -1 to the Armageddon counter; a Graveyard also gives an Einherjar) and clears the hell plot counters within one plot. With no SPELL rows, it casts Life I's Mend (heal 68) once as its innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells"). It upgrades to the Shadow or one of four priests (Confessor, Stonewarden, Priest of Leaves, Vicar).

**Playing it well.** The Elohim's tool against the Armageddon counter: send Devouts to the ruins of razed cities and graveyards, even in foreign lands, and sanctify them; clean hell terrain around your cities. As a fighter it is ordinary; keep it for the spell.

**AI: Partial.** It is trained only as an attacker (`role_ok`: Attack steps, power 625 for 120 hammers, a weak pick against the Horse Archer or Champion), and it casts Sanctify only where it happens to end its turn on a Graveyard, on ruins, or by hell terrain of ours (`magic::sanctify_value`). Nothing in the AI tracks the Armageddon counter's ruins. Its upgrade is chosen by attack power (`units::upkeep`), not by the priests' spells.

### Divided Soul (`UNIT_DIVIDED_SOUL`)
*Recon, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 2 moves, -20% city attack, +50% against animals, carries one bird · Hunting and a Hunting Lodge · Sidar (replaces the Hunter)*

**What it does.** The Sidar hunter: the Hunter's numbers, plus Sever Soul, which creates a Severed Soul (no attack, flying, invisible to everyone, defends only) that can call the Divided Soul's body to it (Call Form).

**Playing it well.** A two-stage scout: send the Severed Soul ahead to reveal the land safely, then call the body over when it has found a goody hut or a good site. Otherwise use it as a Hunter.

**AI: Partial.** As the Hunter: trained as the explorer (`role_ok` Explore, power 220) or in Attack steps (500), explores one safe step a turn (`units::explore`) and later joins the army. Sever Soul is never cast: the Severed Soul has no attack, so `magic::summon_value` finds no fight for it and FfH's summon term is 0, and Call Form is `allow_ai` off.

### Dwarven Shadow (`UNIT_DWARVEN_SHADOW`)
*Recon, tier 4 · 240 hammers · HP 30, attack 96 +20 poison, defense 42, 2 moves, 1 first strike, immune to first strikes and defensive strikes, collateral damage 40 (to 50%), -25% city attack and defense · Guilds and the Council of Esus in the city · national unit (4, the Shadow class) · Luchuirp and Khazad (replaces the Shadow)*

**What it does.** The dwarven shadow adds collateral damage to the Shadow: Ambush, explores rival territory, and its stab (one, from any row) splashes the target's neighbours in the enemy squad for half a hit (never below 50% of their HP), with the Dwarven race. Under an Esus state religion it can Steal equipment (21% chance of war per item).

**Playing it well.** A softener: its stabs reach any row and splash the target's neighbours, so put it in the first squad against a big stack.

**AI: Partial.** Attack steps only (`role_ok`), power 1635 (the Shadow's plus its collateral), with collateral counted again in the siege operation's force estimate (`combat_sim::simulate`). It needs the Council of Esus in the city: in the measurement of docs/AI.md ("Unique units") no dwarven game had one (20% before), the religion being the reason given there. Ambush works only through the rules; Steal (AI weight 50) is cast whenever its rare condition holds, but only if we are at war with the victim or plan it (`casting::unplanned_war`).

### Fawn (`UNIT_FAWN`)
*Recon, tier 2 · 90 hammers · HP 60, attack 40, defense 40, 2 moves, Woodsman I · Way of the Forests, the Fellowship of Leaves in the city and as state religion · every civilization*

**What it does.** The Fellowship's early soldier: attack and defense 40 with 2 moves, the recon rows (2 strikes from the middle, a shot from the front and the rear) and Woodsman I (+30% attack and defense in forest and jungle), no building needed. It upgrades to the Satyr at level 4.

**Playing it well.** For a Leaves empire before tier-2 units: a forest defender for border cities on wooded ground and a 2-move raider in the woods. Level them toward the Satyr upgrade.

**AI: Valued.** It passes Defense and Attack/CityAttack (`role_ok`: `UNITAI_ATTACK`, `UNITAI_COUNTER`), with 400 as a defender and 500 as an attacker (attack and the second move) for 90 hammers, so it is trained where no Archery Range or better attacker is available; research values it only as a specialist (`research::unlocks`). Woodsman counts only in the battle forecasts its attacks are decided on. Fawns that reach level 4 become Satyrs by `units::upkeep`.

### Ghost (`UNIT_GHOST`)
*Recon, tier 3 · 120 hammers · HP 30, attack 60 +10 poison, defense 18, 2 moves, 1 first strike, immune to first strikes and defensive strikes, -50% city attack and defense · Poisons and a Hunting Lodge · Sidar (replaces the Assassin)*

**What it does.** The Sidar assassin (the Assassin's sheet and stabs) starts Hidden (invisible, +1 first strike, lost when it fights or casts) with Marksman and Stealth, and Hide makes it invisible again in any turn it has not attacked. It keeps Hide when it upgrades to the Marksman.

**Playing it well.** Approach unseen, stab the casters of a stack, then Hide again next turn; Ghosts are the best assassins for surviving the retaliation. Hide also turns it into a perfect scout.

**AI: Partial.** As the Assassin (`UNIT_ASSASSIN`): Attack steps only (power 962), an army unit, its reach to casters the battle's, not sought. It is invisible until its first fight, and then for good visible: Hide is `allow_ai` off.

### Goblin (`UNIT_GOBLIN`)
*Recon, tier 1 · 15 hammers · HP 60, attack 20, defense 20, 1 move, +50% against animals · no tech or building · Clan of Embers and the barbarians (replaces the Scout)*

**What it does.** The Clan's scout: attack and defense 20, only 1 move, +50% against animals, the goblin race (-20%), better results from tribal villages, and it sees hidden animals. A Goblin that kills a Wolf or Wolf Pack becomes a Wolf Rider after the battle, its attack spent. It upgrades to the Wolf Rider (the Clan's Horseman). This game's (2026-11-29): +75% damage to adepts and disciples, which it goes for first wherever they stand in its reach (`damage_vs`, `target_preference`).

**Playing it well.** Cheap and slow: pop the huts near home, hunt wolves early to get Wolf Riders, and use the rest as fodder. It is a poor explorer at 1 move, so let Wolf Riders do the long trips.

**AI: Directed.** The Clan's explorer: it passes only the Explore role (`role_ok`; power 160), and the capital trains one while a fifth of the home landmass is unknown (`production::decide`, explorer step). It moves by `units::explore`: one safe step a turn toward unrevealed land and goody huts, attacking an adjacent enemy at 75% odds or better, which is how a Goblin may beat a wolf and become a Wolf Rider. With nothing left to explore it joins the army as an attacker.

### Goblin Slinger (`UNIT_GOBLIN_SLINGER`), Goblin Brawler (`UNIT_GOBLIN_BRAWLER`), Goblin Archer (`UNIT_GOBLIN_ARCHER`), Goblin Chariot (`UNIT_GOBLIN_CHARIOT`)
*This game's (2026-12-27; docs/PORTING.md, "The Clan's goblins") · Clan of Embers · 20 hammers, tier 1 · 35 hammers, tier 2, Bronze Working, no building · 60 hammers, tier 2 · 120 hammers, tier 3, Siege Workshop, no Horses*

**What they do.** The Slinger's, a light melee unit's, the Archer's, and the Chariot's work by goblins: -20% attack, defense, magic, and magic defense, half a soldier each for soldier upkeep, and doubled by the Warrens.

**Playing them well.** Brawlers in front and Archers behind are the flood: they lose to an equal squad and win when they come in twos. Mix in orcs or an Ogre where the fight must be won, and keep the Wolf Riders away from Phalanxes. The Chariot is the last goblin.

**AI: Valued.** As their counterparts (`production::best_unit`, on ratings less the race's 20%), twice for their price in a city with the Warrens; the Slinger by `attacker_unit`'s back row.

### Harlequin (`UNIT_HARLEQUIN`)
*Recon, tier 3 · 120 hammers · HP 60, attack 60, defense 60, 2 moves, 25% withdrawal, -20% city attack, +50% against animals · Animal Handling and a Carnival · Balseraphs (replaces the Ranger)*

**What it does.** The Balseraph ranger is a jester: attack and defense 60 with the Ranger's rows and battle bonuses, 25% withdrawal, better tribal villages, sees hidden animals, and Taunt: every adjacent enemy unit that fails to resist must attack the Harlequin's stack. It needs a Carnival instead of a Hunting Lodge, and upgrades to the Beastmaster or the Druid.

**Playing it well.** Park a strong defensive stack next to an enemy army and Taunt: their units throw themselves at your best defender on your terms, often across a river or uphill. In peace it clears animals and barbarians like a Ranger.

**AI: Partial.** Production trains it for its attack only (`role_ok`: Attack steps, power 843 for 120 hammers, below the Horse Archer's 1225 for 150), and the Carnival is built for its own value (happiness, an artist slot, a commerce bonus), not for the unit; Harlequins appeared in fewer games once the enabling-building rule opened better units (20% to 5%, docs/AI.md "Unique units"). Taunt is `allow_ai` off, so it is never cast.

### Hellhound (`UNIT_HELLHOUND`)
*Recon, tier 2 · 60 hammers · HP 60, attack 30 +10 unholy, defense 30, 3 moves, -20% city attack, +50% against animals, carries one bird · Hunting and a Hunting Lodge · Infernal (replaces the Hunter)*

**What it does.** The Infernal hunter is faster and weaker: attack 30 plus 10 unholy and 3 moves, with the Hunter's other abilities.

**Playing it well.** A fast explorer and raider for the late-arriving Infernals: scout the land they join, pick off workers and stragglers, and hunt animals for experience.

**AI: Partial.** As the Hunter: the explorer of choice for the Infernals (`role_ok` Explore, power 230, the 3 moves counting) and an Attack-step pick (600 for 60 hammers); it explores one safe step a turn, then joins the army. The bird slot stays empty (the AI trains no Hawks).

### Hunter (`UNIT_HUNTER`)
*Recon, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 2 moves, -20% city attack, +50% against animals, carries one bird · Hunting and a Hunting Lodge · every civilization but the Sidar, Clan of Embers and Infernal (who have their own)*

**What it does.** The Scout's successor: attack and defense 40, 2 moves, +50% against animals (in a battle 50% more damage to animals and beasts, 75% more to mounted units, 25% less to melee; 2 strikes from the middle row, a shot from the front and the rear), better tribal villages, sees hidden animals, and it carries a Hawk, a flying scout that reveals land without risk. With Subdue Animal it captures the animals it defeats, but since the careers of 2026-12-20 no unit picks that promotion, and the random events that sold a Hunter with it are gone (docs/PORTING.md, "No random events"). It upgrades to the Ranger or the Assassin.

**Playing it well.** Explore farther and safer than a Scout, using the Hawk to look ahead; hunt animals for experience. In war it raids and kills workers; it is no city attacker.

**AI: Partial.** Production takes it two ways (`role_ok`): as the explorer (Explore power 220 against the Scout's 170, so a capital with a Hunting Lodge and some production trains a Hunter instead) and in Attack steps (500 for 60 hammers, ahead of the Axeman's 400). The Hunting Lodge comes from its own value (health with Deer, happiness with Fur) or from `production::enabler_building` (by Attack power, 500 against a Warrior's 300). It explores one safe step a turn (`units::explore`), then joins the army. Hawks are never trained (no production role), so the cargo slot is never used.

### Lizardman (`UNIT_LIZARDMAN`)
*Recon, tier 2 · 60 hammers · HP 60, attack 40, defense 40, 2 moves, -20% city attack, +50% against animals, carries one bird · Hunting and a Hunting Lodge · Clan of Embers and the barbarians (replaces the Hunter); also spawned by Ruins*

**What it does.** The Clan's hunter: the Hunter with the Lizardman race (amphibious attacks, double moves and +10% in marsh, 10% poison resistance). Barbarian Lizardmen come out of Ruins lairs.

**Playing it well.** As the Hunter, at home in marsh; the Clan's scout once it outgrows the Goblin.

**AI: Partial.** As the Hunter: the Clan's explorer once it outscores the Goblin (Explore power 220 against 160, in a productive capital with a Hunting Lodge) and an Attack-step pick (500); no Hawks.

### Myconid (`UNIT_MYCONID`)
*Recon, tier 4 · 240 hammers · HP 60, attack 140, defense 140, 2 moves, -20% city attack · Animal Mastery and a Grove · national unit (4, the Beastmaster class) · Khazad (replaces the Beastmaster)*

**What it does.** The Khazad's fungus-folk beastmaster: attack and defense 140 and 2 moves, without the +50% against animals or the bird slot, but with Spores: every living unit not of its team within one plot (neutrals included) is held in place on its next 2 turns unless it resists.

**Playing it well.** A crowd-controller for dwarven wars: walk next to an enemy stack and Spores freezes it for two of its turns, so the slow dwarven army can close in and catapults can work on it; or freeze an army marching on your city while you bring defenders. Mind your allies' units next to the target.

**AI: Valued.** Production trains it for its attack (Attack steps, power 1750) once `production::enabler_building` builds the Grove. Spores is modelled by `magic.rs` (immobility worth 25 hit points for each of the two turns its victim loses, for each enemy attacker next to it, times its chance not to resist; our own units are immune), so it is cast at the end of any turn with enemy attackers next to it; in a census of 190 games each Myconid cast it 16 times (docs/AI.md, "Unique units in play"). The neutral units it would also freeze count for nothing.

### Ranger (`UNIT_LIZARDMAN_RANGER`)
*Recon, tier 3 · 120 hammers · HP 60, attack 70, defense 70, 2 moves, -20% city attack, +50% against animals, carries one bird · Animal Handling and a Hunting Lodge · Clan of Embers and the barbarians (replaces the Ranger)*

**What it does.** The Clan's Ranger (`UNIT_RANGER`) with the Lizardman race (amphibious attacks, marsh mobility and +10% there, 10% poison resistance).

**Playing it well.** As the Ranger: clear barbarians and animals around Clan lands.

**AI: Partial.** As the Ranger (`UNIT_RANGER`): Attack steps only (power 875), an army unit hunting near our lands; the Clan builds more of them since other civilizations' Centaurs left its roster (docs/AI.md, "Foreign units through `UpgradeCiv`"). No Hawks.

### Ranger (`UNIT_RANGER`)
*Recon, tier 3 · 120 hammers · HP 60, attack 70, defense 70, 2 moves, -20% city attack, +50% against animals, carries one bird · Animal Handling and a Hunting Lodge · every civilization but the Luchuirp, Khazad, Balseraphs (Harlequin) and Clan of Embers (its own)*

**What it does.** The mid-game recon fighter: attack and defense 70, 2 moves, +50% against animals (the Hunter's battle bonuses, and 30% less damage from archers), better tribal villages, a bird slot, and -20% against cities. It upgrades to the Beastmaster or the Druid.

**Playing it well.** Scout and clear the wilds: barbarians too strong for Hunters, lairs, and animals for experience. Leave city attacks to melee units. Of its careers, Marksman and Witch Hunter reach the back rows, and Reaper finishes the wounded.

**AI: Partial.** Attack steps only (`role_ok`: default AI `UNITAI_EXPLORE` bars Defense, and its `UnitAIs` lack `EXPLORE`), power 875 for 120 hammers: chosen over the Champion (600 for 120) but not over the Horse Archer. As an army unit it does what a Ranger is for, hunting barbarians, animals and lairs near our lands (`military::hunt`). The bird slot is never used.

### Satyr (`UNIT_SATYR`)
*Recon, tier 3 · 150 hammers · HP 60, attack 90, defense 40, 2 moves, Woodsman I · Animal Handling, the Fellowship of Leaves in the city and as state religion · only by upgrade from a level 4 Fawn · every civilization*

**What it does.** The Fawn grown up: attack 90, defense 40, 2 moves, Woodsman I, and Mesmerize Animal: every adjacent animal at war with it that fails to resist joins the caster's side, without a fight. It cannot be built (minimum level 4).

**Playing it well.** Level Fawns to 4 for it: a Satyr walks the forests collecting animals into a free army and hits hard (attack 90) in the woods. Its defense of 40 makes it a poor defender; keep it with a stack.

**AI: Incidental.** The AI cannot train it (`min_level` 4); it comes when a Fawn reaches level 4 and `units::upkeep` upgrades it. Mesmerize Animal is cast whenever an animal at war stands next to it (its requirement), valued by FfH's terms at its AI weight 50 (`casting::ffh_value`; `magic.rs` does not model the Python effect). The animals it gains keep the animal AI and roam (`units::barbarian`).

### Scout (`UNIT_SCOUT`)
*Recon, tier 1 · 25 hammers · HP 60, attack 20, defense 20, 2 moves, +50% against animals · no tech or building · every civilization but the Mercurians and the Clan of Embers (Goblin)*

**What it does.** The first explorer: attack and defense 20, 2 moves, +50% against animals, better results from tribal villages (no bad outcomes), sees hidden animals. It upgrades to the Hunter or the Horseman. This game's (2026-11-29): +75% damage to adepts and disciples, which it goes for first wherever they stand in its reach (`damage_vs`, `target_preference`).

**Playing it well.** Build one or two at the start: pop the nearby huts (scouts get the good results), find the neighbours and city sites, and park one on a hill as a lookout. Avoid fighting anything but weak animals; upgrade survivors to Hunters or Horsemen later.

**AI: Directed.** The explorer the production list asks for (`production::decide`, explorer step: the capital trains one while a fifth of the home landmass is unknown, between turns 5 and 150, one at a time, within 10 turns; `role_ok` Explore, power 170). `units::explore` moves it one safe step a turn toward the plot that reveals most (goody huts count extra) and attacks an adjacent enemy only at 75% odds; with nothing safe in reach it waits in a city, and when the land is known it becomes an army unit. Stepping to plots no seen enemy can reach cut scouts killed from 94 to 82 and trained from 87 to 65 in six 150-turn games (docs/AI.md, round 6). It upgrades to the Hunter or Horseman when gold allows (`units::upkeep`).

### Shadow (`UNIT_SHADOW`)
*Recon, tier 4 · 240 hammers · HP 30, attack 96 +20 poison, defense 42, 2 moves, 1 first strike, immune to first strikes and defensive strikes, -25% city attack and defense · Guilds and the Council of Esus in the city · national unit (4) · every civilization but the Luchuirp, Khazad and Balseraphs (who have their own)*

**What it does.** The top assassin: Ambush (docs/ENGAGEMENTS.md, "Ambush": when its squad attacks outside a city, two enemy units swap places), attack 96 plus 20 poison with one stab from any row (any enemy, at speed 7), explores rival territory, and under an Esus state religion can Steal equipment (21% chance of war per item). Assassins and the other assassin-class units upgrade into it.

**Playing it well.** One in each attacking squad: it stabs the summoners, archmages and high priests from any row, and its Ambush may put one of them in front for the others. A second Shadow in the same squad is worth less than an archer. FFH2's Shadow was invisible; this one is seen.

**AI: Partial.** Attack steps only (`role_ok`; power 1595), in Esus cities, where it loses to the Knight class and the Beastmaster but beats most else; research values it only as a specialist, by what it adds over the troops we have where a city could field it (`research::unlocks`). It fights as an army unit; its Ambush and reach to the back rows work only through the rules (and the battle forecasts), never as a hunt for casters. Steal (AI weight 50) is cast whenever its rare condition holds, but only if we are at war with the victim or plan it (`casting::unplanned_war`).

### Taskmaster (`UNIT_TASKMASTER`)
*Recon, tier 3 · 120 hammers · HP 30, attack 60 +10 poison, defense 18, 2 moves, immune to defensive strikes, -50% city attack and defense · Poisons and a Hunting Lodge · Balseraphs (replaces the Assassin)*

**What it does.** The Balseraph assassin (the Assassin's sheet and stabs) trades the first strike and its immunity for slaving: Marksman, and 25% of its victories over non-animal units produce a Slave (a worker at half speed, which Balseraphs can also put in their Freak Show or sell).

**Playing it well.** Stab the casters and archers of a stack and turn the dead into slaves: workers for the Balseraph economy, or bodies for the Freak Show. Without a first strike it acts later than other assassins; attack only at good odds.

**AI: Partial.** Attack steps only (`role_ok`; power 875 for 120 hammers, below the other assassins for lacking the first strike), an army unit; the slaves it takes arrive with the worker AI and join the workers (`workers::worker`, counted by production as workers). Its reach to casters is the battle's, not sought.

## Siege

### Cannon (`UNIT_CANNON`)
*Siege, tier 4 · 180 hammers · HP 40, attack 80, defense 36, 1 move, withdraws 25%, collateral 100 (up to 7 units, to 60%), bombards 20% a turn · Blasting Powder, a Siege Workshop and Gunpowder · fourteen civilizations*

**What it does.** The late siege engine. Its bombard takes 20% of their HP off each of a city's guards (ignoring the walls' bombard defence) and 10% off every enemy soldier on the city's plot (never below half their HP: docs/SIEGES.md). In a battle it bombards from the back (1 from the middle, 2 from the rear; nothing from the front) with attack 80 at speed 1, its hits doing double damage to large units and to city guards and splashing the target's neighbours for half a hit (never below 40% of their HP); it withdraws from a killing hit 25% of the time. It cannot fortify and is a poor defender; Catapults and Trebuchets upgrade into it.

**Playing it well.** Two or three Cannons in a siege stack kill a city's guards with bombards in a few turns and wear its soldiers down, then shoot from the back row of the assault while the Phalanxes hold the front. Protect them with a strong defender: a stack of Cannons caught alone is a gift. Secure Gunpowder before you plan the war around them.

**AI: Directed.** Trained only for the siege role (`production::siege_engine` keeps it out of the attacker roles): the siege operation asks for one to three engines when its target has three or more defenders or a city defence of 25% or more (`campaign::needed_force`, `campaign::army_choice`), production keeps a third of the army in siege at war and adds a couple when a stack camps at a city it cannot take (`production::decide`), and the most productive city builds the Siege Workshop when no city can train an engine (`campaign::siege_building`). In the operation the force counts the HP their bombards take off the guards within a few turns (`combat_sim::guard_bombard`, which knows Cannons ignore the walls' bombard defence), engines bombard every turn next to the target (`campaign::bombard`), and in the strike they bombard first and are held out of the battles while their attack would still be a bombard (`campaign::attack_would_bombard`), then fight in the squads the battle forecast sends (`campaign::strike_forecast`). Research beelines the siege tech when the operation needs siege and we are decisively stronger (`research::siege_offense`).

### Catapult (`UNIT_CATAPULT`)
*Siege, tier 2 · 90 hammers · HP 40, attack 40, defense 18, 1 move, withdraws 80%, damage capped at 75%, collateral 100 (up to 6 units, to 50%), bombards 15% a turn · Construction and a Siege Workshop · every civilization but the Ljosalfar, Khazad and Svartalfar*

**What it does.** The first siege engine. Its bombard takes 15% of their HP (less the walls' bombard defence: 11% against Walls) off each of a city's guards and half that off every enemy soldier on the plot (never below half their HP). In a battle it bombards from the back rows with attack 40 at speed 1, double damage to large units and guards, a splash on the target's neighbours (never below half their HP); it withdraws from 80% of the hits that would kill it, and its hits never take a target below 25% of its HP (combat limit 75). It cannot fortify; it upgrades to the Cannon.

**Playing it well.** The classical war's key unit: a couple per siege stack bombard the city's guards down before the assault, then shoot from the back row while the front holds (the high withdrawal brings most back). Build the Siege Workshop in one production city and ferry engines from there; guard them in the stack.

**AI: Directed.** As the Cannon: the siege role only (`production::siege_engine`), asked for by `campaign::army_choice` and the siege step of `production::decide`, the Siege Workshop from `campaign::siege_building`, bombardment and strike order in `campaign.rs`. Measured: before `PrereqBuilding` buildings counted, no Siege Workshop was ever built and no civilization had a catapult; after, every civilization fielded them (docs/AI.md, "Unique units").

### Dwarven Cannon (`UNIT_DWARVEN_CANNON`)
*Siege, tier 4 · 180 hammers · HP 40, attack 100, defense 42, 1 move, withdraws 25%, collateral 100 (up to 7 units, to 60%), bombards 30% a turn · Engineering, Iron Working and a Siege Workshop · Khazad only, replaces the Cannon*

**What it does.** The Khazad Cannon: stronger (attack 100, defense 42) and the fastest bombard in the game, 30% of each guard's HP a turn, ignoring the walls' bombard defence.

**Playing it well.** As the Cannon, faster: one Dwarven Cannon kills most cities' guards in three or four turns, so a Khazad siege stack needs fewer engines and waits less next to the walls.

**AI: Directed.** As the Cannon (`campaign::army_choice`, `campaign::siege_building`, `campaign::bombard`, `combat_sim::guard_bombard`, the strike). As army attackers the Khazad once fielded about 30 Dwarven Cannons a game, which is why siege engines are now trained for the siege role only (`production::siege_engine`); they appear in 35% of Khazad games (docs/AI.md, "Unique units").

### Trebuchet (`UNIT_TREBUCHET`)
*Siege, tier 2 · 90 hammers · HP 40, attack 60, defense 24, 1 move, withdraws 80%, damage capped at 75%, collateral 100 (up to 6 units, to 70%), bombards 25% a turn · Construction and a Siege Workshop · Khazad only, replaces the Catapult*

**What it does.** The Khazad Catapult: half again as strong (attack 60), bombarding 25% of each guard's HP a turn, with the same withdrawal and combat limit but a higher collateral limit (its splash never takes a unit below 30% of its HP, the Catapult's never below 50%). It upgrades to the (Dwarven) Cannon.

**Playing it well.** The Khazad's early siege advantage: Trebuchets make Construction a war tech, killing a rival's guards in a few turns while their axemen hold the stack.

**AI: Directed.** As the Catapult (`campaign::army_choice`, `campaign::siege_building`, the strike order in `campaign.rs`); measured: Khazad Trebuchets in 80% of their games once the Siege Workshop counted, against none before (docs/AI.md, "Unique units"). A Khazad-only Workshop rule tried earlier built 2.5 a game and changed no war (docs/AI_LOG.md, "Siege Workshop and Stable for the Khazad").

## Arcane

### Adept (`UNIT_ADEPT`)
*Arcane, tier 2 · 90 hammers · HP 35, attack 30, defense 15, 1 move, work rate 300 · Knowledge of the Ether and a Mage Guild in the city · every civilization but the Doviello, the Clan of Embers and the Infernals (they have the Shaman or the Imp) · Channeling I free; upgrades to the Mage*

**What it does.** An Arcane leader starts the game with one (since 2026-12-28; docs/START.md). The entry-level caster: weak in a melee (attack 30, defense 15, 35 HP), it casts from the middle row (1) and the rear (2), each cast piercing its lane, with magic 33: its sphere's battle spell, else the magic bolt. Channeling I lets it choose two spheres in its life, from the mana its owner holds: the first at once, by its free pick, the second at level 3. Each opens that sphere's spells and rises to the second and third rank by itself with Channeling II and III (docs/PROMOTIONS.md, "Arcane careers"). Like every caster with `free_xp` it gains experience on its own: each turn a chance of (20 - its experience)% to gain one point, the 20 coming from Channeling I, so it creeps up to level 4 even without fighting (about 70 turns on average from nothing) and can then become a Mage once Sorcery is known. (No unit builds mana nodes since 2026-11-29, the owner's decision: a sphere's resource counts once its sphere's technology is known.) A Balseraph Adept (any arcane unit of theirs with Channeling: not the Apprentice) can also cast Create Puppet, a summon with an `ai_weight` of 1000.

**Playing it well.** The point of an Adept is the Mage it becomes. Build one or two early in a Mage Guild city, research the technologies of the spheres whose mana lies in your borders (Fire for Firebolt and later Fireball, Body for the Haste aura, Earth, Death for skeletons; no node is built: docs/PORTING.md, "Mana needs no node"), and keep them safe behind the army while they level. Two spheres are all it ever gets, so choose them for what the army lacks: a damage spell or a summon for sieges, a charm or an aura for the stack. Keep it in the back rows; its defense of 15 dies to anything that reaches it.

**AI: Directed.** The caster corps trains it (`casters.rs`; `production::decide`, "caster_corps", ahead of heroes and the army): an empire of three or more cities whose mana gives a fresh caster a sphere worth having (`casters::best_sphere`, 60 or more) wants a city mage for every four cities and, at war or preparing one, a war wizard and one more for every ten attackers, five at most, and builds a Mage Guild in a productive city when it has none (`casters::caster_building`), where the governor's empire orders train the caster if none of their four cities can. Leaders with the Arcane or Summoner trait keep more ((cities + 2) / 3, and one for every four field units once Sorcery is known: `traits::mage_army`), and so do the Amurites and the Svartalfar (`civs::unique_casters`, up to (cities + 2) / 2). Its spheres are picked by their first-rank spell and a share of the second (`units::promotion_value`, `magic::promotion_value`). It studies at home until it can become a Mage, crossing danger only beside our units; research values Sorcery more for every Adept near level 4 (`magic::school_tech_value`), and `units::upkeep` pays its upgrade before a soldier's. No unit builds a mana node (2026-11-29; docs/PORTING.md, "Mana needs no node").

### Mystic (`UNIT_APPRENTICE`)
*Arcane, tier 1 · 30 hammers · HP 35, attack 30, defense 15, 1 move · an Elder Council in the city, no tech · this game's, not FFH2's · every civilization but the Mercurians, the Calabim (no Elder Council) and the barbarians · upgrades to the Adept (the Shaman, the Imp)*

**What it does.** The arcane line's root (displayed as the Mystic since 2026-12-01, the owner's decision; its type is still `UNIT_APPRENTICE`), trained only in a city with an Elder Council: the Adept's sheet (HP 35, ATK 30, DEF 15, MAG 33, MDEF 37, ACC 90, EVA 5, CRIT 5, speed 5), rows (1 strike from the front, 1 spell from the middle, 2 from the rear, each a PIERCE) and 50% resistance to archers, without what makes an Adept: no Channeling, so no sphere (it cannot choose one as it levels, and is not made a channeler by the Patrians), no sphere spell, so in a battle it casts the magic bolt; no experience each turn (only from battles), no free promotion pick, no mana nodes to build, no Create Puppet for the Balseraphs. It gains levels like any unit but has no career to choose, because its unit combat's careers are the spheres. It keeps its levels when it becomes an Adept, and then has Channeling and chooses.

**Playing it well.** A cheap back-row damage dealer for the opening: its bolt pierces a lane from the rear row, past the front an enemy holds. Level it in the early fights and upgrade it once a Mage Guild stands: the Adept it becomes keeps the experience and starts choosing spheres. Keep it out of the front row (DEF 15).

**AI: Valued.** `production::best_unit` never picks it: by its power (attack, or city defence) it is weaker than the Warrior at the same or a higher cost. It is trained by `production::attacker_unit` (`decide`'s barbarian force and army interleave, `campaign::army_choice`): while the best attacker is a tier-1 unit, the back places of each squad's worth of attackers (the last of every three at a squad size of 3, the last two of every four or five) go to a tier-1 unit that prefers a back row and does not heal from it (`back_row_unit`: the Slinger or the Mystic, the one its owner has fewest of, the cheaper on a tie), trained with the attack AI so they march with the Warriors; the squad's auto formation puts them behind. Its default AI is the attack AI, not the mage's (`UNITAI_MAGE`), and `magic::arcane` leaves it out, so it is not a spared caster: it joins the strikes. Its `ai_weight` of -1 makes the Warrior win `best_unit`'s Attack pick when both take as long.

### Archmage (`UNIT_ARCHMAGE`)
*Arcane, tier 4 · 240 hammers · HP 35, attack 50, defense 25, 1 move, work rate 400 · Strength of Will, Reagents, level 6 (upgrade only) · every civilization but the Khazad and the Sheaim (Eater of Dreams) · national unit, 4 at most · Channeling I-III free*

**What it does.** The top caster: Channeling III raises its two spheres to the third rank, with their strongest battle spells and summons; its sheet is still a caster's (attack 50, defense 25, magic 55, 35 HP). It cannot be trained; a Mage (or another tier-3 caster, or an Adept, which may skip the Mage) of level 6 upgrades into it with Reagents in reach. A Malakim Archmage can also cast Summon Sand Lion. Its own passive experience runs to the 90 its three Channeling promotions give.

**Playing it well.** Plan for it from the first Adepts: keep a few casters alive and levelling, secure Reagents, and research Strength of Will once Mages are at level 5-6. Two or three Archmages with the right spheres decide a war: area damage and strong summons in every battle, charms that reach the whole squad. They are national units and slow to replace, so they never lead an attack and always travel in a defended stack.

**AI: Incidental.** No production role takes it (its `min_level` keeps `city_can_train` from it, and its default `UNITAI_RESERVE` would make it an army unit). The AI gets one only when a Mage of level 6 is upgraded by `units::upkeep` (the best upgrade by power, when gold leaves the reserve). An upgraded unit keeps its AI type, so an Archmage that was a trained caster keeps its caster's role: it moves as a caster and casts by `magic.rs`; its spheres reach the third rank by themselves. Research can pick Strength of Will for it since 2026-12-19: `research::unlocks` values a unit made only by upgrade for each veteran that could become it, where a city could field it, Reagents included. Nothing seeks Reagents for it, and few Mages reach level 6, so it still comes rarely and late.

### Eater of Dreams (`UNIT_EATER_OF_DREAMS`)
*Arcane, tier 4 · 240 hammers · HP 35, attack 50, defense 25, 1 move, work rate 400 · Arcane Lore, Reagents, level 4 (upgrade only) · Sheaim, replaces the Archmage · national unit, 4 at most · Channeling I-III free*

**What it does.** The Sheaim Archmage: everything the Archmage has (speed 3 against 4), plus Consume Soul, cast in one of its own cities: the city loses a citizen and the Eater regains its spell for the turn (it removes the "has cast" mark), so a big city lets it cast two map spells a turn.

**Playing it well.** Park it in a large Sheaim city near the front and turn surplus population into extra map spells when a war needs them, or use it as an ordinary archmage in the field. Population is the price, so feed it from a city at its happiness or health cap.

**AI: Incidental.** As the Archmage: reached only by upgrading a level-4 caster (`units::upkeep`), then a caster like any other. Consume Soul has `allow_ai` off, so ffh-ai never casts it (`casting::castable_spells`): the AI's Eater never sacrifices population for a second cast. The Sheaim have no logic of their own (`civs/sheaim.rs` is a stub); their Adepts come from the caster corps (see the Adept), the larger one their Arcane and Summoner leaders keep.

### Illusionist (`UNIT_ILLUSIONIST`)
*Arcane, tier 3 · 120 hammers · HP 35, attack 40, defense 20, 1 move, work rate 300 · Sorcery, level 4 (upgrade only) · Svartalfar, replaces the Mage · Channeling I-II and Illusionist free; upgrades to the Archmage*

**What it does.** The Svartalfar Mage. Its free Illusionist promotion gives every unit it summons, its bound battle summon too, the Illusion promotion: attacking, the summon never takes a target below 10% of its HP (combat limit 90), so it never kills; defending, it can kill, and it heals fully for each living unit it kills. It has +10 evasion and resists death and poison. Its spheres rise to the second rank like any Mage's.

**Playing it well.** Its summon wears defenders down to a sliver in each battle and lets the real units of the squad take the kills and the experience; it is free and comes back each battle. For killing blows rely on its battle spells and the squad's fighters.

**AI: Directed.** The Svartalfar keep casters (`civs::unique_casters`: the Mage Guild in their best city, then Adepts up to (cities + 2) / 2), and an Adept of level 4 is upgraded into the Illusionist when gold allows (`units::upkeep`), keeping its caster AI. Research gets 1500 for the tech that completes it (`civs::unique_unit_tech_value`: it is a Svartalfar unique unit). Its map spells are cast by `magic.rs`; its summon is a bound summon the rules call into its battles with no AI decision, and the battle forecasts the AI attacks on play the Illusion's limit.

### Imp (`UNIT_IMP`)
*Arcane, tier 2 · 90 hammers · HP 35, attack 30 +10 unholy, defense 15, 1 move · Knowledge of the Ether and a Mage Guild in the city · Infernal, replaces the Adept · Channeling I, Demon and Resist Fire free; upgrades to the Mage*

**What it does.** The Infernal Adept: the same caster (speed 3) with a demon's body (Demon: immune to death, poison and unholy damage, fearless, +10% on hell terrain, but weak to holy damage), 10 unholy attack and defense and fire resistance. The Infernals also start with one (with Mobility I) among the units their pact gives them (`ffh/events.rs`).

**Playing it well.** As the Adept: level toward Mage. The Infernals spread hell terrain, which their demons fight better on, so Imps are sturdier at home than Adepts.

**AI: Valued.** The Infernals have no caster logic of their own (`civs/infernal.rs` handles Manes only), but the rules give every Infernal city a Mage Guild when it is founded, taken or raised from an outpost (`INFERNAL_CITY_BUILDINGS` in `crates/ffh-core/src/ffh/events.rs`), so the generic caster step of `production::decide` trains Imps there (role Mage, up to (cities + 2) / 4 casters while a unit is affordable). They move as casters (`units::role_of`, `magic::caster_target`) and cast by `magic.rs`; the starting Imp is created with its default `UNITAI_MAGE` and plays the same way. The caster corps (see the Adept) wants them as it does any civilization's, and here no guild has to be built first.

### Mage (`UNIT_MAGE`)
*Arcane, tier 3 · 120 hammers · HP 35, attack 40, defense 20, 1 move, work rate 300 · Sorcery, level 4 (upgrade only) · every civilization but the Khazad, the Amurites (Wizard) and the Svartalfar (Illusionist) · Channeling I-II free; upgrades to the Archmage*

**What it does.** The middle caster (attack 40, defense 20, magic 44): Channeling II raises its spheres to the second rank (Fireball with Fire II, the stronger battle spells, map spells and summons). It comes only by upgrade from a level-4 Adept, Imp, Shaman or Savant. Its passive experience runs up to 50, enough to reach level 6 and the Archmage. A Malakim Mage calls a Sand Lion into its battles in the desert (a bound summon).

**Playing it well.** The workhorse of a magic army: two or three Mages with Fire II in a squad's back rows cast Fireball (fire 100, a splash) with every action of every battle; Earth, Law or Spirit charms protect the squad, and Body's Haste aura speeds the stack. Keep them in the stack, never alone, and level them toward Archmage.

**AI: Directed.** Reached only by upgrading a level-4 caster, which the AI works toward: its Adepts study at home until level 4, research adds 300 for each of them near it to the tech the upgrade needs (`magic::school_tech_value`), leaders with the Arcane or Summoner trait head for Sorcery (`traits::arcane_path`), and `units::upkeep` pays the upgrade ahead of a soldier's. Once it exists it is a full caster: a city mage or a war wizard with the stacks (`casters.rs`), its spheres raised to the second rank by Channeling II, map spells cast by `magic.rs` before attacks and at the end of the turn; its battle spells and bound summon need no decision.

### Shaman (`UNIT_SHAMAN`)
*Arcane, tier 2 · 90 hammers · HP 35, attack 30, defense 15, 1 move, work rate 300 · Knowledge of the Ether, no building · Doviello and Clan of Embers, replaces the Adept · Channeling I free; upgrades to the Mage*

**What it does.** The barbarian civilizations' Adept, identical in its sheet (but speed 3) and abilities but needing no Mage Guild: any city can train it once Knowledge of the Ether is known.

**Playing it well.** Cheap future Mages for civilizations whose armies are otherwise all melee: a couple of Shamans that grow into Mages with Fire or Death give a Doviello or Clan army the ranged softening it lacks.

**AI: Directed.** The Doviello and the Clan of Embers keep casters (`civs::unique_casters`): their most productive unthreatened city trains Shamans as casters up to (cities + 2) / 2 while a unit is affordable (no guild to build first). They move and cast as casters (`magic::caster_target`, `magic.rs`), choose spheres by the spells they open, and are upgraded to Mages at level 4 when Sorcery and gold allow (`units::upkeep`). Docs/AI.md measured Shamans in 20% -> 80% (Doviello) and 10% -> 70% (Clan) of games once this was in.

### Wizard (`UNIT_WIZARD`)
*Arcane, tier 3 · 120 hammers · HP 35, attack 40, defense 20, 1 move, work rate 300 · Sorcery, level 4 (upgrade only) · Amurites, replaces the Mage · Channeling I-II and Spellstaff free; upgrades to the Archmage*

**What it does.** The Amurite Mage, with a Spellstaff: casting Spellstaff (it ignores the "has cast" mark) consumes the staff and restores the Wizard's spell for the turn, one extra cast once.

**Playing it well.** Save the staff for the turn that needs a second map spell. Otherwise a Mage.

**AI: Directed.** The Amurites train Adepts on purpose (`civs::unique_casters`, Mage Guild first) and upgrade them into Wizards at level 4 (`units::upkeep`); research gets 1500 for the tech that completes it (`civs::unique_unit_tech_value`). The AI never casts Spellstaff: `magic.rs` models it (it removes a promotion) but sees no effect on any unit in it (value 0, `magic::turn_value`), and FfH's terms count the lost Spellstaff promotion (`ai_weight` 150) against it (`casting::ffh_value`), so the extra cast is never taken. The Wizard otherwise casts and moves as a caster.

## Disciples


### Mender (`UNIT_NOVICE`)
*Disciple, tier 1 · 30 hammers · HP 35, attack 20, defense 10, 1 move · an Herbalist in the city, no tech or religion · this game's, not FFH2's · every civilization but the Grigori, the Mercurians, the barbarians and the Malakim (the Lightbringer) · upgrades to the Disciple of any religion its owner can train*

**What it does.** The disciple line's root, serving no god (displayed as the Mender since 2026-12-01, the owner's decision; its type is still `UNIT_NOVICE`), trained only in a city with an Herbalist. The Bannor and the Elohim start with one in their first squad (docs/START.md): the Lightbringer's sheet (HP 35, ATK 20, DEF 10, MDEF 25, ACC 90, EVA 5, CRIT 5, speed 3), the Disciples' rows (1 strike from the front, 2 heals from the middle and the rear, each a SWEEP), heal 45% (the Disciples' 60%). No religion, so it spreads none and is no missionary; no free promotion (no Medic). It upgrades to a Disciple only where its owner could train that Disciple: the religion's tech, and the religion in the upgrading city (`city_can_upgrade`).

**Playing it well.** From behind the Warriors it heals the squad's most hurt unit and the rest of that row during the battle; it turns a won fight into one the squad walks away from. When the state religion comes, upgrade it into that religion's Disciple.

**AI: Incidental.** No production step trains it: `production::best_unit` never picks it (by its power, attack or city defence, it is weaker than the Warrior), and since 2026-12-05 `production::back_row_unit` leaves out a unit whose action from the row it prefers is a heal (`GameData::engage_kind`), so the tier-1 back places go to the Slinger and the Mystic (docs/AI_LOG.md, "The tier-1 back row without healers": in the battle lab three Warriors with two Menders beat five Warriors 22.8% of the time, with two Slingers 55%). The AI has one from its starting squad (the Bannor and the Elohim) and plays it as an army unit; it upgrades to a Disciple like any unit (`units::upkeep`), where the rules allow it.

### Acolyte (`UNIT_DISCIPLE_THE_ORDER`)
*Disciple, tier 2 · 60 hammers · HP 35, attack 30, defense 15, 1 move · Orders from Heaven, a Temple of the Order in a city with the Order · every civilization · Medic I free; upgrades to the Confessor or the Crusader*

**What it does.** The Order's missionary: it can spread the Order to a city (a 40% base chance, halved in another team's city, plus a bonus the fewer religions the city has; the disciple is used up whether it succeeds or not), create a Great Work (+20 culture and the end of the city's occupation, used up) and heal the stack it travels with (Medic I, +10% healing on its plot). Like every disciple it cannot pillage. With the Order as your state religion, each city of yours it spreads to, however it does, has a 75% chance to give a free Acolyte, or a Crusader once you know Fanaticism (`ev_religion_spread`). An Infernal city loses the Order at its next turn.

**Playing it well.** Spread the Order to your own cities early (temples, priests and the religion's happiness), and through open borders to neighbours to build its holy city's income and diplomatic ties. Keep one or two with stacks for healing, and let a surviving Acolyte grow into a Confessor or, with metal, a Crusader.

**AI: Valued.** The missionary step of `production::decide` (step 10, after the buildings worth building) trains one disciple at a time, as `UNITAI_MISSIONARY`, while one of our cities lacks the state religion and no missionary of that religion is alive or in training (`production::missionaries_of`; one of another religion does not count): `production::best_missionary` takes the first unit that spreads it. The Missionary role (`units::missionary`) walks it to the most populous of our cities without the religion within 10 turns that it has a way to (over safe territory, else through open borders or unrevealed land) and spreads there. Once the religion's holy city is ours and has its shrine (`units::abroad_religion`), missionaries also go abroad: with none of that religion alive and a foreign city to convert within 15 plots on the landmass (at peace, open borders, a city that lets the religion in and whose civilization does not drop it, as the Infernals drop the Order: `units::abroad_city`), production trains one weighed like a building worth 60 (`MISSIONARY_ABROAD_VALUE`, the shrine's gold for a converted city at the odds of spreading), and when none of our cities lacks the religion the Missionary role walks it there, a city with no religion first. It never creates a Great Work (only great people pursue a culture goal, `victory::great_work`) and never travels with a stack for its Medic. It also passes the Defense role but loses it to the city's ordinary defenders (city defense 150 against a Warrior's 375 for 25 hammers). Missionary-AI disciples below level 2 cannot upgrade (the rules' AI-only gate in `unit_can_upgrade`), and they are spent on spreading, so the Order's priests rarely come this way.

### Confessor (`UNIT_PRIEST_OF_THE_ORDER`)
*Disciple, tier 3 · 120 hammers · HP 35, attack 40 +10 holy, defense 20, 1 move · Priesthood, a Temple of the Order, the Order as state religion · every civilization · Channeling II, Divine, Medic I-II, Spirit Guide free; upgrades to the Prior, Paladin, Druid or Eidolon*

**What it does.** The Order's priest. Its spells: Bless (the Blessed promotion on every living unit in its stack: +10 holy attack and defense, removed after its next battle), Cure Disease (Medic II: removes Diseased, Plagued and Withered from its plot) and Found Temple of the Order (it builds the temple and spreads the Order, sacrificing itself; `allow_ai` off). Spirit Guide passes half its experience to another of our units when it dies; its Medic promotions speed healing on its plot. It gains experience on its own up to the 30 its Channeling II gives, slowly enough that level 6 for the Prior takes about 190 turns from nothing.

**Playing it well.** A support unit for an Order army: bless the attack stack before a war against demons or undead, heal the stack, and keep it out of the front line. Its upgrade choice depends on alignment: a Good civilization turns it into a Paladin (and keeps its spells, but not Found Temple), otherwise the Prior at level 6.

**AI: Valued.** At war a safe city trains it as a priest once the first army and the workers are there (`production::priest`: one, a second from ten attackers, while a unit is affordable), and it plays as a caster (`units::caster`): `magic::caster_target` takes it to the operation's front (a blessing makes it a combat caster, `magic::combat_caster`), else to stacks and garrisons without its blessing. It casts Bless on units that lack it and Cure Disease where a unit is diseased, both valued by `magic.rs` (`magic::ours_worth`, `reached_value`), never Found Temple. Nothing takes it to an army because that army is about to fight demons. Its upgrade goes to the strongest target by attack (`units::upkeep`: a Paladin or Eidolon before a Prior). Upgraded to a Paladin, Eidolon or Druid it fights in the army (`production::soldier_from_healer`).

### Crusader (`UNIT_CRUSADER`)
*Disciple, tier 3 · 120 hammers · HP 60, attack 60 +10 holy, defense 60, 1 move · Fanaticism, a Temple of the Order, the Order as state religion, Copper, Iron or Mithril · every civilization · Demon Slaying I, Immune to Disease, Medic I free; upgrades to the Paladin*

**What it does.** The Order's holy soldier: a Champion's sheet (attack and defense 60) with 10 holy attack and defense, +40% against demons (Demon Slaying I), immune to Diseased and Plagued, and a healer for its stack.

**Playing it well.** The answer to the Ashen Veil, the Infernals and demon summons, and to their disease: send Crusaders where Diseased Corpses and plague have been spread, and against Eidolons and Balors. Against ordinary armies it is a decent Champion that heals.

**AI: Valued.** Trained for the Defense and Attack roles (`production::role_ok`: `ATTACK`, `CITY_COUNTER`, `COUNTER` in its `UnitAIs`) by power per hammer, holy attack included (700 against the Champion's 600: `production::type_city_defense`, `best_unit`); it then fights as an army unit (`military::army`, the siege operation in `campaign.rs`) or garrisons. Demon Slaying, the disease immunity and the Medic do not count in its power, and no one sends it against demons in particular.

### Cultist (`UNIT_PRIEST_OF_THE_OVERLORDS`)
*Disciple, tier 3 · 120 hammers · HP 35, attack 50, defense 25, 1 move · Priesthood, a Temple of the Overlords, the Octopus Overlords as state religion · every civilization · Channeling II, Divine, Medic I-II, Water Walking free; upgrades to the Speaker, Paladin, Druid or Eidolon*

**What it does.** The Overlords' priest, walking on water (Water Walking: amphibious and crossing rivers freely). Its spells: Cure Disease, Found Temple of the Overlords (`allow_ai` off) and Tsunami (`allow_ai` off: range 2: damages units and can destroy improvements on water and coast, and it can only be cast next to water). It gains experience on its own up to 30.

**Playing it well.** Use its water walking to strike coastal cities and stacks from the sea, and Tsunami against units on coast plots before a landing. It levels by itself toward the Speaker.

**AI: Valued.** At war a safe city trains it as a priest once the first army and the workers are there (`production::priest`: one, a second from ten attackers, while a unit is affordable); it marches with a stack whose squads have a free place, to heal (`magic::healer`, `magic::healer_room`), else watches one of our cities (`casters::watch_city`). It never uses the water walking. Of its spells only Cure Disease is cast (by `magic.rs` when a unit on its plot is diseased); Tsunami and Found Temple are `allow_ai` off.

### Disciple of Leaves (`UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES`)
*Disciple, tier 2 · 60 hammers · HP 35, attack 30, defense 15, 1 move · Way of the Forests, a Temple of Leaves in a city with the Fellowship · every civilization · Medic I free; upgrades to the Priest of Leaves or the Ranger*

**What it does.** As the Acolyte, for the Fellowship of Leaves: spreads it (40% base), creates a Great Work (+20 culture), heals its stack, cannot pillage.

**Playing it well.** As the Acolyte; a surviving one upgrades into a Priest of Leaves or a Ranger.

**AI: Valued.** As the Acolyte: the missionary step trains one at a time for the state religion and it spreads in our own cities, abroad once our shrine stands (`units::missionary`); no Great Work, no healing duty, rarely an upgrade. Its `ai_weight` of -20 makes it lose the Defense role even more surely.

### Druid (`UNIT_DRUID`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 80, defense 40, 2 moves, -20% city attack, carries 1 bird · Commune with Nature, a Grove in the city, Neutral alignment · every civilization but the Luchuirp and the Khazad (Dwarven Druid), the Grigori (Luonnotar) and the Clan of Embers (Lizardman Druid) · national unit, 4 at most · Channeling I-III, Medic I, Nature I free*

**What it does.** A strong, mobile nature priest: it moves through impassable terrain (peaks), gets better results from tribal villages, has +50% against animals and an affinity for Nature mana (+10 per mana), and starts with all three Channeling promotions and Nature I. Its career is a disciple's, so since 2026-12-20 it learns no further spell of Nature or any other sphere. Its own spells: Entangle (range 1, resistable: enemy units, not flying ones, cannot move on their next turn) and Treetop Defense (in a forest: our units on its plot get five turns of fortification). With no SPELL rows, it casts Nature I's Thornlash (poison damage) once as its innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells"). It gains experience on its own up to 90.

**Playing it well.** Neutral civilizations' elite: Entangle a stack before it reaches your lines or to pin defenders before a siege, fortify a forest line with Treetop Defense, and use the peaks to flank. Its -20% city attack makes it a poor city assaulter; use it to clear the field.

**AI: Valued.** It passes the Attack role (`UNITAI_ATTACK` in `UnitAIs`; its default `EXPLORE` keeps it out of Defense) and is scored by power per hammer with its moves (`production::best_unit`), which suits an attack-80, 2-move unit; the Grove comes through `production::enabler_building` when the Druid is a third stronger than the city's best attacker. Trained as an attacker it fights as an army unit (`military::army`, `campaign.rs`). Entangle is valued by `magic.rs` (immobility on enemies that can attack, `magic::reached_value`) at the end of the turn and before strikes; Treetop Defense only by its `ai_weight` of 10 when nothing else is worth casting (`casting::ffh_value`). Its peak movement and village bonus are not used on purpose.

### Druid (`UNIT_LIZARDMAN_DRUID`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 80, defense 40, 2 moves, -20% city attack · Feral Bond, Priesthood, a Grove, Neutral alignment · Clan of Embers (and the barbarians), replaces the Druid · national unit, 4 at most · Channeling I-III, Lizardman, Medic I, Nature I free*

**What it does.** The Clan's Druid: the Druid's body and Nature magic with the Lizardman race (amphibious, crosses rivers freely, +10% attack and defense and double moves in marsh, 10% poison resistance), but without Entangle (which only `UNIT_DRUID` casts); Treetop Defense and the innate Thornlash remain.

**Playing it well.** As the Druid, minus the pinning spell: a mobile attack-80 fighter for the Clan's marsh-and-river fronts.

**AI: Valued.** As the Druid: the Attack role and `enabler_building`'s Grove, an army unit, Treetop Defense by its weight of 10, sphere spells by `magic.rs`.

### Dwarven Druid (`UNIT_DWARVEN_DRUID`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 80, defense 40, 2 moves, -20% city attack · Feral Bond, Priesthood, a Grove, Neutral alignment · Luchuirp and Khazad, replaces the Druid · national unit, 4 at most · Channeling I-III, Dwarven, Earth I, Medic I free*

**What it does.** The dwarves' Druid commands earth instead of nature: Earth I instead of Nature I (Earth affinity +10 per mana), the Dwarven race (double moves in hills, 25% poison resistance), and two spells of its own: Crush (the plot within 2 that holds the most enemy units and no one else takes 50 physical damage on each unit, to at most 75%) and Wall of Stone (a city building, +25% defense and 25 bombard defense, kept only while a caster who can cast it stays in the city). With no SPELL rows, it casts Earth I's Tremor, a hex on the enemy front row, once as its innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** Crush is a strong pre-assault strike on an enemy stack two plots away; Wall of Stone turns a threatened frontier city into a fortress as long as the Druid stays. It never learns more of Earth: its career is a disciple's.

**AI: Valued.** The Attack role and the Grove as for the Druid. Crush is one of the Python spells `magic.rs` models (`Py::Crush`: 50 damage, limit 75, on the best enemy-only plot within 2), cast before strikes and at the end of the turn; Wall of Stone is valued as a quarter of the building's value in its city (`magic::turn_value`), and a caster that keeps a `requires_caster` building stays (`magic::caster_target`, `upkeep_value`). As an army unit it is not held in a city for the wall, though.

### Ecclesiastic (`UNIT_DISCIPLE_EMPYREAN`)
*Disciple, tier 2 · 60 hammers · HP 35, attack 30, defense 15, 1 move · Honor, a Temple of the Empyrean in a city with the Empyrean · every civilization · Medic I free; upgrades to the Vicar*

**What it does.** As the Acolyte, for the Empyrean: spreads it (40% base), creates a Great Work (+20 culture), heals its stack.

**Playing it well.** As the Acolyte; it upgrades into the Vicar, whose Revelation finds hidden units.

**AI: Valued.** As the Acolyte: one at a time for the state religion, our own cities and, once our shrine stands, abroad (`units::missionary`); no Great Work, rarely an upgrade.

### Eidolon (`UNIT_EIDOLON`)
*Disciple, tier 4 · 240 hammers · HP 60, attack 110 +40 unholy, defense 110, 1 move · Malevolent Designs, Evil alignment, Iron or Mithril · every civilization · national unit, 4 at the normal cost, then 500% each · Demon and March free; +1 to the Armageddon counter*

**What it does.** The evil counterpart of the Paladin: a demon (immune to death, poison and unholy damage, fearless, weak to holy damage, +10% on hell terrain) of attack 110 +40 unholy that heals every turn wherever it is (March: +10% healing in friendly, neutral and enemy land, even after moving). Melee units and priests can upgrade into it and keep their promotions and divine spells, except Bronze, Iron and Mithril Weapons (an Eidolon carries none), a priest's Found Temple, and a Mauler, Berserker, Breacher or Physician archetype, which does not fit an Eidolon: it is lost and its slot is open again.

**Playing it well.** Upgrade experienced Champions or priests into Eidolons rather than building them: they keep their promotions (but not their weapon promotions, nor a Mauler, Berserker, Breacher or Physician archetype). March makes it an endless attacker that never needs to stop to heal. Paladins and Crusaders, with holy damage and Demon Slaying, are what kills it.

**AI: Valued.** Trained for the Defense and Attack roles by power per hammer, unholy damage included (`production::best_unit`), and fights as an army unit or garrison; it is also the strongest upgrade by power for an evil civilization's priests and champions (`units::upkeep`). March, the demon resistances and the Armageddon point are not counted.

### High Priest of Leaves (`UNIT_HIGH_PRIEST_OF_LEAVES`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 80, defense 40, 1 move · Theology, Incense, the Fellowship as state religion, level 6 (upgrade only) · every civilization · national unit, 4 at most · Channeling II-III, Divine, Medic I-III free; leaves a civilization without the religion*

**What it does.** The Fellowship's high priest: Bloom (a forest on its plot in our borders, after 2 turns), Cure Disease, Heal (Medic III: 20 hit points to every living unit on its plot and Poisoned removed), Summon Tiger (a permanent tiger: attack and defense 40, 2 moves), Summon Treant (in a forest or ancient forest: a permanent treant, attack and defense 100). Medic III heals its plot and the plots around it +20%.

**Playing it well.** A forest general: plant forests, summon treants on forest plots before a war (each is a permanent unit of attack and defense 100 and 90 HP, for free), and heal the army. Keep it in the stack; a national unit lost is hard to replace.

**AI: Incidental.** Reached only from a level-6 Priest of Leaves (`units::upkeep`), and that upgrade takes the strongest target by power, so a Druid, Paladin or Eidolon of the same priest wins when one is available. Once it exists it casts by `magic.rs`: Heal on its hurt stack (`Py::Heal`), Cure Disease, Summon Tiger and Summon Treant as lasting summons while at war or with enemies about (`magic::summon_value`: attack rating / 10, x 10), Bloom by FfH's flat +10 for a feature (`casting::ffh_value`). As a garrison (the AI it inherits) it is not walked to forests to summon treants.

### High Priest of Winter (`UNIT_HIGH_PRIEST_OF_WINTER`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 60 +30 cold, defense 30, 1 move · Religious Law, level 4 (upgrade only) · Illians · national unit, 4 at most · Channeling I-III, Divine, Ice I, Immune to Cold, Medic I-III, Winterborn free*

**What it does.** The Illian high priest, upgraded from a Priest of Winter (the three of The White Hand ritual, and those trained after it): attack 60 with 30 cold, immune to cold, Winterborn (+10% attack and defense on snow and tundra), Medic III, and spells: Call Blizzard (moves a blizzard from a neighbouring plot onto its own, turning grassland, plains or desert there into tundra), Cure Disease and Heal. With no SPELL rows, it casts Ice I's Chill once as its innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells"); Slow is cast by no unit since 2026-12-08 (Wonder only).

**Playing it well.** Heal your army and spread the blizzards that make Illian land deadly to others. Call Blizzard harms farmland; use it on enemy approaches, not in your own core.

**AI: Incidental.** The Illians build The White Hand in one of their two most productive cities (`civs/illians.rs`), a Tolerant leader in a captured Illian city (`captured_ritual`); its priests are army units (their default `UNITAI_RESERVE`) and become High Priests of Winter only when one reaches level 4 and the upgrade is affordable (`units::upkeep`). Heal and Cure Disease are valued by `magic.rs` (Slow, Wonder only, is worth 0); Call Blizzard is cast by its `ai_weight` of 50 whenever a blizzard is adjacent and nothing is worth more (`casting::ffh_value`), whatever farmland it turns to tundra.

### Lightbringer (`UNIT_LIGHTBRINGER`)
*Disciple, tier 1 · 30 hammers · HP 35, attack 20, defense 10, 1 move · an Herbalist in the city, no tech · Malakim (their Mender) · Sentry free; upgrades to any of the six disciples*

**What it does.** The Malakim's Mender (since 2026-11-29 it is of the Mender's class, `UNITCLASS_NOVICE`; FFH2's own class is gone), trained only in a city with an Herbalist: the Mender's rows (1 strike from the front, 2 heals from the middle and the rear, each a SWEEP) and heal 45%, with +1 sight (Sentry), unable to pillage, and able to upgrade into the disciple of whatever religion the Malakim adopt. One is in the Malakim's starting squad (docs/START.md).

**Playing it well.** Behind the Warriors it heals a row of the squad; between fights, post it on a hill around your land to watch for barbarians and stop them spawning in the fog, then upgrade it into the disciple of your religion when it comes.

**AI: Incidental.** As the Mender: no production step trains it (`production::back_row_unit` leaves out healers since 2026-12-05), so the Malakim have the one of their starting squad, played as an army unit and upgraded by `units::upkeep`. No fog-busting posts (tried and reverted, docs/AI_LOG.md).

### Luonnotar (`UNIT_LUONNOTAR`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 100, defense 50, 1 move · Arcane Lore, level 4 (upgrade only) · Grigori, replaces the Druid · national unit, 4 at most · Channeling II-III, Inquisitor, Magic Immune, Medic I free*

**What it does.** The Grigori's top disciple, upgraded from a Grigori Medic or a priest at level 4: attack 100, defense 50, +50% against disciple units, immune to spells cast on the map and to auras (and half resistant to cold, death, fire and lightning damage), a healer, and Inquisition (in a city of ours or of a civilization with our state religion: removes every non-state religion that is not a holy city there, with its buildings; takes 3 turns).

**Playing it well.** A strong, spell-proof field unit and the Grigori's religion cleaner: inquisition conquered cities to rid them of foreign temples and unrest, and use it against priest-heavy armies.

**AI: Incidental.** The Grigori train Medics at war (`civs/grigori.rs`: one per 4 attackers, at most 3, as army units), and a level-4 Medic is upgraded into the Luonnotar when gold allows (`units::upkeep`). It then fights as an army unit. Inquisition is never cast: it is an ability `magic.rs` does not model and FfH's terms give it 0 (`casting::ffh_value`).

### Luridus (`UNIT_HIGH_PRIEST_OF_THE_EMPYREAN`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 60 +10 fire +10 holy, defense 30, 1 holy, 1 move · Theology, Incense, the Empyrean as state religion, level 6 (upgrade only) · every civilization · national unit, 4 at most · Channeling II-III, Divine, Medic I-III free*

**What it does.** The Empyrean high priest: Crown of Brilliance (since 2026-11-06 a battle spell, holy power 100 with a splash, never cast on the map; with no SPELL rows, it casts it once as its innate spell as the battle opens, at 15% of its attack as magic: docs/ENGAGEMENTS.md, "Battle spells"), Revelation (range 3: strips other teams' units of hidden and invisible status, destroys their illusions and dispels enemies' blessings; only when such a unit is within 3), Cure Disease and Heal.

**Playing it well.** A healer in the squad's back rows. Revelation is the counter to Svartalfar illusions, hidden assassins and pirates.

**AI: Incidental.** Reached only by upgrading a level-6 Vicar, after stronger targets (`units::upkeep`). Its map spells are valued by `magic.rs`: Revelation as a dispel, Heal and Cure Disease on our hurt and diseased units; the rules cast Crown of Brilliance (innate) with no AI decision.

### Monk (`UNIT_MONK`)
*Disciple, tier 3 · 120 hammers · HP 60, attack 60, defense 60, 2 moves · Priesthood, no building · Elohim · Demon Slaying I, Medic I free; upgrades to the Immortal or the Paladin*

**What it does.** The Elohim's mobile holy fighter: attack and defense 60 and 2 moves, +40% against demons, a healer for its stack, trainable in any city without a temple.

**Playing it well.** Fast stack healers and demon hunters for a peaceful Elohim, good escorts and a quick reaction force; upgrade the experienced ones into Paladins.

**AI: Valued.** Trained for the Defense and Attack roles by power per hammer, its second move counted (Attack 750 against the Champion's 600 for the same 120 hammers: `production::best_unit`), and used as an army unit or garrison. Demon Slaying and the Medic are not counted.

### Paladin (`UNIT_PALADIN`)
*Disciple, tier 4 · 240 hammers · HP 60, attack 110 +30 holy, defense 110, 1 move · Righteousness, Good alignment, Iron or Mithril · every civilization · national unit, 4 at the normal cost, then 500% each · Courage, Demon Slaying I, Immune to Disease, Medic I free*

**What it does.** The good civilizations' elite: attack and defense 110 with 30 holy attack and defense, +40% against demons, immune to disease, fearless (Courage, +10% healing on its plot), a healer. Many units upgrade into it (champions, crusaders, monks, priests), keeping their promotions and divine spells, except Bronze, Iron and Mithril Weapons (a Paladin carries none), Found Temple, and a Mauler, Berserker, Breacher or Physician archetype, whose slot is open again.

**Playing it well.** Upgrade your best Champions, Crusaders and priests into Paladins rather than building them. They lead the army against evil civilizations and their demons and undead.

**AI: Valued.** Trained for the Defense and Attack roles by power per hammer, holy attack included (1400), then an army unit or garrison; and the strongest upgrade by power for a good civilization's priests, crusaders and monks (`units::upkeep`). Demon Slaying, Courage and the disease immunity are not counted.

### Paramander (`UNIT_PARAMANDER`)
*Disciple, tier 3 · 120 hammers · HP 60, attack 70, defense 70, 1 move · Fanaticism, a Temple of Kilmorph, Copper, the Runes of Kilmorph as state religion · every civilization · Demon Slaying I, Medic I free; upgrades to the Paladin*

**What it does.** The Runes of Kilmorph's soldier: attack and defense 70 for 120 hammers, +40% against demons, a healer. It is also the upgrade of the Soldier of Kilmorph and the Thane.

**Playing it well.** A strong mid-game defender and attacker for Kilmorph civilizations with copper: one of the strongest units per hammer of its tier.

**AI: Valued.** Trained for the Defense and Attack roles by power per hammer (700 against the Champion's 600 for the same 120: `production::best_unit`), then an army unit or garrison; Demon Slaying and the Medic not counted.

### Priest of Leaves (`UNIT_PRIEST_OF_LEAVES`)
*Disciple, tier 3 · 120 hammers · HP 35, attack 50, defense 25, 1 move · Priesthood, a Temple of Leaves, the Fellowship as state religion · every civilization · Channeling II, Divine, Medic I-II free; upgrades to the High Priest of Leaves, Paladin, Druid or Eidolon*

**What it does.** The Fellowship's priest: Bloom (a forest on its plot in our borders, after 2 turns), Cure Disease, Summon Tiger (a permanent tiger, attack and defense 40, 2 moves, which cannot move on the turn it is summoned) and Found Temple of Leaves (`allow_ai` off). It gains experience on its own up to 30.

**Playing it well.** Plant forests where they help (Fellowship buildings and elves love them), keep one Tiger per caster in the field and summon another when one is lost, heal the army.

**AI: Valued.** At war a safe city trains it as a priest once the first army and the workers are there (`production::priest`: one, a second from ten attackers, while a unit is affordable), and it plays as a caster (`units::caster`), which has no combat spell (`magic::combat_caster` leaves out lasting summons): it marches with a stack whose squads have a free place, to heal (`magic::healer`, `magic::healer_room`), else watches one of our cities (`casters::watch_city`). Upgraded to a Paladin, Eidolon or Druid it fights in the army (`production::soldier_from_healer`). It casts Summon Tiger at war or with enemies about (`magic::summon_value`, attack rating / 10, x 10 for a lasting summon), and the tigers join the army as attackers; Cure Disease when needed; Bloom by FfH's +10 when nothing else is worth casting. Never Found Temple.

### Prior (`UNIT_HIGH_PRIEST_OF_THE_ORDER`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 60 +20 holy, defense 30, 1 move · Theology, Incense, the Order as state religion, level 6 (upgrade only) · every civilization · national unit, 4 at most · Channeling II-III, Divine, Medic I-III free*

**What it does.** The Order's high priest: Bless and Cure Disease like the Confessor, Heal (20 hit points to every living unit on its plot), and Unyielding Order (in one of our cities: ends the occupation timer and the hurry anger, and a building that removes unhappiness and maintenance there while a caster who knows it stays).

**Playing it well.** Park it in a freshly conquered or rioting city: Unyielding Order ends the resistance at once and keeps it content. Otherwise a healer and blesser for the army.

**AI: Incidental.** Only by upgrading a level-6 Confessor, after the Paladin, Druid or Eidolon when one is available (`units::upkeep`). Unyielding Order is valued as a quarter of its building's value (`magic::turn_value`: the end of unhappiness, and the -100% maintenance as gold), and a caster keeping it stays in its city (`magic::upkeep_value`); the occupation-ending effect is Python and not valued, so it is not brought to conquered cities. Bless, Heal and Cure Disease by `magic.rs`.

### Profane (`UNIT_HIGH_PRIEST_OF_THE_VEIL`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 60 +20 unholy, defense 30, 1 move · Theology, Incense, the Ashen Veil as state religion, level 6 (upgrade only) · every civilization · national unit, 4 at most · Channeling II-III, Divine, Medic I-III free*

**What it does.** The Ashen Veil's high priest: Ring of Flames (15 fire damage, to at most 40%, on every unit within 1, and it sets the forests and jungles around on fire; it declares war on a neutral it hurts), Hellfire (for an Infernal caster only: a Hellfire improvement on a land plot with no city or improvement and no other Hellfire within 2; an AI only outside its own land), Summon Balor (a bound summon: a Balor fights in each of its battles), Cure Disease and Heal. With no SPELL rows, it also casts Ring of Flames once as its innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** A front-line destroyer for the Veil: Ring of Flames on stacks adjacent to it, a Balor in every battle it fights, and heal the army. Mind the war it declares on anyone caught in the flames.

**AI: Incidental.** Only by upgrading a level-6 Ritualist, after stronger targets (`units::upkeep`). Its combat spells are valued by `magic.rs`: Ring of Flames as damage (never where it would hit a neutral, `magic::reached_value`), its Balor is a bound summon the rules call into its battles, no AI decision; Hellfire, castable only by an Infernal Profane, by FfH's +10 for an improvement; Heal and Cure Disease on hurt units.

### Ritualist (`UNIT_PRIEST_OF_THE_VEIL`)
*Disciple, tier 3 · 120 hammers · HP 35, attack 40 +10 unholy, defense 20, 1 move · Priesthood, a Temple of the Veil, the Ashen Veil as state religion · every civilization · Channeling II, Divine, Medic I-II, Unholy Taint free; upgrades to the Profane, Paladin, Druid or Eidolon*

**What it does.** The Veil's priest. Unholy Taint weakens it (-10 and -25% attack and defense, -25% magic defense, +10 unholy attack and defense, +10% magic and spell damage, 25% unholy resistance). Spells: Ring of Flames (15 fire damage, to at most 40%, on every unit within 1, burning the woods around), Cure Disease and Found Temple of the Veil (`allow_ai` off). With no SPELL rows, it also casts Ring of Flames once as its innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells"). It gains experience on its own up to 30.

**Playing it well.** Bring it next to an enemy stack and burn it before your attack; it is a poor fighter itself. Level it toward the Profane.

**AI: Valued.** At war a safe city trains it as a priest once the first army and the workers are there (`production::priest`: one, a second from ten attackers, while a unit is affordable), and it plays as a caster (`units::caster`): with a damage spell it is a combat caster (`magic::combat_caster`) and goes to the operation's front (`magic::caster_target`). Upgraded to a Paladin, Eidolon or Druid it fights in the army (`production::soldier_from_healer`). Ring of Flames is valued by `magic.rs` and cast on adjacent enemies (never when a neutral would be hit). Cure Disease when needed, never Found Temple.

### Runekeeper (`UNIT_HIGH_PRIEST_OF_KILMORPH`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 70 +10 holy, defense 35, 1 move · Theology, Gems, the Runes of Kilmorph as state religion, level 6 (upgrade only) · every civilization · national unit, 4 at most · Channeling II-III, Divine, Medic I-III free*

**What it does.** Kilmorph's high priest: Earthquake (every plot within 1: units lose their fortification, a quarter of each city's buildings and improvements may be destroyed, and it declares war on the owners of cities and improvements it hits; for the AI only when every owned plot in range belongs to a team at war with it), Shield of Faith (+10% attack and +30% defense and magic defense for its stack's units, lasting), Cure Disease and Heal.

**Playing it well.** Shield the army before a war, heal it, and quake an enemy city from an adjacent plot to strip its defenses and buildings before the assault.

**AI: Incidental.** Only by upgrading a level-6 Stonewarden, after stronger targets (`units::upkeep`). Shield of Faith is valued by `magic.rs` as a lasting blessing on the units that lack it; Earthquake before a strike at 15 per enemy unit in the target city the caster stands next to (`magic::py_value`; 0 from farther away, since 2026-12-23); Heal and Cure Disease when needed.

### Savant (`UNIT_DISCIPLE_THE_ASHEN_VEIL`)
*Disciple, tier 2 · 60 hammers · HP 35, attack 30, defense 15, 1 move · Corruption of Spirit, a Temple of the Veil in a city with the Veil · every civilization · Medic I free; upgrades to the Ritualist or the Mage*

**What it does.** The Veil's disciple: it spreads the Ashen Veil (40% base), heals its stack, and instead of a Great Work it can "discover": it is used up for 15 research points toward a technology (scaled by game speed), a token amount next to a great person's lightbulb. It is the only disciple that can upgrade into an arcane unit, the Mage.

**Playing it well.** Spread the Veil; the discovery is not worth a unit, but a Savant kept with a stack can level into a Ritualist or, outside the Mage Guild path, a Mage.

**AI: Valued.** As the Acolyte: the missionary step trains one at a time for the state religion and it spreads in our own cities, abroad once our shrine stands. It never discovers a technology (only great people use `MISSION_DISCOVER`, `units::great_person`) and is rarely upgraded (spent on spreading; the missionary upgrade gate).

### Speaker (`UNIT_HIGH_PRIEST_OF_THE_OVERLORDS`)
*Disciple, tier 4 · 240 hammers · HP 35, attack 70 +10 unholy, defense 35, 1 move · Theology, Incense, the Octopus Overlords as state religion, level 6 (upgrade only) · every civilization · national unit, 4 at most · Channeling II-III, Divine, Medic I-III free*

**What it does.** The Overlords' high priest: Summon Kraken (next to water: a permanent 17-strength, 4-move sea monster), Tsunami (`allow_ai` off), Cure Disease and Heal.

**Playing it well.** Raise a kraken fleet from the coast: each cast is a permanent ship-killer that dominates the seas around, and Tsunami hits coastal stacks and improvements.

**AI: Incidental.** Only by upgrading a level-6 Cultist, after stronger targets (`units::upkeep`). Summon Kraken is valued as a lasting summon while at war or with enemies about (`magic::summon_value`); the krakens it makes play as warships (`warships::play`). Tsunami is refused to the AI; Heal and Cure Disease when needed.

### Stonewarden (`UNIT_PRIEST_OF_KILMORPH`)
*Disciple, tier 3 · 120 hammers · HP 35, attack 50, defense 25, 1 move · Priesthood, a Temple of Kilmorph, the Runes of Kilmorph as state religion · every civilization · Channeling II, Divine, Medic I-II free; upgrades to the Runekeeper, Paladin, Druid or Eidolon*

**What it does.** Kilmorph's priest: Shield of Faith (+10% attack and +30% defense and magic defense for its stack's units, until dispelled), Cure Disease and Found Temple of Kilmorph (`allow_ai` off). It gains experience on its own up to 30.

**Playing it well.** Shield every stack before a war and every garrison under threat; a lasting +30% defense on a whole stack is one of the best blessings of its tier.

**AI: Valued.** At war a safe city trains it as a priest once the first army and the workers are there (`production::priest`: one, a second from ten attackers, while a unit is affordable), and it plays as a caster (`units::caster`): `magic::caster_target` takes it to the operation's front (a blessing makes it a combat caster, `magic::combat_caster`), else to garrisons and stacks whose units lack Shield of Faith (`magic.rs`, a lasting blessing: `magic::ours_worth`). Upgraded to a Paladin, Eidolon or Druid it fights in the army (`production::soldier_from_healer`). Cure Disease when needed, never Found Temple.

### Thane of Kilmorph (`UNIT_DISCIPLE_RUNES_OF_KILMORPH`)
*Disciple, tier 2 · 60 hammers · HP 35, attack 30, defense 15, 1 move · Way of the Earthmother, a Temple of Kilmorph in a city with the Runes · every civilization · Medic I free; upgrades to the Stonewarden or the Paramander*

**What it does.** As the Acolyte, for the Runes of Kilmorph: spreads it (40% base), creates a Great Work (+20 culture), heals its stack.

**Playing it well.** As the Acolyte; with copper a surviving Thane upgrades into the strong Paramander.

**AI: Valued.** As the Acolyte: one at a time for the state religion, our own cities and, once our shrine stands, abroad; `ai_weight` -20; no Great Work, rarely an upgrade.

### Vicar (`UNIT_PRIEST_OF_THE_EMPYREAN`)
*Disciple, tier 3 · 120 hammers · HP 35, attack 40 +10 holy, defense 20, 1 move · Priesthood, a Temple of the Empyrean, the Empyrean as state religion · every civilization · Channeling II, Divine, Medic I-II free; upgrades to the Luridus, Paladin, Druid or Eidolon*

**What it does.** The Empyrean's priest: Revelation (range 3: strips other teams' units of hidden and invisible status, destroys their illusions and dispels enemies' blessings; castable only when such a unit is within 3), Cure Disease and Found Temple of the Empyrean (`allow_ai` off). It gains experience on its own up to 30.

**Playing it well.** The detector: keep one with each army and in border cities against Svartalfar illusions, and Sidar ghosts.

**AI: Valued.** At war a safe city trains it as a priest once the first army and the workers are there (`production::priest`: one, a second from ten attackers, while a unit is affordable); it marches with a stack whose squads have a free place, to heal (`magic::healer`, `magic::healer_room`), else watches one of our cities (`casters::watch_city`). Revelation is valued by `magic.rs` as a dispel of enemy blessings in range (`magic::reached_value`), so a Vicar casts it when such units come within 3 of it. Cure Disease when needed, never Found Temple.

### Zealot (`UNIT_DISCIPLE_OCTOPUS_OVERLORDS`)
*Disciple, tier 2 · 60 hammers · HP 35, attack 30, defense 15, 1 move · Message from the Deep, a Temple of the Overlords in a city with the Overlords · every civilization · Medic I free; upgrades to the Cultist or the Stygian Guard*

**What it does.** As the Acolyte, for the Octopus Overlords: spreads it (40% base), creates a Great Work (+20 culture), heals its stack.

**Playing it well.** As the Acolyte; a surviving one becomes a Cultist or a Stygian Guard.

**AI: Valued.** As the Acolyte: one at a time for the state religion, our own cities and, once our shrine stands, abroad; `ai_weight` -20; no Great Work, rarely an upgrade.

## Naval

### Airship (`UNIT_AIRSHIP`)
*Naval combat type, land domain, tier 4 · 300 hammers · HP 40, attack 30, defense 54, 3 moves, Flying, carries 6 land units · Astronomy, Engineering and Iron or Mithril, no Shipyard · Kuriotates (replaces the Queen of the Line)*

**What it does.** A flying transport: it moves over land and water, carries six land units, has a land unit's stat sheet (attack 30, defense 54), and can be built in any city on a landmass of at least 20 tiles, coastal or not. Frigates of the Kuriotates upgrade into it. It levels through the ships' promotions (Combat, Drill, Flanking).

**Playing it well.** It frees the Kuriotates from coasts: an inland city builds the fleet, and six units fly over mountains or straits to land next to an enemy city with no navy able to intercept. Escort it or keep it out of reach; at attack 30 it is no warship.

**AI: Unused.** No production role takes it: `best_unit` asks transports from the sea domain only, and `naval::is_transport_type` requires a sea unit, so no boarding, settler ferry or assault ever uses it. A Kuriotate Frigate does not upgrade to it either: `units::upkeep` leaves out a ship's upgrades to a type that is no ship, and waits for the Man O'War. Research gives its techs no value for it (`civs::unused_carrier`, since 2026-12-23). 

### Arcane Barge (`UNIT_ARCANE_BARGE`)
*Naval, tier 3 · 250 hammers · 8/8, 3 moves, carries 1 · Astronomy and Sorcery · every civilization*

**What it does.** A floating fire mage: 8 strength, 3 moves, room for one unit, and Fire II from birth. It casts its own Fireball (`SPELL_FIREBALL_BARGE`) every turn: a temporary Fireball missile with collateral damage that can bombard a city's guards and soldiers (since 2026-11-05 Fire II's Fireball is a land battle spell, which a ship never fights).

**Playing it well.** Coastal fire support: sail next to an enemy coastal city or a stack on the shore and fireball it each turn before your landing, or burn enemy ships' escorts. It is expensive for its hull; one or two with an invasion fleet pay for themselves.

**AI: Unused.** It passes the Transport role (`production::role_ok`: one cargo slot), where its score (230 for 250 hammers: `best_unit` weighs cargo, moves and attack rating per turn) is a third of the Caravel's per hammer (255 for 100), and the Caravel is always trainable by then (Astronomy requires Optics). The warship step (`warships::production`, attack power squared per turn) also lists it, but its 800 for 250 hammers loses to the Frigate's 1000 for 150 and, without iron, to the Caravel's 700 for 100 below about 100 hammers a turn. So it is practically never trained, and nothing upgrades into it. The Fireball it could cast is modelled for land targets (`magic::summon_value` skips water plots for a land summon).

### Caravel (`UNIT_CARAVEL`)
*Naval, tier 3 · 100 hammers · 7/7, 4 moves, carries 1, Sentry · Optics · every civilization*

**What it does.** The first ocean-going ship: 4 moves, one cargo slot, Sentry (+1 sight), and it can enter rival territory without open borders. Galleys upgrade into it; it upgrades to the Galleon.

**Playing it well.** Map the oceans and meet the other continents early, carry a lone settler to an island, or ferry a scout or hero. It is a poor warship; once Astronomy is in, Galleons carry three times as much.

**AI: Directed.** It serves both of the AI's naval jobs. As a transport (`role_ok` Transport, score 255 for 100 hammers, within a few percent per hammer of the Trireme and Privateer, and the only one of them that needs no resource) it is the ship a port builds for a settler waiting in port for an overseas site and for assault fleets (`production::decide`, `naval::assault_production`; run by `naval::transport`), and research heads for Optics when a settler waits and no port can train a ship (`research::transport_step_tech`: Optics for the Caravel without copper). As a sea explorer (360 for 100) it replaces the Galley once that is obsolete, reveals coasts while our land is full (`naval::sea_explore`), carrying nobody, then becomes a transport once it has no way to anything unknown. Idle as a transport (no settler, army or assault for it), it plays as a warship (`warships::free_transport`; `warships::play`: it attacks enemy ships it beats, escorts invasions, patrols to guard our seas or blockade an enemy's, docs/NAVAL.md section 8), and the warship step can train it where the Frigate is not trainable; its open-borders exploring is used only as the explorer's path allows. It upgrades to the Galleon.

### Frigate (`UNIT_FRIGATE`)
*Naval, tier 3 · 150 hammers · 10/10, 3 moves, bombards 20%, carries 2 · Optics and Iron or Mithril · every civilization*

**What it does.** The first true warship: 10 strength (ships keep FFH2's strength and fight the duel, docs/NAVAL.md), bombards a coastal city (20% of each guard's HP, less the walls' bombard defense, and half that on its soldiers: docs/SIEGES.md, "Bombarding"), fires into battles on the coast next to it (docs/NAVAL.md, 4.7), and carries two units. Galleys and Triremes upgrade into it; it upgrades to the Man O'War or the Queen of the Line.

**Playing it well.** Control the coastal seas: sink enemy transports and galleys, patrol a sea to close it to the enemy, bombard a coastal city's guards before a landing, and carry the first two units of an invasion. Upgrade Triremes into it as soon as iron is connected.

**AI: Valued.** The warship step (`warships::production`: escorts for an assault fleet, guards against enemy ships near our coast, blockaders at war, within a share of the military's hammers) takes the best warship by attack power squared per turn, and from Optics with iron that is the Frigate (1000 for 150 hammers) until the Man O'War. As a transport it scores 340 for 150 hammers (2.3 a hammer against the Caravel's 2.6) and as a sea explorer 330 for 150 (`production::best_unit`), so those steps do not pick it; Galley explorers and Trireme transports also upgrade into it (`units::upkeep`). It plays as a warship (`warships::play`: it attacks enemy ships it beats, escorts invasions, patrols to guard our seas or blockade an enemy's, docs/NAVAL.md section 8; an idle transport does). It never bombards a city (`campaign::bombard` is for land stacks); its shore fire is the rules'.

### Galleon (`UNIT_GALLEON`)
*Naval, tier 3 · 150 hammers · 7/7, 5 moves, carries 3 · Astronomy and Iron or Mithril · every civilization*

**What it does.** The great transport of the age: three cargo slots and 5 moves for 150 hammers, a weak 7 strength. Caravels upgrade into it.

**Playing it well.** Move armies: two or three Galleons land a real invasion force in one wave, and settle distant islands with settler and escort together. Keep them away from enemy warships or escort them with Frigates.

**AI: Directed.** The AI's transport of choice once it has Astronomy and iron or mithril: the best Transport score per hammer (485 for 150; only the Queen of the Line, which needs a Shipyard, is a hair better), so the settler-ship step, the emergency ship for a waiting settler (`production::emergency`) and the assault fleet (`naval::assault_production`: as many as one wave of the force needs, `need / cargo`) build Galleons, and `naval::transport` ferries settlers and lands armies beside the target city. Research gives a transport tech a bonus only while no port can train any transport (`research::tech_value`), so Astronomy gets none for the Galleon once Caravels exist. Warships escort an assault fleet that loads (`warships::play`, escort); idle, it plays as a warship (`warships::free_transport`).

### Galley (`UNIT_GALLEY`)
*Naval, tier 2 · 50 hammers · 5/5, 3 moves, Sentry · Sailing · every civilization*

**What it does.** The first warship: 5 strength, 3 moves, Sentry. It carries nothing. Since 2026-11-10 no ship is barred from the ocean: every ship operates within range of a port (docs/NAVAL.md, 3.1). It upgrades to the Caravel, the Privateer or the Frigate.

**Playing it well.** Scout the coastline early to meet neighbours and find coastal sites, kill barbarian galleys, and guard work boats. Upgrade it to a Frigate once you have iron.

**AI: Valued.** It is the AI's first sea explorer: of the production roles only SeaExplore takes it (`role_ok`), and its score per hammer (230 for 50) beats every other explorer while it can be trained, so the sea-explorer step (`production::decide`: our land full, nothing known overseas) builds a Galley. It reveals what it can reach in range (`naval::sea_explore`), and with nothing left it plays as a warship (`warships::explorer_done`; `warships::play`: it attacks enemy ships it beats, escorts invasions, patrols to guard our seas or blockade an enemy's, docs/NAVAL.md section 8), as it does when the warship step trains it (attack power 500 for 50 hammers, before the Trireme) to guard a port's seas and work boats against barbarian ships. Gold upgrades it to its strongest upgrade (the Frigate with iron, `units::upkeep`).

### Man O'War (`UNIT_MAN_O_WAR`)
*Naval, tier 4 · 225 hammers · 13/13, 5 moves, bombards 30%, carries 2 · Blasting Powder, Astronomy and Gunpowder · every civilization*

**What it does.** The ultimate warship: 13 strength, 5 moves, bombards a coastal city's guards for 30% of their HP (half that on its soldiers: docs/SIEGES.md, "Bombarding"), fires into battles on the coast next to it, two cargo slots. Frigates upgrade into it.

**Playing it well.** Rule the seas late in the game: sink everything afloat, bombard a coastal city's guards down in a few turns before a landing, and escort the Galleons.

**AI: Valued.** The warship step's pick from Gunpowder on (attack power 1300 for 225 hammers against the Frigate's 1000 for 150: `warships::production`); as a transport it loses (415 for 225 hammers, 1.8 a hammer against the Galleon's 3.2) and it lacks the sea-explorer AI types. Frigates upgrade into it (1300 against the Queen of the Line's 900 in `units::upkeep`). It plays as a warship (`warships::play`: it attacks enemy ships it beats, escorts invasions, patrols to guard our seas or blockade an enemy's, docs/NAVAL.md section 8); it never bombards a city, and its shore fire is the rules'.

### Pirate (`UNIT_PIRATE`)
*Naval, tier 3 · 100 hammers · 8/8, 4 moves, 20% withdrawal, carries 1 · Optics and Copper, Iron or Mithril · Lanun (replaces the Privateer)*

**What it does.** The Lanun privateer: 20% withdrawal, +3 gold for every victory, and twice the gold when it raids an outpost's lane (`double_lane_raids`).

**Playing it well.** Go to war, or raid (docs/RAIDS.md, section 13), against a civilization that lives by its outposts and sea trade: patrol its seas, raid its lanes for double gold, and pocket 3 gold a kill. A Patrol off its ports keeps a raid war going.

**AI: Partial.** Production trains it only as a transport (`role_ok` Transport, 260 for 100 hammers, tied per hammer with the Trireme and Caravel; its pirate AI type is no other role). Idle, it plays as an ordinary warship (`warships::free_transport`; `warships::play`: it attacks enemy ships it beats, escorts invasions, patrols to guard our seas or blockade an enemy's, docs/NAVAL.md section 8). The double gold is not weighed.

### Privateer (`UNIT_PRIVATEER`)
*Naval, tier 3 · 100 hammers · 8/8, 4 moves, 20% withdrawal, carries 1 · Optics and Copper, Iron or Mithril · every civilization but the Lanun (Pirate)*

**What it does.** A raiding ship: 20% withdrawal, and twice the gold when it raids an outpost's lane (`double_lane_raids`). Galleys and Triremes upgrade into it.

**Playing it well.** In a war or a raid war, raid the lanes of an enemy's outposts for double gold and close its seas with a Patrol.

**AI: Partial.** As the Pirate: trained only as a cheap transport (Transport score 260 for 100 hammers, tied with the Trireme and Caravel per hammer); idle, it plays as a warship (`warships::free_transport`).

### Queen of the Line (`UNIT_QUEEN_OF_THE_LINE`)
*Naval, tier 4 · 225 hammers · 9/9, 3 moves, carries 6 · Astronomy, Engineering, a Shipyard and Iron or Mithril · every civilization but the Kuriotates (Airship)*

**What it does.** A ship of the line built to carry armies: six cargo slots and 9 strength. It needs a Shipyard in the city. Frigates upgrade into it.

**Playing it well.** The invasion ship: two Queens land a twelve-unit army in one wave, enough to take a defended coastal city the turn after landing. Build the Shipyard in your best port (it also gives sea units experience and builds them faster).

**AI: Incidental.** Its Transport score per hammer (735 for 225) just beats the Galleon's, so a port with a Shipyard trains it. The Shipyard is built for its own effects on ships (docs/entities/buildings.md; until 2026-12-23 it was worth 0 and never built), not for the Queen: `production::enabler_building` considers only land units. A Frigate's upgrade goes to the stronger Man O'War when Gunpowder is there and otherwise needs a Shipyard in the nearest coastal city (`unit_get_upgrade_city_for`).

### Trireme (`UNIT_TRIREME`)
*Naval, tier 2 · 75 hammers · 7/7, 2 moves, bombards 10%, carries 1 · Sailing, Bronze Working and Copper · every civilization*

**What it does.** The first transport and the first ship that bombards: one cargo slot, 7 strength, and its bombard takes 10% of each guard's HP in a coastal city (half that from its soldiers); it fires into battles on the coast next to it. It upgrades to the Privateer or the Frigate.

**Playing it well.** Ferry a settler and its escort to a nearby island or along the coast long before Optics, and bring siege-less armies a way to wear down a coastal city's guards. Upgrade to the Frigate when iron arrives.

**AI: Directed.** The AI's first transport where a port has copper (`role_ok` Transport, 195 for 75 hammers, about tied per hammer with the Caravel and Privateer): it is built for a settler waiting in port and for assault fleets and run by `naval::transport`. `research::transport_step_tech` counts it only where a port has copper. It also passes SeaExplore but loses there to the Galley; the warship step picks it before the Frigate (attack power 700 for 75 hammers against the Galley's 500 for 50), and an idle one plays as a warship (`warships::free_transport`). It never bombards a city (its shore fire is the rules'). It upgrades to the Frigate by attack power (`units::upkeep`).

### Work Boat (`UNIT_WORKBOAT`)
*Sea worker, tier 1 · 30 hammers · 2 moves, cannot enter ocean outside its own borders · Fishing · every civilization · consumed by its build*

**What it does.** Builds Fishing Boats (Fishing) or Whaling Boats (Sailing) on a water resource in the city's radius, and is consumed. For the Lanun it can also turn an empty coast plot of theirs into a Pirate Cove (+2 commerce, growing into a Pirate Harbor and a Pirate Port), with no cove, harbor, or port within two plots.

**Playing it well.** One for each seafood resource, early: fish, clams and crabs feed coastal cities faster than any land tile. The Lanun build extra boats for coves on unused coast, ideally on plots their cities work.

**AI: Directed.** Production has a step for it: a city trains one, when unthreatened, while the work boats alive or in training are fewer than the unimproved sea resources of ours a boat can sail to from it (of use to us: not Fish, Crab, or Clam where food is ignored) and than our cities, two at least (`production::decide`, `sea_resources_unimproved_reachable`; `role_ok` SeaWorker). `workers::worker` sends it to the best build it has a way to, through open borders where need be. With Giant's Causeway, a player without a boat trains one for a Causeway between two landmasses that none joins yet (`cards_map_rules::causeway_boat`). The Lanun have their own logic (`civs::lanun`): a city of size 3+ working a valid cove plot trains a boat (one at a time), and a boat with no resource left in reach sails to the best cove site and casts Pirate Cove.

## Beasts

### Acheron the Red Dragon (`UNIT_ACHERON`)
*Beast, tier 4 · HP 90, attack 190, defense 190, 3 moves, 1 first strike · barbarian only · world unit, one at most*

**Role.** Colossus: juggernaut's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The world's red dragon, built by a barbarian city: on its creation it is Held in place (it cannot move), the city gets the Dragon's Horde, and every forest and jungle around the city bursts into flames. It is a Dragon (Fear, immune to fear), Magic Immune, with Sentry I-II and Stoneskin. Held, it never casts the Dragon promotion's Breathe Fire and Roar.

**Playing it well.** A guarded treasure: leave Acheron's city alone until you can field a stack built to kill it, ideally Grigori Dragon Slayers (+40% against dragons), fear-immune units (Courage, undead, golems) and siege to strip the city first, since magic does not touch it. The Dragon's Horde is the prize.

**AI: Not an AI choice.** Only a barbarian city builds it: the barbarians' fixed list (`cf_barb_city_production`, ported FfH Python) puts it first while it has never existed, unless the No Acheron option is set. As a barbarian unit it is a garrison by its default AI (`units::role_of`), held by the rules anyway (Held: it neither moves nor casts). No civilization's AI plans for it; an army attacks its city only when the barbarian-city operation or the hunt finds a force that covers its defenders (`campaign.rs`, `military::hunt`).

### Beast of Agares (`UNIT_BEAST_OF_AGARES`)
*Beast, tier 4 · 120 hammers · HP 60, attack 110 +50 unholy, defense 110, 2 moves, +25% against Paladins · Malevolent Designs, a Temple of the Veil, the Ashen Veil as state religion and in the city · every civilization · national unit, 4 at the normal cost, then 500% each*

**Role.** Colossus: juggernaut's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Veil's demon beast: attack and defense 110 with 50 unholy attack and defense and two moves for 120 hammers, a demon (immune to death, poison, unholy and fear), healed fully after it defeats a Paladin. Only a city of at least 6 population can train it (Infernal cities too). The price is outside the hammers: the city that builds it loses 4 population (to 1 at least) and falls into 4 turns of disorder, unless it is an Infernal city, and each Beast raises the Armageddon counter by 1.

**Playing it well.** Build it only in a big, unimportant city or as the Infernals, who pay no population. Four Beasts are a fast, hard-hitting core against holy armies; aim them at Paladins and Angels, and keep in mind the counter if you do not want Armageddon.

**AI: Valued.** Attack role (`production::role_ok`) by its ratings with the unholy points (attack power 2000 with its second move, for 120 hammers). Since 2026-12-23 its price in `best_unit` counts what it does to its city (`production::harm_turns`: the 4 turns of disorder, and the food to grow the citizens back at a hammer each), and outside an Infernal city it is trained neither in the capital nor for a garrison (`production::may_harm`). The Armageddon point is not counted. It fights as an army unit (`military::army`, `campaign.rs`).

## Heroes

### Abashi the Black Dragon (`UNIT_ABASHI`)
*Hero (beast), tier 4 · 480 hammers · HP 90, attack 210, defense 210, 3 moves, 1 first strike · Religious Law, Fanaticism · Sheaim · world unit · Dragon, Magic Immune, Sentry free*

**Role.** City-Burner: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Sheaim dragon: attack and defense 210, 90 HP, 3 moves that ignore terrain and impassable plots, a first strike, immune to spells cast on the map and to auras (and half resistant to cold, death, fire and lightning damage), +1 sight, but it cannot fortify. Dragon gives Fear (before a battle it fights in, enemies without fear immunity may sit it out). Two abilities: Breathe Fire summons a Meteor (60 fire attack and defense, flying, a suicide attacker with collateral damage 100 on up to 4 units, to at most 60%, and 15% bombard), and Roar is a fear attack on every enemy unit next to it (resistable; units that fail flee).

**Playing it well.** A one-unit army from the late game: breathe fire on a stack or a city before it attacks, then kill the weakened defender; roar to scatter what stands next to it. Spells cast on the map do nothing to it, but battle spells hit it (cold, death, fire and lightning at half damage); strong melee and Dragon Slayers are the main threat. Do not leave it alone on open ground where several attackers can reach it.

**AI: Valued.** The hero step of `production::decide` (step 7, ahead of the army and the buildings) trains it as soon as a city can, by power per hammer (`production::best_unit`, role Hero), and research heads for its techs as the Sheaim's own content (`civs::own::own_tech`). It fights as an army unit (`military::army`, the operations' forces in `campaign.rs` count heroes). Breathe Fire is worth the hit points its Meteor's fight takes (`magic::summon_value`): the dragon breathes before the army strikes the target next to it (`magic::cast_phases`), else at the end of the turn, and the Meteor attacks at once (`casting::summons_attack`). Roar (`ai_weight` 30) mostly loses to it when both can be cast.

### Adventurer (`UNIT_ADVENTURER`)
*Hero, tier 2 · not trainable · HP 60, attack 20, defense 20, 1 move, defends only · Grigori (great people of their Adventurers' Guild, palace and tavern; a lair goody) · Hero free; upgrades to Adept, Warrior or Scout*

**What it does.** The Grigori's great person: a weak, defend-only unit with the Hero promotion, so it resists magic and returns to the capital 15 turns after it is killed (`unit/fallen.rs`). It learns no promotions (`no_promotions`), keeping its XP for its upgrade, so its value is what it becomes: an Adept, a Warrior or a Scout, and through them any unit down those lines (the rules search the whole upgrade chain), keeping the Hero promotion and its experience (`MAX_EXPERIENCE_AFTER_UPGRADE` is 999).

**Playing it well.** Upgrade it as soon as you can afford it into the best melee, recon or arcane unit you can train: it cannot attack before that, and the Hero promotion gives no experience by itself. It is the Grigori's answer to having no religious heroes.

**AI: Not an AI choice.** The Grigori get it from great people points and lairs. With its default `UNITAI_ATTACK` it is an army unit (`units::role_of`) that cannot attack, so it rides in stacks until `units::upkeep` upgrades it, which happens as soon as gold allows (the right timing): but the AI looks only at its direct upgrades (Adept, Warrior, Scout) and takes the strongest by attack power, then upgrades the result one class a turn, rather than jumping to the best unit of the chain the rules would allow (the Adept and the Warrior tie at 300; the first class wins).

### Alazkan the Assassin (`UNIT_ALAZKAN`)
*Hero (recon), tier 3 · 120 hammers · HP 30, attack 72 +20 poison, defense 24, 2 moves, 1 first strike, -50% city attack and defense · Poisons · Svartalfar · world unit · Black Mirror, Elven, Hero, Ambush, Marksman free*

**Role.** Nightblade: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Svartalfar assassin: a fast, poisonous recon hero that is immune to first strikes (which does nothing in a formation battle) and to defensive strikes, has Marksman (+10 accuracy, +20 crit in a battle) and Ambush (docs/ENGAGEMENTS.md, "Ambush": when his squad attacks outside a city, two enemy units swap places). His Black Mirror lets him cast Mirror (not while an enemy is on his plot and not if he is immune to magic): an illusory copy of himself, with his promotions (not the mirror) and damage, that lasts one turn and, as an illusion, cannot kill when attacking. As a Svartalfar recon unit he could also Kidnap great people (`allow_ai` off).

**Playing it well.** An assassin of rival stacks' casters and of lone workers and settlers. Before attacking a stack, cast Mirror: the copy attacks first and wounds the defender, then Alazkan finishes it. Keep him out of cities, where his -50% is crippling.

**AI: Partial.** The hero step trains him (`production::best_unit`, role Hero) and research gets 1500 for Poisons (`civs::unique_unit_tech_value`); he then fights as an army unit. At the end of every turn he casts Mirror by FfH's weight of 50 when he can (`casting::ffh_value`: `magic.rs` sees no effect in it), so a copy stands in his stack through the enemies' turn and vanishes before it could attack; it is never cast before an attack, where it would help (`magic::cast_phases` values it at 0).

### Arthendain (`UNIT_ARTHENDAIN`)
*Hero (archery), tier 4 · 180 hammers · HP 40, attack 90, defense 54, 1 move, 1 first strike · Medicine, the Runes of Kilmorph as state religion · every civilization · world unit; leaves a civilization without the religion · Divine, Dwarven, Hero, Immune to Disease, Life II, Medic I-II free*

**Role.** Chain-Bolt: harpoonist's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** Kilmorph's healer-archer: attack 90, defense 54, a first strike, a 40% chance of a defensive strike (+20% damage) on units attacking his stack, immune to disease, Medic II for his plot, Life II's Healing Light in a battle (with no SPELL rows he casts it once as his innate spell as the battle opens: heal 80 on the most hurt ally and part of it on the other hurt allies in that row (docs/ENGAGEMENTS.md, "Battle spells")), and two map spells: Cure Disease (his plot) and Destroy Undead (30 holy damage on every undead unit within 1, no limit; an AI casts it only on undead of a team it is at war with).

**Playing it well.** The anchor of a Kilmorph defense and the counter to undead armies (Calabim skeletons, Sheaim and Ashen Veil necromancy): stand him on a hill with the army, let the defensive strikes and his first strike punish attackers, and burn undead stacks next to him.

**AI: Valued.** The hero step trains him once the Runes are the state religion and Medicine is known, and he fights as an army unit. Destroy Undead is one of the Python spells `magic.rs` models (`Py::DestroyUndead`), cast before strikes and at the end of the turn on undead enemies within 1; Cure Disease when his plot holds a diseased unit. The defensive strike is not counted in his power.

### Auric Ascended (`UNIT_AURIC_ASCENDED`)
*Hero (avatar), tier 4 · not trainable · HP 60, attack 300 +300 cold, defense 300, 3 moves, flying · the Illians' Ascension ritual · world unit · Avatar, Flying, Sentry I-II free*

**What it does.** The Illian god-king: attack 300 +300 cold, defense 300, magic 330 (Greater Snowfall is his damage spell in a formation battle, cast in place of his strikes), flying, sees invisible units, immune to spells cast on the map, auras, fear and capture, and Snowfall (range 2: 80 cold damage, to 100%, on every non-team unit, and the land around turns to snow for a while). The Ascension ritual (Religious Law, 1200 hammers, after anyone's The Draw) creates him and hands the Godslayer to the strongest rival; if he loses a fight the Illians lose their leader traits, and fighting the Godslayer's bearer kills him even when he wins. While he lives and his civilization holds the city he ascended in, the Endless Winter can win (docs/ARMAGEDDON_ENDING.md).

**Playing it well.** The Illians' victory weapon: Snowfall wipes stacks and the god-king takes cities alone. The one counter is the Godslayer; know where it went and kill its bearer first.

**AI: Partial.** `civs/illians.rs` (`ritual`) builds the Ascension that makes him when a city can finish it in time (`ascension_pays`), and brings him home for the last quarter of Armageddon's timer (`auric_home`). Until then he is an army unit, and Snowfall is damage `magic.rs` values.

### Bambur (`UNIT_BAMBUR`)
*Hero (melee), tier 3 · 180 hammers · HP 60, attack 50, defense 50, 1 move · Arete, the Runes of Kilmorph as state religion · every civilization · world unit; leaves a civilization without the religion · Channeling I, Dwarven, Enchanted Blade, Enchantment I, Hero free*

**Role.** Runesmith: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** Kilmorph's weaponsmith: a modest fighter that already carries an Enchanted Blade (+20% attack and defense) plus Enchantment I's Keen Edge, a battle charm: with magic 0 he has no spell rows, so he casts it once as his innate charm as the battle opens (docs/ENGAGEMENTS.md, "Battle spells": since 2026-12-10 a unit with no spell rows casts its innate spell once as the battle opens, its damage at 15% of its attack as magic); since 2026-12-08 no unit casts Enchanted Blade on the map (Wonder only). He also has Repair (20 hit points back to the golems, ships and siege engines on his plot). He uses bronze, iron and mithril weapons.

**Playing it well.** Put him in a melee squad as a fighter with an Enchanted Blade. Pair him with siege engines or golems and repair them between assaults.

**AI: Valued.** The hero step trains him and he fights as an army unit. Enchanted Blade, Wonder only, is worth 0 to the AI; the rules cast Keen Edge (innate) with no AI decision. Repair is never cast: it is an ability `magic.rs` does not model and FfH's terms give it 0 (`casting::ffh_value`).

### Barnaxus (`UNIT_BARNAXUS`)
*Hero (golem), tier 2 · 180 hammers · HP 90, attack 50, defense 50, 1 move · Construction · Luchuirp · world unit · Golem, Pieces of Barnaxus free*

**Role.** Living Engine: juggernaut's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Luchuirp's golem hero: every Combat I-V promotion he holds gives every golem of his owner the matching Empower I-V (`cf_do_turn_luchuirp`). Since the careers of 2026-12-20 he can no longer pick Combat as he levels, so his golems get no Empower from his experience: Empower I at most, and only while something else has given him Combat I. They lose it when he dies. As a golem he heals slowly (less in friendly and neutral land), is fearless and immune to death and poison. When he dies his pieces drop as equipment; a unit that carries them into a Luchuirp city can cast Rebuild Barnaxus there to raise him again (at 75% damage; a non-Luchuirp rebuilder earns the Luchuirp's gratitude).

**Playing it well.** A sturdy front-row hero (90 HP): give him a tank's career (Bulwark, which the Luchuirp favor, or Juggernaut) and level him in battles. Recover his pieces at once if he falls.

**AI: Partial.** The hero step trains him and research gets 1500 for Construction (`civs::unique_unit_tech_value`); he fights as an army unit like any other, attacking what he can beat. His career is the generic choice (`units::promotion_value`). If he dies he does not return by himself (he lacks the Hero promotion); a unit of ours that carries his pieces rebuilds him when it ends its turn in one of our cities (`civs/luchuirp.rs`), but nothing sends a unit to fetch the pieces or bring them home.

### Baron Duin Halfmorn (`UNIT_DUIN`)
*Hero (beast), tier 3 · 500 hammers · HP 60, attack 110, defense 110, 3 moves · Feral Bond · every civilization (not with the No Duin option) · world unit · Magic Resistance, Werewolf free*

**Role.** Cursebearer: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A werewolf lord: attack and defense 110, 3 moves, 20% magic resistance (and 20% against cold, death, fire and lightning), and each living unit he kills has a 75% chance to become a Ravenous Werewolf that joins him. He has no Hero promotion.

**Playing it well.** Hunt with him: every living unit he kills may become a werewolf, so feed him weak, isolated units (barbarians, workers, scouts) and build a pack. He is expensive; do not trade him into a fortified city.

**AI: Valued.** The hero step trains him (his `UNITAI_HERO`), and once the empire has three cities it starts him whatever the 500 hammers' turns (`production::decide`), and he fights as an army unit that hunts what it can beat (`military::army`), which feeds the werewolf chance. Nothing aims his fights at living, weak targets for the sake of the pack.

### Basium (`UNIT_BASIUM`)
*Hero (angel), tier 4 · 240 hammers · HP 90, attack 100 +40 holy, defense 100, 2 moves · Iron Working · Mercurians · world unit · Angel, Hero, Loyalty, Sentry free; +5 to the Armageddon counter*

**Role.** Avenger: berserker's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Mercurian leader in person: an angel (immune to fear, holy damage and poison, half resistant to death) of attack 100 +40 holy, immune to capture (Loyalty), using bronze to mithril weapons. When a civilization completes the Mercurian Gate, the Mercurians appear on its team with Basium, six Angels, a Settler and two Workers in the gate city, and Basium's Convert City takes that city for the Mercurians (+300 culture). Divine Retribution (world spell) deals 50 holy damage to every demon and undead unit in the world. If he is killed in battle the Mercurians lose all their traits for good, although he returns to the capital as other heroes do; Sacrifice (on the Pyre of the Seraphic: Ring of Flames and seven Fire Elementals, and he dies for good; `allow_ai` off).

**Playing it well.** As the Mercurians, take the gate city at once, then use Basium and his angels against the Infernals and the undead; complete Ritual: Divine Retribution when the enemy's demons and undead outnumber yours (it hits everyone, at the completion).

**AI: Not an AI choice.** The rules create him (`ffh/events.rs`, the Mercurian Gate). Convert City has an `ai_weight` of 1000 and FfH's terms cast it at the end of a turn he spends in the gate city (`casting::ffh_value`; docs/AI.md: Basium converts the gate city); nothing else in the AI names him. Ritual: Divine Retribution is started at war with enough demons and undead (`world_spells::retribution_pays`), and the spell takes effect at its completion, without him. He fights as an army unit.

### Brigit (`UNIT_BRIGIT`)
*Hero (angel), tier 4 · not trainable · HP 60, attack 60 +30 holy, defense 60, 1 move · freed from the Ring of Carcer · world unit · Angel, Hero free; resurrected in the capital if killed*

**Role.** Guardian Flame: bulwark's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** An angel hero held at the Ring of Carcer: whoever frees her (by taking Brigit Held there) gets her: attack 60 +30 holy, Fire affinity +10 per mana, the angels' resistances, bronze to mithril weapons, and immortality (she comes back in her owner's capital when killed). Sacrifice is `allow_ai` off.

**Playing it well.** Free her as soon as you have a unit of level 15 (the Ring admits no lower one): an immortal hero is a permanent front-line asset that can be thrown at the hardest defender every turn.

**AI: Not an AI choice.** Only a level-15 unit can enter the Ring (`unit_can_move_into`), and nothing in the AI aims for it. If an AI did free her she would be an army unit (`UNITAI_HERO`, `military::army`), whose resurrection the AI does not exploit.

### Brigit (`UNIT_BRIGIT_HELD`)
*Special, tier 4 · not trainable · HP 60, attack 0, defense 0, immobile · created by the Ring of Carcer for the barbarians · world unit · Angel free*

**What it does.** The captive Brigit: an immobile barbarian unit of attack and defense 0 on the Ring of Carcer (whose plot only units of level 15 or more may enter). Taking her captures her as the free Brigit (`Capture` Brigit) and removes the Ring, with no battle: she cannot fight.

**Playing it well.** Bring a level-15 unit to the Ring and walk in.

**AI: Not an AI choice.** The barbarians hold her; no AI unit is sent to the Ring, and the AI rarely has a level-15 unit.

### Chalid Astrakein (`UNIT_CHALID`)
*Hero (disciple), tier 3 · 300 hammers · HP 35, attack 70, defense 35, 2 moves · Religious Law, the Empyrean as state religion · every civilization · world unit; leaves a civilization without the religion · Channeling I-III, Divine, Hero, Law I, Sentry, Sun I free; Sun affinity +20 per mana, +1 Overcouncil vote*

**Role.** Sun Prophet: physician's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Empyrean's prophet, with the first rank of Sun and Law: Pillar of Fire (his own: 50 fire damage, to at most 75%, on every unit of the plot within 2 whose enemies have the highest total rating, among plots with no one else), Hold the Line (Law I: his front row takes 15% less damage; with no SPELL rows, he casts it once as his innate spell as the battle opens: docs/ENGAGEMENTS.md, "Battle spells"; so he never casts Crown of Brilliance or Sun I's Flare), Revelation (unmasks other teams' hidden units and destroys their illusions within 3), Loyalty (Law I: our units in his stack cannot be captured) and Scorch (Sun I: a plains plot to desert or a snow plot to tundra; an AI only scorches others' plains and its own snow). His career is a disciple's, so he learns no further spheres: Sun and Law stay at the first rank for all his Channeling III.

**Playing it well.** A siege caster that fights: pillar the strongest stack in front of the army each turn, reveal assassins and illusions. His Overcouncil vote matters in a diplomatic game.

**AI: Valued.** The hero step trains him once the Empyrean is the state religion, and he fights as an army unit, so he is near the strikes; every caster within two plots of a target casts first (`magic::before_attack`). Pillar of Fire is modelled by `magic.rs` (`Py::PillarOfFire`), Revelation as a dispel, Loyalty as a small lasting blessing, Scorch as terraforming of our own snow (`magic::terraform`). Being an army unit he also fights with his attack of 70, at the risk of the hero.

### Corlindale (`UNIT_CORLINDALE`)
*Hero (arcane), tier 2 · 300 hammers · HP 35, attack 0, defense 0, 2 moves · Fanaticism · Elohim · world unit · Channeling I-III, Earth I, Hero, Mind I, Spirit I free*

**What it does.** The Elohim sage: attack and defense 0 and magic 0, so he deals nothing in a battle, but he has Channeling III and the first rank of three spheres from the start, and like any arcane unit he chooses two spheres, which rise to the third rank with it: his own or others his mana allows. His spells: Courage (Spirit I: fear immunity and +10% healing for the living units of his stack), Inspiration (Mind I: +2 research and +1 Sage point in his city while he stays), Wall of Stone (Earth I: +25% defense in his city while he stays) and Peace (his own: he sacrifices himself to make peace with every civilization at war with us, and the Armageddon counter is halved).

**Playing it well.** A superb mage kept safe in the middle of a stack, or a city's sage. Peace is the Elohim's emergency exit from a losing war, and the 10 points it takes off the Armageddon counter can hold a seal back; it costs the hero, so hold it for the moment it saves a city or the world.

**AI: Partial.** Production trains him because of a rule written for him: a hero of attack 0 passes the Hero role when it is born a caster (`production::born_caster`, Channeling I free), and a hero that cannot attack moves as a caster (`units::role_of`), with the stack nearest an operation's target (`magic::caster_target`: Courage makes him a combat caster). Docs/AI.md: Corlindale trained in 0% -> 67% of Elohim games after the rule. His spheres are taken by the spells they open; Courage is valued as a lasting blessing, Inspiration and Wall of Stone as a quarter of their building's value in the city he is in, and a caster keeping one stays (`magic::upkeep_value`). Peace is never cast: FfH's terms charge the sacrifice (level x his worth, `casting::ffh_value`), and nothing in the AI considers it as a way out of a war.

### Donal Lugh (`UNIT_DONAL`)
*Hero (melee), tier 3 · 300 hammers · HP 60, attack 70, defense 70, 2 moves · Fanaticism · Bannor · world unit · Empty Bier, Guardsman, Hero, Recruiter, Spirit II free*

**Role.** Crusade Captain: bulwark's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Bannor hero: Recruit (once, in one of our cities: population / 3 + 1 random units of the classes our techs open, from scouts to champions and longbowmen, twice as many with a Temple of the Order there); he regains it each time he defeats a demon or an undead. The Empty Bier (equipment) gives +20 defense and doubles his fortification bonus; Guardsman makes him defend his stack first; Spirit II gives Hope (a city building, +4 culture, +1 happiness and Courage for units in the city, while he stays).

**Playing it well.** Recruit in your biggest city with a Temple of the Order for a free army, then take him to war against the Infernals or the undead to earn the next Recruit. He is a sturdy stack defender with the bier.

**AI: Directed.** The hero step trains him; `civs/bannor.rs` casts Recruit at the start of our turn in the first city of ours giving two or more recruits, or as many as our best (`magic::recruit_value`; FfH's terms gave it nothing and none of 20 Donals recruited), so every Donal recruits once (9 of 9 on the census seeds, docs/AI.md). Afterwards he is an army unit; regaining Recruit through kills is incidental (nothing hunts demons for it), and Hope is valued as a city spell when he stands in a city.

### Drifa the White Dragon (`UNIT_DRIFA`)
*Hero (beast), tier 4 · not trainable · HP 90, attack 140 +70 cold, defense 140, 3 moves, 1 first strike · the Illians' Stir from Slumber ritual · world unit · Dragon, Immune to Cold, Magic Immune, Sentry, Vulnerable to Fire free*

**Role.** City-Burner: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Illians' dragon, woken by Stir from Slumber (Fanaticism, 600 hammers): attack 140 +70 cold, the dragons' movement, first strike, fear and magic immunity, +10% on tundra and +50% on snow, immune to cold; Vulnerable to Fire cancels the 50% fire resistance of Magic Immune, so fire does normal damage. Breathe Fire and Roar as the other dragons.

**Playing it well.** An Illian spearhead in their snowy lands.

**AI: Valued.** The Illians build Stir from Slumber in their most productive city as soon as the rules allow (`civs/illians.rs`), a Tolerant leader in a captured Illian city (`captured_ritual`); the dragon is then an army unit (`UNITAI_HERO`). Breathe Fire and Roar as for Abashi.

### Eurabatres the Gold Dragon (`UNIT_EURABATRES`)
*Hero (beast), tier 4 · 480 hammers · HP 90, attack 230, defense 230, 3 moves, 1 first strike · Religious Law, Fanaticism · Kuriotates · world unit · Dragon, Magic Immune, Sentry free*

**Role.** City-Burner: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The strongest dragon, attack and defense 230, with the dragons' movement, first strike, fear and magic immunity, Breathe Fire and Roar.

**Playing it well.** As Abashi: the Kuriotates' late-game hammer; let him take the hardest defender and breathe fire on stacks.

**AI: Valued.** As Abashi: the hero step trains him and research heads for his techs as the Kuriotates' own content (`civs::own::own_tech`); an army unit, Breathe Fire as Abashi's.

### Gaelan (`UNIT_GAELAN`)
*Hero (arcane), tier 3 · not trainable · HP 35, attack 60, defense 20, 1 move, work rate 300 · from nothing in a normal game · world unit · Channeling I-II, Chaos I, Hero free; upgrades to the Archmage*

**What it does.** Never appears: the Circle of Gaelan event chain that gave him began with a random event, and those are gone (docs/PORTING.md, "No random events"). A mage-level caster with Chaos I (Wild Edge opens his battles: own front row +35 crit; Dance of Blades is Wonder only since 2026-12-08), the Hero promotion and the casters' passive experience (to 50), and an upgrade to the Archmage at level 6.

**Playing it well.** Nothing to plan for: he does not appear.

**AI: Not an AI choice.** Moot: he never appears.

### Gibbon Goetia (`UNIT_GIBBON`)
*Hero (arcane), tier 3 · 180 hammers · HP 35, attack 50, defense 25, 1 move · Deception, the Council of Esus as state religion · every civilization · world unit; leaves a civilization without the religion · Channeling I-III, Hero, Illusionist free*

**What it does.** The Esus hero: an archmage-level caster from the start whose summons are illusions (Illusionist: when attacking they cannot kill; defending, they can, and heal fully for each living unit they kill), able to enter rival territory without open borders, and Impersonate Leader: in another (non-human) civilization's city he sacrifices himself and his owner takes control of that civilization for 5-14 turns (`allow_ai` off).

**Playing it well.** A spy-mage: use the rival-territory movement to scout and wear down enemies with illusory summons, and keep Impersonate Leader for a decisive moment (throwing away a rival's army or spending its treasury while you hold it).

**AI: Partial.** The hero step trains him once Esus is the state religion, in a city with the religion even outside the four that take empire orders (`governor::place_empire_orders`); with his caster's sheet (attack 50) and `UNITAI_HERO` he is an army unit, not a caster (`units::role_of`), so he fights and travels with stacks. His spheres are chosen by the spells they open and cast by `magic.rs`; the AI does not count that his summons cannot kill (`magic::summon_fight`). Impersonate Leader is refused to AIs, and his rival-territory movement is not used.

### Gilden Silveric (`UNIT_GILDEN`)
*Hero (archery), tier 2 · 120 hammers · HP 40, attack 50, defense 36, 1 move, 1 first strike, +25% city defense · Archery · Ljosalfar · world unit · Dexterous, Elven, Hero free*

**Role.** Master Archer: marksman's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Ljosalfar's early hero: an archer of attack 50 and defense 36 (Dexterous adds to it), a first strike (+2 speed in a battle), +25% in cities and on hills, a 30% chance of a defensive strike (+15% damage) on attackers of his stack, and the elves' double moves in forests and +10% attack there.

**Playing it well.** One of the earliest heroes: hold the capital or a border hill fort with him against early rushes, then take him on offensives in forest country, where he moves and fights best.

**AI: Partial.** The hero step trains him (role Hero, scored by attack power: 750, from attack 50, the first strike and an `ai_weight` of 200) and research gets 1500 for Archery (`civs::unique_unit_tech_value`); trained as `UNITAI_HERO` he is a field army unit (`military::army`), although his data (`CITY_DEFENSE`, `CITY_COUNTER`, +25% city defense) makes him a defender. He garrisons only when he happens to stand in an undefended city of ours or defends a city in peril with the stack.

### Govannon (`UNIT_GOVANNON`)
*Hero (arcane), tier 4 · 480 hammers · HP 35, attack 50, defense 25, 1 move, work rate 400 · Arcane Lore · Amurites · world unit · Channeling I-III, Hero free*

**What it does.** The Amurite archmage-teacher: Channeling III and the Hero's experience, so the two spheres he chooses rise to the third rank at once, and Teach Spellcasting: every living unit of ours on his plot (animals and birds aside) gets every first-tier sphere promotion Govannon has, and Channeling I, so it can cast those spells itself.

**Playing it well.** Choose the two spheres your army needs (Body for the Haste aura, Death for skeletons), then teach a whole stack of soldiers: every unit gives those auras and casts those spells on the map. A taught soldier with magic 0 has no spell rows, so it casts one of its battle spells as its innate spell as the battle opens: of equal tier, a charm (Quicken, Keen Edge, Wild Edge) before a damage spell (`engagement/stats.rs`, `innate_spell_of`). Keep him safe; he is expensive and irreplaceable.

**AI: Directed.** The hero step trains him (480 hammers, started anyway once we have three cities) and research gets 1500 for Arcane Lore (`civs::unique_unit_tech_value`). With a caster's sheet (attack 50) he is an army unit (`units::role_of`), so he fights. His spheres are chosen by the spells they open and cast by `magic.rs`. `casters::govannon` plays Teach Spellcasting: he casts it where it teaches enough (`magic::teach_value`, 40 or more), else walks up to 10 turns inside our land to the stack or city worth most.

### Guybrush Threepwood (`UNIT_GUYBRUSH`)
*Hero (melee), tier 3 · 360 hammers · HP 60, attack 70, defense 70, 1 move · Iron Working · Lanun · world unit · Boarding, Hero free*

**Role.** Swashbuckler: duelist's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Lanun pirate hero: a swordsman of attack and defense 70 with Boarding (from a ship he can attack naval units and capture them) and bronze to mithril weapons. Sing does nothing (`allow_ai` off).

**Playing it well.** Carry him on a ship and board enemy vessels to steal their navy; on land he is a solid melee hero for raids on coastal cities.

**AI: Partial.** The hero step trains him and research gets 1500 for Iron Working (`civs::unique_unit_tech_value`); he is a land army unit. Boarding is never used: the AI never attacks from a ship with a land unit (its warships fight ship to ship, `warships.rs`; docs/ENTITIES.md "Units: in the field").

### Hemah (`UNIT_HEMAH`)
*Hero (arcane), tier 4 · 180 hammers · HP 35, attack 70, defense 35, 1 move, work rate 200 · Arcane Lore, the Octopus Overlords as state religion · every civilization · world unit; leaves a civilization without the religion · Channeling I-III, Hero free*

**What it does.** The Overlords' archmage: two spheres at the third rank long before Strength of Will, the Hero's experience, and Hastur's Razor (every unit within 1, ours and theirs, gets a damage value drawn at random from the damage of all those units; an AI casts it only when one of its own units in range is hurt).

**Playing it well.** Choose the two strongest spheres you have mana for and use him as an early archmage. Hastur's Razor is a gamble that pays when a wounded stack of yours stands next to a healthy enemy one: the wounds are shared out.

**AI: Partial.** The hero step trains him once the Overlords are the state religion; with attack 70 he is an army unit, not a caster (`units::role_of`). His spheres are chosen by the spells they open (`magic::promotion_value`) and cast by `magic.rs`. Hastur's Razor is worth the hit points the enemies next to him lose by sharing out the damage, less what ours lose (`magic::hasturs_razor_value`).

### Herne (`UNIT_HERNE`)
*Hero (mounted), tier 4 · 240 hammers · HP 50, attack 121, defense 56, 3 moves, 25% withdrawal · Iron Working, Horseback Riding · Kuriotates · world unit · Blitz, Centaur, Hero free*

**Role.** Hunt Lord: skirmisher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Kuriotates' centaur hero: attack 121, 3 moves, Blitz (two attacks a turn), withdrawal, no fortifying, bronze to mithril weapons. Sprint (Hasted and then Fatigued) is `allow_ai` off.

**Playing it well.** A raider and finisher: attack twice a turn with Blitz, at wounded units, withdraw from bad fights, and never leave him exposed where his defense of 56 will be attacked.

**AI: Valued.** The hero step trains him, scored with his moves and withdrawal (`production::best_unit`), and research heads for his techs as the Kuriotates' own content (`civs::own::own_tech`); he fights as an army unit. Blitz is not exploited: a campaign strike attacking again with Blitz units was tried and measured flat (`civs/hippus.rs`).

### Hyborem (`UNIT_HYBOREM`)
*Hero (demon), tier 4 · 100 hammers · HP 90, attack 100 +20 unholy, defense 100, 2 moves · the Infernals' founding · Infernal · world unit · Demon, Gela, Hero, Loyalty, Sentry free (and Immortal at the start); +5 to the Armageddon counter*

**Role.** Soul-Taker: abductor's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Infernal leader in person, created with the Infernals when the Armageddon counter reaches 25, on a plot where a city can stand (immortal once: he returns to the capital the first time he dies). Gela gives +20 unholy attack and defense; Loyalty makes him immune to capture. Hyborem's Whisper (world spell, Way of the Wicked; it takes effect without him): an event offers the three most valuable Ashen Veil cities of other civilizations (not capitals or strongholds), and the chosen one becomes the Infernals'. If he is killed in battle after that the Infernals lose all their traits except Fallow for good, although he returns to the capital as other heroes do.

**Playing it well.** Keep him alive (traits ride on him) and build Ritual: Hyborem's Whisper once Way of the Wicked is known and three Ashen Veil cities of other civilizations qualify.

**AI: Not an AI choice.** The rules create him (`ffh/events.rs`). He is an army unit (`UNITAI_HERO`) with no care for his traits. Ritual: Hyborem's Whisper is started once Way of the Wicked is known and three Ashen Veil cities qualify (`world_rituals::civ_gate`), the spell takes effect without him, and the event's city is chosen by `events::choose`.

### Kithra Kyriel (`UNIT_KITHRA`)
*Hero (mounted), tier 3 · 180 hammers · HP 50, attack 88, defense 64, 3 moves, 1 first strike, 35% withdrawal · Feral Bond, the Fellowship of Leaves as state religion · every civilization · world unit; leaves a civilization without the religion · Elven, Hero free*

**Role.** Forest Lancer: duelist's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Fellowship's mounted hero (melee: he charges and strikes, and does not shoot): attack 88, defense 64, 3 moves, a first strike, immune to first strikes (which does nothing in a formation battle), a 35% withdrawal chance, sees stealthy units, the elves' forest movement, no fortifying.

**Playing it well.** A fast striker and hunter of hidden units (assassins, shadows); pick off wounded stragglers and withdraw.

**AI: Valued.** The hero step trains him once the Fellowship is the state religion, scored with moves, first strike and withdrawal; he fights as an army unit. His stealth detection and elven movement are not used on purpose.

### Loki (`UNIT_LOKI`)
*Hero, tier 1 · 180 hammers · HP 60, attack 20, defense 20, 2 moves, defends only, 100% defensive withdrawal · no tech · Balseraphs · world unit · Channeling I-II, Chaos I, Magic Immune, Mind I free*

**What it does.** The Balseraph trickster: he enters rival territory, cannot attack, and escapes from almost any fight (he withdraws when attacked outside a city while an open plot remains, so he dies only when surrounded or in a city). His spells: Disrupt (in another team's city: two turns of hurry anger and 0-2 of its owner's culture there lost; a city left with none becomes his owner's without war, its owner's attitude -4; a stronghold never flips), Entertain (in a city: two turns of extra happiness, and in a foreign city he takes population / 2 + 1 gold from its owner), Create Puppet (a bound battle summon: an attack-20 puppet that copies the promotions he holds outside his career and stands beside him in his battles) and Inspiration; Dance of Blades is Wonder only since 2026-12-08. With no SPELL rows, he casts Mind I's Daze (-10 accuracy on the enemy side) once as his innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** Walk him into a neighbour's new or low-culture border city at peace and Disrupt every turn until it flips: cities for free, without a war. Entertain in rivals' big cities for gold. Keep him out of encirclement.

**AI: Directed.** The hero step trains him; `civs/balseraphs.rs` walks him at peace to the nearest reachable city of a civilization we are not at war with whose owner culture is below 20 and does not grow, and casts Disrupt there every turn (not under No City Flipping From Culture, where it takes no city); with no such city and no war prepared he goes by sheltered steps to the rival city that pays most over 30 turns and casts Entertain there every turn (`balseraphs::entertain`); otherwise he moves as a caster (`units::role_of`: a hero that cannot attack) with the stacks; his puppet, a bound summon since 2026-12-08, is never cast on the map, so the end-of-turn cast that its `ai_weight` of 1000 once won every turn is gone. Docs/AI.md measured it (before then): 1-10 cities a game (about 3), the Balseraphs' fresh-seed win rate 9.4% -> 23.4%, and Lokis killed 78% -> 61% of the time once he moved as a caster. With the puppet out of the end-of-turn choice, Entertain (weight 50) and Inspiration now compete there when he is at home.

### Losha Valas (`UNIT_LOSHA`)
*Hero (melee), tier 3 · 300 hammers · HP 60, attack 70, defense 70, 1 move · Fanaticism · Calabim · world unit · Body I, Channeling I-II, Death I, Hero, Vampirism free*

**Role.** Blood Hunter: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Calabim's vampire hero: Vampirism (+10% attack and defense, +5% healing everywhere) and after each living unit she defeats she gains the Immortal promotion (she returns to the capital when killed). Spells: Feast (in our city: a citizen lost, experience for her), Feed (with a Bloodpet in the stack: it is sacrificed to heal her by 20%), Gift Vampirism (the Vampire promotion for every level-6+ unit, and level-4+ Moroi, on her plot), Raise Skeleton (Death I: a permanent skeleton, attack and defense 20 with 10 death attack and defense); Body I gives the units on her tile the Haste aura (since 2026-12-08 an aura, never cast). With no SPELL rows, she casts Body I's Quicken once as her innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** Keep her killing living units so she is always immortal, feast in cities above their happiness cap to level her, gift vampirism to your veterans, and raise skeletons as siege fodder.

**AI: Directed.** The hero step trains her and research gets 1500 for Fanaticism; she fights as an army unit. `civs/calabim.rs` values her Feast (in a city with a citizen above its happy cap, while she has under 30 experience) and Gift Vampirism (the Vampire promotion's worth for each level-6 unit on her plot), which FfH's terms never cast; Raise Skeleton is a lasting summon `magic.rs` casts at war, and Feed is cast by its weight of 10 when she is hurt 20 or more with a Bloodpet in the stack (the rules' AI gate). Nothing chooses living targets to renew her immortality.

### Lucian (`UNIT_LUCIAN`)
*Hero (melee), tier 2 · not trainable · HP 60, attack 40, defense 40, 1 move, +10% city attack · the Doviello start with him · world unit · Winterborn free*

**Role.** Frostfang: berserker's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A cheap early Doviello champion: an Axeman's attack and defense (40) with +10% city attack, Winterborn (+10% on snow and tundra), bronze to mithril weapons, and no Hero promotion.

**Playing it well.** An early rush or escort unit from turn 1. He cannot be trained again and, without the Hero promotion, does not return when killed.

**AI: Incidental.** The Doviello start with him (`player_init_free_units`), which uses up the one the world allows, so production never trains him; he fights as an army unit.

### Magnadine (`UNIT_MAGNADINE`)
*Hero (mounted), tier 3 · 360 hammers · HP 50, attack 121, defense 88, 4 moves, 50% withdrawal · Iron Working, Horseback Riding, Horse or Nightmare · Hippus · world unit · Commando, Courage, Hero free*

**Role.** Raider Lord: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Hippus warlord: attack 121, defense 88, 4 moves, a 50% withdrawal chance, Commando (uses enemy roads, a chance of a first strike), Courage, no fortifying, bronze to mithril weapons. Hire Units (in our cities: an event to hire units, `allow_ai` off).

**Playing it well.** The best raider of his time: strike deep, withdraw from bad odds, and finish wounded stacks. Hire mercenaries at the front when the war needs numbers fast.

**AI: Valued.** The hero step trains him, scored with his moves and withdrawal, and research heads for his techs as the Hippus' own content (`civs::own::own_tech`); he fights as an army unit. Hire Units is `allow_ai` off, so ffh-ai never casts it; Commando's road use is incidental.

### Mardero (`UNIT_MARDERO`)
*Hero (disciple), tier 4 · 240 hammers · HP 35, attack 100 +40 unholy, defense 50, 2 moves · Malevolent Designs, the Ashen Veil as state religion · every civilization · world unit; leaves a civilization without the religion · Channeling I-III, Demon, Entropy I, Hero, March, Stigmata free; +3 to the Armageddon counter*

**Role.** Dark Prophet: physician's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Veil's champion: attack 100 +40 unholy, defense 50, 2 moves, +40% against disciple units, a demon's resistances, March (heals every turn wherever he is), Stigmata (+1% attack and defense for every 2 points of the Armageddon counter) and Entropy I, whose Corrode he casts once as his innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells"); Rust is cast by no unit since 2026-12-08 (Wonder only).

**Playing it well.** Lead the Veil's armies against the Order and its Paladins; he never needs to stop to heal.

**AI: Valued.** The hero step trains him once the Veil is the state religion; he fights as an army unit. Rust, Wonder only, is worth 0; the rules cast Corrode (innate) with no AI decision, and his career is a disciple's, so Entropy stays at the first rank.

### Maros (`UNIT_MAROS`)
*Hero (melee), tier 4 · 180 hammers · HP 60, attack 60, defense 120, 1 move, +50% city defense · Iron Working · Khazad · world unit · Dwarven, Hero free*

**Role.** Stone Wall: bulwark's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Khazad's stone wall: defense 120 with +50% in cities, attack 60, the dwarves' hill movement, bronze to mithril weapons.

**Playing it well.** Fortify him in the capital or the most threatened border city; as a Bulwark, a career the Khazad favor, he holds almost anything of his time.

**AI: Partial.** The hero step trains him, but it scores heroes by attack (his 60, against a defense of 120), and trained as `UNITAI_HERO` he is a field army unit (`military::army`), not a garrison: the AI uses its best city defender as a slow attacker. He defends a city only when he happens to stand in an undefended city of ours (he then becomes its garrison) or the stack defends a city in peril.

### Meshabber of Dis (`UNIT_MESHABBER`)
*Hero (demon), tier 4 · 1200 hammers · HP 60, attack 190 +60 fire +60 unholy, defense 190, 6 unholy, 2 moves · Infernal Pact, the Ashen Veil as state religion, the Veil's holy city, an Armageddon counter of 70 · every civilization · world unit; leaves a civilization without the religion · Demon, Divine, Fire II, Immune to Fire, Sentry free; +3 to the Armageddon counter*

**Role.** Archdemon: juggernaut's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A great demon, immune to fire, with Fire II: in his battles he casts the battle spell Fireball (fire damage at the backmost unit of an enemy lane, with splash). He can only be trained in the Ashen Veil's holy city once the world is far toward Armageddon.

**Playing it well.** Late-game shock: fireball the defenders, then crush the weakened city yourself. Pair him with Veil priests and push the Armageddon counter to get him.

**AI: Valued.** The hero step trains him when the holy city of a Veil civilization can (at 1200 hammers, started once we have three cities whatever the turns, which ties that city up for a long time); a governed holy city outside the four that get empire orders is given him if it needs at most 60 turns (`governor::place_empire_orders`); nothing drives the Armageddon counter toward his threshold. He fights as an army unit, and his battles cast Fireball as a battle spell (valued at a flat 80, `magic::spell_worth`).

### Orthus (`UNIT_ORTHUS`)
*Hero (melee), tier 2 · not trainable · HP 60, attack 50, defense 50, 1 move, +25% city defense · appears for the barbarians at turn 75 (normal speed; not with the No Orthus option) · world unit · Hero, Loyalty, Orcish, Orthus's Axe free*

**Role.** Warlord: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The barbarians' first hero: an orc warlord placed on an empty plot (barbarian land preferred) at turn 75, with Orthus's Axe (equipment: Blitz and +10 fire attack and defense) and immunity to capture. When he dies, his axe drops on his tile as equipment, and an enemy that moves there captures it.

**Playing it well.** An early menace for whoever is nearest: meet him with two or three axemen on defensive terrain or behind walls, and take his axe for one of your heroes.

**AI: Not an AI choice.** The rules create him for the barbarians (`ffh/events.rs`, `cf_add_unit`). As a barbarian unit he attacks what he can beat at 50% odds or better and otherwise roams (`units::barbarian`). For the civilizations he is an ordinary barbarian threat (`production::barbarians_near`, the army's hunts).

### Rantine (`UNIT_RANTINE`)
*Hero (melee), tier 2 · 180 hammers · HP 60, attack 40, defense 40, 1 move · Bronze Working · Clan of Embers · world unit · Hero, Orcish free*

**Role.** Chieftain: duelist's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Clan's orc chief: an Axeman's attack and defense (40) with +25% against melee and bronze to mithril weapons, and Convert City: in a barbarian city where no barbarian unit is stronger than him (by rating: the higher of base attack and defense with its own points), the city becomes the Clan's, without a fight. A stronghold and its Wonder can be taken this way too, but it consumes him (docs/CARDS.md).

**Playing it well.** The Clan is at peace with the barbarians, so Rantine can walk into their towns and collect every barbarian city in reach whose garrison he outclasses, an early and cheap expansion.

**AI: Directed.** The hero step trains him and research gets 1500 for Bronze Working (`civs::unique_unit_tech_value`). `civs/clan_of_embers.rs` walks him, while no civilization is at war with us and he is healthy, to the nearest barbarian city within 15 turns whose visible units are no stronger than him, and casts Convert City there, plain barbarian cities first and a stronghold only when none is in reach (`rantine_target`); at war he joins the army. Docs/AI.md: +1.2 cities at turn 300 (t 3.2), and cities taken from the barbarians +17% in ordinary games.

### Rathus Denmora (`UNIT_RATHUS`)
*Hero (recon), tier 3 · 180 hammers · HP 30, attack 60, defense 30, 2 moves · Poisons · Sidar · world unit · Hero, Hidden, Marksman, Nether Blade, Stealth free*

**Role.** Ghost Blade: witch hunter's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Sidar ghost-hero: invisible (Hidden: other teams cannot see him, and +1 first strike, until he fights or casts), Marksman (+10 accuracy, +20 crit in a battle), immune to defensive strikes, +50% against melee, better results from villages, and the Nether Blade (+80% against heroes, +20 death attack and defense). Hide makes him invisible again (`allow_ai` off).

**Playing it well.** A hero-killer and assassin: walk unseen to an enemy hero or a valuable weak unit, strike, then hide again next turn.

**AI: Partial.** The hero step trains him and research gets 1500 for Poisons; he fights as an army unit. He starts invisible, which protects him until his first fight, but the AI can never re-hide him (Hide is `allow_ai` off, which ffh-ai never casts), and nothing points him at enemy heroes for his Nether Blade.

### Rosier Oathtaker (`UNIT_ROSIER_OATHTAKER`)
*Hero (mounted), tier 4 · not trainable · HP 50, attack 77 +10 holy, defense 56, 3 moves, 25% withdrawal · no source in the base game · world unit · Hero, Immune to Disease free*

**What it does.** Rosier before his fall: the holy twin of Rosier the Fallen (+10 holy attack instead of unholy, +40% against disciple units, no fortifying). Nothing in the vendored data or the rules creates him: no building, event, spell or civilization names his class.

**Playing it well.** Not available in a normal game.

**AI: Not an AI choice.** No path gives him to anyone; were he created, his `UNITAI_HERO` would make him an army unit.

### Rosier the Fallen (`UNIT_ROSIER`)
*Hero (mounted), tier 4 · 180 hammers · HP 50, attack 77 +10 unholy, defense 56, 3 moves, 25% withdrawal · Corruption of Spirit, the Ashen Veil as state religion · every civilization · world unit; leaves a civilization without the religion · Hero, Immune to Disease free; +2 to the Armageddon counter*

**Role.** Oathbreaker: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Veil's fallen knight: attack 77 +10 unholy, defense 56, 3 moves, withdrawal, +40% against disciple units (priests, paladins, monks), immune to disease, no fortifying.

**Playing it well.** A priest-hunter and raider: pick off enemy disciples and wounded units, withdraw from bad fights.

**AI: Valued.** The hero step trains him once the Veil is the state religion, scored with moves and withdrawal, and he fights as an army unit. His bonus against disciples is not used to choose targets beyond the generic odds.

### Saverous (`UNIT_SAVEROUS`)
*Hero (demon), tier 2 · 180 hammers · HP 60, attack 50 +20 unholy, defense 50, 1 move · Mind Stapling, the Octopus Overlords as state religion · every civilization · world unit; leaves a civilization without the religion · Demon, Hero free*

**Role.** Wrecker: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Overlords' champion: a demon (immune to death, poison and unholy, fearless) of attack 50 +20 unholy with +25% against melee units, bronze to mithril weapons.

**Playing it well.** Lead the Overlords' infantry against melee armies; keep him away from holy damage.

**AI: Valued.** The hero step trains him once the Overlords are the state religion, and he fights as an army unit.

### Sphener (`UNIT_SPHENER`)
*Hero (angel, disciple), tier 4 · 300 hammers · HP 53, attack 150 +40 holy, defense 90, 2 moves · Righteousness, the Order as state religion · every civilization · world unit; leaves a civilization without the religion · Angel, Channeling I-III, Demon Slaying I, Divine, Hero, Life I, Medic I-III free; -3 to the Armageddon counter*

**Role.** Archangel: physician's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Order's archangel: attack 150 +40 holy, defense 90, 2 moves, +40% against demons, an angel's resistances, Medic III, and the Order's high-priest spells: Bless, Heal, Cure Disease, Unyielding Order (ends unrest in one of our cities while he stays), Sanctify (Life I: removes city ruins and graveyards, -1 Armageddon each, a graveyard yielding an Einherjar; with the No Plot Counter option it also restores hell terrain around), and Sacrifice (`allow_ai` off). Life stays at the first rank: his career is a disciple's. With no SPELL rows, he casts Life I's Mend (heal 68) once as his innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** The Order's best unit: lead the army against demons and the Veil, bless and heal the stack each turn, and sanctify ruins to pull the Armageddon counter back.

**AI: Valued.** The hero step trains him once the Order is the state religion; he fights as an army unit, blesses and heals his stack by `magic.rs` (Bless before strikes and at the end of the turn, Heal on the hurt), and casts Unyielding Order as a city spell when he stands in a city. Sanctify is cast where he happens to stand on a Graveyard, on ruins, or by hell terrain of ours (`magic::sanctify_value`).

### Teutorix (`UNIT_TEUTORIX`)
*Hero (archery), tier 4 · 180 hammers · HP 40, attack 120, defense 72, 2 moves · Engineering, Iron Working · Malakim · world unit · Hero, Nomad free; +1 Overcouncil vote*

**Role.** Siegebreaker: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Malakim's siege hero: attack 120, defense 72, ignoring the defense of city buildings (`ignore_building_defense`, which now matters only to a missile's cover: in a formation battle a city's walls grow its guards and give its defenders nothing, docs/SIEGES.md), +25% attack and defense in desert, Nomad (+20% more there and double moves on desert), and a 30% chance of a defensive strike (+25% damage) on units attacking his stack.

**Playing it well.** A strong back-row shooter for sieges and the field; in the desert he is nearly unbeatable. Against a walled city he fights as any shooter does, so bring siege engines for the guards.

**AI: Valued.** The hero step trains him and research heads for his techs as the Malakim's own content (`civs::own::own_tech`); he fights as an army unit and in the operations' strikes. His power score is his attack rating with his moves (`production::best_unit`); the battle forecast his strikes are decided on plays his rows.

### The Black Wind (`UNIT_BLACK_WIND`)
*Hero (ship), tier 3 · 300 hammers · 10/10, 4 moves, 20% withdrawal, carries 2 land units · Optics · Lanun · world unit · Hero free*

**What it does.** The Lanun hero ship: a 10-strength pirate vessel that no enemy patrol intercepts (`never_intercepted`), +3 gold for each fight it wins, and room for two land units.

**Playing it well.** Run a closed sea: ferry a hero and an escort past the patrols for a landing, and collect gold from every victory.

**AI: Partial.** A coastal city trains it in the hero-ship step (`production::decide`, `Role::SeaHero`), on its default `UNITAI_ASSAULT_SEA`; docs/AI.md: Black Wind trained in 0% -> 69% of Lanun games after the rule. With cargo space it is a transport (`units::role_of`, `naval::transport`): settlers overseas and amphibious assaults. Idle as a transport it plays as a warship (`warships::free_transport`, `warships::play`).

### The Mithril Golem (`UNIT_MITHRIL_GOLEM`)
*Hero (golem), tier 4 · 1200 hammers · HP 90, attack 250, defense 250, 1 move, +60% city attack · Mithril Working, Mithril, the Runes of Kilmorph as state religion, Kilmorph's holy city, an Armageddon counter of 70 · every civilization · world unit; leaves a civilization without the religion · Channeling III, Divine, Golem, Sentry free*

**What it does.** Kilmorph's avatar: attack and defense 250 with +60% city attack, a golem (fearless, immune to death and poison, slow to heal), no unit can upgrade into it, and Earthquake (every plot within 1: units unfortified, about a quarter of each city's buildings and improvements destroyed; it declares war on the owners it hits).

**Playing it well.** A city breaker for the end of the world: quake the city from next door, then walk in. Getting it means owning Kilmorph's holy city and letting the Armageddon counter climb.

**AI: Valued.** The hero step trains it in Kilmorph's holy city when the rules allow (1200 hammers, started once we have three cities whatever the turns; in a governed one outside the four that get empire orders if it needs at most 60 turns, `governor::place_empire_orders`). Research counts it at a third for Mithril Working while we have no Mithril, which that tech reveals; nothing drives the counter toward 70. It fights as an army unit; Earthquake is valued before strikes at 15 per enemy in the target city when the golem stands next to it (`magic::py_value`).

### The War Machine (`UNIT_WAR_MACHINE`)
*Hero (mounted), tier 4 · 240 hammers · HP 75, attack 209, defense 152, 3 moves, 25% withdrawal · Engineering, Bowyers and a Siege Workshop in the city · Doviello · world unit · Hero free*

**Role.** Siege Beast: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Doviello's siege beast: attack 209, defense 152, 3 moves, withdrawal, +50% against mounted units, no fortifying. It has the Hero promotion but an attacker's default AI. Each tile it enters loses its feature (forest, jungle), on the Doviello's own land too, and its improvement on the land of an enemy at war (not in a raid war; never a permanent improvement).

**Playing it well.** A mid-game battering ram that outclasses everything of its time: build a Siege Workshop for it as soon as its techs come and lead every Doviello offensive with it. Keep it off your own forests.

**AI: Valued.** The Hero promotion makes it a hero for production (`production::is_hero`; as an ordinary attacker it never won on cost), so the hero step trains it, but only in a city that already has a Siege Workshop: `production::enabler_building` does not build buildings for heroes, so the workshop comes from `campaign::siege_building` (for siege engines, in the most productive city, when an operation wants them). Research heads for its techs and the workshop's as the Doviello's own content (`civs::own::own_tech`). It fights as an army unit (`UNITAI_HERO`).

### TumTum (`UNIT_TUMTUM`)
*Hero (mounted), tier 3 · 150 hammers · HP 50, attack 132, defense 80, 3 moves · Trade · the barbarians only · world unit · Hero, Orcish, Valor free*

**Role.** Boar Charger: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The barbarians' boar-riding ogre: attack 132, 3 moves, +25% against recon units, Valor (an extra experience point for each unit he kills, 10% magic resistance).

**Playing it well.** When TumTum appears, guard workers and border towns with strong defenders; he hits hard but defends at 80 without terrain help, so attack him on open ground.

**AI: Not an AI choice.** No civilization trains him; barbarian cities put him near the top of their fixed list once they can (`cf_barb_city_production`: 100000 while none exists, below only the Acheron's 150000), called from `production::choose`. He then raids as a barbarian unit (`units::barbarian`).

### Valin Phanuel (`UNIT_VALIN`)
*Hero (mounted), tier 4 · 180 hammers · HP 50, attack 66 +20 holy, defense 48, 3 moves, 25% withdrawal · Orders from Heaven, the Order as state religion · every civilization · world unit; leaves a civilization without the religion · Demon Slaying I, Hero, Immune to Disease free; -2 to the Armageddon counter*

**Role.** Knight-Champion: duelist's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Order's knight: attack 66 +20 holy, defense 48, 3 moves, withdrawal, +40% against demons, immune to disease, no fortifying.

**Playing it well.** An early Order hero for hunting barbarians, demons and undead.

**AI: Valued.** The hero step trains him once the Order is the state religion (Orders from Heaven), scored with moves and withdrawal, and he fights as an army unit.

### Wilboman (`UNIT_WILBOMAN`)
*Hero (melee), tier 3 · 360 hammers · HP 90, attack 70, defense 70, 1 move · Iron Working · Illians · world unit · Hero, Immune to Cold, Sentry, Vulnerable to Fire free*

**Role.** Avalanche: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Illians' frost giant: attack and defense 70, +25% on tundra and snow, immune to cold, 50% more fire damage, +1 sight, bronze to mithril weapons; he cannot enter desert.

**Playing it well.** A defender and attacker for the Illians' frozen lands; keep him away from fire casters.

**AI: Valued.** The Hero promotion makes him a hero (`production::is_hero`; his attacker's default AI made him lose every comparison on cost before), so the hero step trains him: docs/AI.md, Wilboman trained in 5% -> 45% of Illian games after the rule. Research gets 1500 for Iron Working (`civs::unique_unit_tech_value`). He fights as an army unit.

### Yvain (`UNIT_YVAIN`)
*Hero (disciple), tier 4 · 240 hammers · HP 35, attack 90, defense 45, 2 moves · Commune with Nature, the Fellowship of Leaves as state religion · every civilization · world unit; leaves a civilization without the religion · Channeling I-III, Divine, Elemental, Hero, Life I, Medic I-III, Nature I free; Nature affinity +20 per mana*

**Role.** Forest Lord: physician's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Fellowship's forest lord: attack 90, defense 45, +50% in forest and +100% in ancient forest, +50% against animals, moves through impassable terrain, an elemental (fearless, immune to death and poison), Medic III, and the Fellowship's spells: Summon Treant (in forest: a permanent treant, attack and defense 100), Summon Tiger, Bloom, Heal, Cure Disease, Treetop Defense (fortifies his stack in a forest) and Sanctify. With no SPELL rows, he casts Nature I's Thornlash (poison damage) once as his innate spell as a battle opens (docs/ENGAGEMENTS.md, "Battle spells").

**Playing it well.** Defend the Fellowship's forests with him: in an ancient forest his attack and defense double, and there he can raise a permanent Treant (one per unit able to cast it) and replace it when it is lost. Heal the army between fights.

**AI: Valued.** The hero step trains him once the Fellowship is the state religion; he fights as an army unit. Summon Treant and Summon Tiger are cast by `magic.rs` as lasting summons at war or with enemies about (`magic::summon_value`), Heal and Cure Disease when needed, Treetop Defense by its weight of 10, Bloom by FfH's +10, Sanctify where he happens to stand on a Graveyard, on ruins, or by hell terrain of ours. Nothing keeps him in forests, where he is strongest and can summon treants.

## Great people

### Decius (`UNIT_DECIUS`)
*Great person · not trainable · 2 moves, defends only · no civilization in the base game*

**What it does.** A named Great Commander from a scenario: no playable civilization has him (his class is the Great Commander's, but no civilization lists him). A unit on his plot (for an AI player, one of attack rating above 50) can take him as the Great Commander promotion (Join Commander, Decius); splitting him off again gives Decius back.

**Playing it well.** Not available in normal play.

**AI: Not an AI choice.** No base-game player gets him. If one did, `units::role_of` would make him a great person (`UNITAI_ENGINEER`), who walks to the capital and finds nothing to do there (he can neither lightbulb, join a city nor start a golden age, `units::great_person`); a strong unit standing with him would absorb him by FfH's terms (the promotion's value, `casting::ffh_value`).

### Great Bard (`UNIT_ARTIST`)
*Great person · not trainable · 2 moves, defends only · from Bard points (Bards, Taverns, Freak Shows and cages, wonders) · every civilization*

**What it does.** It can perform a Great Work (+4000 culture in a city, and the end of the city's occupation), add research to a technology (1000 plus 2 per population), join a city as a Great Bard specialist, help start a golden age, or build the Song of Autumn, the shrine of the Fellowship of Leaves in its holy city.

**Playing it well.** A Great Work makes a border city's culture win flips, or lifts your city toward the culture lifeboat (the most cultured city when the counter reaches 100, Influential or better: docs/ARMAGEDDON_ENDING.md); early on, a lightbulb or a settled Bard (culture and commerce every turn) is usually worth more. With the Fellowship's holy city, the Song of Autumn shrine pays a gold a turn for every Fellowship city in the world.

**AI: Directed.** `units::great_person` gives it a Great Work in the civilization's bid city when its plan is the culture lifeboat (`victory::great_work`), then the Song of Autumn if one of our cities is the Fellowship's holy city and can build it (`units::great_person_build`), and otherwise walks it to the capital to lightbulb (`MISSION_DISCOVER`), else to join as a specialist, else a golden age (any great person with no way to the capital now does so where it stands). Since every Bard that can lightbulbs, Bards join cities almost never.

### Great Commander (`UNIT_COMMANDER`)
*Great person · not trainable · 2 moves, defends only · from Commander points (Command Post, Heroic and National Epics, Basilica, several wonders) or freed from a lair · every civilization*

**What it does.** A war leader with no research of its own: a unit on its plot (for an AI player, one of attack rating above 50) can take it as the Great Commander promotion (+10 attack and defense, +1 experience for each unit it kills; Join Commander), which can later be split off again. With Recruiter it can recruit in one of our cities (population / 3 + 1 random units, from scouts to champions and longbowmen as our techs allow, twice as many with a Temple of the Order; the Commander is spent). It can also build a Command Post or help start a golden age.

**Playing it well.** Recruit in a big city at the start of a war for an instant army, or attach it to your best attacker so it levels faster; the Command Post (+20% military production, +2 experience) is worth it only in the city that trains your army.

**AI: Partial.** It is a great person (`units::role_of`: `UNITAI_ENGINEER`): `units::great_person` walks it to the capital, where it cannot lightbulb or join and a golden age needs two different great people (`BASE_GOLDEN_AGE_UNITS` 2), so it usually waits. At the end of a turn in a city of ours it casts Recruit when that city gives two recruits or as many as our best (`magic::recruit_value`; the Bannor cast it at the start of the turn, `civs::bannor`), unless a unit of attack rating above 50 on its plot takes it first by FfH's terms (Join Commander, valued as the promotion, `casting::ffh_value`). The Command Post is never built by it (`units::great_person_build` builds only shrines).

### Great Engineer (`UNIT_ENGINEER`)
*Great person · not trainable · 2 moves, defends only · from Engineer points (Guild of Hammers, Mines of Galdur, Soul Forge, shrines) · every civilization*

**What it does.** It can hurry production (500 hammers plus 20 per population), add research to a technology (1000 plus 2 per population), join a city as a Great Engineer specialist, or help start a golden age.

**Playing it well.** Its best use is a wonder: rush the Great Library, a Tower or a religion's wonder you would otherwise lose the race for. With no wonder in sight, a lightbulb or a settled engineer in the production city.

**AI: Directed.** `units::great_person_build` sends it to a city of ours within 20 turns that is building a world or national wonder, when at least two thirds of the rush would go into it (`MISSION_HURRY`); otherwise `units::great_person` lightbulbs in the capital (then join, then golden age). In a traced game it rushed a wonder 3 times of 10; the others found no wonder in progress (docs/AI.md, "Round 6"). No city starts a wonder for it to rush.

### Great Merchant (`UNIT_MERCHANT`)
*Great person · not trainable · 2 moves, defends only · from Merchant points (Bazaar of Mammon, Great Lighthouse, Nox Noctis) · every civilization*

**What it does.** It can conduct a trade mission in a foreign city (500 gold plus 200 for every gold of the mission's trade: what one caravan of a route from that city to our capital would pay a turn, times `TRADE_MISSION_PERCENT` (25%), docs/TRADE.md; scaled by game speed), add research to a technology (1000 plus 2 per population), join a city as a Great Merchant, help start a golden age, or build Nox Noctis, the Council of Esus's shrine in its holy city. It may enter rival territory.

**Playing it well.** A trade mission to a big distant city funds a war or a round of upgrades at once; a lightbulb or a settled merchant pays over time. With the Esus holy city, the shrine.

**AI: Partial.** `units::great_person` builds Nox Noctis in a holy city of ours (`units::great_person_build`) and otherwise lightbulbs in the capital (then join, then golden age); the AI never conducts trade missions (no `MISSION_TRADE` anywhere in `ffh-ai`). Nothing compares the gold of a mission with the research of a lightbulb.

### Great Prophet (`UNIT_PROPHET`)
*Great person · not trainable · 2 moves, defends only · from Prophet points (Priests, the Asylum, Dies Diei, The Necronomicon, other wonders and the Altar stages) · every civilization*

**What it does.** It can add research to a technology (1000 plus 2 per population), join a city as a Great Prophet, help start a golden age, and build a religion's shrine in its holy city (Code of Junil, Dies Diei, Nox Noctis, Song of Autumn, Stigmata on the Unborn, Tablets of Bambur, The Necronomicon: a gold a turn for every city in the world with the religion, plus culture and more) or a stage of the Altar of the Luonnotar.

**Playing it well.** The first Prophet of a religion you founded builds its shrine: that is the best gold source of the early game. Later Prophets go to the Altar of the Luonnotar if you aim at its lifeboat, or lightbulb religious and philosophical techs.

**AI: Directed.** When the civilization can prepare a lifeboat, `victory::altar_work` first sends it to build the next stage of the Altar of the Luonnotar (since 2026-12-14; the final stage is a city's own build); otherwise `units::great_person_build` sends it to build a shrine in the nearest holy city of ours it has a way to within 20 turns; otherwise it lightbulbs in the capital (`units::great_person`). Measured: before this rule no AI ever built a shrine (0 in 16 games); with it, 65 shrines in 24 full games, research +3% and culture +5% from turn 300 (docs/AI.md, "Round 6").

### Great Sage (`UNIT_SCIENTIST`)
*Great person · not trainable · 2 moves, defends only · from Sage points (Great Library, Catacomb Libralus, Inspiration, Sages) · every civilization*

**What it does.** The research great person: it adds more research to a technology than the others (1500 plus 3 per population), joins a city as a Great Sage, helps start a golden age, and can build an Academy (+50% research in its city) or the Ashen Veil's shrine, Stigmata on the Unborn, in its holy city.

**Playing it well.** The first Sage usually builds an Academy in the capital or the best research city: it pays every turn for the whole game, where a lightbulb pays once. Later Sages lightbulb key techs or settle.

**AI: Directed.** `units::great_person` builds Stigmata on the Unborn in a Veil holy city of ours (`units::great_person_build`), founds an Academy where its research over the turns left beats his lightbulb (`units::academy`), and otherwise lightbulbs in the capital (`MISSION_DISCOVER`).

## Summons

**Bound battle summons.** Most of these units are never on the map. A caster keeps one summon bound to it (its owner's choice, else its strongest), and the rules call it into each battle the caster fights: one body, or two under a leader with the Summoner trait. The creatures have no turns of their own: each attack the caster makes is spent ordering every one of them that still stands to attack once, with the caster's earned MAG growth; the caster uses its own spells again when the last has fallen, and if it falls first they get no more orders (docs/ENGAGEMENTS.md, "Summons"). Affinity counts the mana its owner has: no node is built.

**How the AI gets them.** It never binds or releases a summon, so each of its casters calls its strongest, with no AI decision. What it does decide is the caster's two spheres, by the spell the first rank opens and a share of the second's (a half for a caster with Channeling II, a quarter before: `magic::promotion_value`), a summon counting by its attack rating (x 20 per 10 points, half again with collateral, at most 200: `magic::spell_worth`). The third rank counts for nothing, so its summons come only with a sphere picked for its earlier spells.

### Air Elemental (`UNIT_AIR_ELEMENTAL`)
*Summon, tier 4 · HP 60, attack 50 +20 lightning, defense 50, 2 moves, flying · Summon Air Elemental (Air III) (a bound battle summon) · Air affinity +10 per mana*

**What it does.** A flying elemental that crosses water and any terrain and sees two plots further (Sentry I-II); immune to lightning, death and poison. Each living unit it kills creates a Lightning Elemental. It gains 10 lightning attack and defense for every Air mana its owner has. The Tower of the Elements gives its builder a permanent one, with an Earth, a Fire and a Water Elemental, each held in the Tower's city, and makes every elemental Strong (+10 attack and defense).

**Playing it well.** Average for a tier-4 summon (attack 50 +20 lightning) until several Air mana lift it; bind a stronger summon when the caster knows one.

**AI: Incidental.** A bound summon of the third rank: the AI picks Air for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section). Affinity, Strong and the Lightning Elementals are not counted.

### Aurealis (`UNIT_AUREALIS`)
*Summon, tier 4 · HP 60, attack 60, defense 60, 1 move · Summon Aurealis (Sun III) (a bound battle summon) · Sun affinity +20 per mana*

**What it does.** A sun elemental (immune to death, poison and fear), attack and defense 60, plus 20 fire attack and defense for every Sun mana its owner has: the only summon with a double affinity.

**Playing it well.** The Sun mage's hammer: with two or three Sun mana an Aurealis reaches the Earth Elemental's 110 in every battle of its caster.

**AI: Incidental.** A bound summon of the third rank: the AI picks Sun for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section).

### Battering Ram (`UNIT_BATTERING_RAM`)
*Siege, tier 2 · HP 40, attack 10, defense 6, 1 move, bombards 25% a turn · Create Battering Ram: a Khazad melee unit in a forest, with Engineering (3 turns), for good*

**What it does.** A Khazad field engine: a melee unit standing in a forest builds one over three turns, using up the forest, and it bombards a city: 25% of each guard's HP a turn, less the walls' bombard defense, and half that on its soldiers (docs/SIEGES.md, "Bombarding"). It cannot really fight, cannot fortify, and gives no military happiness.

**Playing it well.** The Khazad's siege without a workshop: build rams in the forests next to an enemy city and wear its guards down before the axes go in. Each costs a forest and three turns of a soldier.

**AI: Unused.** Create Battering Ram is `allow_ai` off, so ffh-ai never casts it (`casting::castable_spells`); no AI ever has a ram. (If one existed, `magic::raised` would count it as a unit summoned for good, and `campaign.rs` would bombard with it.)

### Djinn (`UNIT_DJINN`)
*Summon, tier 4 · HP 60, attack 10, defense 10, 2 moves · Summon Djinn (Metamagic III) (a bound battle summon) · affinity +10 with every mana*

**What it does.** A Metamagic elemental of attack and defense 10 that gains 10 for every mana resource of any type its owner has (attack and defense, or typed attack for the mana with a damage type): weak for a poor empire, a powerhouse for one with a dozen.

**Playing it well.** Worth casting only with many mana sources: a mana-rich empire (or one that trades for mana) turns its Metamagic mages into Djinn callers whose summon outhits most units.

**AI: Incidental.** A bound summon of the third rank: the AI picks Metamagic for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section). Nothing weighs how much mana the empire has.

### Earth Elemental (`UNIT_EARTH_ELEMENTAL`)
*Summon, tier 4 · HP 90, attack 110, defense 110, 1 move · Summon Earth Elemental (Earth III) (a bound battle summon) · Earth affinity +10 per mana*

**What it does.** The strongest common elemental: attack and defense 110 and 90 HP (plus 10 per Earth mana), large (two cells of a formation), immune to death, poison and fear.

**Playing it well.** A city and stack breaker in every battle of its caster; it takes two of the squad's places, which the squad keeps free for it.

**AI: Incidental.** A bound summon of the third rank: the AI picks Earth for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section).

### Fire Elemental (`UNIT_FIRE_ELEMENTAL`)
*Summon, tier 4 · HP 60, attack 60 +30 fire, defense 60, 2 moves, collateral 50 (up to 4 units, to 30%) · Summon Fire Elemental (Fire III) (a bound battle summon) · Fire affinity +10 per mana*

**What it does.** A fire elemental whose hits splash onto the target's neighbours (collateral 50), immune to fire, death and poison.

**Playing it well.** Fire's squad-softener: its splash wears down the enemy rows beside its targets, and with Fire mana and the Tower of the Elements it grows strong. It does little against fire-immune units and less against the demons' 20% fire resistance.

**AI: Incidental.** A bound summon of the third rank: the AI picks Fire for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section).

### Fireball (`UNIT_FIREBALL`)
*Summon, tier 3 · HP 60, attack 0 +40 fire, defense 0, 1 move, flying, collateral 50 (up to 4 units, to 30%), bombards 10% · Fireball (the Arcane Barge's) or Wonder, for one turn*

**What it does.** A flying missile: it ignores terrain, is immune to first strikes, does collateral damage, and dies in the attack (suicide). It cannot capture, and its death causes no war weariness; it can also bombard a city (10%), which destroys it too.

**Playing it well.** Since Fire II's Fireball became a battle spell (2026-11-05), only the Arcane Barge and Wonder make this missile: send the Barge's Fireballs at a coastal city or shore stack right before your real attack.

**AI: Partial.** Only the Arcane Barge's Fireball and Wonder make it now, and the AI never trains the Barge. `magic.rs` casts the Barge's Fireball before an attack (the summon's fight and collateral, `magic::summon_fight`) and at the end of the turn when a target at 5% or better is in reach; the Fireball attacks at once (`magic::summons_attack`, `casting::summons_attack`). The AI casts in the summon-suicide mode (`casting::end_turn`, `magic::cast_phases`), in which the rules leave the Fireball to attack rather than bombard (`unit_cast_create_unit`), so its Fireballs never bombard.

### Flesh Golem (`UNIT_FLESH_GOLEM`)
*Summon, tier 3 · HP 90, attack 60, defense 60, 1 move · Graft Flesh (Body III), for good*

**What it does.** A permanent golem (no promotions, slow healing, immune to death, poison and fear). Other units stacked with it can be sacrificed into it (Add to Flesh Golem): it takes their promotions (not careers, spheres, races, equipment, Channeling II-III or Divine) and gains 10 attack (defense) points when the sacrificed unit's attack (defense) rating was higher.

**Playing it well.** A sink for obsolete units: feed it old warriors, wounded veterans and promoted scouts, and it grows into a heavily promoted monster that costs the support of one unit.

**AI: Partial.** Graft Flesh is cast at the end of the turn while at war or with enemies about, worth its attack rating (`magic::summon_value`: a lasting summon, rating / 10 x 10); the golem is an army unit. (`magic::raised` marks it, but the duel-order strike that sends raised units in after the collateral attackers runs only where `military::forecast_on` is off, for the barbarians; a civilization's strike orders whole battles, `campaign::strike_forecast`.) Add to Flesh Golem is `allow_ai` off, so the AI's golems never grow.

### Floating Eye (`UNIT_EYE`)
*Summon (air), tier 0 · no strength, 4-plot recon range · Floating Eye (Metamagic I), for one turn*

**What it does.** A flying eye that reveals four plots around it, sees invisible units and may enter rival territory; it cannot fight.

**Playing it well.** Cheap reconnaissance: before a march, an Eye shows the enemy city's garrison and any hidden Shadows or Assassins lying in wait.

**AI: Unused.** Every AI value of the cast is 0: `magic::summon_fight` and FfH's summon term both rate a summon by its attack rating, which is 0 (`magic::summon_value`, `casting::summon_value`), so neither `magic.rs` nor FfH's choice ever casts it. (The Amurites' adepts, with Metamagic from their palace, could cast it and Haste, and cast nothing useful, docs/AI_LOG.md, "Training casters for their spells".)

### Host of the Einherjar (`UNIT_EINHERJAR`)
*Summon, tier 3 · HP 60, attack 30 +20 holy, defense 30, 1 move · Summon Host of the Einherjar (Law II) (a bound battle summon) · disciple*

**What it does.** Angelic warriors (immune to fear; resist holy and poison fully, death by half): on the map its wins added turns, but a battle summon leaves after its battle whatever it wins. Sanctify cast on a Graveyard also raises one (a map unit).

**Playing it well.** A modest summon (attack 30 +20 holy) whose holy damage makes it good against undead and demons.

**AI: Valued.** A bound summon of the second rank: its attack rating is part of what makes the AI pick Law for a caster (see the top of this section).

### Ice Elemental (`UNIT_ICE_ELEMENTAL`)
*Summon, tier 3 · HP 60, attack 20 +20 cold, defense 20, 1 move, +10% on tundra, +20% on snow · Summon Ice Elemental (Ice II) (a bound battle summon) · Ice affinity +10 per mana*

**What it does.** A weak elemental of the cold, immune to cold and vulnerable to fire. A bound one fights wherever its caster does; only one on the map (from Wonder) cannot enter desert or burning sands.

**Playing it well.** Only worth it with Ice mana and on snow and tundra, where the bonuses and affinity add up; otherwise a weak extra body in the squad.

**AI: Valued.** A bound summon of the second rank: its attack rating is part of what makes the AI pick Ice for a caster (see the top of this section). Its attack of 20 keeps that part small.

### Kraken (`UNIT_KRAKEN`)
*Summon (sea), tier 4 · 17/17, 4 moves · Summon Kraken (an Overlords disciple with Channeling III and Divine, next to water), for good*

**What it does.** A permanent sea beast of 17 strength with Stealth (it can Hide), the strongest naval unit most players will ever see. It gives no military happiness. Exploring a lair at sea may also release one as a barbarian.

**Playing it well.** Sea control for the Overlords: a Kraken sinks transports and warships, blockades a rival's coast and escorts your own fleets.

**AI: Valued.** Summoned at the end of the turn while at war or with enemies about (`magic::summon_value`: a lasting summon worth its attack rating / 10, x 10). A sea unit is Naval to `units::role_of`, and since the warships (2026-11-11) it plays as one (`warships::play`: it attacks enemy ships it beats, escorts invasions, patrols to guard our seas or blockade an enemy's). Hide is `allow_ai` off, so its Stealth is not used on purpose.

### Meteor (`UNIT_METEOR`)
*Summon, tier 4 · HP 60, attack 0 +60 fire, defense 0, 1 move, flying, collateral 100 (up to 4 units, to 60%), bombards 15% · Breathe Fire (a dragon's ability), for one turn*

**What it does.** A dragon's breath: a suicide flying missile (attacking or bombarding destroys it) with 60 fire attack and defense and heavy collateral damage, immune to first strikes, causing no war weariness. Drifa and the other dragons cast it (Acheron, Held, never does).

**Playing it well.** A dragon breathes before it attacks: the Meteor's collateral wounds the whole stack the dragon is about to hit.

**AI: Valued.** A dragon of ours breathes for the hit points the Meteor's fight takes, collateral damage included (`magic::summon_value`): before a strike on the target next to it (`magic::cast_phases`), else at the end of the turn, where the Meteor attacks at once at 5% or better (`casting::summons_attack`). The barbarians' Acheron, Held, never breathes.

### Mistform (`UNIT_MISTFORM`)
*Summon, tier 4 · HP 60, attack 60, defense 60, 2 moves · Summon Mistform (Shadow III) (a bound battle summon) · Shadow affinity +10 per mana*

**What it does.** An invisible elemental with attack and defense 60; as a battle summon it fights only in its caster's battles.

**Playing it well.** A solid tier-4 summon for a Shadow III caster.

**AI: Incidental.** A bound summon of the third rank: the AI picks Shadow for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section).

### Pit Beast (`UNIT_PIT_BEAST`)
*Summon, tier 3 · HP 90, attack 70 +10 unholy, defense 60, 1 move · Summon Pit Beast (Entropy II) (a bound battle summon)*

**What it does.** A demon beast (immune to death, poison, unholy and fear), large (two cells), attack 70 +10 unholy, 90 HP.

**Playing it well.** A strong front-row body for an Entropy II caster's battles; it takes two of the squad's places.

**AI: Valued.** A bound summon of the second rank: its attack rating is part of what makes the AI pick Entropy for a caster (see the top of this section).

### Puppet (`UNIT_PUPPET`)
*Summon, tier 2 · HP 60, attack 20, defense 20, 1 move · Create Puppet (Balseraph arcane units) (a bound battle summon)*

**What it does.** A puppet of its maker: it copies the promotions its caster holds outside its career (not race or equipment), so it knows the caster's spheres. On each command it casts their highest-tier battle spell if that is a damage spell, and strikes otherwise (in the same tier, a charm or hex goes before a damage spell); as a bound summon it has no innate opening cast (`engagement/training.rs`). It fights at -20% attack and defense and -10% magic (Puppet promotion), and it is not alive. It gives no military happiness.

**Playing it well.** The Balseraph trick: every Balseraph caster with Channeling I brings one more body into its battles, which repeats its damage spell weakly (or strikes, if its best battle spell is a charm, a hex or a heal), for the price of one place in the squad.

**AI: Not an AI choice.** It is a bound summon; Create Puppet needs only Channeling I, which every Balseraph arcane unit but the Mystic has, so there is nothing for the AI to choose. The `ai_weight` of 1000 that once made casters make one every turn no longer applies: the spell is never cast on the map.

### Puppet (`UNIT_PUPPET_LOKI`)
*Summon, tier 2 · HP 60, attack 20, defense 20, 1 move · Create Puppet (Loki only) (a bound battle summon)*

**What it does.** Loki's own puppet: it copies the promotions he holds outside his career (not race or equipment), may enter rival territory, and withdraws from 10% of the fights it loses on defense.

**Playing it well.** Loki's decoy: it stands beside him in his battles and takes hits meant for him.

**AI: Not an AI choice.** As the Balseraph puppet, a bound summon; Loki knows it by himself, so the AI makes no choice about it.

### Sand Lion (`UNIT_SAND_LION`)
*Summon, tier 3 · HP 60, attack 50 +10 fire, defense 50, 3 moves, +40% on desert · Summon Sand Lion (a Malakim arcane unit with Channeling II, on desert or Burning Sands) (a bound battle summon)*

**What it does.** A fast desert beast (Nomad: double moves and +20% more on desert) that sees invisible units; the Malakim summon it only on desert or Burning Sands.

**Playing it well.** The Malakim's desert ally: a caster with Channeling II fighting on desert calls one into the battle, at +40% there. Fight wars in the desert.

**AI: Valued.** As the other bound summons (only on desert); Channeling II, which opens it, the AI takes anyway. Nothing moves casters onto desert for it.

### Severed Soul (`UNIT_SEVERED_SOUL`)
*Summon, tier 2 · HP 60, attack 0, defense 0, 1 move, flying, invisible · Sever Soul (the Divided Soul), for one turn*

**What it does.** The wandering soul of the Divided Soul: invisible to all, it explores around its body and can Call Form, teleporting the Divided Soul to its plot (and ending itself).

**Playing it well.** A teleport: send the Soul to the plot you want, scout it unseen, and call the body there.

**AI: Unused.** It defends only and has attack 0, so every summon value is 0 (`magic::summon_fight` returns nothing for it; `casting::summon_value` rates the attack rating): Sever Soul is never cast, and Call Form is `allow_ai` off anyway.

### Skeleton (`UNIT_SKELETON`)
*Summon, tier 1 · HP 60, attack 20 +10 death, defense 20, 1 move · Raise Skeleton (Death I and Channeling I), for good*

**What it does.** A permanent undead soldier (immune to death, poison, disease and fear; holy hurts it more), which cannot move on the turn it is summoned. Barrows spawn them as barbarians, and barbarian skeletons that reach level 3 become Spectres. No military happiness.

**Playing it well.** Keep one per unit with Death I and Channeling I, raise another when one is lost, and use them as cheap front-row bodies (attack 20 +10 death, 60 HP): they cost no hammers and take the hits meant for the squad's better units.

**AI: Valued.** Raise Skeleton is cast at the end of the turn while at war or with enemies about (`magic::summon_value`, a lasting summon worth its attack rating); skeletons are army units and fight in their squad's battles; the duel-order strike that sent them in right after the collateral attackers as siege fodder (`magic::raised`) now runs only where `military::forecast_on` is off (the barbarians), a civilization's strike ordering whole battles (`campaign::strike_forecast`). Casters who know it come from the caster corps when Death is the sphere worth having (see the Adept).

### Spectre (`UNIT_SPECTRE`)
*Summon, tier 4 · HP 60, attack 30, defense 30, 2 moves · Summon Spectre (Death II) (a bound battle summon) · Death affinity +10 per mana*

**What it does.** An undead ghost with Fear: before a battle it fights in, attacking or defending, living enemies without fear immunity may sit it out. Barbarian Skeletons become Spectres at level 3, and barbarian Spectres become Wraiths at level 5.

**Playing it well.** A light summon (attack 30) whose Fear matters against living squads; useless against undead, golems and fear-immune units.

**AI: Valued.** A bound summon of the second rank: its attack rating is part of what makes the AI pick Death for a caster (see the top of this section). Fear is not counted.

### Treant (`UNIT_TREANT`)
*Summon, tier 4 · HP 90, attack 100, defense 100, 1 move · Summon Treant (a Fellowship disciple with Channeling III and Divine, in a forest), for good*

**What it does.** A permanent tree spirit of attack and defense 100 (90 HP, two cells of a formation) with Woodsman I-II (+60% attack and defense in forest and jungle, double moves there), vulnerable to fire. When it loses a fight, a young forest grows on its plot. March of the Trees and lair exploration can also create Treants.

**Playing it well.** Forest defenders: Treants on forested hills next to your cities hold against anything without fire; in your own forests they move fast. Keep them away from fire magic and Pyre Zombies.

**AI: Valued.** Summoned at the end of the turn while at war or with enemies about (`magic::summon_value`, worth its attack rating); an army unit afterwards, fighting in its squad's battles (the duel-order strike that spent units summoned for good early, `magic::raised`, runs only where `military::forecast_on` is off, for the barbarians). Woodsman terrain is not weighed when it chooses where to fight.

### Water Elemental (`UNIT_WATER_ELEMENTAL`)
*Summon, tier 4 · HP 60, attack 80, defense 80, 1 move · Summon Water Elemental (Water III) (a bound battle summon) · Water affinity +10 per mana*

**What it does.** A water-walking elemental that fights on land or across coast; when it loses, it splits into two smaller Water Elementals (25% damage each, Weak unless it was Strong) with the same remaining duration. Weak ones do not split again. A bound one (Summon Water Elemental) does not split: it is its battle's only.

**Playing it well.** Attack and defense 80 in every battle of its caster: a sturdy middle summon.

**AI: Incidental.** A bound summon of the third rank: the AI picks Water for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section).

### Wraith (`UNIT_WRAITH`)
*Summon, tier 4 · HP 60, attack 60 +30 death, defense 60, 2 moves · Summon Wraith (Death III) (a bound battle summon) · Death affinity +10 per mana*

**What it does.** The strongest death summon: undead with Fear and Vile Touch (the living units it fights may wither: -10% attack and defense, -20 healing, half experience). Call of the Grave on a Graveyard raises three, and barbarian Spectres become Wraiths at level 5.

**Playing it well.** The strongest death summon: its Fear and Vile Touch weaken living squads. Its death damage is wasted on undead, demons and golems.

**AI: Incidental.** A bound summon of the third rank: the AI picks Death for its earlier spells, and an Archmage or a hero with Channeling III then calls it (see the top of this section). Fear and Vile Touch are not counted.

## Equipment

### Athame (`EQUIPMENT_ATHAME`)
*Item · not trainable · carried as the Athame promotion: +30 poison attack and defense, inflicts Plagued in combat · Yersinia's own item (drops when she dies)*

**What it does.** Like every item, the Athame exists in two forms: an immobile unit of attack and defense 0 lying on a plot, and a promotion on the unit that carries it. A unit on the item's plot picks it up with Take Athame (`SPELL_TAKE_ATHAME_UNIT`, which kills the item unit and gives the promotion), or takes it from another unit of the same owner in its stack (`SPELL_TAKE_ATHAME_PROMOTION`); ships, siege engines, spell units (Fireball, Meteor, Eye, Severed Soul), and Illusions cannot; other summons can (`spells_b.rs::take_equipment_checks`). When the carrier dies, the item drops on its plot as a unit of the carrier's owner (`unit/lifecycle.rs`, `unit_kill`), and any enemy that moves onto that plot captures it, even a unit that cannot capture (`unit/combat.rs`, "equipment is always captured"). The Athame itself adds 30 poison attack and defense and may afflict the living units its bearer fights with Plagued (-60% strength, 20 less healing a turn, until cured). Its only source is Yersinia, the third Horseman of the Apocalypse (barbarian).

**Playing it well.** Kill Yersinia with a stack that can advance onto her plot in the same turn, so the Athame is yours at once; give it to a fast attacker, where the poison counts in every fight and a plagued survivor is nearly harmless afterwards. Poison-immune targets (undead, demons, elementals) ignore the extra attack.

**AI: Not an AI choice.** The rules make and drop it. The AI never walks to an item: a unit of ours that ends the turn on the item's plot takes it by FfH's spell terms at the end of the turn (`casting::end_turn`, `casting::ffh_value`: the item promotion's `units::promotion_value`, here 30 poison points x 4, and no `ai_weight`), the first of our units there to cast; an enemy's item near our cities counts as an enemy unit for the field armies (`military::find_targets`) and as a goody for explorers (`units::explore_target`, through `plot_is_revealed_goody`). Take Athame (promotion) has no AI weight, so the AI never passes the Athame on to a better unit, and the plague it spreads is not valued.

### Black Mirror (`EQUIPMENT_BLACK_MIRROR`)
*Item (world limit 1) · not trainable · carried as the Black Mirror promotion, which casts Mirror · Alazkan's own item*

**What it does.** An item (see Athame for how items are carried, dropped and captured). The promotion has no combat effect; it lets its bearer cast Mirror (`SPELL_MIRROR`, `spells_a.rs::spell_mirror`): a copy of the bearer with all its promotions (but no items), its damage, level and experience appears on its plot as an Illusion for one turn, already having cast (an attacking Illusion cannot take a unit below 10% health, and it heals fully for each living unit it kills, which only a defending one can do). The bearer must not be immune to magic, and no visible enemy may stand on its plot. It comes into play when Alazkan the Assassin, the Svartalfar hero who starts with it, dies.

**Playing it well.** A second copy of a high-level hero for a turn: cast it before an attack so the illusion takes the first, worst fight, or next to a city to make an attack look stronger than it is. It is worth most on a strong, heavily promoted unit.

**AI: Not an AI choice.** Picked up by a unit of ours that ends the turn on it (`casting::ffh_value`: the promotion is worth only the minimum 1 to `units::promotion_value`), never fetched; a unit rated more than 20 above its bearer on the same tile takes it (`ai_weight` 50). A bearer casts Mirror at the end of every turn it can for its flat `ai_weight` of 50 (`casting::ffh_value`; Mirror lives in Python, so `magic::understood` leaves it to FfH's terms), whatever the situation: the copy stands through the other players' turns and expires at the start of ours (`unit_do_turn`), so it never attacks.

### Crown of Akharien (`EQUIPMENT_CROWN_OF_AKHARIEN`)
*Item · not trainable · carried as the Crown of Akharien promotion: immune to spells cast on the map and to auras · also the wonder of the same name (Arcane Lore, 900 hammers, world limit 1)*

**What it does.** An item that is also a world wonder (see Athame for items). Built as the wonder `BUILDING_CROWN_OF_AKHARIEN` (+2 research, +2 culture, +100% research, 2 Great Sage points), it can be lifted out of its city by a unit there (Take Crown of Akharien (building), which removes the wonder and gives the promotion) and set down again in one of the owner's cities (Drop Crown of Akharien, which builds the wonder there). Carried, it makes the bearer immune to spells cast on the map, not to battle spells. Razing a city that holds the wonder leaves the item to the razer (`player/cities.rs`).

**Playing it well.** Usually it is a research wonder: build it in the best science city and leave it there. Lift it only to move it to a better city: it protects nobody from enemy mages in a battle, and while it is carried, the +100% research is lost.

**AI: Not an AI choice.** The AI builds the wonder for its research and culture (the generic building value; buildings entry). Take (building) is `allow_ai` off, so the AI never lifts it. A unit of ours ending the turn on the item unit takes it (`casting::ffh_value`: minimum 1, no AI weight; magic immunity is not valued), and a bearer in one of our cities drops it at the end of the turn, rebuilding the wonder, because Drop is valued by the building's value there (`casting::ffh_value`, `production::building_value`), far above the 1 the promotion is worth. The item unit never constructs it (it holds, `units::role_of`: Other).

### Crown of Command (`EQUIPMENT_CROWN_OF_COMMAND`)
*Item · not trainable · carried as the Crown of Command promotion: 30% chance to capture a defeated unit · Stephanos's own item*

**What it does.** An item (see Athame). Its bearer has a 30% chance to capture the unit it defeats in combat (`combat_capture_percent`, `unit/combat.rs`): the loser becomes the winner's unit at 75% damage, keeping its promotions. It enters play when Stephanos, the first Horseman of the Apocalypse (barbarian, Armageddon counter 40), dies.

**Playing it well.** Put it on your best attacker in a war against strong units: every third win or so adds an enemy unit to your army, which pays most against expensive units: champions, knights, beasts. Units immune to capture (Loyalty, many heroes) and immortal ones never join you.

**AI: Not an AI choice.** Picked up by a unit of ours that ends the turn on it, at the minimum value (`units::promotion_value` does not read the capture chance), never fetched; a unit rated more than 20 above its bearer on the same tile takes it (`ai_weight` 50). The captures happen in the rules whenever its bearer wins; the AI does not pick that bearer's fights for them.

### Empty Bier (`EQUIPMENT_EMPTY_BIER`)
*Item · not trainable · carried as the Empty Bier promotion: +20 defense, double fortification bonus · Donal Lugh's own item*

**What it does.** An item (see Athame). Its bearer gets +20 defense and twice the fortification bonus. It drops when Donal Lugh, the Bannor hero who carries it, dies.

**Playing it well.** A defender's item: give it to the best garrison unit of a threatened city, where the fortification bonus is doubled every turn it stays put. On an attacker it is nearly wasted.

**AI: Not an AI choice.** A unit of ours ending the turn on it takes it (`casting::ffh_value`: `ai_weight` 50 + `units::promotion_value`, which reads the promotion's own weight of 100 and the +20 defense as a percentage of the unit's own, twice for a garrison unit: `stat_changes_value`); a stronger unit in the stack may take it over (Take (promotion), weight 50, AI gate: a rating more than 20 above the holder's; docs/AI_ONLY_RULES.md, A2), but not from Donal, who has it for free. The AI does not route it to a city defender; the doubled fortification is not valued.

### Gela (`EQUIPMENT_GELA`)
*Item · not trainable · carried as the Gela promotion: +20 unholy attack and defense · Hyborem's own item*

**What it does.** An item (see Athame). Its bearer gets 20 unholy attack and defense. It drops only when Hyborem, the Infernal hero who carries it, truly dies (an immortal Hyborem is reborn in his capital and keeps it).

**Playing it well.** Twenty points of unholy attack suit a fast attacker; holy and unholy-resistant targets (angels, demons, undead) shrug part of it off.

**AI: Not an AI choice.** Taken by a unit of ours ending the turn on it (`casting::ffh_value`: weight 50 + the promotion's own weight 100 + 20 unholy points x 4 in `units::promotion_value`), and passed to a stronger unit in the stack (Take (promotion), weight 50, AI gate), never taken from Hyborem. Never fetched.

### Godslayer (`EQUIPMENT_GODSLAYER`)
*Item · not trainable · carried as the Godslayer promotion: +30 attack and defense, 100% magic and damage-type resistance, +1000% against the Avatar · given to a rival when the Illians complete Ascension*

**What it does.** An item (see Athame). When Auric Ascends (the Illian ritual Ascension), the rules give the Godslayer to the player of another team (not the barbarians, a crusade's Host, nor the builder's vassal, master, or fellow vassal) ranked best by a random draw (+2000 for a human, +50 per rank above 20th; `ffh/events.rs`, `ev_ascension`): a human gets it through an event that hides it on a remote plot (`random_events_a.rs::do_godslayer`, `cf_place_treasure`), an AI in its capital (docs/AI_ONLY_RULES.md, A4). Its bearer gets +30 attack and defense, full resistance to magic and to every damage type, and +1000% against units with the Avatar promotion (Auric Ascended, the only one); if Auric Ascended wins against its bearer he dies anyway (`spells_a.rs::post_combat_auric_ascended_won`).

**Playing it well.** Hand it to a fast unit and go for Auric Ascended before the Illians use him: the +1000% makes the fight a formality, and killing him strips the Illians of their leader traits. Until then it makes any unit a strong, spell-proof defender.

**AI: Not an AI choice.** In an AI's capital the first garrison unit to cast takes it at the end of the turn (`casting::ffh_value`: weight 50 + the promotion's weight + the +30 attack and defense as percentages of the unit's own, the defense twice for a garrison unit: `units::stat_changes_value`), a stronger unit in the city takes it over (Take (promotion), weight 50, AI gate). Nothing then sends that unit after Auric Ascended: the +1000% against the Avatar and the resistances are not valued (`units::promotion_value`), and the bearer stays a garrison unit.

### Golden Hammer (`EQUIPMENT_GOLDEN_HAMMER`)
*Item · not trainable · carried as the Golden Hammer promotion: +10 attack; or given to the city as a free Engineer specialist · unreachable since 2026-11-11: nothing makes one*

**What it does.** FFH2's Gifts of Nantosuelta, the Luchuirp world spell, put a Golden Hammer in each of the caster's cities; Ritual: Upgrade replaced it (2026-11-11, docs/PORTING.md), so no rule makes a Golden Hammer now, and the unit and its two spells stay in the data, unreachable. Each can either be picked up as an item (see Athame) giving +10 attack, or used in its city with Give Hammer to Craftsman (`SPELL_GIVE_HAMMER_TO_CRAFTSMAN`: the hammer is consumed and the city gets a permanent free Engineer specialist, `spells_a.rs::spell_give_hammer_to_craftsman`).

**Playing it well.** Almost always give it: a free Engineer in every city (+2 production and 3 Great Engineer points a turn each, for the rest of the game) is worth far more than +10 attack on one unit. Cast Gifts once you have most of your cities, and give the hammers in production cities first if any must wait.

**AI: Directed.** `civs/luchuirp.rs` (`spell_value`) zeroes Take Golden Hammer (unit) for a unit standing in one of our own cities, so the hammer gives itself at the end of the turn (Give Hammer has `ai_weight` 20 and costs nothing by FfH's terms, `casting::ffh_value`): measured, production +11.8% at turn 300 and great people +47% in the games where the Luchuirp cast Gifts (docs/AI.md, "Luchuirp"; before it the garrison warriors took 59 of 72 hammers). A hammer that falls to another civilization is taken for its +10 attack by that civilization's units (the take is worth 50 plus that attack as a percentage of the unit's own, the give 20). The hammer unit itself has the great-person role (`units::role_of`: `UNITAI_ENGINEER`) and simply holds, being immobile.

### Healing Salve (`EQUIPMENT_HEALING_SALVE`)
*Item · not trainable · carried as the Healing Salve promotion, used up by the Healing Salve ability · from lairs and treasure chests*

**What it does.** An item (see Athame) that is a single use: its bearer can cast Healing Salve (`spells_a.rs::spell_healing_salve`), which heals it completely and cures Diseased, Plagued, Poisoned and Withered, then removes the promotion. Sources: exploring a lair (`lairs.rs::lair_good_outcomes`) and opening a treasure chest.

**Playing it well.** A free full heal for a key unit (a hero, a high-level attacker) in the middle of a campaign, best used right after a fight that left it badly hurt and far from a city; it also clears plague and withering, which ordinary healing is slow to fix.

**AI: Not an AI choice.** An AI almost never gets one: it cannot explore lairs (the Explore Lair spells are `allow_ai` off and an AI unit entering a lair destroys it; docs/AI_ONLY_RULES.md, A4) nor open chests. One it does hold is picked up by a unit ending the turn on it (weight 50 + the minimum promotion value), and a bearer drinks it at the end of the first turn it has 25 damage or more (the rules' AI gate in `req_healing_salve`; FfH's weight 100, `casting::ffh_value`), wherever it is.

### Infernal Grimoire (`EQUIPMENT_INFERNAL_GRIMOIRE`)
*Item · not trainable · carried as the Infernal Grimoire promotion, which casts Read the Grimoire · also the wonder of the same name (Infernal Pact, 400 hammers, world limit 1)*

**What it does.** An item that is also a world wonder (see Athame and Crown of Akharien). The wonder (1 free tech, 1 Great Sage point; a 21% chance on completion that a Balor of the Devils appears beside the city) can be taken out of its city as the promotion, whose bearer can cast Read the Grimoire (`spells_b.rs::spell_read_the_grimoire`): a random result each time, 20% Summon Spectre, 20% Unholy Taint, 20% Wither, 10% Summon Pit Beast, 10% Burning Blood, 10% the Demon promotion, 10% the reader dies.

**Playing it well.** As a wonder it is a free tech for 400 hammers; as an item it is a gamble that summons a Spectre or Pit Beast three times in ten and kills its bearer one time in ten, so read it with a cheap unit, never a hero.

**AI: Unused.** All three Take spells and Read the Grimoire are `allow_ai` off (docs/AI_ONLY_RULES.md, D), so an AI never takes it from the wonder, never picks the item up, never reads it. It can only build the wonder for its generic value (the Great Sage point, the free tech, and Hyborem's favourite, less the 21% Balor; buildings entry).

### Jade Torc (`EQUIPMENT_JADE_TORC`)
*Item · not trainable · carried as the Jade Torc promotion: 20% magic resistance, immune to poison · from lairs and treasure chests*

**What it does.** An item (see Athame). Its bearer resists hostile spells 20% more often and takes no poison damage. It comes from exploring a lair (`custom.rs::cf_explore_lair_big_good`) or opening a treasure chest (`spells_b.rs::spell_open_chest`, 1 chance in 7).

**Playing it well.** A defensive charm for a hero or caster that will face enemy mages or poison users (scorpions, spiders, the Scorpion Clan, assassins with Poisoned Blade).

**AI: Not an AI choice.** An AI gets one only by capturing it: it never explores lairs or opens chests (A4). If held, it is picked up by a unit ending the turn on it (weight 50 + the minimum promotion value: magic resistance and poison immunity are not valued) and passed to a stronger unit in the stack (Take (promotion), weight 50, AI gate).

### Nether Blade (`EQUIPMENT_NETHER_BLADE`)
*Item · not trainable · carried as the Nether Blade promotion: +20 death attack and defense, +80% against heroes · Rathus Denmora's own item*

**What it does.** An item (see Athame). Its bearer gets 20 death attack and defense and +80% against units with the Hero promotion. It drops when Rathus Denmora, the Sidar hero who carries it, dies.

**Playing it well.** The hero-killer: give it to a strong, fast attacker and hunt enemy heroes, which are usually the hardest single units in a stack; death damage does nothing to undead and demons.

**AI: Not an AI choice.** Picked up by a unit ending the turn on it (weight 50 + 20 death points x 4), passed to a stronger unit in the stack (Take (promotion), weight 50, AI gate), never taken from Rathus. The +80% against heroes is not valued (`units::promotion_value`) and nothing sends the bearer after heroes.

### Orthus's Axe (`EQUIPMENT_ORTHUSS_AXE`)
*Item · not trainable · carried as the Orthus's Axe promotion: Blitz, +10 fire attack and defense · Orthus's own item*

**What it does.** An item (see Athame). Its bearer gets Blitz (it may attack twice a turn) and 10 fire attack and defense. It drops when Orthus, the barbarian hero who appears around turn 75 (normal speed, `ffh/events.rs`, `ev_begin_game_turn`), is killed.

**Playing it well.** Blitz on a strong attacker is the prize: one unit can fight two battles in one turn, to clear weak stacks or finish off damaged defenders. Kill Orthus with a unit that can step onto his plot afterwards to capture the axe at once.

**AI: Not an AI choice.** Picked up by a unit ending the turn on it (weight 50 + 10 fire points x 4; Blitz is not valued), passed to a stronger unit in the stack (Take (promotion), weight 50, AI gate). The AI's stacks do not use Blitz for repeated attacks (`campaign::strike` drops units that have attacked; docs/AI_LOG.md, Warcry).

### Pieces of Barnaxus (`EQUIPMENT_PIECES_OF_BARNAXUS`)
*Item · not trainable · carried as the Pieces of Barnaxus promotion, which rebuilds Barnaxus in a Luchuirp city · Barnaxus's own item*

**What it does.** An item (see Athame) with no combat effect. When Barnaxus, the Luchuirp golem hero, is destroyed, his pieces drop. A unit carrying them into a Luchuirp city can cast Rebuild Barnaxus (`spells_b.rs::spell_rebuild_barnaxus`): Barnaxus is rebuilt for the city's owner at 75% damage with the city's production experience, and if the carrier is not Luchuirp, the Luchuirp like it 2 attitude points more.

**Playing it well.** For the Luchuirp, carry the pieces home and rebuild their hero at once. For anyone else at peace with the Luchuirp, returning them buys goodwill; at war, keep them out of Luchuirp cities.

**AI: Incidental.** A unit ending the turn on the pieces picks them up (weight 50), and a Luchuirp unit that carries them and ends its turn in one of its own cities rebuilds Barnaxus (`civs/luchuirp.rs`); nothing sends a unit for the pieces or home with them. Other civilizations never return them: to them the cast is worth only minus the promotion it removes (`casting::ffh_value`).

### Potion of Invisibility (`EQUIPMENT_POTION_OF_INVISIBILITY`)
*Item · not trainable · carried as the Potion of Invisibility promotion, drunk for Hidden · from nothing in a normal game*

**What it does.** An item (see Athame), single use: drinking it (`SPELL_POTION_OF_INVISIBILITY`) removes the potion and gives the Hidden promotion: invisible to other teams and +1 first strike, until the unit fights or casts. Nothing in a normal game creates one: FFH2's lair and Treasure Chest lists never include it.

**Playing it well.** Drink it to slip a unit past a defensive line, to scout a city, or to move a hero to the front unseen; the first strike (+2 speed) also helps its first battle, after which it is gone.

**AI: Not an AI choice.** An AI gets one only by capturing it (it never explores lairs, A4). Its bearer drinks it at the end of the first turn it holds it, wherever it is, because Hidden is worth its weight and first strike to `units::promotion_value` (`casting::ffh_value`, also `casting::buff_cast`); nothing times it before a move or an attack.

### Potion of Restoration (`EQUIPMENT_POTION_OF_RESTORATION`)
*Item · not trainable · carried as the Potion of Restoration promotion, drunk to cast again in the same turn · from nothing in a normal game*

**What it does.** An item (see Athame), single use: drinking it (`SPELL_POTION_OF_RESTORATION`, castable even after the unit has cast) removes the potion and the unit's "has cast" flag, so a caster can cast a second spell that turn. Nothing in a normal game creates one: FFH2's lair and Treasure Chest lists never include it.

**Playing it well.** Give it to your strongest caster and drink it on the turn a second spell decides a fight: two Fireballs or Maelstroms before an assault, or a summon and a blessing.

**AI: Unused.** It is picked up like any item (weight 50), but never drunk: by FfH's terms the spell is worth only minus the promotion it removes (`casting::ffh_value`; an ability, outside `magic::understood`).

### Rod of Winds (`EQUIPMENT_ROD_OF_WINDS`)
*Item · not trainable · carried as the Rod of Winds promotion: +10 lightning attack and defense per Air mana its owner has · from lairs and treasure chests*

**What it does.** An item (see Athame). Its bearer gets an affinity for Air mana: 10 lightning attack and defense for every Air mana resource its owner has (`unit/ffh.rs`, `unit_update_bonus_affinity`). It comes from lairs and chests (1 chance in 7).

**Playing it well.** Worth carrying for a civilization with several Air mana; with none it does nothing. Lightning damage is resisted by few units.

**AI: Not an AI choice.** An AI gets one only by capturing it. A unit ending the turn on it picks it up (weight 50 + the minimum value: affinity is not valued by `units::promotion_value`), whoever it is, and a stronger unit in the stack takes it over (AI gate); the AI neither steers it to a fighter nor looks for Air mana for it.

### Scorched Staff (`EQUIPMENT_SCORCHED_STAFF`)
*Item · not trainable · carried as the Scorched Staff promotion: +10 fire attack and defense per Fire mana its owner has · from nothing in a normal game*

**What it does.** An item (see Athame). Its bearer gets an affinity for Fire mana: 10 fire attack and defense for every Fire mana resource its owner has. Nothing in a normal game creates one: the Meteor event that gave it was a random event, and those are gone (docs/PORTING.md, "No random events").

**Playing it well.** Nothing to plan for: it does not appear.

**AI: Not an AI choice.** Moot: it never appears.

### Staff of Souls (`EQUIPMENT_STAFF_OF_SOULS`)
*Item · not trainable · carried as the Staff of Souls promotion: +30 death attack and defense, +10 death per Death mana its owner has · Ars Moriendi's own item*

**What it does.** An item (see Athame). Its bearer gets 30 death attack and defense and an affinity for Death mana (+10 death attack and defense per Death mana resource). It enters play when Ars Moriendi, the fourth Horseman of the Apocalypse (barbarian, counter 70), is killed.

**Playing it well.** One of the strongest items for an attacker of an evil civilization with Death mana; death damage is useless against undead and demons, which are common late in an Armageddon game.

**AI: Not an AI choice.** Picked up by a unit ending the turn on it (weight 50 + 30 death points x 4; the affinity is not valued), passed to a stronger unit in the stack (Take (promotion), weight 50, AI gate).

### Syliven's Perfect Lyre (`EQUIPMENT_SYLIVENS_PERFECT_LYRE`)
*Item · not trainable · carried as the Syliven's Perfect Lyre promotion (no combat effect) · also the wonder of the same name (Drama, 900 hammers, world limit 1)*

**What it does.** An item that is also a world wonder, handled like the Crown of Akharien: the wonder (+4 culture, +100% culture, 2 Great Bard points) can be lifted out as the promotion (Take (building)), carried, and dropped in another city of the owner to rebuild it (Drop); razing its city leaves the item to the razer. Carried, it does nothing.

**Playing it well.** Build it in the city whose culture you want to push (the culture lifeboat goes to the most cultured city); lift it only to move the culture bonus to a better city or to save it from a city about to fall.

**AI: Not an AI choice.** The AI builds the wonder for its culture (generic value, more in the bid city of a culture lifeboat plan, `victory::production`), never lifts it (Take (building) is `allow_ai` off), picks up the item unit when one of its units ends the turn on it (weight 50), and a bearer in one of our cities drops it there, rebuilding the wonder (Drop valued by the building's value, `casting::ffh_value`). It does not choose the city.

### The Dragon's Hoard (`EQUIPMENT_DRAGONS_HORDE`)
*Item · not trainable · carried as the Dragon's Hoard promotion (no combat effect) · also the building placed in Acheron's city (+4 gold, +8 culture, free Gems and Gold, Enchanted Blade for its units)*

**What it does.** When Acheron, the Red Dragon, appears in a barbarian city, the rules put the Dragon's Hoard in it (`ffh/events.rs`, `ev_unit_built`); in a barbarian city it also spawns a Disciple of Acheron (a Son of the Inferno once the barbarians know Sorcery) at the lair spawn rate each turn. The building gives +4 gold, +8 culture, a free Gems and a free Gold resource, and the Enchanted Blade promotion (+20% attack, defense and magic defense, dispellable) to melee units built in or passing through the city. Like the Crown of Akharien it can be lifted out as an item (Take (building)), carried, and dropped in a city of the owner (Drop); razing its city leaves the item to the razer.

**Playing it well.** Kill Acheron and take his city rather than razing it: the hoard's gold, culture and two luxury resources stay with the city, and the stream of fire adepts stops. Lift it only to move it to a safer or more central city.

**AI: Not an AI choice.** An AI that conquers the city keeps the building; it never lifts it (Take (building) is `allow_ai` off). Its item unit is picked up by a unit ending the turn on it (no AI weight: the minimum value), and a bearer in one of our cities drops it at once (Drop valued by the building's value: the gold and culture, not the resources or the promotion, `casting::ffh_value`).

### Timor Mask (`EQUIPMENT_TIMOR_MASK`)
*Item · not trainable · carried as the Timor Mask promotion: Fear, immune to fear · from lairs and treasure chests*

**What it does.** An item (see Athame). Its bearer causes Fear and is itself immune to it: in a battle each committed enemy that is not immune rolls the Fear check (worse the higher the bearer's rating over its own, better with its levels: docs/UNIT_STATS.md, section 10), and one that fails sits the battle out (docs/ENGAGEMENTS.md, "Morale"); no unit flees after the battle. It comes from lairs and chests (1 chance in 7).

**Playing it well.** On a strong attacker, some defenders sit each battle out and the rest fight outnumbered; on a city or hill defender, the same happens to attackers; and immunity keeps the bearer itself fighting against demons and undead with Fear.

**AI: Not an AI choice.** An AI gets one only by capturing it. A unit ending the turn on it picks it up (weight 50 + the minimum value: fear is not valued), and a stronger unit in the stack takes it over (AI gate).

### War (`EQUIPMENT_WAR`)
*Item · not trainable · carried as the War promotion: +30 unholy attack and defense, +1 to the Armageddon counter per living unit its bearer kills in combat · Buboes's own item*

**What it does.** An item (see Athame). Its bearer gets 30 unholy attack and defense, and every living unit it kills in combat adds 1 to the Armageddon counter (`modify_global_counter_on_combat`; the counter plays the Armageddon deck's cards as it rises, and starts Armageddon at 100). It enters play when Buboes, the second Horseman of the Apocalypse (barbarian, counter 50), is killed.

**Playing it well.** For an evil civilization that wants Armageddon, a fighting bearer pushes the counter; a good civilization should keep it off the battlefield (or on a garrison unit that rarely fights), since every living unit it kills brings the next disaster closer.

**AI: Not an AI choice.** Picked up by a unit ending the turn on it (weight 50 + 30 unholy points x 4), passed to a stronger unit in the stack (Take (promotion), weight 50, AI gate); its effect on the Armageddon counter is not weighed by anything in the AI, whatever the civilization's alignment.

## Animals

### Baby Spider (`UNIT_BABY_SPIDER`)
*Animal · not trainable · HP 60, attack 20 +10 poison, defense 20, 1 move, -25% city attack · 2% chance to grow into a Giant Spider on a win · born from Giant Spiders' victories*

**Role.** Venomous: skirmisher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A weak poisonous spider. It is never spawned on its own: a Giant Spider that wins a fight has a 5% chance to create one beside it (`UnitCreateFromCombat`), and lair exploration can call one as a henchman (`custom.rs::cf_explore_lair_big_bad`). Each win gives it a 2% chance to become a Giant Spider. Like every animal it fights with the handicap's animal modifier, cannot fortify, and as a barbarian may not enter owned land, nor plots with a resource or improvement except to attack (`unit/movement.rs`).

**Playing it well.** Free experience for scouts and warriors; kill spider nests early, before baby spiders grow into Giant Spiders in your jungles. A Satyr's Mesmerize Animal captures it.

**AI: Not an AI choice.** Animals belong to the barbarians and are played by `units::barbarian` (role Animal, `units::role_of`): attack an adjacent enemy at 50% odds or better (a city counts extra), else walk toward a visible enemy within 4 turns whose power is at most 80% of its own, else wander to a pseudo-random reachable plot; they cast through FfH's terms (`casting::end_turn`; `magic.rs` is off for the barbarians, `magic::enabled`). Civilizations capture animals with a Satyr's Mesmerize Animal; nothing gives Subdue Animal any more (see the Hunter). A captured animal keeps its AI type (`unit_convert`), so an AI's spider is still played by `units::barbarian`: it roams and fights alone, never garrisons or joins a stack.

### Bear (`UNIT_BEAR`)
*Animal · not trainable · HP 60, attack 50, defense 50, 1 move, -25% city attack · Create Den · native to forests · spawned by Bear Dens*

**Role.** Brute: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A strong early animal of the forests (`game/world.rs::create_animals` picks among the barbarian animals native to the plot's feature or terrain, on unowned land no civilization sees). Alone and undamaged on an unowned, unimproved flat tundra plot with no other Bear Den within 4 plots and a free land plot beside it, it can cast Create Den (`spells_a.rs::spell_create_den`): the plot becomes a Bear Den, a lair that spawns new bears now and then (`plot/terrain.rs`, at the handicap's lair spawn rate, while the area has few barbarians). A captured bear can be turned into a Dancing Bear (+1 happiness, +3 culture in a city, `MISSION_CONSTRUCT`). The Nature's Revolt ritual turns barbarian workers, warriors, scouts, hunters and axemen into bears, lions, tigers and wolves.

**Playing it well.** Early on a bear beats warriors and scouts: move around forests with care, clear dens before they multiply, and catch one with a Satyr for the Dancing Bear.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider); den-spawned bears get `UNITAI_ATTACK` and go through `military::army`, which for the barbarians is the same routine. The barbarians cast Create Den whenever they can (`ai_weight` 300, `casting::ffh_value`). A civilization's bear never does (`casting::gives_itself_away`): the spell makes its caster a barbarian. One that stands in a city that can spare it at peace becomes the Dancing Bear (`units::cage_beasts`).

### Elephant (`UNIT_ELEPHANT`)
*Animal · not trainable · HP 90, attack 80, defense 80, 1 move, -25% city attack, can only defend · native to grassland and plains · upgrades to War Elephant*

**Role.** Brute: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The strongest early animal, but defensive only: it never attacks, it just blocks the way. A captured elephant upgrades to the War Elephant (HP 75, attack 77, defense 56, 2 moves), the only animal with an upgrade.

**Playing it well.** Walk around it; capture one with a Satyr only if you can upgrade it, since a defender (defense 80) that cannot attack is of little use in the field (it can garrison a city).

**AI: Not an AI choice.** For the barbarians `units::barbarian` does nothing with it but wander (its attack power is 0, so it neither attacks nor hunts). An AI's captured elephant is upgraded to the War Elephant when the rules allow it and gold suffices (`units::upkeep`, the best upgrade by attack power); before that it waits in a city (`units::play`).

### Giant Spider (`UNIT_GIANT_SPIDER`)
*Animal · not trainable · HP 60, attack 40 +10 poison, defense 40, 1 move, 1 first strike, -25% city attack, invisible · native to jungle and forests · 5% chance to spawn a Baby Spider on a win*

**Role.** Venomous: skirmisher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** An invisible ambusher of jungles and forests: most units cannot see it until it attacks. Wins can spawn Baby Spiders. A captured one can become a Spider Pen (a free Silk resource, needs Animal Handling).

**Playing it well.** Escort workers and settlers through jungle; units that see invisible (recon units, Sentry) find them. A captured spider is worth the Spider Pen's Silk.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider). The AI never builds the Spider Pen.

### Giant Tortoise (`UNIT_GIANT_TORTOISE`)
*Sea animal · not trainable · 6/9, 1 move · native to ocean*

**What it does.** A sea animal of the open ocean, spawned in water areas (a fifth as many as on land, none in waters under 20 unowned tiles, `create_animals`). Tough on defense (9).

**Playing it well.** An obstacle for early galleys and triremes: go around it or attack it with a stronger ship.

**AI: Not an AI choice.** Barbarian ships and sea animals are Naval for `units::role_of` and play `warships::barbarian` (since the warships, 2026-11-11): they attack a ship they beat at the land animals' odds, hunt one within reach, pillage a sea improvement they stand on, and otherwise wander (`warships.rs`); a slow tortoise mostly wanders.

### Gorilla (`UNIT_GORILLA`)
*Animal · not trainable · HP 60, attack 40, defense 40, 1 move, -25% city attack · native to jungle*

**Role.** Brute: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A jungle animal. A captured one becomes a Gorilla Cage (+1 happiness, +3 culture) in a city with a Carnival; lair exploration in Ruins can call one as a henchman.

**Playing it well.** As the Bear: a danger to early scouts, experience for warriors, a cage for a Carnival city.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider). An AI's captured one becomes the cage in a city that can spare it at peace (`units::cage_beasts`).

### Griffon (`UNIT_GRIFFON`)
*Animal · not trainable · HP 60, attack 40, defense 40, 1 move, Flying, +50% against mounted units · native to grassland and plains*

**Role.** Raptor: duelist's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A flying animal: the Flying promotion gives +1 move and lets it cross water and impassable terrain at a flat cost of one move a plot (`unit/movement.rs`). It has +50% against mounted units and, unlike the other animals, no city attack penalty. Lair exploration can call one as a henchman.

**Playing it well.** Keep horsemen away from it; spearmen and archers handle it.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider).

### Hill Giant (`UNIT_HILL_GIANT`)
*Beast (animal) · not trainable · HP 90, attack 70, defense 70, 1 move, bombards 15% a turn, Sentry · native to desert · from the Pact of the Nilhorn*

**Role.** Brute: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A beast that counts as an animal (it spawns with the animals in deserts and, as a barbarian, cannot enter owned land), strong for its time and able to bombard a city's guards (15% of their HP a turn, less the walls' bombard defense) and soldiers (half that). Only Subdue Beasts captures it, not Subdue Animal, and since 2026-12-20 nothing gives that promotion: a wild one cannot be captured. The Pact of the Nilhorn project (Cartography, 500 hammers) gives its builder three, Larry, Curly and Moe, with 10 experience each.

**Playing it well.** Three strong early fighters that also bombard.

**AI: Not an AI choice.** Barbarian giants are played by `units::barbarian`. A giant the AI owns (Pact of the Nilhorn, which `production::nilhorn_pact` orders as part of an army short of units) serves in the army as a siege unit (`units::beasts_off_animal_ai`).

### Lion (`UNIT_LION`)
*Animal · not trainable · HP 60, attack 30, defense 30, 1 move, -25% city attack · native to grassland, plains and desert · 10% chance to grow into a Lion Pride on a win · spawned by Lion Dens*

**Role.** Pack Hunter: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The common animal of open land. Winning fights may turn it into a Lion Pride, which can found a Lion Den. A captured one becomes a Lion Cage (+1 happiness, +3 culture) in a city with a Carnival.

**Playing it well.** Kill lions while they are lions: prides make dens, dens make more lions.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider). An AI's captured one becomes the cage in a city that can spare it at peace (`units::cage_beasts`).

### Lion Pride (`UNIT_LION_PRIDE`)
*Animal · not trainable · HP 60, attack 40, defense 40, 1 move, -25% city attack · Create Den (Lion Den) · from Lions' wins*

**Role.** Pack Hunter: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A grown lion. Like the Bear, alone and undamaged, but on unowned, unimproved flat plains with no Lion Den within 4 plots, it can cast Create Den to make a Lion Den, a lair that spawns lions. A captured pride can also become a Lion Cage.

**Playing it well.** A priority target near your borders: each pride left alone is a future lair.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider); the barbarians cast Create Den whenever they can (weight 300). A civilization's pride never does (see Bear).

### Polar Bear (`UNIT_POLAR_BEAR`)
*Animal · not trainable · HP 60, attack 50, defense 50, 1 move, -25% city attack, Winterborn · Create Den (Bear Den) · native to snow and forests*

**Role.** Brute: mauler's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The bear of the snow, with Winterborn (+10% attack and defense on snow and tundra, some cold resistance). It is in the Bear's class (so it can found Bear Dens, which spawn ordinary Bears, on flat tundra but not on snow) and enters play through its own class, `UNITCLASS_POLAR_BEAR`, whose default unit it is. Lair exploration on snow can call one as a henchman. It can become a Dancing Bear.

**Playing it well.** As the Bear, in the north.

**AI: Not an AI choice.** As the Bear (see Bear): only the barbarians' cast Create Den.

### Scorpion (`UNIT_SCORPION`)
*Animal · not trainable · HP 60, attack 40 +10 poison, defense 40, 1 move, 1 first strike, -25% city attack · native to desert*

**Role.** Venomous: skirmisher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A desert animal with poison and a first strike, harder than its attack of 40 suggests for early units. Lair exploration can call one as the monster or a henchman.

**Playing it well.** Bring two units or a hunter into the desert early; poison-immune units ignore its extra damage.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider).

### Sea Serpent (`UNIT_SEA_SERPENT`)
*Sea animal · not trainable · 8/8, 1 move · native to ocean*

**What it does.** The strongest sea animal, spawned in large unowned waters (see Giant Tortoise) and called by lair exploration on water.

**Playing it well.** It outclasses early ships: keep triremes and settler boats out of its reach, or attack it with several ships.

**AI: Not an AI choice.** Barbarian ships and sea animals are Naval for `units::role_of` and play `warships::barbarian` (since the warships, 2026-11-11): they attack a ship they beat at the land animals' odds, hunt one within reach, pillage a sea improvement they stand on, and otherwise wander (`warships.rs`). A civilization's warships attack it when they beat it (`warships::play`).

### Tiger (`UNIT_TIGER`)
*Animal · not trainable · HP 60, attack 40, defense 40, 2 moves, -25% city attack · native to jungle · also summoned for good by Summon Tiger*

**Role.** Pack Hunter: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A fast jungle animal. Fellowship of Leaves priests with Channeling II and Divine summon tigers for good (Summon Tiger, a permanent summon). A captured one becomes a Tiger Cage in a city with a Carnival.

**Playing it well.** Its two moves catch workers in the open; a summoned tiger is a cheap early attacker and lair-clearer.

**AI: Not an AI choice.** Barbarian tigers are played by `units::barbarian` (see Baby Spider). A summoned tiger of a civilization is an ordinary army unit afterwards (`magic::raised`, which only the barbarians' duel-order strike reads); one captured or bought joins the army too (`units::beasts_off_animal_ai`), until it stands in a city that can spare it at peace and becomes its Tiger Cage (`units::cage_beasts`).

### Wolf (`UNIT_WOLF`)
*Animal · not trainable · HP 60, attack 20, defense 20, 2 moves, -25% city attack · native to tundra, snow and forest · 10% chance to grow into a Wolf Pack on a win · Doviello: Form Wolf Pack, Add to Wolf Pack*

**Role.** Pack Hunter: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The first animal most scouts meet: weak but fast. Two Doviello wolves on one plot can Form Wolf Pack (the pair becomes a Wolf Pack with their summed experience, `spells_a.rs::spell_form_wolf_pack`), and a Doviello wolf can Add to Wolf Pack (it dies and the pack gains the next Empower promotion, +10% attack, defense and magic defense each, up to five). FFH2's Wild Hunt, which gave the Doviello a wolf for every unit, is gone: The Cull replaced it (2026-11-11), so Doviello wolves are captured or bred by packs. A captured wolf becomes a Wolf Pen (+2 culture) in a Carnival city. A Scorpion Clan Goblin that kills a wolf becomes a Wolf Rider.

**Playing it well.** For the Doviello, merge the wolves you have into packs and empower them, rather than keep a crowd of weak units (attack 20).

**AI: Not an AI choice.** Barbarian wolves are played by `units::barbarian` (see Baby Spider). A Doviello's wolves are army units and march with the stacks (`units::beasts_off_animal_ai`; Wild Hunt's wolves made army units were tried and not kept with that spell held back, before The Cull replaced it, `civs/doviello.rs`). It merges them at the end of the turn whenever two meet (Form Wolf Pack weighs 100, `casting::ffh_value`), by chance rather than by gathering them; Add to Wolf Pack sacrifices its caster (level x 300 off its weight of 100) and is never cast. One standing in a city that can spare it at peace becomes its Wolf Pen (`units::cage_beasts`).

### Wolf Pack (`UNIT_WOLF_PACK`)
*Animal · not trainable · HP 60, attack 30, defense 30, 2 moves, -25% city attack · 10% chance to create a Wolf on a win · from Wolves' wins and Form Wolf Pack*

**Role.** Pack Hunter: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A grown wolf, a "mobile lair": its wins may create new wolves beside it. Doviello packs take Empower promotions from Add to Wolf Pack.

**Playing it well.** Kill it before it breeds; for the Doviello, an empowered pack is a fast raider that replenishes itself.

**AI: Not an AI choice.** Played by `units::barbarian` (see Baby Spider); the Doviello's packs are formed, never empowered, as described under Wolf.

## Barbarian, event and special units

### Angel (`UNIT_ANGEL`)
*Melee, tier 3 · not trainable · HP 60, attack 40 +10 holy, defense 40, 1 move, Angel race · Mercurians only, given by the rules · upgrades at levels 3-6 to the Repentant Angel, Herald, Ophanim, Angel of Death, Seraph, Valkyrie*

**What it does.** The Mercurians' only source of their strong units. The rules give Angels (`custom.rs::cf_gift_unit`, in a random Mercurian city): six when the Mercurian Gate brings the Mercurians in; one, with the dead unit's experience, when a unit of the Empyrean, the Order or the Runes of Kilmorph dies, or any living non-animal Mercurian unit; and, when a city founded by a good civilization is razed, one try per two citizens plus one (per four citizens plus one for a neutral founder; `ffh/events.rs`, `ev_city_razed`). Each gift succeeds with 100% minus 3% per living civilization plus the experience carried, between 5% and 95%. The Angel race is not alive: immune to fear, holy and poison damage, half death damage. An Angel can be sacrificed at the Pyre of the Seraphic (Sacrifice).

**Playing it well.** Keep Angels alive until level 4, then upgrade them into the unit the war needs (Repentant Angels or Heralds for raw attack and defense, Ophanim to fly over water, Seraphs against stacks, Angels of Death to raid); good units dying in your service refill the supply, so a long war of attrition works for the Mercurians.

**AI: Not an AI choice.** The rules hand them out; the AI plays them as army units (`units::role_of`: `UNITAI_ATTACK`, `military::army`) and upgrades them when gold allows (`units::upkeep`), choosing the upgrade with the highest attack rating (`view::type_attack_power`): the Repentant Angel (190) where allowed, else the Ophanim (173), Seraph (170), Herald (160), Angel of Death (126), Valkyrie (90). It never sacrifices them (Sacrifice is `allow_ai` off), and no Mercurian logic keeps Angels out of fights until they level (`civs/mercurians.rs` handles only their settler).

### Angel of Death (`UNIT_ANGEL_OF_DEATH`)
*Recon, tier 4 · upgrade only (min level 4, Guilds), national limit 4 · HP 30, attack 96 +30 holy, defense 36, 2 moves, 1 first strike, immune to first strikes · Invisible, Marksman, Vile Touch · Mercurians*

**Role.** Executioner: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** An invisible raider: other teams cannot see it, it has Marksman (+10 accuracy, +20 crit in a battle; FFH2's attack on a stack's weakest unit does not act in formation battles), withers what it fights (Vile Touch: Withered, -10% attack and defense, half experience, slower healing), and every win against a unit in a city costs that city a citizen (`spells_a.rs::post_combat_reduce_population`). It can move in rival territory without open borders.

**Playing it well.** Use it to pick off workers, lone defenders and wounded units deep in enemy land, and to shrink cities before a siege: each win over a defender costs the city a citizen. It is fragile on defense (36, 30 HP), so end turns out of reach or inside stacks.

**AI: Incidental.** It comes only as an Angel's upgrade (`units::upkeep`), chosen by attack rating (126) only when the Repentant Angel, Ophanim, Seraph and Herald are not available. It keeps the Angel's `UNITAI_ATTACK` and fights as an army unit (`military::army`); its invisibility, targeting and population loss are not part of any decision, and its power for the AI counts only its attack rating and first strike.

### Archer (`UNIT_ARCHER_SCORPION_CLAN`)
*Archery, tier 2 · not trainable · HP 40, attack 30 +10 poison, defense 30, 1 move, 1 first strike, +25% city and hills defense, defensive strike · Orcish · the Scorpion Clan's archer (barbarian)*

**What it does.** The Scorpion Clan (the goblins of the Goblin Forts) version of the Archer, with a point of poison and the Orcish race (+10% attack in jungle, -10% work rate, 25% fire resistance). At the start of the game every Goblin Fort gets one (`ffh/events.rs`, unless No Barbarians); a barbarian Scorpion Goblin can become one (Upgrade Archer, barbarians only, needs Archery); and a player not at war with the barbarians can hire one at a Goblin Fort for 60 gold (Hire Archer).

**Playing it well.** A Goblin Fort's archer is a sturdy defender for early units to break; bring two or three attackers. At peace with the barbarians, hiring Scorpion Clan units at a fort is a quick source of troops for gold.

**AI: Not an AI choice.** A barbarian unit. With its default `UNITAI_CITY_DEFENSE` it is a garrison (`units::garrison_unit`): it walks to the barbarian city that most needs a defender, or the nearest one, and holds the fort only when the barbarians have no city. The Hire spells are `allow_ai` off, so no AI civilization hires one.

### Ars Moriendi (`UNIT_ARS`)
*Mounted, tier 4 · not trainable, world unit · HP 50, attack 143 +110 death +50 unholy, defense 104, 3 moves · Demon, Fear, Flying, Magic Immune, Vile Touch, Staff of Souls · Call of the Grave · the fourth Horseman (barbarian, Armageddon counter 70)*

**Role.** Soul Reaper: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** When the Armageddon counter reaches 70, Ars Moriendi appears for the barbarians on an empty land plot of a large area, preferably barbarian land (`random_events_a.rs::do_armageddon_ars`, `custom.rs::cf_add_unit`). Every win over a living unit raises a Wraith beside it, cities it takes are razed and each tile it enters loses its feature and, on the land of a civilization at war with the barbarians, its improvement unless permanent (all `auto_raze`), it ignores spells cast on the map (Magic Immune), causes Fear, flies over water, and carries the Staff of Souls, which it drops when killed. Call of the Grave deals 40% death damage to every enemy unit within 2 plots, heals damaged undead and turns graveyards into three Wraiths each.

**Playing it well.** Death damage is wasted on undead and demons, so meet it with Undead, Demon or death-resistant units, in a city or on a hill; kill it with several strong attackers in one turn, since every win it gets adds a Wraith. Advance onto its plot to take the Staff of Souls.

**AI: Not an AI choice.** A barbarian unit played by `units::barbarian` (attack an adjacent target at 50% odds or better, cities included; else hunt a visible unit it outpowers within 4 turns; else wander). It casts Call of the Grave at the end of its turn for the enemies in its reach, the undead it heals, and the Wraiths of Graveyards (`magic::call_of_the_grave_value`). Civilizations fight it as any enemy; nothing in the AI prepares for the Horsemen.

### Auric Ulvin (`UNIT_AURIC`)
*Melee, tier 2 · not trainable, world unit · HP 60, attack 40, defense 40, 1 move*

**What it does.** The Illian leader in person, a plain world unit (attack 40, defense 40). No rule, event or spell of the base game creates it (it belongs to the scenarios, which this port does not cover); the Illians' Ascension creates Auric Ascended, a different unit.

**Playing it well.** Not met in a normal game.

**AI: Not an AI choice.** It never appears. Were one given to an AI, its default `UNITAI_CITY_DEFENSE` would make it a garrison (`units::garrison_unit`).

### Avatar of Wrath (`UNIT_WRATH`)
*Melee, tier 4 · not trainable, world unit · HP 60, attack 330, defense 330, 2 moves · Demon, Water Walking · +3 to the Armageddon counter · Ira Unleashed · barbarian, Armageddon counter 90*

**Role.** Wrath Unbound: berserker's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The last and strongest of the Armageddon creatures: at counter 90 it appears for the barbarians (`random_events_a.rs::do_armageddon_wrath`), and each living land unit of every player that is not a world unit becomes Enraged with the define's chance. While it lives the counter is 3 higher. Ira Unleashed (`spells_a.rs::spell_ira_unleashed`) fills its owner's Ira up to four, beside it.

**Playing it well.** It cannot be beaten in a fair fight; weaken it with spells and collateral first, then throw many units at it in one turn, and note that its Ira lose 30 attack and defense with each living unit they kill (see Ira). Walls and many defenders delay it.

**AI: Not an AI choice.** Played by `units::barbarian` (see Ars Moriendi). The barbarians cast Ira Unleashed whenever they have fewer than four Ira (FfH's `ai_weight` 300, `casting::ffh_value`).

### Azer (`UNIT_AZER`)
*Melee, tier 3 · not trainable · HP 60, attack 30 +30 fire, defense 30, 1 move · Elemental, Flying, Immune to Fire · explodes when killed*

**What it does.** A fire spirit. Killed in battle, it explodes as a Pyre Zombie does: 4 fire damage to every enemy in the front row of that battle. Barbarian Azers come from lair exploration (as the monster or a henchman).

**Playing it well.** Fire-immune units ignore half its attack (its 30 fire) and the explosion.

**AI: Not an AI choice.** A barbarian unit played by `units::barbarian` (see Ars Moriendi). Battle forecasts count the explosion.

### Blooded Werewolf (`UNIT_WEREWOLF`)
*Beast, tier 3 · not trainable · HP 60, attack 80, defense 80, 2 moves · Werewolf · on a win: 30% to create a Ravenous Werewolf, 5% to become a Greater Werewolf*

**Role.** Cursebearer: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A werewolf that spreads its curse: when it beats a living unit, it has a 30% chance to create a Ravenous Werewolf of its owner's (`UnitCreateFromCombat`), and 5% to become a Greater Werewolf. Lair exploration can call a barbarian one.

**Playing it well.** Kill werewolves quickly and with strong units: each victory over your living units can add a Ravenous Werewolf to the pack. Undead and other non-living units do not feed it.

**AI: Not an AI choice.** A barbarian unit played by `units::barbarian` (see Ars Moriendi).

### Buboes (`UNIT_BUBOES`)
*Mounted, tier 4 · not trainable, world unit · HP 50, attack 275 +20 unholy, defense 200, 3 moves · Blitz, Demon, Fear, Flying, Magic Immune, War · Rage · the second Horseman (barbarian, Armageddon counter 50)*

**Role.** Warbringer: berserker's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Horseman of war: appears for the barbarians at counter 50 (`random_events_a.rs::do_armageddon_buboes`), attacks twice a turn (Blitz), flies, causes Fear, ignores spells cast on the map, razes the cities it takes and strips the tiles it enters (`auto_raze`, see Ars Moriendi), and carries War (+30 unholy, +1 to the counter for each living unit it kills), which it drops when killed. Rage puts Burning Blood (+20% attack, defense and magic defense, +1 move, Blitz, but a 20% chance to betray) on the living units within one plot that fail to resist; the spell does not spare its own side.

**Playing it well.** Its attack of 275 +20 unholy beats nearly everything at that stage; defend in cities with walls and many units, and attack it only with a large stack in one turn. Leaving it alive costs a city a turn.

**AI: Not an AI choice.** Played by `units::barbarian` (see Ars Moriendi); the barbarians cast Rage by FfH's terms, which value its promotion as if on Buboes himself (`casting::ffh_value`).

### Chaos Marauder (`UNIT_CHAOS_MARAUDER`)
*Melee, tier 2 · not trainable · HP 60, attack 40, defense 40, 1 move · Demon · 60 charge at a Sheaim Planar Gate, no other building*

**Role.** Ravager: more damage the more HP it has lost (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A demon soldier the size of an Axeman, with the Demon race (resistant to death, fire, poison and unholy, vulnerable to holy). The one creature every Planar Gate can call, and what a gate calls until its owner chooses (docs/entities/buildings.md, "Planar Gate"). Lair exploration can call one as a henchman.

**Playing it well.** The cheap soldier of the gate: at the start of a gate, and after losses. Each one takes a place under the limit that a stronger creature could have.

**AI: Incidental.** A Sheaim AI's gates call it when it is worth the most of the creatures its city unlocks (`code_effects.rs`, `gate_creature`). Barbarian marauders are played by `units::barbarian`.

### Chariot (`UNIT_CHARIOT_SCORPION_CLAN`)
*Mounted, tier 2 · not trainable · HP 50, attack 55 +10 poison, defense 24, 3 moves, 25% withdrawal · Orcish · the Scorpion Clan's chariot (barbarian)*

**What it does.** The Scorpion Clan Chariot. A barbarian Scorpion Wolf Rider becomes one with Upgrade Chariot (barbarians only, needs Trade); a player at peace with the barbarians can hire one at a Goblin Fort for 120 gold.

**Playing it well.** A raider that hits hard and withdraws: keep strong defenders with your workers and settlers near goblin country.

**AI: Not an AI choice.** A barbarian unit played by `units::barbarian` (see Ars Moriendi); the barbarians cast Upgrade Chariot as soon as they can (`casting::ffh_value`: FfH's weight 300 plus the gain in attack power and half the defense power, `casting::unit_value`). Hire Chariot is `allow_ai` off.

### Disciple of Acheron (`UNIT_DISCIPLE_OF_ACHERON`)
*Arcane, tier 3 · not trainable · HP 35, attack 30 +10 fire, defense 15, 1 move · Channeling I-II, Fire I-II, Loyalty · Fireball · barbarian, from the Dragon's Hoard*

**What it does.** A barbarian fire adept: each turn a barbarian city holding the Dragon's Hoard (Acheron's city) has the lair spawn rate's chance to produce one (a Son of the Inferno once the barbarians know Sorcery; `ffh/events.rs`, `ev_city_do_turn`). In its battles it casts Fireball (Fire II, a battle spell); it also knows Blaze, which ffh-ai never casts (`allow_ai` off). Loyalty makes it immune to capture.

**Playing it well.** Take Acheron's city early to stop the stream; until then keep stacks out of Fireball range of the city or cover them with fire-resistant units.

**AI: Not an AI choice.** A barbarian caster (`units::role_of`: `UNITAI_MAGE`). Without `magic.rs` (off for the barbarians), `units::caster` takes it beside a barbarian unit that stands next to the civilization city nearest the barbarian cities (`military::war_target`), else to the most threatened barbarian city; it summons its Fireball at the end of the turn when an enemy is within the Fireball's reach (`casting::summon_value`), and the Fireball attacks only next to it, at 5% odds or better (`casting::summons_attack`).

### Frostling (`UNIT_FROSTLING`)
*Recon, tier 1 · not trainable · HP 60, attack 20, defense 20, 1 move · Frostling race · barbarian, from Samhain and lairs*

**What it does.** A small creature of the north. The Frostling race fights 25% better on snow (10% on tundra) and 25% worse in desert, adds 10 cold attack and defense, is immune to cold and takes 50% more fire damage. Frostlings come for the barbarians from the Illian ritual Samhain (two per wave, with an Archer and a Wolf Rider, as many waves as civilizations alive plus the handicap minus 5, and Mokka; `ffh/events.rs`) and from exploring a lair (`lairs.rs`, a neutral result).

**Playing it well.** Weak alone; Samhain's horde is the danger: it appears on empty land of large areas, wherever the draw puts it (`custom.rs::cf_add_unit`), so the Illians perform the ritual (which also gives their cities 20 turns of extra happiness) when their own cities can hold and their rivals' cannot.

**AI: Not an AI choice.** A barbarian unit. `cf_add_unit` creates the Samhain units as `UNITAI_ATTACK`, played by `units::barbarian` (see Ars Moriendi). The Illian AI performs Samhain at peace once it has three cities (`civs/illians.rs`, `ritual`).

### Frostling Archer (`UNIT_FROSTLING_ARCHER`)
*Archery, tier 2 · not trainable · HP 40, attack 20, defense 24, 1 move, 1 first strike, +25% city defense · Frostling race · barbarian, from Samhain*

**What it does.** A Frostling archer, one per Samhain wave; lair exploration on snow can call one.

**Playing it well.** As the Frostling.

**AI: Not an AI choice.** As the Frostling: Samhain's units are `UNITAI_ATTACK` and played by `units::barbarian`.

### Frostling Wolf Rider (`UNIT_FROSTLING_WOLF_RIDER`)
*Mounted, tier 2 · not trainable · HP 50, attack 33, defense 24, 2 moves, 10% withdrawal, +40% against archers · Frostling race · barbarian, from Samhain*

**What it does.** A Frostling raider, one per Samhain wave; lair exploration on snow can call one.

**Playing it well.** As the Frostling; it threatens workers and lone archers.

**AI: Not an AI choice.** As the Frostling.

### Goblin (`UNIT_GOBLIN_SCORPION_CLAN`)
*Recon, tier 1 · not trainable · HP 60, attack 20 +10 poison, defense 20, 1 move, +50% against animals · Orcish · spawned by Goblin Forts*

**What it does.** The Scorpion Clan's scout, spawned by Goblin Forts (a lair, at the handicap's spawn rate while the area holds few barbarians, `plot/terrain.rs`). A goblin that kills a Wolf or Wolf Pack becomes a Wolf Rider (the barbarians' ordinary one, `spells_a.rs::post_combat_wolf_rider`). Barbarian goblins can become Scorpion Clan Archers (Archery) or Wolf Riders (Horseback Riding) with their Upgrade spells. A player at peace with the barbarians can hire one at a fort for 30 gold. This game's (2026-11-29): +75% damage to adepts and disciples, which it goes for first wherever they stand in its reach (`damage_vs`, `target_preference`).

**Playing it well.** Clear Goblin Forts near your land early, before the barbarians learn Archery and Horseback Riding and the goblins grow into archers and wolf riders.

**AI: Not an AI choice.** Lair spawns are `UNITAI_ATTACK`, so `units::barbarian` plays them (see Ars Moriendi). The barbarians cast the Upgrade spells as soon as they can (weight 300 plus the gain in attack power and half the defense power, `casting::ffh_value`), the Wolf Rider first when both are open (it gains more: 750 against the Archer's 600). Hire Goblin is `allow_ai` off. Field armies clear Goblin Forts near our cities (`military::find_targets`); an AI unit entering one destroys it (docs/AI_ONLY_RULES.md, A4).

### Greater Werewolf (`UNIT_GREATER_WEREWOLF`)
*Beast, tier 3 · not trainable · HP 60, attack 110, defense 110, 3 moves · Werewolf · on a win: 45% to create a Ravenous Werewolf · from Blooded Werewolves*

**Role.** Cursebearer: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The last stage of the werewolf curse: a Blooded Werewolf that wins has a 5% chance to become one. It spreads Ravenous Werewolves faster than the Blooded one.

**Playing it well.** As the Blooded Werewolf, with more urgency: attack and defense 110 and 3 moves at mid-game.

**AI: Not an AI choice.** Played by `units::barbarian` when barbarian (see Ars Moriendi); a civilization's werewolves descend from Baron Duin Halfmorn (a hero any civilization can train with Feral Bond, whose wins create a Ravenous Werewolf 75% of the time) and fight as army units (`UNITAI_ATTACK`, `military::army`).

### Guardian Vines (`UNIT_GUARDIAN_VINES`)
*Immobile, tier 3 · not trainable · HP 60, attack 90, defense 90, 0 moves*

**What it does.** A rooted guardian (attack 90, defense 90) that cannot move. No rule, event or spell of the base game creates it (a scenario unit).

**Playing it well.** Not met in a normal game.

**AI: Not an AI choice.** It never appears. Were one given to an AI, it would be an army unit that cannot move (`units::role_of`: `UNITAI_ATTACK` and an attack rating).

### Gurid (`UNIT_GURID`)
*Beast, tier 4 · not trainable, world unit · HP 90, attack 220, defense 220, 1 move · Sentry · great beast (barbarian)*

**What it does.** Never appears: its event was a random event, and those are gone (docs/PORTING.md, "No random events"); `random_events_a.rs::do_great_beast_gurid`, the only code that creates it, is unreached.

**Playing it well.** Nothing to plan for: it does not appear.

**AI: Not an AI choice.** Moot: it never appears.

### Herald (`UNIT_HERALD`)
*Recon, tier 4 · upgrade only (min level 4, Animal Mastery), national limit 4 · HP 90, attack 160, defense 160, 2 moves, -20% city attack, +50% against animals · moves through impassable terrain, carries one bird · Herald's Call · Mercurians*

**What it does.** The strongest Angel upgrade on paper. Herald's Call (`spells_a.rs::spell_heralds_call`) gives every living unit of its owner on its plot Valor, Blessed, Courage and Loyalty, and limits them to one more turn of life; for the Mercurians, the living units that die this way can come back as Angels.

**Playing it well.** Before the decisive assault, call it over a stack of expendable living units (or units the Mercurians will get back as Angels): one turn of greatly strengthened attackers. Otherwise it is a big, fast fighter that crosses mountains.

**AI: Incidental.** It comes only as an Angel's upgrade, which the AI picks only when the Repentant Angel, Ophanim and Seraph are not available: by attack rating (160) it comes fourth (`units::upkeep`). It keeps the Angel's `UNITAI_ATTACK` and fights as an army unit; Herald's Call is `allow_ai` off.

### Ira (`UNIT_IRA`)
*Melee, tier 4 · not trainable, national limit 4 · HP 60, attack 80 +40 unholy, defense 80, 2 moves · Cannibalize, Demon, Water Walking · -30 attack and defense per living unit killed · made by the Avatar of Wrath*

**Role.** Fury: berserker's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Avatar of Wrath's spawn (Ira Unleashed keeps its owner at four). Every win against a living unit lowers its attack and defense by 30 while its attack rating is under 320, which it always is (`spells_a.rs::post_combat_ira`; FfH's -3 strength under 32, docs/PORTING.md); Cannibalize heals it 10% on each win, and it walks on water.

**Playing it well.** Each living unit an Ira kills weakens it, so a fresh Ira is the dangerous one; non-living defenders (undead, golems, angels) leave it at full attack.

**AI: Not an AI choice.** Barbarian units played by `units::barbarian` (see Ars Moriendi). The kills they feed on are whatever that routine attacks.

### Leviathan (`UNIT_LEVIATHAN`)
*Sea beast, tier 4 · not trainable, world unit · 22/22, 4 moves · from Call the Leviathan*

**What it does.** The great beast of the sea: Call the Leviathan (`ffh/cards/world_spells_2.rs`) brings it to a coastal city of the caster's owner, or a Kraken while a Leviathan lives. Its barbarian spawn (`random_events_a.rs::do_great_beast_leviathan`) was a random event, and those are gone (docs/PORTING.md, "No random events"). It outfights any ship of its time.

**Playing it well.** Call it when a sea war starts and let it clear the enemy's ships; against an enemy's, keep transports away from it and route around it.

**AI: Not an AI choice.** A sea beast is Naval for `units::role_of`: a civilization's Leviathan plays as its other warships (`warships::play`), and an enemy's warships attack it only at the odds they need, alone or together, which few ships of its time reach.

### Lich (`UNIT_LICH`)
*Arcane, tier 4 · not trainable, national limit 4 · HP 35, attack 50 +20 death, defense 25, 1 move · Undead · made by Lichdom*

**What it does.** A caster that has become undead. Lichdom (a Death III spell; not for Flesh Golems, puppets or world units, at most four Liches) turns its caster into a Lich, keeping its promotions and experience and adding Undead (immune to death and poison, resistant to unholy, vulnerable to holy). Mokka's Cauldron turns a tier-4 adept who dies in its owner's city into a demon Lich; lair exploration can call a barbarian one.

**Playing it well.** Make your Death III archmage a Lich once it is valuable enough to protect: the extra attack and death damage make it a combat caster, and undead immunity shrugs off Death and poison spells.

**AI: Valued.** The AI casts Lichdom when `magic::turn_value` finds it worth casting (the Undead promotion on the caster, and the Lich's attack power and half its defense power over the caster's type through `casting::ffh_misc_value`: +300 for an Archmage). The Lich keeps the caster's `UNITAI_MAGE` and goes on as a caster (`magic::caster_target`). Death III casters are rare: Death must be one of the caster's two spheres, and few of the AI's casters reach level 6 and Channeling III.

### Lightning Elemental (`UNIT_LIGHTNING_ELEMENTAL`)
*Elemental, tier 2 · not trainable · HP 60, attack 0 +30 lightning, defense 0, 2 moves · Blitz, Elemental, Immune to Lightning · born from Air Elementals' wins*

**What it does.** Every time an Air Elemental kills a living unit, a Lightning Elemental appears beside it (100%), with the Air Elemental's remaining duration. In a formation battle it enters the battle and fights on (docs/ENGAGEMENTS.md, "A unit created on a kill"); one created by a summoned Air Elemental (a bound summon) leaves with it after the battle, so only an Air Elemental of the map (the Tower of the Elements' permanent one) leaves Lightning Elementals on the map. It fights with its 30 lightning attack only, attacks twice a turn (Blitz), cannot fortify, and heals half its damage when it wins (`spells_a.rs::post_combat_heal50`).

**Playing it well.** A free extra attacker after each living unit an Air Elemental kills, good for two battles a turn: throw them at damaged defenders or weak units the same turn, before they expire.

**AI: Not an AI choice.** The rules create it, in a battle with no AI decision. On the map, since stat sheets, `UnitInfo::fights` counts typed attack (rating 30), so `units::role_of` makes it an army unit (`military::army`) where it used to be Other and hold; it is not a suicide summon, so `casting::summons_attack` leaves it alone, and its Blitz and short life are not part of any decision.

### Manes (`UNIT_MANES`)
*Tier 1 · not trainable · HP 60, attack 20 +10 unholy, defense 20, 1 move · Demon · Add to City (+1 population) · upgrades to Warrior, Scout, Imp · Infernal only, given by the rules*

**What it does.** The Infernals' population and cannon fodder. The rules give Manes to the Infernals: three when Hyborem's Infernals appear; two, with no experience, when a unit of the Ashen Veil, Council of Esus or Octopus Overlords, or a Death I or Entropy I caster dies; and when an evil founder's city (not the Infernals' own) is razed (one try per citizen) or a neutral one (two per four citizens plus two). Each gift succeeds at the Angels' chance (100% - 3% per civilization alive), and for an AI Infernal a gifted Manes immediately joins its city as a citizen with a chance of 100% minus 5% per citizen (`custom.rs::cf_gift_unit`; docs/AI_ONLY_RULES.md, A3 k). Add to City sacrifices a Manes in its own city for +1 population, the Infernals' only growth, since their cities produce no food.

**Playing it well.** Add Manes to the cities that can use the citizens (high-yield tiles, specialists), keep a few as a cheap upgrade path to Imps once there is gold, and wage wars on religious civilizations: their dead feed the Infernals.

**AI: Directed.** `civs/infernal.rs` walks a lone Manes to the nearest of our cities that is not a full outpost (on from one, once its garrison can spare it) and casts Add to City with every Manes there that the city's garrison does not need (`units::garrison_quota`, which rises with danger); FfH's own value of the spell was negative, so Manes used to stay weak army units (attack 20 +10 unholy) all game (docs/AI.md, "Infernals"). Manes left over are army units and are upgraded by `units::upkeep` when gold allows.

### Manticore (`UNIT_MANTICORE`)
*Beast, tier 4 · not trainable · HP 60, attack 120 +10 poison, defense 80, 3 moves, +25% against mounted · Cannibalize, Flying · 240 charge at a Sheaim Planar Gate in a city with a Grove*

**Role.** Man-Eater: hits the badly wounded harder, and attacks again after its first kill (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A fast, flying beast attacker. The Planar Gate (see Chaos Marauder) calls it in a city with a Grove; lair exploration in Ruins can call a barbarian one.

**Playing it well.** One of the best Planar Gate creatures: a flier with attack 120 +10 poison for raids and finishing damaged stacks; weaker on defense (80).

**AI: Incidental.** A Sheaim AI's gates call it when it is worth the most of the creatures its city unlocks (`code_effects.rs`, `gate_creature`). A barbarian Manticore is played by `units::barbarian`.

### Margalard (`UNIT_MARGALARD`)
*Beast, tier 4 · not trainable, world unit · HP 90, attack 220, defense 220, 1 move · Sentry · great beast (barbarian)*

**What it does.** Never appears, as the Gurid: its event (`random_events_a.rs::do_great_beast_margalard`) was a random event.

**Playing it well.** As the Gurid.

**AI: Not an AI choice.** Moot: it never appears.

### Mary Morbus (`UNIT_MARY`)
*Melee, tier 3 · not trainable, world unit · HP 60, attack 60 +20 poison, defense 60, 2 moves, 50% withdrawal · Plague Carrier · Contagion · from nothing in a normal game*

**What it does.** Never appears: the Mary event that gave her was a random event, and those are gone (docs/PORTING.md, "No random events"). The units she fights may catch Plagued (-60% attack, defense and magic defense, slower healing), and Contagion is her battle spell (see spells.md).

**Playing it well.** Nothing to plan for: she does not appear.

**AI: Not an AI choice.** Moot: she never appears.

### Mercenary (`UNIT_MERCENARY`)
*Melee, tier 3 · not trainable · HP 60, attack 50, defense 50, 1 move, 10% withdrawal · death causes no war weariness · Recruit Mercenary (Guild of the Nine) and Hire Units (Magnadine)*

**What it does.** A hired soldier. The owner of the Guild of the Nine can Recruit Mercenary in any of its cities for 180 gold (`spells_b.rs::spell_recruit_mercenary`; the Hippus get the Mounted Mercenary); Magnadine's Hire Units also sells one (80 gold), and the Condottieri's Free Companies start with six. The random events that sold them (the Mercenary event, the Guild of the Nine's offers, the City Feud) are gone (docs/PORTING.md, "No random events"). Its deaths cause no war weariness.

**Playing it well.** Gold into soldiers on the spot, where a city is threatened or a war needs bodies; mercenaries are the units to spend in costly attacks, since losing them does not tire your people.

**AI: Incidental.** Recruited for a city that the enemies in sight outweigh, with gold past the reserve (`magic::mercenary_value`); the rules' AI gate also wants an enemy within one plot (docs/AI_ONLY_RULES.md, A2). Recruited mercenaries are army units (`military::army`).

### Minotaur (`UNIT_MINOTAUR`)
*Melee, tier 4 · not trainable · HP 60, attack 80, defense 110, 1 move, +25% city defense · 240 charge at a Sheaim Planar Gate in a city with an Obsidian Gate*

**Role.** Gorer: drives the first enemy it hits to the back of its lane (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A strong defender called by the Planar Gate (see Chaos Marauder) in a city with an Obsidian Gate.

**Playing it well.** A free city garrison of defense 110 for the Sheaim.

**AI: Incidental.** A Sheaim AI's gates call it when it is worth the most of the creatures its city unlocks (`code_effects.rs`, `gate_creature`).

### Mobius Witch (`UNIT_MOBIUS_WITCH`)
*Arcane, tier 3 · not trainable · HP 35, attack 40, defense 20, 1 move · Channeling I-II, arrives at level 4 · 120 charge at a Sheaim Planar Gate in a city with a Mage Guild · upgrades to the Eater of Dreams (Sheaim)*

**What it does.** The Planar Gate's caster (see Chaos Marauder), called in a city with a Mage Guild: it arrives at level 4 with 14 experience and no sphere, so its owner picks both of its spheres at once from the mana at hand, and Channeling II starts them at the second rank. It upgrades to the Eater of Dreams, the Sheaim's Archmage (for another owner, that civilization's own unit of the class).

**Playing it well.** The Sheaim palace gives Death, Chaos and Fire. One Witch in each squad; upgrade them.

**AI: Incidental.** A Sheaim AI's gates call it when it is worth the most of the creatures its city unlocks (`code_effects.rs`, `gate_creature`). It is then a caster (`UNITAI_WARWIZARD`, `casters.rs`).

### Mokka (`UNIT_MOKKA`)
*Arcane, tier 3 · not trainable, world unit · HP 35, attack 60 +10 cold, defense 30, 1 move · Channeling I-II, Frostling · barbarian, from Samhain*

**What it does.** The leader of Samhain's frostling horde, created once for the barbarians by the Illian ritual (`ffh/events.rs`). It has Channeling but no sphere, so it knows no spell (its only listed spell, Summon Sand Lion, is Malakim-only); with magic 66 its battle spell rows cast the magic bolt.

**Playing it well.** Kill it with the horde; it is a frail caster (HP 35, defense 30) with an attack of 60 +10 cold and the magic bolt, nothing more.

**AI: Not an AI choice.** A barbarian army unit (`UNITAI_ATTACK`, `units::barbarian`). Only the Illian AI performs Samhain (see Frostling).

### Mounted Mercenary (`UNIT_MERCENARY_MOUNTED`)
*Mounted, tier 3 · not trainable · HP 50, attack 55, defense 40, 3 moves, 20% withdrawal · death causes no war weariness · the Hippus's Mercenary*

**What it does.** The Hippus version of the Mercenary: attack 55, defense 40 and HP 50 (the Mercenary's are 50, 50 and 60), three moves and 20% withdrawal. Hippus get it from Recruit Mercenary and Magnadine's Hire Units.

**Playing it well.** As the Mercenary, as a fast reserve for the Hippus.

**AI: Incidental.** As the Mercenary: recruited for a threatened city.

### Muirin (`UNIT_MUIRIN`)
*Melee, tier 2 · not trainable, world unit · HP 60, attack 30 +10 unholy, defense 30, 1 move · Undead, Water Walking, Vulnerable to Fire*

**What it does.** An undead water-walker that cannot enter ocean. No rule, event or spell of the base game creates it (a scenario unit).

**Playing it well.** Not met in a normal game.

**AI: Not an AI choice.** It never appears; an AI's would be an army unit (`UNITAI_ATTACK`).

### Ophanim (`UNIT_OPHANIM`)
*Mounted, tier 4 · upgrade only (min level 4, Iron Working, Horseback Riding, Horse or Nightmare), national limit 4 · HP 75, attack 143 +30 holy, defense 88, 2 moves, 25% withdrawal, +50% against archers · Angel, Flying · Mercurians*

**What it does.** A flying angelic chariot: it crosses water and impassable terrain, withdraws from a quarter of its losing fights, and is strong against archers.

**Playing it well.** The Mercurians' strike unit over sea and mountains: hit archer-defended cities and isolated units, then fall back; its defense of 88, well below its attack, needs a stack around it.

**AI: Incidental.** An Angel's upgrade (`units::upkeep`), taken when the Repentant Angel is not available (attack rating 173, the second). It keeps the Angel's `UNITAI_ATTACK` and fights as an army unit; flying is used only through ordinary pathing, and no plan sends it over water.

### Palace Guard (`UNIT_PALACE_GUARD`)
*City guard, rank 3 · never trained · HP 60, attack 35, defense 35, no moves · the guard type of a city with a Palace (and no Walls) · this game's, not FFH2's*

**What it does.** One of a city's guards (docs/SIEGES.md, "Guards"): every city has a guard squad of up to its owner's squad size (3 at start, 4 at Warfare, 5 at Military Strategy), real units of the type of the highest rank its Palace or wall building gives, that stand on its plot, never move and defend it. Added 2026-12-01 (the owner's decision): the capital's guards, with the melee rows and magic defence 28; every `BUILDINGCLASS_PALACE` building gives it. A guard is `DOMAIN_IMMOBILE`, only defends, cannot fortify, gains no experience, has no upkeep, and is never captured, converted, upgraded or counted for power or score. A city short of its squad musters one every two turns (`GUARD_MUSTER_PERCENT` 50, plus its buildings' `guard_muster_change`) at 25% of its HP, none while it is besieged or in occupation; a conquered city gets its full squad at 10% HP, a city that flips by culture its full squad whole.

**Playing it well.** The capital starts better guarded than any other city; Walls still raise it to Wall Guards, which shoot from the back.

**AI: Not an AI choice.** The rules make, muster and change the guards; the AI gives them no orders. Its forecasts count them: the rules' battle forecast it reads fights them as the city's defenders, and `oracle.rs` sets them as they will stand at a stack's arrival (`oracle::guards_by`: the type change and muster by then); and the `FortifyBuilding` demand (`fortify.rs`, `ext::defence_demand`) builds the guard-upgrading building (the Palisade, the Walls) when the forecast of the hostile stacks in sight loses less with it.

### Palisade Guard (`UNIT_PALISADE_GUARD`)
*City guard, rank 2 · never trained · HP 60, attack 30, defense 30, no moves · the guard type of a city with a Palisade (and no Palace or Walls) · this game's, not FFH2's*

**What it does.** One of a city's guards (docs/SIEGES.md, "Guards"): every city has a guard squad of up to its owner's squad size (3 at start, 4 at Warfare, 5 at Military Strategy), real units of the type of the highest rank its Palace or wall building gives, that stand on its plot, never move and defend it. It has the Warrior's sheet (magic defence 22) and the melee rows; a city's guards become Palisade Guards when its Palisade is built (each keeping its damage percent; while the city is besieged, at the first turn it is not). A guard is `DOMAIN_IMMOBILE`, only defends, cannot fortify, gains no experience, has no upkeep, and is never captured, converted, upgraded or counted for power or score. A city short of its squad musters one every two turns (`GUARD_MUSTER_PERCENT` 50, plus its buildings' `guard_muster_change`) at 25% of its HP, none while it is besieged or in occupation; a conquered city gets its full squad at 10% HP, a city that flips by culture its full squad whole.

**Playing it well.** The cheap upgrade of a frontier city's guards: a squad with a Warrior's attack and defense (30) that the city keeps for free.

**AI: Not an AI choice.** The rules make, muster and change the guards; the AI gives them no orders. Its forecasts count them: the rules' battle forecast it reads fights them as the city's defenders, and `oracle.rs` sets them as they will stand at a stack's arrival (`oracle::guards_by`: the type change and muster by then); and the `FortifyBuilding` demand (`fortify.rs`, `ext::defence_demand`) builds the guard-upgrading building (the Palisade, the Walls) when the forecast of the hostile stacks in sight loses less with it.

### Priest of Winter (`UNIT_PRIEST_OF_WINTER`)
*Disciple, tier 3 · 120 hammers · HP 35, attack 50 +20 cold, defense 25, 1 move · Channeling I-II, Divine, Ice I, Medic I-II, Winterborn, immune to cold · Call Blizzard, Slow, Cure Disease · Illians, once The White Hand is done · national unit, 3 at most*

**What it does.** The Illians' winter priests: The White Hand (Philosophy, 250 hammers) creates three, Dumannios, Riuros and Anagantios (`ffh/events.rs`), and since 2026-12-28 lets its owner train more in any Illian city, three at a time with those (docs/PORTING.md). They heal the units with them (Medic) and hold Ice I's Chill, a battle hex: with magic 0 they have no spell rows, so each casts it once as its innate hex as the battle opens (docs/ENGAGEMENTS.md, "Battle spells": since 2026-12-10 a unit with no spell rows casts its innate spell once as the battle opens, its damage at 15% of its attack as magic) (Slow is Wonder only since 2026-12-08); they cast Cure Disease (Medic II) and Call Blizzard (moves an adjacent blizzard onto their plot, turning grassland, plains and desert there into tundra). Their career is a disciple's, so they never reach Ice II and its elementals. At level 4 they upgrade to the High Priest of Winter. Their Divine promotion opens a religion's priest spells only for a unit of that religion, and the ritual creates them with none.

**Playing it well.** Escorts for the Illian army: medics that keep stacks healthy and blizzards to make the land Illian. Get Philosophy early enough for them to matter. Upgrade one to High Priest of Winter at level 4 and train another in its place: three Priests and four High Priests in all.

**AI: Partial.** `civs/illians.rs` builds The White Hand in one of the two most productive cities (a Tolerant leader's in a captured Illian city) as soon as it can (not when broke or in danger of falling), but Philosophy comes late: in traced games the priests arrived at turns 325-372 and spent the game summoning Ice Elementals (before careers, 2026-12-20: they no longer reach Ice II; docs/AI_LOG.md, "Ritual projects"). Lost or upgraded ones are replaced in the same two cities, when not threatened or broke, within 15 turns (`winter_priest`). They keep their default `UNITAI_RESERVE`, so they move as army units (`military::army`), not as casters, and cast what `magic.rs` and FfH's terms pick.

### Ravenous Werewolf (`UNIT_RAVENOUS_WEREWOLF`)
*Beast, tier 2 · not trainable · HP 60, attack 50, defense 50, 1 move, -25% city attack · Enraged, Werewolf · becomes a Blooded Werewolf on its first win (100%), 15% to create another*

**Role.** Cursebearer: reaper's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A newly cursed werewolf, created by the wins of Blooded and Greater Werewolves, Baron Duin Halfmorn and other Ravenous Werewolves. It starts Enraged (+1 move, +20% attack, -20% defense, it acts on its own until it fights) and becomes a Blooded Werewolf after its first win.

**Playing it well.** Kill it before its first victory; once blooded it is a beast with attack and defense 80 that breeds more.

**AI: Not an AI choice.** Barbarian ones are played by `units::barbarian`; a civilization's (from Duin) are army units (`UNITAI_ATTACK`).

### Revelers (`UNIT_REVELERS`)
*Recon, tier 3 · not trainable · HP 60, attack 60 +10 poison, defense 60, 2 moves, 35% withdrawal · sees invisible land units · 120 charge at a Sheaim Planar Gate in a city with a Gambling House*

**Role.** Enticer: its first hit on an enemy behind the front pulls it forward and costs it an action (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A Planar Gate creature (see Chaos Marauder) called in a city with a Gambling House: a fast scout that sees invisible units around it.

**Playing it well.** Use it to find invisible enemies (Mistforms, Hidden units) near your cities and armies.

**AI: Incidental.** A Sheaim AI's gates call it when it is worth the most of the creatures its city unlocks (`code_effects.rs`, `gate_creature`).

### Sailor's Dirge (`UNIT_SAILORS_DIRGE`)
*Naval, tier 3 · not trainable, world unit · 8/8, 3 moves, +1 death, 20% withdrawal, carries 3 · Undead · barbarian ghost ship*

**What it does.** Never appears: its event was a random event, and those are gone (docs/PORTING.md, "No random events"). The event's code (`random_events_a.rs::do_sailors_dirge`), which put the ship on the sea with three Skeletons aboard, and the treasure chest for sinking it (`spells_a.rs::post_combat_lost_sailors_dirge`) are unreached.

**Playing it well.** Nothing to plan for: it does not appear.

**AI: Not an AI choice.** Moot: the ship never appears. A barbarian ship plays `warships::barbarian`.

### Seraph (`UNIT_SERAPH`)
*Melee, tier 4 · upgrade only (min level 4, Fanaticism, Iron Working), national limit 4 · HP 90, attack 140 +30 holy, defense 80, 1 move, collateral damage (40, up to 20%) · Angel, Channeling II-III, Divine, Fire I · Mercurians*

**What it does.** A fire angel that attacks with collateral damage. Its Divine promotion opens a religion's priest spells only for a unit of that religion, and Angels (hence Seraphs) are created without one (`cf_gift_unit` makes them with `player_init_unit`; only trained units adopt a religion, `city/turn.rs`); Fire I without Channeling I opens no map spell; in a battle, with no spell rows, it casts Fire I's Firebolt once as its innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells": since 2026-12-10 a unit with no spell rows casts its innate spell once as the battle opens, its damage at 15% of its attack as magic). Its career is a melee unit's, so Fire never goes past the first rank.

**Playing it well.** An attacker against stacks: its collateral damage splashes the enemy squad in its battles. Its defense (80) is well below its attack, so do not leave it exposed.

**AI: Incidental.** An Angel's upgrade, chosen only when the Repentant Angel and Ophanim are not available (attack rating 170, the third; `units::upkeep`). It keeps the Angel's `UNITAI_ATTACK`, so it is an army unit, not a siege engine: `campaign::strike` uses its collateral only as any attacker's.

### Shade (`UNIT_SHADE`)
*Tier 4 · not trainable, national limit 4 · HP 60, attack 20, defense 20, 1 move · joins a city as a Great Bard, Engineer, Merchant or Sage · Sidar, from Wane*

**What it does.** A retired hero: a Sidar unit of level 4 or more can cast Wane (`SPELL_WANE`) to become a Shade (at most four not settled), and one that is killed returns as a Shade in the capital next turn. A Shade then joins a city as a free great specialist of one of four kinds.

**Playing it well.** Retire high-level units that have outlived their war (a level-5 axeman in a late game) into super specialists in your best cities; a city that is lost sends its settled Shades to the capital.

**AI: Directed.** `civs/sidar.rs::wane` retires one level 4+ unit a turn, only with no war on or prepared, in one of its cities whose garrison can spare it, and gives the Shade `UNITAI_SCIENTIST`, so it is played as a great person (`units::role_of`).

### Son of the Inferno (`UNIT_SON_OF_THE_INFERNO`)
*Arcane, tier 4 · not trainable · HP 35, attack 50 +30 fire, defense 25, 1 move · Channeling I-III, Fire I-III, Loyalty · Fireball, Summon Fire Elemental · barbarian, from the Dragon's Hoard after Sorcery*

**What it does.** The Disciple of Acheron's stronger form: once the barbarians know Sorcery, the Dragon's Hoard city produces these instead (see Disciple of Acheron). It summons Fireballs and Fire Elementals.

**Playing it well.** As the Disciple, with more urgency: Fire Elementals and Fireballs from the city every turn make a siege of Acheron's city costly.

**AI: Not an AI choice.** A barbarian caster, played as the Disciple of Acheron (`units::caster`, FfH's summon terms).

### Spiderkin (`UNIT_SPIDERKIN`)
*Recon, tier 4 · not trainable, national limit 4 · HP 60, attack 120 +20 poison, defense 120, 2 moves, 1-3 first strikes, -20% city attack, +50% against animals · a random result of Wonder, for one turn*

**What it does.** One of the 67 random results of Wonder (a Chaos III spell with three to five results a cast, `spells_b.rs::spell_wonder`): a Spiderkin for one turn. It sits in the Beastmaster's class, but no civilization trains it.

**Playing it well.** A surprise strong attacker for a turn when Wonder rolls it: attack with it at once.

**AI: Incidental.** The AI casts Wonder for FfH's weight of 300 (`casting::ffh_value`; it lives in Python, outside `magic::understood`), and a Spiderkin is one chance in 67 per result. Cast at the end of the turn, a one-turn Spiderkin expires at the start of our next turn, when units' turns are run (`player_set_turn_active`, `unit_do_turn`), before it gets an order.

### Stephanos (`UNIT_STEPHANOS`)
*Mounted, tier 4 · not trainable, world unit · HP 50, attack 209 +50 unholy, defense 152, 3 moves · Command I-III, Crown of Command, Demon, Fear, Flying, Magic Immune · the first Horseman (barbarian, Armageddon counter 40)*

**Role.** Conqueror: breacher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Horseman of conquest: appears for the barbarians at counter 40 (`random_events_a.rs::do_armageddon_stephanos`), flies, causes Fear, ignores spells cast on the map, razes the cities it takes and strips the tiles it enters (`auto_raze`, see Ars Moriendi), and makes four separate capture rolls on every win (Command I 10%, Command II and III 20% each, the Crown of Command 30%), so most units it defeats join the barbarians. It drops the Crown of Command when killed.

**Playing it well.** Do not feed it units one by one: every loss can become a barbarian unit. Kill it with a few strong attackers in one turn and take the Crown.

**AI: Not an AI choice.** Played by `units::barbarian` (see Ars Moriendi); the captures happen in the rules.

### Succubus (`UNIT_SUCCUBUS`)
*Melee, tier 3 · not trainable · HP 60, attack 40 +20 unholy, defense 40, 2 moves · Demon, Mind I-II · opens each battle with Daze · 120 charge at a Sheaim Planar Gate in a city with Public Baths*

**Role.** Temptress: opens each battle with Daze (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A demon with Mind I and II. Mind I (since 2026-12-27) gives it an innate spell: it opens each battle with Daze, -10 accuracy to the whole enemy side. The Planar Gate (see Chaos Marauder) calls it in a city with Public Baths. The Sallos event, which gave one named Kalra, no longer comes up (docs/PORTING.md, "No random events").

**Playing it well.** One among stronger soldiers: a Succubus in place of one of five Champions raises their wins against five Champions from 53% to 63% (`ffh battles`, 400 battles). Several Dazes add up.

**AI: Incidental.** A Sheaim AI's gates call it when it is worth the most of the creatures its city unlocks (`code_effects.rs`, `gate_creature`).

### Supplies (`UNIT_SUPPLIES`)
*Tier 1 · not trainable · attack 0, defense 0, 1 move · builds an Aqueduct, Archery Range, Forge, Hunting Lodge, Library, Palisade, Stable, Training Yard or a temple instantly · from lairs*

**What it does.** A wagon of materials: in one of the owner's cities it constructs one of fourteen early buildings at once (`MISSION_CONSTRUCT`) and is used up. It comes from exploring a lair.

**Playing it well.** Drop it in a new or weak city for the building it most needs (a Library in a commerce city, a Forge or Training Yard in a production city, the state religion's temple for happiness).

**AI: Directed.** The AI never explores lairs, so it gets one only by an event or a capture. Since 2026-12-23 `units::supplies` sends it to put up the building with the most hammers it can construct in a city of ours within 20 turns that it has a way to (the nearest on a tie); with none it holds. An event that offers Supplies is priced by that building, not as a great person (`events::free_unit_value`).

### Tar Demon (`UNIT_TAR_DEMON`)
*Disciple, tier 3 · not trainable · HP 60, attack 20 +10 unholy, defense 70, 1 move, flat movement costs · Demon, Ashen Veil · splits in two when killed · 120 charge at a Sheaim Planar Gate in a city with a Temple of the Veil*

**Role.** Living Wall: takes 5 HP off each physical hit on it and 3 off those on allies behind it (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** A defensive demon (defense 70) that does not die easily: killed, it splits into two Tar Demons at 25% damage, Weak ones (-10 attack and defense) unless it was Strong; Weak ones do not split again (`spells_a.rs::post_combat_split`). The Planar Gate (see Chaos Marauder) calls it in a city with a Temple of the Veil.

**Playing it well.** A sticky defender and blocker: enemies must kill it three times. Put it on chokepoints and in threatened cities.

**AI: Incidental.** A Sheaim AI's gates call it when it is worth the most of the creatures its city unlocks (`code_effects.rs`, `gate_creature`).

### Town Guard (`UNIT_TOWN_GUARD`)
*City guard, rank 1 · never trained · HP 60, attack 20, defense 20, no moves · the guard type of a city with no Palace or wall building · this game's, not FFH2's*

**What it does.** One of a city's guards (docs/SIEGES.md, "Guards"): every city has a guard squad of up to its owner's squad size (3 at start, 4 at Warfare, 5 at Military Strategy), real units of the type of the highest rank its Palace or wall building gives, that stand on its plot, never move and defend it. It has the Militia's sheet (magic defence 15) and the melee rows (2 strikes from the front, 1 from the middle or the rear). A guard is `DOMAIN_IMMOBILE`, only defends, cannot fortify, gains no experience, has no upkeep, and is never captured, converted, upgraded or counted for power or score. A city short of its squad musters one every two turns (`GUARD_MUSTER_PERCENT` 50, plus its buildings' `guard_muster_change`) at 25% of its HP, none while it is besieged or in occupation; a conquered city gets its full squad at 10% HP, a city that flips by culture its full squad whole.

**Playing it well.** A new city's only garrison: enough against animals and a small band, not against a real squad. Build a Palisade or Walls where an enemy can reach, and keep a field squad near the border cities.

**AI: Not an AI choice.** The rules make, muster and change the guards; the AI gives them no orders. Its forecasts count them: the rules' battle forecast it reads fights them as the city's defenders, and `oracle.rs` sets them as they will stand at a stack's arrival (`oracle::guards_by`: the type change and muster by then); and the `FortifyBuilding` demand (`fortify.rs`, `ext::defence_demand`) builds the guard-upgrading building (the Palisade, the Walls) when the forecast of the hostile stacks in sight loses less with it.

### Treasure Chest (`EQUIPMENT_TREASURE`)
*Item · not trainable, invisible · Open Chest · from lairs*

**What it does.** A chest placed for a player on a remote empty land plot (preferably unowned or on a small island, `custom.rs::cf_place_treasure`): a result of exploring a lair. A unit on its plot can Open Chest (`spells_b.rs::spell_open_chest`): a 25% chance of a trap (poison, fire damage or three turns of immobility), then one of seven results: nothing, a lot of gold, a Healing Salve, Jade Torc, Rod of Winds, Timor Mask, or a technology. It is invisible, and an enemy at war that steps onto it captures it.

**Playing it well.** Send a fast, healthy, expendable unit (a scout, a fast hero) for it; one in seven chests is a tech, and the items are worth a detour.

**AI: Directed.** The nearest idle unit within 10 turns by land goes and opens it (`items.rs`). The AI's chests come from events (it never explores lairs).

### Wall Guard (`UNIT_WALL_GUARD`)
*City guard, rank 4 · never trained · HP 60, attack 30, defense 30, no moves · the guard type of a city with Walls or a Wall of Stone (the Free City Charter's building too) · this game's, not FFH2's*

**What it does.** One of a city's guards (docs/SIEGES.md, "Guards"): every city has a guard squad of up to its owner's squad size (3 at start, 4 at Warfare, 5 at Military Strategy), real units of the type of the highest rank its Palace or wall building gives, that stand on its plot, never move and defend it. It has the Archer's sheet (accuracy 95, evasion 5, magic defence 30) with HP 60, and the archers' rows: it prefers the middle row and shoots (1 shot from the front, 2 from the middle or the rear). A guard is `DOMAIN_IMMOBILE`, only defends, cannot fortify, gains no experience, has no upkeep, and is never captured, converted, upgraded or counted for power or score. A city short of its squad musters one every two turns (`GUARD_MUSTER_PERCENT` 50, plus its buildings' `guard_muster_change`) at 25% of its HP, none while it is besieged or in occupation; a conquered city gets its full squad at 10% HP, a city that flips by culture its full squad whole.

**Playing it well.** Walls turn the guards into archers that shoot over a field squad standing in the city's front row: garrison a walled city with melee units in front and let the guards shoot. A Wall of Stone gives them while it lasts.

**AI: Not an AI choice.** The rules make, muster and change the guards; the AI gives them no orders. Its forecasts count them: the rules' battle forecast it reads fights them as the city's defenders, and `oracle.rs` sets them as they will stand at a stack's arrival (`oracle::guards_by`: the type change and muster by then); and the `FortifyBuilding` demand (`fortify.rs`, `ext::defence_demand`) builds the guard-upgrading building (the Palisade, the Walls) when the forecast of the hostile stacks in sight loses less with it.

### Wolf Rider (`UNIT_WOLF_RIDER_SCORPION_CLAN`)
*Mounted, tier 2 · not trainable · HP 50, attack 44 +10 poison, defense 32, 3 moves, 10% withdrawal, +40% against archers · Orcish · the Scorpion Clan's wolf rider (barbarian)*

**What it does.** The Scorpion Clan's raider: a barbarian Scorpion Goblin becomes one with Upgrade Wolf Rider (Horseback Riding), and it can become a Scorpion Chariot (Upgrade Chariot, Trade). A player at peace with the barbarians can hire one at a Goblin Fort for 60 gold.

**Playing it well.** Three moves and +40% against archers make it a threat to undefended workers and archer-held towns; spearmen and walls stop it.

**AI: Not an AI choice.** A barbarian unit played by `units::barbarian` (see Ars Moriendi); the barbarians cast its upgrade as soon as they can. Hire Wolf Rider is `allow_ai` off.

### Yersinia (`UNIT_YERSINIA`)
*Mounted, tier 4 · not trainable, world unit · HP 50, attack 165 +70 poison +50 unholy, defense 120, 3 moves · Athame, Cannibalize, Demon, Fear, Flying, Magic Immune, Plague Carrier · the third Horseman (barbarian, Armageddon counter 60)*

**Role.** Pestilence: skirmisher's rule (docs/PROMOTIONS.md, "Fixed roles").

**What it does.** The Horseman of pestilence: appears for the barbarians at counter 60 (`random_events_a.rs::do_armageddon_yersinia`), plagues what she fights (twice over, with Plague Carrier and the Athame), heals on wins (Cannibalize), flies, causes Fear, ignores spells cast on the map, razes the cities she takes and strips the tiles she enters (`auto_raze`, see Ars Moriendi). She drops the Athame when killed.

**Playing it well.** Poison-immune defenders (undead, demons, elementals, golems) ignore her 70 poison, a quarter of her attack; meet her with them and keep healers (priests, Cure Disease) near the front for the plague.

**AI: Not an AI choice.** Played by `units::barbarian` (see Ars Moriendi).
