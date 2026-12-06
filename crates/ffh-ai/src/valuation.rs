//! The AI's economic exchange rates, in one place (docs/AI_ARCHITECTURE.md, Layer 2, section 5).
//!
//! Phase 4a: the weights, gold switches and tiers that were scattered over `production.rs`,
//! `mana.rs`, `empire.rs`, `finance.rs`, `workers.rs`, `values.rs`, `trade.rs`, `magic.rs` and
//! `code_effects.rs`, moved here with every number unchanged. The decisions stay where they were;
//! they read their rates from here. Every rate is a judgment, not derived from the rules, except
//! where Phase 4b has derived one (section 5.3): so far happiness and health in building points.
//!
//! The AI prices economic effects on five scales, one per family of decisions. The scales are not
//! comparable with each other:
//! - **Building points** (`production::building_value`): what a building is worth in a city. A
//!   lasting change of one point a turn counts at ten times its weight: a food a turn is 200, a
//!   hammer 150, a commerce 70 ([`BUILDING_YIELD_WEIGHTS`]); a gold 80, a beaker 90, a culture
//!   point 40, an espionage point 10 ([`BUILDING_COMMERCE_WEIGHTS`]). One more happiness or
//!   health is derived from the rules on the same weights: the citizen it lets work, from the
//!   turn the city's cap binds, over the [`horizon`] ([`happiness_points`], [`health_points`]).
//!   Mana nodes (`mana::node_value`), terraforming (`magic::terraform_value`) and a building's
//!   terrain change (`code_effects::terrain_value`) are priced on this scale.
//! - **Civic points** (`empire::civic_value`, which also prices council votes and civic deals): a
//!   yield a turn on a worked improvement ([`CIVIC_YIELD_WEIGHTS`]), a yield modifier
//!   ([`CIVIC_YIELD_MODIFIER_WEIGHTS`]), a gold a turn of upkeep ([`gold_value`]).
//! - **Worker points** (`workers::build_value`, `workers::clearing_value`): a yield a turn on a
//!   plot, food by what the working city needs ([`worker_food_weight`]), production
//!   ([`WORKER_PRODUCTION_WEIGHT`]), commerce rising as the research share falls
//!   ([`worker_commerce_weight`]).
//! - **Static points** (`values::StaticValues::building_value`, read by research): a building's
//!   worth from its data alone ([`STATIC_YIELD_WEIGHTS`], [`STATIC_YIELD_MODIFIER_WEIGHTS`]).
//! - **Deal points** (`trade::deal_val`, `prices.rs`): a gold in a deal, in percent of its face
//!   value ([`gold_value`] on [`GoldScale::DealPercent`]).
//!
//! # Judgment parameters that remain (section 5.5)
//!
//! - **The horizon** ([`H_BASE`]): 30 turns at Normal, scaled by the speed's `construct_percent`
//!   (20 at Quick; [`horizon`]). Read so far only by [`happiness_points`] and [`health_points`]:
//!   an effect that starts later (a cap that binds at a coming growth) counts for the share of the
//!   horizon left when it starts, and nothing past it. Every other flow is still priced at a fixed
//!   weight: building points count a lasting point a turn at ten times its weight, the other
//!   scales at the weight itself. (The production ladder divides a building's points by its turns
//!   to build plus 3, which is a cost, not a horizon.) The random events keep their own horizon,
//!   `events::PERMANENT_TURNS`, 50 turns at Normal scaled by the speed's `victory_delay_percent`,
//!   on their own gold scale.
//! - **The research rate** (beakers against hammers): implied by the tables, 9 : 15 in building
//!   points ([`BUILDING_COMMERCE_WEIGHTS`] research against [`BUILDING_YIELD_WEIGHTS`] production:
//!   a beaker is 0.6 of a hammer; `mana::node_value` prices a research modifier at the same 9). The
//!   other scales weigh commerce, not beakers, against production: 9 : 15 in civic points, 11 : 18
//!   in worker points (at a research share of 50% or more), 12 : 25 in static points.
//! - **The civic hysteresis**: [`CIVIC_SWITCH_GAIN`], 100 civic points of summed gain over the
//!   current civics' values before a revolution (`empire::civics`, through
//!   `traits::civic_cadence`), and per option for a structural deficit's early review
//!   (`finance::civics_due`). The anarchy's length is not weighed. A Spiritual leader (no anarchy)
//!   switches at 40 (`traits::civic_cadence`, a trait's override).
//! - **The reserve turns of the gold function**: none today. Gold's value switches on the research
//!   share (research and culture, `economy::spend_pct`), not on the turns of reserve left
//!   ([`gold_value`]: below 40% with a movable slider and more than one city on the building and
//!   deal scales; below 50%, or a structural deficit, on the civic scale);
//!   `finance::Finance::reserve_turns` is only traced.
//!
//! # Exchange rates still outside this module
//!
//! - `research.rs`: its improvement weights (`builds_value`: 20 : 15 : 9, commerce rising below a
//!   research share of 50% as [`worker_commerce_weight`] does, from 9), `LAND_WEIGHT` and its own
//!   building, happiness and health terms. Moved last, as its own step (section 10, Phase 4;
//!   open question 6).
//! - `events.rs`: the random events' gold scale (`YIELD_W`, `COMMERCE_W`, `PERMANENT_TURNS`), a
//!   port of `AI_eventValue` in one unit.
//! - `caravans.rs`: a trade route's pay, at 20 a commerce in building points and 4 in civic points.
//! - The per-field terms of `production::building_value` and `empire::civic_value` (specialists,
//!   great people, experience, happiness in other cities, ...), and the military's own scales.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

// ---------------------------------------------------------------------------------------------
// The horizon (section 5.5)
// ---------------------------------------------------------------------------------------------

/// The horizon at Normal speed, in turns (section 5.5's `H_BASE`): how far ahead a value derived
/// from the rules looks for an effect that starts later (a happiness or health cap that binds at
/// a coming growth). An effect that starts after it is worth nothing now: the building can be
/// built when it is needed.
pub const H_BASE: i32 = 30;

/// The horizon at this game's speed, in turns: [`H_BASE`] scaled by the speed's
/// `construct_percent` (20 at Quick).
pub fn horizon(g: &Game) -> i32 {
    (H_BASE * g.d.game_speeds[g.game_speed_type()].construct_percent / 100).max(1)
}

// ---------------------------------------------------------------------------------------------
// Building points (`production::building_value`)
// ---------------------------------------------------------------------------------------------

/// Building points for one point a turn of each yield (food, production, commerce), counted ten
/// times for a lasting change (a food a turn is 200 points) and at the city's rate for a modifier.
/// Read by `production::generic_building_value`, `production::economy_value`,
/// `magic::terraform_value` and `code_effects::terrain_value`.
pub const BUILDING_YIELD_WEIGHTS: [i32; YieldType::NUM] = [20, 15, 7];

/// Building points for one point a turn of each commerce (gold, research, culture, espionage),
/// counted as [`BUILDING_YIELD_WEIGHTS`] are. Read by `production::generic_building_value` and
/// `production::economy_value`; the research column also by `mana::node_value` (a research
/// modifier).
pub const BUILDING_COMMERCE_WEIGHTS: [i32; CommerceType::NUM] = [8, 9, 4, 1];

/// The turns city `c` takes to grow `j` citizens past its size now at a food surplus of
/// `surplus` a turn: the rules' growth thresholds, less the food the city keeps after each growth
/// (`max_food_kept_percent`, a Granary's), from the food it has stored. 0 for `j <= 0`; `None`
/// when it does not grow (a surplus of 0 or less, a city that ignores food).
pub fn growth_turns(g: &Game, c: CityId, j: i32, surplus: i32) -> Option<i32> {
    if j <= 0 {
        return Some(0);
    }
    if surplus <= 0 {
        return None;
    }
    let city = &g.cities[c];
    let (mut food, mut turns) = (city.food, 0);
    for k in 0..j {
        let threshold = g.player_get_growth_threshold(city.owner, city.population + k);
        turns += ((threshold - food).max(0) + surplus - 1) / surplus;
        food = threshold * city.max_food_kept_percent / 100;
    }
    Some(turns)
}

/// What one more citizen at work in city `c` is worth, in building points: the yields of the best
/// plot it could work that no citizen works now, or of the default specialist, at
/// [`BUILDING_YIELD_WEIGHTS`]. A citizen the city `grown` eats its food (the rules' consumption of
/// one more citizen, at the food weight); an angry citizen made content already eats.
pub fn citizen_points(g: &Game, c: CityId, grown: bool) -> i32 {
    let d = g.d;
    let city = &g.cities[c];
    let worth = |y: &[i32; YieldType::NUM]| -> i32 { (0..YieldType::NUM).map(|i| y[i] * BUILDING_YIELD_WEIGHTS[i] * 10).sum() };
    let mut best = opt_from_i32::<SpecialistType>(d.defines.default_specialist).map_or(0, |s| {
        let y: [i32; YieldType::NUM] = std::array::from_fn(|i| g.player_specialist_yield(city.owner, s, YieldType::from_usize(i)));
        worth(&y)
    });
    for i in 0..g.city_num_city_plots(c).max(0) as usize {
        if i == ffh_core::defs::CITY_HOME_PLOT || city.working_plot[i] {
            continue;
        }
        let Some(q) = g.city_index_plot(c, i) else { continue };
        if g.city_can_work(c, q) {
            best = best.max(worth(&g.map.plots[q].yields));
        }
    }
    if grown {
        let eats = g.city_food_consumption(c, false, 1) - g.city_food_consumption(c, false, 0);
        best -= eats * BUILDING_YIELD_WEIGHTS[YieldType::YIELD_FOOD.idx()] * 10;
    }
    best.max(0)
}

/// The share of the horizon (percent) an effect that starts in `turns` turns covers: all of it
/// now, none from the horizon on.
fn horizon_share(g: &Game, turns: Option<i32>) -> i32 {
    let h = horizon(g);
    turns.map_or(0, |t| (h - t).max(0) * 100 / h)
}

/// What `n` more happiness (less, when negative) is worth in city `c`, in building points
/// (docs/AI_ARCHITECTURE.md, section 5.3; until 2026-12-06 tiers by the room alone: 180 a point
/// at the cap, 100 one short of it, else 35): each point the citizen it lets work, from the turn
/// it binds, over the [`horizon`]. A point binds now when the city has an angry citizen for it
/// (who already eats: [`citizen_points`] not `grown`), else at the growth that would have made a
/// citizen angry: growth `room + k` for the `k`-th point, `room` the content citizens the city has
/// to spare. A city at its cap grows past it at the surplus its governor keeps for growth
/// (`governor_food_context`'s target: at the cap the governor holds food back only because of the
/// cap), one below it at its surplus now. Read by `production::generic_building_value` and
/// `mana::node_value`.
pub fn happiness_points(g: &Game, c: CityId, n: i32) -> i32 {
    if n == 0 || g.city_is_no_unhappiness(c) {
        return 0;
    }
    let room = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
    let mut surplus = g.city_food_difference(c, true);
    if room <= 0 {
        surplus = surplus.max(g.governor_food_context(c, 0).growth_target);
    }
    let point = |j: i32| -> i32 { citizen_points(g, c, j > 0) * horizon_share(g, growth_turns(g, c, j, surplus)) / 100 };
    if n > 0 {
        (1..=n).map(|k| point(room + k)).sum()
    } else {
        -(0..-n).map(|k| point(room - k)).sum::<i32>()
    }
}

/// What `n` more health (less, when negative) is worth in city `c`, in building points (section
/// 5.3; until 2026-12-06 tiers: 120 a point at the cap, 60 within 2 of it, else 20): each point
/// the food an unhealthy citizen eats (a food a turn at the food weight of
/// [`BUILDING_YIELD_WEIGHTS`]), from the turn it binds, over the [`horizon`]. A point binds now
/// when the city has an unhealthy citizen for it, else at the growth that would make one: growth
/// `room + k` for the `k`-th point, `room` the health to spare, at the city's surplus now; never
/// while the happiness cap stops the city first (its governor does not grow it into anger). Read
/// as [`happiness_points`] is.
pub fn health_points(g: &Game, c: CityId, n: i32) -> i32 {
    if n == 0 {
        return 0;
    }
    let room = g.city_good_health(c) - g.city_bad_health(c, false, 0);
    let happy_room = if g.city_is_no_unhappiness(c) { i32::MAX } else { g.city_happy_level(c) - g.city_unhappy_level(c, 0) };
    let surplus = g.city_food_difference(c, true);
    let food = BUILDING_YIELD_WEIGHTS[YieldType::YIELD_FOOD.idx()] * 10;
    let point = |j: i32| -> i32 {
        let turns = if j > 0 && j > happy_room { None } else { growth_turns(g, c, j, surplus) };
        food * horizon_share(g, turns) / 100
    };
    if n > 0 {
        (1..=n).map(|k| point(room + k)).sum()
    } else {
        -(0..-n).map(|k| point(room - k)).sum::<i32>()
    }
}

// ---------------------------------------------------------------------------------------------
// Gold
// ---------------------------------------------------------------------------------------------

/// The scale a gold is priced on ([`gold_value`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoldScale {
    /// Building points for a gold a turn (maintenance saved: `production::generic_building_value`,
    /// `production::is_finance_building`, `mana::node_value`). 80, the gold column of
    /// [`BUILDING_COMMERCE_WEIGHTS`] counted ten times; doubled when strained. The callers pass
    /// `production::financial_trouble` (the research slider can move, research and culture take
    /// under 40% of the commerce, more than one city).
    Building,
    /// Civic points for a gold a turn of upkeep or maintenance (`empire::civic_value`, also the
    /// commission saving). 15, 40 when strained. `civic_value` passes a research and culture share
    /// under 50% (`economy::spend_pct`) and takes the larger of that and `finance::gold_value`,
    /// which passes a movable slider with a share under 50% or a structural deficit.
    Civic,
    /// Deal points for a gold, in percent of its face value (C++ `AI_goldTradeValuePercent`:
    /// `trade::gold_trade_value_percent`, read by `trade::deal_val`, `prices.rs`, `crusade.rs`,
    /// `diplomacy.rs`). 200, 300 when strained; the caller passes `production::financial_trouble`.
    DealPercent,
}

/// What a gold is worth on `scale`, by whether the treasury is `strained` (each scale's callers
/// decide that from the finance state as they did before; see [`GoldScale`]). Each scale switches
/// between two values: a cliff, to become one continuous function of `finance::state` (section
/// 5.3).
pub fn gold_value(scale: GoldScale, strained: bool) -> i32 {
    match (scale, strained) {
        (GoldScale::Building, false) => 80,
        (GoldScale::Building, true) => 160,
        (GoldScale::Civic, false) => 15,
        (GoldScale::Civic, true) => 40,
        (GoldScale::DealPercent, false) => 200,
        (GoldScale::DealPercent, true) => 300,
    }
}

// ---------------------------------------------------------------------------------------------
// Civic points (`empire::civic_value`)
// ---------------------------------------------------------------------------------------------

/// Civic points for one point a turn of each yield (food, production, commerce): on every worked
/// improvement a civic changes (`empire::civic_value`); the food column also for a citizen's food
/// a civic saves (`empire::civic_value`), the commerce column for the cottages Aristocracy bans
/// (`finance::civic_penalty`).
pub const CIVIC_YIELD_WEIGHTS: [i32; YieldType::NUM] = [20, 15, 9];

/// Civic points for one percent of each yield's modifier (food, production, commerce): per ten
/// citizens of the empire for an empire-wide modifier, once for the capital's
/// (`empire::civic_value`).
pub const CIVIC_YIELD_MODIFIER_WEIGHTS: [i32; YieldType::NUM] = [3, 3, 2];

/// The civic hysteresis: the summed gain in civic points over the current civics' values a
/// revolution must exceed (`traits::civic_cadence` for `empire::civics`; a Spiritual leader's is
/// the trait's), and the gain one cheaper civic must exceed over the current one for a structural
/// deficit to review civics early (`finance::civics_due`). The anarchy's length is not weighed.
pub const CIVIC_SWITCH_GAIN: i32 = 100;

/// What the military civic (`commissions`: Military State) gains on top of its value while the
/// soldiers' upkeep curve costs gold its commissions would lift (`armies::commission_saving`; then
/// the saving is added at the civic gold rate): more than any other civic is worth, so it wins its
/// option outright (`empire::civic_value`; docs/MUSTER.md, section 9). A cliff
/// (docs/AI_ARCHITECTURE.md, section 1.3). Pricing the saving alone at the civic gold rate was
/// measured and not kept (docs/AI_LOG.md, "The civic cliff"): `civic_value`'s commerce-modifier
/// term then read `Player::commerce_rate`, stored x100, as plain commerce, so the civic's -25%
/// culture outweighed its saving and the empires paid three times the curve's gold. That term is
/// in plain commerce since 2026-12-06 (docs/AI_LOG.md, "Commerce percentages in plain commerce");
/// measured again then and not kept (docs/AI_LOG.md, "Military State without its outright, the
/// commerce term fixed"): the civic loses to the other Labor civics' XML weight (Arete and Caste
/// System 300 a city, Guilds 500), and the empires paid nearly twice the curve's gold.
pub const COMMISSION_OUTRIGHT: i32 = 100_000;

// ---------------------------------------------------------------------------------------------
// Worker points (`workers::build_value`, `workers::clearing_value`)
// ---------------------------------------------------------------------------------------------

/// Worker points for one point a turn of food on a plot whose working city (C++ `getWorkingCity`,
/// the city whose work area holds it) is not ours.
pub const WORKER_FOOD_WEIGHT_NO_CITY: i32 = 20;

/// Worker points for one point a turn of food to the plot's working city of ours, with food
/// `surplus` and `happy_room` content citizens to spare: 30 while it can grow and grows slowly
/// (surplus under 2), 22 while it can grow, 12 at its happy cap.
pub fn worker_food_weight(surplus: i32, happy_room: i32) -> i32 {
    if surplus < 2 && happy_room > 0 {
        30
    } else if happy_room > 0 {
        22
    } else {
        12
    }
}

/// Worker points for one point a turn of production; also a chop's hammers, spread over
/// `workers::CHOP_TURNS`.
pub const WORKER_PRODUCTION_WEIGHT: i32 = 18;

/// Worker points for one point a turn of commerce at a research share (research and culture,
/// `economy::spend_pct`) of 50% or more.
pub const WORKER_COMMERCE_WEIGHT: i32 = 11;

/// Worker points for one point a turn of commerce at research share `research_pct`: commerce
/// matters more to an empire that cannot afford its research, rising from
/// [`WORKER_COMMERCE_WEIGHT`] at 50% to twice it at 0%.
pub fn worker_commerce_weight(research_pct: i32) -> i32 {
    if research_pct < 50 {
        WORKER_COMMERCE_WEIGHT * (200 - 2 * research_pct) / 100
    } else {
        WORKER_COMMERCE_WEIGHT
    }
}

// ---------------------------------------------------------------------------------------------
// Static points (`values::StaticValues::building_value`)
// ---------------------------------------------------------------------------------------------

/// Static points for one point a turn of each yield (food, production, commerce) a building
/// gives; the commerce column also for each point of commerce, and three of it for a trade route.
pub const STATIC_YIELD_WEIGHTS: [i32; YieldType::NUM] = [30, 25, 12];

/// Static points for one percent of each yield's modifier (food, production, commerce).
pub const STATIC_YIELD_MODIFIER_WEIGHTS: [i32; YieldType::NUM] = [2, 3, 2];

#[cfg(test)]
mod tests {
    use super::*;

    /// A city of ours of size 3 on the test landmass, its happiness and health room set to
    /// `happy` and `health` (content citizens and health to spare).
    fn city_with_room(happy: i32, health: i32) -> (Game, CityId) {
        let mut g = crate::testkit::one_landmass_game(43);
        let c = g.player_init_city(PlayerId(0), 6, 5, true, true);
        g.city_set_population(c, 3);
        let room = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
        g.city_change_extra_happiness(c, happy - room);
        let room = g.city_good_health(c) - g.city_bad_health(c, false, 0);
        g.city_change_extra_health(c, health - room);
        assert_eq!(g.city_happy_level(c) - g.city_unhappy_level(c, 0), happy);
        assert_eq!(g.city_good_health(c) - g.city_bad_health(c, false, 0), health);
        (g, c)
    }

    /// A happiness point is worth the citizen it lets work, from the turn it binds: in full for
    /// an angry citizen now, nothing when the cap binds only past the horizon.
    #[test]
    fn happiness_is_worth_the_citizen_it_unblocks_when_the_cap_binds() {
        let (g, c) = city_with_room(-1, 5);
        assert!(citizen_points(&g, c, false) > 0);
        assert_eq!(happiness_points(&g, c, 1), citizen_points(&g, c, false), "an angry citizen works at once");
        assert_eq!(happiness_points(&g, c, -1), -citizen_points(&g, c, false));
        let (g, c) = city_with_room(8, 5);
        let surplus = g.city_food_difference(c, true);
        assert!(growth_turns(&g, c, 9, surplus).map_or(true, |t| t >= horizon(&g)), "nine growths take longer than the horizon");
        assert_eq!(happiness_points(&g, c, 1), 0, "a cap far off is worth nothing now");
    }

    /// A health point is worth the food an unhealthy citizen eats, from the turn it binds; never
    /// while the happiness cap stops the city first.
    #[test]
    fn health_is_worth_a_food_when_the_cap_binds() {
        let food = BUILDING_YIELD_WEIGHTS[YieldType::YIELD_FOOD.idx()] * 10;
        let (g, c) = city_with_room(3, -1);
        assert_eq!(health_points(&g, c, 1), food, "an unhealthy citizen now");
        let (g, c) = city_with_room(0, 0);
        assert_eq!(health_points(&g, c, 1), 0, "the happiness cap holds the city first");
        assert_eq!(horizon(&g), H_BASE * g.d.game_speeds[g.game_speed_type()].construct_percent / 100);
    }
}
