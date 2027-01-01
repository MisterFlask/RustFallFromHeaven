//! Automated groups of human players (`Controller::update_automated_group`): C++
//! `CvSelectionGroupAI::AI_update` for a human group the AI moves, with the automation branch of
//! `CvUnitAI::AI_update`. Two kinds of group come here:
//!
//! * **Automated** (`COMMAND_AUTOMATE`): `AUTOMATE_BUILD` (workers and work boats improve the
//!   empire), `AUTOMATE_NETWORK` (roads and resource connections only), `AUTOMATE_CITY` (the
//!   plots of the worker's city), `AUTOMATE_EXPLORE` (land and sea explorers), `AUTOMATE_RELIGION`
//!   (missionaries spread their religion). Each reuses the AI's own routine (`workers`,
//!   `units::explore_step`, `naval::sea_explore_target`, `units::missionary`) with the
//!   automation's restrictions. FfH's `AUTOMATE_TERRAFORMING` (Python
//!   `AI_MageTurn`) is not ported: such a group skips its turn.
//! * **FfH AI-controlled** (a unit with an `bAIControl` promotion, e.g. enraged): Sephi's block
//!   of `CvUnitAI::AI_update` -- a stack lets the unit go (`joinGroup(NULL)`), and it attacks
//!   what it can reach (`AI_anyAttack`, `AI_barbAttackMove`: the AI's barbarian routine). A
//!   unit that cannot attack (defensive-only, or of attack 0) is never AI-controlled
//!   (`Game::unit_is_ai_control`).
//!
//! As the C++ loop does (`while (readyToMove())`), the group gets decisions until it has orders,
//! and it never leaves ready: `MISSION_SKIP` is the fallback. The return value is C++'s: the group
//! is busy (a mission under way), so the human's `AI_unitUpdate` waits for the next slice. The AI
//! players never come here: their groups are played by `units::play`.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::units::{alive, move_to, nearest_city, skip};
use crate::view::View;
use crate::Ai;

/// Most decisions in one call (C++ gives up after 100 and finishes the head's moves).
const MAX_DECISIONS: usize = 8;

/// `Controller::update_automated_group` of the AI: moves human group `grp` if the AI controls
/// it. True when the group is busy afterwards.
pub fn update(_ai: &Ai, g: &mut Game, grp: GroupId) -> bool {
    if !alive(g, grp) {
        return false;
    }
    // FfH: `if (!AI_isControlled() && !isAIControl()) return false;`
    if !g.group_ai_is_controlled(grp) && !g.group_is_ai_control(grp) {
        return false;
    }
    if g.groups[grp].force_update {
        // isForceUpdate: the group re-plans (CvSelectionGroup::doTurn sets it each turn for a
        // group not on a mission), and a stack attack in progress is cancelled.
        g.group_clear_mission_queue(grp);
        g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        g.groups[grp].force_update = false;
        g.groups[grp].ai_group_attack = false;
    }
    let owner = g.groups[grp].owner;
    let mut view: Option<View> = None;
    for _ in 0..MAX_DECISIONS {
        if !alive(g, grp) || !g.group_ready_to_move(grp, false) {
            break;
        }
        let Some(head) = g.group_get_head_unit(grp) else { break };
        if g.units[head].death_delay {
            break;
        }
        if view.is_none() {
            view = Some(View::new(g, owner));
        }
        let v = view.as_mut().expect("built above");
        let wait = act(g, v, grp, head);
        crate::trace!(g, owner, "automated group {:?} ({:?}) at {:?}: missions {:?}, activity {:?}, wait {}", grp, g.groups.get(grp).and_then(|x| x.automate_type), g.map.xy(g.unit_plot(head)), g.groups.get(grp).map(|x| x.mission_queue.iter().map(|m| m.mission_type).collect::<Vec<_>>()), g.groups.get(grp).map(|x| x.activity_type), wait);
        if !alive(g, grp) || g.group_do_delayed_death(grp) {
            return true;
        }
        if wait {
            break;
        }
    }
    // Never left ready: the turn of a group the AI still moves (not the rest of a stack an
    // AI-controlled unit left) ends with a mission, else its moves end (C++'s last resort,
    // `finishMoves`).
    if alive(g, grp) && (g.group_ai_is_controlled(grp) || g.group_is_ai_control(grp)) && g.group_ready_to_move(grp, true) {
        if g.groups[grp].mission_queue.is_empty() {
            skip(g, grp);
        }
        if alive(g, grp) && g.group_ready_to_move(grp, true) {
            for u in g.groups[grp].units.clone() {
                if g.units.contains(u) {
                    g.unit_finish_moves(u);
                }
            }
        }
    }
    alive(g, grp) && (g.group_is_busy(grp) || g.group_is_cargo_busy(grp))
}

/// One decision for the group of `head` (C++ `CvUnitAI::AI_update` for an AI-moved human
/// group). True: stop for this slice (the group was split, or is no longer automated).
fn act(g: &mut Game, v: &mut View, grp: GroupId, head: UnitId) -> bool {
    // FfH (Kael): a unit that can neither move nor attack into any plot around it skips.
    let here = g.unit_plot(head);
    let (x, y) = g.map.xy(here);
    let can_step = (-1..=1).any(|dx| (-1..=1).any(|dy| g.plot_xy(x, y, dx, dy).is_some_and(|q| g.unit_can_move_or_attack_into(head, q, false))));
    if !can_step {
        skip(g, grp);
        return false;
    }
    // A land unit at sea waits for its ship.
    if g.unit_get_domain_type(head) == DomainType::DOMAIN_LAND && g.plot_is_water(here) && !g.unit_can_move_all_terrain(head) {
        skip(g, grp);
        return false;
    }

    // FfH AI control (Sephi's BUGFIX block).
    if g.unit_is_ai_control(head) {
        if g.groups[grp].units.len() > 1 {
            g.unit_join_group(head, None, false);
            return true;
        }
        // AI_anyAttack(3, 0), AI_anyAttack(10, 0), AI_barbAttackMove.
        crate::units::barbarian(g, v, grp, head);
        return false;
    }
    let Some(automate) = g.groups[grp].automate_type else {
        // AI-controlled through another unit of the stack: those units leave it, and the rest
        // is the human's again.
        for u in g.groups[grp].units.clone() {
            if g.units.contains(u) && g.unit_is_ai_control(u) {
                g.unit_join_group(u, None, false);
            }
        }
        return true;
    };

    let ai_type = g.units[head].ai_type;
    match automate {
        AutomateType::AUTOMATE_BUILD => match ai_type {
            Some(UnitAIType::UNITAI_WORKER) => worker(g, v, grp, head, Restrict::None),
            Some(UnitAIType::UNITAI_WORKER_SEA) => crate::workers::worker(g, v, grp, head, true),
            _ => skip(g, grp),
        },
        AutomateType::AUTOMATE_NETWORK => worker(g, v, grp, head, Restrict::Network),
        AutomateType::AUTOMATE_CITY => {
            // The city whose plot the worker stands on, else the nearest (C++ `findCity`).
            let p = v.p;
            let city = g.map.plots[here].working_city.filter(|&c| g.map.plots[here].owner == Some(p) && g.cities[c].owner == p).or_else(|| nearest_city(g, p, here));
            match city {
                Some(c) => worker(g, v, grp, head, Restrict::City(c)),
                None => skip(g, grp),
            }
        }
        AutomateType::AUTOMATE_EXPLORE => explore(g, v, grp, head),
        AutomateType::AUTOMATE_RELIGION => {
            if ai_type == Some(UnitAIType::UNITAI_MISSIONARY) {
                crate::units::missionary(g, v, grp, head);
            } else {
                skip(g, grp);
            }
        }
        // AUTOMATE_TERRAFORMING: FfH's Python terraformer (AI_MageTurn) is not ported.
        _ => skip(g, grp),
    }
    // "if no longer automated, then we want to bail"
    !alive(g, grp) || !g.group_is_automated(grp)
}

/// What an automated worker may build.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Restrict {
    /// AUTOMATE_BUILD: anything the AI's workers would.
    None,
    /// AUTOMATE_NETWORK: routes, and improvements that connect a resource.
    Network,
    /// AUTOMATE_CITY: the plots this city works (and roads among them).
    City(CityId),
}

fn worker(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, restrict: Restrict) {
    let team = v.team;
    crate::workers::worker_with(g, v, grp, u, false, &|g: &Game, q: PlotIdx, b: BuildType| allows(g, team, restrict, q, b));
}

/// Whether automated workers of `team` under `restrict` may build `b` on plot `q`.
fn allows(g: &Game, team: TeamId, restrict: Restrict, q: PlotIdx, b: BuildType) -> bool {
    let info = &g.d.builds[b];
    match restrict {
        Restrict::None => true,
        Restrict::Network => {
            (info.route.is_some() && info.improvement.is_none())
                // (A resource the team has not revealed stays its secret.)
                || g.plot_get_bonus_type(q, Some(team)).is_some_and(|bonus| info.improvement.is_some_and(|imp| g.d.improvements[imp].improvement_bonus[bonus].bonus_trade))
        }
        Restrict::City(c) => g.map.plots[q].working_city == Some(c),
    }
}

/// The mission AI that holds an automated explorer's goal between its turns (the group's mission AI
/// plot, saved with the game): a move ends each turn, so its mission does not tell.
const GOAL_TAG: MissionAIType = MissionAIType::MISSIONAI_EXPLORE;

/// The goals of player `p`'s automated explorers other than group `grp`.
fn others_goals(g: &Game, p: PlayerId, grp: GroupId) -> Vec<PlotIdx> {
    let explores = |o: GroupId| o != grp && alive(g, o) && g.groups[o].automate_type == Some(AutomateType::AUTOMATE_EXPLORE) && g.groups[o].ai_mission_ai_type == Some(GOAL_TAG);
    g.players[p].groups.iter().copied().filter(|&o| explores(o)).filter_map(|o| g.group_ai_get_mission_ai_plot(o)).collect()
}

/// AUTOMATE_EXPLORE (C++ `AI_exploreMove` / `AI_exploreSeaMove` for a human: no attacks): the
/// AI's next exploration goal that no other automated explorer of the player has, on land one turn
/// at a time as the AI's own explorers go (`units::explore_step`), ending no turn where an enemy can
/// strike unless it stands in such danger already and has no city to go to; with nothing left to
/// explore, home to a city, where it waits a turn and looks again (the group stays automated).
fn explore(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let here = g.unit_plot(u);
    v.claimed.extend(others_goals(g, v.p, grp));
    let domain = g.unit_get_domain_type(u);
    if domain == DomainType::DOMAIN_SEA {
        match crate::naval::sea_explore_target(g, v, u) {
            Some(q) => {
                v.claimed.push(q);
                move_to(g, grp, q, 0);
                rest(g, grp);
                tag_goal(g, grp, q);
            }
            None => crate::naval::port(g, v.p, grp, here),
        }
        return;
    }
    let bound = if domain == DomainType::DOMAIN_LAND { crate::units::explore_step(g, v, grp, u) } else { None };
    // (A step into an enemy or its reach: none is better.)
    let safe = |step: PlotIdx| v.danger_at(step) == 0 && !g.plot_is_visible_enemy_unit_for_unit(step, u);
    match bound {
        Some((goal, step)) if step != here && safe(step) => {
            crate::units::explore_move(g, grp, step);
            tag_goal(g, grp, goal);
        }
        Some((goal, _)) if v.danger_at(here) == 0 => {
            rest(g, grp);
            tag_goal(g, grp, goal);
        }
        _ => {
            crate::units::walk_to_a_city(g, grp, here);
            crate::units::end_move(g, grp);
        }
    }
}

/// The group's turn ends if it is still ready.
fn rest(g: &mut Game, grp: GroupId) {
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
}

/// Marks `goal` as what explorer group `grp` is on its way to ([`GOAL_TAG`]). (After its orders:
/// every mission pushed clears the mark.)
fn tag_goal(g: &mut Game, grp: GroupId, goal: PlotIdx) {
    if alive(g, grp) {
        g.group_ai_set_mission_ai(grp, Some(GOAL_TAG), Some(goal), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const US: PlayerId = PlayerId(0);

    /// A human's city at (3, 5), the land from column `dark` on unrevealed, and `n` Scouts set to explore
    /// at (8, 5).
    fn scouts(n: usize, dark: i32) -> (Game, Vec<UnitId>) {
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        g.player_init_city(US, 3, 5, true, true);
        let team = g.players[US].team;
        let scouts: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(US, g.d.t::<UnitType>("UNIT_SCOUT"), 8, 5, Some(UnitAIType::UNITAI_EXPLORE), None)).collect();
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.map.xy(q).0 >= dark && !g.plot_is_water(q) {
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
        g.players[US].human = true;
        g.players[US].turn_active = true;
        for &u in &scouts {
            let grp = g.units[u].group.unwrap();
            g.groups[grp].automate_type = Some(AutomateType::AUTOMATE_EXPLORE);
        }
        (g, scouts)
    }

    /// The Scout's turn, with all its moves.
    fn turn(g: &mut Game, u: UnitId) -> GroupId {
        let grp = g.units[u].group.unwrap();
        g.units[u].moves = 0;
        g.groups[grp].mission_timer = 0;
        g.groups[grp].force_update = true;
        update(&Ai::new(), g, grp);
        g.units[u].group.unwrap()
    }

    fn goal(g: &Game, grp: GroupId) -> Option<PlotIdx> {
        (g.groups[grp].ai_mission_ai_type == Some(GOAL_TAG)).then(|| g.group_ai_get_mission_ai_plot(grp)).flatten()
    }

    /// An automated Scout with a goal some turns away keeps no orders for the next turns: when an enemy
    /// shows up beside the way, it plans again and does not end its turn in the enemy's reach.
    #[test]
    fn an_automated_scout_goes_a_turn_at_a_time() {
        let (mut g, scouts) = scouts(1, 15);
        let u = scouts[0];
        let grp = turn(&mut g, u);
        let x = g.units[u].x;
        assert!(x > 8 && x < 14, "on its way, at {x}");
        assert!(g.groups[grp].mission_queue.is_empty());
        assert!(goal(&g, grp).is_some_and(|q| g.map.xy(q).0 > x));
        let (a, b) = (g.players[US].team, g.players[PlayerId(1)].team);
        g.team_declare_war(a, b, true, None);
        // (Two moves ahead of it.)
        g.player_init_unit(PlayerId(1), g.d.t::<UnitType>("UNIT_AXEMAN"), x + 3, g.units[u].y, Some(UnitAIType::UNITAI_ATTACK), None);
        for _ in 0..3 {
            let grp = turn(&mut g, u);
            assert_eq!(View::new(&g, US).danger_at(g.unit_plot(u)), 0, "at ({}, {})", g.units[u].x, g.units[u].y);
            assert!(g.groups[grp].mission_queue.iter().all(|m| m.mission_type != MissionType::MISSION_MOVE_TO));
            assert!(g.group_is_automated(grp));
        }
    }

    /// Two automated Scouts of one plot go to different goals.
    #[test]
    fn automated_scouts_share_the_goals_out() {
        let (mut g, scouts) = scouts(2, 15);
        let goals: Vec<Option<PlotIdx>> = scouts.iter().map(|&u| turn(&mut g, u)).collect::<Vec<_>>().into_iter().map(|grp| goal(&g, grp)).collect();
        assert!(goals.iter().all(|q| q.is_some()) && goals[0] != goals[1], "{goals:?}");
    }

    /// A worker that only connects resources builds no mine on iron its player does not know of.
    #[test]
    fn a_network_worker_does_not_give_away_hidden_iron() {
        let mut g = crate::testkit::one_landmass_game(4);
        let d = g.d;
        let team = g.players[US].team;
        let q = g.map.plot_xy(6, 5).unwrap();
        let iron = d.t::<BonusType>("BONUS_IRON");
        g.map.plots[q].bonus_type = Some(iron);
        let reveals = d.bonuses[iron].tech_reveal.unwrap();
        for known in [false, true] {
            g.team_set_has_tech(team, reveals, known, Some(US), false, false);
            assert_eq!(allows(&g, team, Restrict::Network, q, d.t("BUILD_MINE")), known);
            assert!(allows(&g, team, Restrict::Network, q, d.t("BUILD_ROAD")));
        }
    }
}
