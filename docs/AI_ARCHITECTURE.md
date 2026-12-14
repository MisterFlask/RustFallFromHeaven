# AI architecture: estimates on the rules' code, one valuation, allocators

Status: design revised 2026-12-05; the owner asked for it to be implemented the same day. Build
status per phase is in "Build status" below and is the part of this file kept current. The rest
revises the draft of 2026-12-04 ("Blackboard, Shadow Prices, and Global Allocators") after its
figures were re-run on master `6dd01b94` and its claims checked against the code, docs/AI_LOG.md
and docs/CALIBRATION.md (Appendix A lists each claim and what was found). It audits how
`crates/ffh-ai` works today, defines a target shape, and lays out a migration in which each
behaviour change is made one at a time and measured.

Status words follow docs/EMPIRE.md and docs/RESOURCE_TECHS.md: **decided** (the owner said so
plainly), **leaning** (a tentative preference to confirm before building), **proposed** (suggested
here, awaiting the owner's word), **open** (unanswered). The owner's request to implement the
design (2026-12-05) is taken as the word on the proposals; the open questions of section 12 are
built on their leanings where they have one and reported where they do not.

## Build status

| Phase | Half | State |
|---|---|---|
| 0 | the base and the instruments | in progress: the scorecard is done (2026-12-05: `vital_signs.py` sections 5, 6 and 10, `calibration.py`; on seeds 1-6 it reproduces every figure of section 1.2); the ledger and autopsy base (seeds 1-12, telemetry on) is played; the timing base is played (2026-12-06; docs/PERF.md, "Done (December 2026)"; open question 3): `ffh stats`, seeds 1-24, Standard, 6 civs, 300 turns, Quick, telemetry off, one CPU slot a game on the shared 4-core host (load 4-11). Master `5eaa0e4` took 41.4 s of CPU a game (median; 138 ms a turn), with its slowest turn 3.6 s of wall clock in the median game (13.0 s at worst). With the cost of 1c bounded (`8c7ddea`, the same games) it takes 29.2 s (97 ms a turn), slowest turns 0.76 s (4.0 s). Of a turn, 80-90% is inside the AI controller, the moves it orders included (`ffh autoplay`, seeds 1-4). Huge, 300 turns, after the bound: 11 civs 100 s; 18 civs (H1) 266 s, 887 ms a turn, 133 turns over 1 s, slowest 6.7 s. The raw outputs (snapshots at 100, 200 and 300) are not kept in the repo; rerun the same command. The budget timed and met (2026-12-07; docs/PERF.md, "Done (December 2026): the turn-time budget"; docs/AI_LOG.md, "The turn-time budget, timed and met"; open question 3): the games now report each turn's CPU time (`ffh stats`, `ffh bench`, `ffh autoplay`) beside the wall clock; the budget is met read either way (it is read in CPU time: decided 2026-12-08, open question 3). Master `84c1fba` was within it on Standard's CPU a turn (88.9 ms, median game of seeds 1-24) and over it on the worst turns (2.79 s on Standard; 12.0 s on H1, a turn over 5 s). Five speed-ups that play the same games (the `ffh stats` output identical on all 24 seeds, H1 identical turn by turn): the map's plots copied on write, so a copy of the game for a plan's summons shares them; the waves' two looks in one call; the battle spells, the promotions' battle values and the upgrade classes listed at load; the movement specialty's test reading the plot's owner first. Game CPU 0.774 of the base (median of the per-seed ratios); Standard 69.7 ms a turn, slowest turn 0.29 s in the median game and 0.58 s at worst; H1 686 ms a turn, slowest 3.8 s (the Sundering's birth of a civilization, rules work), none over 5 s. The probes remain |
| 1a | `oracle.rs`, refactor | done: moved into `oracle.rs` the peril test (`oracle::peril`, from `View::analyze`), `garrison_holds` (from `production`), `sortie_ok` (from `defense`), and the defender-switch test of `production::emergency` and `governor::yield_to_defense` (`oracle::garrison_endangered`); entry points over `forecast::holds` / `assault` / `attack_turn` (`city_holds`, `city_assault`, `field_attack`) and `threat.rs` (`threats`, `incoming`), read by `world_rituals::locked` and the ledger. `CityThreat` not added: nothing can read it without new cost or a change of decisions |
| 1b | P1-P4, ledger only | done: P1 done (2026-12-05; docs/CALIBRATION.md, "P1: the near-zero bin"): the cause is pressing on (a unit attacks a city up to 3 times a turn, the forecast played each once), and in the estimator built for it the squads (the real fight sends the strongest squad on the plot, not the pool's formation); `attack2`'s near-zero bin was its scoring (a plot taken with the line pushed back, not wiped out). `strike3`, `assault3` and `attack3` are in the ledger beside the old kinds; on fresh seeds their near-zero bins hold 7% and 14% successes (`strike2` 35%, `attack2` 76%); above it `strike3` over-predicts where the AI stops pressing on or leaves an emptied city unentered. P2-P4 done (2026-12-06; docs/CALIBRATION.md, "P2", "P3", "P4"; docs/AI_LOG.md, "The attack estimate on fresh seeds"; seeds 1-6 and fresh 102, 103, 105, 106). P2: the barbarians' level (1%) holds on no seed since the bands attack cities (2026-12-01): 43-59% within the horizon for a band one move away, the whole of the ledger's negative skill; now by eta in the ledger (`P_BARBARIAN` 57 / 8 / 4 / 2; an attack by anyone within 3 / 6 / 10 turns, skill +0.00 / -0.01 / -0.03 -> +0.26 / +0.24 / +0.22 on the fresh seeds). The civilizations' near cells hold on seeds 1-6 and run 1.2-1.5 times the rule on the fresh seeds; the cells at 1% hold 3-26%. P3: the directional baseline (`threat::Approach`: the soonest stack within 3 turns, levels by eta and heading, no forecast) matches threat.rs on fresh seeds (civilization attacks within 3 / 6 / 10 turns: +0.127 / +0.149 / +0.133 against +0.131 / +0.116 / +0.080, the same AUC) at 0.4-0.8% of the game's own time; threat.rs's forecasts screened (10 battles first; no reinforcement search where the city holds as it stands) cut it from 0.9-2.3 to 0.5-0.8 times the game's time with the same answers, still far above the budget: the attack half should be the baseline, the forecasts kept for the battle half. P4: `holds2`'s middle (AUC 0.58 within 10-89) mixes answers with no attack (40%), civilizations' attacks (23 of 25 took the city at any pct) and bands' (ordered, 12% -> 68%); pressing on (`holds3`) does not order it; reading the two attackers apart does (AUC 0.74 -> 0.79); `forecast::holds` unchanged |
| 1c | gates on the oracle | in progress. The strike (2026-12-06; docs/AI_LOG.md, "The strike on the pressing-on forecast"; docs/CALIBRATION.md, "P1c"): `campaign::strike_forecast` and the ring test of `build_op` start and go on by `forecast::decide_assault` (the ledger's `strike3`) at the same bars, and each battle is ordered by a unit of the squad the rules send, so a battle that empties the city enters it. Seeds 1-12 against the base: cities emptied and left standing 10 -> 0; strikes that fought 363 -> 215, cities taken 139 -> 129, attackers lost 636 -> 416 (4.6 -> 3.2 a city taken). Cost (at the merge, not bounded): the assault forecasts took 12 s of a 300-turn game (a third of the base's game time; game CPU +38% on the 12 seeds, games diverging), 77% of it the ring test each turn; fewer runs did not cut it (the cost is the battle plans a call), so a bound needs fewer calls or cheaper plans. Bounded (2026-12-06; docs/AI_LOG.md, "The cost of the pressing-on forecast"; docs/PERF.md): 68% of the assault forecasts' time was copies of the game that a plan with summons plays them in (a save and a load each), and a second look rebuilt every plan. A copy by clone, one copy for the plans with the same summons, and both looks in one call made game CPU 0.642 of the base (median of the per-seed ratios, seeds 1-24) and 0.884 of the base before 1c, with the same games. Repeated ring calls were not the cost: calls with the inputs of the previous turn's were 6 s of 56. The bounds read low: 115 of 1,804 assault calls were cut short by the bound on copies or on plans (6.4%; 17 of 44 calls of 30 attackers or more), and 58 of them decided no where the unbounded forecast decided yes, because the copy bound counted the plans with summons, not the copies made. Counting the copies instead (2026-12-06; docs/AI_LOG.md, "The copy bound counts the copies"; not kept) changed 7 of 12 games, took the same cities for the same losses at its 7 first firings (5 -> 5 taken, 20 -> 19 lost), and cost 4% more game CPU (median; 10% in all) with longer slowest turns; the estimate of large assaults still reads low. Left: the go-on gate (44 of the 49 acted `strike3` misses at 60% or more were strikes it stopped: the estimate is of the assault pressed on to the end); the field attacks and the field armies' group assault still read the waves; the gates of 4.5 not started. Cut runs left out (2026-12-06; docs/AI_LOG.md, "Cut runs left out of the assault forecast"; kept): a run of the assault forecast cut short by its bounds is left out of the estimate instead of counting as the city not falling; on the calls with a cut run (272 of 2,084, 13%) the estimate read 230 per mille low against the same calls re-run without bounds, now 9 high, and its verdicts at a bar disagree with the unbounded 28 times instead of 89; at its 8 paired firings cities taken 5 -> 6, attackers lost 20 -> 25, retaken within 10 turns 1 -> 0; no CPU added (the same runs and plans). The go-on gate and the 60-89% (2026-12-06; docs/AI_LOG.md, "The go-on gate and the strike's 60-89%, counted; the launcher rejoins its stack"; docs/CALIBRATION.md, "P1c, continued"): the gate stopped 72 of 342 strikes, where the rest was forecast at a median 5%; replayed from the same starts on copies of the game, at 600-899 it gave up 164 per mille of cities for 4.3 attackers a start (26 a city, against 5.5 for the restrikes after a stop), so it is kept as it reads. The 60-89% over-confidence was not selection (under 20 per mille), a battle, healing or the defenders' rotation, and the commissioned army's deal was refuted; plans made from the run's own state are a quarter of it. The rest was the strike's own split: each battle's launcher, ordered out of its stack, became an army and a squad of its own at the battle's end, so the later battles fought as fragments of the squads the forecast fields. It now rejoins its stack (kept): the forecast's excess over the rules pressing on 175 -> 136 per mille at 600-899, 153 -> 65 at 900-989; at its 12 paired first firings cities taken 12 -> 11, turns to the taking 5 -> 0 (summed), attackers lost 42 -> 34, retaken within 10 turns 2 -> 2; over every strike attackers lost a city taken 3.08 -> 2.86, retaken within 10 turns 16 -> 12; game CPU 1.03 of the base (median of the per-seed ratios), a median 89 ms a turn. Left: plans from the run's own state; 24 of 649 rejoins refused by the stack's `ai_force_separate`, which this AI never clears; a city emptied of what a battle meets but standing stops the strike for a turn (4 strikes in 12 games); the group assault splits its launcher the same way. The gates of 4.5 (2026-12-06; docs/AI_LOG.md, "The peril gate on Layer 1's `lost`"; docs/CALIBRATION.md, "Layer 1's `lost`"): `CityThreat` built (`oracle::city_threat`: the attack from the directional-approach baseline, the battle from `forecast::holds` read apart for the civilizations' and the bands' stacks, a level per owner by eta and heading along its fall, fitted on seeds 1-9), in the ledger as `oracle_lost` and `oracle_lost_reinforced` with a trace of today's gates beside it; on fresh seeds 701-712 skill +0.137 and AUC 0.781 over every city with a stack in reach (it reads low from 20% to 49%), and the forecast adds to the baseline for both owners. `View::peril` on `lost` (in peril at 7.6%, as often as today's rule, or besieged): measured, not kept. At today's rate of alarms it was right 17.9% of the time against 17.2% and covered 55.7% of the losing turns against 53.6%; at its firings the cities it added were lost as often with the defenders it sent (9.7% -> 9.6% within 10 turns), those it dropped a little more often (7.4% -> 8.0%), and 164 of the 215 losses came after both rules had fired: the defence that follows fails, not the alarm. Cost: computed every turn and not acted on, game CPU 1.71 times the base (seeds 1-12, the same games), so any gate on it needs a bound first. `production::emergency` and the governor's yield: not moved (on fresh seeds `lost` is the better alarm at the same rate, 18.2% / 78.6% against 17.0% / 73.4%, but the defender is chosen by `production::decide`'s own garrison step, so the switch, that step and the yield move together, after the bound). `garrison_holds` (as an alarm, the same as today's) and `sortie_ok`: not started. The bound and the defence step (2026-12-06; docs/AI_LOG.md, "The defence step on Layer 1's `lost`"; docs/CALIBRATION.md, "The bound and the defence read"; docs/PERF.md): 54% of the estimate's cost was copies of the game for battle plans with summons, each forecast keeping its own; shared across a pass (`ForecastCopies`, the same answers), the estimate of every city each turn costs 0.303 of the game's own time instead of 0.694 (median of the per-seed ratios, seeds 1-12), and the read a gate needs (`oracle::defence`: `lost` at or above 64 with the soonest eta before the turns to train, the forecast skipped where the approach decides the bar, the garrison as it stands, 10 runs, stopping at the bar) 0.083, slowest turn of the median game 207 ms; the estimator's skill on 701-712 is unchanged (+0.140 / AUC 0.793 as built, +0.138 / 0.793 refitted on 10 runs). The defence step (the emergency switch, the ladder's garrison step and the governor's with its yield, together on that read): measured, not kept. At its 94 forked firings the cities were lost as often (where it adds an alarm 22 of 288 rolls on and off; where it drops one 15 against 12 of 276) while it trained defenders and spent 23 gold a firing; guardrail flat (seeds 1-24: captured 373 -> 373); probes unsettled; read at each decision rather than once a pass it cost 1.17 times the game's CPU (median, the same games), so a gate on `lost` needs one pass a turn whose answers its readers share. `garrison_endangered` stays; the losses are where both rules fire (section 6). |
| 2 | local fixes | in progress. Raid walk: done, kept (docs/AI_LOG.md, "The raiding party's walk": a raid war is declared only with a party at home free to set out; of 66 declared on seeds 1-12, 16 parties could not leave, 1 after; arrivals 45% -> 55% of declarations, quiet raid wars 25 -> 14). Raid walk, continued (docs/AI_LOG.md, "The raiding party's walk, continued"; seeds 1-12 and 101-112): `merge_here` no longer takes the party's units, kept (it changed 2 of 24 games; in one the party stood on the land instead of dissolving, 3 takes and 51 gold); the walk's reach read from the quiet window, kept (a no-op: 7 of 13 parties sent 9 turns out arrived, in 5-7 turns); the war's view at the declaration, measured, not kept (it caught the 3 parties stopped for danger and refused 8 that arrived: the danger was the target's units walking up within 2 turns); the party not taking units, measured, not kept (in 2 of its 13 firings the lost turn it removes had made an army of 6-8 units the party in place of 1-2, and the small party took nothing). Guardrail (`ab.sh`, seeds 1-12): only seed 12 differs; at turn 100 military 12.6 -> 12.5, cities 4.2 -> 4.1, research 37.5 -> 36.9. Next: which army is the party (the first small one ready, not the strongest), parties overtaken by an escalation while walking (8 of 30 non-arrivals), and parties that stop being the party (8). Back row past tier 1: measured, not kept (docs/AI_LOG.md, "The back row past tier 1": at its firings it won more field fights and took fewer cities, and 79% of its picks were city attackers; the fix belongs to squad formation by target). Found there: the tier-1 rule gives the Mender, a healer, 20% of the back places, and in the battle lab 3 Warriors and 2 Menders win 22.8% where 5 Warriors win 50.5%. Tier-1 back row without healers: kept (`back_row_unit` leaves out a unit whose row action is a heal, `GameData::engage_kind`; seeds 1-12: healers trained for the back row 150 -> 6, tier-1 attacks with a healer 168 -> 108, the rest mostly starting squads; squads with a healer had taken a city in 12% of their assaults against 30%; AI_LOG "The tier-1 back row without healers"). Civic cliff: measured, not kept (removing `COMMISSION_OUTRIGHT` lets the civic's -25% culture, priced 100x by `civic_value`'s commerce-modifier term, outweigh the saving; that term first, AI_LOG "The civic cliff"). That term in plain commerce (2026-12-06): kept (AI_LOG, "Commerce percentages in plain commerce": 1,338 of 3,046 civics reviews change on seeds 1-12, mostly City States over Aristocracy, Agrarianism over Foreign Trade, Religion over Consumption; over 30 turns at the firings maintenance -5.1 gold a turn, gold rate +0.9, research share +2.9 points, beakers flat, culture -4.7 a turn; guardrail flat). The civic cliff again on top of it: not kept (AI_LOG, "Military State without its outright, the commerce term fixed": the civic now loses to the other Labor civics' XML weight, Arete and Caste System 300 a city, Guilds 500, and on seeds 1-12 the curve's gold rose 32,481 -> 56,893 and the civ-games where it fired lost 2.1 techs by turn 300); `COMMISSION_OUTRIGHT` stays until 4b. Vassal waypoints: Defend measured, not kept (vassal stacks at full war belong to their own operation, which takes only Assault; without Assault the base lost 2 of 67 flagged cities, and Defend moved 6 units in 53 episodes); Raid not built (a master with vassals raided on 10 master-turns in 12 games). A Defend that matters needs operations that can release stacks (3b) and a steadier alarm (1c). Governor's yield to defense: kept (a governed city whose garrison is missing or overwhelmed trains its governor's defender before any empire order, and the governor's garrison step lost the ladder's cap at the quota plus 2 that made it choose a building while the yield fired; seeds 1-12: `governor>governor_yield` 59 -> 0, `governor_yield>emergency` 157 -> 18, past the cap a defender within 10 turns of the yield 37% -> 93%; AI_LOG "The governor's yield to defense"). War and peace churn (2026-12-07): counted, and the march on kept on judgment (AI_LOG, "War and peace churn, counted; the march on"). On seeds 1-12, 289 wars between civilizations. Of the planner's 114, 50 changed a city's hands and 55 ended in peace with none; in 57 the army never reached a city of theirs or did not attack it, and the declarer's own cash-out ended 21 of those. A winner now keeps a war while its operation is under way (`campaign::under_way`: the committed stacks hold the force and reach the target's ring within 12 turns), up to 30 turns: it offers no cash-out and, since the second review round, takes no peace from the enemy (`judge_offer`). At its 11 firings over 30 turns: the winner's cities +0.25 (t 1.3), the enemy's -0.36 (t -1.8), the costs flat; split by where the army stood the readings disagree (the winner's cities favour the 6 firings at the ring, +0.50 against -0.05; the enemy's lost cities favour the 5 where it marched, 8 / 4 of 20 rolls against 6 / 10 of 24). Over the same 12 games the counted failure did not move (the declarer's cash-out ended 22 of the wars whose army never reached or attacked a city, 21 before). The hold on the enemy's offer, at its 6 firings on the rebased lineage: the winner's cities +0.04, the enemy's -0.54. Guardrail flat; the probes give no verdict (the Horde uses the rule itself); CPU 0.978 (the hold 0.971). Next: the declaration with the army far from its target (in 31 wars the army never reached their city; from 10+ plots a war took a city 4 times in 20) |
| 3a | per-job executors, refactor | done: `military::JobKind`, one executor per link, run by `military::army` in the old chain's order: QueuedAttack, GarrisonFill, Merge, Stranded, Amphibious (landed beside its target), Raid, Capture, AttackAdjacent, Heal, DefendCity, Escort, Amphibious, Besiege, VassalWaypoint, MusterHold, KeepRaid, Intercept, TraitRaid, Besiege (a barbarian operation still gathering), Gather, JoinMainArmy, RaidAtHold, Idle (`FFH_AI_TRACE` names the job each turn ends in); `military_alloc.rs` comes with 3b |
| 3b | allocator | the defence job kept on judgment, on master (2026-12-08; 2026-12-07, its review's blocking finding debugged 2026-12-08; docs/AI_LOG.md, "The military allocator's defence job, bounded" and "... the barbarian captures, counted"; `military_alloc.rs`). A city whose `lost` reaches the alarm's bar draws field armies, gathering operations' groups and garrison spares that stand in it within 2 turns, priced by `lost_with` and filled to the bar with the fewest groups. Its groups go to their city one link ahead of `defend_city`, which sends the other stacks as before (no group decided twice). Bounded: the alarm is `max(BAR, floor + MIN_GAIN)` (`lost_with` is never under the floor), priced first by `oracle::lost_reaches`, and only cities with a group offered are forecast; its plan takes 6.6-12.0% of the game's own time (median 6.75%, `FFH_THREAT_COST=alloc`; 9.4-35.9% before the bound), whole games 1.064 (median per-seed CPU ratio, seeds 1-24). At 30 firings (forked, 3 rolls) the city was not the owner's 42 of 90 on and 43 of 90 off after 10 turns, with more of the owner's defenders in it by the forecast's horizon (+0.22, t 1.4). A city's last soldier stays across the plan's jobs. In place of `defend_city` for the cities it priced (no other stack sent to a city it filled, a group with no gain held) it lost more cities at its holds (22 against 18 of 36): not kept. Its first guardrail's rise in barbarian captures (87 -> 140) was a pre-rebase build's games (seed 2: 5 -> 31), not the committed code's: from each seed's turn-30 save (1-24, 48 paired rolls) the civilizations lost 184 cities to the barbarians with the job and 176 without (t 0.5), and the whole-game guardrail on one binary reads 125 with it and 142 without. To watch: the probes take more cities from the standard AIs with the job (Rush 25 -> 33, Horde 17 -> 26 at turn 200, seeds 1-12; not significant). The heal split's continuity (6.2 step 3) and the `army_job` telemetry (6.6): kept earlier (the entry "The military allocator's defence job"). Next steps: (0) read the probes' captures at their firings (which groups the plan drew when the probe struck); (1) price on the defence read's shared pass (`oracle::defence`, 8%) instead of forecasting again per job; (2) price the operations already marching and the struck cities' garrisons (`lost_without`: 18,023 and 3,316 of the units in reach in the first count, never offered); (3) the forecast's horizon is 2 turns (`HOLD_STRIKE_TURNS`), so a stack 3 turns out is never priced, and bands that come in waves past it are not seen; (4) Layer 1's reinforced forecast (`forecast::holds_in`) times a reinforcement by `Reached.turns`, one turn late for a defender (`Flood::arrival` fixes this for the allocator's own units only); (5) a city with no defender reads as holding when its forecast is refused, except in the allocator's own reads (`HoldAsk::empty_falls`). |
| 3b | the relief job | kept (2026-12-14; docs/AI_LOG.md, "Siege relief"; `military_alloc::relieve`). A city with a besieger next to it draws the stacks in it and the groups offered within 5 turns to twice the besiegers' force, nothing under that force; made before the alarm's jobs, on the map's fact and not on Layer 1's `lost` (silent on 701 of 913 city-turns of the sieges that took a city). At the forks of 212 barbarian sieges the city was lost 12.7% -> 7.0% where the force in reach matched the besiegers (71 sieges, t -2.2) and the count over all sieges was flat (20.9% -> 20.8%): on the kept build 35 of 52 barbarian falls and 47 of 56 falls to a civilization were of a city whose owner had less force in reach than the enemy next to it. Section 1.2's reading of the barbarian falls as placement does not hold against the besiegers' whole force; the next step is the garrison against the band the rules send (force), not placement |
| 3c | second operation | not started (needs 3b); paused (2026-12-14): no counted failure behind it. The same for 4b's remaining domains, research on the valuation and Phase 6 |
| 4a | `valuation.rs`, refactor | done: the yield weights of building, civic, worker and static points, gold's value on three scales (`gold_value`: 80/160, 15/40, deal 200/300%), the happiness and health tiers, `COMMISSION_OUTRIGHT`, the civic hysteresis (`CIVIC_SWITCH_GAIN`). `research.rs` and `events.rs` keep their own (module doc) |
| 4b | derived values | in progress (buildings first). For civics: until 2026-12-06 `civic_value` priced a commerce point a civic's percentages add at 400 points (`Player::commerce_rate` read x100; fixed, AI_LOG "Commerce percentages in plain commerce"), so civic choices and measurements before then rest on it. The fixed term keeps its 4 points a point, the trade-route scale, while the same function prices a gold point of upkeep at 15 and a raw commerce point of an improvement at 9: the scales a derived value must reconcile. The XML `iAIWeight` a city (Arete, Caste System, Agrarianism and City States 300, Guilds 500, Guardian of Nature and Crusade 1,000) is 20 to 67 gold a turn a city at the weight 15; Military State without `COMMISSION_OUTRIGHT` loses to Arete, Caste System and Guilds by a median 1,186 to 4,378 points, so the outright goes only once derived values replace the XML weight (AI_LOG, "Military State without its outright, the commerce term fixed"). Buildings, first domain (2026-12-06): happiness and health derived, kept (AI_LOG, "Happiness and health by the citizens they unblock"): `valuation::happiness_points` and `health_points` replace the 180/100/35 and 120/60/20 tiers in `generic_building_value` and `mana::node_value` with the citizen a point lets work (an angry citizen's plot now; a grown citizen's plot less its food, or an unhealthy citizen's food, from the growth that hits the cap) over the share of the horizon left from then (`H_BASE` 30 at Normal, 20 at Quick). Counted on seeds 1-12 (4,251 building choices): 133 rested on happiness and 187 on health points the cap would not bind within the horizon. With it 633 choices differ in 85 civ-games; at the first firings (148 of 150 forks reproduced) a city with an angry citizen has -0.23 angry citizens a turn over 30 turns (t -3.6), the player -0.49 (t -2.8) and +1.8 culture a turn (t 3.4); health firings (mostly Herbalist -> Granary) +0.11 food over 10 turns (t 1.8). Guardrail flat over 24 seeds (seeds 1-12 turn 200 population -40 of 230, t -2.2, one seed -206; 13-24 +17, t 0.9). Left, counted: food and food kept in a city at its happy cap (74 choices rest on them; food kept priced ~3x low), culture as plots (the border term reads only `commerce_change`, dead for the culture buildings; 72 choices where a Monument would have reached a border level within the horizon); fortifications are a demand (section 7.2: 3,440 candidates, none at 0, every one of 1,067 Palisades and Walls chosen by the guard terms); commerce by the sliders changes 0 choices. Food and culture (2026-12-06): derived, kept (AI_LOG, "Food and culture by what they grow"): `valuation::food_points` and `food_kept_points` price a building's food in its city (`building_food`, a Lighthouse's food on the water plots worked included) and its food kept by the citizens they grow sooner within the horizon, nothing at a cap; `border_points` prices its culture (`building_culture_x100`, the culture the old term missed) by the plots of the city's next border level, and in a city a cultural-victory plan needs (`victory::culture_city`) `victory_culture_points` by the commerce the culture slider spends for it. Counted on seeds 1-12 (4,337 choices): 60 rested on the food weight, 255 on the food-kept term (128 of the 311 at a cap), 0 on the border term, 43 culture choices in victory cities. Prices: a food a turn 21 on average with room, 0 at a cap (was 200); a Granary's food kept 4 (was 39); a culture point +73 where the border prices anything, 51 in a victory city. At the first firings over 30 turns (each quantity on its own): food flat (97 forks; food stored -10.7); borders the city's workable plots +2.8 (t 6.9), production +0.52 a turn (t 4.0), the player's culture +0.89 (t 7.2) (49 forks); the victory's 13 firings commerce +18.7 a turn, beakers +39, production -2.9. Guardrail flat to better over 24 seeds (seeds 1-12 turn 300 population 290 -> 322, t 1.6; 13-24 327 -> 346, t 0.8). Left: fortifications as a demand; commerce by the sliders; the civic scale's food (20 a point) against the derived building food (about 2 a point a turn). Civics (2026-12-06): derived, measured, not kept (AI_LOG, "Civics by what they do"). Counted on seeds 1-12: the XML weight decided 1,719 of 2,961 reviews, the outright 140, the hysteresis 336. Every term derived from the rules city by city (civic points as building points over 10; food, happiness, health and culture the derived building points) changed 1,836 outcomes in all 128 civ-games; at the first firings (110 forks, 30 turns) production +1.17 a turn (t 4.9), culture +1.13 (t 2.0), research share -1.9 points (t -3.8), techs flat. The guardrail did not hold (seeds 1-12 turn 200 population -32%, t -3.1, techs -13.5%, t -2.7, wars +45%; 13-24 likewise): the government decides who runs the cities (governed civics: the AI's governors; Despotism and God King: by hand, 36 of 126 civs governed at turn 200 against 103 of 107), a civic's food is a lasting flow the horizon-limited derived food prices near 0 (Conquest adopted, Agrarianism dropped), and the military terms pull toward Conquest and Nationhood. With food at 20 a point and the government on its XML weight seeds 1-12 were flat (turn 200 techs -2.7%, t -0.4) and 13-24 were not (turn 300 techs -24.5%, t -3.6; wars +41%, t 2.7). `COMMISSION_OUTRIGHT` removed on the derived values: also not kept (at 32 firings over 10 turns unit costs +38 gold a turn, t 3.5, research share -11.8 points, t -4.6, techs -0.53, t -3.6: the saving is a floor of the civic's worth). Next for civics: one option at a time, the XML weight kept where the rules cannot price the civic (the city runner, food over the time held, the war it pays for), each guardrailed on 24 seeds before the firings. Civics one option at a time (2026-12-07): Labor, Economy, Cultural Values and Government derived, kept on judgment; Membership left on its weight (AI_LOG, "Civics one option at a time"). The hand-run path is not the defect (every city governed: turn 200 population -13% on the base values, -14% on yesterday's), so Government keeps its XML weight with the derived terms; a civic's food is worth at least a hammer a food and a plot's yield stops at 0; Nationhood and Crusade keep the old value; Conquest is derived (its food surplus lost in every city with one). Changed reviews on seeds 1-12: Cultural Values 861, Economy 715, Labor 274, Government 63, Membership 0. Guardrails on seeds 1-24 against the base: Labor and Government flat; Economy turn 300 population -7.2% (t -1.8; -9.8%, t -2.8, before Conquest was derived); Cultural Values turn 200 techs +9.2%, turn 300 research -14%, culture +65%; all four turn 200 techs +7.6% (t 1.7), turn 300 techs -0.3%, culture +153% (t 5.9), cities captured +21% (t 2.7). Probes within their spread; CPU median per-seed ratio 0.994. The final state on the new base (`e93cb0c9`, games ended by the Armageddon ending at turns 206-248; seeds 1-24): turn 200 population -0.2%, techs +4.2% (t 0.7), research +28% (t 3.1), wars declared +6.7% (t 0.5), cities captured +23% (t 2.3): yesterday's failure is not back; CPU median per-seed ratio 1.09, 65 ms a turn in the median game. Open: Economy's population (down in 18 of 24 seeds at turn 200, median -8%: a civic's food over the turns it is held), Conquest's hammers, Nationhood beside derived civics, culture's price (Liberty), the war civics. After the first review round, code fixes (held route slots, Slavery and Arete derived, Scholarship counted once) were merged unmeasured (AI_LOG, civics point 4); alone against `1c9c37e0` (seeds 1-8) cities captured by barbarians 27 -> 20, eliminations 11 -> 4, turn-200 research +14%.. Workers (2026-12-07): derived, kept on judgment (AI_LOG, "Worker jobs by what the citizens work"): `workers::improvement_value` prices an improvement by what its plot's city's citizens work with it over without, from the turn it is done (travel and build time) to the horizon (`valuation::city_work`, `plot_change_points`: the citizens on their best plots now and one more a growth before the caps; a Cottage's stages while worked, the cleared feature, the Financial threshold for every player that has it (no trait-switch entry), no food for a Fallow owner; in building points at the hammer's rate); a plot no citizen would work within the horizon is worth nothing. Its food is not derived: the flat building weight (200 a food a turn), and since 2026-12-08 half that (`FOOD_POINTS_AT_CAP`, the old worker weight's ratio) in a city its caps stop, a judgment; its commerce goes through the empire's slider and the city's commerce modifiers (`commerce_points`: research at the beaker rate, gold at `gold_points`), no longer the building table's flat 7. Counted on seeds 1-12 (32,445 decisions): the 60% for unworked plots decided 8,996, the Cottage at two thirds of its Town 8,537, the worker yield ratio (commerce 11 to a hammer's 18, against 7 to 15 for buildings) 8,053, travel and build time 5,959. With it 16,582 decisions differ in 114 civ-games (Cottage -> Farm 4,238; nothing within 8 turns 2,152); at the first firings (112 of 114 forks reproduced) over 30 turns food +0.49 a turn (t 2.6), population +0.10 (t 1.7), commerce -0.40 (t -2.1); Cottage -> a production improvement: production +1.77 (t 4.5). Guardrail over 24 seeds (the six starting civilizations): turn 100 improvements -17% and -19% (t -5.4, -6.0), research -9% and -19%, military -11% and -12%; turn 300 population +23% and +17% (t 3.7, 1.8), food +24% and +21%, production +5% and +21%, techs flat (+2% and +3%, t 0.7, 0.9), angry citizens 2-3 times; cities lost to barbarians 5.0 -> 7.2 and 4.6 -> 5.0 a game. CPU over 24 seeds on `84c1fba`: median per-seed ratio 1.074 (97 -> 114 ms a turn in the median game); the worker code (`worker_with` and what it calls: the value, the build tests, the reach floods) went from 6-8% of a game to 9-11% (+0.4 to +1.4 s, call-graph profiles of 3 seeds), the rest the larger games and their battles. On `5e307b8d` (the speed-ups; the Armageddon ending ends these games at turns 206-248): ratio 1.006 a game, 70.5 -> 73.8 ms a turn in the median game, slowest turn 0.31 -> 0.35 s CPU (0.74 -> 0.64 s at worst), within the budget; the guardrail reads the same but for techs, which lean lower there rather than flat (down on 17 of 24 seeds at turn 100, -3.1%, t -1.9, and on the last turn, -2.1%, t -1.0; turn-100 research -14%, t -2.2), the last turn population +14% (t 2.2); cities taken by barbarians 3.9 -> 4.8 a game (up on 12 seeds, down on 6) and eliminations 1.3 -> 1.7 (up on 12, down on 6), not significant. Probes with the probe held on the old value (a throwaway switch, so only the standard AIs differ; Hippus and Ljosalfar, seeds 1-6, N = 12): the Rush took 4.8 -> 3.4 cities a game (t -1.1) while the standard AIs' turn-100 military rose 14% (t 2.0); the Horde took 2.2 -> 3.1 (t 1.5), the standard AIs lost 2.3 -> 3.2 cities a game to barbarians; no opening to an early rush, a lean toward the Horde. The food derived (AI_LOG, "Worker food by the growths it brings, or to the cap"): measured, not kept. Priced by the growths it brings within the horizon it changed 49% of the decisions (Farm -> Mine 3,824) and at its firings traded food for hammers as priced (118 forks: over 30 turns production +0.59, t 3.4, food -0.79, t -3.1), but the 24 seeds ended with population -29% (t -5.1) and techs -5% (t -1.9): the horizon prices a lasting food flow near 0. At the flat weight only until the caps stop the city: population -15% (t -3.4), techs -6% (t -1.8): the caps rise. Two crashes found on the way fixed in `ffh-core` (a unit killed by the city it captures, a caster killed by the war its theft starts); the unit killed in its capture no longer comes off the counters of a plot it already left (area, power, AI-unit, animal, outside-unit and sight counts), and `ffh-harness` recounts each area's units from the live units. Left: a plot's work beyond the horizon (the early dip: turn-100 research -16%, improvements -18%), a food price that counts a grown citizen past the horizon and caps as they will be (for buildings and civics too), chops on the old weights. Gold's function (2026-12-07): derived; measured on all three scales and not kept, then decided again by scale under the keep/drop policy: kept on judgment for buildings and deals, not for civics (AI_LOG, "Gold by the finance state"): `valuation::gold_points`, the research a gold frees at the empire's research and gold modifiers (80 with the slider at its top), rising up to twice as the reserve turns at the target share fall within the horizon; deals as `gold_deal_percent` (200% a gold worth a beaker); civics keep 15/40 (`civic_gold_value`). The three scales' flags disagree on 6.5% of 26,216 player-turns (the civic flag up alone); the function changed 24 of 11,475 building choices, 0 of 772 rebuild tests, 22 of 2,961 civic reviews (all City States -> Aristocracy, decided by the civic scale's level, 15 against the building scale's 8, not by the finance state) and 20 of 2,054 offers. At the civic firings over 10 turns population -0.82 (t -3.3), food -2.95 (t -3.3), research share -5.0 points (t -3.6); building firings flat; offers lose techs (-0.29 over 30 turns, t -1.9); the first guardrail has no direction over 24 seeds. Kept on the building and deal scales: identical through turn 100, the last turn population +4.5% (t 2.0), techs +3.0% (t 2.5), angry citizens 17 -> 22; CPU ratio 1.014 a game. Next for gold: the civic scale with the civic terms it trades against, in the civics domain Civics, workers and gold are on master (civics 2026-12-08, its STEADY bot-game failure Loki's Disrupt, now stopped by No City Flipping From Culture; workers and gold 2026-12-08, merged with civics: a civic's gold reads `gold_points`). Workers and gold: alone against `1c9c37e0` cities captured by barbarians had risen 27 -> 48 on seeds 1-8 and 78 -> 130 on seeds 1-24 (up on 17, down on 2); debugged (2026-12-08; AI_LOG, workers entry): the falls were the same empty cities, earlier, after fewer improvements, hammers and soldiers from turn 30 (Cottages and Mines traded for Farms: a commerce at the flat 70, a capped city's food at the full 200). With the commerce through the slider and the food at a cap, 78 -> 93 (up on 10, down on 8, t 0.8), eliminations 39 -> 35, the turn-100 army and production level (-3%, -1%), research -16% (t -2.1); kept on judgment, on master (measured alone, not with the civics stream). The early dip (2026-12-14; AI_LOG, "A Cottage priced for its growth"): it is the Cottage's price (read over its growth, turn-100 research +18% and techs +7.0%), but the Cottages come off the Farms and from turn 140 the empire is smaller (turn-200 production -14%, population -6.5%): measured, not kept; the food by what its citizen works comes first |
| 5a | one writer of city orders, refactor | done, a routing refactor (the same calls, with the same arguments, at the same moments): `production_alloc.rs` holds every call `ffh-ai` makes to the rules' order API (`city_push_order`, `city_push_empire_order`, `city_pop_order`, `city_remove_empire_order`, `army_muster`, `army_muster_remove`, `player_set_city_governed`, `cf_barb_city_production`; `city_clear_order_queue` in unit tests only), each tagged with its writer: 14 writers in 10 modules, not the four of section 1.3 (`Production`, `Emergency`, `TroubleRebuild` in `production.rs`; `Governor`, `GovernorYield`, `Governance` in `governor.rs`; `MainArmy`, `MusterPick` in `armies.rs`; `Caravan`; `Expansion`; `Ritual` in `world_rituals.rs`; `CardRitual`, `WorldSpell`, `CardUnits` in four card modules; docs/AI.md, "Who writes city orders"). The conflict count is new: telemetry `order_write` decisions, `vital_signs.py` section 11 (a player-turn: a city's writes between two of its productions). Base, seeds 1-6, 300 turns (90 civ-games): 12,055 writes; 9,406 city player-turns written, 1,096 (11.7%) by more than one writer; 1,072 conflicts (11.9 per civ-game), 196 orders undone and 876 heads taken. By pair (the first writer undid or took the head from the second's order): `governor>production` 690 heads (an empire order ahead of the governor's choice made at the last production); `governor_yield>emergency` 81 undone (both switch the endangered governed city to its defender in the same turn: the defender `emergency` pushed is cleared and pushed again); `emergency>production` 78 undone, 2 heads; `main_army>production` 32 heads; `governor>expansion` 30 heads; `governor>governor_yield` 28 heads (`governor::turn` puts an empire field unit back ahead of what `yield_to_defense` just chose, turn after turn while the city stays endangered; fixed in Phase 2, AI_LOG "The governor's yield to defense"); 19 smaller pairs, 131 conflicts in all (`expansion>production` 27, `caravan>production` 25, `governor_yield>production` 21, `trouble_rebuild>production` 14, `ritual>production` 12, ...) |
| 5b | demands | on master (2026-12-08). `FortifyBuilding` built and kept on judgment (2026-12-07; docs/AI_LOG.md, "The fortification demand on `lost_with_building`"; base `1c9c37e0`, seeds 1-12): `oracle::lost_with_building` reads Layer 1's `lost` at the arrival of the stacks within 6 plots and 6 turns, without and with the upgrade on copies of the game (calibrated at eta 0; further out a conditional, the falls a quarter to a third of the read: docs/CALIBRATION.md, "The fortification read"); `fortify.rs` asks for the next guard upgrade that finishes before the soonest stack and lowers that read by 50 per mille, before the soldier only where its read is lower (6 of 70 rows), alone after the garrison steps and each turn in `production::emergency`. It fired about twice a game (27 times in 26 episodes; guards at the first attack after a firing Palisade 5, Wall 2, Palace 1, Town 2 of 10, base Town 4, Palisade 2, Wall 1 of 7; falls within 20 turns 3 of 26, base 1 of 21); guardrail on seeds 1-24 and the Rush probe neutral; CPU 1.041 (median of per-seed ratios). Before: section 7.5 recounted (2026-12-06; docs/AI_LOG.md, "The undefended barbarian falls, counted"; base `7794856`, seeds 1-12): 60 cities taken by barbarians, 16 of them guardless after changing owner without conquest at most 6 turns before. Of the other 44, the guards were full at the first engagement in 42, a defender led the queue at the fall in 43, and survival had fired within 20 turns in 26; of 454 siege battles, 330 wiped out a lone soldier or two (a soldier defends before the guards), and the owner's units within 5 plots matched the band in 9. `FortifyBuilding` (the guard upgrade, mostly the Palisade), measured in two variants, not kept: before the soldier in an endangered city, the firing episodes that ended in a fall to barbarians went 6.5% -> 8.6%; once the garrison is in place near barbarians, 3.3% -> 3.7%, with Walls displaced. The per-episode rate it rested on (Palisade Guards 1%, Town Guards 11%) was confounded; the demand needs Layer 1's `lost_with_building`. The two rules questions, decided (2026-12-06; docs/AI_LOG.md, "City guards after a change of owner"; seeds 1-12): soldiers stay out of the guards' squad; a flip (a culture revolt, a spell, a new civilization) gives the full squad whole (cities revolting in from the barbarians that fell back within 6 turns: 10 of 26 -> 0 of 29), a conquest gives it at 10% HP, the muster at 25%; after review (2026-12-07), a hand-over (a gift, a deal, a vassal transfer, the hand-overs at a capture) passes the old squad on as it stood (default) and a new squad is made without a move's effects. The AI's head count, kept: a guard under half its HP adds its power but no head (`production::guard_counts`), so a city just conquered is held and trains a defender first (its conquests lost again within 20 turns, 23 of 122 with the rules alone -> 15 of 104). Reviewed (2026-12-08; docs/AI_LOG.md, the entry's "Review"; base master `8e5fa94c`): two fixes, the building's counterfactual now plays the same battles as the read without it (the guards retyped in place, not remade by the building's type change) and an upgrade already in the queue counts (the emergency switch cleared it and put it back: 6 of 31 firings); fired 25 times on seeds 1-12, falls within 20 turns 2 of 25 (master with the read logged: 3 of 43 episodes); barbarian falls 87 -> 88 on seeds 1-24, not moved; guardrail and Rush probe neutral; CPU 1.042. Kept on judgment; on master (2026-12-08). |
| 6 | offline tuning | not started (optional) |
| 8 | extension points, refactor | done (2026-12-07; docs/AI_LOG.md, "Extension points for content and probes"; section 8): `ext.rs` holds every point where content (`civs/`, `traits.rs`, `cards*.rs`, `world_spells.rs`, `world_rituals.rs`, `lanun_khazad.rs`, `sea_ice.rs`) and the probes enter the generic AI, each a const list read by one function: 4 job generators, 7 demand generators, 20 decision overrides (`Override { value, why }`, telemetry `override` when one fires; the probes' 15, Raiders/Aggressive raid wars, Tolerant's kept conquests, Spiritual's civic cadence, the cards' free promotion and resource) and the probe intent, 10 executors, 20 value terms. Recounted on the base (`84c1fba4`; code lines of the generic modules naming a content or probe item, tests apart): 84 lines in 17 modules into content, 22 in 9 into the probes; after: 5 lines in 2 modules (the raiding walk housed in `traits.rs`), 0 into the probes. The same games: seeds 1-12 (300 turns, Quick, Standard, six civs) and the four probes on 3 seeds each: `ffh stats` output and save hashes at the end (and at 100/200 on seeds 1-12) identical; CPU change / base, median of 24 per-game ratios 0.967. Since (2026-12-10): 8 demand generators (`DEFENCE_DEMAND`, the fortification demand of 5b) and 18 value terms (the improvement terms went with 4b's derived worker values, the summon factor with the buff auras of 2026-12-08), 61 lists in all |

**Found while refactoring, left for the behaviour halves** (a fix changes play):
- **A heal split drops a stack out of its operation for the rest of the turn** (3a; fixed in 3b,
  2026-12-07). In one of our cities, when a stack's head unit is hurt, `heal` moves the healthy
  part into a new group; the campaign keys its operations by group at planning time
  (`Campaign::op_of`), so the new group was in none: `DefendCity` could pull it and
  `campaign::act` declined it (it hunted, gathered or idled) until the next turn's plan. With a
  healthy head the healthy part keeps the old group and stays. Now the new group joins the
  stack's operation with the stack's saved mission (section 6.2, step 3; docs/AI_LOG.md, "The
  military allocator's defence job": 194 firings in 11 games, the owner's army +0.36 a firing
  at 24 forked firings).

## 0. What changed from the 2026-12-04 draft

- **Robustness first** (decided: the owner, 2026-12-05). Game rules are still changing, so the
  architecture must survive changed numbers and new entities without retuning. This is now the
  first requirement (section 2.2) and every layer says how it meets it.
- **The diagnosis was re-run** (section 1.2). Three of the draft's "broken estimators" are
  yes/no gates and were scored as if they were probabilities. The "calibrated" defensive forecast
  has the right average but little resolution in the middle. The forecast's city-attack gap is
  real: most strikes the AI makes are forecast near 0%, and a quarter of them take the city.
  `idle@war` counts places, not idleness, so it is the wrong evidence for the military allocator.
  The right evidence supports it: in 46 of 124 lost cities the city's owner had more strength
  outside the city than the captor had at it, and in 32 of the 41 empty cities lost to barbarians
  some of its owner's military stood within 5 plots.
- **Shadow prices no longer arbitrate between army and economy.** A single exchange rate between
  military power and yields was the closest thing the log has tested (round 7g), and it flipped
  with its weights. The valuation layer now covers economic yields only, and its rates come from
  the rules' own conversions where the rules define one (section 5). Military production—including
  defensive and unit-enabling buildings such as Palisades, Walls and Barracks—comes from estimates
  and bounded demand generators (section 7), so pure-economic valuation does not starve
  fortifications.
- **The discrete Posture is dropped** as a price switch: each posture boundary was a cliff.
- **Probes and flavor stay decision overrides.** They move to named extension points by a
  refactor (section 8). They are not price multipliers.
- **Concentration first.** A second concurrent siege is a separate, measured change, not the
  premise of the military allocator.
- **The raid-war fix targets the party's walk, not the declaration.** The log's last attempt
  (2026-11-29) found the fault there.
- **Every phase has two halves**: a refactor, then behaviour changes one at a time through
  docs/AI.md's loop (section 2.4). A refactor need not prove the games unchanged (decided: the
  owner, 2026-12-05).

## 1. Purpose and diagnosis

### 1.1 What the game has outgrown

`crates/ffh-ai` is about 41,800 lines in 92 files. Its foundations are sound: legal play only,
deterministic, no external crates, byte-identical save and resume (`tests/save_resume.rs`), a
battle forecast on the rules' own engagement code (`forecast.rs`), and a measurement stack
(the prediction ledger, `predict.rs`; `autopsy.py`; `vital_signs.py`; the probes).

The game has moved far from Civ4's unit-by-unit model: multi-round squad engagements, city guards,
siege investment, governed cities with empire orders, Muster and commissions with a soldier upkeep
curve, trade Caravans, raid wars, vassal mandates and waypoints, and the great-person cards. Much
of the AI was written before these and reaches them through additions to its older decision
chains.

### 1.2 What the games show

Re-run on 2026-12-05: master `6dd01b94`, `vital_signs.py --seeds 1-6 --turns 300` with its
defaults (6 civilizations, standard map, the default speed Quick), 90 civilization-games. Six
games are a small sample; the figures are for orientation, and Phase 0 re-runs them on more seeds.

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
- The defensive forecast answers "if they attack, does the city fall" well enough. docs/CALIBRATION.md
  found what it lacks: whether the attack comes. `threat.rs` is that half. It has skill (+0.24 to
  +0.27), but its levels were read off seeds 1-16 and never checked on others, and it costs about
  2.8 times the game's own time.
- The forecast gives near-zero answers for city strikes and attacks that then succeed. The AI makes
  those strikes anyway, on the trade of losses (`Est::trade_favours`: a besieged city's guards
  neither heal nor muster). The gap is in that bin. Above it, the forecast is close for cities and
  close for the field. Skill scores on the acted slice cannot be compared with
  docs/CALIBRATION.md's: since switch `FORECAST` the AI acts on the forecast itself, so the acted
  slice is selected by the prediction, and the rules have changed since (the city guards among
  them). Judge the forecast by its reliability table, bin by bin.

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

### 1.3 What the code shows

Confirmed on `6dd01b94`:
- **One operation at a time.** `campaign.rs` keeps one siege operation per player; groups outside
  it decide one group at a time through `military::army`'s chain of early returns.
- **A 12-step production ladder** in `production::decide`, each step returning early.
- **About 30 passes in `Ai::play_turn`**, each free to change orders. Sprint 1 fixed one ordering
  bug: Muster picks placed before the army moved out (`armies::prepare` before `units::play`,
  `armies::reinforce` after; before it, 29 of 51 withdrawals came on the turn the pick was made,
  per the Sprint 1 commit, at Normal).
- **`play_turn` re-enters within a turn** while units still move, and a game saved mid-turn is
  recognised from the state. Any plan must survive both: be derivable from `Game`.
- **The raid declaration reads a peacetime view.** `diplomacy::declare_raid` chooses the party's
  plot (`traits::raid_spot`) with a View built before `team_declare_raid`, when the target's units
  are not yet danger. Reading the war's view instead was measured on 2026-12-06 and not kept: the
  parties stopped for danger met the target's units that walked up after the declaration, which
  no view at the declaration sees (docs/AI_LOG.md, "The raiding party's walk, continued").
- **Vassals get one instruction.** `vassals::direct_vassals` sets an Assault waypoint at full war
  or none; Defend, Support and Raid are never sent, and raid offense is always off.
- **The back row stops at tier 1.** `production::back_row_unit` takes tier-1 units only;
  `squads.rs` only auto-sorts the squads that exist.
- **Five weight tables for yields, and gold switched by booleans.** Food : production : commerce is
  20 : 15 : 7 in `production::generic_building_value`, 20 : 15 : 9 in `empire::civic_value`'s
  improvement term, about 20 : 18 : 11 in `workers.rs`, 30 : 25 : 12 in `values.rs`. The ratios
  nearly agree. Gold does not: 80 or 160 in `production.rs` and `mana.rs` (`financial_trouble`), 15
  or 40 in `empire.rs` (`finance::gold_value`). Each switch is a cliff.
- **`COMMISSION_OUTRIGHT = 100_000`** in `empire::civic_value` makes Military State win its option
  whenever the soldier upkeep curve binds. `civic_value` also feeds council votes (`council.rs`),
  civic deals (`prices::civic_parts`), research (`research::tech_value`) and the finance guard
  (`finance::civics_due`, `escape_tech`), so the cliff reaches them. Counted on seeds 1-12 (AI_LOG,
  "The civic cliff"), it changed 23 of 226 research choices and one escape tech; no deal or early
  review. Council votes cannot reach it with today's data: the one resolution that forces a civic
  forces Liberty (Cultural Values), so only that option's values enter a vote. (The draft's claim
  that it broke `prices.rs` is not in the log.) Counted again with the commerce term fixed
  (2026-12-06): 6 of 3,495 research choices and 4 escape techs; no deal, vote or early review.
- **Four modules call the rules' order API directly** (`city_push_order`,
  `city_push_empire_order`): `production.rs`, `governor.rs`, `armies.rs`, `caravans.rs`. Whether
  they undo each other within a turn is not counted.
- **Content reaches in from everywhere.** About 74 calls in 18 modules go into the content modules
  (`civs/`, the `cards_*` files, `traits.rs`, `world_spells.rs`, `world_rituals.rs`,
  `lanun_khazad.rs`), and 22 calls in 9 modules go into the probes (counted on code lines, by
  module path). Recounted for Phase 8 (base `84c1fba4`, imported names included, `sea_ice.rs`
  added): 84 code lines in 17 modules, and 22 in 9; since Phase 8 they go through `ext.rs`
  (section 8).

### 1.4 What this justifies

The draft made two arguments:
- **"The code is tangled"** is a refactoring argument: one place for estimates, one valuation, one
  writer to the order queue, a fixed phase order, named extension points. It is justified by
  section 1.3 alone, and every layer below starts with it.
- **"The AI will play better"** is a behaviour argument, and needs counted failures. The ones that
  hold:
  - undefended cities lost to barbarians (41 of 71; 32 of them with their owner's military within
    5 plots);
  - more of the city owner's strength outside a lost city than the captor had at it (46 of 124
    falls);
  - the forecast's near-zero answers for strikes that succeed;
  - raid parties that never arrive (24 of 40);
  - vassals never directed;
  - no back row past tier 1;
  - the civic cliff.

  Each behaviour change below names the failure it starts from.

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
own code". The principles (proposed):

- **R1. Ask the rules; do not restate them.** Every estimate a decision acts on runs the rules'
  own code: battles through the engagement forecast (`engage_forecast_if`,
  `engage_forecast_waves`), economic effects through the rules' yield, growth, maintenance and cost
  functions, or a counterfactual on a copy of the game (section 5.4). A new unit, promotion, spell,
  guard rule or civic then reaches the estimates with no AI code. The AI's own models of the rules
  are retired as their replacements prove calibrated: `combat_sim`'s duels, and the scalar
  `attack_power` / `defense_power` sums wherever they decide something.
- **R2. No entity names in decisions.** Decisions classify an entity by what the data and the rules
  say of it (its formation row, its unit AI type, its effects), as the probes already do. A name
  appears only inside the civilization or card module whose content it is.
- **R3. Bars are probabilities; horizons are turns.** Each judgment parameter is stated in game
  terms: a chance ("move defenders when the city falls with at least 25%"), a number of turns
  scaled by the game speed's percentages from the data (`GameSpeedInfo`), a share of the treasury.
  A rebalance then moves the estimate, not the meaning of the bar, and recalibrating one estimator
  fixes every decision that reads it. A bar on a scalar sum (`defense * 3 / 2 < threat`) changes
  meaning whenever a strength changes. The parameters that remain are few, named, and listed in
  this document with their meaning (section 5.5).
- **R4. Calibration is read, not assumed.** Every estimate an allocator acts on is recorded in the
  prediction ledger beside the decision. The scorecard's calibration section, on the acted slice, is
  read at the start of every AI work item and after rules changes land, as a report. It is never a
  gate on rules changes (2.1). An estimator out of calibration goes on the AI's work list. The
  measure is the reliability table on the acted and the declined slices, not a skill score: once
  the AI acts on an estimate, the acted slice is selected by it. The forecast's near-zero answers
  for strikes that succeed (section 1.2) are the kind of gap only the ledger shows.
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

### 2.3 Non-goals (proposed)

- **No big-bang rewrite.** Domain modules (`workers.rs`, `magic.rs`, `naval.rs`, `warships.rs`,
  `caravans.rs`, `civs/`, the cards) stay and migrate step by step.
- **No search or learning in the turn loop** (MCTS, RL, an LLM). With hundreds of units,
  buildings, spells and techs and the rules still moving, they would be brittle and slow. Offline
  tuning of the few named parameters is an optional later step (Phase 6).
- **No rules changes**, unless a rules bug turns up. It is then reported and fixed in the rules,
  never worked around in the AI.

### 2.4 How each phase is built (proposed)

1. **Refactor half.** The code moves into its new shape. It need not prove the games unchanged
   (decided: the owner, 2026-12-05).
2. **Behaviour half.** One change at a time through docs/AI.md's loop: start from the counted
   failure, count the firings, put the estimator in the ledger before any decision reads it, judge
   at the firings (forks, traces), follow the chain, run the guardrail, play the probes.

A layer with no counted failure behind its behaviour half gets only its refactor half.

## 3. Target shape (proposed)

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
            (a war or vassal change rebuilds SENSE once, as today)
                              |
  ALLOCATE  Layer 3a: military placement      Layer 3b: production demands
            jobs <- groups, vassal waypoints  demands <- cities; local builds by value
                              |
  EXECUTE   Layer 4: executors and content (units, workers, casters, civs, cards)
  POST      after the moves: Muster picks, squad sorting, end-of-turn spells
```

| Concern | Today | Target |
|---|---|---|
| Combat and threat | `combat_sim` duels, scalar sums, `forecast.rs`, `threat.rs` (ledger only) | one oracle over the rules' forecast and `threat.rs`, probabilities only |
| Economic values | five weight tables, gold switched by booleans | one valuation, rates derived from the rules |
| Army against economy | ladder steps with thresholds | bounded demands from estimates and plans; no exchange rate |
| Field armies | one operation, a per-group chain | jobs filled in priority to the oracle's bar; concentration first |
| Production | a 12-step ladder; four modules call the order API | one writer; demands with quantities (incl. fortifications & enablers); survival bar first |
| Content and probes | about 95 calls from across the AI (since Phase 8: `ext.rs`) | registered extension points |

## 4. Layer 1: estimates on the rules' code (`oracle.rs`)

### 4.1 Goal

One place answers "does this city hold", "is an attack coming here", "does this stack take that
plot or city", with probabilities from the rules' own code (R1), each recorded in the ledger (R4).
Decisions read only these; the scalar gates are re-expressed as bars on them (R3).

### 4.2 Two questions, kept apart

- **The battle**: if the forces in reach attack, does the city fall (`forecast::holds`,
  `forecast::assault`, `forecast::attack_turn`). Mostly right once an attack comes
  (docs/CALIBRATION.md), with the city-attack gap of section 1.2.
- **The attack**: will a stack attack this city, when, and with what (`threat::incoming`). It has
  skill but is unvalidated on fresh seeds and costly.

A city's chance of being lost is the product of the two, and that is what `threat.rs` already
records as `lost2_as_is` / `lost2_reinforced`. The draft's oracle had only the first half.

### 4.3 Data model (proposed)

```rust
/// One city's threat, computed once per player-turn (first call) and kept in the View.
/// Every chance is per mille and comes from the rules' battle code.
pub struct CityThreat {
    /// The battle: the city falls if the forces in reach attack, as it stands / with the units
    /// of ours that reach it first (`forecast::holds`).
    pub fall_if_attacked: i32,
    pub fall_if_attacked_reinforced: i32,
    /// The attack: chance of an attack within each of `threat::HORIZONS` (1, 3, 6, 10 turns).
    pub attacked_within: [i32; 4],
    /// Both together: lost within the decision horizon, as it stands / reinforced.
    pub lost: i32,
    pub lost_reinforced: i32,
    /// Turns until the soonest credible strike; None when no stack in sight can make one.
    pub eta: Option<i32>,
    pub besieged: bool,
    /// Guards alone hold it (no soldier) under a threat in sight.
    pub guards_only: bool,
}
```

The draft's `deficit_force` ("standard-fighter equivalents") is dropped: a count of fighters
changes meaning whenever strengths change (R3). The allocators ask a query instead:

- `city_threat(c) -> CityThreat`.
- `lost_with(c, extra: &[UnitId]) -> i32`: the city's chance with these units added: what moving
  them there buys. The allocator asks it for candidate groups.
- `lost_without(c, out: &[UnitId]) -> i32`: the city's chance with these units gone: the sortie's
  question (may this defender attack out) and the cost of drawing a garrison.
- `lost_with_building(c, b: BuildingType) -> i32`: the city's chance if a guard-upgrading or
  defensive building stood there (used by Layer 3b's `FortifyBuilding` demand generator; uses the
  preview's scratch copy when evaluating guard upgrades).
- `field_attack(attacks, target) -> Est` (`forecast::attack_turn`) and `city_assault(attacks,
  city) -> Est` (`forecast::assault`).
- `force_to_take(city, army) -> Est`: the war gate as the forecast of the first city's assault with
  the army as it will arrive (docs/AI.md, the improvement scheme, item 3: not done).

### 4.4 Preconditions before any decision reads it

- **P1. The near-zero bin.** Strikes forecast under 10% took the city that turn 26% of the time
  (148 strikes), and attacks forecast under 10% won 74% of the time (567). Above that bin the
  forecast is close (section 1.2). Find the cause in that bin's events before anything reads the
  forecast for cities. Leads, unverified: a city's guards "are never all killed in one battle"
  (`campaign.rs`); a unit with a later battle of its assault left "presses on"
  (docs/ENGAGEMENTS.md); `attack2` scores the line's wipe while its outcome also counts a plot
  taken. Whether `engage_forecast_waves` plays the pressing on, and its cap of 8 battles, are the
  first things to check.
- **P2. The attack estimate on fresh seeds.** `threat.rs`'s levels (`P_TARGET`, `P_NEXT` and the
  rest) were read off seeds 1-16; check them on others.
- **P3. The attack estimate's cost.** About 10 ms a player-turn, 2.8 times the game's own time
  (docs/CALIBRATION.md: "far above the 10% a per-turn decision could afford"). First benchmark a
  simpler directional-approach baseline (hostile stacks closing on `c` within `eta <= 3` turns)
  against `threat.rs` in the ledger: if it captures most of `threat.rs`'s skill at a fraction of the
  cost, prefer it. Otherwise apply the optimizations listed in docs/CALIBRATION.md: fewer runs for
  the target choice, or runs only when an army changes; one reverse flood from each city instead of
  one flood per unit; stacks shared within a game turn.
- **P4. Resolution in the middle.** `holds2`'s answers between 10% and 90% barely order outcomes.
  A bar set in that range means nothing until they do.

### 4.5 The gates, re-expressed one at a time (proposed)

| Gate today | What it decides | On the oracle | Judged by |
|---|---|---|---|
| `View::peril` | which cities defenders move to | `lost_reinforced` at or above a bar | as an alarm against today's at the same rate of alarms (precision, recall), then at its firings: did the city hold |
| `production::garrison_holds` | whether a raider adds a defender to the quota | `lost` under a bar | defenders trained and cities lost at its firings |
| `defense::sortie_ok` | whether a defender may attack out | `lost_without(c, [unit])` under a bar | sorties made, and cities lost within 3 turns of one |
| `production::emergency`, `governor::yield_to_defense` | switching a city to a defender | `lost` at or above a bar, with `eta` against the turns to train one | cities lost at its firings, hammers lost to switches |
| `world_rituals::locked` | giving up a ritual for a defender | already reads `forecast::holds` (`GIVE_UP_PERMILLE` = 250) | the first consumer; unchanged |

Each moves on its own, through the loop of section 2.4.

### 4.6 What it cannot see

From docs/CALIBRATION.md's misses: 14% of attack onsets 5 turns ahead, and 26% 9 turns ahead, had
no unit of the attacker in sight (not built yet, stealthed, at sea), and 9-17% came from a
civilization not yet at war. No reactive estimate catches these. The standing defence against them
is deterrence (`defense::deterrence`: what a rival's war gate would decide), which stays in
production's demands (section 7). The oracle's fog rule is the AI's (docs/AI.md, "Fog of war").

### 4.7 Cost

- **Battle forecasts** run only for cities a hostile stack can reach within `HOLD_STRIKE_TURNS`
  (`forecast::holds` already floods only within `HOLD_RADIUS`). They are cached per turn by state
  fingerprint (`forecast::Cache`).
- **The attack estimate** is the cost problem (P3).
- **Allocator queries (`lost_with`, `city_assault`)** use a two-stage screen: filter and order
  candidates cheaply first (arrival before `eta`, group size/strength), then evaluate prefix
  batches with reduced screening runs (e.g. half of `HOLD_RUNS`), reserving full `RUNS` (40-60) for
  final commit and strike gates.

Phase 0 times the base (with telemetry off) before any of this: see open question 3 (played
2026-12-06; the battle forecasts of every kind are about 40% of a game's time after the 1c cost bound).

### 4.8 How it stays right when the rules change

It runs the rules' code, so new units, promotions, spells, guard rules and formations reach it as
they reach the rules (R1). What can still drift is its sampling and its approximations (the
defender's formation of the survivors within a run, the waves cap). The ledger shows the drift
(R4), and since every decision reads a probability bar, fixing the estimator fixes the decisions.

## 5. Layer 2: one valuation for the economy (`valuation.rs`)

### 5.1 What it replaces

The yield weights of `production.rs`, `workers.rs`, `empire.rs`, `values.rs` and `mana.rs`; the gold
switches (80/160, 15/40, `finance::gold_value`); the happiness and health tiers of
`production::generic_building_value` (180 / 100 / 35, 120 / 60 / 20); `COMMISSION_OUTRIGHT`.
Diplomatic prices (`prices.rs`) value deal items and keep their own logic, reading gold's value
from here.

### 5.2 What it does not do

It does not put army and economy on one exchange rate, and has no posture switch.

- **Why not one exchange rate.** Round 7g priced field attacks as the kills against the losses, in
  hammers (docs/AI_LOG.md, "Field attacks as a pure trade"). One player with it fell behind in
  military by turn 100, and reweighting swung it to the opposite failure: "A trade sum is too
  sensitive to its weights to be the decision." Military power against yields is a wider version of
  the same trade.
- **Why not a posture switch.** A discrete posture that moves prices is a cliff at each boundary,
  the thing the draft set out to remove.

The army—and defensive/enabler buildings (`Palisade`, `Walls`, `Training Yard`, etc.)—are decided
by bounded demands from estimates and plans (section 7.2), not by a yield exchange rate.

### 5.3 Values derived from the rules (proposed)

The unit: one hammer now is 100. A flow of `x` a turn is worth `x × H × value` over the horizon
`H`. `H` is in turns and scales with the game speed (R3: `H_BASE × construct_percent / 100` from
`GameSpeedInfo`, not a fixed 25 at Quick). The draft's horizon rule stays: it is the sound part of
shadow pricing.

Each value is derived from the rules' own conversion (R6):

- **Food, per city**: the citizen it grows. The rules give the food per citizen
  (`city_growth_threshold`, less food kept) and what that citizen would work (the governor's
  assignment code: the best unworked plot's yields). Worth little when the city is at its happiness
  or health cap and nothing in reach lifts it. One level deep: the new citizen's own food is valued
  at a base, to avoid recursion.
- **Commerce**: split into research, gold and culture by the player's current sliders and the
  city's modifiers, as the rules split it.
- **Gold**: one continuous function of the finance state (`finance::state`), replacing the boolean
  switches. A gold is worth the research it frees at the margin (at the sliders the AI would set:
  the rules' gold and research modifiers). It rises smoothly as reserve turns fall toward the point
  where the rules' bankruptcy sells buildings and disbands units. Where a hurry is open, the rules'
  hurry cost caps what a gold is worth in hammers.
- **Research**: the one rate the rules do not define. A named judgment parameter (section 5.5),
  started at the ratio today's tables imply.
- **Happiness and health, per city**: the citizens they unblock (the rules' happy and health
  levels) times whether the cap binds within `H` (the city's growth turns to the cap). This replaces
  the tiers.
- **Culture, per city**: the plots the next culture level adds (the rules' thresholds) for a city
  whose borders are short; the culture victory's need where that is the plan.
- **A new city**: its site's plot yields over `H` (the rules' plot yields), less the maintenance the
  rules add (distance and number of cities), discounted by the site's danger from Layer 1.
- **A trade route**: the route's pay as the rules compute it (`caravans.rs` already prices routes
  by their pay).

Not priced here: military power, magic, expansion drive. They come from estimates, plans and
flavor (sections 6-8).

### 5.4 Counterfactual evaluation for rare decisions (proposed; hybrid; cost open)

Civics and state religion are chosen rarely (civics every 10 turns), and their effects are many and
growing. `empire::civic_value` reads a list of fields and misses others: great-people rate, building
and feature happiness, free unit upkeep, hurry types, specialist limits, anarchy length (docs/AI.md,
"Known gaps"). Proposed instead: a **hybrid** of a rules counterfactual and a small flow term:

1. Make a scratch copy of the game with telemetry disabled and no UI/popup side effects.
2. Adopt the candidate in the copy and run city citizen reassignment so governor-driven civics
   reflect what citizens will actually work.
3. Let the rules recompute each city's yields, commerce, maintenance, upkeep, happiness and
   great-people rate, and value the difference with 5.3.
4. Add a small data-driven term for effects that do not move turn-0 yields: unit training
   modifiers (`free_experience`, `military_production_modifier`), `war_weariness_modifier`,
   `worker_speed_modifier`, civic build bans (e.g. Aristocracy's cottage ban), and commission/pool
   muster value before the upkeep curve binds.
5. Weigh the sum against the anarchy the rules would impose.

This reads every immediate economic effect the rules apply, for every civic present or future (R1),
makes the soldier upkeep curve's saving an ordinary term so `COMMISSION_OUTRIGHT` goes, and avoids
being blind to combat/training civics (`Apprenticeship`, `Theocracy`, `Military State`). The
preview already plays summons in a scratch copy of the game (`engagement/preview.rs`), so copies
exist. Their cost at this frequency is to be measured (open question 4). The counterfactual's
predicted economic delta is recorded in the ledger and compared with the yields after the switch,
so the valuation itself is checked as a predictor (R4).

Hot paths (a building each turn in every city, a worker's next build) keep field-by-field terms,
read through 5.3's values.

### 5.5 The judgment parameters that remain

Each is named in `valuation.rs`, stated in game terms, and listed here once built (proposed):
- `H_BASE`: the horizon in turns at Normal, scaled by the speed.
- The research rate: beakers against hammers.
- The civic hysteresis: the gain over the anarchy's cost required to switch.
- The reserve turns below which gold's value starts to rise (Phase 4b, gold's function: the
  horizon, on the building and deal scales; `valuation::gold_points`).
- `trade::GOLD_LAST_COIN_X` (4): the price of the last gold an AI gives in a deal before its
  floor, in multiples of its spare gold's price (`trade::gold_give_cost`; docs/AI.md, "Resources
  and gold").
- A lasting food flow where the horizon cannot price it: an improvement's food (Phase 4b, workers)
  is the flat building weight, every turn, at a cap too. Priced by the growths it brings within
  the horizon, or only until today's caps stop the city, it lost a sixth to a third of the
  population over 24 seeds (docs/AI_LOG.md, "Worker food by the growths it brings, or to the
  cap").

Their values after Phase 4a (today's numbers; `valuation.rs`'s module doc has the detail): no
horizon (a flow is priced at a fixed weight; building points count a lasting point a turn ten
times; since Phase 4b's first domain `H_BASE` is 30 turns at Normal, 20 at Quick, read only by
the derived happiness and health, since its second by the derived food, food kept and border
culture, and since the workers by the derived improvement value, `valuation::horizon`); research 9 : 15 against production in building points (a beaker 0.6 of a hammer);
`CIVIC_SWITCH_GAIN` 100 civic points (40 for a Spiritual leader), the anarchy not weighed; reserve
turns the horizon on the building and deal scales (gold rises from the research it frees as the
reserve at the target share falls below the horizon, `valuation::gold_points`, kept on judgment),
none on the civic scale (15/40 on the research share: docs/AI_LOG.md, "Gold by the finance
state").

The decision bars of sections 4.5 and 6 (probabilities) are listed with their layers.

### 5.6 Flavor and probes

They stay decision overrides at named points (section 8), not multipliers on values:
- **A conqueror's drive** (docs/AI.md, "What the AI is") is its war-target generator and its strike
  bar (`campaign::bold_striker`, `BOLD_STRIKE_BAR`).
- **An arcane civilization's casters** are a demand generator.
- **A probe** overrides the same decisions it overrides today. Its rules already read as decisions
  ("no settlers from then on", "never declares war"), which a multiplier cannot express.

### 5.7 Telemetry

`telemetry_intents` (`lib.rs`) already records the goal, the finance state, the war being prepared
and the probe. Add the valuation's derived values when they move by more than a step, so an autopsy
reads why a city built what it built.

## 6. Layer 3a: military placement (`military_alloc.rs`)

### 6.1 Jobs (proposed)

```rust
pub enum JobKind {
    DefendCity(CityId),                      // CityThreat says it is lost at or above the bar
    Besiege(CityId),                         // an operation's target
    Raid { team: TeamId, plot: PlotIdx },    // a raid war's plot (the party's walk)
    Intercept(PlotIdx),                      // a hostile stack in or near our land
    ClearLair(PlotIdx),
    Escort(UnitId),                          // a settler waiting for its escort
    Amphibious(CityId),
    MusterHold { army: ArmyId, city: CityId },
    GarrisonFill(CityId),
}

pub struct MilitaryJob {
    pub kind: JobKind,
    pub plot: PlotIdx,
    /// Survival, commitment or opportunity, then value within the class: a city's value is its
    /// yields over the horizon in section 5's unit, so a rules change to yields reorders it.
    pub class: JobClass,
    pub value: i32,
    /// The bar the job is filled to: a chance from Layer 1 (the city's lost chance under it, the
    /// strike's take chance over it). Not a count of fighters (R3).
    pub bar_permille: i32,
    pub max_turns: i32,
    pub vassal_eligible: bool,
    /// The rules' cap where there is one (`RAID_WAR_SQUADS` for a raid war's party).
    pub max_squads: Option<i32>,
}
```

Jobs come from rule facts only: cities, stacks in sight, wars and raid wars, lairs, waiting
settlers, armies (R2, R5).

### 6.2 Assignment (proposed)

1. **Collect** the jobs and the mobile groups (city guards and garrisons excluded, unless their own
   city is safe and a near one is lost at the survival bar).
2. **Fill jobs in order of class, then value.** For each job, use the two-stage screen of section
   4.7: order eligible groups cheaply first (arrival before `eta`, travel turns, group size), then
   query Layer 1 (`lost_with`, `city_assault` at screening runs) on candidate prefixes until the
   job's bar is met, the candidate cap is reached, or none is left. A Besiege job that cannot reach
   its bar gathers at its rally city and becomes a production demand (section 7). It does not march
   piecemeal.
3. **Continuity.** A group whose saved mission matches a job (`MISSIONAI_ASSAULT`, the raid plot
   tag, the staging plot) is tried first for that job. A named affinity, derived from `Game`, so a
   resumed game decides identically.
4. **Concentration first.** One offensive operation is filled before a second opens. A second opens
   only when the first is filled to its bar and groups are left over. That is a separate change,
   measured on its own (Phase 3c): count first how often groups are left over while an operation is
   full. After two attempts at the war gate, docs/AI.md concluded that the lever is the
   prosecution of the war: sustain local superiority, concentrate faster, pick targets that stay
   takeable ("Known gaps", war conversion).
5. **Defence is triage.** Placement (where a unit must stand now, ranked by Layer 1's urgency) and
   production (what each city trains and keeps over the coming turns) stay separate. One quota for
   both was tried and reverted: "the concept was wrong" (docs/AI_LOG.md, "One garrison quota for
   production and placement").
6. **No turning back on a hunch.** Stacks past gathering are not pulled back for a city in peril
   unless Layer 1 says their arrival changes the outcome. Stacks marching on a barbarian town that
   turned back for cities in peril were tried: "fewer towns taken, no fewer cities lost"
   (docs/AI.md, "Known gaps", Sieges).

### 6.3 Re-entry and saves

The plan is a pure function of `Game`, computed on the first call of a player's turn. On a later
call within the turn, groups still to move execute from their saved missions. A game resumed
mid-turn recomputes the same plan (`tests/save_resume.rs`). See open question 1.

### 6.4 Raid wars

The declaration's rule stays. The failure is the party that never arrives (24 of 40; 14 of the 15
quiet endings). First trace where declared parties stop: is the plot chosen before the declaration
refused once the target's units count as danger, is the party taken by another rule, is it kept out
by `raid_wars::off_limits`? Then fix that point. A declaration from the border was built and dropped
(2026-11-29): 6 raid wars in 64 games.

### 6.5 Vassals

`direct_vassals` reads the same jobs: Defend for a vassal city with `lost_reinforced` at the bar
and a Raid waypoint and raid offense for a raid war's plot. Assault stays as today. This does not
need the allocator: a local change, measured at its firings (Phase 2).

### 6.6 What it can address

In 46 of 124 lost cities the city's owner had more strength outside the city than the captor had
at it, in 19 within 5 plots alone; 32 of the 41 empty cities lost to barbarians had some of their
owner's military within 5 plots (section 1.2). These are candidates, not saves. Which of them a
defend job would have saved is the step-2 count before building: fork a sample and send the
nearby units.
The behaviour half's measures:
- those falls, counted as in section 1.2;
- army-turns at war with no job (a new count, with the reason);
- strikes stepped back and cities razed (the concentration signs docs/AI.md records);
- the probes Rush and Horde, played against the change.

Not `idle@war`: it counts places, not idleness.

### 6.7 How it stays right when the rules change

Jobs come from rule facts; the bars are probabilities from the rules' forecast; city values come
from the rules' yields. A new kind of war or objective adds one job kind, its generator and its
executor (R5).

## 7. Layer 3b: production demands (`production_alloc.rs`)

### 7.1 Demands (proposed)

```rust
pub enum DemandKind {
    Settler,
    Worker,
    WorkBoat { sea_area: AreaId },
    Caravan { home_hint: Option<CityId> },
    /// A place in an army's squads, by the formation row the rules give it.
    ArmyUnit { row: u8, army: Option<ArmyId> },
    /// A unit an operation's forecast says it lacks (siege, caster).
    OperationUnit { op_city: CityId },
    Defender { city: CityId },
    /// Guard-upgrading or defensive building (Palisade, Walls, etc.) for an exposed city.
    FortifyBuilding { city: CityId, building: BuildingType },
    /// Building that unlocks a clearly stronger unit line (Training Yard, Archery Range, etc.).
    EnablerBuilding { city: CityId, building: BuildingType },
    WorldWonder(BuildingType),
    Ritual(ProjectType),
    Hero(UnitType),
    Naval(crate::production::Role),
}

pub struct Demand {
    pub kind: DemandKind,
    /// How many: the demand stops when met (a ladder step returns early whatever is below it).
    pub count: i32,
    /// Economic demands: section 5's value. Military demands carry their class and the estimate
    /// that made them, not a price.
    pub value: Option<i32>,
    pub class: DemandClass,
}
```

### 7.2 Order: today's ladder as demand generators

The refactor half turns `production::decide`'s twelve steps into demand generators in today's
order:
1. a missing or overwhelmed garrison;
2. the first worker;
3. settlers while good sites remain;
4. defenders up to the quota;
5. a mobile force against barbarians near our lands;
6. more workers;
7. heroes;
8. the army target, with the operation's units (`campaign::army_choice`);
9. buildings;
10. casters and missionaries;
11. army quality;
12. a process.

The behaviour half then changes what each generator asks for, one at a time:
- **Survival** (step 1, hard, before anything else): a city whose `lost` is at the survival bar,
  with an `eta` shorter than the time to bring a defender from elsewhere, trains its best
  defender. This holds for governed and directly ruled cities alike.
- **Expansion** (steps 2-3): unchanged in place. Sites are valued by section 5, and their danger
  read from Layer 1.
- **Standing force & fortifications** (steps 4-5):
  - the garrison quota and deterrence (`defense::deterrence`), as bounded counts from estimates;
  - `FortifyBuilding`: a frontier or threatened city whose `CityThreat` (or guard rank under
    border exposure) improves meaningfully with its next guard-upgrading building (`Palisade`,
    `Walls`, etc., via `oracle.lost_with_building`) emits a bounded demand for it—keeping
    section 5 purely economic without dropping Walls back to zero value;
  - `EnablerBuilding`: kept as an explicit bounded demand generator (`production::enabler_building`
    and `governor::unit_building`).
- **Commitments** (step 8): an operation short of its bar (the Gather phase) asks for the units it
  lacks, bounded by that shortfall.
- **Economy** (steps 9-12): pure economic buildings, wonders and processes ranked by section 5's
  value per turn of production.

This answers the draft's complaint that "an earlier step unconditionally starves everything below
it" without reordering: each generator asks for a bounded quantity and stops when it is met.
Reordering a step is a behaviour change of its own. Flavor and probes act at named points (a
Turtle's quota, a Rush's army demand).

### 7.3 Composition from the rules

- **Rows**: a squad has a single `player_squad_places` cap (`cap`) auto-sorted into rows by each
  unit's `engage_row_order`, rather than pre-allocated per-row empty slots. Fill front-row places
  to `(cap + 1) / 2` and the remainder back-row (`2+1` at 3, `3+1` at 4, `3+2` at 5—lifting
  `production::attacker_unit`'s existing rule off `tier <= 1` so it applies at any tier, picking
  back-row units by `best_unit_where` on `engage_row_order[0] != 0`). This fixes the tier-1 back
  row and follows any change to squad caps, formations or rows (R1, R2). The draft's `SquadRecipe`
  percentages are dropped.
- **Siege engines and casters**: from the operation's forecast. Ask which addition raises the take
  chance most. This needs a rules API: the forecast with a unit of a type not yet built (open
  question 5). Until then, `campaign::army_choice` as today.

### 7.4 Matching demands to cities

As in the draft:
- A demand's value over the turns the rules say the city needs, plus 3 (the existing smoothing),
  against the city's best local build.
- A Work Boat goes only to a city on the sea area.
- Elite units go only to a city with the enabling building.
- Governed cities keep `at_choice_point`, so their half-built buildings are not interrupted by
  low-priority fillers.
- Cities with no demand assigned build by section 5's values.
- One writer places orders: `production_alloc` alone calls the order API, for governed and directly
  ruled cities. Counting conflicts within a turn comes first (a new telemetry count).

### 7.5 Where it starts

The largest counted failure: 41 of 71 cities lost to barbarians had no defender at the first
engagement, and 32 of them had some of their owner's military within 5 plots. It is shared with
Layer 3a. For each, count:
- what the city was building;
- whether survival fired;
- how many turns before the fall a raider was in sight;
- what the nearby units were doing (garrisoning another city, in the field, healing).

Then build on Layer 1 (after P1-P4) whichever half the counts point to: the survival bar here, or
`GarrisonFill` and `DefendCity` in 3a.

### 7.6 How it stays right when the rules change

Survival, fortifications and commitments read Layer 1's probabilities. Composition reads the rules'
squad cap, rows and the forecast. Economy reads section 5's derived values. A new building, unit or
project needs no code unless it is a new kind of demand (R5).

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

**Status (2026-12-07; docs/AI_LOG.md, "Extension points for content and probes").** Built as a
refactor in `crates/ffh-ai/src/ext.rs` (docs/AI.md, "Where content and probes enter"): each
point is a `const` slice of function pointers (non-capturing closures adapt a signature), read by
one function of the same name; the generic modules call only the readers. 61 lists: 4 job
generators (`start_turn`, `empire_turn`, `content_turn`: the nine card batches in their old
order, the world rituals, the Lanun and Khazad; `end_turn`), 7 demand generators, 20 decision
overrides (the probes' 15 at the points they used; Raiders' and Aggressive's raid wars,
Tolerant's kept conquests, Spiritual's civic cadence; the cards' free promotion and resource),
10 executors and 20 value terms (chained, as `civs` then `traits`, or summed), plus the probe
intent. An override returns `Override { value, why }`; a fired one is the telemetry decision
`override` (the point as the choice, the reason as the rule), so every answer a probe or a
trait gives is counted at its point (answers when asked, not departures: some equal the
standard value). Every list keeps the order of
the calls it replaced: the games are the same (seeds 1-12 and the four probes on 3 seeds each:
`ffh stats` output and save hashes identical; CPU 0.967 of the base, median per game). Since
(2026-12-10): `DEFENCE_DEMAND` added (8 demand generators, Phase 5b's `fortify::demand`);
`IMPROVEMENT_TERMS` and `SUMMON_FACTOR` removed (18 value terms; 4b's derived worker values, the
buff auras of 2026-12-08).

Not moved, left for the behaviour halves or a later pure move:
- the raiding walk (`traits::raid_spot`, `raid_walk`, `raid_spot_tag`, `raid_set_out`), generic
  code housed in `traits.rs` that `diplomacy::declare_raid` and `raid_wars.rs` call (5 lines);
- the strike bar (`campaign::bold_striker`, from leader data inside `campaign.rs`), named in this
  section as an override; `campaign.rs` is Phase 3b's;
- entity names in generic modules (R2): 142 distinct type strings in 15 generic modules, most in
  `code_effects.rs` (42: the rules' coded building effects), `tech_plan.rs` (34: FfH's
  beelines), `magic.rs` (26), `victory.rs` (15) and `workers.rs` (12); content modules hold 156
  in 36 (docs/ENTITIES.md, "Coverage").

## 9. The turn (`Ai::play_turn`, proposed order)

1. **Sense**: the View, the danger map, Layer 1's city threats, the finance state, the road plan.
2. **Value**: Layer 2's values for the player and its cities.
3. **Empire decisions**: research (`research::choose`), civics, sliders and religion
   (`empire::manage`), diplomacy, offers, crusades, vassals. A war or vassal change rebuilds Sense
   once, as `play_turn` does today.
4. **Allocate**: military placement and vassal directions (3a), production demands (3b).
5. **Execute**: squads sorted for the attacks, the barrage for assigned sieges and defences, each
   group's job (`units::play`).
6. **Post-move**: Muster picks for armies that stayed (`armies::reinforce`), squads sorted for
   defence, the cards' end of turn, end-of-turn spells, `units::finalize`.

Each phase writes only what it owns: missions in 4-5, city orders in 4 (3b) and 6 (Muster),
research and civics in 3.

## 10. Migration (proposed)

### Phase 0: the base and the instruments

- **The base at Quick** (split so telemetry overhead does not distort timing):
  - **Timing & stats (telemetry off)**: 24 seeds (`1-24`), 300 turns, base and change timed back
    to back at low load (`ms_per_turn`, snapshots);
  - **Ledger & autopsy (telemetry on)**: `vital_signs.py` on seeds `1-12` (or `1-24` on multi-core),
    `calibration.py --slice acted`, `autopsy.py`;
  - **Probes**: the four probes (`Rush`, `Horde`, `Turtle`, `Expand`).
- **Fix the scorecard** so the exit criteria below measure what they claim:
  - calibration as reliability tables by tenth, on the acted and declined slices, not one skill
    score;
  - yes/no gates reported as alarms (rate of yes, precision, recall), not by Brier score;
  - city falls crossed by defended, outclassed, and the city owner's strength near and beyond (section
    1.2);
  - the army census with the share that moved, the peace baseline, and raid wars apart;
  - raid wars by whether the party arrived.

### Phase 1: Layer 1

- **1a, refactor**: `oracle.rs` wraps `forecast.rs`, `threat.rs`, `View::peril`,
  `garrison_holds`, `sortie_ok` and the emergency checks.
- **1b, estimators, ledger only**: P1 (the city-attack gap), P2 and P3 (the attack estimate—and
  cheaper directional baseline—on fresh seeds, and their cost).
- **1c, gates**: the gates of 4.5 move one at a time.
- **Exit**:
  - the forecast's reliability table on the diagonal for city strikes and attacks, the near-zero
    bin included, on fresh seeds;
  - the attack estimate validated on fresh seeds, within the turn-time budget;
  - each moved gate at least as precise as the old one at the same alarm rate, and no more cities
    lost at its firings;
  - guardrail flat; Rush and Horde no worse.

### Phase 2: local fixes the review confirmed (independent of the layers)

Each is its own change and measurement:
- the raid party's walk (6.4);
- vassal Defend and Raid waypoints (6.5);
- the back row by formation row at any tier (7.3);
- the civic cliff: the commission saving in the civic's own scale, until 5.4 replaces the term.
  Measured and not kept (AI_LOG, "The civic cliff"): it needs `civic_value`'s commerce-modifier
  term in plain commerce first (it read `Player::commerce_rate`, stored x100), measured on its own.
  Done and kept 2026-12-06 (AI_LOG, "Commerce percentages in plain commerce"). The cliff measured
  again on top of it and not kept (AI_LOG, "Military State without its outright, the commerce term
  fixed"): the Labor civics' XML weights outbid the saving; it waits for 4b. Measured a third time
  on 4b's derived civic values (2026-12-06) and not kept (AI_LOG, "Civics by what they do"): the
  saving is a floor of the civic's worth; without the outright the gold, research and soldiers
  fall at the firings.
- war and peace churn, the wars that end in peace with no city changing hands: counted
  2026-12-07 (AI_LOG, "War and peace churn, counted; the march on"). The march on, kept on
  judgment (the cash-out and the enemy's offer); the declaration with the army far from its
  target, open.

### Phase 3: Layer 3a

- **3a, refactor**: `military::army`'s chain becomes per-job executors;
  `campaign.rs`'s staging stays as the Besiege executor.
- **3b, the allocator**, with one operation.
- **3c, a second operation** when the first is full, measured on its own.
- **Exit**: the measures of 6.6.

### Phase 4: Layer 2

- **4a, refactor**: `valuation.rs` returns today's weights to every caller.
- **4b, derived values**, one domain at a time: buildings, workers, gold's function, then civics by
  hybrid counterfactual. Each judged at its firings. The civic counterfactual's predicted economic
  gains are checked in the ledger against the yields after the switch.
- Civic variety is a symptom, not the criterion.
- `research.rs` is moved last, as its own step (open question 6).

### Phase 5: Layer 3b

- **5a, refactor**: one writer to the order API.
- **5b, demands**, starting from the undefended barbarian falls (7.5), then `FortifyBuilding`
  demands, then composition by rows and the operation's forecast.
- **Exit**:
  - undefended falls to barbarians down;
  - order conflicts within a turn (new count) down;
  - back-row and siege units in the attacker role mix past tier 1;
  - route fill as the route limit grows;
  - guardrail flat, probes no worse.

### Phase 6: optional offline tuning

Once the judgment parameters are few and named (5.5, the bars), an offline harness may tune them
against the probes and the guardrail. Derived values (R6) leave little to tune.

### Order

Phases 0, 1 and 2 can run in parallel. Phase 2 needs none of the layers. Phase 3 needs Phase 1.
Phase 4 needs nothing but its refactor, and its gold function feeds Phase 5. Phase 5 needs Phases 1
and 4.

## 11. Risks

| Risk | How it fails | Mitigation |
|---|---|---|
| An estimator drifts after a rules change | decisions on a stale estimate degrade unseen | bars are probabilities; the ledger is read at each AI work item (R3, R4) |
| The attack estimate's cost | turns slow on large maps | P3 (including a cheap directional baseline) before any decision reads it; two-stage allocator screening (4.7); a budget from Phase 0 |
| Game copies for civics cost too much or miss dynamic effects | valuation slows the turn, pollutes telemetry, or ignores +XP / military civics | telemetry off and citizen reassign on in scratch copy; hybrid term for non-turn-0 effects (5.4); cost measured first (open question 4), field-by-field fallback |
| Pure-economic valuation starves fortifications | Walls and Palisades drop back to score 0 in Step 9 | `FortifyBuilding` and `EnablerBuilding` live as explicit Layer 3b demands (7.2) |
| Oscillation | jobs or builds flip between turns | continuity from saved missions; named hysteresis; `at_choice_point` |
| Concentration lost | the allocator spreads stacks thin | one operation first; a second only when the first is full, measured apart |
| Flavor flattened | civilizations play alike | flavor and probes stay overrides at named points; docs/ENTITIES.md and per-civilization telemetry watched |
| Building ahead of the failures | layers with nothing counted behind them | behaviour halves start from a counted failure (2.4); otherwise only the refactor |

## 12. Open questions (for the owner)

1. **State across turns** (open; leaning: derive from `Game`). Continuity for jobs rides on saved
   missions and tags (`MISSIONAI_ASSAULT`, the raid plot tag, war plans), which keeps the save
   format untouched. If several concurrent operations still oscillate (Phase 3c), would a small
   saved per-player plan in `ffh-core` be acceptable?
2. **Phase order** (proposed: section 10, "Order"). Layer 1 first because placement and production
   read it; the local fixes alongside. Confirm, or bring the valuation forward?
3. **Turn-time budget** (decided by the owner, 2026-12-06: the proposed budget below, with its 10% rule). docs/AI.md records about 24 ms a turn (October, small map, Normal,
   another machine). One run on 2026-12-05 (seed 4, standard map, Quick, telemetry off) took 123 ms.
   These are not comparable. Phase 0 times the base (telemetry off); the budget for Layer 1 and the
   attack estimate is then set against it.

   **Decided** (proposed 2026-12-06 from Phase 0's timing base; adopted by the owner the same day). The 123 ms and the
   24 ms measure different things: one wall-clock game on a loaded host against four games in
   parallel on a quiet one, at different speeds. The base now, in CPU time on this host (Quick,
   telemetry off, the whole turn; the AI controller is 80-90% of it):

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
   937 and 738 ms a turn. The last two columns are one session, base and change of a seed back to back
   (docs/PERF.md, "Done (December 2026): the turn-time budget").

   The rule that goes with it: a change that raises the games' CPU by more than 10% (median of the
   per-seed ratios over seeds 1-24, base and change back to back) brings its bound in the same
   change, or says why not. Layer 1's estimates and the attack estimate fit inside these figures,
   not on top of them: at 97 ms the Standard budget leaves 3% of room, so they pay for
   themselves (the forecasts below are where) or the owner sets a larger budget. (At 69.7 ms, on
   2026-12-07, it leaves 30%.) The battle forecasts of every kind now take about 40% of a game's time
   (instrumented, seeds 1-12), so they are the first place to look for room. The worst turns are
   the forecasts' too: on the 11-civ Huge map the base's slowest turn took 118 s and 10.5 s after
   the bound. The browser client (WebAssembly) is not measured here and needs its own margin.
4. **Copies of the game for civic and religion choices** (open). Acceptable at their cost (every 10
   turns, a copy per candidate), once measured?
5. **A rules API: the forecast with a unit of a type not yet built** (open). Composition (7.3) needs
   it. It would play the imagined unit in the preview's scratch copy, as summons are played.
6. **`research.rs` on the valuation** (leaning: last, as its own measured step).
   `research::LAND_WEIGHT` was just measured (2026-12-05).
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
