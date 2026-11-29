//! Held cities (docs/VASSALS.md, sections 5 and 5.9): staged saves for the capture's question and
//! the held city's screens, built by hand on a duel (seed 11, turn 4), no seed's story.
//!
//! The world: the human at war with the AI, which has its capital and a second city of size 5
//! with a library, a granary and a market (the target) on the best free site; the target
//! undefended, its Sentinels breached, a human warrior beside it that takes it by walking in; a
//! leader of the AI's civilization free.
//! - `held-city`: the capture is next (the question offers Keep, Raze, Hold).
//! - `held-city-give`: also a vassal of the human of the AI's civilization (Give shown).
//! - `held-city-noleader`: every leader of the AI's civilization in play (Hold refused).
//! - `held-city-held`: the target taken and held, the war on, a warrior of the human in it.
//! - `held-city-peace`: as `held-city-held`, with peace made: ending the turn hands it over.

use std::path::Path;
use std::sync::Arc;

use ffh_core::controller::{ConqueredCityChoice, ConqueredCityQuestion, Controller};
use ffh_core::ffh::cards::{sundering, world};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;

/// A conqueror that holds what it takes (the staged capture of `held-city-held`).
struct Holds;

impl Controller for Holds {
    fn conquered_city_choice(&self, _g: &Game, _p: PlayerId, _c: CityId, _q: &ConqueredCityQuestion) -> ConqueredCityChoice {
        ConqueredCityChoice::Hold
    }
}

/// The best free site for a new city (not on the human's land, away from the cities there are).
fn site(g: &Game, not: PlayerId) -> Result<(i32, i32), String> {
    let taken: Vec<_> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
    let land: Vec<_> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && g.map.plots[q].owner.is_none_or(|p| p != not)).collect();
    let q = world::best_sites(g, &land, 1, None, &taken).first().copied().ok_or("no free site")?;
    Ok(g.map.xy(q))
}

/// Writes the staged save of `kind` (the module comment) into `dir`.
pub fn held_city(dir: &Path, kind: &str) -> Result<Json, String> {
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
    for k in 0..g.city_sentinel_count(c) {
        g.city_set_sentinel_damage(c, k, 100);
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
    match kind {
        "held-city" => {}
        "held-city-give" => {
            let l = sundering::faction_leader(g, civ, &[]).ok_or("no free leader")?;
            let v = g.add_player(l, civ);
            let (vx, vy) = site(g, h)?;
            g.player_init_city(v, vx, vy, true, true);
            let vt = g.players[v].team;
            g.team_meet(my, vt, false);
            g.team_assign_vassal(my, vt, false);
            if !g.players[v].alive || !g.teams[vt].vassal[my] {
                return Err("the staged vassal is not one".into());
            }
            vassal = Some(v);
        }
        "held-city-noleader" => {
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
        "held-city-held" | "held-city-peace" => {
            let human = g.controllers[h].clone();
            g.controllers[h] = Arc::new(Holds);
            g.player_acquire_city(h, c, true, false, true);
            g.controllers[h] = human;
            let held = g.map.plots[city_plot].plot_city.filter(|&n| g.city_is_held(n)).ok_or("the city is not held")?;
            g.player_init_unit(h, warrior, x, y, None, None);
            if kind == "held-city-peace" {
                g.team_make_peace(my, their, false);
            }
            let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
            return Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "city" => held, "x" => x, "y" => y, "enemy" => enemy });
        }
        other => return Err(format!("unknown stage {other}")),
    }
    let paths = s.save(kind).map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => kind, "save" => paths.save.display().to_string(), "city" => c, "unit" => unit, "x" => x, "y" => y, "enemy" => enemy, "vassal" => vassal })
}
