# Performance

Where the CPU time of a game goes and how to cut it. The workload
that matters is AI self-play: `ffh bench` / `ffh autoplay`, the AI batches (`ai_metrics.py`,
docs/AI.md), `ffh-stress`, `ffh-play soak`, and the AI turns of the browser client
(WebAssembly). Figures are CPU time on this container (4 shared cores), from `ffh bench`.

## Rules for performance changes

1. **Play may change.** A speed-up need not keep the games bit-identical (decided: the owner,
   2026-12-05): a path search that breaks ties differently, or a path followed instead of searched
   again, is fine. `tools/agents/perf-ab.sh same` shows whether and where games differ, when that
   is useful to know (docs/AGENTS.md, "Performance A/B").
2. **`&self` is pure.** Code reached through `&Game` writes no game state (the path finders are
   scratch storage, not saved; path.rs, "No reuse"), so skipping, adding or reordering a read
   changes nothing else. Keep it that way: a
   cache must be filled from `&mut` code, or be a memo within one call whose inputs cannot change
   during it (`PathCallbacks::from_memo` and `DefenseMemo` in `path.rs`). The one exception is
   `Game::sea_range`, filled by reads and checked against a fresh computation by the runners'
   invariants (docs/ARCHITECTURE.md, "Purity").
3. **A change meant to make the AI decide differently is an AI change** (CLAUDE.md): an AI that
   remembers failed targets is measured by docs/AI.md. Differences that only come from doing the
   same work faster (ties, a path found once and followed) are not.
4. **Timing**: `tools/agents/perf-ab.sh time` holds every CPU slot and the build lock, alternates
   the two builds and reports the child's CPU time. Whole runs drift by 5-20% between sessions on
   this host (contention that `steal` does not show): compare builds only within one session, by
   the median of the per-round ratios. `ffh stats`, `ffh bench` and `ffh autoplay` report each
   turn's CPU time beside its wall clock (the turn-time budget is read in it). `tools/perf-stacks.py` reads `perf` call stacks (only the
   cpu-clock event exists in this VM; `apt-get install linux-tools-6.8.0-31-generic` provides
   `/usr/lib/linux-tools-6.8.0-31/perf`).

## Where the time goes

Seed 1, 8 civs, standard, 400 turns (config D1), inclusive share of the CPU samples; "after" is
the same work in the October 2026 build as a share of the old total (the new total is about 49%
of the old):

| | before | after |
|---|---|---|
| the AI controller (`play_turn`, incl. the moves it orders) | 71% | 30% |
| rules path searches (`generate_path`) | 39% | 9.3% |
| - `pathValid`, of it the danger scan `AI_getPlotDanger` | 24% (18.5%) | 2.9% (2.0%) |
| - `pathCost`, of it the range defense | 12% (8.2%) | 4.2% (0.9%) |
| the AI's reachability flood (`reach::Flood`) | 20% | 7.0% |
| type lookups by name (`Registry::lookup`) | 2.2% | 0.5% |
| plot-group updates (`plot_update_plot_group_player`) | 4.9% | 2.0% |

On an 18-civ huge map (H1: seed 3, 300 turns) the plot groups were 15.5% before: every city
founding or capture runs a game-wide update that visits every plot for every player, the C++
design.

Whole games, interleaved in one session (3 rounds each):

| | before | after | |
|---|---|---|---|
| D1: 8 civs, standard, 400 turns | 40.5 s, 100 ms/turn | 19.9 s, 48.6 ms/turn | -53% (-49% to -53% in 3 sessions) |
| H1: 18 civs, huge, 300 turns | 69.7 s, 228 ms/turn | 36.9 s, 120 ms/turn | -47% (2 sessions) |
| huge-map setup (1 turn, median of 8) | 1144 ms | 993 ms | -13% |
| data load (`ffh data`, median of 8) | 243 ms | 187 ms | -23% |

(This host ran 20-35% slower in those sessions than on a quiet morning, when D1 took 33 s;
the ratios hold.)

## Before the game's own systems (master `9be40af`)

`ffh bench`, 8 civs, standard map, 400 turns, CPU-exclusive on this container, before the sprint
of the owner's design spec "FfH Culture Actions & Army Combat" (2026-10-29): seed 1 19.2 s (48.1
ms/turn, slowest 197 ms), seed 2 24.1 s (60.3 ms/turn, slowest 235 ms); no crashes.

## Done (October 2026)

Each change alone against the base, D1, median of 3 interleaved rounds:

| change | where | CPU |
|---|---|---|
| `pathValid`'s parent part (danger scan, territory and move-through tests) once per expanded node instead of once per child | `path.rs` (`path_valid_from`, `PathCallbacks::from_memo`) | -28% |
| AI flood: per-run memo of the plot-only tests; early stops for callers that only need the nearest turns (garrison, approach, caster); no expansion at the turn budget | `ffh-ai/src/reach.rs`, `units.rs`, `campaign.rs` | -11% |
| range defense: per-axis wrap, row walk, skip the checks that cannot raise the best; `pathCost`'s defense modifiers memoized per search; route tests first | `plot/units.rs`, `path.rs` (`DefenseMemo`) | -10% |
| hot predicates: the 9 promotions with a combat mod listed at load; `isAlwaysHostile` once in `isEnemy`; empty-plot early returns | `unit/combat.rs`, `unit/movement.rs`, `utils.rs`, `plot/units.rs` | -9% |
| workers: AI build bans resolved once per search, build-independent parts of `build_value` memoized; casting: one castable-spell list per unit | `ffh-ai/src/workers.rs`, `casting.rs`, `magic.rs` | -7% |
| plot groups: cheap tests before the per-plot heap arrays, flood fill on plot indices, buildings without an effect skipped in bonus processing | `plot/ownership.rs`, `plot_group.rs`, `city/buildings.rs` | -2% (H1: -13%) |
| the first View of a turn is only its header (`View::header`; the analysis once, after diplomacy) | `ffh-ai/src/view.rs`, `lib.rs` | -0.3% (rounds 1.016 0.997 0.914: noise) |
| XML element names interned; no per-player unit counts on empty plots in `plot_process_area` | `ffh-data/src/xml.rs` (since removed: the data is JSON, `data/json`, commit `4186a328`), `plot/geography.rs` | data load -23%, huge-map setup -13% |

Checked: `perf-ab.sh same` IDENTICAL on D1-D4 and V1-V4 and the 3 soak games (save hashes too),
the test suite, `ffh data` 0 warnings; each change reviewed for a state in which it could differ.

Measured and left out: a bool early-exit `AI_getPlotDanger` (-6% alone, nothing measurable after
the `pathValid` memo, and a second copy of a ported function); skipping feature growth for
features no neighbour has and the cultural-owner city loop for a lone non-vassal team (about 1%
together by samples, not measurable).

## Done (December 2026): the battle forecasts' copies of the game

Phase 1c (docs/AI_ARCHITECTURE.md) put the strike on the assault forecast
(`engage_forecast_assault`) and raised the games' CPU by about a third. A throwaway wall-clock
profile of master `5eaa0e4` (seeds 1, 3, 4, 8, 9, 11; Standard, 6 civs, 300 turns, telemetry off;
331 s inside the games) found the battle forecasts at 60% of it: the assault forecasts 108 s,
the waves 80 s, the single-battle forecasts 11 s. Of the assault's 108 s, 73 s went to copies of
the game: a battle plan whose battle calls summons plays them in a copy of the whole game, made
by a save and a load (19.6 ms each, 3,745 of them). Building a plan otherwise took about 0.2 ms
(the defender's squad pick, the set-up), and sampling the 184,000 battles took 2 s. A forecast
also built every plan twice when the AI looked again with more runs (175 second looks, 21 s).

Three changes, the same games (below):

| change | where |
|---|---|
| a copy of the game by cloning its saved fields, the same as a save and a load (`Game::scratch_copy`; a test checks the saved bytes) | `save/mod.rs` |
| the plans of one forecast that call the same summons share one copy (`SummonCopies`, a memo of 2 within one call; 82% of the copies were the same as one made before) | `engagement/preview.rs` |
| the 20-run look and the 60-run look of an assault in one call, the plans made once (`engage_forecast_assault_staged`, `forecast::forecast_staged`) | `engagement/preview.rs`, `ffh-ai/src/forecast.rs` |

Timing: `ffh stats`, seeds 1-24, Standard, 6 civs, 300 turns, Quick, telemetry off. Each game
held one CPU slot, the base and the change of a seed run next to each other. The host load was
4.0-10.8 (median 7.6) on 4 cores, so a turn's wall clock ran 1.1-1.5 times its CPU time
(median game).

| | base `5eaa0e4` | change `8c7ddea` | before 1c `7794856` (seeds 1-12) |
|---|---|---|---|
| CPU a game, median (sum of 24) | 41.4 s (1,134 s) | 29.2 s (705 s) | 32.5 s |
| change / base, median of the 24 per-seed ratios | | 0.642 (0.38-1.00) | |
| slowest turn, wall clock: median game (worst) | 3.6 s (13.0 s) | 0.76 s (4.0 s) | 1.3 s (4.0 s) |

Seeds 9 and 4, one change at a time: the second looks in one call took 101.7 -> 84.3 s and
51.2 -> 51.1 s; adding the shared copies took them to 58.2 s and 30.4 s; adding the copy by
cloning took them to 53.8 s and 29.1 s. Huge maps (`ffh autoplay`, 300 turns), base -> change:
11 civs, seed 1, 207 -> 100 s (slowest turn 118 s -> 10.5 s); 18 civs, seed 3 (H1), 437 -> 266 s
(turns over 5 s: 23 -> 2).

Checked: `perf-ab.sh same` IDENTICAL on D1, D3 and D4, and on soak games 22 and 24 (save hashes
too). Soak 25 panics at turn 275 on both builds, a vassal open-borders invariant, not this change.
The `ffh stats` output apart from its timings (every snapshot, event and outcome) was identical
on all 24 seeds, and the two Huge games were identical turn by turn (units, cities). The guardrail
(`ab.sh`, seeds 1-12) showed the same games; the test suite passed.

Left: copies outside the assault. The single-battle forecasts get no memo, and the waves share
copies only within one call. After the change, copies made outside the assault took 31 s over 12
games (5,381 copies of 5.8 ms).

## Done (December 2026): Layer 1's estimate every turn

Layer 1's `lost` (`oracle::city_threat`) for every city, computed every turn, cost 1.71 times the
game's CPU (docs/CALIBRATION.md, "Layer 1's `lost`"). It ran only with telemetry, so no gate could
read it.

`FFH_THREAT_COST=oracle ffh bench` times the estimate for every city of the player before each
civilization's turn and reports it against the game's own time, in the same games. It used seeds
1-12, Standard, 6 civs, 300 turns, telemetry off, on base `f3bb2c9`.
- The estimate took 0.694 of the game's own time (median of the per-seed ratios; 472 s against
  502 s in all).
- 54% of that (257 s) was copies of the game for battle plans with summons or on-kill units.
  Each waves forecast kept its own `SummonCopies` memo of 2, and the plans of one band's union
  thrashed it. 45-63% of a pass's copies had been made before in the same pass.
- The bands' forecasts took 356 s; a union took 22-35 ms.
- The approach baseline took 0.2%.
- Repeats across turns were about none, because the forecast seed holds the turn.

The changes:

| change | where |
|---|---|
| the copies are shared across one pass: `ForecastCopies` borrows the game, keeps 8 copies and drops the least recently used; `predict::oracle` makes one per pass | `engagement/preview.rs` (`engage_forecast_waves_shared`, since folded into `engage_forecast_waves_staged`), `ffh-ai/src/forecast.rs` (`holds_ask`) |
| a forecast's own memo keeps the copy it found again, rather than the older one | `engagement/preview.rs` (`SummonCopies`) |
| `forecast::HoldAsk`: a forecast for the bands only, the garrison as it stands, fewer runs, and an early stop once a forecast decides the caller's question (unions first) | `ffh-ai/src/forecast.rs` |
| `oracle::defence`: the read a gate on `lost` needs. It skips the forecast where the approach decides the bar, and otherwise reads 10 runs and stops at the bar. | `ffh-ai/src/oracle.rs` |

The answers are the same.

| | ratio to the game's own time: median (range; all games) | slowest turn of the pass: median game (worst) | copies made, seeds 1, 4, 6, 9 |
|---|---|---|---|
| `city_threat`, its own copies | 0.694 (0.94 in all) | | 18,235 |
| `city_threat`, shared copies | 0.303 (0.21-0.36; 0.290) | 346 ms (1.27 s) | 5,111 |
| `defence`, 40 runs, bar 100 | 0.128 (0.066-0.236) | | |
| `defence`, 10 runs, bar 64 | 0.083 (0.038-0.206; 0.119) | 207 ms (0.98 s) | |

Over the 12 seeds, the shared pass made 8,355 copies and found 24,465 again.

Read separately at each of three decisions (the defence step, measured and not kept) rather than
once a pass, the same read cost 1.17 times the game's CPU. That was measured in the same games
(1.02-1.54; +26% in all), and the slowest turn of the median game went from 0.58 s to 0.89 s.
Each read made its own copies, and the approach baseline was rebuilt about 2,700 times a game.

Checked: `ab.sh` seeds 1-12 against `f3bb2c9` played the same 12 games (identical checksums),
and the test suite passed.

## Done (December 2026): the military allocator's plan

The allocator's defence job (`ffh-ai/src/military_alloc.rs`; docs/AI_LOG.md, "The military
allocator's defence job, bounded") prices a city by Layer 1's forecast with the groups it could
send. Its first version cost 9.4-35.9% of the game's own time (median 11.6%), over the 10% that
a change brings its own bound for. `FFH_THREAT_COST=alloc ffh bench` times its plan before each
civilization's turn, on a view of its own, carried out by nobody.

| change | where |
|---|---|
| the alarm at its exact gain bound: `lost_with` is never under the floor no defence lowers, so the alarm is `max(BAR, floor + MIN_GAIN)`, read by `oracle::lost_reaches` (stopping at the bar) before any `lost_with` | `ffh-ai/src/military_alloc.rs`, `ffh-ai/src/oracle.rs` |
| only the groups offered are flooded, and a city with none offered is left before any forecast | `military_alloc::candidates` |

- The plan took 6.6-12.0% of the game's own time on seeds 1-6 (median 6.75%). The plans of a
  game's slowest turn took 21-132 ms (166-582 ms before).
- Whole games on seeds 1-24, base and new back to back: the median per-seed CPU ratio was 1.064
  (0.879-1.262). The games diverge, so the ratio includes their own spread.

## Done (December 2026): the turn-time budget

The budget (docs/AI_ARCHITECTURE.md, open question 3, adopted by the owner on 2026-12-06):
Standard, 6 civs, at most 100 ms of CPU a turn (the median game of seeds 1-24), its slowest turn
at most 1 s in the median game and 2 s in the worst; Huge, 18 civs (H1: seed 3, 300 turns), at
most 1 s a turn, its slowest turn at most 5 s, no turn over 5 s.

**The instrument.** `ffh stats` (`cpu_ms_per_turn`, `slowest_cpu_ms`), `ffh bench` and
`ffh autoplay` (each turn's line and the summary, with the turns over 1 s and over 5 s) now
report the CPU time of each turn, the thread's own (`/proc/thread-self/schedstat`), beside the
wall clock. On this loaded host a game's wall clock ran 1.0-2.4 times its CPU time, and a single
slowest turn up to about 3 times (seed 9's base: 2.26 s against 0.76 s), so the CPU time is the
figure an A/B can compare. Since 2026-12-08 the budget is read in CPU time, every line of it
(docs/AI_ARCHITECTURE.md, open question 3); the figures below give the wall clock too, and the
budget was met either way. `perf_ab.py same` ignores the new field of the turn lines.

**The base.** Master `84c1fba` with the instrument, alone (seeds 1-24, Standard, 6 civs, 300
turns, Quick, telemetry off, one CPU slot a game; load 1.4-9.8; H1 by `ffh bench`):

| | base `84c1fba` | budget | |
|---|---|---|---|
| Standard: CPU a turn, median game | 92.7 ms | 100 ms | within |
| Standard: slowest turn, CPU: median game (worst) | 664 ms (2,493 ms, seed 24) | 1 s (2 s) | worst over; 8 of 24 games over 1 s |
| H1: CPU a turn | 947 ms | 1 s | within |
| H1: slowest turn, CPU (turns over 5 s) | 11,985 ms (2) | 5 s (0) | over |

A profile of the base (seed 9, its slowest game: 62.9 s of CPU) put 45.6% of the samples in the
field rule's waves forecasts (`forecast::decide_turn`: hunt, `attack_adjacent`, garrison) and
40.3% in battle plans (`engage_plan_finish`). Inside those: the copies of the game a plan with
summons plays them in 13.3%, and dropping them about 12% (cloning and dropping every plot's heap
vectors: `Map::clone` 10.7%, the plots' drop 10.8%); each fighter's battle spells 12.8% (every
spell of the game scanned, for each fighter of each plan); the defender's squad pick 19.0%; the
bands' single-battle forecasts (`units::band_goes`) 10.7%. A second look of the waves (60 runs
where the first 20 fall within 200 per mille of a bar) made every plan and copy again.

The changes, each giving the same answers:

| change | where |
|---|---|
| the map's plots copied on write: `Plots` holds each plot behind a reference count and copies it when it is first written, so a copy of the game (`Game::scratch_copy`) shares the plots it does not change instead of cloning and dropping them all (the saved bytes are the same) | `plot/mod.rs`, `map.rs`, `save/state.rs` |
| the waves' 20-run and 60-run looks in one call, the plans made once and the first runs not played again (`engage_forecast_waves_staged`, as the assault's staged forecast) | `engagement/preview.rs`, `ffh-ai/src/forecast.rs` |
| a fighter's battle spells read from the spells that can be one (`GameData::battle_spells`) | `ffh-data/src/lib.rs` |
| the movement specialty's test, asked by every move cost (`specialty_fast_plot`): the plot's owner first, then only the team's cities | `city/specialties.rs` |
| the promotions' battle values read per fighter and per pair from the promotions that have one (`GameData::battle_promotions`), and the classes a unit upgrades to (`GameData::upgrade_classes`) for `city_all_upgrades_available` | `ffh-data/src/lib.rs`, `engagement/stats.rs`, `arms.rs`, `more_cards.rs`, `city/production.rs` |

After the first three, the same seed's profile had the copies at 4.0% and their drop at about 2%,
the battle spells at 1.8% and the waves at 30.4%; the specialty test then took 6.7%, the
promotion scans about 4% and the upgrade test 3.4%, which the last two changes cut.

Timing: base and change of each seed back to back, one CPU slot a game (`ffh stats`, seeds
1-24, as above; load 4.0-8.9, median 7.9), and H1 by `ffh autoplay` back to back:

| | base `84c1fba` | change | budget |
|---|---|---|---|
| Standard: CPU a game, median (sum of 24) | 26.6 s (724 s) | 21.1 s (529 s) | |
| change / base, median of the 24 per-seed ratios | | 0.774 (0.56-0.95; 0.730 in all) | |
| Standard: CPU a turn, median game | 88.9 ms | 69.7 ms | 100 ms |
| Standard: slowest turn, CPU: median game (worst) | 678 ms (2,789 ms; 6 games over 1 s) | 289 ms (580 ms; none over 1 s) | 1 s (2 s) |
| Standard: slowest turn, wall clock: median game (worst) | 907 ms (5,576 ms) | 428 ms (1,464 ms) | |
| H1: CPU of the game; a turn | 280.8 s; 933 ms | 206.7 s (0.736); 686 ms | 1 s |
| H1: slowest turn, CPU (turns over 5 s; over 1 s) | 12,007 ms, turn 199 (1; 143) | 3,789 ms, turn 178 (0; 101) | 5 s (0) |
| H1: a turn; slowest turn, wall clock | 937 ms; 12,059 ms | 738 ms; 4,036 ms (none over 5 s) | 1 s; 5 s (0) |

**The worst turns.** On Standard every game's slowest turn is now under 0.6 s of CPU (seed 24's
2.79 s -> 0.58 s). On H1 the slowest turn after the changes (turn 178, 3.8 s of CPU; 4.6 s of
wall clock in the base) is the rules' own (a profile of that turn from a save): the Sundering
gives birth to a civilization from released cities (`ffh::cards::world::birth`, 52% of the turn:
each released city's change of hands runs the game-wide plot-group update, and the techs it
gives update sight), and an AI's change of state religion runs that update again (20%). The
game-wide plot-group updates are 53% of the turn; the forecasts are 3%.

Checked: the `ffh stats` output other than its timings identical on all 24 seeds (every snapshot,
event and outcome); the H1 game identical turn by turn (units, cities, checksum, every crusade);
the test suite; `ffh data` 0 warnings.

Left: the defender's squad pick builds the attackers' fighters and the pair table again for each
squad it tries (16.6% of seed 9's samples after the first three changes; `squads.rs`); path
searches 17% of them; on large maps the game-wide plot-group updates a change of hands or of
religion runs (incremental plot groups, "Open: changes play" below; the released cities of a birth
could also share one update, an order of the rules to check first). The browser client
(WebAssembly) is not measured here.

## Open: same game

Rough shares of the CPU before the changes above; a share of what is left is larger.

- **Worker flood, branch and bound** (6.4%): `workers::worker_with` scores every plot of an
  8-turn flood; with the candidate plots and their best builds known first, the flood can stop
  once no unreached plot can beat the best score (it falls with the turns, ties keep the first).
- **`plot_movement_cost`** (now about 8% of samples): split into a part that depends only on the
  entered plot and one per edge, so the flood and `pathCost` can memoize the first.
- **`plot_get_best_defender`** (2.5%): each candidate's defense strength is evaluated once per
  pair comparison; evaluate it once per candidate.
- **Line of sight** (1.4-1.9%): `plot_can_see_displacement_plot` recurses per target cell;
  one table per `plot_change_adjacent_sight` call.
- **Per-plot heap vectors** (about 3% in the per-turn rules): `Plot` holds about 15 `IdxVec`s
  (culture, visibility counts, revealed, plot group, ...), one heap allocation each, so full-map
  walks wait on memory. Map-level arrays per player or team would be contiguous; the save format
  can keep the same logical order. (A flat plot-group array alone measured nothing on top of the
  plot-group changes above.)
- **Starting plots** (about a quarter of a 1-turn huge game): cache the per-plot inputs of
  `player_ai_found_value` that stay fixed during the search (fresh water, best yields per team).
- Smaller: a registry hasher cheaper than SipHash (the remaining `d.ty` / `d.t` lookups);
  `production::best_unit`'s candidates per role from data once; `Map::xy`'s division (3% self, but reading `Plot.x/y` instead measured
  nothing); `plot_group_change_num_bonuses` clones the owner's unit list.

## Open: changes play

These are the largest remaining items. Each changes play, which a speed-up may (rule 1); the AI's
memory of failed moves is also an AI change (rule 3):

- **Follow a found path instead of searching at every step** (about 48% of the search time on
  D1): `continueMission` calls `groupPathTo` once per step and uses only the first plot of each
  path (`group/missions.rs`, `group/movement.rs`). Searching again only when the next step is
  blocked, and once per turn, would remove most of it; the paths then differ as the state
  changes along the way.
- **A path heuristic in the units of the step costs** (about 41% of the search time):
  `pathHeuristic` is `stepDistance * 1000` while a step costs 20,000-60,000, so the A* expands
  nearly what a Dijkstra would. A heuristic closer to the step costs expands far fewer nodes but
  can return other paths (ties, and costs where it overestimates an end-of-turn step). The two
  overlap: together they remove less than the sum.
- **AI memory of failed moves**: workers pick targets the rules' path then refuses (the flood
  ignores `MOVE_SAFE_TERRITORY` and the danger test), and the failed search floods its area
  again on later turns (1.5-2.6%); campaign marches search to the far target at every step (3%).
- **Incremental plot groups** instead of the game-wide update on every city founding or capture
  (15.5% of H1 before the changes above; most of the first turn of a huge map, when every civ
  founds its capital).
- AI caches per turn: rivals' `best_race` in `victory::plan` (3% of H1), city sites per turn
  slice, worker scores shared by a player's workers.

## Build settings

Thin or fat LTO, `codegen-units = 1`, `panic = "abort"` and `target-cpu=native` measured within
noise of the default release profile (the hot code is inside ffh-core, where the default
thin-local LTO already inlines). Profile-guided optimisation (fat LTO, one codegen unit,
trained on 3 games of seeds no benchmark uses) is the exception: 16% less CPU on the base, and
on top of the changes above another 11% on D1 and 15% on H1 (2-3 interleaved rounds, noisy).
It needs the `llvm-tools` rustup component (an `llvm-profdata` of rustc's LLVM), a training run
and two release builds of ~4 minutes each, and the profile goes stale as the code changes, so it
is a pipeline decision (the shared builds of tools/agents, the web build), not done here. The web
build alone uses LTO, without debug info (`tools/web-site.sh`).
