//! Marches: a map planned before it is drawn (docs/MAPGEN.md, "Marches").
//!
//! The layout stage ([`layout`]) decides who is next to whom, in the units the rules use (how wide
//! a hot frontier is, how far ships range from a port, how large a named sea is), and
//! only then draws the terrain to fit. The map script (this file) carries a layout into the game:
//! plot types, terrain, rivers, features and seas as planned; each civilization on the capital of
//! the homeland planned for it; resources by the engine's own per-type placement with a veto
//! (far-shore resources on far shores, iron and mithril off the homelands), mana by plan, then
//! floors and a balance for the homelands and a strategic prize in every march; unique features
//! where they are objectives (passes, basins, far shores, the land between homelands).
//!
//! A saved game restores the script by name with no plan: every hook then falls back to the
//! engine's default (none of them runs again after the map is generated).

pub mod layout;

use std::sync::{Arc, Mutex};

use crate::game::Game;
use crate::ids::*;
use crate::mapgen::MapScript;
use crate::utils::NUM_CITY_PLOTS_RADIUS_2;
use ffh_data::*;
use layout::{Biome, Climate, Cover, Ground, HomePref, Kind, Land, Params, World, NO_REGION};

/// The plan of the map being generated: the layout's world and the civ players in the order
/// given to the layout (`Params::homes`, `World::homes`).
#[derive(Clone, Debug)]
pub struct Plan {
    pub world: World,
    pub civs: Vec<PlayerId>,
    /// Per plot: a planned city site of some region.
    site: Vec<bool>,
}

impl Plan {
    fn new(world: World, civs: Vec<PlayerId>) -> Plan {
        let mut site = vec![false; world.land.len()];
        for r in &world.regions {
            for &s in &r.sites {
                if let Some(v) = site.get_mut(s as usize) {
                    *v = true;
                }
            }
        }
        Plan { world, civs, site }
    }

    /// Whether plot `i` is a planned city site.
    pub fn is_site(&self, i: usize) -> bool {
        self.site.get(i).copied().unwrap_or(false)
    }
}

/// One homeland's resources (mana left out) by kind: food, luxury, strategic, other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BonusCounts {
    pub food: u32,
    pub luxury: u32,
    pub strategic: u32,
    pub other: u32,
}

impl BonusCounts {
    pub fn total(&self) -> u32 {
        self.food + self.luxury + self.strategic + self.other
    }
}

/// What the resource pass did to each homeland (civ order of the plan), for tools: the counts
/// after the engine's pass and the planned mana, after the floors, and after the balance.
#[derive(Clone, Debug, Default)]
pub struct BonusReport {
    pub engine: Vec<BonusCounts>,
    pub floors: Vec<BonusCounts>,
    pub balanced: Vec<BonusCounts>,
    /// The median homeland total the balance aimed at.
    pub median: u32,
    pub removed: u32,
    pub added: u32,
}

/// One change the start equalizer made on a plot of a start's fat cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartChange {
    /// A food resource added.
    Food(BonusType),
    /// A mana node retyped to another sphere (the engine types the planned nodes at random).
    Sphere(BonusType),
    /// Desert, Snow or Tundra turned to Plains.
    Plains,
    /// Plains turned to Grass.
    Grass,
    /// Forest planted.
    Forest,
    /// Flat land raised to Hills.
    Hills,
}

/// One civ's start: where the plan put its capital, where it starts, and what the equalizer did.
#[derive(Clone, Debug)]
pub struct StartEntry {
    pub player: PlayerId,
    pub planned: PlotIdx,
    pub chosen: PlotIdx,
    /// The city-site value of the start before and after the equalizer.
    pub before: i32,
    pub after: i32,
    /// Left out of the median and the floor: a sprawling civ (the Kuriotates, valued over 37
    /// plots) or a value more than 4x the lower median.
    pub other_scale: bool,
    pub changes: Vec<(PlotIdx, StartChange)>,
    pub stopped: StartStop,
}

/// Why the equalizer stopped on a start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartStop {
    /// Not run (other scale, or before `after_starting_resources`).
    #[default]
    Skipped,
    /// The value is at the floor.
    Floor,
    /// No single change raises the value.
    NoGain,
    /// 12 changes made.
    Steps,
}

/// What the start pass did (civ order of the plan), for tests and tools.
#[derive(Clone, Debug, Default)]
pub struct StartReport {
    pub civs: Vec<StartEntry>,
    /// The median start value (other-scale civs left out) and the floor it sets (80%).
    pub median: i32,
    pub floor: i32,
    /// Far-shore resources the start normalizer left on a starting landmass outside every start's
    /// fat cross (where no far shore could take them): plot, the resource, what replaced it.
    pub far_shore_replaced: Vec<(PlotIdx, BonusType, Option<BonusType>)>,
}

#[derive(Default)]
pub struct MarchesMapScript {
    plan: Mutex<Option<Arc<Plan>>>,
    /// The bonus type the engine's pass is placing (read by `can_place_bonus_at`).
    placing: Mutex<Option<BonusType>>,
    report: Mutex<Option<BonusReport>>,
    starts: Mutex<Option<StartReport>>,
}

impl MarchesMapScript {
    /// The plan of the map generated last (`None` before generation and after a load).
    pub fn plan(&self) -> Option<Arc<Plan>> {
        self.plan.lock().unwrap().clone()
    }

    /// What the start pass did (`None` before it ran and after a load).
    pub fn start_report(&self) -> Option<StartReport> {
        self.starts.lock().unwrap().clone()
    }

    /// What the resource pass did (`None` before it ran and after a load).
    pub fn bonus_report(&self) -> Option<BonusReport> {
        self.report.lock().unwrap().clone()
    }

    /// The plan, if it is for this map (same dimensions).
    fn plan_for(&self, g: &Game) -> Option<Arc<Plan>> {
        let p = self.plan.lock().unwrap().clone()?;
        (p.world.w == g.map.grid_width && p.world.h == g.map.grid_height && p.world.land.len() == g.map.num_plots()).then_some(p)
    }
}

/// World size index 0..5 of a world type (`WORLDSIZE_DUEL` .. `WORLDSIZE_HUGE`).
fn size_index(g: &Game, world: WorldSizeType) -> Option<usize> {
    Some(match g.d.type_name(world) {
        "WORLDSIZE_DUEL" => 0,
        "WORLDSIZE_TINY" => 1,
        "WORLDSIZE_SMALL" => 2,
        "WORLDSIZE_STANDARD" => 3,
        "WORLDSIZE_LARGE" => 4,
        "WORLDSIZE_HUGE" => 5,
        _ => return None,
    })
}

fn pidx(i: usize) -> PlotIdx {
    PlotIdx(i as u32)
}

/// Steps between two plots of the plan, x wrapping (the map wraps east-west): what
/// `Game::step_distance` gives on the generated map.
fn cheb(w: &World, a: usize, b: usize) -> i32 {
    let (ax, ay) = (a as i32 % w.w, a as i32 / w.w);
    let (bx, by) = (b as i32 % w.w, b as i32 / w.w);
    let dx = (ax - bx).abs();
    dx.min(w.w - dx).max((ay - by).abs())
}

/// The kind of the region of plot `i` (`None` for open ocean).
fn kind_at(w: &World, i: usize) -> Option<Kind> {
    let r = w.region[i];
    (r != NO_REGION).then(|| w.regions[r as usize].kind)
}

/// The bonus types the resource pass works with.
struct Kinds {
    raw_mana: Option<BonusType>,
    rush: Option<BonusClassType>,
    food: Vec<BonusType>,
    luxury: Vec<BonusType>,
}

impl Kinds {
    fn new(d: &GameData) -> Kinds {
        let addable = |b: BonusType| d.bonuses[b].placement_order >= 0;
        Kinds {
            raw_mana: d.ty("BONUS_MANA"),
            rush: d.ty("BONUSCLASS_RUSH"),
            food: d.bonuses.keys().filter(|&b| addable(b) && d.bonuses[b].yield_change[YieldType::YIELD_FOOD.0 as usize] > 0).collect(),
            luxury: d.bonuses.keys().filter(|&b| addable(b) && d.bonuses[b].happiness > 0 && !d.bonuses[b].far_shore).collect(),
        }
    }
    fn is_mana(&self, d: &GameData, b: BonusType) -> bool {
        Some(b) == self.raw_mana || crate::mana::is_mana(d, b)
    }
    fn is_food(&self, d: &GameData, b: BonusType) -> bool {
        d.bonuses[b].yield_change[YieldType::YIELD_FOOD.0 as usize] > 0
    }
    fn is_luxury(&self, d: &GameData, b: BonusType) -> bool {
        d.bonuses[b].happiness > 0 && !d.bonuses[b].far_shore && !self.is_mana(d, b)
    }
    fn is_strategic(&self, d: &GameData, b: BonusType) -> bool {
        self.rush.is_some() && d.bonuses[b].bonus_class_type == self.rush
    }
}

/// The resource pass's view of the plan: per-plot lookups it needs often.
struct Sites {
    /// Per plot: a planned city site.
    site: Vec<bool>,
    /// Every site with the food floor of its fat cross (2 for a capital, else 1).
    floors: Vec<(usize, u32)>,
    /// Per plot: in the fat cross of some site.
    in_cross: Vec<bool>,
}

fn fat_cross(g: &Game, i: usize) -> Vec<PlotIdx> {
    let (x, y) = g.map.xy(pidx(i));
    (0..NUM_CITY_PLOTS_RADIUS_2 as usize).filter_map(|k| g.plot_city(x, y, k)).collect()
}

impl Sites {
    fn new(g: &Game, w: &World) -> Sites {
        let n = w.land.len();
        let mut site = vec![false; n];
        let mut floors = Vec::new();
        let mut in_cross = vec![false; n];
        for r in &w.regions {
            for &s in &r.sites {
                let s = s as usize;
                if s >= n {
                    continue;
                }
                site[s] = true;
                floors.push((s, if r.capital == Some(s as u32) { 2 } else { 1 }));
                for q in fat_cross(g, s) {
                    in_cross[q.idx()] = true;
                }
            }
        }
        Sites { site, floors, in_cross }
    }
}

impl MarchesMapScript {
    /// The resource pass (module comment; `add_bonuses`).
    fn place_bonuses(&self, g: &mut Game, plan: &Plan) {
        let d = g.d;
        let w = &plan.world;
        let k = Kinds::new(d);
        // 1. The engine's pass, with the veto of `can_place_bonus_at`.
        for order in 0..d.bonuses.len() as i32 {
            for b in d.bonuses.keys() {
                if d.bonuses[b].placement_order != order || Some(b) == k.raw_mana {
                    continue;
                }
                *self.placing.lock().unwrap() = Some(b);
                if d.bonuses[b].one_area {
                    g.mapgen_add_unique_bonus_type(b);
                } else {
                    g.mapgen_add_non_unique_bonus_type(b);
                }
            }
        }
        *self.placing.lock().unwrap() = None;
        let sites = Sites::new(g, w);
        // 2. Mana by plan.
        if let Some(mana) = k.raw_mana {
            place_mana(g, w, &sites, mana);
        }
        let mut report = BonusReport { engine: home_counts(g, w, &k), ..Default::default() };
        // 3. Floors for the homelands.
        let mut added = 0;
        for &(s, need) in &sites.floors {
            while food_in_cross(g, &k, s) < need {
                let cands: Vec<PlotIdx> = fat_cross(g, s).into_iter().filter(|&q| free_plot(g, &sites, q)).collect();
                if !add_fewest(g, &k.food, &cands, "Marches site food") {
                    break;
                }
                added += 1;
            }
        }
        let copper = d.ty::<BonusType>("BONUS_COPPER");
        let horse = d.ty::<BonusType>("BONUS_HORSE");
        for &r in &w.homes {
            let region = region_plots(w, r);
            let has = |g: &Game, b: Option<BonusType>| b.is_some() && region.iter().any(|&q| g.map.plots[q].bonus_type == b);
            if !has(g, copper) && !has(g, horse) {
                let cap = w.regions[r as usize].capital.map(|c| c as usize);
                let cands: Vec<PlotIdx> = region.iter().copied().filter(|&q| free_plot(g, &sites, q) && cap.map_or(true, |c| cheb(w, q.idx(), c) >= 2)).collect();
                for b in [copper, horse].into_iter().flatten() {
                    if add_fewest(g, &[b], &cands, "Marches home strategic") {
                        added += 1;
                        break;
                    }
                }
            }
            if !region.iter().any(|&q| g.map.plots[q].bonus_type.is_some_and(|b| k.is_luxury(d, b))) {
                let cands: Vec<PlotIdx> = region.iter().copied().filter(|&q| free_plot(g, &sites, q)).collect();
                if add_fewest(g, &k.luxury, &cands, "Marches home luxury") {
                    added += 1;
                }
            }
        }
        report.floors = home_counts(g, w, &k);
        // 3b. Balance.
        let mut totals: Vec<u32> = report.floors.iter().map(|c| c.total()).collect();
        totals.sort();
        let median = totals.get(totals.len() / 2).copied().unwrap_or(0);
        report.median = median;
        let mut removed = 0;
        for &r in &w.homes {
            let region = region_plots(w, r);
            let count = |g: &Game| home_count(g, w, &k, r).total();
            if count(g) > median + 3 {
                loop {
                    if count(g) <= median + 3 {
                        break;
                    }
                    let held: Vec<PlotIdx> = region.iter().copied().filter(|&q| g.map.plots[q].bonus_type.is_some_and(|b| !k.is_mana(d, b))).collect();
                    let safe: Vec<PlotIdx> = held.into_iter().filter(|&q| removal_keeps_floors(g, w, &k, &sites, r, q)).collect();
                    let outside: Vec<PlotIdx> = safe.iter().copied().filter(|q| !sites.in_cross[q.idx()]).collect();
                    let pool = if outside.is_empty() { safe } else { outside };
                    if pool.is_empty() {
                        break;
                    }
                    let q = pool[g.map_rand_num(pool.len() as i32, "Marches balance remove") as usize];
                    g.plot_set_bonus_type(q, None);
                    removed += 1;
                }
            } else if count(g) + 2 < median {
                let home_sites: Vec<usize> = w.regions[r as usize].sites.iter().map(|&s| s as usize).collect();
                while count(g) + 2 < median {
                    let near: Vec<PlotIdx> = region
                        .iter()
                        .copied()
                        .filter(|&q| free_plot(g, &sites, q) && home_sites.iter().any(|&s| fat_cross(g, s).contains(&q)))
                        .collect();
                    if add_fewest(g, &k.food, &near, "Marches balance add") {
                        added += 1;
                        continue;
                    }
                    let rest: Vec<PlotIdx> = region.iter().copied().filter(|&q| free_plot(g, &sites, q)).collect();
                    if add_fewest(g, &k.food, &rest, "Marches balance add") {
                        added += 1;
                        continue;
                    }
                    break;
                }
            }
        }
        report.balanced = home_counts(g, w, &k);
        // 4. A prize in every march.
        let prizes: Vec<BonusType> = ["BONUS_IRON", "BONUS_MITHRIL", "BONUS_REAGENTS"].iter().filter_map(|n| d.ty::<BonusType>(n)).collect();
        for (r, reg) in w.regions.iter().enumerate() {
            if reg.kind != Kind::March || reg.sites.is_empty() {
                continue;
            }
            let region = region_plots(w, r as u16);
            if region.iter().any(|&q| g.map.plots[q].bonus_type.is_some_and(|b| k.is_strategic(d, b))) {
                continue;
            }
            let site = reg.sites[0] as usize;
            let cross = fat_cross(g, site);
            let near: Vec<PlotIdx> = region.iter().copied().filter(|&q| free_plot(g, &sites, q) && cross.contains(&q)).collect();
            if add_fewest(g, &prizes, &near, "Marches march prize") {
                added += 1;
                continue;
            }
            let rest: Vec<PlotIdx> = region.iter().copied().filter(|&q| free_plot(g, &sites, q)).collect();
            if add_fewest(g, &prizes, &rest, "Marches march prize") {
                added += 1;
            }
        }
        report.removed = removed;
        report.added = added;
        *self.report.lock().unwrap() = Some(report);
    }
}

/// The plots of region `r`, in index order.
fn region_plots(w: &World, r: u16) -> Vec<PlotIdx> {
    (0..w.region.len()).filter(|&i| w.region[i] == r).map(pidx).collect()
}

/// A plot a resource may be added on: no bonus, no improvement, not a planned site.
fn free_plot(g: &Game, sites: &Sites, q: PlotIdx) -> bool {
    !sites.site[q.idx()] && g.map.plots[q].bonus_type.is_none() && g.map.plots[q].improvement_type.is_none()
}

fn food_in_cross(g: &Game, k: &Kinds, s: usize) -> u32 {
    fat_cross(g, s).into_iter().filter(|&q| g.map.plots[q].bonus_type.is_some_and(|b| k.is_food(g.d, b))).count() as u32
}

/// Adds, among `types`, the one with the fewest copies on the map (ties: data order) that some
/// plot of `cands` can hold, on one of those plots by the map RNG. False when none fits.
fn add_fewest(g: &mut Game, types: &[BonusType], cands: &[PlotIdx], log: &str) -> bool {
    let mut best: Option<(i32, BonusType, Vec<PlotIdx>)> = None;
    for &b in types {
        let fits: Vec<PlotIdx> = cands.iter().copied().filter(|&q| g.plot_can_have_bonus(q, Some(b), true)).collect();
        if fits.is_empty() {
            continue;
        }
        let n = g.map.num_bonus[b];
        if best.as_ref().map_or(true, |(m, _, _)| n < *m) {
            best = Some((n, b, fits));
        }
    }
    let Some((_, b, fits)) = best else { return false };
    let q = fits[g.map_rand_num(fits.len() as i32, log) as usize];
    g.plot_set_bonus_type(q, Some(b));
    true
}

fn home_count(g: &Game, w: &World, k: &Kinds, r: u16) -> BonusCounts {
    let d = g.d;
    let mut c = BonusCounts::default();
    for i in 0..w.region.len() {
        if w.region[i] != r {
            continue;
        }
        let Some(b) = g.map.plots[pidx(i)].bonus_type else { continue };
        if k.is_mana(d, b) {
            continue;
        }
        if k.is_food(d, b) {
            c.food += 1;
        } else if k.is_luxury(d, b) {
            c.luxury += 1;
        } else if k.is_strategic(d, b) {
            c.strategic += 1;
        } else {
            c.other += 1;
        }
    }
    c
}

fn home_counts(g: &Game, w: &World, k: &Kinds) -> Vec<BonusCounts> {
    w.homes.iter().map(|&r| home_count(g, w, k, r)).collect()
}

/// Whether taking the bonus off `q` (in homeland `r`) keeps the homeland floors: copper or
/// horse, a luxury, and every site's fat-cross food floor.
fn removal_keeps_floors(g: &Game, w: &World, k: &Kinds, sites: &Sites, r: u16, q: PlotIdx) -> bool {
    let d = g.d;
    let Some(b) = g.map.plots[q].bonus_type else { return true };
    let others = |pred: &dyn Fn(BonusType) -> bool| (0..w.region.len()).any(|i| w.region[i] == r && pidx(i) != q && g.map.plots[pidx(i)].bonus_type.is_some_and(|o| pred(o)));
    let name = |o: BonusType| d.type_name(o);
    if matches!(name(b), "BONUS_COPPER" | "BONUS_HORSE") && !others(&|o| matches!(name(o), "BONUS_COPPER" | "BONUS_HORSE")) {
        return false;
    }
    if k.is_luxury(d, b) && !others(&|o| k.is_luxury(d, o)) {
        return false;
    }
    if k.is_food(d, b) {
        for &(s, need) in &sites.floors {
            if fat_cross(g, s).contains(&q) && food_in_cross(g, k, s) <= need {
                return false;
            }
        }
    }
    true
}

/// Step 2: raw mana by plan (module comment).
fn place_mana(g: &mut Game, w: &World, sites: &Sites, mana: BonusType) {
    let n = w.land.len();
    let ok = |g: &Game, i: usize| {
        let q = pidx(i);
        w.land[i].habitable() && !g.plot_is_water(q) && !g.plot_is_peak(q) && free_plot(g, sites, q) && g.plot_can_have_bonus(q, Some(mana), true)
    };
    for (r, reg) in w.regions.iter().enumerate() {
        let r = r as u16;
        let mut cands: Vec<usize> = Vec::new();
        let mut count = 0;
        match reg.kind {
            Kind::Homeland => {
                if let Some(cap) = reg.capital {
                    cands = (0..n).filter(|&i| w.region[i] == r && (2..=4).contains(&cheb(w, i, cap as usize)) && ok(g, i)).collect();
                    count = 1;
                }
            }
            Kind::March => {
                if let Some(&s) = reg.sites.first() {
                    cands = (0..n).filter(|&i| w.region[i] == r && i != s as usize && cheb(w, i, s as usize) <= 2 && ok(g, i)).collect();
                    count = 1;
                }
            }
            Kind::Wilds => {
                count = reg.habitable / 35;
                if count == 0 && reg.habitable >= 14 {
                    count = 1;
                }
            }
            _ => {}
        }
        for _ in 0..count {
            if reg.kind == Kind::Wilds {
                // Wilds nodes are spread: none within 2 of another mana.
                cands = (0..n)
                    .filter(|&i| w.region[i] == r && ok(g, i))
                    .filter(|&i| !(0..n).any(|j| g.map.plots[pidx(j)].bonus_type == Some(mana) && cheb(w, i, j) <= 2))
                    .collect();
            }
            cands.retain(|&i| ok(g, i));
            if cands.is_empty() {
                break;
            }
            let i = cands[g.map_rand_num(cands.len() as i32, "Marches mana") as usize];
            g.plot_set_bonus_type(pidx(i), Some(mana));
        }
    }
}

/// The city-site value of plot `q` for `p`: `player_ai_found_value` as the AI judges a place to
/// settle (`starting_loc` false: no start-distance terms; resources count as `p`'s team sees
/// them).
fn site_value(g: &Game, p: PlayerId, q: PlotIdx) -> i32 {
    let (x, y) = g.map.xy(q);
    g.player_ai_found_value(p, x, y, -1, false, &[])
}

/// The city-site value of `p`'s start (0 without one).
fn start_value(g: &Game, p: PlayerId) -> i32 {
    g.player_get_starting_plot(p).map_or(0, |s| site_value(g, p, s))
}

/// The best start for civ `p` (homeland `r`) near the planned capital `cap`: the capital and the
/// habitable homeland plots within 2 steps of it that keep what the plan gave it (a river, the
/// coast; the coast always for a civ that wants it, when one is there) and that `p` can found
/// on, by the city-site value (ties: nearer the capital, then the lower index). `current` when
/// none qualifies.
fn best_start(g: &Game, w: &World, p: PlayerId, r: u16, cap: usize, current: PlotIdx) -> PlotIdx {
    let d = g.d;
    let ocean = d.defines.min_water_size_for_ocean;
    let capq = pidx(cap);
    let river = g.plot_is_river(capq);
    let coastal = |q: PlotIdx| g.plot_is_coastal_land(q, ocean);
    let coast = coastal(capq);
    let taken: Vec<PlotIdx> = g.civ_player_ids().filter(|&o| o != p).filter_map(|o| g.player_get_starting_plot(o)).collect();
    let mut cands: Vec<PlotIdx> = (0..w.region.len())
        .filter(|&i| w.region[i] == r && cheb(w, i, cap) <= 2)
        .map(pidx)
        .filter(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q) && !taken.contains(&q))
        .filter(|&q| q == capq || ((!river || g.plot_is_river(q)) && (!coast || coastal(q))))
        .filter(|&q| {
            let (x, y) = g.map.xy(q);
            g.player_can_found(p, x, y, false)
        })
        .collect();
    if g.player_get_civilization_type(p).is_some_and(|c| d.civilizations[c].home_coast) {
        let on_coast: Vec<PlotIdx> = cands.iter().copied().filter(|&q| coastal(q)).collect();
        if !on_coast.is_empty() {
            cands = on_coast;
        }
    }
    cands
        .into_iter()
        .max_by_key(|&q| (site_value(g, p, q), -cheb(w, q.idx(), cap), -(q.idx() as i32)))
        .unwrap_or(current)
}

/// A chosen start is cleared: any improvement on it, and lairs and huts within 3 steps (the lair
/// pass, `mapgen_add_improvements`, does not consult `can_place_goody_at`, and the starts are not
/// known when it runs). Unique features are left.
fn clear_around_start(g: &mut Game, s: PlotIdx) {
    if g.map.plots[s].improvement_type.is_some() {
        g.plot_set_improvement_type(s, None);
    }
    let (x, y) = g.map.xy(s);
    for dy in -3..=3 {
        for dx in -3..=3 {
            let Some(q) = g.map.plot_xy(x + dx, y + dy) else { continue };
            if q != s && g.map.plots[q].improvement_type.is_some_and(|i| !g.d.improvements[i].unique) {
                g.plot_set_improvement_type(q, None);
            }
        }
    }
}

fn median(v: &[i32]) -> i32 {
    let mut v = v.to_vec();
    v.sort();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

/// The engine's start normalizer (`normalize_add_extras`) adds resources up to 3 steps from a start,
/// far-shore ones included, and its second pass does not ask `can_place_bonus_at`; the far-shore
/// pass then keeps those in a start's fat cross and moves the rest to a far shore, but leaves
/// them where no far-shore plot can take them. Those are replaced by the luxury with the fewest
/// copies the plot can hold (of the types the normalizer uses, not far-shore), else removed.
fn replace_stray_far_shore(g: &mut Game, report: &mut StartReport) {
    let d = g.d;
    let starts: Vec<PlotIdx> = g.civ_player_ids().filter_map(|p| g.player_get_starting_plot(p)).collect();
    let crosses: Vec<PlotIdx> = starts.iter().flat_map(|&s| fat_cross(g, s.idx())).collect();
    for q in g.map.plot_ids() {
        let Some(b) = g.map.plots[q].bonus_type else { continue };
        if !d.bonuses[b].far_shore || g.plot_is_water(q) || crosses.contains(&q) {
            continue;
        }
        if !g.map.plots[q].area.is_some_and(|a| g.map.areas[a].num_starting_plots > 0) {
            continue;
        }
        g.plot_set_bonus_type(q, None);
        let with = d
            .bonuses
            .keys()
            .filter(|&o| {
                let i = &d.bonuses[o];
                i.normalize && !i.far_shore && i.happiness > 0 && i.placement_order >= 0 && g.plot_can_have_bonus(q, Some(o), true)
            })
            .min_by_key(|&o| (g.map.num_bonus[o], o.idx()));
        if let Some(o) = with {
            g.plot_set_bonus_type(q, Some(o));
        }
        report.far_shore_replaced.push((q, b, with));
    }
}

/// The standard mana spheres (`mana::mana_nodes`), in their order.
fn mana_spheres(d: &GameData) -> Vec<BonusType> {
    crate::mana::mana_nodes(d).into_iter().map(|(b, _)| b).collect()
}

/// What undoes a [`StartChange`].
enum Undo {
    Bonus,
    Restore(BonusType),
    Terrain(TerrainType),
    Feature,
    Flat,
}

fn apply_change(g: &mut Game, q: PlotIdx, c: StartChange) -> Undo {
    let d = g.d;
    match c {
        StartChange::Food(b) => {
            g.plot_set_bonus_type(q, Some(b));
            Undo::Bonus
        }
        StartChange::Sphere(b) => {
            let old = g.map.plots[q].bonus_type.expect("a mana node");
            g.plot_set_bonus_type(q, Some(b));
            Undo::Restore(old)
        }
        StartChange::Plains => {
            let old = g.map.plots[q].terrain_type.expect("land has a terrain");
            g.plot_set_terrain_type(q, d.t("TERRAIN_PLAINS"), true);
            Undo::Terrain(old)
        }
        StartChange::Grass => {
            let old = g.map.plots[q].terrain_type.expect("land has a terrain");
            g.plot_set_terrain_type(q, d.t("TERRAIN_GRASS"), true);
            Undo::Terrain(old)
        }
        StartChange::Forest => {
            g.plot_set_feature_type(q, d.ty("FEATURE_FOREST"));
            Undo::Feature
        }
        StartChange::Hills => {
            g.plot_set_plot_type(q, PlotType::PLOT_HILLS, true);
            Undo::Flat
        }
    }
}

fn undo_change(g: &mut Game, q: PlotIdx, u: Undo) {
    match u {
        Undo::Bonus => g.plot_set_bonus_type(q, None),
        Undo::Restore(b) => g.plot_set_bonus_type(q, Some(b)),
        Undo::Terrain(t) => g.plot_set_terrain_type(q, t, true),
        Undo::Feature => g.plot_set_feature_type(q, None),
        Undo::Flat => g.plot_set_plot_type(q, PlotType::PLOT_LAND, true),
    }
}

/// The single changes the equalizer may try on plot `q` of a start's fat cross (food resources
/// only of the types `team` can see: one it cannot scores nothing).
fn change_options(g: &Game, team: TeamId, q: PlotIdx, hills_left: bool) -> Vec<StartChange> {
    let d = g.d;
    let pl = &g.map.plots[q];
    let mut out = Vec::new();
    if !g.plot_is_peak(q) && pl.bonus_type.is_none() && pl.improvement_type.is_none() {
        let food = d
            .bonuses
            .keys()
            .filter(|&b| {
                let i = &d.bonuses[b];
                i.placement_order >= 0 && i.yield_change[YieldType::YIELD_FOOD.0 as usize] > 0 && !i.far_shore
                    && g.team_is_has_tech(team, i.tech_reveal)
                    && g.plot_can_have_bonus(q, Some(b), true)
            })
            .min_by_key(|&b| (g.map.num_bonus[b], b.idx()));
        if let Some(b) = food {
            out.push(StartChange::Food(b));
        }
    }
    // A mana node may change sphere (fewest copies first, so a tie keeps the variety).
    let spheres = mana_spheres(d);
    if let Some(cur) = pl.bonus_type.filter(|b| spheres.contains(b)) {
        let mut others: Vec<BonusType> = spheres.into_iter().filter(|&b| b != cur).collect();
        others.sort_by_key(|&b| (g.map.num_bonus[b], b.idx()));
        out.extend(others.into_iter().map(StartChange::Sphere));
    }
    if g.plot_is_water(q) || g.plot_is_peak(q) {
        return out;
    }
    let tname = pl.terrain_type.map(|t| d.type_name(t)).unwrap_or("");
    let fname = pl.feature_type.map(|f| d.type_name(f)).unwrap_or("");
    let plains = d.t::<TerrainType>("TERRAIN_PLAINS");
    let barren = match tname {
        "TERRAIN_DESERT" => !matches!(fname, "FEATURE_FLOOD_PLAINS" | "FEATURE_OASIS"),
        "TERRAIN_SNOW" | "TERRAIN_TUNDRA" => true,
        _ => false,
    };
    // A resource, or a feature that would not stay on Plains, rules the change out.
    if barren && pl.bonus_type.is_none() && pl.feature_type.map_or(true, |f| d.features[f].terrain[plains]) {
        out.push(StartChange::Plains);
    }
    // Plains to Grass, flat or hills: a resource, or a feature that would not stay on Grass,
    // rules it out.
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    if tname == "TERRAIN_PLAINS" && pl.bonus_type.is_none() && pl.feature_type.map_or(true, |f| d.features[f].terrain[grass]) {
        out.push(StartChange::Grass);
    }
    let flat = pl.plot_type == PlotType::PLOT_LAND;
    if flat && pl.feature_type.is_none() && pl.bonus_type.is_none() && matches!(tname, "TERRAIN_GRASS" | "TERRAIN_PLAINS" | "TERRAIN_TUNDRA") {
        if let Some(forest) = d.ty::<FeatureType>("FEATURE_FOREST") {
            if g.plot_can_have_feature(q, Some(forest)) {
                out.push(StartChange::Forest);
            }
        }
    }
    // Hills: never under a flood plain or another flatlands feature (it would not stay).
    if hills_left && flat && pl.bonus_type.is_none() && pl.feature_type.map_or(true, |f| !d.features[f].requires_flatlands && fname != "FEATURE_FLOOD_PLAINS") {
        out.push(StartChange::Hills);
    }
    out
}

/// The start equalizer (`after_starting_resources`): the median start value `m` (sprawling
/// civs and those above 4x the lower median left out), and every other civ below 80% of `m` gets, up to 12 times, the one
/// change on its fat cross that raises its value most, until it reaches the floor.
fn equalize_starts(g: &mut Game, report: &mut StartReport) {
    for e in report.civs.iter_mut() {
        e.before = start_value(g, e.player);
    }
    // A mana node of a sphere the civ's AI values below nothing can sink a whole site value (the
    // engine types the planned nodes at random): such a node in a start's fat cross takes, among
    // the spheres that do not sink it, the one with the fewest copies on the map.
    let nodes = mana_spheres(g.d);
    for e in report.civs.iter_mut() {
        let Some(s) = g.player_get_starting_plot(e.player) else { continue };
        for q in fat_cross(g, s.idx()) {
            let Some(cur) = g.map.plots[q].bonus_type.filter(|b| nodes.contains(b)) else { continue };
            let with = start_value(g, e.player);
            g.plot_set_bonus_type(q, None);
            let without = start_value(g, e.player);
            g.plot_set_bonus_type(q, Some(cur));
            if with >= without {
                continue;
            }
            let mut fits: Vec<(i32, i32, BonusType)> = Vec::new();
            for &b in &nodes {
                g.plot_set_bonus_type(q, Some(b));
                fits.push((start_value(g, e.player), g.map.num_bonus[b] - 1, b));
            }
            let ok = fits.iter().filter(|f| f.0 >= without).min_by_key(|f| (f.1, f.2.idx())).copied();
            let pick = ok.or_else(|| fits.iter().copied().max_by_key(|f| (f.0, -(f.2.idx() as i32)))).map_or(cur, |f| f.2);
            g.plot_set_bonus_type(q, Some(pick));
            if pick != cur {
                e.changes.push((q, StartChange::Sphere(pick)));
            }
        }
    }
    let all: Vec<i32> = report.civs.iter().map(|e| start_value(g, e.player)).collect();
    // The lower median: with two civs the upper one would be the outlier itself.
    let m0 = {
        let mut v = all.clone();
        v.sort();
        v.get(v.len().saturating_sub(1) / 2).copied().unwrap_or(0)
    };
    for (e, &v) in report.civs.iter_mut().zip(&all) {
        // A sprawling civ (the Kuriotates) is valued over 37 plots, not 21.
        e.other_scale = g.players[e.player].sprawling || (m0 > 0 && v > m0.saturating_mul(4));
    }
    let usual: Vec<i32> = report.civs.iter().zip(&all).filter(|(e, _)| !e.other_scale).map(|(_, &v)| v).collect();
    report.median = median(&usual);
    report.floor = report.median * 80 / 100;
    let floor = report.floor;
    for e in report.civs.iter_mut() {
        if e.other_scale {
            continue;
        }
        let p = e.player;
        let team = g.players[p].team;
        let Some(s) = g.player_get_starting_plot(p) else { continue };
        let cross: Vec<PlotIdx> = fat_cross(g, s.idx()).into_iter().filter(|&q| q != s).collect();
        let mut value = start_value(g, p);
        let mut hills = 0;
        e.stopped = StartStop::Steps;
        for _ in 0..12 {
            if value >= floor {
                e.stopped = StartStop::Floor;
                break;
            }
            let mut best: Option<(i32, PlotIdx, StartChange)> = None;
            for &q in &cross {
                for c in change_options(g, team, q, hills < 3) {
                    let undo = apply_change(g, q, c);
                    let v = start_value(g, p);
                    undo_change(g, q, undo);
                    if v > value && best.map_or(true, |(b, _, _)| v > b) {
                        best = Some((v, q, c));
                    }
                }
            }
            let Some((v, q, c)) = best else {
                e.stopped = StartStop::NoGain;
                break;
            };
            apply_change(g, q, c);
            if c == StartChange::Hills {
                hills += 1;
            }
            e.changes.push((q, c));
            value = v;
        }
        // Reaching the floor on the 12th change counts as the floor.
        if e.stopped == StartStop::Steps && value >= floor {
            e.stopped = StartStop::Floor;
        }
    }
    // A change on one start's fat cross can move a neighbour's value: read them all again.
    for e in report.civs.iter_mut() {
        e.after = start_value(g, e.player);
    }
}

impl MapScript for MarchesMapScript {
    fn name(&self) -> &str {
        "Marches"
    }

    /// The ocean wraps east-west; no land crosses the seam (docs/MAPGEN.md, "The ocean wraps
    /// east-west").
    fn get_wrap_x(&self, _: &Game) -> Option<bool> {
        Some(true)
    }

    fn get_wrap_y(&self, _: &Game) -> Option<bool> {
        Some(false)
    }

    fn get_grid_size(&self, g: &Game, world: WorldSizeType) -> Option<(i32, i32)> {
        let (w, h) = layout::dims(size_index(g, world)?);
        Some((w / 4, h / 4))
    }

    fn get_top_latitude(&self, _: &Game) -> Option<i32> {
        Some(85)
    }

    fn get_bottom_latitude(&self, _: &Game) -> Option<i32> {
        Some(5)
    }

    fn generate_plot_types(&self, g: &mut Game) -> Option<Vec<PlotType>> {
        let d = g.d;
        let civs: Vec<PlayerId> = g.civ_player_ids().filter(|&p| g.players[p].alive).collect();
        let mut homes: Vec<HomePref> = civs
            .iter()
            .map(|&p| match g.player_get_civilization_type(p) {
                Some(c) => HomePref { biome: Biome::from_name(&d.civilizations[c].home_biome), coast: d.civilizations[c].home_coast },
                None => HomePref::default(),
            })
            .collect();
        if homes.is_empty() {
            homes.push(HomePref::default());
        }
        let mut p = Params::new(g.map.grid_width, g.map.grid_height, homes);
        p.sea_level = match d.type_name(g.setup.sea_level) {
            "SEALEVEL_LOW" => -1,
            "SEALEVEL_HIGH" => 1,
            _ => 0,
        };
        p.climate = match d.type_name(g.setup.climate) {
            "CLIMATE_TROPICAL" => Climate::Tropical,
            "CLIMATE_ARID" => Climate::Arid,
            "CLIMATE_ROCKY" => Climate::Rocky,
            "CLIMATE_COLD" => Climate::Cold,
            _ => Climate::Temperate,
        };
        let df = &d.defines;
        let mut changes: Vec<i32> = d.techs.iter().map(|t| t.sea_range_change).filter(|&c| c > 0).collect();
        changes.sort();
        let mut range = df.sea_range;
        p.sea_ranges = vec![range];
        for c in changes {
            range += c;
            p.sea_ranges.push(range);
        }
        p.sea_target = df.sea_target_plots;
        p.sea_min = df.sea_min_plots;
        p.far_shore_min = df.far_shore_min_plots;
        p.ocean_min = df.min_water_size_for_ocean;
        let world = layout::generate(&p, &mut g.map_rand);
        let plots = world
            .land
            .iter()
            .map(|l| match l {
                Land::Ocean => PlotType::PLOT_OCEAN,
                Land::Flat => PlotType::PLOT_LAND,
                Land::Hills => PlotType::PLOT_HILLS,
                Land::Peak => PlotType::PLOT_PEAK,
            })
            .collect();
        *self.plan.lock().unwrap() = Some(Arc::new(Plan::new(world, civs)));
        *self.report.lock().unwrap() = None;
        *self.starts.lock().unwrap() = None;
        Some(plots)
    }

    fn generate_terrain_types(&self, g: &mut Game) -> Option<Vec<TerrainType>> {
        let plan = self.plan_for(g)?;
        let w = &plan.world;
        let d = g.d;
        let t = |n: &str| d.t::<TerrainType>(n);
        let (grass, plains, desert, tundra, snow, marsh) =
            (t("TERRAIN_GRASS"), t("TERRAIN_PLAINS"), t("TERRAIN_DESERT"), t("TERRAIN_TUNDRA"), t("TERRAIN_SNOW"), t("TERRAIN_MARSH"));
        Some(
            (0..w.land.len())
                .map(|i| {
                    if w.land[i].is_water() {
                        return g.map.plots[pidx(i)].terrain_type.unwrap_or_else(|| t("TERRAIN_OCEAN"));
                    }
                    match w.ground[i] {
                        Ground::Grass => grass,
                        Ground::Plains => plains,
                        Ground::Desert => desert,
                        Ground::Tundra => tundra,
                        Ground::Snow => snow,
                        Ground::Marsh => marsh,
                    }
                })
                .collect(),
        )
    }

    fn add_rivers(&self, g: &mut Game) -> bool {
        let Some(plan) = self.plan_for(g) else { return false };
        let w = &plan.world;
        for i in 0..w.land.len() {
            let p = pidx(i);
            match w.river_east[i] {
                1 => g.plot_set_w_of_river(p, true, Some(CardinalDirectionType::CARDINALDIRECTION_NORTH)),
                2 => g.plot_set_w_of_river(p, true, Some(CardinalDirectionType::CARDINALDIRECTION_SOUTH)),
                _ => {}
            }
            match w.river_south[i] {
                1 => g.plot_set_n_of_river(p, true, Some(CardinalDirectionType::CARDINALDIRECTION_EAST)),
                2 => g.plot_set_n_of_river(p, true, Some(CardinalDirectionType::CARDINALDIRECTION_WEST)),
                _ => {}
            }
        }
        true
    }

    fn add_lakes(&self, g: &mut Game) -> bool {
        // No random lakes: they would be unplanned water bodies.
        self.plan_for(g).is_some()
    }

    fn add_features(&self, g: &mut Game) -> bool {
        let Some(plan) = self.plan_for(g) else { return false };
        let w = &plan.world;
        let d = g.d;
        let f = |n: &str| d.ty::<FeatureType>(n);
        let (forest, jungle, scrub, flood, oasis) = (f("FEATURE_FOREST"), f("FEATURE_JUNGLE"), f("FEATURE_SCRUB"), f("FEATURE_FLOOD_PLAINS"), f("FEATURE_OASIS"));
        for i in 0..w.land.len() {
            let feature = match w.cover[i] {
                Cover::None => None,
                Cover::Forest => forest,
                Cover::Jungle => jungle,
                Cover::Scrub => scrub,
                Cover::FloodPlains => flood,
                Cover::Oasis => oasis,
            };
            if let Some(ft) = feature {
                let p = pidx(i);
                if g.plot_can_have_feature(p, Some(ft)) {
                    g.plot_set_feature_type(p, Some(ft));
                }
            }
        }
        true
    }

    fn add_bonuses(&self, g: &mut Game) -> bool {
        let Some(plan) = self.plan_for(g) else { return false };
        self.place_bonuses(g, &plan);
        true
    }

    fn can_place_bonus_at(&self, g: &Game, plot: PlotIdx) -> Option<bool> {
        let b = (*self.placing.lock().unwrap())?;
        let plan = self.plan_for(g)?;
        let w = &plan.world;
        // The sites stay free: a city on a resource is one the AI would not found.
        if plan.is_site(plot.idx()) {
            return Some(false);
        }
        let kind = kind_at(w, plot.idx());
        let info = &g.d.bonuses[b];
        if info.far_shore && !matches!(kind, Some(Kind::FarShore | Kind::Islet)) {
            return Some(false);
        }
        if kind == Some(Kind::Homeland) && matches!(g.d.type_name(b), "BONUS_IRON" | "BONUS_MITHRIL") {
            return Some(false);
        }
        None
    }

    /// The planned sites are cities to be: no lair, goody hut or unique feature on one, and no
    /// lair or hut next to a capital (the engine's lairs and huts are placed before the starts).
    fn after_generation(&self, g: &mut Game) {
        let Some(plan) = self.plan_for(g) else { return };
        let w = &plan.world;
        for r in &w.regions {
            for &s in &r.sites {
                let q = PlotIdx(s);
                if g.map.plots[q].improvement_type.is_some() {
                    g.plot_set_improvement_type(q, None);
                }
            }
            let Some(cap) = r.capital else { continue };
            let (x, y) = g.map.xy(PlotIdx(cap));
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let Some(q) = g.map.plot_xy(x + dx, y + dy) else { continue };
                    if g.map.plots[q].improvement_type.is_some_and(|i| !g.d.improvements[i].unique) {
                        g.plot_set_improvement_type(q, None);
                    }
                }
            }
        }
    }

    /// No goody hut on a planned site or within 3 steps of a planned capital. (The lair pass
    /// does not ask: `clear_around_start` clears lairs around the chosen starts.)
    fn can_place_goody_at(&self, g: &Game, plot: PlotIdx) -> Option<bool> {
        let plan = self.plan_for(g)?;
        let w = &plan.world;
        let i = plot.idx();
        if plan.is_site(i) || w.regions.iter().filter_map(|r| r.capital).any(|c| cheb(w, i, c as usize) <= 3) {
            return Some(false);
        }
        None
    }

    fn is_bonus_ignore_latitude(&self, _: &Game) -> Option<bool> {
        Some(true)
    }

    fn generate_seas(&self, g: &mut Game) -> bool {
        let Some(plan) = self.plan_for(g) else { return false };
        let groups: Vec<(Vec<PlotIdx>, bool)> = plan.world.seas.iter().map(|s| (s.plots.iter().map(|&i| PlotIdx(i)).collect(), s.lake)).collect();
        // The Shelf, before the seas are cut (its plots are on none) and before the starts, which
        // then judge the coast as it is.
        let ice: Vec<PlotIdx> = layout::shelf(&plan.world, g.d.defines.min_water_size_for_ocean).into_iter().map(PlotIdx).collect();
        for &q in &ice {
            g.plot_set_bonus_type(q, None);
        }
        g.plot_freeze_sea_ice(&ice);
        g.map_cut_seas_named(&groups);
        true
    }

    fn assign_starting_plots(&self, g: &mut Game) -> bool {
        let Some(plan) = self.plan_for(g) else { return false };
        let w = &plan.world;
        let habitable = |g: &Game, q: PlotIdx| !g.plot_is_water(q) && !g.plot_is_peak(q);
        for (k, &p) in plan.civs.iter().enumerate() {
            if !g.players[p].alive || g.player_get_starting_plot(p).is_some() {
                continue;
            }
            let Some(&r) = w.homes.get(k) else { continue };
            let reg = &w.regions[r as usize];
            let taken: Vec<PlotIdx> = g.civ_player_ids().filter_map(|o| g.player_get_starting_plot(o)).collect();
            let free = |g: &Game, q: PlotIdx| habitable(g, q) && !taken.contains(&q);
            let mut plot = reg.capital.map(PlotIdx).filter(|&q| free(g, q));
            if plot.is_none() {
                let from = reg.capital.map(|c| c as usize).unwrap_or_else(|| w.idx(reg.seed.0, reg.seed.1));
                plot = (0..w.region.len()).filter(|&i| w.region[i] == r && free(g, pidx(i))).min_by_key(|&i| (cheb(w, i, from), i)).map(pidx);
            }
            if plot.is_some() {
                g.player_set_starting_plot(p, plot, true);
            }
        }
        // A player the plan has no homeland for (none in a generated game): the engine's search.
        for p in g.civ_player_ids().collect::<Vec<_>>() {
            if g.players[p].alive && g.player_get_starting_plot(p).is_none() {
                let plot = g.player_find_starting_plot(p, false);
                g.player_set_starting_plot(p, plot, true);
            }
        }
        // The start is the best city site near the planned capital that keeps its river and coast
        // (`best_start`).
        let mut report = StartReport::default();
        for (k, &p) in plan.civs.iter().enumerate() {
            let Some(&r) = w.homes.get(k) else { continue };
            let Some(planned) = g.player_get_starting_plot(p) else { continue };
            let cap = w.regions[r as usize].capital.map(|c| c as usize).unwrap_or(planned.idx());
            let chosen = best_start(g, w, p, r, cap, planned);
            if chosen != planned {
                g.player_set_starting_plot(p, Some(chosen), true);
            }
            clear_around_start(g, chosen);
            report.civs.push(StartEntry { player: p, planned: PlotIdx(cap as u32), chosen, before: 0, after: 0, other_scale: false, changes: Vec::new(), stopped: StartStop::Skipped });
        }
        *self.starts.lock().unwrap() = Some(report);
        true
    }

    /// Every start brought to a floor of the median start value, with the same function
    /// (`equalize_starts`).
    fn after_starting_resources(&self, g: &mut Game) {
        if self.plan_for(g).is_none() {
            return;
        }
        let Some(mut report) = self.starts.lock().unwrap().clone() else { return };
        replace_stray_far_shore(g, &mut report);
        equalize_starts(g, &mut report);
        *self.starts.lock().unwrap() = Some(report);
    }

    // Starts are matched to civilizations on purpose; peaks are ridges; a harsh homeland is
    // meant. The engine's feature, food, terrain and extras normalizers still run.
    fn normalize_starting_plot_locations(&self, _: &mut Game) -> bool {
        true
    }
    fn normalize_add_river(&self, _: &mut Game) -> bool {
        true
    }
    fn normalize_remove_peaks(&self, _: &mut Game) -> bool {
        true
    }
    fn normalize_add_lakes(&self, _: &mut Game) -> bool {
        true
    }
    fn normalize_remove_bad_terrain(&self, _: &mut Game) -> bool {
        true
    }

    fn unique_improvement_plots(&self, g: &Game, improvement: ImprovementType) -> Option<Vec<PlotIdx>> {
        let plan = self.plan_for(g)?;
        let w = &plan.world;
        let n = w.land.len();
        let region_of = |i: usize| (w.region[i] != NO_REGION).then(|| &w.regions[w.region[i] as usize]);
        // Within `r` steps, x wrapping (a far shore by the seam has water on both sides of it).
        let near = |i: usize, r: i32, pred: &dyn Fn(usize) -> bool| {
            let (x, y) = (i as i32 % w.w, i as i32 / w.w);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (nx, ny) = ((x + dx).rem_euclid(w.w), y + dy);
                    if ny >= 0 && ny < w.h && pred(w.idx(nx, ny)) {
                        return true;
                    }
                }
            }
            false
        };
        let by_biome = |biomes: &[Biome]| {
            let pick = |home: bool| -> Vec<usize> {
                (0..n).filter(|&i| region_of(i).is_some_and(|r| r.kind.is_land() && (r.kind == Kind::Homeland) == home && biomes.contains(&r.biome))).collect()
            };
            let v = pick(false);
            if v.is_empty() { pick(true) } else { v }
        };
        let plots: Vec<usize> = match g.d.type_name(improvement) {
            "IMPROVEMENT_GUARDIAN" => {
                let mut pass = vec![false; n];
                for b in &w.borders {
                    for &q in &b.passes {
                        pass[q as usize] = true;
                    }
                }
                (0..n).filter(|&i| w.land[i] == Land::Peak && near(i, 1, &|j| pass[j])).collect()
            }
            "IMPROVEMENT_MAELSTROM" => (0..n)
                .filter(|&i| w.land[i].is_water() && kind_at(w, i) == Some(Kind::Basin) && !near(i, 1, &|j| !w.land[j].is_water()))
                .collect(),
            "IMPROVEMENT_AIFON_ISLE" => (0..n)
                .filter(|&i| w.land[i].is_water() && near(i, 2, &|j| !w.land[j].is_water() && matches!(kind_at(w, j), Some(Kind::FarShore | Kind::Islet))))
                .collect(),
            "IMPROVEMENT_LETUM_FRIGUS" | "IMPROVEMENT_RING_OF_CARCER" => by_biome(&[Biome::Snow, Biome::Tundra]),
            "IMPROVEMENT_MIRROR_OF_HEAVEN" => by_biome(&[Biome::Desert]),
            _ => {
                let caps: Vec<usize> = w.regions.iter().filter_map(|r| r.capital.map(|c| c as usize)).collect();
                (0..n)
                    .filter(|&i| matches!(kind_at(w, i), Some(Kind::March | Kind::Wilds | Kind::FarShore)))
                    .filter(|&i| caps.iter().all(|&c| cheb(w, i, c) > 3))
                    .collect()
            }
        };
        Some(plots.into_iter().map(pidx).collect())
    }
}
