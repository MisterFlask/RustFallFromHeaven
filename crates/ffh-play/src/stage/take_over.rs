//! `offer-seal`: the human, who can corrupt seals, has a Champion on the failing seal of the Kingdom of
//! the Second Sun (the order's text, and the offer of the Kingdom when it is corrupted). `offer-contract`:
//! the Infernals are in the game, and the human's capital completes Hyborem's Contract this turn.
//! `prophecy`: the human follows the Order and has restored a seal as its follower; its squad of three is on
//! another that is failing.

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

pub fn prophecy(dir: &Path) -> Result<Json, String> {
    use ffh_core::deck::doom::{DoomSlot, DoomState, PROPHECY_RELIGION};
    let mut s = super::game_with(dir, 11, 4, 1, "WORLDSIZE_SMALL", Some("CIVILIZATION_BANNOR"), &[])?;
    let h = s.human;
    let g = &mut s.g;
    let d = g.d;
    let order = d.t::<ReligionType>(PROPHECY_RELIGION);
    g.city_set_has_religion(g.players[h].cities[0], order, true, false, false);
    g.players[h].state_religion_count = 1;
    g.player_set_last_state_religion(h, Some(order));
    let free = super::free_plots_near_capital(g, h)?;
    let site = free.iter().filter_map(|&(x, y)| g.map.plot_xy(x, y)).rfind(|&q| g.map.plots[q].improvement_type.is_none()).ok_or("no free plot")?;
    let first = g.doom.slots.iter().position(|s| s.threshold == 20).ok_or("no first seal")?;
    g.doom.slots[first] = DoomSlot { state: DoomState::Cleansed, by: Some(h), prophesied: true, ..g.doom.slots[first].clone() };
    let i = g.doom_put("DOOM_BLIGHT", 0, site);
    g.global_counter = g.global_counter_limit * 30 / 100;
    g.doom_start(i);
    for u in g.doom.slots[i].guards.clone() {
        g.unit_kill(u, false, None);
    }
    // (The trait the first seal gave comes with the religion.)
    g.player_set_last_state_religion(h, None);
    g.player_set_last_state_religion(h, Some(order));
    let (x, y) = g.map.xy(site);
    let squad: Vec<_> = [4, 17, 9].into_iter().map(|xp| {
        let u = g.player_init_unit(h, d.t::<UnitType>("UNIT_CHAMPION"), x, y, None, None);
        g.units[u].experience = xp;
        u
    }).collect();
    g.player_army_sync(h);
    let army = g.units[squad[0]].army.ok_or("no army")?;
    g.army_join(h, &squad[1..], army)?;
    if let Some(r) = g.unit_doom_act_refusal(squad[0], false) {
        return Err(format!("the seal cannot be restored: {r:?}"));
    }
    let paths = s.save("prophecy").map_err(|e| format!("save: {e:?}"))?;
    let g = &s.g;
    Ok(crate::jobj! { "stage" => "prophecy", "save" => paths.save.display().to_string(), "champion" => squad[0], "best" => squad[1], "city" => g.players[h].cities[0], "site" => crate::jarr![x, y] })
}
