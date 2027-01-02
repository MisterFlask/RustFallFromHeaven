//! `planar-gate`: the human's Sheaim capital with a Planar Gate, a Mage Guild and a Grove, set to
//! the Manticore, with some charge and one gate creature (the city screen's Planar Gate section); and a
//! wild gate two or three tiles off with a creature on it (its tag and tooltip on the map). The human
//! has broken two seals, which the gates' calculation counts, and has a Champion on a third (what
//! breaking it gives).

use std::path::Path;

use ffh_core::deck::doom::DoomState;
use ffh_core::ffh::wild_gate::{WildGate, WildGateKind};

use crate::json::Json;

pub fn planar_gate(dir: &Path) -> Result<Json, String> {
    let mut s = super::duel_as(dir, 11, 4, Some("CIVILIZATION_SHEAIM"))?;
    let h = s.human;
    let g = &mut s.g;
    let d = g.d;
    let c = *g.players[h].cities.first().ok_or("no city")?;
    for b in ["BUILDING_PLANAR_GATE", "BUILDING_MAGE_GUILD", "BUILDING_GROVE"] {
        g.city_set_num_real_building(c, d.t(b), 1);
    }
    // The Elegy of the Sheaim, for the failing seal below.
    let team = g.players[h].team;
    g.team_set_has_tech(team, d.t("TECH_WAY_OF_THE_WICKED"), true, Some(h), false, false);
    g.player_set_gate_creature(h, c, d.t("UNIT_MANTICORE")).map_err(|e| format!("{e:?}"))?;
    g.cities[c].planar_gate.charge = 170;
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    g.player_init_unit(h, d.t("UNIT_CHAOS_MARAUDER"), x, y, None, None);
    let (champion, site) = super::stage_event(g, h)?;
    for slot in g.doom.slots.iter_mut().filter(|s| s.card.is_some() && s.threshold <= 30) {
        (slot.state, slot.by) = (DoomState::Failed, Some(h));
    }
    let wild = g.map.plot_ids().find(|&q| {
        let (qx, qy) = g.map.xy(q);
        (2..=3).contains(&g.plot_distance(x, y, qx, qy)) && !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty()
    });
    let wild = wild.ok_or("no tile for the wild gate")?;
    let (wx, wy) = g.map.xy(wild);
    g.plot_set_revealed(wild, team, true, false, None, false);
    let guard = g.player_init_unit(h, d.t("UNIT_CHAOS_MARAUDER"), wx, wy, None, None);
    g.wild_gates.push(WildGate { kind: WildGateKind::Seal, plot: wild, owner: h, charge: 30, units: vec![guard] });
    let paths = s.save("planar-gate").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "planar-gate", "save" => paths.save.display().to_string(), "city" => c, "wild" => crate::jarr![wx, wy], "champion" => champion, "site" => crate::jarr![site.0, site.1] })
}
