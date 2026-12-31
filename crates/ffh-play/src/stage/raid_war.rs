//! The raid war (docs/RAIDS.md, 13.14): staged saves for its screens, built by hand on a duel
//! (seed 11, turn 4), no seed's story.
//!
//! The world: the land within 2 of the rival's capital cleared to grassland, its first ring the
//! rival's with cottages and two mined hills (improvements in reach), the city held by one
//! Warrior of the rival's (an attack is a battle).
//! - `raid-war`: at peace with the rival; a 2-squad army of the human's (6 Axemen) on the
//!   human's own land at distance 2 of the capital (the border).
//! - `raid-war-on`: the human's raid war on the rival; two armies of the human on the rival's first
//!   ring (2 squads), next to the city (walled): the first, with a Catapult, on a mine, the
//!   second on a cottage.
//! - `raid-war-over`: as `raid-war-on` with a third army on a third plot of the ring (3 squads:
//!   ending the turn asks first).
//! - `raid-war-raided`: the rival's raid war on the human (its leader's declaration a moment);
//!   two armies of the rival's on the first ring of the human's capital.
//! - `raid-war-quiet`: the human's raid war on the rival with no squad on either side's land,
//!   the quiet counter run to its end in the stage: peace and the truce, the message logged.

use std::path::Path;

use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;

/// The plots of the first ring of `(cx, cy)`, in direction order.
fn ring(g: &ffh_core::game::Game, cx: i32, cy: i32) -> Vec<PlotIdx> {
    (0..DirectionType::NUM).filter_map(|i| g.plot_direction(cx, cy, DirectionType::from_usize(i))).collect()
}

/// An army of `n` units of `unit` (by type name) of `p` on `plot`.
fn army(g: &mut ffh_core::game::Game, p: PlayerId, plot: PlotIdx, units: &[&str]) -> Result<(ArmyId, Vec<UnitId>), String> {
    let (x, y) = g.map.xy(plot);
    let ids: Vec<UnitId> = units.iter().map(|&t| g.player_init_unit(p, g.d.t::<UnitType>(t), x, y, None, None)).collect();
    let a = g.army_form(p, &ids).map_err(|e| format!("army: {e}"))?;
    Ok((a, ids))
}

/// Writes the staged save of `kind` (the module comment) into `dir`.
pub fn raid_war(dir: &Path, kind: &str) -> Result<Json, String> {
    let mut s = super::duel_with(dir, 11, 4, None, &[])?;
    let h = s.human;
    let rival = s.g.player_ids().find(|&p| p != h && !s.g.player_is_barbarian(p) && s.g.players[p].alive).ok_or("no rival")?;
    let g = &mut s.g;
    let (ht, rt) = (g.players[h].team, g.players[rival].team);
    g.team_meet(ht, rt, false);
    // Neither leader's trait changes the limit.
    let raiders = g.d.t::<TraitType>("TRAIT_RAIDERS");
    for p in [h, rival] {
        if g.players[p].traits[raiders] {
            g.player_set_has_trait(p, raiders, false);
        }
    }
    let c = *g.players[rival].cities.first().ok_or("no rival city")?;
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    // The rival's countryside: cleared, its first ring owned, improved and worked.
    let plots: Vec<_> = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))).filter_map(|(dx, dy)| g.plot_xy(cx, cy, dx, dy)).collect();
    for u in plots.iter().flat_map(|&q| g.map.plots[q].units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let grass = g.d.t("TERRAIN_GRASS");
    for &q in &plots {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
        g.plot_set_feature_type(q, None);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let (mine, cottage) = (g.d.t::<ImprovementType>("IMPROVEMENT_MINE"), g.d.t::<ImprovementType>("IMPROVEMENT_COTTAGE"));
    let first = ring(g, cx, cy);
    for (i, &q) in first.iter().enumerate() {
        g.plot_set_owner(q, Some(rival), false, false);
        if i == 1 || i == 5 {
            g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
            g.plot_set_improvement_type(q, Some(mine));
        } else {
            g.plot_set_improvement_type(q, Some(cottage));
        }
    }
    for &q in &plots {
        g.plot_update_working_city(q);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    g.city_set_population(c, 5);
    g.city_assign_working_plots(c);
    let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
    let guard = g.player_init_unit(rival, warrior, cx, cy, None, None);
    g.player_army_sync(rival);
    // Walls: the city has defence for a bombard to hit.
    if let Some(civ) = g.player_get_civilization_type(rival) {
        if let Some(b) = g.d.civ_building(civ, g.d.t::<BuildingClassType>("BUILDINGCLASS_WALLS")) {
            g.city_set_num_real_building(c, b, 1);
        }
    }
    let cottages: Vec<PlotIdx> = first.iter().copied().filter(|&q| g.map.plots[q].improvement_type == Some(cottage) && g.plot_in_countryside(q, c)).collect();
    let mines: Vec<PlotIdx> = first.iter().copied().filter(|&q| g.map.plots[q].improvement_type == Some(mine) && g.plot_in_countryside(q, c)).collect();
    if cottages.len() < 2 || mines.is_empty() {
        return Err("fewer than 2 cottages or no mine in the countryside".into());
    }
    let sites: Vec<PlotIdx> = mines.iter().take(1).chain(cottages.iter()).copied().collect();
    let mut armies = Vec::new();
    let mut units = Vec::new();
    let mut at = Vec::new();
    let axes = ["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_AXEMAN"];
    match kind {
        "raid-war" => {
            // The border: a plot of the human's own at distance 2 of the rival's capital.
            let q = plots.iter().copied().find(|&q| {
                let (x, y) = g.map.xy(q);
                g.plot_distance(x, y, cx, cy) == 2 && g.map.plots[q].units.is_empty()
            });
            let q = q.ok_or("no border plot")?;
            g.plot_set_owner(q, Some(h), false, false);
            let (a, u) = army(g, h, q, &["UNIT_AXEMAN"; 6])?;
            armies.push(a);
            units.extend(u);
            at.push(g.map.xy(q));
            if !g.team_can_declare_raid(ht, rt) {
                return Err(format!("the raid is refused: {:?}", g.team_declare_raid_refusal(ht, rt)));
            }
        }
        "raid-war-on" | "raid-war-over" | "raid-war-quiet" => {
            g.team_declare_raid(ht, rt, false);
            // The rival talks (a leader at war refuses to for some turns): the trade screen.
            g.teams[rt].ai_at_war_counter[ht] = 1000;
            let n = match kind {
                "raid-war-on" => 2,
                "raid-war-over" => 3,
                _ => 0,
            };
            for (i, &q) in sites.iter().take(n).enumerate() {
                let list: Vec<&str> = if i == 0 { vec!["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_CATAPULT"] } else { axes.to_vec() };
                let (a, u) = army(g, h, q, &list)?;
                armies.push(a);
                units.extend(u);
                at.push(g.map.xy(q));
            }
            if n > 1 {
                // The second army stands on a Trading Post of the rival's.
                let post = g.d.t::<ImprovementType>("IMPROVEMENT_TRADING_POST");
                g.plot_set_improvement_type(sites[1], Some(post));
            }
            if kind == "raid-war-quiet" {
                // Neither side on the other's land; the counter one turn short, then its step.
                let quiet = g.d.defines.raid_war_quiet_turns;
                g.teams[ht].raid_quiet[rt] = quiet - 1;
                g.teams[rt].raid_quiet[ht] = quiet - 1;
                if g.team_raid_squads_abroad(ht, rt) > 0 || g.team_raid_squads_abroad(rt, ht) > 0 {
                    return Err("a squad stands on the other side's land".into());
                }
                g.team_raid_war_quiet_step(ht);
                if g.teams[ht].at_war[rt] || !g.team_has_truce(ht, rt) {
                    return Err("the quiet end did not end the raid war with a truce".into());
                }
            }
        }
        "raid-war-raided" => {
            g.team_declare_raid(rt, ht, true);
            let capital = g.player_get_capital_city(h).ok_or("no capital")?;
            let (hx, hy) = (g.cities[capital].x, g.cities[capital].y);
            let mine: Vec<PlotIdx> = ring(g, hx, hy).into_iter().filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].owner == Some(h) && g.map.plots[q].units.is_empty()).collect();
            if mine.len() < 2 {
                return Err("fewer than 2 free plots around the capital".into());
            }
            for &q in mine.iter().take(2) {
                let (a, u) = army(g, rival, q, &axes)?;
                armies.push(a);
                units.extend(u);
                at.push(g.map.xy(q));
            }
        }
        other => return Err(format!("unknown stage {other}")),
    }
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
    let ours = s.g.team_raid_squads_abroad(ht, rt);
    let theirs = s.g.team_raid_squads_abroad(rt, ht);
    s.drain_log();
    let turn = s.g.game_turn();
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! {
        "stage" => kind, "save" => paths.save.display().to_string(), "turn" => turn, "rival" => rival, "rival_team" => rt,
        "city" => c, "cx" => cx, "cy" => cy, "guard" => guard, "armies" => armies, "units" => units,
        "at" => Json::Arr(at.iter().map(|&(x, y)| crate::jarr![x, y]).collect()),
        "ours" => ours, "theirs" => theirs,
    })
}
