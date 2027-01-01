//! The AI's economic exchange rates, in one place (docs/AI_ARCHITECTURE.md, Layer 2, section 5).
//!
//! Phase 4a: the weights, gold switches and tiers that were scattered over `production.rs`,
//! `mana.rs`, `empire.rs`, `finance.rs`, `workers.rs`, `values.rs`, `trade.rs`, `magic.rs` and
//! `code_effects.rs`, moved here with every number unchanged. The decisions stay where they were;
//! they read their rates from here. Every rate is a judgment, not derived from the rules, except
//! where Phase 4b has derived one (section 5.3): so far happiness, health, a city's own food (food
//! kept included) and culture in building points, an improvement in worker points (its commerce
//! through the empire's slider; its food at the flat weight, half that in a city at its cap, a
//! judgment), a gold on the building and deal scales
//! ([`gold_points`], from the finance state; kept on judgment, docs/AI_LOG.md, "Gold by the
//! finance state"), and the civics of the derived civic options. The civic scale's options not
//! derived keep their pair of values for a gold ([`civic_gold_value`]).
//!
//! The AI prices economic effects on five scales, one per family of decisions. The scales are not
//! comparable with each other:
//! - **Building points** (`production::building_value`): what a building is worth in a city. A
//!   lasting change of one point a turn counts at ten times its weight: a food a turn is 200, a
//!   hammer 150, a commerce 70 ([`BUILDING_YIELD_WEIGHTS`]); a gold 80, a beaker 90, a culture
//!   point 40, an espionage point 10 ([`BUILDING_COMMERCE_WEIGHTS`]). Derived from the rules on
//!   the same weights, over the [`horizon`]: one more happiness or health, the citizen it lets
//!   work from the turn the city's cap binds ([`happiness_points`], [`health_points`]); a
//!   building's food in its city and its food kept, the citizens they grow sooner
//!   ([`food_points`], [`food_kept_points`]); its culture, the plots of the city's next border
//!   level ([`border_points`]), or in a city a cultural victory needs the commerce the culture
//!   slider spends for it ([`victory_culture_points`]).
//!   Mana nodes (`mana::node_value`), terraforming (`magic::terraform_value`) and a building's
//!   terrain change (`code_effects::terrain_value`) are priced on this scale.
//! - **Civic points** (`empire::civic_value`, which also prices council votes and civic deals).
//!   Derived (the options `empire::derived_option` names, since 2026-12-07): building points
//!   over [`CIVIC_POINT`], a point a turn counted once (a hammer 15, a commerce 7, a beaker 9, a
//!   gold [`gold_points`] over [`CIVIC_POINT`]: 8 at the slider's top, more in a deficit);
//!   happiness, health, food and culture through the derived building points
//!   ([`civic_happiness`], [`civic_health`], [`civic_food`], [`civic_culture`]), a civic's food
//!   at least a hammer a food (`empire::civic_food_value`). The others (`empire::old_value`): a
//!   yield a turn on a worked improvement ([`CIVIC_YIELD_WEIGHTS`]), a yield modifier
//!   ([`CIVIC_YIELD_MODIFIER_WEIGHTS`]), a gold a turn of upkeep ([`civic_gold_value`]), the XML
//!   weight.
//! - **Worker points** (`workers::build_value`, `workers::clearing_value`): a hammer a turn is
//!   [`WORKER_PRODUCTION_WEIGHT`] (18). An improvement is derived from the rules (Phase 4b,
//!   workers): what the plot's working city's citizens work with it over what they work without
//!   it, from the turn it is done, growing while worked (a Cottage's stages), in building points
//!   over the [`horizon`] ([`city_work`], [`plot_change_points`]), read at the hammer's rate
//!   ([`building_to_worker_points`]); nothing for a plot no citizen works within the horizon. Its
//!   commerce goes through the slider and the city's commerce modifiers ([`commerce_points`]:
//!   research at the beaker rate, gold at [`gold_points`]). Its food is not derived: the flat
//!   building weight, every turn, and [`FOOD_POINTS_AT_CAP`] in a city its caps stop (a judgment;
//!   the derived pricings were measured and not kept, [`plot_change_points`]). A chop still weighs the yields its
//!   feature took a turn: food by what the working city needs
//!   ([`worker_food_weight`]), commerce rising as the research share falls
//!   ([`worker_commerce_weight`]). A resource connected adds `player_ai_bonus_val` (a judgment).
//! - **Static points** (`values::StaticValues::building_value`, read by research): a building's
//!   worth from its data alone ([`STATIC_YIELD_WEIGHTS`], [`STATIC_YIELD_MODIFIER_WEIGHTS`]).
//! - **Deal points** (`trade::deal_val`, `prices.rs`): a gold in a deal, in percent of its face
//!   value ([`gold_deal_percent`]: 200% for a gold worth a beaker). One-off gold a player gives
//!   costs it that percentage for its spare gold and more for the gold it needs, up to
//!   `trade::GOLD_LAST_COIN_X` times at its floor, below which none is given
//!   (`trade::gold_give_cost`).
//!
//! # Judgment parameters that remain (section 5.5)
//!
//! - **The horizon** ([`H_BASE`]): 30 turns at Normal, scaled by the speed's `construct_percent`
//!   (20 at Quick; [`horizon`]). Read so far only by the derived building points
//!   ([`happiness_points`], [`health_points`], [`food_points`], [`food_kept_points`],
//!   [`border_points`]), the derived improvement ([`plot_change_points`]) and through the
//!   building points the derived civic points (a civic held three horizons was measured and
//!   changed few choices: docs/AI_LOG.md, "Civics one option at a time"; a civic's worker speed
//!   is spread over it too): an effect that starts later (a cap that binds at a coming growth, a
//!   growth, a border level) counts for the share of the horizon left when it starts, and nothing
//!   past it. Every other flow is still priced at a fixed
//!   weight: building points count a lasting point a turn at ten times its weight, the other
//!   scales at the weight itself. (The production ladder divides a building's points by its turns
//!   to build plus 3, which is a cost, not a horizon.) The random events keep their own horizon,
//!   `events::PERMANENT_TURNS`, 50 turns at Normal scaled by the speed's `victory_delay_percent`,
//!   on their own gold scale.
//! - **An improvement's food** ([`plot_change_points`]): the flat food weight a turn, half of it
//!   ([`FOOD_POINTS_AT_CAP`], the old worker weight's ratio) in a city its happiness or health cap
//!   stops, where a building's food is derived ([`food_points`]). The horizon prices a lasting food
//!   flow near 0 (a median of 0 worker points for the food of 4,341 improvement choices, against
//!   23 at the flat weight), and a cap read at today's happiness and health ignores the caps that
//!   rise later; both derivations lost a sixth to a third of the population over 24 seeds. At the
//!   full weight at a cap too, the improvements traded hammers for food capped cities could not
//!   use (docs/AI_LOG.md, "Worker jobs by what the citizens work": the barbarian captures).
//! - **The research rate** (beakers against hammers): implied by the tables, 9 : 15 in building
//!   points ([`BUILDING_COMMERCE_WEIGHTS`] research against [`BUILDING_YIELD_WEIGHTS`] production:
//!   a beaker is 0.6 of a hammer; `mana::node_value` prices a research modifier at the same 9). The
//!   other scales weigh commerce, not beakers, against production: 9 : 15 in civic points, 11 : 18
//!   in worker points for a chop (at a research share of 50% or more; an improvement reads a
//!   commerce through the slider, [`commerce_points`]), 12 : 25 in static points.
//! - **The civic hysteresis**: a twentieth of the empire's output, at most [`CIVIC_SWITCH_GAIN`], 100
//!   civic points (`empire::switch_gain`), of summed gain over the current civics' values before a revolution (`empire::civics`, through
//!   `ext::civic_cadence`), and per option for a structural deficit's early review
//!   (`finance::civics_due`). The anarchy comes off the gain first: its turns at the
//!   empire's output, spread over the turns a civic is held (`empire::anarchy_cost`). A Spiritual leader (no anarchy)
//!   switches at two fifths of it (`ext::civic_cadence`, a trait's override).
//! - **The reserve turns of the gold function** ([`gold_points`]): a gold rises from the research
//!   it frees by the share of the [`horizon`] the treasury's reserve at the target research share
//!   falls short of, up to twice; on the building and deal scales. The civic scale still switches
//!   on the research share ([`civic_gold_value`]: below 50%, or a structural deficit);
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
//! - `caravans.rs`: a trade route's pay, at 70 a commerce in building points ([`BUILDING_COMMERCE_POINTS`])
//!   and a tenth of that in civic points (`empire::derived_value`).
//! - The per-field terms of `production::building_value` and `empire::civic_value` (specialists,
//!   great people, experience, ...), and the military's own scales.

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

/// Building points for a lasting commerce a turn (70): its yield weight, ten times.
pub const BUILDING_COMMERCE_POINTS: i32 = BUILDING_YIELD_WEIGHTS[2] * 10;

/// Yield weights `w` for what player `p` gets: none for food when it ignores food (Fallow), as its
/// plots give none and its cities eat none.
pub fn eaten_weights<T: Copy + Default>(g: &Game, p: PlayerId, mut w: [T; YieldType::NUM]) -> [T; YieldType::NUM] {
    if g.players[p].ignore_food {
        w[YieldType::YIELD_FOOD.idx()] = T::default();
    }
    w
}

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
    growth_times(g, c, j, surplus, g.cities[c].max_food_kept_percent).last().copied()
}

/// The turns from now at which city `c`'s next `n` growths come at a food surplus of `surplus` a
/// turn (more than 0) and `kept` percent of a growth's food kept after it ([`growth_turns`]'s
/// steps, each growth's turn). None for an owner that ignores food: the rules skip `doGrowth`.
fn growth_times(g: &Game, c: CityId, n: i32, surplus: i32, kept: i32) -> Vec<i32> {
    growth_times_at(g, c, n, surplus, kept, 100)
}

/// [`growth_times`] with every growth, and the food stored for the next one, at `percent` of the food
/// it takes now (a civic's `growth_food_modifier`: the rules scale the store with it).
fn growth_times_at(g: &Game, c: CityId, n: i32, surplus: i32, kept: i32, percent: i32) -> Vec<i32> {
    let city = &g.cities[c];
    if g.players[city.owner].ignore_food {
        return Vec::new();
    }
    let (mut food, mut turns) = (city.food * percent / 100, 0);
    (0..n.max(0))
        .map(|k| {
            let threshold = (g.player_get_growth_threshold(city.owner, city.population + k) * percent / 100).max(1);
            turns += ((threshold - food).max(0) + surplus - 1) / surplus;
            food = threshold * kept / 100;
            turns
        })
        .collect()
}

/// What a citizen working yields `y` gives, in building points: each yield at
/// [`BUILDING_YIELD_WEIGHTS`], counted ten times as a lasting change is.
fn yield_points(y: &[i32; YieldType::NUM]) -> i32 {
    weighted_yield_points(y, &FLAT_YIELD_POINTS)
}

/// [`BUILDING_YIELD_WEIGHTS`] counted ten times: the building points of a lasting yield a turn.
const FLAT_YIELD_POINTS: [i32; YieldType::NUM] = [BUILDING_YIELD_WEIGHTS[0] * 10, BUILDING_YIELD_WEIGHTS[1] * 10, BUILDING_YIELD_WEIGHTS[2] * 10];

/// Yields `y` at `w` building points a yield a turn.
fn weighted_yield_points(y: &[i32; YieldType::NUM], w: &[i32; YieldType::NUM]) -> i32 {
    (0..YieldType::NUM).map(|i| y[i] * w[i]).sum()
}

/// What the default specialist gives in city `c`, in building points ([`yield_points`]).
fn specialist_points(g: &Game, c: CityId) -> i32 {
    specialist_points_at(g, c, &FLAT_YIELD_POINTS)
}

/// [`specialist_points`] at `w` building points a yield.
fn specialist_points_at(g: &Game, c: CityId, w: &[i32; YieldType::NUM]) -> i32 {
    let owner = g.cities[c].owner;
    opt_from_i32::<SpecialistType>(g.d.defines.default_specialist).map_or(0, |s| {
        let y: [i32; YieldType::NUM] = std::array::from_fn(|i| g.player_specialist_yield(owner, s, YieldType::from_usize(i)));
        weighted_yield_points(&y, w)
    })
}

/// The plots city `c` can work now, by what each gives ([`yield_points`]), best first: those no
/// citizen works (`worked` false), or all of them (`worked` true).
fn plot_points(g: &Game, c: CityId, worked: bool) -> Vec<i32> {
    plot_points_at(g, c, worked, &FLAT_YIELD_POINTS)
}

/// [`plot_points`] at `w` building points a yield.
fn plot_points_at(g: &Game, c: CityId, worked: bool, w: &[i32; YieldType::NUM]) -> Vec<i32> {
    let city = &g.cities[c];
    let mut out: Vec<i32> = (0..g.city_num_city_plots(c).max(0) as usize)
        .filter(|&i| i != ffh_core::defs::CITY_HOME_PLOT && (worked || !city.working_plot[i]))
        .filter_map(|i| g.city_index_plot(c, i))
        .filter(|&q| g.city_can_work(c, q))
        .map(|q| weighted_yield_points(&g.map.plots[q].yields, w))
        .collect();
    out.sort_unstable_by(|a, b| b.cmp(a));
    out
}

/// The food one more citizen of city `c` eats, in building points (the rules' consumption at the
/// food weight of [`BUILDING_YIELD_WEIGHTS`]).
fn citizen_food_points(g: &Game, c: CityId) -> i32 {
    let eats = g.city_food_consumption(c, false, 1) - g.city_food_consumption(c, false, 0);
    eats * BUILDING_YIELD_WEIGHTS[YieldType::YIELD_FOOD.idx()] * 10
}

/// What one more citizen at work in city `c` is worth, in building points: the yields of the best
/// plot it could work that no citizen works now, or of the default specialist, at
/// [`BUILDING_YIELD_WEIGHTS`]. A citizen the city `grown` eats its food (the rules' consumption of
/// one more citizen, at the food weight); an angry citizen made content already eats.
pub fn citizen_points(g: &Game, c: CityId, grown: bool) -> i32 {
    let best = plot_points(g, c, false).first().copied().unwrap_or(0).max(specialist_points(g, c));
    let eats = if grown { citizen_food_points(g, c) } else { 0 };
    (best - eats).max(0)
}

/// The growths city `c` has before its happiness or health cap stops it: the content citizens to
/// spare (none counted when the city knows no unhappiness) and the health to spare, the smaller.
fn growth_room(g: &Game, c: CityId) -> i32 {
    let happy = if g.city_is_no_unhappiness(c) { i32::MAX } else { g.city_happy_level(c) - g.city_unhappy_level(c, 0) };
    happy.min(g.city_good_health(c) - g.city_bad_health(c, false, 0))
}

/// What city `c`'s growth over the [`horizon`] is worth, in building points, at a food surplus of
/// `surplus` a turn and `kept` percent of a growth's food kept: each growth the citizen it grows
/// (the `k`-th growth the `k`-th best plot no citizen works, or the default specialist, less the
/// food it eats; one level deep: its own food at the food weight) over the share of the horizon
/// left from its turn ([`growth_times`]); growths only while the caps leave room ([`growth_room`]):
/// a citizen past the happiness cap is angry and does not work, one past the health cap eats a
/// food more, as [`happiness_points`] and [`health_points`] price them.
fn growth_points(g: &Game, c: CityId, surplus: i32, kept: i32) -> i32 {
    growth_points_at(g, c, surplus, kept, 100)
}

/// [`growth_points`] with the growths at `percent` of the food they take now ([`growth_times_at`]).
fn growth_points_at(g: &Game, c: CityId, surplus: i32, kept: i32, percent: i32) -> i32 {
    let room = growth_room(g, c);
    if surplus <= 0 || room <= 0 {
        return 0;
    }
    let h = horizon(g);
    let plots = plot_points(g, c, false);
    let (spec, eats) = (specialist_points(g, c), citizen_food_points(g, c));
    let times = growth_times_at(g, c, room.min(h), surplus, kept, percent);
    times.iter().take_while(|&&t| t < h).enumerate().map(|(k, &t)| (plots.get(k).copied().unwrap_or(0).max(spec) - eats).max(0) * horizon_share(g, Some(t)) / 100).sum()
}

/// What `n` citizens added to city `c` at once are worth, in building points (the First Hearth's
/// `global_population_change`): they are its next growths come now, and every later growth comes
/// `n` growths sooner, each citizen priced as in [`growth_points`] over the share of the [`horizon`]
/// it gains, while the caps leave room ([`growth_room`]). In a city that does not grow, the
/// citizens over the whole horizon; nothing in a starving one, which loses them again, nor in an
/// outpost.
pub fn new_citizens_points(g: &Game, c: CityId, n: i32) -> i32 {
    let surplus = g.city_food_difference(c, true);
    let h = horizon(g);
    let room = growth_room(g, c).min(h);
    if n <= 0 || room <= 0 || surplus < 0 || g.cities[c].outpost {
        return 0;
    }
    let plots = plot_points(g, c, false);
    // (Citizens of `ignore_food` eat nothing.)
    let eats = if g.players[g.cities[c].owner].ignore_food { 0 } else { citizen_food_points(g, c) };
    let spec = specialist_points(g, c);
    let times = if surplus > 0 { growth_times(g, c, room, surplus, g.cities[c].max_food_kept_percent) } else { Vec::new() };
    let n = n as usize;
    (0..room as usize)
        .map(|k| {
            let sooner = if k < n { Some(0) } else { times.get(k - n).copied() };
            let share = horizon_share(g, sooner) - horizon_share(g, times.get(k).copied());
            (plots.get(k).copied().unwrap_or(0).max(spec) - eats).max(0) * share / 100
        })
        .sum()
}

/// The food a turn a building adds to city `c` now: its flat food, its food modifier on the city's
/// food, its food from the resources the city has (`bonus_yield_change`), and its food on the water
/// plots the city's citizens work (`sea_plot_yield_change`, a Lighthouse's). Read by
/// `production::generic_building_value`.
pub fn building_food(g: &Game, c: CityId, info: &BuildingInfo) -> i32 {
    let fi = YieldType::YIELD_FOOD.idx();
    let mut n = info.yield_change[fi] + info.yield_modifier[fi] * g.city_yield_rate(c, YieldType::YIELD_FOOD).max(0) / 100;
    for (bonus, change) in info.bonus_yield_change.iter_enumerated() {
        if change[fi] != 0 && g.city_has_bonus(c, bonus) {
            n += change[fi];
        }
    }
    if info.sea_plot_yield_change[fi] != 0 {
        n += info.sea_plot_yield_change[fi] * worked_water_plots(g, c);
    }
    n
}

/// The water plots city `c`'s citizens work now: what a building's `sea_plot_yield_change` counts
/// on (the food by [`building_food`], the rest by `production::generic_building_value`).
pub fn worked_water_plots(g: &Game, c: CityId) -> i32 {
    let city = &g.cities[c];
    (0..g.city_num_city_plots(c).max(0) as usize)
        .filter(|&i| i != ffh_core::defs::CITY_HOME_PLOT && city.working_plot[i])
        .filter_map(|i| g.city_index_plot(c, i))
        .filter(|&q| g.plot_is_water(q))
        .count() as i32
}

/// What `n` more food a turn (less, when negative) is worth in city `c`, in building points
/// (docs/AI_ARCHITECTURE.md, section 5.3; until 2026-12-06 200 a food, the food weight of
/// [`BUILDING_YIELD_WEIGHTS`] counted ten times): the citizens it grows sooner over the
/// [`horizon`] ([`growth_points`] at the city's surplus now and with `n` more). Nothing while the
/// happiness or health cap stops the city. Read by `production::generic_building_value`.
pub fn food_points(g: &Game, c: CityId, n: i32) -> i32 {
    if n == 0 {
        return 0;
    }
    let (s, kept) = (g.city_food_difference(c, true), g.cities[c].max_food_kept_percent);
    growth_points(g, c, s + n, kept) - growth_points(g, c, s, kept)
}

/// What `kept` more percent of a growth's food kept after it (a Granary's `food_kept`) is worth in
/// city `c`, in building points (section 5.3; until 2026-12-06 `food_kept x food / 4`, the food
/// rate capped at 12): every growth after the next one comes sooner, the citizens it grows over
/// the [`horizon`] ([`growth_points`] at the city's surplus now, with the food it keeps and with
/// `kept` more). Nothing while the happiness or health cap stops the city. Read by
/// `production::generic_building_value`.
pub fn food_kept_points(g: &Game, c: CityId, kept: i32) -> i32 {
    if kept == 0 {
        return 0;
    }
    let (s, now) = (g.city_food_difference(c, true), g.cities[c].max_food_kept_percent);
    growth_points(g, c, s, (now + kept).clamp(0, 100)) - growth_points(g, c, s, now)
}

/// The culture (x100 a turn) a building adds to city `c`: its flat culture (`commerce_change` and
/// `obsolete_safe_commerce_change`) at the city's culture modifier, and its culture modifier on the
/// city's culture before modifiers (the rules' `updateCommerce`, the culture specialty's half more
/// included). Read by `production::generic_building_value`.
pub fn building_culture_x100(g: &Game, c: CityId, info: &BuildingInfo) -> i32 {
    let i = CommerceType::COMMERCE_CULTURE.idx();
    let flat = info.commerce_change[i] + info.obsolete_safe_commerce_change[i];
    let modifier = g.city_total_commerce_rate_modifier(c, CommerceType::COMMERCE_CULTURE);
    let base = g.city_base_commerce_rate_times100(c, CommerceType::COMMERCE_CULTURE);
    let added = flat * modifier + info.commerce_modifier[i] * base / 100;
    if g.city_has_specialty(c, ffh_core::city::specialties::CULTURE) {
        added * 3 / 2
    } else {
        added
    }
}

/// What `added` more culture (x100 a turn) is worth in city `c` for its borders, in building points
/// (section 5.3; until 2026-12-06 150 a culture point of `commerce_change` of a building of at most
/// 120 hammers in a city at culture level 1 or less, which the culture buildings' culture,
/// `obsolete_safe_commerce_change`, never reached): the plots the next culture level adds to the
/// city's work area (the rules' thresholds and culture distance; plots no one owns, which the
/// level makes ours), from the turn the culture brings that level, over the [`horizon`]. Each
/// turn the city's citizens at work (now, and from each growth before its caps,
/// [`growth_times`] at its surplus now) take the best plots they can work; the new plots are worth
/// what they give over the plots the citizens work without them (the default specialist when no
/// plot is left). Nothing for a city whose plots are enough for its citizens, at the last level,
/// whose next level adds no plot it can work, or in occupation (no level). Read by
/// `production::generic_building_value`.
pub fn border_points(g: &Game, c: CityId, added: i32) -> i32 {
    // A city in occupation has no culture level; it takes the first back when the occupation
    // ends, whatever its culture (the rules' `updateCultureLevel`).
    if added <= 0 || g.city_is_occupation(c) {
        return 0;
    }
    let city = &g.cities[c];
    let owner = city.owner;
    let level = city.culture_level.map_or(0, |l| l.idx() as i32);
    if level + 1 >= g.d.culture_levels.len() as i32 {
        return 0;
    }
    let team = g.city_team(c);
    let ring: Vec<i32> = (0..g.city_num_city_plots(c).max(0) as usize)
        .filter(|&i| i != ffh_core::defs::CITY_HOME_PLOT && g.city_culture_distance(c, ffh_core::utils::CITY_PLOT_X[i], ffh_core::utils::CITY_PLOT_Y[i]) == level + 1)
        .filter_map(|i| g.city_index_plot(c, i))
        .filter(|&q| g.map.plots[q].owner.is_none() && g.plot_has_yield(q) && !g.plot_is_unworkable(q) && (!g.plot_is_water(q) || g.team_is_water_work(team)))
        .map(|q| yield_points(&g.map.plots[q].yields))
        .collect();
    if ring.is_empty() {
        return 0;
    }
    let gain_from = ring_gain(g, c, ring);
    let need = 100 * g.city_culture_threshold(c) - city.culture[owner];
    let rate = g.city_commerce_rate_times100(c, CommerceType::COMMERCE_CULTURE).max(0);
    let turns = |r: i32| -> Option<i32> { (need <= 0).then_some(0).or_else(|| (r > 0).then(|| (need + r - 1) / r)) };
    (gain_from(turns(rate + added)) - gain_from(turns(rate))) / horizon(g)
}

/// What a work area of `radius` adds to city `c`, in building points (the City of a Thousand Slums'
/// `plot_radius`): the plots past its present radius that we own and no other city works (the third
/// ring; for a Kuriotates settlement the second and third), now, priced as the plots of a border
/// level are ([`border_points`]). Nothing for a city that has them already or for an outpost. Read
/// by `production::generic_building_value`.
pub fn radius_points(g: &Game, c: CityId, radius: i32) -> i32 {
    use ffh_core::utils::{CITY_PLOT_X, CITY_PLOT_Y, NUM_CITY_PLOTS_RADIUS_2};
    let city = &g.cities[c];
    if radius < 3 || city.outpost {
        return 0;
    }
    // The first plot past the present radius: a settlement has the 8 plots around it only.
    let from = match city.plot_radius {
        1 => 9,
        2 => NUM_CITY_PLOTS_RADIUS_2 as usize,
        _ => return 0,
    };
    let team = g.city_team(c);
    // (`city_index_plot` knows no plot past the present radius.)
    let ring: Vec<i32> = (from..ffh_core::defs::NUM_CITY_PLOTS)
        .filter_map(|i| g.plot_xy(city.x, city.y, CITY_PLOT_X[i], CITY_PLOT_Y[i]))
        .filter(|&q| {
            let plot = &g.map.plots[q];
            plot.owner == Some(city.owner) && plot.working_city.map_or(true, |o| o == c) && g.plot_has_yield(q) && !g.plot_is_unworkable(q) && (!g.plot_is_water(q) || g.team_is_water_work(team))
        })
        .map(|q| yield_points(&g.map.plots[q].yields))
        .collect();
    if ring.is_empty() {
        return 0;
    }
    ring_gain(g, c, ring)(Some(0)) / horizon(g)
}

/// What the plots `ring` (each by what it gives, [`yield_points`]) add to what city `c`'s citizens
/// work, summed over the turns of the [`horizon`] from the turn the city gets them (`None`: never).
fn ring_gain(g: &Game, c: CityId, mut ring: Vec<i32>) -> impl Fn(Option<i32>) -> i32 {
    let city = &g.cities[c];
    let now = plot_points(g, c, true);
    ring.extend_from_slice(&now);
    ring.sort_unstable_by(|a, b| b.cmp(a));
    let spec = specialist_points(g, c);
    let top = move |plots: &[i32], n: i32| -> i32 { (0..n.max(0) as usize).map(|k| plots.get(k).copied().unwrap_or(0).max(spec)).sum() };
    let h = horizon(g);
    // The citizens at work from each turn: those now, then one more at each growth.
    let working = city.population - g.city_angry_population(c, 0);
    let s = g.city_food_difference(c, true);
    let grows = if s > 0 { growth_times(g, c, growth_room(g, c).clamp(0, h), s, city.max_food_kept_percent) } else { Vec::new() };
    move |t_up: Option<i32>| -> i32 {
        let Some(t_up) = t_up.filter(|&t| t < h) else { return 0 };
        let mut v = 0;
        let mut t = t_up;
        let mut n = working + grows.iter().filter(|&&x| x <= t_up).count() as i32;
        for &x in grows.iter().filter(|&&x| x > t_up && x < h) {
            v += (top(&ring, n) - top(&now, n)) * (x - t);
            t = x;
            n += 1;
        }
        v + (top(&ring, n) - top(&now, n)) * (h - t)
    }
}

/// What `added` more culture (x100 a turn) is worth in city `c` for its owner's cultural victory,
/// in building points (section 5.3), when the plan is a cultural victory and `c` is one of the
/// cities it needs (`victory::culture_city`): the commerce the culture slider spends for the same
/// culture (the rules make a commerce on the slider a culture at the city's culture modifier), at
/// the commerce weight of [`BUILDING_YIELD_WEIGHTS`]. `None` in any other city, whose culture is
/// worth its borders ([`border_points`]).
pub fn victory_culture_points(g: &Game, c: CityId, added: i32) -> Option<i32> {
    if added <= 0 || !crate::victory::culture_city(g, c) {
        return None;
    }
    let modifier = g.city_total_commerce_rate_modifier(c, CommerceType::COMMERCE_CULTURE).max(1);
    Some(added * BUILDING_YIELD_WEIGHTS[YieldType::YIELD_COMMERCE.idx()] * 10 / modifier)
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

/// What an end of all unhappiness is worth in city `c`, in building points (a Tower of
/// Complacency's `no_unhappiness`): each angry citizen at work now, and every growth from the one
/// that would have made a citizen angry, over the share of the [`horizon`] left from its turn. The
/// citizens take the best plots no one works in turn, as in [`growth_points`]; the growth past a
/// cap comes at [`happiness_points`]'s surplus. Nothing in a city that knows no unhappiness already.
/// Read by `production::generic_building_value`.
pub fn no_unhappiness_points(g: &Game, c: CityId) -> i32 {
    if g.city_is_no_unhappiness(c) {
        return 0;
    }
    let room = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
    let mut surplus = g.city_food_difference(c, true);
    if room <= 0 {
        surplus = surplus.max(g.governor_food_context(c, 0).growth_target);
    }
    let plots = plot_points(g, c, false);
    let (spec, eats) = (specialist_points(g, c), citizen_food_points(g, c));
    // The `k`-th citizen more at work, from 0.
    let job = |k: usize| -> i32 { plots.get(k).copied().unwrap_or(0).max(spec) };
    let angry = g.city_angry_population(c, 0).max(0) as usize;
    let now: i32 = (0..angry).map(|k| job(k).max(0)).sum();
    if surplus <= 0 {
        return now;
    }
    let h = horizon(g);
    let within = room.max(0) as usize;
    let times = growth_times(g, c, h, surplus, g.cities[c].max_food_kept_percent);
    let later: i32 = times.iter().enumerate().skip(within).take_while(|&(_, &t)| t < h).map(|(j, &t)| (job(angry + j) - eats).max(0) * horizon_share(g, Some(t)) / 100).sum();
    now + later
}

/// The anger rivals' civics (Republic) cause player `p`'s cities now, in the rules'
/// `percent_anger_divisor`s of the population (`Game::player_get_civic_percent_anger`).
pub fn civic_anger(g: &Game, p: PlayerId) -> i32 {
    g.d.civics.keys().map(|k| g.player_get_civic_percent_anger(p, k, false)).sum()
}

/// The unhappiness a change of `change` percent to city `c`'s war weariness ends (makes, when
/// negative), in citizens: the player's anger at the city's and the player's modifiers, as
/// `Game::city_war_weariness_percent_anger` scales it, before and after. None at peace.
pub fn war_weariness_ended(g: &Game, c: CityId, change: i32) -> i32 {
    let p = g.cities[c].owner;
    let anger = g.player_get_war_weariness_percent_anger(p);
    if anger <= 0 || change == 0 {
        return 0;
    }
    let modifier = g.cities[c].war_weariness_modifier + g.players[p].war_weariness_modifier + 100;
    let ended = anger * modifier.max(0) / 100 - anger * (modifier + change).max(0) / 100;
    ended * g.cities[c].population / g.d.defines.percent_anger_divisor
}

/// What `n` more health (less, when negative) is worth in city `c`, in building points (section
/// 5.3; until 2026-12-06 tiers: 120 a point at the cap, 60 within 2 of it, else 20): each point
/// the food an unhealthy citizen eats (a food a turn at the food weight of
/// [`BUILDING_YIELD_WEIGHTS`]), from the turn it binds, over the [`horizon`]. A point binds now
/// when the city has an unhealthy citizen for it, else at the growth that would make one: growth
/// `room + k` for the `k`-th point, `room` the health to spare, at the city's surplus now; never
/// while the happiness cap stops the city first (its governor does not grow it into anger).
/// Nothing for an owner that ignores food: its sick citizens eat nothing (that a sick city never
/// celebrates We Love the King Day is left out on purpose). Read as [`happiness_points`] is.
pub fn health_points(g: &Game, c: CityId, n: i32) -> i32 {
    if n == 0 || g.players[g.cities[c].owner].ignore_food {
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

/// A beaker a turn in building points ([`BUILDING_COMMERCE_WEIGHTS`]'s research column, 90): the
/// research rate of section 5.5, the judgment a gold is read against ([`gold_points`]).
pub fn gold_beaker_points() -> i32 {
    BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_RESEARCH.idx()] * 10
}

/// A free technology in building points (the Infernal Grimoire's): the mean research left on those
/// `p` can research now, a beaker at [`gold_beaker_points`], spread over the [`horizon`].
pub fn free_tech_points(g: &Game, p: PlayerId) -> i32 {
    let team = g.players[p].team;
    let left: Vec<i64> = g.d.techs.keys().filter(|&t| g.player_can_research(p, t)).map(|t| g.team_get_research_left(team, t).max(0) as i64).collect();
    let mean = left.iter().sum::<i64>() / (left.len() as i64).max(1);
    (mean * gold_beaker_points() as i64 / horizon(g) as i64) as i32
}

/// A golden age in building points: the yields it adds on the tiles the player's citizens work now
/// (a hammer and a commerce where the tile has one), for its turns, spread over two
/// [`horizon`]s: half of what a free technology's beakers count, so that it stays behind soldiers.
pub fn golden_age_points(g: &Game, p: PlayerId) -> i32 {
    let d = g.d;
    let mut per_turn = 0;
    for &c in &g.players[p].cities {
        for k in 0..ffh_core::defs::NUM_CITY_PLOTS {
            let Some(q) = g.cities[c].working_plot[k].then(|| g.city_index_plot(c, k)).flatten() else { continue };
            for (y, info) in d.yields.iter_enumerated() {
                if info.golden_age_yield != 0 && g.map.plots[q].yields[y.idx()] >= info.golden_age_yield_threshold {
                    per_turn += info.golden_age_yield * BUILDING_YIELD_WEIGHTS[y.idx()] * 10;
                }
            }
        }
    }
    // (The rules start it with one turn more: `city/buildings.rs`.)
    per_turn * (g.player_get_golden_age_length(p) + 1) / (2 * horizon(g))
}

/// What a gold a turn is worth to `p` in building points, from its finances (Phase 4b, gold's
/// function; docs/AI_LOG.md, "Gold by the finance state"). Where the research slider can move
/// up, a gold more a turn moves it: the beakers it makes at the empire's research modifiers over
/// its gold modifiers (commerce-weighted over its cities), at [`gold_beaker_points`] a beaker. At
/// its top (research and culture take everything) or with no slider, a gold more is kept: the
/// gold column (80). Rising as the treasury's reserve runs out at the target research share
/// (`finance::Finance::deficit`): by the share of the [`horizon`] the deficit would go unpaid, up
/// to twice the base with nothing in reserve. Read where a building saves maintenance
/// (`production::generic_building_value`, `production::is_finance_building`,
/// `mana::node_value`) and, on the deal scale, by [`gold_deal_percent`].
pub fn gold_points(g: &Game, p: PlayerId) -> i32 {
    gold_points_at(g, p, crate::finance::state(g, p).deficit())
}

/// [`gold_points`] with a deficit of `deficit` gold a turn at the target research share.
pub fn gold_points_at(g: &Game, p: PlayerId, deficit: i32) -> i32 {
    let f = crate::finance::state(g, p);
    let pl = &g.players[p];
    let culture = pl.commerce_percent[CommerceType::COMMERCE_CULTURE.idx()];
    let research = pl.commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()];
    let (mut r, mut gm) = (0i64, 0i64);
    if f.flexible && research + culture < 100 {
        for &c in &pl.cities {
            let y = g.city_yield_rate(c, YieldType::YIELD_COMMERCE).max(0) as i64;
            r += y * g.city_total_commerce_rate_modifier(c, CommerceType::COMMERCE_RESEARCH) as i64;
            gm += y * g.city_total_commerce_rate_modifier(c, CommerceType::COMMERCE_GOLD) as i64;
        }
    }
    gold_points_of(f.flexible && research + culture < 100, r, gm, deficit, f.gold, horizon(g))
}

/// [`gold_points`] from what it reads: whether the slider can move research up (`movable`), the
/// empire's commerce at its research and at its gold modifiers (`r`, `gm`), the deficit a turn at
/// the target research share, the treasury and the horizon.
fn gold_points_of(movable: bool, r: i64, gm: i64, deficit: i32, gold: i32, h: i32) -> i32 {
    let base = if !movable {
        BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_GOLD.idx()] * 10
    } else if r > 0 && gm > 0 {
        (gold_beaker_points() as i64 * r / gm) as i32
    } else {
        gold_beaker_points()
    };
    if deficit <= 0 {
        return base;
    }
    let reserve = (gold / deficit).clamp(0, h);
    base + base * (h - reserve) / h
}

/// A gold in a deal, in percent of its face value (C++ `AI_goldTradeValuePercent`:
/// `trade::gold_trade_value_percent`, read by `trade::deal_val`, `prices.rs`, `crusade.rs`,
/// `diplomacy.rs`): 200% for a gold worth a beaker, [`gold_points`] against
/// [`gold_beaker_points`] (C++ 200, or 300 when broke).
pub fn gold_deal_percent(g: &Game, p: PlayerId) -> i32 {
    200 * gold_points(g, p) / gold_beaker_points()
}

/// Civic points for a gold a turn of upkeep or maintenance (`empire::civic_value`, also the
/// commission saving): 15, or 40 when `strained`. `civic_value` passes a research and culture
/// share under 50% (`economy::spend_pct`) and takes the larger of that and `finance::gold_value`,
/// which passes a movable slider with a share under 50% or a structural deficit. Not
/// [`gold_points`]: a gold at the building scale's level (9 civic points against 15) tipped
/// City States into the former farm-based Aristocracy (docs/AI_LOG.md,
/// "Gold by the finance state"), so the civic scale keeps its pair until the civics domain
/// derives the terms it trades against.
pub fn civic_gold_value(strained: bool) -> i32 {
    if strained {
        40
    } else {
        15
    }
}

// ---------------------------------------------------------------------------------------------
// Civic points (`empire::civic_value`)
// ---------------------------------------------------------------------------------------------

/// Civic points for one point a turn of each yield (food, production, commerce): on every worked
/// improvement a civic changes (`empire::civic_value`); the food column also for a citizen's food
/// a civic saves (`empire::civic_value`).
pub const CIVIC_YIELD_WEIGHTS: [i32; YieldType::NUM] = [20, 15, 9];

/// Civic points for one percent of each yield's modifier (food, production, commerce): per ten
/// citizens of the empire for an empire-wide modifier, once for the capital's
/// (`empire::civic_value`).
pub const CIVIC_YIELD_MODIFIER_WEIGHTS: [i32; YieldType::NUM] = [3, 3, 2];

/// Building points to a civic point: the civic scale counts a point a turn once, the building scale
/// ten times (a hammer a turn is 15 civic points, 150 building points).
pub const CIVIC_POINT: i32 = 10;

/// Building points for a Great Person point a turn, as a building's (`production::building_value`),
/// read by a civic's great people modifier (`empire::derived_value`).
pub const GREAT_PERSON_POINT: i32 = 40;

/// What a civic's `n` happiness in city `c` is worth in civic points ([`happiness_points`]):
/// for a civic `held`, what losing it would cost; for any other, what gaining it would bring.
pub fn civic_happiness(g: &Game, c: CityId, n: i32, held: bool) -> i32 {
    if n == 0 {
        return 0;
    }
    (if held { -happiness_points(g, c, -n) } else { happiness_points(g, c, n) }) / CIVIC_POINT
}

/// [`civic_happiness`] for health ([`health_points`]).
pub fn civic_health(g: &Game, c: CityId, n: i32, held: bool) -> i32 {
    if n == 0 {
        return 0;
    }
    (if held { -health_points(g, c, -n) } else { health_points(g, c, n) }) / CIVIC_POINT
}

/// [`civic_happiness`] for food a turn ([`food_points`]).
pub fn civic_food(g: &Game, c: CityId, n: i32, held: bool) -> i32 {
    if n == 0 {
        return 0;
    }
    (if held { -food_points(g, c, -n) } else { food_points(g, c, n) }) / CIVIC_POINT
}

/// What a civic's `growth_food_modifier` of `m` percent is worth in city `c`, in civic points: the
/// growths it brings sooner at the city's surplus now ([`growth_points`]). For a civic `held`, whose
/// change is in the food a growth takes now, what dropping it would cost.
pub fn civic_growth(g: &Game, c: CityId, m: i32, held: bool) -> i32 {
    if m == 0 || m <= -100 {
        return 0;
    }
    let (s, kept) = (g.city_food_difference(c, true), g.cities[c].max_food_kept_percent);
    let now = growth_points(g, c, s, kept);
    (if held { now - growth_points_at(g, c, s, kept, 100 * 100 / (100 + m)) } else { growth_points_at(g, c, s, kept, 100 + m) - now }) / CIVIC_POINT
}

/// What `added` culture (x100 a turn, less when negative) in city `c` is worth in civic points:
/// the culture weight of [`BUILDING_COMMERCE_WEIGHTS`], or in a city a cultural victory needs the
/// commerce the slider would spend for it ([`victory_culture_points`]).
pub fn civic_culture(g: &Game, c: CityId, added: i32) -> i32 {
    if added == 0 {
        return 0;
    }
    match victory_culture_points(g, c, added.abs()) {
        Some(v) => added.signum() * v / CIVIC_POINT,
        None => added * BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_CULTURE.idx()] / 100,
    }
}

/// The most civic hysteresis, the upper limit of `empire::switch_gain`: the summed gain in civic points over the current civics' values a
/// revolution must exceed (`ext::civic_cadence` for `empire::civics`; a Spiritual leader's is
/// the trait's), and the gain one cheaper civic must exceed over the current one for a structural
/// deficit to review civics early (`finance::civics_due`), in both on top of the anarchy's cost
/// (`empire::anarchy_cost`).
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

/// Worker points for one point a turn of food to the plot's working city of ours, with food
/// `surplus` and `happy_room` content citizens to spare: 30 while it can grow and grows slowly
/// (surplus under 2), 22 while it can grow, 12 at its happy cap. Since Phase 4b's workers read
/// only by a chop (`workers::clearing_value`: the yields the cleared feature took with it); an
/// improvement is priced by what the citizens work ([`plot_change_points`]).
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
/// [`WORKER_COMMERCE_WEIGHT`] at 50% to twice it at 0%. Read by a chop, as
/// [`worker_food_weight`].
pub fn worker_commerce_weight(research_pct: i32) -> i32 {
    if research_pct < 50 {
        WORKER_COMMERCE_WEIGHT * (200 - 2 * research_pct) / 100
    } else {
        WORKER_COMMERCE_WEIGHT
    }
}

/// What a commerce a turn in city `c` is worth, in building points: the commerce goes through its
/// owner's slider (`commerce_percent`) and the city's commerce modifiers, research at the beaker
/// rate ([`gold_beaker_points`]), gold at `gold` ([`gold_points`], read once by the caller),
/// culture and espionage at their columns of [`BUILDING_COMMERCE_WEIGHTS`]. Read by an
/// improvement's value ([`city_work`]); the building scale keeps its flat commerce column.
pub fn commerce_points(g: &Game, c: CityId, gold: i32) -> i32 {
    let pct = &g.players[g.cities[c].owner].commerce_percent;
    let total: i64 = (0..CommerceType::NUM)
        .map(|k| {
            let ct = CommerceType::from_usize(k);
            let w = if ct == CommerceType::COMMERCE_GOLD { gold } else { BUILDING_COMMERCE_WEIGHTS[k] * 10 };
            pct[k] as i64 * g.city_total_commerce_rate_modifier(c, ct) as i64 * w as i64
        })
        .sum();
    (total / 10_000) as i32
}

/// What city `c`'s citizens work over the [`horizon`], read once for many plots of the city
/// ([`city_work`], [`plot_change_points`]): every plot it can work now by what it gives
/// ([`CityWork::points`], best first), the default specialist, the citizens at work now, and the
/// turns of its growths within the horizon before its caps (at its food surplus now).
pub struct CityWork {
    /// Building points a yield a turn: food and production at [`BUILDING_YIELD_WEIGHTS`],
    /// commerce through the slider ([`commerce_points`]).
    w: [i32; YieldType::NUM],
    plots: Vec<i32>,
    spec: i32,
    working: i32,
    grows: Vec<i32>,
    h: i32,
}

impl CityWork {
    /// The points of plot yields `y` for this city's work.
    pub fn points(&self, y: &[i32; YieldType::NUM]) -> i32 {
        weighted_yield_points(y, &self.w)
    }
}

/// An improvement's food a turn in a city its happiness or health cap stops, in building points:
/// the old worker weight's food at the happy cap against its hammer (12 : 18), at the building
/// hammer's 150. A judgment, as the flat food is: the caps rise, so the food is worth something,
/// but less than in a city that grows on it (docs/AI_LOG.md, "Worker jobs by what the citizens
/// work": at the flat 200 the improvements traded hammers for food a capped city could not use).
pub const FOOD_POINTS_AT_CAP: i32 = 100;

/// [`CityWork`] for city `c`, a gold a turn worth `gold` building points to its owner
/// ([`gold_points`]).
pub fn city_work(g: &Game, c: CityId, gold: i32) -> CityWork {
    let city = &g.cities[c];
    let h = horizon(g);
    let s = g.city_food_difference(c, true);
    let grows = if s > 0 {
        growth_times(g, c, growth_room(g, c).clamp(0, h), s, city.max_food_kept_percent)
    } else {
        Vec::new()
    };
    let mut w = FLAT_YIELD_POINTS;
    w[YieldType::YIELD_COMMERCE.idx()] = commerce_points(g, c, gold);
    if growth_room(g, c) <= 0 {
        w[YieldType::YIELD_FOOD.idx()] = FOOD_POINTS_AT_CAP;
    }
    CityWork {
        plots: plot_points_at(g, c, true, &w),
        spec: specialist_points_at(g, c, &w),
        working: city.population - g.city_angry_population(c, 0),
        grows: grows.into_iter().filter(|&t| t < h).collect(),
        h,
        w,
    }
}

/// What changing one plot of a city ([`CityWork`]) is worth, in building points
/// (docs/AI_ARCHITECTURE.md, section 5.3): the plot gives `old` points now (`None`: the city
/// cannot work it now) and, from `start` turns on (the change's travel and build time), the points
/// of `stages`, each reached once the plot has been worked the turns it gives (an improvement
/// that grows while worked: a Cottage, then a Hamlet, ...; the first stage at 0). Each turn the
/// city's citizens at work (now, and one more at each growth) take the best plots it can work, or
/// the default specialist; the change is worth what they work with it over what they work without
/// it, summed over the turns from `start` to the horizon and divided by the horizon, so a lasting
/// point a turn on a plot worked from now is worth its weight counted ten times, as building
/// points count it. Nothing for a plot no citizen would work within the horizon.
///
/// Food here is a judgment, not derived ([`city_work`]'s weights): the flat
/// [`BUILDING_YIELD_WEIGHTS`] food (200 a food a turn), every turn, and [`FOOD_POINTS_AT_CAP`]
/// (100) in a city its caps stop, about ten and five times what [`food_points`] gives a building's
/// food in the same city. Priced by the growths it brings within the horizon (as [`food_points`] does), or
/// at the flat weight only until the caps stop the city, the AI built Mines and Cottages for Farms
/// and its cities ended 29% and 15% smaller (docs/AI_LOG.md, "Worker food by the growths it
/// brings, or to the cap").
pub fn plot_change_points(cw: &CityWork, old: Option<i32>, stages: &[(i32, i32)], start: i32) -> i32 {
    let h = cw.h;
    if start >= h || stages.is_empty() {
        return 0;
    }
    let spec = cw.spec;
    let top = |list: &[i32], n: i32| -> i32 { (0..n.max(0) as usize).map(|k| list.get(k).copied().unwrap_or(0).max(spec)).sum() };
    let mut rest = cw.plots.clone();
    if let Some(o) = old {
        if let Some(i) = rest.iter().position(|&x| x == o) {
            rest.remove(i);
        }
    }
    let lists: Vec<Vec<i32>> = stages
        .iter()
        .map(|&(_, v)| {
            let mut l = rest.clone();
            let at = l.iter().position(|&x| x < v).unwrap_or(l.len());
            l.insert(at, v);
            l
        })
        .collect();
    let (mut stage, mut worked, mut total) = (0usize, 0, 0);
    let mut n = cw.working + cw.grows.iter().filter(|&&t| t <= start).count() as i32;
    let mut next = cw.grows.iter().position(|&t| t > start).unwrap_or(cw.grows.len());
    for t in start..h {
        while next < cw.grows.len() && cw.grows[next] <= t {
            n += 1;
            next += 1;
        }
        total += top(&lists[stage], n) - top(&cw.plots, n);
        // The plot is worked this turn when it ranks among the citizens' plots: it grows.
        let v = stages[stage].1;
        if v > spec && (lists[stage].iter().filter(|&&x| x > v).count() as i32) < n {
            worked += 1;
            if stage + 1 < stages.len() && worked >= stages[stage + 1].0 {
                stage += 1;
            }
        }
    }
    total / h
}

/// Building points of a hammer a turn ([`BUILDING_YIELD_WEIGHTS`] counted ten times) against
/// worker points ([`WORKER_PRODUCTION_WEIGHT`]): a derived improvement value
/// ([`plot_change_points`]) is read on the worker scale at the hammer's rate, so that roads,
/// chops, resource connections and the cards' improvements, priced in worker points, compare
/// with it.
pub fn building_to_worker_points(points: i32) -> i32 {
    points * WORKER_PRODUCTION_WEIGHT / (BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] * 10)
}

// ---------------------------------------------------------------------------------------------
// Static points (`values::StaticValues::building_value`)
// ---------------------------------------------------------------------------------------------

/// Static points for one point a turn of each yield (food, production, commerce) a building
/// gives; the commerce column also for each point of commerce.
pub const STATIC_YIELD_WEIGHTS: [i32; YieldType::NUM] = [30, 25, 12];

/// Static points for one percent of each yield's modifier (food, production, commerce).
pub const STATIC_YIELD_MODIFIER_WEIGHTS: [i32; YieldType::NUM] = [2, 3, 2];

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A city of ours of size 3 on the test landmass, its happiness and health room set to
    /// `happy` and `health` (content citizens and health to spare).
    pub(crate) fn city_with_room(happy: i32, health: i32) -> (Game, CityId) {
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

    /// The end of unhappiness is worth each angry citizen's work now, and the growths past the cap;
    /// nothing in a city that knows none, nor in one too far below its cap to reach it.
    #[test]
    fn no_unhappiness_is_worth_the_angry_citizens_and_the_growth_past_the_cap() {
        let (mut g, c) = city_with_room(-1, 5);
        assert!(no_unhappiness_points(&g, c) >= citizen_points(&g, c, false) && citizen_points(&g, c, false) > 0);
        let one = no_unhappiness_points(&g, c);
        g.city_change_extra_happiness(c, -20);
        assert_eq!(g.city_angry_population(c, 0), 3);
        let three = no_unhappiness_points(&g, c);
        assert!(three > one, "every citizen angry, and no more than the citizens there are");
        g.city_change_extra_happiness(c, -20);
        assert_eq!(no_unhappiness_points(&g, c), three);
        g.city_change_no_unhappiness_count(c, 1);
        assert_eq!(no_unhappiness_points(&g, c), 0);
        let (g, c) = growing_city(0, 9);
        assert!(no_unhappiness_points(&g, c) > 0, "at its cap it grows on");
        let (g, c) = growing_city(30, 9);
        assert_eq!(no_unhappiness_points(&g, c), 0, "a cap it never reaches");
    }

    /// A citizen given at once is worth his work until the city would have grown him itself, and every
    /// later growth comes a growth sooner; nothing at a cap.
    #[test]
    fn a_citizen_given_at_once_is_worth_the_growth_he_saves() {
        let (g, c) = city_with_room(0, 9);
        assert_eq!(new_citizens_points(&g, c, 1), 0, "at the happiness cap");
        let (g, c) = growing_city(1, 9);
        let one = new_citizens_points(&g, c, 1);
        let next = growth_turns(&g, c, 1, g.city_food_difference(c, true));
        assert!(one > 0);
        assert_eq!(one, citizen_points(&g, c, true) * (100 - horizon_share(&g, next)) / 100, "room for one");
        let (g, c) = growing_city(9, 9);
        assert!(new_citizens_points(&g, c, 1) > one, "the growths after him come sooner too");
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

    /// A city whose owner ignores food neither grows nor pays for its sick citizens: health, food,
    /// food kept, and happiness for a citizen to come are worth nothing to it; an angry citizen
    /// made content still works.
    #[test]
    fn food_and_health_are_worth_nothing_to_a_city_that_ignores_food() {
        let (mut g, c) = city_with_room(3, -1);
        assert!(health_points(&g, c, 1) > 0 && health_points(&g, c, -4) < 0);
        g.players[PlayerId(0)].ignore_food = true;
        assert_eq!((health_points(&g, c, 1), health_points(&g, c, -4)), (0, 0), "sick citizens cost it nothing");
        let (mut g, c) = growing_city(4, 4);
        assert!(food_points(&g, c, 1) > 0);
        assert!(growth_turns(&g, c, 1, 5).is_some());
        g.players[PlayerId(0)].ignore_food = true;
        assert_eq!((food_points(&g, c, 1), food_kept_points(&g, c, 20)), (0, 0));
        assert_eq!(growth_turns(&g, c, 1, 5), None, "it never grows by food");
        let (mut g, c) = growing_city(0, 4);
        g.players[PlayerId(0)].ignore_food = true;
        assert_eq!(happiness_points(&g, c, 1), 0, "at the cap: no citizen to come");
        let (mut g, c) = city_with_room(-1, 5);
        g.players[PlayerId(0)].ignore_food = true;
        assert_eq!(happiness_points(&g, c, 1), citizen_points(&g, c, false), "an angry citizen works at once");
        assert_eq!(eaten_weights(&g, PlayerId(0), [20, 15, 7]), [0, 15, 7]);
        assert_eq!(eaten_weights(&g, PlayerId(1), [20, 15, 7]), [20, 15, 7]);
    }

    /// [`city_with_room`], every land plot of its work area a cottage on grassland (2 food, 1
    /// commerce: a grown citizen gives a commerce more than it eats), its citizens at work.
    pub(crate) fn growing_city(happy: i32, health: i32) -> (Game, CityId) {
        let (mut g, c) = city_with_room(happy, health);
        let cottage = g.d.t::<ImprovementType>("IMPROVEMENT_COTTAGE");
        for i in 0..g.city_num_city_plots(c) as usize {
            if let Some(q) = g.city_index_plot(c, i).filter(|&q| i != ffh_core::defs::CITY_HOME_PLOT && !g.plot_is_water(q)) {
                g.plot_set_improvement_type(q, Some(cottage));
            }
        }
        g.city_assign_working_plots(c);
        (g, c)
    }

    /// A food a turn is worth the citizens it grows sooner within the horizon, and nothing while
    /// the happiness or the health cap stops the city; food kept likewise, from the second growth.
    #[test]
    fn food_is_worth_the_citizens_it_grows() {
        let (g, c) = growing_city(4, 4);
        let surplus = g.city_food_difference(c, true);
        assert!(surplus > 0, "surplus {surplus}");
        let grown = citizen_points(&g, c, true);
        assert!(grown > 0);
        let one = food_points(&g, c, 1);
        assert!(one > 0, "a growing city grows sooner");
        assert!(one <= 4 * grown, "at most the citizens it has room for, over the whole horizon");
        assert_eq!(food_points(&g, c, 1), growth_points(&g, c, surplus + 1, g.cities[c].max_food_kept_percent) - growth_points(&g, c, surplus, g.cities[c].max_food_kept_percent));
        assert!(food_points(&g, c, -1) <= 0);
        assert!(food_kept_points(&g, c, 20) >= 0);
        let (g, c) = city_with_room(0, 4);
        assert_eq!((food_points(&g, c, 2), food_kept_points(&g, c, 20)), (0, 0), "the happiness cap stops the city");
        let (g, c) = city_with_room(4, 0);
        assert_eq!((food_points(&g, c, 2), food_kept_points(&g, c, 20)), (0, 0), "the health cap stops the city");
    }

    /// A Lighthouse's food is a food on each water plot the city's citizens work.
    #[test]
    fn a_lighthouse_feeds_the_water_plots_worked() {
        let mut g = crate::testkit::one_landmass_game(43);
        let c = g.player_init_city(PlayerId(0), 6, 3, true, true);
        g.city_set_population(c, 2);
        let n = g.city_num_city_plots(c) as usize;
        for i in 0..n {
            if g.cities[c].working_plot[i] {
                g.city_set_working_plot(c, i, false);
            }
        }
        let water: Vec<usize> = (1..n).filter(|&i| g.city_index_plot(c, i).is_some_and(|q| g.plot_is_water(q))).collect();
        assert!(water.len() >= 2, "a coastal city");
        let lighthouse = g.d.t::<BuildingType>("BUILDING_LIGHTHOUSE");
        assert_eq!(building_food(&g, c, &g.d.buildings[lighthouse]), 0, "no water plot worked");
        g.city_set_working_plot(c, water[0], true);
        g.city_set_working_plot(c, water[1], true);
        assert_eq!(building_food(&g, c, &g.d.buildings[lighthouse]), 2);
    }

    /// Food kept shortens the growths after the next one: worth nothing to a city with room for one
    /// growth only, something to one with room for several that come within the horizon.
    #[test]
    fn food_kept_shortens_the_growths_after_the_next() {
        let (g, c) = city_with_room(1, 5);
        assert_eq!(food_kept_points(&g, c, 20), 0, "one growth only: its food is stored already");
        let (mut g, c) = growing_city(6, 6);
        g.cities[c].food = 0;
        let s = g.city_food_difference(c, true);
        assert!(s > 0, "surplus {s}");
        let times = growth_times(&g, c, 3, s, 0);
        let kept = growth_times(&g, c, 3, s, 50);
        assert_eq!(times[0], kept[0], "the next growth needs the food it needs");
        assert!(kept[1] < times[1] && kept[2] < times[2], "surplus {s}: {times:?} against {kept:?}");
        if kept[1] < horizon(&g) {
            assert!(food_kept_points(&g, c, 50) > 0);
        }
    }

    /// Culture is worth the plots the next border level adds, from the turn it comes, where the
    /// city's citizens lack plots as good; nothing where its plots are enough, or when the next
    /// level adds no plot it can work.
    #[test]
    fn culture_is_worth_the_plots_of_the_next_border_level() {
        let (mut g, c) = city_with_room(12, 12);
        assert_eq!(g.cities[c].culture_level.map(|l| l.idx()), Some(1), "a new city's borders are the plots around it");
        assert!(building_culture_x100(&g, c, &g.d.buildings[g.d.t::<BuildingType>("BUILDING_MONUMENT")]) > 0);
        assert_eq!(border_points(&g, c, 200), 0, "three citizens, eight grassland plots, the same grassland beyond");
        g.city_set_population(c, 11);
        assert!(g.city_angry_population(c, 0) == 0 && plot_points(&g, c, true).len() < 11);
        let v = border_points(&g, c, 200);
        assert!(v > 0, "citizens without a plot work the new ring");
        assert!(border_points(&g, c, 400) >= v, "sooner is worth more");
        assert_eq!(border_points(&g, c, 0), 0);
        let fledgling = CultureLevelType::from_usize(2);
        g.city_set_culture_level(c, Some(fledgling), true);
        assert_eq!(border_points(&g, c, 200), 0, "the next level adds no plot of the work area");
    }

    /// A wider work area is worth its plots that we own, to citizens the inner plots leave without
    /// good land; nothing where none is ours, nor in a city that works them already.
    #[test]
    fn a_wider_work_area_is_worth_the_plots_it_adds() {
        let (mut g, c) = city_with_room(40, 40);
        let (d, p) = (g.d, PlayerId(0));
        let slums = d.t::<BuildingType>("BUILDING_CITY_OF_A_THOUSAND_SLUMS");
        g.city_set_population(c, 12);
        assert_eq!(g.city_angry_population(c, 0), 0);
        let desert = d.t::<TerrainType>("TERRAIN_DESERT");
        for i in (0..g.city_num_city_plots(c) as usize).filter(|&i| i != ffh_core::defs::CITY_HOME_PLOT) {
            let q = g.city_index_plot(c, i).unwrap();
            g.plot_set_terrain_type(q, desert, false);
        }
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        let ring: Vec<PlotIdx> = (ffh_core::utils::NUM_CITY_PLOTS_RADIUS_2 as usize..ffh_core::defs::NUM_CITY_PLOTS)
            .filter_map(|i| g.plot_xy(x, y, ffh_core::utils::CITY_PLOT_X[i], ffh_core::utils::CITY_PLOT_Y[i]))
            .filter(|&q| !g.plot_is_water(q))
            .collect();
        for &q in &ring {
            g.plot_set_owner(q, None, false, false);
        }
        assert_eq!(radius_points(&g, c, 3), 0, "no plot of the ring is ours");
        let without = crate::production::building_value(&g, c, slums, 0);
        for &q in &ring {
            g.plot_set_owner(q, Some(p), false, false);
        }
        let points = radius_points(&g, c, 3);
        assert!(points > 0, "citizens without good land work the ring");
        assert_eq!(crate::production::building_value(&g, c, slums, 0) - without, points);
        g.city_set_plot_radius(c, 3);
        assert_eq!(radius_points(&g, c, 3), 0, "the city works them already");
    }

    /// A Kuriotates settlement (radius 1) gains the second ring too, whether or not the third is
    /// ours; an outpost, which can build nothing, gains none.
    #[test]
    fn a_wider_work_area_is_worth_the_second_ring_to_a_settlement() {
        use ffh_core::utils::{CITY_PLOT_X, CITY_PLOT_Y, NUM_CITY_PLOTS_RADIUS_2};
        let (mut g, c) = city_with_room(40, 40);
        let (d, p) = (g.d, PlayerId(0));
        g.city_set_population(c, 12);
        assert_eq!(g.city_angry_population(c, 0), 0);
        g.cities[c].settlement = true;
        g.city_set_plot_radius(c, 1);
        assert_eq!(g.city_num_city_plots(c), 9);
        let desert = d.t::<TerrainType>("TERRAIN_DESERT");
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        for i in 1..ffh_core::defs::NUM_CITY_PLOTS {
            let Some(q) = g.plot_xy(x, y, CITY_PLOT_X[i], CITY_PLOT_Y[i]) else { continue };
            if i < 9 {
                g.plot_set_terrain_type(q, desert, false);
            } else {
                g.plot_set_owner(q, None, false, false);
            }
        }
        assert_eq!(radius_points(&g, c, 3), 0, "no plot past the first ring is ours");
        for i in 9..NUM_CITY_PLOTS_RADIUS_2 as usize {
            if let Some(q) = g.plot_xy(x, y, CITY_PLOT_X[i], CITY_PLOT_Y[i]).filter(|&q| !g.plot_is_water(q)) {
                g.plot_set_owner(q, Some(p), false, false);
            }
        }
        assert!(radius_points(&g, c, 3) > 0, "citizens without good land work the second ring");
        g.cities[c].outpost = true;
        assert_eq!(radius_points(&g, c, 3), 0, "an outpost builds nothing");
    }

    /// A changed plot is worth what the city's citizens work with it over what they work without
    /// it, from the turn it is done, over the horizon: in full on a plot worked now, nothing on a
    /// plot no citizen takes, from its growth on a plot the next citizen takes; an improvement that
    /// grows while worked counts its next stage from the turn it reaches it.
    #[test]
    fn a_changed_plot_is_worth_what_the_citizens_work_with_it() {
        let cw = |plots: Vec<i32>, working: i32, grows: Vec<i32>| CityWork { w: FLAT_YIELD_POINTS, plots, spec: 100, working, grows, h: 20 };
        // Two citizens on plots of 600 and 500; a plot of 400 unworked.
        let city = cw(vec![600, 500, 400], 2, vec![]);
        assert_eq!(plot_change_points(&city, Some(500), &[(0, 650)], 0), 150, "worked now: +150 a turn, all the horizon");
        assert_eq!(plot_change_points(&city, Some(500), &[(0, 650)], 10), 75, "done halfway");
        assert_eq!(plot_change_points(&city, Some(500), &[(0, 650)], 20), 0, "done at the horizon");
        assert_eq!(plot_change_points(&city, Some(400), &[(0, 450)], 0), 0, "no citizen works it");
        assert_eq!(plot_change_points(&city, Some(400), &[(0, 700)], 0), 200, "it takes a citizen from the 500");
        // A growth at turn 5 puts the third citizen on it.
        let grows = cw(vec![600, 500, 400], 2, vec![5]);
        assert_eq!(plot_change_points(&grows, Some(400), &[(0, 450)], 0), 50 * 15 / 20);
        // A cottage-like plot: 50 more once worked 4 turns.
        assert_eq!(plot_change_points(&city, Some(500), &[(0, 550), (4, 600)], 0), (50 * 20 + 50 * 16) / 20);
        assert_eq!(plot_change_points(&city, Some(400), &[(0, 450), (4, 900)], 0), 0, "unworked, it never grows");
        assert_eq!(building_to_worker_points(BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] * 10), WORKER_PRODUCTION_WEIGHT);
    }

    /// A gold is the gold column (80) with the slider at its top or fixed; below it, the beakers it
    /// frees (90 x the commerce at the research modifiers over the commerce at the gold
    /// modifiers); rising as the reserve runs out, to twice the base with nothing in reserve.
    #[test]
    fn a_gold_is_the_research_it_frees_more_as_the_reserve_runs_out() {
        let gold_col = BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_GOLD.idx()] * 10;
        assert_eq!(gold_col, 80);
        assert_eq!(gold_beaker_points(), 90);
        assert_eq!(gold_points_of(false, 150, 100, 0, 0, 20), 80, "the slider at its top");
        assert_eq!(gold_points_of(true, 150, 100, 0, 0, 20), 90 * 150 / 100, "below it: 90 x r / gm");
        assert_eq!(gold_points_of(true, 0, 0, 0, 0, 20), 90, "no commerce: a beaker");
        assert_eq!(gold_points_of(true, 100, 100, 5, 0, 20), 180, "an empty reserve: twice");
        assert_eq!(gold_points_of(false, 0, 0, 5, 0, 20), 160);
        assert_eq!(gold_points_of(true, 100, 100, 5, 50, 20), 90 + 90 * 10 / 20, "half the horizon in reserve");
        assert_eq!(gold_points_of(true, 100, 100, 5, 500, 20), 90, "the horizon in reserve");

        // In a game: one city of ours without buildings, no deficit.
        let (mut g, c) = city_with_room(3, 3);
        let p = PlayerId(0);
        g.player_set_commerce_percent(p, CommerceType::COMMERCE_RESEARCH, 100);
        assert!(g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH));
        assert_eq!(crate::finance::state(&g, p).deficit(), 0);
        assert_eq!(gold_points(&g, p), 80, "the slider at its top");
        assert_eq!(gold_deal_percent(&g, p), 200 * 80 / 90);
        assert_eq!(commerce_points(&g, c, 80), 90, "every commerce a beaker");
        g.player_set_commerce_percent(p, CommerceType::COMMERCE_RESEARCH, 60);
        assert_eq!(g.players[p].commerce_percent[CommerceType::COMMERCE_GOLD.idx()], 40);
        assert_eq!(gold_points(&g, p), 90, "no modifiers: a gold frees a beaker");
        assert_eq!(gold_deal_percent(&g, p), 200);
        assert_eq!(commerce_points(&g, c, 90), (60 * 90 + 40 * 90) / 100);
        assert_eq!(commerce_points(&g, c, 160), (60 * 90 + 40 * 160) / 100, "the gold share at the gold's worth");
    }
}
