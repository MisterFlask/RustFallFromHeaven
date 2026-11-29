# Vassals

This game's rules for vassal states, as built (the owner's decisions of 2026-11-28, docs/EMPIRE.md
section 7). FFH2's vassals are the base: a vassal joins its master's wars and the master its
vassal's; it pays no tribute and owes no levy; techs are not shared (docs/PORTING.md, "Vassals are
plain vassals"). Marked **(default)**: a rule chosen for a gap, open to change when it plays badly.

## 1. When

- **Code of Laws** opens vassal agreements and capitulation (`vassal_trading` on `TECH_CODE_OF_LAWS`,
  cost 320; FFH2: Feudalism, cost 1400). The master must know it (`team_is_vassal_state_trading`,
  `player_can_trade_item`).
- The game option **No Vassal States**, on the new-game screen, switches vassals off: no agreement,
  no capitulation, and a card's new civilization is not born a vassal (it signs open borders and
  a defensive pact with its founder instead, docs/CARDS.md).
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
  that capitulated cancel once it could revolt. The Diplomacy screen shows the deal's row with
  `A vassal agreement is permanent.`, and the `cancel_deal` command answers the same.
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
  player (`city_liberation_player`).
  *Consequence* (the rule unchanged): the liberation player of a city is first a living civilization
  whose `parent` is its owner and whose capital is on the city's landmass, the first such in player
  order. A vassal formed of one's own cities has its parent set, so on the capital's own landmass it
  becomes the liberation player of the master's other cities there: the master may then trade
  those cities to it. With two such vassals on one landmass, the first in player order is named.
- **Score and victory**: a master is credited half its vassals' people and land (docs/SCORE.md); a
  conquest victory counts vassals as conquered.
- **The AI** (docs/AI.md, "Vassal states"): how it decides to offer vassalage or to capitulate is
  unchanged; only the technology it needs moved. What it does with a vassal of its own cities:
  section 4. It no longer weighs the revolt: a card's born
  vassal kept its vassalage until the revolt rule freed it; now no vassal deal can be cancelled.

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
  6. `No leader is free to rule it.` (`player_get_split_empire_leaders` is empty)

  A city that is gone, not the player's, or listed twice makes the command invalid, not refused.
  A colony's cities had no other condition (outposts, disorder, occupation: none), so none is
  added.
- **What forming does** (as `splitEmpire` did for a landmass, for the cities chosen): a new player
  slot (`Game::add_player`); its civilization and leader are picked as built
  (`player_pick_vassal_leader`: a free preferred minor leader of the player's own civilization
  first, else a civilization not in the game; +1000 for the player's own civilization, a
  graphical-only leader and its derivative civilization, plus a draw of 1-100 each); `parent` the
  player (the liberation rule, `city_liberation_player`, reads it, unchanged); every tech of the
  player's team; the player's vassal (`team_assign_vassal`, `TRADE_VASSAL`: permanent, section 2);
  each city passes as a trade does with its culture, and `COLONY_NUM_FREE_DEFENDERS` conscripts;
  the map the player has revealed. No gold (as built).
- **What differs from the colony** (each a **(default)**, chosen where the brief was silent):
  - the plots' culture that goes is the chosen cities' own plots and the plots each works or would
    work (`working_city`); FFH2 moved the whole landmass's and its coast's, which on the capital's
    own landmass would strip the capital;
  - the land units of the player in a chosen city pass with it (`unit_convert`), heroes excepted;
    ships in port stay the player's. A colony's units stayed the player's (and were pushed out of
    the cities), which would make the effect text false;
  - a human's vassal is played by the game's AI; an AI's by its own controller (as built).
- **The screen** (`crates/ffh-play`): the Cities list (`F1`) has `Form a vassal…`, which opens the
  picker (`assets/app/vassals.js`, the `form_vassal` query, `view/vassals.rs`): the player's cities
  with a checkbox each, the capital disabled with `The capital cannot be given.`;
  `Cities chosen: 2. Needs at least 3.` while short, `Cities chosen: 3.` when enough;
  `Ruler: <leader>, <civilization>.` (previewed on a copy of the game's generator: forming then
  draws the same ruler); `Effect: these cities and the units in them pass to a new civilization.
  It is your vassal for the rest of the game.`; the button `Form vassal`, disabled with the first
  failing reason in red above it. It asks first: `Form a vassal of 3 cities? This cannot be
  undone.` with `Form vassal` and `Cancel`, then sends the `form_vassal` command.
  Not shown: the maintenance of the cities chosen. The rules have no maintenance calculation to
  show (no `*_calc` read, docs/PLAY_DESIGN.md 4.9), so the line is left out.
  Screenshots: `docs/shots/vassals/` (`tools/vassals-shots.mjs`, `ffh-play stage vassals`): the
  picker short of cities and with enough, the confirmation, and Foreign affairs' row of the vassal
  formed with its permanent deal.
- **The AI** (`ffh-ai/src/vassals.rs`, `form_own`; a rule, not yet measured as a behaviour): a
  civilization not under a governed civic (`player_civics_govern`), in financial trouble
  (`production::financial_trouble`: its research slider pushed under 40% to pay its costs) and
  that would keep at least 4 cities forms a vassal of its 3 cities of the highest maintenance
  (`City::maintenance`, ties to the lower id), the capital left out; once a turn, after its
  diplomacy. Never a human's cities. Trace line: `forms vassal ... of 3 cities (maintenance N
  gold a turn), keeps K`; telemetry counts it as `vassal` `formed`. It is also counted on the new player as `vassal`
  `formed_at` (value: the turn). Count (seeds 1-64, 300 turns, on master `0fa12935`): 53 vassals
  formed (159 cities); all 53 alive at turn 300 and still vassals, with 217 cities (25 lost: 17 to
  civilizations, 8 to barbarians; 41 founded, 42 taken); median age 60 turns. Not yet judged as a
  behaviour (docs/AI.md, "The improvement scheme"). The stats counted each city handed over as
  `captured civ<-civ` then; they now count it as `handed_over` (section 5.8). The FFH2 C++ AI's colony
  split (`AI_doSplit`, in the benchmark crate) does nothing now.

## 5. A captured city held for a vassal

The owner's rule (2026-11-28): in a war a player either takes a captured city for itself, or
holds it for a vassal of the old owner's civilization, to which it passes when the war concludes.
The city keeps its buildings and does not suffer the losses of a conquest. The choice is made at
once, at capture. Any number of held cities may form such a vassal; for a later capture the player
chooses again where the city goes. Code: `player/held.rs`, `player_acquire_city`
(`player/cities.rs`), `player_found_vassal` (`player/turn.rs`).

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
  `player_conquered_city_gift_to`, `city_liberation_player_as`) behave as before, with the
  conquest's losses (Keep: a citizen, each building kept at its `conquest_probability`, the
  occupation turns).
- **Hold for a vassal** and **Give to <vassal>** are new and lose nothing.
- Who is asked: a human whenever more than Keep is shown; an AI only when Hold is offered or a
  vassal could be given the city, and of an AI's answer only Hold and Give are taken: its raze
  decision stays where it was (`raze_conquered_city`, after the losses). An answer not offered keeps
  the city. An auto-razed city (`player_conquest_is_auto_raze`: size 1 at its largest, a city
  elimination limit, One City Challenge for a human conqueror) asks nothing.
- What the question carries for a screen: `can_raze`, `gift_to`, `hold` (`HoldOffer`: offered,
  refused with its `HoldRefusal`, or hidden), `give_to` (the vassals), `keep_losses` (`KeepLosses`:
  the population lost, the buildings at risk with their percent kept, the buildings no capture
  keeps, the occupation turns).
- ffh-play's `keep_city` decision lists, in this order, `keep`, `raze`, `gift`, `hold`, then
  `give:<player>` per vassal; the new options follow FFH2's, so a journal's option index for keep,
  raze and gift is unchanged. Its labels and texts: 5.9.

### 5.2 When Hold is offered

`Game::player_hold_city_refusal(p, city)`: the first failing check, in this order; `None` when
offered.

- Not offered, and not shown: the game option No Vassal States (`Off`); the old owner is the
  barbarians or has no civilization (`NoCivilization`); the conqueror is a crusade Host
  (`CrusadeHost`); a recapture: the conqueror's team has the most culture in the city
  (`Recapture`; nothing is lost anyway).
- Shown, refused:
  1. `A vassal cannot hold a city for a vassal.` (the conqueror's team is a vassal)
  2. `No leader of the Bannor is free to rule it.` (no leader would be free for a new
     civilization of the old owner's civilization, by the Sundering's order:
     `sundering::faction_leader`, a preferred minor leader, then a major, then a legacy minor,
     none ever in play)

**Give to an existing vassal**: an option for each living vassal of the conqueror's team whose
civilization is the old owner's (`player_hold_city_vassals`; the old owner itself, at war, is not
one), in player order; none for a crusade Host or a barbarian old owner. It is offered whatever
Hold's answer, a lack of a leader included, and on a recapture too **(default)**. The city passes
at once and intact (`city_pass_intact`: as a trade passes a city, no citizen lost, no building
rolled, no occupation turns), with the old owner's culture in it (5.6).

### 5.3 A held city

`City::held` (save format 73).

- **Taken intact**: no population lost, every building that can be captured kept (the Hall of
  Judgment's path, without the card); a `never_capture` building is lost as in any capture. No
  occupation turns from the conquest. The capture's gold is taken as in any conquest **(default)**.
- **Makes nothing while held**: it is in disorder (`city_is_disorder`), so no production,
  commerce, food or culture and no maintenance, as an occupied city. Like an occupied city it has
  no culture level (no borders of its own) and does not revolt (`plot_do_culture`) **(default)**;
  unlike one, its defense is not zeroed: it is defended as any city of its holder **(default)**.
  Its owner is never asked for its production (`city_choose_production` returns; the AI's
  production choice skips it; ffh-play never lists it among the idle cities) and it has no
  governor, under a governed civic too (`city_is_governed` is false;
  `A held city has no governor.` from `player_check_city_governed`) **(default: the text)**.
- It counts as a city of the holder for everything else: score, victory, the number of cities,
  supply (it is a supply home as any city of the holder) **(default)**.
- It cannot be traded (`player_can_trade_item`, `TRADE_CITIES`), given (`TASK_GIFT`), razed
  (`player_can_raze`), disbanded (`TASK_DISBAND`) or chosen for a vassal of one's own cities
  (`FormVassalRefusal::Held`, `A held city cannot be given.`; the picker greys it with the same
  text). The AI's `form_own` never picks one.
- A held city captured again is an ordinary capture for its new owner: the flag never carries to
  the new city. The same holds for every other way a city changes hands that the list above does
  not block (a culture flip, a spell, an event, a vote, a crusade's return, the Sundering, the
  Usurper's Crown): the city passes, and is no longer held **(default)**.
- The holder cannot change its mind while the city is held **(default)**.
- Queries: `Game::city_is_held(c)`, `Game::city_held_for(c)` (the previous owner it waits for and
  its civilization), `Game::city_held_war_on(c)` (the old owner alive, at war with the holder's
  team, and not its vassal).

### 5.4 The hand-over

Polled at the holder's turn step (`player_do_held_cities`, in `player_do_turn` after the deals are
verified, before the cities' turn), never inside `team_make_peace` or `player_acquire_city`. For
the held cities of player `p`, grouped by previous owner `o`, in player order:

- `p`'s team is a vassal now: every held city stops being held and stays `p`'s, intact
  **(default)**. Message: `You are a vassal: Vallus stays yours.` **(default: the text)**.
- `o` is alive and its team is the vassal of `p`'s team (it capitulated): the cities pass back to
  `o`, intact, as a trade passes a city. Message: `The Bannor are your vassal: Vallus passes back
  to them.`
- `o` is dead, or `p`'s team is not at war with `o`'s: the war is over. All of `p`'s held cities
  taken from `o` pass to one new vassal (5.5). Message: `The war with the Bannor is over: Vallus
  and Thariss pass to Sabathiel of the Bannor, your vassal.` With no leader free, the cities stop
  being held and stay `p`'s, intact: `No leader of the Bannor is free: Vallus stays yours.`
  **(default)**.
- Otherwise the war goes on and the cities wait, however long **(default)**.

Since a player's turn step comes at the end of its turn, a city whose capture ends the war (the
old owner's last city, a peace signed that turn) passes in the same round.

### 5.5 The new vassal

Shared with section 4 (`player_found_vassal`, factored out of `player_form_vassal`): a new player
slot (`add_player`), played by the holder's controller (an AI's) or the game's AI (a human's);
`parent` the holder; the holder's permanent vassal (`team_assign_vassal`); the holder's revealed
map; each city passed as a trade passes it, with `COLONY_NUM_FREE_DEFENDERS` conscripts. Its first
city takes the new civilization's palace. What differs:

- **Its ruler**: the old owner's civilization, the leader by the Sundering's chooser
  (`sundering::choose_faction_leader`: a random free preferred minor leader, then the first free
  major, then the first legacy minor). Two vassals formed in one hand-over never share a leader.
- **Techs: the old owner's team's**, not the holder's **(default)**: they are the old owner's
  people, and techs are not traded in this game.
- **Culture** (5.6), and **units: the holder's units stay the holder's** (an army stands in a held
  city); what the rules do with a master's units in its vassal's city is unchanged.

Telemetry counts the vassal as `vassal` `formed_held` (value: the cities) and `formed_at`.

### 5.6 Culture

The old owner's culture in each city, on its plot and on the plots it works (`working_city`)
becomes the receiver's, and the old owner's there becomes 0, so the city is its own people's: no
foreign-culture unhappiness, no flip back. A held city has no culture level and so works no plot:
the plots of its radius that no other city works (`city_free_radius_plots`) count as the plots it
works **(default)**. The holder's own culture on those plots and on the 8
around the city stays the holder's (a trade would clear it) **(default)**. The same transfer is
made when a city is given to an existing vassal and when it passes back to a capitulated owner
(then it is already its own).

### 5.7 Messages

Bare, to the holder (the capture's own message goes, as before, to the conqueror and to whoever
revealed the city):

- `Vallus is held for a Bannor vassal.` (to the holder and to the players who revealed the city)
- `Vallus passes to Sabathiel of the Bannor, your vassal.` (a gift at capture)
- `The war with the Bannor is over: Vallus and Thariss pass to Sabathiel of the Bannor, your
  vassal.`
- `The Bannor are your vassal: Vallus passes back to them.`
- `No leader of the Bannor is free: Vallus stays yours.`
- `You are a vassal: Vallus stays yours.`

### 5.8 Checks, telemetry, the AI

- Harness invariants (`ffh-harness/src/check.rs`): a held city has a previous owner that is a
  civilization; it is in disorder; its owner is not a vassal after its turn step (the check runs
  between turns, so an owner whose vassal deal dates from the turn just played is passed over).
- Telemetry (docs/TELEMETRY.md): `held` `held`, `given`, `passed_new`, `vassals_formed`,
  `passed_back`, `released_no_leader`, `released_vassal`, `turns`. `ffh stats` counts a city
  passed to the old owner's own vassal (here, and a vassal of one's own cities) as `handed_over`,
  not as a capture (`captured_civ`).
- The AI (docs/AI.md, "Vassal states"): `vassals::hold_choice`.

### 5.9 Screens

The texts as the game prints them (`crates/ffh-play/src/decision.rs` `keep_city`,
`src/view/held.rs`; the page: `assets/app/held_view.js`, `city.js`, `units.js`, `isoui.js`,
`main.js`, `diplo.js`). Bannor, Vallus, Thariss and Sabathiel stand for the names of the game.
Screenshots: `docs/shots/held-cities/` (`tools/held-cities-shots.mjs`).

- **The question**, title `Captured city` for every option set; the text `You have captured Vallus
  (size 5).` with its buildings; each option's effect under its label:
  - `Keep`: `Lost: 1 population. May be lost: Library (kept 25%), Market (kept 25%). Lost in any
    capture: Palace. Occupation: 5 turns.` (the parts that apply; `Nothing is lost.` when none);
  - `Raze`: `The city is destroyed.`;
  - `Return it to <player>`: the same losses as Keep;
  - `Hold for a Bannor vassal`: `Nothing is lost. Makes nothing while held. Passes to a new Bannor
    vassal when the war with the Bannor ends.` (`Lost in any capture: Palace.` in place of `Nothing
    is lost.` when a `never_capture` building is there); refused, it is disabled and its reason
    comes first, in red: `A vassal cannot hold a city for a vassal.` or `No leader of the Bannor
    is free to rule it.` (`DecisionOption::reason`);
  - `Give to Sabathiel of the Bannor`: `Nothing is lost. Passes to this vassal now.` (or the
    `never_capture` line first);
  - the advisor's pick is marked as for any decision; the `Held` keyword's reminder is beside it.
- **The keyword** `Held` (`KEYWORD_HELD`): `Makes nothing. Cannot be traded, given or razed. Passes
  to a new vassal of its old owner's civilization when the war with that owner ends.`
- **A held city** (the view's `held`: `label`, `text`, `passes`, `reminders`):
  - its banner on every map: `Vallus · Held` (`plateTag`: text on the existing plate, no new
    mesh, texture or shader);
  - its hover tooltip and the city panel: `Held for a Bannor vassal. Passes when the war with the
    Bannor ends.`; once the war is over (it passes at the holder's turn step): `Passes at the end
    of your turn.`;
  - its screen: that line and the keyword first in its column of orders; `Production` reads `A
    held city makes nothing.`; `Draft` and `Automate production` disabled with `A held city makes
    nothing.` (a hurry, when offered, the same); `Governance`: `A held city has no governor.`; the
    garrison as for any city. The size row reads `held`. The citizens and specialists stay as in
    any city in disorder **(default)**;
  - the Cities list: `Held` beside its name, its production column `Passes when the war with the
    Bannor ends.`, no growth turns; it is never an idle city;
  - Foreign affairs: one line per old owner, above the list: `Held for a Bannor vassal: Vallus,
    Thariss. Pass when the war with the Bannor ends.`;
  - the trade screen does not offer it (`player_can_trade_item`); the vassal picker greys it with
    `A held city cannot be given.`
- **Refused commands**, with the rules' reason (`Game::city_held_refusal`, the constants of
  `player/held.rs`): an order (`push_order`) and automation: `A held city makes nothing.`; a hurry
  and a draft: the same, first among their reasons; governing it: `A held city has no governor.`;
  liberating it: `A held city cannot be given.`
- **Messages** (5.7) are marked at the city: they are in the messages with a jump to it.
