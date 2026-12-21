//! Military State's screens (docs/MUSTER.md, section 10): a staged save built by hand on a duel
//! (seed 11, turn 4), no seed's story (`ffh-play stage muster DIR`).
//!
//! The human holds Military State and three cities (its capital and two founded beside it: a cap
//! of 3 armies). In the capital the 1st Army (6 Axemen, 3 Archers) musters two Warriors from the pool
//! and a hero stands beside it. Two groups of Warriors stand outside the cities, so that more
//! soldiers are counted than the allowance and the upkeep curve costs gold.
//!
//! `muster-civic`: the same armies (none commissioned, no muster) with Military State's
//! technology known but the civic not adopted: the civics screen's preview of adopting it.

use std::path::Path;

use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;

/// An army of `units` (type names) of `p` on `plot`.
fn army(g: &mut ffh_core::game::Game, p: PlayerId, plot: PlotIdx, units: &[&str]) -> Result<ArmyId, String> {
    let (x, y) = g.map.xy(plot);
    let ids: Vec<UnitId> = units.iter().map(|&t| g.player_init_unit(p, g.d.t::<UnitType>(t), x, y, None, None)).collect();
    g.army_form(p, &ids).map_err(|e| format!("army: {e}"))
}

/// Writes the staged save of `kind` (`muster`, `muster-civic`) into `dir` (the module comment).
pub fn muster(dir: &Path, kind: &str) -> Result<Json, String> {
    let adopt = match kind {
        "muster" => true,
        "muster-civic" => false,
        other => return Err(format!("unknown stage {other}")),
    };
    let mut s = super::duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let g = &mut s.g;
    let capital = *g.players[h].cities.first().ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    // Free land: not water, not impassable, no city or unit, outside every city's 2 tiles.
    let free = |g: &ffh_core::game::Game, q: PlotIdx| {
        let (x, y) = g.map.xy(q);
        !g.plot_is_water(q)
            && !g.plot_is_impassable(q)
            && g.map.plots[q].units.is_empty()
            && g.map.plots[q].plot_city.is_none()
            && g.cities.ids().into_iter().all(|c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y) >= 3)
    };
    // Two more cities at 4 or 5 tiles of the capital, at least 4 from each other.
    let mut sites: Vec<(i32, i32)> = Vec::new();
    for q in g.map.plot_ids().collect::<Vec<_>>() {
        if sites.len() == 2 {
            break;
        }
        let (x, y) = g.map.xy(q);
        let d = g.plot_distance(x, y, cx, cy);
        if (4..=5).contains(&d) && free(g, q) && g.map.plots[q].owner.is_none_or(|o| o == h) && sites.iter().all(|&(sx, sy)| g.plot_distance(x, y, sx, sy) >= 4) {
            sites.push((x, y));
        }
    }
    if sites.len() < 2 {
        return Err("no room for two cities".into());
    }
    let mut cities = vec![capital];
    for &(x, y) in &sites {
        cities.push(g.player_init_city(h, x, y, true, true));
    }
    // Cities that produce (new cities would make the pool's turns read in the dozens).
    for &c in &cities {
        g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 15);
    }
    // Military State, then no commission: the stage gives one by hand.
    let ms = g.d.civics.keys().find(|&c| g.d.civics[c].commissions).ok_or("no military civic")?;
    if let Some(tech) = g.d.civics[ms].tech_prereq {
        let t = g.players[h].team;
        g.team_set_has_tech(t, tech, true, Some(h), false, false);
    }
    let option = g.d.civics[ms].civic_option_type.ok_or("no civic option")?;
    if adopt {
        g.player_set_civics(h, option, Some(ms));
    }
    for a in g.players[h].armies.clone() {
        if g.armies.get(a).is_some_and(|ar| ar.commissioned) {
            g.army_decommission(h, a)?;
        }
    }
    // The commissioned army in the capital, mustering two Warriors from the pool.
    let cplot = g.city_plot(capital);
    let first = army(g, h, cplot, &["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_ARCHER", "UNIT_ARCHER"])?;
    if adopt {
        g.army_commission(h, first)?;
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        g.army_muster(h, first, &[warrior, warrior], None)?;
    }
    // Two armies of Warriors outside the cities: the soldiers the curve counts.
    let mut field = Vec::new();
    for &city in cities.iter().take(2) {
        let (x0, y0) = (g.cities[city].x, g.cities[city].y);
        let q = g
            .map
            .plot_ids()
            .find(|&q| {
                let (x, y) = g.map.xy(q);
                g.plot_distance(x, y, x0, y0) == 2 && !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].plot_city.is_none()
            })
            .ok_or("no plot for a field army")?;
        let a = army(g, h, q, &["UNIT_WARRIOR"; 19])?;
        field.push(a);
    }
    // A hero beside the army: soldiers of the army can be put into his squad.
    let hero = g.player_init_unit(h, g.d.t::<UnitType>("UNIT_BAMBUR"), cx, cy, None, None);
    g.player_army_sync(h);
    // Keep unrelated research and build prompts out of the shots.
    if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(h, t)) {
        g.player_push_research(h, t, true);
    }
    for city in g.players[h].cities.clone() {
        if !g.city_is_production(city) {
            if let Some(u) = g.d.units.keys().find(|&u| g.city_can_train(city, u, false, false, false, false)) {
                g.city_push_order(city, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    let tally = s.g.player_soldier_tally(h);
    if tally.over <= 0 {
        return Err(format!("no soldier past the allowance: {tally:?}"));
    }
    s.drain_log();
    let turn = s.g.game_turn();
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! {
        "stage" => kind, "save" => paths.save.display().to_string(), "turn" => turn,
        "capital" => capital, "cities" => cities, "army" => first, "field" => field, "hero" => hero,
        "counted" => tally.counted, "over" => tally.over, "civic" => Json::idx(ms),
    })
}
