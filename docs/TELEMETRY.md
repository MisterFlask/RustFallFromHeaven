# Telemetry: what the players did, with what, and why

`ffh_core::telemetry` records what each player does (missions, casts, hurries, upgrades,
promotions, deals, wars, cities, combats, builds, techs, civics) and why the AI did it (plans
that hold until they change, decisions with the rule that made them and the alternatives,
cast and war reasons). It covers both AIs (ffh-ai and the C++ AI port, docs/CPPAI.md) and human
players the same way, because the rules record the actions and each AI only adds its reasons.

It only observes. Recording draws no random number and changes no game state, and nothing
reads it back during play, so a game plays the same with it on or off. The test
`crates/ffh-ai/tests/telemetry.rs` checks that every turn's checksum and the final save are
identical. Telemetry is not saved; a loaded game has it off (`ffh resume` turns it on from the
fork with `FFH_TELEMETRY_FILE`).

## Turning it on

```
FFH_TELEMETRY=1 ffh stats --seed 1 ...              # aggregates: "telemetry" in the stats JSON
FFH_TELEMETRY_FILE=game.jsonl ffh stats ...         # also every event, one JSON object per line
python3 crates/ffh-cli/scripts/telemetry.py game.json [more.json ..] [--by side|civ|player]
    [--sections actions,combat,deaths,spells,wars,decisions,intents] [--top 12]
python3 crates/ffh-cppai/scripts/h2h.py ... --telemetry   # head-to-head with the summary per AI
```

`FFH_TELEMETRY` is an `FFH_*` variable, so the run cache keys on it. A run with
`FFH_TELEMETRY_FILE` bypasses the cache (`ffh_agents.py`), because a replayed stdout would not
write the file. The summarizer accepts `ffh stats` output or lists of games (`h2h.py --out`). It
groups players by the AI that played them (the default when both played), by civilization or by
slot, and reports per civilization and game. In a program, set
`g.telemetry = Telemetry::new(Some(writer))` (or `None` for aggregates only) before `game_init`,
and read `g.telemetry_json()`.

Overhead: within run-to-run noise at 300 turns (4 games); the spell scans are the main cost.
A 300-turn mixed game writes about 0.5 MB of events.

## What is recorded

The autopsy's facts (`battle`, `city_fell`, `civ_died` events and the `army` census counts) and
the naval facts (the `sea*`, `ship_built*` and `hammers` counts; the `naval_first`, `sea_fight`,
`unload`, `trip`, `sea_pillage`, `geo` and `coast` events) are described in docs/AUTOPSY.md.

**Counts** (`players.<p>.counts.<category>.<key> = [count, sum]`):

| Category | Key | Sum |
|---|---|---|
| `mission` | mission type pushed (`group_push_mission`) | – |
| `mission_ai` | mission AI tag | – |
| `hurry` / `hurry_pop` | hurry type | gold / population spent |
| `hurried` | what was hurried | – |
| `upgrade_to` / `upgrade_from` | unit types | gold spent |
| `promote` | promotion taken | – |
| `build` | worker build finished | – |
| `built_unit` / `built_building` / `built_project` | type | – |
| `deal` / `deal_gave` / `deal_got` | `n` / trade items | gold for gold items |
| `war_declared` / `war_plan` | war plan type (a war of conquest only: a raid war declared is `raid_war`; a raid war that becomes a war counts here) | – |
| `raid_war` | `declared` (a raid war declared, counted for the declarer's leader, cascades included: docs/RAIDS.md, section 13), `gold` (a raid's take in a raid war, for the raiding army's owner) | – / the gold |
| `raid_war_end` | how a raid war ended: `peace` (a peace treaty, a vassal's master's peace), `quiet` (`RAID_WAR_QUIET_TURNS` quiet turns), `cap` (a side had more than `RAID_WAR_SQUADS` squads on the other's land at a turn's end), `declared` (a war declared on it, or by a cascade), `eliminated` (a side gone); counted for the raider's leader | the turns it lasted |
| `city` | `founded`, `razed` | razed population |
| `city_taken` / `city_lost` | `conquest`, `trade`, `other`, `from_barbarians` | population |
| `tech` | `n` | – |
| `revolution` | `n` | anarchy turns |
| `civic` | civic adopted | – |
| `convert` | religion | – |
| `waypoint` | `sent` (a trained unit set out for its city's waypoint, or arrived at once), `arrived`, `ended` (its owner's order, no way there, its army gone): docs/ARMIES.md, "Waypoints"; a unit killed on the way counts only `sent`, so `sent` can exceed `arrived` + `ended` | – |
| `muster` | `ordered` (a pick placed in a city's queue, or a commissioned army's pool pick), `delivered` (a pick trained and joined to its army, by its city or by the pool), `withdrawn` (a pick taken off, or withdrawn when its muster ended), `dropped` (a pool pick dropped: its muster ended, or its city could no longer train it): docs/MUSTER.md, sections 3 and 6; a pick finished after its muster stopped holding counts only `ordered` | – |
| `commission` | `given` (an army commissioned, by command or on adopting the military civic), `ended` (taken back, or dropped with the civic): docs/MUSTER.md, section 5 | – |
| `attack` | `win`, `loss`, `withdraw`, `undefended` | – |
| `attack_odds` / `attack_odds_exp` | odds decile `00`..`90` | wins / sum of odds (per mille) |
| `attack_vs` | `civ`, `barbarian`, `animal` | wins |
| `defend` | `win`, `loss`, `withdraw` | – |
| `defend_in_city` | `yes`, `no` | defenders lost |
| `kill_by` / `lost_unit` | unit type of the winner / of a combat unit lost (combat, spell, killed) | – |
| `engage` / `engage_def` | the attacker's / the defender's engagements by result: `taken` (the plot fell), `cleared` (the defender's line gone, the plot held: defenders left, or the attacker lost by HP), `repulsed` (the attacker's line gone), `held` (both lines stand after the last round) (engagement combat, docs/ENGAGEMENTS.md) | rounds |
| `engage_rounds` | rounds begun: `0`, `1`, `2`, `3`, `4+` | rounds |
| `engage_slots` / `engage_slots_def` | a side's slots (`00`..`24`) | units committed |
| `engage_force` | a committed attacker's kind (the action of the row it prefers: `STRIKE`, `SHOOT`, `CHARGE`, `SPELL`, `HEAL`, `BOMBARD`, `STAB`) | – |
| `engage_lost_kind` | a killed fighter's kind (its owner's count) | – |
| `engage_withdrew` / `engage_satout` | `att`, `def`: fighters that withdrew / failed the morale check | – |
| `engage_strike` | `n`: engagements with defensive strikes that hit | strikes that hit |
| `engage_missile` | `hit`, `kill`, `miss`: missile strikes (Fireball, Meteor) | – |
| `raid` | `order` (an army took the Raid order: docs/RAIDS.md), `driven_off` (a sally drove it off), counted for the raider; `stripped` (a countryside stripped), counted for the city's owner | – |
| `raid_end` | why a Raid order ended (`a move order`, `an attack`, `its order`, `a muster order`, `driven off`, `the war ended`, `the group left the countryside`, `the group is gone`, `a fleet does not raid`, `the city is gone`, `the city changed hands`, `the countryside is stripped`), counted for the raider | – |
| `raid_sally` | `won`, `lost`, `even`: a guard's sally, by the guard's result, counted for the city's owner | – |
| `raid_take` / `raid_lost` | `overrun`, `contested`: a raid's take, for each raiding army's owner / for the city's owner | the gold / the production and commerce lost |
| `died` | cause | – |
| `casters` | `unit_turns`, `idle_castable` | – |
| `intent_changes` | intent kind | – |
| `vassal` / `vassal_master` | `became`, `capitulated`, `freed`, `formed` (a vassal of one's own cities), `formed_capture` (of a city one captured), `formed_at` (on the new player), `given` (a captured city given to a vassal), `absorbed` (on the master: a civilization that capitulated passed whole to its puppet, docs/VASSALS.md 5.4), `absorbed_into` (on the puppet) / `gained`, `lost` | `formed`, `formed_capture`, `given`, `absorbed`, `absorbed_into`: the cities; `formed_at`: the turn |
| `vote_passed` / `vote_failed` | council resolution (vote type), counted once, on the head councilor's leader (else the first voting member) | – |
| `trade_route` / `trade_route_turn` / `trade_cargo_turn` / `trade_premium_turn` / `trade_caravan_lost_by` / `trade_caravan_lost_at` / `trade_plunder` | trade routes and caravans (docs/TRADE.md, section 10): a route established (`domestic` / `foreign`); each route-turn `open` or the closing reason; each delivering slot's cargo class and premium level (`new` / `cargo`) per turn; a caravan lost by cause (`war`, `hidden`, `barbarians`, `other`) and where (`own`, `foreign`, `unowned`, `water`, `other`); a plunder's `gold` | – / the premium percent / the gold |

`ffh stats` (not telemetry) counts cities by the change of a plot's owner from turn to turn; a
city passed to a vassal without a capture (a vassal of one's own cities, docs/VASSALS.md section 4;
a capitulation into a puppet, `Player::absorbed_by`, section 5.4) is `handed_over` in its JSON, not
`captured_civ`.

The `died` causes are:

- `combat`;
- `spell`: killed during a cast, sacrifices included;
- `mission`: used up by a mission, e.g. settlers, great people, missionaries;
- `upgraded`: replaced by its upgrade;
- `expired`: summons and spell units;
- `scrap`;
- `disbanded`: the unit could not be paid for;
- `killed`: killed by a player outside these causes;
- `reborn`: an immortal reborn;
- `dismissed`: a battle summon dismissed after its battle;
- `sea_attrition`: lost to wear out of range at sea (docs/NAVAL.md, 3.4);
- `intercept`: killed by a warship's interception (docs/NAVAL.md);
- `trade`: a caravan lost (docs/TRADE.md);
- `other`.

Combat odds are the rules' `getCombatOdds` as the battle begins, after defensive strikes. That is
the true chance, not the AI's own estimate. Ranged, air and collateral damage are not counted as
combats.

**Engagements** (docs/ENGAGEMENTS.md: formation battles, always on since 2026-11-03) replace the
duel's `combat` record for land attacks: `attack`, `attack_vs`, `defend` and `defend_in_city` count
every committed unit (an attacker standing at the end: `win`; killed: `loss`; withdrawn or sat out:
`withdraw`; a defender standing or sat out: `win`), so the duel's reports stay comparable;
`attack_odds` is not counted (an engagement has no duel odds). Each kill, a missile strike's
included, counts `kill_by`, the war's kills and a summon's kills, as a duel won does. Ships and
air units keep the duel's `combat` record.

**Spells** (`players.<p>.spells.<SPELL>`): availability, use and effect, per player and spell.

| Field | Meaning |
|---|---|
| `known` | Unit-turns a unit met the spell's unit-side prerequisites at the start of its owner's turn. These are promotions, unit type or class, combat type, civilization, religion and level. For an AI player, a spell that its generic casting leaves out (`allow_ai` off) counts as known and castable, but not as `idle`, and does not make the unit a caster. The lair, equipment and hire spells have no unit-side prerequisites and are never "known"; only their casts count. A spell whose only prerequisite is the civilization (most world spells) counts once a turn, not once per unit. |
| `castable` | Of the `known` unit-turns, those where `canCast` held at the start of the turn. Always 0 for a world spell the player places (Wellspring), which no unit casts. |
| `idle` | Unit-turns that ended with the spell castable by a unit that cast nothing that turn: opportunities passed up. |
| `turns_known`, `turns_castable`, `first_known`, `first_castable` | Per player-turn; the first turn each held. |
| `casts`, `first_cast`, `last_cast`, `by_century` | When it was cast. |
| `reasons` | Casts by the reason the controller gave (`untagged` when it gave none, `nested` for a cast inside another spell, `delayed` for a delayed spell going off, `command` for a human's order, `placed` for a world spell the player places: Wellspring). |
| `value` | Sum of the values the AI gave. |
| `at_war`, `in_city`, `enemies` | Context: the caster's team was at war; the caster stood in a city; units of teams at war with it within reach (summed). |
| `kills`, `damage`, `cursed`, `converted`, `others_buffed` | Effect on others' units within reach: max(spell range, 2) plots, or the whole map for world spells. `cursed`: enemy units that gained promotions. That is a curse's effect, or a blessing that reached enemies too; the rules' blessings reach every unit in range. `converted`: units that changed to the caster's side. `others_buffed`: non-enemy units that gained promotions. |
| `summons`, `summon_kills` | Units the caster's owner gained during the cast, and the combats those summons won later. |
| `buffs`, `healed`, `own_lost` | Effect on our own units: promotions gained, hit points healed, units lost. |
| `world` | A world spell. |

A caster (`casters.unit_turns`) is a unit that knows a spell granted by a promotion.
`casters.idle_castable` counts the casters that ended a turn without casting while one of their
own spells (not a civilization spell) was still castable.

**Wars** (`wars`) are one record per war between two teams, from the declaration to the peace:
- `start`, `end`, `turns`;
- the declaring team (`a`, `a_players`) and the target (`b`, `b_players`);
- `barb` for wars with the barbarians (which start at turn 0);
- `plan`: the declarer's war plan;
- `reason`: the AI's reasons, joined with `; `;
- `cities`, `pop` and `kills` for each side: cities taken, their population, and combats won against the other side.

**Timelines** (`players.<p>.timelines.<kind> = [[turn, value], ..]`) record a plan each time it
changes. **Decisions** (`decisions.<kind>.<choice> = [count, value sum]`) record each choice made,
and **whys** (`whys.<kind>.<rule> = count`) record which rule made it.

**Events**, in the file. Every event carries `t`, `e` and `p`. The kinds are:
- `cast`, `cast_result`, and `cast_state` (`spell`: the cast has no `cast_result`, but the caster, the plots within reach with their units and cities, the owner, the global counter, the timed area effects or the tunnels changed). A world spell the player places (Wellspring) writes a `cast` without a unit, then a `cast_state`;
- `combat`;
- `engagement` (the attacker's: `vs`, the report `id`, `res` (`taken`, `cleared`, `repulsed`,
  `held`), `loser` (`att`, `def`, `none`), `by` (the rule that found it: `Wiped`, `Deaths`, `Damage`, `Even`), `att` / `def` committed, `att_lost` / `def_lost`, `rounds`, `city`, `taken` (the
  launcher moved in), `x`, `y`);
- `war`, `peace` and `war_plan` (wars of conquest; the `wars` list of the summary holds them only;
  `war` carries `standing`, the declaring team's: `unprovoked`, `justified` (it held a casus
  belli), `defending` (a team drawn in on the target's side) or `none` (a war nobody chose, a
  barbarian war; crates/ffh-core/src/casus_belli.rs));
- `raid_war` (a raid war declared: `team` the raider, `vs`, `players`, `vs_players`) and
  `raid_war_end` (`team` the raider, `vs`, `started`, `cause` as in `raid_war_end` above);
- `deal`;
- `found`, `acquire` and `raze`;
- `hurry` and `upgrade`;
- `tech`, `civics`, `religion` and `project` (a city completed a project: `city` its id, `project`);
- `trained` (a city trained a unit, from its queue or for the muster pool: `city` its id, `unit`,
  `res` 1 when the resources the unit asks for were there at that moment, else 0);
- `vassal`, `vassal_formed` (`new`, `cities`) and `vassal_count` (`key`, `n`: the `vassal` counts
  `given`, `absorbed`, `absorbed_into`), and `vote` (a council result: the vote type, its text and
  whether it passed);
- `trade` (each trade count above: `cat`, `key`, `value`);
- `waypoint` (`how` sent / arrived / ended; docs/ARMIES.md, "Waypoints");
- `muster` (`how` ordered / delivered / withdrawn / dropped; docs/MUSTER.md);
- `commission` (`how` given / ended; docs/MUSTER.md);
- `raid_order` (an army took the Raid order: `vs` the city's owner, `x`, `y`) and `raid_take` (a
  raid's take, the city owner's event: `state` overrun / contested, `pct`, `lost`, `raiders`,
  `gold`, `x`, `y`; docs/RAIDS.md);
- `intent` and `decision`;
- `prediction`: an AI estimate resolved by the rules (the prediction ledger, docs/CALIBRATION.md).

Missions, promotions, improvements, buildings and units that no city trained are only counted.

## What the AIs report

| | ffh-ai | C++ AI port |
|---|---|---|
| Intents | `route` and `step`: the grand plan (docs/AI.md, "The grand plan"). `goal`: the victory planner's goal (`Tower`, `Culture`, `Altar`: a lifeboat of its own prepared; `Lifeboat`, `Domination`, `Conquest`, or `none`). `finance`: `ok`, `losing_gold`, `support_heavy` or `structural_deficit`. `war_prep`: the team being prepared against. `campaign`: the city its operation targets. `probe`: the probe a player plays (docs/PROBES.md). Recorded by the rules for every player: `vassal_of` (`team N`, or `free`). | `strategy`: the `AI_STRATEGY_*` flags this turn's decisions used. |
| `production` | The step of `production::decide` that chose it as why (`garrison`, `settler`, `unit_enabler`, `building_interleave`, `caster`, ... or `fallback`; `stronghold_garrison` for a barbarian stronghold; choice `nothing`, why `unaffordable`: nothing left but a soldier the treasury cannot carry). The fortification demand (`fortify.rs`, docs/AI.md "Cities") reads `fortify_building` (the ladder's), `governor_fortify` (a governor's) or `fortify_switch` (`production::emergency` putting the guards' upgrade in front of the build under way). | Why is the unit AI role, `building`, `project` or `process`. |
| `specialty` | The perk an AI city takes for good (`specialty.rs`), each offer with its value as alternatives. |
| `order_write` | Every write to a city's orders (`production_alloc.rs`, docs/AI.md "Who writes city orders"): the choice is the writer (`production`, `emergency`, `trouble_rebuild`, `governor`, `governor_yield`, `governance`, `main_army`, `muster_pick`, `caravan`, `expansion`, `ritual`, `card_ritual`, `world_spell`, `card_units`), why the operation (`push`, `push_empire`, `pop`, `clear_own`, `remove_empire`, `muster`, `muster_remove`, `governed`, `direct`, `barb_list`), the value 1 when the queue changed (else 0). The event's `alts` is an object: `city` (its id), `active` (1: in its owner's turn; 0: outside it, mostly the rules asking for production in the owner's turn processing, after the city produced), `order` (the type the call named; muster picks comma-joined; empty for removals), `before` and `after` (the queue, each order its type, `/` its unit AI for a unit, `E:` before an empire order, `M:` before a muster pick). `vital_signs.py` section 11 counts the conflicts from them. | – |
| `override` | A decision override of `ext.rs` that answered when its point was asked (docs/AI.md, "Where content and probes enter"): the choice is the point (`garrison_quota`, `settlers_allowed`, `war`, `raid_wars`, `civic_cadence`, `free_promotion`, ...), why the override's reason (`probe_rush`, `probe_turtle`, ..., `raiders`, `aggressive`, `spiritual`, `tolerant`, `card_economy`, or the production reason for `military_build`), the value its answer (the quota, 1 or 0, a tech index, ...). Recorded each time it answers, so it counts answers, not departures: an answer can equal the standard value. A probe game writes tens of thousands (`garrison_quota` is asked per city). | – |
| `research` | Why is `value`, `victory_goal` or `escape_costs` (finance's cost-cutting tech); the top four scores are recorded as alternatives. | The choice only (`AI_doResearch` and the rules' requests). |
| `settle_target` | The site: `here`, `walk` or `first_city`, with the top four sites and their scores. | – |
| `settler` | A settler that `hold`s, `wait`s for an escort or a ship, or `fall_back`s, with why (`no_site`: none is left; `claimed`: other settlers go to all of those left; `out_of_reach`: none of the others can be reached; `no_safe_site`; `path_refused`: the walk to its site was refused, for danger on the way; `cannot_found`: it stands on its site and may not found; `wait`: `ship`, in port, or `no_path_to_port`), and an order for one taken off (`drop_order`, why `no_site`, or `out_of_reach` where a settler has stood in that city over 10 turns with no way out; value: the turns it had left). | – |
| `capture_vassal` | A conquered city given to a vassal (`give`; value: the vassal) or forming one (`form`; value: its population), why `costs_more_than_it_makes` (docs/AI.md, "Vassal states"). | – |
| `vassal_offer` / `vassal_asked` / `vassal_taken` | Offers to become a vassal (`vassal` or `refused`; why `hopeless`), answers when asked (`agreed`, `refused`), and answers as the master (`accepted`, `refused`; why `take`, `their_wars`, `conquer_instead`). The value is the other team. | – |
| `capitulation` | A capitulation due to us, each turn (docs/VASSALS.md, section 7): `demanded`, or `conquer_instead`. The value is the loser's team. | – |
| `war_prep` / `peace` | `territory` (with every target that passed the gates and its score), `dogpile` (the target's other enemies counted) or `victory_plan`; peace as `want_peace`, `cash_out` or `quiet_war`, `fight_on` for a cash-out refused while our army is at their next city, `march_on` for one not offered while our operation against them is under way (`campaign::under_way`: the target city, the turns of war, and the turns to its ring as `eta`; only where the peace could be offered), and `march_on_refused` for their peace refused for the same reason (`judge_offer`; only where it would have been taken). | – |
| `war_drop` | A prepared war dropped at the declaration's re-check, by the test it failed (`power`, `not_takeable`, `unreachable`, `friend`, ...). | – |
| `vote` / `election` | Each council vote (`<VOTE>:yes`, `:no`, `:abstain` or `:defy`; `secretary` with `self`, `other` or `abstain`), and the head councilor's proposal (`pass` or `repeal`, the value its gain). | – |
| `missionary` | `abroad`: a unit-turn a missionary heads for a foreign city (`no_religion` or `other_religion`). | – |
| Cast reasons | The context given to `magic::cast`: `attack` (before an attack), `turn` (the value-based end-of-turn choice), `turn_ffh` (FfH's own fallback choice), `barrage` (damage and summons at the start of the turn, `casting::barrage`), `teach`, `buff`, `summon`, `civ`. Content adds its own: `world_spell`, `world_action`, `world`, `card`, `familiar`, `delve`, `resurrection`, and one per unit or card spell (`pirate_cove`, `loki_disrupt`, `rantine_convert`, `false_colours`, `powder_charge`, `raise_cairn`, `wheeled_city`, `gilded_legion`). | The routine that cast: `end_turn_spells`, `mage_cast`, `summon_cast`, `buff_cast`, `direct_damage_cast`, `movement_cast`, `ai_mage_turn`, `feastingmove`, `lokimove`, `rantinemove`, `govannonmove`, `build_pirate_cove`, `do_turn_units_post`. |
| `stranded` | Armies stranded overseas (docs/AI.md "Armies stranded overseas"): `pickup_board` (`idle`), `pickup_request` (`overseas`), `to_port` (`overseas`), `no_port`. The transport sailing for a waiting army (`pickup_sail`) and an army walking home in boats (`boats_home`), both `naval.rs`, are logged under it too. | – |
| `reserves` | A field stack's turn as a reserve in a war (`reserves.rs`; docs/AI.md, "Reserves"): `relieve_far` and `reinforce` (why `land` or `boats`), `look` (`no_known_city`); the value the stack's units. | – |
| `army_job` | Each army group's turn by the job it ended in (`military::JobKind`: `DefendCity`, `Besiege`, `Heal`, `Idle`, ...; docs/AI_ARCHITECTURE.md, 3a), why `war` (its owner at war with a civilization) or `peace`, the value the group's units (0: the group is gone). Section 6.6's army-turns with no job at war: the `Idle` share of the `war` rows. The `military` decision `heal_split_kept` (value: the units) counts the healthy part of a heal split that stays in its stack's operation. | – |
| `alloc` | The military allocator's relief job (choice `relieve`; `military_alloc::relieve`; docs/AI_LOG.md, "Siege relief"): each city of ours with a besieger next to it, every turn. The why: `outmatched` (everything in reach has less than the besiegers' force: nothing sent), `none_in_reach`, `short` or `filled` (groups sent; `filled` when our soldiers there reach twice the besiegers' force), `enough` (the city's own soldiers have it); the value the units sent. Its `alts`: `city`, `x`, `y`, `enemy` (the besiegers' force, the rules' `crusade_unit_force`), `barb` (every besieger is a barbarian), `here` (our soldiers in the city, its guards not counted), `inside` (those that are no stack's), `have` (with the groups sent), `reach` (with every group offered within 5 turns), `offered_groups`, `chosen_groups`, `far` (the turns of the farthest group sent), `invested`, `chosen` (`[units, turns, source, x, y]` for each group). `vital_signs.py` section 6 reads it ("Cities with an enemy soldier next to them, by force"). The military allocator's defence job (`military_alloc.rs`; docs/AI_LOG.md, "The military allocator's defence job, bounded"): each struck city of ours whose `lost` reaches the alarm (with telemetry on, every struck city is priced, a group offered or not; the plan is the same). The choice `defend`, why `filled`, `short`, `no_gain` or `none_in_reach`, the value the units sent. The event's `alts` is an object: `city`, `x`, `y`, `eta`, `floor`, `ceiling`, `lost`, `lost_with_offered` (all the groups offered), `lost_with_chosen`, `lost_with_all` (every unit of ours in reach, offered or not), `offered_groups`, `chosen_groups`, `besieged`, `pop`, `by` (the units in reach and their defense power by where they stood: `field`, `op_gather`, `garrison_spare`, `op_moving`, `garrison_last`, `garrison_walking`, `in_struck_city`, `other`) and `chosen` (each group sent: its units, the turn it stands in the city, where it stood). The `military` decision `alloc_defend` (why `field` or `garrison`, the value the group's units) is each turn of a group the plan sent. | – |
| Other decisions | Recorded with the module that decides, choices and whys as named there: `forecast` (`lib.rs`: the turn's battle forecasts, `calls` asked for and `played`, as values), `siege` (`units.rs`: a move refused to keep an investment, `hold_investment`), `naval` (`warships.rs`: a ship sent `to_port`, `out_of_range` or `wear`), `military` and `attack_rule` (`military.rs`, `campaign.rs`), `raid_war` (`campaign.rs`, `diplomacy.rs`, `units.rs`), `caravan` (`caravans.rs`), `warship` (`warships.rs`), `invasion` (`naval.rs`; with switch `INVASION` off the fleet's `fleet_wait`, `fleet_sail` and `fleet_escorted` are `military` decisions, and the why of `fleet_wait` names what holds it: `units_coming`, `units_need_ship`, `training`, `training_needs_ship`, `war` or `to_staging`; its `alts`: `required`, `landed`, `room`, `ships_coming`, `walking`, `training`), `threat` and `oracle` (`predict.rs`), `commission`, `muster` and `empire_order` (`armies.rs`, `governor.rs`), `disband` (`finance.rs`), `outpost` (`outposts.rs`), `ending` (`ending.rs`), `caster_role` (`casters.rs`), `gold_give` (`trade.rs`: each gold payment the AI builds, a peace tribute, a resource bought (`resource_buy_per_turn`: with gold a turn), a war bribe or the difference between two maps (`map_trade`), as `<kind>_full`, `_cut` or `_none` against the gold the deal asks, its `alts` `wanted`; the value the gold paid). | – |
| War reasons | `territory (power ratio R, needed N)` or `victory plan (why)`, then at the declaration `army ready after N turns: army A of B` (or `waited long`). | `AI_doWar maximum war`, `limited war` or `dogpile`, each with its start value. |

## Adding telemetry

- **Rules side:** add a `tel_*` method in `telemetry.rs` and call it behind
  `if self.telemetry.on()`. It may only read state. Never call anything with a side effect: not
  the RNG, not a cache that a later rules or AI call would see (path finders, AI caches), not an
  AI method. The C++ AI port's strategy flags are read from its cache for this reason, not
  recomputed.
- **AI side:** `g.tel_intent(p, kind, || value)`, `g.tel_decision(p, kind, choice, why, value, || alts)`,
  `g.tel_cast_reason(u, reason, value)` just before a cast, and `g.tel_war_reason(t, target, || reason)`.
  Build values only inside the closures or behind `g.telemetry.on()`, so play costs nothing
  when telemetry is off. These calls only record; nothing that changes play may depend on
  telemetry being on.

## Limits

- Spell availability is sampled twice a turn: at the start of the owner's turn and at its end.
  A spell that becomes castable only after the unit moves, and is then cast, shows more casts
  than turn-start `castable`. `idle` is the measure of opportunities passed up.
- Spell effects are measured within max(range, 2) plots of the caster. A Python spell that
  reaches farther is undercounted. Buffed units are not followed into their later fights.
- Kills in war records are combats won; units killed by spells are not attributed to a war.
