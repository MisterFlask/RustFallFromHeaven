# ffh2-rs

A Rust port of **Fall from Heaven 2** (0.41), the Civilization IV: Beyond the Sword mod:
the rules engine was ported function by function from the mod's C++ DLL and rules Python and is
now evolving into its own game; the AI is new. Base mod only (no scenarios). Headless runners for
AI games, and a browser client for human play (HD-2D map; `docs/HUMAN.md`, `docs/HD2D.md`).

Play in the browser, nothing to install (on a phone too): https://misterflask.github.io/RustFallFromHeaven/
(the browser client with the engine compiled to WebAssembly, rebuilt from master by GitHub Actions; `docs/WEB.md`).

## Why

- **Speed.** FFH2's late game spends most of its turn time in the C++ AI (repeated path
  searches and per-unit plot scans) and in Python callbacks. Here the rules are compiled
  Rust, the Python is Rust, and the AI is designed for bounded cost per turn.
- **A stable base for changes.** One language, typed data tables, deterministic simulation
  (same seed = same game), and tests. FFH2 0.41 is the starting point, not an invariant: the
  game has changed sweepingly since (`docs/PORTING.md`, "Changes from FFH2").

## Layout

| Path | What |
|---|---|
| `data/json`, `data/text` | the game data as JSON with comments (converted from FFH2 0.41's XML and the stock BtS files it inherits; docs/DATA.md), English text |
| `crates/ffh-data` | data/json -> typed info tables (port of `CvInfos`) |
| `crates/ffh-battle` | the 3x3 formation battle resolver the engagements use (`docs/ENGAGEMENTS.md`) |
| `crates/ffh-core` | rules engine: CvGame, CvPlayer, CvTeam, CvCity, CvUnit, CvPlot, CvSelectionGroup, CvMap, map generation, deals, and the rules Python (`src/ffh/`: spells, events, random events, custom functions, CvGameUtils hooks) |
| `crates/ffh-ai` | the new AI (implements `ffh_core::Controller`; `docs/AI.md`) |
| `crates/ffh-cppai` | a port of the FFH2 0.41 C++ AI, kept only as a benchmark for `ffh-ai` (`docs/CPPAI.md`) |
| `crates/ffh-cli` | `ffh` binary: data checks, AI-only autoplay, benchmarks |
| `crates/ffh-harness` | what the game runners (`ffh-stress`, `ffh-play soak`) share: child processes with a timeout, a worker pool, panic capture, the rules' invariant checks |
| `crates/ffh-stress` | `ffh-stress` binary: AI games over a matrix of game settings (speed, handicap, world size, civs, climate, sea level, options, teams, victories), crashes caught per game |
| `crates/ffh-play` | `ffh-play` binary and library: human play (session core, JSONL agent, HTTP server with the browser client; see `docs/HUMAN.md`) |
| `crates/ffh-web` | the engine built to WebAssembly for the static browser site (`docs/WEB.md`) |
| `docs/` | one design doc per area (the table in `CLAUDE.md` says which to read for what): `PORTING.md` (status, changes from FFH2), `AI.md`, `ENTITIES.md` (every unit, building and spell: what it does, how to play it, how far the AI uses it), `ARCHITECTURE.md`, `DATA.md`, `AGENTS.md` (parallel agents), `MUSIC.md` (the browser client's music), `porting/*.md` (C++ function maps), and the rules areas (engagements, armies, sieges, empire, cards, ...) |
| `anim-sprint/` | unit sprite animations (its own project; `anim-sprint/ANIMATING_UNITS.md`) |
| `tools/` | reference fetch, enum/define generators, the data reader for Python (`jsonc.py`), C++ parity harness; `tools/agents/`: infrastructure for parallel agents (shared incremental builds per revision or worktree, a run cache for deterministic games, machine-wide CPU slots, sparse agent worktrees; `docs/AGENTS.md`) |

## Build and run

Rust stable, no external crates.

```
cargo build --release
cargo test --release
./target/release/ffh data                                  # load all the data, report warnings
./target/release/ffh autoplay --seed 1 --civs 4 --size WORLDSIZE_SMALL --turns 100
./target/release/ffh bench --seed 1 --civs 8 --size WORLDSIZE_STANDARD --turns 300
```

Stress runs (each game in a child process; panics, aborts and hangs are reported with the
settings to reproduce them; a checked build adds debug assertions and overflow checks):

```
./target/release/ffh-stress batch --matrix all --seeds 1,2 --turns 400 --out results.tsv
./target/release/ffh-stress run --seed 3 --civs 12 --size WORLDSIZE_TINY --speed GAMESPEED_QUICK --options GAMEOPTION_RAGING_BARBARIANS
CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true \
  cargo build --release --target-dir target/checked -p ffh-stress
```

`--until-supremacy` stops a game once it is decided: a victory, the last civ standing, or one
team holding 1.5x the runner-up's score for 30 turns (counted from turn 200); `--turns` stays the
cap, and the outcome is printed (and reported by `ffh stats` / `ai_metrics.py --until-supremacy`).

The game score is each civ's share of the world: the average of its shares of all people, all
land and all knowledge, in basis points (alive civs sum to 10000; shown as e.g. 25.4% next to the
fair share 100/N %). It replaces FFH2's score on purpose; see `docs/SCORE.md`.

`autoplay` prints one line per turn (time, units, cities, sync checksum) and a final
per-player summary; `bench` prints only the timing summary.

The human-only rules branches get the same treatment from `ffh-play soak`: the AI plays the
human slot through the human-play session (`docs/HUMAN.md`):

```
./target/release/ffh-play soak --jobs 4 --out soak.tsv          # 144 games: 2 seeds x 3 sizes x 6 civs x 4 option sets
./target/release/ffh-play soak run --seed 2 --size tiny --civ kuriotates --options challenges
```

To watch the AI play (and flag its bad play for a bug report with a replayable repro), tick
"Spectate" in the new-game screen: an observed game is the `ffh autoplay` game of its settings
(docs/HUMAN.md, "Watching the AI"; `ffh-play observe` replays a flag headless).

To play a game yourself, run `ffh-play serve` and open `http://127.0.0.1:8642/` in a browser; a
script or an LLM can play through `ffh-play agent`, which speaks the same protocol as JSON lines
over stdin/stdout (`docs/HUMAN.md`):

```
./target/release/ffh-play serve
printf '%s\n' '{"k":"q","q":"text"}' '{"k":"cmd","c":"end_turn","force":true}' | ./target/release/ffh-play agent --seed 3
```

A language model can also set only the strategy and leave the turns to the AI:
`tools/llm-plan.mjs` (docs/AI.md, "Orders from outside").

## Relation to FFH2

The rules were first ported from the C++ line by line, including its quirks (marked `// C++ quirk:`,
so they are easy to find when the rules change), with the same random-number calls in the same
order (the C++ `CvRandom` and `CvFractal` were verified bit-exact against the original source),
and the rules Python the same way. That was where the game started, not something it must keep:
mirroring the C++ is no longer a goal, and ported code is restructured wherever that helps. Rules
changes are made deliberately and listed in `docs/PORTING.md` ("Changes from FFH2"). Besides the
AI (new), the exe's closed-source A* (re-implemented over the DLL's own callbacks), the native
map types (Fractal, Erebus, Erebus Terra and this game's own Marches, `docs/MAPGEN.md`) and the
game score (a share of the world, `docs/SCORE.md`), they now include new game systems: formation
battles and armies (`docs/ENGAGEMENTS.md`, `docs/ARMIES.md`), sieges, raids, governors, vassals,
trade, Wonders held in barbarian strongholds, soldiers' careers, the Armageddon ending and more
(the area docs listed in `CLAUDE.md`).

## Status

The initial rules port is complete (no `todo!()` left in `ffh-core`), was audited line by line
against the C++/Python, and is stress-tested over all game settings (`ffh-stress`, `ffh-play
soak`). AI-only games play end to end; the AI is the main open work (`docs/AI.md`). Details and
changes from FFH2: `docs/PORTING.md`; planned work: `TODO.md`.

Breakaway factions prefer [210 minor leaders](docs/minor-leaders/README.md), ten for each
original civilization, with portraits, backstories, alignments and traits. They are excluded
from starting leader choices. The
[searchable illustrated catalog](docs/minor-leaders/catalog.html) opens locally in a browser.
