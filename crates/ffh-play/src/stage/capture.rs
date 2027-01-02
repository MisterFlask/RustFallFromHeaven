//! Captured cities and puppets (docs/VASSALS.md, sections 5 and 5.9): staged saves for the
//! capture's question and a capitulation into a puppet, built by hand on a duel (seed 11, turn 4),
//! no seed's story.
//!
//! The world: the human at war with the AI, which has its capital and a second city of size 5
//! with a library, a granary and a market (the target) on the best free site; the target
//! undefended, a human warrior beside it that takes it by walking in; a
//! leader of the AI's civilization free.
//! - `capture-vassal`: the capture is next (the question offers Keep, Raze, Form a vassal).
//! - `capture-vassal-give`: also a vassal of the human of the AI's civilization (Give shown).
//! - `capture-vassal-noleader`: every leader of the AI's civilization in play (Form refused).
//! - `capture-vassal-carcosa`: the target is Carcosa, and the human has a vassal of the AI's
//!   civilization (Raze and Give are not offered, Form refused).
//! - `capitulate-puppet`: the human knows Code of Laws and has a vassal of the AI's civilization
//!   (the puppet), and has held the AI's capital long enough to demand its capitulation: its
//!   cities then pass to the puppet.
//! - `capital-target`: the human knows Code of Laws and the ground round the AI's capital, at war.
//! - `capital-held`, `capital-due`: the human knows Code of Laws and has held the AI's capital for
//!   three turns, or long enough.

use std::path::Path;

use ffh_core::armageddon::{Lifeboat, LifeboatKind};
use ffh_core::ffh::cards::{sundering, world};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;

/// The best free site for a new city (not on the human's land, away from the cities there are).
fn site(g: &Game, not: PlayerId) -> Result<(i32, i32), String> {
    let taken: Vec<_> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
    let land: Vec<_> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && g.map.plots[q].owner.is_none_or(|p| p != not)).collect();
    let q = world::best_sites(g, &land, 1, None, &taken).first().copied().ok_or("no free site")?;
    Ok(g.map.xy(q))
}

/// `h` holds the capital `enemy` had when their war began, for `turns` turns (`None`: long enough to
/// demand its capitulation).
fn hold_capital(g: &mut Game, h: PlayerId, enemy: PlayerId, turns: Option<i32>) -> Result<(), String> {
    let (my, their) = (g.players[h].team, g.players[enemy].team);
    let plot = g.team_capital_hold(their, my).ok_or("no war capital")?.plot;
    let c = g.map.plots[plot].plot_city.ok_or("no capital")?;
    g.player_acquire_city(h, c, false, true, true);
    // (Its old army around it would invest it, which pauses the count.)
    let c = g.map.plots[plot].plot_city.ok_or("no capital")?;
    for u in g.city_investment_besiegers(c) {
        g.unit_kill(u, false, None);
    }
    let need = g.team_capital_hold(their, my).ok_or("no hold")?.need;
    let w = g.teams[their].war_capitals.0.iter_mut().find(|w| w.enemy == my).ok_or("no war capital")?;
    w.held = turns.unwrap_or(need);
    Ok(())
}

/// Writes the staged save of `kind` (the module comment) into `dir`.
pub fn capture_vassal(dir: &Path, kind: &str) -> Result<Json, String> {
    let d = ffh_data::global();
    let mut s = super::duel_as(dir, 11, 4, None)?;
    let h = s.human;
    let g = &mut s.g;
    let enemy = g.civ_player_ids().find(|&p| p != h && g.players[p].alive).ok_or("no AI")?;
    let civ = g.player_get_civilization_type(enemy).ok_or("the AI has no civilization")?;
    let (my, their) = (g.players[h].team, g.players[enemy].team);
    g.team_meet(my, their, false);
    // The target: a second city of the AI's, size 5, three buildings, its own culture.
    let (x, y) = site(g, h)?;
    let c = g.player_init_city(enemy, x, y, true, true);
    g.city_set_population(c, 5);
    g.city_set_culture_times100(c, enemy, 20_000, true, false);
    for name in ["BUILDINGCLASS_LIBRARY", "BUILDINGCLASS_GRANARY", "BUILDINGCLASS_MARKET"] {
        if let Some(b) = d.civ_building(civ, d.t::<BuildingClassType>(name)) {
            g.city_set_num_real_building(c, b, 1);
        }
    }
    let city_plot = g.city_plot(c);
    for u in g.map.plots[city_plot].units.clone() {
        g.unit_kill(u, false, None);
    }
    g.team_declare_war(my, their, false, None);
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let mut attacker = None;
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
        let Some(p) = g.plot_xy(x, y, dx, dy) else { continue };
        if g.plot_is_water(p) || g.plot_is_impassable(p) || !g.map.plots[p].units.is_empty() {
            continue;
        }
        let (px, py) = g.map.xy(p);
        let u = g.player_init_unit(h, warrior, px, py, None, None);
        if g.unit_can_move_or_attack_into(u, city_plot, false) {
            attacker = Some(u);
            break;
        }
        g.unit_kill(u, false, None);
    }
    let unit = attacker.ok_or("no plot to attack from")?;
    if sundering::faction_leader(g, civ, &[]).is_none() {
        return Err("no leader of the AI's civilization is free".into());
    }
    // Keep unrelated research and build prompts out of the shots.
    if let Some(t) = d.techs.keys().find(|&t| g.player_can_research(h, t)) {
        g.player_push_research(h, t, true);
    }
    for city in g.players[h].cities.clone() {
        if !g.city_is_production(city) {
            if let Some(u) = d.units.keys().find(|&u| g.city_can_train(city, u, false, false, false, false)) {
                g.city_push_order(city, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
            }
        }
    }
    let mut vassal = None;
    // A vassal of the human of the AI's civilization (the puppet).
    let make_vassal = |g: &mut Game| -> Result<PlayerId, String> {
        let l = sundering::faction_leader(g, civ, &[]).ok_or("no free leader")?;
        let v = g.add_player(l, civ);
        let (vx, vy) = site(g, h)?;
        g.player_init_city(v, vx, vy, true, true);
        let vt = g.players[v].team;
        g.team_meet(my, vt, false);
        g.team_meet(their, vt, false);
        g.team_assign_vassal(my, vt, false);
        if !g.players[v].alive || !g.teams[vt].vassal[my] {
            return Err("the staged vassal is not one".into());
        }
        Ok(v)
    };
    match kind {
        "capture-vassal" => {}
        "capture-vassal-give" => vassal = Some(make_vassal(g)?),
        "capture-vassal-carcosa" => {
            vassal = Some(make_vassal(g)?);
            g.armageddon.lifeboats.push(Lifeboat { kind: LifeboatKind::Carcosa, building: None, plot: city_plot, razed: false });
            g.cities[c].name = "Carcosa".into();
        }
        "capture-vassal-noleader" => {
            let mut n = 0;
            while let Some(l) = sundering::faction_leader(g, civ, &[]) {
                let q = g.add_player(l, civ);
                g.players[q].ever_alive = true;
                n += 1;
                if n > 200 {
                    return Err("the leaders never run out".into());
                }
            }
        }
        "capitulate-puppet" => {
            vassal = Some(make_vassal(g)?);
            g.team_set_has_tech(my, d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(h), false, false);
            hold_capital(g, h, enemy, None)?;
            g.player_kill_units(enemy);
        }
        "capital-target" => {
            g.team_set_has_tech(my, d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(h), false, false);
            let (cx, cy) = g.map.xy(g.team_capital_hold(their, my).ok_or("no war capital")?.plot);
            for dx in -3..=3 {
                for dy in -3..=3 {
                    if let Some(q) = g.plot_xy(cx, cy, dx, dy) {
                        g.plot_set_revealed(q, my, true, false, None, false);
                    }
                }
            }
        }
        "capital-held" | "capital-due" => {
            g.team_set_has_tech(my, d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(h), false, false);
            hold_capital(g, h, enemy, (kind == "capital-held").then_some(3))?;
        }
        other => return Err(format!("unknown stage {other}")),
    }
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "city" => c, "unit" => unit, "x" => x, "y" => y, "enemy" => enemy, "vassal" => vassal })
}
