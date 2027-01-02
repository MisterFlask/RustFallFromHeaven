//! Saved games: [`Game::save`] / [`Game::load`] (replaces C++ `CvGame::read`/`write` and the
//! per-object `read`/`write`, which this port does not port).
//!
//! A save holds the whole mutable game state, so a game saved at a turn boundary, loaded and
//! continued plays out exactly like the uninterrupted game (same `calculate_sync_checksum`
//! every turn, byte-identical later saves). Layout:
//!
//! ```text
//! magic "FFH2SAVE" | format version (u32 LE) | data fingerprint | Game
//! ```
//!
//! - **Data fingerprint**: static game data (`&'static GameData`) is not saved. The save records,
//!   for every info table, its type count and a hash of its type names (plus a hash of the
//!   enum-sized array lengths the encoding relies on); [`Game::load`] refuses a save made with
//!   different data ([`LoadError::DataMismatch`]), except for new leaders appended after every
//!   saved leader. Leader references are scalar indices, with no leader-sized mutable arrays.
//! - **Game**: every `Game` field in declaration order (`io.rs` describes the encoding), except
//!   the non-state members:
//!   * `d` (passed to `load`);
//!   * `controllers`: a loaded game has `NullController`s; the caller re-attaches its own
//!     (`g.controllers[p] = ..`), exactly as after `Game::new`;
//!   * `map_script`: only used while generating the map (`game_init`); a loaded game gets the
//!     script selected by its saved setup; old/default scripts keep their default hooks;
//!   * `spell_target`: `None` outside a targeted cast (`Game::with_spell_target`), which is over
//!     within one call;
//!   * `dying`: empty outside `unit_kill`;
//!   * `escorting`: false between rules calls (a fleet's move to its escort target);
//!   * `calling_summons`: false between rules calls (a battle making its summons);
//!   * `telemetry`: observation only; a loaded game has it off;
//!   * `combat_notes`: a debugging record of fights, off (`None`) in a loaded game;
//!   * the path finders: scratch storage for searches, holding nothing between them;
//!   * `sea_range`: the cached range fields at sea and outposts' network (`naval.rs`), derived
//!     from the map and computed again when read.
//!
//! **Turn boundaries.** Save between two `update()` calls while no player's turn is active
//! (`num_game_turn_active == 0`, see [`Game::at_turn_boundary`]): the next `update()` then starts
//! the next game turn. Controllers may keep per-turn caches outside `Game` (see
//! `docs/ARCHITECTURE.md`); a save taken mid-turn restores the rules state exactly, but a
//! controller that remembers what it already did this turn will not.
//!
//! **Adding state.** Every saved struct is written by destructuring it exhaustively
//! (`persist_struct!` in `state.rs` and, for the battle reports, `battle.rs`; the `Game` impl
//! below),
//! so a new field fails to compile until it is saved. Add it to the list in declaration order
//! and bump [`FORMAT_VERSION`].

mod battle;
pub(crate) mod io;
mod state;

pub use io::{Persist, Reader, Slots, Writer};

use std::cell::RefCell;
use std::fmt;

use crate::controller::null_controller;
use crate::deck::doom::{Doom, DoomSlot, DoomState, FINAL, SLOTS};
use crate::deck::doom_cards::LONG_NIGHT;
use crate::defs::NUM_CITY_PLOTS;
use crate::game::Game;
use crate::mapgen::default_map_script;
use crate::path::{FinderKind, PathFinder};
use ffh_data::*;

/// First bytes of every save.
pub const MAGIC: &[u8; 8] = b"FFH2SAVE";

/// Version of the save layout; bump it whenever the encoding or a saved struct changes, or a
/// saved value changes meaning.
///
/// - 1: first layout.
/// - 2: score v2 (docs/SCORE.md): `player_score`, `team_score` and `Player::score_history` hold
///   shares of the world in basis points instead of FFH2's `calculateScore` (no new fields).
/// - 3: no rules caches: the path finders, `Player::ai_bonus_value` and the city rank caches
///   are gone (computed when needed).
/// - 4: cultural actions (git history of docs/CULTURE.md): `City::culture_queue`, `culture_diverted`,
///   `culture_marks`, `Player::culture_memory`.
/// - 5: Foment Revolt and Flip City: `City::culture_revolt_turn`.
/// - 6: armies (docs/ARMIES.md): `Game::armies`, `Unit::army`, `Player::armies`, `army_count`,
///   `transit`, `City::recruit_default`, `OrderData::dest` and `reinforce_to`.
/// - 7: governors (docs/GOVERNORS.md): `Game::governors`, `Player::governors`, `governor_count`,
///   `City::direct_rule`, `rule_changed_turn`, `governor`, `feed_army`, `governor_penalty_turns`,
///   `governor_hostile_culture`.
/// - 8: cultural channels replace the cultural queue (git history of docs/CULTURE.md): `City::culture_channel`,
///   `culture_pressure`, `culture_revolt_level` in place of `culture_queue`, `culture_marks`,
///   `culture_revolt_turn`; `City::governor_hostile_culture` gone (governors never channel).
/// - 9: requisition and marching recruits replace transit and the governed cities' feed mode
///   (docs/ARMIES.md): `Unit::march`, `Army::requisition`, `OrderData::requisition`; gone:
///   `Player::transit`, `City::feed_army`, `OrderData::reinforce_to`.
/// - 10: engagement combat (phase 6): `Unit::extra_combat_percent_defense`, `attacks_made`,
///   `battle_heal_turn`, `Game::battle_reports` (with their logs, `battle.rs`),
///   `battle_report_next`.
/// - 11: crusades (docs/CRUSADE.md): `GameSetup::crusade`, `PlayerSetup::host`, `Unit::lent`,
///   `Game::crusades` / `next_crusade_id` / `crusade_reports`.
/// - 12: loans priced freely (docs/CRUSADE.md): `CrusadeRules::loan_upkeep_gold` gone,
///   `Lender::deals`.
/// - 13: gifts and demands (`Player::tributes`, `crate::tribute`).
/// - 14: sieges and Sentinels (docs/SIEGES.md): `City::sentinel_damage`, `Unit::xp_carry`, the
///   battle report's Sentinels (`Outcome::sentinels`, `sentinels_breached`, `LogFighter::sentinel`,
///   `SlotSource::Sentinels`; the city-defence slot sources gone).
/// - 15: unit stats (docs/UNIT_STATS.md): `Unit::stat_flat`, `stat_pct` in place of
///   `extra_combat_percent_defense`; the battle log's `Stat` without `role_pct`, `LogFighter`'s
///   accuracy, evasion, crit, magic and magic defence, `LogPair`'s magic pair.
/// - 16: culture actions, armies, governors and crusades always on: three game options fewer
///   (`GameSetup::options`), `CrusadeRules` without `enabled`.
/// - 17: building suitability (the building tiers, removed in 91): `City::building_tiers`; the
///   tier variants and `PROMOTION_SPIRIT_GUIDE2` in the data.
/// - 18: no engagement roles (docs/ENGAGEMENTS.md): a battle report's fighters without `role`.
/// - 19: the great-person deck (docs/DECKS.md): `Unit::card`, `Player::once_spells`, the
///   Armageddon deck (`Game::doom`).
/// - 20: no `Team::gathered` (the Gathering's vassals count toward every victory).
/// - 21: players added mid-game (`Game::add_player_slot`): `GameSetup::barbarian` (the barbarian
///   slot is no longer the last), `CrusadeRules::host_slots` gone (no slots are reserved); the
///   per-player and per-team arrays hold one entry per slot the game has now.
/// - 22: `Unit::battle_summon` (a caster's summons fight in its battles), the battle log's
///   `LogFighter::summoner` and `on_kill`; Extension I and II gone.
/// - 23: research paths: `Player::research_path`, `Player::research_paths_done`.
/// - 24: a research path's resource counts only once its techs are known, and Steel grants none:
///   the plot groups of a format-23 save may hold a grant the rules would never take back.
/// - 25: research paths grant no resource (the plot groups of an older save may hold one), and
///   the Shadow path is gone (a saved player may hold it).
/// - 26: a research path is for the rest of the game: no `Player::research_paths_done`.
/// - 27: city works (docs/WORKS.md): `City::crew_build`; the Worker, Mud Golem, Work Boat and Pioneer
///   unit types are gone.
/// - 28: battle tactics (docs/TACTICS.md): `Army::tactic`, `tactic_next`, `City::garrison_tactic`,
///   `garrison_tactic_next`, the battle log's `tactics`.
/// - 29: supply lines (docs/SUPPLY.md): `Army::unsupplied_turns`; the battle log's
///   `LogEvent::Starvation`.
/// - 30: governors v2 (docs/GOVERNORS.md): the government civic decides who runs the cities;
///   `City::role`, `role_overridden`, `Player::governor_priorities`, `OrderData::empire`; a
///   `Governor` has one trait at most (`trait_`) and always a city; gone: `City::rule_changed_turn`,
///   `governor_penalty_turns`, `Governor::profile`, `traits`, `origin`, the bench.
/// - 31: no eras: gone are `Player::current_era` and `GameSetup::era`.
/// - 32: 38 game options removed (docs/PORTING.md "Changes from FFH2"): `GameSetup::options` is
///   shorter and renumbered. No advanced start, no espionage: gone are
///   `GameSetup::num_advanced_start_points`, `Player::advanced_start_points`,
///   `espionage_spending_weight_against_team`, `espionage_history`, `Team::espionage_points_ever`,
///   `espionage_points_against_team`, `counterespionage_turns_left_against_team`,
///   `counterespionage_mod_against_team`, `City::espionage_happiness_counter`,
///   `espionage_defense_modifier`, `espionage_visibility`.
/// - 33: the sea, phase 1 (docs/NAVAL.md): `Unit::sea_turns`, `sea_out_of_range`.
/// - 34: the sea, phase 2 (docs/NAVAL.md): `Plot::sea`, `Map::seas`, `Unit::intercepted`,
///   `Unit::shore_fired`, the battle log's `ReportSide::shore` and `LogEvent::ShoreFire`.
/// - 35: fleets (docs/NAVAL.md, section 7): `Army::domain`, `station`, `carried`.
/// - 36: the sea, phase 4 (docs/NAVAL.md, section 9): `City::outpost`, `lane_cut_turns`, `lane`.
/// - 37: world rituals (docs/CARDS.md): `Player::world_ritual_completions`,
///   `world_ritual_refunds`, `world_spell_casts`.
/// - 38: the world rituals' spells: `AreaEffect::moved`, `AreaEffectKind::RagingSeas`,
///   `Game::delves`, `Player::tithe_target`, `Unit::reinforced`, `Plot::sea_ice`,
///   `Unit::delayed_spell_target`.
/// - 39: a world ritual's pending cast (`Player::world_ritual_pending`) replaces its charge held in
///   a city (`City::ritual_charges` keeps the card rituals' charges). Older saves are not converted.
/// - 40: permanent city specialties, saved offers and training provenance.
/// - 41: typed mana specialties and the revised specialty pool.
/// - 42: city investment and relief counters for besieged garrisons.
/// - 43: a ritual's sight (`Game::ritual_sight`).
/// - 44: a human's event popups (`Player::event_popups`), which were kept by ffh-play's sidecar.
/// - 45: a log entry's audience, mark and tag (`LogEntry::audience`, `mark`, `tag`).
/// - 46: named governors and their traits gone (`Game::governors`, `Player::governors`,
///   `governor_count`, `City::governor`; docs/GOVERNORS.md).
/// - 47: Persons of Note (git history of docs/PERSONS.md): `Game::persons`, `houses`, `persons_drawn`,
///   `persons_barred`, `Player::persons`, `houses`, `house_names`, `City::house`, `taken_by`,
///   `Army::commander` a person, `Army::commander_named`, `LogMark::Person`, `LogTag::Person`.
/// - 48: a House's trait in its cities (`City::house_trait`; git history of docs/PERSONS.md).
/// - 49: Houses as vassal civilizations (git history of docs/PERSONS.md, "The second build"): `House::player`,
///   `origin`, `tribute`, `last_gold`, `last_research`, `last_turn` (no `seat`, `cities`,
///   `orders`), `Player::house`, `house_tribute`, no `City::house` nor `house_trait`, the
///   attitude scale (`LoyaltyState`), `PersonOrigin::Ruler`, `LoyaltyCause::Levied`,
///   `Capitulated`, `SoughtProtection`, `Offered`, the trade items `TRADE_SECEDE` and
///   `TRADE_HOUSE_VASSAL`.
/// - 50: the memory of wrongs: `MEMORY_TOOK_CITY` and `MEMORY_BOUGHT_HOUSE` lengthen each
///   `Player::ai_memory_count` row (`MemoryType::NUM` 38).
/// - 51: a raise of a House's tribute remembered (`LoyaltyCause::TributeRaised`; git history of docs/PERSONS.md,
///   rule 4).
/// - 52: a House's tribute lags the rate its liege set (`House::tribute_now`, `tribute_since`;
///   git history of docs/PERSONS.md, rule 4); `LoyaltyCause::TributeRaised` gone.
/// - 53: Persons of Note removed, Houses alone (git history of docs/PERSONS.md, "The third build", rules 1 to 3):
///   no `Game::persons`, `persons_drawn`, `persons_barred`, `Player::persons`, `City::taken_by`,
///   `Army::commander`, `commander_named`, `Standing::sworn`, `House::head`; a House's own request
///   and record (`House::demand`, `demand_rest_until`, `deeds`); `DemandKind` without `Post`,
///   `House` and `Wonder`; `LogMark::House` and `LogTag::House` in place of the person's;
///   `TermSource::Aura` gone.
/// - 54: Houses split, ultimatums and contracts replace the countdown (git history of docs/PERSONS.md, "The third
///   build", rules 4 to 6): `HouseOrigin::Split`, `House::refused`, `contract`, `ultimatums`;
///   `Standing::countdown` gone.
/// - 55: courtship and gold tribute (git history of docs/PERSONS.md, "The third build", rules 7 and 10):
///   `House::gifts`, `courtships`; no `House::last_research`; `MEMORY_COURTED_HOUSE` lengthens each
///   `Player::ai_memory_count` row (`MemoryType::NUM` 39).
/// - 56: courting is a cultural channel (git history of docs/PERSONS.md, "The fourth build"): the civilization's
///   channel (`Player::culture_channel`, `culture_inflow`; `CultureChannel::target` a
///   `ChannelTarget`), `House::favour` in place of `gifts` and `courtships`,
///   `HouseOrigin::Courted`; no `City::culture_channel`, `culture_diverted`, `culture_pressure`,
///   `culture_revolt_level`, no `LoyaltyCause::Offered`; `MEMORY_BOUGHT_HOUSE` renamed
///   `MEMORY_SPLIT_HOUSE`; `TRADE_SECEDE` and `TRADE_HOUSE_VASSAL` gone (`TradeableItem::NUM` 17).
/// - 57: an engagement is lost by the side whose units lost more HP (docs/ENGAGEMENTS.md, "The
///   result"): `Outcome::hp_lost`, `loser`, `pushed`; the log's `PushBack`.
/// - 58: the loser by all fallen, then more fallen, then more HP lost: `Outcome::decided_by`.
/// - 59: land units have no strength (docs/UNIT_STATS.md, section 10): no `Unit::base_combat`,
///   `base_combat_defense`; typed and affinity amounts in attack points (ten a strength point).
/// - 60: squads (docs/ENGAGEMENTS.md, "Squads"): `Game::squads`, `Unit::squad`, `squad_cell`;
///   engagement slots no longer vary by ground; battle tactics retired (no `Army::tactic`,
///   `tactic_next`, `City::garrison_tactic`, `garrison_tactic_next`, no battle log `tactics`).
/// - 61: heroes return after they die and Resurrection brings back other units (unit/fallen.rs):
///   `Unit::wounds`, `Player::recovering`, `Player::fallen`; `PROMOTION_WOUNDED`.
/// - 62 (master): raids (docs/RAIDS.md): `Station::Raid`; `City::sally`, `raid_percent`,
///   `raid_turns`, `raid_stripped`.
/// - 63 to 66 (master): trade (docs/TRADE.md): `Game::routes`, `Unit::route` (the Civ4 trade
///   routes gone: no `City::trade_route`, `trade_cities`); cargo (`CaravanSlot::delivering`,
///   `premium`; `RouteRefusal`'s cargo and refit reasons); escorts of caravans
///   (`EscortTarget::Caravan`); `Route::closed_since`.
/// - 62 to 64 (branch claude/modest-sagan-8ynr46): cultural channels and the House players
///   removed (no `Player::culture_memory`, `culture_channel`, `culture_inflow`, `house`,
///   `house_tribute`); Houses as records over their owner's cities (git history of docs/HOUSES.md):
///   `Game::houses`, `City::house`, `Player::houses`, `house_names`, `house_turn`,
///   `House::perk_on`; `LogMark::House`, `LogTag::House`.
/// - 65: the merge of raids and Houses.
/// - 67: the merge of trade (master's 63 to 66) with raids and Houses: all three sets of fields.
/// - 68: recruitment removed (docs/ARMIES.md): no `Unit::march`, `Army::requisition`,
///   `OrderData::dest`, `requisition`, `City::recruit_default`; waypoints: `City::waypoint`,
///   `Unit::waypoint`.
/// - 69: technology is in no deal (docs/PORTING.md "Changes from FFH2"): no `Team::no_trade_tech`,
///   `Team::tech_trading_count`, `Game::no_outside_tech_trades`.
/// - 70: Houses removed (docs/EMPIRE.md section 11; git history of docs/HOUSES.md): no
///   `Game::houses`, `City::house`, `Player::houses`, `house_names`, `house_turn`, `HouseId`;
///   `LogMark` and `LogTag` without `House`.
/// - 71: vassals are permanent (docs/VASSALS.md): no `Team::vassal_power`, `Team::master_power`.
/// - 72: workers return (docs/EMPIRE.md, sections 5 and 6): no `City::crew_build`; the Worker,
///   Mud Golem, Work Boat and Pioneer unit types are back.
/// - 73: a captured city held for a vassal: `City::held`.
/// - 74: held cities dropped (docs/VASSALS.md, section 5): no `City::held`;
///   `Player::absorbed_by` (a capitulation into a puppet, 5.4).
/// - 75: the raid war (docs/RAIDS.md, section 13): `Team::raid_war`, `Team::raid_quiet`.
/// - 76: one-round battles (docs/ENGAGEMENTS.md): a battle log's `GroundRule::Wading` holds the
///   speed its units lose (`speed`), not a percentage.
/// - 77: casus belli (`crate::casus_belli`): `Team::casus_belli`, `Team::war_standing`.
/// - 78: assaults (docs/ENGAGEMENTS.md): `Unit::assault`; a battle report's `Outcome::press_on`.
/// - 79: supply lines removed: `Army::unsupplied_turns` gone.
/// - 80: land mana (docs/PORTING.md, "Mana needs no node"): `Player::land_mana`,
///   `Player::land_mana_attached`.
/// - 81: the Muster order (docs/MUSTER.md, section 3): `Station::Muster`, `OrderData::muster`.
/// - 82: the military civic (docs/MUSTER.md, sections 4 to 8): `Army::commissioned`;
///   `Army::muster_picks`, `Army::muster_progress`, `Army::muster_since`,
///   `Player::muster_levy_percent`, `Player::muster_pool`; battle squads (section 7):
///   `Unit::fought_turn`, `Unit::fought`, `Squad::dealt`.
/// - 83: city guards replace the Sentinels (docs/SIEGES.md): `City::guard_muster`,
///   `City::guard_type_waits` and `SquadBody::Guard` in; `City::sentinel_damage` out; a battle
///   report has no Sentinels (`Outcome::sentinels`, `sentinels_breached`, `LogFighter::sentinel`,
///   `SlotSource::Sentinels` gone); `TermSource::DefenderUnit`.
/// - 85: Inspiration replaces the research paths (docs/PORTING.md, "Inspiration"):
///   `Player::inspired`, `Player::inspired_window`, `Player::inspired_before` in;
///   `Player::research_path` out.
/// - 86: the Armageddon ending (docs/ARMAGEDDON_ENDING.md): `Game::winners`, `Game::armageddon`;
///   the victories of the data are the turn limit, conquest, domination, culture, mortal and
///   demonic.
/// - 87: spells without micromanagement (docs/PORTING.md): `Unit::aura_promotions`; the Summoner
///   trait's `summon_multiplier` (Summoner's Bond gone).
/// - 88: bound summons (docs/ENGAGEMENTS.md, "Summons"): `Unit::bound_summon`,
///   `Unit::summon_released`, `Unit::summon_lost`.
/// - 89: GAMEOPTION_NO_HYBOREM_OR_BASIUM removed (game options renumbered).
/// - 90: a battle event's `charmed` (the fighters a charm or hex landed on).
/// - 91: building tiers removed: `City::building_tiers` and `PackedCity::tiers` gone; the tier
///   variants gone from the buildings table (the cards' buildings come right after FFH2's).
/// - 92: True Wonders replace the Great Person cards (docs/PORTING.md, "The decks / True
///   Wonders").
/// - 93: Break ice is an order of ships, not a spell (docs/PORTING.md, "Changes from FFH2"):
///   `Unit::breaking_ice`; `SPELL_ICEBREAK` gone from the spells table.
/// - 94: same layout as 93. The saved commerce modifiers now include Magocracy's research
///   bonus. Credit existing adopters once when reading 93.
/// - 95: archetype and sphere promotions expand the promotion table. Battle records include
///   the second participant in a row swap and the new personal effects. Formats 93 and 94
///   have a different table and battle layout.
/// - 96: same layout as 95. Retire Feudalism and transfer the cached tech effects once.
/// - 97: battle fighters remember their appearance. Older logs use plain figures.
/// - 98: same layout as 97. Default names of land groups say "Group", or "Army" under a
///   commission (they said "Squad", and "Army" for any).
/// - 99: unit sex in live, fallen and battle records. Give unnamed live troops identities on load.
/// - 100: same layout as 99. The doom clock runs at half its rate: a game under the old turn
///   limit takes the new one, or it would end before Armageddon.
/// - 101: an AI player's grand plan. Older saves start without one, and the AI makes it.
/// - 102: same layout as 101. The archetypes grow at new rates, and the Duelist's evasion is no
///   stat: trained units take the new ones.
/// - 103: Hidden Nationality is gone (docs/PORTING.md, "Changes from FFH2"): `Unit::hidden_nationality`,
///   `Unit::ignore_hide` and the battle records' shown owners; Ambush takes the promotion's place in
///   its table, and the spells Mask, Declare Nationality and Reveal leave theirs.
///   `Player::ambush_until`, `City::betrayal_turn`. Every follower of the Council of Esus sees its
///   cities.
/// - 104: `LogEvent::Ambush`. An older log shows its fighters already swapped, and says nothing of it.
/// - 105: lending declares no war (docs/CRUSADE.md): `Lender::war_from_lending` is gone, and a war
///   an older loan began is its lender's own. `CasusBelliCause::LentUnits`. A lender sees what its
///   lent units see.
/// - 106: `City::planar_gate` (ffh/planar_gate.rs), empty in older saves. `Note::Burst`.
/// - 107: the Endless Winter (docs/ARMAGEDDON_ENDING.md): `Armageddon::winter` (none in an older
///   save, though Auric may have ascended), `VICTORY_WINTER` and `KEYWORD_ENDLESS_WINTER`; the
///   ritual The Draw is gone, with its place in every table by project.
/// - 108: `Armageddon::respites` (none in an older save).
/// - 109: twenty-one roles at the end of the game's own promotions (docs/PROMOTIONS.md, "Fixed roles"):
///   a unit whose type has one takes it in place of its archetype, and a siege engine that was a
///   Bulwark, a Mauler or a Breacher chooses again.
/// - 110: the Clan of Embers' goblins (docs/PORTING.md, "The Clan's goblins"): the race, four unit
///   types and a unit class, at the end of the game's own; the Goblins and Wolf Riders of an older
///   save become goblins. `Game::hordes` (`crate::horde`), empty in an older save.
/// - 111: forty-four more roles after those (the heroes', the Horsemen's): a unit whose type has one
///   takes it, as in 109.
/// - 112: same layout as 111. The saved research of every city (`Player::free_city_commerce`) includes
///   the Arcane trait's: an older save's Arcane players are credited with it once.
/// - 113: same layout as 112. The saved yields of tiles with mana include the Arcane trait's commerce:
///   an older save's are calculated again.
/// - 114: `GrandPlan::order` and `order_ended` (a plan ordered from outside), empty in an older save.
/// - 115: `PlanOrder::garrison` (the garrisons ordered with it), empty in an older save.
/// - 116: the Armageddon events (docs/ARMAGEDDON_EVENTS.md): `LogTag::Doom`, `Doom`, `DoomSlot`, `Armageddon::reached`,
///   `Winter::ends`, `VICTORY_AVERTED` and three keywords. An older save's cards that have been played
///   are no events; the thresholds still ahead are dealt again, with their sites.
/// - 117: the four wild factions (docs/BARBARIANS.md): `GameSetup::wild`. An older save's barbarian
///   player stays the Barbarians, and the Animals, the Devils and the Seal Guardians get new slots;
///   the units on the map stay whose they are.
/// - 118: the Armageddon civilizations (docs/ARMAGEDDON_CIVS.md). New units, buildings, classes,
///   promotions and a spell shift the types from the cards after them, including city orders.
/// - 119: `Team::war_capitals` (`crate::capitulation`), empty in an older save: a war under way
///   records the capitals of the next turn.
/// - 120: `TRAIT_EXILE`, before the cards' traits, and `Player::capitals_claimed`. Decius has the
///   trait in an older save too, with no capital claimed.
/// - 121: the Sheaim's wild gates (`Game::wild_gates`, `crate::ffh::wild_gate`), none in an older
///   save, and their keyword. Power counts promotions (`Game::unit_power`): an older save's players' and
///   areas' take the difference (`Game::rate_the_promotions`). Two promotions, the Adventurers' Mettle and the Illians' Winter's Wrath,
///   at the end of the game's own: an older save's units take theirs, and its cities count the casters
///   who study there (`Game::take_civilization_gifts`).
/// - 122: `Player::sidar` and `City::shades` (`crate::sidar`), empty in an older save: Shades settled
///   before it count as great people.
/// - 123: pillaging is gone: `Unit::pillage_change`, and the mission, which an
///   older save's units skipped instead.
/// - 124: the Pillage mission is back, for Trading Posts, with the number it had
///   (`MISSION_NOT_IN_123`): only a format 123 save lacks it.
/// - 125: the same layout. Vampirism gives no attack or defense and takes more holy damage: an
///   older save's vampires are changed (`Game::weaken_old_vampires`).
/// - 126: `Player::military_food_production_count` is gone. Agrarianism, Conquest, Foreign Trade and
///   Mercantilism have new effects: an older save's players with one exchange the effects it gave
///   them (`Game::exchange_old_economy_civics`).
/// - 127: the same layout. Arete, Caste System and Guilds have new effects: an older save's players
///   with one exchange the effects it gave them (`Game::exchange_old_labor_civics`).
/// - 128: civic upkeep is gone (`Player::upkeep_modifier`, `no_civic_upkeep_count`, `upkeep_count`,
///   and the table `UpkeepInfo`). An older save's Organized players get the trait's -25% city
///   maintenance (`Game::give_organized_cheaper_cities`).
/// - 129: a battle report's `Hit::guarded` (the ally a bodyguard took the hit for); none in an older
///   save. Guardsman is Bodyguard, and the Bannor's archers no longer get it: those of an older
///   save lose it (`Game::retire_archer_guardsmen`).
/// - 130: no new fields. The perk Willing Hands needs Slavery; a city of an older save whose owner can
///   never run it chooses a new perk (`Game::offer_for_useless_rush_perks`).
/// - 131: first strikes and defensive strikes are gone: the units' and the battle reports' fields, the
///   reports' defensive strikes (an older save's are read past), the promotions Keen Sight and
///   Precision and the keyword First strike. First strikes are Speed: an older save's units get
///   the Speed of the promotions they hold (`Game::first_strikes_as_speed`).
/// - 132: the same layout. Magocracy, Republic and Theocracy have new effects: an older save's
///   players with one take them (`Game::take_new_governments`).
/// - 133: vassals are Dominions or Tributaries (`Team::dominion`): an older save's vassals founded by
///   their master become Dominions, with its techs and no others (`Game::found_old_dominions`).
///   `Player::absorbed_by` is gone.
/// - 134: the same layout. A hit's damage is attack less defense: an older save's units take the
///   new growth of their careers (`Game::regrow_careers_before_134`), and its battle reports the
///   new scale (`Game::rescale_old_battle_logs`).
/// - 135: the same layout. Liberty, Scholarship, Social Order, Pacifism and Consumption have new
///   effects: an older save's players with one take them (`Game::take_new_cultural_values`).
/// - 136: the same layout. Social Order pays for courts and defends cities, in place of cheaper
///   cities: an older save's players with it take that (`Game::take_courts_of_social_order`).
/// - 137: the ritual The Raising of Carcosa, at the end of the game's own (the cards' move up past it),
///   and the keyword Corrupt. `DoomSlot::corrupted` and `Armageddon::carcosa_raised`, false in an older save.
/// - 138: `TRAIT_CORRUPTED`, after Exile and before the cards' traits: nobody has it in an older save.
/// - 139: the Prophecy of Ragnarok (the building, its class, and the promotion Prophecy Mark) and the AI's
///   two routes to the turn limit are gone. An older save's city loses the building and an order for
///   it; what it had added to the city's stored totals, and the marks to the counter, stays.
/// - 140: `TRAIT_PROPHESIED_HEROES` after Corrupted, its keyword, `DoomSlot::prophesied` and `Doom::slain`: nobody has
///   restored a seal as a follower of the Order in an older save.
/// - 141: the same layout. The keyword Corrupted.
/// - 142: `Unit::wonder_promotion_spent` (false in older saves).
///
/// On every load, whatever the format: `UNITAI_FEASTING`, which nothing sets since 2026-12-23
/// (some 101 saves are older), becomes `UNITAI_ATTACK` (`Game::retire_feasting`).
pub const FORMAT_VERSION: u32 = 142;

/// The stats [`CAREERS_BEFORE_134`] lists.
const GROWN_BEFORE_134: [StatType; 5] = [StatType::Hp, StatType::Attack, StatType::Defense, StatType::Magic, StatType::MagicDefense];

/// What each career gave with a level before format 134, in percent, by its rule (a role of its own
/// rules by its name).
const CAREERS_BEFORE_134: [(&str, [i32; 5]); 39] = [
    ("JUGGERNAUT", [15, 11, 7, 6, 8]),
    ("BULWARK", [6, 8, 17, 6, 9]),
    ("DUELIST", [6, 12, 11, 8, 8]),
    ("MAULER", [9, 15, 9, 6, 7]),
    ("HARPOONIST", [7, 9, 8, 6, 9]),
    ("ABDUCTOR", [6, 10, 8, 6, 8]),
    ("WITCH_HUNTER", [7, 13, 8, 7, 17]),
    ("PIKEMAN", [8, 11, 13, 7, 8]),
    ("BERSERKER", [12, 18, 7, 6, 6]),
    ("MARKSMAN", [6, 17, 7, 6, 8]),
    ("SKIRMISHER", [8, 14, 12, 6, 8]),
    ("BREACHER", [8, 16, 11, 6, 7]),
    ("REAPER", [7, 13, 9, 6, 7]),
    ("FUSILLADE", [7, 12, 8, 6, 8]),
    ("PHYSICIAN", [11, 9, 13, 13, 13]),
    ("AIR", [6, 7, 7, 16, 10]),
    ("BODY", [11, 9, 9, 11, 9]),
    ("CHAOS", [6, 8, 8, 15, 8]),
    ("DEATH", [7, 9, 7, 16, 9]),
    ("EARTH", [8, 7, 15, 11, 9]),
    ("ENCHANTMENT", [7, 10, 9, 15, 8]),
    ("ENTROPY", [6, 8, 8, 17, 10]),
    ("FIRE", [6, 8, 7, 19, 8]),
    ("ICE", [7, 8, 9, 14, 11]),
    ("LAW", [8, 7, 12, 12, 11]),
    ("LIFE", [9, 7, 10, 11, 13]),
    ("METAMAGIC", [6, 6, 7, 16, 14]),
    ("MIND", [6, 6, 8, 13, 15]),
    ("NATURE", [10, 7, 11, 12, 10]),
    ("SHADOW", [6, 7, 7, 14, 9]),
    ("SPIRIT", [7, 8, 9, 13, 12]),
    ("SUN", [7, 7, 8, 16, 11]),
    ("WATER", [8, 7, 10, 14, 10]),
    ("TEMPTRESS", [10, 12, 10, 6, 12]),
    ("LIVING_PYRE", [9, 14, 8, 6, 7]),
    ("PLAGUE_BEARER", [12, 12, 10, 6, 8]),
    ("SHAPE_THIEF", [9, 14, 10, 6, 8]),
    ("DREAD_HERALD", [11, 14, 9, 6, 9]),
    ("MADDENER", [11, 9, 13, 6, 13]),
];

/// The points of attack that stand for a hit's percentage of damage before format 134.
fn points_of_percent(pct: i32) -> i32 {
    (pct - 100) / 5
}

fn rescale_old_rule(rule: &mut crate::engagement::formation::GroundRule) {
    use crate::engagement::formation::GroundRule::*;
    match rule {
        HillsAttacker { attack } | HillsDefenderRanged { attack } | Charge { attack } | ForestStab { attack } | LargeDealt { attack } | Uphill { attack } => *attack = points_of_percent(*attack),
        CityShots { .. } | ForestRanged { .. } | Trench { .. } | Wading { .. } | NoFlanking => {}
    }
}

fn growth_before_134(info: &PromotionInfo) -> Option<[i32; 5]> {
    let rule = match info.training?.primary()? {
        Archetype::Own => info.base.type_.strip_prefix("PROMOTION_ROLE_")?,
        a => a.key(),
    };
    CAREERS_BEFORE_134.iter().find(|(name, _)| *name == rule).map(|&(_, growth)| growth)
}

/// Why [`Game::load`] rejected a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// The input does not start with [`MAGIC`].
    NotASave,
    /// Saved with another [`FORMAT_VERSION`].
    UnsupportedVersion { found: u32, supported: u32 },
    /// Saved with different game data (XML): which table differs.
    DataMismatch(String),
    /// The input ends in the middle of a value.
    Truncated,
    /// A value that cannot have been written by `save`.
    Corrupt(String),
    /// Bytes left over after the game.
    TrailingData(usize),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotASave => write!(f, "not an ffh2-rs saved game"),
            LoadError::UnsupportedVersion { found, supported } => {
                write!(f, "saved game format version {found} is not supported (expected {supported})")
            }
            LoadError::DataMismatch(s) => write!(f, "saved game was made with different game data: {s}"),
            LoadError::Truncated => write!(f, "saved game is truncated"),
            LoadError::Corrupt(s) => write!(f, "saved game is corrupt: {s}"),
            LoadError::TrailingData(n) => write!(f, "saved game has {n} unexpected trailing bytes"),
        }
    }
}

impl std::error::Error for LoadError {}

/// One fingerprint entry: (registry class, number of types, hash of the type names).
type FingerprintEntry = (String, u32, u64);

/// FNV-1a over `parts`, each terminated by a 0 byte.
fn fnv1a<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in p.iter().chain(std::iter::once(&0u8)) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// What a save must agree on with the loaded game data: the type list of every info table
/// (count + hash of the names, in index order) and the fixed array lengths.
fn data_fingerprint(d: &GameData) -> Vec<FingerprintEntry> {
    let global_lists = [
        FlavorType::CLASS,
        ArtStyleType::CLASS,
        CitySizeType::CLASS,
        ContactType::CLASS,
        DiplomacyPowerType::CLASS,
        DirectionType::CLASS,
    ];
    let mut v: Vec<FingerprintEntry> = INFO_FILES
        .iter()
        .map(|&(_, class)| class)
        .chain(global_lists)
        .map(|class| {
            let names = d.reg.names_of(class);
            (class.to_string(), names.len() as u32, fnv1a(names.iter().map(|s| s.as_bytes())))
        })
        .collect();
    let layout = [YieldType::NUM, CommerceType::NUM, DomainType::NUM, DirectionType::NUM, UnitAIType::NUM, NUM_CITY_PLOTS];
    let layout_bytes: Vec<[u8; 8]> = layout.iter().map(|&n| (n as u64).to_le_bytes()).collect();
    v.push(("layout".to_string(), layout.len() as u32, fnv1a(layout_bytes.iter().map(|b| &b[..]))));
    v
}

/// The spells format 103 took out, by the number each had, in order.
const SPELLS_GONE_103: [(i32, &str); 3] = [(53, "SPELL_DECLARE_NATIONALITY"), (135, "SPELL_MASK"), (168, "SPELL_REVEAL")];

/// A spell's number before format 103, from its number now.
pub(crate) fn spell_index_before_103(now: i32) -> i32 {
    SPELLS_GONE_103.iter().fold(now, |i, &(gone, _)| if i >= gone { i + 1 } else { i })
}

/// A spell's number now, from its number before format 103. (One of the three gone, which no unit
/// casts over several turns, reads as the spell after it.)
pub(crate) fn spell_index_since_103(old: i32) -> i32 {
    old - SPELLS_GONE_103.iter().filter(|&&(gone, _)| old > gone).count() as i32
}

/// A type a later format took out: the format, the number it had just before it went, its name.
type Gone = (u32, usize, &'static str);

/// The promotions taken out, in order. (Format 131's two did nothing but strengthen defensive strikes.)
pub(crate) const PROMOTIONS_GONE: [Gone; 3] = [(131, 200, "PROMOTION_PRECISION"), (131, 150, "PROMOTION_KEEN_SIGHT"), (139, 199, "PROMOTION_PROPHECY_MARK")];
pub(crate) const BUILDINGS_GONE: [Gone; 1] = [(139, 119, "BUILDING_PROPHECY_OF_RAGNAROK")];
pub(crate) const BUILDING_CLASSES_GONE: [Gone; 1] = [(139, 67, "BUILDINGCLASS_PROPHECY_OF_RAGNAROK")];

/// [`Gone`] types without their names (`io::types_gone`).
pub(crate) const fn gone_numbers<const N: usize>(gone: [Gone; N]) -> [(u32, usize); N] {
    let mut out = [(0, 0); N];
    let mut i = 0;
    while i < N {
        out[i] = (gone[i].0, gone[i].1);
        i += 1;
    }
    out
}

/// The promotions that gave first strikes before format 131.
const FIRST_STRIKE_PROMOTIONS_BEFORE_131: [&str; 8] = [
    "PROMOTION_COMMANDO", "PROMOTION_DANCE_OF_BLADES", "PROMOTION_DRILL1", "PROMOTION_DRILL2", "PROMOTION_DRILL3",
    "PROMOTION_DRILL4", "PROMOTION_HIDDEN", "PROMOTION_STONESKIN",
];

/// The keyword format 131 took out.
const KEYWORDS_GONE: [Gone; 1] = [(131, 22, "KEYWORD_FIRST_STRIKE")];

/// The names of the types of table `class` with those gone since format `version` back in place.
fn names_with_the_gone<'a>(d: &'a GameData, class: &str, version: u32) -> Vec<&'a str> {
    let mut names: Vec<&str> = d.reg.names_of(class).iter().map(|s| &**s).collect();
    let gone: &[Gone] = match class {
        c if c == PromotionType::CLASS => &PROMOTIONS_GONE,
        c if c == BuildingType::CLASS => &BUILDINGS_GONE,
        c if c == BuildingClassType::CLASS => &BUILDING_CLASSES_GONE,
        c if c == KeywordType::CLASS => &KEYWORDS_GONE,
        _ => &[],
    };
    for &(_, at, name) in gone.iter().rev().filter(|g| version < g.0) {
        names.insert(at, name);
    }
    names
}

/// The types format 110 added, each at the end of the game's own in its table (`io::types_added`).
const TYPES_NEW_110: [&str; 6] =
    ["PROMOTION_GOBLIN", "UNIT_GOBLIN_SLINGER", "UNIT_GOBLIN_ARCHER", "UNIT_GOBLIN_BRAWLER", "UNIT_GOBLIN_CHARIOT", "UNITCLASS_GOBLIN_BRAWLER"];

/// The types format 116 added: the averted victory, and the keywords of the Armageddon events.
const TYPES_NEW_116: [&str; 4] = ["VICTORY_AVERTED", "KEYWORD_CLEANSE", "KEYWORD_DEFILE", "KEYWORD_AVERTED"];

/// The three Armageddon civilizations' additions, in the groups in `io::types_added`.
const TYPES_NEW_118: [&str; 40] = [
    "BUILDINGCLASS_SILK_ATELIER", "BUILDINGCLASS_HOUSE_OF_SILK", "BUILDINGCLASS_PYRAMID_DAWN",
    "BUILDINGCLASS_PYRAMID_ZENITH", "BUILDINGCLASS_PYRAMID_DUSK", "BUILDINGCLASS_TOMB_LIVING_KING",
    "BUILDING_SILK_ATELIER", "BUILDING_HOUSE_OF_SILK", "BUILDING_PYRAMID_DAWN",
    "BUILDING_PYRAMID_ZENITH", "BUILDING_PYRAMID_DUSK", "BUILDING_TOMB_LIVING_KING",
    "BUILDING_NATIONAL_ARMORY",
    "PROMOTION_COURT_FINERY", "PROMOTION_SILK_MANTLE", "PROMOTION_WIDOW_FEAST",
    "PROMOTION_SILK_ROADS", "PROMOTION_EMBALMED", "PROMOTION_DAWN_BLESSING",
    "PROMOTION_MEDJAY_GUARD", "PROMOTION_ASH_VOLUNTEER", "PROMOTION_OLD_GUARD",
    "SPELL_GRENADIER_BOMB",
    "UNITCLASS_SOLAR_PRIEST", "UNITCLASS_ROYAL_MUMMY", "UNITCLASS_GRENADIER",
    "UNITCLASS_OLD_GUARD", "UNITCLASS_CITIZEN_GUARD",
    "UNIT_SEAMSTRESS", "UNIT_BLACK_WIDOW", "UNIT_MEDJAY",
    "UNIT_SOLAR_PRIEST", "UNIT_ROYAL_MUMMY", "UNIT_NATIONAL_GUARD",
    "UNIT_FUSILIER", "UNIT_GRENADIER", "UNIT_VOLTIGEUR",
    "UNIT_PEOPLES_CANNON", "UNIT_OLD_GUARD", "UNIT_CITIZEN_GUARD",
];

/// The trait format 120 added.
const TYPES_NEW_120: [&str; 1] = ["TRAIT_EXILE"];
/// The types format 121 added (docs/PORTING.md, the Grigori's Adventurers and the Illians' snow).
const TYPES_NEW_121: [&str; 2] = ["PROMOTION_METTLE", "PROMOTION_WINTERS_WRATH"];

/// The number of the ritual format 137 added, the first after the game's own before it.
pub(crate) const PROJECT_ADDED_137: usize = 38;
/// The types format 137 added.
const TYPES_NEW_137: [&str; 2] = [crate::armageddon::CARCOSA_RITUAL, "KEYWORD_CORRUPT"];

/// The trait format 138 added.
const TYPES_NEW_138: [&str; 1] = ["TRAIT_CORRUPTED"];

/// The trait and the keyword format 140 added.
const TYPES_NEW_140: [&str; 2] = [crate::deck::doom::PROPHECY_TRAIT, "KEYWORD_PROPHESIED_HEROES"];

/// The keyword format 141 added.
const TYPES_NEW_141: [&str; 1] = ["KEYWORD_CORRUPTED"];

/// The mission format 123 alone lacks: Pillage.
pub(crate) const MISSION_NOT_IN_123: MissionType = MissionType::MISSION_PILLAGE;

/// The ritual format 107 took out, and the number it had: The Draw.
const PROJECT_GONE_107: (usize, &str) = (14, "PROJECT_THE_DRAW");

/// A project's number before format 107, from its number now.
pub(crate) fn project_index_before_107(now: usize) -> usize {
    now + usize::from(now >= PROJECT_GONE_107.0)
}

/// A project's number now, from its number before format 107. (The Draw, which no list of projects
/// but a city's orders holds, reads as the project after it; `Game::retire_the_draw` drops the
/// orders.)
pub(crate) fn project_index_since_107(old: usize) -> usize {
    old - usize::from(old > PROJECT_GONE_107.0)
}

/// The roles format 109 added to the promotions: the first one's number, and how many.
pub(crate) const ROLES_ADDED_109: (usize, usize) = (339, 21);

/// Is `name` a type added after format `version`?
fn added_since(d: &GameData, name: &str, version: u32) -> bool {
    // (The roles came in two formats: 111's follow the Goblin race.)
    let role = |first| name.starts_with("PROMOTION_ROLE_") && d.t::<PromotionType>(name).idx() + PROMOTIONS_GONE.len() >= first;
    version < 141 && TYPES_NEW_141.contains(&name)
        || version < 140 && TYPES_NEW_140.contains(&name)
        || version < 138 && TYPES_NEW_138.contains(&name)
        || version < 137 && TYPES_NEW_137.contains(&name)
        || version < 121 && (TYPES_NEW_121.contains(&name) || name == "KEYWORD_WILD_GATE")
        || version < 120 && TYPES_NEW_120.contains(&name)
        || version < 118 && TYPES_NEW_118.contains(&name)
        || version < 116 && TYPES_NEW_116.contains(&name)
        || version < 111 && role(ROLES_ADDED_109.0 + ROLES_ADDED_109.1)
        || version < 110 && TYPES_NEW_110.contains(&name)
        || version < 109 && role(ROLES_ADDED_109.0)
}

/// The table of civic upkeeps that formats before 128 had after the hurries.
const UPKEEPS_GONE_128: (&str, [&str; 3]) = ("UpkeepInfo", ["UPKEEP_LOW", "UPKEEP_MEDIUM", "UPKEEP_HIGH"]);

/// The fingerprint a save of format `version` has with this data: the names later formats changed,
/// as they were (141: the keyword Corrupted; 140: Prophesied Heroes; 138: Corrupted; 137: the Raising of Carcosa; 123: Pillage; 121: Mettle, Winter's Wrath, and the wild gates; 120: Exile; 118: the event civilizations; 116: the Armageddon events; 111 and 109: the roles;
/// 110: the goblins; 107: The Draw and the Endless Winter; 103: Hidden Nationality's end).
fn data_fingerprint_at(d: &GameData, version: u32) -> Vec<FingerprintEntry> {
    let mut v = data_fingerprint(d);
    if version >= FORMAT_VERSION {
        return v;
    }
    if version < 128 {
        let at = v.iter().position(|e| e.0 == HurryType::CLASS).expect("the hurries") + 1;
        v.insert(at, (UPKEEPS_GONE_128.0.to_string(), 3, fnv1a(UPKEEPS_GONE_128.1.iter().map(|s| s.as_bytes()))));
    }
    // (Only the tables that grew: the other entries are not all tables of names.)
    for e in v.iter_mut().filter(|e| [
        UnitType::CLASS, UnitClassType::CLASS, PromotionType::CLASS, VictoryType::CLASS, KeywordType::CLASS,
        BuildingType::CLASS, BuildingClassType::CLASS, SpellType::CLASS, TraitType::CLASS, ProjectType::CLASS,
    ].contains(&e.0.as_str())) {
        let names: Vec<_> = names_with_the_gone(d, &e.0, version).into_iter().filter(|n| !added_since(d, n, version)).collect();
        (e.1, e.2) = (names.len() as u32, fnv1a(names.iter().map(|s| s.as_bytes())));
    }
    for e in v.iter_mut().filter(|e| version == 123 && e.0 == MissionType::CLASS) {
        let mut names: Vec<&str> = d.reg.names_of(&e.0).iter().map(|s| &**s).collect();
        names.remove(MISSION_NOT_IN_123.idx());
        (e.1, e.2) = (names.len() as u32, fnv1a(names.iter().map(|s| s.as_bytes())));
    }
    if version >= 107 {
        return v;
    }
    let changed = [ProjectType::CLASS, VictoryType::CLASS, PromotionType::CLASS, SpellType::CLASS, KeywordType::CLASS];
    for e in v.iter_mut().filter(|e| changed.contains(&e.0.as_str())) {
        let mut names = names_with_the_gone(d, &e.0, version);
        if e.0 == ProjectType::CLASS {
            names.insert(PROJECT_GONE_107.0, PROJECT_GONE_107.1);
        }
        names.retain(|n| !matches!(*n, "VICTORY_WINTER" | "KEYWORD_ENDLESS_WINTER") && !added_since(d, n, version));
        if version >= 103 {
            // (Nothing older to undo.)
        } else if e.0 == PromotionType::CLASS {
            for n in names.iter_mut().filter(|n| **n == "PROMOTION_AMBUSH") {
                *n = "PROMOTION_HIDDEN_NATIONALITY";
            }
        } else if e.0 == SpellType::CLASS {
            for (i, n) in SPELLS_GONE_103 {
                names.insert(i as usize, n);
            }
        } else if e.0 == KeywordType::CLASS {
            names.retain(|n| *n != "KEYWORD_AMBUSH");
        }
        (e.1, e.2) = (names.len() as u32, fnv1a(names.iter().map(|s| s.as_bytes())));
    }
    v
}

/// Appending leaders preserves every saved leader index and requires no mutable-state resize.
/// Every other table, the saved leader-name prefix and the fixed layout must still agree.
fn fingerprint_entry_matches(d: &GameData, saved: &FingerprintEntry, current: &FingerprintEntry) -> bool {
    if saved == current {
        return true;
    }
    saved.0 == LeaderHeadType::CLASS
        && current.0 == LeaderHeadType::CLASS
        && saved.1 < current.1
        && d.reg.names_of(LeaderHeadType::CLASS).get(..saved.1 as usize).is_some_and(|prefix| fnv1a(prefix.iter().map(|name| name.as_bytes())) == saved.2)
}

impl Game {
    /// Is this a turn boundary (no player's turn active: the next `update()` starts the next game
    /// turn)? Saves taken here resume exactly, controllers included (see the module docs).
    pub fn at_turn_boundary(&self) -> bool {
        self.num_game_turn_active == 0
    }

    /// The whole game state as bytes (see the module docs for what is not included).
    pub fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(MAGIC);
        w.bytes(&FORMAT_VERSION.to_le_bytes());
        data_fingerprint(self.d).write(&mut w);
        write_game(self, &mut w);
        w.into_bytes()
    }

    /// A game from [`Game::save`] bytes, made with compatible game data `d` (the same type lists,
    /// allowing only additional leaders after the saved leader list). Controllers are
    /// `NullController`s and the map script is the default one: attach the real controllers
    /// before continuing.
    pub fn load(d: &'static GameData, bytes: &[u8]) -> Result<Game, LoadError> {
        let mut r = Reader::new(bytes);
        if r.remaining() < MAGIC.len() || r.bytes(MAGIC.len())? != MAGIC {
            return Err(LoadError::NotASave);
        }
        let version = u32::from_le_bytes(r.bytes(4)?.try_into().expect("4 bytes"));
        r.version = version;
        if !(95..=FORMAT_VERSION).contains(&version) {
            return Err(LoadError::UnsupportedVersion { found: version, supported: FORMAT_VERSION });
        }
        let saved = Vec::<FingerprintEntry>::read(&mut r)?;
        // The Armageddon preview and the wild factions shipped separately as 117.
        // The preview has the setup of 116 and the card tables of 118. Recognize
        // it only on a full fingerprint match, including the normal leader check.
        let matches = |fp: &[FingerprintEntry]| {
            saved.len() == fp.len() && saved.iter().zip(fp).all(|(a, b)| fingerprint_entry_matches(d, a, b))
        };
        let (setup_version, version) = if version == 117 && matches(&data_fingerprint_at(d, 118)) {
            (116, 118)
        } else {
            (version, version)
        };
        let current = data_fingerprint_at(d, version);
        if !matches(&current) {
            let msg = match saved.iter().zip(&current).find(|(a, b)| !fingerprint_entry_matches(d, a, b)) {
                Some((a, b)) => format!("{}: {} types (hash {:016x}) in the save, {} {} types (hash {:016x}) in the data", a.0, a.1, a.2, b.0, b.1, b.2),
                None => format!("{} tables in the save, {} in the data", saved.len(), current.len()),
            };
            return Err(LoadError::DataMismatch(msg));
        }
        r.version = setup_version;
        let setup = Persist::read(&mut r)?;
        r.version = version;
        let mut g = read_game(d, setup, &mut r)?;
        if r.remaining() != 0 {
            return Err(LoadError::TrailingData(r.remaining()));
        }
        // First: what the steps below change keeps the new rating.
        if version < 121 {
            g.rate_the_promotions();
        }
        if setup_version < 117 {
            g.split_the_barbarians();
        }
        if version < 139 {
            g.renumber_card_orders(version);
        }
        // (Before the step below, which counts on the civics' yields of today.)
        if version < 126 {
            g.exchange_old_economy_civics();
        }
        if version < 127 {
            g.exchange_old_labor_civics();
        }
        if version < 128 {
            g.give_organized_cheaper_cities();
        }
        if version < 130 {
            g.offer_for_useless_rush_perks();
        }
        if version < 132 {
            g.take_new_governments();
        }
        if version < 135 {
            g.take_new_cultural_values();
        }
        if version < 136 {
            g.take_courts_of_social_order(version == 135);
        }
        g.remove_old_aristocracy_yields();
        g.retire_magocracy_wonder();
        if version == 95 {
            g.retire_feudalism();
        }
        if version < 98 {
            g.rename_default_groups();
        }
        if version < 99 {
            let ids: Vec<_> = g.units.iter().map(|(u, _)| u).collect();
            for u in ids {
                g.assign_unit_identity(u);
            }
        }
        if version < 100 {
            g.extend_old_turn_limit();
        }
        if version < 102 {
            g.regrow_old_archetypes();
        }
        if version < 134 {
            g.regrow_careers_before_134();
            g.rescale_old_battle_logs();
        }
        if version < 103 {
            g.end_hidden_nationality();
            g.share_religious_sight();
        }
        if version < 105 {
            for u in g.units.ids() {
                g.crusade_lender_sight(u, true);
            }
        }
        if version < 107 {
            g.retire_the_draw();
        }
        if version < 111 {
            g.give_fixed_roles();
        }
        if version < 110 {
            g.make_old_goblins_goblins();
        }
        if version < 112 {
            g.credit_arcane_research();
        }
        if version < 113 {
            for p in g.player_ids().filter(|&p| g.player_mana_tile_commerce(p) != 0).collect::<Vec<_>>() {
                g.player_update_yield(p);
            }
        }
        if version < 116 {
            g.deal_the_events();
        }
        if version < 118 {
            g.equip_old_event_civilizations();
        }
        if version < 120 {
            let exile = d.t::<TraitType>("TRAIT_EXILE");
            for p in g.player_ids() {
                if g.players[p].alive && g.player_get_leader_type(p).is_some_and(|l| d.leader_heads[l].has_trait[exile]) {
                    g.player_set_has_trait(p, exile, true);
                }
            }
        }
        if version < 121 {
            g.take_civilization_gifts();
        }
        if version < 125 {
            g.weaken_old_vampires();
        }
        if version < 129 {
            g.retire_archer_guardsmen();
        }
        if version < 131 {
            g.first_strikes_as_speed(1);
        }
        if version < 133 {
            g.found_old_dominions();
        }
        g.retire_feasting();
        Ok(g)
    }

    /// Before format 117 one barbarian player was all four wild factions: the Animals, the Devils and
    /// the Seal Guardians get slots of their own, with the barbarians' techs, at war with every
    /// civilization, but the Infernals with the Devils; they are at war with the Barbarians now.
    fn split_the_barbarians(&mut self) {
        let barbarian = self.barbarian_player();
        let old = self.setup.players[barbarian.idx()].clone();
        let (Some(civ), Some(leader)) = (old.civ, old.leader) else { return };
        let rng = self.soren_rand.clone();
        self.setup.wild = crate::setup::WildSlots::from(self.players.len());
        let slots = self.wild_players();
        for (p, name) in slots.into_iter().zip(crate::setup::WILD_NAMES).skip(1) {
            assert_eq!(self.add_player_slot(), p);
            let slot = &mut self.setup.players[p.idx()];
            slot.leader = Some(leader);
            slot.civ = Some(civ);
            slot.leader_name = name.into();
            slot.civ_description = name.into();
            self.setup_set_slot_status(p, crate::setup::SlotStatus::Computer);
            let t = crate::ids::TeamId(p.0);
            self.team_init(t);
            self.player_init(p);
            self.teams[t].has_tech = self.teams[self.barbarian_team()].has_tech.clone();
            self.team_share_with_new_member(p);
            self.team_meet(t, t, false);
        }
        for p in self.civ_player_ids().filter(|&p| self.players[p].alive).collect::<Vec<_>>() {
            let t = self.players[p].team;
            let is_infernal = self.team_wild_ally(t) == Some(self.devil_team());
            for wild in self.wild_teams() {
                if wild == self.barbarian_team() && !is_infernal {
                    continue;
                }
                let war = !(is_infernal && wild == self.devil_team());
                self.teams[t].at_war[wild] = war;
                self.teams[wild].at_war[t] = war;
            }
        }
        // (A new player draws its AI's leanings; the game's own draws stay as they were.)
        self.soren_rand = rng;
    }

    /// Give an existing event civilization access to its new units. The palace's bonuses and
    /// routes are cached, so apply their changes even to an established capital. Do not rerun
    /// the event, replace troops, refill treasuries or disturb cities already conquered.
    fn equip_old_event_civilizations(&mut self) {
        use crate::ffh::cards::{armageddon_civs::PYRAMIDS, new_civs_2::birth_techs};
        let d = self.d;
        for p in self.civ_player_ids() {
            // A crusade borrows its target's civilization for appearance only.
            if !self.players[p].alive || self.player_is_host_slot(p) {
                continue;
            }
            let Some(civ) = self.player_get_civilization_type(p) else { continue };
            let techs = birth_techs(d, civ);
            if techs.is_empty() {
                continue;
            }
            let team = self.players[p].team;
            for t in d.techs.keys().filter(|t| techs.contains(t)) {
                if !self.team_is_has_tech(team, Some(t)) {
                    self.team_set_has_tech(team, t, true, Some(p), false, false);
                }
            }
            let Some(c) = self.player_get_capital_city(p) else { continue };
            match d.civilizations[civ].base.type_.as_str() {
                "CIVILIZATION_SCALED_KINGDOM" => {
                    let mut cities = self.players[p].cities.clone();
                    cities.sort_by_key(|&id| id != c);
                    for (i, name) in PYRAMIDS.iter().enumerate() {
                        self.city_set_num_real_building(cities[i % cities.len()], d.t(name), 1);
                    }
                }
                "CIVILIZATION_BROOD" => {
                    let palace = d.t::<BuildingType>("BUILDING_PALACE_BROOD");
                    let n = self.city_num_active_building(c, palace);
                    for old in ["BONUS_MANA_NATURE", "BONUS_MANA_DEATH", "BONUS_MANA_SHADOW"] {
                        self.city_change_free_bonus(c, d.t(old), -n);
                    }
                    let loom = &d.buildings[palace];
                    self.city_change_free_bonus(c, d.t("BONUS_SILK"), self.num_free_bonuses(palace) * n);
                    self.player_change_trade_routes(p, loom.global_trade_routes * n);
                    self.city_change_extra_trade_routes(c, loom.trade_routes * n);
                    self.city_change_foreign_trade_route_modifier(c, loom.foreign_trade_route_modifier * n);
                }
                "CIVILIZATION_SCORCHED_HOST" => {
                    let palace = d.t::<BuildingType>("BUILDING_PALACE_SCORCHED_HOST");
                    let n = self.city_num_active_building(c, palace);
                    // The old palace supplied no food. The Arsenal's ovens feed the capital.
                    let food = YieldType::YIELD_FOOD;
                    self.city_change_base_yield_rate(c, food, d.buildings[palace].yield_change[food.idx()] * n);
                    self.city_change_free_bonus(c, d.t("BONUS_MANA_CHAOS"), -n);
                    self.city_change_free_bonus(c, d.t("BONUS_GUNPOWDER"), self.num_free_bonuses(palace) * n);
                    // The Armory replaces an Archery Range in the same class.
                    let range = d.t::<BuildingType>("BUILDING_ARCHERY_RANGE");
                    for city in self.players[p].cities.clone() {
                        let has_range = self.cities[city].num_real_building[range] > 0;
                        if has_range {
                            self.city_set_num_real_building(city, range, 0);
                        }
                        if city == c || has_range {
                            self.city_set_num_real_building(city, d.t("BUILDING_NATIONAL_ARMORY"), 1);
                        }
                    }
                    if self.city_num_building(c, d.t("BUILDING_SIEGE_WORKSHOP")) == 0 {
                        self.city_set_num_real_building(c, d.t("BUILDING_SIEGE_WORKSHOP"), 1);
                    }
                }
                _ => {}
            }
        }
    }

    /// Before format 116 the Armageddon cards were revealed and played, and nothing could be done
    /// about them. A played one is over and counts as no event (the Long Night, which lasts, is one
    /// that failed); the slots still ahead are dealt again, with sites on the map as it is. The
    /// Endless Winter gets its clock, and the averted victory is on.
    fn deal_the_events(&mut self) {
        let old: Doom = std::mem::take(&mut self.doom);
        let began = self.armageddon_began();
        self.armageddon.reached = began || self.get_global_counter() >= crate::armageddon::ARMAGEDDON_COUNTER;
        if old.dealt && !self.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) {
            let played = |t: i32| began || old.slots.iter().any(|s| s.threshold == t && s.ended());
            let night = |s: &DoomSlot| s.ended() && s.card.as_ref().is_some_and(|(k, _)| k == LONG_NIGHT);
            self.doom.dealt = true;
            for threshold in SLOTS {
                let mut slot = DoomSlot { threshold, ..Default::default() };
                if played(threshold) && (threshold < FINAL || began) {
                    slot.state = DoomState::Failed;
                }
                if threshold == 70 && old.slots.iter().any(night) {
                    slot.state = DoomState::Failed;
                    slot.card = Some((LONG_NIGHT.to_string(), 0));
                }
                self.doom.slots.push(slot);
            }
            self.doom_deal_free_slots();
        }
        let ends = self.armageddon.began.map_or(self.game_turn() + self.winter_turns(), |b| b + self.armageddon.timer);
        if let Some(w) = self.armageddon.winter.as_mut() {
            w.ends = ends;
        }
        if let Some(averted) = self.d.ty::<VictoryType>("VICTORY_AVERTED") {
            self.setup.victories[averted] = true;
            for team in self.teams.iter_mut() {
                team.victory_countdown[averted] = -1;
            }
        }
    }

    /// Before format 112 the Arcane trait gave no research: its players have it from here on, and
    /// one that loses the trait later gives back what it was credited.
    fn credit_arcane_research(&mut self) {
        let Some(arcane) = self.d.ty::<TraitType>("TRAIT_ARCANE") else { return };
        let research = CommerceType::COMMERCE_RESEARCH;
        for p in self.player_ids().filter(|&p| self.players[p].traits[arcane]).collect::<Vec<_>>() {
            self.player_change_free_city_commerce(p, research, self.d.traits[arcane].commerce_change[research.idx()]);
        }
    }

    /// Before format 121 a unit's power was its type's, by its civilization's fighter promotion and a
    /// weak race alone.
    fn rate_the_promotions(&mut self) {
        let d = self.d;
        for u in self.units.ids() {
            let (owner, info) = (self.units[u].owner, &d.units[self.units[u].unit_type]);
            let fighter = self.player_get_civilization_type(owner).map_or(100, |c| d.civ_fighter_power_percent(c, self.units[u].unit_type));
            let more = self.unit_power(u) - info.power_value * fighter / 100 * d.unit_race_power_percent(info) / 100;
            self.players[owner].power += more;
            if let Some(area) = self.unit_plot_opt(u).filter(|&p| self.map.plots[p].units.contains(&u)).and_then(|p| self.map.plots[p].area) {
                self.map.areas[area].power[owner] += more;
            }
        }
    }

    /// Before format 121 the Adventurers had no Mettle, the Illians' fighters no Winter's Wrath, and the
    /// Amurites' casters gave their city nothing.
    fn take_civilization_gifts(&mut self) {
        let d = self.d;
        let (mettle, wrath) = (d.t::<PromotionType>(TYPES_NEW_121[0]), d.t::<PromotionType>(TYPES_NEW_121[1]));
        for u in self.units.ids() {
            let t = self.units[u].unit_type;
            if d.units[t].free_promotions[mettle] {
                self.unit_set_has_promotion(u, mettle, true);
            }
            let civ = self.unit_get_civilization_type(u);
            if d.civilizations[civ].fighter_promotion == Some(wrath) && d.civ_fighter(civ, t) {
                self.unit_set_has_promotion(u, wrath, true);
            }
        }
        for c in self.cities.ids() {
            if self.city_caster_research(c) > 0 {
                self.city_update_commerce(c, CommerceType::COMMERCE_RESEARCH);
            }
        }
    }

    /// Before format 126 Agrarianism gave +1 health and farms +1 food and -1 production, Foreign Trade
    /// -10% gold, Mercantilism +20% gold and Markets +1 happiness, and Conquest no military
    /// production. (A player holds the sums of its civics' effects; the new ones of Agrarianism and
    /// Mercantilism are read from the civic.)
    fn exchange_old_economy_civics(&mut self) {
        let d = self.d;
        let gold = CommerceType::COMMERCE_GOLD;
        for p in self.player_ids() {
            for civic in self.players[p].civics.iter().flatten().copied().collect::<Vec<_>>() {
                match d.civics[civic].base.type_.as_str() {
                    "CIVIC_AGRARIANISM" => {
                        let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
                        self.player_change_extra_health(p, -1);
                        self.player_change_improvement_yield_change(p, farm, YieldType::YIELD_FOOD, -1);
                        self.player_change_improvement_yield_change(p, farm, YieldType::YIELD_PRODUCTION, 1);
                        for c in self.players[p].cities.clone() {
                            let (new, old) = (self.city_growth_threshold(c), self.player_growth_threshold_before_civics(p, self.cities[c].population));
                            let city = &mut self.cities[c];
                            city.food = city.food * new / old;
                            city.food_kept = city.food_kept * new / old;
                        }
                    }
                    "CIVIC_CONQUEST" => self.players[p].military_production_modifier += d.civics[civic].military_production_modifier,
                    "CIVIC_FOREIGN_TRADE" => self.player_change_commerce_rate_modifier(p, gold, 10),
                    "CIVIC_MERCANTILISM" => {
                        self.player_change_commerce_rate_modifier(p, gold, -20);
                        let market = self.player_get_civilization_type(p).and_then(|civ| d.civ_building(civ, d.t("BUILDINGCLASS_MARKET")));
                        if let Some(market) = market {
                            self.player_change_extra_building_happiness(p, market, -1);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Before format 127 Arete gave mines +1 production and not +2; Caste System gave specialists +1
    /// research and +2 culture and the largest cities -1 happiness, and neither farms' production nor
    /// fewer Great People; Guilds made four types of specialist unlimited, and gave neither its
    /// buildings' yields nor slower military production.
    fn exchange_old_labor_civics(&mut self) {
        let d = self.d;
        let production = YieldType::YIELD_PRODUCTION;
        for p in self.player_ids() {
            for civic in self.players[p].civics.iter().flatten().copied().collect::<Vec<_>>() {
                match d.civics[civic].base.type_.as_str() {
                    "CIVIC_ARETE" => self.player_change_improvement_yield_change(p, d.t("IMPROVEMENT_MINE"), production, 1),
                    "CIVIC_CASTE_SYSTEM" => {
                        self.player_change_improvement_yield_change(p, d.t("IMPROVEMENT_FARM"), production, 1);
                        self.players[p].great_people_rate_modifier -= 50;
                        self.player_change_largest_city_happiness(p, 1);
                        self.player_change_specialist_extra_commerce(p, CommerceType::COMMERCE_RESEARCH, -1);
                        self.player_change_specialist_extra_commerce(p, CommerceType::COMMERCE_CULTURE, -2);
                    }
                    "CIVIC_GUILDS" => {
                        for s in ["SPECIALIST_ARTIST", "SPECIALIST_ENGINEER", "SPECIALIST_MERCHANT", "SPECIALIST_SCIENTIST"] {
                            self.player_change_specialist_valid_count(p, d.t(s), -1);
                        }
                        self.players[p].military_production_modifier -= 15;
                        self.player_process_civic_buildings(p, civic, 1);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Before format 128 the trait Organized halved civic upkeep and left city maintenance alone.
    fn give_organized_cheaper_cities(&mut self) {
        for p in self.player_ids() {
            let change: i32 = self.d.traits.keys().filter(|&t| self.players[p].traits[t]).map(|t| self.d.traits[t].maintenance_modifier).sum();
            self.player_change_distance_maintenance_modifier(p, change);
            self.player_change_num_cities_maintenance_modifier(p, change);
        }
    }

    /// Before format 130 Willing Hands let its city rush with population under any civic.
    fn offer_for_useless_rush_perks(&mut self) {
        use crate::city::specialties::POP_RUSH;
        let ids: Vec<_> = self.cities.iter().filter(|(_, c)| c.specialty == Some(POP_RUSH)).map(|(c, _)| c).collect();
        for c in ids {
            if !self.player_may_ever_rush_population(self.cities[c].owner) {
                self.cities[c].specialty = None; // (the next turn offers three)
            }
        }
    }

    /// Before format 125 Vampirism gave +10% attack and defense and no weakness to holy damage. (A
    /// unit holds the sums of its promotions' effects.)
    fn weaken_old_vampires(&mut self) {
        let vampire = self.d.t::<PromotionType>("PROMOTION_VAMPIRE");
        let mut gone = [ffh_data::StatChange::default(); StatType::NUM];
        gone[StatType::Attack.idx()].percent = 10;
        gone[StatType::Defense.idx()].percent = 10;
        for u in self.units.ids() {
            if self.units[u].has_promotion[vampire] {
                self.unit_apply_stat_changes(u, &gone, -1);
                self.unit_change_damage_type_resist(u, DamageType::DAMAGE_HOLY, -50);
            }
        }
    }

    /// Before format 129 Guardsman doubled its unit's rating as a duel's defender and kept assassins
    /// off its stack, and the Bannor's archers had it too. (A unit holds the sums of its promotions'
    /// effects.)
    fn retire_archer_guardsmen(&mut self) {
        let d = self.d;
        let (guardsman, archer) = (d.t::<PromotionType>("PROMOTION_GUARDSMAN"), d.t::<UnitCombatType>("UNITCOMBAT_ARCHER"));
        let archers = |t: UnitType| d.units[t].unit_combat_type == Some(archer);
        for u in self.units.ids() {
            if self.units[u].has_promotion[guardsman] {
                self.unit_change_better_defender_than_percent(u, -100);
                self.unit_change_target_weakest_unit_counter(u, -1);
                if archers(self.units[u].unit_type) {
                    self.unit_set_has_promotion(u, guardsman, false);
                }
            }
        }
        for p in self.player_ids() {
            let player = &mut self.players[p];
            for dead in player.recovering.iter_mut().chain(player.fallen.iter_mut()).filter(|f| archers(f.unit_type)) {
                dead.promotions.retain(|&pr| pr != guardsman);
            }
        }
    }

    /// Before format 131 these promotions gave first strikes, which are Speed now. (A unit holds the
    /// sums of its promotions' effects.) `sign`: 1 gives it, -1 takes it back.
    fn first_strikes_as_speed(&mut self, sign: i32) {
        let d = self.d;
        let speed = StatType::Speed.idx();
        for name in FIRST_STRIKE_PROMOTIONS_BEFORE_131 {
            let pr = d.t::<PromotionType>(name);
            for u in self.units.ids() {
                if self.units[u].has_promotion[pr] {
                    self.units[u].stat_flat[speed] += sign * d.promotions[pr].stat_changes[speed].flat;
                }
            }
        }
    }

    /// Before format 110 the Goblins and Wolf Riders were of the orcs' race.
    fn make_old_goblins_goblins(&mut self) {
        let d = self.d;
        let (goblin, orc) = (d.t::<PromotionType>("PROMOTION_GOBLIN"), d.t::<PromotionType>("PROMOTION_ORC"));
        for u in self.units.ids() {
            if d.units[self.units[u].unit_type].free_promotions[goblin] && self.units[u].race == Some(orc) {
                self.unit_set_has_promotion(u, orc, false);
                self.unit_set_has_promotion(u, goblin, true);
            }
        }
        for p in self.player_ids() {
            let player = &mut self.players[p];
            for dead in player.recovering.iter_mut().chain(player.fallen.iter_mut()).filter(|f| d.units[f.unit_type].free_promotions[goblin]) {
                for pr in dead.promotions.iter_mut().filter(|pr| **pr == orc) {
                    *pr = goblin;
                }
            }
        }
    }

    /// Units, buildings and projects in a production queue are plain integers, outside their typed
    /// identifiers' migrations. Account for *all* changes since the saved format.
    fn renumber_card_orders(&mut self, version: u32) {
        // (The Prophecy of Ragnarok came before every type added since: its number never changed.)
        let gone = BUILDINGS_GONE[0].1 as i32;
        for c in self.cities.ids() {
            self.cities[c].order_queue.retain(|o| o.order_type != OrderType::ORDER_CONSTRUCT || o.data1 != gone);
            for o in &mut self.cities[c].order_queue {
                let old = o.data1 as usize;
                o.data1 = match o.order_type {
                    OrderType::ORDER_TRAIN => io::type_index_since::<UnitType>(old, |v| version < v) as i32,
                    OrderType::ORDER_CONSTRUCT => io::type_index_since::<BuildingType>(old, |v| version < v) as i32,
                    // (The Draw's place, before format 107, is taken out after this: `retire_the_draw`.)
                    OrderType::ORDER_CREATE => {
                        let draw = usize::from(version < 107 && old > PROJECT_GONE_107.0);
                        (io::type_index_since::<ProjectType>(old - draw, |v| version < v) + draw) as i32
                    }
                    _ => continue,
                };
            }
        }
    }

    /// Before formats 109 and 111 every fighter chose an archetype: one whose type has a role now takes the
    /// role instead, with its growth for the levels it has, and one whose archetype its type can no
    /// longer have chooses again.
    fn give_fixed_roles(&mut self) {
        let d = self.d;
        let archetype = |p: PromotionType| matches!(d.promotions[p].training, Some(ffh_data::Training::Primary(_)));
        for u in self.units.ids() {
            let ty = self.units[u].unit_type;
            let role = self.unit_type_role(ty);
            let lost: Vec<PromotionType> = d.training_promotions.iter().copied().filter(|&p| archetype(p) && self.units[u].has_promotion[p] && !self.training_fits_type(ty, p)).collect();
            if role.is_none() && lost.is_empty() {
                continue;
            }
            for p in lost {
                self.unit_set_has_promotion(u, p, false);
            }
            if let Some(role) = role {
                self.unit_set_has_promotion(u, role, true);
            }
            if self.unit_uses_training(u) {
                self.refresh_training_choices(u);
            }
        }
        for p in self.player_ids() {
            let mut dead = std::mem::take(&mut self.players[p].recovering);
            let mut fallen = std::mem::take(&mut self.players[p].fallen);
            for rec in dead.iter_mut().chain(fallen.iter_mut()) {
                rec.promotions.retain(|&pr| !archetype(pr) || self.training_fits_type(rec.unit_type, pr));
                if let Some(role) = self.unit_type_role(rec.unit_type).filter(|r| !rec.promotions.contains(r)) {
                    rec.promotions.push(role);
                }
            }
            self.players[p].recovering = dead;
            self.players[p].fallen = fallen;
        }
    }

    /// Before format 107 there was a ritual The Draw and no Endless Winter: the cities' orders take
    /// the projects' new numbers (one for The Draw is dropped), and the new victory is on. (The
    /// tables by project and by victory were brought up to date as they were read.)
    fn retire_the_draw(&mut self) {
        let gone = PROJECT_GONE_107.0 as i32;
        for c in self.cities.ids() {
            let orders = &mut self.cities[c].order_queue;
            orders.retain(|o| o.order_type != OrderType::ORDER_CREATE || o.data1 != gone);
            for o in orders.iter_mut().filter(|o| o.order_type == OrderType::ORDER_CREATE && o.data1 > gone) {
                o.data1 -= 1;
            }
        }
        if let Some(winter) = self.d.ty::<VictoryType>("VICTORY_WINTER") {
            self.setup.victories[winter] = true;
            for team in self.teams.iter_mut() {
                team.victory_countdown[winter] = -1;
            }
        }
    }

    /// The rules once put every Vampire on `UNITAI_FEASTING`, a role no AI of this game plays:
    /// the units, the dead that can return and the train orders that have it become attackers.
    /// The counters move with them, in place (`unit_ai_set_unit_ai_type` would take the units out
    /// of their groups). Does nothing in a save made since.
    fn retire_feasting(&mut self) {
        let (old, new) = (UnitAIType::UNITAI_FEASTING, UnitAIType::UNITAI_ATTACK);
        for u in self.units.ids() {
            if self.units[u].ai_type != Some(old) {
                continue;
            }
            self.units[u].ai_type = Some(new);
            let p = self.units[u].owner;
            self.players[p].ai_num_ai_units[old] -= 1;
            self.players[p].ai_num_ai_units[new] += 1;
            if let Some(a) = self.unit_plot_opt(u).and_then(|q| self.map.plots[q].area) {
                self.map.areas[a].num_ai_units[p][old] -= 1;
                self.map.areas[a].num_ai_units[p][new] += 1;
            }
        }
        for p in self.player_ids() {
            let player = &mut self.players[p];
            for dead in player.recovering.iter_mut().chain(player.fallen.iter_mut()) {
                if dead.ai_type == Some(old) {
                    dead.ai_type = Some(new);
                }
            }
        }
        for c in self.cities.ids() {
            let orders = self.city_num_train_unit_ai(c, old);
            if orders == 0 {
                continue;
            }
            for o in self.cities[c].order_queue.iter_mut() {
                if o.order_type == OrderType::ORDER_TRAIN && o.data2 == old.i() {
                    o.data2 = new.i();
                }
            }
            let (p, a) = (self.cities[c].owner, self.city_area(c));
            self.players[p].ai_num_train_ai_units[old] -= orders;
            self.players[p].ai_num_train_ai_units[new] += orders;
            self.map.areas[a].num_train_ai_units[p][old] -= orders;
            self.map.areas[a].num_train_ai_units[p][new] += orders;
        }
    }

    /// Before format 103 Ambush's place in the promotions was Hidden Nationality's: a unit has it now
    /// if its type starts with it. The Shadow and its two variants were invisible.
    fn end_hidden_nationality(&mut self) {
        let d = self.d;
        let (ambush, invisible) = (d.t::<PromotionType>("PROMOTION_AMBUSH"), d.t::<PromotionType>("PROMOTION_INVISIBLE"));
        for u in self.units.ids() {
            let t = self.units[u].unit_type;
            // (Read by the battles only: nothing else to keep in step.)
            self.units[u].has_promotion[ambush] = d.units[t].free_promotions[ambush];
            if d.units[t].free_promotions[ambush] && self.units[u].has_promotion[invisible] {
                self.unit_set_has_promotion(u, invisible, false);
            }
        }
        for p in self.player_ids() {
            let player = &mut self.players[p];
            for dead in player.recovering.iter_mut().chain(player.fallen.iter_mut()) {
                dead.promotions.retain(|&pr| pr != ambush || d.units[dead.unit_type].free_promotions[ambush]);
            }
        }
    }

    /// Before format 103 only the holy city's owner saw around the cities of its state religion
    /// (`plot_update_sight`): add the other followers' sight.
    fn share_religious_sight(&mut self) {
        for c in self.cities.ids() {
            for r in self.d.religions.keys().filter(|&r| self.d.religions[r].update_sight) {
                if !self.cities[c].has_religion[r] {
                    continue;
                }
                let holy = self.get_holy_city(r).map(|h| self.city_team(h));
                for t in self.team_ids() {
                    if Some(t) != holy && self.team_follows_religion(t, r) {
                        let range = self.d.defines.plot_visibility_range;
                        self.plot_change_adjacent_sight(self.city_plot(c), t, range, true, None, true);
                    }
                }
            }
        }
    }

    /// Before format 134 a career gave more of all five battle stats with each level. (A unit holds
    /// the sums of its promotions' effects: each takes the difference.)
    fn regrow_careers_before_134(&mut self) {
        let d = self.d;
        for u in self.units.ids() {
            let Some(p) = self.unit_career(u).primary else { continue };
            let info = &d.promotions[p];
            let Some(old) = growth_before_134(info) else { continue };
            self.unit_change_stats(u, |unit| {
                let levels = (unit.level - 1).max(0);
                for (s, each) in GROWN_BEFORE_134.into_iter().zip(old) {
                    let i = s.idx();
                    // (What a career gives at once was the same, and no defense.)
                    let at_once = if matches!(s, StatType::Defense | StatType::MagicDefense) { info.stat_changes[i].percent } else { 0 };
                    unit.stat_pct[i] += at_once + (info.growth[i].percent - each) * levels;
                }
            });
        }
    }

    /// Before format 134 a battle stat of 40 was 400 in a battle report, and the ground changed a
    /// hit's damage, 5% for each point of attack it adds now.
    fn rescale_old_battle_logs(&mut self) {
        for log in self.battle_reports.iter_mut().filter_map(|r| r.log.as_deref_mut()) {
            log.rules.iter_mut().for_each(rescale_old_rule);
            for s in log.fighters.iter_mut().flat_map(|f| [&mut f.a, &mut f.dv, &mut f.mag, &mut f.mdef]) {
                s.base_x100 *= 10;
                s.total_x100 *= 10;
            }
            for p in &mut log.pairs {
                for v in [&mut p.a_x100, &mut p.dv_x100, &mut p.ma_x100, &mut p.md_x100] {
                    *v *= 10;
                }
            }
        }
    }

    /// A unit stores what its career added to its stats. Before format 102 some archetypes added
    /// other amounts than in format 133: give each unit the difference, so that losing the career
    /// still takes off exactly what it holds.
    fn regrow_old_archetypes(&mut self) {
        use StatType::*;
        let d = self.d;
        // The stat, and what the archetype added then: at once, and for each level above 1.
        type Old = (StatType, i32, i32);
        const OLD: [(&str, &[Old]); 11] = [
            ("JUGGERNAUT", &[(Hp, 20, 14), (Attack, 0, 9)]),
            ("BULWARK", &[(Defense, 0, 19)]),
            ("DUELIST", &[(Defense, 0, 8), (Evasion, 15, 2)]),
            ("HARPOONIST", &[(Attack, 0, 14)]),
            ("ABDUCTOR", &[(Hp, 0, 7), (Attack, 0, 13), (Defense, 0, 9)]),
            ("BERSERKER", &[(Hp, 0, 10), (Attack, 0, 16)]),
            ("MARKSMAN", &[(Attack, 0, 16), (Crit, 0, 1)]),
            ("SKIRMISHER", &[(Hp, 0, 6), (Attack, 0, 11), (Defense, 0, 8), (Evasion, 0, 1)]),
            ("BREACHER", &[(Attack, 0, 15)]),
            ("REAPER", &[(Attack, 0, 16)]),
            ("PHYSICIAN", &[(Hp, 0, 8), (Defense, 0, 10)]),
        ];
        let ids: Vec<_> = self.units.iter().map(|(u, _)| u).collect();
        for u in ids {
            let Some(p) = self.unit_career(u).primary else { continue };
            let info = &d.promotions[p];
            let Some((_, old)) = OLD.iter().find(|(name, _)| info.base.type_.strip_prefix("PROMOTION_ARCHETYPE_") == Some(name)) else { continue };
            self.unit_change_stats(u, |unit| {
                let levels = (unit.level - 1).max(0);
                for &(s, at_once, each) in *old {
                    let i = s.idx();
                    let (now, grow) = (info.stat_changes[i], info.growth[i]);
                    let had = at_once + each * levels;
                    let percent = growth_before_134(info).zip(GROWN_BEFORE_134.iter().position(|&g| g == s)).map_or(0, |(g, k)| g[k]);
                    let now_percent = if s == Defense { 0 } else { now.percent };
                    if matches!(s, Evasion | Crit) {
                        unit.stat_flat[i] += now.flat + grow.flat * levels - had;
                    } else {
                        unit.stat_pct[i] += now_percent + percent * levels - had;
                    }
                }
            });
        }
    }

    /// Before format 100 the doom clock took 300 turns at Normal, and the turn limit was that and
    /// a third of it. A limit the player chose stays.
    fn extend_old_turn_limit(&mut self) {
        let clock = 300 * self.d.game_speeds[self.game_speed_type()].victory_delay_percent / 100;
        if self.setup.max_turns == clock + clock / 3 {
            self.setup.max_turns = self.armageddon_turn_limit();
        }
    }

    /// Before format 98 a land group's default name was "Nth Squad", and before that "Nth Army"
    /// for any. Names the player typed stay.
    fn rename_default_groups(&mut self) {
        for p in self.player_ids() {
            for a in self.players[p].armies.clone() {
                let army = &self.armies[a];
                if army.domain != crate::army::ArmyDomain::Land {
                    continue;
                }
                let kind = if army.commissioned { "Army" } else { "Group" };
                let Some(old) = ["Squad", "Army"].into_iter().filter(|&k| k != kind).find(|k| Self::is_default_ordinal_name(&army.name, k)) else { continue };
                // The number it had, if no other group has it.
                let same = format!("{}{kind}", army.name.strip_suffix(old).expect("a default name"));
                let taken = self.players[p].armies.iter().any(|&b| self.armies[b].name == same);
                self.armies[a].name = if taken { self.next_ordinal_name(p, kind) } else { same };
            }
        }
    }

    /// Format 95 stored Feudalism's effects on teams and players. Its disabled slot
    /// preserves every index. Do not replay discovery events or grant unrelated techs.
    fn retire_feudalism(&mut self) {
        let d = self.d;
        let old = d.t::<TechType>("TECH_FEUDALISM");
        let honor = d.t::<TechType>("TECH_HONOR");
        let tax = d.t::<TechType>("TECH_TAXATION");
        let patria = d.t::<ImprovementType>("IMPROVEMENT_REMNANTS_OF_PATRIA");
        let production = YieldType::YIELD_PRODUCTION;
        self.max_tech = d.techs.keys().map(|t| crate::utils::get_tech_score(d, t)).sum();
        for team in self.team_ids() {
            let known = self.teams[team].has_tech[old];
            let progress = self.teams[team].research_progress[old];
            if !known && progress > 0 {
                // Team progress belongs to the team once. Prefer its current researcher.
                let recipient = self.player_ids().find(|&p| {
                    self.players[p].team == team && self.players[p].alive && self.player_get_current_research(p) == Some(old)
                }).or_else(|| self.team_get_leader_id(team));
                if let Some(p) = recipient {
                    self.players[p].overflow_research = self.players[p].overflow_research.saturating_add(progress);
                }
            }
            self.teams[team].research_progress[old] = 0;
            self.teams[team].has_tech[old] = false;
            self.teams[team].permanent_alliance_trading_count = i32::from(self.teams[team].has_tech[honor]);
            let delta = i32::from(self.teams[team].has_tech[tax]) - i32::from(known);
            self.team_change_improvement_yield_change(team, patria, production, delta * d.improvements[patria].tech_yield_changes[tax][production.idx()]);
            for p in self.player_ids() {
                if self.players[p].team != team { continue; }
                if known {
                    // The retired entry used to have 40 assets and cost 1,400 (14 points).
                    self.players[p].assets -= 40;
                    self.players[p].tech_score = (self.players[p].tech_score - 14).max(0);
                }
                self.player_pop_research(p, old);
                self.players[p].inspired.retain(|&t| t != old);
                self.players[p].inspired_before.retain(|&t| t != old);
            }
        }
        self.score_dirty = true;
    }

    /// Format 93 stores the cumulative civic yields. The data fingerprint covers type names,
    /// so pre-reform saves can still carry Aristocracy's old farm modifier on top of Agrarianism.
    /// Repair just that exact difference, once. No civic transitions or orders are replayed.
    fn remove_old_aristocracy_yields(&mut self) {
        let d = self.d;
        let (Some(aristocracy), Some(farm)) = (d.ty::<CivicType>("CIVIC_ARISTOCRACY"), d.ty::<ImprovementType>("IMPROVEMENT_FARM")) else { return };
        for p in self.player_ids() {
            if !self.player_is_civic(p, aristocracy) {
                continue;
            }
            let mut expected = [0; YieldType::NUM];
            for &c in self.players[p].civics.iter().flatten() {
                for (total, change) in expected.iter_mut().zip(d.civics[c].improvement_yield_changes[farm]) {
                    *total += change;
                }
            }
            let mut old = expected;
            old[YieldType::YIELD_FOOD.idx()] -= 1;
            old[YieldType::YIELD_COMMERCE.idx()] += 2;
            if self.players[p].improvement_yield_change[farm] == old {
                self.players[p].improvement_yield_change[farm] = expected;
                self.player_update_yield(p);
            }
        }
    }

    /// Before format 132 Magocracy gave +10% research, and nothing for Mage Guilds and mana; Republic
    /// gave nothing for peace; Theocracy nothing for one faith, and no content in a holy war.
    fn take_new_governments(&mut self) {
        let d = self.d;
        for p in self.player_ids() {
            for civic in self.players[p].civics.iter().flatten().copied().collect::<Vec<_>>() {
                match d.civics[civic].base.type_.as_str() {
                    "CIVIC_MAGOCRACY" => {
                        self.players[p].commerce_rate_modifier[CommerceType::COMMERCE_RESEARCH.idx()] -= 10;
                        self.player_process_civic_buildings(p, civic, 1);
                        self.player_update_commerce(p);
                    }
                    "CIVIC_REPUBLIC" | "CIVIC_THEOCRACY" => {
                        self.player_update_commerce(p);
                        self.player_update_war_weariness_percent_anger(p);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Before format 135 Liberty gave a free specialist of any type, Scholarship +1 research a
    /// specialist, Pacifism no Great People points, and Consumption +20% gold. (What Consumption gives now is not held: the commerce is worked out anew.)
    fn take_new_cultural_values(&mut self) {
        let d = self.d;
        for p in self.player_ids() {
            for civic in self.players[p].civics.iter().flatten().copied().collect::<Vec<_>>() {
                match d.civics[civic].base.type_.as_str() {
                    "CIVIC_LIBERTY" => self.player_change_free_specialist(p, -1),
                    "CIVIC_SCHOLARSHIP" => self.player_change_specialist_extra_commerce(p, CommerceType::COMMERCE_RESEARCH, 1),
                    "CIVIC_PACIFISM" => {}
                    "CIVIC_CONSUMPTION" => {
                        self.players[p].commerce_rate_modifier[CommerceType::COMMERCE_GOLD.idx()] -= 20;
                        self.player_update_commerce(p);
                    }
                    _ => continue,
                }
                for c in self.players[p].cities.clone() {
                    self.city_process_civic(c, civic, 1);
                }
            }
        }
    }

    /// Before format 136 Social Order gave nothing for a Courthouse or a Basilica and no defence;
    /// in format 135 alone it took 25% off both parts of city maintenance (`cheaper_cities`).
    fn take_courts_of_social_order(&mut self, cheaper_cities: bool) {
        let d = self.d;
        let civic = d.t::<CivicType>("CIVIC_SOCIAL_ORDER");
        for p in self.player_ids() {
            if !self.players[p].civics.iter().any(|&c| c == Some(civic)) {
                continue;
            }
            if cheaper_cities {
                self.player_change_distance_maintenance_modifier(p, 25);
                self.player_change_num_cities_maintenance_modifier(p, 25);
            }
            self.players[p].city_defense_modifier += d.civics[civic].all_city_defense_modifier;
            self.player_process_civic_buildings(p, civic, 1);
        }
    }

    /// Old saves can still contain the stronghold that used to grant Magocracy.
    /// The disabled tech keeps the saved indices stable. Leave the city and garrison intact.
    fn retire_magocracy_wonder(&mut self) {
        let Some(old) = self.d.ty::<TechType>("TECH_CARD_MAGOCRACY") else { return };
        let Some(city) = self.cities.iter().find_map(|(id, c)| (c.wonder == Some(old)).then_some(id)) else { return };
        self.cities[city].wonder = None;
        let team = self.players[self.cities[city].owner].team;
        if self.teams[team].has_tech[old] {
            self.team_set_has_tech(team, old, false, None, false, false);
            let gov = self.d.t::<CivicOptionType>("CIVICOPTION_GOVERNMENT");
            let civic = self.d.t::<CivicType>("CIVIC_MAGOCRACY");
            for p in self.player_ids() {
                if self.players[p].team == team && self.players[p].civics[gov] == Some(civic) && !self.player_can_do_civics(p, Some(civic)) {
                    self.player_set_civics(p, gov, Some(self.d.t("CIVIC_DESPOTISM")));
                }
            }
        }
    }

    /// The game as [`Game::load`] makes it from [`Game::save`]'s bytes, without the bytes: every
    /// saved field cloned, the others as a loaded game has them (null controllers, telemetry off,
    /// empty path finders). A battle forecast's copy of the game to make its summons in
    /// (engagement/preview.rs), at a fraction of a save and a load. Exhaustive like `read_game`:
    /// a new `Game` field fails to compile here until it is handled.
    pub fn scratch_copy(&self) -> Game {
        let Game {
            d,
            setup,
            map,
            players,
            teams,
            units,
            cities,
            groups,
            plot_groups,
            deals,
            armies,
            squads,
            routes,
            battle_reports,
            battle_report_next,
            map_rand,
            soren_rand,
            log,
            controllers: _,
            elapsed_game_turns,
            start_turn,
            start_year,
            estimate_end_turn,
            turn_slice,
            cutoff_slice,
            num_game_turn_active,
            num_cities,
            total_population,
            trade_routes,
            free_trade_count,
            no_nukes_count,
            nukes_exploded,
            max_population,
            max_land,
            max_tech,
            max_wonders,
            init_population,
            init_land,
            init_tech,
            init_wonders,
            ai_auto_play,
            autorun,
            active_player,
            score_dirty,
            circumnavigated,
            final_initialized,
            nukes_valid,
            handicap,
            best_land_unit,
            winner,
            winners,
            victory,
            game_state,
            script_data,
            cut_losers_counter,
            flexible_difficulty_counter,
            global_counter,
            global_counter_limit,
            high_to_low_counter,
            increasing_difficulty_counter,
            max_global_counter,
            scenario_counter,
            event_triggered,
            gambling_ring,
            no_bonus,
            slave_trade,
            smuggling_ring,
            rank_player,
            player_rank,
            player_score,
            rank_team,
            team_rank,
            team_score,
            unit_created_count,
            unit_class_created_count,
            building_class_created_count,
            project_created_count,
            force_civic_count,
            vote_outcome,
            religion_game_turn_founded,
            corporation_game_turn_founded,
            secretary_general_timer,
            vote_timer,
            diplo_vote,
            special_unit_valid,
            special_building_valid,
            religion_slot_taken,
            holy_city,
            headquarters,
            destroyed_cities,
            great_people_born,
            vote_selections,
            votes_triggered,
            next_vote_selection_id,
            next_vote_triggered_id,
            plot_extra_yields,
            plot_extra_costs,
            vote_source_religions,
            inactive_triggers,
            shrine_building_count,
            shrine_building,
            shrine_religion,
            num_culture_victory_cities,
            culture_victory_culture_level,
            crusades,
            next_crusade_id,
            crusade_reports,
            hordes,
            doom,
            armageddon,
            area_effects,
            delves,
            wild_gates,
            ritual_sight,
            spell_target: _,
            trophies,
            map_script: _,
            dying: _,
            escorting: _,
            calling_summons: _,
            telemetry: _,
            combat_notes: _,
            path_finder: _,
            step_finder: _,
            border_finder: _,
            sea_range: _,
        } = self;
        let mut g = Game {
            d: *d,
            setup: setup.clone(),
            map: map.clone(),
            players: players.clone(),
            teams: teams.clone(),
            units: units.clone(),
            cities: cities.clone(),
            groups: groups.clone(),
            plot_groups: plot_groups.clone(),
            deals: deals.clone(),
            armies: armies.clone(),
            squads: squads.clone(),
            routes: routes.clone(),
            battle_reports: battle_reports.clone(),
            battle_report_next: battle_report_next.clone(),
            map_rand: map_rand.clone(),
            soren_rand: soren_rand.clone(),
            log: log.clone(),
            controllers: IdxVec::new(), // sized below
            elapsed_game_turns: elapsed_game_turns.clone(),
            start_turn: start_turn.clone(),
            start_year: start_year.clone(),
            estimate_end_turn: estimate_end_turn.clone(),
            turn_slice: turn_slice.clone(),
            cutoff_slice: cutoff_slice.clone(),
            num_game_turn_active: num_game_turn_active.clone(),
            num_cities: num_cities.clone(),
            total_population: total_population.clone(),
            trade_routes: trade_routes.clone(),
            free_trade_count: free_trade_count.clone(),
            no_nukes_count: no_nukes_count.clone(),
            nukes_exploded: nukes_exploded.clone(),
            max_population: max_population.clone(),
            max_land: max_land.clone(),
            max_tech: max_tech.clone(),
            max_wonders: max_wonders.clone(),
            init_population: init_population.clone(),
            init_land: init_land.clone(),
            init_tech: init_tech.clone(),
            init_wonders: init_wonders.clone(),
            ai_auto_play: ai_auto_play.clone(),
            autorun: autorun.clone(),
            active_player: active_player.clone(),
            score_dirty: score_dirty.clone(),
            circumnavigated: circumnavigated.clone(),
            final_initialized: final_initialized.clone(),
            nukes_valid: nukes_valid.clone(),
            handicap: handicap.clone(),
            best_land_unit: best_land_unit.clone(),
            winner: winner.clone(),
            winners: winners.clone(),
            victory: victory.clone(),
            game_state: game_state.clone(),
            script_data: script_data.clone(),
            cut_losers_counter: cut_losers_counter.clone(),
            flexible_difficulty_counter: flexible_difficulty_counter.clone(),
            global_counter: global_counter.clone(),
            global_counter_limit: global_counter_limit.clone(),
            high_to_low_counter: high_to_low_counter.clone(),
            increasing_difficulty_counter: increasing_difficulty_counter.clone(),
            max_global_counter: max_global_counter.clone(),
            scenario_counter: scenario_counter.clone(),
            event_triggered: event_triggered.clone(),
            gambling_ring: gambling_ring.clone(),
            no_bonus: no_bonus.clone(),
            slave_trade: slave_trade.clone(),
            smuggling_ring: smuggling_ring.clone(),
            rank_player: rank_player.clone(),
            player_rank: player_rank.clone(),
            player_score: player_score.clone(),
            rank_team: rank_team.clone(),
            team_rank: team_rank.clone(),
            team_score: team_score.clone(),
            unit_created_count: unit_created_count.clone(),
            unit_class_created_count: unit_class_created_count.clone(),
            building_class_created_count: building_class_created_count.clone(),
            project_created_count: project_created_count.clone(),
            force_civic_count: force_civic_count.clone(),
            vote_outcome: vote_outcome.clone(),
            religion_game_turn_founded: religion_game_turn_founded.clone(),
            corporation_game_turn_founded: corporation_game_turn_founded.clone(),
            secretary_general_timer: secretary_general_timer.clone(),
            vote_timer: vote_timer.clone(),
            diplo_vote: diplo_vote.clone(),
            special_unit_valid: special_unit_valid.clone(),
            special_building_valid: special_building_valid.clone(),
            religion_slot_taken: religion_slot_taken.clone(),
            holy_city: holy_city.clone(),
            headquarters: headquarters.clone(),
            destroyed_cities: destroyed_cities.clone(),
            great_people_born: great_people_born.clone(),
            vote_selections: vote_selections.clone(),
            votes_triggered: votes_triggered.clone(),
            next_vote_selection_id: next_vote_selection_id.clone(),
            next_vote_triggered_id: next_vote_triggered_id.clone(),
            plot_extra_yields: plot_extra_yields.clone(),
            plot_extra_costs: plot_extra_costs.clone(),
            vote_source_religions: vote_source_religions.clone(),
            inactive_triggers: inactive_triggers.clone(),
            shrine_building_count: shrine_building_count.clone(),
            shrine_building: shrine_building.clone(),
            shrine_religion: shrine_religion.clone(),
            num_culture_victory_cities: num_culture_victory_cities.clone(),
            culture_victory_culture_level: culture_victory_culture_level.clone(),
            crusades: crusades.clone(),
            next_crusade_id: next_crusade_id.clone(),
            crusade_reports: crusade_reports.clone(),
            hordes: hordes.clone(),
            doom: doom.clone(),
            armageddon: armageddon.clone(),
            area_effects: area_effects.clone(),
            delves: delves.clone(),
            wild_gates: wild_gates.clone(),
            ritual_sight: ritual_sight.clone(),
            spell_target: None,
            trophies: trophies.clone(),
            map_script: loaded_map_script(&setup.map_script),
            dying: Vec::new(),
            escorting: false,
            calling_summons: false,
            telemetry: crate::telemetry::Telemetry::off(),
            combat_notes: None,
            path_finder: RefCell::new(PathFinder::new(FinderKind::Path)),
            step_finder: RefCell::new(PathFinder::new(FinderKind::Step)),
            border_finder: RefCell::new(PathFinder::new(FinderKind::Border)),
            sea_range: crate::naval::new_cache(),
        };
        g.controllers = IdxVec::from_fn(g.num_players(), |_| null_controller());
        g
    }
}

/// Grows every per-player and per-team array of `g` to `slots` (`Game::add_player_slot`, after
/// it pushed the new player, team and controller): the fields `write_game` saves, through
/// [`Persist::grow`], and the few per-slot vectors that are not arrays by `PlayerId` or `TeamId`.
/// Exhaustive like `write_game`: a new `Game` field fails to compile here until it is handled.
pub(crate) fn grow_game(g: &mut Game, slots: Slots) {
    let slots = &slots;
    let Game {
        d: _,
        setup,
        map,
        players,
        teams,
        units,
        cities,
        groups,
        plot_groups,
        deals,
        armies,
        squads,
        routes,
        battle_reports,
        battle_report_next,
        map_rand,
        soren_rand,
        log,
        controllers: _,
        elapsed_game_turns,
        start_turn,
        start_year,
        estimate_end_turn,
        turn_slice,
        cutoff_slice,
        num_game_turn_active,
        num_cities,
        total_population,
        trade_routes,
        free_trade_count,
        no_nukes_count,
        nukes_exploded,
        max_population,
        max_land,
        max_tech,
        max_wonders,
        init_population,
        init_land,
        init_tech,
        init_wonders,
        ai_auto_play,
        autorun,
        active_player,
        score_dirty,
        circumnavigated,
        final_initialized,
        nukes_valid,
        handicap,
        best_land_unit,
        winner,
        winners,
        victory,
        game_state,
        script_data,
        cut_losers_counter,
        flexible_difficulty_counter,
        global_counter,
        global_counter_limit,
        high_to_low_counter,
        increasing_difficulty_counter,
        max_global_counter,
        scenario_counter,
        event_triggered,
        gambling_ring,
        no_bonus,
        slave_trade,
        smuggling_ring,
        rank_player,
        player_rank,
        player_score,
        rank_team,
        team_rank,
        team_score,
        unit_created_count,
        unit_class_created_count,
        building_class_created_count,
        project_created_count,
        force_civic_count,
        vote_outcome,
        religion_game_turn_founded,
        corporation_game_turn_founded,
        secretary_general_timer,
        vote_timer,
        diplo_vote,
        special_unit_valid,
        special_building_valid,
        religion_slot_taken,
        holy_city,
        headquarters,
        destroyed_cities,
        great_people_born,
        vote_selections,
        votes_triggered,
        next_vote_selection_id,
        next_vote_triggered_id,
        plot_extra_yields,
        plot_extra_costs,
        vote_source_religions,
        inactive_triggers,
        shrine_building_count,
        shrine_building,
        shrine_religion,
        num_culture_victory_cities,
        culture_victory_culture_level,
        crusades,
        next_crusade_id,
        crusade_reports,
        hordes,
        doom,
        armageddon,
        area_effects,
        delves,
        wild_gates,
        ritual_sight,
        spell_target: _,
        trophies,
        map_script: _,
        dying: _,
        escorting: _,
        calling_summons: _,
        telemetry: _,
        combat_notes: _,
        path_finder: _,
        step_finder: _,
        border_finder: _,
        sea_range,
    } = g;
    // The range fields at sea are per team and player (naval.rs): computed again.
    *sea_range.get_mut() = crate::naval::SeaRangeCache::new();
    debug_assert_eq!((players.len(), teams.len(), setup.players.len()), (slots.players, slots.teams, slots.players));
    setup.grow(slots);
    map.grow(slots);
    players.grow(slots);
    teams.grow(slots);
    units.grow(slots);
    cities.grow(slots);
    groups.grow(slots);
    plot_groups.grow(slots);
    deals.grow(slots);
    armies.grow(slots);
    squads.grow(slots);
    routes.grow(slots);
    battle_reports.grow(slots);
    battle_report_next.grow(slots);
    map_rand.grow(slots);
    soren_rand.grow(slots);
    log.grow(slots);
    elapsed_game_turns.grow(slots);
    start_turn.grow(slots);
    start_year.grow(slots);
    estimate_end_turn.grow(slots);
    turn_slice.grow(slots);
    cutoff_slice.grow(slots);
    num_game_turn_active.grow(slots);
    num_cities.grow(slots);
    total_population.grow(slots);
    trade_routes.grow(slots);
    free_trade_count.grow(slots);
    no_nukes_count.grow(slots);
    nukes_exploded.grow(slots);
    max_population.grow(slots);
    max_land.grow(slots);
    max_tech.grow(slots);
    max_wonders.grow(slots);
    init_population.grow(slots);
    init_land.grow(slots);
    init_tech.grow(slots);
    init_wonders.grow(slots);
    ai_auto_play.grow(slots);
    autorun.grow(slots);
    active_player.grow(slots);
    score_dirty.grow(slots);
    circumnavigated.grow(slots);
    final_initialized.grow(slots);
    nukes_valid.grow(slots);
    handicap.grow(slots);
    best_land_unit.grow(slots);
    winner.grow(slots);
    winners.grow(slots);
    victory.grow(slots);
    game_state.grow(slots);
    script_data.grow(slots);
    cut_losers_counter.grow(slots);
    flexible_difficulty_counter.grow(slots);
    global_counter.grow(slots);
    global_counter_limit.grow(slots);
    high_to_low_counter.grow(slots);
    increasing_difficulty_counter.grow(slots);
    max_global_counter.grow(slots);
    scenario_counter.grow(slots);
    event_triggered.grow(slots);
    gambling_ring.grow(slots);
    no_bonus.grow(slots);
    slave_trade.grow(slots);
    smuggling_ring.grow(slots);
    player_rank.grow(slots);
    player_score.grow(slots);
    team_rank.grow(slots);
    team_score.grow(slots);
    unit_created_count.grow(slots);
    unit_class_created_count.grow(slots);
    building_class_created_count.grow(slots);
    project_created_count.grow(slots);
    force_civic_count.grow(slots);
    vote_outcome.grow(slots);
    religion_game_turn_founded.grow(slots);
    corporation_game_turn_founded.grow(slots);
    secretary_general_timer.grow(slots);
    vote_timer.grow(slots);
    diplo_vote.grow(slots);
    special_unit_valid.grow(slots);
    special_building_valid.grow(slots);
    religion_slot_taken.grow(slots);
    holy_city.grow(slots);
    headquarters.grow(slots);
    destroyed_cities.grow(slots);
    great_people_born.grow(slots);
    vote_selections.grow(slots);
    votes_triggered.grow(slots);
    next_vote_selection_id.grow(slots);
    next_vote_triggered_id.grow(slots);
    plot_extra_yields.grow(slots);
    plot_extra_costs.grow(slots);
    vote_source_religions.grow(slots);
    inactive_triggers.grow(slots);
    shrine_building_count.grow(slots);
    shrine_building.grow(slots);
    shrine_religion.grow(slots);
    num_culture_victory_cities.grow(slots);
    culture_victory_culture_level.grow(slots);
    crusades.grow(slots);
    next_crusade_id.grow(slots);
    crusade_reports.grow(slots);
    hordes.grow(slots);
    doom.grow(slots);
    armageddon.grow(slots);
    area_effects.grow(slots);
    delves.grow(slots);
    wild_gates.grow(slots);
    ritual_sight.grow(slots);
    trophies.grow(slots);
    // Ranks by position, one per slot (`update_score` fills those of the civ slots).
    rank_player.resize(slots.players, crate::ids::PlayerId(0));
    rank_team.resize(slots.teams, crate::ids::TeamId(0));
    // `Team::tech_share_count` is indexed by a number of teams (C++ `m_aiTechShareCount`).
    for team in teams.iter_mut() {
        if !team.tech_share_count.is_empty() {
            team.tech_share_count.resize(slots.teams, 0);
        }
    }
}

/// Writes every `Game` field in declaration order (exhaustive destructuring: a new field is a
/// compile error here until it is saved or explicitly skipped).
fn write_game(g: &Game, w: &mut Writer) {
    let Game {
        d: _,
        setup,
        map,
        players,
        teams,
        units,
        cities,
        groups,
        plot_groups,
        deals,
        armies,
        squads,
        routes,
        battle_reports,
        battle_report_next,
        map_rand,
        soren_rand,
        log,
        controllers: _,
        elapsed_game_turns,
        start_turn,
        start_year,
        estimate_end_turn,
        turn_slice,
        cutoff_slice,
        num_game_turn_active,
        num_cities,
        total_population,
        trade_routes,
        free_trade_count,
        no_nukes_count,
        nukes_exploded,
        max_population,
        max_land,
        max_tech,
        max_wonders,
        init_population,
        init_land,
        init_tech,
        init_wonders,
        ai_auto_play,
        autorun,
        active_player,
        score_dirty,
        circumnavigated,
        final_initialized,
        nukes_valid,
        handicap,
        best_land_unit,
        winner,
        winners,
        victory,
        game_state,
        script_data,
        cut_losers_counter,
        flexible_difficulty_counter,
        global_counter,
        global_counter_limit,
        high_to_low_counter,
        increasing_difficulty_counter,
        max_global_counter,
        scenario_counter,
        event_triggered,
        gambling_ring,
        no_bonus,
        slave_trade,
        smuggling_ring,
        rank_player,
        player_rank,
        player_score,
        rank_team,
        team_rank,
        team_score,
        unit_created_count,
        unit_class_created_count,
        building_class_created_count,
        project_created_count,
        force_civic_count,
        vote_outcome,
        religion_game_turn_founded,
        corporation_game_turn_founded,
        secretary_general_timer,
        vote_timer,
        diplo_vote,
        special_unit_valid,
        special_building_valid,
        religion_slot_taken,
        holy_city,
        headquarters,
        destroyed_cities,
        great_people_born,
        vote_selections,
        votes_triggered,
        next_vote_selection_id,
        next_vote_triggered_id,
        plot_extra_yields,
        plot_extra_costs,
        vote_source_religions,
        inactive_triggers,
        shrine_building_count,
        shrine_building,
        shrine_religion,
        num_culture_victory_cities,
        culture_victory_culture_level,
        crusades,
        next_crusade_id,
        crusade_reports,
        hordes,
        doom,
        armageddon,
        area_effects,
        delves,
        wild_gates,
        ritual_sight,
        spell_target: _,
        trophies,
        map_script: _,
        dying: _,
        escorting: _,
        calling_summons: _,
        telemetry: _,
        combat_notes: _,
        // Scratch storage for searches (path.rs, "No reuse"): not saved.
        path_finder: _,
        step_finder: _,
        border_finder: _,
        // Derived from the map, checked on every read (naval.rs): not saved.
        sea_range: _,
    } = g;
    setup.write(w);
    map.write(w);
    players.write(w);
    teams.write(w);
    units.write(w);
    cities.write(w);
    groups.write(w);
    plot_groups.write(w);
    deals.write(w);
    armies.write(w);
    squads.write(w);
    routes.write(w);
    battle_reports.write(w);
    battle_report_next.write(w);
    map_rand.write(w);
    soren_rand.write(w);
    log.write(w);
    elapsed_game_turns.write(w);
    start_turn.write(w);
    start_year.write(w);
    estimate_end_turn.write(w);
    turn_slice.write(w);
    cutoff_slice.write(w);
    num_game_turn_active.write(w);
    num_cities.write(w);
    total_population.write(w);
    trade_routes.write(w);
    free_trade_count.write(w);
    no_nukes_count.write(w);
    nukes_exploded.write(w);
    max_population.write(w);
    max_land.write(w);
    max_tech.write(w);
    max_wonders.write(w);
    init_population.write(w);
    init_land.write(w);
    init_tech.write(w);
    init_wonders.write(w);
    ai_auto_play.write(w);
    autorun.write(w);
    active_player.write(w);
    score_dirty.write(w);
    circumnavigated.write(w);
    final_initialized.write(w);
    nukes_valid.write(w);
    handicap.write(w);
    best_land_unit.write(w);
    winner.write(w);
    winners.write(w);
    victory.write(w);
    game_state.write(w);
    script_data.write(w);
    cut_losers_counter.write(w);
    flexible_difficulty_counter.write(w);
    global_counter.write(w);
    global_counter_limit.write(w);
    high_to_low_counter.write(w);
    increasing_difficulty_counter.write(w);
    max_global_counter.write(w);
    scenario_counter.write(w);
    event_triggered.write(w);
    gambling_ring.write(w);
    no_bonus.write(w);
    slave_trade.write(w);
    smuggling_ring.write(w);
    rank_player.write(w);
    player_rank.write(w);
    player_score.write(w);
    rank_team.write(w);
    team_rank.write(w);
    team_score.write(w);
    unit_created_count.write(w);
    unit_class_created_count.write(w);
    building_class_created_count.write(w);
    project_created_count.write(w);
    force_civic_count.write(w);
    vote_outcome.write(w);
    religion_game_turn_founded.write(w);
    corporation_game_turn_founded.write(w);
    secretary_general_timer.write(w);
    vote_timer.write(w);
    diplo_vote.write(w);
    special_unit_valid.write(w);
    special_building_valid.write(w);
    religion_slot_taken.write(w);
    holy_city.write(w);
    headquarters.write(w);
    destroyed_cities.write(w);
    great_people_born.write(w);
    vote_selections.write(w);
    votes_triggered.write(w);
    next_vote_selection_id.write(w);
    next_vote_triggered_id.write(w);
    plot_extra_yields.write(w);
    plot_extra_costs.write(w);
    vote_source_religions.write(w);
    inactive_triggers.write(w);
    shrine_building_count.write(w);
    shrine_building.write(w);
    shrine_religion.write(w);
    num_culture_victory_cities.write(w);
    culture_victory_culture_level.write(w);
    crusades.write(w);
    next_crusade_id.write(w);
    crusade_reports.write(w);
    if !w.before(110) {
        hordes.write(w);
    }
    doom.write(w);
    armageddon.write(w);
    area_effects.write(w);
    delves.write(w);
    if !w.before(121) {
        wild_gates.write(w);
    }
    ritual_sight.write(w);
    trophies.write(w);
}

/// Reads the fields `write_game` wrote, in the same order (struct literal fields are evaluated
/// in the order written).
/// The map script of a loaded game whose setup names `name`: every named script but Fractal (whose
/// loaded games keep the default hooks, as before).
fn loaded_map_script(name: &str) -> crate::mapgen::MapScriptRef {
    match name {
        "Fractal" => default_map_script(),
        name => crate::mapscript::map_script_named(name).unwrap_or_else(default_map_script),
    }
}

fn read_game(d: &'static GameData, setup: crate::setup::GameSetup, r: &mut Reader<'_>) -> Result<Game, LoadError> {
    let map_script = loaded_map_script(&setup.map_script);
    let mut g = Game {
        d,
        setup,
        map: Persist::read(r)?,
        players: Persist::read(r)?,
        teams: Persist::read(r)?,
        units: Persist::read(r)?,
        cities: Persist::read(r)?,
        groups: Persist::read(r)?,
        plot_groups: Persist::read(r)?,
        deals: Persist::read(r)?,
        armies: Persist::read(r)?,
        squads: Persist::read(r)?,
        routes: Persist::read(r)?,
        battle_reports: Persist::read(r)?,
        battle_report_next: Persist::read(r)?,
        map_rand: Persist::read(r)?,
        soren_rand: Persist::read(r)?,
        log: Persist::read(r)?,
        controllers: IdxVec::new(), // sized below
        elapsed_game_turns: Persist::read(r)?,
        start_turn: Persist::read(r)?,
        start_year: Persist::read(r)?,
        estimate_end_turn: Persist::read(r)?,
        turn_slice: Persist::read(r)?,
        cutoff_slice: Persist::read(r)?,
        num_game_turn_active: Persist::read(r)?,
        num_cities: Persist::read(r)?,
        total_population: Persist::read(r)?,
        trade_routes: Persist::read(r)?,
        free_trade_count: Persist::read(r)?,
        no_nukes_count: Persist::read(r)?,
        nukes_exploded: Persist::read(r)?,
        max_population: Persist::read(r)?,
        max_land: Persist::read(r)?,
        max_tech: Persist::read(r)?,
        max_wonders: Persist::read(r)?,
        init_population: Persist::read(r)?,
        init_land: Persist::read(r)?,
        init_tech: Persist::read(r)?,
        init_wonders: Persist::read(r)?,
        ai_auto_play: Persist::read(r)?,
        autorun: Persist::read(r)?,
        active_player: Persist::read(r)?,
        score_dirty: Persist::read(r)?,
        circumnavigated: Persist::read(r)?,
        final_initialized: Persist::read(r)?,
        nukes_valid: Persist::read(r)?,
        handicap: Persist::read(r)?,
        best_land_unit: Persist::read(r)?,
        winner: Persist::read(r)?,
        winners: Persist::read(r)?,
        victory: Persist::read(r)?,
        game_state: Persist::read(r)?,
        script_data: Persist::read(r)?,
        cut_losers_counter: Persist::read(r)?,
        flexible_difficulty_counter: Persist::read(r)?,
        global_counter: Persist::read(r)?,
        global_counter_limit: Persist::read(r)?,
        high_to_low_counter: Persist::read(r)?,
        increasing_difficulty_counter: Persist::read(r)?,
        max_global_counter: Persist::read(r)?,
        scenario_counter: Persist::read(r)?,
        event_triggered: Persist::read(r)?,
        gambling_ring: Persist::read(r)?,
        no_bonus: Persist::read(r)?,
        slave_trade: Persist::read(r)?,
        smuggling_ring: Persist::read(r)?,
        rank_player: Persist::read(r)?,
        player_rank: Persist::read(r)?,
        player_score: Persist::read(r)?,
        rank_team: Persist::read(r)?,
        team_rank: Persist::read(r)?,
        team_score: Persist::read(r)?,
        unit_created_count: Persist::read(r)?,
        unit_class_created_count: Persist::read(r)?,
        building_class_created_count: Persist::read(r)?,
        project_created_count: Persist::read(r)?,
        force_civic_count: Persist::read(r)?,
        vote_outcome: Persist::read(r)?,
        religion_game_turn_founded: Persist::read(r)?,
        corporation_game_turn_founded: Persist::read(r)?,
        secretary_general_timer: Persist::read(r)?,
        vote_timer: Persist::read(r)?,
        diplo_vote: Persist::read(r)?,
        special_unit_valid: Persist::read(r)?,
        special_building_valid: Persist::read(r)?,
        religion_slot_taken: Persist::read(r)?,
        holy_city: Persist::read(r)?,
        headquarters: Persist::read(r)?,
        destroyed_cities: Persist::read(r)?,
        great_people_born: Persist::read(r)?,
        vote_selections: Persist::read(r)?,
        votes_triggered: Persist::read(r)?,
        next_vote_selection_id: Persist::read(r)?,
        next_vote_triggered_id: Persist::read(r)?,
        plot_extra_yields: Persist::read(r)?,
        plot_extra_costs: Persist::read(r)?,
        vote_source_religions: Persist::read(r)?,
        inactive_triggers: Persist::read(r)?,
        shrine_building_count: Persist::read(r)?,
        shrine_building: Persist::read(r)?,
        shrine_religion: Persist::read(r)?,
        num_culture_victory_cities: Persist::read(r)?,
        culture_victory_culture_level: Persist::read(r)?,
        crusades: Persist::read(r)?,
        next_crusade_id: Persist::read(r)?,
        crusade_reports: Persist::read(r)?,
        hordes: if r.before(110) { Vec::new() } else { Persist::read(r)? },
        doom: Persist::read(r)?,
        armageddon: Persist::read(r)?,
        area_effects: Persist::read(r)?,
        delves: Persist::read(r)?,
        wild_gates: if r.before(121) { Vec::new() } else { Persist::read(r)? },
        ritual_sight: Persist::read(r)?,
        spell_target: None,
        trophies: Persist::read(r)?,
        map_script,
        dying: Vec::new(),
        escorting: false,
        calling_summons: false,
        telemetry: crate::telemetry::Telemetry::off(),
        combat_notes: None,
        path_finder: RefCell::new(PathFinder::new(FinderKind::Path)),
        step_finder: RefCell::new(PathFinder::new(FinderKind::Step)),
        border_finder: RefCell::new(PathFinder::new(FinderKind::Border)),
        sea_range: crate::naval::new_cache(),
    };
    if g.players.is_empty() || g.teams.len() != g.players.len() {
        return Err(LoadError::Corrupt(format!("{} players and {} teams", g.players.len(), g.teams.len())));
    }
    g.controllers = IdxVec::from_fn(g.num_players(), |_| null_controller());
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PlayerId;
    use crate::setup::GameSetup;
    use std::path::{Path, PathBuf};

    fn small_game(seed: u32) -> Game {
        let d = ffh_data::global();
        let setup = GameSetup::standard(d, 3, "WORLDSIZE_DUEL", seed);
        let mut g = Game::new(d, setup);
        g.autorun = true;
        g.game_init();
        g
    }

    #[test]
    fn fresh_game_round_trips() {
        let g = small_game(5);
        let bytes = g.save();
        assert!(bytes.starts_with(MAGIC));
        let h = Game::load(g.d, &bytes).expect("load");
        assert_eq!(h.save(), bytes, "save(load(save(g))) == save(g)");
        assert_eq!(h.calculate_sync_checksum(), g.calculate_sync_checksum());
        assert_eq!(h.controllers.len(), h.num_players());
        assert_eq!(h.units.next_id(), g.units.next_id());
    }

    fn legacy_save(g: &Game, version: u32) -> Vec<u8> {
        let mut w = Writer::new();
        w.legacy = version;
        w.bytes(MAGIC);
        w.bytes(&version.to_le_bytes());
        data_fingerprint_at(g.d, version).write(&mut w);
        // (Before 128 Organized left city maintenance alone.)
        let mut old = g.scratch_copy();
        for p in old.player_ids().into_iter().filter(|_| version < 128) {
            let change: i32 = old.d.traits.keys().filter(|&t| old.players[p].traits[t]).map(|t| old.d.traits[t].maintenance_modifier).sum();
            old.player_change_distance_maintenance_modifier(p, -change);
            old.player_change_num_cities_maintenance_modifier(p, -change);
        }
        // (Before 131 some promotions gave first strikes in place of their Speed.)
        if version < 131 {
            old.first_strikes_as_speed(-1);
        }
        write_game(&old, &mut w);
        w.into_bytes()
    }

    /// Before format 131 Stoneskin and its like gave first strikes, which are Speed now: an older
    /// save's holder has the Speed, every promotion stays itself past the two that are gone, and losing
    /// the promotion takes the Speed back.
    #[test]
    fn older_saves_hold_their_first_strikes_as_speed() {
        let mut g = small_game(5);
        let d = g.d;
        let u = g.players[PlayerId(0)].units[0];
        let (x, y) = (g.units[u].x, g.units[u].y);
        let a = g.player_init_unit(PlayerId(0), d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None);
        let plain = g.unit_engage_speed(a);
        let held = ["PROMOTION_STONESKIN", "PROMOTION_BLUR", "PROMOTION_SHIELD_OF_FAITH"].map(|n| d.t::<PromotionType>(n));
        for p in held {
            g.unit_set_has_promotion(a, p, true);
        }
        let has = g.units[a].has_promotion.clone();
        for version in [104, 129, 130] {
            let mut h = Game::load(d, &legacy_save(&g, version)).expect("an older save loads");
            assert_eq!(h.units[a].has_promotion, has, "{version}");
            assert_eq!(h.unit_engage_speed(a), plain + 6, "{version}");
            h.unit_set_has_promotion(a, held[0], false);
            assert_eq!(h.unit_engage_speed(a), plain, "{version}");
        }
    }

    /// Format 139 took out the Prophecy of Ragnarok and the Prophecy Mark, and two of the AI's routes:
    /// every other building and promotion stays itself, in the tables and in the orders.
    #[test]
    fn older_saves_lose_the_prophecy_and_keep_the_rest() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let u = g.players[p].units[0];
        let (x, y) = (g.units[u].x, g.units[u].y);
        let c = g.player_init_city(p, x, y, true, true);
        let ends = |n: usize, at: usize| [0, at - 1, at, n - 1];
        let buildings = ends(d.buildings.len(), BUILDINGS_GONE[0].1).map(BuildingType::from_usize);
        let promotions = ends(d.promotions.len(), PROMOTIONS_GONE[2].1).map(PromotionType::from_usize);
        for b in buildings {
            g.cities[c].num_real_building[b] = 1;
        }
        for pr in promotions {
            g.units[u].has_promotion[pr] = true;
        }
        let order = |data1: usize| crate::structs::OrderData { order_type: OrderType::ORDER_CONSTRUCT, data1: data1 as i32, data2: -1, save: false, empire: false, muster: None };
        // (The orders' numbers are plain, as the older format's: the one before, the Prophecy, the one after.)
        let at = BUILDINGS_GONE[0].1;
        g.cities[c].order_queue = [at - 1, at, at + 1].map(order).into_iter().collect();
        for version in [118, 130, 136, 138] {
            let h = Game::load(d, &legacy_save(&g, version)).expect("loads");
            assert_eq!(h.cities[c].num_real_building, g.cities[c].num_real_building, "{version}");
            assert_eq!(h.units[u].has_promotion, g.units[u].has_promotion, "{version}");
            assert_eq!(h.players[p].building_class_count.len(), d.building_classes.len());
            assert_eq!(h.cities[c].order_queue.iter().map(|o| o.data1 as usize).collect::<Vec<_>>(), [at - 1, at], "{version}");
        }
        use crate::player::grand_plan::Route;
        for (tag, want) in [(4, Route::Doom), (5, Route::None), (6, Route::None)] {
            let mut r = Reader::new(std::slice::from_ref(&tag));
            r.version = 138;
            assert_eq!(Route::read(&mut r), Ok(want));
            assert_eq!(Route::read(&mut Reader::new(&[tag])).is_ok(), tag < 5);
        }
    }

    /// Format 120 put Exile before the cards' traits: those keep their holders, and Decius gets it.
    #[test]
    fn older_formats_give_decius_exile_and_keep_the_cards_traits() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let exile = d.t::<TraitType>("TRAIT_EXILE");
        // (Formats 138 and 140 put Corrupted and Prophesied Heroes after it, where nobody had them.)
        let at = |name: &str| d.t::<TraitType>(name).idx();
        assert_eq!(io::types_added::<TraitType>(), [(120, exile.idx(), 1), (138, at(TYPES_NEW_138[0]), 1), (140, at(TYPES_NEW_140[0]), 1)]);
        let card = d.traits.keys().last().unwrap();
        assert!(card > exile);
        g.setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_DECIUS"));
        g.player_set_has_trait(p, exile, false);
        g.player_set_has_trait(p, card, true);
        g.players[p].card_traits.push(card);
        for version in [137, 138, 139] {
            let now = Game::load(d, &legacy_save(&g, version)).expect("loads");
            assert!(now.save() == g.save(), "{version}: nothing else changed since");
        }
        for version in [118, 119] {
            let h = Game::load(d, &legacy_save(&g, version)).expect("loads");
            assert_eq!(h.players[p].traits.len(), d.traits.len());
            assert!(h.players[p].traits[exile] && h.players[p].traits[card]);
            assert_eq!(h.players[p].card_traits, [card]);
            assert!(h.players[p].capitals_claimed.0.is_empty());
            assert_eq!(h.player_ids().filter(|&q| h.players[q].traits[exile]).count(), 1);
        }
    }

    /// Format 123 alone lacks the Pillage mission: its later missions move up, an older save's stay.
    #[test]
    fn older_saves_keep_their_missions() {
        let mut g = small_game(5);
        let grp = g.groups.ids()[0];
        let mission = |mission_type| crate::structs::MissionData { mission_type, data1: 3, data2: 4, flags: 0, push_turn: 1 };
        let queue = [MissionType::MISSION_MOVE_TO, MissionType::MISSION_BOMBARD, MissionType::MISSION_SABOTAGE, MissionType::MISSION_BUILD].map(mission);
        g.groups[grp].mission_queue = queue.to_vec();
        for version in [122, 123] {
            let old = Game::load(g.d, &legacy_save(&g, version)).expect("an older save loads");
            assert_eq!(old.groups[grp].mission_queue, queue, "{version}");
            assert!(old.save() == g.save(), "nothing else changed");
        }
        // A Pillage queued before 123 is one again.
        g.groups[grp].mission_queue = vec![mission(MissionType::MISSION_PILLAGE)];
        let old = Game::load(g.d, &legacy_save(&g, 122)).expect("an older save loads");
        assert_eq!(old.groups[grp].mission_queue, [mission(MissionType::MISSION_PILLAGE)]);
    }

    /// Format 122 added the Sidar's mist, their Shades due and a city's settled Shades: none before.
    #[test]
    fn a_format_121_save_loads_without_the_sidars_shades() {
        let mut g = small_game(5);
        let p = PlayerId(0);
        let plain = g.save();
        g.players[p].sidar = crate::sidar::SidarState { mist_until: 9, shades_due: 2 };
        assert_eq!(Game::load(g.d, &g.save()).expect("loads").players[p].sidar, g.players[p].sidar);
        let old = Game::load(g.d, &legacy_save(&g, 121)).expect("an older save loads");
        assert_eq!(old.players[p].sidar, Default::default());
        assert!(old.save() == plain, "nothing else changed");
    }

    /// Before format 116: a card played counts as no event, those ahead are dealt again with sites,
    /// and the Endless Winter gets its clock.
    #[test]
    fn an_older_save_deals_the_events_that_are_still_ahead() {
        let mut g = small_game(5);
        if !g.doom.dealt {
            g.doom_deal();
        }
        g.global_counter = g.global_counter_limit * 45 / 100;
        for s in g.doom.slots.iter_mut().filter(|s| s.threshold <= 40 && s.card.is_some()) {
            s.state = DoomState::Failed;
        }
        // (115 is the garrisons', which came before the events.)
        for version in [114, 115] {
            let loaded = Game::load(g.d, &legacy_save(&g, version)).expect("an older save");
            assert!(loaded.doom.dealt && !loaded.armageddon.reached);
            assert_eq!(loaded.doom.slots.iter().map(|s| s.threshold).collect::<Vec<_>>(), SLOTS.to_vec());
            for s in loaded.doom.slots.iter() {
                assert_eq!(s.card.is_some(), s.threshold > 40, "{s:?}");
                assert_eq!(s.site.is_some(), s.card.is_some());
            }
            // (Before format 117 one barbarian player was all four wild factions.)
            assert_eq!(loaded.num_players(), g.num_players() + 3);
            for p in loaded.wild_players() {
                assert!(loaded.players[p].alive && loaded.at_war(loaded.players[p].team, loaded.players[PlayerId(1)].team), "{p:?}");
            }
            assert_eq!(loaded.doom_tally(), (0, 0));
            assert_eq!(loaded.doom_events(), 5, "50 to 90");
            assert!(loaded.setup.victories[g.d.t::<VictoryType>("VICTORY_AVERTED")]);
            // And it plays on, and saves in the format of today.
            let again = Game::load(g.d, &loaded.save()).expect("reload");
            assert_eq!(again.doom.slots, loaded.doom.slots);
        }
    }

    #[test]
    fn old_saves_name_only_unnamed_troops_without_spending_random_draws() {
        let mut g = small_game(5);
        let p = PlayerId(0);
        let u = g.players[p].units[0];
        let (x, y) = (g.units[u].x, g.units[u].y);
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        let a = g.player_init_unit(p, warrior, x, y, None, None);
        let b = g.player_init_unit(p, warrior, x, y, None, None);
        g.units[a].name.clear();
        g.unit_set_name(b, "Cairn".into());
        // (Format 116 deals the events again, which draws.)
        g.doom = Doom::default();
        for version in [95, 96, 97, 98] {
            let bytes = legacy_save(&g, version);
            let h = Game::load(g.d, &bytes).unwrap();
            assert!(!h.units[a].name.is_empty());
            assert_ne!(h.units[a].sex, crate::unit::UnitSex::Unspecified);
            assert_eq!(h.units[b].name, "Cairn");
            assert_eq!(h.soren_rand, g.soren_rand);
            assert_eq!(h.map_rand, g.map_rand);
            assert_eq!(h.save(), Game::load(g.d, &bytes).unwrap().save());
            assert_eq!(h.save(), Game::load(g.d, &h.save()).unwrap().save());
        }
    }

    /// Before 105 a lender did not see what its lent units see, and its entry had one more flag.
    #[test]
    fn older_saves_give_a_lender_its_lent_units_sight() {
        use crate::crusade::{CrusadeKind, Objective};
        let mut g = small_game(5);
        let (p, target) = (PlayerId(0), g.players[PlayerId(1)].team);
        let team = g.players[p].team;
        let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let u = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None);
        let id = g.crusade_call(CrusadeKind::Direct, target, None, Objective::Term, 30, 5, &[p]).expect("a crusade");
        g.crusade_lend(id, p, &[u]).expect("lent");
        let counts = |g: &Game| g.map.plot_ids().map(|q| g.map.plots[q].visibility_count[team]).collect::<Vec<_>>();
        let with = counts(&g);
        let lent = g.players[g.crusade(id).unwrap().host].units[0];
        g.crusade_lender_sight(lent, false);
        assert_ne!(counts(&g), with);
        let h = Game::load(g.d, &legacy_save(&g, 104)).expect("loads");
        assert_eq!(counts(&h), with);
        assert_eq!(h.crusades, g.crusades);
    }

    /// Before 110 the Goblins were orcs, and the Clan's other goblins and the hordes were not there.
    #[test]
    fn older_saves_get_the_goblins_race() {
        let mut g = small_game(5);
        let (goblin, orc) = (g.d.t::<PromotionType>("PROMOTION_GOBLIN"), g.d.t::<PromotionType>("PROMOTION_ORC"));
        let p = PlayerId(0);
        let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let u = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WOLF_RIDER"), x, y, None, None);
        g.unit_set_has_promotion(u, goblin, false);
        g.unit_set_has_promotion(u, orc, true);
        assert_eq!(g.units[u].race, Some(orc));
        let h = Game::load(g.d, &legacy_save(&g, 109)).expect("loads");
        assert_eq!(h.units[u].race, Some(goblin));
        assert!(!h.units[u].has_promotion[orc]);
        assert!(h.hordes.is_empty());
        assert_eq!(h.players[p].unit_class_count.len(), h.d.unit_classes.len());
    }

    /// An older save's fingerprint differs from this one's only in the tables later formats changed:
    /// the others, and the layout, are the live builds' own ([`legacy_save`] cannot tell, as it
    /// writes what the loader expects).
    #[test]
    fn an_older_fingerprint_changes_only_the_tables_that_changed() {
        let d = ffh_data::global();
        let changed: Vec<String> =
            data_fingerprint(d).into_iter().zip(data_fingerprint_at(d, 109).into_iter().filter(|e| e.0 != UPKEEPS_GONE_128.0)).filter(|(now, old)| now != old).map(|(now, _)| now.0).collect();
        let mut want = [
            UnitType::CLASS, UnitClassType::CLASS, PromotionType::CLASS, VictoryType::CLASS, KeywordType::CLASS,
            BuildingType::CLASS, BuildingClassType::CLASS, SpellType::CLASS, TraitType::CLASS, ProjectType::CLASS,
        ];
        want.sort();
        let mut changed: Vec<&str> = changed.iter().map(|s| s.as_str()).collect();
        changed.sort();
        assert_eq!(changed, want);
    }

    /// The types a format adds within a table move the cards' numbers up, wherever a save holds them.
    #[test]
    fn older_saves_keep_the_cards_units_and_promotions() {
        let mut g = small_game(5);
        let d = g.d;
        for (name, at) in [("UNIT_GOBLIN_SLINGER", 334), ("UNIT_GOBLIN_CHARIOT", 337)] {
            assert_eq!(d.t::<UnitType>(name).idx(), at);
        }
        assert_eq!(d.t::<UnitClassType>("UNITCLASS_GOBLIN_BRAWLER").idx(), 255);
        assert_eq!(d.t::<PromotionType>("PROMOTION_GOBLIN").idx(), 357);
        let p = PlayerId(0);
        let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let card_units: Vec<UnitType> = d.units.keys().filter(|&t| t.idx() > 337 && d.units[t].domain_type == Some(DomainType::DOMAIN_LAND)).take(5).collect();
        assert_eq!(card_units.len(), 5, "units the cards add");
        let units: Vec<_> = card_units.iter().map(|&t| g.player_init_unit(p, t, x, y, None, None)).collect();
        let last = PromotionType::from_usize(d.promotions.len() - 1);
        g.unit_set_has_promotion(units[0], last, true);
        let c = g.player_init_city(p, x, y, true, true);
        let order = |t: UnitType| crate::structs::OrderData { order_type: OrderType::ORDER_TRAIN, data1: t.i(), data2: -1, save: false, empire: false, muster: None };
        let old = |t: UnitType| UnitType::from_usize(t.idx() - 4);
        g.cities[c].order_queue = [order(d.t("UNIT_WARRIOR")), order(old(card_units[0]))].into_iter().collect();
        for version in [102, 108, 109] {
            let h = Game::load(d, &legacy_save(&g, version)).expect("loads");
            for (&u, &t) in units.iter().zip(&card_units) {
                assert_eq!(h.units[u].unit_type, t, "{version}");
            }
            assert!(h.units[units[0]].has_promotion[last]);
            assert!(!h.units[units[0]].has_promotion[d.t::<PromotionType>("PROMOTION_GOBLIN")]);
            assert_eq!(h.players[p].unit_class_count, g.players[p].unit_class_count, "{version}");
            let queue: Vec<i32> = h.cities[c].order_queue.iter().map(|o| o.data1).collect();
            assert_eq!(queue, [d.t::<UnitType>("UNIT_WARRIOR").i(), card_units[0].i()], "{version}");
        }
    }

    #[test]
    fn a_crusade_against_an_event_civilization_does_not_inherit_its_powers_or_techs() {
        let mut g = small_game(5);
        let d = g.d;
        let mut hosts = Vec::new();
        for name in ["CIVILIZATION_BROOD", "CIVILIZATION_SCALED_KINGDOM", "CIVILIZATION_SCORCHED_HOST"] {
            let p = g.crusade_host_slot();
            g.crusade_activate_host_as(p, d.t(name), "Crusade".to_string());
            assert!(g.players[p].alive);
            hosts.push(p);
        }
        let mut h = Game::load(d, &legacy_save(&g, 116)).expect("old crusades");
        for &p in &hosts {
            let team = h.players[p].team;
            assert!(d.techs.keys().all(|t| h.teams[team].has_tech[t] == g.teams[team].has_tech[t]));
        }
        assert!(!h.is_silk_court(hosts[0]));
        let p = hosts[1];
        for name in crate::ffh::cards::armageddon_civs::PYRAMIDS {
            let class = d.buildings[d.t::<BuildingType>(name)].building_class_type.unwrap();
            h.players[p].building_class_count[class] = 1;
        }
        assert!(!h.second_sun(p));
    }

    /// The Palace of the Brood in 116 had one of each of three kinds of mana. Its replacement
    /// supplies Silk and route capacity, even for a Court already on the map.
    #[test]
    fn an_established_court_takes_the_royal_loom_once() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        g.setup.players[p.idx()].civ = Some(d.t("CIVILIZATION_BROOD"));
        let (x, y) = g.map.xy(g.unit_plot(g.players[p].units[0]));
        let c = g.player_init_city(p, x, y, true, true);
        g.city_set_num_real_building(c, d.t("BUILDING_PALACE_BROOD"), 1);
        let silk = d.t::<BonusType>("BONUS_SILK");
        let old_mana = ["BONUS_MANA_NATURE", "BONUS_MANA_DEATH", "BONUS_MANA_SHADOW"].map(|s| d.t::<BonusType>(s));
        for b in old_mana {
            g.city_change_free_bonus(c, b, 1);
        }
        g.city_change_free_bonus(c, silk, -3);
        g.player_change_trade_routes(p, -2);
        g.city_change_extra_trade_routes(c, -2);
        g.city_change_foreign_trade_route_modifier(c, -50);
        let h = Game::load(d, &legacy_save(&g, 116)).expect("old palace");
        assert_eq!(h.cities[c].free_bonus[silk], 3);
        assert!(old_mana.iter().all(|&b| h.cities[c].free_bonus[b] == 0));
        assert_eq!(h.players[p].trade_routes, g.players[p].trade_routes + 2);
        assert_eq!(h.cities[c].extra_trade_routes, g.cities[c].extra_trade_routes + 2);
        assert_eq!(h.cities[c].foreign_trade_route_modifier, g.cities[c].foreign_trade_route_modifier + 50);
        assert!(h.teams[h.players[p].team].has_tech[d.t::<TechType>("TECH_POISONS")]);
        assert_eq!(h.players[p].units, g.players[p].units);
        let bytes = h.save();
        assert_eq!(Game::load(d, &bytes).unwrap().save(), bytes);
    }

    #[test]
    fn an_established_republic_receives_rations_and_gunpowder_once() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        g.setup.players[p.idx()].civ = Some(d.t("CIVILIZATION_SCORCHED_HOST"));
        let (x, y) = g.map.xy(g.unit_plot(g.players[p].units[0]));
        let c = g.player_init_city(p, x, y, true, true);
        g.city_set_num_real_building(c, d.t("BUILDING_PALACE_SCORCHED_HOST"), 1);
        // Recreate the format 116 palace and its cached effects.
        let chaos = d.t::<BonusType>("BONUS_MANA_CHAOS");
        let powder = d.t::<BonusType>("BONUS_GUNPOWDER");
        let food = YieldType::YIELD_FOOD;
        g.city_change_base_yield_rate(c, food, -4);
        g.city_change_free_bonus(c, powder, -2);
        g.city_change_free_bonus(c, chaos, 1);
        let h = Game::load(d, &legacy_save(&g, 116)).expect("old palace");
        assert_eq!(h.cities[c].base_yield_rate[food.idx()], g.cities[c].base_yield_rate[food.idx()] + 4);
        assert_eq!(h.cities[c].free_bonus[powder], 2);
        assert_eq!(h.cities[c].free_bonus[chaos], 0);
        assert_eq!(h.cities[c].free_bonus[d.t::<BonusType>("BONUS_MANA_FIRE")], 2);
        for b in ["BUILDING_NATIONAL_ARMORY", "BUILDING_SIEGE_WORKSHOP"] {
            assert_eq!(h.city_num_active_building(c, d.t(b)), 1);
        }
        let bytes = h.save();
        assert_eq!(Game::load(d, &bytes).unwrap().save(), bytes);
    }

    /// In 116 and 117 these were the last building and unit. Each crossed all three groups of new
    /// entries. Check both typed references and the two raw order numbers from a real save.
    #[test]
    fn formats_116_and_117_keep_the_later_cards_and_their_production_queues() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let (x, y) = g.map.xy(g.unit_plot(g.players[p].units[0]));
        let c = g.player_init_city(p, x, y, true, true);
        let tower = d.t::<BuildingType>("BUILDING_THUNDERHEAD_TOWER");
        let archon = d.t::<UnitType>("UNIT_ARCHON");
        let u = g.player_init_unit(p, archon, x, y, None, None);
        g.cities[c].building_production[tower] = 34;
        g.cities[c].unit_production[archon] = 21;
        let order = |order_type, data1| crate::structs::OrderData { order_type, data1, data2: -1, save: false, empire: false, muster: None };
        g.cities[c].order_queue = [order(OrderType::ORDER_CONSTRUCT, 208), order(OrderType::ORDER_TRAIN, 375)].into_iter().collect();
        for version in [116, 117] {
            let h = Game::load(d, &legacy_save(&g, version)).unwrap();
            assert_eq!(h.num_players(), g.num_players() + if version < 117 { 3 } else { 0 });
            assert_eq!(h.units[u].unit_type, archon);
            assert_eq!(h.cities[c].building_production, g.cities[c].building_production);
            assert_eq!(h.cities[c].unit_production, g.cities[c].unit_production);
            assert_eq!(h.cities[c].order_queue[0].data1, tower.i());
            assert_eq!(h.cities[c].order_queue[1].data1, archon.i());
            assert_eq!(h.players[p].building_class_count, g.players[p].building_class_count);
            assert_eq!(h.players[p].unit_class_count, g.players[p].unit_class_count);
        }
    }

    #[test]
    fn the_armageddon_preview_adds_wild_slots_without_renumbering_its_new_units() {
        let mut g = small_game(5);
        let p = PlayerId(0);
        let (x, y) = g.map.xy(g.unit_plot(g.players[p].units[0]));
        let fusilier = g.d.t::<UnitType>("UNIT_FUSILIER");
        let u = g.player_init_unit(p, fusilier, x, y, None, None);

        // Reproduce the two parts of the preview independently of the reader.
        let mut preview = Writer::new();
        preview.bytes(MAGIC);
        preview.bytes(&117u32.to_le_bytes());
        data_fingerprint_at(g.d, 118).write(&mut preview);
        preview.legacy = 116;
        g.setup.write(&mut preview);
        let mut body = Writer::new();
        body.legacy = 118;
        g.setup.write(&mut body);
        let setup_len = body.buf.len();
        body.buf.clear();
        write_game(&g, &mut body);
        preview.bytes(&body.buf[setup_len..]);

        let h = Game::load(g.d, &preview.into_bytes()).expect("Armageddon preview");
        assert_eq!(h.num_players(), g.num_players() + 3);
        assert_eq!(h.units[u].unit_type, fusilier);
        let bytes = h.save();
        assert_eq!(Game::load(g.d, &bytes).unwrap().save(), bytes);
    }

    #[test]
    fn default_group_names_are_converted_once_from_older_saves() {
        let mut g = small_game(11);
        let p = PlayerId(0);
        let units: Vec<crate::ids::UnitId> = g.players[p].units.iter().copied().filter(|&u| g.unit_army_domain(u) == Some(crate::army::ArmyDomain::Land)).take(1).collect();
        let (x, y) = (g.units[units[0]].x, g.units[units[0]].y);
        let ty = g.units[units[0]].unit_type;
        let armies: Vec<crate::ids::ArmyId> = (0..5)
            .map(|_| {
                let u = g.player_init_unit(p, ty, x, y, None, None);
                g.army_form(p, &[u]).expect("formed")
            })
            .collect();
        for &a in &g.players[p].armies.clone() {
            g.armies[a].name = format!("Host {}", a.0);
        }
        for (&a, name) in armies.iter().zip(["2nd Squad", "3rd Army", "2nd Army", "Red Squad", "4th Army"]) {
            g.armies[a].name = name.to_string();
        }
        g.armies[armies[4]].commissioned = true;
        let names = |g: &Game| armies.iter().map(|&a| g.armies[a].name.clone()).collect::<Vec<_>>();
        let bytes = legacy_save(&g, 97);
        // The number stays where it is free; typed names and an army's stay.
        assert_eq!(names(&Game::load(g.d, &bytes).unwrap()), ["2nd Group", "3rd Group", "1st Group", "Red Squad", "4th Army"]);
        // Group names have been current since 98, even when upgrading individual recruits.
        assert_eq!(names(&Game::load(g.d, &legacy_save(&g, 98)).unwrap()), names(&g));
        assert_eq!(names(&Game::load(g.d, &g.save()).unwrap()), names(&g));
    }

    #[test]
    fn format_95_retires_feudalism_once_and_preserves_other_research() {
        let mut g = small_game(5);
        let d = g.d;
        let old = d.t::<TechType>("TECH_FEUDALISM");
        let honor = d.t::<TechType>("TECH_HONOR");
        let tax = d.t::<TechType>("TECH_TAXATION");
        let patria = d.t::<ImprovementType>("IMPROVEMENT_REMNANTS_OF_PATRIA");
        let prod = YieldType::YIELD_PRODUCTION.idx();
        let owner = PlayerId(0);
        let researcher = PlayerId(1);
        let a = g.players[owner].team;
        let b = g.players[researcher].team;
        let score = g.players[owner].tech_score;
        let assets = g.players[owner].assets;
        let previous = g.teams[a].improvement_yield_change[patria][prod];
        let other = g.teams[b].improvement_yield_change[patria][prod];
        g.teams[a].has_tech[old] = true;
        g.teams[a].research_progress[old] = 1400;
        g.teams[a].permanent_alliance_trading_count = 1;
        g.teams[a].improvement_yield_change[patria][prod] += 2;
        g.players[owner].tech_score += 14;
        g.players[owner].assets += 40;
        g.teams[b].has_tech[honor] = true;
        g.teams[b].has_tech[tax] = true;
        g.teams[b].research_progress[old] = 73;
        g.players[researcher].overflow_research = 3;
        g.players[researcher].research_queue = vec![old, honor];
        g.players[researcher].researching_tech[old] = true;
        g.players[researcher].inspired = vec![old];
        g.players[researcher].inspired_before = vec![old];
        let h = Game::load(d, &legacy_save(&g, 95)).unwrap();
        assert!(!h.teams[a].has_tech[old]);
        assert_eq!((h.players[owner].assets, h.players[owner].tech_score), (assets, score));
        assert_eq!(h.players[owner].overflow_research, g.players[owner].overflow_research);
        assert_eq!(h.teams[a].permanent_alliance_trading_count, 0);
        assert_eq!(h.teams[a].improvement_yield_change[patria][prod], previous);
        assert_eq!(h.teams[b].permanent_alliance_trading_count, 1);
        assert_eq!(h.teams[b].improvement_yield_change[patria][prod], other + 2);
        assert_eq!(h.teams[b].research_progress[old], 0);
        let pl = &h.players[researcher];
        assert_eq!(pl.overflow_research, 76);
        assert_eq!(pl.research_queue, [honor]);
        assert!(!pl.researching_tech[old] && pl.inspired.is_empty() && pl.inspired_before.is_empty());
        let migrated = h.save();
        assert_eq!(Game::load(d, &migrated).unwrap().save(), migrated);
    }

    /// Format 112: an older save's Arcane players get the trait's research, once, and lose just that
    /// with the trait; the others get nothing.
    #[test]
    fn format_111_credits_the_arcane_traits_research_once() {
        let mut g = small_game(5);
        let d = g.d;
        let arcane = d.t::<TraitType>("TRAIT_ARCANE");
        let research = CommerceType::COMMERCE_RESEARCH.idx();
        let (p, other) = (PlayerId(0), PlayerId(1));
        g.player_set_has_trait(other, arcane, false);
        g.player_set_has_trait(p, arcane, false);
        let base = (g.players[p].free_city_commerce[research], g.players[other].free_city_commerce[research]);
        // As the older game had it: the trait, without its research.
        g.players[p].traits[arcane] = true;
        let mut h = Game::load(d, &legacy_save(&g, 111)).unwrap();
        assert_eq!((h.players[p].free_city_commerce[research], h.players[other].free_city_commerce[research]), (base.0 + 2, base.1));
        let migrated = h.save();
        assert_eq!(Game::load(d, &migrated).unwrap().save(), migrated);
        h.player_set_has_trait(p, arcane, false);
        assert_eq!(h.players[p].free_city_commerce[research], base.0);
    }

    /// Format 113: the saved yields of an older save's tiles with mana get the Arcane trait's commerce.
    #[test]
    fn format_112_adds_the_arcane_commerce_of_mana_tiles() {
        let mut g = small_game(5);
        let (d, p) = (g.d, PlayerId(0));
        let arcane = d.t::<TraitType>("TRAIT_ARCANE");
        let commerce = YieldType::YIELD_COMMERCE.idx();
        g.player_set_has_trait(p, arcane, false);
        if g.players[p].cities.is_empty() {
            let u = g.players[p].units[0];
            let (x, y) = (g.units[u].x, g.units[u].y);
            g.player_init_city(p, x, y, true, true);
        }
        let c = g.players[p].cities[0];
        let q = (1..9).filter_map(|i| g.city_index_plot(c, i)).find(|&q| g.map.plots[q].owner == Some(p) && !g.plot_is_water(q) && !g.plot_is_peak(q)).expect("a land tile");
        g.plot_set_bonus_type(q, Some(d.t::<BonusType>("BONUS_MANA_AIR")));
        // As the older game had it: the trait, without its commerce.
        g.players[p].traits[arcane] = true;
        let h = Game::load(d, &legacy_save(&g, 112)).unwrap();
        let before = g.map.plots[q].yields[commerce];
        g.players[p].traits[arcane] = false;
        g.player_set_has_trait(p, arcane, true);
        assert!(g.map.plots[q].yields[commerce] >= before + 4);
        assert_eq!(h.map.plots[q].yields[commerce], g.map.plots[q].yields[commerce]);
        let migrated = h.save();
        assert_eq!(Game::load(d, &migrated).unwrap().save(), migrated);
    }

    /// Format 107 took The Draw out of the projects and added the Endless Winter's victory.
    #[test]
    fn format_106_loses_the_draw_and_gains_the_endless_winter() {
        let mut g = small_game(5);
        let d = g.d;
        let (stir, ascension) = (d.t::<ProjectType>("PROJECT_STIR_FROM_SLUMBER"), d.t::<ProjectType>("PROJECT_ASCENSION"));
        let last = ProjectType::from_usize(d.projects.len() - 1);
        assert_eq!(ascension.idx(), PROJECT_GONE_107.0, "the ritual after The Draw took its number");
        let p = PlayerId(0);
        let (x, y) = {
            let u = g.players[p].units[0];
            (g.units[u].x, g.units[u].y)
        };
        let c = g.player_init_city(p, x, y, true, true);
        let t = g.players[p].team;
        for (i, pr) in [stir, ascension, last].into_iter().enumerate() {
            g.cities[c].project_production[pr] = 10 + i as i32;
            g.teams[t].project_count[pr] = 1;
            g.project_created_count[pr] = 1;
        }
        g.players[p].world_ritual_pending = Some(last);
        // The Draw's order has its old number in an old save: here, the projects' orders as they were.
        let order = |old: usize| crate::structs::OrderData { order_type: OrderType::ORDER_CREATE, data1: old as i32, data2: -1, save: false, empire: false, muster: None };
        let now = g.cities[c].order_queue.clone();
        let last_then = io::type_index_before::<ProjectType>(last.idx(), |_| true) + 1;
        g.cities[c].order_queue = [stir.idx(), PROJECT_GONE_107.0, ascension.idx() + 1, last_then].map(order).to_vec();
        for version in [95, 102, 103, 105, 106] {
            let h = Game::load(d, &legacy_save(&g, version)).unwrap();
            assert_eq!(h.cities[c].project_production, g.cities[c].project_production, "{version}");
            assert_eq!(h.teams[t].project_count, g.teams[t].project_count);
            assert_eq!(h.project_created_count, g.project_created_count);
            assert_eq!(h.players[p].world_ritual_pending, Some(last));
            assert_eq!(h.cities[c].order_queue.iter().map(|o| o.data1).collect::<Vec<_>>(), [stir, ascension, last].map(|pr| pr.i()));
            assert_eq!(h.setup.victories, g.setup.victories);
            assert_eq!(h.teams[t].victory_countdown, g.teams[t].victory_countdown);
            assert!(h.armageddon.winter.is_none());
        }
        // A current save keeps its winter, and its orders as they are.
        g.cities[c].order_queue = now;
        g.ev_project_built(c, ascension);
        let h = Game::load(d, &g.save()).unwrap();
        assert!(h.winter().is_some() && h.armageddon == g.armageddon);
        assert_eq!(h.save(), g.save());
    }

    /// Format 137 added the Raising of Carcosa before the cards' rituals, and what a corrupted seal and
    /// a raised Carcosa leave.
    #[test]
    fn an_older_save_has_no_raising_of_carcosa() {
        let mut g = small_game(5);
        let d = g.d;
        let raising = d.t::<ProjectType>(crate::armageddon::CARCOSA_RITUAL);
        assert_eq!(raising.idx(), PROJECT_ADDED_137);
        let card = d.t::<ProjectType>("PROJECT_PILLAR_OF_DAWN");
        assert!(card.idx() > raising.idx());
        let p = PlayerId(0);
        let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let c = g.player_init_city(p, x, y, true, true);
        g.cities[c].project_production[card] = 7;
        g.players[p].world_ritual_pending = Some(card);
        let order = |data1| crate::structs::OrderData { order_type: OrderType::ORDER_CREATE, data1, data2: -1, save: false, empire: false, muster: None };
        g.cities[c].order_queue = vec![order(card.i() - 1)];
        g.doom.slots[0].corrupted = true;
        g.armageddon.carcosa_raised = true;
        for version in [107, 121, 135, 136] {
            let h = Game::load(d, &legacy_save(&g, version)).unwrap();
            assert_eq!((h.cities[c].project_production[card], h.cities[c].project_production[raising]), (7, 0), "{version}");
            assert_eq!(h.players[p].world_ritual_pending, Some(card));
            assert_eq!(h.cities[c].order_queue[0].data1, card.i());
            assert!(!h.doom.slots[0].corrupted && !h.armageddon.carcosa_raised);
        }
        let h = Game::load(d, &g.save()).unwrap();
        assert!(h.doom.slots[0].corrupted && h.armageddon.carcosa_raised);
        assert_eq!(h.save(), g.save());
    }

    /// Format 140 added what a seal restored by a follower of the Order leaves.
    #[test]
    fn an_older_save_has_no_prophecies() {
        let mut g = small_game(5);
        g.doom.slots[0].prophesied = true;
        g.doom.slain = vec![(g.players[PlayerId(0)].units[0], PlayerId(1))];
        let h = Game::load(g.d, &legacy_save(&g, 139)).unwrap();
        assert!(!h.doom.slots[0].prophesied && h.doom.slain.is_empty());
        let h = Game::load(g.d, &g.save()).unwrap();
        assert!(h.doom == g.doom && h.save() == g.save());
    }

    /// Before format 121 the Illians' fighters had no promotion of their own and an Adventurer no Mettle;
    /// the Amurites' casters gave no research.
    #[test]
    fn an_older_save_takes_the_civilizations_gifts() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let (mettle, wrath) = (d.t::<PromotionType>("PROMOTION_METTLE"), d.t::<PromotionType>("PROMOTION_WINTERS_WRATH"));
        assert_eq!((mettle.idx(), wrath.idx()), (402, 403));
        g.setup.players[p.idx()].civ = Some(d.t("CIVILIZATION_ILLIANS"));
        let u = g.player_init_unit(p, d.t("UNIT_AXEMAN"), x, y, None, None);
        let hero = g.player_init_unit(p, d.t("UNIT_ADVENTURER"), x, y, None, None);
        g.unit_set_has_promotion(u, wrath, false);
        g.unit_set_has_promotion(hero, mettle, false);
        let h = Game::load(d, &legacy_save(&g, 120)).unwrap();
        assert!(h.units[u].has_promotion[wrath] && h.units[hero].has_promotion[mettle]);
        assert_eq!(Game::load(d, &h.save()).unwrap().save(), h.save());
        // Research: the rate as a save without the casters' share has it.
        g.setup.players[p.idx()].civ = Some(d.t("CIVILIZATION_AMURITES"));
        let c = g.player_init_city(p, x, y, true, true);
        g.player_init_unit(p, d.t("UNIT_ADEPT"), x, y, None, None);
        let rate = g.cities[c].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()];
        g.cities[c].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 0;
        let h = Game::load(d, &legacy_save(&g, 120)).unwrap();
        assert!(g.city_caster_research(c) > 0);
        assert_eq!(h.cities[c].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()], rate);
    }

    /// Gives unit `u` the growth of its career it held before format 134 (the reverse of
    /// [`Game::regrow_careers_before_134`]).
    fn hold_old_growth(g: &mut Game, u: crate::ids::UnitId) {
        let Some(info) = g.unit_career(u).primary.map(|p| &g.d.promotions[p]) else { return };
        let Some(old) = growth_before_134(info) else { return };
        let levels = g.units[u].level - 1;
        for (s, each) in GROWN_BEFORE_134.into_iter().zip(old) {
            let i = s.idx();
            let at_once = if matches!(s, StatType::Defense | StatType::MagicDefense) { info.stat_changes[i].percent } else { 0 };
            g.units[u].stat_pct[i] -= at_once + (info.growth[i].percent - each) * levels;
        }
    }

    /// Formats 109 and 111 added the roles: an older save's promotions keep their meaning, and its units take
    /// their role in place of the archetype they had chosen.
    #[test]
    fn format_108_units_take_their_fixed_roles() {
        let mut g = small_game(5);
        let d = g.d;
        for (i, p) in d.promotions.keys().enumerate() {
            assert_eq!(d.type_name(p).starts_with("PROMOTION_ROLE_"), ((336..357).contains(&i) || (358..402).contains(&i)), "{}", d.type_name(p));
        }
        let p = PlayerId(0);
        let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let u = g.player_init_unit(p, d.t("UNIT_MINOTAUR"), x, y, None, None);
        let warrior = g.player_init_unit(p, d.t("UNIT_WARRIOR"), x, y, None, None);
        g.unit_set_level(u, 4);
        let engine = g.player_init_unit(p, d.t("UNIT_CATAPULT"), x, y, None, None);
        g.unit_set_level(engine, 2);
        let bulwark = d.t::<PromotionType>("PROMOTION_ARCHETYPE_BULWARK");
        g.unit_set_has_promotion(engine, bulwark, true);
        let hero = g.player_init_unit(p, d.t("UNIT_HYBOREM"), x, y, None, None);
        let taker = d.t::<PromotionType>("PROMOTION_ROLE_SOUL_TAKER");
        g.unit_set_has_promotion(hero, taker, false);
        g.unit_set_has_promotion(hero, d.t("PROMOTION_ARCHETYPE_PIKEMAN"), true);
        let now = (g.units[u].stat_pct, g.units[u].stat_flat);
        let (role, duelist) = (d.t::<PromotionType>("PROMOTION_ROLE_GORER"), d.t::<PromotionType>("PROMOTION_ARCHETYPE_DUELIST"));
        let card = PromotionType::from_usize(d.promotions.len() - 1);
        g.units[warrior].has_promotion[card] = true;
        g.units[warrior].aura_promotions = vec![card];
        g.unit_set_has_promotion(u, role, false);
        g.unit_set_has_promotion(u, duelist, true);
        let today = g.units[u].stat_pct;
        hold_old_growth(&mut g, u);
        for version in [102, 106, 108] {
            let h = Game::load(d, &legacy_save(&g, version)).unwrap();
            assert_eq!(h.unit_career(u).primary, Some(role), "{version}");
            assert_eq!(h.unit_career(hero).primary, Some(taker), "{version}");
            assert!(!h.units[u].has_promotion[duelist]);
            assert!(!h.units[engine].has_promotion[bulwark] && h.units[engine].promotion_ready, "an engine chooses again");
            assert_eq!((h.units[u].stat_pct, h.units[u].stat_flat), now);
            assert!(h.units[warrior].has_promotion[card] && h.units[warrior].aura_promotions == [card]);
            assert_eq!(Game::load(d, &h.save()).unwrap().save(), h.save());
        }
        // Saves of 109 and 110 have the first roles and lack the rest.
        g.units[u].stat_pct = today;
        g.unit_set_has_promotion(u, duelist, false);
        g.unit_set_has_promotion(u, role, true);
        hold_old_growth(&mut g, u);
        for version in [109, 110] {
            let h = Game::load(d, &legacy_save(&g, version)).unwrap();
            assert_eq!((h.unit_career(u).primary, h.unit_career(hero).primary), (Some(role), Some(taker)));
            assert!(h.units[warrior].has_promotion[card] && h.units[warrior].aura_promotions == [card]);
            assert_eq!((h.units[u].stat_pct, h.units[u].stat_flat), now);
        }
    }

    #[test]
    fn bad_input_is_rejected() {
        let g = small_game(6);
        let d = g.d;
        let bytes = g.save();
        assert_eq!(Game::load(d, b"nope").err(), Some(LoadError::NotASave));
        let mut v = bytes.clone();
        let future = FORMAT_VERSION + 1;
        v[8..12].copy_from_slice(&future.to_le_bytes());
        assert_eq!(Game::load(d, &v).err(), Some(LoadError::UnsupportedVersion { found: future, supported: FORMAT_VERSION }));
        assert_eq!(Game::load(d, &bytes[..bytes.len() - 1]).err(), Some(LoadError::Truncated));
        let mut v = bytes.clone();
        v.push(0);
        assert_eq!(Game::load(d, &v).err(), Some(LoadError::TrailingData(1)));
        // Every truncation fails cleanly (no panic).
        for n in (0..bytes.len()).step_by(997) {
            assert!(Game::load(d, &bytes[..n]).is_err());
        }
    }

    #[test]
    fn a_save_from_before_the_slower_clock_takes_the_new_turn_limit() {
        let mut g = small_game(6);
        let load_as = |g: &Game, version: u32| {
            Game::load(g.d, &legacy_save(g, version)).expect("loads").max_turns()
        };
        // Quick's old limit: a clock of 201 turns and a timer of 67.
        assert_eq!(g.d.game_speeds[g.game_speed_type()].victory_delay_percent, 67);
        g.setup.max_turns = 268;
        assert_eq!(load_as(&g, 99), g.armageddon_turn_limit());
        assert_eq!(load_as(&g, FORMAT_VERSION), 268);
        // A limit the player chose.
        g.setup.max_turns = 150;
        assert_eq!(load_as(&g, 99), 150);
    }

    /// A Vampire, a dead one and a train order on `UNITAI_FEASTING` are attackers once loaded, with
    /// their counters, and the units keep their group (the entity audit, F1801).
    #[test]
    fn a_load_makes_feasting_vampires_attackers() {
        let mut g = small_game(7);
        let d = g.d;
        let p = PlayerId(0);
        let (old, new) = (UnitAIType::UNITAI_FEASTING, UnitAIType::UNITAI_ATTACK);
        let vampire = d.t::<UnitType>("UNIT_VAMPIRE");
        let at = g
            .map
            .plot_ids()
            .find(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].owner.is_none())
            .expect("an empty land plot");
        let (x, y) = g.map.xy(at);
        let city = g.player_init_city(p, x, y, true, true);
        let [a, b, dead] = [0; 3].map(|_| g.player_init_unit(p, vampire, x, y, Some(old), None));
        let group = g.units[a].group;
        g.unit_join_group(b, group, true);
        assert_eq!(g.units[b].group, group);
        g.unit_kill(dead, false, None);
        g.players[p].fallen.clear();
        let died = g.game_turn();
        g.players[p].fallen.push(crate::unit::fallen::FallenUnit {
            id: dead,
            unit_type: vampire,
            name: String::new(),
            sex: crate::unit::UnitSex::Unspecified,
            ai_type: Some(old),
            experience: 0,
            level: 1,
            promotions: Vec::new(),
            religion: None,
            wounds: 0,
            died,
            returns: -1,
        });
        g.city_push_order(city, OrderType::ORDER_TRAIN, vampire.i(), old.i(), false, false, true, true);
        let area = g.city_area(city);
        // Units and orders of a role: the player's counters, then the area's.
        let counts = |g: &Game, ai: UnitAIType| {
            let (pl, ar) = (&g.players[p], &g.map.areas[area]);
            [pl.ai_num_ai_units[ai], pl.ai_num_train_ai_units[ai], ar.num_ai_units[p][ai], ar.num_train_ai_units[p][ai]]
        };
        assert_eq!(counts(&g, old), [2, 1, 2, 1]);
        let before = counts(&g, new);
        // (Format 101 is older than the end of the role.)
        for version in [99, 100, 101] {
            let h = Game::load(d, &legacy_save(&g, version)).expect("loads");
            for u in [a, b] {
                assert_eq!(h.units[u].ai_type, Some(new), "{version}");
                assert_eq!(h.units[u].group, group, "{version}");
            }
            assert_eq!(h.players[p].fallen[0].ai_type, Some(new), "{version}");
            assert_eq!(h.city_num_train_unit_ai(city, old), 0, "{version}");
            assert_eq!(counts(&h, old), [0; 4], "{version}");
            assert_eq!(counts(&h, new), [before[0] + 2, before[1] + 1, before[2] + 2, before[3] + 1], "{version}");
        }
    }

    #[test]
    fn old_saves_take_the_new_growth_of_their_archetypes() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let at = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let u = g.player_init_unit(p, d.t("UNIT_WARRIOR"), at.0, at.1, None, None);
        let mage = g.player_init_unit(p, d.t("UNIT_MAGE"), at.0, at.1, None, None);
        let bare = (g.units[u].stat_flat, g.units[u].stat_pct);
        let duelist = d.t::<PromotionType>("PROMOTION_ARCHETYPE_DUELIST");
        g.unit_set_level(u, 5);
        g.unit_set_has_promotion(u, duelist, true);
        g.unit_set_has_promotion(mage, d.t("PROMOTION_PRIMARY_ICE"), true);
        let new = (g.units[u].stat_flat, g.units[u].stat_pct);
        let ice = g.units[mage].stat_pct;
        // What a Duelist of level 5 held in format 101: +15 evasion, then 2 a level, and 8% defense.
        // (Its other stats grew as in format 133.)
        hold_old_growth(&mut g, u);
        hold_old_growth(&mut g, mage);
        g.units[u].stat_flat[StatType::Evasion.idx()] = bare.0[StatType::Evasion.idx()] + 15 + 4 * 2;
        g.units[u].stat_pct[StatType::Defense.idx()] = bare.1[StatType::Defense.idx()] + 4 * 8;
        let mut g = Game::load(d, &legacy_save(&g, 101)).unwrap();
        assert_eq!((g.units[u].stat_flat, g.units[u].stat_pct), new);
        assert_eq!(g.units[mage].stat_pct, ice);
        g.unit_set_has_promotion(u, duelist, false);
        assert_eq!((g.units[u].stat_flat, g.units[u].stat_pct), bare);
    }

    /// A career's growth of format 133 becomes today's, and a battle report's numbers the new scale.
    #[test]
    fn saves_from_before_attack_less_defense_load() {
        use crate::engagement::formation::GroundRule;
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let at = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let careers = [("UNIT_WARRIOR", "PROMOTION_ARCHETYPE_BULWARK"), ("UNIT_WARRIOR", "PROMOTION_ARCHETYPE_BERSERKER"), ("UNIT_MAGE", "PROMOTION_PRIMARY_ICE")];
        let units = careers.map(|(t, career)| {
            let u = g.player_init_unit(p, d.t(t), at.0, at.1, None, None);
            let bare = (g.units[u].stat_flat, g.units[u].stat_pct);
            g.unit_set_level(u, 5);
            g.unit_set_has_promotion(u, d.t(career), true);
            (u, d.t::<PromotionType>(career), bare)
        });
        let new = units.map(|(u, ..)| (g.units[u].stat_flat, g.units[u].stat_pct));
        // What four levels of each gave in format 133: HP, attack, defense, magic, magic defense.
        for ((u, _, bare), old) in units.into_iter().zip([[6, 8, 17, 6, 9], [12, 18, 7, 6, 6], [7, 8, 9, 14, 11]]) {
            for (s, each) in GROWN_BEFORE_134.into_iter().zip(old) {
                g.units[u].stat_pct[s.idx()] = bare.1[s.idx()] + 4 * each;
            }
        }
        for version in [132, 133] {
            let mut loaded = Game::load(d, &legacy_save(&g, version)).unwrap();
            for ((u, career, bare), new) in units.into_iter().zip(new.clone()) {
                assert_eq!((loaded.units[u].stat_flat, loaded.units[u].stat_pct), new);
                loaded.unit_set_has_promotion(u, career, false);
                assert_eq!((loaded.units[u].stat_flat, loaded.units[u].stat_pct), bare);
            }
        }
        // Every career of today's data that grows has its old growth in the table.
        for info in d.promotions.iter().filter(|i| i.training.is_some_and(|t| t.primary().is_some()) && i.growth.iter().any(|c| c.percent != 0)) {
            assert!(growth_before_134(info).is_some(), "{}", info.base.type_);
        }
        assert_eq!([75, 125, 150, 120].map(points_of_percent), [-5, 5, 10, 4]);
        let mut rule = GroundRule::HillsAttacker { attack: 75 };
        rescale_old_rule(&mut rule);
        assert_eq!(rule, GroundRule::HillsAttacker { attack: -5 });
    }

    /// A vampire of format 124 held +10% attack and defense and no weakness to holy damage.
    #[test]
    fn saves_from_before_the_weaker_vampires_load() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let at = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let [vampire, warrior] = ["UNIT_VAMPIRE", "UNIT_WARRIOR"].map(|t| g.player_init_unit(p, d.t(t), at.0, at.1, None, None));
        let held = |g: &Game| {
            let unit = |u: crate::ids::UnitId| (g.units[u].stat_pct, g.units[u].extra_combat_percent, g.unit_get_damage_type_resist(u, DamageType::DAMAGE_HOLY));
            (unit(vampire), unit(warrior), g.players[p].power)
        };
        let now = held(&g);
        assert_eq!((now.0.2, now.1.2), (-50, 0));
        let mut old = [ffh_data::StatChange::default(); StatType::NUM];
        old[StatType::Attack.idx()].percent = 10;
        old[StatType::Defense.idx()].percent = 10;
        g.unit_apply_stat_changes(vampire, &old, 1);
        g.unit_change_damage_type_resist(vampire, DamageType::DAMAGE_HOLY, 50);
        assert!(g.players[p].power > now.2);
        for version in [121, 124] {
            assert_eq!(held(&Game::load(d, &legacy_save(&g, version)).unwrap()), now, "{version}");
        }
    }

    /// A Guardsman before format 129 was a duel's better defender, and the Bannor's archers were Guardsmen.
    #[test]
    fn saves_from_before_the_bodyguard_load() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let guardsman = d.t::<PromotionType>("PROMOTION_GUARDSMAN");
        let at = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let units = ["UNIT_WARRIOR", "UNIT_ARCHER"].map(|t| g.player_init_unit(p, d.t(t), at.0, at.1, None, None));
        for u in units {
            g.unit_set_has_promotion(u, guardsman, true);
            g.unit_change_better_defender_than_percent(u, 100);
            g.unit_change_target_weakest_unit_counter(u, 1);
        }
        for version in [127, 128] {
            let g = Game::load(d, &legacy_save(&g, version)).unwrap();
            assert_eq!(units.map(|u| (g.units[u].has_promotion[guardsman], g.unit_engage_bodyguard(u))), [(true, true), (false, false)]);
            assert_eq!(units.map(|u| (g.units[u].better_defender_than_percent, g.units[u].target_weakest_unit_counter)), [(100, 0); 2]);
        }
    }

    /// The three spells and the promotion that went with Hidden Nationality: a save of format 102
    /// loads, its spells the same spells, and only the types that start with Ambush have it.
    /// An older save's player holds the old effects of its Economy civic: the load leaves it as one
    /// that adopted the civic today.
    #[test]
    fn saves_from_before_the_new_economy_civics_load() {
        let d = ffh_data::global();
        let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
        let gold = CommerceType::COMMERCE_GOLD.idx();
        for name in ["CIVIC_AGRARIANISM", "CIVIC_CONQUEST", "CIVIC_FOREIGN_TRADE", "CIVIC_MERCANTILISM"] {
            let mut g = small_game(5);
            let p = PlayerId(0);
            let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
            let c = g.player_init_city(p, x, y, true, true);
            let civic = d.t::<CivicType>(name);
            g.player_set_civics(p, d.civics[civic].civic_option_type.unwrap(), Some(civic));
            g.cities[c].food = 10;
            let market = d.civ_building(g.player_get_civilization_type(p).unwrap(), d.t("BUILDINGCLASS_MARKET")).unwrap();
            let held = |g: &Game| {
                let pl = &g.players[p];
                (pl.extra_health, pl.improvement_yield_change[farm], pl.commerce_rate_modifier[gold], pl.military_production_modifier, pl.extra_building_happiness[market], g.cities[c].food)
            };
            let now = held(&g);
            assert_eq!(held(&Game::load(d, &g.save()).unwrap()), now, "{name}: a save of today keeps its effects");
            let mut old = g.scratch_copy();
            let pl = &mut old.players[p];
            match name {
                "CIVIC_AGRARIANISM" => {
                    pl.extra_health += 1;
                    pl.improvement_yield_change[farm] = [1, -1, 0];
                    old.cities[c].food = 10 * old.player_growth_threshold_before_civics(p, old.cities[c].population) / old.city_growth_threshold(c);
                }
                "CIVIC_CONQUEST" => pl.military_production_modifier -= 25,
                "CIVIC_FOREIGN_TRADE" => pl.commerce_rate_modifier[gold] -= 10,
                _ => {
                    pl.commerce_rate_modifier[gold] += 20;
                    pl.extra_building_happiness[market] += 1;
                }
            }
            let h = Game::load(d, &legacy_save(&old, 125)).unwrap();
            let after = held(&h);
            assert!((after.5 - now.5).abs() <= 1, "{name}: {} {}", after.5, now.5);
            assert_eq!((after.0, after.1, after.2, after.3, after.4), (now.0, now.1, now.2, now.3, now.4), "{name}");
            assert_eq!(Game::load(d, &h.save()).unwrap().save(), h.save());
        }
    }

    /// The same for the governments of format 131: what Magocracy, Republic and Theocracy held.
    #[test]
    fn saves_from_before_the_new_governments_load() {
        let d = ffh_data::global();
        let research = CommerceType::COMMERCE_RESEARCH.idx();
        for name in ["CIVIC_MAGOCRACY", "CIVIC_REPUBLIC", "CIVIC_THEOCRACY"] {
            let mut g = small_game(5);
            let p = PlayerId(0);
            let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
            let c = g.player_init_city(p, x, y, true, true);
            g.city_set_num_real_building(c, d.t("BUILDING_MAGE_GUILD"), 1);
            g.player_set_civics(p, d.t("CIVICOPTION_GOVERNMENT"), Some(d.t(name)));
            let held = |g: &Game| (g.players[p].commerce_rate_modifier, g.cities[c].building_commerce, g.cities[c].commerce_rate, g.players[p].commerce_rate);
            let now = held(&g);
            assert_eq!(held(&Game::load(d, &g.save()).unwrap()), now, "{name}: a save of today keeps its effects");
            let mut old = g.scratch_copy();
            if name == "CIVIC_MAGOCRACY" {
                assert_eq!(now.1[research], 5);
                old.players[p].commerce_rate_modifier[research] += 10;
                old.cities[c].building_commerce[research] -= 5;
            }
            old.cities[c].commerce_rate[research] += 100;
            old.players[p].commerce_rate[research] += 100;
            let h = Game::load(d, &legacy_save(&old, 131)).unwrap();
            assert_eq!(held(&h), now, "{name}");
            assert_eq!(Game::load(d, &h.save()).unwrap().save(), h.save());
        }
    }

    /// The same for the Cultural Values of format 134.
    #[test]
    fn saves_from_before_the_new_cultural_values_load() {
        let d = ffh_data::global();
        let (gold, research) = (CommerceType::COMMERCE_GOLD, CommerceType::COMMERCE_RESEARCH.idx());
        for name in ["CIVIC_LIBERTY", "CIVIC_SCHOLARSHIP", "CIVIC_PACIFISM", "CIVIC_CONSUMPTION"] {
            let mut g = small_game(5);
            let p = PlayerId(0);
            let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
            let c = g.player_init_city(p, x, y, true, true);
            g.city_change_num_bonuses(c, d.t("BONUS_SILK"), 1);
            let civic = d.t::<CivicType>(name);
            g.player_set_civics(p, d.t("CIVICOPTION_CULTURAL_VALUES"), Some(civic));
            g.city_update_commerces(c);
            let held = |g: &Game| {
                let (pl, city) = (&g.players[p], &g.cities[c]);
                (
                    (pl.commerce_rate_modifier, pl.specialist_extra_commerce, pl.free_specialist, pl.distance_maintenance_modifier, pl.num_cities_maintenance_modifier),
                    (city.free_specialist_count.clone(), city.base_great_people_rate, city.great_people_unit_rate.clone(), city.specialist_commerce, city.num_great_people),
                    (city.commerce_rate[gold.idx()], pl.commerce_rate[gold.idx()]),
                )
            };
            let now = held(&g);
            assert_eq!(held(&Game::load(d, &g.save()).unwrap()), now, "{name}: a save of today keeps its effects");
            let mut old = g.scratch_copy();
            old.city_process_civic(c, civic, -1);
            match name {
                "CIVIC_LIBERTY" => old.players[p].free_specialist += 1,
                "CIVIC_SCHOLARSHIP" => old.players[p].specialist_extra_commerce[research] -= 1,
                "CIVIC_CONSUMPTION" => {
                    old.players[p].commerce_rate_modifier[gold.idx()] += 20;
                    old.cities[c].commerce_rate[gold.idx()] -= 50;
                    old.players[p].commerce_rate[gold.idx()] -= 50;
                }
                _ => assert_eq!(old.cities[c].base_great_people_rate, now.1 .1 - 2),
            }
            assert_ne!(held(&old), now);
            let h = Game::load(d, &legacy_save(&old, 134)).unwrap();
            assert_eq!(held(&h), now, "{name}");
            assert_eq!(Game::load(d, &h.save()).unwrap().save(), h.save());
        }
    }

    /// The same for the Social Order of formats 134 (happiness alone) and 135 (cheaper cities).
    #[test]
    fn saves_from_before_the_courts_of_social_order_load() {
        let d = ffh_data::global();
        let civic = d.t::<CivicType>("CIVIC_SOCIAL_ORDER");
        for (version, cheaper) in [(134, 0), (135, 25)] {
            let mut g = small_game(5);
            let p = PlayerId(0);
            let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
            let c = g.player_init_city(p, x, y, true, true);
            g.city_set_num_real_building(c, d.t("BUILDING_COURTHOUSE"), 1);
            g.player_set_civics(p, d.t("CIVICOPTION_CULTURAL_VALUES"), Some(civic));
            g.city_update_commerces(c);
            let held = |g: &Game| {
                let (pl, city) = (&g.players[p], &g.cities[c]);
                ((pl.city_defense_modifier, pl.distance_maintenance_modifier, pl.num_cities_maintenance_modifier), (city.base_yield_rate, city.building_commerce, city.commerce_rate), pl.commerce_rate)
            };
            let now = held(&g);
            assert_eq!(held(&Game::load(d, &g.save()).unwrap()), now, "a save of today keeps its effects");
            let mut old = g.scratch_copy();
            old.players[p].city_defense_modifier -= 50;
            old.players[p].distance_maintenance_modifier -= cheaper;
            old.players[p].num_cities_maintenance_modifier -= cheaper;
            old.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, -3);
            assert_ne!(held(&old), now);
            let h = Game::load(d, &legacy_save(&old, version)).unwrap();
            assert_eq!(held(&h), now, "format {version}");
            assert_eq!(Game::load(d, &h.save()).unwrap().save(), h.save());
        }
    }

    /// The same for the Labor civics of format 126.
    #[test]
    fn saves_from_before_the_new_labor_civics_load() {
        let d = ffh_data::global();
        let (farm, mine) = (d.t::<ImprovementType>("IMPROVEMENT_FARM"), d.t::<ImprovementType>("IMPROVEMENT_MINE"));
        let sage = d.t::<SpecialistType>("SPECIALIST_SCIENTIST");
        for name in ["CIVIC_ARETE", "CIVIC_CASTE_SYSTEM", "CIVIC_GUILDS"] {
            let mut g = small_game(5);
            let p = PlayerId(0);
            let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
            let c = g.player_init_city(p, x, y, true, true);
            g.city_set_num_real_building(c, d.t("BUILDING_MARKET"), 1);
            let civic = d.t::<CivicType>(name);
            g.player_set_civics(p, d.civics[civic].civic_option_type.unwrap(), Some(civic));
            let held = |g: &Game| {
                let pl = &g.players[p];
                (
                    (pl.improvement_yield_change[farm], pl.improvement_yield_change[mine], pl.great_people_rate_modifier, pl.largest_city_happiness),
                    (pl.specialist_extra_commerce, pl.specialist_valid_count[sage], pl.military_production_modifier),
                    (g.cities[c].base_yield_rate, g.cities[c].building_commerce),
                )
            };
            let now = held(&g);
            assert_eq!(held(&Game::load(d, &g.save()).unwrap()), now, "{name}: a save of today keeps its effects");
            let mut old = g.scratch_copy();
            let pl = &mut old.players[p];
            match name {
                "CIVIC_ARETE" => pl.improvement_yield_change[mine][1] = 1,
                "CIVIC_CASTE_SYSTEM" => {
                    pl.improvement_yield_change[farm][1] = 0;
                    pl.great_people_rate_modifier += 50;
                    pl.largest_city_happiness -= 1;
                    pl.specialist_extra_commerce[CommerceType::COMMERCE_RESEARCH.idx()] += 1;
                    pl.specialist_extra_commerce[CommerceType::COMMERCE_CULTURE.idx()] += 2;
                }
                _ => {
                    for s in ["SPECIALIST_ARTIST", "SPECIALIST_ENGINEER", "SPECIALIST_MERCHANT", "SPECIALIST_SCIENTIST"] {
                        pl.specialist_valid_count[d.t::<SpecialistType>(s)] += 1;
                    }
                    pl.military_production_modifier += 15;
                    old.cities[c].base_yield_rate[1] -= 2;
                    old.cities[c].building_commerce[0] -= 2;
                }
            }
            let h = Game::load(d, &legacy_save(&old, 126)).unwrap();
            assert_eq!(held(&h), now, "{name}");
            assert_eq!(Game::load(d, &h.save()).unwrap().save(), h.save());
        }
    }

    /// Format 128 ended civic upkeep; Organized leaders of older saves pay less for their cities.
    #[test]
    fn saves_from_before_the_end_of_civic_upkeep_load() {
        let mut g = small_game(5);
        let (d, p) = (g.d, PlayerId(0));
        let organized = d.t::<TraitType>("TRAIT_ORGANIZED");
        g.player_set_has_trait(p, organized, true);
        let now = |g: &Game| (g.players[p].distance_maintenance_modifier, g.players[p].num_cities_maintenance_modifier);
        let was = now(&g);
        assert_eq!(now(&Game::load(d, &g.save()).unwrap()), was);
        for version in [126, 127] {
            let h = Game::load(d, &legacy_save(&g, version)).unwrap();
            assert_eq!(now(&h), was, "{version}");
        }
        g.player_set_has_trait(p, organized, false);
        assert_eq!(now(&g), (was.0 + 25, was.1 + 25));
    }

    /// Before format 130 Willing Hands needed no civic: a city whose owner can never run Slavery gets
    /// another choice.
    #[test]
    fn an_older_save_takes_back_a_useless_rush_perk() {
        use crate::city::specialties::POP_RUSH;
        let mut g = small_game(5);
        let (d, p) = (g.d, PlayerId(0));
        let u = g.players[p].units[0];
        let (x, y) = (g.units[u].x, g.units[u].y);
        let c = g.player_init_city(p, x, y, true, true);
        g.cities[c].specialty = Some(POP_RUSH);
        for (alignment, kept) in [("ALIGNMENT_GOOD", None), ("ALIGNMENT_EVIL", Some(POP_RUSH))] {
            g.players[p].alignment = Some(d.t(alignment));
            assert_eq!(Game::load(d, &legacy_save(&g, 129)).unwrap().cities[c].specialty, kept, "{alignment}");
            assert_eq!(Game::load(d, &g.save()).unwrap().cities[c].specialty, Some(POP_RUSH));
        }
    }

    #[test]
    fn saves_from_before_the_end_of_hidden_nationality_load() {
        let mut g = small_game(5);
        let d = g.d;
        let p = PlayerId(0);
        let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
        let ambush = d.t::<PromotionType>("PROMOTION_AMBUSH");
        let invisible = d.t::<PromotionType>("PROMOTION_INVISIBLE");
        let mut unit = |t: &str| g.player_init_unit(p, d.t(t), x, y, None, None);
        let (warrior, watch, shadow, rider) = (unit("UNIT_WARRIOR"), unit("UNIT_NIGHTWATCH"), unit("UNIT_SHADOW"), unit("UNIT_SHADOWRIDER"));
        // What they held in format 102: Hidden Nationality in Ambush's place, and the Shadow's veil.
        g.units[warrior].has_promotion[ambush] = true;
        g.units[watch].has_promotion[ambush] = true;
        g.units[shadow].has_promotion[ambush] = false;
        g.unit_set_has_promotion(shadow, invisible, true);
        // A spell from each side of the three.
        let spells: Vec<SpellType> = [0, 52, 53, 54, 133, 134, 164, 165, 166, d.spells.len() - 1].into_iter().map(SpellType::from_usize).collect();
        g.players[p].once_spells = spells.clone();
        g.players[p].ambush_until = crate::player::AmbushUntil(7);
        let h = Game::load(d, &legacy_save(&g, 102)).unwrap();
        assert_eq!([warrior, watch, shadow, rider].map(|u| h.units[u].has_promotion[ambush]), [false, true, true, true]);
        assert!(!h.units[shadow].has_promotion[invisible]);
        assert_eq!(h.players[p].once_spells, spells);
        assert_eq!(h.players[p].ambush_until.0, 0, "no such state then");
        assert_eq!(Game::load(d, &g.save()).unwrap().players[p].ambush_until.0, 7);
    }

    #[test]
    fn data_mismatch_is_rejected() {
        let g = small_game(7);
        let mut w = Writer::new();
        w.bytes(MAGIC);
        w.bytes(&FORMAT_VERSION.to_le_bytes());
        let mut fp = data_fingerprint(g.d);
        fp[3].1 += 1;
        fp.write(&mut w);
        write_game(&g, &mut w);
        match Game::load(g.d, &w.into_bytes()) {
            Err(LoadError::DataMismatch(s)) => assert!(s.contains(&fp[3].0), "{s}"),
            other => panic!("expected a data mismatch, got {:?}", other.err()),
        }
    }

    #[test]
    fn a_save_before_the_additional_minor_leaders_loads_with_its_state_and_leader_indices_intact() {
        // Load the real previous data, rather than merely forging an old header on a new game.
        // Removing the last card file leaves all earlier type indices unchanged.
        struct OldDataDir(PathBuf);
        impl Drop for OldDataDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        fn copy_old_data(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).expect("old-data fixture directory");
            for entry in std::fs::read_dir(from).expect("source data") {
                let entry = entry.expect("source data entry");
                if entry.file_name() == "zzz_minor_leaders.jsonc" {
                    continue;
                }
                let dest = to.join(entry.file_name());
                if entry.file_type().expect("data file type").is_dir() {
                    copy_old_data(&entry.path(), &dest);
                } else {
                    std::fs::copy(entry.path(), dest).expect("copy old data");
                }
            }
        }
        let dir = OldDataDir(std::env::temp_dir().join(format!("ffh-save-before-additional-minor-leaders-{}", std::process::id())));
        copy_old_data(&ffh_data::default_data_dir(), &dir.0);
        let old: &'static GameData = Box::leak(Box::new(GameData::load(&dir.0).expect("previous data loads")));
        let current = ffh_data::global();
        assert_eq!(old.leader_heads.len() + 105, current.leader_heads.len());
        assert!(old.warnings.is_empty(), "{:?}", old.warnings);
        for leader in old.leader_heads.keys() {
            assert_eq!(old.type_name(leader), current.type_name(leader), "the old leader keeps its index");
        }
        let mut setup = GameSetup::standard(old, 2, "WORLDSIZE_DUEL", 8);
        for (slot, civ, leader) in [(0, "CIVILIZATION_BANNOR", "LEADER_CAPRIA"), (1, "CIVILIZATION_LJOSALFAR", "LEADER_ARENDEL")] {
            setup.players[slot].civ = Some(old.t::<CivilizationType>(civ));
            setup.players[slot].leader = Some(old.t::<LeaderHeadType>(leader));
        }
        let mut g = Game::new(old, setup);
        g.autorun = true;
        g.game_init();
        g.players[PlayerId(0)].gold = 137;
        let previous_minor = old.t::<LeaderHeadType>("LEADER_MAERETH_ASHLEDGER");
        let previous_faction = g.add_player(previous_minor, old.t::<CivilizationType>("CIVILIZATION_BANNOR"));
        let bytes = g.save();
        let mut h = Game::load(current, &bytes).expect("appended leader types are compatible");
        assert_eq!(h.calculate_sync_checksum(), g.calculate_sync_checksum());
        assert_eq!(h.players[PlayerId(0)].gold, 137);
        assert_eq!(h.player_get_leader_type(previous_faction), Some(previous_minor));
        assert_eq!(h.player_get_leader_type(PlayerId(0)), g.player_get_leader_type(PlayerId(0)));
        assert_eq!(h.players[PlayerId(1)].personality_type, g.players[PlayerId(1)].personality_type);
        assert_eq!(h.soren_rand.seed(), g.soren_rand.seed());
        // The data fingerprint changes, but the encoded game state does not.
        fn body(bytes: &[u8]) -> &[u8] {
            let mut r = Reader::new(bytes);
            r.bytes(MAGIC.len() + 4).expect("header");
            Vec::<FingerprintEntry>::read(&mut r).expect("fingerprint");
            &bytes[bytes.len() - r.remaining()..]
        }
        let upgraded = h.save();
        assert_eq!(body(&upgraded), body(&bytes));
        assert_eq!(Game::load(current, &upgraded).expect("current save reloads").save(), upgraded);

        // A restored game can also initialize one of the newly appended breakaway leaders.
        let minor = current.t::<LeaderHeadType>("LEADER_LEORA_BELLFOUND");
        assert!(minor.idx() >= old.leader_heads.len());
        let faction = h.add_player(minor, current.t::<CivilizationType>("CIVILIZATION_BANNOR"));
        assert_eq!(h.player_get_leader_type(faction), Some(minor));
        let with_faction = h.save();
        assert_eq!(Game::load(current, &with_faction).expect("new leader reloads").save(), with_faction);
        assert!(matches!(Game::load(old, &with_faction), Err(LoadError::DataMismatch(_))), "leader removal remains incompatible");
    }

    #[test]
    fn leader_extension_rejects_changed_prefixes_removals_and_other_tables() {
        let g = small_game(9);
        let original = data_fingerprint(g.d);
        let leader_pos = original.iter().position(|entry| entry.0 == LeaderHeadType::CLASS).expect("leader fingerprint");
        let names = g.d.reg.names_of(LeaderHeadType::CLASS);
        let prefix_len = names.len() - 1;
        let prefix = &names[..prefix_len];
        let mut changes = Vec::new();

        let mut renamed = prefix.to_vec();
        renamed[0].push_str("_RENAMED");
        changes.push((prefix_len as u32, fnv1a(renamed.iter().map(|name| name.as_bytes()))));
        let mut reordered = prefix.to_vec();
        reordered.swap(0, 1);
        changes.push((prefix_len as u32, fnv1a(reordered.iter().map(|name| name.as_bytes()))));
        changes.push((original[leader_pos].1 + 1, original[leader_pos].2)); // removal
        changes.push((original[leader_pos].1, original[leader_pos].2 ^ 1)); // same-size change

        let bytes_with = |fp: Vec<FingerprintEntry>| {
            let mut w = Writer::new();
            w.bytes(MAGIC);
            w.bytes(&FORMAT_VERSION.to_le_bytes());
            fp.write(&mut w);
            write_game(&g, &mut w);
            w.into_bytes()
        };
        for (count, hash) in changes {
            let mut fp = original.clone();
            fp[leader_pos].1 = count;
            fp[leader_pos].2 = hash;
            assert!(matches!(Game::load(g.d, &bytes_with(fp)), Err(LoadError::DataMismatch(_))));
        }
        // Even with a valid shorter leader prefix, every other table and the layout are exact.
        for other in [0, original.len() - 1] {
            let mut fp = original.clone();
            fp[leader_pos] = (LeaderHeadType::CLASS.to_string(), prefix_len as u32, fnv1a(prefix.iter().map(|name| name.as_bytes())));
            fp[other].2 ^= 1;
            match Game::load(g.d, &bytes_with(fp)) {
                Err(LoadError::DataMismatch(message)) => assert!(message.contains(&original[other].0), "{message}"),
                result => panic!("expected the other table's mismatch, got {:?}", result.err()),
            }
        }
    }

    /// Format 133: an older save's vassals founded by their master become Dominions, with its techs
    /// and no others; a civilization that became a vassal is a Tributary and keeps its own.
    #[test]
    fn an_older_saves_founded_vassals_become_dominions() {
        let d = ffh_data::global();
        let mut g = Game::new(d, crate::setup::GameSetup::standard(d, 3, "WORLDSIZE_SMALL", 5));
        g.game_init();
        let p: Vec<PlayerId> = g.civ_player_ids().collect();
        let plots: Vec<_> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).collect();
        for (i, &q) in p.iter().enumerate() {
            let (x, y) = g.map.xy(plots[plots.len() / 4 * (i + 1)]);
            g.player_init_city(q, x, y, true, true);
        }
        let t: Vec<_> = p.iter().map(|&q| g.players[q].team).collect();
        g.team_assign_vassal(t[0], t[1], false);
        g.team_assign_vassal(t[0], t[2], false);
        g.players[p[1]].parent = Some(p[0]);
        let mut unknown = d.techs.keys().filter(|&x| d.techs[x].card.is_none() && t.iter().all(|&t| !g.teams[t].has_tech[x])).collect::<Vec<_>>().into_iter();
        let (ours, theirs) = (unknown.next().unwrap(), unknown.next().unwrap());
        g.team_set_has_tech(t[0], ours, true, Some(p[0]), false, false);
        g.team_set_has_tech(t[1], theirs, true, Some(p[1]), false, false);
        g.team_set_has_tech(t[2], theirs, true, Some(p[2]), false, false);
        let h = Game::load(d, &legacy_save(&g, 132)).expect("loads");
        assert!(h.player_is_dominion(p[1]) && !h.player_is_dominion(p[2]));
        assert!(h.teams[t[1]].has_tech[ours] && !h.teams[t[1]].has_tech[theirs]);
        assert!(!h.teams[t[0]].has_tech[theirs], "no free tech for the master");
        assert!(h.teams[t[2]].has_tech[theirs] && !h.teams[t[2]].has_tech[ours]);
    }
}
