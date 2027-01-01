//! Finance: avoid and escape the zero-research death spiral (docs/AI.md, "Finance").
//!
//! An empire whose costs (city maintenance, civic upkeep, unit support, all inflated) eat its
//! commerce pushes the research slider down to pay them; with research at zero it never
//! reaches the techs that would cut those costs (City States, Aristocracy, Courthouses), so it
//! stays there for the rest of the game. [`state`] reads the empire's finances from the rules'
//! own numbers (C++ `calculateInflatedCosts` and its parts, the commerce rates): the gold rate
//! at the research share we want to keep (60% at peace, 40% at war), the cost breakdown,
//! whether the deficit is *structural* (maintenance and civic upkeep alone eat what that share
//! leaves for gold) or *temporary* (unit support, which can be shed), and the turns of reserve
//! left. The responses, each behind a single hook in a shared module:
//! - **civics** (`empire::civic_value`, `empire::civics`): upkeep and maintenance are valued as
//!   gold at the rate of a broke empire as soon as the deficit is structural ([`gold_value`]),
//!   maintenance from the cities' actual distance and number-of-cities parts
//!   ([`civic_maintenance_x100`]) less the unit charges covered by the civic.
//!   A structural deficit re-checks civics outside the 10-turn cadence
//!   when a cheaper civic would win ([`civics_due`]);
//! - **unit support** (`empire::disband`): built units are kept, More Naval AI's rule -- at
//!   peace, the military unit of least value goes while costs take more than 60% of the commerce
//!   ([`disband_military`]); idle workers beyond the need while support keeps research below its
//!   target ([`disband_workers`]);
//! - **research** (`empire::research`): the cheapest tech that unlocks a cost-cutting civic or
//!   a Courthouse-like building, while research is down to 30% or the deficit is structural
//!   and its savings repay its beakers before the game ends ([`escape_tech`]);
//! - **citizens** (ffh-core `governor_weights`): commerce is weighted by the same measured
//!   shortfall, computed there from the rules;
//! - **expansion**: [`city_affordable`] for the settler logic (not wired in).
//!
//! Everything is a pure function of the game state: no cache, no random draw.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// The empire's finances this turn (see the module docs).
#[derive(Clone, Copy, Debug, Default)]
pub struct Finance {
    /// Gold + research commerce at the current sliders.
    pub commerce: i32,
    /// City maintenance, civic upkeep and unit cost + supply (before inflation).
    pub maintenance: i32,
    pub civics: i32,
    pub units: i32,
    /// Inflation, percent.
    pub inflation: i32,
    /// All costs, inflated.
    pub costs: i32,
    /// The research share we want to keep: 60% at peace, 40% at war.
    pub target: i32,
    /// Net gold per turn with research at `target`.
    pub gold_at_target: i32,
    /// Net gold per turn now, and the treasury.
    pub rate: i32,
    pub gold: i32,
    pub research_pct: i32,
    /// The research slider can move (FfH: not for every civ).
    pub flexible: bool,
    pub at_war: bool,
}

impl Finance {
    /// Gold per turn missing to research at the target share.
    pub fn deficit(&self) -> i32 {
        (-self.gold_at_target).max(0)
    }

    /// Unit support per turn, inflated.
    pub fn unit_costs(&self) -> i32 {
        self.units * (100 + self.inflation.max(0)) / 100
    }

    /// The deficit outlives every paid unit: maintenance and civic upkeep alone eat what the
    /// target research share leaves for gold.
    pub fn structural(&self) -> bool {
        self.flexible && self.gold_at_target + self.unit_costs() < 0
    }

    /// Percent of the commerce taken by costs.
    pub fn cost_share(&self) -> i32 {
        self.costs * 100 / self.commerce.max(1)
    }

    /// Percent of the commerce taken by unit support.
    pub fn unit_share(&self) -> i32 {
        self.unit_costs() * 100 / self.commerce.max(1)
    }

    /// Turns until the treasury is empty at the current rate (`i32::MAX` when not losing gold).
    pub fn reserve_turns(&self) -> i32 {
        if self.rate >= 0 {
            i32::MAX
        } else {
            self.gold / -self.rate
        }
    }

    /// Unit support takes a tenth of the commerce while research is below its target.
    pub fn support_heavy(&self) -> bool {
        self.flexible && self.units > 0 && self.unit_share() >= 10 && self.research_pct < self.target
    }
}

/// At war with a civ, or preparing a war.
fn at_war(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.teams.keys().any(|t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.at_war(team, t)) || crate::diplomacy::preparing_target(g, team).is_some()
}

/// The research share the empire wants to keep.
pub fn target_research(at_war: bool) -> i32 {
    if at_war {
        40
    } else {
        60
    }
}

/// The empire's finances now.
pub fn state(g: &Game, p: PlayerId) -> Finance {
    let pl = &g.players[p];
    let war = at_war(g, p);
    let target = target_research(war);
    let commerce = g.player_get_commerce_rate(p, CommerceType::COMMERCE_GOLD) + g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH);
    Finance {
        commerce,
        maintenance: g.player_get_total_maintenance(p),
        civics: g.player_get_civic_upkeep(p, None, false),
        units: g.player_calculate_unit_cost(p) + g.player_calculate_unit_supply(p),
        inflation: g.player_calculate_inflation_rate(p),
        costs: g.player_calculate_inflated_costs(p),
        target,
        gold_at_target: crate::economy::gold_at_research(g, p, target),
        rate: g.player_calculate_gold_rate(p),
        gold: pl.gold,
        research_pct: crate::economy::spend_pct(g, p),
        flexible: g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH),
        at_war: war,
    }
}

// ---------------------------------------------------------------------------------------------
// Civics
// ---------------------------------------------------------------------------------------------

/// Value of one gold per turn in `empire::civic_value` points (`valuation::civic_gold_value`):
/// strained for an empire that has pushed research below half to pay its bills, and already
/// before the slider has fallen when the deficit is structural.
pub fn gold_value(f: &Finance) -> i32 {
    crate::valuation::civic_gold_value(f.flexible && (f.research_pct < 50 || f.structural()))
}

/// City maintenance (x100 gold per turn, before inflation) split into the two parts civics
/// scale (C++ `calculateDistanceMaintenanceTimes100`, `calculateNumCitiesMaintenanceTimes100`),
/// with the player's current civic modifiers taken out and the cities' own modifiers
/// (Courthouses) applied.
fn maintenance_base_x100(g: &Game, p: PlayerId) -> (i64, i64) {
    let pl = &g.players[p];
    let (mut dist, mut num) = (0i64, 0i64);
    for &c in &pl.cities {
        let city = &g.cities[c];
        // C++ updateMaintenance: none in disorder, during We Love the King Day or at size 0.
        if g.city_is_disorder(c) || city.we_love_the_king_day || city.population <= 0 {
            continue;
        }
        let m = (100 + city.maintenance_modifier).max(0) as i64;
        dist += g.city_calculate_distance_maintenance_times100(c) as i64 * m / 100;
        num += g.city_calculate_num_cities_maintenance_times100(c) as i64 * m / 100;
    }
    let dm = (100 + pl.distance_maintenance_modifier).max(1) as i64;
    let nm = (100 + pl.num_cities_maintenance_modifier).max(1) as i64;
    (dist * 100 / dm, num * 100 / nm)
}

/// Gold per turn (x100, inflated) that running `civic` adds to city maintenance (negative: it
/// saves maintenance).
pub fn civic_maintenance_x100(g: &Game, p: PlayerId, civic: CivicType) -> i32 {
    let info = &g.d.civics[civic];
    if info.distance_maintenance_modifier == 0 && info.num_cities_maintenance_modifier == 0 {
        return 0;
    }
    let (dist, num) = maintenance_base_x100(g, p);
    let v = (dist * info.distance_maintenance_modifier as i64 + num * info.num_cities_maintenance_modifier as i64) / 100;
    (v * (100 + g.player_calculate_inflation_rate(p).max(0)) as i64 / 100) as i32
}

/// Maintenance less the ordinary upkeep this civic would actually save on today's army.
/// Unused slots are worth nothing. The rules apply the two difficulty multipliers first.
pub(crate) fn civic_expenses_x100(g: &Game, p: PlayerId, civic: CivicType) -> i32 {
    let rate = g.d.civics[civic].soldier_support_per_city;
    let mut cost = civic_maintenance_x100(g, p, civic);
    if rate > 0 {
        let saving = g.player_unit_cost_with_soldier_support(p, rate).soldier_support_saved;
        cost -= saving * (100 + g.player_calculate_inflation_rate(p).max(0));
    }
    cost
}

/// A civic's own upkeep, gold per turn (x100, inflated, as the rules inflate all costs).
pub(crate) fn civic_upkeep_x100(g: &Game, p: PlayerId, civic: CivicType) -> i32 {
    g.player_get_single_civic_upkeep(p, Some(civic), true) * (100 + g.player_calculate_inflation_rate(p).max(0))
}

/// Gold per turn (x100, inflated) attributable to a civic, including its own upkeep.
pub(crate) fn civic_cost_x100(g: &Game, p: PlayerId, civic: CivicType) -> i32 {
    civic_upkeep_x100(g, p, civic) + civic_expenses_x100(g, p, civic)
}

/// A structural deficit, outside the 10-turn civics cadence: is some civic cheaper
/// than the one we run in its option by at least 2 gold per turn, and better
/// overall by `empire::civic_value` (as the revolution test judges it)? Then civics are
/// re-checked now.
pub fn civics_due(g: &Game, p: PlayerId) -> bool {
    let f = state(g, p);
    if !f.structural() || g.players[p].revolution_timer > 0 || g.player_is_anarchy(p) {
        return false;
    }
    let d = g.d;
    let current = &g.players[p].civics;
    for opt in d.civic_options.keys() {
        let Some(cur) = current[opt] else { continue };
        let cur_cost = civic_cost_x100(g, p, cur);
        let mut cur_value = None;
        for c in d.civics.keys() {
            if c == cur || d.civics[c].civic_option_type != Some(opt) || !g.player_can_do_civics(p, Some(c)) {
                continue;
            }
            if civic_cost_x100(g, p, c) + 200 > cur_cost {
                continue;
            }
            let cur_v = *cur_value.get_or_insert_with(|| crate::empire::civic_value(g, p, cur));
            let mut new = current.clone();
            new[opt] = Some(c);
            if crate::empire::civic_value(g, p, c) > cur_v + crate::empire::switch_gain(g, p) + crate::empire::anarchy_cost(g, p, &new) {
                crate::trace!(g, p, "finance: structural deficit {} (commerce {}, costs {}%), {} is cheaper than {}", f.deficit(), f.commerce, f.cost_share(), d.civics[c].base.type_, d.civics[cur].base.type_);
                return true;
            }
        }
    }
    false
}

/// The commerce a hammer of city `c` is better turned into when its process could make gold or
/// research alike. While the slider can still rise, gold is as good as research (it pays for a higher
/// step); research once the slider is at its top and the empire, without the gold its cities' processes
/// make (or their choice would turn with itself), loses none and has its reserve and what it saves for.
pub(crate) fn process_commerce(g: &Game, c: CityId) -> CommerceType {
    let p = g.cities[c].owner;
    let pl = &g.players[p];
    let (gold, research, culture) = (CommerceType::COMMERCE_GOLD, CommerceType::COMMERCE_RESEARCH, CommerceType::COMMERCE_CULTURE);
    if g.player_is_commerce_flexible(p, research) && pl.commerce_percent[research.idx()] + pl.commerce_percent[culture.idx()] < 100 {
        return gold;
    }
    let made: i32 = pl.cities.iter().filter_map(|&o| g.city_production_process(o).map(|pr| g.city_yield_rate(o, YieldType::YIELD_PRODUCTION) * g.d.processes[pr].production_to_commerce_modifier[gold.idx()])).sum();
    let keep = crate::empire::treasury_reserve(g, p).max(crate::ext::gold_target(g, p));
    if g.player_calculate_gold_rate(p) * 100 >= made && pl.gold >= keep { research } else { gold }
}

// ---------------------------------------------------------------------------------------------
// Unit support
// ---------------------------------------------------------------------------------------------

/// While unit support keeps research below its target share
/// ([`Finance::support_heavy`]) and we are not at war, disband idle workers (no job this turn)
/// beyond twice what the worked plots need, as production counts them (that need moves as cities
/// grow and switch tiles), on each land apart (`production::Land`; one where we have no city needs
/// none); up to two a turn, one when the deficit is a single gold. Military units
/// go by [`disband_military`].
pub fn disband_workers(g: &mut Game, p: PlayerId) {
    let f = state(g, p);
    if !f.support_heavy() || f.at_war || g.player_calculate_unit_cost(p) == 0 {
        return;
    }
    let workers: Vec<UnitId> = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_WORKER) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND)
        .collect();
    let is_idle = |u: UnitId| {
        let betrays = g.d.promotions.keys().any(|pr| g.units[u].has_promotion[pr] && g.d.promotions[pr].betrayal_chance != 0);
        !betrays && g.units[u].duration == 0 && g.unit_can_scrap(u) && g.units[u].group.is_some_and(|grp| g.groups[grp].mission_queue.is_empty())
    };
    let on = |land: &crate::production::Land, u: UnitId| g.unit_plot_opt(u).is_some_and(|q| land.holds(g, q));
    let lands = crate::production::Land::all(g, p);
    let mut idle: Vec<UnitId> = Vec::new();
    for land in &lands {
        let n = land.num_cities(g, p);
        let unimproved = crate::production::unimproved_worked_plots(g, p, land);
        let need = 2 * (n.min(3) + (unimproved + 1) / 3).min(n * 2).max(1);
        let here: Vec<UnitId> = workers.iter().copied().filter(|&u| on(land, u)).collect();
        idle.extend(here.iter().copied().filter(|&u| is_idle(u)).take((here.len() as i32 - need).max(0) as usize));
    }
    idle.extend(workers.iter().copied().filter(|&u| !lands.iter().any(|land| on(land, u)) && is_idle(u)));
    idle.sort();
    idle.dedup();
    let max = if f.deficit() > 1 { 2 } else { 1 };
    for &u in idle.iter().take(max) {
        if !g.units.contains(u) {
            break;
        }
        crate::trace!(g, p, "finance: support {}% of commerce, disbanding {}", f.unit_share(), g.d.units[g.units[u].unit_type].base.type_);
        g.tel_decision(p, "disband", &g.d.units[g.units[u].unit_type].base.type_, "idle_worker", 0, String::new);
        if !crate::unflagged::sacrifice(g, u) {
            g.unit_scrap(u);
        }
    }
}

/// More Naval AI's measure of financial trouble (C++ `CvPlayerAI::AI_getFundedPercent`): the
/// percent of the commerce left once every cost is paid. `getGoldPerTurn` is the gold from deals.
pub fn funded_percent(g: &Game, p: PlayerId) -> i32 {
    let deals = g.players[p].gold_per_turn;
    let net_commerce = 1 + g.player_get_commerce_rate(p, CommerceType::COMMERCE_GOLD) + g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH) + deals.max(0);
    let net_expenses = g.player_calculate_inflated_costs(p) + (-deals).max(0);
    100 * (net_commerce - net_expenses) / net_commerce.max(1)
}

/// The field soldiers a vassal under the Economy mandate keeps (soldiers beyond its garrisons' free
/// squads, `Game::player_vassal_field_soldiers`): [`disband_military`] scraps those beyond them, and
/// production trains none beyond them ([`economy_army_full`]).
pub const ECONOMY_FIELD_SOLDIERS: i32 = 2;

/// Is player `p` a vassal under the Economy mandate?
pub fn economy_vassal(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.team_is_a_vassal(team) && g.teams[team].vassal_mandate == ffh_core::vassals::VassalMandate::Economy
}

/// Has `p`, a vassal under the Economy mandate, all the field soldiers it keeps?
pub fn economy_army_full(g: &Game, p: PlayerId) -> bool {
    economy_vassal(g, p) && g.player_vassal_field_soldiers(p) >= ECONOMY_FIELD_SOLDIERS
}

/// Has a war in preparation bankrupted `p`: research at nothing, and gold still lost every turn? (With
/// these `diplomacy` begins to prepare none.)
fn bankrupt(g: &Game, p: PlayerId) -> bool {
    crate::production::financial_trouble(g, p) && crate::economy::spend_pct(g, p) == 0 && g.player_calculate_gold_rate(p) < 0
}

/// More Naval AI's disbanding (C++
/// `CvPlayerAI::AI_doMilitary`): at peace, while costs take more than 60% of the commerce
/// (`AI_isFinancialTrouble`: funded below 40%) and units cost gold, disband the military unit of
/// least value ([`least_valued`]). Nothing else disbands military units for their upkeep, and
/// nothing here reads the threats in sight: what was trained is kept and research pays for it;
/// the build side keeps the army from growing past the need (docs/AI.md, "Finance"). A vassal under
/// the Economy mandate also sheds its field soldiers beyond [`ECONOMY_FIELD_SOLDIERS`]. While a war
/// is prepared, only a [`bankrupt`] empire disbands, until it loses no more gold, and never the army
/// the war needs (`diplomacy::army_needed_for_war`), which it would train again.
pub fn disband_military(g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) || crate::production::civ_enemies_at_war(g, p) || crate::ext::keeps_army(g, p) {
        return;
    }
    let team = g.players[p].team;
    let preparing = crate::diplomacy::preparing_target(g, team);
    let mandate = g.team_is_a_vassal(team).then(|| g.teams[team].vassal_mandate);
    // Mobilized vassals hold their field armies during peace for an upcoming war.
    if mandate == Some(ffh_core::vassals::VassalMandate::Mobilize) {
        return;
    }
    let trim_economy = economy_vassal(g, p);
    for _ in 0..g.players[p].units.len() {
        if preparing.is_some_and(|t| !bankrupt(g, p) || crate::diplomacy::army_size(g, p) <= crate::diplomacy::army_needed_for_war(g, p, t)) {
            break;
        }
        let budget_tight = funded_percent(g, p) < 40 && g.player_calculate_unit_cost(p) > 0;
        let economy_excess = trim_economy && g.player_vassal_field_soldiers(p) > ECONOMY_FIELD_SOLDIERS;
        if !budget_tight && !economy_excess {
            break;
        }
        // (The mandate's trim alone: of the soldiers it counts, not a ship or a garrison's free squad.)
        let Some(u) = least_valued(g, p, |u| (budget_tight || is_field_soldier(g, u)) && !crate::grand_plan::garrison_keeps(g, u)) else { break };
        let why = if budget_tight { "funded" } else { "vassal_economy" };
        crate::trace!(g, p, "finance: funded {}%, disbanding {} (xp {}, {})", funded_percent(g, p), g.d.units[g.units[u].unit_type].base.type_, g.units[u].experience, why);
        g.tel_decision(p, "disband", &g.d.units[g.units[u].unit_type].base.type_, why, funded_percent(g, p) as i64, String::new);
        // C++ `kill(false)`: gone at once, so the next pass sees the lower cost (a scrap dies
        // with delay and would still be paid for).
        if crate::unflagged::sacrifice(g, u) {
            g.unit_do_delayed_death(u);
        } else {
            g.unit_kill(u, false, None);
        }
        if g.units.contains(u) {
            break;
        }
    }
}

/// Is `u` a soldier `Game::player_vassal_field_soldiers` counts: an army unit with upkeep, and not of a garrison
/// that fits in its city's free squad?
fn is_field_soldier(g: &Game, u: UnitId) -> bool {
    g.unit_is_army_unit(u)
        && !g.unit_has_no_upkeep(u)
        && g.unit_garrison_city(u).is_none_or(|c| {
            let places: i32 = g.city_garrison_units(c).iter().filter(|&&o| !g.unit_has_no_upkeep(o)).map(|&o| g.unit_squad_places(o)).sum();
            places > g.player_squad_places(g.units[u].owner)
        })
}

/// C++ `CvPlayerAI::AI_disbandUnit(1, false)`: among the military-support units that can fight
/// with at most 1 experience (not great people, not carrying cargo, not free), the one of least
/// value: dearer, more experienced and higher-level units are worth more, units in our
/// territory three times as much (six when defending a city), city defenders six times and
/// field units twice as much as an untyped unit; extra upkeep makes a unit go first. The random
/// term of the C++ is dropped (ties: the first unit in our list). Kept from our own rule: never
/// a hero, a unit that would defect, a summon or one the rules will not scrap. Only units `among`
/// accepts.
fn least_valued(g: &Game, p: PlayerId, among: impl Fn(UnitId) -> bool) -> Option<UnitId> {
    let team = g.players[p].team;
    let turn = g.game_turn();
    let mut best: Option<(i64, UnitId)> = None;
    for &u in &g.players[p].units {
        let unit = &g.units[u];
        let info = &g.d.units[unit.unit_type];
        if g.unit_has_cargo(u) || !info.military_support || g.unit_is_golden_age(u) || info.production_cost <= 0 {
            continue;
        }
        if !g.unit_can_fight(u) || unit.experience > 1 || !among(u) {
            continue;
        }
        let plot = g.unit_plot(u);
        let in_city = g.map.plots[plot].plot_city.is_some();
        if g.unit_is_military_happiness(u) && in_city && g.map.plots[plot].units.iter().filter(|&&o| g.units[o].owner == p && g.unit_is_military_happiness(o)).count() <= 2 {
            continue;
        }
        let hero = info.default_unit_ai_type == Some(UnitAIType::UNITAI_HERO)
            || info.unit_class_type.is_some_and(|c| g.d.unit_classes[c].max_global_instances > 0 || g.d.unit_classes[c].max_player_instances > 0);
        let betrays = g.d.promotions.keys().any(|pr| unit.has_promotion[pr] && g.d.promotions[pr].betrayal_chance != 0);
        if hero || betrays || unit.duration > 0 || !g.unit_can_scrap(u) {
            continue;
        }
        let mut v: i64 = 10000;
        v = v * (100 + info.production_cost as i64 * 3) / 100;
        v = v * (100 + unit.experience as i64 * 10) / 100;
        v = v * (100 + unit.level as i64 * 25) / 100;
        let home = g.plot_get_team(plot) == Some(team);
        if home {
            v *= 3;
            if in_city && g.unit_can_defend(u, Some(plot)) {
                v *= 2;
            }
        }
        let young_or_away = turn - unit.game_turn_created < 10 || !home;
        v *= match unit.ai_type {
            Some(UnitAIType::UNITAI_SETTLE) => 20,
            Some(UnitAIType::UNITAI_ATTACK) | Some(UnitAIType::UNITAI_ATTACK_CITY) | Some(UnitAIType::UNITAI_COLLATERAL) | Some(UnitAIType::UNITAI_PILLAGE) | Some(UnitAIType::UNITAI_RESERVE) | Some(UnitAIType::UNITAI_COUNTER) => 2,
            Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER) | Some(UnitAIType::UNITAI_CITY_SPECIAL) | Some(UnitAIType::UNITAI_PARADROP) => 6,
            Some(UnitAIType::UNITAI_EXPLORE) => {
                if young_or_away {
                    15
                } else {
                    2
                }
            }
            Some(UnitAIType::UNITAI_MISSIONARY) => {
                if young_or_away {
                    8
                } else {
                    1
                }
            }
            Some(UnitAIType::UNITAI_PROPHET) | Some(UnitAIType::UNITAI_ARTIST) | Some(UnitAIType::UNITAI_SCIENTIST) | Some(UnitAIType::UNITAI_GENERAL) | Some(UnitAIType::UNITAI_MERCHANT) | Some(UnitAIType::UNITAI_ENGINEER) => 20,
            Some(UnitAIType::UNITAI_SPY) => 12,
            Some(UnitAIType::UNITAI_ICBM) => 4,
            Some(UnitAIType::UNITAI_WORKER_SEA) => 18,
            Some(UnitAIType::UNITAI_EXPLORE_SEA) => {
                if young_or_away {
                    12
                } else {
                    1
                }
            }
            // C++ quirk: the sea cases fall through (6 * 4 * 2, 4 * 2, 2 at peace).
            Some(UnitAIType::UNITAI_SETTLER_SEA) => 48,
            Some(UnitAIType::UNITAI_MISSIONARY_SEA) | Some(UnitAIType::UNITAI_SPY_SEA) => 8,
            Some(UnitAIType::UNITAI_ASSAULT_SEA) | Some(UnitAIType::UNITAI_CARRIER_SEA) | Some(UnitAIType::UNITAI_MISSILE_CARRIER_SEA) => 2,
            Some(UnitAIType::UNITAI_PIRATE_SEA) => 5,
            Some(UnitAIType::UNITAI_DEFENSE_AIR) | Some(UnitAIType::UNITAI_CARRIER_AIR) | Some(UnitAIType::UNITAI_MISSILE_AIR) => 3,
            _ => 1,
        };
        if info.extra_cost > 0 {
            v /= info.extra_cost as i64 + 1;
        }
        if best.map_or(true, |(b, _)| v < b) {
            best = Some((v, u));
        }
    }
    best.map(|(_, u)| u)
}

// ---------------------------------------------------------------------------------------------
// Research
// ---------------------------------------------------------------------------------------------

/// The cheapest way out of a deficit through research: among the techs that unlock a civic we
/// would adopt (by `empire::civic_value`) and that saves at least 3 gold per turn over
/// our current civic and our best alternative, or a building that cuts our
/// cities' maintenance by that much (Courthouse; counted at half, it is built one city at a
/// time), or the first process that turns hammers into gold or research, for the hammers of the
/// cities with nothing left to build while we know none, the one with the most gold saved per beaker
/// on the way (prerequisites included).
/// Only a tech whose savings, over the turns left in the game once it is known, repay the beakers
/// spent on the way, which other techs go without.
/// `None` unless there is a deficit at the target share and research is down to 30% or the
/// deficit is structural.
pub fn escape_tech(g: &Game, p: PlayerId) -> Option<TechType> {
    let f = state(g, p);
    if !f.flexible || f.deficit() == 0 || !(f.structural() || f.research_pct <= 30) {
        return None;
    }
    let d = g.d;
    let team = g.players[p].team;
    // (tech, gold saved per turn x100)
    let mut gains: Vec<(TechType, i32)> = Vec::new();
    let mut add = |t: TechType, v: i32| {
        if let Some(e) = gains.iter_mut().find(|(o, _)| *o == t) {
            e.1 = e.1.max(v);
        } else {
            gains.push((t, v));
        }
    };
    let choices = crate::empire::CivicChoices::new(g, p);
    for t in d.techs.keys() {
        if crate::values::values(d).tech_unlocks[t].civics.is_empty() || g.team_is_has_tech(team, Some(t)) {
            continue;
        }
        let Some(path) = crate::tech_plan::path(g, p, t) else { continue };
        choices.improvements(t, &path.techs, |c, old, _| {
            let Some(opt) = d.civics[c].civic_option_type else { return };
            let (Some(cur), Some(old)) = (g.players[p].civics[opt], old) else { return };
            let saved = civic_cost_x100(g, p, cur).min(civic_cost_x100(g, p, old)) - civic_cost_x100(g, p, c);
            if saved >= 300 {
                add(t, saved);
            }
        });
    }
    // Per tech and building class: a Tolerant leader's cities build their founders' versions, whose
    // savings add up (each city can construct its own version only).
    let mut by_class: Vec<(TechType, BuildingClassType, i32)> = Vec::new();
    for b in d.buildings.keys() {
        let info = &d.buildings[b];
        if info.maintenance_modifier >= 0 || info.prereq_religion.is_some() {
            continue;
        }
        let Some(t) = info.prereq_and_tech else { continue };
        if g.team_is_has_tech(team, Some(t)) || !g.player_can_ever_research(p, t) || !info.prereq_and_techs.iter().flatten().all(|&o| o == t || g.team_is_has_tech(team, Some(o))) {
            continue;
        }
        let Some(class) = info.building_class_type else { continue };
        if d.building_classes[class].max_global_instances > 0 || d.building_classes[class].max_player_instances > 0 {
            continue;
        }
        let saved: i32 = g.players[p].cities.iter().filter(|&&c| g.city_can_construct_after_research(c, b, &[t]))
            .map(|&c| -info.maintenance_modifier * g.cities[c].maintenance.max(0) / 100).sum();
        match by_class.iter_mut().find(|e| (e.0, e.1) == (t, class)) {
            Some(e) => e.2 += saved,
            None => by_class.push((t, class, saved)),
        }
    }
    for (t, _, saved) in by_class {
        if saved / 2 >= 300 {
            add(t, saved / 2);
        }
    }
    // A gold or a beaker is the same here: the slider turns one into the other.
    let pays = |pr: ProcessType| {
        let m = &d.processes[pr].production_to_commerce_modifier;
        m[CommerceType::COMMERCE_GOLD.idx()] + m[CommerceType::COMMERCE_RESEARCH.idx()]
    };
    if !d.processes.keys().any(|pr| pays(pr) > 0 && d.processes[pr].tech_prereq.is_none_or(|t| g.team_is_has_tech(team, Some(t)))) {
        let idle: i32 = g.players[p].cities.iter().filter(|&&c| crate::production::nothing_to_build(g, c)).map(|&c| g.city_yield_rate(c, YieldType::YIELD_PRODUCTION)).sum();
        for pr in d.processes.keys() {
            let Some(t) = d.processes[pr].tech_prereq.filter(|&t| g.player_can_ever_research(p, t)) else { continue };
            if idle * pays(pr) >= 300 {
                gains.push((t, idle * pays(pr)));
            }
        }
    }
    let mut best: Option<(TechType, i64)> = None;
    let left = crate::city_plans::turns_left(g);
    let beakers = g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH).max(1) as i64;
    for (t, saved) in gains {
        let cost = g.player_find_path_length(p, t, true).max(1) as i64;
        if saved as i64 * (left - cost / beakers).max(0) / 100 < cost {
            continue;
        }
        let score = saved as i64 * 10000 / cost;
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((t, score));
        }
    }
    best.map(|(t, _)| t)
}

/// `empire::research` hook: research [`escape_tech`] now (the beakers already spent on the
/// current tech stay with it in the rules). True when the escape tech is being researched.
pub fn escape_research(g: &mut Game, p: PlayerId) -> bool {
    let Some(t) = escape_tech(g, p) else { return false };
    if g.players[p].researching_tech[t] {
        return true;
    }
    let f = state(g, p);
    crate::trace!(g, p, "finance: research {} to cut costs (deficit {}, costs {}% of commerce, {} turns of reserve)", g.d.techs[t].base.type_, f.deficit(), f.cost_share(), f.reserve_turns());
    g.tel_decision(p, "research", &g.d.techs[t].base.type_, "escape_costs", f.deficit() as i64, String::new);
    g.player_push_research(p, t, true)
}

// ---------------------------------------------------------------------------------------------
// Expansion
// ---------------------------------------------------------------------------------------------

/// Can the empire carry one more city and still research at the target share? A new city
/// costs about one and a half times the average city's maintenance (its own, plus the
/// number-of-cities part it adds to every other city) and half the average civic upkeep per
/// city; it brings half an average city's commerce, of which the gold share counts. Settlers
/// already on their way count as cities. For the settler logic; not wired in yet (measured
/// wired into `production::settler_choice` on seeds 1-12: one civ at 20% research or less at
/// turn 200, none at turn 300, minimum techs 11 at turn 300, but 7% fewer cities and no better
/// score).
pub fn city_affordable(g: &Game, p: PlayerId) -> bool {
    let f = state(g, p);
    if !f.flexible {
        return true;
    }
    let n = g.players[p].cities.len() as i32;
    if n == 0 {
        return true;
    }
    let settlers = crate::production::count_ai(g, p, UnitAIType::UNITAI_SETTLE);
    let cost = (f.maintenance * 3 / 2 + f.civics / 2) * (100 + f.inflation.max(0)) / 100;
    let gain = f.commerce / 2 * (100 - f.target) / 100;
    f.gold_at_target * n + gain >= cost * (1 + settlers)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// While it prepares a war an empire disbands soldiers only once it is bankrupt, and never the army
    /// the war needs.
    #[test]
    fn a_bankrupt_empire_sheds_the_army_its_war_does_not_need() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (d, p, foe) = (g.d, PlayerId(0), PlayerId(1));
        for x in [3, 7] {
            g.player_init_city(p, x, 5, true, true);
        }
        g.player_init_city(foe, 15, 5, true, true);
        g.players[p].base_free_units -= 30; // (so that each costs gold)
        let (t, o) = (g.players[p].team, g.players[foe].team);
        g.team_meet(t, o, false);
        for _ in 0..40 {
            g.player_init_unit(p, d.t::<UnitType>("UNIT_WARRIOR"), 5, 7, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        g.teams[t].ai_war_plan[o] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        assert_eq!(crate::diplomacy::preparing_target(&g, t), Some(o));
        let army = |g: &Game| crate::diplomacy::army_size(g, p);
        let needed = crate::diplomacy::army_needed_for_war(&g, p, o);
        assert!(army(&g) > needed + 3 && funded_percent(&g, p) < 40, "{} for {needed}", army(&g));
        g.players[p].gold_per_turn = -500;
        g.player_set_commerce_percent(p, CommerceType::COMMERCE_RESEARCH, 60);
        disband_military(&mut g, p);
        assert_eq!(army(&g), 40, "research is not at nothing");
        g.player_set_commerce_percent(p, CommerceType::COMMERCE_RESEARCH, 0);
        disband_military(&mut g, p);
        assert_eq!(army(&g), needed);
        g.team_declare_war(t, o, false, None);
        g.players[p].gold_per_turn = -900;
        disband_military(&mut g, p);
        assert_eq!(army(&g), needed, "none in a war");
    }
}
