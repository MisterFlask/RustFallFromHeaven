# Architecture

## Goals

1. A known, working starting point: FFH2 0.41 (base mod), ported from the C++ DLL and the
   rules Python. Equivalence to FFH2 is not an invariant: the rules have since changed
   sweepingly (docs/PORTING.md, "Changes from FFH2").
2. Much faster than the original: native code, no Python callbacks, 64-bit
   (no memory-allocation crashes), cache-friendly state, parallel AI analysis.
3. A stable base for further changes: plain-data state, explicit module
   boundaries, deterministic simulation, tests.

## Crates

```
ffh-battle     Pure 3x3 Ogre Battle formation combat resolver (used by ffh-core; docs/ENGAGEMENTS.md).
ffh-data       data/json -> typed info tables (GameData). No game state.
ffh-core       Rules engine. Owns all mutable game state (Game). Deterministic.
ffh-ai         Controllers (the new AI). Reads state, issues the same calls a human UI would.
ffh-cppai      The FFH2 C++ AI ported as a second controller: a benchmark for ffh-ai only (docs/CPPAI.md).
ffh-cli        `ffh` binary: autoplay, benchmarks, inspection.
ffh-harness    What the game runners share: child processes, worker pool, panic capture, invariant checks.
ffh-stress     `ffh-stress` binary: AI games over a matrix of game settings, crashes caught per game.
ffh-play       Human play: a session that drives one human slot through ports of the C++ input paths.
ffh-web        ffh-play's web host compiled to WebAssembly, and the static site's page side (docs/WEB.md).
```

`ffh-core` must stay free of OS dependencies (no filesystem/threads/clock in the
simulation) so it compiles to WebAssembly unchanged; `ffh-data` reads files only in
its loader entry point.

## State model

C++ is an object graph reached through globals (`GC`, `GET_PLAYER`, `GET_TEAM`).
Rust uses one owning root, `Game`, with id-keyed storage:

- `players`, `teams`: `IdxVec` sized to the players in this game (FFH2's DLL reserves
  35 civ slots; arrays here are sized to the actual game, and grow when a player is added
  mid-game: "Players added mid-game" below). One team slot per player slot, of the same id.
- `units`, `cities`, `groups`, `plot_groups`, `deals`: `Slab`s keyed by
  never-reused ids. Owners keep ordered id lists (`Player::units`, ...).
- `map`: plots in a flat list (`Plots`, index `y * width + x`; each plot shared on copy and
  copied when written, so a scratch copy of the game shares the plots it does not change), areas
  in a `Slab`.
- `d: &'static GameData`: immutable data, loaded once per process.

C++ methods become `impl Game` methods prefixed by class (`unit_can_move_into(u, ..)`),
so any rules function can touch any object through `&mut self` without aliasing
problems, and the C++ call graph maps one-to-one onto Rust.

## Players added mid-game

A game starts with its civ slots and the four wild factions' (Barbarians, Animals, Devils, Seal
Guardians: docs/BARBARIANS.md, "Four factions"), nothing reserved. A civilization that
appears later (the Infernals of the Infernal Pact or of the Armageddon ending, the Mercurian Gate's
Mercurians, FfH's `formEmpire` events, a vassal formed of a player's cities, the Armageddon cards'
civilizations through `ffh::cards::world::birth`) or a crusade's Host gets a slot of its own,
appended to the game:

- `Game::add_player_slot() -> PlayerId` appends a player slot and a team slot of the same id,
  grows every per-player (`IdxVec<PlayerId, _>`) and per-team (`IdxVec<TeamId, _>`) array by one
  entry at its reset value, and initializes the slot as C++ initializes an open slot (`Open`,
  team and player `init`, never alive), played by the barbarian slot's controller (the game's own
  AI) until its creator hands it another. `Game::add_player(leader, civ)` and
  `Game::add_player_advanced(team, leader, civ)` (C++ `addPlayer`/`addPlayerAdvanced`) bring a
  new slot alive and return it; `crusade_host_slot` reuses a freed Host slot or adds one.
- **The inventory is the save lists.** `Persist` has a `grow` method that `persist_struct!` and
  `persist_enum!` generate from the same field lists as `write`/`read`; containers recurse, and an
  `IdxVec` keyed by `PlayerId` or `TeamId` pushes fresh entries (`Persist::fresh`: zero, `false`,
  `None`, empty; an inner array by an info type sized like its neighbour). `save::grow_game`
  destructures `Game` exhaustively like `write_game` and adds the vectors that are per-slot but
  not keyed by an id (`rank_player`, `rank_team`, `Team::tech_share_count`). So a per-player
  field added to a saved struct grows with no further code. An empty per-slot array is storage
  not sized yet (a placeholder `Player::default()`) and stays empty.
- **Ids.** New ids come after every existing one, the wild factions' included: their slots are
  stored (`GameSetup::barbarian` and `GameSetup::wild`), not the last ids. Code says what it means instead of using
  index ranges: `civ_player_ids()` / `civ_team_ids()` (every slot but the wild factions', in id
  order), `is_civ_player_slot` / `is_civ_team_slot`, `turn_order()` (the civ slots in id order,
  then the four wild factions, who move last). `player_is_barbarian` and `team_is_barbarian` mean any
  of the four; compare with `barbarian_player()` only for the Barbarians themselves. Only `game_init`'s start-up steps,
  which run before any slot is added, index the civ slots as `0..num_civ_players()`.
- Ids are `u8`: a game holds at most 255 slots. Per-turn loops visit only the slots the game
  has: no dead spare slots.
- Controllers keep no per-player arrays (the AI's caches are maps by `PlayerId`, rebuilt per
  turn), so nothing outside `Game` needs growing; a loaded game has as many controllers as slots.

## Randomness and determinism

All game randomness goes through `Game::soren_rand` (C++ `m_sorenRand`), map
generation through `Game::map_rand` -- both bit-exact ports of `CvRandom`
(verified against the compiled original, `tools/parity`). Simulation code never
iterates hash maps, reads clocks, or depends on thread scheduling, so a seed fully
determines a game.

## Rules / AI boundary

The C++ rules code calls `AI_*` functions synchronously. In this port:

- decisions go through the `Controller` trait (`controller.rs`): `raze_conquered_city`,
  `choose_event`, `choose_research`, `diplo_vote`, ... with deterministic defaults;
- AI bookkeeping that rules code reads (memory, war plans, contact counters, unit AI
  types) is plain state on the owning object;
- citizen assignment is a new governor (`governor.rs`) used by every player;
- the AI proper (`ffh-ai`) plays turns via `Controller::play_turn`, using only public
  rules APIs (the same moves a player could make).

## Systems beyond FFH2

The game's own systems are modules of `ffh-core` beside the ported classes. Each keeps its state
in `Game` (a container of its own, or fields on `Unit`, `City`, `Player`, `Team`, all saved),
asks its decisions through `Controller` methods, and is described in its own doc:

| System | Module | State | Doc |
|---|---|---|---|
| Armies, waypoints, squads, fleets, muster | `army/` | `Game::armies`, `Game::squads`, `Unit::army`, `City::waypoint`, `Unit::waypoint` | ARMIES.md, MUSTER.md |
| Engagement combat (land battles) | `engagement/`, the `ffh-battle` crate | `Game::battle_reports`, `Game::squads` | ENGAGEMENTS.md, SIEGES.md |
| City guards, sieges | `city/guards.rs`, `city/siege.rs`, `engagement/siege.rs` | fields on `City` | SIEGES.md |
| Soldiers' careers (archetypes, spheres) | `unit/training.rs` | `Unit::has_promotion` | PROMOTIONS.md |
| Auras | `unit/auras.rs` | `Unit::aura_promotions` | PORTING.md, "Spells without micromanagement" |
| Inspiration | `player/inspiration.rs` | `Player::inspired` | PORTING.md, "Inspiration" |
| Land mana | `mana.rs` | `Player::land_mana` | PORTING.md, "Mana needs no node" |
| Barbarian bands and starting dens | `game/barbarian_bands.rs`, `game/start_dens.rs` | none of their own | BARBARIANS.md, START.md |
| The strongholds and their Wonders | `deck/mod.rs` | `City::wonder` | STRONGHOLD_WONDERS.md |
| Crusades and loans | `crusade/` | `Game::crusades`, `crusade_reports` | CRUSADE.md |
| The Armageddon deck | `deck/doom.rs`, `deck/doom_cards.rs` | `Game::doom` | DECKS.md |
| The Armageddon ending and the lifeboats | `armageddon.rs` | `Game::armageddon` | ARMAGEDDON_ENDING.md |
| The Wonders', cards' and world rituals' content | `ffh/cards/`, `ffh/world_rituals*`, `ffh/world_ritual_spells/` | `Game::area_effects`, `delves`, fields on the objects | CARDS.md |
| Governors | `governors.rs` | fields on `City`, `Player` | GOVERNORS.md |
| Workers under the governed civics | `workers.rs` | `SelectionGroup::automate_type` | WORKS.md |
| The sea: range, boats, wear, seas, lanes, outposts | `naval.rs`, `seas.rs`, `outposts.rs` | `Map::seas`, fields on `Unit`, `City` | NAVAL.md |
| City specialties | `city/specialties.rs` | fields on `City` | SPECIALTIES.md |
| Gifts and demands | `tribute.rs` | `Player::tributes` | HUMAN.md, "Deals" |
| Trade routes and caravans | `trade/` | `Game::routes`, fields on `Player`, `City`, `Unit` | TRADE.md |
| Raids, raid wars, casus belli | `raid.rs`, `raid_war.rs`, `casus_belli.rs` | `City::sally`, `Team::raid_war`, `Team::casus_belli` | RAIDS.md |
| Vassal mandates and the blob | `vassals.rs` | `Team::vassal_mandate`, fields on `Team`, `Player` | VASSALS.md |

How they attach to the ported rules:

- **Turn processing calls each system by name**, one line each with its place in the order
  explained: the game turn in `game/turn.rs` (`crusade_do_turn`, `doom_clock_tick`,
  `doom_do_turn`, `armageddon_do_turn`, `area_effects_do_turn`, `seas_refresh_all`), the player
  turn in `player/turn.rs` (Inspiration, vassals, army sync, commissions, waypoints, fleets,
  caravans, raids, governance, the muster pool around the cities' turns; then, before the units'
  turns, sieges, sea, seas, lanes and trade routes, and after them auras), a city's death in
  `city/turn.rs`.
- **Passive effects are data.** A Wonder or card that only uses existing effect keys is a data file;
  spells and Armageddon cards are found by name through registries (`ffh/cards/mod.rs`,
  `deck/doom_cards.rs`), like the ported Python callbacks (`ffh/dispatch.rs`).
- **The battle resolver is pure** (the `ffh-battle` crate, re-exported by
  `engagement/formation.rs`, never sees `Game`): the engine builds its inputs, it returns the
  outcome, and the engine applies it.
- **A rule is asked in one place.** The convention for a capability a system changes (may this
  unit enter this plot, is this attack a battle, is this city a port, do these teams have a
  truce): one `Game` method that the ported predicate, the path finder, the AI and the views all
  call, so a system that changes the answer changes that method. `engage_applies` is the model:
  one predicate decides between the duel (`unit/combat.rs`: sea, air, captures) and a battle.
  Not there yet: the cards' terrain and movement rules are tested inline in the ported
  functions, each site marked `// Card:` (a Causeway is asked about in nine files), and the
  sea's range search and `unit_can_move_into` disagree on whether ships pass a Causeway. New
  work adds the method instead of another inline test.

**No rule is computed outside `ffh-core`.** The host's views and the browser client show what
`Game` methods answer; a number a screen needs (a threshold, the turns until an effect, what a
click may do) is a field of a view, computed by the rules' own function. Known exceptions
(2026-11): the requirement lines of the static help (`view/help/`, written by hand beside
`city_can_construct`), and the client's help topics, whose prose states rules (their numbers come from the data). In `ffh-ai`, the estimate of a strike runs
the rules' forecast (`forecast.rs`), while `combat_sim.rs` still sizes a land force on the march
with the duel's odds, which land combat no longer uses: an open AI item (docs/AI.md, "Field
armies").

## The game log

`Game::log` (`log.rs`) holds what the players are told. An entry says who receives it and what
it is, so that nothing reads its wording: `player` (one player), or for a message to several an
`Audience` computed where it is logged, as C++ tests each player when it sends (those who have
met both teams of a war, who have revealed the city, the voting members, everyone; `Tools` for
tools and the observer only); a `LogMark` for the map marker of a located message (a city taken,
a loss, a kill, a retreat) and a `LogTag` for what a client links (a battle's report, a ritual's
news). `GameLog::msg` with no player is for tools only: a message for players states its
audience (a test in ffh-core fails on a literal `None`). The log is saved with these.

## Human play (ffh-play)

`crates/ffh-play` (design: `docs/PLAY_DESIGN.md`, use: `docs/HUMAN.md`) adds a human player
without changing the rules engine:

- **Game thread.** One `Session` owns the `Game` and drives it as the exe does: `advance` calls
  `update()` until the human's control point; `execute` applies a command between `update()`
  calls (ports of `CvNet*::Execute` and the exe helpers that send them), then lets the game
  settle. Front-ends talk to that thread; the game is never shared.
- **Decision policy.** The human slot's controller (`HumanController`) defers what C++ asks with
  a popup whose "no answer" the rules already handle (production, research, events, elections,
  votes, crusade pledges) and asks an `Answerer` synchronously where no answer would lose
  information (a free tech, promotion or resource, a captured or acquired city, an offer, a loan, a
  crusade's draft, a lair's outcome, taking control). `POLICIES` in `ffh-play/src/human.rs` is the
  list. AI work C++ also runs for humans goes to a private advisor `Ai`.
- **Purity.** Reads of `&Game` never change later results or save bytes: ffh-core's `&self`
  functions write no game state. Two things are written by reads and neither is state: the path
  finders are scratch (path.rs "No reuse"), and `Game::sea_range` caches the sea's range fields
  and the outposts' network, derived from the cities and the map, cleared by the setters that
  change them and never saved (naval.rs, "The cache"). A read from that cache must equal a fresh
  computation: the runners' invariant checks compare the two (`sea_range_cache_stale`,
  ffh-harness). `tests/purity.rs` checks the save bytes around a noisy client that issues every
  query, and the city screen.
- **Saves.** A save is `Game::save()` bytes plus a JSON sidecar with the session's own state (the
  journal position, the latest messages, the session's automation flags). The rules' state is all
  in `Game`, the human's queued event popups included (`Player::event_popups`), so a save loaded
  without its sidecar plays on the same. Saves taken at a human control point resume
  exactly (the human plays slot 0, before any AI acts that turn; ffh-ai caches are per turn).
- **Journal.** One JSON line per input (command, decision answer) stamped with `(turn, slice)`,
  plus a checksum checkpoint per turn; `ffh-play replay` re-plays it and stops at the first
  difference.
- **The human's slot can move.** FfH's `reassignPlayerAdvanced` (Impersonate Leader, the
  "switch civilizations" event, the High to Low challenge) moves the human flag and controller to
  another slot, and the active player with it (ffh-core, as C++); the session follows after every
  rules call.
- **Soak.** `ffh-play soak` lets `ffh_ai::Ai` play the human slot through the session over a
  settings matrix (each game in a child process, ffh-stress's invariant checks every 5 turns), so
  the rules' human-only branches run before people play; failures print a repro command.
- **Views and queries.** Clients read the game only through protocol queries (`query.rs`,
  `view/`), answered from the human team's side: `view/fog.rs` holds the
  only visibility predicates (revealed and visible plots, invisible units, revealed cities, met
  players). The log's entries reach the human by their recipients ("The game log"), not by
  their text. Path previews use a session-owned interface path finder, never the game's. A turn
  report diffs a fog-filtered snapshot taken at the end of the human's turn against its next
  control point. Queries can also be served inside a blocking decision (`Answerer::ask_with`).
- **Transports.** One JSON envelope (`cmd`, `q`, `answer`, `session`) over three transports:
  `ffh-play agent` reads JSON lines from stdin on the game thread itself; `ffh-play serve` runs a
  std-only HTTP/1.1 server (127.0.0.1, a thread per connection) whose GET requests are served
  from a published status and cached view and map, and whose `POST /api` envelopes go over a
  channel to the game thread; `transport::web` is the same `/api` without threads or sockets, one
  request at a time, for the engine compiled to WebAssembly (`crates/ffh-web`) that the public
  static site runs in a Web Worker (docs/WEB.md). A blocking decision raised inside a rules call
  reads the same input (the next lines, the same channel, the requests the page queues), so it is
  answered while the command that raised it waits. A panic on the game thread is caught and
  reported with the replay command (on wasm it aborts and the page restarts the engine).
- **Browser client.** `crates/ffh-play/assets/` (embedded with `include_str!`, served by
  `ffh-play serve`, and copied into the static site): vanilla ES modules, no build step and no
  external code. It only renders what the engine computes (fog, legal actions, odds, paths,
  turns) and sends the same commands as the agent. The map has three renderers (`look.js`,
  `?renderer=`): the HD-2D map, the default (`r3d/hd2d/` on the WebGL2 3D renderer `r3d/`,
  docs/HD2D.md, docs/R3D.md), loaded on demand; the isometric 2.5D map (`iso.js`, docs/ISO.md),
  deprecated and no longer an Options choice, drawn only where the HD-2D map cannot run or with
  `?renderer=iso`; and the flat, sprite-less debugging map (the other Options choice), drawn on a
  `<canvas>` in offscreen chunks redrawn where the map changed, in the classic interface of the
  pixel art (docs/ART.md). Checked by `tests/web.rs` (files and
  imports), and with node by `tools/web-check.sh` and `tools/web-api-smoke.mjs`.

## Saved games

`ffh-core/src/save/` (replaces C++ `read`/`write`): `Game::save(&self) -> Vec<u8>` and
`Game::load(d, &bytes) -> Result<Game, LoadError>`. std-only binary format: magic `FFH2SAVE`,
format version, a fingerprint of the static data (type count + hash of the type names of every
info table, plus the fixed array lengths; a save made with other data is refused except for
leaders appended after its exact original leader-name prefix), then every
`Game` field in declaration order (varint integers, length-prefixed strings/vectors, tagged
options; slabs keep their ids and next id). Encoding details: `save/io.rs`. The format is version
119 (`save::FORMAT_VERSION`, whose comment lists what each version changed); 95 to 118 load too, older
saves are refused.

Appending leader definitions needs no state migration: saved leader references are scalar
indices, and mutable state has no arrays sized by the leader table. Loading still rejects
removed, renamed or reordered leaders, changes to every other table, and layout mismatches.

- Everything mutable is saved. The one derived cache, `Game::sea_range` ("Purity" above), is not:
  a loaded game starts with it empty and fills it on demand, to the same values.
- Not saved: `d`, `controllers` (a loaded game has `NullController`s: the caller re-attaches
  its controllers, as after `Game::new`), `map_script` (only used by `game_init`),
  `telemetry` (observation only, docs/TELEMETRY.md; off in a loaded game), `combat_notes` (a
  debugging record, off after a load), the path finders (scratch storage for searches), and the
  markers that are empty or false between rules calls (`spell_target`, `dying`, `escorting`,
  `calling_summons`). The list is `save/mod.rs`'s module comment.
- Resume guarantee: a game saved at a turn boundary (`Game::at_turn_boundary()`: no player's
  turn active, so the next `update()` starts the next game turn) or right after `game_init`,
  loaded with fresh controllers and continued, plays out exactly like the uninterrupted game
  (`crates/ffh-ai/tests/save_resume.rs` checks sync checksums and byte-identical saves every
  turn). This relies on controllers keeping no state that matters across turns: any cache a
  controller keeps outside `Game` must be keyed by game turn (or otherwise recomputed) so that
  a fresh controller decides the same way. Mid-turn saves restore the rules state exactly but
  not the controllers' memory of what they already did this turn.
- Every saved struct is written by exhaustive destructuring, so adding a field fails to compile
  until the save code lists it (bump `save::FORMAT_VERSION` when the layout changes, and raise the
  oldest version `Game::load` accepts unless it can still read the old layout). The same
  lists grow the state when a player is added mid-game (above).
- A save holds as many slots as the game had when it was saved: the arrays are length-prefixed,
  so a game with players added mid-game loads like any other.

## Python

FFH2 implements much of its content in Python (spells, events, per-turn effects,
lairs, rituals). These are ported to Rust under `ffh-core/src/ffh/`, dispatched by
the callback names stored in the data (`PyResult`, `PyRequirement`, `PythonOnMove`, ...),
resolved once at startup instead of `eval`-ing strings per call.

## Verification

- Data: integration tests spot-check loaded values against the data files; loading must
  produce zero warnings (unknown types, enum-order mismatches).
- Parity: `tools/parity` compiles self-contained DLL sources (CvRandom, CvFractal)
  unmodified against stubs and generates fixtures the Rust tests compare against.
- Simulation: autoplay soak tests (no panics, invariants hold), determinism tests
  (same seed -> same final state hash), and benchmarks (turn time at late game).
- Stress: `ffh-stress` plays AI games over the settings matrix (also on a build with debug
  assertions and overflow checks) and cross-checks city/unit/group/area/team bookkeeping.
