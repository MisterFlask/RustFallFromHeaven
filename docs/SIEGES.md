# Sieges and guards

The owner's design (2026-11-04) for taking cities under engagement combat (docs/ENGAGEMENTS.md)
gave walled cities **Sentinels**, wall sections that fought in the defender's front row, and made a
siege stop the city's healing. On 2026-11-30 the owner replaced the Sentinels with a **guard
squad** in every city: "turning garrisons into straightforward 5-man squads that get upgraded with
wall type. Starting garrison in every city is five of an immovable Town Guard (strength 2 lol)";
"this replaces the adding of sentinels to existing armies". Claude (the lead) chose the defaults
for the points the owner left open; the owner accepted them in advance and may overrule them.
Marked **(default)**: a value or rule chosen for a gap, open to change when it plays badly.

Why: under formation battles a well-held city hardly fell. The plot falls only when no defender is
left, a battle (of three rounds then) kills a few units a side, and between battles the defenders healed
20% a turn in the city while the besiegers healed 5%. City defence only cost the attacker slots, in
steps of 25 points that a bombard rarely crossed. The Sentinels (2026-11-04) made the walls
something on the field that a siege wears down; the guards (2026-11-30) do the same with ordinary
units, in every city, walled or not, so that no city falls to the first unit that walks in and a
wall building raises the city's last line.

**For a reader who knew the Sentinels.** Until 2026-11-30 a city with a wall building had two
Sentinels: not units, but fighters the engagement added at set-up in fixed front-row cells on top
of the defending squad, intercepting SHOOT and SPELL down their lanes, repaired by the city at 10%
a turn, breached rather than killed. A city without walls had none. Now every city has five
guards, real units that stand in their own squad, fight last, die and are mustered again; the
wall building sets their type. `UNIT_SENTINEL`, the buildings' `sentinels`, `SENTINEL_REPAIR_PERCENT`,
the field's Sentinels (`battle_sentinels`, `battle_sentinel_defense`) and every interception and
"Sentinels first" rule are gone.

Code: `crates/ffh-core/src/city/guards.rs` (what a guard is, the city's guard type, founding,
change of owner, muster, type change, and the exemptions' helpers: `unit_is_city_guard`,
`city_guard_units`, `unit_guard_city`, `city_guard_defense`, `city_guard_type`, `city_fill_guards`,
`city_remove_guards`, `city_do_guards`, `city_sync_guard_type`, `player_num_city_guards`);
`crates/ffh-core/src/engagement/siege.rs` (the siege test, the bombard's damage);
`crates/ffh-core/src/army/squad.rs` (the body `SquadBody::Guard`); `unit_heal_rate`, `unit_bombard`,
`city_is_bombardable`, `city_bombard_hurts`, `group_get_bombard_turns`, the city's turn and
`player_acquire_city`. Data: the guard unit types and the unit key `city_guard` (`units.jsonc`),
`guard_unit` and `guard_muster_change` on buildings, `CITY_GUARDS`, `GUARD_MUSTER_PERCENT` and
`SIEGE_BOMBARD_FLOOR_PERCENT` (`rules_defines.jsonc`). The exemptions are written where each
rule lives (`unit_can_move`, the refusals `ScrapRefusal` / `UpgradeRefusal` / `LoadRefusal` /
`SpellRefusal::CityGuard`, `unit_is_immune_to_capture`, `unit_heal_rate`,
`player_calculate_unit_cost_breakdown`, `city_no_military_percent_anger`, the barbarians'
counts in `game/world.rs`), each naming the guards. Tests: `crates/ffh-core/tests/guards.rs`
(the life cycle and every exemption), `crates/ffh-core/src/engagement/siege_tests.rs` (guards in
a battle and under a bombard), `crates/ffh-core/tests/sieges.rs`, `crates/ffh-data/tests/guards.rs`;
the harness checks the guards' invariants every turn of every stress game
(`ffh_harness::check`: a guard stands on a city of its owner, in no army, at most `CITY_GUARDS`
a city, of the city's type unless a type change waits for a siege to end).

## Guards

**What they are.** Every city has a **guard squad**: up to `CITY_GUARDS` (5; never more than
`ENGAGEMENT_SQUAD_PLACES`) **guards**, real units of a type set by the city's wall building. A
guard has a unit id, stands on the city's plot, shows in every list of the plot's units, is hit by
spells and collateral as any unit, and defends. It never leaves the city. A unit type is a guard
type when its `city_guard` (`UnitInfo::city_guard`, a rank) is above 0
(`Game::unit_is_city_guard`).

| Type | Rank | City has | HP | Attack | Defence | Magic defence | Rows (front / middle / rear) | Row order |
|---|---|---|---|---|---|---|---|---|
| Town Guard (`UNIT_TOWN_GUARD`) | 1 | no wall building | 60 | 20 | 20 | 15 | STRIKE 2 / 1 / 1 | front, middle, rear |
| Palisade Guard (`UNIT_PALISADE_GUARD`) | 2 | a Palisade | 60 | 30 | 30 | 22 | STRIKE 2 / 1 / 1 | front, middle, rear |
| Wall Guard (`UNIT_WALL_GUARD`) | 3 | Walls or a Wall of Stone | 60 | 30 | 30 | 30 | SHOOT 1 / 2 / 2 | middle, rear, front |
| Treant Guard (`UNIT_TREANT_GUARD`) | 4 | the Living Walls (a card) | 90 | 100 | 30 | 30 | STRIKE 1 / 1 / 1 | front, middle, rear |

The Palisade Guard has the Warrior's sheet; the Wall Guard the Archer's (accuracy 95, evasion 5)
with HP 60 in place of the Archer's 40. Every guard type is `DOMAIN_IMMOBILE` with 0 moves,
`only_defensive`, `no_defensive_bonus`, `no_experience`, `UNITAI_CITY_DEFENSE`, cost -1 (never
trained), and has no military support, military happiness, culture garrison, power, asset, XP
values, upgrade or weapon tier.

- **Which cities.** Every city: barbarian cities, outposts and the cities of players that entered
  late included.
- **Their type** is the guard type of the highest rank among the Town Guard (the type of rank 1,
  found at load) and the `guard_unit` of each building the city has (`guard_unit` on
  `buildings.jsonc`; a tier variant inherits its Standard building's). Palisade: Palisade Guard.
  Walls and Wall of Stone: Wall Guard. The Living Walls: Treant Guard. The Free City Charter's
  building: Wall Guard. No civilization has a wall building of its own.
- **Founding.** A city that is founded (a settler, a barbarian city the rules create, any other
  founding that is no change of owner) starts with all its guards, whole.
- **A change of owner** (conquest, trade, gift, culture flip, liberation, a vassal's hand-over, a
  spell): the old owner's guards are removed without any kill effect (no kill event, no capture,
  no XP, no fallen record for Resurrection); the new owner's city starts with **none** and its
  muster progress at 0. The one exception is the Free City Charter, which fills the new Free
  City's guard squad at once **(default)** (docs/CARDS.md). A razed or destroyed city's guards are
  removed the same way.
- **Muster** (`City::guard_muster`). At the city's turn, when the city has fewer than
  `CITY_GUARDS` guards, is not in occupation (`city_is_occupation`) and is not besieged
  (`city_is_besieged`), its muster progress grows by `GUARD_MUSTER_PERCENT` (50) plus its
  buildings' `guard_muster_change`; for every 100 reached one guard of the city's type is created
  whole and the progress loses 100. So one guard every 2 turns, five in 10; the Legendary Palisade
  (+50) and the Free City Charter's building (+50) give one every turn. A full squad has progress
  0. A besieged port whose harbour is open musters at `PORT_SIEGE_HEAL_PERCENT` (50) of the rate.
  An occupied city musters none, so a conquered city has no guards until its occupation ends;
  guards a city already has when it falls into disorder stay.
- **Type change** (a wall built, bought or lost, a Wall of Stone ending): the living guards become
  the city's current type, each keeping its damage percent, at once when the city is not
  besieged, else at the first city turn on which it is not besieged (an open harbour does not
  help here). The old units are removed without kill effects; it is no upgrade and costs nothing.
  At the city's turn the type change comes first, then the muster (`city_do_guards`).
- **Created by the rules only**, never through the city's production, so a guard gets no
  production XP and no building's promotions. A city's guards are one selection group, asleep, on
  the city's plot.

**What a guard cannot do.**

- **It never moves or is moved**, whatever its moves (a Haste does not make it ready): it never
  attacks out, sallies, withdraws or flees, and is not pushed, bumped, teleported or carried; an
  effect that moves every unit of a city's plot skips guards. It cannot be loaded, gifted,
  disbanded, upgraded (by gold or a spell), given a mission or automation, or join a group, an
  army or a garrison.
- **It is never captured or converted**: Domination and every other effect that changes a unit's
  owner skips it; killing one creates no slave and no unit made from kills; it never betrays.
  When its player dies its guards are removed, not handed to the barbarians.

**What a guard is exempt from.**

- **No upkeep**: each guard is one free unit in the unit cost (as summons and caravans are), and
  the rules never disband one for lack of gold.
- **No XP** either way (below, "XP").
- **Not counted** for power, assets, score, military happiness, culture-revolt resistance,
  investment's count of defenders (below), the barbarians' density counts (docs/BARBARIANS.md: a
  barbarian city's guards are subtracted, so they spawn no fewer bands), or any rule's "number of
  units" threshold.
  TODO(lead): list the "number of units" thresholds that skip guards (the world spells and others the code survey found).
- **The no-defender anger**: a city with a living guard has none **(default)**. Guards give no
  other happiness.
- **Hunger and Starvation**: a guard takes no Starvation damage and is not starving in a battle.
  Its healing follows the one-enemy siege test: none while its city is besieged (a besieged port
  with an open harbour: `PORT_SIEGE_HEAL_PERCENT` of what it would heal), otherwise as any unit in
  its own city.

**They grow with the city's defence** (the owner's rule for the Sentinels, kept): a guard's max HP,
defence and magic defence are times (100 + D) / 100, D the total defence of the city it stands in
(`city_total_defense`: buildings, culture level, the player's modifier, FfH's range defence; never
below 0). For defence and magic defence it is one more term of the summed percentage
(`TermSource::CityDefense`, shown in the battle log and the preview); for HP it goes through
`unit_engage_max_hp`. A unit's damage is a percent of its max HP, so a change of defence scales a
guard's HP without healing it. No fortification, hills, feature or terrain term applies to a guard.
Worked example: a Developing city with Walls (D 45) has Wall Guards of 87 HP (60 x 145%), defence
43.5 and magic defence 43.5. A city without walls grows its Town Guards by its culture defence the
same way.

## Squads

Every battle is one squad against one squad, 5 places a side on 3 lanes (the owner's decision,
2026-11-21; docs/ENGAGEMENTS.md, "Squads"). A city's guards stand in their own squad, the body
`SquadBody::Guard(city)`, ranked after the garrison and before loose units; no other unit (hero,
summon, garrison unit) can be put in it, and it is always Auto (the auto formation): the squad
commands that move, rehome, switch off Auto or sort a squad refuse or skip guards **(default)**.

- **Guards fight last.** A squad made only of guards defends only when no other squad of the
  defenders on the plot can fight: the soldiers fight first, in the order the rule already gives
  them (docs/ENGAGEMENTS.md, "The defending squad"), and the guard squad is the last line. The
  plot falls only when no defender is left, guards included.
- In a battle guards are ordinary fighters: placed by the auto formation, knocked back, healed,
  feared and hit like any unit. Nothing stands on top of the defending squad.
- A guard squad never attacks and is never part of the city's sally force (docs/RAIDS.md).
- A city with no guard and no soldier left (one just taken, before its occupation ends) falls to
  the first unit that moves in, as any undefended city.

## Siege

**Besieged** (the owner's rule: "if there are hostile units nearby"): a city is besieged while a land
plot next to it holds a land unit at war with the city's owner (`unit_is_enemy`, so barbarians,
animals and hidden-nationality units count), with strength above 0, that the city's team sees
**(default)**. A pure test of the map (`Game::city_is_besieged`, `city_besiegers`): no state, nothing
saved. A lone enemy counts; the defender can sally out and kill it. The units of an army holding
a Raid order on the city are not besiegers of it (docs/RAIDS.md: raiders are dispersed): they
neither stop its healing and muster nor count toward investment. A great-person card adds one
case (docs/CARDS.md, the Siege Colossus): a unit with `bombard_besieges` that bombards the city
(from up to its `bombard_range`, 2 plots) makes it count as besieged until the city's next turn
(`City::besieged_by_bombard`, cleared at the city's turn after the guards' step). Other cards
change a city's guards: the Living Walls make them Treant Guards (`guard_unit`), the Arcane
Fortress halves the damage they take from bombards, BOMBARD and SHOOT (`guard_ranged_resist`).

**What a siege does:**
- **Units do not heal from the city** (the owner's rule): on a besieged city's plot a unit's heal
  loses `CITY_HEAL_RATE` and the city's buildings' heal **(default)**. Its own extra heal
  (promotions, a race's regeneration) and the medics on and beside the plot still work.
- **Guards do not heal** and **fallen guards do not return**: no muster and no change of guard
  type while the city is besieged.
- **A port relieved by sea** (docs/NAVAL.md, 4.5): a besieged city whose harbour is open (a sea it
  touches is not closed to its team) heals its units by half the city's own heal
  (`PORT_SIEGE_HEAL_PERCENT`), and its guards heal and muster at that share of their rate; besieged
  and blockaded, or on no sea, as above. The type change waits for the siege to end, harbour or not.
- **It shows** (the owner's request): the city's banner and the city screen say it is besieged; a
  unit in a besieged city says it does not heal from the city.
  TODO(lead): how the banner and the city screen show the guard squad (its count, type and damage, the muster's progress).

## Investment and garrison starvation

**Built** (owner's design from TODO.md; until 2026-11-29 specified in docs/SUPPLY.md 3.1, as of
`b7dade1d`; kept when supply lines were removed, 2026-11-29 **(default)**). The one-adjacent-enemy test above still controls city healing and the guards' healing and muster;
Hunger and Starvation need investment. Code: `crates/ffh-core/src/city/siege.rs`. Tests:
`crates/ffh-core/tests/sieges.rs` and the siege tests of `crates/ffh-play`.

**Investment.** The city saves `siege_turns` and `siege_relief_turns` (save format 42). At the
start of its owner's turn, before units heal (`Game::player_update_city_sieges`), it counts one
turn when it is invested and its harbour is not open (`Game::city_siege_counts`):

- adjacent land plots hold visible, non-animal land combat units at war with the city's team
  (`Game::city_investment_besiegers`);
- their number is at least 3 and at least half the city's defending land combat units, rounded up
  (`Game::city_investment_required`, `Game::city_is_invested`);
- the harbour is not open (docs/NAVAL.md 4.5).

Defenders are the city's team's land combat units physically on its plot, including armies,
heroes and casters (`Game::city_investment_garrison`); guards are not land units and are not
counted. Assignment to an army or garrison changes neither count. Dead units, cargo,
noncombatants and animals do not add to either force. Bombard-only siege does not invest a city.

**The counter** (`Game::siege_state`, `Game::city_siege_state`: `SiegeState::Fed`,
`Hunger { turn, of }`, `Starvation`):

| Counter | State | Effects on every unit standing in the city |
|---|---|---|
| 0 | Fed | none |
| 1 to `SIEGE_HUNGER_TURNS` (2) | **Hunger** | no healing of any kind (`Game::unit_is_siege_hungry`) |
| above | **Starvation** | as Hunger; at the start of each of its owner's turns the unit loses `STARVATION_DAMAGE_PERCENT` (10) % of its full HP, never going below `STARVATION_FLOOR_PERCENT` (25) % of it (a unit already below is not healed up to it; `Game::player_siege_starve_units`); it deals `STARVATION_DAMAGE_DEALT_PERCENT` (-25) % damage in a battle (`Game::unit_is_starving`) |

Every physical unit standing in the city is affected, including units in no army, civilians,
heroes, casters, ships and barbarians, except its guards. Hunger blocks all healing there,
including spells, promotion healing and battle healing. Starvation never kills. Guards are exempt
from Hunger and Starvation **(default: the Sentinels' exemption, kept)**: they take no Starvation
damage, are never starving in a battle, and their healing uses the one-enemy siege test alone
(above, "Guards"), which a siege that hungers a city fails anyway.

The battle effect goes through the engagement's pre-battle hook (`engage_pre_battle`:
`BattleEffect::Dealt`, every hit of the fighter); the attack preview lists the units
(`EngagePreview::starving`) and the battle log has a `LogEvent::Starvation` line before the morale
check.

**Relief.** A turn without investment, or with an open harbour, pauses the counter. The second
consecutive such city-owner turn resets it. Renewed investment increments the paused counter and
clears the relief streak. Healing and the battle modifier persist through the first relieved
turn. Capture transfers both counters with the city.

**Leaving.** A unit leaving the city loses its city-based effect and keeps the HP it lost. An
attack launched from the city carries its Starvation penalty into that battle; there is no
separate sally rule. Bombarding stops at its 50% HP floor; starvation can continue to 25%, and
neither effect heals a unit already below its floor.

**What the player sees.** The city banner, city screen, compact city panel, unit panel and hover
show the counter and state for both sides while the city is visible. A movement preview states
`Ends the siege of Vallus (turn 7, Starvation).` Moving or routing away asks for confirmation only
past Hunger; Cancel leaves the game untouched. The counter still needs two relieved turns to clear
after an approved withdrawal. Messages to the city's owner, at the city: `Vallus: Hunger: turn 1 of
2. No healing.`, `Vallus: Starvation: -10% HP a turn (to 25%), -25% damage dealt.`, `Vallus: Siege
hunger cleared after two relieved turns.` Stages: `siege-hunger`, `siege-starvation`,
`siege-relief` and `siege-attacker`.

**AI.** An investing force holds enough soldiers in place (`stranded::may_leave_investment`), but
may assault the city or relieve an invested home city. Invested home cities request nearby relief
even during a campaign. Garrisons may attempt locally winning sorties at their normal attack-odds
threshold even while below their ordinary quota. Staged tests cover these choices; this rules
change has no AI win-rate gate (CLAUDE.md).

## Armies held in an invested city

**Built** (the owner's decision, 2026-11-23; until 2026-11-29 in docs/SUPPLY.md 3.2, as of `b7dade1d`; kept when supply
lines were removed, 2026-11-29 **(default)**). A land unit
of a land army, not cargo, standing in an invested city of its team (`city_is_invested`, the test
above, open harbour or not) is **held** (`Game::unit_siege_hold`, `Game::group_siege_hold`): until
the investment ends, its group's path out of the city must be an attack, a step onto a plot
holding a visible enemy defender (a sally). Entering the city is allowed, so a relief army that
goes in is held too. A unit that is not in an army (a garrison, a hero) is not held. Rules effects
that move a unit (routs, bumps, spells, teleports) are not voluntary moves and still move it. The
test is in the path finder's step (`path_valid_step`, run for a held group), so the human's moves,
the AI's and the client's path preview agree.

The army's panel and the Armies screen say `Besieged in Vallus: moves only to attack until the
siege lifts.` (the army's `held`); a path query out of the city that is no attack is refused with
the same words (`held`), shown in the path's tooltip in place of `No path`. The AI gives a held
army no special handling: the path finder refuses every move out but an attack, so its moves are
attacks on the besiegers or none.

## Bombarding

**A bombard hits every guard and every soldier** (the owner's rule). The unit types with a
bombard rate are unchanged (Catapult 15, Battering Ram 25, Trebuchet 25, Cannon 20, Dwarven Cannon
30, Hill Giant 15, Trireme 10, Frigate 20, Man-o'-War 30; Accuracy +20). It stays one of the unit's
attacks this turn and costs a move.

- **Guards** **(default)**: each living guard takes the bombard rate, less the walls' bombard
  defence (25 for Walls and Wall of Stone; none against `bIgnoreBuildingDefense` units), less its
  city's `guard_ranged_resist`, in percent of its max HP. A Catapult against Walls: 11% each; a
  Cannon: 20%. There is no floor: a bombard can kill a guard, an ordinary unit death by the
  bomber's owner, with no XP and no capture.
- **Soldiers** **(default)**: every land unit on the city's plot at war with the bomber takes half
  the rate, less its collateral protection (Drill); a bombard never takes a soldier below
  `SIEGE_BOMBARD_FLOOR_PERCENT` (50) of its HP, so bombarding alone kills no soldier. A guard is no
  land unit and is not hit twice.
- A city can be bombarded while a guard lives or a soldier is above the floor
  (`city_is_bombardable`, `city_bombard_hurts`); `group_get_bombard_turns` counts the turns to kill
  the least damaged guard. Civ4's city defence damage (`City::defense_damage`) is no longer what a
  bombard changes. The message: `{name} bombarded: {n} guards and {m} defenders hit ({pct}%)`.
- **Powder Charge** (a card, docs/CARDS.md): next to a city at full war with living guards, the
  Charge is used up and every guard of the city is killed; no battle **(default)**.

## XP

**Each kill's XP is shared equally** (the owner's rule: "each unit in a combat takes an equal share
of any given kill"), in every engagement, not only sieges; it replaces the split by damage dealt.

- **The kill's XP**: the value for the killer against that victim,
  `clamp(xp_value(v) x Dv(v <- k) / A(k -> v), MIN, MAX)` **(default)**.
- **Who shares**: the killing side's committed units that did not sit out and are alive after the
  battle, withdrawn ones included; never a guard.
- **Fractions** **(default)**: shares are in hundredths; each unit keeps what is below a point
  (`Unit::xp_carry`) and whole points go to its experience (`unit_change_experience`, its caps and
  modifiers as before). The remainder of the division goes to the killer (if it shares), else the
  first sharer, so a kill's XP is never lost or multiplied.
- **Guards neither give nor gain XP**: killing a guard gives no XP, a guard is never a sharer, and
  Spirit Guide and other XP gifts skip guards. A guard is no `fodder`: no unit is created from
  killing one.
- Withdrawal XP is unchanged.

## AI

A rules change is not gated on the AI (CLAUDE.md, "AI changes"); what it does:
- a city's guards are ordinary defenders to its moves: moving into a city with a living guard is
  an attack;
- its siege units bombard a city before its stack attacks: the pre-attack bombard-first in
  `group_attack_force` counts the turns to kill the least damaged guard (`group_get_bombard_turns`);
- its field attacks and strikes are decided on the rules' battle forecast (docs/AI.md, "On the
  forecast"), which fights the guards themselves;
- in a strike its siege engines wait while the rules would turn their attack into a bombard
  (`campaign::attack_would_bombard`, as `group_attack_force` does: an AI group's bombard turns 1 to
  7), and `bombard()` orders the bombard whenever the mission's own test allows it.

TODO(lead): how the siege operation's gather, march and step-in decisions (`covers`, `ok_all`, `ok_near`), the target's score, `military::field_sim` and the crusade Host's cover judge a city's guards now (the duel model's `combat_sim::wall_cut` stood in for the Sentinels).
TODO(lead): how the AI counts its own guards in its garrison quota, and how barbarian bands press on at a guarded city.

## Measured

TODO(lead): re-measure with the rules as built.

The battles lab (`ffh battles`, 2026-11-30, 300 runs a line; a new city with no culture, the
attackers pressing on to three battles), measured with stand-in units before the rules were built.
Taken / repulsed / held:

| Guards | Attackers | Taken | Repulsed | Held |
|---|---|---|---|---|
| 5 Town Guards | 4 Skeletons | 41% | 15% | 43% |
| 5 Town Guards | 4 Warriors | 27% | 33% | 39% |
| 5 Town Guards | 3 Warriors, 1 Archer | 8% | 68% | 23% |
| 5 Town Guards | 4 Axemen | 76% | 0% | 22% |
| 5 Town Guards | 4 Goblins | 0% | 96% | 4% |
| 5 Town Guards | 4 Lizardmen | 0% | 49% | 51% |
| 5 Town Guards | a starting field squad (3 Warriors, Slinger, Apprentice) | 74% | 5% | 20% |
| 5 Palisade Guards (Palisade +10%) | 4 Warriors | 0% | 95% | 4% |
| 5 Palisade Guards (Palisade +10%) | 4 Axemen | 11% | 51% | 37% |
| 5 Palisade Guards (Palisade +10%) | 3 Axemen, 2 Archers | 9% | 37% | 53% |
| 5 Palisade Guards (Palisade +10%) | 3 Champions, 2 Longbowmen | 97% | 0% | 2% |
| 5 Wall Guards (Walls +25%) | 4 Axemen | 0% | 78% | 20% |
| 5 Wall Guards (Walls +25%) | 3 Axemen, 2 Archers | 1% | 69% | 29% |
| 5 Wall Guards (Walls +25%) | 3 Champions, 2 Longbowmen | 46% | 2% | 51% |
| 5 Wall Guards (Walls +25%) | 5 Horsemen | 52% | 8% | 39% |

Why HP 60: the Town Guard lines against the band of Skeletons gave the city taken 70% with HP 50
and 98% with HP 40, so the Town Guard has the Warrior's 60 HP. With the Archer's 40 HP the Wall
Guards did worse than the Palisade Guards against melee, so every guard type has 60 HP.

## Open

- Telemetry of sieges (turns besieged, guards killed, bombard damage) is not counted yet.
- TODO(lead): how the client shows a city's guard squad (the battle field's art for the guard types, the keyword `KEYWORD_GUARD`, screenshots).
- The Town Guard's numbers are set by the lab lines above, measured before the rules were built;
  they are to be checked against played games.
