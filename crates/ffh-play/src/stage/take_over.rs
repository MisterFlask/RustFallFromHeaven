//! `offer-seal`: the human, who can corrupt seals, has a Champion on the failing seal of the Kingdom of
//! the Second Sun (the order's text, and the offer of the Kingdom when it is corrupted). `offer-contract`:
//! the Infernals are in the game, and the human's capital completes Hyborem's Contract this turn.

use std::path::Path;

use ffh_core::deck::doom::{CORRUPTION_RELIGION, CORRUPTION_TECH};
use ffh_data::*;

use crate::json::Json;

pub fn offer_seal(dir: &Path) -> Result<Json, String> {
    let mut s = super::game_with(dir, 11, 4, 1, "WORLDSIZE_SMALL", Some("CIVILIZATION_BANNOR"), &[])?;
    let h = s.human;
    let g = &mut s.g;
    let d = g.d;
    let team = g.players[h].team;
    g.team_set_has_tech(team, d.t::<TechType>(CORRUPTION_TECH), true, Some(h), false, false);
    g.players[h].last_state_religion = Some(d.t::<ReligionType>(CORRUPTION_RELIGION));
    let free = super::free_plots_near_capital(g, h)?;
    let site = free.iter().filter_map(|&(x, y)| g.map.plot_xy(x, y)).rfind(|&q| g.map.plots[q].improvement_type.is_none()).ok_or("no free plot")?;
    let i = g.doom_put("DOOM_SCALED_KINGDOM", 0, site);
    g.global_counter = g.global_counter_limit * 30 / 100;
    g.doom_start(i);
    for u in g.doom.slots[i].guards.clone() {
        g.unit_kill(u, false, None);
    }
    let (x, y) = g.map.xy(site);
    let champion = g.player_init_unit(h, d.t::<UnitType>("UNIT_CHAMPION"), x, y, None, None);
    if let Some(r) = g.unit_doom_act_refusal(champion, true) {
        return Err(format!("the seal cannot be broken: {r:?}"));
    }
    let paths = s.save("offer-seal").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "offer-seal", "save" => paths.save.display().to_string(), "champion" => champion, "site" => crate::jarr![x, y] })
}

pub fn offer_contract(dir: &Path) -> Result<Json, String> {
    let mut s = super::duel_as(dir, 11, 4, Some("CIVILIZATION_BANNOR"))?;
    let h = s.human;
    let g = &mut s.g;
    let d = g.d;
    let contract = g.contract_project().ok_or("no Contract")?;
    let c = g.player_get_capital_city(h).ok_or("no capital")?;
    let site = g.map.plot_ids().map(|q| g.map.xy(q)).filter(|&(x, y)| g.player_can_found(h, x, y, false)).last().ok_or("no site")?;
    let infernals = g.infernals_new_player();
    g.player_init_city(infernals, site.0, site.1, true, true);
    for t in [d.projects[contract].tech_prereq].into_iter().flatten() {
        g.team_set_has_tech(g.players[h].team, t, true, Some(h), false, false);
    }
    let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
    g.city_set_has_religion(c, veil, true, false, false);
    g.players[h].last_state_religion = Some(veil);
    g.city_push_order(c, OrderType::ORDER_CREATE, contract.0 as i32, -1, false, false, false, true);
    g.cities[c].project_production[contract] = g.city_production_needed_project(c, contract);
    let paths = s.save("offer-contract").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "offer-contract", "save" => paths.save.display().to_string(), "city" => c })
}
