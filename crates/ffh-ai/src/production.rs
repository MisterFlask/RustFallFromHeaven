//! City production (C++ `CvCityAI::AI_chooseProduction`, FfH's `CvGameUtils.AI_chooseProduction`
//! Python): a priority list -- garrison, emergency defense, the first worker, settlers while
//! good sites remain, minimal army, more workers, buildings by marginal value per turn of
//! production, army to its target, casters, missionaries -- then a process. Whatever happens,
//! a city is left without an order only when all it could make is a soldier the treasury cannot carry (`fallback`). Barbarian cities train from FfH's fixed
//! list instead; a barbarian True Wonder stronghold trains only what refills its garrison, and
//! may be left without an order ([`stronghold`], docs/CARDS.md section 1).

use std::sync::OnceLock;

use ffh_core::defs::{CITY_HOME_PLOT, NUM_CITY_PLOTS};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::decision_log as dlog;
use crate::expansion::SettlerPlan;
use crate::production_alloc::{self as alloc, Writer};
use crate::sites;
use crate::view::type_attack_power;
use crate::Ai;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Train(UnitType, UnitAIType),
    Construct(BuildingType),
    Create(ProjectType),
    Maintain(ProcessType),
}

pub fn choose(ai: &Ai, g: &mut Game, c: CityId) {
    choose_by(ai, g, c, Writer::Production);
}

/// [`choose`], its orders written by `w` (docs/AI_ARCHITECTURE.md, Phase 5a: the writer is who
/// asked for the choice).
pub(crate) fn choose_by(ai: &Ai, g: &mut Game, c: CityId, w: Writer) {
    let p = g.cities[c].owner;
    // Asked again with an order of its own queued (production made dirty, or the head is a process
    // the rules re-ask about every turn): a process gives way to a fresh choice; anything else
    // keeps being built. The empire orders at the front are the player's, not the city's
    // (docs/GOVERNORS.md): behind them the city chooses as with an empty queue.
    match own_order(g, c).map(|o| o.order_type == OrderType::ORDER_MAINTAIN) {
        Some(true) => clear_own_orders(g, c, w),
        Some(false) => return,
        None => {}
    }
    if g.player_is_barbarian(p) {
        // A True Wonder stronghold trains only its garrison (docs/CARDS.md, section 1).
        if g.cities[c].wonder.is_some() {
            stronghold(g, c, w);
            return;
        }
        // FfH barbarian cities pick from a fixed list (CustomFunctions.BarbCityProduction).
        if alloc::barbarian_list(g, w, c) {
            return;
        }
    }
    // An undefended city with one of our fighters standing in it (the starting warrior, an
    // escort): that unit becomes the garrison instead of training a new one.
    let plot = g.city_plot(c);
    if !g.player_is_barbarian(p) && garrison(g, p, plot).0 == 0 {
        let spare = g.map.plots[plot].units.iter().copied().find(|&u| {
            let unit = &g.units[u];
            unit.owner == p && g.d.units[unit.unit_type].attack_rating() > 0 && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND && matches!(unit.ai_type, Some(UnitAIType::UNITAI_ATTACK) | Some(UnitAIType::UNITAI_COUNTER) | Some(UnitAIType::UNITAI_RESERVE))
        });
        if let Some(u) = spare {
            g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_CITY_DEFENSE);
        }
    }
    if let Some((choice, why)) = decide_city(ai, g, c) {
        crate::trace!(g, p, "{} size {} builds {}", g.cities[c].name, g.cities[c].population, choice_name(g, choice));
        if let (true, Choice::Construct(b)) = (crate::trace_on(p), choice) {
            let coded = crate::code_effects::building_value(g, c, b, 0);
            if coded != 0 {
                crate::trace!(g, p, "{}: {} worth {} for effects in the rules' code", g.cities[c].name, g.d.buildings[b].base.type_, coded);
            }
        }
        g.tel_decision(p, "production", type_name(g, choice), why, 0, String::new);
        dlog::production(g, p, c, choice, why);
        push(g, c, choice, w);
    }
    if g.cities[c].order_queue.is_empty() {
        // Anything it can make, short of a soldier the treasury cannot carry.
        if let Some(choice) = fallback(g, c) {
            crate::trace!(g, p, "{} size {} falls back to {}", g.cities[c].name, g.cities[c].population, choice_name(g, choice));
            g.tel_decision(p, "production", type_name(g, choice), "fallback", 0, String::new);
            dlog::production(g, p, c, choice, "fallback");
            push(g, c, choice, w);
        } else {
            crate::trace!(g, p, "{} size {} builds nothing: no soldier we could pay for", g.cities[c].name, g.cities[c].population);
            g.tel_decision(p, "production", "nothing", "unaffordable", 0, String::new);
        }
    }
}

/// What a barbarian True Wonder stronghold `c` trains when asked (docs/CARDS.md, section 1), in
/// place of FfH's barbarian list without end: while its garrison
/// (`Game::city_stronghold_garrison`) is below its staff (`Game::city_stronghold_staff`: the
/// garrison it was founded with), the list's pick without the list's two unique units, as
/// `UNITAI_CITY_DEFENSE`, so it joins the garrison; else nothing: the queue stays empty and the
/// rules ask again next turn. (The Acheron and Tumtum are born in barbarian towns, as they were
/// before there were strongholds: the list put the Acheron in a stronghold on turn 0 of every
/// game.)
fn stronghold(g: &mut Game, c: CityId, w: Writer) {
    if !g.city_stronghold_staff(c).is_some_and(|staff| g.city_stronghold_garrison(c) < staff) {
        return;
    }
    let Some(unit) = g.cf_barb_city_unit(c, false) else { return };
    let choice = Choice::Train(unit, UnitAIType::UNITAI_CITY_DEFENSE);
    g.tel_decision(g.cities[c].owner, "production", type_name(g, choice), "stronghold_garrison", 0, String::new);
    dlog::production_starts();
    dlog::production(g, g.cities[c].owner, c, choice, "stronghold_garrison");
    push(g, c, choice, w);
}

/// The type name of what a choice makes (telemetry).
pub(crate) fn type_name(g: &Game, choice: Choice) -> &'static str {
    let d = g.d;
    match choice {
        Choice::Train(u, _) => d.units[u].base.type_.as_str(),
        Choice::Construct(b) => d.buildings[b].base.type_.as_str(),
        Choice::Create(pr) => d.projects[pr].base.type_.as_str(),
        Choice::Maintain(pr) => d.processes[pr].base.type_.as_str(),
    }
}

pub fn choice_name(g: &Game, choice: Choice) -> String {
    match choice {
        Choice::Train(u, ai) => format!("{} ({:?})", g.d.units[u].base.type_, ai),
        Choice::Construct(b) => g.d.buildings[b].base.type_.clone(),
        Choice::Create(pr) => g.d.projects[pr].base.type_.clone(),
        Choice::Maintain(pr) => g.d.processes[pr].base.type_.clone(),
    }
}

/// City `c`'s first order that is not the player's empire order: what it builds for itself next
/// (they lead the queue, docs/GOVERNORS.md).
pub(crate) fn own_order(g: &Game, c: CityId) -> Option<&ffh_core::structs::OrderData> {
    g.cities[c].order_queue.iter().find(|o| !o.empire)
}

/// Whether city `c` has a building of class `bc` anywhere in its queue: in a governed city the empire
/// orders lead it, and what the governor chose waits behind them.
pub(crate) fn queues_building_class(g: &Game, c: CityId, bc: BuildingClassType) -> bool {
    g.cities[c]
        .order_queue
        .iter()
        .any(|o| o.order_type == OrderType::ORDER_CONSTRUCT && o.data1 >= 0 && g.d.buildings[BuildingType::from_usize(o.data1 as usize)].building_class_type == Some(bc))
}

/// Whether a city of `c`'s owner is to build a building of class `bc`: another with it in its queue
/// ([`queues_building_class`]), or `c` itself at work on it now. (`c`'s own waiting behind an empire
/// order is taken off before `c` chooses again: [`clear_own_orders`].)
pub(crate) fn building_class_under_way(g: &Game, c: CityId, bc: BuildingClassType) -> bool {
    g.players[g.cities[c].owner].cities.iter().any(|&o| {
        if o == c {
            g.city_production_building(o).is_some_and(|b| g.d.buildings[b].building_class_type == Some(bc))
        } else {
            queues_building_class(g, o, bc)
        }
    })
}

/// The unit city `c` trains for itself next ([`own_order`]), if that is a unit.
pub(crate) fn own_production_unit(g: &Game, c: CityId) -> Option<UnitType> {
    own_order(g, c).filter(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 >= 0).map(|o| UnitType::from_usize(o.data1 as usize))
}

/// City `c`'s own orders are taken off its queue by `w` (what was put into them stays with each
/// item, as the rules keep it): the player's empire orders at its front stay (docs/GOVERNORS.md).
pub(crate) fn clear_own_orders(g: &mut Game, c: CityId, w: Writer) {
    // (A world ritual under way stays: taken off, it would be abandoned.)
    if crate::ext::city_locked(g, c) {
        return;
    }
    alloc::clear_own(g, w, c);
}

/// `choice` goes first in city `c`'s queue (behind its empire orders), written by `w`.
pub fn push(g: &mut Game, c: CityId, choice: Choice, w: Writer) {
    // (Nothing goes in front of a world ritual under way: it would be abandoned.)
    if crate::ext::city_locked(g, c) {
        return;
    }
    match choice {
        Choice::Train(u, unit_ai) => alloc::push(g, w, c, OrderType::ORDER_TRAIN, u.i(), unit_ai.i(), false, false, false, false),
        Choice::Construct(b) => alloc::push(g, w, c, OrderType::ORDER_CONSTRUCT, b.i(), -1, false, false, false, false),
        Choice::Create(pr) => alloc::push(g, w, c, OrderType::ORDER_CREATE, pr.i(), -1, false, false, false, false),
        Choice::Maintain(pr) => alloc::push(g, w, c, OrderType::ORDER_MAINTAIN, pr.i(), -1, false, false, false, false),
    }
}

/// Once per turn (C++ `CvCityAI::AI_doTurn` sets production dirty on danger): a city under
/// threat that is not building a defender switches to one (the progress on the old item is
/// kept by the rules). The switch clears the queue and asks [`decide`] again, whose garrison rule
/// has the last word: a city switches only when `decide` would put a fighter first, or the guards'
/// upgrade the forecasts put before the soldier (`fortify.rs`). Before, a city whose garrison `decide` found full (`needed + 2` defenders)
/// was switched every turn and re-picked the same building: an Illian city with six defenders
/// chose its Temple of the Hand seven times in ten turns, losing the rest of its queue each time.
/// Then the fortification asked alone (`fortify.rs`): a city it fires for puts its guards' upgrade
/// in front of the build under way.
pub fn emergency(ai: &Ai, g: &mut Game, p: PlayerId) {
    // A settler waiting in port for a ship that nobody builds, and none of ours that could take it to
    // a site (`naval::ship_for_settler`): the port builds one now, if that one could.
    if let Some(q) = crate::naval::settler_waiting(g, p) {
        if let Some(c) = g.map.plots[q].plot_city.filter(|&c| g.cities[c].owner == p) {
            let building_ship = g.city_production_unit(c).is_some_and(|u| crate::naval::is_transport_type(&g.d.units[u]));
            if !building_ship && !crate::ext::city_locked(g, c) && local_threat(g, p, q, 2) == 0 && !crate::naval::ship_for_settler(ai, g, &mut crate::reach::Flood::default(), p, q) {
                dlog::production_starts();
                if let Some(u) = best_unit(g, c, Role::Transport).filter(|&u| crate::naval::new_ship_serves(ai, g, p, u, q, q)) {
                    crate::trace!(g, p, "{}: a ship for the waiting settler", g.cities[c].name);
                    dlog::production(g, p, c, Choice::Train(u, UnitAIType::UNITAI_SETTLER_SEA), "settler_transport");
                    alloc::push(g, Writer::Emergency, c, OrderType::ORDER_TRAIN, u.i(), UnitAIType::UNITAI_SETTLER_SEA.i(), false, false, false, false);
                }
            }
        }
    }
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || g.cities[c].order_queue.is_empty() {
            continue;
        }
        let plot = g.city_plot(c);
        let threat = local_threat(g, p, plot, 2);
        let (defenders, defense, soldiers) = garrison(g, p, plot);
        // Its garrison missing or overwhelmed (`oracle::garrison_endangered`): it switches to a
        // defender.
        let endangered = crate::oracle::garrison_endangered(defenders, defense, soldiers, threat);
        // A city run by hand in danger drops the muster picks leading its queue for its defender
        // (as a governed one drops its empire orders: `governor::yield_to_defense`).
        if !g.city_is_governed(c) && endangered && g.cities[c].order_queue.iter().any(|o| o.muster.is_some()) && best_unit(g, c, Role::Defense).is_some() {
            let n = crate::armies::drop_muster_picks(g, c, Writer::Emergency);
            crate::trace!(g, p, "{} (threat {threat}, defense {defense}, {defenders} defenders): {n} muster picks give way to the garrison", g.cities[c].name);
            if !g.cities.contains(c) || g.cities[c].order_queue.is_empty() {
                continue;
            }
        }
        // (A unit of an empire order goes to the army (`armies::turn`): not a fighter for the city.)
        let building_fighter = own_production_unit(g, c).is_some_and(|u| g.d.units[u].attack_rating() > 0);
        if threat == 0 {
            // A long build in a city that should have a second defender by now (decide puts
            // the defender first).
            let exposed = g.game_turn() > 30 && defenders < 2 && second_defender_wanted(g, p, c, plot, defenders, local_threat(g, p, plot, 3), defense);
            if exposed && !building_fighter && g.city_production_turns_left(c) > 3 && !g.player_is_barbarian(p) && best_unit(g, c, Role::Defense).is_some() && switch_gets_defence(ai, g, c) {
                crate::trace!(g, p, "{}: second defender first", g.cities[c].name);
                clear_own_orders(g, c, Writer::Emergency);
                choose_by(ai, g, c, Writer::Emergency);
                continue;
            }
        } else if endangered && !building_fighter {
            if switch_gets_defence(ai, g, c) {
                crate::trace!(g, p, "{} under threat {} (defense {}): switching to defense", g.cities[c].name, threat, defense);
                clear_own_orders(g, c, Writer::Emergency);
                choose_by(ai, g, c, Writer::Emergency);
                continue;
            }
            crate::trace!(g, p, "{} under threat {} (defense {}, {} defenders): its garrison holds, the build goes on", g.cities[c].name, threat, defense, defenders);
        }
        // The guards' upgrade (`fortify.rs`, asked alone): it holds the city meaningfully better
        // against the stacks in sight and finishes before they can stand next to it, so it goes in
        // front of the build under way (which stays queued behind it). One at a time: not while
        // the city builds a guard-upgrading building, nor a fighter.
        let rank = g.d.units[g.city_guard_type(c)].city_guard;
        let fortifying = own_order(g, c).is_some_and(|o| o.order_type == OrderType::ORDER_CONSTRUCT && o.data1 >= 0 && g.d.buildings[BuildingType::from_usize(o.data1 as usize)].guard_unit.is_some_and(|u| g.d.units[u].city_guard > rank));
        if !building_fighter && !fortifying && !crate::ext::city_locked(g, c) {
            if let Some(f) = crate::ext::defence_demand(g, c, None) {
                crate::trace!(g, p, "{}: {} first (lost {} -> {} by the stacks in sight in {} turns)", g.cities[c].name, g.d.buildings[f.building].base.type_, f.lost, f.lost_with, f.eta);
                g.tel_decision(p, "production", &g.d.buildings[f.building].base.type_, "fortify_switch", 0, String::new);
                dlog::production_starts();
                dlog::production(g, p, c, Choice::Construct(f.building), "fortify_switch");
                push(g, c, Choice::Construct(f.building), Writer::Emergency);
            }
        }
    }
}

/// What city `c` builds next: [`decide`] for a directly ruled city, its governor's choice
/// (`governor::decide`, docs/GOVERNORS.md) for a governed one.
fn decide_city(ai: &Ai, g: &Game, c: CityId) -> Option<(Choice, &'static str)> {
    if g.city_is_governed(c) {
        crate::governor::decide(g, c)
    } else {
        decide(ai, g, c)
    }
}

/// Would clearing city `c`'s queue get a defence: does [`decide_city`] put a fighter first, or the
/// guards' upgrade the forecasts put before the soldier (`fortify.rs`) that the city is not
/// building already? ([`decide_city`] does not read the queue.)
fn switch_gets_defence(ai: &Ai, g: &Game, c: CityId) -> bool {
    match decide_city(ai, g, c) {
        Some((Choice::Train(u, _), _)) => g.d.units[u].attack_rating() > 0,
        Some((Choice::Construct(b), why)) => (why == "fortify_building" || why == "governor_fortify") && !own_order(g, c).is_some_and(|o| o.order_type == OrderType::ORDER_CONSTRUCT && o.data1 == b.i()),
        _ => false,
    }
}

/// May city `c` build `b` when asked for anything at all ([`fallback`])? A governed city's wonders
/// and palaces are the player's empire orders (docs/GOVERNORS.md).
fn may_build(g: &Game, c: CityId, b: BuildingType) -> bool {
    building_allowed(g, c, b) && g.city_can_construct(c, b, false, false, false) && !(g.city_is_governed(c) && g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i()))
}

/// Has city `c` no building left to build ([`may_build`])? Only units and processes are left to it.
pub(crate) fn nothing_to_build(g: &Game, c: CityId) -> bool {
    !g.d.buildings.keys().any(|b| may_build(g, c, b))
}

/// Last resort when the priority list found nothing: the cheapest useful building, else a worker,
/// else a land unit the treasury can carry, else any process. An AI's city with none of these builds
/// nothing this turn (the rules ask again every turn): its garrison has its quota, or the list would
/// have asked for it, and one more soldier an empire cannot pay for takes the gold of the research
/// that would open a building or a process, for as long as the city stays without one.
fn fallback(g: &Game, c: CityId) -> Option<Choice> {
    let d = g.d;
    let mut best: Option<(BuildingType, i32)> = None;
    for b in d.buildings.keys() {
        if !may_build(g, c, b) {
            continue;
        }
        let turns = g.city_production_turns_left_building(c, b, 0);
        if best.map_or(true, |(_, t)| turns < t) {
            best = Some((b, turns));
        }
    }
    if let Some((b, _)) = best {
        return Some(Choice::Construct(b));
    }
    // Nothing left to build: workers (they pay for themselves) before more soldiers.
    let p = g.cities[c].owner;
    let land = Land::at(g, p, g.city_plot(c));
    if count_workers(g, p, &land) < 2 * land.num_cities(g, p) {
        if let Some(u) = best_unit(g, c, Role::Worker) {
            return Some(Choice::Train(u, UnitAIType::UNITAI_WORKER));
        }
    }
    // Field units (they hunt and campaign) rather than garrisons. When the treasury cannot carry
    // more, a human's governed city, which must have an order, trains the strongest one (support
    // costs the same for any unit); so does a barbarian city its list gave nothing, whose units cost
    // it nothing.
    let afford = crate::economy::can_afford_unit(g, p, true, civ_enemies_at_war(g, p)) && !crate::finance::economy_army_full(g, p);
    if afford || g.players[p].human || g.player_is_barbarian(p) {
        let unit = if afford { best_unit(g, c, Role::Attack) } else { strongest_unit(g, c, Role::Attack) };
        if let Some(u) = unit {
            return Some(Choice::Train(u, UnitAIType::UNITAI_ATTACK));
        }
        if let Some(u) = best_unit(g, c, Role::Defense) {
            return Some(Choice::Train(u, UnitAIType::UNITAI_CITY_DEFENSE));
        }
    }
    d.processes.keys().find(|&pr| g.city_can_maintain(c, pr, false)).map(Choice::Maintain)
}

/// Are some of our field units standing next to a hostile city (a siege under way)?
fn besieging(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.players[p].units.iter().any(|&u| {
        let unit = &g.units[u];
        if !matches!(unit.ai_type, Some(UnitAIType::UNITAI_ATTACK) | Some(UnitAIType::UNITAI_ATTACK_CITY)) {
            return false;
        }
        (0..DirectionType::NUM).any(|dir| {
            g.plot_direction(unit.x, unit.y, DirectionType::from_usize(dir))
                .and_then(|q| g.map.plots[q].plot_city)
                .is_some_and(|c| g.at_war(team, g.players[g.cities[c].owner].team))
        })
    })
}

/// Whether city guard `u` counts as a defender by head: at half its HP or more. A conquered
/// city's squad (at `GUARD_CONQUEST_HP_PERCENT`) and a mustered guard (at `GUARD_MUSTER_HP_PERCENT`)
/// count once they have healed (docs/SIEGES.md); their power counts as it is.
pub fn guard_counts(g: &Game, u: UnitId) -> bool {
    g.units[u].damage * 2 <= g.d.defines.max_hit_points
}

/// City `c`'s guards that count as defenders by head ([`guard_counts`]).
pub fn counted_guards(g: &Game, c: CityId) -> i32 {
    g.city_guard_units(c).into_iter().filter(|&u| guard_counts(g, u)).count() as i32
}

/// Our units on the city plot able to defend it, their summed defense power, and how many of them
/// are soldiers (no city guard). The count and the power include the city's guards (docs/SIEGES.md;
/// the owner's rule: the garrison quota counts them), a guard's power grown by the city's
/// defence as a battle grows it; a weak guard ([`guard_counts`]) adds its power but no head.
pub fn garrison(g: &Game, p: PlayerId, plot: PlotIdx) -> (i32, i32, i32) {
    let mut n = 0;
    let mut power = 0;
    let mut soldiers = 0;
    for &u in &g.map.plots[plot].units {
        let unit = &g.units[u];
        // (A Caravan is no defender: in a route it moves by the rules, else it is bound for one.)
        if unit.owner != p || g.unit_is_caravan(u) {
            continue;
        }
        let info = &g.d.units[unit.unit_type];
        if !info.fights() {
            continue;
        }
        if matches!(unit.ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER) | Some(UnitAIType::UNITAI_CITY_SPECIAL)) || info.only_defensive {
            if g.unit_is_city_guard(u) {
                n += i32::from(guard_counts(g, u));
                power += crate::view::defense_power(g, u) * (100 + g.unit_guard_growth(u)) / 100;
            } else {
                n += 1;
                soldiers += 1;
                power += crate::view::defense_power(g, u);
            }
        }
    }
    (n, power, soldiers)
}

/// Summed attack power of enemy units within `range` plots, fog included
/// ([`crate::view::known_threat`]).
pub fn local_threat(g: &Game, p: PlayerId, plot: PlotIdx, range: i32) -> i32 {
    let team = g.players[p].team;
    let (x, y) = g.map.xy(plot);
    let mut threat = 0;
    for dx in -range..=range {
        for dy in -range..=range {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            for &u in &g.map.plots[q].units {
                if !crate::view::known_threat(g, p, u) {
                    continue;
                }
                let ut = g.units[u].owner;
                let their_team = g.players[ut].team;
                // Animals cannot enter owned land: no threat to a city.
                if g.d.units[g.units[u].unit_type].animal {
                    continue;
                }
                // (A seal's guard stays on its site.)
                if their_team != team && g.at_war(team, their_team) && !g.doom_unit_guards(u) {
                    // Nearer units weigh more (distance 1: full, 3: a third).
                    let dist = dx.abs().max(dy.abs()).max(1);
                    threat += crate::view::attack_power(g, u) * (range + 1 - dist) / range;
                }
            }
        }
    }
    threat
}

/// A revealed barbarian lair or a (non-animal) barbarian unit within `range` plots.
pub fn barbarians_near(g: &Game, p: PlayerId, plot: PlotIdx, range: i32) -> bool {
    let team = g.players[p].team;
    // Barbarians we are at peace with (the Clan of Embers, Charadon's Doviello) count too: their
    // garrison term holds the defenders that keep the Clan's cities from its rivals (docs/AI_LOG.md,
    // "Allied barbarians no longer counted as a threat"). Raiders in sight count, not only lairs:
    // a quota from lairs and towns alone lost cities to the barbarians, and one from a per-city
    // record of the raiders seen cost research for no city saved (docs/AI_LOG.md, "Garrison
    // quota from lasting threats only", "Garrison quota from a record of threats seen").
    let (x, y) = g.map.xy(plot);
    for dx in -range..=range {
        for dy in -range..=range {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            let pl = &g.map.plots[q];
            if pl.revealed[team] && pl.improvement_type.is_some_and(|i| g.d.improvements[i].spawn_unit_type.is_some_and(|u| !g.d.units[u].animal)) {
                return true;
            }
            // Units: fog included (`view::known_threat`), a seal's guards on their site left out.
            if pl.units.iter().any(|&u| g.unit_is_barbarian(u) && !g.d.units[g.units[u].unit_type].animal && crate::view::known_threat(g, p, u) && !g.doom_unit_guards(u)) {
                return true;
            }
        }
    }
    false
}

/// The peacetime army target of `decide` (step 8): attackers for `n_cities` cities and the
/// leader's military flavour.
fn army_target_for(n_cities: i32, mil_flavor: i32) -> i32 {
    n_cities * (2 + mil_flavor / 5) / 2 + 1
}

/// Player `p`'s peacetime army target (step 8 of `decide`, before war, finances and
/// affordability adjust it).
pub(crate) fn army_target(g: &Game, p: PlayerId) -> i32 {
    let d = g.d;
    let mil_flavor = match (g.players[p].personality_type, d.ty::<FlavorType>("FLAVOR_MILITARY")) {
        (Some(l), Some(f)) => d.leader_heads[l].flavor_value[f],
        _ => 0,
    };
    army_target_for(g.players[p].cities.len() as i32, mil_flavor)
}

/// A barbarian lair (an improvement that spawns non-animal units) within `range` plots: the
/// lasting part of [`barbarians_near`].
pub fn barbarian_lair_near(g: &Game, p: PlayerId, plot: PlotIdx, range: i32) -> bool {
    let team = g.players[p].team;
    let (x, y) = g.map.xy(plot);
    for dx in -range..=range {
        for dy in -range..=range {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            let pl = &g.map.plots[q];
            if pl.revealed[team] && pl.improvement_type.is_some_and(|i| g.d.improvements[i].spawn_unit_type.is_some_and(|u| !g.d.units[u].animal)) {
                return true;
            }
        }
    }
    false
}

/// The second defender after turn 30: in the capital, and in a city near barbarians (a lair
/// within 4 plots; barbarian units in sight there unless the garrison holds them,
/// [`crate::oracle::garrison_holds`]).
pub(crate) fn second_defender_wanted(g: &Game, p: PlayerId, c: CityId, plot: PlotIdx, defenders: i32, threat: i32, defense: i32) -> bool {
    g.game_turn() > 30
        && defenders < 2
        && (g.city_is_capital(c) || barbarian_lair_near(g, p, plot, 4) || !crate::oracle::garrison_holds(g, p, plot, threat, defense) && barbarians_near(g, p, plot, 4))
}

pub fn count_ai(g: &Game, p: PlayerId, unit_ai: UnitAIType) -> i32 {
    let pl = &g.players[p];
    pl.ai_num_ai_units[unit_ai] + pl.ai_num_train_ai_units[unit_ai]
}

/// Our mages, alive and in training: not the priests that march with a stack, which have a war
/// wizard's AI while they do (`magic::join_stack`).
pub fn count_mages(g: &Game, p: PlayerId) -> i32 {
    let priests = g.players[p].units.iter().filter(|&&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_WARWIZARD) && crate::magic::healer(g, u)).count() as i32;
    count_ai(g, p, UnitAIType::UNITAI_MAGE) + count_ai(g, p, UnitAIType::UNITAI_WARWIZARD) - priests
}

/// Our missionaries of religion `r`, alive and in training. A disciple spreads its own religion
/// only: one of another religion, which [`crate::units::missionary`] holds in place once our
/// cities have that religion, is none to wait for (docs/AI_LOG.md, "Priests for the armies").
pub(crate) fn missionaries_of(g: &Game, p: PlayerId, r: ReligionType) -> i32 {
    let pl = &g.players[p];
    let missionary = UnitAIType::UNITAI_MISSIONARY;
    let spreads = |u: UnitType| g.d.units[u].religion_spreads[r] > 0;
    let alive = pl.units.iter().filter(|&&u| g.units[u].ai_type == Some(missionary) && spreads(g.units[u].unit_type)).count();
    // (By the order's own unit AI: a disciple ordered as a defender is none.)
    let training = pl
        .cities
        .iter()
        .flat_map(|&c| g.cities[c].order_queue.iter())
        .filter(|o| o.order_type == OrderType::ORDER_TRAIN && o.data2 == missionary.i() && spreads(UnitType::from_usize(o.data1 as usize)))
        .count();
    (alive + training) as i32
}

/// A priest for the armies of `attackers` field units, asked for at war: one and one more for
/// every ten attackers, two at most (ad hoc, after the war wizards' `1 + attackers / 10` in
/// `casters::production`). Not part of the caster corps: a priest needs neither mana nor three
/// cities.
fn priest(g: &Game, c: CityId, attackers: i32) -> Option<Choice> {
    let d = g.d;
    let pl = &g.players[g.cities[c].owner];
    let alive = pl.units.iter().filter(|&&u| role_ok(d, &d.units[g.units[u].unit_type], Role::Priest)).count() as i32;
    if alive + pl.ai_num_train_ai_units[UnitAIType::UNITAI_MEDIC] >= (1 + attackers / 10).min(2) {
        return None;
    }
    best_unit(g, c, Role::Priest).map(|u| Choice::Train(u, UnitAIType::UNITAI_MEDIC))
}

/// The unit AI of a healer (`UNITAI_MEDIC`: a priest) upgraded to `to`, where it changes: a Paladin,
/// an Eidolon or a Druid fights in the army. An upgrade keeps the old unit's AI
/// (`Game::unit_upgrade`), and as a healer it would stay behind as a caster. (Marching with a stack it
/// has a war wizard's, `magic::join_stack`.) A high priest, still a divine caster, keeps it.
pub(crate) fn soldier_from_healer(d: &GameData, from: Option<UnitAIType>, to: UnitType) -> Option<UnitAIType> {
    let info = &d.units[to];
    (matches!(from, Some(UnitAIType::UNITAI_MEDIC) | Some(UnitAIType::UNITAI_WARWIZARD)) && !divine(d, info) && role_ok(d, info, Role::Attack)).then_some(UnitAIType::UNITAI_ATTACK)
}

/// Land our workers walk without a ship: one landmass, with those a Causeway or (for a team with
/// Ferries) a strait joins to it. No worker of the AI crosses the sea, so workers and the need for
/// them are counted on each apart. `None`: all our cities stand on one, and everything counts.
pub(crate) struct Land(Option<Vec<AreaId>>);

impl Land {
    /// The land of `p` that plot `at` lies on.
    pub(crate) fn at(g: &Game, p: PlayerId, at: PlotIdx) -> Land {
        let cities = &g.players[p].cities;
        let area = |c: CityId| g.map.plots[g.city_plot(c)].area;
        if cities.windows(2).all(|w| area(w[0]) == area(w[1])) {
            return Land(None);
        }
        let mut areas: Vec<AreaId> = Vec::new();
        if !g.plot_is_water(at) {
            areas.extend(g.map.plots[at].area);
        }
        let ferries = g.team_strait_crossing(g.players[p].team);
        if ferries || g.map_has_land_bridges() {
            let mut seen = vec![false; g.map.num_plots()];
            seen[at.idx()] = true;
            let mut next = vec![at];
            while let Some(q) = next.pop() {
                if !g.plot_is_water(q) {
                    if let Some(a) = g.map.plots[q].area.filter(|a| !areas.contains(a)) {
                        areas.push(a);
                    }
                }
                let (x, y) = g.map.xy(q);
                for dir in 0..DirectionType::NUM {
                    let Some(r) = g.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
                    if !seen[r.idx()] && (!g.plot_is_water(r) || g.plot_is_land_bridge(r) || ferries && g.plot_is_strait(r)) {
                        seen[r.idx()] = true;
                        next.push(r);
                    }
                }
            }
            if cities.iter().all(|&c| area(c).is_some_and(|a| areas.contains(&a))) {
                return Land(None);
            }
        }
        Land(Some(areas))
    }

    /// Each land with a city of `p`, in the order of its cities (one, holding everything, for a
    /// player without cities).
    pub(crate) fn all(g: &Game, p: PlayerId) -> Vec<Land> {
        let mut lands: Vec<Land> = Vec::new();
        for &c in &g.players[p].cities {
            let q = g.city_plot(c);
            if !lands.iter().any(|l| l.holds(g, q)) {
                lands.push(Land::at(g, p, q));
            }
        }
        if lands.is_empty() {
            lands.push(Land(None));
        }
        lands
    }

    /// Whether plot `q` is on it: of the water, what lies next to it (a worker on a Causeway).
    pub(crate) fn holds(&self, g: &Game, q: PlotIdx) -> bool {
        let Some(areas) = &self.0 else { return true };
        if g.plot_is_water(q) {
            return areas.iter().any(|&a| g.plot_is_adjacent_to_area(q, a));
        }
        g.map.plots[q].area.is_some_and(|a| areas.contains(&a))
    }

    /// The cities of `p` on it.
    pub(crate) fn num_cities(&self, g: &Game, p: PlayerId) -> i32 {
        g.players[p].cities.iter().filter(|&&c| self.holds(g, g.city_plot(c))).count() as i32
    }
}

/// Our workers on `land`, with those in training in its cities.
pub(crate) fn count_workers(g: &Game, p: PlayerId, land: &Land) -> i32 {
    let worker = UnitAIType::UNITAI_WORKER;
    if land.0.is_none() {
        return count_ai(g, p, worker);
    }
    let pl = &g.players[p];
    let alive = pl.units.iter().filter(|&&u| g.units[u].ai_type == Some(worker) && g.unit_plot_opt(u).is_some_and(|q| land.holds(g, q))).count();
    let training = pl
        .cities
        .iter()
        .filter(|&&c| land.holds(g, g.city_plot(c)))
        .flat_map(|&c| g.cities[c].order_queue.iter())
        .filter(|o| o.order_type == OrderType::ORDER_TRAIN && o.data2 == worker.i())
        .count();
    (alive + training) as i32
}

/// The workers `land` needs (step 6 of `decide`): up to one per city there (capped at two early),
/// plus one for every four unimproved worked plots, capped at `n_cities + 2` so workers do not
/// starve the early field army.
pub(crate) fn worker_target(g: &Game, p: PlayerId, land: &Land) -> i32 {
    let n_cities = land.num_cities(g, p);
    (n_cities.min(2) + (unimproved_worked_plots(g, p, land) + 2) / 4).min(n_cities + 2).max(1)
}

/// Can our workers build anything useful yet (an improvement or route whose tech we have)?
pub fn has_worker_builds(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.d.builds.iter().any(|b| (b.improvement.is_some() || b.route.is_some()) && b.tech_prereq.map_or(true, |t| g.team_is_has_tech(team, Some(t))))
}

/// Water areas directly adjacent to city `c` (where a Work Boat trained in `c` can sail).
pub(crate) fn city_sea_areas(g: &Game, c: CityId) -> Vec<AreaId> {
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let mut areas = Vec::new();
    for dir in 0..DirectionType::NUM {
        if let Some(q) = g.plot_direction(cx, cy, DirectionType::from_usize(dir)) {
            if g.plot_is_water(q) {
                if let Some(a) = g.map.plots[q].area {
                    if !areas.contains(&a) {
                        areas.push(a);
                    }
                }
            }
        }
    }
    areas
}

/// Whether owned water plot `q` holds a revealed unimproved resource that `p` can improve with a
/// sea build now, for something: a resource of no use to it (Fish where food is ignored) counts only
/// by the yields its improvement gives a city of ours (as `workers::improvement_value`, by which the
/// boat picks its job).
fn is_unimproved_sea_resource(g: &Game, p: PlayerId, team: TeamId, q: PlotIdx) -> bool {
    let d = g.d;
    let plot = &g.map.plots[q];
    if plot.owner != Some(p) || plot.improvement_type.is_some() || !g.plot_is_water(q) {
        return false;
    }
    let Some(bonus) = plot.bonus_type else { return false };
    if d.bonuses[bonus].tech_reveal.is_some_and(|t| !g.team_is_has_tech(team, Some(t))) {
        return false;
    }
    let useless = g.player_bonus_is_useless(p, bonus);
    if useless && !plot.working_city.is_some_and(|c| g.cities[c].owner == p) {
        return false;
    }
    let pays = |imp: ImprovementType| {
        !useless
            || [YieldType::YIELD_FOOD, YieldType::YIELD_PRODUCTION, YieldType::YIELD_COMMERCE]
                .into_iter()
                .any(|y| !(y == YieldType::YIELD_FOOD && g.players[p].ignore_food) && g.plot_calculate_improvement_yield_change(q, imp, y, Some(p), false, false) > 0)
    };
    d.builds.iter_enumerated().any(|(b, info)| {
        info.improvement.is_some_and(|imp| d.improvements[imp].improvement_bonus[bonus].bonus_trade && pays(imp)) && g.player_can_build(p, q, b, false)
    })
}

/// Water resources in this city's radius (our borders) that a work boat could improve now.
pub fn sea_resources_unimproved(g: &Game, c: CityId) -> i32 {
    let p = g.cities[c].owner;
    let team = g.players[p].team;
    let mut n = 0;
    for i in 0..NUM_CITY_PLOTS {
        if let Some(q) = g.city_index_plot(c, i) {
            if is_unimproved_sea_resource(g, p, team, q) {
                n += 1;
            }
        }
    }
    n
}

/// The plots a Work Boat trained in city `c` can sail to (`workers::worker`): water in our range,
/// ours, nobody's or a team's whose borders are open to us and who is not at war with us, no terrain
/// a Work Boat cannot enter (the ocean) unless ours, and no diagonal step between two land plots;
/// and our own cities, which ships pass through.
pub(crate) fn work_boat_waters(g: &Game, c: CityId) -> Vec<bool> {
    let d = g.d;
    let team = g.players[g.cities[c].owner].team;
    let boats: Vec<UnitType> = d.units.keys().filter(|&u| d.units[u].worker && d.units[u].domain_type == Some(DomainType::DOMAIN_SEA)).collect();
    let sails = |q: PlotIdx| {
        if !g.plot_is_water(q) {
            return g.map.plots[q].plot_city.is_some_and(|k| g.players[g.cities[k].owner].team == team);
        }
        if g.plot_is_impassable(q) || g.plot_is_land_bridge(q) || !g.plot_in_sea_range(team, q) {
            return false;
        }
        let owner = g.plot_get_team(q);
        if owner == Some(team) {
            return true;
        }
        if owner.is_some_and(|t| g.at_war(team, t) || !(g.team_is_friendly_territory(team, Some(t)) || g.team_is_open_borders(team, t))) {
            return false;
        }
        g.map.plots[q].terrain_type.map_or(true, |t| {
            boats.iter().any(|&u| !d.units[u].terrain_impassable[t] || d.units[u].terrain_passable_tech[t].is_some_and(|tech| g.team_is_has_tech(team, Some(tech))))
        })
    };
    let mut seen = vec![false; g.map.num_plots()];
    let mut next = vec![g.city_plot(c)];
    while let Some(q) = next.pop() {
        let (x, y) = g.map.xy(q);
        for dir in 0..DirectionType::NUM {
            let Some(r) = g.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
            if seen[r.idx()] || !sails(r) {
                continue;
            }
            // The rules' step test for ships (`Game::path_valid_step`).
            let (rx, ry) = g.map.xy(r);
            let land = |at: Option<PlotIdx>| at.is_some_and(|k| !g.plot_is_water(k));
            if g.plot_is_water(q) && g.plot_is_water(r) && land(g.map.plot_xy(x, ry)) && land(g.map.plot_xy(rx, y)) {
                continue;
            }
            seen[r.idx()] = true;
            next.push(r);
        }
    }
    seen
}

/// Owned unimproved water resources a Work Boat trained in city `c` can sail to
/// ([`work_boat_waters`]), including ring-3+ coastal/ocean resources and resources of other cities
/// sharing that sea.
pub fn sea_resources_unimproved_reachable(g: &Game, c: CityId) -> i32 {
    let areas = city_sea_areas(g, c);
    if areas.is_empty() {
        return 0;
    }
    let p = g.cities[c].owner;
    let team = g.players[p].team;
    let resources: Vec<PlotIdx> = g
        .map
        .plot_ids()
        .filter(|&q| g.map.plots[q].area.is_some_and(|a| areas.contains(&a)) && is_unimproved_sea_resource(g, p, team, q))
        .collect();
    if resources.is_empty() {
        return 0;
    }
    let waters = work_boat_waters(g, c);
    resources.iter().filter(|q| waters[q.idx()]).count() as i32
}

/// Does the owner of city `c` need one more Work Boat on the waters it sails from there: fewer
/// boats of ours float on them ([`work_boat_waters`]) or are in training in ports on them than there
/// are resources to improve, at most one a city of ours (two with one city)? A boat on another sea
/// or a lake does nothing for this one.
pub(crate) fn work_boat_wanted(g: &Game, c: CityId) -> bool {
    let p = g.cities[c].owner;
    let pl = &g.players[p];
    let need = sea_resources_unimproved_reachable(g, c).min((pl.cities.len() as i32).max(2));
    // (Enough boats nowhere: no need to ask where they are.)
    let boat = UnitAIType::UNITAI_WORKER_SEA;
    if need <= 0 || count_ai(g, p, boat) < need {
        return need > 0;
    }
    let waters = work_boat_waters(g, c);
    let here = |q: PlotIdx| waters[q.idx()] || q == g.city_plot(c);
    let alive = pl.units.iter().filter(|&&u| g.units[u].ai_type == Some(boat) && g.unit_plot_opt(u).is_some_and(here)).count();
    let training = pl
        .cities
        .iter()
        .filter(|&&o| here(g.city_plot(o)))
        .flat_map(|&o| g.cities[o].order_queue.iter())
        .filter(|o| o.order_type == OrderType::ORDER_TRAIN && o.data2 == boat.i())
        .count();
    ((alive + training) as i32) < need
}

/// Plots of `land` worked by our cities that have no improvement or lie in ruins (a measure of worker demand). Plots no
/// known build improves yet count too: the worker that waits for the tech is the one ready the
/// turn it comes (docs/AI_LOG.md, "Worker demand only where a build is possible now").
pub(crate) fn unimproved_worked_plots(g: &Game, p: PlayerId, land: &Land) -> i32 {
    let mut n = 0;
    for &c in &g.players[p].cities {
        for i in 0..NUM_CITY_PLOTS {
            if i == CITY_HOME_PLOT || !g.cities[c].working_plot[i] {
                continue;
            }
            if let Some(q) = g.city_index_plot(c, i) {
                let plot = &g.map.plots[q];
                // A plot with mana takes no improvement (`ffh_core::mana`).
                let mana = plot.bonus_type.is_some_and(|b| crate::mana::is_mana(g.d, b));
                if !crate::workers::improved(g, q) && plot.plot_type != PlotType::PLOT_OCEAN && !mana && land.holds(g, q) {
                    n += 1;
                }
            }
        }
    }
    n
}

/// Buildings the AI never builds by itself: a new palace (moves the capital; the capital that lost
/// its own to an Earthquake or a fire may build it again), buildings with
/// no effect but a cost the generic valuation cannot see the downside of.
pub(crate) fn building_allowed(g: &Game, c: CityId, b: BuildingType) -> bool {
    let info = &g.d.buildings[b];
    if info.capital {
        // Only if we have lost our palace: the capital, or the building in it (the city stays the
        // capital then).
        let stands = |cap: CityId| g.d.buildings.keys().any(|k| g.d.buildings[k].capital && g.city_num_building(cap, k) > 0);
        return g.player_get_capital_city(g.cities[c].owner).map_or(true, |cap| cap == c && !stands(cap));
    }
    true
}

pub(crate) fn civ_enemies_at_war(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.teams.keys().any(|t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.at_war(team, t))
}

/// Is `c` in the top third of our cities by production (the best one at least), among those
/// for which `eligible` holds (the cities that could build the item at all: a hero ship needs a
/// coast)? More Naval AI builds world wonders and heroes only there
/// (`CvCityAI::AI_chooseProduction`: `iProductionRank <= max(1, iNumCities / 3)`); the rules let
/// one city at a time build each, so the first empty queue otherwise locks it in. Ties go to the
/// older city, as in `victory::ranked_by_production`.
pub(crate) fn top_production_city(g: &Game, c: CityId, eligible: impl Fn(CityId) -> bool) -> bool {
    let p = g.cities[c].owner;
    let mine = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
    let mut n = 0;
    let mut ahead = 0;
    for &o in &g.players[p].cities {
        if o != c && !eligible(o) {
            continue;
        }
        n += 1;
        let prod = g.city_yield_rate(o, YieldType::YIELD_PRODUCTION);
        if prod > mine || prod == mine && o < c {
            ahead += 1;
        }
    }
    ahead < (n / 3).max(1)
}

/// [`top_production_city`] for wonder `b`, among `c` and the owner's other cities that can build it
/// now (a negative production counted as 0), so the wonder goes where it is finished soonest: an
/// inland city does not keep the Great Lighthouse from the only port with a Lighthouse.
pub(crate) fn top_wonder_city(g: &Game, c: CityId, b: BuildingType) -> bool {
    let p = g.cities[c].owner;
    let pace = |o: CityId| g.city_yield_rate(o, YieldType::YIELD_PRODUCTION).max(0);
    let mine = pace(c);
    let rivals: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&o| o != c && g.city_can_construct(o, b, false, false, false)).collect();
    let n = rivals.len() as i32 + 1;
    let ahead = rivals.iter().filter(|&&o| pace(o) > mine || pace(o) == mine && o < c).count() as i32;
    ahead < (n / 3).max(1)
}

/// Is `p` on a war footing: at war with a civilization, preparing one, or with a lifeboat to take
/// in the ending (`ending.rs`)?
pub(crate) fn war_footing(g: &Game, p: PlayerId) -> bool {
    civ_enemies_at_war(g, p) || crate::diplomacy::preparing_target(g, g.players[p].team).is_some() || crate::ending::musters(g, p)
}

/// The field army of `p`, alive and in training: attackers, city attackers and siege engines.
pub(crate) fn field_army(g: &Game, p: PlayerId) -> i32 {
    count_ai(g, p, UnitAIType::UNITAI_ATTACK) + count_ai(g, p, UnitAIType::UNITAI_ATTACK_CITY) + count_ai(g, p, UnitAIType::UNITAI_COLLATERAL)
}

/// A world wonder (one in the world, `isWorldWonderClass`).
pub(crate) fn is_world_wonder(d: &GameData, b: BuildingType) -> bool {
    d.buildings[b].building_class_type.is_some_and(|k| ffh_core::utils::is_world_wonder_class(d, k))
}

/// The owner cannot pay for more: research slider pushed down to cover costs.
pub fn financial_trouble(g: &Game, p: PlayerId) -> bool {
    g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH) && crate::economy::spend_pct(g, p) < 40 && g.players[p].cities.len() > 1
}

/// City state used by the decision.
struct Ctx {
    p: PlayerId,
    n_cities: i32,
    capital: bool,
    pop: i32,
    threat: i32,
    /// The garrison with the city's guards, and its soldiers (no guard).
    defenders: i32,
    soldiers: i32,
    defense: i32,
    food_surplus: i32,
    production: i32,
    happy_room: i32,
    at_war: bool,
    broke: bool,
    /// One more military unit is affordable (see `economy::can_afford_unit`).
    afford: bool,
}

/// The AI's own production choice for city `c` (the ladder of a directly ruled city), and why. In
/// a governed city it is what the AI would want there, and `governor::turn` places what of it is
/// an empire order; there the ladder stops at a step the governor owns only where the governor
/// will do it: its garrison quota is the governor's (`governor::garrison_need`), and a step that
/// asks for one particular ordinary building or for a process passes (the governor builds what
/// opens units, `governor::unit_building`).
pub(crate) fn decide(ai: &Ai, g: &Game, c: CityId) -> Option<(Choice, &'static str)> {
    dlog::production_starts();
    let d = g.d;
    let city = &g.cities[c];
    let governed = g.city_is_governed(c);
    // In a governed city, a hook's request for an ordinary building or a process is the governor's
    // to make (neither can be an empire order).
    let governor_builds = |choice: &Choice| {
        governed
            && match *choice {
                Choice::Construct(b) => !g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i()),
                Choice::Maintain(_) => true,
                _ => false,
            }
    };
    let p = city.owner;
    let pl = &g.players[p];
    let plot = g.city_plot(c);
    let barbarian = g.player_is_barbarian(p);
    let leader = pl.personality_type.map(|l| &d.leader_heads[l]);
    let (defenders, defense, soldiers) = garrison(g, p, plot);
    let ctx = Ctx {
        p,
        n_cities: pl.cities.len() as i32,
        capital: g.city_is_capital(c),
        pop: city.population,
        threat: local_threat(g, p, plot, 3),
        defenders,
        soldiers,
        defense,
        food_surplus: g.city_yield_rate(c, YieldType::YIELD_FOOD) - g.city_food_consumption(c, false, 0),
        production: g.city_yield_rate(c, YieldType::YIELD_PRODUCTION),
        happy_room: g.city_happy_level(c) - g.city_unhappy_level(c, 0),
        at_war: war_footing(g, p),
        broke: financial_trouble(g, p),
        afford: false,
    };
    let ctx = Ctx { afford: crate::economy::can_afford_unit(g, p, true, ctx.at_war), ..ctx };
    crate::trace!(g, p, "{}: threat {} defenders {} ({}) food {:+} prod {} happy {}", city.name, ctx.threat, ctx.defenders, ctx.defense, ctx.food_surplus, ctx.production, ctx.happy_room);
    if ctx.threat > 0 && crate::trace_on(p) {
        let (x, y) = g.map.xy(plot);
        for dx in -3..=3 {
            for dy in -3..=3 {
                let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
                for &u in &g.map.plots[q].units {
                    if g.units[u].owner != p {
                        crate::trace!(g, p, "   threat unit {} owner {:?} at ({},{}) impr {:?} visible {}", d.units[g.units[u].unit_type].base.type_, g.units[u].owner, dx, dy, g.map.plots[q].improvement_type.map(|i| d.improvements[i].base.type_.clone()), g.plot_is_visible(q, pl.team));
                    }
                }
            }
        }
    }
    let flavor = |name: &str| match (leader, d.ty::<FlavorType>(name)) {
        (Some(l), Some(f)) => l.flavor_value[f],
        _ => 0,
    };
    let mil_flavor = flavor("FLAVOR_MILITARY");

    // Garrison quota: one, the capital and threatened cities more, cities near barbarian lairs
    // or barbarians more.
    // A raider in sight the garrison holds adds nothing (`oracle::garrison_holds`). Placement's quota is
    // smaller (`units::garrison_quota`: what can strike the city next turn): a defender trained
    // for a raider only in sight may walk to a city under attack while this one trains another.
    // Kept on purpose (docs/AI_LOG.md, "One garrison quota for production and placement").
    let held = crate::oracle::garrison_holds(g, p, plot, ctx.threat, ctx.defense);
    let mut needed = 1 + i32::from(ctx.capital && (ctx.n_cities > 1 || g.game_turn() > 30)) + i32::from(ctx.threat > 0 && !held);
    if barbarian_lair_near(g, p, plot, 3) || !held && barbarians_near(g, p, plot, 3) {
        needed += 1;
    }
    // The rival civilizations near this city (war, hostility, power; defense.rs): at war the
    // front holds more and the interior fewer than a flat one more in every city (the rule before
    // round 7e, switch `RIVAL_DEFENSE` off).
    let rival = crate::defense::rival_defenders(g, c);
    needed += rival;
    // A defensive leader: no FFH2 0.41 leader has `iAIValueDefense` above 100 (61 at 100, one
    // at 70), so this term never fires with the vendored data.
    if let Some(l) = leader {
        if l.ai_value_defense > 100 && ctx.n_cities > 3 {
            needed += 1;
        }
    }
    // A governed city's garrison is its governor's: the ladder asks for the defenders it trains.
    // Otherwise a probe's garrison (probes.rs): one defender for the Rush and the Expand, a
    // multiple for the Turtle. (Asked only where its answer is used, so the `override` firing
    // is counted once.)
    needed = if governed {
        crate::governor::garrison_need(g, c, ctx.threat, held)
    } else {
        crate::ext::garrison_quota(g, p, needed, true)
    };

    // 1. Missing or overwhelmed garrison.
    // Fortified defenders in a city fight at about 1.5x their strength. (Overwhelmed: the
    // head-count cap counts soldiers only: guards that meet the quota still get soldiers beside
    // them under a threat above their power. Guards cannot heal while besieged, so a city with
    // zero real soldiers facing a band of half its guard defense trains a soldier before the
    // guards are ground down.)
    let guards_exposed = ctx.threat > 0 && ctx.soldiers == 0 && ctx.threat * 2 >= ctx.defense;
    if ctx.defenders == 0 || guards_exposed || (ctx.threat > 0 && ctx.defense * 3 / 2 < ctx.threat && ctx.soldiers < needed + 2) {
        if let Some(u) = best_unit(g, c, Role::Defense) {
            // The guards' upgrade before the soldier where the forecasts say it holds better
            // (`fortify.rs`: Layer 1's `lost` with each, at the arrival of the stacks in sight).
            if let Some(f) = crate::ext::defence_demand(g, c, Some(u)) {
                return Some((Choice::Construct(f.building), "fortify_building"));
            }
            return Some((Choice::Train(u, UnitAIType::UNITAI_CITY_DEFENSE), "garrison"));
        }
    }
    if barbarian {
        return best_unit(g, c, Role::Attack).map(|u| (Choice::Train(u, UnitAIType::UNITAI_ATTACK), "barbarian"));
    }

    // (Counted on this city's land: no worker crosses the sea.)
    let land = Land::at(g, p, plot);
    let workers = count_workers(g, p, &land);
    let can_improve = has_worker_builds(g, p);

    // Threats the garrison can hold (lair guards next door, say) do not stop expansion.
    let safe = ctx.threat * 2 <= ctx.defense;

    // 2. The first worker, once workers have something to do.
    if workers == 0 && can_improve && safe && (ctx.pop >= 2 || ctx.food_surplus <= 1) {
        if let Some(u) = best_unit(g, c, Role::Worker) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_WORKER), "first_worker"));
        }
    }

    // The garrison ordered from outside, or that of a city that decides a war (grand_plan.rs).
    if crate::grand_plan::garrison_short(g, c) {
        if let Some(u) = best_unit(g, c, Role::Defense) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_CITY_DEFENSE), "ordered_garrison"));
        }
    }

    // A second defender before more settlers once the barbarians are about.
    if second_defender_wanted(g, p, c, plot, ctx.defenders, ctx.threat, ctx.defense) && !crate::ext::skips_second_defender(g, p) {
        if let Some(u) = best_unit(g, c, Role::Defense) {
            if let Some(f) = crate::ext::defence_demand(g, c, Some(u)) {
                return Some((Choice::Construct(f.building), "fortify_building"));
            }
            return Some((Choice::Train(u, UnitAIType::UNITAI_CITY_DEFENSE), "second_defender"));
        }
    }

    // A victory a few turns away comes before expansion (victory.rs).
    if safe {
        if let Some(choice) = crate::victory::production(g, c, true).filter(|ch| !governor_builds(ch)) { return Some((choice, "victory_soon")); } // victory-pursuit
    }

    // An explorer while much of our landmass is unknown (sites, goody huts, contact with
    // the neighbours).
    if ctx.capital && ctx.threat == 0 && (5..150).contains(&g.game_turn()) && count_ai(g, p, UnitAIType::UNITAI_EXPLORE) == 0 {
        let area = g.map.plots[plot].area;
        if let Some(a) = area {
            let unknown = g.area_get_num_unrevealed_tiles(a, pl.team);
            if unknown * 5 > g.map.areas[a].num_tiles && unknown > 20 {
                if let Some(u) = best_unit(g, c, Role::Explore).or_else(|| best_unit(g, c, Role::Attack)) {
                    if g.city_production_turns_left_unit(c, u, 0) <= 10 {
                        return Some((Choice::Train(u, UnitAIType::UNITAI_EXPLORE), "explorer"));
                    }
                }
            }
        }
    }

    // 3. Settlers while good sites remain in reach.
    let settler = if crate::ext::settlers_allowed(g, p) { crate::expansion::settler_choice(ai, g, c, ctx.p, ctx.threat, ctx.defense) } else { SettlerPlan::No }; // early-expansion
    if let SettlerPlan::Now(choice) = settler {
        return Some((choice, "settler"));
    }
    let ask = crate::ext::CityAsk { c, threat: ctx.threat, at_war: ctx.at_war };
    if let Some(choice) = crate::ext::city_demand(ai, g, &ask, |ch| !governor_builds(ch)) { return Some(choice); } // civ-mechanics, trait-play, the cards (docs/CARDS.md)
    // An assault fleet (transport + attackers) for an overseas enemy city we can take.
    if safe && crate::naval::is_coastal_city(g, c) {
        if let Some(choice) = crate::naval::assault_production(g, c) {
            return Some((choice, "assault_fleet"));
        }
    }
    // warships (warships.rs): warships for a reason (escorts, guards, blockaders), never by count.
    if safe && crate::naval::is_coastal_city(g, c) && ctx.afford {
        if let Some(choice) = crate::warships::production(g, c) {
            return Some((choice, "warship"));
        }
    }
    // A ship for a settler waiting in port; a sea explorer while our land is full and
    // nothing is known across the water.
    if safe && crate::naval::is_coastal_city(g, c) {
        if let Some(q) = crate::naval::settler_waiting(g, p).filter(|&q| !crate::naval::ship_for_settler(ai, g, &mut crate::reach::Flood::default(), p, q)) {
            // (One from this city has to come to that port, and reach a site from there.)
            if let Some(u) = best_unit(g, c, Role::Transport).filter(|&u| crate::naval::new_ship_serves(ai, g, p, u, g.city_plot(c), q)) {
                return Some((Choice::Train(u, UnitAIType::UNITAI_SETTLER_SEA), "settler_ship"));
            }
        }
        // And for an army of ours waiting in a port overseas (stranded.rs) that none of ours can come to.
        if !crate::naval::armies_waiting(g, p).is_empty() {
            if let Some(u) = best_unit(g, c, Role::Transport).filter(|&u| crate::naval::new_ship_for_army(g, p, u, g.city_plot(c))) {
                return Some((Choice::Train(u, UnitAIType::UNITAI_SETTLER_SEA), "army_ship"));
            }
        }
        if count_ai(g, p, UnitAIType::UNITAI_EXPLORE_SEA) == 0
            && crate::naval::home_is_full(g, p)
            && sites::overseas_sites(ai, g, p).is_empty()
            && g.game_turn() % 20 < 10
            && ctx.afford
            && crate::naval::map_unknown(g, pl.team)
        {
            // (None beside a ship like it that found nothing it has a way to.)
            if let Some(u) = best_unit(g, c, Role::SeaExplore).filter(|&u| !crate::naval::no_goal_for_explorer(g, p, u, g.city_plot(c))) {
                return Some((Choice::Train(u, UnitAIType::UNITAI_EXPLORE_SEA), "sea_explorer"));
            }
        }
    }
    // Work boats for sea resources nobody improves yet (including ring-3+ and shared-sea resources).
    if safe {
        if work_boat_wanted(g, c) {
            if let Some(u) = best_unit(g, c, Role::SeaWorker) {
                return Some((Choice::Train(u, UnitAIType::UNITAI_WORKER_SEA), "work_boat"));
            }
        }
    }
    // Growing toward a settler: nothing that ties the city up for long.
    let max_turns = if settler == SettlerPlan::Soon { 12 } else { 50 };

    // FfH tier-2 units need a building in the training city (Archery Range for archers,
    // Training Yard for axemen, ...): build it when it opens a clearly better unit. A governed
    // city's governor builds it (`governor::unit_building`).
    if safe && ctx.pop >= 2 && !governed {
        if let Some(b) = enabler_building(g, c, ctx.threat) {
            return Some((Choice::Construct(b), "unit_enabler"));
        }
    }

    // 4. Extra defenders up to the quota (a broke empire keeps one per city unless threatened).
    // A governed city's quota is its governor's as it stands.
    if !governed {
        let keeps_garrison = crate::ext::keeps_garrison(g, p);
        if ctx.broke && ctx.threat == 0 && !keeps_garrison {
            needed = needed.min(1 + i32::from(ctx.capital));
        }
        if ctx.threat == 0 && !keeps_garrison && !crate::economy::can_afford_defender(g, p, ctx.at_war) {
            needed = needed.min(1 + i32::from(ctx.capital));
        }
        needed += crate::victory::guard(g, c); // victory-pursuit
        needed += crate::ending::guard(g, c);
    }
    if ctx.defenders < needed {
        if let Some(u) = best_unit(g, c, Role::Defense) {
            if let Some(f) = crate::ext::defence_demand(g, c, Some(u)) {
                return Some((Choice::Construct(f.building), "fortify_building"));
            }
            let why = if ctx.defenders >= needed - rival { "rival_defender" } else { "defender_quota" };
            return Some((Choice::Train(u, UnitAIType::UNITAI_CITY_DEFENSE), why));
        }
    }
    // The guards' upgrade against the stacks in sight, the garrison in place (`fortify.rs`). A
    // governed city's governor asks it itself (`governor::decide`).
    if !governed {
        if let Some(f) = crate::ext::defence_demand(g, c, None) {
            return Some((Choice::Construct(f.building), "fortify_building"));
        }
    }
    // A probe's army and buildings (probes.rs).
    if let Some(choice) = crate::ext::military_build(g, c, ctx.threat, |ch| !governor_builds(ch)) {
        return Some(choice);
    }

    // 5. A mobile force to clear barbarian bands and animals near our lands (at least one full
    // squad so bands can be met on equal footing rather than trickled into).
    let attackers = field_army(g, p);
    let squad = g.player_squad_places(p).max(1);
    let min_army = if ctx.broke { (squad - 1).max(1) + ctx.n_cities / 4 } else { squad + ctx.n_cities / 2 };
    // A vassal under the Economy mandate keeps the few field soldiers the finances leave it
    // (`finance::disband_military`): any more would be scrapped as they are trained.
    let army_full = crate::finance::economy_army_full(g, p);
    let min_army = if crate::finance::economy_vassal(g, p) { crate::finance::ECONOMY_FIELD_SOLDIERS } else { min_army };
    if attackers < min_army && !army_full && (ctx.production >= 3 || settler == SettlerPlan::Soon) && (ctx.afford || attackers == 0) {
        if let Some(u) = attacker_unit(g, c, Role::Attack, attackers) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_ATTACK), "barbarian_force"));
        }
    }

    // 6. More workers, as the land we work needs improving.
    if can_improve && safe {
        let target = worker_target(g, p, &land);
        if workers < target && ctx.pop >= 2 {
            if let Some(u) = best_unit(g, c, Role::Worker) {
                return Some((Choice::Train(u, UnitAIType::UNITAI_WORKER), "workers"));
            }
        }
    }

    // Victory pursuit (victory.rs): the towers in our best cities, culture in the culture
    // lifeboat's city, the final altar -- after the garrison, the first army and the workers.
    if safe {
        if let Some(choice) = crate::victory::production(g, c, false).filter(|ch| !governor_builds(ch)) { return Some((choice, "victory")); } // victory-pursuit
    }

    // A priest for the armies at war.
    if safe && ctx.at_war && ctx.afford && !ctx.broke {
        if let Some(choice) = priest(g, c, attackers) {
            return Some((choice, "priest"));
        }
    }

    // A priest for the inquisitions (Theocracy).
    if safe && ctx.afford && !ctx.broke && crate::one_faith::wants_priest(g, p) {
        if let Some(u) = best_unit(g, c, Role::Priest) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_MEDIC), "inquisitor"));
        }
    }

    // The caster corps (casters.rs).
    if safe && ctx.afford && !ctx.broke && !army_full {
        if let Some(choice) = crate::casters::production(g, c, ctx.at_war, attackers).filter(|ch| !governor_builds(ch)) {
            return Some((choice, "caster_corps"));
        }
    }

    // A wonder slot in our most productive cities at peace (More Naval AI's quick wonder).
    if safe && settler != SettlerPlan::Soon {
        if let Some(b) = wonder_slot(g, c, ctx.at_war) {
            return Some((Choice::Construct(b), "wonder_slot"));
        }
    }

    // 7. Heroes are unique and strong (but not at the cost of the first expansion); a coastal city
    // trains a hero ship (the Lanun's Black Wind, which serves as a transport). Only the top third
    // of our cities by production that can train it builds one.
    if let Some(u) = best_unit(g, c, Role::Hero) {
        let best_city = top_production_city(g, c, |o| g.city_can_train(o, u, false, false, false, false));
        if best_city && (g.city_production_turns_left_unit(c, u, 0) <= max_turns.min(25) || ctx.n_cities >= 3) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_HERO), "hero"));
        }
    }
    if let Some(u) = best_unit(g, c, Role::SeaHero) {
        let best_city = top_production_city(g, c, |o| g.city_can_train(o, u, false, false, false, false));
        if best_city && (g.city_production_turns_left_unit(c, u, 0) <= max_turns.min(25) || ctx.n_cities >= 3) {
            return Some((Choice::Train(u, d.units[u].default_unit_ai_type.unwrap_or(UnitAIType::UNITAI_ATTACK_SEA)), "hero_ship"));
        }
    }

    // 8. Army target (larger at war, or shaped by a vassal's mandate).
    let mut army_target = army_target_for(ctx.n_cities, mil_flavor);
    let small_army = crate::ext::small_army(g, p);
    let team = g.players[p].team;
    let vassal_mandate = g.team_is_a_vassal(team).then(|| g.teams[team].vassal_mandate);
    let mut afford_army = ctx.afford;
    if let Some(mandate) = vassal_mandate {
        match mandate {
            ffh_core::vassals::VassalMandate::Economy => {
                army_target = 0;
            }
            ffh_core::vassals::VassalMandate::Steady => {
                if ctx.at_war && g.teams[team].vassal_war_offense {
                    army_target = army_target * 2 + 2;
                } else if ctx.broke {
                    army_target = min_army;
                }
            }
            ffh_core::vassals::VassalMandate::Mobilize => {
                army_target = g.player_vassal_field_target(p);
                // Mobilized vassals train even during peace down to a 35% research floor.
                afford_army = crate::finance::funded_percent(g, p) >= 35 || g.player_calculate_unit_cost(p) == 0;
            }
        }
    } else if small_army {
        army_target = min_army;
    } else if ctx.at_war {
        army_target = army_target * 2 + 2;
    } else if ctx.broke {
        army_target = min_army;
    } else {
        army_target = crate::grand_plan::army_target(g, p, army_target, min_army);
    }
    if !afford_army {
        army_target = army_target.min(attackers);
    }
    let army_short = attackers < army_target;
    let economy_vassal = vassal_mandate == Some(ffh_core::vassals::VassalMandate::Economy);
    // At war (or preparing): a third of the army in siege engines. A stack camped next to a
    // city it cannot take (a barbarian town, say) asks for a couple as well.
    let siege = count_ai(g, p, UnitAIType::UNITAI_ATTACK_CITY) + count_ai(g, p, UnitAIType::UNITAI_COLLATERAL);
    if !economy_vassal {
        if let Some(choice) = crate::campaign::army_choice(g, c, attackers - siege, siege, afford_army && !small_army).filter(|ch| !governor_builds(ch)) {
            return Some((choice, "campaign_army"));
        } // siege-campaigns
    }
    // The great-person cards' units (docs/CARDS.md).
    if afford_army && !army_full {
        if let Some(choice) = crate::ext::army_demand(ai, g, &ask, |ch| !governor_builds(ch)) {
            return Some(choice);
        }
    }
    if !economy_vassal && (((ctx.at_war || vassal_mandate == Some(ffh_core::vassals::VassalMandate::Mobilize)) && army_short && siege * 3 < attackers + 1) || (siege < 2 && besieging(g, p) && afford_army)) {
        if let Some(u) = best_unit(g, c, Role::Siege) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_ATTACK_CITY), "siege"));
        }
    }
    // 9. Buildings by marginal value per turn of production. Computed BEFORE the surplus-army
    // interleave below so a high-value economy building (a research/commerce multiplier) is not
    // starved while the army is short: at war the interleave would otherwise take every turn and
    // this loop was never reached (measured: libraries in ~1 of 6-8 cities, research = commerce x
    // slider with no multiplier). The operation's real strike force (army_choice above) and every
    // garrison are upstream, so only the non-converting attacker tail beyond the army target is
    // deferred -- a few turns per city, until the economy buildings are up.
    let mut best_building: Option<(BuildingType, i32)> = None;
    let mut best_economy: Option<(BuildingType, i32)> = None;
    // A city outside the top third, by production, of ours that can build it takes a world wonder
    // only if it finishes it as quickly as the wonder slot asks (2 x cities + 1 turns): the rules
    // let one city at a time build it, and a slow city that starts one first locks it away from
    // the cities that would finish it sooner.
    let quick_wonder = 2 * ctx.n_cities + 1;
    dlog::begin(g, p, "building", "");
    dlog::nothing("building", "", 0);
    for b in d.buildings.keys() {
        if !building_allowed(g, c, b) || !g.city_can_construct(c, b, false, false, false) {
            continue;
        }
        let name = d.buildings[b].base.type_.as_str();
        dlog::open("building");
        let value = building_value(g, c, b, ctx.threat);
        if value <= 0 {
            // (The log's rate alone asks for the turns here: a term taken out may make it positive.)
            let turns = if dlog::on() { g.city_production_turns_left_building(c, b, 0).max(1) } else { 1 };
            dlog::option("building", "", name, value, dlog::Rate::per(100, turns + 3), "");
            continue;
        }
        let turns = g.city_production_turns_left_building(c, b, 0).max(1);
        // Nothing that ties a city up for ages (wonders belong in productive cities).
        let rate = dlog::Rate::per(100, turns + 3);
        if turns > max_turns {
            dlog::option("building", "", name, value, rate, "takes too long");
            continue;
        }
        if turns > quick_wonder && is_world_wonder(d, b) && !top_wonder_city(g, c, b) {
            dlog::option("building", "", name, value, rate, "wonder too slow here");
            continue;
        }
        dlog::option("building", "", name, value, rate, "");
        let score = value * 100 / (turns + 3);
        if best_building.map_or(true, |(_, s)| score > s) {
            best_building = Some((b, score));
        }
        if is_economy_building(g, c, b, ctx.threat) && best_economy.map_or(true, |(_, s)| score > s) {
            best_economy = Some((b, score));
        }
    }
    // A high-value economy building comes ahead of the surplus-army interleave, but ONLY for a
    // civ whose finances are actually strained by upkeep (support-heavy: unit support >= a tenth
    // of commerce with research already pushed below its target; or a structural deficit). Those
    // are the research-suppressed laggards the de-starvation is for; a healthy civ (research at or
    // above target) keeps building its army, so conquest is preserved. (Measured: gating on any
    // available economy building instead raised research but cut captures ~25% and shrank the
    // biggest empire -- it dampened healthy conquerors too; this condition keeps the research gain
    // where economy is the real bind without trading away the conquest.)
    if army_short {
        if let Some((b, score)) = best_economy {
            if score >= ECON_BUILD_BAR {
                let f = crate::finance::state(g, p);
                if f.support_heavy() || f.structural() {
                    return Some((Choice::Construct(b), "economy_building_strained"));
                }
            }
        }
    }

    // The Pact of the Nilhorn is army units, in one order.
    if army_short && !ctx.at_war {
        if let Some(pr) = attacker_unit(g, c, Role::Attack, attackers).and_then(|u| nilhorn_pact(g, c, u)) {
            return Some((Choice::Create(pr), "nilhorn_pact"));
        }
    }

    // Interleave army and buildings in peacetime (deterministic: no RNG draw from the AI).
    if army_short && (ctx.at_war || (g.game_turn() + c.0 as i32) % 3 == 0) {
        if let Some(u) = attacker_unit(g, c, if ctx.at_war { Role::CityAttack } else { Role::Attack }, attackers) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_ATTACK), "army_interleave"));
        }
    }
    // A missionary for a city of ours without the state religion, by what the religion opens there.
    if let Some((u, score)) = missionary_home(g, c) {
        if best_building.map_or(true, |(_, s)| score > s) && (score >= ECON_BUILD_BAR || !army_short) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_MISSIONARY), "missionary_home"));
        }
    }
    // A missionary for a foreign city while our shrine pays a gold a turn for every city with the
    // religion: weighed like a building worth that gold (`building_value`'s
    // 80 a gold, less the odds of failing on the way), against the best building.
    if let Some(r) = crate::units::abroad_religion(g, p).filter(|&r| g.player_get_state_religion(p) == Some(r)) {
        if missionaries_of(g, p, r) == 0 && abroad_targets(g, p, c, r) {
            if let Some(u) = best_missionary(g, c, r) {
                let score = MISSIONARY_ABROAD_VALUE * 100 / (g.city_production_turns_left_unit(c, u, 0).max(1) + 3);
                if best_building.map_or(true, |(_, s)| score > s) && (score >= ECON_BUILD_BAR || !army_short) {
                    return Some((Choice::Train(u, UnitAIType::UNITAI_MISSIONARY), "missionary_abroad"));
                }
            }
        }
    }
    if let Some((b, score)) = best_building {
        if score >= ECON_BUILD_BAR || !army_short {
            return Some((Choice::Construct(b), "building_interleave"));
        }
    }
    if settler == SettlerPlan::Soon && ctx.afford && !army_full {
        // Cheap units while the city grows: they explore, escort and hunt.
        if let Some(u) = best_unit(g, c, Role::Attack) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_ATTACK), "army"));
        }
    }

    // 10. Casters and missionaries.
    let mages = count_mages(g, p);
    let mage_target = (ctx.n_cities + 2) / 4 + leader.map_or(0, |l| i32::from(l.ai_value_mage > 100));
    if mages < mage_target && ctx.afford && !army_full {
        if let Some(u) = best_unit(g, c, Role::Mage) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_MAGE), "caster"));
        }
    }
    if let Some(r) = g.player_get_state_religion(p) {
        if missionaries_of(g, p, r) == 0 && !cities_to_convert(g, c, r).is_empty() {
            if let Some(u) = best_missionary(g, c, r) {
                return Some((Choice::Train(u, UnitAIType::UNITAI_MISSIONARY), "missionary"));
            }
        }
    }

    if army_short {
        if let Some(u) = best_unit(g, c, Role::Attack) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_ATTACK), "attacker"));
        }
    }
    if let Some((b, _)) = best_building {
        return Some((Choice::Construct(b), "building"));
    }
    if let Some(pr) = best_project(g, c) {
        return Some((Choice::Create(pr), "project"));
    }
    // 11. Nothing left to build and the army at its target: army quality instead of half the
    // hammers' worth in gold. A national unit past its limit costs NATIONAL_UNIT_OVER_LIMIT_COST_PERCENT
    // (this game's rule, docs/PORTING.md "Changes from FFH2"), the sink for spare production; only
    // while one more unit's upkeep is affordable, and in a city that finishes it within
    // ELITE_MAX_TURNS.
    if ctx.afford && !army_full {
        let national = |u: UnitType| d.units[u].unit_class_type.is_some_and(|k| ffh_core::utils::is_soft_limited_unit_class(d, k));
        if let Some(u) = best_unit_where(g, c, Role::Attack, national).filter(|&u| g.city_production_turns_left_unit(c, u, 0) <= ELITE_MAX_TURNS) {
            return Some((Choice::Train(u, UnitAIType::UNITAI_ATTACK), "elite"));
        }
    }
    // 12. Convert production to research or gold, on a tie what the empire needs.
    let needed = crate::finance::process_commerce(g, c);
    let mut best_process: Option<(ProcessType, (i32, bool))> = None;
    for pr in d.processes.keys() {
        if !g.city_can_maintain(c, pr, false) {
            continue;
        }
        let m = &d.processes[pr].production_to_commerce_modifier;
        let v = m[CommerceType::COMMERCE_RESEARCH.idx()] * 2 + m[CommerceType::COMMERCE_GOLD.idx()] * 2 + m[CommerceType::COMMERCE_CULTURE.idx()];
        let v = (v + crate::ext::process_terms(g, c, pr), m[needed.idx()] > 0); // Muster (docs/CARDS.md)
        if best_process.map_or(true, |(_, s)| v > s) {
            best_process = Some((pr, v));
        }
    }
    best_process.map(|(pr, _)| (Choice::Maintain(pr), "process"))
}

/// More Naval AI's quick wonder (`CvCityAI::AI_chooseProduction`, `BUILDINGFOCUS_WORLDWONDER`):
/// at peace, a city in the top third of ours by production builds the world wonder of most value
/// per turn that it finishes within 2 x cities + 1 turns (four times that in a city making more
/// than three hammers a citizen at size 6+). FfH's wonders carry culture, the cultural victory's
/// currency; hammers taken from the army cost cities (docs/AI.md, "Looked promising on
/// development seeds, failed on fresh ones": buildings valued for more effects), so the slot is
/// only for the best cities and only at peace.
fn wonder_slot(g: &Game, c: CityId, at_war: bool) -> Option<BuildingType> {
    if at_war || !top_production_city(g, c, |_| true) {
        return None;
    }
    let d = g.d;
    let horizon = wonder_horizon(g, c);
    let mut best: Option<(BuildingType, i32)> = None;
    dlog::begin(g, g.cities[c].owner, "building", "wonder");
    dlog::nothing("building", "wonder", 0);
    for b in d.buildings.keys() {
        if !is_world_wonder(d, b) || !g.city_can_construct(c, b, false, false, false) {
            continue;
        }
        let turns = g.city_production_turns_left_building(c, b, 0).max(1);
        if turns > horizon {
            continue;
        }
        dlog::open("building");
        let value = building_value(g, c, b, 0);
        dlog::option("building", "wonder", &d.buildings[b].base.type_, value, dlog::Rate::per(100, turns + 3), "");
        if value <= 0 {
            continue;
        }
        let score = value * 100 / (turns + 3);
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((b, score));
        }
    }
    best.map(|(b, _)| b)
}

/// The wonder slot's horizon in city `c`: 2 x cities + 1 turns, four times that in a city of size
/// 6+ making more than three hammers a citizen (More Naval AI's `iWonderTime`, "SuperCity").
fn wonder_horizon(g: &Game, c: CityId) -> i32 {
    let p = g.cities[c].owner;
    let pop = g.cities[c].population;
    let super_city = pop > 5 && g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) > pop * 3;
    (2 * g.players[p].cities.len() as i32 + 1) * if super_city { 4 } else { 1 }
}

/// Once a turn: a city in the top third of ours by production pushing a
/// world wonder home at peace -- done within the wonder slot's horizon ([`wonder_horizon`]) --
/// emphasizes production (More Naval AI's special yield multiplier,
/// `CvCityAI::AI_updateSpecialYieldMultiplier`: production +50% while building a wonder; here
/// the player's `EMPHASIZE_PRODUCTION`, which the governor weighs the same), and drops it once
/// the wonder is done, switched or at war. On every world wonder for the whole build, as More
/// Naval AI does, it cost growth and commerce for few hammers (seeds 1-48, 300 turns: population
/// -1.3% and commerce -1.3% at turn 200, research -4.3% at turn 300, against -0.1%, -0.2% and
/// -1.4% for the slot without it, about the same wonders). A city building a lifeboat wonder
/// (`victory::builds_lifeboat`) emphasizes production for the whole build, at war too. The AI
/// sets this emphasis for nothing else.
pub fn wonder_emphasis(g: &mut Game, p: PlayerId) {
    static EMPHASIZE: OnceLock<Option<EmphasizeType>> = OnceLock::new();
    let Some(e) = *EMPHASIZE.get_or_init(|| g.d.ty::<EmphasizeType>("EMPHASIZE_PRODUCTION")) else { return };
    let peace = !civ_enemies_at_war(g, p) && crate::diplomacy::preparing_target(g, g.players[p].team).is_none();
    for c in g.players[p].cities.clone() {
        // A governed city's emphasis is its role's, also while it builds an empire order's wonder.
        if g.city_is_governed(c) {
            continue;
        }
        let want = crate::victory::builds_lifeboat(g, c) // victory-pursuit
            || peace
                && g.city_production_building(c).is_some_and(|b| is_world_wonder(g.d, b))
                && g.city_production_turns_left(c) <= wonder_horizon(g, c)
                && top_production_city(g, c, |_| true);
        if g.cities[c].ai_emphasize[e] != want {
            crate::trace!(g, p, "{}: production emphasis {}", g.cities[c].name, if want { "on (wonder)" } else { "off" });
            g.city_ai_set_emphasize(c, e, want);
        }
    }
}

/// Once a turn while the empire cannot research at its target share
/// (`finance::Finance::deficit`): More Naval AI re-decides every city's production when the
/// empire runs into financial trouble (`CvPlayerAI::AI_doCheckFinancialTrouble`,
/// `CvCityAI::AI_chooseProduction`), keeping items within 3 turns of done, wonders, world
/// projects and heroes. Here a city in the middle of a longer build re-runs the ladder
/// ([`decide`]; a governed city its governor's, [`decide_city`]; an empire order is
/// kept) and switches only when it now picks an economy building (commerce, research,
/// specialists, trade or maintenance savings make up most of its value: Market, Library,
/// Courthouse...) -- the building it needs now. Also kept: units without combat (settlers,
/// workers, ships for them, great people), a fighter for a city without defenders or under
/// threat, any fighter at war, an economy building already under way. Each city is looked at
/// every fifth turn (the ladder is the costly part).
pub fn trouble_rebuild(ai: &Ai, g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) {
        return;
    }
    let f = crate::finance::state(g, p);
    if !f.flexible || f.deficit() == 0 {
        return;
    }
    let d = g.d;
    let turn = g.game_turn();
    for c in g.players[p].cities.clone() {
        if (turn + c.0 as i32) % 5 != 0 || g.cities[c].order_queue.is_empty() || g.city_is_production_process(c) || g.city_production_turns_left(c) <= 3 {
            continue;
        }
        // An empire order stays (the player's, not the city's: docs/GOVERNORS.md).
        if g.cities[c].order_queue.first().is_some_and(|o| o.empire) {
            continue;
        }
        let plot = g.city_plot(c);
        let threat = local_threat(g, p, plot, 3);
        if let Some(u) = g.city_production_unit(c) {
            let info = &d.units[u];
            let limited = info.unit_class_type.is_some_and(|k| ffh_core::utils::is_limited_unit_class(d, k));
            if info.attack_rating() == 0 || limited || f.at_war || threat > 0 || garrison(g, p, plot).0 == 0 {
                continue;
            }
        } else if let Some(b) = g.city_production_building(c) {
            let limited = d.buildings[b].building_class_type.is_some_and(|k| ffh_core::utils::is_limited_wonder_class(d, k));
            if limited || is_finance_building(g, c, b, threat) {
                continue;
            }
        } else {
            // A project (rituals, world projects): kept.
            continue;
        }
        // A governed city: its governor's choice (docs/GOVERNORS.md).
        let Some((Choice::Construct(b), why)) = decide_city(ai, g, c) else { continue };
        let limited = d.buildings[b].building_class_type.is_some_and(|k| ffh_core::utils::is_limited_wonder_class(d, k));
        if limited || Some(b) == g.city_production_building(c) || !is_finance_building(g, c, b, threat) {
            continue;
        }
        let current = g.city_production_unit(c).map(|u| d.units[u].base.type_.as_str()).or_else(|| g.city_production_building(c).map(|b| d.buildings[b].base.type_.as_str())).unwrap_or("?");
        crate::trace!(g, p, "{}: financial trouble (deficit {}, costs {}%): {} with {} turns left gives way to {}", g.cities[c].name, f.deficit(), f.cost_share(), current, g.city_production_turns_left(c), d.buildings[b].base.type_);
        // Alternatives: what it replaces (turns left), and the ladder step that chose the building.
        let left = g.city_production_turns_left(c) as i64;
        g.tel_decision(p, "production", &d.buildings[b].base.type_, "trouble_rebuild", f.deficit() as i64, || ffh_core::telemetry::tel_alts([(current, left), (why, 0)]));
        dlog::production(g, p, c, Choice::Construct(b), "trouble_rebuild");
        clear_own_orders(g, c, Writer::TroubleRebuild);
        push(g, c, Choice::Construct(b), Writer::TroubleRebuild);
    }
}

/// A building whose value is mostly economy -- commerce, research, specialists, great people,
/// trade routes ([`economy_value`]) or maintenance savings -- as `building_value` weighs them.
fn is_finance_building(g: &Game, c: CityId, b: BuildingType, threat: i32) -> bool {
    let info = &g.d.buildings[b];
    let p = g.cities[c].owner;
    // Maintenance savings are gold (`valuation::gold_points`, read only where there are any).
    let maintenance = g.cities[c].maintenance.max(0);
    let savings = if info.maintenance_modifier != 0 && maintenance > 0 { -info.maintenance_modifier * maintenance / 100 * crate::valuation::gold_points(g, p) / 100 } else { 0 };
    let ev = economy_value(g, c, b) + savings.max(0);
    ev > 0 && ev * 2 >= building_value(g, c, b, threat).max(1)
}

/// What a ritual is worth to the owner of city `c` on the scale of `ai_weight`, by its effect where that
/// depends on what the owner has: 0 when it does not repay its hammers.
fn project_weight(g: &Game, c: CityId, pr: ProjectType) -> i32 {
    let d = g.d;
    let p = g.cities[c].owner;
    let info = &d.projects[pr];
    match info.base.type_.as_str() {
        // It takes one doubling off the price of our world ritual: worth it when the next one, if we
        // still want one, comes cheaper by more than this costs.
        "PROJECT_BIRTHRIGHT_REGAINED" => {
            let saved = g.player_world_ritual(p).filter(|&r| g.player_world_ritual_net_completions(p) > 0 && crate::world_rituals::civ_gate(g, p, r)).map_or(0, |r| {
                g.player_project_production_needed_at(p, r, 0) - g.player_project_production_needed_at(p, r, -1)
            });
            if saved > g.city_production_needed_project(c, pr) { 100 } else { 0 }
        }
        // It warms our land by a step: the yields gained on the land our cities can work.
        "PROJECT_GENESIS" => {
            let gain = genesis_gain(g, p);
            if gain >= GENESIS_MIN_GAIN { gain } else { 0 }
        }
        // It gives each of our living units a second life: half their cost, against its own.
        "PROJECT_BLOOD_OF_THE_PHOENIX" => {
            let immortal = d.t::<PromotionType>("PROMOTION_IMMORTAL");
            let army: i32 = g.players[p]
                .units
                .iter()
                .filter(|&&u| g.unit_is_alive(u) && !g.unit_is_city_guard(u) && g.unit_attack_rating(u) > 0 && !g.units[u].has_promotion[immortal])
                .map(|&u| d.units[g.units[u].unit_type].production_cost.max(0))
                .sum();
            if army / 2 >= info.production_cost { info.ai_weight } else { 0 }
        }
        _ => info.ai_weight,
    }
}

/// The least [`genesis_gain`] for which Genesis is built: with half of the plots worked, about 100
/// turns to repay its 1250 hammers. Ad hoc.
const GENESIS_MIN_GAIN: i32 = 50;

/// What a step of warming (`cf_genesis`) adds to the yields of `p`'s land that its cities can work, a
/// food counted 3 (nothing for a player that ignores food), a hammer 2, and a commerce 1.
fn genesis_gain(g: &Game, p: PlayerId) -> i32 {
    let d = g.d;
    let food = if g.players[p].ignore_food { 0 } else { 3 };
    let steps = [
        ("TERRAIN_SNOW", "TERRAIN_TUNDRA"),
        ("TERRAIN_TUNDRA", "TERRAIN_PLAINS"),
        ("TERRAIN_DESERT", "TERRAIN_PLAINS"),
        ("TERRAIN_BURNING_SANDS", "TERRAIN_PLAINS"),
        ("TERRAIN_PLAINS", "TERRAIN_GRASS"),
        ("TERRAIN_FIELDS_OF_PERDITION", "TERRAIN_GRASS"),
        ("TERRAIN_BROKEN_LANDS", "TERRAIN_GRASS"),
    ];
    let worth = |t: TerrainType| {
        let y = &d.terrains[t].yield_;
        food * y[YieldType::YIELD_FOOD.idx()] + 2 * y[YieldType::YIELD_PRODUCTION.idx()] + y[YieldType::YIELD_COMMERCE.idx()]
    };
    let gains: Vec<(TerrainType, i32)> = steps.iter().map(|&(from, to)| (d.t::<TerrainType>(from), worth(d.t::<TerrainType>(to)) - worth(d.t::<TerrainType>(from)))).collect();
    g.map
        .plot_ids()
        .filter(|&q| g.map.plots[q].owner == Some(p) && !g.plot_is_peak(q))
        .filter_map(|q| gains.iter().find(|&&(t, _)| g.map.plots[q].terrain_type == Some(t)).map(|&(_, gain)| (q, gain)))
        .filter(|&(q, _)| {
            let (x, y) = g.map.xy(q);
            g.players[p].cities.iter().any(|&c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y) <= 2)
        })
        .map(|(_, gain)| gain)
        .sum()
}

/// Is another team's city about to complete `pr`, of which the world holds one, before city `c` would?
/// (Everyone is told of a ritual under way and sees its city: ffh-core's `ffh::rituals`.)
fn beaten_to(g: &Game, c: CityId, pr: ProjectType) -> bool {
    let turns = g.city_production_turns_left_project(c, pr, 0);
    let team = g.city_team(c);
    g.d.projects[pr].max_global_instances == 1
        && g.cities.iter().any(|(o, _)| g.city_team(o) != team && g.city_ritual_in_progress(o) == Some(ffh_core::ffh::rituals::Ritual::Project(pr)) && g.city_production_turns_left_project(o, pr, 0) <= turns)
}

/// The most turns for the Pact of the Nilhorn as part of the army ([`nilhorn_pact`]). Ad hoc.
const PACT_MAX_TURNS: i32 = 20;

/// The Pact of the Nilhorn in city `c`, for an army short of units at peace: its three Hill Giants, with
/// their experience, are at least as much strength for the hammers as the `attacker` the city would train. One
/// a game: the first to complete it has them. Not at war: they all come at the end.
fn nilhorn_pact(g: &Game, c: CityId, attacker: UnitType) -> Option<ProjectType> {
    let d = g.d;
    let pact = d.ty::<ProjectType>("PROJECT_PACT_OF_THE_NILHORN")?;
    if !g.city_can_create(c, pact, false, false) || g.city_production_turns_left_project(c, pact, 0) > PACT_MAX_TURNS || beaten_to(g, c, pact) {
        return None;
    }
    let strength = |u: UnitType| crate::code_effects::strength_hammers(d.units[u].attack_rating()) as i64;
    let giants = 3 * strength(d.t::<UnitType>("UNIT_HILL_GIANT")) * (100 + 2 * d.defines.nilhorn_giant_experience as i64) / 100;
    // (Both costs before the game speed's percentages.)
    let (pact_cost, unit_cost) = (d.projects[pact].production_cost as i64, d.units[attacker].production_cost.max(1) as i64);
    (giants * unit_cost >= strength(attacker) * pact_cost).then_some(pact)
}

/// Projects worth building by default (positive [`project_weight`], not a world-ending or self-harming
/// ritual the generic logic cannot judge).
fn best_project(g: &Game, c: CityId) -> Option<ProjectType> {
    let d = g.d;
    let mut best: Option<(ProjectType, i32)> = None;
    dlog::begin(g, g.cities[c].owner, "project", "");
    for pr in d.projects.keys() {
        let info = &d.projects[pr];
        if !g.city_can_create(c, pr, false, false) {
            continue;
        }
        let weight = project_weight(g, c, pr);
        if weight <= 0 {
            continue;
        }
        let name = info.base.type_.as_str();
        // Skipped because a flat weight cannot judge them: the Ascension (it sets every
        // rival on its city), Samhain (barbarian Frostlings loosed on the world), The Deepening (a quarter
        // of all land cooled, our own too), Purge the Unfaithful (religions stripped from our
        // cities); Bane Divine and Glory Everlasting cost 10000. The Illians' module builds their
        // rituals (`civs::illians`), Stir from Slumber also in a Tolerant leader's captured Illian
        // city (`captured_ritual`); nothing builds Purge the Unfaithful.
        if matches!(name, "PROJECT_SAMHAIN" | "PROJECT_THE_DEEPENING" | "PROJECT_ASCENSION" | "PROJECT_STIR_FROM_SLUMBER" | "PROJECT_BANE_DIVINE" | "PROJECT_GLORY_EVERLASTING" | "PROJECT_PURGE_THE_UNFAITHFUL") {
            dlog::refused("project", "", name, "on the skip list");
            continue;
        }
        if beaten_to(g, c, pr) {
            dlog::refused("project", "", name, "another city completes it first");
            continue;
        }
        let turns = g.city_production_turns_left_project(c, pr, 0);
        dlog::open("project");
        dlog::term("project", "weight", weight);
        dlog::option("project", "", name, weight, dlog::Rate::per(100, turns + 5), if turns > 40 { "takes too long" } else { "" });
        if turns > 40 {
            continue;
        }
        let v = weight * 100 / (turns + 5);
        if best.map_or(true, |(_, b)| v > b) {
            best = Some((pr, v));
        }
    }
    best.map(|(pr, _)| pr)
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Role {
    Defense,
    Attack,
    Worker,
    Settler,
    Hero,
    Mage,
    /// A priest: it heals the squad it fights in ([`heals_in_battle`]).
    Priest,
    Explore,
    Siege,
    /// Attackers for a war: strength against cities (city attack bonus, speed), not
    /// mobility.
    CityAttack,
    /// Work boats (sea resources).
    SeaWorker,
    /// Ships that carry land units.
    Transport,
    /// Ships that reveal the seas.
    SeaExplore,
    /// Hero ships (the Lanun's Black Wind).
    SeaHero,
}

impl Role {
    /// The decision log's name of the comparison.
    fn name(self) -> &'static str {
        match self {
            Role::Defense => "defense",
            Role::Attack => "attack",
            Role::Worker => "worker",
            Role::Settler => "settler",
            Role::Hero => "hero",
            Role::Mage => "mage",
            Role::Priest => "priest",
            Role::Explore => "explore",
            Role::Siege => "siege",
            Role::CityAttack => "city_attack",
            Role::SeaWorker => "sea_worker",
            Role::Transport => "transport",
            Role::SeaExplore => "sea_explore",
            Role::SeaHero => "sea_hero",
        }
    }

    fn sea(self) -> bool {
        matches!(self, Role::SeaWorker | Role::Transport | Role::SeaExplore | Role::SeaHero)
    }
}

/// A hero: the hero AI, or the Hero promotion for free. Wilboman and the War Machine have an
/// attacker's default AI, and as attackers (one unit for 360 and 240 hammers) they never won on
/// cost: 1 Wilboman in 47 Illian games, where he could be trained in 74% (docs/AI.md, "Unique
/// units").
pub(crate) fn is_hero(d: &GameData, info: &UnitInfo) -> bool {
    static HERO: OnceLock<Option<PromotionType>> = OnceLock::new();
    let hero = *HERO.get_or_init(|| d.ty::<PromotionType>("PROMOTION_HERO"));
    info.default_unit_ai_type == Some(UnitAIType::UNITAI_HERO) || hero.is_some_and(|h| info.free_promotions[h])
}

/// A spellcaster from birth (Channeling I for free): a hero of strength 0 is still worth training
/// (Corlindale, never trained before in 37 Elohim games).
fn born_caster(d: &GameData, info: &UnitInfo) -> bool {
    static CHANNELING: OnceLock<Option<PromotionType>> = OnceLock::new();
    let channeling = *CHANNELING.get_or_init(|| d.ty::<PromotionType>("PROMOTION_CHANNELING1"));
    channeling.is_some_and(|c| info.free_promotions[c])
}

/// A divine caster (the Divine promotion for free): the priests and the high priests.
fn divine(d: &GameData, info: &UnitInfo) -> bool {
    static DIVINE: OnceLock<Option<PromotionType>> = OnceLock::new();
    let divine = *DIVINE.get_or_init(|| d.ty::<PromotionType>("PROMOTION_DIVINE"));
    divine.is_some_and(|p| info.free_promotions[p])
}

/// Does a unit of this type heal the squad it fights in, from one of its rows at least?
pub(crate) fn heals_in_battle(info: &UnitInfo) -> bool {
    info.engage_rows.is_some_and(|rows| rows.iter().any(|r| r.kind == ActionKind::Heal))
}

/// A siege engine (catapults, trebuchets, cannons: default AI city attack or collateral, with
/// bombard or collateral damage). Trained for the siege role only (`campaign::army_choice` asks
/// for a few per target): as the army's attackers the Khazad fielded about 30 Dwarven Cannons a
/// game once their Siege Workshops came.
pub(crate) fn siege_engine(info: &UnitInfo) -> bool {
    matches!(info.default_unit_ai_type, Some(UnitAIType::UNITAI_ATTACK_CITY) | Some(UnitAIType::UNITAI_COLLATERAL)) && (info.bombard_rate > 0 || info.collateral_damage > 0)
}

fn role_ok(d: &GameData, info: &UnitInfo, role: Role) -> bool {
    let has = |a: UnitAIType| info.unit_ai_type[a];
    // (Not the Cairn Golem: it is used up on a hill, and `cards_battle_more::train` orders the one for it.)
    let fighter = info.attack_rating() > 0 && !info.found && !is_hero(d, info) && info.default_unit_ai_type != Some(UnitAIType::UNITAI_MAGE) && !crate::cards_battle_more::raises_cairn(d, info);
    match role {
        // (Not the Bastion: its bonus is for the army whose plot is attacked, so it marches with the
        // army, and `cards_battle_more::train` orders the one a player may have.)
        Role::Defense => {
            fighter && info.kit.defender_defense == 0 && (has(UnitAIType::UNITAI_CITY_DEFENSE) || has(UnitAIType::UNITAI_CITY_COUNTER) || has(UnitAIType::UNITAI_ATTACK) || has(UnitAIType::UNITAI_COUNTER))
                && info.default_unit_ai_type != Some(UnitAIType::UNITAI_EXPLORE)
        }
        // (An animal is trained only where a building trains it: the Beast Market's, docs/CARDS.md.)
        Role::Attack | Role::CityAttack => fighter && !info.only_defensive && (has(UnitAIType::UNITAI_ATTACK) || has(UnitAIType::UNITAI_ATTACK_CITY) || info.animal) && !siege_engine(info),
        // (By attack, not `fights`: the Mud Golem has Defense 20, and as a fighter it was never
        // trained: the Luchuirp played without workers, docs/AI_LOG.md.)
        Role::Worker => has(UnitAIType::UNITAI_WORKER) && info.attack_rating() <= 0,
        Role::Settler => has(UnitAIType::UNITAI_SETTLE) && info.found,
        Role::Hero => is_hero(d, info) && (info.attack_rating() > 0 || born_caster(d, info)),
        Role::SeaHero => is_hero(d, info) && info.attack_rating() > 0,
        Role::Mage => info.default_unit_ai_type == Some(UnitAIType::UNITAI_MAGE) || has(UnitAIType::UNITAI_WARWIZARD),
        // (By level 0: a high priest comes only by upgrade.)
        Role::Priest => info.default_unit_ai_type == Some(UnitAIType::UNITAI_MEDIC) && info.min_level == 0 && info.attack_rating() > 0 && divine(d, info) && heals_in_battle(info),
        Role::Explore => has(UnitAIType::UNITAI_EXPLORE),
        Role::SeaWorker => has(UnitAIType::UNITAI_WORKER_SEA) && !info.fights(),
        Role::Transport => info.cargo_space > 0 && info.domain_cargo == Some(DomainType::DOMAIN_LAND) && info.special_cargo.is_none(),
        Role::SeaExplore => info.attack_rating() > 0 && (has(UnitAIType::UNITAI_EXPLORE_SEA) || has(UnitAIType::UNITAI_ATTACK_SEA)),
        Role::Siege => fighter && siege_engine(info),
    }
}

/// The building a city needs to train a unit (C++ `CvPlot::canTrain`): `PrereqBuilding`, a
/// building type (siege engines, Knights, Druids and most building-gated unique units:
/// Hornguard, Trebuchet, War Machine, Myconid...), or `PrereqBuildingClass`, the civilization's
/// building of that class (archers, melee, Camel Archers...).
pub(crate) fn unit_building(d: &GameData, civ: CivilizationType, info: &UnitInfo) -> Option<BuildingType> {
    info.prereq_building.or_else(|| info.prereq_building_class.and_then(|bc| d.civ_building(civ, bc)))
}

/// A building that would let this city train a defender or attacker at least a third better than
/// its best now ([`unit_building`]), cheap enough to build soon: a third stronger, or a third
/// stronger per hammer. Each role is measured by its own power, as [`best_unit`] measures it
/// ([`type_city_defense`], [`attack_role_power`], [`city_attack_role_power`]), and the best gain
/// counts: by raw attack no Stable was built where Axemen could be trained; by the Attack role alone
/// a Hunter's or a Horseman's moves would hide the Axeman and the Champion, who storm cities better,
/// and the Training Yard would never follow. By strength alone the Luchuirp's Sculptor's Studio (Wood
/// Golems, 6) came before the Archery Range, which then looked no gain for the Dwarven Slingers (5
/// and a first strike, +25% in cities: 14% stronger, but at two thirds of the price), and golems held
/// their cities. (By strength squared per hammer, as [`best_unit`] weighs a choice, a Warrior beat
/// an Axeman and the Training Yards were no longer built.)
pub(crate) fn enabler_building(g: &Game, c: CityId, threat: i32) -> Option<BuildingType> {
    if threat == 0 {
        if let Some(b) = crate::civs::unit_facility(g, c) {
            return Some(b);
        }
    }
    let d = g.d;
    let p = g.cities[c].owner;
    // The city trains and builds as its founder's civilization does (a Tolerant leader's).
    let civ = g.city_civilization_type(c);
    let best = |role: Role, power: &dyn Fn(UnitType) -> i64| best_unit(g, c, role).map(|u| (power(u), d.units[u].production_cost.max(1) as i64)).filter(|&(strength, _)| strength > 0);
    let cur_def = best(Role::Defense, &|u| type_city_defense(d, &d.units[u]));
    let cur_att = best(Role::Attack, &|u| attack_role_power(d, u));
    let cur_city = best(Role::CityAttack, &|u| city_attack_role_power(d, u));
    let better = |power: i64, cost: i64, cur: Option<(i64, i64)>| cur.map_or(0, |(cp, cc)| (power * 100 / cp).max(power * cc * 100 / (cp * cost.max(1))));
    let mut best: Option<(BuildingType, i64)> = None;
    for u in d.units.keys() {
        let info = &d.units[u];
        let Some(b) = unit_building(d, civ, info) else { continue };
        let Some(bc) = d.buildings[b].building_class_type else { continue };
        // (A unit with a least level comes by upgrade only: no city trains it.)
        if info.domain_type != Some(DomainType::DOMAIN_LAND) || info.min_level > 0 || g.city_is_has_building_class(c, bc) {
            continue;
        }
        if !g.city_offers_unit(c, u) || !g.player_offers_unit(p, u) || !g.player_can_train(p, u, false, false, false) {
            continue;
        }
        // The governor needn't build a duplicate facility to unlock an already shared unit.
        if g.city_training_source(c, u).is_some_and(|source| source != c) {
            continue;
        }
        if info.prereq_and_bonus.is_some_and(|bn| !g.city_has_bonus(c, bn)) {
            continue;
        }
        if !info.prereq_or_bonuses.is_empty() && !info.prereq_or_bonuses.iter().any(|&bn| g.city_has_bonus(c, bn)) {
            continue;
        }
        if !g.city_can_construct(c, b, false, false, false) {
            continue;
        }
        // About half the cities get one (the others train what they can).
        let have = g.players[p].cities.iter().filter(|&&o| g.city_is_has_building_class(o, bc)).count();
        if have > g.players[p].cities.len() / 2 {
            continue;
        }
        let cost = info.production_cost as i64;
        let ok = |role: Role| role_ok(d, info, role) && (!harms_its_city(g, c, u) || may_harm(g, c, role));
        let gain = if ok(Role::Defense) { better(type_city_defense(d, info), cost, cur_def) } else { 0 }
            .max(if ok(Role::Attack) { better(attack_role_power(d, u), cost, cur_att) } else { 0 })
            .max(if ok(Role::CityAttack) { better(city_attack_role_power(d, u), cost, cur_city) } else { 0 });
        if gain < 133 {
            continue;
        }
        // Under some threat, only a quick build.
        let turns = g.city_production_turns_left_building(c, b, 0);
        if turns > if threat > 0 { 6 } else { 20 } {
            continue;
        }
        if best.map_or(true, |(_, s)| gain > s) {
            best = Some((b, gain));
        }
    }
    best.map(|(b, _)| b)
}

/// City `c`'s next guard-upgrading building (docs/SIEGES.md, "Guards"): of the buildings whose
/// guard type ranks above its guards' type now (`Game::city_guard_type`), the one it can build
/// now that it finishes soonest (ties: the higher rank, then the lower building type), with its
/// turns to build. (A governed city's empire-order buildings are left out: wonders and palaces.)
/// One in the city's queue counts as it stands, with the production put into it: the answer does
/// not depend on the queue, so the emergency switch, which asks `decide` whether clearing the
/// queue gets a defence, does not clear the upgrade under way to put it back.
pub(crate) fn guard_upgrade(g: &Game, c: CityId) -> Option<(BuildingType, i32)> {
    let d = g.d;
    let rank = d.units[g.city_guard_type(c)].city_guard;
    let mut best: Option<(i32, i32, BuildingType)> = None;
    for &b in &d.guard_unit_buildings {
        let Some(u) = d.buildings[b].guard_unit else { continue };
        let r = d.units[u].city_guard;
        if r <= rank || !building_allowed(g, c, b) || g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i()) || !g.city_can_construct(c, b, true, false, false) {
            continue;
        }
        // (The rules count the production put into a building at its first place in the queue.)
        let num = g.city_first_building_order(c, b).map_or(0, |i| i as i32);
        let turns = g.city_production_turns_left_building(c, b, num).max(1);
        if best.is_none_or(|(t, br, bb)| (turns, -r, b) < (t, -br, bb)) {
            best = Some((turns, r, b));
        }
    }
    best.map(|(t, _, b)| (b, t))
}

/// What a unit type is worth as a city's defender (FfH units have a separate defense value): the
/// one gauge of production ([`Role::Defense`]) and research (`research::defense_goal`), so that the
/// defender a tech is learned for is also trained.
pub(crate) fn type_city_defense(d: &GameData, info: &UnitInfo) -> i64 {
    static ARCHER: OnceLock<Option<UnitCombatType>> = OnceLock::new();
    let archer = *ARCHER.get_or_init(|| d.ty::<UnitCombatType>("UNITCOMBAT_ARCHER"));
    let base = defense_base(d, info);
    // An archery unit defends a city better than its DEF says: it shoots the attackers from the
    // back row before they reach the walls. Ad hoc x5/3, what FfH's defence strength gave an
    // Archer over a Warrior (5 to 3) when the defense goal was measured (docs/UNIT_STATS.md, 10).
    let archery = info.unit_combat_type.is_some() && info.unit_combat_type == archer;
    in_a_city(info, if archery { base * 5 / 3 } else { base })
}

/// The defense strength of a unit type in a city by its ratings alone, without the back row's
/// shooting that [`type_city_defense`] adds: for a comparison with a plain attack strength
/// (`grand_plan`'s spikes were measured with it), and for a settler's escort in the field.
pub(crate) fn city_defense_rating(d: &GameData, info: &UnitInfo) -> i64 {
    in_a_city(info, defense_base(d, info))
}

fn defense_base(d: &GameData, info: &UnitInfo) -> i32 {
    let base = if info.defense_rating() > 0 { info.defense_rating() } else { info.attack_rating() };
    base * d.unit_race_power_percent(info) / 100
}

/// What a unit type's speed adds to its power, in percent: 5 for each point over the frontline's 4, at
/// most 10 (acting before the line is worth it once).
fn speed_percent(info: &UnitInfo) -> i64 {
    const LINE: i32 = 4;
    info.stats.map_or(0, |s| (s[StatType::Speed.idx()] - LINE).clamp(0, 2) as i64 * 5)
}

/// `base`, a rating, as a strength x100 with the unit type's city defense and speed.
fn in_a_city(info: &UnitInfo, base: i32) -> i64 {
    let mut v = (base * 10) as i64 * (100 + info.city_defense_modifier.max(-50)) as i64 / 100;
    v += v * speed_percent(info) / 100;
    v
}

/// A unit type's power as an attacker in the field ([`Role::Attack`]), step by step with each
/// step's name in the decision log; the last total is the power.
fn attack_role_steps(d: &GameData, u: UnitType) -> [(&'static str, i64); 5] {
    let info = &d.units[u];
    let attack = type_attack_power(d, u) as i64;
    let moves = attack + attack * (info.moves.max(1) as i64 - 1) / 4;
    let speed = moves + moves * speed_percent(info) / 100;
    let withdrawal = speed + speed * info.withdrawal_probability as i64 / 200;
    let collateral = withdrawal + info.collateral_damage as i64;
    [("attack_power", attack), ("moves", moves), ("speed", speed), ("withdrawal", withdrawal), ("siege_and_collateral", collateral)]
}

/// [`attack_role_steps`] for an attacker of cities ([`Role::CityAttack`]).
fn city_attack_role_steps(d: &GameData, u: UnitType) -> [(&'static str, i64); 3] {
    let info = &d.units[u];
    let attack = type_attack_power(d, u) as i64 * (100 + info.city_attack_modifier.max(-50)) as i64 / 100;
    let speed = attack + attack * speed_percent(info) / 100;
    let collateral = speed + info.collateral_damage as i64 * 2;
    [("attack_power", attack), ("speed", speed), ("siege_and_collateral", collateral)]
}

/// The power [`best_unit`] gives a unit type in the Attack role (without its `ai_weight`).
pub(crate) fn attack_role_power(d: &GameData, u: UnitType) -> i64 {
    attack_role_steps(d, u)[4].1
}

/// The power [`best_unit`] gives a unit type in the CityAttack role (without its `ai_weight`).
pub(crate) fn city_attack_role_power(d: &GameData, u: UnitType) -> i64 {
    city_attack_role_steps(d, u)[2].1
}

/// Best unit this city can train for `role`, by power per production turn. Upkeep in the price
/// and a peacetime army only from the cities that train good units were measured and reverted
/// (docs/AI_LOG.md, "Unit choices and an upgrade reserve").
pub fn best_unit(g: &Game, c: CityId, role: Role) -> Option<UnitType> {
    best_unit_where(g, c, role, |_| true)
}

/// The attacker city `c` trains for `role` as player's attacker number `attackers` (those alive
/// and in training, from 0): [`best_unit`], except that while that is a tier-1 unit the back-row
/// share of each squad's places is a tier-1 back-row unit ([`back_row_unit`]), so early squads
/// stand 2+1 at size 3, 2+2 at size 4, and 3+2 at size 5. Ad hoc (docs/EARLY_UNITS.md,
/// "Tier-1 roots"): the Slinger and the Mystic are weaker than a Warrior by the power
/// `best_unit` weighs, so it never picks them on its own. Past tier 1 every place gets
/// `best_unit`: a back row at any tier was measured and not kept (docs/AI_LOG.md, "The back row
/// past tier 1").
pub(crate) fn attacker_unit(g: &Game, c: CityId, role: Role, attackers: i32) -> Option<UnitType> {
    let best = best_unit(g, c, role)?;
    let cap = g.player_squad_places(g.cities[c].owner).max(1);
    let front = (cap + 1) / 2;
    if g.d.units[best].tier <= 1 && attackers.rem_euclid(cap) >= front {
        if let Some(u) = back_row_unit(g, c) {
            return Some(u);
        }
    }
    Some(best)
}

/// A tier-1 fighter whose preferred row is not the front (the Slinger, the Mystic; not a
/// scout, a caster that builds nodes or a hero) that city `c` can train, the one its owner has
/// fewest of, so the squads get a mix of them. Not a healer: a unit whose action from the row it
/// prefers is a heal (`GameData::engage_kind`; the Mender and the Lightbringer) deals no damage
/// from there, and in the battle lab 3 Warriors and 2 Menders beat 5 Warriors 22.8% of the time,
/// where 5 Warriors win 50.5%, with 2 Slingers 55% and 2 Mystics 62% (docs/AI_LOG.md, "The
/// tier-1 back row without healers").
fn back_row_unit(g: &Game, c: CityId) -> Option<UnitType> {
    let d = g.d;
    let cands: Vec<UnitType> = d
        .units
        .keys()
        .filter(|&u| {
            let info = &d.units[u];
            info.domain_type == Some(DomainType::DOMAIN_LAND)
                && info.tier == 1
                && info.attack_rating() > 0
                && !info.found
                && !is_hero(d, info)
                && !siege_engine(info)
                && !matches!(info.default_unit_ai_type, Some(UnitAIType::UNITAI_EXPLORE) | Some(UnitAIType::UNITAI_MAGE))
                && info.engage_row_order.is_some_and(|o| o[0] != 0)
                && d.engage_kind(u) != ActionKind::Heal
                && g.city_offers_unit(c, u)
                && g.city_can_train(c, u, false, false, false, false)
        })
        .collect();
    // The one of which the player has the fewest (alive or in training), the cheapest on a tie
    // (the Slinger first), then the first.
    let p = g.cities[c].owner;
    let have = |u: UnitType| {
        let alive = g.players[p].units.iter().filter(|&&x| g.units[x].unit_type == u).count() as i32;
        alive + g.players[p].cities.iter().filter(|&&o| g.city_first_unit_order(o, u).is_some()).count() as i32
    };
    cands.into_iter().min_by_key(|&u| (have(u), d.units[u].production_cost))
}

/// A defender that takes longer than this many turns, and than twice as long as the quickest real
/// defender the city trains, is not chosen ([`defender_max_turns`]). Ad hoc.
const DEFENDER_MAX_TURNS: i64 = 40;

/// The most turns a defender may take in a city that can train `cands` (each with its turns): a city
/// that asks for a garrison does not wait 100 turns or more for a stronger unit while a Warrior takes
/// 17. The quickest is taken among the units that defend a city at least as well as a Warrior (an
/// Apprentice or a Novice is no garrison); without one there is no limit.
fn defender_max_turns(d: &GameData, cands: &[(UnitType, i64)]) -> i64 {
    static WARRIOR: OnceLock<Option<UnitType>> = OnceLock::new();
    let Some(warrior) = *WARRIOR.get_or_init(|| d.ty::<UnitType>("UNIT_WARRIOR")) else { return i64::MAX };
    let real = type_city_defense(d, &d.units[warrior]);
    let quickest = cands.iter().filter(|&&(u, _)| type_city_defense(d, &d.units[u]) >= real).map(|&(_, turns)| turns).min();
    quickest.map_or(i64::MAX, |turns| DEFENDER_MAX_TURNS.max(turns * 2))
}

/// `best_unit` among the unit types `keep` accepts.
pub(crate) fn best_unit_where(g: &Game, c: CityId, role: Role, keep: impl Fn(UnitType) -> bool) -> Option<UnitType> {
    let d = g.d;
    let mut best: Option<(UnitType, i64)> = None;
    dlog::begin(g, g.cities[c].owner, "unit", role.name());
    let domain = if role.sea() { DomainType::DOMAIN_SEA } else { DomainType::DOMAIN_LAND };
    let cands: Vec<(UnitType, i64)> = d
        .units
        .keys()
        .filter(|&u| {
            let info = &d.units[u];
            info.domain_type == Some(domain)
                && role_ok(d, info, role)
                && keep(u)
                && g.city_offers_unit(c, u)
                && g.city_can_train(c, u, false, false, false, false)
                && (!harms_its_city(g, c, u) || may_harm(g, c, role))
        })
        .map(|u| (u, national_turns(g, c, u, g.city_production_turns_left_unit(c, u, 0).max(1) as i64) + harm_turns(g, c, u)))
        .collect();
    let max_turns = if role == Role::Defense { defender_max_turns(d, &cands) } else { i64::MAX };
    for (u, turns) in cands {
        let info = &d.units[u];
        dlog::open("unit");
        let mut log = dlog::Steps::new("unit", 0);
        let power = match role {
            Role::Defense => type_city_defense(d, info),
            Role::Attack | Role::Hero | Role::SeaHero | Role::Siege => {
                let mut steps = attack_role_steps(d, u);
                if role == Role::Siege {
                    steps[4].1 += (info.bombard_rate * 20) as i64 + info.collateral_damage as i64 * 2;
                }
                for (name, total) in steps {
                    log.at(name, total);
                }
                steps[4].1
            }
            Role::CityAttack => {
                let steps = city_attack_role_steps(d, u);
                for (name, total) in steps {
                    log.at(name, total);
                }
                steps[2].1
            }
            Role::Worker => 100 + info.work_rate as i64,
            Role::SeaWorker => 100,
            Role::Transport => info.cargo_space as i64 * 100 + info.moves as i64 * 30 + info.attack_rating() as i64 / 2,
            Role::SeaExplore => info.moves as i64 * 60 + info.attack_rating() as i64 + 50 * i64::from(info.unit_ai_type[UnitAIType::UNITAI_EXPLORE_SEA]),
            Role::Settler => 100,
            Role::Mage | Role::Priest | Role::Explore => 100 + info.moves as i64 * 10 + info.tier as i64 * 50,
        } + info.ai_weight as i64;
        // (What the roles without named terms measure.)
        log.at("role", power - info.ai_weight as i64);
        log.at("ai_weight", power);
        // (The Warrens give a goblin's hammers two of them.)
        let made = if crate::code_effects::copied_here(g, c, u) { 2 } else { 1 };
        let rate = match role {
            Role::Worker | Role::Settler | Role::SeaWorker | Role::Transport | Role::SeaExplore => dlog::Rate::per(1000, turns),
            _ => dlog::Rate::square(1000 * made, turns + 4),
        };
        let barred = if power <= 0 {
            "no value for the role"
        } else if turns > max_turns {
            "takes too long"
        } else {
            ""
        };
        dlog::option("unit", role.name(), &info.base.type_, power, rate, barred);
        if !barred.is_empty() {
            continue;
        }
        // Strength matters more than cost: weaker but cheaper units only win by a margin.
        let score = match role {
            Role::Worker | Role::Settler | Role::SeaWorker | Role::Transport | Role::SeaExplore => power * 1000 / turns,
            _ => power * power / 100 * 1000 * made / (turns + 4),
        };
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((u, score));
        }
    }
    best.map(|(u, _)| u)
}

/// Does training `u` harm city `c`: a Beast of Agares, which costs the city that trains it, unless it
/// is an Infernal one, [`BEAST_CITIZENS`] citizens and [`BEAST_DISORDER`] turns of disorder
/// (`Game::ev_unit_built`)?
fn harms_its_city(g: &Game, c: CityId, u: UnitType) -> bool {
    static BEAST: OnceLock<(Option<UnitType>, Option<CivilizationType>)> = OnceLock::new();
    let (beast, infernal) = *BEAST.get_or_init(|| (g.d.ty::<UnitType>("UNIT_BEAST_OF_AGARES"), g.d.ty::<CivilizationType>("CIVILIZATION_INFERNAL")));
    beast == Some(u) && infernal != Some(g.city_civilization_type(c))
}

const BEAST_CITIZENS: i32 = 4;
const BEAST_DISORDER: i64 = 4;

/// May city `c` train a unit that harms it ([`harms_its_city`]) for `role`: no capital, and no
/// defender (the city would be weaker for it).
fn may_harm(g: &Game, c: CityId, role: Role) -> bool {
    role != Role::Defense && !g.city_is_capital(c)
}

/// What the harm of [`harms_its_city`] costs city `c`, in turns of its production: the disorder, and
/// the food to grow its citizens back at a hammer each. 0 for the other units. Ad hoc.
fn harm_turns(g: &Game, c: CityId, u: UnitType) -> i64 {
    if !harms_its_city(g, c, u) {
        return 0;
    }
    let (p, population) = (g.cities[c].owner, g.cities[c].population);
    let food: i32 = ((population - BEAST_CITIZENS).max(1)..population).map(|n| g.player_get_growth_threshold(p, n)).sum();
    BEAST_DISORDER + (food / g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(1)) as i64
}

/// `turns` (city `c`'s turns to train `u`) at the over-limit price when `u` is a national unit
/// whose units alive and in production elsewhere already fill its limit. The rules price a
/// national unit past its limit by the units alive only (docs/PORTING.md, "Changes from FFH2"),
/// so without this several cities each start one at the normal cost while fewer are alive, and
/// all but the first few finish at `NATIONAL_UNIT_OVER_LIMIT_COST_PERCENT` (cities keep a limited
/// unit's order): early Skirmishers came by fives at 250 hammers each.
fn national_turns(g: &Game, c: CityId, u: UnitType, turns: i64) -> i64 {
    let d = g.d;
    let p = g.cities[c].owner;
    let priced = d.units[u].unit_class_type.is_some_and(|k| g.player_is_over_unit_class_limit(p, k));
    if national_full(g, c, u) && !priced {
        turns * d.defines.national_unit_over_limit_cost_percent.max(100) as i64 / 100
    } else {
        turns // the rules' price, if any, is in `turns` already
    }
}

/// Would one more `u` from city `c` be a national unit past its limit: its owner's units of
/// that class alive and in production in other cities fill the limit (the rules price it by the
/// units alive only: [`national_turns`]).
pub(crate) fn national_full(g: &Game, c: CityId, u: UnitType) -> bool {
    let d = g.d;
    let Some(k) = d.units[u].unit_class_type.filter(|&k| ffh_core::utils::is_soft_limited_unit_class(d, k)) else { return false };
    let own = i32::from(g.city_first_unit_order(c, u).is_some());
    g.player_get_unit_class_count_plus_making(g.cities[c].owner, k) - own >= d.unit_classes[k].max_player_instances
}

/// The strongest unit this city can train for `role`, whatever it costs.
fn strongest_unit(g: &Game, c: CityId, role: Role) -> Option<UnitType> {
    let d = g.d;
    d.units
        .keys()
        .filter(|&u| d.units[u].domain_type == Some(DomainType::DOMAIN_LAND) && role_ok(d, &d.units[u], role) && g.city_offers_unit(c, u) && g.city_can_train(c, u, false, false, false, false))
        // Not a national unit past its limit, nor an elemental past the Elemental Foundry's (its
        // price is several times the cost below).
        .filter(|&u| !d.units[u].unit_class_type.is_some_and(|k| g.player_is_over_unit_class_limit(g.cities[c].owner, k)))
        .filter(|&u| !g.player_is_over_train_unit_limit(g.cities[c].owner, u))
        .filter(|&u| !harms_its_city(g, c, u) || may_harm(g, c, role))
        .max_by_key(|&u| (type_attack_power(d, u), d.units[u].production_cost, std::cmp::Reverse(u)))
}

/// Is there a foreign city a missionary of `r` from city `c` could convert: one we may visit
/// (`units::abroad_city`), revealed to us, on `c`'s landmass within 15 plots.
fn abroad_targets(g: &Game, p: PlayerId, c: CityId, r: ReligionType) -> bool {
    let team = g.players[p].team;
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let area = g.map.plots[g.city_plot(c)].area;
    g.civ_player_ids().any(|q| {
        q != p
            && g.players[q].alive
            && g.players[q].cities.iter().any(|&oc| {
                let op = g.city_plot(oc);
                g.map.plots[op].area == area
                    && g.map.plots[op].revealed[team]
                    && g.plot_distance(x, y, g.cities[oc].x, g.cities[oc].y) <= 15
                    && crate::units::abroad_city(g, p, oc, r)
            })
    })
}

/// The cities of `c`'s owner a missionary of `r` from `c` converts (`units::missionary`): no outpost,
/// without `r`, on `c`'s landmass within 15 plots; none where our cities drop `r`.
pub(crate) fn cities_to_convert(g: &Game, c: CityId, r: ReligionType) -> Vec<CityId> {
    let p = g.cities[c].owner;
    if g.player_cities_drop_religion(p, r) {
        return Vec::new();
    }
    let area = g.map.plots[g.city_plot(c)].area;
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let wants = |&o: &CityId| {
        let city = &g.cities[o];
        !city.has_religion[r] && !city.outpost && g.map.plots[g.city_plot(o)].area == area && g.plot_distance(x, y, city.x, city.y) <= 15
    };
    g.players[p].cities.iter().copied().filter(wants).collect()
}

/// The missionary city `c` trains for the city of ours without the state religion that gains most by
/// it, on its landmass within 15 plots, and his score as a building's (value per turn of
/// production, step 9 of `decide`). `None` while one of ours lives or is in training. The city
/// gains the happiness the state religion gives there, the gold a shrine of ours makes of it, and
/// the best building the religion opens there, which its own hammers build after him: so a
/// missionary for a Temple scores as the Temple would with his turns added. Where one faith pays
/// (Theocracy), that too: half of it where an inquisitor must follow him. At the odds of the
/// spread, about four in five as abroad.
fn missionary_home(g: &Game, c: CityId) -> Option<(UnitType, i32)> {
    let d = g.d;
    let p = g.cities[c].owner;
    let r = g.player_get_state_religion(p)?;
    let without = cities_to_convert(g, c, r);
    // (One at a time; while one faith pays, one more for every three cities.)
    let one_faith = crate::one_faith::pays(g, p);
    if without.is_empty() || missionaries_of(g, p, r) > if one_faith { without.len() as i32 / 3 } else { 0 } {
        return None;
    }
    let u = best_missionary(g, c, r)?;
    let turns = g.city_production_turns_left_unit(c, u, 0).max(1) + 3;
    let opens: Vec<BuildingType> = d
        .buildings
        .keys()
        .filter(|&b| {
            let info = &d.buildings[b];
            (info.prereq_religion == Some(r) || info.is_state_religion) && !g.order_may_be_empire(OrderType::ORDER_CONSTRUCT, b.i()) && g.player_can_construct(p, b, false, false, false)
        })
        .collect();
    let shrine = if crate::units::abroad_religion(g, p) == Some(r) { SHRINE_CITY_VALUE } else { 0 };
    let best = without
        .into_iter()
        .map(|o| {
            let faith = if one_faith { crate::one_faith::city_points(g, o) * if g.city_religion_count(o) == 0 { 2 } else { crate::one_faith::share(g, o, r) / 50 } / 2 } else { 0 };
            let at_once = shrine + faith + crate::valuation::happiness_points(g, o, g.players[p].state_religion_happiness.max(0));
            let building = opens.iter().filter(|&&b| g.city_num_building(o, b) == 0).map(|&b| {
                let value = building_value(g, o, b, 0).max(0);
                (at_once + value) * 100 / (turns + g.city_production_turns_left_building(o, b, 0).max(1))
            });
            building.max().unwrap_or(0).max(at_once * 100 / turns)
        })
        .max()?;
    let score = best * 4 / 5;
    (score > 0).then_some((u, score))
}

pub(crate) fn best_missionary(g: &Game, c: CityId, r: ReligionType) -> Option<UnitType> {
    g.d.units.keys().filter(|&u| {
        let info = &g.d.units[u];
        info.unit_ai_type[UnitAIType::UNITAI_MISSIONARY] && info.religion_spreads[r] > 0
    }).find(|&u| g.city_offers_unit(c, u) && g.city_can_train(c, u, false, false, false, false))
}

/// Marginal value of building `b` in city `c` (roughly: value points per turn, a hammer being
/// worth 15 as in the governor).
/// The marginal score (value per turn, see step 9 of `decide`) a building must clear to be built
/// while the army is short -- the ladder's existing army-short bar, shared by the economy gate and
/// step 9 (lifted from a literal so the two stay identical).
const ECON_BUILD_BAR: i32 = 40;
/// Most turns a city spends on an elite national unit with spare production (step 11 of `decide`).
const ELITE_MAX_TURNS: i32 = 20;

/// The gold a turn a shrine of ours makes of one more city with its religion, in [`building_value`]
/// points.
const SHRINE_CITY_VALUE: i32 = 80;

/// What a missionary sent abroad is worth in [`building_value`] points: the shrine's gold a turn
/// for the city it converts ([`SHRINE_CITY_VALUE`]), at the odds of reaching it and spreading (a city without a
/// religion takes it almost surely; one with another religion about four times in five).
const MISSIONARY_ABROAD_VALUE: i32 = 60;

/// The specialist slots of building `info` that open a job in city `c`: not those of a kind its
/// owner's civics (Guilds, Scholarship, Liberty, Theocracy) or its perk allow without limit.
fn new_slots(g: &Game, c: CityId, info: &BuildingInfo) -> i32 {
    info.specialist_count.iter_enumerated().filter(|&(s, &n)| n != 0 && !g.city_specialist_unlimited(c, s)).map(|(_, &n)| n).sum()
}

/// What building `info` adds to every specialist its owner `p` has now, assigned and free, in all
/// its cities (the Great Library's research for Sages, the Guild of Hammers' hammer for Engineers,
/// the Hall of Kings' culture for all): each point at the weight of a flat one. With `economy`,
/// its commerce, gold and research only ([`economy_value`]).
fn specialist_bonus(g: &Game, p: PlayerId, info: &BuildingInfo, economy: bool) -> i32 {
    let extra = info.specialist_extra_commerce;
    let nothing = extra == [0; CommerceType::NUM]
        && info.specialist_yield_change.iter().all(|y| *y == [0; YieldType::NUM])
        && info.specialist_commerce_change.iter().all(|m| *m == [0; CommerceType::NUM]);
    if nothing {
        return 0;
    }
    let yw = crate::valuation::eaten_weights(g, p, crate::valuation::BUILDING_YIELD_WEIGHTS);
    let cw = crate::valuation::BUILDING_COMMERCE_WEIGHTS;
    let yield_counts = |i: usize| !economy || i == YieldType::YIELD_COMMERCE.idx();
    let commerce_counts = |i: usize| !economy || i == CommerceType::COMMERCE_GOLD.idx() || i == CommerceType::COMMERCE_RESEARCH.idx();
    g.d.specialists
        .keys()
        .map(|s| {
            let n: i32 = g.players[p].cities.iter().map(|&o| g.cities[o].specialist_count[s] + g.cities[o].free_specialist_count[s]).sum();
            let yields: i32 = (0..YieldType::NUM).filter(|&i| yield_counts(i)).map(|i| info.specialist_yield_change[s][i] * yw[i]).sum();
            let commerce: i32 = (0..CommerceType::NUM).filter(|&i| commerce_counts(i)).map(|i| (info.specialist_commerce_change[s][i] + extra[i]) * cw[i]).sum();
            n * (yields + commerce) * 10
        })
        .sum()
}

/// The specialists building `info` gives its city: of any kind, and of the kinds it names (the
/// Great Library's Sage).
fn free_specialists(info: &BuildingInfo) -> i32 {
    info.free_specialist + info.free_specialist_count.iter().sum::<i32>()
}

/// What the free building `info` puts in each of `p`'s cities is worth (the Guild of Hammers'
/// Forges): in each city without one, its city's version of it, as the city itself would value it.
/// At least 0 in all: a city too small for its Forge today grows into it.
fn free_buildings_value(g: &Game, p: PlayerId, info: &BuildingInfo) -> i32 {
    let free = info.free_building_class.and_then(|k| g.player_get_civilization_type(p).and_then(|civ| g.d.civ_building(civ, k)));
    let Some(free) = free else { return 0 };
    let cities = g.players[p].cities.iter().filter(|&&o| !g.cities[o].outpost);
    let sum: i32 = cities
        .map(|&o| {
            let version = g.city_version_of_building(o, free);
            debug_assert!(g.d.buildings[version].free_building_class.is_none(), "a free building that gives a free building");
            if g.city_num_building(o, version) > 0 { 0 } else { dlog::aside(|| generic_building_value(g, o, version, 0)) }
        })
        .sum();
    sum.max(0)
}

/// The economy portion of [`building_value`] -- its gold/research commerce terms plus specialists,
/// great people and trade routes -- using the identical weights. A literal subset of
/// `building_value`'s own lines (keep the two in sync); keyed only off `CommerceType`/`YieldType`
/// constants and `BuildingInfo` fields, never a building name.
fn economy_value(g: &Game, c: CityId, b: BuildingType) -> i32 {
    let d = g.d;
    let info = &d.buildings[b];
    let p = g.cities[c].owner;
    let n_cities = g.players[p].cities.len() as i32;
    let pop = g.cities[c].population;
    let yw = crate::valuation::BUILDING_YIELD_WEIGHTS;
    let cw = crate::valuation::BUILDING_COMMERCE_WEIGHTS;
    let mut v = 0;
    // Commerce YIELD (building_value's yield block, commerce column = index 2 only).
    let ci = 2usize; // YieldType::YIELD_COMMERCE
    let comm = g.city_yield_rate(c, YieldType::YIELD_COMMERCE).max(0);
    v += info.yield_change[ci] * yw[ci] * 10;
    v += info.yield_modifier[ci] * comm * yw[ci] / 10;
    v += info.global_yield_modifier[ci] * comm * yw[ci] * n_cities.min(8) / 20;
    if info.sea_plot_yield_change[ci] != 0 {
        v += info.sea_plot_yield_change[ci] * crate::valuation::worked_water_plots(g, c) * yw[ci] * 10;
    }
    for bonus in d.bonuses.keys() {
        if info.bonus_yield_modifier[bonus][ci] != 0 && g.city_has_bonus(c, bonus) {
            v += info.bonus_yield_modifier[bonus][ci] * comm * yw[ci] / 10;
        }
    }
    // What the owner's civics add to its commerce (Guilds).
    let civic_commerce = |i: usize| info.building_class_type.map_or(0, |k| g.player_civic_building_commerce(p, k, CommerceType::from_usize(i)));
    // GOLD and RESEARCH commerce (building_value's commerce block, those columns only).
    for i in [CommerceType::COMMERCE_GOLD.idx(), CommerceType::COMMERCE_RESEARCH.idx()] {
        let rate = g.city_commerce_rate(c, CommerceType::from_usize(i)).max(0);
        v += (info.commerce_change[i] + info.obsolete_safe_commerce_change[i] + civic_commerce(i)) * cw[i] * 10;
        v += info.commerce_modifier[i] * rate * cw[i] / 10;
        v += info.global_commerce_modifier[i] * rate * cw[i] * n_cities.min(8) / 20;
        v += info.global_counter_commerce[i] * (g.get_global_counter() / 10 + 2) * cw[i] * 10;
    }
    // Specialists, great people, trade routes (building_value's own terms).
    v += new_slots(g, c, info) * 15 * (pop - 4).clamp(0, 8);
    v += info.great_people_rate_change * 40 + info.great_people_rate_modifier * pop / 4;
    v += free_specialists(info) * 120;
    v += specialist_bonus(g, p, info, true);
    if info.free_techs > 0 {
        v += info.free_techs * crate::valuation::free_tech_points(g, p);
    }
    v += crate::caravans::building_value(g, c, info); // trade routes (docs/TRADE.md)
    v
}

/// A building whose value is majority economy (research/commerce), so it should not wait behind the
/// surplus-army interleave in `decide`. A ratio of the same valuation, not a magic threshold.
fn is_economy_building(g: &Game, c: CityId, b: BuildingType, threat: i32) -> bool {
    let ev = economy_value(g, c, b);
    ev > 0 && ev * 2 >= building_value(g, c, b, threat).max(1)
}

/// What building `b` is worth in city `c`: the generic estimate, then the civilization's own
/// (civs/, e.g. a unique building whose effect lives in Python).
pub fn building_value(g: &Game, c: CityId, b: BuildingType, threat: i32) -> i32 {
    crate::ext::building_value(g, c, b, generic_building_value(g, c, b, threat)) // civ-mechanics, the cards (docs/CARDS.md), trait-play
}

/// What `free_promotion` of a building (the Tower of Eyes' Sentry) is worth in city `c` of `prod`
/// hammers: 6 a hammer up to 15, as a second free promotion counts, for the share of the city's units
/// whose unit combat may have it; 3 for one that helps against some unit combats only (the Demons'
/// Altar's Scourge). Nothing for what the cards price (an element: `cards_battle_arms`; Blessed and
/// Demon Slaying: `cards_battle_more`) and for the Prophecy Mark, which only moves the counter.
fn free_promotion_points(g: &Game, c: CityId, info: &BuildingInfo, prod: i32) -> i32 {
    let d = g.d;
    let Some(pr) = info.free_promotion.filter(|_| prod > 0) else { return 0 };
    let promo = &d.promotions[pr];
    if promo.attack_damage_type.is_some() || crate::cards_battle_more::slays(d, pr) || promo.modify_global_counter != 0 {
        return 0;
    }
    let weight = if promo.unit_combat_modifier_percent.iter().any(|&m| m != 0) { 3 } else { 6 };
    let share: i32 = d.unit_combats.keys().filter(|&k| promo.unit_combat[k]).map(|k| crate::code_effects::combat_share(g, c, k)).sum();
    weight * prod.min(15) * share.min(100) / 100
}

/// The generic part of [`building_value`].
fn generic_building_value(g: &Game, c: CityId, b: BuildingType, threat: i32) -> i32 {
    let d = g.d;
    let info = &d.buildings[b];
    let city = &g.cities[c];
    let p = city.owner;
    let n_cities = g.players[p].cities.len() as i32;
    let pop = city.population;
    let food = g.city_yield_rate(c, YieldType::YIELD_FOOD).max(0);
    let prod = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(0);
    let comm = g.city_yield_rate(c, YieldType::YIELD_COMMERCE).max(0);
    // Value of one point per turn of each yield / commerce type.
    let yw = crate::valuation::BUILDING_YIELD_WEIGHTS;
    let rates = [food, prod, comm];
    let mut v = 0;
    let mut log = dlog::Steps::new("building", 0);
    let fi = YieldType::YIELD_FOOD.idx();
    for i in 0..YieldType::NUM {
        // The city's own food is priced below, by the citizens it grows.
        if i != fi {
            // (With what the owner's civics add: Guilds.)
            v += (info.yield_change[i] + info.building_class_type.map_or(0, |k| g.player_civic_building_yield(p, k, YieldType::from_usize(i)))) * yw[i] * 10;
            v += info.yield_modifier[i] * rates[i] * yw[i] / 10;
            // On the water plots the citizens work (the Heron Throne).
            if info.sea_plot_yield_change[i] != 0 {
                v += info.sea_plot_yield_change[i] * crate::valuation::worked_water_plots(g, c) * yw[i] * 10;
            }
        }
        v += info.global_yield_modifier[i] * rates[i] * yw[i] * n_cities.min(8) / 20;
        log.at(["global_food", "production", "commerce_yield"][i], v);
    }
    // Food and food kept: the citizens they grow sooner within the horizon
    // (docs/AI_ARCHITECTURE.md, section 5.3).
    v += crate::valuation::food_points(g, c, crate::valuation::building_food(g, c, info));
    log.at("food", v);
    v += crate::valuation::food_kept_points(g, c, info.food_kept);
    log.at("food_kept", v);
    let cw = crate::valuation::BUILDING_COMMERCE_WEIGHTS;
    // What the owner's civics add to its commerce (Guilds).
    let civic_commerce = |i: usize| info.building_class_type.map_or(0, |k| g.player_civic_building_commerce(p, k, CommerceType::from_usize(i)));
    for i in 0..CommerceType::NUM {
        let rate = g.city_commerce_rate(c, CommerceType::from_usize(i)).max(0);
        v += (info.commerce_change[i] + info.obsolete_safe_commerce_change[i] + civic_commerce(i)) * cw[i] * 10;
        v += info.commerce_modifier[i] * rate * cw[i] / 10;
        v += info.global_commerce_modifier[i] * rate * cw[i] * n_cities.min(8) / 20;
        // Commerce per 10 points of the Armageddon counter (the Orrery of Ceridwen,
        // docs/CARDS.md): what it gives now, and two steps more as the counter rises.
        v += info.global_counter_commerce[i] * (g.get_global_counter() / 10 + 2) * cw[i] * 10;
        log.at(["gold", "research", "culture_points", "espionage"][i], v);
    }
    // Seeing the Armageddon cards ahead (the Orrery): no AI reads it yet; a little.
    v += info.doom_sight * 50;
    log.at("doom_sight", v);
    // Culture: the plots of the next border level, or what a cultural victory pays for it in the
    // cities it needs (docs/AI_ARCHITECTURE.md, section 5.3).
    let culture = crate::valuation::building_culture_x100(g, c, info);
    v += crate::valuation::victory_culture_points(g, c, culture).unwrap_or_else(|| crate::valuation::border_points(g, c, culture));
    log.at("culture", v);
    // A wider work area (the City of a Thousand Slums).
    v += crate::valuation::radius_points(g, c, info.plot_radius);
    log.at("plot_radius", v);

    // Happiness and health: the citizens they let work where the city's cap binds within the
    // horizon (docs/AI_ARCHITECTURE.md, section 5.3). The building's own by the rules, with what
    // the civics, the commerce sliders and events give it.
    let mut happy = g.city_building_happiness(c, b) + info.area_happiness + info.global_happiness;
    for bonus in d.bonuses.keys() {
        if info.bonus_happiness_changes[bonus] != 0 && g.city_has_bonus(c, bonus) {
            happy += info.bonus_happiness_changes[bonus];
        }
    }
    v += if info.no_unhappiness { crate::valuation::no_unhappiness_points(g, c) } else { crate::valuation::happiness_points(g, c, happy) };
    log.at("happiness", v);
    // The owner's other cities, each by its own caps: the area's only in the building's area.
    let (mut happy_elsewhere, mut health_elsewhere) = (0, 0);
    if info.area_happiness != 0 || info.global_happiness != 0 || info.area_health != 0 || info.global_health != 0 {
        let area = g.city_area(c);
        for &o in g.players[p].cities.iter().filter(|&&o| o != c) {
            let same = i32::from(g.city_area(o) == area);
            happy_elsewhere += crate::valuation::happiness_points(g, o, info.global_happiness + same * info.area_happiness);
            health_elsewhere += crate::valuation::health_points(g, o, info.global_health + same * info.area_health);
        }
    }
    v += happy_elsewhere;
    log.at("happiness_elsewhere", v);
    // No anger from rivals' civics in any of our cities (the Pillar of Chains).
    let anger = if info.no_civic_anger { crate::valuation::civic_anger(g, p) } else { 0 };
    if anger > 0 {
        for &o in &g.players[p].cities {
            v += crate::valuation::happiness_points(g, o, anger * g.cities[o].population / d.defines.percent_anger_divisor);
        }
    }
    log.at("civic_anger", v);
    // Less war weariness, here and in our other cities: the citizens it makes content.
    let calmed = crate::valuation::war_weariness_ended(g, c, info.war_weariness_modifier + info.global_war_weariness_modifier);
    v += crate::valuation::happiness_points(g, c, calmed);
    if info.global_war_weariness_modifier != 0 {
        for &o in g.players[p].cities.iter().filter(|&&o| o != c) {
            v += crate::valuation::happiness_points(g, o, crate::valuation::war_weariness_ended(g, o, info.global_war_weariness_modifier));
        }
    }
    log.at("war_weariness", v);
    // A hammer for each unhappiness, offset or not (the Governor's Manor, the Pillar of Chains),
    // the building's own included, at the city's production modifier: what the building adds, or
    // ends with the unhappiness.
    if !g.city_is_no_unhappiness(c) {
        let has = g.city_is_unhappy_production(c);
        let now = g.city_unhappy_level(c, 0);
        let more = match (info.no_unhappiness, info.unhappy_production) {
            (true, _) if has => -now,
            (false, true) if !has => (now - anger * pop / d.defines.percent_anger_divisor - calmed + (-happy).max(0)).max(0),
            // (Less war weariness is less unhappiness for the hammers another building makes of it.)
            (false, _) if has => -calmed,
            _ => 0,
        };
        if more != 0 {
            let pi = YieldType::YIELD_PRODUCTION;
            v += more * yw[pi.idx()] * 10 * g.city_base_yield_rate_modifier(c, pi, 0) / 100;
        }
    }
    log.at("unhappy_production", v);
    let mut health = g.city_building_good_health(c, b) + g.city_building_bad_health(c, b) + info.area_health + info.global_health;
    for bonus in d.bonuses.keys() {
        if info.bonus_health_changes[bonus] != 0 && g.city_has_bonus(c, bonus) {
            health += info.bonus_health_changes[bonus];
        }
    }
    v += crate::valuation::health_points(g, c, health);
    log.at("health", v);
    v += health_elsewhere;
    log.at("health_elsewhere", v);
    // A citizen more in every city of ours when it is built (the First Hearth).
    if info.global_population_change != 0 {
        v += g.players[p].cities.iter().map(|&o| crate::valuation::new_citizens_points(g, o, info.global_population_change)).sum::<i32>();
    }
    log.at("new_citizens", v);
    v += free_buildings_value(g, p, info);
    log.at("free_buildings", v);
    // Specialists slots in a big city.
    v += new_slots(g, c, info) * 15 * (pop - 4).clamp(0, 8);
    log.at("specialist_slots", v);
    v += info.great_people_rate_change * 40 + info.great_people_rate_modifier * pop / 4;
    log.at("great_people", v);
    v += free_specialists(info) * 120;
    log.at("free_specialist", v);
    v += specialist_bonus(g, p, info, false);
    log.at("specialist_bonus", v);
    if info.free_techs > 0 {
        v += info.free_techs * crate::valuation::free_tech_points(g, p);
        log.at("free_techs", v);
    }
    v += info.defense_modifier * if threat > 0 { 6 } else { 1 } / 2;
    log.at("defense", v);
    // Guard upgrades (Palisade -> Palisade Guard, Walls -> Wall Guard, etc.; docs/SIEGES.md):
    // upgrades every guard in the city's permanent squad at no upkeep. Worth double on exposed
    // border/frontier cities near barbarians or rivals.
    if let Some(new_guard) = info.guard_unit {
        let cur_rank = d.units[g.city_guard_type(c)].city_guard;
        let new_rank = d.units[new_guard].city_guard;
        if new_rank > cur_rank {
            let plot = g.city_plot(c);
            let exposed = threat > 0 || barbarians_near(g, p, plot, 4) || barbarian_lair_near(g, p, plot, 4) || crate::defense::rival_defenders(g, c) > 0;
            let mult = if exposed { 2 } else { 1 };
            v += (new_rank - cur_rank) * g.city_guard_cap(c) * 35 * mult;
        }
    }
    log.at("guard_upgrade", v);
    // Experience matters in cities that train units; that for one unit combat (the Ride of the
    // Nine Kings' for riders) for the share of the city's units it reaches.
    let xp: i32 = info.free_experience + info.domain_free_experience[DomainType::DOMAIN_LAND];
    v += xp * prod.min(15) * 4;
    for (combat, &n) in info.unit_combat_free_experience.iter_enumerated().filter(|&(_, &n)| n != 0) {
        v += n * prod.min(15) * 4 * crate::code_effects::combat_share(g, c, combat) / 100;
    }
    log.at("experience", v);
    // Experience in every city of ours (the Form of the Titan), each by its own hammers.
    if info.global_free_experience != 0 {
        let hammers: i32 = g.players[p].cities.iter().filter(|&&o| !g.cities[o].outpost).map(|&o| g.city_yield_rate(o, YieldType::YIELD_PRODUCTION).clamp(0, 15)).sum();
        v += info.global_free_experience * hammers * 4;
    }
    log.at("global_experience", v);
    // Ships' experience and hammers (the Shipyard, the Sea Haven): as experience and military
    // production count, for the share of the city's units that are ships.
    let (sea_xp, sea_prod) = (info.domain_free_experience[DomainType::DOMAIN_SEA], info.domain_production_modifier[DomainType::DOMAIN_SEA]);
    if sea_xp != 0 || sea_prod != 0 {
        v += (sea_xp * prod.min(15) * 4 + sea_prod * prod / 4) * crate::code_effects::naval_share(g, c) / 100;
    }
    log.at("ship_effects", v);
    // This game's own building effects: what the building gives the units it unlocks (about half
    // the units a training city makes), the free promotion and a second one, a promotion of the
    // owner's choice (the Shrine of the Champion), yields from bonuses, commerce per citizen, a faster guard muster.
    v += info.unlocked_unit_experience * prod.min(15) * 2;
    v += info.unlocked_unit_production_modifier.max(0) * prod / 8;
    v += (i32::from(info.unlocked_unit_promotion.is_some()) * 3 + i32::from(info.extra_free_promotion.is_some()) * 6 + info.free_promotion_pick * 6) * prod.min(15);
    v += free_promotion_points(g, c, info, prod);
    log.at("unlocked_units", v);
    for bonus in d.bonuses.keys() {
        let (flat, percent) = (info.bonus_yield_change[bonus], info.bonus_yield_modifier[bonus]);
        if (flat != [0; YieldType::NUM] || percent != [0; YieldType::NUM]) && g.city_has_bonus(c, bonus) {
            for i in 0..YieldType::NUM {
                if i != fi {
                    v += flat[i] * yw[i] * 10 + percent[i] * rates[i] * yw[i] / 10;
                }
            }
        }
    }
    log.at("bonus_yields", v);
    for i in 0..CommerceType::NUM {
        v += info.population_commerce[i] * pop * cw[i] / 10;
    }
    log.at("population_commerce", v);
    // The resources it gives, the golden age it starts, the spell resistance it moves.
    for bonus in [info.free_bonus, info.free_bonus2, info.free_bonus3].into_iter().flatten() {
        v += crate::mana::free_bonus_value(g, p, bonus, g.num_free_bonuses(b));
    }
    log.at("free_bonuses", v);
    if info.golden_age {
        v += crate::valuation::golden_age_points(g, p);
        log.at("golden_age", v);
    }
    v += crate::code_effects::spell_resistance_value(g, p, info);
    log.at("spell_resistance", v);
    v += info.guard_muster_change * 2;
    log.at("guard_muster", v);
    v += info.military_production_modifier * prod / 4;
    log.at("military_production", v);
    v += crate::caravans::building_value(g, c, info); // trade routes (docs/TRADE.md)
    log.at("trade_routes", v);
    v += info.worker_speed_modifier / 2;
    log.at("worker_speed", v);
    // Maintenance savings are gold (`valuation::gold_points`: the research a gold frees, more as
    // the reserve runs out; read only where there are any).
    let maintenance = g.cities[c].maintenance.max(0);
    if info.maintenance_modifier != 0 && maintenance > 0 {
        v += -info.maintenance_modifier * maintenance / 100 * crate::valuation::gold_points(g, p) / 100;
    }
    // A government center (the Summer and Winter Palace) shortens the distance our cities pay for and
    // ends the colony maintenance on its landmass: what the rules then take off each city that pays
    // now (`maintenance` is in hundredths of a gold).
    if info.government_center && !g.city_is_government_center(c) {
        let pays = |o: CityId, center: Option<CityId>| g.city_calculate_distance_maintenance_times100_with(o, center) + g.city_calculate_colony_maintenance_times100_with(o, center);
        let cities = g.players[p].cities.iter().filter(|&&o| g.cities[o].maintenance > 0);
        let saved: i32 = cities.map(|&o| (pays(o, None) - pays(o, Some(c))).max(0) * (g.cities[o].maintenance_modifier + 100).max(0) / 100).sum();
        v += saved * crate::valuation::gold_points(g, p) / 100;
    }
    log.at("maintenance", v);
    v += info.heal_rate_change * 2;
    log.at("healing", v);
    v += info.ai_weight;
    log.at("ai_weight", v);
    // Effects the rules implement in code, not in the data (the Warrens' copies, the Planar
    // Gate's creatures, ...).
    v += crate::code_effects::building_value(g, c, b, threat);
    log.at("code_effects", v);
    // The great-person cards' buildings (docs/CARDS.md).
    v += crate::ext::building_terms(g, c, b, threat);
    log.at("cards", v);
    if let Some(l) = g.players[p].personality_type.map(|l| &d.leader_heads[l]) {
        if info.building_class_type.is_some() && (l.favorite_early_wonder == info.building_class_type || l.favorite_late_wonder == info.building_class_type) {
            v += 400;
        }
        if l.favorite_wonder == Some(b) {
            v += 300;
        }
    }
    log.at("favourite_wonder", v);
    v
}

/// Compares the projects city `c` can create, for the decision log (`sanity.rs`).
#[cfg(test)]
pub(crate) fn compare_projects(g: &Game, c: CityId) {
    let _ = best_project(g, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A city with nothing left to build and no process known trains a soldier only while the
    /// treasury can carry one; else it builds nothing, and the way out of the deficit leads to the
    /// technology of a process.
    #[test]
    fn a_broke_city_with_nothing_to_build_trains_no_soldier() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 5, 5, true, true);
        let (warrior, worker) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<UnitType>("UNIT_WORKER"));
        for _ in 0..25 {
            g.player_init_unit(p, warrior, 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        for _ in 0..2 {
            g.player_init_unit(p, worker, 5, 5, Some(UnitAIType::UNITAI_WORKER), None);
        }
        while let Some(b) = d.buildings.keys().find(|&b| may_build(&g, c, b)) {
            g.city_set_num_real_building(c, b, 1);
        }
        assert!(nothing_to_build(&g, c) && !d.processes.keys().any(|pr| g.city_can_maintain(c, pr, false)));
        g.players[p].gold_per_turn = 500;
        assert!(matches!(fallback(&g, c), Some(Choice::Train(_, UnitAIType::UNITAI_ATTACK))), "{:?}", fallback(&g, c));
        g.players[p].gold_per_turn = -500;
        assert_eq!(fallback(&g, c), None);

        g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 20);
        let out = crate::finance::escape_tech(&g, p).expect("a way out of the deficit");
        assert!(d.processes.iter().any(|pr| pr.tech_prereq == Some(out)), "{}", d.techs[out].base.type_);
        // (A human's governed city must have an order.)
        g.players[p].human = true;
        assert!(fallback(&g, c).is_some());
    }

    /// A vassal under the Economy mandate trains no barbarian force beyond the field soldiers its
    /// finances keep, and what they shed is soldiers, not ships.
    #[test]
    fn an_economy_vassal_keeps_two_field_soldiers_and_its_ships() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 5, 5, true, true);
        g.player_init_city(PlayerId(1), 15, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        let (t, master) = (g.players[p].team, g.players[PlayerId(1)].team);
        g.team_meet(t, master, false);
        g.team_set_vassal(t, master, true, false);
        assert!(g.team_is_a_vassal(t));
        g.teams[t].vassal_mandate = ffh_core::vassals::VassalMandate::Economy;
        g.players[p].gold_per_turn = 500;
        let (warrior, galley) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<UnitType>("UNIT_GALLEY"));
        for x in [6, 7, 8, 9] {
            g.player_init_unit(p, warrior, x, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        // (The three soldiers of a city's free garrison are not field soldiers.)
        for _ in 0..3 {
            g.player_init_unit(p, warrior, 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        for _ in 0..2 {
            g.player_init_unit(p, galley, 1, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        }
        assert_eq!(g.player_vassal_field_soldiers(p), 4);
        crate::finance::disband_military(&mut g, p);
        let field = |g: &Game| g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == warrior && g.map.plots[g.unit_plot(u)].plot_city.is_none()).count();
        let ships = g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == galley).count();
        assert_eq!((field(&g), ships, garrison(&g, p, g.city_plot(c)).0), (2, 2, 3));
        let asks = |g: &Game| decide(&crate::Ai::new(), g, c).map(|(_, why)| why);
        assert_ne!(asks(&g), Some("barbarian_force"));
        g.teams[t].vassal_mandate = ffh_core::vassals::VassalMandate::Steady;
        g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 10);
        for _ in 0..3 {
            g.player_init_unit(p, d.t::<UnitType>("UNIT_WORKER"), 5, 5, Some(UnitAIType::UNITAI_WORKER), None);
        }
        assert_eq!(asks(&g), Some("barbarian_force"), "under another mandate it does");
    }

    fn trains_garrison(g: &Game, c: CityId) -> bool {
        matches!(decide(&crate::Ai::new(), g, c), Some((Choice::Train(_, UnitAIType::UNITAI_CITY_DEFENSE), _)))
    }

    /// A missionary for a city of ours without the state religion is worth the Temple it opens there,
    /// with the turns he takes; none once every city has it or one is on his way.
    #[test]
    fn a_missionary_for_our_own_city_is_worth_what_the_religion_opens() {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_SHEAIM"]);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 4, 5, true, true);
        let other = g.player_init_city(p, 12, 5, true, true);
        let (veil, temple) = (d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_VEIL"));
        let team = g.players[p].team;
        for t in ["TECH_CORRUPTION_OF_SPIRIT", "TECH_PRIESTHOOD"] {
            g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(p), false, false);
        }
        g.city_set_has_religion(c, veil, true, false, false);
        g.city_set_has_religion(other, veil, false, false, false);
        g.player_set_last_state_religion(p, Some(veil));
        g.city_set_num_real_building(c, temple, 1);
        g.city_set_population(other, 6);
        // (The Temple alone: no happiness from the religion itself.)
        g.players[p].state_religion_happiness = 0;
        let (u, score) = missionary_home(&g, c).expect("a missionary");
        assert!(d.units[u].religion_spreads[veil] > 0);
        g.city_set_has_religion(other, veil, true, false, false);
        assert!(g.city_can_construct(other, temple, false, false, false));
        let built = building_value(&g, other, temple, 0) * 100 / (g.city_production_turns_left_building(other, temple, 0).max(1) + 3);
        assert!(score > 0 && score < built, "{score} of the Temple's {built}");
        assert_eq!(missionary_home(&g, c), None, "every city has it");
        g.city_set_has_religion(other, veil, false, false, false);
        g.player_init_unit(p, u, 4, 5, Some(UnitAIType::UNITAI_MISSIONARY), None);
        assert_eq!(missionary_home(&g, c), None, "one is on his way");
    }

    /// A building is worth the golden age it starts, the resources it gives (happiness, mana, metal)
    /// and, against casters, the spell resistance it moves.
    #[test]
    fn golden_ages_resources_and_spell_resistance_are_worth_something() {
        let mut g = crate::research::tests::cities_of([("CIVILIZATION_KHAZAD", "LEADER_KANDROS"), ("CIVILIZATION_AMURITES", "LEADER_VALLEDIA")]);
        let d = g.d;
        let (p, foe) = (PlayerId(0), PlayerId(1));
        let c = g.players[p].cities[0];
        g.city_set_population(c, 12);
        let b = |n: &str| d.t::<BuildingType>(n);
        let age = crate::valuation::golden_age_points(&g, p);
        assert!(age > 0);
        assert!(generic_building_value(&g, c, b("BUILDING_BONE_PALACE"), 0) >= age);
        let gift = |g: &Game, n: &str, k| crate::mana::free_bonus_value(g, p, d.t::<BonusType>(n), k);
        assert!(gift(&g, "BONUS_IRON", 3) > 0 && gift(&g, "BONUS_IRON", 3) <= 200);
        let ale = d.buildings[b("BUILDING_BREWERY")].free_bonus.unwrap();
        assert_eq!(crate::mana::free_bonus_value(&g, p, ale, 0), 0);
        let first = crate::mana::free_bonus_value(&g, p, ale, 2);
        assert!(first > 0, "a large city is short of happiness");
        g.city_change_free_bonus(c, ale, 1);
        assert_eq!(crate::mana::free_bonus_value(&g, p, ale, 2), 0, "more of a luxury makes nobody happier");
        let resist = |g: &Game| crate::code_effects::spell_resistance_value(g, p, &d.buildings[b("BUILDING_TOWER_OF_ALTERATION")]);
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        g.player_init_unit(p, d.t("UNIT_AXEMAN"), x, y, None, None);
        assert_eq!(resist(&g), 0, "no caster met");
        let home = g.players[foe].cities[0];
        let (x, y) = (g.cities[home].x, g.cities[home].y);
        g.player_init_unit(foe, d.t("UNIT_ADEPT"), x, y, Some(UnitAIType::UNITAI_MAGE), None);
        let (ours, theirs) = (g.players[p].team, g.players[foe].team);
        g.team_meet(ours, theirs, false);
        assert!(resist(&g) > 0);
    }

    /// Workers are counted on each landmass apart, for none crosses the sea: a city overseas trains
    /// its first one whatever stands at home, and one overseas is none for the cities at home. A
    /// strait our team crosses joins the two; on one landmass every worker counts wherever it is.
    #[test]
    fn a_city_overseas_trains_its_own_worker() {
        let p = PlayerId(0);
        let worker_unit = UnitAIType::UNITAI_WORKER;
        for (sea, there) in [(true, true), (true, false), (false, true)] {
            let mut g = if sea { crate::testkit::two_landmass_game(4) } else { crate::testkit::one_landmass_game(4) };
            let d = g.d;
            let (home, colony) = (g.player_init_city(p, 5, 5, true, true), g.player_init_city(p, 14, 5, true, true));
            let team = g.players[p].team;
            for t in ["TECH_EXPLORATION", "TECH_AGRICULTURE", "TECH_MINING"] {
                g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(p), false, false);
            }
            for (c, x) in [(home, 5), (colony, 14)] {
                g.city_change_population(c, 2);
                for _ in 0..2 {
                    g.player_init_unit(p, d.t("UNIT_WARRIOR"), x, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
                }
            }
            // The workers stand on one side, the city asked is on the other.
            let (asked, x) = if there { (colony, 5) } else { (home, 14) };
            for _ in 0..5 {
                g.player_init_unit(p, d.t("UNIT_WORKER"), x, 5, Some(worker_unit), None);
            }
            let first = |g: &Game| matches!(decide(&crate::Ai::new(), g, asked), Some((Choice::Train(_, UnitAIType::UNITAI_WORKER), "first_worker")));
            assert_eq!(Land::all(&g, p).len(), if sea { 2 } else { 1 });
            assert_eq!(first(&g), sea, "two landmasses: {sea}, the colony asked: {there}");
            let land = Land::at(&g, p, g.city_plot(asked));
            assert_eq!(count_workers(&g, p, &land), if sea { 0 } else { 5 });
            if sea {
                let ferries = d.techs.keys().find(|&t| d.techs[t].strait_crossing).expect("a tech that crosses straits");
                g.teams[team].has_tech[ferries] = true;
                assert_eq!(Land::all(&g, p).len(), 1, "the strait at x = 10 joins them");
                assert_eq!(count_workers(&g, p, &Land::at(&g, p, g.city_plot(asked))), 5);
                assert!(!first(&g));
            }
        }
    }

    /// Every civilization's worker is trained as one: the Mud Golem too, though it has a defense.
    #[test]
    fn every_civilization_has_a_worker_to_train() {
        let d = ffh_data::global();
        let class = d.t::<UnitClassType>("UNITCLASS_WORKER");
        for civ in d.civilizations.keys().filter(|&c| d.civilizations[c].ai_playable) {
            if let Some(u) = d.civ_unit(civ, class) {
                assert!(role_ok(d, &d.units[u], Role::Worker), "{}: {}", d.type_name(civ), d.type_name(u));
            }
        }
        assert!(!role_ok(d, &d.units[d.t::<UnitType>("UNIT_WARRIOR")], Role::Worker));
        // The Cairn Golem is used up on a hill: no soldier and no garrison.
        let golem = &d.units[d.t::<UnitType>("UNIT_CAIRN_GOLEM")];
        for role in [Role::Defense, Role::Attack, Role::CityAttack] {
            assert!(golem.attack_rating() > 0 && !role_ok(d, golem, role));
        }
    }

    /// A capital whose Palace alone was destroyed builds it again; no other city does, which would
    /// move the capital, and nobody while it stands.
    #[test]
    fn a_destroyed_palace_is_built_again_in_the_capital() {
        let mut g = crate::testkit::one_landmass_game_with(47, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let p = PlayerId(0);
        let cities = [(3, 4), (7, 4), (11, 4), (15, 4)].map(|(x, y)| g.player_init_city(p, x, y, true, true));
        let (capital, other) = (cities[0], cities[1]);
        assert_eq!(g.player_get_capital_city(p), Some(capital));
        let palace = d.buildings.keys().find(|&b| d.buildings[b].capital && g.city_num_building(capital, b) > 0).expect("the first city's Palace");
        assert!(!building_allowed(&g, capital, palace) && !building_allowed(&g, other, palace));
        g.city_set_num_real_building(capital, palace, 0);
        assert_eq!(g.city_num_building(capital, palace), 0);
        assert!(g.city_can_construct(capital, palace, false, false, false), "the rules let it be rebuilt");
        assert!(building_allowed(&g, capital, palace) && !building_allowed(&g, other, palace));
        g.city_set_num_real_building(capital, palace, 1);
        assert!(!building_allowed(&g, capital, palace));
    }

    /// A Beast of Agares eats 4 citizens and stops its city for 4 turns: never in the capital nor for
    /// a garrison, and its price counts the harm, except in an Infernal city.
    #[test]
    fn a_beast_of_agares_is_priced_with_its_harm() {
        let mut g = crate::testkit::one_landmass_game_with(46, &["CIVILIZATION_SHEAIM"]);
        let d = g.d;
        let p = PlayerId(0);
        let beast = d.t::<UnitType>("UNIT_BEAST_OF_AGARES");
        let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_MALEVOLENT_DESIGNS"), true, Some(p), false, false);
        let capital = g.player_init_city(p, 4, 5, true, true);
        let other = g.player_init_city(p, 12, 5, true, true);
        g.players[p].last_state_religion = Some(veil);
        for c in [capital, other] {
            g.city_set_population(c, 8);
            g.city_set_has_religion(c, veil, true, false, false);
            g.city_set_num_real_building(c, d.t("BUILDING_TEMPLE_OF_THE_VEIL"), 1);
            assert!(g.city_can_train(c, beast, false, false, false, false));
        }
        let picks = |g: &Game, c: CityId, role: Role| best_unit_where(g, c, role, |u| u == beast) == Some(beast);
        assert!(g.city_is_capital(capital) && !picks(&g, capital, Role::Attack));
        assert_ne!(strongest_unit(&g, capital, Role::Attack), Some(beast));
        assert!(picks(&g, other, Role::Attack));
        assert!(!picks(&g, other, Role::Defense));
        assert!(harm_turns(&g, other, beast) > BEAST_DISORDER);
        assert_eq!(harm_turns(&g, other, d.t("UNIT_WARRIOR")), 0);
        // An Infernal city (a Tolerant owner's) loses nothing.
        g.players[p].assimilation = true;
        g.cities[capital].civ = Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL"));
        assert!(!harms_its_city(&g, capital, beast));
    }

    /// The garrison quota counts the guards (the owner's rule, docs/SIEGES.md): a city whose five
    /// guards meet it trains no soldier for it; under a threat above the guards' power the
    /// emergency still trains soldiers.
    #[test]
    fn guards_meet_the_quota_but_not_an_overwhelming_threat() {
        let mut g = crate::testkit::one_landmass_game(43);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        let plot = g.city_plot(c);
        let (n, power, soldiers) = garrison(&g, p, plot);
        assert_eq!((n, soldiers), (g.city_guard_cap(c), 0));
        assert!(power > 0);
        assert_eq!(local_threat(&g, p, plot, 3), 0);
        assert!(!trains_garrison(&g, c), "the guards meet the quota");
        // A horde next to it: more than the guards hold.
        let b = g.barbarian_player();
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        for _ in 0..8 {
            g.player_init_unit(b, axe, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let threat = local_threat(&g, p, plot, 3);
        assert!(threat > power * 3 / 2, "threat {threat} against the guards' {power}");
        assert!(trains_garrison(&g, c), "soldiers beside the guards");
    }

    /// A weak guard (a conquered city's squad, a mustered guard) adds its power but no head until it
    /// has healed to half its HP: a city whose guards are all weak counts no defender and trains one.
    #[test]
    fn weak_guards_count_no_head_until_healed() {
        let mut g = crate::testkit::one_landmass_game(43);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        let plot = g.city_plot(c);
        let (_, whole, _) = garrison(&g, p, plot);
        let guards = g.city_guard_units(c);
        let max = g.d.defines.max_hit_points;
        for &u in &guards {
            g.units[u].damage = max - max * g.d.defines.guard_conquest_hp_percent / 100;
        }
        let (n, weak, soldiers) = garrison(&g, p, plot);
        assert_eq!((n, soldiers, counted_guards(&g, c)), (0, 0, 0));
        assert!(weak > 0 && weak < whole, "power {weak} of {whole}");
        assert!(trains_garrison(&g, c), "no defender by head: the city trains one");
        for &u in &guards {
            g.units[u].damage = max / 2;
        }
        assert_eq!((garrison(&g, p, plot).0, counted_guards(&g, c)), (guards.len() as i32, guards.len() as i32));
        assert!(!trains_garrison(&g, c), "healed to half: the guards meet the quota again");
    }

    /// The tier-1 back row takes no healer (a heal from the row it prefers): a city that can train
    /// the Mender gets a Slinger, though its owner has Slingers and no Mender.
    #[test]
    fn the_tier1_back_row_takes_no_healer() {
        let mut g = crate::testkit::one_landmass_game(43);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        let d = g.d;
        let civ = g.player_get_civilization_type(p).expect("a civilization");
        let unit_of = |class: &str| d.civ_unit(civ, d.t::<UnitClassType>(class)).expect("the civilization's unit of the class");
        let herbalist = d.civ_building(civ, d.t::<BuildingClassType>("BUILDINGCLASS_HERBALIST")).expect("a Herbalist");
        g.city_set_num_real_building(c, herbalist, 1);
        let (mender, slinger) = (unit_of("UNITCLASS_NOVICE"), unit_of("UNITCLASS_SLINGER"));
        assert_eq!(d.engage_kind(mender), ActionKind::Heal);
        assert!(g.city_can_train(c, mender, false, false, false, false) && g.city_can_train(c, slinger, false, false, false, false));
        for _ in 0..2 {
            g.player_init_unit(p, slinger, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let u = back_row_unit(&g, c).expect("a back-row unit");
        assert_eq!(u, slinger, "{}", d.units[u].base.type_);
    }

    /// The priests whose spells the AI casts on the map are trained as priests, and one upgraded to a
    /// soldier fights in the army, while a high priest stays a caster.
    #[test]
    fn healing_priests_are_trained_as_priests() {
        let d = ffh_data::global();
        let unit = |name: &str| d.t::<UnitType>(name);
        for name in ["UNIT_PRIEST_OF_LEAVES", "UNIT_PRIEST_OF_THE_VEIL", "UNIT_PRIEST_OF_KILMORPH", "UNIT_PRIEST_OF_THE_ORDER", "UNIT_PRIEST_OF_THE_OVERLORDS", "UNIT_PRIEST_OF_THE_EMPYREAN"] {
            assert!(role_ok(d, &d.units[unit(name)], Role::Priest), "{name}");
        }
        for name in ["UNIT_HIGH_PRIEST_OF_LEAVES", "UNIT_GRIGORI_MEDIC", "UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES", "UNIT_ADEPT"] {
            assert!(!role_ok(d, &d.units[unit(name)], Role::Priest), "{name}");
        }
        let (medic, attack) = (Some(UnitAIType::UNITAI_MEDIC), Some(UnitAIType::UNITAI_ATTACK));
        for name in ["UNIT_PALADIN", "UNIT_EIDOLON", "UNIT_DRUID"] {
            assert_eq!(soldier_from_healer(d, medic, unit(name)), attack, "{name}");
        }
        assert_eq!(soldier_from_healer(d, Some(UnitAIType::UNITAI_WARWIZARD), unit("UNIT_PALADIN")), attack, "marching with a stack");
        assert_eq!(soldier_from_healer(d, medic, unit("UNIT_HIGH_PRIEST_OF_LEAVES")), None);
        assert_eq!(soldier_from_healer(d, Some(UnitAIType::UNITAI_CITY_DEFENSE), unit("UNIT_PALADIN")), None);
    }

    /// At war a city that can train a priest is asked for one, once what comes before it (the
    /// garrison, the first army, workers, settlers) is there, and for no second while its army is
    /// small.
    #[test]
    fn a_war_asks_for_a_priest() {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_LJOSALFAR"]);
        let d = g.d;
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        g.player_init_city(PlayerId(1), 15, 5, true, true);
        let (t0, t1) = (g.players[p].team, g.players[PlayerId(1)].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        let leaves = d.t::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES");
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_PRIESTHOOD"), true, Some(p), false, false);
        g.city_set_has_religion(c, leaves, true, false, false);
        g.player_set_last_state_religion(p, Some(leaves));
        assert_eq!(g.player_get_state_religion(p), Some(leaves));
        assert_eq!(best_unit(&g, c, Role::Priest), None, "no temple");
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TEMPLE_OF_LEAVES"), 1);
        let unit = d.t::<UnitType>("UNIT_PRIEST_OF_LEAVES");
        assert_eq!(best_unit(&g, c, Role::Priest), Some(unit));
        // An income that carries the units given below.
        g.players[p].gold_per_turn = 1000;
        let ai = crate::Ai::new();
        let mut asked = false;
        for _ in 0..100 {
            match decide(&ai, &g, c) {
                Some((Choice::Train(u, UnitAIType::UNITAI_MEDIC), why)) => {
                    assert_eq!((u, why), (unit, "priest"));
                    asked = true;
                    break;
                }
                // Anything asked for before it is given.
                Some((Choice::Train(u, a), _)) => {
                    g.player_init_unit(p, u, 4, 5, Some(a), None);
                }
                Some((Choice::Construct(b), _)) => g.city_set_num_real_building(c, b, 1),
                other => panic!("no priest asked for: {other:?}"),
            }
        }
        assert!(asked, "no priest asked for");
        assert_eq!(priest(&g, c, 0), Some(Choice::Train(unit, UnitAIType::UNITAI_MEDIC)));
        g.player_init_unit(p, unit, 4, 5, Some(UnitAIType::UNITAI_MEDIC), None);
        assert_eq!(priest(&g, c, 9), None, "one is enough");
        assert!(priest(&g, c, 10).is_some(), "a second with ten attackers");
        g.player_init_unit(p, unit, 4, 5, Some(UnitAIType::UNITAI_MEDIC), None);
        assert_eq!(priest(&g, c, 50), None, "two at most");
    }

    #[test]
    fn heroes_are_trained_as_heroes() {
        let d = ffh_data::global();
        let info = |name: &str| &d.units[d.t::<UnitType>(name)];
        // The Hero promotion makes a hero whatever the default AI.
        for name in ["UNIT_WILBOMAN", "UNIT_WAR_MACHINE"] {
            assert!(role_ok(d, info(name), Role::Hero), "{name} is trained as a hero");
            assert!(!role_ok(d, info(name), Role::Attack), "{name} is no army attacker");
        }
        // So does a spellcaster of strength 0 with the hero AI, and a hero ship at sea.
        assert!(role_ok(d, info("UNIT_CORLINDALE"), Role::Hero));
        assert!(role_ok(d, info("UNIT_BLACK_WIND"), Role::SeaHero) && Role::SeaHero.sea());
        assert!(role_ok(d, info("UNIT_DONAL"), Role::Hero));
        assert!(!role_ok(d, info("UNIT_AXEMAN"), Role::Hero) && !role_ok(d, info("UNIT_ADEPT"), Role::Hero));
    }

    /// Guard-upgrading buildings (Palisade, Walls) get credit for raising the city's guard rank,
    /// doubled when exposed to barbarians or threats, and lose that credit once the city already
    /// has an equal or stronger guard building.
    #[test]
    fn guard_upgrading_buildings_are_valued_more_when_exposed() {
        let mut g = crate::testkit::one_landmass_game(43);
        let p = PlayerId(0);
        let cap = g.player_init_city(p, 4, 5, true, true);
        let c = g.player_init_city(p, 10, 5, true, true);
        let palisade = g.d.t::<BuildingType>("BUILDING_PALISADE");
        let walls = g.d.t::<BuildingType>("BUILDING_WALLS");
        // Capital already has Palace Guard (rank 3 > Palisade Guard rank 2), so Palisade adds no guard bonus there.
        assert!(building_value(&g, cap, palisade, 0) < building_value(&g, c, palisade, 0));
        // Non-capital starts with Town Guard (rank 1): both Palisade (rank 2) and Walls (rank 4) upgrade it.
        let safe_pal = building_value(&g, c, palisade, 0);
        let safe_walls = building_value(&g, c, walls, 0);
        assert!(safe_walls > safe_pal && safe_pal >= 100, "palisade={safe_pal}, walls={safe_walls}");
        // A nearby barbarian doubles the guard-upgrade valuation.
        let b = g.barbarian_player();
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        g.player_init_unit(b, w, 13, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let exposed_pal = building_value(&g, c, palisade, 0);
        let exposed_walls = building_value(&g, c, walls, 0);
        assert!(exposed_pal > safe_pal && exposed_walls > safe_walls, "exposed should outvalue safe: pal {safe_pal}->{exposed_pal}, walls {safe_walls}->{exposed_walls}");
        // Once Walls are built, Palisade no longer upgrades the city's guards.
        g.city_set_num_real_building(c, walls, 1);
        assert!(building_value(&g, c, palisade, 0) < safe_pal, "palisade loses guard bonus once walls stand");
    }

    /// A city held only by guards (`soldiers == 0`) trains a soldier when threatened by half its
    /// guard defense (before the guards are ground down to defeat), and stops once a soldier joins.
    #[test]
    fn guards_exposed_trains_a_soldier_before_guards_are_overwhelmed() {
        let mut g = crate::testkit::one_landmass_game(43);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        let plot = g.city_plot(c);
        let (_, power, soldiers) = garrison(&g, p, plot);
        assert_eq!(soldiers, 0);
        let b = g.barbarian_player();
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        // Add barbarians until threat is at least half of guard defense but still below 1.5x.
        while local_threat(&g, p, plot, 3) * 2 < power {
            g.player_init_unit(b, w, 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let threat = local_threat(&g, p, plot, 3);
        assert!(threat * 2 >= power && threat <= power * 3 / 2, "threat={threat}, power={power}");
        assert!(trains_garrison(&g, c), "guard-only city under real threat trains a soldier");
        // Adding a soldier beside the guards clears `guards_exposed` (threat is still <= 1.5x defense).
        g.player_init_unit(p, w, 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let (_, new_power, new_soldiers) = garrison(&g, p, plot);
        assert_eq!(new_soldiers, 1);
        assert!(threat * 2 <= new_power * 3);
        assert!(!trains_garrison(&g, c), "one soldier beside the guards holds against moderate threat");
    }

    /// A barbarian city at (6, 5) of a game with barbarians, its queue empty.
    fn barbarian_city(seed: u32) -> (Game, CityId) {
        let mut g = crate::testkit::one_landmass_game(seed);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        let b = g.barbarian_player();
        let c = g.player_init_city(b, 6, 5, true, true);
        g.city_clear_order_queue(c);
        (g, c)
    }

    /// Makes city `c` a band-1 True Wonder stronghold whose garrison (Warriors holding the city) is
    /// `short` units below its staff.
    fn stronghold_short_by(g: &mut Game, c: CityId, short: i32) {
        let d = g.d;
        let wonder = d.techs.keys().find(|&t| ffh_core::deck::is_true_wonder(d, t) && ffh_core::deck::wonder_band(d, t) == 1).unwrap();
        g.cities[c].wonder = Some(wonder);
        let b = g.cities[c].owner;
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        let n = g.city_stronghold_staff(c).unwrap() - short;
        for _ in 0..n {
            g.player_init_unit(b, warrior, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        // (The city's guards stand there too and are not counted.)
        assert_eq!(g.city_stronghold_garrison(c), n);
    }

    /// A stronghold whose garrison equals its staff trains nothing.
    #[test]
    fn a_full_stronghold_trains_nothing() {
        let (mut g, c) = barbarian_city(31);
        stronghold_short_by(&mut g, c, 0);
        choose(&crate::Ai::new(), &mut g, c);
        assert!(g.cities[c].order_queue.is_empty(), "no order: {:?}", g.cities[c].order_queue);
    }

    /// A stronghold one unit short of its staff trains one unit of the list as a city defender:
    /// a unit the list itself would send out as a raider, and not the Acheron, which the list
    /// would put first here.
    #[test]
    fn a_stronghold_short_of_its_staff_trains_a_defender() {
        let (mut g, c) = barbarian_city(31);
        stronghold_short_by(&mut g, c, 1);
        let acheron = g.d.t::<UnitType>("UNIT_ACHERON");
        assert!(g.city_can_train(c, acheron, true, false, false, false), "the list would train the Acheron here");
        assert_eq!(g.unit_class_created_count[g.d.t::<UnitClassType>("UNITCLASS_ACHERON")], 0);
        choose(&crate::Ai::new(), &mut g, c);
        let q = &g.cities[c].order_queue;
        assert_eq!(q.len(), 1, "{q:?}");
        assert_eq!(q[0].order_type, OrderType::ORDER_TRAIN);
        let unit = UnitType::from_usize(q[0].data1 as usize);
        assert_ne!(unit, acheron);
        assert_eq!(g.cf_barb_unit_ai(unit), UnitAIType::UNITAI_ATTACK_CITY, "a unit the list makes a raider");
        assert_eq!(q[0].data2, UnitAIType::UNITAI_CITY_DEFENSE.i());
    }

    /// A barbarian city without a True Wonder still trains from FfH's list.
    #[test]
    fn a_plain_barbarian_city_trains_from_the_list() {
        let (mut g, c) = barbarian_city(31);
        assert_eq!(g.city_stronghold_staff(c), None);
        choose(&crate::Ai::new(), &mut g, c);
        let q = &g.cities[c].order_queue;
        assert!(!q.is_empty());
        assert_eq!(q[0].order_type, OrderType::ORDER_TRAIN);
    }

    /// Two cities of ours in one area, the second with `angry` citizens above its happiness cap and
    /// `sick` above its health cap; the first with room to spare.
    fn city_and_neighbour(angry: i32, sick: i32) -> (Game, CityId, CityId) {
        let (mut g, c) = crate::valuation::tests::city_with_room(12, 12);
        let o = g.player_init_city(PlayerId(0), 14, 5, true, true);
        g.city_set_population(o, 5);
        for (x, happy, health) in [(c, 12, 12), (o, -angry, -sick)] {
            let room = g.city_happy_level(x) - g.city_unhappy_level(x, 0);
            g.city_change_extra_happiness(x, happy - room);
            let room = g.city_good_health(x) - g.city_bad_health(x, false, 0);
            g.city_change_extra_health(x, health - room);
        }
        (g, c, o)
    }

    /// The Governor's Manor is worth a hammer for each unhappiness of its city, its own included,
    /// though happiness offsets it; once. In a city without unhappiness, none.
    #[test]
    fn hammers_from_unhappiness_count() {
        let (mut g, c) = crate::valuation::tests::city_with_room(12, 12);
        let manor = g.d.t::<BuildingType>("BUILDING_GOVERNORS_MANOR");
        assert!(g.city_angry_population(c, 0) == 0 && g.city_unhappy_level(c, 0) > 0);
        let hammers = (g.city_unhappy_level(c, 0) + 1) * 150 * g.city_base_yield_rate_modifier(c, YieldType::YIELD_PRODUCTION, 0) / 100;
        let with = generic_building_value(&g, c, manor, 0);
        // (Another building gives them already.)
        g.cities[c].unhappy_production = 1;
        assert_eq!(with - generic_building_value(&g, c, manor, 0), hammers);
        g.cities[c].unhappy_production = 0;
        g.city_change_no_unhappiness_count(c, 1);
        let none = generic_building_value(&g, c, manor, 0);
        g.cities[c].unhappy_production = 1;
        assert_eq!(generic_building_value(&g, c, manor, 0), none);
    }

    /// Ships' experience and hammers (a Shipyard) count by the share of our units that are ships.
    #[test]
    fn ship_effects_count_by_our_ships() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game(43);
        let c = g.player_init_city(p, 4, 3, true, true);
        let d = g.d;
        let shipyard = d.t::<BuildingType>("BUILDING_SHIPYARD");
        assert!(g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) > 0);
        for _ in 0..3 {
            g.player_init_unit(p, d.t("UNIT_WARRIOR"), 4, 3, None, None);
        }
        assert_eq!(generic_building_value(&g, c, shipyard, 0), 0, "no ships");
        for _ in 0..3 {
            g.player_init_unit(p, d.t("UNIT_TRIREME"), 4, 2, None, None);
        }
        assert!(generic_building_value(&g, c, shipyard, 0) > 0, "half our units are ships");
    }

    /// Two Bannor cities of 5 citizens with room to grow, each making 20 hammers and 20 commerce
    /// more than its citizens work.
    fn two_busy_cities() -> (Game, CityId, CityId) {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 6, 5, true, true);
        let o = g.player_init_city(p, 14, 5, true, true);
        for x in [c, o] {
            g.city_set_population(x, 5);
            g.city_change_extra_happiness(x, 12);
            g.city_change_extra_health(x, 12);
            g.city_change_base_yield_rate(x, YieldType::YIELD_PRODUCTION, 20);
            g.city_change_base_yield_rate(x, YieldType::YIELD_COMMERCE, 20);
        }
        (g, c, o)
    }

    /// The Guild of Hammers is worth the Forge it puts in each city that has none.
    #[test]
    fn a_wonder_is_worth_the_buildings_it_gives() {
        let (mut g, c, o) = two_busy_cities();
        let (guild, forge) = (g.d.t::<BuildingType>("BUILDING_GUILD_OF_HAMMERS"), g.d.t::<BuildingType>("BUILDING_FORGE"));
        let there = generic_building_value(&g, o, forge, 0);
        assert!(there > 0 && generic_building_value(&g, c, forge, 0) > 0);
        let with = generic_building_value(&g, c, guild, 0);
        g.city_set_num_real_building(o, forge, 1);
        assert_eq!(with - generic_building_value(&g, c, guild, 0), there);
    }

    /// What a wonder adds to every specialist counts by the specialists we have, in any city.
    #[test]
    fn a_bonus_to_specialists_counts_by_our_specialists() {
        let (mut g, c, o) = two_busy_cities();
        let d = g.d;
        let (library, hall) = (d.t::<BuildingType>("BUILDING_GREAT_LIBRARY"), d.t::<BuildingType>("BUILDING_HALL_OF_KINGS"));
        let values = |g: &Game| (generic_building_value(g, c, library, 0), economy_value(g, c, library), generic_building_value(g, c, hall, 0));
        let before = values(&g);
        g.city_change_free_specialist_count(o, d.t::<SpecialistType>("SPECIALIST_SCIENTIST"), 2);
        let after = values(&g);
        let cw = crate::valuation::BUILDING_COMMERCE_WEIGHTS;
        let research = 2 * cw[CommerceType::COMMERCE_RESEARCH.idx()] * 10;
        assert_eq!((after.0 - before.0, after.1 - before.1), (research, research), "a research a Sage");
        assert_eq!(after.2 - before.2, 2 * 2 * cw[CommerceType::COMMERCE_CULTURE.idx()] * 10, "two culture a specialist");
    }

    /// A building's yield percentage for a resource counts where the city has the resource.
    #[test]
    fn a_percentage_from_a_resource_counts_with_the_resource() {
        let (mut g, c, _) = two_busy_cities();
        let brewery = g.d.t::<BuildingType>("BUILDING_BREWERY");
        let commerce = g.city_yield_rate(c, YieldType::YIELD_COMMERCE);
        assert!(commerce >= 20);
        let before = (generic_building_value(&g, c, brewery, 0), economy_value(&g, c, brewery));
        g.city_change_num_bonuses(c, g.d.t::<BonusType>("BONUS_CORN"), 1);
        assert_eq!(g.city_yield_rate(c, YieldType::YIELD_COMMERCE), commerce);
        let worth = 10 * commerce * crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_COMMERCE.idx()] / 10;
        assert_eq!((generic_building_value(&g, c, brewery, 0) - before.0, economy_value(&g, c, brewery) - before.1), (worth, worth));
    }

    /// The Form of the Titan's experience counts by what each city of ours trains, the Shrine of
    /// the Champion's promotion by what its own city does.
    #[test]
    fn experience_everywhere_and_a_free_pick_count_by_the_hammers() {
        let (mut g, c, o) = two_busy_cities();
        let (titan, shrine) = (g.d.t::<BuildingType>("BUILDING_FORM_OF_THE_TITAN"), g.d.t::<BuildingType>("BUILDING_SHRINE_OF_THE_CHAMPION"));
        let hammers = |g: &Game, x: CityId| g.city_yield_rate(x, YieldType::YIELD_PRODUCTION).clamp(0, 15);
        assert_eq!((hammers(&g, c), hammers(&g, o)), (15, 15));
        let (all, pick) = (generic_building_value(&g, c, titan, 0), generic_building_value(&g, c, shrine, 0));
        g.city_set_base_yield_rate(o, YieldType::YIELD_PRODUCTION, 5);
        assert!(hammers(&g, o) < 15);
        assert_eq!(all - generic_building_value(&g, c, titan, 0), 2 * (15 - hammers(&g, o)) * 4);
        assert_eq!(generic_building_value(&g, c, shrine, 0), pick, "another city's hammers");
        g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 5);
        assert!(hammers(&g, c) < 15);
        assert_eq!(pick - generic_building_value(&g, c, shrine, 0), 6 * (15 - hammers(&g, c)));
    }

    /// Experience for riders alone (the Ride of the Nine Kings) counts by the share of our units
    /// that ride: nothing without one, and all 10 points of it.
    #[test]
    fn experience_for_a_unit_combat_counts_by_its_share() {
        let (mut g, c, _) = two_busy_cities();
        let (d, p) = (g.d, PlayerId(0));
        let ride = d.t::<BuildingType>("BUILDING_RIDE_OF_THE_NINE_KINGS");
        let mounted = d.t::<UnitCombatType>("UNITCOMBAT_MOUNTED");
        for _ in 0..3 {
            g.player_init_unit(p, d.t("UNIT_WARRIOR"), 6, 5, None, None);
        }
        assert_eq!(crate::code_effects::combat_share(&g, c, mounted), 0);
        let none = generic_building_value(&g, c, ride, 0);
        for _ in 0..3 {
            g.player_init_unit(p, d.t("UNIT_HORSEMAN"), 6, 5, None, None);
        }
        let share = crate::code_effects::combat_share(&g, c, mounted);
        assert!(share > 0);
        assert_eq!(generic_building_value(&g, c, ride, 0) - none, 10 * 15 * 4 * share / 100);
        // Without a rider it was worth no more in a city of many hammers than in one of few.
        for u in g.players[p].units.clone() {
            if g.unit_get_unit_combat_type(u) == Some(mounted) {
                g.unit_kill(u, false, None);
            }
        }
        g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 5);
        let fewer = 15 - g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).clamp(0, 15);
        assert_eq!(generic_building_value(&g, c, ride, 0), none - 6 * fewer, "only Morale, for every unit, counts by the hammers");
    }

    /// The promotion a building gives the units trained there counts by the hammers, for the units
    /// that may have it: Sentry in full for Warriors, Scourge at half, none for casters. What the
    /// cards price (the Altar's Blessed) and the Prophecy Mark are not counted here.
    #[test]
    fn a_buildings_free_promotion_counts_for_the_units_that_take_it() {
        let (mut g, c, _) = two_busy_cities();
        let (d, p) = (g.d, PlayerId(0));
        let b = |name: &str| d.t::<BuildingType>(name);
        let tower = b("BUILDING_TOWER_OF_EYES");
        let points = |g: &Game, name: &str| free_promotion_points(g, c, &d.buildings[b(name)], 20);
        // (A city's guards are units of its owner too.)
        crate::testkit::remove_guards(&mut g);
        assert!(g.players[p].units.is_empty());
        assert!(g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) >= 15);
        let none = generic_building_value(&g, c, tower, 0);
        let warrior = g.player_init_unit(p, d.t("UNIT_WARRIOR"), 6, 5, None, None);
        assert_eq!(generic_building_value(&g, c, tower, 0) - none, 6 * 15);
        assert_eq!(points(&g, "BUILDING_TOWER_OF_EYES"), 6 * 15);
        assert_eq!(points(&g, "BUILDING_WAYFARERS_CAIRN"), 6 * 15);
        assert_eq!(points(&g, "BUILDING_DEMONS_ALTAR"), 3 * 15);
        assert_eq!(points(&g, "BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL"), 0, "cards_battle_more prices it");
        assert_eq!(points(&g, "BUILDING_PROPHECY_OF_RAGNAROK"), 0);
        assert_eq!(points(&g, "BUILDING_SECOND_SKY"), 0, "for scouts only");
        g.unit_kill(warrior, false, None);
        g.player_init_unit(p, d.t("UNIT_ADEPT"), 6, 5, None, None);
        assert_eq!(points(&g, "BUILDING_TOWER_OF_EYES"), 0, "no caster takes Sentry");
        assert_eq!(points(&g, "BUILDING_RELIQUARY"), 6 * 15);
    }

    /// The Heron Throne is worth a hammer for each water plot the city's citizens work.
    #[test]
    fn hammers_on_the_water_count_by_the_plots_worked() {
        let mut g = crate::testkit::one_landmass_game(43);
        let c = g.player_init_city(PlayerId(0), 6, 3, true, true);
        g.city_set_population(c, 2);
        g.cities[c].occupation_timer = 5; // no culture level: the borders are worth nothing either way
        let n = g.city_num_city_plots(c) as usize;
        for i in 0..n {
            if g.cities[c].working_plot[i] {
                g.city_set_working_plot(c, i, false);
            }
        }
        let water: Vec<usize> = (1..n).filter(|&i| g.city_index_plot(c, i).is_some_and(|q| g.plot_is_water(q))).collect();
        assert!(water.len() >= 2, "a coastal city");
        let throne = g.d.t::<BuildingType>("BUILDING_HERON_THRONE");
        let before = generic_building_value(&g, c, throne, 0);
        g.city_set_working_plot(c, water[0], true);
        g.city_set_working_plot(c, water[1], true);
        assert_eq!(generic_building_value(&g, c, throne, 0) - before, 2 * crate::code_effects::HAMMER);
    }

    /// A second government center is worth the maintenance the rules then take off our cities, so
    /// more in a far city than beside the capital, on one landmass and across the sea.
    #[test]
    fn a_government_center_is_worth_the_maintenance_it_ends() {
        let p = PlayerId(0);
        for mut g in [crate::testkit::one_landmass_game(43), crate::testkit::two_landmass_game(43)] {
            let palace = g.d.t::<BuildingType>("BUILDING_WINTER_PALACE");
            let cities: Vec<CityId> = [(3, 5), (6, 5), (13, 5), (16, 4), (16, 7)].iter().map(|&(x, y)| g.player_init_city(p, x, y, true, true)).collect();
            assert!(g.city_is_government_center(cities[0]) && !g.city_is_government_center(cities[3]));
            for &c in &cities {
                g.city_set_population(c, 8);
            }
            g.player_update_maintenance(p);
            let mut saving = |c: CityId| -> i32 {
                let gold = crate::valuation::gold_points(&g, p);
                let (paid, with) = (g.players[p].total_maintenance, generic_building_value(&g, c, palace, 0));
                // (The value of a city that is a center already lacks the term.)
                g.city_change_government_center_count(c, 1);
                let (pays, without) = (g.players[p].total_maintenance, generic_building_value(&g, c, palace, 0));
                g.city_change_government_center_count(c, -1);
                assert_eq!(with - without, (paid - pays) * gold / 100);
                with - without
            };
            let (near, far) = (saving(cities[1]), saving(cities[3]));
            assert!(far > near && far > 0, "near {near}, far {far}");
        }
    }

    /// Less war weariness is worth the citizens it makes content, here and, for a wonder's, in our
    /// other cities; nothing at peace.
    #[test]
    fn less_war_weariness_counts_by_the_citizens_it_calms() {
        let d = ffh_data::global();
        let dungeon = d.t::<BuildingType>("BUILDING_DUNGEON");
        let p = PlayerId(0);
        let (mut g, c, o) = city_and_neighbour(0, 0);
        g.players[p].war_weariness_modifier = 0;
        for x in [c, o] {
            g.city_set_population(x, 12);
        }
        assert_eq!(generic_building_value(&g, c, dungeon, 0), 0, "no war weariness");
        g.players[p].war_weariness_percent_anger = 500;
        for x in [c, o] {
            let room = g.city_happy_level(x) - g.city_unhappy_level(x, 0);
            g.city_change_extra_happiness(x, -3 - room);
        }
        // A quarter of 500 (in the anger's thousandths) of twelve citizens is one.
        assert_eq!(crate::valuation::war_weariness_ended(&g, c, -25), 1);
        let one = crate::valuation::happiness_points(&g, c, 1);
        assert!(one > 0);
        assert_eq!(generic_building_value(&g, c, dungeon, 0), one);
        // The Mercurian Gate's fifth less in every city.
        let gate = d.t::<BuildingType>("BUILDING_MERCURIAN_GATE");
        let there = crate::valuation::happiness_points(&g, o, 1);
        let with = generic_building_value(&g, c, gate, 0);
        g.city_change_no_unhappiness_count(o, 1);
        assert!(there > 0);
        assert_eq!(with - generic_building_value(&g, c, gate, 0), there);
    }

    /// A building's happiness from a civic and from the commerce sliders counts as its own.
    #[test]
    fn happiness_from_civics_and_sliders_counts() {
        let (mut g, c) = crate::valuation::tests::city_with_room(-1, 5);
        let (d, p) = (g.d, PlayerId(0));
        let yard = d.t::<BuildingType>("BUILDING_TRAINING_YARD");
        // (The leader's trait may give the yard some already.)
        g.player_change_extra_building_happiness(p, yard, -g.players[p].extra_building_happiness[yard]);
        assert_eq!(generic_building_value(&g, c, yard, 0), 0);
        g.player_change_extra_building_happiness(p, yard, 1);
        let one = crate::valuation::happiness_points(&g, c, 1);
        assert!(one > 0);
        assert_eq!(generic_building_value(&g, c, yard, 0), one);
        // A happiness for every 10% of gold (and no maintenance for the house to raise).
        let house = d.t::<BuildingType>("BUILDING_GAMBLING_HOUSE");
        g.cities[c].maintenance = 0;
        let gold = CommerceType::COMMERCE_GOLD.idx();
        g.players[p].commerce_percent[gold] = 0;
        let without = generic_building_value(&g, c, house, 0);
        g.players[p].commerce_percent[gold] = 40;
        assert_eq!(generic_building_value(&g, c, house, 0) - without, crate::valuation::happiness_points(&g, c, 4));
    }

    /// The Tower of Complacency is worth the citizens it puts back to work, less the hammers a
    /// Manor made of the unhappiness it ends.
    #[test]
    fn the_end_of_unhappiness_counts() {
        let tower = ffh_data::global().t::<BuildingType>("BUILDING_TOWER_OF_COMPLACENCY");
        let (mut g, c) = crate::valuation::tests::city_with_room(-2, 5);
        let ends = crate::valuation::no_unhappiness_points(&g, c);
        assert!(ends > 0);
        let with = generic_building_value(&g, c, tower, 0);
        g.cities[c].unhappy_production = 1;
        assert!(generic_building_value(&g, c, tower, 0) < with);
        g.cities[c].unhappy_production = 0;
        g.city_change_no_unhappiness_count(c, 1);
        assert_eq!(with - generic_building_value(&g, c, tower, 0), ends);
    }

    /// The Pillar of Chains is worth the civic anger it ends in each of our cities.
    #[test]
    fn the_end_of_civic_anger_counts() {
        let (mut g, c, o) = city_and_neighbour(0, 0);
        let (p, rival) = (PlayerId(0), PlayerId(1));
        let d = g.d;
        let pillar = d.t::<BuildingType>("BUILDING_PILLAR_OF_CHAINS");
        let republic = d.t::<CivicType>("CIVIC_REPUBLIC");
        g.player_init_city(rival, 16, 8, true, true);
        g.player_set_civics(rival, d.civics[republic].civic_option_type.unwrap(), Some(republic));
        assert_eq!(crate::valuation::civic_anger(&g, p), 200);
        // One of the second city's five citizens is angry over it.
        let room = g.city_happy_level(o) - g.city_unhappy_level(o, 0);
        g.city_change_extra_happiness(o, -1 - room);
        let with = generic_building_value(&g, c, pillar, 0);
        g.city_change_extra_happiness(o, 21);
        let content = generic_building_value(&g, c, pillar, 0);
        assert_eq!(with - content, {
            g.city_change_extra_happiness(o, -21);
            crate::valuation::happiness_points(&g, o, 1)
        });
        assert!(with > content);
    }

    /// A wonder's happiness and health in our other cities count by those cities' caps: nothing in
    /// a city that knows no unhappiness, nor, for an area's, in one across the sea.
    #[test]
    fn happiness_and_health_elsewhere_count_by_the_cities_there() {
        let d = ffh_data::global();
        let theatre = d.t::<BuildingType>("BUILDING_THEATRE_OF_DREAMS");
        let (mut g, c, o) = city_and_neighbour(1, 0);
        let angry = crate::valuation::happiness_points(&g, o, 1);
        assert!(angry > 0);
        let with = generic_building_value(&g, c, theatre, 0);
        g.city_change_no_unhappiness_count(o, 1);
        assert_eq!(with - generic_building_value(&g, c, theatre, 0), angry);
        // A health a city on the landmass, of a city with a sick citizen.
        let aquae = d.t::<BuildingType>("BUILDING_AQUAE_SUCELLUS");
        let sick_elsewhere = |mut g: Game, c: CityId, o: CityId| {
            for x in [c, o] {
                let room = g.city_good_health(x) - g.city_bad_health(x, false, 0);
                g.city_change_extra_health(x, 12 - room);
            }
            let healthy = generic_building_value(&g, c, aquae, 0);
            g.city_change_extra_health(o, -13);
            generic_building_value(&g, c, aquae, 0) - healthy
        };
        let (g, c, o) = city_and_neighbour(0, 0);
        assert_eq!(sick_elsewhere(g, c, o), crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_FOOD.idx()] * 10);
        let mut g = crate::testkit::two_landmass_game(43);
        let c = g.player_init_city(PlayerId(0), 5, 5, true, true);
        let o = g.player_init_city(PlayerId(0), 14, 5, true, true);
        assert!(g.city_area(c) != g.city_area(o));
        assert_eq!(sick_elsewhere(g, c, o), 0, "across the sea");
    }

    /// Specialist slots a civic makes unlimited anyway are worth nothing: a Library's Sage under
    /// Scholarship. A Market is worth more under Guilds, which adds to it.
    #[test]
    fn slots_of_an_unlimited_specialist_count_for_nothing() {
        let (mut g, c) = crate::valuation::tests::city_with_room(12, 12);
        let p = g.cities[c].owner;
        let d = g.d;
        let library = &d.buildings[d.t::<BuildingType>("BUILDING_LIBRARY")];
        assert_eq!(new_slots(&g, c, library), 1);
        let adopt = |g: &mut Game, name: &str| {
            let civic = d.t::<CivicType>(name);
            g.player_set_civics(p, d.civics[civic].civic_option_type.unwrap(), Some(civic));
        };
        adopt(&mut g, "CIVIC_SCHOLARSHIP");
        assert_eq!(new_slots(&g, c, library), 0);
        let market = d.t::<BuildingType>("BUILDING_MARKET");
        let plain = generic_building_value(&g, c, market, 0);
        adopt(&mut g, "CIVIC_GUILDS");
        assert!(generic_building_value(&g, c, market, 0) > plain);
    }

    /// A port builds a ship for a settler that waits there for one, not for any settler in it.
    #[test]
    fn a_ship_is_built_only_for_a_settler_that_waits_for_one() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR"]);
        crate::testkit::plains_are_sites(&mut g, p);
        let team = g.players[p].team;
        for tech in ["TECH_SAILING", "TECH_OPTICS"] {
            g.team_set_has_tech(team, g.d.t::<TechType>(tech), true, Some(p), false, false);
        }
        let c = g.player_init_city(p, 4, 3, true, true);
        let plot = g.city_plot(c);
        assert!(best_unit(&g, c, Role::Transport).is_some(), "a transport to train");
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 4, 3, Some(UnitAIType::UNITAI_SETTLE), None);
        let grp = g.units[u].group.unwrap();
        let ships = |g: &Game| {
            let orders = &g.cities[c].order_queue;
            orders.iter().filter(|o| o.order_type == OrderType::ORDER_TRAIN && crate::naval::is_transport_type(&g.d.units[UnitType::from_usize(o.data1 as usize)])).count()
        };
        emergency(&crate::Ai::new(), &mut g, p);
        assert_eq!(ships(&g), 0, "it only stands there");
        g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_LOAD_SETTLER), Some(plot), None);
        emergency(&crate::Ai::new(), &mut g, p);
        assert_eq!(ships(&g), 1, "it waits for a ship");
    }

    /// A ship of ours that cannot come to the port of a waiting settler does not keep it from training
    /// one; a ship that can does. None is trained where the new one would reach no site either.
    #[test]
    fn a_ship_on_another_sea_is_none_for_a_waiting_settler() {
        // Ice: none, round our ship alone, or between the port and the sites.
        for (ice, orders) in [("none", 0), ("ship", 1), ("sites", 0)] {
            let p = PlayerId(0);
            let mut g = crate::testkit::two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            crate::testkit::plains_are_sites(&mut g, p);
            let team = g.players[p].team;
            for tech in ["TECH_SAILING", "TECH_OPTICS"] {
                g.team_set_has_tech(team, g.d.t::<TechType>(tech), true, Some(p), false, false);
            }
            let c = g.player_init_city(p, 9, 3, true, true);
            let plot = g.city_plot(c);
            crate::testkit::cities_only_where(&mut g, |x, _| (12..=15).contains(&x));
            crate::testkit::cut_sea(&mut g, ice == "sites");
            if ice == "ship" {
                let feature = g.d.t::<FeatureType>("FEATURE_ICE");
                for (x, y) in (4..=6).flat_map(|x| (0..=2).map(move |y| (x, y))).filter(|&at| at != (5, 1)) {
                    let w = g.map.plot_xy(x, y).unwrap();
                    g.plot_set_feature_type(w, Some(feature));
                }
            }
            assert!(best_unit(&g, c, Role::Transport).is_some(), "a transport to train");
            assert!(!sites::sites_by_ship(&crate::Ai::new(), &g, p).is_empty(), "a site across the water");
            g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 5, 1, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
            let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 9, 3, Some(UnitAIType::UNITAI_SETTLE), None);
            let grp = g.units[u].group.unwrap();
            g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_LOAD_SETTLER), Some(plot), None);
            emergency(&crate::Ai::new(), &mut g, p);
            let ships = g.cities[c].order_queue.iter().filter(|o| o.order_type == OrderType::ORDER_TRAIN && crate::naval::is_transport_type(&g.d.units[UnitType::from_usize(o.data1 as usize)])).count();
            assert_eq!(ships, orders, "ice: {ice}");
        }
    }

    /// The facility for a better unit in a Tolerant leader's captured city: its founder's building
    /// for its founder's unit.
    #[test]
    fn a_captured_city_builds_its_founders_facility() {
        let (mut g, _, captured) = crate::testkit::tolerant_game(33, "CIVILIZATION_LUCHUIRP");
        let p = PlayerId(0);
        let d = g.d;
        let team = g.players[p].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_CONSTRUCTION"), true, Some(p), false, false);
        let studio = d.t::<BuildingType>("BUILDING_SCULPTORS_STUDIO");
        // All but built: it finishes soon at any production.
        g.cities[captured].building_production[studio] = g.city_production_needed_building(captured, studio) - 1;
        // (Under a threat no civilization's own facility comes first.)
        assert_eq!(enabler_building(&g, captured, 1), Some(studio), "for the Wood Golem");
    }

    /// A Bannor city that makes 10 hammers a turn and has `buildings`, its owner knowing `techs`.
    fn training_city(techs: &[&str], buildings: &[&str]) -> (Game, CityId) {
        let mut g = crate::testkit::one_landmass_game_with(33, &["CIVILIZATION_BANNOR"]);
        let p = PlayerId(0);
        let d = g.d;
        let c = g.player_init_city(p, 4, 5, true, true);
        for t in techs {
            g.team_set_has_tech(g.players[p].team, d.t::<TechType>(t), true, Some(p), false, false);
        }
        for b in buildings {
            g.city_set_num_real_building(c, d.t::<BuildingType>(b), 1);
        }
        let now = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
        g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 10 - now);
        (g, c)
    }

    /// Puts all but the last hammer into `b` in city `c`: under a threat only a quick build counts,
    /// so this is the one facility it can choose (the others take 10 turns).
    fn all_but_built(g: &mut Game, c: CityId, b: BuildingType) {
        g.cities[c].building_production[b] = g.city_production_needed_building(c, b) - 1;
    }

    /// The Archer that research learns Archery for (`research::defense_goal`) is worth its Archery
    /// Range and is then the defender the city trains, not a Warrior.
    #[test]
    fn a_city_trains_the_archer_research_asked_for() {
        let (mut g, c) = training_city(&["TECH_ARCHERY"], &[]);
        let d = g.d;
        let range = d.t::<BuildingType>("BUILDING_ARCHERY_RANGE");
        assert_eq!(best_unit(&g, c, Role::Defense), Some(d.t::<UnitType>("UNIT_WARRIOR")));
        all_but_built(&mut g, c, range);
        assert_eq!(enabler_building(&g, c, 1), Some(range));
        g.city_set_num_real_building(c, range, 1);
        assert_eq!(best_unit(&g, c, Role::Defense), Some(d.t::<UnitType>("UNIT_ARCHER")));
        // A plain attack strength is compared with the ratings alone.
        let archer = &d.units[d.t::<UnitType>("UNIT_ARCHER")];
        assert!(city_defense_rating(d, archer) < type_city_defense(d, archer));
        let warrior = &d.units[d.t::<UnitType>("UNIT_WARRIOR")];
        assert_eq!(city_defense_rating(d, warrior), type_city_defense(d, warrior));
    }

    /// A city that makes a hammer a turn trains the Warrior it can finish, not an Arquebus that
    /// takes several times as long; one that makes 20 trains the Arquebus.
    #[test]
    fn a_slow_city_trains_the_defender_it_can_finish() {
        let (mut g, c) = training_city(&["TECH_BLASTING_POWDER"], &[]);
        let d = g.d;
        g.city_change_num_bonuses(c, d.t::<BonusType>("BONUS_GUNPOWDER"), 1);
        let (warrior, arquebus) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<UnitType>("UNIT_ARQUEBUS"));
        assert!(g.city_can_train(c, arquebus, false, false, false, false));
        let make = |g: &mut Game, hammers: i32| {
            let now = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, hammers - now);
        };
        make(&mut g, 1);
        let turns = |g: &Game, u: UnitType| g.city_production_turns_left_unit(c, u, 0) as i64;
        assert!(turns(&g, arquebus) > DEFENDER_MAX_TURNS.max(turns(&g, warrior) * 2));
        assert_eq!(best_unit(&g, c, Role::Defense), Some(warrior));
        make(&mut g, 20);
        assert!(turns(&g, arquebus) <= DEFENDER_MAX_TURNS);
        assert_eq!(best_unit(&g, c, Role::Defense), Some(arquebus));
        // Where every real defender is slow the limit follows the quickest; an Apprentice sets none.
        let weak = d.t::<UnitType>("UNIT_APPRENTICE");
        assert_eq!(defender_max_turns(d, &[(weak, 20), (arquebus, 121)]), 242);
        assert_eq!(defender_max_turns(d, &[(weak, 20)]), i64::MAX);
    }

    /// The strongest attacker is the Elemental Foundry's Earth Elemental once: with one alive the
    /// next costs five times as much, and another unit is chosen.
    #[test]
    fn a_second_elemental_is_no_last_resort() {
        let (mut g, c) = training_city(&["TECH_CARD_ELEMENTAL_FOUNDRY"], &["BUILDING_ELEMENTAL_FOUNDRY"]);
        let earth = g.d.t::<UnitType>("UNIT_EARTH_ELEMENTAL");
        g.city_change_free_bonus(c, g.d.t::<BonusType>("BONUS_MANA_EARTH"), 1);
        assert_eq!(strongest_unit(&g, c, Role::Attack), Some(earth));
        g.player_init_unit(PlayerId(0), earth, 4, 5, None, None);
        assert!(g.city_can_train(c, earth, false, false, false, false), "at the higher price");
        let next = strongest_unit(&g, c, Role::Attack);
        assert!(next.is_some() && next != Some(earth), "{:?}", next.map(|u| g.d.type_name(u)));
    }

    /// The Deepening and the Ascension are left to the Illians' module, which builds the one only at
    /// peace and the other only in time, and neither is for a Tolerant leader's captured Illian city.
    #[test]
    fn a_ritual_the_illians_module_rules_out_is_no_filler() {
        let d = ffh_data::global();
        let p = PlayerId(0);
        let (deepening, ascension) = (d.t::<ProjectType>("PROJECT_THE_DEEPENING"), d.t::<ProjectType>("PROJECT_ASCENSION"));
        let learn = |g: &mut Game, name: &str| {
            let team = g.players[p].team;
            g.team_set_has_tech(team, d.t::<TechType>(name), true, Some(p), false, false);
        };
        // One hammer from done, a ritual outscores every other project.
        let nearly = |g: &mut Game, c: CityId, pr: ProjectType| {
            let needed = g.city_production_needed_project(c, pr);
            g.cities[c].project_production[pr] = needed - 1;
        };
        let (captured_game, _, captured) = crate::testkit::tolerant_game(37, "CIVILIZATION_ILLIANS");
        let mut own_game = crate::testkit::one_landmass_game_with(37, &["CIVILIZATION_ILLIANS"]);
        let own = own_game.player_init_city(p, 4, 5, true, true);
        for (mut g, c, ours) in [(captured_game, captured, false), (own_game, own, true)] {
            learn(&mut g, "TECH_PRIESTHOOD");
            nearly(&mut g, c, deepening);
            assert!(g.city_can_create(c, deepening, false, false));
            assert_ne!(best_project(&g, c), Some(deepening), "our own city: {ours}");
            learn(&mut g, "TECH_RELIGIOUS_LAW");
            nearly(&mut g, c, ascension);
            assert!(g.city_can_create(c, ascension, false, false));
            assert_ne!(best_project(&g, c), Some(ascension), "our own city: {ours}");
        }
    }

    /// Birthright Regained is worth its hammers only when it takes more than those off a world ritual we
    /// still want; Genesis only on poor land; Blood of the Phoenix only for an army worth twice its cost.
    #[test]
    fn a_ritual_is_weighed_by_what_it_brings() {
        let mut g = crate::testkit::one_landmass_game_with(38, &["CIVILIZATION_HIPPUS"]);
        let d = g.d;
        let p = PlayerId(0);
        let c = g.player_init_city(p, 5, 5, true, true);
        let weight = |g: &Game, name: &str| project_weight(g, c, d.t::<ProjectType>(name));
        let birthright = "PROJECT_BIRTHRIGHT_REGAINED";
        assert_eq!(weight(&g, birthright), 0, "no ritual completed");
        g.players[p].world_ritual_completions = 2;
        assert_eq!(weight(&g, birthright), 0, "200 hammers off");
        g.players[p].world_ritual_completions = 5;
        assert!(weight(&g, birthright) > 0, "1600 hammers off");

        let genesis = "PROJECT_GENESIS";
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            let (x, y) = g.map.xy(q);
            if (3..=7).contains(&x) && (3..=7).contains(&y) {
                g.plot_set_owner(q, Some(p), false, false);
            }
        }
        assert_eq!(weight(&g, genesis), 0, "grassland");
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if !g.plot_is_water(q) {
                g.plot_set_terrain_type(q, d.t("TERRAIN_DESERT"), false);
            }
        }
        let desert = weight(&g, genesis);
        assert!(desert > 0, "desert");
        g.players[p].ignore_food = true;
        assert!(weight(&g, genesis) < desert, "food is nothing to us");

        let phoenix = "PROJECT_BLOOD_OF_THE_PHOENIX";
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        g.player_init_unit(p, warrior, 5, 5, None, None);
        assert_eq!(weight(&g, phoenix), 0);
        for _ in 0..2 * d.projects[d.t::<ProjectType>(phoenix)].production_cost / d.units[warrior].production_cost {
            g.player_init_unit(p, warrior, 5, 5, None, None);
        }
        assert!(weight(&g, phoenix) > 0);
    }

    /// The Pact's three giants for the price of an army's units, where the city completes it soon.
    #[test]
    fn the_pact_of_the_nilhorn_is_an_army_order() {
        let (mut g, c) = training_city(&["TECH_CARTOGRAPHY"], &[]);
        let axeman = g.d.t::<UnitType>("UNIT_AXEMAN");
        let pact = g.d.t::<ProjectType>("PROJECT_PACT_OF_THE_NILHORN");
        assert_eq!(nilhorn_pact(&g, c, axeman), None, "a slow city");
        g.cities[c].project_production[pact] = g.city_production_needed_project(c, pact) - 1;
        assert_eq!(nilhorn_pact(&g, c, axeman), Some(pact));
        // A rival city as near to done completes it first.
        let rival = g.player_init_city(PlayerId(1), 14, 5, true, true);
        g.team_set_has_tech(g.players[PlayerId(1)].team, g.d.t::<TechType>("TECH_CARTOGRAPHY"), true, Some(PlayerId(1)), false, false);
        g.city_clear_order_queue(rival);
        g.city_push_order(rival, OrderType::ORDER_CREATE, pact.i(), -1, false, false, false, true);
        g.cities[rival].project_production[pact] = g.city_production_needed_project(rival, pact) - 1;
        assert_eq!(nilhorn_pact(&g, c, axeman), None);
    }

    /// A more productive inland city, which can never build the Great Lighthouse, does not keep it
    /// from the port with a Lighthouse; it still comes first for a wonder both can build.
    #[test]
    fn a_wonder_is_ranked_among_the_cities_that_can_build_it() {
        let mut g = crate::testkit::two_landmass_game_with(48, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let p = PlayerId(0);
        let inland = g.player_init_city(p, 5, 5, true, true);
        let coastal = g.player_init_city(p, 9, 5, true, true);
        g.city_change_base_yield_rate(inland, YieldType::YIELD_PRODUCTION, 20);
        let team = g.players[p].team;
        for t in ["TECH_SAILING", "TECH_CURRENCY"] {
            g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(p), false, false);
        }
        g.city_set_num_real_building(coastal, d.t::<BuildingType>("BUILDING_LIGHTHOUSE"), 1);
        for c in [inland, coastal] {
            g.city_clear_order_queue(c);
        }
        let (great, guild) = (d.t::<BuildingType>("BUILDING_GREAT_LIGHTHOUSE"), d.t::<BuildingType>("BUILDING_GUILD_OF_THE_NINE"));
        let can = |c: CityId, b: BuildingType| g.city_can_construct(c, b, false, false, false);
        assert!(can(coastal, great) && !can(inland, great));
        assert!(can(coastal, guild) && can(inland, guild));
        assert!(top_wonder_city(&g, coastal, great), "the only city that can build it");
        assert!(!top_wonder_city(&g, coastal, guild) && top_wonder_city(&g, inland, guild));
    }

    /// A Horseman's attack is 10% above an Axeman's, but with its moves, speed and withdrawal,
    /// which the Attack role counts, it is worth a Stable.
    #[test]
    fn a_facility_is_judged_by_the_power_of_the_role() {
        let (mut g, c) = training_city(&["TECH_BRONZE_WORKING", "TECH_ANIMAL_HUSBANDRY", "TECH_HORSEBACK_RIDING"], &["BUILDING_TRAINING_YARD"]);
        let d = g.d;
        g.city_change_num_bonuses(c, d.t::<BonusType>("BONUS_HORSE"), 1);
        let stable = d.t::<BuildingType>("BUILDING_STABLE");
        let (axeman, horseman) = (d.t::<UnitType>("UNIT_AXEMAN"), d.t::<UnitType>("UNIT_HORSEMAN"));
        assert_eq!(best_unit(&g, c, Role::Attack), Some(axeman));
        assert!(type_attack_power(d, horseman) * 100 < type_attack_power(d, axeman) * 133);
        all_but_built(&mut g, c, stable);
        assert_eq!(enabler_building(&g, c, 1), Some(stable));
    }

    /// The best unit for the field does not hide the better one against cities: a city that trains
    /// Hunters still gets its Training Yard for the Axeman.
    #[test]
    fn a_hunting_lodge_does_not_keep_the_training_yard_away() {
        let (mut g, c) = training_city(&["TECH_HUNTING", "TECH_BRONZE_WORKING"], &["BUILDING_HUNTING_LODGE"]);
        let d = g.d;
        let yard = d.t::<BuildingType>("BUILDING_TRAINING_YARD");
        assert_eq!(best_unit(&g, c, Role::Attack), Some(d.t::<UnitType>("UNIT_HUNTER")));
        all_but_built(&mut g, c, yard);
        assert_eq!(enabler_building(&g, c, 1), Some(yard));
    }

    /// The temple that opens the Beast of Agares is no better soldiers in a capital, which never trains
    /// one; in another city it is, and in an Infernal one.
    #[test]
    fn no_temple_for_the_beast_a_city_will_not_train() {
        let mut g = crate::testkit::one_landmass_game_with(46, &["CIVILIZATION_SHEAIM"]);
        let (d, p) = (g.d, PlayerId(0));
        let (veil, temple) = (d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_VEIL"));
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_MALEVOLENT_DESIGNS"), true, Some(p), false, false);
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_CORRUPTION_OF_SPIRIT"), true, Some(p), false, false);
        let capital = g.player_init_city(p, 4, 5, true, true);
        let other = g.player_init_city(p, 12, 5, true, true);
        g.players[p].last_state_religion = Some(veil);
        for c in [capital, other] {
            g.city_set_population(c, 8);
            g.city_set_has_religion(c, veil, true, false, false);
            all_but_built(&mut g, c, temple);
            assert!(g.city_can_construct(c, temple, false, false, false));
        }
        // (Under a threat only a quick build counts.)
        assert_ne!(enabler_building(&g, capital, 1), Some(temple));
        assert_eq!(enabler_building(&g, other, 1), Some(temple));
        g.players[p].assimilation = true;
        g.cities[capital].civ = Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL"));
        assert!(!harms_its_city(&g, capital, d.t("UNIT_BEAST_OF_AGARES")));
    }

    /// A unit that comes by upgrade only (the Immortal, level 6) is no reason for a Training Yard: a city
    /// that trains its Axemen through another city's yard (Aristocracy) wants none of its own for it; one
    /// without Axemen does want the yard.
    #[test]
    fn no_facility_for_a_unit_that_comes_by_upgrade() {
        let mut g = crate::testkit::one_landmass_game_with(33, &["CIVILIZATION_BANNOR"]);
        let (d, p) = (g.d, PlayerId(0));
        let (yard, axeman) = (d.t::<BuildingType>("BUILDING_TRAINING_YARD"), d.t::<UnitType>("UNIT_AXEMAN"));
        let home = g.player_init_city(p, 4, 5, true, true);
        let c = g.player_init_city(p, 8, 5, true, true);
        g.city_set_num_real_building(home, yard, 1);
        for t in ["TECH_BRONZE_WORKING", "TECH_DIVINE_ESSENCE"] {
            g.team_set_has_tech(g.players[p].team, d.t::<TechType>(t), true, Some(p), false, false);
        }
        all_but_built(&mut g, c, yard);
        assert!(g.city_can_construct(c, yard, false, false, false) && g.player_can_train(p, d.t("UNIT_IMMORTAL"), false, false, false));
        assert_eq!(enabler_building(&g, c, 1), Some(yard), "for the Axeman");
        g.players[p].civics[d.t::<CivicOptionType>("CIVICOPTION_GOVERNMENT")] = Some(d.t("CIVIC_ARISTOCRACY"));
        for x in 4..=8 {
            let q = g.map.plot_xy(x, 5).unwrap();
            g.plot_set_route_type(q, Some(d.t("ROUTE_ROAD")), true);
        }
        assert_eq!(g.city_training_source(c, axeman), Some(home));
        assert_eq!(enabler_building(&g, c, 1), None);
    }

    /// A missionary is trained for a city of ours he can walk to only, however far on our landmass: not
    /// for one overseas, an outpost, or a religion our cities drop.
    #[test]
    fn missionaries_are_for_the_cities_they_reach() {
        let mut g = crate::testkit::two_landmass_game_with(43, &["CIVILIZATION_BANNOR"]);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 3, 5, true, true);
        let overseas = g.player_init_city(p, 14, 5, true, true);
        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        g.city_set_has_religion(c, order, true, false, false);
        assert!(!g.cities[overseas].has_religion[order]);
        assert!(cities_to_convert(&g, c, order).is_empty(), "overseas");
        let near = g.player_init_city(p, 8, 5, true, true);
        g.city_set_has_religion(near, order, false, false, false);
        assert_eq!(cities_to_convert(&g, c, order), [near]);
        g.cities[near].outpost = true;
        assert!(cities_to_convert(&g, c, order).is_empty(), "an outpost");
    }
}
