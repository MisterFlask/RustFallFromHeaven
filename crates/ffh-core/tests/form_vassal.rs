//! A vassal of a player's own cities (docs/VASSALS.md, section 4): the refusals in their order,
//! forming one of three cities on the capital's own landmass, the new civilization's ruler, and the
//! bond's permanence; on situations built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::player::turn::FormVassalRefusal;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// Two players on one grassland landmass, met, at peace: player 0 with five cities in a row (the
/// first its capital), player 1 with one far east.
fn world() -> (Game, Vec<CityId>) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 48, grid_h: 16, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    g.team_meet(g.players[p0].team, g.players[p1].team, false);
    let cities: Vec<CityId> = [3, 8, 13, 18, 23].iter().map(|&x| g.player_init_city(p0, x, 7, true, true)).collect();
    g.player_init_city(p1, 40, 7, true, true);
    (g, cities)
}

#[test]
fn the_refusals_come_in_their_order() {
    let (mut g, cities) = world();
    let p0 = PlayerId(0);
    let capital = g.player_get_capital_city(p0).unwrap();
    assert_eq!(capital, cities[0]);
    let three = [cities[1], cities[2], cities[3]];
    assert_eq!(g.player_form_vassal_refusal(p0, &three), None);
    assert_eq!(g.player_form_vassal_refusal(p0, &three[..2]), Some(FormVassalRefusal::TooFew));
    assert_eq!(g.player_form_vassal_refusal(p0, &[cities[0], cities[1], cities[2]]), Some(FormVassalRefusal::Capital));

    g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = true;
    assert_eq!(g.player_form_vassal_refusal(p0, &three[..2]), Some(FormVassalRefusal::Off), "the option comes first");
    g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = false;

    // No leader free: vassals formed one after another, each of three cities founded anew on the
    // same plots (the last vassal's cities removed), until every candidate leader has led one
    // (a leader or a civilization ever in play leads nothing else).
    let (mut h, hc) = world();
    let spots: Vec<(i32, i32)> = hc[1..4].iter().map(|&c| (h.cities[c].x, h.cities[c].y)).collect();
    let mut formed = 0;
    loop {
        let mine: Vec<CityId> = spots.iter().map(|&(x, y)| h.map.plots[h.map.plot_xy(x, y).unwrap()].plot_city.unwrap()).collect();
        match h.player_form_vassal_refusal(p0, &mine) {
            Some(FormVassalRefusal::NoLeader) => break,
            Some(r) => panic!("refused {r:?} after {formed} vassals"),
            None => {}
        }
        let v = h.player_form_vassal(p0, &mine).expect("formed");
        formed += 1;
        assert!(formed < 120, "the candidates never run out");
        h.player_kill_cities(v);
        for &(x, y) in &spots {
            h.player_init_city(p0, x, y, true, true);
        }
    }
    assert!(formed > 0 && h.player_get_split_empire_leaders(p0).is_empty());

    // A vassal forms no vassal (before the count of cities).
    let (t0, t1) = (g.players[p0].team, g.players[PlayerId(1)].team);
    g.team_assign_vassal(t1, t0, false);
    assert_eq!(g.player_form_vassal_refusal(p0, &three[..2]), Some(FormVassalRefusal::AVassal));
    assert_eq!(g.player_form_vassal(p0, &three), None);
}

#[test]
fn three_cities_on_the_capitals_landmass_become_a_permanent_vassal() {
    let (mut g, cities) = world();
    let d = g.d;
    let p0 = PlayerId(0);
    let t0 = g.players[p0].team;
    let capital_plot = g.city_plot(cities[0]);
    let plots: Vec<PlotIdx> = cities[1..4].iter().map(|&c| g.city_plot(c)).collect();
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let (x, y) = g.map.xy(plots[0]);
    let guard = g.player_init_unit(p0, warrior, x, y, None, None);
    let tech = d.t::<TechType>("TECH_MINING");
    g.team_set_has_tech(t0, tech, true, Some(p0), false, false);
    let preview = g.player_preview_vassal_leader(p0).expect("a ruler is free");
    // The parent's own civilization under a free preferred minor leader when there is one.
    let own = g.player_get_civilization_type(p0).unwrap();
    let candidates = g.player_get_split_empire_leaders(p0);
    if candidates.iter().any(|&(c, l)| c == own && d.leader_heads[l].preferred_breakaway) {
        assert_eq!(preview.0, own);
        assert!(d.leader_heads[preview.1].preferred_breakaway);
    }
    let rng = g.soren_rand.clone();
    assert_eq!(g.player_preview_vassal_leader(p0), Some(preview));
    assert_eq!(g.soren_rand, rng, "the preview draws from a copy");

    let before = g.num_players();
    let v = g.player_form_vassal(p0, &cities[1..4]).expect("formed");
    assert_eq!(g.num_players(), before + 1, "a new player slot");
    let vt = g.players[v].team;
    // Its ruler is the one previewed: the civilization and the leader.
    assert_eq!((g.player_get_civilization_type(v).unwrap(), g.player_get_leader_type(v).unwrap()), preview);
    assert_eq!(g.players[v].parent, Some(p0));
    assert!(g.players[v].alive && !g.players[v].human);
    assert!(g.team_is_has_tech(vt, Some(tech)), "it knows its parent's techs");
    for &plot in &plots {
        let c = g.map.plots[plot].plot_city.expect("still a city");
        assert_eq!(g.cities[c].owner, v);
    }
    assert_eq!(g.players[v].cities.len(), 3);
    // The capital, its plot and the fifth city stay the parent's.
    assert_eq!(g.map.plots[capital_plot].plot_city.map(|c| g.cities[c].owner), Some(p0));
    assert_eq!(g.map.plots[capital_plot].owner, Some(p0));
    assert_eq!(g.cities[cities[4]].owner, p0);
    assert_eq!(g.players[p0].cities.len(), 2);
    // The unit in a city passes with it (the old one is killed with delay, `unit_convert`).
    assert!(!g.units.contains(guard) || g.units[guard].death_delay);
    assert!(g.map.plots[plots[0]].units.iter().any(|&u| g.units[u].owner == v && g.units[u].unit_type == warrior));

    // It has met its parent, and is at war with the barbarians on both sides, as every
    // civilization is.
    assert!(g.teams[vt].has_met[t0] && g.teams[t0].has_met[vt]);
    let bt = g.players[g.barbarian_player()].team;
    assert!(g.teams[vt].at_war[bt] && g.teams[bt].at_war[vt]);
    // A vassal for the rest of the game.
    assert!(g.teams[vt].vassal[t0]);
    let deal = g.deals.ids().into_iter().find(|&dl| g.deal_is_vassal_deal(dl)).expect("the vassal deal");
    g.deals[deal].initial_game_turn -= 10 * d.defines.peace_treaty_length;
    for by in [Some(p0), Some(v), None] {
        assert!(!g.deal_is_cancelable(deal, by));
    }
    g.team_declare_war(t0, vt, false, None);
    assert!(!g.teams[t0].at_war[vt] && g.teams[vt].vassal[t0]);
    // It forms no vassal of its own.
    let own = g.players[v].cities.clone();
    assert_eq!(g.player_form_vassal_refusal(v, &own), Some(FormVassalRefusal::AVassal));
}

/// A worker in a city that passes to a vassal (docs/EMPIRE.md, section 6) follows the vassal's
/// civics: the vassal starts under none that governs, so the worker is not locked, and it keeps the
/// automation it had; a governed civic the vassal adopts locks it.
#[test]
fn a_worker_passed_to_a_vassal_follows_its_civics() {
    let (mut g, cities) = world();
    let p0 = PlayerId(0);
    let d = g.d;
    let team = g.players[p0].team;
    g.team_set_has_tech(team, d.t::<TechType>("TECH_CARTOGRAPHY"), true, Some(p0), false, false);
    let civic = d.t::<CivicType>("CIVIC_CITY_STATES");
    let option = d.civics[civic].civic_option_type.unwrap();
    g.player_set_civics(p0, option, Some(civic));
    let (x, y) = (g.cities[cities[2]].x, g.cities[cities[2]].y);
    let worker = g.player_init_unit(p0, d.t::<UnitType>("UNIT_WORKER"), x, y, None, None);
    let automated = |g: &Game, u: UnitId| g.units[u].group.is_some_and(|grp| g.groups[grp].automate_type.is_some());
    assert!(automated(&g, worker), "locked under City States");
    let v = g.player_form_vassal(p0, &cities[1..4]).expect("formed");
    let theirs: Vec<UnitId> = g.players[v].units.iter().copied().filter(|&u| g.unit_is_worker(u)).collect();
    assert_eq!(theirs.len(), 1, "the worker passed with its city");
    let w = theirs[0];
    if g.player_workers_automated(v).is_none() {
        assert_eq!(g.unit_worker_order_refusal(w), None, "not locked under the vassal's civics");
    }
    assert!(automated(&g, w), "it keeps its automation");
    let option_v = d.civics[civic].civic_option_type.unwrap();
    let vteam = g.players[v].team;
    g.team_set_has_tech(vteam, d.t::<TechType>("TECH_CARTOGRAPHY"), true, Some(v), false, false);
    g.player_set_civics(v, option_v, Some(civic));
    assert_eq!(g.unit_worker_order_refusal(w), Some("City States: workers are automated.".to_string()));
    assert!(automated(&g, w));
}

/// A stronghold's Wonder goes with the city that houses it: the vassal does not get those of the
/// cities its founder keeps, with the techs (the entity audit, F1847).
#[test]
fn a_vassal_gets_only_the_wonders_its_cities_house() {
    let (mut g, cities) = world();
    let d = g.d;
    let p0 = PlayerId(0);
    let t0 = g.players[p0].team;
    let [kept, given] = ["TECH_CARD_MOUNTAINEERING", "TECH_CARD_FERRIES"].map(|w| d.t::<TechType>(w));
    for (c, wonder) in [(cities[4], kept), (cities[1], given)] {
        g.cities[c].wonder = Some(wonder);
        g.team_sync_wonder(t0, wonder, Some(p0), "a stronghold", None);
        assert!(g.teams[t0].has_tech[wonder]);
    }
    let v = g.player_form_vassal(p0, &cities[1..4]).expect("formed");
    let vt = g.players[v].team;
    assert_eq!((g.teams[t0].has_tech[kept], g.teams[vt].has_tech[kept]), (true, false), "the founder's city houses it");
    assert_eq!((g.teams[t0].has_tech[given], g.teams[vt].has_tech[given]), (false, true), "the vassal's city houses it");
}

/// A unit that would desert the new civilization at once, for want of its state religion, stays with
/// the founder, as a hero does (the entity audit, F1877).
#[test]
fn a_unit_the_vassal_cannot_keep_stays_with_its_founder() {
    let (mut g, cities) = world();
    let d = g.d;
    let p0 = PlayerId(0);
    let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
    g.player_set_last_state_religion(p0, Some(order));
    assert_eq!(g.player_get_state_religion(p0), Some(order));
    let (x, y) = (g.cities[cities[1]].x, g.cities[cities[1]].y);
    let type_ = d.t::<UnitType>("UNIT_HIGH_PRIEST_OF_THE_ORDER");
    let priest = g.player_init_unit(p0, type_, x, y, None, None);
    let v = g.player_form_vassal(p0, &cities[1..4]).expect("formed");
    assert!(!g.unit_type_stays_with(type_, v));
    assert!(g.units.contains(priest) && !g.units[priest].death_delay && g.units[priest].owner == p0);
    assert!(g.players[v].units.iter().all(|&u| g.units[u].unit_type != type_));
}
