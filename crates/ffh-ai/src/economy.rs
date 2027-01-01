//! Economy estimates shared by production, the sliders and disbanding: what one more unit
//! costs per turn and whether the empire can carry it at a decent research rate.
//!
//! FfH unit support (C++ `CvPlayer::calculateUnitCost`): units beyond the free ones (handicap,
//! civics, population) cost `getGoldPerUnit` (+ `getGoldPerMilitaryUnit` for military
//! units), scaled by the handicap and AI percentages, then by inflation. An AI that keeps
//! training units it cannot pay for ends with its research slider at zero and nothing left to
//! build but more units; production asks [`can_afford_unit`] before every optional unit.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// Gold per turn (x100) one more unit would cost in ordinary support: 0 while free unit slots
/// remain. Without the soldiers' upkeep curve ([`field_soldier_cost_x100`]): what a further
/// defender costs, whose garrison the curve leaves out (one squad a city, docs/MUSTER.md).
pub fn marginal_unit_cost_x100(g: &Game, p: PlayerId, military: bool) -> i32 {
    let pl = &g.players[p];
    let b = g.player_calculate_unit_cost_breakdown(p);
    let mut raw = 0;
    // (City guards are free, docs/SIEGES.md: the rules count one free unit per guard, so they
    // stand on both sides here; and they are no military units.)
    // For a further soldier, an unused civic allowance absorbs the next ordinary charge.
    let sponsored = military && b.supported_soldiers < b.soldier_support_limit;
    if pl.num_units() >= b.free_units && !sponsored {
        raw += pl.gold_per_unit;
    }
    if military && pl.num_military_units >= b.free_military_units {
        raw += pl.gold_per_military_unit;
    }
    if raw <= 0 {
        return 0;
    }
    charged_x100(g, p, raw)
}

/// `raw` gold a turn of unit support as player `p` pays it, x100: at the handicap's percentages
/// (`Game::player_unit_cost_with_soldier_support`) and with inflation. Nothing while its army is free
/// (the Infernals holding Carcosa).
fn charged_x100(g: &Game, p: PlayerId, raw: i32) -> i32 {
    if g.player_army_is_free(p) {
        return 0;
    }
    let mut cost = raw * 100;
    if let Some(level) = g.player_get_handicap_type(p) {
        cost = cost * g.d.handicaps[level].unit_cost_percent / 100;
    }
    if !g.players[p].human && !g.player_is_barbarian(p) {
        cost = cost * g.d.handicaps[g.handicap].ai_unit_cost_percent / 100;
    }
    cost * (100 + g.player_calculate_inflation_rate(p).max(0)) / 100
}

/// Gold per turn (x100) one more soldier in the field would cost: its ordinary support
/// ([`marginal_unit_cost_x100`]) and what the soldiers' upkeep curve adds for it. The curve charges
/// 1, 2, 3 .. gold for each soldier past the allowance, so the next one costs the number already
/// past it and one more; nothing while a commissioned army has a place for him, which leaves him
/// out of the count (docs/MUSTER.md).
pub fn field_soldier_cost_x100(g: &Game, p: PlayerId) -> i32 {
    let ordinary = marginal_unit_cost_x100(g, p, true);
    let pl = &g.players[p];
    // (No more units than the allowance, no more soldiers: not counted.)
    if (pl.units.len() as i32) < g.d.defines.soldier_allowance {
        return ordinary;
    }
    let t = g.player_soldier_tally(p);
    if t.counted < t.allowance || commission_has_room(g, p) {
        return ordinary;
    }
    ordinary + charged_x100(g, p, t.over + 1)
}

/// Has a commissioned army of `p` a free place for one more soldier?
fn commission_has_room(g: &Game, p: PlayerId) -> bool {
    let places = g.player_commission_places(p);
    g.players[p].armies.iter().any(|&a| {
        g.armies.contains(a) && g.armies[a].commissioned && !g.army_is_fleet(a) && g.army_units(a).into_iter().filter(|&u| g.unit_is_army_unit(u) && !g.unit_has_no_upkeep(u)).map(|u| g.unit_squad_places(u)).sum::<i32>() < places
    })
}

/// The share of the commerce the sliders spend on research and culture: what the AI reads as
/// "research" when it judges its finances. A culture slider the victory planner sets (see
/// `victory::culture_slider`) is a choice, not a cost: counting only research, the empire took
/// itself for bankrupt and disbanded its army.
pub fn spend_pct(g: &Game, p: PlayerId) -> i32 {
    let pct = &g.players[p].commerce_percent;
    pct[CommerceType::COMMERCE_RESEARCH.idx()] + pct[CommerceType::COMMERCE_CULTURE.idx()]
}

/// Estimated net gold per turn with research and culture together at `research_pct` (see
/// [`spend_pct`]; the culture slider stays where it is, gold takes the rest).
pub fn gold_at_research(g: &Game, p: PlayerId, research_pct: i32) -> i32 {
    let pl = &g.players[p];
    if !g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH) {
        return g.player_calculate_gold_rate(p);
    }
    let research_pct = (research_pct - pl.commerce_percent[CommerceType::COMMERCE_CULTURE.idx()]).max(0);
    let gold = g.player_get_commerce_rate(p, CommerceType::COMMERCE_GOLD);
    let research = g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH);
    let cur_gold_pct = pl.commerce_percent[CommerceType::COMMERCE_GOLD.idx()];
    let cur_research_pct = pl.commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()];
    let flexible = (cur_gold_pct + cur_research_pct).max(1);
    let new_gold_pct = (flexible - research_pct).max(0);
    let est_gold = (gold + research) * new_gold_pct / flexible;
    est_gold + pl.gold_per_turn - g.player_calculate_inflated_costs(p)
}

/// Can the empire pay for one more unit (`military`: a soldier in the field) and still research at
/// `research_pct`?
pub fn can_afford_unit_at(g: &Game, p: PlayerId, military: bool, research_pct: i32) -> bool {
    can_pay(g, p, if military { field_soldier_cost_x100(g, p) } else { marginal_unit_cost_x100(g, p, false) }, research_pct)
}

fn can_pay(g: &Game, p: PlayerId, cost_x100: i32, research_pct: i32) -> bool {
    cost_x100 == 0 || gold_at_research(g, p, research_pct) * 100 >= cost_x100
}

/// [`can_afford_unit`] for a defender that stays in its city's garrison, which the soldiers' upkeep
/// curve leaves out.
pub fn can_afford_defender(g: &Game, p: PlayerId, at_war: bool) -> bool {
    can_pay(g, p, marginal_unit_cost_x100(g, p, true), research_floor(at_war))
}

fn research_floor(at_war: bool) -> i32 {
    if at_war { 30 } else { 60 }
}

/// [`can_afford_unit_at`] with the research rate the AI wants to keep: 60% in peace, 30% at
/// war (or while preparing one).
pub fn can_afford_unit(g: &Game, p: PlayerId, military: bool, at_war: bool) -> bool {
    can_afford_unit_at(g, p, military, research_floor(at_war))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past the allowance one more soldier in the field costs what the rules then charge more, the
    /// curve included; a defender in a city's garrison costs his ordinary support only.
    #[test]
    fn a_field_soldier_past_the_allowance_costs_the_curve() {
        let mut g = crate::testkit::one_landmass_game(43);
        let p = PlayerId(0);
        g.player_init_city(p, 4, 5, true, true);
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        let recruit = |g: &mut Game| g.player_init_unit(p, warrior, 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        recruit(&mut g);
        assert_eq!(field_soldier_cost_x100(&g, p), marginal_unit_cost_x100(&g, p, true), "below the allowance");
        while g.player_soldier_tally(p).over < 10 {
            recruit(&mut g);
        }
        let price = field_soldier_cost_x100(&g, p);
        assert!(price > marginal_unit_cost_x100(&g, p, true) + 500, "{price}");
        let before = g.player_calculate_unit_cost(p);
        recruit(&mut g);
        // (The rules round the whole cost down, the price each percentage.)
        let more = (g.player_calculate_unit_cost(p) - before) * (100 + g.player_calculate_inflation_rate(p).max(0));
        assert!((price - more).abs() <= 200, "priced {price}, charged {more}");
    }
}
