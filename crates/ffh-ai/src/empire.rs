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
/// Caste System, Guilds, Military State; population under Slavery): a defender for a city
/// under threat, a settler or worker, a lifeboat wonder; with gold well above the reserve, anything nearly done
/// buys its last turns. Population only from a city at its happy cap, one citizen at a time,
/// once the anger from the last one has passed.
fn hurry(g: &mut Game, p: PlayerId) {
    let d = g.d;
    // Cards: the Condottieri Free State, Gold Standard (docs/CARDS.md): a player that buys units at
    // a rush rate (its trait's, its civic's) hurries them with gold whatever its Labor civic.
    let rush = g.player_unit_rush_gold(p) > 0;
    // The Free Companies live by the purse: they buy their army at peace too.
    let mercenary = d.traits.keys().any(|t| g.players[p].traits[t] && d.traits[t].unit_rush_gold > 0);
    let mut hurries: Vec<HurryType> = d.hurries.keys().filter(|&h| g.player_can_hurry(p, h) || rush && d.hurries[h].gold_per_production > 0).collect();
    if hurries.is_empty() {
        return;
    }
    // The cheapest gold first (Gold Standard's units-only hurry, docs/CARDS.md, before the Labor
    // civics' gold), then the population hurries.
    hurries.sort_by_key(|&h| (d.hurries[h].gold_per_production == 0, d.hurries[h].gold_per_production, h));
    let at_war = crate::production::civ_enemies_at_war(g, p) || crate::diplomacy::preparing_target(g, g.players[p].team).is_some();
    let reserve = 30 + 5 * g.players[p].cities.len() as i32;
    // Gold a civilization keeps (the Khazad's vault level) is not spent.
    let reserve = reserve + crate::ext::gold_floor(g, p);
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
                let cheap = info.attack_rating() > 0 && info.tier >= 2 && (at_war || mercenary) && hurries.iter().any(|&h| g.city_unit_rush_gold(c, h).is_some());
                info.found || info.work_rate > 0 && info.attack_rating() == 0 || threatened && info.attack_rating() > 0 || cheap
            }
            // A lifeboat wonder of our own (victory.rs) is bought as soon as the gold is there.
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
                let rich = g.players[p].gold - cost > reserve * 3 && turns <= 4;
                if (urgent && g.players[p].gold - cost >= reserve) || rich {
                    crate::trace!(g, p, "hurries {} with {} gold", g.cities[c].name, cost);
                    g.city_hurry(c, h);
                    break;
                }
            } else if d.hurries[h].production_per_population > 0 {
                let capped = g.city_happy_level(c) - g.city_unhappy_level(c, 0) <= 0;
                if urgent && capped && g.cities[c].population >= 4 && g.city_hurry_population(c, h) == 1 && g.cities[c].hurry_anger_timer == 0 {
                    crate::trace!(g, p, "hurries {} with a citizen", g.cities[c].name);
                    g.city_hurry(c, h);
                    break;
                }
            }
        }
    }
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
/// old value is the military's judgment (military production, war weariness, the XML weight).
/// Conquest is derived: what it costs is its food (`city_value`).
fn old_civic(civic: &str) -> bool {
    matches!(civic, "CIVIC_NATIONHOOD" | "CIVIC_CRUSADE")
}

/// Value of running `civic` (AI heuristic), in civic points.
pub fn civic_value(g: &Game, p: PlayerId, civic: CivicType) -> i32 {
    let d = g.d;
    let info = &d.civics[civic];
    let derived = info.civic_option_type.is_some_and(|o| derived_option(&d.civic_options[o].base.type_)) && !old_civic(&info.base.type_);
    let gold_w = civic_gold_weight(g, p, derived);
    let v = if derived { derived_value(g, p, civic, gold_w) } else { old_value(g, p, civic, gold_w) };
    let v = crate::ext::civic_value(g, p, civic, v); // the cards (docs/CARDS.md), civ-mechanics
    // The military civic (docs/MUSTER.md, section 9): while the soldiers' upkeep curve costs gold
    // its commissions would lift (or lift now, held), it wins its category outright; otherwise it
    // is valued by its other terms (its FFH2 free units are gone, and nothing here valued them).
    if info.commissions {
        let saving = crate::armies::commission_saving(g, p);
        if saving > 0 {
            dlog::term("civic", "commission_floor", v.max(0) - v);
            dlog::term("civic", "commission_outright", crate::valuation::COMMISSION_OUTRIGHT);
            dlog::term("civic", "commission_saving", saving * gold_w);
            return v.max(0) + crate::valuation::COMMISSION_OUTRIGHT + saving * gold_w;
        }
    }
    v
}

/// The same choices as a civic review, plus alternatives for which *only* a tech is
/// missing. Evaluate each civic once per research decision. Temporary requirements
/// (war, state religion, alignment, council mandates) are reconsidered next decision.
pub(crate) struct CivicChoices(Vec<CivicChoice>);

struct CivicChoice {
    civic: CivicType,
    option: CivicOptionType,
    needs: Option<TechType>,
    worth: i32,
}

impl CivicChoices {
    pub(crate) fn new(g: &Game, p: PlayerId) -> Self {
        use ffh_core::player::civics_religion::CivicRefusal;
        let mut choices = Vec::new();
        for civic in g.d.civics.keys() {
            let Some(option) = g.d.civics[civic].civic_option_type else { continue };
            let needs = match g.player_civic_refusals(p, civic).as_slice() {
                [] => None,
                [CivicRefusal::Tech(t)] if g.player_can_ever_research(p, *t) => Some(*t),
                _ => continue,
            };
            choices.push(CivicChoice { civic, option, needs, worth: civic_value(g, p, civic) });
        }
        Self(choices)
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

/// The value of the options not derived: the XML weight and hand constants.
fn old_value(g: &Game, p: PlayerId, civic: CivicType, gold_w: i32) -> i32 {
    let d = g.d;
    let info = &d.civics[civic];
    let pl = &g.players[p];
    let n = pl.cities.len() as i32;
    let pop = pl.total_population;
    // Conquest (`bMilitaryFoodProduction`) gets no XML weight here (700 a city outbid every other
    // economy civic, and the cities of the civs that ran it stalled); derived, its food is priced.
    let mut v = if info.military_food_production { 0 } else { info.ai_weight * n.max(1) };
    let mut log = dlog::Steps::new("civic", 0);
    log.at("ai_weight", v);
    if pl.personality_type.is_some_and(|l| d.leader_heads[l].favorite_civic == Some(civic)) {
        v += 300 + 50 * n;
    }
    log.at("favourite_civic", v);
    let yw = crate::valuation::eaten_weights(g, p, crate::valuation::CIVIC_YIELD_MODIFIER_WEIGHTS);
    let points = crate::valuation::eaten_weights(g, p, crate::valuation::CIVIC_YIELD_WEIGHTS);
    for i in 0..YieldType::NUM {
        v += info.yield_modifier[i] * pop * yw[i] / 10;
        v += info.capital_yield_modifier[i] * yw[i];
    }
    log.at("yield_modifiers", v);
    for i in 0..CommerceType::NUM {
        // `Player::commerce_rate` is stored x100: a commerce point the modifier adds or takes is
        // 4 civic points, as a trade route's commerce is (`caravans::civic_value`).
        v += info.commerce_modifier[i] * pl.commerce_rate[i].max(0) / 2500;
        v += info.capital_commerce_modifier[i];
    }
    log.at("commerce_modifiers", v);
    v += info.largest_city_happiness * 20;
    if !pl.ignore_food {
        v += info.extra_health * 15 * n; // health is only food eaten
    }
    log.at("happiness_and_health", v);
    if pl.state_religion_count > 0 || g.player_get_state_religion(p).is_some() {
        v += info.state_religion_happiness * 20 * n;
    }
    v += info.non_state_religion_happiness * 10 * n;
    log.at("religion_happiness", v);
    v += info.free_experience * 15 + info.free_specialist * 30 * n;
    log.at("experience_and_free_specialist", v);
    v += crate::caravans::civic_value(g, p, info.trade_routes, info.coastal_trade_routes); // trade routes (docs/TRADE.md)
    log.at("trade_routes", v);
    v += info.worker_speed_modifier / 2 + info.military_production_modifier / 2;
    log.at("worker_speed_and_military_production", v);
    v -= info.war_weariness_modifier / 4;
    log.at("war_weariness", v);
    v -= g.player_get_single_civic_upkeep(p, Some(civic), true) * gold_w;
    log.at("upkeep", v);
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

/// The value derived from the rules (docs/AI_ARCHITECTURE.md, section 5.3; Phase 4b, civics), in
/// civic points (a point a turn on the building scale over `valuation::CIVIC_POINT`): what the
/// civic changes in each city ([`city_value`]), its gold (upkeep, city maintenance), its trade
/// routes, its worker speed. Kept from the old value: the XML weight where the rules cannot price
/// the civic (a council's membership is diplomacy; a government decides who runs the cities,
/// docs/GOVERNORS.md), the leader's favourite, and the military's own judgments (experience, war
/// weariness: section 5.3 leaves military power out). Not priced: hurrying (gold under Arete,
/// Caste System, Guilds and Military State, population under Slavery; against Tribalism and
/// Apprenticeship only), the great people rate, enslavement.
/// For a civic held, what dropping it would cost; for any other, what adopting it would bring.
fn derived_value(g: &Game, p: PlayerId, civic: CivicType, gold_w: i32) -> i32 {
    use crate::valuation as val;
    let d = g.d;
    let info = &d.civics[civic];
    let pl = &g.players[p];
    let n = pl.cities.len() as i32;
    let held = pl.civics.iter().any(|&c| c == Some(civic));
    let council = d.vote_sources.iter().any(|vs| vs.civic == Some(civic));
    let government = d.civics.iter().any(|o| o.governed && o.civic_option_type == info.civic_option_type);
    let mut v = if council || government { info.ai_weight * n.max(1) } else { 0 };
    let mut log = dlog::Steps::new("civic", 0);
    log.at("ai_weight", v);
    if pl.personality_type.is_some_and(|l| d.leader_heads[l].favorite_civic == Some(civic)) {
        v += 300 + 50 * n;
    }
    log.at("favourite_civic", v);
    let wc = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_COMMERCE.idx()];
    let wp = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()];
    let mut cw = val::BUILDING_COMMERCE_WEIGHTS;
    cw[CommerceType::COMMERCE_GOLD.idx()] = gold_w;
    // The state religion the civic's religion terms apply to: ours, or the one we would adopt.
    let state = g.player_get_state_religion(p).or_else(|| {
        (info.state_religion || pl.state_religion_count > 0).then(|| d.religions.keys().filter(|&r| pl.has_religion_count[r] > 0).max_by_key(|&r| (religion_value(g, p, r), std::cmp::Reverse(r)))).flatten()
    });
    for &c in &pl.cities {
        v += city_value(g, c, civic, state, held, &cw); // (names its own terms)
    }
    log.skip(v);
    // Gold: civic upkeep, city maintenance and ordinary support for soldiers.
    v -= g.player_get_single_civic_upkeep(p, Some(civic), true) * gold_w;
    log.at("upkeep", v);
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
    dlog::term("civic", "free_experience", info.free_experience * 15);
    dlog::term("civic", "war_weariness", -(info.war_weariness_modifier / 4));
    v + info.free_experience * 15 - info.war_weariness_modifier / 4
}

/// The decision log's names of a civic's commerce, by commerce type.
const COMMERCE_TERMS: [&str; CommerceType::NUM] = ["gold", "research", "culture", "espionage"];

/// What `civic` changes in city `c`, in civic points: the yields (the improvements worked, the
/// yield modifiers, the food each citizen eats, Conquest's food into units), the military
/// production on the unit trained, the commerce modifiers, the specialists' commerce, the
/// happiness and health, the specialists ([`specialist_value`]).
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
    for i in 0..YieldType::NUM {
        let m = info.yield_modifier[i] + if capital { info.capital_yield_modifier[i] } else { 0 };
        y[i] += m * city.base_yield_rate[i] / 100;
    }
    // A civic's food per citizen replaces the default each citizen eats (`city_food_consumption`).
    if info.food_consumption_per_population != 0 {
        y[0] += (d.defines.food_consumption_per_population - info.food_consumption_per_population) * city.population;
    }
    let training = g.city_production_unit(c);
    // Conquest (`military_food_production`): a city training a military unit puts its food
    // surplus into the unit and stops growing. The food is lost in every city with a surplus, as
    // the cities train units much of the time a civic is held (counted at the cities training one
    // at the review, the rule looked free between wars, and a third of the civs ran Conquest and
    // stopped growing); its hammers go to military power, which the derivation leaves out.
    if info.military_food_production {
        y[0] -= (g.city_yield_rate(c, YieldType::YIELD_FOOD) - g.city_food_consumption(c, false, 0)).max(0);
    }
    let food = civic_food_value(g, c, y[0], held);
    dlog::term("civic", "food", food);
    dlog::term("civic", "production", y[1] * wp);
    dlog::term("civic", "commerce_yield", y[2] * wc);
    v += food + y[1] * wp + y[2] * wc;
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
    // Commerce: the percentages on the city's base commerce, the specialists' extra commerce.
    let specialists: i32 = d.specialists.keys().map(|s| city.specialist_count[s] + city.free_specialist_count[s]).sum();
    for k in 0..CommerceType::NUM {
        let m = info.commerce_modifier[k] + if capital { info.capital_commerce_modifier[k] } else { 0 };
        let added = m * g.city_base_commerce_rate_times100(c, CommerceType::from_usize(k)) / 100;
        let extra = info.specialist_extra_commerce[k] * specialists * 100;
        v += if k == CommerceType::COMMERCE_CULTURE.idx() { val::civic_culture(g, c, added) + val::civic_culture(g, c, extra) } else { added * cw[k] / 100 + extra * cw[k] / 100 };
        log.at(COMMERCE_TERMS[k], v);
    }
    // Happiness and health: the largest cities', the religions', the buildings', the features',
    // the garrison's; the anger the civic causes whoever does not run it (Republic).
    let mut happy = if g.city_find_population_rank(c) <= d.worlds[g.setup.world_size].target_num_cities { info.largest_city_happiness } else { 0 };
    for r in d.religions.keys().filter(|&r| city.has_religion[r]) {
        happy += if Some(r) == state { info.state_religion_happiness } else { info.non_state_religion_happiness };
    }
    let mut health = info.extra_health;
    if let Some(civ) = g.player_get_civilization_type(city.owner) {
        for (class, &h) in info.building_happiness_changes.iter_enumerated() {
            let hl = info.building_health_changes[class];
            if (h != 0 || hl != 0) && d.civ_building(civ, class).is_some_and(|b| g.city_num_active_building(c, b) > 0) {
                happy += h;
                health += hl;
            }
        }
    }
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
    let healthiness = val::civic_health(g, c, health, held);
    dlog::term("civic", "health", healthiness);
    v + happiness + healthiness + specialist_value(g, c, info, held)
}

/// What a civic's `ch` to yield `i` of the improvement on plot `q` changes there: the rules keep a
/// yield at 0 or more (`plot_calculate_yield`), so a farm without hammers loses none to
/// Agrarianism's -1. For a civic `held` (its change in the plot's yield now), what dropping it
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
fn civic_food_value(g: &Game, c: CityId, n: i32, held: bool) -> i32 {
    if n == 0 || g.players[g.cities[c].owner].ignore_food {
        return 0;
    }
    let grow = crate::valuation::civic_food(g, c, n, held);
    let hammers = n * crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()];
    if n > 0 { grow.max(hammers) } else { grow.min(hammers) }
}

/// What a civic's specialists are worth in city `c`, in civic points (a specialist's yields and
/// commerce at the building scale's weights): its free specialists, each the best specialist the
/// city may run with it; and the specialists it makes valid, where the city's citizens work jobs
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
    if info.free_specialist == 0 && valid.is_empty() {
        return 0;
    }
    // A specialist's points, with the civic's extra commerce (`extra`) or without it.
    let points_with = |s: SpecialistType, extra: bool| -> i32 {
        let y: i32 = (0..YieldType::NUM).map(|i| g.player_specialist_yield(p, s, YieldType::from_usize(i)) * val::BUILDING_YIELD_WEIGHTS[i]).sum();
        let cm: i32 = (0..CommerceType::NUM).map(|k| (g.player_specialist_commerce(p, s, CommerceType::from_usize(k)) + if extra { info.specialist_extra_commerce[k] } else { 0 }) * val::BUILDING_COMMERCE_WEIGHTS[k]).sum();
        y + cm
    };
    let points = |s: SpecialistType| points_with(s, true);
    let job = |y: [i32; YieldType::NUM]| -> i32 { (0..YieldType::NUM).map(|i| y[i] * val::BUILDING_YIELD_WEIGHTS[i]).sum() };
    let best_any = d.specialists.keys().filter(|&s| g.city_is_specialist_valid(c, s, 1) || info.specialist_valid[s]).map(points).max().unwrap_or(0);
    let mut v = info.free_specialist * best_any;
    dlog::term("civic", "free_specialist", v);
    let mut log = dlog::Steps::new("civic", v);
    let Some(best) = valid.iter().map(|&s| points(s)).max() else { return v };
    let plots = (0..g.city_num_city_plots(c).max(0) as usize).filter(|&i| i != CITY_HOME_PLOT).filter_map(|i| g.city_index_plot(c, i).map(|q| (i, q)));
    if held {
        let over: i32 = valid.iter().map(|&s| (city.specialist_count[s] - city.max_specialist_count[s]).max(0)).sum();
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
    let (period, min_gain) = crate::ext::civic_cadence(g, p, (10, crate::valuation::CIVIC_SWITCH_GAIN)); // trait-play
    if (g.game_turn() + p.0 as i32) % period != 0 && !crate::finance::civics_due(g, p) { // bankruptcy-guard
        return;
    }
    let d = g.d;
    let current = g.players[p].civics.clone();
    let mut new = current.clone();
    let mut gain = 0;
    for opt in d.civic_options.keys() {
        let slot = d.civic_options[opt].base.type_.as_str();
        dlog::begin(g, p, "civic", slot);
        dlog::open("civic");
        let mut best: Option<(CivicType, i32)> = current[opt].map(|c| (c, civic_value(g, p, c)));
        if let Some((c, v)) = best {
            dlog::option("civic", slot, &d.civics[c].base.type_, v, dlog::Rate::ONE, "");
        }
        let cur_value = best.map_or(i32::MIN, |(_, v)| v);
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
                gain += v - cur_value.max(0);
            }
        }
    }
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

/// What religion `r` is worth to `p` as its state religion (AI heuristic): 10 a city it has
/// spread to, 25 for the leader's favourite, 20 when we hold its holy city. Without the stickiness
/// of the current religion, which [`religion`] adds.
pub(crate) fn religion_value(g: &Game, p: PlayerId, r: ReligionType) -> i32 {
    let fav = g.players[p].personality_type.and_then(|l| g.d.leader_heads[l].favorite_religion);
    let mut v = g.players[p].has_religion_count[r] * 10;
    let mut log = dlog::Steps::new("religion", 0);
    log.at("cities", v);
    if fav == Some(r) {
        v += 25;
    }
    log.at("favourite_religion", v);
    if g.player_has_holy_city(p, r) {
        v += 20;
    }
    log.at("holy_city", v);
    v
}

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
            let sticky = crate::ext::religion_stickiness(g, p, 15); // conversion costs anarchy (trait-play)
            dlog::term("religion", "stickiness", sticky);
            v += sticky;
        }
        dlog::option("religion", "", &d.religions[r].base.type_, v, dlog::Rate::ONE, "");
        if best.map_or(true, |(_, b)| v > b) {
            best = Some((r, v));
        }
    }
    if let Some((r, _)) = best {
        if current != Some(r) && g.player_can_convert(p, Some(r)) {
            g.player_convert(p, Some(r));
            dlog::pick(g, p, "religion", "", &d.religions[r].base.type_, "converted");
        } else {
            match current {
                Some(r) => dlog::pick(g, p, "religion", "", &d.religions[r].base.type_, "kept"),
                None => dlog::close("religion", "", "cannot convert"),
            }
        }
    }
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
    // Gold a civilization keeps (the Khazad's vault level) does not pay a deficit either.
    let reserve = 20 + 5 * g.players[p].cities.len() as i32 + crate::ext::gold_floor(g, p);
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
            CivicChoice { civic, option: d.civics[civic].civic_option_type.unwrap(), needs, worth }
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
        let info = &g.d.civics[g.d.t::<CivicType>("CIVIC_GUILDS")];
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
}
