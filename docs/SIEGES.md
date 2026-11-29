# Sieges and Sentinels

The owner's design (2026-11-04) for taking cities under engagement combat (docs/ENGAGEMENTS.md),
with the defaults Claude proposed for the points the owner left open, accepted the same day, and the
owner's addition while it was built: Sentinels intercept the arrows and spells aimed past them.
Marked **(default)**: a value or rule chosen for a gap, open to change when it plays badly.

Why: under formation battles a well-held city hardly fell. The plot falls only when no defender is
left, a battle (of three rounds then) kills a few units a side, and between battles the defenders healed
20% a turn in the city while the besiegers healed 5%. City defence only cost the attacker slots, in
steps of 25 points that a bombard rarely crossed. Now the walls are something on the field that a
siege wears down, and a siege stops the city's healing.

Code: `crates/ffh-core/src/engagement/siege.rs` (the Sentinels' count, values, damage, repair, the
siege test, the bombard's damage); the engagement's set-up, post-battle steps, slots, auto
formation and resolver (`engage.rs`, `apply.rs`, `slots.rs`, `arrange.rs`, `formation/mod.rs`'s
`Fighter::fixed`); `unit_heal_rate`, `unit_bombard`, `city_is_bombardable`,
`group_get_bombard_turns`, `unit_can_move_into`, `group_attack_engage`, the city's turn and
`player_acquire_city`. Data: `sentinels` on buildings, `UNIT_SENTINEL`, `SENTINEL_REPAIR_PERCENT`
and `SIEGE_BOMBARD_FLOOR_PERCENT` (`rules_defines.jsonc`). Tests: `crates/ffh-core/tests/sieges.rs`.

## Sentinels

**What they are.** A city with a wall building has **Sentinels**: wall sections that fight in the
defender's front row. Not units: no unit id, no upkeep, no map presence, never moved, never in an
army; the city holds their damage and the engagement adds them as fighters at set-up, after the
units (`Setup::sentinel_range`). The name avoids "garrison" (the armies' city garrisons, Civ4's City
Garrison promotions).

- **Which cities.** A building's `sentinels` (`buildings.jsonc`) gives the count; a city has
  the most any of its buildings gives, not the sum. Palisade, Walls and Wall of Stone: 2
  **(default)**. An occupied city (`city_is_occupation`) has none fighting.
- **Their values** are `UNIT_SENTINEL`'s (`units.jsonc`; never trained or placed, so its
  name, role and rows reach the battle screens like any unit type's): its stat sheet (HP 50, 100 until the HP was halved on
  2026-11-29, attack 10, defence 30, magic 0, magic defence 30, accuracy 90, evasion 0, crit 10, speed 0: they
  act last; docs/UNIT_STATS.md), one STRIKE from the front row and nothing from the others
  **(default)**.
- **They grow with the city's defence** (the owner's rule): max HP, defence and magic defence times
  (100 + its total defence) / 100, `city_total_defense` (buildings, culture level, the player's
  modifier, FfH's range defence). A Developing city with Walls (45): 72 HP (50 x 145%, rounded down), defence 43.5.
- **Fixed** (`Fighter::fixed`): always in their front-row cells, the lanes nearest the centre; never
  knocked back, never withdraw, never healed in the battle; Fear, defensive strikes and every
  per-kill effect pass them by. Collateral splash and spells hurt them as anyone.
- **They intercept** (the owner's addition): a SHOOT or SPELL aimed down a lane with a standing
  Sentinel in it hits the Sentinel instead of the back of the lane; lanes without one stay open. A
  BOMBARD (siege) takes the Sentinels on the field first, wherever they stand **(default)**.
- **No XP.** Damaging or breaching a Sentinel gives no XP and has no per-kill effect; a kill a
  Sentinel makes is shared by its side's units (XP below), and has no per-kill effect either.
- **They count for capture** (the owner's decision): a Sentinel with HP left is a defender, so the
  plot falls only when every soldier and every Sentinel is gone. A walled city with no soldiers
  fights with its Sentinels alone: moving into it is an attack (`unit_can_move_into` treats its
  standing Sentinels as visible enemies), an engagement against them.
- **Damage persists.** The city keeps each Sentinel's damage as a percent of its max HP
  (`City::sentinel_damage`, like a unit's `damage`), so a change of defence scales its HP without
  healing it. A Sentinel at 100 is breached: it does not fight until it repairs.
- **Repair** (the owner's rule: only when not under siege): at the city's turn each Sentinel repairs
  `SENTINEL_REPAIR_PERCENT` (10) of its max HP **(default)** unless the city is besieged. A breached
  one repairs the same way.
- **New and conquered walls** **(default)**: Sentinels a city gains (a wall built, bought or
  received) start whole, or breached if the city is besieged then (buying walls mid-siege buys
  nothing at once). A conquered city's Sentinels are breached and repair for the new owner.

## Slots and the grid

**Squads** (the owner's decision, 2026-11-21; docs/ENGAGEMENTS.md, "Squads"): every battle is one
squad against one squad, 5 places a side on 3 lanes, and the Sentinels cost no place on either side
(until then each Sentinel cost both sides a slot). They hold the defender's front cells, the lanes
nearest the centre first (`engage_sentinel_cells`), on top of its squad; a unit of the defending
squad whose cell they hold stands in the nearest free cell (its row, then the rows behind, then
before; `Game::engage_squad_places`), and one with no free cell left does not fight. Walls are
stronger than they were (a full squad and the wall): sieges are to be measured, and the Sentinel's
numbers trimmed if they last too long (docs/ENGAGEMENTS.md, "Open").

- A city without walls has no Sentinels: its culture defence does nothing in an engagement (in a
  walled city it grows the Sentinels).

## Siege

**Besieged** (the owner's rule: "if there are hostile units nearby"): a city is besieged while a land
plot next to it holds a land unit at war with the city's owner (`unit_is_enemy`, so barbarians,
animals and hidden-nationality units count), with strength above 0, that the city's team sees
**(default)**. A pure test of the map (`Game::city_is_besieged`, `city_besiegers`): no state, nothing
saved. A lone enemy counts; the defender can sally out and kill it. The units of an army holding
a Raid order on the city are not besiegers of it (docs/RAIDS.md: raiders are dispersed): they
neither stop its healing and repair nor count toward investment. A great-person card adds one
case (docs/CARDS.md, the Siege Colossus): a unit with `bombard_besieges` that bombards the city
(from up to its `bombard_range`, 2 plots) makes it count as besieged until the city's next turn
(`City::besieged_by_bombard`, cleared at the city's turn after the Sentinels' repair). Other cards
change a city's Sentinels: the Living Walls give them the Treant's attack and HP
(`sentinel_unit`), the Arcane Fortress halves the damage they take from bombards, BOMBARD and
SHOOT (`sentinel_ranged_resist`).

**What a siege does:**
- **Units do not heal from the city** (the owner's rule): on a besieged city's plot a unit's heal
  loses `CITY_HEAL_RATE` and the city's buildings' heal **(default)**. Its own extra heal
  (promotions, a race's regeneration) and the medics on and beside the plot still work.
- **Sentinels do not repair.**
- **A port relieved by sea** (docs/NAVAL.md, 4.5): a besieged city whose harbour is open (a sea it
  touches is not closed to its team) heals its units by half the city's own heal
  (`PORT_SIEGE_HEAL_PERCENT`) and its Sentinels repair at half their rate; besieged and blockaded,
  or on no sea, as above.
- **It shows** (the owner's request): the city's banner and the city screen say it is besieged and
  show its Sentinels; a unit in a besieged city says it does not heal from the city.

## Investment and garrison starvation

**Built** (owner's design from TODO.md; until 2026-11-29 specified in docs/SUPPLY.md 3.1, as of
`b7dade1d`; kept when supply lines were removed, 2026-11-29 **(default)**). The one-adjacent-enemy test above still controls city healing and Sentinel repair;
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
heroes and casters (`Game::city_investment_garrison`). Assignment to an army or garrison changes
neither count. Dead units, cargo, noncombatants and animals do not add to either force.
Bombard-only siege does not invest a city.

**The counter** (`Game::siege_state`, `Game::city_siege_state`: `SiegeState::Fed`,
`Hunger { turn, of }`, `Starvation`):

| Counter | State | Effects on every unit standing in the city |
|---|---|---|
| 0 | Fed | none |
| 1 to `SIEGE_HUNGER_TURNS` (2) | **Hunger** | no healing of any kind (`Game::unit_is_siege_hungry`) |
| above | **Starvation** | as Hunger; at the start of each of its owner's turns the unit loses `STARVATION_DAMAGE_PERCENT` (10) % of its full HP, never going below `STARVATION_FLOOR_PERCENT` (25) % of it (a unit already below is not healed up to it; `Game::player_siege_starve_units`); it deals `STARVATION_DAMAGE_DEALT_PERCENT` (-25) % damage in a battle (`Game::unit_is_starving`) |

Every physical unit standing in the city is affected, including units in no army, civilians,
heroes, casters, ships and barbarians. Hunger blocks all healing there, including spells, promotion
healing and battle healing. Starvation never kills. Sentinels are exempt; their repair still uses
the one-enemy siege test.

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

**A bombard hits every Sentinel and every soldier** (the owner's rule). The unit types with a
bombard rate are unchanged (Catapult 15, Battering Ram 25, Trebuchet 25, Cannon 20, Dwarven Cannon
30, Hill Giant 15, Trireme 10, Frigate 20, Man-o'-War 30; Accuracy +20). It stays one of the unit's
attacks this turn and costs a move.

- **Sentinels** **(default)**: each standing one takes the bombard rate, less the walls' bombard
  defence (25 for Walls and Wall of Stone; none against `bIgnoreBuildingDefense` units), in percent
  of its max HP. A Catapult: 11% each; a Cannon: 20%. A bombard can breach a Sentinel.
- **Soldiers** **(default)**: every land unit on the city's plot at war with the bomber takes half
  that, less its collateral protection (Drill); a bombard never takes a soldier below
  `SIEGE_BOMBARD_FLOOR_PERCENT` (50) of its HP, so bombarding alone kills no one.
- A city can be bombarded while it has a Sentinel standing or a soldier above the floor. Civ4's city
  defence damage (`City::defense_damage`) is no longer what a bombard changes.

## XP

**Each kill's XP is shared equally** (the owner's rule: "each unit in a combat takes an equal share
of any given kill"), in every engagement, not only sieges; it replaces the split by damage dealt.

- **The kill's XP**: the value for the killer against that victim,
  `clamp(xp_value(v) x Dv(v <- k) / A(k -> v), MIN, MAX)` **(default)**.
- **Who shares**: the killing side's committed units that did not sit out and are alive after the
  battle, withdrawn ones included; never a Sentinel.
- **Fractions** **(default)**: shares are in hundredths; each unit keeps what is below a point
  (`Unit::xp_carry`) and whole points go to its experience (`unit_change_experience`, its caps and
  modifiers as before). The remainder of the division goes to the killer (if it shares), else the
  first sharer, so a kill's XP is never lost or multiplied.
- Withdrawal XP is unchanged.

## AI

A rules change is not gated on the AI (CLAUDE.md, "AI changes"); what it does:
- a walled enemy city with no units is an attack, not a free capture: its moves into one fight the
  Sentinels (the move rules), like a human's;
- its siege units bombard a city with Sentinels standing before its stack attacks: the pre-attack
  bombard-first in `group_attack_force` counts the turns to breach the least damaged Sentinel
  (`group_get_bombard_turns`);
- its field attacks and strikes are decided on the rules' battle forecast (docs/AI.md, "On the
  forecast"), which fights the Sentinels themselves;
- the siege operation's gather, march and step-in decisions (`covers`, `ok_all`, `ok_near`), the
  target's score, `military::field_sim` and the crusade Host's cover are judged on the duel model
  (`combat_sim`), where the city's defence modifier stands in for the Sentinels
  (`combat_sim::wall_cut`): with no Sentinel standing (no walls, all breached, the city in
  occupation) the whole modifier is dropped, engines or not; with Sentinels standing it counts in
  proportion to the HP the least damaged one keeps after three turns of the force's bombards, by
  the rule's own bombard damage (or as they stand, without siege); never more than the city gave
  that defender;
- in a strike its siege engines wait while the rules would turn their attack into a bombard
  (`campaign::attack_would_bombard`, as `group_attack_force` does: an AI group's bombard turns 1 to
  7), and `bombard()` orders the bombard whenever the mission's own test allows it.

## Open

- The AI's duel model sees the Sentinels only through a proxy, the city's defence modifier cut by
  the Sentinels' HP (`wall_cut`, above); the strike's forecast fights the Sentinels themselves.
- Telemetry of sieges (turns besieged, Sentinels breached, bombard damage) is not counted yet.
- The HD-2D battle field draws a Sentinel with the watchtower's art, scaled down: a stand-in.
