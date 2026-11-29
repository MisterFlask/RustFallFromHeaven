//! This game's start dens (docs/MAPGEN.md, "Start dens"): every player starts with an animal den
//! a few plots from its starting plot, held by a small pack that stays put, and worth gold to
//! whoever clears it. A rules addition, not in FFH2 (2026-11-29): it gives the starting squads
//! something to fight in the first turns.

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// The distances from the starting plot a den is placed at, tried in order: 3 or 4 (3 preferred),
/// else 5.
const DEN_RINGS: [&[i32]; 2] = [&[3, 4], &[5]];

/// A den is at least this many plots from every other player's starting plot.
const MIN_OTHER_START_DISTANCE: i32 = 3;

/// A den's walk from the start (steps over passable land of the start's area) is at most its plot
/// distance plus this.
const MAX_WALK_DETOUR: i32 = 2;

/// ... and at least this many steps (two steps is the corner of the capital's own land).
const MIN_WALK: i32 = 3;

/// How far the walk from the start is flooded: the farthest ring plus the detour.
const MAX_WALK: i32 = 7;

impl Game {
    /// Places one den near every alive non-barbarian player's starting plot, in player order
    /// (none under No Barbarians or No Lairs). Called by `set_initial_items` once the starting
    /// plots are final, before the free units.
    pub fn place_start_dens(&mut self) {
        if self.is_option(GameOptionType::GAMEOPTION_NO_BARBARIANS) || self.is_option(GameOptionType::GAMEOPTION_NO_LAIRS) {
            return;
        }
        let d = self.d;
        let lion_den = d.t::<ImprovementType>("IMPROVEMENT_LION_DEN");
        let bear_den = d.t::<ImprovementType>("IMPROVEMENT_BEAR_DEN");
        let tundra = d.t::<TerrainType>("TERRAIN_TUNDRA");
        let snow = d.t::<TerrainType>("TERRAIN_SNOW");
        let barbarian = self.barbarian_player();
        let starts: Vec<(PlayerId, PlotIdx)> = self
            .player_ids()
            .filter(|&p| p != barbarian && self.players[p].alive)
            .filter_map(|p| Some((p, self.player_get_starting_plot(p)?)))
            .collect();
        let mut dens: Vec<PlotIdx> = Vec::new();
        for &(p, start) in &starts {
            let walk = self.start_den_walks(start);
            let Some(den) = self.start_den_site(p, start, &starts, &dens, &walk) else { continue };
            dens.push(den);
            let terrain = self.map.plots[den].terrain_type;
            let improvement = if terrain == Some(tundra) || terrain == Some(snow) { bear_den } else { lion_den };
            self.plot_set_improvement_type(den, Some(improvement));
            let team = self.players[p].team;
            self.plot_set_revealed(den, team, true, false, None, true);
            let guards = self.player_get_handicap_type(p).map_or(0, |h| d.handicaps[h].start_den_guards).max(0) as usize;
            for &unit in d.improvements[improvement].den_guards.iter().take(guards) {
                self.plot_spawn_lair_unit_ai(den, unit, UnitAIType::UNITAI_CITY_DEFENSE);
            }
        }
        self.player_army_sync(barbarian);
    }

    /// The walk from `start` to every plot within `MAX_WALK` steps (8 directions) over passable
    /// land plots of its area (no water, peak or impassable plot; units, borders and improvements
    /// ignored), by plot index; -1: farther or unreachable.
    fn start_den_walks(&self, start: PlotIdx) -> Vec<i32> {
        let mut walk = vec![-1; self.map.num_plots()];
        let area = self.map.plots[start].area;
        walk[start.idx()] = 0;
        let mut frontier = vec![start];
        for step in 1..=MAX_WALK {
            let mut next = Vec::new();
            for &q in &frontier {
                let (x, y) = self.map.xy(q);
                for dir in 0..DirectionType::NUM {
                    let Some(n) = self.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
                    if walk[n.idx()] >= 0 || self.map.plots[n].area != area || self.plot_is_water(n) || self.plot_is_impassable(n) {
                        continue;
                    }
                    walk[n.idx()] = step;
                    next.push(n);
                }
            }
            frontier = next;
        }
        walk
    }

    /// The plot of `p`'s start den (`None`: no plot qualifies): the candidates of the first ring
    /// of `DEN_RINGS` that has any, the best of them by walk from the start, then distance, then
    /// ground; one RNG draw among the equal best.
    fn start_den_site(&mut self, p: PlayerId, start: PlotIdx, starts: &[(PlayerId, PlotIdx)], dens: &[PlotIdx], walk: &[i32]) -> Option<PlotIdx> {
        let area = self.map.plots[start].area?;
        let (sx, sy) = self.map.xy(start);
        for ring in DEN_RINGS {
            // (rank, plot): rank = walk first, then distance, then flat without feature, flat, hills.
            let mut candidates: Vec<(i32, PlotIdx)> = Vec::new();
            for q in self.map.plot_ids() {
                let (x, y) = self.map.xy(q);
                let dist = self.plot_distance(sx, sy, x, y);
                if !ring.contains(&dist) || !self.start_den_plot_ok(q, area) {
                    continue;
                }
                let steps = walk[q.idx()];
                if steps < MIN_WALK || steps > dist + MAX_WALK_DETOUR {
                    continue;
                }
                let others_ok = starts.iter().filter(|&&(o, _)| o != p).all(|&(_, os)| {
                    let (ox, oy) = self.map.xy(os);
                    let od = self.plot_distance(ox, oy, x, y);
                    od >= MIN_OTHER_START_DISTANCE && od >= dist
                });
                let apart = dens.iter().all(|&den| {
                    let (dx, dy) = self.map.xy(den);
                    self.step_distance(dx, dy, x, y) > 1
                });
                if !others_ok || !apart {
                    continue;
                }
                let ground = if self.plot_is_hills(q) {
                    2
                } else if self.map.plots[q].feature_type.is_some() {
                    1
                } else {
                    0
                };
                candidates.push((steps * 100 + dist * 10 + ground, q));
            }
            let Some(best) = candidates.iter().map(|c| c.0).min() else { continue };
            let best: Vec<PlotIdx> = candidates.into_iter().filter(|c| c.0 == best).map(|c| c.1).collect();
            let pick = self.soren_rand_num(best.len() as i32, "Start den") as usize;
            return Some(best[pick]);
        }
        None
    }

    /// Whether a den can stand on `q`: a passable land plot of `area` (flat or hills) with no
    /// improvement, resource, unit or city.
    fn start_den_plot_ok(&self, q: PlotIdx, area: AreaId) -> bool {
        let plot = &self.map.plots[q];
        plot.area == Some(area)
            && !self.plot_is_water(q)
            && (self.plot_is_flatlands(q) || self.plot_is_hills(q))
            && !self.plot_is_impassable(q)
            && plot.improvement_type.is_none()
            && plot.bonus_type.is_none()
            && plot.units.is_empty()
            && plot.plot_city.is_none()
    }
}
