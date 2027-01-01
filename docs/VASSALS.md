# Vassals

This game's rules for vassal states, as built (the owner's decisions of 2026-11-28 and 2026-12-01,
docs/EMPIRE.md section 7). FFH2's vassals are the base: a vassal joins its master's wars and the
master its vassal's; techs are not shared; commerce tribute, automatic spare resources/mana,
diplomatic bloc rules, and coarse control levers are in section 6. Marked **(default)**: a rule
chosen for a gap, open to change when it plays badly.

## 1. When

- **Code of Laws** opens vassal agreements and capitulation (`vassal_trading` on `TECH_CODE_OF_LAWS`,
  cost 320; FFH2: Feudalism, cost 1400, retired on 2026-12-20: docs/PORTING.md). The master must
  know it (`team_is_vassal_state_trading`, `player_can_trade_item`).
- The game option **No Vassal States**, on the new-game screen, switches vassals off: no agreement,
  no capitulation, no vassal of one's own cities. It also ends colony maintenance
  (`city_calculate_colony_maintenance_times100`).
- A human cannot be an AI's vassal (as built). A vassal takes no vassals of its own, and a vassal
  cannot become a vassal of another (as built).

## 2. Vassals are permanent

- **No revolt.** FFH2's `CvTeam::canVassalRevolt` is gone, with the land the agreement was
  signed at (`Team::vassal_power`, `Team::master_power`; save format 71) and its defines
  (`VASSAL_REVOLT_OWN_LOSSES_FACTOR`, `VASSAL_REVOLT_MASTER_LOSSES_FACTOR`,
  `FREE_VASSAL_LAND_PERCENT`, `FREE_VASSAL_POPULATION_PERCENT`).
- **No cancelling.** A deal holding a vassal agreement (`TRADE_VASSAL`) or a surrender
  (`TRADE_SURRENDER`) is cancelled by neither party, ever (`deal_is_uncancelable_vassal_deal`).
  FFH2 let a vassal that had asked to be one cancel it after `PEACE_TREATY_LENGTH` turns, and one
  that capitulated cancel once it could revolt. The Diplomacy screen marks the deal's row
  `permanent`, and the `cancel_deal` command answers `A vassal agreement is permanent.`
- **No war between them.** Nothing starts a war between a vassal and its master
  (`team_declare_war` returns): the ordinary gate already refused it, and now a forced
  declaration (an event, a card, a vote, a cascade) does too. A war would have ended the deal.
  **(default)**
- **A traded resource that lapses** in a vassal deal ends on its own; the agreement stays
  (`deal_verify`; FFH2 cancelled the whole deal). **(default)**
- **The bond ends only** when the vassal or the master is eliminated (`team_change_alive_count`
  frees the vassals of a dead team; a dead player's deals are killed, `player_kill_all_deals`),
  with one exception kept as built: **a master that becomes a vassal itself** (agreement or
  capitulation) loses its own vassals, which become free civilizations (`team_set_vassal`, "All our
  vassals now become free"; and `deal_add_trades`, which frees a capitulating team's vassals before
  the peace is signed). FFH2 does the same: a vassal holds no vassals.
- A permanent alliance merges two teams; it is not open to a master and its vassal (as built:
  `TRADE_PERMANENT_ALLIANCE` needs neither team to be a vassal).

## 3. What stays as built

- **Cities between master and vassal** (`TRADE_CITIES`, `player/diplomacy_trade.rs`): a vassal
  trades no city away, and a master trades none to its own vassal, but for the city's liberation
  player (`city_liberation_player`). A master passes a city to a vassal by `Give city…` instead
  (6.4): any city but its capital, on any landmass. Nothing brings one back.
  *Consequence* for a trade (the rule unchanged): the liberation player of a city is first a living
  civilization whose `parent` is its owner and whose capital is on the city's landmass, the first
  such in player order. A vassal formed of one's own cities has its parent set, so on the capital's
  own landmass it becomes the liberation player of the master's other cities there: the master may
  then trade those cities to it. With two such vassals on one landmass, the first in player order is
  named.
- **Score and victory**: a master is credited half its vassals' people and land (docs/SCORE.md); a
  conquest victory counts vassals as conquered.
- **The AI** (docs/AI.md, "Vassal states"): how it decides to offer vassalage or to capitulate is
  unchanged; only the technology it needs moved. What it does with a vassal of its own cities:
  section 4. It no longer weighs the revolt: no vassal deal can be cancelled.

## 4. A vassal of your own cities

Replaces FFH2's colonies (`CvPlayer::splitEmpire`: a vassal of a player's cities on a landmass
other than its capital's, where it held at least two, one a landmass). The owner on 2026-11-28:
"I do think we want to allow vassalizing your own cities as answer to spiraling maintenance
costs", "three cities be the minimum".

- **The rule** (`player_form_vassal_refusal`, `player_form_vassal`, `player/turn.rs`): a player
  forms a vassal of the cities it picks. No technology, no landmass condition. Refused, checked in
  this order, with these texts:
  1. `Vassals are switched off in this game.` (the No Vassal States option)
  2. `A vassal cannot form a vassal.`
  3. `Needs at least 3 cities.` (`VASSAL_MIN_CITIES` = 3, `rules_defines.jsonc`)
  4. `Needs a capital.` (as built: a colony needed its owner's capital) **(default: the text)**
  5. `The capital cannot be given.`
  6. `Carcosa cannot be given away.` (2026-12-28; docs/ARMAGEDDON_ENDING.md)
  7. `No leader is free to rule it.` (`player_get_split_empire_leaders` is empty)
  8. `A civilization that can win only the Demonic victory can take a lifeboat only by conquest.`
     (2027-01-01: a lifeboat's city is among them and the leader picked is of such a civilization;
     docs/ARMAGEDDON_ENDING.md, "Lifeboats")

  A city that is gone, not the player's, or listed twice makes the command invalid, not refused.
  A colony's cities had no other condition (outposts, disorder, occupation: none), so none is
  added.
- **What forming does** (as `splitEmpire` did for a landmass, for the cities chosen): a new player
  slot (`Game::add_player`); its civilization and leader are picked as built
  (`player_pick_vassal_leader`: a free preferred minor leader of the player's own civilization
  first, else a civilization not in the game; +1000 for the player's own civilization, a
  graphical-only leader and its derivative civilization, plus a draw of 1-100 each); `parent` the
  player (the liberation rule, `city_liberation_player`, reads it, unchanged); every tech of the
  player's team (not its Wonders, which go with the cities that house them); the player's vassal (`team_assign_vassal`, `TRADE_VASSAL`: permanent, section 2);
  each city passes as a trade does with its culture, and `COLONY_NUM_FREE_DEFENDERS` conscripts;
  each city's guard squad passes on as it stood (a hand-over, docs/SIEGES.md "A change of owner");
  the map the player has revealed. No gold (as built).
- **What differs from the colony** (each a **(default)**, chosen where the brief was silent):
  - the plots' culture that goes is the chosen cities' own plots and the plots each works or would
    work (`working_city`); FFH2 moved the whole landmass's and its coast's, which on the capital's
    own landmass would strip the capital;
  - the land units of the player in a chosen city pass with it (`unit_convert`), except heroes and
    units that need a state religion or civic the new civilization lacks, which would desert it at
    once (2026-12-23); ships in port stay the player's. A colony's units stayed the player's (and were pushed out of
    the cities), which would make the effect text false;
  - a human's vassal is played by the game's AI; an AI's by its own controller (as built).
- **The screen** (`crates/ffh-play`): the Cities list (`F1`) has `Form a vassal…`, which opens the
  picker (`assets/app/vassals.js`, the `form_vassal` query, `view/vassals.rs`): the player's cities
  with a checkbox each, the capital disabled with `The capital cannot be given.`;
  `Cities chosen: 2. Needs at least 3.` while short, `Cities chosen: 3.` when enough;
  `Ruler: <leader>, <civilization>.` (previewed on a copy of the game's generator: forming then
  draws the same ruler); `Effect: these cities and the land units in them pass to a new
  civilization, except heroes and units that need a state religion or civic it does not have. It is
  your vassal for the rest of the game.`; the button `Form vassal`, disabled with the first
  failing reason in red above it. It asks first: `Form a vassal of 3 cities? This cannot be
  undone.` with `Form vassal` and `Cancel`, then sends the `form_vassal` command.
  Not shown: the maintenance of the cities chosen. The rules have no maintenance calculation to
  show (no `*_calc` read, docs/PLAY_DESIGN.md 4.9), so the line is left out.
  Screenshots: `docs/shots/vassals/` (`tools/vassals-shots.mjs`, `ffh-play stage vassals`): the
  picker short of cities and with enough, the confirmation, and Foreign affairs' row of the vassal
  formed with its permanent deal.
- **The AI** (`ffh-ai/src/vassals.rs`, `form_own`): forms a vassal of the cities, at least 3, that
  its best plan for the empire hands over, weighed against another government, courthouses, and
  keeping them all (`city_plans.rs`, docs/AI.md "Vassal states"; until 2026-12-28 its 3 costliest
  cities whenever it was in financial trouble), once a turn, after its diplomacy. Never a human's
  cities. Trace line: `forms vassal ... of N cities (maintenance M
  gold a turn), keeps K`; telemetry counts it as `vassal` `formed`. It is also counted on the new player as `vassal`
  `formed_at` (value: the turn). Count under the first rule (seeds 1-64, 300 turns, on master `0fa12935`): 53 vassals
  formed (159 cities); all 53 alive at turn 300 and still vassals, with 217 cities (25 lost: 17 to
  civilizations, 8 to barbarians; 41 founded, 42 taken); median age 60 turns. Not yet judged as a
  behaviour (docs/AI.md, "The improvement scheme"). The stats counted each city handed over as
  `captured civ<-civ` then; they now count it as `handed_over` (section 5.4). The FFH2 C++ AI's colony
  split (`AI_doSplit`, in the benchmark crate) does nothing now.

## 5. A captured city and the puppets

The owner's rules (2026-11-28). A conqueror keeps, razes or returns a city it takes, gives it to
a vassal of its own of the old owner's civilization, or forms such a vassal of it at once; and a
civilization that capitulates to a master with such a vassal passes whole to it. "Puppet states
are thematic." (A first version held the captured city, dead, until the war ended and then formed
the vassal; it was built and dropped the same day: a held city made nothing for a median of 20
turns and needed a pile of edge rules, and Give already passed a city mid-war.) Code:
`player/capture.rs`, `player_acquire_city` (`player/cities.rs`), `player_found_vassal`
(`player/turn.rs`), `implement_deal` (`game/turn.rs`).

### 5.1 One question, before anything is lost

A conquest asks the conqueror's controller once (`Controller::conquered_city_choice`), about the
city as it stands: still the old owner's, with its full population and buildings. The question
(`ConqueredCityQuestion`, `Game::player_conquered_city_question`) carries what is offered and
what Keep costs; the answer drives the acquisition, in one place (`player_acquire_city`). This
moves FFH2's question, asked after the citizen was taken and the buildings rolled (docs/PORTING.md,
"Changes from FFH2").

- **Keep** (option 0), **Raze** (offered when the city could be razed once taken:
  `player_could_raze_conquest`) and **Return it to X** (the liberation player once the conqueror
  owns it, a teammate, open-borders partner or vassal of the conqueror:
  `player_conquered_city_gift_to`, `city_liberation_player_as`) behave as in FFH2, with the
  conquest's losses (Keep: a citizen, each building kept at its `conquest_probability`, the
  occupation turns).
- **Form a vassal** (5.2) and **Give to <vassal>** (5.3) lose nothing.
- Who is asked: a human whenever more than Keep is shown; an AI only when Form is offered or a
  vassal could be given the city, and of an AI's answer only Form and Give are taken: its raze
  decision stays where it was (`raze_conquered_city`, after the losses). An answer not offered keeps
  the city. An auto-razed city (`player_conquest_is_auto_raze`: size 1 at its largest, a city
  elimination limit, One City Challenge for a human conqueror) asks nothing.
- What the question carries for a screen: `can_raze`, `gift_to`, `form_vassal`
  (`CaptureVassalOffer`: offered, refused with its `CaptureVassalRefusal`, or hidden), `give_to`
  (the vassals), `keep_losses` (`KeepLosses`: the population lost, the buildings at risk with their
  percent kept, the buildings no capture keeps, those the conqueror's civilization has no version
  of (`no_version`: always lost by Keep and Return), the occupation turns). A stronghold's own Wonder
  building always survives, so it is in none of these lists.
- ffh-play's `keep_city` decision lists, in this order, `keep`, `raze`, `gift`, `form`, then
  `give:<player>` per vassal; the new options follow FFH2's, so a journal's option index for keep,
  raze and gift is unchanged. Its labels and texts: 5.6.

### 5.2 Form a vassal

`Game::player_capture_vassal_refusal(p, city)`: the first failing check, in this order; `None`
when offered.

- Not offered, and not shown: the game option No Vassal States (`Off`); the old owner is the
  barbarians or has no civilization (`NoCivilization`); the conqueror is a crusade Host
  (`CrusadeHost`); a recapture: the conqueror's team has the most culture in the city
  (`Recapture`); the conqueror's team has a living vassal of that civilization (`HasVassal`:
  Give is the option, fewer and larger vassals) **(default)**.
- Shown, refused: `Carcosa cannot be given away.` (2026-12-28; checked before the living
  vassal of that civilization, and Carcosa is not offered to one either, 5.3); `A civilization that can
  win only the Demonic victory can take a lifeboat only by conquest.` (2027-01-01: the city is a
  lifeboat and the old owner's civilization such a one; docs/ARMAGEDDON_ENDING.md, "Lifeboats"); `A vassal cannot form a vassal.` (the conqueror's team is a vassal); `No leader
  of the Bannor is free to rule it.` (no leader would be free for a new civilization of the old
  owner's civilization, by the Sundering's order: `sundering::faction_leader`, a preferred minor
  leader, then a major, then a legacy minor, none ever in play).

Taken (`player_form_capture_vassal`): the conqueror acquires the city intact (no citizen lost,
every building that can be captured kept, also one the conqueror has no version of, a
`never_capture` building lost as in any capture, no occupation turns; the capture's gold as in any conquest **(default)**), and at the end of the
acquisition it passes to a new vassal (`player_found_vassal`, shared with section 4):

- a new player slot (`add_player`), played by the conqueror's controller (an AI's) or the game's AI
  (a human's); `parent` the conqueror; the conqueror's permanent vassal (`team_assign_vassal`); the
  conqueror's revealed map; `COLONY_NUM_FREE_DEFENDERS` conscripts in the city; its first city takes
  its civilization's palace; the city's guard squad passes on as it stood (the conquest's weak
  guards, docs/SIEGES.md "A change of owner");
- its ruler: the old owner's civilization, the leader by the Sundering's chooser
  (`sundering::choose_faction_leader`: a random free preferred minor leader, then the first free
  major, then the first legacy minor). If none is free any more at that moment, the city stays the
  conqueror's, intact **(default)**;
- **techs: the old owner's team's**, not the conqueror's **(default)**, and not its Wonders, which go
  with their cities;
- **culture**: the old owner's culture in the city, on its plot and on the plots of its radius it
  works or that no other city works becomes the vassal's, and the old owner's there becomes 0 (no
  foreign-culture unhappiness, no flip back); the conqueror's own culture on those plots and the 8
  around the city stays the conqueror's **(default)**;
- **units: the conqueror's units stay its own**;
- one city is enough. As any vassal, it joins its master's wars, the war with the old owner
  included.

Message to the conqueror, at the city: `Vallus passes to Sabathiel of the Bannor, your new vassal.`
Telemetry: `vassal` `formed_capture` (value: the cities) and `formed_at` on the new player.

### 5.3 Give to an existing vassal

For each living vassal of the conqueror's team whose civilization is the old owner's (the old
owner itself, at war, is not one), in player order: an option (`player_conquered_city_vassals`;
none for a crusade Host, a barbarian old owner, or Carcosa; no lifeboat to a vassal that wins only the
demonic way). Offered whatever Form's answer, a recapture
included **(default)**. The city passes at once and intact (`city_pass_intact`: as a trade passes
a city, no citizen lost, no building rolled, no occupation turns; its guard squad passes on as it
stood), with the old owner's culture in it as in 5.2. Message: `Vallus passes to Sabathiel of the Bannor, your vassal.` Telemetry:
`vassal` `given`.

### 5.4 A capitulation into the puppet

When a civilization capitulates (a deal holding `TRADE_SURRENDER`) to a master whose team has a
living vassal of the capitulator's civilization (the puppet: `team_puppet_of`, the one with the
most cities, ties to the lower id; any vassal of that civilization, formed at a capture or not
**(default)**), it does not stay a vassal (`team_absorb_capitulation`):

- every city of it passes, intact, to the puppet, with its culture (`city_pass_intact`);
- the puppet gets the techs the capitulator's team has and it lacks **(default)**, and its Wonders with
  the cities that house them;
- the capitulator's land units standing in those cities pass with them; the rest are lost with it
  **(default)**;
- it is then eliminated (no city and no unit left: `player_verify_alive`), which ends its vassal
  deal and its wars; `Player::absorbed_by` names the puppet (save format 74).
- A capitulating team of several players: each player by its own civilization **(default)**. A
  player without a puppet stays a vassal, as before; so does a capitulation to a master with none.

**Where and why there**: at the end of `implement_deal`, once the deal's trades are done (its
peace made, the vassalage set), not inside them; a city already changes hands inside a deal
(`TRADE_CITIES` through `TASK_GIFT`), so passing cities after it is as safe, and it leaves no window
in which the capitulator, cityless, still fights. The AI that capitulated stops its turn there
(ffh-ai `play_turn`).

**Told before it agrees**: the capitulation item's text, where a human sees it (the trade screen's
item, the AI's offer dialog): for the master `Capitulation: their cities pass to Sabathiel of the
Bannor, your vassal.`; for a human who would capitulate `Capitulation: your cities pass to
Sabathiel of the Bannor. Your game ends.` A human may still choose it **(default)**.

**Messages**: to the master `The Bannor capitulate: their cities pass to Sabathiel of the Bannor,
your vassal.`; to the others who have met both `The Bannor capitulate to the Calabim: their cities
pass to Sabathiel of the Bannor.` Telemetry: `vassal` `absorbed` on the master and `absorbed_into`
on the puppet (value: the cities), so eliminations can be read with and without it; `ffh stats`
counts those cities as `handed_over`, not as captures (`captured_civ`).

When a capitulation can be demanded is section 7's. The AI does not look at the puppet when it
demands one.

### 5.5 Checks, telemetry, the AI

- The rules check their own result (`player/capture.rs`): a vassal formed at a capture is a vassal
  of the conqueror's team and of the old owner's civilization; an absorbed civilization is dead with
  no city. The harness (`ffh-harness/src/check.rs`) checks that no player is alive in a dead team
  and no living team is the vassal of a dead one.
- Telemetry (docs/TELEMETRY.md): `vassal` `formed_capture`, `given`, `absorbed`, `absorbed_into`.
- The AI (docs/AI.md, "Vassal states"): `vassals::capture_choice`.

### 5.6 Screens

The texts as the game prints them (`crates/ffh-play/src/decision.rs` `keep_city` and `offer`,
`src/view/vassals.rs` `capitulation_text`, `src/view/diplo.rs`; the page: `assets/app/modals.js`,
`decision_view.js`, `state.js` `tradeItemLabel`). Bannor, Vallus and Sabathiel stand for the
names of the game. Screenshots: `docs/shots/capture-vassal/` (`tools/capture-vassal-shots.mjs`;
stages `capture-vassal`, `capture-vassal-give`, `capture-vassal-noleader`, `capture-vassal-carcosa`, `capitulate-puppet`).

- **The question**, title `Captured city`; the text `You have captured Vallus (size 5).` with its
  buildings; each option's effect under its label:
  - `Keep`: `Lost: 1 population. May be lost: Library (kept 25%), Market (kept 25%). Lost in any
    capture: Palace. Occupation: 5 turns.` (the parts that apply; `Nothing is lost.` when none; a
    building the conqueror's civilization has no version of is in the first part:
    `Lost: 1 population, Alchemy Lab.`);
  - `Raze`: `The city is destroyed.`;
  - `Return it to <player>`: the same losses as Keep;
  - `Form a Bannor vassal`: `Nothing is lost. Passes now to a new Bannor vassal of yours.`
    (`Lost in any capture: Palace.` in place of `Nothing is lost.` when a `never_capture` building
    is there); refused, it is disabled and its reason comes first, in red (`DecisionOption::reason`);
  - `Give to Sabathiel of the Bannor`: `Nothing is lost. Passes to this vassal now.` (or the
    `never_capture` line first);
  - the advisor's pick is marked as for any decision.
- **The capitulation item** (5.4): its text in place of the item's name, on the trade screen and
  in the AI's offer dialog (`They give: Capitulation: their cities pass to ..., your vassal. You
  give: nothing.`).
- **Messages** (5.2, 5.3, 5.4) are marked at the city: they are in the messages with a jump to it.

## 6. Vassal control, tribute, resources, and the diplomatic bloc

The owner's rules (2026-12-01; docs/EMPIRE.md section 7.6). Vassals are permanent AI subjects with
no path to victory, directed through coarse levers rather than micromanagement. Code:
`crates/ffh-core/src/vassals.rs` (save format 84), `crates/ffh-ai/src/{production,finance,armies,campaign,military,raid_wars,vassals}.rs`,
`crates/ffh-play/src/{view/vassals.rs,command.rs,query.rs}`, `crates/ffh-play/assets/app/vassals.js`.

### 6.1 Always AI, no victory, one diplomatic bloc

- **Always AI, no victory**: a vassal has no path to victory (`test_victory_team` returns
  `(false, false)` for every victory type on any vassal team, and `test_victory` skips vassals).
  A player that becomes a vassal is switched to AI control (`team_set_vassal`). Vassals never
  push back against mandates or waypoints, and never initiate wars, raid wars, or independent
  diplomacy on their own.
- **One diplomatic bloc**: third parties treat a master and its vassals as one diplomatic entity.
  - Third parties cannot contact or trade directly with a vassal (`player_can_contact`,
    `player_can_trade_item`); Foreign Affairs marks a rival's vassal as `vassal of <Master>` /
    `via <Master>`.
  - Open borders cascade across the bloc (`team_set_open_borders`): opening or closing borders
    with a master opens or closes them with every vassal, and becoming a vassal syncs open borders
    to its master's treaties and cancels its existing third-party deals.
  - **Shared raid-war cap**: the 2-squad cap in a raid war counts squads abroad across the whole
    bloc (master + all vassals, `team_bloc_raid_squads_abroad`). A vassal never escalates a raid
    war on its own (`player_raid_wars_over_cap`).

### 6.2 Palace mana and automatic spare resource flow

- **Palace mana is never tradeable and never flows from vassals** (`player_palace_mana_bonuses`,
  `player_get_num_tradeable_bonuses`): mana spheres granted by a civilization's capital palace are
  tied to civilization identity, cannot be traded to anyone, and never flow to a master.
- **Automatic spare resources and spare map-node mana** (`vassals_sync_resources`,
  `Player::vassal_bonus_to`, `Player::vassal_bonus_sent`): each living vassal keeps 1 copy of
  every connected resource and map-node mana sphere; every excess non-palace copy (excluding raw
  mana and obsolete bonuses) flows automatically to its master without trade deals. Updated on
  every plot-group recalculation, vassalage change, city transfer, and player death.

### 6.3 Commerce tribute (10% / 0%)

- **10% under Economy or Steady, 0% under Mobilize** (`VASSAL_TRIBUTE_PERCENT = 10`,
  `VassalMandate::tribute_percent`): a vassal that is not on a military buildup (`Economy` or
  `Steady`) sends 10% of its gold and research commerce per turn to its master; a vassal on
  `Mobilize` pays 0% so it keeps its full commerce to fund a military buildup.
- Deducted from the vassal's `player_get_commerce_rate` and added at empire level to the master's
  `player_get_commerce_rate`, split by the master's Research/Gold sliders (not multiplied by
  capital buildings). Shown in the Vassals screen and as its own income line on the Finance screen
  (`F2`), each with a full calculation tooltip (`player_vassal_tribute_calc`).

### 6.4 Coarse control levers and military readiness

All controls live on `Team` (`vassal_mandate`, `vassal_war_offense`, `vassal_raid_offense`,
`vassal_waypoint`; save format 84) and are always accepted without refusal:

- **Mandate** (`VassalMandate`, default `Steady`):
  - `Economy` (10% tribute): field soldier target is 0; skips campaign/siege training and trims
    excess field soldiers (>2) during peace.
  - `Steady` (10% tribute): normal peacetime standing force.
  - `Mobilize` (0% tribute): builds up to a wartime field force even during peace, rallies units
    into its main army at peace, and suppresses peacetime disbanding (down to a 35% research floor).
- **War and raid participation**:
  - `Conquest wars` (`vassal_war_offense`, default on): `Fight` vs. `Hold home`. When off (or on
    `Economy`), the vassal skips offensive civ campaigns and restricts combat targets to its own
    bloc's territory.
  - `Raid wars` (`vassal_raid_offense`, default off): `Active` vs. `Hold home`. When on, the
    vassal fields raiding parties up to the bloc's remaining raid-war squad cap.
- **Waypoints** (`VassalWaypoint`, default `None` / Home defense): `Assault <city>` (enemy city),
  `Defend <city>` (bloc city), `Support <army>` (master land army), or `Raid <city>` (enemy
  city). Stale waypoints auto-clear when the target city falls, changes bloc, or the supported army
  is disbanded or destroyed (`vassals_clean_waypoints`). An AI vassal's stack follows `Defend` and
  `Support` only with a way there; without one it has its other work (`military::vassal_waypoint`).
- **Give city** (`player_transfer_city_to_vassal`): transfers any city of the master but the capital and Carcosa, and no lifeboat to a vassal that wins only the demonic way,
  intact to a living vassal (`city_pass_intact`; master's units stay the master's).
- **Military readiness & economic weight** (`player_vassal_military_status`): reports `Unready`
  (below 75% of mandate target and at least 2 soldiers short), `Ready` (on target within sustainable
  budget), or `Overweight` (unit upkeep ≥35% of commerce, or research <35% with ≥6 gold per turn
  unit upkeep, or excess field units to trim under `Economy`/`Steady`), together with field soldiers
  vs. target, unit upkeep, sustainable research share, a 1-line status summary, and a full tooltip
  breakdown.
- **AI masters** (`ffh-ai/src/vassals.rs`, `direct_vassals`) give all their vassals the same orders:
  `Mobilize` while at full war or preparing one, else `Economy` while in financial trouble, else
  `Steady`; conquest wars on only at full war or preparing one; raid wars always off; at full war
  the waypoint `Assault` on their own war target, else none.

### 6.5 Screens and screenshots

- **Vassals screen** (`F8`, HD-2D left rail, `assets/app/vassals.js`, `vassals` query): bloc
  summary (vassal count, total field soldiers, readiness counts, total commerce tribute with calc
  tooltip, auto-flowing resources & mana chips), bloc-wide quick switches (set all vassals' mandate
  or waypoint in one click), and per-vassal cards (portrait, readiness badge with calc tooltip,
  1-line status, current research, Mandate segmented buttons, Conquest/Raids offense toggles,
  Waypoint picker with Show/Clear, tribute with calc tooltip, flowing chips, `Give city…` transfer
  control, and `Form a vassal…`).
- **Map city tile panel** (`assets/app/units.js`): when you hold at least one vassal, selecting
  any city tile offers direct-on-map `Vassals waypoint` buttons (`Defend <city>` for bloc cities,
  `Assault <city>` and `Raid <city>` for rival cities).
- Screenshots: `docs/shots/vassals/` (`tools/vassals-shots.mjs`; stages `vassals` and
  `vassals-control`): `vassals-screen.png`, `vassals-finance.png`, `vassals-diplo-blob.png`,
  `vassals-map-pin.png`.

## 7. Forced capitulation

The owner's decision, 2026-12-31: an objective rule in place of the AI's hidden judgement of a lost
war. `crates/ffh-core/src/capitulation.rs`; the defines are `CAPITULATION_HOLD_TURNS` (5) and
`CAPITULATION_HOLD_TURNS_PER_CITY` (1).

**Hold the capital an enemy had when your war began for 5 turns, and 1 more for each city it still
has. You may then demand its capitulation, and it cannot refuse.**

- **The war's capital** is the city the enemy's Palace stood in when the war of conquest began
  (`Team::war_capitals`, save format 119). A Palace that moves changes nothing. A team without a
  capital then has the first it gets. Peace forgets it. A raid war has none.
- **The hold** counts at the start of the loser's team's turn. A city there held by you or a vassal of
  yours counts.
  - *Paused while the city is invested* (docs/SIEGES.md): the count waits.
  - *Lost, razed or returned*: the count starts over at 0. A razed capital can never be held.
- **The need falls with the loser's cities**, so taking more of them brings the capitulation nearer.
- **What bars it**: the winner lacks Code of Laws; No Vassal States; Always War or a war that cannot
  change; either side a vassal; the Armageddon Counter has
  reached 100 (the owner, 2026-12-31: a civilization with a lifeboat ready is not forced out of the ending); a human loser against an AI (section 1).
- **No way out**: while an enemy holds its capital towards a capitulation, a civilization becomes
  nobody else's vassal (`team_capital_is_held`). Peace with the captor still ends the war.
- **There is no other capitulation.** The deal's item (`TRADE_SURRENDER`) exists only once the demand is
  due; the AI no longer offers one. What follows is as before: a vassal, or its cities to the puppet
  (5.4).

**Screens** (`crates/ffh-play/src/view/capitulation.rs`, `assets/app/diplo.js`). The enemy's row in
Foreign affairs, once its capital is revealed: `Their capital: Vallus. Hold it 9 turns to demand
capitulation.`, then `Their capital: Vallus. Held: 3 of 9 turns.`, with `Paused while invested.` or
`Needs Code of Laws.` where they apply, and the calculation as its tooltip (`Turns to hold: 5 + 4 cities
× 1 = 9.`). While you hold it, **Demand capitulation** (`demand_capitulation {team}`), disabled with its
reason until it is due; it asks first. When it falls due you are told once: `You can now demand the
capitulation of the Bannor.`

**On the map** (the owner, 2026-12-31; the city view's `hold`, `assets/app/plates.js`, `r3d/hud.js`)
a capital's plate wears a gold crown. Another civilization's says in its tooltip what holding it does
(`Hold it 9 turns to force their capitulation.`; `In a war of conquest, hold it 9 turns ...` while you are
not in one), `Only before the Armageddon Counter reaches 100.`, and the calculation. Once you hold the war capital its plate has a crowned ribbon: violet
with a segment a turn needed and `3/9` while you do; grey `3/9 · Paused` while it is invested; bright
`Demand capitulation` once due, which opens the prompt. Its tooltip has the state and the
calculation. HD-2D only.

**The prompt** (`pending.capitulations`, `diplo.js` `openCapitulation`) opens by itself in the turn's
popups when a demand is due, on the city: **Demand capitulation**, **Later** (asks again next turn) or
**Fight on** (not again while it stays due; kept by the page, so a reload asks once more). It does not
hold the end of the turn.

The text view's `At war with` line says the same. No line warns a
human loser, as no AI can force one.

**The AI**: docs/AI.md, "Vassal states". Stages `capital-target`, `capital-held` and `capital-due`; screenshots
`docs/shots/capture-vassal/capital-held.png`, `capital-due.png`, `demand.png`, `hold-*.png`, `capital-crown.png` and
`prompt.png` (`tools/capture-vassal-shots.mjs`).
