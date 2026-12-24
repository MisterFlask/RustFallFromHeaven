//! The Council of Esus as the human's state religion (`ffh_core::council`): staged saves for its
//! screens, built by hand on a duel (seed 11, turn 4).
//! - `council`: at war with the rival, the human's army (three Champions, a Shadow and a
//!   Longbowman) stands beside a rival city that has had the Council for long enough: two of the five
//!   guards desert before its attack.
//! - `council-field`: the same, and a rival squad stands in the open beside the army (`fx`, `fy`): the
//!   plan of an attack on it is an ambush.
//! - `council-peace`: the same at peace: the question of a deniable raid war.

use std::path::Path;

use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;

pub fn council(dir: &Path, kind: &str) -> Result<Json, String> {
    let mut s = super::duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let g = &mut s.g;
    let d = g.d;
    let rival = g.player_ids().find(|&p| p != h && !g.player_is_barbarian(p) && g.players[p].alive).ok_or("no rival")?;
    let c = *g.players[rival].cities.first().ok_or("no city")?;
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let plots: Vec<PlotIdx> = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))).filter_map(|(dx, dy)| g.plot_xy(cx, cy, dx, dy)).collect();
    let remove: Vec<UnitId> = plots.iter().flat_map(|&q| g.map.plots[q].units.clone()).filter(|&u| !g.unit_is_city_guard(u)).collect();
    for u in remove {
        if g.units.contains(u) {
            g.unit_remove_quietly(u);
        }
    }
    for q in plots {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, d.t("TERRAIN_GRASS"), false);
        g.plot_set_feature_type(q, None);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let (us, them) = (g.players[h].team, g.players[rival].team);
    g.team_meet(us, them, false);
    // Full squads on both sides: five guards.
    for t in [us, them] {
        for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
            g.team_set_has_tech(t, d.t(tech), true, None, false, false);
        }
    }
    g.city_set_num_real_building(c, d.t("BUILDING_WALLS"), 1);
    g.city_sync_guard_type(c);
    while (g.city_guard_units(c).len() as i32) < g.city_guard_cap(c) {
        let ty = g.units[*g.city_guard_units(c).first().ok_or("no guards")?].unit_type;
        g.player_init_unit(rival, ty, cx, cy, None, None);
    }
    let esus: ReligionType = d.t("RELIGION_COUNCIL_OF_ESUS");
    if !g.player_is_state_religion(h) {
        g.player_change_state_religion_count(h, 1);
    }
    g.player_set_last_state_religion(h, Some(esus));
    g.city_set_has_religion(c, esus, true, false, false);
    g.cities[c].betrayal_turn = ffh_core::council::BetrayalTurn(0);
    if kind != "council-peace" {
        g.team_declare_war(us, them, false, None);
    }
    let at = (0..DirectionType::NUM)
        .filter_map(|i| g.plot_direction(cx, cy, DirectionType::from_usize(i)))
        .find(|&q| !g.plot_is_water(q) && g.map.plots[q].plot_city.is_none())
        .ok_or("no plot beside the city")?;
    let (x, y) = g.map.xy(at);
    let units: Vec<UnitId> = ["UNIT_CHAMPION", "UNIT_CHAMPION", "UNIT_CHAMPION", "UNIT_SHADOW", "UNIT_LONGBOWMAN"].iter().map(|t| g.player_init_unit(h, d.t(t), x, y, None, None)).collect();
    let army = g.army_form(h, &units)?;
    let field = (0..DirectionType::NUM)
        .filter_map(|i| g.plot_direction(x, y, DirectionType::from_usize(i)))
        .find(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].plot_city.is_none() && g.map.plots[q].units.is_empty())
        .ok_or("no open plot beside the army")?;
    let (fx, fy) = g.map.xy(field);
    if kind == "council-field" {
        let foes: Vec<UnitId> = ["UNIT_CHAMPION", "UNIT_CHAMPION", "UNIT_CHAMPION", "UNIT_LONGBOWMAN", "UNIT_MAGE"].iter().map(|t| g.player_init_unit(rival, d.t(t), fx, fy, None, None)).collect();
        g.army_form(rival, &foes)?;
    }
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "rival" => rival, "city" => c, "x" => cx, "y" => cy, "fx" => fx, "fy" => fy, "army" => army, "units" => super::g_ids(&units) })
}
