//! Workers (C++ `CvUnitAI::AI_workerMove` / `AI_bestPlotBuild`, new valuation): improve the
//! plots our cities work, connect resources, and build roads between our cities. (Restored on
//! 2026-11-28, docs/EMPIRE.md section 5, after the cities' work crews of 2026-11-09 to 2026-11-28.)
//! The same routine moves the AI's workers, a human's automated ones (`automation.rs`), and the
//! workers a governed civic automates, the AI's and a human's alike (docs/EMPIRE.md, section 6).
//!
//! An improvement's value is what its plot's city's citizens work with it over what they work
//! without it, from the turn it is done to the horizon ([`improvement_value`]: food at the flat
//! weight, half at a cap; commerce through the empire's slider; a Cottage's stages while worked),
//! plus the value of a resource it connects; nothing for a plot no citizen works within the
//! horizon. Roads come from a per-turn plan
//! ([`road_plan`]): the next missing road plot between two unconnected cities of ours, and
//! plots that would link an improved resource to its city. FfH's AI-only build bans
//! (`CvGameUtils.canBuild`) are respected: no forts, no farms for Fallow civs, no workshops
//! before Guilds (unless Fallow), no windmills under Arete.
//!
//! Clearings ([`clearing_value`]): a plain feature removal is worth its hammers (Remove Forest) only
//! to a city building a settler, a worker or a world wonder, as an expert chops to rush expansion,
//! less the feature's yields on a worked plot. A jungle gives no hammers and costs its plot food:
//! Remove Jungle is worth that food where a citizen works it. Some features are never chopped:
//! the Ancient Forest, a feature a civic of ours makes happy, a healthy feature of a city with no
//! health to spare, and a city's last three forests (lumber mills, health). Improvements on a
//! feature are valued as before, without counting the clearing. A worker with nothing to do
//! within 8 turns looks up to 25 turns away (newer cities) before it waits.

use std::collections::{BTreeMap, BTreeSet};

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::decision_log as dlog;
use crate::units::{alive, hold, move_to, nearest_city, push, route_flags, skip, walk_to_a_city};
use crate::view::View;

/// FfH `CvGameUtils.canBuild` for AI players: false = the AI must not use this build here.
pub fn ai_build_allowed(g: &Game, p: PlayerId, plot: PlotIdx, build: BuildType) -> bool {
    BanState::new(g, p).rule(g.d, build).allows(g, plot)
}

/// Whether [`ai_build_allowed`] leaves player `p` build `build` anywhere, if it also knew `extra`:
/// what research asks before it credits a tech with an improvement (`research::builds_value`).
pub(crate) fn build_open(g: &Game, p: PlayerId, build: BuildType, extra: Option<TechType>) -> bool {
    let mut state = BanState::new(g, p);
    state.guilds |= extra.is_some() && extra == g.d.ty::<TechType>("TECH_GUILDS");
    !matches!(state.rule(g.d, build), BanRule::Banned)
}

/// What the bans of [`ai_build_allowed`] read of the player: its civics, traits and techs.
struct BanState {
    fallow: bool,
    arete: bool,
    guilds: bool,
}

/// [`ai_build_allowed`] for one build and player, before the plot is known.
#[derive(Copy, Clone)]
enum BanRule {
    Banned,
    Allowed,
    /// Roads: not on water.
    OnLand,
}

impl BanState {
    fn new(g: &Game, p: PlayerId) -> BanState {
        let d = g.d;
        let pl = &g.players[p];
        BanState {
            fallow: d.ty::<TraitType>("TRAIT_FALLOW").is_some_and(|t| pl.traits[t]),
            arete: d.ty::<CivicType>("CIVIC_ARETE").is_some_and(|c| g.player_is_civic(p, c)),
            guilds: d.ty::<TechType>("TECH_GUILDS").is_some_and(|t| g.team_is_has_tech(pl.team, Some(t))),
        }
    }

    fn rule(&self, d: &GameData, build: BuildType) -> BanRule {
        let ok = match d.builds[build].base.type_.as_str() {
            "BUILD_FORT" => false,
            "BUILD_WINDMILL" => !self.arete,
            "BUILD_WORKSHOP" => self.fallow || self.guilds,
            "BUILD_FARM" => !self.fallow,
            "BUILD_ROAD" => return BanRule::OnLand,
            _ => true,
        };
        if ok {
            BanRule::Allowed
        } else {
            BanRule::Banned
        }
    }
}

impl BanRule {
    fn allows(self, g: &Game, plot: PlotIdx) -> bool {
        match self {
            BanRule::Banned => false,
            BanRule::Allowed => true,
            BanRule::OnLand => !g.plot_is_water(plot),
        }
    }
}

/// [`ai_build_allowed`] for every build of one player, resolved once (type names, civics,
/// traits, techs) for the many plots of one worker's search, which changes nothing they read.
struct BuildBans {
    rules: Vec<BanRule>,
}

impl BuildBans {
    fn new(g: &Game, p: PlayerId) -> BuildBans {
        let state = BanState::new(g, p);
        BuildBans { rules: g.d.builds.keys().map(|b| state.rule(g.d, b)).collect() }
    }

    fn allowed(&self, g: &Game, plot: PlotIdx, build: BuildType) -> bool {
        self.rules[build.idx()].allows(g, plot)
    }
}

/// The longest way of [`missing_road`], in plots without a route.
const ROAD_GAPS: i32 = 12;

/// The first and the last plot without a route on the way from `from` to `to` that needs the fewest
/// new ones, over land that is ours or nobody's, around mountains, water and foreign land (ties: the
/// shorter way, then the lower plot): a road grows from both its ends. `None` when none is missing
/// or there is no such way within [`ROAD_GAPS`].
fn missing_road(g: &Game, p: PlayerId, from: PlotIdx, to: PlotIdx) -> Option<(PlotIdx, PlotIdx)> {
    // A route already there costs a step, a new one far more.
    const NEW: i32 = 100;
    let mut best: BTreeMap<PlotIdx, (i32, Option<(PlotIdx, PlotIdx)>)> = BTreeMap::new();
    let mut open: BTreeSet<(i32, PlotIdx)> = BTreeSet::new();
    best.insert(from, (0, None));
    open.insert((0, from));
    while let Some((cost, q)) = open.pop_first() {
        // (The missing plots of the way here.)
        let gaps = best[&q].1;
        if q == to {
            return gaps;
        }
        let (x, y) = g.map.xy(q);
        for dir in 0..DirectionType::NUM {
            let Some(r) = g.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
            let plot = &g.map.plots[r];
            if !plot.revealed[g.players[p].team] || g.plot_is_water(r) || g.plot_is_impassable(r) || plot.owner.is_some_and(|o| o != p) {
                continue;
            }
            // (A city counts as a route.)
            let there = plot.route_type.is_some() || plot.plot_city.is_some();
            let c = cost + 1 + if there { 0 } else { NEW };
            if c > ROAD_GAPS * (NEW + 1) || best.get(&r).is_some_and(|&(old, _)| old <= c) {
                continue;
            }
            if let Some((old, _)) = best.insert(r, (c, if there { gaps } else { Some((gaps.map_or(r, |(first, _)| first), r)) })) {
                open.remove(&(old, r));
            }
            open.insert((c, r));
        }
    }
    None
}

/// The jobs player `p`'s units have orders for: each group with a build in its mission queue, and the
/// plot it builds on (where the moves before the build end). A worker on its way for some turns is
/// not asked again until it is done, so without these a second one would walk to the same job and
/// find it finished.
pub(crate) fn jobs(g: &Game, p: PlayerId) -> Vec<(GroupId, PlotIdx)> {
    let mut out = Vec::new();
    for grp in g.players[p].units.iter().filter_map(|&u| g.units[u].group) {
        if g.groups[grp].mission_queue.is_empty() || out.iter().any(|&(o, _)| o == grp) {
            continue;
        }
        let Some(mut at) = g.group_plot(grp) else { continue };
        for m in g.groups[grp].mission_queue.iter() {
            match m.mission_type {
                MissionType::MISSION_MOVE_TO | MissionType::MISSION_ROUTE_TO => at = g.map.plot_xy(m.data1, m.data2).unwrap_or(at),
                MissionType::MISSION_BUILD => {
                    out.push((grp, at));
                    break;
                }
                _ => {}
            }
        }
    }
    out
}

/// Roads worth building this turn: (plot, value).
pub fn road_plan(g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    let d = g.d;
    let team = g.players[p].team;
    let can_road = d.builds.iter().any(|b| b.route.is_some() && b.improvement.is_none() && b.tech_prereq.map_or(true, |t| g.team_is_has_tech(team, Some(t))));
    if !can_road {
        return Vec::new();
    }
    let cities = &g.players[p].cities;
    let mut out: Vec<(PlotIdx, i32)> = Vec::new();
    let add = |out: &mut Vec<(PlotIdx, i32)>, q: PlotIdx, v: i32| {
        if let Some(e) = out.iter_mut().find(|(o, _)| *o == q) {
            e.1 = e.1.max(v);
        } else {
            out.push((q, v));
        }
    };
    for (i, &a) in cities.iter().enumerate() {
        let pa = g.city_plot(a);
        for &b in cities.iter().skip(i + 1) {
            let pb = g.city_plot(b);
            if g.map.plots[pa].area != g.map.plots[pb].area {
                continue;
            }
            let (ax, ay) = g.map.xy(pa);
            let (bx, by) = g.map.xy(pb);
            if g.plot_distance(ax, ay, bx, by) > 8 || g.city_is_connected_to(a, b) {
                continue;
            }
            let v = 60 + 8 * (g.cities[a].population + g.cities[b].population).min(20);
            if let Some((first, last)) = missing_road(g, p, pa, pb) {
                add(&mut out, first, v);
                add(&mut out, last, v);
            }
        }
    }
    // Improved resources anywhere inside our borders not yet linked to their nearest city on the
    // same landmass (covers both city crosses and ring-3+ plots).
    if !cities.is_empty() {
        for q in g.map.plot_ids() {
            let plot = &g.map.plots[q];
            if plot.owner != Some(p) || plot.plot_city.is_some() || g.plot_is_water(q) {
                continue;
            }
            // (A resource we have not revealed is none: nobody knows that a mine stands on iron.)
            let (Some(bonus), Some(imp)) = (g.plot_get_bonus_type(q, Some(team)), plot.improvement_type) else { continue };
            // Mana counts with no route (`ffh_core::mana`): a Wellspring's node or a unique site
            // on it needs no road.
            if d.bonuses[bonus].tech_free.is_some() || !d.improvements[imp].improvement_bonus[bonus].bonus_trade {
                continue;
            }
            let area = plot.area;
            let (qx, qy) = g.map.xy(q);
            let city = plot
                .working_city
                .filter(|&c| g.cities.contains(c) && g.cities[c].owner == p && g.map.plots[g.city_plot(c)].area == area)
                .or_else(|| {
                    cities
                        .iter()
                        .copied()
                        .filter(|&c| g.map.plots[g.city_plot(c)].area == area)
                        .min_by_key(|&c| (g.plot_distance(qx, qy, g.cities[c].x, g.cities[c].y), c))
                });
            let Some(c) = city else { continue };
            if g.plot_is_connected_to(q, c) {
                continue;
            }
            let pc = g.city_plot(c);
            if plot.route_type.is_none() {
                add(&mut out, q, 95);
            } else if let Some((r, _)) = missing_road(g, p, q, pc) {
                add(&mut out, r, 95);
            }
        }
    }
    out
}

/// What [`build_value`] reads that does not depend on the build: the commerce weight (the
/// player's sliders) and the food weight of each working city (a chop's), what each working
/// city's citizens work over the horizon (an improvement's), and the yields of the current
/// improvement of the plot being scored. Filled on first use during one worker's search, which
/// changes nothing in the game.
struct ValueCx {
    commerce_w: i32,
    food_w: Vec<(CityId, i32)>,
    old: Option<(PlotIdx, [i32; YieldType::NUM])>,
    work: Vec<(CityId, crate::valuation::CityWork)>,
    /// What a gold a turn is worth to the player (`valuation::gold_points`), read once.
    gold: Option<i32>,
}

impl ValueCx {
    fn new(g: &Game, p: PlayerId) -> ValueCx {
        // Commerce matters more to an empire that cannot afford its research.
        let research = crate::economy::spend_pct(g, p);
        let commerce_w = crate::valuation::worker_commerce_weight(research);
        ValueCx { commerce_w, food_w: Vec::new(), old: None, work: Vec::new(), gold: None }
    }

    /// What working city `c` needs: food while it can grow, none when its owner ignores food.
    fn food_weight(&mut self, g: &Game, c: CityId) -> i32 {
        if g.players[g.cities[c].owner].ignore_food {
            return 0;
        }
        if let Some(&(_, w)) = self.food_w.iter().find(|(o, _)| *o == c) {
            return w;
        }
        let surplus = g.city_yield_rate(c, YieldType::YIELD_FOOD) - g.city_food_consumption(c, false, 0);
        let happy_room = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
        let w = crate::valuation::worker_food_weight(surplus, happy_room);
        self.food_w.push((c, w));
        w
    }

    /// What city `c`'s citizens work over the horizon (`valuation::city_work`), read once.
    fn work(&mut self, g: &Game, c: CityId) -> &crate::valuation::CityWork {
        let i = match self.work.iter().position(|(o, _)| *o == c) {
            Some(i) => i,
            None => {
                let gold = *self.gold.get_or_insert_with(|| crate::valuation::gold_points(g, g.cities[c].owner));
                self.work.push((c, crate::valuation::city_work(g, c, gold)));
                self.work.len() - 1
            }
        };
        &self.work[i].1
    }

    /// The yields player `p` gets from the improvement on `plot` now (0 without one).
    fn old_yields(&mut self, g: &Game, p: PlayerId, plot: PlotIdx) -> [i32; YieldType::NUM] {
        if let Some((q, old)) = self.old {
            if q == plot {
                return old;
            }
        }
        let mut old = [0; YieldType::NUM];
        if let Some(o) = g.map.plots[plot].improvement_type {
            for (y, slot) in old.iter_mut().enumerate() {
                *slot = g.plot_calculate_improvement_yield_change(plot, o, YieldType::from_usize(y), Some(p), false, false);
            }
        }
        self.old = Some((plot, old));
        old
    }
}

/// Forests a city keeps around it whatever a chop would give (lumber mills, health).
const KEEP_FORESTS: i32 = 3;
/// A chop's hammers count as this many turns of production on the plot when they rush a
/// settler, a worker or a world wonder.
const CHOP_TURNS: i32 = 10;

/// The feature `build` clears from `plot` for `p`: none when the build keeps it, or the
/// civilization maintains it (the elves' forests stay under their improvements).
fn cleared_feature(g: &Game, p: PlayerId, plot: PlotIdx, build: BuildType) -> Option<FeatureType> {
    let f = g.map.plots[plot].feature_type?;
    if !g.d.builds[build].feature_remove[f] {
        return None;
    }
    let civ = g.player_get_civilization_type(p)?;
    (!g.d.civilizations[civ].maintain_features[f]).then_some(f)
}

/// What clearing feature `f` from `plot` with `build` is worth (see the module docs); `None`
/// when the feature is kept. A plain chop (no improvement) is worth its hammers only to a city
/// rushing a settler, a worker or a world wonder.
fn clearing_value(g: &Game, p: PlayerId, plot: PlotIdx, build: BuildType, f: FeatureType, cx: &mut ValueCx) -> Option<i32> {
    let d = g.d;
    if d.ty::<FeatureType>("FEATURE_FOREST_ANCIENT") == Some(f) {
        return None;
    }
    let pl = &g.players[p];
    if d.civic_options.keys().filter_map(|o| pl.civics[o]).any(|c| d.civics[c].feature_happiness_changes[f] > 0) {
        return None;
    }
    let city = g.map.plots[plot].working_city.filter(|&c| g.cities[c].owner == p)?;
    // (A sick citizen costs a food, nothing to a player that ignores food.)
    if !pl.ignore_food && d.features[f].health_percent > 0 && g.city_good_health(city) - g.city_bad_health(city, false, 0) <= 1 {
        return None;
    }
    let same = (0..g.city_num_city_plots(city).max(0) as usize)
        .filter_map(|i| g.city_index_plot(city, i))
        .filter(|&q| g.map.plots[q].feature_type == Some(f) && g.map.plots[q].owner == Some(p))
        .count() as i32;
    if same <= KEEP_FORESTS && d.features[f].health_percent >= 0 && d.ty::<FeatureType>("FEATURE_FOREST") == Some(f) {
        return None;
    }
    // The feature's own yields, lost on a worked plot.
    let team = g.players[p].team;
    let mut value = 0;
    if g.plot_is_being_worked(plot) {
        let weights = [cx.food_weight(g, city), crate::valuation::WORKER_PRODUCTION_WEIGHT, cx.commerce_w];
        for (y, w) in weights.iter().enumerate() {
            let yt = YieldType::from_usize(y);
            let lost = g.plot_calculate_nature_yield(plot, yt, Some(team), false) - g.plot_calculate_nature_yield(plot, yt, Some(team), true);
            value -= lost * w;
        }
    }
    // The hammers, to the city that receives them.
    let (hammers, to) = g.plot_get_feature_production(plot, build, team);
    if let Some(c) = to.filter(|&c| g.cities[c].owner == p && !g.city_is_production_process(c)) {
        let wonder = g.city_production_building(c).is_some_and(|b| d.buildings[b].building_class_type.is_some_and(|k| ffh_core::utils::is_world_wonder_class(d, k)));
        let rush = g.city_is_food_production(c) || wonder;
        value += if rush { hammers * crate::valuation::WORKER_PRODUCTION_WEIGHT / CHOP_TURNS } else { 0 };
    }
    Some(value)
}

/// Value of performing `build` on `plot` for player `p` (0 = not worth it), done `start` turns
/// from now (the worker's travel and the build's time).
fn build_value(g: &Game, v: &View, p: PlayerId, plot: PlotIdx, build: BuildType, start: i32, cx: &mut ValueCx) -> i32 {
    let d = g.d;
    let info = &d.builds[build];
    let pl = &g.map.plots[plot];
    if info.improvement.is_none() && info.route.is_none() {
        // A plain chop (Remove Forest): worth its hammers to a city rushing a settler, a worker
        // or a world wonder, unless the feature is kept. (Remove Jungle: the food of a worked plot.)
        let chop = cleared_feature(g, p, plot, build).and_then(|f| clearing_value(g, p, plot, build, f, cx)).map_or(0, |v| v.max(0));
        dlog::term("improvement", "chop", chop);
        return chop;
    }
    if let Some(imp) = info.improvement {
        // (A Trading Post is never replaced: its claim on the land around ends with it.)
        if pl.improvement_type.is_some_and(|now| now == imp || d.improvements[now].claim_range > 0) {
            return 0;
        }
        // The great-person cards' improvements (docs/CARDS.md); a card's battle improvement (the
        // Trench), where our units hold.
        if let Some(value) = crate::ext::build_value(g, p, plot, build, imp) {
            dlog::term("improvement", "card", value);
            return value;
        }
        improvement_value(g, v, p, plot, build, imp, start, cx)
    } else if info.route.is_some() {
        if pl.route_type.is_some() {
            return 0;
        }
        let road = v.roads.iter().find(|(q, _)| *q == plot).map_or(0, |&(_, val)| val);
        dlog::term("improvement", "road_plan", road);
        road
    } else {
        0
    }
}

/// Whether the plot has an improvement a worker would undo work by replacing: not City Ruins, which
/// nobody built and which give nothing.
pub(crate) fn improved(g: &Game, q: PlotIdx) -> bool {
    g.map.plots[q].improvement_type.is_some_and(|i| i.idx() as i32 != g.d.defines.ruins_improvement)
}

/// [`build_value`] of an improvement, derived from the rules (docs/AI_ARCHITECTURE.md, section
/// 5.3; Phase 4b, workers; docs/AI_LOG.md, "Worker jobs by what the citizens work"): what the
/// plot's working city of ours works with the improvement over what it works without it, over the
/// horizon (`valuation::plot_change_points`): the plot's yields as the rules give them with the
/// improvement (the feature the build clears gone, a Financial leader's extra yield at its
/// threshold), from the turn it is done (`start`: the worker's travel and the build's time),
/// growing as the rules grow it while worked (a Cottage's upgrade time at the game's speed),
/// worked when it ranks among the plots the city's citizens work (now, and one more citizen at
/// each growth before the city's caps); read on the worker scale at a hammer's rate
/// (`valuation::building_to_worker_points`). Nothing for a plot no citizen of ours would work
/// within the horizon. A resource it connects adds its value (a judgment: the resource's worth to
/// the empire) once its trade technology makes it count; an improvement that connects a resource is
/// never replaced by one that does not, nor any improvement for less than 60 (City Ruins are no
/// improvement, [`improved`]: a ruined tile is built on as a bare one).
#[allow(clippy::too_many_arguments)]
fn improvement_value(g: &Game, v: &View, p: PlayerId, plot: PlotIdx, build: BuildType, imp: ImprovementType, start: i32, cx: &mut ValueCx) -> i32 {
    let d = g.d;
    let pl = &g.map.plots[plot];
    let mut value = 0;
    if let Some(c) = pl.working_city.filter(|&c| g.cities[c].owner == p) {
        let old_change = cx.old_yields(g, p, plot);
        let yields = PlotYields::new(g, p, plot, build, old_change);
        let cw = cx.work(g, c);
        let points = |i: ImprovementType| -> i32 { cw.points(&yields.with(g, i)) };
        let h = crate::valuation::horizon(g);
        let mut stages = vec![(0, points(imp))];
        let (mut cur, mut at) = (imp, 0);
        for _ in 0..4 {
            let Some(next) = d.improvements[cur].improvement_upgrade.filter(|&n| n != imp) else { break };
            at += g.plot_get_upgrade_time_left(plot, cur, Some(p)).max(1);
            if start + at >= h {
                break;
            }
            stages.push((at, points(next)));
            cur = next;
        }
        let old = g.city_can_work(c, plot).then(|| cw.points(&pl.yields));
        let bp = crate::valuation::plot_change_points(cw, old, &stages, start);
        value = crate::valuation::building_to_worker_points(bp);
    }
    let mut log = dlog::Steps::new("improvement", 0);
    log.at("worked_yields", value);
    if let Some(b) = pl.bonus_type {
        let revealed = d.bonuses[b].tech_reveal.map_or(true, |t| g.team_is_has_tech(v.team, Some(t)));
        let traded_now = pl.improvement_type.is_some_and(|o| d.improvements[o].improvement_bonus[b].bonus_trade);
        if revealed && d.improvements[imp].improvement_bonus[b].bonus_trade && !traded_now {
            // Any resource is worth connecting but one the player has no use for.
            let any = if g.player_bonus_is_useless(p, b) { 0 } else { 100 };
            let worth = any + g.player_ai_bonus_val(p, b, 1).min(400) / 2;
            // It reaches the cities only with its trade technology (Incense: Philosophy): half
            // while that is being researched, nothing before.
            value += match d.bonuses[b].tech_city_trade {
                Some(t) if !g.team_is_has_tech(v.team, Some(t)) => if g.player_get_current_research(p) == Some(t) { worth / 2 } else { 0 },
                _ => worth,
            };
            log.at("resource", value);
        } else if revealed && traded_now {
            // Never replace the improvement that connects a resource with one that does not.
            log.at("keeps_the_resource", 0);
            return 0;
        }
    }
    if value <= 0 || improved(g, plot) && value < 60 {
        log.at("too_little_to_replace", 0);
        return 0; // do not churn improvements
    }
    value
}

/// The yields `p` would get from a plot with another improvement, as the rules give them
/// ([`improvement_value`]): the plot's yields now less its improvement's (`old_change`) and the
/// feature `build` clears, plus the new improvement's yield change, a Financial leader's extra
/// yield where the result reaches its threshold, and no food for an owner that ignores food.
struct PlotYields {
    plot: PlotIdx,
    p: PlayerId,
    /// The plot's yields without its improvement, the cleared feature or a threshold's extra.
    base: [i32; YieldType::NUM],
    ths: [i32; YieldType::NUM],
    extra: i32,
    fallow: bool,
}

impl PlotYields {
    fn new(g: &Game, p: PlayerId, plot: PlotIdx, build: BuildType, old_change: [i32; YieldType::NUM]) -> PlotYields {
        let team = g.players[p].team;
        let mut cleared = [0; YieldType::NUM];
        if cleared_feature(g, p, plot, build).is_some() {
            for (y, slot) in cleared.iter_mut().enumerate() {
                let yt = YieldType::from_usize(y);
                *slot = g.plot_calculate_nature_yield(plot, yt, Some(team), false) - g.plot_calculate_nature_yield(plot, yt, Some(team), true);
            }
        }
        let extra = g.d.defines.extra_yield;
        let ths = g.players[p].extra_yield_threshold;
        let now = &g.map.plots[plot].yields;
        let base = std::array::from_fn(|y| {
            // The plot's yields before a threshold's extra yield, now.
            let raw = if ths[y] > 0 && now[y] >= ths[y] + extra { now[y] - extra } else { now[y] };
            raw - old_change[y] - cleared[y]
        });
        // An owner that ignores food (Fallow) gets none from its plots (the rules'
        // `plot_calculate_yield`), whatever the improvement's yield change says.
        PlotYields { plot, p, base, ths, extra, fallow: g.players[p].ignore_food }
    }

    /// The plot's yields with improvement `imp`.
    fn with(&self, g: &Game, imp: ImprovementType) -> [i32; YieldType::NUM] {
        std::array::from_fn(|y| {
            if self.fallow && y == YieldType::YIELD_FOOD.idx() {
                return 0;
            }
            let r = self.base[y] + g.plot_calculate_improvement_yield_change(self.plot, imp, YieldType::from_usize(y), Some(self.p), false, false);
            (r + if self.ths[y] > 0 && r >= self.ths[y] { self.extra } else { 0 }).max(0)
        })
    }
}

/// Whether some worker does `build` (`UnitInfo::worker`, docs/EMPIRE.md section 6), not used up by
/// it.
pub fn worker_build(d: &GameData, build: BuildType) -> bool {
    !d.builds[build].kill && d.units.iter().any(|u| u.worker && u.builds[build])
}

/// Is a worker on this plot in danger (enemy units can reach it next turn)?
pub fn worker_in_danger(g: &Game, v: &View, plot: PlotIdx) -> bool {
    v.danger_at(plot) > 0 && g.map.plots[plot].plot_city.is_none()
}

/// Where a threatened worker goes this turn: a city of ours it can reach, else a plot no
/// visible enemy can reach, else one our soldiers hold, else the least dangerous; nearer our
/// nearest city first; one the rules find it a way to. None when we have no city.
fn refuge(g: &Game, v: &mut View, u: UnitId) -> Option<PlotIdx> {
    let p = v.p;
    let here = g.unit_plot(u);
    let city = nearest_city(g, p, here)?;
    let (cx, cy) = (g.cities[city].x, g.cities[city].y);
    let grp = g.units[u].group?;
    let mut plots: Vec<PlotIdx> = v.flood.run(g, u, 0, false).iter().map(|r| r.plot).filter(|&q| g.map.plots[q].owner.map_or(true, |o| o == p)).collect();
    plots.sort_by_cached_key(|&q| {
        let plot = &g.map.plots[q];
        let ours = plot.plot_city.is_some_and(|c| g.cities[c].owner == p);
        let danger = v.danger_at(q);
        let held = plot.units.iter().any(|&o| g.units[o].owner == p && g.d.units[g.units[o].unit_type].fights());
        let rank = if ours { 0 } else if danger == 0 { 1 } else if held { 2 } else { 3 };
        let (x, y) = g.map.xy(q);
        (rank, if rank == 3 { danger } else { 0 }, g.plot_distance(x, y, cx, cy), q)
    });
    plots.into_iter().find(|&q| q == here || g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some())
}

/// How many jobs without a way to them a worker passes over in each range before it gives up.
const REFUSED_JOBS: usize = 8;

/// Whether the AI's worker group `grp`, sent from `here` to `plot`, would end its turn where it flees
/// from at the start of the next ([`worker_in_danger`], read by `units::play`): it went out, fled
/// back to the same city, and set out again, for as long as the enemy stayed. (A human's automated
/// worker is asked again on its way only when an enemy can really reach it, which the rules' path
/// finder avoids already.) False for a move the rules refuse: the worker waits for that one.
fn flees_on_the_way(g: &Game, v: &View, grp: GroupId, here: PlotIdx, plot: PlotIdx, flags: i32) -> bool {
    !g.players[v.p].human
        && !worker_in_danger(g, v, here)
        && g.group_find_path(grp, here, plot, flags).and_then(|path| path.end_turn_plot).is_some_and(|q| worker_in_danger(g, v, q))
}

/// The best (plot, build, score) for worker `u` among the plots it reaches, but for the `refused`
/// ones.
#[allow(clippy::too_many_arguments)]
fn best_build(
    g: &Game,
    v: &View,
    u: UnitId,
    sea: bool,
    reach: &[crate::reach::Reached],
    builds: &[BuildType],
    bans: &BuildBans,
    cx: &mut ValueCx,
    allow: &dyn Fn(&Game, PlotIdx, BuildType) -> bool,
    refused: &[PlotIdx],
) -> Option<(PlotIdx, BuildType, i64)> {
    let p = v.p;
    let work_rate = g.unit_work_rate(u, true).max(1);
    let mut best: Option<(PlotIdx, BuildType, i64)> = None;
    dlog::begin(g, p, "improvement", "");
    for r in reach {
        let q = r.plot;
        let pl = &g.map.plots[q];
        // (Nobody's land takes a road of the plan between two cities of ours, nothing else.)
        let ours = pl.owner == Some(p);
        if !ours && (pl.owner.is_some() || !v.roads.iter().any(|&(rq, _)| rq == q)) || v.danger_at(q) > 0 || v.is_claimed(q) || refused.contains(&q) {
            continue;
        }
        // Another worker's job, chosen on an earlier turn.
        if v.jobs.iter().any(|&(o, j)| j == q && g.units[u].group != Some(o)) {
            continue;
        }
        if sea != g.plot_is_water(q) {
            continue;
        }
        let in_radius = pl.working_city.is_some_and(|c| g.cities[c].owner == p);
        let road = v.roads.iter().any(|(rq, _)| *rq == q);
        let outer_bonus = !in_radius
            && pl.bonus_type.is_some_and(|b| g.d.bonuses[b].tech_reveal.map_or(true, |t| g.team_is_has_tech(v.team, Some(t))));
        if !in_radius && !road && !outer_bonus {
            continue;
        }
        for &b in builds {
            // `build_value`'s first zero cases, checked before the costlier tests (all of them
            // pure, so the order does not matter): the improvement is already there; a route
            // where there is one, or that the road plan does not ask for; a chop outside our
            // cities' plots or where there is nothing to clear; outside a city's cross, only an
            // improvement that connects the plot's resource.
            let info = &g.d.builds[b];
            if !ours && (info.improvement.is_some() || info.route.is_none()) {
                continue;
            }
            match (info.improvement, info.route) {
                (Some(imp), _) => {
                    if pl.improvement_type == Some(imp) {
                        continue;
                    }
                    if !in_radius && !pl.bonus_type.is_some_and(|bn| g.d.improvements[imp].improvement_bonus[bn].bonus_trade) {
                        continue;
                    }
                }
                (None, Some(_)) => {
                    if pl.route_type.is_some() || !road {
                        continue;
                    }
                }
                (None, None) => {
                    if !in_radius || cleared_feature(g, p, q, b).is_none() {
                        continue;
                    }
                }
            }
            if !bans.allowed(g, q, b) || !allow(g, q, b) || !g.unit_can_build(u, q, b, false) {
                continue;
            }
            // The build's time on this plot (a feature to clear first takes longer), less what was
            // done there before, at the rate the rules let the worker build.
            let left = (g.plot_get_build_time(q, b) - pl.build_progress[b]).max(1);
            let time = (left + work_rate - 1) / work_rate;
            dlog::nothing("improvement", "", 0);
            dlog::open("improvement");
            let value = build_value(g, v, p, q, b, r.turns + time, cx);
            // (A build is one option, on the tile where it scores best.)
            dlog::option("improvement", "", &info.base.type_, value, dlog::Rate::per(100, r.turns * 2 + time + 3), "");
            if value <= 0 {
                continue;
            }
            let score = value as i64 * 100 / (r.turns as i64 * 2 + time as i64 + 3);
            if best.map_or(true, |(_, _, s)| score > s) {
                best = Some((q, b, score));
            }
        }
    }
    best
}

pub fn worker(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, sea: bool) {
    worker_with(g, v, grp, u, sea, &|_, _, _| true);
}

/// [`worker`] considering only the builds `allow` accepts on a plot (automated workers of
/// human players: network only, one city).
pub fn worker_with(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, sea: bool, allow: &dyn Fn(&Game, PlotIdx, BuildType) -> bool) {
    let p = v.p;
    let here = g.unit_plot(u);
    // Flee danger first.
    if !sea && worker_in_danger(g, v, here) {
        crate::trace!(g, p, "worker {:?} at {:?} flees", u, g.map.xy(here));
        if let Some(q) = refuge(g, v, u) {
            if q != here {
                // Our own danger map chose the plot: the rules' AI path finder would refuse a
                // path for a non-combat group that starts or ends next to the enemy (pathValid's
                // AI_getPlotDanger), and the worker would stay where it is to be captured.
                move_to(g, grp, q, MOVE_IGNORE_DANGER);
            }
            if alive(g, grp) && g.group_ready_to_move(grp, true) {
                skip(g, grp);
            }
            return;
        }
    }
    if sea && crate::ext::sea_worker(g, v, grp, u) { return; } // civ-mechanics
    let ut = g.units[u].unit_type;
    // Builds with an improvement, a route, hammers from a cleared feature (a chop), or one that
    // clears a feature which costs its plot yields (Remove Jungle).
    let builds: Vec<BuildType> = g
        .d
        .builds
        .keys()
        .filter(|&b| {
            let info = &g.d.builds[b];
            let clears_a_burden = || g.d.features.keys().any(|f| info.feature_remove[f] && g.d.features[f].yield_change.iter().any(|&y| y < 0));
            g.d.units[ut].builds[b] && (info.improvement.is_some() || info.route.is_some() || info.feature_production.iter().any(|&h| h > 0) || clears_a_burden())
        })
        .collect();
    let bans = BuildBans::new(g, p);
    let mut cx = ValueCx::new(g, p);
    // Work within 8 turns; with none, the newer cities further away (up to 25 turns).
    // The reach is an estimate (`reach.rs`): a job the rules find no way to (closed borders behind
    // the fog, a ship's step between two land corners) is passed over, as the same choice would
    // come back every turn.
    let mut best: Option<(PlotIdx, BuildType, i32)> = None;
    let mut refused: Vec<PlotIdx> = Vec::new();
    let mut reach_len = 0;
    // A job passed over because the way there ends today where the worker would flee from tomorrow.
    let mut waits = false;
    'ranges: for range in [8, 25] {
        let reach = v.flood.run(g, u, range, false);
        reach_len = reach.len();
        for _ in 0..REFUSED_JOBS {
            let Some((plot, build, _)) = best_build(g, v, u, sea, &reach, &builds, &bans, &mut cx, allow, &refused) else { break };
            let way = if plot == here { Some(0) } else { route_flags(g, grp, plot) };
            if let Some(flags) = way {
                if !sea && plot != here && flees_on_the_way(g, v, grp, here, plot, flags) {
                    crate::trace!(g, p, "worker {:?} at {:?}: the way to {:?} leads into danger", u, g.map.xy(here), g.map.xy(plot));
                    waits = true;
                    refused.push(plot);
                    continue;
                }
                best = Some((plot, build, flags));
                break 'ranges;
            }
            crate::trace!(g, p, "worker {:?} at {:?}: no way to {:?}", u, g.map.xy(here), g.map.xy(plot));
            refused.push(plot);
        }
        if waits {
            break; // (The danger passes: no march to a far city for a poorer job.)
        }
    }
    let Some((plot, build, flags)) = best else {
        if waits {
            dlog::close("improvement", "", "the way to every job leads into danger");
            hold(g, grp);
            return;
        }
        dlog::close("improvement", "", "nothing worth building");
        crate::trace!(g, p, "worker {:?} at {:?}: nothing to build ({} plots in reach)", u, g.map.xy(here), reach_len);
        // Nothing to do: wait in a city.
        if g.map.plots[here].plot_city.is_none() {
            if sea {
                crate::naval::port(g, p, grp, here);
            } else {
                walk_to_a_city(g, grp, here);
            }
        }
        if alive(g, grp) && g.group_ready_to_move(grp, true) {
            hold(g, grp);
        }
        return;
    };
    // A move the rules' AI path finder refuses for danger (a non-combat group next to it, C++
    // `pathValid`) is asked for again next turn rather than traded for the next best job: taking
    // the next job cost more than the rare wait (docs/AI_LOG.md, "Stuck workers take their next
    // best job").
    dlog::pick(g, p, "improvement", "", &g.d.builds[build].base.type_, "value");
    v.claimed.push(plot);
    crate::trace!(g, p, "worker {:?} at {:?}: {} at {:?}", u, g.map.xy(here), g.d.builds[build].base.type_, g.map.xy(plot));
    if plot != here {
        move_to(g, grp, plot, flags);
        if !alive(g, grp) {
            return;
        }
        push(g, grp, MissionType::MISSION_BUILD, build.i(), -1, 0, true);
    } else {
        push(g, grp, MissionType::MISSION_BUILD, build.i(), -1, 0, false);
    }
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
}

/// What `build` on `plot` is worth to `p` now (`sanity.rs`).
#[cfg(test)]
pub(crate) fn build_worth(g: &Game, v: &View, p: PlayerId, plot: PlotIdx, build: BuildType) -> i32 {
    build_value(g, v, p, plot, build, 0, &mut ValueCx::new(g, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::{self as prod, Choice};
    use ffh_core::structs::MissionData;

    const P0: PlayerId = PlayerId(0);

    /// The one-landmass AI game (flat grassland without rivers) with player 0 holding a city at
    /// (5, 5) of size 3 with two defenders and another at (10, 5), the techs of roads, farms,
    /// mines, cottages and City States, and no worker.
    fn game() -> (Game, CityId) {
        let mut g = crate::testkit::one_landmass_game(4);
        let c = g.player_init_city(P0, 5, 5, true, true);
        g.city_change_population(c, 2);
        g.player_init_city(P0, 10, 5, true, true);
        let team = g.players[P0].team;
        for t in ["TECH_EXPLORATION", "TECH_AGRICULTURE", "TECH_MINING", "TECH_EDUCATION", "TECH_CARTOGRAPHY"] {
            g.team_set_has_tech(team, g.d.t::<TechType>(t), true, Some(P0), false, false);
        }
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        for _ in 0..2 {
            g.player_init_unit(P0, warrior, 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        (g, c)
    }

    fn workers(g: &Game, p: PlayerId) -> usize {
        g.players[p].units.iter().filter(|&&u| g.unit_is_worker(u)).count()
    }

    fn play_turn(g: &mut Game) {
        for _ in 0..200_000 {
            g.update();
            if g.at_turn_boundary() {
                return;
            }
        }
        panic!("turn {} does not end", g.game_turn());
    }

    fn improved(g: &Game, p: PlayerId) -> usize {
        g.map.plot_ids().filter(|&q| g.map.plots[q].owner == Some(p) && g.map.plots[q].plot_city.is_none() && (g.map.plots[q].improvement_type.is_some() || g.map.plots[q].route_type.is_some())).count()
    }

    /// A city run by hand with no worker in the empire trains one first.
    #[test]
    fn a_city_run_by_hand_trains_the_first_worker() {
        let (g, c) = game();
        assert!(!g.city_is_governed(c));
        let ai = crate::Ai::new();
        let got = prod::decide(&ai, &g, c);
        assert!(matches!(got, Some((Choice::Train(u, UnitAIType::UNITAI_WORKER), "first_worker")) if g.d.units[u].worker), "{got:?}");
    }

    /// Under a governed civic the AI's workers come from its empire orders: with none, it places
    /// one (docs/EMPIRE.md, 6.1).
    #[test]
    fn a_governed_empire_places_a_worker_order() {
        let (mut g, c) = game();
        let civic = g.d.t::<CivicType>("CIVIC_CITY_STATES");
        let option = g.d.civics[civic].civic_option_type.unwrap();
        g.player_set_civics(P0, option, Some(civic));
        assert!(g.city_is_governed(c));
        g.city_clear_order_queue(c);
        let ai = crate::Ai::new();
        crate::governor::turn(&ai, &mut g, P0);
        let q = &g.cities[c].order_queue;
        assert!(
            q.iter().any(|o| o.empire && o.order_type == OrderType::ORDER_TRAIN && g.d.units[UnitType::from_usize(o.data1 as usize)].worker),
            "{:?}",
            q.iter().map(|o| (o.order_type, o.data1, o.empire)).collect::<Vec<_>>()
        );
    }

    /// With a worker, the AI improves a plot of its city within 12 turns.
    #[test]
    fn an_ai_worker_improves_its_land() {
        let (mut g, _) = game();
        let worker = g.d.t::<UnitType>("UNIT_WORKER");
        g.player_init_unit(P0, worker, 5, 5, None, None);
        let before = improved(&g, P0);
        for _ in 0..12 {
            play_turn(&mut g);
            if improved(&g, P0) > before {
                return;
            }
        }
        panic!("no plot improved in 12 turns ({} workers)", workers(&g, P0));
    }

    /// Under City States (the revolution timer holds the civic) every worker of the AI stays
    /// automated through 40 turns of its own play, by the harness's invariants, and the land is
    /// improved.
    #[test]
    fn under_city_states_the_ais_workers_stay_automated() {
        let (mut g, _) = game();
        let worker = g.d.t::<UnitType>("UNIT_WORKER");
        g.player_init_unit(P0, worker, 5, 5, None, None);
        let escorted = g.player_init_unit(P0, worker, 5, 5, None, None);
        let guard = g.players[P0].units[0];
        let gg = g.units[guard].group;
        g.unit_join_group(escorted, gg, false);
        let civic = g.d.t::<CivicType>("CIVIC_CITY_STATES");
        let option = g.d.civics[civic].civic_option_type.unwrap();
        g.player_set_civics(P0, option, Some(civic));
        let before = improved(&g, P0);
        for _ in 0..40 {
            g.players[P0].revolution_timer = 100;
            play_turn(&mut g);
            assert_eq!(g.player_workers_automated(P0), Some(civic));
            ffh_harness::check::check(&g);
        }
        assert!(improved(&g, P0) > before, "the automated workers improved the land");
    }

    /// Revealed owned bonuses outside every city's 21-tile cross are still improved (by a worker
    /// on land or a work boat at sea) and roaded back to the empire's cities.
    #[test]
    fn an_ai_worker_improves_and_roads_an_outer_bonus() {
        let (mut g, _) = game();
        let d = g.d;
        let team = g.players[P0].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_FISHING"), true, Some(P0), false, false);
        // (2, 5) is flat land distance 3 from (5, 5): outside its working cross.
        let outer = g.map.plot_xy(2, 5).unwrap();
        for x in 2..=4 {
            let q = g.map.plot_xy(x, 5).unwrap();
            g.map.plots[q].owner = Some(P0);
        }
        assert!(g.map.plots[outer].working_city.is_none());
        let corn = d.t::<BonusType>("BONUS_CORN");
        let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
        let build_farm = d.t::<BuildType>("BUILD_FARM");
        g.map.plots[outer].bonus_type = Some(corn);
        let w = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WORKER"), 2, 5, Some(UnitAIType::UNITAI_WORKER), None);
        let mut v = crate::view::View::new(&g, P0);
        v.analyze(&g);
        let reach = vec![crate::reach::Reached { plot: outer, turns: 0 }];
        let builds = vec![build_farm];
        let bans = BuildBans::new(&g, P0);
        let mut cx = ValueCx::new(&g, P0);
        let picked = best_build(&g, &v, w, false, &reach, &builds, &bans, &mut cx, &|_, _, _| true, &[]);
        assert!(matches!(picked, Some((q, b, _)) if q == outer && b == build_farm), "outer land bonus improved: {picked:?}");

        // Once improved, `road_plan` schedules a road on the outer bonus.
        g.map.plots[outer].improvement_type = Some(farm);
        let plan = road_plan(&g, P0);
        assert!(plan.iter().any(|&(q, _)| q == outer), "outer improved bonus roaded: {plan:?}");

        // (1, 5) is coast distance 4 from (5, 5): outside its working cross.
        let sea_outer = g.map.plot_xy(1, 5).unwrap();
        assert!(g.plot_is_water(sea_outer) && g.map.plots[sea_outer].working_city.is_none());
        g.map.plots[sea_outer].owner = Some(P0);
        g.map.plots[sea_outer].bonus_type = Some(d.t::<BonusType>("BONUS_FISH"));
        let wb = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WORKBOAT"), 1, 5, Some(UnitAIType::UNITAI_WORKER_SEA), None);
        let build_fish = d.t::<BuildType>("BUILD_FISHING_BOATS");
        let reach_sea = vec![crate::reach::Reached { plot: sea_outer, turns: 0 }];
        let picked_sea = best_build(&g, &v, wb, true, &reach_sea, &[build_fish], &bans, &mut cx, &|_, _, _| true, &[]);
        assert!(matches!(picked_sea, Some((q, b, _)) if q == sea_outer && b == build_fish), "outer sea bonus improved: {picked_sea:?}");
    }

    /// A Bannor city on the west coast at (2, 5) with Fishing, its Work Boat beside it at (1, 5),
    /// and fish of ours at (4, 10), 6 steps along the coast. With `corners`, land at (0..=1, 2) and
    /// (0..=1, 9) leaves the boat's water only diagonal steps between two land plots.
    fn boat_and_fish(corners: bool) -> (Game, CityId, UnitId, PlotIdx) {
        let mut g = crate::testkit::one_landmass_game_with(4, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        if corners {
            for (x, y) in [(0, 2), (1, 2), (0, 9), (1, 9)] {
                let q = g.map.plot_xy(x, y).unwrap();
                g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
                g.plot_set_terrain_type(q, d.t::<TerrainType>("TERRAIN_GRASS"), false);
            }
            g.map_recalculate_areas();
            g.update_plot_groups();
        }
        let c = g.player_init_city(P0, 2, 5, true, true);
        let team = g.players[P0].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_FISHING"), true, Some(P0), false, false);
        let boat = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WORKBOAT"), 1, 5, Some(UnitAIType::UNITAI_WORKER_SEA), None);
        let fish = g.map.plot_xy(4, 10).unwrap();
        g.map.plots[fish].owner = Some(P0);
        g.map.plots[fish].bonus_type = Some(d.t::<BonusType>("BONUS_FISH"));
        g.players[P0].turn_active = true;
        (g, c, boat, fish)
    }

    /// Gives every water plot but the boat's and the fish's to player 1, out of player 0's sight.
    fn foreign_waters(g: &mut Game, boat: UnitId, fish: PlotIdx) {
        let (at, team) = (g.unit_plot(boat), g.players[P0].team);
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.plot_is_water(q) && q != at && q != fish {
                g.map.plots[q].owner = Some(PlayerId(1));
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
    }

    /// Whether the boat takes the fish as its job when asked, and whether it left (1, 5).
    fn boat_goes(g: &mut Game, boat: UnitId, fish: PlotIdx) -> (bool, bool) {
        let grp = g.units[boat].group.unwrap();
        let mut v = crate::view::View::new(g, P0);
        worker(g, &mut v, grp, boat, true);
        (v.is_claimed(fish), (g.units[boat].x, g.units[boat].y) != (1, 5))
    }

    /// A Work Boat on another water counts for no resource it cannot sail to.
    #[test]
    fn a_work_boat_on_another_water_does_not_count() {
        for corners in [false, true] {
            let (mut g, west, _, fish) = boat_and_fish(corners);
            // A port on the north coast, on the fish's side of the corners, with one more fish.
            let north = g.player_init_city(P0, 9, 8, true, true);
            let q = g.map.plot_xy(9, 9).unwrap();
            g.map.plots[q].owner = Some(P0);
            g.map.plots[q].bonus_type = Some(g.d.t::<BonusType>("BONUS_FISH"));
            g.map.plots[fish].bonus_type = None;
            assert_eq!(prod::sea_resources_unimproved_reachable(&g, north), 1);
            assert_eq!(prod::work_boat_wanted(&g, north), corners, "the boat in the west comes, or not");
            assert!(!prod::work_boat_wanted(&g, west));
        }
    }

    /// The road between two cities goes around a mountain range and over nobody's land, and is built
    /// from both its ends.
    #[test]
    fn a_road_goes_around_the_mountains() {
        let mut g = crate::testkit::one_landmass_game(4);
        let d = g.d;
        g.player_init_city(P0, 5, 5, true, true);
        g.player_init_city(P0, 11, 5, true, true);
        for y in 3..=8 {
            let q = g.map.plot_xy(8, y).unwrap();
            if y != 8 {
                g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
            }
        }
        let (a, b) = (g.map.plot_xy(5, 5).unwrap(), g.map.plot_xy(11, 5).unwrap());
        let mut laid = Vec::new();
        while let Some((first, last)) = missing_road(&g, P0, a, b) {
            for q in [first, last] {
                assert!(!g.plot_is_impassable(q) && !g.plot_is_water(q));
                g.plot_set_route_type(q, Some(d.t::<RouteType>("ROUTE_ROAD")), true);
                laid.push(q);
            }
            assert!(laid.len() < 20);
        }
        assert!(laid.contains(&g.map.plot_xy(8, 8).unwrap()), "through the gap");
        laid.sort();
        laid.dedup();
        assert_eq!(laid.len(), 5, "one road of the fewest plots");
        assert!(laid.iter().any(|&q| g.map.plots[q].owner.is_none()), "over nobody's land");

        // A worker builds the road there, and nothing else.
        let q = laid.iter().copied().find(|&q| g.map.plots[q].owner.is_none()).unwrap();
        g.plot_set_route_type(q, None, true);
        let (x, y) = g.map.xy(q);
        let w = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WORKER"), x, y, Some(UnitAIType::UNITAI_WORKER), None);
        let mut v = crate::view::View::new(&g, P0);
        let reach = [crate::reach::Reached { plot: q, turns: 0 }];
        let builds: Vec<BuildType> = d.builds.keys().collect();
        let bans = BuildBans::new(&g, P0);
        let picked = |g: &Game, v: &crate::view::View| best_build(g, v, w, false, &reach, &builds, &bans, &mut ValueCx::new(g, P0), &|_, _, _| true, &[]);
        v.roads = vec![(q, 100)];
        let found = picked(&g, &v);
        assert!(found.is_some_and(|(at, b, _)| at == q && d.builds[b].route.is_some() && d.builds[b].improvement.is_none()), "{found:?}");
        v.roads.clear();
        assert!(picked(&g, &v).is_none());
    }

    /// A Work Boat does not choose a resource the rules find no way to (closed borders behind the
    /// fog; only diagonal steps between two land plots), and no city trains a boat for it.
    #[test]
    fn a_work_boat_passes_over_a_resource_without_a_way_to_it() {
        let (mut g, c, boat, fish) = boat_and_fish(false);
        foreign_waters(&mut g, boat, fish);
        assert_eq!(prod::sea_resources_unimproved_reachable(&g, c), 0, "behind closed borders");
        assert!(!boat_goes(&mut g, boat, fish).0, "behind closed borders");

        let (mut g, c, boat, fish) = boat_and_fish(true);
        assert_eq!(prod::sea_resources_unimproved_reachable(&g, c), 0, "past the land corners");
        assert!(!boat_goes(&mut g, boat, fish).0, "past the land corners");
    }

    /// It sails to one it can reach: over free water, and through another team's waters under open
    /// borders, where the rules find no path over safe territory.
    #[test]
    fn a_work_boat_sails_through_open_borders() {
        let (mut g, c, boat, fish) = boat_and_fish(false);
        assert_eq!(prod::sea_resources_unimproved_reachable(&g, c), 1, "over free water");
        assert_eq!(boat_goes(&mut g, boat, fish), (true, true), "over free water");

        let (mut g, c, boat, fish) = boat_and_fish(false);
        foreign_waters(&mut g, boat, fish);
        let (us, them) = (g.players[P0].team, g.players[PlayerId(1)].team);
        g.teams[us].open_borders[them] = true;
        g.teams[them].open_borders[us] = true;
        assert_eq!(prod::sea_resources_unimproved_reachable(&g, c), 1, "through open borders");
        assert_eq!(boat_goes(&mut g, boat, fish), (true, true), "through open borders");
    }

    /// A second worker does not walk to the job another one is on its way to since an earlier turn; the
    /// one on its way does not lose its own.
    #[test]
    fn a_worker_leaves_another_workers_job_to_it() {
        let (mut g, _) = game();
        let worker_type = g.d.t::<UnitType>("UNIT_WORKER");
        let far = g.player_init_unit(P0, worker_type, 9, 8, Some(UnitAIType::UNITAI_WORKER), None);
        let near = g.player_init_unit(P0, worker_type, 5, 5, Some(UnitAIType::UNITAI_WORKER), None);
        let asked = |g: &mut Game, u: UnitId| {
            let mut v = View::new(g, P0);
            let grp = g.units[u].group.unwrap();
            let builds: Vec<BuildType> = g.d.builds.keys().filter(|&b| g.d.units[worker_type].builds[b]).collect();
            let (bans, mut cx) = (BuildBans::new(g, P0), ValueCx::new(g, P0));
            let reach = v.flood.run(g, u, 25, false);
            let best = best_build(g, &v, u, false, &reach, &builds, &bans, &mut cx, &|_, _, _| true, &[]);
            (grp, best.expect("a job").0)
        };
        let (_, plot) = asked(&mut g, near);
        // The other worker has the same job, some turns away.
        let grp = g.units[far].group.unwrap();
        let (x, y) = g.map.xy(plot);
        let order = |m: MissionType, data1: i32, data2: i32| MissionData { mission_type: m, data1, data2, flags: 0, push_turn: 0 };
        g.groups[grp].mission_queue.push(order(MissionType::MISSION_MOVE_TO, x, y));
        g.groups[grp].mission_queue.push(order(MissionType::MISSION_BUILD, g.d.t::<BuildType>("BUILD_FARM").i(), -1));
        assert_eq!(jobs(&g, P0), vec![(grp, plot)]);
        assert_ne!(asked(&mut g, near).1, plot);
        let v = View::new(&g, P0);
        assert!(v.jobs.iter().all(|&(o, _)| o == grp), "its own order does not bar it");
    }

    /// A Plantation on Incense brings the resource only with Philosophy, its trade technology.
    #[test]
    fn a_resource_waits_for_its_trade_technology() {
        let (mut g, _) = game();
        let d = g.d;
        let team = g.players[P0].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_CALENDAR"), true, Some(P0), false, false);
        let philosophy = d.t::<TechType>("TECH_PHILOSOPHY");
        g.team_set_has_tech(team, philosophy, false, Some(P0), false, false);
        let q = g.map.plot_xy(6, 5).unwrap();
        g.plot_set_bonus_type(q, Some(d.t::<BonusType>("BONUS_INCENSE")));
        let worth = |g: &Game| {
            let v = crate::view::View::new(g, P0);
            improvement_value(g, &v, P0, q, d.t("BUILD_PLANTATION"), d.t("IMPROVEMENT_PLANTATION"), 0, &mut ValueCx::new(g, P0))
        };
        let before = worth(&g);
        g.team_set_has_tech(team, philosophy, true, Some(P0), false, false);
        assert!(worth(&g) >= before + 100, "{} after {before}", worth(&g));
    }

    /// An improvement's yields as the rules give them: a Farm on grassland at the plot's yields
    /// plus its own; with the forest a Farm clears, without the forest's yields; for an owner
    /// that ignores food, no food however much the improvement adds.
    #[test]
    fn an_improvements_yields_are_the_rules_yields() {
        let (mut g, _) = game();
        let d = g.d;
        let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
        let build_farm = d.t::<BuildType>("BUILD_FARM");
        let food = YieldType::YIELD_FOOD.idx();
        let q = g.map.plot_xy(6, 5).unwrap();
        // Corn: the Farm's food without fresh water (the test land has none).
        g.map.plots[q].bonus_type = Some(d.t::<BonusType>("BONUS_CORN"));
        g.plot_update_yield(q);
        let now = g.map.plots[q].yields;
        let change: [i32; YieldType::NUM] = std::array::from_fn(|y| g.plot_calculate_improvement_yield_change(q, farm, YieldType::from_usize(y), Some(P0), false, false));
        assert!(change[food] > 0, "a Farm adds food: {change:?}");
        let with = PlotYields::new(&g, P0, q, build_farm, [0; YieldType::NUM]).with(&g, farm);
        assert_eq!(with, std::array::from_fn(|y| now[y] + change[y]), "the plot's yields and the Farm's");

        // A forest the Farm clears takes its yields with it.
        let forest = d.t::<FeatureType>("FEATURE_FOREST");
        g.plot_set_feature_type(q, Some(forest));
        assert_eq!(cleared_feature(&g, P0, q, build_farm), Some(forest), "the Farm clears the forest");
        assert_ne!(g.map.plots[q].yields, now, "the forest changes the plot's yields");
        let cleared = PlotYields::new(&g, P0, q, build_farm, [0; YieldType::NUM]).with(&g, farm);
        assert_eq!(cleared, with, "the yields without the forest, with the Farm");

        // An owner that ignores food gets none from the Farm.
        g.plot_set_feature_type(q, None);
        g.players[P0].ignore_food = true;
        let fallow = PlotYields::new(&g, P0, q, build_farm, [0; YieldType::NUM]).with(&g, farm);
        assert_eq!(fallow[food], 0, "no food for a Fallow owner");
        assert_eq!(&fallow[1..], &with[1..], "the other yields unchanged");
    }

    /// No worker builds over a Trading Post, whatever resource lies under it: the claim would end.
    #[test]
    fn a_trading_post_is_never_built_over() {
        let (mut g, _) = game();
        let d = g.d;
        let q = g.map.plot_xy(6, 5).unwrap();
        g.plot_set_bonus_type(q, Some(d.t::<BonusType>("BONUS_CORN")));
        let farm = d.t::<BuildType>("BUILD_FARM");
        let worth = |g: &Game| build_worth(g, &View::new(g, P0), P0, q, farm);
        assert!(worth(&g) >= 60, "enough to replace another improvement");
        g.plot_set_improvement_type(q, Some(d.t::<ImprovementType>("IMPROVEMENT_TRADING_POST")));
        assert_eq!(g.map.plots[q].owner, Some(P0));
        assert_eq!(worth(&g), 0);
    }

    /// City Ruins are no improvement: an improvement worth too little to replace another is worth as
    /// much on a ruined tile as on a bare one, and a worked ruin asks for a worker like a bare tile.
    #[test]
    fn a_ruined_tile_is_built_on_as_a_bare_one() {
        let (mut g, c) = game();
        let d = g.d;
        let ruins = d.t::<ImprovementType>("IMPROVEMENT_CITY_RUINS");
        let worth = |g: &Game, q: PlotIdx, b: BuildType| build_worth(g, &View::new(g, P0), P0, q, b);
        let (cottage, farm) = (d.t::<BuildType>("BUILD_COTTAGE"), d.t::<BuildType>("BUILD_FARM"));
        let plots: Vec<PlotIdx> = (0..NUM_CITY_PLOTS).filter(|&i| i != CITY_HOME_PLOT).filter_map(|i| g.city_index_plot(c, i)).filter(|&q| g.map.plots[q].owner == Some(P0)).collect();
        let small = plots
            .iter()
            .flat_map(|&q| [(q, cottage, "IMPROVEMENT_FARM"), (q, farm, "IMPROVEMENT_COTTAGE")])
            .map(|(q, b, other)| (q, b, other, worth(&g, q, b)))
            .find(|t| (1..60).contains(&t.3));
        let (q, build, other, bare) = small.expect("an improvement of little worth");
        g.plot_set_improvement_type(q, Some(ruins));
        assert_eq!(g.map.plots[q].owner, Some(P0));
        assert_eq!(worth(&g, q, build), bare, "on the ruins");
        g.plot_set_improvement_type(q, Some(d.t::<ImprovementType>(other)));
        assert_eq!(worth(&g, q, build), 0, "a real improvement stays");
        g.plot_set_improvement_type(q, None);

        let land = prod::Land::at(&g, P0, g.city_plot(c));
        let demand = prod::unimproved_worked_plots(&g, P0, &land);
        let worked = (0..NUM_CITY_PLOTS).filter(|&i| i != CITY_HOME_PLOT && g.cities[c].working_plot[i]).find_map(|i| g.city_index_plot(c, i)).expect("a worked tile");
        g.plot_set_improvement_type(worked, Some(ruins));
        assert_eq!(prod::unimproved_worked_plots(&g, P0, &land), demand);
    }

    /// A forest's health keeps it from the axe in a city at its health cap, unless the city's
    /// owner ignores food: its sick citizens cost nothing, and a plot's food is worth nothing.
    #[test]
    fn a_forests_health_and_food_do_not_bind_a_player_that_ignores_food() {
        let (mut g, c) = game();
        let d = g.d;
        let forest = d.t::<FeatureType>("FEATURE_FOREST");
        let chop = d.t::<BuildType>("BUILD_FARM");
        assert!(d.features[forest].health_percent > 0);
        // More forests than a city keeps whatever a chop gives.
        for (x, y) in [(4, 4), (5, 4), (6, 4), (4, 6), (5, 6), (6, 6)] {
            let q = g.map.plot_xy(x, y).unwrap();
            g.plot_set_feature_type(q, Some(forest));
        }
        let q = g.map.plot_xy(6, 4).unwrap();
        let room = g.city_good_health(c) - g.city_bad_health(c, false, 0);
        g.city_change_extra_health(c, -room);
        let mut cx = ValueCx::new(&g, P0);
        assert_eq!(clearing_value(&g, P0, q, chop, forest, &mut cx), None, "at the health cap the forest stays");
        assert!(cx.food_weight(&g, c) > 0);
        g.players[P0].ignore_food = true;
        let mut cx = ValueCx::new(&g, P0);
        assert!(clearing_value(&g, P0, q, chop, forest, &mut cx).is_some());
        assert_eq!(cx.food_weight(&g, c), 0);
    }

    /// A worker clears a jungle a citizen works (it costs the plot a food), not for an owner that
    /// ignores food.
    #[test]
    fn a_worker_clears_a_worked_jungle() {
        let clears = |ignore_food: bool| {
            let (mut g, c) = game();
            let d = g.d;
            g.team_set_has_tech(g.players[P0].team, d.t::<TechType>("TECH_BRONZE_WORKING"), true, Some(P0), false, false);
            let q = g.map.plot_xy(6, 5).unwrap();
            g.plot_set_feature_type(q, Some(d.t::<FeatureType>("FEATURE_JUNGLE")));
            let index = g.city_plot_index(c, q).unwrap();
            g.city_set_working_plot(c, index, true);
            assert!(g.plot_is_being_worked(q));
            g.players[P0].ignore_food = ignore_food;
            g.players[P0].turn_active = true;
            let w = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WORKER"), 6, 5, Some(UnitAIType::UNITAI_WORKER), None);
            let clear = d.t::<BuildType>("BUILD_REMOVE_JUNGLE");
            assert!(g.unit_can_build(w, q, clear, false));
            let grp = g.units[w].group.unwrap();
            let mut v = crate::view::View::new(&g, P0);
            worker_with(&mut g, &mut v, grp, w, false, &|_, _, b| b == clear);
            g.groups[grp].mission_queue.first().is_some_and(|m| m.mission_type == MissionType::MISSION_BUILD && m.data1 == clear.i())
        };
        assert!(clears(false));
        assert!(!clears(true));
    }

    /// A mine on iron that its player has not revealed calls for no road; revealed, it does.
    #[test]
    fn no_road_to_a_resource_nobody_knows_of() {
        let (mut g, _) = game();
        let d = g.d;
        let team = g.players[P0].team;
        let iron = d.t::<BonusType>("BONUS_IRON");
        let q = g.map.plot_xy(5, 3).unwrap();
        g.map.plots[q].owner = Some(P0);
        g.map.plots[q].bonus_type = Some(iron);
        g.map.plots[q].improvement_type = Some(d.t::<ImprovementType>("IMPROVEMENT_MINE"));
        for known in [false, true] {
            g.team_set_has_tech(team, d.bonuses[iron].tech_reveal.unwrap(), known, Some(P0), false, false);
            assert_eq!(road_plan(&g, P0).iter().any(|&(at, value)| at == q && value == 95), known);
        }
    }

    /// A build's time counts the work already done on the plot and the worker's rate by the rules.
    #[test]
    fn a_builds_time_is_the_rules_time() {
        let (mut g, _) = game();
        let d = g.d;
        let farm = d.t::<BuildType>("BUILD_FARM");
        let (a, b) = (g.map.plot_xy(5, 4).unwrap(), g.map.plot_xy(5, 6).unwrap());
        for q in [a, b] {
            g.plot_set_bonus_type(q, Some(d.t::<BonusType>("BONUS_CORN")));
        }
        let w = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WORKER"), 5, 5, Some(UnitAIType::UNITAI_WORKER), None);
        let pick = |g: &Game, plots: &[PlotIdx]| {
            let reach: Vec<_> = plots.iter().map(|&plot| crate::reach::Reached { plot, turns: 1 }).collect();
            best_build(g, &View::new(g, P0), w, false, &reach, &[farm], &BuildBans::new(g, P0), &mut ValueCx::new(g, P0), &|_, _, _| true, &[]).expect("a farm")
        };
        let plain = pick(&g, &[a]).2;
        assert!(pick(&g, &[b]).2 <= plain, "not the better plot anyway");
        g.map.plots[b].build_progress[farm] = g.plot_get_build_time(b, farm) - 1;
        assert_eq!(pick(&g, &[a, b]).0, b, "nearly done");
        g.players[P0].worker_speed_modifier += 100;
        assert!(pick(&g, &[a]).2 > plain, "twice as fast");
    }

    /// A worker in a city does not set out for a job when its turn would end where it flees from: it takes
    /// another, and with none it stays, turn after turn.
    #[test]
    fn a_worker_does_not_set_out_to_flee() {
        for second in [false, true] {
            let (mut g, _) = game();
            let d = g.d;
            g.players[P0].turn_active = true;
            let w = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WORKER"), 5, 5, Some(UnitAIType::UNITAI_WORKER), None);
            let (far, near) = (g.map.plot_xy(11, 5).unwrap(), g.map.plot_xy(4, 5).unwrap());
            g.plot_set_route_type(far, None, true);
            for turn in 0..4 {
                let grp = g.units[w].group.unwrap();
                g.group_clear_mission_queue(grp);
                g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
                g.units[w].moves = 0;
                let mut v = View::new(&g, P0);
                v.roads = vec![(far, 200)];
                if second {
                    v.roads.push((near, 50));
                }
                let calm = turn == 3;
                for q in g.map.plot_ids() {
                    v.danger[q.idx()] = if !calm && (6..=9).contains(&g.map.xy(q).0) { 1000 } else { 0 };
                }
                worker_with(&mut g, &mut v, grp, w, false, &|g, _, b| g.d.builds[b].route.is_some() && g.d.builds[b].improvement.is_none());
                if calm {
                    assert!(v.is_claimed(far) || second, "the way is free again");
                } else if second {
                    assert!(v.is_claimed(near) && g.units[w].x <= 5, "turn {turn}");
                    break;
                } else {
                    assert_eq!((g.units[w].x, g.units[w].y), (5, 5), "turn {turn}");
                }
            }
        }
    }
}
