//! Per-turn analysis for one player: who we are at war with, where enemy units can strike
//! next turn (danger map), and bookkeeping shared by the unit routines of this turn.

use std::collections::BTreeMap;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::reach::Flood;

pub struct View {
    pub p: PlayerId,
    pub team: TeamId,
    pub barbarian: bool,
    /// Teams we are at war with (barbarians included).
    pub enemies: Vec<TeamId>,
    /// Enemies other than the barbarian team.
    pub civ_enemies: Vec<TeamId>,
    /// Per plot: summed attack power of the enemy units that can reach it next turn, fog
    /// included (see [`known_threat`]).
    pub danger: Vec<i32>,
    /// Plots our units already target this turn (city sites, builds), to spread them out.
    pub claimed: Vec<PlotIdx>,
    /// The city each caster with no other work goes to or stays in this turn (`casters::watch_city`).
    pub watch: Vec<(UnitId, PlotIdx)>,
    /// The city each caster is sent to this turn to make a building there, and the spell that makes it
    /// (`magic::support_target`).
    pub city_spells: Vec<(UnitId, CityId, SpellType)>,
    /// The plots our workers build on or walk to under orders of an earlier turn, with the group
    /// that has the order (`workers::jobs`): `claimed` starts empty every turn.
    pub jobs: Vec<(GroupId, PlotIdx)>,
    /// Field army targets near our lands (see `military::find_targets`).
    pub targets: Vec<crate::military::Target>,
    /// Targets already taken by a stack this turn.
    pub target_claims: Vec<(PlotIdx, GroupId)>,
    /// This turn's siege operation (siege-campaigns; built on the first army decision).
    pub campaign: crate::campaign::Plan,
    /// This turn's military allocation (`military_alloc.rs`; made on the first call of the turn).
    pub alloc: crate::military_alloc::Plan,
    /// This turn's amphibious invasion target, if any (an overseas enemy city we can take by
    /// shipping an army across water; `naval::amphibious_target`).
    pub amphibious: Option<crate::naval::Amph>,
    /// Our cities whose threat exceeds their garrison (city plot, shortfall; [`crate::oracle::peril`]).
    pub peril: Vec<(PlotIdx, i32)>,
    /// Roads to build this turn (see `workers::road_plan`).
    pub roads: Vec<(PlotIdx, i32)>,
    /// Plots (cities) where a settler waits for an escort.
    pub escort_requests: Vec<PlotIdx>,
    /// Our units committed to each city's garrison this turn (holding there, or sent there).
    pub garrison: BTreeMap<CityId, i32>,
    /// Of those, the ones sent there that have not arrived yet (on their way: not counted by the
    /// units standing in the city).
    pub garrison_incoming: BTreeMap<CityId, i32>,
    /// Extra defenders our cities want for the rival civilizations near them (`defense.rs`;
    /// cities that want none are absent).
    pub rival_def: BTreeMap<CityId, i32>,
    /// Extra defenders the cities that decide the game keep (`victory::guard` + `ending::guard`;
    /// cities that keep none are absent).
    pub guards: BTreeMap<CityId, i32>,
    /// Reusable flood buffers.
    pub flood: Flood,
    /// This turn's battle forecasts (`forecast::Cache`, lent by the controller).
    pub forecasts: crate::forecast::Cache,
    /// This turn's sally forecasts of the guards against our stacks' plots (stack, plot,
    /// `won_permille`): asked once per stack and plot (`raids.rs`).
    pub raid_sally: Vec<(GroupId, PlotIdx, Option<i32>)>,
}

/// Does enemy unit `u` count when player `p` weighs the threats to itself (the danger map, a
/// city's local threat, barbarians or enemies near a city, sorties, peril, the front)? Every
/// unit its invisibility type does not hide from us, in the fog or not: the AI sees through
/// fog of war for its own defense, as the C++ AI did (`CvPlayerAI::AI_getPlotDanger` skips only
/// `isInvisible` units), but not through stealth, which is part of how FfH's hidden units and
/// civilizations play. Attacks see through fog the same way ([`sees_units`], docs/AI.md, "Fog
/// of war").
pub fn known_threat(g: &Game, p: PlayerId, u: UnitId) -> bool {
    let team = g.players[p].team;
    !g.unit_is_invisible(u, team, false)
}

/// Does `team` know which units stand on plot `q` when it plans an attack (a city's garrison,
/// a target to hunt or to walk into)? Visible plots always, and (the owner's call, 2026-10-24:
/// conflict makes the game) every plot we have revealed, fog included -- the units themselves still pass [`known_threat`]'s stealth test where they are
/// read (`unit_is_invisible`). Unrevealed land stays unknown (docs/AI.md, "Fog of war").
pub fn sees_units(g: &Game, team: TeamId, q: PlotIdx) -> bool {
    g.plot_is_visible(q, team)
        || g.map.plots[q].revealed[team]
}

/// Is `u` a ship that can hurt nobody ashore: it cannot enter land (the rules' sea domain), and its
/// class casts no spell that sends a unit there (the Arcane Barge's Fireball)? What it carries
/// counts by itself.
fn stays_afloat(g: &Game, u: UnitId) -> bool {
    let class = g.d.units[g.units[u].unit_type].unit_class_type;
    g.unit_get_domain_type(u) == DomainType::DOMAIN_SEA
        && !g.unit_can_move_all_terrain(u)
        && !g.d.spells.keys().map(|s| &g.d.spells[s]).any(|s| s.create_unit_type.is_some() && s.unit_class_prereq.is_some() && s.unit_class_prereq == class)
}

/// Does player `p` know of unit `u` wherever it stands: on land it has seen ([`sees_units`]), and not
/// hidden from it ([`known_threat`])?
pub fn known_unit(g: &Game, p: PlayerId, u: UnitId) -> bool {
    g.unit_plot_opt(u).is_some_and(|q| sees_units(g, g.players[p].team, q)) && known_threat(g, p, u)
}

/// Rough attack power of a unit: attack rating x health x promotions. 0 for non-combatants.
pub fn attack_power(g: &Game, u: UnitId) -> i32 {
    let unit = &g.units[u];
    let base = g.unit_attack_rating(u);
    if base <= 0 || unit.only_defensive > 0 {
        return 0;
    }
    scaled_power(g, u, base, StatType::Attack)
}

/// Rough defense power of a unit (its defence rating x health x promotions).
pub fn defense_power(g: &Game, u: UnitId) -> i32 {
    let base = g.unit_defense_rating(u);
    if base <= 0 {
        return 0;
    }
    scaled_power(g, u, base, StatType::Defense)
}

/// `base`, the rating of stat `stat`, by the unit's health and by what its promotions, race and growth
/// make of that stat and its HP (as `Game::unit_power`, the players' power).
fn scaled_power(g: &Game, u: UnitId, base: i32, stat: StatType) -> i32 {
    let unit = &g.units[u];
    let max_hp = g.d.defines.max_hit_points.max(1);
    let hp = (max_hp - unit.damage).max(0);
    let own = |s: StatType| ffh_core::unit::stat_percent(unit.stat_pct[s.idx()]);
    // `base` is a rating (ten a strength point): x10 gives the old strength x100.
    // The promotions that change no stat (against a kind of unit, in a city) count too: experience is
    // worth at least a tenth a level.
    let promotions = (own(StatType::Hp) * own(stat) / 100).max(own(StatType::Hp).min(own(stat)).min(100) * (100 + 10 * unit.level.max(0)) / 100);
    base * 10 * hp / max_hp * promotions / 100
}

/// Static power of a unit type (for production choices).
pub fn type_attack_power(d: &GameData, ut: UnitType) -> i32 {
    let info = &d.units[ut];
    if info.only_defensive {
        return 0;
    }
    info.attack_rating() * 10 * d.unit_race_power_percent(info) / 100
}

pub fn type_defense_power(d: &GameData, ut: UnitType) -> i32 {
    let info = &d.units[ut];
    info.defense_rating() * 10 * d.unit_race_power_percent(info) / 100
}

impl View {
    /// The full view: the header and the analysis ([`View::analyze`]).
    pub fn new(g: &Game, p: PlayerId) -> View {
        let mut v = View::header(g, p);
        v.analyze(g);
        v
    }

    /// Only who we are and whom we are at war with (`p`, `team`, `barbarian`, `enemies`,
    /// `civ_enemies`); the analysis fields stay empty (`danger` too: [`View::danger_at`] panics
    /// until [`View::analyze`]). Enough for the empire-level decisions at the start of a turn
    /// (diplomacy, offers), which read nothing else.
    pub fn header(g: &Game, p: PlayerId) -> View {
        let team = g.players[p].team;
        let barbarian = g.player_is_barbarian(p);
        let enemies: Vec<TeamId> = g.teams.keys().filter(|&t| t != team && g.teams[t].alive_count > 0 && g.at_war(team, t)).collect();
        let civ_enemies = enemies.iter().copied().filter(|&t| !g.team_is_barbarian(t)).collect();
        View {
            p,
            team,
            barbarian,
            enemies,
            civ_enemies,
            danger: Vec::new(),
            claimed: Vec::new(),
            watch: Vec::new(),
            city_spells: Vec::new(),
            jobs: Vec::new(),
            escort_requests: Vec::new(),
            roads: Vec::new(),
            peril: Vec::new(),
            targets: Vec::new(),
            target_claims: Vec::new(),
            campaign: Default::default(),
            alloc: Default::default(),
            amphibious: None,
            garrison: BTreeMap::new(),
            garrison_incoming: BTreeMap::new(),
            rival_def: BTreeMap::new(),
            guards: BTreeMap::new(),
            flood: Flood::default(),
            forecasts: Default::default(),
            raid_sally: Vec::new(),
        }
    }

    /// The analysis of the turn: the danger map, and for a civilization the field army
    /// targets, the amphibious target, the road plan, the rival defenders and the cities in peril.
    pub fn analyze(&mut self, g: &Game) {
        let p = self.p;
        let v = self;
        v.danger = vec![0; g.map.num_plots()];
        v.build_danger(g);
        if !v.barbarian {
            v.targets = crate::military::find_targets(g, &*v);
            v.amphibious = crate::naval::amphibious_target_in(g, Some(&v.forecasts), p);
            v.roads = crate::workers::road_plan(g, p);
            v.jobs = crate::workers::jobs(g, p);
            v.guards = crate::victory::guards(g, p);
            v.rival_def = crate::defense::all_rival_defenders(g, p);
            // The cities in peril (`oracle::peril`, which also records it in the ledger).
            let civ_war = !v.civ_enemies.is_empty();
            for &c in &g.players[p].cities {
                v.peril.extend(crate::oracle::peril(g, Some(&v.forecasts), &mut v.flood, p, c, civ_war));
            }
            // Layer 1's estimate (`oracle::city_threat`), recorded beside `peril` once per
            // player-turn.
            if g.telemetry.on() && v.forecasts.oracle_turn.get() != Some(g.game_turn()) {
                v.forecasts.oracle_turn.set(Some(g.game_turn()));
                crate::predict::oracle(g, &v.forecasts, &mut v.flood, p);
            }
            // The incoming attacks (`threat.rs`), recorded beside `peril` once per player-turn.
            if g.telemetry.on() && v.forecasts.incoming_turn.get() != Some(g.game_turn()) {
                v.forecasts.incoming_turn.set(Some(g.game_turn()));
                let civ_war = !v.civ_enemies.is_empty();
                crate::predict::incoming(g, &v.forecasts, &mut v.flood, p, civ_war);
            }
        }
    }

    fn build_danger(&mut self, g: &Game) {
        for pl in g.players.iter() {
            if !pl.alive || !self.enemies.contains(&pl.team) {
                continue;
            }
            for &u in &pl.units {
                if !g.units.contains(u) {
                    continue;
                }
                let unit = &g.units[u];
                let plot = match g.map.plot_xy(unit.x, unit.y) {
                    Some(p) => p,
                    None => continue,
                };
                if !known_threat(g, self.p, u) {
                    continue;
                }
                let power = attack_power(g, u);
                if power == 0 {
                    continue;
                }
                // City garrisons stay home.
                if g.map.plots[plot].plot_city.is_some() && unit.ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE) {
                    continue;
                }
                // Animals cannot enter owned land.
                let animal = g.d.units[unit.unit_type].animal;
                // A seal's guard never leaves its site.
                let range = if g.doom_unit_guards(u) { 0 } else { (g.d.units[unit.unit_type].moves.max(1) + 1).min(4) };
                let afloat = stays_afloat(g, u);
                for dx in -range..=range {
                    for dy in -range..=range {
                        if let Some(q) = g.plot_xy(unit.x, unit.y, dx, dy) {
                            if animal && g.map.plots[q].owner.is_some() {
                                continue;
                            }
                            if afloat && !g.plot_is_water(q) && !g.plot_is_canal(q) && !g.plot_is_raised_bridge(q) {
                                continue;
                            }
                            self.danger[q.idx()] += power;
                        }
                    }
                }
            }
        }
    }

    /// At war with another civilization (not just the barbarians).
    pub fn at_war(&self) -> bool {
        !self.civ_enemies.is_empty()
    }

    pub fn danger_at(&self, p: PlotIdx) -> i32 {
        self.danger[p.idx()]
    }

    pub fn is_claimed(&self, p: PlotIdx) -> bool {
        self.claimed.contains(&p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A warship makes the water round it dangerous, not the land it cannot enter: a worker ashore
    /// keeps its job. Soldiers aboard, or the Arcane Barge's Fireball, do threaten the shore.
    #[test]
    fn a_warship_is_no_danger_ashore() {
        for (ship, aboard, ashore) in [("UNIT_TRIREME", false, false), ("UNIT_TRIREME", true, true), ("UNIT_ARCANE_BARGE", false, true)] {
            let mut g = crate::testkit::one_landmass_game(25);
            let (us, them) = (PlayerId(0), PlayerId(1));
            g.player_init_city(us, 4, 5, true, true);
            g.player_init_city(them, 16, 5, true, true);
            let (t0, t1) = (g.players[us].team, g.players[them].team);
            g.team_meet(t0, t1, false);
            g.team_declare_war(t0, t1, false, None);
            g.player_init_unit(them, g.d.t(ship), 9, 2, None, None);
            if aboard {
                g.player_init_unit(them, g.d.t("UNIT_WARRIOR"), 9, 2, Some(UnitAIType::UNITAI_ATTACK), None);
            }
            let v = View::new(&g, us);
            let (shore, sea) = (g.map.plot_xy(9, 3).unwrap(), g.map.plot_xy(10, 2).unwrap());
            assert!(v.danger_at(sea) > 0, "{ship}");
            assert_eq!(crate::workers::worker_in_danger(&g, &v, shore), ashore, "{ship}, soldiers aboard: {aboard}");
        }
    }
}
