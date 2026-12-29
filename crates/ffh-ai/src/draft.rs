//! Drafting: citizens turned into a unit at once (`Game::city_draft_unit`). Military State allows
//! three drafts a turn, the Bannor have one of their own and more in a Crusade, and a city's perk
//! gives one of its own (docs/SPECIALTIES.md).
//!
//! - **Cities in peril** (`View::peril`), any civilization, the worst first: a defender. A draft
//!   costs citizens and, but for a perk's and a Crusade's, happiness for some turns, so a city
//!   still angry from the last one is not drafted again, and at the full anger (all but the Bannor)
//!   only a city whose garrison the threat overwhelms (`oracle::garrison_endangered`) or that is
//!   besieged is.
//! - **A city perk's draft** costs no happiness: also used at war, or where citizens are idle.
//! - **A Crusade** (the Bannor) also turns idle citizens into soldiers for the field.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::view::View;

/// The turn's drafts (module comment), after the analysis of the turn, before the units move: the
/// drafted unit stands in its city when the armies are ordered.
pub(crate) fn turn(g: &mut Game, v: &View) {
    let p = v.p;
    if v.barbarian {
        return;
    }
    let mut threats = v.peril.clone();
    threats.sort_by_key(|&(_, deficit)| std::cmp::Reverse(deficit));
    for (plot, _) in threats {
        let Some(c) = g.map.plots[plot].plot_city.filter(|&c| g.cities[c].owner == p) else { continue };
        let offer = g.city_draft(c);
        if offer.anger > 0 && (g.cities[c].conscript_anger_timer > 0 || !g.player_has_bannor_draft(p) && !in_need(g, c)) {
            continue;
        }
        let best = offer.choices.iter().filter(|x| x.minimum <= g.cities[c].population)
            .max_by_key(|x| (crate::view::type_defense_power(g.d, x.unit), -x.population));
        if let Some(u) = best.and_then(|x| g.city_draft_unit(c, Some(x.unit))) {
            crate::trace!(g, p, "{}: drafts {} against the threat", g.cities[c].name, g.d.units[g.units[u].unit_type].base.type_);
            g.tel_decision(p, "draft", &g.d.units[g.units[u].unit_type].base.type_, "peril", 0, String::new);
            g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_CITY_DEFENSE);
        }
    }
    perk_drafts(g, v);
    if !g.player_crusade_draft(p) || !v.at_war() {
        return;
    }
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || g.cities[c].drafted {
            continue;
        }
        let idle = g.city_angry_population(c, 0);
        if idle == 0 || crate::finance::state(g, p).support_heavy() {
            continue;
        }
        let offer = g.city_draft(c);
        let best = offer.choices.iter().filter(|x| x.minimum <= g.cities[c].population && x.population <= idle)
            .max_by_key(|x| (crate::view::type_attack_power(g.d, x.unit), -x.population));
        if let Some(x) = best {
            g.city_draft_unit(c, Some(x.unit));
        }
    }
}

/// The drafts of the Citizen Militia perk outside a peril: a soldier for the field at war, or
/// where the city has angry citizens, while the treasury carries the army.
fn perk_drafts(g: &mut Game, v: &View) {
    let p = v.p;
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || !g.city_specialty_draft_ready(c) || crate::finance::state(g, p).support_heavy() {
            continue;
        }
        if !v.at_war() && g.city_angry_population(c, 0) == 0 {
            continue;
        }
        let best = g.city_draft(c).choices.into_iter().filter(|x| x.minimum <= g.cities[c].population)
            .max_by_key(|x| (crate::view::type_attack_power(g.d, x.unit), -x.population));
        if let Some(u) = best.and_then(|x| g.city_draft_unit(c, Some(x.unit))) {
            g.tel_decision(p, "draft", &g.d.units[g.units[u].unit_type].base.type_, "perk", 0, String::new);
        }
    }
}

/// Does city `c` fall without another defender: besieged, or its garrison overwhelmed?
fn in_need(g: &Game, c: CityId) -> bool {
    let (p, plot) = (g.cities[c].owner, g.city_plot(c));
    let (defenders, defense, soldiers) = crate::production::garrison(g, p, plot);
    g.city_siege_counts(c) || crate::oracle::garrison_endangered(defenders, defense, soldiers, crate::production::local_threat(g, p, plot, 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_prioritizes_the_most_threatened_city() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let p = PlayerId(0);
        let a = g.player_init_city(p, 4, 5, true, true);
        let b = g.player_init_city(p, 10, 5, true, true);
        for c in [a, b] {
            g.city_set_population(c, 4);
        }
        let mut v = View::header(&g, p);
        turn(&mut g, &v);
        assert_eq!(g.players[p].conscript_count, 0);
        v.peril = vec![(g.city_plot(a), 1), (g.city_plot(b), 10)];
        turn(&mut g, &v);
        assert_eq!(g.cities[a].population, 4);
        assert_eq!(g.cities[b].population, 3);
        assert_eq!(g.players[p].conscript_count, 1);
        let u = *g.players[p].units.last().unwrap();
        assert_eq!(g.units[u].ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE));
    }

    #[test]
    fn sustained_pressure_does_not_stack_draft_anger() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        g.city_set_population(c, 5);
        let mut v = View::header(&g, p);
        v.peril = vec![(g.city_plot(c), 10)];
        g.city_change_conscript_anger_timer(c, 2);
        assert!(g.city_can_conscript(c));
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 5);
        g.city_change_conscript_anger_timer(c, -2);
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 4);
    }

    /// Under Military State any civilization drafts, for a city whose garrison is overwhelmed only.
    #[test]
    fn military_state_drafts_for_a_city_about_to_fall() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        g.city_set_population(c, 8);
        crate::testkit::remove_guards(&mut g);
        let mut v = View::header(&g, p);
        v.peril = vec![(g.city_plot(c), 10)];
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 8, "no draft without the civic");
        let civic = g.d.t::<CivicType>("CIVIC_MILITARY_STATE");
        g.player_set_civics(p, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
        for _ in 0..3 {
            g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 8, "the garrison is not overwhelmed");
        for u in g.players[p].units.clone() {
            g.unit_kill(u, false, None);
        }
        turn(&mut g, &v);
        assert!(g.cities[c].population < 8);
        let u = *g.players[p].units.last().unwrap();
        assert_eq!(g.units[u].ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE));
    }

    #[test]
    fn crusade_uses_idle_citizens_for_offense() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        g.city_set_population(c, 4);
        let crusade = g.d.t::<CivicType>("CIVIC_CRUSADE");
        g.player_set_civics(p, g.d.civics[crusade].civic_option_type.unwrap(), Some(crusade));
        let mut v = View::header(&g, p);
        v.civ_enemies = vec![g.players[PlayerId(1)].team];
        g.city_change_extra_happiness(c, 20);
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 4);
        g.city_change_extra_happiness(c, -40);
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 3);
        assert_eq!(g.cities[c].conscript_anger_timer, 0);
    }

    /// A Citizen Militia's draft is used at war without a peril, not in a quiet peace.
    #[test]
    fn a_perks_draft_is_used_at_war() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        g.city_set_population(c, 5);
        g.city_change_extra_happiness(c, 20);
        g.cities[c].specialty = Some(ffh_core::city::specialties::DRAFT);
        // A Warrior is worth less than the citizen it takes; a soldier of the next tier more.
        let worth = |g: &Game| crate::specialty::value(g, c, ffh_core::city::specialties::DRAFT, None, None);
        assert_eq!(worth(&g), 0);
        let mut armed = Game::load(g.d, &g.save()).unwrap();
        armed.team_set_has_tech(armed.players[p].team, g.d.t("TECH_ARCHERY"), true, Some(p), false, false);
        armed.team_set_has_tech(armed.players[p].team, g.d.t("TECH_BRONZE_WORKING"), true, Some(p), false, false);
        for b in ["BUILDING_TRAINING_YARD", "BUILDING_ARCHERY_RANGE"] {
            armed.city_set_num_real_building(c, g.d.t(b), 1);
        }
        assert!(worth(&armed) > 0);
        let mut v = View::header(&g, p);
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 5);
        v.civ_enemies = vec![g.players[PlayerId(1)].team];
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 4);
        turn(&mut g, &v);
        assert_eq!(g.cities[c].population, 4, "one in its turns");
    }
}
