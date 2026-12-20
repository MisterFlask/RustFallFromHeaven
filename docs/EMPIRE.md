# Empire growth: delegation, vassals and the kinds of war

This game's own rules, not FFH2's. **A design, built in parts** (the summary's Status column
says which). It records the owner's discussion of 2026-11-28: what was decided and how firmly,
what each decision changes in the rules as they stand, and what is open. TODO.md has one entry per part that can be built on its own. When a part
is built, its area doc describes it and its section here shrinks to a pointer.

Every statement about the rules "as built" was read on master at `143dd541` (2026-11-28), in the
code or in the area doc named.

## 1. The goal

The owner, 2026-11-28 (**decided**): a large empire must be much less micromanaged than Civ4's.
The mechanisms below force delegation on the player, so that the optimal path is not the tedious
one, while the player keeps a lot of agency over what exactly happens. This is what "becoming a
powerful empire" means in this game.

A test for any rule in this area (**proposed**): a choice that recurs for each city, plot or unit
is delegated; a choice made rarely that shapes many turns stays the player's. The civic path, keep
or hand over a city, a city's role and an order pass it; moving a worker each turn does not.

## 2. Status words

Each rule below carries how firmly it stands. Dates are 2026-11-28 unless one is given.

| Word | Meaning |
|---|---|
| **decided** | the owner said so plainly |
| **leaning** | the owner's "I think" or "probably", quoted where the wording matters; to be confirmed with the owner before it is built |
| **considered** | the owner's "I was considering" or "was wanting": described, not adopted |
| **proposed** | suggested in the discussion by Claude; not the owner's, awaiting the owner's word |
| **open** | a question nobody has answered |

A sentence marked *Note* is Claude's reading of a rule or of its consequence, not a rule.

## 3. Summary

| Part | Rule | Status | Section |
|---|---|---|---|
| Two ways to grow | City States and Aristocracy are the big-empire civics | decided | 4 |
| Two ways to grow | the other governments grow through vassals | leaning | 4 |
| Workers | worker units return for every civilization | built 2026-11-28 | 5 |
| Workers | no work crews as a mechanic for some civics only | built 2026-11-28 | 5 |
| Workers | fields stay raided through the city, not pillaged | built 2026-11-28 | 5 |
| Workers | soldiers stop building roads and forts | built 2026-11-28 | 5 |
| Automation | under City States and Aristocracy the player's workers are automated, run by the AI as an AI player's are | built 2026-11-28 | 6 |
| Automation | if the AI uses those civics badly, that is fixed later | decided | 6 |
| Automation | in a governed city Workers and Settlers are the player's orders, as soldiers are | built 2026-11-28 | 6.1 |
| Vassals | permanent, no break-away, no route to winning | built 2026-11-28 | 7 |
| Vassals | a player may make a vassal of its own cities, against maintenance | built 2026-11-28 | 7 |
| Vassals | at least three cities for a vassal made of own cities | built 2026-11-28 | 7 |
| Vassals | vassal agreements and capitulation open at Code of Laws, not Feudalism | built 2026-11-28 | 7.2 |
| Vassals | a separate team, or a member of the master's team | open | 7.5 |
| Vassals | mandates (Economy/Steady 10% tribute, Mobilize 0%), war/raid toggles, waypoints, readiness, auto spare resources/mana, non-tradeable palace mana, diplomatic bloc | built 2026-12-01 | 7.6 |
| Wars | a "war" is a war of conquest; a raid is a limited war of at most 2 squads, without war weariness | built 2026-11-29 | 8 |
| Wars | war weariness in full only for a war of conquest declared without a casus belli; being raided gives one | built 2026-11-29 | 8.5 |
| Wars | defensive pacts answer only an attacker without a casus belli, and a war no longer ends them | built 2026-11-29 | 8.5 |
| Captures | a captured city is taken, or forms a vassal of its old owner's civilization at once (none is held) | built 2026-11-29 | 9 |
| Captures | a civilization that capitulates passes whole to the master's vassal of its civilization (a puppet state) | built 2026-11-29 | 9 |
| Captures | the choice is made at once at capture, before the city's losses | built 2026-11-28 | 9.2 |
| Captures | any number of cities may go to such a vassal; for later captures the player chooses | built 2026-11-29 | 9 |
| Tech trading | off in every game | built 2026-11-28 | 10 |
| Houses | Houses are removed | built 2026-11-28 | 11 |

## 4. Two ways to grow

**Decided:** City States and Aristocracy are the big-empire civics ("those are the Big Empire
civs"): every city under a governor (as built, docs/GOVERNORS.md) and, with section 6, every
worker automated.

**Leaning:** the other governments are how a player becomes a powerful empire through vassals
(section 7). The owner's words: City States and Aristocracy "are how you do 'your own big
empire', and the other civs -- theocracy, magocracy -- are how you do 'powerful empire via
vassals.' yeah?" The owner named Theocracy and Magocracy. Republic is listed with them below as
Claude's reading; Despotism and God King, which already pay more with size, were not discussed;
the cards' other governments were not checked.

As built, maintenance already leans this way (`data/json/civics.jsonc`):

| Government | Distance maintenance | City-count maintenance | Governed |
|---|---|---|---|
| Despotism | | +40% | |
| God King | +25% | +30% | |
| City States | -80% | -25% | yes |
| Aristocracy | -40% | | yes |
| Theocracy, Republic, Magocracy | | | |

**Open.** Nothing ties Theocracy, Republic or Magocracy to vassals today. For releasing cities to
be the answer to size under them, maintenance has to rise enough with size, and a vassal has to
be worth having (7.6). Neither is measured.

### 4.1 Aristocracy and City States

Both governments automate workers and put every city under a governor. City States saves more
on dispersed settlements. Aristocracy (Code of Laws, low upkeep) helps a ruler maintain a field
army and replace losses near the front. It still unlocks the Royal Guard.

**Soldier support.** Each directly owned city, excluding outposts, covers ordinary upkeep for
up to two soldiers anywhere. Count the smallest of twice the city count, the owner's soldiers
(`unit_is_army_unit`) and the units still paying ordinary upkeep after other exemptions.
Eight cities with 20 soldiers and 11 paying units cover 11 charges. Spare places produce no
income. Difficulty scales the resulting bill before inflation. The support leaves supply,
military and extra charges, garrisons, commissions and the rising cost past 35 counted soldiers
alone (docs/MUSTER.md, section 4). A vassal pays its own bill and contributes no places.

**Shared training.** A city may use another of its owner's Training Yards, Archery Ranges,
Stables or Hunting Lodges, including replacements of the same class. Both cities must be full
cities connected to the capital, free of siege and in good order. The source must have the
building and be able to train that exact unit locally. The recruiting city still needs its
own resources, technology, civilization's unit and all other prerequisites. Only regular army
units of unlimited classes qualify. Upgrading existing troops still uses local facilities.

Recruitment, empire orders and musters use the same check. Recheck it when the road breaks,
a city falls or the civic changes. The recruiting city's cost, production and experience
apply. A commissioned army still uses Military State's pool. No city gains a physical building
or a building bonus through sharing.

**Play check, 2026-12-19.** In 94 wide positions with both governments available, compare the
same ruler, cities and army after advancing to the human turn. City States had the smaller
combined maintenance and unit bill in 54, Aristocracy in 36, with four ties before inflation.
Aristocracy opened a training option in 446 of 790 cities across 81 of the positions.

In a separate 30-turn continuation of those 94 saves, the AI picked its own civics. The
selected rulers went from 85 City States and nine Aristocracy to 50 and 44. Of the 50 rulers
seen under Aristocracy during the run, 35 had a shared troop in production at a turn boundary.
This measures uptake. A queue observation does not establish delivery or a win-rate advantage.
The sample used Standard size, Quick speed, Noble difficulty and seven starting civilizations
on Marches and Fractal. One old battle report (Marches 37, turn 137) already exceeded its
recorded slot count at load and was excluded only from the consistency check.

## 5. Workers return

**Built** on 2026-11-28 (docs/WORKS.md has the rules as built and the measures; docs/PORTING.md
the changes; save format 72). 5.1 to 5.3 were built as written below: the defaults of 5.3 were
taken, the eras' free workers excepted.

Its games (64 seeds, 300 turns, against master at `0fa12935`): at turn 200 a civilization works
25.6 improvements against 34.2, with 5.7 workers; it has 20.7 military units against 28.5 and
28.1 population against 36.1. Wars declared fall from 785 to 556 and eliminations from 118 to 63.
Cities taken by barbarians rise from 173 to 334; an autopsy of 32 seeds puts the rise in cities
whose army was away or thin, not in empty ones. Turn time rises from about 35 to 38 ms.
*Note:* the AI pays for its workers out of its soldiers. That is a candidate for the AI's work
list (CLAUDE.md, "AI changes"), not fixed here.

What the build found:

- An outpost had crews and has none now: its land is improved only by workers from elsewhere.
- Siege Lines, Canal Locks, Wayside Shrines and the Trench had counted as fields by accident;
  they can be pillaged again, as docs/RAIDS.md always said.
- The Pioneer has no sprite of its own and is drawn as a Worker.
- A sea bug the changed games brought out, fixed on its own: ice freezing under a patrolling
  ship left the seas' records stale.

**Decided** (first said as "probably", and every later decision assumes it): worker units return
for every civilization. The owner's reason: under the crews the player has little control over,
and little sight of, tile improvements in the early game.

**Decided:** work crews do not stay as a mechanic for some civics only ("I don't think we want
work crews to be a special mechanic only for one civic"). There is one mechanic, the worker unit.

This reverses docs/WORKS.md (built 2026-11-09, commit `3d3922af`), whose reason was that the
worker was the last unit moved plot by plot for no decision, and that a governed city trained
workers the human then moved by hand. Section 6 answers the second half.

### 5.1 Kept from what was built since

- **Fields are raided through their city, not pillaged** (docs/RAIDS.md, section 7). **Decided**:
  "pillaging has always been annoying". The raid rules do not depend on who improves the land.
  One definition was worded by the crews: a field was an improvement of a build with `city` in
  `builds.jsonc`. As built, it is the improvements' `field` mark in `improvements.jsonc` (and
  what such an improvement grows into), whoever built it (docs/WORKS.md, "Fields").

### 5.2 Soldiers stop building

**Leaning** ("I think remove instances of soldiers building stuff; let's leave that to workers").
Then an army unit built roads and forts where it stood (docs/WORKS.md, "History"). Removing
that has these consequences:

- The cards' builds go back to workers: Siege Lines, Canal Locks, Wayside Shrines and Trench (the
  Road's builders), the Trading Post (the Fort's builders). A siege that wants Siege Lines brings a
  worker.
- An army no longer lays a road behind its advance; workers follow it. (Since 2026-11-29 there is
  no supply line for a road to carry either: docs/SUPPLY.md.)
- The AI's jobs that use soldiers for these (the Trading Post, Siege Lines) need workers.

### 5.3 What returns with the workers

**Proposed** (the owner was shown this list and answered only 5.1 and 5.2): each goes back to what
it was before 2026-11-09 (docs/WORKS.md, "History").

- Units: the Worker, the Luchuirp's Mud Golem (for their +50% crew rate), the Work Boat (for the
  crews' Fishing Boats and Whaling Boats), the Pioneers card's national worker (for its +100% crew
  rate).
- The Lanun's Pirate Cove: a Work Boat's cast again (a crews' build now).
- Slaves build again, at half a Worker's rate (they add 25 to a city's crews now).
- Grants of workers: the goody hut's, the handicaps' free starting workers (the eras' cannot
  return: eras were removed on 2026-11-10), the Mercurian Gate's two, the Infernals' one, a barbarian-freed city's, the Scorched Host's and the
  Patrians' (cards). Maponos's Cradle makes a Worker when no city site is free.
- The Doviello's Worker to Beastman cast; the barbarian world spell that turns workers into
  wolves; the Crusade civic forbidding Workers and Work Boats; a captured Settler becoming a
  Worker.
- Cards that name the crews: the Causeway (the Work Boat's build), Earthshaper's Decree (the
  workers' builds).

### 5.4 What to expect

Not measured for the return. The removal's own measurement (docs/WORKS.md, "Measures (2026-11-09)": 8 games,
crews at rate 50 against workers) showed that free crews put the workers' hammers into settlers
and soldiers: military units at turn 200 went from 22.2 to 30.1 a civilization, wars declared
from 25 to 48, cities captured from 29 to 70. Some of that goes back.

### 5.5 The AI

It trains, moves and guards workers again. Where to start from: the crews' build choice
(`crates/ffh-ai/src/workers.rs`, `choose_crew_build`) is the old worker valuation; the worker
automations (`AUTOMATE_BUILD`, `NETWORK`, `CITY`) and the human's use of them were built before
the removal (`crates/ffh-ai/src/automation.rs` and `crates/ffh-play/tests/automation.rs` at
`3d3922af^`). Status 2026-12-10: built; the crews' `choose_crew_build` is gone, and
`crates/ffh-ai/src/workers.rs` moves the AI's workers and every automated one (docs/AI.md).

The return is written onto three weeks of later work (squads, raids, supply, trade, the sea), not
reverted: `3d3922af` is a guide to what to restore. Measured on 2026-11-28: 600 commits on master
since the removal; reverting it there conflicts in 44 of its 93 files; 19 files outside
`works.rs` now call the crews; two things it touched are gone (eras, advanced start). The unit
data restores as it was: a unit has gained no key since.

In Civ4 a human captures workers an AI guards poorly. The same is to be expected here and has not
been measured.

## 6. Automated workers under the governed civics

**Built** on 2026-11-28 with section 5 (docs/WORKS.md). As built: adopting the civic automates
every worker at once, with the message `City States: workers are automated.`; an order to one is
refused with the same text; its owner may still disband it, cast with it, promote, upgrade and
give it away; a worker gained under the civic is automated when gained; leaving the civic changes
no worker; a worker that passes to a vassal follows the vassal's civics. In a governed city a
Worker is the player's order and the governor trains none. The edges proposed in 6.1 were built
as proposed.

**Decided.** Under City States and Aristocracy the player's workers are automated, and the player
cannot take them back: worker automation in the original game's sense (the Automate order), run by
the AI as an AI player's workers are. "If the AI doesn't know how to use those civics well then
this should be remedied later."

### 6.1 The rule's edges

**Decided:** in a governed city Workers and Settlers are the player's orders, as soldiers are
("Let's put workers and settlers as simply player calls, similar to soldiers"). A governor trains
neither by itself. As built that is so for a Settler and for every unit for the field
(docs/GOVERNORS.md, "Empire orders"); the Worker joins them. So the player decides how many
workers there are, and the AI moves them.

**Proposed**, none answered by the owner:

- **One switch.** The civics' `governed` flag, which already hands every city to a governor,
  also automates every worker. The civic's text gains `Workers are automated.`
- **Automate exists under every civic** as the player's choice, as in the original game; the two
  civics lock it on.
- **Leaving the civic** changes no worker: each stays automated until the player gives it an
  order, as a city stays governed until it is taken back.

*Note:* a worker captured while the player was not allowed to move it is the loss most likely to
be resented; guarding with armies is the player's answer.

### 6.2 What the automation has to value

Three civics change an improvement's yield. None touches the Cottage line.
The civics' `improvement_upgrade_rate_modifier` is read, and no data file sets it.

| Civic | Category | Improvement | Change |
|---|---|---|---|
| Agrarianism | Economy | Farm | +1 food, -1 production |
| Arete | Labor | Mine | +1 production |
| Slavery | Labor | Quarry | +1 production |

Agrarianism works with either City States or Aristocracy. Automated workers can build cottages
under both governments.

### 6.3 No steering

The automation is the AI's as it stands: the player does not steer what automated workers build.
The owner raised three ways to steer on 2026-11-28 and removed them from this design the same
day: a lean on flat land stated in the civic's text, a map overlay of each governed city's
priorities, and a specialist type and a military type per city.

## 7. Vassals

**Built** on 2026-11-28: vassal agreements and capitulation open at Code of Laws, a vassal is
permanent, and a player forms a vassal of its own cities. docs/VASSALS.md has the rules as built
and docs/PORTING.md the changes. 7.1 to 7.3 below describe the rules before that and the plan;
7.4 and 7.5 stay open; 7.6 was built on 2026-12-01.

Its games (64 seeds, 300 turns, against the commit before): the AI formed 53 vassals of 159 of
its own cities. All 53 were alive at turn 300 and held 217 cities; they had lost 25 cities, 17 to
civilizations and 8 to barbarians. Cities captured between civilizations rise from 759 to 797
once the hand-overs are left out. Eliminations rise from 114 to 148, none of them a formed
vassal: they are among the civilizations born from cards, and the cause is not traced. Wars not
joined as a cascade go from 1004 to 1046; wars joined as a cascade, which vassals and pacts
cause, from 157 to 349. Turn time does not change measurably.

What the build found:

- A master that itself becomes a vassal frees its own vassals. Unchanged; it cuts against
  "permanent" (section 12).
- A formed vassal is the liberation player of its master's other cities on its landmass, so the
  master can give it more cities there (7.4's proposal, on one landmass).
- On a master team of several members, one member's death frees the vassal while the team lives.
  Not fixed.
- The land units in the chosen cities pass to the vassal with them; heroes and ships stay.
- Oath of Fealty also requires Code of Laws since the retirement of Feudalism. (Client Kingdom is a
  design in docs/DECKS.md, not a card in the data.)

### 7.1 As built before 2026-11-28

- **Plain FFH2 vassals** since 2026-11-21 (docs/PORTING.md): a vassal joins its master's wars and
  the master its vassal's; it pays no tribute and owes no levy; techs are not shared.
- **Score and victory**: a master is credited half its vassals' people and land (docs/SCORE.md),
  and a conquest victory counts vassals as conquered.
- **Revolt** (`team_can_vassal_revolt`): a vassal may break free when it has lost enough of the
  land it had when it became one, when its master has, or when its land and its population both
  pass set shares of its master's.
- **Colonies** (`player_split_empire`): a player makes a new vassal civilization of its cities on
  a landmass other than its capital's where it holds at least two, one colony a landmass; no
  technology is needed. The colony is the owner's own civilization under a minor leader where one
  is free (`preferred_faction_leaders`: a minor leader flagged for it that leads no player, past
  or present), else a civilization not in the game. With no leader free there is no
  colony. It takes a new player slot.
- **When.** A capitulation or a vassal agreement needs Feudalism for the master (`vassal_trading`;
  cost 1400, after Code of Laws and Trade; Cartography costs 200, Code of Laws 320). The game
  option No Vassal States, shown on the new-game screen, switches off vassals and colonies alike.
- **Ending an agreement** (`deal_is_uncancelable_vassal_deal`): the master cannot cancel. A vassal
  that asked to be one cancels its agreement as it would any deal; one that capitulated only when
  it may revolt.
- **Cities between master and vassal** (`TRADE_CITIES` in
  `crates/ffh-core/src/player/diplomacy_trade.rs`): a vassal trades no city away, and a master
  trades none to its own vassal. The exception is a city's liberation player
  (`city_liberation_player`): first a colony of the owner whose capital is on the city's landmass,
  else the player with the most culture in the city by a weighted count.
- **The AI** (docs/AI.md, "Vassal states"): a civilization hopelessly behind a neighbour (3 times
  its power, 6 more technologies and 40% more, under half an average share of the world) offers to
  become its vassal when the two are aligned; one crushed in a war capitulates; a master refuses
  the capitulation of a civilization of two cities or fewer when it can take the cities. A human
  cannot be an AI's vassal.
- **History**: Houses were vassal civilizations from 2026-11-18 to 2026-11-20 and were removed on
  2026-11-21 (docs/HOUSES.md: vassalage and governors had become functionally mandatory, with a
  Crown's limit of three cities; Houses as players cost more than they gave). The owner on
  2026-11-28: "My main problem with houses-as-vassals is just that i want the player to have more
  control over their cities for the early game."

### 7.2 The owner's plan

**Leaning**, each in the owner's words:

- **Vassals are permanent.** "I think basically the game plan here is to allow vassals, to have
  them be functionally part of the team in a permanent subservient role, to not let them break
  away; there was never a real route to vassals winning anyway".
- **Vassals are an answer to empire expansion.** "I'm basically at peace with having them be an
  answer to the question of empire expansion."
- **A player may make a vassal of its own cities.** "I do think we want to allow vassalizing your
  own cities as answer to spiraling maintenance costs".
- **At least three cities** for such a vassal. "Probably yeah we have three cities be the minimum
  for a vassal made of your own cities."
- **Vassal agreements and capitulation open at Code of Laws**, not Feudalism. "I think let's
  allow vassalage/capitulation with code of laws, not feudalism". *Note:* Code of Laws also opens
  Aristocracy, so both ways to grow open at one technology (City States at Cartography, earlier).

*Note:* early control is kept: releasing cities is the player's choice, and nothing caps the
cities a player runs by hand.

### 7.3 What changes

- The vassal revolt is removed, and a vassal that asked to be one can no longer cancel its
  agreement (7.1).
- The colony rule loses its landmass limits, and the player picks the cities. As built its
  minimum is two cities; 7.2 leans to three.
- A vassal's AI needs no aims of its own.
- `vassal_trading` moves from Feudalism to Code of Laws.

Not defined here (section 12): whether a master may release a vassal; what becomes of a master's
vassals when the master itself becomes a vassal (as built a vassal takes no vassals; the rest was
not read); the No Vassal States option.

### 7.4 Consequences

*Notes*, not rules.

- **Blocs.** AI masters keep their vassals forever too. docs/AI.md already measures that a leader
  with vassals reaches supremacy sooner. With no revolt a bloc never fractures, and a rival's
  vassal is taken only by conquering it.
- **More players.** Each vassal a player creates is a player for the rest of the game: the cost
  that the Houses' doc named. Their number is bounded by the free leaders (7.1). A House's leader
  counted as taken; the Houses' removal (11) freed those leaders.
  **Proposed:** a later release may go to a vassal the player already has, which grows one vassal
  where another would be added. As built the trade rule allows that only for a colony on the
  city's own landmass (7.1).

### 7.5 A separate team, or the master's team

**Open** (asked, not answered). The rules have a team merge (`team_add_team`). **Proposed:** keep
a vassal a separate team under a permanent agreement. A merged team shares research, so released
cities would still research for their old owner, releasing would be nearly free, and it would be
the mandatory answer again. The owner's nearest word on it is section 10 (no tech trading).

### 7.6 What a vassal gives, and the player's hand on it

**Built** on 2026-12-01 (the owner's decisions; docs/VASSALS.md, section 6):

- **Always AI, no path to victory, one diplomatic bloc**: third parties treat master and vassals as
  one bloc (no third-party contact/trades with vassals, cascading open borders, shared 2-squad
  raid-war cap, vassals never initiate wars/raids or escalate on their own).
- **Palace mana** is non-tradeable and never flows from vassals; **spare resources and spare
  non-palace mana** flow automatically from each vassal to its master (vassal keeps 1 copy).
- **Commerce tribute**: 10% of vassal commerce per turn under `Economy` or `Steady`, 0% under
  `Mobilize` (added at empire level to the master, split by sliders).
- **Coarse control and military visibility**: `Economy`/`Steady`/`Mobilize` mandates (no pushback),
  per-vassal `Conquest` and `Raid` offense toggles, map waypoints (`Assault`, `Defend`, `Support`,
  `Raid`) both on the Vassals screen (`F8`) and directly on map city tiles, intact `Give city…`
  transfers, and live `Unready`/`Ready`/`Overweight` military readiness readouts.

## 8. Kinds of war

**Built** on 2026-11-29 in the shape of 8.3 (the owner's "Please do" of 2026-11-28 to building
it). docs/RAIDS.md, section 13, has the rules as built and docs/PORTING.md the changes. 8.1
below describes the rules before it, 8.2 and 8.3 the shape as it was agreed and considered, and
8.4 the edges as they were first proposed.

**As the owner shaped it:**

- **A raid war** is a limited war beside a war of conquest. No city changes hands in it.
- **At most 2 squads** in the other side's territory. Going over 2 turns it into a war.
- **Its actions:** raiding (the Raid order), attacking caravans, attacking soldiers in the open
  field, and capturing civilians.
- **No war weariness.**
- **An order a raid war does not allow is not refused: the player is told that it declares
  war** (2026-11-29, in answer to Pillage being shown refused: "Don't refuse to pillage or
  whatever, just say that doing this would declare war").

Built on defaults the owner has not confirmed (docs/RAIDS.md, section 13, has each rule in
full):

- **Declared** in Foreign affairs beside a war (`Declare a raid`).
- **The cap is counted at the end of a side's turn,** and the side over it is the side that
  declared the war. The player is asked before ending such a turn (`Declare war`, `Cancel`).
- **The orders a raid war does not allow** are attacking, entering or bombarding a city of the
  other side, and pillaging its land. Each is offered and says that it declares war; giving it
  asks (`Declare war`, `Cancel`), and on yes the raid war becomes a war and the order is carried
  out. The question is asked only when the raid war is all that stands in the order's way.
  Fields are refused as in a war. With no moves left a Pillage or a Bombard is shown disabled
  with `has no moves left.`, where a war takes the order and carries it out next turn: here a
  yes would declare the war a turn before the pillage. An order queued behind others asks at
  once and is carried out when its turn comes.
- **A squad at the cap** is up to 5 units of one player on one plot, whatever armies they are
  in: 6 units on a plot are 2 squads, a hero or a scout alone on a plot is one. Civilians,
  Caravans, ships and their cargo, and units of hidden nationality are not counted.
- **The cap binds both sides** and is counted for each pair of teams: a master and its vassal
  may each have 2 squads on a third team's land.
- **Where nobody gives an order, nothing is asked and nothing happens:** no city is besieged, a
  unit that razes what it enters razes nothing on the other side's land, and an attack forced on
  a unit does not reach a city. Strikes from range and from the air are still refused (no unit
  of the data makes one).
- **It ends** by a peace treaty (paying raiders off is that treaty in a deal), or by itself
  after 8 turns with no squad of either side on the other's land, followed by a truce of 10
  turns.
- **Either side may declare war** during it, which turns it into a war. So does every other
  declaration the rules make on the two (an event, a vote, a crusade's lender).
- **Those a declaration draws in** (defensive-pact partners, vassals and masters) enter as raid
  wars.
- **The victim's escalation** costs what any declared war costs (the memory of it), nothing
  more. Since 8.5 it holds a casus belli: the reduced war weariness, its defensive pacts kept,
  and no pact partner of the raider answering.
- **Left as in a war** (docs/RAIDS.md, 13.12): spells and cards against units in a city of the
  other side, and the acts that hand a city over without a move into it. War weariness left
  from an earlier war still angers the cities.
- **The AI** declares a raid war only under a leader with Raiders or Aggressive, at peace with
  everyone, with a small army at home, on the neighbour it likes least. A raided AI defends as
  in a war. Either AI turns the raid war into a war when the other passes its bar for a war. It
  gives none of the orders above while the raid war lasts: the rules refuse them to it, and it
  declares war when it wants one.

Its games (64 seeds, 6 civilizations, standard maps, 300 turns, against master before it): the AI
declared 258 raid wars in 49 of the 64 games, 177 under a leader with Raiders and 81 under an
Aggressive one. In 109 of them (42%) the raiding party stood on the other side's land within 8
turns, and in 54 (21%) it took gold: 3159 gold in 196 takes. Of the 276 raid wars that ended by
turn 300, those of the teams drawn in included, 121 ended by themselves after 8 quiet turns, 89 by
a peace treaty and 66 became wars: 41 by the raided AI's choice, 14 by the raider's, the rest drawn
in. None became a war through the cap. Wars the AI declared on a plan rise from 787 to 870,
eliminations from 102 to 120 and cities destroyed from 257 to 303; 49 of the 64 games play out
differently, and the rise beyond the 66 is not traced. Cities captured between civilizations: 675
(694 before); by barbarians: 354 (353). Military at turn 100 is unchanged (9.7 units a
civilization). Turn time, the 64 games timed back to back twice, 4 games at a time: the 15 games
that play out the same take the same time (31.2 and 31.1 ms a turn); the 49 that differ take 6%
more on average (30.7 and 32.5 ms) with a median change per game of 1%, and a game's change does
not rise with the turns it spends in raid wars (correlation -0.26). The slowest single turn is 3.8
s (1.7 s in the base, on the same seed). With the invariants checked every turn, twelve games with
raid wars (99 between them) play through 300 turns without a failure.

The AI's raiding parties arrive in 2 raid wars of 5: for its work list (TODO.md, "Raids: the
second build"; docs/AI_LOG.md has an attempt that did not help).

### 8.1 As built before 2026-11-29

One kind of war; peace is an ordinary trade. A raid is an army's standing order inside a war
(docs/RAIDS.md). War weariness comes from fighting (units killed, `team_change_war_weariness_at_plot`).
Caravans travel the map, and killing one is an act of war (docs/TRADE.md). A squad has up to 5
places for units (`ENGAGEMENT_SQUAD_PLACES`) and belongs to an army, a garrison or neither
(docs/ENGAGEMENTS.md, "Squads").

### 8.2 Agreed in outline on 2026-11-21

TODO.md, "Raids: the second build": a war declared for a stated goal; in a raid's war no city
changes hands; it ends with a truce when the raiders leave or are paid; the defender can end a
limited war by conceding its goal. Open there: what a war of conquest costs beyond it, and what
the victim's escalation costs.

### 8.3 The owner's shape for it, 2026-11-28

**Considered** ("I was considering doing this thing"):

1. A "war" is a war of conquest.
2. Raiding is a limited war:
   - at most 2 squads in enemy territory;
   - the actions allowed are raiding, attacking caravans, attacking soldiers in the open field
     and capturing civilians (the last **decided** on 2026-11-28: "raiding should allow capturing
     civilians. That's fine, for sure");
   - it causes no war weariness;
   - going over 2 squads turns it into an ordinary war.

*Note:* the cap binds only abroad: the defender masses at home without limit, so a raid cannot
grow into a conquest. Two squads are up to ten places.

### 8.4 Its edges

**Proposed**, none answered by the owner:

- **Crossing the line asks first.** The move that puts a third squad over is a declaration of
  war, shown as one; the side that crosses is the side that declared.
- **What counts.** Every squad that fights, the loose ones included (heroes, mages, recon units).
- **A master** may fight raiders on its vassal's land without that becoming a war.
- **The AI** answers a raid as a raid. Otherwise a human is expected to wear down its field armies
  with two strong squads at no weariness (not measured).

Still **open** from 2026-11-21: what the victim's escalation costs. (Answered on 2026-11-29:
the reduced war weariness of a side with a casus belli, 8.5.)

Not specified: which of a war's other consequences a raid war carries. `ffh-core` reads the war
state in 128 places across 39 files (entering land, trade, pacts, what an AI remembers); 8.3
settles the cities, the cap and war weariness. Also whether the limit holds for both sides,
whether it reaches the sea, and whether a squad split in enemy land counts as two.

### 8.5 Casus belli, war weariness and defensive pacts

**Built** on 2026-11-29. docs/RAIDS.md, section 14, has the rules as built and docs/PORTING.md
the changes. Before it, war weariness came from fighting, weighted by whose land the fight was
on, whoever had declared the war; nothing recorded who had. A declaration brought in the
target's defensive-pact partners and then ended the pacts of both sides (Civ4's rule, ported
with the rest).

**As the owner said it** (2026-11-29, in this order):

- **War weariness is for wars of conquest fought unprovoked:** "if a raided civ declares a war
  of conquest on the raiders, both civs are considered 'defending' for the sake of war
  weariness; it's wars of conquest fought unprovoked that trigger war weariness specifically".
- **A raider that turns its own raid into a war of conquest is unprovoked:** "Yes, this should
  count as unprovoked".
- **Casus belli, shown to the player:** "it might be good to have some concept of casus belli
  exposed in the UI? We are basically saying that conquest wars with no casus belli get you war
  weariness, with casus belli get you less (the defenders version). Other things we could have
  grant casus belli also, so this abstraction probably pays. Raiding is obviously a thing that
  grants casus belli to the defender".
- **Defensive pacts:** "Defensive pacts only trigger if the attacker lacks casus belli".
- **Wars and pacts.** The owner asked why wars end defensive pacts. It was Civ4's rule, kept
  there to stop chains of pacts, to deny an aggressor its partners' shield, and because a pact
  that triggered had done its work. Proposed in answer and agreed ("Works for me"): a war no
  longer ends the target's pacts; a team that declares without a casus belli still loses its
  own; signing a pact while at war stays forbidden.

Built on defaults the owner has not confirmed:

- **The reduced rate is 50%** of today's war weariness, for a side that declared with a casus
  belli and for the side a war was declared on, wherever it fights. The owner said "less", and
  before that that unprovoked wars are what trigger it: whether it should be none is open.
- **A side that declared without one accrues today's numbers,** and the weighting by whose land
  the fight is on stays for everyone.
- **A raid's casus belli** is held by the raided side against the raider for the raid war's
  length and 20 turns after it ends. A war of conquest between the two uses it up.
- **A raid declared with a casus belli is a reprisal:** it gives its target none, and its
  declarer's holds while that raid war lasts and 20 turns after.
- **Sides.** Those a declaration draws in take the standing of the side they join: the
  declarer's vassals and master the declarer's, the target's partners, vassals and master
  that of a defender. A team that joins another's wars later (a new vassal) takes its standing.
- **Every declaration with a named declarer is that team's own,** a vote's, an event's, a
  deal's and a crusade lender's included. A war nobody chose (the barbarians', the always-war
  option's) has no standing and today's numbers.
- **Only the pact partners of the team actually declared on join,** so pacts do not chain:
  a partner that joins, and a vassal or master drawn in, bring in nobody's partners.
- **A raid war follows the same pact rules:** declared without a casus belli it costs the
  raider its own pacts and brings in the target's partners as raid wars; declared with one,
  neither.
- **Being raided is the only cause so far.** The next candidate is having been attacked
  without a casus belli, which would make a war to retake lost cities justified.
- **The AI** leaves a target's pact partners out of its count when it holds a casus belli
  against it. It changes nothing else for this.

Proposed and rejected: that the raider be the weary side whoever turns the raid into a war. The
owner: "That would imply there is never any reason for the raidee to not declare a war of
conquest".

What the games say about baiting (raid, wait for the raided side to declare, then conquer at the
reduced rate): in the 64 games measured for the raid war (8), 66 raid wars became wars, the
pairs drawn in counted. The raided side made 47 of them wars: they lasted a median of 9 turns,
the raided side took a city in 8 and the raider in 2. The raider's side made the other 19: a
median of 6 turns, no city for the raider, one for the raided side. With the AI as it is, a
raider gains little from being declared on, and these wars are short.

Its games (64 seeds, 6 civilizations, standard maps, 300 turns, against master `5a47177f`, the
commit before it and before the one-round battles that landed the same day): 32 of the 64 play
out the same. Over all 64, cities captured between civilizations: 851 (864
before); by barbarians: 241 (231); destroyed: 400 (403); wars declared: 1300 (1333); raid wars:
323 (333); eliminations: 149 (149). Military at turn 100 is unchanged (17.7 units a
civilization). With the invariants checked every turn, twelve games play through 300 turns
without a failure.

## 9. Captured cities

**Built** on 2026-11-29 in the shape the owner decided on 2026-11-28, after a first build of that
day that held the city until the war's end: "Let's drop hold and say that if the old civ
capitulates the whole civ ends up with the new vassal instead of the old owner. Puppet states are
thematic." docs/VASSALS.md, section 5, has the rules as built and docs/PORTING.md the changes.
9.1 below describes the rules before all of it, 9.2 is the owner's first rule and 9.3 the edges
as they were first proposed.

**Decided:**

- **One question at a capture, before anything is lost:** keep the city, raze it, return it,
  form a vassal of its old owner's civilization with it, or give it to a vassal of that
  civilization the conqueror already has.
- **Form a vassal.** The city passes at once, intact, to a new vassal under a free leader of
  that civilization. One city is enough. No city is held waiting for a war's end.
- **A capitulation goes to the puppet.** A civilization that capitulates to a master with a
  vassal of its civilization does not become a vassal: all its cities pass to that vassal and it
  is eliminated.

Built on defaults the owner has not confirmed, each marked **(default)** in docs/VASSALS.md,
section 5:

- **One puppet per civilization.** Form is offered only when the conqueror has no vassal of that
  civilization; with one, the option is Give.
- **The new vassal** has the old owner's technologies; the old owner's culture in the city and on
  its land becomes the vassal's. The conqueror's units stay the conqueror's. It is at war with
  its old owner from the start, as any vassal joins its master's wars.
- **No leader free:** Form is shown refused. A conqueror that is itself a vassal forms none.
- **The puppet** is any vassal of that civilization, formed at a capture or not; the largest
  when there are several. It also gets the technologies the capitulating civilization has and
  it lacks, and that civilization's land units standing in its cities; its other units are lost.
- **A human may capitulate into a puppet** and is told first: `Capitulation: your cities pass to
  Sabathiel of the Bannor. Your game ends.`
- **The AI** forms a vassal or gives when it is in financial trouble or has many cities, and is
  not under a governed civic. It does not weigh the puppet when it capitulates or accepts.

Its games (64 seeds, 300 turns): 53 games play out exactly as before any of this was built, and
the 11 that differ are the ones where a rule fired. The AI formed 11 vassals at a capture (6 for
financial trouble, 5 for its many cities) and gave 4 cities to a vassal it had. Ten of the 11
were alive at turn 300, all still vassals, with 34 cities; one lost a city to conquest within 50
turns of forming. Of 61 capitulations, 6 found a puppet and passed whole to it (24 cities).
Cities captured between civilizations: 685, with 139 hand-overs to a vassal counted apart (701
and 135 with holding). Wars declared: 853 (855 with holding, 788 before either build; the rise is
in the changed games and is not traced). Eliminations: 111, of them the 6 absorbed (100 with
holding, 97 before). Turn time is unchanged within about 2% over eight identical games timed
back to back. With the invariants checked every turn, ten games in which the rules fire play
through without a failure.

### 9.1 As built before 2026-11-28

At a conquest the conqueror's controller answers `conquered_city_choice`: keep the city, raze it,
or give it to its liberation player (`city_liberation_player`). A conquered city that is no
recapture loses 1 population and keeps each building by that building's `conquest_probability`;
it is occupied for turns that grow with its size and with how little of its culture is the
conqueror's; the old owner's culture stays in it (`crates/ffh-core/src/player/cities.rs`,
`player_acquire_city`). Two rules already spare a city this: a recapture, and the Hall of Judgment
card (every capturable building kept, no population lost). The choice is asked after the losses:
the population is lost and the buildings are rolled before `conquered_city_choice` is called.

### 9.2 The owner's rule

**Considered** ("was wanting to have the ability"): in a war of conquest the player either takes
a city for itself, or designates a vassal of the old owner's civilization to give the cities to
when the war concludes. The benefit of the second: the city keeps its buildings and does not
suffer the large unhappiness.

**Decided:** the choice is made at once at capture ("that should have to be made immediately
after capture"). As built it is asked after the city's losses (9.1), so the question moves before
them.

**Leaning:**

- Any number of captured cities may form such a vassal ("it's I think better for a player to have
  fewer, larger vassals, so we don't really need to restrict this").
- For later captures the player chooses each time where the city goes ("I think later captures
  should let you choose"); they are not forced into the vassal already made from that
  civilization.

*Note:* the trade is that annexing gives the full yield of a damaged, unhappy city that costs
maintenance, and the handover gives an intact city and a vassal's benefits only. It matches the
two ways to grow.

### 9.3 Its edges

**Proposed**, none answered by the owner. The first build followed them; the owner then dropped
holding (the top of this section), so the first two no longer describe what is built:

- **One decision at capture.** `conquered_city_choice` gains "hold for a vassal": a new one of
  the old owner's civilization, or one the player already has of that civilization. Held cities
  pass to the vassal at the peace. No war score is needed: the state is the city's. A held
  city takes none of the losses of 9.1, since the choice comes before them (9.2).
  The handover is not a trade, which a master cannot make with its vassal (7.1).
- **During the war** a held city is occupied: the player garrisons it and it makes nothing.
- **Culture goes with the city.** The unhappiness and the flips come from the old owner's culture
  in the city and on its plots, so the vassal has to take that culture over.
- **A ruler.** A free minor leader of the old owner's civilization (the leaders a colony's ruler
  is drawn from: 7.1).
- **Two routes to a vassal from a war**: capitulation (the whole civilization, under its own
  leader, by the AI's rule) and the handover (the cities taken, under a new ruler).

**Open:** whether a held city may go to a vassal of another civilization than its old owner's.
The benefit rests on the city going to its own; **proposed**: such a gift is an ordinary capture
with its penalties, or is not offered. As built it is not offered.

*Note:* choosing freely has the cost of 7.4: only the free leaders bound the vassals a player
creates.

What becomes of held cities when the war does not end no longer arises: no city is held.

## 10. Tech trading

**Built** on 2026-11-28 (docs/PORTING.md, "Changes from FFH2": technology is in no deal). The
owner's decision: tech trading is off in every game; it "pushes toward everyone being able to do
the same kinds of stuff". Other outlets for cooperative diplomacy are a later discussion.

Its games (64 seeds, 300 turns, against the commit before): technologies known at turn 300 fall
from 36.0 to 31.3 a civilization while the research rate does not fall; wars declared fall from
1113 to 926 and eliminations from 135 to 110. Fewer civilizations are born during the games (717
player slots over the 64 games against 756), which accounts for part of both. The AI's war bribes
and peace tribute pay in gold only now, which may be why there are fewer wars; neither cause is
verified.

**Open** (**proposed** as the same argument): research is cheaper for a technology that
civilizations the player knows already hold (`TECH_COST_TOTAL_KNOWN_TEAM_MODIFIER`,
`player_calculate_research_modifier`).

## 11. Houses

**Built** on 2026-11-28 (docs/PORTING.md; `docs/HOUSES.md` is deleted, its history is in git).
The owner: "thinking we remove houses. I don't like how those play out in practice. Too fussy and
low impact, or annoying if high impact."

Its games (64 seeds, 300 turns, against the commit before): at turn 200 a civilization has 6.3
cities and 34.9 population against 6.6 and 37.5; by turn 300 the two are level (5.3 and 32.7
against 5.3 and 33.0). Wars declared fall from 1113 to 1044, cities captured from civilizations
from 896 to 872, eliminations from 135 to 127. *Note:* the lower population at turn 200 suggests
the Houses gave more happiness than they took; not verified.

What they were (2026-11-21 to 2026-11-28): a civilization's cities were grouped into Houses of up to
four, each under a minor leader its owner picks among three candidates. The leader's opinion of
the ruler (from alignment, state religion, a sympathy for another civilization and the ruler's
wars) is happiness in the House's cities, from +2 to -4; a leader of the owner's own civilization
over foreign cities costs them 3 more. Each House carries a perk, off while the House is Furious.
A House never leaves, revolts, pays or withholds.

What goes with them:

- **The perks** (**open**). 42 traits in 14 families (`TRAIT_PERK_*`, docs/ROLLED_PERKS.md) arrived
  only with Houses; they stay in the data and nothing applies them. The first design of that brief was the timed offers: a pick offered to the
  player's own leader on turns 100, 200 and 300, to reopen a strategy fixed by then; never built.
  The owner, 2026-11-28: "I still quite like the timed offers system. It's a different thing from
  perks, though." Whether the two are reconciled, and what becomes of the 42 traits, is TODO.md's
  entry "Timed offers: reconcile with the Houses' perks".
- **The minor leaders** stay as data: a colony or a vassal made of cities needs a ruler (9.3).
- **Happiness.** The Houses' happiness goes, and with it the -3 of foreign cities under a leader
  of the owner's civilization. *Note:* a conquered city is then cheaper to hold, which narrows the
  handover's advantage over annexing (9.2); not measured.

*Note:* the removal fits the test of section 1. After the one pick, a House asks for attention
(its opinion) and offers no decision. By the same test a vassal gets no opinion to tend (7.6).

Kept: the minor leaders; the perk traits in the data.

## 12. Open points for the owner

1. The defaults of 5.3 were built as proposed: each thing that went with the workers came back as
   it was, the eras' free workers excepted. Open only if one of them should not have.
2. The edges of forced automation (6.1) were built as proposed: Automate under every civic;
   workers stay automated on leaving the civic. Open only if one should change.
3. A vassal as a separate team or a member of the master's (7.5).
4. What a vassal gives its master, and the player's levers over it (7.6): built on 2026-12-01
   on the owner's decisions (docs/VASSALS.md, section 6). Open only where one should change.
5. Whether maintenance under Theocracy, Republic and Magocracy rises enough to make releasing
   cities worth it (4).
6. The raid war (8) was built on defaults: open only where one should change. Among them, the
   victim's escalation costs nothing beyond a declared war's memory, and the orders that ask to
   declare war are pillage and bombardment beside those onto a city.
7. Forming a vassal at a capture and the puppet's capitulation (9) were built on defaults: open
   only where one should change. A vassal of another civilization is not offered.
8. The research discount for technologies known civilizations hold (10).
9. What becomes of the Houses' perk traits (11): TODO.md's entry on the timed offers.
10. Permanent vassals (7.3): may a master release one? What becomes of a master's vassals when the
    master itself becomes a vassal?
11. The No Vassal States option (7.1): kept, or removed?
12. Cities between a master and its vassal after the vassal is made (7.1): as built only by
    liberation. May a released city come back?
13. Held cities when the war does not end: no longer arises, no city is held (9).
14. The raid war's reads of the war state left as a war's (docs/RAIDS.md, 13.12): spells and
    cards against units in a city, cities handed over without a move into them. The cap binds
    both sides, does not reach the sea, and counts units by plot, so a split stack counts by
    plot: built as defaults (8).
15. Casus belli (8.5): whether the reduced war weariness is 50% or none; what else grants a
    casus belli; and the defaults listed there.

## 13. Order of work

**Proposed.** Each part is a rules change of its own: recorded in docs/PORTING.md ("Changes from
FFH2"), with a save format bump where state changes, and with an AI that does something
reasonable with it (docs/AI.md, "How AI changes are checked").

1. Tech trading off (10): built 2026-11-28.
2. Houses removed (11): built 2026-11-28.
3. Workers return, automated under the governed civics (5, 6): built 2026-11-28.
4. Permanent vassals and vassals of own cities (7): built 2026-11-28.
5. The raid war (8): built 2026-11-29.
6. A captured city forms a vassal, and a capitulation passes to the puppet (9): built
   2026-11-29 (first built with holding, 2026-11-28).
7. Casus belli, war weariness by who declared, and defensive pacts that survive wars (8.5):
   built 2026-11-29.
