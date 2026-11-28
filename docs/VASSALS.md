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
- **Score and victory**: a master is credited half its vassals' people and land (docs/SCORE.md); a
  conquest victory counts vassals as conquered.
- **The AI** (docs/AI.md, "Vassal states"): how it decides to offer vassalage or to capitulate is
  unchanged; only the technology it needs moved. It no longer weighs the revolt: a card's born
  vassal kept its vassalage until the revolt rule freed it; now no vassal deal can be cancelled.
- Colonies (`player_split_empire`): a vassal made of a player's cities on another landmass, as in
  FFH2.
