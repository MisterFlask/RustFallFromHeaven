//! The Clan of Embers' goblins and their Horde (docs/PORTING.md, "The Clan's goblins";
//! docs/CRUSADE.md, "The Horde"), on a constructed map: the Clan and two others on one landmass, a
//! fourth player on an island.

use std::sync::Arc;

use ffh_core::ffh::events::warrens_copies;
use ffh_core::game::Game;
use ffh_core::horde::{HORDE_SQUAD_MIN, HORDE_TURNS};
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const CLAN: PlayerId = PlayerId(0);
const NEAR: PlayerId = PlayerId(1);
const OTHER: PlayerId = PlayerId(2);
const ISLE: PlayerId = PlayerId(3);

fn game() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 4, "WORLDSIZE_DUEL", 5);
    for o in [GameOptionType::GAMEOPTION_NO_BARBARIANS, GameOptionType::GAMEOPTION_NO_EVENTS] {
        setup.options[o] = true;
    }
    let civs = ["CIVILIZATION_CLAN_OF_EMBERS", "CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM", "CIVILIZATION_HIPPUS"];
    for (slot, civ) in setup.players.iter_mut().zip(civs) {
        let c = d.t::<CivilizationType>(civ);
        slot.civ = Some(c);
        slot.leader = d.leader_heads.keys().find(|&l| d.civilizations[c].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.map_script = Arc::new(FractalMapScript::default());
    g.autorun = true;
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    for p in g.player_ids() {
        g.player_set_starting_plot(p, None, false);
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 36, grid_h: 14, ..Default::default() }, np, nt);
    let (grass, coast) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<TerrainType>("TERRAIN_COAST"));
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let land = (2..=11).contains(&y) && ((1..=25).contains(&x) || (29..=33).contains(&x));
        g.plot_set_plot_type(q, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(q, if land { grass } else { coast }, false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    for (p, x, y) in [(CLAN, 3, 4), (CLAN, 3, 9), (NEAR, 20, 4), (OTHER, 20, 9), (ISLE, 31, 6)] {
        let c = g.player_init_city(p, x, y, true, true);
        g.city_set_population(c, 3);
    }
    g
}

fn unit(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    g.player_init_unit(p, g.d.t::<UnitType>(name), x, y, None, None)
}

/// Every squad's units, in order.
fn squad_units(g: &Game) -> Vec<UnitId> {
    g.hordes.iter().flat_map(|h| h.squads.iter().flat_map(|s| s.units.clone())).collect()
}

const GOBLINS: [&str; 6] = ["UNIT_GOBLIN", "UNIT_GOBLIN_SLINGER", "UNIT_GOBLIN_BRAWLER", "UNIT_GOBLIN_ARCHER", "UNIT_WOLF_RIDER", "UNIT_GOBLIN_CHARIOT"];

#[test]
fn goblins_are_a_weaker_race_and_orcs_are_not() {
    let mut g = game();
    let d = g.d;
    let (goblin, orc) = (d.t::<PromotionType>("PROMOTION_GOBLIN"), d.t::<PromotionType>("PROMOTION_ORC"));
    for name in GOBLINS {
        let u = unit(&mut g, CLAN, name, 5, 5);
        assert_eq!(g.units[u].race, Some(goblin), "{name}");
        assert!(!g.units[u].has_promotion[orc], "{name}");
        let info = &d.units[g.units[u].unit_type];
        assert_eq!(d.unit_race_power_percent(info), 80, "{name}");
        assert!(g.unit_stat(u, StatType::Attack) < info.attack_rating(), "{name}");
        assert!(warrens_copies(d, g.units[u].unit_type), "{name}");
    }
    for name in ["UNIT_WARRIOR", "UNIT_AXEMAN", "UNIT_OGRE", "UNIT_LIZARDMAN", "UNIT_SETTLER", "UNIT_WORKER"] {
        assert!(!warrens_copies(d, d.t(name)), "{name}");
        assert_eq!(d.unit_race_power_percent(&d.units[d.t::<UnitType>(name)]), 100, "{name}");
    }
    let u = unit(&mut g, CLAN, "UNIT_AXEMAN", 5, 5);
    assert_eq!(g.units[u].race, Some(orc));
}

#[test]
fn the_warrens_copy_goblins_only() {
    let mut g = game();
    let c = g.players[CLAN].cities[0];
    g.city_set_num_real_building(c, g.d.t::<BuildingType>("BUILDING_WARRENS"), 1);
    for (name, copies) in [("UNIT_GOBLIN_BRAWLER", 1), ("UNIT_WOLF_RIDER", 1), ("UNIT_AXEMAN", 0), ("UNIT_SETTLER", 0)] {
        let u = unit(&mut g, CLAN, name, 3, 4);
        let ut = g.units[u].unit_type;
        let count = |g: &Game| g.players[CLAN].units.iter().filter(|&&o| g.units[o].unit_type == ut).count();
        let before = count(&g);
        g.ev_unit_built(c, u);
        assert_eq!(count(&g) - before, copies, "{name}");
    }
}

#[test]
fn a_goblin_is_half_a_soldier_for_upkeep() {
    let mut g = game();
    let tally = |g: &mut Game| {
        g.player_army_sync(CLAN);
        g.player_soldier_tally(CLAN)
    };
    for _ in 0..7 {
        unit(&mut g, CLAN, "UNIT_GOBLIN_BRAWLER", 9, 6);
    }
    let t = tally(&mut g);
    assert_eq!((t.soldiers, t.counted), (7, 4), "seven halves, rounded up");
    for _ in 0..7 {
        unit(&mut g, CLAN, "UNIT_WARRIOR", 9, 6);
    }
    let t = tally(&mut g);
    assert_eq!((t.soldiers, t.counted), (14, 11));
    let calc = g.player_soldier_upkeep_calc(CLAN);
    assert!(calc.iter().any(|l| l.starts_with("Goblins (each counts as half)")), "{calc:?}");
}

#[test]
fn a_squad_for_each_city_marches_on_what_it_can_reach() {
    let mut g = game();
    assert!(g.horde_can_muster(CLAN));
    let before = g.players[CLAN].units.len();
    g.horde_call(CLAN);
    let h = g.hordes[0].clone();
    assert_eq!((h.summoner, h.squads.len()), (CLAN, 2));
    assert_eq!(g.players[CLAN].units.len(), before, "none of them is the Clan's");
    let host = g.players[h.host].team;
    for s in &h.squads {
        assert!((HORDE_SQUAD_MIN as usize..=5).contains(&s.units.len()));
        assert!([NEAR, OTHER].contains(&s.target), "the island is out of reach");
        assert!(g.at_war(host, g.players[s.target].team));
        assert!(s.units.iter().all(|&u| g.units[u].owner == h.host));
    }
    assert!(!g.at_war(host, g.players[CLAN].team));
    assert!(!g.at_war(host, g.players[ISLE].team));
    for p in [NEAR, OTHER] {
        assert!(!g.at_war(g.players[CLAN].team, g.players[p].team), "no war for the Clan");
        let mem = |q: PlayerId| g.players[q].ai_memory_count[CLAN][MemoryType::MEMORY_EVENT_BAD_TO_US];
        assert_eq!(mem(p), i32::from(h.squads.iter().any(|s| s.target == p)), "blamed once");
    }
    // The Clan sees what they see.
    let u = h.squads[0].units[0];
    g.unit_set_xy(u, 12, 6, false);
    let plot = g.map.plot_idx(12, 6).unwrap();
    assert!(g.map.plots[plot].visibility_count[g.players[CLAN].team] > 0);
}

#[test]
fn it_waits_for_somebody_to_march_on() {
    let mut g = game();
    assert!(!g.horde_can_muster(ISLE), "alone on its island");
    let c = g.players[CLAN].cities[0];
    let ritual = g.d.t::<ProjectType>("PROJECT_RITUAL_FOR_THE_HORDE");
    assert!(ffh_core::ffh::world_rituals::create_refusal(&g, c, ritual, false).is_none());
    // No new war starts under these options, so no Horde does.
    for o in [GameOptionType::GAMEOPTION_ALWAYS_PEACE, GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE] {
        g.setup.options[o] = true;
        assert!(!g.horde_can_muster(CLAN));
        assert_eq!(ffh_core::ffh::world_rituals::create_refusal(&g, c, ritual, false), Some(ffh_core::city::refusal::PyCreateRefusal::GameOption(o)));
        g.setup.options[o] = false;
    }
    for q in [NEAR, OTHER] {
        for c in g.players[q].cities.clone() {
            g.city_kill(c, true);
        }
    }
    assert!(!g.horde_can_muster(CLAN));
}

#[test]
fn a_city_it_takes_becomes_barbarian() {
    let mut g = game();
    g.horde_call(CLAN);
    let (host, target) = (g.hordes[0].host, g.hordes[0].squads[0].target);
    let c = g.players[target].cities[0];
    let plot = g.city_plot(c);
    g.player_acquire_city(host, c, true, false, true);
    let now = g.map.plots[plot].plot_city.expect("not razed");
    assert_eq!(g.cities[now].owner, g.barbarian_player());
    assert!(g.players[host].cities.is_empty());
}

#[test]
fn it_disperses_and_leaves_nothing_behind() {
    let mut g = game();
    g.horde_call(CLAN);
    let (host, end) = (g.hordes[0].host, g.hordes[0].squads[0].end_turn);
    let turns = end - g.game_turn();
    assert!(turns > 0 && turns <= HORDE_TURNS, "scaled by the game speed: {turns}");
    let units = squad_units(&g);
    for h in &mut g.hordes {
        for s in &mut h.squads {
            s.end_turn = -1;
        }
    }
    g.do_turn();
    assert!(g.hordes.is_empty());
    assert!(units.iter().all(|&u| !g.units.contains(u)));
    assert!(!g.players[host].alive);
    assert!(!g.player_is_crusade_host(host));
    for p in [NEAR, OTHER, ISLE] {
        assert!(!g.at_war(g.players[host].team, g.players[p].team));
    }
    // The slot serves the next one.
    g.horde_call(CLAN);
    assert_eq!(g.hordes[0].host, host);
}

#[test]
fn a_squad_whose_civilization_is_gone_draws_another() {
    let mut g = game();
    g.horde_call(CLAN);
    for s in &mut g.hordes[0].squads {
        s.target = NEAR;
    }
    for c in g.players[NEAR].cities.clone() {
        g.city_kill(c, true);
    }
    g.do_turn();
    assert!(g.hordes[0].squads.iter().all(|s| s.target == OTHER));
    let host = g.players[g.hordes[0].host].team;
    assert!(g.at_war(host, g.players[OTHER].team) && !g.at_war(host, g.players[NEAR].team));
}

#[test]
fn a_horde_survives_a_save() {
    let mut g = game();
    g.horde_call(CLAN);
    let bytes = g.save();
    let h = Game::load(g.d, &bytes).expect("loads");
    assert_eq!(h.hordes, g.hordes);
    assert_eq!(h.save(), bytes);
}
