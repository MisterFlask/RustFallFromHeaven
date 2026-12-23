//! Default map script ("Fractal"): a Rust re-implementation of the BTS Python
//! map script `Fractal.py` and the parts of `CvMapGeneratorUtil.py` it uses
//! (`FractalWorld`, `TerrainGenerator`, `FeatureGenerator`).
//!
//! Civ4 map scripts are Python files outside the DLL and are not part of FFH2's
//! rules; the original BTS scripts are not available in this environment, so this
//! follows their published algorithm (fractal heightmaps with percentile
//! thresholds) rather than being a line-by-line port. The DLL-side steps
//! (rivers, lakes, bonuses, goodies, start plots) are ports of CvMapGenerator /
//! CvGame and live elsewhere.

use crate::mapgen::fractal::{Fractal, FRAC_POLAR, FRAC_WRAP_X, FRAC_WRAP_Y};
use crate::rng::Rng;
use ffh_data::*;

/// Parameters of `FractalWorld.generatePlotTypes` (BTS defaults).
#[derive(Clone, Debug)]
pub struct FractalWorldParams {
    pub continent_grain: i32,
    /// `-1` = no rifts (Fractal.py uses no rifts).
    pub rift_grain: i32,
    pub has_center_rift: bool,
    pub polar: bool,
    pub water_percent: i32,
    pub shift_plot_types: bool,
    pub grain_amount: i32,
    pub hill_group_one_base: i32,
    pub hill_group_one_range: i32,
    pub hill_group_two_base: i32,
    pub hill_group_two_range: i32,
    pub peak_percent: i32,
    pub frac_x_exp: i32,
    pub frac_y_exp: i32,
}

impl Default for FractalWorldParams {
    fn default() -> Self {
        FractalWorldParams {
            continent_grain: 2,
            rift_grain: -1,
            has_center_rift: false,
            polar: true,
            water_percent: 78,
            shift_plot_types: true,
            grain_amount: 3,
            hill_group_one_base: 25,
            hill_group_one_range: 5,
            hill_group_two_base: 75,
            hill_group_two_range: 5,
            peak_percent: 12,
            frac_x_exp: 7,
            frac_y_exp: 6,
        }
    }
}

impl FractalWorldParams {
    /// These parameters with the climate's hills and peaks: its `hill_range` and `peak_percent`
    /// against Temperate's, whose map is the parameters' own (Rocky: wider hill bands, and 16% of
    /// the hills are peaks instead of 12%).
    pub fn for_climate(&self, d: &GameData, climate: ClimateType) -> FractalWorldParams {
        let c = &d.climates[climate];
        let t = &d.climates[d.t::<ClimateType>("CLIMATE_TEMPERATE")];
        let wider = c.hill_range - t.hill_range;
        FractalWorldParams {
            hill_group_one_range: self.hill_group_one_range + wider,
            hill_group_two_range: self.hill_group_two_range + wider,
            peak_percent: self.peak_percent * c.peak_percent / t.peak_percent,
            ..self.clone()
        }
    }
}

fn wrap_flags(wrap_x: bool, wrap_y: bool) -> i32 {
    (if wrap_x { FRAC_WRAP_X } else { 0 }) | (if wrap_y { FRAC_WRAP_Y } else { 0 })
}

/// `FractalWorld.generatePlotTypes`: returns one `PlotType` per plot (row-major, y*w+x).
pub fn generate_plot_types(
    w: i32,
    h: i32,
    wrap_x: bool,
    wrap_y: bool,
    sea_level_change: i32,
    rng: &mut Rng,
    p: &FractalWorldParams,
) -> Vec<PlotType> {
    let mut flags = wrap_flags(wrap_x, wrap_y);
    if p.polar {
        flags |= FRAC_POLAR;
    }
    // initFractal
    let continents = if p.rift_grain >= 0 {
        let rifts = Fractal::init(w, h, p.rift_grain, rng, flags, None, p.frac_x_exp, p.frac_y_exp);
        let mut f2 = flags;
        if p.has_center_rift {
            f2 |= crate::mapgen::fractal::FRAC_CENTER_RIFT;
        }
        Fractal::init(w, h, p.continent_grain, rng, f2, Some(&rifts), p.frac_x_exp, p.frac_y_exp)
    } else {
        Fractal::init(w, h, p.continent_grain, rng, flags, None, p.frac_x_exp, p.frac_y_exp)
    };
    // generatePlotTypes
    let hills = Fractal::init(w, h, p.grain_amount, rng, flags, None, p.frac_x_exp, p.frac_y_exp);
    let peaks = Fractal::init(w, h, p.grain_amount + 1, rng, flags, None, p.frac_x_exp, p.frac_y_exp);
    let water_percent = (p.water_percent + sea_level_change).clamp(0, 100);
    let water_threshold = continents.height_from_percent(water_percent);
    let hills_bottom1 = hills.height_from_percent((p.hill_group_one_base - p.hill_group_one_range).max(0));
    let hills_top1 = hills.height_from_percent((p.hill_group_one_base + p.hill_group_one_range).min(100));
    let hills_bottom2 = hills.height_from_percent((p.hill_group_two_base - p.hill_group_two_range).max(0));
    let hills_top2 = hills.height_from_percent((p.hill_group_two_base + p.hill_group_two_range).min(100));
    let peak_threshold = peaks.height_from_percent(p.peak_percent);

    let mut out = vec![PlotType::PLOT_OCEAN; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let val = continents.height(x, y);
            if val <= water_threshold {
                out[i] = PlotType::PLOT_OCEAN;
            } else {
                let hv = hills.height(x, y);
                if (hv >= hills_bottom1 && hv <= hills_top1) || (hv >= hills_bottom2 && hv <= hills_top2) {
                    out[i] = if peaks.height(x, y) <= peak_threshold { PlotType::PLOT_PEAK } else { PlotType::PLOT_HILLS };
                } else {
                    out[i] = PlotType::PLOT_LAND;
                }
            }
        }
    }
    if p.shift_plot_types {
        shift_plot_types(&mut out, w, h, wrap_x, wrap_y);
    }
    out
}

const STRIP_RADIUS: i32 = 15;

fn calc_weights(strip_radius: i32) -> Vec<i32> {
    let strip_size = 2 * strip_radius;
    (0..strip_size)
        .map(|i| {
            let from_start = i + 1;
            let from_end = strip_size - i;
            let from_edge = from_start.min(from_end);
            let mut weight = from_edge;
            let from_center = strip_radius - from_edge;
            if from_center <= 1 {
                weight *= strip_radius;
            }
            if from_center == 0 {
                weight *= 2;
            }
            weight
        })
        .collect()
}

/// Finds the column (or row) through which to "cut" a wrapping map so that land
/// masses are not split by the visible map edge (`FractalWorld.shiftPlotTypes`).
fn best_split(plot_types: &[PlotType], w: i32, h: i32, along_x: bool) -> i32 {
    let (n_lines, line_len) = if along_x { (w, h) } else { (h, w) };
    let strip_size = 2 * STRIP_RADIUS;
    if strip_size > line_len.max(n_lines) {
        return 0;
    }
    let weights = calc_weights(STRIP_RADIUS);
    let mut scores = vec![0i64; n_lines as usize];
    for line in 0..n_lines {
        let mut land = 0i64;
        let mut found = false;
        for k in 0..line_len {
            let (x, y) = if along_x { (line, k) } else { (k, line) };
            if plot_types[(y * w + x) as usize] == PlotType::PLOT_LAND {
                land += 1;
                found = true;
            }
        }
        if found {
            land += 30;
        }
        for (i, wgt) in weights.iter().enumerate() {
            let idx = (line + i as i32 - STRIP_RADIUS).rem_euclid(n_lines);
            scores[idx as usize] += land * *wgt as i64;
        }
    }
    let mut best = 0;
    for (i, s) in scores.iter().enumerate() {
        if *s < scores[best] {
            best = i;
        }
    }
    best as i32
}

fn shift_plot_types(pt: &mut [PlotType], w: i32, h: i32, wrap_x: bool, wrap_y: bool) {
    let sx = if wrap_x { best_split(pt, w, h, true) } else { 0 };
    let sy = if wrap_y { best_split(pt, w, h, false) } else { 0 };
    if sx == 0 && sy == 0 {
        return;
    }
    let buf = pt.to_vec();
    for y in 0..h {
        for x in 0..w {
            let src_x = (x + sx).rem_euclid(w);
            let src_y = (y + sy).rem_euclid(h);
            pt[(y * w + x) as usize] = buf[(src_y * w + src_x) as usize];
        }
    }
}

/// Terrain choices used by [`generate_terrain`] (FFH2 type ids).
#[derive(Clone, Debug)]
pub struct TerrainSet {
    pub grass: TerrainType,
    pub plains: TerrainType,
    pub desert: TerrainType,
    pub tundra: TerrainType,
    pub snow: TerrainType,
}

impl TerrainSet {
    pub fn from_data(d: &GameData) -> TerrainSet {
        TerrainSet {
            grass: d.t("TERRAIN_GRASS"),
            plains: d.t("TERRAIN_PLAINS"),
            desert: d.t("TERRAIN_DESERT"),
            tundra: d.t("TERRAIN_TUNDRA"),
            snow: d.t("TERRAIN_SNOW"),
        }
    }
}

/// Climate-adjusted parameters of `TerrainGenerator`.
#[derive(Clone, Debug)]
pub struct TerrainParams {
    pub desert_percent: i32,
    pub plains_percent: i32,
    pub snow_latitude: f32,
    pub tundra_latitude: f32,
    pub grass_latitude: f32,
    pub desert_bottom_latitude: f32,
    pub desert_top_latitude: f32,
    pub grain_amount: i32,
}

impl TerrainParams {
    /// BTS defaults adjusted by the climate and world size, as `TerrainGenerator.__init__` does.
    pub fn new(d: &GameData, climate: ClimateType, world: WorldSizeType) -> TerrainParams {
        let c = &d.climates[climate];
        let wi = &d.worlds[world];
        let clamp01 = |v: f32| v.clamp(0.0, 1.0);
        TerrainParams {
            desert_percent: (32 + c.desert_percent_change).clamp(0, 100),
            plains_percent: 18,
            snow_latitude: clamp01(0.7 + c.snow_latitude_change),
            tundra_latitude: clamp01(0.6 + c.tundra_latitude_change),
            grass_latitude: clamp01(0.1 + c.grass_latitude_change),
            desert_bottom_latitude: clamp01(0.2 + c.desert_bottom_latitude_change),
            desert_top_latitude: clamp01(0.5 + c.desert_top_latitude_change),
            grain_amount: 4 + wi.terrain_grain_change,
        }
    }
}

/// `TerrainGenerator.generateTerrain`: terrain for land plots (water plots return `None`,
/// keeping the terrain the map assigned from plot type).
pub fn generate_terrain(
    w: i32,
    h: i32,
    wrap_x: bool,
    wrap_y: bool,
    is_water: &[bool],
    rng: &mut Rng,
    tp: &TerrainParams,
    ts: &TerrainSet,
) -> Vec<Option<TerrainType>> {
    let flags = wrap_flags(wrap_x, wrap_y); // FRAC_POLAR deliberately not used
    let deserts = Fractal::init(w, h, tp.grain_amount, rng, flags, None, -1, -1);
    let desert_top = deserts.height_from_percent(100);
    let desert_bottom = deserts.height_from_percent((100 - tp.desert_percent).max(0));
    let plains = Fractal::init(w, h, tp.grain_amount + 1, rng, flags, None, -1, -1);
    let plains_top = plains.height_from_percent(100);
    let plains_bottom = plains.height_from_percent((100 - tp.desert_percent - tp.plains_percent).max(0));
    let variation = Fractal::init(w, h, tp.grain_amount, rng, flags, None, -1, -1);

    let half = (h / 2) as f32;
    let mut out = vec![None; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if is_water[i] {
                continue;
            }
            let mut lat = ((h / 2) - y).abs() as f32 / half;
            lat += (128 - variation.height(x, y)) as f32 / (255.0 * 5.0);
            let lat = lat.clamp(0.0, 1.0);
            let t = if lat >= tp.snow_latitude {
                ts.snow
            } else if lat >= tp.tundra_latitude {
                ts.tundra
            } else if lat < tp.grass_latitude {
                ts.grass
            } else {
                let dv = deserts.height(x, y);
                let pv = plains.height(x, y);
                if dv >= desert_bottom && dv <= desert_top && lat >= tp.desert_bottom_latitude && lat < tp.desert_top_latitude {
                    ts.desert
                } else if pv >= plains_bottom && pv <= plains_top {
                    ts.plains
                } else {
                    ts.grass
                }
            };
            out[i] = Some(t);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// MapScript implementation ("Fractal")
// ---------------------------------------------------------------------------

use crate::game::Game;
use crate::mapgen::MapScript;

/// BTS `Fractal.py`: FractalWorld plot types, TerrainGenerator, FeatureGenerator;
/// rivers, lakes, bonuses, goodies and start plots use the DLL defaults.
#[derive(Default)]
pub struct FractalMapScript {
    pub world: FractalWorldParams,
}

impl FractalMapScript {
    /// `FeatureGenerator` (iJunglePercent=80, iForestPercent=60, jungle_grain=5, forest_grain=6).
    fn add_features_impl(&self, g: &mut Game) {
        let d = g.d;
        let (w, h) = (g.map.grid_width, g.map.grid_height);
        let flags = wrap_flags(g.map.wrap_x, g.map.wrap_y);
        let wi = &d.worlds[g.setup.world_size];
        let jungle_grain = 5 + wi.feature_grain_change;
        let forest_grain = 6 + wi.feature_grain_change;
        let jungle_percent = 80;
        let forest_percent = 60;
        let jungles = Fractal::init(w, h, jungle_grain, &mut g.map_rand, flags, None, -1, -1);
        let forests = Fractal::init(w, h, forest_grain, &mut g.map_rand, flags, None, -1, -1);
        let jungle_bottom = jungles.height_from_percent((100 - jungle_percent) / 2);
        let jungle_top = jungles.height_from_percent((100 + jungle_percent) / 2);
        let forest_level = forests.height_from_percent(forest_percent);
        let ice = d.ty::<FeatureType>("FEATURE_ICE");
        let jungle = d.ty::<FeatureType>("FEATURE_JUNGLE");
        let forest = d.ty::<FeatureType>("FEATURE_FOREST");
        let jungle_latitude = d.climates[g.setup.climate].jungle_latitude;
        let half = (h / 2) as f32;
        for y in 0..h {
            for x in 0..w {
                let p = match g.map.plot_idx(x, y) {
                    Some(p) => p,
                    None => continue,
                };
                let lat = ((h / 2) - y).abs() as f32 / half;
                // generic appearance-probability pass
                for f in d.features.keys() {
                    if g.plot_can_have_feature(p, Some(f)) && g.map_rand_num(10000, "Add Feature PYTHON") < d.features[f].appearance_probability {
                        g.plot_set_feature_type(p, Some(f));
                    }
                }
                if g.map.plots[p].feature_type.is_none() {
                    if let Some(ice) = ice {
                        if g.plot_can_have_feature(p, Some(ice)) {
                            let edge_y = y == 0 || y == h - 1;
                            let edge_x = x == 0 || x == w - 1;
                            let place = match (g.map.wrap_x, g.map.wrap_y) {
                                (true, false) => edge_y,
                                (false, true) => edge_x,
                                (false, false) => edge_x || edge_y,
                                (true, true) => false,
                            };
                            if place {
                                g.plot_set_feature_type(p, Some(ice));
                            }
                        }
                    }
                }
                if g.map.plots[p].feature_type.is_none() {
                    if let Some(jungle) = jungle {
                        if g.plot_can_have_feature(p, Some(jungle)) {
                            let jh = jungles.height(x, y);
                            let threshold = jungle_bottom as f32 + (jungle_top - jungle_bottom) as f32 * jungle_latitude as f32 * lat;
                            if jh <= jungle_top && jh as f32 >= threshold {
                                g.plot_set_feature_type(p, Some(jungle));
                            }
                        }
                    }
                }
                if g.map.plots[p].feature_type.is_none() {
                    if let Some(forest) = forest {
                        if g.plot_can_have_feature(p, Some(forest)) && forests.height(x, y) >= forest_level {
                            g.plot_set_feature_type(p, Some(forest));
                        }
                    }
                }
            }
        }
    }
}

impl MapScript for FractalMapScript {
    fn name(&self) -> &str {
        "Fractal"
    }

    fn get_wrap_x(&self, _g: &Game) -> Option<bool> {
        Some(true)
    }

    fn get_wrap_y(&self, _g: &Game) -> Option<bool> {
        Some(false)
    }

    fn generate_plot_types(&self, g: &mut Game) -> Option<Vec<PlotType>> {
        let sea = g.d.sea_levels[g.setup.sea_level].sea_level_change;
        let (w, h, wx, wy) = (g.map.grid_width, g.map.grid_height, g.map.wrap_x, g.map.wrap_y);
        let world = self.world.for_climate(g.d, g.setup.climate);
        Some(generate_plot_types(w, h, wx, wy, sea, &mut g.map_rand, &world))
    }

    fn generate_terrain_types(&self, g: &mut Game) -> Option<Vec<TerrainType>> {
        let d = g.d;
        let (w, h, wx, wy) = (g.map.grid_width, g.map.grid_height, g.map.wrap_x, g.map.wrap_y);
        let is_water: Vec<bool> = g.map.plots.iter().map(|p| p.plot_type == PlotType::PLOT_OCEAN).collect();
        let current: Vec<Option<TerrainType>> = g.map.plots.iter().map(|p| p.terrain_type).collect();
        let tp = TerrainParams::new(d, g.setup.climate, g.setup.world_size);
        let ts = TerrainSet::from_data(d);
        let land = generate_terrain(w, h, wx, wy, &is_water, &mut g.map_rand, &tp, &ts);
        Some(
            land.iter()
                .zip(current.iter())
                .map(|(l, c)| l.or(*c).unwrap_or(ts.grass))
                .collect(),
        )
    }

    fn add_features(&self, g: &mut Game) -> bool {
        self.add_features_impl(g);
        true
    }
}


pub mod erebus;
pub mod marches;

/// The names of the procedural map types, in the order the new-game screen lists them.
/// Each one resolves through [`map_script_named`].
pub const MAP_SCRIPT_NAMES: [&str; 4] = ["Fractal", "Erebus", "ErebusTerra", "Marches"];

/// The procedural map types offered by the new-game screen. Unknown names are rejected.
pub fn map_script_named(name: &str) -> Option<crate::mapgen::MapScriptRef> {
    match name {
        "Fractal" => Some(std::sync::Arc::new(FractalMapScript::default())),
        "Erebus" => Some(std::sync::Arc::new(erebus::ErebusMapScript::default())),
        "ErebusTerra" => Some(std::sync::Arc::new(erebus::ErebusMapScript::terra())),
        "Marches" => Some(std::sync::Arc::new(marches::MarchesMapScript::default())),
        _ => None,
    }
}

#[cfg(test)]
mod names_tests {
    use super::*;

    #[test]
    fn every_listed_name_resolves_to_its_script() {
        for name in MAP_SCRIPT_NAMES {
            let script = map_script_named(name).unwrap_or_else(|| panic!("{name} does not resolve"));
            assert_eq!(script.name(), name);
        }
        assert!(map_script_named("Nowhere").is_none());
    }

    /// The Rocky climate's help promises more hills and mountains on every map. (The Marches plans
    /// its hills by biome and has its own Rocky.) The other climates change no plot type.
    #[test]
    fn a_rocky_climate_raises_more_hills_and_mountains() {
        let d = ffh_data::global();
        for name in ["Fractal", "Erebus", "ErebusTerra"] {
            let script = map_script_named(name).unwrap();
            let mut g = Game::new(d, crate::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 1));
            g.map_script = script.clone();
            g.game_init();
            let mut plots = |climate: &str, seed: u32| {
                g.setup.climate = d.t::<ClimateType>(climate);
                g.map_rand = Rng::new(seed);
                script.generate_plot_types(&mut g).unwrap()
            };
            // Of all the land: (hills and peaks, peaks, land).
            let mut temperate = (0, 0, 0);
            let mut rocky = (0, 0, 0);
            for seed in 1..=40 {
                let even = plots("CLIMATE_TEMPERATE", seed);
                for other in ["CLIMATE_TROPICAL", "CLIMATE_ARID", "CLIMATE_COLD"] {
                    assert!(plots(other, seed) == even, "{name}: {other}, seed {seed}");
                }
                let rough = plots("CLIMATE_ROCKY", seed);
                for (sum, map) in [(&mut temperate, &even), (&mut rocky, &rough)] {
                    let count = |k: PlotType| map.iter().filter(|&&p| p == k).count();
                    let (hills, peaks) = (count(PlotType::PLOT_HILLS), count(PlotType::PLOT_PEAK));
                    sum.0 += hills + peaks;
                    sum.1 += peaks;
                    sum.2 += hills + peaks + count(PlotType::PLOT_LAND);
                }
            }
            // Shares, compared by cross-multiplying.
            assert!(rocky.0 * temperate.2 > temperate.0 * rocky.2, "{name}: high ground {rocky:?}, temperate {temperate:?}");
            assert!(rocky.1 * temperate.2 > temperate.1 * rocky.2, "{name}: peaks {rocky:?}, temperate {temperate:?}");
        }
    }
}
