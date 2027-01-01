# Calibration: the AI's estimates as predictions

The AI decides on estimates: this stack takes that city, this garrison holds, this attack wins,
we can take their cities. The prediction ledger records each estimate as a prediction about
something the rules decide, lets the rules resolve it, and scores it, so that any estimator can
be measured as a predictor before a decision is built on it (docs/AI.md, "How AI changes are
checked", step 3).

It is part of telemetry (docs/TELEMETRY.md): on only when telemetry is on, it draws no random
number, changes no game state and is not saved. The code is `crates/ffh-core/src/telemetry_predict.rs`
(the ledger) and `crates/ffh-ai/src/predict.rs` (the horizons and shared recording).

## API

```rust
use ffh_core::telemetry::{Obj, Outcome, Prediction, HORIZON_THIS_TURN};

// A probability: pct is the chance (0..=100) the outcome happens within the horizon.
g.tel_predict(p, "assault", Outcome::CityCapturedBy { city, team }, 3, pct, || Obj::new().b("covers", ok).end());

// With a raw margin (`score`) and whether the AI acted on it:
g.tel_prediction(p, Prediction::new("war_takes_city", outcome, 40, if takes { 100 } else { 0 }).score(edge).acted(declared), || ctx);
```

- `kind`: the estimator's name (one per estimator and call site that means the same thing).
- `pct`: the predicted chance. A yes/no estimator records 100 or 0 and puts its margin, if it has
  one, in `score`.
- `horizon`: turns after the current turn within which the outcome counts. `HORIZON_THIS_TURN`
  (0) resolves at the end of the predicting player's turn.
- `acted`: whether the AI acted on the estimate. Record declined estimates too: a declined attack
  that would have won is as informative as an attack that lost.
- `ctx`: a JSON object of facts to slice by (`Obj`), built only when events are written and the
  prediction is kept.

## Outcomes

| Outcome | True when | False when | Void when |
|---|---|---|---|
| `CityCapturedBy { city, team }` | a player of `team` owns the city (on its plot: a captured city is a new city) within the horizon | the horizon ends, or no city stands there | – |
| `CityLost { city }` | its owner at prediction time no longer owns it (captured, traded, flipped, razed) within the horizon | the horizon ends with the owner holding it | – |
| `AttackWon { attacker }` | its next attack wins: a duel in which the defender dies, or an engagement on its side that takes or clears the plot (the unit standing) | it falls, or its side is repulsed | it withdraws, the engagement is held, or it makes no attack this turn |
| `StackClears { team, plot }` | no unit of a team at war with `team` that can defend stands on the plot when the horizon ends | one does | – |
| `AnyCityCapturedFrom { team, victim }` | `team` conquers a city of `victim` within the horizon | the horizon ends, or `team` dies | `victim` is destroyed first |
| `CityAttackedBy { city, team }` | an engagement is launched at the city's plot, or a duel fought on it, by `team` (`None`: any team other than the owner's), or the city is conquered by it without one | the horizon ends with the owner holding it | the city changes hands otherwise (traded, flipped, conquered by another team, razed) |

Resolution happens at the events (`player_acquire_city`, a duel, an engagement; `CityAttackedBy` at
the engagement's launch, `tel_autopsy_battle`, before its battle), at the end of
each player's turn (this turn's `StackClears` and `AttackWon`) and at the end of each game turn
(cities by their plots, horizons that ran out). Predictions still pending when the game ends are
not scored (`open` in the aggregates).

## De-duplication

The AI re-evaluates the same estimate every turn. The ledger keeps one pending prediction per
player, kind and subject (the outcome's city plot, unit, plot or pair of teams): the first one
made, until it resolves. Later calls for the same key do nothing (their `ctx` is not built). So
each resolved prediction is one sample: a city judged "in peril" for eight turns before it falls
counts once, at the first turn. One exception: within the turn it was made, a prediction the AI
declined (`acted(false)`) gives way to the same one acted on, so that the decision of that turn
is the one scored.

**By answer** (`Prediction::per_answer()`): for a yes/no state estimator the first answer is not
the only one worth scoring: a city judged "not in peril" at turn t and "in peril" at t+3 is two
answers. A prediction marked `per_answer` adds the tenth of its pct (0-9, .., 90-100) to the key, so
each distinct answer about a subject is scored on its own horizon from the turn it was first given
(the same answer given again waits for the pending one). Used by `peril`, `garrison_holds`,
`sortie`, `holds2_now` and `holds2_reinforced`. Samples of one city are then correlated; the
counts below are of answers, not of cities.

This also means a probability is scored at its first appearance, not its last: an `assault`
prediction made while the stacks are still gathering is the one resolved, not the sharper
estimate of the turn they strike. Kinds that should be scored at the moment of the decision
(`strike`, `attack`) use a horizon of 0.

## The estimators hooked

| Kind | Where | Outcome, horizon | pct | acted |
|---|---|---|---|---|
| `attack` | the unit the AI sends: `campaign::strike` (each attacker), `military::assault` (the attacker the rules pick), `units::attack_adjacent` | `AttackWon`, this turn | the odds it weighed (`get_combat_odds`; the field simulation's first-attack odds) | always |
| `sea_attack` | the warship the AI sends against ships on a water plot: `warships.rs` (`src` kill, gang, barbarian; ctx `prize`) | `AttackWon`, this turn | the rules' duel odds (`get_combat_odds`) | always |
| `field` | `military::assault` (go or not), declined targets in `best_adjacent` and the opportune capture | `StackClears`, this turn | `Sim::p_fall`; score `gain` | go |
| `assault` | `campaign::build_op` when a stack is next to a city we are at war with | `CityCapturedBy`, 3 turns | `p_fall` of the adjacent ring (no reserve); score: defender hit points left | the phase is `Strike` |
| `strike` | `campaign::strike`, before the first attack | `CityCapturedBy`, this turn | `p_fall` of the units able to attack | the strike starts |
| `garrison_holds` | `oracle::garrison_holds` with a threat in sight | `CityLost`, 10 turns | 0 when it holds, else 100; score defense - threat | holds |
| `peril` | `oracle::peril` (from `View::analyze`), each city with a threat in sight | `CityLost`, 10 turns | 100 in peril (threat above 1.5x the garrison), else 0; score threat - defense | – |
| `sortie` | `oracle::sortie_ok` with an enemy next to the city | `CityLost`, 3 turns | 0 when a sortie is allowed, else 100; score our margin | allowed |
| `war_takes_city` | `diplomacy::manage` at a prepared war's declaration (acted) or drop at the re-check | `AnyCityCapturedFrom`, 40 turns | `can_take_cities_at` at the re-check's 100% margin, yes/no; score attack / needed in percent | declared |
| `fight_on` | `diplomacy::manage`, a cash-out refused because our army is at their next city | `AnyCityCapturedFrom`, 10 turns | 100 | always |
| `incoming3`, `incoming6`, `incoming10` | `View::analyze` (`predict::incoming`), once per player-turn: every city with a hostile stack in reach, and at war with a civilization every other city too (pct 0); by answer | `CityAttackedBy { team: None }`, 3 / 6 / 10 turns | `threat::incoming`'s chance of an attack within the horizon | – |
| `invasion` | `naval::invasion_fleet_waits` (switch `INVASION`), when the assault fleet sails | `CityCapturedBy` the invader, 10 turns | the forecast's chance the army aboard, landed on the plan's landing plot, takes the city on its next turn against the garrison and its support (`invasion::take`); score the same per mille; ctx the city's `x`, `y`, the force, ships, escorts, support | always |
| `lost2_as_is`, `lost2_reinforced` | the same cities | `CityLost`, 10 turns | the chance of an attack within 10 turns x the forecast of the expected force against the garrison as it stands / reinforced; score the forecast (per mille); by answer | – |
| `approach3`, `approach6`, `approach10` | the same cities (`predict::incoming`, `FFH_AI_SHADOW_THREAT=1`) | `CityAttackedBy { team: None }`, 3 / 6 / 10 turns | the directional-approach baseline (`threat::Approach`): per owner, its soonest stack able to stand next to the city within 3 turns, a level by `eta` and heading; ctx `eta`, `heading`, `incoming` (threat.rs's pct); by answer (section "P3") | – |
| `oracle_lost`, `oracle_lost_reinforced` | `View::analyze` (`predict::oracle`), once per player-turn: every city with a hostile stack in reach of the directional-approach baseline; by answer | `CityLost`, 10 turns | Layer 1's `oracle::city_threat` as the garrison stands / reinforced; ctx its parts (`civ_eta`, `civ_heading`, `civ_owners`, `band_eta`, `p_civ`, `p_band`, the falls) and `x`, `y`; the decision `oracle` / `cities` traces today's gates beside it (section "Layer 1's `lost`") | – |

Beside each of these, the rules' battle forecast (`forecast.rs`, below) answers the same question
as its own kind, with the same outcome and horizon and the old decision's `acted` (the AI still
acts on the old estimate, so the pairs are scored on identical events):

| Kind | Beside | pct |
|---|---|---|
| `field2` | `field` (every site) | the plot falls in the battles the pool on the group's plot fights this turn (its formation, then its reserve); ctx `one`: in the first battle alone |
| `assault2`, `strike2` | `assault`, `strike` | the city falls in the battles the units next to it fight, the plot with the most of them first; ctx `one` |
| `attack2` | `attack` (every site) | the battle the unit's plot fights wipes out the defender's line (taken or cleared) times the chance the unit does not fall |
| `assault3`, `strike3` | `assault2`, `strike2` (recorded by `predict::city2` after them) | the city falls in the turn's battles with the attackers pressing on as the rules allow (`forecast::assault_pressing`), every unit of ours that can attack from the plots the `*2` kind's units stand on (`forecast::ring`); ctx `p2` (the `*2` kind's pct), `launchers` (pressing on, the `*2` kind's units alone), `ring_waves` (the ring, every unit once), per mille, which part the causes apart (section "P1" below) |
| `attack3` | `attack2` (recorded after it) | the same battle scored as the outcome is (`forecast::attack_verdict`): the chance the unit's side takes or clears the plot and the unit stands, over the chance of an answer (it stands, the battle undecided: void); ctx `won`, `lost` (per mille), `p2` |
| `holds2_now`, `holds2_reinforced` | `peril` (each city with a threat in sight; `garrison_holds` asks the same question of the same cities and is not repeated) | the city falls to the worst of the enemy stacks within reach and the union of one player's stacks, as the garrison stands / with the units of ours that arrive first; by answer. Since 2027-01-01 a city with nobody in it reads as falling (0 before), a reinforcement counts from the turn it stands in the city (one turn late before), and a raid war's enemy and a seal's guards are no stacks |
| `holds3_now`, `holds3_reinforced` | `holds2_*` (recorded after them) | the same with each attack pressing on as the rules allow (`forecast::holds_pressing`); ctx `now3`, `reinforced3` beside `now`, `reinforced` (section "P4") |

`Sim::p_fall` (`combat_sim.rs`) is the product over the defenders of the simulation's chance each
has fallen, treated as independent: the simulation's own idea of "every defender falls", which
`covers` turns into yes/no at its sureness thresholds.

Not hooked: `defense::deterrence` (it predicts what a rival's war gate would decide, not an
outcome the rules resolve); `diplomacy::can_take_city` in `naval.rs` (an amphibious target's
choice, with no time at which the landing is expected); the war-of-expansion gate when a war is
only prepared (the declaration's re-check is the estimate acted on); `end_war_val` and the peace
offers (they price a peace, they do not predict an event).

## Adding a prediction for a new estimator

1. Find where the estimate is computed and the decision taken on it; pick the `Outcome` the
   estimate is about (add a variant in `telemetry_predict.rs` only if none fits and the rules
   can resolve it without AI code).
2. Pick a horizon (a named constant in `crates/ffh-ai/src/predict.rs`) and a pct: the
   estimator's probability, or 100/0 with its margin as `score`.
3. Record both branches, acted and declined, behind `if g.telemetry.on()`, computing nothing
   the decision does not already compute unless telemetry is on.
4. Put the facts to slice by in `ctx` (`Obj::new().b(..).i(..).end()`).
5. Check that nothing changed: `FFH_TELEMETRY` unset, the same seed gives the same `ffh stats`
   checksum before and after; the test `crates/ffh-ai/tests/telemetry.rs` passes.

## Output and the report

Each resolved prediction is one event in `FFH_TELEMETRY_FILE`:
`{"t":turn_resolved,"e":"prediction","p":..,"kind":..,"civ":..,"turn_made":..,"turn_resolved":..,"horizon":..,"pct":..,"score":..,"acted":..,"outcome":true|false|null,"void":true?,"ctx":{..}}`.
The aggregates are in the stats JSON, `telemetry.predictions.<player>.<kind>`: `n`, `void`,
`hits`, `sum_pct`, `brier` (sum of (pct - 100 x outcome)^2; the Brier score is
`brier / n / 10000`), `bins` (ten `[count, hits]` by predicted pct) and `open`.

```
python3 crates/ffh-cli/scripts/calibration.py --bin $W --seeds 1-24 --turns 300 --out DIR
python3 crates/ffh-cli/scripts/calibration.py --load DIR [--kind assault,strike] [--slice acted] [--by civ] [--json]
```

The report reads the two sorts of kind differently, told apart by their answers. `vital_signs.py`'s
section 10 prints the same tables (from the same code), acted and declined apart.

**Yes/no gates and alarms** (every answer 0 or 100: `garrison_holds`, `sortie`, `peril`,
`war_takes_city`, `fight_on`). Not probabilities: a 0/100 answer's Brier "error" is mostly how often
it says yes, and some gates fold in rules that predict nothing (`garrison_holds` also says "no"
whenever unit upkeep is free or a rival city is within 8 plots). Each is one row:

| Column | Meaning |
|---|---|
| answers | resolved answers (by answer for `per_answer` kinds) |
| yes, yes% | answers of 100 (the outcome predicted: "does not hold", "sortie refused", "in peril") and their share: how often the alarm fires |
| precision | the outcome's rate when it said yes |
| when no | the outcome's rate when it said no |
| recall | the share of the outcomes that had a yes before them |
| horizon | turns within which the outcome counts |

Read it as an alarm: an alarm is useful when precision is well above the rate when no (it
separates) and recall is high at a yes rate the decision can afford (every yes costs a defender
moved, a sortie not made). A gate that says yes to 90% of the cities it is asked about has
precision close to the base rate whatever its recall.

**Probabilities** (`holds2_*` and `holds3_*`, `strike2` and `strike3`, `assault2` and `assault3`,
`attack2` and `attack3`, `field2`, `oracle_lost` and `oracle_lost_reinforced`, the
old `attack`, `field`, `strike`, `assault`, `sea_attack`, and with `FFH_AI_SHADOW_THREAT=1`
`incoming*`, `lost2_*`). **The reliability table is the measure**: per tenth of the predicted pct
(0-9, 10-19, .., 90-100), n, the mean predicted pct and the observed rate. A calibrated estimator's
rows sit on the diagonal (observed close to predicted, in every row that has answers); a row far
off is a place the estimator is wrong, whatever the averages say. Read it row by row with its n:
- the rows that hold most answers decide what a decision built on it does most of the time (most
  `strike2` answers are in 0-9, so its 0-9 row is the question);
- a gap in one row with a good diagonal elsewhere is a specific blind spot, not a bias;
- observed rates that do not rise with the tenth (a flat middle) mean the estimator does not
  order the cases: little resolution, even if its mean matches.

Beside the table, labelled and not the measure: N resolved and void; the mean predicted pct
against the observed rate (a gap is an overall bias); the Brier score and its skill against always
predicting the observed rate (one number that mixes the rows: it can be near 0 with a good
diagonal and a few bad rows, or positive from the extremes alone); the 2x2 table at
`--threshold` (50%) with precision and recall.

`--slice acted` puts each kind's acted and declined answers (the prediction's `acted`) beside the
whole, one column group each (kinds without the field, such as `holds2_*` and `peril`, have the
whole only). A declined estimate is not tested by an action of ours (a declined `field` attack
resolves on what the plot holds anyway, usually false), so judge an estimator's calibration on the
acted slice and its missed chances on the declined one. Since switch `FORECAST` the AI acts on the
forecast itself, so the acted slice of `strike2`, `field2` and `attack2` is selected by the
prediction: compare reliability rows, not skill scores, with the figures below, which were
measured before it. Other slice keys (`--by civ`, `--slice src`) put up to three values side by
side and print one table per value beyond that.

`vital_signs.py` flags a reliability row with at least 30 answers whose observed rate is 20 points
or more from its mean predicted pct (the acted slice, or the whole for kinds without it).

## The battle forecast (`forecast.rs`)

An estimator built on the rules' own battle code (docs/AI.md, step 3: "prefer an estimator that runs
the rules' own code"): the engagement preview's forecast (`Game::engage_preview`, docs/ENGAGEMENTS.md,
"The attack preview") made for battles that are not on the board yet. Measured here against the
old estimators. The AI's attack decisions read it since switch `FORECAST` (docs/AI.md, "On the
forecast" under Field armies; `crates/ffh-ai/src/military.rs`, `campaign.rs`); the ledger's kinds
below were measured before, when no decision used it. Recording stays pure: `ffh stats` gives the
same game with telemetry on and off.

### In the rules (`crates/ffh-core/src/engagement/preview.rs`)

- `Game::engage_forecast_if(attackers, from, target, extra_defenders, runs, sight, when)`: one
  battle of `attackers` (one player's, wherever they stand) attacking `target` as if from `from`
  (a plot next to it: the approach's slots, river crossing and ground), against the defenders on
  `target` plus `extra_defenders` as if they stood there. It builds the preview's own plan
  (`engage_plan_finish`: the defender's formation, the summons in a copy of the game, the set-up)
  and samples it with the preview's per-battle code (`engage_sample_battle`) on the preview's seed
  (both formations, the plots, the turn). The attackers are taken as one force in the auto
  formation (5 places), not by their squads. For a real attack (the pool on `from`, no extras)
  whose strongest squad is the pool's auto formation it equals `engage_preview(..).forecast` at
  the same runs (test
  `the_forecast_if_is_the_preview_of_the_battle_it_imagines`, which also moves the imagined units
  there for real and gets the same numbers).
  - The pool: units on `from` that can attack now as the real fight picks them, others if they
    could stand on `from` and attack (`engage_could_attack_from_war`: a land unit able to attack, not
    a missile, within its combat limit; moves not counted). `when`:
    `ForecastTurn::Now`, or `ForecastTurn::Next` (moves and attacks restored: an enemy stack
    forecast during our turn; without it, enemy stacks next to a city with their moves spent had
    no attacker and the city looked safe).
  - `sight`: `ForecastSight::Attacker` refuses a target the attacker's team does not see, as the
    preview does; `ForecastSight::Defender` does not test it. The AI's layer passes `Defender` and
    applies its own rule (`view::sees_units`, the fog rule of its attacks; `known_threat` for the
    enemy units it defends against). Invisible units are never defenders either way (the rules'
    candidates). An extra defender keeps its own state (damage, fortification).
  - `Err`: attackers of several players, `from` not next to the target, a water target, no unit
    that could attack, nobody to fight, the target unseen (`Attacker`).
- `Game::engage_forecast_waves(attacks, target, extras, runs, sight, when)`: the battles a turn's
  attacks fight one after another: each entry's pool in its auto formation, then its reserve in
  theirs (every unit once, at most `FORECAST_MAX_WAVES` = 8 battles), then the next entry. In each
  run the defenders that fell or fled are gone, the survivors keep their damage, the strikers used
  up stay used up (the city's guards are defenders like the rest; until 2026-11-30 the city's
  Sentinels kept their HP); each battle meets the defenders left (its
  plan built once per set of defenders left). Approximation: the defender's formation of the
  survivors is the rules' auto formation from the game's state (earlier damage in the run does not
  reorder it). Test `the_forecast_of_waves_carries_the_battle_on`.
- `Game::engage_forecast_assault(attacks, target, extras, runs, sight, when)` (2026-12-05, P1):
  the waves with the attackers pressing on as the rules allow (docs/ENGAGEMENTS.md, "Pressing
  on"): on a city a unit that fought and lives may fight it again, up to
  `engage_assault_battles()` (3) battles a turn (with `Now`, the battles it has fought there
  this turn counted). Before each battle the entry with the most units able to attack fights
  (the AI's strike orders from the plot with the most) with the strongest of those units'
  squads, as the real fight picks it (`engage_attacking_squads`, `engage_strongest_squad`; the
  waves and `engage_forecast_if` take the pool as one force in the auto formation instead); a
  battle with a unit pressing on is not struck by the city's buildings; the battles go on until
  the plot falls, nobody can attack, or `FORECAST_MAX_ASSAULT_BATTLES` = 24. Elsewhere each unit
  fights once, as in the waves. Plans are built once per (entry, formation, defenders left).
  The strike decides on it since 2026-12-06 (section "P1c"), in stages:
  `engage_forecast_assault_staged` makes the plans once and plays more runs only where the first
  look is close to a bar, read through `forecast::decide_assault`. A run its bounds cut short is
  left out of the estimate. Test
  `the_forecast_of_an_assault_presses_on` (5 Champions in one squad take a guarded city the
  waves never take; units with their battles spent there this turn do not; the same Champions
  in five one-unit squads take it less often; elsewhere, one squad, within sampling of the
  waves).
- `Game::engage_forecast_if_verdicts(..)`: `engage_forecast_if`'s battle (the same plan, seed
  and runs) counted as the ledger scores an attack (`AttackWon`): per committed attacker, the
  chance its side takes or clears the plot and it stands, and the chance it falls or its side is
  repulsed. Test `the_verdicts_count_the_forecasts_battles`.

Cost (release, this shared 4-core machine; test `forecast_if_timing`, `--ignored`): one battle at
200 runs (the preview's) ~1.5 ms small (3 v 2), 3.3 ms medium (6 v 4), 9.8 ms large (13 v 10 in a
city); at 50 runs 0.4 / 1.0 / 3.3 ms; at 20 runs 0.19 / 0.47 / 1.6 ms: linear in runs and in
battles (waves).

### The AI's layer (`crates/ffh-ai/src/forecast.rs`)

- `attack(g, cache, units, from, target) -> Option<Est>`: one battle (`RUNS` = 60).
- `attack_turn(g, cache, attacks, target)`, `assault(g, cache, attacks, city)`: the turn's battles
  (`by_plot` groups our units next to the target by plot, the plot with the most first).
- `assault_pressing(g, cache, attacks, city)`: the same with the attackers pressing on
  (`engage_forecast_assault_staged`); `ring(g, p, units, target)`: every unit of ours that can attack
  from the plots `units` stand on, by plot; `attack_verdict(g, units, u, from, target)`: unit
  `u`'s attack as the ledger scores it (`engage_forecast_if_verdicts`; not cached). These three are
  read by the ledger only.
- `decide_turn`, `decide_assault` (switch `FORECAST`): the forecast an attack decision reads, the
  waves (field attacks) or the assault pressing on (every attack on a city), played with `FAST_RUNS` first and again with `RUNS` when the
  chance the plot falls is within `RECHECK_MARGIN` of one of the decision's bars.
- `Est`: `p_take` (the plot falls), `p_wipe`, `p_repulsed` (per mille), own and enemy losses
  (x100), committed fighters per side.
- `holds(g, cache, flood, city) -> Hold`: the enemy units the owner sees (`known_threat`; at war,
  land units able to attack, no animals, no garrison in its own city) within `HOLD_RADIUS` = 3,
  grouped by plot and owner; each stack's approach (the first plot next to the city its slowest
  unit reaches, `reach::Flood` as that unit moves) and turns (at most `HOLD_STRIKE_TURNS` = 2; the
  soonest `HOLD_MAX_STACKS` = 6). Each stack's battles (`ForecastTurn::Next`, `HOLD_RUNS` = 40) as
  the garrison stands and with the units of ours that reach the city first (the nearest
  `REINFORCE_K` = 6 within `REINFORCE_RADIUS` = 6, each flooded to the city); and the union of one
  player's stacks, each from its own approach. `Hold`: `p_fall_now`, `p_fall_reinforced` (the worst
  of single and union), the parts, the reinforcements, the turns to the soonest strike, the stacks.
- `Cache`: one per player and game turn, kept by the controller (`Ai::forecasts`) and lent to the
  `View`; entries keyed by the inputs (sorted) and checked against a fingerprint of what changes
  within a turn (every unit involved and on the target: place, damage, moves, attacks, experience,
  level, promotions, fortification; the target's owner, feature and improvement, its city's
  defence damage; a city's guards are units on the target; until 2026-11-30 also each of its
  Sentinels' damage).

Calls (16 games, 300 turns, telemetry on, every shadow prediction above): 5,190 forecasts asked per
game (17 per game turn; 6.5 per player-turn call that asked any), 4% answered by the cache; the
games took +6.5 s each (+97% of the game time with telemetry on; ~1.3 ms per forecast played,
waves included). Counted in the stats JSON as `decisions.forecast` (`calls`, `played`).

### Calibration against the old estimators

16 games (seeds 1-16, 6 civs, small map, 300 turns), the acted slice (`calibration.py --slice
acted`): the same events for each pair.

| Pair (acted) | N | predicted | observed | Brier | skill |
|---|---|---|---|---|---|
| `field` | 2191 | 91.5% | 85.7% | 0.099 | +0.20 |
| `field2` | 2215 | 86.9% | 85.8% | 0.053 | **+0.57** |
| `strike` | 291 | 84.4% | 90.0% | 0.102 | -0.14 |
| `strike2` | 291 | 94.0% | 90.0% | 0.048 | **+0.47** |
| `assault` | 269 | 85.0% | 87.7% | 0.124 | -0.15 |
| `assault2` | 265 | 92.2% | 87.5% | 0.117 | -0.07 |
| `attack` | 2765 | 72.8% | 92.9% | 0.194 | -1.95 |
| `attack2` | 2737 | 87.8% | 92.8% | 0.034 | **+0.48** |

Reliability (tenth of predicted pct: n / observed):

- `field`: 0-9 73/18%, 60-69 33/42%, 70-79 115/49%, 80-89 250/84%, 90-100 1709/93%. `field2`:
  0-9 115/8%, 10-19 22/18%, 20-29 30/27%, 30-39 54/24%, 40-49 50/40%, 50-59 50/56%, 60-69 55/69%,
  70-79 43/67%, 80-89 51/84%, 90-100 1745/98%: on the diagonal.
- `strike`: 40-49 9/78%, 50-59 22/77%, 60-69 30/77%, 70-79 28/89%, 80-89 41/95%, 90-100 157/94%
  (pessimistic in the middle). `strike2`: 0-29 12/0%, 60-69 5/40%, 70-79 5/60%, 80-89 6/67%,
  90-100 260/97%.
- `assault`: 40-49 7/100%, 50-59 17/82%, 60-69 25/88%, 90-100 153/92%. `assault2`: 0-9 13/62%,
  90-100 231/92%. Its misses are of the horizon (3 turns: units that come after the estimate join
  the assault), not of the battle.
- `attack`: 0-9 215/91%, 20-29 168/94%, 30-39 97/95% (no skill). `attack2`: 0-9 147/5%, 10-49
  141/74%, 50-89 264/94%, 90-100 2185/99.9% (pessimistic in the middle: the unit's fall and the
  line's wipe are not independent, a unit falls less when its side wins). These `attack2` numbers
  are of `p_wipe` x (1 - fall) as the code now records it, rescored from the same games' ctx; the
  run recorded `p_take` x (1 - fall), which missed the attacks that cleared a plot and left a
  reserve (0-9: 224/37%). Under engagements "this unit wins" keeps a meaning (the ledger's
  `AttackWon`: its side takes or clears the plot and it does not fall), but it is the stack's
  question with a unit's survival attached: decisions belong on `field2`.

What the first version got wrong, found in the misses and fixed: it forecast one battle against an
outcome of the turn (`field2` 90-100: 68% observed; `strike2` 0-9: 58% taken): a plot falls to the
reserve and to the next plot's stack after the first battle, so the forecast now plays the turn's
battles (`engage_forecast_waves`); and the enemy stacks with their moves spent (below).

Defensive (every answer, by answer; outcome: the city lost within 10 turns):

| Estimator | N | predicted | observed | Brier | skill | at 50%: precision / recall | best F1 |
|---|---|---|---|---|---|---|---|
| `peril` | 4279 | 20.2% | 9.0% | 0.172 | -1.10 | 30% / 66% | 0.41 (yes/no: any threshold) |
| `holds2_now` | 4605 | 23.7% | 9.1% | 0.167 | -1.01 | 27% / 69% | 0.44 at 98%: 38% / 53% |
| `holds2_reinforced` | 4221 | 16.8% | 11.4% | 0.127 | -0.26 | 40% / 59% | 0.49 at 73%: 45% / 54% |

`holds2_reinforced` reliability: 0-9 3226/5%, 10-19 111/12%, 20-29 65/18%, 30-39 60/12%, 40-49
55/22%, 50-59 44/18%, 60-69 44/18%, 70-79 65/31%, 80-89 61/33%, 90-100 490/46%.

The defensive forecast answers "if the stacks attack, does the city fall"; the outcome also needs
the attack. Split by whether an engagement was fought on the city within the horizon (the
`engagement` events at its plot): not attacked, 1% of the answers saw the city lost whatever the
forecast said (90-100: 2%); attacked, 89-92% did (by civilizations only, 97%). The attacks come when
the attacker has the force, often more than was in reach when the answer was given: of the answers
followed by an attack 5-10 turns later, `holds2_reinforced` had said 0-9% for 73 of 121, and 79% of
those cities fell. Where the attack came on the turn of the answer or the next, the battle is
forecast close (`holds2_now`: predicted 79%, observed 90%; 0-9 9/44%, 90-100 53/96%). So the battle
is forecast well and the attack not at all: a decision on `holds2` needs a second estimate, whether
(and with what) they will attack, which the ledger can measure the same way. The reinforced figure
assumes the units come: of the 18 cities lost at once with `holds2_reinforced` below 30%, 12 had
reinforcements counted (whether they came is not recorded).

Done since: the strike and field go/no-go on `strike2` and `field2` (switch `FORECAST`). Not done:
the formation of the survivors reordered by their damage within a run of waves. The
attack-likelihood estimate is below; the military allocator's defence job and the fortification
demand are built on what came of it (section "Layer 1's `lost`").

### P1: the near-zero bin (2026-12-05)

docs/AI_ARCHITECTURE.md, section 4.4: strikes forecast under 10% took the city 26% of the time
and attacks forecast under 10% won 76% of the time. Ledger only: no decision changed in this step
(the strike moved in P1c, below); the new kinds are recorded beside the old at the same
sites, with the same outcome, horizon and `acted`. Seeds 1-12 are the Phase 0 base's games (6
civs, standard map, 300 turns, telemetry on); seeds 101-112 are fresh.

**The cause** (seeds 1-12, the bin's events: each strike's steps (`attack_rule` decisions), its
battles (`engagement`) and the capture). `strike2` acted, 0-9: 289 answers, 75 took the city:

| Candidate | Of the 75 successes |
|---|---|
| (a) pressing on: a unit that fought the city attacks it again, up to 3 battles a turn; the forecast played each unit once | **68 rise to 50% or more** (74 to 10% or more) when the launchers' forecast presses on (`ctx.launchers`); 67 fought more battles than the waves play |
| (b) later units: units of ours on the launchers' plots beyond the launchers (an order from a plot commits them all) | 2 (3 to 10% or more) when the waves forecast takes the whole ring (`ctx.ring_waves`); 11 had such units |
| (b') a later strike or another attack site that turn | 0 |
| (c) a capture by an ally or a vassal | 0: all 75 fell to the striker, 63 in its own battle, 12 walked into after its battles cleared the defenders |
| (e) the waves' cap of 8 battles | 0 needed more than 8 |
| (f) the guards | not a cause of their own: they fight last in a squad of their own, so a turn's battles reach them only by pressing on; both forecasts count them as defenders |

Pressing on and the ring together put 70 of the 75 at 50% or more. Of the bin's 213 failures the
pressing-on forecast puts 34 at 50% or more. `assault2` (3 turns) is the same estimate earlier:
of its 60 acted 0-9 successes, pressing on lifts 35 to 50% or more (48 to 10% or more); the
rest is the horizon (strikes and units that come after the estimate).

`attack2` (d): 0-9, 990 answers, 756 won. 681 of the wins (90%) took the plot without wiping the
defender's line out (`p_take` 500 or more, `p_wipe` under 100: outside a city the defenders who
lose are pushed back). The outcome (`AttackWon`: the side takes or clears the plot, the unit
stands) was right and the score wrong: `attack2` is the line's wipe times the unit's survival,
treated as independent. `attack3` scores the same battles as the outcome does
(`engage_forecast_if_verdicts`): won over won plus lost, an undecided battle void; it puts 668
of the 681 at 50% or more.

**A second cause the first estimator showed: squads.** The pressing-on forecast built first
took each battle's attackers as `engage_forecast_waves` does, the pool's auto formation (up to
the squad size, 3 to 5). On seeds 1-12 it emptied the near-zero bin (121 answers, 0% taken) but
was optimistic above it (strike3 acted 90-100: 168 answers, 77% taken; predicted 57% in all
against 39% observed; skill +0.33). The real fight sends the strongest of the squads on the plot:
the AI's strike battles fielded 2.3 to 2.9 units each with 5 to 8 units a plot (only 131 of 885
battles from one plot fielded the pool's full formation). `engage_forecast_assault` now picks
each battle's squad as the real fight does (`engage_attacking_squads`, `engage_strongest_squad`).
`engage_forecast_waves` and `engage_forecast_if`, which decisions read, keep the auto formation:
their high bins sit on the diagonal because the AI goes only when the force is ample, but the
same approximation stands in them (open below).

The fresh seeds repeat the cause: of the 76 successes in `strike2`'s acted 0-9 bin on seeds
101-112, pressing on lifts 65 to 50% or more (70 to 10% or more), the ring alone 2.

**Reliability** (n / observed, by tenth of the predicted pct; old the `*2` kind, new the `*3`;
the same events in each pair):

`strike2` vs `strike3`, acted:

| bin | 1-12 `strike2` | 1-12 `strike3` | 101-112 `strike2` | 101-112 `strike3` |
|---|---|---|---|---|
| 0-9 | 289 / 26% | 138 / 1% | 216 / 35% | 86 / 7% |
| 10-19 | 6 / 100% | 21 / 33% | 5 / 60% | 12 / 50% |
| 20-29 | 2 / 50% | 14 / 0% | 7 / 71% | 8 / 12% |
| 30-39 | 10 / 90% | 8 / 12% | 6 / 100% | 5 / 40% |
| 40-49 | 3 / 67% | 12 / 25% | 1 / 100% | 7 / 0% |
| 50-59 | 3 / 100% | 9 / 22% | 2 / 100% | 8 / 25% |
| 60-69 | 2 / 100% | 5 / 60% | 2 / 100% | 5 / 60% |
| 70-79 | 6 / 100% | 11 / 45% | 4 / 75% | 5 / 80% |
| 80-89 | 3 / 67% | 18 / 33% | 8 / 100% | 15 / 40% |
| 90-100 | 36 / 92% | 124 / 90% | 34 / 91% | 134 / 80% |
| predicted / observed | 14% / 39% | 47% / 39% | 18% / 48% | 58% / 48% |
| Brier / skill | 0.249 / -0.05 | 0.111 / +0.53 | 0.310 / -0.24 | 0.177 / +0.29 |

`strike2` vs `strike3`, declined:

| bin | 1-12 `strike2` | 1-12 `strike3` | 101-112 `strike2` | 101-112 `strike3` |
|---|---|---|---|---|
| 0-9 | 167 / 0% | 144 / 0% | 89 / 0% | 79 / 0% |
| 10-19 | - | 3 / 0% | - | 2 / 0% |
| 20-29 | - | 3 / 0% | - | - |
| 30-39 | - | 3 / 0% | - | - |
| 40-49 | - | - | - | 1 / 0% |
| 50-59 | - | - | - | 2 / 0% |
| 60-69 | - | - | - | - |
| 70-79 | - | - | - | - |
| 80-89 | - | 1 / 0% | - | 2 / 0% |
| 90-100 | - | 13 / 0% | - | 3 / 0% |
| predicted / observed | 0% / 0% | 9% / 0% | 0% / 0% | 7% / 0% |
| Brier / skill | - | - | - | - |

`assault2` vs `assault3`, acted:

| bin | 1-12 `assault2` | 1-12 `assault3` | 101-112 `assault2` | 101-112 `assault3` |
|---|---|---|---|---|
| 0-9 | 128 / 47% | 52 / 23% | 118 / 60% | 34 / 26% |
| 10-19 | 1 / 100% | 8 / 50% | 5 / 80% | 3 / 100% |
| 20-29 | 1 / 0% | 8 / 62% | 4 / 100% | 6 / 67% |
| 30-39 | 4 / 100% | 4 / 0% | 1 / 100% | 4 / 75% |
| 40-49 | 2 / 0% | 5 / 60% | 1 / 100% | 2 / 50% |
| 50-59 | 1 / 100% | 1 / 0% | 4 / 75% | 8 / 75% |
| 60-69 | 3 / 100% | 1 / 100% | 3 / 100% | 2 / 50% |
| 70-79 | 4 / 75% | 5 / 60% | 2 / 100% | 3 / 33% |
| 80-89 | 3 / 67% | 7 / 71% | 4 / 100% | 12 / 58% |
| 90-100 | 25 / 84% | 81 / 77% | 21 / 81% | 89 / 84% |
| predicted / observed | 20% / 55% | 57% / 55% | 20% / 67% | 68% / 67% |
| Brier / skill | 0.401 / -0.62 | 0.241 / +0.03 | 0.505 / -1.30 | 0.221 / -0.01 |

`assault2` vs `assault3`, declined:

| bin | 1-12 `assault2` | 1-12 `assault3` | 101-112 `assault2` | 101-112 `assault3` |
|---|---|---|---|---|
| 0-9 | 200 / 18% | 133 / 10% | 141 / 21% | 94 / 18% |
| 10-19 | 1 / 0% | 9 / 0% | 2 / 0% | 9 / 22% |
| 20-29 | 1 / 100% | 6 / 33% | 1 / 0% | 3 / 0% |
| 30-39 | 1 / 100% | 6 / 17% | 1 / 0% | 2 / 50% |
| 40-49 | 1 / 0% | 6 / 50% | 1 / 100% | 3 / 0% |
| 50-59 | - | 4 / 0% | - | 3 / 33% |
| 60-69 | 1 / 100% | 5 / 40% | - | 1 / 0% |
| 70-79 | - | 2 / 0% | - | 2 / 100% |
| 80-89 | - | 9 / 33% | - | 4 / 25% |
| 90-100 | - | 25 / 64% | - | 25 / 28% |
| predicted / observed | 1% / 20% | 23% / 20% | 1% / 21% | 25% / 21% |
| Brier / skill | 0.187 / -0.19 | 0.161 / -0.03 | 0.209 / -0.25 | 0.281 / -0.68 |

`attack2` vs `attack3`, acted:

| bin | 1-12 `attack2` | 1-12 `attack3` | 101-112 `attack2` | 101-112 `attack3` |
|---|---|---|---|---|
| 0-9 | 990 / 76% | 136 / 12% | 1013 / 76% | 153 / 14% |
| 10-19 | 116 / 90% | 21 / 29% | 123 / 86% | 17 / 29% |
| 20-29 | 99 / 78% | 24 / 42% | 103 / 86% | 21 / 29% |
| 30-39 | 86 / 88% | 24 / 42% | 77 / 82% | 28 / 32% |
| 40-49 | 109 / 87% | 36 / 47% | 101 / 87% | 44 / 55% |
| 50-59 | 114 / 89% | 50 / 52% | 152 / 93% | 51 / 53% |
| 60-69 | 197 / 97% | 54 / 57% | 211 / 96% | 54 / 59% |
| 70-79 | 223 / 96% | 91 / 74% | 258 / 95% | 85 / 82% |
| 80-89 | 359 / 96% | 130 / 82% | 492 / 98% | 101 / 77% |
| 90-100 | 3320 / 99% | 5047 / 98% | 4654 / 100% | 6630 / 99% |
| predicted / observed | 72% / 94% | 95% / 94% | 77% / 95% | 96% / 95% |
| Brier / skill | 0.186 / -2.15 | 0.032 / +0.46 | 0.150 / -2.09 | 0.026 / +0.46 |

On the fresh seeds the near-zero bin is near the diagonal for strikes and attacks: `strike3`
0-9 took the city 7% of the time (86 answers; `strike2` 35%), `attack3` 0-9 won 14% (153;
`attack2` 76%). Above it `strike3` over-predicts the capture: its top bin took the city 90% of
the time on seeds 1-12 and 80% on the fresh seeds, its middle (10-89) 28% and 37%, and in all
it predicted 47% and 58% against 39% and 48% observed. The endings below put those misses in the
act, not the battle. `attack3` is on the diagonal from 40% up and a little pessimistic below
(10-39: 29% to 42% observed; not examined). The declined strikes took no city (the outcome needs
the strike); the declined `assault3` captures came by strikes later in the horizon.

**What the misses left are** (`strike3` acted, by how the strike ended: taken; the AI stopped
(its last step said no); emptied (a battle killed the last defender and nobody moved in); ran
out (its last step said go and no attacker was left)):

| `strike3` acted | n | taken | AI stopped | emptied | ran out |
|---|---|---|---|---|---|
| 1-12, 0-9 | 138 | 1 | 127 | 1 | 9 |
| 1-12, 10-89 | 98 | 27 | 64 | 6 | 1 |
| 1-12, 90-100 | 124 | 111 | 3 | 8 | 2 |
| 101-112, 0-9 | 86 | 6 | 76 | 0 | 4 |
| 101-112, 10-89 | 65 | 24 | 37 | 2 | 2 |
| 101-112, 90-100 | 134 | 107 | 12 | 13 | 2 |

- *The AI stopped*: it presses on by `decide_turn` on the waves, which after the first battles
  play each remaining unit once (pressing on is not in them), and by the trade test. The
  estimate assumes the strike goes on as the rules allow; the AI ends it sooner. A decision that
  reads `strike3` to start a strike must read it to go on, or the estimate and the act part
  (done in P1c, below: the strike starts and goes on by it).
- *Emptied, not entered*: the battle killed the last defender but nobody moved in. The strike
  orders each battle with one unit split out of its stack (`campaign::strike_forecast`); the
  rules move the ordering group in, and when that unit falls in the battle the city stands empty,
  while the strike loop ends on "no defender in sight". An AI gap in `campaign.rs` (not in this
  ledger-only change): move a unit into an emptied city (done in P1c, below: a unit of the squad
  the rules send orders the battle, so the rules move it in).
- `assault3` (3 turns) adds the strikes that did not come: of its acted 90-100 answers that
  held (19 of 81 on seeds 1-12, 14 of 89 on 101-112), 10 and 3 saw no strike at the city within
  the horizon (`acted` is the operation's phase, not the strike), 5 and 8 a strike the AI
  stopped.

**Cost** (telemetry on only: with it off nothing is computed). Per call at the AI's 60 runs
(test `forecast_assault_timing`, each side one army a plot, a guarded city; this shared machine
under load): 5 v 2 0.5 ms waves / 5.1 ms assault, 10 v 5 2.2 / 11.5 ms, 20 v 10 31 / 62 ms, 20 v
10 from two plots 27 / 60 ms (plan building, the defender's squad pick per formation and
defenders left, dominates; the assault meets more of both). Forecast cache (`decisions.forecast`,
`strike3`/`assault3` and their `launchers` and `ring_waves`): 174,255 calls and 126,940 played on
seeds 1-12 against the base's 172,705 and 125,719, +129 calls and +102 played a game (+0.9%);
`attack3`'s verdicts are not cached (one plan and 60 runs per `attack2` call). Game CPU time and
peak memory with telemetry on, base vs new, back to back in one slot: seed 1 168.9 and 175.6 s
(+4%), seed 2 75.0 and 84.7 s (+13%), seed 102 179.9 and 188.4 s (+5%); peak memory unchanged
(651 and 650 MB, 481 and 477, 3633 and 3602: the base itself peaks at 3.6 GB on seed 102). A
plan with summons holds a copy of the game: the assault keeps at most
`FORECAST_MAX_ASSAULT_COPIES` = 2 at once, makes at most `FORECAST_MAX_ASSAULT_COPIES_MADE` = 24
and at most `FORECAST_MAX_ASSAULT_PLANS` = 256 plans a call (a battle past the bounds is not
played); unbounded, the small squads' many plans ran a game out of memory (5.2 GB on seed 101).

Since 2026-12-06 the strike reads `strike3` and enters the city it empties (P1c, below). Open: no
decision reads `attack3` yet; `engage_forecast_waves` and `engage_forecast_if` keep the auto
formation.

### P1c: the strike on `strike3` (2026-12-06)

docs/AI_ARCHITECTURE.md, Phase 1c, the first gate. The strike (`campaign::strike_forecast`, and
the ring test of `build_op` that sets the strike phase) starts and goes on by
`forecast::decide_assault`, the estimate the ledger records as `strike3`, at the same bars, and
each battle is ordered by a unit of the squad the rules send, so a battle that empties the city
enters it (docs/AI_LOG.md, "The strike on the pressing-on forecast"). Seeds 1-12 as in P1: *base*
the P1 games, *entering* the order by the squad alone, *on `strike3`* both. A decision that reads
an estimate chooses its acted slice by it, so the acted columns differ in more than the estimate:
in the base the waves chose the strikes, now `strike3` does (the answers it over-rates are the
ones acted on).

`strike3`, acted:

| bin | base | entering | on `strike3` |
|---|---|---|---|
| 0-9 | 138 / 1% | 92 / 5% | 27 / 4% |
| 10-19 | 21 / 33% | 16 / 25% | 7 / 43% |
| 20-29 | 14 / 0% | 6 / 0% | 3 / 33% |
| 30-39 | 8 / 12% | 8 / 38% | 2 / 0% |
| 40-49 | 12 / 25% | 11 / 27% | - |
| 50-59 | 9 / 22% | 6 / 33% | 2 / 50% |
| 60-69 | 5 / 60% | 11 / 45% | 12 / 33% |
| 70-79 | 11 / 45% | 6 / 33% | 12 / 33% |
| 80-89 | 18 / 33% | 8 / 50% | 18 / 44% |
| 90-100 | 124 / 90% | 136 / 82% | 130 / 82% |
| predicted / observed | 47% / 39% | 56% / 47% | 77% / 61% |
| Brier / skill | 0.111 / +0.53 | 0.150 / +0.40 | 0.198 / +0.17 |

Declined, the three took no city (167, 77 and 116 answers, predicted 9%, 11% and 3%). All answers
together: 527, 377 and 329; skill +0.48, +0.42 and +0.45; at 50%, precision 70%, 71% and 71%,
recall 91%, 89% and 96%. `strike2` (the waves, now beside the decision) acted: 0-9 289 / 26%,
230 / 35%, 149 / 50%; skill -0.05, -0.32, -0.79.

How the acted strikes ended (as above; *emptied*: no defender in sight after the battles, nobody
moved in):

| `strike3` acted | n | taken | AI stopped | emptied | ran out |
|---|---|---|---|---|---|
| entering, 0-9 | 92 | 5 | 84 | 0 | 3 |
| entering, 10-89 | 72 | 23 | 40 | 0 | 9 |
| entering, 90-100 | 136 | 112 | 13 | 0 | 11 |
| on `strike3`, 0-9 | 27 | 1 | 25 | 0 | 1 |
| on `strike3`, 10-89 | 56 | 21 | 33 | 0 | 2 |
| on `strike3`, 90-100 | 130 | 107 | 19 | 0 | 4 |

- The strikes acted under 10% fell from 138 to 27, all 27 started on the siege trade
  (`Est::trade_favours`: the guards worn down, not the city taken); the emptied cities from the
  base's to none.
- *The AI stopped* is what is left above the bin. Of the 49 acted answers at 60% or more that
  took no city, 44 were strikes the go-on gate stopped (16 after the first battle, 11 after the
  second, 17 later), 5 ran out. At the stop the forecast of the rest of the assault stood at a
  median 35% (quartiles 15% and 48%; 10 of the 44 at 50% or more without the better trade).
  `strike3` is the chance of the assault pressed on to the end; the strike presses on only while
  what is left still clears its bar, so from 60% to 89% it took the city 33% to 44% of the time.
  Either the forecast plays the strike as it stops (the gate inside each run) or the gate goes on
  lower once started: the next step, measured at its firings.
- A variant with the ring test as a screen (10 runs, 20 near a bar) read the same within noise
  (acted 76% / 65%, skill +0.14) and was not kept: it did not save time (docs/AI_LOG.md).

**Cost.** The assault forecast's time is in its battle plans, not its runs: a plan per attacking
squad, formation and defenders left, shared by the call's runs and at most
`FORECAST_MAX_ASSAULT_PLANS` (256) a call. On the ring (telemetry off) a call took 91-165 ms at
20-60 runs (seeds 1, 3, 4, 8) and 57-252 ms at 10-20 (seeds 1, 4, 8, 9, 11); a go-on call 4-149
ms; the waves 5-12 ms.
When the plan bound stops a run, the run ends where it stands (`preview.rs`): a large ring's
forecast can stop short of battles the strike would fight (not measured).

Open: the go-on gate against the forecast that started the strike (above); the assault's cost
(docs/AI_LOG.md, "The strike on the pressing-on forecast"); `engage_forecast_waves` and
`engage_forecast_if` keep the auto formation. (The field attacks on a city and the field armies'
group assault, `military::assault_forecast`, read the assault that presses on since 2026-12-23.)

### P1c, continued: the bounds, the go-on gate and the 60-89% bins (2026-12-06)

docs/AI_ARCHITECTURE.md, Phase 1c, after the strike moved onto `strike3` (above). Three
questions, each answered from the games before anything changed: what the forecast's bounds do to
the estimate, what the go-on gate stops and what came of it, and why the strikes started at 60-89%
took the city a third to a half of the time. Seeds 1-12 (300 turns, six civs, Standard), with
throwaway builds that play the same games; docs/AI_LOG.md, "Cut runs left out of the assault
forecast" and "The go-on gate and the strike's 60-89%, counted; the launcher rejoins its stack".

**The bounds (changed).** Where a call had a run cut short by `FORECAST_MAX_ASSAULT_PLANS` or
`FORECAST_MAX_ASSAULT_COPIES_MADE` (272 of 2,084 assault calls, 13%; almost all by the copy
bound), the estimate counted the cut run as the city not falling: 230 per mille low against the
same call re-run without bounds (absolute error 234). A cut run is now left out: 9 per mille high
(absolute 58); verdicts at a bar that differ from the unbounded 89 -> 28. The last paragraph of
"Cost" above no longer holds: a run the plan bound stops is not counted.

**The go-on gate (kept as it reads).** On the rule above: 342 strikes, 72 stopped by the gate, the
rest of the assault then forecast at a median 50 per mille (quartiles 0 and 333). Pressing on at
the stops was forecast to take 12.7 cities for 354 attackers lost; the striker took 17 of the
cities the next turn and 38 within 10 turns, its 50 strikes again within 10 turns taking 33 at 182
lost (5.5 a city). Each strike start that went was played again on copies of the game (other
battle rolls), 40 times pressing on while any unit could attack and 16 times gated as the strike
is (227 starts; cities taken per mille, attackers lost a start):

| forecast at the start (260 runs) | n | forecast | pressed on | gated | real | lost: pressed / gated / real |
|---|---|---|---|---|---|---|
| 0-599 | 42 | 73 | 98 | 61 | 24 | 4.46 / 0.72 / 0.52 |
| 600-899 | 36 | 761 | 586 | 422 | 444 | 6.79 / 2.47 / 2.33 |
| 900-989 | 38 | 956 | 803 | 733 | 711 | 4.28 / 2.94 / 2.68 |
| 990-1000 | 111 | 999 | 982 | 954 | 955 | 2.47 / 2.20 / 2.32 |

The gated plays reproduce the real strikes. At 600-899 the gate gives up 164 per mille of cities
for 4.3 attackers a start, 26 attackers a city where the restrikes paid 5.5.

**The 60-89% bins: the strike broke up its stack (changed).** Selection (the decision's 20-60
runs against 260 runs of the same start) is under 20 per mille. The forecast reads high against
the rules pressing on from the same state, 761 -> 586 at 600-899 and 956 -> 803 at 900-989; the
gate takes the rest (586 -> 422, 803 -> 733). The excess is not in a battle (the model's first
battle against the real one, 1,450 battles: won 795 / 790 per mille against soldiers, 636 / 643
against guards alone; attackers and defenders lost within 0.03), nor in healing (2 of 4,994
defenders rose in HP between steps) or rotation (the defending squad held the same survivors in
810 of 886 pairs): it is in the continuation. Across a battle the next step's estimate fell 65
per mille on average at 650-899 after the first battle and 37 after a later one (900-1000: -7,
-16).
- A commissioned army's deal (dealt once in a run, where the rules deal the freshest each
  battle) is not it: re-dealt in each run, the forecast moved at 19 of 181 starts and rose.
- Plans made from the run's own state (a run plans every battle from the game's state at the
  call) are a quarter of it: planned from the run's survivors, 764 -> 690 at 600-899 against 583
  pressed on, 956 -> 952 at 900-989 against 818, most of it in stacks of 11 units or more.
- The rest was the strike's own split: it orders each battle by a unit taken out of its stack,
  and the army sync at the battle's end makes that one-unit group an army with a squad of its
  own, so each battle took the best unit out of the squad the forecast fields and the later
  battles fought as fragments. The launcher now rejoins its stack after the battle. On the same
  seeds (199 starts; forecast / pressed on / gated / real): 600-899 783 / 647 / 536 / 474,
  900-989 958 / 893 / 816 / 818, 990-1000 1000 / 961 / 913 / 903; the gap to pressing on 175 ->
  136 and 153 -> 65, attackers lost pressing on against the forecast +35% -> +18%. 7 of the 10
  misses at 990-1000 are the hole below (2 of 5 before); without them 969 against 972.

Open: plans from the run's own state (the quarter above; the cost is in the plans, so not free);
the 24 of 649 rejoins refused (3.7%) by the stack's mark for separation (`ai_force_separate`, which
this AI never clears); a city emptied of every defender a battle meets but standing (4-5 units the
AI's defender count holds, unidentified): the launcher cannot move in, the forecast has nothing to
fight and the gate stops (4 strikes in the base games, 9 with the rejoin; the striker took the city
the next turn in 12 of the 13); the group assault's later battles split their launcher the same
way.

### P4: `holds2` in the middle (2026-12-06)

docs/AI_ARCHITECTURE.md, 4.4: "`holds2`'s answers between 10% and 90% barely order outcomes". The
games of P2 (fresh seeds 102, 103, 105, 106; the fits on seeds 1-6); for each answer, whether
another player attacked the city (a battle or duel at its plot, or its capture) within the 10
turns, and when, and whether the city's owners in reach were barbarians.

| `holds2_now` | n | predicted | lost | attacked: n, lost | not attacked: n, lost |
|---|---|---|---|---|---|
| 0-9 | 1073 | 0% | 7% | 261, 29% | 812, 0% |
| 10-19 | 30 | 14% | 17% | 18, 22% | 12, 8% |
| 20-29 | 39 | 23% | 36% | 23, 61% | 16, 0% |
| 30-39 | 26 | 33% | 35% | 15, 53% | 11, 9% |
| 40-49 | 23 | 44% | 39% | 15, 60% | 8, 0% |
| 50-59 | 16 | 54% | 56% | 12, 75% | 4, 0% |
| 60-69 | 12 | 62% | 33% | 7, 43% | 5, 20% |
| 70-79 | 13 | 72% | 38% | 8, 62% | 5, 0% |
| 80-89 | 29 | 85% | 38% | 15, 73% | 14, 0% |
| 90-100 | 92 | 98% | 51% | 55, 84% | 37, 3% |

The count: within 10-89, AUC (lost against held) 0.58 for `holds2_now` (188 answers) and 0.59 for
`holds2_reinforced` (112); observed 33-56% from 20% to 89% with no trend (`now`). The cause, in the events:

- **Whether an attack comes at all.** 40% of the answers in 10-89 (75 of 188) see no attack within
  10 turns, and 3 of those cities are lost. The pct says nothing about whether one comes: AUC
  (attacked against not) within 10-89 0.50 and 0.47. `holds2` answers the battle if the
  stacks it sees attack now; the outcome also asks whether they do.
- **Who attacks.** A civilization's attack within 0-1 turns took the city at every pct (23 of 25,
  75-100% in each bin from 0-9 to 90-100: the attacker chose the moment by its own forecast,
  pressing on, with what had arrived). A band's attack within 0-1 turns is ordered by the pct:
  lost 12% (0-9, 102 attacks), 19% (10-29), 53% (30-49), 58% (50-69), 58% (70-89), 68% (90-100).
- **When.** Attacks 2-10 turns after the answer took the city 33-47% of the time from the 0-9 bin
  (153 attacks): a force other than the one forecast.
- Among the attacked the pct orders the losses better: AUC within 10-89 0.64 (`now`), 0.65
  (`reinforced`).

What does not fix it:

- **Pressing on** (`holds3_*`, `forecast::holds_pressing`, the attacks as the rules allow them):
  within 10-89 AUC 0.56 and 0.60 over 579 and 477 answers, and it over-predicts (skill -0.73 and
  -0.26 against -0.04 and +0.11; `holds3_now` observed 13-26% from 10% to 89%). The battle half
  is not what the middle lacks.
- **The chance of an attack by eta**, fitted on seeds 1-6 by the owners (civilization or barbarian)
  and the turns until the soonest stack can strike (0-2): `holds2` x that chance keeps the AUC
  (0.744 against 0.741 overall, 0.59 against 0.58 within 10-89).
- What does help is to read the two attackers apart: a civilization's threat as the chance a
  civilization takes a city with its stacks that close (seeds 1-6: 24% / 8% / 6% for 0 / 1 / 2
  turns, the pct unused), a band's as the chance it attacks by eta (65% / 12% / 12%) x the pct:
  AUC 0.741 -> 0.791 (`now`) and 0.731 -> 0.801 (`reinforced`), skill -0.04 -> +0.12 and +0.11 ->
  +0.14, within 10-89 0.60 and 0.58. So the forecast orders the bands' battles, and for a
  civilization's stacks the question is whether it attacks, which is the attack estimate's half
  (section "P3").

Nothing changed in `forecast::holds` (read by `world_rituals::locked`; a change would be an AI
change to measure at its firings): the middle is not a fault of the battle forecast it gives. For
Layer 1's `lost`: the attack half (the baseline of "P3") for civilizations and barbarians apart,
composed with `holds`, the battle half, for the bands; for a civilization's stacks the chance it
attacks is nearly the chance of the loss (23 of its 25 attacks within 0-1 turns took the city).

## Incoming attacks (`threat.rs`)

The second half of the defensive question: will a stack attack this city, when, and with what. Two
estimators:
- **`threat::incoming`**, the forecast-based one described first: recorded in the ledger only; no
  decision uses it, and with telemetry off none of it runs.
- **`threat::Approach`**, the directional baseline of section "P3": as good at about 1% of the
  cost. The one decisions read, through Layer 1's `oracle::lost_with`, on which the military
  allocator's defence job acts every turn (section "Layer 1's `lost`"; docs/AI_ARCHITECTURE.md,
  section 6).

### The estimator (`crates/ffh-ai/src/threat.rs`)

- **Stacks** (`Threats::of(g, cache, flood, p)`): land units of teams at war with `p` (barbarians
  included) that `known_threat` lets it see (through fog, not through stealth), able to attack, no
  animals, no garrisons in their own cities; grouped by owner, units on the same or adjacent plots
  merged. Each stack floods as its slowest unit moves (`reach::Flood`, full moves, the rules'
  costs) for `THREAT_TURNS` = 6 turns; its candidates are our cities it reaches: the soonest plot
  next to each and the turns to stand there (0: it can attack on its next turn).
- **Forces**: each owner's stacks are one army. For the soonest `MAX_CANDIDATES` = 4 cities it
  reaches, the rules' forecast (`forecast_turn`, `ForecastTurn::Next`, `TARGET_RUNS` = 20) of the
  army gathered there by each arrival turn (at most `MAX_STEPS` = 3 steps; all the units that have
  arrived, from the approach of the biggest stack) against the garrison as it stands, until it takes
  the city with at least `TAKE_BAR` = 50%: `take_turns`. No forecast for barbarians. Since P3 each
  forecast is first a screen of `SCREEN_RUNS` = 10 battles, played in full only when the screen is
  within `TAKE_MARGIN` = 30 points of the bar.
- **The rule**, percent chance that an owner attacks a city within `h` turns: the city it can take
  soonest is its target (ties: the better chance, the nearer city). Target taken at turn `w < h`:
  `P_TARGET` (40) x (2/3)^w; another city it takes (the army walks on to the next): `P_NEXT` (25) x
  (2/3)^w; a city beyond the forecast ones of an owner with a target counts as one it takes, from
  the later of the turn it reaches it and the target's turn. Taken only at `w >= h`: `P_LATE` (1).
  Reached within `h` and not taken: `P_REACH` (1). A city a barbarian stack reaches within `h`:
  `P_BARBARIAN` by the turns of the barbarians' soonest stack, 57 / 8 / 4 / 2 for 0 / 1 / 2 / 3+
  turns (1 for any before P2: the bands did not attack cities then). A city's chance: at least one
  owner attacks (owners independent). The civilizations' levels were read off the attacks per
  category in seeds 1-16 (the table below), the barbarians' off seeds 1-6 (section "P2", which
  checks both on fresh seeds).
- **`threat::incoming(g, cache, flood, threats, city) -> Incoming`**: `p_attacked_within` for
  `HORIZONS` = [1, 3, 6, 10] turns; `turns_until` (the soonest an owner takes it, else the soonest
  stack next to it); `force` (each expected stack with its approach and turns: the owners that take
  it, their stacks there by then; else every stack in reach); `p_lost_as_is` (the worst single
  owner's army against the garrison, `CITY_RUNS` = 40, after a screen that says neither always nor
  never) and `p_lost_reinforced` (the same with our units that reach the city by `turns_until`: the
  nearest `REINFORCE_K` = 8 within the best-case distance, each flooded to the city; not searched
  when `p_lost_as_is` is 0); counts of owners, stacks, takers; the rule's category.
- No memory: only what is in sight this turn. The AI sees enemy units through fog (switch
  `FOG_SIGHT` until it was kept and removed; docs/AI.md, "Fog of war"), so the cost of no memory is in stealth and units not yet built (below).

The shadow predictions of this section are recorded only with `FFH_AI_SHADOW_THREAT=1`
(set it in the environment of `calibration.py`; the games inherit it): as built the estimator cost
about 2.8 times the game's own time, after P3's screens 0.5-0.8 times (section "P3").

The recording (`predict::incoming`) also writes, with events on, one `decision` event `threat`
per player-turn whose `alts` holds every city's estimate (and the land military of civilizations
not at war with us within 4 plots), every stack and every force: the misses below come from it.

### Calibration (seeds 1-16, 6 civs, standard map, 300 turns)

The ledger (by answer: one sample per city and distinct tenth of pct):

| Kind | N | predicted | observed | Brier | skill | best F1 |
|---|---|---|---|---|---|---|
| `incoming3` | 21616 | 2.7% | 2.8% | 0.020 | +0.26 | 0.48 at >=20%: 38% / 66% |
| `incoming6` | 13503 | 4.1% | 5.4% | 0.038 | +0.27 | 0.52 at >=20%: 46% / 59% |
| `incoming10` | 9304 | 5.2% | 8.9% | 0.062 | +0.24 | 0.53 at >=20%: 52% / 54% |
| `lost2_as_is` | 9199 | 4.4% | 8.7% | 0.060 | +0.25 | 0.53 at >=10%: 41% / 78% |
| `lost2_reinforced` | 8607 | 2.9% | 7.8% | 0.055 | +0.24 | 0.58 at >=10%: 52% / 66% |
| `peril` (same games) | 4279 | 20.2% | 9.0% | 0.172 | -1.10 | 0.41 (yes/no): 30% / 66% |
| `holds2_reinforced` | 4221 | 16.8% | 11.4% | 0.127 | -0.26 | 0.48 at >=70%: 43% / 55% |

(The pcts are low, so precision / recall at 50% say nothing: under 1% of the answers reach it.)
Reliability (n / observed): `incoming6` 0-9 11570/1%, 10-19 994/16%, 20-29 463/36%, 30-39 52/37%,
40-49 394/57%, 50-59 19/68%; `lost2_reinforced` 0-9 7759/3%, 10-19 271/36%, 20-29 212/52%, 40-49
265/68%. Ordered and useful, but under-confident by a factor of about 1.5 in the ledger's sampling
(each answer at its first appearance); the per-turn rates by category the levels came from are
those of every turn. `peril` and `holds2` are recorded only for cities with a threat in sight, so
the sets differ: compare F1 and the reliability, not N.

The first version (a per-stack target, every stack independent, levels guessed) had skill -1.5 to
-2.2: barbarian stacks attack a city 0.5% of the time whatever they could take, and a civilization
attacks with its stacks gathered, so a stack that could take nothing alone was the attack 8.7% of
the time. Per category, per (owner, city) and turn of trace (seeds 1-16, attacked by that owner
within 6 turns): target taken at turn 0: 43%, 1: 29%, 2: 15%, 3: 9%, 4: 6%, 5: 4%, 6+: 1%; another
city it takes, at turn 0: 27%, 1: 14%, 2: 10%, 3: 7%, 4: 3%, 5+: 1-2%; reached, not taken: 1.0%;
barbarian: 0.4%; no stack in reach: 0.2%.

### The misses

Onsets of an attack (the first on a city in 10 turns), seeds 1-16: 212 by civilizations, 23 by
barbarians (all 23 with a barbarian stack in reach, rated 1%). Where the 212 civilization onsets
stood in the defender's trace before them:

| | 0 turns before | 2 before | 5 before | 9 before |
|---|---|---|---|---|
| the attacker's army in reach and rated as taking the city (its target or a next city) | 206 (97%) | 183 (86%) | 142 (67%) | 96 (45%) |
| ... of which its target | 184 | 109 | 52 | 24 |
| ... of which another city was its target | 22 | 74 | 90 | 72 |
| in reach, could not take it as it stood | 2 | 6 | 13 | 12 |
| units seen, none within 6 turns of this city | 0 | 0 | 2 | 5 |
| no unit of the attacker seen (not yet built, stealth, in ships) | 2 | 12 | 29 | 56 |
| a stack at sea | 0 | 1 | 0 | 0 |
| not at war yet | 2 | 7 | 20 | 35 |
| ... with its land military within 4 plots of the city | 2 | 6 | 13 | 21 |
| the city not ours then | 0 | 3 | 6 | 8 |

- **Assigned to another city** is the largest seen miss: 90 of the onsets 5 turns ahead were rated
  as a next city of an army whose target was elsewhere (low pct: `P_NEXT` decayed by the turn). The
  armies are large and walk from one city to the next; which one comes first within a few turns is
  the part the rule gets wrong, not that the army is coming.
- **Unseen**: 14% of the onsets 5 turns ahead, 26% 9 turns ahead, had no unit of the attacker in
  sight at all, and 1-2% had units beyond 6 turns of every city. Memory would not catch these (the
  AI already sees through fog): they are armies built or arriving later, or hidden by stealth.
  Extending the flood beyond 6 turns would catch at most the 1-2%.
- **Declarations**: 24 of the 212 onsets (11%) came within 3 turns of the declaration of the war (0:
  2, 1: 5, 2: 9, 3: 8); 9% (5 turns ahead) to 17% (9 turns ahead) of the onsets were by a
  civilization not at war with the city's owner when the estimate was made, two thirds of them with
  their military already within 4 plots. Catching these needs reading neutral stacks at the border;
  out of scope here.
- **Sea landings**: under 1%.
- **False alarms**: of the (owner, target) pairs rated at turn 0, 57% are not followed by an attack
  within 6 turns. Not broken down further.

### Cost

Per game (300 turns, 6 civs, standard map): 1,825 calls (once per player-turn), 40,000 floods (most
of them the reinforcement search, up to 8 per threatened city) and 9,500 forecasts. With telemetry
on, seeds 1-4: 32.8 s a game against 13.9 s for the same games without the estimate, and 6.7 s
with telemetry off: about 10 ms per player-turn, **about 2.8 times the game's own time, far above
the 10% a per-turn decision could afford**. Before a decision reads it: the forecasts of the target
choice at fewer runs or only when an owner's army changes, one reverse flood from each city for the
reinforcements instead of one flood per unit, and the per-player stacks shared within a game turn.

After P3's screens (below): seed 101, 141 ms a player-turn (83% of the game's own time; 389 ms,
229%, before); seed 102, 15.2 ms (50%; 28.4 ms, 94%, before).

### P2: the levels on fresh seeds (2026-12-06)

docs/AI_ARCHITECTURE.md, 4.4. Games: the levels' own seeds 1-6 played again at this revision, and
fresh seeds 102, 103, 105 and 106 (seed 101 was killed for memory on the shared host at turn 241,
104 was stopped unfinished), 300 turns, 6 civs, Standard, `FFH_AI_SHADOW_THREAT=1`, the estimator
as built (690ba75). Read two ways: the ledger as `calibration.py` reports it (by answer; the
incoming kinds record no acted or declined, so the slices are the ctx: `barbarian`, a barbarian
stack among the owners in reach, and `ctx.kind`, the rule's category), and the `threat` trace,
every city every player-turn (40,325 city player-turns on the fresh seeds, 59,957 on seeds 1-6),
the attacks split by who made them.

The ledger on the fresh seeds (N / predicted / observed / skill; seeds 1-16 before: skill +0.26,
+0.27, +0.24 and +0.25, +0.24):

| Kind | all | no barbarian stack | a barbarian stack |
|---|---|---|---|
| `incoming3` | 7466 / 1.2% / 15.4% / -0.12 | 2166 / 1.3% / 3.0% / +0.14 | 5300 / 1.1% / 20.5% / -0.20 |
| `incoming6` | 4971 / 2.1% / 23.9% / -0.23 | 1432 / 2.3% / 5.6% / +0.16 | 3539 / 2.0% / 31.3% / -0.38 |
| `incoming10` | 3585 / 2.6% / 33.5% / -0.41 | 920 / 3.1% / 10.0% / +0.10 | 2665 / 2.4% / 41.6% / -0.62 |
| `lost2_as_is` | 2699 / 1.7% / 7.0% / +0.14 | 887 / 2.2% / 8.5% / +0.13 | 1812 / 1.5% / 6.3% / +0.15 |
| `lost2_reinforced` | 2596 / 0.7% / 6.0% / +0.10 | 840 / 0.8% / 6.9% / +0.08 | 1756 / 0.7% / 5.6% / +0.12 |

Reliability of `incoming6` (n / observed): 0-9 4729/23%, 10-19 143/31%, 20-29 49/53%, 30-39 8/50%,
40-49 30/83%, 50-59 8/88%; without a barbarian stack 0-9 3%, 10-19 18%, 20-29 39%, 40-49 77%.
Ordered, under-confident by about 2 above the near-zero bin, and that bin holds 30% attacks in the
barbarian slice (3,407 answers).

Per category (the trace: each civilization's (owner, city) pair and player-turn, the rate that
owner attacks the city within `h`; fresh seeds, seeds 1-6 in brackets; the rule's level last):

| Category | n (fresh) | h 3 | h 6 | h 10 | rule h 3 / 6 / 10 |
|---|---|---|---|---|---|
| target, w 0 | 53 | 60% (41%) | 62% (54%) | 62% (59%) | 40 |
| target, w 1 | 64 | 31% (17%) | 33% (24%) | 33% (27%) | 26 |
| target, w 2 | 95 | 20% (18%) | 25% (22%) | 30% (25%) | 17 |
| target, w 3 | 123 | 14% (7%) | 22% (12%) | 26% (15%) | 1 / 11 / 11 |
| target, w 4 | 110 | 6% (6%) | 16% (15%) | 20% (19%) | 1 / 7 / 7 |
| target, w 5 | 112 | 3% (2%) | 5% (5%) | 5% (9%) | 1 / 4 / 4 |
| target, w 6+ | 220 | 4% (2%) | 8% (3%) | 9% (4%) | 1 / 1 / 2 |
| next, w 1 | 18 | 11% (10%) | 11% (15%) | 17% (22%) | 16 |
| next, w 2 | 55 | 4% (5%) | 6% (11%) | 9% (14%) | 10 |
| next, w 3 | 143 | 3.5% (3.0%) | 11% (6%) | 13% (11%) | 1 / 6 / 6 |
| next, w 6+ | 489 | 2.5% (1.3%) | 3.7% (2.8%) | 6.3% (4.0%) | 1 |
| reach, within `h` | 3333-8164 | 4.3% (2.3%) | 3.2% (1.4%) | 3.3% (1.5%) | 1 |
| barbarian, within `h` | 8091-17734 | 17% (19%) | 11% (11%) | 12% (11%) | 1 |
| barbarian, eta 0 | 2619 | 43% (55%) | 46% (57%) | 49% (59%) | 1 |
| barbarian, eta 1 | 2499 | 7% (5%) | 10% (8%) | 14% (11%) | 1 |
| barbarian, eta 2 | 2973 | 2% (2%) | 4% (4%) | 8% (6%) | 1 |
| barbarian, eta 3 | 2398 | 1.0% (0.5%) | 2.4% (2.3%) | 4.8% (4.5%) | 0 / 1 / 1 |

- **Barbarians: the levels do not hold, on any seed.** A barbarian stack in reach was rated 1%;
  bands now attack a city they stand next to when the trade favours them (docs/BARBARIANS.md,
  2026-12-01, after the levels were read): 43-59% within `h` for a stack that can attack on its
  next turn, 11-19% for any in reach. Barbarian stacks are in reach of most threatened cities, so
  this slice is the whole of the ledger's negative skill (the slice without one keeps +0.10 to
  +0.16). Fixed in the ledger (cfc8270): `P_BARBARIAN` is 57 / 8 / 4 / 2 by the turns of the
  barbarians' soonest stack (0 / 1 / 2 / 3+, within `h`), read off seeds 1-6 at `h` = 6. On the
  fresh seeds' trace the chance of an attack by anyone within 3 / 6 / 10 turns goes from skill
  +0.00 / -0.01 / -0.03 to +0.26 / +0.24 / +0.22 (AUC 0.86 / 0.77 / 0.74 to 0.92 / 0.89 / 0.86).
  The levels are a little high on the fresh seeds (eta 0: 46% against 57% at `h` 6): that bin
  (2,581 player-turns at 57%) observed 43-50%.
- **Civilizations: the near cells hold on the levels' seeds, not on fresh ones.** On seeds 1-6 at
  this revision target w 0-2 and next w 1-2 sit near the rule (w 0: 41-59% against 40). On the
  fresh seeds, which had more war (an attack by a civilization within 3 turns on 0.74% of city
  player-turns, 0.43% on seeds 1-6), the target cells run 1.2-1.5 times the rule (w 0: 60-62%),
  and the cells the rule puts at 1% carry real rates on both sets: target w 3-6+ 3-26%, next w 3+
  2.5-13%, reach 3.2-4.3% (x3-4). Refit per horizon on seeds 1-6 (target and next by w, reach,
  barbarians by eta) the categories gain 0.02-0.03 of skill on the fresh seeds' civilization
  attacks at the same AUC (+0.157 / +0.138 / +0.111 against +0.131 / +0.116 / +0.080 at 3 / 6 / 10
  turns); the baseline of P3, with no forecast, scores as well. Not refit: P3.
- `lost2_*` keeps its skill (+0.10 to +0.14) but is under-confident several times over above the
  near-zero bin (`lost2_reinforced` 10-19: 27 answers, 59% lost; 20-49: 34, 91%). With the
  barbarians' levels fixed it moves the wrong way on the trace (`lost2_as_is` skill +0.065 ->
  +0.032 over 20,964 city player-turns with a force): a band's expected force is forecast as every
  unit once in waves, and in the 50-59% bin it takes 26% of its cities (359 player-turns); bands
  fight one battle a turn on the trade and do not press on (docs/BARBARIANS.md).

### P3: the cost, and the directional baseline (2026-12-06)

docs/AI_ARCHITECTURE.md, 4.4.

**The instrument.** `FFH_THREAT_COST=1 ffh bench ...` (telemetry off) times, before each
civilization's turn, `threat::Threats::of` (the stacks and the target choice), `threat::incoming`
for every city of the player with a fresh turn `Cache` (the force and the reinforcements), and
`threat::Approach` (the baseline), and reports each against the game's own time
(`crates/ffh-cli/src/threat_cost.rs`, `run::Timed::before_turn`). For the paired measurement below
a throwaway copy of the old estimator was timed beside the new one on the same states, in the same
process, with the answers compared; the shared host was loaded (load 4-8 on its 4 slots), and the
pairing keeps the ratios under load.

**The baseline** (`threat::Approach`, kinds `approach3/6/10`): per hostile owner, its soonest stack
that can stand next to the city within `APPROACH_TURNS` = 3 turns (the flood of `Threats::of`'s
stacks), `eta` and `heading` (the city is that stack's soonest city of ours); a civilization's
chance is `APPROACH_LEVELS[h][heading][eta]`, read off seeds 1-6 per horizon (`h` 6: heading 14 /
7 / 2 / 2, away 14 / 2 / 2 / 0 for `eta` 0-3), a barbarian's `P_BARBARIAN` by `eta`; owners
independent. No forecast, no army, no target. (The games above recorded it with provisional
levels; it is scored here on the trace with the fitted ones.)

**Skill** on the fresh seeds' trace (40,325 city player-turns; the refit and the baseline fitted on
seeds 1-6; on the second question every column has the barbarians by `eta`):

| Question, `h` | threat.rs as built | threat.rs refit | baseline |
|---|---|---|---|
| attacked by a civilization, 3 | +0.131, AUC 0.961 | +0.157, 0.968 | +0.127, 0.968 |
| ... 6 | +0.116, 0.900 | +0.138, 0.901 | +0.149, 0.902 |
| ... 10 | +0.080, 0.816 | +0.111, 0.817 | +0.133, 0.809 |
| attacked by anyone, 3 | +0.259, 0.924 | +0.272, 0.935 | +0.259, 0.933 |
| ... 6 | +0.241, 0.890 | +0.245, 0.899 | +0.249, 0.902 |
| ... 10 | +0.215, 0.860 | +0.224, 0.865 | +0.230, 0.867 |

The forecasts buy nothing measurable on the attack question: the baseline matches threat.rs at 3
turns and passes it at 6 and 10 (on seeds 1-6, in sample, threat.rs refit leads by 0.01-0.03).
threat.rs reaches higher (within 6 turns: 46 civilization player-turns at 40-59%, 74-88% attacked;
the baseline has 7 above 40%), the baseline orders more cities lower down (1,176 at 10-39%, 23-50%
attacked, against threat.rs's 326).

**Cost** (telemetry off, per player-turn, share of the game's own time; paired, same states):

| | seed 101 (2,471 player-turns, a long war) | seed 102 (2,559) |
|---|---|---|
| game's own time | 169.7 ms | 30.1 ms |
| threat.rs as built: stacks and target choice | 146.6 ms (86%) | 4.6 ms (15%) |
| ... the force and the reinforcements | 242.2 ms (143%) | 23.8 ms (79%) |
| threat.rs screened: stacks and target choice | 92.6 ms (55%) | 4.0 ms (13%) |
| ... the force and the reinforcements | 48.2 ms (28%) | 11.2 ms (37%) |
| the baseline | 0.70 ms (0.4%) | 0.24 ms (0.8%) |

The optimizations applied (85c7c09): every forecast is first a screen of 10 battles (the
forecast's seed does not depend on the runs, so a screen is the first battles of the full one),
played in full only when the target choice's screen is within 30 points of the 50% bar or a
force's screen says neither always nor never; the reinforcements (up to 8 floods and a forecast a
city) are not searched when the force takes nothing as the garrison stands. Seed 101: floods for
the reinforcements 48,167 -> 1,880, forecasts of the force 14,253 -> 8,495 (screens included).
Answers: seed 101 identical in every tenth of the attack chances and of `lost2` over 9,610 city
player-turns; seed 102 3 of 10,795 attack answers differ (one tenth per horizon), `lost2` tenths 3
and 1. Not applied: one reverse flood a city (the reinforcement floods left are 0.8 a player-turn)
and the stacks shared within a game turn (6.4 floods a player-turn at about 77 microseconds each):
neither is where the time is. What is left is the forecasts of large armies (seed 101: 160 ms a
target-choice forecast, the battle plans, as for the assault forecast in "P1c"), 0.5-0.8 times the
game's own time: still far above a per-turn decision's 10%.

**Recommendation.** For the chance of an attack, the baseline: as good on fresh seeds at about 1%
of the game's time against 50-83%. The forecasts belong to the other half, the chance the city
falls when attacked, where `forecast::holds` already forecasts the stacks within 2 turns of a
threatened city ("P4" for how far that half orders the losses). Done so: Layer 1 reads the baseline, and
`threat::incoming` stays in the ledger as the benchmark.

## Layer 1's `lost` (`oracle::city_threat`, 2026-12-06)

docs/AI_ARCHITECTURE.md, 4.3 and Phase 1c: the chance a city of ours is lost within 10 turns, both
questions of 4.2 together.

**The estimator.** The attack: per hostile owner with a stack that can stand next to the city
within 3 turns (`threat::Approach`, section "P3"), its soonest stack's `eta` (0-3) and whether a
stack at that eta heads for the city (the city is its soonest of ours; `eta` 0 always heads). The
battle: the rules' forecast of the stacks within reach (`forecast::holds`: each enemy stack within
`HOLD_RADIUS` that can strike within `HOLD_STRIKE_TURNS`, and each owner's stacks together), its
worst fall read apart for the civilizations' stacks and for the bands' (`Hold::civ_now`,
`Hold::band_now` and their reinforced twins), forecast only when a stack can strike within 2 turns
(the bands' stacks alone, `forecast::holds_bands`, when no civilization's can). Each
civilization's chance of taking the city is a level by heading and `eta` read along the
civilizations' fall (`oracle::CIV_LOST`: at fall 0, at fall 1000), the bands' a level by `eta`
along theirs (`BAND_LOST`); owners independent, `lost = 1 - (1 - civ) x (1 - band)`.
`lost_reinforced` is the same at the reinforced falls. A city with no hostile stack in reach is
not answered.

**The ledger and the trace** (`predict::oracle`, from `View::analyze`, once per player-turn,
telemetry only): `oracle_lost` and `oracle_lost_reinforced` (`CityLost`, 10 turns, by answer;
ctx: the parts below), and a decision `oracle` / `cities` whose `alts` hold, for every city with
a stack in reach or a threat within 3 plots, the parts of the estimate beside the inputs and
answers of today's gates (`peril`, `garrison_endangered` within 2 and 3 plots, `garrison_holds`,
the threat, the garrison, the turns to train a defender; the row layout is in `predict::oracle`'s
comment). With the trace a gate can be compared with today's on the same city player-turns.

**The fit** (seeds 1-9, the trace, 34,246 city player-turns with a hostile stack in reach):
per cell, least squares of "this owner took the city within 10 turns" (the bands: any band) on
its class's fall (0 when its stack is 3 turns away). n, the rate, and the level fitted:

| | eta 0 | eta 1 | eta 2 | eta 3 |
|---|---|---|---|---|
| a civilization, heading | 1,618, 15.0%, (124, 394) | 2,064, 8.0%, (64, 313) | 1,438, 3.5%, (25, 222) | 1,808, 2.4%, 24 |
| a civilization, elsewhere | – | 561, 4.5%, (42, 110) | 1,481, 2.5%, (22, 107) | 3,403, 1.4%, 14 |
| the bands | 4,895, 8.7%, (63, 606) | 5,625, 1.3%, (11, 155) | 6,802, 0.7%, (6, 157) | 11,041, 0.4%, 4 |

**On fresh seeds** (701-712, 300 turns, six civs, Standard; the base games' trace, 45,925 city
player-turns with a hostile stack in reach, 3.8% lost within 10 turns):

| `lost` | n | predicted | lost |
|---|---|---|---|
| 0-9 | 42,703 | 2.2% | 2.2% |
| 10-19 | 2,238 | 13.8% | 14.0% |
| 20-29 | 415 | 24.7% | 40.5% |
| 30-39 | 257 | 35.2% | 47.9% |
| 40-49 | 73 | 44.2% | 50.7% |
| 50-59 | 74 | 56.0% | 55.4% |
| 60-69 | 141 | 61.4% | 63.8% |
| 70-79 | 20 | 74.4% | 70.0% |
| 80-89 | 4 | 83.9% | 100% |

Skill +0.137, AUC 0.781 (in sample, seeds 1-9: +0.110, 0.763); it reads low from 20% to 49%.
Apart: civilizations in reach (11,699) +0.137, 0.777; the bands alone (34,226) +0.098, 0.685. The
forecast adds to the attack baseline for both: with every fall set to 0 (each level its cell's
rate, refitted) the civilizations' skill is +0.105 and AUC 0.758, the bands' -0.003 and 0.650 (in
all +0.074, 0.753). Section "P4" found a civilization's pct unused; per owner, along a level by
`eta`, it orders their losses too.

In the ledger, by answer: the base games recorded provisional levels; the games that acted on
the peril gate (below) recorded the fitted ones: `oracle_lost` 6,660 answers, predicted 6.1%,
observed 9.3%, skill +0.22, low in the middle (10-49%: 1,075 answers, 13-44% predicted, 21-55%
observed); `oracle_lost_reinforced` +0.22. In the base games `holds2_now` scored -0.04 and
`holds2_reinforced` +0.12 on the cities with a threat in sight.

**Cost** (telemetry off, seeds 1-12, computed for every city of every civilization each turn
and not acted on, so the games are the same, with identical checksums): game CPU 1.71 times the
base (median of the per-seed ratios, 1.12-3.65; 365 -> 781 s in all). The forecasts of the
battle are the cost. `city_threat` itself runs only with telemetry on; what decisions read
of it is bounded (`oracle::lost_reaches` and `lost_with`, 10 runs, in the military allocator:
docs/PERF.md, "the military allocator's plan").

**As a gate.** `View::peril` on `lost` (in peril at 7.6%, or besieged) was measured and not kept
(docs/AI_LOG.md, "The peril gate on Layer 1's `lost`"): at today's rate of alarms on the fresh
seeds, right 17.9% of the time against 17.2%, covering 55.7% of the losing turns against 53.6%;
at its firings the cities it added were lost as often with the defenders it sent.

### The bound and the defence read (2026-12-06)

docs/AI_LOG.md, "The defence step on Layer 1's `lost`".

**The instrument.** `FFH_THREAT_COST=oracle ffh bench ...` (telemetry off) times
`oracle::city_threat` for every city of the player before each civilization's turn, with one
`ForecastCopies` for the pass. It reports:
- the cities answered and those with the battle forecast;
- the forecasts played;
- the copies of the game made and found again;
- the median and slowest game turn of the pass;
- the split between the approach baseline and the cities' forecasts.

`FFH_THREAT_COST=defence` times `oracle::defence` the same way and counts its alarms. Both are
reported against the game's own time, in the same games (identical checksums).
`FFH_THREAT_COST=alloc` times the military allocator's plan (`military_alloc::plan`, made again
on a view of its own after the operations, carried out by nobody) and counts its jobs, the units
it sends, and its forecasts (docs/PERF.md, "the military allocator's plan").

**Cost**, as ratios to the game's own time (seeds 1-12, median of the per-seed ratios):

| | median | range | all games | slowest turn of the pass (median game / worst) |
|---|---|---|---|---|
| `city_threat`, each forecast with its own copies (as above) | 0.694 | | 472 s / 502 s | |
| `city_threat`, copies shared (`ForecastCopies`) | 0.303 | 0.21-0.36 | 0.290 | 346 ms / 1.27 s |
| `defence`, 40 runs, bar 100 | 0.128 | 0.066-0.236 | | |
| `defence` as built (10 runs, bar 64) | 0.083 | 0.038-0.206 | 0.119 | 207 ms / 0.98 s |

The shared copies give the same answers. On seeds 1, 4, 6 and 9 they cut the copies made from
18,235 to 5,111.

**The estimator's skill on seeds 701-712**, replayed on base `f3bb2c9`: 53,301 city player-turns
with a stack in reach, 4.47% of them lost within 10 turns. The table above used the earlier
base's 45,925 rows.

| `lost` | skill | AUC |
|---|---|---|
| as built | +0.140 | 0.793 |
| refitted on seeds 1-9, 40 runs | +0.139 | 0.794 |
| refitted on seeds 1-9, 10 runs | +0.138 | 0.793 |

So 10 runs keep the estimator's skill.

**The defence read** (`oracle::defence`; measured as the defence step and not kept, so only
`FFH_THREAT_COST=defence` runs it; its bar and runs are the military allocator's). It fires when
the city has no defender. It also fires
when `lost` is at or above `DEFENCE_LOST` = 64 and the soonest strike's eta is before the turns
to train the city's defender.

How it saves work:
- It skips the forecast when `lost` at a fall of 0 already reaches the bar, or `lost` at a fall
  of 1000 stays under it.
- Otherwise it forecasts the garrison as it stands on `DEFENCE_RUNS` = 10 runs, stopping at the
  first forecast that reaches the bar.

Its answers differ from 40 runs on 66 of 34,479 rows (seeds 1-9) and 103 of 53,301 (701-712).

The bar is set at the rate of today's emergency switch. A band at eta 0 with a fall of 0 reads
exactly 63, so a bar of 63 or less fires on 23% of the rows.

On 701-712, 40 runs:

| alarm | fires | right | losses preceded |
|---|---|---|---|
| `defence` | 6,402 (12.0%) | 18.9% | 259 of 308 |
| `garrison_endangered` within 2 plots | 6,062 (11.4%) | 20.5% | 256 of 308 |
| within 3 plots | 8,971 (16.8%) | 16.3% | 261 of 308 |

The 10-run read as built fires on 6,312 (11.8%), with 18.8% right and 259 losses preceded.

### The fortification read (`oracle::lost_with_building`, 2026-12-07)

docs/AI_LOG.md, "The fortification demand on `lost_with_building`".

**The read.** `oracle::on_arrival` reads Layer 1's `lost` at the arrival of the hostile stacks in
sight:
- the stacks within `FORTIFY_RADIUS` (6) plots that can stand next to the city within
  `FORTIFY_TURNS` (6) turns, each owner's together;
- the rules' forecast of each against the garrison as it stands (`forecast::holds_ask`,
  `now_only`, `FORTIFY_RUNS` 20 runs);
- read at `eta` 0 with heading (`CIV_LOST[1][0]`, `BAND_LOST[0]`): the chance the city is lost
  if they come.

`lost_with_building` reads it twice on copies of the game, both with the guards as the rules
make them by the soonest stack's eta (the muster's guards counted): without the building, and
with it (the guards of the type it gives, at their HP, grown by its city defence).

**Setup.** Seeds 1-12, 300 turns (the games end at a victory between turns 221 and 239), six
civs, Standard, on base `1c9c37e0`'s games (the read logged, not acted on: identical checksums).
Each civilization's city is logged at its first call of each turn: 29,449 city-turns with a stack
in sight. 14,517 of them (the F rows) also had a guard upgrade it could build. The outcome is
the city falling within 20 turns.

**By eta** (every city-turn with a stack in sight; `lost` as it stands):

| `lost` read | eta 0 | eta 1-2 | eta 3-4 | eta 5+ |
|---|---|---|---|---|
| under 100 (6.3%) | 2,930: 7.6% | 7,428: 2.2% | 5,533: 2.0% | 2,764: 1.4% |
| 100-199 (13-15%) | 1,963: 14.1% | 3,636: 5.5% | 1,532: 2.9% | 486: 2.5% |
| 200-399 (32-34%) | 514: 33.1% | 706: 15.7% | 296: 10.8% | 68: 11.8% |
| 400+ (56%) | 458: 44.1% | 737: 13.7% | 333: 13.2% | 65: 0% |

At eta 0 the read is calibrated, but for 400+. Further out it is a conditional: the stacks often
do not come, and the falls run at a quarter to a third of the read. The order holds within each
eta. The demand compares two reads at the same eta, so it reads the conditional (the city
when they come), not a chance of falling.

**The F rows, by the read the outcome went with.** City-turns; episodes are a city's consecutive
turns, counted by their first row:

| read | upgrade not built before the first attack: rows, fell; episodes, fell | built before it (within 20 turns): `lost_with`, rows, fell; episodes, fell |
|---|---|---|
| 0-99 | 6,998, 4.8%; 659, 8.2% | 1,495, 1.3%; 224, 0.9% |
| 100-149 | 2,061, 8.5%; 463, 11.2% | 511, 1.8%; 122, 3.3% |
| 150-199 | 1,167, 8.8%; 233, 15.0% | 214, 4.2%; 59, 3.4% |
| 200-299 | 275, 17.8%; 151, 22.5% | 46, 8.7%; 30, 6.7% |
| 300-399 | 621, 29.8%; 203, 31.0% | 79, 11.4%; 32, 9.4% |
| 400+ | 962, 26.4%; 151, 33.1% | 88, 15.9%; 23, 13.0% |

Where the upgrade stood before the first attack, the outcome ran a quarter to a half of the
`lost_with` read at the row. The read once it stood (`lost` as it stands at its first turn) was
7.8%, 5.3%, 9.2%, 8.4%, 13.1% and 26.6% by the same buckets. Both are confounded: a city that had
the time to build it before the attack is one the stacks reached late.

The strict read (`oracle::city_threat`, the approach with its 3-plot, 2-turn forecast) on the same
rows reads under 10% on 13,057 of them (1.9% mean) where 8.5% of the episodes fell. It is
calibrated at the top (400+: 57.7% read, 69.2% of 65 episodes fell), but it does not see the far
stacks the building has time for.

**Where the demand fires** (the upgrade finishes before the eta and lowers the read by 50 per
mille or more): 86 rows, 39 episodes, a mean read of 35% without it and 19% with it. In 12 of
those episodes the base games built the upgrade before the first attack anyway; none fell.
Of the 27 others, 1 fell within 20 turns. The demand fires on far stacks; most of them do not
come.

**Noise.** 20 runs. `lost_with` reads above `lost` (the building worse) on 66 of 14,517 rows.
That count was made with the two reads unpaired: the building's type change remade the guards on
the copy, so its battles had other seeds. Since the review (2026-12-08) the guards are retyped
in place and both reads play the same battles. Not remeasured.
