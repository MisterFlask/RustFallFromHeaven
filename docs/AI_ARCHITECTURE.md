# AI architecture: estimates on the rules' code, one valuation, allocators

Status: designed 2026-12-04, revised 2026-12-05, and built since at the owner's request of the
same day. "Build status" below says what exists, what was measured and dropped, and what is still
open. The sections after it give the design and its reasons, each saying where the build departed
from it. Section 1 is the diagnosis as it stood on master `6dd01b94` (2026-12-05), which the work
starts from; Appendix A lists each claim of the first draft and what was found.

Status words follow docs/EMPIRE.md and docs/RESOURCE_TECHS.md: **decided** (the owner said so
plainly), **leaning** (a tentative preference to confirm before building), **proposed** (suggested
here, awaiting the owner's word), **open** (unanswered). The owner's request to implement the
design is taken as the word on its proposals; the open questions are in section 12.

## Build status

The measurements are in the docs/AI_LOG.md entries named here, the estimators' in
docs/CALIBRATION.md, the CPU's in docs/PERF.md.

| Phase | What | State |
|---|---|---|
| 0 | the base and the instruments | done: the scorecard (`vital_signs.py` sections 5, 6 and 10, `calibration.py`), the ledger and timing bases, the turn-time budget set and met (section 12, question 3; AI_LOG "The turn-time budget, timed and met") |
| 1a | `oracle.rs`, refactor | done |
| 1b | P1-P4, ledger only | done (section 4.4) |
| 1c | gates on the oracle | the strike moved and kept; the peril gate and the defence step measured, not kept; `garrison_holds` and `sortie_ok` not started (section 4.5) |
| 2 | local fixes | done but for the open items below |
| 3a | per-job executors, refactor | done: `military::JobKind`, one executor per link, in the old chain's order (section 6.1) |
| 3b | the military allocator | the defence job (2026-12-08) and the relief job (2026-12-14) kept (section 6.2) |
| 3c | a second operation | not started; paused (2026-12-14): no counted failure behind it |
| 4a | `valuation.rs`, refactor | done; `research.rs` and `events.rs` keep their own weights |
| 4b | derived values | buildings' happiness, health, food and culture, the workers' improvements, gold on the building and deal scales, and four of the five civic options kept; the rest paused with 3c (section 5.3) |
| 5a | one writer of city orders, refactor | done: `production_alloc.rs`, 14 writers (section 7.4) |
| 5b | demands | `FortifyBuilding` kept (2026-12-08); no other demand kind built: the ladder is still a chain of early returns (section 7.2) |
| 6 | offline tuning | not started, optional; paused |
| 8 | extension points, refactor | done: `ext.rs`, 61 lists (section 8) |

**Phase 1c, the strike.** `campaign::strike_forecast` and the ring test of `build_op` start and go
on by `forecast::decide_assault` (the ledger's `strike3`), which plays the pressing on. Each battle
is ordered by a unit of the squad the rules send, a run cut short by the forecast's bounds is left
out of the estimate, and a battle's launcher rejoins its stack (all kept). The go-on gate was
counted and kept as it reads. Counting the copies instead of the plans in the forecast's bound was
not kept. Open:
- plans made from the run's own state (a quarter of the over-confidence at 60-89%);
- 24 of 649 rejoins refused by the stack's `ai_force_separate`, which this AI never clears;
- a city emptied of what a battle meets but still standing stops the strike for a turn;
- the group assault splits its launcher as the strike did. (The field attacks on a city and the
  field armies' group assault read the assault that presses on since 2026-12-23.)

**Phase 2, local fixes.**
- The raid party's walk: kept (a raid war is declared only with a party at home free to set out;
  `merge_here` leaves the party's units alone; the party's tag is set again after the skip,
  2026-12-14). Reading the war's view at the declaration, keeping the party from taking units, and
  the party walking on at a refusal were measured and not kept. Open: which army is the party (the
  first small one ready, not the strongest), parties overtaken by an escalation while walking, and
  parties that stop being the party.
- The back row past tier 1: not kept. The tier-1 back row leaves out healers: kept.
- The civic cliff: `COMMISSION_OUTRIGHT` measured three times without, not kept; removed 2027-01-01 on the
  owner's order, the saving priced by `COMMISSION_GROWTH`. The
  commerce percentages it exposed, priced 100 times too high, are fixed.
- Vassal waypoints: Defend not kept, Raid not built (section 6.5).
- The governor's yield to defense: kept.
- War and peace churn: a winner keeps a war while its operation is under way
  (`campaign::under_way`), up to 30 turns: kept on judgment. Open: the declaration with the army far
  from its target.

**Phase 3b, next steps.** (0) Read the probes' captures at their firings: Rush and Horde took more
cities from the standard AIs with the defence job (not significant). (1) Price on the defence read's
shared pass (`oracle::defence`) instead of forecasting again per job. (2) Price the operations
already marching and the struck cities' garrisons (`lost_without`), never offered today. (3) The
forecast's horizon is 2 turns (`HOLD_STRIKE_TURNS`): a stack 3 turns out is never priced, nor bands
that come in waves past it. (4) `forecast::holds_in` times a reinforcement by `Reached.turns`, one
turn late for a defender (`Flood::arrival` fixes this for the allocator's own units only). (5) A
city with no defender reads as holding when its forecast is refused, except in the allocator's own
reads (`HoldAsk::empty_falls`). (6) After the relief job: 35 of 52 barbarian falls and 47 of 56
falls to a civilization were of a city whose owner had less force in reach than the enemy next to
it, so the next lever is force, the garrison against the band the rules send, not placement.

**Found while refactoring, fixed in 3b** (2026-12-07): a heal split dropped the healthy part of a
stack out of its operation for the rest of the turn, because the campaign keys its operations by
group at planning time (`Campaign::op_of`). The new group now joins the stack's operation with its
saved mission (section 6.2, step 3).

**Decided or changed since outside the phases:** research values the civic, city and army a tech
opens (2026-12-19; `research.rs`, `research/unlocks.rs`; its own weights, not Layer 2's); the last
gold an AI gives in a deal costs more (2026-12-10; `trade::gold_give_cost`); a culture lifeboat
replaces the cultural victory plan (2026-12-14).

## 0. What changed from the 2026-12-04 draft

- **Robustness first** (decided: the owner, 2026-12-05). Game rules are still changing, so the
  architecture must survive changed numbers and new entities without retuning. This is the
  first requirement (section 2.2) and every layer says how it meets it.
- **The diagnosis was re-run** (section 1.2). Three of the draft's "broken estimators" are
  yes/no gates and were scored as if they were probabilities. The "calibrated" defensive forecast
  has the right average but little resolution in the middle. The forecast's city-attack gap was
  real: most strikes the AI made were forecast near 0%, and a quarter of them took the city.
  `idle@war` counts places, not idleness, so it is the wrong evidence for the military allocator.
- **Shadow prices do not arbitrate between army and economy.** A single exchange rate between
  military power and yields was the closest thing the log has tested (round 7g), and it flipped
  with its weights. The valuation layer covers economic yields only, and its rates come from
  the rules' own conversions where the rules define one (section 5). Military production, including
  defensive and unit-enabling buildings such as Palisades, Walls and Barracks, comes from estimates
  and bounded demand generators (section 7), so pure-economic valuation does not starve
  fortifications.
- **The discrete Posture is dropped** as a price switch: each posture boundary was a cliff.
- **Probes and flavor stay decision overrides** at named extension points (section 8). They are not
  price multipliers.
- **Concentration first.** A second concurrent siege is a separate, measured change, not the
  premise of the military allocator.
- **The raid-war fix targets the party's walk, not the declaration.** The log's last attempt
  before it (2026-11-29) found the fault there.
- **Every phase has two halves**: a refactor, then behaviour changes one at a time through
  docs/AI.md's loop (section 2.4). A refactor need not prove the games unchanged (decided: the
  owner, 2026-12-05).

## 1. Purpose and diagnosis

### 1.1 What the game has outgrown

`crates/ffh-ai` is about 48,200 lines in 99 files. Its foundations are sound: legal play only,
deterministic, no external crates, byte-identical save and resume (`tests/save_resume.rs`), a
battle forecast on the rules' own engagement code (`forecast.rs`), and a measurement stack
(the prediction ledger, `predict.rs`; `autopsy.py`; `vital_signs.py`; the probes).

The game has moved far from Civ4's unit-by-unit model: multi-round squad engagements, city guards,
siege investment, governed cities with empire orders, Muster and commissions with a soldier upkeep
curve, trade Caravans, raid wars, and vassal mandates and waypoints. Much of the AI was written
before these and reaches them through additions to its older decision chains.

### 1.2 What the games show

Re-run on 2026-12-05: master `6dd01b94`, `vital_signs.py --seeds 1-6 --turns 300` with its
defaults (6 civilizations, standard map, the default speed Quick), 90 civilization-games. Six
games are a small sample, and the figures are for orientation. The rules and the AI have changed
since; they are the base the work started from, not today's.

**Where cities fall.** The autopsy's classes are first-match, with `empty` checked before
`army_away`, and `army_away` counts only units beyond 5 plots. So the class table understates the
force that stood near. Crossed from the `city_fell` events instead ("strength" is the rules'
contribution value the autopsy sums; "near" is within 5 plots, outside the city; "owner" in this
table and in the counts drawn from it is the civilization that lost the city):

| | cities | undefended at the first engagement | owner's power under 60% of the captor's | more of the owner's strength near than the captor's within 2 | more near and beyond than the captor's within 2 | some of the owner's military near |
|---|---|---|---|---|---|---|
| taken by barbarians | 71 (11.8 a game) | 41 | -- | 8 | 19 | 58 |
| ... of which undefended | 41 | 41 | -- | 4 | 13 | 32 |
| taken by civilizations | 53 (8.8 a game) | 17 | 43 | 11 | 27 (17 of them outclassed) | 37 |

(Also 28 barbarian towns taken, not counted.) In 46 of 124 falls (37%) the owner had more strength
outside the city than the captor had at it; in 19, near alone. That force may have been needed
where it stood, and a strength sum is not a forecast, so this counts candidates for better
placement, not cities placement would have saved. The largest single group is empty cities lost to
barbarians (41 of 71), and in 32 of them some of the owner's military stood within 5 plots: a
placement question as much as a production one. Most civilization captures are of an owner
outclassed overall (43 of 53), a question of force building and of war and peace.

**The estimators.** From the prediction ledger, split by whether the AI acted on the estimate (the
scorecard's table mixes acted and declined answers):

| Kind | What it is | Re-run |
|---|---|---|
| `garrison_holds` | yes/no gate: does a raider add to the city's quota | says "does not hold" for 90% of threatened cities (1168 of 1293); 12.1% of those fell within 10 turns, 1.6% of the rest |
| `sortie` | yes/no gate: may a defender attack out | refuses 44%; refused 4.9% lost within 3 turns, allowed 1.9% |
| `peril` | yes/no alarm: move defenders in | "in peril" 28% of answers; 24.0% of those lost within 10 turns, 4.0% of the rest; catches 70% of the losses |
| `holds2_now` | probability: the city falls to the forces in reach, as it stands | mean 16.7% against 16.1% observed, skill -0.06; answers under 10%: 7% lost (1500); 90-100%: 51% lost (198); little order in between |
| `holds2_reinforced` | the same, with our units that arrive first | skill +0.11; under 10%: 7% (1525); 90-100%: 64% (128) |
| `strike2` (acted) | the city falls in this turn's battles | 148 of the 183 strikes made were forecast under 10% (mean 0%), and 26% of those took the city that turn; above 10%, 34 of 35 took it |
| `assault2` (acted) | the city falls within 3 turns | 68 of 91 forecast under 10%; 40% of those fell |
| `attack2` (acted) | the attacking unit's battle wipes the line and the unit stands | 567 of 3280 attacks forecast under 10%; 74% won |
| `field2` (acted) | the plot falls in this turn's battles | close to the diagonal, a little optimistic: 70-79% predicted, 65% observed; 80-89%, 74%; 90-100%, 92% |

Three readings:
- The first three rows are policy gates, not broken probabilities: a 0/100 answer's "error" is how
  often it says yes. They are judged as alarms (precision and recall at the rate they fire), and
  they fold in things that are not predictions: `garrison_holds` also answers "no" whenever unit
  upkeep is free or a rival city is within 8 plots.
- The defensive forecast answers "if they attack, does the city fall" well enough.
  docs/CALIBRATION.md found what it lacks: whether the attack comes. `threat.rs` is that half (since
  checked on fresh seeds and replaced for decisions by a cheaper baseline: section 4.4, P2 and P3).
- The forecast gave near-zero answers for city strikes and attacks that then succeeded (found and
  fixed for the strikes: section 4.4, P1). The AI made those strikes anyway, on the trade of losses
  (`Est::trade_favours`: a besieged city's guards neither heal nor muster). The gap was in that bin.
  Above it, the forecast was close for cities and close for the field. Skill scores on the acted
  slice cannot be compared with docs/CALIBRATION.md's: since switch `FORECAST` the AI acts on the
  forecast itself, so the acted slice is selected by the prediction, and the rules have changed
  since (the city guards among them). Judge the forecast by its reliability table, bin by bin.

**Armies at war.** The scorecard's `idle@war` (39.4%) is a census of where land units stand:
outside cities and outside enemy land. It is not a count of idleness: 68% of those unit-turns
moved that turn, and at peace the same places hold 34.6%. It counts raid wars as wars, during which
enemy land is closed to every group but the raiding party.

**Raid wars.** 40 declared; 15 ended quietly (38%), 15 by peace, 10 by escalation. The raiding
party stood on the enemy's land in 16 of the 40, and in 1 of the 15 quiet ones: a quiet ending is a
party that never arrived. docs/AI_LOG.md ("A raid declared only from the border", 2026-11-29)
traced the same failure to the walk after the declaration.

**Civics.** Of 115 government adoptions, Aristocracy 51 and City States 34 (74%), Republic 26, God
King 4, Theocracy and Magocracy 0. Whether those two were reachable in time was not checked.

### 1.3 What the code showed

On `6dd01b94`, with what has changed since:
- **One operation at a time.** `campaign.rs` keeps one siege operation per player; groups outside
  it decide one group at a time down a chain of links. Still so: the links are named
  (`military::JobKind`), and `military_alloc.rs` places groups for two jobs ahead of them.
- **A production ladder** in `production::decide`, each step returning early. Still so.
- **About 30 passes in `Ai::play_turn`**, each free to change orders. Still so (section 9); the
  city orders go through one module.
- **`play_turn` re-enters within a turn** while units still move, and a game saved mid-turn is
  recognised from the state. Any plan must survive both: be derivable from `Game`.
- **The raid declaration reads a peacetime view.** `diplomacy::declare_raid` chooses the party's
  plot (`traits::raid_spot`) with a View built before `team_declare_raid`, when the target's units
  are not yet danger. Kept: the parties stopped for danger met the target's units that walked up
  after the declaration, which no view at the declaration sees (docs/AI_LOG.md, "The raiding
  party's walk, continued").
- **Vassals get one waypoint.** `vassals::direct_vassals` sets Assault at full war or none; Defend,
  Support and Raid are never sent, and raid offense is always off. Still so (6.5); the mandate is
  Mobilize, Economy or Steady.
- **The back row stops at tier 1** (`production::back_row_unit`). Still so (7.3).
- **Five weight tables for yields, and gold switched by booleans.** Food : production : commerce was
  20 : 15 : 7 for buildings, 20 : 15 : 9 for civics, about 20 : 18 : 11 for workers, 30 : 25 : 12
  for static points, and gold 80 or 160 against 15 or 40, each switch a cliff. The tables are in
  `valuation.rs` now, partly replaced by derived values (5.3).
- **`COMMISSION_OUTRIGHT = 100_000`** (removed 2027-01-01: docs/AI_LOG.md, "The Labor civics") made Military State win its option whenever the soldier
  upkeep curve binds. `civic_value` also feeds council votes (`council.rs`), civic deals
  (`prices::civic_parts`), research (`research::tech_value`) and the finance guard
  (`finance::civics_due`, `escape_tech`), so the cliff reaches them; counted, it changed 6 of 3,495
  research choices and 4 escape techs, no deal, vote or early review. Kept in Phase 2.
- **Several modules called the rules' order API directly**: 10, with 14 writers, once counted.
  All go through `production_alloc.rs` now.
- **Content reached in from everywhere**: 84 code lines in 17 modules into the content modules and
  22 in 9 into the probes. They go through `ext.rs` now (section 8).

### 1.4 What this justifies

The draft made two arguments:
- **"The code is tangled"** is a refactoring argument: one place for estimates, one valuation, one
  writer to the order queue, a fixed phase order, named extension points. It is justified by
  section 1.3 alone, and every layer below started with it.
- **"The AI will play better"** is a behaviour argument, and needs counted failures. The ones that
  held:
  - undefended cities lost to barbarians (41 of 71; 32 of them with their owner's military within
    5 plots);
  - more of the city owner's strength outside a lost city than the captor had at it (46 of 124
    falls);
  - the forecast's near-zero answers for strikes that succeed;
  - raid parties that never arrive (24 of 40);
  - vassals never directed;
  - no back row past tier 1;
  - the civic cliff.

  Each behaviour change starts from one of these; "Build status" says what came of it.

## 2. Requirements

### 2.1 Hard invariants (decided)

From CLAUDE.md and docs/AI.md:
- **Legal play only**: every action through the rules' APIs a human uses.
- **Deterministic**: a pure function of `Game`; no RNG draws, no HashMap or HashSet iteration,
  integer arithmetic.
- **No external crates.**
- **Save and resume byte-identical** (`tests/save_resume.rs`): a cache within a turn is a shortcut a
  fresh controller rebuilds identically; continuity across turns lives in `Game` or is derived
  from it.
- **Measurement discipline** (docs/AI.md): the base is Quick; changes are judged at their firings,
  with the ledger, the autopsy and the probes, never by the standard AI's win rate against itself.
- **Rules changes are not gated on the AI** (CLAUDE.md). Nothing here may make a rules change wait
  for the AI.

### 2.2 Robust to changing numbers and new entities (decided: the owner, 2026-12-05)

The rules and the data will keep changing. The architecture must keep deciding sensibly when
strengths, costs, yields and thresholds move, and must reach new units, buildings, spells, civics,
cards and systems without per-entity code. docs/AI.md's improvement scheme already points here: the
effort goes into "instruments that read facts from the rules, and estimators that run the rules'
own code". The principles:

- **R1. Ask the rules; do not restate them.** Every estimate a decision acts on runs the rules'
  own code: battles through the engagement forecast (`engage_forecast_if`,
  `engage_forecast_waves`, `engage_forecast_assault`), economic effects through the rules' yield,
  growth, maintenance and cost functions, or a counterfactual on a copy of the game (section 5.4). A
  new unit, promotion, spell, guard rule or civic then reaches the estimates with no AI code. The
  AI's own models of the rules are retired as their replacements prove calibrated. Not yet retired:
  `combat_sim`'s duels, and the scalar `attack_power` / `defense_power` sums behind `oracle::peril`,
  `garrison_holds`, `sortie_ok` and `garrison_endangered` (section 4.5).
- **R2. No entity names in decisions.** Decisions classify an entity by what the data and the rules
  say of it (its formation row, its unit AI type, its effects), as the probes already do. A name
  appears only inside the civilization or card module whose content it is.
- **R3. Bars are probabilities; horizons are turns.** Each judgment parameter is stated in game
  terms: a chance ("move defenders when the city falls with at least 25%"), a number of turns
  scaled by the game speed's percentages from the data (`GameSpeedInfo`), a share of the treasury.
  A rebalance then moves the estimate, not the meaning of the bar, and recalibrating one estimator
  fixes every decision that reads it. A bar on a scalar sum (`defense * 3 / 2 < threat`) changes
  meaning whenever a strength changes. The parameters that remain are few, named, and listed in
  this document with their meaning (sections 4.5 and 5.5).
- **R4. Calibration is read, not assumed.** Every estimate an allocator acts on is recorded in the
  prediction ledger beside the decision. The scorecard's calibration section, on the acted slice, is
  read at the start of every AI work item and after rules changes land, as a report. It is never a
  gate on rules changes (2.1). An estimator out of calibration goes on the AI's work list. The
  measure is the reliability table on the acted and the declined slices, not a skill score: once
  the AI acts on an estimate, the acted slice is selected by it. The forecast's near-zero answers
  for strikes that succeeded (section 1.2) are the kind of gap only the ledger shows.
- **R5. One place per new system.** A new rules system enters the AI through the extension points
  of section 8: a job generator, a demand generator, a decision override with its reason, an
  executor, and, only where the rules cannot answer it, a value term. Not through conditionals
  added to the central modules.
- **R6. Derived values over tuned weights.** Where the rules define a conversion (food to
  population through the growth threshold, commerce to research and gold through the sliders, gold
  to hammers through a hurry), the value of a yield is computed from it (section 5). A change to
  growth, costs or sliders moves the values with it.
- **R7. Coverage is reported.** A generated inventory, as docs/ENTITIES.md is today, lists the
  entities the AI's classifiers do not reach. It is a report, not a failing test, for the same
  reason as R4.

### 2.3 Non-goals

- **No big-bang rewrite.** Domain modules (`workers.rs`, `magic.rs`, `naval.rs`, `warships.rs`,
  `caravans.rs`, `civs/`, the cards) stay and migrate step by step.
- **No search or learning in the turn loop** (MCTS, RL, an LLM). With hundreds of units,
  buildings, spells and techs and the rules still moving, they would be brittle and slow. Offline
  tuning of the few named parameters is an optional later step (Phase 6).
- **No rules changes**, unless a rules bug turns up. It is then reported and fixed in the rules,
  never worked around in the AI.

### 2.4 How each phase is built

1. **Refactor half.** The code moves into its new shape. It need not prove the games unchanged
   (decided: the owner, 2026-12-05).
2. **Behaviour half.** One change at a time through docs/AI.md's loop: start from the counted
   failure, count the firings, put the estimator in the ledger before any decision reads it, judge
   at the firings (forks, traces), follow the chain, run the guardrail, play the probes.

A layer with no counted failure behind its behaviour half gets only its refactor half.

## 3. Target shape

```text
                        Game (read-only)
                              |
  SENSE     Layer 1: estimates on the rules' code (oracle.rs)
            battle forecasts, incoming attacks, city threats -- probabilities, in the ledger
                              |
  VALUE     Layer 2: one valuation for the economy (valuation.rs)
            yields, gold, happiness, health, culture in one unit, derived from the rules
                              |
  DECIDE    empire decisions: research, civics, sliders, religion, diplomacy
            (a war or vassal change rebuilds SENSE once)
                              |
  ALLOCATE  Layer 3a: military placement      Layer 3b: production demands
            jobs <- groups, vassal waypoints  demands <- cities; local builds by value
                              |
  EXECUTE   Layer 4: executors and content (units, workers, casters, civs, cards)
  POST      after the moves: Muster picks, squad sorting, end-of-turn spells
```

| Concern | Before | Target | As built |
|---|---|---|---|
| Combat and threat | `combat_sim` duels, scalar sums, `forecast.rs`, `threat.rs` (ledger only) | one oracle over the rules' forecast and `threat.rs`, probabilities only | strikes, the allocator and fortification read the oracle; the scalar gates and `combat_sim` still decide elsewhere |
| Economic values | five weight tables, gold switched by booleans | one valuation, rates derived from the rules | one module; about half the terms derived |
| Army against economy | ladder steps with thresholds | bounded demands from estimates and plans; no exchange rate | the ladder, plus one demand from an estimate |
| Field armies | one operation, a per-group chain | jobs filled in priority to the oracle's bar; concentration first | two jobs filled ahead of the chain; one operation |
| Production | a ladder; many modules call the order API | one writer; demands with quantities (incl. fortifications & enablers); survival bar first | one writer; the ladder |
| Content and probes | about 95 calls from across the AI | registered extension points | `ext.rs` |

## 4. Layer 1: estimates on the rules' code (`oracle.rs`)

### 4.1 Goal

One place answers "does this city hold", "is an attack coming here", "does this stack take that
plot or city", with probabilities from the rules' own code (R1), each recorded in the ledger (R4).
The scalar gates live there too, to be re-expressed as bars on them (R3) one at a time (4.5).

### 4.2 Two questions, kept apart

- **The battle**: if the forces in reach attack, does the city fall (`forecast::holds`,
  `forecast::assault`, `forecast::attack_turn`).
- **The attack**: will a stack attack this city, and when. Two estimators: `threat::incoming` (a
  forecast of every stack's best target; ledger only, too costly to decide on) and
  `threat::Approach`, the directional baseline (the soonest stacks closing on the city, levels by
  eta and heading), which Layer 1 reads.

A city's chance of being lost is made of the two.

### 4.3 Data model

As built (every chance is per mille):

- `city_threat(c) -> CityThreat`: the soonest civilization and barbarian stacks and their eta, the
  battle read apart for each (`civ_fall`, `band_fall`, and both `_reinforced`), and `lost` /
  `lost_reinforced`, the chance the city is lost within `LOST_HORIZON`, by a level per owner, eta
  and heading fitted on played games (docs/CALIBRATION.md, "Layer 1's `lost`"). Ledger only
  (`oracle_lost`, `oracle_lost_reinforced`): nothing decides on it at its cost.
- `lost_with(c, with, runs) -> LostWith`: the city's chance as it stands and with these units added,
  each with its turn of arrival: what moving them there buys. `lost_bounds` gives its floor and
  ceiling from the approach alone, `lost_reaches` whether it reaches a bar. The allocator reads all
  three.
- `lost_with_building(c, b)`: the city's chance at the arrival of the stacks within
  `FORTIFY_RADIUS` plots and `FORTIFY_TURNS` turns, without and with a guard-upgrading building, on
  a copy of the game. The fortification demand reads it.
- `field_attack` (`forecast::attack_turn`), `city_assault` (`forecast::assault`) and `city_holds`
  (`forecast::holds`; read by `world_rituals::locked`). The strike calls `forecast::decide_assault`
  itself.
- `defence(c)`: the bounded read built for the defence step, which was not kept. No decision reads
  it; its bar and its runs are the allocator's.

Not built: `lost_without` (the sortie's question, and the cost of drawing a garrison) and
`force_to_take` (the war gate as the forecast of the first city's assault with the army as it will
arrive). The draft's `deficit_force` ("standard-fighter equivalents") was dropped: a count of
fighters changes meaning whenever strengths change (R3).

### 4.4 Preconditions before any decision reads it

All four were answered in the ledger first (docs/CALIBRATION.md, "P1" to "P4"; docs/AI_LOG.md, "The
attack estimate on fresh seeds"):

- **P1. The near-zero bin.** Strikes forecast under 10% took the city that turn 26% of the time.
  The cause is pressing on: a unit attacks a city up to 3 times a turn and the forecast played each
  once; and the real fight sends the strongest squad on the plot, not the pool's formation.
  `strike3`, `assault3` and `attack3` play both. Their near-zero bins hold 7% and 14% successes on
  fresh seeds.
- **P2. The attack estimate on fresh seeds.** The civilizations' levels hold or run a little low;
  the barbarians' (1%) held on no seed since the bands attack cities (2026-12-01), and are now read
  by eta (`P_BARBARIAN`).
- **P3. The attack estimate's cost.** The directional baseline (`threat::Approach`) matches
  `threat.rs` on fresh seeds at 0.4-0.8% of the game's own time, against 0.5-0.8 times the game's
  time for `threat.rs` after its screens. The attack half is the baseline, and the forecasts are
  kept for the battle half.
- **P4. Resolution in the middle.** `holds2`'s answers between 10% and 90% mix no attack, the
  civilizations' attacks and the bands'. Reading the two attackers apart orders them, and
  `CityThreat` does; `forecast::holds` is unchanged.

### 4.5 The gates, re-expressed one at a time

| Gate | What it decides | On the oracle | Outcome |
|---|---|---|---|
| the strike (`campaign::strike_forecast`) | whether a siege's assault starts and goes on | `decide_assault` at `STRIKE_BAR` (650), `BOLD_STRIKE_BAR` (550), `DECISIVE_BAR` (900) | kept (2026-12-06) |
| `View::peril` | which cities defenders move to | `lost` at or above a bar, or besieged | measured, not kept: as good an alarm, the same cities lost at its firings; the defence that follows fails, not the alarm |
| `production::emergency`, `governor::yield_to_defense`, the garrison steps | switching a city to a defender | `lost` at or above a bar (`DEFENCE_LOST`, 64), with the eta against the turns to train one | measured together, not kept: cities lost as often, more hammers and gold spent; `oracle::garrison_endangered` stays |
| `garrison_holds` | whether a raider adds a defender to the quota | `lost` under a bar | not started (as an alarm, `lost` is no better) |
| `sortie_ok` | whether a defender may attack out | `lost_without(c, [unit])` under a bar | not started |
| `world_rituals::locked` | giving up a ritual for a defender | reads `forecast::holds` (`GIVE_UP_PERMILLE`, 250) | the first consumer; unchanged |

The other bars on a forecast: in `military.rs` a field attack's `TAKE_BAR` (650; `TAKE_BAR_HURT`,
750, for a hurt stack; `TRADE_BAR`, 500, when the trade is favourable) and an opportune capture's
`CAPTURE_BAR` (650), the allocator's `BAR` (`DEFENCE_LOST`), and the fortification demand's
`FORTIFY_GAIN` (50).

### 4.6 What it cannot see

From docs/CALIBRATION.md's misses: 14% of attack onsets 5 turns ahead, and 26% 9 turns ahead, had
no unit of the attacker in sight (not built yet, stealthed, at sea), and 9-17% came from a
civilization not yet at war. No reactive estimate catches these. The standing defence against them
is deterrence (`defense::deterrence`: what a rival's war gate would decide), which stays in
production's demands (section 7). The oracle's fog rule is the AI's (docs/AI.md, "Fog of war").

### 4.7 Cost

- **Battle forecasts** run only for cities a hostile stack can reach within `HOLD_STRIKE_TURNS`,
  and are cached per turn by state fingerprint (`forecast::Cache`). Battle plans with the same
  summons share one copy of the game (`ForecastCopies`), and the map's plots are copied on write.
- **`city_threat`** of every city each turn costs 0.30 of the game's own time, so it runs only with
  the ledger on.
- **Allocator queries** use a two-stage screen: arrival and strength first, then `lost_with` on a
  few prefixes of the candidates. The plan takes a median 6.75% of the game's own time.
- **The fortification read** takes about 1%.

The budget these fit inside is in section 12, question 3.

### 4.8 How it stays right when the rules change

It runs the rules' code, so new units, promotions, spells, guard rules and formations reach it as
they reach the rules (R1). What can still drift is its sampling, its approximations (the
defender's formation of the survivors within a run, the waves cap) and the levels fitted on played
games. The ledger shows the drift (R4), and since the decisions read a probability bar, fixing the
estimator fixes the decisions.

## 5. Layer 2: one valuation for the economy (`valuation.rs`)

### 5.1 What it holds

The yield weights of buildings, civics, workers and static points, the gold scales, the values
derived from the rules (5.3), the civic hysteresis and `COMMISSION_GROWTH`. Diplomatic prices
(`prices.rs`) value deal items and keep their own logic, reading gold's value from here.
`research.rs` and `events.rs` keep their own weights (the module doc lists them).

### 5.2 What it does not do

It does not put army and economy on one exchange rate, and has no posture switch.

- **Why not one exchange rate.** Round 7g priced field attacks as the kills against the losses, in
  hammers (docs/AI_LOG.md, "Field attacks as a pure trade"). One player with it fell behind in
  military by turn 100, and reweighting swung it to the opposite failure: "A trade sum is too
  sensitive to its weights to be the decision." Military power against yields is a wider version of
  the same trade.
- **Why not a posture switch.** A discrete posture that moves prices is a cliff at each boundary,
  the thing the draft set out to remove.

The army, and the defensive and enabling buildings (`Palisade`, `Walls`, `Training Yard`, etc.), are
decided by the ladder and its demands (section 7.2), not by a yield exchange rate.

### 5.3 Values derived from the rules

A flow of `x` a turn is worth its value over the horizon `H`, in turns scaled by the game speed
(`valuation::horizon`, from `H_BASE`: 30 at Normal, 20 at Quick). Each derived value comes from the
rules' own conversion (R6). As built:

- **Happiness and health, per city** (`happiness_points`, `health_points`): the citizens a point
  lets work, over the share of `H` left from when the cap binds. Kept. A building's happiness and
  health in the owner's other cities count in each by its own caps; an end of all unhappiness is the
  angry citizens now and the growths past the cap (`no_unhappiness_points`); less war weariness is the
  citizens it ends the anger of (`war_weariness_ended`), as happiness.
- **Food and food kept, per city** (`food_points`, `food_kept_points`): for a building, the citizens
  they grow sooner within `H`; nothing at a cap. Kept for buildings. **A worker's food is not
  derived**: it has the flat building weight, half of it (`FOOD_POINTS_AT_CAP`) in a city its caps
  stop. A civic's food is worth at least a hammer a food. The horizon prices a lasting food flow
  near 0, and the versions that did so lost population (docs/AI_LOG.md, "Worker food by the growths
  it brings, or to the cap", "Civics by what they do").
- **Culture, per city**: the plots of the next border level (`border_points`), and in the city a
  culture lifeboat needs (`victory::culture_city`) the commerce the culture slider spends for it
  (`victory_culture_points`). Kept. A wider work area's third ring counts as the next level's plots,
  owned now (`radius_points`).
- **An improvement** (`workers::improvement_value`, `city_work`, `plot_change_points`): what its
  plot's city's citizens work with it over without, from the turn it is done to `H`; its commerce
  through the empire's slider and the city's modifiers (`commerce_points`). Kept. A Cottage priced
  for its growth was not.
- **Gold** (`gold_points`): the research a gold frees at the empire's modifiers, rising up to twice
  as the reserve's turns fall within `H`. Read by the buildings, the deals (`gold_deal_percent`) and
  the derived civics; the civics not derived keep 15 or 40 (`civic_gold_value`).
- **Civics** (`empire::derived_value`): Labor, Economy, Cultural Values and Government, term by term
  from the rules. Government has no weight beside them since 2026-12-28 (hand-run and governed cities measured level);
  Nationhood, Crusade and Membership keep the old value (`old_value`). Not priced: hurrying, the
  great people rate, enslavement.

Not built: gold capped by an open hurry's cost, the research rate from anything but the old tables'
ratio, a new city by its site's yields less its maintenance, and a trade route in the same unit
(`caravans.rs` prices routes by their pay). Commerce by the sliders was counted for buildings and
changes no choice.

Open for civics: Economy's population (a civic's food over the turns it is held), Conquest's
hammers, Nationhood beside derived civics, culture's price (Liberty), and the war civics. For
workers: a plot's work beyond the horizon, and chops, still on the old weights.

Not priced here: military power, magic, expansion drive. They come from estimates, plans and
flavor (sections 6-8).

### 5.4 Counterfactual evaluation for rare decisions (proposed; not built)

Civics and state religion are chosen rarely, and their effects are many and growing. The proposal
was a rules counterfactual: adopt the civic in a scratch copy of the game (telemetry off, the
citizens reassigned), let the rules recompute the cities, value the difference with 5.3, add a small
term for effects that do not move the turn's yields (experience, war weariness, worker speed, build
bans), and weigh the sum against the anarchy.

Phase 4b derived the civics term by term instead (5.3), so a new kind of civic effect still needs a
term in `derived_value`. The review weighs the sum against the anarchy (`empire::anarchy_cost`). `COMMISSION_OUTRIGHT` stayed until 2027-01-01: on the
derived values too, its removal cost gold and research, since the saving is a floor of the civic's
worth. The counterfactual remains the way to R1 for civics if they are taken up again (open question
4).

### 5.5 The judgment parameters that remain

Each is named in `valuation.rs` (whose module doc has the detail) unless said otherwise:
- `H_BASE`: the horizon in turns at Normal (30), scaled by the speed (20 at Quick). Read by the
  derived values only; the flat weights have no horizon.
- The research rate: 9 against production's 15 in building points (a beaker 0.6 of a hammer).
- `empire::switch_gain`: the gain required to switch civics, a twentieth of the empire's output, at
  most `CIVIC_SWITCH_GAIN` (100 civic points; two fifths of it for a Spiritual leader), after the
  anarchy's cost.
- The reserve turns below which gold's value starts to rise: the horizon.
- `trade::GOLD_LAST_COIN_X` (4): the price of the last gold an AI gives in a deal before its
  floor, in multiples of its spare gold's price (`trade::gold_give_cost`; docs/AI.md, "Resources
  and gold").
- A lasting food flow where the horizon cannot price it: the flat building weight, and
  `FOOD_POINTS_AT_CAP` (100, half of it) at a cap.
- `COMMISSION_GROWTH`: what an army's growth adds to today's saving of Military State.

The decision bars (probabilities) are in section 4.5.

### 5.6 Flavor and probes

They stay decision overrides at named points (section 8), not multipliers on values:
- **A conqueror's drive** (docs/AI.md, "What the AI is") is its war-target generator and its strike
  bar (`campaign::bold_striker`, `BOLD_STRIKE_BAR`).
- **An arcane civilization's casters** are a step of the production ladder.
- **A probe** overrides named decisions. Its rules already read as decisions
  ("no settlers from then on", "never declares war"), which a multiplier cannot express.

### 5.7 Telemetry

`telemetry_intents` (`lib.rs`) records the goal, the finance state, the war being prepared
and the probe. The valuation's derived values are not recorded (proposed, not built).

## 6. Layer 3a: military placement (`military_alloc.rs`)

### 6.1 Jobs

As built there are two lists:

- **`military::JobKind`**, the executors: what a group can do this turn, tried in order down
  `military::army`: QueuedAttack, GarrisonFill, Merge, Stranded, Amphibious (landed beside its
  target), Raid, Capture, AttackAdjacent, Heal, DefendCity, Escort, Amphibious,
  SurplusRaid, Besiege,
  VassalWaypoint, MusterHold, KeepRaid, Intercept, NearRaid, Besiege (a barbarian operation still
  gathering), RelieveFar, Reinforce, Look, Gather, JoinMainArmy, SpareRaid, RaidAtHold, Idle. `FFH_AI_TRACE` names the job each turn ends
  in.
- **`military_alloc::Job`**, the jobs the plan assigns groups to: `DefendCity` and `RelieveSiege`.
  The executors then carry the assignment out.

The design had every job in one list with a class (survival, commitment or opportunity), a value
within it and a bar. That waits for more jobs in the allocator: the operation, raids, interceptions
and escorts still decide group by group.

Jobs come from rule facts only: cities, stacks in sight, wars and raid wars, lairs, waiting
settlers, armies (R2, R5).

### 6.2 Assignment

1. **Collect** the jobs and the groups offered: field stacks not in an operation past gathering, the
   operation's gathering stacks, and the soldiers of a city beyond its last one, none standing in a
   struck city.
2. **Fill.** Relief comes first (2026-12-14): a city with a besieger next to it draws the stacks in
   it and the nearest groups offered within `RELIEF_TURNS` (5), up to `RELIEF_FORCE_PCT` (200%) of
   the besiegers' force, and nothing when all in reach is under `RELIEF_MIN_PCT` (100%). It is made
   on the map's fact, not on Layer 1's `lost`, which was silent on three siege turns in four. Then
   the alarms (2026-12-08): a city whose `lost` is at `BAR` (64) and at least `MIN_GAIN` (16) over
   the floor no defence lowers draws the fewest groups, of at most `MAX_GROUPS` (6) within
   `SCREEN_PLOTS` (10), whose `lost_with` reaches the bar, or none when all of them change it by
   less than `MIN_GAIN`. Its groups go to the city one link ahead of `military::defend_city`, which
   sends the other stacks as before. The plan in place of `defend_city` lost more cities and was not
   kept.
3. **Continuity.** Assignments are kept by unit, so a group that splits to heal keeps its job; a
   group whose saved mission guards the job's city is tried first. A named affinity, derived from
   `Game`, so a resumed game decides identically.
4. **Concentration first.** One offensive operation is filled before a second opens. A second is a
   separate change, measured on its own (Phase 3c, paused): count first how often groups are left
   over while an operation is full. After two attempts at the war gate, docs/AI.md concluded that
   the lever is the prosecution of the war: sustain local superiority, concentrate faster, pick
   targets that stay takeable ("Known gaps", war conversion).
5. **Defence is triage.** Placement (where a unit must stand now, ranked by Layer 1's urgency) and
   production (what each city trains and keeps over the coming turns) stay separate. One quota for
   both was tried and reverted: "the concept was wrong" (docs/AI_LOG.md, "One garrison quota for
   production and placement").
6. **No turning back on a hunch.** Stacks past gathering are not pulled back for a city in peril.
   Stacks marching on a barbarian town that turned back for cities in peril were tried: "fewer towns
   taken, no fewer cities lost" (docs/AI.md, "Known gaps", Sieges).

### 6.3 Re-entry and saves

The plan is a pure function of `Game`, computed on the first call of a player's turn. On a later
call within the turn, groups still to move execute from their saved missions. A game resumed
mid-turn recomputes the same plan (`tests/save_resume.rs`). See open question 1.

### 6.4 Raid wars

The failure was the party that never arrived (24 of 40; 14 of the 15 quiet endings). Traced, the
fault was mostly a party that could not leave, so a raid war is declared only with a party at home
free to set out (docs/AI_LOG.md, "The raiding party's walk" and its two sequels; Build status, Phase
2, for what is open). A declaration only from the border was built and dropped before
(2026-11-29): 6 raid wars in 64 games.

### 6.5 Vassals

`direct_vassals` sends Assault at full war and nothing else. A Defend waypoint for a city in peril
was built and not kept: vassal stacks at full war belong to their own operation, which takes only
Assault, so it moved 6 units in 53 episodes. A Raid waypoint was not built: a master with vassals
raided on 10 master-turns in 12 games. A Defend that matters needs operations that can release
stacks and a steadier alarm.

### 6.6 What it can address

In 46 of 124 lost cities the city's owner had more strength outside the city than the captor had
at it, in 19 within 5 plots alone; 32 of the 41 empty cities lost to barbarians had some of their
owner's military within 5 plots (section 1.2). Those were candidates, not saves. Counted against
the besiegers' whole force (docs/AI_LOG.md, "Siege relief"), most falls are of a city whose owner
had less force in reach than the enemy next to it: placement addresses the smaller part.
The measures:
- those falls, counted as in section 1.2;
- army-turns at war with no job, by reason (telemetry `army_job`);
- strikes stepped back and cities razed (the concentration signs docs/AI.md records);
- the probes Rush and Horde, played against the change.

Not `idle@war`: it counts places, not idleness.

### 6.7 How it stays right when the rules change

Jobs come from rule facts, and the alarm's bar is a probability from the rules' forecast. A new kind
of war or objective adds one job kind, its generator and its executor (R5).

## 7. Layer 3b: production demands (`production_alloc.rs`, `fortify.rs`)

### 7.1 Demands

The design: each thing the empire wants (a settler, a worker, a defender for a city, a place in an
army, a fortification, a hero) is a demand with a quantity, which stops when met. As built, one
demand has that form, `fortify::demand`; everything else is a step of `production::decide` or an
entry of `ext.rs`'s demand lists, asked in the ladder's order and answering for one city at a time.

### 7.2 Order: the ladder

`production::decide` returns the first step that wants something. In outline:
1. a missing or overwhelmed garrison, then the guards' upgrade;
2. the first worker, a second defender, a victory build close to done;
3. explorers, settlers while good sites remain, the civilization's own city demands;
4. ships (an invasion's fleet, warships, transports, Work Boats) and a building that opens a unit
   line;
5. defenders up to the quota or for a rival's threat;
6. a mobile force against barbarians near our lands;
7. more workers, the victory's builds, casters, a wonder, heroes;
8. the army target, with the operation's units (`campaign::army_choice`), interleaved with
   economy buildings;
9. casters, missionaries, attackers for army quality;
10. buildings, projects, a process.

A governed city chooses by `governor::decide`, and takes the ladder's choice as an empire order.

Kept from the design's behaviour half:
- **Survival**: the garrison comes before anything else, for governed and directly ruled cities
  alike. Its test is still the scalar `oracle::garrison_endangered` (4.5).
- **Standing force & fortifications**:
  - the garrison quota and deterrence (`defense::deterrence`), as bounded counts from estimates;
  - a guard under half its HP adds its power but no head (`production::guard_counts`);
  - `FortifyBuilding` (`fortify.rs`; kept on judgment, 2026-12-08): the next guard-upgrading
    building that finishes before the soonest stack arrives and lowers `oracle::lost_with_building`
    by `FORTIFY_GAIN`. It comes after the garrison steps, before the soldier only where its read is
    lower, and each turn in `production::emergency`. Two earlier variants without the read (the
    Palisade before the soldier in an endangered city, or once the garrison is in place) were not
    kept;
  - the buildings that open a unit line keep their own steps (`production::enabler_building`,
    `governor::unit_building`).

Not built: settler sites valued by section 5 and their danger by Layer 1; an operation's shortfall
as a bounded demand; economic builds ranked by section 5's value per turn across cities.

Reordering a step is a behaviour change of its own. Flavor and probes act at named points (a
Turtle's quota, a Rush's army demand).

### 7.3 Composition from the rules

- **Rows**: while the best attacker is a tier-1 unit, the places of a squad past the front row's
  share, `(cap + 1) / 2` of `player_squad_places`, go to a tier-1 back-row unit that is not a healer
  (`production::attacker_unit`, `back_row_unit`). The same rule at any tier was measured and not
  kept (2026-12-05): it won more field fights and took fewer cities, since 79% of its picks were
  city attackers. The fix belongs to squad formation by target.
- **Siege engines and casters**: `campaign::army_choice`. The design would ask the operation's
  forecast which addition raises the take chance most, which needs the forecast with a unit of a
  type not yet built (open question 5).

### 7.4 Matching demands to cities

One writer places orders (Phase 5a): `production_alloc.rs` holds every call `ffh-ai` makes to the
rules' order API, each tagged with its `Writer` (docs/AI.md, "Who writes city orders"). It is a
routing refactor: the same calls at the same moments. Telemetry `order_write` counts the conflicts
within a turn (`vital_signs.py` section 11). The base, seeds 1-6, 300 turns (90 civ-games): 12,055
writes; 9,406 city player-turns written, 1,096 (11.7%) by more than one writer; 1,072 conflicts
(11.9 per civ-game), 196 orders undone and 876 heads taken, most of them `governor>production` (690
heads: an empire order ahead of the governor's choice made at the last production).

The matching itself is not built: a demand's value over the turns each city needs, against the
city's best local build. Each city still asks for itself. What the ladder already respects: a Work
Boat only from a city on the sea area, elite units only where the enabling building stands, and a
governed city's half-built building not interrupted for a filler (`at_choice_point`).

### 7.5 Where it started

The largest counted failure: 41 of 71 cities lost to barbarians had no defender at the first
engagement. Recounted on seeds 1-12 (docs/AI_LOG.md, "The undefended barbarian falls, counted"):
of the 44 not already guardless after a change of owner, 43 had a defender at the head of the queue
at the fall and 42 had full guards at the first engagement; most siege battles wiped out a lone
soldier or two. So the survival bar fires, and the soldier is too little. What came of it: a city
that changes hands without conquest gets its guards whole (a rules change), the fortification
demand, and the allocator's two jobs.

### 7.6 How it stays right when the rules change

Fortifications read Layer 1's probabilities, the first row share the rules' squad cap. The garrison,
army and building steps still rest on scalar sums and weights: a rebalance can move them, and the
scorecard is where it shows.

## 8. Extension points for content, flavor and probes (built: the refactor, 2026-12-07)

Before: about 74 calls in 18 modules went into the content modules, and 22 calls in 9 modules into
the probes (recounted for the refactor: 84 code lines in 17 modules, 22 in 9). Content contributes
through a small set of registered points, each a list read in one place:

- **Job generators** (Layer 3a): a civilization's or card's own objectives (the Khazad's tunnels,
  a world spell's target).
- **Demand generators** (Layer 3b): a civilization's units and buildings, rituals, heroes.
- **Decision overrides**: a function at a named decision (the garrison quota, settlers allowed,
  research, war and peace stance, the strike bar) returning an override and its reason (for
  telemetry). The probes are overrides at the points they use today.
- **Executors** (Layer 4): how a content unit or spell acts once given a job.
- **Value terms** (Layer 2), only for what the rules' counterfactual cannot see.

Content keeps its names inside its own module (R2). The move to registries is a refactor (2.4).
docs/ENTITIES.md's
inventory becomes the coverage report of R7.

**As built (2026-12-07; docs/AI_LOG.md, "Extension points for content and probes").** A
refactor in `crates/ffh-ai/src/ext.rs` (docs/AI.md, "Where content and probes enter"): each
point is a `const` slice of function pointers (non-capturing closures adapt a signature), read by
one function of the same name; the generic modules call only the readers. 61 lists today: 4 job
generators (`start_turn`, `empire_turn`, `content_turn`: the nine card batches in their old
order, the world rituals, the Lanun and Khazad; `end_turn`), 8 demand generators (`DEFENCE_DEMAND`,
Phase 5b's `fortify::demand`, came last), 20 decision
overrides (the probes' 15 at the points they used;
Tolerant's kept conquests, Spiritual's civic cadence; the cards' free promotion and resource),
10 executors (the great person's and the own spell's empty) and 18 value terms (chained, as `civs`
then `traits`, or summed), plus the probe intent. An override returns `Override { value, why }`; a
fired one is the telemetry decision `override` (the point as the choice, the reason as the rule), so
every answer a probe or a trait gives is counted at its point (answers when asked, not departures:
some equal the standard value). Every list keeps the order of the calls it replaced: the games are
the same (seeds 1-12 and the four probes on 3 seeds each: `ffh stats` output and save hashes
identical; CPU 0.967 of the base, median per game).

Not moved, left for the behaviour halves or a later pure move:
- the raiding walk (`traits::raid_spot`, `raid_walk`, `raid_spot_tag`, `raid_set_out`), generic
  code housed in `traits.rs` that `diplomacy::declare_raid` and `raid_wars.rs` call (5 lines);
- the strike bar (`campaign::bold_striker`, from leader data inside `campaign.rs`), named in this
  section as an override;
- entity names in generic modules (R2): 142 distinct type strings in 15 generic modules, most in
  `code_effects.rs` (42: the rules' coded building effects), `tech_plan.rs` (34: FfH's
  beelines), `magic.rs` (26), `victory.rs` (15) and `workers.rs` (12); content modules hold 156
  in 36 (docs/ENTITIES.md, "Coverage").

## 9. The turn (`Ai::play_turn`)

The first call of a player's turn, as built:

1. **Before the plan**: content that acts first (`ext::start_turn`), the player's own cities razed
   for the Armageddon ending (`ending::raze_own`), civics, sliders and religion (`empire::manage`),
   cities in danger or financial trouble switched (`production::emergency`, `trouble_rebuild`),
   settlers' escorts, diplomacy, offers to humans, crusades, and vassals formed.
2. **Sense**: the View, rebuilt and analyzed after the diplomacy (a war or a vassal changes it).
3. **Cities and armies**: vassal directions, governors and their empire orders (`governor::turn`),
   the main army's target (`armies::prepare`), content (`ext::content_turn`), outposts, Caravans.
4. **Allocate**: the operation (`campaign::plan`), then the military allocator
   (`military_alloc::plan`), then the barrage.
5. **Execute**: squads sorted for the attacks (`squads::turn`), each group's job (`units::play`).
6. **Post-move**: Muster picks for armies that stayed (`armies::reinforce`), squads sorted for
   defence, content's end of turn (`ext::end_turn`), end-of-turn spells (`casting::end_turn`),
   `units::finalize`.

A later call in the same turn runs only `units::play`. The barbarians skip the empire's steps. A
crusade Host only marches and sorts its squads (`crusade::host_turn`). A city's production and the
research are chosen when the rules ask (`choose_production`, `choose_research`), not at a step of
the turn.

The design's order (sense, value, decide, allocate, execute, post-move, each phase writing only what
it owns) holds from step 2 on for the missions. City orders are still written in steps 1, 3 and 6,
all through `production_alloc.rs`.

## 10. Migration

What each phase was for and how it is judged; "Build status" says where each stands.

- **Phase 0, the base and the instruments.** Timing and stats with telemetry off (seeds 1-24, 300
  turns, base and change back to back); the ledger and the autopsy with it on (`vital_signs.py`,
  `calibration.py --slice acted`, `autopsy.py`); the four probes. The scorecard reports calibration
  as reliability tables by tenth on the acted and declined slices, yes/no gates as alarms (rate of
  yes, precision, recall), city falls crossed by the strength near and beyond, the army census with
  the share that moved, and raid wars by whether the party arrived.
- **Phase 1, Layer 1.** 1a the refactor, 1b the estimators in the ledger only, 1c the gates one at a
  time. Exit: the forecast's reliability on the diagonal for city strikes and attacks, the
  near-zero bin included, on fresh seeds; the attack estimate validated on fresh seeds within the
  turn-time budget; each moved gate at least as precise as the old one at the same alarm rate, with
  no more cities lost at its firings; guardrail flat; Rush and Horde no worse.
- **Phase 2, local fixes** the review confirmed, independent of the layers, each its own change and
  measurement.
- **Phase 3, Layer 3a.** 3a the executors, 3b the allocator with one operation, 3c a second
  operation when the first is full. Exit: the measures of 6.6.
- **Phase 4, Layer 2.** 4a the refactor, 4b derived values one domain at a time, each judged at its
  firings. Civic variety is a symptom, not the criterion. `research.rs` last, as its own step (open
  question 6).
- **Phase 5, Layer 3b.** 5a one writer, 5b demands. Exit: undefended falls to barbarians down;
  order conflicts within a turn down; back-row and siege units in the attacker role mix past tier 1;
  route fill as the route limit grows; guardrail flat, probes no worse.
- **Phase 6, optional offline tuning** of the named judgment parameters (5.5, the bars) against the
  probes and the guardrail. Derived values (R6) leave little to tune.
- **Phase 8, the extension points** (section 8).

Phase 3 needs Phase 1. Phase 5 needs Phases 1 and 4. The rest are independent.

## 11. Risks

| Risk | How it fails | Mitigation |
|---|---|---|
| An estimator drifts after a rules change | decisions on a stale estimate degrade unseen | bars are probabilities; the ledger is read at each AI work item (R3, R4) |
| The estimates' cost | turns slow on large maps | the directional baseline for the attack half; two-stage allocator screening (4.7); the budget and its 10% rule (section 12, question 3) |
| Civics derived term by term miss new effects | a new civic effect is worth nothing to the AI | the unpriced effects are listed in `derived_value`'s doc; the counterfactual (5.4) if civics are taken up again |
| Pure-economic valuation starves fortifications | Walls and Palisades drop back to score 0 as buildings | the fortification demand and the enabling buildings' own steps (7.2) |
| Oscillation | jobs or builds flip between turns | continuity from saved missions; named hysteresis; `at_choice_point` |
| Concentration lost | the allocator spreads stacks thin | one operation first; stacks past gathering are not offered |
| Flavor flattened | civilizations play alike | flavor and probes stay overrides at named points; docs/ENTITIES.md and per-civilization telemetry watched |
| Building ahead of the failures | layers with nothing counted behind them | behaviour halves start from a counted failure (2.4); otherwise only the refactor. Phase 3c, 4b's remaining domains, research on the valuation and Phase 6 are paused for this reason |

## 12. Open questions (for the owner)

1. **State across turns** (open; leaning: derive from `Game`). Continuity for jobs rides on saved
   missions and tags (`MISSIONAI_ASSAULT`, the raid plot tag, war plans), which keeps the save
   format untouched. If several concurrent operations still oscillate (Phase 3c), would a small
   saved per-player plan in `ffh-core` be acceptable?
2. **Phase order** (answered by the build): Layer 1 first because placement and production read it,
   the local fixes and the refactors alongside.
3. **Turn-time budget** (decided by the owner, 2026-12-06: the budget below, with its 10% rule),
   set from Phase 0's timing base. In CPU time on the shared host (Quick, telemetry off, the whole
   turn; the AI controller is 80-90% of it):

   | | master `5eaa0e4` | after the 1c cost bound `8c7ddea` | master `84c1fba` | after the speed-ups (2026-12-07) | budget | status (2026-12-07) |
   |---|---|---|---|---|---|---|
   | Standard, 6 civs: CPU a turn (median game of seeds 1-24) | 138 ms | 97 ms | 88.9 ms | 69.7 ms | 100 ms | within (30% left) |
   | Standard: slowest turn, median game (worst of 24) | 3.6 s (13.0 s), wall clock | 0.76 s (4.0 s), wall clock | 0.68 s (2.79 s), CPU | 0.29 s (0.58 s), CPU | 1 s (2 s) | within |
   | Huge, 18 civs (H1): CPU a turn | 1.46 s | 0.89 s | 0.93 s | 0.69 s | 1 s | within |
   | Huge, 18 civs: slowest turn (turns over 5 s) | 28.6 s (23), wall clock | 6.7 s (2), wall clock | 12.0 s (1), CPU | 3.8 s (0), CPU | 5 s (0) | within |

   The budget is read in CPU time, every line of it (decided 2026-12-08, the owner leaving the
   call to the agents: `cpu_ms_per_turn` and `slowest_cpu_ms` of `ffh stats`; the games report
   each turn's). On the loaded shared host a game's wall clock ran 1.0-2.4 times its CPU time,
   and a single slowest turn up to about 3 times (seed 9's base: 2.26 s against 0.76 s), so wall
   clock there measures the other agents' load as much as the game. Before that, the slowest
   turns were read in wall clock; read that way the speed-ups met the budget too: Standard
   0.91 s (5.6 s) in the base and 0.43 s (1.46 s) after; H1 12.1 s and 4.0 s, no turn over 5 s,
   937 and 738 ms a turn. The last two columns are one session, base and change of a seed back to
   back (docs/PERF.md, "Done (December 2026): the turn-time budget").

   The rule that goes with it: a change that raises the games' CPU by more than 10% (median of the
   per-seed ratios over seeds 1-24, base and change back to back) brings its bound in the same
   change, or says why not. Layer 1's estimates and the attack estimate fit inside these figures,
   not on top of them: they pay for themselves or the owner sets a larger budget. At 69.7 ms, on
   2026-12-07, the Standard budget left 30% of room. The battle forecasts of every kind took about
   40% of a game's time then (instrumented, seeds 1-12), so they are the first place to look for
   room. The worst turns are the forecasts' too: on the 11-civ Huge map the base's slowest turn took
   118 s and 10.5 s after the bound. The browser client (WebAssembly) is not measured here and needs
   its own margin.
4. **Copies of the game for civic and religion choices** (open; not needed so far: Phase 4b derived
   the civics term by term). Acceptable at their cost (a copy per candidate at each review), once
   measured?
5. **A rules API: the forecast with a unit of a type not yet built** (open). Composition (7.3) needs
   it. It would play the imagined unit in the preview's scratch copy, as summons are played.
6. **`research.rs` on the valuation** (leaning: last, as its own measured step; paused 2026-12-14).
   `research::LAND_WEIGHT` was measured 2026-12-05, and research has valued civics, cities and the
   army on its own scale since 2026-12-19.
7. **Offline tuning** (open): a harness in the repo's scripts, or tuning by hand with the
   scorecard?

## Appendix A. The draft's claims, checked

Re-run as in section 1.2 (master `6dd01b94`, seeds 1-6, Quick, standard, 6 civilizations, 300
turns). The draft's own figures reproduced approximately, not exactly: its run was not this commit
at the defaults.

| Draft | Found |
|---|---|
| `garrison_holds` +78.7% error, skill -6.58 | a yes/no gate, not a probability: "does not hold" for 90% of threatened cities; 12.1% of those lost, 1.6% of the rest |
| `sortie` +50.8% | a gate: refuses 44%; refused 4.9% lost, allowed 1.9% |
| `peril` +18.0% | an alarm: 24.0% of "in peril" lost, 4.0% of the rest; recall 70% |
| `holds2_now` "already calibrated" (-0.3%) | right on average (16.7% / 16.1%), skill -0.06, little order between 10% and 90% |
| `assault2` 14.6% / 44.4% | real, and concentrated in one bin: acted strikes forecast under 10% took the city 26% of the time that turn (148 of 183 strikes); above it, 34 of 35; `assault2`'s under-10% bin, 40% (68) |
| 39.3% idle@war | 39.4%, but a census of places: 68% of those unit-turns moved; 34.6% at peace; raid wars included |
| 43% of raid wars end quietly | 38% (15 of 40); 14 of the 15 were parties that never reached the enemy's land |
| ~85% City States / Aristocracy; Theocracy and Magocracy 0 | 74%; 0 and 0 confirmed; reachability not checked |
| 57% of Muster withdrawals on the turn ordered (before Sprint 1) | from the Sprint 1 commit (Normal); not re-run; the fix is on master |
| `declare_raid` reads danger before the declaration | confirmed in code; that it causes the quiet endings is not established |
| `direct_vassals` never sends Defend, Support or Raid; raid offense never on | confirmed in code |
| no back row past tier 1; `squads.rs` only sorts | confirmed in code |
| one `campaign::Op` at a time | confirmed in code |
| four callers race on the order queue | four modules call the order API directly; races within a turn not counted |
| `COMMISSION_OUTRIGHT` broke civic pricing in `prices.rs` (AI_LOG) | not in the log; `prices::civic_parts` reads `civic_value`, but no deal price moved without the outright (seeds 1-12); it reaches research (23 of 226 choices); council votes cannot reach it (only Liberty is forced) |
| hooks in 5-10 choke points per system | about 74 calls in 18 modules into the content modules; 22 calls in 9 into the probes |
| `idle@war` and `army_away` falls as the case for the military allocator | `idle@war` counts places; `army_away` (beyond 5 plots, after `empty`) misses the force near. Counted directly: 46 of 124 falls had more of the city owner's strength outside the city than the captor's at it; 32 of 41 empty cities lost to barbarians had their owner's military within 5 plots. The case is there, from other numbers |

## Appendix B. Reproducing the figures

```sh
python crates/ffh-cli/scripts/vital_signs.py --bin <ffh> --seeds 1-6 --turns 300 --out DIR
python crates/ffh-cli/scripts/calibration.py --load DIR --slice acted
```

`calibration.py --load` reads the scorecard's directory; `--slice acted` gives the acted and
declined tables with their reliability by tenth. Since Phase 0 the scorecard prints every figure
below itself: the raid wars by arrival in its section 5, the census and the city-fall cross-table
in section 6, the gates as alarms and the reliability tables in section 10 (docs/CALIBRATION.md,
"Output and the report", says how to read them).

- **The city-fall cross-table** reads each `city_fell` event in DIR's `seed_*.jsonl`:
  - undefended: `def_n == 0` or no `siege_turn`;
  - outclassed: `power < 0.6 × captor_power`;
  - near: the strength in `near` (the autopsy's within 5 plots, outside the city);
  - beyond: the sum of the strengths in `other_cities`, `home_field` and `abroad`;
  - each compared with `captor_near_str`.
  - Barbarian towns are those whose owner has no research and no gold.
- **Raid wars**: each `raid_war` event paired with its `raid_war_end` (`cause`; escalation is
  `declared` or `cap`), and the party's `raid_war` / `party` / `abroad` decisions between them. The
  decision names no enemy: while the raider has several raid wars open (a cascade to the target's
  vassal or master), it counts for the earliest declared, the party's target.
- **The army census**: the `army` counts (docs/AUTOPSY.md); `idle@war` is `home` + `other` over
  all places at war; moved is 1 - `_still` over the same places. The census keys only war or
  peace, so raid wars are apart by civ-game: each civ-game's war turns rebuilt from the `war`,
  `peace`, `raid_war` and `raid_war_end` events as full wars only, raid wars only or both (a
  crusade Host, brought alive at war, has no `war` event: not rebuilt). On seeds 1-12 no
  civ-game had raid wars only, so the split separates civ-games that never raided from the rest;
  a census of raid-war turns alone needs the census to key the kind of war.
