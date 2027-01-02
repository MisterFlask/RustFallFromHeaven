//! Governed cities (this game's own rules; docs/GOVERNORS.md; docs/AI.md
//! "Governors"): what a governor builds.
//!
//! **Production.** A governed city's production is the governor's, for the human's cities as
//! for the AI's: the same choice ([`decide`]), reading the city's role. In order: a garrison the
//! city's danger asks for (the city AI's garrison quota, plus the role's defenders,
//! [`garrison_need`]); a building that opens units, by the AI's ladder's rules: a clearly better
//! defender or attacker, our casters, at war our siege engines ([`unit_building`]); the best
//! building by the city AI's value per turn of production, weighted by the role's flavors against
//! the building's; a missionary for a role that weighs religion while its religion misses our
//! cities; then the process the role prefers. Wonders, palaces, rituals, settlers and workers are
//! the player's empire orders, not the governor's choice (the AI's workers in its governed cities
//! come from [`turn`]'s empire orders: the ladder's worker steps, `production::decide`). The player's empire orders
//! (docs/GOVERNORS.md; the AI's include the units its main army lacks, `armies::turn`) go ahead
//! of the governor's choice, which resumes after them (the rules do not ask the governor while
//! they lead the queue).
//!
//! [`plan`] is the governor's next buildings in the order it would build them.
//!
//! **The AI's governed empire** ([`turn`], once a turn): its priorities (the war roles while a
//! civilization at war threatens its cities, else the roles of its leader's flavors), and its
//! empire orders: in its capital and its three most productive other governed cities, the AI's
//! own production ladder (`production::decide`) is asked, and what it picks becomes an empire
//! order when the governor would not build it (settlers, wonders, rituals, heroes, field units,
//! ships...); the ladder's fillers wait for the governor's next choice, and there an ordinary
//! building the ladder names gives way to a wonder it ranks nearly as high. In a governed city the
//! ladder stops at a step the governor owns only where the governor will do it: it counts the
//! governor's garrison quota, and passes over its steps that ask for one particular ordinary
//! building (the governor builds what opens units itself). A city whose garrison is missing or
//! overwhelmed drops its empire orders for the governor's defender.
//!
//! **Who runs the AI's cities** ([`choose_governance`], [`wants_governors`]): every city goes to a
//! governor unless its government is Despotism or God King, and under those two every city is
//! run by hand, through the rules call a human uses (`Game::player_set_city_governed`).

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::decision_log as dlog;
use crate::production::{self as prod, Choice, Role};
use crate::production_alloc::{self as alloc, Writer};
use crate::Ai;

/// What a governed city builds now, and why: the garrison its quota asks for ([`garrison_need`];
/// also a second defender, or more defenders while the garrison is missing or the threat
/// overwhelms it, `oracle::garrison_endangered`), a probe's
/// choice, the building that opens units ([`unit_building`]), what one faith asks for
/// ([`crate::one_faith::production`]), its best ranked building
/// ([`ranked_buildings`]), a missionary, a process.
pub fn decide(g: &Game, c: CityId) -> Option<(Choice, &'static str)> {
    dlog::production_starts();
    let d = g.d;
    let city = &g.cities[c];
    let p = city.owner;
    let plot = g.city_plot(c);
    let profile = g.city_role(c).map(|k| &d.city_roles[k]);
    let weight = |name: &str| match (profile, d.ty::<FlavorType>(name)) {
        (Some(pr), Some(f)) => pr.flavor_value[f],
        _ => 0,
    };
    let (defenders, defense, soldiers) = prod::garrison(g, p, plot);
    let threat = prod::local_threat(g, p, plot, 3);
    let held = crate::oracle::garrison_holds(g, p, plot, threat, defense);

    // 1. The garrison the city's danger asks for: a defender while the garrison is missing or
    // overwhelmed (`oracle::garrison_endangered`), with no cap on the soldiers (the directly ruled
    // city's ladder stops at its quota plus 2; docs/AI_LOG.md, "The governor's yield to defense"),
    // and up to its quota.
    let needed = garrison_need(g, c, threat, held);
    let endangered = crate::oracle::garrison_endangered(defenders, defense, soldiers, threat);
    let second = prod::second_defender_wanted(g, p, c, plot, defenders, threat, defense) && !crate::ext::skips_second_defender(g, p);
    if endangered || defenders < needed || second {
        if let Some(u) = prod::best_unit(g, c, Role::Defense) {
            // The guards' upgrade before the soldier where the forecasts say it holds better
            // (`fortify.rs`).
            if let Some(f) = crate::ext::defence_demand(g, c, Some(u)) {
                return Some((Choice::Construct(f.building), "governor_fortify"));
            }
            return Some((Choice::Train(u, UnitAIType::UNITAI_CITY_DEFENSE), "governor_garrison"));
        }
    }
    // The garrison ordered from outside, or that of a city that decides a war (grand_plan.rs).
    if crate::grand_plan::garrison_short(g, c) {
        if let Some(u) = prod::best_unit(g, c, Role::Defense) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_CITY_DEFENSE), "ordered_garrison"));
        }
    }
    // The guards' upgrade against the stacks in sight, the garrison in place (`fortify.rs`).
    if let Some(f) = crate::ext::defence_demand(g, c, None) {
        return Some((Choice::Construct(f.building), "governor_fortify"));
    }

    // A probe's army and buildings (probes.rs).
    if let Some((choice, why)) = crate::ext::military_build(g, c, threat, |_| true) {
        return Some((choice, why));
    }

    // 2. A building that opens units (`unit_building`).
    if let Some(b) = unit_building(g, c, threat, defense) {
        return Some((Choice::Construct(b), "governor_unit_building"));
    }

    // One faith, for an AI (Theocracy): a Temple, missionaries, and a priest for the inquisitions.
    if !g.players[p].human && threat * 2 <= defense {
        if let Some(choice) = crate::one_faith::production(g, c) {
            return Some(choice);
        }
    }

    // 3. The best building for the role (an ambitious governor: the costliest it may build).
    if let Some(&(b, _)) = ranked_buildings(g, c, threat).first() {
        return Some((Choice::Construct(b), "governor_building"));
    }

    // 4. A zealot spreads the state religion to our cities without it.
    if weight("FLAVOR_RELIGION") >= 3 {
        if let Some(r) = g.player_get_state_religion(p) {
            if prod::missionaries_of(g, p, r) == 0 && !prod::cities_to_convert(g, c, r).is_empty() {
                if let Some(u) = prod::best_missionary(g, c, r) {
                    return Some((Choice::Train(u, UnitAIType::UNITAI_MISSIONARY), "governor_missionary"));
                }
            }
        }
    }

    // 5. The process the profile prefers: research, gold or culture; on a tie of research and gold
    // what the empire needs.
    let needed = crate::finance::process_commerce(g, c);
    let (w_r, w_g, w_c) = (2 + weight("FLAVOR_SCIENCE"), 2 + weight("FLAVOR_GOLD"), 1 + weight("FLAVOR_CULTURE"));
    let mut best_process: Option<(ProcessType, (i32, bool))> = None;
    for pr in d.processes.keys() {
        if !g.city_can_maintain(c, pr, false) {
            continue;
        }
        let m = &d.processes[pr].production_to_commerce_modifier;
        let v = m[CommerceType::COMMERCE_RESEARCH.idx()] * w_r + m[CommerceType::COMMERCE_GOLD.idx()] * w_g + m[CommerceType::COMMERCE_CULTURE.idx()] * w_c;
        let v = (v, m[needed.idx()] > 0);
        if best_process.map_or(true, |(_, s)| v > s) {
            best_process = Some((pr, v));
        }
    }
    best_process.map(|(pr, _)| (Choice::Maintain(pr), "governor_process"))
}

/// The garrison governed city `c` keeps (`threat` the threat around it, `held` whether its
/// garrison holds it, `oracle::garrison_holds`): one defender, one more while a threat the
/// garrison does not hold is in sight, the rival civilizations' (`defense::rival_defenders`), the
/// role's defenders, one more near a barbarian lair or near barbarians the garrison does not hold;
/// at most one when the empire cannot afford another unit and nothing threatens the city (unless a
/// probe keeps its garrison); then a probe's garrison (`ext::garrison_quota`), and whatever it is,
/// for an AI the extra defenders of a lifeboat, the Endless Winter's city and a victory city
/// (`victory::guard`, `ending::guard`), as in a city run by hand. The AI's ladder
/// uses this quota for its governed cities, so that it asks for a defender only when the governor
/// trains one.
pub(crate) fn garrison_need(g: &Game, c: CityId, threat: i32, held: bool) -> i32 {
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let role_defenders = g.city_role(c).map_or(0, |k| g.d.city_roles[k].defenders);
    let mut needed = 1 + i32::from(threat > 0 && !held) + crate::defense::rival_defenders(g, c) + role_defenders;
    if prod::barbarian_lair_near(g, p, plot, 3) || !held && prod::barbarians_near(g, p, plot, 3) {
        needed += 1;
    }
    if !crate::economy::can_afford_defender(g, p, prod::civ_enemies_at_war(g, p)) && threat == 0 && !crate::ext::keeps_garrison(g, p) {
        needed = needed.min(1);
    }
    // A probe's garrison (probes.rs).
    let needed = crate::ext::garrison_quota(g, p, needed, true);
    if g.players[p].human {
        return needed;
    }
    needed + crate::victory::guard(g, c) + crate::ending::guard(g, c)
}

/// The building governed city `c` builds ahead of its ranked buildings because it opens units
/// (`threat` the threat around it, `defense` its garrison's defense), by the AI's ladder's own
/// rules, the first of: the building that opens a clearly better defender or attacker
/// (`production::enabler_building`), while the threat is at most half the defense and the city
/// has at least 2 population; the building that trains our casters (`casters::caster_building`),
/// for an AI while it wants a caster (`casters::wants_guild`); at war with a civilization or
/// preparing one, the building that trains our siege engines (`campaign::siege_building`). A
/// candidate counts only if the governor may build it as it may its ranked buildings (an ordinary
/// building, within 50 turns); one that fails gives way to the next.
fn unit_building(g: &Game, c: CityId, threat: i32, defense: i32) -> Option<BuildingType> {
    let p = g.cities[c].owner;
    let ok = |b: &BuildingType| {
        let b = *b;
        prod::building_allowed(g, c, b)
            && g.city_can_construct(c, b, false, false, false)
            && !g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i())
            && g.city_production_turns_left_building(c, b, 0) <= 50
    };
    if threat * 2 <= defense && g.cities[c].population >= 2 {
        if let Some(b) = prod::enabler_building(g, c, threat).filter(ok) {
            return Some(b);
        }
    }
    if crate::casters::wants_guild(g, p) {
        if let Some(b) = crate::casters::caster_building(g, c).filter(ok) {
            return Some(b);
        }
    }
    if crate::campaign::candidates_war(g, p) {
        if let Some(b) = crate::campaign::siege_building(g, c).filter(ok) {
            return Some(b);
        }
    }
    None
}

/// The buildings city `c`'s governor may choose by their value, best first by its score (ties: the
/// first building type): the city AI's value (`building_value`) per turn of production, up to half
/// again for a building all of whose flavor its role weighs 5. Not a wonder or a palace (the
/// player's empire orders), nothing of no value, nothing taking more than 50 turns. A building
/// whose only worth is the units it opens has no value here; [`unit_building`] chooses those.
fn ranked_buildings(g: &Game, c: CityId, threat: i32) -> Vec<(BuildingType, i64)> {
    let d = g.d;
    let profile = g.city_role(c).map(|k| &d.city_roles[k]);
    let flavors: Vec<FlavorType> = (0..d.reg.count::<FlavorType>()).map(FlavorType::from_usize).collect();
    let mut out: Vec<(BuildingType, i64)> = Vec::new();
    dlog::begin(g, g.cities[c].owner, "building", "");
    dlog::nothing("building", "", 0);
    for b in d.buildings.keys() {
        if !prod::building_allowed(g, c, b) || !g.city_can_construct(c, b, false, false, false) {
            continue;
        }
        // Wonders and palaces are the player's empire orders (docs/GOVERNORS.md), not the
        // governor's choice.
        if g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i()) {
            continue;
        }
        let name = d.buildings[b].base.type_.as_str();
        dlog::open("building");
        let value = prod::building_value(g, c, b, threat);
        if value <= 0 {
            // (The log's rate alone asks for the turns here: a term taken out may make it positive.)
            let turns = if dlog::on() { g.city_production_turns_left_building(c, b, 0).max(1) } else { 1 };
            dlog::option("building", "", name, value, dlog::Rate::per(100, turns + 3), "");
            continue;
        }
        let turns = g.city_production_turns_left_building(c, b, 0).max(1);
        if turns > 50 {
            dlog::option("building", "", name, value, dlog::Rate::per(100, turns + 3), "takes too long");
            continue;
        }
        // The role's lean: up to half again for a building all of whose flavor it weighs 5.
        let bf = &d.buildings[b].flavor_value;
        let total: i32 = flavors.iter().map(|&f| bf[f].max(0)).sum();
        let lean = match profile {
            Some(pr) if total > 0 => 10 * flavors.iter().map(|&f| pr.flavor_value[f] * bf[f].max(0)).sum::<i32>() / total,
            _ => 0,
        };
        let score = value as i64 * (100 + lean as i64) / (turns as i64 + 3);
        // (The role's lean is a term, so that the rate is the same for every value.)
        let leaning = i64::from(value) * i64::from(lean) / 100;
        dlog::term("building", "role_lean", leaning);
        dlog::option("building", "", name, i64::from(value) + leaning, dlog::Rate::per(100, turns + 3), "");
        out.push((b, score));
    }
    out.sort_by_key(|&(b, score)| (std::cmp::Reverse(score), b));
    out
}

/// The next `n` buildings city `c`'s governor means to build, in the order [`decide`] would pick
/// them (the client shows them as the governor's plan; docs/GOVERNORS.md): the building that opens
/// units ([`unit_building`]) when there is one, then its ranked buildings ([`ranked_buildings`])
/// without repeating it, without simulating what each one built would change.
pub fn plan(g: &Game, c: CityId, n: usize) -> Vec<BuildingType> {
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let threat = prod::local_threat(g, p, plot, 3);
    let defense = prod::garrison(g, p, plot).1;
    let first = unit_building(g, c, threat, defense);
    first.into_iter().chain(ranked_buildings(g, c, threat).into_iter().map(|(b, _)| b).filter(|&b| Some(b) != first)).take(n).collect()
}

// -------------------------------------------------------------------------------------------
// The AI's governed empire: priorities and empire orders
// -------------------------------------------------------------------------------------------

/// How many cities the AI places its empire orders in: its capital and its most productive
/// governed cities (the directly ruled set before governors v2).
const EMPIRE_CITIES: usize = 4;

/// The AI's governed empire, once a turn (before the armies' turn, so that the attackers it
/// orders go to the main army the same turn): its priorities ([`set_priorities`]); an empire
/// order in a city whose garrison is missing or overwhelmed gives way to the governor's defender
/// ([`yield_to_defense`]); and the empire orders of its own production choice in its capital and
/// most productive governed cities ([`place_empire_orders`]).
pub fn turn(ai: &Ai, g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) || g.players[p].human || g.player_is_crusade_host(p) {
        return;
    }
    set_priorities(g, p);
    for c in g.players[p].cities.clone() {
        if g.cities.contains(c) && g.city_is_governed(c) {
            yield_to_defense(ai, g, c);
        }
    }
    place_empire_orders(ai, g, p);
}

/// Whether an AI runs its cities by hand under government `civic` (Despotism, God King).
pub fn hand_run(d: &GameData, civic: CivicType) -> bool {
    matches!(d.civics[civic].base.type_.as_str(), "CIVIC_DESPOTISM" | "CIVIC_GOD_KING")
}

/// Whether AI player `p` wants its cities governed: unless its government civic is Despotism or
/// God King. This is what the rules made every player do until 2026-11-21 (the civics' old
/// `direct_rule`), so the AI governs exactly where it did. Measured 2026-12-28 (docs/AI_LOG.md, "A
/// vassal is one plan among several"): by hand is ahead at turn 100 at Quick, level at 150.
pub fn wants_governors(g: &Game, p: PlayerId) -> bool {
    let d = g.d;
    !g.player_is_barbarian(p) && !g.players[p].civics.iter().flatten().any(|&c| hand_run(d, c))
}

/// AI player `p` hands every city to a governor, or takes every city back, as
/// [`wants_governors`] says (outposts have no governor). The rules call it after `p`'s civics
/// change and in its turn processing, before its cities produce.
pub fn choose_governance(g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) {
        return;
    }
    let want = wants_governors(g, p);
    for c in g.players[p].cities.clone() {
        if g.cities.contains(c) && !g.cities[c].outpost && g.city_is_governed(c) != want {
            let _ = alloc::set_governed(g, Writer::Governance, p, c, want);
        }
    }
}

/// The cities `p` places empire orders in: its capital (if governed) and its most productive other
/// governed cities, [`EMPIRE_CITIES`] in all (ties: the older city). Not a city with a ritual under way:
/// nothing goes in front of that, so the next city takes its place.
pub(crate) fn empire_cities(g: &Game, p: PlayerId) -> Vec<CityId> {
    let ok = |c: CityId| g.cities.contains(c) && g.cities[c].owner == p && g.city_is_governed(c) && g.city_head_ritual(c).is_none();
    let capital = g.players[p].capital_city.filter(|&c| ok(c));
    let mut rest: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| ok(c) && Some(c) != capital).collect();
    rest.sort_by_key(|&c| (std::cmp::Reverse(g.city_yield_rate(c, YieldType::YIELD_PRODUCTION)), c));
    capital.into_iter().chain(rest).take(crate::ext::empire_cities(g, p, EMPIRE_CITIES)).collect()
}

/// In each of [`empire_cities`] with no empire order queued, the AI's own production choice (the
/// directly ruled city's ladder, `production::decide`) becomes an empire order when it is one
/// ([`empire_order`]): a settler, a worker, a work boat, a wonder, a ritual, a hero, a field unit,
/// a ship... Whatever the
/// governor does itself (the garrison, an ordinary building, a process) is left to it. Beside them,
/// what only another city can make: a Work Boat in any port, the first worker of a landmass with none
/// of those cities, a religion's hero in a city with the
/// religion (or its holy city), the civilization's own army unit in the city with its building (the
/// Grigori Medic, `civs::wanted_army_unit`), a caster for the corps in the city with the Mage Guild
/// ([`other_city`]), and last, so that it does not hold up those units, a wonder ([`other_wonder`]).
fn place_empire_orders(ai: &Ai, g: &mut Game, p: PlayerId) {
    let asked = empire_cities(g, p);
    for &c in &asked {
        // (Nothing ahead of the defender of a city in danger: `defender_first`.)
        if g.cities[c].order_queue.iter().any(|o| o.empire) || defender_first(g, c) {
            continue;
        }
        if let Some((choice, why)) = prod::decide(ai, g, c) {
            if FILLERS.contains(&why) && !at_choice_point(g, c) {
                crate::trace!(g, p, "governors: {} keeps its governor's build ({why} waits for its next choice)", g.d.text.name(&g.cities[c].name));
                continue;
            }
            if let Choice::Construct(b) = choice {
                if empire_order(g, choice).is_none() && at_choice_point(g, c) {
                    if let Some(w) = wonder_beside(g, c, Some(b), |_| true) {
                        place(g, c, Choice::Construct(w), "wonder_beside", Writer::Governor);
                        continue;
                    }
                }
            }
            place(g, c, choice, why, Writer::Governor);
        }
    }
    // Any safe governed coastal city (not only the top 4 production cities) can train Work Boats
    // for unimproved sea resources reachable on its water body.
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || !g.city_is_governed(c) || g.cities[c].order_queue.iter().any(|o| o.empire) || g.city_head_ritual(c).is_some() {
            continue;
        }
        let plot = g.city_plot(c);
        let (_, defense, _) = prod::garrison(g, p, plot);
        if prod::local_threat(g, p, plot, 3) * 2 > defense || defender_first(g, c) {
            continue;
        }
        if prod::work_boat_wanted(g, c) {
            dlog::production_starts();
            if let Some(u) = prod::best_unit(g, c, Role::SeaWorker) {
                place(g, c, Choice::Train(u, UnitAIType::UNITAI_WORKER_SEA), "work_boat", Writer::Governor);
            }
        }
    }
    // The first worker of a landmass where the ladder was asked in no city: no worker crosses the sea
    // (`production::Land`). In its most productive safe city of size 2 or more.
    let lands = if prod::has_worker_builds(g, p) { prod::Land::all(g, p) } else { Vec::new() };
    if lands.len() > 1 {
        for land in &lands {
            if asked.iter().any(|&c| land.holds(g, g.city_plot(c))) || prod::count_workers(g, p, land) > 0 || prod::unimproved_worked_plots(g, p, land) == 0 {
                continue;
            }
            let safe = |c: CityId| {
                let plot = g.city_plot(c);
                prod::local_threat(g, p, plot, 3) * 2 <= prod::garrison(g, p, plot).1 && !defender_first(g, c)
            };
            let city = g.players[p]
                .cities
                .iter()
                .copied()
                .filter(|&c| g.city_is_governed(c) && g.cities[c].population >= 2 && land.holds(g, g.city_plot(c)))
                .filter(|&c| !g.cities[c].order_queue.iter().any(|o| o.empire) && g.city_head_ritual(c).is_none() && safe(c))
                .max_by_key(|&c| (g.city_yield_rate(c, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(c)));
            let Some(c) = city else { continue };
            dlog::production_starts();
            if let Some(u) = prod::best_unit(g, c, Role::Worker) {
                place(g, c, Choice::Train(u, UnitAIType::UNITAI_WORKER), "first_worker", Writer::Governor);
            }
        }
    }
    // The hero of a religion, which only a city with the religion can train (the Gibbon, Mardero),
    // or only its holy city (the Meshabber of Dis, the Mithril Golem), where the ladder was asked in
    // no such city, or only in one it finds too slow for a hero (a capital with a faster city of the
    // religion outside the four).
    let d = g.d;
    for u in d.units.keys() {
        let info = &d.units[u];
        if info.holy_city.is_none() && info.prereq_religion.is_none() || !prod::is_hero(d, info) || !g.player_can_train(p, u, false, false, false) {
            continue;
        }
        let trains = |g: &Game, c: CityId| g.city_offers_unit(c, u) && g.city_can_train(c, u, false, false, false, false);
        if asked.iter().any(|&o| trains(g, o) && prod::top_production_city(g, o, |x| trains(g, x))) {
            continue;
        }
        let Some(c) = other_city(g, p, &asked, |c| trains(g, c)) else { continue };
        dlog::production_starts();
        // (This hero alone: one without a religion that the city could train too is the ladder's.)
        if prod::best_unit_where(g, c, Role::Hero, |x| x == u).is_some() && g.city_production_turns_left_unit(c, u, 0) <= CITY_HERO_TURNS {
            place(g, c, Choice::Train(u, UnitAIType::UNITAI_HERO), "hero", Writer::Governor);
        }
    }
    // The civilization's own army unit, where the building it needs stands in another city only.
    if let Some(u) = crate::civs::wanted_army_unit(g, p) {
        let trains = |g: &Game, c: CityId| g.city_can_train(c, u, false, false, false, false);
        if !asked.iter().any(|&o| trains(g, o)) {
            if let Some(c) = other_city(g, p, &asked, |c| trains(g, c)) {
                dlog::production_starts();
                place(g, c, Choice::Train(u, UnitAIType::UNITAI_ATTACK), "civ_mechanics", Writer::Governor);
            }
        }
    }
    if let Some((c, choice)) = other_caster(g, p, &asked) {
        place(g, c, choice, "caster_corps", Writer::Governor);
    }
    if let Some((c, w)) = other_wonder(g, p, &asked) {
        place(g, c, Choice::Construct(w), "wonder_beside", Writer::Governor);
    }
}

/// A caster for the corps (`casters::production`) and the city that trains it, where none of `asked`
/// (the cities the ladder was asked in) can: the empire's only Mage Guild stands in another, which
/// also keeps those four from building their own (`casters::caster_building`).
fn other_caster(g: &Game, p: PlayerId, asked: &[CityId]) -> Option<(CityId, Choice)> {
    let at_war = prod::war_footing(g, p);
    if !crate::economy::can_afford_unit(g, p, true, at_war) || prod::financial_trouble(g, p) {
        return None;
    }
    let caster = |c: CityId| prod::best_unit(g, c, Role::Mage).is_some_and(|u| crate::mana::is_arcane(g.d, u));
    if asked.iter().any(|&o| caster(o)) {
        return None;
    }
    let c = other_city(g, p, asked, caster)?;
    dlog::production_starts();
    let choice = crate::casters::production(g, c, at_war, prod::field_army(g, p))?;
    matches!(choice, Choice::Train(..)).then_some((c, choice))
}

/// A wonder none of `asked` (the cities the ladder was asked in) can build now, and the governed city
/// outside them that builds it: the most productive that may take an order ([`takes_order`]) and for
/// which such a wonder scores nearly as much as its best ordinary building ([`wonder_beside`]). The
/// Great Lighthouse for the only port with a Lighthouse, the Catacomb Libralus where the Mage Guild is.
fn other_wonder(g: &Game, p: PlayerId, asked: &[CityId]) -> Option<(CityId, BuildingType)> {
    let d = g.d;
    let builds = |c: CityId, b: BuildingType| g.city_can_construct(c, b, false, false, false);
    let only_others = |b: BuildingType| !asked.iter().any(|&o| builds(o, b));
    let wonder = |b: BuildingType| !d.buildings[b].capital && g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i());
    let mut others: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| !asked.contains(&c) && g.city_is_governed(c)).collect();
    others.sort_by_key(|&c| (std::cmp::Reverse(g.city_yield_rate(c, YieldType::YIELD_PRODUCTION)), c));
    others.into_iter().find_map(|c| {
        // (Asked first: ranking a city's buildings is dear.)
        if !d.buildings.keys().any(|b| wonder(b) && builds(c, b) && only_others(b)) || !takes_order(g, c) {
            return None;
        }
        dlog::production_starts();
        let best = ranked_buildings(g, c, prod::local_threat(g, p, g.city_plot(c), 3)).first().map(|&(b, _)| b);
        wonder_beside(g, c, best, &only_others).map(|w| (c, w))
    })
}

/// Whether governed city `c`, one the ladder is not asked in, may take an empire order now: none
/// queued, no ritual under way, its governor at its next choice ([`at_choice_point`]), and safe (the
/// threat around it at most half its defense, no defender due first).
fn takes_order(g: &Game, c: CityId) -> bool {
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    !g.cities[c].order_queue.iter().any(|o| o.empire)
        && g.city_head_ritual(c).is_none()
        && at_choice_point(g, c)
        && prod::local_threat(g, p, plot, 3) * 2 <= prod::garrison(g, p, plot).1
        && !defender_first(g, c)
}

/// The most productive governed city of `p` outside `asked` (the cities the ladder was asked in) that
/// `can` train the unit wanted, and may take the order now ([`takes_order`]). Ties: the older city.
fn other_city(g: &Game, p: PlayerId, asked: &[CityId], can: impl Fn(CityId) -> bool) -> Option<CityId> {
    g.players[p]
        .cities
        .iter()
        .copied()
        .filter(|&c| !asked.contains(&c) && g.city_is_governed(c) && can(c) && takes_order(g, c))
        .max_by_key(|&c| (g.city_yield_rate(c, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(c)))
}

/// The most turns a city the ladder does not ask spends on a religion's hero, whose order goes ahead
/// of all its governor builds. Ad hoc.
const CITY_HERO_TURNS: i32 = 60;

/// When the AI's ladder names an ordinary building `best` for governed city `c` at its governor's
/// choice point ([`at_choice_point`]; for [`other_wonder`] the governor's best, if it has one): the
/// wonder (world, team or national; a palace only in the capital that lost its own) of those `keep` accepts that it would rank
/// nearest, if it scores at least three quarters as much by the ladder's measure (value per
/// turn of production, its filters: 50 turns at most, a slow world wonder only in a city among the
/// quickest to finish it), and the city is safe (threat at most half its defense). A directly
/// ruled city builds `best` and turns to the wonder at its next choice; in a governed city the
/// governor builds the ordinary buildings in its own order, so the ladder could keep naming `best`
/// for many turns and the wonder would never come (measured: 8 seeds, 300 turns, Heroic and
/// National Epics built 10 and 8 times without this, 24 and 24 in the base; with a bar of half and
/// at any turn, 38 and 42, the world wonders half again the base's and population 9% under it).
fn wonder_beside(g: &Game, c: CityId, best: Option<BuildingType>, keep: impl Fn(BuildingType) -> bool) -> Option<BuildingType> {
    let d = g.d;
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let threat = prod::local_threat(g, p, plot, 3);
    if threat * 2 > prod::garrison(g, p, plot).1 {
        return None;
    }
    let score = |b: BuildingType| {
        let turns = g.city_production_turns_left_building(c, b, 0).max(1);
        (turns, prod::building_value(g, c, b, threat) * 100 / (turns + 3))
    };
    let bar = best.map_or(0, |b| score(b).1 * 3 / 4);
    let quick = 2 * g.players[p].cities.len() as i32 + 1;
    let mut found: Option<(BuildingType, i32)> = None;
    for b in d.buildings.keys() {
        if !prod::building_allowed(g, c, b) || !g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i()) || !g.city_can_construct(c, b, false, false, false) || !keep(b) {
            continue;
        }
        let (turns, s) = score(b);
        if turns > 50 || s <= 0 || s < bar {
            continue;
        }
        if turns > quick && prod::is_world_wonder(d, b) && !prod::top_wonder_city(g, c, b) {
            continue;
        }
        if found.map_or(true, |(_, f)| s > f) {
            found = Some((b, s));
        }
    }
    found.map(|(b, _)| b)
}

/// The ladder's steps that fill a city's production between its buildings (the peacetime
/// interleave of army and buildings, the army to its target, the elite sink): the ladder takes
/// them where a city chooses its next build, so they become empire orders only there
/// ([`at_choice_point`]). Asked every turn instead, the interleave would put an attacker ahead of
/// the governor's building every third turn (measured: 8 seeds, 300 turns, 62% of the empire
/// orders were `army_interleave` and the world wonders fell by a quarter against the base).
const FILLERS: [&str; 4] = ["army_interleave", "army", "attacker", "elite"];

/// Whether governed city `c` is where a directly ruled city would choose its next build: its
/// governor's own order (behind the empire orders) is none, a process, or one not
/// yet started (no production in it: chosen at the end of the last turn). Not a ritual, started or
/// not: nothing goes ahead of one (`world_rituals::locked`).
fn at_choice_point(g: &Game, c: CityId) -> bool {
    let city = &g.cities[c];
    match prod::own_order(g, c) {
        None => true,
        Some(o) => match o.order_type {
            OrderType::ORDER_CONSTRUCT => city.building_production[BuildingType::from_usize(o.data1 as usize)] == 0,
            OrderType::ORDER_TRAIN => city.unit_production[UnitType::from_usize(o.data1 as usize)] == 0,
            OrderType::ORDER_CREATE => false,
            _ => true,
        },
    }
}

/// The production choice `choice` (made for `why`) becomes an empire order in governed city `c`
/// if it is one ([`empire_order`]; a unit keeps its unit AI and stands in the city when trained),
/// written by `w`. Whether it was placed.
pub(crate) fn place(g: &mut Game, c: CityId, choice: Choice, why: &'static str, w: Writer) -> bool {
    let p = g.cities[c].owner;
    let Some((order, data1, data2)) = empire_order(g, choice) else {
        crate::trace!(g, p, "governors: {} leaves {} to its governor ({why})", g.d.text.name(&g.cities[c].name), prod::choice_name(g, choice));
        return false;
    };
    match alloc::push_empire(g, w, p, c, order, data1, data2) {
        Ok(()) => {
            crate::trace!(g, p, "governors: empire order in {}: {} ({why})", g.d.text.name(&g.cities[c].name), prod::choice_name(g, choice));
            g.tel_decision(p, "empire_order", prod::type_name(g, choice), why, 0, String::new);
            dlog::production(g, p, c, choice, why);
            true
        }
        Err(e) => {
            crate::trace!(g, p, "governors: no empire order in {} for {}: {e}", g.d.text.name(&g.cities[c].name), prod::choice_name(g, choice));
            false
        }
    }
}

/// The empire order (order type, data1, data2) a production choice makes, if it is one the
/// governor does not do itself: any unit but a city defender (the governor's garrison), with its
/// unit AI; a wonder or a palace; a project. `None` for a city defender, an ordinary building, a
/// process.
pub(crate) fn empire_order(g: &Game, choice: Choice) -> Option<(OrderType, i32, i32)> {
    let (order, data1, data2) = match choice {
        Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE) | Choice::Maintain(_) => return None,
        Choice::Train(u, unit_ai) => (OrderType::ORDER_TRAIN, u.i(), unit_ai.i()),
        Choice::Construct(b) => (OrderType::ORDER_CONSTRUCT, b.i(), -1),
        Choice::Create(pr) => (OrderType::ORDER_CREATE, pr.i(), -1),
    };
    g.order_may_be_empire(order, data1).then_some((order, data1, data2))
}

/// Governed city `c` without a defender, or whose garrison the threat around it overwhelms (the
/// condition the ladder's and the governor's garrison rules share, `oracle::garrison_endangered`),
/// whose governor would train a defender ([`defender_first`]): its empire orders are taken off
/// (what was put into them stays with each item) and its governor chooses again, which puts the
/// defender first.
fn yield_to_defense(ai: &Ai, g: &mut Game, c: CityId) {
    if !g.cities[c].order_queue.iter().any(|o| o.empire) {
        return;
    }
    if !defender_first(g, c) {
        return;
    }
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let (defenders, defense, _) = prod::garrison(g, p, plot);
    let threat = prod::local_threat(g, p, plot, 3);
    while let Some(i) = g.cities.contains(c).then(|| g.cities[c].order_queue.iter().position(|o| o.empire)).flatten() {
        let o = &g.cities[c].order_queue[i];
        let what = match o.order_type {
            OrderType::ORDER_TRAIN => g.d.units[UnitType::from_usize(o.data1 as usize)].base.type_.as_str(),
            OrderType::ORDER_CONSTRUCT => g.d.buildings[BuildingType::from_usize(o.data1 as usize)].base.type_.as_str(),
            OrderType::ORDER_CREATE => g.d.projects[ProjectType::from_usize(o.data1 as usize)].base.type_.as_str(),
            _ => "?",
        };
        crate::trace!(g, p, "governors: {} (threat {threat}, defense {defense}, {defenders} defenders): empire order {what} gives way to the garrison", g.d.text.name(&g.cities[c].name));
        if alloc::remove_empire(g, Writer::GovernorYield, p, c, i).is_err() {
            return;
        }
    }
    // (A defender already first behind them, the governor's choice that the emergency switch
    // made this turn, stays: chosen again it would be the same.)
    if !g.cities.contains(c) || prod::own_order(g, c).is_some_and(|o| o.order_type == OrderType::ORDER_TRAIN && o.data2 == UnitAIType::UNITAI_CITY_DEFENSE.i()) {
        return;
    }
    prod::clear_own_orders(g, c, Writer::GovernorYield);
    prod::choose_by(ai, g, c, Writer::GovernorYield);
}

/// Whether governed city `c`'s garrison is missing or overwhelmed (`oracle::garrison_endangered`,
/// the threat within 3 plots) and its governor's choice ([`decide`]) is a city defender: the city
/// trains that defender before any empire order ([`yield_to_defense`], [`place_empire_orders`]).
pub(crate) fn defender_first(g: &Game, c: CityId) -> bool {
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let (defenders, defense, soldiers) = prod::garrison(g, p, plot);
    let threat = prod::local_threat(g, p, plot, 3);
    crate::oracle::garrison_endangered(defenders, defense, soldiers, threat) && matches!(decide(g, c), Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), _)) | Some((Choice::Construct(_), "governor_fortify")))
}

/// The AI's empire priorities (at most `GOVERNOR_MAX_PRIORITIES`), set when they change
/// ([`wanted_priorities`]). The AI does not override its cities' proposed roles.
pub(crate) fn set_priorities(g: &mut Game, p: PlayerId) {
    let wanted = wanted_priorities(g, p);
    if g.players[p].governor_priorities != wanted {
        let names: Vec<&str> = wanted.iter().map(|&r| g.d.city_roles[r].base.type_.as_str()).collect();
        crate::trace!(g, p, "governors: priorities [{}]", names.join(", "));
        let _ = g.player_set_governor_priorities(p, wanted);
    }
}

/// The priorities `p` wants now: at war with a civilization whose units threaten one of our
/// cities (the capital, a border city or one they reached), the garrison and production roles,
/// kept for as long as a war with a civilization lasts; otherwise the roles whose flavors match
/// the leader's strongest flavors (the sum over flavors of the role's weight times the leader's;
/// ties: the first role; none that matches nothing).
pub(crate) fn wanted_priorities(g: &Game, p: PlayerId) -> Vec<CityRoleType> {
    let d = g.d;
    let max = d.defines.governor_max_priorities.max(0) as usize;
    let war_roles: Vec<CityRoleType> = ["ROLE_GARRISON", "ROLE_PRODUCTION"].iter().filter_map(|n| d.ty::<CityRoleType>(n)).take(max).collect();
    let at_war = prod::civ_enemies_at_war(g, p);
    if at_war && !war_roles.is_empty() && (g.players[p].governor_priorities == war_roles || g.players[p].cities.iter().any(|&c| civ_threat(g, p, c))) {
        return war_roles;
    }
    let Some(leader) = g.players[p].personality_type.map(|l| &d.leader_heads[l]) else { return Vec::new() };
    let mut scored: Vec<(i32, CityRoleType)> = d
        .city_roles
        .keys()
        .map(|r| (d.city_roles[r].flavor_value.iter().zip(leader.flavor_value.iter()).map(|(&a, &b)| a * b).sum::<i32>(), r))
        .filter(|&(s, _)| s > 0)
        .collect();
    scored.sort_by_key(|&(s, r)| (std::cmp::Reverse(s), r));
    scored.into_iter().take(max).map(|(_, r)| r).collect()
}

/// Whether a civilization at war with `p` (not the barbarians) has combat units we know of within
/// 3 plots of our city `c`.
fn civ_threat(g: &Game, p: PlayerId, c: CityId) -> bool {
    let team = g.players[p].team;
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    for dx in -3..=3 {
        for dy in -3..=3 {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            for &u in &g.map.plots[q].units {
                let owner = g.units[u].owner;
                let their = g.players[owner].team;
                if their != team && !g.player_is_barbarian(owner) && g.at_war(team, their) && g.d.units[g.units[u].unit_type].attack_rating() > 0 && crate::view::known_threat(g, p, u) {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const P0: PlayerId = PlayerId(0);
    const P1: PlayerId = PlayerId(1);

    /// The one-landmass game with player 0 under Aristocracy (every city governed) holding cities
    /// at `spots` (the first its capital), each queue empty.
    fn governed(spots: &[(i32, i32)]) -> (Game, Vec<CityId>) {
        governed_with(&[], spots)
    }

    /// [`governed`] with the first players' civilizations given.
    fn governed_with(civs: &[&str], spots: &[(i32, i32)]) -> (Game, Vec<CityId>) {
        let mut g = crate::testkit::one_landmass_game_with(4, civs);
        let cities: Vec<CityId> = spots.iter().map(|&(x, y)| g.player_init_city(P0, x, y, true, true)).collect();
        crate::testkit::remove_guards(&mut g);
        let civic = g.d.t::<CivicType>("CIVIC_ARISTOCRACY");
        let option = g.d.civics[civic].civic_option_type.expect("a civic option");
        g.player_set_civics(P0, option, Some(civic));
        for &c in &cities {
            assert!(g.city_is_governed(c));
            g.city_clear_order_queue(c);
        }
        (g, cities)
    }

    fn warrior(g: &Game) -> UnitType {
        g.d.t::<UnitType>("UNIT_WARRIOR")
    }

    fn defenders(g: &mut Game, c: CityId, n: usize) {
        let w = warrior(g);
        for _ in 0..n {
            g.player_init_unit(P0, w, g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
    }

    /// A governed city holding a lifeboat keeps the lifeboat's extra defenders: its governor trains
    /// them, and they stay in it.
    #[test]
    fn a_governed_lifeboat_keeps_its_extra_defenders() {
        // (A mortal civilization: the demonic ones hold no lifeboats.)
        let (mut g, cities) = governed_with(&["CIVILIZATION_BANNOR"], &[(4, 5), (12, 5)]);
        let (capital, c) = (cities[0], cities[1]);
        g.player_init_city(P1, 16, 7, true, true);
        crate::testkit::remove_guards(&mut g);
        // (Beside what deters the rivals, who want a lifeboat more than another city.)
        let quotas = |g: &Game, c| {
            let rivals = crate::defense::rival_defenders(g, c);
            (garrison_need(g, c, 0, true) - rivals, crate::units::garrison_quota(g, &crate::view::View::new(g, P0), c) - rivals)
        };
        let guards = |g: &Game| crate::victory::guard(g, c) + crate::ending::guard(g, c);
        let legendary = g.culture_threshold(g.d.t::<CultureLevelType>("CULTURELEVEL_LEGENDARY"));
        g.city_set_culture(c, P0, legendary, true, true);
        let (before, had) = ([quotas(&g, capital), quotas(&g, c)], guards(&g));
        g.global_counter = g.global_counter_limit;
        g.doom_end_quietly(ffh_core::deck::doom::DoomState::Failed);
        g.armageddon_do_turn();
        assert!(g.armageddon_began() && g.city_is_lifeboat(c));
        let more = guards(&g) - had;
        assert!(more > 0);
        assert_eq!(quotas(&g, c), (before[1].0 + more, before[1].1 + more));
        assert_eq!(quotas(&g, capital), before[0], "only the lifeboat");
        let need = garrison_need(&g, c, 0, true) as usize;
        defenders(&mut g, c, need - 1);
        assert_eq!(decide(&g, c).map(|(_, why)| why), Some("governor_garrison"));
        defenders(&mut g, c, 1);
        assert_ne!(decide(&g, c).map(|(_, why)| why), Some("governor_garrison"));
    }

    /// At war with 4 attackers, the governor of the best city outside the four that place empire orders
    /// (whose attackers would go ahead of it) builds the Infirmary the Grigori train their Medics in,
    /// and the Medic is ordered there. A city too small for it gives way to the next, and with none
    /// left outside the best of the four builds it.
    #[test]
    fn a_grigori_governor_builds_the_medics_infirmary() {
        let (mut g, cities) = governed_with(&["CIVILIZATION_GRIGORI"], &[(3, 4), (6, 4), (9, 4), (3, 7), (6, 7), (9, 7)]);
        let d = g.d;
        g.player_init_city(P1, 16, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        let (t0, t1) = (g.players[P0].team, g.players[P1].team);
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_MEDICINE"), true, Some(P0), false, false);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        for (&c, hammers) in cities.iter().zip([60, 50, 40, 30, 20, 10]) {
            g.city_set_population(c, 3);
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, hammers);
        }
        g.players[P0].gold_per_turn = 1000;
        let (best, outside, last) = (cities[0], cities[4], cities[5]);
        let asked = empire_cities(&g, P0);
        assert!(asked.contains(&best) && !asked.contains(&outside) && !asked.contains(&last), "the fixture: {asked:?}");
        defenders(&mut g, outside, 6);
        let inf = d.t::<BuildingType>("BUILDING_INFIRMARY");
        let medic = d.t::<UnitType>("UNIT_GRIGORI_MEDIC");
        let build = Some((Choice::Construct(inf), "governor_unit_building"));
        assert_eq!(crate::civs::unit_facility(&g, outside), None, "no army to heal");
        for _ in 0..4 {
            g.player_init_unit(P0, warrior(&g), g.cities[best].x, g.cities[best].y, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        assert_eq!(decide(&g, outside), build);
        let site = |g: &Game| cities.iter().copied().filter(|&c| crate::civs::unit_facility(g, c) == Some(inf)).collect::<Vec<_>>();
        assert_eq!(site(&g), [outside], "one city builds it");
        g.city_set_population(outside, 1);
        assert_eq!(site(&g), [last]);
        g.city_set_population(last, 1);
        assert_eq!(site(&g), [best]);
        g.city_set_population(outside, 3);
        g.city_set_population(last, 3);

        // The ladder asks for the Medic where one of the four has the Infirmary.
        g.city_set_num_real_building(best, inf, 1);
        assert!(site(&g).is_empty());
        assert_eq!(crate::civs::production(&Ai::new(), &g, best, 0), Some(Choice::Train(medic, UnitAIType::UNITAI_ATTACK)));
        g.city_set_num_real_building(best, inf, 0);

        g.city_set_num_real_building(outside, inf, 1);
        assert!(site(&g).is_empty());
        assert!(asked.iter().all(|&c| !g.city_can_train(c, medic, false, false, false, false)));
        for &c in &cities {
            g.city_clear_order_queue(c);
        }
        turn(&Ai::new(), &mut g, P0);
        assert!(ordered(&g, outside, medic), "{:?}", g.cities[outside].order_queue);
    }

    /// What the governor builds itself is never an empire order: a city defender, an ordinary
    /// building, a process; every other unit (with its unit AI), a wonder and a project are.
    #[test]
    fn empire_orders_are_what_the_governor_does_not_build() {
        let (g, _) = governed(&[(4, 5)]);
        let d = g.d;
        let w = warrior(&g);
        assert_eq!(empire_order(&g, Choice::Train(w, UnitAIType::UNITAI_CITY_DEFENSE)), None);
        assert_eq!(empire_order(&g, Choice::Train(w, UnitAIType::UNITAI_ATTACK)), Some((OrderType::ORDER_TRAIN, w.i(), UnitAIType::UNITAI_ATTACK.i())));
        let ordinary = d.buildings.keys().find(|&b| !g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i())).expect("an ordinary building");
        assert_eq!(empire_order(&g, Choice::Construct(ordinary)), None);
        let wonder = d.buildings.keys().find(|&b| prod::is_world_wonder(d, b)).expect("a world wonder");
        assert_eq!(empire_order(&g, Choice::Construct(wonder)), Some((OrderType::ORDER_CONSTRUCT, wonder.i(), -1)));
        let project = d.projects.keys().next().expect("a project");
        assert_eq!(empire_order(&g, Choice::Create(project)), Some((OrderType::ORDER_CREATE, project.i(), -1)));
        let process = d.processes.keys().next().expect("a process");
        assert_eq!(empire_order(&g, Choice::Maintain(process)), None);
        // A worker is an empire order (docs/EMPIRE.md, 6.1).
        let worker = d.t::<UnitType>("UNIT_WORKER");
        assert_eq!(empire_order(&g, Choice::Train(worker, UnitAIType::UNITAI_WORKER)), Some((OrderType::ORDER_TRAIN, worker.i(), UnitAIType::UNITAI_WORKER.i())));
    }

    /// The governor never trains a worker by itself (docs/EMPIRE.md, 6.1): with every tech known,
    /// garrisoned or not, its choice is never a worker.
    #[test]
    fn the_governor_trains_no_worker() {
        let (mut g, cities) = governed(&[(4, 5), (9, 5), (14, 5)]);
        let team = g.players[P0].team;
        for t in g.d.techs.keys() {
            g.team_set_has_tech(team, t, true, Some(P0), false, false);
        }
        for (i, &c) in cities.iter().enumerate() {
            defenders(&mut g, c, i);
            if let Some((Choice::Train(u, _), _)) = decide(&g, c) {
                assert!(!g.d.units[u].worker, "{}", g.d.units[u].base.type_);
            }
        }
    }

    /// The AI places empire orders in its capital and its three most productive other governed
    /// cities; under Despotism (every city run by hand) in none.
    #[test]
    fn the_capital_and_the_most_productive_cities_place_empire_orders() {
        let (mut g, cities) = governed(&[(3, 4), (3, 7), (7, 4), (7, 7), (11, 4), (11, 7)]);
        let set = empire_cities(&g, P0);
        assert_eq!(set.len(), EMPIRE_CITIES);
        assert_eq!(set[0], cities[0], "the capital first");
        let rate = |c: CityId| g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
        for &c in &cities {
            if !set.contains(&c) {
                assert!(set[1..].iter().all(|&s| rate(s) >= rate(c)), "a less productive city left out");
            }
        }
        // A ritual under way in one of them: the next city takes its place.
        let (team, sorcery) = (g.players[P0].team, g.d.t::<TechType>("TECH_SORCERY"));
        g.team_set_has_tech(team, sorcery, true, Some(P0), false, false);
        let ritual = g.d.projects.keys().find(|&pr| g.city_can_create(set[1], pr, false, false)).expect("a ritual");
        g.city_push_order(set[1], OrderType::ORDER_CREATE, ritual.i(), -1, false, false, false, true);
        g.cities[set[1]].project_production[ritual] = 1;
        let others = empire_cities(&g, P0);
        assert_eq!(others.len(), EMPIRE_CITIES);
        assert!(!others.contains(&set[1]));
        let despotism = g.d.t::<CivicType>("CIVIC_DESPOTISM");
        let option = g.d.civics[despotism].civic_option_type.unwrap();
        g.player_set_civics(P0, option, Some(despotism));
        assert!(empire_cities(&g, P0).is_empty());
    }

    /// The AI hands every city to a governor under Republic (a civic that governs none itself),
    /// a city it founds too, and takes every city back under Despotism and God King.
    #[test]
    fn the_ai_governs_under_republic_and_not_under_despotism() {
        let mut g = crate::testkit::one_landmass_game(4);
        let set = |g: &mut Game, name: &str| {
            let civic = g.d.t::<CivicType>(name);
            let option = g.d.civics[civic].civic_option_type.unwrap();
            g.player_set_civics(P0, option, Some(civic));
        };
        set(&mut g, "CIVIC_DESPOTISM");
        let cities: Vec<CityId> = [(3, 4), (7, 4)].iter().map(|&(x, y)| g.player_init_city(P0, x, y, true, true)).collect();
        assert!(cities.iter().all(|&c| !g.city_is_governed(c)), "Despotism: run by hand");
        set(&mut g, "CIVIC_REPUBLIC");
        assert!(!g.player_civics_govern(P0), "Republic governs no city by itself");
        assert!(cities.iter().all(|&c| g.city_is_governed(c) && g.city_role(c).is_some()), "the AI hands every city over");
        let founded = g.player_init_city(P0, 11, 4, true, true);
        assert!(g.city_is_governed(founded), "a city it founds too");
        set(&mut g, "CIVIC_GOD_KING");
        assert!(g.players[P0].cities.iter().all(|&c| !g.city_is_governed(c)), "God King: every city taken back");
        let founded = g.player_init_city(P0, 15, 4, true, true);
        assert!(!g.city_is_governed(founded));
    }

    /// A field unit the AI's ladder picks is placed as an empire order ahead of the governor's own
    /// order, with its unit AI; an ordinary building is left to the governor.
    #[test]
    fn a_choice_the_governor_would_not_make_becomes_an_empire_order() {
        let (mut g, cities) = governed(&[(4, 5)]);
        let c = cities[0];
        defenders(&mut g, c, 2);
        let ai = crate::Ai::new();
        prod::choose(&ai, &mut g, c);
        let own = g.cities[c].order_queue.len();
        assert!(own > 0 && !g.cities[c].order_queue[0].empire, "the governor's order");
        let w = warrior(&g);
        assert!(place(&mut g, c, Choice::Train(w, UnitAIType::UNITAI_ATTACK), "test", Writer::Governor));
        let q = &g.cities[c].order_queue;
        assert_eq!(q.len(), own + 1);
        assert!(q[0].empire && q[0].order_type == OrderType::ORDER_TRAIN && q[0].data1 == w.i());
        assert_eq!(q[0].data2, UnitAIType::UNITAI_ATTACK.i());
        assert!(!q[1].empire, "the governor's order resumes after it");
        let ordinary = g.d.buildings.keys().find(|&b| !g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i()) && g.city_can_construct(c, b, false, false, false)).expect("a building");
        assert!(!place(&mut g, c, Choice::Construct(ordinary), "test", Writer::Governor));
        assert_eq!(g.cities[c].order_queue.len(), own + 1);
    }

    /// The ladder's fillers wait for the governor's next choice: a city whose governor's build has
    /// not started is at a choice point, one with production in it is not.
    #[test]
    fn fillers_wait_for_the_governors_next_choice() {
        let (mut g, cities) = governed(&[(4, 5)]);
        let c = cities[0];
        assert!(at_choice_point(&g, c), "an empty queue");
        defenders(&mut g, c, 4);
        let ai = crate::Ai::new();
        prod::choose(&ai, &mut g, c);
        let Some(b) = g.city_production_building(c) else { panic!("the governor builds") };
        assert!(at_choice_point(&g, c), "not started");
        g.cities[c].building_production[b] = 5;
        assert!(!at_choice_point(&g, c), "under way");
        // A ritual, begun or not, is no choice point: nothing goes ahead of it.
        g.city_clear_order_queue(c);
        let ritual = g.d.t::<ProjectType>("PROJECT_RITUAL_SANCTUARY");
        g.city_push_order(c, OrderType::ORDER_CREATE, ritual.i(), -1, false, false, false, true);
        assert_eq!(g.cities[c].project_production[ritual], 0);
        assert!(!at_choice_point(&g, c) && !takes_order(&g, c) && empire_cities(&g, P0).is_empty(), "a ritual");
    }

    /// A governed city without a defender drops its empire order, and its governor trains the
    /// garrison; with defenders the empire order stays.
    #[test]
    fn an_undefended_city_drops_its_empire_order_for_the_garrison() {
        let (mut g, cities) = governed(&[(4, 5), (12, 5)]);
        let (bare, held) = (cities[0], cities[1]);
        defenders(&mut g, held, 2);
        let ai = crate::Ai::new();
        let w = warrior(&g);
        for &c in &cities {
            g.city_push_empire_order(P0, c, OrderType::ORDER_TRAIN, w.i(), UnitAIType::UNITAI_ATTACK.i()).unwrap();
            yield_to_defense(&ai, &mut g, c);
        }
        assert!(g.cities[held].order_queue[0].empire, "a held city keeps it");
        let q = &g.cities[bare].order_queue;
        assert!(q.iter().all(|o| !o.empire), "the empire order gone");
        assert!(q[0].order_type == OrderType::ORDER_TRAIN && q[0].data2 == UnitAIType::UNITAI_CITY_DEFENSE.i(), "the governor's defender");
    }

    /// A governed city whose garrison the threat overwhelms trains a defender before any empire
    /// order, however many soldiers it holds: its empire order gives way and no new one goes ahead
    /// of the defender. (Before, past its quota plus 2 soldiers the governor chose a building and
    /// the next empire order went back ahead of it, turn after turn.)
    #[test]
    fn an_overwhelmed_city_trains_its_defender_before_empire_orders() {
        let (mut g, cities) = governed(&[(4, 5)]);
        let c = cities[0];
        let ai = crate::Ai::new();
        let w = warrior(&g);
        let plot = g.city_plot(c);
        g.player_init_city(P1, 15, 5, true, true);
        let (t0, t1) = (g.players[P0].team, g.players[P1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        // Soldiers at the quota plus 2 and a threat above 1.5 times the garrison's defense.
        for _ in 0..200 {
            let (_, defense, soldiers) = prod::garrison(&g, P0, plot);
            let threat = prod::local_threat(&g, P0, plot, 3);
            let held = crate::oracle::garrison_holds(&g, P0, plot, threat, defense);
            if soldiers < garrison_need(&g, c, threat, held) + 2 {
                defenders(&mut g, c, 1);
            } else if threat <= defense * 3 / 2 {
                g.player_init_unit(P1, w, g.cities[c].x + 2, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            } else {
                break;
            }
        }
        let (defenders, defense, soldiers) = prod::garrison(&g, P0, plot);
        let threat = prod::local_threat(&g, P0, plot, 3);
        assert!(crate::oracle::garrison_endangered(defenders, defense, soldiers, threat), "threat {threat}, defense {defense}");
        let held = crate::oracle::garrison_holds(&g, P0, plot, threat, defense);
        assert!(soldiers >= garrison_need(&g, c, threat, held) + 2, "{soldiers} soldiers, past the old cap");
        assert!(matches!(decide(&g, c), Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), _))), "the governor's defender");
        g.city_push_empire_order(P0, c, OrderType::ORDER_TRAIN, w.i(), UnitAIType::UNITAI_ATTACK.i()).unwrap();
        yield_to_defense(&ai, &mut g, c);
        place_empire_orders(&ai, &mut g, P0);
        let q = &g.cities[c].order_queue;
        assert!(q.iter().all(|o| !o.empire), "no empire order ahead of the defender");
        assert!(q[0].order_type == OrderType::ORDER_TRAIN && q[0].data2 == UnitAIType::UNITAI_CITY_DEFENSE.i(), "the governor's defender");
    }

    /// A disciple of another religion does not stop a zealot governor from training a missionary of
    /// the state religion; one of the state religion does, alive or ordered as a missionary.
    #[test]
    fn a_missionary_of_another_religion_is_not_waited_for() {
        let (mut g, cities) = governed_with(&["CIVILIZATION_SHEAIM"], &[(4, 5), (12, 5)]);
        let c = cities[0];
        let d = g.d;
        let (veil, overlords) = (d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), d.t::<ReligionType>("RELIGION_OCTOPUS_OVERLORDS"));
        let (savant, zealot) = (d.t::<UnitType>("UNIT_DISCIPLE_THE_ASHEN_VEIL"), d.t::<UnitType>("UNIT_DISCIPLE_OCTOPUS_OVERLORDS"));
        g.team_set_has_tech(g.players[P0].team, d.t::<TechType>("TECH_CORRUPTION_OF_SPIRIT"), true, Some(P0), false, false);
        g.city_set_has_religion(c, veil, true, false, false);
        g.player_set_last_state_religion(P0, Some(veil));
        assert_eq!(g.player_get_state_religion(P0), Some(veil));
        assert!(!g.cities[cities[1]].has_religion[veil]);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_VEIL"), 1);
        g.player_set_city_role(P0, c, d.t::<CityRoleType>("ROLE_CULTURE")).unwrap();
        g.city_clear_order_queue(c);
        let missionary = UnitAIType::UNITAI_MISSIONARY;
        g.player_init_unit(P0, zealot, 4, 5, Some(missionary), None);
        assert_eq!(prod::count_ai(&g, P0, missionary), 1);
        assert_eq!((prod::missionaries_of(&g, P0, veil), prod::missionaries_of(&g, P0, overlords)), (0, 1));
        // Everything the governor wants before a missionary is given.
        for _ in 0..300 {
            match decide(&g, c) {
                Some((Choice::Construct(b), _)) => g.city_set_num_real_building(c, b, 1),
                Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), _)) => defenders(&mut g, c, 1),
                _ => break,
            }
        }
        assert_eq!(decide(&g, c), Some((Choice::Train(savant, missionary), "governor_missionary")));
        // One ordered to serve otherwise is no missionary; one ordered as a missionary is.
        for (ai, n) in [(UnitAIType::UNITAI_RESERVE, 0), (missionary, 1)] {
            g.city_clear_order_queue(c);
            g.city_push_empire_order(P0, c, OrderType::ORDER_TRAIN, savant.i(), ai.i()).unwrap();
            assert_eq!(prod::missionaries_of(&g, P0, veil), n);
        }
        g.city_clear_order_queue(c);
        g.player_init_unit(P0, savant, 4, 5, Some(missionary), None);
        assert!(!matches!(decide(&g, c), Some((Choice::Train(_, UnitAIType::UNITAI_MISSIONARY), _))), "one is on its way");
    }

    /// The plan is the governor's ranking: its first building is what it builds.
    #[test]
    fn the_plan_is_the_governors_order() {
        let (mut g, cities) = governed(&[(4, 5)]);
        let c = cities[0];
        defenders(&mut g, c, 4);
        let plain = plan(&g, c, 5);
        assert!(!plain.is_empty() && plain.len() <= 5);
        let mut distinct = plain.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), plain.len());
        assert!(matches!(decide(&g, c), Some((Choice::Construct(b), ..)) if b == plain[0]));
        assert!(plain.iter().all(|&b| !g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i())), "no wonder in the plan");
    }

    /// A governed Bannor capital of size 3 with four Warriors, Bronze Working known (Axemen, twice
    /// a Warrior's strength, need a Training Yard), its Training Yard all but built (so it finishes
    /// within 20 turns at any production), and a settler of ours in the field (the ladder's settler
    /// step waits for it). Also the Training Yard.
    fn training_yard_city() -> (Game, CityId, BuildingType) {
        let (mut g, cities) = governed_with(&["CIVILIZATION_BANNOR"], &[(4, 5)]);
        let c = cities[0];
        let d = g.d;
        defenders(&mut g, c, 4);
        let team = g.players[P0].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_BRONZE_WORKING"), true, Some(P0), false, false);
        g.city_set_population(c, 3);
        let civ = g.player_get_civilization_type(P0).expect("a civilization");
        let yard = d.civ_building(civ, d.t::<BuildingClassType>("BUILDINGCLASS_TRAINING_YARD")).expect("the Bannor's Training Yard");
        g.cities[c].building_production[yard] = g.city_production_needed_building(c, yard) - 1;
        g.player_init_unit(P0, d.t::<UnitType>("UNIT_SETTLER"), 8, 5, Some(UnitAIType::UNITAI_SETTLE), None);
        (g, c, yard)
    }

    /// A governed city builds the building that opens a clearly better unit ahead of its ranked
    /// buildings, its plan names it first, and once it stands neither names it.
    #[test]
    fn the_governor_builds_what_opens_a_better_unit() {
        let (mut g, c, yard) = training_yard_city();
        assert_eq!(decide(&g, c), Some((Choice::Construct(yard), "governor_unit_building")));
        assert_eq!(plan(&g, c, 3)[0], yard);
        g.city_set_num_real_building(c, yard, 1);
        assert!(!matches!(decide(&g, c), Some((Choice::Construct(b), _)) if b == yard));
        assert!(!plan(&g, c, 3).contains(&yard));
    }

    #[test]
    fn aristocracy_shares_the_unlock_while_the_road_holds() {
        let (mut g, c, yard) = training_yard_city();
        let other = g.player_init_city(P0, 8, 5, true, true);
        g.city_set_num_real_building(other, yard, 1);
        for x in 4..=8 {
            let q = g.map.plot_idx(x, 5).unwrap();
            g.plot_set_route_type(q, Some(g.d.t("ROUTE_ROAD")), true);
        }
        let axe = g.d.t("UNIT_AXEMAN");
        assert_eq!(g.city_training_source(c, axe), Some(other));
        assert_ne!(prod::enabler_building(&g, c, 0), Some(yard));
        g.plot_set_route_type(g.map.plot_idx(6, 5).unwrap(), None, true);
        assert_eq!(prod::enabler_building(&g, c, 0), Some(yard));
    }

    #[test]
    fn aristocracy_values_only_paid_soldiers_and_permits_cottages() {
        use crate::economy::marginal_unit_cost_x100;
        use crate::finance::{civic_expenses_x100, civic_maintenance_x100};
        let (mut g, cities) = governed_with(&["CIVILIZATION_BANNOR"], &[(4, 5)]);
        let c = cities[0];
        let d = g.d;
        let civic = d.t("CIVIC_ARISTOCRACY");
        assert!(crate::workers::ai_build_allowed(&g, P0, g.map.plot_idx(5, 5).unwrap(), d.t("BUILD_COTTAGE")));
        let free = g.player_calculate_unit_cost_breakdown(P0).free_units;
        g.players[P0].base_free_units -= free;
        g.players[P0].gold_per_unit = 2;
        g.players[P0].gold_per_military_unit = 0;
        assert_eq!(civic_expenses_x100(&g, P0, civic), civic_maintenance_x100(&g, P0, civic));
        assert_eq!(marginal_unit_cost_x100(&g, P0, true), 0);
        assert!(marginal_unit_cost_x100(&g, P0, false) > 0);
        defenders(&mut g, c, 2);
        assert!(marginal_unit_cost_x100(&g, P0, true) > 0);
        let saved = g.player_unit_cost_with_soldier_support(P0, 0).cost - g.player_calculate_unit_cost(P0);
        assert!(saved > 0);
        assert_eq!(civic_maintenance_x100(&g, P0, civic) - civic_expenses_x100(&g, P0, civic), saved * (100 + g.player_calculate_inflation_rate(P0).max(0)));
    }

    /// The AI's ladder leaves the building that opens units to a governed city's governor: it
    /// does not ask for it there, and asks for it in the same city run by hand.
    #[test]
    fn the_ladder_leaves_what_opens_units_to_the_governor() {
        let (mut g, c, yard) = training_yard_city();
        let ai = crate::Ai::new();
        // (A worker of ours already: the ladder's first worker comes before the building.)
        let worker = g.d.t::<UnitType>("UNIT_WORKER");
        g.player_init_unit(P0, worker, g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_WORKER), None);
        assert!(g.city_is_governed(c));
        assert_ne!(prod::decide(&ai, &g, c).map(|(_, why)| why), Some("unit_enabler"));
        let despotism = g.d.t::<CivicType>("CIVIC_DESPOTISM");
        let option = g.d.civics[despotism].civic_option_type.unwrap();
        g.player_set_civics(P0, option, Some(despotism));
        assert!(!g.city_is_governed(c));
        assert_eq!(prod::decide(&ai, &g, c), Some((Choice::Construct(yard), "unit_enabler")));
    }

    /// In a governed capital the ladder asks for a city defender only when the governor trains
    /// one: whatever the garrison, from none to four.
    #[test]
    fn the_ladder_asks_for_a_defender_only_when_the_governor_trains_one() {
        let ai = crate::Ai::new();
        let mut asked = 0;
        for n in 0..=4 {
            let (mut g, cities) = governed(&[(4, 5), (12, 5)]);
            let c = cities[0];
            assert!(g.city_is_capital(c));
            defenders(&mut g, c, n);
            if let Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), why)) = prod::decide(&ai, &g, c) {
                asked += 1;
                assert!(
                    matches!(decide(&g, c), Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), _))),
                    "{n} defenders: the ladder asks for one ({why}), the governor builds {:?}",
                    decide(&g, c)
                );
            }
        }
        assert!(asked > 0, "an empty city asks for its garrison");
    }

    /// At peace the priorities are the roles of the leader's strongest flavors; a civilization at
    /// war whose unit stands near our city sets the war roles, kept while the war lasts and dropped
    /// at the peace.
    #[test]
    fn priorities_follow_the_leader_and_the_war() {
        let (mut g, cities) = governed(&[(4, 5)]);
        let d = g.d;
        let leader = &d.leader_heads[g.players[P0].personality_type.unwrap()];
        let score = |r: CityRoleType| d.city_roles[r].flavor_value.iter().zip(leader.flavor_value.iter()).map(|(&a, &b)| a * b).sum::<i32>();
        set_priorities(&mut g, P0);
        let peace = g.players[P0].governor_priorities.clone();
        assert!(peace.len() <= d.defines.governor_max_priorities as usize);
        for r in d.city_roles.keys().filter(|r| !peace.contains(r)) {
            assert!(peace.iter().all(|&s| score(s) >= score(r)), "the strongest flavors");
        }
        let war_roles = vec![d.t::<CityRoleType>("ROLE_GARRISON"), d.t::<CityRoleType>("ROLE_PRODUCTION")];
        g.player_init_city(P1, 15, 5, true, true);
        let (t0, t1) = (g.players[P0].team, g.players[P1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        set_priorities(&mut g, P0);
        assert_eq!(g.players[P0].governor_priorities, peace, "at war, no city threatened");
        let raider = g.player_init_unit(P1, warrior(&g), g.cities[cities[0]].x + 2, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        set_priorities(&mut g, P0);
        assert_eq!(g.players[P0].governor_priorities, war_roles);
        g.unit_kill(raider, false, None);
        set_priorities(&mut g, P0);
        assert_eq!(g.players[P0].governor_priorities, war_roles, "kept while the war lasts");
        g.team_make_peace(t0, t1, false);
        set_priorities(&mut g, P0);
        assert_eq!(g.players[P0].governor_priorities, peace);
    }

    /// A safe governed coastal city outside the top-4 `empire_cities` still receives an empire
    /// Work Boat order when an unimproved sea resource is reachable on its adjacent water body.
    #[test]
    fn a_governed_coastal_city_outside_top_four_orders_a_work_boat() {
        // First four cities inland (y=5) at pop 5; fifth city coastal (y=8, adjacent to y=9 coast) at pop 1.
        let (mut g, cities) = governed(&[(3, 5), (7, 5), (11, 5), (15, 5), (3, 8)]);
        let coastal = cities[4];
        for &c in &cities[..4] {
            g.city_set_population(c, 5);
            defenders(&mut g, c, 2);
        }
        defenders(&mut g, coastal, 2);
        let team = g.players[P0].team;
        g.team_set_has_tech(team, g.d.t::<TechType>("TECH_FISHING"), true, Some(P0), false, false);
        // Add a sea resource adjacent to `coastal` on the coast at (3, 9).
        let sea_plot = g.map.plot_xy(3, 9).unwrap();
        assert!(g.plot_is_water(sea_plot));
        g.map.plots[sea_plot].owner = Some(P0);
        let fish = g.d.t::<BonusType>("BONUS_FISH");
        g.plot_set_bonus_type(sea_plot, Some(fish));
        assert!(!empire_cities(&g, P0).contains(&coastal), "coastal city is outside top-4 empire_cities");
        assert!(prod::sea_resources_unimproved_reachable(&g, coastal) > 0);
        let ai = crate::Ai::new();
        turn(&ai, &mut g, P0);
        let q = &g.cities[coastal].order_queue;
        let wb = g.d.t::<UnitType>("UNIT_WORKBOAT");
        assert!(
            q.iter().any(|o| o.empire && o.order_type == OrderType::ORDER_TRAIN && o.data1 == wb.i()),
            "coastal city should order a Work Boat: {:?}",
            q.iter().map(|o| (o.order_type, o.data1, o.empire)).collect::<Vec<_>>()
        );
    }

    /// Fish are no work for a boat to a player that ignores food, whose workers would leave them; Pearls
    /// in a city's radius are.
    #[test]
    fn no_work_boat_for_a_resource_the_boat_would_leave() {
        for (resource, fallow, counted) in [("BONUS_FISH", false, 1), ("BONUS_FISH", true, 0), ("BONUS_PEARL", true, 1)] {
            let (mut g, cities) = governed(&[(3, 8)]);
            let coastal = cities[0];
            defenders(&mut g, coastal, 2);
            let team = g.players[P0].team;
            for t in ["TECH_FISHING", "TECH_SEAFARING"] {
                g.team_set_has_tech(team, g.d.t::<TechType>(t), true, Some(P0), false, false);
            }
            let q = g.map.plot_xy(3, 9).unwrap();
            g.map.plots[q].owner = Some(P0);
            g.plot_update_working_city(q);
            assert_eq!(g.map.plots[q].working_city, Some(coastal));
            g.plot_set_bonus_type(q, Some(g.d.t::<BonusType>(resource)));
            g.players[P0].ignore_food = fallow;
            assert_eq!(prod::sea_resources_unimproved_reachable(&g, coastal), counted, "{resource}, ignores food: {fallow}");
            if counted == 0 {
                turn(&crate::Ai::new(), &mut g, P0);
                let boat = g.d.t::<UnitType>("UNIT_WORKBOAT");
                assert!(!g.cities[coastal].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == boat.i()));
            }
        }
    }

    /// A governed city overseas, outside the four that place empire orders, orders the first worker of
    /// its landmass, however many work at home; not a second one, and none in one landmass's empire.
    #[test]
    fn a_landmass_without_an_empire_city_orders_its_first_worker() {
        for (sea, there) in [(true, 0), (true, 1), (false, 0)] {
            let mut g = if sea { crate::testkit::two_landmass_game(4) } else { crate::testkit::one_landmass_game(4) };
            let cities: Vec<CityId> = [(3, 4), (3, 7), (7, 4), (7, 7), (14, 5)].iter().map(|&(x, y)| g.player_init_city(P0, x, y, true, true)).collect();
            crate::testkit::remove_guards(&mut g);
            let civic = g.d.t::<CivicType>("CIVIC_ARISTOCRACY");
            let option = g.d.civics[civic].civic_option_type.expect("a civic option");
            g.player_set_civics(P0, option, Some(civic));
            let team = g.players[P0].team;
            for t in ["TECH_EXPLORATION", "TECH_AGRICULTURE", "TECH_MINING"] {
                g.team_set_has_tech(team, g.d.t::<TechType>(t), true, Some(P0), false, false);
            }
            for (i, &c) in cities.iter().enumerate() {
                g.city_set_population(c, 3);
                g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, if i == 4 { 0 } else { 100 });
                g.city_assign_working_plots(c);
                g.city_clear_order_queue(c);
                defenders(&mut g, c, 2);
            }
            let colony = cities[4];
            let worker = g.d.t::<UnitType>("UNIT_WORKER");
            for (x, y, n) in [(3, 4, 12), (14, 5, there)] {
                for _ in 0..n {
                    g.player_init_unit(P0, worker, x, y, Some(UnitAIType::UNITAI_WORKER), None);
                }
            }
            assert!(!empire_cities(&g, P0).contains(&colony));
            assert!(prod::unimproved_worked_plots(&g, P0, &prod::Land::at(&g, P0, g.city_plot(colony))) > 0);
            turn(&crate::Ai::new(), &mut g, P0);
            let trains = g.cities[colony]
                .order_queue
                .iter()
                .any(|o| o.empire && o.order_type == OrderType::ORDER_TRAIN && g.d.units[UnitType::from_usize(o.data1 as usize)].worker);
            assert_eq!(trains, sea && there == 0, "two landmasses: {sea}, workers there: {there}");
        }
    }

    /// The Meshabber of Dis is trained in the Ashen Veil's holy city alone: a governed holy city
    /// outside the top-4 `empire_cities` gets the order, if it can finish it in time.
    #[test]
    fn a_holy_city_outside_the_top_four_trains_its_hero() {
        for (hammers, trains) in [(60, true), (0, false)] {
            let (mut g, cities) = governed_with(&["CIVILIZATION_SHEAIM"], &[(3, 5), (7, 5), (11, 5), (15, 5), (7, 8)]);
            let d = g.d;
            let holy = cities[4];
            for &c in &cities {
                g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, if c == holy { hammers } else { 100 });
                defenders(&mut g, c, 2);
            }
            let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
            g.city_set_has_religion(holy, veil, true, false, false);
            g.player_set_last_state_religion(P0, Some(veil));
            g.set_holy_city(veil, Some(holy), false);
            assert_eq!(g.player_get_state_religion(P0), Some(veil));
            // (Set by hand: learning the Pact would bring the Infernals into the game.)
            let team = g.players[P0].team;
            g.teams[team].has_tech[d.t::<TechType>("TECH_INFERNAL_PACT")] = true;
            g.global_counter = g.global_counter_limit * 3 / 4;
            let meshabber = d.t::<UnitType>("UNIT_MESHABBER");
            assert!(!empire_cities(&g, P0).contains(&holy));
            assert!(g.city_can_train(holy, meshabber, false, false, false, false));
            assert_eq!(g.city_production_turns_left_unit(holy, meshabber, 0) <= CITY_HERO_TURNS, trains);
            turn(&crate::Ai::new(), &mut g, P0);
            let ordered = g.cities[holy].order_queue.iter().any(|o| o.empire && o.order_type == OrderType::ORDER_TRAIN && o.data1 == meshabber.i());
            assert_eq!(ordered, trains, "{hammers} hammers");
        }
    }

    /// Whether an empire order for unit `u` waits in city `c`.
    fn ordered(g: &Game, c: CityId, u: UnitType) -> bool {
        g.cities[c].order_queue.iter().any(|o| o.empire && o.order_type == OrderType::ORDER_TRAIN && o.data1 == u.i())
    }

    /// Five governed cities of `civ` with two defenders each: the first four make 100 more hammers,
    /// the last, outside the top-4 `empire_cities`, 60.
    fn five_cities(civ: &str) -> (Game, Vec<CityId>) {
        let (mut g, cities) = governed_with(&[civ], &[(3, 5), (7, 5), (11, 5), (15, 5), (7, 8)]);
        for (i, &c) in cities.iter().enumerate() {
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, if i == 4 { 60 } else { 100 });
            defenders(&mut g, c, 2);
        }
        assert!(!empire_cities(&g, P0).contains(&cities[4]));
        (g, cities)
    }

    /// The Gibbon is trained only in a city with the Council of Esus: a governed city outside the
    /// top-4 `empire_cities` gets the order when it alone has the religion, not when the capital has
    /// it too (the ladder decides there), unless the capital is the slower of the two.
    #[test]
    fn a_religions_hero_is_ordered_where_the_religion_is() {
        for (in_the_capital_too, slow_capital) in [(false, false), (true, false), (true, true)] {
            let (mut g, cities) = five_cities("CIVILIZATION_SHEAIM");
            if slow_capital {
                g.city_change_base_yield_rate(cities[0], YieldType::YIELD_PRODUCTION, -80);
                assert!(g.city_yield_rate(cities[0], YieldType::YIELD_PRODUCTION) < g.city_yield_rate(cities[4], YieldType::YIELD_PRODUCTION));
            }
            let d = g.d;
            let esus = d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
            g.city_set_has_religion(cities[4], esus, true, false, false);
            if in_the_capital_too {
                g.city_set_has_religion(cities[0], esus, true, false, false);
            }
            g.player_set_last_state_religion(P0, Some(esus));
            assert_eq!(g.player_get_state_religion(P0), Some(esus));
            // (Set by hand: learning it would found the religion.)
            let team = g.players[P0].team;
            g.teams[team].has_tech[d.t::<TechType>("TECH_DECEPTION")] = true;
            let gibbon = d.t::<UnitType>("UNIT_GIBBON");
            assert!(g.city_can_train(cities[4], gibbon, false, false, false, false));
            assert_eq!(g.city_can_train(cities[0], gibbon, false, false, false, false), in_the_capital_too);
            turn(&crate::Ai::new(), &mut g, P0);
            assert_eq!(ordered(&g, cities[4], gibbon), !in_the_capital_too || slow_capital);
        }
    }

    /// The caster corps is trained in the city with the empire's only Mage Guild, though the ladder
    /// is not asked there.
    #[test]
    fn the_corps_is_trained_where_the_only_mage_guild_stands() {
        let (mut g, cities) = five_cities("CIVILIZATION_ILLIANS");
        let d = g.d;
        let team = g.players[P0].team;
        g.teams[team].has_tech[d.t::<TechType>("TECH_KNOWLEDGE_OF_THE_ETHER")] = true;
        g.city_set_num_real_building(cities[4], d.t::<BuildingType>("BUILDING_MAGE_GUILD"), 1);
        g.city_change_free_bonus(cities[0], d.t::<BonusType>("BONUS_MANA_LAW"), 1);
        g.players[P0].gold_per_turn = 1000;
        g.players[P0].commerce_percent = [0; CommerceType::NUM];
        g.players[P0].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 100;
        let adept = d.t::<UnitType>("UNIT_ADEPT");
        assert!(cities[..4].iter().all(|&c| !g.city_can_train(c, adept, false, false, false, false)));
        assert!(matches!(crate::casters::production(&g, cities[4], false, 0), Some(Choice::Train(u, _)) if u == adept), "sphere value {}", crate::casters::best_sphere(&g, P0));
        turn(&crate::Ai::new(), &mut g, P0);
        assert!(ordered(&g, cities[4], adept), "{:?}", g.cities[cities[4]].order_queue.iter().map(|o| (o.order_type, o.data1, o.empire)).collect::<Vec<_>>());
    }

    /// Knowledge of the Ether for player 0's team, and Law mana from `source` (a first sphere worth a
    /// caster).
    fn ether_and_mana(g: &mut Game, source: CityId) {
        let d = g.d;
        let team = g.players[P0].team;
        g.teams[team].has_tech[d.t::<TechType>("TECH_KNOWLEDGE_OF_THE_ETHER")] = true;
        g.city_change_free_bonus(source, d.t::<BonusType>("BONUS_MANA_LAW"), 1);
    }

    /// The Mage Guild is worth only the casters it opens: the governor of an AI's only city builds none,
    /// for the caster corps trains nobody below three cities, unless its leader keeps casters at any
    /// size; one of five cities, whose corps is short a city mage, does.
    #[test]
    fn the_guild_waits_for_a_corps() {
        let (mut g, cities) = governed_with(&["CIVILIZATION_ILLIANS"], &[(7, 5)]);
        let d = g.d;
        let c = cities[0];
        let guild = d.t::<BuildingType>("BUILDING_MAGE_GUILD");
        ether_and_mana(&mut g, c);
        g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 100);
        assert!(!crate::traits::mage_army(&g, P0));
        assert_eq!(crate::casters::caster_building(&g, c), Some(guild), "it could be built");
        // (A threat above half the defense: no building for better soldiers comes first.)
        assert_ne!(unit_building(&g, c, 1, 0), Some(guild));
        g.players[P0].traits[d.t::<TraitType>("TRAIT_ARCANE")] = true;
        assert_eq!(unit_building(&g, c, 1, 0), Some(guild), "an Arcane leader keeps a caster");

        let (mut g, cities) = five_cities("CIVILIZATION_ILLIANS");
        ether_and_mana(&mut g, cities[0]);
        assert_eq!(unit_building(&g, cities[0], 1, 0), Some(guild), "a city mage for five cities");
    }

    /// A Mage Guild waiting behind an empire order in one city keeps the others from choosing one, and
    /// its own governor, who takes his orders off before he chooses again, chooses it again.
    #[test]
    fn a_guild_behind_an_empire_order_is_the_empires_guild() {
        let (mut g, cities) = governed_with(&["CIVILIZATION_ILLIANS"], &[(4, 5), (12, 5)]);
        let (a, b) = (cities[0], cities[1]);
        let guild = g.d.t::<BuildingType>("BUILDING_MAGE_GUILD");
        ether_and_mana(&mut g, a);
        for &c in &cities {
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 100);
        }
        assert_eq!(crate::casters::caster_building(&g, b), Some(guild));
        prod::push(&mut g, a, Choice::Construct(guild), Writer::Governor);
        let w = warrior(&g);
        assert!(place(&mut g, a, Choice::Train(w, UnitAIType::UNITAI_ATTACK), "test", Writer::Governor));
        assert!(g.cities[a].order_queue[0].empire && prod::own_order(&g, a).is_some_and(|o| o.data1 == guild.i()));
        assert_eq!(crate::casters::caster_building(&g, b), None);
        prod::clear_own_orders(&mut g, a, Writer::Governor);
        assert_eq!(crate::casters::caster_building(&g, a), Some(guild));
    }

    /// The Catacomb Libralus needs a Mage Guild in its city: a governed city outside the top-4
    /// `empire_cities` gets the order when it alone has one, but not ahead of a caster the corps wants
    /// from it, nor when one of the four has a guild too (the ladder decides there).
    #[test]
    fn a_wonder_only_a_fifth_city_can_build_is_ordered_there() {
        for (guild_in_the_four, caster_due) in [(false, false), (false, true), (true, false)] {
            let (mut g, cities) = five_cities("CIVILIZATION_ILLIANS");
            let d = g.d;
            let fifth = cities[4];
            ether_and_mana(&mut g, cities[0]);
            g.players[P0].gold_per_turn = 1000;
            g.players[P0].commerce_percent = [0; CommerceType::NUM];
            g.players[P0].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 100;
            let guild = d.t::<BuildingType>("BUILDING_MAGE_GUILD");
            g.city_set_num_real_building(fifth, guild, 1);
            if guild_in_the_four {
                g.city_set_num_real_building(cities[1], guild, 1);
            }
            let adept = d.t::<UnitType>("UNIT_ADEPT");
            if !caster_due {
                g.player_init_unit(P0, adept, g.cities[cities[0]].x, g.cities[cities[0]].y, Some(UnitAIType::UNITAI_MAGE), None);
            }
            // Every ordinary building of worth stands: the wonder has none to outbid.
            for _ in 0..300 {
                let Some(&(b, _)) = ranked_buildings(&g, fifth, 0).first() else { break };
                for &c in &cities {
                    if g.city_num_building(c, b) == 0 {
                        g.city_set_num_real_building(c, b, 1);
                    }
                }
            }
            assert!(ranked_buildings(&g, fifth, 0).is_empty() && !empire_cities(&g, P0).contains(&fifth), "the fixture");
            let catacomb = d.t::<BuildingType>("BUILDING_CATACOMB_LIBRALUS");
            assert!(g.city_can_construct(fifth, catacomb, false, false, false));
            assert_eq!(cities[..4].iter().any(|&c| g.city_can_construct(c, catacomb, false, false, false)), guild_in_the_four);
            turn(&crate::Ai::new(), &mut g, P0);
            let queue = &g.cities[fifth].order_queue;
            let wonder = queue.iter().any(|o| o.empire && o.order_type == OrderType::ORDER_CONSTRUCT && o.data1 == catacomb.i());
            assert_eq!(wonder, !guild_in_the_four && !caster_due, "guild in the four {guild_in_the_four}, caster due {caster_due}: {queue:?}");
            assert_eq!(ordered(&g, fifth, adept), caster_due);
        }
    }

    /// A governed city with nothing left to build turns its hammers to research while the slider is at
    /// its top and gold comes in, and to gold while the slider could rise or gold is short; asked again
    /// with the process running it chooses the same.
    #[test]
    fn spare_hammers_go_to_what_the_empire_needs() {
        let (mut g, cities) = governed(&[(4, 5)]);
        let (c, d) = (cities[0], g.d);
        for t in ["TECH_MATHEMATICS", "TECH_WRITING"] {
            g.team_set_has_tech(g.players[P0].team, d.t::<TechType>(t), true, Some(P0), false, false);
        }
        let process = |n: &str| d.t::<ProcessType>(n);
        let (wealth, research) = (process("PROCESS_WEALTH"), process("PROCESS_RESEARCH"));
        let role = |g: &mut Game, r: &str| {
            g.player_set_city_role(P0, c, d.t::<CityRoleType>(r)).unwrap();
            g.city_clear_order_queue(c);
            for _ in 0..300 {
                match decide(g, c) {
                    Some((Choice::Construct(b), _)) => g.city_set_num_real_building(c, b, 1),
                    Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), _)) => defenders(g, c, 1),
                    _ => break,
                }
            }
        };
        let slider = |g: &mut Game, pct: i32| g.player_set_commerce_percent(P0, CommerceType::COMMERCE_RESEARCH, pct);
        g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 20);
        role(&mut g, "ROLE_GROWTH");
        let picks = |g: &mut Game| {
            g.city_clear_order_queue(c);
            let Some((Choice::Maintain(pr), _)) = decide(g, c) else { panic!("{:?}", decide(g, c)) };
            g.city_push_order(c, OrderType::ORDER_MAINTAIN, pr.i(), -1, false, false, false, false);
            assert_eq!(g.city_production_process(c), Some(pr));
            assert_eq!(decide(g, c), Some((Choice::Maintain(pr), "governor_process")), "asked again");
            pr
        };
        g.players[P0].gold = 1000;
        g.players[P0].gold_per_turn = 200;
        slider(&mut g, 100);
        assert_eq!(picks(&mut g), research);
        slider(&mut g, 60);
        assert_eq!(picks(&mut g), wealth, "gold lets the slider rise");
        slider(&mut g, 100);
        g.players[P0].gold = 0;
        assert_eq!(picks(&mut g), wealth, "no reserve");
        g.players[P0].gold = 1000;
        // (A little less than the process makes is lost each turn without it.)
        g.city_clear_order_queue(c);
        let rate = g.player_calculate_gold_rate(P0);
        g.players[P0].gold_per_turn -= rate + 2;
        assert_eq!(picks(&mut g), wealth, "gold is lost without it");
        // A role that leans on one of them keeps it.
        g.players[P0].gold_per_turn += 200;
        role(&mut g, "ROLE_COMMERCE");
        assert_eq!(picks(&mut g), wealth);
        slider(&mut g, 60);
        role(&mut g, "ROLE_RESEARCH");
        assert_eq!(picks(&mut g), research);
    }

    /// The only city without the state religion lies overseas: no missionary for it.
    #[test]
    fn no_missionary_for_a_city_overseas() {
        let mut g = crate::testkit::two_landmass_game_with(4, &["CIVILIZATION_SHEAIM"]);
        let d = g.d;
        let (c, overseas) = (g.player_init_city(P0, 4, 5, true, true), g.player_init_city(P0, 14, 5, true, true));
        let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        g.team_set_has_tech(g.players[P0].team, d.t::<TechType>("TECH_CORRUPTION_OF_SPIRIT"), true, Some(P0), false, false);
        g.city_set_has_religion(c, veil, true, false, false);
        g.player_set_last_state_religion(P0, Some(veil));
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_VEIL"), 1);
        g.cities[c].direct_rule = false;
        g.player_set_city_role(P0, c, d.t::<CityRoleType>("ROLE_CULTURE")).unwrap();
        g.city_clear_order_queue(c);
        assert!(!g.cities[overseas].has_religion[veil] && prod::best_missionary(&g, c, veil).is_some());
        for _ in 0..300 {
            match decide(&g, c) {
                Some((Choice::Construct(b), _)) => g.city_set_num_real_building(c, b, 1),
                Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), _)) => defenders(&mut g, c, 1),
                _ => break,
            }
        }
        assert!(!matches!(decide(&g, c), Some((_, "governor_missionary"))), "{:?}", decide(&g, c));
    }
}
