//! The battle magic batch's AI (docs/CARDS.md): what the AI does with the cards that act in the
//! formation battles. The battles themselves need no AI (the auto formation places every unit,
//! a familiar in its caster's lane); this module trains the cards' units, values their
//! promotions and keeps familiars with their casters.
//!
//! - **Training** ([`turn`]): at war or planning one, a city trains the cards' national units up
//!   to their limits, one order a turn (an empire order in a governed city, [`order_unit`]): the Whisperer, the Lutist and the Host Illusionist for the
//!   army, a Familiar for each caster we have, Homunculi once a city has the Vats (built in our
//!   most productive city when none has them).
//! - **Promotions** ([`promotion_value`], `units::best_promotion`'s hook): each card promotion by
//!   what it does for the unit that takes it (an Evoker only for a caster with a damage spell and
//!   no heal, a Spellsword's spell and a Homunculus's spell by their battle output, Contingency's
//!   recall for a caster that is hard to replace, its strike for the others).
//! - **Familiars** ([`turn`]): a familiar binds to the best caster in its stack, joins its group
//!   when they share a plot, and leaves its stack to walk to it otherwise; one without a caster walks
//!   to the nearest that no familiar serves, and binds there.

use std::sync::OnceLock;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::production::Choice;

/// The batch's types, looked up once (`None` without the cards' data).
struct Types {
    familiar: Option<UnitType>,
    bind: Option<SpellType>,
    homunculus: Option<UnitType>,
    vats: Option<BuildingType>,
    army_units: Vec<UnitType>,
}

fn types(d: &GameData) -> &'static Types {
    static T: OnceLock<Types> = OnceLock::new();
    T.get_or_init(|| Types {
        familiar: d.ty::<UnitType>("UNIT_FAMILIAR"),
        bind: d.ty::<SpellType>("SPELL_BIND_FAMILIAR"),
        homunculus: d.ty::<UnitType>("UNIT_HOMUNCULUS"),
        vats: d.ty::<BuildingType>("BUILDING_HOMUNCULUS_VATS"),
        army_units: ["UNIT_WHISPERER", "UNIT_LUTIST", "UNIT_HOST_ILLUSIONIST"].iter().filter_map(|n| d.ty::<UnitType>(n)).collect(),
    })
}

/// A unit type this module trains for its own purpose (the army's Whisperer, Lutist and Host
/// Illusionist, the Homunculus): not one of the caster corps (`mana::is_arcane`).
pub fn trains_for_itself(d: &GameData, t: UnitType) -> bool {
    let tt = types(d);
    tt.homunculus == Some(t) || tt.army_units.contains(&t)
}

/// Once a turn (`ext::content_turn`): the familiars, then one training order.
pub fn turn(g: &mut Game, v: &crate::view::View) {
    let p = v.p;
    familiars(g, p);
    train(g, p);
}

/// `p`'s casters (units with magic, not familiars), which a familiar may bind to.
fn casters(g: &Game, p: PlayerId) -> impl Iterator<Item = UnitId> + '_ {
    g.players[p].units.iter().copied().filter(|&u| !g.unit_is_familiar(u) && g.unit_stat(u, StatType::Magic) > 0 && g.unit_engages_on_land(u))
}

/// How many more units of type `t` `p` wants now (0 when it cannot train it).
fn wanted(g: &Game, p: PlayerId, t: UnitType, war: bool) -> i32 {
    let d = g.d;
    let tt = types(d);
    let Some(class) = d.units[t].unit_class_type else { return 0 };
    let limit = d.unit_classes[class].max_player_instances;
    let have = g.player_get_unit_class_count_plus_making(p, class);
    let want = if Some(t) == tt.familiar {
        (casters(g, p).count() as i32).min(limit)
    } else if war {
        limit
    } else {
        0
    };
    (want.min(limit) - have).max(0)
}

/// One training order a turn for the cards' units (module comment), in `p`'s most productive city
/// that can train it and is not training a unit; the Vats first where Homunculi are wanted.
fn train(g: &mut Game, p: PlayerId) {
    let d = g.d;
    let tt = types(d);
    let war = crate::production::war_footing(g, p);
    let mut wish: Vec<UnitType> = tt.army_units.clone();
    wish.extend(tt.familiar);
    wish.extend(tt.homunculus);
    for t in wish {
        if !g.player_can_train(p, t, false, false, false) || wanted(g, p, t, war) == 0 {
            continue;
        }
        let ai = d.units[t].default_unit_ai_type.unwrap_or(UnitAIType::UNITAI_ATTACK);
        if let Some(c) = best_city(g, p, |c| takes_unit(g, c, t)) {
            if order_unit(g, c, t, ai) {
                return;
            }
        }
        // A Homunculus needs the Vats: built in our most productive city when no city of ours
        // has them or builds them.
        if let (true, Some(b)) = (Some(t) == tt.homunculus, tt.vats) {
            let class = d.buildings[b].building_class_type;
            if g.players[p].cities.iter().all(|&c| g.city_num_building(c, b) == 0 && !class.is_some_and(|k| crate::production::queues_building_class(g, c, k))) {
                if let Some(c) = best_city(g, p, |c| g.city_can_construct(c, b, false, false, false)) {
                    crate::production::push(g, c, Choice::Construct(b), crate::production_alloc::Writer::CardUnits);
                    return;
                }
            }
        }
    }
}

/// Whether city `c` can train the cards' unit `t` and may be ordered it now: no unit under way and no
/// ritual that the order would go ahead of; a governed city trains the defender it lacks first
/// (`governor::defender_first`, which would take the order off again).
pub(crate) fn takes_unit(g: &Game, c: CityId, t: UnitType) -> bool {
    g.city_can_train(c, t, false, false, false, false)
        && g.city_production_unit(c).is_none()
        && if g.city_is_governed(c) { g.city_lead_order_refusal(c).is_none() && !crate::governor::defender_first(g, c) } else { !crate::ext::city_locked(g, c) }
}

/// The cards' unit `t` is ordered in city `c`: an empire order in a governed city, whose own orders
/// wait behind every empire order (a queued unit counts as made, so no other city would be asked). By
/// the rules' order itself, not `governor::place`, which leaves city defenders (the Dawnbringer) to
/// the governor. Whether it was placed.
pub(crate) fn order_unit(g: &mut Game, c: CityId, t: UnitType, ai: UnitAIType) -> bool {
    let w = crate::production_alloc::Writer::CardUnits;
    if g.city_is_governed(c) {
        let p = g.cities[c].owner;
        crate::production_alloc::push_empire(g, w, p, c, OrderType::ORDER_TRAIN, t.i(), ai.i()).is_ok()
    } else {
        crate::production::push(g, c, Choice::Train(t, ai), w);
        true
    }
}

/// `p`'s city with the most production among those `ok` accepts.
fn best_city(g: &Game, p: PlayerId, ok: impl Fn(CityId) -> bool) -> Option<CityId> {
    g.players[p].cities.iter().copied().filter(|&c| ok(c)).max_by_key(|&c| (g.city_yield_rate(c, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(c)))
}

/// The caster familiar `f` of `p` without one walks to: the nearest on its land that no other familiar
/// serves (`served`) and that it has a way to (ties: the lower id).
fn caster_to_serve(g: &Game, p: PlayerId, f: UnitId, served: &[UnitId]) -> Option<UnitId> {
    let (here, grp) = (g.unit_plot_opt(f)?, g.units[f].group?);
    let (x, y) = g.map.xy(here);
    let mut near: Vec<(i32, UnitId)> = casters(g, p)
        .filter(|c| !served.contains(c) && !g.unit_is_dead(*c) && !g.unit_is_cargo(*c))
        .filter_map(|c| g.unit_plot_opt(c).filter(|&q| g.map.plots[q].area == g.map.plots[here].area).map(|q| (c, g.map.xy(q))))
        .map(|(c, (cx, cy))| (g.plot_distance(x, y, cx, cy), c))
        .collect();
    near.sort_unstable();
    near.into_iter().map(|(_, c)| c).take(8).find(|&c| {
        let q = g.unit_plot(c);
        q == here || g.group_find_path(grp, here, q, 0).is_some()
    })
}

/// Each familiar of `p`: it binds to the best caster in its stack, joins its caster's group on a
/// shared plot, and walks to its caster elsewhere, out of its stack; without a living caster it walks to
/// one ([`caster_to_serve`]).
fn familiars(g: &mut Game, p: PlayerId) {
    let tt = types(g.d);
    let (Some(familiar), Some(bind)) = (tt.familiar, tt.bind) else { return };
    let living = |g: &Game, f: UnitId| g.units[f].summoner.filter(|&c| g.units.contains(c) && !g.unit_is_dead(c));
    let mut served: Vec<UnitId> = g.players[p].units.iter().filter(|&&f| g.unit_is_familiar(f)).filter_map(|&f| living(g, f)).collect();
    for f in g.players[p].units.clone() {
        if !g.units.contains(f) || g.units[f].unit_type != familiar {
            continue;
        }
        if g.unit_can_cast(f, bind, false) {
            crate::magic::cast(g, f, bind, "familiar", 0);
        }
        let bound = living(g, f);
        let Some(c) = bound.or_else(|| caster_to_serve(g, p, f, &served)) else { continue };
        served.push(c);
        let (Some(fp), Some(cp)) = (g.unit_plot_opt(f), g.unit_plot_opt(c)) else { continue };
        if fp == cp {
            let cg = g.units[c].group;
            if bound.is_some() && cg.is_some() && g.units[f].group != cg {
                g.unit_join_group(f, cg, false);
            }
        } else if let Some(fg) = g.units[f].group.filter(|&fg| g.groups.contains(fg) && !g.unit_is_cargo(f) && g.unit_can_move(f)) {
            // (It leaves its stack only for a way it has: with none it marches on with it.)
            let fg = if g.groups[fg].units.len() == 1 {
                fg
            } else if g.group_find_path(fg, fp, cp, 0).is_some() {
                g.unit_join_group(f, None, true);
                let Some(own) = g.units[f].group else { continue };
                own
            } else {
                continue;
            };
            if g.group_ready_to_move(fg, false) {
                crate::units::move_to(g, fg, cp, 0);
                // (Bound at once where it came to a caster, who may move on this turn.)
                if g.units.contains(f) && g.unit_plot_opt(f) == Some(cp) && g.unit_can_cast(f, bind, false) {
                    crate::magic::cast(g, f, bind, "familiar", 0);
                }
            }
        }
    }
}

/// What card promotion `promo` is worth to unit `u` (module comment); `v` its generic value, kept
/// for every other promotion.
pub fn promotion_value(g: &Game, u: UnitId, promo: PromotionType, v: i32) -> i32 {
    let d = g.d;
    let m = d.promotions[promo].magic;
    if !m.any() {
        return v;
    }
    let spells = g.unit_battle_spells(u);
    let damage = spells.attack.is_some();
    let mut value = v;
    if m.spell_power > 0 || m.damage_only {
        // Refused (`units::best_promotion` leaves a card promotion of no value).
        if !damage || spells.heal.is_some() {
            return -1000;
        }
        value += 150;
    }
    if m.hex_ward || m.end_charms {
        value += 100;
    }
    if m.presence.is_some() {
        value += 90;
    }
    if m.revive > 0 {
        value += 120;
    }
    if m.dispel || m.damage_vs_summons > 0 {
        value += 70;
    }
    if let Some(s) = m.strike_spell {
        // Half its attack against magic defence: about a strike's damage, on the back row.
        value += 20 + (d.battle_spell_output(&d.spells[s]) / 600) as i32;
    }
    if let Some(s) = m.spell {
        let si = &d.spells[s];
        value += if si.battle_heal > 0 {
            70
        } else if si.battle_charm.is_some() {
            60
        } else {
            (d.battle_spell_output(si) / 150) as i32
        };
    }
    if m.spell_pattern.is_some() || m.front_caster {
        value += if damage { 140 } else { 20 };
    }
    // Contingency: the recall for a caster that is hard to replace (tier 4, or high level), the
    // strike for the others.
    let precious = d.units[g.units[u].unit_type].tier >= 4 || g.units[u].level >= 6 || g.unit_is_hero(u);
    if m.death_recall {
        value += if precious { 110 } else { 40 };
    }
    if m.opening_cast {
        value += if precious { 50 } else { 90 };
    }
    value.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const US: PlayerId = PlayerId(0);

    fn unit(g: &mut Game, name: &str, x: i32) -> UnitId {
        g.player_init_unit(US, g.d.t::<UnitType>(name), x, 5, Some(UnitAIType::UNITAI_ATTACK), None)
    }

    /// Our turns, familiars alone: the moves come back.
    fn turns(g: &mut Game, n: usize) {
        for _ in 0..n {
            for u in g.players[US].units.clone() {
                g.units[u].moves = 0;
                g.units[u].has_casted = false;
            }
            for grp in g.players[US].groups.clone() {
                g.group_clear_mission_queue(grp);
                g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
            }
            familiars(g, US);
        }
    }

    fn game() -> Game {
        let mut g = crate::testkit::one_landmass_game(4);
        g.players[US].turn_active = true;
        g
    }

    /// Familiars walk to the mages no other serves, one each, and bind there.
    #[test]
    fn familiars_walk_to_casters_of_their_own() {
        let mut g = game();
        let familiars = [unit(&mut g, "UNIT_FAMILIAR", 9), unit(&mut g, "UNIT_FAMILIAR", 9)];
        let mages = [unit(&mut g, "UNIT_MAGE", 6), unit(&mut g, "UNIT_MAGE", 13)];
        turns(&mut g, 5);
        let mut served: Vec<UnitId> = familiars.iter().filter_map(|&f| g.units[f].summoner).collect();
        served.sort();
        assert_eq!(served, mages);
        turns(&mut g, 1);
        for f in familiars {
            assert_eq!(g.units[f].group, g.units[g.units[f].summoner.unwrap()].group);
        }
    }

    /// A bound familiar leaves the stack it stands in for its caster elsewhere.
    #[test]
    fn a_bound_familiar_leaves_another_stack_for_its_caster() {
        let mut g = game();
        let (f, mage, axe) = (unit(&mut g, "UNIT_FAMILIAR", 9), unit(&mut g, "UNIT_MAGE", 9), unit(&mut g, "UNIT_AXEMAN", 9));
        turns(&mut g, 1);
        assert_eq!(g.units[f].summoner, Some(mage));
        g.unit_join_group(mage, None, true);
        g.unit_set_xy(mage, 6, 5, false);
        let stack = g.units[axe].group;
        g.unit_join_group(f, stack, true);
        turns(&mut g, 4);
        assert_eq!((g.units[f].x, g.units[axe].x), (6, 9));
        assert_eq!(g.units[f].group, g.units[mage].group);
    }
}
