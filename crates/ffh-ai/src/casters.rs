//! The caster corps (round 7a; More Naval AI's adept roles, `CvUnitAI::AI_update` and
//! `CvCityAI::AI_chooseProduction`) and Govannon's Teach Spellcasting.
//!
//! **Roles.** Each caster of ours (an adept or better, not a hero: `mana::is_caster`) has a role,
//! kept in its unit AI type, so it survives saves and needs no state of its own:
//! - `UNITAI_TERRAFORMER`: one, while a caster knows a terraforming spell (Spring, Scorch,
//!   Vitalize) and our worked land has plots it would improve (`magic::terraform_target`);
//! - `UNITAI_MAGE`: city mages, one for every four cities (every city, for the Amurites, whose casters
//!   give their city research), each in a city of its own (the most
//!   threatened first, then the capital, then the largest), where its city spells, blessings on the
//!   garrison and damage on attackers are cast at the end of the turn;
//! - `UNITAI_WARWIZARD`: the rest, with the stacks of our operation (`magic::caster_target`).
//! A caster keeps a role while it has work; a vacant terraformer role takes the first caster that
//! can do it. More Naval AI keeps a mage in every city; an expert's corps is smaller and goes where
//! the spells pay: the economy first (terraforming, city spells), the army when there is a war to
//! fight. The node builder (`UNITAI_MANA_UPGRADE`) went with the node builds (2026-11-29: no unit
//! builds a node); a caster that still carries that AI type is given a role as any other.
//!
//! **Training** ([`production`]): while our mana gives a fresh caster a spell worth having
//! (`magic::sphere_value`), the corps is a city mage for every four cities, and at war or
//! preparing one a war wizard and one more for every ten attackers, five at most; the Mage Guild
//! that trains adepts in a productive city when no city of ours can ([`caster_building`]). Three
//! earlier attempts at training casters for their fight spells lost wins (docs/AI_LOG.md,
//! "Spellcasting", "Casters through a Mage Guild"): they came late, cast buffs and paid only in
//! fights this AI rarely fought. This corps pays its way in the economy first.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::units::{alive, first_with_a_way, move_to, skip};
use crate::view::View;

/// The building city `c` needs to train its civilization's casters (the Mage Guild for adepts),
/// when no city of ours has it or is to build it (`production::building_class_under_way`): in a
/// productive city of ours (half the production or more of our best city whose civilization has the
/// building) that can build it.
pub fn caster_building(g: &Game, c: CityId) -> Option<BuildingType> {
    let d = g.d;
    let p = g.cities[c].owner;
    let civ = g.city_civilization_type(c);
    let pl = &g.players[p];
    let mut needed: Option<BuildingType> = None;
    for cl in d.unit_classes.keys() {
        let Some(t) = d.civ_unit(civ, cl) else { continue };
        let info = &d.units[t];
        if !crate::mana::is_arcane(d, t) || info.production_cost <= 0 || info.min_level > 0 || info.default_unit_ai_type != Some(UnitAIType::UNITAI_MAGE) {
            continue;
        }
        if !g.player_offers_unit(p, t) || !g.player_can_train(p, t, false, false, false) {
            continue;
        }
        let Some(b) = crate::production::unit_building(d, civ, info) else {
            // A caster no building gates (the Clan's and the Doviello's Shamans): nothing to build.
            return None;
        };
        needed = Some(b);
        break;
    }
    let b = needed?;
    let bc = d.buildings[b].building_class_type?;
    if pl.cities.iter().any(|&o| g.city_is_has_building_class(o, bc)) || crate::production::building_class_under_way(g, c, bc) {
        return None;
    }
    // A productive city: at least half our best city's production (the best one may be busy).
    let best = pl.cities.iter().filter(|&&o| d.civ_building(g.city_civilization_type(o), bc).is_some()).map(|&o| g.city_yield_rate(o, YieldType::YIELD_PRODUCTION)).max()?;
    (g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) * 2 >= best && g.city_can_construct(c, b, false, false, false)).then_some(b)
}

/// City mages wanted: one for every four cities; one in every city where casters study
/// (`caster_research`, the Amurites).
fn mage_quota(g: &Game, p: PlayerId) -> i32 {
    let cities = g.players[p].cities.len() as i32;
    if casters_study(g, p) { cities } else { cities / 4 }
}

/// Do `p`'s casters give their city research (`Game::city_caster_research`)?
pub fn casters_study(g: &Game, p: PlayerId) -> bool {
    g.player_get_civilization_type(p).is_some_and(|c| g.d.civilizations[c].caster_research != 0)
}

/// The corps' size at most (city mages and war wizards; the terraformer is a caster with work of
/// its own).
const MAX_CORPS: i32 = 5;

fn count_role(g: &Game, p: PlayerId, role: UnitAIType, except: UnitId) -> i32 {
    g.players[p].units.iter().filter(|&&o| o != except && g.units[o].ai_type == Some(role) && crate::mana::is_caster(g, o)).count() as i32
}

/// The role caster `u` takes this turn (see the module doc).
fn role_for(g: &Game, p: PlayerId, u: UnitId) -> UnitAIType {
    const TERRAFORM: UnitAIType = UnitAIType::UNITAI_TERRAFORMER;
    let cur = g.units[u].ai_type;
    let terraform = || !crate::magic::terraform_work(g, p, u).is_empty();
    if cur == Some(TERRAFORM) && terraform() {
        return TERRAFORM;
    }
    if count_role(g, p, TERRAFORM, u) == 0 && terraform() {
        return TERRAFORM;
    }
    if count_role(g, p, UnitAIType::UNITAI_MAGE, u) < mage_quota(g, p) {
        return UnitAIType::UNITAI_MAGE;
    }
    UnitAIType::UNITAI_WARWIZARD
}

/// Orders for caster `u` by its role. False: the generic caster logic decides (`units::caster`).
pub fn play(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    if !crate::mana::is_caster(g, u) {
        return false;
    }
    let role = role_for(g, p, u);
    if g.units[u].ai_type != Some(role) {
        crate::trace!(g, p, "caster {} {:?}: role {:?} -> {}", g.d.units[g.units[u].unit_type].base.type_, u, g.units[u].ai_type.map(|a| UnitAIType::NAMES[a.idx()]), UnitAIType::NAMES[role.idx()]);
        g.tel_decision(p, "caster_role", UnitAIType::NAMES.get(role.idx()).copied().unwrap_or("?"), "role", 0, String::new);
        g.unit_ai_set_unit_ai_type(u, role);
    }
    match role {
        UnitAIType::UNITAI_TERRAFORMER => {
            let Some((q, flags)) = crate::magic::terraform_target(g, v, u) else { return false };
            go(g, grp, u, q, flags, "terraform");
            true
        }
        UnitAIType::UNITAI_MAGE => city_mage(g, v, grp, u),
        _ => false,
    }
}

/// Caster `u` goes to `q` by the way `flags` name (`units::first_with_a_way`).
fn go(g: &mut Game, grp: GroupId, u: UnitId, q: PlotIdx, flags: i32, why: &str) {
    let p = g.units[u].owner;
    crate::trace!(g, p, "caster {} at {:?} -> {:?} ({})", g.d.units[g.units[u].unit_type].base.type_, g.map.xy(g.unit_plot(u)), g.map.xy(q), why);
    if q != g.unit_plot(u) {
        move_to(g, grp, q, flags);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
}

/// A city mage guards a city of its own: where it stands if no other city mage of ours is there,
/// else the city without one that is most threatened, then the capital, then the largest, for the
/// turns it takes (within 10), that it has a way to.
///
/// Tried, not kept (`MAGE_FRONT`, docs/AI_LOG.md, "Magic civilizations"): a mage with a spell that
/// hurts left a quiet city for a threatened one without a mage within six turns. The cities it
/// went to were the ones that fell, and the casters fell with them.
fn city_mage(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let here = g.unit_plot(u);
    let other_mage = |q: PlotIdx| g.map.plots[q].units.iter().any(|&o| o != u && g.units[o].owner == p && g.units[o].ai_type == Some(UnitAIType::UNITAI_MAGE) && crate::mana::is_caster(g, o));
    if g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) && !other_mage(here) && !v.is_claimed(here) {
        v.claimed.push(here);
        go(g, grp, u, here, 0, "city mage");
        return true;
    }
    let reach = v.flood.run(g, u, 10, false);
    let mut found: Vec<(i64, PlotIdx)> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        if other_mage(cp) || v.is_claimed(cp) {
            continue;
        }
        let Some(turns) = reach.iter().find(|r| r.plot == cp).map(|r| r.turns) else { continue };
        let score = city_worth(g, v, c) * 10 / (turns as i64 + 2);
        found.push((score, cp));
    }
    found.sort_by_key(|&(score, q)| (std::cmp::Reverse(score), q));
    let Some((q, _, flags)) = first_with_a_way(g, grp, found.into_iter().map(|(_, q)| (q, ())).collect()) else { return false };
    v.claimed.push(q);
    go(g, grp, u, q, flags, "city mage");
    true
}

/// The city a caster or healer of ours with no other work watches: scored as a city mage's
/// ([`city_mage`]), but a city may have several, each worth less for the square of those there or on
/// their way (`View::watch`), so that they spread. The turns of the way, and twice the score for a
/// city where it is the only one, hold it there until another city wants it clearly more. (Each went
/// to the one most threatened city: a dozen priests walked to and fro between two cities as the danger
/// moved.)
pub fn watch_city(g: &Game, v: &mut View, grp: GroupId, u: UnitId) -> Option<CityId> {
    let p = v.p;
    let here = g.unit_plot(u);
    let reach = v.flood.run(g, u, 15, false);
    let mut found: Vec<(i64, PlotIdx)> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        let Some(turns) = reach.iter().find(|r| r.plot == cp).map(|r| r.turns) else { continue };
        let coming = v.watch.iter().filter(|&&(o, q)| o != u && q == cp).count();
        let there = g.map.plots[cp].units.iter().filter(|&&o| o != u && g.units[o].owner == p && crate::magic::spared_caster(g, o) && !v.watch.iter().any(|w| w.0 == o)).count();
        let share = 1 + (coming + there) as i64;
        let stays = if cp == here && share == 1 { 2 } else { 1 };
        found.push((city_worth(g, v, c) * stays * 100 / (turns as i64 + 2) / (share * share), cp));
    }
    found.sort_by_key(|&(score, q)| (std::cmp::Reverse(score), q));
    let (q, _, _) = first_with_a_way(g, grp, found.into_iter().map(|(_, q)| (q, ())).collect())?;
    v.watch.retain(|&(o, _)| o != u);
    v.watch.push((u, q));
    g.map.plots[q].plot_city
}

/// What a caster in our city `c` is worth there: by the threat to it and its size, twice for the
/// capital.
fn city_worth(g: &Game, v: &View, c: CityId) -> i64 {
    let cp = g.city_plot(c);
    let threat = v.danger_at(cp).min(5000) as i64 / 100 + v.peril.iter().filter(|&&(q, _)| q == cp).count() as i64 * 20;
    (10 + threat) * (g.cities[c].population as i64 + 5) * if g.city_is_capital(c) { 2 } else { 1 }
}

/// A fresh caster is worth training for our mana: a sphere we have opens a spell worth at least
/// this (`magic::sphere_value`; Haste, a stack blessing that lasts one turn, is about 50).
pub const MIN_SPHERE_VALUE: i32 = 60;

/// The best first-level sphere a fresh caster of ours could take with the mana we have.
pub fn best_sphere(g: &Game, p: PlayerId) -> i32 {
    let d = g.d;
    d.promotions
        .keys()
        .filter(|&pr| d.promotions[pr].bonus_prereq.is_some_and(|b| crate::mana::is_mana(d, b) && g.player_has_bonus(p, b)))
        .map(|pr| crate::magic::sphere_value(g, p, pr))
        .max()
        .unwrap_or(0)
}

/// The least cities of an empire that keeps a corps.
const MIN_CITIES: usize = 3;

/// The casters wanted for the wars: `at_war` at war or preparing one, `attackers` our field army.
fn war_wizards(at_war: bool, attackers: i32) -> i32 {
    if at_war { 1 + attackers / 10 } else { 0 }
}

/// Our casters, alive and in training.
fn corps(g: &Game, p: PlayerId) -> i32 {
    let pl = &g.players[p];
    let training: i32 = [UnitAIType::UNITAI_MAGE, UnitAIType::UNITAI_WARWIZARD, UnitAIType::UNITAI_TERRAFORMER]
        .iter()
        .map(|&a| pl.ai_num_train_ai_units[a])
        .sum();
    pl.units.iter().filter(|&&u| crate::mana::is_caster(g, u)).count() as i32 + training
}

/// Whether the corps wants one more caster: an empire of [`MIN_CITIES`] or more, fewer casters than
/// its city mages and war wizards (at most [`MAX_CORPS`]), and mana worth casting with.
fn short(g: &Game, p: PlayerId, at_war: bool, attackers: i32) -> bool {
    g.players[p].cities.len() >= MIN_CITIES
        && corps(g, p) < (mage_quota(g, p) + war_wizards(at_war, attackers)).min(MAX_CORPS)
        && best_sphere(g, p) >= MIN_SPHERE_VALUE
}

/// Whether a governor of `p` builds the Mage Guild its casters need ([`caster_building`]): the guild
/// is worth nothing but the casters it opens, so an AI's only while it wants one. That is while its
/// corps is short ([`short`]), or at any size for a magic leader (`traits::mage_army`) and the
/// civilizations with casters of their own (`civs::keeps_casters`). A human's always.
pub fn wants_guild(g: &Game, p: PlayerId) -> bool {
    g.players[p].human
        || crate::traits::mage_army(g, p)
        || crate::civs::keeps_casters(g, p)
        || short(g, p, crate::production::war_footing(g, p), crate::production::field_army(g, p))
}

/// Production: a caster for the corps while it is short (see the module doc), in a
/// city that can train one, or the Mage Guild where none can. `at_war`: at war or preparing one;
/// `attackers`: our field army.
pub fn production(g: &Game, c: CityId, at_war: bool, attackers: i32) -> Option<crate::production::Choice> {
    use crate::production::Choice;
    let p = g.cities[c].owner;
    if !short(g, p, at_war, attackers) {
        return None;
    }
    let (quota, war, have) = (mage_quota(g, p), war_wizards(at_war, attackers), corps(g, p));
    let pl = &g.players[p];
    if let Some(u) = crate::production::best_unit(g, c, crate::production::Role::Mage).filter(|&u| crate::mana::is_arcane(g.d, u)) {
        let mages = pl.units.iter().filter(|&&o| g.units[o].ai_type == Some(UnitAIType::UNITAI_MAGE) && crate::mana::is_caster(g, o)).count() as i32
            + pl.ai_num_train_ai_units[UnitAIType::UNITAI_MAGE];
        let role = if mages < quota { UnitAIType::UNITAI_MAGE } else { UnitAIType::UNITAI_WARWIZARD };
        crate::trace!(g, p, "{}: a caster for the corps ({}; {} of {} + {})", g.cities[c].name, UnitAIType::NAMES[role.idx()], have, quota, war);
        return Some(Choice::Train(u, role));
    }
    caster_building(g, c).map(Choice::Construct)
}

// ----------------------------------------------------------------------------
// Govannon
// ----------------------------------------------------------------------------

/// Teach Spellcasting is worth a walk from this much (`magic::teach_value`, `promotion_value`'s
/// scale: Combat I is about 40).
const MIN_TEACH: i32 = 40;

/// Govannon (More Naval AI's `AI_Govannonmove`): Teach Spellcasting gives every
/// unit of ours on his plot his first-level spheres and Channeling I, so he casts it where it
/// teaches most -- here if that is worth it, else at the stack or city of ours worth most for the
/// turns it takes him (within 10, on our land, no enemy in sight there), that he has a way to. FfH's own value for the
/// spell is 0 (all its effect is Python), so no AI ever cast it. False when there is nothing worth
/// teaching: he fights as the hero he is.
pub fn govannon(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    static TEACH: std::sync::OnceLock<Option<(SpellType, UnitClassType)>> = std::sync::OnceLock::new();
    let d = g.d;
    let p = v.p;
    let Some((teach, class)) = *TEACH.get_or_init(|| d.ty::<SpellType>("SPELL_TEACH_SPELLCASTING").and_then(|s| d.spells[s].unit_class_prereq.map(|cl| (s, cl)))) else {
        return false;
    };
    if class != g.unit_get_unit_class_type(u) {
        return false;
    }
    let here = g.unit_plot(u);
    let value_here = crate::magic::teach_value(g, u, here);
    if value_here >= MIN_TEACH && g.unit_can_cast(u, teach, false) {
        crate::magic::cast(g, u, teach, "teach", value_here);
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return true;
    }
    let reach = v.flood.run(g, u, 10, false);
    let mut found: Vec<(i32, PlotIdx, i32)> = Vec::new();
    for &o in &g.players[p].groups {
        let Some(h) = g.group_get_head_unit(o) else { continue };
        let q = g.unit_plot(h);
        if q == here || found.iter().any(|&(_, o, _)| o == q) || g.map.plots[q].owner != Some(p) || g.plot_is_visible_enemy_unit(q, p) {
            continue;
        }
        let Some(turns) = reach.iter().find(|r| r.plot == q).map(|r| r.turns) else { continue };
        let value = crate::magic::teach_value(g, u, q);
        if value < MIN_TEACH {
            continue;
        }
        let score = value * 10 / (turns + 2);
        found.push((score, q, value));
    }
    found.sort_by_key(|&(score, q, _)| (std::cmp::Reverse(score), q));
    // (Asked for the stack he stands with, before he leaves it: with no way he stays in it.)
    let Some((q, value, flags)) = first_with_a_way(g, grp, found.into_iter().map(|(_, q, value)| (q, value)).collect()) else { return false };
    // Alone: the stack he stands with does not walk with him.
    let grp = if g.groups[grp].units.len() > 1 {
        g.unit_join_group(u, None, true);
        match g.units[u].group {
            Some(n) => n,
            None => return true,
        }
    } else {
        grp
    };
    crate::trace!(g, p, "Govannon {:?} -> {:?} to teach (value {})", g.map.xy(here), g.map.xy(q), value);
    move_to(g, grp, q, flags);
    if g.units.contains(u) && g.unit_plot(u) == q && g.unit_can_cast(u, teach, false) {
        let value = crate::magic::teach_value(g, u, q);
        if value >= MIN_TEACH {
            crate::magic::cast(g, u, teach, "teach", value);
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

    /// Two idle priests watch a city each, and a small change of the danger moves neither.
    #[test]
    fn idle_priests_spread_over_the_cities() {
        let us = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        // (Not the capital, which counts twice: it is out of the priests' way in the corner.)
        g.player_init_city(us, 16, 7, true, true);
        let [a, b] = [4, 8].map(|x| g.player_init_city(us, x, 4, true, true));
        for c in [a, b] {
            g.city_set_population(c, 5);
        }
        let (pa, pb) = (g.city_plot(a), g.city_plot(b));
        let priest = g.d.t::<UnitType>("UNIT_PRIEST_OF_THE_EMPYREAN");
        let units = [4, 4].map(|x| g.player_init_unit(us, priest, x, 4, Some(UnitAIType::UNITAI_MEDIC), None));
        let mut v = View::new(&g, us);
        v.danger = vec![0; g.map.num_plots()];
        let goals = |g: &Game, v: &mut View, danger: [i32; 2]| {
            v.watch.clear();
            (v.danger[pa.idx()], v.danger[pb.idx()]) = (danger[0], danger[1]);
            units.map(|u| watch_city(g, v, g.units[u].group.unwrap(), u).unwrap())
        };
        let first = goals(&g, &mut v, [1000, 1000]);
        assert!(first == [a, b] || first == [b, a], "one each");
        g.unit_set_xy(units[1], 8, 4, false);
        assert_eq!(goals(&g, &mut v, [1000, 1000]), [a, b]);
        assert_eq!(goals(&g, &mut v, [900, 1100]), [a, b]);
        assert_eq!(goals(&g, &mut v, [1100, 900]), [a, b]);
    }

    /// A city mage crosses a neighbour's land under open borders to the city that wants one; with no
    /// way there it claims no city and has the generic caster's orders.
    #[test]
    fn a_city_mage_goes_where_it_has_a_way() {
        let us = PlayerId(0);
        for open in [true, false] {
            let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            g.player_init_city(us, 4, 5, true, true);
            let far = g.player_init_city(us, 12, 5, true, true);
            crate::testkit::foreign_strip(&mut g, us, PlayerId(1), 8, open);
            g.players[us].turn_active = true;
            let adept = g.d.t::<UnitType>("UNIT_ADEPT");
            // The first city has its mage.
            let [_, u] = [4, 6].map(|x| g.player_init_unit(us, adept, x, 5, Some(UnitAIType::UNITAI_MAGE), None));
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, us);
            assert_eq!(city_mage(&mut g, &mut v, grp, u), open, "open borders: {open}");
            assert_eq!(v.is_claimed(g.city_plot(far)), open, "open borders: {open}");
            assert_eq!(g.units[u].x > 6, open, "open borders: {open}: on its way");
        }
    }
}
