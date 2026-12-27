//! `planar-gate`: the human's Sheaim capital with a Planar Gate, a Mage Guild and a Grove, set to
//! the Manticore, with some charge and one gate creature (the city screen's Planar Gate section).

use std::path::Path;

use ffh_data::*;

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
    g.player_set_gate_creature(h, c, d.t("UNIT_MANTICORE")).map_err(|e| format!("{e:?}"))?;
    g.cities[c].planar_gate.charge = 170;
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    g.player_init_unit(h, d.t("UNIT_CHAOS_MARAUDER"), x, y, None, None);
    let paths = s.save("planar-gate").map_err(|e| format!("save: {e:?}"))?;
    Ok(crate::jobj! { "stage" => "planar-gate", "save" => paths.save.display().to_string(), "city" => c })
}
