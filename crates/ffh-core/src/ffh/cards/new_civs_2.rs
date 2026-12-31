//! Batch B8, new civilizations 2 (docs/CARDS.md, sections 5 and 6): five great-person cards whose
//! world spell gives birth to a civilization or changes one's allegiance, and three Armageddon cards
//! that bring a civilization into the game. The specs are in docs/DECKS.md (sections 12-14) and
//! docs/DECKS_ROUND8.md (section B, amended by its C.5).
//!
//! - **Rite of the Necropolis** (Prophet, III, not drawn by good civilizations): the Necropolis
//!   rises on the three City Ruins nearest the caster's capital ([`necropolis_sites`]); its dead
//!   rise ([`necropolis_risers`], [`necropolis_rise`]).
//! - **Wake the Hill Clans** (Engineer, I): the Hill Clans, giants, the caster's vassal on hills
//!   ([`hill_clan_sites`]); +1 production on their hills (the civilization's `hills_yield_change`).
//! - **The Usurper's Crown** (Bard, III): a third of a large civilization's cities secede
//!   ([`usurper_cities`]) under the Usurper ([`usurper_unit`]).
//! - **Oath of Fealty** (Merchant, II): an enemy a third as strong becomes the caster's vassal.
//! - **Call the Aifon** (Merchant, II): the Aifon, the caster's vassal on an unowned coast
//!   ([`aifon_sites`]); their land units walk on water (the civilization's `unit_promotion`).
//! - **The Kingdom of the Second Sun** (Armageddon, 30), **The Court of Silk** (30) and **The Falling of the Wings**
//!   (60): the births of their civilizations, called by their events' cards (`deck/doom_cards.rs`),
//!   each near its event's site.
//!   Their civilizations have no founder ([`Birth::wild`]): the AI plays them, and they know the
//!   world's techs. The Falling of the Wings brings the Republic of Ash, Bhall's
//!   fallen seraphim and mortal volunteers. They have normal city growth, Cinder Angels spawned by the Pyre from razed cities
//!   and slain demons or angels, Flames ignited on scorched tiles, religions purged from its
//!   cities, and deep grudges with the Infernals and the Mercurians.

use crate::log::{Audience};
use std::cmp::Reverse;
use std::sync::OnceLock;

use crate::ffh::cards::world::{self, Birth, NewCity, NewUnit};
use crate::ffh::dispatch::*;
use crate::ffh::pycall::PyCall;
use crate::game::Game;
use crate::ids::*;
use crate::structs::SpellTarget;
use ffh_data::*;

/// A new civilization's attitude modifier toward the caster (FFH's scale, 4 a step).
pub const ATTITUDE: i32 = 4;
/// How many City Ruins the Necropolis rises on.
pub const NECROPOLIS_RUINS: usize = 3;
/// The size of the Necropolis's cities.
pub const NECROPOLIS_POPULATION: i32 = 2;
/// The Necropolis's attitude modifier toward good civilizations.
pub const NECROPOLIS_GOOD_ATTITUDE: i32 = -4;
/// The fewest unowned hill or peak plots within [`HILL_RANGE`] of the Hill Clans' first city.
pub const HILL_PLOTS: usize = 6;
/// How far the Hill Clans' hills reach from their first city.
pub const HILL_RANGE: i32 = 3;
/// The fewest cities of a civilization the Usurper's Crown splits.
pub const USURPER_CITIES: usize = 8;
/// The fewest cities that secede.
pub const USURPER_SECEDE_MIN: usize = 2;
/// The Usurper's attitude modifier toward the civilization it secedes from.
pub const USURPER_GRUDGE: i32 = -6;
/// The Oath of Fealty's target has at most a third of the caster's power.
pub const OATH_POWER_RATIO: i32 = 3;
/// The Scaled Kingdom's cities.
pub const SCALED_CITIES: usize = 3;
/// How near the Scaled Kingdom's cities a civilization's land makes it a neighbour.
pub const SCALED_NEIGHBOUR_RANGE: i32 = 6;
/// The Scaled Kingdom's attitude modifier toward its neighbours.
pub const SCALED_NEIGHBOUR_ATTITUDE: i32 = -2;
/// The Giant Spiders the Brood starts with.
pub const BROOD_SPIDERS: usize = 4;
/// The Scorched Host's starting gold.
pub const SCORCHED_GOLD: i32 = 300;
/// The Settlers the Scorched Host arrives with.
const SCORCHED_SETTLERS: usize = 3;
/// Starting population of the Scorched Host's capital.
pub const SCORCHED_CAPITAL_POP: i32 = 5;
/// Starting population of its other cities on the island.
const SCORCHED_CITY_POP: i32 = 2;
/// Armageddon counter points added when the Scorched Host descends.
pub const SCORCHED_ARRIVAL_COUNTER: i32 = 5;
/// Armageddon counter points added per holy city purged or razed by the Scorched Host.
pub const SCORCHED_HOLY_PURGE_COUNTER: i32 = 2;
/// Population per Cinder Angel spawned from a razed city (minimum 1).
pub const SCORCHED_PYRE_POP_DIVISOR: i32 = 3;
/// Mutual attitude modifier between the Scorched Host and the Infernals.
pub const SCORCHED_INFERNAL_ATTITUDE: i32 = -6;
/// Mutual attitude modifier between the Scorched Host and the Mercurians.
pub const SCORCHED_MERCURIAN_ATTITUDE: i32 = -6;
/// Attitude modifier of the Scorched Host toward Good civilizations.
pub const SCORCHED_GOOD_ATTITUDE: i32 = -4;
/// Mutual attitude modifier between the Scorched Host and the Clan of Embers.
pub const SCORCHED_CLAN_ATTITUDE: i32 = 2;

/// `PyResult` functions.
pub fn find_spell(name: &str) -> Option<SpellFn> {
    let f: SpellFn = match name {
        "spellRiteOfTheNecropolis" => spell_rite_of_the_necropolis,
        "spellWakeTheHillClans" => spell_wake_the_hill_clans,
        "spellUsurpersCrown" => spell_usurpers_crown,
        "spellOathOfFealty" => spell_oath_of_fealty,
        "spellCallTheAifon" => spell_call_the_aifon,
        _ => return None,
    };
    Some(f)
}

/// `PyRequirement` functions.
pub fn find_req(name: &str) -> Option<ReqFn> {
    let f: ReqFn = match name {
        "reqRiteOfTheNecropolis" => req_rite_of_the_necropolis,
        "reqWakeTheHillClans" => req_wake_the_hill_clans,
        "reqUsurpersCrown" => req_usurpers_crown,
        "reqCallTheAifon" => req_call_the_aifon,
        _ => return None,
    };
    Some(f)
}

/// `py_targets` functions.
pub fn find_targets(name: &str) -> Option<TargetsFn> {
    let f: TargetsFn = match name {
        "targetsUsurpersCrown" => targets_usurpers_crown,
        "targetsOathOfFealty" => targets_oath_of_fealty,
        _ => return None,
    };
    Some(f)
}

/// `py_target_label` functions.
pub fn find_target_label(name: &str) -> Option<TargetLabelFn> {
    let f: TargetLabelFn = match name {
        "labelUsurpersCrown" => label_usurpers_crown,
        "labelOathOfFealty" => label_oath_of_fealty,
        _ => return None,
    };
    Some(f)
}

// ---------------------------------------------------------------------------------------------
// Shared.

fn unit(d: &GameData, name: &str) -> NewUnit {
    NewUnit::of(d.t::<UnitType>(name))
}

/// A new city at `plot` with `buildings` and `units`.
fn city(d: &GameData, plot: PlotIdx, buildings: &[&str], units: &[&str]) -> NewCity {
    NewCity { plot, buildings: buildings.iter().map(|&b| d.t::<BuildingType>(b)).collect(), units: units.iter().map(|&u| unit(d, u)).collect() }
}

fn dist(g: &Game, a: PlotIdx, b: PlotIdx) -> i32 {
    let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
    g.plot_distance(ax, ay, bx, by)
}

/// The plots within `range` plots (`plot_distance`) of `at`, in plot order.
fn plots_within(g: &Game, at: PlotIdx, range: i32) -> Vec<PlotIdx> {
    let (x, y) = g.map.xy(at);
    let mut out = Vec::new();
    for dx in -range..=range {
        for dy in -range..=range {
            if let Some(q) = g.plot_xy(x, y, dx, dy) {
                if dist(g, at, q) <= range {
                    out.push(q);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Is `b` within `MIN_CITY_RANGE` of `a` (the window `player_can_found` tests; the map wraps)?
fn too_near(g: &Game, a: PlotIdx, b: PlotIdx) -> bool {
    let range = g.d.defines.min_city_range;
    let (x, y) = g.map.xy(a);
    (-range..=range).any(|dx| (-range..=range).any(|dy| g.plot_xy(x, y, dx, dy) == Some(b)))
}

/// `tech` and the techs it needs: every and-prerequisite and the first or-prerequisite, down to
/// the first techs (what a civilization needs to know to train the units `tech` opens).
pub fn tech_with_prereqs(d: &GameData, tech: TechType) -> Vec<TechType> {
    let mut out = vec![tech];
    let mut i = 0;
    while i < out.len() {
        let info = &d.techs[out[i]];
        i += 1;
        for &t in info.prereq_and_techs.iter().chain(info.prereq_or_techs.first()) {
            if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}

/// The type `name` of civilization, cached (`None`: no such civilization in the data).
fn civ_named(d: &GameData, cell: &'static OnceLock<Option<CivilizationType>>, name: &str) -> Option<CivilizationType> {
    *cell.get_or_init(|| d.ty::<CivilizationType>(name))
}

// ---------------------------------------------------------------------------------------------
// Rite of the Necropolis.

/// The Necropolis's civilization.
pub fn necropolis_civ(d: &GameData) -> Option<CivilizationType> {
    static C: OnceLock<Option<CivilizationType>> = OnceLock::new();
    civ_named(d, &C, "CIVILIZATION_NECROPOLIS")
}

/// The City Ruins the Necropolis rises on for `p`: the [`NECROPOLIS_RUINS`] nearest `p`'s capital
/// (plot distance; ties: the lower plot index) among those a city can stand on
/// ([`world::free_site`]: unowned or `p`'s, no unit), none within `MIN_CITY_RANGE` of another.
/// `None` with fewer, or without a capital.
pub fn necropolis_sites(g: &Game, p: PlayerId) -> Option<Vec<PlotIdx>> {
    let ruins = g.d.ty::<ImprovementType>("IMPROVEMENT_CITY_RUINS")?;
    let capital = g.city_plot(g.player_get_capital_city(p)?);
    let mut found: Vec<(i32, PlotIdx)> =
        g.map.plot_ids().filter(|&q| g.map.plots[q].improvement_type == Some(ruins) && world::free_site(g, q, Some(p))).map(|q| (dist(g, q, capital), q)).collect();
    found.sort();
    let mut out: Vec<PlotIdx> = Vec::new();
    for (_, q) in found {
        if out.len() < NECROPOLIS_RUINS && !out.iter().any(|&o| too_near(g, o, q)) {
            out.push(q);
        }
    }
    (out.len() == NECROPOLIS_RUINS).then_some(out)
}

/// `reqRiteOfTheNecropolis(caster)`: the Necropolis has its ruins.
fn req_rite_of_the_necropolis(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    need(necropolis_sites(g, g.units[caster].owner).is_some(), SpellUnmet::Missing(Sought::NecropolisSites(NECROPOLIS_RUINS as i32)))
}

/// `spellRiteOfTheNecropolis(caster)`: the Necropolis (+4 attitude toward the caster, -4 toward
/// good civilizations) in three cities of size 2 on the ruins, each with Walls and two Pyre
/// Zombies, with the Lich-Prince.
fn spell_rite_of_the_necropolis(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let Some(sites) = necropolis_sites(g, p) else { return };
    let mut b = Birth::new(d.t("CIVILIZATION_NECROPOLIS"), d.t("LEADER_LICH_PRINCE"), p);
    b.found = sites.iter().map(|&q| city(d, q, &["BUILDING_WALLS"], &["UNIT_PYRE_ZOMBIE", "UNIT_PYRE_ZOMBIE"])).collect();
    b.hero = Some(unit(d, "UNIT_LICH_PRINCE"));
    b.founder_attitude = ATTITUDE;
    b.alignment_attitude = Some((AlignmentType::ALIGNMENT_GOOD, NECROPOLIS_GOOD_ATTITUDE));
    let np = world::birth(g, &b);
    for c in g.players[np].cities.clone() {
        if g.cities[c].population < NECROPOLIS_POPULATION {
            g.city_set_population(c, NECROPOLIS_POPULATION);
        }
    }
}

/// Card: Rite of the Necropolis. When the battle at `to` is fought on the Necropolis's land: the
/// Necropolis, and how many of the battle's `victims` rise as its Pyre Zombies (the living ones:
/// not undead or otherwise not alive, not summoned, not immortal, who are reborn). Counted before
/// the victims die (`engagement/apply.rs`).
pub fn necropolis_risers(g: &Game, to: PlotIdx, victims: impl Iterator<Item = UnitId>) -> Option<(PlayerId, usize)> {
    let necropolis = necropolis_civ(g.d)?;
    let owner = g.map.plots[to].owner?;
    if g.player_get_civilization_type(owner) != Some(necropolis) || g.player_is_crusade_host(owner) {
        return None;
    }
    let n = victims.filter(|&u| g.units.contains(u) && g.unit_is_alive(u) && !g.unit_is_immortal(u) && g.units[u].duration == 0).count();
    (n > 0).then_some((owner, n))
}

/// Card: Rite of the Necropolis. After the battle at `to`, `count` Pyre Zombies of `necropolis`
/// rise there when it may stand there (no unit at war with it, no city of another civilization),
/// else in its city nearest `to`; they have no moves left.
pub fn necropolis_rise(g: &mut Game, necropolis: PlayerId, to: PlotIdx, count: usize) {
    let Some(zombie) = g.d.ty::<UnitType>("UNIT_PYRE_ZOMBIE") else { return };
    if !g.players[necropolis].alive {
        return;
    }
    let team = g.players[necropolis].team;
    let pl = &g.map.plots[to];
    let held = !g.plot_is_water(to)
        && pl.plot_city.map_or(true, |c| g.cities[c].owner == necropolis)
        && !pl.units.iter().any(|&u| !g.units[u].death_delay && g.at_war(team, g.unit_get_team(u)));
    let at = if held {
        Some(to)
    } else {
        g.players[necropolis].cities.iter().copied().filter(|&c| g.cities.contains(c)).min_by_key(|&c| (dist(g, g.city_plot(c), to), c)).map(|c| g.city_plot(c))
    };
    let Some(at) = at else { return };
    let (x, y) = g.map.xy(at);
    for _ in 0..count {
        let u = g.player_init_unit(necropolis, zombie, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
        if g.units.contains(u) {
            g.unit_finish_moves(u);
        }
    }
    let turn = g.game_turn();
    g.log.msg(turn, Some(necropolis), || format!("{count} dead rise as Pyre Zombies at ({x}, {y})"));
}

// ---------------------------------------------------------------------------------------------
// Wake the Hill Clans.

/// Is `q` a hill or a peak no civilization owns?
fn clan_hill(g: &Game, q: PlotIdx) -> bool {
    (g.plot_is_hills(q) || g.plot_is_peak(q)) && g.map.plots[q].owner.is_none()
}

/// The Hill Clans' two sites for `p`: a free hill site ([`world::free_site`], unowned) with at
/// least [`HILL_PLOTS`] unowned hill or peak plots within [`HILL_RANGE`] (itself included), and the
/// best other free hill site among those plots. Of the hill sites that have both, the nearest
/// `p`'s capital (ties: the most hills, then the lower plot index; without a capital, the most
/// hills).
pub fn hill_clan_sites(g: &Game, p: PlayerId) -> Option<Vec<PlotIdx>> {
    let capital = g.player_get_capital_city(p).map(|c| g.city_plot(c));
    let hill_site = |q: PlotIdx| g.plot_is_hills(q) && world::free_site(g, q, None);
    let mut firsts: Vec<(i32, Reverse<usize>, PlotIdx)> = Vec::new();
    for q in g.map.plot_ids() {
        if !hill_site(q) {
            continue;
        }
        let hills = plots_within(g, q, HILL_RANGE).into_iter().filter(|&t| clan_hill(g, t)).count();
        if hills >= HILL_PLOTS {
            firsts.push((capital.map_or(0, |c| dist(g, q, c)), Reverse(hills), q));
        }
    }
    firsts.sort();
    for (_, _, first) in firsts {
        let others: Vec<PlotIdx> = plots_within(g, first, HILL_RANGE).into_iter().filter(|&t| t != first && hill_site(t)).collect();
        if let Some(&second) = world::best_sites(g, &others, 1, None, &[first]).first() {
            return Some(vec![first, second]);
        }
    }
    None
}

/// `reqWakeTheHillClans(caster)`: the Hill Clans have their hills.
fn req_wake_the_hill_clans(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    need(hill_clan_sites(g, g.units[caster].owner).is_some(), SpellUnmet::Missing(Sought::HillSites(HILL_PLOTS as i32, HILL_RANGE)))
}

/// `spellWakeTheHillClans(caster)`: the Hill Clans, the caster's vassal, in two cities on the
/// hills, each with a Palisade and two Hill Giants, with Thrumm the Mountain-King.
fn spell_wake_the_hill_clans(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let Some(sites) = hill_clan_sites(g, p) else { return };
    let mut b = Birth::new(d.t("CIVILIZATION_HILL_CLANS"), d.t("LEADER_THRUMM"), p);
    b.found = sites.iter().map(|&q| city(d, q, &["BUILDING_PALISADE"], &["UNIT_CLAN_GIANT", "UNIT_CLAN_GIANT"])).collect();
    b.hero = Some(unit(d, "UNIT_THRUMM"));
    b.vassal = true;
    world::birth(g, &b);
}

// ---------------------------------------------------------------------------------------------
// The Usurper's Crown.

/// The civilizations the Usurper's Crown may split for `p`: those `p`'s team has met (not its own
/// team) with [`USURPER_CITIES`] cities or more and a capital.
pub fn usurper_targets(g: &Game, p: PlayerId) -> Vec<PlayerId> {
    let team = g.players[p].team;
    world::civ_players(g)
        .into_iter()
        .filter(|&q| {
            let qt = g.players[q].team;
            qt != team && g.teams[team].has_met[qt] && g.players[q].cities.len() >= USURPER_CITIES && g.player_get_capital_city(q).is_some()
        })
        .collect()
}

/// The cities of `q` that secede: a third of them (at least [`USURPER_SECEDE_MIN`]), those
/// farthest from its capital (plot distance; ties: the lower city id), the most populous first
/// (ties: the lower city id): the first is the Usurper's capital.
pub fn usurper_cities(g: &Game, q: PlayerId) -> Vec<CityId> {
    let Some(capital) = g.player_get_capital_city(q) else { return Vec::new() };
    let at = g.city_plot(capital);
    let n = (g.players[q].cities.len() / 3).max(USURPER_SECEDE_MIN);
    let mut far: Vec<(Reverse<i32>, CityId)> =
        g.players[q].cities.iter().copied().filter(|&c| c != capital && g.cities.contains(c)).map(|c| (Reverse(dist(g, g.city_plot(c), at)), c)).collect();
    far.sort();
    let mut out: Vec<CityId> = far.into_iter().take(n).map(|(_, c)| c).collect();
    out.sort_by_key(|&c| (Reverse(g.cities[c].population), c));
    out
}

/// The Usurper's unit: the best melee unit of `q`'s civilization that `q` could train (the highest
/// tier, then strength; ties: the lower id), not a world unit nor a golem or the like (`no_promotions`); else its civilization's Warrior.
pub fn usurper_unit(g: &Game, q: PlayerId) -> Option<UnitType> {
    let d = g.d;
    let civ = g.player_get_civilization_type(q)?;
    let melee = d.ty::<UnitCombatType>("UNITCOMBAT_MELEE");
    let best = d
        .unit_classes
        .keys()
        .filter(|&class| !crate::utils::is_world_unit_class(d, class))
        .filter_map(|class| d.civ_unit(civ, class))
        .filter(|&u| d.units[u].unit_combat_type == melee && !d.units[u].no_promotions && g.player_can_train(q, u, false, true, false))
        .max_by_key(|&u| (d.units[u].tier, d.units[u].rating(), Reverse(u)));
    best.or_else(|| d.ty::<UnitClassType>("UNITCLASS_WARRIOR").and_then(|class| d.civ_unit(civ, class)))
}

/// `reqUsurpersCrown(caster)`: always (the target is its own test).
fn req_usurpers_crown(_g: &Game, _caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    None
}

/// `targetsUsurpersCrown(caster)`: [`usurper_targets`] of the caster's owner.
fn targets_usurpers_crown(g: &Game, caster: UnitId, _call: &PyCall) -> Vec<SpellTarget> {
    usurper_targets(g, g.units[caster].owner).into_iter().map(SpellTarget::Player).collect()
}

/// `labelUsurpersCrown(pCaster, pTarget)`: how many of the civilization's cities secede.
fn label_usurpers_crown(g: &Game, _caster: UnitId, target: SpellTarget, _call: &PyCall) -> String {
    let SpellTarget::Player(q) = target else { return String::new() };
    format!("{} cities secede", usurper_cities(g, q).len())
}

/// `spellUsurpersCrown(caster)` at a civilization: its farthest third of cities secede with their
/// buildings and garrisons as a civilization of its own civilization, its parent, led by the
/// Usurper (a hero of its best melee unit), with its parent's alignment; +4 attitude toward the
/// caster, -6 toward its parent.
fn spell_usurpers_crown(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let Some(SpellTarget::Player(q)) = g.spell_target else { return };
    let p = g.units[caster].owner;
    if !usurper_targets(g, p).contains(&q) {
        return;
    }
    let Some(civ) = g.player_get_civilization_type(q) else { return };
    let mut b = Birth::new(civ, d.t("LEADER_USURPER"), p);
    b.parent = Some(q);
    b.release = usurper_cities(g, q);
    b.hero = usurper_unit(g, q).map(|u| NewUnit { unit: u, promotions: vec![d.t::<PromotionType>("PROMOTION_HERO")] });
    b.founder_attitude = ATTITUDE;
    b.parent_attitude = USURPER_GRUDGE;
    b.description = Some(format!("{} Usurpers", g.player_get_civilization_adjective(q)));
    let np = world::birth(g, &b);
    g.players[np].alignment = g.players[q].alignment;
}

// ---------------------------------------------------------------------------------------------
// Oath of Fealty.

/// The civilizations the Oath of Fealty may take for `p`, one per team: at war with `p`'s team,
/// not a vassal, with at most a third of its power (`team_get_power`, without vassals). None under
/// No Vassal States, or while `p`'s team is a vassal, nor one whose war a game option holds
/// ([`Game::options_bar_peace`]).
pub fn oath_targets(g: &Game, p: PlayerId) -> Vec<PlayerId> {
    let team = g.players[p].team;
    if g.is_option(GameOptionType::GAMEOPTION_NO_VASSAL_STATES) || g.team_is_a_vassal(team) {
        return Vec::new();
    }
    let power = g.team_get_power(team, false);
    let mut teams: Vec<TeamId> = Vec::new();
    let mut out = Vec::new();
    for q in world::civ_players(g) {
        let qt = g.players[q].team;
        if qt == team || teams.contains(&qt) || !g.at_war(team, qt) || g.options_bar_peace(team, qt).is_some() || g.team_is_a_vassal(qt) || OATH_POWER_RATIO * g.team_get_power(qt, false) > power {
            continue;
        }
        teams.push(qt);
        out.push(q);
    }
    out
}

/// `targetsOathOfFealty(caster)`: [`oath_targets`] of the caster's owner.
fn targets_oath_of_fealty(g: &Game, caster: UnitId, _call: &PyCall) -> Vec<SpellTarget> {
    oath_targets(g, g.units[caster].owner).into_iter().map(SpellTarget::Player).collect()
}

/// `labelOathOfFealty(pCaster, pTarget)`: its power and the caster's.
fn label_oath_of_fealty(g: &Game, caster: UnitId, target: SpellTarget, _call: &PyCall) -> String {
    let SpellTarget::Player(q) = target else { return String::new() };
    let (team, qt) = (g.players[g.units[caster].owner].team, g.players[q].team);
    format!("Power: {} (yours: {})", g.team_get_power(qt, false), g.team_get_power(team, false))
}

/// `spellOathOfFealty(caster)` at a civilization: the war ends and its team becomes the caster's
/// team's vassal (it capitulates), under the ordinary vassal rules.
fn spell_oath_of_fealty(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(SpellTarget::Player(q)) = g.spell_target else { return };
    let p = g.units[caster].owner;
    if !oath_targets(g, p).contains(&q) {
        return;
    }
    let (team, qt) = (g.players[p].team, g.players[q].team);
    g.team_make_peace(team, qt, true);
    g.team_assign_vassal(team, qt, true);
    let turn = g.game_turn();
    let (name, by) = (g.player_get_civilization_description(q), g.player_get_civilization_description(p));
    g.log.msg(turn, Some(p), || format!("{name} swears fealty to {by}"));
}

// ---------------------------------------------------------------------------------------------
// Call the Aifon.

/// The Aifon's two sites: in the largest unowned land region ([`world::regions`]) with two free
/// sites on the coast of an ocean, its two best.
pub fn aifon_sites(g: &Game) -> Option<Vec<PlotIdx>> {
    let ocean = g.d.defines.min_water_size_for_ocean;
    for region in world::regions(g, |_, _| true) {
        let coast: Vec<PlotIdx> = region.into_iter().filter(|&q| g.plot_is_coastal_land(q, ocean)).collect();
        if coast.len() < 2 {
            continue;
        }
        let sites = world::best_sites(g, &coast, 2, None, &[]);
        if sites.len() == 2 {
            return Some(sites);
        }
    }
    None
}

/// `reqCallTheAifon(caster)`: the Aifon have their coast.
fn req_call_the_aifon(g: &Game, _caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    need(aifon_sites(g).is_some(), SpellUnmet::Missing(Sought::CoastalSites))
}

/// `spellCallTheAifon(caster)`: the Aifon, the caster's vassal, in two coastal cities, each with two
/// Axemen and an Archer (their land units walk on water), with the Deep Mother.
fn spell_call_the_aifon(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let Some(sites) = aifon_sites(g) else { return };
    let mut b = Birth::new(d.t("CIVILIZATION_AIFON"), d.t("LEADER_DEEP_MOTHER"), p);
    b.found = sites.iter().map(|&q| city(d, q, &[], &["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_ARCHER"])).collect();
    b.hero = Some(unit(d, "UNIT_DEEP_MOTHER"));
    b.vassal = true;
    world::birth(g, &b);
}

// ---------------------------------------------------------------------------------------------
// A04 The Scaled Kingdom (Armageddon, 30).

/// Up to `n` free sites near `at`, the nearest first (ties: the lower plot index), none within
/// `MIN_CITY_RANGE` of another.
pub fn nearest_free_sites(g: &Game, at: PlotIdx, n: usize) -> Vec<PlotIdx> {
    let mut near: Vec<(i32, PlotIdx)> = g.map.plot_ids().filter(|&q| world::free_site(g, q, None)).map(|q| (dist(g, at, q), q)).collect();
    near.sort();
    let mut out: Vec<PlotIdx> = Vec::new();
    for (_, q) in near {
        if out.len() < n && !out.iter().any(|&o| too_near(g, o, q)) {
            out.push(q);
        }
    }
    out
}

/// The Scaled Kingdom's sites: up to [`SCALED_CITIES`] free sites of the unowned region of jungle
/// and marsh (the hell marsh, Shallows, included) nearest `at` that has room for them all; with
/// none, the free sites nearest `at`.
pub fn scaled_sites(g: &Game, at: PlotIdx) -> Vec<PlotIdx> {
    let d = g.d;
    let jungle = d.ty::<FeatureType>("FEATURE_JUNGLE");
    let marsh: Vec<TerrainType> = ["TERRAIN_MARSH", "TERRAIN_SHALLOWS"].iter().filter_map(|n| d.ty::<TerrainType>(n)).collect();
    let swamp = |g: &Game, q: PlotIdx| {
        let pl = &g.map.plots[q];
        (jungle.is_some() && pl.feature_type == jungle) || pl.terrain_type.is_some_and(|t| marsh.contains(&t))
    };
    let mut regions: Vec<(i32, Vec<PlotIdx>)> =
        world::regions(g, swamp).into_iter().map(|r| (r.iter().map(|&q| dist(g, at, q)).min().unwrap_or(i32::MAX), r)).collect();
    regions.sort();
    let sites = regions.iter().map(|(_, r)| world::best_sites(g, r, SCALED_CITIES, None, &[])).find(|s| s.len() == SCALED_CITIES);
    sites.unwrap_or_else(|| nearest_free_sites(g, at, SCALED_CITIES))
}

/// The civilizations whose land lies within `range` plots of a city of `p`'s.
fn neighbours(g: &Game, p: PlayerId, range: i32) -> Vec<PlayerId> {
    let cities: Vec<PlotIdx> = g.players[p].cities.iter().map(|&c| g.city_plot(c)).collect();
    world::civ_players(g).into_iter().filter(|&q| q != p && cities.iter().any(|&c| world::within_range_of_borders(g, q, c, range))).collect()
}

pub(crate) fn birth_techs(d: &GameData, civ: CivilizationType) -> Vec<TechType> {
    super::armageddon_civs::starting_techs(d, civ).into_iter().flat_map(|t| tech_with_prereqs(d, t)).collect()
}

/// New cities may have to feed a garrison before their workers can reclaim the
/// ground (the Republic even arrives in a ring of Flames). Half a food bar scales
/// with game speed. Size two also lets a pyramid change hands without auto-razing.
fn provision_cities(g: &mut Game, p: PlayerId, population: i32) {
    for c in g.players[p].cities.clone() {
        g.city_set_population(c, g.cities[c].population.max(population));
        g.cities[c].food = g.cities[c].food.max(g.city_growth_threshold(c) / 2);
    }
}

/// The Kingdom of the Second Sun rises near `at` ([`scaled_sites`]). Divide its three
/// pyramids among the sites available, even on a crowded map. The Tomb of Sucellus
/// gets its own two Rangers from the event. No free site in the world means no birth.
pub fn fire_scaled_kingdom(g: &mut Game, at: PlotIdx) -> Option<PlayerId> {
    let d = g.d;
    let sites = scaled_sites(g, at);
    if sites.is_empty() {
        return None;
    }
    let mut b = Birth::wild(d.t("CIVILIZATION_SCALED_KINGDOM"), d.t("LEADER_SLITHERKING"));
    b.found = sites.iter().map(|&q| city(d, q, &["BUILDING_PALISADE"],
        &["UNIT_MEDJAY", "UNIT_MEDJAY", "UNIT_LIZARDMAN_RANGER", "UNIT_SOLAR_PRIEST", "UNIT_WORKER"])).collect();
    for (i, pyramid) in super::armageddon_civs::PYRAMIDS.iter().enumerate() {
        b.found[i % sites.len()].buildings.push(d.t(pyramid));
    }
    b.hero = Some(unit(d, "UNIT_SLITHERKING"));
    b.techs = birth_techs(d, b.civ);
    let np = world::birth(g, &b);
    provision_cities(g, np, 2);
    for q in neighbours(g, np, SCALED_NEIGHBOUR_RANGE) {
        g.players[np].ai_attitude_extra[q] += SCALED_NEIGHBOUR_ATTITUDE;
    }
    Some(np)
}

// ---------------------------------------------------------------------------------------------
// A06 The Brood (Armageddon, 30).

/// The Spider Nest, the Brood's lair.
pub fn spider_nest(d: &GameData) -> Option<ImprovementType> {
    d.ty::<ImprovementType>("IMPROVEMENT_SPIDER_NEST")
}

/// The Court of Silk opens at the Nest or the nearest free site. Cartography lets
/// it negotiate open borders and two Caravans can start business immediately.
pub fn fire_brood(g: &mut Game, at: PlotIdx) -> Option<PlayerId> {
    let d = g.d;
    let site = nearest_free_sites(g, at, 1).first().copied()?;
    let mut b = Birth::wild(d.t("CIVILIZATION_BROOD"), d.t("LEADER_SPIDER_QUEEN"));
    let mut cap = city(d, site, &[], &["UNIT_BROOD_SPIDER"; BROOD_SPIDERS]);
    for name in ["UNIT_SEAMSTRESS", "UNIT_SEAMSTRESS", "UNIT_BLACK_WIDOW", "UNIT_CARAVAN", "UNIT_CARAVAN", "UNIT_WORKER"] {
        cap.units.push(unit(d, name));
    }
    b.found = vec![cap];
    b.hero = Some(unit(d, "UNIT_SPIDER_QUEEN"));
    b.techs = birth_techs(d, b.civ);
    let np = world::birth(g, &b);
    provision_cities(g, np, 5);
    Some(np)
}

// ---------------------------------------------------------------------------------------------
// A22 The Falling of the Wings (Armageddon, 60): the Scorched Host.

/// The Scorched Host's civilization.
pub fn scorched_civ(d: &GameData) -> Option<CivilizationType> {
    static C: OnceLock<Option<CivilizationType>> = OnceLock::new();
    civ_named(d, &C, "CIVILIZATION_SCORCHED_HOST")
}

/// The Infernals' civilization (Hyborem's).
pub fn infernal_civ(d: &GameData) -> Option<CivilizationType> {
    static C: OnceLock<Option<CivilizationType>> = OnceLock::new();
    civ_named(d, &C, "CIVILIZATION_INFERNAL")
}

/// The Mercurians' civilization (Basium's).
fn mercurian_civ(d: &GameData) -> Option<CivilizationType> {
    static C: OnceLock<Option<CivilizationType>> = OnceLock::new();
    civ_named(d, &C, "CIVILIZATION_MERCURIANS")
}

/// The Clan of Embers' civilization.
fn clan_civ(d: &GameData) -> Option<CivilizationType> {
    static C: OnceLock<Option<CivilizationType>> = OnceLock::new();
    civ_named(d, &C, "CIVILIZATION_CLAN_OF_EMBERS")
}

/// Is `p` a living Scorched Host player? (Not the Host of a crusade against them, which has its
/// target's civilization type.)
pub fn is_scorched_host(g: &Game, p: PlayerId) -> bool {
    g.players[p].alive && !g.player_is_crusade_host(p) && scorched_civ(g.d).is_some_and(|c| g.player_get_civilization_type(p) == Some(c))
}

/// Every living Scorched Host player with at least one city (player id order).
fn living_scorched_hosts(g: &Game) -> Vec<PlayerId> {
    g.player_ids().filter(|&p| is_scorched_host(g, p) && !g.players[p].cities.is_empty()).collect()
}

/// Card: The Falling of the Wings. After `p` arrives (the Scorched Host by the card, the Infernals
/// by the Armageddon counter, or the Mercurians by the Mercurian Gate): sets the mutual attitude
/// modifiers between the Scorched Host and the Infernals (-6), the Mercurians (-6), and the Clan
/// of Embers (+2). No war is forced.
pub fn scorched_diplomacy(g: &mut Game, p: PlayerId) {
    let d = g.d;
    let Some(scorched) = scorched_civ(d) else { return };
    let (infernal, mercurian, clan) = (infernal_civ(d), mercurian_civ(d), clan_civ(d));
    let civ = g.player_get_civilization_type(p);
    let pairs: &[(Option<CivilizationType>, i32)] = &[
        (infernal, SCORCHED_INFERNAL_ATTITUDE),
        (mercurian, SCORCHED_MERCURIAN_ATTITUDE),
        (clan, SCORCHED_CLAN_ATTITUDE),
    ];
    if civ == Some(scorched) {
        for q in g.player_ids() {
            if q == p || !g.players[q].alive || g.player_is_crusade_host(q) {
                continue;
            }
            let qciv = g.player_get_civilization_type(q);
            if let Some(&(_, delta)) = pairs.iter().find(|&&(other, _)| other.is_some() && qciv == other) {
                g.players[p].ai_attitude_extra[q] += delta;
                g.players[q].ai_attitude_extra[p] += delta;
            }
        }
    } else if let Some(&(_, delta)) = pairs.iter().find(|&&(other, _)| other.is_some() && civ == other) {
        for q in g.player_ids() {
            if q != p && is_scorched_host(g, q) {
                g.players[p].ai_attitude_extra[q] += delta;
                g.players[q].ai_attitude_extra[p] += delta;
            }
        }
    }
}

/// Ignites `FEATURE_FLAMES` on passable non-city land `plot` (does nothing on water, peaks,
/// impassable tiles, or cities). Returns true when Flames were placed.
pub fn ignite_flames(g: &mut Game, plot: PlotIdx) -> bool {
    let Some(flames) = g.d.ty::<FeatureType>("FEATURE_FLAMES") else { return false };
    if g.plot_is_water(plot)
        || g.plot_is_peak(plot)
        || g.plot_is_impassable(plot)
        || g.map.plots[plot].plot_city.is_some()
        || g.map.plots[plot].feature_type == Some(flames)
    {
        return false;
    }
    g.plot_set_feature_type(plot, Some(flames));
    true
}

/// Spawns `count` Cinder Angels in `host`'s capital (or first living city).
pub fn scorched_spawn_cinder_angels(g: &mut Game, host: PlayerId, count: usize) {
    if count == 0 || !g.players[host].alive {
        return;
    }
    let Some(cinder) = g.d.ty::<UnitType>("UNIT_CINDER_ANGEL") else { return };
    let cap = g
        .player_get_capital_city(host)
        .or_else(|| g.players[host].cities.iter().copied().find(|&c| g.cities.contains(c)));
    let Some(c) = cap else { return };
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    for _ in 0..count {
        g.player_init_unit(host, cinder, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
    }
    let turn = g.game_turn();
    let city_name = g.cities[c].name.clone();
    let noun = if count == 1 { "Cinder Angel rises" } else { "Cinder Angels rise" };
    g.log.msg(turn, Some(host), || format!("{count} {noun} from the Pyre in {city_name}."));
}

/// Card: The Falling of the Wings (The Pyre). Called from `ev_city_razed` while city `c` still
/// exists: every living Scorched Host with a city gains `max(1, pop / 3)` Cinder Angels in its
/// capital, `+1` extra if it was the razer, and `+1` per holy city destroyed; if the Scorched Host
/// was the razer, each destroyed holy city also raises the Armageddon counter by 2.
pub fn scorched_on_city_razed(g: &mut Game, c: CityId, razer: PlayerId) {
    let hosts = living_scorched_hosts(g);
    if hosts.is_empty() {
        return;
    }
    let pop = g.cities[c].population;
    let base = (pop / SCORCHED_PYRE_POP_DIVISOR).max(1) as usize;
    let holy_count = g.d.religions.keys().filter(|&r| g.get_holy_city(r) == Some(c)).count();
    let razer_is_host = is_scorched_host(g, razer);
    for host in hosts {
        let mut count = base + holy_count;
        if host == razer {
            count += 1;
        }
        scorched_spawn_cinder_angels(g, host, count);
    }
    if razer_is_host && holy_count > 0 {
        let change = world::counter_change_for_points(g, SCORCHED_HOLY_PURGE_COUNTER * holy_count as i32);
        if change != 0 {
            g.change_global_counter(change);
        }
    }
}

/// Card: The Falling of the Wings (Scorched Earth). Called after `player_disband` finishes razing
/// a city at `plot`: when the razer is the Scorched Host, ignites `FEATURE_FLAMES` on the ruins
/// and passable non-city adjacent land tiles.
pub fn scorched_after_raze(g: &mut Game, plot: PlotIdx, razer: PlayerId) {
    if !is_scorched_host(g, razer) {
        return;
    }
    for q in plots_within(g, plot, 1) {
        ignite_flames(g, q);
    }
}

/// Card: The Falling of the Wings (Scorched Earth). Called from `ev_unit_pillage`: when a Scorched
/// Host unit pillages a tile, ignites `FEATURE_FLAMES` there.
pub fn scorched_on_pillage(g: &mut Game, u: UnitId) {
    if !g.units.contains(u) {
        return;
    }
    let owner = g.units[u].owner;
    if !is_scorched_host(g, owner) {
        return;
    }
    if let Some(plot) = g.unit_plot_opt(u) {
        ignite_flames(g, plot);
    }
}

/// Card: The Falling of the Wings (Iconoclasm). Purges every religion from city `c` when owned by
/// the Scorched Host. Any purged holy city loses its holy status, spawns 1 Cinder Angel in the
/// Host's capital, and raises the Armageddon counter by 2.
pub fn scorched_purge_city_religions(g: &mut Game, c: CityId) {
    if !g.cities.contains(c) {
        return;
    }
    let owner = g.cities[c].owner;
    if !is_scorched_host(g, owner) {
        return;
    }
    let religions: Vec<ReligionType> = g.d.religions.keys().filter(|&r| g.cities[c].has_religion[r]).collect();
    if religions.is_empty() {
        return;
    }
    let mut holy_purged = 0usize;
    for r in religions {
        let was_holy = g.get_holy_city(r) == Some(c);
        if was_holy {
            g.set_holy_city(r, None, false);
            holy_purged += 1;
        }
        g.city_set_has_religion(c, r, false, true, true);
    }
    if holy_purged > 0 {
        let change = world::counter_change_for_points(g, SCORCHED_HOLY_PURGE_COUNTER * holy_purged as i32);
        if change != 0 {
            g.change_global_counter(change);
        }
        scorched_spawn_cinder_angels(g, owner, holy_purged);
    }
}

/// Card: The Falling of the Wings (The Pyre). Before a battle's victims are deleted
/// (`engagement/apply.rs`): counts per Scorched Host killer how many non-summoned enemy Demons or
/// Angels it killed. Returns `(host, count)` pairs in player id order.
pub fn scorched_battle_pyre(g: &Game, kills: impl Iterator<Item = (UnitId, UnitId)>) -> Vec<(PlayerId, usize)> {
    let (Some(demon), Some(angel)) = (g.d.ty::<PromotionType>("PROMOTION_DEMON"), g.d.ty::<PromotionType>("PROMOTION_ANGEL")) else {
        return Vec::new();
    };
    let mut counts: Vec<(PlayerId, usize)> = Vec::new();
    for (ku, vu) in kills {
        if !g.units.contains(ku) || !g.units.contains(vu) {
            continue;
        }
        let kp = g.units[ku].owner;
        if !is_scorched_host(g, kp) || g.units[vu].owner == kp {
            continue;
        }
        if g.units[vu].duration != 0 {
            continue;
        }
        if g.units[vu].has_promotion[demon] || g.units[vu].has_promotion[angel] {
            if let Some(entry) = counts.iter_mut().find(|(p, _)| *p == kp) {
                entry.1 += 1;
            } else {
                counts.push((kp, 1));
            }
        }
    }
    counts.sort_by_key(|&(p, _)| p);
    counts
}

/// Card: The Falling of the Wings. After a battle at `to` settles (`engagement/apply.rs`): spawns
/// the Pyre's Cinder Angels from [`scorched_battle_pyre`], and ignites `FEATURE_FLAMES` at `to`
/// when a Scorched Host player won the battle outside a city.
pub fn scorched_after_battle(g: &mut Game, pyre: &[(PlayerId, usize)], winning_owners: impl Iterator<Item = PlayerId>, to: PlotIdx, in_city: bool) {
    for &(host, count) in pyre {
        scorched_spawn_cinder_angels(g, host, count);
    }
    if !in_city && winning_owners.into_iter().any(|p| is_scorched_host(g, p)) {
        ignite_flames(g, to);
    }
}

/// The most tiles of the Republic of Ash's island: those within a squared distance of
/// [`ASH_ISLAND_REACH`] of its capital.
const ASH_ISLAND_REACH: i32 = 12;
/// An island this large is as good as a larger one: the nearest is taken.
const ASH_ISLAND_FULL: usize = 34;
/// Its bridge leads to a landmass at least one part in this many as large as the largest.
const ASH_MAINLAND_SHARE: i32 = 4;
/// The smallest island worth raising: room for a second city.
pub const ASH_ISLAND_MIN: usize = 18;

/// The island the Republic of Ash raises from the sea near `at`, its capital's plot first: empty water (no
/// owner, resource, improvement or ice) that touches no land. `None` without
/// [`ASH_ISLAND_MIN`] such tiles together.
fn ash_island(g: &Game, at: PlotIdx) -> Option<Vec<PlotIdx>> {
    let empty = |q: PlotIdx| {
        let pl = &g.map.plots[q];
        let (x, y) = g.map.xy(q);
        g.plot_is_water(q)
            && !pl.sea_ice
            && pl.owner.is_none()
            && pl.bonus_type.is_none()
            && pl.improvement_type.is_none()
            && !(-1..=1).any(|dx| (-1..=1).any(|dy| g.plot_xy(x, y, dx, dy).is_some_and(|n| !g.plot_is_water(n))))
    };
    let open: Vec<bool> = g.map.plot_ids().map(empty).collect();
    // The open water within reach of `c` and joined to it.
    let around = |c: PlotIdx| {
        let (x, y) = g.map.xy(c);
        let mut disk: Vec<PlotIdx> = Vec::new();
        for dx in -3..=3i32 {
            for dy in -3..=3i32 {
                if dx * dx + dy * dy <= ASH_ISLAND_REACH {
                    disk.extend(g.plot_xy(x, y, dx, dy).filter(|q| open[q.idx()]));
                }
            }
        }
        let mut out = vec![c];
        let mut i = 0;
        while i < out.len() {
            let from = out[i];
            for &q in &disk {
                if !out.contains(&q) && dist(g, from, q) == 1 {
                    out.push(q);
                }
            }
            i += 1;
        }
        out
    };
    let best = g
        .map
        .plot_ids()
        .filter(|&q| open[q.idx()])
        .map(|q| (Reverse(around(q).len().min(ASH_ISLAND_FULL)), dist(g, at, q), q))
        .min()?;
    (best.0 .0 >= ASH_ISLAND_MIN).then(|| around(best.2))
}

/// Raises the Republic of Ash's island near `at`: grassland, a quarter of it hills, joined by a bridge
/// one tile wide to the nearest large landmass (by way of water nobody owns or uses, when there is one).
/// The sites of the capital and of the cities its Settlers found there at once (no more than
/// [`SCORCHED_SETTLERS`]); `None` without the open sea for it.
fn raise_ash_island(g: &mut Game, at: PlotIdx) -> Option<Vec<PlotIdx>> {
    let island = ash_island(g, at)?;
    let site = island[0];
    // (Not a small island, which would leave it as cut off as before.)
    let tiles = |a: &AreaId| g.map.areas[*a].num_tiles;
    let mut major = g.major_landmasses();
    let largest = major.iter().map(tiles).max().unwrap_or(0);
    major.retain(|a| tiles(a) * ASH_MAINLAND_SHARE >= largest);
    let mut shores: Vec<(i32, PlotIdx)> = g
        .map
        .plot_ids()
        .filter(|&q| g.map.plots[q].area.is_some_and(|a| major.contains(&a)))
        .map(|q| (dist(g, site, q), q))
        .collect();
    shores.sort();
    let spoils = |b: &[PlotIdx]| b.iter().filter(|&&q| g.map.plots[q].owner.is_some() || g.map.plots[q].bonus_type.is_some()).count();
    let bridge = shores.iter().take(40).map(|&(_, q)| g.bridge_between(q, site, &island)).min_by_key(|b| (spoils(b), b.len())).unwrap_or_default();
    g.raise_island(&island, &bridge);
    for &q in &island[1..] {
        if g.soren_rand_num(4, "The Republic of Ash's island: hills") == 0 {
            g.plot_set_plot_type(q, PlotType::PLOT_HILLS, true);
        }
    }
    let shown: Vec<PlotIdx> = island.iter().chain(&bridge).copied().collect();
    g.reveal_to_everyone(&shown);
    let mut sites = vec![site];
    sites.extend(world::best_sites(g, &island, SCORCHED_SETTLERS, None, &[site]));
    Some(sites)
}

/// The Republic of Ash descends on an island it raises from the sea near `at` ([`raise_ash_island`]), or
/// without the room for one, on the free site nearest `at`. Its initial force is
/// sized for a field stack at AC 60. Sariel himself accounts for another five points
/// on the counter while alive. Returns Sariel, or `None` without a free site.
pub fn fire_scorched_host(g: &mut Game, at: PlotIdx) -> Option<UnitId> {
    let d = g.d;
    let scorched = scorched_civ(d)?;
    let island = raise_ash_island(g, at);
    let sites = island.clone().unwrap_or_else(|| nearest_free_sites(g, at, 1));
    let site = *sites.first()?;
    let mut b = Birth::wild(scorched, d.t("LEADER_SARIEL"));
    let mut cap = city(
        d,
        site,
        &["BUILDING_WALLS", "BUILDING_NATIONAL_ARMORY", "BUILDING_SIEGE_WORKSHOP"],
        &[
            "UNIT_CINDER_ANGEL", "UNIT_CINDER_ANGEL", "UNIT_CINDER_ANGEL", "UNIT_CINDER_ANGEL",
            "UNIT_NATIONAL_GUARD", "UNIT_NATIONAL_GUARD", "UNIT_NATIONAL_GUARD", "UNIT_NATIONAL_GUARD", "UNIT_NATIONAL_GUARD",
            "UNIT_FUSILIER", "UNIT_FUSILIER", "UNIT_FUSILIER", "UNIT_FUSILIER", "UNIT_FUSILIER", "UNIT_FUSILIER",
            "UNIT_GRENADIER", "UNIT_GRENADIER", "UNIT_VOLTIGEUR", "UNIT_VOLTIGEUR",
            "UNIT_PEOPLES_CANNON", "UNIT_PEOPLES_CANNON", "UNIT_PEOPLES_CANNON", "UNIT_WORKER", "UNIT_WORKER",
        ],
    );
    // On the island its Settlers have founded their cities: the AI, for which bare land is no site, disbanded them.
    for _ in sites.len()..=SCORCHED_SETTLERS {
        cap.units.push(NewUnit { unit: d.t("UNIT_SETTLER"), promotions: vec![d.t("PROMOTION_STARTING_SETTLER")] });
    }
    b.found = vec![cap];
    b.found.extend(sites[1..].iter().map(|&q| city(d, q, &["BUILDING_WALLS"], &[])));
    b.hero = Some(unit(d, "UNIT_SARIEL"));
    b.techs = birth_techs(d, b.civ);
    b.gold = SCORCHED_GOLD;
    b.alignment_attitude = Some((AlignmentType::ALIGNMENT_GOOD, SCORCHED_GOOD_ATTITUDE));
    let np = world::birth(g, &b);
    provision_cities(g, np, SCORCHED_CITY_POP);
    if let Some(&c) = g.players[np].cities.first() {
        g.city_set_population(c, SCORCHED_CAPITAL_POP);
        g.cities[c].food = g.cities[c].food.max(g.city_growth_threshold(c) / 2);
    }
    scorched_diplomacy(g, np);
    // Meteor impact: ignite Flames on unowned or newly claimed passable adjacent land with no rival units.
    for q in plots_within(g, site, 1) {
        if q == site {
            continue;
        }
        let pl = &g.map.plots[q];
        let safe_owner = pl.owner.is_none() || pl.owner == Some(np);
        let no_rivals = pl.units.iter().all(|&u| g.units[u].owner == np);
        if safe_owner && no_rivals {
            ignite_flames(g, q);
        }
    }
    let change = world::counter_change_for_points(g, SCORCHED_ARRIVAL_COUNTER);
    if change != 0 {
        g.change_global_counter(change);
    }
    let turn = g.game_turn();
    let xy = g.map.xy(site);
    g.log.msg_to_at(turn, Audience::Everyone, xy, crate::log::LogMark::City, || {
        format!("The sky splits in fire. Sariel proclaims the Republic of Ash{}.", if island.is_some() { " on an island risen from the sea" } else { "" })
    });
    let sariel = d.t::<UnitType>("UNIT_SARIEL");
    let hero = g.players[np].units.iter().copied().find(|&u| g.units[u].unit_type == sariel)?;
    g.sariel_escort(hero);
    Some(hero)
}
