//! Marginal value of the things a research step makes usable. All previews borrow the
//! current game. `prior` is the set of other missing techs on the path to this step.

use super::*;
use ffh_core::city::production::Preview;

/// A thing that waits for a resource only the same discovery reveals counts one part in this many,
/// for the chance of finding a source ([`weapons`], [`prospected`]). Hidden deposits are never read.
pub(super) const PROSPECTING: i32 = 3;

/// The resource unit `u` needs that one of `techs` would reveal and none of our cities has: until
/// then the rules refuse the unit in every city (the Arquebus: Gunpowder, with Blasting Powder).
pub(super) fn prospected(g: &Game, p: PlayerId, u: UnitType, techs: &[TechType]) -> Option<BonusType> {
    let bonus = g.d.units[u].prereq_and_bonus?;
    let reveal = g.d.bonuses[bonus].tech_reveal?;
    let hidden = techs.contains(&reveal) && !g.team_is_has_tech(g.players[p].team, Some(reveal));
    (hidden && !g.players[p].cities.iter().any(|&c| g.city_has_bonus(c, bonus))).then_some(bonus)
}

/// The most a better civic of one category adds to a technology, in building points.
pub(super) const CIVIC_CAP: i32 = 2000;

pub(super) fn civics(ctx: &Ctx, t: TechType, prior: &[TechType]) -> i32 {
    let mut value = 0;
    // Civic points on the scale of building points, in full: a building's worth is quartered as its
    // hammers are still to be paid, and a civic costs none. Keep the per-option cap for categorical
    // priorities such as commissions during an upkeep crisis.
    ctx.civics.improvements(t, prior, |_, _, gain| value += (gain * crate::valuation::CIVIC_POINT).min(CIVIC_CAP));
    value
}

/// A metal made available to cities improves existing soldiers for free when they
/// visit (`unit_set_weapons`). Price only the increase over their present weapons.
/// If the same discovery reveals the metal, give partial prospecting value without
/// consulting hidden deposits. Otherwise require a visible source of our own.
pub(super) fn weapons(g: &Game, p: PlayerId, ctx: &Ctx, t: TechType) -> i32 {
    let d = g.d;
    let rules = &d.defines;
    let metals = [rules.weapon_req_bonus_tier1, rules.weapon_req_bonus_tier2, rules.weapon_req_bonus_tier3];
    let weapons = [rules.weapon_promotion_tier1, rules.weapon_promotion_tier2, rules.weapon_promotion_tier3];
    let strength = |promo: PromotionType| {
        let stats = &d.promotions[promo].stat_changes;
        stats[StatType::Attack.idx()].flat + stats[StatType::Defense.idx()].flat
    };
    let mut value = 0;
    for (i, metal) in metals.into_iter().enumerate() {
        let Some(b) = opt_from_i32::<BonusType>(metal) else { continue };
        let Some(promo) = opt_from_i32::<PromotionType>(weapons[i]) else { continue };
        if d.bonuses[b].tech_city_trade != Some(t) || g.players[p].cities.iter().any(|&c| g.city_has_bonus(c, b)) {
            continue;
        }
        let visible = ctx.plots.iter().any(|&q| g.map.plots[q].owner == Some(p) && g.plot_get_bonus_type(q, Some(ctx.team)) == Some(b));
        if !visible && d.bonuses[b].tech_reveal != Some(t) { continue; }
        let mut gains = Vec::new();
        for &id in &g.players[p].units {
            let u = &g.units[id];
            if u.death_delay || d.units[u.unit_type].weapon_tier <= i as i32 { continue; }
            let current = weapons.iter().copied().filter_map(opt_from_i32::<PromotionType>)
                .filter(|&w| u.has_promotion[w]).map(strength).max().unwrap_or(0);
            gains.push((strength(promo) - current).max(0));
        }
        // At most six soldiers returning to town soon, with the same pressure
        // weight as a new unit. Prospecting gets a third of a known deposit.
        gains.sort_unstable_by(|a, b| b.cmp(a));
        value += gains.iter().take(6).sum::<i32>() * (10 + 5 * ctx.pressure as i32) / if visible { 1 } else { PROSPECTING };
    }
    value
}

/// One national wonder can only pay once. Reserve slots for orders already underway.
fn copies(g: &Game, p: PlayerId, class: BuildingClassType) -> usize {
    let info = &g.d.building_classes[class];
    let team = g.players[p].team;
    let mut n = 6;
    if info.max_player_instances >= 0 {
        n = n.min(info.max_player_instances + info.extra_player_instances - g.player_get_building_class_count_plus_making(p, class));
    }
    if info.max_team_instances >= 0 {
        n = n.min(info.max_team_instances - g.team_get_building_class_count_plus_making(team, class));
    }
    if info.max_global_instances >= 0 {
        n = n.min(info.max_global_instances - g.building_class_created_count[class] - g.team_get_building_class_making(team, class));
    }
    n.max(0) as usize
}

/// The chance (percent) that a civilization that learns world wonder `b`'s technology now builds
/// it: 30 for the first to know it, 15 for the second, 10 for the third. Counted over 47 games: 27,
/// 16, 10, 9, 5 and 1 for the first to the sixth (docs/AI_LOG.md). The resources that speed it up
/// move the odds, as they decide the race: two thirds of the count with none of them, 4/3 with all.
pub(super) fn wonder_odds(g: &Game, p: PlayerId, b: BuildingType) -> i32 {
    let (have, most) = wonder_speed(g, p, b);
    let (team, barbarians) = (g.players[p].team, g.barbarian_team());
    let tech = g.d.buildings[b].prereq_and_tech;
    let rivals = g.team_ids().into_iter().filter(|&t| t != team && t != barbarians && g.team_is_alive(t) && g.team_is_has_tech(t, tech)).count() as i32;
    30 * (100 + have) / (100 + most / 2) / (1 + rivals)
}

/// The production percent `p`'s resources give building `b` (one in its borders and not connected
/// yet at half), and the most all of `b`'s resources give.
fn wonder_speed(g: &Game, p: PlayerId, b: BuildingType) -> (i32, i32) {
    let (mut have, mut most) = (0, 0);
    for (bonus, &n) in g.d.buildings[b].bonus_production_modifier.iter_enumerated().filter(|&(_, &n)| n > 0) {
        most += n;
        have += if g.player_has_bonus(p, bonus) {
            n
        } else if g.player_has_bonus_in_borders(p, bonus) {
            n / 2
        } else {
            0
        };
    }
    (have, most)
}

/// Value the same legal copies for the small lookahead estimate and the full score.
/// Do not give the happiness term to cities unable to house the building.
pub(super) fn buildings(g: &Game, p: PlayerId, t: TechType, extra: &[TechType], full: bool) -> i32 {
    values(g.d).tech_unlocks[t].buildings.iter().map(|&b| building(g, p, b, Preview { techs: extra, ..Default::default() }, full)).sum()
}

/// What building `b` is worth in the cities that could build it under `preview`.
pub(super) fn building(g: &Game, p: PlayerId, b: BuildingType, preview: Preview<'_>, full: bool) -> i32 {
    let d = g.d;
    let info = &d.buildings[b];
    let Some(class) = info.building_class_type else { return 0 };
    let limit = copies(g, p, class);
    if limit == 0 { return 0; }
    let content = g.players[p].cities.iter().all(|&c| g.city_is_no_unhappiness(c));
    let mut gains = Vec::new();
    for &c in &g.players[p].cities {
        if d.civ_building(g.city_civilization_type(c), class) != Some(b)
            || !crate::production::building_allowed(g, c, b) || !g.city_can_construct_preview(c, b, preview) {
            continue;
        }
        // What a player that ignores food, and cities that know no unhappiness, have no use for.
        let vals = values(d);
        let mut no_use = if g.players[p].ignore_food { vals.building_food_value[b] } else { 0 };
        let (here, everywhere) = crate::values::happiness_value(info);
        if g.city_is_no_unhappiness(c) { no_use += here; }
        if content { no_use += everywhere; }
        let mut gain = (vals.building_value[b] - no_use).max(0);
        if full && crate::production::is_world_wonder(d, b) {
            gain = gain.max(crate::production::building_value(g, c, b, 0)) * wonder_odds(g, p, b) / 100;
        } else if full {
            gain += crate::production::building_value(g, c, b, 0).max(0);
            if info.happiness > 0 && g.city_happy_level(c) <= g.city_unhappy_level(c, 0) {
                gain += info.happiness * 120 * 4;
            }
        }
        gains.push(gain);
    }
    gains.sort_unstable_by(|a, b| b.cmp(a));
    gains.iter().take(limit).sum::<i32>() / 4
}

/// What `faith`'s followers alone may train and build, in building points: its best soldier or
/// priest and each of its heroes over our troops of no religion, its buildings. A thing whose
/// technology is missing at `faith_share` of its worth.
///
/// A unit is worth the hammers its attack, defense or magic is above our best
/// (`code_effects::strength_hammers`), as the free units of a building are. Those we have or are
/// training count too: a religion does not lose its worth by giving what it promised.
pub(super) fn faith(g: &Game, p: PlayerId, ctx: &Ctx, faith: ReligionType) -> i32 {
    use crate::code_effects::{strength_hammers, HAMMER, UNIT_LIFE};
    let d = g.d;
    let ratings = |unit: &UnitInfo| [unit.attack_rating(), unit.defense_rating(), unit.stats.map_or(0, |s| s[StatType::Magic.idx()])];
    let mut have = [0; 3];
    let ours = g.players[p].units.iter().map(|&id| g.units[id].unit_type);
    for u in ours.chain(d.units.keys().filter(|&u| unit_available(g, p, u, &[]))) {
        let info = &d.units[u];
        if info.state_religion.is_some() || info.default_unit_ai_type == Some(UnitAIType::UNITAI_HERO) || info.production_cost <= 0 { continue; }
        for (h, r) in have.iter_mut().zip(ratings(info)) {
            *h = (*h).max(r);
        }
    }
    let mut value = 0;
    let mut best = 0;
    for u in d.units.keys().filter(|&u| d.units[u].state_religion == Some(faith)) {
        let info = &d.units[u];
        let Some(class) = info.unit_class_type else { continue };
        if info.domain_type != Some(DomainType::DOMAIN_LAND) || !info.fights() || info.production_cost <= 0
            || !g.player_offers_unit(p, u) {
            continue;
        }
        let gain = ratings(info).into_iter().zip(have).map(|(r, h)| strength_hammers(r) - strength_hammers(h)).max().unwrap_or(0);
        if gain <= 0 { continue; }
        let techs: Vec<TechType> = info.prereq_and_tech.into_iter().chain(info.prereq_and_techs.iter().copied()).collect();
        let (share, need) = faith_share(g, p, faith, ctx.rate, &techs);
        if share == 0 { continue; }
        // In hundredths of a unit: those that wait for a facility count less.
        let hero = info.default_unit_ai_type == Some(UnitAIType::UNITAI_HERO);
        let held = g.player_get_unit_class_count_plus_making(p, class) * 100;
        let more = capacity(g, p, u, Preview { techs: &need, faith: Some(faith), bonus: None }).map_or(0, |(n, wait)| n * 400 / (4 + wait));
        let copies = (held + more).min(if hero { 100 } else { 400 });
        let v = gain * copies / 100 * share / 100 * HAMMER / UNIT_LIFE;
        if hero { value += v } else { best = best.max(v) }
    }
    for b in d.buildings.keys().filter(|&b| d.buildings[b].state_religion == Some(faith)) {
        let info = &d.buildings[b];
        let techs: Vec<TechType> = info.prereq_and_tech.into_iter().chain(info.prereq_and_techs.iter().flatten().copied()).collect();
        let (share, need) = faith_share(g, p, faith, ctx.rate, &techs);
        if share > 0 {
            value += 4 * building(g, p, b, Preview { techs: &need, faith: Some(faith), bonus: None }, true) * share / 100;
        }
    }
    value + best
}

/// The upgrade AI in units.rs takes direct upgrades. Movement, position and
/// gold can change while we research. The unit line and level must already fit, also the level
/// below which the rules refuse an AI player's missionary (docs/AI_ONLY_RULES.md, A3 f).
fn veterans(g: &Game, p: PlayerId, u: UnitType, class: UnitClassType) -> i32 {
    let info = &g.d.units[u];
    if info.disable_upgrade_to { return 0; }
    g.players[p].units.iter().filter(|&&id| {
        let unit = &g.units[id];
        if unit.level < info.min_level || unit.death_delay || g.unit_is_city_guard(id) || g.unit_is_ai_missionary_novice(id) { return false; }
        let from = &g.d.units[unit.unit_type];
        let civ = from.upgrade_civ.unwrap_or_else(|| g.unit_get_civilization_type(id));
        g.d.civ_unit(civ, class) == Some(u) && from.upgrade_unit_class[class]
    }).take(4).count() as i32
}

/// Deployable copies and the shortest wait for a missing facility. Require one
/// city to meet all the conditions, including resources and local religion. A recruit comes only
/// from a city that offers it (`Game::city_offers_unit`, as `production::best_unit` asks).
fn capacity(g: &Game, p: PlayerId, u: UnitType, preview: Preview<'_>) -> Option<(i32, i32)> {
    let d = g.d;
    let info = &d.units[u];
    let class = info.unit_class_type?;
    let team = g.players[p].team;
    if info.prereq_and_tech.is_some_and(|t| !preview.techs.contains(&t) && !g.team_is_has_tech(team, Some(t))) {
        return None;
    }
    let k = &d.unit_classes[class];
    let mut n = 4;
    if k.max_global_instances >= 0 {
        n = n.min(k.max_global_instances - g.unit_class_created_count[class] - g.team_get_unit_class_making(team, class));
    }
    if k.max_team_instances >= 0 {
        n = n.min(k.max_team_instances - g.team_get_unit_class_count_plus_making(team, class));
    }
    if k.max_player_instances >= 0 {
        let left = k.max_player_instances - g.player_get_unit_class_count_plus_making(p, class);
        n = n.min(if k.hard_limit { left } else { left.max(1) });
    }
    if n <= 0 { return None; }
    if info.min_level > 0 {
        n = n.min(veterans(g, p, u, class));
        if n == 0 { return None; }
    }
    let mut wait = None;
    for &c in &g.players[p].cities {
        if info.min_level == 0 && !g.city_offers_unit(c, u) { continue; }
        if g.city_can_field_preview(c, u, preview, None) { return Some((n, 0)); }
        let Some(b) = crate::production::unit_building(d, g.city_civilization_type(c), info) else { continue };
        if g.city_can_field_preview(c, u, preview, Some(b)) {
            let turns = g.city_production_turns_left_building(c, b, 0);
            wait = Some(wait.unwrap_or(i32::MAX).min(turns));
        }
    }
    wait.map(|turns| (n, turns))
}

pub(crate) fn can_field(g: &Game, p: PlayerId, u: UnitType, extra: &[TechType]) -> bool {
    can_field_with(g, p, u, extra, None)
}

/// [`can_field`] if each of our cities had the resource `bonus` ([`prospected`]).
pub(super) fn can_field_with(g: &Game, p: PlayerId, u: UnitType, extra: &[TechType], bonus: Option<BonusType>) -> bool {
    capacity(g, p, u, Preview { techs: extra, faith: None, bonus }).is_some()
}

/// Keep one-off units out of the emergency defender and mass recruitment tests.
/// Value the improvement they offer over the troops we actually have in that arm.
/// A direct upgrade for our current troops can motivate a follow-up goal.
fn specialist(g: &Game, p: PlayerId, ctx: &Ctx, u: UnitType, extra: &[TechType]) -> (i32, bool) {
    let d = g.d;
    let info = &d.units[u];
    let Some(class) = info.unit_class_type else { return (0, false) };
    let k = &d.unit_classes[class];
    if info.domain_type != Some(DomainType::DOMAIN_LAND) || !info.fights() || info.production_cost <= 0
        || (k.max_player_instances < 0 && k.max_team_instances < 0 && k.max_global_instances < 0 && info.min_level == 0
            && info.prereq_religion.is_none() && info.state_religion.is_none() && info.default_unit_ai_type != Some(UnitAIType::UNITAI_HERO))
        || !g.player_offers_unit(p, u)
    {
        return (0, false);
    }
    let preview = Preview { techs: extra, ..Default::default() };
    // One whose resource the same discovery reveals (the Mithril Golem) counts a part.
    let found = || prospected(g, p, u, extra).and_then(|bonus| capacity(g, p, u, Preview { bonus: Some(bonus), ..preview }));
    let (n, wait, part) = match capacity(g, p, u, preview) {
        Some((n, wait)) => (n, wait, 1),
        None => {
            let Some((n, wait)) = found() else { return (0, false) };
            (n, wait, PROSPECTING)
        }
    };
    let upgrades = if info.min_level > 0 { n } else { veterans(g, p, u, class).min(n) };
    let ratings = |unit: &UnitInfo| {
        let magic = unit.stats.map_or(0, |s| s[StatType::Magic.idx()]);
        [unit.attack_rating() * (3 + unit.moves.max(1)) / 4, unit.defense_rating(), magic]
    };
    // A better attacker can be worth recruiting even if our best city defender
    // has higher defense. Compare each role separately, as for ordinary troops.
    // An upgrade-only unit competes with the troops that could become one.
    let mut best = if info.min_level > 0 { [0; 3] } else { [(ctx.best_attack / 10) as i32, (ctx.best_defense / 10) as i32, 0] };
    for &id in &g.players[p].units {
        let other = &d.units[g.units[id].unit_type];
        let comparable = if info.min_level > 0 {
            other.upgrade_unit_class[class] && g.units[id].level >= info.min_level
        } else {
            other.unit_combat_type == info.unit_combat_type
        };
        if !comparable || other.production_cost <= 0 || g.unit_is_city_guard(id) { continue; }
        for (have, rating) in best.iter_mut().zip(ratings(other)) {
            *have = (*have).max(rating);
        }
    }
    let gain: i32 = ratings(info).into_iter().zip(best).map(|(new, old)| (new - old).max(0)).sum();
    // Each direct upgrade improves a different soldier. Count only the copies
    // we have room for. Without an upgrade candidate the first new recruit
    // gets a quarter of a ready upgrade, rising to half with room for four.
    let per_unit = gain * (10 + 5 * ctx.pressure as i32);
    let value = if upgrades > 0 { per_unit * upgrades } else { per_unit * (n + 2) / 12 };
    let value = value * 4 / (4 + wait) / part;
    (value, upgrades > 0)
}

/// The best new specialist, not the sum of mutually competing uses of the same
/// veterans, cities and resources.
pub(super) fn specialists(g: &Game, p: PlayerId, ctx: &Ctx, t: TechType, extra: &[TechType], follow_up: bool) -> i32 {
    values(g.d).tech_unlocks[t].units.iter().filter_map(|&u| {
        let (v, fits) = specialist(g, p, ctx, u, extra);
        (!follow_up || (fits && g.d.units[u].tier >= 4)).then_some(v)
    }).max().unwrap_or(0)
}

/// Once the basic economy and military are in place, compare short routes to
/// upgrades our field force can use. Recompute after every discovery or loss.
pub(super) fn follow_up(g: &Game, p: PlayerId, ctx: &Ctx) -> Option<(TechType, i64)> {
    let mut best = None;
    let mut high = 0;
    for t in g.d.techs.keys() {
        if g.team_is_has_tech(ctx.team, Some(t)) || !values(g.d).tech_unlocks[t].units.iter().any(|&u| g.d.units[u].tier >= 4) {
            continue;
        }
        let Some(path) = crate::tech_plan::path(g, p, t) else { continue };
        if path.techs.len() > 3 { continue; }
        let turns = (path.left + ctx.rate as i64 - 1) / ctx.rate as i64;
        if g.armageddon_turns_left().is_some_and(|left| turns >= i64::from(left)) { continue; }
        let benefit = specialists(g, p, ctx, t, &path.techs, true);
        let score = i64::from(benefit) * 1000 / (turns + 4);
        if score > high {
            high = score;
            best = Some((t, i64::from(benefit)));
        }
    }
    best
}
