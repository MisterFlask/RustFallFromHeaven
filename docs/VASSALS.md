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
  signed at (`Team::vassal_power`, `Team::master_power`; save format 69) and its defines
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
  behaviour (docs/AI.md, "The improvement scheme"). The stats' `captured civ<-civ` counts each
  city handed over (a plot changing owner between civilizations). The FFH2 C++ AI's colony
  split (`AI_doSplit`, in the benchmark crate) does nothing now.
