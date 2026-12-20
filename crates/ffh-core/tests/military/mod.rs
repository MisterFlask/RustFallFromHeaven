//! The fixture of the military civic's tests (`commissions.rs`, `muster_pool.rs`,
//! `soldier_upkeep.rs`; docs/MUSTER.md, sections 4 to 8): a hand-built world.
#![allow(dead_code)]

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

pub const P0: PlayerId = PlayerId(0);

/// A duel game (no barbarians) on one flat block of grassland (x 1..=38, y 2..=9) inside coast,
/// revealed to both teams, the starting units gone, player 0 (the Bannor) human with its turn
/// active and Sailing and Bronze Working known. Player 0 has an inland city `home` on (3, 6) with
/// 20 production and a port `port` on (5, 2) with 10.
pub struct World {
    pub g: Game,
    pub home: CityId,
    pub port: CityId,
}

pub fn world() -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_SABATHIEL"));
    setup.players[1].civ = Some(d.t::<CivilizationType>("CIVILIZATION_ELOHIM"));
    setup.players[1].leader = Some(d.t::<LeaderHeadType>("LEADER_EINION"));
    let mut g = Game::new(d, setup);
    g.game_init();
    g.log.enabled = true;
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    // Clear the original map's coordinates before the smaller fixture rebuilds its areas.
    for p in g.player_ids() {
        g.player_set_starting_plot(p, None, false);
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 15, ..Default::default() }, np, nt);
    let (grass, coast) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<TerrainType>("TERRAIN_COAST"));
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let land = (2..=9).contains(&y) && (1..=38).contains(&x);
        g.plot_set_plot_type(q, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(q, if land { grass } else { coast }, false);
    }
    g.map_recalculate_areas();
    for t in g.team_ids() {
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, t, true, false, None, false);
        }
    }
    g.update_plot_groups();
    let t0 = g.players[P0].team;
    for tech in ["TECH_SAILING", "TECH_BRONZE_WORKING", "TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
        let k = d.t::<TechType>(tech);
        g.team_set_has_tech(t0, k, true, Some(P0), false, false);
    }
    g.players[P0].human = true;
    g.players[P0].turn_active = true;
    let home = g.player_init_city(P0, 3, 6, true, true);
    let port = g.player_init_city(P0, 5, 2, true, true);
    g.city_change_base_yield_rate(home, YieldType::YIELD_PRODUCTION, 20);
    g.city_change_base_yield_rate(port, YieldType::YIELD_PRODUCTION, 10);
    World { g, home, port }
}

impl World {
    pub fn ty(&self, name: &str) -> UnitType {
        self.g.d.t::<UnitType>(name)
    }

    pub fn unit(&mut self, name: &str, x: i32, y: i32) -> UnitId {
        let ty = self.ty(name);
        self.g.player_init_unit(P0, ty, x, y, None, None)
    }

    /// `n` units of `name` on (x, y), formed into an army.
    pub fn army_of(&mut self, name: &str, n: usize, x: i32, y: i32) -> ArmyId {
        let units: Vec<UnitId> = (0..n).map(|_| self.unit(name, x, y)).collect();
        self.g.army_form(P0, &units).expect("formed")
    }

    /// An army of `n` warriors on (x, y).
    pub fn army(&mut self, n: usize, x: i32, y: i32) -> ArmyId {
        self.army_of("UNIT_WARRIOR", n, x, y)
    }

    /// An army of `n` warriors in city `c`.
    pub fn army_in(&mut self, c: CityId, n: usize) -> ArmyId {
        let (x, y) = (self.g.cities[c].x, self.g.cities[c].y);
        self.army(n, x, y)
    }

    pub fn military_state(&self) -> CivicType {
        self.g.d.t::<CivicType>("CIVIC_MILITARY_STATE")
    }

    /// Player 0 adopts Military State (its tech known, so the turn's check keeps it).
    pub fn adopt(&mut self) {
        let c = self.military_state();
        if let Some(tech) = self.g.d.civics[c].tech_prereq {
            let t0 = self.g.players[P0].team;
            self.g.team_set_has_tech(t0, tech, true, Some(P0), false, false);
        }
        let option = self.g.d.civics[c].civic_option_type.expect("a civic option");
        self.g.player_set_civics(P0, option, Some(c));
    }

    /// Player 0 leaves Military State for another civic of its option.
    pub fn leave(&mut self) {
        let ms = self.military_state();
        let option = self.g.d.civics[ms].civic_option_type.expect("a civic option");
        let other = self.g.d.civics.keys().find(|&c| c != ms && self.g.d.civics[c].civic_option_type == Some(option)).expect("another labor civic");
        self.g.player_set_civics(P0, option, Some(other));
    }

    pub fn told(&self, text: &str) -> bool {
        self.g.log.entries.iter().any(|m| m.text.contains(text))
    }

    pub fn city_name(&self, c: CityId) -> String {
        self.g.d.text.name(&self.g.cities[c].name).to_string()
    }

    /// The count of units of `name`'s class in the making for player 0.
    pub fn making(&self, name: &str) -> i32 {
        let class = self.g.d.units[self.ty(name)].unit_class_type.expect("a class");
        self.g.players[P0].unit_class_making[class]
    }
}
