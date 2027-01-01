# Trade: routes, caravans, cargo

**Status: rules built (2026-11-21): sections 3, 4.1-4.3, 6, 7 ("As built", section 14), cargo,
section 5 (section 15) and escorts, 4.4 (section 16). The client (section 9) is built, cargo,
refit and escorts included (docs/HUMAN.md, "Trade"). The AI is built, cargo included (section 8,
"As built").** This game's own rules, replacing the trade routes
inherited from Civ4 (each city's slots filled by the rules with the best-paying partner cities:
`city_update_trade_routes`). This file is the spec for the implementation, as docs/NAVAL.md is for the
sea. Marked **(default)**: a value or rule chosen for a
point the owner left open, open to change when it plays badly. Unmarked rules of sections 3 to 7
are the owner's decisions (2026-11-21).

## 1. Why

Trade today cannot be seen or touched: the player chooses nothing, nothing moves on the map, and
an enemy has nothing to strike. The owner's design, after Galactic Civilizations: a player
establishes a few routes by hand, each carried by caravans that travel the map and can be
attacked. A longer route pays more and is harder to guard. A route over water is one more thing
that holding a sea decides.

The decisions:

- Few, large routes, chosen by the player. Routes between a player's own cities exist and pay
  less than routes to another civilization.
- A route is established once and then runs by itself: no order is ever given to its caravans.
- Two caravans a route. Each pays while it lives and is raided separately.
- A raid weakens a route sharply and never destroys it. Nothing has to be re-established.
- Killing a caravan is an act of war.
- A route to another civilization needs open borders with it and no agreement from it.
- The sender owns the route. A caravan may carry one of the sender's resources: the resource goes
  to the recipient, the higher pay to the sender, more when the recipient lacked the resource.
  The cargo is chosen when the route is established.
- No city along the way is paid. Resource deals in diplomacy stay as they are.

## 2. Words

- **Route**: a standing link from an **origin** city of its **owner** to a **destination** city,
  the owner's or another player's.
- **Domestic** route: the destination's owner is the route's owner. **Foreign**: any other.
- **Caravan**: one of the two units that carry a route. On a water plot it is drawn as a merchant
  ship; it is the same unit.
- **Cargo**: one copy of a resource of the owner, carried by one caravan of a foreign route.
- **Open** / **closed**: whether the route runs this turn (3.4).
- **Luxury**: a resource with happiness or health. **Strategic**: every other resource, mana
  included.

## 3. Routes

### 3.1 How many

- A player's routes are limited to `Player::trade_routes` (`INITIAL_TRADE_ROUTES`, now 2
  **(default)**, plus 1 for each tech and civic that has `trade_routes`) plus the game's
  `trade_routes` (the votes). Today that is Currency, Trade, and the Foreign Trade civic, +1 each.
  `coastal_trade_routes` (Foreign Trade +1, the Great Lighthouse +2) add routes that only a coastal
  city can be the origin of.
- A city is the origin of at most 1 route plus its `extra_trade_routes` (the buildings that have
  `trade_routes`). It is the destination of any number.
- `MAX_TRADE_ROUTES` is removed. With today's data a civilization has 2 to about 6 routes.
- An outpost (docs/NAVAL.md, 9.2) is neither origin nor destination **(default)**.

### 3.2 Establishing

- The **Caravan** (`UNIT_CARAVAN`, cost 60, unlocked at Cartography) is trained in any city. It is
  not an army unit, costs no upkeep and counts for no military total.
- Standing in a city of its owner that can be an origin, with a route free under 3.1, it takes
  the order **Establish route**: a destination and, for a foreign route, each caravan's cargo
  (section 5). The destinations offered are the cities that pass 3.3.
- The Caravan then travels to the destination by itself. The route exists from the order (its
  slot is used); it starts to pay when the Caravan arrives. On arrival the second caravan forms
  in the origin city, free, and both shuttle between the two cities from then on.
- A Caravan killed before it arrives re-forms as any caravan does (4.3): the route is not lost.

### 3.3 Which destinations

A city other than the origin, revealed to the owner, that is not an outpost, where:

- foreign: `player_can_have_trade_routes_with` holds both ways (open borders, a vassal or its
  master; not at war; neither side under a no-foreign-trade civic, which spares
  teammates, vassals, and masters);
- a path exists (3.5);
- no route of the owner already links the two cities, in either direction.

### 3.4 Open and closed

A route is **closed** while its destination fails 3.3 (war, open borders ended, no path, the
civic), and **open** otherwise. It is checked at the start of its owner's turn and when war is
declared.

- Closed: it pays nothing and delivers no cargo. Its caravans are removed from the map and wait
  in the origin city. Its growth (6.2) is kept, except that war between the two owners sets it
  to 0.
- Open again: the caravans leave the origin on the owner's next turn. Nothing is rebuilt.
- **Seizure.** When war starts between the owners of a route's two ends, each caravan of it
  standing on a plot owned by the enemy is lost to that enemy as if raided (4.3).
- A route **ends** (its slot is free, its caravans are gone) only when its owner dissolves it,
  its origin leaves its owner's hands, or its destination is destroyed. A destination that
  changes owner keeps the route, open or closed by 3.3 with the new owner **(default)**.

### 3.5 The path

`Game::route_path(owner, origin, destination)` is a pure search of the route's own, not the units'
path finder: the cheapest path from the origin's
plot to the destination's, 8 directions, by plot entered:

| Plot | Cost |
|---|---|
| land with a route (a road, anyone's) | `CARAVAN_COST_ROAD` (3) |
| other land | `CARAVAN_COST_LAND` (6) |
| water | `CARAVAN_COST_WATER` (4) |

- It may enter: passable land that is unowned, the owner's team's, or a team's whose borders the
  owner may enter (a friend's or open borders; never the land of a team it is at war with, the
  barbarians' included: a route whose only way crosses it has no path and is closed); passable water in the owner's team's sea range (docs/NAVAL.md, 3.1) whose sea
  is not closed to the owner's team (4.3 there; water with no sea counts as open); the
  destination city and any city of a team whose land it may enter. Never a city of a team whose
  land it may not enter, and no diagonal step the rules refuse a ship (between two land plots).
- Ties: the lower cost, then the fewer plots, then the lower index of the plot it is entered from.
- It ignores units. It is traced when the route is established, every `TRADE_RETRACE_TURNS` (5)
  turns after, and at once when its stored path can no longer be walked (and at each turn start
  of a closed route whose other tests pass, and at a war declaration); it is stored (`Route::path`)
  and its number of plots, the origin's left out, is the route's **length**.

## 4. Caravans

### 4.1 Movement

- A caravan moves by the route's rule, not by movement points: at the end of each turn of its
  owner it steps along the route's path toward the city it is bound for, spending
  `CARAVAN_MOVE` (12) a turn on the path's costs (3.5): 4 plots of road, 2 of open land, 3 of
  water **(default)**. A step that costs more than what is left of the turn's 12 waits for the
  next turn. Entering the city it is bound for ends its turn; the next turn it is bound for the
  other city.
- A caravan off the path (the path changed under it) goes to the nearest plot of the new path by
  the same search, then on.
- It does not step onto a plot it could enter only by attacking (a unit its owner is at war
  with): it waits.
- On water it is not in boats (docs/NAVAL.md, 3.2 and the attrition of 3.1 do not apply): it keeps
  its guard **(default)**. A patrol intercepts it as any mover (4.4, point 4 there).
- It takes no orders, cannot attack, fortify or be loaded on a ship, never waits for
  orders, and cannot be deleted (dissolving the route removes it).
- The second caravan forms in the origin when the first reaches the destination, so the two
  travel in opposite phase.

### 4.2 The guard

The Caravan has a stat sheet of its own (HP 60, Defense 30, Magic Defense 30, no Attack; it only
defends). Its guard grows with what
its owner can field: at each start of its owner's turn it holds the promotions
`PROMOTION_CARAVAN_GUARD_2` to `_4` up to the highest tier (`UnitInfo::tier`) of an army unit its
route's origin city can train **(default)**; each adds 10 Defense, 10 Magic Defense and a third
to its HP. It gains no experience and takes no other promotion.

On land an attack on its plot is a formation battle (docs/ENGAGEMENTS.md) in which it stands as
a loose squad, beside whatever else defends the plot; on water it fights the duel, behind any
warship on its plot by the best-defender rule. It heals as a unit does.

### 4.3 Raids

- **Who may attack.** A caravan is a unit of its owner: attacking it needs war with that owner,
  and the attack declares it where the rules let an attack declare war. A unit of hidden
  nationality attacks it without war, as it attacks any unit. The barbarians and animals attack
  it as they attack any unit. A patrol intercepts it at sea (docs/NAVAL.md, 4.4, point 4).
- **Killed.** The killer's owner gains **plunder**: `TRADE_PLUNDER_TURNS` (10) times what that
  caravan paid its owner last turn, cargo included (new gold; the barbarians gain nothing). The
  route's growth is halved. The caravan is gone, and with it its half of the pay and its cargo's
  delivery.
- **Re-forming.** After `CARAVAN_REFORM_TURNS` (10) turns of its owner the caravan forms again in
  the origin city, free, with the cargo it had. With both caravans dead the route pays nothing
  until the first re-forms.
- A caravan is never captured.

### 4.4 Escort

1. **The target.** `EscortTarget::Caravan(route, slot)`: a caravan slot of a route of the escort's
   owner. A fleet or a land army of the route's owner may take `Station::Escort` of it; it is the
   only Escort a land army takes. The target is the slot, not the unit: while the caravan is dead
   or waits in the origin (the route closed) the escort waits where it is, asleep, and follows
   again when the caravan forms. The order ends when the route ends, when its owner gives the
   escort a move order, or as any Escort ends.
2. **Following**, in the escort's own domain only (water for a fleet, land for an army): after
   each step the caravan completes onto a plot of that domain the escort moves to that plot if it
   can reach it this turn; at the end of its owner's turn, after the caravans move, an escort away
   from its caravan moves toward it within its domain (a fleet over water in range, an army over
   land by the rules' path, never in boats). While the caravan is on a plot of the other domain
   the escort waits where it is.
3. **Pace.** When a caravan about to step stands on the same plot as an escort of it in that
   plot's domain, and the next plot is of the same domain, it steps only if that escort can take
   the step too this turn (moves left, and it may enter); the escort then takes it with it. If it
   cannot, the caravan stops for the turn. A step into the other domain the caravan takes alone.
   An escort not on the caravan's plot does not slow it.
4. **Defence** needs no rule: the units on the caravan's plot defend it (a formation battle on land,
   the duel at sea behind the warships).
5. **Messages** when an escort order starts, when it waits because the caravan is lost or the route
   closed, and when it ends.

## 5. Cargo

Foreign routes only. Domestic routes carry none **(default)**.

- **Choosing.** At the Establish order each caravan is given no cargo or one resource of which the
  owner has a tradeable copy (`player_get_num_tradeable_bonuses`: its own, not imported) not
  already given to another caravan. The two caravans of a route carry different resources.
- **Fixed.** The cargo does not change afterwards, except by a **refit**: a second Caravan unit
  standing in the origin takes the order Refit route, sets both cargos again and is used up. The
  route keeps its growth.
- **Delivering.** A cargo is delivered on each turn its caravan is alive, its route is open and
  its owner has a copy to send (one not imported and not sent by another caravan). While
  delivered, the owner has one copy less (an export) and the recipient one more (an import to its
  capital's network), as a deal's resource. The copy the recipient gets cannot be traded on.
- **Not delivered** (the caravan dead, the route closed, the copy lost): the copy is back with
  its owner and the caravan carries nothing. It resumes by itself.
- **The premium.** A delivered cargo raises its caravan's pay by `TRADE_CARGO_PERCENT` (50). It
  raises it by `TRADE_CARGO_NEW_PERCENT` (150) instead while the recipient has no copy of that
  resource other than caravans' deliveries (its own and its deals' imports count as having it)
  and this cargo is, among the caravans delivering that resource to that recipient, the one of
  the oldest route (ties: the lower route id).
- The recipient pays nothing and decides nothing.

## 6. Pay

### 6.1 The route's pay

At the start of its owner's turn, for an open route, in hundredths:

`base = effective length x (origin population + destination population) x TRADE_PAY_PERCENT / 100`

The effective length counts the route's plots in full up to `TRADE_LENGTH_FULL`, at half (rounded
down) from there up to `TRADE_LENGTH_CAP`, and nothing beyond:
`min(L, FULL) + (min(L, CAP) - FULL) / 2` when L is above FULL (at most 16 with the defaults).
Then percent terms, summed:

| Term | Percent |
|---|---|
| foreign | `TRADE_FOREIGN_PERCENT` (+25) |
| foreign route to or from the Court of Silk | +100 |
| the path has a water plot | `OVERSEAS_TRADE_MODIFIER` (+25) |
| the origin's `trade_route_modifier` (buildings) | as the data |
| foreign: the origin's `foreign_trade_route_modifier` | as the data |
| growth (6.2) | 0 to `TRADE_GROWTH_MAX` (+50) |

Each living caravan carries half of the result, with its cargo's premium (section 5) on its half.

### 6.2 Growth

`Route::growth`, in percent: +`TRADE_GROWTH_PERCENT` (2) each turn of its owner on which the route
is open with both caravans alive, to `TRADE_GROWTH_MAX` (50). Halved when a caravan is killed.
Kept while closed; 0 after a war between the two owners.

An open foreign route with the Court of Silk grants the other city a House of Silk once it has
arrived, has a caravan and has reached 20% growth. Either player can own the route. The House
lasts while at least one route qualifies. See [Armageddon civilizations](ARMAGEDDON_CIVS.md)
for its benefits and the Court's Pattern Book.

### 6.3 Who is paid

- The owner: the sum of its caravans' pay enters the origin city as trade yield, as a trade
  route's profit does today (`city_set_trade_yield`: commerce, through the player's
  `trade_yield_modifier`) **(default)**.
- The destination city: `TRADE_DEST_PERCENT` (50) of the route's pay before cargo premiums, by
  the living caravans, the same way **(default)**. On a domestic route both cities are the
  owner's.
- A city's trade is the sum of these, in hundredths, rounded to the nearest whole.

## 7. What goes

- `city_update_trade_routes`, `City::trade_route`, the profit rules (`city_base_trade_profit`,
  `city_total_trade_modifier`, the population, capital and peace-turn terms) and their defines.
- Kept and re-read: the data keys `trade_routes`, `coastal_trade_routes`, `trade_route_modifier`,
  `foreign_trade_route_modifier`, `trade_yield_modifier` (3.1, 6.1); `City::trade_yield`.
- A blockade's "no sea trade" is 3.5: the path does not cross a sea closed to the owner.
- `crates/ffh-cppai` gets the minimal mechanical fix (CLAUDE.md).
- docs/PORTING.md, "Changes from FFH2", lists the change. Save format: `Game::routes` (a slab,
  `RouteId`), `Unit::route`.

## 8. What the AI does

A rules change is not gated on the AI (CLAUDE.md): it does something reasonable with each rule.

- **Establishing.** With a route free, a city that can be an origin trains a Caravan when the
  best destination's pay repays its cost within 30 turns. The destination: the highest pay among
  those whose path, as the AI knows the map, enters no land of a team it is at war with.
- **Cargo.** Luxuries it has a spare copy of, those the recipient lacks first. A strategic
  resource only to its vassal or master, or to a team at war with a team it is at war with. It
  never loads its only copy and never refits.
- **Raiding.** A unit already hunting (an army's hunt, a warship's attack) takes an enemy caravan
  in reach as a target at good odds. The barbarians do nothing new.
- **Guarding.** One more patrol need for its warships: a sea its routes pass through
  (`naval::patrol_target`).
- **Open borders.** The resources it receives from the other's caravans count in what open
  borders are worth to it.

- **Trading partners** (since 2026-12-28). Routes with a civilization are a reason to like it (`trade between us`),
  and raise the power edge a war of expansion on it needs, by the share of the AI's commerce they bring.

### As built (2026-11-22, the AI: `crates/ffh-ai/src/caravans.rs`; docs/AI.md, "Caravans")

- **Establishing**: a Caravan is asked for once a turn by the AI's own step (`caravans::turn`), on
  a plan turn: every 5 turns with a route free, every 10 with none, staggered by player id. One
  for each route free that no Caravan without a route or in training claims, each for the next best
  offer among the cities that can be an origin now (since 2026-12-25; before, one at a time and only
  with 2 cities). It must repay the Caravan's hammers within 30 turns (a hammer for a commerce), or
  15 beside another in training or out of an only city. An offer's worth is its
  owner's pay, plus the destination's share when the destination is ours, plus the premium of the
  cargo it would carry.
- **Where it is trained**: the Caravan is put first in the origin's queue (an empire order in a
  governed city). When the origin cannot train it, trains one already, is unsafe or holds a
  ritual in progress, the nearest city of its landmass within 5 plots that can trains it. It walks (over land, its own
  landmass, only to an origin it has a unit path to) and establishes there.
- **Not as section 8 says**: the destinations are those the rules' path allows (`route_offers`),
  and an offer whose path crosses a sea an enemy closes to it, or contests with at least its strength, as
  the AI sees it, is skipped.
- **Replacing** (not in section 8): with no route free, an offer worth twice our least-paying route
  gets a Caravan; standing in its origin it dissolves that route and establishes the new one in the
  same decision. A closed route counts what it paid open until 10 turns after it closed
  (`Route::closed_since`), 0 from then, and 0 at once when it closed for war with the
  destination's owner.
- **Cargo**: as section 8. Luxuries with a spare copy (never `only_copy`), the highest
  `premium_percent` first, the two caravans different; a strategic or mana resource only to a
  vassal, a master or a team at war with a civilization we are at war with, and only a spare. With no
  route free, a refit of a foreign route when it gains more than the best replacement (since 2026-12-27).
- **Raiding**: as section 8 (an enemy caravan is a hunt and warship target, its plunder in its
  value).
- **Guarding**: the seas of our open routes' paths are a guard need of `warships::guard` (there is no
  `naval::patrol_target`).
- **Open borders**: not the cargo's resources but the routes. Either of two reasons is one
  attitude step toward open borders, for the side deciding (offering, answering, keeping a deal):
  - a better route to one of their cities than our best domestic one (or our least-paying route,
    with none free);
  - a route of theirs into our cities that would pay our city at least 100 hundredths a turn.

  Both are estimated by plot distance. With the reason a deal is kept whatever the attitude, and
  open borders are offered again right after a peace.

## 9. What the player sees

Text is bare (CLAUDE.md, "Rules text and tooltips"). Screenshots of each go to the owner when
built (CLAUDE.md, "Show UI changes in a screenshot").

- **The Establish dialog**: one row per destination with its pay, length and what the path
  crosses (`Ithralia to Vallus (Lanun). 17 tiles. 14.2 per turn. Passes Bay of Lorda: contested.`);
  per caravan a cargo selector with the result (`Gems: Lanun has none. +150%.` /
  `Silk: Lanun has it. +50%.` / `Your only copy: your cities lose Gems.`); the routes left
  (`Routes: 2 of 3. This city: 1 of 1.`).
- **A Trade screen**: a map of the routes, the player's and others' into their cities, each a line
  with its pay (docs/HUMAN.md, "Trade"), and the card of the route picked on it: the cities, the reason when it is closed
  (`Closed: no open borders with Lanun.`), the pay with its length and terms as a calculation's
  tooltip, growth (`Growth: +24% of 50%`), each caravan (`On the road: tile 7 of 17.` / `Lost on turn 112 to
  the barbarians. Re-forms in 6 turns.`) and its cargo (`Gems: delivered. Premium +150%.` /
  `Gems: Lanun now has its own. +50%.`); Dissolve; for a route of another's, its pay to the
  player's city and what it brings.
- **On the map** (a Trade layer, on by itself with a caravan selected): each route of the player
  as a line along its path in its colour; the routes of others over the plots the player has
  revealed. A caravan's tooltip: `Caravan: Ithralia to Vallus. Cargo: Gems.
  Plunder: 84 gold.`
- **The attack preview** on a caravan: the plunder, and `Attacking declares war on Lanun.`
- **The city panel**: the route the city is the origin of and each route that ends in it, with
  its pay to this city.
- **Messages**, on the turn of the change, with the plot: a caravan lost (to whom, the growth
  left), re-formed, seized; a route closed or open again; a premium gained or ended; to the
  raider, the plunder.
- The help text of every tech, civic and building with one of the data keys of section 7 says
  what the key now does (`+1 route.` / `This city can be the origin of 1 more route.` /
  `+50% pay of the route from this city.`).

**As built (the client, 2026-11-21).** `crates/ffh-play`: `src/view/trade.rs` (the view's `trade`,
the units' `caravan`, the unit panel's lines, the city query's `routes`, the attack preview's
`plunder`, the Establish action, the `route_offers` query, the help lines), the commands
`establish_route` and `dissolve_route` (`command.rs`), the stages `trade-ready|trade-routes|
trade-closed|trade-raid` (`src/stage/trade.rs`), `tests/trade.rs`; `assets/app/trade.js` (the layer,
the dialog, the screen), `trade_map.js` and `trade_chart.js` (the screen's map and its geometry) and
`trade_view.js` (pure, `test/trade.test.mjs`); the keyword Route
(`keywords.jsonc`). Then (the same day) cargo, refit and escorts: the offers' `cargo` selectors
and `refits`, the command `refit_route`, each caravan's cargo line and escorts, others' routes'
`Brings:`, `army_station` with `escort_caravan` for a land army or a fleet, the Escort actions and
the Military screen's selectors, the escort's line and why it waits (derived in the view from the
route's slot), the plunder in the battle plan, a unit's `art` type (a caravan on water drawn with
the Galley's figure, on land with the Settler's: an alias in the sprite lookup; its own land
figure since 2026-11-24, section 13). The pay with the
chosen cargos is computed in the client (trade_view.js `cargoPay`) from the halves the view sends,
by the rule of `route_pay`. An attack on a plot holding another
player's caravan shows the plunder in the attack preview and the battle plan, and `Attacking
declares war` where it would (the client's notice); declaring war closes the foreign routes between
the two and seizes the caravans on the declarer's land.

## 10. Measures

**Measured before the numbers were set** (2026-11-21, origin/master b325e973; 12 AI games, seeds 1-12, 6 civilizations, standard map, 200 turns; a throwaway `ffh trade-measure`, not kept). Civilizations here stay small: a median of 3 cities at turn 200 (secession splits them: 6 become about 13 a game).

| | turn 100 | turn 150 | turn 200 |
|---|---|---|---|
| commerce a civilization, median | 18 | 23 | 32 |
| old trade routes' commerce, median (share of commerce) | 3 (14%) | 3 (11%) | 3 (9%) |
| old pay per filled slot | 1.00 | 1.02 | 1.05 |
| route limit of 3.1, median (above 2: samples) | 2 (0 of 76) | 2 (2 of 114) | 2 (39 of 160) |
| plot distance of own city pairs, median / p90 | 5 / 10 | 6 / 12 | 7 / 15 |
| plot distance of foreign pairs that may trade, median / p90 | 31 / 48 | 25 / 40 | 26 / 44 |
| civilizations with any foreign city they may trade with | 5 of 76 | 50 of 114 | 65 of 160 |
| team pairs with open borders | 3 of 204 | 34 of 499 | 51 of 994 |
| luxuries with a spare copy, mean a civilization | 0.14 | 0.39 | 0.49 |
| strategic and mana resources with a spare copy, mean | 0.02 | 0.03 | 0.05 |

What the numbers set:
- An old route paid 1 commerce, and a civilization's routes 3 together. A route that pays 1 is not worth a Caravan, so the new routes pay more than the old: `TRADE_PAY_PERCENT` 500 gives a route between two of a civilization's own cities 7 plots apart with 8 population between them 2.8 commerce a turn to the origin and 1.4 to the destination. Two such routes are about 8 commerce where the old routes gave 3.
- Foreign cities are four times as far as a civilization's own. With pay in proportion to length and the foreign term at +100 a foreign route paid 10 to 15 times a domestic one. So length counts in full to 8 plots and at half to 24 (`TRADE_LENGTH_FULL`, `TRADE_LENGTH_CAP`), and the foreign term is +25: a foreign route 30 plots long pays about 3 times the domestic route above before growth and cargo.
- Open borders are rare and late among the AIs (the first pair at a median of turn 119), so most AI routes are domestic until the AI is given a reason to open its borders (section 8).
- Spare copies are rare: a cargo is usually a civilization's only copy. The premium is not lowered.

**Measured with the AI of phase 1** (2026-11-21, branch `trade-ai`; the same 12 games: seeds
1-12, 6 civilizations, standard map, 200 turns; `ffh stats --at 50,100,150,200 --every 1` with
`FFH_TELEMETRY=1`, the trade fields of the snapshots). Civilizations alive at the checkpoint:

| | turn 50 | turn 100 | turn 150 | turn 200 |
|---|---|---|---|---|
| civilizations | 72 | 77 | 118 | 174 |
| routes a civilization, mean domestic / foreign | 0 / 0 | 0.82 / 0.06 | 0.82 / 0.30 | 0.97 / 0.56 |
| civilizations with a route | 0 | 47 | 79 | 130 |
| routes open / all | - | 68 / 68 | 122 / 132 | 232 / 266 |
| commerce a civilization, median (before: 18 / 23 / 32 at 100 / 150 / 200) | 12 | 19 | 27.5 | 37.5 |
| routes' trade a civilization, median (before: the old routes' 3 / 3 / 3) | 0 | 2 | 5 | 9.5 |
| routes' trade, share of all commerce | 0% | 16% | 25% | 35% |
| team pairs with open borders (before: 3 of 204, 34 of 499, 51 of 994) | 2 of 180 | 7 of 210 | 37 of 545 | 59 of 1196 |

(Commerce is the snapshots' `yield_commerce`, gross. Team pairs here are pairs of alive civilization
teams; the earlier count's rule is not known, so compare the shares: 5.1% before at turn 200, 4.9%
now.)

The first route of a game: turns 58 to 86, median 72. Routes established 357 (262 domestic, 95
foreign), 61 of them replacing a route. Caravans lost 151 in 27,000 caravan-turns in a route
(5.6 per 1000): to the barbarians and animals 69, to a civilization at war 51, to a killer not at
war (hidden nationality) 24, no killer 7; on the owner's land 69, foreign land 43, unowned 27,
water 12. Plunder 3,486 gold in 66 kills. Route-turns: open 14,578; closed for no open borders 629,
war 318, no path 209, the destination not revealed 161 (a captured destination is a new city the
owner has not seen yet).

**Measured with cargo and the AI's second build** (2026-11-22, branch `trade-ai`; the same 12
games and tools; first build's numbers in brackets):

| | turn 100 | turn 150 | turn 200 |
|---|---|---|---|
| routes a civilization, mean domestic / foreign | 0.89 / 0.15 (0.82 / 0.06) | 0.88 / 0.31 (0.82 / 0.30) | 0.96 / 0.45 (0.97 / 0.56) |
| civilizations with a route | 55 of 75 (47 of 77) | 76 of 115 (79 of 118) | 123 of 169 (130 of 174) |
| commerce a civilization, median | 21 (19) | 30 (27.5) | 37 (37.5) |
| routes' trade, median / share of commerce | 3 / 20% (2 / 16%) | 6 / 25% (5 / 25%) | 8 / 32% (9.5 / 35%) |
| team pairs with open borders | 3 of 198 (7 of 210) | 31 of 517 (37 of 545) | 60 of 1115 (59 of 1196) |

The first route of a game: median turn 61 (72). Routes established 304 (238 domestic, 66 foreign),
45 replacing one (357, 61). Cargos loaded 31, all luxuries (23 at the premium for a resource the
recipient lacks, 8 at the ordinary one); cargo-turns delivered 482, 362 of them at +150% and 120 at
+50%. Caravans lost 131 in 27,000 caravan-turns (4.8 per 1000): barbarians and animals 56, at war
52, hidden 16, no killer 7. Route-turns closed: no open borders 1,241, war 578, no path 246 (no
longer "not revealed"). Civilizations with two or more cities and no route at turn 200: 21 (22);
19 of them Houses (vassal players then), 9 born at turn 180 or later.

With the first build: routes a civilization by turn; caravans killed, by the killer's kind
(civilization at war, hidden nationality, barbarians, animals) and where (own land, foreign,
unowned, water); route-turns closed, by reason; the share of commerce from routes against today's.
If animals and barbarians kill most early caravans, the guard is too weak.

## 11. Defines (`rules_defines.jsonc`)

`INITIAL_TRADE_ROUTES` 2, `CARAVAN_MOVE` 12, `CARAVAN_COST_ROAD` 3, `CARAVAN_COST_LAND` 6,
`CARAVAN_COST_WATER` 4, `CARAVAN_REFORM_TURNS` 10,
`TRADE_PLUNDER_TURNS` 10, `TRADE_PAY_PERCENT` 500, `TRADE_LENGTH_FULL` 8, `TRADE_LENGTH_CAP` 24,
`TRADE_FOREIGN_PERCENT` 25, `TRADE_DEST_PERCENT` 50, `TRADE_GROWTH_PERCENT` 2,
`TRADE_GROWTH_MAX` 50, `TRADE_CARGO_PERCENT` 50, `TRADE_CARGO_NEW_PERCENT` 150,
`TRADE_MISSION_PERCENT` 25 (the Great Merchant's trade mission), `TRADE_RETRACE_TURNS` 5. Data:
`UNIT_CARAVAN`, `PROMOTION_CARAVAN_GUARD_2` to `_4`. Removed: `MAX_TRADE_ROUTES`, `THEIR_POPULATION_TRADE_PERCENT`,
`CAPITAL_TRADE_MODIFIER`, `FOREIGN_TRADE_MODIFIER`, `OUR_POPULATION_TRADE_MODIFIER` and its offset,
`TRADE_PROFIT_PERCENT`, `IGNORE_PLOT_GROUP_FOR_TRADE_ROUTES`, and
`FOREIGN_TRADE_FULL_CREDIT_PEACE_TURNS` (the peace-turn term's; its only reader went with it).

## 12. Phases

All three are built (2026-11-21).

1. **Routes and caravans**: sections 3, 4.1 to 4.3, 6 and 7, the AI's establishing and raiding,
   the dialog, the Trade screen and the lines on the map. The old trade routes go in this phase.
2. **Cargo**: section 5, its AI and its texts.
3. **Escort and guarding**: 4.4, the AI's patrol need.

## 13. Open

- **Animals** are not a problem as measured (section 10): the barbarians and animals together
  took 56 of the 131 caravans lost in 12 games, 4.8 lost per 1000 caravan-turns in all.
- **Trade's share of commerce.** A civilization's routes give about a third of its commerce at
  turn 200 (the old routes: a tenth), and commerce is about a sixth higher. `TRADE_PAY_PERCENT`
  is the number to lower if that is too much.
- **Open borders.** Foreign routes need them, and between AIs they are rare: the item needs
  Cartography, a rule outside trade, left as it is. (Measured while Houses were vassal players that
  could not sign them; those were removed on 2026-11-21, and the Houses that followed, with no
  borders or routes of their own, on 2026-11-28.)
- **Art.** Status 2026-12-10: the Caravan has its own figure on land since 2026-11-24
  (`unit_caravan.png`, commit `fe06219f`; the Settler's is its fallback alias); on water it is
  still drawn with the Galley's (`view/trade.rs`, `unit_art`).
- **Strategic resources as quantities** (docs/DECKS.md, "Stockpiles"): caravans would carry the
  amounts. A later system; resources stay on or off here.

## 14. As built (2026-11-21, phase 1's rules)

Where the code is:

- `crates/ffh-core/src/trade/`: `mod.rs` (the types: `Route`, `CaravanSlot`, `Leg`,
  `RouteRefusal` with `text` and `key`, `RouteOffer`, `RoutePay`; what a caravan is:
  `caravan_unit_type`, `unit_is_caravan`, `unit_in_route`, `group_has_route_caravan`; the limits:
  `player_route_limit`, `player_coastal_route_extra`, `player_routes_used`, `player_routes`,
  `city_origin_limit`, `city_origin_used`, `city_origin_refusal`, `city_is_route_coastal`,
  `city_routes_from`, `city_routes_into`; establishing: `unit_can_establish_route`,
  `unit_establish_origin_refusal`, `unit_establish_refusal`, `unit_establish_route`; the guard:
  `route_guard_tier`), `path.rs` (`plot_route_cost`, `route_path`, `route_path_seas`,
  `route_destination_refusal`, `route_offers`: one Dijkstra with the tie rule of 3.5), `pay.rs` (`route_effective_length`, `route_pay_percent`,
  `route_pay_total_x100`, `route_pay`, `city_route_trade_x100`, `city_route_trade_yield`,
  `trade_refresh_pay`, `trade_stale`, `trade_mission_profit`), `caravans.rs` (`route_caravan_lost`,
  `route_dissolve`, `routes_on_war`, `player_update_routes`, `player_move_caravans`, and the hooks
  `unit_route_killed`, `routes_on_city_gone`, `routes_city_changed_hands`).
- The turn: `player_update_routes` at the owner's turn start, after `player_update_lanes`
  (`player_do_turn_units`); `player_move_caravans` at its turn end, after `player_fleet_stations`
  (`player_do_turn`, before its gold and its cities' turn: a first arrival pays that same turn).
  War: `routes_on_war` in `team_declare_war` right after `at_war` is set (before units are bumped),
  and in the crusade Host's war. Cities: `city_kill` (through `city_kill_as`, whose
  `changing_hands` `player_acquire_city` sets) and `player_acquire_city` (the routes into a captured
  or traded city go to its new id). Kills: `unit_kill`, before the delayed death.
- The pay refresh runs from `city_set_population` (when a route touches the city), the origin's two
  modifier changers, `player_change_trade_yield_modifier`, and every change of a route's state
  (section 17: it visits the routes' cities only). The
  harness (`ffh_harness::check`) checks `trade_unsound`: every city's trade yield and every
  route's stored pay equal a fresh computation, and routes and caravan units refer to each other
  (`trade_stale`, which the tests check after a refresh, without the cargo's lag: section 9).
- The exemptions of a caravan in a route (`Unit::route`): `unit_in_boats_at` (never in boats: the
  duel's strength, attrition, the no-heal, the boats' limits), `unit_can_defend` (it defends on
  water), `plot_verify_unit_valid_plot` (never bumped), `unit_is_immune_to_capture`,
  `unit_can_load_unit`, `group_can_start_mission`, `unit_can_do_command` (delete included),
  `group_ready_to_move` (never waiting for orders: the AI and the client skip it),
  `unit_can_join_group_opt` (it travels alone). Any Caravan: free of unit upkeep
  (`player_calculate_unit_cost_breakdown`, counted as the summons are), not an army unit
  (`unit_type_is_army_unit` names it), not brought back by Resurrection (`unit_fallen_record`).
- Data: `UNIT_CARAVAN` / `UNITCLASS_CARAVAN` (`units.jsonc`, `unit_classes.jsonc`; the barbarians
  cannot train it; `no_experience`; the Settler's art by `manifest.txt`), `PROMOTION_CARAVAN_GUARD_2`
  to `_4` (`promotions.jsonc`), the defines of section 11 in `rules_defines.jsonc`;
  `INITIAL_TRADE_ROUTES` changed in place in `global_defines.jsonc`. Save format 63: `Game::routes`,
  `Unit::route`; no `City::trade_route`, `trade_cities`.
- Telemetry counts (`tel_trade`): `trade_route` (domestic / foreign), `trade_caravan_lost_by`
  (war / hidden / barbarians / other), `trade_caravan_lost_at` (own / foreign / unowned / water /
  other), `trade_route_turn` (open, or the closing reason's key), `trade_plunder` (gold).
- Tests: `crates/ffh-core/tests/trade.rs`.

Choices made where this spec was silent (each open to change):

- **Entering land** (3.5): "a team whose borders the owner may enter" is its own, a friend's (a
  vassal or master) or one with open borders; never one it is at war with or the barbarians'
  (the coordinator's decision, 2026-11-21: a path through an enemy's corner would feed that enemy
  caravans for the whole war). Unowned land is entered. A city on the
  path other than the destination is passed only when its team is its own, a friend's or open
  borders (never at war, never the barbarians'): entering it would be an attack. The destination
  city is entered even where its land could not be. A city plot costs as land, a road where it has
  one.
- **The first caravan** is the unit that took the order; it is bound for the destination. A
  caravan formed meanwhile (the second, on arrival) moves from the next turn end. A caravan that
  re-forms, or forms when its route opens again, is bound for the destination. Entering the city it
  is bound for ends its move for the turn; it is bound for the other city at once.
- **Off the path** (4.1): the rejoin is the route search to the nearest plot of the stored path,
  then the path toward the city it is bound for.
- **Waiting**: before each step the plot's cost is taken again (a sea closed meanwhile stops it)
  and the step waits on any unit at war with the owner's team there (`unit_is_enemy`, seen or not:
  animals and the barbarians included).
- **The move** is `group_move` with the caravan as its forced unit (the rules' step: sight,
  entering a city, the sea patrols' interception, escorts); its movement points are restored after
  each step and its group is set asleep.
- **Closed** (3.4): the caravans are removed without a killer (through `unit_kill`, under the
  telemetry cause `trade`); the slots keep their re-form timers,
  which count down whether the route is open or not; the caravans form when it is open again. At a
  war declaration every route of both sides' players is checked (a path through a third party's
  land can change too).
- **War between the ends**: growth 0, at the declaration and at each turn start while the reason is
  war. Seizure takes each caravan on a plot owned by a player of the enemy team, credited to that
  plot's owner (plunder by 4.3).
- **A captured destination** keeps its route (moved to the new city's id); its caravans standing in
  the city at that moment go back to wait in the origin. A destination razed or destroyed ends it;
  an origin captured, traded or destroyed ends it.
- **Pay** (6.1): the route's whole pay in hundredths, then split: the first caravan gets the
  remainder of an odd total. The destination's share is `TRADE_DEST_PERCENT` of each living
  caravan's half. A city adds every route it is the origin or destination of and rounds once.
  "The path has a water plot" reads the stored path. Nothing is paid before the first arrival or
  while closed. A route's stored pay (`CaravanSlot::pay_x100`, `Route::dest_pay_x100`) is the pay
  as of the last refresh, which equals the pay now.
- **Growth** rises at the owner's turn start after the caravans that may form there have formed.
- **Plunder** is the caravan's stored pay times `TRADE_PLUNDER_TURNS`, rounded to the nearest gold.
  The barbarians and a death with no killer gain none. Killer kinds: no killer is `other`; the
  barbarian player is `barbarians` (animals included: the rules receive only the killing player,
  not the unit); a killer at war with the owner is `war`; any other is `hidden`.
- **The guard** (4.2): the highest `tier` of a unit type that is an army unit the origin can train
  now (`city_can_train`), set when a caravan forms and at each turn start. Each guard promotion is
  DEF +10, MDEF +10 and HP +33% (percents sum: x1.33, x1.66, x1.99).
- **Limits** (3.1): routes from inland cities are limited to the base limit; all routes to the base
  limit plus `coastal_trade_routes`. Coastal is Civ4's (`city_is_coastal`, the ocean's minimum
  size). The building key `global_trade_routes` raises `Player::trade_routes` as before.
- **Refusals**: a foreign destination's refusal names the war, else a no-foreign-trade civic (when
  open borders or free trade hold), else no open borders. The cargo refusals: section 15.
- **The Great Merchant's trade mission** (`unit_get_trade_gold`) read the old profit of a route
  from the city to the capital. It now reads one caravan's pay of a route from the city (its
  owner's) to the capital at growth 0, the plot distance as its length, times
  `TRADE_MISSION_PERCENT` (25) / 100, rounded (`trade_mission_profit`), times the unit's
  `trade_multiplier`: about FFH2's gold.
- **Disorder and plunder**: Civ4's trade routes stopped in a city in disorder or plundered; routes do
  not (`City::plundered` stays, unread by trade).

## 15. As built: cargo (2026-11-21, phase 2's rules)

Where the code is: `crates/ffh-core/src/trade/cargo.rs` (`CargoState` with `text`, `CargoClass`,
`CargoOption`, `CargoView`; `bonus_cargo_class`, `player_cargo_copies`,
`player_has_bonus_apart_from_caravans`, `route_cargo_options`, `route_cargo_refusal`,
`route_slot_cargo`, `unit_refit_refusal`, `unit_refit_route`; the crate's `cargo_fresh`,
`cargo_refresh`, `cargo_undo_route`, `cargo_stale`, `cargo_telemetry`). State: `CaravanSlot::delivering`
(the recipient and the resource as applied: one `player_change_bonus_export` of the owner, one
`player_change_bonus_import` of the recipient, as a deal's resource) and `CaravanSlot::premium`.
Save format 64. `RouteRefusal` gains `CargoDomestic`, `CargoNoCopy(bonus)`, `CargoSame`,
`NotInOrigin`, `RouteGone`; `CargoNotBuilt` is kept and no longer returned.

- **The fresh computation** (`cargo_fresh`): the slots that could deliver (a cargo, the caravan
  alive, the route open, arrived and foreign) claim their owner's copies in priority order (the
  older `Route::established`, the lower route id, the lower slot). The owner's copies are its
  tradeable copies (`player_get_num_tradeable_bonuses`: not imported) with every copy its caravans
  export now added back, so the count does not depend on its own result. The premium: per recipient
  and resource, the first delivering slot by the same order gets `TRADE_CARGO_NEW_PERCENT` when the
  recipient has no copy apart from caravans (its available copies, less the caravans' imports into
  it, plus its own caravans' exports), every other delivering slot `TRADE_CARGO_PERCENT`.
- **Applying** (`cargo_refresh`, the first step of `trade_refresh_pay`): each slot's difference from
  the stored state is applied (the old export and import undone from the stored recipient, the new
  ones done), so a destination that changes hands moves the import to its new owner. A route that
  ends undoes its slots first. `trade_stale` compares the stored state with a fresh
  computation: they agree right after a refresh.
- **When it runs**: wherever `trade_refresh_pay` runs (every route event, a population or modifier
  change), at every player's turn start and turn end, at the end of the game turn, when a deal is
  made or cancelled, and when a capital changes. A resource gained or lost by any other way during
  a turn (an improvement built or destroyed, a network cut) reaches the caravans at the end of that
  player's turn at the latest. The plot group's own recount (`plot_update_plot_group_bonus`) does
  not call it: it runs in remove-and-add pairs, and a change of an export between them would
  corrupt the counts. So between refreshes a caravan may deliver what a fresh computation would
  not, or at the other premium (a worker finishes a road at its owner's turn start, after that
  turn's refresh). The harness, which looks at any moment of a turn, checks what no resource
  count explains (`trade_unsound`, `cargo_unsound`): a slot that cannot deliver whatever its
  owner's copies delivers nothing; a delivery is of the slot's cargo, to the destination's owner,
  at one of the two premiums; no premium without a delivery; one slot at most holds the
  new-resource premium for a recipient and a resource.
- **Pay**: a delivering slot's half is multiplied by (100 + its premium) / 100; the destination's
  share is taken before (6.3). Plunder reads the stored pay, premium included.
- **Choosing and refusals**: a cargo on a domestic route is refused (`CargoDomestic`); the same
  resource on both caravans (`CargoSame`); a resource with no free copy (`CargoNoCopy`): the
  owner's copies less the slots of its other routes that carry it, delivering or not (each copy is
  on one caravan). A refit counts its own route's slots as free.
- **Refit**: a Caravan in no route in the origin city of a route of its owner; both cargos are set
  (a dead caravan's slot too), the unit is removed with no killer (telemetry cause `trade`), growth
  is kept.
- **Options** (`route_cargo_options`): per resource with a free copy, its class (luxury: happiness
  or health above 0; mana; else strategic), its free copies, `only_copy` (the owner's available
  copies, its own route's export added back for a refit, less one, is 0 or less) and the premium it
  would earn now (the new route counts as the youngest).
- **The view** (`route_slot_cargo`): the cargo, its state (`Delivering`, or why not: caravan lost,
  route closed, not arrived, domestic, no copy to send) and its premium.
- **Messages** to the owner, bare: `Gems: delivery stopped. Caravan lost.` /
  `Gems: delivered to Lanun. Premium +150%.` / `Lanun now has Gems. Premium +50%.` /
  `Gems to Lanun: premium +150%.` / `Route Ithralia to Vallus refitted.`
- **Telemetry** at the owner's turn start: `trade_cargo_turn` by class (luxury / strategic / mana),
  `trade_premium_turn` by level (`new` / `cargo`; the sum is the percents).
- **An existing route's destination** is not refused as unrevealed at its checks (a city that
  changes hands is a new city its owner may not have seen): `NotRevealed` applies at establishing
  only.

## 16. As built: escorts (2026-11-21, phase 3's rules)

Where the code is: `crates/ffh-core/src/army/fleet.rs`: `EscortTarget::Caravan(RouteId, u8)`;
`escort_target_plot` (the slot's living caravan's plot, `None` while dead or waiting) and
`escort_target_name` (`Caravan: Ithralia to Vallus (1)`); `army_set_station` (a land army may take
this Escort and no other; the route must be its owner's and the slot 0 or 1);
`army_escort_caravans`, `route_slot_escorts`; `caravan_escort_step`, `player_caravan_escorts` (the
end-of-turn step, called right after `player_move_caravans` in `player_do_turn`; the fleets' own
`player_fleet_stations` skips these escorts); `caravan_held_by_escort` (the pace rule, read before
each caravan step in `player_move_caravans`); `group_escort_step` (now called by `group_move` on
every plot; on land only for players with an escort of a caravan); the messages
(`caravan_escort_ended`, `caravan_escorts_wait`, `caravan_escorts_route_ended`, called from
`route_caravan_lost`, `route_close`, `route_end` and `group_order_ends_station`). Save format 65. The
harness accepts this Escort for a land army and checks that its route is its owner's.

Choices made where this section was silent (each open to change):

- **Joining** this turn uses the existing follow (`fleet_follow`: a path of one turn), now with
  every step onto a plot of the target's domain. **Moving toward** the caravan walks the rules' path
  (`MOVE_SEA_RANGE` for a fleet) step by step with the moves left, stopping before a step onto the
  other domain; the order queues no mission.
- **"Can take the step"** for the pace rule: every unit of the escort's group has moves left, the
  group may enter the plot (`group_can_move_into`) and is not busy.
- **Defence**: the units of the plot stand in squads (docs/ENGAGEMENTS.md, "Squads"); one squad
  defends a battle, chosen as the best for the defender, the rest are its reserve. The caravan,
  loose, keeps a squad of its own, so an escorting army usually fights in its place (the test sees
  the army's unit fight and the caravan stand in reserve).
- **Messages**, with the group's own name: `1st Group escorts Caravan: A to B (1).` / `1st Group
  waits: Caravan: A to B (1): caravan lost.` (or `route closed.`) / `1st Group: escort of Caravan: A
  to B (1) ended: a move order.` (or `the route ended`). A land group is a Group until it is formed
  into an army under Military State.
- Existing escorts (a fleet's of an army or a group) play as before: they follow on water only.

## 17. As built: the cost of routes (2026-11-21)

The first games with the AI's routes (12 games, 200 turns, about 250 routes alive at turn 200)
spent about 2.5 ms a game turn in `player_update_routes`, on a turn of about 23 ms: one
`route_path` a route a turn, its tie rule comparing whole paths. Changed, with nothing a player
would notice:

- **The tie rule** (3.5) is constant-time: among equal cost and plots, the label entered from the
  lower plot index wins. Paths may differ in shape from the earlier rule's.
- **Retracing** (3.5): `route_check_turn` at the owner's turn start runs the cheap tests of 3.3
  first; an open route keeps its stored path while `route_path_valid` holds (every step of it
  passes `route_step_cost`, the destination city's case included), except on its retrace turn
  (`route_retrace_turn`: every `TRADE_RETRACE_TURNS` (5) turns from `Route::established`). A closed
  route whose cheap tests pass is traced at each turn start (only the path can be the reason). A
  war declaration re-checks with a fresh trace (`routes_on_war`, as before). A caravan off the path
  rejoins as before.
- **The pay refresh** (`trade_refresh_pay`) sums each city's route trade in one pass over the routes
  and sets only the routes' cities; `route_end` sets its two cities afterwards (so a city whose
  last route ended is cleared). `trade_stale` still checks every city.
- **`Route::closed_since`**: the game turn the route last went from open to closed (-1 while open),
  set by `route_close` and when a route is first marked closed at a turn start, cleared when it
  opens. Save format 66.
- **An instrument** (not game state): `ffh_core::trade::route_path_calls()` and
  `route_search_calls()` count, per thread, the `route_path` calls and every route search;
  `FFH_ROUTE_PATHS=A,B ffh autoplay ...` prints them a turn over turns A to B.
