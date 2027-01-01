# Muster and the military civic

This game's own rules, not FFH2's. The owner's design of 2026-12-01 ("Build all the things"),
after the discussion recorded in this file's first section. Rules marked **(default)** were not
in the owner's text: they were chosen while building it and are the owner's to change.

| Part | What | Status |
|---|---|---|
| a | the Muster order paid by the city the army stands in | done: rules, saves, AI, screens (2026-12-01) |
| b | the soldiers' upkeep curve; Military State's commissions; the pool; battle squads; automatic promotion | done: rules, saves, AI, screens (2026-12-01) |

## 1. Why

In a large empire a few new units arrive each turn and none of them matters: recruiting them,
merging them into armies, replacing losses and arranging squads is a chore. Moving armies is the
lesser problem. The aim is the one governors have for cities (docs/EMPIRE.md, section 1): choices
that recur per unit are delegated, rare choices that shape many turns stay the player's.

What the owner decided:

- The switch is a **civic**, not a count of units and not the governed governments: army size and
  city count grow at different times.
- The civic's price is its opportunity cost, not a stat penalty; an army also gives up its
  hand-built squads (2026-12-21: only an army does, see section 7).
- Squads remember no roster and armies have no template: the muster asks which units each time.
- Before the civic a muster is paid by the city the army stands in. Only commissioned armies draw
  on the empire-wide pool.
- A commander is a slot (the commission), not a unit.
- Mages keep picking their own promotions.
- Shelved: natural garrisons. Separate design: better control of vassals.

Facts of master that shaped it: supply lines are gone (2026-11-29), so nothing here depends on
supply. A mustered unit is always created where its army stands: requisition and marching recruits
were removed on 2026-11-23 because units in transit died and the player lost control of units and
queues (docs/ARMIES.md).

## 2. Words

What the player reads (the owner's decision, 2026-12-21; CLAUDE.md, "Rules text and tooltips"):

| Word | Means | In the code |
|---|---|---|
| **Squad** | 1 to 5 soldiers who battle together | `Squad` |
| **Group** | units that move together, made of squads the player can arrange; `1st Group`, `2nd Group`, ... | `Army` |
| **Army** | a group under Military State whose squads the game forms at each battle; `1st Army`, ... | `Army` with `commissioned` |

`Commission` is only the code's word: the player reads `Form army` and `Dissolve army`. Below, as in
the code, an army is any land group and a **commissioned army** is what the player calls an army.

- **Soldier**: an army unit (`Game::unit_is_army_unit`: a land unit that fights, mages and recon
  units included; not a hero, a summon, an animal, a Caravan or a ship).
- **Muster**: a land army's standing order (`Station::Muster(city)`, beside Raid and Escort): the
  army stands in a city of its owner and units are trained into it.
- **Pick**: one unit of a muster, not yet trained.
- **Commission**: what the military civic gives. A commissioned army is one that holds one
  (`Army::commissioned`). These are the rules' words, not the player's (above).
- **The pool**: the production every city gives while a commissioned army musters. It is spent
  the turn it is given.
- **The curve**: the extra upkeep of soldiers past the allowance.

## 3. The Muster order (part a)

**Who and where.** A land army (not a fleet, not disbanding, not carried by ships) standing in a
city of its owner (not a vassal's, not an outpost). The city is not besieged
(`Game::city_is_besieged`) and not in occupation (`Game::city_is_occupation`) when the order is
given. `Game::army_muster_refusal(a)` says why not.

**Picks.** The player picks units the city can train (`city_can_train`) that are soldiers
**(default)**: a unit that could not join the army is not mustered. Each pick is a lead order of
that city's queue (`OrderData::muster = Some(army)`, placed by
`city_push_order_kind(.., OrderKind::Muster(army))`), behind the lead orders already there, ahead
of the city's own production. It is paid by that city as any order is, and may be hurried as any
order **(default)**.

- Under Aristocracy the city can share another city's training facilities (docs/EMPIRE.md 4.1).
  The same eligibility check applies to a local muster and a commission paid from the pool.
- A muster pick is an empire order (`OrderData::empire` is true for it) in a governed city and in
  a city run by hand alike: everything that holds for empire orders holds for it (it leads the
  queue, never repeats, the governor is not asked while it leads). Handing the city to a governor
  or taking it back keeps it.
- A ritual in progress with no lead order ahead of it refuses a pick, as it refuses an empire
  order (`The city is performing a ritual.`).
- A command places all its picks or none **(default)**.
- Ordinary queue orders for soldiers stay legal. Their units go to the garrison or the city's
  waypoint, as before.

**Delivery.** A finished pick is created exactly as a unit that city trains (experience, free
promotions, unit class limits, resources, the build's effects and events). It then joins the army
by the explicit join (the army keeps its name, group and order; `Axeman joined the 2nd Army.`). It
never follows the city's waypoint. If the muster no longer holds when it is trained, it is an
ordinary unit of the garrison.

**The order.**

- It exists while it has unfinished picks. `Game::army_muster(p, a, picks, ai)` takes it (with at
  least one pick; `ai` is the units' AI role, for the AI's picks) or adds picks to it;
  `Game::army_muster_remove(p, a, index)` takes one pick off; taking the last pick off ends it.
  A refused command changes nothing: the picks are placed first, and only then is the order
  taken.
- Taking it ends another standing order of the army (one army holds one order). The army's units
  sleep **(default)**: they do not wait for orders. Its moves are not ended.
- When its last pick is delivered it ends: `2nd Army: muster complete in Ithralia.` **(default)**
- **Moving the army ends it**: a move order (`MISSION_MOVE_TO`, `MOVE_TO_UNIT`, `ROUTE_TO`, as for
  a Raid), its owner ending it (`army_set_station(.., Station::None)`), another standing order,
  the army no longer standing in that city, the army disbanded (at once, before it marches),
  merged away or gone, the city leaving its owner. Its unfinished picks are withdrawn as any order is withdrawn (the production
  already put into that unit type stays in the city): `2nd Army: muster ended in Ithralia (a move
  order). 2 orders withdrawn.`
- A siege or occupation that begins after the order was given does not end it **(default)**: the
  city trains as a besieged city does, and picks may still be added.
- No roster is remembered: an ended muster leaves nothing behind.

**What the dialog shows** (section 10): the army's units by type, and for each unit the city can
train the turns it takes (the city's build list's number: that unit trained next,
`Game::army_muster_turns`).

Code: `crates/ffh-core/src/army/muster.rs` (the order, its refusals `army_muster_refusal` and
`army_muster_pick_refusal`, `army_muster_city`, `army_muster_picks`, the check in every army sync
`player_muster_check`); the queue's hooks in `city/turn.rs` (`OrderKind::Muster`, the delivery in
`city_pop_order`); `Station::Muster` in `army/fleet.rs`. Tests: `crates/ffh-core/tests/muster.rs`.
The harness checks that every muster pick names an army that musters in its city and that a
mustering army stands in a city of its owner (an army whose units are all gone, killed outside a
battle and outside its owner's turn, stands nowhere until its owner's next army sync removes it
and ends its muster: the check leaves it out). Telemetry: `muster` (`ordered`, `delivered`,
`withdrawn`), docs/TELEMETRY.md.

## 4. The soldiers' upkeep curve (part b)

For every player, the AI included. The barbarians pay none.

- **Counted soldiers**: every soldier, less each city's garrison up to one squad
  (`player_squad_places`: 3, 4 at Warfare, 5 at Military Strategy), less each commissioned army up
  to its commission's squads (`COMMISSION_SQUADS`, 4 squads: 12 / 16 / 20 places). Within a
  garrison or an army the units that
  fill the fewest places are left out first **(default)**, so the most units are left out.
- **Units without upkeep** (`no_upkeep` in `units.jsonc`): the National Guard of the
  [Republic of Ash](ARMAGEDDON_CIVS.md), who are volunteers, and the creatures of the Sheaim's Planar
  Gates (the owner, 2027-01-01), whose number the gates limit. They pay no ordinary upkeep either. They
  use formation places and can muster normally. The upkeep tally excludes them before assigning
  garrison, commission and Aristocracy allowances. Upgrading a National Guard to Fusilier ends its
  exemption. Units outside the borders cost supply, these included.
- **A goblin counts as half** (`soldier_percent` of its race, 2026-12-27): of the soldiers not left
  out, the halves are summed and the sum is rounded up. In garrisons and armies it takes a whole place.
- **The allowance** is flat: `SOLDIER_ALLOWANCE` (35). It does not grow with population.
- **The curve**: each counted soldier past the allowance costs 1 gold more than the one before:
  the first 1, the second 2. `n` past the allowance cost `n × (n + 1) / 2` gold a turn.
- **The curve is added to ordinary upkeep.** Aristocracy covers up to two ordinary charges
  per full city, using all soldiers including those in garrisons and commissioned armies.
  The curve still uses the counted soldiers above. Difficulty scales the combined bill.
- `Game::player_soldier_tally(p)` is the count; the finance screen and the Military screen show
  its lines (`Game::player_soldier_upkeep_calc`: `Soldiers: 58.`, for units without upkeep
  `No upkeep: 20.`, `In garrisons (5 places per
  city): 12.`, `In armies (20 places each): 5.`, for goblins `Goblins (each counts
  as half): 9 − 4 = 5.`, `Counted: 58 − 12 − 5 = 41.`,
  `Allowance: 35.`, `Past it: 6. Upkeep: 1 + 2 + … + 6 = 21 gold per turn.`).

Code: `crates/ffh-core/src/army/upkeep.rs`; the curve's gold is `UnitCostBreakdown::soldier_cost`
in `player_calculate_unit_cost_breakdown` (`player/economy.rs`). A player with no more units than
the allowance is not counted at all (the unit cost is read many times a turn). Tests:
`crates/ffh-core/tests/soldier_upkeep.rs`. `ffh stats` snapshots carry `soldiers`,
`soldiers_counted` and `commissions`.

**The count on master** (48 AI games, seeds 1-48, 6 civilizations, standard map, 300 turns, at
`a3d25b6`, 2026-12-01; counted soldiers per living civilization):

| Turn | Soldiers | In a garrison's free squad | Counted: mean | p50 | p90 | p99 | max | Over 35 |
|---|---|---|---|---|---|---|---|---|
| 50 | 12.8 | 5.1 | 7.7 | 8 | 10 | 12 | 12 | 0% |
| 100 | 15.0 | 7.7 | 7.3 | 7 | 11 | 14 | 21 | 0% |
| 150 | 19.6 | 10.9 | 8.8 | 8 | 15 | 25 | 33 | 0% |
| 200 | 24.5 | 13.2 | 11.4 | 10 | 22 | 42 | 59 | 2.2% |
| 250 | 27.0 | 13.9 | 13.1 | 11 | 27 | 47 | 64 | 4.4% |
| 300 | 23.2 | 11.6 | 11.6 | 8 | 27 | 44 | 64 | 3.7% |

The allowance stays 35: no AI civilization passes it before turn 150, and from turn 200 two to
four in a hundred do, the largest empires. Their largest army holds 8 units at the 90th
percentile and 16 at most. A human who keeps one squad in each city and two field armies of ten
is under it.

## 5. Military State and commissions (part b)

Military State (Labor, `TECH_WARFARE`) is the military civic: the civics' flag `commissions`
(the model is `governed`).

- It loses `free_units_population_percent` 20. It keeps +15% military production, -25% culture,
  conscription 3, hurrying with gold and its high upkeep.
- **Commissions**: `COMMISSION_BASE` (2), plus 1 for every `COMMISSION_CITIES` (3) cities of the
  player (`Game::player_commission_cap`; on screen `Armies: 1 / 3`). The cap is on commissions, not on armies: the army sync
  makes an army of any lone soldier.
- The player gives a commission to a land army and takes it back at will, at no cost
  (`Game::army_commission`, `army_decommission`: `2nd Army formed.`, `2nd Army dissolved.`). Not to
  a fleet (`A fleet cannot form an army.`), a crusade's Host (`A crusade's Host cannot
  form an army.`), a disbanding group (`The group is disbanding.`), one that holds one (`Already an
  army.`), without the civic (`Requires Military State.`) or at the cap (`Armies: 3 of 3 in use.`:
  `Game::army_commission_refusal`). A default name follows: "2nd Group" becomes the lowest free "Nth
  Army", and an "Nth Group" again when dissolved; a name its owner gave stays.
- Giving a commission ends a muster the army holds (section 3: its picks are withdrawn from the
  city's queue) **(default)**: the army musters again from the pool.
- **A commission covers 4 squads (`player_commission_places`: 12 / 16 / 20 places).** The army may
  hold more **(default)**: its soldiers past those places are counted by the curve, and it musters
  no further than those places (its units and its picks together). Nothing refuses a join or splits
  an army.
- A commissioned army:
  - is left out of the curve (section 4);
  - musters from the pool (section 6);
  - has its squads formed at each battle (section 7);
  - has its soldiers promoted automatically (section 8).
- Other groups stay legal. They pay the curve, muster the way of section 3 and keep squads their
  owner can arrange (section 7).

**Adopting the civic** commissions the player's largest land armies of two or more units, by
places, then the older, up to the cap **(default: lone units are passed over)**, and picks their
pending promotions. The player is told once: `Military State: 3 armies formed.`

**Leaving the civic** drops every commission and changes nothing else: each army keeps its units,
a pool muster under way ends (below), and its squads are ordinary squads again from the next sync.
The player is told once: `Military State left: 3 armies dissolved.` A player found without the
civic in its turn's processing holds no commission either (dropped without a message).

**Merging never ends an army** (2026-12-22): *Merge with*, *Join* and Civ4's Group all keep the
commissioned army when it meets a plain group, whichever of the two is selected or older. Of two
commissioned armies, the selected one stays and the other's commission is freed. Only *Dissolve
army* and leaving the civic turn an army back into a group. An army split off holds no commission.

**Losing cities** removes no commission. None is given while the player holds as many as the cap
or more.

**Taking a commission back** while the army musters from the pool ends that muster: its picks
are dropped and the production put into the pick under way is lost **(default)**.

Code: `crates/ffh-core/src/army/commission.rs` (the cap and its tooltip line
`player_commission_cap_calc`: `Armies: 2 + 7 cities / 3 = 4.`; `player_commissions`; the
civic's adoption and leaving, called from `player_set_civics`). Tests:
`crates/ffh-core/tests/commissions.rs`. The harness checks that a commissioned army is a land
army of a player with the civic. Telemetry: `commission` (`given`, `ended`).

## 6. The pool (part b)

The same order and the same dialog as section 3, for a commissioned army. Its picks are not in
the city's queue: they are the army's (`Army::muster_picks`, in order; `Army::muster_progress`,
the production put into the first).

- **Every city gives.** While a commissioned army of the player has unfinished picks, each of its
  cities gives `MUSTER_POOL_PERCENT` (30) percent of its production (`city_yield_rate` of
  production: its production with its buildings' percents, before the bonuses of what it builds)
  and puts the rest into its own order. A city with nothing in its queue gives as well.
- **No more than the musters need** **(default)**: when the picks left cost less than the cities
  give at 30%, every city gives the same lower percent: the lowest whole percent at which what
  the cities give (each city's rounded down) covers the picks (`Player::muster_levy_percent`, set
  when a muster changes and before the cities produce). So the last turn of a muster pays it in
  full, as the turns shown say.
- **Who gives nothing** **(default)**: a city in disorder, an outpost, and a city turning its
  production into research, gold or culture (a process).
- **No stockpile.** What the cities give in a turn is spent that turn, on the musters in order:
  the oldest first (`Army::muster_since`, then the army's id), each muster's picks in order. A
  finished pick's overflow goes on to the next pick. What is left when no pick is left is lost
  (the rounding of the percent: less than one percent of the empire's production).
- **Delivery** as in section 3: the unit is created as trained by the city the army stands in, at
  that city's cost for it (`city_production_needed_unit`), with that city's experience, free
  promotions and resources, and it joins the army (`Game::city_train_unit`, the end of a train
  order in the queue as well). Unit class limits count picks as they count queued orders. A pick
  the city can no longer train when it is paid is dropped, with a message (`2nd Army: Ithralia
  cannot train Axeman. The order is dropped.`); the production stays for the next pick, and when
  it was the last pick the muster ends (`no orders left`).
- **Within the commission's places.** A pick that would take the army's units and picks past the
  commission's places (`player_commission_places`: 12 / 16 / 20) is refused (`An army covers
  20 places. This army and its orders hold 19.`), and with it the whole command (section 3).
- **Turns shown** (`Game::army_muster_turns`, `army_muster_picks`): the picks' cost up to that
  one, less the progress, over what the cities give at 30%, rounded up; `-1` when they give
  nothing. An estimate: it leaves out what older musters take first.
- **It cannot be hurried.**
- **Paused** **(default)**: while the city is besieged, in occupation or in disorder nothing is
  delivered to that muster and it is passed over; with no other muster the cities give nothing.
- **It ends** as in section 3. Its picks are dropped (`2nd Army: muster ended in Ithralia (a move
  order). 2 orders dropped.`); the production in the pick under way is lost **(default)**, and so
  is what is left of it when the last pick is delivered.

Code: the second half of `crates/ffh-core/src/army/muster.rs` (`player_muster_update_levy`,
`city_muster_levy`, `player_muster_pool_turn`, `player_pool_musters`, `army_muster_paid_by`, the
tooltip's lines `player_muster_pool_calc`: `Ithralia: 30% × 24 = 7.`, `Pool: 31 per turn.`);
`city_production_difference` takes the levy off the city's hammers (not its food production),
so every reading of a city's production shows what is left; `city_do_production` gives it to
`Player::muster_pool`, which the turn spends after the cities produce (`player/turn.rs`). Tests:
`crates/ffh-core/tests/muster_pool.rs`. The harness checks that only a commissioned army that
musters holds picks and that the pool is empty between turns. Telemetry: `muster` gains `dropped`.

## 7. Battle squads of a commissioned army (part b)

**Who arranges squads.** Only a commissioned army's squads are the game's. Every other squad (a
group's, a city garrison's, loose units') is Auto until its owner moves a unit, and can be arranged
by hand, under Military State as under any civic. So a group past the cap on armies, or one left a
group on purpose, keeps hand-built squads (the owner's decision, 2026-12-21; from 2026-12-20 until
then the civic made every squad without a hero automatic, which left a group past the cap with
neither the army's benefits nor its own squads).

**Hero squads** are arranged by hand under every civic, and are the one exception for an army's
soldiers. A hero starts alone. The player may add eligible soldiers on the same plot to the hero's
grid and set their cells. The ordinary place limit, large-unit footprint and summon costs still
apply. Guards stay in the city's guard squad.

A companion keeps its army or garrison affiliation while the two stand together.
It takes one place in the hero's squad (two for a large unit) and still counts
toward the parent army's upkeep and places. Releasing the companion, losing
the last hero or moving apart returns the soldier to its own body's squads.
When the two forces march separately, the regular troops have first claim on
the original army's name and commission. Normal movement rules then determine
the companions' new army or garrison.

A commissioned army keeps one internal squad record (`Squad::dealt`) for its
current battle line. Unassigned soldiers can join a hero whether or not they
currently hold a cell. The game validates the source and destination of a move
together and refuses direct edits to a dealt line.

**The deal.** Whenever its squads are read (a battle, a preview, a screen:
`Game::squad_layouts_at`), one squad is dealt from its units on the plot. For a battle, only from
those that can fight in it (the attackers that can attack the plot, the defender's candidates).

1. The pool is dealt into squads as auto-sort deals (docs/ENGAGEMENTS.md, "Squads": front-line units, strikers and chargers, first,
   in snake order, then the other kinds in the auto formation's order). The first squad's share
   of each kind is the battle squad's.
2. Within each kind the squad takes the units that fought the fewest battles this game turn
   (`Unit::fought`), then the healthiest, then the lower unit id, while its places last.
3. Places left over go to the freshest units that fit.
4. The auto formation arranges it, so it has a front row whenever the army has a striker or a
   charger.

So an army of 20 places fights four battles in a turn with four different squads (squads of 5
places).

- Resolve heroes and assigned companions first. Exclude them from the pool,
  even if a member cannot participate in the particular battle. The rest of the
  army can fill the open places. Other eligible units without an army or garrison
  may join a pool on their plot as before.
- **As a defender**, the dealt squad counts as having fought as often as its unit that fought
  most **(default)**, in the rule "who has fought least fights first". Its other units are the
  reserve.
- **As an attacker**, the dealt squad is the army's one squad. The order names it or, with none
  named, the strongest squad on the plot fights, as before.
- Every unit that fights a battle counts it (`Unit::fought`, for the game turn `Unit::fought_turn`),
  in every army.

**A raid war** (docs/RAIDS.md, 13.5) counts the units of a commissioned army by their places: the
army is its places over its team's squad places (`team_squad_places`: 3, 4 or 5) squads, rounded
up.

**A raided city's sallies** (docs/RAIDS.md): a city sallies once against each squad of the
raiders on a tile. A commissioned raiding army counts as its places over its owner's squad places
squads there, rounded up (`engage_field_squad_battles`). Companions count
once with their hero and are excluded from the parent army's places in this calculation. The city's own guard
deals a commissioned army's squad from its units that can sally.

Code: `crates/ffh-core/src/army/squad.rs` (`squad_layouts_among`: the layouts with a battle's
units; the deal `squad_deal`; `unit_fought_this_turn`, `unit_note_battle`; `squad_fought_for`,
the defender's count; `army_squads_dealt`, `squad_is_dealt`), `engagement/squads.rs`
(`engage_field_squads` deals from the battle's units and forms no squads of the reserve;
`engage_squad_fought`; `engage_field_squad_battles`), `engagement/engage.rs` (each unit's count
after a battle), `raid.rs`, `raid_war.rs` (`team_raid_squads_abroad`). Tests:
`crates/ffh-core/tests/battle_squads.rs`.

## 8. Automatic promotion (part b)

A soldier of a commissioned army is promoted by the rules as soon as it has a promotion to take:
the promotion its owner's controller chooses (`Controller::choose_promotion`, for the AI and for
a human's advisor the AI's `best_promotion`), else the first career choice of its own draft (never a
card promotion, which its controller may have left on purpose: 2026-12-23). Since 2026-12-20
that is a career (docs/PROMOTIONS.md): the soldier takes its primary and its specialty this way.

- Not an arcane caster (`UNITCOMBAT_ADEPT`, the Mystic, `UNIT_APPRENTICE`, included **(default)**) and not a
  hero: they keep hand-picked promotions, in a commissioned army too.
- It happens with every army sync (after every command and in the turn's processing) and when the
  commission is given.
- Its owner cannot promote such a unit by hand (`Promotions are automatic in an army.`: the promote
  command's refusal, `Game::unit_promotion_is_automatic`), and a promotion
  that becomes ready does not wake its army (`unit_set_promotion_ready`).
- It is also done when the pool delivers a unit. A unit takes at most 20 promotions in one pass.

Code: `Game::player_commission_promotions` in `army/commission.rs`; the AI's choice is
`ffh_ai::units::best_promotion`, which a human's controller forwards to its advisor.

## 9. AI

A rules change, so not judged on results (docs/AI.md, "How AI changes are checked").

- Part a: when its main army is short of its target size and stands in one of its cities that
  may muster and can train the reinforcement unit (`armies::reinforcement_unit`), the unit it
  would order there is a muster pick, so it joins the army when trained (`armies::muster` in
  `crates/ffh-ai/src/armies.rs`). One pick at a time, in a city that can spare the production,
  with no ritual and no empire order there already. The rules put a mustering army to sleep; the
  AI keeps the army's activity as it was, so its war still moves it (which ends the muster and
  withdraws the pick). A city of its own in danger drops its muster picks for defenders
  (`production::emergency`).
- Part b, the civic (`empire::civic_value`, `armies::commission_saving`): while the curve costs
  it gold that commissions would lift (or lift now, once it holds the civic), Military State wins
  its option at its next civics review and is kept. Otherwise the civic is valued by its other
  effects.
- Part b, commissions (`armies::commissions`, every turn under the civic): the main army first;
  when the cap is full, the smallest commissioned army gives its one up to it. Then its largest
  other land armies of two or more units, by places, then the older. A commission held by an army
  down to one unit, a disbanding army or an army of city defenders goes back. Never a lone unit.
- Part b, the pool (`armies::pool_muster`): a commissioned main army short of its target size,
  standing in one of its cities that may muster, musters every unit it lacks there in one go, up
  to the commission's places (`player_commission_places`) and to what the pool pays within 20 turns;
  the picks count as coming, so no empire orders are placed for the same need. An army its war's
  operation marches or strikes with musters nothing: the cities get its orders. Standing elsewhere, idle (its war's operations do not commit it) with no enemy
  attacker within 3 tiles, it walks to its nearest city on its landmass that can train the
  reinforcement unit, within 6 turns (`armies::commissioned_move`), and it stays while its muster
  has picks left. Its war can still move it: the hold comes after the war's operations, and a
  move ends the muster by the rules.
- A raid war's squad count (`raid_wars::army_squads`) takes a commissioned army as its places
  over its owner's squad places, rounded up, as the rules do.

A first look, not a verdict (12 AI games to turn 300 with this AI, 2026-12-01): no civilization
held a commission at turn 100 or 200; 3 of 118 living civilizations did at turn 300, 9
commissions in all; one civilization was over the allowance at turn 200 and none at turn 300.
The curve rarely binds an AI before turn 300, as the count in section 4 said it would.

## 10. Screens

As built (`crates/ffh-play`; docs/HUMAN.md has the commands, the view's fields and the shots:
`docs/shots/muster/`, made by `tools/muster-shots.mjs` on a new game and on the stages `muster`
and `muster-civic`).

- **Military screen** (F5): its head shows `Armies: 1 / 3` (under Military State), the soldiers' line
  (`Soldiers: 42 counted. Allowance: 35. Upkeep: +28 gold per turn.`), and the active muster pool
  queue while any pool muster is active or paused, each with its calculation in a tooltip. **Armies**
  (under Military State) and **Groups** are listed in separate sections above Fleets and Garrisons. Each card shows `Muster` (disabled with the refusal as its reason) and,
  under Military State, `Form army` or `Dissolve army` (confirming when dropping invested pool
  progress). An **Army** card is marked `Army`, shows its place cap (`9/16 places`, warned when over
  cap), lists counts by type and folds its roster. The summary and roster identify
  soldiers serving with a hero. A group's card folds its squad board. Where an army, a
  group, a fleet or a unit on its way is reads `in Kwythellar`, `near Kwythellar` or `on the map`.
- **Muster dialog**: the group's units by type; who pays (`Paid by: Ithralia.` or `Paid by:
  the pool. Every city gives 30% of its production.`, the pool's calculation in its tooltip); paused
  status when the city is besieged, in occupation, or in disorder; pool queue rank when multiple
  armies muster; invested pool progress; live `Places: 11 + 2 of 16.` tracking that disables `+` at
  army place or unit-class limits; each trainable unit with standalone per-unit turns; active orders
  (with queue-adjusted turns when behind an older pool muster), each removable; `Muster` and
  `End muster` (confirming when dropping invested pool progress). A command whose picks cannot all
  be placed is refused with the rules' sentence (`Game::army_muster_command_refusal`).
- **Top bar (HUD)**: while a pool levy is active (or paused), a clickable `Muster −30%` pill opens
  the Military screen and shows the pool breakdown and queue in its tooltip; while counted soldiers
  exceed the allowance, a clickable `Soldiers 42/35 (+28g)` warning pill opens the Military screen
  with the upkeep calculation.
- **City screen**: a muster pick in the queue is labelled with its group (`Muster: 2nd Group`);
  while the city gives to the pool its production says `Muster pool: -7 per turn.`.
- **Finance**: the curve's gold is a line of its own, `soldiers past the allowance`, with its
  calculation in a tooltip.
- **Civics**: Military State's tooltip lists its armies cap (`Armies: 2 + 1 per 3 cities.`); the
  preview says `3 armies will be formed.` when adopting it and `3 armies will be dissolved.` when
  leaving it. `Army` is a keyword (`KEYWORD_COMMISSION` in `data/json/keywords.jsonc`) whose
  reminder holds what an army is.
- **Unit panel.** Under Military State the strip holds one entry for each army, group,
  hero squad, garrison, guard force or group of like civilians on the tile.
  Selecting a group or garrison shows its squads under their numerals.
  Selecting an army shows every soldier under its command, along with the
  army's force, moves and health. Open a portrait to inspect a soldier while
  the army stays selected. Companions appear in their cells with the hero.
  **Roster** lets you select individuals. Whole-army orders such as **Muster**
  stay available when some soldiers serve with heroes.
- **Squads.** One board under every civic. An army's squads are not on it; a tile with
  nothing else says `An army's squads are formed at each battle.` With a hero beside an army
  the heroes' grids stand apart, the army's soldiers listed next to them. A soldier picked up
  lights the cells it may take. A member can swap places with another of the same size
  within that grid. **Release companion** returns a soldier to ordinary duty.
  The squads of groups and garrisons follow, with Auto and Auto-sort.
- **Battle plan.** The player can choose an army, a hero squad or any squad of a group or
  garrison. Under Military State it opens on the selected force's strongest squad.
  Soldiers sitting out that battle appear only in the battle context.
- No screen shows tile coordinates for any of it.

## 11. Not in this build

Natural (non-unit) city garrisons. Levers over vassals. Fleets and crusade Hosts mustering.
Mustering in a vassal's city. Army experience and army promotions. Recruitment templates.

## 12. Open points for the owner

- **The curve is added to the old upkeep**, it does not replace it (section 4). Replacing it
  would make every army under 36 soldiers free.
- **Cities on a process give nothing to the pool** (section 6). Levying them needs the commerce
  they yield from production to be cut as well.
