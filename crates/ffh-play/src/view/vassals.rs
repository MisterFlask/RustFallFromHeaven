//! Forming a vassal of the human's own cities (docs/VASSALS.md, section 4): the `form_vassal`
//! query (the picker: the human's cities, the ruler, the effect, the refusal) and the texts the
//! `form_vassal` command answers with. Rules text, bare (CLAUDE.md, "Rules text and tooltips").

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::player::turn::FormVassalRefusal;

use crate::json::Json;
use crate::view::{city_name, Viewer};

/// The picker's title and the button's label.
pub const TITLE: &str = "Form a vassal";
pub const BUTTON: &str = "Form vassal";
/// What forming does.
pub const EFFECT: &str = "Effect: these cities and the land units in them pass to a new civilization, except heroes and units that need a state religion or civic it does not have. It is your vassal for the rest of the game.";

/// The player-facing reason for refusal `r`.
pub fn refusal_text(g: &Game, r: FormVassalRefusal) -> String {
    match r {
        FormVassalRefusal::Off => "Vassals are switched off in this game.".to_string(),
        FormVassalRefusal::AVassal => "A vassal cannot form a vassal.".to_string(),
        FormVassalRefusal::TooFew => format!("Needs at least {} cities.", g.d.defines.vassal_min_cities),
        FormVassalRefusal::NoCapital => "Needs a capital.".to_string(),
        FormVassalRefusal::Capital => "The capital cannot be given.".to_string(),
        FormVassalRefusal::Carcosa => "Carcosa cannot be given away.".to_string(),
        FormVassalRefusal::Lifeboat => ffh_core::armageddon::LIFEBOAT_BY_CONQUEST.to_string(),
        FormVassalRefusal::NoLeader => "No leader is free to rule it.".to_string(),
    }
}

/// The capitulation item's text (docs/VASSALS.md, 5.4) when `capitulator`'s capitulation to
/// `master`'s team would pass it whole to a puppet of its civilization, as `viewer` reads it: the
/// master's side `Capitulation: their cities pass to Sabathiel of the Bannor, your vassal.`, the
/// capitulator `Capitulation: your cities pass to Sabathiel of the Bannor. Your game ends.`;
/// `None` when it would make a vassal as before (or `viewer` is neither).
pub fn capitulation_text(g: &Game, capitulator: PlayerId, master: PlayerId, viewer: PlayerId) -> Option<String> {
    let mt = g.players[master].team;
    let puppet = g.player_capitulation_puppet(capitulator, mt)?;
    let (name, civ) = (g.player_get_name(puppet), g.player_get_civilization_short_description(puppet));
    if g.players[viewer].team == mt {
        Some(format!("Capitulation: their cities pass to {name} of the {civ}, your vassal."))
    } else if viewer == capitulator {
        Some(format!("Capitulation: your cities pass to {name} of the {civ}. Your game ends."))
    } else {
        None
    }
}

/// Why `cities` is not a list the rule can be asked about for `h` (an invalid request, not a
/// refusal): a city that is gone or not `h`'s, or one listed twice.
pub fn check_cities(g: &Game, h: PlayerId, cities: &[CityId]) -> Result<(), String> {
    for (i, &c) in cities.iter().enumerate() {
        match g.cities.get(c) {
            None => return Err(format!("city {} does not exist", c.0)),
            Some(city) if city.owner != h => return Err(format!("city {} is not yours", c.0)),
            Some(_) => {}
        }
        if cities[..i].contains(&c) {
            return Err(format!("city {} is listed twice", c.0));
        }
    }
    Ok(())
}

/// The confirmation's question for `n` cities.
pub fn confirm_text(n: usize) -> String {
    format!("Form a vassal of {n} cities? This cannot be undone.")
}

/// `form_vassal {cities}`: the picker for the human, with `cities` chosen. `cities`: each of the
/// human's cities (`id`, `name`, `capital`, `chosen`, and `disabled`: why it cannot be chosen, the
/// capital's and Carcosa's); `chosen_line` (`Cities chosen: 2. Needs at least 3.`, or `Cities chosen: 3.`);
/// `ruler` (`Ruler: Sabathiel, Bannor.`, null without a free leader); `effect`; `refusal` (the
/// rule's first failing reason, null when it would form); `confirm` (the question asked before
/// it is done); `title` and `button`.
pub fn form_vassal(v: &Viewer, chosen: &[CityId]) -> Result<Json, crate::query::QueryErr> {
    let g = v.g;
    let d = g.d;
    check_cities(g, v.h, chosen).map_err(crate::query::invalid)?;
    let capital = g.player_get_capital_city(v.h);
    let demonic = g.player_forms_demonic_vassal(v.h);
    let cities: Vec<Json> = g.players[v.h]
        .cities
        .iter()
        .map(|&c| {
            let is_capital = Some(c) == capital;
            let barred = if is_capital {
                Some(FormVassalRefusal::Capital)
            } else if g.city_raze_protected(c) {
                Some(FormVassalRefusal::Carcosa)
            } else {
                (demonic && g.city_is_lifeboat_site(c)).then_some(FormVassalRefusal::Lifeboat)
            };
            crate::jobj! {
                "id" => c,
                "name" => city_name(g, c),
                "capital" => is_capital,
                "chosen" => chosen.contains(&c),
                "disabled" => barred.map(|r| refusal_text(g, r)),
            }
        })
        .collect();
    let min = d.defines.vassal_min_cities.max(0) as usize;
    let chosen_line = if chosen.len() < min { format!("Cities chosen: {}. Needs at least {min}.", chosen.len()) } else { format!("Cities chosen: {}.", chosen.len()) };
    let ruler = g.player_preview_vassal_leader(v.h).map(|(civ, leader)| {
        format!("Ruler: {}, {}.", d.text.name(&d.leader_heads[leader].base.description), d.text.name(&d.civilizations[civ].short_description_key))
    });
    let refusal = g.player_form_vassal_refusal(v.h, chosen).map(|r| refusal_text(g, r));
    Ok(crate::jobj! {
        "title" => TITLE,
        "cities" => Json::Arr(cities),
        "chosen_line" => chosen_line,
        "ruler" => ruler,
        "effect" => EFFECT,
        "refusal" => refusal,
        "confirm" => confirm_text(chosen.len()),
        "button" => BUTTON,
    })
}

/// JSON for a single vassal waypoint (`kind`: `"none" | "assault" | "defend" | "support" | "raid"`).
fn waypoint_json(g: &Game, wp: ffh_core::vassals::VassalWaypoint) -> Json {
    use ffh_core::vassals::VassalWaypoint as W;
    match wp {
        W::None => crate::jobj! {
            "kind" => "none",
            "target" => Json::Null,
            "label" => "Home defense",
            "x" => Json::Null,
            "y" => Json::Null,
        },
        W::Assault(c) if g.cities.contains(c) => crate::jobj! {
            "kind" => "assault",
            "target" => c.0 as i64,
            "label" => format!("Assault {}", city_name(g, c)),
            "x" => g.cities[c].x,
            "y" => g.cities[c].y,
        },
        W::Defend(c) if g.cities.contains(c) => crate::jobj! {
            "kind" => "defend",
            "target" => c.0 as i64,
            "label" => format!("Defend {}", city_name(g, c)),
            "x" => g.cities[c].x,
            "y" => g.cities[c].y,
        },
        W::Support(a) if g.armies.contains(a) => {
            let xy = g.army_plot(a).map(|q| g.map.xy(q));
            crate::jobj! {
                "kind" => "support",
                "target" => a.0 as i64,
                "label" => format!("Support {}", g.armies[a].name),
                "x" => xy.map(|p| p.0),
                "y" => xy.map(|p| p.1),
            }
        }
        W::Raid(c) if g.cities.contains(c) => crate::jobj! {
            "kind" => "raid",
            "target" => c.0 as i64,
            "label" => format!("Raid {}", city_name(g, c)),
            "x" => g.cities[c].x,
            "y" => g.cities[c].y,
        },
        _ => crate::jobj! {
            "kind" => "none",
            "target" => Json::Null,
            "label" => "Home defense",
            "x" => Json::Null,
            "y" => Json::Null,
        },
    }
}

/// `vassals`: the Vassals screen (docs/VASSALS.md, section 6): bloc summary, one card per living
/// vassal (mandate, military readiness and economic weight, war/raid offense toggles, waypoint,
/// commerce tribute, flowing spare resources/mana), transferable cities, and visible waypoint
/// targets.
pub fn vassals(v: &Viewer) -> Json {
    use ffh_core::army::ArmyDomain;
    use ffh_core::vassals::{format_x100, VassalReadiness};
    use ffh_data::CommerceType;

    let g = v.g;
    let d = g.d;
    let h = v.h;
    let my_team = v.team;
    let vassal_ids = g.player_vassals(h);

    let mut total_field_soldiers = 0i32;
    let mut ready = 0i32;
    let mut unready = 0i32;
    let mut overweight = 0i32;

    let bonus_list = |items: Vec<(ffh_data::BonusType, i32)>| -> Json {
        Json::Arr(
            items
                .into_iter()
                .map(|(b, count)| {
                    crate::jobj! {
                        "bonus" => Json::idx(b),
                        "name" => d.text.name(&d.bonuses[b].base.description),
                        "mana" => g.bonus_is_mana(b),
                        "count" => count,
                    }
                })
                .collect(),
        )
    };

    let mut cards = Vec::new();
    for vp in vassal_ids {
        let vt = g.players[vp].team;
        let mandate = g.teams[vt].vassal_mandate;
        let ms = g.player_vassal_military_status(vp);
        total_field_soldiers += ms.field_soldiers;
        match ms.readiness {
            VassalReadiness::Ready => ready += 1,
            VassalReadiness::Unready => unready += 1,
            VassalReadiness::Overweight => overweight += 1,
        }
        let sent_x100 = g.player_vassal_tribute_total_sent_x100(vp);
        let research = g.player_get_current_research(vp).map(|t| d.text.name(&d.techs[t].base.description).to_string());
        cards.push(crate::jobj! {
            "id" => vp,
            "team" => vt,
            "name" => crate::view::player_name(g, vp),
            "leader" => Json::opt_idx(g.player_get_leader_type(vp)),
            "civ" => Json::opt_idx(g.player_get_civilization_type(vp)),
            "cities" => g.players[vp].cities.len() as i32,
            "mandate" => mandate as u8 as i32,
            "mandate_name" => mandate.name(),
            "tribute_percent" => mandate.tribute_percent(),
            "tribute_x100" => sent_x100,
            "tribute_text" => format_x100(sent_x100),
            "tribute_calc" => g.player_vassal_single_tribute_calc(vp),
            "war_offense" => g.teams[vt].vassal_war_offense,
            "raid_offense" => g.teams[vt].vassal_raid_offense,
            "waypoint" => waypoint_json(g, g.teams[vt].vassal_waypoint),
            "military" => crate::jobj! {
                "field_soldiers" => ms.field_soldiers,
                "target_soldiers" => ms.target_soldiers,
                "readiness" => ms.readiness.key(),
                "readiness_label" => ms.readiness.name(),
                "unit_cost" => ms.unit_cost,
                "gross_commerce" => ms.gross_commerce,
                "research_pct" => ms.research_pct,
                "status_line" => ms.status_line,
                "calc" => ms.calc,
            },
            "resources_sent" => bonus_list(g.player_vassal_resources_sent(vp)),
            "research" => research,
        });
    }

    let total_tribute = g.player_vassal_tribute_total_received_x100(h);
    let tribute_gold = g.player_vassal_tribute_in_x100(h, CommerceType::COMMERCE_GOLD);
    let tribute_research = g.player_vassal_tribute_in_x100(h, CommerceType::COMMERCE_RESEARCH);

    let capital = g.player_get_capital_city(h);
    let transferable_cities: Vec<Json> = g.players[h]
        .cities
        .iter()
        .copied()
        .filter(|&c| Some(c) != capital && g.cities.contains(c) && !g.city_raze_protected(c))
        .map(|c| {
            crate::jobj! {
                "id" => c,
                "name" => city_name(g, c),
                "size" => g.cities[c].population,
            }
        })
        .collect();

    // Visible targets for map waypoints.
    let mut assault_cities = Vec::new();
    let mut raid_cities = Vec::new();
    let mut defend_cities = Vec::new();
    for c in g.cities.ids() {
        let city = &g.cities[c];
        let owner = city.owner;
        let ot = g.players[owner].team;
        if !g.team_same_bloc(my_team, ot) && !v.city_revealed(c) {
            continue;
        }
        let item = || {
            crate::jobj! {
                "id" => c.0 as i64,
                "name" => city_name(g, c),
                "owner_name" => crate::view::player_name(g, owner),
                "x" => city.x,
                "y" => city.y,
            }
        };
        if g.team_same_bloc(my_team, ot) {
            defend_cities.push(item());
        } else if g.team_at_full_war(my_team, ot) || !g.team_in_raid_war(my_team, ot) {
            assault_cities.push(item());
            if g.team_in_raid_war(my_team, ot) || !g.team_is_barbarian(ot) {
                raid_cities.push(item());
            }
        } else {
            raid_cities.push(item());
            assault_cities.push(item());
        }
    }
    let support_armies: Vec<Json> = g.players[h]
        .armies
        .iter()
        .copied()
        .filter(|&a| g.armies.contains(a) && g.armies[a].domain == ArmyDomain::Land && g.armies[a].disband_to.is_none() && !g.army_units(a).is_empty())
        .map(|a| {
            let xy = g.army_plot(a).map(|q| g.map.xy(q));
            crate::jobj! {
                "id" => a.0 as i64,
                "name" => g.armies[a].name.as_str(),
                "units" => g.army_units(a).len() as i32,
                "x" => xy.map(|p| p.0),
                "y" => xy.map(|p| p.1),
            }
        })
        .collect();

    let can_form = g.player_form_vassal_refusal(h, &[]).map(|r| r != FormVassalRefusal::Off && r != FormVassalRefusal::AVassal).unwrap_or(true);

    crate::jobj! {
        "summary" => crate::jobj! {
            "count" => cards.len() as i32,
            "total_field_soldiers" => total_field_soldiers,
            "ready" => ready,
            "unready" => unready,
            "overweight" => overweight,
            "tribute_commerce_x100" => total_tribute,
            "tribute_commerce_text" => format_x100(total_tribute),
            "tribute_gold_x100" => tribute_gold,
            "tribute_gold_text" => format_x100(tribute_gold),
            "tribute_research_x100" => tribute_research,
            "tribute_research_text" => format_x100(tribute_research),
            "tribute_calc" => g.player_vassal_tribute_calc(h),
            "resources_received" => bonus_list(g.player_vassal_resources_received(h)),
        },
        "vassals" => Json::Arr(cards),
        "transferable_cities" => Json::Arr(transferable_cities),
        "waypoint_targets" => crate::jobj! {
            "assault" => Json::Arr(assault_cities),
            "defend" => Json::Arr(defend_cities),
            "support" => Json::Arr(support_armies),
            "raid" => Json::Arr(raid_cities),
        },
        "can_form" => can_form,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every refusal's text, bare, the number from the define.
    #[test]
    fn each_refusal_has_its_text() {
        let d = ffh_data::global();
        let g = Game::new(d, ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 1));
        assert_eq!(d.defines.vassal_min_cities, 3);
        let texts: Vec<String> = [
            FormVassalRefusal::Off,
            FormVassalRefusal::AVassal,
            FormVassalRefusal::TooFew,
            FormVassalRefusal::NoCapital,
            FormVassalRefusal::Capital,
            FormVassalRefusal::Carcosa,
            FormVassalRefusal::Lifeboat,
            FormVassalRefusal::NoLeader,
        ]
        .into_iter()
        .map(|r| refusal_text(&g, r))
        .collect();
        assert_eq!(
            texts,
            [
                "Vassals are switched off in this game.",
                "A vassal cannot form a vassal.",
                "Needs at least 3 cities.",
                "Needs a capital.",
                "The capital cannot be given.",
                "Carcosa cannot be given away.",
                "A civilization that can win only the Demonic victory can take a lifeboat only by conquest.",
                "No leader is free to rule it.",
            ]
        );
        assert_eq!(confirm_text(3), "Form a vassal of 3 cities? This cannot be undone.");
    }
}
