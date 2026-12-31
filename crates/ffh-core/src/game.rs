//! Port of `CvGame` (CvGame.h / CvGame.cpp) and the root `Game` object that owns all state.
//!
//! The struct and the CvInitCore-backed accessors live here; CvGame's methods are split by
//! topic into `impl Game` blocks (C++ line ranges in docs/porting/game.md):
//! - `game/setup_init.rs`: new game creation (`init`, `reset`, `initDiplomacy`, free state and
//!   units, starting plots, start normalization, `addPlayer`, score/event initialization);
//! - `game/turn.rs`: `update`, `doTurn`, turn bookkeeping, global queries/counters, score
//!   ranking, victory tests, deals, global warming;
//! - `game/votes.rs`: diplomatic votes, resolutions, secretary general, vote sources;
//! - `game/world.rs`: religions/holy cities, corporations/HQs, unit/building/project limits,
//!   forced civics, special units/buildings, shrine and culture-victory caches, plot extra
//!   yields/costs, barbarian cities/units and animals, FfH additions (Armageddon counter,
//!   trophies, disabled religions).
//!
//! Naming: trivial C++ getters/setters are field accesses (`getNumCities()` ->
//! `self.num_cities`, `changeNoNukesCount(i)` -> `self.no_nukes_count += i`). Methods drop a
//! leading `get` (`getSorenRandNum` -> `soren_rand_num`, `getGameTurn` -> `game_turn`) unless
//! that would clash with a field (`getGlobalCounter` -> `get_global_counter`, the field
//! `global_counter` is C++ `m_iGlobalCounter`).
//!
//! Not ported (UI/network/replay/serialization/debug): selection and action handling
//! (`selectUnit`, `handleAction`, `doControl`, `cycle*`, ...), `updateColoredPlots`,
//! `updateBlockadedPlots`, `updateSelectionList`, `updateTestEndTurn`, replay messages,
//! `read`/`write`, hall of fame, pause/active player, PBEM/pitboss/hot-seat and MP turn
//! timers, debug mode, checksums of options, soundtracks, flyout menus.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::city::City;
use crate::controller::{null_controller, ControllerRef};
use crate::deal::Deal;
use crate::group::SelectionGroup;
use crate::ids::*;
use crate::log::GameLog;
use crate::map::Map;
use crate::mapgen::{default_map_script, MapScriptRef};
use crate::path::{FinderKind, PathFinder};
use crate::player::Player;
use crate::plot_group::PlotGroup;
use crate::rng::Rng;
use crate::setup::GameSetup;
use crate::slab::Slab;
use crate::structs::*;
use crate::team::Team;
use crate::unit::Unit;
use ffh_data::*;

pub mod barbarian_bands;
mod setup_init;
mod start_dens;
mod turn;
mod votes;
mod world;
#[cfg(test)]
mod wild_factions_tests;

/// The whole game state. C++ `CvGame` + the global objects it reaches through `GC`
/// (map, players, teams) + the per-player object lists (units, cities, groups, plot groups).
pub struct Game {
    /// Static game data (C++ `GC.getXInfo(..)`, `GC.getDefineINT(..)`).
    pub d: &'static GameData,
    /// C++ `CvInitCore` (gameplay subset).
    pub setup: GameSetup,
    /// C++ `CvMap` (plots, areas).
    pub map: Map,
    /// C++ `GET_PLAYER(i)`; length `num_players()`, barbarian last.
    pub players: IdxVec<PlayerId, Player>,
    /// C++ `GET_TEAM(i)`; length `num_teams()`, barbarian last.
    pub teams: IdxVec<TeamId, Team>,
    /// All units (C++ per-player `m_units` free lists). Owner lists: `Player::units`.
    pub units: Slab<UnitId, Unit>,
    /// All cities. Owner lists: `Player::cities`.
    pub cities: Slab<CityId, City>,
    /// All selection groups. Owner lists: `Player::groups`.
    pub groups: Slab<GroupId, SelectionGroup>,
    /// All plot groups. Owner lists: `Player::plot_groups`.
    pub plot_groups: Slab<PlotGroupId, PlotGroup>,
    /// C++ `CvGame::m_deals` (`getNumDeals()` = `deals.len()`, `addDeal`/`deleteDeal` =
    /// `insert`/`remove`, `firstDeal`/`nextDeal` = `iter`).
    pub deals: Slab<DealId, Deal>,
    /// This game's armies (docs/ARMIES.md). Owner lists: `Player::armies`.
    pub armies: Slab<ArmyId, crate::army::Army>,
    /// This game's squads (docs/ENGAGEMENTS.md, "Squads"; `army/squad.rs`).
    pub squads: Slab<SquadId, crate::army::Squad>,
    /// This game's trade routes (docs/TRADE.md; `trade.rs`).
    pub routes: Slab<RouteId, crate::trade::Route>,
    /// Engagement combat's battle reports, oldest first: those of the current and the previous
    /// turn and the last `ENGAGEMENT_REPORTS_KEPT` (`engagement/report.rs`; add with
    /// `battle_report_add`).
    pub battle_reports: Vec<crate::engagement::report::BattleReport>,
    /// The next battle report's id (ids are never reused).
    pub battle_report_next: u32,
    /// C++ `m_mapRand` (map generation).
    pub map_rand: Rng,
    /// C++ `m_sorenRand` (synchronized game randomness).
    pub soren_rand: Rng,
    pub log: GameLog,
    /// One controller per player slot.
    pub controllers: IdxVec<PlayerId, ControllerRef>,
    // ---- C++ CvGame members (port of CvGame.h) go below ----
    /// C++ `m_iElapsedGameTurns`.
    pub elapsed_game_turns: i32,
    /// C++ `m_iStartTurn`.
    pub start_turn: i32,
    /// C++ `m_iStartYear`.
    pub start_year: i32,
    /// C++ `m_iEstimateEndTurn`.
    pub estimate_end_turn: i32,
    /// C++ `m_iTurnSlice` (one `update()` per slice).
    pub turn_slice: i32,
    /// C++ `m_iCutoffSlice` (MP turn timer; kept for completeness).
    pub cutoff_slice: i32,
    /// C++ `m_iNumGameTurnActive`: players whose turn is active.
    pub num_game_turn_active: i32,
    /// C++ `m_iNumCities`.
    pub num_cities: i32,
    /// C++ `m_iTotalPopulation`.
    pub total_population: i32,
    /// C++ `m_iTradeRoutes` (change with `change_trade_routes`).
    pub trade_routes: i32,
    /// C++ `m_iFreeTradeCount` (change with `change_free_trade_count`).
    pub free_trade_count: i32,
    /// C++ `m_iNoNukesCount`.
    pub no_nukes_count: i32,
    /// C++ `m_iNukesExploded`.
    pub nukes_exploded: i32,
    /// C++ `m_iMaxPopulation` (score normalization, `initScoreCalculation`). The `max_*` and
    /// `init_*` counters only feed the legacy FFH2 score (`player_legacy_score`) and tools.
    pub max_population: i32,
    /// C++ `m_iMaxLand`.
    pub max_land: i32,
    /// C++ `m_iMaxTech`.
    pub max_tech: i32,
    /// C++ `m_iMaxWonders`.
    pub max_wonders: i32,
    /// C++ `m_iInitPopulation`.
    pub init_population: i32,
    /// C++ `m_iInitLand`.
    pub init_land: i32,
    /// C++ `m_iInitTech`.
    pub init_tech: i32,
    /// C++ `m_iInitWonders`.
    pub init_wonders: i32,
    /// C++ `m_iAIAutoPlay`: turns left of AI autoplay. While > 0 the game does not end when no
    /// human is alive, and victories put the game in `GAMESTATE_EXTENDED`.
    pub ai_auto_play: i32,
    /// C++ `gDLL->GetAutorun()` (exe flag): the game keeps running with no human player alive.
    /// The headless runner sets it; it has no other effect.
    pub autorun: bool,
    /// C++ `GC.getGameINLINE().getActivePlayer()` (CvInitCore): the player whose screen is
    /// shown. Always `None` when headless, so active-player UI branches are skipped.
    pub active_player: Option<PlayerId>,
    /// C++ `m_bScoreDirty`: `update_score` recomputes ranks only when set (rank timing feeds
    /// the FfH challenge options in `do_turn`, so it is kept although C++ treats it as UI).
    pub score_dirty: bool,
    /// C++ `m_bCircumnavigated`.
    pub circumnavigated: bool,
    /// C++ `m_bFinalInitialized` (change with `set_final_initialized`).
    pub final_initialized: bool,
    /// C++ `m_bNukesValid`.
    pub nukes_valid: bool,
    /// C++ `m_eHandicap`: game difficulty (C++ NO_HANDICAP only between construction and
    /// `init`; here set by `Game::new`).
    pub handicap: HandicapType,
    /// C++ `m_eBestLandUnit`.
    pub best_land_unit: Option<UnitType>,
    /// C++ `m_eWinner`: the winning team, or the first of several ([`Game::winners`]).
    pub winner: Option<TeamId>,
    /// Not in C++: every winning team, in team order (docs/ARMAGEDDON_ENDING.md: several can hold
    /// a lifeboat). Empty with a victory set: the game ended and nobody won.
    pub winners: Vec<TeamId>,
    /// C++ `m_eVictory`.
    pub victory: Option<VictoryType>,
    /// C++ `m_eGameState` (change with `set_game_state`).
    pub game_state: GameStateType,
    /// C++ `m_szScriptData` (Python script data).
    pub script_data: String,
    // FfH: Added by Kael 08/07/2007 (C++ `m_iCrime` is gone: no crime in this game,
    // docs/PORTING.md, "Changes from FFH2").
    /// C++ `m_iCutLosersCounter` (GAMEOPTION_CHALLENGE_CUT_LOSERS; starts at 100).
    pub cut_losers_counter: i32,
    /// C++ `m_iFlexibleDifficultyCounter` (GAMEOPTION_FLEXIBLE_DIFFICULTY).
    pub flexible_difficulty_counter: i32,
    /// C++ `m_iGlobalCounter`: the Armageddon counter, raw (`getTrueGlobalCounter`); the
    /// percentage `getGlobalCounter` is `get_global_counter()`. Change with `change_global_counter`.
    pub global_counter: i32,
    /// C++ `m_iGlobalCounterLimit` (starts at `GLOBAL_COUNTER_LIMIT_DEFAULT`).
    pub global_counter_limit: i32,
    /// C++ `m_iHighToLowCounter` (GAMEOPTION_CHALLENGE_HIGH_TO_LOW).
    pub high_to_low_counter: i32,
    /// C++ `m_iIncreasingDifficultyCounter` (GAMEOPTION_CHALLENGE_INCREASING_DIFFICULTY).
    pub increasing_difficulty_counter: i32,
    /// C++ `m_iMaxGlobalCounter`: highest raw Armageddon counter reached.
    pub max_global_counter: i32,
    /// C++ `m_iScenarioCounter`.
    pub scenario_counter: i32,
    /// C++ `m_pabEventTriggered`.
    pub event_triggered: IdxVec<EventTriggerType, bool>,
    /// C++ `m_pabGamblingRing` (vote effect, per vote source).
    pub gambling_ring: IdxVec<VoteSourceType, bool>,
    /// C++ `m_pabNoBonus` (vote effect).
    pub no_bonus: IdxVec<BonusType, bool>,
    /// C++ `m_pabSlaveTrade` (vote effect).
    pub slave_trade: IdxVec<VoteSourceType, bool>,
    /// C++ `m_pabSmugglingRing` (vote effect).
    pub smuggling_ring: IdxVec<VoteSourceType, bool>,
    // FfH: End Add
    /// C++ `m_aiRankPlayer`: player by rank (index = rank; C++ initializes to player 0).
    pub rank_player: Vec<PlayerId>,
    /// C++ `m_aiPlayerRank`.
    pub player_rank: IdxVec<PlayerId, i32>,
    /// C++ `m_aiPlayerScore`: score v2 in basis points (share of the world, docs/SCORE.md),
    /// cached by `update_score` from `world_scores()`.
    pub player_score: IdxVec<PlayerId, i32>,
    /// C++ `m_aiRankTeam`: team by rank.
    pub rank_team: Vec<TeamId>,
    /// C++ `m_aiTeamRank`.
    pub team_rank: IdxVec<TeamId, i32>,
    /// C++ `m_aiTeamScore`: sum of the members' `player_score` (basis points; alive teams sum
    /// to 10000).
    pub team_score: IdxVec<TeamId, i32>,
    /// C++ `m_paiUnitCreatedCount`.
    pub unit_created_count: IdxVec<UnitType, i32>,
    /// C++ `m_paiUnitClassCreatedCount`.
    pub unit_class_created_count: IdxVec<UnitClassType, i32>,
    /// C++ `m_paiBuildingClassCreatedCount`.
    pub building_class_created_count: IdxVec<BuildingClassType, i32>,
    /// C++ `m_paiProjectCreatedCount`.
    pub project_created_count: IdxVec<ProjectType, i32>,
    /// C++ `m_paiForceCivicCount` (change with `change_force_civic_count`).
    pub force_civic_count: IdxVec<CivicType, i32>,
    /// C++ `m_paiVoteOutcome` (set with `set_vote_outcome`).
    pub vote_outcome: IdxVec<VoteType, PlayerVote>,
    /// C++ `m_paiReligionGameTurnFounded` (-1 = not founded).
    pub religion_game_turn_founded: IdxVec<ReligionType, i32>,
    /// C++ `m_paiCorporationGameTurnFounded` (-1 = not founded).
    pub corporation_game_turn_founded: IdxVec<CorporationType, i32>,
    /// C++ `m_aiSecretaryGeneralTimer`.
    pub secretary_general_timer: IdxVec<VoteSourceType, i32>,
    /// C++ `m_aiVoteTimer`.
    pub vote_timer: IdxVec<VoteSourceType, i32>,
    /// C++ `m_aiDiploVote` (`getDiploVoteCount`; change with `change_diplo_vote`).
    pub diplo_vote: IdxVec<VoteSourceType, i32>,
    /// C++ `m_pabSpecialUnitValid`.
    pub special_unit_valid: IdxVec<SpecialUnitType, bool>,
    /// C++ `m_pabSpecialBuildingValid` (set with `make_special_building_valid`).
    pub special_building_valid: IdxVec<SpecialBuildingType, bool>,
    /// C++ `m_abReligionSlotTaken`.
    pub religion_slot_taken: IdxVec<ReligionType, bool>,
    /// C++ `m_paHolyCity` (read with `get_holy_city`, which ignores destroyed cities).
    pub holy_city: IdxVec<ReligionType, Option<CityId>>,
    /// C++ `m_paHeadquarters` (read with `get_headquarters`).
    pub headquarters: IdxVec<CorporationType, Option<CityId>>,
    /// C++ `m_aszDestroyedCities`.
    pub destroyed_cities: Vec<String>,
    /// C++ `m_aszGreatPeopleBorn`.
    pub great_people_born: Vec<String>,
    /// C++ `m_voteSelections` (FFreeListTrashArray; see docs/porting/game.md on iteration order).
    pub vote_selections: Vec<VoteSelectionData>,
    /// C++ `m_votesTriggered`.
    pub votes_triggered: Vec<VoteTriggeredData>,
    /// Next `VoteSelectionData::id` (C++ FFreeListTrashArray ID allocation).
    pub next_vote_selection_id: u32,
    /// Next `VoteTriggeredData::id`.
    pub next_vote_triggered_id: u32,
    /// C++ `m_aPlotExtraYields`.
    pub plot_extra_yields: Vec<PlotExtraYield>,
    /// C++ `m_aPlotExtraCosts`.
    pub plot_extra_costs: Vec<PlotExtraCost>,
    /// C++ `m_mapVoteSourceReligions` (hash_map; absent = NO_RELIGION). `getVoteSourceReligion`
    /// is a field read; set with `set_vote_source_religion`.
    pub vote_source_religions: IdxVec<VoteSourceType, Option<ReligionType>>,
    /// C++ `m_aeInactiveTriggers` (`initEvents`).
    pub inactive_triggers: Vec<EventTriggerType>,
    /// C++ `m_iShrineBuildingCount` (cache, see `change_shrine_building`).
    pub shrine_building_count: i32,
    /// C++ `m_aiShrineBuilding` (sized `GC.getNumBuildingInfos()`, first
    /// `shrine_building_count` entries used).
    pub shrine_building: Vec<Option<BuildingType>>,
    /// C++ `m_aiShrineReligion`.
    pub shrine_religion: Vec<Option<ReligionType>>,
    /// C++ `m_iNumCultureVictoryCities`.
    pub num_culture_victory_cities: i32,
    /// C++ `m_eCultureVictoryCultureLevel`.
    pub culture_victory_culture_level: Option<CultureLevelType>,
    // ---- not in C++: crusades and loans (docs/CRUSADE.md) ----
    /// Running crusades and loan generals, in creation order.
    pub crusades: Vec<crate::crusade::Crusade>,
    /// Next `CrusadeId`.
    pub next_crusade_id: u32,
    /// Dissolved crusades (reports for the self-play measures and the log).
    pub crusade_reports: Vec<crate::crusade::CrusadeReport>,
    /// The hordes a world spell has called out (`crate::horde`, docs/CRUSADE.md, "The Horde").
    pub hordes: Vec<crate::horde::Horde>,
    /// Not in C++: the Armageddon deck (docs/DECKS.md, "The Armageddon deck as built").
    pub doom: crate::deck::doom::Doom,
    /// Not in C++: the Armageddon ending and the lifeboats (docs/ARMAGEDDON_ENDING.md).
    pub armageddon: crate::armageddon::Armageddon,
    /// Not in C++: the timed effects over areas the cards make (docs/CARDS.md: the Weather
    /// Engine's weathers, the Pillar of Dawn), in the order made; an effect is dropped at the end
    /// of the game turn it ends (`AreaEffect::until`).
    pub area_effects: Vec<crate::structs::AreaEffect>,
    /// Not in C++: the Khazad's tunnels (The Delve), each joining two plots for good, in the order
    /// dug (`ffh::world_ritual_spells::lanun_khazad`).
    pub delves: Vec<(PlotIdx, PlotIdx)>,
    /// Not in C++: the Sheaim's Planar Gates outside their cities, in the order opened
    /// (`ffh::wild_gate`).
    pub wild_gates: Vec<crate::ffh::wild_gate::WildGate>,
    /// Not in C++: the plots lit by a ritual's sight (`ffh::rituals`, `sync_ritual_sight`: the
    /// plot of a city whose first build is a ritual is visible to every team), sorted, each with
    /// the teams whose visibility count it raised.
    pub ritual_sight: Vec<(PlotIdx, Vec<TeamId>)>,
    /// Not in C++: the target of the targeted spell being cast (`unit_cast_at`), read by its
    /// result; `None` outside such a cast. Set only through [`Game::with_spell_target`]. Not saved
    /// (a cast is over within one call).
    pub spell_target: Option<crate::structs::SpellTarget>,
    // ---- replacements for state C++ keeps outside CvGame ----
    /// Trophies (C++ Python `CvDataStorage`, persistent across games in C++; per game here).
    pub trophies: BTreeMap<String, i32>,
    /// The map script (C++ Python map script module).
    pub map_script: MapScriptRef,
    /// Not in C++: the units whose `unit_kill` is running their `unitKilled` event; a kill of one
    /// of them meanwhile does nothing (see `unit_kill`). Empty between rules calls; not saved.
    pub dying: Vec<UnitId>,
    /// Not in C++: a fleet is moving to its escort target (docs/NAVAL.md, 7.2); its steps start
    /// no further escort. False between rules calls; not saved.
    pub escorting: bool,
    /// Not in C++: a battle is making the units it calls (`engagement/summons.rs`): each arrives
    /// on its caster's plot without a move's effects on what is there (no city or unit captured,
    /// no unit pushed out, no goody). False between rules calls; not saved.
    pub calling_summons: bool,
    /// Not in C++: what the players did and why, for analysis (`telemetry.rs`); off unless the
    /// runner turns it on, never read by the rules, not saved.
    pub telemetry: crate::telemetry::Telemetry,
    /// Not in C++: when `Some`, every fight is noted here as it starts (`log::CombatNote`; a
    /// debugging aid for tools, `None` by default). Not game state: not saved, `None` after a load.
    pub combat_notes: Option<Vec<crate::log::CombatNote>>,
    /// C++ `GC.getPathFinder()`: scratch storage for path searches (path.rs, "No reuse"); not
    /// game state, not saved. Use [`Game::with_finder`].
    pub path_finder: RefCell<PathFinder>,
    /// C++ `GC.getStepFinder()`: scratch, as `path_finder`.
    pub step_finder: RefCell<PathFinder>,
    /// C++ `GC.getBorderFinder()`: scratch, as `path_finder`.
    pub border_finder: RefCell<PathFinder>,
    /// Not in C++: the cached range fields at sea (docs/NAVAL.md, 3.1; `naval.rs`): derived from
    /// the map, checked on every read, not game state, not saved.
    pub sea_range: RefCell<crate::naval::SeaRangeCache>,
}

impl Game {
    /// Runs `op` with `spell_target` set to `target`, then restores the value it had before, so
    /// a targeted cast nested inside another (a result that casts) leaves the outer cast's target
    /// as it found it. Every writer of `spell_target` goes through here.
    pub fn with_spell_target<R>(&mut self, target: Option<crate::structs::SpellTarget>, op: impl FnOnce(&mut Game) -> R) -> R {
        let outer = std::mem::replace(&mut self.spell_target, target);
        let r = op(self);
        self.spell_target = outer;
        r
    }

    /// Runs `op` with the scratch finder of `kind` (`Path`, `Step` or `Border`). When that finder
    /// is already in use (a read nested inside a search's callbacks) `op` gets a fresh one: a
    /// finder holds no state between searches (path.rs, "No reuse"), so the result is the same.
    pub fn with_finder<R>(&self, kind: FinderKind, op: impl FnOnce(&mut PathFinder) -> R) -> R {
        let cell = match kind {
            FinderKind::Path => &self.path_finder,
            FinderKind::Step => &self.step_finder,
            FinderKind::Border => &self.border_finder,
            _ => return op(&mut PathFinder::new(kind)),
        };
        match cell.try_borrow_mut() {
            Ok(mut finder) => op(&mut finder),
            Err(_) => op(&mut PathFinder::new(kind)),
        }
    }

    /// C++ `CvGame::CvGame()` + `reset(eHandicap)`: a game in its pre-`init` state, with players
    /// and teams sized to `setup` (one team slot per player slot, as C++
    /// `MAX_TEAMS == MAX_PLAYERS`), an empty map (`Map::default()`, built by `map_init`),
    /// placeholder players, teams at their `CvTeam::reset` defaults, and every CvGame member at
    /// its `reset` default. The new-game sequence is `game_init` (game/setup_init.rs).
    pub fn new(d: &'static GameData, setup: GameSetup) -> Game {
        let num_players = setup.players.len();
        let num_teams = num_players;
        let handicap = Self::setup_handicap(d, &setup);
        let mut g = Game {
            d,
            setup,
            map: Map::default(),
            players: IdxVec::from_fn(num_players, |_| Player::default()),
            teams: IdxVec::from_fn(num_teams, |t| Team::new(t, num_teams, d)),
            units: Slab::new(),
            cities: Slab::new(),
            groups: Slab::new(),
            plot_groups: Slab::new(),
            deals: Slab::new(),
            armies: Slab::new(),
            squads: Slab::new(),
            routes: Slab::new(),
            battle_reports: Vec::new(),
            battle_report_next: 0,
            map_rand: Rng::new(0),
            soren_rand: Rng::new(0),
            log: GameLog::default(),
            controllers: IdxVec::from_fn(num_players, |_| null_controller()),
            // CvGame members: placeholders, set by `reset` below.
            elapsed_game_turns: 0,
            start_turn: 0,
            start_year: 0,
            estimate_end_turn: 0,
            turn_slice: 0,
            cutoff_slice: 0,
            num_game_turn_active: 0,
            num_cities: 0,
            total_population: 0,
            trade_routes: 0,
            free_trade_count: 0,
            no_nukes_count: 0,
            nukes_exploded: 0,
            max_population: 0,
            max_land: 0,
            max_tech: 0,
            max_wonders: 0,
            init_population: 0,
            init_land: 0,
            init_tech: 0,
            init_wonders: 0,
            ai_auto_play: 0,
            autorun: false,
            active_player: None,
            score_dirty: false,
            circumnavigated: false,
            final_initialized: false,
            nukes_valid: false,
            handicap,
            best_land_unit: None,
            winner: None,
            winners: Vec::new(),
            victory: None,
            game_state: GameStateType::GAMESTATE_ON,
            script_data: String::new(),
            cut_losers_counter: 0,
            flexible_difficulty_counter: 0,
            global_counter: 0,
            global_counter_limit: 0,
            high_to_low_counter: 0,
            increasing_difficulty_counter: 0,
            max_global_counter: 0,
            scenario_counter: 0,
            event_triggered: IdxVec::new(),
            gambling_ring: IdxVec::new(),
            no_bonus: IdxVec::new(),
            slave_trade: IdxVec::new(),
            smuggling_ring: IdxVec::new(),
            rank_player: Vec::new(),
            player_rank: IdxVec::new(),
            player_score: IdxVec::new(),
            rank_team: Vec::new(),
            team_rank: IdxVec::new(),
            team_score: IdxVec::new(),
            unit_created_count: IdxVec::new(),
            unit_class_created_count: IdxVec::new(),
            building_class_created_count: IdxVec::new(),
            project_created_count: IdxVec::new(),
            force_civic_count: IdxVec::new(),
            vote_outcome: IdxVec::new(),
            religion_game_turn_founded: IdxVec::new(),
            corporation_game_turn_founded: IdxVec::new(),
            secretary_general_timer: IdxVec::new(),
            vote_timer: IdxVec::new(),
            diplo_vote: IdxVec::new(),
            special_unit_valid: IdxVec::new(),
            special_building_valid: IdxVec::new(),
            religion_slot_taken: IdxVec::new(),
            holy_city: IdxVec::new(),
            headquarters: IdxVec::new(),
            destroyed_cities: Vec::new(),
            great_people_born: Vec::new(),
            vote_selections: Vec::new(),
            votes_triggered: Vec::new(),
            next_vote_selection_id: 0,
            next_vote_triggered_id: 0,
            plot_extra_yields: Vec::new(),
            plot_extra_costs: Vec::new(),
            vote_source_religions: IdxVec::new(),
            inactive_triggers: Vec::new(),
            shrine_building_count: 0,
            shrine_building: Vec::new(),
            shrine_religion: Vec::new(),
            num_culture_victory_cities: 0,
            culture_victory_culture_level: None,
            crusades: Vec::new(),
            next_crusade_id: 0,
            crusade_reports: Vec::new(),
            hordes: Vec::new(),
            doom: Default::default(),
            armageddon: Default::default(),
            area_effects: Vec::new(),
            delves: Vec::new(),
            wild_gates: Vec::new(),
            ritual_sight: Vec::new(),
            spell_target: None,
            trophies: BTreeMap::new(),
            map_script: default_map_script(),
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
        g.reset(handicap);
        g
    }

    /// The handicap the exe passes to `CvGame::init`: the first human slot's handicap, else
    /// `STANDARD_HANDICAP` (AI-only games), else the first handicap.
    pub fn setup_handicap(d: &GameData, setup: &GameSetup) -> HandicapType {
        setup
            .players
            .iter()
            .find(|p| p.human)
            .and_then(|p| p.handicap)
            .or_else(|| opt_from_i32(d.defines.standard_handicap))
            .unwrap_or(HandicapType(0))
    }

    /// Number of player slots (C++ `MAX_PLAYERS`, sized to this game).
    #[inline]
    pub fn num_players(&self) -> usize {
        self.players.len()
    }

    /// Number of team slots (C++ `MAX_TEAMS`, sized to this game).
    #[inline]
    pub fn num_teams(&self) -> usize {
        self.teams.len()
    }

    /// The Barbarians' player (C++ `BARBARIAN_PLAYER`): the first of the four wild factions
    /// (docs/BARBARIANS.md, "Four factions"), who alone hold cities and are at peace with a
    /// barbarian ally.
    #[inline]
    pub fn barbarian_player(&self) -> PlayerId {
        self.setup.barbarian
    }

    /// The Barbarians' team slot (every player slot comes with a team slot of the same id).
    #[inline]
    pub fn barbarian_team(&self) -> TeamId {
        TeamId(self.setup.barbarian.0)
    }

    /// The wild animals' player.
    #[inline]
    pub fn animal_player(&self) -> PlayerId {
        self.setup.wild.animals
    }

    /// The Devils' player: the demons the world spawns.
    #[inline]
    pub fn devil_player(&self) -> PlayerId {
        self.setup.wild.devils
    }

    /// The Devils' team, with whom the Infernals are at peace.
    #[inline]
    pub fn devil_team(&self) -> TeamId {
        TeamId(self.setup.wild.devils.0)
    }

    /// The Seal Guardians' player: the guards of the Armageddon seals.
    #[inline]
    pub fn guardian_player(&self) -> PlayerId {
        self.setup.wild.guardians
    }

    /// The four wild factions, the Barbarians first. They are at peace with one another.
    #[inline]
    pub fn wild_players(&self) -> [PlayerId; 4] {
        let w = self.setup.wild;
        [self.setup.barbarian, w.animals, w.devils, w.guardians]
    }

    /// The wild factions' teams, in the order of [`Game::wild_players`].
    #[inline]
    pub fn wild_teams(&self) -> [TeamId; 4] {
        self.wild_players().map(|p| TeamId(p.0))
    }

    /// The wild faction a unit of type `unit` spawns for: animals the Animals, demons the Devils,
    /// everything else the Barbarians. (What a barbarian city trains is the Barbarians' all the same,
    /// and a seal's guards are the Guardians'.)
    pub fn wild_player_for(&self, unit: UnitType) -> PlayerId {
        let info = &self.d.units[unit];
        if info.animal {
            self.animal_player()
        } else if self.d.ty::<PromotionType>("PROMOTION_DEMON").is_some_and(|p| info.free_promotions[p]) {
            self.devil_player()
        } else {
            self.barbarian_player()
        }
    }

    /// C++ `MAX_CIV_PLAYERS` sized to this game: every player slot but the wild factions'.
    #[inline]
    pub fn num_civ_players(&self) -> usize {
        self.players.len() - 4
    }

    /// C++ `MAX_CIV_TEAMS` sized to this game: every team slot but the wild factions'.
    #[inline]
    pub fn num_civ_teams(&self) -> usize {
        self.teams.len() - 4
    }

    /// Is `p` a civ slot (C++ `p < MAX_CIV_PLAYERS`: any slot but the wild factions', including the
    /// players added mid-game, which come after them)?
    #[inline]
    pub fn is_civ_player_slot(&self, p: PlayerId) -> bool {
        !self.wild_players().contains(&p) && p.idx() < self.players.len()
    }

    /// Is `t` a civ team slot (C++ `t < MAX_CIV_TEAMS`)?
    #[inline]
    pub fn is_civ_team_slot(&self, t: TeamId) -> bool {
        !self.wild_teams().contains(&t) && t.idx() < self.teams.len()
    }

    /// All player ids (C++ `for (iI = 0; iI < MAX_PLAYERS; iI++)`), in id order.
    pub fn player_ids(&self) -> impl Iterator<Item = PlayerId> + 'static {
        (0..self.players.len()).map(|i| PlayerId(i as u8))
    }

    /// All team ids (C++ `for (iI = 0; iI < MAX_TEAMS; iI++)`), in id order.
    pub fn team_ids(&self) -> impl Iterator<Item = TeamId> + 'static {
        (0..self.teams.len()).map(|i| TeamId(i as u8))
    }

    /// Civ player ids (C++ `for (iI = 0; iI < MAX_CIV_PLAYERS; iI++)`): every slot but the
    /// wild factions', in id order.
    pub fn civ_player_ids(&self) -> impl Iterator<Item = PlayerId> + 'static {
        let wild = self.wild_players();
        self.player_ids().filter(move |p| !wild.contains(p))
    }

    /// Civ team ids (C++ `for (iI = 0; iI < MAX_CIV_TEAMS; iI++)`): every team slot but the
    /// wild factions', in id order.
    pub fn civ_team_ids(&self) -> impl Iterator<Item = TeamId> + 'static {
        let wild = self.wild_teams();
        self.team_ids().filter(move |t| !wild.contains(t))
    }

    /// The order players take their turns in (C++: slot order, which ends with the barbarian):
    /// the civ slots in id order, then the wild factions, so that the players added mid-game, whose
    /// ids follow the factions', still move before them.
    pub fn turn_order(&self) -> impl Iterator<Item = PlayerId> + 'static {
        self.civ_player_ids().chain(self.wild_players())
    }

    /// The players after `p` in [`Game::turn_order`].
    pub fn turn_order_after(&self, p: PlayerId) -> impl Iterator<Item = PlayerId> + 'static {
        self.turn_order().skip_while(move |&q| q != p).skip(1)
    }

    /// Controller for player `p` (cheap Arc clone; call methods on the result).
    #[inline]
    pub fn controller(&self, p: PlayerId) -> ControllerRef {
        self.controllers[p].clone()
    }

    /// C++ `CvGame::getSorenRandNum`.
    #[inline]
    pub fn soren_rand_num(&mut self, num: i32, log: &str) -> i32 {
        self.soren_rand.get_i(num, log)
    }

    /// C++ `CvGame::getMapRandNum`.
    #[inline]
    pub fn map_rand_num(&mut self, num: i32, log: &str) -> i32 {
        self.map_rand.get_i(num, log)
    }

    // ---- CvGame getters backed by CvInitCore (`self.setup`) ----

    /// C++ `getGameTurn()` (stored in CvInitCore; change with `set_game_turn`).
    #[inline]
    pub fn game_turn(&self) -> i32 {
        self.setup.game_turn
    }

    /// C++ `getMaxTurns()` (`setMaxTurns` = `self.setup.max_turns = v`).
    #[inline]
    pub fn max_turns(&self) -> i32 {
        self.setup.max_turns
    }

    /// C++ `getMaxCityElimination()`.
    #[inline]
    pub fn max_city_elimination(&self) -> i32 {
        self.setup.max_city_elimination
    }

    /// C++ `getTargetScore()`: in basis points of the world (score v2, docs/SCORE.md; 5000 = half
    /// the world, 0 = no score victory).
    #[inline]
    pub fn target_score(&self) -> i32 {
        self.setup.target_score
    }

    /// C++ `getGameSpeedType()`.
    #[inline]
    pub fn game_speed_type(&self) -> GameSpeedType {
        self.setup.game_speed
    }

    /// C++ `getCalendar()` (CvInitCore defaults it to `STANDARD_CALENDAR`).
    pub fn calendar(&self) -> CalendarType {
        self.setup
            .calendar
            .or_else(|| opt_from_i32(self.d.defines.standard_calendar))
            .unwrap_or(CalendarType::CALENDAR_DEFAULT)
    }

    /// C++ `isVictoryValid(eIndex)` (`setVictoryValid` = `self.setup.victories[v] = b`).
    #[inline]
    pub fn is_victory_valid(&self, victory: VictoryType) -> bool {
        self.setup.victories[victory]
    }

    /// C++ `isOption(eIndex)` (`setOption` = `self.setup.options[o] = b`). FfH's locked options
    /// (NO_ESPIONAGE on, RANDOM_PERSONALITIES and PICK_RELIGION off) are gone with the options.
    pub fn is_option(&self, option: GameOptionType) -> bool {
        self.setup.option(option)
    }

    /// C++ `getNumHumanPlayers()` (CvInitCore::getNumHumans: human civ slots).
    pub fn num_human_players(&self) -> i32 {
        self.civ_player_ids().filter(|p| self.setup.players[p.idx()].human).count() as i32
    }

    // ---- network / multiplayer queries used by rules code (single process: always false) ----

    /// C++ `isNetworkMultiPlayer()`.
    #[inline]
    pub fn is_network_multi_player(&self) -> bool {
        false
    }

    /// C++ `isGameMultiPlayer()` (network, PBEM or hot seat).
    #[inline]
    pub fn is_game_multi_player(&self) -> bool {
        false
    }

    /// C++ `isSimultaneousTeamTurns()` (only in network games).
    #[inline]
    pub fn is_simultaneous_team_turns(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_has_reset_defaults() {
        let d = ffh_data::global();
        let setup = GameSetup::standard(d, 4, "WORLDSIZE_SMALL", 1234);
        // civs, the four wild factions
        let n = 4 + 4;
        let g = Game::new(d, setup);
        assert_eq!(g.num_players(), n);
        assert_eq!(g.num_teams(), n);
        assert_eq!(g.barbarian_player(), PlayerId(4));
        assert_eq!(g.barbarian_team(), TeamId(4));
        assert_eq!(g.civ_player_ids().count(), 4);
        assert_eq!(g.num_human_players(), 0);
        assert!(g.team_ids().all(|t| g.teams[t].id == t && g.teams[t].at_war.len() == n));
        assert_eq!(g.handicap, d.t::<HandicapType>("HANDICAP_NOBLE"));
        assert_eq!(g.game_state, GameStateType::GAMESTATE_ON);
        assert_eq!(g.cut_losers_counter, 100);
        assert_eq!(g.global_counter_limit, d.defines.global_counter_limit_default);
        assert_eq!(g.unit_created_count.len(), d.units.len());
        assert_eq!(g.vote_outcome.len(), d.votes.len());
        assert!(g.vote_outcome.iter().all(|&v| v == PlayerVote::NO_PLAYER_VOTE));
        assert!(g.religion_game_turn_founded.iter().all(|&t| t == -1));
        assert!(g.holy_city.iter().all(|c| c.is_none()));
        assert_eq!(g.shrine_building.len(), d.buildings.len());
        assert_eq!(g.rank_player.len(), n);
        assert_eq!(g.player_score.len(), n);
        assert_eq!(g.vote_source_religions.len(), d.vote_sources.len());
        assert_eq!(g.map_rand.seed(), 0);
        assert_eq!(g.soren_rand.seed(), 0);
        assert!(!g.is_game_multi_player());
    }

    #[test]
    fn locked_options() {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 1);
        setup.options[GameOptionType::GAMEOPTION_RAGING_BARBARIANS] = true;
        let g = Game::new(d, setup);
        assert!(g.is_option(GameOptionType::GAMEOPTION_RAGING_BARBARIANS));
        assert!(!g.is_option(GameOptionType::GAMEOPTION_NO_BARBARIANS));
    }

    #[test]
    fn nested_spell_target_restores_the_outer_one() {
        use crate::structs::SpellTarget;
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 1));
        assert_eq!(g.spell_target, None);
        let seen = g.with_spell_target(Some(SpellTarget::Choice(1)), |g| {
            let inner = g.with_spell_target(Some(SpellTarget::Choice(2)), |g| g.spell_target);
            assert_eq!(inner, Some(SpellTarget::Choice(2)));
            // The inner cast is over: the outer cast reads its own target again.
            let after_inner = g.spell_target;
            g.with_spell_target(None, |g| assert_eq!(g.spell_target, None));
            (after_inner, g.spell_target)
        });
        assert_eq!(seen, (Some(SpellTarget::Choice(1)), Some(SpellTarget::Choice(1))));
        assert_eq!(g.spell_target, None);
    }
}
