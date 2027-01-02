//! The cards of the Armageddon events (docs/ARMAGEDDON_EVENTS.md, section 6), and the rules other
//! cards add to them (the Orrery of Ceridwen's sight). The deck itself is `deck/doom.rs`.
//!
//! Each card says what its event does when it starts, when it ends (cleansed, failed, or defiled:
//! failed with `DoomSlot::by`), and each turn. Its text is `TXT_KEY_<key>` and what follows it:
//! `_HELP`, `_CLEANSED`, `_FAILED`, `_DEFILED` (`data/json/cards/doom_<name>.jsonc`, and
//! `000_deck.jsonc` for FFH2's events).
//!
//! Effects that last are rules where the rule lives:
//! - Blight: `Game::city_bad_health` asks [`Game::doom_blights`].
//! - The Long Night: `Game::plot_calculate_yield` and `Game::unit_heal_rate` ask
//!   [`Game::doom_night_strikes`].
//! - Truces and the Alpha's leash: `Game::unit_can_move_into` asks `Game::doom_keeps_out`.
//!
//! The Sky Falls leaves Crater (`TERRAIN_CRATER`, in its card file): its rules are the terrain's
//! keys, asked by `Game::plot_is_unimprovable` and `Game::plot_is_unworkable` (plot/terrain.rs).
//!
//! The civilizations that cards bring into the game are in `ffh/cards/new_civs_2.rs`, and The
//! Sundering, which splits civilizations, in `ffh/cards/sundering.rs`.

use std::cmp::Reverse;

use crate::deck::doom::{DoomCard, DoomState, DoomTruce, FINAL};
use crate::ffh::cards::{new_civs_2, sundering};
use crate::ffh::random_events_a::armageddon_effect;
use crate::game::Game;
use crate::ids::*;
use crate::log::{Audience, LogMark};
use ffh_data::*;

pub const WILD_AWAKENS: &str = "DOOM_WILD_AWAKENS";
pub const BLIGHT: &str = "DOOM_BLIGHT";
pub const SEA_RECEDES: &str = "DOOM_SEA_RECEDES";
pub const SCALED_KINGDOM: &str = "DOOM_SCALED_KINGDOM";
pub const BROOD: &str = "DOOM_BROOD";
pub const VOLCANIC_SPRING: &str = "DOOM_VOLCANIC_SPRING";
pub const WEREWOLF_MOON: &str = "DOOM_WEREWOLF_MOON";
pub const FOUR_HORSEMEN: &str = "DOOM_FOUR_HORSEMEN";
pub const BLADE_RETURNS: &str = "DOOM_BLADE_RETURNS";
pub const SCORCHED_HOST: &str = "DOOM_SCORCHED_HOST";
pub const LONG_NIGHT: &str = "DOOM_LONG_NIGHT";
pub const HELLFIRE: &str = "DOOM_HELLFIRE";
pub const SKY_FALLS: &str = "DOOM_SKY_FALLS";
pub const WRATH: &str = "DOOM_WRATH";
pub const SUNDERING: &str = "DOOM_SUNDERING";
pub const APOCALYPSE: &str = "DOOM_APOCALYPSE";

/// How far the Alpha goes from the Standing Stones.
pub const LEASH: i32 = 3;
/// Blight's unhealthiness in every city.
pub const BLIGHT_HEALTH: i32 = 6;
/// The fewest demon Champions that guard the final event.
const FINAL_GUARDS: usize = 2;
/// The guards that stay at the site of an event cleansed by a kill, when what must be killed rides
/// off: without them, whoever breaks the seal would find an empty tile.
const KILL_GUARDS: usize = 2;

const CARD: DoomCard = DoomCard { key: "", stages: &[], site: "", kill: false, valid: None, site_ok: None, breaks_for_research: false, start: |_, _| {}, end: |_, _, _| {}, turn: None };

/// Every card of the deck.
pub const CARDS: &[DoomCard] = &[
    DoomCard { key: WILD_AWAKENS, stages: &[20], site: "IMPROVEMENT_DRAGON_BONES", valid: Some(lairs_on), breaks_for_research: true, start: wild_start, end: wild_end, ..CARD },
    DoomCard { key: BLIGHT, stages: &[30], site: "IMPROVEMENT_POOL_OF_TEARS", start: blight_start, end: blight_end, ..CARD },
    DoomCard { key: SEA_RECEDES, stages: &[30], site: "IMPROVEMENT_AIFON_ISLE", site_ok: Some(sea_site_ok), breaks_for_research: true, start: sea_start, end: sea_end, ..CARD },
    DoomCard { key: SCALED_KINGDOM, stages: &[30], site: "IMPROVEMENT_TOMB_OF_SUCELLUS", breaks_for_research: true, start: scaled_start, end: scaled_end, ..CARD },
    DoomCard { key: BROOD, stages: &[30], site: "IMPROVEMENT_YGGDRASIL", valid: Some(barbarians_on), breaks_for_research: true, start: brood_start, end: brood_end, ..CARD },
    DoomCard { key: VOLCANIC_SPRING, stages: &[40], site: "IMPROVEMENT_STANDING_STONES", start: volcanic_start, end: volcanic_end, ..CARD },
    DoomCard { key: WEREWOLF_MOON, stages: &[40], site: "IMPROVEMENT_STANDING_STONES", kill: true, valid: Some(barbarians_on), start: moon_start, end: moon_end, ..CARD },
    DoomCard { key: FOUR_HORSEMEN, stages: &[40, 50, 60, 70], site: "IMPROVEMENT_BROKEN_SEPULCHER", kill: true, breaks_for_research: true, start: horseman_start, end: horseman_end, ..CARD },
    DoomCard { key: BLADE_RETURNS, stages: &[50], site: "IMPROVEMENT_LETUM_FRIGUS", valid: Some(barbarians_on), start: blade_start, end: blade_end, ..CARD },
    DoomCard { key: SCORCHED_HOST, stages: &[60], site: "IMPROVEMENT_PYRE_OF_THE_SERAPHIC", kill: true, breaks_for_research: true, start: wings_start, end: wings_end, ..CARD },
    DoomCard { key: LONG_NIGHT, stages: &[70], site: "IMPROVEMENT_MIRROR_OF_HEAVEN", start: night_start, end: night_end, ..CARD },
    DoomCard { key: HELLFIRE, stages: &[80], site: "IMPROVEMENT_BRADELINES_WELL", breaks_for_research: true, start: hellfire_start, end: hellfire_end, turn: Some(hellfire_turn), ..CARD },
    DoomCard { key: SKY_FALLS, stages: &[80], site: "IMPROVEMENT_RING_OF_CARCER", start: sky_start, end: sky_end, ..CARD },
    DoomCard { key: WRATH, stages: &[90], site: "IMPROVEMENT_ODIOS_PRISON", kill: true, start: wrath_start, end: wrath_end, ..CARD },
    DoomCard { key: SUNDERING, stages: &[90], site: "IMPROVEMENT_REMNANTS_OF_PATRIA", start: sundering_start, end: sundering_end, ..CARD },
    DoomCard { key: APOCALYPSE, stages: &[FINAL], site: "IMPROVEMENT_SEVEN_PINES", start: final_start, end: final_end, ..CARD },
];

/// How many events ahead `p` sees: the most any building of theirs shows
/// (`BuildingInfo::doom_sight`: the Orrery of Ceridwen, 2).
pub fn doom_sight(g: &Game, p: PlayerId) -> usize {
    let d = g.d;
    let mut sight = 0;
    for b in d.buildings.keys().filter(|&b| d.buildings[b].doom_sight > 0) {
        if g.players[p].cities.iter().any(|&c| g.cities.contains(c) && g.city_num_active_building(c, b) > 0) {
            sight = sight.max(d.buildings[b].doom_sight as usize);
        }
    }
    sight
}

impl Game {
    /// Does Blight make player `p`'s cities unhealthy now? Not the Infernals', nor those of the
    /// player who defiled it, nor of one whose unit stands at the Pool of Tears.
    pub fn doom_blights(&self, p: PlayerId) -> bool {
        self.doom_slot_of(BLIGHT, 0).is_some_and(|s| {
            (s.running() || s.until.is_some())
                && !s.holders.contains(&p)
                && !(s.state == DoomState::Failed && s.by == Some(p))
                && self.player_get_civilization_type(p) != self.d.ty::<CivilizationType>("CIVILIZATION_INFERNAL")
        })
    }

    /// Does the Long Night strike player `p`'s tiles and units (`None`: a tile nobody owns)? Not
    /// those of the player who defiled it, nor of one whose unit stands at the Mirror of Heaven.
    pub fn doom_night_strikes(&self, p: Option<PlayerId>) -> bool {
        self.doom_slot_of(LONG_NIGHT, 0).is_some_and(|s| {
            let failed = s.state == DoomState::Failed;
            (s.running() || failed) && p.map_or(true, |p| !s.holders.contains(&p) && !(failed && s.by == Some(p)) && !self.second_sun(p))
        })
    }
}

/// The holders of slot `i`'s site changed: `players` came or went (each may be listed twice).
pub(crate) fn holders_changed(g: &mut Game, i: usize, players: Vec<PlayerId>) {
    if g.doom_slot_card(i).is_some_and(|(c, _)| c.key == LONG_NIGHT) {
        update_yields(g, |g, q| g.map.plots[q].owner.is_some_and(|o| players.contains(&o)));
    }
}

fn update_yields(g: &mut Game, which: impl Fn(&Game, PlotIdx) -> bool) {
    for q in g.map.plot_ids() {
        if which(g, q) {
            g.plot_update_yield(q);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Shared

/// The civilizations a card strikes, as FFH2's Armageddon events chose them: alive, not the
/// barbarians, minor civs or crusade Hosts.
fn civ_players(g: &Game) -> Vec<PlayerId> {
    g.player_ids()
        .filter(|&p| g.players[p].alive && !g.player_is_barbarian(p) && !g.player_is_minor_civ(p) && !g.player_is_crusade_host(p))
        .collect()
}

/// The world's cities, largest first (ties: the lower city id).
fn cities_by_size(g: &Game) -> Vec<CityId> {
    let mut cities: Vec<CityId> = g.cities.ids();
    cities.sort_by_key(|&c| (Reverse(g.cities[c].population), c));
    cities
}

/// `p`'s largest city (ties: the lower city id).
fn largest_city(g: &Game, p: PlayerId) -> Option<CityId> {
    g.players[p].cities.iter().copied().filter(|&c| g.cities.contains(c)).min_by_key(|&c| (Reverse(g.cities[c].population), c))
}

/// The distinct plots within `r` of (`x`, `y`) (the map wraps), in plot order.
fn plots_within(g: &Game, x: i32, y: i32, r: i32) -> Vec<PlotIdx> {
    let mut out = Vec::new();
    for dx in -r..=r {
        for dy in -r..=r {
            if let Some(p) = g.map.plot_xy(x + dx, y + dy) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out.sort();
    out
}

fn dist(g: &Game, a: PlotIdx, b: PlotIdx) -> i32 {
    let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
    g.plot_distance(ax, ay, bx, by)
}

/// An empty land plot next to `center` (else 2 away) to place units on: passable, no city,
/// no unit. One drawn among the nearest ring's (`None`: none within 2).
fn spawn_plot_near(g: &mut Game, center: PlotIdx) -> Option<PlotIdx> {
    let (x, y) = g.map.xy(center);
    for r in 1..=2 {
        let ring: Vec<PlotIdx> = plots_within(g, x, y, r)
            .into_iter()
            .filter(|&p| {
                dist(g, center, p) == r && !g.plot_is_water(p) && !g.plot_is_impassable(p) && g.map.plots[p].plot_city.is_none() && g.map.plots[p].units.is_empty()
            })
            .collect();
        if !ring.is_empty() {
            let k = g.soren_rand_num(ring.len() as i32, "Armageddon spawn plot") as usize;
            return Some(ring[k]);
        }
    }
    None
}

/// Damage equal to `percent`% of each unit's hit points to every unit on `p` (a unit already
/// hurt that much dies).
fn damage_units(g: &mut Game, p: PlotIdx, percent: i32) {
    for u in g.map.plots[p].units.clone() {
        if g.units.contains(u) && !g.units[u].death_delay {
            let damage = g.unit_max_hit_points(u) * percent / 100;
            g.unit_change_damage(u, damage, None);
        }
    }
}

/// `c` loses `n` population, keeping at least 1.
fn lose_population(g: &mut Game, c: CityId, n: i32) {
    let loss = n.min(g.cities[c].population - 1);
    if loss > 0 {
        g.city_change_population(c, -loss);
    }
}

fn barbarians_on(g: &Game) -> bool {
    !g.is_option(GameOptionType::GAMEOPTION_NO_BARBARIANS)
}

/// The site of slot `i`.
fn site(g: &Game, i: usize) -> PlotIdx {
    g.doom.slots[i].site.expect("a started event has a site")
}

/// What slot `i`'s card named, as plots.
fn named(g: &Game, i: usize) -> Vec<PlotIdx> {
    g.doom.slots[i].targets.iter().map(|&t| PlotIdx(t as u32)).collect()
}

fn name(g: &mut Game, i: usize, plots: &[PlotIdx]) {
    g.doom.slots[i].targets = plots.iter().map(|q| q.0 as i32).collect();
}

/// The player who defiled slot `i`'s event, if its turns did not run out.
fn defiler(g: &Game, i: usize) -> Option<PlayerId> {
    let s = &g.doom.slots[i];
    s.by.filter(|_| s.state == DoomState::Failed)
}

fn cleansed(g: &Game, i: usize) -> bool {
    g.doom.slots[i].state == DoomState::Cleansed
}

/// The living cities of slot `i`'s named plots, in the order named.
fn named_cities(g: &Game, i: usize) -> Vec<CityId> {
    named(g, i).into_iter().filter_map(|q| g.map.plots[q].plot_city).filter(|&c| g.cities.contains(c)).collect()
}

/// The units on `at` that are no barbarians' move to the nearest tile they may stand on. False with a
/// city there: nothing else can stand on it.
fn clear_site(g: &mut Game, at: PlotIdx) -> bool {
    if g.map.plots[at].plot_city.is_some() {
        return false;
    }
    for u in g.map.plots[at].units.clone() {
        if g.units.contains(u) && !g.units[u].death_delay && !g.unit_is_cargo(u) && !g.player_is_barbarian(g.units[u].owner) {
            g.unit_jump_to_nearest_valid_plot(u);
        }
    }
    true
}

/// `n` units of type `unit` for `owner` on `at`.
fn place(g: &mut Game, owner: PlayerId, unit: &str, n: usize, at: PlotIdx, ai: Option<UnitAIType>) -> Vec<UnitId> {
    let unit = g.d.t::<UnitType>(unit);
    let (x, y) = g.map.xy(at);
    (0..n).map(|_| g.player_init_unit(owner, unit, x, y, ai, Some(DirectionType::DIRECTION_SOUTH))).collect()
}

fn promote(g: &mut Game, units: &[UnitId], promotion: &str) {
    let promotion = g.d.t::<PromotionType>(promotion);
    for &u in units {
        if g.units.contains(u) {
            g.unit_set_has_promotion(u, promotion, true);
        }
    }
}

/// `n` units of type `unit` of the Seal Guardians guard slot `i`'s site (none with a city on it).
fn guard(g: &mut Game, i: usize, unit: &str, n: usize) -> Vec<UnitId> {
    let at = site(g, i);
    if !clear_site(g, at) {
        return Vec::new();
    }
    let guardians = g.guardian_player();
    let units = place(g, guardians, unit, n, at, Some(UnitAIType::UNITAI_CITY_DEFENSE));
    g.doom.slots[i].guards.extend(&units);
    units
}

/// As [`guard`], none in a game without barbarians (a demon event's guards come all the same, as
/// the Horsemen do).
fn post_guards(g: &mut Game, i: usize, unit: &str, n: usize) {
    if barbarians_on(g) {
        guard(g, i, unit, n);
    }
}

/// `units` never attack `p` again, or for `turns` turns.
fn truce(g: &mut Game, p: PlayerId, units: Vec<UnitId>, turns: Option<i32>) {
    let until = turns.map(|n| g.game_turn() + n);
    if !units.is_empty() {
        g.doom.truces.push(DoomTruce { units, player: p, until });
    }
}

/// The Devils' living unit of type `unit`, or a new one at slot `i`'s site: what its event looses
/// and what must be killed to cleanse it.
fn loose(g: &mut Game, i: usize, unit: &str) -> UnitId {
    let ty = g.d.t::<UnitType>(unit);
    let devils = g.devil_player();
    let alive = g.players[devils].units.iter().copied().find(|&u| g.units.contains(u) && !g.units[u].death_delay && g.units[u].unit_type == ty);
    let u = alive.unwrap_or_else(|| {
        let at = site(g, i);
        let at = if clear_site(g, at) { at } else { spawn_plot_near(g, at).unwrap_or(at) };
        place(g, devils, unit, 1, at, Some(UnitAIType::UNITAI_ATTACK))[0]
    });
    g.doom.slots[i].units.push(u);
    u
}

/// FFH2's Armageddon event `name`, for every civilization but `spared` (as FFH2's triggers fired:
/// not the barbarians, minor civs or crusade Hosts).
fn ffh2_event_all(g: &mut Game, name: &str, spared: Option<PlayerId>) {
    for p in civ_players(g) {
        if g.players[p].alive && Some(p) != spared {
            armageddon_effect(g, name, p);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Wild Awakens (20), at the Dragon Bones.

/// The game has barbarians and lairs.
fn lairs_on(g: &Game) -> bool {
    barbarians_on(g) && !g.is_option(GameOptionType::GAMEOPTION_NO_LAIRS)
}

/// The unit of the lair nearest slot `i`'s site (ties: the lower plot index); with no lair left,
/// the Skeleton.
fn nearest_lair_unit(g: &Game, i: usize) -> String {
    let at = site(g, i);
    let unit = g.map.plot_ids().filter_map(|q| g.plot_lair_spawn_unit(q).map(|u| (dist(g, at, q), q, u))).min().map(|(_, _, u)| u);
    unit.map_or("UNIT_SKELETON", |u| g.d.type_name(u)).to_string()
}

fn wild_start(g: &mut Game, i: usize) {
    let unit = nearest_lair_unit(g, i);
    post_guards(g, i, &unit, 3);
}

/// Failed: every lair spawns three of its units at once (where no other civilization's unit
/// stands on it, as for the lairs' own spawns). They spare the defiler.
fn wild_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if cleansed(g, i) {
        return;
    }
    let units = wild_spawn(g);
    if let Some(p) = defiler(g, i) {
        let turns = g.doom_event_turns();
        truce(g, p, units, Some(turns));
    }
}

fn wild_spawn(g: &mut Game) -> Vec<UnitId> {
    let mut out = Vec::new();
    for p in g.map.plot_ids() {
        let Some(unit) = g.plot_lair_spawn_unit(p) else { continue };
        if !g.plot_has_civ_unit(p) {
            out.extend((0..3).map(|_| g.plot_spawn_lair_unit(p, unit)));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Blight (30), at the Pool of Tears.

/// Every civilization's living units but the Infernals' take 25% death damage. (The cities'
/// unhealthiness: `Game::doom_blights`.)
fn blight_start(g: &mut Game, i: usize) {
    post_guards(g, i, "UNIT_DISEASED_CORPSE", 3);
    let d = g.d;
    let death = d.t::<DamageType>("DAMAGE_DEATH");
    let infernal = d.ty::<CivilizationType>("CIVILIZATION_INFERNAL");
    for p in civ_players(g) {
        if g.player_get_civilization_type(p) == infernal {
            continue;
        }
        for u in g.players[p].units.clone() {
            if g.units.contains(u) && g.unit_is_alive(u) {
                g.unit_do_damage(u, 25, 100, None, Some(death), false);
            }
        }
    }
}

/// Failed: it lasts as long again.
fn blight_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if !cleansed(g, i) {
        g.doom.slots[i].until = Some(g.game_turn() + g.doom_event_turns());
    }
}

// ---------------------------------------------------------------------------------------------
// The Sea Recedes (30), at Maenalus.

/// The fewest Coast tiles around Maenalus for the card to be dealt.
const SEA_MIN_PLOTS: usize = 10;
/// How far from Maenalus the sea recedes.
const SEA_RADIUS: i32 = 7;

/// A plot of the sea that recedes: unimproved Coast outside every city's radius.
fn receding(g: &Game, p: PlotIdx, coast: TerrainType) -> bool {
    let pl = &g.map.plots[p];
    g.plot_is_water(p) && pl.terrain_type == Some(coast) && pl.improvement_type.is_none() && pl.plot_city.is_none() && !pl.sea_ice && !g.plot_is_city_radius(p)
}

/// The receding Coast within [`SEA_RADIUS`] of `at`, in plot order.
fn coast_near(g: &Game, at: PlotIdx) -> Vec<PlotIdx> {
    let coast = g.d.t::<TerrainType>("TERRAIN_COAST");
    let (x, y) = g.map.xy(at);
    plots_within(g, x, y, SEA_RADIUS).into_iter().filter(|&q| receding(g, q, coast)).collect()
}

fn sea_site_ok(g: &Game, at: PlotIdx) -> bool {
    g.plot_is_water(at) && coast_near(g, at).len() >= SEA_MIN_PLOTS
}

/// The water that turns to land: the receding Coast near `at`, `at` itself with the water around
/// it, and the shortest way over water from there to land that stands.
fn sea_bed(g: &Game, at: PlotIdx) -> Vec<PlotIdx> {
    let open = |q: PlotIdx| g.plot_is_water(q) && g.map.plots[q].plot_city.is_none();
    let (x, y) = g.map.xy(at);
    let mut bed = coast_near(g, at);
    bed.extend(plots_within(g, x, y, 1).into_iter().filter(|&q| open(q) && (q == at || g.map.plots[q].improvement_type.is_none())));
    // Breadth first from the site to a water tile beside land.
    let mut from: Vec<Option<PlotIdx>> = vec![None; g.map.plots.len()];
    let mut queue = vec![at];
    let mut k = 0;
    while k < queue.len() {
        let q = queue[k];
        k += 1;
        let (qx, qy) = g.map.xy(q);
        let around = plots_within(g, qx, qy, 1);
        if around.iter().any(|&o| !g.plot_is_water(o)) {
            let mut step = Some(q);
            while let Some(s) = step {
                bed.push(s);
                step = from[s.idx()].filter(|_| s != at);
            }
            break;
        }
        for o in around {
            if o != at && o != q && from[o.idx()].is_none() && open(o) && g.map.plots[o].improvement_type.is_none() {
                from[o.idx()] = Some(q);
                queue.push(o);
            }
        }
    }
    bed.sort();
    bed.dedup();
    bed
}

/// The sea around Maenalus becomes grassland, its ships moved first to the nearest water that
/// stays (their cargo with them); Maenalus stays, on dry land, guarded by three Drowns.
fn sea_start(g: &mut Game, i: usize) {
    let d = g.d;
    let at = site(g, i);
    let bed = sea_bed(g, at);
    let isle = g.map.plots[at].improvement_type;
    vacate(g, &bed, true);
    for &p in &bed {
        g.plot_set_plot_type(p, PlotType::PLOT_LAND, true);
        g.plot_set_terrain_type(p, d.t::<TerrainType>("TERRAIN_GRASS"), true);
    }
    g.plot_set_improvement_type(at, isle);
    name(g, i, &bed);
    post_guards(g, i, "UNIT_DROWN", 3);
}

/// Cleansed: the land stays. Failed: the sea returns, except under cities and next to them.
fn sea_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if cleansed(g, i) {
        return;
    }
    let at = site(g, i);
    let isle = g.map.plots[at].improvement_type;
    let sinks: Vec<PlotIdx> = named(g, i).into_iter().filter(|&q| !g.plot_is_water(q) && g.map.plots[q].plot_city.is_none()).collect();
    vacate(g, &sinks, false);
    for &q in &sinks {
        g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, true);
    }
    if g.plot_is_water(at) {
        g.plot_set_improvement_type(at, isle);
    }
}

/// The units on `plots`, which are about to turn from water to land or back, move to the nearest
/// plot of the kind they are on that stays.
fn vacate(g: &mut Game, plots: &[PlotIdx], water: bool) {
    let mut avoid = vec![false; g.map.plots.len()];
    for &p in plots {
        avoid[p.idx()] = true;
    }
    for &p in plots {
        for u in g.map.plots[p].units.clone() {
            if g.units.contains(u) && !g.units[u].death_delay && !g.unit_is_cargo(u) {
                move_to_nearest(g, u, &avoid, water);
            }
        }
    }
}

/// Moves `u` to the nearest water plot it may enter that is not marked in `avoid`
/// ([`move_to_nearest`]).
pub(crate) fn move_to_water(g: &mut Game, u: UnitId, avoid: &[bool]) {
    move_to_nearest(g, u, avoid, true);
}

/// Moves `u` to the nearest plot, of water or of land, it may enter that is not marked in `avoid`
/// (ties: the lower plot index), its cargo with it; it dies if there is none (as a unit left with
/// no valid plot does).
fn move_to_nearest(g: &mut Game, u: UnitId, avoid: &[bool], water: bool) {
    let (x, y) = (g.units[u].x, g.units[u].y);
    let mut best: Option<(i32, PlotIdx)> = None;
    for q in g.map.plot_ids() {
        if g.plot_is_water(q) != water || avoid[q.idx()] || !g.plot_is_valid_domain_for_location(q, u) || !g.unit_can_move_into(u, q, false, false, false) {
            continue;
        }
        let (qx, qy) = g.map.xy(q);
        let dist = g.plot_distance(x, y, qx, qy);
        if best.map_or(true, |(b, _)| dist < b) {
            best = Some((dist, q));
        }
    }
    match best {
        Some((_, q)) => {
            let (qx, qy) = g.map.xy(q);
            g.unit_set_xy(u, qx, qy, false);
        }
        None => g.unit_kill(u, false, None),
    }
}

// ---------------------------------------------------------------------------------------------
// The Scaled Kingdom (30), at the Tomb of Sucellus.

/// The Kingdom rises near the Tomb, and two of its Lizardman Rangers hold the Tomb.
fn scaled_start(g: &mut Game, i: usize) {
    let at = site(g, i);
    let Some(np) = new_civs_2::fire_scaled_kingdom(g, at) else { return };
    if clear_site(g, at) {
        let rangers = place(g, np, "UNIT_LIZARDMAN_RANGER", 2, at, Some(UnitAIType::UNITAI_CITY_DEFENSE));
        g.doom.slots[i].guards.extend(rangers);
    }
}

/// The trait the Kingdom gains when its seal fails, and the troops each of its cities gets then.
const SCALED_BOOST_TRAIT: &str = "TRAIT_DEFENDER";
const SCALED_BOOST: [(&str, usize); 2] = [("UNIT_MEDJAY", 2), ("UNIT_SOLAR_PRIEST", 1)];

/// The trait a civilization gains when the seal that brought it is corrupted: the units made for it from
/// then on are mutated, and it is happier while it follows the corruptor's religion.
pub const CORRUPTED_TRAIT: &str = "TRAIT_CORRUPTED";

/// Slot `i`'s seal, if it was corrupted, leaves its mark on player `p`, whom it brought: the trait, and
/// the corruptor's religion in the cities it has.
fn corrupt_civ(g: &mut Game, i: usize, p: PlayerId) {
    if g.doom.slots[i].corrupted {
        g.player_set_has_trait(p, g.d.t::<TraitType>(CORRUPTED_TRAIT), true);
        let religion = g.d.t::<ReligionType>(crate::deck::doom::CORRUPTION_RELIGION);
        for c in g.players[p].cities.clone() {
            g.city_set_has_religion(c, religion, true, false, false);
        }
    }
}

/// Player `p` gains trait `name` and, in each of `cities`, `troops`.
fn strengthen(g: &mut Game, p: PlayerId, name: &str, cities: &[CityId], troops: &[(&str, usize)]) {
    g.player_set_has_trait(p, g.d.t::<TraitType>(name), true);
    for &c in cities {
        let at = g.city_plot(c);
        for &(unit, n) in troops {
            place(g, p, unit, n, at, None);
        }
    }
}

/// Failed: the Kingdom is strengthened, and makes peace and opens its borders with the defiler.
fn scaled_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if cleansed(g, i) {
        return;
    }
    let by = defiler(g, i);
    if let Some(np) = seal_civ(g, i) {
        let nt = g.players[np].team;
        if let Some(p) = by.filter(|&p| g.players[p].team != nt) {
            let t = g.players[p].team;
            if g.at_war(nt, t) {
                g.team_make_peace(nt, t, true);
            }
            if !g.at_war(nt, t) && !g.team_is_open_borders(nt, t) {
                let items = [crate::structs::TradeData { item_type: TradeableItem::TRADE_OPEN_BORDERS, data: 1, offering: false, hidden: false }];
                g.implement_deal(np, p, &items, &items, true);
                g.team_set_open_borders(nt, t, true);
                g.team_set_open_borders(t, nt, true);
            }
        }
        corrupt_civ(g, i, np);
        let cities = g.players[np].cities.clone();
        strengthen(g, np, SCALED_BOOST_TRAIT, &cities, &SCALED_BOOST);
    }
}

// ---------------------------------------------------------------------------------------------
// The Brood (30), at Yggdrasil.

/// A Spider Nest covers Yggdrasil, guarded by three Giant Spiders.
fn brood_start(g: &mut Game, i: usize) {
    let at = site(g, i);
    if g.map.plots[at].plot_city.is_none() {
        let nest = new_civs_2::spider_nest(g.d);
        g.plot_set_improvement_type(at, nest);
    }
    post_guards(g, i, "UNIT_GIANT_SPIDER", 3);
}

/// What the Court gains when its seal is broken, beside what it is founded with.
const BROOD_BOOST_TRAIT: &str = "TRAIT_FINANCIAL";
const BROOD_BOOST: [(&str, usize); 1] = [("UNIT_CARAVAN", 2)];

/// The nest is gone; failed, the Brood is born there (or on the nearest free site), the stronger when
/// someone broke the seal. Yggdrasil stands again, unless their city is on it.
fn brood_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    let at = site(g, i);
    if g.map.plots[at].plot_city.is_none() {
        g.plot_set_improvement_type(at, None);
    }
    if !cleansed(g, i) {
        // (The guards are the Brood's own.)
        for u in std::mem::take(&mut g.doom.slots[i].guards) {
            if g.units.contains(u) {
                g.unit_remove_quietly(u);
            }
        }
        let np = new_civs_2::fire_brood(g, at);
        if let Some(np) = np.filter(|_| defiler(g, i).is_some()) {
            corrupt_civ(g, i, np);
            let capital: Vec<CityId> = g.player_get_capital_city(np).into_iter().collect();
            strengthen(g, np, BROOD_BOOST_TRAIT, &capital, &BROOD_BOOST);
        }
    }
    if g.map.plots[at].plot_city.is_none() {
        let tree = g.d.ty::<ImprovementType>("IMPROVEMENT_YGGDRASIL");
        g.plot_set_improvement_type(at, tree);
    }
}

// ---------------------------------------------------------------------------------------------
// Volcanic Spring (40), at the Standing Stones.

/// How many volcanoes erupt.
const VOLCANOES: usize = 6;

/// The hills within 3 plots of `c` a volcano may take: no city, no permanent improvement, not
/// in `named`.
fn hills_near(g: &Game, c: CityId, named: &[PlotIdx]) -> Vec<PlotIdx> {
    let d = g.d;
    plots_within(g, g.cities[c].x, g.cities[c].y, 3)
        .into_iter()
        .filter(|&p| {
            let pl = &g.map.plots[p];
            g.plot_is_hills(p)
                && pl.plot_city.is_none()
                && pl.improvement_type.map_or(true, |i| !d.improvements[i].permanent)
                && !named.contains(&p)
        })
        .collect()
}

/// Names the hills: one drawn within 3 plots of each of the six largest cities that has one (a
/// city without a hill near it gives its place to the next largest).
fn volcanic_start(g: &mut Game, i: usize) {
    post_guards(g, i, "UNIT_FIRE_ELEMENTAL", 2);
    let mut hills: Vec<PlotIdx> = Vec::new();
    for c in cities_by_size(g) {
        if hills.len() >= VOLCANOES {
            break;
        }
        let near = hills_near(g, c, &hills);
        if !near.is_empty() {
            let k = g.soren_rand_num(near.len() as i32, "Volcanic Spring") as usize;
            hills.push(near[k]);
        }
    }
    name(g, i, &hills);
}

/// Failed: each named hill erupts. One within 3 plots of a city of the defiler's only gives its
/// food.
fn volcanic_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if cleansed(g, i) {
        return;
    }
    let by = defiler(g, i);
    for p in named(g, i) {
        let kind = by.is_some_and(|b| g.players[b].cities.iter().any(|&c| g.cities.contains(c) && dist(g, g.city_plot(c), p) <= 3));
        if kind {
            fertile(g, p);
        } else {
            erupt(g, p);
        }
    }
}

/// The plots around `p` give +1 food from now on (the game's plot extra yields).
fn fertile(g: &mut Game, p: PlotIdx) {
    let (x, y) = g.map.xy(p);
    for q in plots_within(g, x, y, 1) {
        if q != p {
            let (qx, qy) = g.map.xy(q);
            g.set_plot_extra_yield(qx, qy, YieldType::YIELD_FOOD, 1);
        }
    }
}

/// A volcano erupts on `p`: the plot becomes flat land with a Volcano (unless a city stands on
/// it now, or it is no longer a land plot below the peaks). Within 1 plot, units take damage
/// equal to 50% of their hit points, improvements (not permanent ones) are destroyed and cities
/// lose 2 population; the plots around the volcano give +1 food from then on (the game's plot
/// extra yields). Units left on the volcano move off it.
fn erupt(g: &mut Game, p: PlotIdx) {
    let d = g.d;
    let volcano = d.t::<FeatureType>("FEATURE_VOLCANO");
    let (x, y) = g.map.xy(p);
    let cone = g.map.plots[p].plot_city.is_none() && !g.plot_is_water(p) && !g.plot_is_peak(p);
    if cone {
        g.plot_set_feature_type(p, None);
        g.plot_set_plot_type(p, PlotType::PLOT_LAND, true);
        g.plot_set_feature_type(p, Some(volcano));
    }
    for q in plots_within(g, x, y, 1) {
        damage_units(g, q, 50);
        if g.map.plots[q].improvement_type.is_some_and(|i| !d.improvements[i].permanent) {
            g.plot_set_improvement_type(q, None);
        }
        if let Some(c) = g.map.plots[q].plot_city.filter(|&c| g.cities.contains(c)) {
            lose_population(g, c, 2);
        }
        if q != p {
            let (qx, qy) = g.map.xy(q);
            g.set_plot_extra_yield(qx, qy, YieldType::YIELD_FOOD, 1);
        }
    }
    if cone {
        for u in g.map.plots[p].units.clone() {
            if g.units.contains(u) && !g.units[u].death_delay && !g.unit_is_cargo(u) {
                g.unit_jump_to_nearest_valid_plot(u);
            }
        }
    }
    let turn = g.game_turn();
    g.log.msg_to(turn, Audience::Everyone, || format!("Volcanic Spring: a volcano erupts at ({x}, {y})."));
}

// ---------------------------------------------------------------------------------------------
// Werewolf Moon (40), at the Standing Stones.

/// The Alpha, a stronger Greater Werewolf, appears at the Stones and stays near them, two Ravenous
/// Werewolves on them.
fn moon_start(g: &mut Game, i: usize) {
    let at = site(g, i);
    let guardians = g.guardian_player();
    let den = if clear_site(g, at) { at } else { spawn_plot_near(g, at).unwrap_or(at) };
    let alpha = place(g, guardians, "UNIT_GREATER_WEREWOLF", 1, den, Some(UnitAIType::UNITAI_ATTACK));
    promote(g, &alpha, "PROMOTION_HEROIC_STRENGTH");
    promote(g, &alpha, "PROMOTION_HEROIC_DEFENSE");
    for u in alpha {
        g.unit_set_name(u, "The Alpha".to_string());
        g.doom.leashed.push((u, at));
        g.doom.slots[i].units.push(u);
    }
    guard(g, i, "UNIT_RAVENOUS_WEREWOLF", KILL_GUARDS);
}

/// Failed: three barbarian Ravenous Werewolves appear next to each civilization's largest city
/// (not the defiler's), and every wild Wolf (and Wolf Pack) becomes a Greater Werewolf of
/// the barbarians'. The Alpha roams with them, and the unit that defiled the Stones becomes a Greater Werewolf.
fn moon_end(g: &mut Game, i: usize, unit: Option<UnitId>) {
    if cleansed(g, i) {
        return;
    }
    g.doom.leashed.clear();
    let d = g.d;
    let barbarian = g.barbarian_player();
    let greater = d.t::<UnitType>("UNIT_GREATER_WEREWOLF");
    let by = defiler(g, i);
    for p in civ_players(g) {
        let Some(c) = largest_city(g, p).filter(|_| by != Some(p)) else { continue };
        let center = g.city_plot(c);
        let Some(q) = spawn_plot_near(g, center) else { continue };
        place(g, barbarian, "UNIT_RAVENOUS_WEREWOLF", 3, q, Some(UnitAIType::UNITAI_ATTACK));
    }
    let wolves = [d.t::<UnitType>("UNIT_WOLF"), d.t::<UnitType>("UNIT_WOLF_PACK")];
    for u in g.doom.slots[i].units.clone() {
        if g.units.contains(u) && !g.units[u].death_delay {
            g.wild_unit_joins(u, barbarian);
        }
    }
    let wild = g.wild_players();
    let turned: Vec<UnitId> = wild.iter().flat_map(|&p| g.players[p].units.iter()).copied().filter(|&u| wolves.contains(&g.units[u].unit_type)).chain(unit).collect();
    for u in turned {
        if !g.units.contains(u) || g.units[u].death_delay {
            continue;
        }
        let (x, y) = (g.units[u].x, g.units[u].y);
        let owner = if g.unit_is_barbarian(u) { barbarian } else { g.units[u].owner };
        let w = g.player_init_unit(owner, greater, x, y, None, None);
        g.unit_convert(w, u);
    }
}

// ---------------------------------------------------------------------------------------------
// The Four Horsemen (40, 50, 60, 70: four events), at the Broken Sepulcher.

const HORSEMEN: [&str; 4] = ["UNIT_STEPHANOS", "UNIT_BUBOES", "UNIT_YERSINIA", "UNIT_ARS"];

fn horseman_start(g: &mut Game, i: usize) {
    let stage = g.doom_slot_card(i).map_or(0, |(_, stage)| stage);
    loose(g, i, HORSEMEN[stage.min(3)]);
    guard(g, i, "UNIT_WRAITH", KILL_GUARDS);
}

/// Failed: he stays in the world; he never attacks the defiler.
fn horseman_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if let Some(p) = defiler(g, i) {
        let units = g.doom.slots[i].units.clone();
        truce(g, p, units, None);
    }
}

// ---------------------------------------------------------------------------------------------
// The Blade Returns (50), at Letum Frigus.

fn blade_start(g: &mut Game, i: usize) {
    post_guards(g, i, "UNIT_GREATER_WEREWOLF", 4);
}

/// Cleansed: the Godslayer is destroyed. Failed: it lies at Letum Frigus for whoever takes it, or
/// the unit that defiled the site has it.
fn blade_end(g: &mut Game, i: usize, unit: Option<UnitId>) {
    if cleansed(g, i) {
        return;
    }
    let at = site(g, i);
    match unit {
        Some(u) => promote(g, &[u], "PROMOTION_GODSLAYER"),
        None => {
            let barbarian = g.barbarian_player();
            place(g, barbarian, "EQUIPMENT_GODSLAYER", 1, at, None);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Falling of the Wings (60), at the Pyre of the Seraphic.

/// The Scorched Host descends beside the Pyre, with Sariel; with no room for it anywhere, Sariel
/// comes alone, among the Devils. Fire Elementals of the Seal Guardians guard the Pyre, so that whoever
/// comes to break the seal need not be at war with the Host.
fn wings_start(g: &mut Game, i: usize) {
    let at = site(g, i);
    match new_civs_2::fire_scorched_host(g, at) {
        Some(sariel) => g.doom.slots[i].units.push(sariel),
        None => {
            loose(g, i, "UNIT_SARIEL");
        }
    }
    guard(g, i, "UNIT_FIRE_ELEMENTAL", KILL_GUARDS);
}

/// What the Republic gains when its seal fails: a trait, and a squad in its capital.
const WINGS_BOOST_TRAIT: &str = "TRAIT_ORGANIZED";
const WINGS_BOOST: [(&str, usize); 3] = [("UNIT_NATIONAL_GUARD", 2), ("UNIT_FUSILIER", 3), ("UNIT_PEOPLES_CANNON", 1)];

/// Failed: the Republic is strengthened (Sariel alone among the Devils gains nothing).
fn wings_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if cleansed(g, i) {
        return;
    }
    if let Some(np) = seal_civ(g, i) {
        corrupt_civ(g, i, np);
        let capital: Vec<CityId> = g.player_get_capital_city(np).into_iter().collect();
        strengthen(g, np, WINGS_BOOST_TRAIT, &capital, &WINGS_BOOST);
    }
}

// ---------------------------------------------------------------------------------------------
// The civilizations of seals.

/// The civilization slot `i`'s seal brings into the game: the Kingdom and the Republic as the event
/// starts, the Court when the seal fails.
pub fn seal_civ_type(g: &Game, i: usize) -> Option<CivilizationType> {
    let name = match g.doom_slot_card(i)?.0.key {
        SCALED_KINGDOM => "CIVILIZATION_SCALED_KINGDOM",
        BROOD => "CIVILIZATION_BROOD",
        SCORCHED_HOST => "CIVILIZATION_SCORCHED_HOST",
        _ => return None,
    };
    g.d.ty::<CivilizationType>(name)
}

/// The living player of [`seal_civ_type`].
pub fn seal_civ(g: &Game, i: usize) -> Option<PlayerId> {
    let civ = seal_civ_type(g, i)?;
    civ_players(g).into_iter().find(|&p| g.player_get_civilization_type(p) == Some(civ))
}

// ---------------------------------------------------------------------------------------------
// The Long Night (70), at the Mirror of Heaven.

/// -1 food on every tile, and no healing outside cities (`Game::doom_night_strikes`): every tile's
/// yield is computed again.
fn night_start(g: &mut Game, i: usize) {
    post_guards(g, i, "UNIT_WRAITH", 3);
    update_yields(g, |_, _| true);
}

/// Cleansed, it is over; failed, it lasts for the rest of the game, but for the defiler.
fn night_end(g: &mut Game, _: usize, _: Option<UnitId>) {
    update_yields(g, |_, _| true);
}

// ---------------------------------------------------------------------------------------------
// Hellfire (80), at Bradeline's Well.

/// How far the Hell Gate turns the land.
const GATE_RADIUS: i32 = 5;

fn hellfire_start(g: &mut Game, i: usize) {
    let guards = guard(g, i, "UNIT_CHAMPION", 3);
    promote(g, &guards, "PROMOTION_DEMON");
}

/// While the Gate is open, the nearest tile that can turns to hell terrain.
fn hellfire_turn(g: &mut Game, i: usize) {
    let at = site(g, i);
    if g.doom.slots[i].running() && !g.is_option(GameOptionType::GAMEOPTION_NO_PLOT_COUNTER) {
        let (x, y) = g.map.xy(at);
        let next = plots_within(g, x, y, GATE_RADIUS)
            .into_iter()
            .filter(|&q| {
                let pl = &g.map.plots[q];
                pl.terrain_type.is_some_and(|t| g.d.terrains[t].terrain_up.is_some() && pl.plot_counter <= g.d.terrains[t].plot_counter_up)
            })
            .min_by_key(|&q| (dist(g, at, q), q));
        if let Some(q) = next {
            g.plot_change_plot_counter(q, 100);
            g.doom.slots[i].targets.push(q.0 as i32);
        }
    }
}

/// Cleansed: the Gate closes and its hell terrain turns back. Failed: Hellfire breaks out across
/// the map (FFH2's, once, for player 0).
fn hellfire_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if cleansed(g, i) {
        for q in named(g, i) {
            g.plot_change_plot_counter(q, -100);
        }
    } else {
        armageddon_effect(g, "doArmageddonHellfire", PlayerId(0));
    }
}

// ---------------------------------------------------------------------------------------------
// The Sky Falls (80), at the Ring of Carcer.

/// How many cities the meteors strike.
const METEORS: usize = 10;

/// The ten largest cities are named. The Ring lets any unit in while the event runs.
fn sky_start(g: &mut Game, i: usize) {
    let at = site(g, i);
    g.map.plots[at].min_level = -1;
    post_guards(g, i, "UNIT_FIRE_ELEMENTAL", 3);
    let cities: Vec<PlotIdx> = cities_by_size(g).into_iter().take(METEORS).map(|c| g.city_plot(c)).collect();
    name(g, i, &cities);
}

/// Failed: the meteors strike the named cities; the defiler's are spared, and the next largest
/// struck in their place. The Ring shuts, if it still stands.
fn sky_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    let at = site(g, i);
    if g.map.plots[at].improvement_type == g.d.ty::<ImprovementType>("IMPROVEMENT_RING_OF_CARCER") {
        g.map.plots[at].min_level = crate::ffh::events::RING_MIN_LEVEL;
    }
    if cleansed(g, i) {
        return;
    }
    let mut cities = named_cities(g, i);
    if let Some(p) = defiler(g, i) {
        cities.retain(|&c| g.cities[c].owner != p);
        for c in cities_by_size(g) {
            if cities.len() < METEORS && !cities.contains(&c) && g.cities[c].owner != p {
                cities.push(c);
            }
        }
    }
    strike(g, cities);
}

/// The terrain the meteors leave.
pub const CRATER: &str = "TERRAIN_CRATER";

/// Meteors strike the ten largest cities, largest first: units there take damage equal to 50% of
/// Meteors strike `cities`: units there take damage equal to 50% of
/// their hit points, each city loses 2 population, and half of its [`crater_sites`] (rounded
/// down) become Crater, drawn one at a time with the game's random numbers. Then every city stops
/// working the plots that are Crater now (the citizens are placed again on its turn).
fn strike(g: &mut Game, cities: Vec<CityId>) {
    let crater = g.d.t::<TerrainType>(CRATER);
    for c in cities {
        if !g.cities.contains(c) {
            continue;
        }
        let p = g.city_plot(c);
        damage_units(g, p, 50);
        lose_population(g, c, 2);
        let mut sites = crater_sites(g, c, crater);
        for _ in 0..sites.len() / 2 {
            let k = g.soren_rand_num(sites.len() as i32, "The Sky Falls") as usize;
            make_crater(g, sites.remove(k), crater);
        }
    }
    for c in g.cities.ids() {
        g.city_verify_working_plots(c);
    }
}

/// The land plots of `c`'s work radius a meteor may turn to Crater, in the radius's order: not
/// the city's own plot, a peak, water, another city's plot or Crater already.
pub(crate) fn crater_sites(g: &Game, c: CityId, crater: TerrainType) -> Vec<PlotIdx> {
    let mut out = Vec::new();
    for i in 0..g.city_num_city_plots(c) as usize {
        let Some(q) = g.city_index_plot(c, i) else { continue };
        let pl = &g.map.plots[q];
        if i == crate::defs::CITY_HOME_PLOT
            || g.plot_is_water(q)
            || g.plot_is_peak(q)
            || pl.plot_city.is_some()
            || pl.terrain_type == Some(crater)
            || out.contains(&q)
        {
            continue;
        }
        out.push(q);
    }
    out
}

/// `p` becomes Crater: a hills plot of terrain Crater, without improvement, feature or resource
/// (its route stays); a temporary terrain on it ends. Crater can carry no improvement and no city
/// works it (`Game::plot_is_unimprovable`, `Game::plot_is_unworkable`).
fn make_crater(g: &mut Game, p: PlotIdx, crater: TerrainType) {
    g.plot_set_improvement_type(p, None);
    g.plot_set_feature_type(p, None);
    g.plot_set_bonus_type(p, None);
    g.map.plots[p].temp_terrain_timer = 0;
    g.map.plots[p].real_terrain_type = None;
    g.plot_set_plot_type(p, PlotType::PLOT_HILLS, true);
    g.plot_set_terrain_type(p, crater, true);
}

// ---------------------------------------------------------------------------------------------
// Wrath (90), at Odio's Prison.

/// The Avatar of Wrath breaks out, demon Champions stay at the Prison, and half of each civilization's living land units become
/// Enraged (FFH2's).
fn wrath_start(g: &mut Game, i: usize) {
    loose(g, i, "UNIT_WRATH");
    let guards = guard(g, i, "UNIT_CHAMPION", KILL_GUARDS);
    promote(g, &guards, "PROMOTION_DEMON");
    ffh2_event_all(g, "doArmageddonWrath", None);
}

/// Cleansed: every Enraged unit recovers. Defiled: the defiler's do, and he never attacks them.
fn wrath_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    let by = defiler(g, i);
    if let Some(p) = by {
        let units = g.doom.slots[i].units.clone();
        truce(g, p, units, None);
    }
    if cleansed(g, i) || by.is_some() {
        let enraged = g.d.t::<PromotionType>("PROMOTION_ENRAGED");
        for u in g.units.ids() {
            if g.units[u].has_promotion[enraged] && by.map_or(true, |p| g.units[u].owner == p) {
                g.unit_set_has_promotion(u, enraged, false);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Sundering (90), at the Remnants of Patria.

/// The cities that would secede are named.
fn sundering_start(g: &mut Game, i: usize) {
    post_guards(g, i, "UNIT_CHAMPION", 3);
    let cities = sundering::sundering_cities(g);
    name(g, i, &cities);
}

/// Failed: they secede, but the defiler's.
fn sundering_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if !cleansed(g, i) {
        let cities = named(g, i);
        sundering::secede(g, &cities, defiler(g, i));
    }
}

// ---------------------------------------------------------------------------------------------
// Apocalypse (100), the final event, at the Seven Pines.

/// The guards: the Avatar of Wrath, if he lives and nobody has him, and a demon Champion for each
/// event that failed (at least two). He joins the Seal Guardians, so that the Infernals, at peace
/// with the Devils, can fight him too.
fn final_start(g: &mut Game, i: usize) {
    let failed = g.doom_tally().1;
    let guards = guard(g, i, "UNIT_CHAMPION", failed.max(FINAL_GUARDS));
    promote(g, &guards, "PROMOTION_DEMON");
    let wrath = g.d.t::<UnitType>("UNIT_WRATH");
    let avatar = g.players[g.devil_player()].units.iter().copied().find(|&u| !g.units[u].death_delay && g.units[u].unit_type == wrath);
    if let Some(u) = avatar.filter(|_| !guards.is_empty()) {
        let u = g.wild_unit_joins(u, g.guardian_player());
        let (x, y) = g.map.xy(site(g, i));
        g.unit_set_xy(u, x, y, false);
        if g.units.contains(u) {
            g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_CITY_DEFENSE);
            g.doom.slots[i].guards.push(u);
        }
    }
}

/// Failed (or never started): the Apocalypse strikes everyone but its defiler (FFH2's). Cleansed,
/// it averts Armageddon (`armageddon.rs`).
fn final_end(g: &mut Game, i: usize, _: Option<UnitId>) {
    if !cleansed(g, i) {
        ffh2_event_all(g, "doArmageddonApocalypse", defiler(g, i));
        let turn = g.game_turn();
        g.log.msg_to_at(turn, Audience::Everyone, (-1, -1), LogMark::Event, || "The Apocalypse kills units and halves cities across the world.".to_string());
    }
}

/// For tests: a sea dug by hand (the test maps are nearly all land): the first 8 x 8 block of
/// land without a unit or a city, with land all around it (a sea of its own), becomes water,
/// its outer ring Coast and the rest Ocean. Returns its plots.
#[cfg(test)]
pub(crate) fn dig_test_sea(g: &mut Game) -> Vec<PlotIdx> {
    const SIDE: i32 = 8;
    let (w, h) = (g.map.grid_width, g.map.grid_height);
    let square = |g: &Game, ox: i32, oy: i32, side: i32| -> Vec<PlotIdx> {
        (0..side).flat_map(|dy| (0..side).map(move |dx| (ox + dx, oy + dy))).filter_map(|(x, y)| g.map.plot_xy(x, y)).collect()
    };
    for oy in 2..h - SIDE - 2 {
        for ox in 2..w - SIDE - 2 {
            let block = square(g, ox, oy, SIDE);
            let around = square(g, ox - 1, oy - 1, SIDE + 2);
            let clear = block.len() == (SIDE * SIDE) as usize
                && around.iter().all(|&p| !g.plot_is_water(p))
                && block.iter().all(|&p| g.map.plots[p].units.is_empty() && g.map.plots[p].plot_city.is_none());
            if clear {
                for &p in &block {
                    g.plot_set_plot_type(p, PlotType::PLOT_OCEAN, true);
                }
                return block;
            }
        }
    }
    panic!("no room for a sea");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::GameSetup;

    fn game(civs: usize) -> Game {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, civs, "WORLDSIZE_SMALL", 3));
        g.game_init();
        g
    }

    /// Starts stage `stage` of the card `key` at `at`: its slot.
    fn start(g: &mut Game, key: &str, stage: usize, at: PlotIdx) -> usize {
        let i = g.doom_put(key, stage, at);
        g.doom_start(i);
        i
    }

    /// The event of slot `i` ends, defiled by `by` (`None`: its turns ran out) or cleansed.
    fn fail(g: &mut Game, i: usize, by: Option<PlayerId>) {
        g.doom_end(i, DoomState::Failed, by, None);
    }

    fn cleanse(g: &mut Game, i: usize) {
        g.doom_end(i, DoomState::Cleansed, None, None);
    }

    /// The empty passable land plots, in plot order.
    fn open_land(g: &Game) -> Vec<PlotIdx> {
        g.map
            .plot_ids()
            .filter(|&p| !g.plot_is_water(p) && !g.plot_is_impassable(p) && g.map.plots[p].plot_city.is_none() && g.map.plots[p].units.is_empty())
            .collect()
    }

    fn civ(g: &Game, i: usize) -> PlayerId {
        civ_players(g)[i]
    }

    fn city_at(g: &mut Game, p: PlayerId, at: PlotIdx, pop: i32) -> CityId {
        let (x, y) = g.map.xy(at);
        let c = g.player_init_city(p, x, y, true, true);
        g.city_set_population(c, pop);
        c
    }

    fn unit_at(g: &mut Game, p: PlayerId, name: &str, at: PlotIdx) -> UnitId {
        let (x, y) = g.map.xy(at);
        let unit = g.d.t::<UnitType>(name);
        g.player_init_unit(p, unit, x, y, None, None)
    }

    /// The units of type `name` of `owner` on `p`.
    fn count(g: &Game, p: PlotIdx, owner: PlayerId, name: &str) -> usize {
        let unit = g.d.t::<UnitType>(name);
        g.map.plots[p].units.iter().filter(|&&u| g.units[u].unit_type == unit && g.units[u].owner == owner && !g.units[u].death_delay).count()
    }

    #[test]
    fn the_wild_awakens_spawns_three_at_every_lair_but_an_occupied_one() {
        let mut g = game(2);
        let d = g.d;
        let barrow = d.t::<ImprovementType>("IMPROVEMENT_BARROW");
        let land = open_land(&g);
        let (free, held, bones) = (land[0], land[land.len() - 1], land[land.len() / 2]);
        // A civilization's unit stands on the second lair (placed first: a unit entering a lair
        // destroys it).
        let p0 = civ(&g, 0);
        unit_at(&mut g, p0, "UNIT_WARRIOR", held);
        g.plot_set_improvement_type(free, Some(barrow));
        g.plot_set_improvement_type(held, Some(barrow));
        let barbarian = g.barbarian_player();
        let i = start(&mut g, WILD_AWAKENS, 0, bones);
        assert_eq!(g.doom.slots[i].guards.len(), 3);
        fail(&mut g, i, Some(p0));
        assert_eq!(count(&g, free, barbarian, "UNIT_SKELETON"), 3);
        assert_eq!(count(&g, held, barbarian, "UNIT_SKELETON"), 0);
        // The lairs' units leave the defiler's alone.
        let (x, y) = g.map.xy(free);
        let next = plots_within(&g, x, y, 1).into_iter().find(|&q| q != free && !g.plot_is_water(q) && !g.plot_is_impassable(q)).unwrap();
        let mine = unit_at(&mut g, p0, "UNIT_WARRIOR", next);
        let wild = g.map.plots[free].units[0];
        assert!(g.doom_keeps_out(wild, next));
        g.unit_kill(mine, false, None);
        assert!(!g.doom_keeps_out(wild, next));
        // Not without barbarians.
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
        assert!(!lairs_on(&g));
    }

    #[test]
    fn blight_sickens_every_city_but_the_holders_and_the_defilers() {
        let mut g = game(2);
        let (p0, p1) = (civ(&g, 0), civ(&g, 1));
        let land = open_land(&g);
        let (a, b, pool) = (land[0], land[land.len() / 2], land[land.len() - 1]);
        let (ca, cb) = (city_at(&mut g, p0, a, 3), city_at(&mut g, p1, b, 3));
        let near = unit_at(&mut g, p0, "UNIT_WARRIOR", a);
        let (ha, hb) = (g.city_bad_health(ca, false, 0), g.city_bad_health(cb, false, 0));
        let i = start(&mut g, BLIGHT, 0, pool);
        assert!(g.units[near].damage > 0, "death damage");
        assert_eq!((g.city_bad_health(ca, false, 0), g.city_bad_health(cb, false, 0)), (ha + BLIGHT_HEALTH, hb + BLIGHT_HEALTH));
        let holder = unit_at(&mut g, p0, "UNIT_WARRIOR", pool);
        assert_eq!((g.city_bad_health(ca, false, 0), g.city_bad_health(cb, false, 0)), (ha, hb + BLIGHT_HEALTH));
        g.unit_kill(holder, false, None);
        assert_eq!(g.city_bad_health(ca, false, 0), ha + BLIGHT_HEALTH);
        // Defiled, it lasts as long again for the others.
        fail(&mut g, i, Some(p0));
        assert_eq!(g.doom.slots[i].until, Some(g.game_turn() + g.doom_event_turns()));
        assert_eq!((g.city_bad_health(ca, false, 0), g.city_bad_health(cb, false, 0)), (ha, hb + BLIGHT_HEALTH));
        g.doom.slots[i].until = None;
        assert_eq!(g.city_bad_health(cb, false, 0), hb);
    }

    #[test]
    fn the_sea_recedes_turns_the_coast_by_maenalus_to_grassland_and_back() {
        let mut g = game(2);
        let d = g.d;
        let (grass, isle) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<ImprovementType>("IMPROVEMENT_AIFON_ISLE"));
        let sea = dig_test_sea(&mut g);
        let at = *sea.iter().find(|&&q| sea_site_ok(&g, q) && coast_near(&g, q).iter().all(|c| sea.contains(c))).unwrap_or(&sea[sea.len() / 2]);
        assert!(sea_site_ok(&g, at));
        let p0 = civ(&g, 0);
        let bed = sea_bed(&g, at);
        assert!(bed.contains(&at) && bed.len() >= SEA_MIN_PLOTS);
        let sailed = *bed.iter().find(|&&q| q != at).unwrap();
        let ship = unit_at(&mut g, p0, "UNIT_CARAVEL", sailed);
        let i = start(&mut g, SEA_RECEDES, 0, at);
        assert_eq!(named(&g, i), bed);
        assert!(bed.iter().all(|&q| !g.plot_is_water(q) && g.map.plots[q].terrain_type == Some(grass)));
        assert_eq!(g.map.plots[at].improvement_type, Some(isle));
        assert_eq!(g.doom.slots[i].guards.len(), 3, "the Drowns stand on it");
        assert!(!g.units.contains(ship) || g.units[ship].death_delay || g.plot_is_water(g.unit_plot(ship)), "the ship moved to water");
        // A city on the new land, and a unit: the sea returns around the one, the other goes ashore.
        let town = *bed.iter().rev().find(|&&q| q != at && g.map.plots[q].units.is_empty()).unwrap();
        city_at(&mut g, p0, town, 2);
        let wet = *bed.iter().find(|&&q| q != at && q != town && g.map.plots[q].units.is_empty()).unwrap();
        let walker = unit_at(&mut g, p0, "UNIT_WARRIOR", wet);
        fail(&mut g, i, None);
        assert!(!g.plot_is_water(town) && g.plot_is_water(wet) && g.plot_is_water(at));
        assert_eq!(g.map.plots[at].improvement_type, Some(isle));
        assert!(g.units.contains(walker) && !g.plot_is_water(g.unit_plot(walker)));
    }

    #[test]
    fn volcanic_spring_erupts_on_the_named_hill() {
        let mut g = game(2);
        let d = g.d;
        let p0 = civ(&g, 0);
        let land = open_land(&g);
        let site = land[land.len() / 2];
        let city = city_at(&mut g, p0, site, 6);
        let (cx, cy) = g.map.xy(site);
        // One hill near the only city: the others within 3 are made flat.
        for q in plots_within(&g, cx, cy, 3) {
            if g.plot_is_hills(q) {
                g.plot_set_plot_type(q, PlotType::PLOT_LAND, true);
            }
        }
        let ring: Vec<PlotIdx> = plots_within(&g, cx, cy, 1).into_iter().filter(|&q| q != site && !g.plot_is_water(q) && !g.plot_is_peak(q)).collect();
        let hill = ring[0];
        g.plot_set_plot_type(hill, PlotType::PLOT_HILLS, true);
        g.plot_set_feature_type(hill, None);
        let stones = *open_land(&g).iter().find(|&&q| dist(&g, q, site) > 6).unwrap();
        let i = start(&mut g, VOLCANIC_SPRING, 0, stones);
        assert_eq!(named(&g, i), [hill]);

        // Around it: a unit on the hill, one next to it, a farm.
        let (hx, hy) = g.map.xy(hill);
        let around: Vec<PlotIdx> = plots_within(&g, hx, hy, 1).into_iter().filter(|&q| q != hill && q != site && !g.plot_is_water(q) && !g.plot_is_impassable(q)).collect();
        let on_hill = unit_at(&mut g, p0, "UNIT_WARRIOR", hill);
        let beside = unit_at(&mut g, p0, "UNIT_WARRIOR", around[0]);
        let farm_plot = *around.last().unwrap();
        g.plot_set_improvement_type(farm_plot, Some(d.t::<ImprovementType>("IMPROVEMENT_FARM")));

        // The defiler's own hill gives its food and does no harm.
        let mut kind = Game::load(d, &g.save()).unwrap();
        fail(&mut kind, i, Some(p0));
        let (kx, ky) = kind.map.xy(around[0]);
        assert!(kind.plot_is_hills(hill) && kind.plot_extra_yield(kx, ky, YieldType::YIELD_FOOD) == 1);
        fail(&mut g, i, None);
        assert!(!g.plot_is_hills(hill) && !g.plot_is_water(hill));
        assert_eq!(g.map.plots[hill].feature_type, Some(d.t::<FeatureType>("FEATURE_VOLCANO")));
        let half = g.unit_max_hit_points(beside) / 2;
        assert_eq!(g.units[beside].damage, half);
        assert_eq!(g.units[on_hill].damage, half);
        assert_ne!(g.unit_plot(on_hill), hill, "the survivor left the volcano");
        assert_eq!(g.map.plots[farm_plot].improvement_type, None);
        assert_eq!(g.cities[city].population, 4, "a city within 1 loses 2 population");
        let (fx, fy) = g.map.xy(around[0]);
        assert_eq!(g.plot_extra_yield(fx, fy, YieldType::YIELD_FOOD), 1, "+1 food next to the volcano");
        assert_eq!(g.plot_extra_yield(hx, hy, YieldType::YIELD_FOOD), 0);
    }

    #[test]
    fn werewolf_moon_raises_werewolves_by_the_largest_city_and_turns_the_wolves() {
        let mut g = game(2);
        let (p0, barbarian) = (civ(&g, 0), g.barbarian_player());
        let land = open_land(&g);
        let (site, stones) = (land[land.len() / 2], land[0]);
        let small = *land.iter().find(|&&p| dist(&g, p, site) > 6 && dist(&g, p, stones) > 6).unwrap();
        let big = city_at(&mut g, p0, site, 5);
        city_at(&mut g, p0, small, 2);
        let den = *open_land(&g).iter().find(|&&p| dist(&g, p, site) > 3 && dist(&g, p, small) > 3 && dist(&g, p, stones) > 3).unwrap();
        let wolf = unit_at(&mut g, barbarian, "UNIT_WOLF", den);
        let i = start(&mut g, WEREWOLF_MOON, 0, stones);
        let alpha = g.doom.slots[i].units[0];
        assert!(g.unit_plot(alpha) == stones && g.doom_keeps_out(alpha, den), "it stays by the Stones");
        assert_eq!(g.unit_doom_act_refusal(alpha, false), Some(crate::deck::doom::DoomActRefusal::NotCombatUnit));
        // Its death cleanses the event.
        let mut slain = Game::load(g.d, &g.save()).unwrap();
        slain.unit_kill(alpha, false, Some(p0));
        assert_eq!((slain.doom.slots[i].state, slain.doom.slots[i].by), (DoomState::Cleansed, Some(p0)));
        assert!(slain.units.contains(wolf));
        // Failed, the Moon has its way.
        fail(&mut g, i, None);
        let (bx, by) = g.map.xy(g.city_plot(big));
        let near: usize = plots_within(&g, bx, by, 2).iter().map(|&q| count(&g, q, barbarian, "UNIT_RAVENOUS_WEREWOLF")).sum();
        assert_eq!(near, 3, "three by the largest city");
        assert!(!g.units.contains(wolf) || g.units[wolf].death_delay, "the wolf is gone");
        assert_eq!(count(&g, den, barbarian, "UNIT_GREATER_WEREWOLF"), 1, "a Greater Werewolf in its place");
        assert!(!g.doom_keeps_out(alpha, den), "the Alpha roams");
    }

    #[test]
    fn a_horseman_is_an_event_ended_by_his_death_and_spares_his_defiler() {
        let mut g = game(2);
        let (p0, p1) = (civ(&g, 0), civ(&g, 1));
        let land = open_land(&g);
        let (tomb, a, b) = (land[0], land[land.len() / 3], land[land.len() / 2]);
        let first = start(&mut g, FOUR_HORSEMEN, 0, tomb);
        let second = start(&mut g, FOUR_HORSEMEN, 1, tomb);
        let (one, two) = (g.doom.slots[first].units[0], g.doom.slots[second].units[0]);
        assert_eq!((g.d.type_name(g.units[one].unit_type), g.d.type_name(g.units[two].unit_type)), ("UNIT_STEPHANOS", "UNIT_BUBOES"));
        g.unit_kill(one, false, Some(p1));
        assert_eq!((g.doom.slots[first].state, g.doom.slots[first].by), (DoomState::Cleansed, Some(p1)));
        assert!(g.doom.slots[second].running());
        fail(&mut g, second, Some(p0));
        unit_at(&mut g, p0, "UNIT_WARRIOR", a);
        unit_at(&mut g, p1, "UNIT_WARRIOR", b);
        assert!(g.units.contains(two) && g.doom_keeps_out(two, a) && !g.doom_keeps_out(two, b));
    }

    #[test]
    fn guards_hold_the_site_of_every_seal_restored_by_a_kill() {
        for c in CARDS.iter().filter(|c| c.kill) {
            for stage in 0..c.stages.len() {
                let mut g = game(2);
                let at = open_land(&g)[0];
                let i = start(&mut g, c.key, stage, at);
                let prey = g.doom.slots[i].units.clone();
                let guards = g.doom.slots[i].guards.clone();
                assert_eq!(guards.len(), KILL_GUARDS, "{}", c.key);
                assert!(guards.iter().all(|&u| g.unit_plot(u) == at && g.doom_unit_guards(u) && !prey.contains(&u)), "{}", c.key);
                // The guards dead, the seal still fails; what must be killed dead, it holds.
                for u in guards {
                    g.unit_kill(u, false, None);
                }
                assert!(g.doom.slots[i].running(), "{}", c.key);
                for u in prey {
                    g.unit_kill(u, false, None);
                }
                assert_eq!(g.doom.slots[i].state, DoomState::Cleansed, "{}", c.key);
            }
        }
    }

    #[test]
    fn the_godslayer_is_destroyed_left_lying_or_taken() {
        let mut g = game(2);
        let p0 = civ(&g, 0);
        let at = open_land(&g)[0];
        let i = start(&mut g, BLADE_RETURNS, 0, at);
        let barbarian = g.barbarian_player();
        assert_eq!(count(&g, at, g.guardian_player(), "UNIT_GREATER_WEREWOLF"), 4);
        let saved = g.save();
        cleanse(&mut g, i);
        assert_eq!(count(&g, at, barbarian, "EQUIPMENT_GODSLAYER"), 0);
        let mut g = Game::load(g.d, &saved).unwrap();
        fail(&mut g, i, None);
        assert_eq!(count(&g, at, barbarian, "EQUIPMENT_GODSLAYER"), 1);
        let mut g = Game::load(g.d, &saved).unwrap();
        let taker = unit_at(&mut g, p0, "UNIT_WARRIOR", at);
        g.doom_end(i, DoomState::Failed, Some(p0), Some(taker));
        assert!(g.units[taker].has_promotion[g.d.t::<PromotionType>("PROMOTION_GODSLAYER")]);
        assert_eq!(count(&g, at, barbarian, "EQUIPMENT_GODSLAYER"), 0);
    }

    /// The Godslayer lying in the wild is seen and taken like any other item (the entity audit,
    /// F1369).
    #[test]
    fn a_unit_that_reaches_the_godslayer_takes_it() {
        let mut g = game(2);
        let d = g.d;
        let (p0, barbarian) = (civ(&g, 0), g.barbarian_player());
        let (team, theirs) = (g.players[p0].team, g.players[barbarian].team);
        g.teams[team].at_war[theirs] = true;
        g.teams[theirs].at_war[team] = true;
        let land: Vec<PlotIdx> = open_land(&g).into_iter().filter(|&q| g.map.plots[q].owner.is_none() && g.map.plots[q].improvement_type.is_none()).collect();
        let (at, from) = (land[0], land[1]);
        let blade = d.t::<UnitType>("EQUIPMENT_GODSLAYER");
        let lying = unit_at(&mut g, barbarian, "EQUIPMENT_GODSLAYER", at);
        assert!(g.unit_is_visible_to(lying, team));
        let warrior = unit_at(&mut g, p0, "UNIT_WARRIOR", from);
        let (x, y) = g.map.xy(at);
        g.unit_set_xy(warrior, x, y, false);
        let owners: Vec<PlayerId> = g.units.iter().filter(|(_, u)| u.unit_type == blade && !u.death_delay).map(|(_, u)| u.owner).collect();
        assert_eq!(owners, [p0]);
        assert!(g.unit_can_cast(warrior, d.t::<SpellType>("SPELL_TAKE_GODSLAYER_UNIT"), false));
    }

    #[test]
    fn the_sky_falls_on_the_ten_largest_cities() {
        let mut g = game(2);
        let barb = g.barbarian_player();
        g.player_kill_cities(barb);
        let p0 = civ(&g, 0);
        let land = open_land(&g);
        let step = land.len() / 12;
        let cities: Vec<CityId> = (0..11).map(|i| city_at(&mut g, p0, land[i * step], i as i32 + 2)).collect();
        let pops: Vec<i32> = cities.iter().map(|&c| g.cities[c].population).collect();
        let largest = g.city_plot(cities[10]);
        let fresh = unit_at(&mut g, p0, "UNIT_WARRIOR", largest);
        let hurt = unit_at(&mut g, p0, "UNIT_WARRIOR", largest);
        g.unit_change_damage(hurt, 60, None);
        let ring = *open_land(&g).last().unwrap();
        let i = start(&mut g, SKY_FALLS, 0, ring);
        assert_eq!(g.map.plots[ring].min_level, -1, "the Ring is open");
        assert_eq!(named(&g, i).len(), METEORS);
        fail(&mut g, i, None);
        assert_eq!(g.map.plots[ring].min_level, crate::ffh::events::RING_MIN_LEVEL);
        assert_eq!(g.cities[cities[0]].population, pops[0], "the smallest of eleven is spared");
        for i in 1..11 {
            assert_eq!(g.cities[cities[i]].population, pops[i] - 2);
        }
        assert_eq!(g.units[fresh].damage, g.unit_max_hit_points(fresh) / 2);
        assert!(!g.units.contains(hurt) || g.units[hurt].death_delay, "a unit already half hurt dies");
    }

    /// The plots of `c`'s work radius (distinct).
    fn radius(g: &Game, c: CityId) -> Vec<PlotIdx> {
        let mut out: Vec<PlotIdx> = (0..g.city_num_city_plots(c) as usize).filter_map(|i| g.city_index_plot(c, i)).collect();
        out.sort();
        out.dedup();
        out
    }

    #[test]
    fn the_sky_falls_turns_half_of_a_struck_citys_land_to_crater() {
        let mut g = game(2);
        let d = g.d;
        let crater = d.t::<TerrainType>(CRATER);
        let p0 = civ(&g, 0);
        let land = open_land(&g);
        let site = land[land.len() / 2];
        let city = city_at(&mut g, p0, site, 8);
        // In the radius: a peak, and on every other plot but the city's an improvement, a forest,
        // a resource and a road (the land the meteors may take).
        let around: Vec<PlotIdx> = radius(&g, city).into_iter().filter(|&q| q != site && !g.plot_is_water(q)).collect();
        let peak = around[0];
        g.plot_set_plot_type(peak, PlotType::PLOT_PEAK, true);
        let (farm, forest, wheat, road) = (
            d.t::<ImprovementType>("IMPROVEMENT_FARM"),
            d.t::<FeatureType>("FEATURE_FOREST"),
            d.t::<BonusType>("BONUS_WHEAT"),
            d.t::<RouteType>("ROUTE_ROAD"),
        );
        for &q in &around[1..] {
            g.plot_set_feature_type(q, Some(forest));
            g.plot_set_bonus_type(q, Some(wheat));
            g.plot_set_improvement_type(q, Some(farm));
            g.plot_set_route_type(q, Some(road), true);
        }
        let sites = crater_sites(&g, city, crater);
        assert!(!sites.contains(&site) && !sites.contains(&peak));
        assert_eq!(sites.len(), around.len() - 1, "every land plot of the radius but the city's and the peak");

        strike(&mut g, vec![city]);
        let craters: Vec<PlotIdx> = radius(&g, city).into_iter().filter(|&q| g.map.plots[q].terrain_type == Some(crater)).collect();
        assert_eq!(craters.len(), sites.len() / 2, "half, rounded down");
        for &q in &craters {
            let pl = &g.map.plots[q];
            assert!(sites.contains(&q) && g.plot_is_hills(q));
            assert_eq!((pl.improvement_type, pl.feature_type, pl.bonus_type), (None, None, None));
            assert_eq!(pl.route_type, Some(road), "the road stays");
            assert_eq!(pl.yields, [0, 0, 0], "Crater yields nothing");
            assert!(!g.cities[city].working_plot[g.city_plot_index(city, q).unwrap()], "no citizen on it");
        }
        assert!(g.plot_is_peak(peak) && g.map.plots[site].terrain_type != Some(crater));
        // The rest of the land keeps what it had.
        for &q in sites.iter().filter(|q| !craters.contains(q)) {
            assert_eq!(g.map.plots[q].improvement_type, Some(farm));
        }
        // The citizens the craters took are placed again, never on Crater.
        g.city_assign_working_plots(city);
        assert!(craters.iter().all(|&q| !g.cities[city].working_plot[g.city_plot_index(city, q).unwrap()]));
        // A city struck again: half of what is left (the craters are not counted).
        assert_eq!(crater_sites(&g, city, crater).len(), sites.len() - craters.len());
    }

    #[test]
    fn crater_cannot_be_improved_or_worked_but_takes_a_road() {
        let mut g = game(2);
        let d = g.d;
        let crater = d.t::<TerrainType>(CRATER);
        let p0 = civ(&g, 0);
        let land = open_land(&g);
        let site = land[land.len() / 2];
        let city = city_at(&mut g, p0, site, 4);
        let (sx, sy) = g.map.xy(site);
        let next: Vec<PlotIdx> = plots_within(&g, sx, sy, 1).into_iter().filter(|&q| q != site && !g.plot_is_water(q) && !g.plot_is_peak(q)).collect();
        let (hill, pit) = (next[0], next[1]);
        for q in [hill, pit] {
            g.plot_set_feature_type(q, None);
            g.plot_set_plot_type(q, PlotType::PLOT_HILLS, true);
            g.plot_set_terrain_type(q, d.t::<TerrainType>("TERRAIN_GRASS"), true);
        }
        let mine = d.t::<ImprovementType>("IMPROVEMENT_MINE");
        let team = Some(g.players[p0].team);
        assert!(g.plot_can_have_improvement(hill, mine, team, false) && g.plot_can_have_improvement(pit, mine, team, false), "hills take a mine");
        assert!(g.city_can_work(city, hill) && g.city_can_work(city, pit));

        make_crater(&mut g, pit, crater);
        assert!(g.plot_is_unimprovable(pit) && g.plot_is_unworkable(pit));
        assert!(d.improvements.keys().all(|i| !g.plot_can_have_improvement(pit, i, team, false)), "no improvement on Crater");
        assert!(g.plot_can_have_improvement(hill, mine, team, false));
        assert!(!g.city_can_work(city, pit), "no city works Crater");
        assert!(g.city_can_work(city, hill));
        assert!(g.plot_can_build(pit, d.t::<BuildType>("BUILD_ROAD"), p0, false), "a road can be built");
        assert!(!g.plot_can_build(pit, d.t::<BuildType>("BUILD_MINE"), p0, false));
        // Under a temporary terrain it stays Crater for these rules.
        g.map.plots[pit].real_terrain_type = Some(crater);
        g.map.plots[pit].terrain_type = Some(d.t::<TerrainType>("TERRAIN_SNOW"));
        assert!(g.plot_is_unimprovable(pit) && g.plot_is_unworkable(pit));
    }

    #[test]
    fn crater_moves_defends_and_fights_as_hills() {
        let mut g = game(2);
        let d = g.d;
        let crater = d.t::<TerrainType>(CRATER);
        let grass = d.t::<TerrainType>("TERRAIN_GRASS");
        let p0 = civ(&g, 0);
        // A plot with two land neighbours, none of them by a river.
        let dry = |g: &Game, q: PlotIdx| !g.plot_is_water(q) && !g.plot_is_peak(q) && !g.plot_is_river_side(q) && g.map.plots[q].plot_city.is_none();
        let (from, hill, pit) = open_land(&g)
            .into_iter()
            .filter(|&o| dry(&g, o))
            .find_map(|o| {
                let (x, y) = g.map.xy(o);
                let n: Vec<PlotIdx> = plots_within(&g, x, y, 1).into_iter().filter(|&q| q != o && dry(&g, q)).collect();
                (n.len() >= 2).then(|| (o, n[0], n[1]))
            })
            .expect("dry land");
        for q in [hill, pit] {
            g.plot_set_improvement_type(q, None);
            g.plot_set_route_type(q, None, true);
            g.plot_set_feature_type(q, None);
            g.plot_set_plot_type(q, PlotType::PLOT_HILLS, true);
            g.plot_set_terrain_type(q, grass, true);
        }
        make_crater(&mut g, pit, crater);
        // A Horseman (3 moves): a hill's cost is not cut to the unit's moves.
        let rider = unit_at(&mut g, p0, "UNIT_HORSEMAN", from);
        assert_eq!(g.plot_movement_cost(pit, rider, from), g.plot_movement_cost(hill, rider, from));
        assert!(g.plot_movement_cost(pit, rider, from) > d.defines.move_denominator, "hills cost more than open ground");
        assert_eq!(g.plot_defense_modifier(pit, None, false), g.plot_defense_modifier(hill, None, false));
        let ground = |to| g.engage_ground(&crate::engagement::HitCtx::at(to));
        assert_eq!(ground(pit), ground(hill));
        assert!(ground(pit).hills);
        let team = g.players[p0].team;
        assert_eq!(g.plot_see_from_level(pit, team), g.plot_see_from_level(hill, team));
    }

    /// The units of type `name` player `p` has.
    fn has(g: &Game, p: PlayerId, name: &str) -> usize {
        let unit = g.d.t::<UnitType>(name);
        g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == unit && !g.units[u].death_delay).count()
    }

    /// A failed seal strengthens the civilization it brought, and the Kingdom declares war on nobody;
    /// restored, it gains nothing. The Court gains only from a seal someone broke: one that broke by
    /// itself founds it as it is.
    #[test]
    fn a_failed_seal_strengthens_the_civilization_it_brought() {
        for (key, name, troops) in [
            (SCALED_KINGDOM, SCALED_BOOST_TRAIT, &SCALED_BOOST[..]),
            (BROOD, BROOD_BOOST_TRAIT, &BROOD_BOOST[..]),
            (SCORCHED_HOST, WINGS_BOOST_TRAIT, &WINGS_BOOST[..]),
        ] {
            let mut g = game(2);
            let gains = g.d.t::<TraitType>(name);
            let p0 = civ(&g, 0);
            let land = open_land(&g);
            city_at(&mut g, p0, land[0], 3);
            let i = start(&mut g, key, 0, land[land.len() / 2]);
            let saved = g.save();
            let before = seal_civ(&g, i);
            assert_eq!(before.is_none(), key == BROOD, "{key}");
            let counts = |g: &Game| seal_civ(g, i).map(|p| troops.iter().map(|&(u, _)| has(g, p, u)).collect::<Vec<_>>());

            cleanse(&mut g, i);
            assert!(seal_civ(&g, i).is_none_or(|p| !g.players[p].traits[gains]), "{key}");

            let mut timed = Game::load(g.d, &saved).unwrap();
            let start_troops = counts(&timed);
            fail(&mut timed, i, None);
            let mut broken = Game::load(g.d, &saved).unwrap();
            fail(&mut broken, i, Some(p0));
            let np = seal_civ(&broken, i).expect("its civilization");
            assert!(broken.players[np].traits[gains], "{key}");
            assert_eq!(timed.players[seal_civ(&timed, i).unwrap()].traits[gains], key != BROOD, "{key}");
            // (Against the Court founded by a seal that broke by itself; the others, before the seal failed.)
            let base = start_troops.or_else(|| counts(&timed)).unwrap();
            let cities = if key == SCALED_KINGDOM { broken.players[np].cities.len() } else { 1 };
            let want: Vec<usize> = base.iter().zip(troops).map(|(&b, &(_, n))| b + n * cities).collect();
            assert_eq!(counts(&broken), Some(want.clone()), "{key}");
            if key != BROOD {
                assert_eq!(counts(&timed), Some(want), "{key}");
            }
            for g in [&timed, &broken] {
                let t = g.players[seal_civ(g, i).unwrap()].team;
                assert!(civ_players(g).iter().all(|&q| !g.at_war(t, g.players[q].team)), "{key}: no war");
            }
        }
    }

    /// A corrupted seal is a broken one, and its civilization is Corrupted besides: what it makes from
    /// then on is mutated. One that is only broken leaves it as it was.
    #[test]
    fn a_corrupted_seal_corrupts_the_civilization_it_brought() {
        for key in [SCALED_KINGDOM, BROOD, SCORCHED_HOST] {
            for corrupts in [false, true] {
                let mut g = game(2);
                let d = g.d;
                let p0 = civ(&g, 0);
                let land = open_land(&g);
                city_at(&mut g, p0, land[0], 3);
                if corrupts {
                    g.players[p0].last_state_religion = Some(d.t::<ReligionType>(crate::deck::doom::CORRUPTION_RELIGION));
                    let tech = d.t::<TechType>(crate::deck::doom::CORRUPTION_TECH);
                    g.team_set_has_tech(g.players[p0].team, tech, true, Some(p0), false, false);
                }
                let i = start(&mut g, key, 0, land[land.len() / 2]);
                fail(&mut g, i, Some(p0));
                let np = seal_civ(&g, i).unwrap();
                assert_eq!(g.players[np].traits[d.t::<TraitType>(CORRUPTED_TRAIT)], corrupts, "{key}");
                let boost = [SCALED_BOOST_TRAIT, BROOD_BOOST_TRAIT, WINGS_BOOST_TRAIT].iter().filter(|t| g.players[np].traits[d.t::<TraitType>(t)]).count();
                assert!(boost >= 1, "{key}: the strength of a broken seal's too");
                let capital = g.player_get_capital_city(np).unwrap();
                let overlords = d.t::<ReligionType>(crate::deck::doom::CORRUPTION_RELIGION);
                assert!(g.players[np].cities.iter().all(|&c| g.cities[c].has_religion[overlords] == corrupts), "{key}: the religion in its cities");
                // Happier only while it follows them, whatever else the state religion gives.
                // (The Republic's Iconoclast leader has no state religion.)
                let faiths = [None, Some(d.t::<ReligionType>("RELIGION_THE_ORDER")), Some(overlords)];
                let count = std::mem::replace(&mut g.players[np].state_religion_count, 1);
                for faith in faiths.into_iter().filter(|f| f.is_none() || key != SCORCHED_HOST) {
                    g.players[np].last_state_religion = faith;
                    let want = if corrupts && faith == Some(overlords) { 2 } else { 0 };
                    assert_eq!(g.player_faith_happiness(np), want, "{key}");
                    let with = g.city_happy_level(capital);
                    g.players[np].traits[d.t::<TraitType>(CORRUPTED_TRAIT)] = false;
                    assert_eq!(with - g.city_happy_level(capital), want, "{key}");
                    g.players[np].traits[d.t::<TraitType>(CORRUPTED_TRAIT)] = corrupts;
                }
                g.players[np].last_state_religion = None;
                g.players[np].state_religion_count = count;
                let at = g.city_plot(capital);
                let mutated = d.t::<PromotionType>("PROMOTION_MUTATED");
                for name in ["UNIT_WARRIOR", "UNIT_WORKER", "UNIT_PEOPLES_CANNON"] {
                    let made = unit_at(&mut g, np, name, at);
                    assert_eq!(g.units[made].has_promotion[mutated], corrupts, "{key}: {name}");
                }
            }
        }
    }

    /// Who may be offered the seal's civilization: a human in its own place, and no vassal is offered.
    #[test]
    fn a_seals_civilization_is_offered_to_a_human_only_and_never_a_vassal() {
        let mut g = game(3);
        let (p0, p1) = (civ(&g, 0), civ(&g, 1));
        let land = open_land(&g);
        city_at(&mut g, p0, land[0], 3);
        city_at(&mut g, p1, land[land.len() - 1], 3);
        let i = start(&mut g, SCALED_KINGDOM, 0, land[land.len() / 2]);
        let np = seal_civ(&g, i).unwrap();
        assert_eq!(g.doom_offers_control(p0, i), None, "an AI");
        g.setup.players[p0.idx()].human = true;
        g.players[p0].human = true;
        assert_eq!(g.doom_offers_control(p0, i), seal_civ_type(&g, i));
        // Not while it sits in another's place for some turns.
        g.players[p0].temp_player_timer = 3;
        assert!(!g.player_can_take_over(p0, np));
        g.players[p0].temp_player_timer = 0;
        let (t1, nt) = (g.players[p1].team, g.players[np].team);
        g.team_set_vassal(nt, t1, true, false);
        assert_eq!(g.doom_offers_control(p0, i), None, "a vassal");
        // A seal that brings no civilization offers none; the Court is not there yet, and is offered.
        let b = start(&mut g, BLIGHT, 0, land[land.len() / 3]);
        assert_eq!(g.doom_offers_control(p0, b), None);
        let c = g.doom_put(BROOD, 0, land[land.len() / 4]);
        assert!(g.doom_offers_control(p0, c).is_some());
    }

    /// The guards are the Seal Guardians', whom the Infernals and a barbarian ally must fight too, and
    /// join the wild faction of their kind once the seal's event is over.
    #[test]
    fn seal_guards_fight_everyone_and_then_join_their_kind() {
        for (key, unit, home) in [(HELLFIRE, "UNIT_CHAMPION", 2), (BROOD, "UNIT_GIANT_SPIDER", 1), (BLADE_RETURNS, "UNIT_GREATER_WEREWOLF", 0)] {
            let mut g = game(2);
            let at = open_land(&g)[0];
            let i = start(&mut g, key, 0, at);
            let guards = count(&g, at, g.guardian_player(), unit);
            assert!(guards > 0, "{key}");
            let infernals = g.infernals_new_player();
            for p in [infernals, civ(&g, 0)] {
                assert!(g.at_war(g.players[p].team, g.players[g.guardian_player()].team));
            }
            cleanse(&mut g, i);
            assert!(g.players[g.guardian_player()].units.iter().all(|&u| g.units[u].death_delay), "{key}");
            assert_eq!(count(&g, at, g.wild_players()[home], unit), guards, "{key}");
        }
    }

    /// The Avatar of Wrath, the Devils' in the world, guards the final site as a Seal Guardian: the
    /// Infernals, at peace with the Devils, can fight him there. The event he came with still runs.
    #[test]
    fn the_avatar_guards_the_last_seal_with_the_guardians() {
        let mut g = game(2);
        let land = open_land(&g);
        let w = start(&mut g, "DOOM_WRATH", 0, land[0]);
        let avatar = g.doom.slots[w].units[0];
        assert_eq!(g.units[avatar].owner, g.devil_player());
        let i = start(&mut g, "DOOM_APOCALYPSE", 0, land[5]);
        assert!(g.doom.slots[w].running());
        let now = g.doom.slots[w].units[0];
        assert!(g.doom.slots[i].guards.contains(&now));
        assert_eq!((g.units[now].owner, g.unit_plot(now)), (g.guardian_player(), land[5]));
    }

    #[test]
    fn the_hell_gate_turns_the_land_until_it_closes() {
        let mut g = game(2);
        let well = open_land(&g)[0];
        let i = start(&mut g, HELLFIRE, 0, well);
        assert_eq!(count(&g, well, g.guardian_player(), "UNIT_CHAMPION"), 3);
        let demon = g.d.t::<PromotionType>("PROMOTION_DEMON");
        assert!(g.doom.slots[i].guards.iter().all(|&u| g.units[u].has_promotion[demon]));
        for _ in 0..3 {
            hellfire_turn(&mut g, i);
        }
        let hell = named(&g, i);
        assert_eq!(hell.len(), 3);
        assert!(hell.iter().all(|&q| g.map.plots[q].plot_counter >= 100));
        let mut closed = Game::load(g.d, &g.save()).unwrap();
        cleanse(&mut closed, i);
        assert!(hell.iter().all(|&q| closed.map.plots[q].plot_counter == 0));
    }

    #[test]
    fn wraths_death_calms_the_enraged() {
        let mut g = game(2);
        let (p0, p1) = (civ(&g, 0), civ(&g, 1));
        let i = {
            let at = open_land(&g)[0];
            start(&mut g, WRATH, 0, at)
        };
        let enraged = g.d.t::<PromotionType>("PROMOTION_ENRAGED");
        let land = open_land(&g);
        let (a, b) = (unit_at(&mut g, p0, "UNIT_WARRIOR", land[3]), unit_at(&mut g, p1, "UNIT_WARRIOR", land[land.len() / 2]));
        for u in [a, b] {
            g.unit_set_has_promotion(u, enraged, true);
        }
        let mut dead = Game::load(g.d, &g.save()).unwrap();
        let avatar = dead.doom.slots[i].units[0];
        dead.unit_kill(avatar, false, Some(p1));
        assert_eq!(dead.doom.slots[i].state, DoomState::Cleansed);
        assert!(![a, b].iter().any(|&u| dead.units[u].has_promotion[enraged]));
        fail(&mut g, i, Some(p0));
        assert!(!g.units[a].has_promotion[enraged] && g.units[b].has_promotion[enraged]);
        assert!(g.doom_keeps_out(avatar, g.unit_plot(a)) && !g.doom_keeps_out(avatar, g.unit_plot(b)));
    }

    #[test]
    fn the_long_night_takes_a_food_everywhere_and_healing_outside_cities() {
        let mut g = game(2);
        let p0 = civ(&g, 0);
        let land = open_land(&g);
        let field = *land.iter().find(|&&p| g.map.plots[p].yields[YieldType::YIELD_FOOD.idx()] >= 2).expect("a plot with food");
        let site = *land.iter().find(|&&p| dist(&g, p, field) > 3).unwrap();
        let before = g.map.plots[field].yields[YieldType::YIELD_FOOD.idx()];
        city_at(&mut g, p0, site, 3);
        let outside = unit_at(&mut g, p0, "UNIT_WARRIOR", field);
        let inside = unit_at(&mut g, p0, "UNIT_WARRIOR", site);
        g.unit_change_damage(outside, 30, None);
        g.unit_change_damage(inside, 30, None);
        assert!(g.unit_heal_rate(outside, field) > 0);
        let mirror = *open_land(&g).iter().find(|&&q| dist(&g, q, site) > 5 && dist(&g, q, field) > 5).unwrap();
        let i = start(&mut g, LONG_NIGHT, 0, mirror);
        assert_eq!(g.map.plots[field].yields[YieldType::YIELD_FOOD.idx()], before - 1);
        assert_eq!(g.unit_heal_rate(outside, field), 0, "no healing outside cities");
        assert!(g.unit_heal_rate(inside, site) > 0, "a city still heals");
        // The holder of the Mirror is exempt, while it holds it.
        let food = |g: &Game| g.map.plots[site].yields[YieldType::YIELD_FOOD.idx()];
        let dark = food(&g);
        let holder = unit_at(&mut g, p0, "UNIT_WARRIOR", mirror);
        assert!(g.unit_heal_rate(outside, field) > 0 && food(&g) >= dark);
        g.unit_kill(holder, false, None);
        assert_eq!((g.unit_heal_rate(outside, field), food(&g)), (0, dark));
        // Defiled, it stays for everyone else.
        fail(&mut g, i, Some(p0));
        assert!(g.unit_heal_rate(outside, field) > 0 && g.doom_night_strikes(None) && g.doom_night_strikes(Some(civ(&g, 1))));
        assert_eq!(g.map.plots[field].yields[YieldType::YIELD_FOOD.idx()], before - i32::from(g.map.plots[field].owner != Some(p0)));
    }

    /// Every unit stands where it says, and every plot has an area.
    fn consistent(g: &Game) -> Result<(), String> {
        for (u, unit) in g.units.iter() {
            if unit.death_delay || unit.x < 0 {
                continue;
            }
            let p = g.map.plot_xy(unit.x, unit.y).ok_or(format!("{u:?} off the map"))?;
            if !g.map.plots[p].units.contains(&u) {
                return Err(format!("{u:?} is not on its plot"));
            }
        }
        match g.map.plot_ids().find(|&p| g.plot_area(p).is_none()) {
            Some(p) => Err(format!("{p:?} has no area")),
            None => Ok(()),
        }
    }

    /// A world as games make it (the Fractal script: oceans, hills, coasts), with cities founded
    /// by hand, a lair, wolves and ships: every card's events start and end each way, and the world
    /// stays consistent.
    #[test]
    fn every_event_plays_on_a_generated_world() {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 4, "WORLDSIZE_SMALL", 7));
        g.map_script = std::sync::Arc::new(crate::mapscript::FractalMapScript::default());
        g.game_init();
        assert!(g.map.plot_ids().filter(|&p| g.plot_is_water(p)).count() > 200, "a world with seas");
        let civs = civ_players(&g);
        let barbarian = g.barbarian_player();
        // Cities: one on each starting plot, then coastal land plots in turn, spaced out.
        let mut sites: Vec<PlotIdx> = civs.iter().filter_map(|&p| g.player_get_starting_plot(p)).collect();
        for p in g.map.plot_ids() {
            if sites.len() >= 16 {
                break;
            }
            if !g.plot_is_water(p) && !g.plot_is_impassable(p) && g.plot_is_coastal_land(p, -1) && sites.iter().all(|&s| dist(&g, s, p) >= 4) {
                sites.push(p);
            }
        }
        for (i, &s) in sites.iter().enumerate() {
            if g.map.plots[s].plot_city.is_none() {
                city_at(&mut g, civs[i % civs.len()], s, 3 + (i as i32 % 6));
            }
        }
        let cities = g.cities.ids();
        assert!(cities.len() >= 8);
        let land = open_land(&g);
        g.plot_set_improvement_type(land[land.len() / 3], Some(d.t::<ImprovementType>("IMPROVEMENT_BARROW")));
        unit_at(&mut g, barbarian, "UNIT_WOLF", land[land.len() / 2]);
        let coast = d.t::<TerrainType>("TERRAIN_COAST");
        let shore: Vec<PlotIdx> = g.map.plot_ids().filter(|&p| g.map.plots[p].terrain_type == Some(coast) && g.map.plots[p].units.is_empty()).collect();
        for k in 0..4 {
            unit_at(&mut g, civs[k % civs.len()], "UNIT_CARAVEL", shore[k * shore.len() / 4]);
        }
        consistent(&g).unwrap();

        // Every card, begun and ended all three ways at its feature's place.
        let bytes = g.save();
        for c in CARDS {
            for end in 0..3 {
                let mut g = Game::load(d, &bytes).unwrap();
                g.map_script = std::sync::Arc::new(crate::mapscript::FractalMapScript::default());
                g.doom.slots.clear();
                let Some(at) = g.doom_place_site(c) else {
                    assert!(c.site_ok.is_some(), "{}: no place", c.key);
                    continue;
                };
                for k in 0..c.stages.len() {
                    let i = start(&mut g, c.key, k, at);
                    assert!(g.doom.slots[i].running(), "{} {k}", c.key);
                    g.doom_do_turn();
                    consistent(&g).unwrap_or_else(|e| panic!("{}: {e}", c.key));
                    match end {
                        0 => cleanse(&mut g, i),
                        1 => fail(&mut g, i, None),
                        _ => {
                            for u in g.map.plots[at].units.clone() {
                                if g.units.contains(u) {
                                    g.unit_kill(u, false, None);
                                }
                            }
                            if g.doom.slots[i].running() {
                                let u = unit_at(&mut g, civs[0], "UNIT_WARRIOR", at);
                                g.unit_doom_act(u, true).unwrap_or_else(|r| panic!("{}: {r:?}", c.key));
                                g.doom_end(i, DoomState::Failed, Some(civs[0]), Some(u));
                            }
                        }
                    }
                    assert!(g.doom.slots[i].ended());
                    g.doom_do_turn();
                    consistent(&g).unwrap_or_else(|e| panic!("{}: {e}", c.key));
                    assert_eq!(Game::load(d, &g.save()).unwrap().doom, g.doom);
                }
            }
        }
    }

    #[test]
    fn the_orrery_shows_two_cards_and_researches_with_the_counter() {
        let mut g = game(2);
        let d = g.d;
        let (p0, p1) = (civ(&g, 0), civ(&g, 1));
        let orrery = d.t::<BuildingType>("BUILDING_ORRERY_OF_CERIDWEN");
        let site = open_land(&g)[0];
        let city = city_at(&mut g, p0, site, 4);
        for p in [p0, p1] {
            g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
        }
        assert_eq!(g.player_doom_sight(p0), 0);
        g.city_set_num_real_building(city, orrery, 1);
        assert_eq!(g.player_doom_sight(p0), 2);
        let ahead: Vec<usize> = (0..g.doom.slots.len()).filter(|&i| g.doom.slots[i].ordinary()).take(2).collect();
        assert_eq!(ahead.len(), 2);
        for i in 0..g.doom.slots.len() {
            assert_eq!(g.doom_slot_known(p0, i), ahead.contains(&i), "slot {i}");
            assert!(!g.doom_slot_known(p1, i));
        }
        // +2 research per 10 points of the counter, kept current as the counter moves.
        let research = CommerceType::COMMERCE_RESEARCH.idx();
        g.global_counter = 0;
        g.update_global_counter_commerce();
        let base = g.cities[city].building_commerce[research];
        g.change_global_counter(g.global_counter_limit * 35 / 100);
        assert_eq!(g.cities[city].building_commerce[research], base + 2 * (g.get_global_counter() / 10));
        assert!(g.get_global_counter() >= 30);
    }
}
