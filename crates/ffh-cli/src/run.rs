//! Headless game driver: builds a game, attaches AI controllers and drives `CvGame::update`
//! the way the Civ4 exe does (one call per frame), without UI.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ffh_core::controller::{Controller, ControllerRef};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::mapscript::FractalMapScript;

use ffh_core::structs::*;
use ffh_data::*;

/// Wraps a controller and accumulates the wall time spent inside it. That includes the rules
/// code executing the orders it issues (moves, combat), so it is an upper bound on AI cost.
/// Wall-clock time never feeds back into the game.
pub struct Timed {
    inner: ControllerRef,
    pub nanos: AtomicU64,
    /// An instrument called before each `play_turn`, outside the AI's time (`FFH_THREAT_COST`,
    /// `threat_cost.rs`). It only reads the game.
    pub before_turn: std::sync::Mutex<Option<Arc<dyn Fn(&Game, PlayerId) + Send + Sync>>>,
}

impl Timed {
    pub fn new(inner: ControllerRef) -> Timed {
        Timed { inner, nanos: AtomicU64::new(0), before_turn: std::sync::Mutex::new(None) }
    }

    fn time<R>(&self, f: impl FnOnce() -> R) -> R {
        let t = Instant::now();
        let r = f();
        self.nanos.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        r
    }

    pub fn total(&self) -> Duration {
        Duration::from_nanos(self.nanos.load(Ordering::Relaxed))
    }
}

impl Controller for Timed {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn play_turn(&self, g: &mut Game, p: PlayerId) {
        let before = self.before_turn.lock().unwrap().clone();
        if let Some(f) = before {
            f(g, p);
        }
        self.time(|| self.inner.play_turn(g, p))
    }
    fn choose_production(&self, g: &mut Game, c: CityId) {
        self.time(|| self.inner.choose_production(g, c))
    }
    fn choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.time(|| self.inner.choose_research(g, p))
    }
    fn choose_free_tech(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.time(|| self.inner.choose_free_tech(g, p))
    }
    fn raze_conquered_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.time(|| self.inner.raze_conquered_city(g, p, c))
    }
    fn choose_event(&self, g: &Game, p: PlayerId, t: &EventTriggeredData, options: &[EventType]) -> Option<EventType> {
        self.time(|| self.inner.choose_event(g, p, t, options))
    }
    fn choose_election(&self, g: &Game, p: PlayerId, vs: &VoteSelectionData) -> Option<usize> {
        self.time(|| self.inner.choose_election(g, p, vs))
    }
    fn diplo_vote(&self, g: &Game, p: PlayerId, vote: &VoteSelectionSubData, source: VoteSourceType) -> PlayerVote {
        self.time(|| self.inner.diplo_vote(g, p, vote, source))
    }
    fn keep_captured_unit(&self, g: &Game, p: PlayerId, unit: UnitType, plot: PlotIdx) -> bool {
        self.time(|| self.inner.keep_captured_unit(g, p, unit, plot))
    }
    fn accept_unit(&self, g: &Game, p: PlayerId, unit: UnitId) -> bool {
        self.time(|| self.inner.accept_unit(g, p, unit))
    }
    fn consider_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> bool {
        self.time(|| self.inner.consider_offer(g, p, from, they_give, we_give))
    }
    fn attitude(&self, g: &Game, p: PlayerId, towards: PlayerId) -> AttitudeType {
        self.time(|| self.inner.attitude(g, p, towards))
    }
    fn update_automated_group(&self, g: &mut Game, grp: GroupId) -> bool {
        self.time(|| self.inner.update_automated_group(g, grp))
    }
    fn crusade_pledge(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId) -> Option<ffh_core::crusade::Pledge> {
        self.time(|| self.inner.crusade_pledge(g, p, c))
    }
    fn crusade_draft_pick(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
        self.time(|| self.inner.crusade_draft_pick(g, p, c, budget, offered))
    }
    fn consider_loan(&self, g: &Game, p: PlayerId, proposal: &ffh_core::crusade::loan::LoanProposal) -> ffh_core::crusade::loan::LoanAnswer {
        self.time(|| self.inner.consider_loan(g, p, proposal))
    }
    fn choose_loan_units(&self, g: &Game, p: PlayerId, terms: &ffh_core::crusade::loan::LoanTerms) -> Vec<UnitId> {
        self.time(|| self.inner.choose_loan_units(g, p, terms))
    }
    fn govern_cities(&self, g: &mut Game, p: PlayerId) {
        self.time(|| self.inner.govern_cities(g, p))
    }
    fn choose_city_governance(&self, g: &mut Game, p: PlayerId) {
        self.time(|| self.inner.choose_city_governance(g, p))
    }
    fn govern_gained_city(&self, g: &Game, c: CityId) -> bool {
        self.time(|| self.inner.govern_gained_city(g, c))
    }
    fn ai_choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.time(|| self.inner.ai_choose_research(g, p))
    }
    fn conquered_city_choice(&self, g: &Game, p: PlayerId, c: CityId, q: &ffh_core::controller::ConqueredCityQuestion) -> ffh_core::controller::ConqueredCityChoice {
        self.time(|| self.inner.conquered_city_choice(g, p, c, q))
    }
    fn disband_acquired_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.time(|| self.inner.disband_acquired_city(g, p, c))
    }
    fn judge_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> ffh_core::controller::OfferVerdict {
        self.time(|| self.inner.judge_offer(g, p, from, they_give, we_give))
    }
    fn trade_value(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<i32> {
        self.time(|| self.inner.trade_value(g, p, other, item, p_gets))
    }
    fn trade_refusal(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData) -> Option<String> {
        self.time(|| self.inner.trade_refusal(g, p, other, item))
    }
    fn trade_note(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<String> {
        self.time(|| self.inner.trade_note(g, p, other, item, p_gets))
    }
    fn take_control(&self, g: &Game, p: PlayerId, new: PlayerId) -> bool {
        self.time(|| self.inner.take_control(g, p, new))
    }
    fn choose_free_promotion(&self, g: &Game, p: PlayerId, u: UnitId, options: &[PromotionType]) -> Option<PromotionType> {
        self.time(|| self.inner.choose_free_promotion(g, p, u, options))
    }
    fn choose_promotion(&self, g: &Game, u: UnitId) -> Option<PromotionType> {
        self.time(|| self.inner.choose_promotion(g, u))
    }
    fn choose_free_bonus(&self, g: &Game, p: PlayerId, c: CityId, b: BuildingType, options: &[BonusType]) -> Option<BonusType> {
        self.time(|| self.inner.choose_free_bonus(g, p, c, b, options))
    }
    fn choose_specialty(&self, g: &Game, c: CityId) -> Option<usize> {
        self.time(|| self.inner.choose_specialty(g, c))
    }
    fn choose_lair_outcome(&self, g: &Game, p: PlayerId, u: UnitId, tier: ffh_core::ffh::lairs::LairTier, options: &[ffh_core::ffh::lairs::LairOutcome]) -> usize {
        self.time(|| self.inner.choose_lair_outcome(g, p, u, tier, options))
    }
    fn hook(&self, g: &mut Game, h: ffh_core::controller::AiHook) {
        self.time(|| self.inner.hook(g, h))
    }
    fn assign_working_plots(&self, g: &mut Game, c: CityId) -> bool {
        self.time(|| self.inner.assign_working_plots(g, c))
    }
}

pub struct RunConfig {
    pub seed: u32,
    pub civs: usize,
    pub world: String,
    pub turns: i32,
    pub verbose: bool,
    /// Print `report` every this many turns (0 = never).
    pub report_every: i32,
    /// Game options (`GAMEOPTION_*` type names) to turn on.
    pub options: Vec<String>,
    /// Stop once the game is decided (see [`SupremacyRule`]); `turns` stays the cap.
    pub until_supremacy: bool,
    /// Civilizations (`CIVILIZATION_*` type names) forced into the first civ slots, in order;
    /// the other slots stay random. Each forced slot's leader is one of that civilization's
    /// leaders, picked by the seed (so a batch of seeds plays all of them).
    pub force_civs: Vec<String>,
    /// `ffh stats`: also record per-player counts of unit, building and project types.
    pub detail: bool,
    /// The other custom-game settings (type names; `None`: the standard game's), so that every
    /// game `ffh-play` builds for an observer can be played here (a spectator's flag quotes the
    /// command): game speed, the game handicap (the AIs' bonuses), climate, sea level.
    pub speed: Option<String>,
    pub handicap: Option<String>,
    pub climate: Option<String>,
    pub sea_level: Option<String>,
    /// `CvInitCore::m_iMaxTurns` (0 = from the game speed).
    pub max_turns: i32,
    /// Victory conditions (`VICTORY_*`) turned off.
    pub disabled_victories: Vec<String>,
    /// The leader of the first civ slot (`LEADER_*`): with a forced civilization, one of its
    /// leaders; alone, it forces its civilization too (as `ffh-play`'s new game does).
    pub leader: Option<String>,
    /// Self-play measures (docs/CRUSADE.md): at the start of these turns, a council crusade is
    /// called against the leading civ, every other civ called (AI councils rarely pass war
    /// resolutions on their own).
    pub crusade_calls: Vec<i32>,
    /// Free-rider probe: this player always pledges the minimum (strength 1).
    pub free_rider: Option<u8>,
    /// The map type (`--map`): a name `ffh_core::mapscript::map_script_named` accepts; `None`:
    /// Fractal.
    pub map: Option<String>,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig {
            seed: 1,
            civs: 4,
            world: "WORLDSIZE_SMALL".into(),
            turns: 100,
            verbose: false,
            report_every: 0,
            options: Vec::new(),
            until_supremacy: false,
            force_civs: Vec::new(),
            detail: false,
            speed: None,
            handicap: None,
            climate: None,
            sea_level: None,
            max_turns: 0,
            disabled_victories: Vec::new(),
            leader: None,
            crusade_calls: Vec::new(),
            free_rider: None,
            map: None,
        }
    }
}

/// The CPU time this thread has used: on Linux the first field of `/proc/thread-self/schedstat`
/// (nanoseconds on the CPU); zero where it cannot be read. An instrument for the turn-time
/// budget on a loaded host (docs/PERF.md), where a turn's wall clock also counts the time other
/// processes held the CPU; it never feeds back into the game.
pub fn thread_cpu() -> Duration {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
        .map_or(Duration::ZERO, Duration::from_nanos)
}

/// Per-turn record for reports and determinism checks.
pub struct TurnStat {
    pub turn: i32,
    pub elapsed: Duration,
    /// The turn's CPU time on this thread ([`thread_cpu`]; zero where it cannot be read).
    pub cpu: Duration,
    pub checksum: i32,
    pub units: usize,
    pub cities: usize,
}

/// ffh-ai with the citizen management of the C++ AI port (`FFH_CPPAI_CITIZENS=1`): every
/// decision is ffh-ai's except `assign_working_plots`, which is `CvCityAI::AI_assignWorkingPlots`
/// (ffh-cppai). An analysis switch (docs/CPPAI.md), not a game mode.
struct CppCitizens {
    inner: ControllerRef,
    cai: ffh_cppai::Cai,
}

impl Controller for CppCitizens {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn play_turn(&self, g: &mut Game, p: PlayerId) {
        self.inner.play_turn(g, p)
    }
    fn choose_production(&self, g: &mut Game, c: CityId) {
        self.inner.choose_production(g, c)
    }
    fn choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.choose_research(g, p)
    }
    fn raze_conquered_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.inner.raze_conquered_city(g, p, c)
    }
    fn choose_event(&self, g: &Game, p: PlayerId, t: &EventTriggeredData, options: &[EventType]) -> Option<EventType> {
        self.inner.choose_event(g, p, t, options)
    }
    fn choose_election(&self, g: &Game, p: PlayerId, vs: &VoteSelectionData) -> Option<usize> {
        self.inner.choose_election(g, p, vs)
    }
    fn diplo_vote(&self, g: &Game, p: PlayerId, vote: &VoteSelectionSubData, source: VoteSourceType) -> PlayerVote {
        self.inner.diplo_vote(g, p, vote, source)
    }
    fn consider_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> bool {
        self.inner.consider_offer(g, p, from, they_give, we_give)
    }
    fn attitude(&self, g: &Game, p: PlayerId, towards: PlayerId) -> AttitudeType {
        self.inner.attitude(g, p, towards)
    }
    fn update_automated_group(&self, g: &mut Game, grp: GroupId) -> bool {
        self.inner.update_automated_group(g, grp)
    }
    fn govern_cities(&self, g: &mut Game, p: PlayerId) {
        self.inner.govern_cities(g, p)
    }
    fn choose_city_governance(&self, g: &mut Game, p: PlayerId) {
        self.inner.choose_city_governance(g, p)
    }
    fn govern_gained_city(&self, g: &Game, c: CityId) -> bool {
        self.inner.govern_gained_city(g, c)
    }
    fn assign_working_plots(&self, g: &mut Game, c: CityId) -> bool {
        // Barbarian cities keep the rules' governor (the comparison is about the civs).
        if g.player_is_barbarian(g.cities[c].owner) {
            return false;
        }
        self.cai.city_ai_assign_working_plots(g, c);
        true
    }
    fn ai_choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.ai_choose_research(g, p)
    }
    fn choose_free_tech(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.choose_free_tech(g, p)
    }
    fn conquered_city_choice(&self, g: &Game, p: PlayerId, c: CityId, q: &ffh_core::controller::ConqueredCityQuestion) -> ffh_core::controller::ConqueredCityChoice {
        self.inner.conquered_city_choice(g, p, c, q)
    }
    fn disband_acquired_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.inner.disband_acquired_city(g, p, c)
    }
    fn keep_captured_unit(&self, g: &Game, p: PlayerId, unit: UnitType, plot: PlotIdx) -> bool {
        self.inner.keep_captured_unit(g, p, unit, plot)
    }
    fn accept_unit(&self, g: &Game, p: PlayerId, unit: UnitId) -> bool {
        self.inner.accept_unit(g, p, unit)
    }
    fn judge_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> ffh_core::controller::OfferVerdict {
        self.inner.judge_offer(g, p, from, they_give, we_give)
    }
    fn trade_value(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<i32> {
        self.inner.trade_value(g, p, other, item, p_gets)
    }
    fn trade_refusal(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData) -> Option<String> {
        self.inner.trade_refusal(g, p, other, item)
    }
    fn trade_note(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<String> {
        self.inner.trade_note(g, p, other, item, p_gets)
    }
    fn take_control(&self, g: &Game, p: PlayerId, new: PlayerId) -> bool {
        self.inner.take_control(g, p, new)
    }
    fn crusade_pledge(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId) -> Option<ffh_core::crusade::Pledge> {
        self.inner.crusade_pledge(g, p, c)
    }
    fn crusade_draft_pick(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
        self.inner.crusade_draft_pick(g, p, c, budget, offered)
    }
    fn consider_loan(&self, g: &Game, p: PlayerId, proposal: &ffh_core::crusade::loan::LoanProposal) -> ffh_core::crusade::loan::LoanAnswer {
        self.inner.consider_loan(g, p, proposal)
    }
    fn choose_loan_units(&self, g: &Game, p: PlayerId, terms: &ffh_core::crusade::loan::LoanTerms) -> Vec<UnitId> {
        self.inner.choose_loan_units(g, p, terms)
    }
    fn choose_free_promotion(&self, g: &Game, p: PlayerId, u: UnitId, options: &[PromotionType]) -> Option<PromotionType> {
        self.inner.choose_free_promotion(g, p, u, options)
    }
    fn choose_promotion(&self, g: &Game, u: UnitId) -> Option<PromotionType> {
        self.inner.choose_promotion(g, u)
    }
    fn choose_free_bonus(&self, g: &Game, p: PlayerId, c: CityId, b: BuildingType, options: &[BonusType]) -> Option<BonusType> {
        self.inner.choose_free_bonus(g, p, c, b, options)
    }
    fn choose_specialty(&self, g: &Game, c: CityId) -> Option<usize> {
        self.inner.choose_specialty(g, c)
    }
    fn choose_lair_outcome(&self, g: &Game, p: PlayerId, u: UnitId, tier: ffh_core::ffh::lairs::LairTier, options: &[ffh_core::ffh::lairs::LairOutcome]) -> usize {
        self.inner.choose_lair_outcome(g, p, u, tier, options)
    }
    fn hook(&self, g: &mut Game, h: ffh_core::controller::AiHook) {
        self.inner.hook(g, h)
    }
}

/// A new game with the AI on every slot; the returned `Timed` measures AI time.
pub fn new_game(cfg: &RunConfig) -> (Game, Arc<Timed>) {
    let d = ffh_data::global();
    let mut o = ffh_core::setup::SetupOptions::new(d, cfg.civs, &cfg.world, cfg.seed);
    o.options = cfg.options.iter().map(|name| d.t::<GameOptionType>(name)).collect();
    if let Some(n) = &cfg.speed {
        o.game_speed = d.t(n);
    }
    if let Some(n) = &cfg.handicap {
        o.handicap = d.t(n);
    }
    if let Some(n) = &cfg.climate {
        o.climate = d.t(n);
    }
    if let Some(n) = &cfg.sea_level {
        o.sea_level = d.t(n);
    }
    o.max_turns = cfg.max_turns;
    o.disabled_victories = cfg.disabled_victories.iter().map(|name| d.t::<VictoryType>(name)).collect();
    let mut setup = ffh_core::setup::GameSetup::from_options(d, &o);
    assert!(cfg.force_civs.len() <= cfg.civs, "more forced civilizations than civ slots");
    for (slot, name) in cfg.force_civs.iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        let leaders: Vec<LeaderHeadType> = d.leader_heads.keys().filter(|&l| d.civilizations[civ].leaders[l]).collect();
        assert!(!leaders.is_empty(), "{name} has no leaders");
        // A slot with a civilization and a leader is left alone by the random civilization pick
        // (`init_random_civilizations`), which still avoids it for the other slots.
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = Some(leaders[cfg.seed as usize % leaders.len()]);
    }
    // FFH_PLAYER_HANDICAP=<slot>:HANDICAP_X,...: per-slot handicap (`CvInitCore::getHandicap`),
    // for head-to-head runs that give one side an easier difficulty.
    if let Ok(v) = std::env::var("FFH_PLAYER_HANDICAP") {
        for item in v.split(',').filter(|s| !s.is_empty()) {
            let (slot, name) = item.split_once(':').expect("FFH_PLAYER_HANDICAP: <slot>:HANDICAP_X,...");
            let slot: usize = slot.trim().parse().expect("FFH_PLAYER_HANDICAP: slot number");
            setup.players[slot].handicap = Some(d.t::<HandicapType>(name.trim()));
        }
    }
    if let Some(name) = &cfg.leader {
        let leader = d.t::<LeaderHeadType>(name);
        let playable = |c: CivilizationType| d.civilizations[c].playable && !d.civilizations[c].base.graphical_only;
        let civ = match cfg.force_civs.first() {
            Some(c) => d.t::<CivilizationType>(c),
            None => d.civilizations.keys().find(|&c| playable(c) && d.civilizations[c].leaders[leader]).unwrap_or_else(|| panic!("{name} leads no playable civilization")),
        };
        assert!(d.civilizations[civ].leaders[leader], "{name} does not lead {}", d.type_name(civ));
        setup.players[0].civ = Some(civ);
        setup.players[0].leader = Some(leader);
    }
    let mut g = Game::new(d, setup);
    g.handicap = o.handicap;
    match &cfg.map {
        // As `ffh-play` builds a game: the setup's name (saved, it restores the script on load)
        // and the script.
        Some(name) => {
            g.setup.map_script = name.clone();
            g.map_script = ffh_core::mapscript::map_script_named(name).unwrap_or_else(|| panic!("unknown map type {name}"));
        }
        None => g.map_script = Arc::new(FractalMapScript::default()),
    }
    let timed = Arc::new(Timed::new(ffh_ai::ai_controller()));
    let mut ai: ControllerRef = timed.clone();
    if std::env::var_os("FFH_CPPAI_CITIZENS").is_some() {
        ai = Arc::new(CppCitizens { inner: ai, cai: ffh_cppai::Cai::new(cfg.seed) });
    }
    for p in g.player_ids() {
        g.controllers[p] = ai.clone();
    }
    // FFH_CPPAI=<player>,<player>,... | all | even | odd (barbarians: `barb`): those players are
    // played by the port of the FFH2 C++ AI (ffh-cppai) instead of ffh-ai.
    if let Ok(v) = std::env::var("FFH_CPPAI") {
        let cppai = ffh_cppai::cppai_controller(cfg.seed);
        let barb = g.barbarian_player();
        for p in g.player_ids() {
            let on = v.split(',').any(|s| match s.trim() {
                "all" => p != barb,
                "even" => p != barb && p.0 % 2 == 0,
                "odd" => p != barb && p.0 % 2 == 1,
                "barb" => p == barb,
                n => n.parse::<u8>().ok() == Some(p.0),
            });
            if on {
                g.controllers[p] = cppai.clone();
            }
        }
    }
    if let Some(f) = cfg.free_rider {
        g.controllers[PlayerId(f)] = Arc::new(FreeRider { inner: ai.clone() });
    }
    g.autorun = true;
    // FFH_TELEMETRY=1: record what the players do and why (ffh_core::telemetry, docs/TELEMETRY.md;
    // `ffh stats` adds the aggregates as "telemetry"). FFH_TELEMETRY_FILE=<path> also writes
    // every event to that file, one JSON object per line.
    let tel_file = std::env::var("FFH_TELEMETRY_FILE").ok();
    if tel_file.is_some() || std::env::var_os("FFH_TELEMETRY").is_some() {
        let events = tel_file.map(|f| {
            let file = std::fs::File::create(&f).unwrap_or_else(|e| panic!("FFH_TELEMETRY_FILE {f}: {e}"));
            Box::new(std::io::BufWriter::new(file)) as Box<dyn std::io::Write + Send>
        });
        g.telemetry = ffh_core::telemetry::Telemetry::new(events);
    }
    // FFH_LOG=1 (all players) or FFH_LOG=<player id>: print the game log as it is written.
    if std::env::var("FFH_LOG").is_ok() {
        g.log.enabled = true;
    }
    g.game_init();
    (g, timed)
}

/// Runs `game.update()` until `cfg.turns` turns have been played or the game ends.
/// Returns one record per completed game turn.
pub fn autoplay(g: &mut Game, cfg: &RunConfig) -> Vec<TurnStat> {
    autoplay_with(g, cfg, |_, _| {})
}

/// [`autoplay`], calling `on_turn` after every completed game turn.
pub fn autoplay_with(g: &mut Game, cfg: &RunConfig, on_turn: impl FnMut(&Game, &TurnStat)) -> Vec<TurnStat> {
    play(g, cfg, on_turn).stats
}

/// When a game counts as decided for testing purposes ("clear supremacy"), on team scores (the
/// team's share of the world, score v2: docs/SCORE.md).
#[derive(Clone, Copy, Debug)]
pub struct SupremacyRule {
    /// Leader's score as a percentage of the runner-up's (200 = twice).
    pub ratio_pct: i64,
    /// Consecutive turns the leader must keep that margin.
    pub hold_turns: i32,
    /// Margins before this game turn don't count (early leads are small and still reverse).
    pub min_turn: i32,
}

/// Default: 1.5x the runner-up's score (share of the world) held 30 turns, counted from turn
/// 200: on 36 full games it fired in 15, median turn 440, and named the full-game winner in 13.
/// (Calibrated at normal speed, 4-9 civs; docs/SCORE.md has the alternatives: from turn 150 it
/// is right in 12 of 15, 1.4x held 50 turns in 15 of 18, 2x almost never fires.)
impl Default for SupremacyRule {
    fn default() -> Self {
        SupremacyRule { ratio_pct: 150, hold_turns: 30, min_turn: 200 }
    }
}

/// How an autoplay run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The turn cap was reached with no decision.
    TurnLimit,
    /// The rules ended the game (`winner` is None for a time end without a single winner).
    Victory { turn: i32, winner: Option<TeamId>, victory: Option<VictoryType> },
    /// Only one civ team (not counting barbarians) is left alive.
    LastStanding { turn: i32, team: TeamId },
    /// One team kept `ratio_pct` of the runner-up's score for `hold_turns` turns.
    Supremacy { turn: i32, team: TeamId, since: i32 },
}

/// Result of [`play`].
pub struct Played {
    pub stats: Vec<TurnStat>,
    pub outcome: Outcome,
}

/// Score of each alive civ team (sum of its alive members' `world_scores`, basis points of the
/// world; the teams sum to 10000), barbarians excluded, by team id.
pub fn team_scores(g: &Game) -> Vec<(TeamId, i64)> {
    let barb = g.barbarian_team();
    let scores = g.world_scores();
    let mut out: Vec<(TeamId, i64)> = Vec::new();
    for p in g.civ_player_ids() {
        let pl = &g.players[p];
        if !pl.alive || pl.team == barb || g.player_is_crusade_host(p) {
            continue;
        }
        let score = scores[p.idx()] as i64;
        match out.iter_mut().find(|(t, _)| *t == pl.team) {
            Some(e) => e.1 += score,
            None => out.push((pl.team, score)),
        }
    }
    out.sort_by_key(|&(t, _)| t);
    out
}

/// Tracks [`SupremacyRule`] turn by turn.
#[derive(Default)]
pub struct SupremacyTracker {
    rule: SupremacyRule,
    leader: Option<TeamId>,
    since: i32,
}

impl SupremacyTracker {
    pub fn new(rule: SupremacyRule) -> Self {
        SupremacyTracker { rule, leader: None, since: 0 }
    }

    /// Call after each completed game turn; returns the outcome once the game is decided.
    pub fn observe(&mut self, g: &Game) -> Option<Outcome> {
        let turn = g.game_turn();
        let scores = team_scores(g);
        if scores.len() == 1 {
            return Some(Outcome::LastStanding { turn, team: scores[0].0 });
        }
        let mut sorted = scores.clone();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let (Some(&(lead, top)), Some(&(_, second))) = (sorted.first(), sorted.get(1)) else { return None };
        if turn >= self.rule.min_turn && top * 100 >= second.max(1) * self.rule.ratio_pct {
            if self.leader != Some(lead) {
                self.leader = Some(lead);
                self.since = turn;
            }
            if turn - self.since >= self.rule.hold_turns {
                return Some(Outcome::Supremacy { turn, team: lead, since: self.since });
            }
        } else {
            self.leader = None;
        }
        None
    }
}

/// Plays until `cfg.turns` turns, the end of the game, or (with `cfg.until_supremacy`) clear
/// supremacy, calling `on_turn` after every completed game turn.
pub fn play(g: &mut Game, cfg: &RunConfig, mut on_turn: impl FnMut(&Game, &TurnStat)) -> Played {
    let mut tracker = SupremacyTracker::new(SupremacyRule::default());
    let mut outcome = Outcome::TurnLimit;
    let mut stats = Vec::new();
    let end_turn = g.game_turn() + cfg.turns;
    let mut turn = g.game_turn();
    let mut t0 = Instant::now();
    let mut c0 = thread_cpu();
    // Safety net against a stuck turn (a player that never finishes): C++ would hang too.
    let mut updates_this_turn = 0u64;
    while g.game_state == GameStateType::GAMESTATE_ON && g.game_turn() < end_turn {
        g.update();
        updates_this_turn += 1;
        if g.log.enabled && !g.log.entries.is_empty() {
            let filter: Option<u8> = std::env::var("FFH_LOG").ok().and_then(|v| v.parse().ok());
            for e in g.log.entries.drain(..) {
                if filter.map_or(true, |f| e.player == Some(f)) {
                    eprintln!("LOG t{} p{:?}: {}", e.turn, e.player, e.text);
                }
            }
        }
        if g.game_turn() != turn && cfg.crusade_calls.contains(&g.game_turn()) {
            inject_crusade_call(g);
        }
        if g.game_turn() != turn {
            let (elapsed, cpu) = (t0.elapsed(), thread_cpu().saturating_sub(c0));
            let stat = TurnStat { turn, elapsed, cpu, checksum: g.calculate_sync_checksum(), units: g.units.len(), cities: g.cities.len() };
            if cfg.verbose {
                println!(
                    "turn {:4}  {:8.2} ms  cpu {:8.2} ms  units {:5}  cities {:4}  checksum {:08x}",
                    stat.turn,
                    stat.elapsed.as_secs_f64() * 1000.0,
                    stat.cpu.as_secs_f64() * 1000.0,
                    stat.units,
                    stat.cities,
                    stat.checksum as u32
                );
            }
            on_turn(g, &stat);
            stats.push(stat);
            if cfg.report_every > 0 && (turn + 1) % cfg.report_every == 0 {
                print!("{}", report(g));
            }
            turn = g.game_turn();
            t0 = Instant::now();
            c0 = thread_cpu();
            updates_this_turn = 0;
            if cfg.until_supremacy && g.game_state == GameStateType::GAMESTATE_ON {
                if let Some(o) = tracker.observe(g) {
                    outcome = o;
                    break;
                }
            }
        } else if updates_this_turn > 100_000 {
            for p in g.player_ids() {
                if !g.players[p].alive || !g.players[p].turn_active {
                    continue;
                }
                for &grp in &g.players[p].groups {
                    if g.group_ready_to_move(grp, true) || g.group_is_busy(grp) {
                        let head = g.group_get_head_unit(grp);
                        eprintln!(
                            "stuck: player {} group {:?} units {} head {:?} ({}) ai {:?} missions {:?} activity {:?} busy {} moves {:?}",
                            p.0,
                            grp,
                            g.groups[grp].units.len(),
                            head,
                            head.map_or("-".into(), |h| g.d.units[g.units[h].unit_type].base.type_.clone()),
                            head.and_then(|h| g.units[h].ai_type),
                            g.groups[grp].mission_queue.iter().map(|m| m.mission_type).collect::<Vec<_>>(),
                            g.groups[grp].activity_type,
                            g.group_is_busy(grp),
                            head.map(|h| g.unit_moves_left(h))
                        );
                    }
                }
            }
            panic!("turn {turn} did not finish after {updates_this_turn} updates (a player never ends its turn)");
        }
    }
    if g.game_state != GameStateType::GAMESTATE_ON {
        outcome = Outcome::Victory { turn: g.game_turn(), winner: g.winner, victory: g.victory };
    }
    Played { stats, outcome }
}

/// One line describing `outcome` (civ names of the deciding team's members).
pub fn describe_outcome(g: &Game, outcome: &Outcome) -> String {
    let team_name = |t: TeamId| {
        let names: Vec<String> = g
            .player_ids()
            .into_iter()
            .filter(|&p| g.players[p].team == t && g.players[p].ever_alive)
            .map(|p| g.player_get_civilization_type(p).map_or("?".to_string(), |c| g.d.civilizations[c].base.type_.trim_start_matches("CIVILIZATION_").to_string()))
            .collect();
        format!("team {} ({})", t.0, names.join("+"))
    };
    match outcome {
        Outcome::TurnLimit => "no decision before the turn limit".to_string(),
        Outcome::Victory { turn, winner, victory } => format!(
            "game over at turn {turn}: {} by {}",
            // Several teams win the Armageddon ending together, or none (docs/ARMAGEDDON_ENDING.md).
            match (g.winners.len(), winner) {
                (0, None) => "no winner".to_string(),
                (0 | 1, Some(w)) => team_name(*w),
                _ => g.winners.iter().copied().map(team_name).collect::<Vec<_>>().join(", "),
            },
            victory.map_or("time".to_string(), |v| g.d.victories[v].base.type_.clone())
        ),
        Outcome::LastStanding { turn, team } => format!("last civ standing at turn {turn}: {}", team_name(*team)),
        Outcome::Supremacy { turn, team, since } => {
            format!("clear supremacy at turn {turn}: {} has held 1.5x the runner-up's share of the world since turn {since}", team_name(*team))
        }
    }
}

/// Per alive player: research, gold, techs, units by AI role, and each city's size and
/// production (a diagnostic for AI work).
pub fn report(g: &Game) -> String {
    let d = g.d;
    let mut out = format!("== report at turn {} ==\n", g.game_turn());
    for p in g.player_ids() {
        let pl = &g.players[p];
        if !pl.alive {
            continue;
        }
        let civ = g.player_get_civilization_type(p).map_or("?".to_string(), |c| d.civilizations[c].base.type_.clone());
        let techs = g.teams[pl.team].has_tech.iter().filter(|&&b| b).count();
        let research = g.player_get_current_research(p).map_or("-".to_string(), |t| d.techs[t].base.type_.clone());
        out += &format!(
            "  {:2} {} techs={} research={} (+{}/turn) gold={} rate={:+} sliders={:?} cities={} pop={} units={}\n",
            p.0,
            civ,
            techs,
            research,
            g.player_calculate_research_rate(p, None),
            pl.gold,
            g.player_calculate_gold_rate(p),
            pl.commerce_percent,
            pl.cities.len(),
            pl.total_population,
            pl.units.len()
        );
        out += &format!(
            "     costs: units {} supply {} maintenance {} civics {} inflation {}% -> {}; commerce gold {} research {}\n",
            g.player_calculate_unit_cost(p),
            g.player_calculate_unit_supply(p),
            g.player_get_total_maintenance(p),
            g.player_get_civic_upkeep(p, None, false),
            g.player_calculate_inflation_rate(p),
            g.player_calculate_inflated_costs(p),
            g.player_get_commerce_rate(p, CommerceType::COMMERCE_GOLD),
            g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH)
        );
        let mut roles: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for &u in &pl.units {
            let role = g.units[u].ai_type.map_or("NONE".to_string(), |a| unit_ai_name(a).to_string());
            *roles.entry(role).or_default() += 1;
        }
        out += "     units:";
        for (r, n) in &roles {
            out += &format!(" {r}={n}");
        }
        out += "\n";
        // Improvements on owned plots (worked ones counted separately) and civics.
        let mut imps: std::collections::BTreeMap<String, (usize, usize)> = std::collections::BTreeMap::new();
        for (q, plot) in g.map.plots.iter().enumerate() {
            if plot.owner != Some(p) {
                continue;
            }
            if let Some(i) = plot.improvement_type {
                let e = imps.entry(d.improvements[i].base.type_.trim_start_matches("IMPROVEMENT_").to_string()).or_default();
                e.0 += 1;
                if g.plot_is_being_worked(ffh_core::ids::PlotIdx::from_usize(q)) {
                    e.1 += 1;
                }
            }
        }
        out += "     improvements (worked):";
        for (name, (n, w)) in &imps {
            out += &format!(" {name}={n}({w})");
        }
        out += "\n     civics:";
        for o in d.civic_options.keys() {
            if let Some(c) = pl.civics[o] {
                out += &format!(" {}", d.civics[c].base.type_.trim_start_matches("CIVIC_"));
            }
        }
        out += "\n";
        for &c in &pl.cities {
            let city = &g.cities[c];
            let prod = if let Some(u) = g.city_production_unit(c) {
                d.units[u].base.type_.clone()
            } else if let Some(b) = g.city_production_building(c) {
                d.buildings[b].base.type_.clone()
            } else {
                city.order_queue.first().map_or("-".to_string(), |o| format!("{:?}", o.order_type))
            };
            let happy = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
            let health = g.city_good_health(c) - g.city_bad_health(c, false, 0);
            out += &format!(
                "     city {} size={} food={:+} ({}/{}) yields={:?} commerce={:?} trade={}x{} happy={:+} health={:+} prod={} ({}/{})\n",
                city.name,
                city.population,
                g.city_food_difference(c, true),
                city.food,
                g.city_growth_threshold(c),
                [0, 1, 2].map(|y| g.city_yield_rate(c, YieldType::from_usize(y))),
                [0, 1, 2, 3].map(|k| g.city_commerce_rate(c, CommerceType::from_usize(k))),
                g.city_routes_from(c).len() + g.city_routes_into(c).len(),
                city.trade_yield[2],
                happy,
                health,
                prod,
                if city.order_queue.is_empty() { 0 } else { g.city_production(c) },
                if city.order_queue.is_empty() { 0 } else { g.city_production_needed(c) }
            );
        }
    }
    out
}

fn unit_ai_name(a: UnitAIType) -> &'static str {
    const NAMES: [&str; 13] = [
        "UNKNOWN", "ANIMAL", "SETTLE", "WORKER", "ATTACK", "ATTACK_CITY", "COLLATERAL", "PILLAGE", "RESERVE", "COUNTER",
        "CITY_DEFENSE", "CITY_COUNTER", "CITY_SPECIAL",
    ];
    NAMES.get(a.i() as usize).copied().unwrap_or("OTHER")
}

/// A score in basis points as a percentage with one decimal (2537 -> "25.4%").
pub fn format_score(bp: i32) -> String {
    format!("{:.1}%", bp as f64 / 100.0)
}

/// One line per player: civ, cities, population, units, gold, score (share of the world, with
/// the fair share 100/N % of the N alive civs; barbarians have no score), legacy FFH2 score.
pub fn summary(g: &Game) -> String {
    let d = g.d;
    let scores = g.world_scores();
    let alive_civs = g.civ_player_ids().filter(|&p| g.players[p].alive).count().max(1);
    let mut out = format!("  score = share of the world's people, land and knowledge; fair share {:.1}%\n", 100.0 / alive_civs as f64);
    for p in g.player_ids() {
        let pl = &g.players[p];
        if !pl.ever_alive {
            continue;
        }
        let civ = g.player_get_civilization_type(p).map_or("?".to_string(), |c| d.civilizations[c].base.type_.clone());
        let score = if g.player_is_barbarian(p) {
            String::new()
        } else {
            format!(" score={:>6} legacy={}", format_score(scores[p.idx()]), g.player_legacy_score(p))
        };
        out += &format!(
            "  {:2} {:28} alive={:5} cities={:3} pop={:4} units={:4} gold={:5}{}\n",
            p.0,
            civ,
            pl.alive,
            pl.cities.len(),
            pl.total_population,
            pl.units.len(),
            pl.gold,
            score
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same seed, same game: every per-turn sync checksum must match.
    #[test]
    fn same_seed_same_game() {
        let cfg = RunConfig { seed: 7, civs: 3, world: "WORLDSIZE_TINY".into(), turns: 20, verbose: false, report_every: 0, options: Vec::new(), until_supremacy: false, ..RunConfig::default() };
        let (mut a, _) = new_game(&cfg);
        let sa = autoplay(&mut a, &cfg);
        let (mut b, _) = new_game(&cfg);
        let sb = autoplay(&mut b, &cfg);
        assert_eq!(sa.len(), sb.len());
        for (x, y) in sa.iter().zip(sb.iter()) {
            assert_eq!((x.turn, x.checksum), (y.turn, y.checksum), "games diverged at turn {}", x.turn);
        }
    }

    /// A game's scratch copy (`Game::scratch_copy`, the copy a battle forecast makes its summons
    /// in) is the game a save and a load make: the same save bytes and checksum, a played game.
    #[test]
    fn a_scratch_copy_is_the_loaded_save() {
        let cfg = RunConfig { seed: 7, civs: 3, world: "WORLDSIZE_TINY".into(), turns: 40, ..RunConfig::default() };
        let (mut g, _) = new_game(&cfg);
        autoplay(&mut g, &cfg);
        let bytes = g.save();
        let copy = g.scratch_copy();
        assert!(copy.save() == bytes, "the copy saves as the game");
        let loaded = Game::load(g.d, &bytes).unwrap();
        assert_eq!(copy.calculate_sync_checksum(), loaded.calculate_sync_checksum());
        assert_eq!(copy.controllers.len(), loaded.controllers.len());
        assert_eq!(copy.units.next_id(), loaded.units.next_id());
        assert!(!copy.telemetry.on());
    }

    /// The checksum at each turn boundary of game `g` until turn `turns` ends.
    fn boundary_checksums(g: &mut Game, turns: i32) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        while g.game_state == GameStateType::GAMESTATE_ON && out.len() < turns as usize {
            g.update();
            if g.at_turn_boundary() {
                out.push((g.game_turn(), g.calculate_sync_checksum()));
            }
        }
        out
    }

    /// A game `ffh-play` builds for an observer (a spectator watching the AI) is the game `ffh
    /// autoplay` plays with the arguments a spectator's flag quotes for it
    /// (`ffh_play::flag::ffh_args`): the same checksum at every turn boundary, also with every
    /// custom-game setting away from its default.
    #[test]
    fn observed_games_are_the_autoplay_games_flags_quote() {
        let d = ffh_data::global();
        let setups = [
            r#"{"seed": 3, "opponents": 3, "world": "WORLDSIZE_TINY"}"#,
            r#"{"seed": 5, "opponents": 2, "world": "WORLDSIZE_DUEL", "civ": "CIVILIZATION_SHEAIM", "speed": "GAMESPEED_QUICK",
                "handicap": "HANDICAP_MONARCH", "climate": "CLIMATE_ARID", "sea_level": "SEALEVEL_HIGH",
                "options": ["GAMEOPTION_RAGING_BARBARIANS"], "disabled_victories": ["VICTORY_DOMINATION"], "max_turns": 300}"#,
            r#"{"seed": 7, "opponents": 2, "world": "WORLDSIZE_DUEL", "leader": "LEADER_SABATHIEL"}"#,
        ];
        for setup in setups {
            let mut ng = ffh_play::NewGame::from_json(d, &ffh_play::Json::parse(setup).unwrap()).unwrap();
            ng.observe = true;
            let args: Vec<String> = ffh_play::flag::ffh_args(d, &ng).split_whitespace().map(String::from).collect();
            let cfg = crate::parse_run_config(&args);
            let (mut a, _) = new_game(&cfg);
            let want = boundary_checksums(&mut a, 25);
            assert_eq!(want.len(), 25, "{setup}: the game ended early");

            let opts = ffh_play::SessionOptions { journal: false, ..ffh_play::SessionOptions::default() };
            let mut s = ffh_play::Session::new_game(&ng, Arc::new(ffh_play::human::AdvisorAnswerer), opts).unwrap();
            let mut got = Vec::new();
            assert_eq!(s.advance(&mut |_| {}), ffh_play::Stop::Human, "{setup}: stops at the start");
            while got.len() < want.len() {
                s.execute(&ffh_play::Command::AutoPlay { turns: 1 }).unwrap();
                assert_eq!(s.advance(&mut |_| {}), ffh_play::Stop::Human, "{setup}");
                assert!(s.g.at_turn_boundary(), "{setup}: an observed game stops at turn boundaries");
                got.push((s.g.game_turn(), s.g.calculate_sync_checksum()));
            }
            assert_eq!(got, want, "{setup}: `ffh {}`", args.join(" "));
        }
    }

    /// A game played until supremacy stops early with a decision, and never before the rule's
    /// minimum turn.
    #[test]
    fn until_supremacy_stops_with_a_decision() {
        let cfg = RunConfig { civs: 2, world: "WORLDSIZE_DUEL".into(), turns: 400, until_supremacy: true, ..RunConfig::default() };
        let (mut g, _) = new_game(&cfg);
        let played = play(&mut g, &cfg, |_, _| {});
        match played.outcome {
            Outcome::Supremacy { turn, since, .. } => {
                assert!(since >= SupremacyRule::default().min_turn);
                assert!(turn - since >= SupremacyRule::default().hold_turns);
                assert_eq!(played.stats.last().map(|s| s.turn + 1), Some(turn));
            }
            Outcome::TurnLimit => assert_eq!(played.stats.len(), 400),
            Outcome::Victory { .. } | Outcome::LastStanding { .. } => {}
        }
    }

    /// Alive civs' scores sum to the whole world (10000) with at least 1 each, every turn.
    fn assert_world_shares(g: &Game) {
        let s = g.world_scores();
        let alive: Vec<PlayerId> = g.civ_player_ids().filter(|&p| g.players[p].alive).collect();
        assert_eq!(alive.iter().map(|&p| s[p.idx()]).sum::<i32>(), 10_000, "turn {}: {s:?}", g.game_turn());
        assert!(alive.iter().all(|&p| s[p.idx()] >= 1), "turn {}: {s:?}", g.game_turn());
        assert_eq!(team_scores(g).iter().map(|&(_, v)| v).sum::<i64>(), 10_000);
    }

    /// Score v2 in a real game: a share of the world every turn, cached by the rules at turn
    /// boundaries, and a saved game resumes with the same scores, checksums and saves.
    #[test]
    fn score_is_a_share_of_the_world_and_resumes_from_a_save() {
        let cfg = RunConfig { seed: 11, civs: 4, world: "WORLDSIZE_TINY".into(), turns: 40, ..RunConfig::default() };
        let (mut g, _) = new_game(&cfg);
        autoplay_with(&mut g, &cfg, |g, _| assert_world_shares(g));
        // Finish the turn in progress: at a turn boundary the cache is fresh after update_score.
        while !g.at_turn_boundary() {
            g.update();
        }
        g.update_score(true);
        let fresh = g.world_scores();
        for p in g.civ_player_ids() {
            assert_eq!(g.player_score[p], fresh[p.idx()]);
            assert_eq!(g.player_calculate_score(p, false, false), fresh[p.idx()]);
        }
        // The team leader holds more than a fair share.
        let n = g.civ_player_ids().filter(|&p| g.players[p].alive).count() as i32;
        assert!(g.team_score[g.rank_team[0]] >= 10_000 / n);

        let bytes = g.save();
        let mut h = Game::load(g.d, &bytes).expect("load");
        assert!(h.save() == bytes, "save(load(save)) differs");
        assert_eq!(h.world_scores(), fresh);
        assert_eq!((&h.player_score, &h.team_score, &h.rank_player), (&g.player_score, &g.team_score, &g.rank_player));
        let ai = ffh_ai::ai_controller();
        for p in h.player_ids() {
            h.controllers[p] = ai.clone();
        }
        let more = RunConfig { turns: 10, ..cfg };
        let sa = autoplay_with(&mut g, &more, |g, _| assert_world_shares(g));
        let sb = autoplay(&mut h, &more);
        assert_eq!(sa.len(), sb.len());
        for (x, y) in sa.iter().zip(sb.iter()) {
            assert_eq!((x.turn, x.checksum), (y.turn, y.checksum), "resumed game diverged at turn {}", x.turn);
        }
        while !g.at_turn_boundary() {
            g.update();
        }
        while !h.at_turn_boundary() {
            h.update();
        }
        assert!(g.save() == h.save(), "later saves differ");
        assert_eq!(g.players[PlayerId(0)].score_history, h.players[PlayerId(0)].score_history);
    }

    /// The supremacy rule reads team sums of the share of the world.
    #[test]
    fn supremacy_rule_defaults() {
        let r = SupremacyRule::default();
        assert_eq!((r.ratio_pct, r.hold_turns, r.min_turn), (150, 30, 200));
    }

    /// Different seeds should give different games.
    /// `--map` sets the script and the setup's name, and a save keeps the map type.
    #[test]
    fn the_map_type_is_set_and_saved() {
        let cfg = RunConfig { seed: 3, civs: 2, world: "WORLDSIZE_TINY".into(), turns: 1, map: Some("Erebus".into()), ..RunConfig::default() };
        let (g, _) = new_game(&cfg);
        assert_eq!((g.map_script.name(), g.setup.map_script.as_str()), ("Erebus", "Erebus"));
        let h = Game::load(g.d, &g.save()).expect("load");
        assert_eq!(h.map_script.name(), "Erebus");
        let (f, _) = new_game(&RunConfig { map: None, ..cfg });
        assert_eq!((f.map_script.name(), f.setup.map_script.as_str()), ("Fractal", "Fractal"));
    }

    #[test]
    fn forced_civ_takes_the_first_slot() {
        let d = ffh_data::global();
        for seed in [1, 2] {
            let cfg = RunConfig { seed, civs: 3, world: "WORLDSIZE_TINY".into(), turns: 1, force_civs: vec!["CIVILIZATION_SHEAIM".into()], ..RunConfig::default() };
            let (g, _) = new_game(&cfg);
            let p0 = PlayerId(0);
            let sheaim = d.t::<CivilizationType>("CIVILIZATION_SHEAIM");
            assert_eq!(g.player_get_civilization_type(p0), Some(sheaim));
            let leader = g.player_get_leader_type(p0).expect("a leader");
            assert!(d.civilizations[sheaim].leaders[leader]);
            // The random picks avoid the forced civilization.
            assert!(g.civ_player_ids().into_iter().filter(|&p| p != p0).all(|p| g.player_get_civilization_type(p) != Some(sheaim)));
        }
    }

    #[test]
    fn different_seed_different_game() {
        let cfg1 = RunConfig { seed: 1, civs: 3, world: "WORLDSIZE_TINY".into(), turns: 5, verbose: false, report_every: 0, options: Vec::new(), until_supremacy: false, ..RunConfig::default() };
        let cfg2 = RunConfig { seed: 2, ..RunConfig { civs: 3, world: "WORLDSIZE_TINY".into(), turns: 5, verbose: false, report_every: 0, seed: 0, options: Vec::new(), until_supremacy: false, ..RunConfig::default() } };
        let (mut a, _) = new_game(&cfg1);
        let (mut b, _) = new_game(&cfg2);
        let sa = autoplay(&mut a, &cfg1);
        let sb = autoplay(&mut b, &cfg2);
        assert_ne!(sa.last().map(|s| s.checksum), sb.last().map(|s| s.checksum));
    }
}

/// Detailed city view for one player: every plot of every city (worked or not) with terrain,
/// feature, bonus, improvement, route and yields.
pub fn inspect(g: &Game, p: PlayerId) -> String {
    let d = g.d;
    let mut out = String::new();
    let name = |s: &str| s.split('_').skip(1).collect::<Vec<_>>().join("_");
    for &c in &g.players[p].cities {
        let city = &g.cities[c];
        out += &format!(
            "city {} size {} yields {:?} food {:+} happy {:+} health {:+} prod {:?} specialists {:?}\n",
            city.name,
            city.population,
            [0, 1, 2].map(|y| g.city_yield_rate(c, YieldType::from_usize(y))),
            g.city_food_difference(c, true),
            g.city_happy_level(c) - g.city_unhappy_level(c, 0),
            g.city_good_health(c) - g.city_bad_health(c, false, 0),
            city.order_queue.first().map(|o| (o.order_type, o.data1)),
            city.specialist_count.iter().enumerate().filter(|(_, &n)| n > 0).map(|(s, &n)| (name(&d.specialists[SpecialistType::from_usize(s)].base.type_), n)).collect::<Vec<_>>()
        );
        for i in 0..ffh_core::defs::NUM_CITY_PLOTS {
            let Some(q) = g.city_index_plot(c, i) else { continue };
            let pl = &g.map.plots[q];
            if pl.working_city != Some(c) {
                continue;
            }
            out += &format!(
                "   {} {:>2} {:?} {:?} {:<10} {:<14} {:<12} {:<18} {}\n",
                if city.working_plot[i] { "W" } else { " " },
                i,
                pl.yields,
                pl.plot_type,
                pl.terrain_type.map_or("-".into(), |t| name(&d.terrains[t].base.type_)),
                pl.feature_type.map_or("-".into(), |f| name(&d.features[f].base.type_)),
                pl.bonus_type.map_or("-".into(), |b| name(&d.bonuses[b].base.type_)),
                pl.improvement_type.map_or("-".into(), |m| name(&d.improvements[m].base.type_)),
                if pl.route_type.is_some() { "road" } else { "" }
            );
        }
    }
    out

}

/// One dissolved crusade as a JSON line (`ffh autoplay`; the self-play measures of
/// docs/CRUSADE.md are computed from these by `scripts/crusade_metrics.py`).
pub fn crusade_report_json(r: &ffh_core::crusade::CrusadeReport) -> String {
    let lenders: Vec<String> = r
        .lenders
        .iter()
        .map(|l| {
            format!(
                "{{\"player\":{},\"called\":{},\"obligation\":{},\"refused\":{},\"delivered\":{},\"credit\":{},\"late_credit\":{},\"spoils\":{},\"cities\":{}}}",
                l.player.0, l.called, l.obligation, l.refused, l.delivered, l.credit, l.late_credit, l.spoils, l.cities
            )
        })
        .collect();
    let kind = match r.kind {
        ffh_core::crusade::CrusadeKind::Council(_) => "council",
        ffh_core::crusade::CrusadeKind::Loan { .. } => "loan",
        ffh_core::crusade::CrusadeKind::Direct => "direct",
    };
    format!(
        "crusade {{\"id\":{},\"kind\":\"{}\",\"target\":{},\"start\":{},\"end\":{},\"reason\":\"{:?}\",\"pool\":{},\"wealth\":{},\"delivered\":{},\"engaged\":{},\"refusals\":{},\"lenders\":[{}]}}",
        r.id.0, kind, r.target.0, r.start_turn, r.end_turn, r.reason, r.pool, r.wealth, r.delivered, r.engaged, r.refusals, lenders.join(",")
    )
}

/// A council crusade against the civ team with the largest share of the world, every other
/// alive civ called (the `--crusade-call` measure harness).
fn inject_crusade_call(g: &mut Game) {
    let scores = team_scores(g);
    let Some(&(target, _)) = scores.iter().max_by_key(|&&(t, s)| (s, std::cmp::Reverse(t))) else { return };
    if scores.len() < 3 {
        return;
    }
    let called: Vec<PlayerId> = g.civ_player_ids().filter(|&p| g.players[p].alive && g.players[p].team != target && !g.player_is_crusade_host(p)).collect();
    let rules = g.crusade_rules().clone();
    let (term, deadline) = (ffh_core::crusade::speed_turns(g, rules.term), ffh_core::crusade::speed_turns(g, rules.pledge_deadline));
    let vs = VoteSourceType(0);
    let id = g.crusade_call(ffh_core::crusade::CrusadeKind::Council(vs), target, None, ffh_core::crusade::Objective::Term, term, deadline, &called);
    if std::env::var("FFH_CRUSADE_TRACE").is_ok() {
        eprintln!("t{} crusade call against team {}: {:?}", g.game_turn(), target.0, id);
    }
}

/// The free-rider probe: the AI, but it pledges the minimum to every crusade call.
struct FreeRider {
    inner: ControllerRef,
}

impl Controller for FreeRider {
    fn name(&self) -> &str {
        "free-rider"
    }
    fn play_turn(&self, g: &mut Game, p: PlayerId) {
        self.inner.play_turn(g, p)
    }
    fn choose_production(&self, g: &mut Game, c: CityId) {
        self.inner.choose_production(g, c)
    }
    fn choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.choose_research(g, p)
    }
    fn choose_free_tech(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.choose_free_tech(g, p)
    }
    fn raze_conquered_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.inner.raze_conquered_city(g, p, c)
    }
    fn choose_event(&self, g: &Game, p: PlayerId, t: &EventTriggeredData, options: &[EventType]) -> Option<EventType> {
        self.inner.choose_event(g, p, t, options)
    }
    fn choose_election(&self, g: &Game, p: PlayerId, vs: &VoteSelectionData) -> Option<usize> {
        self.inner.choose_election(g, p, vs)
    }
    fn diplo_vote(&self, g: &Game, p: PlayerId, vote: &VoteSelectionSubData, source: VoteSourceType) -> PlayerVote {
        self.inner.diplo_vote(g, p, vote, source)
    }
    fn consider_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> bool {
        self.inner.consider_offer(g, p, from, they_give, we_give)
    }
    fn attitude(&self, g: &Game, p: PlayerId, towards: PlayerId) -> AttitudeType {
        self.inner.attitude(g, p, towards)
    }
    fn update_automated_group(&self, g: &mut Game, grp: GroupId) -> bool {
        self.inner.update_automated_group(g, grp)
    }
    fn crusade_pledge(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId) -> Option<ffh_core::crusade::Pledge> {
        let _ = (g, p, c);
        Some(ffh_core::crusade::Pledge::Strength(1))
    }
    fn crusade_draft_pick(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
        self.inner.crusade_draft_pick(g, p, c, budget, offered)
    }
    fn consider_loan(&self, g: &Game, p: PlayerId, proposal: &ffh_core::crusade::loan::LoanProposal) -> ffh_core::crusade::loan::LoanAnswer {
        self.inner.consider_loan(g, p, proposal)
    }
    fn choose_loan_units(&self, g: &Game, p: PlayerId, terms: &ffh_core::crusade::loan::LoanTerms) -> Vec<UnitId> {
        self.inner.choose_loan_units(g, p, terms)
    }
    fn govern_cities(&self, g: &mut Game, p: PlayerId) {
        self.inner.govern_cities(g, p)
    }
    fn choose_city_governance(&self, g: &mut Game, p: PlayerId) {
        self.inner.choose_city_governance(g, p)
    }
    fn govern_gained_city(&self, g: &Game, c: CityId) -> bool {
        self.inner.govern_gained_city(g, c)
    }
    fn ai_choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.ai_choose_research(g, p)
    }
    fn conquered_city_choice(&self, g: &Game, p: PlayerId, c: CityId, q: &ffh_core::controller::ConqueredCityQuestion) -> ffh_core::controller::ConqueredCityChoice {
        self.inner.conquered_city_choice(g, p, c, q)
    }
    fn disband_acquired_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.inner.disband_acquired_city(g, p, c)
    }
    fn keep_captured_unit(&self, g: &Game, p: PlayerId, unit: UnitType, plot: PlotIdx) -> bool {
        self.inner.keep_captured_unit(g, p, unit, plot)
    }
    fn accept_unit(&self, g: &Game, p: PlayerId, unit: UnitId) -> bool {
        self.inner.accept_unit(g, p, unit)
    }
    fn take_control(&self, g: &Game, p: PlayerId, new: PlayerId) -> bool {
        self.inner.take_control(g, p, new)
    }
    fn hook(&self, g: &mut Game, h: ffh_core::controller::AiHook) {
        self.inner.hook(g, h)
    }
    fn assign_working_plots(&self, g: &mut Game, c: CityId) -> bool {
        self.inner.assign_working_plots(g, c)
    }
    fn judge_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> ffh_core::controller::OfferVerdict {
        self.inner.judge_offer(g, p, from, they_give, we_give)
    }
    fn trade_value(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<i32> {
        self.inner.trade_value(g, p, other, item, p_gets)
    }
    fn trade_refusal(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData) -> Option<String> {
        self.inner.trade_refusal(g, p, other, item)
    }
    fn trade_note(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<String> {
        self.inner.trade_note(g, p, other, item, p_gets)
    }
    fn choose_free_promotion(&self, g: &Game, p: PlayerId, u: UnitId, options: &[PromotionType]) -> Option<PromotionType> {
        self.inner.choose_free_promotion(g, p, u, options)
    }
    fn choose_promotion(&self, g: &Game, u: UnitId) -> Option<PromotionType> {
        self.inner.choose_promotion(g, u)
    }
    fn choose_free_bonus(&self, g: &Game, p: PlayerId, c: CityId, b: BuildingType, options: &[BonusType]) -> Option<BonusType> {
        self.inner.choose_free_bonus(g, p, c, b, options)
    }
    fn choose_specialty(&self, g: &Game, c: CityId) -> Option<usize> {
        self.inner.choose_specialty(g, c)
    }
    fn choose_lair_outcome(&self, g: &Game, p: PlayerId, u: UnitId, tier: ffh_core::ffh::lairs::LairTier, options: &[ffh_core::ffh::lairs::LairOutcome]) -> usize {
        self.inner.choose_lair_outcome(g, p, u, tier, options)
    }
}

#[cfg(test)]
mod wrapper_tests {
    /// `fn` names declared at the top level of the block that starts at `header`.
    fn fns_in_block(src: &str, header: &str) -> Vec<String> {
        let body = &src[src.find(header).unwrap_or_else(|| panic!("{header:?} not found"))..];
        let mut depth = 0;
        let mut names = Vec::new();
        for line in body.lines() {
            let t = line.trim_start();
            if depth == 1 {
                if let Some(rest) = t.strip_prefix("fn ") {
                    names.push(rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap().to_string());
                }
            }
            depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if depth == 0 && line.contains('}') {
                break;
            }
        }
        names
    }

    /// The CLI's controller wrappers pass every decision on: a method left to the trait default
    /// would silently replace ffh-ai's decision with the default one (the CLI's games would no
    /// longer be the AI's games).
    #[test]
    fn wrappers_forward_every_controller_method() {
        let trait_fns = fns_in_block(include_str!("../../ffh-core/src/controller.rs"), "pub trait Controller");
        assert!(trait_fns.len() >= 20, "parsed {trait_fns:?}");
        let run = include_str!("run.rs");
        for wrapper in ["Timed", "CppCitizens", "FreeRider"] {
            let fns = fns_in_block(run, &format!("impl Controller for {wrapper}"));
            for f in &trait_fns {
                assert!(fns.contains(f), "{wrapper} does not implement Controller::{f}");
            }
        }
    }
}

/// What the far-shore pass did on `g`'s map (docs/NAVAL.md, 9.1), as one JSON object: the far
/// shores and their plots, the flagged bonuses moved, stayed (no plot could hold them) and kept in
/// a start's city radius, the mana nodes added, and per starting landmass the flagged resource
/// types it held before and after.
pub fn far_shores_json(g: &Game) -> String {
    let d = g.d;
    let r = g.far_shore_report().unwrap_or_default();
    let name = |b: BonusType| d.type_name(b).trim_start_matches("BONUS_").to_lowercase();
    let list = |v: Vec<String>| format!("[{}]", v.join(","));
    let shores = list(r.far_shores.iter().map(|(a, n)| format!("{{\"area\":{},\"plots\":{n}}}", a.0)).collect());
    let moved = list(r.moved.iter().map(|(b, _, _)| format!("\"{}\"", name(*b))).collect());
    let stayed = list(r.stayed.iter().map(|(b, _)| format!("\"{}\"", name(*b))).collect());
    let kept = list(r.kept_by_start.iter().map(|(b, _)| format!("\"{}\"", name(*b))).collect());
    // Per starting landmass: the flagged types on it now, and those it lost.
    let mut starts = Vec::new();
    for (a, area) in g.map.areas.iter() {
        if area.water || area.num_starting_plots == 0 {
            continue;
        }
        let mut now: Vec<String> = g.map.plot_ids().filter(|&q| g.map.plots[q].area == Some(a)).filter_map(|q| g.map.plots[q].bonus_type).filter(|&b| d.bonuses[b].far_shore).map(name).collect();
        now.sort();
        now.dedup();
        let mut lost: Vec<String> = r.moved.iter().filter(|(_, from, _)| g.map.plots[*from].area == Some(a)).map(|(b, _, _)| name(*b)).filter(|n| !now.contains(n)).collect();
        lost.sort();
        lost.dedup();
        starts.push(format!("{{\"area\":{},\"starts\":{},\"plots\":{},\"flagged_types\":{},\"types_lost\":{}}}", a.0, area.num_starting_plots, area.num_tiles, list(now.into_iter().map(|n| format!("\"{n}\"")).collect()), list(lost.into_iter().map(|n| format!("\"{n}\"")).collect())));
    }
    format!(
        "{{\"far_shores\":{shores},\"moved\":{moved},\"stayed\":{stayed},\"kept_by_start\":{kept},\"mana\":{},\"mana_wanted\":{},\"start_areas\":{}}}",
        r.mana.len(),
        r.mana_wanted,
        list(starts)
    )
}
