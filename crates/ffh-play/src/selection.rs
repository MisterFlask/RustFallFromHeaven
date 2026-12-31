//! The exe's unit selection (`gDLL->getInterfaceIFace()->getSelectionList()`): the units a
//! command acts on. The exe checks an action against the selection list before sending it
//! (`CvGame::canHandleAction`), and the selection list is itself a `CvSelectionGroup` holding the
//! selected units (not the units' own group, unless it mirrors one). These are ports of the
//! `CvSelectionGroup` checks the exe runs on that list, over a unit slice:
//! `canStartMission`, `canDoCommand`, `canEverDoCommand`, `isBusy`, `getBestBuildRoute`.
//!
//! The interface list never runs missions, so its mission timer is 0: it is busy only while a
//! selected unit fights.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// `mirrorsSelectionGroup`: the selection is exactly one group's units.
pub fn mirrors_group(g: &Game, units: &[UnitId]) -> Option<GroupId> {
    let grp = g.units[*units.first()?].group?;
    let members = &g.groups.get(grp)?.units;
    (members.len() == units.len() && units.iter().all(|&u| g.units[u].group == Some(grp))).then_some(grp)
}

/// The parties an order to the human `h`'s selection `units` (on one plot) goes to, each with its
/// own copy of the order: an order never merges armies or groups, nor ends one (docs/ARMIES.md,
/// "Orders to several"). Every unit is in one party.
///
/// * The selected part of each army (Military State), and each group of two or more units selected
///   whole, is a party. A group is whole too when only its heroes' companions are left out.
/// * Units picked out of groups are one party: they leave together as a new group.
/// * Soldiers in no group (alone on the plot, or in a garrison) go with the one group selected,
///   else with the units picked out, else together. So reinforcements never need a merge order.
/// * The others (heroes, workers, summons) go with the party they move with or whose squad they
///   are in, else with the first army, else the first party.
///
/// Units of the sea and of the land together, or units aboard, are one party, as Civ4 has them.
pub fn parties(g: &Game, h: PlayerId, units: &[UnitId]) -> Vec<Vec<UnitId>> {
    let Some(&first) = units.first() else { return Vec::new() };
    let domain = g.unit_get_domain_type(first);
    if units.len() == 1 || units.iter().any(|&u| g.unit_is_cargo(u) || g.unit_get_domain_type(u) != domain) {
        return vec![units.to_vec()];
    }
    let crews: Vec<UnitId> = g.squad_layouts_at(h, plot(g, units)).iter().filter(|l| g.squad_hero(l).is_some()).flat_map(|l| l.units()).map(|(u, _)| u).collect();
    // (An army or group and its party, then whether it is an army.)
    let mut bodies: Vec<(ArmyId, Vec<UnitId>, bool)> = Vec::new();
    let (mut picked, mut alone, mut others) = (Vec::new(), Vec::new(), Vec::new());
    for &u in units {
        if g.unit_army_domain(u).is_none() {
            others.push(u);
            continue;
        }
        let Some(a) = g.units[u].army.filter(|&a| g.armies.contains(a)) else {
            alone.push(u);
            continue;
        };
        let members = g.army_units(a);
        let army = g.armies[a].commissioned;
        if !army && members.len() == 1 {
            alone.push(u);
        } else if army || members.iter().all(|m| units.contains(m) || crews.contains(m)) {
            match bodies.iter_mut().find(|(b, ..)| *b == a) {
                Some((_, party, _)) => party.push(u),
                None => bodies.push((a, vec![u], army)),
            }
        } else {
            picked.push(u);
        }
    }
    let groups = bodies.iter().filter(|(.., army)| !army).count();
    if groups == 1 {
        let (_, party, _) = bodies.iter_mut().find(|(.., army)| !army).expect("counted");
        party.append(&mut alone);
    }
    picked.append(&mut alone);
    // Armies first: what has no party of its own goes with the first.
    bodies.sort_by_key(|(.., army)| !army);
    let mut out: Vec<Vec<UnitId>> = bodies.into_iter().map(|(_, party, _)| party).collect();
    if !picked.is_empty() {
        out.push(picked);
    }
    let soldiers = out.clone();
    for u in others {
        let with = |f: &dyn Fn(UnitId) -> bool| soldiers.iter().position(|party| party.iter().any(|&s| f(s)));
        let i = with(&|s| g.units[s].group == g.units[u].group).or_else(|| with(&|s| g.units[u].squad.is_some() && g.units[s].squad == g.units[u].squad)).unwrap_or(0);
        match out.get_mut(i) {
            Some(party) => party.push(u),
            None => out.push(vec![u]),
        }
    }
    out
}

/// The party of `parties` that attacks plot `to` when all of them are ordered there: the one with
/// the strongest squad, as the battle plan of the whole selection opens on (the first if none can
/// fight a battle).
pub fn attacking_party(g: &Game, h: PlayerId, parties: &[Vec<UnitId>], to: PlotIdx) -> usize {
    use ffh_core::engagement::{HitCtx, Side, WarTest};
    let from = plot(g, &parties[0]);
    let ctx = HitCtx::new(from, to);
    let pool = g.engage_attackers(h, from, to, WarTest::AtWar);
    let mut lines = g.engage_attacking_squads(from, &pool, &ctx);
    let party = |u: UnitId| parties.iter().position(|p| p.contains(&u));
    lines.retain(|l| l.places.iter().any(|p| party(p.unit).is_some()));
    g.engage_strongest_squad(&lines, Side::Attacker, &ctx).and_then(|i| lines[i].places.iter().find_map(|p| party(p.unit))).unwrap_or(0)
}

/// The selection's plot (its head unit's).
pub fn plot(g: &Game, units: &[UnitId]) -> PlotIdx {
    g.unit_plot(units[0])
}

/// `CvSelectionGroup::isBusy` of the interface list.
pub fn is_busy(g: &Game, units: &[UnitId]) -> bool {
    units.iter().any(|&u| g.unit_is_combat(u))
}

/// `CvSelectionGroup::getBestBuildRoute` over the selection.
fn best_build_route(g: &Game, units: &[UnitId], plot: PlotIdx) -> Option<RouteType> {
    let d = g.d;
    let mut best_value = 0;
    let mut best_route = None;
    for &u in units {
        for build in d.builds.keys() {
            if let Some(route) = d.builds[build].route {
                if g.unit_can_build(u, plot, build, false) {
                    let value = d.routes[route].value;
                    if value > best_value {
                        best_value = value;
                        best_route = Some(route);
                    }
                }
            }
        }
    }
    best_route
}

/// Missions a player can push (the others are engine-internal: combat, death, animations).
/// `MISSION_MOVE_TO_UNIT` is AI-only: its mission info is not `bVisible`, has no hotkey and no
/// interface mode, so the exe has no action that sends it (accepting it would also let a client
/// follow, and probe for, foreign units it cannot see).
pub fn is_player_mission(m: MissionType) -> bool {
    m.idx() < MissionType::MISSION_DIE_ANIMATION.idx() && m != MissionType::MISSION_MOVE_TO_UNIT
}

/// `CvSelectionGroup::canStartMission(eMission, iData1, iData2, pPlot, bTestVisible)` over the
/// selection. `mission` must satisfy [`is_player_mission`] and its data must be in range for
/// its type (`command::validate` checks both first).
pub fn can_start_mission(g: &Game, units: &[UnitId], mission: MissionType, data1: i32, data2: i32, plot: PlotIdx, test_visible: bool) -> bool {
    if is_busy(g, units) {
        return false;
    }
    let typed = |n: usize| (data1 >= 0 && (data1 as usize) < n).then_some(data1 as usize);
    for &u in units {
        // This game's (docs/NAVAL.md, 3.2): in boats a unit moves, waits or sleeps, as the rules'
        // group check says.
        if g.unit_in_boats_at(u, plot) && !ffh_core::naval::mission_allowed_in_boats(mission) {
            continue;
        }
        let ok = match mission {
            MissionType::MISSION_MOVE_TO => !g.plot_at(plot, data1, data2),
            MissionType::MISSION_ROUTE_TO => !g.plot_at(plot, data1, data2) || best_build_route(g, units, plot).is_some(),
            MissionType::MISSION_SKIP => g.unit_can_hold(u, plot),
            MissionType::MISSION_SLEEP => g.unit_can_sleep(u, plot),
            MissionType::MISSION_FORTIFY => g.unit_can_fortify(u, plot),
            MissionType::MISSION_AIRPATROL => g.unit_can_air_patrol(u, plot),
            MissionType::MISSION_SEAPATROL => g.unit_can_sea_patrol(u, plot),
            MissionType::MISSION_HEAL => g.unit_can_heal(u, plot),
            MissionType::MISSION_SENTRY => g.unit_can_sentry(u, plot),
            MissionType::MISSION_AIRLIFT => g.unit_can_airlift_at(u, plot, data1, data2),
            MissionType::MISSION_NUKE => g.unit_can_nuke_at(u, plot, data1, data2),
            MissionType::MISSION_RECON => g.unit_can_recon_at(u, plot, data1, data2),
            MissionType::MISSION_PARADROP => g.unit_can_paradrop_at(u, plot, data1, data2),
            MissionType::MISSION_AIRBOMB => g.unit_can_air_bomb_at(u, plot, data1, data2),
            MissionType::MISSION_BOMBARD => g.unit_can_bombard(u, plot),
            MissionType::MISSION_RANGE_ATTACK => g.unit_can_range_strike_at(u, plot, data1, data2),
            MissionType::MISSION_PLUNDER => g.unit_can_plunder(u, plot, test_visible),
            MissionType::MISSION_PILLAGE => g.unit_can_pillage(u, plot),
            MissionType::MISSION_SABOTAGE => g.unit_can_sabotage(u, plot, test_visible),
            MissionType::MISSION_DESTROY => g.unit_can_destroy(u, plot, test_visible),
            MissionType::MISSION_STEAL_PLANS => g.unit_can_steal_plans(u, plot, test_visible),
            // This game's outposts (docs/NAVAL.md, 9.2): data1 FOUND_OUTPOST founds one.
            MissionType::MISSION_FOUND if data1 == ffh_core::outposts::FOUND_OUTPOST => g.unit_can_found_outpost(u, plot, test_visible),
            MissionType::MISSION_FOUND => g.unit_can_found(u, plot, test_visible),
            MissionType::MISSION_SPREAD => g.unit_can_spread(u, plot, typed(g.d.religions.len()).map(ReligionType::from_usize), test_visible),
            MissionType::MISSION_SPREAD_CORPORATION => {
                g.unit_can_spread_corporation(u, plot, typed(g.d.corporations.len()).map(CorporationType::from_usize), test_visible)
            }
            MissionType::MISSION_JOIN => g.unit_can_join(u, plot, typed(g.d.specialists.len()).map(SpecialistType::from_usize)),
            MissionType::MISSION_CONSTRUCT => g.unit_can_construct(u, plot, typed(g.d.buildings.len()).map(BuildingType::from_usize), test_visible),
            MissionType::MISSION_DISCOVER => g.unit_can_discover(u, plot),
            MissionType::MISSION_HURRY => g.unit_can_hurry(u, plot, test_visible),
            MissionType::MISSION_TRADE => g.unit_can_trade(u, plot, test_visible),
            MissionType::MISSION_GREAT_WORK => g.unit_can_great_work(u, plot),
            // "this means to play the animation only"
            MissionType::MISSION_GOLDEN_AGE => data1 != -1 || g.unit_can_golden_age(u, plot, test_visible),
            MissionType::MISSION_BUILD => typed(g.d.builds.len()).is_some_and(|b| g.unit_can_build(u, plot, BuildType::from_usize(b), test_visible)),
            MissionType::MISSION_LEAD => g.unit_can_lead(u, plot, (data1 >= 0).then_some(UnitId(data1 as u32))) != 0,
            _ => false,
        };
        if ok {
            return true;
        }
    }
    false
}

/// `CvSelectionGroup::canEverDoCommand` over the selection.
pub fn can_ever_do_command(g: &Game, units: &[UnitId], command: CommandType) -> bool {
    if command == CommandType::COMMAND_LOAD {
        let plot = plot(g, units);
        return g.map.plots[plot].units.iter().any(|&u| !g.unit_is_full(u));
    }
    if command == CommandType::COMMAND_UNLOAD {
        return units.iter().any(|&u| g.unit_is_cargo(u));
    }
    true
}

/// `CvSelectionGroup::canDoCommand(eCommand, iData1, iData2, bTestVisible)` over the selection.
pub fn can_do_command(g: &Game, units: &[UnitId], command: CommandType, data1: i32, data2: i32, test_visible: bool) -> bool {
    if is_busy(g, units) || !can_ever_do_command(g, units, command) {
        return false;
    }
    // Military State (docs/MUSTER.md, section 8): the rules promote a commissioned army's
    // soldiers, while arcane casters and heroes keep hand-picked promotions. A mixed selection
    // (such as a commissioned army holding a mage) still offers promotions for its manual units.
    if command == CommandType::COMMAND_PROMOTION {
        return units.iter().any(|&u| !g.unit_promotion_is_automatic(u) && g.unit_can_do_command(u, command, data1, data2, test_visible, false));
    }
    units.iter().any(|&u| g.unit_can_do_command(u, command, data1, data2, test_visible, false))
}

/// The transports `launchLoadUnitPopup` offers: units on the selection's plot the selection
/// can load into (`canDoCommand(COMMAND_LOAD_UNIT, owner, id)`), in plot order.
pub fn load_targets(g: &Game, units: &[UnitId]) -> Vec<UnitId> {
    let plot = plot(g, units);
    g.map.plots[plot]
        .units
        .iter()
        .copied()
        .filter(|&t| can_do_command(g, units, CommandType::COMMAND_LOAD_UNIT, g.units[t].owner.i(), t.0 as i32, false))
        .collect()
}

/// The exe's interface modes that pick a plot (`CIV4InterfaceModeInfos.xml` with a mission):
/// the action button sets the mode, and the plot the player clicks completes it. GO_TO_TYPE and
/// GO_TO_ALL are GO_TO after selecting the plot's units of the type, or all of them: a client
/// makes that selection itself.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InterfaceMode {
    GoTo,
    RouteTo,
    Airlift,
    Nuke,
    Recon,
    Paradrop,
    AirBomb,
    RangeAttack,
    AirStrike,
    Rebase,
}

impl InterfaceMode {
    pub const ALL: [InterfaceMode; 10] = [
        InterfaceMode::GoTo,
        InterfaceMode::RouteTo,
        InterfaceMode::Airlift,
        InterfaceMode::Nuke,
        InterfaceMode::Recon,
        InterfaceMode::Paradrop,
        InterfaceMode::AirBomb,
        InterfaceMode::RangeAttack,
        InterfaceMode::AirStrike,
        InterfaceMode::Rebase,
    ];

    /// The XML type name.
    pub fn name(self) -> &'static str {
        match self {
            InterfaceMode::GoTo => "INTERFACEMODE_GO_TO",
            InterfaceMode::RouteTo => "INTERFACEMODE_ROUTE_TO",
            InterfaceMode::Airlift => "INTERFACEMODE_AIRLIFT",
            InterfaceMode::Nuke => "INTERFACEMODE_NUKE",
            InterfaceMode::Recon => "INTERFACEMODE_RECON",
            InterfaceMode::Paradrop => "INTERFACEMODE_PARADROP",
            InterfaceMode::AirBomb => "INTERFACEMODE_AIRBOMB",
            InterfaceMode::RangeAttack => "INTERFACEMODE_RANGE_ATTACK",
            InterfaceMode::AirStrike => "INTERFACEMODE_AIRSTRIKE",
            InterfaceMode::Rebase => "INTERFACEMODE_REBASE",
        }
    }

    /// The mission the mode sends (its `<Mission>`; air strike and rebase move the air unit).
    pub fn mission(self) -> MissionType {
        match self {
            InterfaceMode::GoTo | InterfaceMode::AirStrike | InterfaceMode::Rebase => MissionType::MISSION_MOVE_TO,
            InterfaceMode::RouteTo => MissionType::MISSION_ROUTE_TO,
            InterfaceMode::Airlift => MissionType::MISSION_AIRLIFT,
            InterfaceMode::Nuke => MissionType::MISSION_NUKE,
            InterfaceMode::Recon => MissionType::MISSION_RECON,
            InterfaceMode::Paradrop => MissionType::MISSION_PARADROP,
            InterfaceMode::AirBomb => MissionType::MISSION_AIRBOMB,
            InterfaceMode::RangeAttack => MissionType::MISSION_RANGE_ATTACK,
        }
    }
}

/// `CvSelectionGroup::canDoInterfaceMode(eMode)` over the selection (CvSelectionGroup.cpp:1936):
/// whether the mode's action button shows (`canHandleAction` checks an interface-mode action with
/// this alone, so a shown button is enabled). GO_TO needs the selection's domain (its head's) to
/// be neither air nor immobile; ROUTE_TO a unit whose AI type is `UNITAI_WORKER` and that can
/// build a route; the others a unit that can do the mission at all, whatever the target.
pub fn can_do_interface_mode(g: &Game, units: &[UnitId], mode: InterfaceMode) -> bool {
    if is_busy(g, units) {
        return false;
    }
    let Some(&head) = units.first() else { return false };
    let domain = g.unit_get_domain_type(head);
    for &u in units {
        let plot = g.unit_plot(u);
        // In boats (docs/NAVAL.md, 3.2): only go-to.
        if mode != InterfaceMode::GoTo && g.unit_in_boats_at(u, plot) {
            continue;
        }
        let ok = match mode {
            InterfaceMode::GoTo => domain != DomainType::DOMAIN_AIR && domain != DomainType::DOMAIN_IMMOBILE,
            InterfaceMode::RouteTo => g.units[u].ai_type == Some(UnitAIType::UNITAI_WORKER) && g.unit_can_build_route(u),
            InterfaceMode::Airlift => g.unit_can_airlift(u, plot),
            InterfaceMode::Nuke => g.unit_can_nuke(u, plot),
            InterfaceMode::Recon => g.unit_can_recon(u, Some(plot)),
            InterfaceMode::Paradrop => g.unit_can_paradrop(u, plot),
            InterfaceMode::AirBomb => g.unit_can_air_bomb(u, plot),
            InterfaceMode::RangeAttack => g.unit_can_range_strike(u),
            InterfaceMode::AirStrike => g.unit_get_domain_type(u) == DomainType::DOMAIN_AIR && g.unit_can_air_attack(u),
            InterfaceMode::Rebase => g.unit_get_domain_type(u) == DomainType::DOMAIN_AIR,
        };
        if ok {
            return true;
        }
    }
    false
}

/// `CvSelectionGroup::canDoInterfaceModeAt(eMode, pPlot)` over the selection
/// (CvSelectionGroup.cpp:2063): whether the mode can target `target` (the exe greys the other
/// plots). GO_TO and ROUTE_TO take any plot.
pub fn can_do_interface_mode_at(g: &Game, units: &[UnitId], mode: InterfaceMode, target: PlotIdx) -> bool {
    let (x, y) = g.map.xy(target);
    for &u in units {
        let plot = g.unit_plot(u);
        let ok = match mode {
            InterfaceMode::GoTo | InterfaceMode::RouteTo => return true,
            InterfaceMode::Airlift => g.unit_can_airlift_at(u, plot, x, y),
            InterfaceMode::Nuke => g.unit_can_nuke_at(u, plot, x, y),
            InterfaceMode::Recon => g.unit_can_recon_at(u, plot, x, y),
            InterfaceMode::Paradrop => g.unit_can_paradrop_at(u, plot, x, y),
            InterfaceMode::AirBomb => g.unit_can_air_bomb_at(u, plot, x, y),
            InterfaceMode::RangeAttack => g.unit_can_range_strike_at(u, plot, x, y),
            InterfaceMode::AirStrike => g.unit_can_move_into(u, target, true, false, false),
            InterfaceMode::Rebase => g.unit_can_move_into(u, target, false, false, false),
        };
        if ok {
            return true;
        }
    }
    false
}
