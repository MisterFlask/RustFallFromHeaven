# The sea: range, boats, control, fleets, far shores

**Status: built (the spec of 2026-11-10, in four phases, the rules, the AI, and the client).** What is
left out or not built is said where it applies. **Where the code is:** phase 1
(section 3) built in the rules (`crates/ffh-core/src/naval.rs`, the boats rules in the unit code,
tests in `crates/ffh-core/tests/naval.rs`)
with the AI minimum of section 8's first two bullets (`crates/ffh-ai/src/naval.rs`); the client's
phase 1 parts of section 10 in `crates/ffh-play` (`view/sea.rs`, `app/sea.js`; docs/HUMAN.md);
phase 2 (sections 4 and 5) built in the rules (`crates/ffh-core/src/seas.rs`, lanes in `naval.rs`,
shore fire in `crates/ffh-core/src/engagement/shore.rs`, tests in `crates/ffh-core/tests/seas.rs`)
with section 8's Patrol bullet and the transports' range test; its client in `crates/ffh-play`
(`view/seas.rs`, `app/seas.js`, `app/sea.js`; docs/HUMAN.md); phase 3 (section 7, fleets) built in
the rules (`crates/ffh-core/src/army/fleet.rs`), the AI (`crates/ffh-ai/src/warships.rs` gives the
standing orders) and the client (the Military screen's Fleets section), tests in
`crates/ffh-core/tests/fleets.rs`; phase 4 (section 9, outposts) in `crates/ffh-core/src/outposts.rs`.
This game's own rules, not FFH2's (the owner's direction, 2026-11-10: the naval game inherited from
Civ4 is irrelevant and there are no colonial adventures). Marked **(default)**: a value or rule chosen
for a point the owner left open, open to change when it plays badly.

Not built, on purpose: boarding and capture, and a formation battle at sea (the owner, 2026-11-10:
"ignore boarding for now"; without boarding and a roster with roles a sea formation battle is a
strength comparison). Naval combat stays the duel. Also not built: beachheads and native states.

## 1. Why

In Civ4 a fleet can only sink other fleets, a land power can ignore the sea, ships can go
anywhere so there is nothing to hold, and nothing overseas is worth the trip. The rules below give
the sea three things:

- **a shape**: ships and boats operate within range of a port, so ports and island chains matter;
- **a say in the land war**: a blockade closes a port city to a siege's relief, an army fed from
  the sea is fed only while the water is held, ships fire into battles on the coast, and every
  army can cross water, slowly and helplessly, so a warship has prey and an invasion needs escort;
- **a pull**: landmasses nobody starts on hold goods no start landmass has, taken cheaply by
  outposts whose goods come home along a lane a raider can sit on.

## 2. Words

- **Warship**: a sea unit (`DOMAIN_SEA`) with a strength, not an animal (the Sea Serpent, the
  Giant Tortoise, the Kraken and the Leviathan are not warships).
- **Port** of a team: a city next to a water plot. A port serves the water areas it touches. A
  team's ports are the ports of its own players, of its vassals and its master, and of teams it
  has open borders with (not while at war with them). A starved outpost (section 9) is no port.
- **Sea**: a named stretch of water, cut out when the map is made (4.1). Every rule about who
  holds the water is counted per sea (4.3).
- **Lane**: a fixed line over water from a plot to a home port (section 5). It does not bend
  around enemies: it is **cut** while it passes through a sea closed to its owner.

## 3. Phase 1: range, boats, wear -- status: built (the client: docs/HUMAN.md, the Sea layer)

### 3.1 Operating range

- **The range field.** For each team and water plot: the fewest steps over water (8 directions,
  through passable water plots of one water area) from a water plot next to one of the team's
  ports; a plot next to a port is at 1. A plot is **in range** when that number is at most the
  team's range: `SEA_RANGE` (8) plus the `sea_range_change` of each tech the team knows (Optics +4,
  Astronomy +4) **(default)**. A lake's plots count like any water.
- **No ocean ban.** The Galley and the Trireme lose `terrain_impassables: TERRAIN_OCEAN`. Range
  replaces it.
- **Out of range.** At the start of its owner's turn a sea unit or a land unit in boats (3.2)
  standing on a water plot out of range loses `SEA_ATTRITION_PERCENT` (15) of its full HP, and it
  does not heal that turn. This kills **(default)**. A unit carried by a ship takes no attrition
  of its own. Message on the first turn out of range and when a unit is lost.
- **Exempt**: the barbarians, animals, and a player whose team has no city (range is not traced
  at all).
- The field is derived state: it is computed from the map, never saved, and may be cached as long
  as the cache cannot change a game's course (a cache rebuilt when ports, open borders, vassalage,
  war or techs change; or recomputed at need).

### 3.2 Boats: land units cross water

Once a team knows **Sailing**, its land units, including settlers and heroes, can enter water
**in boats** without building a transport (since 2026-12-19; until then no technology was needed).
Each step in boats requires Sailing, the unit's own team's: a crusade's Host has no technologies, so
its units take no boats (docs/CRUSADE.md). A unit already
at sea in an older save can still land. Boarding a ship, flying, water walking, Causeways and
Ferries follow their own rules.

- A land unit on a water plot that is not cargo of a ship is in boats. A unit that steps onto a
  water plot where a ship of its owner has room for it is loaded as before; otherwise it is in
  boats.
- **Moves.** Entering a water plot, from land or water, ends the unit's moves for the turn, and a
  unit in boats enters at most `EMBARKED_MOVES` (1) water plot a turn, plus its civilization's
  `embarked_moves_change` (the Lanun +1: two water plots a turn) **(default)**. Stepping from
  water onto land ends its moves.
- **Strength.** A unit in boats defends with strength `EMBARKED_STRENGTH` (1), with no modifier of
  any kind (no promotions, terrain, fortification, first strikes or withdrawal). A fight on a
  water plot is the duel, as naval combat is.
- **It cannot attack.** A unit in boats cannot enter a plot that holds an enemy unit or an enemy
  city, on water or on land, and a land unit on land cannot attack onto a water plot. It lands on
  an empty plot (or a friendly one) and fights from there.
- **It does nothing else.** In boats a unit does not heal, fortify, cast, build, found
  or use any other action; it can move, wait or be deleted. Its sight is 1 plot.
- **Where.** Any passable water plot. Out of range it takes attrition (3.1).
- **Who defends.** Civ4's best-defender rule already puts a warship before a unit of strength 1,
  so a ship on the same plot is the escort.
- **Barbarians and animals** never use boats.
- **Sea Ice** (the Illians' Frozen Passage) is water that land units cross on foot and no ship
  enters. A ship clears it with the order **Break ice**, offered when Sea Ice is adjacent: a plot
  with no unit on it, or the ship's own plot when it is alone there. The ship is held 2 turns and the
  plot then thaws. An order and not a spell (the owner's decision, 2026-12-17), it needs no movement
  points (`unit_break_ice`, `crates/ffh-core/src/ffh/world_ritual_spells/illians.rs`).

### 3.3 Supply at sea (removed)

Supply lines were removed on 2026-11-29 (docs/SUPPLY.md). An army in boats out of range keeps the
attrition and the no-heal of 3.1 and 3.2 and nothing more: no Hunger, no Starvation.

### 3.4 Wear

A warship of a player (not the barbarians) counts the starts of its owner's turns it has spent
outside a city: `Unit::sea_turns`. A turn start in a city of a team whose ports are its team's
ports (section 2) sets it to 0. Above `SEA_WEAR_FREE_TURNS` (10) the ship's strength is lowered by
`SEA_WEAR_PERCENT` (5) per turn above, to at most `SEA_WEAR_MAX_PERCENT` (50), as one more modifier
in attack and defence. Message when wear starts.

### 3.5 As built (2026-11-10)

Where the code is:

- `crates/ffh-core/src/naval.rs`: the range field and its cache (`Game::plot_sea_range`,
  `plot_sea_port`, `plot_in_sea_range`, `team_sea_range`, `team_sea_exempt`, `team_is_port_team`,
  `city_is_port`), boats (`unit_can_use_boats`, `unit_needs_boats`, `unit_in_boats_at`,
  `unit_is_in_boats`, `unit_embarked_moves`, `unit_embarked_step_cost`), attrition and wear
  (`unit_sea_range_applies`, `unit_is_out_of_sea_range`, `unit_sea_no_heal_at`, `unit_is_warship`,
  `unit_sea_wear_percent`, `plot_is_home_port`, `player_update_sea`, called at the owner's turn
  start, before healing).
- The boats rules where the unit code decides: `unit_can_move_into` (entering water, no attack,
  no enemy plot or city), `plot_movement_cost` (the embarked step), `unit_can_defend` and the
  duel's strength terms (`duel_combat_terms`: strength 1, no modifier; the wear term
  `TermSource::SeaWear`), first strikes, defensive withdrawal and defensive strikes (none in
  boats), `unit_heal_rate` and `unit_do_turn` (no healing, no fortify turns), `unit_can_fortify`,
  `unit_can_cast`, `unit_can_found`, `unit_can_bombard`, `unit_can_range_strike`,
  `group_can_start_mission` and `unit_can_do_command` (the actions left), `unit_visibility_range`
  (sight 1), the captures in `unit_update_combat` and `unit_set_xy` (none in boats),
  `plot_verify_unit_valid_plot` (a unit in boats is not bumped off the water).
- The AI: `Game::path_ai_sea_blocked` (path.rs; the AI-side restriction of the path finder, with
  the flag `MOVE_BOATS`), `ffh-ai` `naval::sea_blocked`, `warships::to_port`, `naval::in_boats`,
  `walk_home_in_boats` (called from `stranded::go_home`).
- Save format 33: `Unit::sea_turns`, `Unit::sea_out_of_range` (the first-turn message).

Choices made where this spec was silent (each open to change):

- **Passable water** for the field: a water plot that is not impassable (terrain or feature). The
  field steps diagonally between two land plots (ships cannot; the field ignores it).
- **The cache.** The field is cached per team, checked on every read against the teams whose
  cities were its ports and the players' teams, and dropped when a city is added or deleted or a
  plot's type, terrain or feature changes. A read equals a fresh computation.
- **"A team with no city"**: no player of the team has a city (a vassal's or an ally's do not
  count).
- **The embarked step** costs the unit's full moves split `EMBARKED_MOVES` + the civilization's
  change ways, rounded up: one plot a turn ends its moves; the Lanun's first water plot from land
  costs half of them, not all (so they do cross two a turn). Landing ends the moves (Civ4's rule
  for a landing from a ship, which this keeps).
- **Loading**: stepping onto water where a ship of its *team* with room stands loads it (Civ4's
  loading), at one move, not the whole turn. A unit carried by a ship cannot unload onto open
  water (as in Civ4); it steps off onto a neighbouring water plot instead, into boats.
- **Sight 1** applies to every land unit standing on water that neither flies nor walks on water:
  in boats, carried, or on a Causeway (a unit's sight may not change while it stands still, or the
  plots' sight counts would not be undone; gaining or losing flight or water walking re-applies
  it).
- **What a unit in boats may do**: the missions move, move to a unit, skip, sleep and sentry; the
  commands wake, cancel, stop automation, delete, load, promote. No first strikes, no withdrawal,
  no defensive strike.
- **Capture**: a unit in boats is never captured (nor a land beast by Leviathan Harpoons); a non-combatant in boats (a settler) dies when an
  enemy takes its plot.
- **Wear**: a warship is a sea unit that can fight (`unit_can_fight`), not an animal; its count
  goes up at each of its owner's turn starts outside a port city of its team (a city of a team
  whose ports are its team's) and goes to 0 at one inside. Wear is a term of the duel's strength;
  engagements never include ships.
- **The AI** (section 8): the rules' path finder keeps an AI-controlled ship in range from leaving
  its range (one already out of range may cross any water to come back) and an AI land group off
  water it would be at sea on, unless the search carries `MOVE_BOATS` (then only water in range);
  `ffh-ai`'s reach flood does the same. A ship out of range, or a warship carrying nothing whose
  wear is above half its maximum, makes for the nearest port by the field. A stranded army walks
  home in boats when a path in boats over water in range reaches a city of ours and no enemy
  warship it sees is within 3 plots; a group of ours in boats goes on to the nearest city of ours
  it reaches in boats. An AI army also steps aboard a transport of ours at sea beside it (the rules
  now allow it). A settler with no site it can walk to and no ship in port crosses in boats with its
  escort (`expansion::settler_in_boats`; docs/AI.md, "Settling in boats"), and boards no ship it
  passes on the way (`unit_founds_over_water`). A field stack with no way by land to the war's target
  crosses to a city of ours on the target's landmass (`ffh-ai` `reserves::reinforce`; docs/AI.md,
  "Reserves"), and to a besieged city of ours across water (`reserves::relieve_far`). For a hostile shore see section 8.

### 3.6 The Rim: the current along the south edge (2026-12-25)

On a map that wraps east-west and not north-south, the water of the bottom row runs east
(`Game::plot_is_rim`, `Game::plot_is_rim_step`; derived from the map, not saved).

- A ship's step from one plot of the row to the next one east costs half a move. Every other step
  (west, or on or off the row) costs the usual, and so does every step of units in boats.
- The same step counts half in the range field of 3.1, the sum rounded up, so a port's range reaches
  about twice as far east along the row. The field is kept in half steps (`Game::sea_flood`); lanes
  (section 5) and an outpost's own range (9.3) follow it.
- Sea Ice or land in the row interrupts it.
- The path finder reads the cost, so the AI's ships use the current where it is the quicker way.
- The player sees it as streaks of foam running east on the HD-2D map, and as a line in the tile's
  tooltip (the plot query's `rim`).

## 4. Phase 2: named seas and who holds them -- status: built in the rules and the client (docs/HUMAN.md; 4.4 point 5 is phase 4's)

The owner's decision (2026-11-10): named seas. They replace this spec's first draft of zones
around each warship and of Civ4's blockade by range: the player reads one state per sea.

### 4.1 Seas (map generation)

After the map's water is final and before the starting plots: every water area of at least
`SEA_MIN_PLOTS` (6) plots is divided into seas; smaller water has no sea (`Plot::sea` is none
and no rule of this section applies there).

- An area gets `max(1, plots / SEA_TARGET_PLOTS (40))` seas (rounded to the nearest). Their seeds:
  the first a water plot of the area drawn by the map RNG, each next the plot farthest (steps
  over water, 8 directions) from every seed so far, ties to the lower plot index. Each plot
  belongs to the seed nearest over water, ties to the lower sea index.
- Each sea has a name drawn without repeats by the map RNG from `data/json/sea_names.jsonc` (at
  least 80 invented names: "Bay of ...", "The ... Narrows", "... Sea", "The ... Deep"; an area
  that is one sea and touches no map edge uses the names marked `lake`); when the list is
  exhausted, "Sea 81", ...
- Saved: `Plot::sea: Option<SeaId>`, `Map::seas` (name, plots). A plot that becomes water later
  takes the sea of a neighbouring water plot (the lowest sea index) or none; one that becomes
  land has none.

### 4.2 The Patrol order

A warship of a player standing on a water plot of a sea, outside a city, can take the **Patrol**
order (Civ4's plunder mission and blockading state, reused and renamed; its range rule,
`SHIP_BLOCKADE_RANGE` and `unit_update_plunder`'s plots in range, is removed). Taking it ends the
ship's moves; it ends when the ship moves, is given another order or leaves the sea. The
barbarians' ships do not patrol.

### 4.3 Who holds a sea

- A team's **strength** in a sea: the sum, over its warships on Patrol there, of each ship's
  strength as the duel counts it in defence without terrain (its damage and wear included),
  rounded down. Ships passing through count for nothing.
- A sea is **closed to** team A while some team E at war with A has strength above 0 there and at
  least `SEA_HOLD_PERCENT` (200) percent of A's strength there. E then **holds** it against A.
- What a player is shown (section 10), for its own team: *Held by you* (it holds the sea against
  every enemy that patrols there, and has strength), *Held by X* (closed to it), *Contested* (it
  and an enemy both have strength, neither holds), *Open* (no enemy patrols and it does not), and
  *Patrolled by X* for teams it is not at war with.
- Control is a pure function of the map; whatever is stored for speed (the plots' blockade
  counts, the trade network) is refreshed when a ship starts or ends Patrol, is damaged, dies or
  changes owner, and when war or peace is made.

### 4.4 What a closed sea does

In a sea closed to team A:

1. **Blockade.** A's players cannot work its water plots and no trade of A's passes over them
   (the existing blockade of plots, now set over the sea). A coastal city of A is **blockaded**
   when every sea it touches is closed to A (`Game::city_harbour(c)`: Open / Blockaded, with the
   holders / None for a city on no sea).
2. **Lanes** of A through it are cut (section 5).

And in any sea, held or not:

4. **Interception.** When a group moves onto a plot of a sea where an enemy of it has ships on
   Patrol, that enemy intercepts: its strongest ship on Patrol there that has not intercepted
   this turn (`Unit::intercepted`, cleared at its owner's turn start) and whose odds against the
   plot's best defender are at least `INTERCEPT_MIN_ODDS` (50%) attacks that plot once, as a
   normal attack from where it stands, without moving. Then the mover goes on if it lives. One
   interception per ship per turn. A sea is an abstraction: the patrol finds what enters it.
5. **Raiding.** At the start of A's turn, for each lane of an outpost of A (9.3) that passes
   through a sea where an enemy patrols without holding it, the enemy with the most strength
   there (ties: the lower team) gains `LANE_RAID_GOLD_CONTESTED` (4) gold; the lane stays
   open **(default)**.

(Until 2026-11-29 a closed sea also made A's supply ships standing in it no source; supply lines
are removed, docs/SUPPLY.md. The points keep their numbers.)

### 4.5 A port under siege

A besieged city (docs/SIEGES.md) whose harbour is open is relieved by sea: its units heal at
`PORT_SIEGE_HEAL_PERCENT` (50) of what they would heal unbesieged, and its guards heal and muster
at that percent of their rate **(default)** (its Sentinels' repair until the city guards replaced
them, 2026-11-30). The change of guard type still waits for the siege to end. Besieged and
blockaded, or on no sea: as docs/SIEGES.md (no healing from the city, no muster).

Investment and garrison starvation (built; docs/SIEGES.md): an open harbour also stops siege
turns from accumulating (`Game::city_siege_counts`). A blockaded invested city uses the normal
Hunger/Starvation counter. Opening the harbour pauses that counter; two consecutive relieved
city-owner turns clear it. The older half-rate city heal and the guards' half-rate healing and muster still use the
one-enemy siege test; Hunger blocks unit healing entirely until the counter clears. Investment does
not change ships' operating range.

### 4.6 Supply ships need open water (removed)

Removed with supply lines on 2026-11-29 (docs/SUPPLY.md): a ship was an army's supply source only
in a sea not closed to its team and with an open lane (section 5) to a port of its team.

### 4.7 Ships fire into battles on the coast

When an engagement (docs/ENGAGEMENTS.md) is fought on a land plot, each side's warships with a
bombard rate (`bombard_rate > 0`) that stand on a water plot next to the battle's plot, belong to
a player of that side and have not fired this turn (`Unit::shore_fired`, cleared at their owner's
turn start) fire once before round 1: at most `SHORE_FIRE_SHIPS` (3) a side, the strongest first.
Each shot is half a SHOOT hit by the resolver's own damage rule (a whole one until battles became
one round and the HP was halved, 2026-11-29: docs/ENGAGEMENTS.md, "One round, half the HP"), the
ship's attack being its strength on the units' stat scale, at a target chosen as an archer's first
shot is. Ships take no damage and
are not fighters. The preview, the forecast and the battle report show the shots.

### 4.8 As built (2026-11-11)

Where the code is:

- `crates/ffh-core/src/seas.rs`: `Sea` (`name`, `plots`, `closed_to`), `Map::seas`, `Plot::sea`,
  `SeaId`; generation (`Game::map_generate_seas`, called first in `set_initial_items`, so every
  game's map path runs it: `game_init` and `regenerate_map`) and `Game::map_cut_sea` (seas cut by
  hand, for tests and tools); the rule for plots that change type (`plot_update_sea_on_type_change`,
  called by `plot_set_plot_type`, the one funnel of every change: terrain spells, the Sea Recedes
  card, lakes); strength and control (`unit_sea_strength_x100`, `sea_patrollers`, `sea_strength`,
  `sea_state`, `sea_state_known`, `sea_state_known_if`, `sea_state_if_patrol`, `sea_closed_to`,
  `sea_is_closed_to`, `plot_sea_closed`, `sea_closed_known`; `SeaControl`, `SeaState`); the stored
  blockade (`sea_refresh`, `seas_refresh_all`, `plot_sea_refresh`, `sea_control_stale`, the
  messages); harbours (`city_seas`, `city_harbour` -> `Harbour`, `city_harbour_if_held`,
  `sea_ports_blockaded_if_held`, `sea_ports`); interception (`sea_interceptors`,
  `sea_interceptors_for`, `sea_intercept_step`, called at the end of `group_move`); the turn start
  (`player_update_seas`).
- Patrol: `unit_can_plunder`, `unit_update_plunder` (now: refresh the unit's sea) in
  `unit/actions.rs`; the refresh hooks in `unit_set_damage`, `unit_set_has_promotion`, war and peace
  (`player_update_plunder`), the crusade Host's war, and each game turn
  (`do_turn`). The duel without moving: `Game::unit_intercept_attack` (`unit/combat.rs`, an
  `intercept` flag of `updateCombat`).
- Lanes: `SeaLane`, `Game::sea_lane`, `Game::sea_lane_known` in `naval.rs`.
- A port under siege: `unit_heal_rate` (`unit/actions.rs`), the guards' muster (`city_do_guards`,
  `city/guards.rs`; `city_repair_sentinels` until 2026-11-30).
- Shore fire: `engagement/shore.rs` (`ShoreShip`, `ShoreShot`, `engage_shore_ships`,
  `engage_shore_fire`), `formation::shore_shot` (the resolver's side, pure), `Setup::shore`,
  `EngagePreview::shore`, `ReportSide::shore`, `LogEvent::ShoreFire`.
- The AI (section 8): `crates/ffh-ai/src/warships.rs` (`play`, `blockade`, `guard`, `post`,
  `go_patrol`, `keeps_station`, `to_port`, `production`) and `naval::way_in_range`.
- The stress harness checks `sea_control_stale` (`ffh_harness::check`). Save format 34: `Plot::sea`,
  `Map::seas`, `Unit::intercepted`, `Unit::shore_fired`, `ReportSide::shore`,
  `LogEvent::ShoreFire`. Data: `sea_names.jsonc` (`SeaNameInfo`: `names`, `lake`), the defines of
  section 11's phase 2.

Choices made where this spec was silent (each open to change):

- **Seas.** The seeds' distances and the plots' assignment step over every water plot of the area
  (impassable ones too: each plot has a sea). An area "touches a map edge" on a plot in the first or
  last column (unless the map wraps in x) or row (unless it wraps in y). A lake area takes a lake
  name while some are left, then a sea name, then "Sea N" (N: the sea's index + 1). The seas are
  cut after the lakes and the map script's own changes, before the starting plots; the normalizer's
  later lakes (inland, one plot) get no sea. A map made by hand (a test world) has no sea until
  `map_generate_seas` or `map_cut_sea` makes one.
- **Strength** is summed in hundredths and rounded down once (a ship at half strength counts),
  `unit_curr_combat_str` with no plot and no opponent: the duel's strength with its damage and
  wear and no terrain. Every comparison (above 0, twice) is on the rounded numbers.
- **A raid war's patrols.** A ship on Patrol in a sea on which the other side has a port keeps
  the raid war going (docs/RAIDS.md, 13.8).
- **Held by you** needs strength above 0 and at least twice each enemy's; with no enemy patrolling
  it is held by you as soon as you patrol. *Patrolled by X* only when neither you nor an enemy
  patrols (the strongest such team; ties: the lower).
- **The stored blockade.** `Plot::blockaded_count` (Civ4's field) is now 0 or 1 for a team: 1 when
  the plot's sea is closed to it. A sea's refresh (its control, its plots, the trade network once)
  runs when a ship starts or ends Patrol (moving, a new activity and death all end it through
  `unit_set_blockading`), when a patrolling ship's damage or promotions change, at war and peace,
  when its nationality changes, at each player's turn start for the seas its ships patrol (wear),
  and for every sea at each game turn (strengths that move with the game's counters). The harness
  checks that it equals a fresh computation.
- **Patrol** may be taken in one's own borders (Civ4 refused it there and ended a blockade when the
  plot changed owner; both are gone). It ends when the ship moves or takes another activity (Civ4's
  rule). Civ4's Sea Patrol order (`MISSION_SEAPATROL`, a sentry for ships) is unchanged and still
  offered; it does nothing for control.
- **Collected blockade gold** (Civ4's `collectBlockadeGold`: gold from the trade routes of cities
  near a blockading ship) is gone with the range rule (`unit_collect_blockade_gold` does nothing);
  the raiding gold of 4.4 point 5 is paid at the outpost owner's turn start by
  `player_update_lanes` (9.4).
- **Messages** of a change go to the players of each team a sea closed or opened to, when the team
  has a port on it: `Lanun holds Bay of Ostrel (31 to 0). Vallus is blockaded.` /
  `Bay of Ostrel is no longer closed to you (7 to 0).`
- **The harbour.** A city's seas are the seas of the water plots next to it. Port siege healing is
  the city's own part (`CITY_HEAL_RATE` and the city's heal) at `PORT_SIEGE_HEAL_PERCENT`; the
  unit's own extra heal and the medics count in full, as under any siege (50% of the whole would
  make an open harbour worse than a blockade for a unit with its own heal).
- **Interception.** Each enemy team with ships on Patrol in the sea intercepts once per step, in
  team order, with its strongest ship (sea strength; ties: the lower unit id) that has not
  intercepted this turn and whose odds (`get_combat_odds`, the rules' own) against the plot's best
  defender against it are at least `INTERCEPT_MIN_ODDS`; from anywhere in the sea. "An enemy of
  it": the ship is an enemy of the mover's team. The duel is `updateCombat`'s without the advance, the attack's
  moves, a change of groups or the clearing of either side's orders: the ship stays on Patrol, and
  the mover's mission goes on if it lives. It stops once no unit of the moving group is on the
  plot. Barbarian movers are intercepted too (every team is at war with them); barbarian ships do
  not patrol. Every step a group completes counts, the advance after a won attack included.
- **Lanes** run down the range field: from each start plot the path steps to the lowest-index
  neighbour one step nearer a port, which is the lowest path among the shortest; from land, the
  shortest of its water plots' paths, ties by the lower path.
- **Shore fire.** "A player of that side": a team of the side (the attacker's units' teams; the
  defender's units' and the defended city's). A ship's A is its sea strength x100 (its strength on
  the units' x10 stat scale, in A's hundredths); the target's Dv is its Dv against a hitter with no
  unit terms (`engage_dv_alone`). The choice is SHOOT's reach and the
  normal choice without nearby first (the ship has no lane). A shot never takes a unit below 1 HP
  (as every other pre-battle damage), so it kills nobody. The attacker's ships fire first, then the
  defender's, after the Thunderhead Tower's strike and before the battle; each shot draws r from the
  battle's RNG (the game's in the fight, the forecast's in the preview). A ship that fired is marked
  even if its shot found no target. None for a missile's strike or a battle on water.
- **The AI** (section 8; `warships.rs`, docs/AI.md "Warships"): a warship (Role `Naval`, a sea
  explorer with nothing left to reveal, an idle transport that can fight) with no cargo takes, in
  this order: heal in port, attack an enemy ship at good odds (only onto plots in our range),
  escort an assault fleet, attack together a threat near our coast, the Patrol of the sea of an
  enemy port our army besieges, the Patrol of a sea of our ports where an enemy patrols or sails
  (when not outmatched two to one; else it waits in port), the Patrol of the enemy sea whose
  closing denies the most per turn of travel (twice where its Patrol closes the sea, never where we
  would be outmatched or the sea is closed already), else the Patrol of a sea of its guard post or
  main port. A ship on Patrol keeps its station until worn, out of range, hurt, outmatched, wanted as
  a transport, an enemy ship in reach, or every 8 turns. A coastal city builds warships for a
  reason: escorts, guards (the more of the enemy ships seen near our ports and two per sea of ours an
  enemy holds or contests), blockaders (one per enemy sea reaching into our range, three at most),
  within a fifth of the military's hammers. An invasion goes only at a city with a water plot whose
  lane (as we see it) is not cut (`way_in_range`), which fixes phase 1's targets beyond range. The
  reserves' crossing in boats (`reserves.rs`, 2026-12-27) goes only to our own cities; the assault in
  boats is `naval::boats_assault` (section 8).

## 5. Lanes -- status: built (`Game::sea_lane`; used by 9.3, the outposts' lanes)

`Game::sea_lane(team, from: PlotIdx) -> Option<SeaLane>`: the shortest path over water (8
directions, passable water, one water area) from `from` (a water plot, or the water plots next to
a land plot) to a water plot next to a home port, where every plot is in the team's range. Ties:
fewer plots, then the lower plot index at the first difference. `SeaLane` has
the path, the port, and `cut_in: Option<(SeaId, TeamId)>`: the first sea along the path, counted
from `from`, that is closed to the team, and who holds it. A lane with `cut_in` is cut; no path
is no lane. Which ports are home ports is said where a lane is used: 9.3 (the owner's cities that
are not outposts). (Until 2026-11-29 the supply ships of 4.6 used lanes too, with any port of the
team.)

## 6. Summary of what a navy now does to the land war

| | Without ships | With the sea held |
|---|---|---|
| Take a walled port | the city heals and repairs at half rate through the siege | blockaded: no healing, no repair |
| Cross water | boats: 1 plot a turn, strength 1 | escorted, or carried at the ships' speed |
| Fight on the coast | | up to 3 ships fire before round 1 |
| Enemy crossing | lands where it likes | a patrol in the sea intercepts it |
| Enemy's coast | | its sea plots unworked, its sea trade cut |

## 7. Phase 3: fleets -- status: built (rules, AI, client: 7.3)

### 7.1 A fleet is an army of ships

Warships and ships with cargo room serve in named **fleets**: the armies' container
(docs/ARMIES.md) with a domain. `Army::domain` is land or sea; a sea army is shown and named as a
fleet ("1st Fleet", numbered apart from the armies). It has what an army has that makes sense at
sea: one group that moves as one, the sync with the groups, form / split / join / merge / rename /
disband, upgrade all, and being a city's waypoint (a coastal city's only: the ships it trains
sail to the fleet under an ordinary go-to, docs/ARMIES.md "Waypoints"). It has range and wear, no
garrison (a ship in no fleet is simply a ship), and it
fights the duel. A lone warship outside a city is a one-ship fleet, as a lone army unit is a
one-unit army. Barbarian ships are in no fleet.

### 7.2 Standing orders

A fleet holds one standing order, `Army::station`:

- **None**: under way, or waiting.
- **Patrol** of a named sea: the fleet sails to the nearest plot of that sea it can reach (in
  range) and its warships take the Patrol order there (4.2); it stays until ordered otherwise.
- **Escort** of one of its owner's armies or ships: whenever that group ends a move on a water
  plot the fleet moves to the same plot if it can reach it this turn. A fleet or a land army may
  also escort a caravan of a trade route (docs/TRADE.md, 4.4 and section 16).

A move order ends the standing order.

### 7.3 As built (2026-11-11)

Where the code is:

- `crates/ffh-core/src/army/fleet.rs`: `ArmyDomain` (`Land`, `Sea`), `Station` (`None`,
  `Patrol(SeaId)`, `Escort(EscortTarget)`; a land army's `Raid` and `Muster` since,
  docs/RAIDS.md and docs/MUSTER.md), `EscortTarget` (`Army`, `Group`; `Caravan` since,
  docs/TRADE.md); which units serve
  (`unit_type_is_fleet_unit`, `unit_is_fleet_unit`, `unit_army_domain`, `unit_type_army_domain`,
  `unit_type_fits_army`, `army_is_fleet`); `army_disband_city`; the standing orders
  (`army_set_station`, `fleet_patrol_seas`, `escort_target_plot`, `escort_target_name`,
  `player_fleet_stations` at the end of the owner's turn (its turn processing, after the army sync),
  `army_station_step`, `group_escort_step` called at the end of `group_move`,
  `group_order_ends_station` called at the start of `group_push_mission`).
- `Army::domain`, `Army::station`, `Army::carried` (`army/mod.rs`); the sync, the names and the
  commands take the domain (`player_army_sync`, `army_create`, `army_units_plot`, `army_form`,
  `army_join`, `army_to_garrison`, `army_disband`, `march_turns` over water for
  a ship, `city_check_waypoint`: a fleet only for a coastal city); the landing
  (`player_army_regroup_landed`).
  `MOVE_SEA_RANGE` (`defs.rs`, honoured in `path.rs` for any ship group whose search carries it).
- The AI (`crates/ffh-ai/src/warships.rs`): its ships' groups become fleets through the sync; a
  Patrol it decides (guard, siege blockade, blockade, guard post: `go_patrol`) is also the fleet's
  Patrol standing order (a ship in port forms a fleet for it: `fleet_for`); a warship with an
  assault transport group of ours at sea within two turns that has no warship and no escort takes
  the Escort standing order of it (`escort_at_sea`, rule 3); an escort's order ends, and its fleet
  wakes, when the target carries no army or is gone, or the fleet is worn, out of range or hurt
  (`escort_ends`); a ship group of ours that decides again leaves its standing order first
  (`clear_station`, from `units::play`). `armies.rs` leaves fleets out.
  The AI places no ship orders for a fleet and sets no waypoints.
- The client: `crates/ffh-play/src/view/armies.rs` (`fleet_json`, `station_view`, the screen's
  `fleets`, `seas`, `escort_targets`), the unit panel's fleet actions (`view/units.rs`,
  `army_actions`), the command `army_station` (`command.rs`), `assets/app/armies.js` (the Fleets
  section, `stationControl`), `units.js` (the fleet's line). Tests: `crates/ffh-core/tests/fleets.rs`,
  `crates/ffh-play/tests/fleets.rs`; the harness checks that no unit is in an army of another
  domain. Save format 35.

Choices made where this spec was silent (each open to change):

- **Which ships.** A sea unit type with a strength or cargo room, not an animal and not a hero; a
  unit of it that is not a summon and not the barbarians'. One rule for both domains: a group of
  such ships outside a city has a fleet, a group of them in a city with no fleet stays without one,
  a fleet entering a city stays a fleet (as an army does).
- **Cargo.** Civ4 puts each unit that boards a ship in a group of its own. The sync leaves the
  carried units in their army while aboard (an army all of whose units are aboard has the group of
  the first of them) and, when the army lands, puts its units that stand on one plot back into one
  group (`Army::carried` remembers that it was carried), so a crossing does not split an army into
  one-unit armies. Units that land on different plots split as any army does.
- **Form** keeps the units' group when they are exactly one group (a ship or a group leaving port
  becomes a fleet without a new group; the same for land armies).
- **Disband**: a fleet in port is gone at once, its ships in no fleet; at sea it sails to the
  nearest port of its owner it has a way to (a city next to water; plot distance, ties to the older
  city; the nearest 8 are searched, then the nearest beyond them on its own water) and is gone there. Refused with no port, or no way to one.
- **Waypoints** (2026-11-23; the fleets' requisition was removed then, docs/ARMIES.md): a fleet
  is a waypoint only for a coastal city (a city next to water). A ship the city trains follows it
  (an ordinary go-to over water, the rules' path); a land unit does not, and a ship does not follow
  an army. A plot waypoint takes ships to a water plot, land units to a land plot. On arrival the
  ship joins the fleet; with no way there, or its fleet gone, it waits for orders where it is. The
  march estimate for a ship is the water steps in range, one move a plot.
- **No battles**: battles never include ships, so the engagement set-up never meets a fleet; the
  client's `engage` refuses a fleet and the largest-army launcher skips fleets. (A fleet also took
  no battle tactic, `army_set_tactic` refusing it, until tactics were retired for every army on
  2026-11-21, and met no commander auras, removed with the Persons of Note.)
- **Patrol**: the seas offered are those with a plot the team has revealed in its range. The fleet
  sails to the nearest of the four plots of the sea (outside a city, in range, not a Maelstrom its
  team knows) nearest it by plot
  distance that it reaches, the fewest turns first, with a move order whose path stays in range,
  then the Patrol order (queued); on arrival with no moves left it takes the order with the next
  turn's moves. A fleet needs a warship to patrol. At the end of each of its owner's turns the order
  is checked again, with the moves the owner's own orders left: in the sea it patrols where it is;
  elsewhere, with no order under way, it sails again. (At the end, not the start, of the turn: at
  the start the rules would retake the Patrol, and spend the moves, of a ship its owner then wants
  elsewhere, as a worn ship sent to port.)
- **Escort**: the target is an army or fleet of the owner (the client offers these), or a group
  (`EscortTarget::Group`, which the AI uses for a transport in no fleet). The follow is checked
  after every completed step of any group of the owner onto water: a fleet whose target now stands
  on that plot moves there along the rules' path when the path takes one turn. Steps made by an
  escort start no other escort (a guard, `Game::escorting`, not saved), so chains and two fleets
  escorting each other end after one step. At the end of its owner's turn an escort away from its
  target at sea follows it if it can this turn, else sails toward it (an addition to the spec: an
  escort set far from its target would otherwise never join it). An escort waits asleep (no orders
  asked); a target on land: it waits where it is; a target gone (an army deleted, a group gone):
  the order ends; a target army merged into another: the escort follows that one.
- **A move order** is `MISSION_MOVE_TO`, `MISSION_MOVE_TO_UNIT` or `MISSION_ROUTE_TO` pushed for
  the fleet's group, whoever pushes it (the human's move, the AI's go-to, a disband). The order's own
  moves keep it. A split-off fleet has no standing order; a merged fleet keeps the one of the fleet
  it joined.

Not built: Escort of a ship group from the client (the rules take it); a message when a standing
order starts or ends (built for the Escort of a caravan: docs/TRADE.md, section 16).

## 8. What the AI does

A rules change is not gated on the AI (CLAUDE.md): it does something reasonable with each rule.

- Ships path only through water in range, and go to port when wear is above half its maximum
  (built, phase 1). Units in boats path only through water in range too; a group already out of range,
  of ships or in boats, may cross any water to come back (`path_ai_sea_blocked`).
- A group in boats with no way to a city of ours steps onto land near that it may enter, away from enemies
  (`naval::nearest_shore`), else waits.
- A land army does not use boats on its own initiative, except: to come home when stranded
  overseas (built, phase 1); to reach a war target it has no land path to, when the way is in
  range and crosses no sea closed to it or patrolled by an enemy it sees: to a city of ours on the
  target's landmass (built, `reserves.rs`), or over a strait of at most 6 turns, the whole force
  together, to a hostile shore (built 2026-12-27: `naval::boats_assault`, docs/AI.md, "Amphibious
  invasion"); a settler bound for a site across water (built: `expansion::settler_in_boats`).
- Patrol (built, phase 2, in `warships.rs`): warships not carrying an invasion patrol, in this
  order of need: the sea of a coastal city one of its armies besieges; a sea one of its own ports
  stands on where an enemy patrols or has ships; a sea its outposts' lanes pass through (phase 4);
  a sea of an enemy's coast, by what closing it denies; else the sea of its guard post or main
  port. Before those it fights enemy ships it beats and escorts invasions. It leaves a sea where it
  is outmatched two to one.
- Transports are sent only at targets whose way is in range.
- A Colonist (section 9) is built for an overseas site in range that has a resource, when no
  settler is bound there. (Built in phase 4; dropped with the Colonist unit on 2026-11-29: the AI
  founds no outposts now, it only raises them, 9.4.)

## 9. Phase 4: far shores, outposts, lanes -- status: built (rules, AI, client; 9.4)

### 9.1 Far shores (map generation)

After the starting plots are set: a **far shore** is a land area with no starting plot and at
least `FAR_SHORE_MIN_PLOTS` (8) plots. If the map has none, nothing changes. Otherwise, through
the map RNG:

- each bonus flagged `far_shore` in `bonuses.jsonc` (Gems, Silk, Incense **(default)**) that
  stands on an area with a starting plot is moved to a plot on a far shore that can hold it; one
  that fits nowhere stays;
- each far shore gets one more raw mana node (`BONUS_MANA`) per `FAR_SHORE_MANA_PLOTS` (40) of its
  plots, at least one, on plots that can hold it.

### 9.2 Outposts

An **outpost** is a city with `City::outpost` set.

- **Founding.** The Settler founds a city or, by a second action, an outpost (the separate
  `UNIT_COLONIST` unit was removed).
  The site: a plot where a city can be founded, next to water of the ocean's minimum size, on a
  land area other than the one its owner's capital stands on.
- **What it is.** Population at most `OUTPOST_MAX_POP` (2). Its borders and the plots it works are
  the 8 plots around it and do not grow. It builds nothing (no queue, no hurry, no buildings of
  its own), has no governor, pays no maintenance and does not count as a city
  for any maintenance, civic or victory count. It trains no worker: its land is improved only by
  workers from its owner's other cities (docs/WORKS.md; it had work crews until 2026-11-28). It is a
  port. Its resources reach its owner while its lane is open (9.3).
- **Raising it.** For `OUTPOST_RAISE_COST` (150, scaled by game speed) gold its owner makes it a
  city: `outpost` is cleared and every rule of cities applies from then.
- A captured outpost stays an outpost.

### 9.3 An outpost's lane

Each outpost has a lane (section 5) from its plot to the nearest home port: a city of its owner
that is not an outpost. At the start of its owner's turn:

- **Open**: `City::lane_cut_turns` = 0.
- **Cut** or **no lane**: `lane_cut_turns` + 1; the outpost is off the trade network (its
  resources reach nobody, it has no trade routes). If cut, each player of the team that holds the
  sea it is cut in who has a ship on Patrol there shares `LANE_RAID_GOLD` (8) gold (the remainder
  to the lower player id).
- Above `LANE_STARVE_TURNS` (5) it is **starved**: it loses 1 population a turn, to 1 at least,
  and it is no port.

Messages: cut (with the sea and its holder), starved, open again; to the raider, the gold.

### 9.4 As built (2026-11-11)

Where the code is:

- `crates/ffh-core/src/outposts.rs`: far shores (`map_far_shores`, `map_place_far_shores` ->
  `FarShoreReport`, kept for tools as `far_shore_report`; called in `set_initial_items` after
  `normalize_starting_plots`); founding (`FOUND_OUTPOST`, `player_outpost_site_refusal` ->
  `OutpostSiteRefusal`, `player_can_found_outpost`, `unit_founds_outposts`,
  `unit_can_found_outpost`, `unit_found_outpost_refusal`, `unit_found_outpost`,
  `player_found_outpost`); what it is (`city_is_outpost`, `player_get_num_outposts`,
  `player_num_real_cities`, `city_outpost_full`, `city_outpost_starved`); raising
  (`outpost_raise_cost`, `player_raise_outpost_refusal`, `player_raise_outpost`); lanes
  (`outpost_home_ports`, `outpost_lane`, `outpost_lane_known`, `outpost_lane_state` -> `LaneState`,
  `sea_outpost_lanes_through`, `city_trace_lane`, `player_update_lanes`, called after
  `player_update_seas`); the trade network (`plot_on_outpost_lane`, `plot_outpost_cut_off`, read by
  `plot_is_network_terrain`, `plot_is_trade_network` and `plot_is_trade_network_connected`; the
  per-plot bits are cached in `SeaRangeCache::outpost_net`, rebuilt from the cities, dropped with
  the range fields); `player_bonus_on_own_landmass` (the tooltip).
- The rules that test `City::outpost` where they stand: `city_init` (radius 1, no free buildings,
  never a settlement, no civilization free buildings), `player_change_free_building_count` (a wonder's
  free building), `ev_infernal_city_buildings` (an Infernal city's six), `city_can_train`/`construct`/`create`/
  `maintain`/hurry/conscript (as settlements), `city_do_production` (nothing), `city_do_growth` and
  `city_set_population` (the cap), `city_update_culture_level` (level 1 at most),
  `city_num_city_plots`/`plot_city`/`plot_update_working_city`/`city_set_plot_radius` (radius 1),
  maintenance (none; not counted in the number-of-cities maintenance), civic upkeep and anarchy (not
  counted), the Kuriotates' city limit, `city_is_governed`, `player_find_new_capital`,
  `player_verify_alive`, `city_is_port` and the range field (a
  starved outpost is no port), `player_acquire_city` (the flag kept, the lane traced),
  `MISSION_FOUND` with data1 `FOUND_OUTPOST` (`group/missions.rs`).
- Data: a unit's `found_outpost` (founds outposts only; no unit has it since the Colonist,
  `UNIT_COLONIST`, was removed on 2026-11-29: the Settler, with `found`, founds both), a bonus's
  `far_shore` (Gems, Silk, Incense), the defines of section 11. Save format 36: `City::outpost`,
  `lane_cut_turns`, `lane`.
- The AI: `crates/ffh-ai/src/outposts.rs` (`turn`: an outpost at its full population with an
  open lane is raised while at peace with every civilization and holding three times the cost,
  one a turn; its site and Colonist logic went with the Colonist on 2026-11-29); the patrol need
  of our outposts' lanes in `warships::guard`.
- The client: `crates/ffh-play/src/view/outposts.rs` (the city panel's `outpost`, the cities'
  `outpost` field, the view's `outpost_lanes`, the plot's `bonus_note`), the command
  `raise_outpost`, the Found outpost action (`view/units.rs`), `app/lanes.js` (called from each
  renderer's Sea layer), `app/city.js` (the panel, the help topic), `app/main.js` (the Cities list).
- Tests: `crates/ffh-core/tests/outposts.rs`. `ffh far-shores [opts]` prints what the far-shore
  pass did on a map.

Choices made where this spec was silent (each open to change):

- **Far shores.** A bonus inside a starting plot's city radius (the 5x5 around it, corners
  included) is not moved. "Can hold it": `plot_can_have_bonus` (terrain, feature, latitude, area
  size) and no improvement on the plot (a lair or goody hut). The target is drawn uniformly among
  every fitting plot of every far shore; mana nodes per far shore, uniformly among its fitting
  plots. A map where no area has a starting plot (a hand-made world) has no far shore.
- **The site.** Next to water of at least `MIN_WATER_SIZE_FOR_OCEAN` plots; a player without a
  capital founds none. A unit with `found` founds both; one with `found_outpost` only outposts.
- **What it is.** The borders: the city's culture level is held at 1 (so its city defence from
  culture too). Population above the cap (none in practice) is kept, never added to. A player
  whose last city that is not an outpost falls is eliminated with its outposts, as a player with no
  city. Anarchy length and civic upkeep do not count outposts; free unit support still does. Score
  counts its population and land as any city's.
- **Raising** costs `OUTPOST_RAISE_COST` times the game speed's `construct_percent` / 100; the city
  takes its radius, its free buildings (an Infernal city's six too) and its governor at once (a Kuriotates city beyond its limit
  becomes a settlement).
- **Lanes.** The lane is the shortest path over passable water in the team's range from a water
  plot next to the outpost to one next to a home port (ties: fewer plots, then the lower path); the
  port is the lowest-id home port next to its last plot. It is traced at the owner's turn start,
  and when the outpost is founded or taken (without counting a turn). The stored path is the trade
  network's: its plots carry the owner's trade (as network terrain, revealed or not); a closed sea's
  blockade still stops trade over them at once. While not open, the outpost's plot and its 8 plots
  are off its team's network. A captured outpost's count starts at 0 for its new owner. The
  barbarians' outposts have no lane and are never counted. A cut lane pays only `LANE_RAID_GOLD`;
  the contested gold is for open lanes, once per sea along the lane, to the players of the
  strongest enemy team on Patrol there (shared as the cut's gold). Raid gold is new gold: the
  outpost's owner pays nothing.
- **Wheeled City** (a card no game reaches now, docs/EXILED_CARDS.md): an outpost cannot be packed
  up (`city_pack_up_refusal`: `An outpost cannot be packed up.`). A starved outpost is no port for a
  fleet either (its nearest port, the Patrol seas: both read the range field).
- **Starving** from the turn start where the count passes `LANE_STARVE_TURNS`; the range fields are
  dropped when an outpost starts or stops starving. **Divergence**: a lane's "in range" also counts
  the outpost's own range (its water within the team's range of steps), starved or not: read
  literally, a starved outpost whose lane needed its own range could never open its lane again.

## 10. What the player sees

Text is bare (CLAUDE.md, "Rules text and tooltips"). Every effect is shown where it bites, naming
the sea and who holds it. The mock-up the owner saw (2026-11-10) is the reference for the Sea
layer, the sea's panel and the Seas screen.

**The Sea layer** (a map layer, on by itself while a ship, a fleet or a unit in boats is
selected; a toggle with the other map layers). What it shows, everywhere: hovering a port or an
outpost shows the range it gives; each sea the player has revealed a plot of, with its state and
the two strengths (`HELD: YOU 24 to 0`, `CONTESTED 14 to 17`, `HELD: LANUN 0 to 31`, `OPEN`,
`OUT OF RANGE`); enemy strength counts only ships the player sees, except that a sea closed to the
player that is cutting a lane or blockading a port of its now is shown held by its holder
(`HELD: LANUN 4 to ?`, the seen part as `7+`, an unknown holder `UNKNOWN`; the panel: `Held by
Lanun. Its ships on patrol are not all in sight.`); the outposts' lanes (phase 4) in
their owner's colour, flowing to the home port, a cut lane broken where it enters the closed sea,
with the turns left before the outpost starves; lanes of others the player has revealed too; a
wear pip on a ship that has wear. How it is drawn depends on the map.

*On the HD-2D map* (the game's map; the look approved 2026-11-11, `app/r3d/sealayer.js`, the
choices in docs/R3D.md §5 "The Sea layer"), all of it in the world -- on the water, lit and hidden
by what stands in front of it like the rest of the scene, never a sticker on the interface:

- **names in the water**: each sea's name lettered on the water surface, italic serif, widely
  spaced, a pale cream at low contrast, sized to the sea (larger seas larger, clamped), laid along
  the long axis of its revealed plots (never upside down, at most 45 degrees from level), inside
  its revealed water, moved or made smaller where two names would cover each other; clear zoomed
  out, faint close in; with another layer only faintly, at the two farthest zooms (the strengths
  in one place: `sea.js` `SEA_LOOK`);
- **a band along the edge**: a sea with a holder has a soft band of the holder's colour hugging
  the inside of its boundary (with the land, the unknown and the other seas), about half a plot
  wide, strongest at the boundary, nothing beyond; yours your colour; an enemy's (known or
  inferred) its colour, an unknown holder grey; contested the two colours in long dashes along the
  same edge; patrolled by a team at peace with the player its colour, fainter; open no band. A
  thin seam where two seas meet keeps two banded seas apart, and a very faint dotted line runs
  between every two seas. The middle of every sea stays plain water;
- **fog beyond range**: water out of range carries a fog bank, dense over water two plots or more
  beyond the range, thinning to nothing over about a plot at its edge, drifting slowly while the
  map animates; over the water only (it softens a ship standing in it, never the land);
- **a banner, not a pill**: beside each held, contested or patrolled sea's name a small buoy with
  the holder's banner (crossed banners, the player's and the other side's, when contested; none
  for an open sea). Hovering the buoy or the name shows the badge's text and the rules
  (`HELD: LJOSALFAR 0 to 14`, `Held at twice the enemy's strength on patrol.`, `Only ships you see
  are counted.`) and outlines the whole sea's boundary in a thin bright line, as its panel open
  does; clicking either opens the sea's panel; a tap does the same; the controller's cursor on the
  buoy's plot shows the tooltip and A (with nothing selected) opens the panel;
- **lanes on the water**: dashed ribbons in the owner's colour flowing toward the home port; a cut
  lane ends at a ring-and-cross on the water, `Cut: 3` under it, the part beyond faint and dotted.

*On the flat and isometric maps* (for debugging, and for older machines without the HD-2D map),
drawn on their 2D canvas under the cities and units: water out of range darkened and hatched, the
range's edge drawn; each sea's border dotted, its water tinted by state (pattern and lightness, not
hue alone), its name in italic serif over a badge with the state and the strengths; the lanes as
trade lines are.

**Clicking a sea's name, buoy or badge** opens its panel: plots; control and what holding takes
(`Held at twice the enemy's strength on patrol. You need 34.`); each side's strength with its
ships on Patrol (`Ships you do not see are not counted.`); `Effect now` (lanes, ports,
interception); `If X holds it` (each lane of yours that would be cut, each port of yours that
would be blockaded); `If you hold it`; and, with a fleet or ship able to go there,
`Send ... to patrol here (3 turns)` with the result it would give (`38 to 17. Held by you.`).

**Always on**: a harbour mark on a coastal city's banner when it is blockaded (and a second state
when besieged and blockaded).

**The path preview** (it already shows turns and odds) adds, for the path under the
pointer:

- `In boats from plot 3: strength 1, 1 plot a turn. 9 turns.`
- `Out of range from tile 6: -15% HP per turn.`
- `Enters The Grey Narrows (contested) at plot 4: will be intercepted by Lanun's patrol.`
- for a Patrol order: the sea's strengths and state after it, and the sea the ship leaves
  (`Bay of Lorda: 0 to 0. Open.`);
- for an attack on a coastal city: `Harbour open: Lanun holds Sirens' Water. The city heals and
  repairs at 50% during the siege.` / `Harbour blockaded.`

**Panels**:

- unit panel, a ship: `Range: in range (5 of 12).` / `Out of range: -15% HP per turn.`;
  `Wear: none (turn 4 of 10).` / `Wear: -15% strength. Enter a port to clear.`; `On Patrol: The
  Grey Narrows.`; a Patrol action; a unit in boats: `In boats: strength 1, cannot attack, does not
  heal.`;
- city panel: `Harbour: open. Bay of Lorda is held by you.` / `Harbour: blockaded. Sirens' Water
  is held by Lanun. Sea plots not worked, no sea trade.`; an outpost: `Lane: open, to Ithralia
  (14 plots).` / `Lane: cut in Sirens' Water, turn 2 of 5.` / `Starved: -1 population a turn, not
  a port.`;
- the battle preview and report: each side's ships that fire, with their shots;
- a **Seas** screen: one row per sea the player has seen: name, control, your strength, the
  enemy's, your ports on it, your lanes through it; a click shows the sea on the map;
- the Military screen gains a **Fleets** section (phase 3): ships, standing order (a selector:
  none, Patrol with a sea, Escort with its target), wear;
- the Cities list shows outposts as rows marked `outpost`, with the lane's state, and a `Raise to
  city (150 gold)` action in the outpost's panel (phase 4);
- a resource's plot tooltip, when no land area the player has a city on holds that resource:
  `Not on your landmasses.` (phase 4).

**Messages**, on the turn of the change, with the plot: out of range; a unit lost at sea; wear
starts; a sea of yours (one a port or lane of yours is on) changes state (`Lanun holds Sirens'
Water (31 to 0). Vallus is blockaded.`); intercepted (both sides); an outpost's lane cut,
starved, open again; gold from a lane.

## 11. Defines

`rules_defines.jsonc`: `SEA_RANGE` 8, `SEA_ATTRITION_PERCENT` 15, `EMBARKED_MOVES` 1,
`EMBARKED_STRENGTH` 1, `SEA_WEAR_FREE_TURNS` 10, `SEA_WEAR_PERCENT` 5, `SEA_WEAR_MAX_PERCENT` 50,
`SEA_MIN_PLOTS` 6, `SEA_TARGET_PLOTS` 40, `SEA_HOLD_PERCENT` 200, `PORT_SIEGE_HEAL_PERCENT` 50,
`SHORE_FIRE_SHIPS` 3, `INTERCEPT_MIN_ODDS` 50, `LANE_RAID_GOLD_CONTESTED` 4, `FAR_SHORE_MIN_PLOTS`
8, `FAR_SHORE_MANA_PLOTS` 40, `OUTPOST_MAX_POP` 2, `OUTPOST_RAISE_COST` 150, `LANE_RAID_GOLD` 8,
`LANE_STARVE_TURNS` 5. Data: a tech's `sea_range_change`, a civilization's
`embarked_moves_change`, a bonus's `far_shore`, `sea_names.jsonc`.

## 12. Measures

(Each phase adds what its games showed.)

**Phase 2 with the merged warship AI** (2026-11-11, `warships.rs`; seeds 1-4, 300 turns, 6 civs,
standard map, normal and high sea level; a throwaway per-turn trace, not kept). Per game:

| | normal: seeds 1 / 2 / 3 / 4 | high sea level: 1 / 2 / 3 / 4 |
|---|---|---|
| warships (armed sea units of civilizations) built | 16 / 25 / 15 / 22 | 18 / 28 / 18 / 25 |
| first warship, turn | 205 / 165 / 185 / 188 | 211 / 156 / 156 / 162 |
| ship-turns on Patrol | 80 / 296 / 175 / 241 | 126 / 277 / 245 / 180 |
| sea-turns held by a team | 74 / 277 / 175 / 237 | 126 / 264 / 242 / 164 |
| city-turns blockaded | 14 / 92 / 20 / 22 | 8 / 22 / 26 / 25 |
| interceptions | 1 / 1 / 0 / 2 | 0 / 3 / 1 / 1 |
| ships lost to attrition | 0 / 1 / 0 / 1 | 0 / 0 / 1 / 0 |
| ship-turns at maximum wear | 2 / 19 / 1 / 7 | 1 / 10 / 9 / 18 |

Against the two designs before the merge: the sea branch's patrol code had 16-284 patrol
ship-turns a game, 10-19 blockaded city-turns in three games of four and 3 interceptions in all;
master's range blockade had 701 blockading ship-turns in 16 games (44 a game). Escorts: none (no
invasion fleet loaded in these games). The ships lost to attrition were on a long move when their
range shrank under them (a port lost or open borders ended): they turned home at once
(`units::play` re-plans a ship found out of range) but were too far to get back.

**Phase 3 (fleets), 2026-11-11**, on the work branch with the merged warship AI (base 0f6e63e1).
Four 300-turn games (seeds 1-4, 6 civs, standard map, `SEALEVEL_HIGH`), counted by a throwaway
trace at each AI player's turn. Fleets of all players at turns 100 / 200 / 299: seed 1: 0 / 0 / 11;
seed 2: 0 / 4 / 14; seed 3: 0 / 3 / 10; seed 4: 0 / 6 / 10 (fleet-turns 497, 825, 759, 760; of them
holding the Patrol standing order 136, 325, 297, 219). Warship-turns on Patrol: 126, 274, 243, 162
against the base's 126, 274, 245, 179 on the same seeds (the games diverge once the first fleets
sail, near turn 200, with turns above and below the base in both). Escort orders: none (no loaded
assault transport at sea in these games, as in the base's measures above). Ships requisitioned: 0
(the AI did not requisition ships; the requisition was removed on 2026-11-23). A first version
carried the orders out at the start of the
turn and lost a third of the patrol ship-turns in three games: a worn ship the AI sent to port was
put back on Patrol, its moves spent, every turn (now at the end of the turn, 7.3).

**Phase 4** (2026-11-11). *Far shores* (`ffh far-shores`, Fractal maps, seeds 1-5 each, civs 2 /
4 / 6 / 8 by size): 52 of 60 maps have a far shore, so the pass acts on most maps; the duel and
small sizes as much as the large.

| size | sea level | maps | with a far shore | far shores | flagged moved | stayed (no plot fits) | kept (in a start's radius) | mana added | flagged types a starting landmass lost entirely |
|---|---|---|---|---|---|---|---|---|---|
| duel | low | 5 | 4 | 7 | 11 | 2 | 1 | 7 | 9 |
| duel | medium | 5 | 5 | 7 | 8 | 4 | 0 | 7 | 8 |
| duel | high | 5 | 4 | 6 | 4 | 0 | 4 | 6 | 4 |
| small | low | 5 | 3 | 5 | 15 | 6 | 2 | 5 | 4 |
| small | medium | 5 | 5 | 10 | 19 | 3 | 6 | 10 | 8 |
| small | high | 5 | 5 | 11 | 22 | 4 | 6 | 11 | 9 |
| standard | low | 5 | 4 | 6 | 25 | 11 | 10 | 7 | 1 |
| standard | medium | 5 | 4 | 9 | 29 | 10 | 8 | 9 | 5 |
| standard | high | 5 | 4 | 10 | 23 | 10 | 7 | 10 | 6 |
| large | low | 5 | 4 | 8 | 46 | 14 | 10 | 12 | 9 |
| large | medium | 5 | 5 | 11 | 50 | 18 | 13 | 12 | 9 |
| large | high | 5 | 5 | 10 | 36 | 22 | 16 | 10 | 4 |
| all | | 60 | 52 | 100 | 288 | 104 | 83 | 106 | 76 |

"Stayed" are mostly Gems (hills or jungle, which small far shores often lack). No start loses a
resource inside its own city radius (by construction); a starting landmass loses Incense, Silk or
Gems entirely in 76 cases of 120 starting-landmass-and-type pairs: that is the pull the spec asks
for. *Outposts in AI games* (4 games, standard, 6 civs, 300 turns, seeds 2-5; with the Colonist
and the AI's outpost founding, both removed on 2026-11-29): 13 Colonists
trained, 10 outposts founded (turns 69-289; 1, 3, 4 and 2 a game), 1 raised to a city, 1 lane cut
(8 gold of raids paid), 1 outpost left without a lane that starved (its home port lost) and opened
again; no contested raiding. Few patrols in these games, so lanes are rarely cut.
