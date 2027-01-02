//! Empire-level choices: research queue, civics, state religion, commerce sliders.

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::decision_log as dlog;

pub fn manage(g: &mut Game, p: PlayerId) {
    research(g, p);
    civics(g, p);
    religion(g, p);
    sliders(g, p);
    disband(g, p);
    hurry(g, p);
}

/// Hurry production where it matters (FfH allows it under some civics: gold under Arete,
/// Caste System, Guilds, Military State; population under Slavery; either in a city whose perk
/// grants it, docs/SPECIALTIES.md): a defender for a city
/// under threat, a settler or worker, a lifeboat wonder; with gold well above the reserve, anything nearly done
/// buys its last turns. Population for anything where it pays ([`rush_gain`]), and for what is urgent as
/// [`citizens_to_spend`] says. Its unhappiness does not stack, so it is no reason to wait.
fn hurry(g: &mut Game, p: PlayerId) {
    let d = g.d;
    // Cards: the Condottieri Free State, Gold Standard (docs/CARDS.md): a player that buys units at
    // a rush rate (its trait's, its civic's) hurries them with gold whatever its Labor civic.
    let rush = g.player_unit_rush_gold(p) > 0;
    // The Free Companies live by the purse: they buy their army at peace too.
    let mercenary = d.traits.keys().any(|t| g.players[p].traits[t] && d.traits[t].unit_rush_gold > 0);
    // (A perk's hurry is its city's alone: `city_can_hurry` below refuses it to the others.)
    let perk = |h: HurryType| g.players[p].cities.iter().any(|&c| g.city_specialty_can_hurry(c, h));
    let mut hurries: Vec<HurryType> = d.hurries.keys().filter(|&h| g.player_can_hurry(p, h) || rush && d.hurries[h].gold_per_production > 0 || perk(h)).collect();
    if hurries.is_empty() {
        return;
    }
    // The cheapest gold first (Gold Standard's units-only hurry, docs/CARDS.md, before the Labor
    // civics' gold), then the population hurries.
    hurries.sort_by_key(|&h| (d.hurries[h].gold_per_production == 0, d.hurries[h].gold_per_production, h));
    let at_war = crate::production::civ_enemies_at_war(g, p) || crate::diplomacy::preparing_target(g, g.players[p].team).is_some();
    // (A field unit is bought only while the empire can pay one more: the gold spent on it is what
    // an empire whose costs outrun its commerce lives on.)
    let afford = mercenary || crate::economy::can_afford_unit(g, p, true, at_war);
    let reserve = 30 + 5 * g.players[p].cities.len() as i32;
    // Gold a civilization keeps (the Khazad's vault level) is not spent; it comes on top, once.
    let floor = crate::ext::gold_floor(g, p);
    for c in g.players[p].cities.clone() {
        // (A field unit ordered for the army goes to the army: not the city's emergency.)
        let for_army = g.cities[c].order_queue.first().is_some_and(|o| crate::armies::is_army_order(g, o));
        let urgent = match g.city_production_unit(c).filter(|_| !for_army) {
            Some(u) => {
                let info = &d.units[u];
                let plot = g.city_plot(c);
                let threatened = crate::production::local_threat(g, p, plot, 2) > crate::production::garrison(g, p, plot).1;
                // A unit bought at the rush rate is worth its gold when it fights, past the first
                // tier (a new city's Warriors are not): at war, or always for the Free Companies.
                let cheap = afford && info.attack_rating() > 0 && info.tier >= 2 && (at_war || mercenary) && hurries.iter().any(|&h| g.city_unit_rush_gold(c, h).is_some());
                info.found || info.work_rate > 0 && info.attack_rating() == 0 || threatened && info.attack_rating() > 0 || cheap
            }
            // A lifeboat wonder of our own (victory.rs): with citizens only (it is a ritual).
            None => crate::victory::builds_lifeboat(g, c), // victory-pursuit
        };
        let turns = g.city_production_turns_left(c);
        if turns <= 1 {
            continue;
        }
        for &h in &hurries {
            if !g.city_can_hurry(c, h, false) {
                continue;
            }
            if d.hurries[h].gold_per_production > 0 {
                let cost = g.city_hurry_gold(c, h);
                let left = g.players[p].gold - cost - floor;
                let rich = left > reserve * 3 && turns <= 4;
                if (urgent && left >= reserve) || rich {
                    crate::trace!(g, p, "hurries {} with {} gold", g.cities[c].name, cost);
                    g.city_hurry(c, h);
                    break;
                }
            } else if d.hurries[h].production_per_population > 0 {
                let spent = g.city_hurry_population(c, h);
                // (What is made past the cost is kept up to the cost again.)
                let hammers = g.city_hurry_production(c, h).min(g.city_production_left(c) + g.city_production_needed(c));
                let pays = spent <= g.cities[c].population - RUSH_LEAVES && rush_gain(g, c, spent, hammers) > 0;
                if pays || urgent && spent <= citizens_to_spend(g, c) {
                    crate::trace!(g, p, "hurries {} with {} citizens", g.cities[c].name, spent);
                    g.city_hurry(c, h);
                    break;
                }
            }
        }
    }
}

/// The citizens a rush with population leaves in its city at the least.
const RUSH_LEAVES: i32 = 3;

/// The citizens city `c` may spend at once to finish something urgent (`hurry`), [`RUSH_LEAVES`] left in
/// it: at its happy cap one, or all its angry ones, who eat and do not work; and up to 3 for a
/// defender when the threat overwhelms the garrison (`oracle::garrison_endangered`), whatever its
/// happiness: they are lost with the city.
fn citizens_to_spend(g: &Game, c: CityId) -> i32 {
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let mut n = 0;
    if g.city_happy_level(c) - g.city_unhappy_level(c, 0) <= 0 {
        n = g.city_angry_population(c, 0).max(1);
    }
    if g.city_production_unit(c).is_some_and(|u| g.d.units[u].attack_rating() > 0) {
        let (defenders, defense, soldiers) = crate::production::garrison(g, p, plot);
        if crate::oracle::garrison_endangered(defenders, defense, soldiers, crate::production::local_threat(g, p, plot, 2)) {
            n = n.max(3);
        }
    }
    n.min(g.cities[c].population - RUSH_LEAVES)
}

/// What spending `n` citizens of city `c` for `hammers` gains, in civic points times turns: the hammers,
/// less the work those citizens would do until the city, regrown, is as large as it can get. One it
/// has no room for does no work and costs nothing, save the one the rush itself leaves unhappy. 0 in a
/// city that does not grow. (What they would eat is in the turns: [`surplus_without`].)
fn rush_gain(g: &Game, c: CityId, n: i32, hammers: i32) -> i32 {
    use crate::valuation as val;
    let room = val::growth_room(g, c).clamp(0, 20);
    let Some(turns) = val::growth_turns(g, c, room + n, surplus_without(g, c, n)) else { return 0 };
    let working = (n - (g.city_angry_population(c, 0) - 1).max(0)).max(0);
    let work = working * turns.min(val::horizon(g)) * val::citizen_points(g, c, false) / val::CIVIC_POINT;
    (hammers * val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] - work).max(0)
}

/// City `c`'s food to spare a turn without `n` of its citizens, who no longer eat. (What they worked counts
/// as no food: a city at its limit works its plots for other things.)
fn surplus_without(g: &Game, c: CityId, n: i32) -> i32 {
    g.city_food_difference(c, true) + g.city_food_consumption(c, false, 0) - g.city_food_consumption(c, false, -n)
}

/// What hurrying with citizens (Slavery) is worth in city `c`, in civic points: a citizen's
/// [`rush_gain`] each time one grows back.
fn rush_value(g: &Game, c: CityId, info: &CivicInfo) -> i32 {
    let surplus = surplus_without(g, c, 1);
    let v = g.d.hurries.keys().filter(|&h| info.hurry[h]).map(|h| {
        let each = g.city_production_per_population(c, h);
        if each <= 0 || g.cities[c].population <= RUSH_LEAVES || surplus <= 0 {
            return 0;
        }
        let regrown = (g.city_growth_threshold(c) + surplus - 1) / surplus;
        rush_gain(g, c, 1, g.city_extra_production_difference(c, each)) / regrown.max(1)
    }).max().unwrap_or(0);
    dlog::term("civic", "citizens_hurried", v);
    v
}

/// The soldier-turns to a battle won over a living enemy, about: 211 computer games had a kill in 64,
/// beasts, undead and demons among them (docs/AI_LOG.md, "The Labor civics").
const SOLDIER_TURNS_A_KILL: i32 = 100;

/// What the slaves a civic takes in battle (`enslavement_chance`) are worth, in civic points: the
/// workers they save training, as many as the land still needs, over the horizon.
fn enslavement_value(g: &Game, p: PlayerId, info: &CivicInfo) -> i32 {
    use crate::valuation as val;
    let Some(&c) = g.players[p].cities.first() else { return 0 };
    if info.enslavement_chance == 0 {
        return 0;
    }
    let Some(worker) = crate::production::best_unit(g, c, crate::production::Role::Worker) else { return 0 };
    let land = crate::production::Land::at(g, p, g.city_plot(c));
    let needed = (crate::production::worker_target(g, p, &land) - crate::production::count_workers(g, p, &land)).max(0);
    let h = val::horizon(g);
    let taken_x100 = g.player_soldier_tally(p).soldiers * h * info.enslavement_chance / SOLDIER_TURNS_A_KILL;
    let hammers = taken_x100.min(needed * 100) * g.player_get_production_needed_unit(p, worker) / 100;
    hammers * val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] / h
}

/// Units the empire cannot pay for: idle workers while support keeps research below its target
/// (`finance::disband_workers`), military units only by More Naval AI's rule
/// (`finance::disband_military`; docs/AI.md, "Finance"). (The rule it replaced, surplus and
/// obsolete units scrapped for their upkeep, was switch `KEEP_UNITS` off, removed once kept:
/// docs/AI_LOG.md, "More Naval AI's disband rule".)
fn disband(g: &mut Game, p: PlayerId) {
    if !g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH) || g.player_calculate_unit_cost(p) == 0 {
        return;
    }
    crate::finance::disband_workers(g, p); // bankruptcy-guard
    crate::finance::disband_military(g, p);
}

fn research(g: &mut Game, p: PlayerId) {
    // (A Dominion's research is its master's choice: `ffh_core::dominion`.)
    if g.player_is_dominion(p) {
        return;
    }
    let before = if dlog::on() { g.players[p].research_queue.first().copied() } else { None };
    if crate::finance::escape_research(g, p) { // bankruptcy-guard
        if let Some(t) = g.players[p].research_queue.first().copied().filter(|&t| dlog::on() && Some(t) != before) {
            dlog::forced(g, p, "tech", "", &g.d.techs[t].base.type_, "escape_costs");
        }
        return;
    }
    if !g.players[p].research_queue.is_empty() {
        return;
    }
    if let Some(t) = crate::research::choose(g, p) {
        g.player_push_research(p, t, true);
    }
}

/// Whether the civics of civic option `option` (its type name) are valued from the rules
/// ([`derived_value`]; Phase 4b, civics, one option at a time: docs/AI_LOG.md). The others keep
/// their XML weight and hand constants ([`old_value`]).
fn derived_option(option: &str) -> bool {
    matches!(option, "CIVICOPTION_LABOR" | "CIVICOPTION_ECONOMY" | "CIVICOPTION_CULTURAL_VALUES" | "CIVICOPTION_GOVERNMENT")
}

/// Civics of a derived option kept on [`old_value`]: Nationhood and Crusade, whose point is
/// military power, which the derivation leaves out (docs/AI_ARCHITECTURE.md, section 5.3); their
/// old value is the military's judgment (military production, war weariness, the XML weight), and
/// the happiness of their buildings (Nationhood's Training Yards) as the derived civics count it.
/// Conquest is derived: what it costs is its food (`city_value`).
fn old_civic(civic: &str) -> bool {
    matches!(civic, "CIVIC_NATIONHOOD" | "CIVIC_CRUSADE")
}

/// Whether `civic` is valued from the rules ([`derived_value`]) and not by [`old_value`].
fn is_derived(d: &GameData, civic: CivicType) -> bool {
    let info = &d.civics[civic];
    info.civic_option_type.is_some_and(|o| derived_option(&d.civic_options[o].base.type_)) && !old_civic(&info.base.type_)
}

/// Value of running `civic` (AI heuristic), in civic points.
pub fn civic_value(g: &Game, p: PlayerId, civic: CivicType) -> i32 {
    let d = g.d;
    let info = &d.civics[civic];
    let derived = is_derived(d, civic);
    let gold_w = civic_gold_weight(g, p, derived);
    let v = if derived { derived_value(g, p, civic, gold_w) } else { old_value(g, p, civic, gold_w) };
    let v = crate::ext::civic_value(g, p, civic, v); // the cards (docs/CARDS.md), civ-mechanics
    // The military civic (docs/MUSTER.md, section 9): the gold of the soldiers' upkeep curve its
    // commissions would lift (or lift now, held).
    let saving = if info.commissions { crate::armies::commission_saving(g, p).max(0) * gold_w * crate::valuation::COMMISSION_GROWTH / 100 } else { 0 };
    dlog::term("civic", "commission_saving", saving);
    v + saving
}

/// The same choices as a civic review, plus alternatives for which *only* a tech is
/// missing. Evaluate each civic once per research decision. Temporary requirements
/// (war, state religion, alignment, council mandates) are reconsidered next decision.
#[derive(Default)]
pub(crate) struct CivicChoices(Vec<CivicChoice>);

struct CivicChoice {
    civic: CivicType,
    option: CivicOptionType,
    needs: Option<TechType>,
    worth: i32,
    faith: Option<ReligionType>,
}

impl CivicChoices {
    pub(crate) fn new(g: &Game, p: PlayerId) -> Self {
        Self::under(g, p, g.player_get_state_religion(p))
    }

    /// The choices with `faith` as the state religion: its own civics (Sacrifice the Weak, the
    /// Ashen Veil) and not another's.
    fn under(g: &Game, p: PlayerId, faith: Option<ReligionType>) -> Self {
        use ffh_core::player::civics_religion::CivicRefusal;
        let ever = |t: TechType| g.d.techs[t].prereq_religion.is_some_and(|r| faith == Some(r)) || g.player_can_ever_research(p, t);
        let mut choices = Vec::new();
        for (civic, info) in g.d.civics.iter_enumerated() {
            let Some(option) = info.civic_option_type else { continue };
            if info.prereq_religion.is_some() && info.prereq_religion != faith {
                continue;
            }
            let mut refusals = g.player_civic_refusals(p, civic);
            refusals.retain(|r| !matches!(r, CivicRefusal::Religion(_)));
            let needs = match refusals.as_slice() {
                [] => None,
                [CivicRefusal::Tech(t)] if ever(*t) => Some(*t),
                _ => continue,
            };
            choices.push(CivicChoice { civic, option, needs, worth: civic_value(g, p, civic), faith: info.prereq_religion });
        }
        Self(choices)
    }

    /// What `faith`'s own civics are worth to `p` over the best civic any religion allows, in
    /// civic points, one a category: a civic whose technology is missing at `share` percent of it.
    pub(crate) fn of_faith(g: &Game, p: PlayerId, faith: ReligionType, share: impl Fn(TechType) -> i32) -> i32 {
        let d = g.d;
        if !d.civics.iter().any(|c| c.prereq_religion == Some(faith)) {
            return 0;
        }
        let choices = Self::under(g, p, Some(faith)).0;
        d.civic_options.keys().map(|option| {
            let here = || choices.iter().filter(|c| c.option == option);
            let plain = here().filter(|c| c.faith.is_none() && c.needs.is_none()).max_by_key(|c| (c.worth, std::cmp::Reverse(c.civic)));
            let over = plain.map_or(0, |c| c.worth.max(0));
            here().filter(|c| c.faith.is_some()).map(|c| {
                let part = c.needs.map_or(100, &share);
                crate::trace!(g, p, "  {} {} (share {part}%) over {} {over}", d.civics[c.civic].base.type_, c.worth, plain.map_or("nothing", |c| &d.civics[c.civic].base.type_));
                (c.worth - over).max(0) * part / 100
            }).max().unwrap_or(0)
        }).sum()
    }

    /// Only the best new choice in each slot can displace the best alternative. A
    /// prerequisite on the way to a goal can itself unlock that alternative.
    pub(crate) fn improvements(&self, tech: TechType, prior: &[TechType], mut visit: impl FnMut(CivicType, Option<CivicType>, i32)) {
        for new in self.0.iter().filter(|c| c.needs == Some(tech)) {
            let same = || self.0.iter().filter(|c| c.option == new.option);
            if same().any(|c| c.needs == Some(tech) && (c.worth > new.worth || (c.worth == new.worth && c.civic < new.civic))) {
                continue;
            }
            let old = same().filter(|c| c.needs.is_none_or(|t| t != tech && prior.contains(&t))).max_by_key(|c| (c.worth, std::cmp::Reverse(c.civic)));
            let gain = new.worth - old.map_or(0, |c| c.worth);
            if gain > 0 {
                visit(new.civic, old.map(|c| c.civic), gain);
            }
        }
    }
}

/// A gold a turn in civic points: on the civic scale ([`valuation::civic_gold_value`], the
/// finance guard's when larger); derived, the building scale's gold from the finance state
/// ([`valuation::gold_points`]) over [`valuation::CIVIC_POINT`].
///
/// [`valuation::civic_gold_value`]: crate::valuation::civic_gold_value
/// [`valuation::gold_points`]: crate::valuation::gold_points
/// [`valuation::CIVIC_POINT`]: crate::valuation::CIVIC_POINT
fn civic_gold_weight(g: &Game, p: PlayerId, derived: bool) -> i32 {
    use crate::valuation as val;
    if derived {
        val::gold_points(g, p) / val::CIVIC_POINT
    } else {
        let broke = crate::economy::spend_pct(g, p) < 50;
        val::civic_gold_value(broke).max(crate::finance::gold_value(&crate::finance::state(g, p))) // bankruptcy-guard
    }
}

/// [`civic_gold_weight`] of the derived civics for a change that lasts: strained only by a deficit
/// that outlives every paid unit (`finance::Finance::structural`), not by one that passes.
pub(crate) fn lasting_gold_weight(g: &Game, p: PlayerId) -> i32 {
    use crate::valuation as val;
    let f = crate::finance::state(g, p);
    val::gold_points_at(g, p, if f.structural() { f.deficit() } else { 0 }) / val::CIVIC_POINT
}

/// May `p` adopt `civic` now, or once `next` is known?
pub(crate) fn civic_open(g: &Game, p: PlayerId, civic: CivicType, next: Option<TechType>) -> bool {
    use ffh_core::player::civics_religion::CivicRefusal;
    g.player_civic_refusals(p, civic).iter().all(|r| matches!(r, CivicRefusal::Tech(t) if Some(*t) == next))
}

/// The value of the options not derived: the XML weight and hand constants. No trade routes: every
/// civic with some is derived.
fn old_value(g: &Game, p: PlayerId, civic: CivicType, gold_w: i32) -> i32 {
    let d = g.d;
    let info = &d.civics[civic];
    let pl = &g.players[p];
    let n = pl.cities.len() as i32;
    let pop = pl.total_population;
    let mut v = info.ai_weight * n.max(1);
    let mut log = dlog::Steps::new("civic", 0);
    log.at("ai_weight", v);
    let yw = crate::valuation::eaten_weights(g, p, crate::valuation::CIVIC_YIELD_MODIFIER_WEIGHTS);
    let points = crate::valuation::eaten_weights(g, p, crate::valuation::CIVIC_YIELD_WEIGHTS);
    for i in 0..YieldType::NUM {
        v += info.yield_modifier[i] * pop * yw[i] / 10;
        v += info.capital_yield_modifier[i] * yw[i];
    }
    log.at("yield_modifiers", v);
    for i in 0..CommerceType::NUM {
        // `Player::commerce_rate` is stored x100: a commerce point the modifier adds or takes is
        // 4 civic points.
        v += info.commerce_modifier[i] * pl.commerce_rate[i].max(0) / 2500;
        v += info.capital_commerce_modifier[i];
    }
    log.at("commerce_modifiers", v);
    v += info.largest_city_happiness * 20;
    if !pl.ignore_food {
        v += info.extra_health * 15 * n; // health is only food eaten
    }
    log.at("happiness_and_health", v);
    if (pl.state_religion_count > 0 && !pl.agnostic) || g.player_get_state_religion(p).is_some() {
        v += info.state_religion_happiness * 20 * n;
    }
    v += info.non_state_religion_happiness * 10 * n;
    log.at("religion_happiness", v);
    let held = pl.civics.iter().any(|&c| c == Some(civic));
    for &c in &pl.cities {
        let (happy, health) = civic_building_changes(g, c, info);
        v += crate::valuation::civic_happiness(g, c, happy, held) + crate::valuation::civic_health(g, c, health, held);
    }
    log.at("building_happiness", v);
    v += info.free_experience * 15;
    log.at("free_experience", v);
    v += info.worker_speed_modifier / 2 + info.military_production_modifier / 2;
    log.at("worker_speed_and_military_production", v);
    v += war_weariness_value(g, p, info, held);
    log.at("war_weariness", v);
    v -= crate::finance::civic_expenses_x100(g, p, civic) * gold_w / 100; // bankruptcy-guard
    log.at("expenses", v);
    // Happiness from garrisons (FfH God King / BtS Hereditary Rule), worth most to capped cities.
    if info.happy_per_military_unit != 0 {
        let capped = pl.cities.iter().filter(|&&c| g.city_happy_level(c) - g.city_unhappy_level(c, 0) <= 0).count() as i32;
        v += info.happy_per_military_unit * 2 * (40 * capped + 10 * (n - capped));
    }
    log.at("garrison_happiness", v);
    // A civic's food per citizen replaces the default each citizen eats (`city_food_consumption`).
    if info.food_consumption_per_population != 0 {
        v += (d.defines.food_consumption_per_population - info.food_consumption_per_population) * pop * points[YieldType::YIELD_FOOD.idx()];
    }
    log.at("citizens_food", v);
    // Yields on the improvements we work.
    if info.improvement_yield_changes.iter().any(|y| y.iter().any(|&x| x != 0)) {
        for &c in &pl.cities {
            for k in 0..NUM_CITY_PLOTS {
                if k == CITY_HOME_PLOT || !g.cities[c].working_plot[k] {
                    continue;
                }
                let Some(q) = g.city_index_plot(c, k) else { continue };
                if let Some(imp) = g.map.plots[q].improvement_type {
                    let y = info.improvement_yield_changes[imp];
                    v += y[0] * points[0] + y[1] * points[1] + y[2] * points[2];
                }
            }
        }
    }
    log.at("improvement_yields", v);
    for k in 0..CommerceType::NUM {
        v += info.specialist_extra_commerce[k] * pl.cities.iter().map(|&c| g.cities[c].specialist_population).sum::<i32>() * 8;
    }
    log.at("specialist_commerce", v);
    v
}

/// What `civic` changes in each city of `p` ([`city_value`]), in civic points, in the order of
/// `Player::cities`: the part of [`civic_value`] that goes with a city.
pub(crate) fn civic_city_values(g: &Game, p: PlayerId, civic: CivicType) -> Vec<i32> {
    let info = &g.d.civics[civic];
    let held = g.players[p].civics.iter().any(|&c| c == Some(civic));
    let mut cw = crate::valuation::BUILDING_COMMERCE_WEIGHTS;
    cw[CommerceType::COMMERCE_GOLD.idx()] = value_gold_weight(g, p, civic);
    let state = civic_state_religion(g, p, info);
    g.players[p].cities.iter().map(|&c| city_value(g, c, civic, state, held, &cw)).collect()
}

/// The civic points of a gold a turn in [`civic_value`] of `civic`.
pub(crate) fn value_gold_weight(g: &Game, p: PlayerId, civic: CivicType) -> i32 {
    civic_gold_weight(g, p, is_derived(g.d, civic))
}

/// The state religion a civic's religion terms apply to: ours, or the one we would adopt of those we
/// may (an agnostic leader none, no leader one he dislikes).
fn civic_state_religion(g: &Game, p: PlayerId, info: &CivicInfo) -> Option<ReligionType> {
    let pl = &g.players[p];
    g.player_get_state_religion(p).or_else(|| {
        (info.state_religion || pl.state_religion_count > 0).then(|| g.d.religions.keys().filter(|&r| pl.has_religion_count[r] > 0 && g.player_can_do_religion(p, r)).max_by_key(|&r| (religion_hold(g, p, r), std::cmp::Reverse(r)))).flatten()
    })
}

/// The value derived from the rules (docs/AI_ARCHITECTURE.md, section 5.3; Phase 4b, civics), in
/// civic points (a point a turn on the building scale over `valuation::CIVIC_POINT`): what the
/// civic changes in each city ([`city_value`]), its gold (upkeep, city maintenance), its trade
/// routes, the Great Person points it adds or takes, its worker speed. Kept from the old value: the XML weight of a council's
/// membership, which is diplomacy, and the military's own judgment of free experience (section 5.3
/// leaves military power out). A government has no weight for who runs its cities: hand-run and
/// governed cities make as much (docs/AI_LOG.md, 2026-12-28). Not priced: hurrying with gold (Arete,
/// Caste System, Guilds and Military State; against Tribalism, Apprenticeship and Slavery only).
/// For a civic held, what dropping it would cost; for any other, what adopting it would bring.
fn derived_value(g: &Game, p: PlayerId, civic: CivicType, gold_w: i32) -> i32 {
    use crate::valuation as val;
    let d = g.d;
    let info = &d.civics[civic];
    let pl = &g.players[p];
    let n = pl.cities.len() as i32;
    let held = pl.civics.iter().any(|&c| c == Some(civic));
    let council = d.vote_sources.iter().any(|vs| vs.civic == Some(civic));
    let wc = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_COMMERCE.idx()];
    let wp = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()];
    let mut cw = val::BUILDING_COMMERCE_WEIGHTS;
    cw[CommerceType::COMMERCE_GOLD.idx()] = gold_w;
    let state = civic_state_religion(g, p, info);
    let weight = if council { info.ai_weight } else { 0 };
    let mut v = weight * n.max(1);
    let mut log = dlog::Steps::new("civic", 0);
    log.at("ai_weight", v);
    for &c in &pl.cities {
        v += city_value(g, c, civic, state, held, &cw); // (names its own terms)
    }
    log.skip(v);
    // Gold: city maintenance and ordinary support for soldiers.
    v -= crate::finance::civic_expenses_x100(g, p, civic) * gold_w / 100;
    log.at("expenses", v);
    // Trade routes (docs/TRADE.md): their commerce, while the routes fill their limit.
    v += crate::caravans::civic_route_commerce_x100(g, p, info, held) * wc / 100;
    log.at("trade_routes", v);
    // Worker speed: as many more workers as the speed adds, at a worker's hammers over the horizon.
    if info.worker_speed_modifier != 0 {
        let hammers: i32 = pl.units.iter().filter(|&&u| g.unit_is_worker(u)).map(|&u| g.player_get_production_needed_unit(p, g.units[u].unit_type)).sum();
        v += info.worker_speed_modifier * hammers * wp / 100 / val::horizon(g);
    }
    log.at("worker_speed", v);
    // Great Person points: the modifier acts on each city's base points, twice with the Great People
    // perk (`city_total_great_people_rate_modifier`), so a held civic loses what another would gain.
    // So does what it gives every city (Pacifism), at the city's whole modifier under the civic.
    let given: i32 = info.city_great_people.iter().map(|&(_, n)| n).sum();
    let great: i32 = pl.cities.iter().map(|&c| {
        let m = info.great_people_rate_modifier + if state.is_some_and(|r| g.cities[c].has_religion[r]) { info.state_religion_great_people_rate_modifier } else { 0 };
        let twice = if g.city_has_specialty(c, ffh_core::city::specialties::GREAT_PEOPLE) { 2 } else { 1 };
        let given = if g.cities[c].outpost { 0 } else { given };
        let under = g.city_total_great_people_rate_modifier(c) + if held { 0 } else { m * twice };
        (g.cities[c].base_great_people_rate - if held { given } else { 0 }) * m * twice + given * under.max(0)
    }).sum();
    v += great * val::GREAT_PERSON_POINT / val::CIVIC_POINT / 100;
    log.at("great_people", v);
    v += enslavement_value(g, p, info);
    log.at("enslavement", v);
    dlog::term("civic", "free_experience", info.free_experience * 15);
    let calm = war_weariness_value(g, p, info, held);
    dlog::term("civic", "war_weariness", calm);
    v + info.free_experience * 15 + calm
}

/// What a civic's change to war weariness is worth, in civic points: the citizens it calms or
/// angers in each city at today's weariness, none at peace.
fn war_weariness_value(g: &Game, p: PlayerId, info: &CivicInfo, held: bool) -> i32 {
    use crate::valuation as val;
    let m = info.war_weariness_modifier;
    // (Theocracy: the anger of wars against other faiths, which the civic ends.)
    let holy = if info.no_religious_war_weariness && !g.player_no_war_weariness(p) { g.player_calculate_war_weariness_percent_anger(p, false) - g.player_calculate_war_weariness_percent_anger(p, true) } else { 0 };
    g.players[p].cities.iter().map(|&c| {
        let calmed = if held { -val::war_weariness_ended(g, c, -m) } else { val::war_weariness_ended(g, c, m) };
        let modifier = (g.cities[c].war_weariness_modifier + g.players[p].war_weariness_modifier + 100).max(0);
        let calmed = calmed + holy * modifier / 100 * g.cities[c].population / g.d.defines.percent_anger_divisor;
        val::civic_happiness(g, c, calmed, held)
    }).sum()
}

/// The decision log's names of a civic's commerce, by commerce type.
const COMMERCE_TERMS: [&str; CommerceType::NUM] = ["gold", "research", "culture", "espionage"];

/// What `civic` changes in city `c`, in civic points: the yields (the improvements worked, the
/// yield modifiers, the food each citizen eats, a city's own food, the food a growth takes), the military
/// production on the unit trained and its price, the commerce modifiers, the specialists' commerce, the
/// happiness and health, the defence, the specialists ([`specialist_value`]).
fn city_value(g: &Game, c: CityId, civic: CivicType, state: Option<ReligionType>, held: bool, cw: &[i32; CommerceType::NUM]) -> i32 {
    use crate::valuation as val;
    let d = g.d;
    let info = &d.civics[civic];
    let city = &g.cities[c];
    let wp = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()];
    let wc = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_COMMERCE.idx()];
    let capital = g.city_is_capital(c);
    let mut v = 0;
    let mut y = [0i32; YieldType::NUM];
    if info.improvement_yield_changes.iter().any(|ch| ch.iter().any(|&x| x != 0)) {
        let team = g.players[city.owner].team;
        for k in 0..NUM_CITY_PLOTS {
            if k == CITY_HOME_PLOT || !city.working_plot[k] {
                continue;
            }
            let Some(q) = g.city_index_plot(c, k) else { continue };
            let Some(imp) = g.map.plots[q].improvement_type else { continue };
            for i in 0..YieldType::NUM {
                y[i] += plot_change(g, q, YieldType::from_usize(i), info.improvement_yield_changes[imp][i], held, team);
            }
        }
    }
    // What holds as things stand (`Game::city_civic_yield_modifier`): one faith, peace.
    let one_faith = if info.one_faith_yield_modifier == [0; YieldType::NUM] { 0 } else { state.map_or(0, |r| crate::one_faith::share(g, c, r)) };
    let peace = info.peace_commerce_modifier != 0 && g.team_at_peace(g.players[city.owner].team);
    for i in 0..YieldType::NUM {
        let m = info.yield_modifier[i]
            + if capital { info.capital_yield_modifier[i] } else { 0 }
            + info.one_faith_yield_modifier[i] * one_faith / 100
            + if peace && i == YieldType::YIELD_COMMERCE.idx() { info.peace_commerce_modifier } else { 0 };
        y[i] += m * city.base_yield_rate[i] / 100;
    }
    // A civic's food per citizen replaces the default each citizen eats (`city_food_consumption`).
    if info.food_consumption_per_population != 0 {
        y[0] += (d.defines.food_consumption_per_population - info.food_consumption_per_population) * city.population;
    }
    y[0] += info.city_food;
    // The buildings a civic makes give more (Guilds).
    let guild: i32 = if info.guild_buildings.is_empty() { 0 } else { d.buildings.keys().filter(|&b| d.buildings[b].building_class_type.is_some_and(|k| info.guild_buildings.contains(&k))).map(|b| g.city_num_active_building(c, b)).sum() };
    // (Magocracy is run to study, Social Order to keep courts: a Mage Guild, a Courthouse or a
    // Basilica the city may build, a mana tile it may work, counts half, what it takes to have
    // them. Guilds' buildings are built whatever the civic: those standing.)
    let study = info.mana_tile_research != 0;
    let to_build = if study || info.prereq_religion.is_some() && !info.guild_buildings.is_empty() { d.buildings.keys().filter(|&b| d.buildings[b].building_class_type.is_some_and(|k| info.guild_buildings.contains(&k)) && g.city_num_building(c, b) == 0 && g.city_can_construct(c, b, false, false, false)).count() as i32 } else { 0 };
    for i in 0..YieldType::NUM {
        y[i] += guild * info.guild_building_yield[i] + to_build * info.guild_building_yield[i] / 2;
    }
    let training = g.city_production_unit(c);
    let growth = val::civic_growth(g, c, info.growth_food_modifier, held);
    let food = civic_food_value(g, c, y[0], held);
    dlog::term("civic", "growth", growth);
    dlog::term("civic", "food", food);
    dlog::term("civic", "production", y[1] * wp);
    dlog::term("civic", "commerce_yield", y[2] * wc);
    v += growth + food + y[1] * wp + y[2] * wc;
    let mut log = dlog::Steps::new("civic", v);
    // Military production: the hammers it adds to the unit the city trains now.
    if training.is_some_and(|u| d.units[u].attack_rating() > 0) {
        let mut m = info.military_production_modifier;
        if state.is_some_and(|r| city.has_religion[r]) {
            m += info.state_religion_unit_production_modifier;
            // The same experience premium as a training building, only where
            // the state religion reaches a city actually training troops.
            let production = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).min(15);
            v += info.state_religion_free_experience * production * 4 / val::CIVIC_POINT;
            log.at("state_religion_experience", v);
        }
        v += m * g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) * wp / 100;
        log.at("military_production", v);
    }
    // The experience of the unit in training (Theocracy's disciples), at the same premium.
    if let Some(k) = training.and_then(|u| d.units[u].unit_combat_type) {
        let n: i32 = info.unit_combat_experience.iter().filter(|&&(c, _)| c == k).map(|&(_, n)| n).sum();
        v += n * g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).min(15) * 4 / val::CIVIC_POINT;
        log.at("combat_experience", v);
    }
    // The production of the building (Conquest, Arete's wonders) or the ritual the city makes now.
    let m = if let Some(b) = g.city_production_building(c) {
        let wonder = d.buildings[b].building_class_type.is_some_and(|k| ffh_core::utils::is_limited_wonder_class(d, k));
        info.building_production_modifier + if wonder { info.wonder_production_modifier } else { 0 }
    } else if g.city_production_project(c).is_some() {
        info.ritual_production_modifier
    } else {
        0
    };
    v += m * g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) * wp / 100;
    log.at("building_production", v);
    // The price of the unit in training (Magocracy, `player_civic_unit_cost_modifier`): the same
    // hammers make fewer units at a higher price, more at a lower one.
    if let Some(u) = training {
        let m = info.unit_cost_modifier_for(d.units[u].unit_combat_type);
        if m != 0 {
            v += (10_000 / (100 + m).max(1) - 100) * g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) * wp / 100;
            log.at("unit_cost", v);
        }
    }
    // Commerce: the percentages on the city's base commerce, the specialists' extra commerce.
    let specialists: i32 = d.specialists.keys().map(|s| city.specialist_count[s] + city.free_specialist_count[s]).sum();
    let team = g.players[city.owner].team;
    let luxuries = if info.luxury_commerce == [0; CommerceType::NUM] || city.outpost { 0 } else { g.city_num_luxuries(c) };
    // (Twice: a tile with mana worked 2, one that may be worked 1.)
    let mana: i32 = if !study {
        0
    } else {
        (0..NUM_CITY_PLOTS).filter_map(|i| g.city_index_plot(c, i).map(|q| (i, q))).filter(|&(_, q)| g.plot_get_bonus_type(q, Some(team)).is_some_and(|b| ffh_core::mana::is_mana(d, b))).map(|(i, q)| if city.working_plot[i] { 2 } else { i32::from(g.city_can_work(c, q)) }).sum()
    };
    for k in 0..CommerceType::NUM {
        let m = info.commerce_modifier[k] + if capital { info.capital_commerce_modifier[k] } else { 0 };
        let added = m * g.city_base_commerce_rate_times100(c, CommerceType::from_usize(k)) / 100;
        let extra = (info.specialist_extra_commerce[k] * specialists + info.guild_building_commerce[k] * guild + info.luxury_commerce[k] * luxuries) * 100 + info.guild_building_commerce[k] * to_build * 50 + if k == CommerceType::COMMERCE_RESEARCH.idx() { info.mana_tile_research * mana * 50 } else { 0 };
        v += if k == CommerceType::COMMERCE_CULTURE.idx() { val::civic_culture(g, c, added) + val::civic_culture(g, c, extra) } else { added * cw[k] / 100 + extra * cw[k] / 100 };
        log.at(COMMERCE_TERMS[k], v);
    }
    // Happiness and health: the largest cities', the religions', the buildings', the features',
    // the garrison's; the anger the civic causes whoever does not run it (Republic).
    let mut happy = if g.city_find_population_rank(c) <= d.worlds[g.setup.world_size].target_num_cities { info.largest_city_happiness } else { 0 };
    for r in d.religions.keys().filter(|&r| city.has_religion[r]) {
        happy += if Some(r) == state { info.state_religion_happiness } else { info.non_state_religion_happiness };
    }
    let (from_buildings, healthy_buildings) = civic_building_changes(g, c, info);
    happy += from_buildings + info.city_happiness;
    let health = info.extra_health + healthy_buildings;
    if info.feature_happiness_changes.iter().any(|&x| x != 0) {
        for i in 0..NUM_CITY_PLOTS {
            if let Some(f) = g.city_index_plot(c, i).and_then(|q| g.map.plots[q].feature_type) {
                happy += info.feature_happiness_changes[f];
            }
        }
    }
    happy += info.happy_per_military_unit * city.military_happiness_units;
    // (The same share of rival cities whether or not we run the civic.)
    happy += g.player_get_civic_percent_anger(city.owner, civic, true) * city.population / d.defines.percent_anger_divisor;
    let happiness = val::civic_happiness(g, c, happy, held);
    dlog::term("civic", "happiness", happiness);
    // The city's defence (Social Order), at a building's (`production::building_value`).
    let defense = if info.all_city_defense_modifier == 0 {
        0
    } else {
        let threat = crate::production::local_threat(g, city.owner, g.city_plot(c), 3);
        info.all_city_defense_modifier * if threat > 0 { 6 } else { 1 } / 2 / val::CIVIC_POINT
    };
    dlog::term("civic", "defense", defense);
    let healthiness = val::civic_health(g, c, health, held);
    dlog::term("civic", "health", healthiness);
    v + happiness + defense + healthiness + specialist_value(g, c, info, held) + slot_value(g, c, info, held) + rush_value(g, c, info)
}

/// The happiness and the health civic `info` gives city `c` for the buildings it has, by the
/// owner's version of each class, as the rules give them (`process_civics`).
fn civic_building_changes(g: &Game, c: CityId, info: &CivicInfo) -> (i32, i32) {
    let (mut happy, mut health) = (0, 0);
    if let Some(civ) = g.player_get_civilization_type(g.cities[c].owner) {
        for (class, &h) in info.building_happiness_changes.iter_enumerated() {
            let hl = info.building_health_changes[class];
            if (h != 0 || hl != 0) && g.d.civ_building(civ, class).is_some_and(|b| g.city_num_active_building(c, b) > 0) {
                happy += h;
                health += hl;
            }
        }
    }
    (happy, health)
}

/// What a civic's `ch` to yield `i` of the improvement on plot `q` changes there: the rules keep a
/// yield at 0 or more (`plot_calculate_yield`), so an improvement without hammers loses none to
/// a -1. For a civic `held` (its change in the plot's yield now), what dropping it
/// would take away, or give back up to the plot's own yield.
fn plot_change(g: &Game, q: PlotIdx, i: YieldType, ch: i32, held: bool, team: TeamId) -> i32 {
    if ch == 0 {
        return 0;
    }
    let cur = g.map.plots[q].yields[i.idx()];
    if !held {
        (cur + ch).max(0) - cur
    } else if ch > 0 || cur > 0 {
        ch.min(cur)
    } else {
        -(-ch).min(g.plot_calculate_nature_yield(q, i, Some(team), false).max(0))
    }
}

/// What `n` food a turn (less, when negative) a civic brings city `c` is worth, in civic points:
/// the growth it brings over the horizon (`valuation::civic_food`), and at least a hammer a food.
/// At a happy or health cap the growth is nothing, but the citizens trade a food for about a hammer
/// there (the citizen governor works a tile with a food less and more of the rest), and a civic is
/// held for longer than the cap binds. Nothing to a player that ignores food.
pub(crate) fn civic_food_value(g: &Game, c: CityId, n: i32, held: bool) -> i32 {
    if n == 0 || g.players[g.cities[c].owner].ignore_food {
        return 0;
    }
    let grow = crate::valuation::civic_food(g, c, n, held);
    let hammers = n * crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()];
    if n > 0 { grow.max(hammers) } else { grow.min(hammers) }
}

/// What a civic's specialists are worth in city `c`, in civic points (a specialist's yields and
/// commerce at the building scale's weights): its free specialists (with their Great Person points);
/// and the specialists it makes valid, where the city's citizens work jobs
/// worth less, worst first, while the city's food holds (a player that ignores food has no such
/// limit: its citizens neither eat nor starve). For a civic `held`, what dropping it
/// would cost: the specialists of those kinds the city runs past its own slots, each at what it
/// gives over the best job left (the best plot no one works, or the default specialist).
fn specialist_value(g: &Game, c: CityId, info: &CivicInfo, held: bool) -> i32 {
    use crate::valuation as val;
    let d = g.d;
    let city = &g.cities[c];
    let p = city.owner;
    let valid: Vec<SpecialistType> = d.specialists.keys().filter(|&s| info.specialist_valid[s] && (held || !g.city_is_specialist_valid(c, s, 1))).collect();
    if (info.free_specialists.is_empty() || city.outpost) && valid.is_empty() {
        return 0;
    }
    // A specialist's points, with the civic's extra commerce (`extra`) or without it.
    let points_with = |s: SpecialistType, extra: bool| -> i32 {
        let y: i32 = (0..YieldType::NUM).map(|i| g.player_specialist_yield(p, s, YieldType::from_usize(i)) * val::BUILDING_YIELD_WEIGHTS[i]).sum();
        let cm: i32 = (0..CommerceType::NUM).map(|k| (g.city_specialist_commerce(c, s, CommerceType::from_usize(k)) + if extra { info.specialist_extra_commerce[k] } else { 0 }) * val::BUILDING_COMMERCE_WEIGHTS[k]).sum();
        y + cm
    };
    let points = |s: SpecialistType| points_with(s, true);
    let job = |y: [i32; YieldType::NUM]| -> i32 { (0..YieldType::NUM).map(|i| y[i] * val::BUILDING_YIELD_WEIGHTS[i]).sum() };
    let great = g.city_total_great_people_rate_modifier(c).max(0);
    let free = |s: SpecialistType| points(s) + d.specialists[s].great_people_rate_change * great * val::GREAT_PERSON_POINT / val::CIVIC_POINT / 100;
    let mut v = if city.outpost { 0 } else { info.free_specialists.iter().map(|&(s, n)| n * free(s)).sum() };
    dlog::term("civic", "free_specialist", v);
    let mut log = dlog::Steps::new("civic", v);
    let Some(best) = valid.iter().map(|&s| points(s)).max() else { return v };
    let plots = (0..g.city_num_city_plots(c).max(0) as usize).filter(|&i| i != CITY_HOME_PLOT).filter_map(|i| g.city_index_plot(c, i).map(|q| (i, q)));
    if held {
        let over: i32 = valid.iter().filter(|&&s| !(g.city_has_specialty(c, ffh_core::city::specialties::SAGES) && s == d.t::<SpecialistType>("SPECIALIST_SCIENTIST"))).map(|&s| (city.specialist_count[s] - city.max_specialist_count[s]).max(0)).sum();
        if over > 0 {
            // (The civic's extra commerce on these specialists is `city_value`'s, as on the others.)
            let best = valid.iter().map(|&s| points_with(s, false)).max().unwrap_or(0);
            let default = opt_from_i32::<SpecialistType>(d.defines.default_specialist).map_or(0, points);
            let alt = plots.filter(|&(i, q)| !city.working_plot[i] && g.city_can_work(c, q)).map(|(_, q)| job(g.map.plots[q].yields)).max().unwrap_or(0).max(default);
            v += over * (best - alt).max(0);
            log.at("unlimited_specialists", v);
        }
        return v;
    }
    let mut jobs: Vec<(i32, i32)> = plots.filter(|&(i, _)| city.working_plot[i]).map(|(_, q)| (job(g.map.plots[q].yields), g.map.plots[q].yields[0])).collect();
    for s in d.specialists.keys() {
        let food = g.player_specialist_yield(p, s, YieldType::YIELD_FOOD);
        jobs.extend(std::iter::repeat((points(s), food)).take(city.specialist_count[s].max(0) as usize));
    }
    jobs.sort_unstable();
    let ignores_food = g.players[p].ignore_food;
    let mut food = g.city_food_difference(c, true);
    for (pts, f) in jobs {
        if pts >= best || (!ignores_food && food - f < 0) {
            break;
        }
        food -= f;
        v += best - pts;
    }
    log.at("unlimited_specialists", v);
    v
}

/// What a civic's slots for each type of specialist (`specialist_slots`) are worth in city `c`, in
/// civic points: in the types whose slots are full, the best of them for the city's citizens who work
/// jobs worth less, worst first, while the city's food and the civic's holds. For a civic `held`, the
/// specialists in its slots, each at what it gives over the best job left. A specialist's Great Person
/// points count ([`crate::valuation::GREAT_PERSON_POINT`]), the point of a slot of each type.
fn slot_value(g: &Game, c: CityId, info: &CivicInfo, held: bool) -> i32 {
    use crate::valuation as val;
    let d = g.d;
    let city = &g.cities[c];
    let p = city.owner;
    if info.specialist_slots <= 0 || city.outpost {
        return 0;
    }
    let great = g.city_total_great_people_rate_modifier(c).max(0);
    let points = |s: SpecialistType| -> i32 {
        let y: i32 = (0..YieldType::NUM).map(|i| g.player_specialist_yield(p, s, YieldType::from_usize(i)) * val::BUILDING_YIELD_WEIGHTS[i]).sum();
        let cm: i32 = (0..CommerceType::NUM).map(|k| g.city_specialist_commerce(c, s, CommerceType::from_usize(k)) * val::BUILDING_COMMERCE_WEIGHTS[k]).sum();
        y + cm + d.specialists[s].great_people_rate_change * great * val::GREAT_PERSON_POINT / val::CIVIC_POINT / 100
    };
    let job = |q: PlotIdx| -> i32 { (0..YieldType::NUM).map(|i| g.map.plots[q].yields[i] * val::BUILDING_YIELD_WEIGHTS[i]).sum() };
    let plots = (0..g.city_num_city_plots(c).max(0) as usize).filter(|&i| i != CITY_HOME_PLOT).filter_map(|i| g.city_index_plot(c, i).map(|q| (i, q)));
    let types = d.specialists.keys().filter(|&s| d.specialists[s].great_people_unit_class.is_some() && !g.city_specialist_unlimited(c, s));
    let v = if held {
        let default = opt_from_i32::<SpecialistType>(d.defines.default_specialist).map_or(0, points);
        let alt = plots.filter(|&(i, q)| !city.working_plot[i] && g.city_can_work(c, q)).map(|(_, q)| job(q)).max().unwrap_or(0).max(default);
        types.map(|s| (city.specialist_count[s] - city.max_specialist_count[s]).clamp(0, info.specialist_slots) * (points(s) - alt).max(0)).sum()
    } else {
        let mut slots: Vec<i32> = types.filter(|&s| !g.city_is_specialist_valid(c, s, 1)).flat_map(|s| std::iter::repeat(points(s)).take(info.specialist_slots as usize)).collect();
        slots.sort_unstable_by(|a, b| b.cmp(a));
        let mut jobs: Vec<(i32, i32)> = plots.filter(|&(i, _)| city.working_plot[i]).map(|(_, q)| (job(q), g.map.plots[q].yields[0])).collect();
        for s in d.specialists.keys() {
            jobs.extend(std::iter::repeat((points(s), g.player_specialist_yield(p, s, YieldType::YIELD_FOOD))).take(city.specialist_count[s].max(0) as usize));
        }
        jobs.sort_unstable();
        let mut food = if g.players[p].ignore_food { i32::MAX / 2 } else { g.city_food_difference(c, true) + info.city_food };
        let mut v = 0;
        for (slot, (pts, f)) in slots.into_iter().zip(jobs) {
            if pts >= slot || food - f < 0 {
                break;
            }
            food -= f;
            v += slot - pts;
        }
        v
    };
    dlog::term("civic", "specialist_slots", v);
    v
}

/// What an empire's production and commerce of a turn are worth, in civic points: what a turn of
/// anarchy costs.
fn turn_output(g: &Game, p: PlayerId) -> i32 {
    let [_, wp, wc] = crate::valuation::BUILDING_YIELD_WEIGHTS;
    g.players[p].cities.iter()
        .map(|&c| g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) * wp + g.city_yield_rate(c, YieldType::YIELD_COMMERCE) * wc).sum()
}

/// How long a civic is held, in horizons (`valuation::horizon`): 60 turns at Quick, about what
/// governments were (docs/AI_LOG.md, 2026-12-28). The anarchy of a change is paid over them.
const CIVIC_HELD: i32 = 3;

/// The turns a civic adopted now is held ([`CIVIC_HELD`]), at most those left in the game.
pub(crate) fn civic_held(g: &Game) -> i32 {
    (crate::valuation::horizon(g) * CIVIC_HELD).min(crate::city_plans::turns_left(g) as i32).max(1)
}

/// What the anarchy of a change to the civics `new` costs `p` a turn it is held ([`civic_held`]), in civic points:
/// nothing in a golden age or for a Spiritual leader (`player_get_civic_anarchy_length`).
pub(crate) fn anarchy_cost(g: &Game, p: PlayerId, new: &IdxVec<CivicOptionType, Option<CivicType>>) -> i32 {
    let turns = g.player_get_civic_anarchy_length(p, new);
    if turns == 0 { 0 } else { turn_output(g, p) * turns / civic_held(g) }
}

/// The summed gain a review asks before it changes civics, in civic points: a twentieth of what the
/// empire makes ([`turn_output`]), at most [`crate::valuation::CIVIC_SWITCH_GAIN`]. (A young empire
/// makes a few hundred points: the whole hundred kept it in Despotism.)
pub fn switch_gain(g: &Game, p: PlayerId) -> i32 {
    (turn_output(g, p) / 20).min(crate::valuation::CIVIC_SWITCH_GAIN)
}

/// Once per player turn (`manage`). A civic adopted in a deal (the rules set `ai_civic_timer` to
/// `peace_treaty_length`) is kept while the timer runs; the timer counts down here.
fn civics(g: &mut Game, p: PlayerId) {
    if g.players[p].ai_civic_timer > 0 {
        g.players[p].ai_civic_timer -= 1;
        return;
    }
    if g.players[p].revolution_timer > 0 || g.player_is_anarchy(p) {
        return;
    }
    // Re-evaluate at most every 10 turns per player (staggered), as revolutions cost anarchy.
    let (period, min_gain) = crate::ext::civic_cadence(g, p, (10, switch_gain(g, p))); // trait-play
    if (g.game_turn() + p.0 as i32) % period != 0 && !crate::finance::civics_due(g, p) { // bankruptcy-guard
        return;
    }
    let d = g.d;
    let current = g.players[p].civics.clone();
    let mut new = current.clone();
    let mut gains: Vec<(i32, CivicOptionType)> = Vec::new();
    for opt in d.civic_options.keys() {
        let slot = d.civic_options[opt].base.type_.as_str();
        dlog::begin(g, p, "civic", slot);
        dlog::open("civic");
        let mut best: Option<(CivicType, i32)> = current[opt].map(|c| (c, civic_value(g, p, c)));
        if let Some((c, v)) = best {
            dlog::option("civic", slot, &d.civics[c].base.type_, v, dlog::Rate::ONE, "");
        }
        // (Also below 0, as Despotism's: a bad civic replaced by a less bad one is a gain.)
        let cur_value = best.map_or(0, |(_, v)| v);
        for c in d.civics.keys() {
            if d.civics[c].civic_option_type != Some(opt) || !g.player_can_do_civics(p, Some(c)) {
                continue;
            }
            dlog::open("civic");
            let v = civic_value(g, p, c);
            dlog::option("civic", slot, &d.civics[c].base.type_, v, dlog::Rate::ONE, "");
            if best.map_or(true, |(_, b)| v > b) {
                best = Some((c, v));
            }
        }
        if let Some((c, v)) = best {
            if Some(c) != current[opt] {
                new[opt] = Some(c);
                gains.push((v - cur_value, opt));
            }
        }
    }
    // The anarchy grows with each civic changed: one whose own gain does not pay for the turns it
    // adds waits for another review, the smallest gain first.
    gains.sort_unstable();
    for &(v, opt) in &gains {
        let mut without = new.clone();
        without[opt] = current[opt];
        if v <= anarchy_cost(g, p, &new) - anarchy_cost(g, p, &without) {
            new = without;
        }
    }
    let gain = gains.iter().filter(|&&(_, opt)| new[opt] != current[opt]).map(|&(v, _)| v).sum::<i32>() - anarchy_cost(g, p, &new);
    if new != current && gain > min_gain && g.player_can_revolution(p, Some(&new)) {
        if crate::trace_on(p) {
            let names = |cs: &IdxVec<CivicOptionType, Option<CivicType>>| cs.iter().zip(current.iter()).filter(|(n, o)| n != o).map(|(n, _)| n.map_or("-", |c| d.civics[c].base.type_.as_str())).collect::<Vec<_>>().join(",");
            crate::trace!(g, p, "civics: {} (gain {}, gold {}, research {}%)", names(&new), gain, g.players[p].gold, g.players[p].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()]);
        }
        g.player_revolution(p, &new, false);
        log_civics(g, p, &current, &new, true, "adopted");
    } else {
        log_civics(g, p, &current, &new, false, if gain > min_gain { "no revolution possible" } else { "gain too small to switch" });
    }
}

/// The decision log's picks of a civic review: in each category the civic `p` ends up with.
/// `switched`: the best civics (`new`) were adopted; else `current` stays, for the reason `rule`
/// where another civic was worth more.
fn log_civics(g: &Game, p: PlayerId, current: &IdxVec<CivicOptionType, Option<CivicType>>, new: &IdxVec<CivicOptionType, Option<CivicType>>, switched: bool, rule: &'static str) {
    if !dlog::on() {
        return;
    }
    let d = g.d;
    for opt in d.civic_options.keys() {
        let slot = d.civic_options[opt].base.type_.as_str();
        let end = if switched { new[opt] } else { current[opt] };
        let rule = if new[opt] == current[opt] { "kept" } else { rule };
        match end {
            Some(c) => dlog::pick(g, p, "civic", slot, &d.civics[c].base.type_, rule),
            None => dlog::close("civic", slot, rule),
        }
    }
}

/// The leader's liking for religion `r`, 0 to 100 (`religion_weight_modifiers`: 100 for the elves'
/// Fellowship of Leaves, the Sheaim's Ashen Veil). FFH2's AI drew its favourite religion from these
/// weights; a negative one bars the religion (`player_religion_refusal`).
pub(crate) fn religion_liking(g: &Game, p: PlayerId, r: ReligionType) -> i32 {
    g.players[p].personality_type.map_or(0, |l| g.d.leader_heads[l].religion_weight_modifier[r].clamp(0, 100))
}

/// Does `p`'s leader refuse religion `r` for good (`player_religion_refusal`'s weights: a computer
/// player any negative one, a human -100)? Then founding it brings `p` no state religion.
pub(crate) fn refuses_religion(g: &Game, p: PlayerId, r: ReligionType) -> bool {
    let bar = if g.players[p].human { -100 } else { -1 };
    g.players[p].personality_type.is_some_and(|l| g.d.leader_heads[l].religion_weight_modifier[r] <= bar)
}

/// Religion `r`'s hold on `p`, in civic points: 10 a city it has spread to (about the commerce
/// and the happiness a state religion gives a city), 20 for its holy city, the leader's liking, and 20 a
/// city for each happiness its traits give with it (as a civic's: [`civic_value`]'s weight).
fn religion_hold(g: &Game, p: PlayerId, r: ReligionType) -> i32 {
    let happier = g.player_faith_happiness_of(p, r) * 20 * g.players[p].cities.len() as i32;
    g.players[p].has_religion_count[r] * 10 + if g.player_has_holy_city(p, r) { 20 } else { 0 } + religion_liking(g, p, r) + happier
}

/// What religion `r` is worth to `p` as its state religion, in civic points (AI heuristic): its
/// hold ([`religion_hold`]) and what only its followers may use: its civics, soldiers, priests,
/// heroes and buildings (`research::faith_value`), and what the grand plan makes of it
/// (`grand_plan::faith_bias`). Without the cost of leaving the current
/// religion, which [`religion`] adds.
pub(crate) fn religion_value(g: &Game, p: PlayerId, r: ReligionType) -> i32 {
    let mut log = dlog::Steps::new("religion", 0);
    let mut v = religion_hold(g, p, r);
    log.at("hold", v);
    v += crate::research::faith_value(g, p, r);
    log.at("faith", v);
    v += crate::grand_plan::faith_bias(g, p, r);
    log.at("grand_plan", v);
    v
}

/// What leaving the current state religion costs `p`, in civic points: `stick` (against
/// flip-flopping), and over the horizon the turns of anarchy (the empire's production and
/// commerce) and the units that leave (their hammers).
fn conversion_cost(g: &Game, p: PlayerId, current: ReligionType, stick: i32) -> i32 {
    use crate::valuation as val;
    let wp = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()];
    let gone = crate::prices::deserters(g, p, |u| u.state_religion == Some(current)) as i32 * wp;
    stick + (turn_output(g, p) * g.player_get_religion_anarchy_length(p) + gone) / val::horizon(g)
}

/// Turns between reviews of the state religion (staggered by player). A civilization without one
/// adopts the first it can at once.
const RELIGION_REVIEW: i32 = 5;

/// How much more than the current state religion (percent) another must be worth, beyond
/// [`conversion_cost`]. The worth of a religion's civics moves by about half from one review to
/// the next (with the happiness cap, the wars and the civics it is compared with).
const RELIGION_MARGIN: i32 = 50;

/// A civilization that has changed its state religion keeps the new one for this many horizons
/// (`valuation::horizon`; 60 turns at Normal speed): what it pays for the change comes back over
/// them, and a civic that gives happiness is worth nothing or thousands as the cities reach their
/// cap and leave it.
const RELIGION_KEEP: i32 = 2;

/// Once per player turn (`manage`). A religion adopted in a deal (the rules set
/// `ai_religion_timer` to `peace_treaty_length`) is kept while the timer runs; the timer counts
/// down here.
fn religion(g: &mut Game, p: PlayerId) {
    if g.players[p].ai_religion_timer > 0 {
        g.players[p].ai_religion_timer -= 1;
        return;
    }
    if !g.player_can_change_religion(p) {
        return;
    }
    let d = g.d;
    let current = g.player_get_state_religion(p);
    if current.is_some() && (g.game_turn() + p.0 as i32) % RELIGION_REVIEW != 0 {
        return;
    }
    let mut best: Option<(ReligionType, i32)> = None;
    dlog::begin(g, p, "religion", "");
    for r in d.religions.keys() {
        let count = g.players[p].has_religion_count[r];
        if count == 0 || !g.player_can_convert(p, Some(r)) && current != Some(r) {
            continue;
        }
        dlog::open("religion");
        let mut v = religion_value(g, p, r);
        if current == Some(r) {
            let held = v * RELIGION_MARGIN / 100 + conversion_cost(g, p, r, crate::ext::religion_stickiness(g, p, 15)); // trait-play
            dlog::term("religion", "stickiness", held);
            v += held;
        }
        dlog::option("religion", "", &d.religions[r].base.type_, v, dlog::Rate::ONE, "");
        crate::trace!(g, p, "religion {}: {} (hold {}, the leader's liking {})", d.religions[r].base.type_, v, religion_hold(g, p, r), religion_liking(g, p, r));
        if best.map_or(true, |(_, b)| v > b) {
            best = Some((r, v));
        }
    }
    if let Some((r, _)) = best {
        if current != Some(r) && g.player_can_convert(p, Some(r)) {
            g.player_convert(p, Some(r));
            dlog::pick(g, p, "religion", "", &d.religions[r].base.type_, "converted");
            if current.is_some() {
                g.players[p].ai_religion_timer = RELIGION_KEEP * crate::valuation::horizon(g);
            }
        } else {
            match current {
                Some(r) => dlog::pick(g, p, "religion", "", &d.religions[r].base.type_, "kept"),
                None => dlog::close("religion", "", "cannot convert"),
            }
        }
    }
}

/// The gold the sliders keep in the treasury of `p`: gold a civilization keeps (the Khazad's vault
/// level) does not pay a deficit either.
pub(crate) fn treasury_reserve(g: &Game, p: PlayerId) -> i32 {
    20 + 5 * g.players[p].cities.len() as i32 + crate::ext::gold_floor(g, p)
}

/// Highest research rate that keeps the treasury from running dry. A cultural victory first
/// sets the culture slider (`victory::culture_slider`), lowered in steps when even no research
/// leaves the treasury short. Saving gold to upgrade the army at war was measured and reverted
/// (docs/AI_LOG.md, "Unit choices and an upgrade reserve").
fn sliders(g: &mut Game, p: PlayerId) {
    if !g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH) {
        return;
    }
    let gold = g.players[p].gold;
    let reserve = treasury_reserve(g, p);
    // A civilization that saves (the Khazad's vaults) keeps a gold rate that reaches its target
    // in about 20 turns, but never below 30% research for it.
    let target = crate::ext::gold_target(g, p);
    let saving = if target > gold { (target - gold + 19) / 20 } else { 0 };
    let mut culture = crate::victory::culture_slider(g, p); // victory-pursuit
    loop {
        if g.players[p].commerce_percent[CommerceType::COMMERCE_CULTURE.idx()] != culture {
            g.player_set_commerce_percent(p, CommerceType::COMMERCE_CULTURE, culture);
        }
        let mut pct = 100 - culture;
        let mut paid = false;
        while pct >= 0 {
            if g.players[p].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] != pct {
                g.player_set_commerce_percent(p, CommerceType::COMMERCE_RESEARCH, pct);
            }
            let rate = g.player_calculate_gold_rate(p);
            if (rate >= 0 || gold + rate * 10 > reserve) && (saving == 0 || rate >= saving || pct <= 30) {
                paid = true;
                break;
            }
            pct -= 10;
        }
        if paid || culture == 0 {
            break;
        }
        culture = (culture - 20).max(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    #[test]
    fn research_only_counts_the_best_improvement_in_each_civic_option() {
        let d = ffh_data::global();
        let now = d.t("TECH_CODE_OF_LAWS");
        let next = d.t("TECH_RELIGIOUS_LAW");
        let choice = |name, needs, worth| {
            let civic = d.t::<CivicType>(name);
            CivicChoice { civic, option: d.civics[civic].civic_option_type.unwrap(), needs, worth, faith: None }
        };
        let choices = CivicChoices(vec![
            choice("CIVIC_DESPOTISM", None, 50),
            choice("CIVIC_CITY_STATES", None, 90),
            choice("CIVIC_ARISTOCRACY", Some(now), 130),
            choice("CIVIC_THEOCRACY", Some(next), 120),
            choice("CIVIC_NATIONHOOD", None, 80),
            choice("CIVIC_SOCIAL_ORDER", Some(next), 100),
            choice("CIVIC_CRUSADE", Some(next), 100),
        ]);
        let gains = |prior: &[TechType]| {
            let mut result = Vec::new();
            choices.improvements(next, prior, |_, _, v| result.push(v));
            result
        };
        assert_eq!(gains(&[]), [30, 20], "compare against the best available rival, count a tie once");
        assert_eq!(gains(&[now, next]), [20], "a better prerequisite civic removes the benefit");
    }

    /// What a civic does to the costs is priced as the rules charge them, inflation included.
    #[test]
    fn a_civics_expenses_are_inflated() {
        let mut g = crate::research::tests::cities_of([("CIVILIZATION_BANNOR", "LEADER_SABATHIEL"), ("CIVILIZATION_ELOHIM", "LEADER_EINION")]);
        let (d, p) = (g.d, PlayerId(0));
        g.setup.game_turn = 400;
        g.elapsed_game_turns = 400;
        let c = g.players[p].cities[0];
        g.city_set_population(c, 100); // (a city that costs gold)
        g.players[p].gold_per_turn = 5000; // (the weight of gold stays the same)
        g.players[p].inflation_modifier = 1000;
        let values = |g: &Game| d.civics.keys().map(|k| (civic_value(g, p, k), crate::finance::civic_expenses_x100(g, p, k), civic_gold_weight(g, p, is_derived(d, k)))).collect::<Vec<_>>();
        let inflated = values(&g);
        assert!(g.player_calculate_inflation_rate(p) >= 50, "{}", g.player_calculate_inflation_rate(p));
        g.players[p].inflation_modifier = -1000;
        assert_eq!(g.player_calculate_inflation_rate(p), 0);
        assert!(d.civics.keys().any(|k| crate::finance::civic_expenses_x100(&g, p, k) != 0));
        let mut changed = 0;
        for (k, ((v, cost, w), (v0, cost0, w0))) in d.civics.keys().zip(inflated.into_iter().zip(values(&g))) {
            assert_eq!(w, w0);
            assert!(((v0 - v) - (cost - cost0) * w / 100).abs() <= 2, "{}: {v0} to {v}, cost {cost0} to {cost}", d.civics[k].base.type_);
            changed += i32::from(((cost - cost0) * w / 100).abs() > 2);
        }
        assert!(changed > 0);
    }

    /// At war a field unit of the second tier is bought at the rush rate only while the empire can pay
    /// one more; a threatened city's is bought whatever it costs.
    #[test]
    fn no_field_unit_is_bought_that_the_empire_cannot_pay() {
        for (income, threatened, bought) in [(500, false, true), (-500, false, false), (-500, true, true)] {
            let mut g = crate::testkit::one_landmass_game_with(33, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let (d, p, foe) = (g.d, PlayerId(0), PlayerId(1));
            let c = g.player_init_city(p, 4, 5, true, true);
            g.player_init_city(foe, 15, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            let (t, o) = (g.players[p].team, g.players[foe].team);
            g.team_meet(t, o, false);
            g.team_declare_war(t, o, false, None);
            g.players[p].civics[d.t::<CivicOptionType>("CIVICOPTION_ECONOMY")] = Some(d.t("CIVIC_GOLD_STANDARD"));
            let (warrior, axeman) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<UnitType>("UNIT_AXEMAN"));
            // (Enough soldiers that one more costs gold.)
            for _ in 0..30 {
                g.player_init_unit(p, warrior, 8, 7, Some(UnitAIType::UNITAI_ATTACK), None);
            }
            g.player_init_unit(p, warrior, 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            if threatened {
                for _ in 0..4 {
                    g.player_init_unit(foe, axeman, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
                }
            }
            g.city_clear_order_queue(c);
            g.city_push_order(c, OrderType::ORDER_TRAIN, axeman.i(), UnitAIType::UNITAI_CITY_DEFENSE.i(), false, false, false, true);
            assert!(g.city_production_turns_left(c) > 4, "not bought as nearly done");
            g.players[p].gold = 400;
            g.players[p].gold_per_turn = income;
            hurry(&mut g, p);
            assert_eq!(g.players[p].gold < 400, bought, "income {income}, threatened {threatened}");
        }
    }

    /// The choice of a state religion counts what each religion alone allows (the Ashen Veil's
    /// Sacrifice the Weak once the Infernal Pact is known) and the leader's liking for it.
    #[test]
    fn a_religion_is_worth_what_it_allows_and_the_leaders_liking() {
        let mut g = crate::research::tests::cities_of([("CIVILIZATION_SHEAIM", "LEADER_OS-GABELLA"), ("CIVILIZATION_ELOHIM", "LEADER_EINION")]);
        let d = g.d;
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let (veil, overlords) = (d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), d.t::<ReligionType>("RELIGION_OCTOPUS_OVERLORDS"));
        for r in [veil, overlords] {
            g.city_set_has_religion(c, r, true, false, false);
        }
        g.city_set_population(c, 12); // a large city: Sacrifice the Weak feeds its citizens on half the food
        assert_eq!(religion_liking(&g, p, veil), 100);
        assert_eq!(religion_hold(&g, p, veil) - religion_hold(&g, p, overlords), 100 - religion_liking(&g, p, overlords));
        // The Pact's civic counts in full once it is known, less while it is far off, and only for
        // the religion that allows it.
        let civics = |g: &Game, r, percent| CivicChoices::of_faith(g, p, r, |_| percent);
        let (known, far) = (civics(&g, veil, 100), civics(&g, veil, 10));
        assert!(known > 0 && far < known, "{known} {far}");
        assert_eq!(civics(&g, overlords, 100), 0, "the Overlords allow no civic");
        let before = religion_value(&g, p, veil);
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_INFERNAL_PACT"), true, Some(p), false, false);
        assert_eq!(civics(&g, veil, 0), known);
        assert!(religion_value(&g, p, veil) > before);
        // With both in its city it takes the one its leader likes and that allows more.
        religion(&mut g, p);
        assert_eq!(g.player_get_state_religion(p), Some(veil));
        assert_eq!(g.players[p].ai_religion_timer, 0, "the first religion can be left at any review");
        // It leaves the Overlords for the Veil as well, and then keeps it for a while.
        g.players[p].anarchy_turns = 0;
        g.player_set_last_state_religion(p, Some(overlords));
        g.players[p].conversion_timer = 0;
        religion(&mut g, p);
        assert_eq!(g.player_get_state_religion(p), Some(veil));
        assert_eq!(g.players[p].ai_religion_timer, RELIGION_KEEP * crate::valuation::horizon(&g));
    }

    /// A religion does not lose its worth by giving what it promised: its hero counts while we
    /// could train him, while he is in production, and when we have him.
    #[test]
    fn a_religion_keeps_the_worth_of_its_hero_once_we_have_him() {
        let mut g = crate::research::tests::cities_of([("CIVILIZATION_SHEAIM", "LEADER_OS-GABELLA"), ("CIVILIZATION_ELOHIM", "LEADER_EINION")]);
        let d = g.d;
        let p = PlayerId(0);
        let c = g.players[p].cities[0];
        let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        let rosier = d.t::<UnitType>("UNIT_ROSIER");
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_CORRUPTION_OF_SPIRIT"), true, Some(p), false, false);
        g.city_set_has_religion(c, veil, true, false, false);
        g.player_convert(p, Some(veil));
        let class = d.units[rosier].unit_class_type.unwrap();
        let worth = |g: &Game| crate::research::faith_value(g, p, veil);
        let could = worth(&g);
        g.players[p].unit_class_making[class] += 1;
        let making = worth(&g);
        g.players[p].unit_class_making[class] -= 1;
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        g.player_init_unit(p, rosier, x, y, Some(UnitAIType::UNITAI_HERO), None);
        let have = worth(&g);
        assert!(could > 0 && making >= could && have >= could, "{could} {making} {have}");
    }

    /// A civic's food is worth the growth it brings, and at least a hammer a food: at the happy
    /// cap, where the growth is nothing, the citizens trade the food for other yields.
    #[test]
    fn a_civic_food_is_worth_at_least_a_hammer() {
        let hammer = crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()];
        let (g, c) = crate::valuation::tests::city_with_room(0, 4);
        assert_eq!(crate::valuation::civic_food(&g, c, 2, false), 0, "the happiness cap stops the city");
        assert_eq!(civic_food_value(&g, c, 2, false), 2 * hammer);
        assert_eq!(civic_food_value(&g, c, -2, false), -2 * hammer);
        assert_eq!(civic_food_value(&g, c, 0, false), 0);
    }

    /// Cheaper growth (Agrarianism) is worth the citizens it brings sooner: nothing at the happiness
    /// cap, nothing without a surplus to grow on, and about the same to drop as to adopt.
    #[test]
    fn cheaper_growth_is_worth_the_citizens_it_brings_sooner() {
        let (mut g, c) = crate::valuation::tests::growing_city(9, 9);
        let p = g.cities[c].owner;
        assert!(g.city_food_difference(c, true) > 0);
        let agrarianism = g.d.t::<CivicType>("CIVIC_AGRARIANISM");
        let m = g.d.civics[agrarianism].growth_food_modifier;
        let gain = crate::valuation::civic_growth(&g, c, m, false);
        assert!(gain > 0);
        g.player_set_civics(p, g.d.civics[agrarianism].civic_option_type.unwrap(), Some(agrarianism));
        let kept = crate::valuation::civic_growth(&g, c, m, true);
        assert!(kept > 0 && (kept - gain).abs() * 4 <= gain, "{gain} {kept}");
        let (capped, c) = crate::valuation::tests::city_with_room(0, 4);
        assert_eq!(crate::valuation::civic_growth(&capped, c, m, false), 0);
    }

    /// A slot for each type of specialist is worth the best of them over the worst jobs, to a city
    /// with the food for it and no slots of its own.
    #[test]
    fn specialist_slots_are_worth_the_jobs_they_better() {
        let (mut g, c) = crate::valuation::tests::city_with_room(8, 4);
        g.city_set_population(c, 6);
        g.city_assign_working_plots(c);
        let info = &g.d.civics[g.d.t::<CivicType>("CIVIC_MERCANTILISM")];
        let some = slot_value(&g, c, info, false);
        assert!(some > 0);
        for s in g.d.specialists.keys() {
            g.cities[c].max_specialist_count[s] = 9;
        }
        assert_eq!(slot_value(&g, c, info, false), 0, "slots to spare already");
    }

    /// Guilds is worth the buildings it makes give more, about the same to drop as to adopt.
    #[test]
    fn guilds_is_worth_its_buildings() {
        let (mut g, c) = crate::valuation::tests::city_with_room(8, 8);
        let p = g.cities[c].owner;
        let guilds = g.d.t::<CivicType>("CIVIC_GUILDS");
        let bare = civic_value(&g, p, guilds);
        for b in ["BUILDING_MARKET", "BUILDING_FORGE", "BUILDING_INN"] {
            g.city_set_num_real_building(c, g.d.t(b), 1);
        }
        let worth = civic_value(&g, p, guilds);
        assert!(worth > bare, "{bare} {worth}");
        g.player_set_civics(p, g.d.civics[guilds].civic_option_type.unwrap(), Some(guilds));
        let kept = civic_value(&g, p, guilds);
        assert!((kept - worth).abs() * 10 <= worth, "{worth} {kept}");
    }

    /// A citizen the city has no room to grow past costs only its work until it grows back; one of a
    /// city still growing costs its work all the way.
    #[test]
    fn slavery_is_worth_most_at_the_citys_largest() {
        let d = ffh_data::global();
        let h = d.t::<HurryType>("HURRY_POPULATION");
        let slavery = &d.civics[d.t::<CivicType>("CIVIC_SLAVERY")];
        let worth = |room: i32| {
            let (mut g, c) = crate::valuation::tests::growing_city(9, 9);
            g.cities[c].extra_happiness -= g.city_happy_level(c) - g.city_unhappy_level(c, 0) - room;
            g.city_set_population(c, 4);
            let hammers = g.city_extra_production_difference(c, g.city_production_per_population(c, h));
            let gain = rush_gain(&g, c, 1, hammers);
            assert!(gain <= hammers * crate::valuation::BUILDING_YIELD_WEIGHTS[1]);
            // The unhappiness of an earlier rush is no reason to wait.
            g.cities[c].hurry_anger_timer = 1;
            (gain, rush_value(&g, c, slavery))
        };
        let (full, growing) = (worth(1), worth(9));
        assert!(full.0 > growing.0 && full.1 > 0, "{full:?} {growing:?}");
    }

    /// With Mysticism known and a capital that makes something, God King replaces Despotism.
    #[test]
    fn a_better_government_replaces_a_bad_one() {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let p = PlayerId(0);
        let c = g.player_init_city(p, 6, 5, true, true);
        g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 30);
        let (despotism, god_king) = (d.t::<CivicType>("CIVIC_DESPOTISM"), d.t::<CivicType>("CIVIC_GOD_KING"));
        let option = d.civics[despotism].civic_option_type.unwrap();
        g.player_set_civics(p, option, Some(despotism));
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_MYSTICISM"), true, Some(p), false, false);
        let allowed: Vec<CivicType> = d.civics.keys().filter(|&c| d.civics[c].civic_option_type == Some(option) && g.player_can_do_civics(p, Some(c))).collect();
        assert!(allowed.len() == 2 && allowed.contains(&despotism) && allowed.contains(&god_king), "{allowed:?}");
        let (old, new) = (civic_value(&g, p, despotism), civic_value(&g, p, god_king));
        assert!(new > old + switch_gain(&g, p), "{old} {new}");
        g.players[p].ai_civic_timer = 0;
        g.players[p].revolution_timer = 0;
        assert!(!g.player_is_anarchy(p));
        g.set_game_turn(20); // a review turn for player 0 at every cadence
        civics(&mut g, p);
        assert_eq!(g.players[p].civics[option], Some(god_king));
    }

    /// War weariness is priced by the citizens it angers: nothing at peace, and at war the same
    /// whether the civic is run or not.
    #[test]
    fn a_civics_war_weariness_costs_nothing_at_peace() {
        let (mut g, c) = crate::valuation::tests::city_with_room(0, 12);
        let p = PlayerId(0);
        g.city_set_population(c, 12);
        g.city_change_extra_happiness(c, -3 - g.city_happy_level(c) + g.city_unhappy_level(c, 0));
        let info = &g.d.civics[g.d.t::<CivicType>("CIVIC_CITY_STATES")];
        assert!(info.war_weariness_modifier > 0);
        g.players[p].war_weariness_percent_anger = 0;
        assert_eq!(war_weariness_value(&g, p, info, false), 0);
        g.players[p].war_weariness_percent_anger = 500;
        assert!(crate::valuation::war_weariness_ended(&g, c, info.war_weariness_modifier) < 0);
        assert!(war_weariness_value(&g, p, info, false) < 0);
        g.players[p].war_weariness_modifier += info.war_weariness_modifier;
        assert!(war_weariness_value(&g, p, info, true) < 0);
    }

    /// Great Person points are worth something to a civic that multiplies them: Pacifism where the
    /// city makes some, more than where it makes none; the same whether it is run or not.
    #[test]
    fn pacifism_is_worth_the_great_person_points_it_adds() {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 6, 5, true, true);
        let pacifism = g.d.t::<CivicType>("CIVIC_PACIFISM");
        let worth = |g: &mut Game, points: i32| {
            g.cities[c].base_great_people_rate = points;
            derived_value(g, p, pacifism, 8)
        };
        assert!(worth(&mut g, 0) > 0, "the points it gives every city");
        let added = |g: &mut Game| worth(g, 20) - worth(g, 0);
        assert_eq!(added(&mut g), 10 * crate::valuation::GREAT_PERSON_POINT / crate::valuation::CIVIC_POINT);
        g.player_set_civics(p, g.d.civics[pacifism].civic_option_type.unwrap(), Some(pacifism));
        assert_eq!(added(&mut g), 10 * crate::valuation::GREAT_PERSON_POINT / crate::valuation::CIVIC_POINT);
    }

    /// A review weighs the anarchy of a change: the better government waits while the empire's output
    /// of the turns of anarchy is worth more than it, and comes at once in a golden age.
    #[test]
    fn a_change_of_civics_pays_for_its_anarchy() {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let p = PlayerId(0);
        g.player_init_city(p, 6, 5, true, true);
        let c = g.player_init_city(p, 12, 5, true, true);
        let (despotism, god_king) = (d.t::<CivicType>("CIVIC_DESPOTISM"), d.t::<CivicType>("CIVIC_GOD_KING"));
        let option = d.civics[despotism].civic_option_type.unwrap();
        g.player_set_civics(p, option, Some(despotism));
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_MYSTICISM"), true, Some(p), false, false);
        g.players[p].ai_civic_timer = 0;
        g.players[p].revolution_timer = 0;
        g.set_game_turn(20); // a review turn for player 0
        g.city_set_base_yield_rate(g.player_get_capital_city(p).unwrap(), YieldType::YIELD_PRODUCTION, 60);
        // (Outside the capital, where God King adds nothing to it.)
        g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 20000);
        let mut new = g.players[p].civics.clone();
        new[option] = Some(god_king);
        let gain = civic_value(&g, p, god_king) - civic_value(&g, p, despotism);
        assert!(anarchy_cost(&g, p, &new) + switch_gain(&g, p) > gain, "{gain}");
        civics(&mut g, p);
        assert_eq!(g.players[p].civics[option], Some(despotism));
        g.players[p].golden_age_turns = 5;
        assert_eq!(anarchy_cost(&g, p, &new), 0);
        civics(&mut g, p);
        assert_eq!(g.players[p].civics[option], Some(god_king));
    }

    /// The old value prices no trade routes: every civic that adds or closes some is derived.
    #[test]
    fn every_civic_with_trade_routes_is_derived() {
        let d = ffh_data::global();
        let with: Vec<CivicType> = d.civics.keys().filter(|&c| d.civics[c].trade_routes != 0 || d.civics[c].coastal_trade_routes != 0 || d.civics[c].no_foreign_trade).collect();
        assert!(with.contains(&d.t::<CivicType>("CIVIC_FOREIGN_TRADE")));
        for c in with {
            assert!(is_derived(d, c), "{}: `old_value` would not see its trade routes", d.civics[c].base.type_);
        }
    }

    /// Nationhood is worth the happiness it gives for a city's Training Yard.
    #[test]
    fn nationhood_counts_its_training_yards() {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR"]);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 6, 5, true, true);
        g.city_set_population(c, 3);
        let one_angry = |g: &mut Game| {
            let room = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
            g.city_change_extra_happiness(c, -1 - room);
        };
        let nationhood = d.t::<CivicType>("CIVIC_NATIONHOOD");
        let held = g.players[p].civics.iter().any(|&k| k == Some(nationhood));
        one_angry(&mut g);
        let before = civic_value(&g, p, nationhood);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TRAINING_YARD"), 1);
        one_angry(&mut g); // (the leader's trait may give the yard some happiness already)
        let one = crate::valuation::civic_happiness(&g, c, 1, held);
        assert!(one > 0);
        assert_eq!(civic_value(&g, p, nationhood) - before, one);
    }

    /// The happiness of a state religion counts for a leader who may adopt the religion of his
    /// city, not for an agnostic one.
    #[test]
    fn an_agnostic_leader_expects_no_state_religion() {
        let mut g = crate::research::tests::cities_of([("CIVILIZATION_GRIGORI", "LEADER_CASSIEL"), ("CIVILIZATION_ELOHIM", "LEADER_EINION")]);
        let d = g.d;
        let (order, civic) = (d.t::<ReligionType>("RELIGION_THE_ORDER"), d.t::<CivicType>("CIVIC_RELIGION"));
        let mut faith = |p: PlayerId| -> i32 {
            let c = g.players[p].cities[0];
            g.city_set_population(c, 3);
            g.city_set_has_religion(c, order, true, false, false);
            assert!(g.players[p].has_religion_count[order] > 0 && g.player_get_state_religion(p).is_none());
            let room = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
            g.city_change_extra_happiness(c, -1 - room);
            let with = civic_value(&g, p, civic);
            // The same city, its religion not one to adopt.
            g.players[p].has_religion_count[order] = 0;
            with - civic_value(&g, p, civic)
        };
        assert_eq!(faith(PlayerId(0)), 0, "the Grigori");
        assert!(faith(PlayerId(1)) > 0, "the Elohim");
    }

    /// Magocracy changes the price of the units still to be trained: the army we have costs it
    /// nothing, an Adept in training speaks for it, a Warrior against it, each by the hammers.
    #[test]
    fn magocracy_prices_the_unit_in_training_and_not_the_army() {
        let (mut g, c) = crate::valuation::tests::city_with_room(4, 8);
        let d = g.d;
        let p = PlayerId(0);
        let magocracy = d.t::<CivicType>("CIVIC_MAGOCRACY");
        let (warrior, adept) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<UnitType>("UNIT_ADEPT"));
        let before = crate::cards_economy::civic_value(&g, p, magocracy, 0);
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        for _ in 0..20 {
            g.player_init_unit(p, warrior, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        assert_eq!(crate::cards_economy::civic_value(&g, p, magocracy, 0), before, "trained and paid for");

        let mut worth = |unit: Option<UnitType>| {
            g.city_clear_order_queue(c);
            if let Some(u) = unit {
                g.city_push_order(c, OrderType::ORDER_TRAIN, u.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, true, true);
            }
            assert_eq!(g.city_production_unit(c), unit);
            g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 10);
            let hammers = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
            assert!(hammers > 0);
            (city_value(&g, c, magocracy, None, false, &crate::valuation::BUILDING_COMMERCE_WEIGHTS), hammers * crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()])
        };
        let (idle, points) = worth(None);
        assert_eq!(worth(Some(adept)).0 - idle, points, "half the price: twice the units");
        assert_eq!(worth(Some(warrior)).0 - idle, -20 * points / 100, "a quarter dearer: a fifth fewer");
    }

    /// Republic is worth the anger it causes whoever does not run it: to adopt, the anger it would
    /// end; held, the anger that would come back. Nothing while no rival runs it.
    #[test]
    fn republic_is_worth_the_anger_it_ends() {
        let (mut g, c) = crate::valuation::tests::city_with_room(4, 8);
        let (p, rival) = (PlayerId(0), PlayerId(1));
        g.player_init_city(rival, 14, 5, true, true);
        let d = g.d;
        let republic = d.t::<CivicType>("CIVIC_REPUBLIC");
        let option = d.civics[republic].civic_option_type.unwrap();
        g.city_set_population(c, 10);
        // Six citizens above the happiness cap, whoever runs what: more than all of the civic's
        // happiness puts back to work.
        let six_angry = |g: &mut Game| {
            let room = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
            g.city_change_extra_happiness(c, -6 - room);
            assert_eq!(g.city_angry_population(c, 0), 6);
        };
        let worth = |g: &Game, held: bool| city_value(g, c, republic, None, held, &crate::valuation::BUILDING_COMMERCE_WEIGHTS);
        six_angry(&mut g);
        let (adopt, keep) = (worth(&g, false), worth(&g, true));
        g.player_set_civics(rival, option, Some(republic));
        assert_eq!(g.player_get_civic_percent_anger(p, republic, true), 200, "the only rival's cities");
        assert!(d.civics[republic].largest_city_happiness <= 4);
        six_angry(&mut g);
        let two = crate::valuation::civic_happiness(&g, c, 2, false);
        assert!(two > 0);
        assert_eq!(worth(&g, false) - adopt, two, "200 per 1000 of 10 citizens");
        assert!(worth(&g, true) > keep);
    }

    /// Unlimited specialists are worth their jobs to a player that ignores food (the Infernals),
    /// whose citizens' food is never enough by the usual count; a civic's food is worth nothing
    /// to it.
    #[test]
    fn unlimited_specialists_are_worth_something_without_food() {
        let (mut g, c) = crate::valuation::tests::city_with_room(8, 4);
        let owner = g.cities[c].owner;
        g.players[owner].ignore_food = true;
        g.city_set_population(c, 6);
        g.player_update_yield(owner);
        g.city_assign_working_plots(c);
        let info = &g.d.civics[g.d.t::<CivicType>("CIVIC_SCHOLARSHIP")];
        assert!(g.city_yield_rate(c, YieldType::YIELD_FOOD) < g.city_food_consumption(c, false, 0), "no food, and mouths to feed");
        assert_eq!(g.city_food_difference(c, true), 0, "which the rules do not count");
        assert!(specialist_value(&g, c, info, false) > 0);
        assert_eq!(civic_food_value(&g, c, 2, false), 0);
    }

    /// A civic's change to an improvement's yield stops at 0, as the rules keep the yield: a plot
    /// without hammers loses none to a -1; held, dropping the civic gives back only what the plot
    /// has of its own.
    #[test]
    fn a_civic_takes_no_yield_below_zero() {
        let g = one_landmass_game(43);
        let team = g.players[PlayerId(0)].team;
        let prod = YieldType::YIELD_PRODUCTION;
        let plots: Vec<PlotIdx> = (0..g.map.num_plots()).map(|i| PlotIdx(i as u32)).filter(|&q| !g.plot_is_water(q)).collect();
        let bare = plots.iter().copied().find(|&q| g.map.plots[q].yields[prod.idx()] == 0 && g.plot_calculate_nature_yield(q, prod, Some(team), false) <= 0).expect("a plot without hammers");
        assert_eq!(plot_change(&g, bare, prod, -1, false, team), 0, "adopted: nothing to lose");
        assert_eq!(plot_change(&g, bare, prod, -1, true, team), 0, "held: nothing to give back");
        assert_eq!(plot_change(&g, bare, prod, 2, false, team), 2);
        let hill = plots.iter().copied().find(|&q| q != bare).expect("a second land plot");
        let mut g = g;
        g.map.plots[hill].yields[prod.idx()] = 2;
        assert_eq!(plot_change(&g, hill, prod, -1, false, team), -1);
        assert_eq!(plot_change(&g, hill, prod, -1, true, team), -1);
        assert_eq!(plot_change(&g, hill, prod, 1, true, team), 1);
    }

    /// A city with the gold rush perk buys its last turns without a civic, at half price; its
    /// neighbour without the perk does not.
    #[test]
    fn a_perk_city_hurries_without_a_civic() {
        use ffh_core::city::specialties::GOLD_RUSH;
        let mut g = crate::testkit::one_landmass_game_with(36, &["CIVILIZATION_BANNOR"]);
        let (d, p) = (g.d, PlayerId(0));
        let cities = [(4, 5), (9, 5)].map(|(x, y)| g.player_init_city(p, x, y, true, true));
        let gold_hurry = d.t::<HurryType>("HURRY_GOLD");
        assert!(d.hurries.keys().all(|h| !g.player_can_hurry(p, h)) && g.player_unit_rush_gold(p) == 0, "the fixture: no civic or trait");
        let scout = d.t::<UnitType>("UNIT_SCOUT");
        for c in cities {
            g.city_clear_order_queue(c);
            g.city_push_order(c, OrderType::ORDER_TRAIN, scout.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, true, true);
            for _ in 0..200 {
                if g.city_production_turns_left(c) > 3 {
                    g.city_change_production(c, 1);
                }
            }
            assert!((2..=4).contains(&g.city_production_turns_left(c)), "nearly done");
        }
        let [with, without] = cities;
        g.players[p].gold = 10_000;
        let before = g.city_production(without);
        hurry(&mut g, p);
        assert_eq!(g.players[p].gold, 10_000, "no perk, no hurry");
        g.cities[with].specialty = Some(GOLD_RUSH);
        let cost = g.city_hurry_gold(with, gold_hurry);
        hurry(&mut g, p);
        assert_eq!(g.players[p].gold, 10_000 - cost);
        assert!(g.city_production(with) >= g.city_production_needed(with), "bought");
        assert_eq!(g.city_production(without), before);
    }

    /// The gold of the Khazad's vault level is kept once: three reserves above it buy the last
    /// turns of a build.
    #[test]
    fn the_vaults_gold_is_kept_once_by_a_hurry() {
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_KHAZAD"]);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 4, 5, true, true);
        let gold_hurry = d.t::<HurryType>("HURRY_GOLD");
        g.player_change_hurry_count(p, gold_hurry, 1);
        let scout = d.t::<UnitType>("UNIT_SCOUT");
        g.city_clear_order_queue(c);
        g.city_push_order(c, OrderType::ORDER_TRAIN, scout.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, true, true);
        for _ in 0..200 {
            if g.city_production_turns_left(c) > 3 {
                g.city_change_production(c, 1);
            }
        }
        assert!((2..=4).contains(&g.city_production_turns_left(c)), "nearly done");
        g.players[p].gold = 10_000;
        // One city: from 500 gold the vault overflows, the highest level; the reserve is 35.
        let short = 500 + g.city_hurry_gold(c, gold_hurry) + 3 * 35;
        g.players[p].gold = short;
        assert_eq!(crate::ext::gold_floor(&g, p), 500);
        hurry(&mut g, p);
        assert_eq!(g.players[p].gold, short, "not above three reserves");
        g.players[p].gold = short + 1;
        hurry(&mut g, p);
        assert_eq!(g.players[p].gold, 500 + 3 * 35 + 1, "bought");
    }
}
