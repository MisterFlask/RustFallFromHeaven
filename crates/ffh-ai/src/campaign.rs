//! Siege campaigns: coordinated multi-stack operations against enemy and barbarian cities.
//!
//! One operation per player at a time, recomputed every turn from the game state (nothing is
//! remembered outside `Game`, so a saved game resumed with a fresh controller plays on
//! identically):
//!
//! - **Target** (`choose_target`): at war (or preparing one), an enemy city; in peacetime, a
//!   barbarian city within 14 plots of ours; the best value (population, wonders, holy city,
//!   resources, a barbarian town near our cities) for its cost (the force it needs against what
//!   we see of its defenders, the distance). Every order of an operation carries its target as
//!   the group's mission AI (`MISSIONAI_ASSAULT`, saved with the game), and the city our stacks
//!   are committed to keeps its place while its force stays within reach: without that, stacks
//!   walked back and forth between two targets. A city none of our stacks and cities on its landmass
//!   has a way to ([`Ways`]: peaks, water, or a third team's closed land between) is no target.
//! - **Commitment**: against a civilization the stacks on the landmass worth their march
//!   ([`worth_the_march`]: the turns they walk against the turns they would fight, and how many stand nearer); against barbarians the
//!   nearest stacks until they hold twice the force the city needs.
//! - **Force** ([`crate::combat_sim::simulate`]): the strike played out in expected values with the rules' combat
//!   odds (fortification, city defense, first strikes) as it will be fought -- the attackers in
//!   the strike's own order, each against the defender the rules put up against it; every fight
//!   takes the defender's expected health and its chance to be alive down (a lost fight still
//!   wounds), collateral damage hits the other defenders. The force covers the city when every
//!   defender is 90% sure to be dead (70% once positioned); the city's defence grows its guards
//!   only, and siege engines count the HP their bombards take off the guards within a few turns
//!   ([`crate::combat_sim::guard_bombard`]). The same simulation, in the rules'
//!   group-attack order, decides every field attack (`military::field_go`).
//! - **Phases** ([`Phase`]): while the committed force falls short, stacks gather in the rally
//!   city (our city nearest the target that they have a way to, [`rally_city`]; against barbarians they stay where they are) and
//!   production builds what is missing ([`army_choice`]); once it covers the city, stacks march
//!   to an assembly plot two plots out (the best defensive ground), one turn at a time, step
//!   next to the city together from there when the force there covers it, and strike when the
//!   force next to it does: every committed stack there attacks
//!   in the same turn (`strike`), siege engines bombarding first, then collateral attackers,
//!   then units summoned for good (skeletons, free to replace: siege fodder), then the best odds
//!   (or the cheapest unit to lose), while the remaining force still covers
//!   the remaining defenders. The victor does not stay alone in the city: up to three more
//!   units follow it in. Stacks past gathering neither turn back for our cities in peril (the
//!   threat usually comes from their target) nor stop to heal just before the strike.
//! - **No hopeless camping**: a stack next to the target whose operation cannot strike steps
//!   back to the assembly plot (or the rally city while the force falls short); stacks not in
//!   the operation never campaign on their own (`military.rs` hunts only cities it can take).
//! - **Production** ([`army_choice`], one hook in `production.rs`): attackers and siege engines
//!   up to [`needed_force`], only attackers that can hurt the target's garrison.

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::telemetry::{Obj, Outcome, Prediction, HORIZON_THIS_TURN};
use ffh_data::*;

use crate::combat_sim::{covers, covers_sim, covers_with, fight, guard_bombard, simulate, visible_defenders, Order};
use crate::military::is_army_unit;
use crate::predict::ASSAULT_HORIZON;
use crate::production::{best_unit, Choice, Role};
use crate::units::{alive, skip};
use crate::view::{attack_power, View};

/// Operation phase (recomputed every turn).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The force falls short (or the war is not declared yet): gather in the rally city.
    Gather,
    /// March to the assembly plot two plots out and wait there for the others.
    March,
    /// The force at the assembly plot covers the city: step next to it together.
    StepIn,
    /// The force next to the city covers it: attack this turn.
    Strike,
}

/// One operation: a target city and the stacks committed to it.
#[derive(Clone, Debug)]
pub struct Op {
    pub city: CityId,
    pub plot: PlotIdx,
    /// A civ city (war) rather than a barbarian one.
    pub civ: bool,
    pub phase: Phase,
    /// Committed groups, nearest first.
    pub groups: Vec<GroupId>,
    /// Our city nearest the target (gathering point while the force falls short).
    pub rally: Option<PlotIdx>,
    /// Best defensive plot two plots from the target, on our side.
    pub assembly: Option<PlotIdx>,
    /// Plot next to the target the stacks step onto (next to the assembly plot).
    pub staging: Option<PlotIdx>,
    /// The strike of this turn has been made.
    pub struck: bool,
    /// At war with the target's owner (else we only prepare).
    pub at_war: bool,
    /// Units the target needs (estimate) and units committed.
    pub need: i32,
    pub have: i32,
    /// The strike phase comes from our casters alone: the adjacent ring takes the
    /// city with a reserve once they have cast, not without them. The strike casts, then attacks
    /// only if the city is still covered with a reserve.
    pub probe: bool,
}

/// This turn's operations (built on the first army decision of the turn, see [`plan`]).
#[derive(Default)]
pub struct Plan {
    pub built: bool,
    pub ops: Vec<Op>,
    /// The war's target and how to reach it, for the stacks that have no way there (`reserves.rs`).
    pub(crate) wanted: Option<Wanted>,
    /// The teams we are at war with, when we know of no city of theirs to attack (`reserves::look`).
    pub(crate) blind: Vec<TeamId>,
    pub(crate) asked: crate::reserves::Asked,
}

/// The city of a civilization at war with us that the campaign goes for, whether or not a stack can
/// reach it yet.
pub(crate) struct Wanted {
    pub need: i32,
    /// The units of the stacks near it with a way to it.
    pub have: i32,
    /// Our cities on its landmass with a way to it, near enough for the campaign to take the stacks there.
    pub landings: Vec<PlotIdx>,
    /// Our field stacks with a way to it by land.
    pub with_a_way: Vec<GroupId>,
}

impl Plan {
    pub(crate) fn op_of(&self, grp: GroupId) -> Option<usize> {
        self.ops.iter().position(|o| o.groups.contains(&grp))
    }

    /// The groups of the operations past their gathering: they march or strike.
    pub(crate) fn marching(&self) -> Vec<GroupId> {
        self.ops.iter().filter(|o| o.phase != Phase::Gather).flat_map(|o| o.groups.iter().copied()).collect()
    }

    /// The city our war operation targets.
    pub fn war_target(&self) -> Option<CityId> {
        self.ops.iter().find(|o| o.civ).map(|o| o.city)
    }
}

// ----------------------------------------------------------------------------
// The conquest drive
// ----------------------------------------------------------------------------

/// A civilization with the conquest drive (CLAUDE.md, "Conquest and domination are a flavor
/// drive"): the Clan of Embers, the Doviello, and the Bannor. (Every Aggressive leader too until 2026-12-31:
/// the owner's decision, docs/AI_LOG.md.)
pub(crate) fn conqueror(g: &Game, p: PlayerId) -> bool {
    let civ = g.player_get_civilization_type(p).map(|c| g.d.civilizations[c].base.type_.as_str());
    matches!(civ, Some("CIVILIZATION_CLAN_OF_EMBERS" | "CIVILIZATION_DOVIELLO" | "CIVILIZATION_BANNOR"))
}

/// Does `p` strike sieges at 60% sure (conquerors only)? As one player's
/// edge the bolder bar won nothing and cost nothing measurable (seeds 40001-40016: share +0.6%,
/// win rate 14.1% -> 12.8%, 4 seeds lost only with it); across all players it took 8% more civ
/// cities. The conquest drive is flavor, so the conquerors take the bolder bar (docs/AI.md,
/// round 7h).
pub(crate) fn bold_striker(g: &Game, p: PlayerId) -> bool {
    conqueror(g, p)
}

// ----------------------------------------------------------------------------
// Ways
// ----------------------------------------------------------------------------

/// What a land group walks over on its way to a target, whatever stands there: an enemy in the way is
/// fought, but peaks, water, and a third team's closed land stop it.
#[derive(Clone, PartialEq, Eq)]
struct Walk {
    /// By team: its land is open to the group.
    land: Vec<bool>,
    /// It crosses impassable ground, and water, anywhere (fliers).
    impassable: bool,
    water: bool,
    /// By team: the group may use the roads on its land (not on an enemy's).
    roads: Vec<bool>,
    /// The moves of its slowest unit.
    moves: i32,
}

/// No walk leads there ([`Walk::costs`]).
const NO_WALK: i32 = i32::MAX;

impl Walk {
    /// The walk of `units` of `team` (no units: of an ordinary unit it would train), with the land of
    /// the teams in `war` open besides what is open now.
    fn of(g: &Game, team: TeamId, units: &[UnitId], war: &[bool]) -> Walk {
        let enters = |t: TeamId| {
            if units.is_empty() {
                g.team_is_friendly_territory(team, Some(t)) || g.at_war(team, t) || g.team_is_open_borders(team, t) || g.team_is_barbarian(t)
            } else {
                units.iter().all(|&u| g.unit_can_enter_territory(u, Some(t), false))
            }
        };
        Walk {
            land: g.team_ids().map(|t| war.get(t.idx()).copied().unwrap_or(false) || enters(t)).collect(),
            impassable: !units.is_empty() && units.iter().all(|&u| g.unit_can_move_impassable(u)),
            water: !units.is_empty() && units.iter().all(|&u| g.unit_can_move_all_terrain(u)),
            roads: g.team_ids().map(|t| t == team || g.team_is_friendly_territory(team, Some(t)) || g.team_is_open_borders(team, t)).collect(),
            moves: units.iter().map(|&u| g.unit_base_moves(u)).min().unwrap_or(1).max(1),
        }
    }

    /// Does the walk go over plot `q`?
    fn takes(&self, g: &Game, team: TeamId, q: PlotIdx) -> bool {
        if g.plot_get_team(q).is_some_and(|t| !self.land[t.idx()]) {
            return false;
        }
        if !self.impassable && g.plot_is_impassable(q) {
            // (Card: Mountaineering: its holder's land units climb peaks.)
            let climbs = g.plot_is_peak(q) && g.team_peak_movement(team) && !g.map.plots[q].feature_type.is_some_and(|f| g.d.features[f].impassable);
            if !climbs {
                return false;
            }
        }
        // (Cards: a Causeway, and a strait with Ferries, are walked on as land.)
        self.water || !g.plot_is_water(q) || g.plot_is_land_bridge(q) || g.team_strait_crossing(team) && g.plot_is_strait(q)
    }

    /// The movement a step from `from` to its neighbour `to` takes, of `move_denominator` a move: the
    /// ground, at most a turn's moves, or the road between them (river crossings and what single units
    /// have for a terrain aside).
    fn step(&self, g: &Game, team: TeamId, from: PlotIdx, to: PlotIdx) -> i32 {
        let (d, a, b) = (g.d, &g.map.plots[from], &g.map.plots[to]);
        let ground = if g.plot_is_water(to) {
            1
        } else if g.plot_is_peak(to) {
            ffh_core::ffh::cards::map_rules::PEAK_MOVES
        } else {
            let cover = b.feature_type.map(|f| d.features[f].movement_cost).or(b.terrain_type.map(|t| d.terrains[t].movement_cost));
            cover.unwrap_or(1) + if g.plot_is_hills(to) { d.defines.hills_extra_movement } else { 0 }
        };
        let ground = ground.clamp(1, self.moves) * d.defines.move_denominator;
        let open = |q: PlotIdx| g.plot_get_team(q).map_or(true, |t| self.roads[t.idx()]);
        match (a.route_type, b.route_type) {
            (Some(x), Some(y)) if open(from) && open(to) => {
                let cost = |r: RouteType| (d.routes[r].movement_cost + g.teams[team].route_change[r]).min(d.routes[r].flat_movement_cost * self.moves);
                ground.min(cost(x).max(cost(y))).max(1)
            }
            _ => ground,
        }
    }

    /// The movement the walk to `to` takes from each plot ([`Walk::step`]), [`NO_WALK`] where none leads
    /// there.
    fn costs(&self, g: &Game, team: TeamId, to: PlotIdx) -> Vec<i32> {
        let mut costs = vec![NO_WALK; g.map.num_plots()];
        let mut takes: Vec<Option<bool>> = vec![None; g.map.num_plots()];
        costs[to.idx()] = 0;
        let mut next = std::collections::BinaryHeap::from([std::cmp::Reverse((0, to))]);
        while let Some(std::cmp::Reverse((cost, q))) = next.pop() {
            if cost > costs[q.idx()] {
                continue;
            }
            for r in neighbours(g, q) {
                if !*takes[r.idx()].get_or_insert_with(|| self.takes(g, team, r)) {
                    continue;
                }
                let c = cost + self.step(g, team, r, q);
                if c < costs[r.idx()] {
                    costs[r.idx()] = c;
                    next.push(std::cmp::Reverse((c, r)));
                }
            }
        }
        costs
    }

    /// The plots joined to `from` by this walk, `from` included.
    fn ground(&self, g: &Game, team: TeamId, from: PlotIdx) -> Vec<bool> {
        let mut ground = vec![false; g.map.num_plots()];
        let mut asked = ground.clone();
        ground[from.idx()] = true;
        asked[from.idx()] = true;
        let mut next = vec![from];
        while let Some(q) = next.pop() {
            for r in neighbours(g, q) {
                if !asked[r.idx()] {
                    asked[r.idx()] = true;
                    if self.takes(g, team, r) {
                        ground[r.idx()] = true;
                        next.push(r);
                    }
                }
            }
        }
        ground
    }
}

fn neighbours(g: &Game, q: PlotIdx) -> impl Iterator<Item = PlotIdx> + '_ {
    let (x, y) = g.map.xy(q);
    (0..DirectionType::NUM).filter_map(move |d| g.plot_direction(x, y, DirectionType::from_usize(d)))
}

/// The plots an ordinary land unit of `p` can walk to from `from`, or from them to it, over land open to
/// it now (enemies in the way aside).
pub(crate) fn open_ground(g: &Game, p: PlayerId, from: PlotIdx) -> Vec<bool> {
    let team = g.players[p].team;
    Walk::of(g, team, &[], &[]).ground(g, team, from)
}

/// Which of one player's stacks and cities have a way to a target city, asked while its operation is
/// planned: each stretch of joined ground is flooded once. And how long the way is, for the targets it is
/// asked of. The rules' path finder does not answer it before the war is declared: the target's own land, and that of whoever the declaration brings in,
/// opens with it.
#[derive(Default)]
struct Ways {
    /// By the target's team: whose land the war opens.
    wars: Vec<(TeamId, Vec<bool>)>,
    known: Vec<(Walk, Vec<bool>)>,
    /// The movement to a target city from each plot ([`Walk::costs`]).
    costs: Vec<(Walk, PlotIdx, Vec<i32>)>,
}

impl Ways {
    /// The teams `team` is at war with once it is at war with `foe`.
    fn war(&mut self, g: &Game, team: TeamId, foe: TeamId) -> Vec<bool> {
        if let Some((_, war)) = self.wars.iter().find(|w| w.0 == foe) {
            return war.clone();
        }
        let mut war: Vec<bool> = g.team_wars_after_declaring(team, foe).iter().copied().collect();
        war[foe.idx()] = true;
        self.wars.push((foe, war.clone()));
        war
    }

    /// The turns `units`, standing on `from`, walk to `city` (no units: one with 1 move trained there), None
    /// without a way.
    fn turns(&mut self, g: &Game, team: TeamId, units: &[UnitId], from: PlotIdx, city: CityId) -> Option<i32> {
        let to = g.city_plot(city);
        let war = self.war(g, team, g.players[g.cities[city].owner].team);
        let walk = Walk::of(g, team, units, &war);
        let a_turn = walk.moves * g.d.defines.move_denominator;
        let i = match self.costs.iter().position(|(w, t, _)| *t == to && *w == walk) {
            Some(i) => i,
            None => {
                let costs = walk.costs(g, team, to);
                self.costs.push((walk, to, costs));
                self.costs.len() - 1
            }
        };
        let costs = &self.costs[i].2;
        // (A stack may stand where it could not walk to now: it steps off.)
        let cost = match costs[from.idx()] {
            NO_WALK => neighbours(g, from).map(|q| costs[q.idx()]).min().filter(|&c| c != NO_WALK)? + a_turn,
            c => c,
        };
        Some((cost + a_turn - 1) / a_turn)
    }

    /// Have `units`, standing on `from`, a way to `city`? (None: a unit trained there.)
    fn lead(&mut self, g: &Game, team: TeamId, units: &[UnitId], from: PlotIdx, city: CityId) -> bool {
        let to = g.city_plot(city);
        let war = self.war(g, team, g.players[g.cities[city].owner].team);
        let walk = Walk::of(g, team, units, &war);
        let i = match self.known.iter().position(|(w, ground)| *w == walk && ground[to.idx()]) {
            Some(i) => i,
            None => {
                let ground = walk.ground(g, team, to);
                self.known.push((walk, ground));
                self.known.len() - 1
            }
        };
        let ground = &self.known[i].1;
        // (A stack may stand where it could not walk to now: it steps off.)
        ground[from.idx()] || neighbours(g, from).any(|q| ground[q.idx()])
    }

    /// The turns stack `grp` of ours walks to `city`, None without a way.
    fn march(&mut self, g: &Game, grp: GroupId, city: CityId) -> Option<i32> {
        self.turns(g, g.players[g.groups[grp].owner].team, &g.groups[grp].units, g.group_plot(grp)?, city)
    }

    /// Has stack `grp` of ours a way to `city`?
    fn group(&mut self, g: &Game, grp: GroupId, city: CityId) -> bool {
        let Some(from) = g.group_plot(grp) else { return false };
        self.lead(g, g.players[g.groups[grp].owner].team, &g.groups[grp].units, from, city)
    }

    /// Has a city of `p` on the landmass of `city`, or a stack of `p` there, a way to it?
    fn any(&mut self, g: &Game, p: PlayerId, city: CityId) -> bool {
        let area = g.map.plots[g.city_plot(city)].area;
        let team = g.players[p].team;
        g.players[p].cities.iter().any(|&c| g.map.plots[g.city_plot(c)].area == area && self.lead(g, team, &[], g.city_plot(c), city))
            || g.players[p].groups.iter().any(|&grp| army_group_on(g, grp, area) && self.group(g, grp, city))
    }

    /// Has `p` stacks on the landmass of `city`, but none with a way to it?
    fn barred(&mut self, g: &Game, p: PlayerId, city: CityId) -> bool {
        let area = g.map.plots[g.city_plot(city)].area;
        let mut stacks = false;
        for &grp in &g.players[p].groups {
            if army_group_on(g, grp, area) {
                if self.group(g, grp, city) {
                    return false;
                }
                stacks = true;
            }
        }
        stacks
    }
}

// ----------------------------------------------------------------------------
// Targets
// ----------------------------------------------------------------------------

/// A candidate target city.
#[derive(Copy, Clone, Debug)]
struct Cand {
    city: CityId,
    plot: PlotIdx,
    civ: bool,
    /// Defenders seen (or assumed when the city is not visible).
    n_def: i32,
    visible: bool,
    value: i32,
    /// Plot distance from our nearest city on its landmass.
    dist: i32,
}

/// Units a city of `n_def` defenders needs before we have seen a fight (rough).
pub(crate) fn rough_need(n_def: i32) -> i32 {
    n_def * 2 + 1
}

/// What the golden age a capital gives its conqueror (the Exile trait) adds to its worth: two world
/// wonders'.
const CAPITAL_GOLDEN_AGE: i32 = 600;

/// What taking city `c` is worth to us (`dist`: from our nearest city).
fn city_value(g: &Game, p: PlayerId, c: CityId, dist: i32, plan: &crate::victory::Plan) -> i32 {
    let city = &g.cities[c];
    let team = g.players[p].team;
    let mut v = 400 + city.population * 100 + city.num_world_wonders * 300;
    v += crate::victory::rival_city_bonus(g, plan, c); // victory-pursuit
    v += crate::ending::city_bonus(g, p, c);
    if g.player_capital_golden_age(p, c).is_some() {
        v += CAPITAL_GOLDEN_AGE;
    }
    if g.d.religions.keys().any(|r| g.get_holy_city(r) == Some(c)) {
        v += 400;
    }
    let them = g.players[city.owner].team;
    if is_lost_capital(g, team, c) || g.team_capitulation_bar(them, team).is_none() && g.team_capital_hold(them, team).is_some_and(|h| h.plot == g.city_plot(c)) {
        v += WAR_CAPITAL_BONUS;
    }
    for i in 0..NUM_CITY_PLOTS {
        let Some(q) = g.city_index_plot(c, i) else { continue };
        let plot = &g.map.plots[q];
        if !plot.revealed[team] {
            continue;
        }
        if let Some(b) = plot.bonus_type {
            if g.d.bonuses[b].tech_reveal.map_or(true, |t| g.team_is_has_tech(team, Some(t))) {
                v += 60;
            }
        }
    }
    if g.player_is_barbarian(city.owner) {
        // A barbarian town near our cities keeps sending raiders.
        v += (14 - dist).max(0) * 40;
    }
    v
}

/// What a city that decides a war is worth more ([`city_value`]): the capital an enemy had when the
/// war began, held long enough, is its capitulation (`ffh_core::capitulation`).
const WAR_CAPITAL_BONUS: i32 = 800;

/// Is `c` the capital `team` had when its war with the holder began? While it is held, `team` may
/// be made to capitulate.
fn is_lost_capital(g: &Game, team: TeamId, c: CityId) -> bool {
    let plot = g.city_plot(c);
    g.civ_team_ids().any(|e| crate::vassals::holds_capital(g, e, team) && g.team_capital_hold(team, e).is_some_and(|h| h.plot == plot))
}

/// The teams `p` attacks the cities of: those it is at war with, raid wars left out (no city of a raid
/// war's enemy is attacked, docs/RAIDS.md, section 13), and none for a vassal whose master does not let
/// it attack.
fn war_enemies(g: &Game, p: PlayerId) -> Vec<TeamId> {
    let team = g.players[p].team;
    if !may_attack(g, team) {
        return Vec::new();
    }
    g.teams.keys().filter(|&t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.team_at_full_war(team, t)).collect()
}

/// A free team, or a vassal its master lets attack.
pub(crate) fn may_attack(g: &Game, team: TeamId) -> bool {
    !g.team_is_a_vassal(team) || g.teams[team].vassal_war_offense && g.teams[team].vassal_mandate != ffh_core::vassals::VassalMandate::Economy
}

/// Cities our army may campaign against: enemy civ cities at war (or the civ we prepare a war
/// against), else barbarian cities near our lands -- revealed, on a landmass where we have a
/// city, and with a way to them from a city or a stack of ours ([`Ways::any`]). Returns the
/// candidates and whether this is a war (or its preparation).
fn candidates(g: &Game, p: PlayerId, ways: &mut Ways) -> (Vec<Cand>, bool) {
    let team = g.players[p].team;
    let barb = g.barbarian_team();
    let vassal = g.team_is_a_vassal(team);
    let vassal_can_offend = may_attack(g, team);
    let war = war_enemies(g, p);
    let preparing = if war.is_empty() && vassal_can_offend { crate::diplomacy::preparing_target(g, team) } else { None };
    let assault_wp = if vassal && vassal_can_offend {
        match g.teams[team].vassal_waypoint {
            ffh_core::vassals::VassalWaypoint::Assault(c) if g.cities.contains(c) => Some(c),
            _ => None,
        }
    } else {
        None
    };
    let civ = !war.is_empty() || preparing.is_some();
    let plan = if civ { crate::victory::plan(g, p) } else { crate::victory::Plan::default() }; // victory-pursuit
    let ours: Vec<(i32, i32, Option<AreaId>)> = g.players[p].cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y, g.map.plots[g.city_plot(c)].area)).collect();
    let lifeboats = crate::ending::targets(g, p);
    let mut out = Vec::new();
    for pl in g.players.iter() {
        if !pl.alive || pl.cities.is_empty() {
            continue;
        }
        // (The Clan of Embers starts at peace with the barbarians.)
        let ok = if civ { war.contains(&pl.team) || preparing == Some(pl.team) } else { pl.team == barb && g.at_war(team, barb) };
        // The ending: a lifeboat under the neutral garrison (Carcosa) is a target in a war too.
        let neutral_lifeboats = pl.team == barb && g.at_war(team, barb) && !lifeboats.is_empty();
        if !ok && !neutral_lifeboats {
            continue;
        }
        for &c in &pl.cities {
            let lifeboat = lifeboats.contains(&c);
            if !ok && !lifeboat {
                continue;
            }
            let cp = g.city_plot(c);
            let is_wp = assault_wp == Some(c);
            if !is_wp && !g.map.plots[cp].revealed[team] {
                continue;
            }
            let (cx, cy) = (g.cities[c].x, g.cities[c].y);
            let area = g.map.plots[cp].area;
            let Some(dist) = ours.iter().filter(|o| o.2 == area).map(|&(x, y, _)| g.plot_distance(x, y, cx, cy)).min() else { continue };
            let max_dist = if is_wp { 40 } else if lifeboat { crate::ending::REACH } else if civ { 20 } else { 14 };
            if dist > max_dist || !ways.any(g, p, c) {
                continue;
            }
            let visible = crate::view::sees_units(g, team, cp);
            // Unseen: what such a city usually holds. Barbarian towns arm over time (measured:
            // 0-1 defenders in their first 20 turns, 2 by turn 30, 3 by 60, 5 by 100).
            let n_def = if visible {
                visible_defenders(g, team, cp).len() as i32
            } else if civ && pl.team != barb {
                (2 + g.cities[c].population / 5).min(5)
            } else {
                (1 + (g.game_turn() - g.cities[c].game_turn_acquired) / 25).clamp(1, 6)
            };
            out.push(Cand { city: c, plot: cp, civ, n_def, visible, value: city_value(g, p, c, dist, &plan), dist });
        }
    }
    // The demonic side has the ending's timer for every lifeboat: no other city while one is in reach.
    if crate::ending::stance(g, p) == crate::ending::Stance::Destroy && out.iter().any(|c| lifeboats.contains(&c.city)) {
        out.retain(|c| lifeboats.contains(&c.city));
    }
    (out, civ)
}

/// Cheap score of a candidate (value for the force and the march it costs).
fn rough_score(c: &Cand) -> i64 {
    let need = rough_need(c.n_def) + i32::from(!c.visible) * 2;
    c.value as i64 * 1000 / (need as i64 * 100 + c.dist as i64 * 25 + 200)
}

/// A unit our operations count on to attack: one that can, other than a caster that marches with
/// the stack without fighting for it (`magic::spared_caster`).
pub(crate) fn fights(g: &Game, u: UnitId) -> bool {
    attack_power(g, u) > 0 && g.unit_can_attack(u) && !crate::magic::spared_caster(g, u)
}

/// Our army units on the landmass of candidate `cand` with a way to it, able to attack (heroes
/// included), strongest first.
fn force_for(g: &Game, p: PlayerId, cand: &Cand, ways: &mut Ways) -> Vec<UnitId> {
    let area = g.map.plots[cand.plot].area;
    let mut out: Vec<UnitId> = Vec::new();
    for &grp in &g.players[p].groups {
        if !army_group_on(g, grp, area) || !ways.group(g, grp, cand.city) {
            continue;
        }
        out.extend(g.groups[grp].units.iter().copied().filter(|&u| fights(g, u)));
    }
    out.sort_by_key(|&u| (std::cmp::Reverse(attack_power(g, u)), u));
    out
}

/// A field army group (what `military::army` commands), on land, not aboard a ship.
pub(crate) fn army_group(g: &Game, grp: GroupId) -> bool {
    let Some(head) = g.group_get_head_unit(grp) else { return false };
    if g.unit_is_cargo(head) || g.unit_get_domain_type(head) != DomainType::DOMAIN_LAND {
        return false;
    }
    // (A seal squad serves no war: `doom_sites::squad`.)
    if crate::doom_sites::is_squad(g, grp) {
        return false;
    }
    is_army_unit(g, head) || g.units[head].ai_type == Some(UnitAIType::UNITAI_HERO) && attack_power(g, head) > 0
}

/// An [`army_group`] that stands on `area`.
fn army_group_on(g: &Game, grp: GroupId, area: Option<AreaId>) -> bool {
    army_group(g, grp) && g.group_plot(grp).is_some_and(|q| g.map.plots[q].area == area)
}

/// Our units in groups whose last orders aim at city plot `tp` (see [`tagged`]).
fn committed_units(g: &Game, p: PlayerId, tp: PlotIdx) -> i32 {
    g.players[p].groups.iter().filter(|&&grp| tagged(g, grp) == Some(tp)).map(|&grp| g.groups[grp].units.len() as i32).sum()
}

/// Units the city of candidate `cand` needs against what we see of it, given our `force` on
/// its landmass (strongest first): the strike played out with the whole force when the city is
/// seen (what is missing, roughly, when it falls short), else a rough guess.
fn need_for(g: &Game, team: TeamId, cand: &Cand, force: &[UnitId]) -> i32 {
    if cand.visible && !force.is_empty() {
        let defs = visible_defenders(g, team, cand.plot);
        let all: Vec<UnitId> = force.iter().copied().take(24).collect();
        let s = simulate(g, cand.plot, &defs, &all, guard_bombard(g, cand.city, &all), Order::Strike, 100, 100);
        match s.used {
            // (Every defender 90% sure to fall: the reserve is in the sureness.)
            Some(n) => n as i32,
            // Short of the whole force: a defender's health per two more attackers.
            None => all.len() as i32 + 1 + s.hp_left * 2 / g.d.defines.max_hit_points.max(1),
        }
    } else if cand.visible {
        rough_need(cand.n_def)
    } else {
        // Enough to go and look.
        cand.n_def + 2
    }
}

/// The target of our operation and the number of units it needs. The city our stacks are
/// committed to (the most units whose last orders aim at it) keeps its place while it is within
/// reach of what we have or can build; otherwise the best value for its cost among the cities
/// we can reach (exact estimates for the few best, rough ones otherwise). Without that
/// stickiness the target changed whenever a stack came close enough to see a garrison, and the
/// stacks walked back and forth between two cities. A city our stacks have no way to
/// ([`Ways::barred`]) gives way to any other, and any other to our lost capital
/// ([`is_lost_capital`]). Returns (candidate, units needed, feasible with the force we have).
fn choose_target(g: &Game, p: PlayerId, ways: &mut Ways) -> Option<(Cand, i32, bool)> {
    let (mut cands, civ) = candidates(g, p, ways);
    let barred: Vec<CityId> = cands.iter().map(|c| c.city).filter(|&c| ways.barred(g, p, c)).collect();
    if barred.len() < cands.len() {
        cands.retain(|c| !barred.contains(&c.city));
    }
    if cands.is_empty() {
        return None;
    }
    let team = g.players[p].team;
    // Master's Assault waypoint overrides normal target choice when present in candidates.
    if g.team_is_a_vassal(team) && civ {
        if let ffh_core::vassals::VassalWaypoint::Assault(wc) = g.teams[team].vassal_waypoint {
            if let Some(&c) = cands.iter().find(|cand| cand.city == wc) {
                let force = force_for(g, p, &c, ways);
                let need = need_for(g, team, &c, &force);
                return Some((c, need, need <= force.len() as i32));
            }
        }
    }
    // Our lost capital first: its loss counts toward our capitulation. Not one beyond the force we have
    // or can build.
    if let Some(&c) = cands.iter().find(|c| is_lost_capital(g, team, c.city)) {
        let have = force_for(g, p, &c, ways);
        let need = need_for(g, team, &c, &have);
        if need <= have.len() as i32 * 2 + 2 {
            g.tel_decision(p, "military", "retake_capital", "capital_held", c.city.0 as i64, String::new);
            return Some((c, need, need <= have.len() as i32));
        }
    }
    let invested: Vec<i32> = cands.iter().map(|c| committed_units(g, p, c.plot)).collect();
    let kept = (0..cands.len()).filter(|&i| invested[i] > 0).max_by_key(|&i| (invested[i], std::cmp::Reverse(cands[i].city)));
    if let Some(i) = kept {
        let c = cands[i];
        let force = force_for(g, p, &c, ways);
        let need = need_for(g, team, &c, &force);
        // Within reach: twice the force we have at war; four more units than we have against
        // barbarians (production builds toward the target, but not without end).
        let reach = if civ || crate::ending::is_target(g, p, c.city) { force.len() as i32 * 2 + 2 } else { force.len() as i32 + 4 };
        if need <= reach {
            return Some((c, need, need <= force.len() as i32));
        }
    }
    let mut order: Vec<usize> = (0..cands.len()).filter(|&i| Some(i) != kept).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(rough_score(&cands[i])), cands[i].city));
    let mut best: Option<(Cand, i32, bool, i64)> = None;
    for i in order.into_iter().take(4) {
        let c = cands[i];
        let force = force_for(g, p, &c, ways);
        let need = need_for(g, team, &c, &force);
        let feasible = need <= force.len() as i32;
        let mut score = c.value as i64 * 1000 / (need as i64 * 100 + c.dist as i64 * 25 + 200);
        if feasible {
            score += 1_000_000;
        }
        if best.map_or(true, |b| score > b.3) {
            best = Some((c, need, feasible, score));
        }
    }
    let (c, need, feasible, _) = best?;
    // A barbarian town far beyond the force we have and can build: leave it alone.
    if !civ && !crate::ending::is_target(g, p, c.city) && need > force_for(g, p, &c, ways).len() as i32 + 4 {
        return None;
    }
    Some((c, need, feasible))
}

// ----------------------------------------------------------------------------
// The plan of this turn
// ----------------------------------------------------------------------------

/// Build this turn's operation (once per `View`).
pub fn plan(g: &Game, v: &mut View) {
    if v.campaign.built {
        return;
    }
    v.campaign.built = true;
    if v.barbarian || g.players[v.p].cities.is_empty() {
        return;
    }
    let p = v.p;
    let mut ways = Ways::default();
    let target = choose_target(g, p, &mut ways);
    if !target.is_some_and(|(c, ..)| c.civ) {
        v.campaign.blind = war_enemies(g, p);
    }
    let Some((cand, need, feasible)) = target else { return };
    g.tel_intent(p, "campaign", || {
        let c = &g.cities[cand.city];
        format!("{} (player {}){}", c.name, c.owner.0, if feasible { "" } else { ", building up" })
    });
    let groups = op_groups(g, p, &cand, need, &mut ways);
    if cand.civ && g.team_at_full_war(v.team, g.players[g.cities[cand.city].owner].team) {
        v.campaign.wanted = Some(wanted(g, p, &cand, need, &groups, &mut ways));
    }
    if groups.is_empty() {
        return;
    }
    if cand.civ {
        if let Some(s) = split(g, p, &cand, need, &groups, &mut ways) {
            crate::trace!(g, p, "second operation: {} keeps {} units (need {}), {} takes {} (need {})", g.cities[cand.city].name, units_in(g, &s.keep), need, g.cities[s.second.city].name, units_in(g, &s.surplus), s.need);
            g.tel_decision(p, "military", "second_op", "surplus", units_in(g, &s.surplus) as i64, String::new);
            if let Some(op) = build_op(g, v, cand, need, s.keep) {
                v.campaign.ops.push(op);
            }
            if let Some(op) = build_op(g, v, s.second, s.need, s.surplus) {
                v.campaign.ops.push(op);
            }
            return;
        }
    }
    if let Some(op) = build_op(g, v, cand, need, groups) {
        v.campaign.ops.push(op);
    }
}

/// What the stacks without a way to target `cand` need to know to come to it ([`Wanted`]).
fn wanted(g: &Game, p: PlayerId, cand: &Cand, need: i32, groups: &[(i32, GroupId)], ways: &mut Ways) -> Wanted {
    let team = g.players[p].team;
    let area = g.map.plots[cand.plot].area;
    let longest = longest_march(g, p, cand);
    let landings = g.players[p].cities.iter().map(|&c| g.city_plot(c)).filter(|&q| g.map.plots[q].area == area && ways.turns(g, team, &[], q, cand.city).is_some_and(|t| t < longest)).collect();
    let with_a_way = g.players[p].groups.iter().copied().filter(|&grp| army_group_on(g, grp, area) && ways.group(g, grp, cand.city)).collect();
    Wanted { need, have: units_in(g, groups), landings, with_a_way }
}

/// The team the campaign's stacks were last sent against, of the teams in `foes`: the owner of the
/// city the most of our units have as the target of their last campaign order.
pub(crate) fn last_enemy(g: &Game, p: PlayerId, foes: &[TeamId]) -> Option<TeamId> {
    let mut units = vec![0; foes.len()];
    for &grp in &g.players[p].groups {
        let Some(c) = tagged(g, grp).and_then(|q| g.map.plots[q].plot_city) else { continue };
        let owner = g.players[g.cities[c].owner].team;
        if let Some(i) = foes.iter().position(|&t| t == owner) {
            units[i] += g.groups[grp].units.len();
        }
    }
    (0..foes.len()).filter(|&i| units[i] > 0).max_by_key(|&i| (units[i], std::cmp::Reverse(foes[i]))).map(|i| foes[i])
}

/// The first of our groups `ranked` with a way by land to a city of team `foe` that we have found.
pub(crate) fn first_with_a_way_to(g: &Game, p: PlayerId, foe: TeamId, ranked: impl IntoIterator<Item = GroupId>) -> Option<GroupId> {
    let team = g.players[p].team;
    let cities: Vec<CityId> = g.cities.iter().filter(|(c, city)| g.players[city.owner].team == foe && g.map.plots[g.city_plot(*c)].revealed[team]).map(|(c, _)| c).collect();
    if cities.is_empty() {
        return None;
    }
    let mut ways = Ways::default();
    ranked.into_iter().find(|&grp| {
        let area = g.group_plot(grp).and_then(|q| g.map.plots[q].area);
        cities.iter().any(|&c| g.map.plots[g.city_plot(c)].area == area && ways.group(g, grp, c))
    })
}

/// Would the land of `other`'s team, open to us, give most of our field units a way to a city of an enemy
/// they are shut off from now: most of those on its landmass have no way to it, and most would have one?
/// (An army behind a neighbour's closed borders does nothing for the whole war.) Under open borders: would
/// they lose it with them? The answer is the same, so the deal it made is kept (`diplomacy::keep_deal`).
pub(crate) fn passage_wanted(g: &Game, p: PlayerId, other: PlayerId) -> bool {
    let (team, ot) = (g.players[p].team, g.players[other].team);
    let foes = war_enemies(g, p);
    if foes.is_empty() || foes.contains(&ot) || g.team_is_friendly_territory(team, Some(ot)) {
        return false;
    }
    let mut cities: Vec<(i32, CityId)> = Vec::new();
    for (c, city) in g.cities.iter() {
        let cp = g.city_plot(c);
        if !foes.contains(&g.players[city.owner].team) || !g.map.plots[cp].revealed[team] {
            continue;
        }
        let near = g.players[p].cities.iter().filter(|&&o| g.map.plots[g.city_plot(o)].area == g.map.plots[cp].area).map(|&o| g.plot_distance(g.cities[o].x, g.cities[o].y, city.x, city.y)).min();
        cities.extend(near.filter(|&d| d <= 20).map(|d| (d, c)));
    }
    cities.sort();
    let mut ways = Ways::default();
    cities.into_iter().take(3).any(|(_, c)| {
        let to = g.city_plot(c);
        let area = g.map.plots[to].area;
        let mut war = ways.war(g, team, g.players[g.cities[c].owner].team);
        war[ot.idx()] = true;
        let mut walk = Walk::of(g, team, &[], &war);
        let opened = walk.ground(g, team, to);
        walk.land[ot.idx()] = false;
        let shut = walk.ground(g, team, to);
        let on = |ground: &[bool], q: PlotIdx| ground[q.idx()] || neighbours(g, q).any(|r| ground[r.idx()]);
        let (mut all, mut now, mut then) = (0, 0, 0);
        for &grp in g.players[p].groups.iter().filter(|&&grp| army_group_on(g, grp, area)) {
            let n = stack_units(g, grp);
            let Some(q) = g.group_plot(grp) else { continue };
            all += n;
            if on(&shut, q) {
                now += n;
            } else if on(&opened, q) {
                then += n;
            }
        }
        now * 2 < all && (now + then) * 2 > all
    })
}

/// The longest march, in turns, worth a soldier's while in a war against `cand`, a civilization's city, that
/// is short of soldiers: he fights in it for longer than he walks. A war is given
/// [`crate::grand_plan::war_turns`] to take a city; what is left of its preparation he walks for nothing.
/// For a city the ending wants taken ([`ending_clock`]), up to the last turn that leaves
/// [`ENDING_SIEGE_TURNS`] to take it.
fn longest_march(g: &Game, p: PlayerId, cand: &Cand) -> i32 {
    let (team, foe) = (g.players[p].team, g.players[g.cities[cand.city].owner].team);
    let wait = if g.at_war(team, foe) { 0 } else { (crate::diplomacy::longest_wait(g, p, foe) - g.teams[team].ai_war_plan_state_counter[foe]).max(0) };
    (crate::grand_plan::war_turns(g) / 2 + wait).max(ending_clock(g, p, cand.city).map_or(0, |t| t - ENDING_SIEGE_TURNS))
}

/// The turns an army needs at a city the ending wants taken, before the clock runs out.
const ENDING_SIEGE_TURNS: i32 = 8;

/// The turns left to take `c`, when the ending wants it taken (`ending::is_target`): its clock decides the
/// game, whatever a war is usually given. The Endless Winter's city has the winter's own.
fn ending_clock(g: &Game, p: PlayerId, c: CityId) -> Option<i32> {
    if !crate::ending::is_target(g, p, c) {
        return None;
    }
    if g.winter_city() == Some(c) { g.winter_turns_left() } else { g.armageddon_turns_left() }
}

/// Is a stack that walks `march` turns worth sending to a war that wants `want` soldiers, with `nearer` before
/// it? Up to what the war wants, a march shorter than `longest` ([`longest_march`]) is; past it, a soldier
/// is worth as much less as there are too many.
fn worth_the_march(march: i32, longest: i32, want: i32, nearer: i32) -> bool {
    i64::from(march) * i64::from(nearer.max(want).max(1)) < i64::from(longest) * i64::from(want)
}

/// Our stacks on the landmass of target `cand` (which needs `need` units) with a way to it, nearest first
/// (plot distance, group). Against a civilization, those worth their march ([`worth_the_march`]), taken by
/// the turns they walk; one already on its way there is not counted as one too many.
fn op_groups(g: &Game, p: PlayerId, cand: &Cand, need: i32, ways: &mut Ways) -> Vec<(i32, GroupId)> {
    let tp = cand.plot;
    let (tx, ty) = g.map.xy(tp);
    let area = g.map.plots[tp].area;
    let mut found: Vec<(i32, i32, GroupId)> = Vec::new();
    let raiding = crate::raid_wars::groups_out(g, p);
    for &grp in &g.players[p].groups {
        if !army_group(g, grp) || raiding.contains(&grp) {
            continue;
        }
        let head = g.group_get_head_unit(grp).unwrap();
        let hp = g.unit_plot(head);
        if g.map.plots[hp].area != area {
            continue;
        }
        let (x, y) = g.map.xy(hp);
        let d = g.plot_distance(x, y, tx, ty);
        if !cand.civ && d > 16.max(cand.dist + 6) {
            continue;
        }
        let Some(march) = ways.march(g, grp, cand.city) else { continue };
        found.push((march, d, grp));
    }
    if cand.civ {
        found.sort();
        let longest = longest_march(g, p, cand);
        // (One on its way to an ending's target marches on while it can still come in time.)
        let on_its_way = longest.max(ending_clock(g, p, cand.city).unwrap_or(0));
        // An army for each operation the war may run: a second one ([`split`]) once it is declared and
        // they have another city.
        let foe = g.players[g.cities[cand.city].owner].team;
        let operations = if g.at_war(g.players[p].team, foe) && g.teams[foe].num_cities > 1 { 2 } else { 1 };
        let want = need.max(crate::diplomacy::army_needed_for_war(g, p, foe)) * operations;
        let mut nearer = 0;
        found.retain(|&(march, _, grp)| {
            let goes = if tagged(g, grp) == Some(tp) { worth_the_march(march, on_its_way, want, 0) } else { worth_the_march(march, longest, want, nearer) };
            if goes {
                nearer += stack_units(g, grp);
            }
            goes
        });
    }
    let mut groups: Vec<(i32, GroupId)> = found.into_iter().map(|(_, d, grp)| (d, grp)).collect();
    groups.sort();
    groups
}

fn units_in(g: &Game, groups: &[(i32, GroupId)]) -> i32 {
    groups.iter().map(|&(_, grp)| stack_units(g, grp)).sum()
}

/// The units past which an operation against a city that needs `need` has a clear surplus: a second city
/// takes it ([`split`]), else a raid (`raids::surplus_raid`).
pub(crate) fn most_wanted(need: i32) -> i32 {
    (2 * need).max(6)
}

/// The units of stack `grp` that count in an operation's force: all but the casters marching with
/// it (`magic::spared_caster`).
pub(crate) fn stack_units(g: &Game, grp: GroupId) -> i32 {
    g.groups[grp].units.iter().filter(|&&u| !crate::magic::spared_caster(g, u)).count() as i32
}

/// A war force split in two (see [`split`]).
struct Split {
    /// The stacks that stay on the first target.
    keep: Vec<(i32, GroupId)>,
    /// The second target, the units it needs, and the stacks that go for it (distance to it).
    second: Cand,
    need: i32,
    surplus: Vec<(i32, GroupId)>,
}

/// A second operation for a clear surplus (More Naval AI caps the units sent
/// at one city, `AI_pickTargetCity`: a city already targeted by more than max(6, 3 x its
/// defenders) is passed over for the next). When the stacks committed at war hold more than twice
/// what the first target (seen: its need is real) needs, the first target keeps the stacks already
/// ordered against it and the nearest others up to twice its need (at least six units), and the
/// rest go for a second enemy city on the landmass that they cover on their own with the march
/// reserve, the best value for its cost. An expert does not walk thirty units to a city twelve
/// take. Assignments stick: a stack ordered against the second city stays with it while the second
/// force still takes it (without the reserve) and the first keeps what it needs; otherwise
/// everyone goes back to the first. None when there is no second operation.
fn split(g: &Game, p: PlayerId, cand: &Cand, need: i32, groups: &[(i32, GroupId)], ways: &mut Ways) -> Option<Split> {
    let team = g.players[p].team;
    let at_war = |c: &Cand| g.at_war(team, g.players[g.cities[c.city].owner].team);
    if !at_war(cand) {
        return None;
    }
    let area = g.map.plots[cand.plot].area;
    let (cands, _) = candidates(g, p, ways);
    let others: Vec<Cand> = cands.into_iter().filter(|c| c.civ && c.city != cand.city && g.map.plots[c.plot].area == area && at_war(c)).collect();
    // The stacks with a way to each of them; a city none has a way to is no second target.
    let (others, comes): (Vec<Cand>, Vec<Vec<GroupId>>) = others
        .into_iter()
        .map(|c| (c, groups.iter().map(|&(_, grp)| grp).filter(|&grp| ways.group(g, grp, c.city)).collect::<Vec<GroupId>>()))
        .filter(|(_, comes)| !comes.is_empty())
        .unzip();
    if others.is_empty() {
        return None;
    }
    let size = |grp: GroupId| g.groups[grp].units.len() as i32;
    let far: Vec<Vec<GroupId>> = others.iter().zip(&comes).map(|(c, comes)| comes.iter().copied().filter(|&grp| ways.march(g, grp, c.city).map_or(true, |t| t >= longest_march(g, p, c))).collect()).collect();
    let cap = most_wanted(need);
    let tagged_to = |c: &Cand| -> i32 { groups.iter().filter(|&&(_, grp)| tagged(g, grp) == Some(c.plot)).map(|&(_, grp)| size(grp)).sum() };
    // The second operation under way (the other city the most of our stacks are ordered against).
    let running = (0..others.len()).filter(|&i| tagged_to(&others[i]) > 0).max_by_key(|&i| (tagged_to(&others[i]), std::cmp::Reverse(others[i].city)));
    if running.is_none() && (!cand.visible || units_in(g, groups) < 2 * need + 2) {
        return None;
    }
    // Who goes where, given the second target `t2` (index in `others`).
    let assign = |t2: usize| -> (Vec<(i32, GroupId)>, Vec<(i32, GroupId)>) {
        let c2 = &others[t2];
        let (tx, ty) = g.map.xy(c2.plot);
        let goes = |grp: GroupId| comes[t2].contains(&grp);
        let d2 = |grp: GroupId| {
            if !goes(grp) {
                return i32::MAX;
            }
            g.group_get_head_unit(grp).map_or(i32::MAX, |h| {
                let (x, y) = g.map.xy(g.unit_plot(h));
                g.plot_distance(x, y, tx, ty)
            })
        };
        let mut order: Vec<(i32, GroupId)> = groups.iter().copied().filter(|&(_, grp)| tagged(g, grp) != Some(c2.plot) || !goes(grp)).collect();
        order.sort_by_key(|&(d, grp)| (tagged(g, grp) != Some(cand.plot), d, grp));
        let mut keep: Vec<(i32, GroupId)> = Vec::new();
        let mut second: Vec<(i32, GroupId)> = groups.iter().filter(|&&(_, grp)| tagged(g, grp) == Some(c2.plot) && goes(grp)).map(|&(_, grp)| (d2(grp), grp)).collect();
        let mut n = 0;
        for (d, grp) in order {
            if n < cap || !goes(grp) || far[t2].contains(&grp) {
                n += size(grp);
                keep.push((d, grp));
            } else {
                second.push((d2(grp), grp));
            }
        }
        keep.sort();
        second.sort();
        (keep, second)
    };
    // The force against `t2` takes it (with the march reserve, or at acceptable odds once under
    // way), and the units it needs.
    let takes = |t2: usize, second: &[(i32, GroupId)], reserve: bool| -> Option<i32> {
        let c2 = &others[t2];
        let all: Vec<UnitId> = second.iter().flat_map(|&(_, grp)| g.groups[grp].units.iter().copied()).collect();
        let mut force: Vec<UnitId> = all.iter().copied().filter(|&u| fights(g, u)).collect();
        force.sort_by_key(|&u| (std::cmp::Reverse(attack_power(g, u)), u));
        let need2 = need_for(g, team, c2, &force);
        if force.is_empty() || need2 > force.len() as i32 || c2.visible && !covers(g, c2.city, c2.plot, &visible_defenders(g, team, c2.plot), &all, reserve, true) {
            return None;
        }
        Some(need2)
    };
    let chosen = match running {
        Some(t2) => {
            let (keep, second) = assign(t2);
            takes(t2, &second, false).filter(|_| units_in(g, &keep) >= need).map(|need2| (t2, need2, keep, second))
        }
        None => {
            let mut best: Option<(i64, usize, i32, Vec<(i32, GroupId)>, Vec<(i32, GroupId)>)> = None;
            for t2 in 0..others.len() {
                let (keep, second) = assign(t2);
                if second.is_empty() || units_in(g, &keep) < cap {
                    continue;
                }
                let Some(need2) = takes(t2, &second, true) else { continue };
                let c2 = &others[t2];
                let score = c2.value as i64 * 1000 / (need2 as i64 * 100 + c2.dist as i64 * 25 + 200);
                if best.as_ref().map_or(true, |b| score > b.0) {
                    best = Some((score, t2, need2, keep, second));
                }
            }
            best.map(|(_, t2, need2, keep, second)| (t2, need2, keep, second))
        }
    };
    let (t2, need2, keep, surplus) = chosen?;
    Some(Split { keep, second: others[t2], need: need2, surplus })
}

/// The operation against `cand` (needing `need` units) with our stacks `groups` (distance to
/// it, group; nearest first).
fn build_op(g: &Game, v: &mut View, cand: Cand, need: i32, groups: Vec<(i32, GroupId)>) -> Option<Op> {
    let p = v.p;
    let team = v.team;
    let tp = cand.plot;
    let (tx, ty) = g.map.xy(tp);
    let owner_team = g.players[g.cities[cand.city].owner].team;
    let at_war = g.at_war(team, owner_team);
    if groups.is_empty() {
        return None;
    }
    // Commit: at war every stack; against barbarians the nearest until the force covers the
    // city twice over (stacks get delayed: healing, a city in peril), plus whatever already
    // stands near it or is on its way.
    let mut committed: Vec<GroupId> = Vec::new();
    let mut n_units = 0;
    let enough = need * 2 + 2;
    for &(d, grp) in &groups {
        if !cand.civ && n_units >= enough && d > 3 && tagged(g, grp) != Some(tp) {
            continue;
        }
        committed.push(grp);
        n_units += stack_units(g, grp);
    }
    let units_of = |pred: &dyn Fn(i32, GroupId) -> bool| -> Vec<UnitId> {
        let mut out = Vec::new();
        for &(d, grp) in &groups {
            if committed.contains(&grp) && pred(d, grp) {
                out.extend(g.groups[grp].units.iter().copied().filter(|&u| !crate::magic::spared_caster(g, u)));
            }
        }
        out
    };
    let all = units_of(&|_, _| true);
    let near = units_of(&|d, _| d <= 2);
    let adj: Vec<UnitId> = units_of(&|d, _| d <= 1).into_iter().filter(|&u| g.unit_moves_left(u) > 0).collect();
    // The casters marching with those stacks, whose casts open the strike.
    let casters_of = |pred: &dyn Fn(i32, GroupId) -> bool| -> Vec<UnitId> {
        let mut out = Vec::new();
        for &(d, grp) in &groups {
            if committed.contains(&grp) && pred(d, grp) {
                out.extend(g.groups[grp].units.iter().copied().filter(|&u| crate::magic::spared_caster(g, u)));
            }
        }
        out
    };
    let (c_all, c_near) = (casters_of(&|_, _| true), casters_of(&|d, _| d <= 2));
    let c_adj: Vec<UnitId> = casters_of(&|d, _| d <= 1).into_iter().filter(|&u| !g.units[u].has_casted).collect();
    // (Heroes and veterans count: below their odds they attack last in the strike, but they do.)
    let defs = visible_defenders(g, team, tp);
    // We commit to marching only with a confident force (a reserve to spare: `spare = true`), so
    // stacks do not advance understrength; but once a committed force is positioned next to or
    // beside the city it strikes at ACCEPTABLE odds (`spare = false`: it expects to clear the
    // defenders, without insisting on keeping a reserve) rather than retreating to muster an
    // overwhelming force against a target that only hardens while it waits. Taking territory at
    // acceptable risk is the point; a lone unit still never qualifies (it cannot clear a city).
    let forecast = crate::military::forecast_on(g, p);
    // On the forecast (switch `FORECAST`): the adjacent ring's battles this turn, pressing on
    // as the rules allow (`forecast::decide_assault`, which the strike reads to go on), take the
    // city at the strike's bar ([`strike_bar`]), or decisively ([`DECISIVE_BAR`], the reserve of
    // the rule below).
    // (Also, as the strike's own rule: a city whose guards the ring's battles wear down at a
    // trade that favours us, `Est::trade_favours`; a guarded city is never taken in one turn's
    // battles.)
    let mut ring_trade = false;
    let ring = if forecast && cand.visible && at_war && !adj.is_empty() && !defs.is_empty() {
        let attacks = ring_attacks(g, p, tp, &adj);
        let bar = strike_bar(g, p);
        let n_units = attacks.iter().map(|a| a.0.len() as i32).sum::<i32>();
        crate::forecast::decide_assault(g, Some(&v.forecasts), &attacks, tp, &[bar, DECISIVE_BAR], None).map(|f| {
            ring_trade = crate::forecast::Est::of(&f).trade_favours(n_units);
            f.falls_permille
        })
    } else {
        None
    };
    let (ok_all, ok_near, ok_adj) = if cand.visible {
        (
            covers_with(g, cand.city, tp, &defs, &all, &c_all, true, true),
            covers_with(g, cand.city, tp, &defs, &near, &c_near, false, true),
            // (Without the casters: they make a strike decisive below, never a marginal one go a
            // turn before the reinforcements that would make it decisive.)
            if forecast && at_war && !defs.is_empty() {
                ring.is_some_and(|r| r >= strike_bar(g, p)) || ring_trade
            } else {
                !adj.is_empty() && covers(g, cand.city, tp, &defs, &adj, false, false)
            },
        )
    } else {
        // Unseen: a scouting-sized force goes to look. Capped (not the assumed defender count,
        // which grows as a barb town arms with age -- that made the needed force climb out of
        // reach so the army mustered forever and never marched to reveal the town). Once the
        // stack reaches the assembly ring and the real defenders show, the visible branch above
        // decides: strike at acceptable odds, or step back if it turns out too strong.
        let n = ((cand.n_def + 2) as usize).min(4);
        (all.len() >= n, near.len() >= n, false)
    };
    // The demonic side loses with the timer while a lifeboat stands: it does not wait at home for a clear
    // edge, but marches with as many as the defenders. The strike still asks for its odds.
    let ok_all = ok_all || all.len() as i32 >= cand.n_def.max(1) && crate::ending::stance(g, p) == crate::ending::Stance::Destroy && g.city_is_lifeboat(cand.city);
    // Concentrate before a MARGINAL strike. The adjacent ring may clear the city at acceptable
    // odds (`ok_adj`, no reserve) yet bounce; `strike()` only pools units a single plot away, so a
    // committed stack one plot out is left out of the fight (measured: a city struck by 8 while
    // another 8 stood one plot back). If that farther stack can reach an adjacent plot THIS turn
    // and the combined force would then take the city decisively (with a reserve), hold the
    // adjacent stacks and step the farther one in (StepIn) instead of striking piecemeal -- they
    // strike together next turn. Strictly one turn: a stack that cannot close this turn is not
    // counted, so a city that only hardens is still struck now at acceptable odds, and a ring that
    // already wins with a reserve (`adj_decisive`) strikes now regardless.
    if cand.visible && !c_all.is_empty() && crate::trace_on(p) {
        // (Trace) Where our casters change the force estimates.
        let decisive = !adj.is_empty() && covers_with(g, cand.city, tp, &defs, &adj, &c_adj, true, false);
        let without = (covers(g, cand.city, tp, &defs, &all, true, true), covers(g, cand.city, tp, &defs, &near, false, true), ok_adj && covers(g, cand.city, tp, &defs, &adj, true, false));
        if without != (ok_all, ok_near, decisive) {
            crate::trace!(g, p, "  casters count on {}: {} casters, covers (all, near, adjacent with a reserve) {:?} without them {:?}; defenders {:?} lose {:?} to {} adjacent casters", g.cities[cand.city].name, c_all.len(), (ok_all, ok_near, decisive), without, defs.iter().map(|&d| g.unit_curr_hit_points(d)).collect::<Vec<_>>(), crate::magic::planned_soften(g, tp, &defs, &c_adj), c_adj.len());
        }
    }
    // (On the forecast: decisive at [`DECISIVE_BAR`]; with casters next to the city, also when
    // the simulation of their casts says so -- the forecast does not play the casts before the
    // strike.)
    let adj_decisive = if ring.is_some() {
        ring.is_some_and(|r| r >= DECISIVE_BAR) || !c_adj.is_empty() && covers_with(g, cand.city, tp, &defs, &adj, &c_adj, true, false)
    } else {
        !adj.is_empty() && (ok_adj || !c_adj.is_empty()) && covers_with(g, cand.city, tp, &defs, &adj, &c_adj, true, false)
    };
    if g.telemetry.on() && ring.is_some() {
        // The record beside round 7g's ring (`covers`, without a reserve).
        let old = covers(g, cand.city, tp, &defs, &adj, false, false);
        let class = match (old, ok_adj) {
            (true, true) => "agree_go",
            (false, false) => "agree_hold",
            (false, true) => "new_attack",
            (true, false) => "new_decline",
        };
        let (x, y) = (tx, ty);
        let r = ring.unwrap_or(-1);
        g.tel_decision(p, "attack_rule", &format!("phase:{class}"), "forecast", 1, || format!("{{\"site\":\"phase\",\"class\":\"{class}\",\"x\":{x},\"y\":{y},\"p_take\":{r},\"n_att\":{},\"n_def\":{},\"decisive\":{adj_decisive}}}", adj.len(), defs.len()));
    }
    let concentrate = ok_adj
        && !adj_decisive
        && {
            let mut strikeable = adj.clone();
            for &(d, grp) in &groups {
                if d != 2 || !committed.contains(&grp) {
                    continue;
                }
                let Some(h) = g.group_get_head_unit(grp) else { continue };
                let closes = v.flood.run(g, h, 2, false).into_iter().any(|r| {
                    if r.turns != 0 || g.map.plots[r.plot].plot_city.is_some() {
                        return false;
                    }
                    let (rx, ry) = g.map.xy(r.plot);
                    g.plot_distance(rx, ry, tx, ty) == 1
                        && !g.plot_is_visible_enemy_unit_for_unit(r.plot, h)
                        && g.unit_can_move_into(h, r.plot, false, false, false)
                });
                if closes {
                    strikeable.extend(g.groups[grp].units.iter().copied());
                }
            }
            strikeable.len() > adj.len() && covers_with(g, cand.city, tp, &defs, &strikeable, &c_near, true, true)
        };
    // Strike when the adjacent ring is decisive, or when no one-turn concentration would improve
    // it; otherwise defer one turn to concentrate. `concentrate` implies `ok_near` and `ok_all`
    // (strikeable is a subset of near and all), so a deferred strike lands on StepIn, never Gather.
    let strike_now = adj_decisive || ok_adj && !concentrate;
    let phase = if !at_war {
        Phase::Gather
    } else if strike_now {
        Phase::Strike
    } else if !ok_all {
        Phase::Gather
    } else if ok_near {
        Phase::StepIn
    } else {
        Phase::March
    };
    // Prediction ledger (docs/CALIBRATION.md): the adjacent ring's simulation against the city
    // when a strike this turn is in question (at war, defenders seen, a stack next to it).
    if g.telemetry.on() && cand.visible && at_war && !adj.is_empty() {
        let s = covers_sim(g, cand.city, tp, &defs, &adj, false, false);
        let (n_def, n_adj, n_all) = (defs.len(), adj.len(), all.len());
        g.tel_prediction(
            p,
            Prediction::new("assault", Outcome::CityCapturedBy { city: cand.city, team }, ASSAULT_HORIZON, s.p_fall / 10).score(s.hp_left as i64).acted(strike_now),
            || {
                Obj::new()
                    .b("vs_civ", cand.civ)
                    .s("phase", &format!("{phase:?}"))
                    .b("ok_all", ok_all)
                    .b("ok_near", ok_near)
                    .b("ok_adj", ok_adj)
                    .b("decisive", adj_decisive)
                    .b("concentrate", concentrate)
                    .b("covers", s.used.is_some())
                    .i("n_def", n_def as i64)
                    .i("n_adj", n_adj as i64)
                    .i("n_all", n_all as i64)
                    .i("best", s.best as i64)
                    .i("casters", c_adj.len() as i64)
                    .end()
            },
        );
        // The rules' forecast of the same ring (`forecast.rs`), recorded beside it.
        crate::predict::city2(g, Some(&v.forecasts), "assault2", p, cand.city, &adj, ASSAULT_HORIZON, strike_now);
    }
    let reference = committed.iter().find_map(|&grp| g.group_get_head_unit(grp));
    let rally = rally_city(g, p, tp, &committed);
    let assembly = reference.and_then(|r| assembly_plot(g, v, r, tp, rally));
    let staging = reference.and_then(|r| staging_plot(g, r, tp, assembly));
    crate::trace!(
        g,
        p,
        "campaign vs {} ({}, {} defenders{}): {:?}, {} stacks / {} units (need {}), near {}, adjacent {} [war {} ok {}/{}/{} age {} dist {}]",
        g.cities[cand.city].name,
        if cand.civ { "civ" } else { "barbarian" },
        cand.n_def,
        if cand.visible { "" } else { " assumed" },
        phase,
        committed.len(),
        all.len(),
        need,
        near.len(),
        adj.len(),
        at_war,
        ok_all,
        ok_near,
        ok_adj,
        g.game_turn() - g.cities[cand.city].game_turn_acquired,
        cand.dist
    );
    let probe = phase == Phase::Strike && !ok_adj;
    Some(Op { city: cand.city, plot: tp, civ: cand.civ, phase, groups: committed, rally, assembly, staging, struck: false, at_war, need, have: all.len() as i32, probe })
}

/// The cities nearest its target an operation chooses its rally city among.
const RALLIES_ASKED: usize = 8;

/// The rally city of an operation against `tp` with our stacks `groups`: of our cities nearest it on its
/// landmass, the one that costs the army the fewest turns of marching. Each soldier's march to it counts
/// once, and his march on from it to the target twice (the enemy is awake by then); one with no way to it
/// (closed borders, before the war opens them) costs the turns of a war in place of that march. The nearest
/// city with no stacks; None when no stack has a way to any.
fn rally_city(g: &Game, p: PlayerId, tp: PlotIdx, groups: &[GroupId]) -> Option<PlotIdx> {
    let (tx, ty) = g.map.xy(tp);
    let area = g.map.plots[tp].area;
    let mut cities: Vec<(i32, CityId)> =
        g.players[p].cities.iter().filter(|&&c| g.map.plots[g.city_plot(c)].area == area).map(|&c| (g.plot_distance(tx, ty, g.cities[c].x, g.cities[c].y), c)).collect();
    cities.sort();
    if groups.is_empty() {
        return cities.first().map(|&(_, c)| g.city_plot(c));
    }
    let lost = crate::grand_plan::war_turns(g);
    let team = g.players[p].team;
    let mut ways = Ways::default();
    let mut best: Option<(i32, PlotIdx)> = None;
    let target = g.map.plots[tp].plot_city;
    for (dist, c) in cities.into_iter().take(RALLIES_ASKED) {
        let from = g.city_plot(c);
        // The marches on are measured by one flood from the target; the marches to the city take one of
        // their own, so a city whose marches on cost too much already is not asked for them.
        let mut cost: i32 = groups
            .iter()
            .map(|&grp| {
                let on = target.and_then(|t| ways.turns(g, team, &g.groups[grp].units, from, t)).unwrap_or(dist);
                stack_units(g, grp).max(1) * 2 * on
            })
            .sum();
        let mut comes = false;
        for &grp in groups {
            if best.is_some_and(|b| cost >= b.0) {
                break;
            }
            let march = ways.march(g, grp, c).filter(|&t| t < lost);
            comes |= march.is_some();
            cost += stack_units(g, grp).max(1) * march.unwrap_or(lost);
        }
        if comes && best.map_or(true, |b| cost < b.0) {
            best = Some((cost, from));
        }
    }
    best.map(|b| b.1)
}

/// Where the campaign gathers the army of `p` for the war it prepares on team `target`: the rally city of
/// the operation [`plan`] would build now. None without one (no city of theirs revealed, say).
pub(crate) fn gathering_plot(g: &Game, p: PlayerId, target: TeamId) -> Option<PlotIdx> {
    let mut ways = Ways::default();
    let (cand, need, _) = choose_target(g, p, &mut ways).filter(|(c, ..)| c.civ && g.players[g.cities[c.city].owner].team == target)?;
    let groups: Vec<GroupId> = op_groups(g, p, &cand, need, &mut ways).into_iter().map(|(_, grp)| grp).collect();
    if groups.is_empty() {
        return None;
    }
    rally_city(g, p, cand.plot, &groups)
}

/// The plot two plots from the target where the stacks gather: land we can enter, no enemy
/// unit on it; one from which the city can be seen (high ground: the stacks there see its
/// garrison and decide without stepping next to it), then the best defense, nearest our rally
/// city.
fn assembly_plot(g: &Game, v: &View, reference: UnitId, tp: PlotIdx, rally: Option<PlotIdx>) -> Option<PlotIdx> {
    let (tx, ty) = g.map.xy(tp);
    let sight = g.unit_visibility_range(reference);
    let mut best: Option<(PlotIdx, i32)> = None;
    for dx in -2..=2 {
        for dy in -2..=2 {
            let Some(q) = g.plot_xy(tx, ty, dx, dy) else { continue };
            let (qx, qy) = g.map.xy(q);
            if g.plot_distance(qx, qy, tx, ty) != 2 || !g.map.plots[q].revealed[v.team] || g.plot_is_water(q) || g.plot_is_impassable(q) {
                continue;
            }
            if g.map.plots[q].plot_city.is_some() || g.plot_is_visible_enemy_unit_for_unit(q, reference) || !g.unit_can_move_into(reference, q, false, false, false) {
                continue;
            }
            let from_rally = rally.map_or(0, |r| {
                let (rx, ry) = g.map.xy(r);
                g.plot_distance(qx, qy, rx, ry)
            });
            let sees = g.plot_can_see_plot(q, tp, v.team, sight, None);
            let score = i32::from(sees) * 1000 + g.plot_defense_modifier(q, Some(v.team), true) * 2 - from_rally * 10 - v.danger_at(q) / 200;
            if best.map_or(true, |(_, s)| score > s) {
                best = Some((q, score));
            }
        }
    }
    best.map(|(q, _)| q)
}

/// The plot next to the target the stacks step onto: next to the assembly plot, best defense.
fn staging_plot(g: &Game, reference: UnitId, tp: PlotIdx, assembly: Option<PlotIdx>) -> Option<PlotIdx> {
    let (tx, ty) = g.map.xy(tp);
    let mut best: Option<(PlotIdx, i32)> = None;
    let team = g.unit_get_team(reference);
    for dir in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(tx, ty, DirectionType::from_usize(dir)) else { continue };
        if g.plot_is_water(q) || g.plot_is_impassable(q) || g.map.plots[q].plot_city.is_some() || g.plot_is_visible_enemy_unit_for_unit(q, reference) {
            continue;
        }
        if !g.unit_can_move_into(reference, q, false, false, false) {
            continue;
        }
        let (qx, qy) = g.map.xy(q);
        let from_assembly = assembly.map_or(0, |a| {
            let (ax, ay) = g.map.xy(a);
            g.plot_distance(qx, qy, ax, ay)
        });
        let score = g.plot_defense_modifier(q, Some(team), true) - from_assembly * 100;
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((q, score));
        }
    }
    best.map(|(q, _)| q)
}

// ----------------------------------------------------------------------------
// Orders
// ----------------------------------------------------------------------------

/// End the group's turn if it is still waiting for orders.
fn finish(g: &mut Game, grp: GroupId) {
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
}

/// Orders of an operation carry its target as the group's mission AI (C++
/// `AI_setMissionAI(MISSIONAI_ASSAULT, pTargetPlot)`), saved with the game: the next turn's plan
/// knows which stacks are already committed to which city, so the target stays put.
fn order(g: &mut Game, grp: GroupId, mission: MissionType, x: i32, y: i32, flags: i32, tp: PlotIdx) {
    if mission == MissionType::MISSION_MOVE_TO {
        if let Some(to) = g.map.plot_xy(x, y) {
            if !crate::stranded::may_leave_investment(g, grp, to) {
                hold_for(g, grp, tp);
                return;
            }
            // A raid war's enemy's land is closed to the stack (raid_wars.rs).
            let p = g.groups[grp].owner;
            if matches!(crate::raid_wars::step(g, p, grp, to, flags), crate::raid_wars::Step::Closed) {
                crate::trace!(g, p, "raid war: stack {:?} does not march to {:?} (its turn would end on a raid enemy's land)", grp, g.map.xy(to));
                g.tel_decision(p, "raid_war", "kept_out", "off_limits", 1, String::new);
                hold_for(g, grp, tp);
                return;
            }
        }
    }
    g.group_push_mission(grp, mission, x, y, flags, false, false, Some(MissionAIType::MISSIONAI_ASSAULT), Some(tp), None);
}

/// [`order`] a move to `dest`, one turn of it: the rest of the path is dropped,
/// so the stack decides again next turn (an AI group on a multi-turn mission gets no orders until it ends,
/// C++ `CvSelectionGroup::doTurn`: stacks walked on to plots chosen for an earlier phase while
/// the force they were part of dwindled, or past cities of ours in peril while gathering).
fn march(g: &mut Game, grp: GroupId, dest: PlotIdx, tp: PlotIdx) {
    let (x, y) = g.map.xy(dest);
    order(g, grp, MissionType::MISSION_MOVE_TO, x, y, 0, tp);
    if alive(g, grp) && !g.groups[grp].mission_queue.is_empty() && !g.group_ready_to_move(grp, false) {
        g.group_clear_mission_queue(grp);
    }
}

/// [`order`] the group to hold its ground (fortify, else sleep, else skip).
fn hold_for(g: &mut Game, grp: GroupId, tp: PlotIdx) {
    for m in [MissionType::MISSION_FORTIFY, MissionType::MISSION_SLEEP, MissionType::MISSION_SKIP] {
        if m == MissionType::MISSION_SKIP || crate::units::can_start(g, grp, m, -1, -1) {
            order(g, grp, m, -1, -1, 0, tp);
            return;
        }
    }
}

/// [`hold_for`], or, two plots or more from the target, the Raid order on the enemy city whose
/// countryside the stack stands on, or the one it keeps (`raids::at_hold`; docs/RAIDS.md,
/// section 9). The raiding stack keeps the operation's target as its mission AI.
fn hold_or_raid(g: &mut Game, v: &mut View, grp: GroupId, tp: PlotIdx) {
    if let Some(u) = g.group_get_head_unit(grp) {
        let ((x, y), (tx, ty)) = (g.map.xy(g.unit_plot(u)), g.map.xy(tp));
        if g.plot_distance(x, y, tx, ty) >= 2 && crate::raids::at_hold(g, v, grp, u) {
            if alive(g, grp) {
                g.group_ai_set_mission_ai(grp, Some(MissionAIType::MISSIONAI_ASSAULT), Some(tp), None);
            }
            return;
        }
    }
    hold_for(g, grp, tp);
}

/// The target city plot of the group's last campaign order (see `order`).
pub fn tagged(g: &Game, grp: GroupId) -> Option<PlotIdx> {
    if g.groups[grp].ai_mission_ai_type != Some(MissionAIType::MISSIONAI_ASSAULT) {
        return None;
    }
    g.group_ai_get_mission_ai_plot(grp)
}

/// Turns within which the stacks of an operation under way ([`under_way`]) reach the assembly
/// ring of its target (the flood of [`approach`]).
pub(crate) const MARCH_TURNS: i32 = 12;

/// Our operation against `enemy` is under way (diplomacy's cash-out, docs/AI.md "Diplomacy"):
/// the campaign's target is a city of theirs, the force on its landmass covers it, the stacks
/// committed to it hold the force it needs, and the nearest of them reaches the ring two plots
/// from it within [`MARCH_TURNS`] turns. The target city and those turns (0: there). A pure
/// read of the game: the operation of this turn's plan, as [`choose_target`] chooses it.
pub(crate) fn under_way(g: &Game, p: PlayerId, enemy: TeamId) -> Option<(CityId, i32)> {
    let (cand, need, feasible) = choose_target(g, p, &mut Ways::default())?;
    if !cand.civ || !feasible || g.players[g.cities[cand.city].owner].team != enemy {
        return None;
    }
    let (tx, ty) = g.map.xy(cand.plot);
    let mut lead: Option<(i32, UnitId)> = None;
    let mut committed = 0;
    for &grp in &g.players[p].groups {
        if tagged(g, grp) != Some(cand.plot) {
            continue;
        }
        let Some(h) = g.group_get_head_unit(grp) else { continue };
        committed += g.groups[grp].units.iter().filter(|&&u| fights(g, u)).count() as i32;
        let d = g.plot_distance(g.units[h].x, g.units[h].y, tx, ty);
        if lead.map_or(true, |(b, bu)| (d, h) < (b, bu)) {
            lead = Some((d, h));
        }
    }
    let (d, h) = lead?;
    if committed < need {
        return None;
    }
    if d <= 2 {
        return Some((cand.city, 0));
    }
    let on_ring = |r: &crate::reach::Reached| {
        let (rx, ry) = g.map.xy(r.plot);
        g.plot_distance(rx, ry, tx, ty) == 2 && g.map.plots[r.plot].plot_city.is_none()
    };
    let mut flood = crate::reach::Flood::default();
    let reach = flood.run_nearest(g, h, MARCH_TURNS, false, |r| on_ring(&r));
    reach.iter().filter(|r| on_ring(r)).map(|r| r.turns).min().map(|t| (cand.city, t))
}

/// Move the group to `dest`; when the rules find no path, to the reached plot nearest it that they
/// find a path to.
fn go(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, dest: PlotIdx, tp: PlotIdx) {
    let here = g.unit_plot(u);
    if here == dest {
        hold_or_raid(g, v, grp, tp);
        return;
    }
    // (Haste is an aura since 2026-12-08: the stack already has it at the turn's start.)
    march(g, grp, dest, tp);
    if alive(g, grp) && g.group_ready_to_move(grp, false) && g.units.contains(u) && g.unit_moves_left(u) > 0 {
        // No path: the reached plot nearest the destination.
        let (dx, dy) = g.map.xy(dest);
        let reach = v.flood.run(g, u, 8, false);
        let (hx, hy) = g.map.xy(here);
        let now = g.plot_distance(hx, hy, dx, dy);
        let mut nearer: Vec<(i32, i32, PlotIdx)> = reach
            .iter()
            .map(|r| {
                let (rx, ry) = g.map.xy(r.plot);
                (g.plot_distance(rx, ry, dx, dy), r.turns, r.plot)
            })
            .filter(|&(d, ..)| d < now && d >= 1)
            .collect();
        nearer.sort();
        if let Some((q, _)) = crate::naval::first_with_a_sea_way(g, grp, nearer.into_iter().map(|(_, turns, q)| (q, turns)).collect()) {
            march(g, grp, q, tp);
        }
    }
    finish(g, grp);
}

/// Move toward the ring `ring` plots from the target: the reached plot on it, with a way there, the
/// group gets to first (the operation's assembly or staging plot on equal turns, so stacks meet; then the
/// best defense), else toward the operation's plot along the rules' path.
fn approach(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, op: &Op, ring: i32) {
    let here = g.unit_plot(u);
    let preferred = if ring == 1 { op.staging } else { op.assembly };
    let (tx, ty) = g.map.xy(op.plot);
    let team = v.team;
    let on_ring = |r: &crate::reach::Reached| {
        let (rx, ry) = g.map.xy(r.plot);
        g.plot_distance(rx, ry, tx, ty) == ring && g.map.plots[r.plot].plot_city.is_none()
    };
    // The flood stops past the turn it first arrives on the ring (the choice is the fewest turns).
    let reach = v.flood.run_nearest(g, u, 12, false, |r| on_ring(&r));
    let mut plots: Vec<crate::reach::Reached> = reach.iter().filter(|r| on_ring(r)).copied().collect();
    plots.sort_by_key(|r| (r.turns, Some(r.plot) != preferred, std::cmp::Reverse(g.plot_defense_modifier(r.plot, Some(team), true)), r.plot));
    let best = crate::naval::first_with_a_sea_way(g, grp, plots.into_iter().map(|r| (r.plot, r)).collect()).map(|(_, r)| r);
    crate::trace!(g, v.p, "  approach {:?} at {:?} -> ring {} of {:?}: {:?} (reach {}, preferred {:?})", grp, g.map.xy(here), ring, (tx, ty), best.map(|r| (g.map.xy(r.plot), r.turns)), reach.len(), preferred.map(|q| g.map.xy(q)));
    match best {
        Some(r) if r.plot == here => hold_or_raid(g, v, grp, op.plot),
        Some(r) => {
            march(g, grp, r.plot, op.plot);
            finish(g, grp);
        }
        None => match preferred.or(op.assembly).or(op.staging) {
            Some(dest) => go(g, v, grp, u, dest, op.plot),
            None => go(g, v, grp, u, op.rally.unwrap_or(here), op.plot),
        },
    }
}

/// Siege engines in the group bombard the target: its guards and its soldiers (docs/SIEGES.md).
/// The mission's own test is the rule's: a unit that can bombard (`Game::unit_can_bombard`) has
/// a city in reach whose bombard would hurt something (`Game::city_bombard_hurts`).
fn bombard(g: &mut Game, grp: GroupId, op: &Op) {
    if g.cities.contains(op.city) && crate::units::can_start(g, grp, MissionType::MISSION_BOMBARD, -1, -1) {
        crate::units::push(g, grp, MissionType::MISSION_BOMBARD, -1, -1, 0, false);
    }
}

/// `Game::group_get_bombard_turns` for unit `u` alone in its group against city `c`: the strike
/// takes each attacker out of its stack before ordering its attack, so this is the group the rule
/// weighs. -1: no bombard rate (nor a bomber in the area); 0: no guard, or the least damaged one
/// killed within the turn.
fn lone_bombard_turns(g: &Game, u: UnitId, c: CityId) -> i32 {
    let owner = g.units[u].owner;
    let has_bomber = g.map.areas[g.unit_area(u)].num_ai_units[owner][UnitAIType::UNITAI_ATTACK_AIR] > 0;
    let rate = g.unit_bombard_rate(u);
    let ignore = has_bomber || rate > 0 && g.unit_ignore_building_defense(u);
    let total = if has_bomber { 16 } else { 0 } + rate.max(0);
    if total == 0 {
        return -1;
    }
    let mut turns = g.city_guard_units(c).iter().map(|&u| 100 - g.units[u].damage).max().unwrap_or(0);
    if !ignore {
        turns = turns * 100 / 25.max(100 - g.cities[c].building_bombard_defense);
    }
    turns / 8.max(total)
}

/// Would the rules turn an attack order of unit `u` (alone in its group) on city `c` into a
/// bombard? `Game::group_attack_force`: an AI group's attack on an enemy city bombards instead
/// (and ends the group's moves) while its bombard turns are 1 to 7. Such a siege engine waits in
/// the strike: there is a wall left to batter.
pub(crate) fn attack_would_bombard(g: &Game, u: UnitId, c: CityId) -> bool {
    let team = g.unit_get_team(u);
    !g.players[g.units[u].owner].human && g.plot_get_team(g.city_plot(c)).is_some_and(|t| g.teams[team].at_war[t]) && (1..8).contains(&lone_bombard_turns(g, u, c))
}

/// Is the group committed to an operation past gathering (marching, stepping in, striking)?
/// Such a stack leaves our cities in peril to their garrisons: the threat usually comes from
/// the city it marches on, and turning back each time it appears stalled the sieges (measured:
/// fewer cities taken, from civs and barbarians, and no fewer lost).
pub fn on_the_move(v: &View, grp: GroupId) -> bool {
    v.campaign.op_of(grp).is_some_and(|i| v.campaign.ops[i].phase != Phase::Gather)
}

/// Is the group next to the target of an operation that strikes this turn?
pub fn striking(g: &Game, v: &View, grp: GroupId) -> bool {
    let Some(op) = v.campaign.op_of(grp).map(|i| &v.campaign.ops[i]) else { return false };
    if op.phase != Phase::Strike {
        return false;
    }
    let (tx, ty) = g.map.xy(op.plot);
    g.group_get_head_unit(grp).is_some_and(|h| {
        let (x, y) = g.map.xy(g.unit_plot(h));
        g.plot_distance(x, y, tx, ty) <= 1
    })
}

/// Orders for a stack committed to an operation. `early`: called before hunting, when only
/// war operations and barbarian operations past gathering act. True if the group acted.
pub fn act(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, early: bool) -> bool {
    plan(g, v);
    let Some(i) = v.campaign.op_of(grp) else { return false };
    let op = v.campaign.ops[i].clone();
    if !g.cities.contains(op.city) || g.cities[op.city].owner == v.p {
        return false;
    }
    let here = g.unit_plot(u);
    let (x, y) = g.map.xy(here);
    let (tx, ty) = g.map.xy(op.plot);
    let dist = g.plot_distance(x, y, tx, ty);
    // Against barbarians, a stack still gathering its force hunts first (unless it stands next
    // to the city: it steps back); once the force is there it marches (hunting would scatter
    // it again).
    if early && !op.civ && op.phase == Phase::Gather && dist > 1 {
        return false;
    }
    if dist <= 1 && crate::trace_on(v.p) {
        let a = crate::military::assess(g, grp, op.plot);
        let ours: Vec<String> = g.groups[grp].units.iter().map(|&o| g.d.units[g.units[o].unit_type].base.type_.trim_start_matches("UNIT_").to_string()).collect();
        let theirs: Vec<String> = g.map.plots[op.plot].units.iter().map(|&o| format!("{}({}%)", g.d.units[g.units[o].unit_type].base.type_.trim_start_matches("UNIT_"), 100 - g.units[o].damage)).collect();
        // (Our army units on the plots around the city: a single-unit stack with others around
        // is part of a joint strike, not a lone camp.)
        let around: usize = (0..DirectionType::NUM)
            .filter_map(|dir| g.plot_direction(tx, ty, DirectionType::from_usize(dir)))
            .map(|q| g.map.plots[q].units.iter().filter(|&&o| g.units[o].owner == v.p && is_army_unit(g, o)).count())
            .sum();
        crate::trace!(g, v.p, "stack {:?} ({} units) next to {} (defense {}%, {:?}, {} of ours around): {:?} ours {:?} theirs {:?}", grp, g.groups[grp].units.len(), g.cities[op.city].name, g.city_defense_modifier(op.city, false), op.phase, around, a, ours, theirs);
    }
    match op.phase {
        Phase::Strike if dist <= 1 => {
            crate::raids::stop_raiding(g, v, grp, op.city);
            if !op.struck {
                v.campaign.ops[i].struck = true;
                strike(g, v, &op);
            }
            if alive(g, grp) {
                finish(g, grp);
            }
        }
        Phase::Strike | Phase::StepIn => {
            if dist <= 1 {
                // The besieger: it does not raid the city it stands next to (raids.rs).
                crate::raids::stop_raiding(g, v, grp, op.city);
                bombard(g, grp, &op);
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    hold_for(g, grp, op.plot);
                }
            } else {
                // From the assembly ring only: a stack coming from afar would otherwise step
                // next to the city alone, ahead of the others.
                approach(g, v, grp, u, &op, if dist == 2 { 1 } else { 2 });
            }
        }
        Phase::March => {
            if dist <= 1 && g.groups[grp].units.len() >= 2 {
                // Here early: hold the ground (siege engines work on the walls), as the besieger.
                crate::raids::stop_raiding(g, v, grp, op.city);
                bombard(g, grp, &op);
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    hold_for(g, grp, op.plot);
                }
            } else if dist == 2 {
                hold_or_raid(g, v, grp, op.plot);
            } else {
                approach(g, v, grp, u, &op, 2);
            }
        }
        Phase::Gather => {
            // Too weak (or the war is not declared yet): gather in the rally city (at war; the
            // stacks committed against a barbarian town stay where they are, hunting raiders
            // and holding our cities, until the force is there: gathering them in one city bared
            // the others); a force almost strong enough that watches the city from the assembly
            // plot waits there for the rest (stepping back would lose sight of the garrison).
            let close = op.at_war && op.have * 10 >= op.need * 7;
            if dist == 2 && close && g.plot_is_visible(op.plot, v.team) {
                hold_or_raid(g, v, grp, op.plot);
                return true;
            }
            if dist <= 1 {
                crate::trace!(g, v.p, "stack {:?} ({} units) steps back from {}", grp, g.groups[grp].units.len(), g.cities[op.city].name);
                if close {
                    if let Some(a) = op.assembly {
                        go(g, v, grp, u, a, op.plot);
                        return true;
                    }
                }
            }
            if !op.civ && dist > 1 {
                return false;
            }
            // (A stack without a way there has its other work.)
            let Some(r) = op.rally.filter(|&r| crate::naval::has_way(g, grp, r)) else { return false };
            go(g, v, grp, u, r, op.plot);
        }
    }
    true
}

/// The odds (per mille) below which a precious unit attacks only last in a strike, and a stack it
/// would lead into an assault holds (0: any odds). More Naval AI's `AI_getBestGroupAttacker`
/// (Sephi's block): a hero at 60% plus 1% a level and 5% a Wound (to 90%), a unit above level 4 at 70% plus 3% a level (at
/// most 95%). A hero returns after it dies, Wounded (`ffh_core::unit::fallen`); a high-level
/// veteran is worth several new units. Neither leads an attack it may well lose, nor is sacrificed to wear defenders
/// down; in a strike that takes the city, they finish what the others began.
pub(crate) fn precious_bar(g: &Game, u: UnitId) -> i32 {
    static HERO: std::sync::OnceLock<Option<PromotionType>> = std::sync::OnceLock::new();
    let unit = &g.units[u];
    let hero_promotion = *HERO.get_or_init(|| g.d.ty::<PromotionType>("PROMOTION_HERO"));
    let hero = unit.ai_type == Some(UnitAIType::UNITAI_HERO) || hero_promotion.is_some_and(|h| unit.has_promotion[h]);
    let level = unit.level.max(0);
    if hero {
        // A dead hero returns, Wounded (`ffh_core::unit::fallen`): risked more than FfH's 85%
        // allowed, a Wound's worth more carefully each time.
        (600 + 10 * level + 50 * unit.wounds).min(900)
    } else if level > 4 {
        (700 + 30 * level).min(950)
    } else {
        0
    }
}

/// The strike on the forecast (switch `FORECAST`) starts when the battles of the units next to the
/// city take it this turn with this chance (per mille; round 7h's phase at "every defender 70%
/// sure to fall") ...
pub const STRIKE_BAR: i32 = 650;
/// ... this chance for the conquerors (`BOLD_STRIKE`, round 7h's 60%) ...
pub const BOLD_STRIKE_BAR: i32 = 550;
/// ... and decisively, with the reserve the march wants (round 7g's 90%), at this chance: a strike
/// our casters alone opened (`Op::probe`), and the ring that strikes without waiting for the
/// stacks one plot out.
pub const DECISIVE_BAR: i32 = 900;

/// The strike's bar for player `p` ([`STRIKE_BAR`], [`BOLD_STRIKE_BAR`]).
fn strike_bar(g: &Game, p: PlayerId) -> i32 {
    if bold_striker(g, p) {
        BOLD_STRIKE_BAR
    } else {
        STRIKE_BAR
    }
}

/// The battles `p`'s units next to `tp` fight on it this turn, as the rules fight them: for each
/// plot next to it that holds one of `units`, every unit of ours there that can attack it (an
/// order from that plot commits them all: the formation, then the reserve on the next order),
/// the plot with the most first (`forecast::by_plot`'s order, which the strike follows).
fn ring_attacks(g: &Game, p: PlayerId, tp: PlotIdx, units: &[UnitId]) -> crate::forecast::Attacks {
    let mut plots: Vec<PlotIdx> = units.iter().filter_map(|&u| g.unit_plot_opt(u)).collect();
    plots.sort();
    plots.dedup();
    let mut out: crate::forecast::Attacks = plots
        .into_iter()
        .filter_map(|q| {
            let pool = g.engage_attackers(p, q, tp, ffh_core::engagement::WarTest::AtWar);
            (!pool.is_empty()).then_some((pool, q))
        })
        .collect();
    out.sort_by_key(|(u, q)| (std::cmp::Reverse(u.len()), *q));
    out
}

/// The squad the rules send when `p` orders an attack from `from` on `tp` naming none: the
/// strongest of the squads there of the units that can attack it (docs/ENGAGEMENTS.md, "Squads").
fn fighting_squad(g: &Game, p: PlayerId, from: PlotIdx, tp: PlotIdx) -> Vec<UnitId> {
    use ffh_core::engagement::{HitCtx, Side, WarTest};
    let pool = g.engage_attackers(p, from, tp, WarTest::AtWar);
    let ctx = HitCtx::new(from, tp);
    let squads = g.engage_attacking_squads(from, &pool, &ctx);
    g.engage_strongest_squad(&squads, Side::Attacker, &ctx).map_or_else(Vec::new, |i| squads[i].units())
}

/// The strike's attacks on the forecast (switch `FORECAST`): under engagements an order from a
/// plot is one battle of every unit of ours there that can attack (the auto formation, which
/// holds no hero back; the rest in reserve for the next order), so the order of single attackers
/// the strike computed from duel odds (collateral first, raised dead, the best odds, the cheapest
/// sacrifice, heroes last) chose nothing but the plot. Here: before each battle, the forecast of
/// the battles the units still able to attack fight this turn, pressing on as the rules allow
/// (`forecast::decide_assault`: a unit that fought the city fights it again), the plot with the
/// most of them first; the strike starts at [`strike_bar`] ([`DECISIVE_BAR`] for a probe) and
/// goes on while the rest takes the city at that bar, or at `military::TRADE_BAR` with more of
/// theirs expected to fall than ours (worn defenders heal if we stop). Each battle is ordered
/// from the first plot, by a unit of the squad the rules send from there (so a battle that
/// empties the city enters it), the one best able to take the city, out of its stack for the
/// order and back in after the battle. Returns the battles ordered.
fn strike_forecast(g: &mut Game, v: &mut View, op: &Op, pool: &[UnitId]) -> i32 {
    let p = v.p;
    let team = v.team;
    let tp = op.plot;
    let (tx, ty) = g.map.xy(tp);
    let next_to = |g: &Game, u: UnitId| {
        g.units.contains(u) && {
            let (x, y) = g.map.xy(g.unit_plot(u));
            g.plot_distance(x, y, tx, ty) == 1
        }
    };
    let mut done: Vec<UnitId> = Vec::new();
    let mut fights = 0;
    for _ in 0..48 {
        if !g.cities.contains(op.city) || g.cities[op.city].owner == p {
            break;
        }
        let defs = visible_defenders(g, team, tp);
        if defs.is_empty() {
            break;
        }
        // Who may order an attack: siege engines with walls left to batter wait (the rules would
        // turn their order into a bombard: [`attack_would_bombard`]), and a caster that marches
        // with the stack orders none.
        // (A unit with a later battle of its assault on the city left presses on: it needs neither
        // moves nor an attack; docs/ENGAGEMENTS.md.)
        let launchers: Vec<UnitId> = pool
            .iter()
            .copied()
            .filter(|&u| next_to(g, u) && !done.contains(&u) && (g.unit_moves_left(u) > 0 && !g.units[u].made_attack || g.unit_assault_left(u, tp)) && attack_power(g, u) > 0 && g.unit_can_attack(u))
            .filter(|&u| !attack_would_bombard(g, u, op.city) && !crate::magic::spared_caster(g, u))
            .collect();
        let attacks = ring_attacks(g, p, tp, &launchers);
        if attacks.is_empty() {
            break;
        }
        let bar = if fights == 0 && op.probe { DECISIVE_BAR } else { strike_bar(g, p) };
        let tel = g.telemetry.on();
        let checked = std::cell::Cell::new(-1);
        let e = crate::forecast::decide_assault(g, Some(&v.forecasts), &attacks, tp, &[bar, crate::military::TRADE_BAR], tel.then_some(&checked)).map(|f| crate::forecast::Est::of(&f));
        // A city's guards (docs/SIEGES.md) fight last and are never all killed in one battle, so
        // a turn's battles rarely take a guarded city: the assault also goes (and presses on)
        // while the trade favours us (`Est::trade_favours`): the guards of a besieged city
        // neither heal nor muster, so what the battles take off them stays taken. Not a probe's
        // first battle (it waits for a decisive one).
        let n_units = attacks.iter().map(|a| a.0.len() as i32).sum::<i32>();
        let siege_trade = |e: &crate::forecast::Est| !(fights == 0 && op.probe) && e.trade_favours(n_units);
        let go = e.is_some_and(|e| e.p_take >= bar || fights > 0 && e.p_take >= crate::military::TRADE_BAR && e.enemy_lost_x100 > e.own_lost_x100 || siege_trade(&e));
        if tel {
            // Round 7g's answer beside it: `covers` of the units able to attack (heroes below their
            // odds and casters below war wizard odds left out), the worn-down rule once started.
            let odds = |g: &Game, u: UnitId| g.plot_get_best_defender(tp, None, Some(p), Some(u), false, false, false).map_or(1000, |d| g.get_combat_odds(u, d));
            let able: Vec<UnitId> = pool
                .iter()
                .copied()
                .filter(|&u| next_to(g, u) && !done.contains(&u) && g.unit_moves_left(u) > 0 && !g.units[u].made_attack && attack_power(g, u) > 0 && g.unit_can_attack(u))
                .filter(|&u| !attack_would_bombard(g, u, op.city))
                .filter(|&u| !crate::magic::spared_caster(g, u) || odds(g, u) >= crate::magic::SPARED_CASTER_ODDS)
                .collect();
            let old_takes = !able.is_empty() && covers(g, op.city, tp, &defs, &able, fights == 0 && op.probe, false);
            let old_go = old_takes || fights > 0 && {
                let hp: i32 = defs.iter().map(|&d| g.unit_curr_hit_points(d)).sum();
                let max: i32 = defs.iter().map(|&d| g.unit_max_hit_points(d)).sum();
                hp * 2 <= max && able.len() >= defs.len()
            };
            if fights == 0 && !able.is_empty() {
                let s = covers_sim(g, op.city, tp, &defs, &able, op.probe, false);
                let (n_def, n_att) = (defs.len(), able.len());
                g.tel_prediction(
                    p,
                    Prediction::new("strike", Outcome::CityCapturedBy { city: op.city, team }, HORIZON_THIS_TURN, s.p_fall / 10).score(s.hp_left as i64).acted(go),
                    || Obj::new().b("vs_civ", op.civ).b("covers", old_takes).b("probe", op.probe).i("n_def", n_def as i64).i("n_att", n_att as i64).i("best", s.best as i64).end(),
                );
                crate::predict::city2(g, Some(&v.forecasts), "strike2", p, op.city, &launchers, HORIZON_THIS_TURN, go);
            }
            let site = if fights == 0 { "strike" } else { "strike_more" };
            let class = match (old_go, go) {
                (true, true) => "agree_go",
                (false, false) => "agree_hold",
                (false, true) => "new_attack",
                (true, false) => "new_decline",
            };
            let e0 = e.unwrap_or_default();
            let n_units: usize = attacks.iter().map(|a| a.0.len()).sum();
            g.tel_decision(p, "attack_rule", &format!("{site}:{class}"), "forecast", 1, || {
                format!(
                    "{{\"site\":\"{site}\",\"class\":\"{class}\",\"x\":{tx},\"y\":{ty},\"go\":{go},\"old\":{old_go},\"p_take\":{},\"own_lost_x100\":{},\"enemy_lost_x100\":{},\"n_att\":{},\"n_def\":{},\"full\":{},\"n_units\":{n_units},\"n_plots\":{},\"n_defs\":{},\"vs_civ\":{},\"city\":true}}",
                    e0.p_take,
                    e0.own_lost_x100,
                    e0.enemy_lost_x100,
                    e0.n_att,
                    e0.n_def,
                    checked.get(),
                    attacks.len(),
                    defs.len(),
                    op.civ
                )
            });
        }
        crate::trace!(g, p, "  strike step {}: {} plots, forecast {:?}, go {}", fights, attacks.len(), e, go);
        if !go {
            break;
        }
        if fights == 0 {
            let all: Vec<UnitId> = attacks.iter().flat_map(|a| a.0.iter().copied()).collect();
            crate::magic::bless(g, v, tp, &all);
        }
        // The battle of the first plot. The order names no squad, so the rules send the plot's
        // strongest ([`fighting_squad`]), and move the ordering unit's group in when the battle
        // leaves the city with no defender (a unit of it that fought, whatever its moves left).
        // So a unit of that squad orders: a launcher, the one best able to take the city (no
        // combat limit, then the strongest); else, the squad being another stack's, its own best.
        // Ordered by a unit outside the squad, a battle that emptied the city left it standing
        // empty, the orderer without moves (docs/AI_LOG.md, "The strike on the pressing-on
        // forecast"). Neither a siege engine whose order would be a bombard nor a caster that
        // marches with the stack orders.
        let from = attacks[0].1;
        let squad = fighting_squad(g, p, from, tp);
        let on_from = |u: UnitId| g.units.contains(u) && g.unit_plot(u) == from;
        let best = |u: UnitId| (g.units[u].combat_limit, attack_power(g, u), std::cmp::Reverse(u));
        let launcher = launchers.iter().copied().filter(|&u| on_from(u) && squad.contains(&u)).max_by_key(|&u| best(u));
        let of_squad = || squad.iter().copied().filter(|&u| on_from(u) && !done.contains(&u) && !attack_would_bombard(g, u, op.city) && !crate::magic::spared_caster(g, u)).max_by_key(|&u| best(u));
        let any = || launchers.iter().copied().filter(|&u| on_from(u)).max_by_key(|&u| best(u));
        let Some(u) = launcher.or_else(of_squad).or_else(any) else { break };
        crate::trace!(g, p, "  battle from {:?}: {} units, ordered by {}", g.map.xy(from), attacks[0].0.len(), g.d.units[g.units[u].unit_type].base.type_);
        // Out of its stack to order alone, and back in after the battle: the rules' army sync at
        // the battle's end makes each group an army (the oldest group keeps the army), so a
        // launcher left alone would stand in an army and a squad of its own for the rest of the
        // assault, and each battle would take the best unit out of the squad the forecast sends
        // (docs/AI_LOG.md, "The go-on gate and the strike's 60-89%, counted; the launcher
        // rejoins its stack").
        let stack = g.units[u].group.filter(|&grp| g.groups[grp].units.len() > 1);
        if stack.is_some() {
            g.unit_join_group(u, None, true);
        }
        let Some(grp) = g.units[u].group else { break };
        if g.telemetry.on() {
            let o = g.plot_get_best_defender(tp, None, Some(p), Some(u), false, false, false).map_or(1000, |d| g.get_combat_odds(u, d));
            crate::predict::attack(g, p, u, tp, o, "strike");
            crate::predict::attack2(g, Some(&v.forecasts), p, u, tp, "strike");
        }
        let battles = g.battle_report_next;
        g.groups[grp].ai_group_attack = false;
        // Pressing on at the city (a later battle of an assault needs no moves) goes to the rules'
        // attack entry; else the move order.
        if !crate::units::press_on(g, grp, tp) {
            order(g, grp, MissionType::MISSION_MOVE_TO, tx, ty, MOVE_DIRECT_ATTACK, tp);
        }
        fights += 1;
        if alive(g, grp) {
            g.groups[grp].ai_group_attack = false;
        }
        if g.units.contains(u) && g.battle_report_next == battles {
            done.push(u);
        }
        if let Some(stack) = stack.filter(|&s| alive(g, s) && g.group_plot(s) == Some(from)) {
            if g.units.contains(u) && !g.unit_is_dead(u) && g.unit_plot(u) == from && g.units[u].group != Some(stack) {
                g.unit_join_group(u, Some(stack), false);
                g.player_army_sync(p);
            }
        }
    }
    fights
}

/// The strike: the units of every committed stack next to the target attack this turn, one by
/// one, while the force left still covers the defenders left. Siege engines bombard first;
/// then collateral attackers while several defenders stand; then units summoned for good
/// (skeletons, `magic::raised`), the best odds first; then the best odds when they are good,
/// else the unit that is cheapest to lose for its strength (C++ `AI_getBestGroupSacrifice`
/// does the same in a stack attack). Each attacker is taken out of its stack first, as a human
/// selects a single unit: a stack whose other units have attacked cannot start a move.
pub(crate) fn strike(g: &mut Game, v: &mut View, op: &Op) {
    let p = v.p;
    let team = v.team;
    let tp = op.plot;
    let (tx, ty) = g.map.xy(tp);
    let next_to = |g: &Game, u: UnitId| {
        g.units.contains(u) && {
            let (x, y) = g.map.xy(g.unit_plot(u));
            g.plot_distance(x, y, tx, ty) == 1
        }
    };
    let groups: Vec<GroupId> = op.groups.iter().copied().filter(|&grp| alive(g, grp) && g.group_get_head_unit(grp).is_some_and(|h| next_to(g, h))).collect();
    for &grp in &groups {
        if alive(g, grp) {
            bombard(g, grp, op);
        }
    }
    let pool: Vec<UnitId> = groups.iter().filter(|&&grp| alive(g, grp)).flat_map(|&grp| g.groups[grp].units.clone()).collect();
    let name = g.cities[op.city].name.clone();
    // Our casters around the city soften its defenders and summon attackers first (magic.rs); the
    // strike below then weighs the defenders as they are left (a summon may even take or raze
    // the city), and blesses our attackers once it goes ahead.
    let ready: Vec<UnitId> = pool.iter().copied().filter(|&u| next_to(g, u) && g.unit_moves_left(u) > 0 && fights(g, u)).collect();
    crate::magic::trace_strike(g, p, tp);
    crate::magic::soften(g, v, tp, &ready);
    let mut done: Vec<UnitId> = Vec::new();
    let mut fights = 0;
    let mut held_steps = 0;
    if crate::trace_on(p) || g.telemetry.on() {
        let n = pool.iter().filter(|&&u| next_to(g, u) && precious_bar(g, u) > 0).count();
        if n > 0 {
            crate::trace!(g, p, "  {} heroes or veterans in the strike on {} attack last below their odds", n, name);
            g.tel_decision(p, "military", "precious_in_strike", "precious", n as i64, String::new);
        }
    }
    let forecast = crate::military::forecast_on(g, p);
    if forecast {
        fights = strike_forecast(g, v, op, &pool);
    }
    for _ in 0..48 {
        if forecast || !g.cities.contains(op.city) || g.cities[op.city].owner == p {
            break;
        }
        let defs = visible_defenders(g, team, tp);
        if defs.is_empty() {
            break;
        }
        // Siege engines with walls left to batter wait (the rules would turn their attack into a
        // bombard: [`attack_would_bombard`]).
        let odds = |g: &Game, u: UnitId| g.plot_get_best_defender(tp, None, Some(p), Some(u), false, false, false).map_or(1000, |d| g.get_combat_odds(u, d));
        let able: Vec<UnitId> = pool
            .iter()
            .copied()
            .filter(|&u| next_to(g, u) && !done.contains(&u) && (g.unit_moves_left(u) > 0 && !g.units[u].made_attack || g.unit_assault_left(u, tp)) && attack_power(g, u) > 0 && g.unit_can_attack(u))
            .filter(|&u| !attack_would_bombard(g, u, op.city))
            // A caster that marches with the stack attacks only at war wizard odds.
            .filter(|&u| !crate::magic::spared_caster(g, u) || odds(g, u) >= crate::magic::SPARED_CASTER_ODDS)
            .collect();
        // Heroes and veterans below their odds ([`precious_bar`]) fight last:
        // while another unit can attack, and never to wear the defenders down, only in a strike
        // that takes the city. (Held out of the strike altogether, they turned captures into
        // stalls: a fork of seed 26001 at turn 246 lost three units and the city where the
        // heroes' last attacks took it -- docs/AI.md, "Forks of the hero gate".)
        let line: Vec<UnitId> = able
            .iter()
            .copied()
            .filter(|&u| {
                let bar = precious_bar(g, u);
                bar == 0 || odds(g, u) >= bar
            })
            .collect();
        // Start at the odds that put the stacks in the strike phase (`plan`: the adjacent ring
        // takes the city without a reserve; before round 7h the
        // strike waited next to the city for a reserve); once started, go on while the rest still
        // takes the city, or while the defenders are worn down to half their health and we
        // outnumber them (they heal if we stop).
        // A probe (`Op::probe`, the strike phase our casters alone opened) starts only with a
        // reserve once they have cast.
        let takes = covers(g, op.city, tp, &defs, &able, fights == 0 && op.probe, false);
        let go = takes || fights > 0 && {
            let hp: i32 = defs.iter().map(|&d| g.unit_curr_hit_points(d)).sum();
            let max: i32 = defs.iter().map(|&d| g.unit_max_hit_points(d)).sum();
            hp * 2 <= max && line.len() >= defs.len()
        };
        // Prediction ledger (docs/CALIBRATION.md): the strike's opening estimate, that the units
        // next to the city take it this turn.
        if fights == 0 && g.telemetry.on() && !able.is_empty() {
            let s = covers_sim(g, op.city, tp, &defs, &able, op.probe, false);
            let (n_def, n_att) = (defs.len(), able.len());
            g.tel_prediction(
                p,
                Prediction::new("strike", Outcome::CityCapturedBy { city: op.city, team }, HORIZON_THIS_TURN, s.p_fall / 10).score(s.hp_left as i64).acted(go),
                || Obj::new().b("vs_civ", op.civ).b("covers", takes).b("probe", op.probe).i("n_def", n_def as i64).i("n_att", n_att as i64).i("best", s.best as i64).end(),
            );
            crate::predict::city2(g, Some(&v.forecasts), "strike2", p, op.city, &able, HORIZON_THIS_TURN, go);
        }
        let units = if takes && line.is_empty() { able.clone() } else { line };
        if units.len() < able.len() {
            held_steps += 1;
        }
        if crate::trace_on(p) && !able.is_empty() {
            let s = covers_sim(g, op.city, tp, &defs, &able, false, false);
            let hp: Vec<i32> = defs.iter().map(|&d| g.unit_curr_hit_points(d)).collect();
            crate::trace!(g, p, "  strike step {}: {} units, defenders hp {:?}, sim {:?}, go {}", fights, units.len(), hp, s, go);
        }
        if !go {
            break;
        }
        if fights == 0 {
            crate::magic::bless(g, v, tp, &units);
        }
        // The next attacker.
        let with_odds: Vec<(UnitId, i32)> = units.iter().map(|&u| (u, odds(g, u))).collect();
        let best_odds = with_odds.iter().map(|&(_, o)| o).max().unwrap_or(0);
        let collateral = defs.len() >= 2 && with_odds.iter().any(|&(u, _)| g.unit_collateral_damage(u) > 0);
        // The damage `u` is expected to deal the defender it meets when it loses.
        let dent = |u: UnitId| g.plot_get_best_defender(tp, None, Some(p), Some(u), false, false, false).map_or(0, |d| fight(g, u, d, tp, g.unit_curr_hit_points(d)).1);
        let sacrifice = |u: UnitId| {
            let cost = g.d.units[g.units[u].unit_type].production_cost.max(1) as i64;
            let strength = dent(u) as i64 * 100;
            strength * (100 + g.unit_withdrawal_probability(u) as i64) * 100 / (cost * (10 + g.units[u].experience.max(0) as i64))
        };
        let raised = |u: UnitId| crate::magic::raised(g.d, g.units[u].unit_type);
        let pick = if collateral {
            with_odds.iter().filter(|&&(u, _)| g.unit_collateral_damage(u) > 0).max_by_key(|&&(u, o)| (o, std::cmp::Reverse(u))).map(|&(u, _)| u)
        } else if with_odds.iter().any(|&(u, _)| raised(u)) {
            // Units summoned for good (skeletons) cost nothing to replace: they wear the
            // defenders down for the units that follow, as siege fodder after the catapults.
            with_odds.iter().filter(|&&(u, _)| raised(u)).max_by_key(|&&(u, o)| (o, std::cmp::Reverse(u))).map(|&(u, _)| u)
        } else if best_odds >= 680 {
            with_odds.iter().max_by_key(|&&(u, o)| (o, std::cmp::Reverse(u))).map(|&(u, _)| u)
        } else {
            with_odds.iter().max_by_key(|&&(u, _)| (sacrifice(u), std::cmp::Reverse(u))).map(|&(u, _)| u)
        };
        let Some(u) = pick else { break };
        // A sacrifice that would not dent the defenders is no sacrifice.
        if best_odds < 680 && !collateral && !raised(u) && dent(u) * 10 < g.d.defines.max_hit_points {
            crate::trace!(g, p, "  no attacker would dent the defenders (best {} damage {})", g.d.units[g.units[u].unit_type].base.type_, dent(u));
            break;
        }
        crate::trace!(g, p, "  attacker {} (odds {}, damage if lost {})", g.d.units[g.units[u].unit_type].base.type_, with_odds.iter().find(|&&(x, _)| x == u).map_or(0, |&(_, o)| o), dent(u));
        // Out of its stack (a stack with spent units cannot start a move).
        if g.units[u].group.is_some_and(|grp| g.groups[grp].units.len() > 1) {
            g.unit_join_group(u, None, true);
        }
        let Some(grp) = g.units[u].group else { break };
        if g.telemetry.on() {
            let o = with_odds.iter().find(|&&(x, _)| x == u).map_or(0, |&(_, o)| o);
            crate::predict::attack(g, p, u, tp, o, "strike");
            crate::predict::attack2(g, Some(&v.forecasts), p, u, tp, "strike");
        }
        let moves = g.unit_moves_left(u);
        let battles = g.battle_report_next;
        g.groups[grp].ai_group_attack = false;
        if !crate::units::press_on(g, grp, tp) {
            order(g, grp, MissionType::MISSION_MOVE_TO, tx, ty, MOVE_DIRECT_ATTACK, tp);
        }
        fights += 1;
        if alive(g, grp) {
            g.groups[grp].ai_group_attack = false;
        }
        if g.units.contains(u) && g.unit_moves_left(u) == moves && !g.units[u].made_attack && g.battle_report_next == battles {
            // No attack happened.
            done.push(u);
        }
    }
    // The defenders are gone: move in.
    let taken = |g: &Game| !g.cities.contains(op.city) || g.cities[op.city].owner == p;
    if !taken(g) && g.cities.contains(op.city) && visible_defenders(g, team, tp).is_empty() {
        // (Workers left in the city are captured on the way in.) A fighter first: a caster that
        // marches with the stack goes in only when no other unit can.
        let first = |g: &Game, u: UnitId| next_to(g, u) && g.unit_moves_left(u) > 0 && g.unit_can_move_or_attack_into(u, tp, false);
        if let Some(u) = pool.iter().copied().filter(|&u| first(g, u)).min_by_key(|&u| crate::magic::spared_caster(g, u)) {
            if g.units[u].group.is_some_and(|grp| g.groups[grp].units.iter().any(|&o| g.unit_moves_left(o) <= 0)) {
                g.unit_join_group(u, None, true);
            }
            if let Some(grp) = g.units[u].group {
                order(g, grp, MissionType::MISSION_MOVE_TO, tx, ty, MOVE_DIRECT_ATTACK, tp);
            }
        }
    }
    // Taken: the other units still able to move follow into the city (a lone, wounded victor
    // would lose it to the next counterattack).
    if taken(g) && g.cities.contains(op.city) {
        let mut n = 0;
        // Fighters first (a caster that marches with the stack is no garrison).
        let mut pool = pool.clone();
        pool.sort_by_key(|&u| g.units.contains(u) && crate::magic::spared_caster(g, u));
        for &u in &pool {
            if n >= 3 {
                break;
            }
            if !next_to(g, u) || g.unit_moves_left(u) <= 0 || !g.unit_can_move_into(u, tp, false, false, false) {
                continue;
            }
            if g.units[u].group.is_some_and(|grp| g.groups[grp].units.len() > 1) {
                g.unit_join_group(u, None, true);
            }
            if let Some(grp) = g.units[u].group {
                march(g, grp, tp, tp);
                n += 1;
            }
        }
    }
    crate::trace!(g, p, "strike on {}: {} stacks, {} attacks, {}", name, groups.len(), fights, if taken(g) { "taken" } else { "holds" });
    if held_steps > 0 {
        g.tel_decision(p, "military", "precious_held", "precious", held_steps, String::new);
    }
    // End the turn of every stack involved (including the units taken out of them).
    for u in pool {
        if let Some(grp) = g.units.contains(u).then(|| g.units[u].group).flatten() {
            finish(g, grp);
        }
    }
}

// ----------------------------------------------------------------------------
// Production
// ----------------------------------------------------------------------------

/// The force our operation wants: attackers and siege engines.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Force {
    pub attackers: i32,
    pub siege: i32,
    /// Strength (x100) of the strongest defender seen at the target, in its city (fortified,
    /// city defense, terrain); 0 when nothing is seen.
    pub defense: i32,
    /// Team that owns the target city (barbarian or a rival civ): who our operation is fighting,
    /// so callers can weigh our strength against theirs.
    pub target: Option<TeamId>,
}

/// The force the operation of `p` wants (what production builds toward), from the cheap
/// estimate of its target (the city our stacks are committed to, else the best value for its
/// cost): about two attackers per defender, siege engines when the city has walls or several
/// defenders. For a barbarian city our stacks stand against, at least what the operation waits for
/// ([`need_for`]) and one more: with the flat cap alone, an army one unit short waited beside a city for a
/// hundred turns while production had what it was told to build.
pub fn needed_force(g: &Game, p: PlayerId) -> Option<Force> {
    let mut ways = Ways::default();
    let (cands, civ) = candidates(g, p, &mut ways);
    let c = cands.iter().max_by_key(|c| (committed_units(g, p, c.plot) > 0, rough_score(c), std::cmp::Reverse(c.city)))?;
    let walls = g.city_defense_modifier(c.city, false);
    let mut attackers = rough_need(c.n_def);
    let siege = if c.n_def >= 3 || walls >= 25 { (c.n_def / 2).clamp(1, 3) } else { 0 };
    attackers -= siege;
    // (A lifeboat is worth everything we can build: `ending.rs`.)
    attackers = attackers.min(if crate::ending::is_target(g, p, c.city) { crate::ending::FORCE_CAP } else if civ { 16 } else { 10 });
    let team = g.players[p].team;
    if !civ && c.visible && !crate::ending::is_target(g, p, c.city) && committed_units(g, p, c.plot) > 0 {
        let force = force_for(g, p, c, &mut ways);
        let need = need_for(g, team, c, &force);
        // (As far as the target is kept: [`choose_target`].)
        if need <= force.len() as i32 + 4 {
            attackers = attackers.max(need + 1 - siege);
        }
    }
    let defense = visible_defenders(g, team, c.plot).iter().map(|&d| g.unit_max_combat_str(d, Some(c.plot), None, None)).max().unwrap_or(0);
    let target = Some(g.players[g.cities[c.city].owner].team);
    Some(Force { attackers, siege, defense, target })
}

/// Can a unit of type `u` hurt a defender of strength `defense` (x100) in a city? At least half
/// its strength (with the unit's city attack bonus): a stack of them grinds the garrison
/// down; weaker ones only feed it experience.
fn useful_attacker(g: &Game, u: UnitType, defense: i32) -> bool {
    let info = &g.d.units[u];
    let att = crate::view::type_attack_power(g.d, u) * (100 + info.city_attack_modifier.max(-50)) / 100;
    defense <= 0 || att * 2 >= defense || info.collateral_damage > 0 || info.bombard_rate > 0
}

/// Production hook (army composition): a siege engine, the building that trains them, or an
/// attacker when our operation wants more than we have. `attackers`/`siege`: what we have
/// (alive or in training).
pub fn army_choice(g: &Game, c: CityId, attackers: i32, siege: i32, afford: bool) -> Option<Choice> {
    let p = g.cities[c].owner;
    // The ending: a civilization without the lifeboat it needs builds for it as for a war,
    // whatever its treasury says (nothing it saves outlasts the timer).
    let ending = crate::ending::musters(g, p);
    if !afford && !ending || g.player_is_barbarian(p) {
        return None;
    }
    let f = needed_force(g, p)?;
    let war = candidates_war(g, p) || ending;
    // In peacetime the army takes every other slot (buildings matter too).
    if !war && (g.game_turn() + c.0 as i32) % 2 != 0 {
        return None;
    }
    let mut choice = None;
    if siege < f.siege {
        choice = best_unit(g, c, Role::Siege).map(|u| Choice::Train(u, UnitAIType::UNITAI_ATTACK_CITY)).or_else(|| siege_building(g, c).map(Choice::Construct));
    }
    if choice.is_none() && attackers + siege < f.attackers + f.siege {
        let role = if war || f.defense > 0 { Role::CityAttack } else { Role::Attack };
        // (A tier-1 back-row unit for a squad's back places: `attacker_unit`.)
        choice = crate::production::attacker_unit(g, c, role, attackers + siege)
            .filter(|&u| useful_attacker(g, u, f.defense))
            .or_else(|| best_unit(g, c, role).filter(|&u| useful_attacker(g, u, f.defense)))
            .map(|u| Choice::Train(u, UnitAIType::UNITAI_ATTACK));
    }
    if let Some(ch) = choice {
        crate::trace!(g, p, "{}: the campaign wants {:?} (have {} + {} siege): {}", g.cities[c].name, f, attackers, siege, crate::production::choice_name(g, ch));
    }
    choice
}

/// At war with a civ (or preparing one).
pub(crate) fn candidates_war(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.teams.keys().any(|t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.team_at_full_war(team, t)) || crate::diplomacy::preparing_target(g, team).is_some()
}

/// The building that lets city `c` train our best siege engine (FfH Siege Workshop), when no
/// city of ours can train one yet, none is building it, and `c` is our most productive city of
/// those whose civilization builds workshops (the elves have none).
pub(crate) fn siege_building(g: &Game, c: CityId) -> Option<BuildingType> {
    let p = g.cities[c].owner;
    let d = g.d;
    let civ = g.city_civilization_type(c);
    let pl = &g.players[p];
    if pl.cities.iter().any(|&o| best_unit(g, o, Role::Siege).is_some()) {
        return None;
    }
    let prod = |o: CityId| g.city_yield_rate(o, YieldType::YIELD_PRODUCTION);
    let workshop = d.ty::<BuildingClassType>("BUILDINGCLASS_SIEGE_WORKSHOP");
    let builds_one = |o: CityId| workshop.is_none_or(|k| d.civ_building(g.city_civilization_type(o), k).is_some());
    if pl.cities.iter().any(|&o| o != c && !g.city_is_occupation(o) && builds_one(o) && (prod(o), std::cmp::Reverse(o)) > (prod(c), std::cmp::Reverse(c))) {
        return None;
    }
    for u in d.units.keys() {
        let info = &d.units[u];
        if info.domain_type != Some(DomainType::DOMAIN_LAND) || !crate::production::siege_engine(info) {
            continue;
        }
        if !g.city_offers_unit(c, u) || !g.player_offers_unit(p, u) || !g.player_can_train(p, u, false, false, false) {
            continue;
        }
        // (Every siege engine needs a Siege Workshop, `PrereqBuilding`.)
        let Some(b) = crate::production::unit_building(d, civ, info) else { continue };
        let Some(bc) = d.buildings[b].building_class_type else { continue };
        if g.city_is_has_building_class(c, bc) || !g.city_can_construct(c, b, false, false, false) {
            continue;
        }
        if crate::production::building_class_under_way(g, c, bc) {
            return None;
        }
        return Some(b);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    #[test]
    fn a_campaign_order_keeps_enough_troops_invested() {
        let mut g = one_landmass_game(21);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_init_city(us, 4, 5, true, true);
        let city = g.player_init_city(them, 12, 5, true, true);
        let (ut, tt) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(ut, tt, false, None);
        g.players[us].turn_active = true;
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        let units: Vec<_> = (0..3).map(|_| g.player_init_unit(us, warrior, 11, 5, None, None)).collect();
        let army = g.army_form(us, &units).unwrap();
        let grp = g.armies[army].group.unwrap();
        let from = g.map.plot_xy(11, 5).unwrap();
        let tp = g.city_plot(city);
        g.cities[city].siege_turns = 3;
        assert!(g.city_siege_counts(city));
        order(&mut g, grp, MissionType::MISSION_MOVE_TO, 10, 5, 0, tp);
        assert_eq!(g.group_plot(grp), Some(from), "the campaign's direct mission path must not bypass investment");
        assert!(g.city_is_invested(city));
        assert_eq!(tagged(&g, grp), Some(tp), "holding keeps the operation's target");
    }

    /// The rally city is the one nearest the target that the stacks have a way to: not one beyond a
    /// neighbour's closed borders.
    #[test]
    fn the_rally_city_is_one_the_stacks_can_walk_to() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        for open in [true, false] {
            let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let far = g.player_init_city(us, 3, 5, true, true);
            let near = g.player_init_city(us, 12, 5, true, true);
            crate::testkit::foreign_strip(&mut g, us, them, 10, open);
            let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 7, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let tp = g.map.plot_xy(16, 5).unwrap();
            let city = if open { near } else { far };
            assert_eq!(rally_city(&g, us, tp, &[g.units[u].group.unwrap()]), Some(g.city_plot(city)), "open borders: {open}");
            assert_eq!(rally_city(&g, us, tp, &[]), Some(g.city_plot(near)), "with no stack, the nearest");
        }
    }

    /// The rally city is the one most of the army comes to: not one that only its nearest stack has a way to.
    #[test]
    fn the_rally_city_is_the_armys_not_its_nearest_stacks() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let far = g.player_init_city(us, 3, 5, true, true);
        let near = g.player_init_city(us, 12, 5, true, true);
        let tp = g.map.plot_xy(16, 5).unwrap();
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        let mut stack = |g: &mut Game, x: i32| {
            let u = g.player_init_unit(us, axe, x, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.units[u].group.unwrap()
        };
        let ahead = stack(&mut g, 13);
        let army: Vec<GroupId> = (0..5).map(|_| stack(&mut g, 5)).collect();
        let all: Vec<GroupId> = std::iter::once(ahead).chain(army).collect();
        assert_eq!(rally_city(&g, us, tp, &all), Some(g.city_plot(near)), "open ground: the city nearest the target");
        crate::testkit::foreign_strip(&mut g, us, them, 10, false);
        assert_eq!(rally_city(&g, us, tp, &[ahead]), Some(g.city_plot(near)));
        assert_eq!(rally_city(&g, us, tp, &all), Some(g.city_plot(far)), "closed land between: where the five come");
    }

    /// A stack's march is counted in the turns it walks: its moves, the roads on the way, the ground, and no
    /// way through closed land.
    #[test]
    fn a_march_is_counted_in_turns() {
        let (us, them, stranger) = (PlayerId(0), PlayerId(1), PlayerId(2));
        let mut g = crate::testkit::one_landmass_game_of(41, 3);
        let ours = g.players[us].team;
        g.player_init_city(us, 3, 5, true, true);
        let city = g.player_init_city(them, 16, 5, true, true);
        g.team_meet(ours, g.players[them].team, false);
        let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let grp = g.units[u].group.unwrap();
        let march = |g: &Game| Ways::default().march(g, grp, city);
        assert_eq!((g.unit_base_moves(u), march(&g)), (1, Some(10)), "a move a turn");
        for x in 6..=12 {
            let q = g.map.plot_xy(x, 5).unwrap();
            g.map.plots[q].route_type = Some(g.d.t::<RouteType>("ROUTE_ROAD"));
        }
        let road = march(&g).unwrap();
        assert!(road < 10, "{road} by road");
        g.units[u].extra_moves += 1;
        assert!(march(&g).unwrap() < road, "a faster unit");
        g.units[u].extra_moves -= 1;
        crate::testkit::foreign_strip(&mut g, us, stranger, 10, false);
        assert_eq!(march(&g), None, "closed land");
    }

    /// A war short of soldiers calls them from as far as they come in time for it; each one past what it
    /// wants is worth a shorter march.
    #[test]
    fn a_stack_goes_as_far_as_it_is_worth() {
        let longest = |nearer: i32| (0..100).take_while(|&m| worth_the_march(m, 30, 14, nearer)).last().unwrap();
        assert_eq!([0, 13, 14, 28, 42].map(longest), [29, 29, 29, 14, 9]);
    }

    /// A city no way leads to (a third team's closed land, or peaks) is no target. The target's own
    /// closed land is no bar: the war opens it. A stack that has no way is not committed, though a city
    /// of ours has one.
    /// The capital an enemy took in this war is retaken before a city worth more or nearer is attacked.
    #[test]
    fn a_lost_capital_is_the_first_target() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        let mut g = crate::testkit::one_landmass_game_of(41, 2);
        let capital = g.player_init_city(us, 8, 5, true, true);
        g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(them, 16, 5, true, true);
        let near = g.player_init_city(them, 12, 5, true, true);
        g.city_set_population(near, 12);
        for x in [5, 6] {
            for _ in 0..4 {
                g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), x, 6, Some(UnitAIType::UNITAI_ATTACK), None);
            }
        }
        let (ours, theirs) = (g.players[us].team, g.players[them].team);
        g.team_meet(ours, theirs, false);
        g.team_set_has_tech(theirs, g.d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(them), false, false);
        g.team_declare_war(theirs, ours, false, None);
        assert_eq!(g.player_get_capital_city(us), Some(capital));
        let plot = g.city_plot(capital);
        g.player_acquire_city(them, capital, false, true, true);
        let lost = g.map.plots[plot].plot_city.unwrap();
        assert!(is_lost_capital(&g, ours, lost) && !is_lost_capital(&g, ours, near));
        let (cand, ..) = choose_target(&g, us, &mut Ways::default()).expect("a target");
        assert_eq!(cand.city, lost);
    }

    #[test]
    fn a_city_without_a_way_to_it_is_no_target() {
        let (us, them, stranger) = (PlayerId(0), PlayerId(1), PlayerId(2));
        let game = || {
            let mut g = crate::testkit::one_landmass_game_of(41, 3);
            g.player_init_city(us, 4, 5, true, true);
            let city = g.player_init_city(them, 15, 5, true, true);
            let units: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 7, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
            let a = g.army_form(us, &units).unwrap();
            let grp = g.armies[a].group.unwrap();
            let (ours, theirs) = (g.players[us].team, g.players[them].team);
            g.team_meet(ours, theirs, false);
            (g, city, grp, ours, theirs)
        };
        let target = |g: &Game, city: CityId| candidates(g, us, &mut Ways::default()).0.iter().any(|c| c.city == city);
        let committed = |g: &Game| -> Vec<GroupId> {
            let mut v = View::new(g, us);
            plan(g, &mut v);
            v.campaign.ops.iter().flat_map(|op| op.groups.clone()).collect()
        };

        for open in [true, false] {
            let (mut g, city, grp, ours, theirs) = game();
            g.team_declare_war(ours, theirs, false, None);
            crate::testkit::foreign_strip(&mut g, us, stranger, 10, open);
            assert_eq!(target(&g, city), open, "a stranger's land, open borders: {open}");
            assert_eq!(needed_force(&g, us).is_some(), open);
            assert_eq!(committed(&g), if open { vec![grp] } else { Vec::new() });
        }

        let (mut g, city, _, ours, theirs) = game();
        g.team_declare_war(ours, theirs, false, None);
        crate::testkit::hidden_peaks(&mut g, us, 10);
        assert!(!target(&g, city), "peaks");
        assert!(committed(&g).is_empty());

        let (mut g, city, grp, ours, theirs) = game();
        crate::testkit::foreign_strip(&mut g, us, them, 10, false);
        g.teams[ours].ai_war_plan[theirs] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        assert_eq!(crate::diplomacy::preparing_target(&g, ours), Some(theirs));
        assert!(!g.group_can_move_into(grp, g.map.plot_xy(10, 5).unwrap(), false), "closed until the war");
        assert!(target(&g, city), "the war opens the enemy's own land");
        assert_eq!(committed(&g), [grp]);

        let (mut g, city, _, ours, theirs) = game();
        g.team_declare_war(ours, theirs, false, None);
        g.player_init_city(us, 12, 3, true, true);
        crate::testkit::foreign_strip(&mut g, us, stranger, 10, false);
        assert!(target(&g, city), "our city beyond the strip has a way");
        assert!(committed(&g).is_empty(), "the stack has none");
    }

    /// A skeleton in a strike attacks before the Champions, though they would take the city on
    /// their own: units summoned for good soften the defenders (the old order sent the best odds
    /// first, and the skeleton never fought).
    #[test]
    fn a_skeleton_softens_the_city_before_the_champions() {
        let d = ffh_data::global();
        let mut g = one_landmass_game(21);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_found(us, 4, 5);
        g.player_found(them, 12, 5);
        crate::testkit::remove_guards(&mut g);
        let city = g.players[them].capital_city.expect("the enemy founded a city");
        let tp = g.city_plot(city);
        g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 12, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let (ut, tt) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(ut, tt, true, None);
        let skeleton = g.player_init_unit(us, d.t::<UnitType>("UNIT_SKELETON"), 11, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        assert!(crate::magic::raised(d, g.units[skeleton].unit_type));
        let champions: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(us, d.t::<UnitType>("UNIT_CHAMPION"), 11, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        assert!(!crate::magic::raised(d, g.units[champions[0]].unit_type));
        let grp = g.units[champions[0]].group.expect("a group");
        for u in [skeleton, champions[1]] {
            g.unit_join_group(u, Some(grp), false);
        }
        let op = Op {
            city,
            plot: tp,
            civ: true,
            phase: Phase::Strike,
            groups: vec![grp],
            rally: None,
            assembly: None,
            staging: None,
            struck: false,
            at_war: true,
            need: 1,
            have: 3,
            probe: false,
        };
        let mut v = View::new(&g, us);
        strike(&mut g, &mut v, &op);
        assert!(!g.units.contains(skeleton) || g.units[skeleton].made_attack, "the skeleton attacked");
    }

    /// A Mage that marches with a stack is no attacker the AI counts or sends: the
    /// strike takes the city with the Champions and the Mage comes through (land attacks are
    /// formation battles, docs/ENGAGEMENTS.md: the rules commit the whole stack, the Mage casting
    /// from its role's rear row), and a stack whose only unit left to attack is the Mage holds
    /// rather than send it.
    #[test]
    fn a_mage_in_the_stack_does_not_attack() {
        let d = ffh_data::global();
        let mut g = one_landmass_game(22);
        let (us, them) = (PlayerId(0), PlayerId(1));
        if !crate::magic::enabled(&g, us) {
            return;
        }
        g.player_found(us, 4, 5);
        g.player_found(them, 12, 5);
        crate::testkit::remove_guards(&mut g);
        let city = g.players[them].capital_city.expect("the enemy founded a city");
        let tp = g.city_plot(city);
        g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 12, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let (ut, tt) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(ut, tt, true, None);
        let champions: Vec<UnitId> = (0..4).map(|_| g.player_init_unit(us, d.t::<UnitType>("UNIT_CHAMPION"), 11, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[champions[0]].group.expect("a group");
        for &u in &champions[1..] {
            g.unit_join_group(u, Some(grp), false);
        }
        let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_MAGE"), 11, 5, Some(UnitAIType::UNITAI_MAGE), None);
        assert!(crate::magic::spared_caster(&g, mage));
        let from = g.units[mage].group.expect("a group");
        assert!(crate::magic::join_stack(&mut g, from, grp), "the Mage joins the stack");
        assert_eq!(g.units[mage].ai_type, Some(UnitAIType::UNITAI_WARWIZARD));
        assert_eq!(g.group_get_head_unit(grp), Some(champions[0]), "a Champion heads the stack");
        assert!(!fights(&g, mage), "the Mage does not count in the force");
        let op = Op { city, plot: tp, civ: true, phase: Phase::Strike, groups: vec![grp], rally: None, assembly: None, staging: None, struck: false, at_war: true, need: 1, have: 3, probe: false };
        let mut v = View::new(&g, us);
        strike(&mut g, &mut v, &op);
        assert!(g.units.contains(mage) && g.units[mage].damage < g.d.defines.max_hit_points, "the Mage came through the strike");
        assert!(!g.cities.contains(city) || g.cities[city].owner == us, "the Champions took the city");
        // A Warrior of theirs in the open next to the Mage and one Champion that has attacked:
        // the Mage is the only unit left to attack, and the stack holds.
        let warrior = g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 9, 6, Some(UnitAIType::UNITAI_ATTACK), None);
        let q = g.unit_plot(warrior);
        let champion = g.player_init_unit(us, d.t::<UnitType>("UNIT_CHAMPION"), 10, 6, Some(UnitAIType::UNITAI_ATTACK), None);
        let mage2 = g.player_init_unit(us, d.t::<UnitType>("UNIT_MAGE"), 10, 6, Some(UnitAIType::UNITAI_MAGE), None);
        let stack = g.units[champion].group.expect("a group");
        let from = g.units[mage2].group.expect("a group");
        assert!(crate::magic::join_stack(&mut g, from, stack));
        g.units[champion].made_attack = true;
        g.units[champion].moves = g.unit_max_moves(champion);
        let v = View::new(&g, us);
        crate::military::assault(&mut g, &v, stack, q);
        assert!(g.units.contains(mage2) && !g.units[mage2].made_attack, "the Mage was not sent at the Warrior");
    }

    /// A Priest of the Empyrean, which knows no spell for a fight, goes to a stack of four Champions
    /// that leaves a place in its squad and joins it, as no attacker the AI counts; a second finds no
    /// place, and a stack that fills its squad has none. Out of the operation it is a healer again.
    #[test]
    fn a_priest_takes_the_free_place_of_a_stack() {
        let d = ffh_data::global();
        let mut g = crate::testkit::one_landmass_game_with(22, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        if !crate::magic::enabled(&g, us) {
            return;
        }
        g.player_found(us, 4, 5);
        g.player_found(them, 14, 5);
        let (ut, tt) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(ut, tt, true, None);
        let city = g.players[them].capital_city.expect("the enemy founded a city");
        let tp = g.city_plot(city);
        // (Squads of five.)
        for t in d.techs.keys().filter(|&t| d.techs[t].squad_places_change > 0) {
            g.team_set_has_tech(ut, t, true, Some(us), false, false);
        }
        let champion = d.t::<UnitType>("UNIT_CHAMPION");
        let first = g.player_init_unit(us, champion, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let grp = g.units[first].group.expect("a group");
        while (g.groups[grp].units.len() as i32) < g.player_squad_places(us) - 1 {
            let u = g.player_init_unit(us, champion, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.unit_join_group(u, Some(grp), false);
        }
        let places = g.groups[grp].units.len();
        assert_eq!(places, 4, "the fixture: a squad of five");
        let priest = d.t::<UnitType>("UNIT_PRIEST_OF_THE_EMPYREAN");
        let [near, far] = [9, 6].map(|x| g.player_init_unit(us, priest, x, 5, Some(UnitAIType::UNITAI_MEDIC), None));
        let mut v = View::new(&g, us);
        v.campaign.ops = vec![Op { city, plot: tp, civ: true, phase: Phase::Strike, groups: vec![grp], rally: None, assembly: None, staging: None, struck: false, at_war: true, need: 1, have: 4, probe: false }];
        let at = g.unit_plot(near);
        assert!(!crate::magic::combat_caster(&g, near));
        assert_eq!(crate::magic::strike_target(&g, &v, near), Some((at, "strike")));
        assert_eq!(crate::magic::strike_target(&g, &v, far), None, "one place, the nearer one's");
        assert_eq!(crate::magic::stack_to_join(&g, &v, near), Some(grp));
        let from = g.units[near].group.expect("a group");
        assert!(crate::magic::join_stack(&mut g, from, grp));
        assert!(crate::magic::spared_caster(&g, near) && !fights(&g, near));
        assert_eq!(stack_units(&g, grp), 4);
        assert_eq!(crate::production::count_mages(&g, us), 0, "a war wizard by its AI, but no mage");
        assert_eq!(crate::magic::strike_target(&g, &v, far), None, "the squad is full");
        v.campaign.ops.clear();
        assert_eq!(crate::magic::leave_stack(&mut g, &v, grp).len(), 1);
        assert_eq!(g.units[near].ai_type, Some(UnitAIType::UNITAI_MEDIC));
        // A fifth Champion fills the squad: a priest would split it.
        let u = g.player_init_unit(us, champion, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.unit_join_group(u, Some(grp), false);
        v.campaign.ops = vec![Op { city, plot: tp, civ: true, phase: Phase::Strike, groups: vec![grp], rally: None, assembly: None, staging: None, struck: false, at_war: true, need: 1, have: 5, probe: false }];
        assert_eq!(crate::magic::strike_target(&g, &v, near), None);
        assert_eq!(crate::magic::stack_to_join(&g, &v, near), None);
    }

    /// The strike's siege engines wait exactly when the rules would turn their attack into a
    /// bombard: never against a city without guards, however much culture defence it has.
    #[test]
    fn engines_wait_only_while_the_rules_would_bombard() {
        let (mut g, c, _) = crate::combat_sim::tests::culture_city();
        crate::combat_sim::tests::set_guards(&mut g, c, "UNIT_TOWN_GUARD", 0);
        let cat = g.player_init_unit(PlayerId(0), g.d.t::<UnitType>("UNIT_CATAPULT"), 11, 5, Some(UnitAIType::UNITAI_ATTACK_CITY), None);
        let grp = g.units[cat].group.expect("a group");
        assert_eq!(g.groups[grp].units.len(), 1);
        assert_eq!(lone_bombard_turns(&g, cat, c), g.group_get_bombard_turns(grp, c));
        assert!(!attack_would_bombard(&g, cat, c), "no guards: the catapult attacks");

        let (mut g, c, _) = crate::combat_sim::tests::walled_city();
        let cat = g.player_init_unit(PlayerId(0), g.d.t::<UnitType>("UNIT_CATAPULT"), 11, 5, Some(UnitAIType::UNITAI_ATTACK_CITY), None);
        let grp = g.units[cat].group.expect("a group");
        let guards = g.city_guard_units(c);
        for dmg in [0, 50, 90, 99] {
            for &u in &guards {
                g.units[u].damage = dmg;
            }
            let turns = g.group_get_bombard_turns(grp, c);
            assert_eq!(lone_bombard_turns(&g, cat, c), turns, "damage {dmg}");
            assert_eq!(attack_would_bombard(&g, cat, c), (1..8).contains(&turns), "damage {dmg}");
        }
        for &u in &guards {
            g.units[u].damage = 50;
        }
        assert!(attack_would_bombard(&g, cat, c), "half-battered guards: the catapult bombards");
        crate::combat_sim::tests::set_guards(&mut g, c, "UNIT_WALL_GUARD", 0);
        assert_eq!(lone_bombard_turns(&g, cat, c), g.group_get_bombard_turns(grp, c));
        assert!(!attack_would_bombard(&g, cat, c), "no guard left: the catapult attacks");
    }

    /// The elves build no Siege Workshop: a captured elven city that makes the most hammers does
    /// not keep a Tolerant leader's other cities from building one.
    #[test]
    fn an_elven_city_does_not_block_the_siege_workshop() {
        let (mut g, home, captured) = crate::testkit::tolerant_game(34, "CIVILIZATION_LJOSALFAR");
        let p = PlayerId(0);
        let team = g.players[p].team;
        g.team_set_has_tech(team, g.d.t::<TechType>("TECH_CONSTRUCTION"), true, Some(p), false, false);
        g.city_change_base_yield_rate(captured, YieldType::YIELD_PRODUCTION, 100);
        assert!(g.city_yield_rate(captured, YieldType::YIELD_PRODUCTION) > g.city_yield_rate(home, YieldType::YIELD_PRODUCTION));
        assert_eq!(siege_building(&g, captured), None);
        let workshop = g.d.t::<BuildingType>("BUILDING_SIEGE_WORKSHOP");
        assert_eq!(siege_building(&g, home), Some(workshop));
        // One in another city's queue behind another order counts.
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        g.city_push_order(captured, OrderType::ORDER_CONSTRUCT, workshop.i(), -1, false, false, false, true);
        g.city_push_order(captured, OrderType::ORDER_TRAIN, warrior.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, false, true);
        assert_ne!(g.city_production_building(captured), Some(workshop));
        assert_eq!(siege_building(&g, home), None);
    }

    /// A Berserker has collateral damage but is no siege engine: it does not fill the siege role,
    /// and a city that trains one still builds the Siege Workshop for the Catapult.
    #[test]
    fn a_berserker_does_not_stand_in_for_the_catapult() {
        let mut g = crate::testkit::one_landmass_game_with(35, &["CIVILIZATION_BANNOR"]);
        let p = PlayerId(0);
        let d = g.d;
        let c = g.player_init_city(p, 4, 5, true, true);
        let team = g.players[p].team;
        for name in ["TECH_RAGE", "TECH_CONSTRUCTION"] {
            g.team_set_has_tech(team, d.t::<TechType>(name), true, Some(p), false, false);
        }
        let yard = d.civ_building(d.t("CIVILIZATION_BANNOR"), d.t("BUILDINGCLASS_TRAINING_YARD")).expect("the Bannor's Training Yard");
        g.city_set_num_real_building(c, yard, 1);
        assert!(g.city_can_train(c, d.t::<UnitType>("UNIT_BERSERKER"), false, false, false, false));
        assert_eq!(best_unit(&g, c, Role::Siege), None);
        let workshop = d.t::<BuildingType>("BUILDING_SIEGE_WORKSHOP");
        assert_eq!(siege_building(&g, c), Some(workshop));
        g.city_set_num_real_building(c, workshop, 1);
        assert_eq!(best_unit(&g, c, Role::Siege), Some(d.t::<UnitType>("UNIT_CATAPULT")));
    }

    /// Peaks with gaps at alternate ends make the way to a city 11 plots off one of more than 15 turns:
    /// too long for an ordinary war, not for a lifeboat with the ending's clock running, nor for the
    /// Endless Winter's city with its own.
    #[test]
    fn an_army_marches_on_an_endings_target_while_the_clock_allows() {
        use ffh_core::armageddon::{Lifeboat, LifeboatKind, Winter};
        let (us, them) = (PlayerId(0), PlayerId(1));
        let game = || {
            let mut g = one_landmass_game(21);
            g.player_init_city(us, 3, 5, true, true);
            for (x, gap) in [(5, 3), (7, 8), (9, 3), (11, 8), (13, 3)] {
                for y in (3..=8).filter(|&y| y != gap) {
                    let q = g.map.plot_xy(x, y).unwrap();
                    g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
                }
            }
            let city = g.player_init_city(them, 15, 5, true, true);
            let (ours, theirs) = (g.players[us].team, g.players[them].team);
            g.team_meet(ours, theirs, false);
            g.team_declare_war(ours, theirs, false, None);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                g.plot_set_revealed(q, ours, true, false, None, false);
            }
            let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 3, 6, Some(UnitAIType::UNITAI_ATTACK), None);
            (g, city, u)
        };
        let goes = |g: &Game, city: CityId| {
            let mut ways = Ways::default();
            let (cands, _) = candidates(g, us, &mut ways);
            let cand = *cands.iter().find(|c| c.city == city).expect("a candidate");
            !op_groups(g, us, &cand, 2, &mut ways).is_empty()
        };
        let (mut g, city, u) = game();
        let march = Ways::default().march(&g, g.units[u].group.unwrap(), city).expect("a way");
        assert!(march > 16, "{march} turns");
        assert!(!goes(&g, city), "an ordinary war");
        let (now, plot) = (g.game_turn(), g.city_plot(city));
        g.armageddon.began = Some(now);
        g.armageddon.timer = 66;
        assert!(!goes(&g, city), "the ending, but no lifeboat");
        g.armageddon.lifeboats.push(Lifeboat { kind: LifeboatKind::Culture, building: None, plot, razed: false });
        assert!(crate::ending::is_target(&g, us, city));
        assert!(goes(&g, city), "a lifeboat");
        // With little time left, only a stack already on its way goes on.
        g.armageddon.timer = march + 3;
        assert!(!goes(&g, city), "too late to set out");
        g.group_ai_set_mission_ai(g.units[u].group.unwrap(), Some(MissionAIType::MISSIONAI_ASSAULT), Some(plot), None);
        assert!(goes(&g, city), "it can still come in time");

        let (mut g, city, u) = game();
        let plot = g.city_plot(city);
        g.armageddon.winter = Some(Winter { auric: u, plot, ends: g.game_turn() + 66, over: false });
        assert!(g.armageddon_turns_left().is_none() && crate::ending::is_target(&g, us, city));
        assert!(goes(&g, city), "the winter's own clock");
    }

    /// An army that stands against a barbarian city one unit short is reinforced, past the cap on what
    /// such a city is given; one that covers it is not.
    #[test]
    fn production_completes_the_force_a_barbarian_city_needs() {
        let p = PlayerId(0);
        let mut short = 0;
        for n_def in 4..=12 {
            let mut g = one_landmass_game(21);
            let homes = [(4, 5), (4, 8)].map(|(x, y)| g.player_init_city(p, x, y, true, true));
            let barb = g.barbarian_player();
            let city = g.player_init_city(barb, 12, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            let (axe, team) = (g.d.t::<UnitType>("UNIT_AXEMAN"), g.players[p].team);
            for t in g.d.techs.keys().filter(|&t| g.d.techs[t].card.is_none()) {
                g.team_set_has_tech(team, t, true, Some(p), false, false);
            }
            for _ in 0..n_def {
                g.player_init_unit(barb, axe, 12, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            }
            let tp = g.city_plot(city);
            for _ in 0..14 {
                let u = g.player_init_unit(p, axe, 10, 5, Some(UnitAIType::UNITAI_ATTACK), None);
                g.group_ai_set_mission_ai(g.units[u].group.unwrap(), Some(MissionAIType::MISSIONAI_ASSAULT), Some(tp), None);
            }
            let (cand, need, feasible) = match choose_target(&g, p, &mut Ways::default()) {
                Some(t) => t,
                None => continue,
            };
            assert_eq!((cand.city, cand.civ, cand.visible), (city, false, true));
            let f = needed_force(&g, p).unwrap();
            assert!(f.attackers + f.siege > need, "{f:?} for a need of {need}");
            if feasible {
                continue;
            }
            short += 1;
            // (Peace builds the army every other turn in a city, by its number.)
            let trains = homes.iter().any(|&c| army_choice(&g, c, 14 - f.siege, f.siege, true).is_some());
            assert!(trains, "short at {n_def} defenders (need {need}): {f:?}");
        }
        assert!(short > 0, "no garrison that the fourteen fall just short of");
    }
}
