//! Vassals cost their master nothing (docs/PORTING.md, "Changes from FFH2"): a vassal's cities do
//! not count in the master's number-of-cities maintenance; vassals open at Code of Laws and are
//! permanent (docs/VASSALS.md); on situations built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// Two players on one grassland map, met, at peace; player 0 with two cities, player 1 with three.
fn two_civs() -> (Game, [CityId; 2]) {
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
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 16, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_meet(t0, t1, false);
    let capital = g.player_init_city(p0, 4, 7, true, true);
    let other = g.player_init_city(p0, 10, 7, true, true);
    for x in [22, 28, 34] {
        g.player_init_city(p1, x, 7, true, true);
    }
    for c in [capital, other] {
        g.city_update_maintenance(c);
    }
    (g, [capital, other])
}

#[test]
fn a_vassal_adds_nothing_to_its_masters_maintenance() {
    let (mut g, [capital, other]) = two_civs();
    let p0 = PlayerId(0);
    let (t0, t1) = (g.players[p0].team, g.players[PlayerId(1)].team);

    let read = |g: &Game| {
        ([capital, other].map(|c| g.city_calculate_num_cities_maintenance_times100(c)), [capital, other].map(|c| g.cities[c].maintenance), g.player_get_total_maintenance(p0))
    };
    let before = read(&g);
    assert!(before.0.iter().all(|&n| n > 0), "the master's cities pay a city-count part ({:?})", before.0);

    g.team_set_vassal(t1, t0, true, false);
    assert!(g.teams[t1].vassal[t0], "player 1 is player 0's vassal");
    for c in [capital, other] {
        g.city_update_maintenance(c);
    }
    assert_eq!(read(&g), before, "three vassal cities change nothing in the master's maintenance");
}

#[test]
fn code_of_laws_opens_vassal_trading() {
    let (mut g, _) = two_civs();
    let d = g.d;
    let t0 = g.players[PlayerId(0)].team;
    assert!(!g.team_is_vassal_state_trading(t0));
    g.team_set_has_tech(t0, d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(PlayerId(0)), false, false);
    assert!(g.team_is_vassal_state_trading(t0), "Code of Laws opens vassal agreements");
}

/// The deal that holds team 1's vassalage to team 0.
fn vassal_deal(g: &Game) -> DealId {
    g.deals.ids().into_iter().find(|&d| g.deal_is_vassal_deal(d)).expect("a vassal deal")
}

#[test]
fn a_vassal_agreement_and_a_surrender_are_cancelled_by_neither_party() {
    for surrender in [false, true] {
        let (mut g, _) = two_civs();
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_assign_vassal(t0, t1, surrender);
        assert!(g.teams[t1].vassal[t0]);
        let deal = vassal_deal(&g);
        // Long after the treaty length: still not cancelable, by either side or by the rules.
        g.deals[deal].initial_game_turn -= 10 * g.d.defines.peace_treaty_length;
        for by in [Some(p0), Some(p1), None] {
            assert!(g.deal_is_uncancelable_vassal_deal(deal, by));
            assert!(!g.deal_is_cancelable(deal, by), "surrender {surrender}: cancelable by {by:?}");
        }
        g.verify_deals();
        assert!(g.deals.contains(deal) && g.teams[t1].vassal[t0], "the rules' review keeps it");
        assert!(!g.player_can_stop_trading_with_team(p0, t1, false));
    }
}

#[test]
fn no_war_starts_between_a_vassal_and_its_master() {
    let (mut g, _) = two_civs();
    let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
    g.team_assign_vassal(t0, t1, false);
    assert!(!g.team_can_declare_war(t0, t1) && !g.team_can_declare_war(t1, t0));
    // A forced declaration (an event's, a card's) does nothing either.
    g.team_declare_war(t0, t1, false, None);
    g.team_declare_war(t1, t0, false, None);
    assert!(!g.teams[t0].at_war[t1] && !g.teams[t1].at_war[t0]);
    assert!(g.teams[t1].vassal[t0] && g.deals.contains(vassal_deal(&g)), "the bond holds");
}

/// Three players on a flat grassland map, all met and at peace, with starting units cleared and
/// each player owning one capital city.
fn three_civs() -> (Game, [PlayerId; 3], [TeamId; 3], [CityId; 3]) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 3, "WORLDSIZE_SMALL", 11);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 16, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    for t in g.team_ids() {
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, t, true, false, None, false);
        }
    }
    let p = [PlayerId(0), PlayerId(1), PlayerId(2)];
    let t = p.map(|pl| g.players[pl].team);
    for a in 0..3 {
        for b in a + 1..3 {
            g.team_meet(t[a], t[b], false);
        }
    }
    let c0 = g.player_init_city(p[0], 5, 7, true, true);
    let c1 = g.player_init_city(p[1], 19, 7, true, true);
    let c2 = g.player_init_city(p[2], 33, 7, true, true);
    g.update_plot_groups();
    (g, p, t, [c0, c1, c2])
}

#[test]
fn palace_mana_is_not_tradeable_and_never_flows_while_spare_resources_and_node_mana_flow() {
    use ffh_core::structs::TradeData;

    let (mut g, p, t, [_c0, c1, _c2]) = three_civs();
    let d = g.d;
    let (master, vassal, third) = (p[0], p[1], p[2]);

    // Identify one palace mana of the vassal's civilization.
    let palace_mana = d
        .bonuses
        .keys()
        .find(|&b| g.player_palace_mana_bonuses(vassal, b) > 0)
        .expect("vassal capital palace grants at least one mana sphere");
    assert_eq!(g.player_get_num_tradeable_bonuses(vassal, palace_mana), 0, "palace mana is never tradeable");
    assert!(
        !g.player_can_trade_item(
            vassal,
            third,
            &TradeData { item_type: TradeableItem::TRADE_RESOURCES, data: palace_mana.idx() as i32, offering: false, hidden: false },
            false,
        ),
        "vassal cannot trade palace mana to a third party even while independent"
    );

    // Give the vassal 2 copies of a normal resource (Wheat) and 2 copies of a map-node mana sphere
    // distinct from its palace mana, connected on its capital's plot group.
    let wheat = d.t::<BonusType>("BONUS_WHEAT");
    let node_mana = d
        .bonuses
        .keys()
        .find(|&b| g.bonus_is_mana(b) && g.player_palace_mana_bonuses(vassal, b) == 0 && g.player_get_num_available_bonuses(master, b) == 0)
        .expect("a mana sphere not in vassal or master palace");
    let road = d.t::<RouteType>("ROUTE_ROAD");
    let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
    let node_imp = d
        .improvements
        .keys()
        .find(|&i| d.improvements[i].improvement_bonus[node_mana].bonus_trade)
        .expect("an improvement that hooks up mana");

    // Grant techs so Wheat/mana improvements and bonuses are active and revealed.
    for tech in d.techs.keys() {
        g.team_set_has_tech(t[1], tech, true, Some(vassal), false, false);
        g.team_set_has_tech(t[0], tech, true, Some(master), false, false);
    }

    let cx = g.cities[c1].x;
    let cy = g.cities[c1].y;
    for (dx, dy, bonus, imp) in [
        (1, 0, wheat, farm),
        (-1, 0, wheat, farm),
        (0, 1, node_mana, node_imp),
        (0, -1, node_mana, node_imp),
    ] {
        let q = g.map.plot_xy(cx + dx, cy + dy).unwrap();
        g.plot_set_owner(q, Some(vassal), false, false);
        g.plot_set_bonus_type(q, Some(bonus));
        g.plot_set_improvement_type(q, Some(imp));
        g.plot_set_route_type(q, Some(road), false);
    }
    g.update_plot_groups();

    let master_wheat_before = g.player_get_num_available_bonuses(master, wheat);
    let master_node_before = g.player_get_num_available_bonuses(master, node_mana);
    let master_palace_before = g.player_get_num_available_bonuses(master, palace_mana);
    assert_eq!(g.player_get_num_available_bonuses(vassal, wheat), 2);
    assert_eq!(g.player_get_num_available_bonuses(vassal, node_mana), 2);

    // Make player 1 a vassal of player 0.
    g.team_set_vassal(t[1], t[0], true, false);
    g.update_plot_groups();

    // Vassal keeps 1 Wheat and 1 node_mana; spare 1 of each flows automatically to master.
    assert_eq!(g.player_get_num_available_bonuses(vassal, wheat), 1, "vassal keeps 1 copy of Wheat");
    assert_eq!(g.player_get_num_available_bonuses(master, wheat), master_wheat_before + 1, "master receives spare Wheat");
    assert_eq!(g.player_get_num_available_bonuses(vassal, node_mana), 1, "vassal keeps 1 copy of map-node mana");
    assert_eq!(g.player_get_num_available_bonuses(master, node_mana), master_node_before + 1, "master receives spare map-node mana");
    // Palace mana never flows to master.
    assert_eq!(g.player_get_num_available_bonuses(master, palace_mana), master_palace_before, "palace mana never flows to master");
    assert_eq!(g.players[vassal].vassal_bonus_sent[palace_mana], 0);
    assert_eq!(g.players[vassal].vassal_bonus_sent[wheat], 1);
    assert_eq!(g.players[vassal].vassal_bonus_sent[node_mana], 1);

    // If the vassal also hooks up a map node of its OWN palace mana, that spare non-palace copy DOES flow.
    let q_extra = g.map.plot_xy(cx + 1, cy + 1).unwrap();
    let palace_imp = d
        .improvements
        .keys()
        .find(|&i| d.improvements[i].improvement_bonus[palace_mana].bonus_trade)
        .expect("improvement for palace mana");
    g.plot_set_owner(q_extra, Some(vassal), false, false);
    g.plot_set_bonus_type(q_extra, Some(palace_mana));
    g.plot_set_improvement_type(q_extra, Some(palace_imp));
    g.plot_set_route_type(q_extra, Some(road), false);
    g.update_plot_groups();
    assert_eq!(g.players[vassal].vassal_bonus_sent[palace_mana], 1, "extra map-node copy of same sphere flows while palace copy stays");

    // Killing the vassal's only city unwinds all flowing resources cleanly.
    g.city_kill(c1, true);
    g.update_plot_groups();
    assert_eq!(g.players[vassal].vassal_bonus_to, None);
    assert_eq!(g.players[vassal].vassal_bonus_sent[wheat], 0);
    assert_eq!(g.player_get_num_available_bonuses(master, wheat), master_wheat_before);
}

#[test]
fn commerce_tribute_is_10_percent_on_economy_and_steady_and_0_on_mobilize() {
    use ffh_core::vassals::VassalMandate;

    let (mut g, p, t, _) = three_civs();
    let (master, vassal) = (p[0], p[1]);
    g.team_set_vassal(t[1], t[0], true, false);

    // Give vassal a clean commerce base (4000 x100 gold + 6000 x100 research = 100.0 commerce/turn)
    // and set master's sliders to 60% research / 40% gold.
    g.players[vassal].commerce_rate[CommerceType::COMMERCE_GOLD.idx()] = 4000;
    g.players[vassal].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 6000;
    g.players[master].commerce_rate[CommerceType::COMMERCE_GOLD.idx()] = 2000;
    g.players[master].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 3000;
    g.players[master].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 60;
    g.players[master].commerce_percent[CommerceType::COMMERCE_GOLD.idx()] = 40;

    // Default mandate is Steady -> 10% tribute (400 gold + 600 research = 1000 x100 = 10.0 commerce).
    assert_eq!(g.teams[t[1]].vassal_mandate, VassalMandate::Steady);
    assert_eq!(g.player_vassal_tribute_percent(vassal), 10);
    assert_eq!(g.player_vassal_tribute_total_sent_x100(vassal), 1000);
    assert_eq!(g.player_vassal_tribute_in_x100(master, CommerceType::COMMERCE_RESEARCH), 600);
    assert_eq!(g.player_vassal_tribute_in_x100(master, CommerceType::COMMERCE_GOLD), 400);
    // Vassal's net commerce rate is reduced by 10%; master's net commerce rate gains 10% split by sliders.
    assert_eq!(g.player_get_commerce_rate(vassal, CommerceType::COMMERCE_GOLD), 36);
    assert_eq!(g.player_get_commerce_rate(vassal, CommerceType::COMMERCE_RESEARCH), 54);
    assert_eq!(g.player_get_commerce_rate(master, CommerceType::COMMERCE_GOLD), 24);
    assert_eq!(g.player_get_commerce_rate(master, CommerceType::COMMERCE_RESEARCH), 36);

    // Economy mandate -> also 10% tribute.
    g.player_set_vassal_mandate(master, vassal, VassalMandate::Economy).unwrap();
    assert_eq!(g.player_vassal_tribute_percent(vassal), 10);
    assert_eq!(g.player_vassal_tribute_total_sent_x100(vassal), 1000);

    // Mobilize mandate -> 0% tribute so vassal keeps full commerce for military buildup.
    g.player_set_vassal_mandate(master, vassal, VassalMandate::Mobilize).unwrap();
    assert_eq!(g.player_vassal_tribute_percent(vassal), 0);
    assert_eq!(g.player_vassal_tribute_total_sent_x100(vassal), 0);
    assert_eq!(g.player_get_commerce_rate(vassal, CommerceType::COMMERCE_GOLD), 40);
    assert_eq!(g.player_get_commerce_rate(vassal, CommerceType::COMMERCE_RESEARCH), 60);
    assert_eq!(g.player_get_commerce_rate(master, CommerceType::COMMERCE_GOLD), 20);
    assert_eq!(g.player_get_commerce_rate(master, CommerceType::COMMERCE_RESEARCH), 30);
}

#[test]
fn diplomatic_blob_blocks_third_party_contact_cascades_open_borders_and_shares_raid_cap() {
    let (mut g, p, t, [_c0, _c1, c2]) = three_civs();
    let (master, vassal, third) = (p[0], p[1], p[2]);
    let (tm, tv, tt) = (t[0], t[1], t[2]);
    // (The Raiders trait's bigger raids: tests/raid_war.rs.)
    let raiders = g.d.t::<ffh_data::TraitType>("TRAIT_RAIDERS");
    if g.players[master].traits[raiders] {
        g.player_set_has_trait(master, raiders, false);
    }

    // Give master and third open borders before vassalage.
    g.team_set_open_borders(tm, tt, true);
    g.team_set_open_borders(tt, tm, true);
    assert!(g.player_can_contact(third, vassal), "independent civs can contact each other");

    // Becoming a vassal makes human vassals AI, blocks third-party contact, and syncs open borders.
    g.players[vassal].human = true;
    g.team_set_vassal(tv, tm, true, false);
    assert!(!g.players[vassal].human, "a vassal is always AI-controlled");
    assert!(!g.player_can_contact(third, vassal), "third party cannot contact a vassal directly");
    assert!(!g.player_can_contact(vassal, third), "vassal cannot contact a third party directly");
    assert!(g.player_can_contact(master, vassal), "master can still contact its own vassal");
    assert!(g.teams[tv].open_borders[tm] && g.teams[tm].open_borders[tv], "master and vassal share open borders");
    assert!(g.teams[tv].open_borders[tt] && g.teams[tt].open_borders[tv], "open borders with third party sync to vassal");

    // Closing open borders between master and third cascades to vassal.
    g.team_set_open_borders(tm, tt, false);
    g.team_set_open_borders(tt, tm, false);
    assert!(!g.teams[tv].open_borders[tt] && !g.teams[tt].open_borders[tv], "closing open borders cascades to vassal");

    // Start a raid war from master against third: vassal joins the raid war, and the 2-squad raid
    // cap is counted across master + vassal together; vassal never escalates on its own.
    g.team_declare_raid(tm, tt, false);
    assert!(g.team_in_raid_war(tm, tt) && g.team_in_raid_war(tv, tt));
    let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
    let enemy_x = g.cities[c2].x - 1;
    let enemy_y = g.cities[c2].y;
    let q_enemy = g.map.plot_xy(enemy_x, enemy_y).unwrap();
    g.plot_set_owner(q_enemy, Some(third), false, false);

    // Spawn 2 warriors for master (in separate 1-squad groups or 2 units -> at least 2 squads)
    // and 1 warrior for vassal in third's territory (total > cap 2).
    for dx in [1, 2] {
        let q = g.map.plot_xy(g.cities[c2].x - dx, enemy_y).unwrap();
        g.plot_set_owner(q, Some(third), false, false);
        g.player_init_unit(master, warrior, g.cities[c2].x - dx, enemy_y, None, None);
    }
    g.player_init_unit(vassal, warrior, enemy_x, enemy_y, None, None);

    let bloc_count = g.team_bloc_raid_squads_abroad(tm, tt);
    assert!(bloc_count >= 3, "bloc cap counts master + vassal squads together (got {bloc_count})");
    assert!(g.player_raid_wars_over_cap(vassal).is_empty(), "vassals never escalate a raid war on their own");
    assert_eq!(g.player_raid_wars_over_cap(master), vec![(tt, bloc_count)], "master sees the combined bloc count over cap");
}

#[test]
fn vassals_cannot_win_any_victory() {
    let (mut g, p, t, _) = three_civs();
    g.team_set_vassal(t[1], t[0], true, false);
    // Even if every non-vassal team were eliminated or victory tested directly, a vassal team cannot win.
    for v in g.d.victories.keys() {
        assert_eq!(g.test_victory_team(v, t[1]), (false, false), "vassal team cannot win {:?}", g.d.victories[v].base.type_);
    }
    assert!(g.players[p[1]].alive);
}

#[test]
fn mandates_waypoints_city_transfer_readiness_and_save_load_roundtrip() {
    use ffh_core::vassals::{VassalMandate, VassalReadiness, VassalWaypoint};

    let (mut g, p, t, [c0, c1, c2]) = three_civs();
    let (master, vassal, third) = (p[0], p[1], p[2]);
    let extra_master_city = g.player_init_city(master, 9, 7, true, true);
    g.team_set_vassal(t[1], t[0], true, false);

    // Defaults: Steady, war offense on, raid offense off, waypoint None.
    assert_eq!(g.teams[t[1]].vassal_mandate, VassalMandate::Steady);
    assert!(g.teams[t[1]].vassal_war_offense);
    assert!(!g.teams[t[1]].vassal_raid_offense);
    assert_eq!(g.teams[t[1]].vassal_waypoint, VassalWaypoint::None);

    // Toggle war/raid offense and set mandate.
    g.player_set_vassal_war_offense(master, vassal, false).unwrap();
    g.player_set_vassal_raid_offense(master, vassal, true).unwrap();
    g.player_set_vassal_mandate(master, vassal, VassalMandate::Mobilize).unwrap();
    assert!(!g.teams[t[1]].vassal_war_offense);
    assert!(g.teams[t[1]].vassal_raid_offense);
    assert_eq!(g.teams[t[1]].vassal_mandate, VassalMandate::Mobilize);

    // Readiness: 0 field soldiers under Mobilize -> Unready.
    let status = g.player_vassal_military_status(vassal);
    assert_eq!(status.readiness, VassalReadiness::Unready);
    assert!(status.target_soldiers >= 4);

    // Under Economy with >2 field soldiers -> Overweight.
    let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
    let (vx, vy) = (g.cities[c1].x + 1, g.cities[c1].y);
    for _ in 0..5 {
        g.player_init_unit(vassal, warrior, vx, vy, None, None);
    }
    g.player_set_vassal_mandate(master, vassal, VassalMandate::Economy).unwrap();
    let status_econ = g.player_vassal_military_status(vassal);
    assert_eq!(status_econ.readiness, VassalReadiness::Overweight);
    assert_eq!(status_econ.target_soldiers, 0);

    // Waypoint validation & auto-cleanup.
    assert!(g.player_set_vassal_waypoint(master, vassal, VassalWaypoint::Assault(c0)).is_err(), "cannot assault own bloc city");
    assert!(g.player_set_vassal_waypoint(master, vassal, VassalWaypoint::Defend(c2)).is_err(), "cannot defend enemy city");
    g.player_set_vassal_waypoint(master, vassal, VassalWaypoint::Assault(c2)).unwrap();
    assert_eq!(g.teams[t[1]].vassal_waypoint, VassalWaypoint::Assault(c2));

    // Support master land army waypoint.
    let mu = g.player_init_unit(master, warrior, g.cities[c0].x + 1, g.cities[c0].y, None, None);
    let army = g.army_form(master, &[mu]).expect("master land army");
    g.player_set_vassal_waypoint(master, vassal, VassalWaypoint::Support(army)).unwrap();
    assert_eq!(g.teams[t[1]].vassal_waypoint, VassalWaypoint::Support(army));

    // Save/load roundtrip preserves mandate, toggles, waypoint, and flowing resource tracking.
    let bytes = g.save();
    let g2 = Game::load(g.d, &bytes).expect("save format 84 loads cleanly");
    assert_eq!(g2.teams[t[1]].vassal_mandate, VassalMandate::Economy);
    assert!(!g2.teams[t[1]].vassal_war_offense);
    assert!(g2.teams[t[1]].vassal_raid_offense);
    assert_eq!(g2.teams[t[1]].vassal_waypoint, VassalWaypoint::Support(army));

    // Disbanding the supported army automatically clears the Support waypoint.
    let _ = g.army_disband(master, army);
    assert_eq!(g.teams[t[1]].vassal_waypoint, VassalWaypoint::None);

    // City transfer: capital refused, non-capital passes intact to vassal.
    assert!(g.player_transfer_city_to_vassal(master, vassal, c0).is_err(), "capital cannot be transferred");
    let transfer_plot = g.city_plot(extra_master_city);
    g.player_transfer_city_to_vassal(master, vassal, extra_master_city).unwrap();
    let new_city = g.map.plots[transfer_plot].plot_city.expect("transferred city stands on the same plot");
    assert_eq!(g.cities[new_city].owner, vassal);
    assert_eq!(g.players[vassal].cities.len(), 2);

    // Assault waypoint auto-clears when target city is destroyed.
    g.player_set_vassal_waypoint(master, vassal, VassalWaypoint::Assault(c2)).unwrap();
    g.city_kill(c2, true);
    assert_eq!(g.teams[t[1]].vassal_waypoint, VassalWaypoint::None);
    assert!(!g.cities.contains(c2));
    assert!(g.players[third].cities.is_empty());
}

