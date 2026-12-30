# Workers

Worker units improve the land and the sea, for every civilization, as in FFH2; soldiers build
nothing. This game's own rule on top (the owner's decision, 2026-11-28; docs/EMPIRE.md, sections 5
and 6): under a governed civic (City States, Aristocracy) every worker is automated and its owner
cannot take it off. From 2026-11-09 to 2026-11-28 the cities' work crews improved the land instead
("History", below).

Code: rules `crates/ffh-core/src/workers.rs` (the lock), `unit/actions.rs`
(`unit_automate_refusal`, Stop automation), `group/missions.rs` (an owner's mission refused),
`unit/missions.rs` (`unit_can_build`, `unit_work_rate`); data `units.jsonc` (`worker`, `builds`,
`work_rate`), `builds.jsonc`, `improvements.jsonc` (`field`); client `crates/ffh-play/src/command.rs`
(`worker_order_refusal`), `view/units.rs` (the unit panel's actions); AI `crates/ffh-ai/src/workers.rs`
and `automation.rs` (docs/AI.md). Tests: `crates/ffh-core/tests/workers.rs`,
`crates/ffh-play/tests/workers.rs`, `crates/ffh-play/tests/automation.rs`.

## The units

A *worker* (`UnitInfo::worker`) is a unit whose own builds improve the land or the sea:

| Unit | Who | Cost | Work rate | Builds |
|---|---|---|---|---|
| Worker | every civilization but the Luchuirp | 75 | 100 | roads, the land improvements (Farm, Mine, Workshop, Lumbermill, Windmill, Plantation, Quarry, Pasture, Camp, Winery, Cottage), Fort, Remove Jungle, Remove Forest |
| Mud Golem | the Luchuirp (their Worker) | 100 | 150 | as the Worker; strength 0/2 |
| Work Boat | every civilization (sea) | 30 | 100 | Fishing Boats and Whaling Boats (the boat is used up), and the Causeway with its Wonder; the Lanun's Pirate Cove is its cast |

A work rate is what a unit adds to a build each turn; several units on a plot add up; the progress
stays on the plot. The owner's work rate modifiers (civics, techs, buildings, traits) apply as in
FFH2: the Caste System's +50%, and since 2026-12-17 the Patrian Kiln's (a World Wonder at Crafting,
docs/START.md).

The Pioneer (90 hammers, rate 300) is still in the data, but no game reaches it: its card, Pioneers,
left the pool when the great-person cards became stronghold Wonders (docs/EXILED_CARDS.md).

**What opens a build.** Since 2026-12-17 the Road needs no technology and the Camp needs
Exploration, which also connects Deer, Fur, and Ivory (until then: Exploration for the Road, Hunting
for the Camp). The Farm needs Agriculture and the Mine needs Mining.

**Slaves** build what a Worker builds, at half its rate (50). A Slave is not a worker for the
governed civics' rule below: it takes its owner's orders under every civic. It is still sold, shown
in the Freak Show, sent to the arena, or made a Beastman by the Doviello.

**Others.** No unit builds a mana node (the owner, 2026-11-29): a mana resource counts for its
plot's owner from its sphere's technology, with no improvement (docs/PORTING.md, "Changes from
FFH2"). A plot with mana takes no worker improvement (the owner, 2026-11-29), only a route
(default). Soldiers build nothing: no roads, no forts, none of the Wonders' works.

**Captures**, as in FFH2: a Worker is captured as a Worker, a Slave as a Slave; a Mud Golem and a
Work Boat have no capture class and are destroyed. A captured Settler becomes a Worker.

**Grants** include a goody hut's Worker, the handicaps' free Workers for the AI, the
Mercurian Gate's two, the Infernals' one and a city freed from the barbarians' rule.
The [Armageddon civilizations](ARMAGEDDON_CIVS.md) arrive with Workers. The Kingdom
gets one per city, the Court gets one, and the Republic gets two. Maponos's Cradle makes
a Worker when no city site is free. The Doviello can turn a Worker into a Beastman.
The barbarian world spell turns Workers into wolves. The Crusade civic forbids Workers
and Work Boats.

## Builds the stronghold Wonders add

Four Wonders held in strongholds (docs/STRONGHOLD_WONDERS.md) let their holder's workers build
something new. Such a build takes the builders of its `same_builders_as` build (docs/CARDS.md):

| Build | Wonder | Builders |
|---|---|---|
| Siege Lines | Siege Engineers' Guild | the Road's: Workers, Mud Golems, Slaves |
| Canal Locks | The Great Locks | the Road's |
| Trading Post | The Frontier Charter | the Fort's: Workers, Mud Golems, Slaves |
| Causeway | Giant's Causeway | the Work Boat |

Wayside Shrines, the Trench, and Earthshaper's Decree (a world spell that improved many plots at
once) are cards outside the Wonder pool: their data and rules remain and no game reaches them
(docs/EXILED_CARDS.md).

## Automation

The workers' automations are any player's choice, as in FFH2 (the unit panel's Automation
section; the AI moves the unit until its owner gives it an order or Stop automation):

| Automation | Label | For |
|---|---|---|
| `AUTOMATE_BUILD` | Automate: improve all cities | a land or sea worker |
| `AUTOMATE_NETWORK` | Automate: build the trade network | a land worker that builds a route |
| `AUTOMATE_CITY` | Automate: improve this city | a land worker |

A worker the player commands lists its builds in the unit panel, each with its turns and its gold
cost when it has one, and Route To (`Alt+R`, then a plot).

## The governed civics' lock

Under a civic with `governed` (City States, Aristocracy) every worker of its player is automated
(`AUTOMATE_BUILD`) and its owner cannot take it off (`Game::player_workers_automated`):

- **Adopting** such a civic automates every worker at once, with one message:
  `City States: workers are automated.` (the civic's own name: `Aristocracy: workers are
  automated.`). A worker in a group with other units leaves it first.
- **A worker gained** while the civic lasts (trained, granted, captured) is automated when gained.
- **Refused** to its owner, with that text (`Game::unit_worker_order_refusal`): every mission
  (move, build, route, sleep, fortify, skip, and the rest), Go To and Route To, joining a group,
  loading and unloading, Wake and Cancel, any automation, Stop automation. The unit panel shows
  these disabled, the text first in each tooltip, in red; the automated badge's title gives it.
- **The owner's still**: Disband, its spells (the Doviello's Beastman), promotions, upgrades and
  gifts. The player decides how many workers there are; the AI moves them.
- **No waiting**: a locked worker is never among the groups waiting for orders, so the group cycle
  passes it by and the end-turn gate does not ask for it. A promotion ready keeps it automated.
- **Leaving** the civic changes no worker: each stays automated until its owner gives it an order.
- **Passing to a vassal** (docs/VASSALS.md, a vassal of the owner's cities, which takes their land
  units): the worker follows the vassal's civics, locked under a governed one, else not, and
  keeps the automation it had (`unit_convert`). A worker the rules put in a group of its own (a
  promotion, a plot it is bumped from) stays automated too.

The civics' help says `Workers are automated.` under City States and Aristocracy; the civics
preview, adopting one, `Your workers will be automated.`, and leaving one, `Your workers stay
automated until you give them orders.`

**A governed city.** Its governor never trains a Worker or a Work Boat (nor a Settler): they are
the player's empire orders, as soldiers are (docs/GOVERNORS.md, "Empire orders"). The empire-order
picker offers them like any unit the city can train.

The automation is the AI's as it stands; the player does not steer what the automated workers
build (docs/EMPIRE.md, 6.3).

## Fields

Fields are raided through their city, not pillaged (docs/RAIDS.md, section 7): an improvement
marked `field` in `improvements.jsonc` (Farm, Mine, Workshop, Lumbermill, Windmill, Plantation,
Quarry, Pasture, Camp, Winery, Cottage, and what a Cottage grows into: Hamlet, Village, Town) on a
plot of a city's countryside. On such a plot only the road can be pillaged. It does not matter who
built it.

## Outposts

An outpost (docs/NAVAL.md, section 9) builds nothing, so it trains no worker: its land is improved
only by workers that come from the player's other cities.

## History: the work crews (2026-11-09 to 2026-11-28)

From 2026-11-09 (commit `3d3922af`, "City works: no worker units") no unit improved the land.
Each city had work crews that added a work rate (50, half a Worker's) each turn to one build on its
land, chosen by the AI's worker valuation for the human's cities as for the AI's; army units built
roads, forts and the cards' works where they stood; a Slave added 25 to its city's crews. The
Worker, the Mud Golem, the Work Boat and the Pioneer were gone, with every grant of a worker and
the workers' automations; a captured Settler was destroyed; the Lanun's Pirate Cove was a build of
their crews; Pioneers was +100% to every city's crews.

Why they came: with armies, governors and formation battles the player commands armies and
provinces, and the worker was the last unit moved plot by plot for no decision; a governed city
trained workers that the human then had to move by hand.

Why they went (the owner, 2026-11-28): under the crews the player had little control over, and
little sight of, tile improvements in the early game. Work crews do not stay as a mechanic for
some civics only: there is one mechanic, the worker unit. The governed civics' lock answers the
second reason for the crews.

Kept from the crews' time: fields are raided through their city (above); the raid rule now reads
the improvements' `field` mark instead of the crews' builds.

### Measures (2026-11-09)

8 games (6 civs, seeds 1-8, 250 turns; `tools/agents/ab.sh`), workers against the crews at
`CITY_WORK_RATE` 100 and 50; averages per civilization:

| | workers (before) | crews at 100 | crews at 50 |
|---|---|---|---|
| turn 100: cities / population / improvements | 2.6 / 9.2 / 6.9 | 3.4 / 13.1 / 14.0 | 3.0 / 11.7 / 7.8 |
| turn 200: cities / population / improvements | 6.8 / 31.4 / 32.8 | 7.4 / 46.0 / 63.0 | 7.0 / 37.8 / 38.9 |
| turn 200: techs / research / production | 15.3 / 64 / 44 | 19.6 / 160 / 66 | 16.4 / 93 / 53 |
| turn 200: military units | 22.2 | 33.6 | 30.1 |
| turn 250: population / techs | 48.7 / 23.6 | 57.3 / 29.1 | 56.3 / 27.7 |
| wars declared / cities captured from civs / civs eliminated | 25 / 29 / 0 | 60 / 74 / 6 | 48 / 70 / 3 |

At a Worker's rate a city the game ran some 40 turns ahead by turn 200 (the AI had trained fewer
workers than cities could use, and the crews cost no hammers), so the crews' rate was 50. What
stayed different at 50: the hammers that went into workers went into settlers and soldiers (a
third more military units at turn 200), and with them came about twice the wars and captures.

## Measures (2026-11-28)

Taken against master at `0fa12935` (the crews; before the permanent vassals and the interface's
new dress), with the workers' return on top of it: `ai_metrics.py`, 64 games (seeds 1-64, 6 civs,
standard map, 300 turns), the same settings for both. Per civilization:

| | turn 100: crews / workers | turn 200: crews / workers | turn 300: crews / workers |
|---|---|---|---|
| cities | 3.1 / 2.7 | 6.5 / 5.8 | 5.9 / 5.3 |
| population | 10.5 / 8.7 | 36.1 / 28.1 | 35.9 / 26.8 |
| military units | 11.9 / 9.6 | 28.5 / 20.7 | 31.6 / 25.3 |
| improvements worked | 7.3 / 6.1 | 34.2 / 25.6 | 45.6 / 34.9 |
| workers | 0 / 2.5 | 0 / 5.7 | 0 / 4.0 |

Over the 64 games, crews / workers: wars declared 785 / 556; civilizations' cities captured by
civilizations 875 / 700; civilizations' cities taken by barbarians 173 / 334; civilizations
eliminated 118 / 63.

With workers, at turn 200, the 384 civilizations under a governed civic (of 434) work 27.3
improvements with 5.9 workers; the 50 that run their cities by hand work 12.6 with 3.9. At turn
300: governed 33.0 (476 civilizations), by hand 45.6 (84).

What it shows: the land is improved less than under the crews (a quarter less at turns 200 and
300), as workers cost hammers the crews did not; population is lower with it. Military is lower
(a quarter at turn 200), and with it come fewer wars, fewer captures between civilizations and
fewer eliminations. Cities taken by barbarians nearly double. Military units at turn 150: 19.8
with the crews, 14.4 with workers. In an autopsy of 32 of the games (`autopsy.py`, seeds 1-32)
the barbarians took 137 cities with the crews and 208 with workers; 117 and 162 of them had one
defender or none at the day's first battle; by class (docs/AUTOPSY.md), empty 54 / 55, the army
away 51 / 91, thin 32 / 62: the rise is in cities whose army was elsewhere or too small, not in
empty ones.
