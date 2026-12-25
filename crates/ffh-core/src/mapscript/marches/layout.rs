//! Marches, the layout stage: a grid, the parameters and the map RNG in, a planned world out.
//! Pure (no `Game`), integer math only.
//!
//! The world is planned before it is drawn: homeland sites are spread over the map, the Gabriel
//! graph of those sites says who is next to whom, and each neighbour pair is given a march (land
//! between them), a bay (a planned sea) or a shared ridge. Regions grow from their sites to plot
//! budgets; far shores are placed at the ship ranges of the rules; borders become ridges, rivers
//! or open country; relief, rivers, biomes and city sites are derived from that plan. Noise is only
//! texture. One attempt runs every stage; [`generate`] retries until the hard floors hold.
//!
//! Plot index `i = y * w + x`, `y = 0` the south row (hot). The map wraps east-west: column 0
//! and column `w - 1` are neighbours. No land crosses the seam (the main continent keeps 2 plots
//! from every edge, far shores and islets keep to columns `1..=w - 2`), so the land stages walk
//! the grid without wrapping; every pass that walks or measures water wraps x (`n8w`, `d2w`,
//! `chebw`). Corner grid `(w + 1) x (h + 1)`; plot `(x, y)` has corners `(x, y)` (SW) to
//! `(x + 1, y + 1)` (NE).

use crate::rng::Rng;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

/// `World::region` of an open-ocean plot.
pub const NO_REGION: u16 = u16::MAX;
/// `World::sea` of a land plot, or of water too small for a sea.
pub const NO_SEA: u16 = u16::MAX;
/// Attempts [`generate`] makes before it returns the best one.
pub const MAX_ATTEMPTS: u32 = 30;

// ------------------------------------------------------------------------------------------------
// Public types
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Land {
    Ocean,
    Flat,
    Hills,
    Peak,
}

impl Land {
    pub fn is_water(self) -> bool {
        self == Land::Ocean
    }
    /// Land that is not a peak.
    pub fn habitable(self) -> bool {
        matches!(self, Land::Flat | Land::Hills)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ground {
    Grass,
    Plains,
    Desert,
    Tundra,
    Snow,
    Marsh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cover {
    None,
    Forest,
    Jungle,
    Scrub,
    FloodPlains,
    Oasis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Biome {
    Grassland,
    Plains,
    Woodland,
    Jungle,
    Desert,
    Tundra,
    Snow,
    Highland,
    Marsh,
}

impl Biome {
    pub const ALL: [Biome; 9] = [
        Biome::Grassland,
        Biome::Plains,
        Biome::Woodland,
        Biome::Jungle,
        Biome::Desert,
        Biome::Tundra,
        Biome::Snow,
        Biome::Highland,
        Biome::Marsh,
    ];

    /// The upper-case name (`"DESERT"`).
    pub fn name(self) -> &'static str {
        match self {
            Biome::Grassland => "GRASSLAND",
            Biome::Plains => "PLAINS",
            Biome::Woodland => "WOODLAND",
            Biome::Jungle => "JUNGLE",
            Biome::Desert => "DESERT",
            Biome::Tundra => "TUNDRA",
            Biome::Snow => "SNOW",
            Biome::Highland => "HIGHLAND",
            Biome::Marsh => "MARSH",
        }
    }

    /// The biome of an upper-case name (`"DESERT"`), `None` for an unknown one.
    pub fn from_name(s: &str) -> Option<Biome> {
        Biome::ALL.iter().copied().find(|b| b.name() == s)
    }

    fn letter(self) -> char {
        match self {
            Biome::Grassland => 'G',
            Biome::Plains => 'P',
            Biome::Woodland => 'W',
            Biome::Jungle => 'J',
            Biome::Desert => 'D',
            Biome::Tundra => 'T',
            Biome::Snow => 'S',
            Biome::Highland => 'H',
            Biome::Marsh => 'M',
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Climate {
    Temperate,
    Tropical,
    Arid,
    Rocky,
    Cold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// One per civilization: its start and first cities.
    Homeland,
    /// Contested land between two homelands.
    March,
    /// Unclaimed land, later expansion.
    Wilds,
    /// A planned sea region: a bay, an inner sea or a channel (water).
    Basin,
    /// An island nobody starts on.
    FarShore,
    /// A 2-4 plot island, a stepping stone toward a far shore.
    Islet,
}

impl Kind {
    pub fn is_land(self) -> bool {
        self != Kind::Basin
    }
    /// Homeland > March > Wilds: the lower side of a ridge takes its peaks.
    fn rank(self) -> i32 {
        match self {
            Kind::Homeland => 3,
            Kind::March => 2,
            Kind::Wilds => 1,
            _ => 0,
        }
    }
    /// The main-continent kinds (those with borders).
    fn is_main(self) -> bool {
        matches!(self, Kind::Homeland | Kind::March | Kind::Wilds)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Theme {
    Heartland,
    InnerSea,
    Spine,
    TwinLands,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BorderKind {
    Open,
    River,
    Ridge,
}

/// A region's frontier character (stage 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Frontier {
    /// Every land border a ridge, at most two passes.
    Walled,
    /// No ridges of its own.
    Open,
    /// Each border a ridge with a pass or open, half and half.
    Mixed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HomePref {
    pub biome: Option<Biome>,
    pub coast: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub w: i32,
    pub h: i32,
    /// One per civilization, in player order; the number of homelands.
    pub homes: Vec<HomePref>,
    /// -1 low, 0 medium, 1 high.
    pub sea_level: i8,
    pub climate: Climate,
    /// The widest gap (plots) between two homelands that makes a hot frontier.
    pub march_reach: i32,
    /// Ascending ship ranges from a port: at start, then with each range tech.
    pub sea_ranges: Vec<i32>,
    /// Plots of a named sea.
    pub sea_target: i32,
    /// Smallest water body that gets a sea.
    pub sea_min: i32,
    /// Smallest water body that counts as ocean for ports.
    pub ocean_min: i32,
    /// Smallest landmass with no start that counts as a far shore.
    pub far_shore_min: i32,
}

impl Params {
    /// The rules' defaults for a `w x h` map with these civilizations.
    pub fn new(w: i32, h: i32, homes: Vec<HomePref>) -> Params {
        Params {
            w,
            h,
            homes,
            sea_level: 0,
            climate: Climate::Temperate,
            march_reach: 8,
            sea_ranges: vec![8, 12, 16],
            sea_target: 40,
            sea_min: 6,
            ocean_min: 20,
            far_shore_min: 8,
        }
    }
}

/// Map dimensions of a world size: 0 Duel 40x28, 1 Tiny 48x32, 2 Small 56x40, 3 Standard 68x44,
/// 4 Large 80x52, 5 Huge 96x60.
pub fn dims(size: usize) -> (i32, i32) {
    match size {
        0 => (40, 28),
        1 => (48, 32),
        2 => (56, 40),
        3 => (68, 44),
        4 => (80, 52),
        _ => (96, 60),
    }
}

/// The default number of civilizations of a world size (2, 3, 5, 7, 9, 11).
pub fn default_civs(size: usize) -> usize {
    [2, 3, 5, 7, 9, 11][size.min(5)]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub kind: Kind,
    pub seed: (i32, i32),
    /// The plot budget it was grown to (habitable plots for a homeland).
    pub budget: u32,
    /// Plots it holds (water plots for a basin).
    pub plots: u32,
    pub biome: Biome,
    /// A homeland's civilization (index into `Params::homes`).
    pub civ: Option<u16>,
    /// A homeland's capital plot.
    pub capital: Option<u32>,
    /// Planned city plots, the capital first for a homeland.
    pub sites: Vec<u32>,
    pub habitable: u32,
    /// At least 4 of its plots touch a body of `ocean_min`+ water plots.
    pub coastal: bool,
    /// Far shores and islets: index into `sea_ranges` of the first range that reaches it, or
    /// `sea_ranges.len()` if none does.
    pub tier: Option<u8>,
    pub walled: bool,
    pub frontier: Frontier,
    /// Spine and TwinLands: the side of the line its seed lies on (-1, 1), else 0.
    pub side: i8,
    /// Marches and bays: the two homeland regions it lies between.
    pub between: Option<(u16, u16)>,
    /// Marches: the gap between the two homelands is within `march_reach`.
    pub hot: bool,
    /// Mean latitude (0 hot south .. 100 cold north) and moisture (0..100) of its plots.
    pub lat: i32,
    pub moist: i32,
}

impl Region {
    fn new(kind: Kind, seed: (i32, i32), budget: i32) -> Region {
        Region {
            kind,
            seed,
            budget: budget.max(0) as u32,
            plots: 0,
            biome: Biome::Grassland,
            civ: None,
            capital: None,
            sites: Vec::new(),
            habitable: 0,
            coastal: false,
            tier: None,
            walled: false,
            frontier: Frontier::Open,
            side: 0,
            between: None,
            hot: false,
            lat: 50,
            moist: 50,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Border {
    pub a: u16,
    pub b: u16,
    pub kind: BorderKind,
    /// Pass plots of a ridge (empty: a closed ridge, or not a ridge).
    pub passes: Vec<u32>,
    /// 8-adjacent plot pairs across it.
    pub length: u32,
    /// The region that holds a ridge's peaks.
    pub peak_side: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeaPlan {
    /// Its plots, sorted.
    pub plots: Vec<u32>,
    /// The only sea of a water body that touches neither the north nor the south edge.
    pub lake: bool,
    /// The basin region it was planned as, if any.
    pub basin: Option<u16>,
}

/// The floor measures of a world (stage 12).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub theme: Option<Theme>,
    /// The homeland budget (habitable plots).
    pub hb: u32,
    /// Hard floors that failed, one line each (empty: the world passes).
    pub violations: Vec<String>,
    /// Gabriel edges between homelands, by type.
    pub touching: u32,
    pub hot: u32,
    pub wide: u32,
    pub sea_edges: u32,
    /// Tier of each far shore.
    pub far_tiers: Vec<u8>,
    /// Each far shore's bounding box (width, height) and its distance from the north or the
    /// south edge, whichever is nearer (the map wraps east-west).
    pub far_boxes: Vec<(i32, i32)>,
    pub far_edge: Vec<i32>,
    pub islets: u32,
    pub seas: u32,
    pub lakes: u32,
    /// Land plots and peaks among them.
    pub land: u32,
    pub peaks: u32,
    pub river_edges: u32,
    /// Per civilization (`Params::homes` order): its homeland's habitable plots.
    pub home_habitable: Vec<u32>,
    /// Per civilization: plots that part its capital from the nearest capital over land (capped
    /// at 16; -1 when no capital is reachable).
    pub cuts: Vec<i32>,
    /// Homelands whose cut is 3 or fewer plots (soft measure).
    pub choke: u32,
    /// Coastal homelands.
    pub coastal_homes: u32,
    /// Per civilization: its room, the passable land plots whose nearest capital over land
    /// (8 directions; ties to the lower civ index) is its own, at most 10 steps away.
    pub room: Vec<u32>,
}

impl Report {
    /// Share of measured homelands parted from their nearest neighbour by 3 or fewer plots, in %.
    pub fn choke_pct(&self) -> i32 {
        let m = self.cuts.iter().filter(|&&c| c >= 0).count() as i32;
        if m == 0 {
            0
        } else {
            self.choke as i32 * 100 / m
        }
    }

    pub fn summary(&self) -> String {
        let mut s = String::new();
        s += &format!(
            "theme {:?}  hb {}  edges: touching {} hot {} wide {} sea {}\n",
            self.theme, self.hb, self.touching, self.hot, self.wide, self.sea_edges
        );
        s += &format!(
            "far shores (tiers) {:?}  islets {}  seas {} (lakes {})  land {}  peaks {}%  river edges {}\n",
            self.far_tiers,
            self.islets,
            self.seas,
            self.lakes,
            self.land,
            if self.land > 0 { self.peaks * 100 / self.land } else { 0 },
            self.river_edges
        );
        s += &format!(
            "homeland habitable {:?}  coastal {}  cuts {:?}  choke {}%\n",
            self.home_habitable,
            self.coastal_homes,
            self.cuts,
            self.choke_pct()
        );
        if self.violations.is_empty() {
            s += "floors: all hold\n";
        } else {
            s += &format!("floors failed: {}\n", self.violations.join("; "));
        }
        s
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub w: i32,
    pub h: i32,
    pub theme: Theme,
    pub land: Vec<Land>,
    pub ground: Vec<Ground>,
    pub cover: Vec<Cover>,
    /// Per plot: river on its east edge: 0 none, 1 flowing north, 2 flowing south.
    pub river_east: Vec<u8>,
    /// Per plot: river on its south edge: 0 none, 1 flowing east, 2 flowing west.
    pub river_south: Vec<u8>,
    /// Per plot: region id, or `NO_REGION` (open ocean).
    pub region: Vec<u16>,
    pub regions: Vec<Region>,
    pub borders: Vec<Border>,
    /// Per plot: index into `seas`, or `NO_SEA`.
    pub sea: Vec<u16>,
    pub seas: Vec<SeaPlan>,
    /// Civ index (`Params::homes` order) -> its homeland's region id.
    pub homes: Vec<u16>,
    pub attempts: u32,
    pub report: Report,
}

// ------------------------------------------------------------------------------------------------
// Entry point
// ------------------------------------------------------------------------------------------------

/// Plans a world. Retries (the RNG running on) until the hard floors hold, at most
/// [`MAX_ATTEMPTS`] times, and else returns the attempt with the fewest violations.
pub fn generate(p: &Params, rng: &mut Rng) -> World {
    let mut best: Option<World> = None;
    let mut used = 0;
    for a in 1..=MAX_ATTEMPTS {
        used = a;
        let wd = attempt(p, rng);
        let v = wd.report.violations.len();
        if v == 0 {
            best = Some(wd);
            break;
        }
        if best.as_ref().map_or(true, |b| v < b.report.violations.len()) {
            best = Some(wd);
        }
    }
    let mut wd = best.expect("at least one attempt");
    wd.attempts = used;
    wd
}

// ------------------------------------------------------------------------------------------------
// The Shelf (docs/MAPGEN.md, "The Shelf"): the ice of the north edge
// ------------------------------------------------------------------------------------------------

/// The main continent's northernmost rows that are tundra and snow outside the homelands.
const NORTH_ROWS: i32 = 4;
/// How far south of the edge row a landfall reaches: `LANDFALL_REACH` rows; where that gives no two,
/// the first of these shares of the map's height (1 / this) that does.
const LANDFALL_REACH: i32 = 8;
const LANDFALL_FAR: [i32; 2] = [4, 3];
/// The closest a landfall comes to a planned city site, and to a planned capital (whose start may
/// move two steps), in plots.
const LANDFALL_SITE: i32 = 2;
const LANDFALL_CAPITAL: i32 = 4;

/// The plots of the Shelf, ascending: the whole north edge row, and at most two **landfalls**, each a
/// bridge of ice three plots wide from that row to the main continent, so that the edge row is a
/// road between them. A pair far apart (measured across the seam) and short is taken that shuts
/// nobody in: every planned city on the open sea stays on it, one on another ocean keeps an ocean, and
/// far shores keep the open sea all round. With no such pair, one landfall; with none, the row alone.
/// Draws nothing from the RNG.
pub fn shelf(wd: &World, ocean_min: i32) -> Vec<u32> {
    let (w, h) = (wd.w, wd.h);
    let row: Vec<usize> = (0..w).map(|x| wd.idx(x, h - 1)).filter(|&i| wd.land[i].is_water()).collect();
    let kind = |i: usize| (wd.region[i] != NO_REGION).then(|| wd.regions[wd.region[i] as usize].kind);
    let at = |i: usize| (i as i32 % w, i as i32 / w);
    let step = |a: usize, b: usize| chebw(w, at(a), at(b));
    let near = |i: usize| {
        let (x, y) = (i as i32 % w, i as i32 / w);
        (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (dx, dy))).filter_map(move |(dx, dy)| {
            let (nx, ny) = ((x + dx).rem_euclid(w), y + dy);
            ((dx, dy) != (0, 0) && ny >= 0 && ny < h).then(|| (ny * w + nx) as usize)
        })
    };
    let capitals: Vec<usize> = wd.regions.iter().filter_map(|r| r.capital).map(|c| c as usize).collect();
    let sites: Vec<usize> = wd.regions.iter().flat_map(|r| r.sites.iter()).map(|&s| s as usize).collect();
    // The northernmost land of a column within `reach` rows of the edge row.
    let coast = |x: i32, reach: i32| (h - reach..h - 1).rev().find(|&y| !wd.land[wd.idx(x, y)].is_water());
    // The landfall round column x: its ice. `mouths`: it may lie over a river's mouth.
    let landfall = |x: i32, reach: i32, mouths: bool| -> Option<Vec<usize>> {
        let foot = coast(x, reach)?;
        let shore = wd.idx(x, foot);
        if wd.land[shore] == Land::Peak || !kind(shore).is_some_and(|k| k.is_main()) {
            return None;
        }
        let mut ice = Vec::new();
        for cx in x - 1..=x + 1 {
            let y0 = coast(cx, reach).unwrap_or(foot).max(foot);
            ice.extend((y0 + 1..h - 1).map(|y| wd.idx(cx, y)));
        }
        let clear = ice.iter().all(|&i| {
            sites.iter().all(|&s| step(i, s) > LANDFALL_SITE)
                && capitals.iter().all(|&c| step(i, c) > LANDFALL_CAPITAL)
                // Not onto an island.
                && near(i).all(|j| {
                    wd.land[j].is_water() || (kind(j).is_some_and(|k| k.is_main()) && (mouths || wd.river_east[j] == 0 && wd.river_south[j] == 0))
                })
        });
        clear.then_some(ice)
    };
    // The bodies of water with `ice` on them: per plot its body (0 none), and each body's size.
    let bodies = |ice: &[usize]| {
        let mut body = vec![0usize; wd.land.len()];
        let mut size = vec![0i32];
        let mut frozen = vec![false; wd.land.len()];
        for &i in ice {
            frozen[i] = true;
        }
        for s in 0..wd.land.len() {
            if body[s] != 0 || frozen[s] || !wd.land[s].is_water() {
                continue;
            }
            let b = size.len();
            size.push(0);
            body[s] = b;
            let mut stack = vec![s];
            while let Some(i) = stack.pop() {
                size[b] += 1;
                for j in near(i) {
                    if body[j] == 0 && !frozen[j] && wd.land[j].is_water() {
                        body[j] = b;
                        stack.push(j);
                    }
                }
            }
        }
        (body, size)
    };
    // What a city site touches: the open sea (the south edge's), another ocean, or neither.
    let ports = |ice: &[usize]| -> (Vec<u8>, bool) {
        let (body, size) = bodies(ice);
        let open = body[0];
        let of = |s: usize| {
            near(s).filter(|&j| body[j] != 0).map(|j| if body[j] == open { 2 } else { (size[body[j]] >= ocean_min) as u8 }).max().unwrap_or(0)
        };
        let shores = (0..wd.land.len())
            .filter(|&i| !wd.land[i].is_water() && matches!(kind(i), Some(Kind::FarShore | Kind::Islet)))
            .all(|i| near(i).all(|j| body[j] == 0 || body[j] == open));
        (sites.iter().map(|&s| of(s)).collect(), shores)
    };
    let before = ports(&row);
    let fits = |falls: &[&Vec<usize>]| {
        let mut ice = row.clone();
        falls.iter().for_each(|f| ice.extend_from_slice(f));
        let after = ports(&ice);
        let ok = after.1 >= before.1 && sites.iter().zip(before.0.iter().zip(&after.0)).all(|(s, (b, a))| a >= b || (*a == 1 && !capitals.contains(s)));
        ok.then_some(ice)
    };
    let apart = |a: i32, b: i32| (b - a).min(w - (b - a));
    // Near the edge and off the rivers' mouths if two can be, else over them, else further south;
    // else one.
    let falls: Vec<Vec<(i32, Vec<usize>)>> =
        [LANDFALL_REACH, h / LANDFALL_FAR[0], h / LANDFALL_FAR[1]]
            .iter()
            .flat_map(|&reach| [(reach, false), (reach, true)])
            .map(|(reach, m)| (3..w - 3).filter_map(|x| landfall(x, reach, m).map(|i| (x, i))).collect())
            .collect();
    let two = |f: &Vec<(i32, Vec<usize>)>| {
        let mut pairs: Vec<(usize, usize)> = (0..f.len()).flat_map(|a| (a + 1..f.len()).map(move |b| (a, b))).collect();
        pairs.retain(|&(a, b)| apart(f[a].0, f[b].0) >= w / 6);
        // Far apart, and short: two columns nearer for a row less of ice.
        let rows = |k: usize| f[k].1.len() as i32 / 3;
        pairs.sort_by_key(|&(a, b)| (Reverse(apart(f[a].0, f[b].0) - 2 * (rows(a) + rows(b))), a, b));
        pairs.iter().find_map(|&(a, b)| fits(&[&f[a].1, &f[b].1]))
    };
    let mut ice = falls
        .iter()
        .find_map(two)
        .or_else(|| {
            falls.iter().find_map(|f| {
                let mut f: Vec<&Vec<usize>> = f.iter().map(|x| &x.1).collect();
                f.sort_by_key(|i| i.len());
                f.into_iter().find_map(|i| fits(&[i]))
            })
        })
        .unwrap_or_else(|| row.clone());
    ice.sort();
    ice.dedup();
    ice.into_iter().map(|i| i as u32).collect()
}

fn attempt(p: &Params, rng: &mut Rng) -> World {
    let mut g = Gen::new(p);
    g.sizes();
    g.choose_theme(rng);
    g.pre_basins(rng);
    g.homeland_sites(rng);
    g.edges_and_sites(rng);
    g.make_noise(rng);
    g.grow();
    g.cleanup();
    g.far_shores(rng);
    g.coastal();
    g.borders(rng);
    g.climate(rng);
    g.match_civs(rng);
    g.capitals_sites(rng);
    g.relief(rng);
    g.rivers(rng);
    g.ground_cover(rng);
    g.make_seas();
    g.floors();
    g.into_world()
}

// ------------------------------------------------------------------------------------------------
// Small helpers
// ------------------------------------------------------------------------------------------------

fn isqrt(v: i64) -> i64 {
    if v <= 0 {
        return 0;
    }
    let mut x = 1i64 << ((64 - v.leading_zeros()) / 2 + 1);
    loop {
        let y = (x + v / x) / 2;
        if y >= x {
            break;
        }
        x = y;
    }
    while x * x > v {
        x -= 1;
    }
    while (x + 1) * (x + 1) <= v {
        x += 1;
    }
    x
}

/// Uniform in `0..n` (0 when `n <= 1`, without drawing).
fn rnd(rng: &mut Rng, n: i32) -> i32 {
    if n <= 1 {
        return 0;
    }
    rng.get_i(n.min(65535), "marches")
}

/// Uniform in `lo..=hi`.
fn rrange(rng: &mut Rng, lo: i32, hi: i32) -> i32 {
    if hi <= lo {
        lo
    } else {
        lo + rnd(rng, hi - lo + 1)
    }
}

fn chance(rng: &mut Rng, pct: i32) -> bool {
    rnd(rng, 100) < pct
}

fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        let j = rnd(rng, i as i32 + 1) as usize;
        v.swap(i, j);
    }
}

fn d2(a: (i32, i32), b: (i32, i32)) -> i64 {
    let dx = (a.0 - b.0) as i64;
    let dy = (a.1 - b.1) as i64;
    dx * dx + dy * dy
}

fn cheb(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// Squared distance from `p` to the segment `a`-`b`.
fn seg_d2(p: (i32, i32), a: (i32, i32), b: (i32, i32)) -> i64 {
    let (dx, dy) = ((b.0 - a.0) as i64, (b.1 - a.1) as i64);
    let l2 = dx * dx + dy * dy;
    if l2 == 0 {
        return d2(p, a);
    }
    let t = (p.0 - a.0) as i64 * dx + (p.1 - a.1) as i64 * dy;
    if t <= 0 {
        d2(p, a)
    } else if t >= l2 {
        d2(p, b)
    } else {
        let cr = (p.0 - a.0) as i64 * dy - (p.1 - a.1) as i64 * dx;
        cr * cr / l2
    }
}

/// The key with the largest count (the first key on ties).
fn argmax(m: &BTreeMap<u16, u32>) -> Option<u16> {
    let mut best: Option<(u16, u32)> = None;
    for (&k, &v) in m {
        if best.map_or(true, |(_, bv)| v > bv) {
            best = Some((k, v));
        }
    }
    best.map(|(k, _)| k)
}

/// Weight of the squared distance from the site against the growth noise (40..360) when an
/// island grows.
const ISLAND_D2_WEIGHT: u32 = 24;

/// Drainage cost of entering the sea at a wet corner that is not a river mouth (about 8 edges
/// of average cost).
const MOUTH_ENTRY_COST: i64 = 8 * (10 + RIVER_NOISE as i64 / 2);

/// Drainage: per-edge noise (0..RIVER_NOISE, drawn once per corner edge) on a base cost of 10,
/// so that the cheapest way down wanders and rivers meander.
const RIVER_NOISE: i32 = 61;

/// Drainage: extra cost per edge of straight run already behind an edge that continues it.
const RIVER_STRAIGHT_COST: i64 = 6;
/// The longest straight run of river edges the drainage makes where anything else drains.
const RIVER_MAX_RUN: i64 = 6;

/// The longest straight run of river edges on any map (guaranteed: longer runs are cut).
pub const RIVER_RUN_LIMIT: usize = 7;

/// A pass's width: 1 for a quarter, 2 for half, 3 for a quarter.
fn pass_width(rng: &mut Rng) -> i32 {
    match rnd(rng, 4) {
        0 => 1,
        3 => 3,
        _ => 2,
    }
}

/// Share (%) of coastal homelands whose civ has no coast preference that get a coastal capital
/// by choice (the score makes a few more).
const CAPITAL_COAST_PCT: i32 = 45;

const D4: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const D8: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

/// Neighbours of a plot (on the map), as an iterator that owns its data.
struct Nb {
    a: [u32; 8],
    n: u8,
    k: u8,
}

impl Iterator for Nb {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        if self.k < self.n {
            let v = self.a[self.k as usize];
            self.k += 1;
            Some(v as usize)
        } else {
            None
        }
    }
}

fn nb(w: i32, h: i32, i: usize, dirs: &[(i32, i32)]) -> Nb {
    let (x, y) = ((i as i32) % w, (i as i32) / w);
    let mut r = Nb { a: [0; 8], n: 0, k: 0 };
    for &(dx, dy) in dirs {
        let (nx, ny) = (x + dx, y + dy);
        if nx >= 0 && ny >= 0 && nx < w && ny < h {
            r.a[r.n as usize] = (ny * w + nx) as u32;
            r.n += 1;
        }
    }
    r
}

/// Neighbours of a plot with x wrapping (column 0 next to column `w - 1`); y does not wrap.
/// A map under 3 columns wide has no distinct wrapped neighbours and falls back to [`nb`].
fn nbw(w: i32, h: i32, i: usize, dirs: &[(i32, i32)]) -> Nb {
    if w < 3 {
        return nb(w, h, i, dirs);
    }
    let (x, y) = ((i as i32) % w, (i as i32) / w);
    let mut r = Nb { a: [0; 8], n: 0, k: 0 };
    for &(dx, dy) in dirs {
        let (nx, ny) = ((x + dx).rem_euclid(w), y + dy);
        if ny >= 0 && ny < h {
            r.a[r.n as usize] = (ny * w + nx) as u32;
            r.n += 1;
        }
    }
    r
}

/// Column distance with x wrapping on a map `w` wide.
fn dxw(w: i32, a: i32, b: i32) -> i32 {
    let d = (a - b).abs();
    d.min(w - d)
}

/// Squared distance with x wrapping.
fn d2w(w: i32, a: (i32, i32), b: (i32, i32)) -> i64 {
    let dx = dxw(w, a.0, b.0) as i64;
    let dy = (a.1 - b.1) as i64;
    dx * dx + dy * dy
}

/// Chebyshev distance with x wrapping.
fn chebw(w: i32, a: (i32, i32), b: (i32, i32)) -> i32 {
    dxw(w, a.0, b.0).max((a.1 - b.1).abs())
}

/// 0..1024 smoothstep of `f / c`.
fn smooth(f: i32, c: i32) -> i64 {
    let t = (f as i64) * 1024 / c.max(1) as i64;
    t * t * (3 * 1024 - 2 * t) / (1024 * 1024)
}

/// Value noise 0..1000: a random lattice of cell `cell`, smoothstep-bilinear in between.
fn value_noise(w: i32, h: i32, cell: i32, rng: &mut Rng) -> Vec<i32> {
    let c = cell.max(1);
    let (ox, oy) = (rnd(rng, c), rnd(rng, c));
    let gw = (w + c) / c + 2;
    let gh = (h + c) / c + 2;
    let lat: Vec<i64> = (0..gw * gh).map(|_| rnd(rng, 1001) as i64).collect();
    let mut out = vec![0; (w.max(0) * h.max(0)) as usize];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x + ox, y + oy);
            let (gx, gy) = (px / c, py / c);
            let sx = smooth(px % c, c);
            let sy = smooth(py % c, c);
            let v = |xx: i32, yy: i32| lat[(yy * gw + xx) as usize];
            let a = v(gx, gy) * (1024 - sx) + v(gx + 1, gy) * sx;
            let b = v(gx, gy + 1) * (1024 - sx) + v(gx + 1, gy + 1) * sx;
            out[(y * w + x) as usize] = ((a * (1024 - sy) + b * sy) / (1024 * 1024)) as i32;
        }
    }
    out
}

/// Two octaves of value noise, 0..1000, stretched back to the full range.
fn field(w: i32, h: i32, cell: i32, rng: &mut Rng) -> Vec<i32> {
    let a = value_noise(w, h, cell, rng);
    let b = value_noise(w, h, (cell / 2).max(2), rng);
    let mut v: Vec<i32> = a.iter().zip(&b).map(|(x, y)| (2 * x + y) / 3).collect();
    if v.is_empty() {
        return v;
    }
    let lo = *v.iter().min().unwrap_or(&0);
    let hi = *v.iter().max().unwrap_or(&1000);
    let span = (hi - lo).max(1);
    for x in v.iter_mut() {
        *x = (*x - lo) * 1000 / span;
    }
    v
}

struct Line {
    a: (i64, i64),
    b: (i64, i64),
    len2: i64,
}

impl Line {
    fn new(a: (i32, i32), b: (i32, i32)) -> Line {
        let a = (a.0 as i64, a.1 as i64);
        let b = (b.0 as i64, b.1 as i64);
        let len2 = ((b.0 - a.0).pow(2) + (b.1 - a.1).pow(2)).max(1);
        Line { a, b, len2 }
    }
    fn cross(&self, x: i32, y: i32) -> i64 {
        (self.b.0 - self.a.0) * (y as i64 - self.a.1) - (self.b.1 - self.a.1) * (x as i64 - self.a.0)
    }
    fn sgn(&self, x: i32, y: i32) -> i8 {
        self.cross(x, y).signum() as i8
    }
    /// Within distance `d` of the line.
    fn within(&self, x: i32, y: i32, d: i64) -> bool {
        let c = self.cross(x, y);
        c * c <= d * d * self.len2
    }
    fn dist(&self, x: i32, y: i32) -> i64 {
        let c = self.cross(x, y);
        isqrt(c * c / self.len2)
    }
    fn along(&self, x: i32, y: i32) -> i64 {
        ((x as i64 - self.a.0) * (self.b.0 - self.a.0) + (y as i64 - self.a.1) * (self.b.1 - self.a.1))
            / isqrt(self.len2).max(1)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EdgeType {
    Touch,
    Land,
    Sea,
}

#[derive(Clone, Copy, Debug)]
struct HEdge {
    a: usize,
    b: usize,
    gap: i32,
    t: EdgeType,
}

// ------------------------------------------------------------------------------------------------
// The generator: one attempt
// ------------------------------------------------------------------------------------------------

struct Gen<'a> {
    p: &'a Params,
    w: i32,
    h: i32,
    np: usize,
    n: usize,
    zx0: i32,
    zy0: i32,
    zx1: i32,
    zy1: i32,
    hb: i32,
    rh: i32,
    land_target: i32,
    /// The continent ellipse the sites are placed in: centre and semi-axes in tenths of a plot.
    ell: ((i32, i32), i64, i64),
    crowded: bool,
    theme: Theme,
    line: Option<Line>,
    land: Vec<Land>,
    region: Vec<u16>,
    regions: Vec<Region>,
    /// Homeland index -> region id.
    homelands: Vec<u16>,
    hsites: Vec<(i32, i32)>,
    hedges: Vec<HEdge>,
    borders: Vec<Border>,
    cost: Vec<i32>,
    moist: Vec<i32>,
    lat_row: Vec<i32>,
    big_water: Vec<bool>,
    /// Each region's natural biome by the full climate (a homeland's own biome is milder).
    nat: Vec<Biome>,
    protect: Vec<bool>,
    pass: Vec<bool>,
    river_east: Vec<u8>,
    river_south: Vec<u8>,
    ground: Vec<Ground>,
    cover: Vec<Cover>,
    sea: Vec<u16>,
    seas: Vec<SeaPlan>,
    homes: Vec<u16>,
    report: Report,
}

impl<'a> Gen<'a> {
    fn new(p: &'a Params) -> Gen<'a> {
        let w = p.w.max(1);
        let h = p.h.max(1);
        let np = (w * h) as usize;
        Gen {
            p,
            w,
            h,
            np,
            n: p.homes.len().max(1),
            zx0: 0,
            zy0: 0,
            zx1: w - 1,
            zy1: h - 1,
            hb: 36,
            rh: 3,
            land_target: 0,
            ell: ((0, 0), 10, 10),
            crowded: false,
            theme: Theme::Heartland,
            line: None,
            land: vec![Land::Ocean; np],
            region: vec![NO_REGION; np],
            regions: Vec::new(),
            homelands: Vec::new(),
            hsites: Vec::new(),
            hedges: Vec::new(),
            borders: Vec::new(),
            cost: vec![100; np],
            moist: vec![50; np],
            lat_row: vec![50; h as usize],
            big_water: vec![false; np],
            nat: Vec::new(),
            protect: vec![false; np],
            pass: vec![false; np],
            river_east: vec![0; np],
            river_south: vec![0; np],
            ground: vec![Ground::Grass; np],
            cover: vec![Cover::None; np],
            sea: vec![NO_SEA; np],
            seas: Vec::new(),
            homes: Vec::new(),
            report: Report::default(),
        }
    }

    // ---- grid ----

    fn xy(&self, i: usize) -> (i32, i32) {
        ((i as i32) % self.w, (i as i32) / self.w)
    }
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            Some((y * self.w + x) as usize)
        } else {
            None
        }
    }
    /// Distance from the nearest of the four map edges (the main continent's limit).
    fn edge_dist(&self, i: usize) -> i32 {
        let (x, y) = self.xy(i);
        x.min(y).min(self.w - 1 - x).min(self.h - 1 - y)
    }
    /// Distance from the north or the south edge, whichever is nearer (the map wraps east-west).
    fn ns_dist(&self, i: usize) -> i32 {
        let y = (i as i32) / self.w;
        y.min(self.h - 1 - y)
    }
    /// Off the two seam columns (0 and `w - 1`), where far shores and islets may lie.
    fn off_seam(&self, i: usize) -> bool {
        let x = (i as i32) % self.w;
        x >= 1 && x <= self.w - 2
    }
    fn n4(&self, i: usize) -> Nb {
        nb(self.w, self.h, i, &D4)
    }
    fn n8(&self, i: usize) -> Nb {
        nb(self.w, self.h, i, &D8)
    }
    /// 8 neighbours with x wrapping: for the passes over water.
    fn n8w(&self, i: usize) -> Nb {
        nbw(self.w, self.h, i, &D8)
    }
    /// The plot at `(x, y)` with x wrapping (`None` off the north or south edge).
    fn at_w(&self, x: i32, y: i32) -> Option<usize> {
        if y >= 0 && y < self.h {
            Some((y * self.w + x.rem_euclid(self.w)) as usize)
        } else {
            None
        }
    }
    fn is_land(&self, i: usize) -> bool {
        self.land[i] != Land::Ocean
    }
    fn hab(&self, i: usize) -> bool {
        self.land[i].habitable()
    }
    fn kind_of(&self, i: usize) -> Option<Kind> {
        let r = self.region[i];
        if r == NO_REGION {
            None
        } else {
            Some(self.regions[r as usize].kind)
        }
    }
    fn land_region(&self, i: usize) -> Option<u16> {
        let r = self.region[i];
        if r != NO_REGION && self.is_land(i) && self.regions[r as usize].kind.is_land() {
            Some(r)
        } else {
            None
        }
    }
    fn add_region(&mut self, kind: Kind, seed: (i32, i32), budget: i32) -> u16 {
        let id = self.regions.len() as u16;
        let mut r = Region::new(kind, seed, budget);
        if let Some(l) = &self.line {
            r.side = l.sgn(seed.0, seed.1);
        }
        self.regions.push(r);
        id
    }
    fn zone_centre(&self) -> (i32, i32) {
        ((self.zx0 + self.zx1) / 2, (self.zy0 + self.zy1) / 2)
    }
    fn zone_w(&self) -> i32 {
        self.zx1 - self.zx0 + 1
    }
    fn zone_h(&self) -> i32 {
        self.zy1 - self.zy0 + 1
    }
    fn radius_of(budget: i32) -> i32 {
        isqrt(budget.max(1) as i64 * 100 / 314).max(1) as i32
    }
    fn planned_land(&self) -> i32 {
        self.regions.iter().filter(|r| r.kind.is_land()).map(|r| r.budget as i32).sum()
    }
    fn recount(&mut self) {
        for r in self.regions.iter_mut() {
            r.plots = 0;
            r.habitable = 0;
        }
        for i in 0..self.np {
            let r = self.region[i];
            if r == NO_REGION {
                continue;
            }
            let land = self.land[i];
            let reg = &mut self.regions[r as usize];
            if reg.kind.is_land() {
                if land != Land::Ocean {
                    reg.plots += 1;
                    if land.habitable() {
                        reg.habitable += 1;
                    }
                }
            } else if land == Land::Ocean {
                reg.plots += 1;
            }
        }
    }
    fn plots_of(&self) -> Vec<Vec<usize>> {
        let mut v = vec![Vec::new(); self.regions.len()];
        for i in 0..self.np {
            let r = self.region[i];
            if r != NO_REGION {
                let k = self.regions[r as usize].kind;
                if k.is_land() == self.is_land(i) {
                    v[r as usize].push(i);
                }
            }
        }
        v
    }

    // ---- stage 0: sizes ----

    fn sizes(&mut self) {
        let ins = 6.min((self.w - 1) / 2).min((self.h - 1) / 2).max(0);
        self.zx0 = ins;
        self.zx1 = self.w - 1 - ins;
        self.zy0 = ins;
        self.zy1 = self.h - 1 - ins;
        let za = (self.zone_w() * self.zone_h()).max(1);
        let cell = za / self.n as i32;
        self.crowded = cell < 110;
        self.hb = if self.crowded { (cell * 45 / 100).max(10) } else { (cell * 30 / 100).clamp(36, 90) };
        self.rh = Self::radius_of(self.hb);
        let f = match self.p.sea_level {
            x if x < 0 => 68,
            0 => 58,
            _ => 48,
        };
        self.land_target = za * f / 100;
        // Sites go in an ellipse of the zone's proportions whose area is the land target at 80%
        // fill, so that the continent is compact and the open ocean around it has room.
        let (zw, zh) = (self.zone_w() as i64, self.zone_h() as i64);
        let want = self.land_target as i64 * 100 / 80;
        let full = (314 * zw * zh / 4 / 100).max(1);
        let s1000 = isqrt(want * 1_000_000 / full).clamp(300, 1150);
        self.ell = (self.zone_centre(), zw * 5 * s1000 / 1000, zh * 5 * s1000 / 1000);
    }

    /// Inside the zone and the continent ellipse.
    fn in_site_area(&self, x: i32, y: i32) -> bool {
        if x < self.zx0 || x > self.zx1 || y < self.zy0 || y > self.zy1 {
            return false;
        }
        let ((cx, cy), a, b) = self.ell;
        let (dx, dy) = ((x - cx) as i64 * 10, (y - cy) as i64 * 10);
        (dx * b).pow(2) + (dy * a).pow(2) <= (a * b).pow(2)
    }

    // ---- stage 1: theme ----

    fn choose_theme(&mut self, rng: &mut Rng) {
        let n = self.n;
        let mut opts = vec![(Theme::Heartland, 30)];
        if n >= 3 {
            opts.push((Theme::InnerSea, 25));
        }
        if n >= 4 {
            opts.push((Theme::Spine, 20));
            opts.push((Theme::TwinLands, 25));
        }
        let total: i32 = opts.iter().map(|o| o.1).sum();
        let mut r = rnd(rng, total);
        self.theme = Theme::Heartland;
        for (t, wgt) in opts {
            if r < wgt {
                self.theme = t;
                break;
            }
            r -= wgt;
        }
        if matches!(self.theme, Theme::Spine | Theme::TwinLands) {
            let (zw, zh) = (self.zone_w(), self.zone_h());
            let (cx, cy) = self.zone_centre();
            let cx = cx + rrange(rng, -zw / 10, zw / 10);
            let cy = cy + rrange(rng, -zh / 10, zh / 10);
            if zw >= zh {
                let t0 = rrange(rng, -zw / 12, zw / 12);
                let t1 = rrange(rng, -zw / 12, zw / 12);
                self.line = Some(Line::new((cx + t0, 0), (cx + t1, self.h - 1)));
            } else {
                let t0 = rrange(rng, -zh / 12, zh / 12);
                let t1 = rrange(rng, -zh / 12, zh / 12);
                self.line = Some(Line::new((0, cy + t0), (self.w - 1, cy + t1)));
            }
        }
        self.report.theme = Some(self.theme);
    }

    /// TwinLands' channel basins and InnerSea's basin sites.
    fn pre_basins(&mut self, rng: &mut Rng) {
        let st = self.p.sea_target.max(4);
        match self.theme {
            Theme::TwinLands => {
                let seg = 6 + rnd(rng, 2) as i64;
                let mut groups: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
                let line = self.line.as_ref().expect("twin lands line");
                let mut amin = i64::MAX;
                for i in 0..self.np {
                    let (x, y) = self.xy(i);
                    if line.within(x, y, 1) {
                        amin = amin.min(line.along(x, y));
                    }
                }
                for i in 0..self.np {
                    let (x, y) = self.xy(i);
                    if line.within(x, y, 1) {
                        groups.entry((line.along(x, y) - amin) / seg).or_default().push(i);
                    }
                }
                for (_, plots) in groups {
                    let (mut sx, mut sy) = (0i64, 0i64);
                    for &i in &plots {
                        let (x, y) = self.xy(i);
                        sx += x as i64;
                        sy += y as i64;
                    }
                    let c = plots.len().max(1) as i64;
                    let seed = ((sx / c) as i32, (sy / c) as i32);
                    let id = self.add_region(Kind::Basin, seed, st.max(plots.len() as i32));
                    self.regions[id as usize].side = 0;
                    for i in plots {
                        self.region[i] = id;
                    }
                }
            }
            Theme::InnerSea => {
                let (cx, cy) = self.zone_centre();
                let cx = cx + rrange(rng, -self.zone_w() / 10, self.zone_w() / 10);
                let cy = cy + rrange(rng, -self.zone_h() / 10, self.zone_h() / 10);
                const OFF: [(i32, i32); 8] = [(4, 0), (3, 3), (0, 4), (-3, 3), (-4, 0), (-3, -3), (0, -4), (3, -3)];
                let k = 2 + rnd(rng, 2) as usize;
                let d0 = rnd(rng, 8) as usize;
                for j in 0..k {
                    let o = OFF[(d0 + j * 8 / k) % 8];
                    let s = ((cx + o.0).clamp(0, self.w - 1), (cy + o.1).clamp(0, self.h - 1));
                    self.add_region(Kind::Basin, s, st);
                }
            }
            _ => {}
        }
    }

    // ---- stage 2: sites ----

    fn home_ok(&self, x: i32, y: i32, side: i8, clear: i32, basins: &[(i32, i32)]) -> bool {
        match self.theme {
            Theme::TwinLands => {
                let l = self.line.as_ref().expect("line");
                l.sgn(x, y) == side && !l.within(x, y, clear as i64)
            }
            Theme::InnerSea => basins.iter().all(|&b| d2((x, y), b) >= (clear as i64).pow(2)),
            _ => true,
        }
    }

    fn homeland_sites(&mut self, rng: &mut Rng) {
        let n = self.n;
        let basins: Vec<(i32, i32)> =
            self.regions.iter().filter(|r| r.kind == Kind::Basin).map(|r| r.seed).collect();
        let mut chosen: Vec<(i32, i32)> = Vec::new();
        for _shrink in 0..14 {
            let clear = self.rh + 3;
            let mut best: Option<(i64, Vec<(i32, i32)>)> = None;
            for _run in 0..8 {
                let na = if rnd(rng, 2) == 0 { n / 2 } else { n - n / 2 };
                let first_side: i8 = if rnd(rng, 2) == 0 { 1 } else { -1 };
                let mut s: Vec<(i32, i32)> = Vec::new();
                for k in 0..n {
                    let side = if k < na { first_side } else { -first_side };
                    let mut cand: Option<(i64, (i32, i32))> = None;
                    let (mut valid, mut tries) = (0, 0);
                    while valid < 40 && tries < 400 {
                        tries += 1;
                        let x = rrange(rng, self.zx0, self.zx1);
                        let y = rrange(rng, self.zy0, self.zy1);
                        if !self.in_site_area(x, y) || !self.home_ok(x, y, side, clear, &basins) {
                            continue;
                        }
                        valid += 1;
                        let md = s.iter().map(|&o| d2(o, (x, y))).min().unwrap_or(i64::MAX);
                        if cand.map_or(true, |(b, _)| md > b) {
                            cand = Some((md, (x, y)));
                        }
                    }
                    if cand.is_none() {
                        for _ in 0..40 {
                            let x = rrange(rng, self.zx0, self.zx1);
                            let y = rrange(rng, self.zy0, self.zy1);
                            let md = s.iter().map(|&o| d2(o, (x, y))).min().unwrap_or(i64::MAX);
                            if cand.map_or(true, |(b, _)| md > b) {
                                cand = Some((md, (x, y)));
                            }
                        }
                    }
                    s.push(cand.map(|c| c.1).unwrap_or((self.zx0, self.zy0)));
                }
                let mut md = i64::MAX;
                for i in 0..n {
                    for j in i + 1..n {
                        md = md.min(d2(s[i], s[j]));
                    }
                }
                if best.as_ref().map_or(true, |(b, _)| md > *b) {
                    best = Some((md, s));
                }
            }
            let (md, s) = best.expect("runs");
            chosen = s;
            let need = (2 * self.rh + 1) as i64;
            if n < 2 || md >= need * need || self.hb <= 10 {
                break;
            }
            self.hb = (self.hb * 9 / 10).max(10);
            self.rh = Self::radius_of(self.hb);
        }
        for &s in &chosen {
            let id = self.add_region(Kind::Homeland, s, self.hb);
            self.homelands.push(id);
        }
        self.hsites = chosen;
        self.report.hb = self.hb as u32;
    }

    fn edges_and_sites(&mut self, rng: &mut Rng) {
        let n = self.n;
        let s = self.hsites.clone();
        let side: Vec<i8> = self.homelands.iter().map(|&r| self.regions[r as usize].side).collect();
        let twin = self.theme == Theme::TwinLands;
        // Gabriel graph (TwinLands: of each side).
        for i in 0..n {
            for j in i + 1..n {
                if twin && side[i] != side[j] {
                    continue;
                }
                let dij = d2(s[i], s[j]);
                let blocked =
                    (0..n).any(|k| k != i && k != j && (!twin || side[k] == side[i]) && d2(s[i], s[k]) + d2(s[j], s[k]) < dij);
                if !blocked {
                    let gap = isqrt(dij) as i32 - 2 * self.rh;
                    let t = if gap <= 2 { EdgeType::Touch } else { EdgeType::Land };
                    self.hedges.push(HEdge { a: i, b: j, gap, t });
                }
            }
        }
        // Sea edges.
        let mut target = match self.p.sea_level {
            x if x < 0 => n / 4,
            0 => n / 2,
            _ => 3 * n / 4,
        } as i32;
        if self.theme == Theme::InnerSea {
            target -= (n / 4) as i32;
        }
        let zc = self.zone_centre();
        let mut cands: Vec<(i64, usize)> = Vec::new();
        for (k, e) in self.hedges.iter().enumerate() {
            if e.t == EdgeType::Land {
                let mid = ((s[e.a].0 + s[e.b].0) / 2, (s[e.a].1 + s[e.b].1) / 2);
                let score = e.gap as i64 * 8 + isqrt(d2(mid, zc)) * 6 + rnd(rng, 40) as i64;
                cands.push((-score, k));
            }
        }
        cands.sort();
        let base_comps = self.edge_components();
        let mut made = 0;
        for &(_, k) in &cands {
            if made >= target {
                break;
            }
            self.hedges[k].t = EdgeType::Sea;
            if self.edge_components() > base_comps || !self.degrees_ok() {
                self.hedges[k].t = EdgeType::Land;
            } else {
                made += 1;
            }
        }
        // March and basin sites.
        let st = self.p.sea_target.max(4);
        for k in 0..self.hedges.len() {
            let e = self.hedges[k];
            let mid = ((s[e.a].0 + s[e.b].0) / 2, (s[e.a].1 + s[e.b].1) / 2);
            match e.t {
                EdgeType::Touch => self.report.touching += 1,
                EdgeType::Land => {
                    if e.gap <= self.p.march_reach {
                        self.report.hot += 1;
                    } else {
                        self.report.wide += 1;
                    }
                    if self.crowded && self.planned_land() >= self.land_target {
                        continue;
                    }
                    let m = (mid.0 + rrange(rng, -1, 1), mid.1 + rrange(rng, -1, 1));
                    let Some(pi) = self.at(m.0, m.1) else { continue };
                    if self.region[pi] != NO_REGION || self.edge_dist(pi) < 2 {
                        continue;
                    }
                    let id = self.add_region(Kind::March, m, (e.gap * 6).clamp(14, 60));
                    let r = &mut self.regions[id as usize];
                    r.between = Some((self.homelands[e.a], self.homelands[e.b]));
                    r.hot = e.gap <= self.p.march_reach;
                }
                EdgeType::Sea => {
                    self.report.sea_edges += 1;
                    let Some(pi) = self.at(mid.0, mid.1) else { continue };
                    if self.region[pi] != NO_REGION {
                        continue;
                    }
                    let id = self.add_region(Kind::Basin, mid, (e.gap * 7).clamp(st * 3 / 4, st * 2));
                    self.regions[id as usize].between = Some((self.homelands[e.a], self.homelands[e.b]));
                }
            }
        }
        // Homelands grow a little past the budget where a shared ridge will take plots.
        for e in self.hedges.clone() {
            if e.t == EdgeType::Touch {
                for h in [e.a, e.b] {
                    let r = self.homelands[h] as usize;
                    self.regions[r].budget += (self.rh as u32 + 1) / 2 + 1;
                }
            }
        }
        self.wilds_sites();
    }

    /// Components of the homeland graph over land and touching edges.
    fn edge_components(&self) -> usize {
        let n = self.n;
        let mut uf: Vec<usize> = (0..n).collect();
        fn find(uf: &mut [usize], x: usize) -> usize {
            let mut x = x;
            while uf[x] != x {
                uf[x] = uf[uf[x]];
                x = uf[x];
            }
            x
        }
        for e in &self.hedges {
            if e.t != EdgeType::Sea {
                let (a, b) = (find(&mut uf, e.a), find(&mut uf, e.b));
                uf[a] = b;
            }
        }
        (0..n).filter(|&i| find(&mut uf, i) == i).count()
    }

    fn degrees_ok(&self) -> bool {
        let mut tot = vec![0; self.n];
        let mut land = vec![0; self.n];
        for e in &self.hedges {
            for v in [e.a, e.b] {
                tot[v] += 1;
                if e.t != EdgeType::Sea {
                    land[v] += 1;
                }
            }
        }
        (0..self.n).all(|v| tot[v] == 0 || land[v] >= if tot[v] >= 3 { 2 } else { 1 })
    }

    /// Wilds fill what is left of the zone: repeatedly the site with the largest clearance from
    /// all sites so far, while that clearance is 5+ and the planned land under the target.
    fn wilds_sites(&mut self) {
        for _ in 0..200 {
            if self.planned_land() >= self.land_target {
                break;
            }
            let sites: Vec<((i32, i32), i64)> = self
                .regions
                .iter()
                .map(|r| (r.seed, Self::radius_of(r.budget as i32) as i64))
                .collect();
            let mut best: Option<(i64, (i32, i32))> = None;
            for y in self.zy0..=self.zy1 {
                for x in self.zx0..=self.zx1 {
                    if !self.in_site_area(x, y) {
                        continue;
                    }
                    let mut c = i64::MAX;
                    for &(s, r) in &sites {
                        c = c.min(isqrt(d2(s, (x, y))) - r);
                    }
                    if let Some(l) = &self.line {
                        if self.theme == Theme::TwinLands {
                            c = c.min(l.dist(x, y) - 1);
                        }
                    }
                    if best.map_or(true, |(b, _)| c > b) {
                        best = Some((c, (x, y)));
                    }
                }
            }
            let Some((c, s)) = best else { break };
            if c < 5 {
                break;
            }
            let Some(pi) = self.at(s.0, s.1) else { break };
            if self.region[pi] != NO_REGION {
                break;
            }
            self.add_region(Kind::Wilds, s, ((c * c * 2) as i32).clamp(20, 70));
        }
    }

    // ---- stage 3: growth ----

    fn make_noise(&mut self, rng: &mut Rng) {
        let f = field(self.w, self.h, 4, rng);
        self.cost = f.iter().map(|&v| 40 + v * 3 / 10 + rnd(rng, 20)).collect();
    }

    fn can_claim(&self, r: u16, i: usize) -> bool {
        !self.regions[r as usize].kind.is_land() || self.edge_dist(i) >= 2
    }

    fn grow(&mut self) {
        let nr = self.regions.len();
        let mut count = vec![0u32; nr];
        // Regions reach their budgets at about the same time; homelands a little sooner, so that
        // a crowded map squeezes its marches and wilds rather than its homelands.
        let speed: Vec<u64> = self
            .regions
            .iter()
            .map(|r| {
                let s = isqrt(r.budget.max(1) as i64 * 64).max(1) as u64;
                if r.kind == Kind::Homeland {
                    s * 5 / 4
                } else {
                    s
                }
            })
            .collect();
        let mut heap: BinaryHeap<Reverse<(u64, u32, u16, u32)>> = BinaryHeap::new();
        for i in 0..self.np {
            let r = self.region[i];
            if r != NO_REGION {
                count[r as usize] += 1;
            }
        }
        for i in 0..self.np {
            let r = self.region[i];
            if r != NO_REGION {
                for j in self.n4(i) {
                    if self.region[j] == NO_REGION {
                        let a = self.cost[j] as u32;
                        heap.push(Reverse((a as u64 * 4096 / speed[r as usize], j as u32, r, a)));
                    }
                }
            }
        }
        for id in 0..nr {
            if count[id] > 0 {
                continue;
            }
            let s = self.regions[id].seed;
            if let Some(pi) = self.at(s.0, s.1) {
                if self.region[pi] == NO_REGION && self.can_claim(id as u16, pi) {
                    heap.push(Reverse((0, pi as u32, id as u16, 0)));
                }
            }
        }
        while let Some(Reverse((_, i, r, acc))) = heap.pop() {
            let (i, ru) = (i as usize, r as usize);
            if self.region[i] != NO_REGION || count[ru] >= self.regions[ru].budget || !self.can_claim(r, i) {
                continue;
            }
            self.region[i] = r;
            count[ru] += 1;
            for j in self.n4(i) {
                if self.region[j] == NO_REGION {
                    let a = acc + self.cost[j] as u32;
                    heap.push(Reverse((a as u64 * 4096 / speed[ru], j as u32, r, a)));
                }
            }
        }
        for i in 0..self.np {
            self.land[i] = match self.kind_of(i) {
                Some(k) if k.is_land() => Land::Flat,
                _ => Land::Ocean,
            };
        }
    }

    fn set_water(&mut self, i: usize) {
        self.land[i] = Land::Ocean;
        let mut b = NO_REGION;
        for j in self.n8(i) {
            if self.kind_of(j) == Some(Kind::Basin) && !self.is_land(j) {
                b = self.region[j];
                break;
            }
        }
        self.region[i] = b;
    }

    /// Closes the narrow channels the growth leaves between neighbouring regions (a closing of
    /// radius 2 of the main land, planned seas kept open): the closed plots go to the nearest
    /// March or Wilds region, or to a homeland when none is near.
    fn close_gaps(&mut self) {
        const R: i32 = 2;
        let np = self.np;
        let mut dist = vec![i32::MAX; np];
        let mut q = VecDeque::new();
        for i in 0..np {
            if self.land_region(i).map_or(false, |r| self.regions[r as usize].kind.is_main()) {
                dist[i] = 0;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            if dist[i] >= R {
                continue;
            }
            for j in self.n8(i) {
                if dist[j] == i32::MAX {
                    dist[j] = dist[i] + 1;
                    q.push_back(j);
                }
            }
        }
        let dil = |i: usize, g: &Gen| dist[i] <= R && g.kind_of(i) != Some(Kind::Basin);
        let mut fill = vec![false; np];
        for i in 0..np {
            if self.region[i] != NO_REGION || self.edge_dist(i) < 2 || dist[i] > R {
                continue;
            }
            let (x, y) = self.xy(i);
            let mut ok = true;
            'w: for dy in -R..=R {
                for dx in -R..=R {
                    match self.at(x + dx, y + dy) {
                        Some(j) if dil(j, self) => {}
                        _ => {
                            ok = false;
                            break 'w;
                        }
                    }
                }
            }
            fill[i] = ok;
        }
        // Hand them out: marches and wilds first, homelands two steps later.
        let mut heap: BinaryHeap<Reverse<(i32, u32, u16)>> = BinaryHeap::new();
        for i in 0..np {
            if let Some(r) = self.land_region(i) {
                let k = self.regions[r as usize].kind;
                if k.is_main() {
                    heap.push(Reverse((if k == Kind::Homeland { 2 } else { 0 }, i as u32, r)));
                }
            }
        }
        self.recount();
        let mut count: Vec<u32> = self.regions.iter().map(|r| r.plots).collect();
        let mut done = vec![false; np];
        // What a full March would take beyond its cap goes to a Wilds instead.
        let mut overflow = vec![false; np];
        while let Some(Reverse((d, i, r))) = heap.pop() {
            let i = i as usize;
            if done[i] {
                continue;
            }
            done[i] = true;
            if fill[i] {
                // Past the cap the flood goes on in the March's name (so no homeland takes
                // those plots), and the overflow goes to a Wilds below.
                if count[r as usize] >= self.march_cap(r) {
                    overflow[i] = true;
                } else {
                    self.region[i] = r;
                    self.land[i] = Land::Flat;
                    count[r as usize] += 1;
                }
            }
            for j in self.n4(i) {
                if fill[j] && !done[j] {
                    heap.push(Reverse((d + 1, j as u32, r)));
                }
            }
        }
        let mut q = VecDeque::new();
        for i in 0..np {
            if self.land_region(i).map_or(false, |r| self.regions[r as usize].kind == Kind::Wilds) {
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            let r = self.region[i];
            for j in self.n4(i) {
                if overflow[j] {
                    overflow[j] = false;
                    self.region[j] = r;
                    self.land[j] = Land::Flat;
                    q.push_back(j);
                }
            }
        }
        // No Wilds next to it: a new Wilds (bits under 4 plots stay water).
        for s0 in 0..np {
            if !overflow[s0] {
                continue;
            }
            let mut comp = vec![s0];
            overflow[s0] = false;
            let mut k = 0;
            while k < comp.len() {
                let i = comp[k];
                k += 1;
                for j in self.n4(i) {
                    if overflow[j] {
                        overflow[j] = false;
                        comp.push(j);
                    }
                }
            }
            if comp.len() >= 4 {
                let id = self.add_region(Kind::Wilds, self.xy(comp[0]), comp.len() as i32);
                for i in comp {
                    self.region[i] = id;
                    self.land[i] = Land::Flat;
                }
            }
        }
    }

    /// The most plots a March may end with: max(90, 3/2 of its budget); no cap for other kinds.
    fn march_cap(&self, r: u16) -> u32 {
        let reg = &self.regions[r as usize];
        if reg.kind == Kind::March {
            (reg.budget * 3 / 2).max(90)
        } else {
            u32::MAX
        }
    }

    fn cleanup(&mut self) {
        let np = self.np;
        self.close_gaps();
        // Unclaimed plots: open ocean when connected to the map edge, else pockets.
        let mut seen = vec![false; np];
        let mut q = VecDeque::new();
        for i in 0..np {
            if self.region[i] == NO_REGION && self.edge_dist(i) == 0 {
                seen[i] = true;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            for j in self.n8(i) {
                if !seen[j] && self.region[j] == NO_REGION {
                    seen[j] = true;
                    q.push_back(j);
                }
            }
        }
        for s in 0..np {
            if seen[s] || self.region[s] != NO_REGION {
                continue;
            }
            let mut comp = vec![s];
            seen[s] = true;
            let mut k = 0;
            while k < comp.len() {
                let i = comp[k];
                k += 1;
                for j in self.n8(i) {
                    if !seen[j] && self.region[j] == NO_REGION {
                        seen[j] = true;
                        comp.push(j);
                    }
                }
            }
            let mut basins: BTreeMap<u16, u32> = BTreeMap::new();
            let mut lands: BTreeMap<u16, u32> = BTreeMap::new();
            for &i in &comp {
                for j in self.n8(i) {
                    let r = self.region[j];
                    if r == NO_REGION {
                        continue;
                    }
                    match self.regions[r as usize].kind {
                        Kind::Basin => *basins.entry(r).or_insert(0) += 1,
                        k if k.is_main() => *lands.entry(r).or_insert(0) += 1,
                        _ => {}
                    }
                }
            }
            if lands.is_empty() {
                // Enclosed by planned seas alone: part of them.
                if let Some(b) = argmax(&basins) {
                    for i in comp {
                        self.region[i] = b;
                    }
                }
                continue;
            }
            if comp.len() <= 12 {
                let pref = |k: Kind| match k {
                    Kind::Wilds => 3,
                    Kind::March => 2,
                    _ => 1,
                };
                self.recount();
                let mut best: Option<(i32, u32, u16)> = None;
                let mut skipped = false;
                for (&r, &c) in &lands {
                    if self.regions[r as usize].plots + comp.len() as u32 > self.march_cap(r) {
                        skipped = true;
                        continue;
                    }
                    let key = (pref(self.regions[r as usize].kind), c, r);
                    if best.map_or(true, |b| (key.0, key.1) > (b.0, b.1)) {
                        best = Some(key);
                    }
                }
                // What a full March would have taken never goes to a homeland.
                if skipped && best.map_or(false, |b| self.regions[b.2 as usize].kind == Kind::Homeland) {
                    best = None;
                }
                let r = match best {
                    Some(b) => b.2,
                    // Only full Marches around it: a Wilds of its own.
                    None => self.add_region(Kind::Wilds, self.xy(comp[0]), comp.len() as i32),
                };
                for i in comp {
                    if self.edge_dist(i) >= 2 {
                        self.region[i] = r;
                        self.land[i] = Land::Flat;
                    }
                }
            } else {
                let id = self.add_region(Kind::Wilds, self.xy(comp[0]), comp.len() as i32);
                for i in comp {
                    if self.edge_dist(i) >= 2 {
                        self.region[i] = id;
                        self.land[i] = Land::Flat;
                    }
                }
            }
        }
        // Specks.
        for _ in 0..2 {
            for i in 0..np {
                let land8 = self.n8(i).filter(|&j| self.is_land(j)).count();
                if self.is_land(i) {
                    if 8 - land8 >= 7 {
                        self.set_water(i);
                    }
                } else if land8 == 8 && self.edge_dist(i) >= 2 {
                    let mut c: BTreeMap<u16, u32> = BTreeMap::new();
                    for j in self.n4(i) {
                        if let Some(r) = self.land_region(j) {
                            *c.entry(r).or_insert(0) += 1;
                        }
                    }
                    if let Some(r) = argmax(&c) {
                        self.region[i] = r;
                        self.land[i] = Land::Flat;
                    }
                }
            }
        }
        self.connect_regions();
        self.recount();
    }

    /// Every land region 4-connected: detached bits go to a neighbour or to the water.
    fn connect_regions(&mut self) {
        let np = self.np;
        for _ in 0..6 {
            let mut label = vec![u32::MAX; np];
            let mut comps: Vec<(u16, Vec<usize>)> = Vec::new();
            for s in 0..np {
                if label[s] != u32::MAX || self.land_region(s).is_none() {
                    continue;
                }
                let r = self.region[s];
                let id = comps.len() as u32;
                let mut v = vec![s];
                label[s] = id;
                let mut k = 0;
                while k < v.len() {
                    let i = v[k];
                    k += 1;
                    for j in self.n4(i) {
                        if label[j] == u32::MAX && self.land_region(j) == Some(r) {
                            label[j] = id;
                            v.push(j);
                        }
                    }
                }
                comps.push((r, v));
            }
            let mut per: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
            for (k, c) in comps.iter().enumerate() {
                per.entry(c.0).or_default().push(k);
            }
            let mut changed = false;
            self.recount();
            let mut counts: Vec<u32> = self.regions.iter().map(|r| r.plots).collect();
            for (r, list) in per {
                if list.len() <= 1 {
                    continue;
                }
                let seed = self.regions[r as usize].seed;
                let seed_plot = self.at(seed.0, seed.1);
                let keep = list
                    .iter()
                    .copied()
                    .find(|&k| seed_plot.map_or(false, |sp| label[sp] == k as u32))
                    .unwrap_or_else(|| {
                        let mut b = list[0];
                        for &k in &list {
                            if comps[k].1.len() > comps[b].1.len() {
                                b = k;
                            }
                        }
                        b
                    });
                for &k in &list {
                    if k == keep {
                        continue;
                    }
                    changed = true;
                    let mut c: BTreeMap<u16, u32> = BTreeMap::new();
                    for &i in &comps[k].1 {
                        for j in self.n4(i) {
                            if let Some(o) = self.land_region(j) {
                                if o != r && self.regions[o as usize].kind.is_main() {
                                    *c.entry(o).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                    let plots = comps[k].1.clone();
                    // A March past its cap takes nothing more: the bit goes elsewhere, or is a Wilds.
                    let full: Vec<u16> = c
                        .keys()
                        .copied()
                        .filter(|&o| counts[o as usize] + plots.len() as u32 > self.march_cap(o))
                        .collect();
                    for o in &full {
                        c.remove(o);
                    }
                    // What a full March would have taken never goes to a homeland.
                    let homeland_next = argmax(&c).map_or(true, |o| self.regions[o as usize].kind == Kind::Homeland);
                    if !full.is_empty() && homeland_next && plots.len() >= 4 {
                        c.clear();
                        let id = self.add_region(Kind::Wilds, self.xy(plots[0]), plots.len() as i32);
                        counts.push(0);
                        c.insert(id, 1);
                    }
                    if let Some(o) = argmax(&c) {
                        counts[o as usize] += plots.len() as u32;
                        for i in plots {
                            self.region[i] = o;
                        }
                    } else {
                        for i in plots {
                            self.set_water(i);
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    // ---- stage 4: far shores and islets ----

    fn ranges(&self) -> Vec<i32> {
        if self.p.sea_ranges.is_empty() {
            vec![8]
        } else {
            self.p.sea_ranges.clone()
        }
    }

    /// The rules' range field: steps over water from the homelands' coasts (1 next to one), x
    /// wrapping.
    fn range_field(&self) -> Vec<i32> {
        let mut d = vec![i32::MAX; self.np];
        let mut q = VecDeque::new();
        for i in 0..self.np {
            if !self.is_land(i) && self.n8w(i).any(|j| self.is_land(j) && self.kind_of(j) == Some(Kind::Homeland)) {
                d[i] = 1;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            for j in self.n8w(i) {
                if !self.is_land(j) && d[j] == i32::MAX {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
        d
    }

    /// Chebyshev distance to the nearest land plot, x wrapping.
    fn land_dist(&self) -> Vec<i32> {
        let mut d = vec![i32::MAX; self.np];
        let mut q = VecDeque::new();
        for i in 0..self.np {
            if self.is_land(i) {
                d[i] = 0;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            for j in self.n8w(i) {
                if d[j] == i32::MAX {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
        d
    }

    /// Grows an island over open ocean from `site`: 2 plots of water from other land (across the
    /// seam too), 3 from the north and south edges, off the two seam columns, compact (nearest
    /// plots first, the noise as texture; bounding box at most 5 : 2). Off the seam columns and
    /// grown 4-adjacently, an island never crosses the seam, so its box is measured unwrapped.
    fn grow_island(&self, site: usize, budget: usize, ld: &[i32], dmin: &dyn Fn(usize) -> bool) -> Vec<usize> {
        let reach = Self::radius_of(budget as i32) + 2;
        let sxy = self.xy(site);
        let ok = |i: usize| {
            self.region[i] == NO_REGION
                && !self.is_land(i)
                && self.ns_dist(i) >= 3
                && self.off_seam(i)
                && ld[i] >= 3
                && dmin(i)
                && chebw(self.w, self.xy(i), sxy) <= reach
        };
        let mut got = Vec::new();
        if !ok(site) {
            return got;
        }
        // Squared distance plus noise: rounded and irregular, not a filled box.
        let key = |j: usize| d2(self.xy(j), sxy) as u32 * ISLAND_D2_WEIGHT + self.cost[j] as u32;
        let mut taken = vec![false; self.np];
        let mut queued = vec![false; self.np];
        let mut heap: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
        let mut deferred: Vec<usize> = Vec::new();
        let (mut x0, mut y0, mut x1, mut y1) = (sxy.0, sxy.1, sxy.0, sxy.1);
        heap.push(Reverse((0, site as u32)));
        queued[site] = true;
        while let Some(Reverse((_, i))) = heap.pop() {
            let i = i as usize;
            if taken[i] || !ok(i) {
                continue;
            }
            let (x, y) = self.xy(i);
            let (bw, bh) = (x1.max(x) - x0.min(x) + 1, y1.max(y) - y0.min(y) + 1);
            // Box at most 5 : 2; from 12 plots on, the box at most 80% filled.
            let n_after = got.len() as i32 + 1;
            if bw * 2 > bh * 5 || bh * 2 > bw * 5 || (n_after >= 12 && n_after * 100 > bw * bh * 80) {
                deferred.push(i);
                continue;
            }
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            taken[i] = true;
            got.push(i);
            if got.len() >= budget {
                break;
            }
            for j in deferred.drain(..) {
                heap.push(Reverse((key(j), j as u32)));
            }
            for j in self.n4(i) {
                if !taken[j] && !queued[j] {
                    queued[j] = true;
                    heap.push(Reverse((key(j), j as u32)));
                }
            }
        }
        got
    }

    fn far_shores(&mut self, rng: &mut Rng) {
        let n = self.n;
        let ranges = self.ranges();
        let nt = ranges.len();
        // The count varies around F; with three or more, the largest is at least twice the smallest.
        let f = if n == 1 { 1 } else { ((n + 1) / 2).clamp(2, 6) } as i32;
        let fcount = rrange(rng, f - 1, f + 1).max(self.far_need().max(1) as i32) as usize;
        let main_land = (0..self.np).filter(|&i| self.is_land(i)).count() as i32;
        let fsm = self.p.far_shore_min.max(1);
        let (lo_b, hi_b) = (fsm + 4, 60.max(fsm + 4));
        let total = main_land / 10;
        let budgets: Vec<i32> = if fcount >= 3 {
            let mut wts: Vec<i32> = (0..fcount).map(|_| 2 + rnd(rng, 5)).collect();
            wts[0] = 2;
            wts[1] = 5 + rnd(rng, 2);
            shuffle(&mut wts, rng);
            let sum: i32 = wts.iter().sum();
            let mut b: Vec<i32> = wts.iter().map(|&x| (total * x / sum.max(1)).clamp(lo_b, hi_b)).collect();
            let (mn, mx) = (*b.iter().min().unwrap_or(&lo_b), *b.iter().max().unwrap_or(&lo_b));
            if mx < 2 * mn {
                if let Some(k) = (0..fcount).max_by_key(|&k| (b[k], Reverse(k))) {
                    b[k] = (2 * mn).min(hi_b);
                }
            }
            b
        } else {
            vec![(total / fcount.max(1) as i32).clamp(lo_b, 40.max(lo_b)); fcount]
        };
        let d = self.range_field();
        let mut fsites: Vec<(i32, i32)> = Vec::new();
        let mut bad = vec![false; self.np];
        let cycle = [1usize, 0, 2];
        let mut deep = false;
        for k in 0..fcount {
            let budget = budgets[k];
            let ri = Self::radius_of(budget);
            let mut want = cycle[k % 3].min(nt - 1);
            if k + 1 == fcount && !deep {
                want = 1.min(nt - 1);
            }
            let mut order: Vec<usize> = (0..nt).collect();
            order.sort_by_key(|&t| ((t as i32 - want as i32).abs(), t));
            'bands: for t in order {
                let lo = if t == 0 { 0 } else { ranges[t - 1] };
                let hi = ranges[t];
                for _try in 0..3 {
                    let ld = self.land_dist();
                    let mut best: Option<(i32, usize)> = None;
                    for i in 0..self.np {
                        if self.region[i] != NO_REGION || self.is_land(i) || bad[i] || d[i] == i32::MAX {
                            continue;
                        }
                        if self.ns_dist(i) < 5 || !self.off_seam(i) || ld[i] < 3 {
                            continue;
                        }
                        // The site's own coast lands at d - 1 at most; the island keeps
                        // to plots at lo + 2 and beyond, so its near coast is in (lo, hi].
                        if d[i] < lo + 2 + ri.min(2) / 2 || d[i] > hi + 1 {
                            continue;
                        }
                        let xy = self.xy(i);
                        let far = fsites.iter().map(|&s| isqrt(d2w(self.w, s, xy)) as i32).min().unwrap_or(30).min(30);
                        let score = far * 8 + ld[i].min(8) * 4 + rnd(rng, 8);
                        if best.map_or(true, |(b, _)| score > b) {
                            best = Some((score, i));
                        }
                    }
                    let Some((_, site)) = best else { break };
                    let dmin = |j: usize| d[j] != i32::MAX && d[j] >= lo + 2;
                    let plots = self.grow_island(site, budget as usize, &ld, &dmin);
                    if plots.len() as i32 >= fsm + 2 {
                        let xy = self.xy(site);
                        let id = self.add_region(Kind::FarShore, xy, budget);
                        for i in plots {
                            self.region[i] = id;
                            self.land[i] = Land::Flat;
                        }
                        fsites.push(xy);
                        deep |= t >= 1;
                        break 'bands;
                    }
                    let (sx, sy) = self.xy(site);
                    for dy in -2..=2 {
                        for dx in -2..=2 {
                            if let Some(j) = self.at_w(sx + dx, sy + dy) {
                                bad[j] = true;
                            }
                        }
                    }
                }
            }
        }
        // Tiers, then islets toward the far ones.
        let d = self.range_field();
        let plots = self.plots_of();
        for r in 0..self.regions.len() {
            if self.regions[r].kind != Kind::FarShore {
                continue;
            }
            let near = self.near_range(&plots[r], &d);
            let tier = ranges.iter().position(|&x| near <= x).unwrap_or(nt);
            self.regions[r].tier = Some(tier as u8);
        }
        // No room past the first range: keep only the far shores the floor needs (the last
        // regions added are the far shores).
        let count = self.regions.iter().filter(|r| r.kind == Kind::FarShore).count();
        let need = self.far_need().max(1);
        if count > need && !self.regions.iter().any(|r| r.kind == Kind::FarShore && r.tier.unwrap_or(0) >= 1) {
            for _ in need..count {
                let id = (self.regions.len() - 1) as u16;
                for i in 0..self.np {
                    if self.region[i] == id {
                        self.region[i] = NO_REGION;
                        self.land[i] = Land::Ocean;
                    }
                }
                self.regions.pop();
            }
        }
        let plots = self.plots_of();
        let shores: Vec<usize> = (0..self.regions.len()).filter(|&r| self.regions[r].kind == Kind::FarShore).collect();
        for r in shores {
            let tier = self.regions[r].tier.unwrap_or(0) as usize;
            if !(tier >= 2 || (tier == 1 && chance(rng, 40))) {
                continue;
            }
            // The shortest water path from the far shore back to a homeland coast (x wrapping).
            let mut start: Option<usize> = None;
            for &i in &plots[r] {
                for j in self.n8w(i) {
                    if !self.is_land(j) && d[j] != i32::MAX && start.map_or(true, |s| d[j] < d[s]) {
                        start = Some(j);
                    }
                }
            }
            let Some(mut cur) = start else { continue };
            let mut path = vec![cur];
            while d[cur] > 1 && path.len() < 200 {
                let Some(nx) = self.n8w(cur).find(|&j| !self.is_land(j) && d[j] == d[cur] - 1) else { break };
                cur = nx;
                path.push(cur);
            }
            let mid = path.len() as i32 / 2;
            let ld = self.land_dist();
            for o in [0, 1, -1, 2, -2, 3, -3] {
                let k = mid + o;
                if k < 0 || k >= path.len() as i32 {
                    continue;
                }
                let q = path[k as usize];
                let b = 2 + rnd(rng, 3) as usize;
                let got = self.grow_island(q, b, &ld, &|_| true);
                if got.len() >= 2 {
                    let id = self.add_region(Kind::Islet, self.xy(q), b as i32);
                    for i in got {
                        self.region[i] = id;
                        self.land[i] = Land::Flat;
                    }
                    self.report.islets += 1;
                    break;
                }
            }
        }
        // Islets' own tiers.
        let plots = self.plots_of();
        for r in 0..self.regions.len() {
            if self.regions[r].kind == Kind::Islet {
                let near = self.near_range(&plots[r], &d);
                self.regions[r].tier = Some(ranges.iter().position(|&x| near <= x).unwrap_or(nt) as u8);
            }
        }
        self.recount();
    }

    /// Far shores the floor (F4) needs.
    fn far_need(&self) -> usize {
        let n = self.homelands.len();
        if self.w * self.h <= 40 * 28 && n > 4 {
            0
        } else if n <= 2 {
            1
        } else {
            2
        }
    }

    fn near_range(&self, plots: &[usize], d: &[i32]) -> i32 {
        let mut near = i32::MAX;
        for &i in plots {
            for j in self.n8w(i) {
                if !self.is_land(j) {
                    near = near.min(d[j]);
                }
            }
        }
        near
    }

    /// Water bodies (8-connected, x wrapping): a label per water plot (`u32::MAX` on land) and
    /// their sizes.
    fn water_bodies(&self) -> (Vec<u32>, Vec<usize>) {
        let mut label = vec![u32::MAX; self.np];
        let mut sizes = Vec::new();
        for s in 0..self.np {
            if self.is_land(s) || label[s] != u32::MAX {
                continue;
            }
            let id = sizes.len() as u32;
            label[s] = id;
            let mut q = vec![s];
            let mut k = 0;
            while k < q.len() {
                let i = q[k];
                k += 1;
                for j in self.n8w(i) {
                    if !self.is_land(j) && label[j] == u32::MAX {
                        label[j] = id;
                        q.push(j);
                    }
                }
            }
            sizes.push(q.len());
        }
        (label, sizes)
    }

    fn coastal(&mut self) {
        let (label, sizes) = self.water_bodies();
        let om = self.p.ocean_min.max(1) as usize;
        for i in 0..self.np {
            self.big_water[i] = label[i] != u32::MAX && sizes[label[i] as usize] >= om;
        }
        let mut c = vec![0u32; self.regions.len()];
        for i in 0..self.np {
            if let Some(r) = self.land_region(i) {
                if self.n8(i).any(|j| self.big_water[j]) {
                    c[r as usize] += 1;
                }
            }
        }
        for (r, reg) in self.regions.iter_mut().enumerate() {
            reg.coastal = reg.kind.is_land() && c[r] >= 4;
        }
    }

    // ---- stage 5: borders ----

    fn borders(&mut self, rng: &mut Rng) {
        // Adjacency.
        let mut adj: BTreeMap<(u16, u16), u32> = BTreeMap::new();
        for i in 0..self.np {
            let Some(a) = self.land_region(i) else { continue };
            for j in self.n8(i) {
                if let Some(b) = self.land_region(j) {
                    if b != a {
                        *adj.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                    }
                }
            }
        }
        // Frontier characters.
        for r in 0..self.regions.len() {
            let odds = match self.regions[r].kind {
                Kind::Homeland => (25, 47),
                Kind::March => (0, 75),
                Kind::Wilds => (25, 42),
                _ => (0, 100),
            };
            let x = rnd(rng, 100);
            let f = if x < odds.0 {
                Frontier::Walled
            } else if x < odds.0 + odds.1 {
                Frontier::Open
            } else {
                Frontier::Mixed
            };
            self.regions[r].frontier = f;
            self.regions[r].walled = f == Frontier::Walled;
        }
        struct B {
            a: u16,
            b: u16,
            len: u32,
            ridge: bool,
            veto: bool,
            width: i32,
            wset: bool,
            kind: BorderKind,
        }
        let mut bs: Vec<B> = Vec::new();
        for (&(a, b), &len) in &adj {
            let (ra, rb) = (&self.regions[a as usize], &self.regions[b as usize]);
            let hh = ra.kind == Kind::Homeland && rb.kind == Kind::Homeland;
            let spine = self.theme == Theme::Spine && ra.side != 0 && rb.side != 0 && ra.side != rb.side;
            let (fa, fb) = (ra.frontier, rb.frontier);
            let ask_a = match fa {
                Frontier::Walled => true,
                Frontier::Open => false,
                Frontier::Mixed => rnd(rng, 2) == 0,
            };
            let ask_b = match fb {
                Frontier::Walled => true,
                Frontier::Open => false,
                Frontier::Mixed => rnd(rng, 2) == 0,
            };
            let ridge = hh || spine || ask_a || ask_b;
            let width = pass_width(rng);
            let veto = spine && fa != Frontier::Walled && fb != Frontier::Walled && rnd(rng, 2) == 0;
            bs.push(B { a, b, len, ridge, veto, width, wset: false, kind: if ridge { BorderKind::Ridge } else { BorderKind::Open } });
        }
        // Walled regions choose at most two passes, three pass plots in all.
        for r in 0..self.regions.len() as u16 {
            if !self.regions[r as usize].walled {
                continue;
            }
            let mut mine: Vec<usize> = (0..bs.len()).filter(|&k| bs[k].ridge && (bs[k].a == r || bs[k].b == r)).collect();
            shuffle(&mut mine, rng);
            // At most two passes and four pass plots in all.
            let mut widths = [pass_width(rng), pass_width(rng)];
            if widths[0] + widths[1] > 4 {
                let big = if widths[0] >= widths[1] { 0 } else { 1 };
                widths[big] = 4 - widths[1 - big];
            }
            for (k, &bi) in mine.iter().enumerate() {
                if k < 2 {
                    bs[bi].width = if bs[bi].wset { bs[bi].width.min(widths[k]) } else { widths[k] };
                    bs[bi].wset = true;
                } else {
                    bs[bi].veto = true;
                }
            }
        }
        // Rivers along some open borders.
        for b in bs.iter_mut() {
            if !b.ridge && b.len >= 4 && rnd(rng, 4) == 0 {
                b.kind = BorderKind::River;
            }
        }
        // The passable graph connected over each landmass: passes on closed ridges.
        let nr = self.regions.len();
        let mut uf: Vec<usize> = (0..nr).collect();
        fn find(uf: &mut [usize], x: usize) -> usize {
            let mut x = x;
            while uf[x] != x {
                uf[x] = uf[uf[x]];
                x = uf[x];
            }
            x
        }
        for b in &bs {
            if !(b.ridge && b.veto) {
                let (x, y) = (find(&mut uf, b.a as usize), find(&mut uf, b.b as usize));
                uf[x] = y;
            }
        }
        let mut closed: Vec<usize> = (0..bs.len()).filter(|&k| bs[k].ridge && bs[k].veto).collect();
        closed.sort_by_key(|&k| (Reverse(bs[k].len), k));
        for k in closed {
            let (x, y) = (find(&mut uf, bs[k].a as usize), find(&mut uf, bs[k].b as usize));
            if x != y {
                bs[k].veto = false;
                bs[k].width = 1;
                uf[x] = y;
            }
        }
        // Ridge geometry: the peaks go on one side.
        self.recount();
        let mut hab: Vec<i32> = self.regions.iter().map(|r| r.habitable as i32).collect();
        let mut ridge_plots: Vec<Vec<usize>> = vec![Vec::new(); bs.len()];
        let mut peak_side: Vec<Option<u16>> = vec![None; bs.len()];
        let plots = self.plots_of();
        for k in 0..bs.len() {
            if !bs[k].ridge {
                continue;
            }
            let (a, b) = (bs[k].a, bs[k].b);
            let touching = |s: u16, t: u16| -> Vec<usize> {
                plots[s as usize]
                    .iter()
                    .copied()
                    .filter(|&i| self.n8(i).any(|j| self.land_region(j) == Some(t)))
                    .collect()
            };
            let (ka, kb) = (self.regions[a as usize].kind, self.regions[b as usize].kind);
            let spare = |r: u16, hab: &[i32]| -> i32 {
                let reg = &self.regions[r as usize];
                hab[r as usize] - if reg.kind == Kind::Homeland { self.hb } else { 0 }
            };
            let mut s = if ka.rank() != kb.rank() {
                if ka.rank() < kb.rank() {
                    a
                } else {
                    b
                }
            } else if spare(a, &hab) >= spare(b, &hab) {
                a
            } else {
                b
            };
            let mut t = if s == a { b } else { a };
            let mut ps = touching(s, t);
            let fs = ps.iter().filter(|&&i| self.land[i] != Land::Peak).count() as i32;
            if fs * 100 > hab[s as usize].max(1) * 45 {
                let pt = touching(t, s);
                let ft = pt.iter().filter(|&&i| self.land[i] != Land::Peak).count() as i32;
                let t_ok = self.regions[t as usize].kind != Kind::Homeland || spare(t, &hab) >= ft;
                if t_ok && (ft as i64) * (hab[s as usize] as i64) < (fs as i64) * (hab[t as usize] as i64) {
                    std::mem::swap(&mut s, &mut t);
                    ps = pt;
                }
            }
            for &i in &ps {
                if self.land[i] != Land::Peak {
                    self.land[i] = Land::Peak;
                    hab[s as usize] -= 1;
                }
            }
            ridge_plots[k] = ps;
            peak_side[k] = Some(s);
        }
        // Passes.
        let mut out: Vec<Border> = Vec::new();
        for k in 0..bs.len() {
            let mut passes: Vec<usize> = Vec::new();
            if bs[k].ridge && !bs[k].veto && !ridge_plots[k].is_empty() {
                let (sa, sb) = (self.regions[bs[k].a as usize].seed, self.regions[bs[k].b as usize].seed);
                let mut best: Option<(i64, usize)> = None;
                for &i in &ridge_plots[k] {
                    let sc = isqrt(seg_d2(self.xy(i), sa, sb) * 16) + rnd(rng, 9) as i64;
                    if best.map_or(true, |(b, _)| sc < b) {
                        best = Some((sc, i));
                    }
                }
                let first = best.expect("ridge plots").1;
                passes.push(first);
                // A run of `width` ridge plots, 4-adjacent where it can be.
                while (passes.len() as i32) < bs[k].width {
                    let next = passes
                        .iter()
                        .find_map(|&p| self.n4(p).find(|j| ridge_plots[k].contains(j) && !passes.contains(j)))
                        .or_else(|| {
                            passes
                                .iter()
                                .find_map(|&p| self.n8(p).find(|j| ridge_plots[k].contains(j) && !passes.contains(j)))
                        });
                    match next {
                        Some(j) => passes.push(j),
                        None => break,
                    }
                }
                for &i in &passes {
                    self.land[i] = Land::Hills;
                    self.pass[i] = true;
                }
                // The pass must open onto habitable plots of both regions.
                for r in [bs[k].a, bs[k].b] {
                    let opens = passes.iter().any(|&i| {
                        self.n8(i).any(|j| self.hab(j) && !passes.contains(&j) && self.region[j] == r)
                    });
                    if opens {
                        continue;
                    }
                    let mut pick: Option<usize> = None;
                    for &i in &passes {
                        for j in self.n8(i) {
                            if self.region[j] == r && self.land[j] == Land::Peak && self.is_land(j) {
                                let good = self.n8(j).any(|q| self.hab(q) && self.region[q] == r && !passes.contains(&q));
                                if pick.is_none() || good {
                                    pick = Some(j);
                                    if good {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if let Some(j) = pick {
                        self.land[j] = Land::Hills;
                        self.pass[j] = true;
                        passes.push(j);
                    }
                }
            }
            out.push(Border {
                a: bs[k].a,
                b: bs[k].b,
                kind: bs[k].kind,
                passes: passes.iter().map(|&i| i as u32).collect(),
                length: bs[k].len,
                peak_side: peak_side[k],
            });
        }
        self.borders = out;
        self.recount();
    }

    // ---- stage 6: climate, civ matching, biomes ----

    fn climate(&mut self, rng: &mut Rng) {
        let shift = match self.p.climate {
            Climate::Tropical => -15,
            Climate::Cold => 20,
            _ => 0,
        };
        // Latitude runs over the main continent's rows (0 its south row, 100 its north row), so
        // that the climate belts fall on the land rather than on the ocean around it.
        let (mut y0, mut y1) = (self.h - 1, 0);
        for i in 0..self.np {
            if self.land_region(i).map_or(false, |r| self.regions[r as usize].kind.is_main()) {
                let y = self.xy(i).1;
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
        if y1 <= y0 {
            (y0, y1) = (0, self.h - 1);
        }
        for y in 0..self.h {
            self.lat_row[y as usize] = ((y - y0) * 100 / (y1 - y0).max(1) + shift).clamp(0, 100);
        }
        let a = field(self.w, self.h, 12, rng);
        let b = field(self.w, self.h, 5, rng);
        // Distance to water (capped).
        let mut wd = vec![i32::MAX; self.np];
        let mut q = VecDeque::new();
        for i in 0..self.np {
            if !self.is_land(i) {
                wd[i] = 0;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            if wd[i] >= 3 {
                continue;
            }
            for j in self.n8(i) {
                if wd[j] == i32::MAX {
                    wd[j] = wd[i] + 1;
                    q.push_back(j);
                }
            }
        }
        for i in 0..self.np {
            let (x, y) = self.xy(i);
            let mut m = (2 * a[i] + b[i]) / 30;
            if wd[i] <= 2 {
                m += 15;
            }
            let mut shadow = false;
            for dx in 1..=3 {
                for dy in -1..=1 {
                    if let Some(j) = self.at(x - dx, y + dy) {
                        if self.land[j] == Land::Peak {
                            shadow = true;
                        }
                    }
                }
            }
            if shadow {
                m -= 20;
            }
            if self.p.climate == Climate::Arid {
                m -= 20;
            }
            self.moist[i] = m.clamp(0, 100);
        }
        // Natural biomes.
        let plots = self.plots_of();
        self.nat = vec![Biome::Grassland; self.regions.len()];
        let hl_odds = if self.p.climate == Climate::Rocky { 5 } else { 10 };
        for r in 0..self.regions.len() {
            if !self.regions[r].kind.is_land() || plots[r].is_empty() {
                continue;
            }
            let c = plots[r].len() as i32;
            let lat = plots[r].iter().map(|&i| self.lat_row[self.xy(i).1 as usize]).sum::<i32>() / c;
            let m = plots[r].iter().map(|&i| self.moist[i]).sum::<i32>() / c;
            self.regions[r].lat = lat;
            self.regions[r].moist = m;
            let wet = m >= 60;
            let dry = m <= 45;
            // Cold lands: Snow at 90+, Tundra at 76+ (a homeland is milder, below).
            let mut bio = if lat >= 90 {
                Biome::Snow
            } else if lat >= 76 {
                Biome::Tundra
            } else if lat <= 25 && wet {
                Biome::Jungle
            } else if lat <= 38 && dry {
                Biome::Desert
            } else if wet {
                Biome::Woodland
            } else if dry {
                Biome::Plains
            } else {
                Biome::Grassland
            };
            if lat < 76 {
                if rnd(rng, hl_odds) == 0 {
                    bio = Biome::Highland;
                } else if wet && rnd(rng, 15) == 0 {
                    bio = Biome::Marsh;
                }
            }
            self.nat[r] = bio;
            // A homeland is good land unless its civ asks otherwise (stage 6, civ matching).
            self.regions[r].biome = if self.regions[r].kind == Kind::Homeland {
                if rnd(rng, 8) == 0 {
                    Biome::Highland
                } else if wet {
                    Biome::Woodland
                } else if dry {
                    Biome::Plains
                } else {
                    Biome::Grassland
                }
            } else {
                bio
            };
        }
    }

    fn match_civs(&mut self, rng: &mut Rng) {
        let n = self.homelands.len();
        let prefs: Vec<HomePref> = (0..n).map(|c| self.p.homes.get(c).cloned().unwrap_or_default()).collect();
        let near = |a: Biome, b: Biome| {
            use Biome::*;
            matches!(
                (a.min(b), a.max(b)),
                (Tundra, Snow) | (Grassland, Woodland) | (Grassland, Plains) | (Woodland, Jungle)
            )
        };
        let cost = |c: usize, h: usize| -> i32 {
            let pr = &prefs[c];
            let reg = &self.regions[self.homelands[h] as usize];
            let mut v = 0;
            if let Some(want) = pr.biome {
                // What the homeland would be for this civ: its natural biome by the climate.
                let have = self.nat[self.homelands[h] as usize];
                v += if want == have {
                    0
                } else if near(want, have) {
                    10
                } else if (want.min(have), want.max(have)) == (Biome::Plains, Biome::Desert)
                    || want == Biome::Highland
                    || have == Biome::Highland
                {
                    20
                } else {
                    40
                };
                v += match want {
                    Biome::Snow | Biome::Tundra => (100 - reg.lat) / 5,
                    Biome::Desert | Biome::Jungle => reg.lat / 5,
                    _ => 0,
                };
            }
            if pr.coast && !reg.coastal {
                v += 30;
            }
            v
        };
        let mut a: Vec<usize> = (0..n).collect();
        shuffle(&mut a, rng);
        for _ in 0..200 {
            let mut improved = false;
            for i in 0..n {
                for j in i + 1..n {
                    if cost(i, a[j]) + cost(j, a[i]) < cost(i, a[i]) + cost(j, a[j]) {
                        a.swap(i, j);
                        improved = true;
                    }
                }
            }
            if !improved {
                break;
            }
        }
        // A civ that wants coast gets a coastal homeland while there are enough.
        let coast_civs = prefs.iter().filter(|p| p.coast).count();
        let coastal = (0..n).filter(|&h| self.regions[self.homelands[h] as usize].coastal).count();
        if coastal >= coast_civs {
            for c in 0..n {
                if !prefs[c].coast || self.regions[self.homelands[a[c]] as usize].coastal {
                    continue;
                }
                let mut best: Option<(i32, usize)> = None;
                for o in 0..n {
                    if prefs[o].coast || !self.regions[self.homelands[a[o]] as usize].coastal {
                        continue;
                    }
                    let delta = cost(c, a[o]) + cost(o, a[c]) - cost(c, a[c]) - cost(o, a[o]);
                    if best.map_or(true, |(b, _)| delta < b) {
                        best = Some((delta, o));
                    }
                }
                if let Some((_, o)) = best {
                    a.swap(c, o);
                }
            }
        }
        self.homes = vec![0; n];
        for c in 0..n {
            let r = self.homelands[a[c]];
            self.homes[c] = r;
            let reg = &mut self.regions[r as usize];
            reg.civ = Some(c as u16);
            if let Some(b) = prefs[c].biome {
                reg.biome = b;
            }
        }
    }

    // ---- stage 9 (before relief): capitals and city sites ----

    fn fat_cross_own(&self, i: usize, r: u16) -> i32 {
        let (x, y) = self.xy(i);
        let mut c = 0;
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                if dx.abs() == 2 && dy.abs() == 2 {
                    continue;
                }
                if let Some(j) = self.at(x + dx, y + dy) {
                    if self.region[j] == r && self.hab(j) {
                        c += 1;
                    }
                }
            }
        }
        c
    }

    /// Plots of the fat cross on water of `ocean_min`+ plots.
    fn fat_cross_sea(&self, i: usize) -> i32 {
        let (x, y) = self.xy(i);
        let mut c = 0;
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                if dx.abs() == 2 && dy.abs() == 2 {
                    continue;
                }
                if let Some(j) = self.at(x + dx, y + dy) {
                    if self.big_water[j] {
                        c += 1;
                    }
                }
            }
        }
        c
    }

    fn foreign_near(&self, i: usize, r: u16, d: i32) -> bool {
        let (x, y) = self.xy(i);
        for dy in -d..=d {
            for dx in -d..=d {
                if let Some(j) = self.at(x + dx, y + dy) {
                    if let Some(o) = self.land_region(j) {
                        if o != r {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn coast_adj(&self, i: usize) -> bool {
        self.n8(i).any(|j| self.big_water[j])
    }

    fn capitals_sites(&mut self, rng: &mut Rng) {
        let plots = self.plots_of();
        let cents: Vec<(i32, i32)> = (0..self.regions.len())
            .map(|r| {
                let c = plots[r].len().max(1) as i64;
                let (mut sx, mut sy) = (0i64, 0i64);
                for &i in &plots[r] {
                    let (x, y) = self.xy(i);
                    sx += x as i64;
                    sy += y as i64;
                }
                ((sx / c) as i32, (sy / c) as i32)
            })
            .collect();
        let centroid = |r: usize| cents[r];
        let mut all: Vec<usize> = Vec::new();
        // Capitals.
        for h in 0..self.homelands.len() {
            let r = self.homelands[h];
            let ru = r as usize;
            let cen = centroid(ru);
            let wants_coast = self.regions[ru]
                .civ
                .and_then(|c| self.p.homes.get(c as usize))
                .map_or(false, |p| p.coast);
            // In a coastal homeland the capital is on the coast for a civ that wants it, and for
            // about half of the others.
            let coastal_home = self.regions[ru].coastal;
            let on_coast = coastal_home && (wants_coast || chance(rng, CAPITAL_COAST_PCT));
            let mut best: Option<(i64, usize)> = None;
            for (strict, coast) in [(true, on_coast), (false, on_coast), (true, false), (false, false)] {
                for &i in &plots[ru] {
                    if !self.hab(i) || self.pass[i] {
                        continue;
                    }
                    if strict && self.foreign_near(i, r, 2) {
                        continue;
                    }
                    if coast && (!self.coast_adj(i) || self.fat_cross_own(i, r) < 9) {
                        continue;
                    }
                    let mut sc = self.fat_cross_own(i, r) as i64 * 10 + self.fat_cross_sea(i) as i64 * 5
                        - isqrt(d2(self.xy(i), cen) * 25);
                    if self.coast_adj(i) {
                        sc += if wants_coast { 90 } else { 30 };
                    }
                    sc += rnd(rng, 4) as i64;
                    if best.map_or(true, |(b, _)| sc > b) {
                        best = Some((sc, i));
                    }
                }
                if best.is_some() {
                    break;
                }
            }
            if let Some((_, i)) = best {
                self.regions[ru].capital = Some(i as u32);
                self.regions[ru].sites.push(i as u32);
            }
        }
        self.balance_room(&plots, &cents);
        for &r in &self.homelands {
            if let Some(c) = self.regions[r as usize].capital {
                all.push(c as usize);
            }
        }
        // Across the seam too (a far shore by it is near one by the other edge).
        let spaced = |all: &[usize], i: usize, me: &Gen| all.iter().all(|&o| chebw(me.w, me.xy(o), me.xy(i)) >= 4);
        // Secondary sites.
        let mut order: Vec<usize> = self.homelands.iter().map(|&r| r as usize).collect();
        for r in 0..self.regions.len() {
            if matches!(self.regions[r].kind, Kind::March | Kind::Wilds | Kind::FarShore) {
                order.push(r);
            }
        }
        for ru in order {
            let r = ru as u16;
            let hab = plots[ru].iter().filter(|&&i| self.hab(i)).count() as i32;
            let want = match self.regions[ru].kind {
                Kind::Homeland => ((hab - 21) / 22).clamp(0, 3),
                Kind::March => {
                    if hab >= 14 {
                        1
                    } else {
                        0
                    }
                }
                _ => {
                    if hab >= 12 {
                        ((hab + 15) / 30).max(1)
                    } else {
                        0
                    }
                }
            };
            let cen = centroid(ru);
            for _ in 0..want {
                let mut best: Option<(i64, usize)> = None;
                for &i in &plots[ru] {
                    if !self.hab(i) || self.pass[i] || !spaced(&all, i, self) {
                        continue;
                    }
                    let mut sc = self.fat_cross_own(i, r) as i64 * 10 - isqrt(d2(self.xy(i), cen) * 4);
                    if self.coast_adj(i) {
                        sc += 15;
                    }
                    sc += rnd(rng, 4) as i64;
                    if best.map_or(true, |(b, _)| sc > b) {
                        best = Some((sc, i));
                    }
                }
                let Some((_, i)) = best else { break };
                self.regions[ru].sites.push(i as u32);
                all.push(i);
            }
        }
        for i in all {
            self.protect[i] = true;
        }
    }

    /// Room (floor F7) evened out at the capitals: while the largest room is above 1.8 times the
    /// smallest, the poorest or the richest civ's capital moves to the plot of its homeland
    /// (under the capital rules: habitable, no pass, no foreign land within 2, a fed fat cross, on
    /// the coast for a civ that wants it) that brings the spread down most.
    fn balance_room(&mut self, plots: &[Vec<usize>], cents: &[(i32, i32)]) {
        let n = self.homes.len();
        if n < 2 {
            return;
        }
        let mut caps: Vec<usize> = Vec::with_capacity(n);
        for c in 0..n {
            match self.regions[self.homes[c] as usize].capital {
                Some(x) => caps.push(x as usize),
                None => return,
            }
        }
        let mut dists: Vec<Vec<i32>> = caps.iter().map(|&c| self.steps_within(c, 10)).collect();
        let spread = |room: &[u32]| -> i64 {
            let lo = room.iter().copied().min().unwrap_or(0).max(1) as i64;
            let hi = room.iter().copied().max().unwrap_or(0) as i64;
            hi * 1000 / lo
        };
        let mut stuck = vec![false; n];
        for _ in 0..3 * n {
            let room = self.room_of(&dists);
            let cur = spread(&room);
            if cur <= 1800 {
                break;
            }
            let lo = (0..n).filter(|&c| !stuck[c]).min_by_key(|&c| (room[c], c));
            let hi = (0..n).filter(|&c| !stuck[c]).max_by_key(|&c| (room[c], Reverse(c)));
            let mut best: Option<(i64, usize, usize, Vec<i32>)> = None;
            let mut tried: Vec<usize> = Vec::new();
            for civ in [lo, hi].into_iter().flatten() {
                if tried.contains(&civ) {
                    continue;
                }
                tried.push(civ);
                let r = self.homes[civ];
                let ru = r as usize;
                let wants_coast = self.p.homes.get(civ).map_or(false, |p| p.coast);
                let mut cands: Vec<(i32, i64, usize)> = plots[ru]
                    .iter()
                    .copied()
                    .filter(|&i| {
                        if !self.hab(i) || self.pass[i] || self.foreign_near(i, r, 2) {
                            return false;
                        }
                        let coast = self.coast_adj(i);
                        if wants_coast && self.regions[ru].coastal && !coast {
                            return false;
                        }
                        self.fat_cross_own(i, r) >= if coast { 9 } else { 12 }
                    })
                    .map(|i| (-self.fat_cross_own(i, r), d2(self.xy(i), cents[ru]), i))
                    .collect();
                cands.sort();
                cands.truncate(24);
                for &(_, _, i) in &cands {
                    if i == caps[civ] {
                        continue;
                    }
                    let d = self.steps_within(i, 10);
                    let old = std::mem::replace(&mut dists[civ], d);
                    let mut sp = spread(&self.room_of(&dists));
                    let d = std::mem::replace(&mut dists[civ], old);
                    // Leaving the coast costs: coastal capitals stay coastal where they can.
                    if self.coast_adj(caps[civ]) && !self.coast_adj(i) {
                        sp += 80;
                    }
                    if best.as_ref().map_or(true, |b| sp < b.0) {
                        best = Some((sp, civ, i, d));
                    }
                }
            }
            match best {
                Some((sp, civ, i, d)) if sp < cur => {
                    caps[civ] = i;
                    dists[civ] = d;
                    let ru = self.homes[civ] as usize;
                    self.regions[ru].capital = Some(i as u32);
                    self.regions[ru].sites[0] = i as u32;
                }
                _ => {
                    for c in tried {
                        stuck[c] = true;
                    }
                }
            }
        }
    }

    // ---- stage 7: relief ----

    fn relief(&mut self, rng: &mut Rng) {
        let rocky = self.p.climate == Climate::Rocky;
        let capitals: Vec<usize> = self.regions.iter().filter_map(|r| r.capital.map(|c| c as usize)).collect();
        // Scattered peaks in Wilds and Highland regions.
        for i in 0..self.np {
            let Some(r) = self.land_region(i) else { continue };
            let reg = &self.regions[r as usize];
            if !(reg.kind == Kind::Wilds || reg.biome == Biome::Highland) || self.land[i] != Land::Flat {
                continue;
            }
            if self.n8(i).any(|j| self.land_region(j) != Some(r) || self.pass[j] || self.protect[j]) {
                continue;
            }
            if self.protect[i] || capitals.iter().any(|&c| cheb(self.xy(c), self.xy(i)) <= 2) {
                continue;
            }
            if chance(rng, 4) {
                self.land[i] = Land::Peak;
            }
        }
        // Hills.
        let mut pd = vec![i32::MAX; self.np];
        let mut q = VecDeque::new();
        for i in 0..self.np {
            if self.land[i] == Land::Peak {
                pd[i] = 0;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            if pd[i] >= 2 {
                continue;
            }
            for j in self.n8(i) {
                if pd[j] == i32::MAX {
                    pd[j] = pd[i] + 1;
                    q.push_back(j);
                }
            }
        }
        let hn = field(self.w, self.h, 4, rng);
        let mut groups: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
        for i in 0..self.np {
            if self.land[i] != Land::Flat {
                continue;
            }
            match pd[i] {
                1 => {
                    if chance(rng, 45) {
                        self.land[i] = Land::Hills;
                    }
                }
                2 => {
                    if chance(rng, 20) {
                        self.land[i] = Land::Hills;
                    }
                }
                _ => {
                    if let Some(r) = self.land_region(i) {
                        groups.entry(r).or_default().push(i);
                    }
                }
            }
        }
        for (r, mut v) in groups {
            let hl = self.regions[r as usize].biome == Biome::Highland;
            let pct = match (hl, rocky) {
                (false, false) => 10,
                (true, false) => 35,
                (false, true) => 15,
                (true, true) => 45,
            };
            v.sort_by_key(|&i| (Reverse(hn[i]), i));
            let k = (v.len() * pct + 50) / 100;
            for &i in &v[..k] {
                self.land[i] = Land::Hills;
            }
        }
        self.repair_reach();
        self.recount();
    }

    /// Every habitable plot of a landmass reachable from the rest of it over habitable land:
    /// blocking peaks become hills.
    fn repair_reach(&mut self) {
        let np = self.np;
        // Landmasses.
        let mut lm = vec![u32::MAX; np];
        let mut masses: Vec<Vec<usize>> = Vec::new();
        for s in 0..np {
            if !self.is_land(s) || lm[s] != u32::MAX {
                continue;
            }
            let id = masses.len() as u32;
            lm[s] = id;
            let mut v = vec![s];
            let mut k = 0;
            while k < v.len() {
                let i = v[k];
                k += 1;
                for j in self.n8(i) {
                    if self.is_land(j) && lm[j] == u32::MAX {
                        lm[j] = id;
                        v.push(j);
                    }
                }
            }
            masses.push(v);
        }
        for mass in masses {
            // Habitable components.
            let mut comp: BTreeMap<usize, u32> = BTreeMap::new();
            let lab = |i: usize, c: u32, comp: &mut BTreeMap<usize, u32>| {
                comp.insert(i, c);
            };
            let mut ncomp = 0u32;
            let mut sizes: Vec<usize> = Vec::new();
            for &s in &mass {
                if !self.hab(s) || comp.contains_key(&s) {
                    continue;
                }
                let mut v = vec![s];
                lab(s, ncomp, &mut comp);
                let mut k = 0;
                while k < v.len() {
                    let i = v[k];
                    k += 1;
                    for j in self.n8(i) {
                        if self.hab(j) && !comp.contains_key(&j) {
                            lab(j, ncomp, &mut comp);
                            v.push(j);
                        }
                    }
                }
                sizes.push(v.len());
                ncomp += 1;
            }
            if ncomp <= 1 {
                continue;
            }
            let main = (0..sizes.len()).max_by_key(|&c| (sizes[c], Reverse(c))).unwrap_or(0) as u32;
            // 0-1 search from the main component: peaks cost 1.
            let mut dist = vec![i32::MAX; np];
            let mut prev = vec![u32::MAX; np];
            let mut dq = VecDeque::new();
            for (&i, &c) in &comp {
                if c == main {
                    dist[i] = 0;
                    dq.push_back(i);
                }
            }
            while let Some(i) = dq.pop_front() {
                for j in self.n8(i) {
                    if !self.is_land(j) {
                        continue;
                    }
                    let w = if self.land[j] == Land::Peak { 1 } else { 0 };
                    if dist[i] + w < dist[j] {
                        dist[j] = dist[i] + w;
                        prev[j] = i as u32;
                        if w == 0 {
                            dq.push_front(j);
                        } else {
                            dq.push_back(j);
                        }
                    }
                }
            }
            let mut best: BTreeMap<u32, usize> = BTreeMap::new();
            for (&i, &c) in &comp {
                if c != main && dist[i] != i32::MAX && best.get(&c).map_or(true, |&b| dist[i] < dist[b]) {
                    best.insert(c, i);
                }
            }
            for (_, mut i) in best {
                let mut guard = 0;
                while prev[i] != u32::MAX && guard < np {
                    if self.land[i] == Land::Peak {
                        self.land[i] = Land::Hills;
                    }
                    i = prev[i] as usize;
                    guard += 1;
                }
            }
        }
    }

    // ---- stage 8: drainage and rivers ----

    fn rivers(&mut self, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        let cw = w + 1;
        let nc = ((w + 1) * (h + 1)) as usize;
        let plot = |x: i32, y: i32| -> Option<usize> {
            if x >= 0 && y >= 0 && x < w && y < h {
                Some((y * w + x) as usize)
            } else {
                None
            }
        };
        let cxy = |c: usize| ((c as i32) % cw, (c as i32) / cw);
        let mut wet = vec![false; nc];
        for c in 0..nc {
            let (cx, cy) = cxy(c);
            wet[c] = [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)]
                .iter()
                .any(|&(x, y)| plot(x, y).map_or(true, |i| !self.is_land(i)));
        }
        // Edges from a corner: (neighbour corner, flank plots).
        let flanks = |c: usize, d: usize| -> Option<(usize, usize, usize)> {
            let (cx, cy) = cxy(c);
            let (nx, ny, f1, f2) = match d {
                0 => (cx + 1, cy, (cx, cy - 1), (cx, cy)),
                1 => (cx - 1, cy, (cx - 1, cy - 1), (cx - 1, cy)),
                2 => (cx, cy + 1, (cx - 1, cy), (cx, cy)),
                _ => (cx, cy - 1, (cx - 1, cy - 1), (cx, cy - 1)),
            };
            if nx < 0 || ny < 0 || nx > w || ny > h {
                return None;
            }
            let a = plot(f1.0, f1.1)?;
            let b = plot(f2.0, f2.1)?;
            Some(((ny * cw + nx) as usize, a, b))
        };
        let mut river_border: BTreeMap<(u16, u16), bool> = BTreeMap::new();
        for b in &self.borders {
            if b.kind == BorderKind::River {
                river_border.insert((b.a.min(b.b), b.a.max(b.b)), true);
            }
        }
        let on_river_border = |a: usize, b: usize, g: &Gen| -> bool {
            match (g.land_region(a), g.land_region(b)) {
                (Some(x), Some(y)) if x != y => river_border.contains_key(&(x.min(y), x.max(y))),
                _ => false,
            }
        };
        let noise_e: Vec<u8> = (0..nc).map(|_| rnd(rng, RIVER_NOISE) as u8).collect();
        let noise_n: Vec<u8> = (0..nc).map(|_| rnd(rng, RIVER_NOISE) as u8).collect();
        let edge_cost = |c: usize, d: usize, o: usize, a: usize, b: usize, g: &Gen| -> Option<i64> {
            if !g.is_land(a) || !g.is_land(b) {
                return None;
            }
            let lo = c.min(o);
            let horiz = d < 2;
            let mut k = 10 + if horiz { noise_e[lo] } else { noise_n[lo] } as i64;
            let pa = g.land[a] == Land::Peak;
            let pb = g.land[b] == Land::Peak;
            if pa && pb {
                k = 100_000;
            } else if pa || pb {
                k *= 4;
            } else if on_river_border(a, b, g) {
                k = (k / 3).max(1);
            }
            Some(k)
        };
        let mut dist = vec![i64::MAX; nc];
        let mut parent = vec![u32::MAX; nc];
        let mut heap: BinaryHeap<Reverse<(i64, u32)>> = BinaryHeap::new();
        // River mouths are scarce: wet corners at random, at least 6 apart, that a usable edge
        // leaves; they drain at cost 0, every other wet corner at about 8 edges' cost, so the
        // land drains mostly through the mouths in large basins.
        let mut cands: Vec<usize> = (0..nc)
            .filter(|&c| {
                wet[c]
                    && (0..4).any(|d| {
                        flanks(c, d).map_or(false, |(o, a, b)| {
                            !wet[o] && self.is_land(a) && self.is_land(b) && !(self.land[a] == Land::Peak && self.land[b] == Land::Peak)
                        })
                    })
            })
            .collect();
        shuffle(&mut cands, rng);
        let mut mouths: Vec<(i32, i32)> = Vec::new();
        for c in 0..nc {
            if wet[c] {
                dist[c] = MOUTH_ENTRY_COST;
            }
        }
        for c in cands {
            let xy = cxy(c);
            if mouths.iter().all(|&m| cheb(m, xy) >= 6) {
                mouths.push(xy);
                dist[c] = 0;
            }
        }
        for c in 0..nc {
            if wet[c] {
                heap.push(Reverse((dist[c], c as u32)));
            }
        }
        // Rivers meander: an edge that continues its downstream edge's direction costs more the
        // longer the straight run, and a run past RIVER_MAX_RUN edges only where nothing else
        // drains. A corner's way down is fixed when it is settled, so the penalty is the one its
        // river will have.
        let mut run = vec![0i64; nc];
        let mut settled = vec![false; nc];
        while let Some(Reverse((dc, c))) = heap.pop() {
            let c = c as usize;
            if dc > dist[c] || settled[c] {
                continue;
            }
            settled[c] = true;
            let down = if parent[c] == u32::MAX { 0 } else { parent[c] as i64 - c as i64 };
            for d in 0..4 {
                let Some((o, a, b)) = flanks(c, d) else { continue };
                if wet[o] || settled[o] {
                    continue;
                }
                let Some(mut k) = edge_cost(c, d, o, a, b, self) else { continue };
                let r = if c as i64 - o as i64 == down { run[c] + 1 } else { 1 };
                k += RIVER_STRAIGHT_COST * (r - 1);
                if r > RIVER_MAX_RUN {
                    k += 100_000;
                }
                if dc + k < dist[o] {
                    dist[o] = dc + k;
                    parent[o] = c as u32;
                    run[o] = r;
                    heap.push(Reverse((dc + k, o as u32)));
                }
            }
        }
        // Flow.
        let mut order: Vec<usize> = (0..nc).filter(|&c| !wet[c] && parent[c] != u32::MAX).collect();
        order.sort_by_key(|&c| (Reverse(dist[c]), c));
        let mut flow = vec![0i64; nc];
        for c in 0..nc {
            if wet[c] {
                continue;
            }
            let (cx, cy) = cxy(c);
            let mut s = 0;
            let mut k = 0;
            for (x, y) in [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)] {
                if let Some(i) = plot(x, y) {
                    s += self.moist[i];
                    k += 1;
                }
            }
            flow[c] = 1 + (s / k.max(1) * 3 / 100) as i64;
        }
        for &c in &order {
            let p = parent[c] as usize;
            flow[p] += flow[c];
        }
        let land_plots = (0..self.np).filter(|&i| self.is_land(i)).count();
        let k = land_plots * 7 / 100;
        let mut fl: Vec<i64> = order.iter().map(|&c| flow[c]).collect();
        fl.sort_by_key(|&f| Reverse(f));
        let thr = if k > 0 && k <= fl.len() { fl[k - 1] } else { i64::MAX }.max(8);
        let mut river = vec![false; nc];
        for &c in &order {
            let p = parent[c] as usize;
            if flow[c] >= thr {
                river[c] = true;
            }
            let d = (0..4).find(|&d| flanks(c, d).map_or(false, |f| f.0 == p));
            if let Some(d) = d {
                if let Some((_, a, b)) = flanks(c, d) {
                    if on_river_border(a, b, self) {
                        river[c] = true;
                    }
                }
            }
        }
        // Capitals' rivers.
        let capitals: Vec<usize> = self
            .homelands
            .iter()
            .filter_map(|&r| self.regions[r as usize].capital.map(|c| c as usize))
            .collect();
        for cap in capitals {
            let (x, y) = self.xy(cap);
            let sw = (y * cw + x) as usize;
            let se = sw + 1;
            let nw = sw + cw as usize;
            let ne = nw + 1;
            let edges = [(sw, se), (nw, ne), (sw, nw), (se, ne)];
            let has = edges.iter().any(|&(u, v)| (parent[u] == v as u32 && river[u]) || (parent[v] == u as u32 && river[v]));
            if has {
                continue;
            }
            let mut done = false;
            for &(u, v) in &edges {
                for (u, v) in [(u, v), (v, u)] {
                    if !done && !wet[u] && parent[u] == v as u32 {
                        river[u] = true;
                        done = true;
                    }
                }
            }
            if !done {
                'outer: for &(u, v) in &edges {
                    for (u, v) in [(u, v), (v, u)] {
                        if wet[u] {
                            continue;
                        }
                        let d = (0..4).find(|&d| flanks(u, d).map_or(false, |f| f.0 == v));
                        let Some(d) = d else { continue };
                        let Some((_, a, b)) = flanks(u, d) else { continue };
                        if !self.is_land(a) || !self.is_land(b) {
                            continue;
                        }
                        if !wet[v] && parent[v] == u32::MAX {
                            continue;
                        }
                        // v's way down must not pass through u.
                        let mut z = v;
                        let mut ok = true;
                        let mut guard = 0;
                        while !wet[z] && guard < nc {
                            if z == u {
                                ok = false;
                                break;
                            }
                            z = parent[z] as usize;
                            guard += 1;
                        }
                        if ok && z != u {
                            parent[u] = v as u32;
                            river[u] = true;
                            break 'outer;
                        }
                    }
                }
            }
        }
        // Downstream of a river is river.
        let mut all: Vec<usize> = (0..nc).filter(|&c| !wet[c] && parent[c] != u32::MAX).collect();
        all.sort_by_key(|&c| (Reverse(dist[c]), c));
        for _ in 0..2 {
            for &c in &all {
                if river[c] {
                    let mut z = c;
                    let mut guard = 0;
                    while !wet[z] && parent[z] != u32::MAX && guard < nc {
                        river[z] = true;
                        z = parent[z] as usize;
                        guard += 1;
                    }
                }
            }
        }
        // No straight run past RIVER_RUN_LIMIT edges, whatever forced it (a capital's river, the
        // fallback where nothing else drains): the run's upstream part is cut, with all the river
        // above it, so that every river still ends at water.
        for _ in 0..nc {
            let mut cut: Option<usize> = None;
            for c in 0..nc {
                if !river[c] || wet[c] || parent[c] == u32::MAX {
                    continue;
                }
                let dd = parent[c] as i64 - c as i64;
                let up = c as i64 - dd;
                if up >= 0 && (up as usize) < nc && river[up as usize] && parent[up as usize] == c as u32 {
                    continue; // not the start of a run
                }
                let mut chain = vec![c];
                let mut z = c;
                while chain.len() <= nc && river[z] && !wet[z] && parent[z] != u32::MAX && parent[z] as i64 - z as i64 == dd {
                    z = parent[z] as usize;
                    chain.push(z);
                }
                let len = chain.len() - 1; // edges in the run
                if len > RIVER_RUN_LIMIT {
                    cut = Some(chain[len - RIVER_RUN_LIMIT - 1]);
                    break;
                }
            }
            let Some(x) = cut else { break };
            for c in 0..nc {
                if !river[c] {
                    continue;
                }
                let mut z = c;
                let mut steps = 0;
                while z != x && !wet[z] && parent[z] != u32::MAX && steps < nc {
                    z = parent[z] as usize;
                    steps += 1;
                }
                if z == x {
                    river[c] = false;
                }
            }
            river[x] = false;
        }
        // Emit.
        let mut count = 0;
        for c in 0..nc {
            if !river[c] || wet[c] || parent[c] == u32::MAX {
                continue;
            }
            let p = parent[c] as usize;
            let (cx, cy) = cxy(c);
            let (px, py) = cxy(p);
            let (pl, fl1, fl2, val, east) = if py == cy && px == cx + 1 {
                (plot(cx, cy), plot(cx, cy - 1), plot(cx, cy), 1u8, false)
            } else if py == cy && px == cx - 1 {
                (plot(cx - 1, cy), plot(cx - 1, cy - 1), plot(cx - 1, cy), 2u8, false)
            } else if px == cx && py == cy + 1 {
                (plot(cx - 1, cy), plot(cx - 1, cy), plot(cx, cy), 1u8, true)
            } else {
                (plot(cx - 1, cy - 1), plot(cx - 1, cy - 1), plot(cx, cy - 1), 2u8, true)
            };
            let (Some(pl), Some(a), Some(b)) = (pl, fl1, fl2) else { continue };
            if !self.is_land(a) || !self.is_land(b) {
                continue;
            }
            if self.land[a] == Land::Peak && self.land[b] == Land::Peak {
                self.land[a] = Land::Hills;
            }
            if east {
                self.river_east[pl] = val;
            } else {
                self.river_south[pl] = val;
            }
            count += 1;
        }
        self.report.river_edges = count;
        self.recount();
    }

    // ---- stage 10: ground and cover ----

    fn touches_river(&self, i: usize) -> bool {
        let (x, y) = self.xy(i);
        self.river_east[i] != 0
            || self.river_south[i] != 0
            || self.at(x - 1, y).map_or(false, |j| self.river_east[j] != 0)
            || self.at(x, y + 1).map_or(false, |j| self.river_south[j] != 0)
    }

    fn ground_cover(&mut self, rng: &mut Rng) {
        // Each plot's biome, softened at borders.
        let mut pb: Vec<Option<Biome>> = vec![None; self.np];
        for i in 0..self.np {
            let Some(r) = self.land_region(i) else { continue };
            let mut b = self.regions[r as usize].biome;
            let (x, y) = self.xy(i);
            let mut other: Option<(i32, u16)> = None;
            for dy in -2..=2i32 {
                for dx in -2..=2i32 {
                    let Some(j) = self.at(x + dx, y + dy) else { continue };
                    if let Some(o) = self.land_region(j) {
                        if o != r && self.regions[o as usize].kind.is_main() {
                            let dd = dx.abs().max(dy.abs());
                            if other.map_or(true, |(od, _)| dd < od) {
                                other = Some((dd, o));
                            }
                        }
                    }
                }
            }
            if let Some((dd, o)) = other {
                if chance(rng, if dd <= 1 { 35 } else { 15 }) {
                    b = self.regions[o as usize].biome;
                }
            }
            pb[i] = Some(b);
        }
        let veg = field(self.w, self.h, 4, rng);
        let mut groups: BTreeMap<(u16, Biome), Vec<usize>> = BTreeMap::new();
        for i in 0..self.np {
            if let (Some(b), Some(r)) = (pb[i], self.land_region(i)) {
                groups.entry((r, b)).or_default().push(i);
            }
        }
        let moist = self.moist.clone();
        let lat_row = self.lat_row.clone();
        for ((r, b), v) in groups {
            // A homeland's harsh biome (its civ asked for it) is softened: it has to feed cities.
            let home = self.regions[r as usize].kind == Kind::Homeland;
            let split = |v: &[usize], key: &dyn Fn(usize) -> i64, pct: usize| -> (Vec<usize>, Vec<usize>) {
                let mut s = v.to_vec();
                s.sort_by_key(|&i| (key(i), i));
                let k = (s.len() * pct + 50) / 100;
                let rest = s.split_off(k);
                (s, rest)
            };
            let dry = |i: usize| moist[i] as i64;
            let wet = |i: usize| -(moist[i] as i64);
            let set = |g: &mut Vec<Ground>, v: &[usize], x: Ground| {
                for &i in v {
                    g[i] = x;
                }
            };
            match b {
                Biome::Grassland => {
                    let (a, r) = split(&v, &dry, 25);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Grass);
                }
                Biome::Plains => {
                    let (a, r) = split(&v, &wet, 30);
                    set(&mut self.ground, &a, Ground::Grass);
                    set(&mut self.ground, &r, Ground::Plains);
                }
                Biome::Woodland => {
                    let (a, r) = split(&v, &dry, 40);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Grass);
                }
                Biome::Jungle => {
                    set(&mut self.ground, &v, Ground::Grass);
                    let flats: Vec<usize> = v.iter().copied().filter(|&i| self.land[i] == Land::Flat).collect();
                    let (a, _) = split(&flats, &wet, 12);
                    set(&mut self.ground, &a, Ground::Marsh);
                }
                Biome::Desert if home => {
                    let (g, rest) = split(&v, &wet, 15);
                    set(&mut self.ground, &g, Ground::Grass);
                    let (a, r) = split(&rest, &wet, 41);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Desert);
                }
                Biome::Desert => {
                    let (a, r) = split(&v, &wet, 30);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Desert);
                }
                Biome::Tundra if home => {
                    let (g, rest) = split(&v, &wet, 15);
                    set(&mut self.ground, &g, Ground::Grass);
                    let (a, r) = split(&rest, &dry, 41);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Tundra);
                }
                Biome::Tundra => {
                    // Snow on up to a tenth of it, only in the map's top tenth of latitude.
                    let w = self.w;
                    let north = |i: usize| -(((i as i32 / w) * 64 + (veg[i] % 64)) as i64);
                    let polar: Vec<usize> =
                        v.iter().copied().filter(|&i| lat_row[i / w as usize] >= 90).collect();
                    let (mut sn, _) = split(&polar, &north, 100);
                    sn.truncate((v.len() * 10 + 50) / 100);
                    set(&mut self.ground, &sn, Ground::Snow);
                    let rest: Vec<usize> = v.iter().copied().filter(|i| !sn.contains(i)).collect();
                    let (a, r) = split(&rest, &dry, 17);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Tundra);
                }
                Biome::Snow if home => {
                    let w = self.w;
                    let north = |i: usize| -(((i as i32 / w) * 64 + (veg[i] % 64)) as i64);
                    let (sn, rest) = split(&v, &north, 25);
                    set(&mut self.ground, &sn, Ground::Snow);
                    let (a, r) = split(&rest, &dry, 40);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Tundra);
                }
                Biome::Snow => {
                    let w = self.w;
                    let south = |i: usize| ((i as i32 / w) * 64 + (veg[i] % 64)) as i64;
                    let (a, r) = split(&v, &south, 40);
                    set(&mut self.ground, &a, Ground::Tundra);
                    set(&mut self.ground, &r, Ground::Snow);
                }
                Biome::Highland => {
                    let (a, r) = split(&v, &dry, 50);
                    set(&mut self.ground, &a, Ground::Plains);
                    set(&mut self.ground, &r, Ground::Grass);
                }
                Biome::Marsh => {
                    let (a, r) = split(&v, &wet, if home { 30 } else { 45 });
                    set(&mut self.ground, &a, Ground::Marsh);
                    set(&mut self.ground, &r, Ground::Grass);
                }
            }
            // Cover.
            let cand: Vec<usize> = v
                .iter()
                .copied()
                .filter(|&i| self.land[i] != Land::Peak && !self.protect[i])
                .collect();
            let byveg = |i: usize| -(veg[i] as i64);
            let (pct, cov) = match b {
                Biome::Woodland => (55, Cover::Forest),
                Biome::Grassland => (22, Cover::Forest),
                Biome::Plains => (14, Cover::Forest),
                Biome::Tundra => (30, Cover::Forest),
                Biome::Snow => (5, Cover::Forest),
                Biome::Highland => (20, Cover::Forest),
                Biome::Jungle => (if home { 40 } else { 55 }, Cover::Jungle),
                _ => (0, Cover::None),
            };
            if pct > 0 {
                let (a, _) = split(&cand, &byveg, pct);
                for i in a {
                    if self.ground[i] != Ground::Desert {
                        self.cover[i] = cov;
                    }
                }
            }
            if b == Biome::Marsh {
                let marsh: Vec<usize> = cand.iter().copied().filter(|&i| self.ground[i] == Ground::Marsh).collect();
                let (a, _) = split(&marsh, &byveg, 20);
                for i in a {
                    self.cover[i] = Cover::Jungle;
                }
            }
        }
        // The north coast is cold whatever its region's biome: outside the homelands the northernmost
        // rows of the main continent are tundra, with snow on part of the two last ones.
        let top = (0..self.np)
            .filter(|&i| self.land_region(i).map_or(false, |r| self.regions[r as usize].kind.is_main()))
            .map(|i| self.xy(i).1)
            .max()
            .unwrap_or(-1);
        for i in 0..self.np {
            let Some(r) = self.land_region(i) else { continue };
            let y = self.xy(i).1;
            if y <= top - NORTH_ROWS || self.regions[r as usize].kind == Kind::Homeland {
                continue;
            }
            if self.cover[i] == Cover::Jungle {
                self.cover[i] = Cover::None;
            }
            self.ground[i] = if self.ground[i] == Ground::Snow || (y > top - 2 && moist[i] % 2 == 0) { Ground::Snow } else { Ground::Tundra };
        }
        // Desert ground: flood plains, scrub, oases.
        let mut rest: Vec<usize> = Vec::new();
        for i in 0..self.np {
            if !self.is_land(i) || self.ground[i] != Ground::Desert {
                continue;
            }
            self.cover[i] = Cover::None;
            if self.land[i] == Land::Flat && self.touches_river(i) {
                self.cover[i] = Cover::FloodPlains;
            } else if self.land[i] != Land::Peak {
                rest.push(i);
            }
        }
        rest.sort_by_key(|&i| (Reverse(veg[i]), i));
        let k = (rest.len() * 15 + 50) / 100;
        for &i in &rest[..k] {
            self.cover[i] = Cover::Scrub;
        }
        for i in 0..self.np {
            if self.is_land(i)
                && self.ground[i] == Ground::Desert
                && self.land[i] == Land::Flat
                && self.cover[i] == Cover::None
                && !self.protect[i]
                && !self.touches_river(i)
                && !self.n8(i).any(|j| self.cover[j] == Cover::Oasis)
                && chance(rng, 3)
            {
                self.cover[i] = Cover::Oasis;
            }
        }
        // A capital's fat cross: at most a third of its land barren (desert without flood plains
        // or oasis, or snow); the barren plots nearest the capital are softened first.
        let caps: Vec<usize> = self.regions.iter().filter_map(|r| r.capital.map(|c| c as usize)).collect();
        for cap in caps {
            let cxy = self.xy(cap);
            let mut land: Vec<usize> = Vec::new();
            for dy in -2..=2i32 {
                for dx in -2..=2i32 {
                    if dx.abs() == 2 && dy.abs() == 2 {
                        continue;
                    }
                    if let Some(j) = self.at(cxy.0 + dx, cxy.1 + dy) {
                        if self.is_land(j) {
                            land.push(j);
                        }
                    }
                }
            }
            let barren = |g: &Gen, j: usize| {
                g.ground[j] == Ground::Snow
                    || (g.ground[j] == Ground::Desert && !matches!(g.cover[j], Cover::FloodPlains | Cover::Oasis))
            };
            let mut bad: Vec<usize> = land.iter().copied().filter(|&j| barren(self, j)).collect();
            bad.sort_by_key(|&j| (d2(self.xy(j), cxy), j));
            let allowed = land.len() / 3;
            let excess = bad.len().saturating_sub(allowed);
            for &j in bad.iter().take(excess) {
                if self.ground[j] == Ground::Snow {
                    self.ground[j] = Ground::Tundra;
                } else {
                    self.ground[j] = Ground::Plains;
                    if self.cover[j] == Cover::Scrub {
                        self.cover[j] = Cover::None;
                    }
                }
            }
        }
    }

    // ---- stage 11: seas ----

    /// Splits `plots` (one connected water area, sorted) into `k` seas by farthest-point seeds
    /// and nearest-seed labelling (steps over these plots, 8 directions, x wrapping).
    fn split_water(&self, plots: &[usize], k: usize) -> Vec<Vec<usize>> {
        if k <= 1 || plots.len() < 2 {
            return vec![plots.to_vec()];
        }
        let mut inset = vec![false; self.np];
        for &i in plots {
            inset[i] = true;
        }
        let bfs = |src: &[usize]| -> Vec<i32> {
            let mut d = vec![i32::MAX; self.np];
            let mut q = VecDeque::new();
            for &s in src {
                d[s] = 0;
                q.push_back(s);
            }
            while let Some(i) = q.pop_front() {
                for j in self.n8w(i) {
                    if inset[j] && d[j] == i32::MAX {
                        d[j] = d[i] + 1;
                        q.push_back(j);
                    }
                }
            }
            d
        };
        let far = |d: &[i32]| -> usize {
            let mut b = plots[0];
            for &i in plots {
                let di = if d[i] == i32::MAX { i32::MAX - 1 } else { d[i] };
                let db = if d[b] == i32::MAX { i32::MAX - 1 } else { d[b] };
                if di > db {
                    b = i;
                }
            }
            b
        };
        let d0 = bfs(&[plots[0]]);
        let mut seeds = vec![far(&d0)];
        while seeds.len() < k {
            let d = bfs(&seeds);
            let f = far(&d);
            if d[f] == 0 {
                break;
            }
            seeds.push(f);
        }
        // Label.
        let mut lab = vec![u32::MAX; self.np];
        let mut q = VecDeque::new();
        for (s, &i) in seeds.iter().enumerate() {
            lab[i] = s as u32;
            q.push_back(i);
        }
        while let Some(i) = q.pop_front() {
            for j in self.n8w(i) {
                if inset[j] && lab[j] == u32::MAX {
                    lab[j] = lab[i];
                    q.push_back(j);
                }
            }
        }
        let mut out = vec![Vec::new(); seeds.len()];
        for &i in plots {
            let l = if lab[i] == u32::MAX {
                let xy = self.xy(i);
                (0..seeds.len()).min_by_key(|&s| (d2w(self.w, self.xy(seeds[s]), xy), s)).unwrap_or(0) as u32
            } else {
                lab[i]
            };
            out[l as usize].push(i);
        }
        out.retain(|v| !v.is_empty());
        out
    }

    fn make_seas(&mut self) {
        let st = self.p.sea_target.max(1) as usize;
        let smin = self.p.sea_min.max(1) as usize;
        let rounds = |size: usize| (size + st / 2) / st;
        let mut seas: Vec<SeaPlan> = Vec::new();
        // Basins.
        let mut basin_plots: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
        for i in 0..self.np {
            if !self.is_land(i) && self.kind_of(i) == Some(Kind::Basin) {
                basin_plots.entry(self.region[i]).or_default().push(i);
            }
        }
        for (r, v) in &basin_plots {
            let k = rounds(v.len()).max(1);
            for part in self.split_water(v, k) {
                seas.push(SeaPlan { plots: part.iter().map(|&i| i as u32).collect(), lake: false, basin: Some(*r) });
            }
        }
        for (s, sp) in seas.iter().enumerate() {
            for &i in &sp.plots {
                self.sea[i as usize] = s as u16;
            }
        }
        // Other water, per 8-connected component of what is left (x wrapping).
        let mut seen = vec![false; self.np];
        for s0 in 0..self.np {
            if seen[s0] || self.is_land(s0) || self.sea[s0] != NO_SEA {
                continue;
            }
            let mut comp = vec![s0];
            seen[s0] = true;
            let mut k = 0;
            while k < comp.len() {
                let i = comp[k];
                k += 1;
                for j in self.n8w(i) {
                    if !seen[j] && !self.is_land(j) && self.sea[j] == NO_SEA {
                        seen[j] = true;
                        comp.push(j);
                    }
                }
            }
            comp.sort();
            if comp.len() < smin {
                // Joins a neighbouring sea when it touches one.
                let mut join = NO_SEA;
                'f: for &i in &comp {
                    for j in self.n8w(i) {
                        if self.sea[j] != NO_SEA {
                            join = self.sea[j];
                            break 'f;
                        }
                    }
                }
                if join != NO_SEA {
                    for &i in &comp {
                        self.sea[i] = join;
                        seas[join as usize].plots.push(i as u32);
                    }
                }
                continue;
            }
            let k = rounds(comp.len()).max(1);
            for part in self.split_water(&comp, k) {
                let id = seas.len() as u16;
                for &i in &part {
                    self.sea[i] = id;
                }
                seas.push(SeaPlan { plots: part.iter().map(|&i| i as u32).collect(), lake: false, basin: None });
            }
        }
        // Lakes: the only sea of a body that touches neither the north nor the south edge (the
        // west and east columns are not edges: the map wraps there).
        let (label, _) = self.water_bodies();
        let mut body_seas: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        let mut body_edge: BTreeMap<u32, bool> = BTreeMap::new();
        for i in 0..self.np {
            if label[i] == u32::MAX {
                continue;
            }
            if self.ns_dist(i) == 0 {
                body_edge.insert(label[i], true);
            }
        }
        for (s, sp) in seas.iter().enumerate() {
            if let Some(&i) = sp.plots.first() {
                let l = label[i as usize];
                let v = body_seas.entry(l).or_default();
                if !v.contains(&s) {
                    v.push(s);
                }
            }
        }
        for (l, v) in &body_seas {
            if v.len() == 1 && !body_edge.contains_key(l) {
                seas[v[0]].lake = true;
            }
        }
        for sp in seas.iter_mut() {
            sp.plots.sort();
        }
        self.report.seas = seas.len() as u32;
        self.report.lakes = seas.iter().filter(|s| s.lake).count() as u32;
        self.seas = seas;
    }

    // ---- stage 12: floors ----

    /// Steps over passable land from `s`, searched only up to `max` steps (`i32::MAX` beyond).
    fn steps_within(&self, s: usize, max: i32) -> Vec<i32> {
        let mut d = vec![i32::MAX; self.np];
        if !self.hab(s) {
            return d;
        }
        d[s] = 0;
        let mut q = VecDeque::new();
        q.push_back(s);
        while let Some(i) = q.pop_front() {
            if d[i] >= max {
                continue;
            }
            for j in self.n8(i) {
                if self.hab(j) && d[j] == i32::MAX {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
        d
    }

    fn steps_from(&self, s: usize) -> Vec<i32> {
        let mut d = vec![i32::MAX; self.np];
        if !self.hab(s) {
            return d;
        }
        d[s] = 0;
        let mut q = VecDeque::new();
        q.push_back(s);
        while let Some(i) = q.pop_front() {
            for j in self.n8(i) {
                if self.hab(j) && d[j] == i32::MAX {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
        d
    }

    /// Minimum number of passable plots whose loss parts `a` from `b` (plots within 2 of either
    /// not counted), capped at `cap`.
    fn min_cut(&self, a: usize, b: usize, cap: i32) -> i32 {
        const BIG: i32 = 1 << 20;
        let n = self.np;
        let mut head: Vec<Vec<u32>> = vec![Vec::new(); 2 * n];
        let mut to: Vec<u32> = Vec::new();
        let mut cp: Vec<i32> = Vec::new();
        let mut add = |head: &mut Vec<Vec<u32>>, u: usize, v: usize, c: i32| {
            head[u].push(to.len() as u32);
            to.push(v as u32);
            cp.push(c);
            head[v].push(to.len() as u32);
            to.push(u as u32);
            cp.push(0);
        };
        let (pa, pb) = (self.xy(a), self.xy(b));
        for p in 0..n {
            if !self.hab(p) && p != a && p != b {
                continue;
            }
            let xy = self.xy(p);
            let near = cheb(xy, pa) <= 2 || cheb(xy, pb) <= 2;
            add(&mut head, 2 * p, 2 * p + 1, if near { BIG } else { 1 });
            for q in self.n8(p) {
                if self.hab(q) || q == a || q == b {
                    add(&mut head, 2 * p + 1, 2 * q, BIG);
                }
            }
        }
        let (s, t) = (2 * a, 2 * b + 1);
        let mut flow = 0;
        while flow < cap {
            let mut prev: Vec<i32> = vec![-1; 2 * n];
            let mut seen = vec![false; 2 * n];
            seen[s] = true;
            let mut q = VecDeque::new();
            q.push_back(s);
            while let Some(u) = q.pop_front() {
                if u == t {
                    break;
                }
                for &e in &head[u] {
                    let v = to[e as usize] as usize;
                    if cp[e as usize] > 0 && !seen[v] {
                        seen[v] = true;
                        prev[v] = e as i32;
                        q.push_back(v);
                    }
                }
            }
            if !seen[t] {
                break;
            }
            let mut v = t;
            while v != s {
                let e = prev[v] as usize;
                cp[e] -= 1;
                cp[e ^ 1] += 1;
                v = to[e ^ 1] as usize;
            }
            flow += 1;
        }
        flow
    }

    fn floors(&mut self) {
        let mut viol: Vec<String> = Vec::new();
        let n = self.homelands.len();
        let hb = self.hb as u32;
        // F1.
        let habs: Vec<u32> = (0..n).map(|c| self.regions[self.homes[c] as usize].habitable).collect();
        self.report.home_habitable = habs.clone();
        let (mn, mx) = (habs.iter().copied().min().unwrap_or(0), habs.iter().copied().max().unwrap_or(0));
        if mn * 100 < hb * 85 {
            viol.push(format!("F1 smallest homeland {} < 85% of {}", mn, hb));
        }
        if mx * 100 > mn * 135 {
            viol.push(format!("F1 homelands {}..{} differ by more than 35%", mn, mx));
        }
        // F2 and the soft cut.
        let caps: Vec<Option<usize>> = (0..n).map(|c| self.regions[self.homes[c] as usize].capital.map(|x| x as usize)).collect();
        let mut cuts = vec![-1; n];
        if caps.iter().any(|c| c.is_none()) {
            viol.push("F2 a homeland has no capital".into());
        } else if n >= 2 {
            let side: Vec<i8> = (0..n).map(|c| self.regions[self.homes[c] as usize].side).collect();
            for c in 0..n {
                let d = self.steps_from(caps[c].expect("capital"));
                let mut best: Option<(i32, usize)> = None;
                for o in 0..n {
                    if o == c || (self.theme == Theme::TwinLands && side[o] != side[c]) {
                        continue;
                    }
                    let dd = d[caps[o].expect("capital")];
                    if dd != i32::MAX && best.map_or(true, |(b, _)| dd < b) {
                        best = Some((dd, o));
                    }
                }
                match best {
                    None => viol.push(format!("F2 capital of civ {} reaches no other capital", c)),
                    Some((dd, o)) => {
                        if dd > 30 {
                            viol.push(format!("F2 civ {}: nearest capital {} steps away", c, dd));
                        }
                        cuts[c] = self.min_cut(caps[c].expect("capital"), caps[o].expect("capital"), 16);
                    }
                }
            }
        }
        self.report.choke = cuts.iter().filter(|&&x| x >= 0 && x <= 3).count() as u32;
        self.report.cuts = cuts;
        // F3.
        let coastal = (0..n).filter(|&c| self.regions[self.homes[c] as usize].coastal).count();
        self.report.coastal_homes = coastal as u32;
        if coastal * 10 < n * 6 {
            viol.push(format!("F3 {} of {} homelands coastal", coastal, n));
        }
        let coast_civs: Vec<usize> = (0..n).filter(|&c| self.p.homes.get(c).map_or(false, |p| p.coast)).collect();
        if coastal >= coast_civs.len() {
            for &c in &coast_civs {
                if !self.regions[self.homes[c] as usize].coastal {
                    viol.push(format!("F3 civ {} wants coast", c));
                }
            }
        }
        // F4.
        let nt = self.ranges().len() as u8;
        let tiers: Vec<u8> = self
            .regions
            .iter()
            .filter(|r| r.kind == Kind::FarShore)
            .map(|r| r.tier.unwrap_or(nt))
            .collect();
        self.report.far_tiers = tiers.clone();
        for r in 0..self.regions.len() {
            if self.regions[r].kind != Kind::FarShore {
                continue;
            }
            let (mut x0, mut y0, mut x1, mut y1, mut e) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN, i32::MAX);
            for i in 0..self.np {
                if self.region[i] == r as u16 && self.is_land(i) {
                    let (x, y) = self.xy(i);
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                    e = e.min(self.ns_dist(i));
                }
            }
            if e != i32::MAX {
                self.report.far_boxes.push((x1 - x0 + 1, y1 - y0 + 1));
                self.report.far_edge.push(e);
            }
        }
        let need = self.far_need();
        if tiers.len() < need {
            viol.push(format!("F4 {} far shores, {} needed", tiers.len(), need));
        }
        if tiers.iter().any(|&t| t >= nt) {
            viol.push("F4 a far shore out of range".into());
        }
        if tiers.len() >= 2 && !tiers.iter().any(|&t| t >= 1) {
            viol.push("F4 no far shore past the first range".into());
        }
        // F5.
        for c in 0..n {
            let r = self.homes[c];
            if let Some(cap) = caps[c] {
                let own = self.fat_cross_own(cap, r);
                let need = if self.coast_adj(cap) { 9 } else { 12 };
                if own < need {
                    viol.push(format!("F5 civ {}: {} own plots around the capital", c, own));
                }
            }
        }
        // F7: room within 10 steps, the largest at most twice the smallest.
        if caps.iter().all(|c| c.is_some()) {
            self.report.room = self.room(&caps.iter().map(|c| c.expect("capital")).collect::<Vec<_>>());
            if n >= 2 {
                let (lo, hi) = (
                    self.report.room.iter().copied().min().unwrap_or(0),
                    self.report.room.iter().copied().max().unwrap_or(0),
                );
                if hi > lo * 2 {
                    viol.push(format!("F7 room {}..{} differs by more than 2x", lo, hi));
                }
            }
        }
        // F6.
        if !self.rivers_ok() {
            viol.push("F6 a river does not end in water".into());
        }
        let (lm, _) = self.landmasses();
        let mut mass_regions: BTreeMap<u32, Vec<u16>> = BTreeMap::new();
        for i in 0..self.np {
            if let Some(r) = self.land_region(i) {
                let v = mass_regions.entry(lm[i]).or_default();
                if !v.contains(&r) {
                    v.push(r);
                }
            }
        }
        for (_, rs) in &mass_regions {
            let kinds: Vec<&Region> = rs.iter().map(|&r| &self.regions[r as usize]).collect();
            let shores = kinds.iter().filter(|r| matches!(r.kind, Kind::FarShore | Kind::Islet)).count();
            if shores > 0 && rs.len() > 1 {
                viol.push("F6 a far shore or islet touches other land".into());
            }
            if self.theme == Theme::TwinLands {
                let sides: Vec<i8> = kinds.iter().filter(|r| r.kind == Kind::Homeland).map(|r| r.side).collect();
                if sides.iter().any(|&s| s != sides[0]) {
                    viol.push("F6 the twin lands touch".into());
                }
            }
        }
        // Other measures.
        self.report.land = (0..self.np).filter(|&i| self.is_land(i)).count() as u32;
        self.report.peaks = (0..self.np).filter(|&i| self.land[i] == Land::Peak).count() as u32;
        self.report.violations = viol;
    }

    /// Room per civ (the capitals in civ order): passable land plots whose nearest capital over
    /// land is this one, at most 10 steps away; ties go to the lower civ index.
    fn room(&self, caps: &[usize]) -> Vec<u32> {
        let dists: Vec<Vec<i32>> = caps.iter().map(|&c| self.steps_within(c, 10)).collect();
        self.room_of(&dists)
    }

    /// Room per civ from each capital's step distances (civ order).
    fn room_of(&self, dists: &[Vec<i32>]) -> Vec<u32> {
        let mut best: Vec<(i32, usize)> = vec![(i32::MAX, usize::MAX); self.np];
        for (c, d) in dists.iter().enumerate() {
            for i in 0..self.np {
                if d[i] <= 10 && (d[i], c) < best[i] {
                    best[i] = (d[i], c);
                }
            }
        }
        let mut room = vec![0u32; dists.len()];
        for b in best {
            if b.1 != usize::MAX {
                room[b.1] += 1;
            }
        }
        room
    }

    /// Landmasses (8-connected, x wrapping, so that F6 sees land touching across the seam).
    fn landmasses(&self) -> (Vec<u32>, usize) {
        let mut lm = vec![u32::MAX; self.np];
        let mut k = 0u32;
        for s in 0..self.np {
            if !self.is_land(s) || lm[s] != u32::MAX {
                continue;
            }
            lm[s] = k;
            let mut q = vec![s];
            while let Some(i) = q.pop() {
                for j in self.n8w(i) {
                    if self.is_land(j) && lm[j] == u32::MAX {
                        lm[j] = k;
                        q.push(j);
                    }
                }
            }
            k += 1;
        }
        (lm, k as usize)
    }

    fn rivers_ok(&self) -> bool {
        rivers_ok(self.w, self.h, &self.land, &self.river_east, &self.river_south)
    }

    fn into_world(self) -> World {
        World {
            w: self.w,
            h: self.h,
            theme: self.theme,
            land: self.land,
            ground: self.ground,
            cover: self.cover,
            river_east: self.river_east,
            river_south: self.river_south,
            region: self.region,
            regions: self.regions,
            borders: self.borders,
            sea: self.sea,
            seas: self.seas,
            homes: self.homes,
            attempts: 1,
            report: self.report,
        }
    }
}

/// Every river edge has two land flanks, and followed downstream ends at a wet corner.
fn rivers_ok(w: i32, h: i32, land: &[Land], re: &[u8], rs: &[u8]) -> bool {
    let cw = w + 1;
    let nc = ((w + 1) * (h + 1)) as usize;
    let plot = |x: i32, y: i32| -> Option<usize> {
        if x >= 0 && y >= 0 && x < w && y < h {
            Some((y * w + x) as usize)
        } else {
            None
        }
    };
    let is_land = |x: i32, y: i32| plot(x, y).map_or(false, |i| land[i] != Land::Ocean);
    let mut next = vec![u32::MAX; nc];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if re[i] != 0 {
                if !is_land(x, y) || !is_land(x + 1, y) {
                    return false;
                }
                let (lo, hi) = (((y) * cw + x + 1) as usize, ((y + 1) * cw + x + 1) as usize);
                let (from, to) = if re[i] == 1 { (lo, hi) } else { (hi, lo) };
                if next[from] != u32::MAX && next[from] != to as u32 {
                    return false;
                }
                next[from] = to as u32;
            }
            if rs[i] != 0 {
                if !is_land(x, y) || !is_land(x, y - 1) {
                    return false;
                }
                let (l, r) = ((y * cw + x) as usize, (y * cw + x + 1) as usize);
                let (from, to) = if rs[i] == 1 { (l, r) } else { (r, l) };
                if next[from] != u32::MAX && next[from] != to as u32 {
                    return false;
                }
                next[from] = to as u32;
            }
        }
    }
    let wet = |c: usize| {
        let (cx, cy) = ((c as i32) % cw, (c as i32) / cw);
        [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)].iter().any(|&(x, y)| !is_land(x, y))
    };
    for c in 0..nc {
        if next[c] == u32::MAX {
            continue;
        }
        let mut z = c;
        let mut steps = 0;
        while next[z] != u32::MAX {
            z = next[z] as usize;
            steps += 1;
            if steps > nc {
                return false;
            }
        }
        if !wet(z) {
            return false;
        }
    }
    true
}

// ------------------------------------------------------------------------------------------------
// Views
// ------------------------------------------------------------------------------------------------

impl World {
    pub fn idx(&self, x: i32, y: i32) -> usize {
        (y * self.w + x) as usize
    }

    /// The longest straight run of river edges: consecutive edges of one river in one direction
    /// (at most [`RIVER_RUN_LIMIT`]).
    pub fn longest_straight_run(&self) -> usize {
        let (w, h) = (self.w as usize, self.h as usize);
        let cw = w + 1;
        let nc = cw * (h + 1);
        let mut next = vec![usize::MAX; nc];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (lo, hi) = (y * cw + x + 1, (y + 1) * cw + x + 1);
                match self.river_east[i] {
                    1 => next[lo] = hi,
                    2 => next[hi] = lo,
                    _ => {}
                }
                let (l, r) = (y * cw + x, y * cw + x + 1);
                match self.river_south[i] {
                    1 => next[l] = r,
                    2 => next[r] = l,
                    _ => {}
                }
            }
        }
        let mut best = 0;
        for c in 0..nc {
            if next[c] == usize::MAX {
                continue;
            }
            let d = next[c] as i64 - c as i64;
            let prev = c as i64 - d;
            if prev >= 0 && (prev as usize) < nc && next[prev as usize] == c {
                continue;
            }
            let (mut z, mut len) = (c, 0);
            while next[z] != usize::MAX && next[z] as i64 - z as i64 == d && len <= nc {
                z = next[z];
                len += 1;
            }
            best = best.max(len);
        }
        best
    }

    /// Every river edge has land on both sides and, followed downstream, ends at water.
    pub fn rivers_ok(&self) -> bool {
        rivers_ok(self.w, self.h, &self.land, &self.river_east, &self.river_south)
    }

    /// Three views, north row first: regions (homelands a-z by civ, other land A-Z by region id,
    /// `~` open ocean, `-` planned sea, `^` peak, `@` capital, `*` site, `=` pass), relief and
    /// rivers (`.` flat, `n` hills, `^` peak, `|` river on the east edge, `_` on the south edge,
    /// `L` both), and ground and cover (`g p d t s m` ground; `F` forest, `J` jungle, `:` scrub,
    /// `%` flood plains, `o` oasis).
    pub fn ascii(&self) -> String {
        let mut site = vec![0u8; self.land.len()];
        let mut pass = vec![false; self.land.len()];
        for r in &self.regions {
            for (k, &s) in r.sites.iter().enumerate() {
                site[s as usize] = if k == 0 && r.capital == Some(s) { 2 } else { 1 };
            }
        }
        for b in &self.borders {
            for &p in &b.passes {
                pass[p as usize] = true;
            }
        }
        let mut s = String::new();
        for y in (0..self.h).rev() {
            let mut a = String::new();
            let mut b = String::new();
            let mut c = String::new();
            for x in 0..self.w {
                let i = self.idx(x, y);
                let r = self.region[i];
                let land = self.land[i];
                a.push(if land == Land::Ocean {
                    if r == NO_REGION {
                        '~'
                    } else {
                        '-'
                    }
                } else if site[i] == 2 {
                    '@'
                } else if site[i] == 1 {
                    '*'
                } else if pass[i] {
                    '='
                } else if land == Land::Peak {
                    '^'
                } else if r == NO_REGION {
                    '?'
                } else {
                    let reg = &self.regions[r as usize];
                    match (reg.kind, reg.civ) {
                        (Kind::Homeland, Some(cv)) => (b'a' + (cv % 26) as u8) as char,
                        _ => (b'A' + (r % 26) as u8) as char,
                    }
                });
                b.push(if land == Land::Ocean {
                    '~'
                } else if self.river_east[i] != 0 && self.river_south[i] != 0 {
                    'L'
                } else if self.river_east[i] != 0 {
                    '|'
                } else if self.river_south[i] != 0 {
                    '_'
                } else {
                    match land {
                        Land::Peak => '^',
                        Land::Hills => 'n',
                        _ => '.',
                    }
                });
                c.push(if land == Land::Ocean {
                    '~'
                } else if land == Land::Peak {
                    '^'
                } else {
                    match self.cover[i] {
                        Cover::Forest => 'F',
                        Cover::Jungle => 'J',
                        Cover::Scrub => ':',
                        Cover::FloodPlains => '%',
                        Cover::Oasis => 'o',
                        Cover::None => match self.ground[i] {
                            Ground::Grass => 'g',
                            Ground::Plains => 'p',
                            Ground::Desert => 'd',
                            Ground::Tundra => 't',
                            Ground::Snow => 's',
                            Ground::Marsh => 'm',
                        },
                    }
                });
            }
            s += &a;
            s += "  ";
            s += &b;
            s += "  ";
            s += &c;
            s.push('\n');
        }
        s += "regions:";
        for (k, r) in self.regions.iter().enumerate() {
            if r.kind == Kind::Basin {
                continue;
            }
            let ch = match (r.kind, r.civ) {
                (Kind::Homeland, Some(cv)) => (b'a' + (cv % 26) as u8) as char,
                _ => (b'A' + (k as u16 % 26) as u8) as char,
            };
            let mut e = format!(" {}={:?}/{}/{}", ch, r.kind, r.biome.letter(), r.habitable);
            if let Some(t) = r.tier {
                e += &format!("/t{}", t);
            }
            if r.walled {
                e += "/W";
            }
            s += &e;
        }
        s.push('\n');
        s += &self.report.summary();
        s
    }
}

// ------------------------------------------------------------------------------------------------
// Tests
// ------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn params(size: usize, n: usize) -> Params {
        let (w, h) = dims(size);
        Params::new(w, h, vec![HomePref::default(); n])
    }

    fn gen(p: &Params, seed: u32) -> World {
        generate(p, &mut Rng::new(seed))
    }

    /// The Shelf: the whole edge row; ice only on water, off every site and island; the open sea
    /// still one body round the south; and most worlds with a road (two landfalls).
    #[test]
    fn the_shelf_rings_the_north_and_shuts_nobody_in() {
        let (mut two, mut none) = (0, 0);
        for (size, n) in [(0, 2), (1, 3), (2, 5), (3, 7)] {
            for seed in 1..=10 {
                let p = params(size, n);
                let wd = gen(&p, seed);
                let ice = shelf(&wd, p.ocean_min);
                let (w, h) = (wd.w as usize, wd.h as usize);
                let is = |x: usize, y: usize| ice.binary_search(&((y * w + x) as u32)).is_ok();
                assert!((0..w).all(|x| is(x, h - 1)), "size {size} seed {seed}: the edge row is not whole");
                for &i in &ice {
                    assert!(wd.land[i as usize].is_water());
                    for j in nb(wd.w, wd.h, i as usize, &D8) {
                        let shore = wd.region[j] != NO_REGION && matches!(wd.regions[wd.region[j] as usize].kind, Kind::FarShore | Kind::Islet);
                        assert!(wd.land[j].is_water() || !shore, "size {size} seed {seed}: ice on an island");
                    }
                    for r in &wd.regions {
                        for &s in &r.sites {
                            let d = chebw(wd.w, (i as i32 % wd.w, i as i32 / wd.w), (s as i32 % wd.w, s as i32 / wd.w));
                            assert!(d > LANDFALL_SITE || i as usize / w == h - 1);
                        }
                    }
                }
                let falls = (0..w).filter(|&x| is(x, h - 2) && !is((x + w - 1) % w, h - 2)).count();
                two += (falls == 2) as i32;
                none += (falls == 0) as i32;
            }
        }
        println!("of 40 worlds: {two} with two landfalls, {none} with none");
        assert!(two >= 24, "a road on {two} of 40 worlds");
    }

    /// Structural invariants that hold for any world, floors or not.
    fn invariants(wd: &World, p: &Params) -> Vec<String> {
        let mut bad = Vec::new();
        let (w, h) = (wd.w, wd.h);
        let np = (w * h) as usize;
        for v in [wd.land.len(), wd.ground.len(), wd.cover.len(), wd.region.len(), wd.sea.len()] {
            if v != np {
                bad.push("a per-plot vector has the wrong length".to_string());
            }
        }
        let n = p.homes.len().max(1);
        // Homes: a permutation of the homeland regions.
        let mut hl: Vec<u16> =
            (0..wd.regions.len() as u16).filter(|&r| wd.regions[r as usize].kind == Kind::Homeland).collect();
        let mut homes = wd.homes.clone();
        hl.sort();
        homes.sort();
        if homes != hl || wd.homes.len() != n {
            bad.push(format!("homes {:?} are not the {} homeland regions", wd.homes, n));
        }
        for (c, &r) in wd.homes.iter().enumerate() {
            let reg = &wd.regions[r as usize];
            if reg.civ != Some(c as u16) {
                bad.push(format!("homeland {} does not name civ {}", r, c));
            }
            match reg.capital {
                None => bad.push(format!("civ {} has no capital", c)),
                Some(cap) => {
                    let cap = cap as usize;
                    if !wd.land[cap].habitable() || wd.region[cap] != r {
                        bad.push(format!("civ {}: capital not habitable in its region", c));
                    }
                    if reg.sites.first() != Some(&(cap as u32)) {
                        bad.push(format!("civ {}: sites do not start with the capital", c));
                    }
                }
            }
        }
        for r in &wd.regions {
            for &s in &r.sites {
                let s = s as usize;
                if !wd.land[s].habitable() || matches!(wd.cover[s], Cover::Forest | Cover::Jungle) {
                    bad.push("a site on a peak, water, forest or jungle".to_string());
                }
            }
        }
        // Land regions 4-connected; main-continent land never within 2 of an edge; far shores and
        // islets off the two seam columns and 3+ from the north and south edges.
        for (id, reg) in wd.regions.iter().enumerate() {
            if !reg.kind.is_land() {
                continue;
            }
            let plots: Vec<usize> =
                (0..np).filter(|&i| wd.region[i] == id as u16 && wd.land[i] != Land::Ocean).collect();
            if plots.is_empty() {
                continue;
            }
            let mut seen = vec![false; np];
            let mut q = vec![plots[0]];
            seen[plots[0]] = true;
            let mut c = 0;
            while let Some(i) = q.pop() {
                c += 1;
                for j in nb(w, h, i, &D4) {
                    if !seen[j] && wd.region[j] == id as u16 && wd.land[j] != Land::Ocean {
                        seen[j] = true;
                        q.push(j);
                    }
                }
            }
            if c != plots.len() {
                bad.push(format!("region {} ({:?}) is not 4-connected", id, reg.kind));
            }
        }
        for i in 0..np {
            let (x, y) = ((i as i32) % w, (i as i32) / w);
            if wd.land[i] != Land::Ocean {
                let shore = wd.region[i] != NO_REGION
                    && matches!(wd.regions[wd.region[i] as usize].kind, Kind::FarShore | Kind::Islet);
                if shore {
                    if x < 1 || x > w - 2 || y < 3 || y > h - 4 {
                        bad.push("far shore or islet on a seam column or within 3 of the north or south edge".to_string());
                    }
                } else if x < 2 || y < 2 || x >= w - 2 || y >= h - 2 {
                    bad.push("main-continent land within 2 of the map edge".to_string());
                }
                if wd.region[i] == NO_REGION || !wd.regions[wd.region[i] as usize].kind.is_land() {
                    bad.push("a land plot without a land region".to_string());
                }
                if wd.sea[i] != NO_SEA {
                    bad.push("a land plot in a sea".to_string());
                }
                if matches!(wd.cover[i], Cover::FloodPlains | Cover::Oasis) && wd.land[i] != Land::Flat {
                    bad.push("flood plains or oasis off flat land".to_string());
                }
            }
        }
        // Rivers.
        if !wd.rivers_ok() {
            bad.push("a river with a water flank or not ending in water".to_string());
        }
        // Seas: every water plot of a body of sea_min+ plots in exactly one sea; plots sorted.
        let mut count = vec![0u32; np];
        for (k, s) in wd.seas.iter().enumerate() {
            if s.plots.windows(2).any(|v| v[0] >= v[1]) {
                bad.push("sea plots not sorted".to_string());
            }
            for &i in &s.plots {
                count[i as usize] += 1;
                if wd.sea[i as usize] != k as u16 || wd.land[i as usize] != Land::Ocean {
                    bad.push("sea plan and per-plot sea disagree".to_string());
                }
            }
        }
        let mut body = vec![u32::MAX; np];
        let mut nbody = 0;
        for s in 0..np {
            if wd.land[s] != Land::Ocean || body[s] != u32::MAX {
                continue;
            }
            let mut v = vec![s];
            body[s] = nbody;
            let mut k = 0;
            while k < v.len() {
                let i = v[k];
                k += 1;
                for j in nbw(w, h, i, &D8) {
                    if wd.land[j] == Land::Ocean && body[j] == u32::MAX {
                        body[j] = nbody;
                        v.push(j);
                    }
                }
            }
            if v.len() >= p.sea_min as usize && v.iter().any(|&i| count[i] != 1) {
                bad.push("a water plot of a large body outside every sea".to_string());
            }
            nbody += 1;
        }
        // Far shores and islets are their own landmasses (8-adjacency with x wrapping).
        let mut lm = vec![u32::MAX; np];
        let mut k = 0;
        for s in 0..np {
            if wd.land[s] == Land::Ocean || lm[s] != u32::MAX {
                continue;
            }
            let mut q = vec![s];
            lm[s] = k;
            let mut regs: Vec<u16> = Vec::new();
            while let Some(i) = q.pop() {
                if !regs.contains(&wd.region[i]) {
                    regs.push(wd.region[i]);
                }
                for j in nbw(w, h, i, &D8) {
                    if wd.land[j] != Land::Ocean && lm[j] == u32::MAX {
                        lm[j] = k;
                        q.push(j);
                    }
                }
            }
            if regs.len() > 1
                && regs.iter().any(|&r| matches!(wd.regions[r as usize].kind, Kind::FarShore | Kind::Islet))
            {
                bad.push("a far shore or islet touches other land".to_string());
            }
            k += 1;
        }
        bad
    }

    #[test]
    fn marches_deterministic() {
        let p = params(3, 7);
        let a = gen(&p, 42);
        let b = gen(&p, 42);
        assert_eq!(a.land, b.land);
        assert_eq!(a.region, b.region);
        assert_eq!(a.ground, b.ground);
        assert_eq!(a.cover, b.cover);
        assert_eq!(a.river_east, b.river_east);
        assert_eq!(a.river_south, b.river_south);
        assert_eq!(a.sea, b.sea);
        assert_eq!(a, b);
    }

    #[test]
    fn marches_floors_hold_on_every_size() {
        let mut fails = Vec::new();
        for size in 0..6 {
            let p = params(size, default_civs(size));
            for seed in 1..=12 {
                let wd = gen(&p, seed);
                for v in &wd.report.violations {
                    fails.push(format!("size {} seed {}: floor {}", size, seed, v));
                }
                for v in invariants(&wd, &p) {
                    fails.push(format!("size {} seed {}: {}", size, seed, v));
                }
                if wd.longest_straight_run() > RIVER_RUN_LIMIT {
                    fails.push(format!("size {} seed {}: a straight river run of {}", size, seed, wd.longest_straight_run()));
                }
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }

    #[test]
    fn marches_extremes_do_not_panic() {
        for (size, n) in [(3, 1), (0, 18), (5, 24), (0, 1), (5, 1), (1, 12)] {
            let p = params(size, n);
            for seed in 1..=3 {
                let wd = gen(&p, seed);
                assert_eq!(wd.homes.len(), n, "size {} n {}", size, n);
                let bad = invariants(&wd, &p);
                assert!(bad.is_empty(), "size {} n {} seed {}: {}", size, n, seed, bad.join("; "));
                assert!(wd.longest_straight_run() <= RIVER_RUN_LIMIT, "size {} n {} seed {}: straight river", size, n, seed);
            }
        }
    }

    #[test]
    fn marches_other_parameters_do_not_panic() {
        for (sl, cl) in [(-1, Climate::Arid), (1, Climate::Cold), (1, Climate::Tropical), (-1, Climate::Rocky)] {
            for size in [0, 3, 5] {
                let mut p = params(size, default_civs(size));
                p.sea_level = sl;
                p.climate = cl;
                let wd = gen(&p, 7);
                let bad = invariants(&wd, &p);
                assert!(bad.is_empty(), "size {} sea {} {:?}: {}", size, sl, cl, bad.join("; "));
            }
        }
    }

    #[test]
    fn marches_preferences_are_met() {
        let (w, h) = dims(3);
        let mut homes = vec![HomePref::default(); 7];
        homes[0].biome = Some(Biome::Desert);
        homes[2].biome = Some(Biome::Snow);
        homes[4].coast = true;
        homes[5].coast = true;
        let p = Params::new(w, h, homes);
        for seed in 1..=6 {
            let wd = gen(&p, seed);
            let reg = |c: usize| &wd.regions[wd.homes[c] as usize];
            assert_eq!(reg(0).biome, Biome::Desert, "seed {}", seed);
            assert_eq!(reg(2).biome, Biome::Snow, "seed {}", seed);
            assert!(reg(4).coastal && reg(5).coastal, "seed {}", seed);
            // The desert civ gets southern land, the snow civ northern.
            assert!(reg(2).lat > reg(0).lat, "seed {}", seed);
            let desert = (0..wd.land.len())
                .filter(|&i| wd.region[i] == wd.homes[0] && wd.ground[i] == Ground::Desert && wd.land[i] != Land::Ocean)
                .count();
            // Softened: about half desert.
            assert!(desert * 10 >= reg(0).plots as usize * 3, "seed {}: the desert homeland is desert", seed);
            // The others have no biome preference: good land.
            for c in [1, 3, 4, 5, 6] {
                assert!(
                    matches!(reg(c).biome, Biome::Grassland | Biome::Plains | Biome::Woodland | Biome::Highland),
                    "seed {}: civ {} got {:?}",
                    seed,
                    c,
                    reg(c).biome
                );
            }
        }
    }

    #[test]
    fn marches_far_shores_compact_and_capitals_fed() {
        for size in [2, 3, 5] {
            let p = params(size, default_civs(size));
            for seed in 1..=6 {
                let wd = gen(&p, seed);
                for (k, &(bw, bh)) in wd.report.far_boxes.iter().enumerate() {
                    assert!(bw * 2 <= bh * 5 && bh * 2 <= bw * 5, "size {} seed {}: far shore {}x{}", size, seed, bw, bh);
                    assert!(wd.report.far_edge[k] >= 3, "size {} seed {}: far shore near the edge", size, seed);
                }
                // Not rectangles: a far shore of 12+ plots fills at most 80% of its box.
                for (id, reg) in wd.regions.iter().enumerate() {
                    if reg.kind != Kind::FarShore || reg.plots < 12 {
                        continue;
                    }
                    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                    for i in 0..wd.land.len() {
                        if wd.region[i] == id as u16 && wd.land[i] != Land::Ocean {
                            let (x, y) = (i as i32 % wd.w, i as i32 / wd.w);
                            x0 = x0.min(x);
                            x1 = x1.max(x);
                            y0 = y0.min(y);
                            y1 = y1.max(y);
                        }
                    }
                    let area = ((x1 - x0 + 1) * (y1 - y0 + 1)) as u32;
                    assert!(reg.plots * 100 <= area * 80, "size {} seed {}: far shore fills {}/{}", size, seed, reg.plots, area);
                }
                for reg in wd.regions.iter().filter(|r| r.kind == Kind::March) {
                    assert!(reg.plots <= (reg.budget * 3 / 2).max(90), "size {} seed {}: march of {}", size, seed, reg.plots);
                }
                for &r in &wd.homes {
                    let reg = &wd.regions[r as usize];
                    assert!(
                        matches!(reg.biome, Biome::Grassland | Biome::Plains | Biome::Woodland | Biome::Highland),
                        "size {} seed {}: a homeland without preference is {:?}",
                        size,
                        seed,
                        reg.biome
                    );
                    let cap = reg.capital.expect("capital") as i32;
                    let (cx, cy) = (cap % wd.w, cap / wd.w);
                    let (mut land, mut barren) = (0, 0);
                    for dy in -2..=2i32 {
                        for dx in -2..=2i32 {
                            if dx.abs() == 2 && dy.abs() == 2 {
                                continue;
                            }
                            let i = wd.idx(cx + dx, cy + dy);
                            if wd.land[i] != Land::Ocean {
                                land += 1;
                                if wd.ground[i] == Ground::Snow
                                    || (wd.ground[i] == Ground::Desert
                                        && !matches!(wd.cover[i], Cover::FloodPlains | Cover::Oasis))
                                {
                                    barren += 1;
                                }
                            }
                        }
                    }
                    assert!(barren * 3 <= land, "size {} seed {}: barren capital", size, seed);
                }
            }
        }
    }

    #[test]
    fn marches_biome_names() {
        for b in Biome::ALL {
            assert_eq!(Biome::from_name(b.name()), Some(b));
        }
        assert_eq!(Biome::from_name("DESERT"), Some(Biome::Desert));
        assert_eq!(Biome::from_name("desert"), None);
    }

    /// Steps over water from the homelands' coasts (1 next to one), written apart from the
    /// layout's own field: `wrap` says whether column 0 and column `w - 1` are neighbours.
    fn coast_steps(wd: &World, wrap: bool) -> Vec<i32> {
        let (w, h) = (wd.w, wd.h);
        let np = (w * h) as usize;
        let nbs = |i: usize| -> Vec<usize> {
            let (x, y) = ((i as i32) % w, (i as i32) / w);
            let mut v = Vec::new();
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if (dx, dy) == (0, 0) {
                        continue;
                    }
                    let (mut nx, ny) = (x + dx, y + dy);
                    if wrap {
                        nx = (nx + w) % w;
                    }
                    if nx >= 0 && nx < w && ny >= 0 && ny < h {
                        v.push((ny * w + nx) as usize);
                    }
                }
            }
            v
        };
        let home = |i: usize| {
            wd.land[i] != Land::Ocean && wd.region[i] != NO_REGION && wd.regions[wd.region[i] as usize].kind == Kind::Homeland
        };
        let mut d = vec![i32::MAX; np];
        let mut q = VecDeque::new();
        for i in 0..np {
            if wd.land[i] == Land::Ocean && nbs(i).into_iter().any(home) {
                d[i] = 1;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            for j in nbs(i) {
                if wd.land[j] == Land::Ocean && d[j] == i32::MAX {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
        d
    }

    /// The tier of region `r` (a far shore or islet) by the steps `d`: the first range its
    /// nearest shore water is within (`ranges.len()` when none).
    fn tier_by(wd: &World, p: &Params, r: usize, d: &[i32], wrap: bool) -> u8 {
        let (w, h) = (wd.w, wd.h);
        let mut near = i32::MAX;
        for i in 0..wd.land.len() {
            if wd.region[i] != r as u16 || wd.land[i] == Land::Ocean {
                continue;
            }
            let (x, y) = ((i as i32) % w, (i as i32) / w);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (mut nx, ny) = (x + dx, y + dy);
                    if wrap {
                        nx = (nx + w) % w;
                    }
                    if nx >= 0 && nx < w && ny >= 0 && ny < h {
                        let j = (ny * w + nx) as usize;
                        if wd.land[j] == Land::Ocean {
                            near = near.min(d[j]);
                        }
                    }
                }
            }
        }
        p.sea_ranges.iter().position(|&x| near <= x).unwrap_or(p.sea_ranges.len()) as u8
    }

    /// The ocean wraps east-west and the land does not cross the seam: the two seam columns are
    /// water, the seas and water bodies connect across the seam, and each far shore's tier is
    /// its range measured across it.
    #[test]
    fn marches_wraps_east_west() {
        let mut fails = Vec::new();
        let mut lower = 0;
        for size in 0..6 {
            let p = params(size, default_civs(size));
            for seed in 1..=12 {
                let wd = gen(&p, seed);
                let (w, h) = (wd.w, wd.h);
                let np = (w * h) as usize;
                let at = |x: i32, y: i32| (y * w + x) as usize;
                let mut f = |m: String| fails.push(format!("size {} seed {}: {}", size, seed, m));
                for y in 0..h {
                    if wd.land[at(0, y)] != Land::Ocean || wd.land[at(w - 1, y)] != Land::Ocean {
                        f(format!("land on a seam column in row {}", y));
                    }
                }
                // Every sea is 8-connected with x wrapping.
                for (k, sp) in wd.seas.iter().enumerate() {
                    let mut ins = vec![false; np];
                    for &i in &sp.plots {
                        ins[i as usize] = true;
                    }
                    let mut seen = vec![false; np];
                    let s0 = sp.plots[0] as usize;
                    seen[s0] = true;
                    let mut q = vec![s0];
                    let mut c = 0;
                    while let Some(i) = q.pop() {
                        c += 1;
                        for j in nbw(w, h, i, &D8) {
                            if ins[j] && !seen[j] {
                                seen[j] = true;
                                q.push(j);
                            }
                        }
                    }
                    if c != sp.plots.len() {
                        f(format!("sea {} is not 8-connected across the seam", k));
                    }
                }
                // Water bodies with x wrapping: one across the seam; a lake is a body's only sea,
                // away from the north and south edges.
                let mut body = vec![u32::MAX; np];
                let mut bodies: Vec<Vec<usize>> = Vec::new();
                for s0 in 0..np {
                    if wd.land[s0] != Land::Ocean || body[s0] != u32::MAX {
                        continue;
                    }
                    let id = bodies.len() as u32;
                    body[s0] = id;
                    let mut v = vec![s0];
                    let mut k = 0;
                    while k < v.len() {
                        let i = v[k];
                        k += 1;
                        for j in nbw(w, h, i, &D8) {
                            if wd.land[j] == Land::Ocean && body[j] == u32::MAX {
                                body[j] = id;
                                v.push(j);
                            }
                        }
                    }
                    bodies.push(v);
                }
                for y in 0..h {
                    if body[at(0, y)] != body[at(w - 1, y)] {
                        f(format!("the water on both sides of the seam in row {} is two bodies", y));
                    }
                }
                for (k, sp) in wd.seas.iter().enumerate() {
                    let b = body[sp.plots[0] as usize] as usize;
                    let only = wd.seas.iter().filter(|o| body[o.plots[0] as usize] as usize == b).count() == 1;
                    let edge = bodies[b].iter().any(|&i| {
                        let y = i as i32 / w;
                        y == 0 || y == h - 1
                    });
                    if sp.lake != (only && !edge) {
                        f(format!("sea {}: lake {} but only sea {} and on the north or south edge {}", k, sp.lake, only, edge));
                    }
                }
                // Tiers by an independent wrapping BFS.
                let dw = coast_steps(&wd, true);
                let dn = coast_steps(&wd, false);
                let mut k = 0;
                for (r, reg) in wd.regions.iter().enumerate() {
                    if !matches!(reg.kind, Kind::FarShore | Kind::Islet) {
                        continue;
                    }
                    let t = tier_by(&wd, &p, r, &dw, true);
                    if reg.tier != Some(t) {
                        f(format!("region {} ({:?}): tier {:?}, the wrapping BFS gives {}", r, reg.kind, reg.tier, t));
                    }
                    if reg.kind == Kind::FarShore {
                        if wd.report.far_tiers.get(k) != Some(&t) {
                            f(format!("far shore {}: reported tier {:?}, the wrapping BFS gives {}", k, wd.report.far_tiers.get(k), t));
                        }
                        k += 1;
                        if size == 3 && t < tier_by(&wd, &p, r, &dn, false) {
                            lower += 1;
                        }
                    }
                }
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
        // The wrap is real: some far shore at Standard is nearer across the seam than without it.
        assert!(lower > 0, "no far shore at Standard is in a lower tier for the wrap");
    }

    /// Prints, per size over seeds 1-30 (the size's civilizations): attempts (mean, max), the
    /// share passing the floors, the time per world (mean, max), far shores by tier and those
    /// with a plot in the 3 columns on either side of the east-west seam (x <= 2 or x >= w - 3),
    /// and those in a lower tier than a BFS that does not wrap gives them.
    #[test]
    #[ignore]
    fn marches_layout_stats() {
        for size in 0..6 {
            let p = params(size, default_civs(size));
            let (mut att, mut amax, mut pass, mut ms, mut msmax) = (0u32, 0u32, 0u32, 0u128, 0u128);
            let mut tiers = [0u32; 4];
            let (mut seam, mut lower) = (0u32, 0u32);
            for seed in 1..=30 {
                let t = std::time::Instant::now();
                let wd = gen(&p, seed);
                let e = t.elapsed().as_millis();
                ms += e;
                msmax = msmax.max(e);
                att += wd.attempts;
                amax = amax.max(wd.attempts);
                pass += wd.report.violations.is_empty() as u32;
                for &t in &wd.report.far_tiers {
                    tiers[(t as usize).min(3)] += 1;
                }
                let dn = coast_steps(&wd, false);
                for (id, reg) in wd.regions.iter().enumerate() {
                    if reg.kind == Kind::FarShore && reg.tier.map_or(false, |t| t < tier_by(&wd, &p, id, &dn, false)) {
                        lower += 1;
                    }
                    if reg.kind == Kind::FarShore
                        && (0..wd.land.len()).any(|i| {
                            let x = i as i32 % wd.w;
                            wd.region[i] == id as u16 && wd.land[i] != Land::Ocean && (x <= 2 || x >= wd.w - 3)
                        })
                    {
                        seam += 1;
                    }
                }
            }
            eprintln!(
                "size {} ({}x{}, {} civs): attempts {:.2} max {}  floors {}/30  ms {:.0} max {}  far tiers {:?}  near seam {}  lower for the wrap {}",
                size, p.w, p.h, p.homes.len(), att as f64 / 30.0, amax, pass, ms as f64 / 30.0, msmax, tiers, seam, lower
            );
        }
    }

    /// Prints a map: `MARCHES_SIZE` (0-5), `MARCHES_SEED`, `MARCHES_CIVS` (default: the size's).
    #[test]
    #[ignore]
    fn marches_dump() {
        let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok());
        let size = env("MARCHES_SIZE").unwrap_or(3) as usize;
        let seed = env("MARCHES_SEED").unwrap_or(1);
        let n = env("MARCHES_CIVS").map(|v| v as usize).unwrap_or(default_civs(size));
        let p = params(size, n);
        let wd = gen(&p, seed);
        println!("size {} seed {} civs {}: {} attempts", size, seed, n, wd.attempts);
        print!("{}", wd.ascii());
    }
}
