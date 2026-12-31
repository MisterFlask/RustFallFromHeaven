# Groups and armies

**Words** (the owner's decision, 2026-12-21; docs/MUSTER.md, section 2). On screen a **squad** is 1
to 5 soldiers who battle together, a **group** is units that move together, made of squads the
player can arrange (`1st Group`), and an **army** is a group under Military State whose squads the
game forms at each battle (`1st Army`). In the code and in this file `Army` is any of the last two,
and the code and docs/MUSTER.md call the player's army a *commissioned* one. (Until 2026-12-19 every
land group was an "Army" on screen; from then until 2026-12-21 a group was a "Squad".)

This game's own rules, not FFH2's: the second system of the owner's design spec "FfH Culture
Actions & Army Combat" (2026-10-29), "Armies and recruitment".

Land combat units serve in named
armies or in a city's garrison. A trained unit appears in the city that trained it, as in Civ4; a
city may have a **waypoint** (a plot, or one of its owner's armies), and the units it trains walk
there under an ordinary go-to order, which their owner can replace with any other. This file says
what was built, how the spec's open points and edge cases were decided, and what is left.

Recruitment logistics were removed on 2026-11-23 (the owner's decision): an army's requisition
from picked cities, the recruit destinations per order and per city, the marching recruits the
rules moved, the army target size as a player setting, and supply's gating of recruits. The
measurements showed no benefit for what they cost the player in control of units and queues
(docs/AI_LOG.md, "Requisition and marching recruits"); waypoints replace them.

| Phase (spec) | What | Status |
|---|---|---|
| 4 Armies and recruitment | armies, garrisons, form / split / join / merge / garrison / rename / disband / upgrade all, AI, UI | done |
| 5 Governors | (the "Feed army" mode, replaced by requisition on 2026-10-31, itself removed on 2026-11-23) | done |
| Waypoints (2026-11-23) | rules, saves, telemetry, UI (city screen, Military screen, unit panel) | done |
| Muster (2026-12-01) | an army's standing order to train units into it where it stands (docs/MUSTER.md) | done |
| The military civic (2026-12-01) | the soldiers' upkeep curve, commissions, the muster pool, battle squads, automatic promotion (docs/MUSTER.md, sections 4 to 8) | done |
| 6 Engagement combat | formation battles (revision 4: no stances), commander | formation battles done (docs/ENGAGEMENTS.md, 2026-10-31); no commander: a hero leads a hand-set squad instead (below) |
| 7 FfH layer | Incite Mutiny (a cultural action against an army: there are no cultural actions since 2026-11-21), commander auras | later |

Code: rules `crates/ffh-core/src/army/` (`mod.rs`: armies, garrisons, the sync, the commands, the
march estimate `march_turns`; `waypoint.rs`; `fleet.rs`; `squad.rs`; hooks: the
production queue's train order in `city_pop_order` (`city/turn.rs`), the player's turn processing
in `player/turn.rs`, the orders that end a waypoint in `group/missions.rs`, `group/movement.rs`
and `unit/actions.rs`, `unit_convert` in `unit/lifecycle.rs`, `city_kill`); tuning
`data/json/rules_defines.jsonc`; AI
`crates/ffh-ai/src/armies.rs` (the main army's empire orders) and `military.rs`
(`armies::join_main_army`); UI `crates/ffh-play/src/view/armies.rs`, the unit panel's army actions
(`view/units.rs`), the `city_waypoint` command, `assets/app/armies.js`. Tests:
`crates/ffh-core/tests/armies.rs`, `crates/ffh-core/tests/waypoints.rs`,
`crates/ffh-ai/src/armies.rs`; the harness checks that a unit on its way to a waypoint is in no
army, that every waypoint names an army of its owner or a plot on the map, and that empire orders
lead their queue (`ffh_harness::check`).

**Fleets** (docs/NAVAL.md, section 7, 2026-11-11): the container has a domain (`Army::domain`,
`ArmyDomain::Land` or `Sea`). A sea army is a fleet ("1st Fleet", numbered apart from the armies)
of a player's warships and ships with cargo room; it shares the sync, the commands and Upgrade
all, can be a coastal city's waypoint, and has no squads and no garrison; it holds
a standing order (`Army::station`: Patrol of a sea, Escort). A land army's standing orders: Raid
(docs/RAIDS.md), the Escort of a caravan (docs/TRADE.md, 4.4) and Muster (docs/MUSTER.md). Everything below about armies is
about land armies unless it says otherwise; the code that only means land armies skips fleets
(`Game::army_is_fleet`). An army carried by ships stays one army aboard and lands as one group
(`Army::carried`).

Every game has armies, the AI-only ones (`ffh autoplay`, `ffh stats`, the AI batches, soaks) too.
Until 2026-11-05 they were a game option (`GAMEOPTION_ARMIES`, on by default only in the browser's
new-game screen); the owner removed it, with those of the cultural actions and the governors.

## Rules

**Squads** (2026-11-21): an army and a city's garrison are divided into squads, the units a battle
commits (docs/ENGAGEMENTS.md, "Squads"); the army commands keep whole squads together where they
can (a squad split off or merged whole keeps its cells).

**Hero squads.** A hero commands a hand-set formation under every civic.
Ordinary troops can serve in it without first changing their army or garrison.
While together, they appear and fight with the hero and still count on the
parent roll. If they march separately, troops under direct command have first
claim on the original army's name and commission. Movement groups then
determine the new army or garrison as usual.

**Army units.** Land units with a strength and a unit combat, except heroes (`PROMOTION_HERO`: a
unit that has it, and so a unit type that gives it for free), summons (a duration), animals
(`UnitInfo::animal`: a civilization's Wolf Pack or Bear, since 2026-11-10; it fights beside an army
as heroes do), the Caravan and the barbarians' units. Ships, air
units, settlers, workers and missionaries are not army units either, nor are a city's guards
(immovable, in their own squad: below, "Garrisons"). The others move on their own,
or along with an army's group (a hero travelling with an army is not in it, though soldiers of the
army can serve in the hero's squad: above, "Hero squads").

**Mages and recon units are army units** (the owner's decision, 2026-11-29). Until then mages
(`UNITCOMBAT_ADEPT`) and recon units (`UNITCOMBAT_RECON`) were apart, as heroes are: they moved on
their own and stood in an army's squad only while on its plot. Now they serve in armies and
garrisons like any soldier: they stand in their body's squads, follow a waypoint to an army, are
counted by Upgrade all, are held in an invested city with their army (docs/SIEGES.md, "Armies held
in an invested city"), and a lone scout or caster is a one-unit army ("Nth Group", as any). (Until
supply lines were removed the same day, an army of recon units only needed no supply line.) One
consequence of the rule as written: a Caravan's guard tier (the
highest tier of an army unit its origin can train, docs/TRADE.md 4.2) counts the city's mages and
recon units too.

The owner's direction of that day, that mages and recon units get their functions from specific
promotions, is built for battle (2026-12-20, docs/PROMOTIONS.md): a mage chooses two spheres, a
recon unit an archetype and a specialty. A sphere can also bring map spells; a recon career does
nothing outside battle.

**Armies.** An army is a persistent, named container (`Army`, `Unit::army`): "1st Group", "2nd
Group", ... (the lowest free number), renamed at will. Formed into an Army under Military State it
becomes "1st Army", "2nd Army", ... by the same rule, and "Nth Group" again when dissolved; a name
its owner gave stays (`army_commission_set`). Its units are kept in one selection group, so
it moves as one at the speed of its slowest member, as a Civ4 group does; several armies may share
a plot. An army unit on its own outside a city (after a split, a move out of a city) is a one-unit
army. An army has no commander. `Army::target_size` is the AI's bookkeeping (the size its war
needs); the rules do not read it and the player does not set it.

**Garrisons.** Every city has a guard squad (the owner's decision, 2026-11-30; docs/SIEGES.md):
up to five guards, immovable units of a type set by its wall building, created and mustered by
the rules. They are the garrison's permanent core, but they are not army units: they stand in a
squad of their own (`SquadBody::Guard`), never join an army or the garrison's squads, never move,
and defend last, when no other squad on the plot can fight. Beside them, an army unit in one of
its owner's cities, in no army and not on its way to a waypoint, is stationed in that city's
garrison. The guards, the garrison and every army on the plot defend the city together (Civ4
already picks the defender among every unit on the plot, a unit on its way included).

**The army sync.** Units change groups for many reasons (the human's Group and Split buttons, a
unit's move, the AI's grouping), so after every human command, after each army command, after a
battle, after a loan of units to a crusade (the lender's), after an effect that forces units off
their tile (the Mercurian Gate, Roar, an event that sends a unit to another capital), after the
delayed deaths if an army that musters no longer stands in its city (an immortal reborn in the
capital, a unit a rival bought or turned; `Game::player_settle_left_musters`), and in each
player's turn processing (Civ4's doTurn) the armies are settled with the groups: each group of army
units has one army; the oldest group holding units of an army keeps that army, so a part that split
off becomes a new army (the regular troops claim it before a hero's companions do). Where a group
holds units of several, an army formed under Military State is kept over an ordinary squad, else the
older (2026-12-18); a group whose units had none gets a new one (a garrison group stays the
garrison); an army without units is gone. Units on their way to a waypoint are left out: they are
in no army until they arrive. Once the armies are settled, the units on their way that stand on
their target's plot arrive (below), and the armies are settled again.

**Commands** (the unit panel's Army section; each one click):

- *Form a new army* of the selected units (from armies or a garrison).
- *Split into a new army*: some units of one army.
- *Join* another army: the selected units join an army on their plot (garrison units included);
  *Merge with* when the whole army is selected (one button; the selected army stays, but one formed
  under Military State always outlives a plain group: docs/MUSTER.md, section 5). The cities and
  units whose waypoint is the merged army name the one that stays; the fleets escorting it escort
  that one.
- *Join the garrison* of the city they stand in.
- *Disband*: the units walk to the nearest city they have a way to (a go-to order; the nearest 8
  are searched, then the nearest beyond them on its landmass) and join its garrison when they arrive; the army is no waypoint from then on. With
  no way to one it is refused and changes nothing (`Game::army_disband_city`). In a city it is
  *Join the garrison*.
- *Upgrade all*: each unit takes its best upgrade (the strongest, then the dearest), the most
  experienced first, while the gold lasts.
- *Rename* (the Military screen).

**Recruitment.** A trained unit is created in the city that trained it as any unit (build effects,
experience, promotions, upkeep, unit class limits); an army unit is then in the city's garrison,
unless the city's waypoint sends it on. An army standing in the city does not take it, unless the
city's waypoint is that army.

**Muster** (2026-12-01; docs/MUSTER.md, `army/muster.rs`). An army standing in a city of its owner
that is not besieged and not in occupation may take the Muster order: its owner picks units that
city can train, each pick leads that city's queue and is paid by it, and each unit joins the army
when trained (never the garrison, never the waypoint). The muster asks which units each time: an
army has no target size, template or roster. Moving the army ends it and withdraws its unfinished
picks. This is how an army is reinforced and rebuilt where it stands; the waypoint is how a
distant city's units are sent to one.

**The soldiers' upkeep and commissions** (2026-12-01; docs/MUSTER.md, sections 4 to 8;
`army/upkeep.rs`, `army/commission.rs`). Armies are not capped; soldiers cost. Past 35 counted
soldiers each one costs 1 gold per turn more than the one before, on top of the unit upkeep. A
city's garrison is not counted up to one squad, so a squad in every city is free of the curve.
The [Republic of Ash](ARMAGEDDON_CIVS.md) pays no upkeep for National Guard. They use normal
formation places but consume neither a soldier allowance nor a garrison exemption.
Under Military State a player may form 2 Armies, plus 1 per 3 cities, from its land groups, and
dissolve them at will. Such a commissioned army:

- is not counted by the curve, up to 4 of its owner's squads (12 to 20 places as squad sizes
  grow with technology, docs/ENGAGEMENTS.md, "The field");
- musters from the pool: every city gives 30% of its production while its picks are unfinished,
  the unit still trained by the city it stands in, up to the places it covers;
- has no squads of its own: one squad is dealt at each battle (docs/MUSTER.md, section 7);
- has its soldiers promoted automatically (not its arcane casters and heroes).

An army without a commission is as legal as before: it pays the curve past the allowance,
musters from the city it stands in and keeps its hand-picked promotions and its squads, which
its owner can arrange under every civic (since 2026-12-21; docs/MUSTER.md, section 7).

**Waypoints** (`army/waypoint.rs`). A city may have a waypoint (`City::waypoint`): a plot, or an
army or fleet of its owner.

- *Setting it*: the city's owner sets or clears it at any time, for the units the city trains from
  then on. A plot must be on the map and revealed to its owner's team; an army must be its own and
  not disbanding; a fleet is a waypoint only for a coastal city. Nothing checks that the plot can
  be reached or suits the city's units: a unit that cannot follow it stays (below).
- *Who follows*: to an army or fleet, a unit that can serve in it (an army unit for an army, a
  mage or a scout included; a warship or a ship with cargo room for a fleet); to a plot, a unit
  with a strength whose domain matches the plot (land units to land, ships to water; a hero
  follows a plot, never an army). Settlers, workers, missionaries, caravans and air units follow none (a worker under a
  governed civic goes where its automation takes it, docs/WORKS.md). In a governed city
  only the units of empire orders follow (docs/GOVERNORS.md); the governor's own units stay in the
  garrison.
- *Setting out*: a unit that follows the waypoint, trained on its target's plot already, arrives
  at once (an army standing in the city that is the city's waypoint takes it). Otherwise, if its
  group has a path to the target's plot (the rules' path, as a go-to finds it), it gets an
  ordinary go-to order there (`MISSION_MOVE_TO`) and its waypoint (`Unit::waypoint`) is set. With
  no path it stays in the city, an ordinary unit (in the garrison), and its owner is told
  ("Axeman: no way to plot 30, 8.").
- *On the way*: an ordinary unit in every respect. Its go-to moves it as any go-to does; it attacks
  and is attacked, defends a plot it stands on, and can be promoted, upgraded and cast with. It is
  in no army and no garrison while on its way (the army sync leaves it out; its squad body is
  loose).
- *Any order from its owner ends the waypoint* for that unit (no message, the order is its
  owner's): a mission (move, fortify, sleep, sentry, ...), joining a group that holds other units
  (for every unit of that group), wake, cancel, automate, load or unload, a direct attack (an
  engagement its owner launches), an army command on it (form, join, to the garrison). From then
  on it is an ordinary unit of an army or a garrison. A promotion, an upgrade or a spell is no
  order: an upgrade or a conversion that keeps its owner keeps its waypoint and go-to. The rules'
  own continuation of the go-to, and a transport's landing, keep it.
- *Once a turn*, in its owner's turn processing after the army sync: a unit on its target's plot
  arrives; toward an army whose plot is not its go-to's, it gets a new go-to to where the army
  stands (a group still busy with a shown move waits a turn); with no path there, or toward a plot
  whose go-to the rules dropped, the waypoint ends: its missions are cleared and its owner is told
  ("Warrior: no way to the 2nd Army. It waits for orders.").
- *Arrival* (once a turn, and in every army sync): its waypoint is cleared. To an army or fleet it
  joins that army (the explicit join: the army keeps its name, group and orders;
  "Warrior joined the 1st Group."). To a plot outside its owner's cities it joins the oldest army of
  its owner and its domain standing there (by the turn it was formed), else it stays alone (a
  one-unit army by the sync). On a plot of one of its owner's cities it is in the garrison.
- *Target gone*: an army destroyed or disbanded clears the waypoints naming it (a message for each
  city: "Ithralia: waypoint cleared. The 2nd Army is gone.") and ends the ways of the units going
  to it (their missions cleared, "Warrior: the 2nd Army is gone. It waits for orders."); an army
  merged into another hands it its waypoints, the cities' and the units'. A city that leaves its
  owner (captured, traded, flipped, razed) has no waypoint; its units already on their way keep
  theirs.
- Telemetry: `waypoint` (`sent`, `arrived`, `ended`), docs/TELEMETRY.md. A unit killed on the way
  was counted `sent` and is counted neither `arrived` nor `ended`, so `sent` can exceed the other
  two.

**Supply**: none. Supply lines (docs/SUPPLY.md; they had replaced a first rule of
`ARMY_SUPPLY_RANGE` plots of the trade network) were removed on 2026-11-29 (the owner's decision).
An army in the field heals as any unit does. An army in an invested city of its own is held there
and hungers with the city (docs/SIEGES.md).

## Edge cases decided (beyond the spec's text)

- **The garrison does not move, but its units do.** The spec's garrison "cannot move"; here a
  garrison unit the human moves out of its city leaves the garrison and forms (or with others,
  joins) an army as it leaves. Forbidding the move would only add a click (Form army, then move):
  the move is the transfer.
- **An army entering a city stays an army.** It does not dissolve into the garrison (armies pass
  through cities); *Join the garrison* is one click.
- **Armies are their groups.** Civ4's own Group, Split and Ctrl-click selections still work and
  keep the armies consistent through the sync: grouping two armies merges them (the older army, or
  the one formed under Military State, keeps its name and takes the other's waypoints), splitting a
  group splits its army. So no unit is
  ever in two places, and nothing a Civ4 player is used to stops working.
- **Orders to several** (2026-12-22, the owner: groups are only a UI convenience, not something the
  player reasons about). An order to a selection goes to each selected army and group separately,
  and they stay what they were; only *Merge with*, *Join* and Group combine them. Before, the
  selection was first joined into one group, as Civ4 does, so a move silently merged two armies or
  put a squad into an army. `selection::parties` divides the selection: each army's selected part,
  each group selected whole, and the units picked out of groups (together, one new group). Soldiers
  in no group go with the one group selected, else with the units picked out; heroes, workers and
  summons go with the party they move with, else with the first army. Each party moves at its own
  speed, so they may arrive on different turns. **An attack stays one battle:** the party with the
  strongest squad (the one the battle plan opens on) attacks, and the others follow only if no
  visible enemy is left on the tile. Ships, and units aboard, are ordered as one, as before.
- **A unit on its way is in no army and no garrison.** It walks alone under its go-to, so it is not
  a one-unit army, and it does not swell the garrison of a city it
  passes through.
- **Arrival is the explicit join.** The unit joins its army as *Join* does, never by the group
  merge (which would let the older group take the army over): the army keeps its name, its group
  and its orders.
- **An army in the producing city takes the unit only when it is the city's waypoint.** Otherwise a
  trained army unit is in the garrison, as without armies: the player chooses where a city's units
  go, and an army passing through does not take them.
- **Governed cities send only their empire orders' units.** The governor's units are for its city;
  the player's empire orders are the player's choice, and they follow the waypoint.
- **No path at training is no waypoint.** The unit stays in its city's garrison with a message,
  rather than holding a go-to it cannot follow. A way lost later (the army went where it cannot be
  reached, the go-to dropped) ends the waypoint with its missions cleared, so the unit waits for
  orders and is never left on a stale go-to.
- **An army gone or merged.** Destroyed or disbanded, it clears the cities' waypoints naming it and
  the units' ways (they wait for orders where they are); merged, the cities and units name the
  army it joined.

## Open points for the owner

- **A unit on its way walks alone.** Units bound for one army each follow their own go-to; going
  together (grouping them, which ends their waypoints) is the player's to do. A waypoint that
  gathers units before they set out would be a next step if lone units are picked off too often.

**The start** (2026-11-29; the home squad removed 2026-11-30; docs/START.md): every player that
starts the game begins with one army on its starting plot, the 1st Group (its field squad, three
attack units since 2026-12-01: two Militia and one unit of its civilization), one Auto squad. It
is the only army formed during setup. Its capital is held by the city's Palace Guards (the Palace's
guard type) from the turn it is founded. (From 2026-11-29 to 2026-11-30 a home squad of
five city-defense units was a second army, the 1st, beside the field squad's 2nd.)

## AI (summary; docs/AI.md "Armies")

The AI's groups become armies through the sync, so its movement logic drives each army unchanged.
At war or preparing one, its main field army is the largest army of two or more units;
it stays the main one while it is at least two thirds the size of the largest. Its target size
(`Army::target_size`, the AI's bookkeeping) is the army the war needs
(`diplomacy::army_needed_for_war`). While the main army is short of that, counting the field
units outside it on its landmass with a way to it and the field orders in the queues of the cities it
can be walked to from over land open to its owner, the AI places empire
unit orders in those of these cities that are governed, one per city: the soonest to deliver (training plus the march
by land, within 20 turns), not a city that needs its production for its own defence, nor one with
a ritual under way or an empire order already queued. The unit is siege up to a third of the army,
then the best city attacker (`armies::reinforcement_unit`). New attackers are gathered by the
campaign's own movement; an idle field stack on the main army's landmass walks to it
(`armies::join_main_army`, `military::army`'s last resort). The AI sets no waypoints. A city
defender that walked to another of its cities joins that city's garrison. The starting field
squad, its only army, plays as one field stack (docs/START.md); its capital is held by its Palace
Guards.
Its garrison quota counts a city's guards (docs/AI.md, "Garrisons"; docs/SIEGES.md, "AI"): a city
whose guards meet the quota trains and keeps no garrison unit, and trains soldiers only under
a threat above what its guards hold.

Mages and recon units in its armies (2026-11-29): a caster that marches with a stack is in its
army, but the main army's size and shortfall count its fighters only (`armies::army_fighters`, all
but the arcane casters), so the war's target size asks for as many soldiers as before. An explorer
or a lone caster is a one-unit army: never the main army (two fighters at least), never sent to it
(`join_main_army` skips explorers and casters). An explorer overseas is no army waiting for a ship
(`stranded::may_wait_overseas`, `stranded::stranded_at`). A lone caster's work (blessings, city
spells, terraforming: `units::caster`) goes where the work is (until 2026-11-29 only to plots with
a supply line or in our land). City mages, node builders and terraformers move in our own territory (`MOVE_SAFE_TERRITORY`).

A sanity run (2026-11-23; `ffh-stress`, 4 seeds, 150 turns; not compared against the base, not a
verdict): no panic or check failure; main armies of 4.8 to 6.7 units on average at war (max 8, the
stack limit), 7 to 65 such empire orders a game, 1 to 2 civilization cities conquered a game by
turn 150. The measurements of the removed requisition are in docs/AI_LOG.md.

## UI (ffh-play)

- **Military screen** (F5, the menu's Military): each army has its name (editable), units, place
  (`in Kwythellar`, `near Kwythellar`: a click selects it on the map), Upgrade all, Disband and
  Muster (docs/MUSTER.md, section 10: a dialog with the army's units by type and each unit its
  city can train with its turns). Its card says which cities have it as their waypoint ("Waypoint
  of") and which units are on their way to it ("On the way"). The screen's head shows the
  soldiers' upkeep (`Soldiers: 41 counted. Allowance: 35. Upkeep: +21 gold per turn.`) and, under
  Military State, the armies in use (`Armies: 1 / 3`), each with its calculation. Armies and Groups
  are then separate sections, a group's card has `Form army` and an army's `Dissolve army`; an
  army's card lists its units by type with a roster instead of a squad board (docs/MUSTER.md,
  section 10).
- **City screen.** A waypoint line with a selector: none, one of the player's armies (fleets for a
  coastal city), or a plot picked on the map (a pick-a-plot mode). It sends `city_waypoint`
  (`city`, `to`: null, `{"army": id}` or `{"plot": [x, y]}`), docs/HUMAN.md. The
  left panel lists the city's garrison, then who else stands in the city.
- **Unit panel.** Each unit's row shows its army (amber) or "garrison". A
  unit on its way says so: "Waypoint: the 2nd Army (3 turns)". With a whole army selected, a line
  gives its size, with a link to the Military screen.
- **Messages**: a unit with no way to its city's waypoint, a unit joining its army on arrival, a
  waypoint ended (no way there, its army gone) and a city's waypoint cleared.
