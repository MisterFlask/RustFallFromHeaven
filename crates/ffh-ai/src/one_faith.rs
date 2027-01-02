//! One faith (Theocracy, `CivicInfo::one_faith_yield_modifier`): a city where the state religion is
//! the only religion gives more. The AI makes its cities so ([`production`]). Missionaries bring the
//! state religion (`units::missionary`), from a city with its Temple, and a priest removes the others
//! with Inquisition, which the civic lets him cast: one priest for it at a time.

use crate::production::{best_missionary, best_unit, cities_to_convert, missionaries_of, Choice, Role};
use crate::units::{alive, first_with_a_way, move_to, skip};
use crate::view::View;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// The turns an inquisitor travels at most to a city.
const INQUISITOR_TURNS: i32 = 25;
/// The turns a city spends at most on a missionary or a Temple for them.
const MAX_TURNS: i32 = 10;

/// The sum of the civics' one-faith modifiers of player `p`, by yield; none without a state religion.
fn modifiers(g: &Game, p: PlayerId) -> [i32; YieldType::NUM] {
    let mut out = [0; YieldType::NUM];
    if g.player_get_state_religion(p).is_some() {
        for &c in g.players[p].civics.iter().flatten() {
            for (o, n) in out.iter_mut().zip(g.d.civics[c].one_faith_yield_modifier) {
                *o += n;
            }
        }
    }
    out
}

/// Whether one faith pays player `p` now.
pub(crate) fn pays(g: &Game, p: PlayerId) -> bool {
    modifiers(g, p) != [0; YieldType::NUM]
}

/// The percent of the one-faith bonus city `c` stands for with state religion `r`: all of it where
/// `r` is alone, half where a missionary or an inquisitor may make it so, none where it never will be.
pub(crate) fn share(g: &Game, c: CityId, r: ReligionType) -> i32 {
    let city = &g.cities[c];
    if city.has_religion[r] && g.city_religion_count(c) == 1 {
        100
    } else if city.outpost || g.player_cities_drop_religion(city.owner, r) || !can_purge(g, c, r) {
        0
    } else {
        50
    }
}

/// Whether an inquisition leaves city `c` no religion but `r`, at no wonder's cost: no other religion
/// has its holy city there, and no world wonder of another stands there.
fn can_purge(g: &Game, c: CityId, r: ReligionType) -> bool {
    let d = g.d;
    let others = |o: ReligionType| o != r && g.cities[c].has_religion[o];
    !d.religions.keys().any(|o| others(o) && g.city_is_holy_city(c, o))
        && !d.buildings.keys().any(|b| {
            let info = &d.buildings[b];
            info.prereq_religion.is_some_and(others) && g.city_num_building(c, b) > 0 && info.building_class_type.is_some_and(|k| ffh_core::utils::is_limited_wonder_class(d, k))
        })
}

/// What one faith would give city `c` of a player it pays, in `production::building_value` points.
pub(crate) fn city_points(g: &Game, c: CityId) -> i32 {
    let m = modifiers(g, g.cities[c].owner);
    (0..YieldType::NUM).map(|i| m[i] * g.cities[c].base_yield_rate[i] * crate::valuation::BUILDING_YIELD_WEIGHTS[i] / 10).sum()
}

/// The cities of player `p` with a religion for an inquisitor to remove, while one faith pays it.
fn to_purge(g: &Game, p: PlayerId) -> Vec<CityId> {
    let Some(r) = g.player_get_state_religion(p).filter(|_| pays(g, p)) else { return Vec::new() };
    let mixed = |&c: &CityId| !g.cities[c].outpost && g.city_religion_count(c) > i32::from(g.cities[c].has_religion[r]) && can_purge(g, c, r);
    g.players[p].cities.iter().copied().filter(mixed).collect()
}

/// What city `c` makes for one faith while it pays: a missionary for a city it may bring to it, one
/// and one more for every three such cities; a Temple, where missionaries are trained, in the city
/// that reaches the most cities no Temple serves; a priest for the inquisitions. Units only while the
/// empire affords them.
pub(crate) fn production(g: &Game, c: CityId) -> Option<(Choice, &'static str)> {
    let p = g.cities[c].owner;
    let r = g.player_get_state_religion(p).filter(|_| pays(g, p))?;
    let afford = crate::economy::can_afford_unit(g, p, true, crate::production::war_footing(g, p)) && !crate::production::financial_trouble(g, p);
    let reached = |from: CityId| cities_to_convert(g, from, r).into_iter().filter(|&o| share(g, o, r) > 0);
    if let Some(u) = best_missionary(g, c, r) {
        let cities = reached(c).count() as i32;
        if afford && cities > 0 && missionaries_of(g, p, r) <= cities / 3 && g.city_production_turns_left_unit(c, u, 0) <= MAX_TURNS {
            return Some((Choice::Train(u, UnitAIType::UNITAI_MISSIONARY), "one_faith_missionary"));
        }
    } else if let Some(b) = temple(g, r).filter(|&b| g.city_can_construct(c, b, false, false, false) && g.city_production_turns_left_building(c, b, 0) <= MAX_TURNS) {
        let served = |o: CityId| g.cities[o].has_religion[r] && (g.city_num_building(o, b) > 0 || o != c && g.city_production_building(o) == Some(b));
        let mut unserved: Vec<CityId> = reached(c).collect();
        for &o in g.players[p].cities.iter().filter(|&&o| served(o)) {
            let there = cities_to_convert(g, o, r);
            unserved.retain(|t| !there.contains(t));
        }
        // (Another city that reaches as many and is faster makes it instead.)
        let rank = |o: CityId| (unserved.iter().filter(|&&t| cities_to_convert(g, o, r).contains(&t)).count(), g.city_yield_rate(o, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(o));
        let better = |&o: &CityId| o != c && g.city_can_construct(o, b, false, false, false) && rank(o) > rank(c);
        if !unserved.is_empty() && !g.players[p].cities.iter().any(better) {
            return Some((Choice::Construct(b), "one_faith_temple"));
        }
    }
    if afford && wants_priest(g, p) {
        return best_unit(g, c, Role::Priest).map(|u| (Choice::Train(u, UnitAIType::UNITAI_MEDIC), "inquisitor"));
    }
    None
}

/// The building a missionary of religion `r` is trained with: its Temple.
fn temple(g: &Game, r: ReligionType) -> Option<BuildingType> {
    let info = |u: UnitType| &g.d.units[u];
    g.d.units.keys().filter(|&u| info(u).unit_ai_type[UnitAIType::UNITAI_MISSIONARY] && info(u).religion_spreads[r] > 0).find_map(|u| info(u).prereq_building)
}

/// Whether player `p` wants a priest for its inquisitions: it has a city to purge, and no priest of
/// its own, alive or in training.
pub(crate) fn wants_priest(g: &Game, p: PlayerId) -> bool {
    g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_MEDIC] == 0 && !g.players[p].units.iter().any(|&u| g.unit_is_priest(u)) && !to_purge(g, p).is_empty()
}

/// The priest of player `p` who holds its inquisitions: the one casting, else the first.
fn inquisitor_of(g: &Game, p: PlayerId, spell: SpellType) -> Option<UnitId> {
    let priests = || g.players[p].units.iter().copied().filter(|&u| g.unit_casts_by_civic(u, spell) && g.units[u].ai_type == Some(UnitAIType::UNITAI_MEDIC));
    priests().find(|&u| g.units[u].delayed_spell == Some(spell)).or_else(|| priests().min())
}

/// Priest `u` of group `grp`, if he is the inquisitor: to the largest city to purge, by the turns to
/// it, and the inquisition there. `false`: he has nothing to do.
pub(crate) fn inquisitor(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let Some(spell) = g.d.ty::<SpellType>("SPELL_INQUISITION") else { return false };
    if !pays(g, p) || inquisitor_of(g, p, spell) != Some(u) {
        return false;
    }
    if g.units[u].delayed_spell.is_none() {
        let cities = to_purge(g, p);
        if cities.is_empty() {
            return false;
        }
        let reach = v.flood.run(g, u, INQUISITOR_TURNS, false);
        let mut found: Vec<(i32, PlotIdx)> = cities
            .into_iter()
            .filter_map(|c| {
                let q = g.city_plot(c);
                let turns = reach.iter().find(|r| r.plot == q)?.turns;
                Some((g.cities[c].population * 10 - turns * 5, q))
            })
            .collect();
        found.sort_by_key(|&(score, q)| (std::cmp::Reverse(score), q));
        let Some((q, _, flags)) = first_with_a_way(g, grp, found.into_iter().map(|(_, q)| (q, ())).collect()) else { return false };
        if q != g.unit_plot(u) {
            move_to(g, grp, q, flags);
        }
        if alive(g, grp) && g.units.contains(u) && g.unit_plot(u) == q && g.unit_can_cast(u, spell, false) {
            let value = g.map.plots[q].plot_city.map_or(0, |c| city_points(g, c));
            crate::magic::cast(g, u, spell, "one_faith", value);
        }
    }
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const US: PlayerId = PlayerId(0);

    /// The Bannor with three cities, of the Order: the first has it, the second the Veil beside it,
    /// the third none.
    fn empire(theocracy: bool) -> (Game, [CityId; 3], ReligionType) {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let (order, veil) = (d.t::<ReligionType>("RELIGION_THE_ORDER"), d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
        let cities = [(4, 5), (9, 5), (14, 5)].map(|(x, y)| g.player_init_city(US, x, y, true, true));
        g.city_set_has_religion(cities[0], order, true, false, false);
        g.city_set_has_religion(cities[1], order, true, false, false);
        g.city_set_has_religion(cities[1], veil, true, false, false);
        g.set_holy_city(veil, None, false);
        g.player_set_civics(US, d.t("CIVICOPTION_CULTURAL_VALUES"), Some(d.t("CIVIC_RELIGION")));
        g.player_set_last_state_religion(US, Some(order));
        if theocracy {
            g.player_set_civics(US, d.t("CIVICOPTION_GOVERNMENT"), Some(d.t("CIVIC_THEOCRACY")));
        }
        g.players[US].turn_active = true;
        (g, cities, order)
    }

    #[test]
    fn a_city_stands_for_its_share_of_the_bonus() {
        let (mut g, cities, order) = empire(true);
        assert_eq!(cities.map(|c| share(&g, c, order)), [100, 50, 50]);
        assert_eq!(to_purge(&g, US), vec![cities[1]]);
        g.set_holy_city(g.d.t("RELIGION_THE_ASHEN_VEIL"), Some(cities[1]), false);
        assert_eq!(share(&g, cities[1], order), 0, "the holy city of another religion");
        assert!(to_purge(&g, US).is_empty());
    }

    /// The city with the state religion makes a Temple, then a missionary, then the inquisitor.
    #[test]
    fn a_temple_comes_first_then_missionaries() {
        for theocracy in [true, false] {
            let (mut g, cities, order) = empire(theocracy);
            let d = g.d;
            let team = g.players[US].team;
            for t in d.techs.keys() {
                if d.techs[t].research_cost > 0 {
                    g.teams[team].has_tech[t] = true;
                }
            }
            g.city_change_population(cities[0], 9);
            g.cities[cities[0]].base_yield_rate[YieldType::YIELD_PRODUCTION.idx()] = 40;
            let temple = d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_ORDER");
            let first = production(&g, cities[0]).map(|(_, why)| why);
            assert_eq!(first, theocracy.then_some("one_faith_temple"));
            assert_eq!(production(&g, cities[2]), None, "it has no religion");
            g.city_set_num_real_building(cities[0], temple, 1);
            assert_eq!(production(&g, cities[0]).map(|(_, why)| why), theocracy.then_some("one_faith_missionary"));
            g.city_set_has_religion(cities[2], order, true, false, false);
            assert_eq!(production(&g, cities[0]).map(|(_, why)| why), theocracy.then_some("inquisitor"));
        }
    }

    /// A priest walks to the city with two religions and purges it, under Theocracy only.
    #[test]
    fn a_priest_purges_for_theocracy() {
        for theocracy in [true, false] {
            let (mut g, cities, order) = empire(theocracy);
            assert_eq!(wants_priest(&g, US), theocracy);
            let priest = g.player_init_unit(US, g.d.t("UNIT_PRIEST_OF_THE_ORDER"), 4, 5, Some(UnitAIType::UNITAI_MEDIC), None);
            assert!(!wants_priest(&g, US), "one is enough");
            for _ in 0..20 {
                let grp = g.units[priest].group.unwrap();
                let mut v = View::new(&g, US);
                assert_eq!(inquisitor(&mut g, &mut v, grp, priest), theocracy && !to_purge(&g, US).is_empty() || g.units[priest].delayed_spell.is_some());
                g.unit_do_turn(priest);
                let grp = g.units[priest].group.unwrap();
                g.groups[grp].mission_queue.clear();
            }
            assert_eq!(g.city_religion_count(cities[1]), if theocracy { 1 } else { 2 });
            assert!(g.cities[cities[1]].has_religion[order]);
        }
    }
}
