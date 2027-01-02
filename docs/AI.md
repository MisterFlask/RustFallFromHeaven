# AI design (ffh-ai)

`docs/AI_LOG.md` records earlier AI changes that did not hold, why, and what that implied. How an
AI change is made and checked is specified below ("AI changes", rewritten 2026-11-10): the work
starts from failures counted in played games, an estimate is checked as a predictor before a
behaviour is built on it, a behaviour is judged where it fired, and the standard AI's win rate
against copies of itself decides nothing. Rules changes give the AI something reasonable without
a gate. The measurements recorded in this file were made under the rules and the process of
their time. `docs/ENTITIES.md` inventories, entity by entity, how far this AI uses every unit,
building and spell, and the gaps that recur.

**It plays the way an expert human would** (the owner's decision, 2026-10-21; "What the AI is"
below), and it is an opponent for a human: what counts is how it stands against a player who
does what it does not. Against the C++ AI port it won on culture and runaways while fielding
less than half the military and losing 12 cities a game to 7 (docs/CPPAI.md): its thin armies
are safe only among copies of itself.

**Probes** (the owner's decision, 2026-11-10; docs/PROBES.md): variants that
go all in on one strategy, to find overpowered and underpowered strategies and to give the
standard AI opponents unlike itself. Rush, Horde, Turtle and Expand are built (docs/PROBES.md).

## AI changes (principles and measurement loop)

Rewritten 2026-11-10 (the owner's decision), from what the earlier rounds showed (docs/AI_LOG.md):
ideas were built before anyone counted how often their situation arises, single switches were
judged by a win rate that could not see them, rules were written where an estimate was missing,
and the AI was only ever measured against itself.

### What the AI is

- **The AI plays the way an expert human would** (the owner's decision, 2026-10-21). In broad
  strokes its strategy and tactics are the ones a strong player would conceptualize and could
  explain: settle good land while it is free, defend what it holds, fight when it has the edge and
  make peace when it does not, use every tool its civilization has, give up independence only when
  beaten in a war. Flavor and fun override this where a rule below says so.
- **It is an opponent for a human.** What matters is how it stands against a player who does
  what it does not: masses an army, rushes, turtles. A result that holds only among copies of
  itself (a defender is cheaper to rebuild than to keep, when no neighbour has an army) is a fact
  about those opponents, not about the game.
- **Civilizations use their unique mechanics** (the owner's decision, 2026-10-20): a
  civilization's own units, spells and abilities are part of how it plays, so its AI uses them
  whether or not they directly benefit it.
- **Conquest and domination are a flavor drive** (the owner's decision, 2026-10-21): the Clan of
  Embers, the Doviello, the Bannor, and any other canonically warlike civilization (until 2026-12-31 also
  every leader with `TRAIT_AGGRESSIVE`, by the owner's decision no longer) play with an expansion drive, not a victory goal pursued once in reach:
  they keep looking for the easiest way to grow -- a settler site or a weaker nearby civ's
  cities -- and take it, again and again, whether or not it raises their win rate ("Victory
  pursuit" below).
- **A civilization becomes a vassal only by losing a war** (the owner's decision, 2026-12-31, replacing that of
  2026-10-21 that one hopelessly behind asked a stronger neighbour for protection). One whose capital an enemy
  holds long enough must capitulate when asked ("Vassal states" below). In peace it neither asks nor agrees, however
  far behind: a vassal cannot win.
- **The AI prepares a lifeboat of its own when one is within reach** (the owner's decision,
  2026-12-14, replacing that of 2026-10-21 that it pursue neither the Tower nor the Altar: they
  were solitaire victories then, and are lifeboat wonders since 2026-12-06): the Tower of
  Mastery, the Altar of the Luonnotar, the most cultured city ("Victory pursuit" below). Once
  the counter reaches 100 it fights for the lifeboats as before ("The Armageddon ending").
- AI timing and AI-only restrictions belong in `ffh-ai`, not in the rules (docs/AI_ONLY_RULES.md
  lists the rules' remaining AI-only branches, each group moved by its own decision).

### How AI changes are checked

- **A rules change** (a new system, a changed rule) is not gated on the AI at all: make the AI do
  something with it that seems reasonably likely to be effective, ad hoc and unprincipled if need
  be, and move on.
- **An AI change is never kept or dropped on the standard AI's win rate or share against copies
  of itself.** That number is zero-sum, noisy at any affordable sample, and falls when every
  civilization conquers better. Do not measure it to decide.
- **When the numbers cannot decide, judgment does** (the owner's decision, 2026-12-07). An AI
  change that is conceptually right (it does what an expert would, on a sound estimate or a
  fixed bug) but cannot be shown to improve results measurably is kept, not reverted, with a
  note in docs/AI_LOG.md saying it was kept on judgment and what the measurements showed, so it
  can be debugged and fixed later. A change that makes results massively worse (the guardrail
  or its firings far off the base) is debugged before it is kept or dropped: find the cause
  (step 5), do not revert on the number alone.

**The baseline is Quick speed** (the default game speed since 2026-12-04; docs/PORTING.md):
measure at the default unless the change is about speed. Turn counts and results in this file and
docs/AI_LOG.md from before that date are at Normal speed (690 turns; Quick is 480 with growth,
production and research at 67%): compare a new measurement with an old one only after re-running
the base at Quick.

An AI-specific change goes through this loop, in this order; stop at the first step that fails.

1. **Start from games, not from an idea.** The work list is what goes wrong in played games,
   counted: every city lost, civilization eliminated, army that stood idle, caster that never
   cast, attributed to a cause (telemetry, `review_game.py`, traces) and ranked by how often it
   happens times what it costs. "An expert would do X" picks the fix for a counted failure; it is
   not a reason to build X.
2. **Count the firings before building.** A throwaway trace line for the situation (not the
   behaviour) over a few dozen games: how often, on which turn, for whom. A situation that arises
   in a few games, or after the game is decided, is dropped here.
3. **Estimate first, and check the estimate against what happened.** A behaviour that depends on
   a prediction (the city falls, the line can be cut, the stack wins, raiders will come) gets the
   estimator built and measured as a predictor first: predicted against observed over many games.
   Build the decision only on an estimator that is right. Prefer an estimator that runs the
   rules' own code (`combat_sim` / `engage_preview`) to thresholds and weights: it stays right
   when the rules change.
4. **Judge the behaviour where it fired.** Did it do what it was meant to there: the city held,
   the stack took its city with fewer losses, the caster lived. Use forks of the game just before
   a firing (`tools/ai-branch.sh`), traces and counts over many games. One fork is an anecdote:
   judge on many firings, and on what the units and cities did, not on the score.
5. **Follow the chain before judging the first link.** The AI's heuristics cover for each other:
   fixing one often exposes the deficiency it was hiding (the reckless attacks were keeping
   raiders off the cities). When a sound fix costs something elsewhere, find what it exposed, fix
   that too, and judge the package. Revert only when the idea itself was wrong or the chain is not
   worth following; say which in docs/AI_LOG.md.
6. **Guardrail, not verdict.** Before keeping a package, one wide run against the base
   (`tools/agents/ab.sh`) to see that nothing broad broke: military at turn 100, cities lost to
   barbarians and to civilizations, eliminations, research. A clear break is a link in the chain
   (step 5); a flat result is a pass.
7. **Play it against something that is not itself.** Where the change concerns war, defense or
   force building, the opponents that matter are the probes (docs/PROBES.md), not six copies of
   the same build. For a general behaviour, also give the change to one player against opponents
   without it (`civ_ab.py --civ all --new-env FFH_AI_<NAME>_ONLY={civ}`) and read what happened
   to that player's cities and armies, not its win rate.

The instruments for these steps, the current baseline and the work list it gives are in
"The improvement scheme" below: the autopsy (step 1, docs/AUTOPSY.md), the prediction ledger
(step 3, docs/CALIBRATION.md), fork rollouts (step 4, `tools/ai-branch.sh --rolls`), the probes
(step 7, docs/PROBES.md).

`docs/AI_LOG.md` records attempts worth remembering and what their games showed: read the entries
for an area before working in it.

## Core requirements

The C++ AI (CvPlayerAI/CvCityAI/CvUnitAI/CvTeamAI, ~60k lines, plus the Python AI hooks
in CvGameUtils.py such as `AI_chooseTech`/`AI_chooseProduction`) is not ported. It is the
main cause of FFH2's late-game turn times (per-unit re-evaluation of every plot, repeated A*
searches, Python callbacks). `ffh-ai` is a new design with two hard requirements -- legal play
and determinism -- and a standing cost preference:

- **Legal play only.** It acts through the same rules APIs a human would: missions pushed on
  selection groups (`group_push_mission`), city orders (`city_push_order`, all through
  `production_alloc.rs`: "Cities", "Who writes city orders"), research
  (`player_push_research`), civics/religion/sliders, deals (`implement_deal`), spells
  (`unit_cast`), upgrades/promotions, scrapping. The rules decide what is allowed; a rules
  bug is reported, never worked around in the AI.
- **Cost is a deferred concern, not a hard gate.** Prefer cheap shapes -- a few bounded floods
  per group, one real path for the chosen target, no per-unit full-map scans -- but do not reject
  a feature on cost alone: richer deterministic computation is allowed, and optimized only once a
  benchmark shows a real problem at the scale the game reaches. An optimization may change play
  (docs/PERF.md, rule 1). Determinism below is still hard.
- **Deterministic.** Decisions are pure functions of the game state. The AI never draws from
  the game RNG (its "random" war rolls hash the turn and player), never iterates a
  HashMap/HashSet, never reads the clock. Its only memory outside `Game` is a shortcut a fresh
  controller rebuilds identically: the site cache lives for one `update()` call (saves happen
  between updates), and "already played this turn" is also derived from the game state (the
  rules call again within a turn only while some unit is moving, i.e. has spent moves). So a
  game saved and resumed with a new controller plays on exactly (`tests/save_resume.rs`).

## Fog of war

The owner's decisions (2026-10-24): the AI **sees units through fog of war, for its defense and
for its attacks, never through stealth** (attacks too: conflict is much of what makes the game
fun). Unrevealed land stays unknown. Honest inference about unseen
units would need a memory of what was last seen (saved per-team state, decay, scouting to
refresh it); the C++ AI never had one either -- `CvPlayerAI::AI_getPlotDanger`,
`CvPlot::getNumVisibleEnemyDefenders` and `AI_findTargetCity` read through fog and skip only
units whose invisibility type hides them (`CvUnit::isInvisible`).

- **Threats to us: fog included** (`view::known_threat`, once switch `FOG_SIGHT`; "once switch"
  here and below names a measurement switch since removed, its behaviour kept; `switches.rs` holds
  the current ones): the danger map (`View::danger`: settler and escort risk, workers fleeing, healing, explorers, casters,
  assembly plots), a city's local threat (`production::local_threat`: cities in peril,
  emergency defenders, the garrison quota, settlers held at home, units kept from disbanding; without
  the guards of a running seal, who never leave its site, `Game::doom_unit_guards`),
  barbarians and civ enemies near a city (`production::barbarians_near`, `oracle::civ_enemy_near`),
  sorties (`oracle::sortie_ok`) and the enemy's forces near our cities when weighing peace
  (`diplomacy::front_forces`). FfH's hidden units (the Hidden and Invisible promotions,
  assassins) stay hidden, from the values of our spells and the cards' counts of enemy units too
  (`view::known_unit`); only the rules' word that a cast would start a war (`casting::unplanned_war`)
  holds one back for a unit we do not see: stealth is how those units and
  civilizations play.
- **What we attack: fog included** (`view::sees_units`, once switch `FOG_ATTACK`): a city's garrison
  on any revealed plot (`combat_sim::visible_defenders`, the siege and amphibious planners, the
  war gate's `diplomacy::city_best_defense`), hunting targets (`military::find_targets`),
  opportune and empty-city captures (`military::opportune`, once switch `CAPTURE`); stealthed units left
  out. (With the switch off, as measured below, only what was visible counted, and the war gate
  assumed in the fog the best defender the owner could train; that path was removed with the
  switch, 2026-11-10.) The pathing checks (`plot_is_visible_enemy_unit_for_unit`) are the rules' and unchanged.

Map knowledge is unchanged: city sites, paths and exploration use revealed plots only.

Measured (6 civs, standard map, 300 turns). Development seeds 1-24 against master `77495f2`:
legacy +4.8%, research +7.7%, land +4.7% (|t| <= 1.5), wars declared -55% (t -4.4),
eliminations -54% (t -2.1). Fresh seeds 6101-6148, one binary, each against both switches off
(paired t):

| | `FOG_SIGHT` only | honest attacks only | both |
|---|---|---|---|
| legacy score | +3.3% (1.4) | +4.0% (2.7) | +7.3% (3.3) |
| research | +5.5% (1.4) | +9.7% (3.0) | +12.1% (2.9) |
| techs | +1.1% (0.4) | +3.3% (2.2) | +5.7% (2.3) |
| cities / land | +2.9% / +2.5% | +0.1% / +2.8% | +4.8% / +4.6% (2.0) |
| power | +7.9% (1.8) | +0.9% (0.2) | +6.6% (1.7) |
| civ cities captured | +28% (2.1) | -21% (-1.6) | -11% (-0.7) |
| wars declared | +15% (1.5) | -52% (-6.1) | -48% (-4.6) |

Seeing threats in the fog makes civs safer and their wars more effective; the honest war gate
halves the wars (the fogged estimate, the best defender the owner can train, is pessimistic:
real garrisons lag the tech) while captures fall far less, and the economy gains. That table
measured the first version, where attacks used only what was visible (then switch
`FOG_HONEST`); the owner chose attacks through fog instead, for the conflict.

`FOG_ATTACK` (fresh seeds 6201-6248, one binary, on against off, paired t): wars declared +105%
(5.1), civ cities captured +84% (3.2) -- the extra wars take cities --, civ cities lost to
barbarians -26% (-1.4), military +5% (1.4); legacy -2.8% (-1.4), research -5.3% (-1.4), techs
-3.3% (-1.6): war costs some economy. Against master before any fog change (`77495f2`, seeds
1-24), both switches on: legacy +0.5%, research +2.9%, captures +13%, wars -13% (all |t| < 1.3).

## Where the rules call the AI

`Ai` implements `ffh_core::Controller`; the rules call it where the C++ calls the AI:

| C++ | Controller | Module |
|---|---|---|
| `CvPlayerAI::AI_unitUpdate` (from `CvGame::updateMoves`) | `play_turn` | `lib.rs` |
| `CvCityAI::AI_chooseProduction` (from `CvCity::doProduction`) | `choose_production` | `production.rs` |
| `CvPlayerAI::AI_chooseResearch` / `AI_chooseFreeTech` | `choose_research` | `research.rs`, `tech_plan.rs` |
| `CvPlayerAI::AI_conquerCity` | `raze_conquered_city` | `diplomacy.rs` |
| `CvPlayerAI::AI_considerOffer` | `consider_offer` (`judge_offer`: the same answer with its margin or rule, for the trade screen; `trade::item_value` per item; a demand is paid up to `max_extorted`, a demand that costs nothing granted; what it gives of a city, a civic, a religion, an embargo or peace with a third party costs its price, `prices::give_price`, or is refused) | `diplomacy.rs`, `prices.rs` |
| `CvPlayerAI::AI_doDiplo` (review of deals) | `reconsider_deals`, `keep_deal`: from 20 turns, a deal with a human it would no longer make is cancelled (with an AI, on a trade denial) | `diplomacy.rs` |
| `CvPlayerAI::AI_chooseEvent` | `choose_event` | `events.rs` |
| `CvTeamAI::AI_chooseElection` / `CvPlayerAI::AI_diploVote` | `choose_election` / `diplo_vote` | `council.rs` |
| captured/gifted units | defaults in `controller.rs` | -- |
| `CvCityAI::AI_assignWorkingPlots` (citizens) | `Game::city_assign_working_plots` | `ffh-core/src/governor.rs` |

`CvPlayerAI::AI_foundValue` (and its bonus valuation) is ported faithfully into the rules
(`ffh-core/src/found_value.rs`) because starting plots and barbarian cities depend on it; the AI
reuses it to score city sites. The rules also keep the C++ team AI counters (war/peace
counters, war success, war plans) that the diplomacy below reads.

## Where content and probes enter (`ext.rs`)

Content -- the civilizations (`civs/`), the leader traits (`traits.rs`), the card content
(`cards_*.rs`), the world spells and rituals (`world_spells.rs`, `world_rituals.rs`,
`lanun_khazad.rs`, `sea_ice.rs`) -- and the probes (`probes.rs`) enter the generic AI only
through `crates/ffh-ai/src/ext.rs` (docs/AI_ARCHITECTURE.md, section 8; since 2026-12-07). Each
extension point is a list of functions read by one function there; the generic modules call the
readers, never a content or probe module, and content keeps its names (units, techs,
civilizations, traits) inside its own module. The card modules outlived the great-person deck, which
was scrapped on 2026-12-17: the persistent cards are now True Wonders that barbarian strongholds hold
(docs/CARDS.md, section 1), and no player holds a card. The modules that serve such a wonder or its
units still act once we own it; the lists that served held cards (`research_needs`, `great_person`,
`own_spell`) are empty, and the entries for the exiled cards (docs/EXILED_CARDS.md) never fire. Five
kinds:

| Kind | Points | Read where |
|---|---|---|
| Job generators | `start_turn` (the Khazad's tunnels), `empire_turn` (civilizations, traits), `content_turn` (the card batches, the world rituals, the Lanun and Khazad), `end_turn` (cards; Break ice near our cities, `sea_ice.rs`) | the phases of `play_turn` below |
| Demand generators | `city_demand`, `army_demand`, `defence_demand` (the fortification demand), `city_locked`, `tech_goals`, `arcane_path`, `summon_spheres`, `research_needs` | `production::decide`, `governor::decide`, `expansion.rs`, `tech_plan.rs`, `research.rs` |
| Decision overrides | `garrison_quota`, `keeps_garrison`, `skips_second_defender`, `settlers_allowed`, `settler_limits`, `site_min_value`, `empire_cities`, `small_army`, `military_build`, `keeps_army`, `research`, `peace`, `accept_peace`, `declares_wars`, `war` (the probes); `keeps_conquests`, `civic_cadence` (traits); `free_promotion`, `free_bonus` (cards); `intents` (the probe a player plays, telemetry only) | at the named decision |
| Executors | `group`, `sea_worker`, `great_person`, `keeps_job`, `may_cast`, `own_spell`, `own_unit` | `units.rs`, `workers.rs`, `military.rs`, `casting.rs`, `magic.rs`, `mana.rs` |
| Value terms | chained: building, civic, tech, promotion, spell, site, node, bonus trade, religion stickiness, upgrade reserve; summed: building terms, processes, the gold floor and target, extra settlers, the war bar's attack bonus, peace summons; build values (a content improvement's value in place of the generic one) | the generic value it adjusts |

A decision override returns `Override { value, why }`: the value put in place of the standard
one and its reason. Each time a point is asked and an entry answers, telemetry records the
decision `override` (the point as the choice, the reason as the rule: `probe_rush`, `raiders`,
`spiritual`, `card_economy`, ...; docs/TELEMETRY.md). That counts answers, not departures: an
answer can equal the standard value.
A new system adds its entries to these lists, not conditionals to the central modules (R5). Each
list keeps the order the calls had before, so the move played the same games (docs/AI_LOG.md,
"Extension points for content and probes"). Not yet moved: the conqueror's strike bar
(`campaign::bold_striker`, a leader-data drive inside `campaign.rs`). Trait and civilization
play still keyed on names inside generic modules is not behind a point either: Agnostic and
Barbarian in `tech_plan.rs`, Adaptive in `events.rs`, `ignore_food` (Fallow) wherever
food or health is weighed, the civilizations
in `campaign.rs`, among the 142 names docs/ENTITIES.md ("Coverage") counts; and
`production::enabler_building` asks `civs::unit_facility` directly (the Calabim's Governor's Manor,
the Vampire's building, and the Grigori's Infirmary, the Medic's). The
"only through `ext.rs`" above holds for the content modules' own logic, not yet for these.

## A turn (`play_turn`)

`units::play` can be called more than once a turn; the empire's steps run on the first call only
(`Ai::first_call`: also for a unit that began its turn a move short, under a Blizzard or in an enemy's
Forest Paths; until 2027-01-01 such a unit made the AI skip its empire turn).
Before them come the Khazad's tunnels (`ext::start_turn`) and, during the Armageddon ending, the
razing of our own cities it asks for (`ending::raze_own`). A crusade's Host plays only
`crusade::host_turn`; barbarians play only the view, units and end-of-turn steps.

1. **Empire** (`empire.rs`): research when the queue is empty (a broke empire first
   researches its way out, see Finance; the victory goal's techs beeline, see Victory pursuit);
   civics every 10 turns when the summed gain in civic value exceeds a twentieth of the
   empire's output, at most 100 (`empire::switch_gain`; the full difference, also between two civics worth less than
   nothing, as Despotism and God King), once the anarchy's turns at the empire's output are paid over
   three horizons, about as long as a civic is held (`empire::anarchy_cost`; a civic whose own gain does not pay for the turns it adds is
   left out); sooner under a
   structural deficit (a Spiritual leader every 2 turns at two fifths of it, see "Leader traits"; one adopted in
   a deal is kept while the deal's timer runs, `ai_civic_timer`, as is a religion);
   state religion (`empire::religion`, "The state religion"), the first at once, then every 5 turns; the culture slider while we bid for the most cultured city
   (`victory::culture_slider`, 20 or 40%, see Victory pursuit), then the highest research slider
   that keeps the treasury from running dry; units it cannot pay for go by More Naval AI's rule (see
   Finance, "Unit support"): at peace, while costs take more than 60% of the commerce, the military
   unit of least value (field units outside our borders first, city defenders last, never one with
   experience); idle workers beyond the need while support holds research below its target. Last,
   `empire::hurry` buys production where a civic, or the city's rushing perk, allows it: a threatened city's fighter, a settler
   or worker, a tier-2+ unit of a rush at war while one more unit's upkeep is affordable; with gold left above three times
   the reserve, anything within 4 turns of done. With population (Slavery) once the last anger has
   passed, at least 3 citizens left (`empire::citizens_to_spend`): at the happy cap one, or as many as
   are angry; up to 3 for a defender where the threat overwhelms the garrison.
2. **Emergency production** (`production::emergency`): a city whose visible threat exceeds
   its garrison (`oracle::garrison_endangered`) switches to a defender (the rules keep the
   hammers); a capital or a city near barbarians that has only one defender after turn 30 puts a
   second one first. Either switch
   happens only when `decide` would then put a fighter first (once switch `EMERGENCY_DECIDE`): the two
   rules disagreed for a city whose garrison `decide` finds full (`needed + 2` defenders), which was
   switched every turn and re-chose a building, often another one -- an Illian city under a threat
   three times its defense alternated a Courthouse and an Elder Council 21 times in 30 turns, now it
   builds the Courthouse. Whether a full garrison should still grow under such a threat is a
   question for `decide`'s rule: the directly ruled city's ladder keeps the cap; a governed city's
   governor has none since 2026-12-05 (docs/AI_LOG.md, "The governor's yield to defense"). Since
   2026-12-07 a switch also happens when `decide` puts the guards' upgrade before its soldier
   (the fortification demand, "Cities"), and a city that does not switch is asked the demand alone:
   if it fires, the upgrade goes in front of the build under way, which stays queued
   (`fortify_switch`). Measured with the contact fix ("Generic gaps"), every AI with both
   against every AI without (`EMERGENCY_DECIDE`, `CONTACT`): legacy at turns 300 / 400 1080 / 1585
   -> 1076 / 1598 (seeds 1-32) and 1090 / 1605 -> 1084 / 1609 (fresh 44001-44048); peace treaties
   437 -> 395 and 569 -> 538 (no deals with a Crusader or a player that cannot be contacted),
   eliminations 35 -> 39 and 59 -> 55: neutral, as a bug fix should be. Then, while the
   empire cannot research at its target share, cities re-decide long builds for the economy
   building they need (`production::trouble_rebuild`, see Finance), and a top city finishing a
   world wonder at peace emphasizes production (`production::wonder_emphasis`, see Citizens).
   `expansion::prepare_escorts` then queues the escorts of settlers about to finish.
3. **Diplomacy** (`diplomacy.rs`), see below: deals reviewed, the treaties and wars, offers to human
   players (`offers.rs`), a crusade's cities handed over and its loans asked for (`crusade.rs`),
   vassals formed of our own cities (`vassals::form_own`).
4. **View** (`view.rs`): enemies, a *danger map* (each visible enemy unit's attack power
   added to the plots it can reach next turn; animals only on unowned plots since they cannot
   enter owned land; a ship only on water, canals and raised bridges, unless its class sends a
   spell ashore, the Arcane Barge; a seal's guards only on their site; city garrisons ignored), field-army targets, cities in peril, the road
   plan, escort requests. O(enemy units x reach^2 + our cities). Built after diplomacy, since
   war declarations change it; steps 1-3 read only its header (`View::header`: who we are at
   war with), so the turn analyses it once (`View::analyze`).
   With the view: vassals' mandates (`vassals::direct_vassals`), the civilizations' and traits' own
   turn (`ext::empire_turn`), the governors (`governor::turn`), the garrisons and main armies'
   targets (`armies::prepare`), the content turn, outposts, caravans, then the operation
   (`campaign::plan`), the military jobs (`military_alloc::plan`: the relief of besieged cities, then
   the alarm; see "Field armies"), barrages (`casting::barrage`) and the sorting of squads of one
   (`squads.rs`, again after the units have moved). `armies::reinforce` musters after the units, and
   `armies::to_garrisons` then puts the stacks in our cities into their garrisons for the night
   (`armies::from_garrisons` makes them armies again first thing in the turn; "Armies").
5. **Units** (`units.rs`): promotions and upgrades first, for every unit but the city guards, which
   the rules keep up to date. A land fighter picks its two career promotions (docs/PROMOTIONS.md),
   each the best of the options offered: its match to the unit's stats, few copies already
   on its plot, a third of the spell value of the sphere it opens, and a small fixed variety by
   unit. An upgrade needs the gold left after it to stay above a reserve, twice as much for a unit
   that is neither a defender nor a school caster, on top of the gold floor (`ext::gold_floor`, once,
   as in a hurry and the Paymaster's reserves); the unit takes the strongest of those that leave it
   (`units::upkeep`). The gold of a spell that converts its caster (Drown, the Doviello's upgrades)
   counts nothing while it leaves the same reserve (`casting::gold_price`). (Promotions for every unit: once switch
   `PROMOTE_ALL`, as C++ `AI_doTurnUnitsPost` promotes every unit; before it only a group's head,
   before it acted, and units that get no orders, so a unit inside a marching stack waited for its
   promotions until a strike took it out of the stack; measured on fresh seeds 9501-9540 against
   the same binary with it off: unspent promotions 0.27 -> 0.10 per player and 50-turn
   checkpoint, every game changed, win rate 16.7% on both sides, share@end +29 (t 0.30), players
   alive at the end 0.85 -> 0.80 (per player -0.04, t -1.6; eliminations 37 -> 48, cities the
   barbarians took 156 -> 162)), then every group that needs orders gets one decision by its head
   unit's role (`Unit::ai_type`, set when the city trains it):
   - **settlers** (`expansion.rs`, see "Settlers and escorts" below) go with an escort to the
     best reachable site whose danger the escort covers; the first city is founded in place
     unless a clearly better site is reachable this turn; with no site left on its landmass a
     settler goes overseas (see Naval);
   - **workers** (`workers.rs`), see below;
   - **garrisons** fill each city's quota (the rival civilizations near the city included, see
     "City defense against rival civilizations"); one beyond it attacks out of its city only while
     our strength there is 175% of the enemy's within two plots;
   - **field armies** (`military.rs`), see below;
   - **explorers** reveal the nearest unknown area and goody huts they have a way to, one turn at a
     time, first those with a way over plots no enemy they see can reach (`units::safe_goal`: the best
     within 8 turns, else within 24, counted along that way, each turn ending nearer it; from a
     plot we know only land in sight of it counts as unknown), else as near
     the best goal as is safe (a multi-turn move gets no orders until it ends, and explorers
     walked on into the animals their first steps revealed; and until 2026-12-27 a goal behind a
     barbarian city's units kept them standing in front of it for dozens of turns); with nothing safe in reach while a
     fifth of the home landmass is unknown (before turn 150), or while a raid war closes land to them, they
     wait in a city, then join the army (joining at once had production train another explorer). A human's
     explorers set to explore follow the same routine (`automation::explore`), but go to no plot where an
     enemy stands or can strike, stay automated with nothing to explore, and leave each other's goals
     alone (the goal is kept as the group's `MISSIONAI_EXPLORE` plot, saved with the game);
   - **great people**: a Great Prophet first builds the next stage of the Altar of the Luonnotar when
     the Altar is our lifeboat (`victory::altar_work`), then `victory::great_work` spends one on the
     goal (see Victory pursuit); then they build a shrine they can construct in a holy city of ours
     (a gold a turn for every city in the world with the religion, culture, a free mana: Great
     Prophets, and the Bard's, Sage's and Merchant's shrines), Great Engineers rush a wonder one of
     our cities is building when two thirds of the rush go into it; otherwise they walk to the
     capital and discover, join as specialists or start a golden age there, or do so where they
     stand when the rules find no way to it now (they join a lesser city only when danger is not
     the reason). For the Altar, a shrine, or a wonder they take the best city they have a way to
     (`units::first_with_a_way`);
   - **Supplies** (`units::supplies`) go to put up the building with the most hammers they can
     construct in a city of ours within 20 turns, of the cities they have a way to, and wait when
     there is none;
   - **animals** standing in a city of ours whose garrison can spare them become its cage once the
     units have moved, at peace with no war in preparation, one a city and turn
     (`units::cage_beasts`);
   - **missionaries** go to our cities without the state religion, and, once the shrine of our
     state religion stands, to foreign cities whose borders are open to us (cities without a
     religion first; see Diplomacy, "Missionaries abroad"), the best they have a way to
     (`units::first_with_a_way`), none to a city another is on his way to with the same religion
     (`units::spreads`); **casters** go with the
     stack nearest an operation's target, to the units their blessings are for, the cities
     their city spells are for or the land they terraform (`magic::caster_target`), else each to
     a city to watch, by its threat and size, less for the casters already there or on their way
     (`casters::watch_city`); barbarians and animals attack what they can beat,
     else roam (a barbarian band, two or more barbarian land fighters in one group, judges its
     attacks and its hunt targets on the rules' battle forecast of its squad, not on its head's
     duel odds, and attacks a city once a turn while the forecast's trade favours it; barbarian raiders on one plot muster into one band while they fit in a squad,
     and in a barbarian city a band short of the turn's band size waits there for more:
     docs/BARBARIANS.md; a barbarian standing on the Godslayer holds it: the four Greater
     Werewolves of the Armageddon card The Blade Returns, docs/CARDS.md, which leave
     it lying, `casting::leaves_lying`; barbarians pick up any other item at the end of a turn on
     its plot, but for the Infernal Grimoire, and move on); a
     barbarian garrison (`UNITAI_CITY_DEFENSE`) standing on a lair holds it and never leaves it,
     neither for a barbarian city that wants a defender nor to attack a neighbour: a start den's
     pack (docs/MAPGEN.md, "Start dens") and a Goblin Fort's archer, which therefore stays at its
     fort once barbarian cities exist (before, it marched to one); a barbarian city's
     city-defence units (`UNITAI_CITY_DEFENSE`: a True Wonder stronghold's founding garrison) hold
     their city the same way; other barbarian garrisons go
     to the barbarian city that needs a defender, else hold;
     **ships** see Naval. Units aboard a ship get no orders (the ship lands them).
     Any group still idle is skipped so the turn always ends.
6. **End-of-turn spells** (`casting.rs`): FfH's own AI casts spells at the end of every turn
   (`CvGame::updateMoves`, "BETTER AI (Spellcasting end of turn)"): `CvUnit::chooseSpell`, then
   buffs and summons, ported term by term with this AI's values. Every civilization but the
   barbarians chooses by what each spell does instead (`magic.rs`, see "Spellcasting" below),
   which also casts before our stacks attack (`campaign::strike`, `military::assault`).

## Cities

**Production** (`production.rs`): `production::decide` is a priority list, evaluated when a
city's queue empties (a process at the head is re-decided every turn, so a city is idle only where no
building is left, no process is known, and the treasury cannot carry another soldier: `fallback`).
It runs as written in a city we rule by hand: every city under Despotism or God King. Under any
other government a governor picks the city's own builds and this ladder gives only the empire
orders ("Governors" below). A barbarian city uses FfH's own list, except that a stronghold holding
a True Wonder trains only its garrison back to its founding staff (`production::stronghold`).

1. no defender, or a garrison overwhelmed by the visible threat -> best defender (or the guards'
   upgrade first where the forecasts say it holds better: the fortification demand below);
2. the first worker once there is something to improve; a transport for a settler waiting in
   port (also forced to the head of that city's queue by `emergency`), a sea explorer while
   our land is full and nothing is known overseas, work boats for unimproved sea resources;
3. a second defender after turn 30 in the capital and in cities near barbarians;
4. an explorer from the capital while a fifth of the home landmass is unknown;
5. settlers while sites remain on the city's landmass and nothing threatens it: at most
   (cities+1)/2 at a time (half at war), none while bankrupt, from cities of size 3+ (4+ with
   a food surplus of 3; size 1 if the city is at its happy cap: a settler eats the food
   surplus as production, so a size-2 city needs 30+ turns for one; any size where the player
   ignores food), not from a city more
   than twice as slow as our fastest one on that landmass; with no site left at home, one
   overseas settler at a time from a coastal city of size 3+ (any size likewise) that has or can build a
   transport; while growing toward a settler the city builds only short items (warriors
   that explore and escort); a settler 3 turns from done (or waiting in the city) with no
   fighter to spare gets the cheapest adequate escort queued behind it (`expansion.rs`);
   then civilization-specific items (Kuriotates settlers for settlements and full cities, Lanun
   cove boats; see Civilization-specific below);
6. FfH tier-2 units need a building in the training city (Archery Range for archers,
   Training Yard for axemen, ...): when one would open a defender or attacker a third
   stronger, by the power `best_unit` gives it for city defense, the field or city attack, about half the cities build it, unless a connected city already supplies the unit
   (`Game::city_training_source`);
7. extra defenders up to the quota (capital, threat, nearby barbarians, the rival civilizations
   near the city, leader; barbarians an interior city's garrison holds add none once units
   cost gold, see Finance, "Unit support");
8. a small mobile force for barbarians and animals (one full squad, `player_squad_places`, plus
   cities/2; when broke one place fewer plus cities/4); more workers as worked
   plots need improving; the victory goal's items (`victory::production`: the towers in the best
   cities, the culture bid's city, the Altar's last stage; before expansion, item 4, when the goal
   is 30 turns away);
   at peace, a **wonder slot** in the top third of our cities by production (More Naval AI's
   quick wonder, `production::wonder_slot`, once switch `WONDER_SLOT`): the world wonder of most
   value per turn that the city finishes within 2 x cities + 1 turns (four times that in a
   city of size 6+ making more than three hammers a citizen), not while growing toward a
   settler; heroes (not at the cost of the first expansion), only in the top third of the
   cities by production that can train them (once switch `TOP_CITIES`: the rules let one city at
   a time build a hero, so the first empty queue used to lock it in);
9. the siege operation's force (`campaign::army_choice`, from `needed_force`: about two
   attackers per defender of its target, siege engines -- or the Siege Workshop that trains
   them -- for walls or 3+ defenders; for a barbarian city its stacks stand against, past the cap of
   10 attackers what the operation waits for and one more, while that is within 4 of the force; city attackers only if they have at least half the
   strength of the target's best defender; every other slot in peacetime); then the army
   target (larger for military-minded leaders, doubled at war or while preparing one; at war
   the attackers are chosen for strength against cities -- city attack bonus, speed,
   collateral -- not mobility), a third of it siege engines at war, and a couple of siege
   engines whenever a stack is camped at a city it cannot take; at war the army comes before
   buildings, in peacetime one choice in three is army while it is short of its target. The target
   is cities x (2 + military flavour / 5) / 2 + 1, doubled plus 2 at war or while the Armageddon
   ending musters; a vassal under the Economy mandate has none;
10. buildings by marginal value per production turn (yields, commerce, happiness and health by
    the citizens they let work where the city's cap binds within the horizon, 20 turns at Quick
    (`valuation::happiness_points`, `health_points`: an angry citizen's plot now, a grown
    citizen's plot less its food or an unhealthy citizen's food from the growth that hits the
    cap; docs/AI_LOG.md "Happiness and health by the citizens they unblock"); the city's own
    food and food kept by the citizens they grow sooner within the horizon, nothing while a cap
    stops the city (`valuation::food_points`, `food_kept_points`; a Lighthouse's food on the
    water plots worked counts); culture by the plots its city's next border level adds where
    the citizens lack plots as good, from the turn the culture brings that level
    (`valuation::border_points`), or, in the city we bid with for the most cultured city, by the
    commerce the culture slider spends for it (`valuation::victory_culture_points`; docs/AI_LOG.md "Food
    and culture by what they grow"), maintenance savings (for a
    government center, what the rules take off all our cities), specialists, experience (a ship's by
    the share of our units that are ships), war weariness by the citizens it leaves content, a third
    ring of plots by what the citizens would work there, ...; a world wonder outside the top third by production of our cities that can build it only if it is done
    within the wonder slot's 2 x cities + 1 turns, once switch `TOP_CITIES`); casters; missionaries;
    projects that do not need dedicated logic (Samhain, the Ascension, Stir From Slumber, Bane Divine,
    Glory Everlasting and Purge the Unfaithful are left to it; the Illians' rituals, the Elegy and
    the Hallowing come after the settler step, "Own content");
11. with nothing left to build and one more unit's upkeep affordable, an elite national unit
    (the best attacker of a national class whose limit is a price: past it, the unit costs
    `NATIONAL_UNIT_OVER_LIMIT_COST_PERCENT`, docs/PORTING.md "Changes from FFH2") that the city
    finishes within `ELITE_MAX_TURNS` (20): spare production as army quality rather than half
    its worth in gold;
12. a process: the city role's own commerce, and where gold and research are equal to it, what the
    empire needs (`finance::process_commerce`): research once the slider is at its top, no gold is
    lost without the processes' own, and the reserve is there; else gold.

**The fortification demand** (`FortifyBuilding`, `fortify.rs`, registered in `ext.rs` as a
defence demand; docs/AI_ARCHITECTURE.md 7.2, Phase 5b, 2026-12-07; docs/AI_LOG.md "The
fortification demand on `lost_with_building`"). A city's next guard upgrade
(`production::guard_upgrade`: the building whose guard type ranks above its guards' now, the
soonest built, mostly the Palisade, then the Walls) is demanded when:
- a hostile stack is within `oracle::FORTIFY_RADIUS` (6) plots;
- the upgrade finishes within `oracle::FORTIFY_TURNS` (6) turns and before the soonest stack in
  sight can stand next to the city;
- `oracle::lost_with_building` says it lowers Layer 1's `lost` at their arrival by
  `FORTIFY_GAIN` (50 per mille) or more: the rules' forecast of those stacks against the guards
  as they will stand by then, without the building and with it (the guards of the type it gives,
  grown by its city defence), each on a copy of the game.

Where steps 1, 3 and 7 would train a soldier, the demand is asked with that soldier (`lost` with
it standing in the city, in its own squad, if trained by the eta), and the building goes first
only when its `lost` is lower. Otherwise it is asked alone after step 7 (why `fortify_building`),
and by the emergency switch each turn (`fortify_switch`; "Emergency production" above). One at
a time; none in a besieged city (its guards' type change waits for the siege's end). It fires
about twice a game (seeds 1-12).

Nothing left to build: workers, then field units (never garrisons a broke treasury would
scrap); when no more units are affordable, the strongest one whatever it costs, not a national
unit past its limit (support is the same for any unit and the cheapest are disbanded first, so
idle hammers buy quality).
Units are chosen by power squared per production turn, so stronger units win unless much
dearer. A national unit whose class's units alive and in production in other cities already fill
its limit is weighed at the over-limit price (`production::national_turns`): the rules price it
by the units alive only, so before this several cities each started one at the normal cost and
paid 500% when the others finished (early Skirmishers by fives, at 250 hammers each). A defender
that takes more than 40 turns (`DEFENDER_MAX_TURNS`, ad hoc), and more than twice as long as the
quickest one that defends a city at least as well as a Warrior, is passed over.
The tier-1 back-row units (the Slinger and the Mystic, `UNIT_APPRENTICE`: docs/EARLY_UNITS.md,
"Tier-1 roots") never win that weighing against the Warrior, so the attacker
steps (the barbarian force, the army interleave, `campaign::army_choice`) go through
`production::attacker_unit`: while the best attacker is tier 1, the back share of each squad's
places (counting attackers alive and in training: 1 of 3, 2 of 4, 2 of 5) is the back-row unit
the player has fewest of, trained with the attack AI so they march with the Warriors. Ad hoc, not
measured as a decision. Not a healer (a heal from the row the unit prefers, `GameData::engage_kind`:
the Mender, `UNIT_NOVICE`, and the Malakim's Lightbringer), since 2026-12-05: it deals no damage
from there, and the healers had 19% of the back places; in the battle lab three Warriors and two
Menders beat five Warriors 22.8% of the time (two Slingers 55%, two Mystics 62%), and in the games
squads with a healer took a city in 12% of their tier-1 assaults against 30% (docs/AI_LOG.md, "The
tier-1 back row without healers"). Past tier 1 every place gets the best attacker: a back row at
any tier was measured and not kept (docs/AI_LOG.md, "The back row past tier 1", 2026-12-05). Picked as
`best_unit` picks, the back place gets a unit a tier or more below the best attacker in half the
asks (archers fail its unit-AI test, so casters remain); a back row of the front's tier wins even
fights in the open in the battle lab but loses city assaults, and three in four asks are for
city attackers.

**Who writes city orders** (`production_alloc.rs`; docs/AI_ARCHITECTURE.md, Phase 5a). Every call
the AI makes to the rules' order API (`city_push_order`, `city_push_empire_order`, `city_pop_order`,
`city_remove_empire_order`, `army_muster`, `army_muster_remove`, `player_set_city_governed`,
`cf_barb_city_production`) goes through `production_alloc`, tagged with its writer:
- `Production`: `production::choose`, the city's own choice when the rules ask (the ladder above,
  or the governor's in a governed city), its fallback, a process giving way, a barbarian city's list;
- `Emergency`: `production::emergency` (the ship for a waiting settler; the switch to a defender,
  own orders cleared and chosen again; muster picks dropped, `armies::drop_muster_picks`);
- `TroubleRebuild`: `production::trouble_rebuild`;
- `Governor`: `governor::turn`'s empire orders; `GovernorYield`: `governor::yield_to_defense`;
  `Governance`: `governor::choose_governance`;
- `MainArmy` and `MusterPick`: `armies::reinforce`'s empire orders and muster picks;
- `Caravan`: `caravans::turn`; `Expansion`: `expansion::prepare_escorts`;
- `Ritual`: `world_rituals::turn`; `CardRitual`: `cards_world_spells_2`'s card rituals;
  `WorldSpell`: the Bazaar of Wonders (`cards_world_spells`); `CardUnits`: the cards' units
  (`cards_battle_magic`, `cards_battle_more`; empire orders in a governed city).

The decisions stay in their modules and write at the moment they did (the same calls with the same arguments); Phase 5b
turns them into demands placed from `production_alloc`. With telemetry on, each write is an
`order_write` decision (docs/TELEMETRY.md), and `vital_signs.py` section 11 counts the city
player-turns written by more than one writer and the writes that undo another writer's order the
same player-turn, by writer pair.

**Effects in the rules' code** (`code_effects.rs`, once switch `CODE_EFFECTS`). FfH 0.41 gives a
building's plain effects in the XML, which the value above reads, and its special ones in Python,
ported to Rust in `ffh_core::ffh` (`events.rs`). Those were invisible to the AI: a building whose
worth lies there was valued by its XML alone, often 0, so it was never or rarely built. FfH's own
AI had the same blind spot (`CvCityAI::AI_buildingValue` sees them only through `iAIWeight`, 0
for all of them). A table now says what each such effect does, and the value adds it on the same
scale (one hammer a turn = 150):
- on units finished in the city: the Warrens' copies (half the city's production by the goblins' share
  of the Clan's units, at least half); experience (Cave of Ancestors, one per type of mana, for adepts at
  double weight; Brewery for dwarves and Demon's Altar for demons, 2) as the XML's free
  experience is valued; promotions (Chancel of Guardians, 20% Defensive; the Luchuirp golem
  workshops) as 15% of what the city puts into such units. These count the share of our fighting
  units (golems too, which have no unit combat) the effect covers, concentrated in the cities that can train them (adepts come from Mage Guild
  cities);
- the Planar Gate's creatures: the best creature the city's gate can call (and half of what one it
  can build for now would add), at the gate's charge or, past the limit, one lost per 50 turns; with
  a gate, a building that unlocks a creature (Gambling House, Public Baths, Mage Guild, ...) gains
  what the creature adds to the gate. A summoned unit's hammers: its strength's (squared x 10 / 3) or its tier's mean cost;
- city defense in code (Citadel of Light's fire, Hall of Mirrors' copies, Mokka's Cauldron, Soul
  Forge): a fixed worth when threatened; in a frontier city (a met rival civilization's city
  within 8 plots: an expert builds it there before the war) half at war and a quarter at peace;
  elsewhere a quarter at war and a tenth at peace;
- the Mercurian Gate: the units the Mercurians bring to our team (Basium, six Angels, a settler,
  two workers), each worth its hammers over 50 turns;
- the Eyes and Ears Network's free techs (by the open borders we have), the Temple of the Hand's
  snow (the yields of the land within 2, from the terrain data: snow is 2/0/0 for the Illians),
  the Tower of the Elements' Strong promotion for elementals and its four guardians, the Tower of
  Necromancy's Strong promotion for undead, the Infernal Grimoire's 21% barbarian Balor
  (negative).
Not covered: the Asylum (11% Crazed, which makes a unit Enraged: +20% attack, -20% defense, and it
fights on its own: a wash), buildings that only open a spell (Arena, Demon's Altar: the spells'
own logic, "Spells FfH kept from its AI" below), the Dwarven Vaults (set by the rules; the Khazad's
finance keeps their gold, "Civilization-specific"). Buildings that need a mana resource are also worth that much to the mana node
that opens them (`mana::node_value`, once switch `MANA_BUILDINGS`; not a wonder already used up, nor
a tower whose number of mana types we have): the Luchuirp's Blasting Workshop
(Fire), Pallens Engine (Sun) and Adularia Chamber (Shadow), never built before, come once the mana
counts (since 2026-11-29 a deposit of ours with its sphere's technology known: "Mana nodes" below).

**Spells FfH kept from its AI** (`unflagged.rs`). 57 of the 267 spells lack `bAllowAI`, and C++
refused them to every AI player: the old AI could not value them. The rules no longer do
(docs/PORTING.md, "Changes from FFH2"); the generic casting keeps them out
(`casting::castable_spells`), and four are cast by logic of their own:
- Sacrifice Altar: a unit we disband anyway (finance, bankruptcy) standing in a Demon's Altar
  city is sacrificed first, for 10 + level squared research (once switch `SACRIFICE`);
- Arena Battle (Balseraphs): an Arena city with an unhappy citizen and no games running sends a
  slave, else a spare tier-1 melee or recon unit (no hero and none of a limited class: Loki): +1 happiness for 3 turns, and the unit dies or
  gains 1-6 experience (a slave becomes a Warrior);
- Wane (Sidar): at peace with no war prepared, one level-4+ unit a turn that its city's garrison
  can spare (not heroes, limited classes or casters, whose levels are their spheres) becomes a
  Shade, which then joins a city as a great person;
- Kidnap (Svartalfar): a recon unit of strength 4+ goes into a city with settled great people and
  takes one (8% a strength point); failing, it dies or goes home and the war starts. The city is of
  the team we prepare a war against, once that war is near (it would start anyway), or, since
  2026-12-22, with no war on or prepared, of the weakest team no stronger than us. The AIs settle
  great people rarely (they discover techs: about 5% of players hold one at turn 150), so it fires
  against humans more than against AIs. With no such recon unit, the most productive city that
  can train one trains it. Tests cover it (`a_shadow_kidnaps_as_the_war_opens`,
  `a_weaker_neighbour_is_a_target_at_peace`).

Measured (2026-10-27, with the Khazad's vault policy, "Civilization-specific"; full games, fresh
seeds). The four civilizations' own logic (Khazad vaults, Balseraphs' Arena, Sidar's Wane,
Svartalfar's Kidnap) against the same binary with it off (`civ_ab.py --off-base`, seeds
43001-43048, 192 pairs): win 14.1% -> 20.3% (23 / 11, p 0.058), share@end +183 (t 2.01); Khazad
+244 (t 1.19), Balseraphs +172, Sidar +222 (t 1.51), Svartalfar +93. The whole batch against master,
nine civilizations forced (seeds 43101-43148, 432 pairs): win 14.8% -> 13.0% (25 / 33), share@end
-78 (t -1.41) -- the stronger Khazad: in the 179 games of the other eight with a Khazad opponent
they won 33 -> 20, in the 205 without one 22 -> 23 (share@end -43, t -1.07). The generic parts
(frontier defense, the Mercurian Gate, mana buildings, sacrifices) are neutral there: the
Mercurians join slot 0's team in 37 -> 34 games, Malakim Citadels 1 -> 16 (dev), Luchuirp
workshops 1 -> 8 (dev). A first fresh run (seeds 42001-42148) had a bug in the slider's saving
clause (every civilization refused small deficits; found from the first turn its games left
master's) and is not counted.

Measured as one civilization's edge (`civ_ab.py --base-env FFH_AI_CODE_EFFECTS_OFF=ALL --new-env
FFH_AI_CODE_EFFECTS_ONLY={civ}`, full games): the buildings now come -- Planar Gates 0 -> 2.6 a
Sheaim game (dev) and 3.8 (fresh), with Mage Guilds 2.2 -> 4.2, Public Baths and Gambling Houses
in the gate cities and about a dozen creatures a game (Mobius Witches 2.4, Chaos Marauders 2.3,
Tar Demons 2.1, Revelers 1.9, Succubi 1.8, Manticores 1.4); Cave of Ancestors 0 -> 0.5, Hall of
Mirrors 0.1 -> 0.7, Temple of the Hand 3.0 -> 4.2, the Citadel of Light 0.4 -> 0.8 (when the
Malakim have Sorcery), Breweries earlier for the dwarves. Development (seeds 1-32, Sheaim,
Amurites, Elohim, Luchuirp, Khazad, Illians, Balseraphs, Malakim, Clan of Embers; 288 pairs): win
17.0% -> 17.7% (6 / 4), share@300 +11.8 (t 1.66), share@end -21.9 (t -0.80). Fresh (seeds
41001-41048, the same civilizations but the Clan; 384 pairs): win 18.8% -> 19.0% (10 / 9),
share@300 +4.9 (t 0.96), share@end -0.6 (t -0.02); by civilization share@end from Luchuirp +93 and
Amurites +90 to Khazad -78 and Illians -125 (|t| < 1.2 for all; the Sheaim, Luchuirp and
Illians changed sign between the two sets, the Khazad and Balseraphs were below on both). Forks at the firings (`ai-branch.sh`): a Sheaim gate
city has 2 Mobius Witches and 2 Succubi 80 turns on, none without; the Illians' Temple of the Hand
takes a city's food surplus from +4 to +6 for one hammer; a Khazad capital that builds a Brewery
instead of a Granary at turn 49 (its Ale clears the unhappiness that held the city back) has 7
cities to 6 at turn 148; a Luchuirp capital that builds one instead of Walls, 7 to 5 at turn 202.

**The standing army against rival civilizations** (`defense.rs`, round 7e): how
many defenders beyond the barbarian and capital quotas our cities hold, and where.
- *In peacetime, deterrence* (`defense::deterrence`): an expert keeps enough army that no
  neighbour who can reach him and would fight him sees an easy target, and puts it where that
  neighbour's army would land. Every AI here starts a war of expansion through the same gate
  (`diplomacy::territory_check`): its power, with the power of the civs already at war with the
  target, at least its leader's need ratio (85-180% by temperament, +30 when broke) of the
  target's defensive power; the target's cities within 16 plots; the target's weakest city
  takeable by its best attacker; a cautious leader sparing a civ it likes. For each neighbour that
  passes the other tests (met, not a vassal or master, not already at war with us), the
  defensive power that keeps its ratio under its bar with a 10% margin. The largest shortfall
  against our defensive power, divided by the power a new unit of our best defender has
  (`Game::player_unit_power`: its race and promotions count), is the
  number of extra defenders, placed in the cities facing that neighbour (on its landmass, within
  16 plots of its cities), nearest first, one a city per round, at most three a city. No
  neighbour that would see an easy target: no extra defender, however close or hostile it is.
  (In a traced game, most civs need none or one to three; a civ beside a much stronger Khazad
  needed 11-22 across its border.) More army also raises our own power against others' defense,
  so wars of expansion rise a little with it (+9% declared, Round 7e).
- *At war* (or preparing one) the flat defender every city used to add is a pool of one per city
  shared out by each city's share of the war threat (More Naval AI's `CvCityAI::AI_cityThreat`
  and floating defenders): each enemy's closeness (its cities on the landmass within 12 plots,
  `(20 + both populations) x (13 - distance) / 13`, the nearest in full and the rest a quarter)
  times its hostility (at war 3, our war in preparation 1.8) times its power over ours when it is
  the stronger (up to 3). The front holds two or three, the interior none, at the old cost.
- Production, the defenders' placement (`units::garrison_quota`: spare defenders walk from the
  interior to the border) and the upkeep scrapping read the same number. (Until 2026-11-30 the
  placement had one floor of its own, `units::capital_keep`: the first capital kept the five
  garrison units of its starting home squad. The home squad is gone; every city has its guards,
  docs/START.md and docs/SIEGES.md.)
  The quota counts the city's guards (the owner's rule, 2026-11-30; docs/SIEGES.md):
  `production::garrison` returns the defenders on the plot with the guards, their power (a guard's
  grown by the city's defence, as a battle grows it) and the soldiers among them, and
  `units::garrison_quota` adds the guards to the defenders that chose the city. A guard counts by
  head only at half its HP or more (`production::guard_counts`, since 2026-12-06): a conquered
  city's squad (10% HP) and a guard the muster made (25%) add their power but no head until they
  have healed, so the conquering unit holds the city (`GarrisonFill`) and the city trains a
  defender first, as when such a city had no guards (docs/AI_LOG.md, "City guards after a change of
  owner"). A city whose guards meet its quota trains and keeps no soldier for it. Under a threat above what the garrison's power
  holds, the emergency still trains soldiers: its head-count cap counts soldiers only
  (`production::decide` step 1, up to the quota plus 2; a governed city's governor trains them
  without a cap while `oracle::garrison_endangered` holds, since 2026-12-05).
  Sorties
  (`oracle::sortie_ok`, More Naval AI's `AI_leaveAttack(1, 70, 175)`): a defender beyond its
  city's quota attacks out at 80% odds only while our strength in the city is 175% of the enemy's
  within two plots.

**Unit support** (`economy.rs`): FfH units beyond the free ones (handicap, civics,
population) cost gold every turn. Every optional unit (extra defenders beyond one per city
and two in the capital, the mobile force beyond its first unit, the army target, siege
engines for a camped stack, cheap units while growing, casters) is built only while one more
unit is affordable with research at 60% (30% at war or while preparing one): the estimate
takes the marginal unit cost (handicap and AI percentages and inflation as they apply now)
against the gold the empire would make at that slider. A soldier an unused civic allowance would
cover (Aristocracy's two free soldiers a city) costs nothing (`economy::marginal_unit_cost_x100`).
A soldier for the field also costs what the soldiers' upkeep curve adds for him
(`economy::field_soldier_cost_x100`, since 2026-12-27: with 10 soldiers past the allowance the next costs 11
gold before the difficulty's percentages), unless a commissioned army has a place for him; a city
defender does not (`can_afford_defender`), for the curve leaves a squad in each city out.
Without it, AIs that had run out of buildings trained units until research was at zero and nothing
but units was left to build.

**Citizens** (`governor.rs`, in ffh-core; replaces `AI_assignWorkingPlots` and is used by the
rules wherever the C++ asks the city AI): a greedy assignment plus a swap pass. Food is valued
by what it does: a deficit is expensive; growth is worth more the more happy and healthy room
the city has, the first two points of surplus count double (a city at +0 never grows), more
than the growth target counts a third; at the happy cap a surplus is slightly unwelcome;
food building a settler counts as production. A specialist is worth what it gives in that city
(`city_specialist_commerce`: the Sages perk included). Hammers below a minimum count double;
commerce follows the sliders and is worth up to twice as much when the research slider has
been pushed down to pay the bills, or when the costs measured from the rules would leave
less than 60% for research (3 points of weight per point of shortfall in percent of the
commerce; merchants and scientists gain with it over poor tiles); a culture-starved new city
values culture. While a city in the top third of ours by production pushes a world wonder home at
peace (done within the wonder slot's horizon, Production item 8), the AI sets the player's
`EMPHASIZE_PRODUCTION` on it (`production::wonder_emphasis`, once switch `WONDER_SLOT`; the governor
weighs hammers 1.5x under it, as More Naval AI's special yield multiplier does while building a
wonder) and clears it when the wonder is done, switched or at war; no change to the governor. On
every wonder for the whole build, as More Naval AI does, it cost growth and commerce for few
hammers (round 7d). A lifeboat wonder keeps the emphasis for its whole build, at war too, and a
governed city its role's emphasis (docs/GOVERNORS.md).

The growth target is at least the food that grows the city in 12 turns (3 at size 5, 4 at size
8), and specialist jobs worth a citizen (3+ yields and commerce) count as room to grow. Before,
the target fell to 2 at size 5 whatever the size, and a big city with happy room sat at +1 food:
on the same city states (ffh-ai games at turns 120, 200 and 300, every city assigned by both
governors) the C++ AI's `AI_assignWorkingPlots` kept cities of size 8+ at +2-3 food where ours
kept +1. Measured (300 turns): seeds 1-24 population +3.6 a civ (t 2.4), research flat; fresh
seeds 425-472 population +0.3, techs +0.4, legacy +12, every |t| < 1. Kept as the growth an
expert keeps going while there is room, not for a measured gain.

## Finance (`finance.rs`)

The zero-research death spiral: an empire whose costs (city maintenance, unit
support, inflated) eat its commerce pushes the slider down to pay them, and at zero research
never reaches the techs that cut those costs (City States: Cartography; Aristocracy and
Courthouses: Code of Laws), so it stays there for the rest of the game. `finance::state`
reads the empire's finances from the rules' numbers (no cache): the gold rate at the
research share we want to keep (60% at peace, 40% at war), the cost breakdown, whether the
deficit is **structural** (city maintenance alone eats what that share leaves for
gold) or temporary (unit support), and the turns of reserve left. The responses, each a
single hook tagged `bankruptcy-guard`:

- **Escape research** (`empire::research`): while research is down to 30% or the deficit is
  structural, the tech (prerequisites included) with the most gold saved per beaker: one that
  unlocks a civic we would adopt (`empire::CivicChoices`, "What this discovery changes" below)
  that costs 3+ gold a turn less than ours and than the best alternative already open, or a building
  that cuts maintenance by as much (Courthouse, counted at half) in the cities that could build it;
  only one whose savings over the turns left, once known, repay its beakers. The current research keeps its beakers. This is the decisive response: without it the others leave
  twice as many civs at 20% research or less. It overrides the research plan (`tech_plan.rs`; see
  Research for the combinations measured).
- **Civics** (`empire::civic_value`, `empire::civics`): upkeep and maintenance are valued at the
  building scale's gold, strained by the finance state (`valuation::gold_points` over
  `CIVIC_POINT`); the civics still on the old value (Membership, Nationhood, Crusade) at 15 points a
  gold, 40 as soon as the deficit is structural (`valuation::civic_gold_value`,
  `finance::gold_value`). The calculation uses the cities' actual distance and number-of-cities parts
  less the ordinary unit upkeep the civic would save on the current army. Spare support
  under Aristocracy can cover the next soldier and adds no income. Governors check for
  shared training before prioritizing a building for the units it unlocks (docs/EMPIRE.md
  4.1). A structural deficit re-checks civics outside the 10-turn cadence when a cheaper
  civic would win.
- **Unit support** (`empire::disband`, `finance::disband_military`; once switch `KEEP_UNITS`): built
  units are kept, by More Naval AI's rule (C++ `CvPlayerAI::AI_doMilitary` /
  `AI_disbandUnit`), brought back by the owner's decision. While a war is prepared, only an empire
  with research at nothing that still loses gold does it, until it no longer does and never below
  the army the war needs (`diplomacy::army_needed_for_war`). At peace, while costs take more than
  60% of the commerce (its "funded percent" below 40) and units cost gold, the military unit of
  least value goes, one at a time until that clears: only combat units with at most 1
  experience; value by cost, experience and level, three times in our territory, six times
  defending a city, city defenders six times and field units twice an untyped unit; never a
  city's last two units that keep it content, a hero, a unit that would defect, a summon. A
  vassal under the Mobilize mandate disbands none; one under Economy also sheds field soldiers
  beyond two (`finance::ECONOMY_FIELD_SOLDIERS`; docs/VASSALS.md): only the soldiers that count, not
  its ships or a garrison in its city's free squad, and its production trains no barbarian force,
  caster or other field soldier beyond the same two (`finance::economy_army_full`).
  Nothing reads the threats in sight: what was trained is kept and research pays for it. Idle
  workers beyond twice the need go while support keeps research below its target
  (`finance::disband_workers`). Kept alone it cost research around turn 200 (more units paid
  for), and the build side was changed to match (`oracle::garrison_holds`): an interior city
  (no other civilization's city within 8 plots, no enemy civilization's unit in sight) whose
  garrison holds the barbarians it sees (their weighted attack no more than its defense) trains
  no extra defender for them once units cost gold, since that defender would be kept for good;
  border cities still do, because the defenders trained against raiders are also the ones that
  hold them when a neighbour attacks (round 7d; docs/AI_LOG.md, "More Naval AI's disband rule").
  The previous rule (the switch off, removed once this was kept): while support takes a tenth
  of the commerce and keeps research below its target (at peace), up to two units a turn go,
  obsolete ones first (weakest relative to what we can train now): field units beyond
  1 + cities/4, garrison units beyond one per city (two in the capital and near barbarians) where no threat is in sight, idle workers
  beyond twice the need; a bankrupt empire scraps surplus garrisons and field units. That rule and
  the build rules both read the moment, so a raider walking in and out of range had cities train
  defenders the treasury scrapped a few turns later; holding defenders by a quota instead lost
  (docs/AI_LOG.md, "Young units never scrapped", "Garrison quota from lasting threats only",
  "Garrison quota from a record of threats seen").
- **Production re-decided** (`production::trouble_rebuild`, once switch `TROUBLE_REBUILD`): More
  Naval AI clears every city's production when the empire runs into financial trouble
  (`CvPlayerAI::AI_doCheckFinancialTrouble`), keeping items within 3 turns of done, wonders,
  world projects and heroes (`CvCityAI::AI_chooseProduction`). Here, while the empire cannot
  research at its target share (`Finance::deficit`), a city in the middle of a longer build
  re-runs the production ladder every fifth turn and switches only when the ladder now picks an
  economy building -- one whose value is mostly commerce, research, specialists, trade or
  maintenance savings (Market, Library, Elder Council, Courthouse): the building it needs now.
  Kept: items within 3 turns of done, world and national wonders, projects, heroes, units
  without combat (settlers, workers, great people), a fighter for a city without defenders or
  under threat, every fighter at war, an economy building already under way.
- **Citizens**: the governor's commerce weight above.
- `finance::city_affordable` (a new city's maintenance and upkeep against the gold left at
  the target share) is for the settler logic and not wired in. Wired into `settler_choice`
  it removed nearly all the remaining traps (on seeds 1-12 one civ at 20% research or less at
  turn 200, none at turn 300) at the cost of 7% of the cities and no better score.

Measured (6 civs, standard map, 300 turns, seeds 1-12; seeds 13-24 in brackets): civs at 20%
research or less at turn 200 24 -> 4 [24 -> 8], at turn 300 17 -> 4 [16 -> 8], at 0% at turn
300 10 -> 3 [11 -> 4]; mean research slider at turn 300 53% -> 64% [50% -> 59%]; mean techs
19.8 -> 22.5 [20.2 -> 22.7], score 803 -> 887 [846 -> 920]; unit support 11.8% -> 9.5% of the
commerce [11.7% -> 8.5%]; no measurable change in turn time.

Tried and dropped (no measurable gain on seeds 1-12): scaling the value of
maintenance and commerce buildings (Courthouse, Market, Library, Harbor) by the share of
commerce lost to costs in `production::decide`; a fallback for cities with nothing left to
build that prefers a worker with work waiting or a garrison upgrade over the strongest unit
(the fallback is only reached by cities that know no process: `decide` picks a process
whenever one is available; since 2026-12-27 an AI's city there trains no soldier the treasury cannot
carry and builds nothing that turn, and `finance::escape_tech` counts the hammers of such cities for the
first process that makes gold or research); capping optional units at 12% of the commerce.

**Conquest gets no XML weight (superseded 2026-12-07; its food rule went 2027-01-01).** `civic_value` started from the civic's
`iAIWeight` per city. Conquest's is 700, more than any economy civic's other terms, so at turn 300
29 of 56 civs ran it (seeds 1-8; Agrarianism 12, Foreign Trade 4). Under Conquest
(`bMilitaryFoodProduction`) a city training a military unit puts its whole food surplus into the
unit and stops growing (`city_food_difference`), and production trains units most of the time: 71
of the 107 Conquest cities training units showed food +0 over a positive raw surplus (288 food a
turn into hammers), against none outside Conquest. The weight was dropped for such civics, which were
then valued by their other terms like any civic (FfH's own `AI_civicValue` penalises the food rule
only below 30 population; this AI's production ladder keeps the rule active far more often).
Since 2026-12-07 the Economy civics are derived from the rules ("Civics derived one option at a time", below).

Measured against the AI before it (6 civs, standard map; t is the paired t over seeds):

| | 300 turns, seeds 801-944 (144 games) | full games, seeds 901-916 (`--until-supremacy`) |
|---|---|---|
| legacy score | +3.6% (t 7.8) | +5.0% at turn 300 (t 4.9), +1.7% at turn 450 |
| techs | +1.4% (t 2.7) | +3.4% (t 2.5), +4.9% at turn 450 (t 1.7) |
| research / commerce / production | +3.8% / +3.3% / +3.8% (t 2.8 / 3.5 / 3.6) | |
| population | +9.8% (t 12.9) | +10.8% (t 5.5) |
| power / military | -0.7% / -0.8% (t -0.9) | +2.2% / +4.0% at turn 300; flat at 450 |
| civ cities captured | -5.7% (t -1.3) | +6% |
| civs eliminated | -13% (t -2.5) | +8% |
| outcome | | supremacy 7 -> 9 of 16; decided 30 turns earlier (548 -> 518, t -1.1) |

Variants measured on the same seeds and dropped: the weight only for cities at their happy cap
(legacy +2.6%, pop +7.7%: the same direction, weaker everywhere), the weight kept while at war or
preparing one (legacy +1.5%, pop +4.6%; no power gained by running Conquest at war).

**Commerce percentages in plain commerce (`empire::old_value`; 2026-12-06).** Now only for the
civics still on the old value (Membership, Nationhood, Crusade), none of which adds a trade route; the
derived ones price the commerce city by city, a trade route's too
(`caravans::civic_route_commerce_x100`, 7 civic points a commerce). On the old value a
civic's commerce modifier (then Liberty's +100% culture, Republic's and Foreign Trade's +20%, City States' -20%,
Consumption's and Mercantilism's +20% gold, ...) is priced at 4 civic points for each commerce
point it adds or takes at today's rate: `commerce_modifier * commerce_rate / 2500`, `Player::commerce_rate`
being stored x100. Until 2026-12-06 the term divided by 25, so a commerce point cost 400 points
(27 gold a turn of upkeep at the weight 15) and a civic's commerce percentages outweighed its
upkeep, maintenance and XML weight. Counted on seeds 1-12 (Quick, 300 turns, 6 civs), the fix
changed the outcome of 1,338 of 3,046 civics reviews on 130 civ-games, mostly an empire that now
takes City States over Aristocracy or Republic, Agrarianism over Foreign Trade, Religion over
Consumption or Liberty; over 30 turns at its firings maintenance fell 5 gold a turn, the gold
rate and the research share rose, beakers held, and commerce and culture fell (docs/AI_LOG.md,
"Commerce percentages in plain commerce").

**Civics derived from the rules: measured, not kept (Phase 4b, 2026-12-06).** Every term of
`civic_value` derived city by city from the rules (civic points as building points over 10, the
XML weight left only for a council's membership civic) changed 1,836 of 2,961 civics reviews on
seeds 1-12 and looked good over 30 turns at its firings (production and culture up, techs flat),
but over the whole game the empires shrank and went to war more often (turn 200 population -32%,
techs -13.5%, wars declared +45%). The XML weights stand for three things the rules cannot price:
the government decides who runs the cities (a governed civic the AI's governors, Despotism and
God King the AI by hand: `governor::wants_governors`; derived, God King outbid City States and two
thirds of the civs ran their cities by hand), a civic's food over the whole time it is held (the
derived food is near 0 at a happy cap: Conquest adopted, Agrarianism dropped), and the war a
civic pays for (Conquest's free experience and Nationhood's military production pulled toward
war). With food at its weight and the government on its XML weight the fresh seeds 13-24 still
lost (turn 300 techs -24.5%, t -3.6). docs/AI_LOG.md, "Civics by what they do".

**Civics derived one option at a time (Phase 4b, 2026-12-07; kept on judgment).** The civics of
Labor, Economy, Cultural Values and Government are valued from the rules
(`empire::derived_value`, `city_value`, `specialist_value`; civic points are building points over
`valuation::CIVIC_POINT`), each option its own change, each guardrailed on seeds 1-24 against the
base. City by city: the improvements worked (a yield stops at 0: `plot_change`), the yield
modifiers, the food each citizen eats, a city's own food and happiness (Mercantilism), the growths that come
sooner when they take less food (Agrarianism, `valuation::civic_growth`), a slot for each type of specialist at
what it gives over the city's worst jobs, Great Person points included (Mercantilism, `slot_value`), the
military production on the unit trained, that unit's price (Magocracy), the commerce percentages and the specialists' commerce,
happiness and health (`valuation::civic_happiness` / `civic_health`; for Republic also the anger
rivals under it cause us, which running it ends), free and newly valid
specialists; a civic's food is worth at least a hammer a food (`civic_food_value`: at a happy cap
the citizens trade the food for other yields). For the empire: city maintenance at the
building scale's gold (strained as the finance state says), the trade routes a civic adds while
the routes fill their limit, less the foreign routes it closes, ours and those into our cities
(`caravans::civic_route_commerce_x100`), worker speed. The XML weight
stays only for a council's membership (Membership, not derived). A government has none since
2026-12-28: cities run by hand and by governors were measured to make as much (docs/AI_LOG.md, "A
vassal is one plan among several"), so its rules alone decide. A civic's
Great Person points are priced as a building's (`valuation::GREAT_PERSON_POINT`, since 2026-12-27).
Hurrying with gold is not priced. Since 2027-01-01 (docs/AI_LOG.md, "The Labor civics") these are: spending
citizens (Slavery, `rush_value`: the hammers a citizen gives less its work until the city has regrown), slaves
(`enslavement_value`: the workers still needed), Guilds' buildings, and the production of the building or ritual a
city makes at the review (Conquest, Arete). Since 2027-01-02 (docs/AI_LOG.md, "Three governments") these are:
Theocracy's bonus where the state religion is alone (half where a missionary or an inquisitor can make it so,
`one_faith::share`), the anger of its holy wars, and the experience of the disciple in training; Republic's commerce
while at peace; Magocracy's Mage Guilds and mana tiles (half for a guild the city may build or a tile it may work).
A civic's free experience keeps its old constant; its war weariness is priced by the citizens it
angers or calms today, none at peace (`war_weariness_value`). Leaders have no favourite civic
(2027-01-02; it added `empire::switch_gain`, and 300 + 50 a city until 2026-12-23).
Ordinary soldier support counts as gold (Aristocracy's two free soldiers a city,
`finance::civic_expenses_x100`). Nationhood and Crusade keep the old value (their point is military
power; Nationhood's happiness from Training Yards counts as a derived civic's does), and Military
State adds what its commissions would lift of the soldiers' upkeep (`valuation::COMMISSION_GROWTH`, docs/MUSTER.md, section 9). Labor and
Government are flat over 24 seeds; Economy is slightly down at turn 300 (population -7%, t -1.8);
Cultural Values is mixed (turn 200 techs +9%, turn 300 research -14%, culture +65%); the four
together are up at turn 200 (techs +7.6%, t 1.7) and flat at turn 300 (techs -0.3%), with culture
tripled (Liberty, Foreign Trade) and more cities captured (+21%, t 2.7). On the new base (games
ended by the Armageddon ending; seeds 1-24) the four together at turn 200: population -0.2%, techs
+4.2%, research +28% (t 3.1), wars declared +6.7%; CPU +9% a game and +11% a turn (median per-seed ratios), 65 ms
a turn in the median game, unbounded. Kept on judgment; open: Economy's population (down in most seeds, slightly),
Conquest's hammers, Nationhood on the old scale, culture's price, the war civics.
docs/AI_LOG.md, "Civics one option at a time".

## Research (`research.rs`, `tech_plan.rs`)

Score = value / (turns to research + 4), with one level of lookahead. A step gets a quarter of
the benefit of a child it opens, including cottages behind Education. A child already open by
another OR route adds nothing. The score considers
the leader's favorite early techs and religion, a religion still to be founded (1500, the leader's early
favorite 1200 more, another 12 for each point of the leader's liking), the disciple a later learner
of its tech receives (200 while a city of ours lacks the religion), AI weights, buildings the civ can use (a static value, plus
production's marginal value of the building in the six cities that gain most: libraries where
there is research to multiply, markets where there is gold); land improvements counted on our
cities' plots (growing improvements such as cottages at two thirds of their grown yield,
commerce worth more when broke; each credited to the tech that lets the AI's workers build it, so Workshops
count for Guilds and not Construction unless the leader is Fallow, `workers::build_open`; the best six plots, weighted `LAND_WEIGHT` so that the land
competes with the plan below); a better defender or attacker weighted by the military
pressure we see (barbarians near our cities, war, time), with an early "get past warriors"
bonus, also through the next tech (Mining -> Bronze Working); the first arcane unit; happiness
buildings when cities are capped, improvements over the best civic available in each category,
technology and open-borders trading with the civs we know, the
first transport when our landmass is full or a settler waits in port, no port of ours can
train one, and there is something overseas for it: a settler or an army waiting for a ship, a city
site, a coastal city of another team but our vassals and master, or over a fifth of the map unknown
(`naval::anything_overseas`; and the tech before it; a settler waiting for a ship makes it a goal, see Naval);
range at sea (Optics, Astronomy), 300 for each city site overseas and each coastal city of an enemy (not of a raid war) on
another landmass that it brings into range, at most 1500 (`sea_range_value`; ad hoc);
processes (Writing, Mathematics) when cities have nothing left to build. `FFH_AI_TRACE_TECH=1`
with `FFH_AI_TRACE` lists every candidate's value and score, and the goals below.

**What this discovery changes (2026-12-19).** Research uses the same civic values as adoption.
`empire::CivicChoices` asks the rules for every reason each civic is unavailable. Only a missing
technology on its own can make a civic a research benefit. For each category it compares the
best new civic against the best available alternative, including those unlocked earlier on the
path. A tie or a worse choice adds zero. Positive differences convert from civic points to
building points in full, capped at 2000 per category (until 2026-12-28 at a building's quarter,
which stands for the hammers still to pay; a civic costs none).
The deficit escape uses the same comparison and also requires actual savings. Reconsidering
the choices at each decision lets the Bannor value Crusade once they are at war.

`research/unlocks.rs` previews construction and recruitment with the proposed technologies.
Resources, religion and existing orders still matter. Only the best eligible cities up to
the remaining player, team and world limits contribute to each building. A world wonder counts
its production value at the odds of winning its race (`unlocks::wonder_odds`: 30% for the first
civilization to know its technology, 15% for the second, 10% for the third; counted, not guessed), times the resources that speed it up
(2/3 with none of them, 4/3 with all, one in the borders and not connected at half: a guess).
A building's free technology (the Infernal Grimoire) counts the research it saves
(`valuation::free_tech_points`). The Tower of the
Elements needs two kinds of elemental mana and contributes once. The land score also includes
immediate yield changes on every worked improvement, such as the hammers Blasting Powder
adds to mines. For metal weapons the AI compares the attack and defense gain over the weapons
of up to six eligible soldiers. It needs a visible local deposit unless the tech also reveals
the metal, in which case it estimates one third of that value for the chance of finding it. A unit
that needs a resource the same tech reveals counts a third of its gain likewise (the Arquebus, the
Mithril Golem; `unlocks::prospected`).
Leader flavors adjust expected benefits by a percentage between -25 and +40.

Limited troops, heroes and religious units compete separately from repeatable defenders.
Research compares attack, defense and magic separately, then counts the best specialist
gain, weighted by pressure and the wait for a missing facility. Each soldier ready to upgrade
contributes up to the class limit and at most four soldiers. A unit needing fresh recruits gets
one quarter to one half of one upgrade's weight. An upgrade-only unit needs a veteran at the
required level. When an army can upgrade directly, a route of at most three discoveries to a
tier-four unit can enter the first two goals ahead of general magic. Its extra priority is
bounded by the army's gain and has no minimum. A tech that adds a place to our squads (Warfare,
Military Strategy) is worth 1200, plus 300 for each point of military pressure, a place. The AI
drops that goal when the estimated path would run into Armageddon. Once the end date is known,
ordinary steps that look too late receive one eighth of their score. Emergency defense and victory
orders retain priority: while a lifeboat is being prepared (`victory::prepares`) the cheapest step
of its path is the only research, save for a city defense emergency; for any other victory goal its
techs are worth twice their value plus 4000, their turns counted as 15 at most (see Victory
pursuit).

Turns to research are `tech_plan::effective_left` / rate: a tech whose research a unique feature
inside our borders doubles (docs/PORTING.md, "Balance") counts half its research left, in the
scorer and in the plan's path costs, so the plan heads down paths the features speed up. City
sites value such a feature in reach, unclaimed and for a tech we lack, at a quarter more per
feature (`sites::research_feature_bonus`; ad hoc, a rules change's AI).

**Goals (`tech_plan.rs`).** On top of the score, research follows an ordered list of goals
adapted from FfH's own AI (`CvGameUtils.AI_chooseTech`), recomputed at every choice (no
cache): a tier-2 military tech until one of Bronze Working, Archery, Hunting or Horseback
Riding is known (the first we can ever research of the leader's favorite early military tech,
the civ's default, Hunting for the elves and Construction for the Luchuirp, and Bronze
Working); Exploration, Mining, Calendar, Ancient Chants, Education; an early religion nobody
has founded yet and the leader does not refuse (`empire::refuses_religion`: any negative weight),
unless we know one of the three early religion techs or have a holy city
(Sanitation for agnostics); Code of Laws once there are 4+ cities or maintenance takes a fifth
of the commerce; Writing (not for `TRAIT_BARBARIAN`); Mysticism, Festivals, Cartography,
Sailing for coastal empires; Trade, Sanitation, Currency, Construction, Taxation (once enough of
them are known, the rest after the next two steps); the per-civ beelines (Amurites Bowyers/Sorcery, Ljosalfar Bowyers, Bannor Fanaticism, Calabim Bronze Working and
Code of Laws, Hippus and Kuriotates Stirrups, Sheaim Corruption of Spirit/Necromancy/Sorcery, Sidar
and Svartalfar Poisons and Animal Handling, Luchuirp Construction then Elementalism/Sorcery, Elohim
and Malakim Priesthood, Iron Working for the Khazad, Clan of Embers, Doviello, Lanun, Grigori
and Balseraphs, then Medicine for the Grigori, Philosophy, Priesthood, Fanaticism, Religious Law and
Iron Working for the Illians' rituals; each civilization's in its module,
`CivPlay::tech_goals`, with its default military tech and lore religion, so `FFH_AI_CIV_OFF` covers
them); the nearest tech of the civilization's own units, buildings and rituals, up to 40 turns of research
away (`civs::own::own_tech`, "Own content"; after the rest of the economy's while a beeline is open); once tier 3 and economy tier 2 are reached, the sphere technologies that make a mana deposit of
ours count (`mana::tech_value`), and one of the four for Sorcery (for the magic leaders,
`traits::arcane_path`, a sphere tech and Sorcery straight after economy tier 2). The religion is the
first unfounded one of the player's preferences, most preferred first: the civ's own (Runes of
Kilmorph for the Khazad, Fellowship of Leaves for the elves), the leader's favorite early and
favorite religions (data; FfH leaves these unset), then -- data-driven from each religion's own
`<Alignment>` -- the religions whose alignment (or best alignment) fits the player's, cheapest to
found first, so a good civ still grabs the cheap Runes of Kilmorph early while the deeper aligned
faiths (The Order, the Ashen Veil) follow as fallbacks; then the three early religions as a last
resort. Reading the alignment from the data (rather than a hardcoded good->Earthmother /
evil->Message-from-the-Deep map) keeps the choice correct and makes the later religions reachable as
content changes; measured economy-neutral (identical through turn 150) with the later religions now
founded where before only the early three appeared. This is not `AI_chooseTech`'s order: that
function returns one tech from tier-gated blocks in which the last assignment wins (the tier-2
military tech, then the early economy, then once both are known the religion, Cartography,
Festivals, Mysticism, Writing, Animal Husbandry, Code of Laws for financial leaders with 6+ cities,
Archery, Sailing, the leader's early techs and wonder, then economy tier 2, the civ beelines and the
tier-3 block). The list keeps those main precedences without the tier gates, takes Writing to
Cartography in the reverse order, and leaves out Archery, Animal Husbandry, the leader's early techs
and wonders, the starting-resource techs (the score's improvement terms cover them) and the tier-3
extras (victory techs, favorite wonders, religion heroes). The barbarians have no goals. The
researchable techs on the prerequisite path (cheapest OR branch) of the first two unmet goals, the
second at half weight, get the goal's own value plus 6000, shared by each step's part of the path's
turns (+4), and at least 150 per turn of the step: every step then scores like researching the whole
path, so a cheap gateway (Ancient Chants) inherits Education's value. The situational terms are not
scaled down and still win when large (military pressure, transports, processes).

**The land against the plan (2026-12-05).** A tech's improvements are its gain on the best six
plots of our cities (yield change at 20 / 15 / 9 for food / production / commerce, a resource
connection 60 plus half the resource's value, for whichever of the improvement's tech and the
resource's trade tech comes last) times `LAND_WEIGHT` (36; it was 3). At 3 a pasture
on a pig was worth a few hundred against the plan's 6000, so the plan always won: at Normal speed
Agriculture (the cheapest tech) was known by 19% of civs at turn 25, Animal Husbandry by 10% at
turn 100 with pasture resources waiting in city radius, and 79% of the workers had nothing to
build at turn 25 (most of the plots they passed over waited on a tech). Scaling the value, not
adding land techs as goals: "needs" as plan goals gave the same early gain but displaced the
military goal (barbarians took 6.04 cities a game against 4.38, Normal). 12 times the old weight
was as good as 30 at Normal; the gain comes from reordering the first few techs.

Measured at Quick (96 fresh seeds 201-296, 6 civs, 300 turns, `ffh stats`; per-civ means, paired
t over seeds):

| | base (3) | 36 |
|---|---|---|
| Agriculture known at turn 15 / 25 / 35 | 21% / 28% / 51% | 64% / 74% / 91% |
| Animal Husbandry known at turn 50 / 100 / 150 | 9% / 13% / 31% | 16% / 55% / 82% |
| Bronze Working known at turn 50 / 100 / 150 | 29% / 52% / 76% | 14% / 37% / 67% |
| workers with no build queued at turn 15 / 25 / 35 | 79% / 63% / 44% | 56% / 52% / 36% |
| improvements at turn 25 / 50 / 100 / 150 | 1.0 / 5.0 / 15.9 / 24.5 | 1.5 / 6.0 / 17.8 / 26.3 (t 15.7 / 12.4 / 7.5 / 2.7) |
| population at turn 50 / 100 / 150 / 200 | 6.6 / 18.0 / 25.7 / 17.8 | 7.1 / 19.1 / 27.8 / 19.5 (t 8.2 / 4.8 / 3.4 / 2.6) |
| techs at turn 50 / 100 / 150 / 200 | 5.4 / 9.7 / 17.9 / 24.4 | 5.8 / 10.7 / 19.6 / 25.7 (t 13.2 / 12.3 / 6.4 / 2.5) |
| production at turn 100 / 150 / 200 | 30.5 / 35.6 / 23.0 | 32.0 / 38.3 / 24.9 (t 3.4 / 3.0 / 2.7) |
| military units at turn 35 / 50 / 100 / 150 | 5.6 / 6.7 / 11.7 / 18.2 | 5.1 / 6.0 / 12.8 / 20.2 (t -8.6 / -8.1 / 3.9 / 3.4) |
| cities taken by barbarians a game | 8.5 | 6.7 (t -1.9) |
| cities lost to civs / civs eliminated a game | 14.5 / 5.2 | 15.0 / 5.3 (t 0.6 / 0.3) |

The cost is a smaller army around turns 25-50 (Bronze Working later); from turn 75 the army is
larger. Against the Rush probe (docs/PROBES.md; the Hippus, Doviello and Clan of Embers in slot 0,
seeds 301-316 each, 250 turns, the probe itself on the old weight): it took 1.31 cities by turn 100
against 1.33 at base, survived as often (92%), and its turn-200 share fell from 1723 to 1213 basis
points (t -3.1): the later Bronze Working did not make the standard AI easier to rush.

**City defense first (`research::defense_goal`).** Under military pressure 4+ (barbarians
near our cities past turn 60, or a war) while the best city defender we could train is below
an archer's (`type_city_defense`, the power production picks defenders by), the cheapest
researchable tech that brings one (Archery) is researched next, whatever the plan says: `choose`
returns it before the techs are scored. The barbarians counted are those we can know of, not hidden
ones (`view::known_threat`). Without it, civs that met the tier-2
goal without a city defender (Bronze Working without copper, Hunting, Horseback Riding, or a
leader whose "military" favorite is Festivals) never researched Archery, and established civs
fell to the barbarians mid-game (seeds 25-72: 9 civs with cities at turn 200 eliminated by
turn 300, 2 before the plan, 0 with the defense goal).

**Finance first.** The deficit escape of `finance.rs` runs before the choice and replaces it
while it applies (research at 30% or less, or a structural deficit). Measured on seeds 1-24
against that order, before the defense goal (civs at 20% research or less at turn 200, techs
at turn 300): the escape
tech as the plan's first goal instead of an override 7 -> 11, +0.1; an override only at 30%
research or less, a goal otherwise, 7 -> 13, -0.6; no escape at all 7 -> 16, +0.1.

Measured (6 civs, standard map, 300 turns, `ffh stats`; seeds 1-72, the AI before the plan
against the plan with the religion fix and the defense goal; t is the paired t-statistic over
seeds):

| at turn 300 | before | after |
|---|---|---|
| techs | 21.5 | 28.7 (t 13.2) |
| research (beakers a turn) | 85 | 144 (t 12.3) |
| legacy score (alive civs / dead as 0) | 874 / 819 | 1090 / 1033 (t 11.9 / 8.7) |
| cities / population | 7.1 / 41.4 | 7.6 / 50.1 |
| religions founded per game (turn 200 / 300) | 0.1 / 1.2 | 2.2 / 3.7 |
| civs at 20% research or less | 37 | 25 |
| cities lost to barbarians / to civs | 215 / 82 | 149 / 97 |
| civs eliminated (with cities at turn 200) | 27 (4) | 23 (4) |
| ms per turn (`ffh bench`, seeds 1-8, one game at a time on a shared machine) | 48.1 | 51.8 |

The time per turn follows the larger empires (more cities, people and units; per seed -16% to
+47%, the games being different, on a machine shared with other jobs).

The religion fix: before it, every civ headed for Way of the Earthmother while Runes of
Kilmorph was unfounded, then Way of the Forests, then Message from the Deep (the fallbacks
were searched first), so the leaders' preferences were never used; the totals barely moved
(seeds 1-24: techs 30.9 -> 30.5, religions per game 3.9 either way), but the civs now head
for their own (seeds 1-8: the Octopus Overlords founded by evil Balseraphs, Calabim and
Doviello, where the first-come order gave it to whoever was left). Without the defense goal the
plan reached 30.0 techs and 1135 legacy score (alive civs) but lost 378 cities (236 to
barbarians, 142 to civs) and 37 civs (12 with cities at turn 200).

Tried and not kept (seeds 25-72, against the plan without the defense goal: civs eliminated,
techs): Archery as a fixed goal right after the tier-2 goal (23 -> 19, 29.8 -> 26.8), after the
early religion (24, 29.0), after Cartography (25, 29.5); the plan's bonus scaled down by
military pressure, to 75% / 50% / 35% at pressure 4 / 5 / 6 (16, 27.4).

**Guns vs butter: siege research (`research::siege_offense`).** Catapult-class siege engines
crack city walls (bombard, collateral) but have low raw combat, so the score's military terms
(attacker/defender strength) never pick their tech -- Construction was chosen about once a game
where Archery was chosen fifty times, and civs ground against walled cities with no answer. A
contextual goal (the user's guns-vs-butter hunch) can route a civ toward its siege engine: when
its campaign is marching on a walled or well-garrisoned rival city that needs siege
(`campaign::needed_force().siege > 0`) **and** it is decisively stronger than that rival -- the
same `TOTAL_WAR_RATIO` (power at 140% of the target's defence) diplomacy uses to commit to total
war -- the nearest researchable step toward the engine is beelined (score `SIEGE_SCORE`, above
the economy plan, below the survival `defense_goal`). A defensive, parity, or underdog civ, and a
barbarian target, keep their research on economy. The siege engine is found data-drivenly
(`production::siege_engine`, which production's `Role::Siege` asks too: bombard or collateral damage
and a default AI of city attack or collateral, so not the Berserker), and the goal is the one the
least research away.

The gate is the finding. Measured on seeds 1-16, 690 turns, against the AI with no siege goal
(captures per war = conquest conversion; techs at fixed turns = economy; final power/empire =
domination):

| vs no-siege baseline | every offensive civ (ungated) | strength-gated (kept) |
|---|---|---|
| captures per war | +19.3% | -4.8% (noise) |
| techs @ turn 300 | -7.2% | +1.0% |
| techs @ turn 450 | -8.4% | +4.8% |
| final power | -7.7% | +0.9% |
| avg max empire | -5.2% | -0.5% |
| civs eliminated | ±0% | -9.1% |

Routing *every* offensive civ to siege works as a weapon -- wars convert far more decisively
(+19% captures per war, and mid-game power at turn 300 rises ~11%) -- but it is a losing
guns-vs-butter trade: the research a civ spends beelining siege (-7% techs by turn 300) compounds
against it, and by the endgame its power and territory are down ~7%. Lowering the beeline's
priority did not help (`SIEGE_SCORE` at 0.6M instead of 1.5M: still techs@300 -6.5%, final power
-7.4%) -- the civ pursues siege until it has it either way, so it pays the same research; only
*when* changes. The conversion gain and the economy cost both come from the same civs, the
near-parity attackers who must crack walls, so tuning cannot separate them.

The strength gate separates them by excluding that population: a civ decisively stronger than its
target resolves its war fast enough for a cracked city to pay off before the research deficit
compounds. That gate is non-regressive (economy and power flat-to-up, 9% fewer civs eliminated),
but it fires rarely -- about one to three times a game (`FFH_AI_TRACE_TECH`): by the time a civ is
that dominant it has usually already teched past Construction, or its targets are too weak to need
siege. So the validated guns-vs-butter answer is **butter almost always wins** -- the civs that
most need siege are the ones that can least afford its research -- and the AI now reserves a siege
beeline for the rare dominant attacker who can. The ungated version is kept out; the gated one is
kept in as the holistically-correct (if seldom-triggered) policy, strictly better than a baseline
that never deliberately chose siege at all.

### The state religion (`empire::religion`, `research::faith_value`; 2026-12-23)

A civilization adopts the religion of most value among those in its cities. In civic points:

- **Its hold** (`religion_hold`): 10 a city it has reached, 20 for its holy city, and the leader's
  liking, 0 to 100 (`religion_weight_modifiers`; FFH2's AI drew its favourite religion from them).
- **What only its followers may use** (`faith_value`): its civics over the best other civic of the
  category (`CivicChoices::of_faith`); the best of its soldiers and priests, and each hero, by the
  hammers their strength is above our best troops of no religion (`unlocks::faith`, which previews
  them with that religion as the state religion: `Preview::faith`); its buildings. The units we have
  or are training count too: without them the Council of Esus lost its worth the turn Gibbon Goetia
  was ordered, and the civilization left it and came back every ten turns.
- **What a technology still blocks** counts by how soon we could have it (`faith_share`): all of it
  when known, half when the research takes the horizon, none past twice that. A technology that
  itself needs the religion (the Infernal Pact, Arete) counts as open.
- **Leaving a religion** costs 15 (5 for a Spiritual leader), the anarchy's output and the hammers
  of the units that leave, over the horizon (`conversion_cost`), and the other religion must be worth
  half more than the current one (`RELIGION_MARGIN`).
- **A civilization that has changed its religion keeps the new one** for two horizons
  (`RELIGION_KEEP`, 60 turns at Normal; the deals' `ai_religion_timer`). The first religion can be
  left at any review. The worth of a civic that gives happiness swings with the cities' caps:
  Guardian of Nature was worth -113 to 3263 to one civilization over 150 turns.

### Inspiration (no AI of its own yet)

The rule: docs/PORTING.md, "Inspiration" (each window draws 3 Inspired techs per civilization; an
Inspired tech and its chain research 100% faster until the next window). Nothing is chosen, and
the AI has no step for it yet (left out on 2026-12-05 because other AI work was under way in
another session): the research score sees the faster research on chain techs through
`tech_plan::effective_left` (`player_tech_research_bonus_percent`), and nothing more. The research
paths' step in the research plan and the commitment (`research_path.rs`) are gone. `ffh stats`
reports each civ's `inspired` (its Inspired techs of the window) and `late_techs` (known techs of
base cost over 3000).

The research paths (doctrines) it replaced, for comparison. The AI committed on its first turn to
the path its civilization was built for. Measured on seeds 1-24 (5 AIs, small map, 500 turns), `FFH_AI_RESEARCH_PATH_OFF=ALL` against
the default, paired by seed (one path for the rest of the game, no resource grants, no Shadow
path):

| | off | on |
|---|---|---|
| late (medieval) techs per civ, turns 300 / 400 / 500 | 0.60 / 3.57 / 8.32 | 1.26 / 4.93 / 9.83 |
| civs with a tier-4 tech (Warhorses, Strength of Will, Mithril Weapons, ...) at 300 / 400 | 18% / 61% | 30% / 76% |
| share of its path's late techs a civ knows at 300 / 400 / 500 | 2% / 11% / 34% | 14% / 59% / 78% |

Civs knowing every tech of their path: 3% / 34% / 59% at turns 300 / 400 / 500. The research known
is worth more (sum of the known techs' costs +36% at turns 300 and 400, t 4.8 and 2.6) and the
civs are stronger mid-game (power +21% at 300, t 2.4). The cost: more wars (599 declared against
536, 63 cities razed against 44) and a smaller world later (population -6.2% at 400, t -1.9;
cities -3.5%, t -1.6). With sequential paths (a new one once the last was complete, before the
owner made the commitment permanent) late techs at 500 were 11.8 a civ; with the resource grants
(format 23) population was flat. Resources, measured with sequential paths: committed civs that
can field none of their path's late units for want of a resource, at turns 100 / 300 / 500: 17% /
14% / 14% with `FFH_AI_PATH_RESOURCES_OFF`, 16% / 13% / 10% at the 60% weight (mostly the arcane
civilizations' Archmages without Reagents), 0% / 0% / 5% at 25%.

## Settlers and escorts (`expansion.rs`)

`settler_choice` (when a city builds settlers, item 5 above) and the settler role live here.
A settler never leaves a city alone: a city founded without a defender trains one at one or
two hammers a turn, and the barbarians took such cities within a few turns of founding.

- **Escort**: the settler takes a fighter from its plot (field units first, else a garrison
  unit the city can spare: two defenders stay in the capital, one elsewhere, and the rest
  must still hold the visible threat), a second one when the best site needs more; never one out
  of another settler's group, nor one that cannot move (Held, entangled). Once per
  turn (`prepare_escorts`), while a site is left, a city 3 turns or less from a settler, or holding
  one that waits, with no fighter to spare trains, right behind the settler or, once one waits, first of the city's own orders, the cheapest unit that defends at least 70% as well as its
  best one (by the ratings alone, `city_defense_rating`: a Warrior will do where Archers can be trained), so both leave together; the escort becomes the new city's first garrison. Not a
  national unit at its limit (`production::national_full`): the Skirmisher, 550 to the Warrior's
  375, was otherwise the only candidate at 250 hammers, and civilizations held five by turn 150. Waiting
  settlers also ask single field units within 6 turns to come (`View::escort_requests`). A settler
  that waits in a city because its one escort does not cover the risk (its group marked
  `MISSIONAI_FOUND` on that city) gets a second trained; with two it asks for no third and takes none.
  In a governed city the escort is an empire order, as the settler is, so that no wonder comes between them.
- **An order without a site**: once per turn (`drop_settlers_without_a_site`), while there are more
  settlers, alive and in production, than sites, the orders furthest from done are taken off and
  their cities choose again. One with 3 turns or less to go is finished. The sites are counted at
  the standard lowest value (600), not the one costs and war plans raise for a while.
- **A city no settler can leave**: the sites are counted for the whole landmass, though a border or
  mountains may lie between. A settler of an earlier turn that holds in a city with nowhere to go, or
  waits there for a ship, shows that the next one would have no way either: that city trains none
  for the landmass (`shut_in`), and an order under way there goes once that settler is over 10 turns
  old. Other cities go on. A settler that holds calls for no escort.
- **Risk**: each reachable site's risk is the worst danger on the way the rules' path finder takes there
  (`way_danger`; until 2026-12-31 on the straight line, so a settler set out round a mountain or a bay into
  a danger it had not counted, turned back, and set out again), or twice the danger at the site (the new city
  has to hold it). A settler on its way counts only where it stands and where its turn ends, so it goes on while
  the danger is far ahead; back in a city the whole way counts again. A settler goes only where its
  escort's defense covers the risk; with none it waits in the city (up to 10 turns, then it
  goes only where nothing can reach it; an escorted one then accepts twice its escort). A
  settler in the field whose sites all turned dangerous walks back to the nearest city it has a way to.
- **Target**: sites within 10 turns, or within 30 when there is none and one is left on the
  settler's landmass, are scored value / (turns + 3) and re-planned every turn; the site the
  settler was walking to (kept as the group's `MISSIONAI_FOUND` plot, saved with the game)
  scores 1.5x, so settlers no longer flip between sites of similar value. The best site must have a
  way by the rules' path finder, danger aside (`best_with_a_way`): the flood walks over
  unrevealed land, where a mountain or a closed border may lie. A site without one is passed over for the next; with
  none left the settler goes overseas or holds.
- **A poorer site** (since 2026-12-27): costs and war plans raise the lowest value of a site (600, up to
  eight times that) for *training* settlers. One already trained takes any site worth 600 once its landmass has none
  above the raised value, or across the water (`sites::lasting_sites`, `sites_by_ship`), under the
  same rules of escort and risk.
- **No site at all** (since 2026-12-27): the settler walks to the nearest city and waits there. At 20 turns
  old, having stood still 5, with no site on its landmass and no way overseas, it is disbanded
  (`no_use_left`) and its escort goes back to service: idle settlers cost support for 100 turns and more,
  and one alive keeps us from training another for a site overseas. The last one, in a city, stays while
  sites across the water are left that no ship of ours reaches: its city would train the next at once. Before, only the Mercurians did.
- **First city**: when the "clearly better" site the first settler (or the last settler of a civ
  without cities) heads for turns out unreachable -- the rules give an AI group that cannot fight
  no path into or through danger (`path_dest_valid`, `pathValid`), a wider danger than this AI's
  map -- it founds where it stands. Before, it retried every turn and the civ never had a city:
  5 of 6 such civs in seeds 1-100 were eliminated by turn 300. On seeds 801-944 the fix changed
  8 of 144 games; 5 civs that died without a city now stand at turn 300 with 1-9 cities and 14-29
  techs (all games: legacy +0.6% at turn 300, eliminations -8%).
  A civ without a city looks for sites within 3 plots of its settlers, then 7, then 14, on the
  landmass each stands on, and stops at the first distance that has one (`sites::compute`). Where no
  city can stand on the settler's own plot it walks up to 10 turns to a site, not 3.

Measured over seeds 1-48 (6 civs, standard, 300 turns) against the version without them:
settlers destroyed 50 -> 28, cities razed 38 -> 32, cities captured by barbarians 77 -> 71,
techs at turn 300 19.6 -> 19.8; each part matters (without the forced wait captures were
104, without escort production 112). Cities per civ are unchanged (2.1 at turn 100).

Tried and dropped (same seeds): two settlers at a time for one or two cities, sites within 5
plots of our cities, the capital giving up its second defender as an escort, settlers at size
2 or before the first worker, deferring buildings while a city grows toward a settler, and
chopping forests while a settler is built (C++ `bChop`; the workers now chop for settlers,
measured flat, "Chops" under Workers). The fastest mix had 2.4-2.5 cities
per civ at turn 100 (4th city at turn 131 instead of 150) but 0.8-1.4 fewer techs and fewer
points at turn 300, the same number of cities by then, and more cities lost to barbarians,
also on top of the finance and research changes. Re-measured 2026-10-21 with a per-civilization
switch, everyone and one civilization against the rest (held threats no longer stopping settler
production, a settler per city, fewer capital defenders, no buildings while growing toward a
settler): no gain either way; docs/AI_LOG.md, "Expansion: the expert opening". The rules couple barbarian cities to ours:
`createBarbarianCities` starts once civs average two cities and its target grows with the
number of civ cities, so faster expansion brings more barbarian cities sooner.

## Workers (`workers.rs`)

**Workers are units again** (2026-11-28, docs/EMPIRE.md sections 5 and 6; from 2026-11-09 to
then the cities' work crews did their builds, docs/WORKS.md). The AI's routine is the one it had
before the crews, restored:

- **Training** (`production.rs`): the first worker once a build is possible (a city of size 2, or
  one that grows slowly, the garrison held); work boats for the sea resources of our cities that
  nobody improves (at most one a city); more workers up to `worker_target` (one a city up to
  two, one more for every four worked plots without an improvement, at most two more than there are
  cities, so workers do not starve the early field army);
  both counted on the city's own landmass (`production::Land`, since 2026-12-23: no worker of the AI
  crosses the sea; a Causeway, or a strait for a team with Ferries, joins two), so a colony overseas
  trains its own;
  workers before soldiers when nothing is left to build (`fallback`). In a city run by hand the
  ladder trains them. **In a governed city** the governor never trains one (docs/GOVERNORS.md,
  "Empire orders"): the same ladder, asked by `governor::turn` in the capital and the three most
  productive governed cities, places the worker as an empire order (`place_empire_orders`,
  `empire_order`); a work boat comes from any safe governed coastal city, and the first worker of a landmass with none
  of those four cities from its most productive safe one of size 2 or more. Slaves work as workers
  (half a Worker's rate) and are not trained.
- **Moving** (`workers::worker`, below), for the AI's workers and Slaves, none to a tile another worker
  has orders to build on, chosen this turn or on an earlier one (`workers::jobs`), nor to one on whose way
  the turn would end where the worker flees from (it takes its next job, or stays where it stands until the
  danger passes; `workers::flees_on_the_way`). A build's time is what is left of it on that plot at the
  worker's rate by the rules. Work boats improve
  their resources and are used up; the Lanun's boats cast the Pirate Cove (`civs/lanun.rs`); the
  Doviello turn into Beastmen only the workers beyond the `worker_target` of the land they are on (`civs/doviello.rs`); a
  Trading Post is a worker's job while we own the Frontier Charter (`cards_economy.rs`; for the land
  and the resources around it, not the one under it, at the best site a worker has a way to, and no worker builds over a post), and, with
  the Siege Engineers' Guild, Siege Lines the job of the nearest
  worker of ours within 6 turns of a stack of four besieging an enemy city (`cards_map_rules.rs`;
  no soldier builds). Idle workers beyond twice their landmass's need are disbanded while unit support keeps
  research down (`finance::disband_workers`).
- **Automation** (`automation.rs`): a human's worker automated by choice (`AUTOMATE_BUILD`, `NETWORK`:
  routes and resource connections only, `CITY`: its city's plots), and every worker a governed
  civic automates (a human's or the AI's), run the same routine. The AI moves its own workers
  whether or not the rules call them automated (its pushes are not the owner's orders).

Measured at the return (docs/WORKS.md, "Measures (2026-11-28)": 64 games against the crews):
improvements worked per civilization 6.1 / 25.6 / 34.9 at turns 100 / 200 / 300 (crews 7.3 / 34.2 /
45.6), with 2.5 / 5.7 / 4.0 workers; military a quarter lower at turn 200; cities taken by
barbarians 334 (crews 173). The civilizations under a governed civic at turn 200 (384 of 434)
work 27.3 improvements with 5.9 workers: their workers come from empire orders.

A worker floods 8 turns of reach and scores every (plot, build) in our cities' radius. An
improvement is worth what the plot's working city's citizens work with it over what they work
without it, from the turn it is done (travel and build time) to the horizon (20 turns at
Quick), growing as the rules grow it while worked (a Cottage's stages at the game's speed), its
yields as the rules give them (the cleared feature gone, a Financial leader's threshold), in
building points read at the hammer's rate (`workers::improvement_value`,
`valuation::plot_change_points`; Phase 4b, 2026-12-07, docs/AI_LOG.md, "Worker jobs by what the
citizens work"): a plot no citizen would work within the horizon is worth nothing, where it
used to count at 60%, and a Cottage's town counts only for the turns it is worked as one. A Fallow
owner's plots give no food, and its cities do not grow by food. A commerce goes through the
empire's slider and the city's commerce modifiers (`valuation::commerce_points`: research at the
beaker rate, gold at `gold_points`). The food is not derived: the flat building weight (200 a food
a turn), every turn, and half that (`FOOD_POINTS_AT_CAP`) in a city its caps stop, five to ten
times what a building's food in the same city is priced; the growths it brings within the
horizon, or the flat weight only until today's caps stop the city, were measured and not kept
(docs/AI_LOG.md, "Worker food by the growths it brings, or to the cap": the cities ended 29% and
15% smaller). The commerce at the building table's flat 70 and the full food at a cap traded
Cottages and Mines for Farms, and the cities that fell to barbarians earlier for want of soldiers
rose 78 -> 130 over 24 seeds; with both priced, 78 -> 93 (docs/AI_LOG.md, "Worker jobs by what
the citizens work", 2026-12-08). Until
then: yield change weighted by the working city's needs (food while it can grow, production,
commerce; cottages at two thirds of their grown yield), worked plots fully, others at 60%. A
connected resource adds its value; existing improvements are replaced only for a clear gain
and never one that connects a resource (City Ruins count as a bare tile, `workers::improved`). A chop (a feature removed for its hammers) still
weighs the feature's lost yields by the old needs weights (`valuation::worker_food_weight`,
`worker_commerce_weight`). Roads come from a per-turn plan:
the first and last missing plots of the way between two of our cities on the same landmass that needs the
fewest new ones, over our land or nobody's, around mountains and foreign land (`workers::missing_road`), and
links from improved resources. On nobody's land a worker builds only such a road. Score / (travel + build time). Workers flee when enemies can reach them and skip
plots under danger. The remaining AI-only build bans (`CvGameUtils.canBuild`) exclude forts,
farms for Fallow civs, workshops before Guilds unless Fallow, and windmills under Arete.
Workers can build cottages under Aristocracy.

**Fleeing (`workers::refuge`).** A threatened worker goes to the best plot it reaches this turn:
a city of ours, else a plot no visible enemy can reach, else one our soldiers hold, else the
least dangerous (nearer our nearest city first), and moves there with `MOVE_IGNORE_DANGER`. It
used to walk to the nearest city with a plain move, which the rules' AI path finder refuses for a
non-combat group that starts or ends a turn next to the enemy (`pathValid`, `AI_getPlotDanger`):
54% of the flee orders left the worker where it stood (seeds 1-8), and 808 of the 815 civ workers
the barbarians captured had been left on a plot in danger. Measured against the AI before it: 300
turns, seeds 801-944 (144 games), population +4.0% (t 2.2), legacy +2.7%, research +4.4%, power
+3.7%, land +2.4% (t 1.6 each); full games (seeds 901-948, 48 games) no significant change.
Choosing build targets the rules' path finder can reach (a bounded `group_generate_path` over the
best four) added nothing on top of it (300 turns legacy +1.5% for both together) and was left out.
Training workers only once an improvement is buildable (no early idle workers: -68% idle
worker-turns) measured flat to negative on the same seeds (legacy -1.0%, full games power -10.6%
at turn 300) and was not kept.

**Chops.** A plain Remove Forest is valued only when its hammers go to a city
building a settler, a worker or a world wonder (a chop's 20 hammers count as 10 turns of
production on the plot), less the feature's yields on a worked plot. A jungle gives no hammers:
Remove Jungle is worth the food it costs a worked plot (nothing to a player that ignores food;
its bad health is not counted). Kept: the Ancient Forest, a
feature a civic of ours makes happy (the elves' forests are maintained anyway), a healthy feature
in a city with at most one health to spare, and a city's last three forests. A worker with
nothing to build within 8 turns looks up to 25 turns away (the newer cities) before it waits:
from turn 200 most idle workers had improved everything within 8 turns. Seeds 1-4 at 300 turns:
113 chops (4.7 a civ), 29 more lumber mills, 73 fewer farms. Measured with the governor change
above: seeds 1-24 research +10 (t 1.3), but fresh seeds 401-472 flat (population +0.4,
research +3.6, legacy -5, every |t| < 1; workers alone also flat). Kept as an expert's use of
the forests, not for a measured gain. Valuing every improvement on a feature by the clearing
(the feature's lost yields, its hammers) cost research (docs/AI_LOG.md, "Workers and citizens").

## Field armies (`military.rs`, `campaign.rs`, `combat_sim.rs`)

Each army group is a stack; per decision, in order (the main steps; every step is a job with its
own executor, `military::JobKind`, run in `military::army` in this order, the full chain listed in
docs/AI_ARCHITECTURE.md, "Build status", 3a):

1. follow through a group attack the rules queued (`ai_group_attack`);
2. become the garrison of an undefended city of ours it stands in: its weakest soldier does, never a
   hero, nor a siege engine or a summon beside a soldier; a hero without a soldier holds the city that turn and stays in the army;
3. merge the other stacks on its plot, each whole while they fit in 8, the largest first; in a city of
   ours, fill up from a stack no larger than itself (never from a larger one: stacks that had played
   were robbed by the next; nor from the main army or a commissioned one; a healing stack, an escort and
   a mustering army are left alone; only
   units with full moves, and none that cannot move:
   the Tower of the Elements' Held guardians serve in no army, and `units::play` takes a Held unit out
   of a group that can otherwise move);
4. take an enemy city at war, plan or not, that it reaches this turn and finds empty, or that is
   next to it and that it clearly takes: the siege estimate with the march reserve and odds the
   assault goes on with (`opportune`, once switch `CAPTURE`; More Naval AI's `AI_stackAttackCity(1,
   160)`; the targets of our operations are left to their strikes while they are defended);
5. attack an adjacent target worth it (never a civ city outside a war plan, nor the target of
   our siege operation, which is left to its strike);
6. heal (`heal`, round 7f; More Naval AI's `AI_heal`, fitted to our small stacks; before it, a
   stack healed where it stood when one unit was over 35% damage and it was safe): in one of
   our cities the wounded (20%+ damage, the field rule's threshold, so a stack leaves a city only
   in a state the field rule accepts: with More Naval AI's 30% it walked out and back each turn,
   "Forks of the healing rule" below) split off and heal while the rest go on (when the head is
   the wounded one, the healthy part leaves in a new group that keeps the stack's operation and
   its saved mission: docs/AI_LOG.md, "The military allocator's defence job"); in the field
   a stack committed to a siege stops only when more than half of it is hurt (20%+ damage), and
   only where healing is better than 10% a turn (our land or a city, not neutral or enemy land),
   else it walks into a city of ours within two turns or onto our land within one (where most of
   its hurt units heal at all: not Automatons without a Forge, nor a besieged city), else it
   carries on; a loose stack heals where it stands for one unit over 35%, as before (walking it
   home let raiders run: Round 7b); never a stack about to strike, nor one a siege leaves hungry
   (it cannot heal);
7. defend a city of ours: first the military allocator's jobs (`military_alloc.rs`), planned once a
   turn before any unit moves. A besieged
   city (a besieger next to it; not wild animals, which enter no owned land:
   `military_alloc::besiegers`) takes the stacks standing in it and the nearest groups offered
   within 5 turns until its soldiers (not the stacks about to march off on an operation, a raid, or to
   a seal) have twice the besiegers' force, and nothing when
   everything in reach has less than that force (docs/AI_LOG.md, "Siege relief": where it fires
   the city was lost 7.0% of the time against 12.7%; two barbarian falls in three are of a
   city outmatched in reach). Then
   a city at Layer 1's alarm that draws field stacks, gathering operations' groups and garrison spares
   standing in it within 2 turns, the fewest that bring its `lost_with` under the bar; its
   groups go there and are not asked again below. Then the peril rule for the other stacks: a
   city of ours in peril within 5 turns, a besieged one first (a stack marching on a siege turns back
   only for a besieged one). The allocator in
   place of the peril rule for the cities it priced lost more cities where it held stacks back
   (docs/AI_LOG.md, "The military allocator's defence job, bounded");
8. escort a settler that asks for one (single units);
   (before it, a stack its operation has no use for raids another city near: docs/RAIDS.md, section 9);
9. its siege operation (below), if the stack is committed to one: at war (or while preparing
   one) always; against a barbarian city once the force is gathered, or to step back from it;
   (after it, a vassal's Defend or Support waypoint, and a commissioned army's muster:
   docs/VASSALS.md, docs/MUSTER.md);
10. keep its Raid order, if its army holds one, while the guard would stay in ("Raids" below);
11. hunt the best barbarian/animal/lair target within 6 turns it can take (entering an empty
   lair destroys it; an empty enemy city at war within 2 turns is walked into, once switch `CAPTURE`);
12. as a reserve (`reserves.rs`, "Reserves" below): relieve a besieged city of ours beyond the
    allocator's 5 turns, else cross to where the war is, else look for the enemy's cities;
13. join a bigger stack within 3 turns (not one on land a raid war closes to it), else at war the main army ("Armies" below), else walk to
    raid an enemy city within 8 turns (docs/RAIDS.md, section 9), else raid the
    enemy city whose countryside it stands on ("Raids" below), else hold in the nearest city it has a
    way to, by land or in boats (`units::walk_to_a_city`, also for spare garrison units, waiting explorers, and idle
    workers and settlers; since 2026-12-23), or where it stands when there is none.

These walks (the hunt, the defence of a city, an escort, a waypoint, a muster, gathering, the main army,
healing and the way home) go one turn at a time, as the campaign's do: the rest of the path is dropped
(`military::walk`), and the stack decides again next turn. Where it goes is saved with its group
(`walking_to`): an idle stack goes on to the city it set out for, and an event's site with a stack on its
way draws no second one. On its way home it sets out for no barbarian city or held lair again before it is
there: the odds read from afar can be better than beside the place, and a stack went to and fro between the
two for 40 turns. Only crossings in boats keep their order.

**Reserves** (`reserves.rs`, since 2026-12-27; decision `reserves`). At war, a stack that neither the
operation nor anything near it wants:

- *Far relief* (`relieve_far`): goes to the nearest besieged city of ours within 12 turns, by land or in
  boats, that lacks twice the besiegers' force, when the units there, those on their way, and the
  reserves within 20 plots together have at least the besiegers' force (the allocator's two bars). A stack
  in a besieged city of ours stays in it: it is no reserve, for this job or the next two.
- *Reinforcement* (`reinforce`): the campaign has a target (`campaign::Wanted`) and the stack has no way
  to it by land: it stands on another landmass, or a third team's closed borders shut it in. It goes in
  boats to a city of ours within 10 turns that has a way to the target and stands within the campaign's 24
  plots of it, while the operation and the
  stacks on their way hold fewer than twice the units needed, plus 2. The target counts also while no
  stack of ours can reach it yet. Not with an enemy warship in sight within 3 plots.
- *Scouting in force* (`look`): at war, no city of an enemy known in the campaign's reach: one stack of 4
  fighters or more goes to the nearest plot known as the enemy's land beside unseen land, within 20 plots
  of a city of ours, until a city shows and the campaign takes over. It reads only what the player
  has seen.

At sea, in boats or walking on water, such a stack keeps its goal (its group's saved mission; `at_sea`), and on an
island on its way too (`stranded::go_home`), unless a warship comes in sight:
then it makes for the nearest city of ours (`naval::in_boats`).

**Deciding an attack** (round 7g). Every attack in steps 1, 4, 5 and 10 and a landing's
assault (`naval.rs`) is decided on the simulation of the group attack
(`military::field_sim`: `combat_sim::simulate` in the rules' own attacker order,
`AI_getBestGroupAttacker` with its `AI_attackOdds`, against the defenders we see) as an expert
decides (`military::field_go`): attack when the attacker the rules send has good odds (65%, 75%
for a hurt stack, the hunt's target included); wear the defenders down at worse odds only when the stack clears the plot
(every defender 80% sure to fall) and the kills are worth more than the expected losses
(`gain`: `combat_sim::worth` = cost or 15 hammers a strength point, whichever is more, plus a tenth
per experience point; raiders -- any enemy but animals -- on our land or within three plots of one
of our cities count four times their worth, since left alone they take the city); a city to
capture (an opportune capture, a landing) when it falls. Before: `assess`/`attack_ok`, the best odds of 65%, or every attacker's
odds against the best defender at full health plus a third of a kill for each lost fight,
whatever the defender's strength -- it sent four Warriors at a Griffon at 1% and
six units at an Elephant at 0.2%. A pure trade rule (attack whenever the kills are worth more)
lost units early, and the same rule with raiders at face value lost cities to the barbarians;
both were replaced (docs/AI_LOG.md, round 7g).

**On the forecast** (switch `FORECAST`, on; `FFH_AI_FORECAST_OFF=ALL` plays round 7g's rule
above; barbarians always do). Every field attack (steps 1, 4, 5, 10, a landing, and
`units::attack_adjacent`'s explorers, sorties and aggressive units) and the strike are decided on
the rules' battle forecast (`forecast.rs`, docs/CALIBRATION.md): the battles the units that would
fight (every unit of ours on the plot that can attack: one auto formation of the pool's best five
places, then auto formations of the units left, the reserve, every unit once; at a city, since
2026-12-23 for every attack and not only the strike, the assault that presses on, below) fight
this turn, `p_take` the chance the plot falls. (The waves gave a stack sure to beat every defender
no chance to take the city: its last battle emptied it and no unit was left to walk in.) A real
battle fields one squad (the order names none, so the strongest fights; docs/ENGAGEMENTS.md,
"Squads"), and the AI's squads are the snake auto-sort's
(`squads.rs`): since 2026-12-30 a stack of 8 fights as 5 and 3, as the forecast has it (two squads
of 4 before). Measured 2026-11-23, the gap this leaves is small (docs/AI_LOG.md, "Five wrong
uses of this game's own rules", item 4). The same shape as round 7g, the bars meaning what they
say (`military::field_rule`): attack at `p_take` 65% (`TAKE_BAR`; 75% for a hurt stack), or 50%
(`TRADE_BAR`) when more of their units are expected to fall than ours, raiders near our cities counted four times (`RAIDER_KILL_PCT`; not
animals, nor the guards of a seal, who stay on its site); a city
to capture at 65% (`CAPTURE_BAR`); `attack_adjacent`'s own bars (75% explorer, 80% sortie, 50%
aggressive) read as `p_take`. Nothing to fight (the rules' defenders, where we see the plot): go. A
hero or veteran of the pool whose chance to fall is above its `precious_bar` allowance holds the
attack (the forecast fights every unit of the plot, so the gate reads each one's fall, not the
first attacker's odds). Strike (`campaign::strike_forecast`): on the forecast of the assault
that presses on (`forecast::decide_assault`, Phase 1c, 2026-12-06: a unit that fought the city
fights it again, up to 3 battles a turn, each battle the plot's strongest squad, as the rules
play it; the waves play each unit once and a plot's units as one force in the auto formation, and
of the decisions the two forecasts split on the waves went where the assault holds 201 times in
250), the phase strikes when the adjacent ring takes the city at
65% (`STRIKE_BAR`; 55% for the conquerors, `BOLD_STRIKE_BAR`) or wears it down at a trade in our
favour (`Est::trade_favours`: a guarded city seldom falls in one turn's battles), decisively at 90%
(`DECISIVE_BAR`: a probe opened by our casters; a ring that does not wait for the stacks one plot
out); once started it goes on at 65%, or 50% with the better trade, on the same forecast (the
estimate that starts a strike must be the one that continues it). Under engagements an order
from a plot is one battle of its strongest squad (the AI names none), so the old order of single
attackers (collateral first, raised dead, best odds, cheapest sacrifice, heroes last) chose nothing
but the plot: the strike orders each battle from the plot with the most units (the forecast's
order), by a unit of the squad the rules send from there (`fighting_squad`), the one best able to
take the city: the rules move the ordering unit's group in when the battle leaves the city with no
defender, and a unit outside the squad did not fight and moves in only with moves left (in the
base 60% of the battles were ordered so, and 10 emptied cities stood empty; docs/AI_LOG.md, "The
strike on the pressing-on forecast"); the old code is kept for the switch's off side. The
ordering unit leaves its stack to order alone and rejoins it after the battle (2026-12-06): left
alone, the army sync at the battle's end made it an army and a squad of its own, so each battle
took the best unit out of the squad the forecast fields and the later battles fought as fragments
(at 600-899 the forecast read 175 per mille above the rules pressing on from the same state, 136
with the rejoin; at 900-989 153, then 65). The go-on gate, counted at its stops, reads as it
should and is kept (docs/AI_LOG.md, "The go-on gate and the strike's 60-89%, counted; the
launcher rejoins its stack"). A
group assault's next battles (the units the first battle left) are ordered by a unit that can still
attack, out of its group: the group's own order did nothing once half of it had fought, while the
forecast counted the reserve. Cost: a first look at 20 runs (`FAST_RUNS`), the full 60 only within
20 points of a bar (`RECHECK_MARGIN`), the turn's cache, and no forecast when our attack power is
under 25% of the defenders' (`HOPELESS_PCT`). A group that holds siege engines bombards with them before its first battle, which a
unit that is no engine orders alone (the rules turn the whole group's order into a bombard and end its
head's turn: a hero at the head lost its attack). The assault forecast costs 90-170 ms a call on a
large ring (its battle plans, not its runs: fewer runs did not save time), the waves 5-12 ms; on
seeds 1-12 the strike's assault forecasts took 12 s of a 300-turn game, a third of the base's
game time, most of it the phase's ring test, played every turn the ring stands next to the city
(docs/AI_LOG.md, "The strike on the pressing-on forecast"; open). A run of the assault forecast
cut short by its bounds on plans and copies is left out of the estimate (2026-12-06; it had
counted as the city not falling, so the large assaults read 230 per mille low where cut, 13% of
the calls; docs/AI_LOG.md, "Cut runs left out of the assault forecast"). Left on `combat_sim`: the
march and gather decisions (`ok_all`, `ok_near`), the one-turn concentration test, the casters'
share of a decisive strike, the hunt's target pre-filter in `hunt` before the stack is next to it
(judged as if from its staging plot), and the war gate. Measured: "The improvement scheme", item 3.

**Siege operations** (`campaign.rs`): one per player, rebuilt from the game state on the first
army decision of each `play_turn` call (nothing outside `Game` is remembered).

- *Target*: at war (or preparing one), a revealed enemy city within 20 plots of ours on a
  shared landmass; in peacetime a barbarian city within 14 plots. Every order of an operation
  carries its target as the group's mission AI (`MISSIONAI_ASSAULT` and the plot, as C++
  `AI_setMissionAI`; saved with the game). In the Armageddon ending a lifeboat of a rival's, a
  barbarian-held one included, is a target within `ending::REACH`. A vassal takes its master's
  Assault waypoint first, and has no operation of its own against a civilization unless the master
  lets it attack (docs/VASSALS.md). The enemy of a raid war is no target. Nor is a city that none of our
  cities and stacks on its landmass has a way to: peaks, water, and a third team's closed land bar one, the
  land the war itself opens does not (`campaign::Ways`); only stacks with a way are committed. The city with the most
  committed units keeps its place while the force it needs stays within reach (twice our force at
  war, our force + 4 against barbarians); otherwise the best value (400 + 100 per population,
  wonders, holy city, resources, a barbarian town near our cities) for its cost (the force it needs,
  the distance). The value does not read the True Wonder a barbarian stronghold holds
  (docs/CARDS.md, section 1). Without that stickiness the target changed whenever a stack came close
  enough to see a garrison, and stacks walked back and forth between two or three cities.
- *Force* (`combat_sim::simulate`, round 7g): the strike is played out in expected values with
  the rules' odds (fortification, city defense, the attacker's health) as it will
  be fought: the attackers in the strike's own order, each against the defender the rules put up
  against it; a lost fight still wounds (the rounds won before dying),
  a siege engine's win leaves the defender at its combat limit, collateral damage hits the
  other defenders. Until 2026-11-30 the city's defence modifier stood in for its Sentinels, by
  `combat_sim::wall_cut` (the modifier in proportion to the HP the least damaged Sentinel kept
  after three turns of the force's bombards; `military::field_sim` and the crusade Host's cover
  passed it too). Sentinels were replaced by city guards, real units whose HP and defence grow
  with the city's defence (docs/SIEGES.md).
  Since 2026-12-01 the model puts the city's defence where a battle puts it (`combat_sim::pair`):
  a guard counts the whole of it (`Game::unit_guard_growth`), any other defender none of it (the
  modifier the rules' duel gave it is cut). A siege's bombards take three turns of each engine's
  percent off every guard's HP before the attack, with no floor (`combat_sim::guard_bombard`,
  `SIEGE_BOMBARD_TURNS`); `campaign`, `military::field_sim`, the crusade Host's objective and
  `warships` read the same model.
  The force covers the city when every defender is 70% sure to be dead (60% for the
  conquerors, once switch `BOLD_STRIKE`); committing to *march* wants a reserve, every defender 90% sure
  (so stacks do not advance understrength), but a committed force already positioned next to
  or beside the city *strikes at acceptable odds* -- it expects to clear the defenders without
  keeping that reserve (round 7h) -- rather than retreating to muster an overwhelming force
  against a target that only hardens while it waits (a lone unit still never
  qualifies: it cannot clear a city). Unseen cities: 2 + population/5 defenders for a civ,
  1 + age/25 for a barbarian town -- but the force needed to *approach and reveal* an unseen
  target is capped at a scouting-sized stack (not that growing assumption, which otherwise made
  a hardening barb town need an ever-larger force so the army mustered forever and never marched
  to look). Once the stack reaches the assembly ring and the real defenders show, the strike /
  step-back decision above applies. Measured (seeds 1-8, turn 300): barb towns taken 5 -> 8 with
  losses to barbarians flat (8 -> 9) and the economy unchanged.
- *Commitment*: against a civilization, the stacks on the landmass worth their march (`worth_the_march`, since
  2026-12-29; before, all within 24 plots). The march is counted in turns over the ground the stack would walk
  (`Ways::march`: roads, terrain, closed land, its moves). Up to the army the war wants, a stack goes if it fights for
  longer than it walks: a march under half the 30 turns a war is given to take a city (`grand_plan::war_turns`), plus,
  before the declaration, what is left of the longest preparation (40; `longest_march`). Past that army the march must be
  as much shorter as there are too many soldiers. A war under way wants twice the army while the enemy has another city,
  for a second operation (`split`). A stack already on its way is not counted as one too many. For a city the
  ending wants taken (a lifeboat, the Endless Winter's city) the march may be as long as the ending's clock less 8 turns
  for the siege (the winter's own clock for its city), and as the whole clock for a stack already on its way: the clock
  decides the game, and 15 turns left the armies idle at home until it ran out. Against barbarians the
  nearest stacks until they hold twice the force needed (plus those already on their way).
- *Phases*: **Gather** (the force falls short, or the war is not declared yet): at war the
  stacks wait in the rally city (of our 8 nearest the target, the one that costs the army the fewest turns of marching, the march on to the target counted twice: `campaign::rally_city`; a stack without a way there has other work); against a barbarian town they stay
  where they are, hunting raiders and holding our cities (gathering them in one city bared the
  others); a stack next to the city steps back, so single units no longer camp next to towns
  they cannot take. **March**: to an assembly plot two plots out (one that sees the city, then
  the best defense), and wait there. **StepIn**: the force within two plots covers the city:
  the stacks on the assembly ring step next to it (those still on their way come to the ring
  first). **Strike**: the force next to it covers the city: every committed stack there
  attacks in the same turn -- siege engines bombard (`bombard()` orders it whenever the
  mission's own test allows it; in the attacks an engine waits exactly while the rules would turn
  its attack into a bombard, `campaign::attack_would_bombard`: `Game::group_attack_force` makes an
  AI group's attack on an enemy city a bombard while its bombard turns are 1 to 7), collateral
  attackers first while several defenders stand, then units summoned for good (skeletons and
  the like, `magic::raised`: free to replace, they wear the defenders down as siege fodder; the
  owner's call, 2026-10-20), then the best odds when 68%+, else the unit cheapest to lose for the
  damage it is expected to deal (C++ `AI_getBestGroupSacrifice` weighs strength; round 7f), never
  one that would deal under a tenth of a defender's hit points -- while the attackers left still
  cover the defenders left (or the defenders are down to half their health and outnumbered). Up to
  three units follow the victor into the city. Heroes and veterans (once switch `PRECIOUS`; More
  Naval AI's `AI_getBestGroupAttacker`) below their odds (`campaign::precious_bar`) -- a hero's 60%
  plus 1% a level and 5% a Wound (at most 90%; More Naval AI's 85% until fallen heroes returned
  Wounded), a unit above level 4 at 70% plus 3% a level (at most 95%) -- attack last in a strike:
  while another unit can attack, and only in a strike expected to take the city, never to wear
  the defenders down; they count in the force that takes it. (Held out of strikes altogether,
  they turned captures into stalls: "Forks of the hero gate" below.) A group assault
  (`military::assault`) stops when the rules would send one below its odds, and a stack does not
  pick such a target, adjacent or hunted.
- *A second operation* (once switch `SECOND_OP`; More Naval AI's `AI_pickTargetCity` passes over a
  city already targeted by more than max(6, 3 x its defenders) units): when the stacks committed
  at war hold more than twice what the first target (seen) needs, it keeps the stacks already
  ordered against it and the nearest others up to twice its need (six units at least), and the
  rest go for a second enemy city on the landmass that they cover on their own with the march
  reserve, the best value for its cost (`campaign::split`). The assignment sticks through the
  stacks' mission AI: a stack ordered against the second city stays with it while the second
  force still takes it at acceptable odds and the first keeps its need; otherwise everyone goes
  back to the first. (A first version rebuilt the split each turn from distances; the targets
  swapped every turn as cities fell or needs moved, and stacks walked between them.)
- Campaign moves go one turn at a time (the rest of the path is dropped once the moves are
  spent): an AI group on a multi-turn mission gets no orders until it ends, and stacks walked on
  to plots chosen for an earlier phase.
- Stacks past gathering do not turn back for our cities in peril (the threat usually comes
  from the target; turning back halved the cities taken at war, measured), except for a city under
  siege.

Measured on seeds 1-96 (6 civs, standard, 300 turns) against the stack-at-a-time orders it
replaced (baseline -> now): conquests of civ cities (game log) 31 -> 73, per war declared (`ffh stats`,
which also counts cities traded or flipped) 0.99 -> 1.85; conquests of barbarian towns 99 ->
199 (41 of them size-1 towns razed on capture, so `captured_from_barb` rises only 135 -> 172);
civ cities captured or razed by barbarians 221 -> 217 (`captured_by_barb`, which leaves out the
razed ones, 147 -> 165: fewer of the lost cities were size-1 towns); barbarian cities at turn
300 6.45 -> 6.24; lone units next to a city of 3+ defenders (seeds 1-12, `FFH_AI_TRACE` "next to"
lines) 43 -> 0; cities, population, techs and score unchanged; same cost per turn.
The rules (`create_barbarian_cities`) found a barbarian city, in the fog, whenever an area holds
fewer than its unowned tiles / the handicap's `unowned_tiles_per_barbarian_city`, and at turn 300
about half of them stand within 6 plots of a civ city with 6 units inside: out of reach of the
armies the civs field. `FFH_AI_TRACE` prints each turn's operation ("campaign vs ..."), every stack
next to its target ("next to ...", with our army units around the city) and each strike ("strike on
...").

**Raids** (`raids.rs`; the rules and the AI's conditions in docs/RAIDS.md, sections 9 and 12). A
land army at war that would only hold where it stands -- the idle hold of step 12, or an
operation's stack waiting two plots or more from its target (March and Gather waiting) -- takes the Raid order on the enemy city whose countryside it stands on
when the rules allow it, it is not the besieger next to its operation's target, the raid would not
end that city's investment, its forecast share is at least 1 gold, and the sally force's forecast
against its plot is below `RAID_SALLY_ODDS` (asked last, once per stack and plot a turn). A raiding
stack keeps the order by holding (step 10, and the same hold points) until a branch above the hunt
moves it (a move ends the order by rule), the sally force's forecast reaches `RAID_SALLY_ODDS` (it ends
the order and decides again), or it stands next to its operation's target in a Strike, StepIn or
March phase (it ends a raid on that city: it is the besieger there). The AI's cities keep the
rules' `Favoured` posture.

**The old assault estimate** (`military::assess`), which now decides only for a crusade's Host
(`crusade::host_attack_ok`, with lower bars): for each attacker, the rules' combat odds against the
defender it would face; the stack's expected "kills" are the sum of the odds plus a third of the
rest (a lost fight still wounds) plus collateral. The Host attacks at best odds of 55%+, or at 25%+
when the expected kills come to nine tenths of the defenders. Its assault, as `military::assault`,
attacks repeatedly through `MISSION_MOVE_TO` with `MOVE_DIRECT_ATTACK` until the plot falls or the
odds turn bad, and moves in.

## Naval (`naval.rs`)

- **Seas and Patrol** (docs/NAVAL.md, phase 2, 4.8): what warships do under the sea rules is
  `warships.rs` (below, "Warships"): blockades, guards and posts are the Patrol of named seas. A
  ship out of range, or a warship carrying nothing worn above half the maximum, makes for port
  first (`warships::to_port`). Invasions go only at a coast whose lane is open
  (`naval::way_in_range`).
- **Outposts** (docs/NAVAL.md, phase 4, 9.4; `outposts.rs`, a rules change's AI): an outpost
  at full size with an open lane is raised to a city while at peace with every civilization and
  holding three times the cost in gold, one a turn (`outposts::turn`). Warships guard the seas our
  outposts' lanes pass through (`warships::guard`). The AI founds no outposts since the Colonist
  was removed (2026-11-29, `6fcd804a`; Settlers can found them by rule, but the settler logic
  looks only for city sites); until then a safe port trained a Colonist for an outpost site (a
  resource we lacked, a far-shore resource or a mana node within its 8 plots; at most 3 outposts,
  from 3 cities) and it sailed there when the lane was open. Not built: a garrison sent to an
  outpost.

- **Fleets** (docs/NAVAL.md, phase 3, 7.3): the AI's ship groups become fleets through the rules'
  sync (a ship at sea is a fleet of its own). `warships.rs` gives a fleet the Patrol standing order
  of the sea it decides to patrol, and an Escort order of a loaded assault transport at sea that
  has none (ended when the cargo is gone or the escort worn, out of range or hurt); a fleet that
  decides again leaves its order first. Its armies' logistics (`armies.rs`) and tactics leave
  fleets out. It places no ship orders for a fleet and sets no waypoints.

- **Overseas sites**: when no site is left on a landmass where we have cities, `sites.rs` also
  scores the coastal plots of other landmasses within 14 plots of our coastal cities (farther when our
  range at sea is, with the step ashore). While a site is
  left at home that a settler has no way to, the settler, the ship that carries it, and the settler
  once ashore still know them (`sites::sites_by_ship`); training settlers does not.
- **Settling in boats** (`expansion::settler_in_boats`; docs/NAVAL.md, 3.2): a settler with no site it can
  walk to, and no ship in port that takes it to one, crosses in boats once its team knows Sailing: to the
  site of best value / (turns + 3) that a path over water in our range reaches in 15 turns. It takes an
  escort from its plot as on land, and waits in its city for one (up to 10 turns), or for a second when
  the first does not cover the danger at the site. It does not leave a city with an enemy warship in sight within 3
  plots, nor for a site with one. At sea it decides again each turn, and goes home when no site is left
  (`naval::in_boats`). Production trains such a settler without a transport when a site can be reached
  so (`naval::boats_reach`).
- **Settling by sea**: a settler with no site it can walk to and no crossing in boats, while there is one on the coast of
  another landmass (also one where we have cities), goes to the nearest coastal city it has a way to and boards a transport there (`loadUnit`, its escort too when there is room)
  that takes settlers and reaches one of the sites by a way the rules find (`ship_site`); production
  builds the transport (`UNITAI_SETTLER_SEA`; Trireme, Caravel, Galleon...) in that port unless there is
  a ship for that settler (`ship_for_settler`): one in training, or one that takes settlers (not an assault
  ship or a sea explorer, no army aboard; also one out with another settler), can come to the port and reaches a site from
  there. Where the ship the port would train reaches no site either (`new_ship_serves`), the settler
  does not wait for one, and none is built.
  The transport floods the sea (25 turns), sails next to the best site it can reach and
  moves the cargo onto it (what C++ `groupAmphibMove` orders); the settler founds on its next
  turn. The empty transport that is soonest at the port where a settler waits, of those that take
  settlers, fetches it, also while an invasion gathers (`fetches_settler`); the others wait in port or go to
  the assault. Cargo a ship has no plan for, a settler with no site in its reach too, is unloaded in port.
- **A ship nobody can build**: the settler's wait is its group's `MISSIONAI_LOAD_SETTLER` (as
  in C++; `naval::settler_waiting`, which production, research and empty transports read: a settler
  that only stands in a coastal city calls no ship). While one waits and no port of ours can train a
  transport (`city_can_train`: the Trireme also needs Bronze Working and copper), research takes the nearest step toward the
  transport a port could train soonest (Optics for the Caravel without copper) next, at
  siege's score (`research::transport_step_tech`). Before, research counted Sailing alone as
  having a transport, and settlers waited in port up to 159 turns. Seeds 1-16, 300 turns:
  settler-turns in port with no transport possible 395 -> 188, settlers that sailed 11 -> 16.
  Fresh seeds 801-944 at turn 300: overseas cities +62% (t 3.4), legacy score +0.9% (t 2.3),
  techs +1.6% (t 2.9), power +2.5% (t 2.6), with the leading civ 1.3% weaker (t -2.4): the
  stuck civs catch up. Full games (seeds 901-948, 48 games): no significant change (supremacy
  wins 9 -> 6 on 901-916, 14 -> 14 on 917-948).
- **Sea explorers** (`UNITAI_EXPLORE_SEA`, one at a time) reveal coasts while our land is full
  and nothing overseas is known; when nothing is left to reveal that it has a way to, one that can carry becomes a
  transport, and no other is trained near a ship of that type that found nothing (`naval::no_goal_for_explorer`).
  A Maelstrom they know is never their goal. No settler or army boards one; with cargo aboard all the same it
  becomes a transport at once.
- **Work boats** improve sea resources in our borders (one per unimproved resource, at most
  one per city at a time). A resource of no use to us (Fish, Crab, and Clam for a player that ignores
  food) counts only by the hammers and commerce its improvement gives a city of ours.
- **Amphibious invasion** (`amphibious_target`, `UNITAI_ASSAULT_SEA`; switch `INVASION`,
  `invasion.rs`, 2026-11-11, **off by default**: `FFH_AI_INVASION_ONLY=ALL`; the rule in play is
  the one under "Switch off" below, and why is in docs/AI_LOG.md): a civ ships an army across water to take an enemy city on a
  landmass where it has no city (the siege campaigns only target landmasses we already hold a
  city on). The candidates are the overseas enemy (or barbarian) cities -- revealed, coastal, on
  a landmass with no city of ours, within 24 plots of one of our coastal cities, whose weakest
  defender our best trainable attacker can beat (`can_take_city`) -- ranked by value (population,
  wonders) for cost (force, distance), the city we are landing near or a fleet of ours sails for
  first. An invasion sails only when it can take the city, lands together and takes it, or is not
  launched:
  - *The force* is what the rules' battle forecast says takes the city (`invasion::plan`): the
    smallest prefix of our army in commitment order -- the units already aboard in the staging port
    (the coastal city nearest the target whose ships can sail to its coast), then the army on the staging landmass strongest first,
    then units elsewhere standing in for attackers the port will train -- whose battles from the
    landing plot on their next turn (`ForecastTurn::Next`: they land, then attack) take the city
    with a chance of at least `BAR` (70%), against the garrison we see plus the enemy units that
    can join it in the turn ashore (`enemy_support`: a civilization's land units within
    `ENEMY_REACH` (6) plots and their moves times `SUPPORT_TURNS` (1); none for a barbarian city,
    whose units roam), and half as many again (`FORCE_MARGIN_PCT` 50%, at least one more: what the
    port cannot see, the garrison growing while the fleet sails). Before the war the battles are
    forecast as fought once it is declared
    (`WarTest::DeclareWar`, threaded through `Game::engage_forecast_waves_war`). Beyond the army we
    have, the force is our candidates scaled by the defenders over the forecast's kills
    (`EXTRAP_PCT` 125%). The garrison is read where the AI may read it (`view::sees_units`: every
    revealed plot, once switch `FOG_ATTACK`); unseen, there is no plan. The landing plot is
    a land plot beside the city, free of other teams' units we see, beside water of a sea the port
    is on that the most restricted transport in port reaches, the best ground for us.
  - *The fleet* carries that force in one wave: the room missing in our assault transports (alive
    and in training), in the best transport the port trains now. The invasion is affordable only
    when the port builds them within `FLEET_TURNS` (20), their hammers stay within
    `FLEET_SHARE_PCT` (25%) of the empire's production over those turns, and the force is at most
    `MAX_FORCE` (16). Not affordable, it is not prepared: no transports, no attackers, no units
    gathered, and it is no target for the war gate (`territory_check` reads `amphibious_city`).
    A war bribe on a team we share no landmass with and cannot afford to invade is refused, and a
    war between teams that share no landmass where neither side can afford an invasion is quiet
    (`diplomacy::phony_overseas`; `quiet_war` ends it past 15 turns whatever was won in it).
  - *Production* (the staging port, `assault_production`): the transports, then attackers up to the
    force on the staging side.
  - *Boarding* (`invasion_boards`): the plan's units wait in the staging port until the whole force
    is there and the transports in port have room for it, then all of them (not the rest of their
    stacks) board in one turn, the ocean-going ships first.
  - *Sailing* (`invasion_fleet_waits`): the fleet sails when the force with its margin is aboard and
    the forecast of the army aboard (from the plan's landing plot, against the garrison and its
    support) reaches `BAR`, with the escorts
    present in port and only the ships that go where the lead ship goes (a Trireme beside ocean
    ships held a fleet on the coast, going to and fro). In a war still being prepared it waits,
    loaded, for the declaration, and a loaded invasion is the army at the border that declares an
    overseas war (`naval::invasion_ready`, read by `diplomacy::manage` beside `staged_army`). It
    waits while units of the plan are still coming aboard; it unloads and stands down when a city of
    ours on the staging landmass is in peril, when the invasion is no longer prepared, or when
    nothing more can come: it never sails a remnant. At sea the fleet keeps its target (its group's
    mission, `MISSIONAI_ASSAULT` on the city's plot), looks again every turn and sails home when the
    force would take the city with less than `ABORT_BAR` (35%) or no coast beside it is in reach.
  - *Landing and the assault*: every ship of the fleet unloads on the plan's landing plot in the same
    turn. A stack landed next to the target decides on the city first (`naval::landed_beside`, before
    the field targets around it in `military::army`): it assaults on the field rule's capture bar
    (`CAPTURE_BAR` on the forecast, switch `FORECAST`); under it, it holds on the best ground beside
    the city while a second wave is under way (an army aboard a transport, or units of a prepared
    plan still on the staging side), else digs in (it does not
    re-embark, though the rules let it step from the shore onto a ship). After a capture the
    survivors are the city's garrison and the ships go back to ordinary duty.
  - *The prediction ledger*: kind `invasion` at each sailing, `CityCapturedBy` the invader within 10
    turns, pct the forecast's chance at sailing (docs/CALIBRATION.md).

  Switch off (the default; the game as before, checksums equal on seeds 1-3): the force
  is `need` = defenders x2 + 1. A city is a target only when that force can be carried (`Amph::carried`):
  our assault transports have the room, or half of it (two trips), or the port builds the missing ones
  within `FLEET_TURNS`, or it crosses in boats (next item); one we are landing near, at war, stays the target
  regardless, also when its sea is closed behind the army. The staging port builds transports with room for `need` and
  attackers until `need` are on its landmass with a way to it, aboard or landed (`staging_army`; the first attacker before
  the ships when there is none), the nearest stacks that have a way to it (`committed_groups`; open borders too) walk to the port and board as they come, and every trip lands on the
  plot beside the city already holding the most of our army, so a trickle of landings piles up there
  and strikes when the field rule allows. A landed stack that cannot take the city, with no other force on
  its way or able to come, and no siege of it that counts, goes home (aboard a ship beside it, or in boats) when the forecast gives it no
  chance at all, else digs in (`assault_landed`). By the same rule a fleet neither sails nor lands an army
  that has no chance and nobody to follow it (`landing_hopeless`): it unloads, or turns back to port. Those
  aboard the assault's ships count toward `need` (`assault_cargo`). At sea a ship lands its army at the target only
  as the assault's fleet (its group's mission, `sails_for`) or with the whole force aboard; an army picked up overseas goes to
  the staging port.

  *A force of no use* (`gives_up`): at war, when neither a soldier of the force nor a ship of the assault is
  younger than `FLEET_PATIENCE` (15) turns, no stack is committed if all that can come, wherever they stand, cannot make
  the force in two trips or have no chance by the forecast; in boats, if nobody is across, they fall short of the required
  force and the forecast gives them under `LAST_BAR` (50%). The stacks do other work; a new soldier or ship
  calls them back.

  *In boats* (`Amph::boats`, 2026-12-27): when our ships cannot carry the whole force and its way over water
  to the target's coast takes at most `BOATS_ASSAULT` (6) turns, in our range, over no sea an enemy
  closes or contests, with no enemy warship in sight within 3 plots of either shore, the army crosses without ships
  (Sailing): it gathers in the staging port and leaves once the required force is there, or those in port take the
  city by the forecast (`invasion::BAR`), all of it the same turn (`boats_board`), and lands on one plot;
  a force that has stopped growing, all of it in port, leaves at `LAST_BAR` (50%);
  a force the forecast gives no chance waits. No more than the target needs crosses: those landed and on
  their way count toward `need` (`committed_groups`), and the other stacks stay for the land war. On its way each group keeps its target (its mission, the
  assault on that plot with one of its own units: `crossing_to`), at sea and over the land and islands the way crosses (`in_boats`); on land
  it turns aside for bad wounds, a city of ours in danger, or an enemy warship in sight. A stack that waits a turn for a
  unit without moves keeps its target too (`units::finalize`). The port builds no transports for it.

  *Measured* (`autopsy.py --sections naval`, 6 civs, standard map; switch off -> on; one binary):

  | | 16 games, 300 turns | 16, high sea level | 7 full games (seeds 1, 3-8) |
  |---|---|---|---|
  | military trips by units aboard (1/2/3) | 60/3/0 -> 0/0/0 | 41/1/0 -> 0/0/0 | 254/50/20 -> 26/14/2 |
  | military trips ended back in port | 12 -> 0 | 10 -> 0 | 50 -> 11 |
  | military landings by units (1/2/3/4+) | 10/0/0/5 -> none | 9/4/0/1 -> none | 64/28/19/23 -> 0/3/2/3 |
  | landings followed by an assault / a capture | 4/4 -> - | 2/2 -> - | 11/15 -> 8/8 |
  | cities taken by units that came by sea | 3 -> 0 | 1 -> 0 | 18 -> 7 |
  | transports built (hammers) | 104 (10,025) -> 59 (5,850) | 73 (7,050) -> 50 (5,000) | 134 (13,625) -> 68 (7,200) |
  | transport-turns empty / in port | 81% / 54% -> 92% / 52% | 82% / 60% -> 93% / 63% | 69% / 43% -> 88% / 52% |
  | wars between teams sharing no landmass (with a fight) | 6 (2) -> 5 (0) | 9 (2) -> 4 (0) | 24 (12) -> 17 (2) |

  In the full games 20 fleets sailed (all of them with the force aboard), 9 turned home at sea
  (the enemy gathered at the city while they sailed), 1 found no coast in reach, 8 landed (every
  landing two units or more) and all 8 took the city. The ledger (`invasion`, 14 sailings resolved):
  predicted 100%, observed 43% -- the misses are the fleets that turned home; the forecast at the
  port cannot see the garrison grow and the defender gather during the voyage. A first version
  sailed on the smallest force (no `FORCE_MARGIN_PCT`): 40 sailings, 26% taken; one that counted
  the enemy units able to reach the city over the whole voyage (not one turn) launched no invasion
  in 32 games of 300 turns. Forks of 7 sailings (8 rolls, 20 turns, the old rule from the same
  position): the target taken in 14 of 56 rolls against 20 of 56 (7/8 vs 3/8 and 6/8 vs 4/8 for the
  new rule at two of them; 0/8 vs 8/8 and 0/8 vs 5/8 at two others, where the trickle took a city
  whose garrison then grew, or the declared war brought 30 defenders into it); the invader lost
  fewer units in four. With one-unit ships an invasion is almost never affordable before turn 300 on
  this map (0 sailings in 32 games): the AI now launches few invasions and those that land work.
  Guardrail (seeds 1-16, 300 turns, against the switch off, paired by seed): turn 100 identical;
  at 300 techs 35.3 -> 35.2, cities 6.4 -> 6.5, legacy 842 -> 843, research -6% (t -0.7), military
  -4% (t -1.0); cities captured 315 -> 339, eliminations 23 -> 14. Cost (`ffh bench`, seeds 4 and 12,
  300 turns): +14% a turn (31.3 -> 35.7 and 24.9 -> 28.5 ms), the plans' forecasts (Known gaps).
- **The assault fleet** (`naval::fleet_waits`, once switch `FLEET`; More Naval AI's
  `AI_assaultSeaMove`, which waits in port until the cargo reaches the invasion size and sails
  escorted): a transport with an army aboard waits in port while what the transports there carry,
  with what has already landed next to the target, falls short of the force the target needs;
  it waits for committed units that have a way to the staging port, and there: loaded in another port,
  it goes to the staging port first, or sails with what it has if it cannot reach it. A ship or an attacker
  the staging port still has to train counts as coming too, while the last one came at most
  `FLEET_PATIENCE` (15) turns ago (`fleet_grows`): it trains them one at a time, and in the gaps the fleet
  used to sail with a fraction of the force. With nothing more to come it sails with at least half the force,
  and puts less ashore again (`stand_down`). Ships count as
  coming only with a way there, and units in training there only in an army role. For a war still being
  prepared the fleet waits in the staging port for the declaration, which its loaded force brings
  (`invasion_ready`, below: "stands within 3 plots"); at sea without a war it goes back there. A city with
  no land beside it to disembark on is no target. The `fleet_wait` decisions say what holds the fleet
  (`units_coming`, `units_need_ship`, `training`, `training_needs_ship`, `war`, `to_staging`). At war
  the loaded transports in port and our idle warships there sail as one stack and land
  together (the escorts sail with them; back in port, empty, the ships part again). With switch
  `INVASION` the sailing is the forecast's (above). Before, each transport sailed as soon as one
  fighter was aboard -- a Trireme or a Caravel carries one -- and the army landed a unit at a time
  next to a defended city, where the landed units assaulted it piecemeal.

### Warships (`warships.rs`, switch `WARSHIPS`)

Before, every sea unit without cargo room held in place every turn (`units::role_of` gave it
`Role::Naval` -> `hold`), and so did the barbarians' ships and sea animals: in 16 games, no duel
between ships, no blockade, no sea improvement pillaged, 25,000 barbarian sea unit-turns 100% still
(docs/AUTOPSY.md, "Naval"). `FFH_AI_WARSHIPS_OFF=ALL` plays exactly as before (checksums equal on
seeds 3 and 7, 200 turns).

**Who plays here.** A civilization's armed sea unit with no cargo room (`Role::Naval`); a sea
explorer with no transport room and nothing left to reveal (`naval::sea_explore_target` empty);
an idle transport (`free_transport`: armed, alone, carrying nothing, and none of `naval.rs`'s jobs
open: no assault target, no settler waiting for a ship or in port, no army waiting, no pickup under
way, no army of ours beside it), which plays every rule but the escort. A transport on Patrol that
`naval.rs` comes to want leaves its station.
Every barbarian sea unit (`Role::Naval`, `Transport`, `SeaExplore`) plays [`barbarian`].

**A warship's turn**, the first rule that applies (constants in `warships.rs`):

1. *Heal*: damaged `HEAL_PCT` (50%) or more outside a city of ours: to the nearest port it reaches
   (20 turns; here and below, a port, sea, or plot a ship reaches is one the rules find it a way to:
   the reach flood crosses unknown land and ice); in port it stays while damaged above `HEALED_PCT` (10%).
2. *Kill*: an enemy ship (the rules' `unit_is_enemy`, as in `warships::enemy_ship`: a team at war
   with ours, and barbarians always) it can attack this turn (next
   to a plot it reaches with moves left) at the rules' odds (`get_combat_odds`) of `ODDS_BAR`
   (65%), or `ODDS_BAR_PRIZE` (50%) against a transport seen carrying units, a ship on Patrol or a
   ship on a sea resource of ours. Order: loaded transports, other prizes, best odds. Each attack is
   recorded in the prediction ledger, kind `sea_attack` (`AttackWon`, this turn; ctx `src`
   kill/gang/barbarian, `prize`).
3. *Escort*: while an invasion is on (`naval::amphibious_target`; once switch `FLEET`), the warships
   without cargo room nearest the staging port that have a way to it, one per `ESCORT_PER_TRANSPORTS`
   (2) assault transports that lie there or can sail there (`naval::assault_ship`), and at most `ESCORT_SHARE_PCT` (50%) of them, wait there awake;
   `naval::fleet_waits` takes the idle warships in port along when the fleet sails.
4. *Attack together*: an enemy ship within `COAST_RADIUS` (2) of a water plot of ours that no
   ship beats alone. The free warships that can attack it this turn, strongest first, attack
   together when the duels in that order kill it with the bar's chance (the first at
   `GANG_FIRST_BAR` 35% or more, at most `GANG_MAX` 3; each loser's expected damage carried into the
   next duel with `combat_sim::fight`).
5. *Siege blockade*: the Patrol of a sea of an enemy coastal city our army besieges (rule 8 limited
   to those seas): closing every sea of a besieged port stops its healing and repair.
6. *Guard*: the Patrol of a sea one of our ports stands on (largest ports first) where an enemy
   patrols or an enemy warship is seen, when this ship with our ships there or bound there is not
   outmatched two to one, unless our ships there already hold it.
7. *Gather*: an enemy ship near our waters and no sea to guard: the warships within `GATHER_TURNS`
   (3) wait in our coastal city nearest it (ships in a city cannot be attacked by ships).
8. *Blockade* (at war with a civilization): the Patrol of a sea of its revealed coast within
   `BLOCKADE_TURNS` (8), scored by what closing it denies (`sea_value`: each of the enemy's water
   plots there 1, 2 more worked, 2 more with a resource; each of its ports on the sea 4, 10 more if
   the closing blockades it, 20 more if besieged by us; at least `BLOCKADE_MIN` 4) per turn of
   travel, doubled where this ship's Patrol closes the sea to an enemy with a port there, the sea it
   patrols weighted a fifth more; not a sea where we would be outmatched two to one (counting the
   ships bound there), one our other ships already close, or a plot an enemy ship that beats it at
   `DANGER_ODDS` (50%) reaches next turn.
9. *Guard post*: a coastal city of ours within `POST_RIVAL_DIST` (10) of a rival civilization's
   coastal city or `POST_BARB_DIST` (6) of a barbarian ship seen (those first) is a post; one
   warship each (a ship keeps the post it holds), the rest for the port with the most worked sea
   plots and sea resources, only ports the ship can come to; each patrols the port's sea where we are weakest (fortified in the
   port if it has none).

A ship on Patrol keeps its station without new orders (`keeps_station`, checked in `units::play`
before the group is re-planned) until it is worn, out of range, damaged `HEAL_PCT`, outmatched two
to one in its sea, wanted by `naval.rs` as a transport, an enemy ship comes within its moves + 1,
or every `RELOOK_TURNS` (8) turns. Before any rule, a ship out of range or worn above half the
maximum and empty makes for port (`to_port`). Ships attack only onto plots in our range.

**Barbarian ships and sea animals**: attack at `BARB_ODDS` (50%, the land animals' bar), hunt a ship they beat within `BARB_HUNT_TURNS` (2),
else move to a water plot within their moves picked by a hash of unit id and turn (the land
animals' wander; no RNG draw). They do not blockade. The rules keep animals out of owned plots.

**Production** (`warships::production`, called from `production::decide` after the assault fleet,
coastal cities that are safe and can afford a unit): wanted = escorts (one per 2 assault
transports while an invasion is on) + guards (the larger of: the non-animal enemy ships seen within
`SEEN_RADIUS` 3 of our ports that our best warship can fight, strength at most 1.5x ours; two per
sea of our ports an enemy holds or contests by what we see) + blockaders (at war with a
civilization whose ships seen are not stronger than ours: one per sea of its revealed coast that
reaches into our range, at most `BLOCKADERS_MAX` 3) + 1 for a seafaring civilization (coastal
capital and a sea unit class of its own in the data) when any reason holds. Trained only while
warships (alive and in training) are fewer than wanted and our armed sea units hold under
`HAMMER_SHARE_PCT` (20%) of the military's hammers (every unit of ours with an attack rating;
until 2026-11-24 only units with `strength`, which land units no longer have, so the share was
100% from the first ship, a Galley included, and the cap stopped the second warship: 529
warships at turn 300 in 64 games before, 789 after); the best sea unit with strength and the attack
or escort sea AI the city can train, by strength squared per turn (Trireme, Frigate, Man-o-War...
may be transport types: trained as `UNITAI_ATTACK_SEA`, they serve `naval.rs` when it needs a ship).

**Merged with the sea rules (2026-11-11).** The rules below this point were measured under Civ4's
blockade by range, which the sea rules (docs/NAVAL.md, phase 2) replaced: blockades, guards and
posts are now the Patrol of named seas, and the sea branch's own patrol code (`naval::patrol`,
`patrol_wake`, `patrol_production`) was folded in here. What the merged AI does in games: docs/NAVAL.md,
section 12.

**Measured** (seeds 1-16, 300 turns, 6 civs, standard map; the base is the switch off, which plays
as before; `autopsy.py --sections naval,falls`, `calibration.py --kind sea_attack`):

| | standard: off | on | high sea level: off | on |
|---|---|---|---|---|
| duels with a sea unit (civ-civ / civ-barb / animal) | 1 (0/1/0) | 66 (35/24/7) | 1 (0/1/0) | 48 (21/22/5) |
| civilizations' ships attacking / defending / lost | 0/1/1 | 61/40/38 | 0/1/0 | 38/26/25 |
| transports sunk with cargo, units drowned | 0, 0 | 0, 0 | 0, 0 | 0, 0 |
| armed-ship-turns blockading | 0 | 701 | 0 | 404 |
| armed-ship-turns next to an enemy city | 190 | 405 | 160 | 287 |
| sea improvements pillaged: by civs / by barbarians | 0 / 0 | 3 / 11 | 0 / 0 | 4 / 6 |
| ships built (transport class / warship class) | 104 / 87 | 166 / 160 | 73 / 81 | 158 / 139 |
| ships' share of unit+building hammers | 1.1% | 1.8% | 1.0% | 1.8% |
| warship-class unit-turns, port/own waters/elsewhere %, still % | 4435: 9/37/53, 18 | 7247: 25/29/45, 42 | 5575: 11/32/55, 23 | 7159: 28/31/40, 37 |
| `UNITAI_ATTACK_SEA` unit-turns (in port / moved) | 184 (184/0) | 8606 (5771/2169) | 23 (23/0) | 6165 (4669/1375) |
| barbarian sea unit-turns still | 100% | 0.1% | 100% | 0.2% |
| barbarian ship kills / sea pillages, by third (early/mid/late) | 0/0/0, 0/0/0 | 0/0/3, 0/0/11 | 0/0/0, 0/0/0 | 0/0/3, 0/0/6 |
| military landings (units); assault / capture | 15 (44); 4/4 | 5 (23); 1/1 | 14 (22); 2/2 | 17 (34); 1/2 |
| assault fleets sailed / with an escort | 33 / 0 | 69 / 0 | - | 39 / 2 |

Decisions in the standard run (`decision` kind `warship`): post 1921, gather 521, blockade_sail 317,
port 250, blockade 140, heal_stay 63, escort 62, kill 61, pillage 14, heal_sail 9, barbarian
attacks 5, barbarian hunts 6. The `sea_attack` ledger: standard 59 resolved, predicted 79.7%,
observed 78.0%, Brier 0.145 (reference 0.172, skill +0.16); high sea level 37, 78.7% / 81.1%,
skill +0.16. The duel odds are the right estimate for these fights.

Every fight, pillage and kill falls in the last third: ships come late (the first ship's median
turn is still about 225). Barbarian ships did not wreck the early game (no kill or pillage before
turn 200, sea animals cannot enter owned water), so their radius and aggression were left as built.

Guardrail (`ai_metrics.py`, seeds 1-16, 300 turns, against the switch off): military at turn 100
11.9 -> 12.1, cities at 300 7.4 -> 8.1, techs at 300 40.2 -> 40.5, research at 300 286 -> 270
(range 0-1231), civ cities captured by civs 315 -> 325, by barbarians 40 -> 51, eliminations 23 ->
17. Cost (`ffh bench`, seeds 1, 3, 5, small map, exclusive slot): 13.9 / 15.0 / 14.4 ms a turn off,
13.6 / 15.1 / 14.1 on.

**Trace review** (seeds 4 and 12, `FFH_AI_TRACE`), fixed in one pass: blockaders hopped between
posts because another ship's claim within 2 plots excluded the post a ship already held (the held
post is now exempt); two warships traded a guard post every turn by unit id (a ship now keeps the
post it stands on); sea animals of one move never moved (the flood counts a step that spends the
last move as next turn's; the wander now takes plots within the unit's moves); escorts went to the
staging port only once a transport there was loaded, after the fleet had usually sailed (they now
go while the invasion is on).

**What does not work**:
- Escorts almost never sail with a fleet (0 of 69 and 2 of 39): `naval::fleet_waits` takes only
  warships without cargo room, and the civilizations' warships after the Galley (Trireme,
  Frigate, Man-o-War) all have room; with an invasion on, `naval.rs` claims those as carriers.
  Loaded settler transports sail alone (no escort rule follows a ship at sea).
- Fewer military landings in the standard run (15 -> 5, also 7 in an earlier build) but more at
  high sea level (14 -> 17); fleets sailed twice as often. Games diverge by turn 225 and the
  amphibious wars are few (6 between teams sharing no landmass in 16 games), so this is not
  attributed; worth a look with more seeds before the warships are blamed.
- The guard rule waits in port as long as an enemy ship it cannot beat stays within 2 plots of our
  waters (521 gather decisions): a parked monster keeps a civilization's ships home and off its
  blockade.
- "Seen in our waters" is the present sight only (no memory in `Game`), so guard production
  follows what is visible on the turn a city chooses.
- No ship attacks a land target; ships do not bombard cities; transports never take part in a
  joint attack while `naval.rs` holds them.

## Diplomacy (`diplomacy.rs`)

Relations come from alignment, state religion, war history, open borders and the Trust spell
(+2 towards a player who has cast it: the spell only sets a feat, and FfH's C++ AI read it as
+4 attitude, `AI_getTrustAttitude`; before 2026-10-23 nothing read it, so Trust did nothing in
this game, docs/ENTITIES.md). The terms (`relation_parts`, in its order; the human's diplomacy
screen shows each as a reason of the attitude): `different alignment` (-2 a step apart) or `same
alignment` +1; `same state religion` +2 or `different state religion` -1; `war between us` -1
(the team's war counter; nothing counts it up now); the remembered wrongs (the owner's decision,
2026-11-18; docs/PORTING.md, "The memory of wrongs"): `declared war on us` and `took our cities`
(`MEMORY_TERMS`), each `count x` the leader's `memory_attitude_percent / 100` halved (2 a step
here, 4 on FfH's scale; rounded half away from zero), capped at -3 (a declared war -2, two -3; a
city taken -1, two -2, four -3), fading as the rules decay the memories (1 in 50 a turn); `open
borders` +1; `fellow council member` +3 while both are in the Overcouncil and +1 in the
Undercouncil (`shared_civic_part`: the civic's `attitude_share_mod`, halved; since 2026-12-23); `the Trust spell` +2; `attitude modifier` (the rules' `ai_attitude_extra`, halved);
`alignment leaning`; `gifts` and `demands paid`; and in the attitude, `at war` -2 while the war
lasts. FFH2's other memories are recorded by the rules but
not read. `trade between us` is +1, +2 or +3 when the open trade routes between the two (its own, and its
cities' share of theirs) bring it 10%, 30% or 50% of its commerce (`trade_part`,
`caravans::trade_share_pct`; since 2026-12-28). `memory_part` and `memory_added` are what the screens use to say what an act will
cost (the war question). One war at a
time; war is **greedy expansion**, not a dice roll: when free to start one (checked every 5
turns from turn 50, with 2+ cities), a civ prepares war on the met, land-reachable (within 16
plots) rival whose weakest known city its best trainable attacker can take (siege engines
lower the bar, `can_take_cities`), when our power is a sufficient edge over their defensive
power. The territory is the point -- domination and conquest are this rule run to its
conclusion -- so there is no grudge requirement and no roll. Flavour biases the bar, not the
drive: the leader's `iMaxWarRand` (low = war-eager) sets the required power edge, from near
parity (an eager warmonger accepts a slight underdog as acceptable risk) up to clear
superiority for a cautious leader, who also spares civs it likes; the edge rises by the percent of
our commerce that trade with the target brings, which the war ends (`WarBar::need_against`, for a
spike too; for the choice only: the routes close with the open borders once the war is prepared); the greediest leaders strike
any profitable, reachable target. A broke empire wants a bigger edge; a bankrupt one does not
start wars. (This replaces the earlier port of `AI_doWar`'s three odds-gated kinds, which left
strong civs idle for want of a grudge or a lucky roll.) Reachable means by land (a shared
landmass within 16 plots, and a way there that no mountains and no third team's closed land cut,
`land_way`: one flood per target and review, after the cheap tests) or, failing that, by sea: a civ whose takeable city is within
sea-reach of one of our coastal cities (`naval::amphibious_city`) is a valid target too, so an
isolated or across-the-water rival can now be invaded (see Naval / amphibious invasion). Among
the targets we can reach and take, a flavour nudge prefers one of the opposed alignment (good vs
evil, the core FFH conflict): a small bonus added to the target score, after the reachability
gate, so it only re-ranks viable targets and never sends a civ at a rival it cannot reach. In an
8-game A/B it lifted good-vs-evil wars from 35% to 59% of a civ's wars where opposed rivals were
reachable (inert where they are across the water), with captures and economy slightly up, not
traded -- a secondary bias that does not cost the primary. The
war plan starts as `WARPLAN_PREPARING_*` (production builds the army,
stacks gather on the rally city) and is declared when the army is ready and two thirds of it
stands within 3 plots of the city where the campaign gathers it (`campaign::gathering_plot`; our city
nearest to theirs while there is no operation), or after 40 turns (against a team we cannot
reach by land, when the force the fleet sails with is aboard in the staging port or landed,
`naval::invasion_ready`): an expert declares
with the army at the border, so the war's first turns (and the ten before peace is possible) are
spent fighting, not marching. Before (2026-10-21) the declaration came while the army was still
at home: in 24 full games 22% of our declared wars saw no combat, and a war sold for tribute at
turn 11 often had its army still on the road (traced: 19 plots, never arrived). Measured
(`FFH_AI_WAR_STAGING_OFF=ALL` against on), full games: everyone, seeds 1-24, wars 448 -> 312,
cities taken 423 -> 397 (a city per war 0.94 -> 1.27); fresh seeds 9701-9724, wars 409 -> 236
(t -4.4), cities taken 358 -> 307 (0.88 -> 1.30 a war), games decided before the time limit 8 ->
11 of 24, population +4.3 and research +9 at turn 450 (t 1.8, 1.2); one civilization against the
rest, seeds 1-6 (114 pairs) wins 22.8% -> 22.8%, share@end +22, fresh seeds 9601-9612 (228
pairs) wins 14.5% -> 14.0% (8 / 9), share@end +15 (t 0.4). Not selling a war for tribute before
it has taken a city or lasted 30 turns cost wins (docs/AI_LOG.md, "Wars").
Peace is sought when the war goes badly (war success and power), or drags on without gains;
it is offered as a real peace-treaty deal the other AI must accept. Every 5 turns an AI signs open
borders and buys resources with civs it likes. Technology is in no deal (the owner's decision of
2026-11-28, docs/PORTING.md "Changes from FFH2"): the tech swaps, the tech gifts and the
tech-trade discipline that judged them are gone.
Peace weighs the forces at the front, quiet wars end, a target's other wars count toward our
edge, and a prepared war is re-checked before it is declared (the paragraphs after "Hire a war
ally").

**Power against guarded cities (`defensive_power`).** City guards have no power in the rules, so the
AI's war gates, `press_conquest` and the values of peace add one city's guard squad (the mean of
the team's cities, each guard at the power of the trainable unit with its defence) to a team's
defensive power. Without the guards the gates opened twice as often; with every guard of the empire
counted they hardly opened (2026-12-01).

**Razing (`raze_conquered_city`).** The AI razes a conquest of size 2 or less more than 10 plots from
its nearest other city, unless it is a holy city, holds a world wonder or a True Wonder (razing
removes a True Wonder from the game, since 2026-12-19), or its leader keeps every conquest
(Tolerant), or it is the capital whose holding would force its owner's capitulation (ours or our
master's; "Vassal states"). A captured lifeboat follows "The Armageddon ending" below.

**Defensive pacts (`pacts.rs`).** A weaker civ's check against a stronger, warlike neighbour.
A civ is threatened when a team within 16 plots by land has at least 120% of its defensive power
and is warlike (at war with a civ now, or fought one in the last 50 turns; a crusade's Host is
neither a neighbour nor a civ here) -- only what a human
could see. On the trade cadence, at peace, a threatened civ that is not preparing a war of its own
offers a pact to the AI leader it does not dislike that the same neighbour threatens, else the
one it likes best, else the strongest (at most 2 pacts a team). `consider_offer` accepts from a
civ it does not dislike when it is threatened itself or likes the proposer (relation 2+), never
when it is about to attack the proposer or the proposer is its victory rival. The rules do the
rest: the pact counts in `team_get_defensive_power`, which every war gate divides by, and an
attacked member's partners declare war on the attacker (`WARPLAN_DOGPILE`). They do so only when
the attacker holds no casus belli (docs/RAIDS.md, section 14), so the gates of `territory_check`,
`victory_target` and the bribe, and `declare_war_trade_val`, leave the partners out then
(`team_defensive_power_against`). Pacts need Honor on
either side and both teams at peace with everyone, and a member's own declaration without a
casus belli cancels its pacts, so they appear only from about turn 190 (dev seeds 1-8, full games: 0-5 a game).
Measured (full games, seeds 1301-1364, 64 games, against the tip): 23 games change, nearly all
after turn 300 (300 turns, seeds 1101-1244: 140 of 144 games identical); at turn 450 legacy
+0.7%, techs +1.4%, power +1.0% (t 1.4-1.6); outcomes supremacy 35 -> 31, cultural 17 -> 20, time
limit 12 -> 13; eliminations in the changed games 42 -> 42. Mechanically working and harmless,
but not yet a measurable protection: the gating (late Honor, peace with everyone) keeps most
threatened civs from signing. Levers if it should bite: research Honor when threatened, or a
rules change to the trading prerequisite.

**Vassal states (`vassals.rs`).** The owner's decision, 2026-12-31 ("AI changes" above): a lost war is
the only way a civilization becomes a vassal. The rules (Code of Laws for the master
since 2026-11-28, Feudalism before; permanent, docs/VASSALS.md; a
vassal joins its master's wars and the master its vassal's, a capitulation makes peace) were
ported; the judgement is here. Only what a human could see is read.

- **Forced capitulation** (docs/VASSALS.md, section 7; since 2026-12-31, in place of a hidden rule by
  which a civilization at half the enemy's power, three cities down, gave up by itself):
  - *Demanded* at the start of our turn whenever it is due (`vassals::demand`), but not of a loser with
    two cities or fewer that we can press the conquest of; then we take the cities instead, for 10
    turns past that day, longer only while an operation against them is under way.
  - *Not sold*: a war in which we hold their capital is not ended for tribute, as one we press
    (`vassals::holds_capital`; it still ends when we are losing or after 80 turns).
  - *The capital keeps soldiers in a war*: two beside its guards, and so does a captured capital we hold
    (`grand_plan::least_garrison`): trained first, not lent, disbanded or sent on a sortie.
  - *Our lost capital is the army's first target* while it is within reach of the force we have or can
    build (`campaign::choose_target`; telemetry `military` `retake_capital`). An enemy's war capital is
    worth 800 more as a target (about eight citizens).
- **Asked** to become someone's vassal in peace (by a human or an AI): never.
- **During the ending** none of these: "The Armageddon ending" below.
- **As the master:** a vassal is taken unless its wars would drag us into one against a stronger
  civ, a friend or a treaty partner.
- **Humans:** asked on the leader's contact cadence. A human can't be an AI's vassal (rules).
- **Keep a city, or part with it for good?** (`city_plans.rs`, since 2026-12-28; the owner: a
  vassal is one way among several to pay for an empire, and each way costs what the others would
  have brought.) A plan is a government, a courthouse in each city where one pays for itself, and
  the cities handed to a Dominion. Each is worth what the whole empire makes under it a turn, over
  the turns left in the game: the output of the cities kept (production, gold, research, culture),
  less their maintenance as that plan leaves it, the change of government with its anarchy, the
  courthouses' hammers, and the research the cities handed over still bring us as a Dominion's
  (`dominion_research`; their gold is lost to us). So savings do not add up twice,
  governments and courthouses open now or under research count as gold on its way, and gold is
  priced as strained only in a deficit that outlasts the units (`Finance::structural`). A city new
  to us grows into a typical one of ours over 50 Quick turns; one our bid for a cultural or Altar
  lifeboat is under way in is worth the empire's whole output too. Not priced: a vassal's soldiers and free units, a courthouse still under research in a city just conquered.
  - *Its own cities* (`form_own`, docs/VASSALS.md section 4): a vassal is formed of the cities the
    best plan hands over, at least 3, never the capital or Carcosa; almost never, as nearly every
    city makes several times its maintenance.
  - *A conquered city* (`capture_choice`, docs/VASSALS.md section 5): kept unless the best plan
    does without it; then it goes to the Dominion of the old owner's civilization with the most
    cities, else a new Dominion is formed of it. The human's advisor suggests the same. Telemetry
    decision `capture_vassal` (`give` / `form`, why `costs_more_than_it_makes`).
  - Until 2026-12-28 two fixed triggers decided: financial trouble, and seven cities or more, both
    under no governed civic (docs/AI_LOG.md, "A vassal is one plan among several").
- **Directing its vassals** (`direct_vassals`, every turn; docs/VASSALS.md section 6.4): an AI
  master sets each vassal's mandate to Mobilize while at full war or preparing one, Economy in
  financial trouble (until its research is back at 60%, so the mandate does not turn every few
  turns), Steady otherwise; its conquest wars on while at war or preparing, its raid
  wars off; and, at full war, Assault on the master's war target (`military::war_target`). A
  vassal follows its mandate in production (step 8 of `production::decide`: Economy fields no
  army, Mobilize the wartime target at peace), finance (Mobilize keeps its field army, Economy
  trims it) and its campaigns (none of conquest with conquest wars off or under Economy).

Measured with `FFH_AI_VASSAL_OFF` (the switch, removed 2026-11-10), full games of ffh-ai only:
off, a player neither sought nor agreed to vassalage, and as the master took a vassal only when
the deal cost it nothing.

| | Development seeds 1-12 | | Fresh seeds 201-224 | |
|---|---|---|---|---|
| | off | on | off | on |
| Vassalages (capitulations / peaceful) | – | 15 / 3 | – | 22 / 3 |
| Civs eliminated | 18 | 11 | 38 | 30 |
| Supremacy | 8 | 7 | 12 | 16 |
| Cultural victory | 3 | 1 | 10 | 5 |
| Conquest victory | 0 | 1 | 0 | 2 |
| Time limit | 1 | 3 | 2 | 1 |
| Average decision turn | 519 | 492 | 496 | 455 |

Capitulations fall between turns 290 and 625. On the fresh seeds, 260 capitulation offers from
civs with two cities or fewer were refused (the conqueror took them).

Fewer civilizations die. Games are decided sooner and more often by supremacy or conquest, less
often by culture. The mechanism: score v2 credits a master with half its vassals' people and land
(docs/SCORE.md), and conquest counts vassals as conquered. So a leader with vassals reaches clear
supremacy before the culture race ends, as Civ4's vassal empires snowball. This is a sound
behaviour, kept under the expert-play rule; the shift in outcomes is the game's balance, worth
the owner's eye.

(That includes the offers in peace of a civilization hopelessly behind, about one a game, which were dropped on
2026-12-31.) A vassal never leaves its master on its own initiative, even
after it recovers. One vassal was released in the 24 fresh games; telemetry records releases as
`vassal.freed`.

**Resources and gold (`trade.rs`).** The AI also trades resources (bonuses) and gold -- a port of
the base game's `CvPlayerAI` trade valuation (`AI_bonusTradeVal`, `AI_bonusTrade`, `AI_dealVal`,
`AI_goldTradeValuePercent`/`AI_goldPerTurnTradeVal`). The value of
*holding* a resource is ffh-core's already-ported `player_ai_bonus_val` (happiness/health,
unit/building enablement, the FfH mana and evil-resource terms; no health for a player that ignores
food, happiness by the share of its cities that know unhappiness); `trade.rs` is the trade layer on
top: a resource's trade value (scaled by the smaller of the two empires, the data's
`ai_trade_modifier`, over a treaty's length), a deal's total gold-equivalent value (`deal_val`, techs
via the research-cost proxy since `AI_techTradeVal` is unported), gold valuation (worth more when
broke), the price of the gold it gives (below), and the give-refusal
(`bonus_trade_denial`: never to our worst enemy, nor a resource they already have, nor a strategic /
happiness / health resource to a civ we do not like enough -- one step more generous toward a civ
of our alignment or state religion). `consider_offer` (`judge_offer`) values a deal of
technologies, resources, gold, gold per turn, a war on a third party and maps, the kinds `deal_val`
prices (accept when what we receive is worth at least what we give, no gold-for-gold, never a
resource the refusal blocks). What it gives of the kinds below costs their price, added to its side
of the deal (`prices.rs`: `give_price`; `trade::item_value` shows it, `give_note` is its make-up
and the refusal its reason, the trade screen's `value_note` and `refusal`), or is refused:

- **City**: its civilization's settler + 100 turns x (production + commerce + food surplus) of the
  city + the production cost of its world wonders. At peace refused: to its victory rival, to the
  world's clear leader, with 3 cities or fewer, a second city to the same team within 30 turns (a
  city that team took from it counts), a city outside the lesser half of its cities by price. At
  war none of these: in a peace treaty a city is set against what peace itself is worth to it
  (its end-war value less the other side's), not against the other side's tribute ("a city is
  ceded only for what peace itself is worth to them"), and no rule of the peace branch (a war of
  conquest lost or 80 turns old, a probe's peace) grants a treaty that holds one unweighed. Never
  on demand; one city a deal.
- **Civic**: the anarchy turns x output a turn (production + commerce), twice when the change is a
  loss (it goes back); the loss, the drop in `civic_value` over the spread of that option's values
  (the civics it can run there), times 25% of `peace_treaty_length` turns of output; the
  production cost of the units the change disbands. Refused in financial trouble for a civic that
  costs more (upkeep and city maintenance).
- **Religion**: the anarchy as for a civic; 3 points per point lost of `religion_value` ("The state
  religion", so the civics, units and buildings the current one allows count too); the units it
  disbands.
- **Embargo**: over the cancelable deals with the target it ends, max(0, what it loses (a resource
  it imports as the copy lost) - what it gets back); when open borders are among them, what the
  trade routes between the two pay it a turn, for 30 turns. Refused with a defensive pact with the
  target or at attitude Friendly towards it.
- **Peace with a third party**: 0 when it would take a bare peace with that civilization now; what
  it lacks on value when value refused that peace; refused when a rule refused it or that
  civilization refuses.
- **Maps** (either side, in `deal_val`): 5 a land plot and 1 a water plot the receiver has not
  seen, over 10.
- **Permanent alliance**: refused.

**One-off gold it gives** costs what the gold costs it, when that is more than its worth to the
receiver (`trade::give_val`, in every branch of `judge_offer` that values what it gives: a demand,
a peace, a war bribe, any other deal; and `item_value`). Its treasury above its floor
(`ext::gold_floor`, the Khazad's vault level) splits into a need band and spare gold. The need,
`trade::gold_need`, is max(30 + 5 a city + deficit x horizon, gold target - floor): the spenders'
reserve (`empire::hurry`, `cards_economy::reserve`) plus the deficit paid over the horizon (the
reserve `valuation::gold_points_of` reads), or the gold it saves toward. Spare gold costs
`gold_trade_value_percent` of face; a coin of the band costs more the deeper it lies, its price
rising linearly from that percentage at the band's top to `GOLD_LAST_COIN_X` (4) times it at the
floor (`trade::gold_give_cost`, integer: for coins from depth a to b of a band of n,
`pct x ((b - a) + 3 x (b^2 - a^2) / 2n) / 100`). Gold below the floor is not for sale ("gold they
keep"). Gold it receives is still priced at its own percentage (`deal_val`): the giver's needs are
not the receiver's to price. What it pays an AI for (a resource, a war, a peace the winner refuses for
nothing, the difference between two maps) it pays whole or not at all (`trade::gold_for_price`): the
gold worth the price at the *receiver's* percentage, rounded up to a multiple of
`DIPLOMACY_VALUE_REMAINDER`, when it costs the payer no more than that price (plus the rounding).
A tribute it demands, or offers a human, is the gold worth the gap to the winner or the most that
costs the loser the gap (`trade::gold_affordable`; a human loser is asked for the gap, at most the
gold it has: it answers for itself). This replaced the C++ cap
`AI_maxGoldTrade` on 2026-12-10 (docs/AI_LOG.md, "The price of the gold an AI gives"); the
trade screen offers the whole treasury of either side, and the AI's answer prices it. Gold per
turn is unchanged: a flow, priced by `gold_deal_percent`, which already rises with the deficit.

None of these kinds is paid with a lease (a resource, gold per turn: either side may cancel it
after `peace_treaty_length` turns): a deal with one on the other side is refused ("no lease in
payment for a city, civic, religion, embargo or peace"). A demand that costs it nothing is granted
("no cost to them") and records no tribute. While
either side remembers an embargo the other made (`MEMORY_STOPPED_TRADING_RECENT`: set by an
embargo in a deal and by a council's no-trade resolution, fading at 1 in 30 a turn; a holder
whose leader never forgets it, the cards' civilizations' leaders, is not counted) no deal is made
at peace but gifts and demands, between AIs too. A civic or a religion adopted in a deal
is kept for `peace_treaty_length` turns: the rules set `ai_civic_timer` / `ai_religion_timer`, and
`empire::civics` / `religion` count them down and change nothing while they run (nothing else
starts them: the rules' `ai_init` leaves them 0). Any other kind it would give is
refused ("these items are not traded"); items of any kind the other side gives are taken (a gift
of a city is a gift). A peace treaty, open borders or a defensive pact on one side only is
refused ("a peace treaty is mutual", "open borders are mutual", "a defensive pact is mutual");
open borders or a defensive pact inside a larger deal keeps its own rule (the pure deal's test),
then the rest of the deal is judged on its own. Before (until 2026-11-23) a demand for a city was
paid whenever a demand was (and, worth 0, recorded no tribute, so it could be repeated), and 1
gold bought a city at peace. `trade()` (AI<->AI) and `offers.rs` (AI->human) buy the resource we
most want of those we have none of, a neighbour can spare and sells us (`bonus_trade_denial`), and we
can pay for (`trade::buy_resource_offer`): with a surplus of ours, with gold, or, to an AI, with gold
a turn while that leaves us, at the peacetime research share, a surplus of a tenth of our commerce
(`gold_per_turn_for_price`); only at peace with civs we like. A human is offered what our own
judgement of the deal would accept (`trade::payment_to_human`): a surplus or one-off gold worth at
most what the resource is worth to us and at least three quarters of it, or nothing. A resource paid by
the turn is given up after 20 turns when the gold
costs over 1.5 times what losing it would (`keeps_paying`, in `reconsider_deals`). `trade()` also offers its
map for theirs when theirs is worth at least 30 points to us (`trade::map_offer`:
about 60 unseen land plots) and no less than ours is to them, with gold for the difference; the side
that gains less waits to be asked. No map is offered to a human. No corporations exist in FfH 0.41, so that value is 0 and its branches are dead;
`AI_getAttitude` and `AI_isFinancialTrouble` reuse this AI's
`attitude`/`production::financial_trouble` proxies (docs/PORTING.md). It adds no saved state -- deal
memory rides ported `Game` fields updated by `implement_deal` -- and draws no RNG (deterministic,
checksum-stable).

Measured (16-seed, 690-turn A/B vs the no-trade tip): trading is positive-sum, so every civ grows
-- final power +8.7%, research at turn 300 +3.4% (the hard guard), and 7% fewer civs eliminated
(weaker civs trade to stay viable). The cost is less *concentrated* domination -- biggest empire
-4.5%, top-power share -9.4%, and games run longer (6 vs 3 reaching turn 690) -- but the leader's
absolute power is about flat (it is the field catching up, not the leader weakening), and research
at turn 450 slips -3.1%. Kept as faithful, more human-like play that grows total power and mid-game
economy at the cost of some domination concentration.

**Peace with reparations (`diplomacy::end_war_val`, `trade::peace_tribute`).** A port of
`CvTeamAI::AI_endWarVal` and the `CvPlayerAI::AI_doDiplo` peace construction: ending a war carries a
value (large when weak/losing, cut to a fifth once we dominate at >120% power -- the FfH
divide-by-our-power variant, plus the land-ratio cut and the war-plan ×2/×1.5 multiplier; the
DAGGER/financial/warRand warmonger sub-factors are omitted as unported). The gap between the two
sides' `end_war_val` funds reparations: when clearly winning, an AI now *initiates* peace and demands
tribute (gold; the costliest tech the loser could give came first before technology left deals)
instead of a valueless white peace, and a
losing AI whose bare peace the winner refuses *sweetens* it with tribute of its own, the whole gap or
nothing (`trade::closing_tribute`; until 2026-12-27 it paid part of the gap to winners that would
have taken the bare peace) -- converting military success into economy. A civ pursuing conquest/domination against that enemy presses on
rather than cashing out (victory-pursuit override in both the offer and `consider_offer`, and, through
the one test `diplomacy::seeks_peace`, in the peace it offers a human), and so does
a civ *overwhelmingly* winning any war (`press_conquest`: our power >= 200% of the enemy's defensive
power) -- it takes cities instead of selling the war for a token tribute. The latter guard keys on the
war's power edge, not the civ's victory goal, because an adversarial check of the first A/B found
strong civs (2-5x power) tribute-farming weak victims for whole games instead of finishing them -- the
primary (conquest) traded for a secondary tech. Below 2x the enemy's cities are not reliably stormable,
so a tribute peace is a sensible outcome and the guard does not fire. What the rules of peace grant
unweighed is the bare treaty alone: gold, a resource or maps we would give with it are set against what
peace is worth to us, in a war of conquest too. The old
willingness (take a bare peace unless clearly winning, and always past a 60-turn exhaustion floor)
stays as the fallback, so even/stalemated wars still resolve and research is not starved.
**Deliberate deviation from the C++ quirk:** `AI_doDiplo` adds tribute gold at *face* value because
the proposing AI implements the deal unilaterally; here AI-AI deals are judged by the *recipient's*
`consider_offer`, whose `deal_val` scales gold by `gold_trade_value_percent` (200-300%), so face-value
gold would read as overpriced and always be refused. `peace_tribute` instead builds the gold that is
*worth* the gap under `deal_val` (the `AI_counterPropose` scaling), so the deal balances for the
judge. Cities-as-tribute are omitted (`AI_cityTradeVal` unported): ceding a city for peace is not
offered. No new saved state; no RNG.

Measured (16-seed, 690-turn A/B vs the pre-reparations tip, with the `press_conquest` guard):
captured cities +16%, civs eliminated +25%, the leader's world-share at turn 690 35.9% -> 42.5%
(x1.20 -> x1.40 over the runner-up) -- a markedly stronger march toward domination, the primary
goal. War declarations are *down* 10% and decision turns slightly faster, so pressing conquest
resolves wars rather than dragging them. Research at turn 300 is flat within noise (-1.7%, lower in
10 of 16 seeds / higher in 4, per-seed swings +-46), i.e. the economic engine is not sacrificed.
An adversarial trace audit of the first (un-guarded) cut caught strong civs tribute-farming weak
victims for whole games instead of conquering them (primary traded for a secondary tech); the
`press_conquest` guard fixed it (worst seed: peace events 31 -> 6).

**Gift tech to a weaker ally (`give_help`): removed 2026-11-28.** A port of C++ `AI_doDiplo`'s
give-help: a team leader gifted its cheapest technology to a markedly weaker civ it liked, on a
~150-turn cadence. It gave only technology, so it went when technology left deals (docs/PORTING.md
"Changes from FFH2"); nothing replaces it.

**Hire a war ally (`hire_war_ally`, `declare_war_trade_val`).** A port of C++ `AI_doDiplo`'s paid
war-bribe (`TRADE_WAR`): a civ already at war pays a third AI, at peace with it, gold to
declare war on one of its enemies -- turning gold into a second front. The price is a faithful port
of `CvTeamAI::AI_declareWarTradeVal` (the target's size, the bribee's attitude to the target and to
us, the relative powers, a dogpile bonus when the target has no other wars, scaled up as the game
ages); `consider_offer` values an incoming bribe with the same function and runs the AI half of
`AI_declareWarTrade` that ffh-core leaves open (one war at a time, the target not too strong even
with our help, and the bribee's attitude to briber and target). Deterministic deviations from the
C++: the target is the enemy the bribee most dislikes (`AI_getAttitudeWeight`; until 2027-01-01, by mistake, the one most fond of us) and the payment is
gold (technology is in no deal since 2026-11-28; before, the costliest tech(s) came first), rather
than the C++ random picks; a
staggered period from the leader's `DeclareWarTradeRand` replaces the 1-in-N roll; and we never pay a
civ that is our victory rival (do not strengthen a would-be winner). `AI_isAllyLandTarget` is unported
(assumed false); nukes are 0 in FfH 0.41. No new saved state; no RNG.

Measured when the payment was tech first (16-seed/690-turn A/B vs the gift tip, and an adversarial audit of briber bankruptcy and
bribee prop-up): research at turn 300 flat (-0.9%, hard guard PASS -- it moves on only 2 seeds); war
declarations flat (285 -> 286, so bribes organise dogpiles onto existing wars rather than spawning new
ones); and more games resolve with a genuine victory before the turn cap (8/16 -> 11/16, domination
wins 1 -> 2). The audit refuted the two risks: the winning team is unchanged in 15/16 seeds and the
most-bribed civ never snowballs (bribe + tribute income is too small to move outcomes -- leader
world-share barely moves, 42.8% -> 43.7%), and bribers cannot bankrupt themselves (then the cap
`max_gold_trade` kept the gold under the treasury less a deficit buffer; since 2026-12-10 the
briber pays only gold whose price to it, rising through the gold it needs and closed below its
floor, is within the bribe's price; payment was tech-first; since 2026-12-27 the gold is counted at
the bribee's percentage and covers the whole price, `trade::gold_for_price`, and when one enemy is
too dear or refused the next is tried) -- in practice the bribers are the
*winners*, converting gold into a decisive second front (seed 5: the dogpile cuts the target from 13
cities to 2 and the briber-side winner closes out by domination 64 turns early). No new saved state;
no RNG.

**Peace by the forces at the front (`end_war_val_seen`, `front_forces`; once switch `PEACE_FORCES`).**
More Naval AI divides the value of peace by our attackers en route against theirs in our land
(`CvTeamAI::AI_endWarVal`, x200 / range(ratio, 200, 600)). Here the same scale applies to
`end_war_val` wherever this AI weighs peace (its own offers, `consider_offer`, the offers to
humans, its council votes): our units able to attack within 2 plots of their city where we have
the most (their next city) against theirs within 2 plots of ours that we can see, at least 2.
Nothing at the front: x1; four times their number: x1/2; six times or more: x1/3. A winner's
cash-out (peace for tribute) then goes ahead only when the tribute pays for what the army at
their gates is worth to us (the drop in our want for peace; nothing when no army is near), and a
bare peace offer is refused while our army stands there with three times theirs. That is the
expert's test the 30-turn rule lacked (docs/AI_LOG.md, "Wars"): sell the war when the next city
is out of reach, fight on when it is close.

**The march on (`campaign::under_way`; 2026-12-07; kept on judgment).** The cash-out may begin
after ten turns of war, and it sold wars whose army was still on its way. Of the 114 wars the
planner declared on seeds 1-12, 31 never had the army at a city of theirs and 26 had it there
without an attack; the declarer's own cash-out ended 21 of them (docs/AI_LOG.md, "War and peace
churn, counted; the march on"). A winner that does not want peace now neither offers the cash-out
nor takes the enemy's peace while its operation against that enemy is under way, up to 30 turns
of war (`MARCH_ON_TURNS`):
- the campaign's target (`choose_target`) is a city of theirs, and feasible;
- the stacks committed to it (`MISSIONAI_ASSAULT`) hold the force it needs;
- the nearest of them reaches the ring 2 plots from the target within 12 turns (`MARCH_TURNS`,
  the flood of `approach`), or stands within 2 plots of it already (an eta of 0).

It holds both ways. `manage` does not offer the cash-out (read only where the peace could be
offered: after `can_talk` and the treaty's trade check, so a vassal makes no peace of its own),
and `judge_offer` refuses the enemy's peace, bare or paid (`marches_on`: a winner, by
`end_war_val_seen`, that does not want peace, in a war that is not quiet; read only where the
peace would be taken; the reason shown is the probes' "war continues while a city of yours can
be taken"). Telemetry: `peace` / `march_on` and `march_on_refused`.

It is read before the cash-out's at-gates test ("Peace by the forces at the front", `fight_on`),
so with the committed force at the ring it decides in that test's place and never weighs the
tribute. Most firings are there (60 of 82 on seeds 1-12). The two estimators disagree at the
ring: the front counts the units within 2 plots of their city now and their army at our cities,
`under_way` the whole committed force and the lead stack's distance, and leaves out the enemy's
army at our cities (the march on acts only for a winner, yields to `want_peace` once the war is
being lost, and ends at 30 turns).

Kept on judgment: no measurable gain. At its 11 firings, over 30 turns, the winner held 0.25 more
cities (t 1.3) and the enemy 0.36 fewer (t -1.8); the army, gold and research were flat. Split
by where the army stood (6 firings at the ring, 5 marching) the readings disagree: the winner's
cities put the gain at the ring (+0.50, t 1.9; marching -0.05), the enemy's lost cities put it
where the army marched (8 / 4 of 20 rolls on / off; at the ring 6 / 10 of 24). Over whole games the declarer's cash-out still ended 22 of the wars whose
army never reached or never attacked a city (21 before). The hold on the enemy's offer, measured
on the rebased lineage at its 6 firings: the winner's cities +0.04, the enemy's -0.54 (t -2.0).
Still open:
- wars declared with the army far from its target. A war is declared once the army is staged at
  the campaign's rally city, up to 16 plots from the target; a war declared from 10 or more plots
  took a city 4 times in 20;
- a master's peace while the army marches on its vassal's city: the peace ends that war too,
  but the rule reads only the enemy's own cities (2 of the 42 accepted cash-outs that ended
  wars on seeds 1-12);
- whether holding is right where the enemy's army stands at our cities in like numbers (7 of the
  35 decisions the rule changed at the ring on seeds 1-24 of the rebased lineage);
- wars the enemy's peace still ends right after a firing because the operation is no longer
  under way at the offer, or the enemy has become the winner (5 of 8 such wars on seeds 1-24).

**Quiet wars end (`quiet_war`; once switch `QUIET_PEACE`).** More Naval AI makes peace in a war of
10+ turns where nothing happens and no stack is moving (`AI_doWar`). Here: past 15 turns, less
than two attacks' worth of war success on both sides, no army of ours near their cities nor of
theirs (that we see) near ours, and no stack of ours marching on them (the campaign's
`MISSIONAI_ASSAULT` tag) -- we offer peace, with tribute either way as the war values say.

**Dogpiles (`dogpile_power`; once switch `DOGPILE`).** In the war-of-expansion gate the power of a
target's current enemies counts with ours (More Naval AI's `AI_doWar` dogpile power; an enemy that
shares no landmass with it counts half): a civ busy on another front is a weaker target than its
defensive power says, and the runaway leader, at war with a neighbour, becomes reachable for the
civs around it. The rest of the gate (reachable, takeable, the leader's bar) is unchanged, and the
declaration's re-check (below) drops the war if the other front has closed since.

**No war of expansion on another's vassal** (2026-12-27): `territory_check` answers `vassal`; the master
is weighed as a target of its own. (The plan ended every such war the turn after it was chosen, and the
rule chose it again five turns later.)

**A casus belli** (docs/RAIDS.md, section 14) lowers the leader's bar against its target to 90% and adds
30 to its score, as much as the opposed alignment: the war costs half the weariness, and the casus belli
runs out. On its last turn a ready army declares without waiting to be staged.

**Demands** (`demand_gold`, 2026-12-27): on the trade cadence a team leader demands gold of each AI
leader it does not like (relation 0 or less) that would pay (`max_extorted`: 1.5 times its power, a city
within 16 plots by land), as much as that one parts with, 25 gold or more, once in the rules' pause of
10 turns. Never of a human, of its own bloc, or of a team it prepares a war on. The payer's relations
fall by 1 for 30 turns. Telemetry: the `demand` decisions. A declaration of war demanded of an AI
passes the same gates as one it is paid for (`war_refusal`: one war at a time, a target it can reach,
can beat and does not like too well, for an asker it does not dislike); there is one a deal, and none
in a peace treaty.

**Re-check before declaring (`still_a_target`; once switch `WAR_RECHECK`).** More Naval AI's "last
chance to change our mind" (`AI_doWar`): when a prepared war is about to be declared (the army
staged, or the 40-turn fallback), the target must still pass a gate that would choose it now --
the victory plan's, or the war of expansion's with 10% slack on the power bar and per-unit parity
for takeability (the army is massed at the border; the 120% margin selects wars, it does not
re-judge them). A target with new pacts behind it, a friend since, or cities our best attacker no
longer matches is dropped, the army kept for the next choice (`war_drop` decisions: power,
not_takeable, unreachable). The fallback drops the war too when not half its army stands (`no_army`),
but on the Endless Winter's holder. A trace line says each turn what a prepared war still waits for.

**Tech-trade discipline (`tech_denial`, `TechCtx`; once switch `TECH_DISCIPLINE`): removed
2026-11-28.** More Naval AI's `CvTeamAI::AI_techTrade` in an expert's form (no technology to the
victory rival, a premium from the clear leader, no military technology during a war, no monopoly
to a non-friend). It judged only technology trades, so it went when technology left deals
(docs/PORTING.md "Changes from FFH2"). Its measurements are in docs/AI_LOG.md, "Round 7c".

**Councils (`council.rs`; once switch `COUNCIL`).** The Overcouncil (the Overcouncil civic, good and
neutral civs) and Undercouncil (evil and neutral) meet every 10 and 15 turns once two civs run
their civic; members elect a head councilor, who proposes one resolution a session, and half the
population-weighted votes pass it. Before, every AI abstained and never proposed, so both were
inert. Now a member votes by what the resolution does to it (`council::value`): a war declared on
our enemy, or on a civ our own gate would attack, is welcome, less what our own answer to the
crusade it calls would cost us (`crusade::council_answer`; one we would refuse ourselves is unwelcome), one on us or a neighbour we would
not choose is not; a forced peace is judged like the peace it makes (`want_peace`, the war
values), stopping a winning front-runner and sparing a losing friend; an embargo against an
enemy or a disliked civ; a mana ban hurts a full member whose capital has the mana and helps
against the enemies who are and do (its repeal the other way round); a forced civic against our own civic values; trade routes (More Naval AI: a
large empire gains little), free trade, free units we can pay for, open borders and pacts by who
they bind us to; Fund Dissidents against the Overcouncil members we fight or dislike. Positive: yes; negative: no; nothing at stake: abstain. A resolution worth -300
or less (war on us, one of our cities given away) is defied (the rules' veto: unrest, and the
loyal membership lost). For head councilor we vote for ourselves when we stand, else our master,
else the candidate we like best that is neither our victory rival nor the clear leader. The head
councilor proposes the resolution that gains it most among those its model of the members' votes
(our AI's members by the same values, humans and other AIs abstaining) says will pass -- or, for
one in force that hurts it, will fail and so be repealed (not one whose whole effect came when it
passed: free units, Fund Dissidents; 2026-12-23); nothing when none does. Deterministic:
none of the C++ AI's defiance or proposal dice. Telemetry counts the results (`vote_passed`,
`vote_failed`) and the AI's `vote` and `election` decisions.

**Missionaries abroad (`units::missionary`, `production.rs`; once switch `MISSIONARY_ABROAD`).** More
Naval AI's missionary strategy: once the holy city of our state religion is ours and has its
shrine (a gold a turn for every city in the world with the religion), a missionary with no city of
ours to convert goes to a foreign city it may enter -- a civ at peace whose borders are open to us,
whose civics let the religion in and whose civilization does not drop it (the Order in an Infernal
city) -- cities without a religion first (the spread is then almost
sure), within 15 turns. Production weighs one such missionary like a building worth the shrine's
gold (`MISSIONARY_ABROAD_VALUE`, 60 of `building_value`'s 80 a gold (`valuation::gold_points`), for
the odds of failing on the way) against the best building, while such a city lies within 15 plots
on the landmass. It almost never fires: the shrine comes late (after turn 300, a Great Prophet's
work), open borders are rare by then, and a building nearly always outscores a gold a turn.

**Missionaries for our own cities (`production::missionary_home`, since 2026-12-27).** Weighed against
the best building too, for the cities he can walk to (`production::cities_to_convert`: on his landmass,
within 15 plots, no outpost; he himself sets out for one up to 25 turns away): what the state religion opens in the city of ours without it that gains most
(its happiness, the shrine's gold, the best building of the religion, over his turns and the
building's), at the odds of the spread. Before, one was asked for only when no building was left.

**Drafts (`draft.rs`).** A city in peril (`View::peril`) turns citizens into a defender at once wherever
the rules let it: under Military State, for the Bannor, by a city's perk. The full anger is paid only by a
city that is besieged or whose garrison the threat overwhelms (`oracle::garrison_endangered`), and
none while the last draft's anger lasts. In a Crusade the Bannor also draft idle citizens for the field.

## The Council of Esus (`esus.rs`)

What the AI does with a state religion of deniable raids and betrayal (docs/PORTING.md, "Changes
from FFH2"; a rules change, so not gated):

- **It raids**: its raid wars are deniable, so one costs a follower half as much (`diplomacy::raid_war_cost`).
- **Agents**: one at a time, a spare unit of the religion (no hero, guard or army unit, alone in its
  group) goes to the nearest foreign city, within 12 turns, that is open to it and lacks the
  religion, and spreads it there once the treasury covers the price (at most 200 gold). Seldom seen:
  docs/AI_LOG.md, "The Council of Esus's agents".
- **Deserters**: every estimate of an attack counts the guards left after the desertion
  (`combat_sim::visible_defenders`, `Game::engage_defenders`).
- **Ambush**: auto-sort gives each squad without an ambusher one from a squad with several
  (`squad_spread_ambushers`, the rules' code, for a human too). Veil of Night is started
  for a fight under way (`world_spells::ready_for_ritual`).

## Raid wars (`raid_wars.rs`)

A raid war (docs/RAIDS.md, section 13) is a rules change, so it is not gated on the AI. What
the AI does with it (2026-11-28):

**Nothing forbidden is ordered.** A raid war's enemy has no city target. Every place that picks a
city to attack counts wars of conquest only (`team_at_full_war`):
- the campaign's candidates and its war test (`campaign::candidates`, `candidates_war`);
- the march target (`military::war_target`);
- the opportune captures;
- the hunt's targets (`military::find_targets`: nothing on a raid enemy's land);
- the invasion's target overseas (`naval::amphibious_target`) and what keeps a stranded army there
  (`stranded::war_target_on`), since 2026-12-23;
- the cities overseas that make a sea-range technology worth more (`research::sea_targets`), since
  2026-12-23;
- the Raiders' raidable cities (`raids::raidable`);
- the main army's war (`armies::war_team`), since 2026-12-27: until then a raid war sized a conquest army and
  placed orders for it.

Nor does the AI fear for a city what a raid war forbids: its enemy's units are no part of an attack on
a city (`forecast::raider`: the hold forecasts, the approach, the allocator's alarm; since 2027-01-01).
They still count as a force near it (`production::local_threat`, the danger map).

**No stack crosses the cap by accident.** A raid enemy's land is closed to every group of ours
that stands in squads, except the raiding party (`raid_wars::off_limits`). Civilians may
enter: the cap does not count them.
- While its team is in a raid war, such a group moves one turn at a time (`raid_wars::step`,
  read by `units::move_to` and the campaign's `order`). The rules carry a move of many turns on
  at the start of each turn, before the AI sees it, and the cap counts where the turn ends. The
  move is not made at all when the destination, or the plot this turn's part ends on, is a raid
  enemy's land (telemetry `raid_war` / `kept_out`).
- The adjacent attacks (`best_adjacent`) skip such a plot, since the winner would advance onto
  it, and so does the Raiders' walk (a countryside plot can be owned by another team than its
  city's).
- Explorers choose no goal there and end no turn there (`kept_off`).
- A group found there at the start of its turn walks to our nearest city (`raid_wars::leave`,
  `leave`). It was there when the raid war was declared, or was pushed over.
Both sides follow these rules. The hunt and the defence fight a raid enemy's units on our own
land and do not follow them over the border.

**The raided side defends as today.** Its cities' guards sally by rule.

**Either side may escalate.** On the turns the war of expansion is considered (every 5 turns
from turn 50, with 2 or more cities) and with no war of conquest under way, a raid war's enemy
that passes the same bar as any target (`territory_target`) is declared war on. This escalates
the raid war (`diplomacy::escalate_raid`, `raid_war` / `escalates`). The treaty test does not
apply to a team we are at war with. The peace logic (`want_peace`, `quiet_war`, the cash-out)
already ran over every civilization at war with us, raid wars included. "One war at a time"
counts a raid war, so neither side prepares a third war while it lasts. (A raid war that pays may
be opened beside a war of conquest: below.)

**The raider's rule** (`diplomacy::declare_raid`; rewritten 2026-12-31, when it asked for the Raiders trait or the
Council of Esus by name). A team leader declares a raid war (`raid_war` / `declares`, why `pays`) when the raid it
would make brings in more than the raid war costs. It runs on the turns the war of expansion is considered,
when no target passes the war bar, with no war being prepared and no raid war under way, and a land army
at home of at most as many squads as its raid war allows (`Game::team_raid_war_squads`) that is free to set out.

- **What it brings**: the forecast take of the party's raid, for the turns until the countryside is stripped
  (`plunder::RaidSpot::take`). The Raiders trait and the Doviello's research are in the forecast.
- **What it costs** (`raid_war_cost`): 2 turns of our whole commerce (`RAID_WAR_TURNS`: goodwill, deals, open borders),
  times the target's power over ours (at least half, at most three times: the raid war may turn into a war); half
  as much when the raid is deniable (the Council of Esus), twice as much beside another war.

The candidates are the reachable neighbours (a shared landmass, within 16 plots) it has met, likes less than Pleased,
holds no treaty with and may declare a raid on, no vassal or master of ours, where the party's raid walk finds a
countryside plot now (`plunder::raid_spot`, within the raid war's quiet window, `raid_wars::walk_turns`). The one
whose raid takes most over its cost is declared on (`weighs` records each, in percent), and the party sets out the same
turn (`raid_set_out`, `party` / `sets_out`).

**Beside another war** (why `second_front`) also only when Armageddon has not begun, no city of ours is in peril,
the army is to spare (`raid_wars::spare_party`: in no operation, not commissioned, not the main army, free to leave where
it stands), and the target is no vassal and no stronger than us.

While the war of conquest lasts only an army already sent out is a raiding party (`raid_wars::parties`), and
the operation's force and the defence allocator leave it out (`raid_wars::groups_out`).

**Known limit:** at peace the search for a plot (`traits::raid_spot`) crosses no land closed to us, so both
rules find targets mostly among neighbours with open borders.

One army is the raiding party (`raid_wars::party`): the first small army on the enemy's land or
on its way there (tagged by the walk, below), else the first at home that is free to set out
(`ready_at_home`). Its group must be led by one of its own units that plays as an army, and it
must not be held in an invested city of ours. A group takes its orders from its head's role, so
an army escorting a settler, a group led by a hero of no army, and an army of one city defender
never reach the walk. A held army leaves its city only to attack. Before this test, 16 of 36
declared parties that never arrived could not set out; after it, 1 (2026-12-05, docs/AI_LOG.md,
"The raiding party's walk"). Only the leader of the raider team has one, and a vassal whose master's
raid wars it may join (`vassal_raid_offense`), within the bloc's squad cap. It plays first in
`military::army`, before the adjacent targets and the hunt (`party_turn`):
- Units of no army in its group (a scout, a hero) leave it at home: each would be a squad more.
- No other army's group takes its units (`military::merge_here`): taken, the party was dissolved
  on its way and its raid war ended quiet. It still takes other armies' units at home, which
  leave it again there; when one has become its head it loses the turn (left so: see below).
- It walks to the countryside of the enemy city whose forecast take is largest
  (`plunder::raid_walk`), a turn at a time. The plot it set out for
  is kept while it passes: the group's mission AI (`MISSIONAI_GUARD_BONUS`, which no other AI code
  uses) holds it, saved with the game, and set again after the turn's skip, which clears it (until
  2026-12-14 a party with moves left lost it and the next army at home took its place;
  docs/AI_LOG.md, "The raiding party's tag").
- On the enemy's land it counts `party` / `abroad` a turn.
- It takes the Raid order where the sally force's forecast is under `RAID_SALLY_ODDS`, and keeps it as
  section 9 says.
- When the plot it set out for fails (danger, a stronger defense) while it stands on a raid enemy's land, it
  takes another city's only within a turn's walk, else goes home and keeps to that (the mission AI then holds our
  city). Chosen anew, its target changed from one city to another as it came near each, and it
  walked back and forth between them (2026-12-31).
- With nothing it may raid it walks home (`party` / `goes_home`). With everyone home, the raid
  war lapses by the quiet rule.

Why the rule reads so (counted 2026-11-28, a throwaway trace over the 64 games below): of 316
raid wars the first rule declared that ended quiet, 189 had a party that set out and never
arrived, 41 a party another rule took first (an adjacent attack, the hunt), 22 no party, 22
every plot refused for danger, 15 no countryside within reach. The walk chose again each turn
and walked back and forth as the danger map changed. Moving a turn at a time, the party stood
short of the land with a mission that did not reach it, so the next turn another army or none
was the party.

Measured 2026-11-29 on 64 games (seeds 1-64, 6 civs, standard maps, 300 turns;
`FFH_TELEMETRY=1`), the rule as above, on master `649fa029` (mages and recon units are army units
there; a recon-only army is no party):

| | count |
|---|---|
| raid wars declared by the raider's rule | 258, in 49 games (why `raiders` 177, `aggressive` 81) |
| the party stood on the enemy's land within 8 turns of the declaration | 109 (42%) |
| took the Raid order / took gold at least once | 59 / 54 (21%) |
| raid takes in those raid wars, gold | 196 takes, 3159 gold |
| raid wars in all, cascades included, ended: quiet / peace / declared on / cap | 121 / 89 / 66 / 0 |
| escalations decided by `escalate_raid` (raided side / raider) | 41 / 14 |
| groups that left the land (`leave`) / moves refused (`kept_out`) | 36 / 895 |

The aim (2 in 3 parties on the land within 8 turns, more than half taking gold) is not met: 2 in 5
arrive, 1 in 5 takes gold. No raid war became a war through the cap. The same rule measured
2026-11-28 on the base with held cities: 244 declared, 41% arrived, 24% took gold.

Tried and dropped (docs/AI_LOG.md, "A raid declared only from the border"): staging the party and
declaring only when it is within 2 turns of its plot left 6 raid wars in 64 games.

With the party free to set out (2026-12-05, seeds 1-12, 300 turns, against master `85eed7b`): 55
raid wars declared instead of 66. The party stood on the land in 30 of them, as in the base, but
that is 55% of declarations instead of 45%. 14 ended quiet instead of 25. The largest
remaining cause is the danger test: once at war, every plot chosen from the peacetime view was
refused in 11 wars (docs/AI_LOG.md, "The raiding party's walk").

Continued (2026-12-06, seeds 1-12 and 101-112, against `02ffaec`; docs/AI_LOG.md, "The raiding
party's walk, continued"). Counted by the first block of each declared party that never stood on
the land, the danger test stopped 4 of 30, not 11; still walking (12, 8 of them overtaken by an
escalation) and no longer the party (8) come first.
- Reading the war's view at the declaration (`View` with the declaration's enemies) was measured
  and not kept. On the base's games it would have refused 8 parties that arrived for the 3 it
  caught. Played, the 3 parties it still saw stopped for danger met the target's units that
  walked up within 2 turns of the declaration, which no view at the declaration sees.
- The walk's reach is the quiet window read from the rules (`walk_turns`). The walk's estimate
  runs long: 7 of the 13 parties sent to plots 9 turns away stood on the land, in 5-7 turns.
- `merge_here` leaves the party's units out (2 of the 24 games: in one the party stood on the
  land instead of dissolving, 3 takes and 51 gold). Keeping the party from taking units was
  measured and not kept: in 2 of its 13 firings the base's lost turn had put an army of 6-8 units
  in the place of a party of 1-2, which arrived and took nothing. The party is the first small
  army ready at home, not the strongest.

Guardrail (`ab.sh`, seeds 1-12): only seed 12 plays out differently; at turn 100 military 12.6 ->
12.5, cities 4.2 -> 4.1, research 37.5 -> 36.9.

Against the base (master `649fa029`, the same 64 games):

| | base | raid wars |
|---|---|---|
| cities at turn 100 / 200 / 300 | 2.7 / 5.6 / 5.1 | 2.7 / 5.5 / 4.6 |
| population at turn 100 / 200 / 300 | 8.7 / 26.7 / 26.2 | 8.7 / 26.3 / 23.6 |
| military at turn 100 / 200 / 300 | 9.7 / 20.3 / 22.4 | 9.7 / 20.6 / 21.1 |
| research at turn 100 / 200 / 300 | 16.7 / 59.7 / 131.4 | 16.7 / 59.0 / 119.1 |
| players at turn 300 (alive) | 717 (615) | 780 (660) |
| wars declared on a plan (telemetry `war`) / raid wars declared | 787 / 0 | 870 / 258 |
| pairs of teams newly at war / in a raid war (`ffh stats`) | 920 / 0 | 1132 / 285 |
| cities captured civ from civ (hand-overs to a vassal apart) | 694 (134) | 675 (153) |
| cities taken by barbarians / destroyed | 353 / 257 | 354 / 303 |
| eliminations | 102 | 120 |

49 of the 64 games play out differently. The averages at turn 300 are over 63 more players: the
cities of all players together fall by 3%, the population by 3%. 66 of the wars are raid wars that
became wars; the rest of the rise in wars, eliminations and destroyed cities is not traced.

Turn time, the 64 games timed back to back twice, 4 games at a time: the 15 games that play out the
same take the same time (31.2 and 31.1 ms a turn); the 49 that differ take 6% more on average (30.7
and 32.5 ms) with a median change per game of 1%, and a game's change does not rise with the turns
it spends in raid wars (correlation -0.26). The slowest single turn is 3.8 s (1.7 s in the base, on
the same seed).

## Armies (`armies.rs`)

This game's own system (docs/ARMIES.md). The rules' army sync gives every group of army units an
army, so the AI's movement logic (`military.rs`, `campaign.rs`) drives each army unchanged: a
city-attack stack is an army, a city's defenders are its garrison. A trained unit stands in the
city that trained it; the AI sets no waypoints. What an expert adds is the army's reinforcements,
once a turn before the governed cities. The rules' requisition and marching recruits, which this
section described until 2026-11-23, were removed with the rules (docs/AI_LOG.md, "Requisition and
marching recruits").

- **The main army and its target size.** At war, or preparing one, the main field army is the
  largest army of at least two units not disbanding (the nearest to the enemy's
  cities on ties), an army with a way by land to a city of theirs before one without (shut in by a third
  team's closed borders, or on another landmass). The enemy is the team the war is prepared against, else
  one at war with us, raid wars left out: of several, the one the campaign's stacks were last sent
  against, else the nearest by land (`armies::war_team`). Its target size (`Army::target_size`, the AI's bookkeeping: the rules do not
  read it) is the army the war needs (`diplomacy::army_needed_for_war`), and no other army has one
  (at peace, none). The main army so far stays the main one while it is at least two thirds the
  size of the largest. (Until supply lines were removed, 2026-11-29, an army out of supply was no
  main army for the turn.) (Switching whenever another
  stack was a unit larger, as the AI's stacks split for strikes and merge again, withdrew a third
  of the requisition orders placed in the first games.)
- **Orders for the army** (`order_cities`). While the main army is short of its target size
  (`shortfall`: its units, our field units outside it on its landmass with a way to it, and the field
  orders in the queues of our cities it can be walked to from over land open to us, the empire orders and a directly ruled city's own field unit at the head of its queue,
  counted), the AI places empire unit orders (docs/GOVERNORS.md: ahead of the governor's choice) in
  as many governed cities as the army lacks units, one per city: cities on the army's landmass
  whose unit can reach it over land open to us, the soonest to deliver first (its production turns there plus
  its march by land, within 20 turns, `ORDER_HORIZON`; a guess from the distance ranks them, the
  land path confirms them). Not a city that needs its production for itself (`can_spare`: one
  without a defender, under a threat its garrison would not hold, or training a defender of its
  own), nor one with an empire order already queued or a ritual under way. Nothing is withdrawn:
  an order beyond the need completes, and a city in danger drops its empire orders for a defender
  (`governor::yield_to_defense`). Directly ruled cities get no such orders: they choose by
  `production.rs`. The unit (`reinforcement_unit`): siege while siege is less than a third of the
  army, then the best attacker against cities; only army units.
- **Muster** (`armies::muster`; docs/MUSTER.md, section 9; 2026-12-01, a rules change, not
  measured). Before those orders, a short main army that stands in one of our cities where the
  rules allow a muster (`army_muster_refusal`), with no mission queued (not passing through), has
  the unit it would order there (`reinforcement_unit`) trained into it: a muster pick, the
  `muster` decision in telemetry. The city is one that `order_cities` would draw on (it can spare
  its production, no ritual under way, no empire order or pick queued: one at a time), governed or
  run by hand alike; the pick counts against the shortfall as an empire order does. The army
  moves as before: the AI keeps its group's activity (the rules put a mustering army to sleep), and
  when the campaign moves it the rules end the muster and withdraw the pick. A city run by hand in
  danger (no defender, or a garrison the threat overwhelms) drops its picks for a defender
  (`armies::drop_muster_picks`, from `production::emergency`), as a governed one drops its empire
  orders. `coming` counts a directly ruled city's own field order as the first one behind its lead
  orders (a pick may lead its queue).
  An army the war's operations march or strike with (`campaign::marching`) places no muster: its next
  step would end it, and the pool's first pick would lose its production. The cities get the orders.
- **The military civic** (docs/MUSTER.md, section 9; 2026-12-01, a rules change, not measured).
  `empire::civic_value`: while the soldiers' upkeep curve costs gold the commissions would lift
  (`armies::commission_saving`: the curve's cost less its cost with the largest land armies of two
  or more units commissioned up to the cap; held, what the commissions lift now; both by the
  rules' tally, `Game::player_soldier_tally_with`, where a goblin is half a soldier), the civic with
  `commissions` (Military State) is worth that saving at the gold weight, times `valuation::COMMISSION_GROWTH`
  for the army's growth while it is held, on top of its other terms. Until 2027-01-01 it won its Labor option
  outright (`COMMISSION_OUTRIGHT`); the owner ordered that removed (docs/AI_LOG.md, "The Labor civics"). Pricing the saving as an ordinary term without the outright was measured and not kept
  (docs/AI_LOG.md, "The civic cliff"): the civic then lost to its -25% culture, which
  `civic_value`'s commerce-modifier term charged at 100 times its commerce (it read
  `Player::commerce_rate`, stored x100, until 2026-12-06), and the empires paid three times the
  curve's gold. Measured again with that term fixed and not kept (docs/AI_LOG.md, "Military State
  without its outright, the commerce term fixed"): the civic then loses to the other Labor civics'
  XML weight (Arete and Caste System 300 a city, Guilds 500, Military State none) unless its
  saving passes 160 to 270 gold a turn at 8 cities, and to Apprenticeship and Tribalism on small
  savings; adopted 57 -> 37 times on seeds 1-12, the curve's gold 32,481 -> 56,893, techs -2.1
  by turn 300 at the civ-games where it changed the choice. Measured a third time on civic values
  derived from the rules (docs/AI_LOG.md, "Civics by what they do") and not kept: the civic then
  loses to Caste System's and Apprenticeship's specialists and workers, and at 32 firings over 10
  turns unit costs rose 38 gold a turn (t 3.5), the research share fell 11.8 points (t -4.6),
  techs 0.53 (t -3.6) and soldiers 1.44 (t -2.0): the saving is a floor of what the civic is worth.
  `armies::commissions` (each turn under the civic): a commission held by an army no longer worth
  one (a lone unit left, disbanding, city defenders only) and with no pool picks goes back; the
  main army holds one, the smallest commissioned army (one mustering nothing first) giving its own
  up when the cap is full; then the largest other armies of two or more units by places, then the
  older. A commissioned main army in one of our cities musters from the pool (`pool_muster`):
  every unit it lacks, each as `reinforcement_unit` would choose with the earlier picks counted,
  up to the commission's places (four of the player's squads, 20 at full squad size) and as many as
  the pool pays within `ORDER_HORIZON` (20) turns, the rest left to the cities, in one command
  per role (no `can_spare`, no "one at a time": every city pays); the picks count in `shortfall` and
  the siege share, so no empire order is placed for them. In `military::army`, after the war's
  operations (`campaign::act`) and before the hunt and the gathering, `armies::commissioned_move`: a
  commissioned army not committed by the campaign holds while its pool muster has picks left; the
  main army short of its size, standing where it cannot muster, with no visible enemy attacker
  within 3 tiles, walks to the nearest of our cities that can train its reinforcement within 6 turns
  (the `muster` decision `walk`). Raid wars count a commissioned army as `ceil(places / 5)` squads
  (`raid_wars::army_squads`). Promotions: the rules' automatic promotion asks
  `Controller::choose_promotion`, which is `units::best_promotion`, the choice the AI's own pass
  (`units::upkeep`) makes, so the two agree. Neither takes a card promotion worth 0 or less to the unit
  (an Evoker for a healer).
- **Gathering.** The new attackers stand in their cities as any unit; the campaign's movement
  (`campaign.rs`) commits the stacks near the war's target and gathers them, and an idle field
  stack with nothing else to do this turn on the main army's landmass walks to it
  (`armies::join_main_army`, `military::army`'s last resort).
- **Empire orders are the player's.** Where the AI clears a city's own orders (the emergency switch
  to a defender, the rebuild in financial trouble, a process giving way) it keeps the empire orders
  at the front (`production::clear_own_orders`); the one case that drops them is a governed city
  in danger (`governor::yield_to_defense`, above); a unit of an empire order is the army's, not the
  city's own fighter for the emergency switch.
- **One garrison overnight** (`armies::to_garrisons`, `from_garrisons`; 2026-12-27). Squads never
  mix armies, so five field units in five groups in a city were five squads of one, and its attackers
  met them one after another. At the end of the turn, before the squads are sorted, every land army in
  one of our cities joins the garrison: not the main army, a commissioned one, one with muster
  picks, one with a standing order, disbanding, or followed by a fleet or a vassal, nor the raiding party, nor a group with a
  hero in it. Only the army goes; the groups and their orders stay. At the start of the next turn,
  before diplomacy looks for a raiding party, each group led by a field unit is an army again, so it
  attacks in its own squads and the main army and commissions are chosen among the same armies.
- **Defenders in the garrison.** A city defender that walked to another of its cities was an army
  of one there (the rules keep an army that enters a city an army); it joins that city's garrison,
  so the garrison shows what holds the city and the Military screen only the field armies (a taken-over
  turn-180 game had 10 armies of one unit, most of them defenders in cities).
- **Casters and explorers in armies** (2026-11-29: the rules made mages and recon units army
  units, docs/ARMIES.md). A rules change, so the AI was made to go on as before, not measured
  for it. A caster that marches with a stack (a war wizard, `magic::join_stack`) is now in the
  stack's army, as docs/AI.md "the caster school" means by "marches with the army"; the sizes the
  AI reads count the army's fighters only (`armies::army_fighters`: all but the arcane casters,
  `magic::arcane`), so the main army's choice (two fighters at least), its shortfall and its siege
  share are what they were, and the campaign's force estimates already left casters out
  (`campaign::fights`). `army_needed_for_war` and `army_size` count units by AI role, so neither
  changed. Recon units in a field role (a Hunter, a Ranger, an Assassin as `UNITAI_ATTACK`) are
  soldiers and count; `reinforcement_unit` may now pick one (they serve in armies now). An
  explorer (`UNITAI_EXPLORE`) or a lone caster is a one-unit army: `join_main_army` skips both
  (their roles move them), an explorer overseas is no army a ship comes for
  (`stranded::may_wait_overseas`, `stranded::stranded_at`), and a lone caster's work
  (`units::caster`: blessings, city spells, terraforming) goes where the work is (until
  2026-11-29 only to plots with a supply line or in our land). City mages and terraformers keep to our territory
  (`MOVE_SAFE_TERRITORY`) where there is such a way, else they cross open borders or unrevealed land, and
  pass over a goal with no way to it (`units::first_with_a_way`, since 2026-12-23). City mages stay in their cities' garrisons, which the garrison quotas
  count by AI role as before (`production::garrison`).

A sanity run (2026-11-23; `ffh-stress`, 4 seeds, 150 turns; not compared against the base, not a
verdict): no panic or check failure; main armies of 4.8 to 6.7 units on average at war (max 8, the
stack limit), 7 to 65 such empire orders a game, 1 to 2 civilization cities conquered a game by
turn 150.

## Battle tactics (retired)

Battle tactics (docs/TACTICS.md) were retired on 2026-11-21 (the owner's decision), and
`tactics.rs` with them: squads do their work (who fights, where each stands), and the AI leaves its
squads Auto, auto-sorted (`squads.rs`; docs/ENGAGEMENTS.md, "Squads"). The rule it played
(Charge, Volley or Line by the body's kinds of units) and its measurements are in docs/TACTICS.md.

## Armies stranded overseas (`stranded.rs`)

Supply lines were removed on 2026-11-29 (the owner's decision; docs/SUPPLY.md), and with them the
AI's supply rules: the move gate (no move refused beyond the line), falling back when hungry or
starving, the re-planning of cut armies every turn, the last-resort disbanding of an army starved
with no way home, casters kept to plots with a line, and the main army chosen only among armies in
supply. What is kept **(default)** is the rescue of armies left overseas, now triggered by where
the army stands rather than by a cut line.

**Going home** (`stranded::go_home`, from `military::army` once a stack has merged, before its
captures and attacks, and since 2026-12-23 from `units::garrison_unit` and `units::caster`, for a city
defender or a caster overseas, as For the Horde leaves them): an army (`stranded::army_of`: an army of a player that is no barbarian;
not of recon units only) on a landmass without a city or settler of ours, with nothing to fight
there (`war_target_on`: no city of a team at war with us, barbarians included, a raid war left out, and not our
amphibious assault's target), goes home:

- on its way to a city of ours (its saved mission, `reserves.rs`), it goes on to that city;
- it boards a transport of ours (no sea explorer, `naval::takes_army`) on its plot (a city), or steps onto one on a water plot beside it
  (units the ship has no room for are left in boats there and go home in boats);
- else it walks home in boats when the way over water is in our range and no enemy warship it sees
  is within 3 plots (`naval::walk_home_in_boats`, docs/NAVAL.md, section 8), and keeps to the city it chose;
- else it walks to the port nearest our nearest city that it and our ships may enter (a coastal
  city of another team, on a sea one of our ports is on: open borders or a vassal, not a barbarian
  city, which no ship of ours may enter), or, with no such port in reach (10 turns of the flood), to the
  nearest open coast of such a sea, in our range and not closed to us (`open_coast`),
  and waits there for a ship (the group's mission AI `MISSIONAI_PICKUP` on its plot, as a settler
  waiting in port asks for one); with neither it asks for nothing.

The transport's side is `naval::pickup`: the empty transport that reaches the waiting army soonest
(one per army; before a waiting settler and the assault's staging port) sails for it, waits in
that port, or on the water beside that coast, while the army boards (`stranded::may_wait_overseas` keeps the request alive), then
carries it home; a ship beside an army of ours stranded on a land plot (`stranded::stranded_at`)
takes it aboard; a port of ours builds a transport when none of ours can come there (one on another sea is
none) and the new one could (`production::decide`, `army_ship`; `naval::new_ship_for_army`, since 2026-12-23). An explorer overseas is no army waiting to go home.

**Investment** (`stranded::may_leave_investment`, docs/SIEGES.md): a force investing an enemy city
keeps enough units next to it that the move does not end the investment; capturing the target city
and relieving an invested home city come first.

Telemetry: the decision `stranded` (`pickup_board` (`idle`), `pickup_request`, `to_port`,
`no_port`, and from `naval.rs` the transport's `pickup_sail` and the walk home `boats_home`). Cost: one flood of 10 turns for an army overseas with no ship and no
way home in boats.

Cutting an invader's line was built and measured, and not kept (2026-11-10; docs/AI_LOG.md; the
last commit with the code: `f5558d91`). The measures of the AI's supply rules are in docs/SUPPLY.md
as of `b7dade1d`.

## Caravans (`caravans.rs`)

The AI's side of docs/TRADE.md (section 8), a rules change's AI: ad hoc, not gated on win rates.

**An offer's worth** is what the route would pay us a turn in hundredths: its owner's pay
(`RouteOffer::owner_pay_x100`), plus the destination's share when the destination is ours, plus on
a foreign route its cargo's premium (each loaded caravan's half x its premium / 100). An offer
whose path crosses a sea an enemy closes to us, or contests with at least our strength, as we see it
(`threatened`), is skipped: a route closed later keeps its slot. (Until 2026-12-27 any patrol there
dropped the offer, that of a team at peace with us too.) **Cargo** (`choose_cargo`): each caravan of a foreign route takes a
luxury of which we have a spare copy (`route_cargo_options`, never `only_copy`), the highest
`premium_percent` first, the two different; a strategic or mana resource the same way only to our
vassal or master, or to a team at war with a civilization we are at war with (the barbarians do not
count). The cargo is chosen again when the Caravan establishes; a refused cargo
establishes the route with none.

**The plans** (`plans`): with routes free, the best offer among the cities `city_origin_refusal`
accepts, then the best once that one is established, and so on, one for each free route (a city is
an origin as often as its limit allows, a pair of cities is linked once, ties to the lower id).

**Asking for Caravans** (`caravans::turn`, once a turn in `play_turn`, beside the outposts): on a
plan turn (`plan_turn`: every 5 turns with a route free, every 10 with none, staggered by player
id), a Caravan for each route free that none alive without a route or in training claims (or, with
none free and none of those, a replacement), each for the next plan that repays it within 30 turns
(worth x 30 >= its hammers x 100; the 30 scaled by the game speed's training percent, so a slower
game's dearer Caravan still repays). One beside another in training, or out of the only city a
civilization has (a foreign route: it has no other), must repay within 15. A Caravan is put first in
the origin's queue (an empire order in a governed city). The build it interrupts keeps its
production. When the origin cannot train it, trains one already, is unsafe (no defender, or the
threat near it above half its garrison's defence: a governed city without a defender drops the empire
order for its garrison; a Caravan that repays within 15 turns and is trained in 3 at most is refused only
under the threat that would take the order off again, `oracle::garrison_endangered`) or holds a ritual in progress, the nearest city of its landmass within 5
plots that can trains it, and it walks there; the decision `no_city` says why none does. A Caravan
whose order gave way to the garrison half trained is asked for again every turn, not on the next plan
turn (`caravan_interrupted`). (Until 2026-12-25 one was trained at a time, and none
with a single city: docs/AI_LOG.md, "A Caravan for every free route".)
(Before 2026-11-22 this was a step of `production::decide`, behind its `safe` test. A city
decides only when its queue empties, and the AI places empire orders only in its empire cities, so
the best origin often never asked: in 12 games the first route came at a median of turn 72, now 61.)

**The technology** (`research::caravan_value`): while Caravans are closed to us, the technology that
opens them (Cartography) is worth what the first routes would pay (`first_routes`: the best pairs of
our cities on a landmass, and of ours with a foreign city there that we know behind open borders already
signed, up to the route limit, by plot distance), at the weight of a worked tile's
commerce; nothing while they would not repay their Caravans.

**Replacing**: with no route free, the plan is the best offer from a city that could be the origin
once our least-paying route is dissolved, when it is worth at least twice what that route pays. A
route pays its stored pay. A closed one counts what it paid open (its growth, the plot distance as
its length) until 10 turns after it closed (`Route::closed_since`), 0 from then, and 0 at once when
it closed for war with the destination's owner. One whose first caravan has not arrived counts what
it will pay at its length. With more routes than the limit (what gave one is gone) nothing is replaced:
dissolving one frees none.

**Refitting** (`best_refit`): with no route free, a Caravan may instead load cargo on a foreign route
that runs without (or with less), at what the premiums `choose_cargo` would earn there now add, when that
gains more than the best replacement and repays within 15 turns.

**The Caravan with no route** (`units::play`): on any turn it stands where it can establish a route,
else on plan turns. With a plan from the city it stands in, it establishes that route with its cargo
(dissolving the one it replaces in the same decision, after checking the destination still passes).
Else it walks to the origin of the best plan where no other Caravan waits: an ordinary land move, only
to origins on its own landmass that it has a unit path to, kept between plan turns. With no plan it
waits in the nearest city of ours. **Caravans in a route** take no orders: `units::play` skips their
groups before anything touches them (and their promotions and upgrades), and `production::garrison`
counts no Caravan as a defender.

**Raids.** An enemy caravan (a team at war) on land is a hunt target wherever a stack reaches it
(`military::find_targets`: not limited to 6 plots of our cities like other units), its value raised
by 5 per gold of plunder (`TRADE_PLUNDER_TURNS` x its pay, at most +1000); at sea it is a warship's
target (`warships::targets`, a prize: the 500 bar). (The raids of units of hidden
nationality went with the promotion, 2026-12-23.) **Guarding**: the
seas our open routes' paths cross are the warships' guard need after our ports' and our outposts'
lanes (`warships::guard`).

**Open borders** (`open_borders_why`), never with a team we prepare a war on: a trade-route
reason is one attitude step (2 on
`diplomacy::relation`'s scale) toward open borders, for the side deciding (offering, answering, or
keeping a deal). The reason holds when any of:
- a route of ours to their cities would pay us more than our best domestic pair (with a route
  free) or our least-paying route (with none); or
- a route of theirs into our cities would pay our city at least 100 hundredths a turn (the
  destination's share: commerce for nothing); or
- most of our field units on the landmass of an enemy's city (one of the three nearest ours) have no way
  to it, and most would have one over their land (`campaign::passage_wanted`, since 2026-12-27: not a
  trade reason, but our army does nothing for the whole war without it). Under open borders the question is
  whether they would lose that way with them, so the deal is kept.

The first two are estimated with the plot distance as the length (`route_pay_total_x100`, over land, growth
0): no path search. Never with the team we prepare a war on or our worst enemy. With the reason, a
deal is kept whatever the attitude (`keep_deal`, for a human partner: between AIs only a rules
denial cancels), and right after a peace the AI offers open borders again when the reason holds.
The rules let the item be traded once either team has a tech with `open_borders_trading` (FFH2:
Cartography); telemetry counts the offers that stopped there (`no_tech`). What ended open borders
between AIs in 12 games: only war declarations (18 deals, `team_declare_war`). The routes closed for
"no open borders" were routes whose destination changed hands: 34 of 35 closures went to a
civilization born in the game (a House breaking away, under the Houses as vassal players removed
on 2026-11-21).

**Values**: `trade_routes`, `coastal_trade_routes` and `trade_route_modifier` (buildings, civics,
techs, votes) are valued at what one of our open routes pays now (their mean, 300 hundredths with
none: `route_worth_x100`). A building's `trade_routes` is one more origin, not one more route: it
counts only where the player has more routes free than its cities can start (`opened_routes`), and
the static building value leaves it out.

**Cost**: the memo (`Ai::caravans`) keeps each city's offers and the player's plan for the turn
while our routes, the cities, our wars and open borders are unchanged. With the plan turns, the AI's
caravan work costs about 0.8 ms a game turn at turns 150-199 of seed 5 (6 civilizations, standard
map), down from 5.1 ms, and route searches fell from 17.4 to 6.9 a game turn, 4.1 of them the
rules' (`FFH_ROUTE_PATHS=150,199 ffh autoplay --seed 5 --civs 6 --size WORLDSIZE_STANDARD --turns
200`). A cache of offers across turns keyed by a fingerprint of the map was tried and dropped:
borders grow nearly every turn, so it never hit.

Telemetry (`decisions.caravan`): `ask` / `ask_replace` (a Caravan put in production; why `domestic`
/ `foreign`), `ask_refused`, `establish`, `replace`, `establish_failed` / `replace_failed` (the
refusal's key), `cargo` (why `luxury_new`, `luxury_cargo`, `strategic_*`, `mana_*`: the class and
the premium level; value the premium), `offer_skipped` (`patrolled_sea`), `ask_refit` / `refit` / `refit_failed`, `no_city` (`unsafe`, `ritual`, `cannot_train`, `training`), `attack` (`war` /
`hidden`, plunder as value), `open_borders` (`route_reason_offer_own` / `_inbound`,
`route_reason_accept_own` / `_inbound`, `route_reason_signed`,
`army_reason_offer`, `army_reason_accept`, `army_reason_signed`, `no_tech`, `item_refused`).
Measures: docs/TRADE.md, section 10.

## Governors (`governor.rs`)

This game's own system (docs/GOVERNORS.md). Any city may have a governor under any civic since
2026-11-21; the AI still follows its government (`wants_governors`, `choose_governance`): under
Despotism or God King it rules every city by hand, on its production ladder (`production::decide`);
under any other government it gives every city a governor. (Governors v2, 2026-11-10, had the civic
decide it for every player; whether the AI should choose otherwise is not measured.) Three things
live here: what a governor builds (the human's governed cities as well as the AI's), the AI's empire
priorities, and the AI's empire orders.

- **The governor's production** (`decide`, called by `production::choose` for a governed city): the
  garrison the city's danger asks for (`garrison_need`: one defender, the threat's, the rival
  civilizations', the role's, and for an AI a lifeboat's or a victory city's extra ones,
  `victory::guard` and `ending::guard`), or before its soldier the guards' upgrade where the forecasts say it
  holds better, and after it the upgrade asked alone (the fortification demand, "Cities"; why
  `governor_fortify`, which in a city whose garrison is endangered also drops its empire orders, `defender_first`); a building that opens units, by the ladder's own rules
  (`unit_building`: `production::enabler_building` in a safe city of size 2, else
  `casters::caster_building` while the AI wants a caster, `casters::wants_guild`, else at war `campaign::siege_building`; such a building is worth
  nothing to `building_value`, so until 2026-11-24 no governor chose one); the best building by `building_value` per turn
  of production, up to half again for the role's flavors (`ranked_buildings`); a missionary for a role that weighs religion; the role's process. Never
  a wonder or a palace (those are empire orders). `plan(g, c, n)` is the next `n` buildings in the
  order `decide` picks them (one ranking by the same score, no simulation of what each one changes;
  the client shows it as the governor's plan). The empire orders go
  ahead of the governor's choice, which resumes after them. The AI's emergency switch to a
  defender and its rebuild in financial trouble judge a governed city by this choice and keep the
  empire orders; the wonder emphasis and the Philosophical great-people emphasis
  keep to directly ruled cities (a governed city's emphasis is its role's).
- **Empire orders** (`turn`, once a turn before `armies::prepare`, for an AI player whose cities are
  governed). In its capital and its three most productive other governed cities (`empire_cities`:
  the directly ruled set before v2), each with no empire order queued, the AI's own ladder
  (`production::decide`, the directly ruled city's choice) is asked; what it picks becomes an
  empire order (`place`, `Game::city_push_empire_order`, the unit's AI type kept) unless the
  governor does it itself (`empire_order`: a city defender, an ordinary building, a process). So
  settlers, wonders, rituals and world projects, heroes, casters, missionaries, explorers, ships,
  siege and field attackers come from those cities as they did from the directly ruled ones; a
  field unit stands in its city when trained and the campaign's movement takes it to the main
  army ("Armies"). A Work Boat is ordered in any governed coastal city that is not in danger, for
  the unimproved resources a boat can sail to from it (`production::sea_resources_unimproved_reachable`),
  while fewer boats than that float on those waters or are in training there (`work_boat_wanted`).
  A landmass with none of the four, no worker, and unimproved worked plots orders its first worker in its most
  productive safe governed city of size 2 or more (since 2026-12-23).
  The cards' national units are empire orders too, in the most productive city that can train them
  (`cards_battle_magic::order_unit`, since 2026-12-23).
  Four more orders go to the most productive governed and safe city that can make the item when none of
  the four can (`other_city`, `other_wonder`): a religion's hero (only a city with the religion trains the Gibbon, only
  the holy city the Meshabber of Dis or the Mithril Golem; also when of the four only a slower capital
  can), if it takes at most 60 turns (`CITY_HERO_TURNS`, ad hoc); the Grigori's Medic, whose Infirmary
  the governors build outside the four first (`civs::wanted_army_unit`, `grigori::infirmary`: in the four
  the war's attackers go ahead of it); a caster for the corps, where the only Mage Guild stands elsewhere;
  and last a wonder (the Great Lighthouse of the only port with a Lighthouse) that scores as
  `wonder_beside` asks beside the city's best ordinary building.
  Workers come only as empire orders: no governor trains one. A governed city without a defender, or
  whose garrison the threat around it overwhelms, drops its empire orders (their progress kept with
  each item) and its governor chooses again (`yield_to_defense`), which puts the defender first;
  while that holds it gets no new empire order, the Work Boat's included (`defender_first`). A
  defender already first (the emergency switch's, the same choice) stays. Traced (`governors: empire
  order in ...`) and in telemetry (decision `empire_order` with the ladder's reason). Until
  2026-12-05 the governor stopped training soldiers against an overwhelming threat at its quota plus
  2 (the ladder's cap) while the yield fired without it: past the cap the yield re-chose a building
  and the next empire order, often the field unit it had just dropped, went back ahead of it, turn
  after turn (`governor>governor_yield` in `vital_signs.py` section 11); the governor now has no cap
  (docs/AI_LOG.md, "The governor's yield to defense"). The ladder is asked every turn and its first
  answer is taken, so an answer the governor owns and will not act on stops every step below it for
  as long as it is given. In a governed city the ladder therefore stops at such a step only where
  the governor does the same (`production::decide`, `governed`): its garrison quota is the
  governor's (`garrison_need`, not the hand-run quota with its capital defender),
  its `unit_enabler` step is skipped, and a hook that asks for one particular ordinary building or a
  process (the caster corps' Mage Guild, the campaign's Siege Workshop, a civilization's or a
  trait's building, the culture process of a victory) is passed over. Its general building steps
  (`building_interleave`, `building`, `economy_building_strained`) still stop it: they mean "a
  building now", which is the governor's own order. Before 2026-11-24 the ladder answered
  `unit_enabler` for 6,409 city-turns in 8 games of 300 turns (runs of up to 53 turns), and the
  wonder step, which compares a wonder with the building the ladder names, took the Training Yard's
  value of 0 as its bar and put any wonder ahead (docs/AI_LOG.md, "FFH2 rules the AI used wrongly").
- **Priorities** (`set_priorities`, once a turn, set only when they change): at war with a
  civilization whose combat units we know of stand within 3 plots of one of our cities, the
  garrison and production roles, kept until there is no war with a civilization left; otherwise
  the two roles whose flavors best match the leader's (the sum over flavors of the role's weight
  times the leader's). The AI never overrides a city's proposed role. It does not weigh who
  governs when it chooses civics.

Two corrections the measurements asked for (`empire orders` placed by asking the ladder every
turn): the ladder's fillers (`army_interleave`, `army`, `attacker`, `elite`) become empire orders
only at the governor's choice point (`at_choice_point`: its own order not started, a process, or
none; never a ritual, started or not), as a directly ruled city takes them only when it chooses its next build (asked every turn,
62% of the empire orders were `army_interleave`); and where the ladder names an ordinary building
at that choice point, the wonder it ranks nearest goes ahead when it scores at least three
quarters as much (`wonder_beside`: the governor builds the ordinary buildings in its own order, so
the ladder kept naming the same one and the wonders it would turn to next never came).

Measured (2026-11-10; 8 civilizations, standard map, 300 turns, seeds 1-8; per game; base: the
commit before governors v2, four directly ruled cities per AI; rules only: governors v2 without
the AI's empire orders; about 85% of the AIs adopted a governing government in each side):

| | base | rules only | empire orders |
|---|---|---|---|
| cities founded | 57.0 | 51.4 | 57.1 |
| cities founded after turn 150 | 10.5 | 5.9 | 10.1 |
| settlers built | 49.0 | 38.1 | 50.0 |
| world wonders standing at turn 300 | 10.4 | 2.0 | 16.5 |
| projects (rituals) at turn 300 | 0.9 | 0.6 | 1.1 |
| cities captured from civilizations | 23.4 | 19.8 | 22.9 |
| military units of all civilizations at turn 300 | 395 | 280 | 373 |

Without empire orders expansion after turn 150 halved, world wonders fell to a fifth and armies
by 30%; with them each count is back at the base or above it (world wonders above: the wonder
step fires on a near second as well as on the ladder's first choice). Average population at turn
300: 52.4 base, 53.1 rules only, 52.6 with empire orders; research 203 / 233 / 183 (wide spread
between seeds).

## Houses

Removed with the Houses on 2026-11-28 (docs/EMPIRE.md, section 11; git history of
docs/HOUSES.md): the leader pick and the war term (`house_war_cost`) went with them. What the AI
governs is in docs/GOVERNORS.md.

## Random events (`events.rs`)

The rules offer an AI player the trigger's events it can do, in trigger order (`player_trigger_data`).
Until `choose_event` was implemented the controller default took the first, and FfH lists the
decline / pay / lose-a-unit answer first in many triggers: War Games disbanded the unit, the Strange
Advisor added inflation for good, Clairone's first answer turned down a free Great Artist, the Spider
Mine's third released a Giant Spider, and every Adaptive leader (Varn, Cardith, Cassiel) became
Aggressive every 100 turns. About 78 events fire per 300-turn game, about 25 of them with a real
choice (seeds 1-8). That count is from before the weighted random events were removed
(docs/PORTING.md, "No random events"); only the triggers that rules code fires still come up.

`events::value` follows C++ `AI_eventValue` term by term in one unit (gold) instead of the C++ mix
of gold, hammers x100 and per-turn yields x20: gold, tech progress, free units (great people 600)
and buildings at twice their hammers, a disbanded unit and its experience, golden ages, building
yield/commerce changes in the cities that have the building, happiness and health only where a city
is at or near its cap, food, population, revolt and hurry anger, plot yields, improvements, routes
and resources, experience and free promotions, unit support, inflation on the pre-inflation costs,
the Armageddon counter by alignment, religion conversions, attitude, follow-up and cleared events.
Permanent changes count 50 turns. No random draws: `rand(iAIValue)` is its mean, the final +0-20% is
dropped. Python callback effects are 0 as in C++, except a short table of frequent clear ones
(hostile spawns, the Iron Orb's free tech, a seceding city) and the Adaptive trait choice, valued
from the trait's data (`trait_value`: extra yield at the threshold on worked plots, city maintenance,
commerce per city, capped happiness and health, great people rate, wonder production, free
promotions, raid gold at war with a civilization, no anarchy; a held trait without its own effect in
the numbers, a permanent or a card's trait 0). An event that would declare a war we are not in is never chosen.

Measured (6 civs, standard map, 300 turns, seeds 801-944, 144 paired games against the first-option
default; t is the paired t over seeds): at turn 300 legacy score +1.2% (t 1.0), techs +1.4% (t 1.0),
research +2.0% (t 0.8), production +2.5% (t 1.4), research slider +2.9% (t 1.5; +3.8%, t 2.4 at turn
200), culture +8.2% (t 1.8); captures, eliminations and wars unchanged. A small lever (a few real
choices per civ in 300 turns), economy-positive throughout and no regression.

## Spellcasting (`magic.rs`)

**Since 2026-11-09 the temporary summons are battle summons** (docs/ENGAGEMENTS.md, "Summons"):
a caster's summon is called into each of its battles by the rules and is never cast on the map, so
what follows about casting temporary summons and sending them at targets (`casting::summons_attack`,
once switch `SUMMON_SPEND`, the Summon phase before a strike) now applies only to the map's remaining temporary
units (Wonder's creatures, the Black Mirror's and Hall of Mirrors' copies) and to the lasting
summons; the AI's valuation of summoning spheres stands (their summons now fight in every battle).

**Since 2026-12-08 the stack buffs are auras and the charmed buffs are Wonder-only** (docs/PORTING.md,
"Spells without micromanagement"): Haste, Courage, Loyalty, Regeneration, Fair Winds, Shadowwalk,
Flaming Arrows and Poisoned Blade are never cast (a caster gives their promotions to our units on
its plot each turn), and Enchanted Blade, Rust, Dance of Blades, Blur, Stoneskin, Slow, Valor, Charm
Person, Blinding Light and Mutation come only from Wonder (`spell_worth` gives them 0). The AI
followed mechanically: no AI casts them, and Haste on the march and the Summoner's summon factor
went. Where the text below casts or values those spells, it describes the AI before that change.

FfH's own AI casts by fixed priorities: at the end of every turn the best spell by
`CvUnit::chooseSpell`'s weights, then a buff, then a summon when an enemy is in reach
(`casting.rs`, ported term by term), and before every group attack its damage spells, summons and
buffs (`CvSelectionGroup::groupAttack`, which the rules port leaves to the AI). The base AI had only
the first: damage and summons fell only when an enemy happened to be in reach at the end of the
turn, casters spent their turns on Haste and Regeneration, and no AI built a Mage Guild
(docs/AI_LOG.md, "Casters through a Mage Guild"). `magic.rs` values a spell by what it does to the
units it reaches, read from the spell data, and uses that value before attacks, at the end of the
turn, to move casters and to promote them:

- **Effects**, in hit points: damage by the rules' formula (the caster's spell damage bonus, the
  target's resistance -- twice its defense, twice its level, a quarter of its city's defense, its
  resistance to the damage type -- up to the spell's limit, and the resist roll of resistable
  spells); a promotion given or taken as the share of the unit's health its strength change is worth
  (Enchanted Blade's +20% on an attacker, Rust's lost weapons on a defender, a charmed or slowed
  attacker that cannot strike); immobility and dispels; a summon by an expected fight of its type
  against the defender the rules put up, with its collateral damage; Python spells by what their
  Python does (Crush, Pillar of Fire, Destroy Undead, Domination, Heal, Earthquake, Spring, Scorch,
  Vitalize). Our own units hit count double against; hitting a third party rules a spell out (here and
  in the fallback `casting::ffh_value`, which counts no enemy that resists all the damage; spell damage on a neutral's land declares war, C++
  `doDamage`). At the end of the turn no spell is cast that could start a war we have not planned
  (`casting::unplanned_war`, by the rules' `Game::unit_cast_wars`: Wonder, Steal).
- **Before an attack** (`campaign::strike`, `military::assault`): every caster within two plots of
  the target casts, the best cast of all first and every value recomputed after each: what weakens
  the defenders, then summons, which attack the target at once (summon-suicide mode, as FfH's
  end-of-turn casting); the strike then weighs the defenders as they are left, and blessings on the
  units about to attack come only once it goes ahead (Dance of Blades wears off by our next turn).
  A unit casts once a turn, so a caster casts here only what is worth more than its best cast at
  the end of the turn (the Balseraphs' Loki keeps his for the puppet FfH's weight asks for). A
  Mercenary that another unit on its plot can hire does not count, here or in the barrage
  (`magic::without_shared_hire`).
- **At the end of the turn** (`casting::end_turn`): damage, curses and summons on the enemies that
  can reach us (summons attack as FfH's do, `casting::summons_attack`: of the enemies next to the
  plots they reach with moves left this turn, the one where their odds are best, at 5% or better,
  never a stack of temporary summons; a summon is worth the fight it would take, nothing when it
  would take none; one about to expire also takes worse odds, below); lasting blessings on our
  units that lack them; short ones by what
  they add to our defense in the enemies' turn, before they wear off (in full where an enemy we see
  can strike, a quarter elsewhere: Dance of Blades' speed; Haste's move adds nothing);
  healing; terraforming; city spells. World spells, abilities (equipment, crews, cages) and
  Python-only spells keep FfH's terms (and world spells their timing, `world_spells.rs`); the
  civilizations keep their say (`civs::spell_value`). A unit for which nothing is worth casting by
  these values casts what FfH's own AI would (its weights, then a buff, then a summon): a free cast
  (Haste on a quiet turn), and the same game as FfH's where the values see no difference -- a cast
  is never quite a no-op (it rolls for a miscast and ends promotions casting removes), and skipping
  them split games for nothing (docs/AI_LOG.md, "Spellcasting").
- **Items and chests** (`items.rs`): an item on the ground, or one another of our units may give up,
  goes to the best fighter on the plot that can take it (`may_take`), never to a Worker, a Settler, a
  Caravan or a summon that expires or is made to be spent; a scout takes one only where no fighter can
  come. Before our units move, an idle unit within 10 turns by land goes for each item left lying (a
  fighter the rules let take it: no engine) and each Treasure Chest (any but a hero, the cheapest of
  the nearest), and takes or opens it on arrival. A badly hurt unit heals first, one beside a transport
  boards, and none is sent while a unit on the plot can take the item next turn.
- **Corlindale's Peace** (`casting::corlindales_peace`): he gives his life to end all our wars when we
  are losing one to a neighbour by land and want peace in all of them.
- **Movement** (`units::caster`): a caster that knows a spell for a fight marches with the stack of
  our operation nearest its target (in the rally city while the force for a war gathers), so it
  stands next to the city when the strike comes; the others go where their lasting blessings, city
  spells or terraforming are worth most for the turns it takes. A city spell's building goes when no
  unit in the city knows it (`requires_caster`, `Game::unit_keeps_building`): the caster that keeps one
  stays unless twice as much waits elsewhere (without this rule casters recast Inspiration a hundred
  times a game). An aura ends when its caster leaves: the units it alone covers count where it stands. Adepts and better move by their role in the corps (below): the terraformer and
  the city mages to their work, the war wizards as above.
- **The caster school** (2026-10-27): how the rules raise an arcane caster decides how to use it.
  An Adept gains experience by itself, each turn with chance (spellcaster XP - experience)%
  (bFreeXP: 20 with Channeling I, more with Channeling II and III and with Potency), not by casting
  or by where it stands; at level 4 with Sorcery it becomes a Mage (Channeling II: Fireball,
  Maelstrom, the Spectre, Pit Beast and Ice Elemental), at level 6 with Strength of Will an
  Archmage (the elementals). No Channeling I spell summons a fighter or does damage, so an Adept
  adds little at the front, and its worth is its age: lost there (strength 3, two times in three
  alone on the way), it took the 30 to 70 turns it had studied. So: an **apprentice** (an arcane
  caster without Channeling II that can still become a Mage, not a hero -- at any level: an Adept
  of level 4 casts an Adept's spells until the tech and the gold make it a Mage) works at home --
  city spells, blessings and terraforming in our land where no enemy we see can reach -- and
  otherwise waits in the city of ours it stands in, or goes to the nearest quiet one
  (`magic::study_city`; first versions sent it to the least threatened city, and apprentices
  shuttled between two cities as the danger moved and died on the open ground between); **every
  caster** moves toward its target along the way there, only onto plots where it is sheltered (`magic::safe_step`: our
  city, a plot no enemy we see can reach outside an enemy's land, or beside a unit of ours at least
  as strong, not another caster), waiting at the last one when the next step is not, and goes to
  study when it can reach none (the same steps take a caster with nothing to do to the city
  it watches, `casters::watch_city`); a player with an apprentice a level short of its upgrade
  researches the upgrade's tech (+300 for each such apprentice, up to five, and +100 on the techs
  on the way: `magic::school_tech_value`) and pays for the upgrade with a defender's gold reserve
  (`units::upkeep`, `magic::apprentice`).
- **Casters in the stacks** (once switch `CASTER_STACKS`, 2026-10-27): a caster going to an operation
  (`magic::strike_target`) joins a committed stack of it with four fighters or more where it
  stands, before or after its sheltered step, and marches with it from then on
  (`magic::stack_to_join`, `join_stack`): the stack guards it and carries it to the city at the
  stack's pace (on its own it waited at the last sheltered plot while the stack went on). Joining
  any committed group, a third of the joins went to groups of one to three units -- stragglers and
  reinforcements on their way -- and the casters lost rose by a quarter: they shared those groups'
  fate. It joins as a war wizard, the AI type FfH's group attack
  sends below 95% odds only when no other unit can attack (`AI_getBestGroupAttacker`, Sephi's
  block), and it does not fight for the stack: below those odds the strike leaves it out, a stack's
  assault holds rather than send it (`military::precious_holds`), the campaign's force estimates do
  not count it (`campaign::fights`), and a captured city is entered by fighters first. It leaves the
  stack (`magic::leave_stack`) once the stack is out of our operations or fewer than two fighters
  are left in it (a strike takes the attackers out of their stacks, a battle kills them), and takes
  its own orders at once; a group a
  caster heads splits at the start of the turn. Inside a stack it never heads, it gets
  its promotions at the start of the turn (`units::play`). A stack
  moves at its slowest unit's pace: a caster slows a mounted stack.
- **Priests in the stacks** (2026-12-27): a priest that heals the squad it fights in
  (`magic::healer`) marches with the stacks as those casters do, whatever spells it knows, spared as
  they are. A stack takes one a squad, and only in places its squads leave empty
  (`magic::healer_room`): in the battle lab a priest beside four Champions cuts their losses, but a
  sixth unit beside five splits their squad in two and loses more. Of our priests with no operation the
  nearest are called, as many as there is room for (`magic::called`); the others watch the cities.
- **Promotions** (`units::promotion_value`): a sphere is worth the spells it opens, plus half of
  those the next promotion of the sphere opens (a quarter for an adept, which gets Channeling II only
  as a mage): Fire I for Fireball, Enchantment I for Enchanted Blade. Twincast and Summoner are worth 1
  to a unit that knows no summoning spell (the Lich-Prince), and City Assault less than any other
  specialty to a city's defender.
  Since 2026-12-20 a land fighter picks two career promotions, each from the options offered
  (docs/PROMOTIONS.md): a caster's sphere there counts a third of this worth, 50 at most, beside its
  stat growth and what the stack lacks. Since 2026-12-27 an archetype and a specialty are judged by
  what they do (`units::Outlook`): the share of the fighting units we know, of the civilizations we
  are at war with or prepare war against (else of all we have met, else the barbarians), that a bonus
  works against (their city guards, five to a city, only by the share of its blows that fall in
  assaults: none for a defender); the share of the ground (our cities for a city's defender, else our land and those
  enemies') that a terrain bonus works on; and the share of its blows that fall in assaults on
  cities (60% for a siege unit, 35% for another attacker, none for a defender). A specialty scores
  2 points for each percent of damage it adds over all its blows; an archetype twice its growth and
  its battle rule (`Outlook::archetype`: a judgement per rule, set so that the archetypes of a class
  stand about level against anyone, as the battle lab measured them), a Physician's 50. The unit's
  birthmark breaks ties only (a caster's sphere keeps its wider taste). A promotion's battle stat changes (docs/UNIT_STATS.md;
  `units::stat_changes_value`) count as the percentage they make of a usual hit dealt or taken (ATK less DEF), weighted by what the
  unit does with each: attack and defence as before (a defender the defence), magic for a unit
  that fights by it only (`units::fights_by_magic`: a caster whatever its job, a hero with more magic
  than attack; not a priest, whose heals do not use it), magic defence at a quarter (a third on the front line), HP by its percentage, accuracy and
  evasion a point each, crit half that, speed 5 a point. A ship counts only what the naval duel
  reads: the attack percentage, twice (it is strength on both sides), and attack and defence points
  as a percentage of its rating.
- **Battle spells** (2026-11-05): Fire II's Fireball and Air II's Maelstrom are cast only in battle
  (docs/ENGAGEMENTS.md), by their caster's spell actions, so the AI never casts them on the map,
  and neither the strike's softening (`planned_soften`) nor the barrage counts them.
  `spell_worth` values a battle-only spell at `BATTLE_SPELL_WORTH` (80: the old Fireball missile
  without its collateral bonus), so the spheres keep their place (each sphere I's battle spell
  since 2026-11-06, docs/ENGAGEMENTS.md, the same); a caster with any spell in battle
  (`Game::unit_engage_battle_spells`: a damage spell, heal, charm or hex; not the magic bolt) is a
  combat caster, which marches with the army, and one with a damage spell in battle
  (`Game::unit_engage_spell`) a damage caster, which the war gate counts ("War with Mages" below). The Arcane Barge's Fireball (the missile) is
  cast as FfH's AI casts summons.
  Innate spells (2026-12-10; docs/ENGAGEMENTS.md, "Battle spells": a unit of magic 0 that knows a
  battle spell casts one as the battle opens) need no AI decision and reach the AI's attack
  decisions through the rules' forecast; no valuation counts them (a Firebow, a Radiant Guard or a
  Fire II golem is valued as its rows; a unit with an innate spell is not a combat or damage caster,
  `Game::unit_engage_battle_spells` and `unit_engage_spell` being empty without SPELL rows).
- **Summons spent** (`casting::summon_target`, once switch `SUMMON_SPEND`; More Naval AI's
  `AI_summonAttackMove`, which attacks at any odds): a temporary summon that will be gone before it
  could act again (duration 1: every summon on the turn it is cast; an Einherjar or Pit Beast a
  kill kept on its next turn, which then attacks before our other units move; until 2026-11-05 a
  Summoner's summons too, which lasted a turn longer) attacks below 5% odds too, ranked by the hit points the fight takes (5 or more, by
  `magic::summon_fight`), a 5% target still first. Two exceptions an expert sees: it stays when it
  is its stack's cover (an enemy can strike the plot next turn and the lasting units it stands with
  defend worse: the Balseraphs' Loki lost his health to a Spectre his puppet had left him alone
  with, docs/AI_LOG.md, "Spellcasting"), and at the end of our turn it leaves cities alone, whose
  defenders heal before anything of ours could use the damage (a Summoner's summon at the start of
  our turn may weaken a city our stacks then strike). Permanent summons are never spent. The
  end-of-turn value of a summon spell counts the same fights.
- **Govannon** (the Amurites' hero; `casters::govannon`, once switch `TEACH_SPELLS`; More Naval AI's
  `AI_Govannonmove`): Teach Spellcasting gives every unit of ours on his plot (not animals or
  birds) his first-level spheres and Channeling I; its value is the spells those spheres open for
  each unit
  (`magic::teach_value`, `promotion_value`'s scale), so he casts it where he stands when that is
  worth 40, else walks alone to the stack or city of ours worth most for the turns it takes (within
  10, on our land, no enemy in sight there). FfH's own value for the spell is 0 (its effect is all
  Python), and no AI ever cast it.
- **Mana nodes** (`mana.rs`; since 2026-11-29 nothing to build): mana resources have fixed,
  randomly generated spheres, and no unit builds a node (the owner's decision, 2026-11-29). A
  sphere's resource on a plot we own counts for us once our team knows the sphere's technology
  (`BonusInfo::tech_free`: Elementalism, Alteration, Necromancy, Divination, Sorcery; the owner's
  decision), with no route (default), or at once where a node (the Wellspring's) or a unique site
  stands on it (default); a plot with mana takes no other improvement (the owner's decision), so
  workers neither improve nor road it, nor count it as work. A node type is worth
  (`mana::node_value`), on `building_value`'s scale for the whole empire, the bonus's own effects
  in every city, read from the bonus data (Mind +3% research, Law -5% maintenance, Spirit +5% great
  people, Enchantment +1 happiness and Life +1 health -- again for every node,
  `bModifierPerBonus` --, Body healing, Earth discoveries), plus, for the first node of a type,
  three times the spells its sphere opens: half its first promotion's worth to each caster of ours
  that lacks it, in full to one we could train (`magic::sphere_value`), plus the affinities of our
  units. Research values a sphere technology by the deposits it makes count (`mana::tech_value`,
  in `research::builds_value`): the plots of ours, anywhere in our borders, with a resource of its
  spheres whose mana does not count yet (`mana::waiting_deposits`), each sphere's first deposit at
  its node value, further ones as further nodes, half of the sum. Mana the Overcouncil outlaws is worth
  nothing to a full member (`mana::outlawed`), as a node, a deposit, or in a deal. The Wellspring and Agares's Well
  choose the mana of the highest node value (`civs::amurites`, `cards_economy`). Until 2026-11-29 a caster built
  the node worth most in our cities' radius, and production trained one for it; the measurements
  below describe that.
- **The caster corps** (`casters.rs`, round 7a; More Naval AI's adept roles): each caster
  (an adept or better, not a hero: an arcane unit, `mana::is_arcane`, the Adept unit combat but
  the barbarians' own, with a caster's AI type) has a role kept in its unit AI type, so it is saved
  with the unit: the terraformer
  (`UNITAI_TERRAFORMER`, one while a caster knows Spring, Scorch or Vitalize and our worked land
  has plots it would improve), city mages (`UNITAI_MAGE`, one for every four cities, each in a city
  of its own, the most threatened first, then the capital, then the largest, where they keep their
  city spells and bless and defend the garrison at the end of the turn) and war wizards
  (`UNITAI_WARWIZARD`, the rest, with the stacks as above). Production keeps the corps -- the city
  mages, and at war or preparing one a war wizard and one more for every ten attackers, five in
  all at most -- while our mana gives a fresh adept a first-level sphere worth 60 or more
  (`magic::sphere_value`: Enchanted Blade, Rust, Slow, Bless, Raise Skeleton with Spectre, Wall
  of Stone with Stoneskin, Inspiration with Charm), after the workers and before heroes, the army
  and buildings, in a safe city that can afford it; the Mage Guild where no city trains adepts.
  More Naval AI keeps a mage in every city and more; an expert's corps is smaller and pays in the
  economy first. Three earlier attempts at training casters for their fight spells alone lost
  wins (docs/AI_LOG.md, "Spellcasting", "Casters through a Mage Guild").

`FFH_AI_MAGIC_OFF=CIVILIZATION_X,..|X|all` makes those civilizations cast by FfH's terms
(`casting.rs`; their summons attack as everyone's do: the measurement switch; the caster school
and the casters in the stacks come with this AI's spellcasting, their own switches
`CASTER_SCHOOL` and `CASTER_STACKS` removed 2026-11-10);
`FFH_AI_TRACE_CAST=1` prints every AI cast (turn, player, civilization, unit, spell, where,
value), every strike (our arcane casters within two plots of the city, Mages anywhere) and every
caster joining or leaving a stack. Tests:
`crates/ffh-ai/tests/magic.rs` (a mage softens a city before the stack attacks, and a Fire or Air
mage keeps its Fireball or Maelstrom for the battle; a fresh summon attacks only a fight it has a
chance in, unless it is about to expire and covers no one; a Spectre walks two plots to a wounded
Warrior; Donal recruits once in a big city; a sphere's technology is valued by our deposits;
Govannon teaches his spheres; an apprentice stays home, and a Mage steps only beside our units), `magic::tests` (the worth table's order) and
`campaign::tests::a_mage_in_the_stack_does_not_attack` (the strike takes the city without the
Mage in its stack, and a stack whose only unit left to attack is the Mage holds).

Measured: each civilization forced into slot 0, its spellcasting on against the same binary with
`FFH_AI_MAGIC_OFF` for it (every other civilization casting by `magic.rs`), full games (6 civs,
standard map, to a decision or turn 690), 19 civilizations x 20 seeds (the Infernals and the
Mercurians are not forced). Fresh seeds 8201-8220, the kept version: win 17.7% -> 18.5% (11 / 8
seeds won by one side only), share@end +36 (t 1.39), legacy@end +18 (t 0.67), share@300 +0.4; 278
of 379 games are the same game on both sides (a civilization's own spellcasting changes about a
quarter of its games; the 380th, Calabim seed 8210 with their spellcasting off, hit a rules crash
fixed since: docs/PORTING.md, "A unit dies once"). By civilization the end shares run from
Calabim +357 (t 1.04) and Clan of Embers +315 (t 1.48) to Khazad -142 (t -0.96) and Balseraphs -92
(t -1.73); only Sidar's +85 has |t| above 2. Development (seeds 1-20, with the caster production
since removed): share@end +34 (t 1.27), win 19.2% -> 16.8% (9 / 18: victory races between
civilizations of equal share, on seeds that chose the civilizations' own logic in round 5). The variants that failed along the way, and
why, are in docs/AI_LOG.md ("Spellcasting"); fresh sets 8001-8020 and 8101-8120 were spent on
earlier versions.

**Summons and skeletons (2026-10-20).** Two follow-ups from the 53 traced validation games, kept
under the owner's relaxed gate for this work (magic is niche for the AIs: kept for doing what it
should, unless it clearly harms). (1) Summon reach: summons attacked only adjacent plots, so the
Spectres FfH's rule casts for an enemy two plots away never attacked (84 of 84), and the end-of-turn
value counted fights a summon would not take (13 of 15 valued Fireballs never attacked); now a
summon attacks the best target it reaches this turn and is worth only that fight. In 14 traced
games the summons that attacked rose from 10% to 14% (Fire Elementals cast by FfH's rule 19% ->
59%). Measured with the change for the forced civilization only, fresh seeds 8301-8320, the first
8 civilizations (160 pairs, 34 games changed; the run was stopped there): win 18.8% -> 18.8%
(2 / 2), share@end -1 (t -0.03), legacy@300 +9 (t 2.16), legacy@end -15 (t -0.32). The barbarians
keep the adjacent rule: with the reach (barbarians only, 40 paired games, random civilizations)
they took 3.2 -> 3.8 cities a game (t 0.9), the civilizations lost 3.95 -> 4.70 to them (t 1.1)
and their legacy score at turn 400 fell 54 (t -1.7). (2) Skeletons: a strike's units summoned for
good go right after its collateral attackers (the owner's call: siege fodder; `campaign.rs`);
strikes had skeletons ready 35 times in four traced Calabim games and used 10, now 15 and 10
skeleton attacks in two replays where the old order made 1 and 8. Calabim forced, fresh seeds
8501-8520 (7 of 20 games changed): win 10% -> 15% (1 / 0), share@end +22 (t 0.37), legacy@end -2.5
(t -0.02).

### Magic civilizations (2026-10-28)

In 37 games with a magic civilization forced into slot 0 (Amurites, Sheaim, Svartalfar,
Balseraphs; seeds 1-10, full games), the AI had no arcane caster at turn 200 in all but one:
Knowledge of the Ether came as the 11th to 24th tech, at turns 170-250, the Mage Guild 20-50 turns
later, the first Adept at turns 250-350 -- and many of these games are decided by turns 230-500.
Where Wizards existed they spent most turns on Haste (FfH's free cast), fired Fireballs at units
immune to fire, and their damage at the end of the turn came after every attack decision of ours:
in seed 10 the Amurites' Wizards fireballed the stack at a city's gates turn after turn while the
city fell. Seven behaviours, each with a switch (`switches.rs`); the versions that failed and the ideas
that did not hold (spheres chosen by the caster's role, mana bought for its sphere, Mages sent to
threatened cities) are in docs/AI_LOG.md, "Magic civilizations". (Status 2026-12-10: the seven
switches were removed on 2026-11-10 with their behaviours kept, `151be0e8`; Haste on the march was
removed on 2026-12-08.)

- **The arcane path** (`ARCANE_PATH`, `traits::arcane_path` through `ext::arcane_path`, `tech_plan`): an Arcane or Summoner
  leader heads for Sorcery once the economy's tier 2 is in, with Knowledge of the Ether and a
  sphere tech on the way (the one whose nodes our raw mana makes worth most, Necromancy first among
  equals for a Summoner); the Amurites' own plan did so, the other magic leaders reached Sorcery by
  the plain scores. Earlier versions opened the school right after the first essentials and
  Sorcery right after Writing: casters at turn 200 rose from 0.06 to 0.9, but they were Adepts a
  century before their Mages, and the economy fell behind when the games are decided (fresh seeds:
  win 16% -> 9-10%; docs/AI_LOG.md).
- **The barrage** (`BARRAGE`, `casting::barrage`): at the start of our turn, before any unit moves,
  a caster whose best end-of-turn cast is damage or a temporary summon casts it (a cast uses no
  moves). Our units then decide their attacks on enemies already hurt: an expert fireballs the
  stack at his gates, then sorties against the survivors. Casters in a stack of our operations
  keep their cast for the strike, spells with an FfH weight of their own (the Balseraphs' puppets)
  keep their time, and the summons spend themselves on a city only as at the end of the turn. A
  summon's estimated fight counts the defender's resistance to its damage types
  (`magic::summon_fight`): a Fireball is all fire, and was sent at Fire Elementals.
- **Casters in the force** (`CASTER_FORCE`, `magic::planned_soften`, `combat_sim::covers_with`): the
  estimates that decide when an operation's stacks march, step in and strike count the hit points
  the casters marching with them should take from the defenders (each its best damage spell or
  temporary summon still called on the map, each cast on the defenders as the casts before left them; the
  battle spells and the battle summons act in the battle forecast instead). They can make a
  strike decisive, never a marginal one go a turn before the reinforcements: the strike phase they
  alone open is a probe (`Op::probe`) -- the casters cast, and the stacks attack only if the city is
  still covered with a reserve. (Counted in the marginal strike too, they sent a ring into a city
  a turn early, defenders at 84 hit points, and it bounced with five units lost; the probe holds
  that turn and takes the city the next.)
- **A mage army** (`MAGE_ARMY`, `traits::mage_army`): once its Adepts can become Mages (Sorcery),
  a magic leader keeps a caster for every four field units (at least its corps), on top of its
  army, and trains its casters while a raider the garrison holds is in sight (before, any threat
  in sight stopped them).
- **City spells under threat** (`CITY_SPELL_THREAT`, `magic::city_spell_threat`): a city spell's
  building is valued against the enemies in sight of the city, so a Wall of Stone (+25% defense)
  goes up in a besieged city; valued as if the city were quiet, it was worth 3 and never cast. The caster
  that keeps a building stays for what the city would have without it (`magic::upkeep_value`), and two
  casters do not set out for the same one (`View::city_spells`).

- **War with Mages** (`MAGIC_WAR`, `diplomacy::can_take_cities_at`): the war of expansion's test
  that a neighbour's weakest city can be taken counts our casters' damage on its defender: 10% of
  its health for each caster of ours whose spells hurt (a Mage's Fireball, not an Adept's Haste),
  40% at most. Without it a magic civilization judged its targets by its swords alone, and its
  Mages saw few strikes (one of seven strikes in a traced Amurite game with ten Mages had one near).
  Forked at its firings: Amurites seed 10 went to war on a weak neighbour at turn 325 and had 12
  cities to 10 forty turns later; Sheaim seed 6 took a city at turn 262 that the branch without it
  left alone.

- **Haste on the march** (removed 2026-12-08: Haste is an aura, docs/PORTING.md "Spells without micromanagement") (`HASTE_MARCH`, `magic::haste_march`, 2026-10-28): a caster in a stack of
  our operations that has further to go than this turn (to its rally city, the assembly ring or
  the plot next to the city) casts Haste on it before it moves, when every unit with the fewest
  moves left gains a move -- a siege engine, which Haste does not reach, holds the stack back --
  and its best cast at the end of the turn is worth less than 30. Haste was FfH's free cast at the
  end of the turn, after the stack had moved, and worth nothing. Fork (Amurites seed 10, turn
  357): the hasted stack stepped in a turn earlier and took a barbarian city. It fires about 10
  times a game where a Mage with Body marches with a stack without siege engines. Measured on for
  the forced civilization only, the rest of the package on both sides: development seeds
  52001-52040, win 15.6% on both sides (1 / 1), share@end +18 (t 0.91), 144 of 160 games
  unchanged; fresh seeds 55001-55040, win 10.6% -> 11.9% (2 / 0; Amurites 0 -> 2), share@end +57
  (t 2.07), legacy@end +69 (t 2.20), rank -0.1 (t -2.06), 140 of 160 games unchanged.

`FFH_AI_TRACE` shows the casters' count in the force (`casters count on ...`, with the planned
damage) and the probes (`strike on ...: 0 attacks, holds`); `FFH_AI_TRACE_CAST` shows the barrage
(`ctx=barrage`; until 2026-12-08 also the Haste on the march, `ctx=march`), and `magic war: our casters make ... cities takeable` the war gate. Tests: `crates/ffh-ai/tests/magic.rs` (a Fireball does nothing to a Fire
Elemental; the barrage softens the stack at our gates before our units move; the force estimate
counts a Mage's damage spells; a besieged city gets its Wall of Stone; the Haste test went with Haste on the march).

Measured with each of the four civilizations forced into slot 0, full games, the same binary on
both sides, the switches on for the forced civilization only (`FFH_AI_<NAME>_ONLY={civ}`) against
them off; "one side only" counts the seeds won by one side only. Development seeds 1-30 (120
pairs), each switch against the others as they then were:

| switch | win (one side only) | share@300 | share@end | other |
|---|---|---|---|---|
| `BARRAGE` | 12.5% -> 11.7% (0 / 1) | -1 (t -0.68) | -2 (t -0.06) | alive at the end +0.1 (t 2.50); 82 games unchanged |
| `CASTER_FORCE` | 12.5% -> 12.5% (1 / 1) | 0 | -21 (t -1.37) | 96 games unchanged; in the others more cities taken, and some more lost |
| `MAGE_ARMY` (before the Sorcery timing) | 12.5% -> 10.8% (4 / 6) | +27 (t 0.75) | +20 (t 0.27) | legacy@end +137 (t 1.74), alive +0.1 (t 2.03); arcane casters made 5.0 -> 9.0 a game; spell damage 108 -> 227 a game |

Seeds 52001-52040 (160 pairs; a first validation that the first package failed, development since):

| side | win (one side only) | share@200 | share@400 | share@end | magic |
|---|---|---|---|---|---|
| package without `MAGIC_WAR` against all off | 16.2% -> 13.8% (6 / 10) | +5 (t 0.92) | +41 (t 0.85) | -10 (t -0.14) | Mages at turn 400 2.6 -> 3.7, spell damage 72 -> 136 a game, summon kills 9.5 -> 12.9 |
| `MAGIC_WAR` on top of it | 13.8% -> 15.0% (8 / 6) | 0 | +20 (t 0.90) | +96 (t 1.70) | legacy@end +72 (t 1.42); Amurites 2 -> 5 wins, Sheaim 3 -> 5 |

Validation, fresh seeds 54001-54040 (160 pairs), all six switches on for the forced civilization
against all off: win 13.1% -> 12.5% (8 / 9 seeds won by one side only), share@400 +44 (t 1.61),
share@end +30 (t 0.49), legacy@end +59 (t 0.87); Amurites 3 -> 4 wins, Sheaim 3 -> 2, Svartalfar
5 -> 3, Balseraphs 10 -> 11. What the casters did, a game: Mages at turn 300 0.45 -> 0.79 and at
turn 400 2.3 -> 3.8, the first Mage (median) at turn 450 -> 400, arcane casters made 5.6 -> 8.6
and lost 1.6 -> 1.9, spell damage 53 -> 94, summons' kills 9.3 -> 12.8, casts before strikes 4.5
-> 5.9, barrage casts 8; cities taken 3.09 -> 3.30, lost 2.99 -> 2.76. (Seeds 52001-52040 and
53001-53040 were spent on the versions that failed: docs/AI_LOG.md.)

Forks at their firings (`tools/ai-branch.sh`): the barrage (seed 10, Amurites, turn 421) let a
stack of 8 attack five barbarian Disciples of Acheron the Fireballs had hurt -- four killed for a
Horse Archer -- where without it the simulation said no; at seed 7 turn 332 the branch with it had
14 cities to 13 and 45 more power ten turns later. The probe (seed 7, turn 329) held the strike the
casters alone opened, cast, and took Elohim's city the next turn, a turn before the branch without
it.

## Civilization-specific (`civs/`)

Each civilization has a module in `crates/ffh-ai/src/civs/` implementing `CivPlay`, whose
methods default to "nothing special"; a civilization without logic of its own is a documented
stub naming what was tried. The hooks are registered in `ext.rs` ("Where content and probes
enter"; marked `// civ-mechanics` there), and the generic AI reads them at fixed points:
`production` (after the settler step), `turn` (once per turn before units move), `unit` (a
group's orders before its role logic), `sea_worker`, `spell_value` (the
end-of-turn spell choice; 0 = not cast there), `building_value`, `tech_value`, `promotion_value`,
`civic_value`, `site_value`, `gold_target` and `gold_floor` (the treasury kept: the Khazad's
vaults), and `tech_goals` (the research plan's civilization part: `tech_plan.rs`). Every hook dispatches on `civs::civ`, so a game without a
civilization that has logic plays exactly as before (same checksum), and
`FFH_AI_CIV_OFF=CIVILIZATION_X` (comma-separated, `X` alone, or `all`) makes a civilization play
as a generic one: the measurement switch. `civs/world_spell.rs` holds the civilizations'
world-spell helpers (which spell, war or its preparation, a targeted cast through one of our
units); since 2026-11-12 no world spell is held for a moment: an untargeted one takes effect when
its ritual completes, whose start `world_spells::ready_for_ritual` times ("World spells: AI timing"). The research flavours of `tech_plan.rs` (FfH's per-civilization
beelines) are hooks too (`tech_goals`), under the switch since 2026-10-28; what remains outside
`civs/` mirrors the rules (the Doviello's and Illians' snow kept from Scorch, the rules' own
AI-only `reqScorch`) or is a flavor drive (`campaign::conqueror`).

**Unique mechanics are used** (the owner's decision, 2026-10-20): a civilization's own units,
spells and abilities are part of how it plays, so its AI uses them whether or not the games show a
direct benefit; the win-rate gate below decides how they are used, not whether.

**Own content** (`civs/own.rs`, 2026-12-22): what the data gives one civilization alone, used
without a line of code per item. Research heads for the nearest of its own units, buildings and
rituals, one at a time, when it is within 40 turns at its rate (`own_tech`; religious units under
their religion only, upgrades only with a veteran to upgrade, attackers only if they hit harder than
what its cities can train, by a third if they need a building it has not; never the Kuriotates'
Airship, which no AI code uses, `civs::unused_carrier`). A shared unit that casts
one of its own spells counts too, with the techs of its building and the spell (the Illians' Assassin: Whiteout), and one such unit is kept: a safe city that can train it within 20 turns does
when there is none (`own_caster`; not for a spell that converts its caster, as the Doviello's do). The plan counts two
goals, so while a hand-written beeline is open the economy's techs come before it. An own building is
worth at least its cost back in 30 turns in a city that builds it within 20, or 40 for the empire's
first of a kind (`building_floor`), unless the estimate finds it harmful (a loss of more than a
hammer a turn) or the player is human. Beside it, the content that needs an order of its own: the Illians' ritual chain in their two best cities (`civs/illians.rs`), the Balseraphs' Freak
Shows (`civs/balseraphs.rs`), and the Sheaim's Elegy and the Elohim's Hallowing, once a game
(`own::first_ritual`). A test keeps every own unit, building and ritual off the techs few games
reach (`own_content_needs_no_late_tech`). What the games showed, on the 47 seeds of
the audit that asked for this (six civilizations, to a decision, ending around turn 219): the mean
share of a civilization's games in which one of its own units, buildings, or rituals appears rose
35% -> 46%, at no cost in research, cities, or survival (docs/AI_LOG.md, 2026-12-22, with what is
still not used and why). Per civilization, before and after (the Planar Gate since, with the first
allowed 40 turns: 4 -> 8 of 12 games on fresh seeds):

| civ | games | own content, % of games before → after | never |
|---|---|---|---|
| Amurites | 16 | Wizard 81→62, Firebow 12→6, Chanter 25→12, Govannon 25→50, Cave of Ancestors 0→25, Wellspring 88→94 | – |
| Balseraphs | 12 | Mimic 92→75, Harlequin 0→8, Taskmaster 8→8, Courtesan 0→8, Loki 100→100, Freak 100→100, Arena 92→83, Freak Show 0→100, Hall of Mirrors 25→25, Revelry 92→83 | – |
| Bannor | 14 | Donal Lugh 71→71, Demagog 50→50, Flagbearer 50→43, Rally 57→64 | – |
| Calabim | 14 | Bloodpet 100→100, Moroi 79→93, Vampire 79→86, Brujah 0→50, Vampire Lord 0→36, Losha Valas 14→64, Governor's Manor 86→86, Breeding Pit 71→100, The Tithe 71→86 | – |
| Clan of Embers | 13 | Goblin 85→85, Shaman 100→92, Wolf Rider 23→46, Lizardman 15→0, Ogre 23→31, Lizardman Ranger 0→8, Rantine 92→92, Goblin Scorpion Clan 8→8, Warrens 54→38, For the Horde 100→100 | Lizardman Assassin, Lizardman Beastmaster, Lizardman Druid, Ogre Warchief, Stoneskin Ogre |
| Doviello | 16 | Beastman 100→100, Shaman 88→75, Sons of Asena 100→100, Javelin Thrower 50→50, Battlemaster 50→38, Circle of Urd 0→25, Verdandi 0→12, The War Machine 0→12, The Cull 100→100 | Skuld, Bison Rider |
| Elohim | 14 | Monk 79→86, Corlindale 14→79, Chancel of Guardians 0→50, Reliquary 7→36, Hallowing of the Elohim 0→36, Sanctuary 14→57 | Devout |
| Grigori | 12 | Dragon Slayer 58→75, Adventurer 0→8, Adventurers' Guild 17→50, Ardor 67→75 | Luonnotar, Grigori Medic, Grigori Tavern |
| Hippus | 21 | Magnadine 10→62, Warcry 57→67 | Mounted Mercenary |
| Illians | 12 | Javelin Thrower 100→100, Wilboman 42→42, High Priest of Winter 0→25, Priest of Winter 25→67, Temple of the Hand 92→100, Samhain 0→92, The White Hand 50→100, The Deepening 8→42, Stir from Slumber 0→50, Frozen Passage 50→33 | The Draw, Ascension |
| Infernal | 47, 58 | Imp 100→98, Hellhound 4→3, Balor 0→5, Death Knight 0→3, Hyborem 100→90, Hyborem's Whisper 0→43 | – |
| Khazad | 16 | Dwarven Slinger 38→25, Boar Rider 19→12, Trebuchet 38→25, Hornguard 12→38, Dwarven Cannon 0→19, Maros 75→62, Dwarven Smithy 0→25, The Delve 88→94 | Myconid, Dwarven Druid, Dwarven Shadow |
| Kuriotates | 15 | Centaur 80→87, Centaur Archer 100→100, Centaur Charger 100→100, Centaur Lancer 53→93, Airship 7→20, Eurabatres the Gold Dragon 0→47, Tailor 0→93, Jeweler 0→13, Legends 53→67 | Airship (since 2026-12-23: a Frigate no longer upgrades to it, and no AI code loads or flies it) |
| Lanun | 18 | Boarding Party 33→56, War Tortoise 39→67, Pirate 39→56, Guybrush Threepwood 89→67, Sea Haven 56→89, Raging Seas 61→50 | – |
| Ljosalfar | 17 | Flurry 6→71, Fyrdwell 6→12, Gilden Silveric 100→100, March of the Trees 12→47 | – |
| Luchuirp | 13 | Mud Golem 0→100, Wood Golem 62→85, Dwarven Slinger 15→8, Boar Rider 0→8, Gargoyle 0→15, Clockwork Golem 0→38, Hornguard 0→8, Nullstone Golem 0→8, Barnaxus 92→100, Sculptor's Studio 69→100, Blasting Workshop 0→15, Pallens Engine 0→8, Adularia Chamber 0→8, Upgrade 31→85 | Iron Golem, Dwarven Druid, Bone Golem, Dwarven Shadow |
| Malakim | 19 | Camel Archer 21→26, Lightbringer 11→21, Teutorix 0→37, Desert Shrine 74→89, Citadel of Light 0→11, Religious Fervor 58→42 | – |
| Mercurians | 8, 14 | Basium 88→100, Angel 100→100, Repentant Angel 0→21, Seraph 12→21 | Angel of Death, Herald, Ophanim, Valkyrie, Divine Retribution |
| Sheaim | 15 | Pyre Zombie 93→93, Eater of Dreams 13→13, Abashi the Black Dragon 0→33, Planar Gate 47→40, Elegy of the Sheaim 0→53, Worldbreak 53→73 | – |
| Sidar | 12 | Divided Soul 58→67, Ghost 50→42, Rathus Denmora 75→75, Into the Mist 50→67 | – |
| Svartalfar | 13 | Illusionist 85→77, Nyxkin 15→0, Alazkan the Assassin 69→69, Veil of Night 85→85 | – |

**How it was measured.** `ffh stats --civ CIVILIZATION_X` forces a civilization into slot 0 (the
leader picked by the seed; the other slots stay random and avoid it), and
`crates/ffh-cli/scripts/civ_ab.py` plays the same seeds twice and follows that civilization only:
win rate (it decided the game -- victory, last standing or `--until-supremacy`'s clear supremacy
-- or held the largest share at the turn cap), with the seeds won by one side only and an exact
sign test; world share (score v2, basis points, 10000 = the world, fair share 1667 with six civs;
dead = 0) and legacy score at checkpoints, a finished game's last value carried forward, with the
paired t; survival, rank, world-spell use, and the unit, building and project counts that differ
(`ffh stats --detail`). All games are full games (6 civs, standard map, to a decision or turn 690,
`--until-supremacy`). Development (round 5, one implementer per group of five civilizations, in
parallel) used seeds 1-40 against the base `2d95e9c`, with the group's other civilizations
switched off so each number is that civilization's own. Seeds 1-40 chose among variants, so they
flatter what was kept; every civilization was then re-measured on fresh seeds 5001-5064, the
integrated tip (`d4ff7e3`) with its logic on against the same binary with it off
(`civ_ab.py --off-base`, identical opponents), and a civilization's logic was kept only if
neither its fresh win rate nor its fresh share at the end fell. What failed, and why in the
games, is in docs/AI_LOG.md.

**Result on fresh seeds** (64 games each; "won by one side only" = seeds the civilization won
with its logic and not without / without and not with; share diff with the paired t):

| civ | logic | win, off -> on | won by one side only (p) | share@300 | share@end |
|---|---|---|---|---|---|
| Lanun | coves (round 3, unchanged) | 6.2% -> 25.0% | 14 / 2 (0.004) | +229 (t 3.71) | +404 (t 2.26) |
| Balseraphs | Loki's Disrupt (new) | 9.4% -> 23.4% | 9 / 0 (0.004) | +228 (t 2.70) | +530 (t 3.18) |
| Clan of Embers | Warrens, Rantine, For the Horde (new) | 34.4% -> 40.6% | 7 / 3 (0.34) | +172 (t 2.43) | +147 (t 0.77) |
| Kuriotates | settlements (round 3) + placement, garrisons, rebuild (new) | 4.7% -> 9.4% | 5 / 2 (0.45) | +159 (t 3.42) | +215 (t 1.58) |
| Luchuirp | Golden Hammers (round 4, unchanged) | 3.1% -> 7.8% | 4 / 1 (0.38) | +42 (t 1.04) | +79 (t 0.55) |
| Sidar | Into the Mist held for a war (new) | 9.4% -> 9.4% | 0 / 0 | -3 (t -1.34) | +126 (t 1.81) |
| *reverted:* Amurites | Mage Guild and casters | 4.7% -> 1.6% | 0 / 2 | -13 (t -0.47) | -25 (t -0.31) |
| Calabim | vampires, Feast, River of Blood held | 10.9% -> 4.7% | 2 / 6 | +21 (t 0.83) | -77 (t -0.61) |
| Hippus | Warcry held for the strike | 14.1% -> 10.9% | 1 / 3 | -1 (t -0.06) | -6 (t -0.07) |
| Illians | ritual projects | 15.6% -> 14.1% | 2 / 3 | -9 (t -1.61) | -40 (t -0.56) |
| Sheaim | Mage Guild and adepts at war | 0.0% -> 1.6% | 1 / 0 | -22 (t -0.87) | -88 (t -0.97; @400 -144, t -2.17) |

Measured separately and held for a balance decision: the Illians' Stasis cast on their first
turns ("World spells: AI timing" below; fresh seeds 6001-6064 against FfH's condition, win 4.7% ->
23.4%, 13 / 1).
Over the six kept civilizations (384 games): win rate 11.2% -> 19.3%, seeds won by one side only
39 / 8 (sign test p 0.000006); this round's new logic alone (Balseraphs, Clan of Embers, Sidar):
17.7% -> 24.5%, 16 / 3 (p 0.004). The Kuriotates' new part alone (round 3's logic against this
round's, same seeds and opponents): win 4.7% -> 9.4% (5 / 2), share@300 +40 (t 0.83),
share@end +171 (t 1.34). The eight civilizations with nothing kept (Bannor, Doviello, Elohim,
Grigori, Khazad, Ljosalfar, Malakim, Svartalfar) play the same game with the switch on or off in
64 of 64 seeds. The Infernals and the Mercurians join mid-game and cannot be forced into a slot;
they were measured over the fresh games they appear in, replayed with their logic off (below).
In ordinary games (random civilizations, every AI the same code, seeds 5001-5048), the integrated
tip before the reverts against the base: development per civ unchanged (legacy score at turn 300
-0.4%, t -0.3; full games at turn 500 -1.6%, t -0.7), victories 25 -> 27 of 48, cities taken from
the barbarians +17% (t 2.0: Rantine). The civilization logic changes who wins, not how far the
world develops.

**The base AI per civilization** (census: 40 full games each, seeds 1-40, base `2d95e9c`):

A newer census, on The Marches (2026-12-27, 240 games): docs/AI_LOG.md, "Every civilization on The
Marches"; by leader (504 games): "Every leader on The Marches"; by leader with the kind
of victory and the lifeboat held (504 games): "Every leader played to a real victory".

| civ | win rate | alive at end | share@300 | share@end | world spell cast |
|---|---|---|---|---|---|
| Amurites | 5% | 50% | 1281 | 884 | 0/40 |
| Balseraphs | 22% | 65% | 1785 | 1640 | 32/40 |
| Bannor | 15% | 62% | 1379 | 1323 | 18/40 |
| Calabim | 10% | 62% | 1364 | 1001 | 32/40 |
| Clan of Embers | 35% | 88% | 2094 | 2394 | 34/40 |
| Doviello | 22% | 65% | 1575 | 1424 | 30/40 |
| Elohim | 15% | 60% | 1526 | 1240 | 15/40 |
| Grigori | 15% | 75% | 1707 | 1609 | 31/40 |
| Hippus | 15% | 65% | 1578 | 1497 | 30/40 |
| Illians | 12% | 75% | 1626 | 1460 | 35/40 |
| Khazad | 28% | 74% | 1758 | 1837 | 28/39 |
| Kuriotates | 5% | 60% | 1777 | 1112 | 36/40 |
| Lanun | 40% | 70% | 1788 | 1930 | 5/40 |
| Ljosalfar | 28% | 72% | 1642 | 1707 | 16/40 |
| Luchuirp | 25% | 80% | 1833 | 2049 | 35/40 |
| Malakim | 30% | 72% | 1619 | 1642 | 22/40 |
| Sheaim | 2% | 52% | 1310 | 912 | 0/40 |
| Sidar | 5% | 70% | 1531 | 1333 | 22/40 |
| Svartalfar | 20% | 78% | 1512 | 1513 | 32/40 |

Unique content the base AI never used in those games (October 2026; the use now is in the table
under "Own content" above): the Amurites' Arcane Lacuna and Cave of
Ancestors, the Clan's Warrens, the Sheaim's Worldbreak (Planar Gate 1/40), the Luchuirp's
Blasting Workshop, Pallens Engine and Adularia Chamber, the heroes Corlindale (Elohim), Wilboman
(Illians), War Machine (Doviello) and Eurabatres (Kuriotates), and every civ's adepts (no AI
built a Mage Guild: 29 adepts in 3408 civ positions at turn 300). Since 2026-10-27 the
buildings among them whose effects are in the rules' code are valued (`code_effects.rs`, "Cities").

### Kept

- **Lanun** (round 3, unchanged): a work boat can turn an empty coast plot of theirs into a
  Pirate Cove (`SPELL_PIRATE_COVE`: +2 commerce; it grows into a Pirate Harbor and a Pirate Port,
  3/2/6 on coast; no other cove within 2 plots). As in C++ `AI_neededSeaWorkers` /
  `AI_buildPirateCove`, a city that works a plot where one can go trains a work boat (one at a
  time), and a Lanun work boat with no sea resource to improve in reach sails to the best site
  (worked plots of big cities first) and casts there. Round 3 measured it at 300 turns (score
  +23% in 23 games); the fresh full games above are its first measurement as a civilization's win
  rate, and it is the largest lever of the set. Fishing already comes at turns 30-65. Raging Seas
  was rare under FfH's condition (5 of 40 games, around turn 590); since 2026-11-11 it is a storm
  the Lanun aim and steer, cast at war with a civilization (see "World spells" below).
- **Balseraphs**: Loki (`bRivalTerritory`) casts Disrupt in another team's city: 0-2 of the
  owner's culture there is lost (`spellDisrupt`), and a city left with none becomes the
  Balseraphs' without war (its owner's attitude -4). The generic AI used him as a 2-strength
  fighter. At peace he goes to the nearest reachable (12 turns) revealed city of a civ we are not
  at war with whose owner culture is below 20 and whose culture rate is 0 (none under No City
  Flipping From Culture, where the city never changes hands; one Disrupt a turn
  drains one point on average, so a city producing culture never falls) and casts every turn
  (with no such city and no war prepared he goes on tour since 2026-12-27: Entertain in the rival city
  that pays most over 30 turns, by sheltered steps, `balseraphs::entertain`):
  1-10 cities a game in traced games (about 3). Development: win 17.5% -> 20.0% (5 / 4),
  share@300 +168 (t 2.16), share@end +267 (t 1.52), cities +1.1 at turn 300 (t 2.4). Revelry (a
  golden age at 25 population) stays with the default timing. Risk: each flip costs -4 attitude
  with a civ at peace with us.
- **Clan of Embers** (since 2026-12-27 the Warrens copy goblins only and For the Horde calls out squads
  of its own, AI_LOG.md, "The Clan's goblins"; what follows is from before): Warrens (Masonry, 180 hammers: every unit finished in the city that is not
  a world, national, siege or naval unit gets a free copy; Python only, so valued 0 and never
  built) are valued as the hammers the copies add (half the city's production; since 2026-10-27
  in `code_effects.rs` with the other buildings whose effects are in code, "Cities"): 3.4 a game by
  turn 300, 7.6 by the end. Rantine casts Convert City in a barbarian city whose units are no
  stronger than him -- the Clan is at peace with the barbarians (`TRAIT_BARBARIAN`), so no army
  ever went there -- walking to the nearest such city within 15 turns while no civ war is on:
  +1.2 cities at turn 300 (t 3.2). Converting a True Wonder stronghold consumes him, so since
  2026-12-19 he takes one only when no plain barbarian city is in reach (`rantine_target`; a
  default, not measured), and the generic casting never spends him on one. For the Horde (half the
  barbarian orcs become the Clan's) was held for a civ war or its preparation (first seen around turn
  320 instead of 218), so the converts arrived with a war to fight and the barbarians kept harassing
  the Clan's rivals meanwhile. That hold no longer acts: since world spells became rituals an
  untargeted one takes effect as its ritual completes, and the start reads only FfH's 60 barbarian
  units (`world_rituals::turn`, `world_spells::ready_for_ritual`), not the Clan's gate, which is
  still in `civs/clan_of_embers.rs::spell_value`. Development: win 33.3% -> 43.6% (6 / 2), share@300 +147 (t 1.95),
  share@end +588 (t 2.94); leave-one-out at 300 turns: Rantine +93 (t 2.0), For the Horde +141 (t
  2.4), Warrens -40 (t -1.8), but share@end +588 with the Warrens against +362 without, so they pay
  late.
- **Kuriotates** (round 3's settlements, with this round's placement, garrisons and rebuild):
  past their limit of full cities (3 on a standard map) a new city is a settlement
  (`CvCity::init`: radius 2, -75% yields, nothing to build, no maintenance or civic upkeep; it
  claims land and resources). Round 3 builds one settler at a time for a settlement site on the
  city's landmass, from a full city of size 5+ (or at its happy cap) at peace; the ported
  `AI_foundValue` already scores settlement-sized sites for a sprawling player at its limit. In
  full games that alone hurt late: a plot is worked by the city nearest to it
  (`CvPlot::updateWorkingCity`), so a settlement 4-5 plots from a full city takes the full city's
  third-ring plots and works one of them at a quarter of its yield (development, the base with
  and without settlements: population at turn 300 37 against 41, commerce 117 against 159, share
  at the end 1095 against 1385, t -1.8; but share@200 +202, t 4.9: the land). Now: no settlement
  site within 5 plots of a full city (`site_value`, in `sites::compute`); the nearest full city
  trains a defender for a settlement that has none (settlements cannot train units); and after
  losing a full city a settler re-founds one (the generic settler step counts settlements towards
  the limit and never built another: seed 6 of the base sat with one full city and eight
  settlements from turn 233). Development (this round's part alone): seeds 1-40 win 5.1% ->
  5.1%, share@300 +69 (t 1.07); seeds 41-80 win 2.5% -> 12.5% (4 / 0). Their late decline is not
  fixed (5-7 cities lost by turn 450-500 with or without it). Legends keeps the default timing
  (5 cities, settlements counted; about turn 200).
  **Since 2026-11-20** (a rules change: docs/PORTING.md, "Kuriotates settlements are cities of
  radius 1"; not measured) a settlement is a city of radius 1 that builds and pays like any. The
  defender step went (a settlement trains its own); the spacing is 4 plots (a radius-1
  settlement 5 plots out shares no plot with a full city).
- **Luchuirp** (round 4; history since 2026-11-11, when Upgrade replaced Gifts of Nantosuelta: no
  rule makes a Golden Hammer now, and the valuation stays for one that exists): Gifts left a Golden
  Hammer in each city, which can become a free Engineer there (`SPELL_GIVE_HAMMER_TO_CRAFTSMAN`) or
  +1 strength on a unit that takes it (`SPELL_TAKE_GOLDEN_HAMMER_UNIT`). FfH's end-of-turn spell
  choice valued the take higher, so the garrison warriors took nearly every hammer (seeds 1-16: 59
  takes, 13 gives); units in our own cities now leave it, and the hammer gives itself (round 4, the
  47 games where Luchuirp cast Gifts: production +11.8% at turn 300, t 2.5, great people +47%).
- **Calabim** (the owner's rule, "Unique units" below; the route to Vampires since 2026-12-20, when
  Feudalism was retired and the Governor's Manor came with Code of Laws): their research heads for
  Bronze Working (the Moroi) and then Code of Laws. With no Vampire and no Manor owned or under way,
  one city builds the first Governor's Manor: the one of size 2 or more that finishes it soonest,
  within 50 turns (`calabim::first_manor`, read by hand-run and governed cities alike through
  `civs::unit_facility`). A city with a Manor and no threat in sight then trains the first Vampire
  when the empire can afford it (`Calabim::production`); a Moroi upgraded to one meets the need.
- **Khazad** (2026-10-27): the Dwarven Vaults. The rules set every Khazad city's vault by the
  treasury's gold per city: -2 happiness under 50, -1 under 100, +1 from 150, +2 and +10%
  production from 200, +2 and +25% from 300, +3 and +40% from 500. The generic AI spent its
  treasury down, so the cities sat in the Empty vault (8.3 a game). Now the treasury saves toward
  the highest level whose happiness (where cities are near their cap) and production repay the
  missing gold within 30 turns (15 at war), the slider keeping a gold rate that reaches it in about
  20 turns (never below 30% research for it); the current level is a floor that hurrying,
  upgrades, gold in deals, council costs and deficits leave (`civs/khazad.rs`, `civs::gold_target`
  / `gold_floor`). Vaults at the end: Empty 8.3 -> 0, Full 4.2, Overflowing 2.0 a game. Forks from
  turn 80: power at turn 229 +11-24%, research equal or better after an early dip. Fresh seeds
  43001-43048 against its logic off: win 27.1% -> 31.2% (7 / 5), share@end +244 (t 1.19),
  legacy@end +418 (t 1.75); its neighbours pay for it (see "Spells FfH kept from its AI").
- **Sidar**: Into the Mist (every unit gets `PROMOTION_HIDDEN`: invisible to other teams outside
  our cities and +2 speed, until it fights or casts; units trained later do not get it)
  was cast the first turn the default timing (40 units) allowed, usually at peace, and the army
  lost it against barbarians before any war. It is held for a war: cast when at war with a
  civilization or preparing one, so the army marches unseen and acts sooner;
  with no war, once it has 60 units. Development: win 5.0% -> 7.5% (1 / 0), share@end +74
  (t 0.94); fresh: the hold changes the cast in 15 of 64 games, share@end +126 (t 1.81).

- **Unique units** (2026-10-20, the owner's rule: civilizations use their unique units). Over
  380 forced games (seeds 8201-8220) many unique units never appeared. Most need a building by
  `PrereqBuilding` (a building type, not a class), which production and research ignored: no
  Siege Workshop or Grove was built in any of those games, so no civilization ever had a
  catapult, trebuchet or cannon either. Now `production::unit_building` gives production
  (`enabler_building`, the siege step of `campaign::army_choice`) and research (`unit_available`)
  either kind of building; siege engines are trained for the siege role only
  (`production::siege_engine`), not as the army's attackers (the Khazad fielded about 30 Dwarven
  Cannons a game otherwise). On seeds 8201-8203 the Khazad went from 0 to 34 Trebuchets and 92
  Dwarven Cannons (before that rule), the Luchuirp from 14 to 34 Wood Golems, the Calabim from 0
  to 4 Vampires, and every civilization fielded catapults. Research values a tech that completes
  the techs of one of our unique units (its building's included) at 1500 and one of those
  techs at 500 (`civs::unique_units`, under `FFH_AI_CIV_OFF`; the Airship at nothing since
  2026-12-23). Back from the round-5 reverts
  under the same rule: the Calabim vampires in the army with Feast and Gift Vampirism, the
  Illians' ritual projects, the Grigori Medics at war, and the Infernal Manes added to cities
  beyond the garrison quota (round 5 kept one defender and lost the army). Civilizations whose
  casters are their own keep casters (`civs::unique_casters`, the Amurites' round-5 rule made
  common): the best city trains up to (cities + 2) / 2, with a Mage Guild where the Adepts need
  one -- the Amurites' Wizards and the Svartalfar's Illusionists come by upgrade at level 4, the
  Doviello's and the Clan's Shamans are their Adepts. A city builds the enabling building
  (`enabler_building`) when it opens a unit a third stronger than its best, or a third stronger
  per hammer: by strength alone the Luchuirp built Studios and never the Archery Range their
  Dwarven Slingers need, so 90-hammer Wood Golems held their cities; by strength squared per
  hammer nobody built a Training Yard (docs/AI_LOG.md, "Unique units").
  Measured with every civilization forced into slot 0, seeds 8701-8720 (380 pairs), against the
  AI before this work. Of the 101 unique units, counted per civilization (units at most two
  playable civilizations train), 27 -> 18 never appeared in a snapshot (every 50 turns), and the
  mean share of games in which one appears rose 37% -> 44%:
  Khazad Trebuchets 0 -> 80% of games, Svartalfar Illusionists 0 -> 60%, Doviello Shamans
  20 -> 80%, Clan Shamans 10 -> 70%, Wood Golems 45 -> 95%, Amurite Wizards 0 -> 50%, Calabim
  Vampires 15 -> 60%, Dwarven Cannons 0 -> 35%, Grigori Medics 0 -> 30%, War Tortoises 0 -> 25%;
  fewer Boar Riders (Luchuirp 40 -> 10%), Harlequins (20 -> 5%) and Dwarven Shadows (20 -> 0%,
  both dwarven civilizations). The 18 left are tier-4 units and heroes the games end before
  (Divine Essence, Strength of Will, Theology, Fanaticism, Optics...), units reached only by an
  upgrade at level 6 or more, and the Dwarven Shadow (Council of Esus as state religion). Win
  12.1% -> 13.9% (29 / 22, p 0.40), share@200 +57 (t 1.82), share@end +20 (t 0.28), legacy@end
  -67 (t -0.86); no civilization significantly worse in wins or share at the end, the Malakim
  better (wins 1 -> 7, share@end +833, t 2.20). Two costs. The Luchuirp economy (turn 300:
  economy buildings 23.7 -> 9.8, t -3.9; research 211 -> 150, t -2.0; wins 3 -> 3, share@end
  -23): with the Wood Golem (their Axeman) out of reach, their army was Warriors at 25 hammers and
  their research the highest at turn 300 (with the Lanun's); the army target counts units
  (production step 8), so their golems
  at 90 hammers cost what the others' Axemen do, and they went to war more often (0.3 -> 0.7 wars
  at turn 300, cities taken 0.6 -> 1.2). And the Amurites were eliminated in 10 games instead of
  5 (alive t -2.03; share@end +40, the survivors larger): lost wars in the games read, one at
  turn 163 before any caster, so not traced to the casters.
- **Unique units in play** (2026-10-20). A census of 190 games (seeds 9101-9110, each
  civilization forced into slot 0, all six players counted), by a throwaway build that printed
  each unique unit's creation, its role and place every turn, its fights with their odds, its
  casts and its death (the same games, to the checksum): the civilizations' own versions of the
  common units are used as much as the units they replace, or more (Wood Golems attack twice as
  often as Axemen, Trebuchets bombard, Myconids cast Spores 16 times each, Loki makes a puppet
  every turn), and most of the units never seen are late (Divine Essence, Strength of Will,
  Warhorses) or come by an upgrade at level 6 or more, in games that end near turn 520. Four
  cheap faults, fixed:
  - Workers cast into Beastmen fight (`units::fighters_off_worker_ai`), and only workers our
    land does not need are cast (`civs::doviello`). The rules cast the Doviello's Worker ->
    Beastman at war while they have as many workers as cities, and the Beastman keeps the
    worker's AI (`CvUnit::convert`): 558 of their Beastmen came from workers, built nothing, and
    were counted as workers, so production trained none (Battlemasters spent 28% of their turns
    on the worker AI, and some Doviello played 200 turns with almost no workers). Fighting
    without the gate, the cast took the workers production then trained at war, and the Doviello
    survived less often (docs/AI_LOG.md, "Unique units"). With it, against the same build without
    either (seeds 9201-9240): share at the end -17 (t -0.20), alive flat; from turn 300, 1.3 more
    workers (t 2.9), improvements +4-10%, research +8-13%.
  - Heroes production never chose (`production::role_ok`): the Hero promotion makes a hero
    (Wilboman and the War Machine keep an attacker's default AI and, as attackers, never won on
    cost: one Wilboman in 47 Illian games), so does Channeling I at strength 0 (Corlindale: none
    in 37 Elohim games), and a coastal city trains a hero ship (`Role::SeaHero`: Black Wind, none
    in 66 Lanun games; it serves as a transport).
  - Heroes that cannot attack move as casters (`units::role_of`): Loki walked alone as an army
    unit, and 30 of 42 Lokis were killed, 89% of the attacks finding him alone.
  - Donal's Recruit (once: population / 3 + 1 units in his city, twice with a Temple of the
    Order) is valued (`magic::recruit_value`): FfH's terms gave it nothing, and none of 20
    Donals recruited. Asking for a city half as good as our best, 5 of 9 Donals left their city
    with the army and never recruited; he now recruits in the first city that gives two, at the
    start of our turn (`civs::bannor`): a unit trained at the end of a turn first moves on the
    next, and the army took 3 of 9 Donals out of their city before the end-of-turn cast.
  On the census seeds (60 games, before -> after): Loki killed 78% -> 61% of the time (puppets
  per Loki 193 -> 230), Corlindale trained in 0% -> 67% of Elohim games, Wilboman 5% -> 45%,
  Black Wind 0% -> 69%, Donal's recruits 0 -> 1 a Donal (all 9), the Doviello's Beastmen, Sons
  of Asena and Battlemasters on the worker AI 19%, 12%, 28% of their turns -> 2%, 0%, 0%.
  Measured with the six civilizations they touch forced into slot 0 (seeds 9201-9220, 120
  pairs), against the build before: win 14.2% -> 17.5% (6 / 2, p 0.29), share at the end +172
  (t 1.75), legacy@end +184 (t 1.64); the Elohim +594 (t 2.08, wins 1 -> 3), the Illians +167
  (t 1.65), the Balseraphs +339 (wins 6 -> 8), the Lanun +173; the Doviello -20 (alive 0.7 ->
  0.6, t -1.83) and the Bannor -219 (t -1.03), both flat against the same build without their
  own fix (seeds 9201-9240: Doviello -17, t -0.20; Bannor with Recruit off +0, t 0.00, wins 6 /
  6): their rivals gained from the others. Share at turns 200 and 300 is lower (-45 and -61, t
  -1.5 and -1.7; not traced).
  Not fixed (worth a look, not yet cheap): the Luchuirp lose 6.0 Mud Golems a game to
  barbarians, the other civilizations 0.3-2.2 workers; Moroi garrisons upgraded to Brujahs
  (strength 11, defense 5) and Vampires stay garrisons (57% and 49% of their turns); research
  never plans a path to a late unique unit (Warhorses: Hornguard, Herne, Magnadine; it does since
  2026-12-22, "Own content"); Govannon
  never cast Teach Spellcasting (he does since round 7a); the Bannor train a Flagbearer in 18% of
  the games they could
  (56%), though one in a stack casts Morale every turn.

### Measured over the games they join (Infernals, Mercurians)

- **Mercurians** (kept; they join the team of the civilization that built the Mercurian Gate,
  and Basium converts the gate city). Their starting settler had no site (their one city stands
  in the builder's culture, where `sites.rs` finds nothing) and waited all game paying support;
  with no site on its landmass 20 turns after it appeared, it is disbanded. Development (the 76
  of 120 games where they appear on both sides): settlers left at the end 68 -> 9, share
  351 -> 385 (t 1.21). Fresh (the 35 games of seeds 5001-5064, Bannor forced, where they appear,
  replayed with their logic off): idle settlers at the end 0.83 -> 0.06 a game, their team's
  share at the end flat (2958 -> 2956, t -0.02), their team won 9 -> 12 games (3 / 0). Judged on
  the team, whose result it is: a small fix, neutral on share, kept.
- **Infernals** (reverted; docs/AI_LOG.md): Fallow cities never grow except through Manes (Add to
  City, which FfH's spell value never casts); Manes in a city with another defender there added
  themselves. Development (6 games): share 1056 -> 1557 (t 2.21); fresh (the 60 games of seeds
  5001-5064 where they appear, logic on against off): population +5.0 (t 2.23) but units -6.2
  (t -2.77), alive 0.8 -> 0.7, share -29 (t -0.68): the Manes were their army.

### Reverted, and tried without effect

Each module keeps a stub comment naming the attempt and its numbers; the diagnosis of each failure
from the games (what happened when it fired, and what that implies) is in docs/AI_LOG.md. Back since
2026-10-20 under the owner's rule (see "Unique units" above): the Amurite casters, the Illians'
rituals, the Calabim vampire rules, the Grigori Medics, the Infernal Manes (with a garrison quota),
and the building-gated units, now generic. In short: the casters of the Amurites and the Sheaim
(Mage Guilds and adepts) cast almost only buffs and cost army and economy; the Hippus' held Warcry
fell on the same strikes the cast at the declaration already covered; the Illians' White Hand came
at turns 325-372 for three priests that only summon; the Calabim's vampire rules barely fire
(vampires from turn 280+); holding Stasis, Religious Fervor, Wild Hunt or never casting Veil of
Night lost already in development; the Khazad's, Luchuirp's and Lanun's `PrereqBuilding` units
(siege engines, Hornguard, golems, War Tortoise) did not change their wars; Bannor's Crusade timing,
Grigori Medics, Elohim's Sanctuary hold, more Ljosalfar workers and the Kuriotates variants (no
settlements, extra defenders) were flat or worse. Older civilization notes kept for the record: the
Khazad's Dwarven Vault target (round 3: saving gold for the vault level cost more research than the
happiness repaid, score -5 +- 37 over 40 games; back since 2026-10-27 counting the vaults'
production, "Kept") and the elves' forests (`MaintainFeatures` keeps the
forest under every improvement they build on their own plots; `FFH_LOG` shows no forest cleared by
them).

### What the round shows

- **Development seeds mislead at this size.** Of the nine forced-civ changes kept after
  development, five lost on fresh seeds, and the Infernals' (six games in development, sixty
  fresh) too. The survivors act early and directly on what the score counts -- cities (Loki's
  flips, Rantine's conversions, settlement placement) and commerce (coves, Engineers) -- while the
  failures pay late (casters from turn 230-250, ritual projects after turn 300, rare vampires) or
  only retime a world spell. A 40-seed development A/B with |t| < 2 is a candidate, not a result.
- **World spells: the cast at the gate is hard to beat.** Holding one for a better moment lost in
  development for Stasis, Religious Fervor, Veil of Night (never cast) and Wild Hunt, and on fresh
  seeds for Warcry and River of Blood (with the Calabim's other changes): a spell cast at its
  gate keeps its effect for the rest of the game. The holds kept from these rounds were For the Horde, inside
  the Clan's package (its development leave-one-out: share@300 +141, t 2.4; it no longer acts, see
  the Clan above), and Into the Mist, which now times the ritual's start.
- **Casters are a generic gap, not a civilization's.** No AI builds a Mage Guild (value 0 in
  `building_value`), so no civilization has adepts; and when the Amurites and the Sheaim had
  them, the casters spent their turns on Haste, Regeneration and Dance of Blades, because the AI
  casts only at the end of the turn (the port omits FfH's casting before a stack attacks).
  Casters worth their cost need combat casting in strikes first, for every civilization.

### World spells: AI timing (`world_spells.rs`)

Since the world rituals (2026-11-11, docs/CARDS.md) a world spell comes with a completion of its
ritual, and since 2026-11-12 no charge is held: an untargeted spell takes effect at the completion
(so `world_rituals.rs` starts the ritual only when the spell's moment holds,
`world_spells::ready_for_ritual`: the timing below), and a targeted one is cast when the AI's
targeting finds a target (`ready` is true while a cast is pending; Frozen Passage waits for a
target worth casting at, and Raging Seas for a war, below). `world_rituals.rs` builds the ritual: with no cast pending and no
ritual under way, no city in peril, and the
civilization's own condition (`world_rituals::civ_gate`), it starts the ritual in its city with the
most production when that city completes it within 20 turns (`MAX_TURNS`). Since 2026-12-27 the price counts too: a
player of fewer than 4 cities with a settler to found with (`expanding`: `expansion::settler_choice`, or one alive or in
training with a site left) trains that first, a city of any empire finishes the settler it is training (`trains_settler`), a repeat costs at most 8 turns of all its cities' production
(`REPEAT_EMPIRE_TURNS`; the 20 turns alone let two-city empires spend most of turns 30 to 85 on
rituals of 200 and 400 hammers), and a spell whose effect is gone in a few turns (Veil of Night, Warcry, March of the Trees) must come within 8 (`MOMENT_TURNS`). One city is enough when it has nowhere to found. A spell that
defends our land from enemies on it (`world_spells::defends_now`: March of the Trees, Sanctuary) waits for neither the
settlers nor the end of the peril. Nothing the AI queues goes in front
of a ritual under way (`world_rituals::locked`; since 2026-11-12 any project at the
head of its queue, from the turn it is ordered (`city_head_ritual`): every project is a ritual and loses its production off the head, docs/CARDS.md),
unless an enemy force in reach has a 25% chance or more to take the city with the reinforcements that
can arrive (`GIVE_UP_PERMILLE`, `oracle::city_holds`; a city with nobody left in it falls): then a
defender goes first and the progress is lost. It never tries a gold hurry on a ritual (the rules refuse it); its
population hurries are for urgent units only (`empire::hurry`), as for any other build. The timing
below decides when an untargeted spell's ritual starts. (The held casts of `civs/world_spell.rs` are
gone.)

**The moments since 2026-12-27** (`world_spells::ready_for_ritual`; docs/AI_LOG.md, "World rituals that did nothing"),
each asking for what its spell acts on. "Fighting" is 4 or more of our army units on a plot in or within two
plots of the land of a civilization we are at war with (not in a raid war), or 4 or more enemy fighting units (a Host's too)
on or next to ours. All bars ad hoc:
- **Veil of Night** (ambushes for 3 turns): fighting. A war being prepared does not count: it came 25 turns too early.
- **Warcry**: fighting, and 15 of our fighting units without the promotion.
- **Into the Mist**: an army at an enemy's land, 12 fighting units, and no mist lasting (since 2026-12-31, when the
  Sidar began to fade at home by themselves; before: 20 fighting units not Hidden and a war or its preparation; or 60).
- **March of the Trees**: enemies on our land as above, and 10 Forests or Ancient Forests to rise.
- **Divine Retribution**: at war with 10 or more demons and undead that we can know of (on
  revealed land, not hidden), with twice the attack of our own team's,
  our master's and our vassals'.
- **Raging Seas**: war with a civilization; a crusade's or horde's Host alone is none.
  **Sanctuary**: any war, a Host's too.

Four world spells were replaced on 2026-11-11 (the owner's design; docs/PORTING.md, "Changes from
FFH2"), and the FfH timings below for River of Blood, Wild Hunt, Gifts of Nantosuelta and Arcane
Lacuna are history. Their AI now:
- **The Tithe** (Calabim, `civs/calabim.rs::tithe`): at war with a civilization and no rival
  named, Name the Tithe names the enemy whose cities hold the most population above 2; the ritual,
  which needs a named rival, is then built by `world_rituals.rs`. It never names a rival it is not
  already at war with.
- **The Cull** (Doviello, `civs/doviello.rs::cull`): with a charge, the plot with the most units
  (6 or more) whose weaker half are all units of the lowest tier the Doviello can build or older,
  leaving 2 or more in a city; otherwise it waits. The ritual is started only when there is such a
  plot (`world_rituals::civ_gate`).
- **Upgrade** (Luchuirp, no spell): `world_rituals.rs` starts it only with a golem that
  fights for every 25 hammers of its cost: 4, then 8, then 16 (the Mud Golem, a worker, does not count; `world_rituals::civ_gate`). The same gate holds Hyborem's Whisper until three Ashen Veil cities
  qualify, Rally until the Bannor run Crusade, For the Horde without another civilization on a landmass of the Clan's, The
  Delve until a tunnel between two free hills of the Khazad would save 4 plots or more between two of their cities (8 for the
  second: twice the use at twice the price, as for Upgrade; the third would need 16, more than a tunnel of at most
  10 plots can save, so there are two unless Birthright Regained takes a doubling back), and
  Wellspring until the Amurites own a plot that can take one.
- **Wellspring** (Amurites, `civs/amurites.rs::wellspring`; placed by the player with
  `Game::player_place`, no unit needed): with a charge, the valid plot nearest
  the capital, the mana type one more node of which is worth most to them (`mana::node_value`).

**Frozen Passage** (Illians, `civs/illians.rs`; it replaced Stasis on 2026-11-11): a target is
scored by `frozen_passage_worth`: a land bridge from a land where the Illians have a city to another
is worth 100 (`BRIDGE`) when the far land holds a city of a team they are at war with or prepare a
war on, or when they are alone on their land and it holds a city of a civilization no stronger than
them; -50 (`OPENS_OUR_LAND`) when it only opens their land to other civilizations; +10 (`HARM`) for
each frozen plot an enemy's city can work; -30 (`OWN_COST`) for each one a city of their own team, a
vassal or their master can work. Only revealed cities count, barbarian ones as nobody's. A pending
cast goes to the best target worth 40 (`MIN_WORTH`) or more, else it stays pending; the ritual is
started only when such a target exists (`civ_gate`, looked for every 5 turns,
`FROZEN_PASSAGE_EVERY`). Their ships break no Sea Ice (`sea_ice.rs`). All constants ad hoc.
Measured, 24 games with the Illians forced in (seeds 1-24, 6 civs, small map, 300 turns,
`FFH_AI_TRACE`): with the ritual started from two cities on and the cast at the plot nearest the
closest rival city overseas (with none, nearest their own capital), 44 rituals started and 44 casts,
in all 24 games, the first at turn 61, one of them freezing a single plot; with this rule 12 rituals
started and 11 casts in 9 games, the first at turn 136, each worth 40 to 160 (six bridges, five
on an enemy's waters).

FfH 0.41 timed the AI's world spells in the rules, as AI-only branches of the spells' Python
requirements (`if pPlayer.isHuman() == False:` in `CvSpellInterface.py` `req*`). Those are AI
policy, so the port took them out of the rules (docs/PORTING.md, "Changes from FFH2"; a human's
requirements were never affected) and the AI applies them itself: `world_spells::ready` holds
FfH's condition per spell, and `casting::choose_spell` (through `ext::may_cast`) casts a world
spell only once it holds (until 2026-11-12 the held casts of `civs/world_spell.rs` too; since, the
ritual's start, `ready_for_ritual`). The move alone changes no AI game (every playable
civilization forced, two fresh seeds each, full games: the same checksums before and after).

FfH's conditions, the AI's default timing: Legends, Rally, River of Blood and Gifts of
Nantosuelta at 5 cities (Stasis, at 5 cities too, was replaced on 2026-11-11 by Frozen Passage, a
targeted spell whose AI is above); Warcry at war with 25 units; Veil of Night at peace with 25
units (changed since: above); Wild Hunt at war with 20 units; Into the Mist at 40 units; Sanctuary, March of the Trees
and Divine Retribution at war with two teams (with one since 2026-12-22: two at
once held in 2 of 22 Elohim games and 2 of 30 Ljosalfar games); Raging Seas at war with a player whose fleet is worth
more than 10; Ardor at 5 great people; Revelry at 25 population; Religious Fervor with 5 cities of
the state religion; For the Horde with 60 barbarian units (4 cities since 2026-12-27); Mother Lode at 10 mines; Arcane Lacuna
with 7 typed mana bonuses on the whole map; Worldbreak at an Armageddon counter of 50 (Hyborem's
Whisper had none). Several almost never hold, so their spell is never cast: Arcane Lacuna (0 of 40
games), Worldbreak (about 3%, near the end), Raging Seas (5 of 40, around turn 590), March of the
Trees and Sanctuary (16 and 15 of 40, late).

**Raging Seas and The Delve** (2026-11-11, rules changes: docs/PORTING.md, "Changes from FFH2";
`lanun_khazad.rs`, once a turn after the empire decisions). FfH's two conditions above (an enemy
fleet worth more than 10; 10 mines for Mother Lode) are gone with the old spells. Raging Seas: the
ritual starts as soon as it can, at peace too (a targeted spell's start reads no moment), and the
pending cast waits for a war with a civilization; then it goes to the water plot whose storm covers
the most enemy strength in sight, the barbarians aside (ties: nearest an enemy coastal city), else next to the enemy
coastal city nearest a Lanun city; Steer the Storm each turn to the reachable centre covering the
most enemy strength, when that beats where it stands. The Delve: with a charge, by a unit already
on a valid hill, where the tunnel saves the most plots between two of our cities, those already dug counted.
Enter the Delve (every AI, the barbarians included): a land unit on a tunnel end at the start of
its turn, whose group's move order ends at least 4 plots closer from the other end, takes it.
Ad hoc, unmeasured beyond the forced-civilization games that showed no panic.

**Expert moments** (2026-10-21; Into the Mist's changed since, above; the owner's rule that
civilizations use their own mechanics). Four spells have one now: Worldbreak (until its strike went, 2026-12-30) and Religious Fervor as
below, Raging Seas (at war with a civilization) and Into the Mist (at war, preparing one, or with 60
units). As first measured, three spells FfH's condition almost never let the AI
cast. Arcane Lacuna (Amurites) at war with a civilization, instead of 7 typed mana nodes on the
map (0 casts in 24 full games); Worldbreak (Sheaim) at war once the Armageddon counter is 20,
instead of 50 (0 casts); Religious Fervor (Malakim) with the state religion in five cities, or
in three that are two thirds of ours (a small Malakim empire never had five). Measured with the
civilization forced, against the same binary with FfH's conditions (`FFH_AI_WS_TIMING_OFF=ALL`),
full games: development seeds 1-24, casts Amurites 0 -> 14 games, Sheaim 0 -> 6, Malakim 16 ->
14; fresh seeds 9601-9624, casts 0 -> 13, 0 -> 10, 13 -> 17, share@end +7, +24, +47 (every |t| <
0.3), wins 1 / 1, 0 / 2, 0 / 1 pairs. Earlier For the Horde (a dozen orcs) and Ardor (the
third great person) cost and were dropped (docs/AI_LOG.md).

**A losing war** (removed 2026-11-10 with its switch `WS_LOSING_WAR`, which was off by default;
measured 2026-10-22): Sanctuary (Elohim) and March of the Trees (Ljosalfar) would wait, instead of FfH's two wars at once, for
More Naval AI's gate -- the civilizations at war with us have 1.5 times our power -- and an
invasion at the gates: the capital or two cities, each with four or more units of a civilization
at war with us within three plots whose attack exceeds the city's garrison at 1.5 times its
defense (barbarians do not count). Every version measured (the ratio alone, with one city
threatened, with four units there, with two cities or the capital) cost the Elohim share at the
end on development seeds (-127 to -162, t -1.1 to -1.7; the Ljosalfar -34, t -0.3): the one-shot
spell went on the first raid of a stronger neighbour, which the city held anyway (seed 21, turn
141; the invasion that took nine cities came seventy turns later, where FfH's condition had cast
it), or after cities had already fallen (seed 7). FfH's condition stayed until 2026-12-22
(docs/AI_LOG.md, "Sanctuary and March of the Trees at a losing war"); the spell is no longer
one-shot, so from then any war with a civilization started its ritual, and since 2026-12-27 enemies on our land do for
March of the Trees.

**Moments of their own** (an experiment, not merged: `world_spells::turn`, once a turn before units
move, commit `0e4945b`, reachable from the `fanout/ws-*` job branches; measured with the
civilization forced against the same binary with FfH's condition, `FFH_AI_WS_DEFAULT=SPELL_X`,
development seeds 1-40 then fresh seeds 6001-6064):

| spell | moment | development | fresh | |
|---|---|---|---|---|
| Stasis (Illians) | as soon as they have a city | win 15.0% -> 22.5% (4 / 1), share@end -4 | **4.7% -> 23.4% (13 / 1, p 0.002)**, share@300 +419 (t 3.26), share@end +551 (t 3.05) | held: a balance decision |
| Raging Seas (Lanun) | a strike on a coastal city, or a coastal city in peril | 37.5% -> 25.0% (0 / 5) | 28.1% -> 25.0% (2 / 4), share@end +44 | not kept |
| Sanctuary (Elohim) | a city in peril in a civ war | 10.3% -> 10.3%, share@end +198 | 7.8% -> 6.2% (0 / 1), share@end +8 | not kept |
| March of the Trees (Ljosalfar) | a city in peril with 6+ of our forests near | 32.5% -> 30.0%, share@end -158 | 37.5% -> 28.1% (2 / 8), share@end -60 | not kept |
| Worldbreak (Sheaim) | a strike, counter 20+ | 5.0% -> 5.0% | 3.1% -> 1.6% (0 / 1), share@end -58 | not kept |

(Stasis is gone since 2026-11-11, replaced by Frozen Passage: docs/PORTING.md, "Changes from
FFH2". The measurement is kept for the record.) Stasis froze every other player's production and research for 20 turns; FfH's condition (5
cities) cast it around turn 205, the new moment on turn 1-2, when the rivals' whole opening is at
stake. It is the largest single win-rate lever measured so far, and a balance question rather than an
AI one: an Illian player who casts it at once takes the first 20 turns of production and research
from every rival, a human's included. In the ffh-play bot test (`t1_scripted_bot_games`, seed 1, a
peaceful game) the bot standing in for a human lost its only city by turn 50, its opening frozen
while the barbarians roamed. A human could always do this; FfH's AI-only gate kept its AI from
it. Not merged until that is decided (cast at once, a later moment that does not cripple an
opening, or a rule such as no Stasis before some turn). Why the other
four failed is in docs/AI_LOG.md (in short: the defensive triggers fired during the civilization's
own winning offensives, and March of the Trees costs the elves their Ancient Forests for good).
What the group-C diagnosis would choose: Raging Seas the turn before a stack strikes a coastal city (its
defenders on a coast plot take ~35-50% damage); March of the Trees at one war when a city is in
peril with 8+ of our forest plots within 2 of the threat; Legends right after the third full
city; Gifts of Nantosuelta after the last planned city; Mother Lode (gone since 2026-11-11) when
the windfall lifts the Dwarven Vault a level. Group D's: Worldbreak the turn a campaign strikes a city, once the counter
is 20+ (half-health defenders in every enemy city); Divine Retribution only when the enemy's demons
and undead outweigh ours and the neutrals' (it hits everyone); Into the Mist at the start of a war
(as now held); Veil of Night early, as soon as the army is built (its peace condition is a real
constraint); Religious Fervor once the religion is in most cities and a war is near. Hyborem's
Whisper needs Malevolent Designs (Way of the Wicked since 2026-12-22), never reached in these games. Given the round's lesson, an
earlier cast is the first thing to measure.

### Generic gaps these civilizations exposed (not fixed here)

- **Combat casting** (addressed by "Spellcasting" above): the AI cast only at the end of the turn
  (`casting::end_turn`: the best spell, then a buff, then a summon); FfH's casting before a stack
  attacks was omitted, so damage spells and summons rarely fell in a fight and casters filled their
  turns with buffs (docs/AI_LOG.md).
- **`PrereqBuilding` units** (fixed by `b6faa0a`): specific buildings that open units -- the
  Siege Workshop (Trebuchet, Dwarven Cannon, War Tortoise, War Machine), the Stable (Hornguard,
  Bison Rider), the Sculptor's Studio (golems, Gargoyle) -- were never built by the generic
  production (`enabler_building` and `campaign::siege_building` read only `PrereqBuildingClass`),
  and `research::unit_available` skipped such units. Now `production::unit_building` gives both
  the unit's `PrereqBuilding` or its civilization's building of the `PrereqBuildingClass`, and
  `unit_available` counts such units unless the building needs a religion. The Mage Guild (all
  adepts) has a value of 0 and `enabler_building` takes only defenders and attackers: the caster
  corps and `civs::unique_casters` ask for one in a hand-run city, and a governor builds the
  empire's first (`governor::unit_building`, 2026-11-24).
- **Foreign units through `UpgradeCiv`** (fixed; the owner's decision: a bug, closed in the
  rules). FfH's `canTrain` checks a unit with `UpgradeCiv` (Kuriotates Centaurs, the Clan's Ogres,
  Goblins and Wolf Riders, Calabim Vampires and Brujah, the Infernal Balor) only against that
  civilization's line, so it admits them in any city; FfH's UI and AI never ask, because they walk
  the city civilization's unit per class (`getCivilizationUnits`). The port's AI and ffh-play
  walked every unit type, so every AI trained them (the Luchuirp Studio opened the Clan's Ogre; the
  Khazad and Lanun fielded Centaurs and Ogres by the dozen). First the AI and ffh-play filtered with
  `city_offers_unit` (`b7d67f6`); then `city_can_train` itself refused another civilization's
  `UpgradeCiv` units (docs/PORTING.md, "Changes from FFH2"; `canUpgrade` unchanged, so a captured
  Centaur still upgrades to a Centaur Archer). The rules change plays the same games as the filter
  (identical sync checksums, seeds 7001-7008). The Airship is not part of this: it has no
  `UpgradeCiv`, and a Frigate upgrades to it only in the Kuriotates' hands or an Assimilation
  player's (`getUpgradeCity` checks the owner's line).
  Measured as the filter's commit against its parent, fresh seeds:
  - other civilizations' `UpgradeCiv` units at turn 300, of all civ units: 8.6% -> 0.0% in
    Kuriotates games, 8.1% -> 0.0% in Clan games (mostly Centaurs, Centaur Chargers and Archers);
  - 300 turns, seeds 7001-7048 (48 games): legacy score +3.4% (t 1.1), production +7.0% (t 2.0),
    gold -20% (t -2.4), every other metric |t| < 1.6; civ cities captured -16% (t -1.5);
  - full games, seeds 7101-7124 (24, `--until-supremacy`): legacy at turn 300 -1.6% (t -0.4), at
    500 -0.9% (t -0.1); supremacy 11 -> 12, cultural 9 -> 10, time limit 4 -> 2; decided 34 turns
    earlier (t -0.9);
  - Kuriotates forced (`civ_ab.py`, full games, seeds 7201-7232): win 6.2% -> 3.1% (won by one
    side only 0 / 1, p 1.0), share@300 -29 (t -0.2), share@end +129 (t 0.6), legacy@end +306
    (t 1.6); Centaur Archers 9.7 -> 11.2 per game, Ogres 1.1 -> 0. The rivals' Centaurs did not
    cost them a measurable edge;
  - Clan of Embers forced (same seeds): win 43.8% -> 34.4% (1 / 4, p 0.38), share@300 -3 (t 0.0),
    share@end -27 (t -0.1); the Clan had fielded 10 Kuriotates Centaur Archers a game and builds
    Axemen (4.8 -> 11.8), its own Wolf Riders (0 -> 5.9) and Lizardman Rangers instead.
  Neutral overall; the Clan's win-rate dip is within noise (5 seeds differ) and is the number to
  watch when the Clan's army logic is next measured. The per-civilization measurements above
  predate the fix; the Studio, Stable and Workshop experiments are worth re-measuring.
- **Workers stuck on a move refused for danger**: the worker logic picks a target by its own
  danger map, but `MISSION_MOVE_TO` is refused by the rules' AI path finder (`AI_getPlotDanger`,
  which also counts an enemy's border next to the plot) and the worker retries every turn (a Lanun
  work boat at (42,23), seed 7, turns 200-239). (A job with no way to it at all is passed over since
  2026-12-23, `units::route_flags`.) The flee code passes `MOVE_IGNORE_DANGER` for this reason; the build
  move does not. Taking the next best job on a refused move cost a little production and
  research (docs/AI_LOG.md, "Stuck workers take their next best job"): the repeats are rare
  (6-19 worker-turns in a 200-turn game) and usually a passing danger. In the 12 games of the entity
  audit about 2,050 Work Boat turns were repeated picks; how many were for danger was not counted.
- **Allied barbarians count as a threat**: the Clan of Embers and the Doviello's Charadon are at
  peace with the barbarians, but the garrison and research counts (`production::barbarians_near`)
  treat nearby barbarians as a threat all the same. Dropping them cost the Clan cities to its
  rivals and wins (docs/AI_LOG.md, "Allied barbarians no longer counted as a threat"): the term
  stands in for a missing rival-civilization term in the garrison quota.
- **AI-to-AI deals ignored `player_can_contact`** (fixed 2026-10-28, `diplomacy::can_talk`,
  once switch `CONTACT`): a Crusading Bannor (`bNoDiplomacyWithEnemies`) still made peace with its
  enemies, and deals went to players FfH had just created (the temporary-player timer), vassals
  making their own peace and teams in a permanent war or peace. Peace, gifts, war bribes, trades,
  open borders and pacts now need both sides' `canContact`, and so do the offers to humans (C++
  `AI_doDiplo` asks only the proposer's; `player_can_contact` itself has refused both sides of a
  Crusader's war since 2026-12-23).
- **Rules questions**: `GAMEOPTION_NO_BARBARIANS` does not stop barbarians spawned by FfH's Python (a
  barbarian city holding the Dragon's Horde keeps sending units); C++ `AI_foundValue`'s
  settlement-site switch counts settlements as cities. (Wane and Kidnap, which FfH kept from its AI,
  are cast since the rules stopped refusing them: "Spells FfH kept from its AI".)
- Fixed in this round, found by these games: `units::great_person` read `Player::capital_city`
  raw and panicked on a dangling id (the Clan's conversions; now `player_get_capital_city`), and
  `unit_convert` could leave a converted unit as its own transport (an Airship, a stack overflow;
  a rules fix, docs/PORTING.md).

## Leader traits (`traits.rs`)

The rules apply every trait's effect by themselves (free promotions, cheaper civics, more health,
...), and the generic AI already profits where it reads numbers a trait changes: wonder turns
(Industrious), city maintenance (Organized), upgrade prices (Ingenuity), combat odds (the free
promotions). What it did not do was play to them. `traits.rs` adds the decisions a trait calls for
(the owner's decision, 2026-10-26: this is flavour as much as strength, so a trait's play is kept
whatever the win rate does, and a drop is investigated as a flaw to fix). The hooks are registered
in `ext.rs` (marked `// trait-play`; Spiritual's civic cadence
and Tolerant's kept conquests are decision overrides there):

| trait | leaders | play |
|---|---|---|
| Raiders (raid gold +100%, Commando; since 2026-12-28 3 gold a kill and 4 squads in a raid war, for which it sends several raiding parties, `raid_wars::parties`) | Decius, Basium, Amelanchier, Hannah, Tasunke, Mahala, Weevil, Faeryl, Sallos | nothing of its own since 2026-12-31: raids and raid wars are weighed by the gold the rules forecast, which holds the trait's double take (`plunder.rs`, docs/RAIDS.md, section 9; `diplomacy::declare_raid`), and its four squads by the rules' cap (`raid_wars::parties`) |
| Spiritual (no anarchy) | Capria, Varn, Arendel, Jonas, Hyborem, Lethe | civics every 2 turns at two fifths of `empire::switch_gain` (others every 10 at all of it); keeping the state religion weighs 5 instead of 15 |
| Arcane (+2 research in every city since 2026-12-27; +4 commerce on worked tiles with mana since 2026-12-28, which its city sites count; an Adept at the start of the game, in place of Potency, since 2026-12-28) | Thessa, Valledia, Dain, Tya, Perpentach, Faeryl, Tebryn | a caster corps of (cities + 2) / 3, or with Sorcery one for every four field units if more (once switch `MAGE_ARMY`), trained in the most productive city whose garrison holds, its Mage Guild first (`civs::casters_up_to`, the civilizations' unique casters' helper); research toward Sorcery once the economy's tier 2 is in (once switch `ARCANE_PATH`; "Spellcasting", "Magic civilizations") |
| Summoner (since 2026-12-08 twice the summons, counted by `Game::unit_summon_count`; before, FFH2's summons +1 turn and Combat I, and from 2026-11-05 Summoner's Bond: +50% HP, attack, defence, magic and magic defence) | Keelyn, Tebryn, Os-Gabella, Malchavic, Hyborem | a bigger caster corps, (cities + 2) / 2, or with Sorcery one for every four field units if more, and the Arcane leaders' research path ("Magic civilizations"); research toward its Adepts (the techs the Adept and its Mage Guild need, Knowledge of the Ether: +1500 once researchable, +500 on the way); its casters value a summoning sphere (a mana sphere opening a summon any civilization may cast: Death I-III, Fire II-III, Air/Earth/Water III, ...) at 1.5x + 60, a temporary summon at 1.5x (it lasted a turn longer; 2026-11-05 to 2026-12-08 for its Bond; since, twice by its count), and raise lasting summons (Raise Skeleton) at peace too while the army is short of its peacetime target and a unit is affordable (others only at war); without a mana whose Mage-level spell summons a creature (Death: Spectre, Entropy: Pit Beast, Law: Einherjar, Ice: Ice Elemental; Keelyn's Balseraphs start with Mind, Chaos and Air), it goes for one first (once switch `SUMMON_MANA`, 2026-10-28): its node on our raw mana is worth 3000 more (`mana::node_value`, `traits::SUMMON_NODE`; nodes run 1000-3000), so research takes the node's tech first (and, until nodes stopped being built on 2026-11-29, the first node went to it); it is worth 20 more in a trade (two happy resources on `AI_bonusVal`'s scale: the AI pays its own valuation in gold); and its casters value the sphere's first promotion (Entropy I before Entropy II) like a summoning one |
| Philosophical (great people +100%) | Einion, Cardith, Cassiel, Koun, Dain, Alexis, Judecca, Gosea | the great-people emphasis (`EMPHASIZE_GREAT_PEOPLE`) on its best directly ruled great-people cities (a governed city's emphasis is its governor's), 1 + cities / 8, size 4+, only cities that can employ a specialist making great people; a city is replaced only by one half as good again |
| Financial (+1 commerce on plots with 2+) | Garrim, Beeri, Kandros, Hannah, Rhoanna, Flauros, Dumannios | no hook of its own since Phase 4b (2026-12-07): the workers' derived improvement value (`workers::improvement_value`) reads the threshold's extra commerce from the rules for every player. Until then workers counted it on an unimproved plot a city of ours works (`traits::threshold_value`; `plot_calculate_improvement_yield_change` leaves it out) |
| Industrious (limited wonders +50% production) | Capria, Tethira, Beeri, Arturus, Sandalphon, Cassiel, Os-Gabella, Statius | limited wonders (world, team and national) are worth 1.5x |
| Aggressive (Combat I) | Basium, Kandros, Tasunke, Charadon, Duin, Weevil, Sheelba, Hafgan, Volanna, Alexis, Mahon, Averax, Ouzza | no play of its own since 2026-12-31 (the owner's decision): the free Combat I counts in the power rating (`Game::unit_power`), as every promotion does |
| Ingenuity (upgrades at half price) | Basium, Arturus, Kandros, Mahala | upgrades keep half the gold reserve |
| Tolerant (Assimilation) | Ethne, Einion | never razes a conquered city; research, facilities, siege and casters count what each captured city's founder trains and builds (`Game::player_offers_unit`, `city_civilization_type`); a captured Illian city builds The White Hand and Stir from Slumber (`civs::illians::captured_ritual`) |
| Expansive (+3 health a city) | Cardith, Thessa, Falamar, Rhoanna, Melisandre, Jonas, Meresin | one more settler at a time |

Passive (nothing to decide; their effect reaches every decision that reads the game):
Charismatic, Creative, Defender, Organized, Magic Resistant. Played elsewhere: Adaptive (the
trait choice, `events.rs`), Agnostic and Barbarian (`tech_plan.rs`), Fallow (food and
health are worth nothing wherever they are weighed: `valuation.rs`, `workers.rs`, `expansion.rs`),
Sprawling (`civs/kuriotates.rs`).

`FFH_AI_TRAIT_OFF=TRAIT_X,..` (or `X`, or `all`) turns traits' play off and
`FFH_AI_TRAIT_CIVS=CIVILIZATION_X,..` keeps it only for those civilizations' players; with every
trait off the games are the same as without the module. `crates/ffh-cli/scripts/trait_ab.py
--base off.json --new on.json` pairs every player of two `ai_metrics.py` runs of the same seeds
and reports per trait (the leader's traits at the start; the Infernals and Mercurians, who join
mid-game and share the wins of the team they join, only with `--joiners`).

**How it was measured.** Full games (6 civs, standard map, to a decision or turn 690), the same
binary with every trait's play on against `FFH_AI_TRAIT_OFF=all`, read per trait with
`trait_ab.py`; development on seeds 1-40 (and 41-129 for Financial), validation on fresh seeds
7401-7496. Reading a trait's numbers needs care: a trait's play re-draws every game its leaders
are in, so on 40 seeds a group's win rate moves by 10 points on chaos alone -- a group that won
more than its share falls back and one that won less rises, whatever the change (in runs where
only Industrious or Spiritual was played, the Summoner leaders went 0% -> 14% with their own play
off). A drop was therefore checked with the trait played alone (the other traits off, so only its
leaders' games change), and three of them were flaws, fixed (docs/AI_LOG.md, "Leader traits"):
Raiders pillaged the land of the city they were taking, Financial workers built cottages nobody
worked, Aggressive leaders went to war while land was still free.

Fresh seeds 7401-7496, every trait on against off (578 players; "one side only" = seeds the
player won with the play and not without / without and not with):

| trait | players | win, off -> on | one side only | share@300 | share@end |
|---|---|---|---|---|---|
| Raiders | 110 | 6.4% -> 10.0% | 5 / 1 | -11 (t -0.23) | -55 (t -0.52) |
| Spiritual | 63 | 28.6% -> 22.2% | 4 / 8 | -95 (t -1.31) | -228 (t -1.73) |
| Arcane | 95 | 11.6% -> 15.8% | 10 / 6 | +20 (t 0.28) | +186 (t 1.79) |
| Summoner | 49 | 14.3% -> 12.2% | 2 / 3 | +133 (t 1.36) | +298 (t 2.30) |
| Philosophical | 89 | 7.9% -> 4.5% | 3 / 6 | +22 (t 0.38) | -74 (t -0.58) |
| Financial | 91 | 19.8% -> 26.4% | 15 / 9 | +81 (t 1.18) | +120 (t 0.76) |
| Industrious | 110 | 12.7% -> 13.6% | 9 / 8 | -33 (t -0.63) | -5 (t -0.04) |
| Aggressive | 85 | 21.2% -> 15.3% | 7 / 12 | +40 (t 0.80) | +3 (t 0.02) |
| Ingenuity | 45 | 20.0% -> 24.4% | 6 / 4 | -41 (t -0.62) | +93 (t 0.56) |
| Tolerant | 40 | 10.0% -> 12.5% | 3 / 2 | -96 (t -1.24) | -236 (t -1.16) |
| Expansive | 78 | 28.2% -> 23.1% | 5 / 9 | -12 (t -0.15) | -146 (t -1.06) |

No trait's difference is significant (sign tests p >= 0.22). (The Summoner row is the first
version, before the bigger corps and the summoning changes; the kept one is measured below.) The two lower win rates were played
alone on the same seeds: Aggressive (the kept version) 21.2% -> 23.5% (5 / 3), share@end +30,
cities taken +0.8 (t 1.7); Spiritual 28.6% -> 30.2% (5 / 4), share@end -141 (t -0.95) -- their
leaders lose in the pooled games to what their neighbours' traits do, not to their own play.
Financial alone on 60 seeds with a Financial leader: 18.4% -> 17.2% (6 / 7), share@end -39
(t -0.33); Industrious alone (seeds 1-40): 10.9% -> 10.9%, world wonders 2.1 -> 2.9 (t 1.9).
What the play does in the games: Summoner leaders keep casters and summon. Over 40 fresh seeds
with a Summoner leader (7501-7604, 48 Summoner players, `FFH_AI_TRACE_CAST`), the kept version
against all traits off: 16.4 Raise Skeleton / Summon casts a game instead of 2.4 (Tebryn 35.1,
Os-Gabella 20.9; the first version of the trait play cast 10.3: Tebryn 27.1, Os-Gabella 7.8),
12.2 Fireballs instead of 0.2, 2.3 casters at the end instead of 0.1; Keelyn's Balseraphs take no
summoning sphere and their casters make puppets instead, 652 a game (48 without the play, 425 with
the first version). Summons come in fights (a temporary one with an enemy in its reach, a lasting
one at war, or at peace while the army is short), so they bunch in the wars. Win rate 16.7% ->
12.5% (0 / 2), share@end +14 (t 0.13): neutral. Raiders pillage (Hannah, seed 2: 28 improvements in 210
turns, 10-66 gold each); Industrious leaders build more wonders; Aggressive ones take more
cities once their land is full.

**A summon mana first (2026-10-28, the owner's proposal; once switch `SUMMON_MANA`).** Keelyn's
Balseraphs had no mana whose Mage-level spell summons a creature, so their casters never summoned
above Raise Skeleton. With the switch, seed 7502: Necromancy at turn 291 instead of 321, Entropy
nodes planned on all four raw mana plots, the first node Entropy (it was Enchantment). Measured
with the Balseraphs forced into slot 0 on seeds led by Keelyn, the same binary with
`FFH_AI_SUMMON_MANA_OFF=all` on the base side. Fresh seeds (40 of 47081-47160): Pit Beast,
Spectre, Einherjar and Ice Elemental casts 22 -> 213, games with one 6 -> 12, the first at turn
479 -> 428 (median); Raise Skeleton 42 -> 24 and Archmage summons 38 -> 26 (the first node went to
Entropy rather than Death or Air), all summons 102 -> 263; win 32.5% -> 35.0% (1 / 0), share@end
+50 (t 1.02). Development seeds (40 of 47001-47080): 28 -> 136, 10 -> 15 games, win 30% on both
sides. What still limits them: half the games never see a Mage of hers (20 of 40), and summons come
only in fights.

The games are decided sooner: final turn 527 -> 490 (t -2.48), clear supremacy 37 -> 52 of 96
games and 12 instead of 5 decided by turn 250 -- the leaders whose traits snowball (Financial,
Expansive) win earlier. In the games still running at turn 300 on both sides the world develops
the same (techs -1.3%, population -0.8%, research 0.0%, all |t| < 1).

## Measured together

The record of the rounds, by the names their switches had then. Rounds 7f to 7h decided attacks on
duels simulated in order; since then attacks and strikes are decided on the rules' battle forecast
("On the forecast" under Field armies), and only the barbarians play the older rule.

Finance, settlers and escorts, siege operations and the civilization-specific code were
developed separately and merged without changes: their hooks sit in different steps
(`empire::manage`, `production::decide` items 5 and 9, the settler role, `military::army`).
6 civs, standard map, 300 turns, `ffh stats` and the game log (`FFH_LOG`); before = the AI
without the four, after = with them; t is the paired t-statistic over seeds.

| at turn 300 | seeds 1-12, 41-52 | fresh seeds 331-426 |
|---|---|---|
| score (alive civs) | 782 -> 891 (t 3.4) | 818 -> 894 (t 6.2) |
| score (dead civs as 0) | 752 -> 841 (t 2.4) | 789 -> 856 (t 4.9) |
| techs | 18.7 -> 22.2 | 19.4 -> 22.0 (t 7.6) |
| cities / population | 6.14 -> 7.13 / 38.9 -> 41.9 | 6.41 -> 7.07 / 41.1 -> 42.7 |
| research / commerce | 58 -> 87 / 92 -> 120 | 67 -> 88 / 101 -> 122 |
| research slider | 46% -> 63% | 49% -> 62% |
| civs at 20% research or less (at 0%) | 46 -> 7 (28 -> 5) | 166 -> 46 (95 -> 29) |
| unit support, % of commerce | 12.5 -> 9.3 | 12.1 -> 9.3 |
| cities taken civ <- civ / civ <- barbarian / barbarian <- civ | 16 / 29 / 34 -> 26 / 54 / 70 | 65 / 123 / 175 -> 110 / 232 / 240 |
| civs eliminated | 6 -> 8 | 21 -> 26 |
| settlers killed (log) | 33 -> 14 | 106 -> 64 |
| civ-founded cities lost to barbarians (log, first loss) | 45 -> 78 | 220 -> 243 (5.8% -> 6.0% of those founded) |
| CPU ms per turn | 46.5 -> 47.6 | 47.4 -> 47.6 |

Each part alone against the whole (fresh seeds 331-378; score alive / dead as 0 / techs, against
the AI without the four): finance +61 / +67 / +2.2, settlers and escorts -27 / -15 / -0.9,
siege operations -4 / -18 / -0.5, civilization-specific -2 / -2 / 0.0 (only Kuriotates and
Lanun games change), all four +72 / +66 / +2.8. Leaving one out (same seeds, against all four):
without settlers and escorts -6 / 0 / -0.2 and settlers killed 36 -> 82 (alone it costs
research; with the finance module it no longer does); without siege operations +7 / +19 (t 1.3)
/ 0.0, with civ cities conquered 26 -> 10, barbarian towns taken 50 -> 29, civ cities lost to
barbarians 118 -> 88 and civs eliminated 11 -> 7. The siege operations cost about as many cities
to the barbarians as they take from them, as they did alone (towns taken and lost again: civ <->
barbarian recaptures 56 -> 141 over seeds 331-426).

Tried and not kept: stacks committed to a barbarian town turn back for our cities in peril
unless they strike this turn (`campaign::on_the_move` at war only). Seeds 331-378 and 1-12,
41-52: score (dead as 0) +15 (t 2.0), 16% fewer civ cities lost to barbarians; seeds 379-426:
-7, 4% more lost; all 120 seeds: +6 (t 1.2), techs +0.2 (t 1.7), eliminations unchanged.

### Round 7h (2026-10-25): striking at the strike phase's odds; bolder conquerors

The test of whether the AI is too timid in sieges (the owner's request, after round 7g). A siege
entered its strike phase when the adjacent ring took the city every defender 70% sure to fall, but
`strike` started only at 90% (with a reserve): stacks stood next to cities, the phase saying
strike and the strike holding. `STRIKE_AT_PHASE` starts the strike at the phase's own odds;
`BOLD_STRIKE` also lowers the phase's bar to 60%. Both fire rarely (3 bold starts in four traced
games). Forks: the Khazad took a six-defender Doviello city at once (the reserve rule never took
it in 12 turns; power 419 against 394 at turn 300); a Calabim lone unit struck a barbarian town
at 75%, lost, and missed the town the reserve rule took a turn later with a second unit.

As one player's edge (fresh seeds 40001-40016, 304 paired games, 300 turns): `STRIKE_AT_PHASE`
win rate 14.1% -> 14.5% (1 / 0), share +0.5% (t 1.5), 264 games identical; `BOLD_STRIKE` win
14.1% -> 12.8% (0 / 4, p 0.13), share +0.6% (t 1.2), 238 identical. Across all players (seeds
41001-41096): `STRIKE_AT_PHASE` civ cities taken +2.7%; `BOLD_STRIKE` civ cities +8.2% (t 1.8),
barbarian towns +7.5%, civs eliminated +30% (t 2.8), techs -1.7% (t -2.2). Neither makes a
player win more: the AI is not too timid in sieges, and fewer cities changing hands under the
faithful simulation (round 7g) is a matter of flavor. Kept: `STRIKE_AT_PHASE` for every
civilization (a consistency fix, neutral), `BOLD_STRIKE` for the conquerors only
(`campaign::conqueror`: the Clan of Embers, the Doviello, the Bannor, and until 2026-12-31 Aggressive leaders;
"What the AI is": "Conquest and domination are a flavor drive").

### Round 7g (2026-10-25): the simulation for every attack

The owner's request: fix the strike simulation and run it for every attack. Two switches, both
on (the code and its forks: "Siege operations" and "Deciding an attack" under Field armies).
- `SIM_FAITHFUL` (`campaign::simulate_in_order`, `Order::Strike`): the strike played as it will
  be fought -- the attackers in the strike's own order, each against the defender the rules put
  up against it (strength against that attacker, a world unit halved); a siege
  engine's win leaves the defender at its combat limit; a lost fight deals at most a round short
  of a kill; a defender has fallen when it is 90% sure to be dead (70% once positioned), in place
  of an eighth of its expected health and a reserve fifth of the force. Fork (seed 26001, saved
  at turn 221 from the game with the switch off): the old estimate expected four attackers to
  take a barbarian town; the Sheaim struck with six, lost five and the town held; with the switch
  the six held back (expected losses 3.5, a defender likely standing) and kept all 13 army units.
- `FIELD_SIM` (`military::field_sim`, `field_go`): every field attack decided on the simulation
  of the group attack in the rules' own order (`AI_getBestGroupAttacker` with its
  `AI_attackOdds`). Forks: the Kuriotates killed a barbarian Warrior two turns sooner, a
  one-city Elohim killed a Gargoyle beside its capital (off, the Gargoyle killed a Warrior of
  theirs); it no longer grinds four Warriors into a Griffon at 1%. Two versions were replaced on
  the way (docs/AI_LOG.md, round 7g): a pure trade of kill and loss values lost units early;
  good odds or a clearing grind with raiders at face value lost cities to the barbarians.
- Bugs the simulation's own traces turned up before any measurement: wounded defenders counted
  as already dead, follow-up attacks never played (a defender's blended expected health read as
  dead while it was alive half the time; fallen is now by the chance it is alive), the rules'
  attacker picked by the exact odds where the rules use their own estimate.

Measured as one player's edge (`civ_ab.py --civ all`, 304 paired games a set, 300 turns), the
kept version: `FIELD_SIM` on seeds 33001-33016 win 12.2% -> 13.8%, share -1.0% (t -0.5);
35001-35016 win 17.1% -> 13.8%, share -0.2%; fresh 37001-37016 win 16.8% -> 15.8%, share +0.9%,
legacy +2.1% (t 1.0). `SIM_FAITHFUL` alone: 33001-33016 win 12.2% -> 12.8%, share 0.0%;
35001-35016 win 17.1% -> 16.1%, share -0.9%. Both, fresh 37001-37016 (sureness 95% / 80%): win
16.8% -> 15.8%, share +0.8%; fresh 39001-39016 (the kept 90% / 70%): win 19.1% -> 20.7% (22 / 17),
share -2.0% (t -0.9), legacy -1.4% (t -0.6). Neutral on every set. Time per turn unchanged (25.90
-> 25.88 ms, all AIs, seeds 38001-38096). With every AI using both (38001-38096): legacy -1.4% (t
-0.9), civ cities captured -14% (t -1.8; -23% at 95% / 80%), barbarian towns taken -11%, wars
declared -11% (t -1.7): fewer cities change hands (Known gaps).

### Round 7f (2026-10-24): healing and the hero gate at their firings

The first use of forks (Tools, "Forks") on the two military behaviours then off by default
(round 7): each forked at a few of its firings (seeds 26001-26006), the switch on against off
from the same save. Both proved locally helpful where they fired as meant, and each had a misfire
the win rate could not have named; both misfires are fixed, and a third flaw the forks turned up
(the strike's damage estimate) with them. All three are on.

**Forks of the healing rule** (`HEAL`). What it should change: a committed stack with one badly
wounded unit no longer stops whole; it reaches its target sooner and strikes earlier.
- Seed 26006, turn 282 (Elohim, 8-unit stack 558, "marches on with its wounded"): on, it reached
  the barbarian-founded city at (63,33) and took it at t285 in 10 attacks; off, it healed in
  place two turns, and its strike at t287 held after 11 attacks, the city falling at t288 after 4
  more. Ten turns on: one city more, army 31 against 28, power 314 against 291.
- Seed 26001, turn 266 (Hippus, 7 Horsemen, stack 771): on, the stack was next to its target
  (52,29) at t271, three turns before off (where it healed in place t267-271); the strike held
  for lack of margin (the simulation needed all 8 attackers), a fifth defender came, then peace.
  Neither took the city; nothing was lost by marching.
- Seed 26006, turn 239 (Luchuirp, stack 696, the misfire): the stack walked into a city to heal,
  walked out, and was sent back the next turn, five times in twelve turns. In our cities a unit
  split off to heal only over 30% damage (More Naval AI's `AI_heal(30, 1)`), while the field rule
  sends a stack back when most of it is 20%+ hurt: units healed to 21-30% left, and the field rule
  returned them. The city threshold is now the field rule's (20%); replayed from the same save
  (`ai-branch.sh --save`), the stack healed in the city through t247 and then marched one plot a
  turn to its target.

**Forks of the hero gate** (`PRECIOUS`). What it should change: a hero or high-level veteran does
not attack at odds it may well lose; captures should not suffer.
- Seed 26001, turn 246 (Elohim strike on a Sheaim city, the misfire): on, the two veterans were
  held out of the strike, the other seven units attacked three times, the simulation without the
  veterans no longer covered, and the strike stopped: three units lost, the city untaken, the
  siege back to gathering. Off, the city fell in six attacks and the war ended. The gate had also
  kept them out of the operation's force count. Now precious units attack last below their odds
  (while another unit can attack, and only in a strike expected to take the city, never to wear
  defenders down) and count in the force; replayed from the same save, the city fell in seven
  attacks, the veterans unhurt, two more Archers spent than off.
- Seed 26003, turn 127 (Balseraphs, a three-unit stack whose best attacker was a level-5 Warrior
  at 35%): on, it kept the Warrior (off threw it in and lost it, then a second unit), but stood
  next to the same raider for twelve turns, the hold repeated each turn. Now a stack does not pick
  a target the gate would hold (adjacent or hunted); replayed, it hunted elsewhere and ended
  army 18 against 16.
- Seed 26004, turn 239 (Hippus strike on a barbarian city with two veterans present): the same in
  both branches -- two Horsemen at 81% took it, the veterans never needed.

**Forks of the strike's damage estimate** (`STRIKE_DAMAGE`). Seed 26002, turn 274 (Calabim)
showed a strike flaw of its own, with the gate on or off: Moroi and Bloodpets went at a barbarian
city at odds 0, turn after turn, and left all five defenders at full health. The defender was
Acheron (strength 19 in the city, four first strikes, against a Moroi's 7). While a side has first
strikes left it cannot be hurt, so a Moroi died in rounds where it could not land a blow; the
expected damage of a lost fight (`campaign::fight`) ignored first strikes and credited each Moroi
with 12 of Acheron's hit points, and the strike's simulation, built on the same figure, expected
twelve attackers to take the city. Now first strikes count (the side with more has that many
rounds in which only the other is hurt; a chance first strike counts half), a sacrifice is the
unit whose expected damage, not strength, is cheapest for its cost, and none is sent that would
deal under a tenth of a defender's hit points.
- Seed 26002, turn 274 replayed: the Calabim left Acheron's city alone and took another barbarian
  city at t279 in five attacks (off: their first city at t284, after the failed strikes); army 54
  against 46 at t288.
- Seed 26005, saved at turn 191 from the game with the switch off (Lanun, eight Warriors next to
  a barbarian city of three Archers, one first strike each): off, they struck at 2-6% odds, lost
  six, the city held, and fell at t202 to a second force; on, the estimate said the force was
  short, they waited three turns for eleven units and took it at t195 in one strike (army 34
  against 30 at t204).
- Seed 26005, turn 105: the force needed for an Archer-held barbarian city rose from 4 to 5 units;
  nothing else changed in 25 turns.

**Measured** (fresh seeds, the same build, each switch forced on against all three off). Over every
AI (`FFH_AI_<NAME>_ONLY=ALL`, 30001-30192, 300 turns): healing legacy -1.2% (t -1.3; +1.2% on the
first 96 seeds, -3.6% on the next), captures of civ cities +12%, power -2.6%; the hero gate -0.3%,
cities +1.6% (t 2.3); the damage estimate -0.3%, civ cities captured +8%, cities destroyed +18%
(t 2.7); all three -1.1% (t -1.0), civs eliminated +26%. Full games, all three (31001-31096):
legacy -1.1% / -2.0% / -2.1% / -2.2% at turns 200 / 300 / 400 / 500 (|t| < 1.5), civs eliminated
0.95 -> 1.20 a game (t 2.05), victories before the turn limit 14 -> 19 of 96. The per-seed loss
followed the eliminations (correlation -0.57 for healing), not weaker play: every AI got better at
taking cities, and a dead civilization counts 0 in the mean (Tools, "A behaviour every AI gets is
not a player's win rate"). Given to one player against opponents without it (`civ_ab.py --civ all
--new-env FFH_AI_<NAME>_ONLY={civ}`, 32001-32016, 304 paired games, 300 turns):

| switch | win rate | share at 300 | legacy at 300 |
|---|---|---|---|
| healing (`HEAL`) | 13.5% -> 15.8% (13 seeds won only with it, 6 only without; p 0.17) | +3.4% (t 1.67) | +2.7% (t 1.44) |
| hero gate (`PRECIOUS`) | 13.5% -> 14.5% (10 / 7) | +3.3% (t 2.04) | +3.0% (t 1.90) |
| damage estimate (`STRIKE_DAMAGE`) | 13.5% -> 15.1% (7 / 2; p 0.18) | +1.2% (t 1.29) | +0.5% |

### Round 7e (2026-10-24): the standing army by deterrence

`RIVAL_DEFENSE` turned on by default (the owner's request), its peacetime defenders sized by
deterrence instead of a threat threshold ("The standing army against rival civilizations"; the
old rule and why it went: docs/AI_LOG.md, "Peacetime defenders by a rival-threat threshold").
Re-measured on seeds 26001-26192 (300 turns) once `HEAL` and `PRECIOUS` were off, the old rule
was neutral against the switch off (legacy -0.4%, t -0.55), as was each of its parts; its round-7
cost (-3.2%) came with the other two on. Deterrence against off, same seeds: legacy -0.3% (t
-0.4), research -2.4% (t -1.3), military +4.0% (t 2.8), wars declared +9% (t 2.0: our own power
counts in our war bar too), civs eliminated -11% (t -1.3).

Validated on fresh seeds, the final build with the switch on against off. At turn 300 (28001-28192,
192 games): legacy -0.6% (t -0.7), research -2.3% (t -1.4), military +1.6%, civ cities taken
-12% (t -2.1). Full games (28201-28296, 96): legacy +0.2% / +1.8% / +1.8% / +0.6% at turns 200 /
300 / 400 / 500 (t 0.3-1.4), techs +2.5% at turn 300 (t 1.9), military +4.6% / +6.3% at 300 / 400
(t 2.7 / 2.1); civs eliminated 1.31 -> 1.01 a game (t -2.6), civ cities taken -14.5% (t -1.7),
cities lost to the barbarians -19.5% (t -1.5); supremacy 58 -> 62, other victories 38 -> 34 of 96.
Fewer civilizations die and fewer cities change hands, at no cost to the score. After merging
master's fog of war for the AI, a check on 96 more seeds (29001-29096, 300 turns) read legacy
-2.1% (t -1.8), techs -2.4% (t -1.7): the three 300-turn sets lean slightly negative (pooled
about -0.8%, none significant) while the full games lean positive. Worth a full-game check under
fog of war.

### Round 7 (2026-10-22): More Naval AI's ideas, the four rounds together

The behaviours of rounds 7a-7d, each measured alone in its round, were merged and validated
together against master (before round 7) on fresh seeds 24001-24192 (300 turns) and 24201-24296
(full games). Neutral to positive, nothing falling: at turn 300 (192 games) legacy +0.7% (t 0.5),
research +7.5% (t 3.3), population +2.6% (t 1.6), military +4.2% (t 2.1); in full games legacy
+0.2% / -0.2% / -0.4% / +1.8% at turns 200 / 300 / 400 / 500 (all |t| < 0.6), research +27.9% and
military +13.5% at turn 500 (31 games, t 3.6 and 2.6), victories 38 -> 43 and supremacies 58 ->
53 of 96, civ cities taken -10% and cities lost to the barbarians +29% (|t| < 1.3). Inside the
merged build, two behaviours were checked again alone (seeds 24001-24096 and 24201-24248):
`KEEP_UNITS` gained early (legacy +2.0% and research +6.2% at turn 300, t 1.4 and 2.5) and cost
late (research -7.5% at turn 400, t -1.6; legacy -2.0% at 500); `HEAL` cost late (legacy -2.3% /
-5.6% at turns 400 / 500, t -0.7 / -1.95) and lost 29-43% more cities to the barbarians, which led
to loose stacks healing where they stand again (Field armies, step 6). Refined, on new fresh seeds
25001-25096 / 25201-25248: legacy -1.2% at turn 300 (t -1.1), civ cities taken +20% (t 1.9; sieges
go on instead of stopping beside the target), and -1.6% / -3.2% / +1.0% at turns 300 / 400 / 500
in full games (|t| < 1.2): a small cost left (Known gaps).

Merged again with master (2026-10-23) and measured against it on seeds 26001-26192 (300 turns),
the package lost: legacy -3.1% at turn 300 (t -2.6), techs -4.9% (t -3.5). Switching each round
off inside the merged build put the whole cost on round 7b, and switching its behaviours off one
at a time on three: `RIVAL_DEFENSE` (legacy -3.2%, t -3.8; research -7.2%), `PRECIOUS` (-2.0%, t
-2.6; research -5.1%) and `HEAL` (-2.1%, t -2.1); `CAPTURE`, `SECOND_OP` and `FLEET` were neutral.
Those three were turned off by default (`RIVAL_DEFENSE` came back on in round 7e, `HEAL` and
`PRECIOUS` in round 7f, each once its cost was found). The final configuration
against master on fresh seeds 27001-27192 (300 turns) and 27201-27296 (full games): legacy -0.5%
at turn 300 (t -0.5), research +3.6% (t 1.9), military +3.5% (t 2.3); in full games legacy +1.5% /
+0.4% / -1.1% / +3.4% at turns 200 / 300 / 400 / 500 (|t| < 1.8), research +28.3% at turn 500
(t 5.3), techs +6.2% (t 1.75); cities -4.8% at turn 400 (t -3.0), civs eliminated 1.23 -> 1.02 a
game.

### Round 7a (2026-10-22): magic, casters, summons

Five behaviours borrowed from More Naval AI's magic ("More Naval AI compared" below) in the form an
expert would play them, each behind its own switch (`switches.rs`) and described where its area
is ("Spellcasting", "World spells: AI timing"): mana nodes (`MANA_NODES`), the caster corps
(`CASTER_ROLES`), summons spent before they expire (`SUMMON_SPEND`), Govannon's Teach
Spellcasting (`TEACH_SPELLS`) and Sanctuary and March of the Trees at a losing war
(`WS_LOSING_WAR`, off by default). Each was measured alone: the same binary with its switch off
(`FFH_AI_<NAME>_OFF=ALL`) against everything on, 6 civilizations on a standard map, development
seeds 1-48 (300 turns) and 1-24 (full games, `--until-supremacy`), then fresh seeds 20001-20192
(300 turns) and 20201-20296 (full games), never used to choose anything. Percentages are the change
of the per-civilization mean (dead civilizations as 0), t the paired t over seeds; a checkpoint
counts the games still running. The development runs used the build before the last world-spell
change (`WS_LOSING_WAR` then on, which changes only games with the Elohim or the Ljosalfar); the
fresh runs, the final build. (Since 2026-11-29 no unit builds a node and `MANA_NODES` is gone:
"Mana nodes" under "Spellcasting".)

**What fired** (24 development full games, final build, `FFH_TELEMETRY=1`; four of them traced):
182 mana nodes built (Enchantment 122, Entropy 31, Mind 11, Life 5, Fire 5, Earth 3, Law 2, Death,
Metamagic, Water), the raw mana left unconverted in our lands falling from 0.76 a civilization at
turn 300 to 0.14 at turn 500 on fresh seeds (mana types 3.3 -> 4.1); 678 adepts and 62 Shamans
trained (on fresh seeds about two adepts a civilization at turn 400, two and a half at 500), 143
Mage Guilds; role assignments
(changes) node builder 146, terraformer 53, city mage 225, war wizard 275; Teach Spellcasting cast
89 times by 6 Govannons (in 4 games; he walks to stacks worth 800-2000 on `promotion_value`'s
scale, Enchanted Blade for a stack); summons spent at worse than 5% 5-45 times a game (four traced
games: Loki's puppets 26, Pit Beasts 13, Einherjar 10, Fireballs 9; half below 1%); Sanctuary 1
and March of the Trees 4 casts (FfH's condition).

| behaviour | development, 300 turns (48) | development, full games (24) | fresh, 300 turns (192) | fresh, full games (96) |
|---|---|---|---|---|
| mana nodes | legacy +0.3% (t 0.6), pop +1.3% (t 1.9), prod +1.8% (t 1.3) at 300 | at 300: legacy +1.0% (t 1.8), pop +2.1% (t 2.8), prod +3.7% (t 2.6); research +10.9% at 400 (t 2.0); power +9.9% at 500 (t 2.3) | at 300: legacy +0.5% (t 1.7), research +2.3% (t 2.4), pop +1.1% (t 2.7), prod +0.9% (t 1.4) | at 300: research +2.6% (t 1.9), pop +1.8% (t 2.6), power +1.9% (t 2.2); at 400: legacy +1.5% (t 1.5), pop +4.1% (t 2.2); at 500: legacy +2.3% (t 2.6), techs +2.4% (t 1.6), research +6.9% (t 1.8); civ cities taken 16.5 -> 15.3 a game (t -1.7) |
| caster corps | at 300: legacy -0.2% (t -0.5), techs -0.7% (t -1.2), prod +2.4% (t 2.7) | techs -1.5% at 300 (t -1.6), prod +2.6% (t 2.2); research +10.4% (t 1.7) and pop +5.7% (t 1.9) at 400; power +4.9% at 500 (t 1.3) | at 300: legacy +0.1% (t 0.4), techs +0.6% (t 1.3), research -0.5% (t -0.4), power +2.4% (t 3.1) | legacy +0.6% / +1.6% / +1.8% at 300 / 400 / 500 (t 1.3, 1.3, 1.2), research +2.4% at 300 (t 1.2), techs +3.0% at 500 (t 1.7); production -4.5% and power -3.4% at 500 (t -1.1); civ cities taken 16.8 -> 15.3 (t -1.8) |
| summons spent | flat (every \|t\| < 1.1 at 300); barbarian towns taken 3.21 -> 2.79 (t -2.0) | flat to 400; power -5.0% at 500 (t -1.5) | at 300: legacy +0.7% (t 1.4), techs +0.9% (t 1.3), research +1.5% (t 1.2), pop +0.6% (t 1.3); 78 of 192 games unchanged | at 300: legacy +1.7% (t 2.6), techs +2.0% (t 2.3), pop +2.2% (t 2.3), prod +2.4% (t 2.1); at 500 legacy +2.9% (t 2.0); victories 35 -> 43, supremacy 61 -> 53 of 96 |
| Teach Spellcasting | (no Govannon before turn 300) | 4 of 24 games changed; every \|t\| < 1.7 | -- | 10 of 96 games changed (each one with the Amurites' Govannon); every \|t\| < 1.5; those Amurites' share at the end 1842 -> 1944 (9 games) |

- **Mana nodes** pay from turn 300 in every set: an Enchantment node is a happy face in every
  city, and the cities grow (population +1-4%), research following. Fewer civilization cities
  change hands in fresh full games (-7%, t -1.7). Kept.
- **The caster corps** loses nothing on either fresh set and leans positive in full games, without
  the costs the three earlier caster attempts measured (a fifth of the Luchuirp's research, the
  Amurites' -22 beakers, docs/AI_LOG.md): it is trained only while our mana gives an adept a sphere
  worth having, and pays in nodes, terraforming and city spells first. The cost to watch: by turn
  500 production -4.5% and power -3.4% (t -1.1), and civilization cities taken 9% fewer (t -1.8):
  late in the game the war wizards and city mages take hammers from the army. Kept; the next lever
  is the number of war wizards against what their spells add to a strike.
- **Summons spent**: flat in development, positive on both fresh sets (legacy +0.7% at turn 300,
  t 1.4, and +1.7% in full games, t 2.6). Most games diverge after the first spent summon, so part
  of this is chance; neither set
  shows the loss of the earlier any-odds attempt, which the cover rule and the cities left alone
  at the end of the turn were for (in four traced games 26 of 64 spent summons were Loki's
  puppets). Kept.
- **Teach Spellcasting**: Govannon is the Amurites' hero and comes late (Arcane Lore), in 4 of 24
  and 10 of 96 games: too few to measure. One development game shows a cost: in seed 22 Govannon
  left the Amurites' war to teach elsewhere, and they took 2 cities instead of 4 between turns 400
  and 500 (share at the end 3871 -> 1978). An expert teaches the stack he fights with while at war
  and walks to others in peace; not done. Kept (the Amurites use their hero).
- **A losing war**: off by default (above, "World spells: AI timing"; docs/AI_LOG.md).

### Round 7b (2026-10-22): military

Six behaviours from the More Naval AI comparison, each behind its own switch and described where
its area is ("City defense against rival civilizations", "Field armies", "Siege operations",
"The assault fleet"): defense weighed by rival civilizations (`RIVAL_DEFENSE`), healing
(`HEAL`), opportunistic captures (`CAPTURE`), a second operation (`SECOND_OP`), heroes and
veterans at good odds (`PRECIOUS`), the assault fleet (`FLEET`). Each was measured alone on
development seeds 1-48 (300 turns), the same binary with its switch off against everything on;
the numbers below come from the builds before the last refinements, and the full-game and fresh
runs of this round were cut short (fresh numbers for the round are those of the four rounds
together, below).

**What fired** (seeds 1-12, 300 turns, telemetry): 158 defenders trained for the rival term (445
for the rest of the quota), 349 sorties held back by the strength check; 157 wounded split off to
heal in our cities, 239 stack heals, 199 stacks walked back to heal, 337 times the old rule would
have stopped the whole stack; 12 opportunistic assault turns taking 3 cities (no enemy city was
ever found empty); 54 turns with a second operation (traced: two cities taken the same turn, seed
13); 16 strikes with a hero or veteran present, 30 of them held back; 23 fleet waits.

| behaviour | development, 300 turns (48), at turn 300 |
|---|---|
| rival defense | first version (thresholds in place of the war +1): legacy -2.6% (t -1.5), power -5.6% (t -2.4), civ cities lost +23% (t 1.7); kept (a pool of one defender per city at war, shared by war threat): legacy +0.2%, military +1.9%, civ cities lost +3% (t 0.25) |
| healing | More Naval AI's rule as is: civ cities lost +41% (t 2.7), military -6.4% (t -2.1) (docs/AI_LOG.md, "Healing only when most of the stack is hurt"); kept version: legacy -3.7% (t -1.1), research -9.7% (t -2.1), cities -5.2% (t -1.7), no single part of it the cause |
| captures | legacy +1.3% (t 2.3), cities +1.0% (t 2.5), pop +1.4% (t 2.8) |
| second operation | legacy +0.4%, civ cities lost -16% (t -1.8), civ cities captured 4.38 -> 3.92 a game (t -2.2) |
| heroes and veterans | legacy +2.5% (t 1.9), pop +3.2% (t 1.95), civ cities lost -25% (t -2.2), civ cities captured -18% (t -1.9) |
| assault fleet | 44 of 48 games identical, no effect at 300 turns; a full game traced (seed 6): futile landed assaults 23 -> 2 |

Integrating the four rounds exposed a deadlock in the fleet: with no room aboard and no transport
coming it still waited for half the force, so a port whose only transport carries one unit never
sailed. It now waits only while waiting can grow the load and otherwise ferries what it carries.

### Round 7c (2026-10-22): wars, diplomacy, councils, missionaries

Seven behaviours read from More Naval AI (Diplomacy above: peace by the forces at the front,
quiet wars end, dogpiles, the re-check before declaring, tech-trade discipline, councils,
missionaries abroad), each behind its switch and measured alone: the same binary with
`FFH_AI_<NAME>_OFF=ALL` against all on. Development: seeds 1-24 full games and 1-48 at 300 turns;
validation: fresh seeds 22201-22296 (full games, `--until-supremacy`) and 22001-22192 (300 turns;
22001-22096 for the dogpile, the discipline, the peace terms and all seven), never used to choose
anything. The development measurements ran on the build before the kept tech-trade discipline
(the same binary on both sides of each comparison). The dogpile and the tech-trade discipline are relative edges and
were also measured as one civilization with the behaviour against the rest without it
(`civ_ab.py --civ all`, seeds 1-4 and 22201-22204, 76 pairs each). Two first versions were
replaced (docs/AI_LOG.md, "Round 7c"). Legacy score and techs are per-civ means, t the paired t.

How often they fired, 96 fresh full games (telemetry): 280 of 1,160 war preparations were
dogpiles (the target's other enemies counted; 160 dogpile wars declared); 147 prepared wars
were dropped at the re-check (82 no longer takeable at parity, 63 on the power bar); 170
cash-outs were refused while our army stood at their next city and 120 quiet wars ended in peace
(against 307 cash-outs and 250 peaces wanted); tech swaps were withheld or refused for the
leader's 125% (3,010 checks, nearly all of the leader's swaps), the victory rival (814), a
wonder we were building (545), military technology at war (396) and military monopolies to
neighbours (83); one missionary went abroad.

Councils, same 96 games: the Overcouncil met in 51 games, the Undercouncil in 42; 1,362 yes
votes, 180 no, 35 abstentions, no defiance; every proposal but two passed (the head councilor
proposes only what its model of the votes says will pass), two were repeals. Resolutions passed:
forced war 91 (Overcouncil) and 39 (Undercouncil) in 30 and 23 games -- the head councilor
recruiting the council into the war it fights (the average gain of a forced-war proposal is
180: a war we are in counts 200) -- embargoes 48, forced peace 17, defensive pacts between all
members 25, open borders 11, the three mana bans 111 (Death 40, Entropy 35, Shadow 36), Liberty
42, Single Currency 46, Free Trade 46, Develop Secret Codes 35, Enlist the Nightwatch 25, Fund
Dissidents 30, Smuggling Ring 27, Gambling Ring 17; the head councilor seat 164 and 87 times.
With councils active, wars rise (below) and supremacy is rarer: a balance question for the owner,
since the councils now gang up on whoever they fight.

| switch (off -> on) | development, full games 1-24 | fresh full games 22201-22296 | fresh 300 turns 22001-22192 |
|---|---|---|---|
| all seven | legacy -4.0%/-4.8%/-4.6% at 300/400/500 (t -3.0/-2.9/-2.0), techs -4.4% at 300; wars +37% (t 3.6), captures +23% (with the first tech-trade discipline) | legacy +0.9%/+2.3%/+1.3% at 300/400/500 (t 1.2/2.0/1.0), techs +3.9% at 500 (t 2.1); wars +15% (t 2.2), captures -2%; supremacy 50 -> 52, cultural 35 -> 36, conquest 4 -> 2, domination 2 -> 1, time 5 -> 5 | 96 games: legacy +0.1%/+0.2% at 200/300 (\|t\| < 0.5); wars -13% (t -3.3), captures -3% |
| `PEACE_FORCES` | legacy -0.5%/-1.9%/-1.3% (t -1.8/-1.9/-1.1); wars -8%, captures +3% | legacy +0.4%/+1.0%/-0.6% (t 1.5/1.1/-0.6), techs +0.5% at 300 (t 2.5); wars -4%, captures -4% (t -1.3); supremacy 58 -> 52, cultural 29 -> 36 | 96 games: legacy -0.5% at 300 (t -1.9); wars -5% (t -2.1), captures +1% |
| `QUIET_PEACE` | legacy -0.1%/-1.1%/-3.2% (t -1.4/-1.3/-2.2); wars +4%, captures +5% | legacy +0.4%/-0.1%/-1.2% (t 1.8/-0.3/-1.6), techs -1.5% at 500 (t -1.5); wars +3%, captures -2% | (not run: 45 of 48 development games identical at turn 300) |
| `DOGPILE` | legacy -0.6%/-1.0%/+0.4% (\|t\| < 1), techs +3.2% at 500 (t 1.8); wars +20% (t 1.8), captures +3% | legacy -0.3%/+0.2%/-0.8% (\|t\| < 1); wars +13% (t 2.3), captures +4% (t 1.1); decided 13 turns later (t 2.2), supremacy 57 -> 52 | 96 games (81 identical): legacy -0.1% (t -0.2); wars +6% (t 2.3), captures +2% |
| `TECH_DISCIPLINE` | first version: legacy -3.7% at 300 (t -2.7), techs -4.5% (t -3.0) (AI_LOG) | legacy -0.1%/-0.4%/-0.4% (\|t\| < 1), techs -1.4% at 400 (t -2.3), +1.0% at 500; wars +10% (t 1.8); decided 11 turns later (t 1.8) | 96 games: legacy -0.1%/-0.3% at 200/300 (t -1.6/-1.6), techs -0.4% at 300 (t -2.0) |
| `WAR_RECHECK` | legacy -0.7%/+3.4%/+1.0% (t -0.5/1.5/0.4), techs +5.7% at 400 (t 1.6); wars +3% | legacy +0.5%/+0.8%/+0.7% (t 1.3/1.1/1.2), techs +2.0% at 500 (t 1.6); wars -19% (t -3.2), captures -11% (t -2.9; a city per war 1.11 -> 1.21); decided 15 turns sooner (t -1.7), time limit 8 -> 5 | 192 games: legacy +0.5% at 300 (t 1.2); wars -15% (t -5.5), captures -6% (t -2.2) |
| `COUNCIL` | legacy -0.9% at 400 (t -1.6), +0.1% at 500; wars +31% (t 3.6); supremacy 15 -> 10 of 24 | legacy +0.0%/+0.1%/+0.9% (\|t\| <= 1); wars +14% (t 3.3), captures -1%; supremacy 58 -> 52, cultural 31 -> 36 | (inert before turn 300) |
| `MISSIONARY_ABROAD` | 23 of 24 games identical | 1 missionary abroad in 96 games | -- |

One civilization with the behaviour against the rest without it (76 pairs each):

| | seeds 1-4 | fresh seeds 22201-22204 |
|---|---|---|
| `DOGPILE` | wins 15.8% -> 17.1% (1 / 0), share@end +22 (t 0.6) | wins 11.8% -> 11.8% (0 / 0), share@end -2 (t -0.1); 68 of 76 games identical |
| `TECH_DISCIPLINE` (kept version) | wins 18.4% -> 15.8% (0 / 2), share@end -77 (t -1.2) | wins 11.8% -> 10.5% (0 / 1), share@end -2 (t -0.1), legacy@end -30 (t -0.9) |

What the round shows. The bundle is neutral to slightly positive for the world on fresh seeds
(legacy +2.3% at turn 400, techs +3.9% at turn 500) and makes the full game more warlike (wars
+15%; before turn 300, when the councils have not met, 13% fewer): the councils' forced wars and
the dogpiles add wars, the re-check removes the ones that would not take a city. The first tech-trade discipline cost the whole world 4-5% of its technologies by
turn 300 and the civ using it its games; the kept version is flat for the world, and for the
civ using it 3 discordant games went to the base (p 0.25 over both sets), share at the end flat
on fresh seeds: a small, unproven cost of not feeding the runaway leader. Quiet wars ending costs a
little late (legacy at turn 500 -3.2%, t -2.2, development; -1.2%, t -1.6, fresh; Known gaps).
The re-check makes wars fewer and more decisive (a city per war 1.11 -> 1.21) and games end sooner. The peace terms
weigh the front without a measurable effect on the economy; they shift outcomes from supremacy
toward culture (58 -> 52 supremacy). Missionaries abroad almost never fire (shrines come late,
open borders are rare by then, a building outscores a gold a turn); the councils, inert before,
now meet in about half the games and pass nearly everything their head councilor proposes.

### Round 7d (2026-10-22): production and finance

Four behaviours from the More Naval AI comparison, each behind its own switch
(`crates/ffh-ai/src/switches.rs`; `FFH_AI_<NAME>_OFF=ALL` turns one off) and measured alone: the
same binary with all four on against it with that one off, development seeds 1-48 at 300 turns
(KEEP_UNITS on 1-96) and 1-24 full games (`--until-supremacy`), then fresh seeds used for nothing
else: 300 turns from 23001 (192 games for KEEP_UNITS, 96 for the others) and full games from
23201 (96 games, 48 for TOP_CITIES). Percentages are the change from switching the behaviour on;
t is the paired t over seeds (shown for the larger ones).

- **KEEP_UNITS** (Finance, "Unit support"): More Naval AI's disband rule, brought back by the
  owner's decision after it was reverted the same day, and an interior city that holds the
  barbarians it sees no longer trains another defender for them once units cost gold. The rule
  alone kept 5% more military at turn 200 and cost 3.9% of the research there; the build-side
  variants tried for that cost, and why the others were dropped, are in docs/AI_LOG.md ("More
  Naval AI's disband rule", point 4).
- **TOP_CITIES** (Cities, items 8 and 10): heroes only from the top third of our cities by
  production, a world wonder outside it only when quick.
- **WONDER_SLOT** (Cities, item 8; Citizens): the quick-wonder slot and the production emphasis
  on a top city's final push.
- **TROUBLE_REBUILD** (Finance): long builds give way to the economy building a city needs while
  the empire cannot research at its target share.

How often they fired (seeds 1-16, 300 turns, `FFH_TELEMETRY`, all four on against all four off):
military units disbanded 859 -> 258 (and 22 idle workers), defenders trained for the quota
1249 -> 1006 and second defenders 826 -> 552, while defenders trained for an overwhelmed garrison
rose 309 -> 467; player-turns with unit support above a tenth of the commerce and research below
target 849 -> 1504; 71 wonder-slot picks and world wonders built 51 -> 71; hero picks 47 -> 39;
344 long builds switched to an economy building in financial trouble (seed 3: Markets, Elder
Councils and Courthouses in place of Archery Ranges, Warrens, Granaries and army units).

Development seeds (KEEP_UNITS on 1-96; the others 1-48; full games 1-24). These were measured with
the production emphasis on every wonder; the emphasis was then cut to a top city's final push
(below), and the fresh seeds measure the final code.

| at turn 200 / 300 | KEEP_UNITS | TOP_CITIES | WONDER_SLOT | TROUBLE_REBUILD |
|---|---|---|---|---|
| legacy score | -0.9% (t -1.2) / -1.1% | -0.8% / +0.2% | -0.6% (t -2.6) / +1.1% | +0.5% / +0.4% |
| techs | -0.9% / -1.4% | -0.9% / -0.3% | -0.3% / +0.2% | +0.2% / +0.1% |
| research | +0.7% / -1.7% | -1.2% / -2.7% | -0.7% / -4.3% (t -1.5) | +0.3% / -2.2% |
| world wonders | | +3.3% / -2.0% | +14.8% / +45.1% (t 5.0) | |
| military / unit support | -1.0% / +1.6%; -1.0% / +0.9% | | -2.1% / -1.7% | -0.4% / 0.0% |
| full games, turn 300 / 400 | legacy -0.6% / -1.8%, research -4.3% / -5.2% | heroes -11% / -12%, culture -10% / -17% (\|t\| < 1.5) | wonders +37% / +26% (t 2.8 / 4.7), research -9.4% (t -2.5) / -5.2% | legacy +1.1% / +0.8%, techs +1.9% / +2.8% |
| full games, outcomes | cultural 10 -> 8, supremacy 12 -> 14 of 24; decided 9 turns earlier | cultural 5 -> 8; decided 42 turns later (t 1.7) | cultural 10 -> 8 | cultural 12 -> 8; decided 15 turns earlier |

On the code before KEEP_UNITS' build side (round 7d's first binary, seeds 1-48),
TROUBLE_REBUILD had measured research +4.1% (t 1.6), slider +5.4% (t 2.3), gold +11% (t 2.3) at
turn 300; on the final base the slider was -4.2% (t -1.7). The two disagree within noise.

**The production emphasis.** As More Naval AI does it, on every world wonder for the whole build,
it cost growth and commerce (seeds 1-48: population -1.3% (t -2.6) and commerce -1.3% (t -2.4) at
turn 200, research -4.3% at turn 300) for few hammers: the slot without the emphasis built as
many wonders (+43%) for population -0.1%, commerce -0.2%, research -1.4%. Only for a top city's
final push (the wonder done within the slot's horizon) it built the most (+46% at turn 300; full
games +48% at turn 300, t 3.9) with research -3.9% / -3.6% at turn 300 (300-turn / full games),
against -9.4% for the emphasis on every wonder in full games. The research the slot still costs
is the hammers that went into wonders instead of libraries (buildings -1.0% to -1.7%).

Fresh seeds, the final code:

| 300-turn games, at turn 200 / 300 | KEEP_UNITS | TOP_CITIES | WONDER_SLOT | TROUBLE_REBUILD |
|---|---|---|---|---|
| legacy score | -0.5% / +0.4% | +0.7% (t 1.9) / +1.1% | +0.4% (t 1.7) / +0.8% | +0.1% / +1.0% |
| techs | -0.4% / +0.7% | +1.0% (t 1.9) / +0.6% | +0.2% / +0.5% | +0.2% / +1.0% |
| research | +0.6% / +1.8% | +2.9% (t 1.7) / -0.4% | -0.2% / +1.3% | +0.1% / +3.0% (t 1.5) |
| world wonders | | -15.4% (t -2.1) / -3.8% | +10.0% / +47.8% (t 8.9) | -0.3% / -0.1% |
| military | +0.4% / +0.2% | +0.7% / +3.8% (t 2.1) | -0.5% / +1.4% | +0.8% / +2.6% (t 1.7) |
| cities | -0.7% / -0.2% | -0.4% / +1.1% | +0.2% / +1.1% | -0.1% / +1.7% (t 2.1) |

| full games, at turn 200 / 300 / 400 | KEEP_UNITS | TOP_CITIES | WONDER_SLOT | TROUBLE_REBUILD |
|---|---|---|---|---|
| legacy score | +0.3% / +0.7% / +1.9% | -0.7% / -0.4% / -0.2% | -0.3% / -0.3% / -0.6% | -0.5% / +0.2% / +1.3% |
| techs | +0.6% / +1.3% / +1.4% | -0.5% / -2.3% / -1.7% | -0.2% / +0.1% / +3.0% (t 1.8) | -0.9% (t -1.9) / +1.1% / +0.4% |
| research | +4.1% (t 1.7) / +2.4% / -1.2% | -1.3% / +0.9% / -3.8% | -1.7% (t -2.2) / -1.8% / -4.2% | -0.8% / -0.6% / +4.0% |
| world wonders | | -39% (t -3.4) / +8% / -5% | +4% / +36% (t 6.2) / +24% (t 6.8) | |
| other | military -1.4% / +0.5% / +6.9% (t 1.9) | heroes 0 / +0.5% / +12.6% | buildings -1.3% / -2.3% (t -2.1) / -7.3% (t -4.4); cities -4.2% at turn 400 (t -3.2) | gold +2% / +7% (t 1.7) / +8% |
| outcomes (off -> on) | cultural 34 -> 31, supremacy 54 -> 53, time limit 6 -> 10; decided 8 turns later | cultural 15 -> 15, supremacy 29 -> 29; decided 23 turns later | cultural 27 -> 31, supremacy 58 -> 53; decided 25 turns later (t 2.1) | cultural 26 -> 31, supremacy 55 -> 53, conquest 5 -> 2; decided 24 turns later (t 1.6) |

What the four cost, from the games:

- **KEEP_UNITS** no longer costs research where the rule alone did (turn 200: +4.1% in full games
  instead of -3.9%). Its cost is late: research -5.7% at turn 500 (t -1.3, the 40 games still
  running), slider -7.8% (t -1.8), following the wars the kept armies start (civs at war at turn
  400 +50%, t 2.1; military +6.9%, unit support +8.6%); more civ cities change hands (+11%) and
  more fall to the barbarians (+20%), and 4 more games reach the time limit. docs/AI_LOG.md ("More
  Naval AI's disband rule", point 4) has the variants tried and where the lever is (the war gate,
  peace terms, a garrison term for rival civilizations).
- **WONDER_SLOT**'s research cost in the development full games (-9.4% at turn 300, t -2.5) was the
  emphasis on every wonder, now cut to a top city's final push; on fresh seeds research is -1.8% at
  turn 300 and -4.2% at turn 400 (\|t\| < 1.3) for a third more wonders, the hammers going into
  wonders instead of buildings (-7.3% at turn 400, t -4.4) and, late, cities (-4.2% at turn 400,
  t -3.2; not traced). Cultural victories 27 -> 31 of 96.
- **TOP_CITIES** moves wonders from slow cities to fast ones: fewer early (-15% at turn 200 in
  300-turn games, -39% in full games) as the slow cities stop starting them, as many by turn 300;
  heroes were not fewer on fresh seeds (development full games: -8% to -12%, \|t\| < 1.5).
- **TROUBLE_REBUILD** is cheap and mildly positive at turn 300 (research +3.0%, cities +1.7%);
  in full games gold +7-8% and five more cultural victories, flat otherwise.

All four delay the decision by 8-25 turns (supremacy to culture). Not measured together against
the AI before them.

### Round 6 (2026-10-21): great people, explorers

Six fixes for play a good player would not make, found by tracing seeds 1-18; two kept, the rest
reverted (settlers under a held threat, allied barbarians, worker demand and stuck workers, and
after review the 20-turn scrapping rule and garrison quotas from lasting threats and from a
per-city record of the threats seen:
docs/AI_LOG.md, "Low-hanging fixes"). Each was measured alone against the same binary with it
off (seeds 1-48, 300 turns; the great people also in full games, seeds 1-24):

- **Great people** (`units::great_person_build`): before, every great person that could
  lightbulbed, and no AI ever built a shrine (0 in 16 games, 28 holy cities at turn 300; in three
  games to turn 520, 10 of 13 Great Prophets were born to a civ holding 1-3 holy cities). Now 65
  shrines in 24 full games; development: research +3% and culture +5% from turn 300, power +8%
  at turn 500 (t 2.1), techs -0.6 to -1.3% (|t| < 1). Engineers rushed a wonder 3 times of 10 in
  a traced game (the others found none in progress).
- **Explorers** (`units::explore`, `safe_step`): 10-21 explorers a 300-turn game were trained
  and nearly as many scouts killed, mostly by animals a few turns out; an explorer with nothing
  in reach turned itself into an army unit and production trained another. Seeds 1-6, 150
  turns: scouts trained 87 -> 65, killed 94 -> 82. Development: legacy +4.1% at turn 200 (t 1.8),
  techs +5.0% (t 2.3), +2.7% at turn 300 (t 1.0).

With the 20-turn scrapping rule (since removed), the three together against the same binary
with them off:

| | 300 turns, seeds 10001-10096 (96 games) | full games, seeds 10101-10148 (48) |
|---|---|---|
| legacy score | -0.7% at turn 200, -1.1% at turn 300 (t -0.5) | -3.7% at turn 200 (t -1.3), +0.2% at 300, +2.9% at 400, +8.1% at 500 (t 1.6) |
| techs | -0.5%, -2.0% (t -0.8) | -2.1% at 200, +3.7% at 400, +12.1% at 500 (t 1.9) |
| research / production | -4.3% / -2.6% at turn 200 (t -1.1 / -1.0); +0.6% / -0.2% at 300 | research +8.5% at turn 300 (t 1.6); production -5.7% at 400 (t -1.0) |
| power | -0.3% at turn 300 | -7.1% at turn 200 (t -2.0), +7.2% at 400 (t 1.0) |
| outcomes | | supremacy 22 -> 30, cultural 26 -> 18; decided 38 turns earlier (t -1.4); civ cities captured -23% (t -1.7) |

The two alone against master, on fresh seeds again:

| | 300 turns, seeds 11001-11096 (96 games) | full games, seeds 11101-11148 (48) |
|---|---|---|
| legacy score | -1.2%, -1.3%, -1.8% at turns 100/200/300 (\|t\| < 1.5) | +3.4%, +5.5%, +6.8% at turns 200/300/400 (t 1.3-2.0); -4.1% at 500 (t -1.3, 18 games) |
| techs / research | -1.9% / -1.7% at turn 200, -1.2% / -2.5% at 300 | research +13.8% at turn 200 (t 2.2); techs +9.6% at 400 (t 2.4); research -12.4% at 500 (t -2.1) |
| power / military | -2.6% / -3.1% at turn 300 (t -0.9 / -1.2) | power +15.1% at turn 400 (t 2.9), military +11% at 300-400 (t 2.1-2.5) |
| outcomes | | supremacy 26 -> 21, cultural 22 -> 27; decided 15 turns later (t 0.6) |

Neutral: the 300-turn games are flat, the full games lean positive to turn 400 and negative at
turn 500 (only the 18 games still undecided), and the two sets disagree at turns 200-300 within
noise. Kept as play that is plainly right (a holy city's shrine, an engineer's hammers in a
wonder, a scout that does not walk into the animals it has just seen), not as a measured gain.

### Round 4 (2026-10-18): event choice, Conquest, settler, hammers, worker flee, transport

Six changes from a diagnosis of the whole AI (one finder per dimension, each candidate re-checked
by a skeptic, every merge verified on reserved seeds against the tip it went on), measured together
against the AI before them on seeds none of the work used:

| | 300 turns, seeds 1101-1244 (144 games) | full games, seeds 1301-1332 (32) |
|---|---|---|
| legacy score | +8.0% (t 4.6) | +9.0% at turn 300 (t 2.4), +1.8% at turn 450 |
| techs / research | +5.6% (t 3.0) / +7.5% (t 2.6) | +6.5% / +8.5% at turn 300; research -10.5% at turn 450 (t -1.8) |
| population / production | +14.6% (t 7.2) / +11.2% (t 5.3) | population +14.2% at turn 300 (t 3.5) |
| cities / land / power | +4.2% / +3.8% / +5.5% (t 2.3-2.6) | power +14.7% at turn 450 (t 1.9) |
| civs eliminated; civ cities captured | -26% (t -1.9); -16.5% (t -2.1) | captures +26% (t 1.2) |
| outcome | | supremacy 22 -> 17, cultural 9 -> 9, last standing 1 -> 0, time limit 0 -> 6 |

The cost is decisiveness: 6 of 32 full games now reach the time limit, each a world of two or three
near-equal powers (the leader 34-51% of the world but only 1.04-1.32x the runner-up). No single
change causes it; leaving one out of the tip (same 32 games) gives time-limit games: without event
choice 4, without Conquest 3 (and legacy -4.0% at turn 300, t -5.2), without the settler fix 6,
without the hammers 6, without worker flee 3, without transport 5. It is the general effect of
civs that grow evenly meeting a war gate that wants a clear power edge (see "War conversion vs.
decisive wars" under Known gaps) and a cultural pursuit reserved for a clear front-runner. Endgame
play between equals -- a long war of attrition, a coalition against the leader, or a culture race
when no one is a front-runner -- is the next strategic gap.

### Round 3b: goal-directed research + victory pursuit together

Re-measured on fresh seeds (601-648 at 300 turns, 601-624 at full 690-turn games with
`--until-supremacy`) against master, both verified to survive and to be synergistic, so both were
merged:
- **beelines-fixed** alone (601-648, 300 turns): techs 22.1 -> 30.3, research 83.7 -> 147.9,
  legacy score 876 -> 1115, cities 6.9 -> 7.6, civs eliminated 16 -> 8; CPU flat.
- **victory-pursuit** alone (601-624, full games): actual cultural victories 1/24 -> 10/24, games
  decided ~31 turns earlier, at a late cost (research -17% at t500, legacy -2% at t690); early
  game (turn 300) unchanged.
- **Together** (601-624, full games): cultural victories **13/24**, decided earliest (avg 509 vs
  master 562, victory-pursuit 531), and the research victory-pursuit spent on the culture slider
  is restored by beelines (research at t500 251 vs victory-pursuit's 204, master's 245; legacy at
  t690 3073 vs 2907). Leave-one-out (cultural victories per 24 full games): master 1, beelines
  alone 8 (its stronger economy reaches the culture threshold by itself), victory-pursuit alone
  10, together 13 -- so beelines adds +3 over victory-pursuit alone and the planner adds +5 over
  beelines alone; each contributes. The goal-directed economy reaches the (achievable)
  cultural victory faster, so the two reinforce rather than fight. The combined research now
  weighs the plan's goal_bonus against the victory goal-tech bonus, so the AI no longer always
  beelines a single expensive victory tech (e.g. a rare Tower run). (Since 2026-12-14 a civilization
  preparing a lifeboat researches only that lifeboat's path: "Victory pursuit".)

## The grand plan (`grand_plan.rs`)

Everything else in the AI decides by the board of the turn. The grand plan is what a civilization
remembers from turn to turn (`Player::grand_plan`, saved; a human and a vassal have none): how it
means to win, its **route**, and what it does about it for the next few dozen turns, its **step**.
`review` runs once a turn, before `empire::manage`. Switch: `GRAND_PLAN`. Turn counts below are at
Quick and scale with the speed.

**Routes**, scored every 5 turns, kept at least 20 and left only for one that is 15 points better:

| Route | Who, score | What follows |
|---|---|---|
| `Domination` | conquerors 38, others 10; + power over the mean; +40 when it is within reach before the counter is at 100; -40 when the counter is nearly there | its spikes want every city, and it takes no rest between them; the victory planner prefers it |
| `BuildLifeboat` | 40 to 70 by how early `victory::prep_races` has one ready, +15 once begun | the planner starts at three quarters of its start turn and prefers it |
| `SeizeLifeboat` | everyone, 30 to 45 by power | from 40 turns before the counter reaches 100 the army target is half again as large and research goes to the best attacker in reach |
| `Doom` | 100 for those who win only the demonic way; an evil civilization with the Ashen Veil in reach 38, less for power, +8 with the Veil as its state religion | the Ashen Veil, then Hyborem's Contract; the demonic side spares each other |
| `HoldBack`, `Outlast` | 75: the Elohim, and the highest score beside them, when `counter_at_limit` is under 100 | no lifeboat of their own (+20 each), no religion that raises the counter, peace with each other; the Elohim repeat their Hallowing |

With the counter switched off (`GAMEOPTION_NO_GLOBAL_COUNTER`) Armageddon never comes: nobody takes
`SeizeLifeboat`, `Doom`, or `BuildLifeboat`, the demonic side has the other routes too and no
partners in doom, `counter_at_limit` is the counter as it stands, and no religion is shunned for it.

**Religion.** What a religion gives its followers, and the leader's liking for it, are counted by
"The state religion"; the route adds its part (`faith_bias`, 100 points, a leader's strongest
liking). `Doom` is only had through the Ashen Veil, so it wants the Veil, researches the tech that
founds it, then, if it is not on the demonic side yet, the Infernal Pact while Hyborem's Contract, which
needs it, is untaken. `HoldBack` and
`Outlast` shun a religion that raises the counter. No plan goes to war for a holy city.

**Steps**: `Survive` while a war is being lost (peace first), `Secure` with a lifeboat to hold (no
wars of expansion), `Expand` while there is good land (the smallest army), `BuildUp`, and `Spike`.

**A spike** is a war with a named victim, attacker, date and number of cities. `choose_spike` looks
at every neighbour in reach and every attacker we train now, or a fifth stronger and at most 25
turns of research away: the turns to research it and mass the war's army with three quarters of
the hammers (45 at most), the best city defender the victim can have *by then* at its own research,
and both powers on that day. It then goes through three phases: research of the attacker
(`techs`), the preparation of any war (`strike_target`; `diplomacy::manage` declares it, once half
the army is of the attacker's class: `mustered`), and the war. It ends with its cities taken (on to
the rest at twice their strength), the victim gone, our edge gone (`edge_gone`: under 80%, and under two
thirds of the leader's bar for beginning a war), no city in 30
turns (each taken adds 15), or 15 turns late; then peace and 12 turns of rest. A victim that capitulates to us
counts as won (`our_vassal`, its goal met), and one that somebody else has before our war starts
(`their_vassal`, `target_dead`) costs no rest: the army has not fought.

**No spike on a rival's victim** (`beaten_by`): a beaten civilization goes to the enemy that did it
the most damage. So neither `choose_spike` nor the territory rule starts on one that a rival is at war
with at twice its power, unless our power (for a spike, on the day its army stands) is half again the
rival's. It is asked only when the victim is chosen: by the time our own army stands it says nothing
about who gets the victim (docs/AI_LOG.md, "No spike on a rival's victim"). A war of expansion
that the territory rule starts becomes a spike with the best attacker we have (`adopt`), so every
such war has an end. Traces: `route:`, `step:`, `spike`; telemetry: the `plan` decisions and the
`route` and `step` intents.

The edge of a war under way is measured as the gate that began it measured it (`diplomacy::war_edge`,
2026-12-27): our power with that of the victim's other enemies, against the victim, its bloc, and the
pact partners that joined. Before, a dogpile was judged by our power alone, and an eager leader's war,
begun at 85, ended at 80: 12 of 25 such endings came within 3 turns of the declaration.

### Orders from outside

Somebody else can choose the plan and leave the turns to the AI: a script, or a language model
(`tools/llm-plan.mjs`). `ffh-play`'s `set_plan` orders the route, the step, or both
(`GrandPlan::order`), and `autoplay` plays by them; the `plan` query shows the plan, what is ordered,
and what can be. The rest stays the AI's: research, production and the campaign follow the plan as
they follow its own.

- An ordered **route** is not reviewed. It must be open when it is ordered; it ends if the
  civilization can no longer win that way (`route_closed`).
- An ordered **`build_up`, `expand` or `secure`** stays. The civilization starts no war of expansion
  and no raid war, and drops one it was preparing. It still defends itself, and the wars the victory
  plan and the Armageddon ending call for are still the AI's. While it is losing a war it survives
  first, then goes back to the order.
- An ordered **`spike`** is a war on `target` with `unit` for `goal` cities, prepared within `turns`
  of the first order (the same order given again does not begin its time again).
  Our own bars for beginning a war (`still_a_target`), our doubts during it (`edge_gone`) and a
  partner's claim do not stop it. The AI still declares only with an army together, and one war at
  a time. It makes no peace with `target`, in a raid war either, sought or offered, unless it is
  losing the war.
- A spike ends by itself, and the AI plans again. `GrandPlan::order_ended` keeps the turn and why:
  `goal`, `our_vassal`, `their_vassal`, `target_dead`, `peace`, `war_time_up`, `never_ready`,
  `no_war` (it can no longer be declared), `no_army`, `unreachable`, `ending` (Armageddon calls for
  another war), `losing`. Becoming a vassal ends every order (`vassal`): a
  vassal is offered no choices, and only empty orders are taken.

- An ordered **garrison** (`garrison: [{city, units}]`, 1 to 10) is a floor of soldiers that stay in
  a city besides its own guards, under any step, a war's too. The city trains them when it lacks them
  (`ordered_garrison`; after its first worker), whether or not the upkeep suits; they are not spare for another
  city, do not leave as a settler's escort or attack out of the city, and are the last to be disbanded. An army in the city
  does not count. A city left out of the next orders, or lost, goes back to the AI's own quota.

The `plan` query also gives whoever orders the numbers to judge by (`situation.rs`): the chance to
lose each city within 10 turns (`oracle::city_threat`), our strength against each rival's defence
(`diplomacy::war_edge`), and the chance that our whole army takes each of its nearest cities
(`invasion::take`). They are the AI's own estimates with the AI's own sight, which goes through the fog
("Fog of war"): more than the human's screen shows.

No AI player gets orders by itself, so games without `set_plan` play as before.

`node tools/llm-plan.mjs --bin target/release/ffh-play --seed 3 --turns 100 --model MODEL` plays the
loop: the `text` and `plan` queries and everything logged since the last question to the model, its answer to `set_plan`, five turns of `autoplay`.
`--llm-cmd` asks any other program, `--no-llm` is the control (plain ffh-ai in the same seat), and
`--log` keeps every answer. A refused answer is asked for once more with the reason.

## Victory pursuit (`victory.rs`)

**Status, 2026-12-14.** The planner prepares a lifeboat of the civilization's own (the owner's
request, 2026-12-14: "pursue relevant victories when opportunistically viable", and measure how
often a civilization tries and how often a try succeeds). The victories it once pursued are
gone from the rules: the Tower's and the Altar's on 2026-12-06, the cultural one on 2026-12-13
(docs/ARMAGEDDON_ENDING.md). What is left to win by is a lifeboat held when the timer runs out,
so the three old pursuits became three ways to have one: the Tower of Mastery and the final
Altar (lifeboat wonders) and the most cultured city at the counter's 100. Domination and
conquest are estimated as before. Tests: `crates/ffh-ai/tests/lifeboat_prep.rs`,
`crates/ffh-ai/tests/victory.rs`. The tables at the end of this section are of the 690-turn
game and its cultural victory, kept as history.

**Who prepares** (`can_prepare`): a civilization that can win by holding a lifeboat (not the
demonic side alone, not a vassal), in a game whose counter can rise, whose team has no lifeboat
site yet (one is enough: every further one is another city the others come for).

**By when.** The counter reaches 100 in about a third of the doom clock's turns
(`turns_to_100_likely`: 24 Quick games, every twentieth turn from 140 to 220, the turns it really
took were 0.26 to 0.36 of the clock's at the median, 0.08 to 0.25 at the tenth percentile; from
turn 60 to 100, 0.44 to 0.49; the same on 23 seeds not used to choose it). It was half until 2026-12-22, while the clock ran twice as fast. A
lifeboat wonder may be finished during the timer too, so it has those turns and the timer's,
less 5 (`prep_turns`, `PREP_MARGIN`); the most cultured city is locked at 100.

**Estimates** (pure functions of the game state, nothing cached):
- *Tower of Mastery* (`tower_state`, `tower_eta`): two of the Towers of Alteration, Divination,
  Necromancy and the Elements (800 hammers each, two of a tower's four spheres, Divination
  three; the rules of 2026-12-14) and the Tower of Mastery (1200, Arcane Lore). Of the lesser
  towers we lack, the plan takes the nearest (`tower_state`): first those whose spheres we have
  or have a deposit for, then one a city has put hammers into, then the least research, then
  the fewest hammers. The estimate is the research of the missing techs, each at its own rate
  (`research_turns`: a technology other civilizations know is researched up to three times
  faster, and read off the technology being researched the rate and the plan swung with it),
  the two lesser towers built meanwhile in the two best cities, then the Tower of Mastery in one
  city (`wonder_city`: the one that has put the most into it, else the best) at two thirds of
  its production of today (`WONDER_RATE`: at the best city's full production the estimate was 1.5
  to 2.3 times too short in the four builds followed, the muster pool's 30% and the production
  lost after 100). A lacking sphere comes from a deposit of ours whose mana does not count yet
  (`mana::waiting_deposits`): its technology joins the research. Out of reach while one of the
  two towers lacks a sphere no deposit of ours can give (the AI does not trade for mana).
- *Altar of the Luonnotar* (`altar_eta`): only once the Consecrated altar stands, the final
  altar's research (Righteousness) and its 1200 hammers in the altar's city, as for the Tower.
  The two stages before are Great Prophets' work (`altar_work`, below).
- *Culture* (`culture_bid`): a city of ours that is Influential and a tenth above the best
  city of any other team that can win by it when the counter reaches 100, each at its rate of today, with all we
  can do: production turned to culture (not in a governed city, whose governor chooses its
  builds) and the culture slider at 40%, both from the turn Drama is known. The bid is the least
  effort that is enough in three quarters of the turns -- none, building, the slider at 20 or
  40% -- else everything, against the rivals' rates of today. But a bid is made only above what a
  rival that may bid too (Drama known, `can_prepare`) reaches with its own slider at 40%, no margin
  asked: at today's rates alone two bidders took turns, each giving up as the other raised its
  slider and coming back as it eased. The estimate moves with the slider itself, so a bid under way (the slider
  set, or a city turning production to culture) is kept down to four fifths of the mark and eases its
  slider only when the lesser effort is a tenth above it. It is due when we count on the counter
  reaching 100 (`turns_to_100_likely`), but compared with the other goals by the doom clock's whole
  count (`order_eta`), so that it does not take the plan from a Tower that stands a little later.
- *Domination*: land at 78% - 2 per civ team ever alive (66% with 6 civs) and people 25 points
  above the runner-up's share; once we hold half the land needed, the cities still to take at
  30 turns each; off once the counter is at 100. *Conquest*: when our power is twice all the
  rivals' together, their cities at 30 turns each.

**Plan** (`plan`, `plan_ours`): from turn 200 of 690 (scaled to the game's length: 136 at Quick;
from half of it when the team holds 1.5x the next team's share of the world) the nearest of:
domination or conquest within the turns left; the Tower or the final Altar when its estimate
fits the turns it has; the culture lifeboat when there is a bid. A Tower begun (a technology of
its path is being researched, a city has put hammers into a tower we lack, or the lesser towers it
needs all stand: `tower_begun`) is kept while its estimate is within half again the turns it has: the estimate swings by a third
with the research slider and the cities' production, and without this the plan came and went
with it. A *rival* is another civ whose domination or conquest is within 60 turns and nearer
than our goal; nobody is a rival for preparing a lifeboat (from 100 on a lifeboat's holder is,
`ending.rs`).

**Pursuit** (each hook tagged `victory-pursuit`):
- research (`research::choose`): while a lifeboat is being prepared, only its path -- the
  towers' techs with their mana's, Righteousness, Drama -- the cheapest first; nothing else but
  a defender for cities in danger (`defense_goal`). As a bonus on the goal's techs (double plus
  4000, as for a victory before) a civilization with the Tower for its goal researched six other
  techs between two of the Tower's;
- production (`victory::production`, after the garrison, the first army and the workers; before
  expansion when the goal is 30 turns away, and for the Tower and the Altar once the timer
  runs): the plan's two lesser towers in the best cities, the Tower of Mastery in its one city; the final
  altar where the Consecrated altar stands; for a culture bid that needs building, culture
  buildings and wonders by culture per turn of production in the bid's city, else
  `PROCESS_CULTURE`. A city building a lifeboat wonder emphasizes production for the whole
  build (`production::wonder_emphasis`; a governed city keeps its role's emphasis) and is
  hurried with gold or a citizen where the civics allow it (`empire::hurry`);
- Great Prophets (`units::great_person`, `victory::altar_work`): the next Altar stage comes
  before anything else a prophet can do -- the Altar in the capital (with no way there, in the
  next best city by production he has a way to), the Consecrated altar (needs Priesthood) where the Altar stands;
- culture slider (`empire::sliders`): the bid's, once Drama allows one, lowered in steps only
  when the treasury runs short. The finance logic reads research and culture together
  (`economy::spend_pct`);
- a Great Bard (great work, 4000 culture) goes to the bid's city;
- defense (`victory::guard`): a city with a lifeboat wonder keeps two more defenders before
  100 (three after, `ending::guard`); once the goal is within 53 turns at Quick (the others
  will come for it), the bid's city, the cities with or building a tower and the Altar's keep
  two more;
- wars (`diplomacy::victory_war`): against a rival about to win by domination or conquest
  (defensive power below 1.5x ours, reachable over land within 20 plots with a way there, a city we can take),
  and for a domination or conquest goal of our own against the weakest civ we can reach; these
  wars end only when lost (or after 80 turns).

**Measured** (2026-12-14; 24 Quick games of six civilizations, seeds 1-24, `ffh stats --seed N
--civs 6 --turns 268 --every 5 --detail`; 144 civilizations that started a game; a try is the
goal at a snapshot, for the Altar a prophet's first stage). The counter reached 100 on turns
150 to 170 and every game ran the timer out, to turn 212-237.

| | tried | succeeded, of those | held at the end |
|---|---|---|---|
| Tower of Mastery | 11 (8%), in 7 games | 5 built (45%), turns 160-210 | 5 of 5 |
| Altar of the Luonnotar | 20 first stages (14%), in 16 games | 4 second stages, 0 final altars | -- |
| culture lifeboat | 5 (3%), in 5 games | 2 the most cultured city at 100 (40%) | 2 of 2 |

Seven civilizations in six games made a lifeboat of their own, all seven held it when the timer
ran out, and the mortals won 8 of the 24 games (3 of 24 with the planner silent, same rules and
seeds; 4 of 24 before the rules of 2026-12-13). CPU per turn 57.7 ms against 56.7. Played again
on master with the day's other AI changes merged (the raid walk's tag, the war-strength count):
the Tower tried by 10 and built by 4, the Altar's stages 19, 4 and 0, the culture lifeboat 5
and 2, six lifeboats made and all held, the mortals winning 9 of 24.

**Under the tower rules of 2026-12-14** (any two lesser towers for the Tower of Mastery, 800
hammers each, two of a tower's four spheres, three for Divination; same 24 games, against the
run on master just above): the Tower tried by 8 (it was 10) and built by 1 (it was 4: the
Balseraphs of seed 13, at turn 175, held to the end); the Altar's stages 19, 3 and 0; the
culture lifeboat 4 and 2; three lifeboats made and all held; the mortals won 8 of 24. The two
towers' spheres are in reach (held, or a deposit of ours waiting for its technology) for as many
civilizations as the four towers' one sphere each was: 20% at turn 125 against 18%. What fell is
the lesser towers themselves: 2 civilizations built the Tower of the Elements (25 before, most
of them unprompted, for its Strong elementals at 201 Quick hammers), 1 each the Towers of
Alteration and Necromancy (8 and 11), none the Tower of Divination (8). Of the seven that tried
and did not finish, two lost the land their second sphere came from (the Ljosalfar of seed 9
their only waiting deposit at turn 130, the Balseraphs of seed 15 Body, Enchantment and Water
mana with three cities in a war), three were the Amurites with 4 to 6 cities (seeds 13, 18 and
23), whose estimate stayed at 67 to 101 turns until the turns left were fewer (two of them
then lost cities), one took the culture lifeboat instead, and one (the
Balseraphs of seed 21, 18 cities) held the goal at two snapshots only: its research swung from
29 to 252 commerce a turn with its wars and the estimate with it (53 to 221 turns).
With the Tower of the Elements giving four guardians (the same day; `code_effects.rs` values
the four units): 10 civilizations built it, the Tower of Mastery was tried by 11 and built by 2,
one of them losing its city before the end.

What limits each, from the games:
- **The Tower is an economy's wonder.** Its path is about 6600 beakers and its last step 1200
  hammers in one city (804 at Quick, 683 for the Balseraphs followed). The median AI
  civilization researches 32 to 58 beakers a turn from turn 100 to 200 and its cities make 7 to
  8 hammers each (11 to 13 at the 90th percentile): a hundred turns for the Tower of Mastery in
  such a city, against a timer of 67. Four of the five builders were the Balseraphs with 8 to 15
  cities, the fifth the Sidar with 3 to 5. The six that tried and failed stood at 1 to 4 lesser
  towers when the timer ran out.
- **The Altar waits for a second Great Prophet.** Every prophet born to a civilization that
  prepares makes a stage. A game sees 2 of them at the median, all civilizations together (0 to
  5), and a civilization's great people are mostly not prophets (the Elohim of seed 19: one
  prophet, at turn 49, among eight great people, the others scientists, a merchant and an
  artist). 4 of 20 got a second one, at turns 140 to 205, with Righteousness and 1200 hammers
  still to come.
- **The culture lifeboat needs 2500 culture by turn 150 or so.** Without effort the most
  cultured city of a game stood at 30% to 80% of it at 100 (one of 24 above it). The bids are
  few because both efforts need Drama first and a governed city (most are governed by then)
  cannot be told to build for culture.

How it got there (same 24 games each):

| version | Tower: tried, built | Altar: first, second, final | culture: tried, won | mortal wins |
|---|---|---|---|---|
| planner silent (the rules of 2026-12-13) | 0, 0 | 0, 0, 0 | 0, 0 | 3 |
| first: bonus on the goal's techs, best city, 3/4 of the clock | 18, 4 | 20, 3, 0 | 1, 1 | 5 |
| + only the path researched, each tech at its own rate, one city for the Tower at 2/3, urgent in the timer, Drama for the bid | 10, 3 | 23, 3, 0 | 28, 4 | 7 |
| + half the clock, a Tower begun kept | 12, 6 | 18, 3, 0 | 8, 1 | 6 |
| + the bid with a margin, no process counted in a governed city (kept) | 11, 5 | 20, 4, 0 | 5, 2 | 8 |
| the same on master, with the day's other AI changes | 10, 4 | 19, 4, 0 | 5, 2 | 9 |
| the tower rules of 2026-12-14, the plan taking the two nearest lesser towers | 8, 1 | 19, 3, 0 | 4, 2 | 8 |
| + the Tower of the Elements' four guardians (rules) | 11, 2 | 19, 4, 0 | 4, 2 | 7 |

- In the first version the Tower of Mastery of a civilization with all four lesser towers and
  Arcane Lore by turn 156 got 9 hammers a turn in the city that happened to be best that turn,
  and the plan was dropped 30 turns before the end with 418 hammers to go (the Balseraphs of
  seed 9; they finish it at turn 185 now).
- At three quarters of the clock 28 civilizations bid for the culture lifeboat and 24 fell
  short: the counter was at 100 some 25 turns before they counted on it, and the least effort
  that met the estimate was eased off as soon as it did. At half the clock and with the margin
  the bids are few and hold more often. Whether more civilizations should bid at lower odds
  (four culture lifeboats against two) is not settled by 24 games.
- Not done: steering great people toward prophets (priests in the Altar's city); the culture
  build as an empire order in a governed city; trading for a tower's mana (since 2026-12-14 a
  tower needs two spheres, and a second sphere is what a trade would bring); settling or
  holding the land of a deposit the Tower needs.

**Flavor drive (the owner's decision, 2026-10-21; not implemented yet).** Conquest and domination
are a *drive* of the warlike, not a victory goal pursued once in reach: the Clan of Embers, the
Doviello, the Bannor, any other canonically warlike civilization, and every leader with
`TRAIT_AGGRESSIVE` (in the data: Charadon of the Doviello, Sheelba of the Clan, Tasunke of the
Hippus, Alexis of the Calabim, Kandros of the Khazad, Basium of the Mercurians, and the minor
leaders Duin, Weevil, Hafgan, Volanna, Mahon, Averax, Ouzza) keep asking what the easiest next
growth is -- a settler site, or the cities of a weaker civ nearby -- and take it, over and over,
whether or not it raises their win rate. Today the planner is civ-agnostic and in practice prepares
a lifeboat or nothing (conquest needs twice all rivals' power, domination 66% of the land: neither
qualifies before it is nearly won), so this is an ongoing comparison of settling against conquering
a weaker neighbour, from the early game on, not a bias on the victory estimates. (Status 2026-12-10:
what exists of it is the conquerors' bolder strike bar, `campaign::conqueror` / `bold_striker`
(round 7h), not the Aggressive leaders' since 2026-12-31, when the power rating began to count promotions ("Leader traits"); the drive itself is still open.)

Measured on full games (seeds 1-24, 6 civs, standard map, normal speed, to the rules' end;
`victory_check.py`); economy per alive civ, at turns 400 / 500 (one game was over by 500):

| | before | after |
|---|---|---|
| games decided before the time limit | 5 / 24 (21%) | 19 / 24 (79%) |
| by victory | cultural 3, domination 2 | cultural 18, domination 1 |
| decision turn (decided games) | 651 [608-679] | 603 [494-684] |
| games still on at turn 600 | 24 | 16 |
| legacy score | 1361 / 1911 | 1352 / 1877 |
| techs | 37.9 / 51.4 | 37.4 / 50.7 |
| cities / population | 7.2 / 8.0, 55.3 / 77.2 | 7.2 / 8.0, 55.3 / 75.9 |
| research (beakers/turn) | 158 / 249 | 145 / 197 (the culture slider: 70% -> 61% research) |
| civs eliminated; wars declared; civ cities taken by civs | 48; 175; 497 | 45; 175; 534 |

300-turn games (seeds 1-24) are unchanged but one (23 identical checksums: the planner rarely
acts before turn 300); CPU time per 300-turn game 13.9 -> 14.1 s (seeds 1, 2, 3, 5; about 47 ms
per turn, measured alternately on a shared machine).

How it got there (same 24 full games; decided / cultural + domination / mean decision turn):

| version | decided | by victory | turn |
|---|---|---|---|
| no planner | 5 | 3 + 2 | 651 |
| planner; culture slider the lowest that finishes before the time limit | 19 | 17 + 2 | 660 |
| + front-runner only, slider for a win within 100 turns, great works | 17 | 16 + 1 | 607 |
| + finance reads research and culture together, guard (kept) | 19 | 18 + 1 | 603 |
| kept, without the front-runner rule | 19 | 18 + 1 | 596 |
| kept, without the guard | 18 | 17 + 1 | 604 |
| kept, without the victory wars | 21 | 21 + 0 | 597 |

- The first version won at the deadline (turn ~680): the lowest slider that finishes in time.
- Pushing harder made the culture front-runner an easy target: a culture slider of 60%+ left
  research under 40%, which the finance logic took for bankruptcy (garrisons capped, field units
  disbanded, no new army), and the other civs' rival wars took its culture cities (seeds 14, 23,
  24). Reading research and culture together and guarding the victory cities fixed it.
- The front-runner rule is neutral on decisions (19 either way, 7 turns later with it) and keeps
  research: 21 instead of 26 civs on culture at turn 500, research +3%.
- The victory wars cost two decisions (seeds 9, 10: the culture front-runner was stopped, as
  intended) and turn one cultural game into a domination: 175 wars instead of 157, civ cities
  taken by civs 534 instead of 458. Kept: stopping a rival is the point.
- Before FfH's AND reading of `PrereqBonuses` was found, the Tower of Mastery looked reachable:
  the Balseraphs of seed 3 beelined every tower tech by turn 363 and then could build no tower
  for want of most of the 16 manas. The estimate now requires the manas, so no civ beelines
  the arcane techs for nothing.

## Armageddon events (`doom_sites.rs`)

Given with the rules (docs/ARMAGEDDON_EVENTS.md) on 2026-12-29, under "a rules change gets something
reasonable"; the Elohim's part was counted in played games on 2026-12-30 (docs/AI_LOG.md, "The Elohim's
seal squad", "The breakers' seal squads"). Tests: in the module.

- **Which way** (`wish`): the Elohim always cleanse and the Sheaim and the Infernals always defile, for the golden age; who can
  corrupt a seal (the Octopus Overlords' followers) defiles every one. Of the others the leader on score cleanses; the demonic side defiles; anyone
  else cleanses what would hurt it and otherwise defiles for the reward. Once Armageddon can no longer
  be averted everyone weighs only the harm and the reward.
- **Acting:** a unit that stands on a site begins the act the civilization wishes and holds
  (`units.rs`); the guards of an event hold too when they are the AI's.
- **Going there** (`act`): a stack attacks what holds the site, or the prey of a kill event, when the
  battle forecast says go and it can be there in time. The final event comes before a war's targets in
  the army's chain (`military.rs`, `JobKind::DoomSite`); the others only before hunting, for a stack
  without an operation.
- **Wild gates** (`wild_gates.rs`, `JobKind::WildGate`): the creatures of a Sheaim gate gather on it and strike
  from it, a lifeboat first; Worldbreak goes to an Ashen Veil city near one; a rival's spare stack closes a gate
  at a seal's site near its cities.
- **In a raid war** the enemy's land is closed: a stack is not sent to a site or a gate there, nor beside one
  (`raid_wars::off_limits`, `raid_wars::closed`), and stays free for its other jobs.
- **The Sheaim** (2026-12-31) declare war on the owners of all the lifeboats at once (`ending::wars_now`);
  the Infernals and the Republic of Ash on one at a time, the nearest, without preparing the war (with 88
  fighters the Infernals prepared one on somebody else for 38 of the ending's 66 turns), whatever other war
  they are in; a raid war with an owner becomes a war. While a lifeboat is in reach the
  operations of the whole demonic side take no other city, and march on it with as many as its defenders
  (they waited at home for a clear edge, 40 of 66 turns in a traced game). It makes no peace with the owner,
  nor with the owner's master, whose peace is the vassal's (`ending::no_peace`).
- **Wearing guards down** (`Rule::Wear` in `military.rs`): with turns to spare, a stack also attacks a site
  when the battle is expected to kill at least half a unit and twice what it loses, though it does not
  clear the site that turn.
- **The Elohim** know the sites: city sites near them score higher (`site_value`), and a stack waits
  beside one whose event is about to start.
- **The Raising of Carcosa** (`grand_plan::raise_carcosa`): built once it is allowed, in the most productive city
  that can finish it within 30 turns, at peace, not in danger and not broke (`civs::own::first_ritual`, the gates of
  every such ritual). Nobody plans for it: no civilization takes the religion or a seal to get it.
- **The seal squad** (`squad`): the Elohim, the Sheaim and the Infernals, whom a golden age pays for the
  seals, have one group each, known by its saved mission (`SQUAD_TAG`), that no operation and no defence
  plan counts. It forms in a city of theirs with at least 4 free fighters, no city in peril, when it is
  time to set out for a seal it can reach by land or in boats. It goes first to a failing seal it is still
  in time for, else (the Elohim, who know the sites) beside the next one due; it fights the guards,
  restores or breaks the seal, and goes on to the next from there. Whoever breaks a seal goes to the site
  itself, also where it is restored by a kill. With no seal to go to it is a stack like any other. What it
  does is telemetry decision `doom_site` `squad`.
- **One unit at the work** (`begin`): a stack on a site leaves the work to another of ours that is at it.
- **War over a site:** only for the final event, by a stack next to it that is half again as strong as
  the unit there (`fight_for_the_final`).

## The Armageddon ending (`ending.rs`)

Given with the rules (docs/ARMAGEDDON_ENDING.md) on 2026-12-07, under "a rules change gets
something reasonable": not measured against a base, and to be revisited with counted failures.
Before it, no AI game ended with a lifeboat held. Tests: `crates/ffh-ai/tests/ending.rs`.

Nothing but the Endless Winter counts before Armageddon begins: from Ascension on, the city Auric
ascended in is everyone else's target, by its own clock (`winter_turns_left`). From the beginning of
Armageddon on each civilization has a stance (`ending::stance`):

- **Hold**: its team, or a vassal of it, holds a lifeboat. Holding it until the timer runs out
  is its victory plan (`Goal::Lifeboat`); the lifeboat keeps 3 more defenders
  (`ending::guard`, beside `victory::guard`), above the garrison quota of production, a governor's too
  (`governor::garrison_need`), and of placement (`units::garrison_quota`, through `View::guards`).
- **Seek**: it can win by holding a lifeboat and holds none. Every lifeboat it does not hold is
  a target.
- **Destroy**: the Infernals, the Republic of Ash, the Sheaim and a civilization of Hyborem's Contract: they
  win only if no mortal holds a lifeboat when the timer runs out. Every lifeboat not already
  held by another such civilization is a target; Carcosa, which they hold when it rises and
  cannot raze, keeps 3 more defenders (`ending::guard`).
- **None**: a vassal (it cannot win), a civilization with no city.

A civilization with one of the other three stances neither offers nor agrees to become a vassal, nor
capitulates, as the rules refuse it (`CapitulationBar::Armageddon`): a vassal loses as surely as the dead do.

**The Endless Winter** (2026-12-26) comes before every lifeboat (`ending::throne`). While its holder
would win, its city is the first target of every civilization that is nobody's vassal, whatever its
stance: worth 12000, and its owner is the plan's rival when a city of theirs is within 20 tiles of
ours over land or an army can be shipped to it, ahead of a nearer lifeboat's holder. Meanwhile such a civilization wants peace with
every other enemy (`ending::truce`, in `diplomacy::want_peace`), and nobody who would lose by the
winter makes peace with its holder, however the war goes (`ending::no_peace`; since 2026-12-30 nor does the demonic
side with the owner of a lifeboat that stands, and its rival is the one nearest its cities or wild gates). A war prepared on somebody else
is dropped for the holder's, which is declared after at most 12 turns of preparation (`THRONE_WAIT`; 40
for another war). Whoever takes the city razes it,
unless it holds a True Wonder. The holder's stance is Hold; the city keeps 5 more defenders, and in
the last quarter of the timer Auric leaves his stack, goes home and stays (`civs::illians`). If the
city is lost with him alive, it is his civilization's first target. Nobody hunts Auric himself, the
Godslayer's bearer included, by design (owner, 2026-12-27): the winter needs both him and the city, so
the city, which stays where it is, is the thing to go for.

**Under way** (2026-12-27, `ending::under_way`): everyone sees the Ascension, the Tower of Mastery and
the final Altar being built. The Ascension's city is every stance's target, worth 6000. A Tower's or
an Altar's is one for Seek and Destroy, worth 3000 and after the lifeboats that stand; for a seeker the
war begun then finds the lifeboat finished.

What a target does, through the machinery that already stops a rival near victory:

- **The campaign** (`campaign::candidates`): a lifeboat is worth 6000 more than another city
  and is a candidate up to 40 tiles from our cities, and is not dropped for needing more than we
  have. The stacks may march for as long as the clock allows ("Siege operations", *Commitment*).
  (Since 2026-12-08 Carcosa rises for the Infernals, so the mortals' first target is a
  civilization's city: its holder is the plan's rival from the start.)
- **Production**: a civilization with a target is on a war footing (`Ctx::at_war`), builds
  attackers whatever its treasury says, and builds toward up to 30 of them (16 against a
  civilization's city, 10 against a barbarian town).
- **War**: the owner of the nearest target is the plan's rival (`victory::plan`), which
  prepares the war, refuses the peace and weighs the deals as for any rival near victory. The
  bar is lower: the war is declared unless the holder's defense is more than four times our
  power (`ending::WAR_RATIO`; 1.5 times for another rival). It crosses the sea when an army can be
  shipped to a city of the rival (`victory_target`, by `naval::amphibious_city`, which prefers the
  target's city). While that war is fought or could begin, the civilization wants peace with
  every enemy that has no target of its own (nor is the master or a vassal of one that has), takes it
  when offered even while winning, and drops a war or a spike prepared on one (`ending::truce`, as
  for the Endless Winter).
- **A captured lifeboat** is kept by a mortal civilization and razed by
  the demonic side, except Carcosa, which nobody can raze (`ending::raze_captured`).
- **Its own lifeboats** the demonic side razes once no other is left to take
  (`ending::raze_own`): they are its own cities until then. Carcosa it keeps.
- Once 100 is reached the planner drops culture and domination (the rules turn them off) and
  counts the timer as the turns left.

Played under the first rules (Carcosa neutral, the demonic victory at the last razing), 32
games of six civilizations at Quick (`ffh autoplay --seed 1..32 --civs 6`, 2026-12-07): every game ran the timer out; in 11 a civilization held Carcosa and won, in 21
nobody held a lifeboat, and in none was the last lifeboat razed. Carcosa was the only lifeboat
in all of them (no Tower, no final Altar, no legendary city at 100). In the traced games the
civilization that took Carcosa had a city within about ten tiles of it; the others then named
the holder as their rival, and one to three of them prepared the war before the timer ended,
ten or more turns after the capture. Those two (reaching a far Carcosa, and the slow war on
the holder) are the first counted failures for the next round.

Preparing a lifeboat before 100 and finishing one during the timer is the planner's
("Victory pursuit" above, 2026-12-14). Not done: Hyborem's Contract.

## Looked promising on development seeds, failed on fresh ones

Each of these gained on seeds 1-96 and was re-measured on reserved seeds (801-944 at 300 turns,
901-916 full games) against the tip it would go on; none survived, so none was merged.

- **Promote every unit of a moving stack** (`units::play` promotes only the head of a group ready
  to move, and C++ `AI_doTurnUnitsPost` promotes every unit each turn: 37% of promotion-ready
  unit-turns are members behind the head). Seeds 1-48: civ cities captured +38% (t 2.1). Fresh
  seeds: captures -5.8%, legacy -1.0%, every |t| < 1.4; full games flat. With the Mobility value
  cut from 60 to 20 a move for non-explorers as well: seeds 1-96 captures +23% (t 2.3); fresh
  seeds legacy -1.7%, techs -2.7% (t -1.8), research slider -4.7% (t -2.4), eliminations +20%.
  The promotion gap is real but costs nothing measurable. (Status 2026-12-10: every unit is
  promoted since, once switch `PROMOTE_ALL`: "A turn", step 5.)
- **Value the building effects `building_value` ignores**: the Lighthouse's sea-plot food, the
  Harbor's and Inn's trade-route modifier, the Brewery's, Tailor's and Jeweler's free happiness
  resource (Lighthouses 2 -> 29 and Breweries 0 -> 15 over four games). Seeds 1-80 with the
  Conquest change: legacy +6-7% at turn 300 (t 3). Fresh seeds on top of the Conquest change:
  legacy +1.0% (t 0.9), eliminations +27% (t 2.2); full games power -5.8% at turn 300 (t -2.1),
  military -12% at turn 450 (t -3.6), civ cities captured -23%, cities lost to barbarians +68%,
  supremacy wins 9 -> 5 of 16. Alone, full games: wars -26% (t -2.2), captures -18%. The new
  buildings take production from the army, and the civs that build them lose cities.

## Cost control

- **Reachability**: `reach.rs` floods once from a unit (Dijkstra on movement points, bounded
  by a turn budget, unrevealed plots assumed passable) and scores every reached plot; only the
  chosen target gets a real path through the rules' `MISSION_MOVE_TO`.
- **City sites** (`sites.rs`): scored at most once per `update()` per player, only within 7
  plots of our cities (overseas: coastal plots within 14 of our coastal cities, only when
  the home landmasses are full), greedily picked with city spacing.
- Targets, peril and the road plan are computed once per turn per player.
- Measured with `ffh stats` (6 civs, standard map, 300 turns, 20 seeds): about 24 ms per
  turn on average (four games in parallel on four cores), two thirds of it inside the
  controller (including the moves it orders).

**The caster school (2026-10-27).** Measured for what the casters do, not for wins (the owner's
question: are the mages used better?), with `caster_ab.py --common` (each seed's two games up to
the last checkpoint both reached), the same binary with `FFH_AI_CASTER_SCHOOL_OFF=all` on the base
side, every civilization's arcane casters. Fresh seeds 7901-7940 (17950 game turns a side, 35 of 40
games changed): casters lost per 1000 caster-turns 4.6 -> 1.8 (lost alone 3.1 -> 0.5; in all 231
-> 96, the levels they took with them 972 -> 500), upgrades 177 -> 237, caster-turns +10%
(fewer trained, 485 -> 414: fewer die to be replaced), Mage-turns +29% (Archmage-turns even),
Adepts at a Mage's level waiting for the upgrade -14%, casts +15%, Channeling II and III summons
and damage per 1000 caster-turns 30.5 -> 35.5. Casts before strikes did not follow: 300 -> 277,
0.80 -> 0.66 per city the casters' civilizations took (375 -> 421); they come from a few war
games (two games that conquered less on the new side, 65 -> 35 and 88 -> 31; three others 0-7 ->
22-27), and a stack that marches on leaves the caster at the last sheltered plot behind it (seed
7930: the Amurite Wizards stood 5 or more plots from their strike target on 111 of 403 turns).
Development seeds 7501-7520 (two fixes found there: Adepts at level 4 without Sorcery went to the
front as Mages, and apprentices shuttled between cities): lost per 1000 caster-turns 7.8 -> 1.6,
Mage-turns +79%, Channeling II+ summons and damage 25.4 -> 62.5 per 1000 caster-turns, casts
before strikes 90 -> 195 (0.57 -> 1.01 per city taken). For context only: players with arcane
casters won 21.8% -> 21.8% (8 / 8 seeds won by one side only), share@end +130 (t 1.14), on the
fresh seeds; 12.5% -> 18.8% (4 / 1), share@end +269 (t 1.90) on the development seeds.
(Measured before master's caster corps, `casters.rs`, was merged in.)

**Casters in the stacks (2026-10-27).** The owner's proposal for the gap above: casters march in
the attacking stack's group and are almost never its attackers. Measured with `caster_ab.py
--common --base-env FFH_AI_CASTER_STACKS_OFF=all` (the same binary, the school on both sides).
Fresh seeds 9401-9440 (16950 game turns a side, 30 of 40 games changed): casters joined stacks
613 times; strikes by a player with a Mage had one within two plots in 33% -> 49% of them; casts
before attacks 145 -> 262 (per such strike 0.90 -> 1.47, per city the caster civilizations took
0.23 -> 0.39); Channeling II and III summons and damage per 1000 caster-turns 13.3 -> 21.5;
casters lost 114 -> 128 (per player +0.05, t 1.12; lost alone 43 -> 44), the Amurites, whose
Wizards march most, 4 -> 15 (t 1.96 over 16 players); upgrades 359 -> 377. Development seeds
9301-9340, where the first version (joining any committed group) lost casters a quarter more
often (144 -> 186) and the version kept did not (151 -> 153): a Mage within range 28% -> 42%,
casts before attacks per strike 1.37 -> 1.81, Channeling II+ summons and damage +35%; seeds
7501-7530 (the first version) 44% -> 53%. For context only: players with arcane casters won
22.2% -> 22.2% (9 / 9 seeds won by one side only), share@end -12 (t -0.34), on the fresh seeds.

## The improvement scheme (2026-11-10)

How the AI is improved from here ("How AI changes are checked" above is the rule; this is the plan and what
it has found). The rules and the numbers of this game will keep changing, so the effort goes into
what survives that: instruments that read facts from the rules, and estimators that run the
rules' own code. Behaviours come second, chosen from what the instruments count, and are the
part expected to be rewritten.

**The instruments** (none names a unit, a tech or a turn):

| instrument | what it answers | where |
|---|---|---|
| autopsy | what goes wrong, how often, from what cause | docs/AUTOPSY.md, `autopsy.py` |
| prediction ledger | is an estimate the AI acts on right | docs/CALIBRATION.md, `calibration.py` |
| fork rollouts | what a decision changed, as a distribution | "Tools", Forks (`--rolls`) |
| probes | how the AI stands against a strategy it would not play; is a strategy too strong | docs/PROBES.md |

**The cycle.** (1) Autopsy and calibration over a few dozen games give the ranked list of
failures and the estimates that are wrong. (2) The top failure gets an estimator on the rules'
code, recorded in the ledger beside the old one, no decision changed, until it predicts.
(3) The behaviour is built on it and judged at forks of its firings with rollouts. (4) The
package is played against the probes and through the guardrail run. (5) Autopsy again: the list
is re-ranked, the next item taken.

**The first baseline** (seeds 1-32, 6 civs, standard map, 300 turns, the standard AI against
itself; `autopsy.py`, `calibration.py`):

- 473 cities fell: 458 to civilizations (14.3 a game), 15 to barbarians. 78% of them fell in the
  last third of the 300 turns. Barbarians are no longer where cities are lost.
- **The defender's force existed and was elsewhere in 41% of the falls** (`army_away`, 186): the
  owner had more military strength beyond 5 plots of the city than the attacker had within 2,
  and in 133 of those it stood in the owner's other cities. In 52% (`outclassed`) the owner's
  whole power was under 60% of the captor's; 5% `thin`, 3% `empty`.
- Attackers lose 4.3% of the units they commit, defenders 58.6%: the AI attacks almost only with
  a large edge (85% of attacks at 0.6 or more of the summed strength), and what it attacks is a
  garrison of one to four. A stack walks from city to city and each garrison dies alone.
- At war, 61% of army unit-turns are spent in cities and 25% outside any city and outside enemy
  land; 67% of units spend no movement in a turn.
- **The combat estimator is stale.** Battles are engagements of whole stacks; `combat_sim`
  still simulates duels. The single-unit odds have no skill (predicted under 50%: 94% won). The
  field estimate is overconfident in the middle (predicted 60-80%: 47% cleared the plot). The
  city estimates (assault, strike) are usable and pessimistic in the middle.
- The alarm that moves defenders (`View::peril`, from `oracle::peril`) flagged 906 cities, 32%
  of which fell within 10 turns, and missed 43% of the cities that did (the ledger then kept only
  a city's first answer, which overstates the misses).
- The war gate (`can_take_cities_at`) called every declared war takeable; 30% of them took no
  city within 40 turns. "Fight on, our army is at their next city" was followed by a capture
  within 10 turns in 11 of 27 cases.

**The work list this gives**, in order:

1. *The battle estimator on the rules' forecast* (`Game::engage_preview`'s code), in the ledger
   beside `combat_sim`, for attacks, assaults and "does this city hold, as it stands and with
   what can reach it". Everything below reads it. **Done** (`forecast.rs`; docs/CALIBRATION.md,
   "The battle forecast"): skill on the same events, old / new: field +0.20 / +0.57, strike
   -0.14 / +0.47, assault -0.15 / -0.07.
2. *Defending against a stack*: the 41%. With the estimate of 1, a threatened city that holds
   with the units that can reach it gets them; one that falls anyway is not fed; garrisons of
   cities nothing can reach are the reserve. This is the estimate the reverted `MAGE_FRONT` and
   the one-quota attempt lacked (docs/AI_LOG.md). **Built in part** (`military_alloc.rs`): a city
   whose loss the forecast sees within its turns gets the groups that change the answer, and since
   2026-12-14 a besieged city draws the force in reach until it has twice the besiegers', or none
   when all of it has less than theirs (docs/AI_LOG.md, "Siege relief"). Seeing the attack before it
   arrives is not built, and that estimate is half there. A
   city on which a battle is fought falls 89-97% of the time and one nobody attacks about 1%, so
   the question is whether the attack comes, which `threat.rs` now estimates (docs/CALIBRATION.md,
   "Incoming attacks": skill +0.25, about 50% precision at 55-65% recall, against the alarm's 30%
   at 66%). Before a defence is built on it: check its levels on seeds they were not read from
   (they were fitted on seeds 1-16), make it about ten times cheaper (it costs 2.8 times the
   game's time; recorded only with `FFH_AI_SHADOW_THREAT=1`), and use it as "an army is coming
   at this group of cities": which city comes first is where it is wrong (the predicted target
   in 25% of seen attacks, another of our cities in 42%).
3. *The attack decisions on the new estimate*: strike order, the field go/no-go, then the war
   gate as a forecast of the first city's assault with the army as it will arrive. **Done for the
   field and the strike** (switch `FORECAST`, "On the forecast" under Field armies; the war gate
   not yet). Seeds 1-16, 6 civs, standard, 300 turns, telemetry decision `attack_rule` at every
   site (the old rule's answer computed beside): 7,294 agreed go, 4,946 agreed hold, 1,235 new
   attacks, 1,639 new declines. By site (new attacks / new declines): adjacent 351 / 225,
   assault 376 / 0, hunt 163 / 1,232 (981 distinct plots; one or two units against one, where
   a three-round engagement rarely clears the plot in a turn while the duel odds read 65-95%),
   sortie 205 / 2, capture 44 / 15, phase 28 / 74 (23 cities), strike 25 / 3, explore 10 / 67.
   The new attacks acted on did what the forecast said: adjacent 95% predicted / 93% taken,
   units lost 0.21 / 0.24 per attack; assault 95% / 94%, 0.35 / 0.36; capture 95% / 93%, 1.39 /
   1.23; sortie 100% / 98%; strike 91% / 76% (25). Forks of 6 hunt declines (8 rolls, 10 turns,
   the old rule's attack against holding): 3 no difference, 1 better holding (seed 3 t124: +1.1
   units), 1 better attacking (seed 14 t196: the old attack cleared 9 enemy units next to the
   stack, +1.75 units, +21 power), 1 mixed (seed 7 t149: holding kept the stack's 6 units in the
   area against 3.3, research -3). The 20-run first look was overturned by the full forecast in
   11 of 15,999 checked decisions; the pre-filter declined 588 attacks, none of which the forecast
   would have made. Guardrail (seeds 1-16, `FFH_AI_FORECAST_OFF=ALL` as the base): military at
   turn 100 12.0 -> 11.9, techs at 300 40.6 -> 40.2, research flat; civ cities captured by civs
   285 -> 315, by barbarians 4 -> 6, eliminations 21 -> 23, barbarian towns taken 67 -> 40 (fewer
   barbarian cities stood at turn 100: 3.1 -> 1.4 a game); in engagements (`autopsy.py`) attackers
   lost 4.5% -> 3.2% of the units committed and defenders 59% -> 68%, attacks at 0.4-0.6 of the
   summed strength took the plot 37% -> 64% of the time. Cost (`ffh bench`, seeds 1, 3, 5, three
   rounds): 21.8 -> 24.4 ms a turn. Not followed further (the combat work closed out): the hunt's
   wear-down attacks a duel would have made, which the 65% bar declines.
4. *Outclassed*: the 52% is where a war already lost ends; what precedes it (power falling
   behind from which turn, peace not made, vassalage not taken) is the next autopsy's question,
   not yet counted.

**The baseline of 2026-12-18** (seeds 1-24, 6 civs, standard map, Quick, the standard AI against
itself, after "Strongholds train only their garrison", docs/AI_LOG.md; `vital_signs.py`; the games
end by the Armageddon ending near turn 218). What goes wrong, by how often:

- **131 cities fell to civilizations** (5.5 a game): 52% `outclassed`, 23% `empty`, 18%
  `army_away`. A siege by a civilization takes the city in 76% of cases, at a median of 0 turns
  after the first battle; where the owner's soldiers were under 20% of the force on the first day
  (126 of 172 sieges) it fell in 88%. In 78 of the 131 the owner had more strength outside the
  city than the captor had at it.
- **92 cities fell to barbarians** (3.8 a game), 88 of them after turn 75, to bands of about
  five units of strength 11: 75 had no soldier beside their guards. The median fall comes 9 turns
  after the first battle, and in 55 the soldiers that would have made 30% of the force at the
  city stood elsewhere (31 within 5 plots, 17 in the field, 7 in other cities); in 19 the owner
  had none. The relief job's city-turns: `outmatched`
  33%, `none_in_reach` 31%, `filled` 18%, `short` 14%, `enough` 5%.
- **Muster picks**: 553 ordered, 35% delivered, 214 dropped.
- **Raid wars**: 95 declared; 32 ended quiet, the party arriving in 1 of those.
- **Governments**: City States 214 adoptions, Aristocracy 109; God King, Theocracy, Republic and
  Magocracy never, in 24 games.
- **The army at war**: 48% of its unit-turns in cities, 40% outside cities and outside enemy land.
- **Estimates**: the war gate (`war_takes_city`) says yes to 95% of wars and 48% of those take a
  city within 40 turns. "This city falls" (`holds3_now`) at 90-100% is followed by a fall in 22%:
  it assumes the attack comes (item 2 above, still open). The attack forecasts are usable:
  `attack3` skill +0.47 (90-100% predicted: 98.0% won, n 7,688), `strike3` +0.38; `assault3`
  +0.03.
- **Strongholds**: 90 of 192 taken by a civilization, the median at turn 147: 36 by assault, 16
  by Rantine's Convert City, 38 by neither (a revolt to a neighbour's culture, most likely). Since
  2026-12-19 a stronghold changes hands only by capture or by Rantine, whom it consumes.

What works: an engagement the AI starts takes the plot in 65% and is repulsed in 6%; every game
has a vassal (41 capitulations, 16 vassals in peace); 751 caravan routes established of 891 asked;
casters stand idle with a spell to cast in 9% of their turns; population 21.5 at turn 100 and
31.7 at 200, research 49 and 138.

## Tools

For A/B tests compare `legacy_score`, techs, cities, research and the like, not `score`: the
share score (docs/SCORE.md) averages 10000/N whatever the AI does.

**A behaviour every AI gets is not a player's win rate.** `ai_metrics.py` with a switch on for all
(`FFH_AI_<NAME>_ONLY=ALL`) averages legacy over every civilization, the dead ones as 0; a change
that makes every AI a better conqueror kills more civilizations and lowers that mean even when each
civilization plays better (round 7f: the fixed healing read -1.2% on 192 seeds, and its per-seed
change correlated -0.57 with the change in eliminations; the 35 seeds with more eliminations
averaged -139). Read eliminations and captures beside it, and measure a general behaviour as one
player's edge too: `civ_ab.py --civ all --new-env FFH_AI_<NAME>_ONLY={civ}` gives it to player 0
only, against opponents without it, and reports that player's wins and share.

**Forks**: a behaviour judged at its firings, the main tool for an AI change's local effect
("How AI changes are checked", step 4).
- `tools/ai-branch.sh --bin $B --seed S --turn T --switch NAME [--turns N] [--trace P] -- WATCH..`
  plays seed S (as `ffh stats` does; run options after the script's own) to the start of turn T
  with the behaviour on, saves it, and resumes the save twice for N turns, the switch forced on
  (`FFH_AI_<NAME>_ONLY=ALL`) and off (`FFH_AI_<NAME>_OFF=ALL`). It prints the watched facts turn by
  turn for both, `*` marking the lines that differ, and with `--trace P` keeps player P's decision
  trace of each branch. Watches (`ffh resume --watch`): `city:X,Y` (owner, size, defenders and
  their health, defense damage), `player:P` (cities, units, army, power, research, gold, wars,
  and the economy, below), `area:X,Y,R` (each player's units within R plots: count, health,
  types), `unit:ID`, `plot:X,Y`.
- Pick T a turn or two before the firing (the trace line's turn): the save holds turn T played
  (`ffh resume` plays turn T+1 first), so a fork at the firing's own turn has the decision made
  in both branches already and they play on alike. The watches on what the
  behaviour should change (the stack's area, the city it besieges, the hero's id), N the
  behaviour's horizon. Combat is random and the dice part ways at the fork, so one continuation
  can be luck: roll each fork (`--rolls`, below), look at a few firings, and read the traces for
  why each branch went as it did.
- After a fix, `--save DIR/fork.ffhsave` (an earlier fork's save) replays the same position with
  the new binary, instead of playing to turn T again (the game before the fork changes with the
  fix when the behaviour fired earlier in it).
- `--rolls R`: one fork as a distribution, not an anecdote. Each branch is resumed R times with
  the game RNG reseeded (`--reseed 1..R`, the same K on both sides, so the rolls pair), in
  parallel under the CPU slots, and for every watched value the script prints mean [min..max] per
  branch, the difference of the means and a paired t (counts of each value for owners and
  `alive`); the per-roll JSON lines stay in the output directory (`on.rolls.jsonl`,
  `off.rolls.jsonl`). In a 20-turn fork at peace most rolls end apart (8 distinct end states of
  8) though a player's totals move by a unit or two; a battle or a siege spreads them far more.
- `--bin2 DIR2` instead of `--switch`: the same fork resumed with two builds (`bin` / `bin2`),
  with `--rolls` too; both must load the save (same `save::FORMAT_VERSION`).
- `--keep NAME` files the fork in the position bank, `target/ai-positions/NAME.ffhsave` of the
  main checkout, with `NAME.txt` (seed, turn, run options, switch, watches, build and git
  revision, save format). A local working set: never committed, and dead once
  `save::FORMAT_VERSION` moves (replay it with `--seed S --turn T` then).
- Underneath: `ffh save FILE --to-turn T [run options]` and `ffh resume FILE --turns N
  [--watch SPEC].. [--reseed K] [--summary]` (`crates/ffh-cli/src/branch.rs`); a resumed save
  plays on exactly as the game it was saved from (same checksums). `--reseed K` replaces the game
  RNG's state (`soren_rand`) by a hash of it and K: a reproducible other continuation of the same
  position. `--summary` prints one JSON line at the end instead of the per-turn lines: each
  watch's final values, and for `player:` the change since the fork (`d_cities`, ...).

- `ffh stats --seed N --at T1,T2,.. [--every N]` plays one game and prints one JSON line:
  per-civ snapshots after the given numbers of turns played (and always at the end), game-wide
  values at the same turns, whole-game events (captures by and from barbarians, wars, peace,
  eliminations), the outcome and the turn each civ died. `wars_declared` / `peace_made` count
  pairs of civilization teams entering and leaving a war of conquest (`raids_*` a raid war). A
  crusade's or allied loan's Host is no civilization (docs/CRUSADE.md): its pairs (born at war
  with its target, dissolved at its term) and its slot are left out of the wars, the peace and
  `eliminated` since 2026-12-06; counts before that date include them (docs/AI_LOG.md, "The go-on
  gate and the strike's 60-89%, counted", item 9).
  Snapshots only read the game (the sync checksum is the same with or without them). Fields of a
  snapshot row (one per ever-alive player, barbarians included; all computed from game state at
  the end of that turn):
  - identity: `p` player id, `ctrl` (controller name: `ffh-ai`, `cppai`), `team`, `civ`, `leader`, `alignment`, `barb`, `alive`, `elim_turn`
    (turns played when found dead), `religion` (state religion), `vassal`;
  - size: `cities`, `pop`, `land` (plots owned), `land_scored`, `area_tiles`, `area_civs`
    (other civs on the capital's landmass), `overseas` cities;
  - score (top-level `score_version: 2`; docs/SCORE.md): `score` (share of the world in basis
    points, 10000 = all of it) and its shares `score_pop_share`, `score_land_share`,
    `score_know_share` (parts per million); `legacy_score` (FFH2 `calculateScore`, which was
    `score` in output without `score_version`) and its raw inputs `score_pop_raw`,
    `score_land_raw`, `score_tech_raw` (sum over known techs of research cost / 100, at least 1), `score_wonders_raw` (5
    per limited wonder); Civ4 `power` and `assets`;
  - technology: `techs` known, `tech_cost` (beakers of known techs at this game's settings),
    `tech_progress` (beakers into unfinished techs), `research` (beakers/turn), `pct` (research
    slider), `research_commerce`;
  - economy: `prod` (hammers/turn), `food`, `food_surplus` (sum of city food differences),
    `yield_commerce` (gross commerce), `commerce` (gold + research commerce), `commerce_total`
    (net of expenses, plus culture and espionage), `gold`, `gold_commerce`, `gold_rate` (net
    gold/turn), `maint`, `ucost` (unit cost + supply), `culture` (total, /100),
    `culture_rate`, `espionage_rate`, `max_culture_level`, `legendary_cities`,
    `golden_age_turns`, `anarchy_turns`, `impr` (worked improved plots);
  - trade (docs/TRADE.md): `trade_yield` (the cities' trade, commerce), `routes_domestic`,
    `routes_foreign`, `routes_open`, `route_limit`, `caravans_idle` (no route), `caravans_route`;
  - buildings and people: `wonders` (world wonders), `team_wonders`, `nat_wonders`, `buildings`
    (other buildings), `projects` (team project count), `holy_cities`, `gp_created`,
    `gg_created`, `gp_units` (great-person units alive), `gp_settled` (settled great specialists);
  - units: `units`, `mil` (units that fight; a city's guards are left out of it and of `mil_units`,
    `mil_str`, `levels` and `xp`, and counted in `guards`; `cap_guards` the capital's, `cap_garrison`
    its soldiers), `workers`, `settlers`, `animals`, `ships`, `heroes` (PROMOTION_HERO),
    `world_units`, `summons`, `casters` (adept + disciple units), `promo_ready` (units with a
    promotion they have not taken), arcane casters (unit combat
    Adept, summons left out: Adepts, Mages, Archmages and their variants) `arcane` alive,
    `arcane_mages` (Channeling II), `arcane_archmages` (Channeling III), `arcane_levels`, and
    cumulative `arcane_made`, `arcane_lost` (while the owner lives), `arcane_lost_alone` (of those,
    the ones that had ended the turn before outside our cities with no other unit of ours that
    fights), `arcane_lost_levels`, `arcane_lost_with_owner`, `arcane_upgraded` (a new caster of ours
    on its plot, of a type it upgrades to, with at least its experience), and caster-turns
    `arcane_turns`, `arcane_ready_turns` (no Channeling II at level 4 or more, not heroes: waiting
    for the upgrade), `arcane_mage_turns`, `arcane_archmage_turns`; `ucombat` (count by unit combat
    type, `NONE` for workers/settlers/great people), `levels` and `xp` (summed over fighting
    units); `mil_str` = sum over non-naval units that can fight of max(attack, defence) base
    strength x (100 + promotion combat %) / 100 x hit-point fraction, `mil_best` (strongest
    such unit), `naval_str` (same over ships);
  - happiness/health: `happy_margin` (sum over cities of happy - unhappy), `min_happy_margin`,
    `unhappy_cities`, `angry_pop`, `disorder_cities`, `health_margin` (good - bad health),
    `min_health_margin`, `unhealthy_cities`;
  - diplomacy and conquest (cumulative, from comparing city owners turn by turn): `met`, `wars`
    (alive civ teams), `taken_civ`, `taken_barb` (cities taken and kept), `razed` (cities that
    vanished with this player's units on the ruins), `lost_civ`, `lost_barb` (taken or razed by
    them), `lost_other`, `founded`, `cities_lost_rule` (Civ4 `getCitiesLost`), `players_killed`.
  Game-wide (`world_at`): `game_turn`, `alive_civs`, `war_pairs`, `team_pairs` (alive civilization
  teams), `open_border_pairs`, `armageddon` (counter %),
  `religions` (founded so far), `land_plots`, `estimate_end_turn`, and the legacy score's
  `max_*`/`init_*` (population, land, tech, wonders). Players can appear mid-game (the Mercurians join the team of the civ that built the
  Mercurian Gate; the Infernals and empires formed by events get a new team), so aggregate by
  `team`.
  - victory progress (alive civs): `towers` (Tower of Mastery classes owned), `tower_eta`,
    `altar_eta`, `domination_eta`, `conquest_eta` (the planner's estimates, null when out of
    reach), `culture_floor_pm` (the best city's culture, per mille of the culture lifeboat's
    floor), `culture_bid_slider` (the culture bid's slider, null without a bid), `lifeboats`
    (the lifeboat sites in the player's cities: a wonder's name, `Culture`, `Carcosa`),
    `altar_stage`; in `world_at`, `prophets` (Great Prophets born so far),
    `mana_raw` (raw mana nodes in our cities' radius), `mana_types`, `culture_pct` (culture
    slider), `goal` and `goal_eta` (the planner's pick), `rival` (the player it would stop).
  `crates/ffh-cli/scripts/ai_metrics.py --seeds 1-12 [--every 10] [--out runs.json] [--compare
  old.json]` runs it over many seeds in parallel and summarizes (with the planner's goals and the
  victories before the time limit). With the agents' cache present it replays games already played
  from the shared run cache and takes a machine-wide CPU slot per game; `tools/agents/ab.sh` runs
  it on a base and on your worktree (docs/AGENTS.md).
- **Per-civilization measurement.** `ffh stats --civ CIVILIZATION_X` (repeatable: slots 0, 1,
  ...) forces civilizations into the first slots, each with a leader picked by the seed (the
  other slots stay random and avoid them; `ai_metrics.py --civ` passes it through). Every
  snapshot row has `world_spell` (the player has cast its world spell); `--detail` adds per-type
  counts: `unit_types`, `building_types` (cities with the building) and `project_types`.
  `FFH_AI_CIV_OFF=CIVILIZATION_X,...` (or `X`, or `all`) makes those civilizations play without
  their civilization-specific logic (`civs/`; the run cache keys runs by every `FFH_*`
  variable). `crates/ffh-cli/scripts/civ_ab.py --civ X|all --seeds S --new-bin N [--off-base |
  --base-bin B] [--out-dir D | --load D] [--at T,..] [--summary-json F]` plays (or reloads) the
  same seeds on two sides and reports the forced civilization only: win rate with the seeds won
  by one side only and an exact sign test, share and legacy score per checkpoint (a finished
  game's last value carried forward) with the paired t, survival, rank, world-spell use, the games
  that are identical on both sides and the per-type counts that differ; `--off-base` makes the
  base side the same binary with `FFH_AI_CIV_OFF` for that civilization (identical opponents).
- `crates/ffh-cli/scripts/caster_ab.py --bin DIR --seeds S --out-dir D [--base-bin DIR]
  [--base-env K=V ..] [--new-env K=V ..] [--common] [--civ] [--load]` plays the seeds on two sides
  (by default the same binary with `FFH_AI_MAGIC_OFF=all` on the base side) with the cast
  trace and reports how every civilization used its arcane casters: the `arcane_*` counters above,
  their casts by Channeling tier, context (before a strike, end of turn) and kind, and the rates
  per 1000 caster-turns; `--common` compares each seed's games up to the last 50-turn checkpoint
  both reached (a longer game has more caster-turns, and more casters lost with an eliminated
  owner).
  A behaviour under measurement gets a switch of its own (`switches.rs`):
  `FFH_AI_<NAME>_OFF=X,..|ALL` plays without it, `FFH_AI_<NAME>_ONLY=X,..` only for those
  civilizations (`ALL` or `1`: every one; names with or without `CIVILIZATION_`, any case). The
  module switches `FFH_AI_MAGIC_OFF` and `FFH_AI_CIV_OFF` (`_ONLY` works for them too) and
  `FFH_AI_TRAIT_CIVS` are read the same way (`switches::env_list`), and `FFH_AI_TRAIT_OFF` lists
  traits in the same form; the probes are off-by-default switches (`FFH_AI_PROBE_RUSH_ONLY`,
  `_HORDE_`, `_TURTLE_`, `_EXPAND_`; docs/PROBES.md). The behaviours under measurement now
  (`switches.rs`, 2026-12-10): `FORECAST` (attacks on the battle forecast, on), `WARSHIPS` (on) and
  `INVASION` (off by default: `FFH_AI_INVASION_ONLY`).
  **Settled behaviours have no switch** (the owner's call, 2026-11-10): every generic switch of
  the rounds below (`FOG_SIGHT`, `FOG_ATTACK`, `CAPTURE`, `PRECIOUS`, `VASSAL`, `COUNCIL`,
  `CULTURE`, `ARMIES`, `SUPPLY`, `GOVERNORS`, the magic package's `CASTER_SCHOOL` ... `HASTE_MARCH`
  and the rest) was removed, its behaviour now unconditional; `WS_LOSING_WAR`, off by default,
  was removed with its behaviour. The sections name them as they were measured; to compare
  against a behaviour's absence, play an older revision (`tools/agents/ab.sh --base <rev>`).
  **Implementation forks do not stay.** A switch whose off side is the algorithm a change
  replaced (not merely the behaviour absent) is removed, with the old algorithm, the round after
  the change is kept: later comparisons with the old version run against an older revision
  (`tools/agents/ab.sh --base <rev>`, `civ_ab.py --base-bin`), not a switch nobody plays and no
  test exercises. Feature toggles (off = the behaviour absent), flavor switches and default-off
  experiments stay. Removed so (2026-10-28): `KEEP_UNITS` (7d), `CASTER_ROLES` (7a),
  `RIVAL_DEFENSE` (7e), `HEAL` and `STRIKE_DAMAGE` (7f), `SIM_FAITHFUL` and `FIELD_SIM` (7g),
  `STRIKE_AT_PHASE` (7h); the rounds below name them as they were measured. A contest between
  civilizations (a land race, a war) is measured as one civilization with the behaviour against
  opponents without it: `civ_ab.py --civ all --base-env FFH_AI_<NAME>_OFF=ALL --new-env
  FFH_AI_<NAME>_ONLY={civ}` (the same binary on both sides; `{civ}` is the forced civilization).
  Measuring only with every civilization on can mislead either way: a faster opening for everyone
  cost research, and for one civilization against the rest it still gained nothing.
- `crates/ffh-cli/scripts/victory_check.py --seeds 1-24 [--out games.json | --load games.json]
  [--compare base.json] [--min-share 0.5]` plays full games (to turn 690 or an earlier
  victory) and reports the share decided before the time limit, per victory type, the decision
  turn, and the economy at turns 300-600; `--min-share` makes it a pass/fail check.
- **Head to head against the FFH2 C++ AI** (docs/CPPAI.md): `FFH_CPPAI=even|odd|all|<p>,..`
  makes those players play with the port of the original DLL AI (`crates/ffh-cppai`);
  `crates/ffh-cppai/scripts/h2h.py --bin $B/ffh --seeds S --turns 690 --until-supremacy
  [--handicap-ffh HANDICAP_X]` plays each seed with the seats swapped and reports both sides
  (snapshot rows carry `ctrl`, the controller that played the player).
- **Telemetry** (docs/TELEMETRY.md): `FFH_TELEMETRY=1` adds to `ffh stats` what each player
  did (missions, casts, hurries, upgrades, deals, wars, combats by odds, deaths by cause), which
  spells its units knew, could cast, left idle and cast with what effect, and why the AI acted
  (plans as they change, decisions with the rule that made them and the alternatives);
  `FFH_TELEMETRY_FILE=f.jsonl` writes every event. `crates/ffh-cli/scripts/telemetry.py`
  summarizes it per AI, civilization or player; `h2h.py --telemetry` adds it per side. The AI
  side reports through `Game::tel_intent`, `tel_decision`, `tel_cast_reason` and
  `tel_war_reason`; play is identical with telemetry on or off.
- `ffh autoplay --report T` prints, per civ, costs, unit roles, improvements, civics and every
  city's yields, trade, happiness and production; `ffh inspect <player>` shows each city's
  plots (worked, yields, improvements).
- `FFH_AI_TRACE=all|<player>` traces AI decisions to stderr; `FFH_LOG=all|<player>` prints the
  game log.
- **Spectators' flags.** Someone watching the AI in the browser (an observed game: docs/HUMAN.md,
  "Watching the AI") flags play that looks wrong; the flag's text has the build, the turn, the
  plot, the units there (ids, the AI's role, orders) and three ways to replay that turn with the
  trace on: `ffh-play observe --setup '<settings>' --to-turn T --plot X,Y` (from the settings),
  `ffh-play observe --load <pinned save> --to-turn T` (from the start of turn T: one turn of
  work), and the same game in `ffh autoplay ... --turns T+1`. Check out the flag's build first:
  the same seed plays another game once the AI changes. The trace lines of that turn are tagged
  `[tT pP]`; `observe` prints the checksum of each turn (the flag's is the last) and the units at
  the plot, so a fix can be checked on the same situation from the pinned save.
- `--speed GAMESPEED_X`, `--handicap HANDICAP_X` (the game handicap: the AIs' bonuses),
  `--climate CLIMATE_X`, `--sea-level SEALEVEL_X`, `--max-turns N`,
  `--no-victory VICTORY_X` (repeatable) and `--leader LEADER_X` (the first slot's leader) give
  `ffh autoplay` / `stats` / `bench` the rest of a custom game's settings, so every game a
  spectator watches plays here too.
- `--option GAMEOPTION_X` (repeatable) turns game options on for any of these commands.

## More Naval AI compared (2026-10-22)

More Naval AI (Tholal's FfH2 AI: FfH 0.41's C++ AI plus Better BTS AI, parts of K-Mod and
Tholal's own changes; source at sourceforge.net/p/tholalsffhaimod/code, r1832) was read area by
area against this AI. Its disband rule was tried and reverted, then brought back by the owner's
decision with a build side to match (round 7d; docs/AI_LOG.md, "More Naval AI's disband rule"),
and fog-busting, which it does not do, failed here ("Fog-busting posts").

Where this AI is ahead, with measurements: victory planning (MNAI's culture victory is switched
off, "the AI doesnt know how to pursue a culture victory"; its conquest stages are weighted dice),
research (goals and lookahead against MNAI's depth-3 value plus a random 500), production
allocation and finance (MNAI's treasury floor sets research to 0 below about 100 gold, the spiral
our finance module prevents), the one-operation war campaign, war staging and reparations,
spellcasting and the civilization mechanics (MNAI special-cases a handful of heroes and spells),
exploration. Not to borrow (tried here and lost, or worse here): a unit-spending cap, gold
reserves for upgrades, two escorts per settler, random war rolls, the Tower and Altar pursuit as
victories (the owner's decision; both are prepared as lifeboats since 2026-12-14, "Victory
pursuit"), the power ratio alone for Sanctuary and March of the Trees (round 7a). Its
caster roles, summons spent at any odds, mana nodes and Govannon's teaching were borrowed in
round 7a, each in the form an expert would play (a smaller corps, summons that keep covering and
leave cities' defenders that heal before we strike).

Where MNAI does something this AI does not, ranked by expected worth (each untried unless noted):
1. **Mana nodes as an economy** (done, round 7a: `mana.rs`). One adept per civ builds nodes on
   our raw mana (`CvUnitAI::AI_upgrademanaMove`), the type chosen by the bonus's effects and the
   spells its sphere opens; research values node techs by the raw mana we own. (Since 2026-11-29
   no unit builds a node; research values the sphere technologies by the deposits we own.)
2. **Defense weighed by rival civilizations.** `CvCityAI::AI_cityThreat` scores each rival's
   closeness to the city times war/war plan/attitude times its power over ours, and spreads a
   pool of floating defenders by it; sorties need 175% of the enemy's local strength
   (`AI_leaveAttack`). Here the quotas read units in sight only; ffh-ai lost 12 cities a game to
   civs against the C++ AI's 7 (docs/CPPAI.md), and AI_LOG's Clan entry names this term. Measure
   one civ against the rest (`civ_ab.py`); the garrison entries in AI_LOG warn about the cost.
   *Done in round 7b* ("City defense against rival civilizations"; Round 7b below).
3. **Peace terms that weigh our forces** (`CvTeamAI::AI_endWarVal`: the value of peace divided
   by our attackers en route against theirs, down to a third; a war with nothing moving ends).
   AI_LOG "Wars" names this lever: sell the war when the next city is out of reach. Done in round
   7c (Diplomacy, "Peace by the forces at the front", "Quiet wars end").
4. **Healing.** MNAI's `AI_heal` stops a stack in the field only when over half of it is hurt,
   and only where healing is above 10% (not in enemy or neutral land); wounded units in our
   cities split off. Here one unit over 35% damage halts the whole stack where it stands
   (`military::army`), committed stacks included, next to defenders that heal faster.
   *Done in round 7b*, fitted to our small stacks (Field armies, step 6).
5. **Heroes and wonders in the best cities.** MNAI builds world wonders and heroes only in the
   top third of cities by production. Done (round 7d): heroes there only, world wonders outside
   them only when quick, and MNAI's quick-wonder slot ("Cities", items 8 and 10).
6. **Council votes.** MNAI votes and proposes (`AI_diploVote`, `AI_chooseElection`); this AI
   abstained on every vote and never proposed, so the Overcouncil and Undercouncil were inert.
   Done in round 7c (`council.rs`; Diplomacy, "Councils"); a balance question too.
7. Smaller, all done: re-deciding production when the empire enters financial trouble (round 7d,
   Finance); dogpile wars on a civ already at war, `AI_doWar`; no tech trades with the victory
   rival, no military techs while preparing a war, keep monopolies, `AI_techTrade`; missionaries
   abroad once the shrine stands (round 7c); a stack next to an empty or weak enemy city outside
   the plan takes it, `AI_stackAttackCity`; a second operation for a clear surplus; assault
   fleets wait for the landing force and sail escorted, `AI_assaultSeaMove`; heroes and veterans
   attack only at their odds, `AI_getBestGroupAttacker` (round 7b); Govannon's Teach
   Spellcasting (round 7a). Sanctuary and March of the Trees at 1.5x the enemy's power: tried,
   off by default (round 7a), removed with its switch `WS_LOSING_WAR` on 2026-11-10.

## Crusades and loans (`crusade.rs`)

See docs/CRUSADE.md, which describes the Host's state machine, the
pledge valuation, delivery, draft picks and loans, and the self-play measures. The Host strikes
through `campaign::strike`; a borrower does not seek peace (`diplomacy::want_peace`) with an enemy
its loan general is fighting. Crusades and loans are in every game since 2026-11-05 (the owner's
decision); measurements older than that had none.

## Known gaps (future work)

- **FFH2 rules the AI does not use, or uses without reading what they are for** (a code audit,
  2026-11-24, at `ee70e2c3`; read in the code, not counted in games, so each is a candidate for
  the work list once its situation is counted: "How AI changes are checked", steps 1 and 2). What the
  audit found wrong and fixed is in docs/AI_LOG.md ("FFH2 rules the AI used wrongly").
  - *Rituals.* `production::best_project` builds a ritual with an `ai_weight` only when a city has
    no building left, and skips Purge the Unfaithful, which nothing else builds. Rites of Oghma and
    Nature's Revolt have no weight and are never built. Since 2026-12-27 Genesis, Blood of the Phoenix and Birthright
    Regained are weighed by their effect (`project_weight`), and the Pact of the Nilhorn is an army order
    (`nilhorn_pact`: at peace, the army short, done within 20 turns, and as much strength for its hammers as the attacker). The Illians' own,
    the Elegy of the Sheaim and the Hallowing of the Elohim: "Own content".
  - *Great people* (`units.rs`): a technology is discovered whenever one can be; a golden age and
    joining a city come only when none can; no trade mission, no building but a shrine, an Academy
    (a Great Sage, where the research it adds over the turns left, 100 at most at Normal speed, is
    more than his lightbulb gives: `units::academy`) and, for a civilization that can prepare a
    lifeboat, the first two stages of the Altar ("Victory pursuit"). A Great Commander goes to the
    capital and recruits there; he builds no Command Post.
  - *Never asked for*: the great person for the first to discover a technology; lair
    exploration (an AI unit destroys a lair it enters: docs/AI_ONLY_RULES.md, A4, waits on the
    owner); the buildings units construct other than shrines, the Academy, the Freak Show and the
    animal cages (the Command Post, the Spider Pen); the
    spells without `allow_ai` except the four in `unflagged.rs` (Taunt, Burning Blood, Hire Units,
    Tsunami, Promote Settlement...: docs/AI_ONLY_RULES.md, D, waits on the owner).
  - *Promotions* (`units::promotion_value`): a promotion's bonus against a unit combat, on a
    terrain or feature, its collateral damage, healing while moving and seeing invisible units
    are not read, so Shock and its like, Woodsman, Guerilla, Barrage and March score 1, and
    Mobility I outscores Combat I for a unit that is not a defender. (Since 2026-12-20 land
    fighters pick career promotions instead, docs/PROMOTIONS.md, scored by their stat growth, the
    spells taught, their use against the enemies we know and what the stack lacks; the gap is left for the units on the old menu, ships and
    flyers.)
  - *Civics and religion* (`empire.rs`): `civic_value` does not read a civic's great people
    rate, building and feature happiness, free unit upkeep, hurry types, specialist limits,
    conscription or anarchy length, nor the victory goal (a culture goal prices a culture point
    as any player does); its scales disagree (a commerce point from a percentage 4 points, a raw
    commerce point on an improvement 9, a gold of upkeep 15); the state religion is the one most
    of our cities hold, never what it gives or the alignment it sets (since 2026-12-23 it counts
    what it gives, "The state religion"; still not the alignment). (Status 2026-12-10: since
    Phase 4b, 2026-12-07, the Labor, Economy, Cultural Values and Government civics but Nationhood
    and Crusade are valued from the rules on the building scale, building and feature happiness
    included, `empire::derived_value` (Finance, "Civics derived one option at a time"); the
    other options keep the old scales.)
  - *Magic*: every battle-only spell is worth the same when a caster picks a sphere
    (`BATTLE_SPELL_WORTH`; choosing by role was tried, docs/AI_LOG.md); `ai_weight_war` on eight spells is read by nothing.
  - *Peace and war*: war weariness is in no peace decision; culture revolt in no garrison; a
    rival near a victory is stopped by war only; standing deals between AIs are never cancelled.
  - *Civilizations* (from the readers, not re-read): Lanun Pirates and boarding, the Kuriotates
    Airship.

- Leader traits (`traits.rs`): Charismatic, Creative, Defender, Organized and Magic Resistant have
  no play of their own (their effects reach every decision that reads the game). Candidates if
  they should: Defender stacks counterattacking inside our borders (Homeland), Creative leaders
  leaning to the culture lifeboat, Charismatic ones promoting for the faster levels. Raiders
  raid nearby; they do not yet send fast units deep into enemy land.
- **Fewer cities change hands with the faithful simulation (round 7g).** With `SIM_FAITHFUL` and
  `FIELD_SIM` (switches since removed, their behaviour kept) every civilization took 14% fewer civ cities (t -1.8) and 11% fewer barbarian towns
  in 300 turns, and declared 11% fewer wars, at no cost to anyone's win rate: the AI no longer
  strikes on an estimate that was optimistic, and waits for a force that takes the city. Round 7h
  recovers part of it (strikes at the strike phase's odds for all; 60% for the conquerors, whose
  bolder bar took 8% more cities when every civilization had it); striking at lower odds did not
  make a player win more, so the rest is a flavor choice. Faster force building for the
  conquerors is the other lever.

- **Councils gang up (round 7c).** With `council.rs` the councils meet in about half the games
  and pass nearly every proposal; a head councilor at war has the council declare war on its
  enemy (in 96 full games, 91 forced-war resolutions passed in 30 games of the Overcouncil, 39
  in 23 of the Undercouncil), and supremacy is rarer (58 -> 52 of 96
  against councils off). The AI plays the rules as they are; whether forced wars should be this
  cheap to pass is the owner's balance question. Not done: a member that would be dragged into a
  war it cannot fight leaving the council (changing its membership civic) before the vote.
- **Quiet wars end, then a new one is prepared (round 7c).** Quiet-war peace (once switch
  `QUIET_PEACE`) ends wars where nothing happens; late in full games the economy is a little lower with it (legacy at turn 500
  -3.2%, t -2.2, on development seeds; -1.2%, t -1.6, on fresh ones). Untested hypothesis: the
  peace frees the one-war-at-a-time gate, and the civ prepares (builds an army for) another war
  where the phony one cost it nothing.
- **Vassals never leave.** A vassal that has recovered stays one. FfH's AI cancels the agreement
  when `AI_vassalTrade` would now refuse it. Masters do nothing for their vassals beyond the war
  joining the rules impose (Diplomacy, "Vassal states"). (Status 2026-12-10: no longer an AI gap.
  Vassals are permanent by rule since 2026-11-28, docs/VASSALS.md section 2, and AI masters direct
  their vassals' mandates, wars and waypoints since 2026-12-02: "Vassal states", `direct_vassals`.)

- Naval: warships fight, blockade and guard (Naval, "Warships"), but escorts almost never sail with
  a fleet (`naval::fleet_waits` takes only ships without cargo room, and every warship after the
  Galley has room). Overseas settling still sends one settler at a time. The amphibious invasion on
  the forecast (switch `INVASION`, see Naval) is built but off by default: with it a fleet sails
  only with the force the forecast says takes the city, and what lands takes it, but it takes fewer
  cities than the old rule (docs/AI_LOG.md). With it on, what is left:
  - *Ships with room come late.* Early transports carry one unit (a rules and data fact): a force
    of four is four ships, which a young port does not build in `FLEET_TURNS`, so before turn 300
    almost no invasion is affordable (0 sailings in 32 games of 300 turns). For the owner: cargo sizes
    and when ocean transports come decide whether overseas war exists in the first half of a game.
  - *The forecast at the port is optimistic.* It sees the garrison and the units one turn away; the
    defender gathers while the fleet sails (barbarian garrisons grow, a civilization at war masses
    its army in the threatened city: 30 defenders in one fork). Half the fleets that sail turn home
    at sea (`ABORT_BAR`), and a fleet that turns home sails again when the city looks weak from the
    port: an invisible defender seen only from the coast sends it back every time (seed 2), with no
    memory of it. `FORCE_MARGIN_PCT` is a named factor, not an estimate; counting the enemy's moves
    over the whole voyage launched nothing. The next step is an estimate of the garrison on arrival
    from what the defender can bring (`threat.rs` from the enemy's side), checked in the ledger.
  - *The war that brings the fleet*: an overseas war is declared when the fleet is loaded
    (`invasion_ready`); the declaration itself makes the defender mass. Sailing first and declaring
    on arrival is not built.
  - *Cost*: each plan plays a binary search of forecasts and is asked for by the view, production,
    the war gate and quiet-war peace without a shared cache outside the view: +14% a turn.
  - Wars between teams sharing no landmass still come from defensive pacts and vassalage (the
    `WARPLAN_DOGPILE` wars of the autopsy); the gates here only stop those we choose or are paid for.
  (Since 2026-12-27, where we hold a city on the target's landmass the home army goes there in boats: "Reserves".
  What follows is left where we hold none, or none within 10 turns.)
  The remaining hard case is a civ whose *main army is on a different landmass from the staging
  port* -- an isolated civ (e.g. Doviello, seed 5) whose only target sits beyond its home coast's
  sea-range, reachable only from a small forward colony that cannot build transports and holds
  little army. `committed` only musters army already on the staging landmass, so the home army
  (3000+ idle stack-turns) never joins. Two simple fixes were tried and both measured worse, so
  both were reverted: (a) letting *any* coastal city build the assault transports (so the fleet is
  built and the colony's few units cross) made civs start more overseas wars they still cannot
  convert -- captures -8/-9%, economy -7% at t690; (b) staging from the port on the landmass that
  holds the most of our army (ship the home army directly, however far) got the home army aboard
  (boards 1->11) but the home->target journey was so long the transports sailed all game and
  delivered almost nothing (333 sail-actions, 3 landings, 0 assaults) -- the target is simply too
  far from home for direct shipping, which is why the forward colony exists. The real fix is the
  original DLL's approach: classify the home landmass `AREAAI_ASSAULT_MASSING`, commit the home
  army, and ferry it in *two hops* (home -> forward colony, then a short colony -> target assault),
  massing at the colony before striking, sized so the landed force can take the city and gated so
  it does not bankrupt the economy. That is a multi-hop logistics pipeline (a new transport mode
  plus cross-landmass `committed`), a dedicated feature rather than a staging tweak.
- War conversion vs. decisive wars: civs with a real army but no reachable *takeable* target sit
  idle (traced `big army / took=0` civs, e.g. Sheaim seed 1: ~71 power of army, exactly one war
  prepared all game, 2283 unit-turns "0 targets"). The dominant land-war gate is `can_take_cities`
  (diplomacy.rs): it clears a war only when our best *trainable* attacker reaches the enemy's
  weakest city defender x1.2 (the fortification margin). Tracing the greedy war loop across seeds
  1-3 (all civs) found this gate rejects ~700 land-reachable (<=16 plots), already-power-parity
  targets -- ~8x the wars that pass -- and none of those rejections are catastrophic per-unit gaps
  (worst ~0.6x; 44% are cases where our unit already *beats* their defender, blocked only by the
  x1.2 margin). Hypothesis: the x1.2 "solo the fortress" bar is wrong because a war is declared
  only after massing `army_needed_for_war` (4-14) attackers, so a stack should take a fortified
  city at per-unit parity. Dropping the no-siege multiplier 120->100 (attacker >= defender) was
  measured (16-seed A/B, full 690-turn games): wars_declared +47%, but net territory flat (final
  cities 838->816), biggest empire flat (avg 22.8->22.1), economy 2-8% behind at *every* fixed
  checkpoint t200/t300/t450, and the +16% final "power" was standing military that never converted
  (NEW games ran *longer*, 6 vs 4 reaching t690 -- grinding, not decisive). Reverted: the per-unit
  bar turns out to select for *decisive* wars; the near-parity fights it filters out grind and
  mutually destroy power (seed 3: the relaxed gate flipped the winner and left the victor with half
  the base winner's power), an arms race rather than domination -- and over-militarization is a BTS
  pathology this AI otherwise avoids.
  A second attempt (v2) built the "decisive-force" gate that reasoning implied: SELECTION loosened
  to per-unit parity PLUS a numbers requirement (the force we will field overwhelms the softest
  revealed city's defender *count* with a reserve, via the campaign's own `rough_need`/`margin`),
  and a new DECLARE backstop that commits a prepared war only when the *real gathered army*
  decisively covers a visible target city -- reusing `combat_sim::covers`/`campaign::force_on`, the exact
  predicate the march logic uses, so a declared war is one the army would actually march on. This is
  the numbers-aware, truthfully-computed gate v1 lacked. It also measured net-negative (16-seed A/B):
  wars +15% but captures-per-war -19% (wars LESS decisive, not more), economy -8% at t300 worsening
  to -9.3% at t450 (a *growing*, sustained drag -- not one-time war-prep cost -- so an affordability
  pre-gate would not recover it), games longer (7 vs 4 reaching t690), eliminations +30%. The only
  gain was domination *concentration* (biggest empire +10%, top-power share +14%), but it came from
  a more war-torn world that suppressed everyone's research. Reverted.
  Conclusion from both attempts: the war-DECLARATION gate is not the lever. Wars are dynamic -- the
  enemy mobilizes and reinforces once war is declared -- so any declaration-time snapshot (per-unit,
  numbers, or real-army-covers-the-opening) cannot guarantee the *whole* war is decisive; the
  opening advantage erodes into a grind. The baseline's standing gross-power-ratio + per-unit bar is
  a near-optimal heuristic for a declaration gate precisely because it demands a *persistent* edge.
  If this pathology is pursued again, the lever is the campaign/prosecution layer (sustain local
  force superiority through a war, concentrate faster, pick targets that stay takeable) or the
  one-war-at-a-time constraint (diplomacy.rs) -- not the decision to declare.
- Sparse worlds (2 civs on a standard map): barbarians and their cities dominate the empty
  land; expansion is slow because settlers wait until no enemy is near their city. Letting
  them go out under a held threat founded more cities but lost many more to the barbarians
  (measured), so the gate stays.
- Expansion is slow in the first 100 turns (about two cities; second city at turn 70, third at
  105): a settler costs 220 food and hammers at Normal speed (its 120 plus the new-city production value
  the rules add to every settler, `player_get_new_city_production_value`; 145 at Quick), 6-9 a turn
  from a size-3 capital, and cities wait
  for size 3-4 and for the barbarians to leave. Faster openings cost research by turn 300, for
  everyone and for one civilization against the rest (measured again 2026-10-21, an expert
  opening in four parts: docs/AI_LOG.md, "Expansion: the expert opening"); the levers left are
  commerce per new city and clearing the lairs that block expansion.
- Economy: research at about two thirds of the commerce by turn 300 (145 beakers a turn, 29
  techs); maintenance and civic upkeep take a quarter of the commerce. The first 100 turns are
  slow whatever the research order (6-7 techs at turn 100 with two cities).
  The civs still stuck at low research expanded to 7-8 cities in Despotism before reaching
  Cartography: only the settler gate (`finance::city_affordable`, not wired in) prevents that,
  and gating expansion costs cities (no better score by turn 300).
  A diagnosis (instrumented Finance + per-city builds) found research is cost-limited, not
  slider-limited (`empire::sliders` already maxes research subject to solvency), and the dominant
  cost is unit support (35-48% of costs at t300), while research-multiplier buildings are starved:
  at war + army-short the production ladder returned a military unit every turn and never reached
  the building step, so libraries were built in ~1 of 6-8 cities and beakers = commerce x slider
  with no multiplier. Fix (`production.rs` decide(), the "economy-before-the-army-tail" gate): a
  high-value economy building (identified data-drivenly by its gold/research commerce + specialist/
  GP/trade value, `is_economy_building`) now preempts the surplus-army *interleave* -- but only for
  a civ whose finances are actually strained by upkeep (`Finance::support_heavy` or `structural`),
  so the research-suppressed laggards get relief while healthy conquerors keep their army. It is
  strictly downstream of `army_choice` (the operation's real needed force) and every garrison, so
  only the non-converting attacker tail is deferred; nothing is disbanded. Measured (16-seed A/B):
  research@t300 +4%, final power +12%, biggest empire +3% and top-power share +10% (domination up),
  net territory and eliminations flat. A broader variant (gate on any economy building, no finance
  condition) gave more research (+12%) but cut captures ~25% and shrank the top empire -- it
  dampened healthy conquerors, so the upkeep-strained condition was kept.
- Sieges: one operation at a time. At the declaration the army is large (23 units against a
  computed need of 10, 24 full games, 2026-10-21) and the committed stacks stay together (3-6
  stacks, striking together, in the traced wars), but a war we declare takes a city 38% of the
  time; about 40% of them end in our own peace for tribute at turn 11, which pays better than
  fighting on (refusing it cost wins, docs/AI_LOG.md, "Wars"). The lever left was the operation's
  own estimate: sell the war when the next city is out of reach, fight on when it is close (round
  7c weighs the army at their next city, Diplomacy, "Peace by the forces at the front"). A
  barbarian town of 5+ archers is out of reach and is left alone; casters cast before the strike but do not attack
  ("Spellcasting"); a city emptied of defenders is entered even when a counterattack will retake
  it. Tried and dropped (no measurable effect on seeds 1-48): raiding (pillaging) while a war
  operation gathers, a "can we hold it" check before the strike, every unit following the victor
  into the city, stacks marching on a barbarian town turning back for cities in peril (fewer towns
  taken, no fewer cities lost), barbarian targets out to 20 plots, a larger strike margin.
  One prosecution defect WAS fixed: the Strike gate fired off the adjacent ring alone
  (`ok_adj = covers(adj, spare=false)`) while a committed stack one plot out (dist 2) was not yet
  in the fight (`strike()` pools only units a single plot from the city), so the adjacent force
  struck at acceptable odds and bounced, then re-mustered (16 "steps back" for one civ in seed 3).
  `build_op` now defers a MARGINAL strike one turn (Strike->StepIn) when a committed dist-2 stack
  can reach an adjacent plot that turn and the combined force would then take the city with a
  reserve -- strictly one-turn-bounded (a stack that cannot close now is not counted, so a
  hardening city is still struck at acceptable odds), and it only ever downgrades Strike to StepIn
  so it can never make a strike weaker. Measured (16-seed A/B): "steps back" ~23->5 and razed
  cities -29% (captures kept intact, not destroyed), final power +4.6%, eliminations -5.7%,
  research flat; but gross captures-per-war was flat (-1.9%), so this is a coherence/retention
  improvement (the army stops striking piecemeal and keeps more of what it takes), NOT a
  conversion win -- the outcome deltas other than razing are within 16-seed noise.
- Loose stacks exposed to a stronger enemy (the classic Civ4 "a stack parked in front of
  something that one-shots it"). Measured with a gated diagnostic (`FFH_AI_EXPOSURE`, which flags
  army stacks standing where a single visible enemy can reach and out-fight their best defender
  next turn): 230-450 *distinct* such stacks a game (4 games x 690t), ~90% with enough attackers
  to wipe the stack, a tail at 3-7x strength, concentrated in the mid/late war era (t250+), not
  early-game barbarian noise. It is entirely *loose* stacks -- stacks in an operation are never
  exposed, because `campaign.rs` keeps them concentrated -- so the gross cases (a lone unit next
  to a death stack, attacking into a stronger defender) are already handled by the odds-gated
  attack logic and the idle-retreat-to-city fallback; this is the residue. It looks bad but is
  not costing the AI: making an outclassed loose stack fall back to the safest plot it can reach
  (a city, or a plot where it is not outclassed with terrain credited), strictly after every
  attack/garrison/heal/city-defence/escort/operation/hunt step so offence is untouched, measured
  clearly NET-NEGATIVE on the primary goal (16-seed, 690t A/B): final power -8.1%, biggest empire
  -9.2%, top-power share -10.8%, techs@450 -7.3%, games longer (5 vs 3 reaching t690, i.e.
  grinding), for only +4% captures per war; and it barely moved the exposure itself (-18% over
  four games, worse in two of them -- the stack retreats toward a safe haven it cannot reach in
  one turn, so it ends the turn on another exposed plot and churns). The exposed stacks apparently
  do useful work -- pressure, map presence, attrition -- that retreating removes, so pulling them
  back makes the AI timid, the same over-caution the war-declaration and strike-hold experiments
  hit. Reverted; the `FFH_AI_EXPOSURE` counter is kept as observation tooling. A fix that helped
  would have to avoid *creating* the exposure -- danger-aware movement that ends each turn on a
  safe plot -- without making stacks passive, which is a pathfinding change, not a retreat rule.
- No hurrying beyond the gold and population hurries of a civic or a city's perk (`empire::hurry`: a threatened
  city's defender, settlers, workers, a lifeboat wonder, and with gold to spare anything nearly done)
  and chops for settlers, workers and world wonders; no wonder racing.
- Speed: path finding is about 30% of late-game time.
- Measured on branches never merged (built on the master of 2026-10-15, not re-measured on fresh
  seeds; expect conflicts): `origin/handoff/ai3b-siege-estimate` (exact strike odds over the
  defender's health states, `odds.rs`, instead of the expected-value simulation: strike success
  82%->88%, units lost in failed strikes 116->51 over 96 seeds, economy flat; the war-execution
  lever the war-conversion gap above points at) and `origin/handoff/ai3b-kuriotates-tuning`
  (Kuriotates settlements without the research collapse: +54 legacy score, t 2.3, over 80 games;
  possibly superseded by `civs/kuriotates.rs`). (Status 2026-12-10: neither branch is on origin
  any more; `odds.rs` exists on no branch the repository holds.)
- Victories: the Armageddon ending decides nearly every game, and the mortals win about a third of
  them (8 of 24 under the tower rules of 2026-12-14, "Victory pursuit"). Few civilizations make a
  lifeboat of their own, and the final Altar was never built. Domination needs two thirds of the land
  and the siege operations take about one city per war. (The Tower's, the Altar's and the religious
  victories went on 2026-12-06 and the cultural one, which decided most games before, on
  2026-12-13: docs/ARMAGEDDON_ENDING.md.)
- Casters ("Spellcasting"): a small corps by role (round 7a).
  Magic leaders beeline Sorcery after the economy's tier 2, keep a caster for every four field
  units once they have it, and count their Mages in their wars ("Magic civilizations"); opening
  the school earlier cost them the economy (docs/AI_LOG.md). Other civilizations still value
  Knowledge of the Ether with a flat bonus and get it around turn 230. Not tried: casters for a lasting summon (the Sheaim's Raise Skeleton, an
  army unit a turn while at war), a caster's sphere chosen for its role (a terraformer is a caster
  that happens to know Spring or Scorch), trading for the mana a sphere needs, and a Mage sent to
  the city whose siege it would turn (sending it to the threatened city killed the casters with
  the cities: docs/AI_LOG.md, "Magic civilizations"). Most of a Mage's turns at peace still go to
  FfH's free cast (Haste, Dance of Blades; since 2026-12-08 neither is cast: Haste is an aura, Dance
  of Blades Wonder-only, "Spellcasting"), and the barrage fires about 8 times a game: the casts
  that matter come at the end of the turn and in strikes. A
  lasting summon is an army unit with no plan of its own; world spells keep their own timing
  (`world_spells.rs`), and of the defensive ones Sanctuary starts at any war, March of the Trees with
  enemies on our land: a losing war was the wrong moment without an estimate of the invasion coming
  (docs/AI_LOG.md). Civilization mechanics handled and tried: "Civilization-specific"
  and docs/AI_LOG.md (Infernal and Mercurian projects and Armageddon rituals have
  no logic; the Khazad vaults have since, `civs/khazad.rs`; the Sheaim's Planar Gates are valued by their creatures, "Cities", effects in the
  rules' code).
  Casters march to the front in the stacks (once switch `CASTER_STACKS`); a player with two operations at once
  spreads them over both, and a stack too small to join leaves them on their own, so half the
  strikes still find no Mage within range.
