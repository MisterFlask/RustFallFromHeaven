//! New games and take-over (design §2.6): the custom-game settings a human picks
//! ([`NewGame`]), the `Game` they make with the human in slot 0, and the human-play
//! configuration every session applies (active player, player options, autorun off, log on).

use ffh_core::controller::ControllerRef;
use ffh_core::defs::MAX_CIV_PLAYERS;
use ffh_core::game::Game;
use ffh_core::ids::PlayerId;
use ffh_core::mapscript::{map_script_named, MAP_SCRIPT_NAMES};
use ffh_core::setup::{GameSetup, SetupOptions, SlotStatus};
use ffh_data::*;

use crate::json::{FieldError, Json};
use crate::names;

/// The map types a setup accepts, for error messages: `Fractal, Erebus, ErebusTerra, or Marches`.
pub fn map_script_choices() -> String {
    names::or_list(&MAP_SCRIPT_NAMES)
}

/// The new-game screen's settings (design §3). The human plays slot 0 against `opponents` AI
/// civs; `civ`/`leader` `None` means random (FfH's RANDOM_CIVILIZATION pick in `CvGame::init`).
#[derive(Clone, Debug, PartialEq)]
pub struct NewGame {
    pub seed: u32,
    pub opponents: usize,
    pub world: WorldSizeType,
    pub speed: GameSpeedType,
    /// The human's difficulty, which is the game handicap (`CvGame::init(eHandicap)`).
    pub handicap: HandicapType,
    pub climate: ClimateType,
    pub sea_level: SeaLevelType,
    /// Procedural generator selected on the new-game screen.
    pub map_script: String,
    pub options: Vec<GameOptionType>,
    pub disabled_victories: Vec<VictoryType>,
    /// 0 = from the game speed, as the exe does.
    pub max_turns: i32,
    pub civ: Option<CivilizationType>,
    pub leader: Option<LeaderHeadType>,
    /// An AI-only game watched by an observer ([`build_observed_game`]): no human player; slot 0
    /// gets `civ` / `leader` (the civilization the view follows first) and an AI's difficulty,
    /// and `handicap` is the game handicap (the AIs' bonuses), as in `ffh autoplay`.
    pub observe: bool,
    /// The vanilla experience: leaders speak only FFH2's own lines (`diplomacies.jsonc`),
    /// not also the lines each civilization has for each other (`data/text/barks.md`).
    /// Presentation only.
    pub vanilla: bool,
}

impl NewGame {
    /// The defaults: 3 opponents on a small map, quick speed, Noble, temperate,
    /// medium sea level, no options, every victory, random civilization and leader.
    pub fn new(d: &GameData, seed: u32) -> NewGame {
        let o = SetupOptions::new(d, 4, "WORLDSIZE_SMALL", seed);
        NewGame {
            seed,
            opponents: 3,
            world: o.world_size,
            speed: o.game_speed,
            handicap: o.handicap,
            climate: o.climate,
            sea_level: o.sea_level,
            map_script: "Fractal".into(),
            options: Vec::new(),
            disabled_victories: Vec::new(),
            max_turns: 0,
            civ: None,
            leader: None,
            observe: false,
            vanilla: false,
        }
    }

    /// The members of a `setup` object.
    pub const FIELDS: &'static [&'static str] =
        &["seed", "opponents", "world", "speed", "handicap", "climate", "sea_level", "map_script", "options", "disabled_victories", "max_turns", "civ", "leader", "observe", "vanilla"];

    /// Members accepted and ignored: settings the game no longer has, which older clients and
    /// journals still send (`era`).
    pub const IGNORED: &'static [&'static str] = &["era"];

    /// Decodes a `setup` object (every member optional; types by name or index; an unknown
    /// member is an error, so a typo cannot start a game with a default instead).
    pub fn from_json(d: &GameData, j: &Json) -> Result<NewGame, FieldError> {
        let known: Vec<&str> = NewGame::FIELDS.iter().chain(NewGame::IGNORED).copied().collect();
        j.only(&known)?;
        let mut ng = NewGame::new(d, j.get_or("seed", 1u32)?);
        ng.opponents = j.get_or("opponents", ng.opponents)?;
        ng.map_script = j.get_or("map_script", ng.map_script)?;
        if map_script_named(&ng.map_script).is_none() {
            return Err(FieldError::new("map_script", format!("expected {}", map_script_choices())));
        }
        if let Some(v) = names::opt_field(d, j, "world")? {
            ng.world = v;
        }
        if let Some(v) = names::opt_field(d, j, "speed")? {
            ng.speed = v;
        }
        if let Some(v) = names::opt_field(d, j, "handicap")? {
            ng.handicap = v;
        }
        if let Some(v) = names::opt_field(d, j, "climate")? {
            ng.climate = v;
        }
        if let Some(v) = names::opt_field(d, j, "sea_level")? {
            ng.sea_level = v;
        }
        if j.opt_value("options")?.is_some() {
            ng.options = names::list_field(d, j, "options")?;
        }
        if j.opt_value("disabled_victories")?.is_some() {
            ng.disabled_victories = names::list_field(d, j, "disabled_victories")?;
        }
        ng.max_turns = j.get_or("max_turns", 0i32)?;
        ng.civ = names::opt_field(d, j, "civ")?;
        ng.leader = names::opt_field(d, j, "leader")?;
        ng.observe = j.get_or("observe", false)?;
        ng.vanilla = j.get_or("vanilla", false)?;
        Ok(ng)
    }

    /// The canonical form (indices), as the journal header records it.
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "seed" => self.seed,
            "opponents" => self.opponents,
            "world" => Json::idx(self.world),
            "speed" => Json::idx(self.speed),
            "handicap" => Json::idx(self.handicap),
            "climate" => Json::idx(self.climate),
            "sea_level" => Json::idx(self.sea_level),
            "map_script" => self.map_script.clone(),
            "options" => Json::Arr(self.options.iter().map(|&o| Json::idx(o)).collect()),
            "disabled_victories" => Json::Arr(self.disabled_victories.iter().map(|&v| Json::idx(v)).collect()),
            "max_turns" => self.max_turns,
            "civ" => Json::opt_idx(self.civ),
            "leader" => Json::opt_idx(self.leader),
            "observe" => self.observe,
            "vanilla" => self.vanilla,
        }
    }

    /// [`NewGame::to_json`] with type names instead of indices (what a bug report quotes: it
    /// reads the same with another build's data order, and `from_json` takes it back).
    pub fn to_json_names(&self, d: &GameData) -> Json {
        crate::jobj! {
            "seed" => self.seed,
            "opponents" => self.opponents,
            "world" => d.type_name(self.world),
            "speed" => d.type_name(self.speed),
            "handicap" => d.type_name(self.handicap),
            "climate" => d.type_name(self.climate),
            "sea_level" => d.type_name(self.sea_level),
            "map_script" => self.map_script.clone(),
            "options" => Json::Arr(self.options.iter().map(|&o| Json::from(d.type_name(o))).collect()),
            "disabled_victories" => Json::Arr(self.disabled_victories.iter().map(|&v| Json::from(d.type_name(v))).collect()),
            "max_turns" => self.max_turns,
            "civ" => self.civ.map(|c| d.type_name(c).to_string()),
            "leader" => self.leader.map(|l| d.type_name(l).to_string()),
            "observe" => self.observe,
            "vanilla" => self.vanilla,
        }
    }

    /// The civilization and leader of the human slot after resolving a half-given pair: a
    /// leader alone gives its civilization; a civilization alone gets one of its leaders
    /// (picked from the seed, as the exe's "random leader" entry). Errors for an invalid pair.
    pub fn resolve_civ(&self, d: &GameData) -> Result<(Option<CivilizationType>, Option<LeaderHeadType>), String> {
        let playable = |c: CivilizationType| d.civilizations[c].playable && !d.civilizations[c].base.graphical_only;
        match (self.civ, self.leader) {
            (None, None) => Ok((None, None)),
            (Some(c), l) => {
                if !playable(c) {
                    return Err(format!("{} is not playable", d.type_name(c)));
                }
                let leaders: Vec<LeaderHeadType> = d.leader_heads.keys().filter(|&l| d.civilizations[c].leaders[l]).collect();
                match l {
                    Some(l) if leaders.contains(&l) => Ok((Some(c), Some(l))),
                    Some(l) => Err(format!("{} does not lead {}", d.type_name(l), d.type_name(c))),
                    None if leaders.is_empty() => Err(format!("{} has no leader", d.type_name(c))),
                    None => Ok((Some(c), Some(leaders[self.seed as usize % leaders.len()]))),
                }
            }
            (None, Some(l)) => match d.civilizations.keys().find(|&c| playable(c) && d.civilizations[c].leaders[l]) {
                Some(c) => Ok((Some(c), Some(l))),
                None => Err(format!("{} leads no playable civilization", d.type_name(l))),
            },
        }
    }

    /// Checks the settings (also done by [`build_game`]).
    pub fn validate(&self, d: &GameData) -> Result<(), String> {
        if map_script_named(&self.map_script).is_none() {
            return Err(format!("map_script must be {}", map_script_choices()));
        }
        if self.opponents < 1 || self.opponents >= MAX_CIV_PLAYERS {
            return Err(format!("opponents must be in 1..={}", MAX_CIV_PLAYERS - 1));
        }
        if self.max_turns < 0 {
            return Err("max_turns must be >= 0".into());
        }
        self.resolve_civ(d).map(|_| ())
    }
}

/// The human player of a new game.
pub const HUMAN_SLOT: PlayerId = PlayerId(0);

/// `Game::new` for `ng` with the human in slot 0 (not yet `game_init`ed): steps 1-4 of the
/// new-game sequence (design §2.6).
pub fn build_game(d: &'static GameData, ng: &NewGame) -> Result<Game, String> {
    ng.validate(d)?;
    let (civ, leader) = ng.resolve_civ(d)?;
    let o = setup_options(d, ng);
    let mut setup = GameSetup::from_options(d, &o);
    let slot = &mut setup.players[HUMAN_SLOT.idx()];
    slot.human = true;
    slot.slot_status = SlotStatus::Taken;
    slot.civ = civ;
    slot.leader = leader;
    slot.handicap = Some(ng.handicap);
    let mut g = Game::new(d, setup);
    // The exe passes the first human slot's handicap to CvGame::init.
    g.handicap = Game::setup_handicap(d, &g.setup);
    g.setup.map_script = ng.map_script.clone();
    g.map_script = map_script_named(&ng.map_script).expect("validated map script");
    Ok(g)
}

/// The settings of [`build_game`] as `ffh_core`'s custom-game options (slot 0 not yet set up).
fn setup_options(d: &'static GameData, ng: &NewGame) -> SetupOptions {
    let mut o = SetupOptions::new(d, ng.opponents + 1, "WORLDSIZE_SMALL", ng.seed);
    o.world_size = ng.world;
    o.game_speed = ng.speed;
    o.handicap = ng.handicap;
    o.climate = ng.climate;
    o.sea_level = ng.sea_level;
    o.options = ng.options.clone();
    o.disabled_victories = ng.disabled_victories.clone();
    o.max_turns = ng.max_turns;
    o
}

/// `Game::new` for an observed game (`ng.observe`): every slot is the AI's, as `ffh autoplay`
/// builds its games (`SetupOptions`, the game handicap `ng.handicap`, AI slots at
/// `STANDARD_HANDICAP`); `ng.civ` / `ng.leader` go to slot 0 as `ffh autoplay --civ` forces
/// them (a civilization alone gets the leader the seed picks, the same one). Not yet
/// `game_init`ed.
pub fn build_observed_game(d: &'static GameData, ng: &NewGame) -> Result<Game, String> {
    ng.validate(d)?;
    let (civ, leader) = ng.resolve_civ(d)?;
    let o = setup_options(d, ng);
    let mut setup = GameSetup::from_options(d, &o);
    if civ.is_some() {
        let slot = &mut setup.players[0];
        slot.civ = civ;
        slot.leader = leader;
    }
    let mut g = Game::new(d, setup);
    g.handicap = o.handicap;
    g.setup.map_script = ng.map_script.clone();
    g.map_script = map_script_named(&ng.map_script).expect("validated map script");
    Ok(g)
}

/// The flags of an observed game: the AI plays every slot, nobody is the active player, and the
/// game goes on without humans (`autorun`, as in `ffh autoplay`); the log is on and unbounded
/// (the session drains it).
pub fn configure_observer(g: &mut Game) {
    g.autorun = true;
    g.active_player = None;
    g.log.enabled = true;
    g.log.cap = 0;
}

/// Controllers: every slot but `human` gets the one shared AI controller, as in ffh-cli (no
/// wrapper, so trait methods added later reach the AI); `human` gets `human_controller`.
pub fn attach_controllers(g: &mut Game, human: PlayerId, ai: ControllerRef, human_controller: ControllerRef) {
    for p in g.player_ids() {
        g.controllers[p] = if p == human { human_controller.clone() } else { ai.clone() };
    }
}

/// The human-play flags (design §2.6 steps 6 and 8): the game ends when the human dies
/// (`autorun` off), `human` is the active player (quick moves, `getDeclareWarMove` visibility,
/// the research popup), and the log is on and unbounded (the session drains it).
pub fn configure_human(g: &mut Game, human: PlayerId) {
    g.autorun = false;
    g.active_player = Some(human);
    g.log.enabled = true;
    g.log.cap = 0;
}

/// Player options of the human (design §2.6 step 7, F3): QUICK_MOVES on (mission timers of 1),
/// SHOW_FRIENDLY_MOVES and SHOW_ENEMY_MOVES off (they would give AI groups mission timers).
pub fn set_human_options(g: &mut Game, human: PlayerId) {
    let o = &mut g.players[human].options;
    o[PlayerOptionType::PLAYEROPTION_QUICK_MOVES] = true;
    o[PlayerOptionType::PLAYEROPTION_SHOW_FRIENDLY_MOVES] = false;
    o[PlayerOptionType::PLAYEROPTION_SHOW_ENEMY_MOVES] = false;
}

/// The new-game screen's starting settings: [`NewGame::new`] with the visible game options whose
/// XML `bDefault` is on ticked (this game's own systems, which a player can untick to play the
/// rules as they were). Agents, soaks and tests start from `NewGame::new` itself.
pub fn screen_defaults(d: &GameData) -> NewGame {
    let mut ng = NewGame::new(d, 1);
    // The screen's own defaults (the owner's choice, 2026-12-05): six opponents on a Standard
    // map of the Marches, temperate, low sea. The client rolls the seed when the screen opens.
    ng.opponents = 6;
    ng.map_script = "Marches".into();
    ng.world = d.t("WORLDSIZE_STANDARD");
    ng.climate = d.t("CLIMATE_TEMPERATE");
    ng.sea_level = d.t("SEALEVEL_LOW");
    ng.options = d.game_options.keys().filter(|&o| d.game_options[o].visible && d.game_options[o].default).collect();
    ng
}

/// Lists for the new-game screen: AI-playable civilizations with their leaders, world sizes,
/// speeds, handicaps, climates, sea levels, visible game options, victories, and the
/// defaults (`screen_defaults`).
pub fn setup_lists(d: &GameData) -> Json {
    /// The entries kept, each with its `help` (Civ4 markup; omitted when empty).
    fn list_help<T: names::Named>(d: &GameData, keep: impl Fn(T) -> bool, help: impl Fn(T) -> String) -> Json {
        Json::Arr(
            (0..T::count(d))
                .map(T::from_usize)
                .filter(|&t| keep(t))
                .map(|t| {
                    let mut j = crate::jobj! { "id" => Json::idx(t), "type" => names::name(d, t), "name" => names::display(d, t).into_owned() };
                    let h = help(t);
                    if !h.is_empty() {
                        j.set("help", h);
                    }
                    j
                })
                .collect(),
        )
    }
    // An XML help text (empty when it has none).
    let xml = |key: &str| {
        let t = names::text(d, key);
        if key.is_empty() || t == key { String::new() } else { t.to_string() }
    };
    // A leader's civilization (the first that has it), for its hero, world spell and unique units.
    let civ_of = |l: LeaderHeadType| d.civilizations.keys().find(|&c| d.civilizations[c].leaders[l]);
    let civs = Json::Arr(
        d.civilizations
            .keys()
            .filter(|&c| d.civilizations[c].playable && !d.civilizations[c].base.graphical_only)
            .map(|c| {
                let mut leaders = Vec::new();
                let mut leader_help = Json::obj();
                for l in d.leader_heads.keys().filter(|&l| d.civilizations[c].leaders[l]) {
                    leaders.push(Json::idx(l));
                    // A shared leader can have a different hero, spell and trait bonuses here.
                    // Only send overrides for help that can't use the common leader entry.
                    if civ_of(l) != Some(c) {
                        leader_help.set(names::name(d, l), crate::view::help::civ::leader_help(d, l, Some(c)));
                    }
                }
                crate::jobj! {
                    "id" => Json::idx(c),
                    "type" => names::name(d, c),
                    "name" => names::display(d, c).into_owned(),
                    "leaders" => Json::Arr(leaders),
                    "leader_help" => leader_help,
                    // What it brings (C++ `parseCivInfos`) and its pedia text.
                    "help" => crate::view::help::civ::civ_help(d, c),
                    "pedia" => xml(&d.civilizations[c].base.civilopedia),
                }
            })
            .collect(),
    );
    crate::jobj! {
        "civilizations" => civs,
        // Each leader's alignment, hero, world spell and traits (C++ `parseLeaderTraits`).
        "leaders" => list_help::<LeaderHeadType>(d, |_| true, |l| crate::view::help::civ::leader_help(d, l, civ_of(l))),
        "worlds" => list_help::<WorldSizeType>(d, |_| true, |w| xml(&d.worlds[w].base.help)),
        "speeds" => list_help::<GameSpeedType>(d, |_| true, |s| xml(&d.game_speeds[s].base.help)),
        "handicaps" => list_help::<HandicapType>(d, |_| true, |h| xml(&d.handicaps[h].base.help)),
        "climates" => list_help::<ClimateType>(d, |_| true, |c| xml(&d.climates[c].base.help)),
        "map_scripts" => Json::Arr(vec![
            crate::jobj! { "id" => "Fractal", "type" => "Fractal", "name" => "Fractal", "help" => "Continents and islands, with latitude-based climates. Wraps east–west." },
            crate::jobj! { "id" => "Erebus", "type" => "Erebus", "name" => "Erebus", "help" => "Mountain-enclosed valleys, river passes and connected seas. Regional climates follow elevation and rainfall. The map does not wrap." },
            crate::jobj! { "id" => "ErebusTerra", "type" => "ErebusTerra", "name" => "Erebus Terra", "help" => "Two continents of mountain-enclosed valleys, separated by deep ocean. Everyone starts on the larger continent; the unpopulated New World has about one-third as much habitable land and exclusive Gems, Silk, Incense and Mithril." },
            crate::jobj! { "id" => "Marches", "type" => "Marches", "name" => "The Marches", "help" => "A homeland for each civilization, contested land between neighbours, wilderness, and islands nobody starts on. Mountain ridges with passes; rivers through the passes. A civilization with a home terrain starts in it. The map wraps east–west. North edge: a road of Sea Ice around the world. South edge: a current that carries ships east at half movement cost." },
        ]),
        "sea_levels" => list_help::<SeaLevelType>(d, |_| true, |s| xml(&d.sea_levels[s].base.help)),
        "options" => list_help::<GameOptionType>(d, |o| d.game_options[o].visible, |o| xml(&d.game_options[o].base.help)),
        "victories" => list_help::<VictoryType>(d, |_| true, |v| xml(&d.victories[v].base.help)),
        "max_opponents" => MAX_CIV_PLAYERS - 1,
        // The title screen's Debug menu.
        "debug" => crate::debug::lists(d),
        "defaults" => screen_defaults(d).to_json(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip_and_defaults() {
        let d = ffh_data::global();
        let ng = NewGame::new(d, 9);
        assert_eq!(NewGame::from_json(d, &ng.to_json()).unwrap(), ng);
        let j = Json::parse(r#"{"seed":3,"opponents":2,"world":"WORLDSIZE_TINY","civ":"CIVILIZATION_BANNOR","options":["GAMEOPTION_RAGING_BARBARIANS"]}"#).unwrap();
        let ng = NewGame::from_json(d, &j).unwrap();
        assert_eq!(ng.world, d.t::<WorldSizeType>("WORLDSIZE_TINY"));
        assert_eq!(ng.options, vec![GameOptionType::GAMEOPTION_RAGING_BARBARIANS]);
        let (civ, leader) = ng.resolve_civ(d).unwrap();
        assert_eq!(civ, Some(d.t("CIVILIZATION_BANNOR")));
        assert!(d.civilizations[civ.unwrap()].leaders[leader.unwrap()]);
        assert_eq!(NewGame::from_json(d, &ng.to_json()).unwrap(), ng);
        let err = NewGame::from_json(d, &Json::parse(r#"{"world":"TECH_X"}"#).unwrap()).unwrap_err();
        assert_eq!(err.key, "world");
        // A misspelt member is an error, not a default game (P4 review).
        let err = NewGame::from_json(d, &Json::parse(r#"{"seed":4,"world_size":"WORLDSIZE_DUEL","oponents":1}"#).unwrap()).unwrap_err();
        assert_eq!(err.key, "world_size");
        assert!(err.to_string().contains("unknown field"), "{err}");
        // An older client's `era` is ignored, whatever it holds.
        let old = NewGame::from_json(d, &Json::parse(r#"{"seed":9,"era":"ERA_CLASSICAL"}"#).unwrap()).unwrap();
        assert_eq!(old, NewGame::new(d, 9));
    }

    #[test]
    fn invalid_settings_are_refused() {
        let d = ffh_data::global();
        let mut ng = NewGame::new(d, 1);
        ng.opponents = 0;
        assert!(ng.validate(d).is_err());
        let mut ng = NewGame::new(d, 1);
        ng.civ = Some(d.t("CIVILIZATION_BANNOR"));
        ng.leader = d.leader_heads.keys().find(|&l| !d.civilizations[ng.civ.unwrap()].leaders[l]);
        assert!(ng.validate(d).unwrap_err().contains("does not lead"));
        // A leader alone gives its civilization.
        let mut ng = NewGame::new(d, 1);
        let bannor = d.t::<CivilizationType>("CIVILIZATION_BANNOR");
        ng.leader = d.leader_heads.keys().find(|&l| d.civilizations[bannor].leaders[l]);
        assert_eq!(ng.resolve_civ(d).unwrap().0, Some(bannor));
    }

    #[test]
    fn shared_leader_uses_the_selected_civilization() {
        let d = ffh_data::global();
        let lists = setup_lists(d);
        let l = d.t::<LeaderHeadType>("LEADER_DECIUS");
        let key = names::name(d, l);
        let leader = lists.req_arr("leaders").unwrap().iter().find(|j| j.req_str("type").unwrap() == key).unwrap();
        let common = leader.req_str("help").unwrap();
        for name in ["CIVILIZATION_BANNOR", "CIVILIZATION_CALABIM", "CIVILIZATION_MALAKIM"] {
            let c = d.t::<CivilizationType>(name);
            let civ = lists.req_arr("civilizations").unwrap().iter().find(|j| j.req_str("type").unwrap() == name).unwrap();
            let help = civ.req_obj("leader_help").unwrap().opt_str(key).unwrap().unwrap_or(common);
            assert_eq!(help, crate::view::help::civ::leader_help(d, l, Some(c)), "{name}");
        }
    }

    #[test]
    fn human_slot_and_lists() {
        let d = ffh_data::global();
        let mut ng = NewGame::new(d, 4);
        ng.handicap = d.t("HANDICAP_PRINCE");
        let g = build_game(d, &ng).unwrap();
        assert!(g.setup.players[0].human);
        assert_eq!(g.setup.players[0].slot_status, SlotStatus::Taken);
        assert!(g.setup.players[1..].iter().all(|p| !p.human));
        assert_eq!(g.handicap, ng.handicap);
        assert_eq!(g.num_human_players(), 1);
        let lists = setup_lists(d);
        assert!(!lists.req_arr("civilizations").unwrap().is_empty());
        assert!(screen_defaults(d).validate(d).is_ok());
    }
}
