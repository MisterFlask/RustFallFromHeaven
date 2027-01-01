//! The AI of the batch "battle more" (docs/CARDS.md). Ad hoc, as CLAUDE.md asks of a card's
//! content. The generic AI trains the batch's fighting units by their stats (the Runeguard, the
//! Witch-Hunter, the Gryphon Riders and the Automatons as attackers), not the Bastion and the Cairn
//! Golem, and takes its promotions by their `ai_weight`. Here:
//!
//! - **Training** ([`turn`]): at war or planning one, one order a turn (`cards_battle_magic::order_unit`) for the unit that answers
//!   the enemy: a War Drummer for an army that fills a squad, two against an enemy with Fear units, Witch-Hunters and Runeguards against
//!   an enemy with casters, Dawnbringers against demons, the undead or invisible units, the Bastion
//!   for the main army, two Gryphon Riders against an enemy with a back line (casters, archers,
//!   engines); and a Cairn Golem while a frontier hill waits for a Cairn on the landmass of the city
//!   that trains it, one Cairn for each foreign city.
//! - **Buildings** ([`building_value`], production's building value): Sanctified Steel in a city
//!   that trains, more when a civ we meet fields demons or undead; the Gilded Legion in a productive
//!   city once a civ we met has units of its own.
//! - **Promotions** ([`promotion_value`], `units::best_promotion`'s hook): the Shieldbearer for a
//!   unit of the front row; Fire Arrows for an archer at war with a walled enemy; the Harpoons for a
//!   ship near sea monsters or great warships.
//! - **Units** ([`turn`]): a Gilded Legion city chooses the civilization it met with the most units
//!   of its own we could train, and waits while there is none; a Cairn Golem walks to the nearest
//!   free hill near a foreign city that it can reach and raises its Cairn there, unless it is all that
//!   defends the city of ours it stands in; the Bastion joins our largest stack.

use std::sync::OnceLock;

use ffh_core::defs::MOVE_IGNORE_DANGER;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::SpellTarget;
use ffh_data::*;

use crate::units::move_to;
use crate::view::View;

/// The batch's types, looked up once (`None` without the cards' data).
struct Types {
    drummer: Option<UnitType>,
    witch_hunter: Option<UnitType>,
    runeguard: Option<UnitType>,
    dawnbringer: Option<UnitType>,
    gryphon: Option<UnitType>,
    bastion: Option<UnitType>,
    cairn_golem: Option<UnitType>,
    cairn: Option<ImprovementType>,
    raise_cairn: Option<SpellType>,
    legion_spell: Option<SpellType>,
    demon: Option<PromotionType>,
    undead: Option<PromotionType>,
    adept: Option<UnitCombatType>,
    disciple: Option<UnitCombatType>,
}

fn types(d: &GameData) -> &'static Types {
    static T: OnceLock<Types> = OnceLock::new();
    T.get_or_init(|| Types {
        drummer: d.ty::<UnitType>("UNIT_WAR_DRUMMER"),
        witch_hunter: d.ty::<UnitType>("UNIT_WITCH_HUNTER"),
        runeguard: d.ty::<UnitType>("UNIT_RUNEGUARD"),
        dawnbringer: d.ty::<UnitType>("UNIT_DAWNBRINGER"),
        gryphon: d.ty::<UnitType>("UNIT_GRYPHON_RIDER"),
        bastion: d.ty::<UnitType>("UNIT_BASTION"),
        cairn_golem: d.ty::<UnitType>("UNIT_CAIRN_GOLEM"),
        cairn: d.ty::<ImprovementType>("IMPROVEMENT_CAIRN"),
        raise_cairn: d.ty::<SpellType>("SPELL_RAISE_THE_CAIRN"),
        legion_spell: d.ty::<SpellType>("SPELL_GILDED_LEGION"),
        demon: d.ty::<PromotionType>("PROMOTION_DEMON"),
        undead: d.ty::<PromotionType>("PROMOTION_UNDEAD"),
        adept: d.ty::<UnitCombatType>("UNITCOMBAT_ADEPT"),
        disciple: d.ty::<UnitCombatType>("UNITCOMBAT_DISCIPLE"),
    })
}

/// A foreign city within this many plots makes a hill a frontier hill.
const CAIRN_FRONTIER: i32 = 5;

/// The field units a War Drummer marches with: a squad of five with it.
const DRUMMER_ARMY: i32 = 4;

/// Once a turn (`ext::content_turn`): the Gilded Legion's choice, the Cairn Golems, the Bastion, then
/// one training order.
pub fn turn(g: &mut Game, v: &View) {
    if v.barbarian {
        return;
    }
    let p = v.p;
    legion_choices(g, p);
    cairn_golems(g, p);
    bastions(g, p);
    train(g, p);
}

/// The players `p` faces: those it is at war with, else those it has met (not teammates, not the
/// barbarians).
fn foes(g: &Game, p: PlayerId) -> Vec<PlayerId> {
    let team = g.players[p].team;
    let others = |war: bool| -> Vec<PlayerId> {
        g.player_ids()
            .filter(|&o| o != p && g.players[o].alive && g.players[o].team != team && !g.player_is_barbarian(o))
            .filter(|&o| if war { g.at_war(team, g.players[o].team) } else { g.teams[team].has_met[g.players[o].team] })
            .collect()
    };
    let war = others(true);
    if war.is_empty() {
        others(false)
    } else {
        war
    }
}

/// How many of the land units of its foes that `p` knows of (`view::known_unit`) satisfy `f`.
fn foe_units(g: &Game, p: PlayerId, f: impl Fn(UnitId) -> bool) -> usize {
    foes(g, p).iter().flat_map(|&o| g.players[o].units.iter().copied()).filter(|&u| g.units.contains(u) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND && crate::view::known_unit(g, p, u) && f(u)).count()
}

/// Whether unit `u` is a demon or undead.
fn unholy(g: &Game, u: UnitId) -> bool {
    let t = types(g.d);
    [t.demon, t.undead].into_iter().flatten().any(|pr| g.units[u].has_promotion[pr])
}

/// Whether unit `u` casts in battle (an adept or disciple, or any unit with magic).
fn caster(g: &Game, u: UnitId) -> bool {
    let t = types(g.d);
    let uc = g.unit_get_unit_combat_type(u);
    (uc.is_some() && (uc == t.adept || uc == t.disciple)) || g.unit_stat(u, StatType::Magic) > 0
}

/// How many more units of type `t` `p` wants now: `want`, at most the class's national limit, less
/// those it has or makes.
fn wanted(g: &Game, p: PlayerId, t: UnitType, want: i32) -> i32 {
    let d = g.d;
    let Some(class) = d.units[t].unit_class_type else { return 0 };
    let limit = d.unit_classes[class].max_player_instances;
    let limit = if limit < 0 { want } else { limit };
    let have = g.player_get_unit_class_count_plus_making(p, class);
    (want.min(limit) - have).max(0)
}

/// One training order a turn (module comment), in `p`'s most productive city that can train the
/// unit and is not training a unit.
fn train(g: &mut Game, p: PlayerId) {
    let d = g.d;
    let tt = types(d);
    let war = crate::production::war_footing(g, p);
    let mut wish: Vec<(UnitType, i32)> = Vec::new();
    if war {
        let fear = foe_units(g, p, |u| g.unit_is_fear(u));
        let casters = foe_units(g, p, |u| caster(g, u));
        let unholy = foe_units(g, p, |u| unholy(g, u));
        let hidden = foe_units(g, p, |u| g.unit_get_invisible_type(u).is_some());
        // The Drums speed every battle's first pass: one for an army that fills a squad with it.
        // Against Fear, which they stop, both.
        let drummers = if fear > 0 { 2 } else { i32::from(crate::production::field_army(g, p) >= DRUMMER_ARMY) };
        if let (Some(t), true) = (tt.drummer, drummers > 0) {
            wish.push((t, drummers));
        }
        if casters >= 2 {
            wish.extend(tt.witch_hunter.map(|t| (t, 2)));
            wish.extend(tt.runeguard.map(|t| (t, 2)));
        }
        if let (Some(t), true) = (tt.dawnbringer, unholy >= 2 || hidden > 0) {
            wish.push((t, 2));
        }
        wish.extend(tt.bastion.map(|t| (t, 1)));
        // The Gryphon Riders reach the casters, archers and engines behind a line, in cities and
        // forests too (by its stats alone production prefers the Horse Archer).
        let backline = foe_units(g, p, |u| caster(g, u) || matches!(g.unit_engage_kind(u), ActionKind::Shoot | ActionKind::Bombard));
        if backline >= 3 {
            wish.extend(tt.gryphon.map(|t| (t, 2)));
        }
    }
    // (The sites are a scan of the map: only for a player that could train a golem now.)
    let mut cairn_areas: Vec<Option<AreaId>> = Vec::new();
    if let Some(t) = tt.cairn_golem {
        if g.player_can_train(p, t, false, false, false) && wanted(g, p, t, 1) > 0 {
            cairn_areas = cairn_sites(g, p).into_iter().map(|q| g.map.plots[q].area).collect();
            cairn_areas.sort_unstable();
            cairn_areas.dedup();
            if !cairn_areas.is_empty() {
                wish.push((t, 1));
            }
        }
    }
    // (A golem walks: it is trained on the landmass of a site.)
    let near = |g: &Game, c: CityId, t: UnitType| Some(t) != tt.cairn_golem || cairn_areas.contains(&g.map.plots[g.city_plot(c)].area);
    for (t, want) in wish {
        if !g.player_can_train(p, t, false, false, false) || wanted(g, p, t, want) == 0 {
            continue;
        }
        let ai = d.units[t].default_unit_ai_type.unwrap_or(UnitAIType::UNITAI_ATTACK);
        if let Some(c) = best_city(g, p, |c| near(g, c, t) && crate::cards_battle_magic::takes_unit(g, c, t)) {
            if crate::cards_battle_magic::order_unit(g, c, t, ai) {
                return;
            }
        }
    }
}

/// `p`'s city with the most production among those `ok` accepts.
fn best_city(g: &Game, p: PlayerId, ok: impl Fn(CityId) -> bool) -> Option<CityId> {
    g.players[p].cities.iter().copied().filter(|&c| ok(c)).max_by_key(|&c| (g.city_yield_rate(c, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(c)))
}

/// Is promotion `pr` one against demons or the undead (Sanctified Steel's two, the Altars'
/// Blessed)? [`building_value`] prices those a building gives.
pub(crate) fn slays(d: &GameData, pr: PromotionType) -> bool {
    d.promotions[pr].promotion_combat_type.is_some_and(|k| Some(k) == types(d).demon || Some(k) == types(d).undead)
}

/// What building `b`'s keys of the batch are worth in city `c` (module comment); 0 for another.
pub fn building_value(g: &Game, c: CityId, b: BuildingType, threat: i32) -> i32 {
    let d = g.d;
    let info = &d.buildings[b];
    let p = g.cities[c].owner;
    let prod = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(0);
    let mut v = 0;
    // Sanctified Steel: its two promotions for the units the city trains.
    let slaying = [info.free_promotion, info.extra_free_promotion].into_iter().flatten().filter(|&pr| slays(d, pr)).count() as i32;
    if slaying > 0 {
        let foes = foe_units(g, p, |u| unholy(g, u)) as i32;
        let weight = if foes >= 3 { 10 } else if foes > 0 { 6 } else { 2 };
        v += slaying * prod.min(15) * weight / 2 + if threat > 0 { 20 } else { 0 };
    }
    // The Gilded Legion: a civ we met with units of its own we could train.
    if info.legion_cost_percent > 0 {
        let best = g.legion_civ_choices(p).iter().map(|&o| legion_units(g, c, o)).max().unwrap_or(0);
        if best > 0 {
            v += 40 + prod.min(25) * 6 + best * 15;
        }
    }
    v
}

/// The units of player `o`'s civilization a Gilded Legion in city `c` could train now (its units for
/// a class that are not the owner's, not world units, whose techs the owner knows), but for those no
/// city trains (a minimum level) or that need a building `c` can never build (the Luchuirp's Training
/// Yard, the Calabim's Courthouse).
fn legion_units(g: &Game, c: CityId, o: PlayerId) -> i32 {
    let d = g.d;
    let p = g.cities[c].owner;
    let home = g.city_civilization_type(c);
    let (Some(civ), Some(own)) = (g.player_get_civilization_type(o), g.player_get_civilization_type(p)) else { return 0 };
    d.unit_classes
        .keys()
        .filter(|&k| !ffh_core::utils::is_world_unit_class(d, k))
        .filter_map(|k| d.civ_unit(civ, k).filter(|&u| d.civ_unit(own, k) != Some(u)))
        .filter(|&u| d.units[u].attack_rating() > 0 && g.player_can_train(p, u, false, false, false))
        .filter(|&u| {
            let info = &d.units[u];
            info.min_level <= 0 && info.prereq_building.map_or(true, |b| d.buildings[b].building_class_type.is_some_and(|k| d.civ_building(home, k) == Some(b)))
        })
        .count() as i32
}

/// Each city of `p` whose Gilded Legion has not chosen: the civilization with the most units of its
/// own `p` could train (ties: the lower player), cast by the first unit there that can. None while it
/// could train no unit of any: the choice is permanent.
fn legion_choices(g: &mut Game, p: PlayerId) {
    let Some(spell) = types(g.d).legion_spell else { return };
    for c in g.players[p].cities.clone() {
        if g.cities[c].legion_civ.is_some() || g.city_legion_cost_percent(c) == 0 {
            continue;
        }
        let choices = g.legion_civ_choices(p).into_iter().map(|o| (legion_units(g, c, o), std::cmp::Reverse(o)));
        let Some((_, std::cmp::Reverse(best))) = choices.filter(|&(n, _)| n > 0).max() else { continue };
        let plot = g.city_plot(c);
        let target = SpellTarget::Player(best);
        let caster = g.map.plots[plot].units.iter().copied().find(|&u| g.units[u].owner == p && g.unit_can_cast_at(u, spell, target));
        if let Some(u) = caster {
            g.tel_cast_reason(u, "gilded_legion", 0);
            g.unit_cast_at(u, spell, target);
        }
    }
}

/// Is a unit of this type used up to raise a Cairn? Trained here alone, one at a time: as the army's
/// soldier or a garrison's each one was spent and ordered anew.
pub(crate) fn raises_cairn(d: &GameData, info: &UnitInfo) -> bool {
    types(d).cairn_golem.is_some_and(|t| info.unit_class_type == d.units[t].unit_class_type)
}

/// The free hills where `p` would raise a Cairn: a hill of its own or nobody's that can take one,
/// without a resource it knows of (a Cairn is permanent: the resource could never be worked), within
/// [`CAIRN_FRONTIER`] plots of a foreign city (not a teammate's, not the barbarians') with no Cairn
/// that near yet, two plots or more from another Cairn; in plot order.
fn cairn_sites(g: &Game, p: PlayerId) -> Vec<PlotIdx> {
    let d = g.d;
    let Some(cairn) = types(d).cairn else { return Vec::new() };
    let team = g.players[p].team;
    let cairns: Vec<(i32, i32)> = g.map.plot_ids().filter(|&q| g.map.plots[q].improvement_type == Some(cairn) && g.map.plots[q].revealed[team]).map(|q| g.map.xy(q)).collect();
    let foreign: Vec<(i32, i32)> = g
        .player_ids()
        .filter(|&o| o != p && g.players[o].alive && g.players[o].team != team && !g.player_is_barbarian(o))
        .flat_map(|o| g.players[o].cities.iter().copied())
        .filter(|&c| g.cities.contains(c) && g.map.plots[g.city_plot(c)].revealed[team])
        .map(|c| (g.cities[c].x, g.cities[c].y))
        .filter(|&(fx, fy)| !cairns.iter().any(|&(x, y)| g.plot_distance(x, y, fx, fy) <= CAIRN_FRONTIER))
        .collect();
    if foreign.is_empty() {
        return Vec::new();
    }
    g.map
        .plot_ids()
        .filter(|&q| {
            let pl = &g.map.plots[q];
            if !g.plot_is_hills(q) || !pl.revealed[team] || pl.plot_city.is_some() || pl.improvement_type.is_some() || pl.owner.is_some_and(|o| o != p) || g.plot_get_bonus_type(q, Some(team)).is_some() {
                return false;
            }
            let (x, y) = g.map.xy(q);
            foreign.iter().any(|&(fx, fy)| g.plot_distance(x, y, fx, fy) <= CAIRN_FRONTIER)
                && !(-1..=1).any(|dx| (-1..=1).any(|dy| g.plot_xy(x, y, dx, dy).is_some_and(|r| g.map.plots[r].improvement_type == Some(cairn))))
                && g.plot_can_have_improvement(q, cairn, None, false)
        })
        .collect()
}

/// Each Cairn Golem of `p` (module comment): it raises its Cairn where it stands on a site, else
/// walks to the nearest site it can walk to (not one over the sea or behind closed borders). One that is
/// all that defends our city (its guards aside) stays.
fn cairn_golems(g: &mut Game, p: PlayerId) {
    let tt = types(g.d);
    let (Some(golem), Some(spell)) = (tt.cairn_golem, tt.raise_cairn) else { return };
    let mine: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&u| g.units[u].unit_type == golem && !g.unit_is_cargo(u)).collect();
    if mine.is_empty() {
        return;
    }
    let sites = cairn_sites(g, p);
    for u in mine {
        if !g.units.contains(u) {
            continue;
        }
        let here = g.unit_plot(u);
        if sites.contains(&here) && g.unit_can_cast(u, spell, false) {
            crate::magic::cast(g, u, spell, "raise_cairn", 0);
            continue;
        }
        let defended = || g.map.plots[here].units.iter().any(|&o| o != u && g.units[o].owner == p && !g.unit_is_city_guard(o) && g.unit_can_defend(o, Some(here)));
        if !g.unit_can_move(u) || g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) && !defended() {
            continue;
        }
        let (x, y) = g.map.xy(here);
        let mut near: Vec<(i32, PlotIdx)> = sites
            .iter()
            .filter(|&&q| g.map.plots[q].area == g.map.plots[here].area)
            .map(|&q| {
                let (qx, qy) = g.map.xy(q);
                (g.plot_distance(x, y, qx, qy), q)
            })
            .collect();
        if near.is_empty() {
            continue;
        }
        near.sort_unstable();
        let Some(grp) = own_group(g, u) else { continue };
        let site = near.into_iter().map(|(_, q)| q).find(|&q| g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some());
        if let Some(site) = site {
            move_to(g, grp, site, MOVE_IGNORE_DANGER);
        }
    }
}

/// The single unit of `u`'s group, if it is alone in it (a fresh group to move it with).
fn own_group(g: &mut Game, u: UnitId) -> Option<GroupId> {
    let grp = g.units[u].group?;
    if g.groups[grp].units.len() > 1 {
        g.unit_join_group(u, None, true);
    }
    g.units[u].group
}

/// `p`'s land fighters on `plot` (units that can attack).
fn fighters_on(g: &Game, p: PlayerId, plot: PlotIdx) -> Vec<UnitId> {
    g.map.plots[plot].units.iter().copied().filter(|&u| g.units[u].owner == p && g.unit_can_attack(u) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND).collect()
}

/// The Bastion of `p` (module comment): where a stack of ours stands it joins that
/// (`cards_map_rules::stack_on`: not a city's garrison); elsewhere it walks to the plot of our largest stack outside a city (at least three
/// fighters) that it has a way to, nearest first.
fn bastions(g: &mut Game, p: PlayerId) {
    let Some(bastion) = types(g.d).bastion else { return };
    for u in g.players[p].units.clone() {
        if !g.units.contains(u) || g.units[u].unit_type != bastion || g.unit_is_cargo(u) {
            continue;
        }
        let here = g.unit_plot(u);
        if crate::cards_map_rules::join_stack(g, u) {
            continue;
        }
        if !g.unit_can_move(u) {
            continue;
        }
        let (x, y) = g.map.xy(here);
        let mut stacks: Vec<(usize, i32, PlotIdx)> = Vec::new();
        let mut seen: Vec<PlotIdx> = Vec::new();
        for &o in &g.players[p].units {
            let Some(q) = g.unit_plot_opt(o) else { continue };
            if seen.contains(&q) || g.plot_is_water(q) || g.map.plots[q].plot_city.is_some() {
                continue;
            }
            seen.push(q);
            let n = fighters_on(g, p, q).len();
            if n < 3 {
                continue;
            }
            let (qx, qy) = g.map.xy(q);
            stacks.push((n, g.plot_distance(x, y, qx, qy), q));
        }
        if stacks.is_empty() {
            continue;
        }
        stacks.sort_by_key(|&(n, dist, _)| (std::cmp::Reverse(n), dist));
        let Some(grp) = own_group(g, u) else { continue };
        let target = stacks.into_iter().take(8).map(|(_, _, q)| q).find(|&q| g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some());
        if let Some(target) = target {
            move_to(g, grp, target, MOVE_IGNORE_DANGER);
        }
    }
}

/// `units::best_promotion`'s hook (module comment): `v` plus what promotion `promo`'s battle kit
/// and naval keys are worth to unit `u`.
pub fn promotion_value(g: &Game, u: UnitId, promo: PromotionType, v: i32) -> i32 {
    let d = g.d;
    let info = &d.promotions[promo];
    let p = g.units[u].owner;
    let mut value = v;
    let kit = info.kit;
    if kit.shield > 0 {
        // A unit of the front row shields the lane behind it.
        let front = g.unit_engages_on_land(u) && g.unit_engage_row_order(u)[0] == 0;
        value += if front { 60 } else { -1000 };
    }
    if info.damage_vs_guards > 0 {
        let guarded = foes(g, p).iter().flat_map(|&o| g.players[o].cities.iter().copied()).any(|c| g.cities.contains(c) && !g.city_guard_units(c).is_empty());
        value += if guarded && crate::production::civ_enemies_at_war(g, p) { 50 } else { 10 };
    }
    if info.naval_damage_vs.iter().any(|&x| x != 0) {
        value += 15;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Players 0 and 1 met and at war on one landmass, both knowing the batch's cards: a city of
    /// player 0, one of player 1 four plots away.
    fn front() -> (Game, CityId, CityId) {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let ours = g.player_init_city(p0, 8, 5, true, true);
        let theirs = g.player_init_city(p1, 12, 5, true, true);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        for card in ["TECH_CARD_SANCTIFIED_STEEL", "TECH_CARD_CAIRN_GOLEM", "TECH_CARD_GILDED_LEGION", "TECH_CARD_SHIELDBEARER", "TECH_CARD_FIRE_ARROWS"] {
            let tech = g.d.t::<TechType>(card);
            for t in [t0, t1] {
                g.team_set_has_tech(t, tech, true, None, false, false);
            }
        }
        (g, ours, theirs)
    }

    /// The one Bastion is for the main army: a city without a garrison trains another defender, and
    /// the most productive city is ordered the Bastion.
    #[test]
    fn the_bastion_is_the_armys_not_a_garrison() {
        let (mut g, slow, _) = front();
        let p0 = PlayerId(0);
        let d = g.d;
        g.team_set_has_tech(g.players[p0].team, d.t::<TechType>("TECH_CARD_BASTION"), true, None, false, false);
        let best = g.player_init_city(p0, 4, 5, true, true);
        for (c, hammers) in [(slow, 10), (best, 30)] {
            let now = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, hammers - now);
            g.city_clear_order_queue(c);
        }
        let bastion = d.t::<UnitType>("UNIT_BASTION");
        assert!(g.city_can_train(slow, bastion, false, false, false, false));
        let defender = crate::production::best_unit(&g, slow, crate::production::Role::Defense);
        assert!(defender.is_some() && defender != Some(bastion), "{:?}", defender.map(|u| d.type_name(u)));
        let v = View::new(&g, p0);
        turn(&mut g, &v);
        let ordered = |g: &Game, c: CityId| g.cities[c].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == bastion.i());
        assert!(ordered(&g, best) && !ordered(&g, slow));
    }

    /// The war plan every civilization has against the barbarians from the first turn is no war: at
    /// peace no Bastion or Lutist is ordered; once we prepare a war, both are.
    #[test]
    fn the_barbarians_are_no_war_for_the_cards_units() {
        let mut g = crate::testkit::one_landmass_game(4);
        let p0 = PlayerId(0);
        let d = g.d;
        let c = g.player_init_city(p0, 8, 5, true, true);
        let theirs = g.player_init_city(PlayerId(1), 12, 5, true, true);
        let (t0, t1, wild) = (g.players[p0].team, g.players[PlayerId(1)].team, g.barbarian_team());
        g.team_meet(t0, t1, false);
        for card in ["TECH_CARD_BASTION", "TECH_CARD_LULLABY_OF_CERIDWEN"] {
            g.team_set_has_tech(t0, d.t::<TechType>(card), true, None, false, false);
        }
        g.teams[t0].ai_war_plan[wild] = Some(WarPlanType::WARPLAN_ATTACKED);
        let ordered = |g: &mut Game, name: &str| {
            g.city_clear_order_queue(c);
            let v = View::new(g, p0);
            if name == "UNIT_BASTION" { turn(g, &v) } else { crate::cards_battle_magic::turn(g, &v) }
            let unit = d.t::<UnitType>(name);
            g.cities[c].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == unit.i())
        };
        for name in ["UNIT_BASTION", "UNIT_LUTIST"] {
            assert!(!ordered(&mut g, name), "{name} at peace");
        }
        g.teams[t0].ai_war_plan[t1] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        for name in ["UNIT_BASTION", "UNIT_LUTIST"] {
            assert!(ordered(&mut g, name), "{name} before a war");
        }
        assert!(g.cities.contains(theirs));
    }

    /// The first War Drummer is for any war, once the army fills a squad with it; without an enemy
    /// that spreads Fear there is no second.
    #[test]
    fn an_army_has_its_war_drummer_without_fear() {
        let (mut g, c, _) = front();
        let p0 = PlayerId(0);
        let d = g.d;
        g.team_set_has_tech(g.players[p0].team, d.t::<TechType>("TECH_CARD_WAR_DRUMS"), true, None, false, false);
        let drummer = d.t::<UnitType>("UNIT_WAR_DRUMMER");
        let ordered = |g: &mut Game| {
            g.city_clear_order_queue(c);
            let v = View::new(g, p0);
            turn(g, &v);
            g.cities[c].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == drummer.i())
        };
        assert!(!ordered(&mut g), "no army");
        for _ in 0..DRUMMER_ARMY {
            g.player_init_unit(p0, d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        assert!(ordered(&mut g));
        g.city_clear_order_queue(c);
        g.player_init_unit(p0, drummer, 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        assert!(!ordered(&mut g), "one is enough");
    }

    /// In a governed city a card's unit is an empire order, ahead of the empire orders placed later: the
    /// Lutist (cards_battle_magic.rs), the War Drummer, and the Dawnbringer, a city defender by its unit
    /// AI. A city whose garrison is missing trains its defender first.
    #[test]
    fn a_governed_city_trains_a_cards_unit_before_later_empire_orders() {
        for (card, name) in [("TECH_CARD_LULLABY_OF_CERIDWEN", "UNIT_LUTIST"), ("TECH_CARD_WAR_DRUMS", "UNIT_WAR_DRUMMER"), ("TECH_CARD_LANTERN_OF_LUGUS", "UNIT_DAWNBRINGER")] {
            let (mut g, c, _) = front();
            let (p0, p1) = (PlayerId(0), PlayerId(1));
            let d = g.d;
            g.team_set_has_tech(g.players[p0].team, d.t::<TechType>(card), true, None, false, false);
            crate::testkit::remove_guards(&mut g);
            let civic = d.t::<CivicType>("CIVIC_ARISTOCRACY");
            g.player_set_civics(p0, d.civics[civic].civic_option_type.expect("a civic option"), Some(civic));
            assert!(g.city_is_governed(c));
            // Undead that spread fear, far from the city.
            let warrior = d.t::<UnitType>("UNIT_WARRIOR");
            for _ in 0..2 {
                let u = g.player_init_unit(p1, warrior, 17, 3, Some(UnitAIType::UNITAI_ATTACK), None);
                g.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_UNDEAD"), true);
                g.unit_change_fear(u, 1);
            }
            let unit = d.t::<UnitType>(name);
            let order = |g: &mut Game| {
                g.city_clear_order_queue(c);
                let v = View::new(g, p0);
                turn(g, &v);
                crate::cards_battle_magic::turn(g, &v);
                g.cities[c].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == unit.i())
            };
            assert!(!order(&mut g), "{name}: the garrison first");
            for _ in 0..2 {
                g.player_init_unit(p0, warrior, 8, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            }
            assert!(order(&mut g), "{name}");
            assert!(g.city_push_empire_order(p0, c, OrderType::ORDER_TRAIN, warrior.i(), UnitAIType::UNITAI_ATTACK.i()).is_ok());
            let first = &g.cities[c].order_queue[0];
            assert!(first.empire && first.data1 == unit.i(), "{name} waits behind a later empire order");
        }
    }

    /// The Wood Golem needs the Luchuirp's own Training Yard: it counts for a Gilded Legion only in a
    /// city that can build one.
    #[test]
    fn a_legion_counts_the_units_its_city_can_train() {
        let mut g = crate::testkit::one_landmass_game_with(4, &["CIVILIZATION_BANNOR", "CIVILIZATION_LUCHUIRP"]);
        let d = g.d;
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let c = g.player_init_city(p0, 8, 5, true, true);
        let golem = d.t::<UnitType>("UNIT_WOOD_GOLEM");
        assert!(!g.player_can_train(p0, golem, false, false, false));
        let before = legion_units(&g, c, p1);
        g.team_set_has_tech(g.players[p0].team, d.t::<TechType>("TECH_CONSTRUCTION"), true, Some(p0), false, false);
        assert!(g.player_can_train(p0, golem, false, false, false));
        assert_eq!(legion_units(&g, c, p1), before);
        // A captured Luchuirp city of a Tolerant leader builds it.
        g.players[p0].assimilation = true;
        g.cities[c].civ = Some(d.t::<CivilizationType>("CIVILIZATION_LUCHUIRP"));
        assert_eq!(legion_units(&g, c, p1), before + 1);
    }

    /// The Gilded Legion's one choice waits for a civilization with a unit of its own we can train.
    #[test]
    fn a_legion_waits_for_a_civilization_whose_units_it_can_train() {
        let mut g = crate::testkit::one_landmass_game_with(4, &["CIVILIZATION_BANNOR", "CIVILIZATION_ILLIANS"]);
        let d = g.d;
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        let c = g.player_init_city(p0, 8, 5, true, true);
        g.player_init_city(p1, 14, 5, true, true);
        g.team_meet(t0, t1, false);
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_CARD_GILDED_LEGION"), true, None, false, false);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_GILDED_LEGION"), 1);
        let u = g.player_init_unit(p0, d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, None, None);
        let spell = d.t::<SpellType>("SPELL_GILDED_LEGION");
        assert!(g.unit_can_cast_at(u, spell, SpellTarget::Player(p1)), "the rules allow the choice");
        assert_eq!(legion_units(&g, c, p1), 0, "the Javelin Thrower needs Archery");
        legion_choices(&mut g, p0);
        assert_eq!(g.cities[c].legion_civ, None);
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_ARCHERY"), true, Some(p0), false, false);
        assert!(legion_units(&g, c, p1) > 0);
        legion_choices(&mut g, p0);
        assert_eq!(g.cities[c].legion_civ, Some(d.t::<CivilizationType>("CIVILIZATION_ILLIANS")));
    }

    /// A Cairn Golem on a free hill near a foreign city raises its Cairn there.
    #[test]
    fn a_cairn_golem_raises_its_cairn_on_a_frontier_hill() {
        let (mut g, _, theirs) = front();
        let p0 = PlayerId(0);
        let (x, y) = (g.cities[theirs].x - 2, g.cities[theirs].y + 2);
        let hill = g.map.plot_xy(x, y).expect("a plot");
        g.map.plots[hill].plot_type = PlotType::PLOT_HILLS;
        g.map.plots[hill].feature_type = None;
        g.map.plots[hill].improvement_type = None;
        if g.map.plots[hill].owner.is_some_and(|o| o != p0) {
            g.plot_set_owner(hill, None, false, false);
        }
        g.map.plots[hill].revealed[g.players[p0].team] = true;
        assert!(cairn_sites(&g, p0).contains(&hill), "a frontier hill is a site");
        g.map.plots[hill].bonus_type = Some(g.d.t::<BonusType>("BONUS_COW"));
        assert!(!cairn_sites(&g, p0).contains(&hill), "a Cairn would lock its resource for good");
        g.map.plots[hill].bonus_type = None;
        let golem = g.d.t::<UnitType>("UNIT_CAIRN_GOLEM");
        let u = g.player_init_unit(p0, golem, x, y, None, None);
        cairn_golems(&mut g, p0);
        assert!(!g.units.contains(u) || g.units[u].death_delay || g.unit_is_dead(u), "the golem is used up");
        assert_eq!(g.map.plots[hill].improvement_type, g.d.ty::<ImprovementType>("IMPROVEMENT_CAIRN"));
    }

    /// A Cairn Golem walks to a hill of its own landmass, though one over the strait is nearer, and is
    /// trained only on the landmass of a site.
    #[test]
    fn a_cairn_golem_leaves_the_hill_over_the_sea() {
        let mut g = crate::testkit::two_landmass_game(4);
        let d = g.d;
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        g.players[p0].turn_active = true;
        let ours = g.player_init_city(p0, 8, 8, true, true);
        g.player_init_city(p1, 3, 5, true, true);
        g.player_init_city(p1, 14, 5, true, true);
        let hills = [(6, 5), (11, 5)].map(|(x, y)| g.map.plot_xy(x, y).expect("a plot"));
        for q in hills {
            assert_eq!(g.map.plots[q].owner, None, "the fixture: nobody's land");
            g.map.plots[q].plot_type = PlotType::PLOT_HILLS;
        }
        assert_eq!(cairn_sites(&g, p0), {
            let mut both = hills.to_vec();
            both.sort_unstable();
            both
        });
        let golem = d.t::<UnitType>("UNIT_CAIRN_GOLEM");
        // Training: with the hill over the sea alone there is nothing for a golem to do.
        g.team_set_has_tech(g.players[p0].team, d.units[golem].prereq_and_tech.expect("its card"), true, None, false, false);
        assert!(g.city_can_train(ours, golem, false, false, false, false));
        g.city_clear_order_queue(ours);
        g.map.plots[hills[0]].plot_type = PlotType::PLOT_LAND;
        train(&mut g, p0);
        assert_ne!(g.city_production_unit(ours), Some(golem));
        g.map.plots[hills[0]].plot_type = PlotType::PLOT_HILLS;
        train(&mut g, p0);
        assert_eq!(g.city_production_unit(ours), Some(golem));
        // Walking: from (9, 5) the hill over the sea is 2 plots away, ours 3.
        let u = g.player_init_unit(p0, golem, 9, 5, None, None);
        cairn_golems(&mut g, p0);
        assert!(g.units.contains(u) && g.map.xy(g.unit_plot(u)).0 < 9, "it walks west");
    }

    /// Sanctified Steel is worth more to a city that trains when the enemy fields the undead; the
    /// Shieldbearer only to a unit of the front row.
    #[test]
    fn sanctified_steel_and_the_shieldbearer_go_where_they_serve() {
        let (mut g, ours, theirs) = front();
        let steel = g.d.t::<BuildingType>("BUILDING_SANCTIFIED_STEEL");
        let before = building_value(&g, ours, steel, 0);
        assert!(before > 0);
        let skeleton = g.d.t::<UnitType>("UNIT_SKELETON");
        for _ in 0..3 {
            g.player_init_unit(PlayerId(1), skeleton, g.cities[theirs].x, g.cities[theirs].y, None, None);
        }
        assert!(building_value(&g, ours, steel, 0) > before, "undead to fight");
        let shield = g.d.t::<PromotionType>("PROMOTION_SHIELDBEARER");
        let axeman = g.d.t::<UnitType>("UNIT_AXEMAN");
        let archer = g.d.t::<UnitType>("UNIT_ARCHER");
        let (x, y) = (g.cities[ours].x, g.cities[ours].y);
        let a = g.player_init_unit(PlayerId(0), axeman, x, y, None, None);
        let b = g.player_init_unit(PlayerId(0), archer, x, y, None, None);
        assert!(promotion_value(&g, a, shield, 0) > 0);
        assert!(promotion_value(&g, b, shield, 0) < 0);
    }

    /// One Cairn for a foreign city: with it no second hill there is a site. And a golem that is all
    /// that defends our city stays.
    #[test]
    fn a_foreign_city_gets_one_cairn() {
        let (mut g, ours, theirs) = front();
        let p0 = PlayerId(0);
        let d = g.d;
        g.players[p0].turn_active = true;
        let (x, y) = (g.cities[theirs].x, g.cities[theirs].y);
        let hills = [(x - 2, y + 2), (x + 2, y - 2)].map(|(x, y)| g.map.plot_xy(x, y).unwrap());
        for q in hills {
            g.map.plots[q].plot_type = PlotType::PLOT_HILLS;
            g.plot_set_owner(q, None, false, false);
        }
        assert!(hills.iter().all(|q| cairn_sites(&g, p0).contains(q)));
        crate::testkit::remove_guards(&mut g);
        let u = g.player_init_unit(p0, d.t::<UnitType>("UNIT_CAIRN_GOLEM"), g.cities[ours].x, g.cities[ours].y, None, None);
        cairn_golems(&mut g, p0);
        assert_eq!(g.unit_plot(u), g.city_plot(ours), "the city's only defender");
        g.player_init_unit(p0, d.t::<UnitType>("UNIT_WARRIOR"), g.cities[ours].x, g.cities[ours].y, None, None);
        cairn_golems(&mut g, p0);
        assert_ne!(g.unit_plot(u), g.city_plot(ours), "on its way");
        g.map.plots[hills[0]].improvement_type = Some(d.t::<ImprovementType>("IMPROVEMENT_CAIRN"));
        assert!(cairn_sites(&g, p0).is_empty(), "that city has its Cairn");
    }

    /// Only the enemies we know of are counted: not one our sight does not reach, not one its stealth
    /// hides.
    #[test]
    fn enemies_we_do_not_see_are_not_counted() {
        let (mut g, _, _) = front();
        let (p0, d) = (PlayerId(0), g.d);
        let team = g.players[p0].team;
        let all = |g: &Game| foe_units(g, p0, |_| true);
        let u = g.player_init_unit(PlayerId(1), d.t::<UnitType>("UNIT_WARRIOR"), 9, 5, None, None);
        let q = g.unit_plot(u);
        let seen = all(&g);
        assert!(seen > 0 && g.plot_is_visible(q, team));
        g.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_HIDDEN"), true);
        assert_eq!(all(&g), seen - 1, "hidden");
        g.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_HIDDEN"), false);
        let far = g.map.plot_xy(17, 8).unwrap();
        g.plot_set_revealed(far, team, false, false, None, false);
        g.unit_set_xy(u, 17, 8, false);
        assert!(!g.plot_is_visible(far, team));
        assert_eq!(all(&g), seen - 1, "on land we never saw");
    }

    /// The Bastion in our city stands with the army gathered there, and joins no garrison.
    #[test]
    fn the_bastion_joins_the_army_and_not_the_garrison() {
        for army in [false, true] {
            let (mut g, _, _) = front();
            let (p0, d) = (PlayerId(0), g.d);
            let role = if army { UnitAIType::UNITAI_ATTACK } else { UnitAIType::UNITAI_CITY_DEFENSE };
            let axes: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(p0, d.t::<UnitType>("UNIT_AXEMAN"), 8, 5, Some(role), None)).collect();
            let grp = g.units[axes[0]].group;
            for &u in &axes[1..] {
                g.unit_join_group(u, grp, false);
            }
            let bastion = g.player_init_unit(p0, d.t::<UnitType>("UNIT_BASTION"), 8, 5, None, None);
            bastions(&mut g, p0);
            assert_eq!(g.units[bastion].group == grp, army);
        }
    }
}
