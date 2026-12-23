//! `ffh stats`: plays one AI game and prints one JSON object with per-civ snapshots at chosen
//! turns plus whole-game events (city captures, razes, wars, eliminations, timings). Used by
//! `crates/ffh-cli/scripts/ai_metrics.py` to compare AI versions over several seeds, and as the
//! dataset for designing the game score (every per-civ quantity a score formula might weigh).
//!
//! Output (one line): `seed civs world turns ... outcome`, `snapshots: {"<turns played>": [civ,
//! ..]}` (one row per ever-alive player, barbarians included with `barb: true`), `world:
//! {"<turns played>": {..}}` (game-wide values at the same snapshots), `eliminated_at: {"<player>":
//! <turns played>}` and `final_turn` (the last snapshot, always taken when the game stops).
//! Field meanings are listed in docs/AI.md ("Tools"). `score_version: 2`: a civ's `score` is score
//! v2, its share of the world in basis points (docs/SCORE.md); FFH2's score is `legacy_score`
//! (output without `score_version` predates v2: there `score` is FFH2's).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Instant;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::utils::is_world_unit_class;
use ffh_data::*;

use crate::run::{self, RunConfig};

#[derive(Default)]
struct Events {
    /// Cities taken by a civ from another civ (a hand-over to a vassal left out).
    captured_civ: i32,
    /// Cities passed to a vassal without a capture (docs/VASSALS.md, sections 4 and 5): a plot
    /// changing owner to a player whose team is the vassal of the old owner's team (a vassal of
    /// one's own cities), or to the puppet the old owner was absorbed by
    /// (`Player::absorbed_by`, a capitulation into a puppet).
    handed_over: i32,
    /// Cities taken by a civ from the barbarians.
    captured_from_barb: i32,
    /// Cities taken by the barbarians.
    captured_by_barb: i32,
    /// Cities that disappeared (razed or destroyed).
    destroyed: i32,
    founded: i32,
    /// Wars of conquest begun (a raid war that became a war counts here).
    wars_declared: i32,
    peace_made: i32,
    /// Raid wars begun and ended (docs/RAIDS.md, section 13): apart from wars.
    raids_declared: i32,
    raids_ended: i32,
}

/// Per-player cumulative city events, compared turn by turn (a city captured and recaptured
/// within one turn is not seen).
#[derive(Default, Clone)]
struct CivEvents {
    /// Cities this player took from another civ (owner changed to us at the end of a turn).
    taken_civ: i32,
    /// Cities this player took from the barbarians.
    taken_barb: i32,
    /// Cities that vanished during a turn with this player's units standing on the ruins
    /// (captured and razed; any former owner, barbarians included).
    razed: i32,
    /// Cities this player lost to another civ (taken, or razed with that civ's units on the plot).
    lost_civ: i32,
    /// Cities this player lost to the barbarians (taken or razed).
    lost_barb: i32,
    /// Cities of this player that vanished with no foreign unit on the plot.
    lost_other: i32,
    /// Cities this player founded.
    founded: i32,
    /// Turns played when the player was found dead (None while alive).
    elim_turn: Option<i32>,
    /// Arcane casters (unit combat Adept: Adepts, Mages, Archmages, their civilization variants)
    /// that appeared at the end of a turn (trained, summoned or gifted), other than by upgrade.
    arcane_made: i32,
    /// Arcane casters gone at the end of a turn, other than by upgrade (killed, disbanded, ...),
    /// while their owner lives.
    arcane_lost: i32,
    /// Arcane casters gone with their owner (eliminated that turn).
    arcane_lost_with_owner: i32,
    /// Of `arcane_lost`, those that had ended the turn before on a plot with no other unit of
    /// ours that defends and outside our cities.
    arcane_lost_alone: i32,
    /// Sum of the levels the lost arcane casters had reached.
    arcane_lost_levels: i32,
    /// Upgrades (an arcane caster gone and a new one of ours on its plot with at least its
    /// experience).
    arcane_upgraded: i32,
    /// Arcane casters alive at the end of each turn, summed over turns (caster-turns), and the
    /// same for those with Channeling II (Mages) and Channeling III (Archmages).
    arcane_turns: i32,
    /// Caster-turns of those without Channeling II at level 4 or more, not heroes (Adepts with
    /// a Mage's level, waiting for the tech or the gold of the upgrade).
    arcane_ready_turns: i32,
    arcane_mage_turns: i32,
    arcane_archmage_turns: i32,
    /// Military units (that fight, no summons) gone at the end of a turn while their owner lives:
    /// killed, disbanded or upgraded.
    mil_gone: i32,
}

/// An arcane caster at the end of a turn: owner, type, plot, experience, level, and whether another
/// unit of ours that defends stands with it (or it is in our city).
#[derive(Clone, Copy)]
struct Arcane {
    owner: PlayerId,
    unit_type: UnitType,
    plot: PlotIdx,
    xp: i32,
    level: i32,
    guarded: bool,
}

/// The military units (that fight, no summons, no city guards) of the civilizations, with their
/// owners.
fn mil_units(g: &Game) -> BTreeMap<UnitId, PlayerId> {
    let mut out = BTreeMap::new();
    for p in g.player_ids() {
        if g.player_is_barbarian(p) {
            continue;
        }
        for &u in &g.players[p].units {
            let unit = &g.units[u];
            // (A city's guards are no military units: they are never trained and never leave.)
            if g.d.units[unit.unit_type].attack_rating() > 0 && !g.d.units[unit.unit_type].found && unit.duration == 0 && unit.summoner.is_none() && !g.unit_is_city_guard(u) {
                out.insert(u, p);
            }
        }
    }
    out
}

/// The arcane casters (unit combat Adept) of the civilizations (barbarians left out).
fn arcane_units(g: &Game) -> BTreeMap<UnitId, Arcane> {
    let d = g.d;
    let mut out = BTreeMap::new();
    let Some(adept) = d.ty::<UnitCombatType>("UNITCOMBAT_ADEPT") else { return out };
    let arcane = |u: UnitId| d.units[g.units[u].unit_type].unit_combat_type == Some(adept);
    for p in g.player_ids() {
        if g.player_is_barbarian(p) || !g.players[p].alive {
            continue;
        }
        for &u in &g.players[p].units {
            if !g.units.contains(u) || !arcane(u) || g.units[u].duration > 0 {
                continue;
            }
            let plot = g.unit_plot(u);
            let in_city = g.map.plots[plot].plot_city.is_some_and(|c| g.cities[c].owner == p);
            let escort = g.map.plots[plot].units.iter().any(|&o| {
                o != u && g.units[o].owner == p && !arcane(o) && g.units[o].duration == 0 && {
                    let info = &d.units[g.units[o].unit_type];
                    info.fights()
                }
            });
            out.insert(u, Arcane { owner: p, unit_type: g.units[u].unit_type, plot, xp: g.units[u].experience, level: g.units[u].level, guarded: in_city || escort });
        }
    }
    out
}

/// Each city's owner, by its plot.
pub(crate) fn city_owners(g: &Game) -> BTreeMap<PlotIdx, PlayerId> {
    let mut m = BTreeMap::new();
    for p in g.player_ids() {
        for &c in &g.players[p].cities {
            m.insert(g.city_plot(c), p);
        }
    }
    m
}

/// What became of a city between two looks at the owners (`city_owners`, compared turn by turn:
/// a city captured and recaptured within one turn is not seen). Shared by `ffh stats` and
/// `ffh resume --summary` (`branch.rs`), so both count the same events.
pub(crate) enum CityChange {
    /// The city is gone; `razer`: the owner of a foreign unit standing on the ruins.
    Razed { old: PlayerId, razer: Option<PlayerId> },
    /// A new owner by capture (the barbarians' included).
    Captured { old: PlayerId, new: PlayerId },
    /// A hand-over to a vassal, not a capture: a vassal of one's own cities, or a capitulation
    /// into a puppet (docs/VASSALS.md, 5.4).
    HandedOver,
}

/// The cities of `before` that are gone or have a new owner in `now` (both `city_owners`), by plot.
pub(crate) fn city_changes(g: &Game, before: &BTreeMap<PlotIdx, PlayerId>, now: &BTreeMap<PlotIdx, PlayerId>) -> Vec<CityChange> {
    let barb = g.barbarian_player();
    let mut out = Vec::new();
    for (&plot, &old) in before {
        match now.get(&plot) {
            None => {
                let razer = g.map.plots[plot].units.iter().map(|&u| g.units[u].owner).find(|&o| o != old);
                out.push(CityChange::Razed { old, razer });
            }
            Some(&new) if new != old => {
                let vassal = new != barb
                    && old != barb
                    && (g.teams[g.players[new].team].vassal[g.players[old].team] || g.players[old].absorbed_by == Some(new));
                out.push(if vassal { CityChange::HandedOver } else { CityChange::Captured { old, new } });
            }
            _ => {}
        }
    }
    out
}

/// Pairs of alive civilization teams, and those with open borders (docs/TRADE.md, section 10).
fn civ_team_pairs(g: &Game) -> (i64, i64) {
    let teams: Vec<TeamId> = g.team_ids().filter(|&t| g.team_is_alive(t) && !g.team_is_barbarian(t)).collect();
    let (mut n, mut open) = (0, 0);
    for (i, &a) in teams.iter().enumerate() {
        for &b in &teams[i + 1..] {
            n += 1;
            open += i64::from(g.team_is_open_borders(a, b));
        }
    }
    (n, open)
}

fn civ_war_pairs(g: &Game) -> Vec<(TeamId, TeamId)> {
    civ_pairs_of(g, ffh_core::raid_war::WarKind::War)
}

/// The pairs of alive civilization teams at war of kind `kind` (a war of conquest or a raid war).
/// A crusade's or allied loan's Host is no civilization (docs/CRUSADE.md): it is born at war with
/// its target and dissolved at its term, declaring nothing, so its team is left out.
fn civ_pairs_of(g: &Game, kind: ffh_core::raid_war::WarKind) -> Vec<(TeamId, TeamId)> {
    let barb = g.barbarian_team();
    let host: Vec<TeamId> = g.player_ids().into_iter().filter(|&p| g.player_is_host_slot(p)).map(|p| g.players[p].team).collect();
    let civ = |t: TeamId| t != barb && g.teams[t].alive_count > 0 && !host.contains(&t);
    let mut out = Vec::new();
    for a in g.teams.keys() {
        for b in g.teams.keys() {
            if a < b && civ(a) && civ(b) && g.team_war_kind(a, b) == kind {
                out.push((a, b));
            }
        }
    }
    out
}

/// Minimal JSON object writer (std only).
struct Obj(String);

impl Obj {
    fn new() -> Obj {
        Obj(String::from("{"))
    }
    fn key(&mut self, k: &str) {
        if self.0.len() > 1 {
            self.0.push(',');
        }
        let _ = write!(self.0, "\"{k}\":");
    }
    fn int(&mut self, k: &str, v: impl Into<i64>) -> &mut Obj {
        self.key(k);
        let _ = write!(self.0, "{}", v.into());
        self
    }
    fn num(&mut self, k: &str, v: f64) -> &mut Obj {
        self.key(k);
        let _ = write!(self.0, "{:.1}", v);
        self
    }
    fn boolean(&mut self, k: &str, v: bool) -> &mut Obj {
        self.key(k);
        let _ = write!(self.0, "{v}");
        self
    }
    fn str(&mut self, k: &str, v: &str) -> &mut Obj {
        self.key(k);
        let _ = write!(self.0, "\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
        self
    }
    fn opt_int(&mut self, k: &str, v: Option<i32>) -> &mut Obj {
        match v {
            Some(v) => self.int(k, v),
            None => self.raw(k, "null"),
        }
    }
    fn raw(&mut self, k: &str, json: &str) -> &mut Obj {
        self.key(k);
        self.0.push_str(json);
        self
    }
    fn done(&mut self) -> String {
        self.0.push('}');
        std::mem::take(&mut self.0)
    }
}

/// Combat power of one unit: max(attack, defence) base strength (with damage-type strength) x
/// (100 + promotion combat percent) / 100 x current hit-point fraction.
fn unit_power(g: &Game, u: UnitId) -> f64 {
    let base = g.unit_rating(u) as f64 / 10.0;
    let pct = (100 + g.units[u].extra_combat_percent).max(0) as f64 / 100.0;
    let hp = g.unit_curr_hit_points(u).max(0) as f64 / g.unit_max_hit_points(u).max(1) as f64;
    base * pct * hp
}

fn short<'a>(name: &'a str, prefix: &str) -> &'a str {
    name.strip_prefix(prefix).unwrap_or(name)
}

fn snapshot(g: &Game, civ_events: &BTreeMap<PlayerId, CivEvents>, detail: bool) -> String {
    let d = g.d;
    let hero = d.ty::<PromotionType>("PROMOTION_HERO");
    let people = d.ty::<SpecialUnitType>("SPECIALUNIT_PEOPLE");
    let adept = d.ty::<UnitCombatType>("UNITCOMBAT_ADEPT");
    let disciple = d.ty::<UnitCombatType>("UNITCOMBAT_DISCIPLE");
    let channeling2 = d.ty::<PromotionType>("PROMOTION_CHANNELING2");
    let channeling3 = d.ty::<PromotionType>("PROMOTION_CHANNELING3");
    let legendary = d.ty::<CultureLevelType>("CULTURELEVEL_LEGENDARY");
    let barb_team = g.barbarian_team();
    // Score v2 (share of the world, basis points) and its three shares (parts per million).
    let scores = g.world_scores();
    let shares = g.world_score_shares();
    let mut parts = Vec::new();
    for p in g.player_ids() {
        let pl = &g.players[p];
        if !pl.ever_alive {
            continue;
        }
        let barbarian = g.player_is_barbarian(p);
        let civ = g.player_get_civilization_type(p).map_or("?".to_string(), |c| d.civilizations[c].base.type_.trim_start_matches("CIVILIZATION_").to_string());
        let leader = g.player_get_leader_type(p).map_or("?".to_string(), |l| short(&d.leader_heads[l].base.type_, "LEADER_").to_string());
        let team = pl.team;
        let known: Vec<TechType> = d.techs.keys().filter(|&t| g.teams[team].has_tech[t]).collect();
        let techs = known.len();
        let tech_cost: i64 = known.iter().map(|&t| g.team_get_research_cost(team, t) as i64).sum();
        let tech_progress: i64 = d.techs.keys().filter(|&t| !g.teams[team].has_tech[t]).map(|t| g.teams[team].research_progress[t] as i64).sum();
        // The late techs known: those whose base research cost is over 3000 (the tree's last
        // tier), by short name.
        let late: Vec<&str> = known.iter().filter(|&&t| d.techs[t].research_cost > 3000 && !d.techs[t].repeat).map(|&t| short(&d.techs[t].base.type_, "TECH_")).collect();
        let inspired: Vec<&str> = pl.inspired.iter().map(|&t| short(&d.techs[t].base.type_, "TECH_")).collect();

        // Units.
        let mut mil = 0;
        let mut workers = 0;
        let mut settlers = 0;
        let mut animals = 0;
        let mut heroes = 0;
        let mut world_units = 0;
        let mut gp_units = 0;
        let mut summons = 0;
        let mut casters = 0;
        let (mut arcane_now, mut arcane_mages, mut arcane_archmages, mut arcane_levels) = (0, 0, 0, 0);
        let mut promo_ready = 0;
        let mut levels = 0i64;
        let mut xp = 0i64;
        let mut mil_str = 0.0;
        let mut mil_best: f64 = 0.0;
        let mut naval_str = 0.0;
        let mut ucombat: BTreeMap<&str, i32> = BTreeMap::new();
        // The starting units (created on turn 0, that fight; docs/START.md): in the capital, in
        // another city, in the field; the capital's garrison of soldiers (city-defense AI or
        // defensive only, as ffh-ai counts it, its guards left out) and its guards; the living
        // city guards (docs/SIEGES.md).
        let capital = pl.capital_city.filter(|&c| g.cities.contains(c)).map(|c| g.city_plot(c));
        let (mut start_cap, mut start_city, mut start_field, mut cap_garrison, mut cap_guards) = (0, 0, 0, 0, 0);
        let guards = g.player_num_city_guards(p);
        for &u in &pl.units {
            let unit = &g.units[u];
            let info = &d.units[unit.unit_type];
            let Some(plot) = g.unit_plot_opt(u) else { continue };
            if !info.fights() || info.found {
                continue;
            }
            if g.unit_is_city_guard(u) {
                cap_guards += i32::from(Some(plot) == capital);
                continue;
            }
            if Some(plot) == capital && (matches!(unit.ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER) | Some(UnitAIType::UNITAI_CITY_SPECIAL)) || info.only_defensive) {
                cap_garrison += 1;
            }
            if unit.game_turn_created == 0 && unit.duration == 0 {
                if Some(plot) == capital {
                    start_cap += 1;
                } else if g.map.plots[plot].plot_city.is_some_and(|c| g.cities[c].owner == p) {
                    start_city += 1;
                } else {
                    start_field += 1;
                }
            }
        }
        for &u in &pl.units {
            let unit = &g.units[u];
            let info = &d.units[unit.unit_type];
            if info.animal {
                animals += 1;
            }
            if info.found {
                settlers += 1;
            } else if info.builds.iter().any(|&b| b) && info.attack_rating() == 0 {
                workers += 1;
            } else if info.attack_rating() > 0 && !g.unit_is_city_guard(u) {
                mil += 1;
            }
            if hero.is_some_and(|h| unit.has_promotion[h]) {
                heroes += 1;
            }
            if info.unit_class_type.is_some_and(|c| is_world_unit_class(d, c)) {
                world_units += 1;
            }
            if people.is_some() && info.special_unit_type == people {
                gp_units += 1;
            }
            if unit.summoner.is_some() || unit.duration > 0 {
                summons += 1;
            }
            let uc = info.unit_combat_type;
            if uc.is_some() && (uc == adept || uc == disciple) {
                casters += 1;
            }
            if unit.promotion_ready {
                promo_ready += 1;
            }
            if uc.is_some() && uc == adept && unit.duration == 0 {
                arcane_now += 1;
                arcane_levels += unit.level;
                if channeling3.is_some_and(|c| unit.has_promotion[c]) {
                    arcane_archmages += 1;
                } else if channeling2.is_some_and(|c| unit.has_promotion[c]) {
                    arcane_mages += 1;
                }
            }
            *ucombat.entry(uc.map_or("NONE", |c| short(&d.unit_combats[c].base.type_, "UNITCOMBAT_"))).or_insert(0) += 1;
            if g.unit_can_fight(u) && !g.unit_is_city_guard(u) {
                let power = unit_power(g, u);
                levels += unit.level as i64;
                xp += unit.experience as i64;
                if g.unit_get_domain_type(u) == DomainType::DOMAIN_SEA {
                    naval_str += power;
                } else {
                    mil_str += power;
                    mil_best = mil_best.max(power);
                }
            }
        }
        let ucombat_json = {
            let mut o = Obj::new();
            for (k, v) in &ucombat {
                o.int(k, *v);
            }
            o.done()
        };

        // Cities.
        let mut improvements = 0;
        let mut food = 0;
        let mut food_surplus = 0;
        let mut yield_commerce = 0;
        let mut wonders = 0;
        let mut team_wonders = 0;
        let mut nat_wonders = 0;
        let mut buildings = 0;
        let mut gp_settled = 0;
        let mut happy_margin = 0;
        let mut min_happy_margin: Option<i32> = None;
        let mut unhappy_cities = 0;
        let mut angry_pop = 0;
        let mut disorder_cities = 0;
        let mut health_margin = 0;
        let mut min_health_margin: Option<i32> = None;
        let mut unhealthy_cities = 0;
        let mut holy_cities = 0;
        let mut legendary_cities = 0;
        let mut max_culture_level = -1;
        for &c in &pl.cities {
            for i in 0..ffh_core::defs::NUM_CITY_PLOTS {
                if let Some(q) = g.city_index_plot(c, i) {
                    let plot = &g.map.plots[q];
                    if plot.working_city == Some(c) && plot.improvement_type.is_some() && plot.owner == Some(p) {
                        improvements += 1;
                    }
                }
            }
            let city = &g.cities[c];
            food += g.city_yield_rate(c, YieldType::YIELD_FOOD);
            food_surplus += g.city_food_difference(c, true);
            yield_commerce += g.city_yield_rate(c, YieldType::YIELD_COMMERCE);
            wonders += city.num_world_wonders;
            team_wonders += city.num_team_wonders;
            nat_wonders += city.num_national_wonders;
            buildings += city.num_buildings;
            gp_settled += city.num_great_people;
            let happy = g.city_happy_level(c) - g.city_unhappy_level(c, 0);
            happy_margin += happy;
            min_happy_margin = Some(min_happy_margin.map_or(happy, |m| m.min(happy)));
            unhappy_cities += (happy < 0) as i32;
            angry_pop += g.city_angry_population(c, 0);
            disorder_cities += g.city_is_disorder(c) as i32;
            let health = g.city_good_health(c) - g.city_bad_health(c, false, 0);
            health_margin += health;
            min_health_margin = Some(min_health_margin.map_or(health, |m| m.min(health)));
            unhealthy_cities += (health < 0) as i32;
            holy_cities += d.religions.keys().any(|r| g.city_is_holy_city(c, r)) as i32;
            legendary_cities += (city.culture_level.is_some() && legendary.is_some() && city.culture_level >= legendary) as i32;
            max_culture_level = max_culture_level.max(opt_to_i32(city.culture_level));
        }
        let projects: i32 = d.projects.keys().map(|j| g.teams[team].project_count[j]).sum();
        let prod: i32 = pl.cities.iter().map(|&c| g.city_yield_rate(c, YieldType::YIELD_PRODUCTION)).sum();

        let research = g.player_calculate_research_rate(p, None);
        // Geography: the capital's landmass, civs sharing it, our cities elsewhere, ships.
        let home = pl.capital_city.filter(|&c| g.cities.contains(c)).and_then(|c| g.map.plots[g.city_plot(c)].area);
        let area_tiles = home.map_or(0, |a| g.map.areas[a].num_tiles);
        let area_civs = g
            .player_ids()
            .into_iter()
            .filter(|&o| o != p && g.players[o].alive && !g.player_is_barbarian(o))
            .filter(|&o| home.is_some() && g.players[o].cities.iter().any(|&c| g.map.plots[g.city_plot(c)].area == home))
            .count();
        let overseas = pl.cities.iter().filter(|&&c| g.map.plots[g.city_plot(c)].area != home).count();
        let ships = pl.units.iter().filter(|&&u| g.unit_get_domain_type(u) == DomainType::DOMAIN_SEA).count();
        let pct = pl.commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()];
        let maint = if barbarian { 0 } else { g.player_get_total_maintenance(p) };
        let ucost = if barbarian { 0 } else { g.player_calculate_unit_cost(p) + g.player_calculate_unit_supply(p) };
        let civ_upkeep = if barbarian { 0 } else { g.player_get_civic_upkeep(p, None, false) };
        let gold_commerce = g.player_get_commerce_rate(p, CommerceType::COMMERCE_GOLD);
        let research_commerce = g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH);
        let commerce = gold_commerce + research_commerce;
        let (gold_rate, commerce_total) = if barbarian { (0, 0) } else { (g.player_calculate_gold_rate(p), g.player_calculate_total_commerce(p)) };

        // Diplomacy.
        let mut wars = 0;
        let mut raid_wars = 0;
        let mut met = 0;
        for o in g.teams.keys() {
            if o == team || o == barb_team || g.teams[o].alive_count == 0 {
                continue;
            }
            met += g.teams[team].has_met[o] as i32;
            // (A raid war is counted apart: `raid_wars`.)
            wars += g.team_at_full_war(team, o) as i32;
            raid_wars += g.team_in_raid_war(team, o) as i32;
        }
        let ev = civ_events.get(&p).cloned().unwrap_or_default();
        // The soldiers' upkeep curve and the commissions (docs/MUSTER.md, sections 4 and 5).
        let tally = g.player_soldier_tally(p);

        let mut o = Obj::new();
        o.int("p", p.0)
            .str("civ", &civ)
            .str("ctrl", g.controller(p).name())
            .boolean("barb", barbarian)
            .boolean("alive", pl.alive)
            .int("cities", pl.cities.len() as i64)
            .int("pop", pl.total_population)
            .int("techs", techs as i64)
            .int("units", pl.units.len() as i64)
            .int("mil", mil)
            .int("soldiers", tally.soldiers)
            .int("soldiers_counted", tally.counted)
            .int("commissions", g.player_commissions(p))
            .int("workers", workers)
            .int("settlers", settlers)
            .int("animals", animals)
            .int("impr", improvements)
            // Under a governed civic (City States, Aristocracy: docs/GOVERNORS.md).
            .boolean("governed", g.player_civics_govern(p))
            .int("research", research)
            .int("prod", prod)
            .int("gold", pl.gold)
            .int("score", if barbarian { 0 } else { scores[p.idx()] })
            .int("pct", pct)
            .int("maint", maint)
            .int("area_tiles", area_tiles)
            .int("area_civs", area_civs as i64)
            .int("overseas", overseas as i64)
            .int("ships", ships as i64)
            .int("ucost", ucost)
            .int("civ_upkeep", civ_upkeep)
            .int("commerce", commerce)
            // Identity.
            .int("team", team.0)
            .str("leader", &leader)
            .str("alignment", &pl.alignment.map_or("-".to_string(), |a| short(&d.alignments[a].base.type_, "ALIGNMENT_").to_string()))
            .str("religion", &g.player_get_state_religion(p).map_or("-".to_string(), |r| short(&d.religions[r].base.type_, "RELIGION_").to_string()))
            .opt_int("elim_turn", ev.elim_turn)
            // Land and people.
            .int("land", pl.total_land)
            .int("land_scored", pl.total_land_scored)
            // Score v2 (`score`, basis points of the world): its people, land and knowledge
            // shares in parts per million. The legacy (FFH2) score and its raw components.
            .int("score_pop_share", if barbarian { 0 } else { shares[p.idx()][0] })
            .int("score_land_share", if barbarian { 0 } else { shares[p.idx()][1] })
            .int("score_know_share", if barbarian { 0 } else { shares[p.idx()][2] })
            .int("legacy_score", if barbarian { 0 } else { g.player_legacy_score(p) })
            .int("score_pop_raw", if barbarian { 0 } else { g.player_get_pop_score(p, true) })
            .int("score_land_raw", if barbarian { 0 } else { g.player_get_land_score(p, true) })
            .int("score_tech_raw", pl.tech_score)
            .int("score_wonders_raw", pl.wonders_score)
            .int("power", pl.power)
            .int("assets", pl.assets)
            // Technology.
            .int("tech_cost", tech_cost)
            .int("tech_progress", tech_progress)
            .int("late_techs", late.len() as i64)
            .str("late", &late.join("+"))
            // The Inspired techs of the current window (docs/PORTING.md, "Inspiration").
            .str("inspired", &inspired.join("+"))
            .int("research_commerce", research_commerce)
            // Economy.
            .int("food", food)
            .int("food_surplus", food_surplus)
            .int("yield_commerce", yield_commerce)
            // Trade routes (docs/TRADE.md): the cities' trade yield, the routes by kind.
            .int("trade_yield", pl.cities.iter().map(|&c| g.cities[c].trade_yield[YieldType::YIELD_COMMERCE.idx()]).sum::<i32>() as i64)
            .int("routes_domestic", g.player_routes(p).into_iter().filter(|&r| g.cities.contains(g.routes[r].destination) && g.cities[g.routes[r].destination].owner == p).count() as i64)
            .int("routes_foreign", g.player_routes(p).into_iter().filter(|&r| !(g.cities.contains(g.routes[r].destination) && g.cities[g.routes[r].destination].owner == p)).count() as i64)
            .int("routes_open", g.player_routes(p).into_iter().filter(|&r| g.routes[r].is_open()).count() as i64)
            .int("route_limit", (g.player_route_limit(p) + g.player_coastal_route_extra(p)) as i64)
            .int("caravans_idle", pl.units.iter().filter(|&&u| g.unit_is_caravan(u) && !g.unit_in_route(u)).count() as i64)
            .int("caravans_route", pl.units.iter().filter(|&&u| g.unit_in_route(u)).count() as i64)
            .int("commerce_total", commerce_total)
            .int("gold_commerce", gold_commerce)
            .int("gold_rate", gold_rate)
            .int("culture", g.player_count_total_culture(p))
            .int("culture_rate", g.player_get_commerce_rate(p, CommerceType::COMMERCE_CULTURE))
            .int("max_culture_level", max_culture_level)
            .int("legendary_cities", legendary_cities)
            .int("espionage_rate", g.player_get_commerce_rate(p, CommerceType::COMMERCE_ESPIONAGE))
            .int("golden_age_turns", pl.golden_age_turns)
            .int("anarchy_turns", pl.anarchy_turns)
            // Buildings and great people.
            .int("wonders", wonders)
            .int("team_wonders", team_wonders)
            .int("nat_wonders", nat_wonders)
            .int("buildings", buildings)
            .int("projects", projects)
            .int("holy_cities", holy_cities)
            .int("gp_created", pl.great_people_created)
            .int("gg_created", pl.great_generals_created)
            .int("gp_units", gp_units)
            .int("gp_settled", gp_settled)
            // Military.
            .num("mil_str", mil_str)
            .num("mil_best", mil_best)
            .num("naval_str", naval_str)
            .int("heroes", heroes)
            .int("world_units", world_units)
            .int("summons", summons)
            .int("casters", casters)
            .int("levels", levels)
            .int("xp", xp)
            .raw("ucombat", &ucombat_json)
            // Happiness and health.
            .int("happy_margin", happy_margin)
            .opt_int("min_happy_margin", min_happy_margin)
            .int("unhappy_cities", unhappy_cities)
            .int("angry_pop", angry_pop)
            .int("disorder_cities", disorder_cities)
            .int("health_margin", health_margin)
            .opt_int("min_health_margin", min_health_margin)
            .int("unhealthy_cities", unhealthy_cities)
            // Diplomacy and conquest.
            .int("met", met)
            .int("wars", wars)
            .int("raid_wars", raid_wars)
            .boolean("vassal", !barbarian && g.team_is_a_vassal(team))
            // Its master team (-1: none).
            .int("master", if barbarian { -1 } else { g.team_ids().find(|&m| m != team && g.teams[team].vassal[m]).map_or(-1, |m| m.idx() as i64) })
            .int("taken_civ", ev.taken_civ)
            .int("taken_barb", ev.taken_barb)
            .int("razed", ev.razed)
            .int("lost_civ", ev.lost_civ)
            .int("lost_barb", ev.lost_barb)
            .int("lost_other", ev.lost_other)
            .int("founded", ev.founded)
            .int("cities_lost_rule", pl.cities_lost)
            // Arcane casters (unit combat Adept): alive now, Mages (Channeling II) and Archmages
            // (Channeling III) among them, their levels; cumulative events (see `CivEvents`).
            // Units with a promotion they have not taken.
            .int("promo_ready", promo_ready)
            .int("cap_garrison", cap_garrison)
            .int("cap_guards", cap_guards)
            .int("guards", guards as i64)
            .int("start_cap", start_cap)
            .int("start_city", start_city)
            .int("start_field", start_field)
            .int("mil_gone", ev.mil_gone)
            .int("arcane", arcane_now)
            .int("arcane_mages", arcane_mages)
            .int("arcane_archmages", arcane_archmages)
            .int("arcane_levels", arcane_levels)
            .int("arcane_made", ev.arcane_made)
            .int("arcane_lost", ev.arcane_lost)
            .int("arcane_lost_alone", ev.arcane_lost_alone)
            .int("arcane_lost_with_owner", ev.arcane_lost_with_owner)
            .int("arcane_lost_levels", ev.arcane_lost_levels)
            .int("arcane_upgraded", ev.arcane_upgraded)
            .int("arcane_turns", ev.arcane_turns)
            .int("arcane_ready_turns", ev.arcane_ready_turns)
            .int("arcane_mage_turns", ev.arcane_mage_turns)
            .int("arcane_archmage_turns", ev.arcane_archmage_turns)
            .int("players_killed", pl.players_killed)
            // The world spell (cast at least once; once per charge of the world ritual,
            // docs/CARDS.md), its casts and the ritual's completions.
            .boolean("world_spell", pl.world_spell_casts > 0)
            .int("world_spell_casts", pl.world_spell_casts)
            .int("world_rituals", pl.world_ritual_completions);
        if detail {
            // Per type: units owned, cities with the building, the team's projects.
            let mut units: BTreeMap<&str, i32> = BTreeMap::new();
            for &u in &pl.units {
                *units.entry(short(&d.units[g.units[u].unit_type].base.type_, "UNIT_")).or_default() += 1;
            }
            let mut buildings: BTreeMap<&str, i32> = BTreeMap::new();
            for &c in &pl.cities {
                for b in d.buildings.keys() {
                    if g.city_num_building(c, b) > 0 {
                        *buildings.entry(short(&d.buildings[b].base.type_, "BUILDING_")).or_default() += 1;
                    }
                }
            }
            let projects: BTreeMap<&str, i32> =
                d.projects.keys().filter(|&j| g.teams[team].project_count[j] > 0).map(|j| (short(&d.projects[j].base.type_, "PROJECT_"), g.teams[team].project_count[j])).collect();
            let map_json = |m: &BTreeMap<&str, i32>| format!("{{{}}}", m.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect::<Vec<_>>().join(","));
            o.raw("unit_types", &map_json(&units)).raw("building_types", &map_json(&buildings)).raw("project_types", &map_json(&projects));
        }
        // Victory progress (ffh-ai's victory planner; reads the game only).
        if !barbarian && pl.alive {
            use ffh_ai::victory;
            let vs = victory::statics(d);
            let towers: i32 = vs.tower_classes.iter().filter(|&&bc| g.teams[team].building_class_count[bc] > 0).count() as i32;
            let plan = victory::plan(g, p);
            // The best city's culture as a share of the culture lifeboat's floor (per mille).
            let culture = pl.cities.iter().map(|&c| g.cities[c].culture[p] as i64 / 100).max().unwrap_or(0);
            let floor = vs.lifeboat_level.map_or(1, |l| g.culture_threshold(l).max(1) as i64);
            // The lifeboat sites in this player's cities: a wonder's (before and after 100), and
            // from 100 on the most cultured city and Carcosa.
            let lifeboats: Vec<String> = g
                .armageddon
                .lifeboats
                .iter()
                .filter(|l| !l.razed && g.map.plots[l.plot].plot_city.is_some_and(|c| g.cities.contains(c) && g.cities[c].owner == p))
                .map(|l| match l.building {
                    Some(b) => short(&d.buildings[b].base.type_, "BUILDING_").to_string(),
                    None => format!("{:?}", l.kind),
                })
                .collect();
            let bid = victory::culture_bid(g, p);
            o.int("towers", towers)
                .opt_int("tower_eta", victory::tower_eta(g, p))
                .opt_int("altar_eta", victory::altar_eta(g, p))
                .int("culture_floor_pm", culture * 1000 / floor)
                .opt_int("culture_bid_slider", bid.map(|b| b.slider))
                .str("lifeboats", &lifeboats.join(","))
                .opt_int("domination_eta", victory::domination_eta(g, p))
                .opt_int("conquest_eta", victory::conquest_eta(g, p))
                .int("altar_stage", victory::altar_stage(g, team).map_or(-1, |s| s as i64))
                .int("mana_raw", victory::raw_mana_plots(g, p).len() as i64)
                .int("mana_types", ffh_core::mana::mana_nodes(g.d).iter().filter(|&&(bn, _)| g.player_has_bonus(p, bn)).count() as i64)
                .int("culture_pct", pl.commerce_percent[CommerceType::COMMERCE_CULTURE.idx()])
                .str("goal", &plan.ours.map_or("-".to_string(), |r| format!("{:?}", r.goal)))
                .opt_int("goal_eta", plan.ours.map(|r| r.eta))
                .opt_int("rival", plan.rival.map(|(q, _)| q.0 as i32));
        }
        parts.push(o.done());
    }
    format!("[{}]", parts.join(","))
}

/// Game-wide values at a snapshot: the score maxima the FFH2 score divides by, the Armageddon
/// counter, religions founded, map size.
fn world_snapshot(g: &Game) -> String {
    let alive_civs = g.player_ids().into_iter().filter(|&p| g.players[p].alive && !g.player_is_barbarian(p)).count();
    let mut o = Obj::new();
    o.int("game_turn", g.game_turn())
        .int("alive_civs", alive_civs as i64)
        .int("war_pairs", civ_war_pairs(g).len() as i64)
        .int("team_pairs", civ_team_pairs(g).0)
        .int("open_border_pairs", civ_team_pairs(g).1)
        .int("armageddon", g.get_global_counter())
        // Great Prophets born in the world so far (the Altar's first two stages take one each).
        .int("prophets", g.d.ty::<UnitClassType>("UNITCLASS_PROPHET").map_or(0, |uc| g.unit_class_created_count[uc]))
        .int("religions", g.religion_game_turn_founded.iter().filter(|&&t| t != -1).count() as i64)
        .int("land_plots", g.map.land_plots)
        .int("estimate_end_turn", g.estimate_end_turn)
        .int("max_population", g.max_population)
        .int("max_land", g.max_land)
        .int("max_tech", g.max_tech)
        .int("max_wonders", g.max_wonders)
        .int("init_population", g.init_population)
        .int("init_land", g.init_land)
        .int("init_tech", g.init_tech)
        .int("init_wonders", g.init_wonders);
    o.done()
}

pub fn cmd_stats(cfg: &RunConfig, at: &[i32]) {
    let t = Instant::now();
    let (mut g, _timed) = run::new_game(cfg);
    let setup_ms = t.elapsed().as_secs_f64() * 1000.0;
    let mut ev = Events::default();
    let mut civ_ev: BTreeMap<PlayerId, CivEvents> = BTreeMap::new();
    let mut owners = city_owners(&g);
    let mut wars = civ_war_pairs(&g);
    let mut raids = civ_pairs_of(&g, ffh_core::raid_war::WarKind::Raid);
    let mut arcane = arcane_units(&g);
    let mut mil = mil_units(&g);
    let channeling2 = g.d.ty::<PromotionType>("PROMOTION_CHANNELING2");
    let channeling3 = g.d.ty::<PromotionType>("PROMOTION_CHANNELING3");
    let hero = g.d.ty::<PromotionType>("PROMOTION_HERO");
    let mut snaps: Vec<(i32, String, String)> = Vec::new();
    let barb = g.barbarian_player();
    let t = Instant::now();
    let start_turn = g.start_turn;
    let played = run::play(&mut g, cfg, |g, stat| {
        // `stat.turn` is the turn just completed; snapshots are labelled with the number of
        // turns played (turn 99 completed in a game started at turn 0 -> "100").
        let played = stat.turn + 1 - start_turn;
        let now = city_owners(g);
        for change in city_changes(g, &owners, &now) {
            match change {
                CityChange::Razed { old, razer } => {
                    ev.destroyed += 1;
                    // Razed: credit the owner of a foreign unit standing on the ruins.
                    match razer {
                        Some(r) => {
                            civ_ev.entry(r).or_default().razed += 1;
                            let e = civ_ev.entry(old).or_default();
                            if r == barb {
                                e.lost_barb += 1;
                            } else {
                                e.lost_civ += 1;
                            }
                        }
                        None => civ_ev.entry(old).or_default().lost_other += 1,
                    }
                }
                CityChange::Captured { old, new } => {
                    if new == barb {
                        ev.captured_by_barb += 1;
                        civ_ev.entry(old).or_default().lost_barb += 1;
                    } else if old == barb {
                        ev.captured_from_barb += 1;
                        civ_ev.entry(new).or_default().taken_barb += 1;
                    } else {
                        ev.captured_civ += 1;
                        civ_ev.entry(new).or_default().taken_civ += 1;
                        civ_ev.entry(old).or_default().lost_civ += 1;
                    }
                }
                CityChange::HandedOver => ev.handed_over += 1,
            }
        }
        for (plot, &p) in &now {
            if !owners.contains_key(plot) {
                ev.founded += 1;
                civ_ev.entry(p).or_default().founded += 1;
            }
        }
        owners = now;
        for p in g.player_ids() {
            // (A dissolved Host is no civilization eliminated.)
            if g.players[p].ever_alive && !g.players[p].alive && !g.player_is_host_slot(p) {
                let e = civ_ev.entry(p).or_default();
                if e.elim_turn.is_none() {
                    e.elim_turn = Some(played);
                }
            }
        }
        // Arcane casters: upgrades (gone, and a new one of ours on its plot, of a type it upgrades
        // to, with at least its experience), losses, new ones, and caster-turns.
        let now_arcane = arcane_units(g);
        let mut fresh: Vec<UnitId> = now_arcane.keys().copied().filter(|u| !arcane.contains_key(u)).collect();
        for (u, a) in &arcane {
            if now_arcane.contains_key(u) {
                continue;
            }
            if let Some(i) = fresh.iter().position(|n| {
                let b = &now_arcane[n];
                let upgrade = g.d.units[b.unit_type].unit_class_type.is_some_and(|cl| g.d.units[a.unit_type].upgrade_unit_class[cl]);
                b.owner == a.owner && b.plot == a.plot && b.xp >= a.xp && upgrade
            }) {
                fresh.remove(i);
                civ_ev.entry(a.owner).or_default().arcane_upgraded += 1;
            } else if !g.players[a.owner].alive {
                civ_ev.entry(a.owner).or_default().arcane_lost_with_owner += 1;
            } else {
                let e = civ_ev.entry(a.owner).or_default();
                e.arcane_lost += 1;
                e.arcane_lost_levels += a.level;
                if !a.guarded {
                    e.arcane_lost_alone += 1;
                }
            }
        }
        for u in fresh {
            civ_ev.entry(now_arcane[&u].owner).or_default().arcane_made += 1;
        }
        for (u, a) in &now_arcane {
            let e = civ_ev.entry(a.owner).or_default();
            e.arcane_turns += 1;
            if channeling3.is_some_and(|c| g.units[*u].has_promotion[c]) {
                e.arcane_archmage_turns += 1;
            } else if channeling2.is_some_and(|c| g.units[*u].has_promotion[c]) {
                e.arcane_mage_turns += 1;
            } else if g.units[*u].level >= 4 && !hero.is_some_and(|h| g.units[*u].has_promotion[h]) {
                e.arcane_ready_turns += 1;
            }
        }
        arcane = now_arcane;
        let now_mil = mil_units(g);
        for (u, &o) in &mil {
            if !now_mil.contains_key(u) && g.players[o].alive {
                civ_ev.entry(o).or_default().mil_gone += 1;
            }
        }
        mil = now_mil;
        let w = civ_war_pairs(g);
        ev.wars_declared += w.iter().filter(|x| !wars.contains(x)).count() as i32;
        ev.peace_made += wars.iter().filter(|x| !w.contains(x)).count() as i32;
        wars = w;
        let r = civ_pairs_of(g, ffh_core::raid_war::WarKind::Raid);
        ev.raids_declared += r.iter().filter(|x| !raids.contains(x)).count() as i32;
        ev.raids_ended += raids.iter().filter(|x| !r.contains(x)).count() as i32;
        raids = r;
        if at.contains(&played) {
            snaps.push((played, snapshot(g, &civ_ev, cfg.detail), world_snapshot(g)));
        }
    });
    let stats = played.stats;
    // Always snapshot the final state (a game decided between two `--at` turns, or the cap).
    let final_turn = stats.last().map_or(0, |s| s.turn + 1 - start_turn);
    if snaps.last().map_or(true, |s| s.0 != final_turn) {
        snaps.push((final_turn, snapshot(&g, &civ_ev, cfg.detail), world_snapshot(&g)));
    }
    let outcome_json = match played.outcome {
        run::Outcome::TurnLimit => "{\"kind\":\"turn_limit\"}".to_string(),
        run::Outcome::Victory { turn, winner, victory } => format!(
            "{{\"kind\":\"victory\",\"turn\":{turn},\"team\":{},\"victory\":\"{}\"}}",
            winner.map_or(-1, |t| t.0 as i64),
            victory.map_or("time".to_string(), |v| g.d.victories[v].base.type_.clone())
        ),
        run::Outcome::LastStanding { turn, team } => format!("{{\"kind\":\"last_standing\",\"turn\":{turn},\"team\":{}}}", team.0),
        run::Outcome::Supremacy { turn, team, since } => {
            format!("{{\"kind\":\"supremacy\",\"turn\":{turn},\"team\":{},\"since\":{since}}}", team.0)
        }
    };
    let play_s = t.elapsed().as_secs_f64();
    let n = stats.len().max(1) as f64;
    let slowest = stats.iter().map(|s| s.elapsed.as_secs_f64() * 1000.0).fold(0.0, f64::max);
    let cpu_ms: Vec<f64> = stats.iter().map(|s| s.cpu.as_secs_f64() * 1000.0).collect();
    let slowest_cpu = cpu_ms.iter().copied().fold(0.0, f64::max);
    let eliminated = g.player_ids().into_iter().filter(|&p| g.players[p].ever_alive && !g.players[p].alive && p != barb && !g.player_is_host_slot(p)).count();
    let snaps_json: Vec<String> = snaps.iter().map(|(t, s, _)| format!("\"{t}\":{s}")).collect();
    let world_json: Vec<String> = snaps.iter().map(|(t, _, w)| format!("\"{t}\":{w}")).collect();
    let elim_json: Vec<String> = civ_ev.iter().filter_map(|(p, e)| e.elim_turn.map(|t| format!("\"{}\":{t}", p.0))).collect();
    println!(
        "{{\"score_version\":2,\"seed\":{},\"civs\":{},\"world\":\"{}\",\"turns\":{},\"setup_ms\":{:.1},\"ms_per_turn\":{:.2},\"slowest_ms\":{:.1},\"cpu_ms_per_turn\":{:.2},\"slowest_cpu_ms\":{:.1},\"checksum\":\"{:08x}\",\"captured_civ\":{},\"captured_from_barb\":{},\"captured_by_barb\":{},\"handed_over\":{},\"destroyed\":{},\"founded\":{},\"wars_declared\":{},\"peace_made\":{},\"raids_declared\":{},\"raids_ended\":{},\"eliminated\":{},\"outcome\":{},\"final_turn\":{},\"eliminated_at\":{{{}}},\"snapshots\":{{{}}},\"world_at\":{{{}}}{}}}",
        cfg.seed,
        cfg.civs,
        cfg.world,
        stats.len(),
        setup_ms,
        play_s * 1000.0 / n,
        slowest,
        cpu_ms.iter().sum::<f64>() / n,
        slowest_cpu,
        stats.last().map_or(0, |s| s.checksum) as u32,
        ev.captured_civ,
        ev.captured_from_barb,
        ev.captured_by_barb,
        ev.handed_over,
        ev.destroyed,
        ev.founded,
        ev.wars_declared,
        ev.peace_made,
        ev.raids_declared,
        ev.raids_ended,
        eliminated,
        outcome_json,
        final_turn,
        elim_json.join(","),
        snaps_json.join(","),
        world_json.join(","),
        g.telemetry_json().map_or(String::new(), |t| format!(",\"telemetry\":{t}"))
    );
    g.telemetry.flush();
    ffh_ai::decision_log::flush();
}
