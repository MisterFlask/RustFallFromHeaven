//! The map arrays and the plot query (design §4.4, §4.6), from the human team's side, and the
//! map tile deltas ([`MapTracker`], phase 6).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::query::{invalid, QueryErr};
use crate::view::{city_name, unit_json, Viewer};

/// `vis` values.
pub const UNREVEALED: i32 = 0;
pub const FOGGED: i32 = 1;
pub const VISIBLE: i32 = 2;

/// The `river` value of a plot: bit 0 = `n_of_river` (a river on the plot's south edge), bit 1 =
/// `w_of_river` (east edge), bits 2-4 = the north/south flow (`river_ns_direction` + 1, 0 =
/// none), bits 5-7 = the west/east flow (`river_we_direction` + 1).
pub fn river_bits(v: &Viewer, p: PlotIdx) -> i32 {
    let pl = &v.g.map.plots[p];
    let dir = |d: Option<CardinalDirectionType>| d.map_or(0, |d| d.idx() as i32 + 1);
    (pl.n_of_river as i32) | ((pl.w_of_river as i32) << 1) | (dir(pl.river_ns_direction) << 2) | (dir(pl.river_we_direction) << 5)
}

/// The plot's yields packed as `food | production << 8 | commerce << 16`, for plots the human
/// sees (a fogged plot's yield would show improvements built since it was seen).
pub fn packed_yield(v: &Viewer, p: PlotIdx) -> i32 {
    if !v.plot_visible(p) {
        return -1;
    }
    let y = &v.g.map.plots[p].yields;
    (y[0].clamp(0, 255)) | (y[1].clamp(0, 255) << 8) | (y[2].clamp(0, 255) << 16)
}

/// FNV-1a 64 over values (the `map_rev`).
fn fnv(values: impl Iterator<Item = i32>) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for v in values {
        for b in v.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

fn opt<I: Idx>(v: Option<I>) -> i32 {
    v.map_or(-1, |i| i.idx() as i32)
}

/// The arrays of the `map` reply, in this order (one value per plot each). `sea` (docs/NAVAL.md,
/// section 10: the Sea layer) is [`crate::view::sea::SeaCtx::value`]: -1 on land or without a
/// range rule, 0 on water out of the human team's range, else the steps from its nearest port.
/// `sea_id` (phase 2): the plot's named sea on revealed water (its index in the view's `seas`
/// ids), else -1. `sea_ice`: 1 on Sea Ice (the Illians' Frozen Passage), else 0. `mana_on`: 1
/// where the plot's mana counts for its owner now ([`mana_on`]: a deposit the renderers draw as
/// its sphere's shrine), else 0.
pub const LAYERS: [&str; 15] = ["vis", "plot_type", "terrain", "feature", "bonus", "improvement", "route", "owner", "river", "city", "yield", "sea", "sea_id", "sea_ice", "mana_on"];

/// The number of [`LAYERS`].
pub const NUM_LAYERS: usize = LAYERS.len();

/// One plot's values of the [`LAYERS`].
pub type Row = [i32; NUM_LAYERS];

/// The map as the human sees it, one [`Row`] per plot (index `y * w + x`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapRows {
    pub w: i32,
    pub h: i32,
    pub wrap_x: bool,
    pub wrap_y: bool,
    pub reveal: bool,
    pub rows: Vec<Row>,
}

impl MapRows {
    /// `map_rev`: the FNV hash of the arrays, layer after layer (as they go over the wire).
    pub fn map_rev(&self) -> String {
        fnv((0..LAYERS.len()).flat_map(|l| self.rows.iter().map(move |r| r[l])))
    }

    /// The full `map` reply.
    pub fn to_json(&self) -> Json {
        let mut j = crate::jobj! { "w" => self.w, "h" => self.h, "wrap_x" => self.wrap_x, "wrap_y" => self.wrap_y, "map_rev" => self.map_rev(), "full" => true, "reveal" => self.reveal };
        for (l, name) in LAYERS.iter().enumerate() {
            j.set(name, self.rows.iter().map(|r| r[l]).collect::<Vec<i32>>());
        }
        j
    }

    /// The rows of a full `map` reply (`None` when it is not one).
    pub fn from_json(j: &Json) -> Option<MapRows> {
        let int = |k: &str| j.get(k).and_then(Json::as_i64);
        let (w, h) = (int("w")? as i32, int("h")? as i32);
        let n = (w.max(0) as usize) * (h.max(0) as usize);
        let mut rows = vec![[0; NUM_LAYERS]; n];
        for (l, name) in LAYERS.iter().enumerate() {
            let a = j.get(name)?.as_arr()?;
            if a.len() != n {
                return None;
            }
            for (r, v) in rows.iter_mut().zip(a) {
                r[l] = v.as_i64()? as i32;
            }
        }
        let flag = |k: &str| j.get(k).and_then(Json::as_bool).unwrap_or(false);
        Some(MapRows { w, h, wrap_x: flag("wrap_x"), wrap_y: flag("wrap_y"), reveal: flag("reveal"), rows })
    }
}

/// The map rows from the human team's side: `vis` 0 = unrevealed (every other value is -1
/// there), 1 = fogged, 2 = visible.
pub fn rows(v: &Viewer) -> MapRows {
    let g = v.g;
    let sea = crate::view::sea::SeaCtx::new(v);
    let mut rows = Vec::with_capacity(g.map.num_plots());
    for p in g.map.plot_ids() {
        let pl = &g.map.plots[p];
        rows.push(if !v.plot_revealed(p) {
            let mut r = [-1; NUM_LAYERS];
            r[0] = UNREVEALED;
            r
        } else {
            [
                if v.plot_visible(p) { VISIBLE } else { FOGGED },
                pl.plot_type.idx() as i32,
                opt(pl.terrain_type),
                opt(pl.feature_type),
                opt(v.plot_bonus(p)),
                opt(v.plot_improvement(p)),
                opt(v.plot_route(p)),
                v.plot_owner(p).map_or(-1, |o| o.0 as i32),
                river_bits(v, p),
                pl.plot_city.filter(|&c| v.city_revealed(c)).map_or(-1, |c| c.0 as i32),
                packed_yield(v, p),
                sea.value(v, p),
                crate::view::seas::sea_id_value(g, p),
                pl.sea_ice as i32,
                mana_on(v, p) as i32,
            ]
        });
    }
    MapRows { w: g.map.grid_width, h: g.map.grid_height, wrap_x: g.map.wrap_x, wrap_y: g.map.wrap_y, reveal: v.reveal, rows }
}

/// `map`: flat arrays indexed by `y * w + x`, -1 = none (see [`rows`]).
pub fn map(v: &Viewer) -> Json {
    rows(v).to_json()
}

/// The map revision of [`map`] (an FNV hash of its arrays).
pub fn map_rev(v: &Viewer) -> String {
    rows(v).map_rev()
}

/// A tracker's identity: unique in the process and, through the start time, across processes
/// (a client that kept a revision from a server that was restarted gets the full map).
fn new_epoch() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    static START: OnceLock<u64> = OnceLock::new();
    let start = *START.get_or_init(|| {
        let nanos = crate::platform::unix_time_nanos();
        // No process ids on wasm32 (`std::process::id` panics; the static site's engine,
        // docs/WEB.md): the start time alone tells its restarts apart.
        let pid = if cfg!(target_arch = "wasm32") { 0 } else { std::process::id() };
        nanos ^ ((pid as u64) << 40)
    });
    format!("{start:x}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The map tile deltas (design §4.4, phase 6): the map as last read, with the revision at
/// which each tile last changed (`tile_rev`), so that a client holding the map of revision `R`
/// gets only the tiles changed since (`map {since: R, epoch}`, `GET /api/map?since=R&epoch=E`).
/// Revisions count from 1 within an `epoch` (a tracker's identity); a `since` of another epoch
/// (another tracker: a new game, the other transport's tracker, a restarted server) or out of
/// range gets the full map, as does a delta that would not be much smaller.
#[derive(Clone, Debug)]
pub struct MapTracker {
    epoch: String,
    rev: i64,
    cur: Option<MapRows>,
    tile_rev: Vec<i64>,
}

impl Default for MapTracker {
    fn default() -> MapTracker {
        MapTracker { epoch: new_epoch(), rev: 0, cur: None, tile_rev: Vec::new() }
    }
}

impl MapTracker {
    /// Takes the current map. Returns the indices of the tiles that changed since the last one
    /// (`None`: every tile, the first map or one of another shape, which starts a new epoch).
    pub fn update(&mut self, m: MapRows) -> Option<Vec<usize>> {
        let same_shape = self.cur.as_ref().is_some_and(|c| (c.w, c.h, c.wrap_x, c.wrap_y) == (m.w, m.h, m.wrap_x, m.wrap_y) && c.rows.len() == m.rows.len());
        let Some(cur) = self.cur.as_mut().filter(|_| same_shape) else {
            self.epoch = new_epoch();
            self.rev = 1;
            self.tile_rev = vec![1; m.rows.len()];
            self.cur = Some(m);
            return None;
        };
        let changed: Vec<usize> = (0..m.rows.len()).filter(|&i| cur.rows[i] != m.rows[i]).collect();
        if !changed.is_empty() {
            self.rev += 1;
            for &i in &changed {
                self.tile_rev[i] = self.rev;
            }
        }
        *cur = m;
        Some(changed)
    }

    pub fn epoch(&self) -> &str {
        &self.epoch
    }

    /// The current revision (0 before the first map).
    pub fn rev(&self) -> i64 {
        self.rev
    }

    /// The current map's `map_rev`.
    pub fn map_rev(&self) -> Option<String> {
        self.cur.as_ref().map(MapRows::map_rev)
    }

    /// The full map of the current revision (with `epoch` and `rev`; `null` before the first).
    pub fn full(&self) -> Json {
        match &self.cur {
            Some(m) => m.to_json().with("epoch", self.epoch.as_str()).with("rev", self.rev),
            None => Json::Null,
        }
    }

    /// The reply to a client holding revision `since` of `epoch`: the tiles changed since
    /// (`full: false`, `since`, `tiles` = their indices, and each layer's values for those
    /// tiles in the same order), or the full map.
    pub fn reply(&self, since: Option<i64>, epoch: Option<&str>) -> Json {
        let Some(m) = &self.cur else { return Json::Null };
        let Some(since) = since.filter(|&s| epoch == Some(self.epoch.as_str()) && (1..=self.rev).contains(&s)) else { return self.full() };
        let tiles: Vec<usize> = (0..m.rows.len()).filter(|&i| self.tile_rev[i] > since).collect();
        if tiles.len() * 3 > m.rows.len() {
            return self.full();
        }
        let mut j = crate::jobj! {
            "w" => m.w, "h" => m.h, "wrap_x" => m.wrap_x, "wrap_y" => m.wrap_y, "map_rev" => m.map_rev(), "full" => false,
            "reveal" => m.reveal, "epoch" => self.epoch.as_str(), "rev" => self.rev, "since" => since,
        };
        for (l, name) in LAYERS.iter().enumerate() {
            j.set(name, tiles.iter().map(|&i| m.rows[i][l]).collect::<Vec<i32>>());
        }
        j.set("tiles", tiles);
        j
    }
}

/// A plot on the map, or `invalid`.
pub fn plot_at(v: &Viewer, x: i32, y: i32) -> Result<PlotIdx, QueryErr> {
    let g = v.g;
    let (w, h) = (g.map.grid_width, g.map.grid_height);
    if x < 0 || y < 0 || x >= w || y >= h {
        return Err(invalid(format!("plot ({x}, {y}) is off the map ({w} x {h})")));
    }
    g.map.plot_xy(x, y).ok_or_else(|| invalid(format!("plot ({x}, {y}) is off the map")))
}

/// The base movement cost of a plot (C++ plot help): its feature's or terrain's cost, plus the
/// hills' extra; with the human's cards, as `plot_movement_cost` (Forest Paths in its borders, and
/// Mountaineering's peaks, impassable to most units without it).
fn base_move_cost(v: &Viewer, p: PlotIdx) -> i32 {
    let g = v.g;
    let d = g.d;
    let pl = &g.map.plots[p];
    // Sea Ice: land units cross it at 1.
    if pl.sea_ice {
        return 1;
    }
    if g.plot_is_peak(p) && g.team_peak_movement(v.team) && !pl.feature_type.is_some_and(|f| d.features[f].impassable) {
        return ffh_core::ffh::cards::map_rules::PEAK_MOVES;
    }
    let mut cost = match (pl.feature_type, pl.terrain_type) {
        (Some(f), Some(t)) if g.plot_get_team(p) == Some(v.team) && g.team_forest_path(v.team, f) => d.terrains[t].movement_cost,
        (Some(f), _) => d.features[f].movement_cost,
        (None, Some(t)) => d.terrains[t].movement_cost,
        _ => 1,
    };
    if g.plot_is_hills(p) {
        cost += d.defines.hills_extra_movement;
    }
    cost
}

/// Whether an Overcouncil resolution leaves player `p` without resource `b`
/// (`player_get_num_available_bonuses`; `plot_land_mana` does not look at it).
fn banned_for(g: &ffh_core::game::Game, p: PlayerId, b: BonusType) -> bool {
    g.no_bonus[b] && g.player_is_full_member(p, VoteSourceType(0))
}

/// Whether the mana of plot `p` counts for its owner now (`Game::plot_land_mana`, and no resolution
/// bans it for the owner; docs/PORTING.md, "Mana needs no node"), for the `mana_on` layer: on a plot
/// the human has revealed, its resource seen, and owned now by the owner it knows.
pub fn mana_on(v: &Viewer, p: PlotIdx) -> bool {
    let g = v.g;
    let owner = g.map.plots[p].owner;
    v.plot_revealed(p)
        && v.plot_bonus(p).is_some()
        && v.plot_owner(p) == owner
        && g.plot_land_mana(p).is_some_and(|b| !owner.is_some_and(|o| banned_for(g, o, b)))
}

/// The state of a sphere's mana on a plot of the human's (the plot query's `mana_state`):
/// `banned by a resolution`, or `counts`, else `requires <tech>` (the sphere's technology, unless a
/// node waives it; then its trade tech, Fire's and Death's Knowledge of the Ether); `None` on another plot or resource.
pub fn mana_state(v: &Viewer, p: PlotIdx) -> Option<String> {
    let g = v.g;
    let d = g.d;
    let b = v.plot_bonus(p)?;
    let info = &d.bonuses[b];
    let free = info.tech_free?;
    if g.map.plots[p].owner != Some(v.h) {
        return None;
    }
    if banned_for(g, v.h, b) {
        return Some("banned by a resolution".to_string());
    }
    if g.plot_land_mana(p) == Some(b) {
        return Some("counts".to_string());
    }
    let node = g.map.plots[p].improvement_type.is_some_and(|i| d.improvements[i].improvement_bonus[b].bonus_trade);
    let mut missing: Vec<String> = Vec::new();
    if !node && !g.team_is_has_tech(v.team, Some(free)) {
        missing.push(crate::names::display(d, free).into_owned());
    }
    if let Some(t) = info.tech_city_trade.filter(|&t| !g.team_is_has_tech(v.team, Some(t))) {
        missing.push(crate::names::display(d, t).into_owned());
    }
    // (Else obsolete: nothing to wait for that a tech gives.)
    (!missing.is_empty()).then(|| format!("requires {}", crate::names::and_list(&missing)))
}

/// `plot {x,y}`: the plot as the human knows it; units and live values only while visible. With
/// `squads`, every owner's squads there too (`view::squads::owner_squads`).
pub fn plot(v: &Viewer, x: i32, y: i32, units: &[UnitId], squads: bool) -> Result<Json, QueryErr> {
    let p = plot_at(v, x, y)?;
    let g = v.g;
    let d = g.d;
    if !v.plot_revealed(p) {
        return Ok(crate::jobj! { "x" => x, "y" => y, "vis" => UNREVEALED });
    }
    let visible = v.plot_visible(p);
    let pl = &g.map.plots[p];
    let mut j = crate::jobj! {
        "x" => x,
        "y" => y,
        "vis" => if visible { VISIBLE } else { FOGGED },
        "plot_type" => Json::idx(pl.plot_type),
        "terrain" => Json::opt_idx(pl.terrain_type),
        "feature" => Json::opt_idx(pl.feature_type),
        "hills" => g.plot_is_hills(p),
        "bonus" => Json::opt_idx(v.plot_bonus(p)),
        "improvement" => Json::opt_idx(v.plot_improvement(p)),
        "route" => Json::opt_idx(v.plot_route(p)),
        "owner" => v.plot_owner(p),
        "river" => river_bits(v, p),
        "river_side" => g.plot_is_river(p),
        "city" => pl.plot_city.filter(|&c| v.city_revealed(c)).map(|c| crate::jobj! {
            "id" => c,
            "name" => city_name(g, c),
            "owner" => g.cities[c].owner,
            "wonder" => Json::opt_idx(g.cities[c].wonder),
            "wonder_band" => g.cities[c].wonder.map(|w| ffh_core::deck::wonder_band(d, w)),
            "stronghold" => crate::view::is_stronghold(g, c),
        }),
        "move_cost" => base_move_cost(v, p),
    };
    // Sea Ice (the Illians' Frozen Passage): its name and its rule.
    if pl.sea_ice {
        j.set("sea_ice", crate::jobj! { "name" => d.text.name("TXT_KEY_SEA_ICE").to_string(), "help" => d.text.name("TXT_KEY_SEA_ICE_HELP").to_string() });
    }
    // The Rim's current (docs/NAVAL.md, 3.6): its rule.
    if g.plot_is_rim(p) {
        j.set("rim", d.text.name("TXT_KEY_RIM_CURRENT_HELP").to_string());
    }
    // This game's far shores (docs/NAVAL.md, 10): a resource none of the human's landmasses holds.
    if let Some(note) = v.plot_bonus(p).and_then(|b| crate::view::outposts::bonus_line(v, b)) {
        j.set("bonus_note", note);
    }
    // This game's land mana (docs/PORTING.md, "Mana needs no node"): on a plot of the human's
    // with a sphere's mana, whether it counts, else the tech it waits for.
    if let Some(m) = mana_state(v, p) {
        j.set("mana_state", m);
    }
    // C++ plot help: "Must be level N to enter" (the Ring of Carcer's 15; -1 once it is gone).
    if pl.min_level > 0 {
        j.set("min_level", pl.min_level);
    }
    // A lair or goody hut: the odds for the selection's first unit (view/explore.rs).
    if let Some(explore) = crate::view::explore::explore_json(v, p, units) {
        j.set("explore", explore);
    }
    if visible {
        // On land nobody owns every unit there gets the improvement's defense: the viewer's team is
        // asked (with no team the rules leave it out).
        let owner_team = Some(pl.owner.map_or(v.team, |o| g.players[o].team));
        j.set("yields", pl.yields.to_vec());
        j.set("defense", g.plot_defense_modifier(p, owner_team, true));
        // Culture of the players the human knows (C++ plot help lists the culture shares).
        let culture: Vec<Json> = g
            .player_ids()
            .filter(|&q| pl.culture[q] > 0 && v.player_met(q))
            .map(|q| crate::jobj! { "player" => q, "culture" => pl.culture[q], "percent" => g.plot_calculate_culture_percent(p, q) })
            .collect();
        j.set("culture", Json::Arr(culture));
        if let Some(i) = v.plot_improvement(p) {
            // (Not one only another civilization's grows into, the Kuriotates' Enclave:
            // `plot_do_improvement_upgrade`.)
            let civ = pl.owner.and_then(|o| g.player_get_civilization_type(o));
            if d.improvements[i].improvement_upgrade.is_some_and(|up| d.improvements[up].prereq_civilization.is_none_or(|c| civ == Some(c))) {
                j.set("upgrade_turns_left", g.plot_get_upgrade_time_left(p, i, pl.owner));
            }
        }
        // Builds in progress (workers' turns so far).
        let builds: Vec<Json> =
            d.builds.keys().filter(|&b| pl.build_progress[b] > 0).map(|b| crate::jobj! { "build" => Json::idx(b), "progress" => pl.build_progress[b] }).collect();
        j.set("builds", Json::Arr(builds));
        let units: Vec<Json> = pl
            .units
            .iter()
            .filter(|&&u| v.unit_visible(u))
            .map(|&u| {
                let mut uj = unit_json(v, u);
                crate::view::units::unit_ratings(g, u, &mut uj);
                // Its force's calculation (the stack tag's tooltip; `force` is in `unit_json`).
                let force_calc = g.unit_force_calc(u);
                if !force_calc.is_empty() {
                    uj.set("force_calc", Json::Arr(force_calc.into_iter().map(Json::from).collect()));
                }
                // C++ plot help lists a visible unit's promotions.
                uj.set("promotions", Json::Arr(d.promotions.keys().filter(|&pr| g.units[u].has_promotion[pr]).map(Json::idx).collect()));
                // Under debug reveal (an observer's view): what the AI has the unit do.
                if v.reveal {
                    let unit = &g.units[u];
                    uj.set("ai_type", unit.ai_type.map(|a| d.type_name(a).to_string()));
                    let missions: Vec<Json> = unit
                        .group
                        .and_then(|grp| g.groups.get(grp))
                        .map(|grp| grp.mission_queue.iter().map(|m| Json::from(d.type_name(m.mission_type))).collect())
                        .unwrap_or_default();
                    uj.set("missions", Json::Arr(missions));
                }
                uj
            })
            .collect();
        j.set("units", Json::Arr(units));
        if squads {
            j.set("squads", crate::view::squads::owner_squads(v, p));
        }
    }
    Ok(j)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(w: i32, h: i32, f: impl Fn(usize) -> i32) -> MapRows {
        let n = (w * h) as usize;
        MapRows { w, h, wrap_x: true, wrap_y: false, reveal: false, rows: (0..n).map(|i| [f(i); NUM_LAYERS]).collect() }
    }

    /// Applies a reply to a client's map (the client's own logic, `tiles.js applyMapDelta`).
    fn apply(client: &Json, reply: &Json) -> Json {
        if reply.get("full").and_then(Json::as_bool) == Some(true) {
            return reply.clone();
        }
        let mut out = reply.clone();
        let tiles: Vec<usize> = reply.get("tiles").unwrap().as_arr().unwrap().iter().map(|t| t.as_i64().unwrap() as usize).collect();
        for name in LAYERS {
            let mut a: Vec<Json> = client.get(name).unwrap().as_arr().unwrap().to_vec();
            for (k, &i) in tiles.iter().enumerate() {
                a[i] = reply.get(name).unwrap().at(k).unwrap().clone();
            }
            out.set(name, Json::Arr(a));
        }
        out
    }

    fn same_map(a: &Json, b: &Json) {
        for k in LAYERS.iter().chain(&["w", "h", "map_rev", "epoch", "rev"]) {
            assert_eq!(a.get(k), b.get(k), "{k}");
        }
    }

    #[test]
    fn deltas_carry_the_tiles_changed_since_a_revision() {
        let mut t = MapTracker::default();
        assert!(t.reply(None, None).is_null());
        assert_eq!(t.update(rows(8, 4, |_| 0)), None);
        let r1 = t.full();
        assert_eq!((r1.req::<i64>("rev"), r1.req::<bool>("full")), (Ok(1), Ok(true)));
        let epoch = t.epoch().to_string();
        // No change: no new revision, an empty delta.
        assert_eq!(t.update(rows(8, 4, |_| 0)), Some(vec![]));
        let d = t.reply(Some(1), Some(&epoch));
        assert_eq!((d.req::<bool>("full"), d.req::<i64>("rev")), (Ok(false), Ok(1)));
        assert_eq!(d.get("tiles").unwrap().as_arr().unwrap().len(), 0);
        // Two tiles change, then one more.
        assert_eq!(t.update(rows(8, 4, |i| (i == 3 || i == 17) as i32)), Some(vec![3, 17]));
        let r2 = t.full();
        assert_eq!(t.update(rows(8, 4, |i| (i == 3 || i == 17 || i == 30) as i32 * 2)), Some(vec![3, 17, 30]));
        assert_eq!(t.update(rows(8, 4, |i| (i == 3 || i == 17 || i == 30) as i32 * 2 + (i == 5) as i32)), Some(vec![5]));
        let now = t.full();
        assert_eq!(now.req::<i64>("rev"), Ok(4));
        // From revision 2 the tiles changed in 3 and 4; from 3 only tile 5.
        let d2 = t.reply(Some(2), Some(&epoch));
        assert_eq!(d2.get("tiles"), Some(&Json::from(vec![3usize, 5, 17, 30])));
        same_map(&apply(&r2, &d2), &now);
        let d3 = t.reply(Some(3), Some(&epoch));
        assert_eq!(d3.get("tiles"), Some(&Json::from(vec![5usize])));
        assert_eq!(d3.get("vis"), Some(&Json::from(vec![1])));
        same_map(&apply(&r1, &t.reply(Some(1), Some(&epoch))), &now);
        // Another epoch, an unknown revision or none: the full map.
        for (since, ep) in [(Some(2), Some("other")), (Some(2), None), (Some(0), Some(epoch.as_str())), (Some(5), Some(epoch.as_str())), (None, Some(epoch.as_str()))] {
            assert_eq!(t.reply(since, ep).req::<bool>("full"), Ok(true), "{since:?} {ep:?}");
        }
        // More than a third of the map changed: the full map.
        t.update(rows(8, 4, |i| 7 + (i % 2) as i32));
        assert_eq!(t.reply(Some(4), Some(&epoch)).req::<bool>("full"), Ok(true));
        // Another shape: a new epoch.
        assert_eq!(t.update(rows(4, 4, |_| 0)), None);
        assert_ne!(t.epoch(), epoch);
        assert_eq!(t.rev(), 1);
        // The rows survive the full reply's JSON.
        let full = t.full();
        assert_eq!(MapRows::from_json(&full), Some(rows(4, 4, |_| 0)));
        assert_eq!(t.map_rev().as_deref(), full.get("map_rev").and_then(Json::as_str));
    }
}
