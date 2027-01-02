//! Vassal control, commerce tribute, diplomatic blob, and map waypoints through the play protocol
//! (docs/VASSALS.md, section 6).

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_core::vassals::{VassalMandate, VassalWaypoint};
use ffh_data::*;
use ffh_play::command::{CmdErr, CmdOk, Command};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::query::Query;
use ffh_play::{Json, Session, SessionOptions, Stop};

fn realm_with_vassal(seed: u32) -> (Session, PlayerId, PlayerId, Vec<CityId>) {
    let ng = common::steady_duel(seed);
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).unwrap();
    let (x, y) = (s.g.units[settler].x, s.g.units[settler].y);
    s.g.player_init_city(h, x, y, true, true);
    let plots: Vec<PlotIdx> = s.g.map.plot_ids().collect();
    for q in plots {
        if s.g.players[h].cities.len() >= 5 {
            break;
        }
        let (x, y) = s.g.map.xy(q);
        let clear = s.g.cities.iter().all(|(_, c)| s.g.plot_distance(c.x, c.y, x, y) >= 3);
        if clear && s.g.player_can_found(h, x, y, false) {
            s.g.player_init_city(h, x, y, true, true);
        }
    }
    let cities = s.g.players[h].cities.clone();
    assert_eq!(cities.len(), 5);
    assert!(matches!(s.execute(&Command::FormVassal { cities: cities[2..5].to_vec() }), Ok(CmdOk::Applied { .. })));
    let v = s.g.player_ids().find(|&p| s.g.players[p].parent == Some(h)).expect("formed vassal");
    let rival = s.g.civ_player_ids().find(|&p| p != h && p != v).expect("rival");
    // Ensure rival has a city and we have met them.
    if s.g.players[rival].cities.is_empty() {
        for q in s.g.map.plot_ids().collect::<Vec<_>>() {
            let (rx, ry) = s.g.map.xy(q);
            let clear = s.g.cities.iter().all(|(_, c)| s.g.plot_distance(c.x, c.y, rx, ry) >= 4);
            if clear && s.g.player_can_found(rival, rx, ry, false) {
                s.g.player_init_city(rival, rx, ry, true, true);
                break;
            }
        }
    }
    let ht = s.g.players[h].team;
    let rt = s.g.players[rival].team;
    s.g.team_meet(ht, rt, false);
    for q in s.g.map.plot_ids().collect::<Vec<_>>() {
        s.g.plot_set_revealed(q, ht, true, false, None, false);
    }
    let master_cities = s.g.players[h].cities.clone();
    (s, v, rival, master_cities)
}

#[test]
fn vassals_query_and_commands_drive_mandates_offense_waypoints_tribute_and_transfer() {
    let (mut s, v, rival, master_cities) = realm_with_vassal(31);
    let h = s.human;
    let vt = s.g.players[v].team;
    let rival_city = s.g.players[rival].cities[0];

    // Give vassal clean commerce so tribute is non-zero under Steady.
    s.g.players[v].commerce_rate[CommerceType::COMMERCE_GOLD.idx()] = 2000;
    s.g.players[v].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 3000;

    // A Dominion (docs/VASSALS.md, section 1): its research is the human's, and it pays nothing.
    let q = s.query(&Query::Vassals).unwrap();
    let adds = s.g.player_dominion_research(v, None);
    assert!(adds >= 30);
    let of = |j: &Json, k: &str| j.get(k).cloned();
    let card = q.get("vassals").unwrap().as_arr().unwrap()[0].clone();
    assert_eq!((of(&card, "kind"), of(&card, "tribute_percent")), (Some(Json::from("Dominion")), Some(Json::Int(0))));
    assert_eq!(of(&card, "dominion_research"), Some(Json::Int(adds as i64)));
    assert_eq!(of(q.get("summary").unwrap(), "dominion_research"), Some(Json::Int(adds as i64)));
    assert_eq!(of(q.get("summary").unwrap(), "tribute_commerce_x100"), Some(Json::Int(0)));

    // The same as a Tributary pays.
    s.g.teams[vt].dominion.0 = false;
    // Query::Vassals returns summary + one card with tribute and readiness.
    let q = s.query(&Query::Vassals).unwrap();
    let summary = q.get("summary").unwrap();
    assert_eq!(summary.get("count"), Some(&Json::Int(1)));
    assert_eq!(summary.get("tribute_commerce_x100"), Some(&Json::Int(500)));
    let vassals = q.get("vassals").unwrap().as_arr().unwrap();
    assert_eq!(vassals.len(), 1);
    assert_eq!(vassals[0].get("id"), Some(&Json::from(v)));
    assert_eq!(vassals[0].get("mandate"), Some(&Json::Int(VassalMandate::Steady as i64)));
    assert_eq!(vassals[0].get("tribute_percent"), Some(&Json::Int(10)));
    assert_eq!(vassals[0].get("war_offense"), Some(&Json::Bool(true)));
    assert_eq!(vassals[0].get("raid_offense"), Some(&Json::Bool(false)));

    // Finance gold_parts in View exposes vassal tribute fields.
    let view = s.query(&Query::View).unwrap();
    assert_eq!(view.get("vassals_count"), Some(&Json::Int(1)));
    let gp = view.get("me").unwrap().get("gold_parts").unwrap();
    let g_trib = gp.get("vassal_tribute_gold_x100").and_then(Json::as_i64).unwrap();
    let r_trib = gp.get("vassal_tribute_research_x100").and_then(Json::as_i64).unwrap();
    assert_eq!(g_trib + r_trib, 500);
    assert!(!gp.get("vassal_tribute_calc").unwrap().as_arr().unwrap().is_empty());

    // Set Mobilize via bloc-wide command -> 0% tribute.
    assert!(matches!(s.execute(&Command::VassalMandate { vassal: None, mandate: VassalMandate::Mobilize as u8 }), Ok(CmdOk::Applied { .. })));
    assert_eq!(s.g.teams[vt].vassal_mandate, VassalMandate::Mobilize);
    let q2 = s.query(&Query::Vassals).unwrap();
    assert_eq!(q2.get("summary").unwrap().get("tribute_commerce_x100"), Some(&Json::Int(0)));

    // Toggle war & raid offense.
    assert!(matches!(
        s.execute(&Command::VassalOffense { vassal: Some(v), war: Some(false), raid: Some(true) }),
        Ok(CmdOk::Applied { .. })
    ));
    assert!(!s.g.teams[vt].vassal_war_offense);
    assert!(s.g.teams[vt].vassal_raid_offense);

    // Pin Assault waypoint on rival city via bloc-wide command, then clear.
    assert!(matches!(
        s.execute(&Command::VassalWaypoint { vassal: None, kind: "assault".to_string(), target: Some(rival_city.0 as i64) }),
        Ok(CmdOk::Applied { .. })
    ));
    assert_eq!(s.g.teams[vt].vassal_waypoint, VassalWaypoint::Assault(rival_city));
    let q3 = s.query(&Query::Vassals).unwrap();
    let wp = q3.get("vassals").unwrap().as_arr().unwrap()[0].get("waypoint").unwrap();
    assert_eq!(wp.get("kind").and_then(Json::as_str), Some("assault"));
    assert_eq!(wp.get("target"), Some(&Json::Int(rival_city.0 as i64)));

    assert!(matches!(
        s.execute(&Command::VassalWaypoint { vassal: Some(v), kind: "none".to_string(), target: None }),
        Ok(CmdOk::Applied { .. })
    ));
    assert_eq!(s.g.teams[vt].vassal_waypoint, VassalWaypoint::None);

    // Transfer capital is refused; transfer non-capital succeeds intact.
    let capital = s.g.player_get_capital_city(h).unwrap();
    let spare = master_cities.iter().copied().find(|&c| c != capital).unwrap();
    let spare_plot = s.g.city_plot(spare);
    assert!(matches!(s.execute(&Command::VassalTransferCity { vassal: v, city: capital }), Err(CmdErr::Cannot(_))));
    assert!(matches!(s.execute(&Command::VassalTransferCity { vassal: v, city: spare }), Ok(CmdOk::Applied { .. })));
    let new_city = s.g.map.plots[spare_plot].plot_city.expect("transferred city on same plot");
    assert_eq!(s.g.cities[new_city].owner, v);
}

#[test]
fn foreign_affairs_reports_rival_vassal_diplomatic_blob() {
    let (mut s, _v, rival, _) = realm_with_vassal(37);
    let h = s.human;
    let ht = s.g.players[h].team;
    let rt = s.g.players[rival].team;

    // Make rival hold its own vassal by giving rival 4 cities and forming a vassal from 3 of them.
    let plots: Vec<PlotIdx> = s.g.map.plot_ids().collect();
    for q in plots {
        if s.g.players[rival].cities.len() >= 4 {
            break;
        }
        let (x, y) = s.g.map.xy(q);
        let clear = s.g.cities.iter().all(|(_, c)| s.g.plot_distance(c.x, c.y, x, y) >= 3);
        if clear && s.g.player_can_found(rival, x, y, false) {
            s.g.player_init_city(rival, x, y, true, true);
        }
    }
    let rival_cities = s.g.players[rival].cities.clone();
    assert!(rival_cities.len() >= 4);
    let rival_vassal = s.g.player_form_vassal(rival, &rival_cities[1..4]).expect("rival forms a vassal");
    let rvt = s.g.players[rival_vassal].team;
    s.g.team_meet(ht, rvt, false);

    // Human cannot contact rival's vassal directly; Query::Players identifies its master.
    assert!(!s.g.player_can_contact(h, rival_vassal));
    let players = s.query(&Query::Players).unwrap();
    let row = players
        .get("players")
        .unwrap()
        .as_arr()
        .unwrap()
        .iter()
        .find(|p| p.get("id") == Some(&Json::from(rival_vassal)))
        .expect("rival vassal is listed in Foreign Affairs");
    assert_eq!(row.get("contact"), Some(&Json::Bool(false)));
    assert_eq!(row.get("master"), Some(&Json::from(rival)));
    assert!(row.get("master_name").and_then(Json::as_str).is_some());
    assert!(s.g.teams[rvt].vassal[rt]);
}
