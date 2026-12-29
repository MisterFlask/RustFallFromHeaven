//! The resources that speed a building up, in the production list and the tech inspector
//! (`view::speeds`): connected, in the borders, neither.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdOk, Command};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::query::Query;
use ffh_play::{Json, Session, SessionOptions, Stop};

fn find(list: &Json, key: &str, i: usize) -> Json {
    list.as_arr().unwrap().iter().find(|x| x.get(key).and_then(Json::as_i64) == Some(i as i64)).cloned().unwrap_or_else(|| panic!("no {key} {i}"))
}

#[test]
fn a_wonder_shows_where_the_player_stands_with_its_resources() {
    let d = ffh_data::global();
    let mut s = Session::new_game(&common::steady_duel(5), Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| d.units[s.g.units[u].unit_type].found).unwrap();
    let r = s.execute(&Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    let c = s.g.players[h].cities[0];
    let hearth = d.t::<BuildingType>("BUILDING_FIRST_HEARTH");
    let (wheat, cow) = (d.t::<BonusType>("BONUS_WHEAT"), d.t::<BonusType>("BONUS_COW"));
    let team = s.g.players[h].team;
    s.g.teams[team].has_tech[d.t::<TechType>("TECH_AGRICULTURE")] = true;

    // Neither resource in the borders, then a herd of cows there with no pasture.
    let ours: Vec<PlotIdx> = s.g.map.plot_ids().filter(|&q| s.g.map.plots[q].owner == Some(h)).collect();
    for &q in &ours {
        s.g.map.plots[q].bonus_type = None;
    }
    s.g.cities[c].num_bonuses[wheat] = 0;
    s.g.cities[c].num_bonuses[cow] = 0;
    let states = |s: &Session, b: BonusType| {
        let city = s.query(&Query::City { city: c }).unwrap();
        let listed: Vec<Json> = city.get("buildable").and_then(Json::as_arr).unwrap().iter().filter(|x| x.get("order").and_then(Json::as_i64) == Some(OrderType::ORDER_CONSTRUCT.idx() as i64)).cloned().collect();
        let in_city = find(&Json::Arr(listed), "type", hearth.idx()).get("speeds").unwrap().clone();
        let techs = s.query(&Query::Techs).unwrap();
        let in_tech = find(techs.get("now").unwrap().get("speeds").unwrap(), "building", hearth.idx()).get("rows").unwrap().clone();
        [in_city, in_tech].map(|rows| {
            let row = find(&rows, "bonus", b.idx());
            assert_eq!(row.get("percent").and_then(Json::as_i64), Some(50));
            row.get("state").and_then(Json::as_str).unwrap().to_owned()
        })
    };
    assert_eq!(states(&s, cow), ["none", "none"]);
    let centre = s.g.city_plot(c);
    let pasture = *ours.iter().find(|&&q| q != centre).unwrap();
    s.g.map.plots[pasture].bonus_type = Some(cow);
    assert_eq!(states(&s, cow), ["borders", "borders"]);
    assert_eq!(states(&s, wheat), ["none", "none"]);

    // Each connected resource adds 50% production, both 100%.
    let base = s.g.city_production_modifier_building(c, hearth);
    s.g.city_change_num_bonuses(c, wheat, 1);
    assert_eq!(states(&s, wheat), ["connected", "connected"]);
    assert_eq!(s.g.city_production_modifier_building(c, hearth), base + 50);
    s.g.city_change_num_bonuses(c, cow, 1);
    assert_eq!(s.g.city_production_modifier_building(c, hearth), base + 100);
}
