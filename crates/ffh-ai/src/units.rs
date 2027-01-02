//! Unit control: every group that needs orders this turn gets exactly one decision by its
//! head unit's role (`Unit::ai_type`). Decisions are issued as missions through the rules
//! (`pushMission`), so the AI can only do what a human could.

use ffh_core::defs::*;
use ffh_core::engagement::stats::POINT_PER_FLAT;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::unit::POINT_PER_PERCENT;
use ffh_data::*;

use crate::decision_log as dlog;
use crate::production::garrison;
use crate::reach::Reached;
use crate::view::{attack_power, View};
use crate::Ai;

// ----------------------------------------------------------------------------
// Mission helpers
// ----------------------------------------------------------------------------

pub fn push(g: &mut Game, grp: GroupId, mission: MissionType, d1: i32, d2: i32, flags: i32, append: bool) {
    g.group_push_mission(grp, mission, d1, d2, flags, append, false, None, None, None);
}

pub fn move_to(g: &mut Game, grp: GroupId, plot: PlotIdx, flags: i32) {
    // A raid enemy's land is closed (raid_wars.rs): a stack there at a turn's end may turn the
    // raid war into a war.
    if let Some(p) = g.group_get_head_unit(grp).map(|u| g.units[u].owner) {
        match crate::raid_wars::step(g, p, grp, plot, flags) {
            crate::raid_wars::Step::Closed => {
                crate::trace!(g, p, "raid war: group {:?} does not go to {:?} (its turn would end on a raid enemy's land)", grp, g.map.xy(plot));
                g.tel_decision(p, "raid_war", "kept_out", "off_limits", 1, String::new);
                hold(g, grp);
                return;
            }
            crate::raid_wars::Step::Part(q) => {
                move_to_unchecked(g, grp, q, flags);
                return;
            }
            crate::raid_wars::Step::Go => {}
        }
    }
    move_to_unchecked(g, grp, plot, flags);
}

/// [`move_to`] without the raid war's closed land (a group leaving it, the raiding party).
/// Group `grp` presses on at the city on `plot` (docs/ENGAGEMENTS.md, assaults): some unit of it
/// has a later battle of its assault there, which needs no movement left, so a move mission (which
/// does not start without moves) cannot launch it: the rules' attack entry directly. True when it
/// was launched so (whether or not a battle came of it).
pub(crate) fn press_on(g: &mut Game, grp: GroupId, plot: PlotIdx) -> bool {
    if !g.groups.contains(grp) || !g.groups[grp].units.iter().any(|&u| g.unit_assault_left(u, plot)) {
        return false;
    }
    let (x, y) = g.map.xy(plot);
    let _ = g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, None);
    true
}

/// An attack of `grp` on `plot` (`MOVE_DIRECT_ATTACK`): [`press_on`] when it is a later battle of
/// an assault there, else [`move_to`].
pub fn attack_move(g: &mut Game, grp: GroupId, plot: PlotIdx) {
    if !press_on(g, grp, plot) {
        move_to(g, grp, plot, MOVE_DIRECT_ATTACK);
    }
}

pub(crate) fn move_to_unchecked(g: &mut Game, grp: GroupId, plot: PlotIdx, flags: i32) {
    if !crate::stranded::may_leave_investment(g, grp, plot) {
        if let Some(u) = g.group_get_head_unit(grp) {
            g.tel_decision(g.units[u].owner, "siege", "hold_investment", "hold", 1, String::new);
        }
        hold(g, grp);
        return;
    }
    let (x, y) = g.map.xy(plot);
    push(g, grp, MissionType::MISSION_MOVE_TO, x, y, flags, false);
}

/// The `MOVE_*` flags on which the rules find group `grp` a way to `plot`: over safe land (our own,
/// revealed), else the direct way, through open borders or unrevealed plots but no enemy's land.
/// None: no way at all. Danger on the way does not count here: a move refused only for it is
/// refused for as long as the danger lasts.
pub(crate) fn route_flags(g: &Game, grp: GroupId, plot: PlotIdx) -> Option<i32> {
    let here = g.group_plot(grp)?;
    [MOVE_SAFE_TERRITORY, MOVE_NO_ENEMY_TERRITORY].into_iter().find(|&flags| g.group_find_path(grp, here, plot, flags | MOVE_IGNORE_DANGER).is_some())
}

/// How many goals without a way to them [`first_with_a_way`] passes over before it gives up.
pub(crate) const REFUSED_GOALS: usize = 8;

/// The first of `ranked` (best first) that group `grp` stands on or has a way to, with the flags of
/// the way ([`route_flags`]). The flood that offers the goals crosses land the rules may refuse, and
/// a goal chosen without a way to it would be chosen again every turn.
pub(crate) fn first_with_a_way<T>(g: &Game, grp: GroupId, ranked: Vec<(PlotIdx, T)>) -> Option<(PlotIdx, T, i32)> {
    let here = g.group_plot(grp)?;
    ranked.into_iter().take(REFUSED_GOALS).find_map(|(q, what)| {
        let flags = if q == here { 0 } else { route_flags(g, grp, q)? };
        Some((q, what, flags))
    })
}

/// The nearest city of ours (by plot distance, of the nearest [`REFUSED_GOALS`]) that group `grp` at
/// `here` has a way to, with the way's flags: [`route_flags`]'s, else 0 (through an enemy's land).
pub(crate) fn city_with_a_way(g: &Game, grp: GroupId, here: PlotIdx) -> Option<(PlotIdx, i32)> {
    let p = g.groups[grp].owner;
    let (x, y) = g.map.xy(here);
    let mut cities: Vec<(i32, CityId)> = g.players[p].cities.iter().map(|&c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c)).collect();
    cities.sort();
    // (One search for a city without a way: the widest first.)
    cities.into_iter().take(REFUSED_GOALS).map(|(_, c)| g.city_plot(c)).find_map(|q| {
        g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER)?;
        Some((q, route_flags(g, grp, q).unwrap_or(0)))
    })
}

/// Group `grp`, with nothing else to do at `here`, walks to the nearest city of ours that it has a way
/// to ([`city_with_a_way`]; a stack deep in an enemy's land walks home through it). With none, home in
/// boats (`naval::walk_home_in_boats`; not a human's automated unit). False when it stands in a city
/// of ours or has no way: the caller holds.
pub(crate) fn walk_to_a_city(g: &mut Game, grp: GroupId, here: PlotIdx) -> bool {
    let p = g.groups[grp].owner;
    if g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) {
        return false;
    }
    match city_with_a_way(g, grp, here) {
        Some((q, flags)) => {
            move_to(g, grp, q, flags);
            true
        }
        None => !g.players[p].human && !g.player_is_barbarian(p) && crate::naval::walk_home_in_boats(g, grp, here),
    }
}

pub fn skip(g: &mut Game, grp: GroupId) {
    push(g, grp, MissionType::MISSION_SKIP, -1, -1, 0, false);
}

pub(crate) fn can_start(g: &Game, grp: GroupId, mission: MissionType, d1: i32, d2: i32) -> bool {
    g.group_can_start_mission(grp, mission, d1, d2, None, false)
}

/// Fortify (or sleep, or skip) in place.
pub fn hold(g: &mut Game, grp: GroupId) {
    for m in [MissionType::MISSION_FORTIFY, MissionType::MISSION_SLEEP] {
        if can_start(g, grp, m, -1, -1) {
            push(g, grp, m, -1, -1, 0, false);
            return;
        }
    }
    skip(g, grp);
}

/// Has `u` spent moves this turn? `Game::unit_has_moved` is also true of a unit that began its turn a
/// move short (an enemy's Forest Paths, a Blizzard: `Game::unit_turn_moves_at`) and has not stirred.
/// (A unit that walked onto such ground with exactly that much reads as fresh.)
pub(crate) fn spent_moves(g: &Game, u: UnitId) -> bool {
    match g.unit_plot_opt(u) {
        Some(q) => g.units[u].moves > g.unit_max_moves(u) - g.unit_turn_moves_at(u, q),
        None => g.unit_has_moved(u),
    }
}

pub(crate) fn alive(g: &Game, grp: GroupId) -> bool {
    g.groups.contains(grp) && !g.groups[grp].units.is_empty()
}

// ----------------------------------------------------------------------------
// Roles
// ----------------------------------------------------------------------------

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Role {
    Garrison,
    Settler,
    Worker,
    SeaWorker,
    Army,
    Explore,
    GreatPerson,
    Missionary,
    Caster,
    Animal,
    Transport,
    SeaExplore,
    Naval,
    Other,
}

fn role_of(g: &Game, u: UnitId) -> Role {
    let unit = &g.units[u];
    let info = &g.d.units[unit.unit_type];
    if g.unit_get_domain_type(u) == DomainType::DOMAIN_SEA {
        return if matches!(unit.ai_type, Some(UnitAIType::UNITAI_WORKER_SEA)) || info.unit_ai_type[UnitAIType::UNITAI_WORKER_SEA] && !info.fights() {
            Role::SeaWorker
        } else if unit.ai_type == Some(UnitAIType::UNITAI_EXPLORE_SEA) {
            Role::SeaExplore
        } else if crate::naval::is_transport_type(info) {
            Role::Transport
        } else {
            Role::Naval
        };
    }
    let ai = unit.ai_type.or(info.default_unit_ai_type).unwrap_or(UnitAIType::UNITAI_UNKNOWN);
    // A hero that cannot attack (Loki, defensive only; Corlindale, strength 0) moves as a caster,
    // with a stack or to a city: as an army unit Loki walked alone, and 30 of 42 Lokis were
    // killed, 89% of the attacks finding him alone in the field (docs/AI.md, "Unique units").
    if ai == UnitAIType::UNITAI_HERO && (info.only_defensive || info.attack_rating() == 0) {
        return Role::Caster;
    }
    match ai {
        UnitAIType::UNITAI_SETTLE => Role::Settler,
        UnitAIType::UNITAI_WORKER => Role::Worker,
        UnitAIType::UNITAI_CITY_DEFENSE | UnitAIType::UNITAI_CITY_COUNTER | UnitAIType::UNITAI_CITY_SPECIAL => Role::Garrison,
        UnitAIType::UNITAI_EXPLORE => Role::Explore,
        UnitAIType::UNITAI_MISSIONARY => Role::Missionary,
        UnitAIType::UNITAI_PROPHET | UnitAIType::UNITAI_ARTIST | UnitAIType::UNITAI_SCIENTIST | UnitAIType::UNITAI_GENERAL | UnitAIType::UNITAI_MERCHANT | UnitAIType::UNITAI_ENGINEER => Role::GreatPerson,
        UnitAIType::UNITAI_MAGE | UnitAIType::UNITAI_WARWIZARD | UnitAIType::UNITAI_TERRAFORMER | UnitAIType::UNITAI_MANA_UPGRADE | UnitAIType::UNITAI_MEDIC => Role::Caster,
        UnitAIType::UNITAI_ANIMAL => Role::Animal,
        _ => {
            if info.found {
                Role::Settler
            } else if info.fights() {
                Role::Army
            } else if info.builds.iter().any(|&b| b) {
                Role::Worker
            } else {
                Role::Other
            }
        }
    }
}

/// Whether a group led by unit `u` takes its orders from `military::army` (the role `Army`).
pub(crate) fn plays_as_army(g: &Game, u: UnitId) -> bool {
    role_of(g, u) == Role::Army
}

/// A unit cast into a fighter keeps the AI type it had (`CvUnit::convert`): a Doviello Worker
/// made a Beastman (`SPELL_UPGRADE_DOVIELLO_WARRIOR`, cast at war while they have as many workers
/// as cities) stayed `UNITAI_WORKER`, could build nothing, and was counted as a worker by
/// production, which then trained none (docs/AI.md, "Unique units"). A fighter that cannot build
/// takes its own type's default AI.
pub(crate) fn fighters_off_worker_ai(g: &mut Game, p: PlayerId) {
    for u in g.players[p].units.clone() {
        let unit = &g.units[u];
        let info = &g.d.units[unit.unit_type];
        if unit.ai_type == Some(UnitAIType::UNITAI_WORKER) && info.attack_rating() > 0 && !info.builds.iter().any(|&b| b) {
            g.unit_ai_set_unit_ai_type(u, info.default_unit_ai_type.unwrap_or(UnitAIType::UNITAI_ATTACK));
        }
    }
}

/// A beast a civilization owns (a captured animal, the Hill Giants of the Pact of the Nilhorn) keeps
/// the AI type of the wild ones, whose play is the barbarians' own: attack, hunt or wander alone. One
/// that fights serves in the army, with the siege engines when it bombards. (One that does not, an
/// Elephant, waits in a city: `play`.)
pub(crate) fn beasts_off_animal_ai(g: &mut Game, p: PlayerId) {
    for u in g.players[p].units.clone() {
        let unit = &g.units[u];
        let info = &g.d.units[unit.unit_type];
        if unit.ai_type == Some(UnitAIType::UNITAI_ANIMAL) && info.domain_type == Some(DomainType::DOMAIN_LAND) && info.fights() && !info.only_defensive && info.attack_rating() > 0 {
            let ai = if info.bombard_rate > 0 { UnitAIType::UNITAI_ATTACK_CITY } else { UnitAIType::UNITAI_ATTACK };
            g.unit_ai_set_unit_ai_type(u, ai);
        }
    }
}

// ----------------------------------------------------------------------------
// Turn driver
// ----------------------------------------------------------------------------

/// Takes `p`'s Held units (the Tower of the Elements' guardians) out of the groups they share with
/// units that can move: a group moves only when all its units can, so such a stack stood where it was
/// for the rest of the game. The others are free for orders this turn. A unit held for a few turns
/// (Entangle) stays in its stack.
fn free_from_held(g: &mut Game, p: PlayerId) {
    let mut freed = false;
    for grp in g.players[p].groups.clone() {
        if !alive(g, grp) {
            continue;
        }
        let (held, free): (Vec<UnitId>, Vec<UnitId>) = g.groups[grp].units.iter().copied().partition(|&u| g.unit_is_held(u));
        if held.is_empty() || free.is_empty() {
            continue;
        }
        let separate = g.groups[grp].ai_force_separate;
        for u in held {
            g.unit_join_group(u, None, true);
            // (The army goes on with the others.)
            g.units[u].army = None;
        }
        // (A head leaving its group marks the group for separation, and it would take no more units.)
        g.groups[grp].ai_force_separate = separate;
        g.group_clear_mission_queue(grp);
        g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        freed = true;
    }
    if freed {
        g.player_army_sync(p);
    }
}

/// Decide for every group of `v.p` that needs orders, in role priority order.
pub fn play(ai: &Ai, g: &mut Game, v: &mut View) {
    let p = v.p;
    fighters_off_worker_ai(g, p);
    if !v.barbarian {
        beasts_off_animal_ai(g, p);
    }
    // Summons on their last turn attack before anything else moves.
    crate::casting::spend_expiring(g, v);
    // Promotions and upgrades: every unit (C++ `AI_doTurnUnitsPost` promotes every unit), not
    // only a group's head before it acts and units that do not move (a unit inside a marching
    // stack, a caster marching with one, would wait for its promotions); a group's head gets its
    // own again before it acts.
    for u in g.players[p].units.clone() {
        // (City guards, docs/SIEGES.md, are never promoted or upgraded.)
        if !g.units.contains(u) || g.units[u].group.is_none() || g.unit_in_route(u) || g.unit_is_city_guard(u) {
            continue;
        }
        upkeep(g, u);
    }
    if !v.barbarian {
        crate::magic::split_caster_heads(g, p);
    }
    // (Before the roles are read: the Held unit may lead the group.)
    free_from_held(g, p);
    let mut order: Vec<(Role, GroupId)> = Vec::new();
    for &grp in &g.players[p].groups {
        if let Some(head) = g.group_get_head_unit(grp) {
            order.push((role_of(g, head), grp));
        }
    }
    order.sort();
    if crate::trace_on(p) {
        for &(role, grp) in &order {
            if role == Role::Settler {
                let head = g.group_get_head_unit(grp).unwrap();
                crate::trace!(g, p, "settler group {:?} at {:?} missions {} activity {:?}", grp, g.map.xy(g.unit_plot(head)), g.groups[grp].mission_queue.len(), g.groups[grp].activity_type);
            }
        }
    }

    for (role, grp) in order {
        if !alive(g, grp) {
            continue;
        }
        // A caravan of a trade route moves by the rules and takes no orders (docs/TRADE.md, 4.1):
        // nothing here touches its group.
        if g.group_has_route_caravan(grp) {
            continue;
        }
        let replan = !g.groups[grp].mission_queue.is_empty()
            && match role {
                // Settlers re-plan every turn (danger and sites change).
                Role::Settler => g.groups[grp].mission_queue[0].mission_type == MissionType::MISSION_MOVE_TO,
                // Workers drop their job when enemies come near.
                // (A worker sent to build Siege Lines under a besieging stack keeps its job: the
                // stack escorts it; docs/CARDS.md.)
                Role::Worker => {
                    g.group_get_head_unit(grp).is_some_and(|h| crate::workers::worker_in_danger(g, v, g.unit_plot(h)))
                        && !crate::ext::keeps_job(g, grp)
                }
                // So does a Caravan bound for its origin (caravans.rs: the best offer changes).
                _ => g.group_get_head_unit(grp).is_some_and(|h| crate::caravans::replans(g, h)),
            };
        // A settler never sleeps through a turn (a site may have opened up); cargo excepted.
        let sleeping_settler = role == Role::Settler
            && g.groups[grp].activity_type == ActivityType::ACTIVITY_SLEEP
            && g.group_get_head_unit(grp).is_some_and(|h| !g.unit_is_cargo(h));
        // Units aboard a ship go where the ship takes them (the transport lands them).
        if g.group_get_head_unit(grp).is_some_and(|h| g.unit_is_cargo(h) && g.unit_get_domain_type(h) == DomainType::DOMAIN_LAND) {
            g.groups[grp].force_update = false;
            continue;
        }
        // A ship on Patrol keeps its station without new orders while nothing changes
        // (`warships::keeps_station`); otherwise it decides again, as every awake AI group does.
        // A fleet escorting an invasion (docs/NAVAL.md, 7.2) sleeps under its order until the order
        // ends (`warships::escort_ends` wakes it).
        if matches!(role, Role::Naval | Role::Transport | Role::SeaExplore) {
            crate::warships::escort_ends(g, v, grp);
        }
        if matches!(role, Role::Naval | Role::Transport | Role::SeaExplore) && crate::warships::keeps_station(g, v, grp) {
            g.groups[grp].force_update = false;
            continue;
        }
        // A ship of ours found out of range at the start of its turn (its range shrank under it: a
        // port lost, open borders ended) decides again whatever its orders (`warships::to_port`).
        let adrift = !v.barbarian
            && matches!(role, Role::Naval | Role::Transport | Role::SeaExplore)
            && (!g.groups[grp].mission_queue.is_empty() || g.groups[grp].activity_type != ActivityType::ACTIVITY_AWAKE)
            && g.groups[grp].units.iter().all(|&o| !spent_moves(g, o))
            && g.groups[grp].units.iter().any(|&o| g.unit_is_out_of_sea_range(o));
        // A group of ours on a raid enemy's land decides again: it leaves (raid_wars.rs).
        let raid_land = !v.barbarian
            && g.groups[grp].units.iter().all(|&o| !spent_moves(g, o))
            && g.group_get_head_unit(grp).is_some_and(|h| crate::raid_wars::off_limits(g, p, grp, g.unit_plot(h)));
        // A group the military allocator sends to a city decides again: one walking under an
        // order is not asked otherwise (military_alloc.rs).
        let drawn = v.alloc.job_of(g, grp).is_some();
        if g.groups[grp].force_update || replan || sleeping_settler || adrift || raid_land || drawn {
            // Settlers re-plan every turn (danger and sites change).
            g.groups[grp].force_update = false;
            g.group_clear_mission_queue(grp);
            g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        }
        if !g.group_ready_to_move(grp, false) {
            continue;
        }
        let Some(head) = g.group_get_head_unit(grp) else { continue };
        // A fleet that decides again leaves its standing order (`warships::clear_station`).
        if !v.barbarian && g.group_get_domain_type(grp) == Some(DomainType::DOMAIN_SEA) {
            crate::warships::clear_station(g, p, grp);
        }
        upkeep(g, head);
        if !alive(g, grp) || !g.units.contains(head) {
            continue;
        }
        // A barbarian garrison on a lair holds it and never leaves: a start den's pack
        // (docs/MAPGEN.md, "Start dens"), a Goblin Fort's archer. A barbarian stronghold's
        // city-defense garrison (True Wonders, docs/CARDS.md) holds its city the same way.
        let head_plot = g.unit_plot(head);
        if v.barbarian
            && ((role == Role::Garrison && g.plot_lair_spawn_unit(head_plot).is_some())
                || (g.units[head].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)
                    && g.map.plots[head_plot].plot_city.is_some_and(|c| g.cities[c].owner == p)))
        {
            hold(g, grp);
            continue;
        }
        // The guards of an Armageddon event's site stay on it, and a unit cleansing or defiling one
        // finishes (docs/ARMAGEDDON_EVENTS.md).
        if g.doom_unit_guards(head) || g.groups[grp].units.iter().any(|&u| g.unit_doom_acting(u).is_some()) {
            let squad = crate::doom_sites::is_squad(g, grp);
            hold(g, grp);
            if squad {
                crate::doom_sites::keep_squad(g, grp, head_plot);
            }
            continue;
        }
        if crate::raid_wars::leave(g, v, grp, head) {
            continue;
        }
        // A stack whose fighters a strike took out is no army: its casters take their own
        // orders.
        if role == Role::Army && !v.barbarian && crate::magic::spared_caster(g, head) {
            for (c, ng) in crate::magic::leave_stack(g, v, grp) {
                if alive(g, ng) && g.units.contains(c) && g.group_ready_to_move(ng, false) {
                    caster(g, v, ng, c);
                }
            }
            continue;
        }
        // A Caravan with no route goes to establish one (docs/TRADE.md, section 8).
        if crate::caravans::caravan(ai, g, v, grp, head) {
            continue;
        }
        // The seal squad (docs/AI.md, "Armageddon events").
        if crate::doom_sites::squad(g, v, grp, head) {
            continue;
        }
        // A stack crossing to a city that needs it (reserves.rs) goes on to it.
        if role == Role::Army && crate::reserves::at_sea(g, v, grp, head) {
            continue;
        }
        // The sea (docs/NAVAL.md, section 8): a group on its way to an assault across the water goes
        // on to it, one in boats goes on home; a ship out of range, or worn and empty, makes for port (`warships::to_port`).
        if crate::naval::in_boats(ai, g, v, grp, head) || crate::warships::to_port(g, v, grp, head) {
            continue;
        }
        if !v.barbarian && crate::ext::group(ai, g, v, grp, head) { continue; } // civ-mechanics, the cards (docs/CARDS.md)
        // Govannon teaches (`casters::govannon`).
        if !v.barbarian && crate::casters::govannon(g, v, grp, head) {
            continue;
        }
        match role {
            Role::Settler => crate::expansion::settler(ai, g, v, grp, head),
            Role::Worker => crate::workers::worker(g, v, grp, head, false),
            Role::SeaWorker => crate::workers::worker(g, v, grp, head, true),
            Role::Garrison => garrison_unit(g, v, grp, head),
            Role::Army => crate::military::army(g, v, grp, head),
            Role::Explore => explore(g, v, grp, head),
            Role::GreatPerson => great_person(g, v, grp, head),
            Role::Missionary => missionary(g, v, grp, head),
            Role::Caster => caster(g, v, grp, head),
            Role::Animal if v.barbarian => barbarian(g, v, grp, head),
            // (A beast of ours that does not fight: safe in a city, where it may be caged.)
            Role::Animal => {
                if !walk_to_a_city(g, grp, head_plot) {
                    hold(g, grp)
                }
            }
            // Warships (`warships.rs`): an idle transport fights when there is something to fight,
            // a sea explorer with nothing to reveal and every warship play as warships; the
            // barbarians' ships and sea animals hunt and roam.
            Role::Transport if !v.barbarian => {
                if !(crate::warships::free_transport(g, v, grp, head) && crate::warships::play(ai, g, v, grp, head, true)) {
                    crate::naval::transport(ai, g, v, grp, head)
                }
            }
            Role::SeaExplore if !v.barbarian => {
                if crate::warships::explorer_done(g, v, head) {
                    crate::warships::play(ai, g, v, grp, head, false);
                } else {
                    crate::naval::sea_explore(ai, g, v, grp, head)
                }
            }
            Role::Naval if !v.barbarian && crate::switches::WARSHIPS.on(g, v.p) => {
                crate::warships::play(ai, g, v, grp, head, false);
            }
            Role::Transport | Role::SeaExplore | Role::Naval if v.barbarian => {
                if !crate::warships::barbarian(g, v, grp, head) {
                    hold(g, grp)
                }
            }
            Role::Transport | Role::SeaExplore => hold(g, grp),
            Role::Other => {
                if !supplies(g, v, grp, head) {
                    hold(g, grp)
                }
            }
            Role::Naval => hold(g, grp),
        }
        if role == Role::Army && !v.barbarian {
            crate::plunder::pillage_here(g, v, grp);
            for (c, ng) in crate::magic::leave_stack(g, v, grp) {
                if alive(g, ng) && g.units.contains(c) && g.group_ready_to_move(ng, false) {
                    caster(g, v, ng, c);
                }
            }
        }
    }
    finalize(g, p);
}

/// Make sure no group is left ready to move, so the turn can end (C++ `AI_update` always
/// ends a unit's turn with a mission, `MISSION_SKIP` as the fallback).
pub fn finalize(g: &mut Game, p: PlayerId) {
    for grp in g.players[p].groups.clone() {
        if alive(g, grp) && g.group_ready_to_move(grp, true) {
            // (An order clears the seal squad's tag.)
            let site = if crate::doom_sites::is_squad(g, grp) { g.group_ai_get_mission_ai_plot(grp) } else { None };
            // (So does a stack asked nothing since a unit of it cannot move this turn: it keeps its goal.)
            let goal = (!g.group_can_all_move(grp)).then(|| (g.groups[grp].ai_mission_ai_type, g.group_ai_get_mission_ai_plot(grp), g.group_ai_get_mission_ai_unit(grp)));
            skip(g, grp);
            if let Some((kind, plot, unit)) = goal.filter(|_| g.groups.contains(grp)) {
                g.group_ai_set_mission_ai(grp, kind, plot, unit);
            }
            if let Some(site) = site {
                crate::doom_sites::tag_squad(g, grp, site);
            }
        }
    }
}

/// Is `u` one of the units that hold a city?
pub(crate) fn city_guard(g: &Game, u: UnitId) -> bool {
    matches!(g.units[u].ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER))
}

/// Does the treasury cover `price` gold for a better unit in place of `u` (an upgrade, or a spell that
/// converts its caster: `casting::gold_price`) and leave the reserve?
pub(crate) fn can_pay_upgrade(g: &Game, u: UnitId, price: i32) -> bool {
    // Keep a reserve for a few turns of deficit; defenders first. A school caster's upgrade (an
    // Adept that becomes a Mage) opens its second circle of spells: it pays like a defender's
    // (magic.rs, "The caster school"). The gold a civilization keeps comes on top, once.
    let p = g.units[u].owner;
    let own = crate::ext::upgrade_reserve(g, p, 20 + 3 * g.players[p].cities.len() as i32); // trait-play
    let keep = crate::ext::gold_floor(g, p) + if city_guard(g, u) || crate::magic::apprentice(g, u) { own } else { own * 2 };
    g.players[p].gold - price >= keep
}

/// Promotions and upgrades before the unit acts.
fn upkeep(g: &mut Game, u: UnitId) {
    // Promote while possible (FfH units may have several picks).
    for _ in 0..8 {
        if !g.units.contains(u) || !g.units[u].promotion_ready {
            break;
        }
        let Some(best) = best_promotion(g, u) else { break };
        g.unit_promote(u, Some(best), None);
    }
    if !g.units.contains(u) {
        return;
    }
    // Upgrade when gold is comfortable: the strongest target whose price leaves the reserve.
    let p = g.units[u].owner;
    let ut = g.units[u].unit_type;
    if g.d.units[ut].calling {
        choose_calling(g, u);
        return;
    }
    // (A unit of another civilization's line, a Goblin or a Vampire, upgrades along that line
    // whoever owns it: `unit_get_upgrade_city_for`.)
    let civ = g.d.units[ut].upgrade_civ.or_else(|| g.player_get_civilization_type(p));
    let defender = city_guard(g, u);
    let power_of = |t: UnitType| if defender { crate::production::type_city_defense(g.d, &g.d.units[t]) as i32 } else { crate::view::type_attack_power(g.d, t) };
    let present = power_of(ut);
    let mut best: Option<(UnitType, i32, i32)> = None;
    // The stronger targets that our gold does not reach yet.
    let mut dear: Vec<UnitType> = Vec::new();
    for (class, &ok) in g.d.units[ut].upgrade_unit_class.iter_enumerated() {
        if !ok {
            continue;
        }
        let Some(target) = civ.and_then(|c| g.d.civ_unit(c, class)) else { continue };
        // (A Kuriotate Frigate would become an Airship, a land unit that no AI code loads or flies.)
        if g.unit_get_domain_type(u) == DomainType::DOMAIN_SEA && g.d.units[target].domain_type != Some(DomainType::DOMAIN_SEA) {
            continue;
        }
        let price = g.unit_upgrade_price(u, target);
        let power = power_of(target);
        // Never to a weaker unit (Manes, 20 attack and 10 unholy, to a Scout, 20).
        if power < present {
            continue;
        }
        if !can_pay_upgrade(g, u, price) {
            if power > present {
                dear.push(target);
            }
            continue;
        }
        if !g.unit_can_upgrade(u, Some(target), false) {
            continue;
        }
        if best.map_or(true, |(_, b, _)| power > b) {
            best = Some((target, power, price));
        }
    }
    // No sidestep to a unit no stronger while a stronger one only waits for its gold: it would leave
    // the line for good.
    if let Some((target, _, price)) = best.filter(|&(_, power, _)| power > present || !dear.iter().any(|&t| g.unit_can_upgrade(u, Some(t), true))) {
        crate::trace!(g, p, "upgrade {} -> {} ({} gold)", g.d.units[ut].base.type_, g.d.units[target].base.type_, price);
        // (The new unit keeps the old one's AI.)
        if let Some(ai) = crate::production::soldier_from_healer(g.d, g.units[u].ai_type, target) {
            g.unit_ai_set_unit_ai_type(u, ai);
        }
        g.unit_upgrade(u, Some(target));
        // C++ AI_upgrade: upgrade(eBestUnit); doDelayedDeath(); -- the old unit goes now.
        if g.units.contains(u) {
            g.unit_do_delayed_death(u);
        }
    }
}

/// An Adventurer's calling (free: `UnitInfo::calling`), as soon as it can choose one: an Axeman first,
/// then an Archer behind it, a Horseman, a Hunter, and every fifth an Adept while our mana gives it a spell worth having
/// (`casters::best_sphere`). They follow the order by how many were called before.
fn choose_calling(g: &mut Game, u: UnitId) {
    let d = g.d;
    let p = g.units[u].owner;
    let civ = g.unit_get_civilization_type(u);
    let mettle = d.t::<PromotionType>("PROMOTION_METTLE");
    let called = g.players[p].units.iter().filter(|&&o| g.units[o].has_promotion[mettle] && !d.units[g.units[o].unit_type].calling).count();
    let spells = crate::casters::casters_study(g, p) || crate::casters::best_sphere(g, p) >= crate::casters::MIN_SPHERE_VALUE;
    let order = ["UNITCLASS_AXEMAN", "UNITCLASS_ARCHER", "UNITCLASS_HORSEMAN", "UNITCLASS_HUNTER", if spells { "UNITCLASS_ADEPT" } else { "UNITCLASS_AXEMAN" }];
    for i in 0..order.len() {
        let class = order[(called + i) % order.len()];
        let Some(target) = d.civ_unit(civ, d.t::<UnitClassType>(class)).filter(|&t| g.unit_can_upgrade(u, Some(t), false)) else { continue };
        crate::trace!(g, p, "calling {} -> {}", d.units[g.units[u].unit_type].base.type_, d.units[target].base.type_);
        let ai = if crate::mana::is_arcane(d, target) { UnitAIType::UNITAI_MAGE } else { UnitAIType::UNITAI_ATTACK };
        g.unit_ai_set_unit_ai_type(u, ai);
        g.unit_upgrade(u, Some(target));
        if g.units.contains(u) {
            g.unit_do_delayed_death(u);
        }
        return;
    }
}

/// Does promotion `promo` do nothing but better its unit's summons: Twincast and Summoner? (Combat I
/// to V pass a perk on to summons too, but serve the unit itself.)
fn serves_summons_only(d: &GameData, promo: PromotionType) -> bool {
    static NAMES: std::sync::OnceLock<[Option<PromotionType>; 2]> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| ["PROMOTION_TWINCAST", "PROMOTION_SUMMONER"].map(|name| d.ty::<PromotionType>(name))).contains(&Some(promo))
}

/// Does `u` know a spell that makes a unit, by the spell's fixed prerequisites (its promotions, the
/// unit's type, class, combat type and religion, its owner's civilization)?
fn can_summon(g: &Game, u: UnitId) -> bool {
    let d = g.d;
    let unit = &g.units[u];
    let info = &d.units[unit.unit_type];
    let civ = g.player_get_civilization_type(unit.owner);
    d.spells.iter().any(|s| {
        s.create_unit_type.is_some()
            && s.promotion_prereq1.map_or(true, |pr| unit.has_promotion[pr])
            && s.promotion_prereq2.map_or(true, |pr| unit.has_promotion[pr])
            && s.unit_prereq.map_or(true, |t| t == unit.unit_type)
            && s.unit_class_prereq.map_or(true, |c| info.unit_class_type == Some(c))
            && s.unit_combat_prereq.map_or(true, |c| info.unit_combat_type == Some(c))
            && s.religion_prereq.map_or(true, |r| unit.religion == Some(r))
            && s.civilization_prereq.map_or(true, |c| civ == Some(c))
    })
}

/// Does unit `u` fight by its magic: a caster of the corps, whatever job it has now (a Terraformer), a
/// hero or summon with more magic than attack (Hemah)? Not a priest that heals: a heal is a share of
/// the battle's base damage, whatever the healer's magic, and one marching with a stack has a war
/// wizard's AI.
pub(crate) fn fights_by_magic(g: &Game, u: UnitId) -> bool {
    !crate::magic::healer(g, u)
        && (matches!(g.units[u].ai_type, Some(UnitAIType::UNITAI_MAGE) | Some(UnitAIType::UNITAI_WARWIZARD))
            || g.unit_is_training_caster(u)
            || g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND && g.unit_stat(u, StatType::Magic) > g.unit_stat(u, StatType::Attack))
}

/// The enemies and the ground a unit's career should be made for ([`Outlook::of`]).
struct Outlook {
    /// The enemies that take the field.
    foes: Vec<UnitId>,
    /// Their cities' guards (docs/SIEGES.md), five to a city: met only in our attacks on a city.
    guards: Vec<UnitId>,
    ground: Vec<PlotIdx>,
    /// Percent of its blows that fall in our attacks on a city (a judgement by its job).
    cities: i32,
}

impl Outlook {
    /// The fighting units we know of the civilizations we are at war with or prepare war against;
    /// else of all we have met; else the barbarians. The ground: a city's defender fights in our
    /// cities, the others on our land and on those enemies'.
    fn of(g: &Game, u: UnitId, defender: bool) -> Outlook {
        let p = g.units[u].owner;
        let team = g.players[p].team;
        let next = crate::diplomacy::preparing_target(g, team);
        let civs: Vec<PlayerId> = g.players.keys().filter(|&o| g.players[o].alive && g.players[o].team != team && !g.player_is_barbarian(o)).collect();
        let foes_of = |of: &[PlayerId]| -> Vec<UnitId> {
            let units = of.iter().flat_map(|&o| g.players[o].units.iter().copied());
            units
                .filter(|&e| {
                    let info = &g.d.units[g.units[e].unit_type];
                    info.fights() && (g.unit_get_domain_type(e) == DomainType::DOMAIN_LAND || g.unit_is_city_guard(e)) && crate::view::known_threat(g, p, e) && g.unit_plot_opt(e).is_some_and(|q| crate::view::sees_units(g, team, q))
                })
                .collect()
        };
        let enemies: Vec<PlayerId> = civs.iter().copied().filter(|&o| g.at_war(team, g.players[o].team) || next == Some(g.players[o].team)).collect();
        let mut known = foes_of(&enemies);
        if known.is_empty() {
            let met: Vec<PlayerId> = civs.into_iter().filter(|&o| g.teams[team].has_met[g.players[o].team]).collect();
            known = foes_of(&met);
        }
        if known.is_empty() {
            known = foes_of(&g.wild_players());
        }
        let (guards, foes) = known.into_iter().partition(|&e| g.unit_is_city_guard(e));
        let ground = if defender {
            g.players[p].cities.iter().map(|&c| g.city_plot(c)).collect()
        } else {
            let ours = |q: PlotIdx| g.map.plots[q].owner.is_some_and(|o| o == p || enemies.contains(&o));
            g.map.plot_ids().filter(|&q| ours(q) && g.map.plots[q].revealed[team] && !g.plot_is_water(q) && !g.plot_is_peak(q)).collect()
        };
        let cities = match g.units[u].ai_type {
            _ if defender => 0,
            Some(UnitAIType::UNITAI_EXPLORE) => 0,
            Some(UnitAIType::UNITAI_ATTACK_CITY) => 60,
            _ => 35,
        };
        Outlook { foes, guards, ground, cities }
    }

    /// Percent of the unit's blows that fall on an enemy `is` holds for: the guards by the share of
    /// its blows in assaults, whatever their number (they outnumber the soldiers), the others by the rest.
    fn foes(&self, is: impl Fn(UnitId) -> bool) -> i32 {
        let share = |of: &[UnitId]| (of.iter().filter(|&&e| is(e)).count() * 100 / of.len().max(1)) as i32;
        let cities = if self.guards.is_empty() {
            0
        } else if self.foes.is_empty() && self.cities > 0 {
            100
        } else {
            self.cities
        };
        (share(&self.guards) * cities + share(&self.foes) * (100 - cities)) / 100
    }

    /// Percent of the enemies that are of unit combat `name`.
    fn class(&self, g: &Game, name: &str) -> i32 {
        let k = g.d.ty::<UnitCombatType>(name);
        self.foes(|e| k.is_some() && g.unit_get_unit_combat_type(e) == k)
    }

    /// Percent of the ground that `is` holds for.
    fn ground(&self, is: impl Fn(PlotIdx) -> bool) -> i32 {
        (self.ground.iter().filter(|&&q| is(q)).count() * 100 / self.ground.len().max(1)) as i32
    }

    /// Percent more damage that the bonuses `vs` against unit combats give over all its blows, x100.
    fn damage_vs(&self, g: &Game, vs: &IdxVec<UnitCombatType, i32>) -> i32 {
        vs.iter_enumerated().filter(|(_, &pct)| pct != 0).map(|(k, &pct)| pct * self.foes(|e| g.unit_get_unit_combat_type(e) == Some(k))).sum()
    }

    /// What specialty `skill` of promotion `promo` adds to unit `u`'s damage over all its blows,
    /// percent x100: its bonus (`Game::specialty_bonus`) by how often it applies.
    fn specialty(&self, g: &Game, u: UnitId, promo: PromotionType, skill: Specialty) -> i32 {
        let level = g.units[u].level;
        let terrain = |q: PlotIdx, names: [&str; 2]| g.map.plots[q].terrain_type.is_some_and(|t| names.contains(&g.d.terrains[t].base.type_.as_str()));
        let unnatural = || ["PROMOTION_DEMON", "PROMOTION_UNDEAD", "PROMOTION_ANGEL", "PROMOTION_ELEMENTAL"].map(|name| g.d.t::<PromotionType>(name));
        match skill {
            Specialty::Class => self.damage_vs(g, &g.d.promotions[promo].damage_vs),
            Specialty::CityAssault => 25 * self.cities,
            Specialty::Woods => 30 * self.ground(|q| g.map.plots[q].feature_type.is_some_and(|f| g.d.features[f].engagement_forest)),
            Specialty::Hills => 30 * self.ground(|q| g.plot_is_hills(q)),
            Specialty::Desert => 35 * self.ground(|q| terrain(q, ["TERRAIN_DESERT", "TERRAIN_BURNING_SANDS"])),
            Specialty::Winter => 35 * self.ground(|q| terrain(q, ["TERRAIN_TUNDRA", "TERRAIN_SNOW"])),
            Specialty::VeteranHunter => 30 * self.foes(|e| g.units[e].level > level),
            Specialty::Bully => 20 * self.foes(|e| g.units[e].level < level),
            Specialty::HeroSlayer => 45 * self.foes(|e| g.unit_is_hero(e)),
            Specialty::Banishment => {
                let kinds = unnatural();
                35 * self.foes(|e| g.units[e].duration > 0 || kinds.iter().any(|&k| g.units[e].has_promotion[k]))
            }
        }
    }

    /// What archetype `a`'s rule in battle is worth beside its growth (docs/PROMOTIONS.md, "Martial
    /// archetypes"), in percent of a unit's worth. The rules that work against anyone are judged so
    /// that the archetypes of a class stand about level, as the battle lab measured them; the rest
    /// follows the enemies (Duelist, Witch Hunter, Pikeman) and the unit's job (Breacher).
    fn archetype(&self, g: &Game, a: Archetype, promo: PromotionType) -> i32 {
        let info = &g.d.promotions[promo];
        // (A unit that seeks a class out finds it twice as often as its share.)
        let hunted = self.damage_vs(g, &info.damage_vs) * 2 / 100;
        hunted
            + match a {
                Archetype::Juggernaut => 18,
                Archetype::Bulwark => 20,
                Archetype::Duelist => 30 * self.class(g, "UNITCOMBAT_MELEE") / 100,
                Archetype::Mauler => 14,
                Archetype::Harpoonist => 24,
                Archetype::Abductor => 26,
                Archetype::WitchHunter => 4,
                // (It takes the flankers' charges for the squad, too.)
                Archetype::Pikeman => 4 + 40 * self.class(g, "UNITCOMBAT_MOUNTED") / 100,
                Archetype::Berserker => 12,
                Archetype::Marksman => 18,
                Archetype::Skirmisher => 10,
                // (About half the blows in an assault fall on the city's guards.)
                Archetype::Breacher => 6 + info.damage_vs_guards * self.cities / 200 + self.cities / 10,
                Archetype::Reaper => 20,
                Archetype::Fusillade => 24,
                // Its heals are its work: half as strong again.
                Archetype::Physician => 50,
                _ => 0,
            }
    }
}

/// Value of a promotion for this unit (AI heuristic; C++ `AI_promotionValue` is not ported).
pub fn promotion_value(g: &Game, u: UnitId, promo: PromotionType) -> i32 {
    let info = &g.d.promotions[promo];
    let unit = &g.units[u];
    let caster = fights_by_magic(g, u);
    let defender = matches!(unit.ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER));
    if let Some(training) = info.training {
        // Rank only offered specializations. Avoid giving every unit in a stack the same
        // primary. Value the spells a domain actually teaches, including on upgrade.
        let repeats = g.unit_plot_opt(u).map_or(3, |plot| {
            let same = g.map.plots[plot].units.iter().filter(|&&v| g.units[v].owner == unit.owner && g.units[v].has_promotion[promo]).count();
            same.min(3) as i32
        });
        let growth = stat_changes_value(g, u, &info.growth, caster, defender);
        // A specialty is its unit's own bonus, as good beside another like it: a stack's variety only
        // hedges against other enemies. An archetype grows for two more levels as a rule, beside its
        // battle rule. A sphere is judged by its spells, and a caster's taste varies the corps.
        let (diversity, fit, use_, taste) = match training {
            Training::Specialty(skill) => ((3 - repeats) * 2, growth, Outlook::of(g, u, defender).specialty(g, u, promo, skill) / 50, 4),
            Training::Primary(a) | Training::Role(a) => ((3 - repeats) * 12, growth * 2, Outlook::of(g, u, defender).archetype(g, a, promo), 6),
            _ => ((3 - repeats) * 12, growth, 0, 24),
        };
        let spell = training.sphere().map_or(0, |rank| crate::magic::promotion_value(g, u, rank).min(150) / 3);
        let variety = ffh_core::rng::Rng::new((unit.ai_birthmark as u32).wrapping_mul(997) ^ (promo.idx() as u32).wrapping_mul(911)).get_i(taste, "Training preference");
        // City Assault works only for the attacker of a city: a defender takes any other specialty
        // first.
        let idle = if defender && matches!(training, Training::Specialty(Specialty::CityAssault)) { -60 } else { 0 };
        for (name, value) in [("base", 50), ("diversity", diversity), ("unit_stats", fit), ("battle_use", use_), ("spells", spell), ("training_preference", variety), ("idle_in_defense", idle)] {
            dlog::term("promotion", name, value);
        }
        return 50 + diversity + fit + use_ + spell + variety + idle;
    }
    if serves_summons_only(g.d, promo) && !can_summon(g, u) {
        dlog::term("promotion", "no_summons", 1);
        return 1;
    }
    let mut v = info.ai_weight;
    let mut log = dlog::Steps::new("promotion", 0);
    log.at("ai_weight", v);
    v += stat_changes_value(g, u, &info.stat_changes, caster, defender);
    log.at("unit_stats", v);
    // A place bonus counts on both the unit's attack and defence in a battle (docs/UNIT_STATS.md):
    // a defender's city defence on its hits back too, an attacker's city attack on the blows it takes.
    v += info.city_defense_percent * if defender { 4 } else { 0 };
    log.at("city_defense", v);
    v += info.city_attack_percent * if defender { 0 } else { 3 };
    log.at("city_attack", v);
    v += info.moves_change * if defender { 5 } else { 60 };
    log.at("moves", v);
    v += cargo_value(g, u, info.cargo_change);
    log.at("cargo", v);
    v += info.withdrawal_change * 2;
    log.at("withdrawal", v);
    v += info.combat_heal_percent / 2 + info.same_tile_heal_change + info.adjacent_tile_heal_change;
    log.at("healing", v);
    v += info.damage_type_attack.iter().sum::<i32>() * 4;
    log.at("damage_types", v);
    // The battle levers (docs/UNIT_ROLES.md): damage against and resistance to unit combats at
    // about a quarter of their percentage (they work against some enemies), piercing, pursuit and bodyguard.
    v += (info.damage_vs.iter().sum::<i32>() + info.resist_vs.iter().sum::<i32>()) / 4;
    log.at("against_unit_types", v);
    v += i32::from(info.armor_piercing) * 10 + i32::from(info.pursuit) * 10 + i32::from(info.bodyguard) * 10;
    log.at("piercing_and_pursuit", v);
    if caster {
        v += info.spell_caster_xp * 3;
    }
    log.at("caster_experience", v);
    // The spells it opens (magic.rs): a caster's sphere by what it can cast with it.
    if crate::magic::enabled(g, unit.owner) {
        v += crate::magic::promotion_value(g, u, promo);
    }
    log.at("spells", v);
    v.max(1)
}

/// What `change` more cargo space is worth to ship `u`: by the share it adds to the ship's own (a
/// Trireme of 1 carries twice as much, a Galleon of 3 a third more), and only to a transport, which
/// carries our army or settlers: more than a level of Combat to all but the largest.
fn cargo_value(g: &Game, u: UnitId, change: i32) -> i32 {
    let unit = &g.units[u];
    let ferries = matches!(unit.ai_type, Some(UnitAIType::UNITAI_ASSAULT_SEA) | Some(UnitAIType::UNITAI_SETTLER_SEA)) && crate::naval::is_transport_type(&g.d.units[unit.unit_type]);
    if change == 0 || !ferries {
        return 0;
    }
    change * 150 / unit.cargo_capacity.max(1)
}

/// What a promotion's battle stat changes are worth to unit `u` (docs/UNIT_STATS.md): each change
/// of attack, defence, magic or magic defence as the percentage it makes of the damage dealt or
/// taken (a hit is ATK less DEF, so a point against what gets through a usual one), HP as its
/// percentage, weighted by what the unit does with the stat. Its attack and defence as before stats (a defender the defence, the
/// others both), magic for a unit that fights by it alone ([`fights_by_magic`]), magic defence at a quarter (a third on the front
/// line), each point of accuracy or evasion about a percent of damage dealt or taken, a crit point
/// half that, a point of speed 5. A ship counts only what the naval duel reads.
fn stat_changes_value(g: &Game, u: UnitId, changes: &[StatChange; StatType::NUM], caster: bool, defender: bool) -> i32 {
    // Ships fight the naval duel, never the formation battle: it reads the attack percentage as
    // strength, attacking and defending (`Game::unit_apply_stat_changes`), attack and defence
    // points in the ratings it starts from (Heroic Strength, Heroic Defense), and no other stat.
    if g.unit_get_domain_type(u) == DomainType::DOMAIN_SEA {
        let (attack, defense) = (changes[StatType::Attack.idx()], changes[StatType::Defense.idx()]);
        return attack.percent * 2
            + attack.flat * 100 / g.unit_attack_rating(u).max(10)
            + defense.flat * 100 / g.unit_defense_rating(u).max(10);
    }
    let front = g.unit_engages_on_land(u) && g.unit_engage_row_order(u)[0] == 0;
    // (A usual defence is 8, and a usual hit takes 20.)
    let sheet = g.d.units[g.units[u].unit_type].battle_stats;
    let pct = |s: StatType| {
        let c = changes[s.idx()];
        let usual = match s {
            StatType::Attack => (sheet[0] - 8).max(8),
            StatType::Magic => (sheet[2] - 8).max(8),
            StatType::Defense | StatType::MagicDefense => 20,
            _ => return c.percent + c.flat * 100 / g.unit_stat(u, s).max(10),
        };
        (c.percent * POINT_PER_PERCENT + c.flat * POINT_PER_FLAT) / usual
    };
    let points = |s: StatType| changes[s.idx()].flat;
    let mut v = 0;
    v += pct(StatType::Attack) * if defender { 1 } else { 2 } / 2;
    v += pct(StatType::Defense) * if defender { 2 } else { 1 };
    v += if caster { pct(StatType::Magic) * 2 } else { 0 };
    v += pct(StatType::MagicDefense) / if front { 3 } else { 4 };
    v += pct(StatType::Hp);
    v += points(StatType::Accuracy) + points(StatType::Evasion) + points(StatType::Crit) / 2;
    v += points(StatType::Speed) * 5;
    v
}

/// The promotion `u` takes: the one worth most; none when all it may take are card promotions that
/// would do it harm or no good (they stay open to it).
pub fn best_promotion(g: &Game, u: UnitId) -> Option<PromotionType> {
    let mut best: Option<(PromotionType, i32)> = None;
    let options = if g.unit_uses_training(u) { g.unit_promotion_options(u) } else { g.d.promotions.keys().collect() };
    let p = g.units[u].owner;
    dlog::begin(g, p, "promotion", "");
    for promo in options {
        if !g.unit_can_promote(u, Some(promo), None) {
            continue;
        }
        dlog::open("promotion");
        let v = crate::ext::promotion_value(g, u, promo, promotion_value(g, u, promo)); // civ-mechanics, trait-play, the battle cards (docs/CARDS.md)
        // A career choice is always made; anything else may be left (an Evoker for a healer).
        let refused = v <= 0 && g.d.promotions[promo].training.is_none();
        dlog::option("promotion", "", &g.d.promotions[promo].base.type_, v, dlog::Rate::ONE, if refused { "no value for the unit" } else { "" });
        if refused {
            continue;
        }
        if best.map_or(true, |(_, b)| v > b) {
            best = Some((promo, v));
        }
    }
    if let Some((promo, _)) = best {
        dlog::pick(g, p, "promotion", "", &g.d.promotions[promo].base.type_, "value");
    }
    best.map(|(p, _)| p)
}

// ----------------------------------------------------------------------------
// Workers
// ----------------------------------------------------------------------------

// ----------------------------------------------------------------------------
// Military
// ----------------------------------------------------------------------------

pub(crate) fn nearest_city(g: &Game, p: PlayerId, from: PlotIdx) -> Option<CityId> {
    let (x, y) = g.map.xy(from);
    g.players[p].cities.iter().copied().min_by_key(|&c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c))
}

/// Defenders a city wants (garrison quota). Smaller than production's (`production::decide`
/// also counts raiders in sight that cannot strike next turn, lairs, the second defender): a
/// defender trained for those is spare here and walks to a city enemies can strike next turn,
/// and its city trains another. That is triage, kept on purpose: one quota for both
/// (`defense::quota`, switch `GARRISON_QUOTA`) held the defenders the struck cities needed and
/// was reverted (docs/AI_LOG.md, "One garrison quota for production and placement").
pub(crate) fn garrison_quota(g: &Game, v: &View, c: CityId) -> i32 {
    let plot = g.city_plot(c);
    let mut q = 1 + i32::from(g.city_is_capital(c));
    if v.danger_at(plot) > 0 {
        q += 1 + v.danger_at(plot) / 1000;
    }
    // The rival civilizations near the city (defense.rs): spare defenders walk to the border.
    q += v.rival_def.get(&c).copied().unwrap_or(0);
    // A probe's garrison (probes.rs): the Turtle keeps a multiple of it in every city (above the
    // cap), the Rush and the Expand one.
    let probe_q = crate::ext::garrison_quota(g, v.p, q, false);
    // The extra defenders of the cities that decide the game (a lifeboat, a victory city) stay
    // there, above the cap: production trains them for that city.
    let guards = v.guards.get(&c).copied().unwrap_or(0);
    let quota = if probe_q > q { probe_q } else { probe_q.min(5) };
    // (An ordered garrison, or that of a city that decides a war, is a floor, besides the city's own guards.)
    let ordered = match crate::grand_plan::least_garrison(g, c) {
        0 => 0,
        n => n + crate::production::counted_guards(g, c),
    };
    (quota + guards).max(ordered)
}

fn garrison_unit(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let p = v.p;
    let here = g.unit_plot(u);
    // Drawn by the military allocator to a city in danger (military_alloc.rs).
    if crate::military_alloc::defend_garrison(g, v, grp, here) {
        return;
    }
    // Overseas with no city of ours there (For the Horde's converts, a lost colony's defender).
    if crate::stranded::go_home(g, v, grp, u) {
        return;
    }
    if let Some(c) = g.map.plots[here].plot_city.filter(|&c| g.cities[c].owner == p) {
        // (The quota counts the city's guards, the owner's rule: they hold it without orders; a
        // weak one only once it has healed, `production::guard_counts`.)
        let have = v.garrison.get(&c).copied().unwrap_or(0) + crate::production::counted_guards(g, c);
        let invested = g.city_siege_counts(c);
        let quota = garrison_quota(g, v, c);
        // (The soldiers of a least garrison stay in: no sortie.)
        if ((have >= quota || invested) && !crate::grand_plan::garrison_keeps(g, u) && crate::oracle::sortie_ok(g, p, here, u) && attack_adjacent(g, v, grp, u, 800, "sortie")) || have < quota || invested {
            *v.garrison.entry(c).or_insert(0) += 1;
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                hold(g, grp);
            }
            return;
        }
    }
    // Go to the city that most needs a defender. Only cities that need one are scored, so the
    // flood (their travel times) runs only when there is one.
    // Another city has the defenders standing in it plus those on their way there. (Those
    // committed there this turn that stand in it already, holders and arrivals, are among the
    // standing ones: counting `v.garrison` as well counted them twice, so spares went mostly to
    // the cities whose garrisons took their orders later in the turn.) This unit's own city has
    // only the defenders that chose to hold it so far, and its guards.
    let mut needs: Vec<(CityId, PlotIdx, i32)> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        let have = if cp == here {
            v.garrison.get(&c).copied().unwrap_or(0) + crate::production::counted_guards(g, c)
        } else {
            garrison(g, p, cp).0 + v.garrison_incoming.get(&c).copied().unwrap_or(0)
        };
        let need = garrison_quota(g, v, c) - have;
        if need > 0 {
            needs.push((c, cp, need));
        }
    }
    let mut best: Option<CityId> = None;
    if !needs.is_empty() {
        // The flood stops once it has arrived at every such city (one city per plot; `find`
        // below takes a plot's first arrival).
        let mut seen = vec![false; needs.len()];
        let mut left = needs.len();
        let reach = v.flood.run_until(g, u, 8, false, |r| {
            if let Some(i) = needs.iter().position(|n| n.1 == r.plot) {
                if !seen[i] {
                    seen[i] = true;
                    left -= 1;
                }
            }
            left == 0
        });
        let mut scored: Vec<(i32, CityId, PlotIdx)> = needs
            .iter()
            .filter_map(|&(c, cp, need)| reach.iter().find(|r| r.plot == cp).map(|r| (need * 100 - r.turns * 10, c, cp)))
            .collect();
        // (Stable: of equal scores the older city. The flood crosses unknown land the rules may refuse:
        // the best city with a way to it.)
        scored.sort_by_key(|&(score, ..)| std::cmp::Reverse(score));
        best = scored.into_iter().take(REFUSED_GOALS).find(|&(_, _, cp)| crate::naval::has_way(g, grp, cp)).map(|(_, c, _)| c);
    }
    match best {
        Some(c) => {
            *v.garrison.entry(c).or_insert(0) += 1;
            move_to(g, grp, g.city_plot(c), 0);
            if g.units.contains(u) && g.unit_plot(u) != g.city_plot(c) {
                *v.garrison_incoming.entry(c).or_insert(0) += 1;
            }
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                hold(g, grp);
            }
        }
        None => {
            if g.map.plots[here].plot_city.is_none() {
                walk_to_a_city(g, grp, here);
            }
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                hold(g, grp);
            }
        }
    }
}

/// Attack an adjacent (one move) enemy if the odds are at least `min_odds` (of 1000).
/// Returns true if an attack was made.
/// `site` names the caller in the record of the forecast rule (`military::field_call`). On the
/// forecast (switch `FORECAST`, never the barbarians), `min_odds` is the chance the plot falls in
/// the battle the pool on our plot fights (every unit of ours there that can attack it), not the
/// unit's duel odds.
pub(crate) fn attack_adjacent(g: &mut Game, v: &View, grp: GroupId, u: UnitId, min_odds: i32, site: &'static str) -> bool {
    if attack_power(g, u) == 0 || !g.unit_can_attack(u) || g.unit_moves_left(u) <= 0 {
        return false;
    }
    let here = g.unit_plot(u);
    let (x, y) = g.map.xy(here);
    let p = g.units[u].owner;
    let forecast = crate::military::forecast_on(g, p);
    // A barbarian band (docs/BARBARIANS.md) fights as one squad: its attack is judged on the
    // rules' battle forecast of its squad against the plot's, not on its head's duel odds.
    let band = !forecast && is_band(g, grp);
    let mut best: Option<(PlotIdx, i32)> = None;
    for dir in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
        if !g.plot_is_visible_enemy_unit_for_unit(q, u) {
            continue;
        }
        if !g.unit_can_move_or_attack_into(u, q, false) {
            continue;
        }
        let Some(def) = g.plot_get_best_defender(q, None, Some(g.units[u].owner), Some(u), false, false, false) else { continue };
        let odds = g.get_combat_odds(u, def);
        let city_bonus = if g.map.plots[q].plot_city.is_some() { 100 } else { 0 };
        if band && g.engage_applies(u, q) {
            let Some(won) = band_goes(g, v, here, q, here, ffh_core::engagement::ForecastTurn::Now, min_odds) else { continue };
            if best.map_or(true, |(_, s)| won + city_bonus > s) {
                best = Some((q, won + city_bonus));
            }
            continue;
        }
        if forecast && g.engage_applies(u, q) {
            let attacks = crate::military::pool_attack(g, p, here, q);
            if attacks.is_empty() {
                continue;
            }
            let c = crate::military::field_call(g, v, p, &attacks, q, crate::military::Rule::Bar(min_odds), Some(site), || Some((odds >= min_odds, crate::combat_sim::Sim { first: odds, ..Default::default() })));
            let score = c.est.map_or(1000, |e| e.p_take) + city_bonus;
            if c.go && best.map_or(true, |(_, s)| score > s) {
                best = Some((q, score));
            }
            continue;
        }
        let score = odds + city_bonus;
        if odds >= min_odds && best.map_or(true, |(_, s)| score > s) {
            best = Some((q, score));
        }
    }
    if let Some((q, score)) = best {
        if g.telemetry.on() {
            let odds = if forecast {
                g.plot_get_best_defender(q, None, Some(p), Some(u), false, false, false).map_or(1000, |d| g.get_combat_odds(u, d))
            } else {
                score - if g.map.plots[q].plot_city.is_some() { 100 } else { 0 }
            };
            crate::predict::attack(g, g.units[u].owner, u, q, odds, "adjacent");
            crate::predict::attack2(g, Some(&v.forecasts), g.units[u].owner, u, q, "adjacent");
        }
        move_to(g, grp, q, MOVE_DIRECT_ATTACK);
        true
    } else {
        false
    }
}

/// Reachable plot next to a visible enemy unit we are likely to beat, close to our lands.
fn best_hunt_target(g: &Game, v: &View, u: UnitId, reach: &[Reached]) -> Option<Reached> {
    let my_power = attack_power(g, u);
    if my_power == 0 {
        return None;
    }
    let mut best: Option<(Reached, i32)> = None;
    for r in reach {
        if r.turns == 0 || !g.plot_is_visible_enemy_unit_for_unit(r.plot, u) {
            continue;
        }
        let owner = g.map.plots[r.plot].owner;
        if owner.is_some_and(|o| o != v.p) && g.map.plots[r.plot].plot_city.is_some() {
            continue; // cities are war targets, not hunting targets
        }
        let enemy_power: i32 = g.map.plots[r.plot].units.iter().map(|&e| attack_power(g, e).max(crate::view::defense_power(g, e))).max().unwrap_or(0);
        if enemy_power * 10 > my_power * 8 {
            continue;
        }
        let score = 1000 - r.turns * 100 + if owner == Some(v.p) { 300 } else { 0 };
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((*r, score));
        }
    }
    best.map(|(r, _)| r)
}

/// Forecasts a band's hunt plays at most, the best-placed targets first.
const BAND_HUNT_FORECASTS: usize = 3;

/// A barbarian band's hunt target ([`best_hunt_target`]'s targets and order: a reachable plot
/// with a visible enemy, the nearest first; and, unlike a lone unit's, an enemy city: a band
/// besieges): the first of the best [`BAND_HUNT_FORECASTS`] that the band's squad would attack on
/// its next turn ([`band_goes`] at 50%), instead of the head's power against the strongest unit
/// there.
fn band_hunt_target(g: &Game, v: &View, u: UnitId, reach: &[Reached]) -> Option<Reached> {
    let here = g.unit_plot(u);
    let mut cands: Vec<(i32, Reached)> = Vec::new();
    for r in reach {
        if r.turns == 0 || !g.plot_is_visible_enemy_unit_for_unit(r.plot, u) {
            continue;
        }
        let owner = g.map.plots[r.plot].owner;
        cands.push((1000 - r.turns * 100 + if owner == Some(v.p) { 300 } else { 0 }, *r));
    }
    // Best score first; ties: the reach order (stable sort).
    cands.sort_by_key(|&(s, _)| std::cmp::Reverse(s));
    cands.into_iter().take(BAND_HUNT_FORECASTS).find(|(_, r)| band_goes(g, v, here, r.plot, here, ffh_core::engagement::ForecastTurn::Next, 500).is_some()).map(|(_, r)| r)
}

fn explore(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    if attack_adjacent(g, v, grp, u, 750, "explore") {
        return;
    }
    if !alive(g, grp) || !g.units.contains(u) {
        return;
    }
    match explore_step(g, v, grp, u) {
        Some((plot, step)) => {
            v.claimed.push(plot);
            explore_move(g, grp, step);
        }
        None if g.game_turn() < 150 && home_unexplored(g, v.p) || crate::raid_wars::kept_off(g, v.p, grp) => {
            // Nothing safe in reach today, but the land is not known yet (or a raid war closes
            // some of it for a while): wait in a city rather than become an army unit
            // (production would only train another explorer).
            let here = g.unit_plot(u);
            if g.map.plots[here].plot_city.is_none() {
                walk_to_a_city(g, grp, here);
            }
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                hold(g, grp);
            }
        }
        None => {
            // Nothing left to explore: become a regular army unit.
            g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_ATTACK);
            if let Some(ng) = g.units[u].group {
                crate::military::army(g, v, ng, u);
            }
        }
    }
}

/// Where land explorer `u` (group `grp`) is bound for, and where it ends this turn. One turn at a
/// time, ending where no enemy we see can reach: a multi-turn move gets no orders until it ends, and
/// explorers walked on into the animals the first steps revealed (nearly every scout died, most a few
/// turns out). A goal with a safe way to it comes before a better one without, a far one too
/// ([`safe_goal`]); with none, as near the best goal as is safe ([`safe_step`]).
pub(crate) fn explore_step(g: &Game, v: &mut View, grp: GroupId, u: UnitId) -> Option<(PlotIdx, PlotIdx)> {
    safe_goal(g, v, u).or_else(|| {
        let plot = explore_target(g, v, u)?;
        Some((plot, safe_step(g, v, grp, u, plot)))
    })
}

/// The explorer moves to `step` ([`explore_step`]) and is asked again next turn.
pub(crate) fn explore_move(g: &mut Game, grp: GroupId, step: PlotIdx) {
    move_to(g, grp, step, 0);
    end_move(g, grp);
}

/// Ends the turn of a group just sent somewhere, with no orders left for the next one.
pub(crate) fn end_move(g: &mut Game, grp: GroupId) {
    if alive(g, grp) && !g.groups[grp].mission_queue.is_empty() && !g.group_ready_to_move(grp, false) {
        g.group_clear_mission_queue(grp);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
}

/// Where an explorer bound for `target` ends this turn: the target if it gets there today, else
/// where the way there ends today when no enemy we see can reach that plot (a way round a bay or a
/// mountain first leads away from the target), else the plot it reaches today that no enemy we see
/// can reach, nearest the target (more unrevealed plots around it first on a tie); the target itself
/// when every such plot is unsafe. A raid enemy's land closed to the group (`raid_wars.rs`) is no
/// place to end it either: with nothing else, the explorer stays.
fn safe_step(g: &Game, v: &mut View, grp: GroupId, u: UnitId, target: PlotIdx) -> PlotIdx {
    let team = v.team;
    let (tx, ty) = g.map.xy(target);
    let reach = v.flood.run(g, u, 0, false);
    if reach.iter().any(|r| r.plot == target) {
        return target;
    }
    let p = v.p;
    let shut = crate::raid_wars::kept_off(g, p, grp);
    let unsafe_end = |v: &View, q: PlotIdx| v.danger_at(q) > 0 || shut && crate::raid_wars::raid_land(g, team, q) || g.map.plots[q].plot_city.is_some_and(|c| g.cities[c].owner != p);
    let here = g.unit_plot(u);
    let on_the_way = g.group_find_path(grp, here, target, MOVE_IGNORE_DANGER).and_then(|path| path.end_turn_plot);
    if let Some(e) = on_the_way.filter(|&e| e != here && !unsafe_end(v, e)) {
        return e;
    }
    let mut best: Option<((i32, i32, PlotIdx), PlotIdx)> = None;
    for r in &reach {
        if unsafe_end(v, r.plot) {
            continue;
        }
        let (x, y) = g.map.xy(r.plot);
        let mut unrevealed = 0;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if g.plot_xy(x, y, dx, dy).is_some_and(|q| !g.map.plots[q].revealed[team]) {
                    unrevealed += 1;
                }
            }
        }
        let key = (g.plot_distance(x, y, tx, ty), -unrevealed, r.plot);
        if best.map_or(true, |(k, _)| key < k) {
            best = Some((key, r.plot));
        }
    }
    best.map_or(if shut { here } else { target }, |(_, q)| q)
}

/// Is a fifth or more of our capital's landmass still unrevealed (production's reason to train
/// an explorer, `production::decide`)?
pub(crate) fn home_unexplored(g: &Game, p: PlayerId) -> bool {
    let Some(capital) = g.player_get_capital_city(p) else { return false };
    let Some(a) = g.map.plots[g.city_plot(capital)].area else { return false };
    let unknown = g.area_get_num_unrevealed_tiles(a, g.players[p].team);
    unknown * 5 > g.map.areas[a].num_tiles && unknown > 20
}

/// How near an unrevealed goal without a way another unrevealed one, no fewer turns away, is taken to
/// have none either.
const REFUSED_NEAR: i32 = 3;

/// The land explorer's next goal: the reachable plot (8 turns) that reveals the most unrevealed
/// plots or a goody hut, per turn of travel, away from danger and other explorers' goals, and to
/// which the rules find a way (the flood also crosses unrevealed land behind closed borders).
pub(crate) fn explore_target(g: &Game, v: &mut View, u: UnitId) -> Option<PlotIdx> {
    let reach = v.flood.run(g, u, EXPLORE_TURNS, false);
    explore_goal(g, v, u, &reach, |r, worth| Some(worth * 10 / (r.turns + 1)))
}

/// How far off, in turns, an explorer looks for its next goal; and how far for one it has a safe way
/// to when none of those is near ([`safe_goal`]).
const EXPLORE_TURNS: i32 = 8;
const EXPLORE_FAR_TURNS: i32 = 24;

/// The goal ([`explore_goal`]) that explorer `u` can walk to over plots no enemy can reach, and where
/// it ends this turn on such a way: where the rules' way there ends today when that is a step along
/// a safe way, else the plot it reaches today that is fewest steps from the goal on one. A goal at
/// most [`EXPLORE_TURNS`] turns off comes first, then one up to [`EXPLORE_FAR_TURNS`]. How far a goal
/// is counts in steps of the safe way, not in turns of the straight one: every turn brings the
/// explorer nearer its goal by that count, so the goal only gains on the others. (Weighed by the
/// straight way, a goal behind a barbarian city lost to another at the first step of the way round
/// and won again after the first step back: the explorer went to and fro.)
fn safe_goal(g: &Game, v: &mut View, u: UnitId) -> Option<(PlotIdx, PlotIdx)> {
    let here = g.unit_plot(u);
    let reach = v.flood.run(g, u, EXPLORE_FAR_TURNS, false);
    // The plots a safe way may pass: no danger, no foreign city, no land a raid war closes to it.
    let shut = g.units[u].group.is_some_and(|grp| crate::raid_wars::kept_off(g, v.p, grp));
    let mut safe = vec![false; g.map.num_plots()];
    for r in &reach {
        safe[r.plot.idx()] = v.danger_at(r.plot) == 0 && !g.map.plots[r.plot].plot_city.is_some_and(|c| g.cities[c].owner != v.p) && !(shut && shut_goal(g, v.team, r));
    }
    safe[here.idx()] = true;
    let from_here = steps_over(g, &safe, here);
    let moves = g.unit_base_moves(u).max(1);
    let within = |turns: i32| {
        explore_goal(g, v, u, &reach, |r, worth| {
            let steps = from_here[r.plot.idx()];
            (steps <= turns.saturating_mul(moves)).then(|| worth * 100 * moves / (steps + moves))
        })
    };
    let goal = within(EXPLORE_TURNS).or_else(|| within(EXPLORE_FAR_TURNS))?;
    let today = v.flood.run(g, u, 0, false);
    if today.iter().any(|r| r.plot == goal) {
        return Some((goal, goal));
    }
    // (The goal itself may be in danger the explorer can stand.)
    let steps = steps_over(g, &safe, goal);
    let left = steps[here.idx()];
    let nearer = |q: PlotIdx| safe[q.idx()] && steps[q.idx()] < left;
    let on_the_way = g.units[u].group.and_then(|grp| g.group_find_path(grp, here, goal, MOVE_IGNORE_DANGER)).and_then(|path| path.end_turn_plot);
    let step = on_the_way.filter(|&e| nearer(e)).or_else(|| today.iter().map(|r| r.plot).filter(|&q| nearer(q)).min_by_key(|&q| (steps[q.idx()], q)))?;
    Some((goal, step))
}

/// The steps from `from` to every plot over the plots of `safe` (the last one may be any plot
/// beside one of them): `i32::MAX` where no such way leads.
fn steps_over(g: &Game, safe: &[bool], from: PlotIdx) -> Vec<i32> {
    let mut steps = vec![i32::MAX; safe.len()];
    steps[from.idx()] = 0;
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(q) = queue.pop_front() {
        if q != from && !safe[q.idx()] {
            continue;
        }
        let (x, y) = g.map.xy(q);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(n) = g.plot_xy(x, y, dx, dy).filter(|n| steps[n.idx()] == i32::MAX) {
                    steps[n.idx()] = steps[q.idx()] + 1;
                    queue.push_back(n);
                }
            }
        }
    }
    steps
}

/// Whether the plot is a raid enemy's land as far as team `team` knows; for one it can enter today, as it
/// is (the rules would refuse the move: `raid_wars::step`).
fn shut_goal(g: &Game, team: TeamId, r: &Reached) -> bool {
    if r.turns == 0 {
        return crate::raid_wars::raid_land(g, team, r.plot);
    }
    g.map.plots[r.plot].revealed_owner[team].is_some_and(|o| g.team_in_raid_war(team, g.players[o].team))
}

/// The best goal of [`explore_target`]'s kind among the plots of `reach`: the highest `score` of a
/// plot and its worth (10 a plot it would reveal, 600 a goody hut), `None` for a plot not to consider. Not one on land a raid war closes to it, nor,
/// for a human's automated explorer, one where an enemy stands or can strike (the AI's may stand a
/// danger it matches).
fn explore_goal(g: &Game, v: &View, u: UnitId, reach: &[Reached], score: impl Fn(&Reached, i32) -> Option<i32>) -> Option<PlotIdx> {
    let team = v.team;
    let sight = g.d.defines.unit_visibility_range + g.units[u].extra_visibility_range;
    let shut = g.units[u].group.is_some_and(|grp| crate::raid_wars::kept_off(g, v.p, grp));
    let human = g.players[v.p].human;
    let stands = if human { 0 } else { attack_power(g, u) };
    let mut goals: Vec<(i32, Reached)> = Vec::new();
    for r in reach {
        if r.turns == 0 && r.plot == g.unit_plot(u) {
            continue;
        }
        if v.danger_at(r.plot) > stands || v.is_claimed(r.plot) || shut && shut_goal(g, team, r) {
            continue;
        }
        if human && g.plot_is_visible_enemy_unit_for_unit(r.plot, u) {
            continue;
        }
        let (x, y) = g.map.xy(r.plot);
        // From a plot we know, only what it sees counts: two plots with the same dark plot out of
        // sight two steps off were each other's goal for ever.
        let known = g.map.plots[r.plot].revealed[team];
        let mut unrevealed = 0;
        for dx in -2..=2 {
            for dy in -2..=2 {
                if let Some(q) = g.plot_xy(x, y, dx, dy) {
                    if !g.map.plots[q].revealed[team] && (!known || g.plot_can_see_plot(r.plot, q, team, sight, None)) {
                        unrevealed += 1;
                    }
                }
            }
        }
        let goody = if g.plot_is_revealed_goody(r.plot, Some(team)) { 60 } else { 0 };
        if unrevealed == 0 && goody == 0 {
            continue;
        }
        if let Some(s) = score(r, unrevealed * 10 + goody * 10) {
            goals.push((s, *r));
        }
    }
    // Best score first; ties: the reach order (stable sort).
    goals.sort_by_key(|&(score, _)| std::cmp::Reverse(score));
    let grp = g.units[u].group?;
    let here = g.unit_plot(u);
    // (The best goals lie side by side in the unrevealed land, often all behind one closed border:
    // those around one without a way are not searched for again. Revealed ones are: the plots on our
    // side of that border lie beside them and have a way.)
    let mut refused: Vec<Reached> = Vec::new();
    for (_, r) in goals {
        let (x, y) = g.map.xy(r.plot);
        let near_refused = |q: &Reached| {
            let (qx, qy) = g.map.xy(q.plot);
            q.turns <= r.turns && g.plot_distance(x, y, qx, qy) <= REFUSED_NEAR
        };
        let revealed = g.map.plots[r.plot].revealed[team];
        if !revealed && refused.iter().any(near_refused) {
            continue;
        }
        if r.plot == here || g.group_find_path(grp, here, r.plot, MOVE_IGNORE_DANGER).is_some() {
            return Some(r.plot);
        }
        if !revealed {
            refused.push(r);
        }
    }
    None
}

/// The barbarian land fighters of group `grp` (not animals: those never group), when it is a
/// band (docs/BARBARIANS.md): two or more of them, or a Horseman or the Avatar of Wrath alone
/// (what an Armageddon event let loose), whose death restores a seal: on the duel odds a lone
/// barbarian goes by he throws himself at a city's whole squad.
fn band_units(g: &Game, grp: GroupId) -> Vec<UnitId> {
    let owner = g.groups[grp].owner;
    if !g.player_is_barbarian(owner) {
        return Vec::new();
    }
    let us: Vec<UnitId> = g.groups[grp]
        .units
        .iter()
        .copied()
        .filter(|&o| g.units.contains(o) && g.unit_get_domain_type(o) == DomainType::DOMAIN_LAND && !g.unit_is_animal(o) && g.d.units[g.units[o].unit_type].fights())
        .collect();
    if us.len() >= 2 || us.iter().any(|u| g.doom.slots.iter().any(|s| s.units.contains(u))) {
        us
    } else {
        Vec::new()
    }
}

/// Is `grp` a barbarian band ([`band_units`])?
pub(crate) fn is_band(g: &Game, grp: GroupId) -> bool {
    !band_units(g, grp).is_empty()
}

/// Would the barbarians' units on `here` attack `q`, on the rules' battle forecast of the attack
/// (`forecast::forecast`, [`crate::forecast::FAST_RUNS`] battles: one squad against the squad that
/// defends)? `Some(chance)` when they would: the chance (per mille) they win, the plot falling or
/// the defending line wiped out, whichever is likelier, is `bar` or more; or, on a city's plot,
/// the trade favours them ([`crate::forecast::Est::trade_favours`]): a battle is one round, so a
/// city's five guards are never wiped out in one, but a band that kills more than it loses wears
/// them down, and the city it stands next to is besieged (its guards neither heal nor return).
/// `from` is where the attack comes from, `when` whether it is now or on the next turn (a hunt
/// target). `None`: no attack (the rules refuse the battle, the forecast says no, or the attack
/// is hopeless: our attack power under [`crate::military::HOPELESS_PCT`] of the defenders',
/// and no forecast is played).
fn band_goes(g: &Game, v: &View, here: PlotIdx, q: PlotIdx, from: PlotIdx, when: ffh_core::engagement::ForecastTurn, bar: i32) -> Option<i32> {
    let p = v.p;
    // (A barbarian city's guards, docs/SIEGES.md, never attack: not among the band's attackers.)
    let units: Vec<UnitId> = g.map.plots[here].units.iter().copied().filter(|&o| g.units[o].owner == p && !g.unit_is_city_guard(o) && crate::view::attack_power(g, o) > 0).collect();
    if units.is_empty() {
        return None;
    }
    let ours: i64 = units.iter().map(|&o| attack_power(g, o) as i64).sum();
    let theirs: i64 = crate::combat_sim::visible_defenders(g, v.team, q).iter().map(|&d| crate::view::defense_power(g, d) as i64).sum();
    if ours * 100 < theirs * crate::military::HOPELESS_PCT as i64 {
        return None;
    }
    let f = crate::forecast::forecast(g, Some(&v.forecasts), &units, from, q, &[], crate::forecast::FAST_RUNS, when)?;
    let won = f.falls_permille.max(f.wiped_permille);
    let city = g.map.plots[q].plot_city.is_some();
    (won >= bar || city && crate::forecast::Est::of(&f).trade_favours(units.len() as i32)).then_some(won)
}

/// Is `grp` the barbarians' raiders: an army-role group of land units that fight (not animals,
/// not garrisons)?
fn is_raiders(g: &Game, grp: GroupId) -> bool {
    let Some(h) = g.group_get_head_unit(grp) else { return false };
    g.player_is_barbarian(g.groups[grp].owner)
        && g.units[h].ai_type != Some(UnitAIType::UNITAI_CITY_DEFENSE)
        && role_of(g, h) == Role::Army
        && g.unit_get_domain_type(h) == DomainType::DOMAIN_LAND
        && !g.unit_is_animal(h)
        && g.d.units[g.units[h].unit_type].fights()
}

/// The places `units` fill in a squad (a large unit counts two).
fn places(g: &Game, units: &[UnitId]) -> i32 {
    units.iter().map(|&o| 1 + g.d.units[g.units[o].unit_type].large as i32).sum()
}

/// The muster (docs/BARBARIANS.md, "Barbarian cities"): the barbarians' raiders ([`is_raiders`])
/// on one plot join `grp` while they fit in a squad's places (`ENGAGEMENT_SQUAD_PLACES`), lone
/// units and bands alike; groups too big to share a squad stay apart.
fn muster(g: &mut Game, grp: GroupId, here: PlotIdx) {
    if !is_raiders(g, grp) {
        return;
    }
    let p = g.groups[grp].owner;
    let cap = g.d.defines.engagement_squad_places;
    let mut have = places(g, &g.groups[grp].units);
    let mut others: Vec<GroupId> = g.map.plots[here]
        .units
        .iter()
        .filter(|&&o| g.units[o].owner == p)
        .filter_map(|&o| g.units[o].group)
        .filter(|&o| o != grp && g.groups.contains(o))
        .collect();
    others.sort();
    others.dedup();
    for o in others {
        if !is_raiders(g, o) {
            continue;
        }
        let us = g.groups[o].units.clone();
        let n = places(g, &us);
        // (Only fresh units join: a group whose members have different moves left would keep
        // the turn from ending; and none that cannot move, which would keep the band there.)
        if have + n > cap || !us.iter().all(|&m| g.unit_moves_left(m) == g.unit_max_moves(m) && g.unit_get_immobile_timer(m) == 0 && g.unit_can_join_group(m, here, grp)) {
            continue;
        }
        for m in us {
            g.unit_join_group(m, Some(grp), true);
        }
        have += n;
    }
}

/// Does the barbarians' raider group `grp` wait in their city on `here` for more raiders: fewer
/// units than the turn's band size, with room left in its squad?
pub(crate) fn musters_in_city(g: &Game, grp: GroupId, here: PlotIdx) -> bool {
    let p = g.groups[grp].owner;
    if !is_raiders(g, grp) || !g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) {
        return false;
    }
    let units = &g.groups[grp].units;
    (units.len() as i32) < g.barbarian_band_size() && places(g, units) < g.d.defines.engagement_squad_places
}

pub(crate) fn barbarian(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    // Guards stay with the Godslayer they stand on (the Armageddon card The Blade Returns and its
    // four Greater Werewolves, docs/CARDS.md; `casting::leaves_lying`). Any other item is picked up
    // at the end of a turn on its plot or left: some no barbarian there can take.
    let here = g.unit_plot(u);
    let owner = g.units[u].owner;
    let guarded = g.d.ty::<UnitType>("EQUIPMENT_GODSLAYER");
    if guarded.is_some() && g.map.plots[here].units.iter().any(|&o| o != u && g.units[o].owner == owner && guarded == Some(g.units[o].unit_type)) {
        hold(g, grp);
        return;
    }
    // Raiders on one plot muster into one band, within a squad's places; in a barbarian city a
    // band short of the turn's size waits there for more (it defends the city if attacked).
    muster(g, grp, here);
    if !alive(g, grp) {
        return;
    }
    if musters_in_city(g, grp, here) {
        skip(g, grp);
        return;
    }
    // Barbarians and animals are aggressive: attack anything they can beat.
    if attack_adjacent(g, v, grp, u, 500, "aggressive") {
        return;
    }
    if !alive(g, grp) || !g.units.contains(u) {
        return;
    }
    let reach = v.flood.run(g, u, 4, true);
    let target = if is_band(g, grp) { band_hunt_target(g, v, u, &reach) } else { best_hunt_target(g, v, u, &reach) };
    // (Without a way to it, it wanders.)
    if let Some(r) = target.filter(|r| crate::naval::has_way(g, grp, r.plot)) {
        move_to(g, grp, r.plot, 0);
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return;
    }
    // Wander: a deterministic pseudo-random reachable plot.
    let n = reach.len();
    if n > 1 {
        // In u64 (what `usize` is on 64-bit hosts): the same pick on wasm32 (the static site's
        // engine, docs/WEB.md), where a `usize` product wraps at 2^32 and the games diverged.
        let k = ((u.0 as u64).wrapping_mul(2654435761).wrapping_add((g.game_turn() as u64).wrapping_mul(40503)) % n as u64) as usize;
        let target = reach[k].plot;
        move_to(g, grp, target, 0);
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return;
    }
    skip(g, grp);
}

// ----------------------------------------------------------------------------
// Great people, missionaries, casters
// ----------------------------------------------------------------------------

fn great_person(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let p = v.p;
    // A lifeboat of our own (docs/ARMAGEDDON_ENDING.md): the next stage of the Altar of the
    // Luonnotar comes before the card a Great Prophet holds, which would use it up.
    let altars = crate::victory::altar_work(g, p, u).into_iter().map(|(c, b)| (g.city_plot(c), (c, b))).collect(); // victory-pursuit
    if let Some((_, (c, b), flags)) = first_with_a_way(g, grp, altars) {
        crate::trace!(g, p, "great person goes to {} for the Altar ({})", g.cities[c].name, g.d.buildings[b].base.type_);
        if great_person_goes(g, grp, u, c, flags, MissionType::MISSION_CONSTRUCT, b.i()) {
            return;
        }
    }
    // The deck (docs/DECKS.md): discover the card it holds, or keep it (in the capital) while
    // its needs are near.
    let card_plan = crate::ext::great_person(g, u);
    if card_plan == crate::ext::GreatPerson::Used {
        return;
    }
    if crate::victory::great_work(g, v, grp, u) { return; } // victory-pursuit
    if great_person_build(g, v, grp, u) {
        return;
    }
    if academy(g, v, grp, u) {
        return;
    }
    let here = g.unit_plot(u);
    let capital = g.player_get_capital_city(p).map(|c| g.city_plot(c)).filter(|&cp| cp != here);
    if let Some(cp) = capital.filter(|&cp| g.group_find_path(grp, here, cp, MOVE_SAFE_TERRITORY).is_some()) {
        move_to(g, grp, cp, MOVE_SAFE_TERRITORY);
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return;
    }
    if card_plan == crate::ext::GreatPerson::Wait {
        hold(g, grp);
        return;
    }
    // In the capital, or where he stands when he cannot walk there now (another landmass, a
    // neighbour's land or danger on the way): lightbulb a tech, which gives the same anywhere, else
    // settle as a super specialist, else start a golden age.
    if can_start(g, grp, MissionType::MISSION_DISCOVER, -1, -1) {
        push(g, grp, MissionType::MISSION_DISCOVER, -1, -1, 0, false);
        return;
    }
    // (He settles for good: not in a lesser city because of a passing danger.)
    let settles = capital.map_or(true, |cp| g.group_find_path(grp, here, cp, MOVE_SAFE_TERRITORY | MOVE_IGNORE_DANGER).is_none());
    let ut = g.units[u].unit_type;
    let specs: Vec<SpecialistType> = g.d.units[ut].great_peoples.iter_enumerated().filter(|(_, &b)| b && settles).map(|(s, _)| s).collect();
    for s in specs {
        if can_start(g, grp, MissionType::MISSION_JOIN, s.i(), -1) {
            push(g, grp, MissionType::MISSION_JOIN, s.i(), -1, 0, false);
            return;
        }
    }
    if can_start(g, grp, MissionType::MISSION_GOLDEN_AGE, -1, -1) {
        push(g, grp, MissionType::MISSION_GOLDEN_AGE, -1, -1, 0, false);
        return;
    }
    hold(g, grp);
}

/// A great person's own work where it is worth more than a lightbulb (about one tech): a
/// prophet builds the shrine of a holy city of ours (a gold a turn for every city in the world
/// with the religion, culture, a free mana; the AI used to lightbulb every prophet, and no AI
/// ever built a shrine), an engineer rushes a wonder one of our cities is building when at
/// least two thirds of the rush go into it. Shrines first, then the nearest city, of those it has a
/// way to.
fn great_person_build(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let d = g.d;
    let p = v.p;
    let info = &d.units[g.units[u].unit_type];
    let shrines: Vec<BuildingType> = d.buildings.keys().filter(|&b| info.buildings[b] && d.buildings[b].holy_city.is_some() && d.buildings[b].global_religion_commerce.is_some()).collect();
    if shrines.is_empty() && info.base_hurry <= 0 {
        return false;
    }
    let here = g.unit_plot(u);
    let reach = v.flood.run(g, u, 20, false);
    // Shrines first, then the fewest turns away (then the lowest city id): city, mission, data.
    let mut found: Vec<((bool, i32, std::cmp::Reverse<CityId>), PlotIdx, (CityId, MissionType, i32))> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        let Some(turns) = (if cp == here { Some(0) } else { reach.iter().find(|r| r.plot == cp).map(|r| r.turns) }) else { continue };
        let mut job = shrines.iter().find(|&&b| g.unit_can_construct(u, cp, Some(b), false)).map(|&b| (true, MissionType::MISSION_CONSTRUCT, b.i()));
        if job.is_none() && info.base_hurry > 0 {
            let wonder = g.city_production_building(c).and_then(|b| d.buildings[b].building_class_type).is_some_and(|bc| ffh_core::utils::is_limited_wonder_class(d, bc));
            let rush = g.unit_get_max_hurry_production(u, c);
            if wonder && rush > 0 && g.city_production_left(c) * 3 >= rush * 2 && g.unit_can_hurry(u, cp, false) {
                job = Some((false, MissionType::MISSION_HURRY, -1));
            }
        }
        let Some((shrine, mission, data)) = job else { continue };
        found.push(((shrine, -turns, std::cmp::Reverse(c)), cp, (c, mission, data)));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let Some((_, (c, mission, data), flags)) = first_with_a_way(g, grp, found.into_iter().map(|(_, cp, job)| (cp, job)).collect()) else { return false };
    crate::trace!(g, p, "great person {} goes to {} for {:?}", info.base.type_, g.cities[c].name, mission);
    great_person_goes(g, grp, u, c, flags, mission, data)
}

/// The most turns an Academy's research counts for at Normal speed (as a lightbulb's, more on a
/// slower one): research later is worth less, and a city may be lost.
const ACADEMY_TURNS: i32 = 100;

/// A building with a research percentage that only a great person puts up (the Great Sage's Academy,
/// `force_buildings`), in the city of ours where it pays most: when the research it adds there at
/// today's rate, over the turns left ([`ACADEMY_TURNS`] at most), is more than his lightbulb gives. Not
/// in a city in peril.
fn academy(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let d = g.d;
    let p = v.p;
    let info = &d.units[g.units[u].unit_type];
    let research = CommerceType::COMMERCE_RESEARCH;
    let percent = |b: BuildingType| d.buildings[b].commerce_modifier[research.idx()];
    let schools: Vec<BuildingType> = d.buildings.keys().filter(|&b| info.force_buildings[b] && percent(b) > 0).collect();
    if schools.is_empty() {
        return false;
    }
    let left = if g.max_turns() > 0 { g.max_turns() - g.elapsed_game_turns } else { i32::MAX };
    let turns = left.min(ACADEMY_TURNS * d.game_speeds[g.game_speed_type()].unit_discover_percent / 100);
    let lightbulb = g.unit_get_discover_research(u, g.unit_get_discovery_tech(u));
    let here = g.unit_plot(u);
    let reach = v.flood.run(g, u, 20, false);
    let mut found: Vec<((i32, std::cmp::Reverse<CityId>), PlotIdx, (CityId, BuildingType))> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        if v.peril.iter().any(|&(q, _)| q == cp) {
            continue;
        }
        let Some(walk) = (if cp == here { Some(0) } else { reach.iter().find(|r| r.plot == cp).map(|r| r.turns) }) else { continue };
        for &b in &schools {
            let gain = i64::from(g.city_base_commerce_rate_times100(c, research)) * i64::from(percent(b)) * i64::from((turns - walk).max(0)) / 10_000;
            if gain > i64::from(lightbulb) && g.unit_can_construct(u, cp, Some(b), false) {
                found.push(((gain.min(i64::from(i32::MAX)) as i32, std::cmp::Reverse(c)), cp, (c, b)));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let gain = found.first().map_or(0, |f| f.0 .0);
    let Some((_, (c, b), flags)) = first_with_a_way(g, grp, found.into_iter().map(|(_, cp, job)| (cp, job)).collect()) else { return false };
    crate::trace!(g, p, "great person {} goes to {} for {} ({} research, a lightbulb {})", info.base.type_, g.cities[c].name, d.buildings[b].base.type_, gain, lightbulb);
    great_person_goes(g, grp, u, c, flags, MissionType::MISSION_CONSTRUCT, b.i())
}

/// Whether a unit type is a wagon of materials (Supplies): it does nothing but put up one of its
/// buildings in a city and is used up. (Equipment and animals with buildings are not: they have
/// other uses.)
pub(crate) fn is_supplies(info: &UnitInfo) -> bool {
    info.default_unit_ai_type == Some(UnitAIType::UNITAI_RESERVE) && !info.fights() && info.buildings.iter().any(|&b| b)
}

/// The animal buildings (the Tiger, Lion and Gorilla Cages and the Wolf Pen beside a Carnival, the
/// Dancing Bear anywhere): at peace, with no war in preparation, an animal of ours standing in a
/// city whose garrison can spare it becomes one that gives happiness or culture, one a city and
/// turn, the least experienced first. Before the turn's last spells: a unit that has cast builds
/// nothing. (The Spider Pen gives neither: a Giant Spider stays.)
pub(crate) fn cage_beasts(g: &mut Game, v: &View) {
    let d = g.d;
    let p = v.p;
    if crate::production::civ_enemies_at_war(g, p) || crate::diplomacy::preparing_target(g, v.team).is_some() {
        return;
    }
    let pays = |b: BuildingType| d.buildings[b].happiness > 0 || d.buildings[b].obsolete_safe_commerce_change[CommerceType::COMMERCE_CULTURE.idx()] > 0;
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || g.cities[c].owner != p {
            continue;
        }
        let plot = g.city_plot(c);
        let mut pick: Option<((i32, i32, UnitId), UnitId, BuildingType)> = None;
        for &u in &g.map.plots[plot].units {
            let unit = &g.units[u];
            let info = &d.units[unit.unit_type];
            if unit.owner != p || !info.animal || g.unit_is_cargo(u) {
                continue;
            }
            let Some(b) = d.buildings.keys().find(|&b| info.buildings[b] && pays(b) && g.unit_can_construct(u, plot, Some(b), false)) else { continue };
            let key = (unit.level, unit.experience, u);
            if pick.map_or(true, |(k, ..)| key < k) {
                pick = Some((key, u, b));
            }
        }
        let Some((_, u, b)) = pick else { continue };
        let defenders = g.map.plots[plot].units.iter().filter(|&&o| g.units[o].owner == p && g.unit_can_defend(o, Some(plot))).count() as i32;
        if defenders <= garrison_quota(g, v, c) {
            continue;
        }
        crate::trace!(g, p, "{}: {} becomes {}", g.cities[c].name, d.units[g.units[u].unit_type].base.type_, d.buildings[b].base.type_);
        g.unit_construct(u, Some(b));
    }
}

/// Supplies: the building with the most hammers it can put up in a city of ours within 20 turns, in
/// the nearest such city (then the lowest city id), of those they have a way to. False when there is
/// none.
fn supplies(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let d = g.d;
    let p = v.p;
    let info = &d.units[g.units[u].unit_type];
    if v.barbarian || !is_supplies(info) {
        return false;
    }
    let here = g.unit_plot(u);
    let reach = v.flood.run(g, u, 20, false);
    // One entry a city, its costliest building: `first_with_a_way` asks for a few only.
    let mut found: Vec<((i32, i32, std::cmp::Reverse<CityId>), PlotIdx, (CityId, BuildingType))> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        let Some(turns) = (if cp == here { Some(0) } else { reach.iter().find(|r| r.plot == cp).map(|r| r.turns) }) else { continue };
        let buildings = d.buildings.keys().filter(|&b| info.buildings[b] && g.unit_can_construct(u, cp, Some(b), false));
        let Some(b) = buildings.max_by_key(|&b| (d.buildings[b].production_cost, std::cmp::Reverse(b))) else { continue };
        found.push(((d.buildings[b].production_cost, -turns, std::cmp::Reverse(c)), cp, (c, b)));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let Some((_, (c, b), flags)) = first_with_a_way(g, grp, found.into_iter().map(|(_, cp, job)| (cp, job)).collect()) else { return false };
    crate::trace!(g, p, "{} go to {} for {}", info.base.type_, g.cities[c].name, d.buildings[b].base.type_);
    great_person_goes(g, grp, u, c, flags, MissionType::MISSION_CONSTRUCT, b.i())
}

/// Unit `u` (a great person, Supplies) does `mission` in city `c` of ours: now when it stands there,
/// else on arriving, by the way `flags` name ([`first_with_a_way`]). False when the rules find no path
/// there now, for a danger on the way (its orders cleared).
fn great_person_goes(g: &mut Game, grp: GroupId, u: UnitId, c: CityId, flags: i32, mission: MissionType, data: i32) -> bool {
    let here = g.unit_plot(u);
    let target = g.city_plot(c);
    if target == here {
        push(g, grp, mission, data, -1, 0, false);
    } else {
        move_to(g, grp, target, flags);
        if !alive(g, grp) {
            return true;
        }
        if g.unit_plot(u) == here && g.group_ready_to_move(grp, false) {
            // The rules found no path: do the usual instead.
            g.group_clear_mission_queue(grp);
            return false;
        }
        push(g, grp, mission, data, -1, 0, true);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
    true
}

/// The religion player `p` spreads abroad: its state religion, once the
/// religion's holy city is ours and has its shrine (a gold a turn for every city in the world with
/// the religion; MNAI's missionary strategy also wants the holy city).
pub(crate) fn abroad_religion(g: &Game, p: PlayerId) -> Option<ReligionType> {
    let r = g.player_get_state_religion(p)?;
    g.team_has_shrine(g.players[p].team, Some(r)).then_some(r)
}

/// A foreign city our missionaries may visit: a civ at peace with us whose borders are open to
/// us, whose rules let our religion in and whose cities keep it (the Infernals' drop the Order).
pub(crate) fn abroad_city(g: &Game, p: PlayerId, c: CityId, r: ReligionType) -> bool {
    let owner = g.cities[c].owner;
    let (team, ot) = (g.players[p].team, g.players[owner].team);
    if ot == team || g.player_is_barbarian(owner) || g.cities[c].has_religion[r] || g.at_war(team, ot) || !g.team_is_open_borders(team, ot) {
        return false;
    }
    if g.player_cities_drop_religion(owner, r) {
        return false;
    }
    !g.player_is_no_non_state_religion_spread(owner) || g.player_get_state_religion(owner) == Some(r)
}

/// The turns a missionary travels at most to a city of ours: one is trained for any on the landmass
/// within 15 plots (`production::cities_to_convert`), most of a move a turn over rough ground.
const MISSIONARY_TURNS: i32 = 25;

/// The spreads player `p`'s missionaries have orders for: the group, the plot its moves before the
/// spread end on, and the religion. One on his way for some turns is not asked again, so without these
/// a second one would walk to the same city for the same religion (as `workers::jobs` for the workers).
fn spreads(g: &Game, p: PlayerId) -> Vec<(GroupId, PlotIdx, ReligionType)> {
    let mut out = Vec::new();
    for &grp in &g.players[p].groups {
        let Some(mut at) = g.group_plot(grp).filter(|_| !g.groups[grp].mission_queue.is_empty()) else { continue };
        for m in &g.groups[grp].mission_queue {
            match m.mission_type {
                MissionType::MISSION_MOVE_TO => at = g.map.plot_xy(m.data1, m.data2).unwrap_or(at),
                MissionType::MISSION_SPREAD => {
                    if let Some(r) = usize::try_from(m.data1).ok().filter(|&i| i < g.d.religions.len()) {
                        out.push((grp, at, ReligionType::from_usize(r)));
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    out
}

pub(crate) fn missionary(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let p = v.p;
    let ut = g.units[u].unit_type;
    let religions: Vec<ReligionType> = g.d.units[ut].religion_spreads.iter_enumerated().filter(|(_, &n)| n > 0).map(|(r, _)| r).collect();
    let abroad = abroad_religion(g, p).filter(|r| religions.contains(r));
    let reach = v.flood.run(g, u, MISSIONARY_TURNS, false);
    // (Another missionary of ours takes that religion there.)
    let spreads = spreads(g, p);
    let sent = |cp: PlotIdx, rel: ReligionType| spreads.iter().any(|&(o, q, r)| o != grp && q == cp && r == rel);
    // Our own cities first (score 1000+), then foreign cities without a religion (an almost sure
    // spread: the chance rises with every religion a city lacks), then the rest.
    // Of each the best that he has a way to.
    let best_of = |g: &Game, mut found: Vec<(i32, PlotIdx, ReligionType)>| {
        found.sort_by_key(|&(score, _, _)| std::cmp::Reverse(score));
        first_with_a_way(g, grp, found.into_iter().map(|(_, q, rel)| (q, rel)).collect())
    };
    let mut found: Vec<(i32, PlotIdx, ReligionType)> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        let Some(&rel) = religions.iter().find(|&&rel| !g.cities[c].has_religion[rel] && !sent(cp, rel)) else { continue };
        let Some(r) = reach.iter().find(|r| r.plot == cp) else { continue };
        // (An outpost only where no city is left: none is trained for it, `production::cities_to_convert`.)
        let base = if g.cities[c].outpost { 500 } else { 1000 };
        found.push((base + g.cities[c].population * 10 - r.turns * 5, cp, rel));
    }
    let mut best = best_of(g, found).map(|(q, rel, flags)| (q, rel, flags, false));
    if let Some(rel) = abroad.filter(|_| best.is_none()) {
        let mut found: Vec<(i32, PlotIdx, ReligionType)> = Vec::new();
        for q in g.civ_player_ids() {
            if q == p || !g.players[q].alive {
                continue;
            }
            for &c in &g.players[q].cities {
                let cp = g.city_plot(c);
                if sent(cp, rel) || !abroad_city(g, p, c, rel) || !g.unit_can_spread(u, cp, Some(rel), false) {
                    continue;
                }
                let Some(r) = reach.iter().find(|r| r.plot == cp && r.turns <= 15) else { continue };
                let none = g.city_religion_count(c) == 0;
                let score = if none { 500 } else { 0 } + g.cities[c].population * 10 - r.turns * 5;
                found.push((score, cp, rel));
            }
        }
        best = best_of(g, found).map(|(q, rel, _)| (q, rel, MOVE_NO_ENEMY_TERRITORY, true));
    }
    let Some((plot, rel, flags, foreign)) = best else {
        hold(g, grp);
        return;
    };
    if foreign {
        crate::trace!(g, p, "missionary abroad to {:?} ({})", g.map.xy(plot), g.d.religions[rel].base.type_);
        g.tel_decision(p, "missionary", "abroad", if g.map.plots[plot].plot_city.is_some_and(|c| g.city_religion_count(c) == 0) { "no_religion" } else { "other_religion" }, 0, String::new);
    }
    v.claimed.push(plot);
    if plot != g.unit_plot(u) {
        move_to(g, grp, plot, flags);
        if !alive(g, grp) {
            return;
        }
        push(g, grp, MissionType::MISSION_SPREAD, rel.i(), -1, 0, true);
    } else {
        push(g, grp, MissionType::MISSION_SPREAD, rel.i(), -1, 0, false);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
}

/// Casters stay where the fighting is (spells are cast at the end of the turn, see
/// `casting.rs`): with the army when at war, else in the most threatened city. A player casting
/// by `magic.rs` sends them where it says (`magic::caster_target`): with the stacks of an
/// operation under way, to the units its blessings are for, to the cities its city spells are for.
fn caster(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let p = v.p;
    let here = g.unit_plot(u);
    // Inquisitions (Theocracy).
    if crate::one_faith::inquisitor(g, v, grp, u) {
        return;
    }
    // Caster roles (casters.rs).
    if crate::casters::play(g, v, grp, u) {
        return;
    }
    // Overseas with no city of ours and nothing to fight there.
    if crate::stranded::go_home(g, v, grp, u) {
        return;
    }
    if crate::magic::enabled(g, p) {
        crate::campaign::plan(g, v);
        let target = crate::magic::caster_target(g, v, u);
        if let Some((q, why)) = target {
            crate::trace!(g, p, "caster {} at {:?} -> {:?} ({})", g.d.units[g.units[u].unit_type].base.type_, g.map.xy(here), g.map.xy(q), why);
            // A caster on its way to an operation joins a stack of it where it stands, before or
            // after its step, and marches with it from then on.
            let to_stack = matches!(why, "strike" | "rally");
            let join = |g: &mut Game, v: &View, grp: GroupId| {
                let Some(stack) = crate::magic::stack_to_join(g, v, u) else { return false };
                crate::trace!(g, p, "caster {} at {:?} joins stack {:?} ({} units)", g.d.units[g.units[u].unit_type].base.type_, g.map.xy(g.unit_plot(u)), stack, g.groups[stack].units.len());
                crate::magic::join_stack(g, grp, stack)
            };
            if to_stack && join(g, v, grp) {
                return;
            }
            // A school caster crosses dangerous ground only beside our units (magic.rs, "The
            // caster school"); with nowhere safe to step, it goes to study.
            if let Some(s) = crate::magic::safe_step(g, v, u, q) {
                if s != here {
                    move_to(g, grp, s, 0);
                }
                if to_stack && alive(g, grp) && g.units.contains(u) && join(g, v, grp) {
                    return;
                }
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    skip(g, grp);
                }
                return;
            }
        }
        if target.is_some() || crate::magic::apprentice(g, u) {
            if let Some(c) = crate::magic::study_city(g, v, u) {
                crate::trace!(g, p, "caster {} at {:?} -> {:?} (study)", g.d.units[g.units[u].unit_type].base.type_, g.map.xy(here), g.map.xy(c));
                match crate::magic::safe_step(g, v, u, c) {
                    Some(s) if s != here => move_to(g, grp, s, 0),
                    Some(_) => {}
                    None => to_city(g, grp, here, c),
                }
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    skip(g, grp);
                }
                return;
            }
        }
    } else if let Some(target) = crate::military::war_target(g, v) {
        let tp = g.city_plot(target);
        let (tx, ty) = g.map.xy(tp);
        let next_to_ours = |r: &Reached| {
            let (rx, ry) = g.map.xy(r.plot);
            g.plot_distance(rx, ry, tx, ty) == 1 && g.map.plots[r.plot].units.iter().any(|&o| g.units[o].owner == p && attack_power(g, o) > 0)
        };
        let reach = v.flood.run_nearest(g, u, 15, false, |r| next_to_ours(&r));
        let mut beside: Vec<(i32, PlotIdx)> = reach.iter().filter(|r| next_to_ours(r)).map(|r| (r.turns, r.plot)).collect();
        beside.sort();
        if let Some(plot) = beside.into_iter().map(|(_, q)| q).find(|&q| crate::naval::has_way(g, grp, q)) {
            if plot != here {
                move_to(g, grp, plot, 0);
            }
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
            return;
        }
    }
    // The city to watch (`casters::watch_city`), else (the barbarians, and with none of ours in
    // reach) the most threatened city it has a way to, danger aside.
    let watch = if v.barbarian { None } else { crate::casters::watch_city(g, v, grp, u) };
    let worst = watch.or_else(|| {
        let mut cities = g.players[p].cities.clone();
        cities.sort_by_key(|&c| (std::cmp::Reverse(v.danger_at(g.city_plot(c))), c));
        cities.into_iter().take(REFUSED_GOALS).find(|&c| {
            let q = g.city_plot(c);
            q == here || g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some()
        })
    });
    match worst {
        Some(c) if g.city_plot(c) != here => {
            crate::trace!(g, p, "caster {} at {:?} -> {:?} (watch a city)", g.d.units[g.units[u].unit_type].base.type_, g.map.xy(here), g.map.xy(g.city_plot(c)));
            // A school caster gets there from one sheltered plot to the next (a Mage an operation
            // left at the front walked home across open ground).
            let step = if crate::magic::enabled(g, p) { crate::magic::safe_step(g, v, u, g.city_plot(c)) } else { None };
            match step {
                Some(s) if s != here => move_to(g, grp, s, 0),
                Some(_) => {}
                None => to_city(g, grp, here, g.city_plot(c)),
            }
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
        }
        Some(_) => skip(g, grp),
        // None of them: the nearest it can come to, or home in boats.
        None => {
            walk_to_a_city(g, grp, here);
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
        }
    }
}

/// The caster of group `grp` at `here`, with nowhere sheltered to step, heads for our city on `q` by
/// [`route_flags`]'s way, or for the nearest city it has a way to.
fn to_city(g: &mut Game, grp: GroupId, here: PlotIdx, q: PlotIdx) {
    match route_flags(g, grp, q) {
        Some(flags) => move_to(g, grp, q, flags),
        None => {
            walk_to_a_city(g, grp, here);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    #[test]
    fn heroes_that_cannot_attack_move_as_casters() {
        let d = ffh_data::global();
        let mut g = one_landmass_game(15);
        let us = PlayerId(0);
        let mut hero = |name: &str| g.player_init_unit(us, d.t::<UnitType>(name), 4, 5, Some(UnitAIType::UNITAI_HERO), None);
        let (loki, corlindale, donal) = (hero("UNIT_LOKI"), hero("UNIT_CORLINDALE"), hero("UNIT_DONAL"));
        assert_eq!(role_of(&g, loki), Role::Caster, "Loki defends only");
        assert_eq!(role_of(&g, corlindale), Role::Caster, "Corlindale has no strength");
        assert_eq!(role_of(&g, donal), Role::Army, "Donal fights");
    }

    /// A defender without a post goes to a city that needs one and that it has a way to, past a nearer
    /// one behind mountains we have not seen.
    #[test]
    fn a_defender_goes_to_a_city_it_has_a_way_to() {
        let p = PlayerId(0);
        for wall in [false, true] {
            let mut g = one_landmass_game(15);
            g.player_init_city(p, 11, 5, true, true);
            g.player_init_city(p, 3, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            g.players[p].turn_active = true;
            let u = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_ARCHER"), 8, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            if wall {
                crate::testkit::hidden_peaks(&mut g, p, 9);
            }
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, p);
            garrison_unit(&mut g, &mut v, grp, u);
            assert_eq!(g.units[u].x, if wall { 7 } else { 9 }, "mountains: {wall}");
        }
    }

    /// A spare defender attacks a weak enemy next to its city; one of an ordered garrison stays in.
    #[test]
    fn an_ordered_garrison_makes_no_sortie() {
        let (p, them) = (PlayerId(0), PlayerId(1));
        for ordered in [0, 1] {
            let mut g = one_landmass_game(15);
            // (Not the capital, which keeps soldiers in a war: `grand_plan::least_garrison`.)
            g.player_init_city(p, 2, 8, true, true);
            let c = g.player_init_city(p, 5, 5, true, true);
            g.player_init_city(them, 12, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            let (team, other) = (g.players[p].team, g.players[them].team);
            g.team_meet(team, other, false);
            g.team_declare_war(team, other, false, None);
            let u = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_CHAMPION"), 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            let enemy = g.player_init_unit(them, g.d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.units[enemy].damage = 60;
            g.players[p].turn_active = true;
            if ordered > 0 {
                g.players[p].grand_plan.order.garrison = vec![(c, ordered)];
            }
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, p);
            v.garrison.insert(c, 9); // others hold it
            garrison_unit(&mut g, &mut v, grp, u);
            let attacked = !g.units.contains(enemy) || g.units[enemy].damage != 60;
            assert_eq!(attacked, ordered == 0);
        }
    }

    /// No missionary goes to a city whose civilization drops its religion at the next turn.
    #[test]
    fn a_city_that_drops_our_religion_is_not_visited() {
        let d = ffh_data::global();
        let (us, them) = (PlayerId(0), PlayerId(1));
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let c = g.player_init_city(them, 11, 5, true, true);
        let (a, b) = (g.players[us].team, g.players[them].team);
        assert!(!g.at_war(a, b));
        g.teams[a].open_borders[b] = true;
        g.teams[b].open_borders[a] = true;
        let (order, veil) = (d.t::<ReligionType>("RELIGION_THE_ORDER"), d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
        for (civ, takes_order, takes_veil) in [
            ("CIVILIZATION_ELOHIM", true, true),
            ("CIVILIZATION_INFERNAL", false, true),
            ("CIVILIZATION_MERCURIANS", true, false),
            ("CIVILIZATION_SCORCHED_HOST", false, false),
        ] {
            g.setup.players[them.idx()].civ = Some(d.t::<CivilizationType>(civ));
            assert_eq!((abroad_city(&g, us, c, order), abroad_city(&g, us, c, veil)), (takes_order, takes_veil), "{civ}");
        }
    }

    /// The Bannor with a city in the west, a Scout at (`x`, 5), and the land from column `dark` on
    /// unrevealed.
    fn scout_game(x: i32, dark: i32) -> (Game, UnitId) {
        let us = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        g.player_init_city(us, 3, 5, true, true);
        let scout = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_SCOUT"), x, 5, Some(UnitAIType::UNITAI_EXPLORE), None);
        let team = g.players[us].team;
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.map.xy(q).0 >= dark && !g.plot_is_water(q) {
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
        g.players[us].turn_active = true;
        (g, scout)
    }

    /// A Scout behind a mountain range with one gap at its southern end goes round it, though the way
    /// first leads away from the unknown land; it does not end its turn where an enemy can strike.
    #[test]
    fn an_explorer_goes_round_a_mountain_range() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        for enemy in [false, true] {
            let (mut g, scout) = scout_game(9, 14);
            for y in 3..=7 {
                let q = g.map.plot_xy(10, y).unwrap();
                g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
            }
            if enemy {
                g.team_declare_war(g.players[us].team, g.players[them].team, true, None);
                g.player_init_unit(them, g.d.t::<UnitType>("UNIT_AXEMAN"), 8, 8, Some(UnitAIType::UNITAI_ATTACK), None);
                // (Seen by a Warrior of ours.)
                g.player_init_unit(us, g.d.t::<UnitType>("UNIT_WARRIOR"), 7, 8, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
                assert!(View::new(&g, us).danger_at(g.map.plot_xy(9, 7).unwrap()) > 0, "the way's end today is in its reach");
            }
            for turn in 0..3 {
                let grp = g.units[scout].group.unwrap();
                g.group_clear_mission_queue(grp);
                g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
                g.units[scout].moves = 0;
                let mut v = View::new(&g, us);
                assert!(enemy || g.units[scout].y >= 7 || explore_target(&g, &mut v, scout).is_some_and(|q| g.map.xy(q).0 > 10), "turn {turn}: the goal is behind the range");
                explore(&mut g, &mut v, grp, scout);
                if enemy {
                    assert_eq!(v.danger_at(g.unit_plot(scout)), 0, "turn {turn}");
                }
            }
            assert!(enemy || g.units[scout].y >= 7 || g.units[scout].x >= 10, "still at ({}, {})", g.units[scout].x, g.units[scout].y);
        }
    }

    /// Enemies that do not leave (as a barbarian city's) close the way to the best goal: the Scout goes
    /// to the one it has a safe way to, turn after turn, and neither stands still nor turns back.
    #[test]
    fn an_explorer_kept_from_one_goal_goes_to_another() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (mut g, scout) = scout_game(9, 15);
        let team = g.players[us].team;
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.map.xy(q).0 <= 2 && !g.plot_is_water(q) {
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
        g.team_declare_war(team, g.players[them].team, true, None);
        for y in [4, 7] {
            g.player_init_unit(them, g.d.t::<UnitType>("UNIT_AXEMAN"), 12, y, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        // (Seen by a Warrior of ours.)
        g.player_init_unit(us, g.d.t::<UnitType>("UNIT_WARRIOR"), 11, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let v = View::new(&g, us);
        assert!((3..=8).all(|y| v.danger_at(g.map.plot_xy(12, y).unwrap()) > 0), "no way past them");
        let best = explore_target(&g, &mut View::new(&g, us), scout).unwrap();
        assert!(g.map.xy(best).0 > 12, "the best goal lies behind them");
        let mut last = g.units[scout].x;
        for turn in 0..3 {
            let grp = g.units[scout].group.unwrap();
            g.group_clear_mission_queue(grp);
            g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
            g.units[scout].moves = 0;
            let mut v = View::new(&g, us);
            explore(&mut g, &mut v, grp, scout);
            let x = g.units[scout].x;
            assert!(x < last || x <= 4, "turn {turn}: from {last} to {x}");
            assert_eq!(v.danger_at(g.unit_plot(scout)), 0, "turn {turn}");
            last = x;
        }
    }

    /// Unknown land that an explorer would not see from any plot it can safely stand on is no goal: it
    /// stepped to and fro between two plots two steps away from it.
    #[test]
    fn land_out_of_sight_is_no_goal() {
        let us = PlayerId(0);
        let (mut g, scout) = scout_game(9, i32::MAX);
        let team = g.players[us].team;
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            g.plot_set_revealed(q, team, true, false, None, false);
        }
        assert_eq!(explore_target(&g, &mut View::new(&g, us), scout), None, "all known");
        let dark = g.map.plot_xy(12, 5).unwrap();
        g.plot_set_revealed(dark, team, false, false, None, false);
        assert!(explore_target(&g, &mut View::new(&g, us), scout).is_some(), "the dark plot");
        // Peaks round it, which nobody sees over: no goal is left on this side of them.
        for (x, y) in (11..=13).flat_map(|x| (4..=6).map(move |y| (x, y))) {
            let q = g.map.plot_xy(x, y).unwrap();
            if q != dark {
                g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
            }
        }
        assert_eq!(explore_target(&g, &mut View::new(&g, us), scout), None);
    }

    /// Two corridors joined at both ends, unknown land at both, an enemy in the southern one: the way the
    /// Scout can take to the land behind it first leads away from it. It does not go to and fro
    /// between the two.
    #[test]
    fn an_explorer_does_not_go_to_and_fro() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        for x in 6..=9 {
            let (mut g, scout) = scout_game(x, 15);
            let team = g.players[us].team;
            g.unit_set_xy(scout, x, 7, true);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                if g.map.xy(q).0 <= 2 && !g.plot_is_water(q) {
                    g.plot_set_revealed(q, team, false, false, None, false);
                }
            }
            for col in 5..=13 {
                g.plot_set_plot_type(g.map.plot_xy(col, 5).unwrap(), PlotType::PLOT_PEAK, false);
            }
            g.team_declare_war(team, g.players[them].team, true, None);
            g.player_init_unit(them, g.d.t::<UnitType>("UNIT_AXEMAN"), 12, 8, Some(UnitAIType::UNITAI_ATTACK), None);
            let mut at = vec![g.unit_plot(scout)];
            for turn in 0..10 {
                let grp = g.units[scout].group.unwrap();
                g.group_clear_mission_queue(grp);
                g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
                g.units[scout].moves = 0;
                let mut v = View::new(&g, us);
                if safe_goal(&g, &mut v, scout).is_none() {
                    break;
                }
                explore(&mut g, &mut v, grp, scout);
                at.push(g.unit_plot(scout));
                assert_eq!(v.danger_at(g.unit_plot(scout)), 0, "turn {turn}");
                let n = at.len();
                assert_ne!(at[n - 1], at[n - 2], "turn {turn}: stands still");
                assert!(n < 5 || at[n - 1] != at[n - 3] || at[n - 1] != at[n - 5], "turn {turn}: to and fro {:?}", at.iter().map(|&q| g.map.xy(q)).collect::<Vec<_>>());
            }
            assert!(at.len() > 2, "it had somewhere to go");
        }
    }

    /// An explorer's goal is one it has a way to: not the unknown land behind closed borders, of which
    /// more plots would be revealed.
    #[test]
    fn an_explorer_chooses_no_goal_behind_closed_borders() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        // (From next to the border, the goals on our side are as near as those behind it.)
        for x in [7, 9] {
            let (mut g, scout) = scout_game(x, 10);
            let goal = |g: &Game| g.map.xy(explore_target(g, &mut View::new(g, us), scout).expect("something to reveal")).0;
            assert!(goal(&g) >= 10, "nothing in the way");
            crate::testkit::foreign_strip(&mut g, us, them, 10, false);
            assert!(goal(&g) < 10);
        }
    }

    /// A missionary crosses a neighbour's land under open borders to our city beyond it; with no way
    /// there he leaves that city to others and goes to the next best.
    #[test]
    fn a_missionary_goes_where_he_has_a_way() {
        let d = ffh_data::global();
        let us = PlayerId(0);
        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        for open in [true, false] {
            let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let home = g.player_init_city(us, 4, 5, true, true);
            let near = g.player_init_city(us, 6, 8, true, true);
            let far = g.player_init_city(us, 12, 5, true, true);
            g.city_change_population(far, 8);
            g.city_set_has_religion(home, order, true, false, false);
            assert!(g.cities[home].has_religion[order] && !g.cities[near].has_religion[order] && !g.cities[far].has_religion[order]);
            crate::testkit::foreign_strip(&mut g, us, PlayerId(1), 8, open);
            g.players[us].turn_active = true;
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_DISCIPLE_THE_ORDER"), 4, 5, Some(UnitAIType::UNITAI_MISSIONARY), None);
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, us);
            missionary(&mut g, &mut v, grp, u);
            let claimed = [near, far].map(|c| v.is_claimed(g.city_plot(c)));
            assert_eq!(claimed, [!open, open], "open borders: {open}");
            assert_ne!((g.units[u].x, g.units[u].y), (4, 5), "open borders: {open}: on his way");
        }
    }

    /// A missionary leaves a city to the one on his way there with the same religion, not to one with
    /// another.
    #[test]
    fn missionaries_share_the_cities_out() {
        let d = ffh_data::global();
        let us = PlayerId(0);
        let order = "UNIT_DISCIPLE_THE_ORDER";
        for (second, same) in [(order, true), ("UNIT_DISCIPLE_EMPYREAN", false)] {
            let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let home = g.player_init_city(us, 4, 5, true, true);
            let near = g.player_init_city(us, 9, 5, true, true);
            g.player_init_city(us, 14, 5, true, true);
            g.city_change_population(near, 8);
            for r in ["RELIGION_THE_ORDER", "RELIGION_THE_EMPYREAN"] {
                g.city_set_has_religion(home, d.t(r), true, false, false);
            }
            g.players[us].turn_active = true;
            let mut goals = Vec::new();
            for unit in [order, second] {
                let u = g.player_init_unit(us, d.t::<UnitType>(unit), 4, 5, Some(UnitAIType::UNITAI_MISSIONARY), None);
                let grp = g.units[u].group.unwrap();
                // (A view of its own for each, as a human's automated groups get.)
                let mut v = View::new(&g, us);
                missionary(&mut g, &mut v, grp, u);
                goals.push(spreads(&g, us).into_iter().find(|s| s.0 == grp).expect("a spread ordered").1);
            }
            assert_eq!(goals[0], g.city_plot(near));
            assert_eq!(goals[0] != goals[1], same, "{second}");
        }
    }

    /// A Great Sage cut off from the capital by the sea discovers a technology where he stands; one
    /// with a way to the capital still walks there.
    #[test]
    fn a_great_person_cut_off_from_the_capital_discovers_where_he_stands() {
        let us = PlayerId(0);
        let sage_at_the_second_city = |mut g: Game| {
            g.player_init_city(us, 4, 5, true, true);
            g.player_init_city(us, 14, 5, true, true);
            g.players[us].turn_active = true;
            let sage = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_SCIENTIST"), 14, 5, Some(UnitAIType::UNITAI_SCIENTIST), None);
            assert!(g.unit_can_discover(sage, g.unit_plot(sage)));
            (g, sage)
        };
        let orders = |g: &mut Game, sage: UnitId| {
            let grp = g.units[sage].group.unwrap();
            let mut v = View::new(g, us);
            great_person(g, &mut v, grp, sage);
        };
        let (mut g, sage) = sage_at_the_second_city(crate::testkit::two_landmass_game_with(41, &["CIVILIZATION_BANNOR"]));
        let (team, tech) = (g.players[us].team, g.unit_get_discovery_tech(sage).unwrap());
        let before = g.team_get_research_progress(team, Some(tech));
        orders(&mut g, sage);
        assert!(!g.units.contains(sage) || g.units[sage].death_delay, "used up");
        assert!(g.team_is_has_tech(team, Some(tech)) || g.team_get_research_progress(team, Some(tech)) > before, "the technology is discovered");

        let (mut g, sage) = sage_at_the_second_city(crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR"]));
        orders(&mut g, sage);
        assert!(g.units.contains(sage) && !g.units[sage].death_delay);
        assert!(g.units[sage].x < 14, "on his way to the capital, at {}", g.units[sage].x);
    }

    /// A city defender and a caster overseas wait for a ship in a port of a civilization we have
    /// open borders with; in one our ships may not enter they ask for none.
    #[test]
    fn a_defender_and_a_caster_overseas_ask_for_a_ship() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        let asks = |unit: &str, ai: UnitAIType, open: bool| {
            let mut g = crate::testkit::two_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            // (Far enough from the strait to own nothing across it.)
            g.player_init_city(us, 2, 5, true, true);
            g.player_init_city(them, 11, 5, true, true);
            let (a, b) = (g.players[us].team, g.players[them].team);
            assert!(!g.at_war(a, b));
            g.teams[a].open_borders[b] = open;
            g.teams[b].open_borders[a] = open;
            let u = g.player_init_unit(us, g.d.t::<UnitType>(unit), 11, 5, Some(ai), None);
            g.player_army_sync(us);
            g.players[us].turn_active = true;
            let grp = g.units[u].group.unwrap();
            assert!(crate::stranded::army_of(&g, grp).is_some());
            let mut v = View::new(&g, us);
            if ai == UnitAIType::UNITAI_CITY_DEFENSE {
                garrison_unit(&mut g, &mut v, grp, u);
            } else {
                caster(&mut g, &mut v, grp, u);
            }
            let asked = g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_PICKUP);
            assert_eq!(crate::naval::armies_waiting(&g, us).contains(&g.unit_plot(u)), asked);
            asked
        };
        // (The caster has its role: a new one takes it out of its army until the next sync.)
        for (unit, ai) in [("UNIT_ARCHER", UnitAIType::UNITAI_CITY_DEFENSE), ("UNIT_ADEPT", UnitAIType::UNITAI_WARWIZARD)] {
            assert!(asks(unit, ai, true), "{unit}");
            assert!(!asks(unit, ai, false), "{unit}: closed borders");
        }
    }

    /// Supplies put up the costliest building they can where they stand, and walk to a city when they
    /// stand outside.
    #[test]
    fn supplies_put_up_a_building() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(44, &["CIVILIZATION_BANNOR"]);
        let us = PlayerId(0);
        let c = g.player_init_city(us, 4, 5, true, true);
        g.players[us].turn_active = true;
        g.team_set_has_tech(g.players[us].team, d.t::<TechType>("TECH_SMELTING"), true, Some(us), false, false);
        let forge = d.t::<BuildingType>("BUILDING_FORGE");
        let wagon = d.t::<UnitType>("UNIT_SUPPLIES");
        let away = g.player_init_unit(us, wagon, 7, 5, None, None);
        let home = g.player_init_unit(us, wagon, 4, 5, None, None);
        assert!(g.unit_can_construct(home, g.city_plot(c), Some(forge), false));
        for u in [away, home] {
            assert_eq!(role_of(&g, u), Role::Other);
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, us);
            assert!(supplies(&mut g, &mut v, grp, u));
        }
        assert!(g.units[away].x < 7, "on its way");
        assert_eq!(g.cities[c].num_real_building[forge], 1);
        assert!(!g.units.contains(home) || g.units[home].death_delay, "used up");
    }

    /// Supplies, and a Great Prophet with a shrine or the Altar to build, cross a neighbour's land under
    /// open borders to the city that is best for it; with no way there they go to the next best.
    #[test]
    fn builders_go_to_the_best_city_they_have_a_way_to() {
        let d = ffh_data::global();
        let us = PlayerId(0);
        for job in ["supplies", "shrine", "altar"] {
            for open in [true, false] {
                let case = format!("{job}, open borders: {open}");
                let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
                // The city beyond the strip is the capital, and nearer.
                let far = g.player_init_city(us, 12, 5, true, true);
                let near = g.player_init_city(us, 3, 5, true, true);
                assert_eq!(g.player_get_capital_city(us), Some(far));
                g.players[us].turn_active = true;
                let unit = if job == "supplies" { "UNIT_SUPPLIES" } else { "UNIT_PROPHET" };
                let u = g.player_init_unit(us, d.t::<UnitType>(unit), 8, 5, None, None);
                match job {
                    "supplies" => {
                        g.team_set_has_tech(g.players[us].team, d.t::<TechType>("TECH_SMELTING"), true, Some(us), false, false);
                    }
                    "shrine" => {
                        for (c, religion) in [(far, "RELIGION_THE_ORDER"), (near, "RELIGION_RUNES_OF_KILMORPH")] {
                            let r = d.t::<ReligionType>(religion);
                            g.city_set_has_religion(c, r, true, false, false);
                            g.set_holy_city(r, Some(c), false);
                        }
                    }
                    _ => {}
                }
                // (After the unit, which sees the strip's edge.)
                crate::testkit::foreign_strip(&mut g, us, PlayerId(1), 10, open);
                let buildings = match job {
                    "supplies" => ["BUILDING_FORGE"; 2],
                    "shrine" => ["BUILDING_CODE_OF_JUNIL", "BUILDING_TABLETS_OF_BAMBUR"],
                    _ => ["BUILDING_ALTAR_OF_THE_LUONNOTAR"; 2],
                };
                for (c, b) in [far, near].into_iter().zip(buildings) {
                    assert!(g.unit_can_construct(u, g.city_plot(c), Some(d.t::<BuildingType>(b)), false), "{case}: {b}");
                }
                let grp = g.units[u].group.unwrap();
                let mut v = View::new(&g, us);
                match job {
                    "supplies" => assert!(supplies(&mut g, &mut v, grp, u), "{case}"),
                    "shrine" => assert!(great_person_build(&mut g, &mut v, grp, u), "{case}"),
                    _ => {
                        assert_eq!(crate::victory::altar_work(&g, us, u).len(), 2, "{case}");
                        great_person(&mut g, &mut v, grp, u);
                    }
                }
                assert!(g.units.contains(u) && !g.units[u].death_delay, "{case}: not used up on the way");
                let x = g.units[u].x;
                assert!(if open { x > 8 } else { x < 8 }, "{case}: at {x}");
            }
        }
    }

    /// A Tiger the garrison can spare becomes the city's Tiger Cage at peace, beside a Carnival; at
    /// war it stays, and so does the one a thin garrison needs.
    #[test]
    fn a_spare_beast_goes_into_its_cage_at_peace() {
        let d = ffh_data::global();
        let us = PlayerId(0);
        let cage = d.t::<BuildingType>("BUILDING_TIGER_CAGE");
        let caged = |war: bool, warriors: i32| {
            let mut g = crate::testkit::one_landmass_game_with(44, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let c = g.player_init_city(us, 4, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_CARNIVAL"), 1);
            for _ in 0..warriors {
                g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            }
            let tiger = g.player_init_unit(us, d.t::<UnitType>("UNIT_TIGER"), 4, 5, None, None);
            if war {
                let (a, b) = (g.players[us].team, g.players[PlayerId(1)].team);
                g.team_declare_war(a, b, false, None);
            }
            assert!(g.unit_can_construct(tiger, g.city_plot(c), Some(cage), false));
            let v = View::new(&g, us);
            cage_beasts(&mut g, &v);
            let built = g.cities[c].num_real_building[cage] == 1;
            assert_eq!(built, !g.units.contains(tiger) || g.units[tiger].death_delay, "the Tiger is used up");
            built
        };
        assert!(caged(false, 6));
        assert!(!caged(true, 6), "at war");
        assert!(!caged(false, 0), "the only defender");
    }

    /// The Tower of Evocation offers the Evoker to every veteran caster: one with a heal, which it
    /// would lose, leaves it; one with a damage spell and no heal takes it.
    #[test]
    fn a_healer_does_not_become_an_evoker() {
        let d = ffh_data::global();
        let us = PlayerId(0);
        let evoker = d.t::<PromotionType>("PROMOTION_EVOKER");
        let promo = |name: &str| d.t::<PromotionType>(name);
        for (second, rank, pick) in [("PROMOTION_SECONDARY_LIFE", "PROMOTION_LIFE1", None), ("PROMOTION_SECONDARY_ENCHANTMENT", "PROMOTION_ENCHANTMENT1", Some(evoker))] {
            let mut g = one_landmass_game(45);
            g.team_set_has_tech(g.players[us].team, d.t::<TechType>("TECH_CARD_EVOKER"), true, Some(us), false, false);
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_ADEPT"), 5, 5, Some(UnitAIType::UNITAI_MAGE), None);
            for name in ["PROMOTION_PRIMARY_FIRE", "PROMOTION_FIRE1", second, rank] {
                g.unit_set_has_promotion(u, promo(name), true);
            }
            g.units[u].level = 4;
            assert_eq!(g.unit_promotion_options(u), [evoker], "{second}");
            assert!(g.unit_battle_spells(u).attack.is_some());
            assert_eq!(g.unit_battle_spells(u).heal.is_none(), pick.is_some());
            assert_eq!(best_promotion(&g, u), pick, "{second}");
        }
    }

    /// `CvUnit::convert` keeps the old unit's AI type: a Doviello Worker cast into a Beastman is
    /// created as `player_init_unit` does it here, on the worker AI.
    #[test]
    fn a_worker_cast_into_a_fighter_fights() {
        let d = ffh_data::global();
        let mut g = one_landmass_game(16);
        let us = PlayerId(0);
        let worker_ai = UnitAIType::UNITAI_WORKER;
        let beastman = g.player_init_unit(us, d.t::<UnitType>("UNIT_BEASTMAN"), 4, 5, Some(worker_ai), None);
        let worker = g.player_init_unit(us, d.t::<UnitType>("UNIT_WORKER"), 4, 5, Some(worker_ai), None);
        assert_eq!(g.players[us].ai_num_ai_units[worker_ai], 2);
        fighters_off_worker_ai(&mut g, us);
        assert_eq!(g.units[beastman].ai_type, d.units[g.units[beastman].unit_type].default_unit_ai_type);
        assert_eq!(g.units[worker].ai_type, Some(worker_ai));
        assert_eq!(g.players[us].ai_num_ai_units[worker_ai], 1, "production counts the one real worker");
    }

    /// A civilization's beasts that fight serve in the army, those that bombard with the siege; the
    /// barbarians' stay wild, and a beast that cannot attack keeps out of the army.
    #[test]
    fn a_civilizations_beasts_fight_in_its_army() {
        let mut g = one_landmass_game(16);
        let d = g.d;
        let (us, wild) = (PlayerId(0), g.barbarian_player());
        let beast = |g: &mut Game, p: PlayerId, name: &str| g.player_init_unit(p, d.t::<UnitType>(name), 4, 5, None, None);
        let [giant, tiger, elephant] = ["UNIT_HILL_GIANT", "UNIT_TIGER", "UNIT_ELEPHANT"].map(|name| beast(&mut g, us, name));
        assert!([giant, tiger, elephant].iter().all(|&u| role_of(&g, u) == Role::Animal));
        beasts_off_animal_ai(&mut g, us);
        assert_eq!(g.units[giant].ai_type, Some(UnitAIType::UNITAI_ATTACK_CITY));
        assert_eq!(g.units[tiger].ai_type, Some(UnitAIType::UNITAI_ATTACK));
        assert!([giant, tiger].iter().all(|&u| role_of(&g, u) == Role::Army));
        assert_eq!(role_of(&g, elephant), Role::Animal, "it only defends");
        let wolf = g.player_init_unit(wild, d.t::<UnitType>("UNIT_WOLF"), 14, 5, None, None);
        assert_eq!(role_of(&g, wolf), Role::Animal);
    }

    /// A Great Sage founds an Academy in a city whose research repays it, and lightbulbs where it
    /// does not.
    #[test]
    fn a_sage_founds_an_academy_where_it_pays() {
        let d = ffh_data::global();
        let us = PlayerId(0);
        let school = d.t::<BuildingType>("BUILDING_ACADEMY");
        let sage = |research: i32, turns_left: i32| {
            let mut g = one_landmass_game(45);
            let c = g.player_init_city(us, 4, 5, true, true);
            g.city_set_population(c, 3);
            g.setup.max_turns = g.elapsed_game_turns + turns_left;
            g.city_change_building_commerce_change(c, d.buildings[d.t::<BuildingType>("BUILDING_MONUMENT")].building_class_type.unwrap(), CommerceType::COMMERCE_RESEARCH, research);
            g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_MONUMENT"), 1);
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_SCIENTIST"), 4, 5, None, None);
            let mut v = View::new(&g, us);
            v.peril.clear();
            let grp = g.units[u].group.unwrap();
            let went = academy(&mut g, &mut v, grp, u);
            assert_eq!(went, g.cities[c].num_real_building[school] == 1);
            went
        };
        assert!(sage(60, 300));
        assert!(!sage(0, 1), "the game ends before it pays");
    }

    /// Two landmass-sharing players at war, `them` with `types`; the promotion values of our unit.
    fn against(types: &[&str]) -> Game {
        let mut g = one_landmass_game(23);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_init_city(us, 4, 5, true, true);
        g.team_declare_war(g.players[us].team, g.players[them].team, false, None);
        for u in g.players[them].units.clone() {
            g.unit_kill(u, false, None);
        }
        let team = g.players[us].team;
        for (i, t) in types.iter().enumerate() {
            let q = g.map.plot_xy(12 + i as i32 % 4, 6).unwrap();
            g.plot_set_revealed(q, team, true, false, None, false);
            let (x, y) = g.map.xy(q);
            g.player_init_unit(them, g.d.t::<UnitType>(t), x, y, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        g
    }

    /// A specialty is chosen for the enemies there are and the ground there is: against infantry the
    /// Infantry Hunter, against cavalry the Horse Slayer, on grassland neither the Winter Fighter.
    #[test]
    fn a_specialty_answers_the_enemy() {
        for (types, best) in [(["UNIT_WARRIOR"; 4], "PROMOTION_SPECIALTY_SWORDSMAN"), (["UNIT_HORSEMAN"; 4], "PROMOTION_SPECIALTY_HORSE")] {
            let mut g = against(&types);
            let d = g.d;
            let u = g.player_init_unit(PlayerId(0), d.t::<UnitType>("UNIT_AXEMAN"), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            for mark in 0..20 {
                g.units[u].ai_birthmark = mark;
                let v = |name: &str| promotion_value(&g, u, d.t::<PromotionType>(name));
                for other in ["SWORDSMAN", "HORSE", "WINTER", "DESERT", "MAGE", "HERO_SLAYER"] {
                    let other = format!("PROMOTION_SPECIALTY_{other}");
                    assert!(other == best || v(best) > v(&other), "{best} and {other}, birthmark {mark}");
                }
            }
        }
    }

    /// The guards of the enemy's cities, more than its soldiers, do not make a career by themselves:
    /// a city's defender never meets them.
    #[test]
    fn a_specialty_counts_soldiers_before_city_guards() {
        let mut g = against(&["UNIT_HORSEMAN"; 2]);
        let d = g.d;
        let c = g.player_init_city(PlayerId(1), 14, 8, true, true);
        assert!(g.city_guard_units(c).len() > 2);
        g.plot_set_revealed(g.city_plot(c), g.players[PlayerId(0)].team, true, false, None, false);
        for ai in [UnitAIType::UNITAI_CITY_DEFENSE, UnitAIType::UNITAI_ATTACK] {
            let u = g.player_init_unit(PlayerId(0), d.t::<UnitType>("UNIT_AXEMAN"), 4, 5, Some(ai), None);
            let defender = ai == UnitAIType::UNITAI_CITY_DEFENSE;
            let outlook = Outlook::of(&g, u, defender);
            assert!(outlook.guards.len() > outlook.foes.len());
            assert_eq!(outlook.class(&g, "UNITCOMBAT_MOUNTED"), if defender { 100 } else { 65 });
            assert_eq!(outlook.class(&g, "UNITCOMBAT_MELEE"), if defender { 0 } else { 35 });
        }
    }

    /// A priest that heals becomes a Physician, even beside another.
    #[test]
    fn a_healer_becomes_a_physician() {
        let mut g = against(&["UNIT_WARRIOR"]);
        let d = g.d;
        let ty = d.t::<UnitType>("UNIT_PRIEST_OF_THE_ORDER");
        let promo = |name: &str| d.t::<PromotionType>(name);
        let physician = promo("PROMOTION_ARCHETYPE_PHYSICIAN");
        assert!(g.training_fits_type(ty, physician));
        let [u, other] = [0, 1].map(|_| g.player_init_unit(PlayerId(0), ty, 4, 5, Some(UnitAIType::UNITAI_MEDIC), None));
        g.unit_set_has_promotion(other, physician, true);
        for mark in 0..20 {
            g.units[u].ai_birthmark = mark;
            for rival in ["PROMOTION_ARCHETYPE_JUGGERNAUT", "PROMOTION_ARCHETYPE_DUELIST", "PROMOTION_ARCHETYPE_BULWARK"] {
                assert!(promotion_value(&g, u, physician) > promotion_value(&g, u, promo(rival)), "{rival}, birthmark {mark}");
            }
        }
    }

    /// Magic counts for whoever fights by it, whatever its AI type.
    #[test]
    fn magic_counts_for_every_caster() {
        let mut g = one_landmass_game(23);
        let d = g.d;
        let mut fights = |name: &str, ai: UnitAIType| {
            let u = g.player_init_unit(PlayerId(0), d.t::<UnitType>(name), 4, 5, Some(ai), None);
            fights_by_magic(&g, u)
        };
        assert!(fights("UNIT_ADEPT", UnitAIType::UNITAI_TERRAFORMER));
        assert!(fights("UNIT_HEMAH", UnitAIType::UNITAI_HERO));
        assert!(!fights("UNIT_AXEMAN", UnitAIType::UNITAI_ATTACK));
    }

    /// An Adventurer takes a calling at once, whatever the treasury and the techs, and the first one
    /// fights.
    #[test]
    fn an_adventurer_takes_a_calling() {
        let d = ffh_data::global();
        let mut g = one_landmass_game(35);
        let us = PlayerId(0);
        g.player_init_city(us, 4, 5, true, true);
        g.players[us].gold = 0;
        let mut called = Vec::new();
        for _ in 0..4 {
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_ADVENTURER"), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            upkeep(&mut g, u);
            assert!(!g.units.contains(u));
            let new = *g.players[us].units.last().unwrap();
            called.push(d.units[g.units[new].unit_type].base.type_.as_str());
        }
        assert_eq!(called, ["UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_HORSEMAN", "UNIT_HUNTER"]);
    }

    /// Manes are no Scouts: weaker.
    #[test]
    fn an_upgrade_is_no_step_down() {
        let d = ffh_data::global();
        let scout = d.t::<UnitType>("UNIT_SCOUT");
        for name in ["UNIT_MANES"] {
            let mut g = one_landmass_game(35);
            let us = PlayerId(0);
            g.player_init_city(us, 4, 5, true, true);
            let u = g.player_init_unit(us, d.t::<UnitType>(name), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            assert!(g.unit_can_upgrade(u, Some(scout), true) && g.unit_can_upgrade(u, Some(d.t::<UnitType>("UNIT_WARRIOR")), true), "{name}");
            // (A coin short of the Warrior.)
            let price = g.unit_upgrade_price(u, d.t::<UnitType>("UNIT_WARRIOR"));
            let reserve = 2 * crate::ext::upgrade_reserve(&g, us, 23) + crate::ext::gold_floor(&g, us);
            g.players[us].gold = reserve + price - 1;
            upkeep(&mut g, u);
            assert!(g.units.contains(u) && g.units[u].unit_type == d.t::<UnitType>(name), "{name}");
            g.players[us].gold = reserve + 1000;
            upkeep(&mut g, u);
            assert!(!g.players[us].units.iter().any(|&o| g.units[o].unit_type == scout), "{name}");
        }
    }

    /// A barbarian band of `types` on (x, y): one group, as `create_barbarian_band` makes it.
    fn band_at(g: &mut Game, x: i32, y: i32, types: &[&str]) -> Vec<UnitId> {
        let b = g.barbarian_player();
        let us: Vec<UnitId> = types.iter().map(|t| g.player_init_unit(b, g.d.t::<UnitType>(t), x, y, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[us[0]].group.unwrap();
        for &u in &us[1..] {
            g.unit_join_group(u, Some(grp), false);
        }
        g.player_army_sync(b);
        us
    }

    /// The groups the living units of `band` are in.
    fn groups_of(g: &Game, band: &[UnitId]) -> Vec<GroupId> {
        let mut gs: Vec<GroupId> = band.iter().filter(|&&u| g.units.contains(u)).filter_map(|&u| g.units[u].group).collect();
        gs.sort();
        gs.dedup();
        gs
    }

    /// The barbarians' units start a new turn (their moves back) and decide again (a wander's
    /// move order would otherwise go on: the rules carry it out between the AI's calls).
    fn new_turn(g: &mut Game) {
        let b = g.barbarian_player();
        for grp in g.players[b].groups.clone() {
            if g.groups.contains(grp) {
                g.group_do_turn(grp);
            }
            if g.groups.contains(grp) {
                g.group_clear_mission_queue(grp);
            }
        }
    }

    fn barbarian_turn(g: &mut Game) {
        let b = g.barbarian_player();
        g.players[b].turn_active = true;
        let ai = crate::Ai::new();
        let mut v = View::new(g, b);
        v.analyze(g);
        crate::squads::turn(g, b);
        crate::units::play(&ai, g, &mut v);
        crate::squads::turn(g, b);
    }

    /// A band stays one group through its turns, alone, next to an enemy it fights and after
    /// the battle (docs/BARBARIANS.md); two small bands that meet become one, two that would not
    /// fit in one squad stay apart.
    #[test]
    fn a_barbarian_band_is_not_split() {
        let mut g = one_landmass_game(21);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        // Alone: it wanders, for a few turns.
        let band = band_at(&mut g, 4, 5, &["UNIT_WARRIOR", "UNIT_WARRIOR", "UNIT_ARCHER"]);
        for _ in 0..4 {
            barbarian_turn(&mut g);
            assert_eq!(groups_of(&g, &band).len(), 1, "one group");
            let plot = g.unit_plot(band[0]);
            assert!(band.iter().all(|&u| g.unit_plot(u) == plot), "one plot");
            new_turn(&mut g);
        }
        // Next to a lone enemy Warrior: it attacks as one squad and stays one group.
        let p0 = PlayerId(0);
        let (bx, by) = g.map.xy(g.unit_plot(band[0]));
        let ex = if bx > 3 { bx - 1 } else { bx + 1 };
        let enemy = g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_WARRIOR"), ex, by, Some(UnitAIType::UNITAI_ATTACK), None);
        g.player_army_sync(p0);
        barbarian_turn(&mut g);
        assert!(!g.units.contains(enemy) || g.units[enemy].damage > 0, "the band attacked the lone Warrior");
        assert_eq!(groups_of(&g, &band).len(), 1, "one group after the battle");
        new_turn(&mut g);
        // Two bands of two on one plot: one band of four.
        let a = band_at(&mut g, 14, 4, &["UNIT_WARRIOR", "UNIT_WARRIOR"]);
        let b = band_at(&mut g, 14, 4, &["UNIT_WARRIOR", "UNIT_WARRIOR"]);
        new_turn(&mut g);
        barbarian_turn(&mut g);
        let both: Vec<UnitId> = a.iter().chain(&b).copied().collect();
        assert_eq!(groups_of(&g, &both).len(), 1, "merged");
        // Two of three: six would not fit a squad, so they stay two bands.
        let c = band_at(&mut g, 14, 7, &["UNIT_WARRIOR", "UNIT_WARRIOR", "UNIT_ARCHER"]);
        let e = band_at(&mut g, 14, 7, &["UNIT_WARRIOR", "UNIT_WARRIOR", "UNIT_ARCHER"]);
        new_turn(&mut g);
        barbarian_turn(&mut g);
        assert_eq!(groups_of(&g, &c).len(), 1);
        assert_eq!(groups_of(&g, &e).len(), 1);
        assert_ne!(groups_of(&g, &c), groups_of(&g, &e), "not merged");
    }

    /// A Held raider joins no band: the band could not leave.
    #[test]
    fn a_held_raider_joins_no_band() {
        let mut g = one_landmass_game(23);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        let b = g.barbarian_player();
        let raiders: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(b, g.d.t::<UnitType>("UNIT_WARRIOR"), 14, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        for &u in &raiders {
            g.units[u].moves = 0;
        }
        g.unit_set_has_promotion(raiders[2], g.d.t::<PromotionType>("PROMOTION_HELD"), true);
        let (grp, here) = (g.units[raiders[0]].group.unwrap(), g.unit_plot(raiders[0]));
        super::muster(&mut g, grp, here);
        assert_eq!(g.units[raiders[1]].group, Some(grp), "a free raider joins");
        assert_ne!(g.units[raiders[2]].group, Some(grp), "the Held one does not");
        assert!(g.group_can_all_move(grp));
    }

    /// Barbarians stay with the Godslayer, not with an item they can never pick up (the Infernal
    /// Grimoire's pickup is not for the AI): they would stand there for good.
    #[test]
    fn barbarians_guard_the_godslayer_alone() {
        let sleeps = |item: &str| {
            let mut g = one_landmass_game(23);
            g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
            let (d, b) = (g.d, g.barbarian_player());
            g.players[b].turn_active = true;
            g.player_init_unit(b, d.t::<UnitType>(item), 8, 5, None, None);
            let raider = g.player_init_unit(b, d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let grp = g.units[raider].group.unwrap();
            let mut v = View::new(&g, b);
            super::barbarian(&mut g, &mut v, grp, raider);
            g.groups[grp].activity_type == ActivityType::ACTIVITY_SLEEP
        };
        assert!(sleeps("EQUIPMENT_GODSLAYER"));
        assert!(!sleeps("EQUIPMENT_INFERNAL_GRIMOIRE"));
    }

    /// A Lich-Prince calls no unit, so Twincast and Summoner are worth nothing to him; with a
    /// sphere that summons they are.
    #[test]
    fn promotions_for_summons_need_a_summon() {
        let mut g = one_landmass_game(23);
        let d = g.d;
        let lich = g.player_init_unit(PlayerId(0), d.t::<UnitType>("UNIT_LICH_PRINCE"), 8, 5, None, None);
        let has = |g: &mut Game, names: &[&str]| {
            for name in names {
                g.unit_set_has_promotion(lich, d.t::<PromotionType>(name), true);
            }
        };
        has(&mut g, &["PROMOTION_COMBAT1", "PROMOTION_COMBAT2", "PROMOTION_COMBAT3", "PROMOTION_COMBAT4", "PROMOTION_COMBAT5"]);
        let (twincast, summoner, fear) = (d.t::<PromotionType>("PROMOTION_TWINCAST"), d.t::<PromotionType>("PROMOTION_SUMMONER"), d.t::<PromotionType>("PROMOTION_FEAR"));
        assert!(!can_summon(&g, lich));
        assert_eq!([twincast, summoner].map(|pr| promotion_value(&g, lich, pr)), [1, 1]);
        assert!(promotion_value(&g, lich, fear) > 1);
        g.units[lich].promotion_ready = true;
        assert!(g.unit_can_promote(lich, Some(twincast), None), "the rules offer it");
        assert!(best_promotion(&g, lich).is_some_and(|pr| pr != twincast && pr != summoner));
        has(&mut g, &["PROMOTION_CHANNELING1", "PROMOTION_DEATH1"]);
        assert!(can_summon(&g, lich), "Raise Skeleton");
        assert!(promotion_value(&g, lich, twincast) > promotion_value(&g, lich, fear));
    }

    /// City Assault works only for the attacker of a city: a city's defender takes any other
    /// specialty before it, whatever its plot holds; an attacker values it as the others.
    #[test]
    fn a_defender_leaves_city_assault() {
        let mut g = one_landmass_game(23);
        let d = g.d;
        let ty = d.t::<UnitType>("UNIT_AXEMAN");
        let assault = d.t::<PromotionType>("PROMOTION_SPECIALTY_CITY_ASSAULT");
        let others: Vec<PromotionType> = d
            .training_promotions
            .iter()
            .copied()
            .filter(|&pr| pr != assault && matches!(d.promotions[pr].training, Some(Training::Specialty(_))) && g.training_fits_type(ty, pr))
            .collect();
        assert!(others.len() > 2 && g.training_fits_type(ty, assault));
        for (ai, defends) in [(UnitAIType::UNITAI_CITY_DEFENSE, true), (UnitAIType::UNITAI_ATTACK, false)] {
            let u = g.player_init_unit(PlayerId(0), ty, 8, 5, Some(ai), None);
            for mark in 0..40 {
                g.units[u].ai_birthmark = mark;
                let v = promotion_value(&g, u, assault);
                if defends {
                    assert!(others.iter().all(|&pr| promotion_value(&g, u, pr) > v), "birthmark {mark}");
                } else {
                    assert!(v >= 50);
                }
            }
        }
    }

    /// Player 0's city with a Held elemental in one group with an Axeman and a Catapult ordered to
    /// march, the elemental its first unit when `leads`: (game, group, elemental, the others).
    fn frozen_stack(leads: bool) -> (Game, GroupId, UnitId, Vec<UnitId>) {
        let mut g = one_landmass_game(24);
        let d = g.d;
        let us = PlayerId(0);
        g.player_init_city(us, 4, 5, true, true);
        g.players[us].turn_active = true;
        let elemental = g.player_init_unit(us, d.t::<UnitType>("UNIT_AIR_ELEMENTAL"), 4, 5, None, None);
        g.unit_set_has_promotion(elemental, d.t::<PromotionType>("PROMOTION_HELD"), true);
        let axeman = g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let catapult = g.player_init_unit(us, d.t::<UnitType>("UNIT_CATAPULT"), 4, 5, Some(UnitAIType::UNITAI_ATTACK_CITY), None);
        for u in [elemental, axeman, catapult] {
            g.units[u].moves = 0;
        }
        let grp = g.units[axeman].group.unwrap();
        g.unit_join_group(catapult, Some(grp), true);
        g.unit_join_group(elemental, Some(grp), true);
        // (The group's order comes from the units' values: set here to test both.)
        g.groups[grp].units = if leads { vec![elemental, catapult, axeman] } else { vec![catapult, axeman, elemental] };
        g.player_army_sync(us);
        g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, 12, 5, 0, false, false, None, None, None);
        assert_eq!(g.units[axeman].x, 4, "frozen");
        assert!(!g.group_ready_to_move(grp, false));
        (g, grp, elemental, vec![axeman, catapult])
    }

    /// A stack that shares its group with a Held unit is freed of it, whichever unit leads it, and can
    /// take orders and more units.
    #[test]
    fn a_stack_is_freed_of_its_held_unit() {
        let us = PlayerId(0);
        for leads in [false, true] {
            let (mut g, grp, elemental, others) = frozen_stack(leads);
            free_from_held(&mut g, us);
            assert_ne!(g.units[elemental].group, Some(grp));
            assert!(others.iter().all(|&u| g.units[u].group == Some(grp)), "the others stay together");
            assert!(g.group_ready_to_move(grp, false), "they take orders again");
            assert!(!g.groups[grp].ai_force_separate, "and more units");

            // The turn driver does it.
            let (mut g, _, elemental, _) = frozen_stack(leads);
            let ai = crate::Ai::new();
            let mut v = View::new(&g, us);
            play(&ai, &mut g, &mut v);
            let own = g.units[elemental].group.unwrap();
            assert_eq!(g.groups[own].units, vec![elemental], "alone after the turn");
        }
    }

    /// Raiders muster in a barbarian city (docs/BARBARIANS.md): with bands of three, two raiders
    /// there become one group that waits; a third joins them and the band of three no longer
    /// waits; a lone raider in the field does not wait. (The city's guards are no raiders.)
    #[test]
    fn raiders_muster_in_a_barbarian_city() {
        let mut g = one_landmass_game(23);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        let b = g.barbarian_player();
        g.elapsed_game_turns = g.barbarian_first_turn();
        assert_eq!(g.barbarian_band_size(), 3);
        let c = g.player_init_city(b, 6, 5, true, true);
        let cp = g.city_plot(c);
        let raider = |g: &mut Game, x: i32, y: i32| g.player_init_unit(b, g.d.t::<UnitType>("UNIT_WARRIOR"), x, y, Some(UnitAIType::UNITAI_ATTACK), None);
        let r1 = raider(&mut g, 6, 5);
        let r2 = raider(&mut g, 6, 5);
        g.player_army_sync(b);
        assert_ne!(g.units[r1].group, g.units[r2].group);
        barbarian_turn(&mut g);
        assert_eq!(groups_of(&g, &[r1, r2]).len(), 1, "one group");
        assert!(g.unit_plot(r1) == cp && g.unit_plot(r2) == cp, "it waits in the city");
        assert!(musters_in_city(&g, g.units[r1].group.unwrap(), cp));
        new_turn(&mut g);
        let r3 = raider(&mut g, 6, 5);
        g.player_army_sync(b);
        // The newcomer's group, or the waiting one, takes the others in: one band of three.
        let grp = g.units[r3].group.unwrap();
        super::muster(&mut g, grp, cp);
        assert_eq!(groups_of(&g, &[r1, r2, r3]).len(), 1, "one band of three");
        assert!(g.city_guard_units(c).iter().all(|&u| g.units[u].group != g.units[r1].group), "the guards are no raiders");
        assert!(!musters_in_city(&g, g.units[r1].group.unwrap(), cp), "a full band does not wait");
        // A lone raider in the field does not wait.
        let lone = raider(&mut g, 14, 6);
        g.player_army_sync(b);
        assert!(!musters_in_city(&g, g.units[lone].group.unwrap(), g.unit_plot(lone)));
    }

    /// A city of player 0 at (6, 5) with its five guards (Town Guards; with `palisade`, a
    /// Palisade and its guards), a band of four Skeletons next to it at (5, 5), and the
    /// barbarians' view.
    fn band_at_city(seed: u32, palisade: bool) -> (Game, CityId, Vec<UnitId>) {
        let mut g = one_landmass_game(seed);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        // Found the capital away from the tested city so the tested city has Town Guards (no Palace).
        g.player_init_city(PlayerId(0), 16, 5, true, true);
        let c = g.player_init_city(PlayerId(0), 6, 5, true, true);
        if palisade {
            let b = g.d.t::<BuildingType>("BUILDING_PALISADE");
            g.city_set_num_real_building(c, b, 1);
            g.city_sync_guard_type(c);
        }
        let guards = g.city_guard_units(c);
        assert_eq!(guards.len() as i32, g.city_guard_cap(c));
        let want = if palisade { "UNIT_PALISADE_GUARD" } else { "UNIT_TOWN_GUARD" };
        assert!(guards.iter().all(|&u| g.units[u].unit_type == g.d.t::<UnitType>(want)));
        let band = band_at(&mut g, 5, 5, &["UNIT_SKELETON"; 3]);
        (g, c, band)
    }

    fn band_would_attack(g: &Game, c: CityId, band: &[UnitId]) -> bool {
        let b = g.barbarian_player();
        let mut v = View::new(g, b);
        v.analyze(g);
        let here = g.unit_plot(band[0]);
        band_goes(g, &v, here, g.city_plot(c), here, ffh_core::engagement::ForecastTurn::Now, 500).is_some()
    }

    /// A band against a guarded city (docs/BARBARIANS.md): three Skeletons attack three Town
    /// Guards (the trade favours them), and do so in their turn.
    #[test]
    fn a_band_attacks_a_city_held_by_town_guards() {
        let (mut g, c, band) = band_at_city(31, false);
        { let b = g.barbarian_player(); let mut v = View::new(&g, b); v.analyze(&g); eprintln!("FC {:?}", crate::forecast::forecast(&g, Some(&v.forecasts), &band, g.unit_plot(band[0]), g.city_plot(c), &[], 200, ffh_core::engagement::ForecastTurn::Now)); eprintln!("hp {:?}", g.city_guard_units(c).iter().map(|&u| g.unit_engage_max_hp(u)).collect::<Vec<_>>()); }
        assert!(band_would_attack(&g, c, &band));
        let health = |g: &Game| -> i32 { g.city_guard_units(c).iter().chain(&band).filter(|&&u| g.units.contains(u)).map(|&u| g.units[u].damage).sum::<i32>() };
        let (before, guards) = (health(&g), g.city_guard_units(c).len());
        barbarian_turn(&mut g);
        assert!(health(&g) > before || g.city_guard_units(c).len() < guards || band.iter().any(|&u| !g.units.contains(u)), "the band attacked");
    }

    /// Three Palisade Guards are too much for three Skeletons.
    #[test]
    fn a_band_does_not_attack_a_city_held_by_palisade_guards() {
        let (g, c, band) = band_at_city(32, true);
        assert!(!band_would_attack(&g, c, &band));
    }

    /// A Horseman alone decides as a band does, on the battle and not on the duel with its best
    /// defender: his death restores his seal. Another lone barbarian does not.
    #[test]
    fn a_horseman_alone_decides_as_a_band() {
        let (mut g, _, _) = band_at_city(34, true);
        let devils = g.devil_player();
        let rider = g.d.t::<UnitType>("UNIT_STEPHANOS");
        let u = g.player_init_unit(devils, rider, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let grp = g.units[u].group.unwrap();
        assert!(!is_band(&g, grp));
        g.doom.slots[0].units.push(u);
        assert!(is_band(&g, grp));
    }

    /// A strong squad of soldiers in the city fights first (the guards are the last line): the
    /// band does not attack.
    #[test]
    fn a_band_does_not_attack_a_city_with_a_strong_squad() {
        let (mut g, c, band) = band_at_city(33, false);
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        for _ in 0..4 {
            g.player_init_unit(PlayerId(0), axe, 6, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        g.player_army_sync(PlayerId(0));
        g.player_squad_sync(PlayerId(0));
        assert!(!band_would_attack(&g, c, &band));
    }

    /// City guards (docs/SIEGES.md) take no orders: a full AI turn of a civilization (a second
    /// city wanting defenders, gold for upgrades, a spare warrior) and of the barbarians (a city
    /// with raiders in it, gold) leaves every guard where and as it was.
    #[test]
    fn a_full_ai_turn_leaves_the_guards_alone() {
        use ffh_core::controller::Controller;
        let mut g = one_landmass_game(17);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        let p0 = PlayerId(0);
        let b = g.barbarian_player();
        let home = g.player_init_city(p0, 3, 5, true, true);
        let other = g.player_init_city(p0, 12, 5, true, true);
        let barb = g.player_init_city(b, 16, 7, true, true);
        g.players[p0].gold = 5000;
        g.players[b].gold = 5000;
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        g.player_init_unit(p0, w, 3, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        g.player_init_unit(b, w, 16, 7, Some(UnitAIType::UNITAI_ATTACK), None);
        g.player_init_unit(b, w, 16, 7, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        g.player_army_sync(b);
        let snapshot = |g: &Game| -> Vec<(UnitId, PlotIdx, UnitType, i32, Option<GroupId>, ActivityType, i32)> {
            let mut out = Vec::new();
            for c in [home, other, barb] {
                for u in g.city_guard_units(c) {
                    let unit = &g.units[u];
                    let promos = g.d.promotions.keys().filter(|&pr| unit.has_promotion[pr]).count() as i32;
                    out.push((u, g.unit_plot(u), unit.unit_type, unit.damage, unit.group, g.groups[unit.group.unwrap()].activity_type, promos));
                }
            }
            out
        };
        let before = snapshot(&g);
        let expected: usize = [home, other, barb].iter().map(|&c| g.city_guard_cap(c) as usize).sum();
        assert_eq!(before.len(), expected);
        crate::Ai::new().play_turn(&mut g, p0);
        assert_eq!(snapshot(&g), before);
        g.players[b].turn_active = true;
        crate::Ai::new().play_turn(&mut g, b);
        assert_eq!(snapshot(&g), before);
    }

    /// A ship's promotions count what the naval duel reads: strength, withdrawal and first
    /// strikes, not the evasion, accuracy, crit and magic defence of the land battle.
    #[test]
    fn a_ship_values_promotions_by_the_naval_duel() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(36, &["CIVILIZATION_ELOHIM"]);
        let us = PlayerId(0);
        let ship = g.player_init_unit(us, d.t::<UnitType>("UNIT_TRIREME"), 1, 5, Some(UnitAIType::UNITAI_ATTACK_SEA), None);
        let promo = |name: &str| d.t::<PromotionType>(name);
        g.unit_set_experience(ship, 10, -1);
        g.unit_test_promotion_ready(ship);
        for name in ["PROMOTION_COMBAT1", "PROMOTION_FLANKING1"] {
            assert!(g.unit_can_promote(ship, Some(promo(name)), None), "{name}");
        }
        // Strength on both sides: twice the percentage. Withdrawal: twice the points.
        assert_eq!(promotion_value(&g, ship, promo("PROMOTION_COMBAT1")), 40);
        assert_eq!(promotion_value(&g, ship, promo("PROMOTION_FLANKING1")), 40);
        assert!(!g.unit_can_promote(ship, Some(promo("PROMOTION_DRILL1")), None), "Drill does nothing for a duel");
        assert_eq!(best_promotion(&g, ship), Some(promo("PROMOTION_COMBAT1")));
        // A hero ship's 10 points on a rating of 100 (strength 10), over the promotion's weight of 20.
        let hero = g.player_init_unit(us, d.t::<UnitType>("UNIT_BLACK_WIND"), 1, 6, Some(UnitAIType::UNITAI_ATTACK_SEA), None);
        assert_eq!((g.unit_attack_rating(hero), g.unit_defense_rating(hero)), (100, 100));
        assert_eq!(promotion_value(&g, hero, promo("PROMOTION_HEROIC_STRENGTH")), 30);
        assert_eq!(promotion_value(&g, hero, promo("PROMOTION_HEROIC_DEFENSE")), 30);
    }

    /// A transport takes Expanded Hull for the room it adds, which the invasion's plan then counts; a
    /// warship of the same type has no use for it.
    #[test]
    fn a_transport_expands_its_hull() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game(36);
        let us = PlayerId(0);
        let hull = d.t::<PromotionType>("PROMOTION_EXPANDED_HULL");
        let mut ship = |ai| {
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_GALLEON"), 1, 5, Some(ai), None);
            g.unit_set_experience(u, 10, -1);
            g.unit_test_promotion_ready(u);
            (u, best_promotion(&g, u) == Some(hull), promotion_value(&g, u, hull))
        };
        assert_eq!(ship(UnitAIType::UNITAI_ATTACK_SEA).1, false);
        let (transport, takes, value) = ship(UnitAIType::UNITAI_ASSAULT_SEA);
        assert!(takes && value == 50, "{value}");
        let room = g.units[transport].cargo_capacity;
        g.unit_set_has_promotion(transport, hull, true);
        assert_eq!(g.units[transport].cargo_capacity, room + 1);
        assert!(promotion_value(&g, transport, d.t::<PromotionType>("PROMOTION_COMBAT1")) < 50);
    }

    /// A Goblin of the Clan's line upgrades to the Clan's Wolf Rider in anyone's hands, not to its
    /// owner's Horseman, which the rules refuse.
    #[test]
    fn a_foreign_lines_unit_upgrades_along_its_own_line() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_BANNOR"]);
        let us = PlayerId(0);
        g.player_init_city(us, 4, 5, true, true);
        let team = g.players[us].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_HORSEBACK_RIDING"), true, Some(us), false, false);
        g.players[us].gold = 100_000;
        let goblin = g.player_init_unit(us, d.t::<UnitType>("UNIT_GOBLIN"), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let rider = d.t::<UnitType>("UNIT_WOLF_RIDER");
        assert!(g.unit_can_upgrade(goblin, Some(rider), false));
        upkeep(&mut g, goblin);
        assert!(g.players[us].units.iter().any(|&u| g.units[u].unit_type == rider));
    }

    /// The strongest upgrade costs more than the reserve lets go (a Repentant Angel past the limit
    /// of four costs five times its price): the unit takes the strongest of those it can pay for.
    #[test]
    fn an_upgrade_past_the_reserve_does_not_hide_a_cheap_one() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_MERCURIANS"]);
        let us = PlayerId(0);
        g.player_init_city(us, 4, 5, true, true);
        let team = g.players[us].team;
        for t in ["TECH_IRON_WORKING", "TECH_HORSEBACK_RIDING", "TECH_FANATICISM"] {
            g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(us), false, false);
        }
        let (repentant, seraph) = (d.t::<UnitType>("UNIT_REPENTANT_ANGEL"), d.t::<UnitType>("UNIT_SERAPH"));
        for _ in 0..4 {
            g.player_init_unit(us, repentant, 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let angel = g.player_init_unit(us, d.t::<UnitType>("UNIT_ANGEL"), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.units[angel].level = 4;
        let (dear, cheap) = (g.unit_upgrade_price(angel, repentant), g.unit_upgrade_price(angel, seraph));
        g.players[us].gold = dear + 1;
        assert!(dear + 1 - cheap >= 2 * 23, "the Seraph leaves the reserve: {dear} and {cheap}");
        assert!(g.unit_can_upgrade(angel, Some(repentant), false) && g.unit_can_upgrade(angel, Some(seraph), false));
        upkeep(&mut g, angel);
        assert_eq!(g.players[us].units.iter().filter(|&&u| g.units[u].unit_type == repentant).count(), 4);
        assert_eq!(g.players[us].units.iter().filter(|&&u| g.units[u].unit_type == seraph).count(), 1);
    }

    /// The gold of the Khazad's vault level is kept once, not twice as a field unit's reserve is:
    /// what the treasury holds above it pays for a soldier's upgrade.
    #[test]
    fn the_vaults_gold_is_kept_once_by_an_upgrade() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_KHAZAD"]);
        let us = PlayerId(0);
        let c = g.player_init_city(us, 4, 5, true, true);
        g.team_set_has_tech(g.players[us].team, d.t::<TechType>("TECH_BRONZE_WORKING"), true, Some(us), false, false);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TRAINING_YARD"), 1);
        let axeman = d.civ_unit(g.player_get_civilization_type(us).unwrap(), d.t::<UnitClassType>("UNITCLASS_AXEMAN")).unwrap();
        let warrior = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        // One city: from 500 gold the vault overflows, the highest level.
        let enough = 500 + g.unit_upgrade_price(warrior, axeman) + 2 * crate::ext::upgrade_reserve(&g, us, 23);
        g.players[us].gold = enough - 1;
        assert_eq!(crate::ext::gold_floor(&g, us), 500);
        assert!(g.unit_can_upgrade(warrior, Some(axeman), false));
        upkeep(&mut g, warrior);
        assert!(g.units.contains(warrior), "a coin short of the reserve");
        g.players[us].gold = enough;
        upkeep(&mut g, warrior);
        assert!(g.players[us].units.iter().any(|&u| g.units[u].unit_type == axeman));
        assert!(g.players[us].gold >= 500, "the vault still overflows");
    }

    /// A Kuriotate Frigate stays a warship: the Airship it may become is a land transport the AI
    /// does not use.
    #[test]
    fn a_frigate_does_not_become_an_airship() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_KURIOTATES"]);
        let us = PlayerId(0);
        let c = g.player_init_city(us, 2, 5, true, true);
        let team = g.players[us].team;
        for t in ["TECH_OPTICS", "TECH_ENGINEERING", "TECH_ASTRONOMY"] {
            g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(us), false, false);
        }
        g.city_change_num_bonuses(c, d.t::<BonusType>("BONUS_IRON"), 1);
        g.players[us].gold = 100_000;
        let (frigate, airship) = (d.t::<UnitType>("UNIT_FRIGATE"), d.t::<UnitType>("UNIT_AIRSHIP"));
        let ship = g.player_init_unit(us, frigate, 2, 5, Some(UnitAIType::UNITAI_ATTACK_SEA), None);
        assert!(g.unit_can_upgrade(ship, Some(airship), false), "the rules allow it");
        upkeep(&mut g, ship);
        assert!(g.units.contains(ship) && g.units[ship].unit_type == frigate);
        assert!(!g.players[us].units.iter().any(|&u| g.units[u].unit_type == airship));
    }

    /// A missionary sets out for a city of ours 12 plots away without a road, which production trains him
    /// for, and for a city before an outpost.
    #[test]
    fn a_missionary_sets_out_for_a_far_city() {
        let d = ffh_data::global();
        let us = PlayerId(0);
        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let home = g.player_init_city(us, 3, 5, true, true);
        let far = g.player_init_city(us, 16, 5, true, true);
        let outpost = g.player_init_city(us, 6, 8, true, true);
        g.cities[outpost].outpost = true;
        g.city_set_has_religion(home, order, true, false, false);
        assert_eq!(crate::production::cities_to_convert(&g, home, order), [far]);
        g.players[us].turn_active = true;
        let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_DISCIPLE_THE_ORDER"), 3, 5, Some(UnitAIType::UNITAI_MISSIONARY), None);
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, us);
        missionary(&mut g, &mut v, grp, u);
        assert!(v.is_claimed(g.city_plot(far)));
        assert!(g.units[u].x > 3, "on his way");
    }
}
