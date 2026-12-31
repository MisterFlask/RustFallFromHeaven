# Raids

This game's own rules, not FFH2's (the owner's design, 2026-11-21). An army parked outside an
enemy city either besieges it (docs/SIEGES.md: it wears the defenders down) or **raids** it: it
takes a share of the city's output as gold. The city's sally force answers by rule, without its owner
moving a unit. Marked **(default)**: a value or rule chosen for a gap, open to change when it
plays badly.

## 1. Why

- **A war had one prize.** Going to war made sense only for a player who could capture a city.
  A raid is a smaller reason: an army that cannot take a city still earns outside it, and the
  defender must come out and fight, or lose the yield.
- **Pillaging was whack-a-mole.** One unit on one plot destroyed one improvement for a few gold;
  the defender answered each one by moving units by hand. Now the target is the city, the actor is
  the army, the loss is temporary, and the answer is a standing posture.
- **The sea already works this way** (docs/NAVAL.md, section 4): a region, a standing order, and
  "the patrol finds what enters it".

## 2. Words

- **Countryside** of a city: the land plots whose working city it is (`Plot::working_city`: the
  plots of its radius it holds, worked by a citizen or not), the city's own plot left out.
  `Game::city_countryside(c)`.
- **Fields**: an improvement marked `field` in `improvements.jsonc` (Farm, Mine, Workshop,
  Lumbermill, Windmill, Plantation, Quarry, Pasture, Camp, Winery, Cottage) or one it grows into
  (`improvement_upgrade`: Hamlet, Village, Town, Enclave), standing on a plot of some city's countryside,
  whoever built it (docs/WORKS.md).
- **Sally force** of a city: the squads on its plot that belong to its garrison or to an army of
  its owner (docs/ENGAGEMENTS.md, "Squads"). Loose squads (heroes, summons, animals on their own)
  are not in it **(default)**; a hero its owner placed in a garrison squad is. The city's guard
  squad is never in it: guards never sally (docs/SIEGES.md). (Called the city's "guard" from
  2026-11-21 until 2026-11-30, when that word went to the city guards, the units of docs/SIEGES.md.)
- **Raiders** of a city: the armies holding the Raid order on it.

## 3. The Raid order

A land army's standing order (`Army::station`: `Station::Raid(city)`, beside the fleets' Patrol
and Escort; `Game::army_set_station`).

- **Who and where.** A land army of a civilization (the barbarians have no armies) standing on a
  plot of the countryside of a city whose owner its team is at war with. Not a barbarian city
  **(default)**: it has no sally force, so it would be free gold. Not a stripped city (section 6).
  `Game::army_raid_refusal(a, c)` says why not.
- **Taking it ends the army's moves** this turn. Its units sleep (they do not wait for orders).
- **It ends** when its owner gives the army a move order (a move mission pushed for its group,
  `MISSION_MOVE_TO`, `MOVE_TO_UNIT` or `ROUTE_TO`; an attack, `group_attack_force`, is one), when
  its owner ends it (`army_set_station(.., Station::None)`), when the army no
  longer stands on that city's countryside, when the war ends, when the city changes hands or is
  gone, when the city is stripped, and when the sally force drives the raiders off (section 5).
  `Game::army_raid_city(a)` is the city of a raid that still holds.
- **Raiders are dispersed.** Their units do not besiege the city they raid: they do not stop its
  healing or its guards' healing and muster, and do not count toward investment (docs/SIEGES.md). (Another
  city they stand next to is besieged by them as by any unit.) One army holds one
  order, so an attacker who wants the siege and the raid brings two armies.

(Until 2026-11-29 raiders also lived off the land: an army holding a Raid order was supplied
whatever its line. Supply lines are removed, docs/SUPPLY.md.)

## 4. The posture

Each city has a sally posture (`City::sally`, saved), set by its owner from the city screen:

| Posture | The sally force sallies |
|---|---|
| `Never` | never |
| `Favoured` (the default) | when the forecast gives its squad at least `RAID_SALLY_ODDS` (600) per mille to win the battle |
| `Always` | whenever it has a squad that can fight |

The forecast is the rules' own (`engage_sally_forecast`'s sampled battles of the squad that would sally
against the plot, `won_permille`; on a private RNG, no draw of the game's). The AI's cities stay
`Favoured`: the estimate is the rules' code, not an AI heuristic.

## 5. The raid step

At the end of each player's turn (`Game::player_do_raids(p)` in `player_do_turn`, after the
fleets' standing orders and before its gold, research and cities), for each of its cities, in city
order (a stripped city counts down first, section 6; a city with no raiders takes nothing):

1. **Sallies.** For each plot holding raiders of the city, in plot order, the sally force fights up to
   as many battles as enemy squads stand on that plot when its sallies begin (the owner's rule: a
   fight between the city's squads and each squad of raiders, every turn). Before each battle:
   - the sallying squad is the one of the sally force that fought the fewest battles this game turn, then the
     strongest (`engage_strongest_squad`); no squad that can fight: no battle;
   - the posture decides (section 4); a refusal ends the sallies against that plot this turn.

   The battle is an engagement (docs/ENGAGEMENTS.md) of that squad, in its cells, against the
   plot; the raiders' squad is the engine's choice (fought least, then best). It differs from an
   attack in four ways:
   - **the sallying squad does not move**: its units fight whatever their moves and attacks this turn, pay
     neither, and stay on the city's plot whatever the result (nobody advances);
   - the plot may be any plot of the countryside, next to the city or not; there is no river
     crossing and no landing;
   - **it is fought in the fields**: on open ground, whatever the raiders' plot is, and no unit
     counts its fortification or its hills, feature or terrain modifiers, attacking or defending
     (raiders are spread over the fields: they cannot hold a hill);
   - the raiders that lose are pushed back as any defender that loses outside a city, and **every
     Raid order on that plot ends** (driven off). No more sallies against them this turn.

   A battle the sally force loses, or that has no loser, leaves the raiders where they are; the sallies
   go on with the next battle.
2. **The state.** With no raiders left: none. Otherwise the city is **contested** when every
   plot of its remaining raiders was sallied against this turn (at least one battle each),
   **haunted** when the raiders not fought are all Hidden from it (2026-12-31: its squads cannot sally
   against what they do not see), and **overrun** when some raiders it sees were not fought.
3. **The take.** The city's raid percent is `RAID_CONTESTED_PERCENT` (10) contested or haunted and
   `RAID_TAKE_PERCENT` (50) overrun; 0 with no raiders or when stripped. It is a modifier of the
   city's production and commerce yield rates until its owner's next raid step
   (`City::raid_percent` in `city_base_yield_rate_modifier`: `-50%`, added to the city's other
   modifiers as every percentage is). Food is untouched: a raid starves nobody.
   The raiders gain gold for what the city loses, `RAID_GOLD_PERCENT` (200) of it: the production and
   commerce yield rates without the modifier less with it, doubled (one for one until 2026-12-31), split equally between the raiding armies left (the
   remainder to the first by army id), each share raised by its owner's pillage gold modifier
   (`Player::pillaging_gold`, the Raiders trait). The Doviello also gain research, half of that
   gold (`plunder_research_percent`, `Game::plunder_research`; a captured city's gold gives it
   too). `Game::city_raid_calc(c)` gives the parts for
   the tooltips (CLAUDE.md, "a number the rules calculate shows its calculation").

## 6. Stripped

- Each turn a city is overrun or haunted adds 1 to `City::raid_turns`; a turn with no take removes 1 (not
  below 0); a contested turn leaves it.
- At `RAID_STRIP_TURNS` (5) the countryside is **stripped** for `RAID_RECOVER_TURNS` (15) turns
  (`City::raid_stripped`, counted down at the start of each of its owner's raid steps): the
  counter returns to 0, every Raid order on the city ends, none can be taken, and nothing is
  taken. The turn that reaches 5 takes (its take is the fifth); the next 15 raid steps take
  nothing.

So a city loses at most 5 turns of half its production and commerce in 20, and the same city is
not farmed.

## 7. Fields are not pillaged

`unit_can_pillage` refuses fields (section 2): a farm, a mine, a cottage or a town on a plot a
city works is raided through its city, by civilizations and barbarians alike. Unchanged: roads,
forts, the cards' works (Siege Lines, Canal Locks, the Trading Post; the Wayside Shrines and Trench
belong to exiled cards, docs/EXILED_CARDS.md), mana nodes, sea improvements
(docs/NAVAL.md), and any improvement on a plot no city works (a plantation on a far resource).
The pillage gold of what can still be pillaged is unchanged.

## 8. What the player sees

As built (2026-11-21; `crates/ffh-play/src/view/raids.rs`, `app/raids.js`; the protocol in
docs/HUMAN.md, "Raids"; shots in `docs/shots/raids/`, made by `tools/raids-shots.mjs`).

- **The army.** With a whole land army of yours selected on the countryside of a city your team
  is at war with, the unit panel lists `Raid <city>` among the army actions (`army: "raid"`, its
  command `army_station` with `{"raid": city}`). Its tooltip: `Take: 18 gold a turn at 50%.` (the
  army's own share, `army_raid_forecast`, overrun), `The city's squads sally under its posture.`
  and the take's calculation (`calc`, `Game::raid_calc_lines`: `Production: 4 at +0% less 2 at
  -50% = 2.`, `Commerce: 14 at +0% less 7 at -50% = 7.`, `Loss: 2 + 7 = 9.`, `Split: 15 ÷ 2 = 7,
  the remainder 1 to the 1st Army.` with several raiders, `2nd Army: 9 + 100% (Raiders) = 18
  gold.`, and for the Doviello `Take: 18 gold and 9 research a turn` and `2nd Army: 50% of 18 gold =
  9 research.`; the percents are the city's yield modifier over 100, with and without the raid). Refused
  (`army_raid_refusal`), it is shown disabled with the reason in red first in its tooltip (`why`).
  (The texts name the army's group: that is a "1st Group" unless it was formed into an
  army under Military State, docs/ARMIES.md.) Not shown on no enemy countryside. While the army holds the order: `Stop raiding` (`army:
  "stop_raid"`, `army_station` with no station; tooltip `The 2nd Army ends its Raid order on
  Prespur.`).
- **The army's line.** A land army's `station` (`{kind: none}` or `{kind: raid, city, text,
  holds}`): `Raiding Prespur.` on the unit panel's army line and on the Military screen's row, with a
  `Stop raiding` button there; an order that no longer holds says `Raiding Prespur: ends at the
  end of your turn (the war ended).`
- **The pillage order** on fields is shown disabled with `Fields are raided, not pillaged.`
  (`unit_pillage_refusal`, as the action's `why`; a pillage refused for any other reason is not
  shown, as before, but for the raid war's, 13.14). A disabled action of any kind that carries a `why` shows it in its tooltip
  (or the HD-2D card's description box).
- **The city.** `raid` beside `siege` in the view's city tiles, the city query and so the compact
  city panel, for both sides while the city is visible: `state` (`contested`, `overrun`,
  `haunted`, `stripped`), `label` (`Contested`, `Overrun`, `Haunted`, `Stripped (12 turns)`), `text` (`Overrun: -50%
  production and commerce. The raiders take gold equal to 200% of the loss.`, `Contested: -10% ...`
  the same, `Stripped: no raid takes anything for 12 turns.`), `percent`, `raiders` (`[{army,
  name, owner, owner_name}]`), `lost` and `gold` (the take now: the city's production and commerce
  lost, the raiders' gold), `calc`; null with no raid. Every map appends the label to the banner
  (`Thariss · Overrun`); the HD-2D plate is ringed in dashed amber (`#ffb63b`) while contested or
  overrun, standing off the plate so that it reads apart from a gold owner's border (a besieged
  city's solid red wins). The compact city panel has a `Overrun` line (its text as the tooltip),
  the plot tooltip the text, the city screen a `Contested` / `Overrun` / `Stripped` chip, and a
  **Raid** section: the label, the text, `Raiders: the Calabim 1st Army.` and `Lost: 9 production
  and commerce a turn. Raiders' gold: 18 a turn.` with the calculation as its tooltip. The city
  query is the owner's only, so the raider sees the raid on the banner, the panel and the plot
  tooltip.
- **The posture.** The owner's city screen has a **Sally** section (beside the garrison, in every
  city of yours): `Posture [Never | When favoured | Always]` (`sally: {posture, options: [{name,
  label, text}], rule}`), the chosen posture's rule under it (`The city's squads never sally.`,
  `A squad sallies when it has at least 60% to win the battle.`, `A squad sallies whenever one can
  fight.`) and `A sally is a battle between one of the city's squads and a raider squad, each
  turn. The squad does not leave the city. Guards do not sally.` (These texts named the sally
  force "the guard" until 2026-11-30.) It sends `city_sally {city, posture}`
  (`Never`, `Favoured`, `Always`; another player's city: `not_owner`).
- **Messages.** The rules' `log.msg_at` lines reach the player's message log like any other (each
  with its map position): the order taken (both sides); each sally (the battle report); the take
  each turn (both sides, with the gold); driven off; stripped; the order ended and why.
- **Stages.** `ffh-play stage raid-order DIR` (your army of three Axemen on a cottage next to an
  enemy city, at war, the order open), `raid-order-doviello DIR` (the same as the Doviello),
  `raid-overrun DIR` (your city raided by the rival's army,
  no sally force, its raid step run: overrun), `raid-haunted DIR` (the same, the raiders Hidden), `raid-contested DIR` (the same with posture Always and a
  Warrior at 10% HP that sallies and does not drive the raiders off: contested). Tests:
  `crates/ffh-play/tests/raids.rs`.

## 9. AI (ffh-ai)

A rules change is not gated on the AI (CLAUDE.md, "AI changes"); what it does (`crates/ffh-ai/src/raids.rs`,
2026-11-21):

- **The sally force** follows the rules' `Favoured` posture; the AI never sets `City::sally`.
- **Taking the order** (`raids::at_hold`). Called where a land army at war would otherwise only
  hold where it stands, after every branch of higher priority in `military::army`: its idle hold
  (the end of `military::army`, where a stack with nothing to do on an enemy countryside used to
  walk to the nearest city of ours), and the campaign's holds two plots or more from the
  operation's target (`campaign::hold_or_raid`: March waiting on the assembly ring, Gather waiting
  in sight of the city, a stack already at its destination). The
  stack's army (its group's army, a land army of a civilization) takes `Station::Raid(c)` on the
  city `c` whose countryside it stands on (`Plot::working_city`) when all hold, in this order:
  `army_raid_refusal(a, c)` is `None`; it is not next to the target of its own operation in a
  Strike, StepIn or March phase (there it is the besieger); `c` is not next to it with an investment
  that counts (`city_siege_counts`) and would not hold without its units (`city_invested_after_move` with the
  units counted on the city's own plot: neither besiegers nor defenders; only `c` is tested, since
  raiders still besiege every other city); its share of `army_raid_forecast(a, c)` is at least 1
  gold; the sally force's `raid_sally_forecast(c, plot)` is `None` or below `RAID_SALLY_ODDS`. The sally
  forecast is asked last and once per stack and plot a turn (`View::raid_sally`). A campaign stack
  that raids keeps the operation's target as its mission AI (`MISSIONAI_ASSAULT`).
- **Keeping it** (`raids::keep`, in `military::army` after the campaign's early orders and before
  the hunt; and `at_hold` at the hold points above). A stack whose army's order holds
  (`army_raid_city`) holds, unless the sally force's forecast against its plot is now at or above
  `RAID_SALLY_ODDS`: then the AI ends the order (`Station::None`) and the stack decides as any
  other. The branches above it (a queued group attack, an opportune capture or adjacent assault,
  a city of ours in peril, an escort, the campaign's strike, step or approach)
  move or attack, which ends the order by rule (a stack that stops to heal where it stands keeps
  the order, healing being no move; the sally force's forecast is asked before it does,
  `raids::still_raiding`, and the order ends there if the sally force would sally); the branches below (the hunt, the
  Raiders' walk, gathering into a bigger stack, the walk home) never see a raiding stack whose raid
  holds and pays. Next to its operation's target in a Strike, StepIn or March phase, a stack
  raiding that city ends the order (`raids::stop_raiding`) and besieges it.
- **Going out to raid** (`plunder.rs`, since 2026-12-31 for every leader and civilization alike). What a raid pays
  decides, not who leads: the rules' own forecast (`army_raid_forecast`: gold, and the Doviello's research) holds
  the Raiders trait's double take, so its leaders go further and for less. A trip's worth is its gold a turn over the walk
  and the turns the countryside still lasts (`trip_rate`), and it must reach a percent of the stack's
  production cost (`asks`). The stack goes to the best such plot in reach (its danger under two thirds of the
  stack's defense, no enemy unit it sees, two plots or more from the city where there is one) and takes the
  order on arrival. Three links of `military::army` ask, the more the stack has to do otherwise the higher:

  | | Which stack | Reach | Asks a turn |
  |---|---|---|---|
  | `plunder::near`, after the hunt | in no operation | 6 turns | 5% of its cost |
  | `raids::surplus_raid`, before the operation's orders | past what its operation can use | 6 turns | 2% |
  | `raids::spare_raid`, before the idle hold | nothing else wants it | 12 turns | 1% |

  The reaches only bound the search. No stack leaves a city of ours that a threat in sight endangers without it, nor
  a lifeboat city once Armageddon has begun (`raids::may_set_out`), and a vassal's goes only when its master lets it
  attack.
- **Surplus** (`raids::surplus`): a stack marching or gathering against a city when the stacks nearer it already hold
  twice the force the city needs, 6 units at least (`campaign::most_wanted`). It raids another city, but goes on with a raid
  it already makes, the operation's target too. Once out it is called back only when the others hold less than
  one and a half times the need. Not under an ending.
- **Pillage** (`plunder.rs`): any stack at war pillages the improvement it stands on when that costs it no march
  (no fields: section 7; not on the land of the city its war is taking), and `plunder::near` walks to one within
  2 turns when there is no city to raid and its mean gold passes the same bar.
- No relief of a raided city beyond the defence against stacks on our land. The raid war, a war
  declared for raids, and what the AI does with it: section 13 and docs/AI.md, "Raid wars".

Measured 2026-11-21 (`FFH_TELEMETRY=1 ffh stats`, seeds 1-8, 6-8 civs, 250 turns, small maps):

| seed (civs) | orders | takes (overrun / contested) | gold to raiders | lost by cities | sallies (sally force won / lost) | driven off | stripped |
|---|---|---|---|---|---|---|---|
| 1 (7) | 3 | 5 / 0 | 82 | 82 | 0 | 0 | 0 |
| 2 (8) | 3 | 10 / 0 | 110 | 65 | 0 | 0 | 1 |
| 3 (6) | 0 | 0 / 0 | 0 | 0 | 0 | 0 | 0 |
| 4 (7) | 3 | 5 / 0 | 48 | 24 | 0 | 0 | 0 |
| 5 (8) | 2 | 2 / 0 | 46 | 46 | 0 | 0 | 0 |
| 6 (6) | 13 | 16 / 0 | 193 | 193 | 1 / 0 | 0 | 0 |
| 7 (7) | 5 | 9 / 0 | 348 | 174 | 1 / 0 | 1 | 0 |
| 8 (8) | 1 | 1 / 0 | 22 | 22 | 0 | 0 | 0 |
| **total** | **30** | **48 / 0** | **849** | **606** | **2 / 0** | **1** | **1** |

(Takes are counted per raiding army, losses per city; gold above the loss is the Raiders trait's
+100%.) Orders ended: 18 by a move order (every one traced was the campaign's next step: a stack
raiding from the assembly ring steps next to the city when the phase turns to StepIn, or attacks;
none by the hunt, gathering, the walk home or a heal), 6 by the AI (the sally force's forecast rose to
`RAID_SALLY_ODDS` or more), 2 by a strip, 1 driven off; 3 had no ending counted (still held at
turn 250, or the army was destroyed). 30 orders taken, 19 kept a further turn; a raid lasted 1.6
takes on average, about 18 gold a take.
Every game finished; `ffh-stress batch --matrix random --random 20 --turns 200` (harness
invariant checks every 5 turns): 20 of 20 ok.

## 10. Defines (`rules_defines.jsonc`)

| Define | Value | |
|---|---|---|
| `RAID_TAKE_PERCENT` | 50 | the modifier of an overrun city's production and commerce |
| `RAID_CONTESTED_PERCENT` | 10 | the same, contested |
| `RAID_GOLD_PERCENT` | 200 | the raiders' gold, percent of what the city loses |
| `RAID_STRIP_TURNS` | 5 | overrun turns until the countryside is stripped |
| `RAID_RECOVER_TURNS` | 15 | turns a stripped countryside takes to recover |
| `RAID_SALLY_ODDS` | 600 | the `Favoured` posture's bar, per mille |
| `RAID_SALLY_FORECAST_RUNS` | 12 | sampled battles of a sally forecast |

## 11. Not in this change

The owner's discussion of 2026-11-21 also covered these; each is its own build (TODO.md):

- **Paying raiders off**: a demand (docs/PORTING.md, "Gifts and demands") a raided AI pays when
  the raids cost more than the tribute.
- **A militia building**: more damage for the sally force in a sally, or a militia unit in its squad.
- **A resource's term**: raiding a resource plot takes the resource for some turns.
- **Barbarians**: a barbarian party on a city's land met by the sally force under the same rule.
- **The sally force's sallies against besiegers**: today the posture acts on raiders only; against a
  besieging army the garrison's units attack by order, as before.
- **Loot other than gold**: slaves, research.

## 12. As built

The rules, the data, the saves and their tests (2026-11-21). The AI (section 9) and the views
(section 8) are built on this API.

### Code map

- `crates/ffh-core/src/raid.rs`: everything below unless named otherwise.
- `army/fleet.rs`: `Station::Raid(CityId)`; `army_set_station` takes it for land armies only
  (Patrol and Escort stay fleet-only); `group_order_ends_station` ends it on a move mission,
  `group_attack_ends_raid` (called at the top of `group_attack_force`) on an attack;
  `player_fleet_stations` runs `army_raid_step` for every army with a Raid order.
- `player/turn.rs`: `player_do_raids(p)` right after `player_fleet_stations(p)`.
- `engagement/stats.rs`: `HitCtx::fields` and `HitCtx::sally(from, to)` (also `HitCtx::at(to)`,
  a context with no approach); `engage_ground` and `engage_combat_terms` read it.
- `engagement/engage.rs`: `SallyForce` and `Game::engage_as(ord, Some(sally))`; `apply.rs` step 8
  skips the attack cost for a sally.
- `engagement/preview.rs`: `engage_sally_forecast` (the forecast on the real sally's set-up).
- `engagement/siege.rs`: `unit_is_besieger` refuses a unit whose army raids that city (investment
  and `city_invested_after_move` follow from `city_besiegers`; a moving selection's order ends, so
  counting it there is right).
- `city/yields_culture.rs`: `city_base_yield_rate_modifier` subtracts `City::raid_percent` for
  production and commerce.
- `unit/actions.rs`: `unit_can_pillage` refuses fields; `unit_pillage_refusal`.
- `telemetry.rs`: `tel_raid_*` (docs/TELEMETRY.md: `raid`, `raid_end`, `raid_sally`,
  `raid_take`, `raid_lost`; events `raid_order`, `raid_take`).
- `crates/ffh-harness/src/check.rs`: a fleet never holds Raid, a land army only None or Raid; a
  city's `raid_percent` is 0, contested's or overrun's, its counters in bounds.
- Saves: `Station::Raid` (tag 4), `City::sally`, `raid_percent`, `raid_turns`, `raid_stripped`;
  `FORMAT_VERSION` 62.
- Data: section 10's defines in `rules_defines.jsonc` (`defines_gen.rs` regenerated).
- Tests: `crates/ffh-core/tests/raids.rs`.

### Public API (what the AI and the views call)

```rust
// raid.rs
pub enum Sally { Never, Favoured /* default */, Always }   // Sally::ALL, name(), from_name()
pub enum RaidState { None, Contested, Overrun, Stripped(i32) }
pub struct RaidShare { army: ArmyId, owner: PlayerId, share: i32, modifier: i32, gold: i32 }
pub struct RaidCalc { percent, production_base, commerce_base, production_without,
    production_with, commerce_without, commerce_with, production_lost, commerce_lost,
    total, shares: Vec<RaidShare> }                       // all i32 but `shares`

impl Game {
    pub fn plot_in_countryside(&self, plot: PlotIdx, c: CityId) -> bool;
    pub fn city_countryside(&self, c: CityId) -> Vec<PlotIdx>;
    pub fn improvement_is_fields(&self, i: ImprovementType) -> bool;
    pub fn plot_is_fields(&self, plot: PlotIdx) -> bool;
    pub fn city_sally_squads(&self, c: CityId) -> Vec<FieldSquad>; // city_guard_squads until 2026-11-30
    pub fn raid_sally_squads(&self, c: CityId, to: PlotIdx) -> Vec<FieldSquad>;
    pub fn raid_sally_pick(&self, c: CityId, to: PlotIdx) -> Option<FieldSquad>;
    pub fn raid_sally_forecast(&self, c: CityId, to: PlotIdx) -> Option<i32>; // won_permille
    pub fn army_raid_refusal(&self, a: ArmyId, c: CityId) -> Option<&'static str>;
    pub fn army_raid_end_reason(&self, a: ArmyId, c: CityId) -> Option<&'static str>;
    pub fn army_raid_city(&self, a: ArmyId) -> Option<CityId>;
    pub fn unit_raid_city(&self, u: UnitId) -> Option<CityId>;
    pub fn city_raiders(&self, c: CityId) -> Vec<ArmyId>;          // army id order
    pub fn army_raid_step(&mut self, a: ArmyId);
    pub fn city_raid_state(&self, c: CityId) -> RaidState;
    pub fn raid_take_calc(&self, c: CityId, percent: i32, raiders: &[ArmyId]) -> RaidCalc;
    pub fn city_raid_calc(&self, c: CityId) -> RaidCalc;           // the take now
    pub fn army_raid_forecast(&self, a: ArmyId, c: CityId) -> RaidCalc; // overrun, with `a`
    pub fn city_set_sally(&mut self, p: PlayerId, c: CityId, posture: Sally) -> Result<(), &'static str>;
    pub fn player_do_raids(&mut self, p: PlayerId);
}
// army/fleet.rs: Station::Raid(c) to take it, Station::None to end it
pub fn army_set_station(&mut self, p: PlayerId, a: ArmyId, station: Station) -> ArmyResult;
// unit/actions.rs
pub fn unit_pillage_refusal(&self, u: UnitId, plot: PlotIdx) -> Option<&'static str>;
```

`ffh-play`'s `army_station` command takes `{"raid": city}`; its views and controls are section 8's.

### Decisions beyond the text

- **Refusal texts** (`army_raid_refusal`): `No such group.`, `A fleet does not raid.`, `The
  barbarians do not raid.`, `The group is disbanding.`, `No such city.`, `Barbarian cities are not
  raided.`, `Requires war with the city's owner.`, `The group is not on the map.`, `The group is not
  on the city's countryside.`, `The countryside is stripped.`, `The group raids this city
  already.` An army may take the order with no moves left.
- **Ending reasons** (`army_raid_end_reason`, the messages' and `raid_end`'s words): `the group is
  gone`, `the city is gone`, `the city changed hands` (a captured city is a new `CityId`, so this
  is the city's team becoming the raider's), `the war ended`, `the group left the countryside`,
  `the countryside is stripped`; and by the order's ending: `a move order`, `an attack`, `its
  order` (its owner ended it), `driven off`. An order that no longer holds is not valid at once
  (`army_raid_city` is `None`, the city's raiders leave it out) and is cleared, with its message,
  at its owner's turn end (`player_fleet_stations`). A raiding army destroyed in a sally has no
  "stops raiding" message (the battle report tells it).
- **Moves.** Only a pushed move mission or `group_attack_force` ends the order; a group moved by
  `group_move` without a mission keeps it while it stays on the city's countryside (the AI build:
  give a raiding army's moves as missions, or end the order first).
- **The sally force** (`city_sally_squads`) is built from the plot's squads (`engage_field_squads`
  of the owner's units that stand in squads), keeping the garrison's and the owner's armies'
  squads (a loose unit the owner placed in a garrison squad is in it); the guard squad and every
  guard are left out (docs/SIEGES.md). A unit can sally when it is alive, can attack, is a land
  unit that is not a missile or a battle summon, and is within its combat
  limit against the plot; its moves and attacks are not read. "No squad that can fight" also
  covers a plot with nobody the sally force can fight.
- **Battles a plot gets**: the number of enemy squads (`engage_field_squads` of the defenders the
  sally force would meet, raiders' or not) when that plot's sallies begin. The raiders' squad is the
  engine's choice as in any battle. The sally has no launcher and no frozen forecast in its log
  (until 2026-11-30 it also had no field Sentinels); its report's
  `place.river_crossing` is false. Summons the sallying squad's casters call are called as in any battle.
- **The forecast** (`raid_sally_forecast`, the `Favoured` test) runs the real sally's set-up
  through the preview's `engage_plan_finish` (the same defending squad, the same summons, in a copy
  of the game when there are any) and `engage_forecast_sampled` (a private RNG seeded from both
  formations, the plots and the turn): pure, deterministic, no draw of the game's RNG. Its opening
  reads the units of the plot the city's team sees, as the attack preview does. `to` must hold
  units the sally force can fight (an army on its way there gets `None`); they need not hold the order.
  With a summoner on either side the forecast is made in a copy of the game
  (`Game::load(save())`, as the preview does): deterministic, but a cost for a caller that asks
  for every army every turn.
- **Ships on the coast** still fire into a sally (`engage_shore_ships` reads the raiders' plot, as
  for any battle on land): they are not a ground term.
- **Driven off**: every army whose Raid order on the city stood on that plot before the battle
  loses it, whether or not its units were pushed back or fell.
- **The take** is computed with `city_base_yield_rate_modifier`'s `extra`: without = the base
  rate x the modifier with `+raid_percent` given back, with = at `-percent` in its place; lost =
  without - with (production and commerce, each at least 0). The shares go in army id order, the
  remainder to the first; `gold = share + share * pillaging_gold / 100` (at least 0), added to
  the owner's gold directly as pillage gold is. The modifier changes refresh the commerce caches
  and the citizens' assignment (`city_update_commerces`, `ai_assign_work_dirty`); the C++ comment's
  yield-rank cache does not exist in this engine.
- **State**: contested when every raiding army left after the sallies stands on a plot sallied
  against this turn; `city_raid_state` reads it from `raid_percent` (`RAID_TAKE_PERCENT`:
  overrun, any other non-zero: contested), and `Stripped(n)` first.
- **Every city of the player, every raid step** (so a modifier never outlives its raiders),
  barbarians' included (their cities cannot be raided; the step only resets them).
- **Fields** are found once from the data and cached (`OnceLock`, as `city_defender_defense`):
  the improvements marked `field` and their `improvement_upgrade` chain (Farm, Mine, Workshop,
  Lumbermill, Windmill, Plantation, Quarry, Pasture, Camp, Winery, Cottage to Enclave). (Until
  2026-11-28 they were the improvements of the work crews' builds with `city`, docs/WORKS.md; the
  boats' and the Pirate Cove's were on water, never a countryside.) On a plot with fields and a road the
  road can be pillaged (`unit_pillage` takes the road and leaves the field); `unit_pillage_refusal`
  gives `Fields are raided, not pillaged.` only when the fields rule is what refuses.
- **Messages** (`log.msg_at` at the city): taken: `The 2nd Army raids Vallus.` (the raider) and
  `The Bannor 2nd Army raids Vallus.` (the city's owner); each take: `Raid on Vallus (overrun):
  the 2nd Army takes 14 gold (50% of production and commerce).` (each raider) and `Vallus is
  raided (overrun): -50% production and commerce, 12 lost.` (the owner); ended: `The 2nd Army
  stops raiding Vallus: driven off.` (and the owner's, with the adjective); stripped: `Vallus:
  countryside stripped. No raid for 15 turns.` (both). The sallies' battle reports and messages
  are the engagement's own.

### Departures from sections 2-7

None of substance; sections 2, 3, 5 and 6 above were reworded to say what was built (the
countryside's `working_city`, worked or not; which orders end the Raid; the raiders do not
besiege only the city they raid; the counter zeroed when the order is taken; every city's step;
the battles counted when a plot's sallies begin; the strip's last take and countdown).

## 13. The raid war

The owner's design (2026-11-28): a "war" is a war of conquest; a **raid war** is a limited war.
At most 2 squads of a side stand in the other side's territory. Its actions are raiding (the
Raid order, sections 3-6), attacking caravans, attacking soldiers in the open field and capturing
civilians. It causes no war weariness. Going over 2 squads turns it into an ordinary war. No city
changes hands. It ends with a truce when the raiders leave, or with a peace treaty when they are
paid. Built 2026-11-28: `crates/ffh-core/src/raid_war.rs` and the call sites named below.

### 13.1 A war with a flag

`Team::at_war` is true both ways in a raid war, so everything that reads it behaves as in a war,
except what this table lists. Relations, memory, deals ended, routes seized, units bumped from the
land, entering land, hostile units, the sea and spells against units all stay as a war's.

| | war | raid war |
|---|---|---|
| Cities | attacked and taken | no city of the other side is attacked, engaged, bombarded, struck from range, besieged or entered; a player's attack, move or bombard onto one asks to declare war (13.14) |
| Squads | any number | at most `RAID_WAR_SQUADS` (2; 4 for a Raiders leader) of each side on the other side's land at the end of its turn; more makes it a war |
| Pillage | as built | refused on the other side's land; a player's Pillage there asks to declare war (13.14) |
| War weariness | accrues, by the war's standing (section 14.3) | none accrues |
| Ends | peace | peace, or by itself after `RAID_WAR_QUIET_TURNS` (8) quiet turns, followed by a truce of `RAID_WAR_TRUCE_TURNS` (10) |

### 13.2 State

On `Team`, for each other team:

- `raid_war: RaidSide`: `None` (no raid war), `Raider` (the side that declared it) or `Raided`.
  The two teams always hold opposite sides, and a side other than `None` exists only while
  `at_war` is true.
- `raid_quiet: i32`: the turns in a row with no squad of either side on the other's land. Both
  teams hold the same value, and it is 0 when there is no raid war.

Both fields are saved (`save/state.rs`, `FORMAT_VERSION` 75). A per-team entry made when a player
is added mid-game is `None` and 0. `team_init` clears them.

### 13.3 Declaring

`Game::team_declare_raid(t, other, new_diplo)` does everything `team_declare_war` does, under the
raid flag, with `t` the raider. Its refusal is `Game::team_declare_raid_refusal(t, other)`: the
declaration gate as it is (`team_declare_war_refusal`), and `WarRefusal::AtWar` when the two teams
are already at war of either kind. Those who have met both teams are told `The Doviello declared a raid war on
the Bannor.` (the civilizations' names; a war's declaration keeps its own line).

**The cascade keeps the kind.** The teams a declaration drags in enter as raid wars too: the
target's defensive-pact partners (only when the raider holds no casus belli against the target,
section 14.4), and the vassals and masters on both sides. Each team that
declares in the cascade is the `Raider` of its own pair. A vassal and its master are always in
the same kind of war with any third team. A team that becomes a vassal joins its master's wars in
the master's kind. Where the vassal and its master are already at war with a third team in
different kinds, the raid war becomes a war (`team_set_vassal`) **(default)**.

### 13.4 Escalating

`team_declare_war(t, other, ..)` on a pair in a raid war turns the raid war into a war, with `t`
as the declarer (`team_escalate_raid_war`):

- The flags clear for the pair.
- What a declaration does and still applies runs again: the declarer's memory entries
  (`MEMORY_DECLARED_WAR`, `MEMORY_DECLARED_WAR_ON_FRIEND`), its war plan, its defensive-pact
  deals and pacts cancelled (only without a casus belli, section 14.4), and the cascade. In the cascade, a pair that was in a raid war
  escalates and a pair at peace is declared on.
- Deals, trade routes, plunder and units were already settled when the raid war was declared.

So `team_can_declare_war(t, other)` is true during a raid war. `WarRefusal::AtWar` now means a war
of conquest. `team_wars_after_declaring` follows the escalation and its cascade. Every declaration
the rules make on a pair in a raid war escalates it, whether it comes from a player, an event, a
vote or a crusade's lender **(default)**. The message to those who have met both teams is `The
Doviello turned their raid war on the Bannor into a war.`

### 13.5 The cap

The squads are counted at one point only: the end of a player's turn (`player_raid_war_cap(p)` in
`player_do_turn`, right after `player_do_raids`). A group moves unit by unit, so a count made
mid-move is wrong.

`Game::team_raid_squads_abroad(t, other)` is the number of squads of `t`'s players that stand on
land plots owned by a player of `other`. It does not follow the armies' bookkeeping: on each such
plot, each player's units that stand in squads count that player's squad places
(`player_squad_places`, one fewer for the Doviello: 3 at the start, 4 with Warfare, 5 with Military Strategy; docs/ENGAGEMENTS.md,
"Squads") to a squad, `ceil(n / places)`, whatever army, garrison or group they are in, and the
counts are summed over the plots and the team's players **(default)**. (It counted
`ENGAGEMENT_SQUAD_PLACES`, 5, until squads grew with techs on 2026-12-01.) A unit of a commissioned army counts its places (a
large unit 2: docs/MUSTER.md, section 7). The reason: a sally that
pushes a stack back unit by unit, or a move whose step is blocked, splits a stack into one-unit
armies, and the raider would then be the one who declared war through no choice of its own. At 5
squad places the count includes:

- 6 units on one plot as 2 squads, in one army or in six;
- two armies of 2 units on one plot as 1 squad;
- a loose unit (a hero, a mage, a recon unit) as one unit of its plot's count: beside an army of
  4 it adds nothing, alone on a plot it is a squad;
- a stack stretched over two plots per plot: 3 units on each plot are 2 squads;
- a summon that still stands abroad at the end of the turn (a battle summon is gone by then);
- units already on the land when the raid is declared, from their owner's next turn end.

It leaves out:

- civilians: workers, settlers and missionaries stand in no squad, and a Caravan, which may fight,
  is left out too;
- ships and their cargo, since only land plots count; cargo counts once it lands.

The cap is `Game::team_raid_war_squads`: `RAID_WAR_SQUADS` (2), and 2 more for a bloc whose leading team
has a Raiders leader (`raid_war_squads` in `traits.jsonc`; 2026-12-28). The other side keeps its own.

The cap is counted per diplomatic bloc (docs/VASSALS.md, 6.1; 2026-12-01):
`team_bloc_raid_squads_abroad(t, other)` sums `team_raid_squads_abroad` over every pair of `t`'s
bloc (its master, or itself, and that one's living vassals) and `other`'s, and
`player_raid_wars_over_cap(p)` checks it for a team that is no vassal against a team that is no
vassal; a vassal never escalates a raid war on its own. If the count is above the cap at
the end of a turn of one of `t`'s players, the raid war becomes a war declared by `t` (13.4). The
cap holds for both sides, and the raided side's squads on the raider's land count against it
too. (Until 2026-12-01 each pair was counted on its own: a master and its vassal could each have 2
squads on a third team's land.) The message to both teams
is `The Doviello have 3 squads on the land of the Bannor (a raid allows 2). The raid war is now a
war.`

### 13.6 Refused in a raid war

Each refusal below applies against the other side.

- **An attack or engagement on a plot that holds a city of the other side.** The refusal is `A
  raid attacks no city.` (`RAID_NO_CITY`). It applies in:
  - `unit_can_move_into` with any `attack` and `declare_war`;
  - `unit_attack` (a forced attack does nothing; Taunt takes no unit so refused for a target);
  - `engage_unit_attack` and `engage` (`Err`);
  - the attack preview (`engage_preview`, `Err`);
  - until 2026-11-30, `plot_has_enemy_sentinels` (the city's walls were not attacked); a city's
    guards are units on its plot, so the refusals above cover them.
- **A bombardment or a ranged or air strike at such a city.** `city_is_bombardable` is false, and
  `unit_bombard_refusal` gives `MissionRefusal::RaidWarCity` (`A raid attacks no city.`) when only
  cities of a raid war are in reach. `unit_air_strike_target` finds no target in the city, and
  `unit_range_strike_at_refusal` gives `RaidWarCity`. `unit_bombard_asks_war(u, plot)` is the city
  the bombard would hit were the unit's raid wars wars, when the raid war is all that refuses it
  (the refusal is `RaidWarCity` and the unit can move): same loop, value and tie order as
  `unit_bombard_target` (`unit_bombard_target_as`), so after `team_declare_war` on its team the
  bombard picks that city (unless the declaration's cascade brings a team at peace into the war
  with a city in reach that the loop prefers).
- **Entering a city plot of the other side at all** (`unit_can_move_into`). An empty city cannot
  be walked into. A unit set on the city's plot by force (`unit_set_xy`: a spell, a forced move)
  takes nothing, so no city changes hands.
- **Besieging.** No unit besieges a city of the other side (`unit_is_besieger`,
  `city_invested_after_move`). A unit standing next to the city wears nothing down, invests
  nothing, and does not stop the city's healing or its guards' healing and muster.
- **Pillage on a plot the other side owns.** `unit_pillage_refusal` gives `A raid pillages
  nothing.` (`RAID_NO_PILLAGE`), and the mission refusal is `MissionRefusal::RaidWarPillage`. On
  fields the fields rule's reason (`Fields are raided, not pillaged.`, section 7) comes first, as in
  a war: the raid war does not hide it. The same rule refuses the auto-raze of a unit entering the
  plot and the air bomb of an improvement **(default)**: both are pillages.
  `unit_pillage_asks_war(u, plot)` is the plot owner's team when the raid war is all that refuses
  the pillage (every other check passes, the fields rule on, and the unit can move).
  `unit_pillage_refusal_as` takes the raid rule as a flag for it; `unit_can_pillage` is unchanged.
- **Cards that attack or besiege a city** **(default)**: Powder Charge (the city's guards
  killed; its Sentinels breached until 2026-11-30) and Siege Lines (built next to an enemy city in its land) need a war of conquest.

Everything else is allowed as in a war: the Raid order on a countryside, attacks on units outside
cities (forts are open field), attacks on caravans, capturing civilians by moving onto them
outside a city, and the sally force's sallies.

### 13.7 War weariness

A positive change of `war_weariness` between the two sides of a raid war is dropped
(`team_change_war_weariness`). The weariness already there decays as at peace
(`team_do_war_weariness`). Leftover weariness from an earlier war still angers the cities while
it lasts, as it does after a peace (`player_update_war_weariness_percent_anger` is unchanged)
**(default)**.

### 13.8 Ending

- **Peace.** `team_make_peace` clears the raid state of the pair, and of the pairs its vassal
  cascade ends. Paying raiders off is an ordinary peace treaty in a deal. Those who have met both
  teams are told `The Doviello and the Bannor ended their raid war.` (not at the quiet end, which
  has its own line).
- **The quiet end.** Once a game turn, at the raider team's turn step (`team_do_turn`, after its
  war weariness, `team_raid_war_quiet_step`), the counter is updated for each raid war the team
  is the raider of. If neither side has a squad on the other's land, nor a ship on Patrol in a sea
  on which the other side has a port (`team_raid_patrols`, 2026-12-23), the counter rises; otherwise
  it returns to 0. At `RAID_WAR_QUIET_TURNS` the two make peace and a truce holds for
  `RAID_WAR_TRUCE_TURNS` (`Team::truce_until`, the Judgment of Junil card's truce). Under the
  truce neither a war nor a raid war can be declared (`WarRefusal::Truce`). The one message, to
  those who have met both teams, is `The raid war between the Doviello and the Bannor ends: no
  squad on the other's land and no patrol off its ports for 8 turns. Truce for 10 turns.` (the treaty's line is not logged
  too). The counter starts at 0 when the raid war is declared, so raiders
  have 8 turns to arrive.
- **Vassals** **(default)**. A pair with a vassal in it runs no counter of its own and ends with
  its master's peace. The masters' pair counts each side's whole bloc (the team and its vassals):
  any squad of a bloc on the other bloc's land keeps the war going. Its counter is written on
  every raid pair between the two blocs, and its truce covers each of them.
- **A side eliminated.** When a team's last player is gone (a conquest, an absorption into a
  puppet, docs/VASSALS.md 5.4), its raid wars' state clears at once (`player_set_alive`,
  `team_end_raid_wars`); the war flags stay, as a dead team's do.

### 13.9 Telemetry

Raid wars are counted apart from wars: `raid_war` / `declared`, `gold` (a raid's take in a raid
war), and `raid_war_end` by cause (`peace`, `quiet`, `cap`, `declared`, `eliminated`), with the
events `raid_war` and `raid_war_end` (docs/TELEMETRY.md). An escalation closes the raid war's
record and counts a `war_declared`. `ffh stats` counts `wars_declared` and `peace_made` for wars
of conquest only, plus `raids_declared` and `raids_ended`, and the per-player `raid_wars`.

### 13.10 Harness invariants

`crates/ffh-harness/src/check.rs` checks two things. The raid state is symmetric (opposite sides,
equal quiet counters) and implies `at_war`. A vassal and its master are in the same kind of war
with every third team whenever either is in a raid war with it.

### 13.11 API

```rust
// raid_war.rs
pub enum RaidSide { None, Raider, Raided }             // other()
pub enum WarKind { Peace, War, Raid }                  // name()
pub enum RaidWarEnd { Peace, Quiet, Cap, Declared, Eliminated } // name()
pub const RAID_NO_CITY: &str = "A raid attacks no city.";
pub const RAID_NO_PILLAGE: &str = "A raid pillages nothing.";

impl Game {
    pub fn team_war_kind(&self, t: TeamId, other: TeamId) -> WarKind;
    pub fn team_in_raid_war(&self, t: TeamId, other: TeamId) -> bool;
    pub fn team_at_full_war(&self, t: TeamId, other: TeamId) -> bool;
    pub fn team_raid_side(&self, t: TeamId, other: TeamId) -> RaidSide;
    pub fn plot_raid_war_city(&self, plot: PlotIdx, team: TeamId) -> Option<CityId>;
    pub fn unit_raid_war_city_at(&self, u: UnitId, plot: PlotIdx) -> bool;
    pub fn unit_raid_war_attack_refusal(&self, u: UnitId, plot: PlotIdx) -> Option<&'static str>;
    pub fn unit_raid_war_pillage_refusal(&self, u: UnitId, plot: PlotIdx) -> Option<&'static str>;
    pub fn team_declare_raid_refusal(&self, t: TeamId, other: TeamId) -> Option<WarRefusal>;
    pub fn team_can_declare_raid(&self, t: TeamId, other: TeamId) -> bool;
    pub fn team_declare_raid(&mut self, t: TeamId, other: TeamId, new_diplo: bool);
    pub fn team_raid_squads_abroad(&self, t: TeamId, other: TeamId) -> i32; // ceil(units / squad places) per plot and player
    pub fn team_bloc_raid_squads_abroad(&self, t: TeamId, other: TeamId) -> i32; // over both blocs' pairs
    pub fn player_raid_wars_over_cap(&self, p: PlayerId) -> Vec<(TeamId, i32)>; // for an end-turn question
    pub fn team_raid_quiet_turns_left(&self, t: TeamId, other: TeamId) -> Option<i32>;
    pub fn player_raid_war_cap(&mut self, p: PlayerId);
    pub fn team_raid_war_quiet_step(&mut self, t: TeamId);
}
// unit/actions.rs: unit_pillage_refusal also gives RAID_NO_PILLAGE;
// MissionRefusal::RaidWarPillage, MissionRefusal::RaidWarCity (texts in ffh-play's reasons);
// the questions of a player's order (13.14):
//     pub fn unit_pillage_asks_war(&self, u: UnitId, plot: PlotIdx) -> Option<TeamId>;
//     pub fn unit_bombard_asks_war(&self, u: UnitId, plot: PlotIdx) -> Option<CityId>;
```

Tests: `crates/ffh-core/tests/raid_war.rs`; the AI's in `crates/ffh-ai/src/raid_wars.rs`.

### 13.12 Not settled by the table, left as in a war

These reads of the war state are not attacks on a city, siege or pillage, so they behave as in a
war. Each is open to the owner's decision. (The Seal of Binding, Masque of the Red Death, Cultural
Annexation and Oath of Fealty are exiled cards, which no game places: docs/EXILED_CARDS.md.)

- **Spells and cards against units in a city of the other side**: damage spells (Call of the
  Grave, Crush, Pillar of Fire), Domination, Roar, the Paymaster's buy-out, Seal of Binding, and
  Masque of the Red Death (half a city's population, at war). The Earthquake, which needs
  war-like conditions, destroys buildings and improvements as in a war.
- **Spells and acts that hand a city over without moving into it**: Disrupt, Basium's conversion,
  Cultural Annexation, a culture flip, Hyborem's Whisper, and a crusade's cities handed to a
  lender at its dissolution. Most need the caster inside the city, which the entry rule now
  refuses.
- **Espionage**: the spy's sabotage of an improvement.
- **Oath of Fealty** against a side at war.

### 13.13 Found while building it

- **A stack that splits is counted by its units, not its armies** (13.5). The rules' group move
  (C++ `groupMove`) takes each unit out of the group when it cannot make the step: it has no
  move left, or the step is blocked (an enemy entered the plot of a move carried on from an
  earlier turn). Each unit is then a group and, after the army sync, an army of its own. The
  first count followed the armies' squads, so a 2-squad stack could become 6 squads and a war;
  counting the units of each plot leaves the count as it was. What still counts more is a stack
  stretched over plots: a split whose units end the turn on two plots counts per plot.
- A countryside plot (a city's working plot) can be owned by another team than the city's, so
  the Raid order on a city at war may stand on the land of a third team in a raid war.

### 13.14 Screens

As built (2026-11-28; `crates/ffh-play/src/view/raid_war.rs`, `app/raid_war_view.js`, the
protocol in docs/HUMAN.md, "Raid wars"; shots in `docs/shots/raid-war/`, made by
`tools/raid-war-shots.mjs`; tests `crates/ffh-play/tests/raid_war.rs`,
`crates/ffh-play/assets/test/raid_war.test.mjs`). Every text is bare; the numbers are the defines'.

- **The keyword** `Raid war` (`KEYWORD_RAID_WAR`): `A limited border conflict with no war
  weariness.` / `Escalates to full war if either side attacks, enters, or bombards the other's
  city, pillages its land, or ends a turn with more than 2 squads in its territory.` / `Ends via
  peace treaty, or automatically after 8 turns with no squads in each other's territory (followed
  by a 10-turn truce).` / `Declaring without a Casus Belli grants the defender one until 20 turns
  after the raid war ends.` (one bullet a line). A test checks its numbers against the defines. Every place that names a raid war shows
  the chip; no text restates the rule (docs/PLAY_DESIGN.md 4.8): the declaration's question shows
  the reminder in its own box.
- **Declaring** (Foreign affairs, `declare_raid {team}`, refused with `war_refusal_text` of
  `team_declare_raid_refusal`): `Declare a raid`, offered while there is no war of either kind,
  disabled with the reason (`A truce with Sabathiel holds until turn 14.`). The question `Declare a
  raid?`: `Raid war on the Calabim.`, `Drawn in, as raid wars: the Svartalfar.` (the teams the
  vassal rules bring in, both sides; absent for none), `Their defensive pact partners may join
  them, as raid wars.` (only when the target holds a pact and its partners answer, section 14.4),
  the war's memory line (`They remember it: attitude toward you -2
  (fades).`), then the keyword's reminder in a box of its own, shown open. Buttons `Declare a
  raid`, `Cancel`. The human's declaration passes `new_diplo` false, as its war does.
- **Declaring war in a raid war**: `Declare war` stays offered; its question adds `The raid war on
  the Calabim becomes a war.`, and its preview (`war_parties` with the declaration's kind) counts
  the pairs in a raid war, which escalate.
- **The relation**: Foreign affairs' row shows the chip and `· squads on their land 1 of 2 · theirs
  on yours 0 of 2 · quiet turns 3 of 8` (`team_raid_squads_abroad` both ways; quiet turns elapsed =
  `RAID_WAR_QUIET_TURNS` - `team_raid_quiet_turns_left`); `truce until turn 14` while a truce holds.
  The view's player list carries `raid_war` (true in one; `war` stays true). No other surface of the
  main screen shows wars, so nothing else names the relation; the End turn button's tooltip carries
  the cap's question when it is crossed.
- **The cap's question**: when `player_raid_wars_over_cap(me)` is not empty, `end_turn` (forced or
  not; after the end-turn gate) answers `confirm raid_cap {wars: [{team, squads}], lines}`, one line
  per raid war: `Ending the turn declares war on the Calabim: 3 squads on their land (a raid allows
  2).` Buttons `Declare war` (resends with `declare_war: true`: the turn ends and `player_raid_war_cap`
  makes it a war) and `Cancel` (nothing). The End turn button's tooltip has the same lines while the
  count is over (`pending.raid_cap`). There is no automatic end of a human's turn (the AutoMoves rule
  moves groups, never ends the turn), so the command is the one path.
- **An order onto a city of the other side**: `move`, a `mission` MOVE_TO and `engage` onto a plot
  holding a city of the other side (revealed, not under false colours) answer `confirm raid_city
  {team, city, text}`: `Attacking Prespur declares war on the Calabim. A raid attacks no city.`
  Buttons `Declare war` (the order resent with `declare_war: true`: `team_declare_war` escalates the
  raid war, then the move or the engagement goes on; a go-to resent with `declare_war` is taken as
  the move it is) and `Cancel`. A refused declaration is the refusal.
- **Pillage and Bombard** (2026-11-29; the owner's words that day: "Don't refuse to pillage or
  whatever, just say that doing this would declare war"). That Bombard asks too, the texts below
  and the button's line are **(default)**. A Pillage or a Bombard the raid war alone refuses for a
  unit of the selection (`unit_pillage_asks_war`, `unit_bombard_asks_war`; units in boats skipped,
  a busy selection asks nothing) is
  offered enabled, with the line `Declares war on the Calabim.` (the action's `help`, drawn as a
  warning line in its tooltip and the card's description box) and `war` (the team); disabled with
  `war_refusal_text` when the declaration itself is refused. The `mission` answers
  `confirm raid_pillage {team, text}`: `Pillaging here declares war on the Calabim. A raid pillages
  nothing.`; a Bombard `confirm raid_city {team, city, text}`: `Bombarding Prespur declares war on
  the Calabim. A raid attacks no city.` Buttons `Declare war` (the mission resent with
  `declare_war: true`: `team_declare_war`, then the mission if it can start) and `Cancel`
  (`declare_war: false`: nothing). A question is asked only where the raid war is all that refuses:
  with no moves or no attack left, on fields without a road, a permanent improvement, in boats or
  as cargo the ordinary refusal stands, and no war is declared, so a yes never declares war and then
  fails to give the order.
- **Refused orders**: a Pillage or a Bombard the raid war refuses where no question can be asked
  because the unit has no moves left is shown disabled with `Axeman has no moves left.`
  (`view::raid_war::refusal_shown`: with moves the order asks, so the moves are the reason told
  **(default)**); on fields the fields rule's reason (`Fields are raided, not pillaged.`; only their
  road is pillaged).
  A ranged or air strike with no target but such a city in reach is shown disabled with `A raid
  attacks no city.` and asks nothing **(default)**: no unit in the data can strike (the units with
  an air range, the Eye and the Hawk, have no strength; none has an air bomb rate). Nobody gives
  an order in the passive cases (a unit's auto-raze on entering a plot, a forced attack, a unit set
  on a city by a spell, besieging), so they ask nothing and stay refused **(default)**. A Raid order, a field
  attack and capturing a civilian look as in a war.
- **Peace**: the trade screen offers the peace treaty in a raid war as in a war (a leader at war
  refuses to talk for some turns, as in a war); its item reads `Peace (ends the raid war)`; the
  screen shows the chip and the state line where a war says `You are at war.`
- **Messages**: the rules' lines (13.3-13.8) reach the logs of both sides, as a war declaration's
  do: `The Doviello declared a raid war on the Bannor.`, `The Doviello turned their raid war on the
  Bannor into a war.`, `The Doviello have 3 squads on the land of the Bannor (a raid allows 2). The
  raid war is now a war.`, `The raid war between the Doviello and the Bannor ends: no squad on the
  other's land and no patrol off its ports for 8 turns. Truce for 10 turns.` (the quiet end: its one line), `The Doviello and
  the Bannor ended their raid war.` (a treaty). None has a place, so none has a jump. An AI's raid war on the human opens its leader's
  declaration (the war's moment) with `Raid war declared on you.` (the chip, then the words); the
  turn report says `raid war: team 1 and we`, `war: we and team 1 (was a raid war)`, `raid war
  ended: we and team 1`.
- **Stages** (`ffh-play stage <kind> DIR`, a duel, seed 11, turn 4, the rival's capital cleared and
  walled, a Warrior in it, its first ring improved): `raid-war` (at peace, 6 Axemen of the human at
  the border), `raid-war-on` (the human's raid war, two armies of 3 on the first ring: one with a
  Catapult on a mine with a road, one on a cottage; the rival talks), `raid-war-over` (a third army:
  3 squads), `raid-war-raided` (the rival's raid war on the human, two armies of 3 of the rival's
  around the human's capital, its leader's declaration), `raid-war-quiet` (the quiet end run in the
  stage: peace, the truce, the messages).
- No new mesh, texture, atlas, instance buffer or shader.

## 14. Casus belli, war weariness and defensive pacts

The owner, 2026-11-29: "if a raided civ declares a war of conquest on the raiders, both civs are
considered 'defending' for the sake of war weariness; it's wars of conquest fought unprovoked that
trigger war weariness specifically"; on a raider that turns its own raid into a war of conquest:
"Yes, this should count as unprovoked"; "it might be good to have some concept of casus belli
exposed in the UI? We are basically saying that conquest wars with no casus belli get you war
weariness, with casus belli get you less (the defenders version). Other things we could have grant
casus belli also, so this abstraction probably pays. Raiding is obviously a thing that grants
casus belli to the defender"; "Defensive pacts only trigger if the attacker lacks casus belli".
On the proposal that wars no longer end defensive pacts, with one exception, the owner answered
"Works for me" (2026-11-29). Built in `crates/ffh-core/src/casus_belli.rs`.

### 14.1 Casus belli

A casus belli is a reason for war that a team holds against another team (`Team::casus_belli`,
`CasusBelli { cause, until }`). `LentUnits` (the owner, 2026-12-24; docs/CRUSADE.md, "Lending") is held
against a lender by each team its lent units fight, and by that team's master, until
`CASUS_BELLI_LENT_TURNS` (20, **default**) turns after the last fight; one that holds longer already
stays. The other cause is `Raided`:

- A raid war declared without a casus belli gives each team on the side it is declared on a
  `Raided` casus belli against each team on the declaring side, the cascade's pairs included
  (`until: None`: it holds while the raid war lasts). The declaring side holds none: a casus belli
  it held against its target is dropped **(default)**.
- A raid war declared by a team that holds a live casus belli against its target is a
  **reprisal** **(default)**. The declaring side holds that casus belli for the raid war's length
  (its cause kept, every pair of the cascade from its side). The target's side gains none and
  keeps what it held.
- When a raid war ends without becoming a war (a peace treaty, the quiet end), each casus belli
  between the two that held while it lasted holds `CASUS_BELLI_RAID_TURNS` (20, **default**) more turns: `until` is
  the last turn it holds on.
- A war of conquest that starts between two teams, by any path, uses up both teams' casus belli
  against each other.
- An eliminated team's entries are cleared both ways.

### 14.2 A war's standing

Every war of conquest has a standing on each side (`Team::war_standing`, `WarStanding`). It is set
when the war starts, for every pair the declaration puts at war:

- The declarer's side takes `Justified(cause)` when the root declarer held a live casus belli
  against its target, and `Unprovoked` otherwise.
- The target's side takes `Defending`.

The context of the root declaration (`WarCtx`) is carried through the cascade, so the target's
pact partners stay on the target's side even though, in the rules, they are the ones declaring.
This gives:

- A raided team that declares war is `Justified(Raided)`, and the raider is `Defending`.
- A raider that declares war is `Unprovoked`, and the raided team is `Defending`. The same holds
  when the raider crosses the cap (13.5).
- A raided team that crosses the cap is `Justified(Raided)`.

Every declaration with a named declarer is that team's own declaration **(default)**: a player's,
the AI's, a deal's, a card's, an event's, a vote's, a crusade lender's. Wars nobody chose have no
standing (`WarStanding::None` both ways): the always-war option (`team_declare_war_unattributed`)
and every pair with the barbarians **(default)**. A team that joins another team's war outside a
declaration takes its principal's standing against the enemy, and the enemy takes, against the
joiner, its standing against the principal **(default)**. That covers a new vassal, a master
joining its vassal's wars, and a merged team. A raid war joined this way copies the principal's
casus belli instead. Peace sets both standings back to `None`.

### 14.3 War weariness

`team_change_war_weariness` scales a positive change by `team_war_weariness_percent`:

- 100% for `Unprovoked` and for no standing (the amounts FFH2 gives).
- `WAR_WEARINESS_JUSTIFIED_PERCENT` (50%, **default**; the owner said "less") for `Justified` and
  `Defending`.

The land weighting of `team_change_war_weariness_at_plot` stays. The decay (a negative change)
is not scaled. A raid war still accrues none (13.7).

### 14.4 Defensive pacts

- Only the root target's defensive-pact partners are brought in, and only when the root declarer
  holds no live casus belli against it (`team_pacts_answer`). This holds for both kinds of war
  **(default)**.
- No declaration of the cascade brings in anyone's partners: not the declarer's, not the
  partners' own partners, not a master's.
- A war no longer ends the target's pacts. They stay in force whether or not they brought anyone
  in, and a later declaration on the target without a casus belli triggers them again.
- The root declarer loses its own pacts only when it declares without a casus belli (the
  pact-deal kill and `team_cancel_defensive_pacts`). With one, it keeps them. No declaration of
  the cascade, no joined war and no war nobody chose cancels a pact **(default)**.
- A deal between the two teams that go to war with each other, a pact between them included,
  still ends, as every deal between enemies does.
- Signing a pact while at war stays forbidden.
- The preview `team_wars_after_declaring` follows the same rules.
- `team_defensive_power_against(target, declarer)` is the target's defensive power without its
  partners when they would not answer.

### 14.5 What changed for the AI

The AI makes no new decision (a follower of the Council of Esus does: 14.10). Its war gates count the target's pact partners only where they
would answer:

- `territory_check`, `victory_target` and the bribe gate in `ffh-ai/src/diplomacy.rs` read
  `team_defensive_power_against`.
- `declare_war_trade_val` adds the partners' value only when `team_pacts_answer`.

### 14.6 API

- `CasusBelliCause { Raided }`, `CasusBelli { cause, until }`, `WarStanding { None, Unprovoked,
  Justified(cause), Defending }`.
- `Game::team_casus_belli(t, other)`: the live one.
- `team_war_standing(t, other)`.
- `team_declare_war_standing(t, other)`: what declaring now would give.
- `team_war_weariness_percent(t, other)`.
- `team_pacts_answer(t, other)`.
- `team_defensive_power_against(target, declarer)`.
- `team_declare_war_unattributed(t, other, new_diplo, war_plan)`.
- Defines `WAR_WEARINESS_JUSTIFIED_PERCENT` and `CASUS_BELLI_RAID_TURNS`
  (`data/json/rules_defines.jsonc`).
- Save format 77.

### 14.7 Invariants and telemetry

The harness (`ffh-harness/src/check.rs`) checks three things:

- A standing other than `None` exists only between teams in a war of conquest.
- `Defending` never faces `None`.
- No casus belli is held between two teams in a war of conquest.

The telemetry event `war` carries `standing`: the declaring team's, one of `unprovoked`,
`justified`, `defending` (a team drawn in on the target's side) or `none` (docs/TELEMETRY.md).

### 14.8 Screens

As built (`crates/ffh-play/src/view/casus_belli.rs`, `app/casus_belli_view.js`; the protocol in
docs/HUMAN.md, "Casus belli"; shots in `docs/shots/casus-belli/`, made by
`tools/casus-belli-shots.mjs`; tests `crates/ffh-play/tests/casus_belli.rs`,
`crates/ffh-play/assets/test/casus_belli.test.mjs`). Every text is bare, and the percents come
from the rules.

- **The keyword** `Casus belli` (`KEYWORD_CASUS_BELLI`): `A justified cause for war against a
  civilization.` / `With Casus Belli: 50% war weariness, your defensive pacts stay intact, and the
  target's pact partners do not join.` / `Without Casus Belli: full war weariness, your defensive
  pacts break, and the target's pact partners join.` / `The defending side always has 50% war
  weariness.` (one bullet a line). A test checks its percent against the define.
- **Foreign affairs' row**, under the relation, each casus belli line with the keyword's chip
  standing for its name:
  - `Casus belli: raided (while the raid war lasts)`, `Casus belli: raided (until turn 140)`:
    held by the human.
  - `Their casus belli: raided (until turn 140)`: held against the human.
  - In a war of conquest, its standing: `Unprovoked: war weariness 100%`, `Casus belli
    (raided): war weariness 50%`, `Defending: war weariness 50%`.
- **The questions that declare a war of conquest** add their lines and the keyword's chip:
  Foreign affairs' `Declare war`, a move's or an attack's `Declare war?`, and the raid war's
  questions (`raid_city`, `raid_pillage`, `raid_cap`; several wars at the cap prefix each line
  with the team).
  - Without a casus belli: `No casus belli: war weariness 100%.`, `Their defensive pact partners
    may join them.`, then `Your defensive pacts end.` when the human holds a pact.
  - With one: `Casus belli (raided): war weariness 50%.`, `Their defensive pacts do not apply.`
- **Other civilizations' pacts are not shown.** No line depends on a pact of a team other than
  the human's: the lines are the same whether or not the target has a pact. Who joins
  (`war_parties`) is the vassal rules' only, so which partners would answer is not shown either.
  After the declaration the new wars show on the rows, as always. A test compares two games
  that differ only by a pact between two AI teams.
- **The raid declaration**:
  - A reprisal adds `Casus belli: raided.` and `Their defensive pacts do not apply.`, and shows
    the Casus belli chip as well.
  - Without a casus belli, its pacts line `Their defensive pact partners may join them, as raid
    wars.` is shown as before, and it adds `Your defensive pacts end.` when the human holds a
    pact.
- **A war declared on the human**: under the leader's words, `Declared with a casus belli
  (raided). You are defending: war weariness 50%.` or `Declared without a casus belli. You are
  defending: war weariness 50%.`.
- **The text view**: a war reads `Decius (1, unprovoked)`, `(1, casus belli)` or `(1,
  defending)`. The casus belli held read `Casus belli: Decius (1, raided, until turn 140)` and
  `Casus belli against you: Kael (2, raided, while the raid war lasts)`.
- **Stages** (`ffh-play stage <kind> DIR`; four civilizations, seed 11, Small, turn 4, all met):
  - `casus-belli-raided`: the rival's raid on the human. The human has a pact with a third
    civilization, the rival with a fourth.
  - `casus-belli-raider`: the human's raid on the rival, with the same pacts.
  - `casus-belli-war`: the human's unprovoked war.
  - `casus-belli-defending`: the rival's unprovoked war on the human.

### 14.9 Not built

Other causes of a casus belli are not built (TODO.md).

### 14.10 Deniable raids

A raid war declared by a team that follows a religion with `deniable_raids` (the Council of Esus)
without a casus belli (`team_raid_is_deniable`; `council.rs`, 2026-12-23) gives the raided side no
casus belli, brings in none of its pact partners (`team_pacts_answer_kind`) and leaves the
raider's own pacts standing **(default)**. The declaration's dialog says so: `Council of Esus: they
gain no casus belli.`, `Their defensive pacts do not apply.` A war of conquest is not deniable.
