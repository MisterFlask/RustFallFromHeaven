//! Candidate city sites for a player (C++ `AI_updateCitySites`, bounded): plots near our
//! cities (or settlers, before the first city) scored once per turn with the ported
//! `AI_foundValue`, then picked greedily with city spacing. The result is a pure function of
//! the game state; the cache only avoids recomputing it within one `update()` call.

use std::collections::BTreeMap;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::Ai;

/// Maximum distance from an existing city at which sites are considered.
const SITE_RANGE: i32 = 7;
/// Distances from its settlers at which a player without a city looks for a site: the next one only
/// while the one before holds none.
const FIRST_CITY_RANGES: [i32; 3] = [3, SITE_RANGE, OVERSEAS_RANGE];
/// Distance from a coastal city of ours at which overseas sites are considered, at least
/// ([`overseas_range`]).
const OVERSEAS_RANGE: i32 = 14;
/// Number of sites kept.
const MAX_SITES: usize = 6;

#[derive(Clone, Default)]
pub struct SiteCache {
    /// Game turn slice (`update()` call) the sites were computed in: a cache never outlives
    /// one `update()`, so a game saved between updates and resumed with a fresh controller
    /// recomputes them from the same state and decides identically.
    pub slice: i32,
    pub sites: Vec<(PlotIdx, i32)>,
    /// [`sites_by_sea`], worked out when first asked for.
    pub by_sea: Option<Vec<(PlotIdx, i32)>>,
    /// [`lasting_sites`], worked out when first asked for.
    pub lasting: Option<Vec<(PlotIdx, i32)>>,
}

pub type SiteCaches = BTreeMap<PlayerId, SiteCache>;

pub fn sites(ai: &Ai, g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    let slice = g.turn_slice;
    if let Some(c) = ai.sites.lock().unwrap().get(&p) {
        if c.slice == slice {
            return c.sites.clone();
        }
    }
    let s = compute(g, p);
    ai.sites.lock().unwrap().insert(p, SiteCache { slice, sites: s.clone(), by_sea: None, lasting: None });
    s
}

/// The sites on the coasts of landmasses without a city of ours, whether or not one is left on ours:
/// [`sites`] holds them only while none is. For a Settler that has no way to the ones left at home:
/// it is there already, so they count from [`LASTING_VALUE`] up, as [`lasting_sites`] do.
fn sites_by_sea(ai: &Ai, g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    sites(ai, g, p); // (the cache of this slice)
    let cached = ai.sites.lock().unwrap().get(&p).and_then(|c| c.by_sea.clone());
    if let Some(s) = cached {
        return s;
    }
    let mut seen = vec![false; g.map.num_plots()];
    let mut scored = Vec::new();
    score_across_water(g, p, &mut seen, &mut scored);
    let s = spaced(g, scored, crate::ext::site_min_value(g, p, LASTING_VALUE.min(g.player_ai_min_found_value(p))));
    if let Some(c) = ai.sites.lock().unwrap().get_mut(&p) {
        c.by_sea = Some(s.clone());
    }
    s
}

/// The sites a Settler that goes by ship may have: [`sites`], and those across the water that a site
/// left at home keeps out of that list. The Settler that boards, the ship that carries it, and the
/// Settler once ashore all choose from it.
pub(crate) fn sites_by_ship(ai: &Ai, g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    let mut all = sites(ai, g, p);
    for (q, v) in sites_by_sea(ai, g, p) {
        if all.iter().all(|&(o, _)| o != q) {
            all.push((q, v));
        }
    }
    all
}

pub fn num_sites(ai: &Ai, g: &Game, p: PlayerId) -> i32 {
    sites(ai, g, p).len() as i32
}

/// Sites on landmasses where we have no city (reachable only by sea).
pub fn overseas_sites(ai: &Ai, g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    overseas(g, p, sites(ai, g, p))
}

/// [`overseas_sites`] worked out anew, for a caller without the cache.
pub(crate) fn overseas_sites_uncached(g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    overseas(g, p, compute(g, p))
}

fn overseas(g: &Game, p: PlayerId, sites: Vec<(PlotIdx, i32)>) -> Vec<(PlotIdx, i32)> {
    let home: Vec<Option<AreaId>> = g.players[p].cities.iter().map(|&c| g.map.plots[g.city_plot(c)].area).collect();
    sites.into_iter().filter(|&(q, _)| !home.contains(&g.map.plots[q].area)).collect()
}

/// Site value added per unique feature in reach, in percent of its research bonus: a feature
/// doubling research (+100%) adds a quarter to the site.
const RESEARCH_FEATURE_SHARE: i32 = 4;

/// `value` raised for each unique feature in the site's fat cross (a radius-2 city's plots) that is nobody's and
/// would multiply research on a tech we lack and can research (`ImprovementInfo::tech_research_bonus`):
/// a city there brings it inside our borders. Ad hoc weight (a rules change's AI, docs/AI.md).
fn research_feature_bonus(g: &Game, p: PlayerId, q: PlotIdx, value: i32) -> i32 {
    if value <= 0 {
        return value;
    }
    let team = g.players[p].team;
    let (x, y) = g.map.xy(q);
    let mut bonus = 0;
    for i in 0..ffh_core::utils::NUM_CITY_PLOTS_RADIUS_2 as usize {
        let Some(r) = g.plot_city(x, y, i) else { continue };
        let plot = &g.map.plots[r];
        let Some(imp) = plot.revealed_improvement_type[team] else { continue };
        let info = &g.d.improvements[imp];
        let Some(tech) = info.tech_research_bonus else { continue };
        if plot.owner.is_some() || g.team_is_has_tech(team, Some(tech)) || !g.player_can_ever_research(p, tech) {
            continue;
        }
        bonus += value * info.tech_research_percent / (100 * RESEARCH_FEATURE_SHARE);
    }
    value + bonus
}

/// The lowest value `player_ai_min_found_value` settles for before costs above income and a war plan
/// raise it.
const LASTING_VALUE: i32 = 600;

/// The sites there are whatever our costs and war plans say of them now: whether a Settler already in
/// production still has one to go to (`expansion::drop_settlers_without_a_site`), and where a finished
/// one goes when [`sites`] has none for it (`expansion::settler`). The raised value is for training
/// more Settlers; one that stands ready has nothing better to wait for.
pub(crate) fn lasting_sites(ai: &Ai, g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    sites(ai, g, p); // (the cache of this slice)
    let cached = ai.sites.lock().unwrap().get(&p).and_then(|c| c.lasting.clone());
    if let Some(s) = cached {
        return s;
    }
    let s = compute_above(g, p, LASTING_VALUE.min(g.player_ai_min_found_value(p)));
    if let Some(c) = ai.sites.lock().unwrap().get_mut(&p) {
        c.lasting = Some(s.clone());
    }
    s
}

fn compute(g: &Game, p: PlayerId) -> Vec<(PlotIdx, i32)> {
    compute_above(g, p, g.player_ai_min_found_value(p))
}

/// [`compute`] with `standard` the lowest value of a site (`ext::site_min_value`; for a player without
/// a city any site will do).
fn compute_above(g: &Game, p: PlayerId, standard: i32) -> Vec<(PlotIdx, i32)> {
    let pl = &g.players[p];
    let team = pl.team;
    // Where we look from, and the one landmass we look at (`None`: any).
    let mut centers: Vec<(i32, i32, Option<AreaId>)> = pl.cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y, None)).collect();
    let mut ranges: &[i32] = &[SITE_RANGE];
    if centers.is_empty() {
        // No city: around our settlers, on the landmass each stands on (no port, so no ship takes it
        // to another; one at sea looks at every coast), farther out while there is no site.
        ranges = &FIRST_CITY_RANGES;
        for &u in &pl.units {
            if g.d.units[g.units[u].unit_type].found {
                let at = g.unit_plot(u);
                centers.push((g.units[u].x, g.units[u].y, g.map.plots[at].area.filter(|_| !g.plot_is_water(at))));
            }
        }
    }
    let mut seen = vec![false; g.map.num_plots()];
    let mut scored: Vec<(PlotIdx, i32)> = Vec::new();
    for &range in ranges {
        seen.fill(false);
        for &(cx, cy, landmass) in &centers {
            for dx in -range..=range {
                for dy in -range..=range {
                    let Some(q) = g.plot_xy(cx, cy, dx, dy) else { continue };
                    let plot = &g.map.plots[q];
                    if seen[q.idx()] || landmass.is_some() && plot.area != landmass {
                        continue;
                    }
                    seen[q.idx()] = true;
                    if !plot.revealed[team] || plot.plot_type == PlotType::PLOT_OCEAN || plot.owner.is_some_and(|o| o != p) {
                        continue;
                    }
                    let (x, y) = g.map.xy(q);
                    let v = crate::ext::site_value(g, p, q, g.player_ai_found_value(p, x, y, -1, false, &[])); // civ-mechanics
                    let v = research_feature_bonus(g, p, q, v);
                    if v > 0 {
                        scored.push((q, v));
                    }
                }
            }
        }
        if !scored.is_empty() {
            break;
        }
    }
    let min_value = if pl.cities.is_empty() { 1 } else { crate::ext::site_min_value(g, p, standard) };
    // No site left on our landmasses: look across the water (coastal plots of other
    // landmasses within OVERSEAS_RANGE of our coastal cities), for settlers carried by ship.
    let home_areas: Vec<Option<AreaId>> = pl.cities.iter().map(|&c| g.map.plots[g.city_plot(c)].area).collect();
    let home_left = scored.iter().any(|&(q, v)| v >= min_value && home_areas.contains(&g.map.plots[q].area));
    if !home_left {
        score_across_water(g, p, &mut seen, &mut scored);
    }
    spaced(g, scored, min_value)
}

/// How far from a coastal city of ours an overseas site may lie: OVERSEAS_RANGE, or as far as our range
/// at sea (`Game::team_sea_range`) and the step ashore when that is more.
fn overseas_range(g: &Game, team: TeamId) -> i32 {
    OVERSEAS_RANGE.max(g.team_sea_range(team) + 1)
}

/// Adds to `scored` the coastal plots of landmasses without a city of ours, within [`overseas_range`] of
/// our coastal cities, that are not `seen` yet. None without a city. (The plots `seen` nearer to our
/// cities need no such test: `player_ai_found_value` gives an inland plot of a landmass without a
/// city of ours 0.)
fn score_across_water(g: &Game, p: PlayerId, seen: &mut [bool], scored: &mut Vec<(PlotIdx, i32)>) {
    let pl = &g.players[p];
    let team = pl.team;
    let home_areas: Vec<Option<AreaId>> = pl.cities.iter().map(|&c| g.map.plots[g.city_plot(c)].area).collect();
    let min_water = g.d.defines.min_water_size_for_ocean;
    let range = overseas_range(g, team);
    for &c in &pl.cities {
        if !g.city_is_coastal(c, min_water) {
            continue;
        }
        let (cx, cy) = (g.cities[c].x, g.cities[c].y);
        for dx in -range..=range {
            for dy in -range..=range {
                let Some(q) = g.plot_xy(cx, cy, dx, dy) else { continue };
                if seen[q.idx()] {
                    continue;
                }
                seen[q.idx()] = true;
                let plot = &g.map.plots[q];
                if !plot.revealed[team] || plot.owner.is_some() || home_areas.contains(&plot.area) || !g.plot_is_coastal_land(q, min_water) {
                    continue;
                }
                let (x, y) = g.map.xy(q);
                let v = crate::ext::site_value(g, p, q, g.player_ai_found_value(p, x, y, -1, false, &[])); // civ-mechanics
                let v = research_feature_bonus(g, p, q, v);
                if v > 0 {
                    scored.push((q, v));
                }
            }
        }
    }
}

/// The best of `scored` worth `min_value` or more, a city's distance apart, at most MAX_SITES.
fn spaced(g: &Game, mut scored: Vec<(PlotIdx, i32)>, min_value: i32) -> Vec<(PlotIdx, i32)> {
    // Best first; ties by plot index for determinism.
    scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let min_spacing = g.d.defines.min_city_range.max(2) + 1;
    let mut out: Vec<(PlotIdx, i32)> = Vec::new();
    for (q, v) in scored {
        if v < min_value {
            break;
        }
        let (x, y) = g.map.xy(q);
        if out.iter().any(|&(o, _)| {
            let (ox, oy) = g.map.xy(o);
            g.plot_distance(x, y, ox, oy) < min_spacing
        }) {
            continue;
        }
        out.push((q, v));
        if out.len() >= MAX_SITES {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{cities_only_where, plains_are_sites, two_landmass_game_with};

    /// A unique feature that speeds a technology raises a site while it is nobody's: one inside our
    /// borders already gives its bonus, which a second city beside it does not add to.
    #[test]
    fn a_feature_we_hold_raises_no_site() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        let (q, well) = (g.map.plot_xy(8, 5).unwrap(), g.map.plot_xy(9, 5).unwrap());
        g.plot_set_improvement_type(well, Some(d.t::<ImprovementType>("IMPROVEMENT_BRADELINES_WELL")));
        let team = g.players[p].team;
        g.map.plots[well].revealed_improvement_type[team] = g.map.plots[well].improvement_type;
        assert_eq!(research_feature_bonus(&g, p, q, 1000), 1250);
        g.plot_set_owner(well, Some(p), false, false);
        assert_eq!(research_feature_bonus(&g, p, q, 1000), 1000);
    }

    /// No inland plot across the water is a site, however near: no ship could land a Settler there.
    #[test]
    fn a_site_across_the_water_is_on_the_coast() {
        let p = PlayerId(0);
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        plains_are_sites(&mut g, p);
        g.player_init_city(p, 9, 5, true, true);
        cities_only_where(&mut g, |x, y| (12..=15).contains(&x) && (5..=6).contains(&y));
        assert!(sites(&Ai::new(), &g, p).is_empty(), "inland only");
        cities_only_where(&mut g, |x, _| (12..=15).contains(&x));
        let found = sites(&Ai::new(), &g, p);
        let min_water = g.d.defines.min_water_size_for_ocean;
        assert!(!found.is_empty() && found.iter().all(|&(q, _)| g.plot_is_coastal_land(q, min_water)), "{found:?}");
    }
}
