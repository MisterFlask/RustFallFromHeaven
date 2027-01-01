//! Building effects the rules implement in code. FfH 0.41 gives a building's plain effects
//! (yields, happiness, defense, experience...) in the XML, which `production::building_value`
//! reads, and its special ones in Python, ported to Rust in `ffh_core::ffh` (`events.rs`):
//! the Warrens' copies, the Planar Gate's creatures, the Cave of Ancestors' experience... Those are
//! invisible in the data, so a building whose worth lies there was valued by its XML alone, often
//! 0 (FfH's own AI had the same blind spot: `CvCityAI::AI_buildingValue` sees them only through
//! `iAIWeight`, which is 0 for all of them). This table says what each such effect does, and
//! [`building_value`] values it on the generic scale (one hammer a turn is worth 150).
//!
//! An entry describes the rules' code, not a judgement of the building: when the code changes,
//! change its entry. Not covered:
//! the Asylum (11% Crazed: an Enraged unit, +20% attack and -20% defense, fights on its own; a
//! wash), buildings that only open a spell (Arena, Demon's Altar sacrifice, Drown: the spell's
//! logic decides when they are worth it), the Dwarven Vaults (set by the rules, never built: the
//! Khazad's finance keeps the gold for them), the barbarians' Dragon's Horde and the Grand
//! Menagerie (a human trophy).

use ffh_core::ffh::events::MERCURIAN_GATE_UNITS;
use ffh_core::ffh::planar_gate::PLANAR_GATE_SUMMONS;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// Which of our units an effect on units applies to.
#[derive(Copy, Clone, Debug)]
enum Units {
    /// Units with this promotion (a race, Golem, Demon...).
    Promotion(&'static str),
    /// Units of this unit combat.
    Combat(&'static str),
    /// Every unit with a unit combat.
    All,
}

/// How much experience an effect gives.
#[derive(Copy, Clone, Debug)]
enum Xp {
    Fixed(i32),
    /// One per type of mana the city has (Cave of Ancestors).
    PerMana,
}

#[derive(Copy, Clone, Debug)]
enum Effect {
    /// Every goblin finished in the city gets a free copy (Warrens: `events::warrens_copies`).
    Copy,
    /// Units finished in the city get experience, weighted in percent (a caster's levels open
    /// its spheres and its upgrade: twice a fighter's).
    Experience(Units, Xp, i32),
    /// Units finished in the city get a promotion with a chance in percent.
    Promotion(Units, i32),
    /// Every turn a chance to summon a creature for each of the city's buildings in
    /// `PLANAR_GATE_SUMMONS`, up to a limit per Planar Gate (`city_do_planar_gate`).
    PlanarGate,
    /// Works on the enemies next to the city (fire on the strongest stack, a copy of an attacker,
    /// our fallen back as demons, production from the dead): worth this much while the city is
    /// threatened; in a city near a rival civilization, half at war and a quarter at peace (an
    /// expert builds it on the border before the war comes); elsewhere a quarter at war, a tenth
    /// at peace.
    Siege(i32),
    /// With open borders to three players, every tech three of them know (`ev_eyes_and_ears_network`).
    OpenBordersTechs,
    /// When built, the land within the radius becomes this terrain (forest stays, jungle becomes
    /// forest, flames, flood plains and scrub go).
    Terrain(&'static str, i32),
    /// When built, our units with this promotion get Strong; so do those created later.
    StrongFor(&'static str),
    /// When built, all these units: for a new civilization on our team (the Mercurians), or
    /// ours, Held in the city (the Tower of the Elements' four guardians).
    FreeUnits(&'static [&'static str]),
    /// When built, a chance in percent of this unit appearing near the city for the barbarians.
    HostileSpawn(&'static str, i32),
}


/// Each building's effects in the rules' code (`ffh_core::ffh::events`).
const TABLE: [(&str, &[Effect]); 19] = [
    // ev_unit_built
    ("BUILDING_WARRENS", &[Effect::Copy]),
    ("BUILDING_CAVE_OF_ANCESTORS", &[Effect::Experience(Units::Combat("UNITCOMBAT_ADEPT"), Xp::PerMana, 200)]),
    ("BUILDING_BREWERY", &[Effect::Experience(Units::Promotion("PROMOTION_DWARF"), Xp::Fixed(2), 100)]),
    ("BUILDING_DEMONS_ALTAR", &[Effect::Experience(Units::Promotion("PROMOTION_DEMON"), Xp::Fixed(2), 100)]),
    ("BUILDING_CHANCEL_OF_GUARDIANS", &[Effect::Promotion(Units::All, 20)]),
    ("BUILDING_BLASTING_WORKSHOP", &[Effect::Promotion(Units::Promotion("PROMOTION_GOLEM"), 100)]),
    ("BUILDING_PALLENS_ENGINE", &[Effect::Promotion(Units::Promotion("PROMOTION_GOLEM"), 100)]),
    ("BUILDING_ADULARIA_CHAMBER", &[Effect::Promotion(Units::Promotion("PROMOTION_GOLEM"), 100)]),
    // ev_city_do_turn
    ("BUILDING_PLANAR_GATE", &[Effect::PlanarGate]),
    ("BUILDING_CITADEL_OF_LIGHT", &[Effect::Siege(600)]),
    ("BUILDING_HALL_OF_MIRRORS", &[Effect::Siege(450)]),
    ("BUILDING_EYES_AND_EARS_NETWORK", &[Effect::OpenBordersTechs]),
    // ev_building_built: the Mercurians join our team with these units (its `iAIWeight` of 300
    // was FfH's stand-in for them)
    ("BUILDING_MERCURIAN_GATE", &[Effect::FreeUnits(&MERCURIAN_GATE_UNITS)]),
    // ev_unit_killed
    ("BUILDING_SOUL_FORGE", &[Effect::Siege(300)]),
    ("BUILDING_MOKKAS_CAULDRON", &[Effect::Siege(200)]),
    // ev_building_built (and ev_unit_created for the towers' later units)
    ("BUILDING_TEMPLE_OF_THE_HAND", &[Effect::Terrain("TERRAIN_SNOW", 2)]),
    ("BUILDING_TOWER_OF_THE_ELEMENTS", &[Effect::StrongFor("PROMOTION_ELEMENTAL"), Effect::FreeUnits(&ffh_core::ffh::events::TOWER_OF_THE_ELEMENTS_GUARDIANS)]),
    ("BUILDING_TOWER_OF_NECROMANCY", &[Effect::StrongFor("PROMOTION_UNDEAD")]),
    ("BUILDING_INFERNAL_GRIMOIRE", &[Effect::HostileSpawn("UNIT_BALOR", ffh_core::ffh::events::INFERNAL_GRIMOIRE_BALOR_PERCENT)]),
];

/// One hammer a turn, on `building_value`'s scale (yield weight 15 x 10).
pub(crate) const HAMMER: i32 = 150;
/// The turns a free or summoned unit is taken to serve: a one-time unit is worth its hammers
/// spread over them.
pub(crate) const UNIT_LIFE: i32 = 50;
/// A free promotion, as a share of the unit's cost in percent (a first promotion takes 2
/// experience: Combat I is +10% strength, Defensive or Fire II more for the unit it suits).
const PROMOTION_WORTH: i32 = 15;

/// The table by building type (most have no effects), and the Planar Gate, named in the hot
/// path. Built once from the game data.
struct ByType {
    effects: IdxVec<BuildingType, Vec<Effect>>,
    gate: Option<BuildingType>,
}

fn by_type(d: &GameData) -> &'static ByType {
    static BY_TYPE: std::sync::OnceLock<ByType> = std::sync::OnceLock::new();
    BY_TYPE.get_or_init(|| {
        let mut effects = IdxVec::from_elem(Vec::new(), d.buildings.len());
        for &(name, list) in &TABLE {
            if let Some(b) = d.ty::<BuildingType>(name) {
                effects[b] = list.to_vec();
            }
        }
        ByType { effects, gate: d.ty::<BuildingType>("BUILDING_PLANAR_GATE") }
    })
}

/// What the effects the rules give building `b` in code are worth in city `c`, on
/// `production::building_value`'s scale; 0 for a building without any. Also the creature a
/// Planar Gate already in the city would summon for `b`.
pub fn building_value(g: &Game, c: CityId, b: BuildingType, threat: i32) -> i32 {
    let t = by_type(g.d);
    let gate_here = t.gate.filter(|&gate| gate != b && g.cities[c].num_real_building[gate] > 0);
    if t.effects[b].is_empty() && gate_here.is_none() {
        return 0;
    }
    let mut v: i32 = t.effects[b].iter().map(|&e| effect_value(g, c, b, e, threat)).sum();
    if gate_here.is_some() {
        v += summons_value(g, c, Some(b));
    }
    v
}

/// What a building that moves spell resistance (the Tower of Alteration: +20% for our units, -20%
/// for our enemies') is worth to `p`: half of a promotion for each fighting unit of ours while a
/// rival we have met has a caster, and for each caster of ours while we are at war with a
/// civilization. Half, as it counts only against spells.
pub(crate) fn spell_resistance_value(g: &Game, p: PlayerId, info: &BuildingInfo) -> i32 {
    let d = g.d;
    if info.global_resist_modify == 0 && info.global_resist_enemy_modify == 0 {
        return 0;
    }
    let worth = |u: UnitId| unit_hammers(d, &d.units[g.units[u].unit_type]) * HAMMER / UNIT_LIFE * PROMOTION_WORTH / 200;
    let team = g.players[p].team;
    let mut v = 0;
    let faces_casters = g.players.keys().any(|o| {
        let pl = &g.players[o];
        pl.alive && pl.team != team && !g.player_is_barbarian(o) && g.teams[team].has_met[pl.team] && pl.units.iter().any(|&u| crate::mana::is_caster(g, u))
    });
    if faces_casters {
        let ours: i32 = g.players[p].units.iter().filter(|&&u| d.units[g.units[u].unit_type].attack_rating() > 0).map(|&u| worth(u)).sum();
        v += ours * info.global_resist_modify / 20;
    }
    if crate::mana::at_civ_war(g, p) {
        let casters: i32 = g.players[p].units.iter().filter(|&&u| crate::mana::is_caster(g, u)).map(|&u| worth(u)).sum();
        v += casters * -info.global_resist_enemy_modify / 20;
    }
    v
}

fn effect_value(g: &Game, c: CityId, b: BuildingType, e: Effect, threat: i32) -> i32 {
    let d = g.d;
    let p = g.cities[c].owner;
    let prod = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(0);
    match e {
        // The copies double what the city puts into goblins: of the half of its production that
        // goes into units, the goblins' share of ours, at least half (with the Warrens the AI
        // trains more of them: `copied_here`). Ad hoc.
        Effect::Copy => prod * HAMMER / 2 * share(g, c, Units::Promotion("PROMOTION_GOBLIN")).max(50) / 100,
        // As `production::building_value` values free experience (`xp * prod.min(15) * 4`), for
        // the share of our units the effect applies to.
        Effect::Experience(units, xp, weight) => {
            let xp = match xp {
                Xp::Fixed(n) => n,
                Xp::PerMana => {
                    let mana = d.ty::<BonusClassType>("BONUSCLASS_MANA");
                    d.bonuses.keys().filter(|&x| mana.is_some() && d.bonuses[x].bonus_class_type == mana && g.city_has_bonus(c, x)).count() as i32
                }
            };
            xp * prod.min(15) * 4 * share(g, c, units) / 100 * weight / 100
        }
        // The hammers that go into such units (half the production) gain PROMOTION_WORTH.
        Effect::Promotion(units, chance) => prod * HAMMER / 2 * share(g, c, units) / 100 * PROMOTION_WORTH / 100 * chance / 100,
        Effect::PlanarGate => summons_value(g, c, None),
        Effect::Siege(value) => {
            let war = civ_war(g, p);
            if threat > 0 {
                value
            } else if frontier(g, c) {
                if war { value / 2 } else { value / 4 }
            } else if war {
                value / 4
            } else {
                value / 10
            }
        }
        Effect::OpenBordersTechs => open_borders_techs_value(g, p),
        Effect::Terrain(terrain, radius) => d.ty::<TerrainType>(terrain).map_or(0, |t| terrain_value(g, c, t, radius)),
        Effect::StrongFor(promotion) => {
            let Some(promo) = d.ty::<PromotionType>(promotion) else { return 0 };
            let strong = d.t::<PromotionType>("PROMOTION_STRONG");
            // Our units that gain it now, each worth a promotion over its life.
            let now: i32 = g.players[p]
                .units
                .iter()
                .filter(|&&u| g.units[u].has_promotion[promo] && !g.units[u].has_promotion[strong])
                .map(|&u| unit_hammers(d, &d.units[g.units[u].unit_type]) * HAMMER / UNIT_LIFE * PROMOTION_WORTH / 100)
                .sum();
            now + effect_value(g, c, b, Effect::Promotion(Units::Promotion(promotion), 100), threat)
        }
        Effect::FreeUnits(units) => units.iter().filter_map(|&n| d.ty::<UnitType>(n)).map(|u| unit_hammers(d, &d.units[u]) * HAMMER / UNIT_LIFE).sum(),
        // A barbarian of that strength near our city costs more than its hammers: twice them.
        Effect::HostileSpawn(unit, chance) => d.ty::<UnitType>(unit).map_or(0, |u| -2 * unit_hammers(d, &d.units[u]) * HAMMER / UNIT_LIFE * chance / 100),
    }
}

/// A unit's worth in hammers: its cost, or for a unit that cannot be trained (summons,
/// elementals) the larger of the cost of a trained unit of its strength (Axeman 4 for 60,
/// Champion 6 for 120: strength squared x 10 / 3) and the mean cost of the trained units of its
/// tier (a summoned caster is worth more than its strength).
fn unit_hammers(d: &GameData, info: &UnitInfo) -> i32 {
    static TIER_COST: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    if info.production_cost > 0 {
        return info.production_cost;
    }
    let tiers = TIER_COST.get_or_init(|| {
        let max = d.units.iter().map(|u| u.tier).max().unwrap_or(0).max(0) as usize;
        (0..=max)
            .map(|t| {
                let costs: Vec<i32> = d.units.iter().filter(|u| u.tier == t as i32 && u.production_cost > 0 && u.attack_rating() > 0).map(|u| u.production_cost).collect();
                if costs.is_empty() {
                    0
                } else {
                    costs.iter().sum::<i32>() / costs.len() as i32
                }
            })
            .collect()
    });
    let by_tier = usize::try_from(info.tier).ok().and_then(|t| tiers.get(t).copied()).unwrap_or(0);
    strength_hammers(info.attack_rating()).max(by_tier)
}

/// The cost in hammers of a trained unit of that attack or defense rating (40 for about 60, 60 for
/// 120).
pub(crate) fn strength_hammers(rating: i32) -> i32 {
    rating * rating / 30
}

/// (What is given by unit combat, experience and promotions, passes by the units without a career,
/// the golems.)
///
/// Does unit type `info` (of civilization `civ`'s line) come with what `units` covers? A race or a
/// kind is asked of fighting units only: the Mud Golem, a worker, makes no city a trainer of golems.
fn type_matches(d: &GameData, civ: CivilizationType, info: &UnitInfo, units: Units) -> bool {
    match units {
        Units::All => info.unit_combat_type.is_some(),
        Units::Combat(name) => d.ty::<UnitCombatType>(name).is_some_and(|c| info.unit_combat_type == Some(c) && !info.no_promotions),
        // A race comes with the civilization (`CvUnit::init`'s default race) or the unit.
        Units::Promotion(name) => d.ty::<PromotionType>(name).is_some_and(|pr| {
            info.attack_rating() > 0 && (info.free_promotions[pr] || (d.civilizations[civ].default_race == Some(pr) && info.domain_type == Some(DomainType::DOMAIN_LAND)))
        }),
    }
}

/// The share, in percent, of the units city `c` trains that `units` covers: the share of our
/// units (those with a unit combat or an attack) it covers, and in
/// a city that can train such units, that share times the cities over those that can (adepts come only from Mage Guild cities, so a guild
/// city trains most of them).
/// Does a unit of type `u` trained in city `c` come with a free copy (the Warrens' goblins)?
pub(crate) fn copied_here(g: &Game, c: CityId, u: UnitType) -> bool {
    let d = g.d;
    ffh_core::ffh::events::warrens_copies(d, u) && d.ty::<BuildingType>("BUILDING_WARRENS").is_some_and(|b| g.cities[c].num_real_building[b] > 0)
}

fn share(g: &Game, c: CityId, units: Units) -> i32 {
    let d = g.d;
    let p = g.cities[c].owner;
    let matches: Box<dyn Fn(UnitId) -> bool> = match units {
        Units::All => Box::new(|_| true),
        Units::Promotion(name) => {
            let Some(promo) = d.ty::<PromotionType>(name) else { return 0 };
            Box::new(move |u| g.units[u].has_promotion[promo])
        }
        Units::Combat(name) => {
            let Some(combat) = d.ty::<UnitCombatType>(name) else { return 0 };
            Box::new(move |u| g.unit_promotion_combat_type(u) == Some(combat))
        }
    };
    let (mut all, mut hit) = (0, 0);
    for &u in &g.players[p].units {
        if g.unit_get_unit_combat_type(u).is_some() || d.units[g.units[u].unit_type].attack_rating() > 0 {
            all += 1;
            hit += i32::from(matches(u));
        }
    }
    if all == 0 || hit == 0 {
        return 0;
    }
    let share = hit * 100 / all;
    if matches!(units, Units::All) {
        return share;
    }
    let Some(civ) = g.player_get_civilization_type(p) else { return share };
    let types: Vec<UnitType> = d
        .units
        .keys()
        .filter(|&u| g.player_offers_unit(p, u) && type_matches(d, civ, &d.units[u], units))
        .collect();
    let trains = |city: CityId| types.iter().any(|&u| g.city_offers_unit(city, u) && g.city_can_train(city, u, false, false, false, false));
    if !trains(c) {
        return share;
    }
    let cities = g.players[p].cities.len() as i32;
    let trainers = g.players[p].cities.iter().filter(|&&o| trains(o)).count() as i32;
    (share * cities / trainers.max(1)).min(100)
}

/// The share, in percent, of the units city `c` trains that are ships ([`share`]): none for an
/// owner without ships.
pub(crate) fn naval_share(g: &Game, c: CityId) -> i32 {
    share(g, c, Units::Combat("UNITCOMBAT_NAVAL"))
}

/// The share, in percent, of the units city `c` trains that are of unit combat `combat`
/// ([`share`]): none for an owner without such units.
pub(crate) fn combat_share(g: &Game, c: CityId, combat: UnitCombatType) -> i32 {
    share(g, c, Units::Combat(g.d.unit_combats[combat].base.type_.as_str()))
}

/// What a gate set to `unit` for good brings a turn: the unit's hammers as often as the gate
/// charges it, or, past the owner's limit, as often as one of the gate's share dies ([`UNIT_LIFE`]).
fn gate_income(g: &Game, p: PlayerId, unit: UnitType) -> i32 {
    let info = &g.d.units[unit];
    let worth = unit_hammers(g.d, info) * HAMMER;
    (worth * g.planar_gate_rate(p) / info.gate_charge.max(1)).min(worth * g.planar_gate_limit(p) / UNIT_LIFE)
}

/// What a Planar Gate in city `c` brings: its best creature's [`gate_income`], and half of what a
/// better one would add whose building the city can build now; or with `extra` what building
/// `extra` adds to a gate by its creature.
fn summons_value(g: &Game, c: CityId, extra: Option<BuildingType>) -> i32 {
    let d = g.d;
    let (mut now, mut soon, mut with) = (0, 0, 0);
    for (building, _, unit) in PLANAR_GATE_SUMMONS {
        let v = gate_income(g, g.cities[c].owner, d.t::<UnitType>(unit));
        match building.map(|b| d.t::<BuildingType>(b)) {
            Some(b) if g.city_num_building(c, b) <= 0 => {
                if extra == Some(b) {
                    with = v;
                } else if g.city_can_construct(c, b, false, false, false) {
                    soon = soon.max(v);
                }
            }
            _ => now = now.max(v),
        }
    }
    match extra {
        Some(_) => (with - now).max(0),
        None => now + (soon - now).max(0) / 2,
    }
}

/// The creature the gate of city `c` should call: the hammers of what it would call in the next
/// [`GATE_AHEAD`] turns within its share of the limit, less for a kind the owner already has, so
/// that an army gets some of each. The charge survives a change.
pub(crate) fn gate_creature(g: &Game, c: CityId) -> Option<UnitType> {
    let d = g.d;
    let p = g.cities[c].owner;
    PLANAR_GATE_SUMMONS
        .iter()
        .map(|&(_, class, unit)| (d.t::<UnitClassType>(class), d.t::<UnitType>(unit)))
        .filter(|&(_, u)| g.city_gate_creature_refusal(c, u).is_none())
        .max_by_key(|&(class, u)| {
            let info = &d.units[u];
            let calls_x100 = (100 * (g.cities[c].planar_gate.charge + GATE_AHEAD * g.planar_gate_rate(p)) / info.gate_charge.max(1)).min(100 * g.planar_gate_limit(p));
            (unit_hammers(d, info) * calls_x100 * 4 / (4 + g.players[p].unit_class_count[class]), std::cmp::Reverse(u))
        })
        .map(|(_, u)| u)
}

/// Turns ahead over which [`gate_creature`] compares the creatures.
const GATE_AHEAD: i32 = 25;

/// The distance within which a rival civilization's city makes ours a frontier city.
const FRONTIER: i32 = 8;

/// Is city `c` near a city of a civilization we have met (not ours, not the barbarians)?
fn frontier(g: &Game, c: CityId) -> bool {
    let p = g.cities[c].owner;
    let team = g.players[p].team;
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    g.player_ids().any(|o| {
        let ot = g.players[o].team;
        ot != team
            && g.players[o].alive
            && !g.player_is_barbarian(o)
            && g.teams[team].has_met[ot]
            && g.players[o].cities.iter().any(|&oc| g.plot_distance(x, y, g.cities[oc].x, g.cities[oc].y) <= FRONTIER)
    })
}

/// At war with a civilization (not the barbarians).
fn civ_war(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.teams.keys().any(|t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.at_war(team, t))
}

/// Eyes and Ears Network: with open borders to three players, the techs three of their teams
/// know (spread over [`UNIT_LIFE`] turns), and the ones they learn later (a quarter of our
/// research), scaled down while fewer than three have open borders with us.
fn open_borders_techs_value(g: &Game, p: PlayerId) -> i32 {
    let d = g.d;
    let team = g.players[p].team;
    let partners: Vec<TeamId> = g.player_ids().filter(|&o| o != p && g.players[o].alive && !g.player_is_crusade_host(o) && g.team_is_open_borders(team, g.players[o].team)).map(|o| g.players[o].team).collect();
    // One beaker a turn on the generic scale: commerce weight 9 x 10.
    let research = g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH).max(0);
    let n = (partners.len() as i32).min(3);
    let mut v = research * 90 / 4 * n / 3;
    if partners.len() >= 3 {
        let excluded = ["TECH_ARETE", "TECH_MIND_STAPLING", "TECH_HIDDEN_PATHS", "TECH_INFERNAL_PACT", "TECH_SEAFARING"];
        let beakers: i32 = d
            .techs
            .keys()
            .filter(|&t| !excluded.contains(&d.techs[t].base.type_.as_str()) && !g.team_is_has_tech(team, Some(t)))
            .filter(|&t| partners.iter().filter(|&&pt| g.team_is_has_tech(pt, Some(t))).count() >= 3)
            .map(|t| g.team_get_research_cost(team, t))
            .sum();
        v += beakers * 90 / UNIT_LIFE;
    }
    v
}

/// The yields the land within `radius` of city `c` gains (or loses) as terrain `to`, at half
/// weight (the city works some of it), on the generic yield weights
/// (`valuation::BUILDING_YIELD_WEIGHTS`: food 20, or 0 to a player that ignores food, production
/// 15, commerce 7, x 10). The features
/// follow `ev_building_built`'s Temple of the Hand: forest stays, jungle becomes forest, flames,
/// flood plains and scrub go.
fn terrain_value(g: &Game, c: CityId, to: TerrainType, radius: i32) -> i32 {
    let d = g.d;
    let p = g.cities[c].owner;
    let civ = g.player_get_civilization_type(p);
    let forest = d.ty::<FeatureType>("FEATURE_FOREST");
    let jungle = d.ty::<FeatureType>("FEATURE_JUNGLE");
    let removed: Vec<FeatureType> = ["FEATURE_FLAMES", "FEATURE_FLOOD_PLAINS", "FEATURE_SCRUB"].iter().filter_map(|&n| d.ty::<FeatureType>(n)).collect();
    // The terrain- and feature-dependent part of `CvPlot::calculateNatureYield`.
    let nature = |q: PlotIdx, t: TerrainType, f: Option<FeatureType>, y: usize| {
        let ti = &d.terrains[t];
        let fi = f.map(|f| &d.features[f]);
        let mut v = ti.yield_[y];
        if g.plot_is_river(q) {
            v += fi.map_or(ti.river_yield_change[y], |fi| fi.river_yield_change[y]);
        }
        if g.plot_is_hills(q) {
            v += fi.map_or(ti.hills_yield_change[y], |fi| fi.hills_yield_change[y]);
        }
        v += fi.map_or(0, |fi| fi.yield_change[y]);
        if civ.is_some() && civ == ti.civilization_yield_type {
            v += ti.civilization_yield_change[y];
        }
        v
    };
    let weight = crate::valuation::eaten_weights(g, p, crate::valuation::BUILDING_YIELD_WEIGHTS);
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let mut v = 0;
    for xx in x - radius..=x + radius {
        for yy in y - radius..=y + radius {
            let Some(q) = g.map.plot_xy(xx, yy) else { continue };
            if g.plot_is_water(q) || g.plot_is_peak(q) {
                continue;
            }
            let Some(from) = g.map.plots[q].terrain_type else { continue };
            let feature = g.map.plots[q].feature_type;
            let after = if feature.is_some() && feature == jungle {
                forest
            } else if feature.is_some_and(|f| removed.contains(&f)) {
                None
            } else {
                feature
            };
            for i in 0..YieldType::NUM {
                v += (nature(q, to, after, i) - nature(q, from, feature, i)) * weight[i] * 10 / 2;
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_names_a_building_and_its_types() {
        let d = ffh_data::global();
        for &(name, list) in &TABLE {
            assert!(d.ty::<BuildingType>(name).is_some(), "{name}");
            for &e in list {
                match e {
                    Effect::Experience(u, _, _) | Effect::Promotion(u, _) => match u {
                        Units::Promotion(n) => assert!(d.ty::<PromotionType>(n).is_some(), "{n}"),
                        Units::Combat(n) => assert!(d.ty::<UnitCombatType>(n).is_some(), "{n}"),
                        Units::All => {}
                    },
                    Effect::Terrain(t, _) => assert!(d.ty::<TerrainType>(t).is_some(), "{t}"),
                    Effect::StrongFor(n) => assert!(d.ty::<PromotionType>(n).is_some(), "{n}"),
                    Effect::FreeUnits(us) => us.iter().for_each(|n| assert!(d.ty::<UnitType>(n).is_some(), "{n}")),
                    Effect::HostileSpawn(n, _) => assert!(d.ty::<UnitType>(n).is_some(), "{n}"),
                    Effect::Copy | Effect::PlanarGate | Effect::Siege(_) | Effect::OpenBordersTechs => {}
                }
            }
        }
        for (b, c, u) in PLANAR_GATE_SUMMONS {
            assert!(b.is_none_or(|b| d.ty::<BuildingType>(b).is_some()) && d.ty::<UnitClassType>(c).is_some() && d.ty::<UnitType>(u).is_some(), "{u}");
        }
    }

    /// Grassland turned to snow loses only food: a loss to a city that eats, nothing to one whose
    /// owner ignores food.
    #[test]
    fn a_terrains_food_is_worth_nothing_to_a_player_that_ignores_food() {
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let c = g.player_init_city(PlayerId(0), 6, 5, true, true);
        let snow = g.d.t::<TerrainType>("TERRAIN_SNOW");
        assert!(terrain_value(&g, c, snow, 1) < 0);
        g.players[PlayerId(0)].ignore_food = true;
        assert_eq!(terrain_value(&g, c, snow, 1), 0);
    }

    /// The Luchuirp's golems have no career, and the golem workshops are for them: they count
    /// among the units a city trains (the Mud Golem, a worker, does not).
    #[test]
    fn a_golem_workshop_counts_the_golems() {
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_LUCHUIRP"]);
        let (d, p) = (g.d, PlayerId(0));
        let c = g.player_init_city(p, 6, 5, true, true);
        g.city_set_population(c, 3);
        crate::testkit::remove_guards(&mut g);
        let mut unit = |name: &str| g.player_init_unit(p, d.t::<UnitType>(name), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        for name in ["UNIT_WOOD_GOLEM", "UNIT_WOOD_GOLEM", "UNIT_WOOD_GOLEM", "UNIT_DWARVEN_SLINGER", "UNIT_MUD_GOLEM"] {
            unit(name);
        }
        assert!(d.units[d.t::<UnitType>("UNIT_WOOD_GOLEM")].no_promotions);
        assert_eq!(share(&g, c, Units::Combat("UNITCOMBAT_MELEE")), 0, "nothing given to melee units is given to them");
        assert_eq!(share(&g, c, Units::Promotion("PROMOTION_GOLEM")), 75, "three of the four that fight");
        assert!(building_value(&g, c, d.t::<BuildingType>("BUILDING_BLASTING_WORKSHOP"), 0) > 0);
    }

    /// The Infernal Grimoire costs its city twice a Balor's hammers at the 21% the rules roll.
    #[test]
    fn the_grimoires_balor_is_priced_at_its_chance() {
        let mut g = crate::testkit::one_landmass_game(41);
        let d = g.d;
        let c = g.player_init_city(PlayerId(0), 6, 5, true, true);
        let balor = d.units[d.t::<UnitType>("UNIT_BALOR")].production_cost;
        assert!(balor > 0);
        assert_eq!(building_value(&g, c, d.t::<BuildingType>("BUILDING_INFERNAL_GRIMOIRE"), 0), -2 * balor * HAMMER / UNIT_LIFE * 21 / 100);
    }

    #[test]
    fn summons_are_worth_their_strength() {
        let d = ffh_data::global();
        // Untrainable creatures: at least their strength's worth (Minotaur 8 -> 213 hammers), more
        // when their tier's trained units cost more; trained units by cost.
        let minotaur = &d.units[d.t::<UnitType>("UNIT_MINOTAUR")];
        assert!(unit_hammers(d, minotaur) >= 213, "{}", unit_hammers(d, minotaur));
        assert_eq!(unit_hammers(d, &d.units[d.t::<UnitType>("UNIT_AXEMAN")]), 60);
    }
}
