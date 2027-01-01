//! The AI's use of the economy and content batch of cards (docs/CARDS.md, section 5). Ad hoc, as a
//! rules change's AI may be (CLAUDE.md, "AI changes"): each card's content is used where an expert
//! would see it pay.
//!
//! - Buildings ([`building_value`]): the Beast Market where an animal beats the city's best
//!   attacker; the Elemental Foundry, the Spire of the Archmagi and Agares's Well in
//!   the top production city that can use them; the Font of Rebirth near the front; Maponos's
//!   Cradle while city sites are free. (The Academy of War's land and the Admiralty's sea
//!   experience, the Cradle's food and the Pioneers' work rate are valued by the generic code.)
//! - Choices: a Spire caster's sphere ([`choose_free_promotion`], `magic::sphere_value`); the
//!   Well's mana ([`choose_free_bonus`], `mana::node_value`).
//! - Civics ([`civic_value`]): Gold Standard for a rich empire at war, Magocracy for a leader
//!   who favours mages (its prices are `empire::city_value`'s, by the unit in training), Stoicism by
//!   the war weariness it removes.
//! - Muster ([`process_value`]): an idle city with units, at war or preparing one.
//! - The Paymaster ([`production`], [`unit`]): one, trained at war; it follows the largest stack
//!   and buys the strongest enemy unit next to it that the treasury can spare (above the reserve
//!   `empire::hurry` keeps).
//! - Mana Grafting ([`unit`]): a caster on a node of a type the empire has several of grafts it
//!   into the type worth most.
//! - Trading Posts ([`turn`]): a worker claims the best free site near our cities (a resource we
//!   lack, a unique feature, mana), improves the resource and builds the road home.

use std::sync::OnceLock;

use ffh_core::defs::MOVE_IGNORE_DANGER;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::SpellTarget;
use ffh_data::*;

use crate::production::Choice;
use crate::units::{alive, move_to, push, skip};
use crate::view::View;

/// The cards' type names, looked up once.
struct Names {
    paymaster: Option<UnitClassType>,
    buy_out: Option<SpellType>,
    trading_post_build: Option<BuildType>,
    trading_post: Option<ImprovementType>,
    adept: Option<UnitCombatType>,
}

fn names(d: &GameData) -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| Names {
        paymaster: d.ty::<UnitClassType>("UNITCLASS_PAYMASTER"),
        buy_out: d.ty::<SpellType>("SPELL_BUY_OUT"),
        trading_post_build: d.ty::<BuildType>("BUILD_TRADING_POST"),
        trading_post: d.ty::<ImprovementType>("IMPROVEMENT_TRADING_POST"),
        adept: d.ty::<UnitCombatType>("UNITCOMBAT_ADEPT"),
    })
}

/// `times` the gold a player keeps aside (as `empire::hurry`'s reserve), on top of what its
/// civilization keeps (the Khazad's vault level), which counts once.
fn reserve(g: &Game, p: PlayerId, times: i32) -> i32 {
    times * (30 + 5 * g.players[p].cities.len() as i32) + crate::ext::gold_floor(g, p)
}

fn at_war(g: &Game, p: PlayerId) -> bool {
    crate::production::civ_enemies_at_war(g, p) || crate::diplomacy::preparing_target(g, g.players[p].team).is_some()
}

// ---------------------------------------------------------------------------------------------
// The turn: Trading Posts.

/// Once a turn, after the empire decisions ([`crate::ext::content_turn`]).
pub fn turn(g: &mut Game, v: &View) {
    trading_posts(g, v);
    // A Paymaster in a stack (not its head) buys too.
    buyers(g, v.p);
}

/// Each Paymaster of `p` buys ([`buy_out`]).
fn buyers(g: &mut Game, p: PlayerId) {
    let d = g.d;
    let Some(class) = names(d).paymaster else { return };
    for u in g.players[p].units.clone() {
        if g.units.contains(u) && d.units[g.units[u].unit_type].unit_class_type == Some(class) {
            buy_out(g, p, u);
        }
    }
}

/// The Paymaster `u` of `p` buys the strongest enemy unit next to it that the treasury can spare
/// (keeping the reserve). True when it bought one.
fn buy_out(g: &mut Game, p: PlayerId, u: UnitId) -> bool {
    let d = g.d;
    let Some(spell) = names(d).buy_out else { return false };
    if g.units[u].has_casted || g.unit_plot_opt(u).is_none() {
        return false;
    }
    let gold = g.players[p].gold;
    let keep = reserve(g, p, 1);
    let best = g
        .unit_buy_out_targets(u)
        .into_iter()
        .filter(|&t| g.unit_buy_out_price(t).is_some_and(|price| gold - price >= keep))
        .max_by_key(|&t| (g.unit_attack_rating(t) * 10 + g.units[t].experience, std::cmp::Reverse(t)));
    let Some(t) = best else { return false };
    if !g.unit_can_cast_at(u, spell, SpellTarget::Unit(t)) {
        return false;
    }
    crate::trace!(g, p, "paymaster buys {} for {}", d.units[g.units[t].unit_type].base.type_, g.unit_buy_out_price(t).unwrap_or(0));
    g.unit_cast_at(u, spell, SpellTarget::Unit(t));
    true
}

/// What a Trading Post at `site` would claim for `p`: resources we lack (more for one a worker
/// can improve), unique features, mana. 0 for a site with nothing. A resource under the post itself
/// counts nothing: the post does not connect it, and its improvement would end the claim.
fn post_site_value(g: &Game, p: PlayerId, site: PlotIdx) -> i32 {
    let d = g.d;
    let team = g.players[p].team;
    let (x, y) = g.map.xy(site);
    let mut v = 0;
    for dx in -1..=1 {
        for dy in -1..=1 {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            let pl = &g.map.plots[q];
            if g.plot_is_water(q) || pl.owner.is_some() && q != site {
                continue;
            }
            if let Some(imp) = pl.improvement_type {
                if d.improvements[imp].unique {
                    v += 500;
                }
            }
            if q == site {
                continue;
            }
            let Some(b) = g.plot_get_bonus_type(q, Some(team)) else { continue };
            if crate::mana::is_mana(d, b) || d.bonuses[b].base.type_ == "BONUS_MANA" {
                v += if g.player_has_bonus(p, b) || crate::mana::outlawed(g, p, b) { 100 } else { 300 };
            } else if improvable(g, p, q, b).is_some() {
                // (A resource the player has no use for is worth its bare value.)
                let (spare, any) = if g.player_bonus_is_useless(p, b) { (0, 0) } else { (40, 100) };
                v += if g.player_has_bonus(p, b) { spare } else { any + g.player_ai_bonus_val(p, b, 1).min(400) };
            }
        }
    }
    v
}

/// A worker's build that would connect resource `b` on plot `q` for `p` (its improvement trades
/// the resource and suits the plot), if any.
fn improvable(g: &Game, p: PlayerId, q: PlotIdx, b: BonusType) -> Option<BuildType> {
    let d = g.d;
    let team = g.players[p].team;
    d.builds.keys().find(|&bu| {
        let info = &d.builds[bu];
        crate::workers::worker_build(d, bu)
            && info.improvement.is_some_and(|imp| d.improvements[imp].improvement_bonus[b].bonus_trade && g.plot_can_have_improvement(q, imp, Some(team), false))
            && g.team_is_has_tech(team, info.tech_prereq)
    })
}

/// A Trading Post job every 10 turns: the best free site a worker of ours reaches within 15 turns
/// (its value per turn of the trip), at most three posts; then the claimed resource's improvement
/// and the road to our nearest city.
fn trading_posts(g: &mut Game, v: &View) {
    let d = g.d;
    let n = names(d);
    let (Some(build), Some(post)) = (n.trading_post_build, n.trading_post) else { return };
    let p = v.p;
    let team = g.players[p].team;
    if !d.builds[build].tech_prereq.is_some_and(|t| g.team_is_has_tech(team, Some(t))) || (g.game_turn() + p.0 as i32) % 10 != 0 {
        return;
    }
    if g.players[p].improvement_count[post] >= 3 {
        return;
    }
    // One post at a time: a worker with the job (on its way or building) keeps it.
    let ordered = |grp: GroupId| g.groups[grp].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_BUILD && m.data1 == build.i());
    if g.players[p].groups.iter().any(|&grp| alive(g, grp) && ordered(grp)) {
        return;
    }
    // The idle workers (alone in their group, with nothing ordered), at most four, by id. (A worker
    // the governed civics automate is ours to move as any: the AI is its automation.)
    let mut workers: Vec<UnitId> = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_WORKER) && g.d.units[g.units[u].unit_type].builds[build])
        .filter(|&u| g.units[u].group.is_some_and(|grp| g.groups.contains(grp) && g.groups[grp].units.len() == 1 && g.group_ready_to_move(grp, true)))
        .collect();
    workers.sort_unstable();
    workers.truncate(4);
    let mut flood = crate::reach::Flood::default();
    let mut found: Vec<(std::cmp::Reverse<i64>, UnitId, PlotIdx)> = Vec::new();
    for &u in &workers {
        for r in flood.run(g, u, 15, false) {
            let q = r.plot;
            if v.danger_at(q) > 0 || !g.player_can_build(p, q, build, false) {
                continue;
            }
            let value = post_site_value(g, p, q);
            if value < 300 {
                continue;
            }
            let score = value as i64 * 100 / (r.turns as i64 + 3);
            found.push((std::cmp::Reverse(score), u, q));
        }
    }
    // The best site its worker has a way to (danger aside): the flood crosses unknown land the rules may
    // refuse. All are asked, since those behind one barrier lie side by side; after a refusal only those
    // on the ground joined to the worker's plot get a search.
    found.sort_unstable();
    let mut grounds: Vec<(PlotIdx, Vec<bool>)> = Vec::new();
    let mut way = |u: UnitId, q: PlotIdx| {
        let here = g.unit_plot(u);
        let Some(grp) = g.units[u].group else { return false };
        if here == q {
            return true;
        }
        let known = grounds.iter().find(|(from, _)| *from == here);
        if known.is_some_and(|(_, ground)| !ground[q.idx()]) {
            return false;
        }
        let asked = known.is_some();
        let found = g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some();
        if !found && !asked {
            grounds.push((here, crate::naval::ship_waters(g, grp, here)));
        }
        found
    };
    let Some((std::cmp::Reverse(score), u, site)) = found.into_iter().find(|&(_, u, q)| way(u, q)) else { return };
    let Some(grp) = g.units[u].group else { return };
    let (sx, sy) = g.map.xy(site);
    crate::trace!(g, p, "trading post at {:?} (score {score}; {} built) by worker {:?}", (sx, sy), g.players[p].improvement_count[post], u);
    let start = g.unit_plot(u);
    if start != site {
        move_to(g, grp, site, 0);
        // (A move the path finder refuses leaves the worker to its usual jobs.)
        if !alive(g, grp) || g.groups[grp].mission_queue.is_empty() && g.unit_plot(u) == start {
            return;
        }
    }
    push(g, grp, MissionType::MISSION_BUILD, build.i(), -1, 0, true);
    // Then the best resource it claims (not on the post's own plot), and the road home.
    let mut target: Option<(i32, PlotIdx, BuildType)> = None;
    for dx in -1..=1 {
        for dy in -1..=1 {
            let Some(q) = g.plot_xy(sx, sy, dx, dy) else { continue };
            if q == site {
                continue;
            }
            let Some(b) = g.plot_get_bonus_type(q, Some(team)) else { continue };
            if g.player_has_bonus(p, b) {
                continue;
            }
            if let Some(bu) = improvable(g, p, q, b) {
                let val = g.player_ai_bonus_val(p, b, 1);
                if target.map_or(true, |(tv, _, _)| val > tv) {
                    target = Some((val, q, bu));
                }
            }
        }
    }
    if let Some((_, q, bu)) = target {
        let (qx, qy) = g.map.xy(q);
        push(g, grp, MissionType::MISSION_MOVE_TO, qx, qy, 0, true);
        push(g, grp, MissionType::MISSION_BUILD, bu.i(), -1, 0, true);
    }
    if let Some(city) = crate::units::nearest_city(g, p, site) {
        let (cx, cy) = (g.cities[city].x, g.cities[city].y);
        push(g, grp, MissionType::MISSION_ROUTE_TO, cx, cy, 0, true);
    }
    // An idle group starts its turn flagged to re-plan (`group_do_turn`); these orders are its
    // plan (`units::play` would clear them).
    if alive(g, grp) {
        g.groups[grp].force_update = false;
    }
}

// ---------------------------------------------------------------------------------------------
// Units: the Paymaster.

/// A group this module moves itself (before the role's code): true when handled.
pub fn unit(g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
    let d = g.d;
    let n = names(d);
    let info = &d.units[g.units[head].unit_type];
    if n.paymaster.is_some() && info.unit_class_type == n.paymaster {
        paymaster(g, v, grp, head);
        return true;
    }
    false
}

/// The Paymaster buys ([`buy_out`]), else walks with our largest stack in the field that he has a way
/// to (danger aside), else waits in the capital, or in the nearest city he has a way to.
fn paymaster(g: &mut Game, v: &View, grp: GroupId, u: UnitId) {
    let p = v.p;
    if buy_out(g, p, u) {
        if alive(g, grp) && g.group_ready_to_move(grp, true) {
            skip(g, grp);
        }
        return;
    }
    // Our largest stack of fighters outside our cities.
    let here = g.unit_plot(u);
    let mut stacks: Vec<(std::cmp::Reverse<usize>, PlotIdx)> = Vec::new();
    for &og in &g.players[p].groups {
        if og == grp || !alive(g, og) {
            continue;
        }
        let head = g.groups[og].units[0];
        let q = g.unit_plot(head);
        if g.map.plots[q].plot_city.is_some() {
            continue;
        }
        let fighters = g.groups[og].units.iter().filter(|&&x| g.unit_can_fight(x)).count();
        if fighters >= 3 {
            stacks.push((std::cmp::Reverse(fighters), q));
        }
    }
    stacks.sort();
    stacks.dedup();
    // (He cannot fight: without the flag the rules refuse him every plot an enemy can strike, and that is
    // where the stack he buys for stands.)
    let stack = stacks.into_iter().map(|(_, q)| q).take(8).find(|&q| q == here || g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some());
    let capital = || g.player_get_capital_city(p).map(|c| g.city_plot(c)).filter(|&q| crate::naval::has_way(g, grp, q));
    let target = stack.map(|q| (q, MOVE_IGNORE_DANGER)).or_else(|| capital().map(|q| (q, 0)));
    match target {
        Some((q, _)) if q == here => {}
        Some((q, flags)) => move_to(g, grp, q, flags),
        None => {
            crate::units::walk_to_a_city(g, grp, here);
        }
    }
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
}

// ---------------------------------------------------------------------------------------------
// Production, buildings, civics, processes.

/// The Paymaster: one, at war or preparing one, in our top production city, with gold to use it.
pub fn production(g: &Game, c: CityId, threat: i32, war: bool) -> Option<Choice> {
    let d = g.d;
    let p = g.cities[c].owner;
    let class = names(d).paymaster?;
    if !war || threat > 0 || g.players[p].gold < reserve(g, p, 4) {
        return None;
    }
    if g.player_get_unit_class_count_plus_making(p, class) > 0 {
        return None;
    }
    let civ = g.player_get_civilization_type(p)?;
    let unit = d.civ_unit(civ, class)?;
    if !g.city_can_train(c, unit, false, false, false, false) || !crate::production::top_production_city(g, c, |o| g.city_can_train(o, unit, false, false, false, false)) {
        return None;
    }
    Some(Choice::Train(unit, UnitAIType::UNITAI_RESERVE))
}

/// One hammer a turn on `production::building_value`'s scale.
const HAMMER: i32 = 150;

/// What the cards' buildings are worth beyond their data (added to `production::building_value`).
pub fn building_value(g: &Game, c: CityId, b: BuildingType, v: i32) -> i32 {
    let d = g.d;
    let info = &d.buildings[b];
    let p = g.cities[c].owner;
    let mut v = v;
    let top = || crate::production::top_production_city(g, c, |o| g.city_can_construct(o, b, false, false, false));
    // The Beast Market, the Elemental Foundry: the units it lets the city train.
    if !info.train_units.is_empty() {
        let best_now = crate::production::best_unit(g, c, crate::production::Role::Attack).map_or(0, |u| crate::view::type_attack_power(d, u));
        let mut gain = 0;
        for t in &info.train_units {
            if t.bonus.is_some_and(|bn| !g.player_has_bonus(p, bn)) {
                continue;
            }
            // (A strength point of a better attacker, in `type_attack_power`'s hundredths, as a
            // hammer a turn.)
            let power = crate::view::type_attack_power(d, t.unit);
            if power > best_now {
                gain = gain.max((power - best_now) * HAMMER / 100);
            }
        }
        // Two training cities are enough: a third at a quarter; a national one in our top city.
        let have = info.building_class_type.map_or(0, |k| g.players[p].cities.iter().filter(|&&o| g.city_is_has_building_class(o, k)).count());
        let national = info.building_class_type.is_some_and(|k| d.building_classes[k].max_player_instances > 0);
        if (national && !top()) || have >= 2 {
            gain /= 4;
        }
        // Animals are an early army ("before bronze"): none once the early game is over.
        if info.train_units.iter().all(|t| d.units[t.unit].animal) && crate::research::late_game(g, p) {
            gain = 0;
        }
        v += if at_war(g, p) { gain } else { gain / 2 };
    }
    // The Spire of the Archmagi: a sphere for every caster trained there.
    if !info.free_promotion_choices.is_empty() {
        let casters = g.players[p].units.iter().filter(|&&u| g.unit_get_unit_combat_type(u) == names(d).adept).count() as i32;
        let spheres = info.free_promotion_choices.iter().filter(|&&pr| d.promotions[pr].bonus_prereq.is_some_and(|bn| g.player_has_bonus(p, bn))).count() as i32;
        if spheres > 0 && top() {
            v += (2 + casters.min(8)) * 60 + spheres * 30;
        }
    }
    // Agares's Well: the best mana node it can be.
    if !info.free_bonus_choices.is_empty() {
        let best = info.free_bonus_choices.iter().map(|&bn| crate::mana::node_value(g, p, bn)).max().unwrap_or(0);
        v += best.max(0);
    }
    // The Font of Rebirth: near the front.
    if info.rebirth_range > 0 {
        let plot = g.city_plot(c);
        let threat = crate::production::local_threat(g, p, plot, info.rebirth_range + 2);
        v += if threat > 0 { 400 } else if at_war(g, p) { 200 } else { 40 };
    }
    // Maponos's Cradle: free settlers while land is free.
    if info.free_unit_turns > 0 {
        v += if g.city_free_site_near(c, ffh_core::ffh::cards::economy::FREE_UNIT_SITE_RANGE) { 600 } else { 150 };
    }
    v
}

/// What the cards' civics are worth beyond the generic terms (added to `empire::civic_value`).
pub fn civic_value(g: &Game, p: PlayerId, civic: CivicType, v: i32) -> i32 {
    let d = g.d;
    let info = &d.civics[civic];
    let pl = &g.players[p];
    let n_cities = pl.cities.len() as i32;
    let mut v = v;
    // Gold Standard: units bought at a flat rate whatever the Labor civic (`unit_rush_gold`),
    // cheaper than the Labor civics' gold hurry.
    if info.unit_rush_gold > 0 {
        let cheaper = d.hurries.keys().filter(|&o| g.player_can_hurry(p, o) && d.hurries[o].gold_per_production > 0).map(|o| d.hurries[o].gold_per_production).min();
        let rich = pl.gold > reserve(g, p, 6);
        let gain = match cheaper {
            Some(rate) if rate <= info.unit_rush_gold => 0,
            Some(_) => 150,
            None => 400,
        };
        v += if rich && at_war(g, p) { gain + pl.gold / 10 } else if rich { gain / 2 } else { -100 };
    }
    // Magocracy: a leader who favours mages (none in the data today). What it does to the price of units is
    // `empire::city_value`'s, on the unit in training: the army we have is paid for.
    let unit_prices = info.unit_cost_modifier != 0 || !info.unit_combat_cost_modifiers.is_empty();
    if unit_prices && pl.personality_type.is_some_and(|l| d.leader_heads[l].ai_value_mage > 100) {
        v += 200;
    }
    // Stoicism: war weariness without unhappiness.
    if info.no_war_weariness {
        let anger = pl.war_weariness_percent_anger;
        v += anger * n_cities / 5 + if at_war(g, p) { 60 * n_cities } else { 0 };
    }
    v
}

/// What Muster (`production_to_experience`) is worth in city `c`, on `production::decide`'s
/// process scale (research at 50% is 100): with two units or more to drill, at war or preparing
/// one, more than research; 0 otherwise.
pub fn process_value(g: &Game, c: CityId, pr: ProcessType) -> i32 {
    if g.d.processes[pr].production_to_experience <= 0 {
        return 0;
    }
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let units = g.map.plots[plot].units.iter().filter(|&&u| g.units[u].owner == p && g.unit_can_fight(u) && g.unit_can_acquire_promotion_any(u)).count();
    if units >= 2 && at_war(g, p) {
        150
    } else {
        0
    }
}

// ---------------------------------------------------------------------------------------------
// Choices.

/// The Spire of the Archmagi: the sphere worth most to a fresh caster (`magic::sphere_value`).
pub fn choose_free_promotion(g: &Game, p: PlayerId, options: &[PromotionType]) -> Option<PromotionType> {
    options.iter().copied().max_by_key(|&pr| (crate::magic::sphere_value(g, p, pr), std::cmp::Reverse(pr)))
}

/// Agares's Well: the mana node worth most (`mana::node_value`).
pub fn choose_free_bonus(g: &Game, p: PlayerId, options: &[BonusType]) -> Option<BonusType> {
    options.iter().copied().max_by_key(|&b| (crate::mana::node_value(g, p, b), std::cmp::Reverse(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gold of the Khazad's vault level is kept once: four reserves above it train a Paymaster.
    #[test]
    fn the_vaults_gold_is_kept_once_by_the_paymaster() {
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_KHAZAD"]);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 4, 5, true, true);
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_CARD_PAYMASTER"), true, Some(p), false, false);
        let paymaster = d.t::<UnitType>("UNIT_PAYMASTER");
        assert!(g.city_can_train(c, paymaster, false, false, false, false));
        // One city: from 500 gold the vault overflows, the highest level; the reserve is 35.
        g.players[p].gold = 500 + 4 * 35;
        assert_eq!(production(&g, c, 0, true), Some(Choice::Train(paymaster, UnitAIType::UNITAI_RESERVE)));
        g.players[p].gold -= 1;
        assert_eq!(production(&g, c, 0, true), None);
    }

    /// The Paymaster, who cannot fight, joins the stack also where an enemy can strike it, instead of
    /// going home.
    #[test]
    fn a_paymaster_joins_a_stack_near_the_enemy() {
        let mut g = crate::testkit::one_landmass_game(35);
        let (d, p, them) = (g.d, PlayerId(0), PlayerId(1));
        g.player_init_city(p, 4, 5, true, true);
        let (t0, t1) = (g.players[p].team, g.players[them].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        g.players[p].turn_active = true;
        let axes: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(p, d.t::<UnitType>("UNIT_AXEMAN"), 11, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let stack = g.units[axes[0]].group;
        for &u in &axes[1..] {
            g.unit_join_group(u, stack, false);
        }
        g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 12, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let u = g.player_init_unit(p, d.t::<UnitType>("UNIT_PAYMASTER"), 7, 5, Some(UnitAIType::UNITAI_RESERVE), None);
        let grp = g.units[u].group.unwrap();
        assert!(!crate::naval::has_way(&g, grp, g.unit_plot(axes[0])), "refused for the danger");
        let v = View::new(&g, p);
        paymaster(&mut g, &v, grp, u);
        assert!(g.units[u].x > 7, "toward the stack, not home");
    }

    /// The best Trading Post sites lie side by side behind peaks: a worker goes to the lesser one it has
    /// a way to.
    #[test]
    fn a_trading_post_site_without_a_way_hides_no_other() {
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_BANNOR"]);
        let (d, p) = (g.d, PlayerId(0));
        g.player_init_city(p, 8, 5, true, true);
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_CARD_TRADING_POST"), true, Some(p), false, false);
        g.players[p].turn_active = true;
        let workers: Vec<UnitId> = (0..4).map(|_| g.player_init_unit(p, d.t::<UnitType>("UNIT_WORKER"), 8, 5, Some(UnitAIType::UNITAI_WORKER), None)).collect();
        // Two unique features in the east, one in the west.
        let feature = d.improvements.keys().find(|&i| d.improvements[i].unique).unwrap();
        for (x, y) in [(13, 5), (13, 6), (4, 5)] {
            let q = g.map.plot_xy(x, y).unwrap();
            g.map.plots[q].improvement_type = Some(feature);
        }
        crate::testkit::hidden_peaks(&mut g, p, 11);
        let value = |g: &Game, x: i32, y: i32| post_site_value(g, p, g.map.plot_xy(x, y).unwrap());
        assert!(value(&g, 12, 5) >= 2 * value(&g, 5, 5) && value(&g, 5, 5) >= 300);
        while g.game_turn() % 10 != 0 {
            g.set_game_turn(g.game_turn() + 1);
        }
        let mut v = View::new(&g, p);
        v.analyze(&g);
        trading_posts(&mut g, &v);
        assert!(workers.iter().any(|&u| g.units[u].x < 8), "a worker sets out for the western site");
    }

    /// A Trading Post is worth the resource beside it, not the one it stands on.
    #[test]
    fn a_trading_post_is_not_for_the_resource_under_it() {
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_BANNOR"]);
        let (d, p) = (g.d, PlayerId(0));
        g.player_init_city(p, 4, 5, true, true);
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_AGRICULTURE"), true, Some(p), false, false);
        let corn = g.map.plot_xy(10, 5).unwrap();
        g.plot_set_bonus_type(corn, Some(d.t::<BonusType>("BONUS_CORN")));
        assert!(g.map.plots[corn].owner.is_none());
        assert!(post_site_value(&g, p, g.map.plot_xy(11, 5).unwrap()) >= 100);
        assert_eq!(post_site_value(&g, p, corn), 0);
    }

    /// Iron nobody knows of yet makes no Trading Post site, and a worker is not sent to mine it.
    #[test]
    fn a_trading_post_knows_no_hidden_resource() {
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_BANNOR"]);
        let (d, p) = (g.d, PlayerId(0));
        g.player_init_city(p, 4, 5, true, true);
        let team = g.players[p].team;
        for t in ["TECH_MINING", "TECH_CRAFTING"] {
            g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(p), false, false);
        }
        let (iron, site) = (g.map.plot_xy(10, 5).unwrap(), g.map.plot_xy(11, 5).unwrap());
        g.plot_set_plot_type(iron, PlotType::PLOT_HILLS, false);
        let metal = d.t::<BonusType>("BONUS_IRON");
        g.plot_set_bonus_type(iron, Some(metal));
        assert!(g.plot_get_bonus_type(iron, Some(team)).is_none());
        assert_eq!(post_site_value(&g, p, site), 0);
        // A unique feature makes it a site all the same: the worker mines the iron once it is known.
        g.team_set_has_tech(team, d.t::<TechType>("TECH_CARD_TRADING_POST"), true, Some(p), false, false);
        let feature = d.improvements.keys().find(|&i| d.improvements[i].unique).unwrap();
        let q = g.map.plot_xy(12, 5).unwrap();
        g.map.plots[q].improvement_type = Some(feature);
        g.players[p].turn_active = true;
        while g.game_turn() % 10 != 0 {
            g.set_game_turn(g.game_turn() + 1);
        }
        for known in [false, true] {
            let mut g = g.scratch_copy();
            if known {
                g.team_set_has_tech(team, d.bonuses[metal].tech_reveal.unwrap(), true, Some(p), false, false);
            }
            assert!(post_site_value(&g, p, site) > 0);
            let workers: Vec<UnitId> = (0..4).map(|_| g.player_init_unit(p, d.t::<UnitType>("UNIT_WORKER"), 4, 5, Some(UnitAIType::UNITAI_WORKER), None)).collect();
            let mut v = View::new(&g, p);
            v.analyze(&g);
            trading_posts(&mut g, &v);
            let sent: Vec<UnitId> = workers.into_iter().filter(|&u| g.units[u].x > 4).collect();
            assert!(!sent.is_empty(), "a worker sets out");
            let mines = sent.iter().any(|&u| g.groups[g.units[u].group.unwrap()].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_MOVE_TO && (m.data1, m.data2) == (10, 5)));
            assert_eq!(mines, known);
        }
    }
}
