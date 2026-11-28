# Empire growth: delegation, vassals and the kinds of war

This game's own rules, not FFH2's. **A design, not built.** It records the owner's discussion of
2026-11-28: what was decided and how firmly, what each decision changes in the rules as they
stand, and what is open. TODO.md has one entry per part that can be built on its own. When a part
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
| **floated** | raised by the owner, neither confirmed nor withdrawn |
| **proposed** | suggested in the discussion by Claude; not the owner's, awaiting the owner's word |
| **open** | a question nobody has answered |

A sentence marked *Note* is Claude's reading of a rule or of its consequence, not a rule.

## 3. Summary

| Part | Rule | Status | Section |
|---|---|---|---|
| Two ways to grow | City States and Aristocracy are the big-empire civics | decided | 4 |
| Two ways to grow | the other governments grow through vassals | leaning | 4 |
| Workers | worker units return for every civilization | decided | 5 |
| Workers | no work crews as a mechanic for some civics only | decided | 5 |
| Workers | fields stay raided through the city, not pillaged | decided | 5 |
| Workers | soldiers stop building roads and forts | leaning | 5 |
| Automation | under City States and Aristocracy the player's workers are automated, run by the AI as an AI player's are | decided | 6 |
| Automation | if the AI uses those civics badly, that is fixed later | decided | 6 |
| Automation | the civic's text states what the automation builds on flat land | floated | 6.3 |
| Automation | a map overlay of each governed city's priorities; a specialist type and a military type per city | floated | 6.4 |
| Vassals | permanent, no break-away, no route to winning | leaning | 7 |
| Vassals | a player may make a vassal of its own cities, against maintenance | leaning | 7 |
| Vassals | at least three cities for a vassal made of own cities | leaning | 7 |
| Vassals | a separate team, or a member of the master's team | open | 7.5 |
| Wars | a "war" is a war of conquest; a raid is a limited war of at most 2 squads, without war weariness | considered | 8 |
| Captures | a captured city is taken, or held for a vassal of its old owner's civilization | considered | 9 |
| Captures | any number of cities may form such a vassal; for later captures the player chooses | leaning | 9 |
| Tech trading | off in every game | decided | 10 |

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

## 5. Workers return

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
  "pillaging has always been annoying". RAIDS.md defines fields by the crews' builds; they become
  the workers' builds, the same list.

### 5.2 Soldiers stop building

**Leaning** ("I think remove instances of soldiers building stuff; let's leave that to workers").
Today an army unit builds roads and forts where it stands (docs/WORKS.md, "Field works"). Removing
that has these consequences:

- The cards' builds go back to workers: Siege Lines, Canal Locks, Wayside Shrines and Trench (the
  Road's builders), the Trading Post (the Fort's builders). A siege that wants Siege Lines brings a
  worker.
- An army no longer lays a road behind its advance to carry its supply (docs/SUPPLY.md); workers
  follow it.
- The AI's jobs that use soldiers for these (the Trading Post, Siege Lines) need workers.

### 5.3 What returns with the workers

**Proposed** (the owner was shown this list and answered only 5.1 and 5.2): each goes back to what
it was before 2026-11-09 (docs/WORKS.md, "What went with the workers").

- Units: the Worker, the Luchuirp's Mud Golem (for their +50% crew rate), the Work Boat (for the
  crews' Fishing Boats and Whaling Boats), the Pioneers card's national worker (for its +100% crew
  rate).
- The Lanun's Pirate Cove: a Work Boat's cast again (a crews' build now).
- Slaves build again, at half a Worker's rate (they add 25 to a city's crews now).
- Grants of workers: the goody hut's, the eras' and handicaps' free starting workers, the
  Mercurian Gate's two, the Infernals' one, a barbarian-freed city's, the Court of Mammon's and the
  Patrians' (cards). Maponos's Cradle makes a Worker when no city site is free.
- The Doviello's Worker to Beastman cast; the barbarian world spell that turns workers into
  wolves; the Crusade civic forbidding Workers and Work Boats; a captured Settler becoming a
  Worker.
- Cards that name the crews: the Causeway (the Work Boat's build), Earthshaper's Decree (the
  workers' builds).

### 5.4 What to expect

Not measured for the return. The removal's own measurement (docs/WORKS.md, "Measures": 8 games,
crews at rate 50 against workers) showed that free crews put the workers' hammers into settlers
and soldiers: military units at turn 200 went from 22.2 to 30.1 a civilization, wars declared
from 25 to 48, cities captured from 29 to 70. Some of that goes back.

### 5.5 The AI

It trains, moves and guards workers again. Where to start from: the crews' build choice
(`crates/ffh-ai/src/workers.rs`, `choose_crew_build`) is the old worker valuation; the worker
automations (`AUTOMATE_BUILD`, `NETWORK`, `CITY`) and the human's use of them were built before
the removal (`crates/ffh-ai/src/automation.rs` and `crates/ffh-play/tests/automation.rs` at
`3d3922af^`).

In Civ4 a human captures workers an AI guards poorly. The same is to be expected here and has not
been measured.

## 6. Automated workers under the governed civics

**Decided.** Under City States and Aristocracy the player's workers are automated, and the player
cannot take them back: worker automation in the original game's sense (the Automate order), run by
the AI as an AI player's workers are. "If the AI doesn't know how to use those civics well then
this should be remedied later."

### 6.1 The rule's edges

**Proposed**, none answered by the owner:

- **One switch.** The civics' `governed` flag, which already hands every city to a governor,
  also automates every worker. The civic's text gains `Workers are automated.`
- **Governors train the workers**, by the AI's own count. As built a governor never trains a unit
  for the field (docs/GOVERNORS.md, "What a governor builds"), so without this the player would
  place orders for units it cannot command.
- **Automate exists under every civic** as the player's choice, as in the original game; the two
  civics lock it on.
- **Leaving the civic** changes no worker: each stays automated until the player gives it an
  order, as a city stays governed until it is taken back.

*Note:* a worker captured while the player was not allowed to move it is the loss most likely to
be resented; guarding with armies is the player's answer.

### 6.2 Civics and improvements, as built

Four civics change an improvement's yield (food, production, commerce); none touches the Cottage
line. The civics' `improvement_upgrade_rate_modifier` is read, and no data file sets it.

| Civic | Category | Improvement | Change |
|---|---|---|---|
| Aristocracy | Government | Farm | -1 food, +2 commerce |
| Agrarianism | Economy | Farm | +1 food, -1 production |
| Arete | Labor | Mine | +1 production |
| Slavery | Labor | Quarry | +1 production |

Agrarianism is in another category than the governments, so City States with Agrarianism is a
legal pair.

### 6.3 A stated lean on flat land

**Floated.** The owner: write as a literal part of the civic's description "workers are automated,
and will bias toward towns vs farms on flat land" (City States; the reverse for Aristocracy). The
owner's later statement of the rule (6, above) does not mention it.

**Leaning against:** a new yield or growth rule for towns under City States ("I don't think it
makes sense to bias city states in that way; cottages are already the dominant commerce strat
unless you're going agrarian aristocracy").

**Proposed**, if the lean is kept:

- Word it as a rule a player can predict: `On flat land without a resource, they build Cottages.`
  (Aristocracy: `Farms`). Hills, resources and forests stay with the ordinary valuation; where the
  plot cannot take the civic's build, the valuation decides.
- The text is generated from a data field of the civic, so text and behaviour cannot drift apart.
- A Hamlet or better is never ploughed for a Farm; a Farm may become a Cottage.
- A city short of food gets Farms first, stated in the text. Under these civics the player can
  neither move the workers nor run the cities, so a city cottaged into stagnation would have no
  remedy.

### 6.4 Steering governed land

**Floated.** The owner: a map overlay over the empire (not a list) on which each governed city's
general priorities (Production, Food, Commerce) are seen and changed; they affect the workers'
decisions and the governor's builds. Separately, "probably", each city names the specialist type
it wants and the military type it builds toward. The owner's stated aim: "the AI manages the
player's empire, but the player still maintains broad-scope control".

As built: a governed city's role already sets a citizen emphasis (`data/json/city_roles.jsonc`:
Growth food, Production and Garrison production, Commerce commerce, Research research) and what
the governor builds first. The crews' valuation does not read the role. A role's suitability
counts building tiers only, not land. A great-person card is drawn by the great person's class
(docs/CARDS.md), so the specialists a city runs steer which deck the player draws from.

**Proposed:**

- The role is the one choice per city. Extend it to the land (the workers' valuation reads it)
  and let land count toward a role's suitability; do not add a second set of priorities beside it.
- The overlay shows each city's role and its next improvements as ghosts on the plots; changing a
  role redraws them at once.
- Exceptions by pinning a plot (`farm here`, `leave this forest`), which the automation never
  undoes. With one city a player pins everything; with thirty, nothing.
- Specialists as one empire-wide aim (a great person class), which governors follow where they
  can; not a setting per city.
- Military type through orders: an order for a unit the city cannot train yet queues its building
  first (as built, an order takes only what the city can train). Not a setting per city.

The reason against settings per city: three a city is the micromanagement the governors' traits
were dropped for (docs/GOVERNORS.md, history).

## 7. Vassals

### 7.1 As built

- **Plain FFH2 vassals** since 2026-11-21 (docs/PORTING.md): a vassal joins its master's wars and
  the master its vassal's; it pays no tribute and owes no levy; techs are not shared.
- **Score and victory**: a master is credited half its vassals' people and land (docs/SCORE.md),
  and a conquest victory counts vassals as conquered.
- **Revolt** (`team_can_vassal_revolt`): a vassal may break free when it has lost enough of the
  land it had when it became one, when its master has, or when its land and its population both
  pass set shares of its master's.
- **Colonies** (`player_split_empire`): a player makes a new vassal civilization of its cities on
  a landmass other than its capital's, one colony a landmass, while a leader is free. The colony
  takes a new player slot.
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

*Note:* early control is kept: releasing cities is the player's choice, and nothing caps the
cities a player runs by hand.

### 7.3 What changes

- The vassal revolt is removed.
- The colony rule loses its landmass limit, and the player picks the cities.
- A vassal's AI needs no aims of its own.

### 7.4 Consequences

*Notes*, not rules.

- **Blocs.** AI masters keep their vassals forever too. docs/AI.md already measures that a leader
  with vassals reaches supremacy sooner. With no revolt a bloc never fractures, and a rival's
  vassal is taken only by conquering it.
- **More players.** Each vassal a player creates is a player for the rest of the game: the cost
  that docs/HOUSES.md names. **Proposed:** a later release may go to a vassal the player already
  has, which grows one vassal where another would be added.

### 7.5 A separate team, or the master's team

**Open** (asked, not answered). The rules have a team merge (`team_add_team`). **Proposed:** keep
a vassal a separate team under a permanent agreement. A merged team shares research, so released
cities would still research for their old owner, releasing would be nearly free, and it would be
the mandatory answer again. The owner's nearest word on it is section 10 (no tech trading).

### 7.6 What a vassal gives, and the player's hand on it

**Open.** As built a vassal gives its master its wars, score and a conquest victory's count, and
nothing else. *Note:* releasing cities sheds their maintenance and loses their output, which
balances itself: a player releases what costs more than it yields.

The governed path has levers (roles, the two priorities, orders); the vassal path has none, so
the player's agency ends when the vassal is created. **Proposed:** one or two levers of the grain
of a city's role, for example a stance and a call to war against a named target. The owner
has set "other outlets for cooperative diplomacy" aside for a later discussion.

## 8. Kinds of war

### 8.1 As built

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
   - the actions allowed are raiding, attacking caravans and attacking soldiers in the open field;
   - it causes no war weariness;
   - going over 2 squads turns it into an ordinary war.

*Note:* the cap binds only abroad: the defender masses at home without limit, so a raid cannot
grow into a conquest. Two squads are up to ten places.

### 8.4 Its edges

**Proposed**, none answered by the owner:

- **Crossing the line asks first.** The move that puts a third squad over is a declaration of
  war, shown as one; the side that crosses is the side that declared.
- **What counts.** Every squad that fights, the loose ones included (heroes, mages, recon units).
- **Workers** cannot be captured in a raid war; otherwise it is worker theft without war
  weariness.
- **A master** may fight raiders on its vassal's land without that becoming a war.
- **The AI** answers a raid as a raid. Otherwise a human is expected to wear down its field armies
  with two strong squads at no weariness (not measured).

Still **open** from 2026-11-21: what the victim's escalation costs.

## 9. Captured cities

### 9.1 As built

At a conquest the conqueror's controller answers `conquered_city_choice`: keep the city, raze it,
or give it to its liberation player (`city_liberation_player`). A conquered city that is no
recapture loses 1 population and keeps each building by that building's `conquest_probability`;
it is occupied for turns that grow with its size and with how little of its culture is the
conqueror's; the old owner's culture stays in it (`crates/ffh-core/src/player/cities.rs`,
`player_acquire_city`). Two rules already spare a city this: a recapture, and the Hall of Judgment
card (every capturable building kept, no population lost).

### 9.2 The owner's rule

**Considered** ("was wanting to have the ability"): in a war of conquest the player either takes
a city for itself, or designates a vassal of the old owner's civilization to give the cities to
when the war concludes. The benefit of the second: the city keeps its buildings and does not
suffer the large unhappiness.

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

**Proposed**, none answered by the owner:

- **One decision at capture.** `conquered_city_choice` gains "hold for a vassal": a new one of
  the old owner's civilization, or one the player already has of that civilization. Held cities
  pass to the vassal at the peace. No war score is needed: the state is the city's.
- **During the war** a held city is occupied: the player garrisons it and it makes nothing.
- **Culture goes with the city.** The unhappiness and the flips come from the old owner's culture
  in the city and on its plots, so the vassal has to take that culture over.
- **A ruler.** The old owner's Houses give every group of up to four cities a named leader
  (docs/HOUSES.md), the natural ruler of the new vassal.
- **Two routes to a vassal from a war**: capitulation (the whole civilization, under its own
  leader, by the AI's rule) and the handover (the cities taken, under a new ruler).

**Open:** whether a held city may go to a vassal of another civilization than its old owner's.
The benefit rests on the city going to its own; **proposed**: such a gift is an ordinary capture
with its penalties, or is not offered.

*Note:* choosing freely has the cost of 7.4: nothing bounds the vassals a player creates.

## 10. Tech trading

**Decided:** tech trading is off in every game. The owner: it "pushes toward everyone being able
to do the same kinds of stuff". Other outlets for cooperative diplomacy are a later discussion.

As built it is on, behind FFH2's two game options (`GAMEOPTION_NO_TECH_TRADING`,
`GAMEOPTION_NO_TECH_BROKERING`; `crates/ffh-core/src/player/diplomacy_trade.rs`). Under CLAUDE.md's
"No switch without a reason to exist" the rule replaces both options. The AI's prices for
technologies go with it (docs/AI_LOG.md records one late technology buying a civilization's best
city).

**Open** (**proposed** as the same argument): research is cheaper for a technology that
civilizations the player knows already hold (`TECH_COST_TOTAL_KNOWN_TEAM_MODIFIER`,
`player_calculate_research_modifier`).

To expect, not measured: leads in technology last. Falling far behind in technology is one of the
AI's tests for offering vassalage (7.1), so more offers. The great-person cards are already
technologies that are never researched or traded (docs/CARDS.md).

## 11. Open points for the owner

1. The proposed defaults of 5.3: does each thing that went with the workers come back as it was?
2. The proposed edges of forced automation (6.1): governors train the workers; Automate under
   every civic; workers stay automated on leaving the civic.
3. The flat-land lean (6.3): kept, and if so with the food exception?
4. Steering governed land (6.4): the role extended to the land, the overlay, plot pins; or
   priorities, a specialist type and a military type per city.
5. A vassal as a separate team or a member of the master's (7.5).
6. What a vassal gives its master, and the player's levers over it (7.6).
7. Whether maintenance under Theocracy, Republic and Magocracy rises enough to make releasing
   cities worth it (4).
8. The raid war: adopt 8.3, and its edges (8.4); the victim's escalation cost.
9. Holding a city for a vassal: adopt 9.2, and its edges (9.3); a vassal of another civilization.
10. The research discount for technologies known civilizations hold (10).

## 12. Order of work

**Proposed.** Each part is a rules change of its own: recorded in docs/PORTING.md ("Changes from
FFH2"), with a save format bump where state changes, and with an AI that does something
reasonable with it (CLAUDE.md, "How AI changes are checked").

1. Tech trading off (10): the smallest, and independent of the rest.
2. Workers return, automated under the governed civics (5, 6): reverses docs/WORKS.md.
3. Permanent vassals and vassals of own cities (7).
4. The raid war (8): TODO.md's entry since 2026-11-21.
5. Holding a captured city for a vassal (9): needs 3.
