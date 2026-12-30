# Sieges and guards

The owner's design (2026-11-04) for taking cities under engagement combat (docs/ENGAGEMENTS.md)
gave walled cities **Sentinels**, wall sections that fought in the defender's front row, and made a
siege stop the city's healing. On 2026-11-30 the owner replaced the Sentinels with a **guard
squad** in every city: "turning garrisons into straightforward 5-man squads that get upgraded with
wall type. Starting garrison in every city is five of an immovable Town Guard (strength 2 lol)";
"this replaces the adding of sentinels to existing armies". Defaults were
chosen for the points the owner left open; the owner accepted them in advance and may overrule them.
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
a turn, breached rather than killed. A city without walls had none. Now every city has a squad
of guards (up to five, its owner's squad size), real units that stand in their own squad, fight last, die and are mustered again; the
wall building sets their type. `UNIT_SENTINEL`, the buildings' `sentinels`, `SENTINEL_REPAIR_PERCENT`,
the field's Sentinels (`battle_sentinels`, `battle_sentinel_defense`) and every interception and
"Sentinels first" rule are gone.

Code: `crates/ffh-core/src/city/guards.rs` (what a guard is, the city's guard type, founding,
change of owner, muster, type change, and the exemptions' helpers: `unit_is_city_guard`,
`city_guard_units`, `unit_guard_city`, `city_guard_defense`, `city_guard_type`, `city_fill_guards`,
`city_guards_after_owner_change`, `OwnerChange` and `OldSquad` (`city_old_squad`),
`city_remove_guards`, `city_do_guards`,
`city_sync_guard_type`, `player_num_city_guards`);
`crates/ffh-core/src/engagement/siege.rs` (the siege test, the bombard's damage);
`crates/ffh-core/src/army/squad.rs` (the body `SquadBody::Guard`); `unit_heal_rate`, `unit_bombard`,
`city_is_bombardable`, `city_bombard_hurts`, `group_get_bombard_turns`, the city's turn and
`player_acquire_city` / `player_acquire_city_as`. Data: the guard unit types and the unit key
`city_guard` (`units.jsonc`), `guard_unit` and `guard_muster_change` on buildings, `CITY_GUARDS`,
`GUARD_MUSTER_PERCENT`, `GUARD_MUSTER_HP_PERCENT`, `GUARD_CONQUEST_HP_PERCENT` and
`SIEGE_BOMBARD_FLOOR_PERCENT` (`rules_defines.jsonc`). The exemptions are written where each
rule lives (`unit_can_move`, the refusals `ScrapRefusal` / `UpgradeRefusal` / `LoadRefusal` /
`SpellRefusal::CityGuard`, `unit_is_immune_to_capture`, `unit_heal_rate`,
`player_calculate_unit_cost_breakdown`, `city_no_military_percent_anger`, the barbarians'
counts in `game/world.rs`), each naming the guards. Tests: `crates/ffh-core/tests/guards.rs`
(the life cycle, each kind of change of owner, the weak guards' healing and save, and every
exemption), `crates/ffh-core/tests/capture_vassal.rs` and `tests/crusade.rs` (the hand-overs at a
capture), `crates/ffh-core/src/engagement/siege_tests.rs` (guards in
a battle and under a bombard), `crates/ffh-core/tests/sieges.rs`, `crates/ffh-data/tests/guards.rs`;
the harness checks the guards' invariants every turn of every stress game
(`ffh_harness::check`: a guard stands on a city of its owner, in no army, at most the city's
cap, of the city's type unless a type change waits for a siege to end). A barbarian city's cap is
the band's size, which falls when the game's difficulty does (flexible difficulty): nobody is
dismissed, the squad stands over its cap (at most `CITY_GUARDS`) and musters nobody, and a
muster under way stops at the city's next turn; the check accepts both.

## Guards

**What they are.** Every city has a **guard squad**: up to its owner's squad size
(`Game::city_guard_cap`: `player_squad_places(owner).min(CITY_GUARDS)`, so 3 at start, 4 at
Warfare, 5 at Military Strategy; barbarian cities match `barbarian_band_size().min(CITY_GUARDS)`)
**guards**, real units of a type set by the city's buildings. A guard has a unit id,
stands on the city's plot, shows in every list of the plot's units, is hit by spells and collateral
as any unit, and defends. It never leaves the city. A unit type is a guard type when its
`city_guard` (`UnitInfo::city_guard`, a rank) is above 0 (`Game::unit_is_city_guard`).

| Type | Rank | City has | HP | Attack | Defence | Magic defence | Rows (front / middle / rear) | Row order |
|---|---|---|---|---|---|---|---|---|
| Town Guard (`UNIT_TOWN_GUARD`) | 1 | no building that grants guards | 60 | 20 | 20 | 15 | STRIKE 2 / 1 / 1 | front, middle, rear |
| Palisade Guard (`UNIT_PALISADE_GUARD`) | 2 | a Palisade | 60 | 30 | 30 | 22 | STRIKE 2 / 1 / 1 | front, middle, rear |
| Palace Guard (`UNIT_PALACE_GUARD`) | 3 | a Palace | 60 | 35 | 35 | 28 | STRIKE 2 / 1 / 1 | front, middle, rear |
| Wall Guard (`UNIT_WALL_GUARD`) | 4 | Walls or a Wall of Stone | 60 | 30 | 30 | 30 | SHOOT 1 / 2 / 2 | middle, rear, front |
| Treant Guard (`UNIT_TREANT_GUARD`) | 5 | the Living Walls (a True Wonder) | 90 | 100 | 30 | 30 | STRIKE 1 / 1 / 1 | front, middle, rear |
| Citizen Guard (`UNIT_CITIZEN_GUARD`) | 6 | the National Armory | 40 | 45 | 30 | 30 | SHOOT 1 / 1 / 1 | middle, rear, front |
| Royal Mummy (`UNIT_ROYAL_MUMMY`) | 7 | the Tomb of the Living King | 80 | 50 | 65 | 65 | STRIKE 2 / 1 / 1 | front, middle, rear |

The Palisade Guard has the Warrior's sheet; the Palace Guard (added 2026-12-01, the owner's
decision) sits above Palisade Guard and below Wall Guard; the Wall Guard has the Archer's
(accuracy 95, evasion 5) with HP 60 in place of the Archer's 40. Every guard type is
`DOMAIN_IMMOBILE` with 0 moves, `only_defensive`, `no_defensive_bonus`, `no_experience`,
`UNITAI_CITY_DEFENSE`, cost -1 (never trained), and has no military support, military happiness,
culture garrison, power, asset, XP values, upgrade or weapon tier.

- **Which cities.** Every city: barbarian cities, outposts and the cities of players that entered
  late included.
- **The cards named in this doc** are True Wonders (docs/CARDS.md, section 1). The Living Walls,
  Arcane Fortress, Siege Colossus and Powder Charge are in play. The Free City Charter, Cultural
  Annexation and Purchase Charter are exiled (docs/EXILED_CARDS.md): no game has placed them since
  2026-12-18, though the rules given here for them are still in the code.
- **Their type** is the guard type of the highest rank among the Town Guard (the type of rank 1,
  found at load) and the `guard_unit` of each building the city has (`guard_unit` on
  `buildings.jsonc`; a building class whose
  default building sets `guard_unit`—every `BUILDINGCLASS_PALACE` building—inherits it). Palisade:
  Palisade Guard. Palace: Palace Guard. Walls and Wall of Stone: Wall Guard. The Living Walls:
  Treant Guard. The Free City Charter's building: Wall Guard. The [Armageddon civilizations](ARMAGEDDON_CIVS.md)
  add the Republic's armor-piercing Citizen Guards and the Slitherking's undead Royal Mummies.
- **Founding.** A city that is founded (a settler, a barbarian city the rules create, any other
  founding that is no change of owner) starts with all its guards (`city_guard_cap`), whole.
- **A change of owner** (the owner's decision, 2026-12-06: "Cities that flip starting with town
  guards: yes, if it was flipped by culture or other peaceful means; if conquered, the town guards
  should exist but be extremely weak"; until then the new owner's city started with none): the old
  owner's guards are removed without any kill effect (no kill event, no capture, no XP, no fallen
  record for Resurrection), and the new owner's city gets its squad of the city's guard type at
  once (`city_guards_after_owner_change`, once `player_acquire_city` has restored its buildings),
  by how the city changed hands (`OwnerChange`):
  - **a conquest** (`OwnerChange::Conquest`): its **full squad** (`city_guard_cap` of its new
    owner), every guard at `GUARD_CONQUEST_HP_PERCENT` (10) of its HP (6 of a Town Guard's 60, 9 of
    a walled city's grown 87), its muster progress at 0. They heal by the usual rule
    (`unit_heal_rate`): none while the city is besieged, else as any unit in its own city (its
    occupation leaves `CITY_HEAL_RATE` and no building's heal: about 20% a turn);
  - **a flip** (`OwnerChange::Flip`: the city changes sides by culture or other peaceful means it
    was not handed over by): its **full squad, whole**, however hurt or few the old owner's guards
    were, its muster progress at 0;
  - **a hand-over** (`OwnerChange::HandOver`: its owner, or the rules that hold it, passes the city
    on) **(default, 2026-12-07)**: **the old squad as it stood** (`OldSquad`, read before the old
    guards are removed): one guard of the city's type for each of the old owner's, each with its
    damage (the least hurt first, up to the new owner's squad size), and its muster progress (0
    when the squad is full). A hand-over makes no guard and heals none; the muster refills the
    squad afterwards by its usual rule (a city handed over in its occupation keeps it: the trade
    carries the timer over). So passing a city on cannot restock a besieged city that has lost its
    guards, nor make a just-conquered city's weak squad whole: the conquest's weak guards pass on
    as they are, at a capture or any turn after it. (Until 2026-12-07 every hand-over gave the
    full squad whole, and the hand-overs at a capture the conquest's; the review of this change
    found a conqueror could Keep a city, then pass it on at once by a path of its own (Transfer to
    vassal, Liberate, a deal) and the receiver got a whole squad.)

  Every path through `player_acquire_city` is one of the three (`player_acquire_city` names a
  conquest or a flip from its `conquest` flag; the hand-overs name theirs,
  `player_acquire_city_as`):

  | Path | Code | Guards |
  |---|---|---|
  | A unit takes the city in battle or walks into it | `unit_set_xy` (`player_pick_conquered_city_owner`) | conquest |
  | A gift, a deal's city (`TRADE_CITIES`), a liberation (`TASK_LIBERATE`, or `TASK_GIFT` to the liberation player) | `TASK_GIFT`, `city_liberate` | hand-over |
  | A master's transfer to its vassal, a vassal formed of one's own cities, a capitulation into a puppet (docs/VASSALS.md) | `player_transfer_city_to_vassal`, `player_form_vassal` (`player_found_vassal`), `team_absorb_capitulation` (`city_pass_intact`) | hand-over |
  | Handed on at the capture: Give to a vassal of the old owner's civilization, Form a vassal of it (docs/VASSALS.md, section 5), a human conqueror's Gift to the liberation player | `player_give_conquered_city`, `player_form_capture_vassal`, `apply_conquered_city_answer` (`TASK_GIFT`) | hand-over (the conquest's weak squad passes on) |
  | Handed on at the capture: a crusade Host's capture to its victim, a loan general's to its borrower (docs/CRUSADE.md) | `crusade_after_city_acquired` | hand-over (the same) |
  | A crusade's dissolution: the draft, the unclaimed cities, a loan general's spoils (docs/CRUSADE.md) | `crusade/dissolve.rs`, `loan_hand_over_spoils` | hand-over |
  | A culture revolt (never of a stronghold, below) | `plot_do_culture` (`plot_set_owner`) | flip |
  | A vote's Assign City | `process_vote` | flip |
  | A spell: Convert City (Basium, Rantine), Disrupt (the owner's culture at 0), the world spells Cultural Annexation and Purchase Charter (cards) | `spells_a.rs`, `cards/world_spells.rs` | flip |
  | A new civilization of a city: a card's birth (the Sundering, the new-civilization cards, the Free City Charter), FFH2's `formEmpire` events, Hyborem's Whisper | `cards/world.rs` (`release_city`), `cf_form_empire`, `hyborems_whisper` | flip |

  **A stronghold** (`Game::city_is_stronghold`: a barbarian city that holds a True Wonder) changes
  hands only by capture, or by Rantine's Convert City, which consumes him (the owner's rule,
  2026-12-19; docs/CARDS.md, section 1). It never revolts to culture, and Disrupt, Hyborem's
  Whisper and Cultural Annexation do not take it **(default)**.

  The Free City Charter keeps its rule (docs/CARDS.md): once its Walls and Charter stand,
  the new Free City's squad is made again, whole, of Wall Guards at once, besieged or not
  **(default)**. A razed or destroyed city's guards are removed the same way, and none are made.

  **A new squad is made, it does not move in** (2026-12-07): every guard is created on its city's
  plot without a move's effects there (`unit_set_xy`, as a battle's summons are): it pushes out or
  captures no unit, takes no city, pops no goody and sets off no improvement's or feature's effect
  (a Guardian's gargoyles, a Necrototem's fear). So the units on the plot are left to the change's
  own rules: a culture revolt to an enemy of the old owner still kills the old owner's units in
  the city (FFH2's rule, `plot_set_owner`), nothing captured and no war weariness, and a spell's
  flip at war leaves them standing as on the base. (Before this, the new owner's first guard
  arrived as a moving unit: in a revolt to an enemy it withdrew the old owner's soldiers to the
  next tile, captured its workers, charged war weariness and war success, and the city started
  besieged by its own former garrison; at a war with itself, a test's state, the new squad took its
  own city again without end. Founded and mustered guards are made the same way; their city's plot
  holds no enemy, so for them only the improvements' and features' move effects are gone.)
- **Muster** (`City::guard_muster`). At the city's turn, when the city has fewer than its full
  squad, is not in occupation (`city_is_occupation`) and is not besieged (`city_is_besieged`), its
  muster progress grows by `GUARD_MUSTER_PERCENT` (50) plus its buildings' `guard_muster_change`.
  The National Armory adds 25 in its city. The Pyramid of Dusk adds 50 in every city of its owner.
  For every 100 reached one guard of the city's type is created at `GUARD_MUSTER_HP_PERCENT` (25)
  of its HP (the owner's decision, 2026-12-06: "town guards in general should respawn at low
  health and begin healing once the town is no longer under siege"; until then it came whole) and
  the progress loses 100. So one guard every 2 turns, five in 10; the Free City Charter's building
  (+50) gives one every turn. A mustered guard heals by the usual
  rule: about 20% a turn in a city with no healing building, so whole in about 4 turns, and none
  while the city is besieged. A full squad has progress 0. A besieged port whose harbour is open
  musters at `PORT_SIEGE_HEAL_PERCENT` (50) of the rate. An occupied city musters none: a
  conquered city's squad is full (and weak), and a guard killed during its occupation returns
  only once the occupation ends **(default)**; guards a city already has when it falls into
  disorder stay. Founding is no muster: a founded city's squad is whole. Barbarian cities follow
  the same rules (their squad the barbarians' band size).
- **Type change** (a wall built, bought or lost, a Wall of Stone ending): the living guards become
  the city's current type, each keeping its damage percent, at once when the city is not
  besieged, else at the first city turn on which it is not besieged (an open harbour does not
  help here). The old units are removed without kill effects; it is no upgrade and costs nothing.
  At the city's turn the type change comes first, then the muster (`city_do_guards`).
- **Created by the rules only**, never through the city's production, so a guard gets no
  production XP and no building's promotions. A city's guards are one selection group, asleep, on
  the city's plot.

**What a guard cannot do.**

- **It never moves or is moved**, whatever its moves (a Haste does not make it ready), and is made
  without a move's effects (above, "A change of owner"): it never
  attacks out, sallies, withdraws or flees, and is not pushed, bumped, teleported or carried; an
  effect that moves every unit of a city's plot skips guards. It cannot be loaded, gifted,
  disbanded, upgraded (by gold or a spell), given a mission or automation, or join a group, an
  army or a garrison.
- **It is never captured or converted**: Domination and every other effect that changes a unit's
  owner skips it; killing one creates no slave and no unit made from kills, and
  its death feeds neither the Soul Forge nor Mokka's Cauldron; it never betrays.
  When its player dies its guards are removed, not handed to the barbarians.

**What a guard is exempt from.**

- **No upkeep**: each guard is one free unit in the unit cost (as summons and caravans are), and
  the rules never disband one for lack of gold.
- **No XP** either way (below, "XP").
- **Not counted** for power, assets, score, military happiness, culture-revolt resistance,
  investment's count of defenders (below), the barbarians' density counts (docs/BARBARIANS.md: a
  barbarian city's guards, and a stronghold's placed garrison, are subtracted, so they spawn no
  fewer bands), or any rule's "number of
  units" threshold.
  In the rules these are the unit cost (free units), the barbarians' density and the animals'
  quota; in the AI, the world spells' unit-count thresholds (25 / 40 / 60 units,
  `world_spells.rs`), an event's XP valuation and the telemetry's military counts (`mil`,
  `mil_units`, `mil_str`; the guards are the fields `guards` and `cap_guards`).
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

## Deserters

A state religion with `betrayal` (the Council of Esus; `council.rs`, 2026-12-23): when a follower
attacks a foreign city that has had the religion for `BETRAYAL_TURNS` (10) turns, in a war of conquest,
half its guards (rounded down: 2 of 5) desert, removed before the battle with no kill effect. They do
not desert there again for as long (`City::betrayal_turn`, one clock a city). The muster replaces
them as it does the fallen. A city whose owner follows the religion too is not spared **(default)**.
The preview fights the guards that stay and gives the number that go (`deserters`).

## Squads

Every battle is one squad against one squad, up to its team's squad places a side (3, 4 at
Warfare, 5 at Military Strategy) on 3 lanes (the owner's decision, 2026-11-21; the sizes
2026-12-01; docs/ENGAGEMENTS.md, "Squads"). A city's guards stand in their own squad, the body
`SquadBody::Guard(city)`, ranked after the garrison and before loose units; no other unit (hero,
summon, garrison unit) can be put in it, and it is always Auto (the auto formation): the squad
commands that move, rehome, switch off Auto or sort a squad refuse or skip guards **(default)**.
**Soldiers do not fight in the guards' squad** (the owner's decision, 2026-12-06, asked after
docs/AI_LOG.md, "The undefended barbarian falls, counted", found 330 of 454 siege battles were a
lone soldier or two fighting before the guards): a soldier in a city fights in its own squad
(its garrison's, its army's or a loose one), before the guards, as before. No rule changed.

- **Guards fight last.** A squad made only of guards defends only when no other squad of the
  defenders on the plot can fight: the soldiers fight first, in the order the rule already gives
  them (docs/ENGAGEMENTS.md, "The defending squad"), and the guard squad is the last line. The
  plot falls only when no defender is left, guards included.
- In a battle guards are ordinary fighters: placed by the auto formation, knocked back, healed,
  feared and hit like any unit. Nothing stands on top of the defending squad.
- A guard squad never attacks and is never part of the city's sally force (docs/RAIDS.md).
- A city with no guard and no soldier left (its guards all killed, none mustered yet) falls to
  the first unit that moves in, as any undefended city. A city just taken has its weak squad
  (above, "A change of owner"): the next attacker has to win a battle against it.

## Siege

**Besieged** (the owner's rule: "if there are hostile units nearby"): a city is besieged while a land
plot next to it holds a land unit at war with the city's owner (`unit_is_enemy`, so barbarians,
animals and hidden-nationality units count), with strength above 0, that the city's team sees
**(default)**. A pure test of the map (`Game::city_is_besieged`, `city_besiegers`): no state, nothing
saved. A lone enemy counts; the defender can sally out and kill it. The units of an army holding
a Raid order on the city are not besiegers of it (docs/RAIDS.md: raiders are dispersed): they
neither stop its healing and muster nor count toward investment. Nor is a unit whose owner is in a
raid war with the city's owner (`unit_is_besieger`; docs/RAIDS.md, 13.6). A True Wonder adds one
case (docs/CARDS.md, the Siege Colossus): a unit with `bombard_besieges` that bombards the city
(from up to its `bombard_range`, 2 plots) makes it count as besieged until the city's next turn
(`City::besieged_by_bombard`, cleared in its owner's turn once its cities have had theirs and the
muster pool is spent, so its muster is paused as under any siege). Two others change a city's guards: the Living Walls make them Treant Guards (`guard_unit`), the Arcane
Fortress halves the damage they take from bombards, BOMBARD and SHOOT (`guard_ranged_resist`).

**What a siege does:**
- **Units do not heal from the city** (the owner's rule): on a besieged city's plot a unit's heal
  loses `CITY_HEAL_RATE` and the city's buildings' heal **(default)**. Its own extra heal
  (promotions, a race's regeneration) and the medics on and beside the plot still work.
- **Guards do not heal** and **fallen guards do not return**: no muster and no change of guard
  type while the city is besieged. A guard the muster created (at `GUARD_MUSTER_HP_PERCENT`) or a
  conquered city's weak squad (at `GUARD_CONQUEST_HP_PERCENT`) begins healing once the siege ends.
- **A port relieved by sea** (docs/NAVAL.md, 4.5): a besieged city whose harbour is open (a sea it
  touches is not closed to its team) heals its units by half the city's own heal
  (`PORT_SIEGE_HEAL_PERCENT`), and its guards heal and muster at that share of their rate; besieged
  and blockaded, or on no sea, as above. The type change waits for the siege to end, harbour or not.
- **It shows** (the owner's request): the city's banner and the city screen say it is besieged; a
  unit in a besieged city says it does not heal from the city.

**What the player sees of a guard squad** (`crates/ffh-play/src/view/guards.rs`,
`assets/app/guard_view.js`; the view's city entries and the city query send `guards`: the type,
the living and the full count, each living guard's HP left, the growth, the muster):

- **On the map** (the HD-2D plate, `r3d/hud.js`): a row of pips under the city's name, one a
  place of its full squad: filled by the guard's HP left (orange at half or less), a hollow outline for a fallen
  one. A besieged city's plate is ringed in red, as before. The plot tooltip says `Guards 4/5`
  after the city's size and lists the guards with the other units; the stack tag's Force counts
  them, each grown by the city's defence (`Base 30 × 125% city defence = 38.`).
- **The city screen**: a chip `Guards 4/5 · Wall Guard` (orange while a guard is missing). Its tooltip: `Wall Guard: 4 of 5.`, the growth's calculation (`HP: 60 × 125% = 75.`,
  `Defence: 30 × 125% = 37.5.`, `Magic defence: 30 × 125% = 37.5.`), then the muster: `Next
  guard: 2 turns.`, `No muster while besieged.`, `Half muster: besieged with an open harbor. Next
  guard: N turns.` or `No muster during occupation.` (nothing when the squad is full), with the
  Guard keyword's reminder beside it. The garrison's list counts soldiers and names the guards
  apart (`Guards: 5 Wall Guard`), as the Military screen's city rows do.
- **Under siege**: the Besieged chip's tooltip reads `Besieged by 3 enemy units next to the
  city.` (with none there, after a Siege Colossus's bombardment: `Besieged by a bombardment until
  the city's next turn.`) and `No healing from the city. Guards do not heal or return.` (with an open harbour:
  `City healing and guard muster run at half rate while the harbor stays open.`).
- **The guards as units**: a unit row's badge `guard`; selected, the card says `Thariss guards ·
  4 units` and `City guards take no orders.`, and offers no action; the end-turn gate and the
  unit cycle skip them. The Squads dialog shows the guard squad read-only under `Thariss guards`.
  Refusals: `City guards cannot move.`, `City guards cannot be disbanded.`, `City guards cannot
  be upgraded.`, `City guards cannot join a group.`, `City guards hold their own squad.`, `City
  guards cast no spells.`, `City guards take no orders.`
- **The keyword Guard** (`KEYWORD_GUARD`, data/json/keywords.jsonc), its reminder a line a rule:
  `Every city has a guard squad matching its owner's squad size (up to 5). Their type is set by
  the first of these it has: Living Walls; Walls, a Wall of Stone, or a Free City Charter; a Palace;
  a Palisade.` / `Cannot leave the city. No upkeep.` / `Defend when no other
  squad in the city can.` / `HP, defence, and magic defence grow with city defence.` / `A fallen
  guard returns every 2 turns at 25% HP unless the city is besieged.` / `Killing a guard gives no battle
  experience and creates no unit.` / `A conquered city gets a full
  squad at 10% HP.` / `A city that revolts or changes sides by a spell, card, vote, or event gets a
  full squad at full HP.` / `A city given, traded, liberated, or passed to a vassal keeps its
  guards as they are.` (the numbers are the
  defines'; `crates/ffh-play/tests/keywords.rs` compares them).
- **The wall buildings' help**: `Guards: Wall Guard (HP 60, attack 30, defence 30)` (the type's
  sheet), `+25% city defence`, `-25% bombard damage to this city (not from gunpowder units)`; a
  building with a muster bonus `Guard muster: +50% per turn`. A guard type's help: `Guard of a
  city with a Palisade` (`with no Palace or wall building`; `with a Palace`; `with a Wall of
  Stone, Walls, or a Free City Charter`; `with Living Walls`).

Screenshots (`node tools/guards-shots.mjs --bin <built>/ffh-play --out docs/shots/guards`, staged
by `ffh-play stage guards` and `stage siege-hunger`; HD-2D, deviceScaleFactor 2), in
docs/shots/guards: guards-map.png (the plate's pips), guards-tooltip.png, guards-city.png (the
chip, its tooltip and the reminder), guards-squads.png, walls-help.png, palisade-help.png,
siege-map.png (the besieged plate), siege-city.png, siege-guards-tip.png, siege-guard-row.png.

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
including spells, promotion healing and battle healing; a unit brought back from 0 HP (an
immortal's rebirth, a capture) is not healed and gets its 25% health. Feed, Heal, Healing Salve,
Repair and Sirona's Touch are refused there (`SpellUnmet::NoHealingHere`), but Heal and Healing
Salve are cast for an ailment they cure. Starvation never kills. Guards are exempt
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
may assault the city or relieve an invested home city. Every city of its own with an enemy soldier
next to it, invested or not, draws relief even during a campaign (2026-12-14, `Job::RelieveSiege`,
`military_alloc::relieve`): the stacks within 5 turns, until its soldiers have twice the besiegers'
force; nothing is sent when all the force in reach is less than theirs (docs/AI_LOG.md, "Siege
relief"). Garrisons may attempt locally winning sorties at their normal attack-odds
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

The army's panel and the Military screen say `Besieged in Vallus: moves only to attack until the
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
  defence (25 for Walls and Wall of Stone; none against `ignore_building_defense` units), less its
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
  (`Unit::xp_carry`) and whole points go to its experience, with its caps. Its percentages (Withered,
  Slower XP) apply to the share in hundredths (`unit_gain_combat_experience`), so they hold however
  small it is. The owner's Great General experience counts the shares before them. The remainder of the division goes to the killer (if it shares), else the
  first sharer, so a kill's XP is never lost or multiplied.
- **Guards neither give nor gain XP**: killing a guard gives no XP, a guard is never a sharer, and
  Spirit Guide and other XP gifts skip guards. A guard is no `fodder`: no unit is created from
  killing one.
- Withdrawal XP is unchanged (1 point); its percentages and fractions work the same way.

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


With the guards (2026-12-01; `crates/ffh-ai`, each ad hoc as a rules change allows):
- **Its own garrison.** The garrison quota counts the city's guards (the owner's rule):
  `production::garrison` returns the defenders with the guards, their power (a guard's grown by
  the city's defence) and the soldiers among them; `units::garrison_quota` adds the guards. A guard
  under half its HP (a conquered city's squad, a mustered guard, one hurt in battle) adds its
  power but no head (`production::guard_counts`, 2026-12-06). A city
  whose guards meet its quota trains and keeps no soldier for it (but the capital one, in turns 5 to
  59: docs/START.md, "The first soldiers"); under a threat above what its
  garrison's power holds it still trains soldiers (the emergency's head-count cap counts soldiers
  only).
- **The duel model** (`combat_sim`: the siege operation's gather, march and step-in decisions
  `covers`, `ok_all`, `ok_near`, the target's force, `military::field_sim`, the crusade Host's
  objective): the city's defence where a battle puts it (`pair`): a guard counts the whole of it,
  any other defender none; a force's engines take three turns of bombards off every guard's HP
  first, with no floor (`guard_bombard`). The Sentinels' proxy `wall_cut` is gone.
- **The strike on the trade.** A battle is one round and the guards fight last, so a turn's
  battles rarely take a guarded city and the forecast's chance that it falls is near 0. The siege
  operation therefore also enters its strike, attacks and presses on while the forecast's trade
  favours it (`forecast::Est::trade_favours`: the defenders are expected to lose units, at least
  as many as we do, and we less than half of ours): the guards of a besieged city neither heal nor
  muster, so what a battle takes off them stays taken. Not a probe's first battle. The crusade's
  Host strikes by the same rule (`campaign::strike_forecast`).
- **The war gates.** Guards have no power in the rules, and cities that their guards hold train no
  garrison soldiers, so every civilization's defensive power read low and wars were declared twice
  as often (the guardrail below). The AI's comparisons (`diplomacy::defensive_power`,
  `defensive_power_against`: war, peace, pacts, deterrence, the council, the probes) add **one
  city's guard squad** to a team's defensive power: the mean of its cities' guards, each valued at
  the power of the trainable land unit with the most defence no more than the guard's
  (`guard_equivalent_power`). One city's and not the empire's, because guards never gather: an
  army meets them one city at a time (and counted whole, the gates hardly opened: 4 wars in 16
  games). The size of this term was set on that measurement; it is a patch on gates that were
  tuned on garrisons of soldiers, not an estimate. `diplomacy::city_best_defense` (the war gate's
  "can we take a city") grows a guard by its city's defence.
- **Barbarian bands** attack a city once a turn while the same trade test holds, and hunt enemy
  cities by it (docs/BARBARIANS.md, "How the barbarian AI plays a band").
- **Casters and loops.** No caster picker chooses a guard; the civilizations' code that spends
  units in a city "while others can defend" counts guards among those others (they are). A test
  plays a full AI turn of a civilization and of the barbarians and finds every guard as it was
  (`units::tests::a_full_ai_turn_leaves_the_guards_alone`).

## Measured

**The battles lab** (`ffh battles`, 2026-12-01, the rules as built, 300 runs a line; the ground
words `guards`, `palisade guards` and `walls guards`: a new size-6 city with no culture and no
soldiers, its five guards whole, docs/ENGAGEMENTS.md "Balance lab"). One battle never takes the
city or wipes out the attackers (100% held on every line), so the lines are assaults: the attackers
press on, up to three battles in the turn. Taken / repulsed (the attackers' line is gone) / held
(both lines stand after the last battle), and the units each side lost on average:

| Guards | Attackers | Taken | Repulsed | Held | Attackers lost | Guards lost |
|---|---|---|---|---|---|---|
| 5 Town Guards | 4 Skeletons | 23% | 28% | 48% | 2.9 | 3.5 |
| 5 Town Guards | 5 Skeletons (a band from turn 75) | 90% | 0% | 10% | 1.6 | 4.9 |
| 5 Town Guards | 4 Goblins | 0% | 97% | 3% | 4.0 | 0.3 |
| 5 Town Guards | 4 Lizardmen | 0% | 68% | 32% | 3.7 | 0.5 |
| 5 Town Guards | 4 Warriors | 12% | 55% | 33% | 3.4 | 3.0 |
| 5 Town Guards | 3 Warriors, 1 Archer | 9% | 68% | 23% | 3.5 | 2.8 |
| 5 Town Guards | 4 Axemen | 67% | 2% | 31% | 1.8 | 4.5 |
| 5 Town Guards | a starting field squad (3 Warriors, Slinger, Apprentice) | 62% | 16% | 22% | 2.9 | 4.4 |
| 5 Palisade Guards (Palisade +10%) | 4 Skeletons | 0% | 98% | 2% | 4.0 | 1.0 |
| 5 Palisade Guards (Palisade +10%) | 5 Skeletons | 8% | 36% | 55% | 3.9 | 2.7 |
| 5 Palisade Guards (Palisade +10%) | 4 Warriors | 0% | 99% | 1% | 4.0 | 0.7 |
| 5 Palisade Guards (Palisade +10%) | 4 Axemen | 3% | 71% | 25% | 3.6 | 2.3 |
| 5 Palisade Guards (Palisade +10%) | 3 Axemen, 2 Archers | 14% | 41% | 45% | 3.9 | 3.3 |
| 5 Palisade Guards (Palisade +10%) | 3 Champions, 2 Longbowmen | 100% | 0% | 0% | 0.6 | 5.0 |
| 5 Wall Guards (Walls +25%) | 4 Axemen | 0% | 97% | 3% | 4.0 | 1.1 |
| 5 Wall Guards (Walls +25%) | 3 Axemen, 2 Archers | 0% | 94% | 6% | 4.9 | 1.3 |
| 5 Wall Guards (Walls +25%) | 3 Champions, 2 Longbowmen | 12% | 10% | 78% | 3.6 | 3.3 |
| 5 Wall Guards (Walls +25%) | 5 Horsemen | 97% | 0% | 3% | 1.2 | 5.0 |

Soldiers fight first: with two Warriors stationed beside the five Town Guards, the same three
battles take the city 0% of the time for 4 Skeletons and for 4 Warriors and 5% for 4 Axemen (the
Warriors' squad fights the first battle, the guards the next two).

Read: a band of four from a lair (Skeletons, Goblins, Lizardmen) or four Warriors against a new
city's Town Guards is a fight either side can lose, the guards ahead; a band of five Skeletons,
four Axemen or a starting field squad takes a city that has only Town Guards more often than not.
A Palisade holds against every band of four and usually against five Skeletons; Walls hold
against Axemen and Archers, not against Horsemen (the Wall Guards shoot from the middle and rear
rows, and five Horsemen reach them).

**Why HP 60** (the lab of 2026-11-30, stand-in units before the rules were built: the old Sentinel
type with the Town Guard's numbers): four Skeletons took the city 41% with HP 60, 70% with HP 50
and 98% with HP 40, so the Town Guard has the Warrior's 60 HP. With the Archer's 40 HP the Wall
Guards did worse than the Palisade Guards against melee, so every guard type has 60 HP. The rules
as built hold somewhat better than the stand-ins did (four Skeletons 23% against 41%, four
Warriors 12% against 27%); the cause was not traced (the stand-in type had no unit combat class).

**Bombards.** A Catapult's bombard is 15%: every guard of a city without walls loses 15% of its
max HP a turn to each Catapult, 11% behind Walls (bombard defence 25%). Two Catapults kill a whole
squad of Town Guards in 4 turns and of Wall Guards in 5; a city with no soldier in it then falls
to any unit that walks in, without a battle (in the lab such a line reports `no engagement`).
Soldiers take half the rate and never die of it.

**The guardrail** (`ai_metrics.py --seeds 1-16 --turns 200 --at 25,50,100,150,200`: 16 games, 6
civilizations, standard map, Noble), master at a3d25b6 against the guards with the AI of
2026-12-01, and between them the rules alone with the AI changed only mechanically:

| | Master | Rules only | With the AI |
|---|---|---|---|
| Wars declared / peace made | 61 / 41 | 136 / 108 | 64 / 50 |
| Cities civilizations took from each other | 62 | 43 | 39 |
| Barbarian cities civilizations took | 38 | 18 | 53 |
| Civilization cities barbarians took | 39 | 18 | 32 |
| Cities destroyed | 38 | 2 | 25 |
| Raid wars | 52 | 23 | 68 |
| Players eliminated | 1 | 5 | 5 |
| Cities founded | 732 | 665 | 779 |
| Cities / population / techs a civilization, turn 100 | 2.9 / 9.7 / 6.6 | 2.8 / 8.6 / 6.7 | 2.9 / 8.9 / 6.6 |
| Cities / population / techs a civilization, turn 200 | 5.2 / 26.1 / 13.3 | 4.7 / 23.9 / 12.4 | 5.7 / 29.4 / 14.6 |
| Research a turn, turn 200 | 54.5 | 54.6 | 74.3 |
| Mobile fighters a civilization, turn 25 / 100 / 200 | 12.0 / 15.5 / 25.9 | 11.9 / 23.6 / 40.4 | 6.9 / 9.4 / 16.7 |

("Mobile fighters" is the telemetry's `mil`; in the first two columns it still counted the
guards' predecessors differently: master's includes the home squad and the garrison soldiers,
"rules only" includes the guards themselves, the last column leaves the guards out.) Read: the
war rate is master's again; a war takes fewer cities (0.6 a war against 1.0), which is the guards
doing what they are for; barbarians take about as many cities as before; civilizations train far
fewer soldiers (the quota counts the guards) and put the hammers into growth and research.
Of the five eliminated players four entered in mid-game (the seventh and later players of their
games) and one is a starting civilization (master's one eliminated player is a starting
civilization too).

The same 16 games after the merge with master's Muster order and military civic (docs/MUSTER.md;
the tree of 2026-12-01 that went to master): wars 59, peace 43; cities civilizations took from
each other 36; barbarian cities taken 50; cities barbarians took 41; destroyed 25; eliminated 4;
cities / population / techs a civilization at turn 200: 5.4 / 28.3 / 14.6; mobile fighters at turn
100 / 200: 9.4 / 16.6. Close to the column "With the AI": the two changes did not disturb each
other.

**The Rush probe** (docs/PROBES.md; the Hippus in slot 0 as the Rush probe against the standard
AI, seeds 1-6, 200 turns, `probe_check.py`), master against the guards: cities it took 1.7 -> 1.2
a game, cities it lost 1.0 -> 1.5, its share at turn 200 1017 -> 1004 basis points, its rank 5.2
-> 5.2, alive 6 of 6 both. Six games: no sign that an early rush gained from cities held by
guards alone; not more than that.

## Open

- Guards killed and bombard damage are not counted in the telemetry. Sieges themselves are:
  `vital_signs.py` section 6 counts them with their length and how many took the city, from the
  battle records, and the `alloc` / `relieve` decisions record each besieged city's turns
  (docs/TELEMETRY.md).
- **A siege train against guards alone.** Bombards kill guards (no floor), so two Catapults and
  any unit take a city that holds no soldier in 4 to 5 turns without a battle ("Measured"). The
  answers within the rules: soldiers in the city (they take half the rate and never die of it),
  a sally, walls (bombard defence), the Arcane Fortress. Whether that is too cheap is the owner's
  call; a floor on the guards' bombard damage would be the lever.
- **The AI trains far fewer soldiers** (the quota counts the guards, the owner's rule): 9.4 mobile
  fighters a civilization at turn 100 against master's 15.5. Among copies of itself that is
  cheaper and safe; against a player who masses an army it is not measured beyond the Rush probe
  above (six games).
- Town, palisade, palace, wall and treant guards have individual standing, attack, hit and dodge
  drawings. The Sentinel and Treant remain fallbacks for incomplete sprite packs.
