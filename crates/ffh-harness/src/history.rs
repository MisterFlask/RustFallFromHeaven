//! Invariants of the game's rules over a whole game (docs/AUDIT.md, "Invariants over many
//! games"): what can happen once happens once, what needs something had it, what is limited stays
//! within its limit.
//!
//! [`crate::check`] looks at one state, so it cannot see that something happened a second time or
//! that a trained unit lacked its technology. [`History`] remembers the state of the turn before.
//! A runner owns one, makes it after `game_init` and calls [`History::observe`] each time the
//! game turn has changed. [`Audit`] wraps it for a runner that lists every violation of a game
//! instead of stopping at the first.
//!
//! Everything here only reads the game: no draw from its RNG, no change of its state. What a
//! check cannot see is counted in its coverage ([`History::coverage`]), not passed over.
//!
//! A building or unit is judged by what was missing BOTH at the check before and now: the rules
//! test it in the middle of the turn, and a state religion adopted or a resource lost in between
//! would otherwise be reported as a broken rule.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::sync::{Arc, Mutex};

use ffh_core::data::*;
use ffh_core::deck::doom::{Doom, DoomState};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::telemetry::Obj;
use ffh_core::utils::{is_world_unit_class, is_world_wonder_class};

use crate::check::{violations, Violation};

// ---------------------------------------------------------------------------------------------
// The rules' own exceptions.

/// A civilization that arrives by an event of the game, and the leader it arrives under. Counted
/// only without a parent: a vassal formed at a capture and a faction of the Sundering are of the
/// civilization they came from, under another leader.
const ARRIVE_ONCE: [(&str, &str); 2] = [("CIVILIZATION_INFERNAL", "LEADER_HYBOREM"), ("CIVILIZATION_MERCURIANS", "LEADER_BASIUM")];

/// World unit classes the rules make again after the unit is gone, beside those of `abandon`
/// units (an abandoned unit is taken off the created count) and the religions' heroes (the Call
/// of the Faithful).
const MADE_AGAIN: [&str; 2] = [
    // Rebuild Barnaxus, from the Pieces he leaves.
    "UNITCLASS_BARNAXUS",
    // Call the Leviathan makes one when none lives.
    "UNITCLASS_LEVIATHAN",
];

/// Equipment that is one object, with the building it can also be: at most one in the world. The
/// lairs' equipment (`GoodyInfo::unit_class_type`: Healing Salve, Jade Torc, the potions, Rod of
/// Winds, Timor Mask) is found again and again. The Golden Hammer has no source in the game, and the
/// Scorched Staff only a random event's (Meteor), and those are off; both are listed so that a
/// second one would show.
const ONE_OBJECT: [(&str, Option<&str>); 17] = [
    ("PROMOTION_ATHAME", None),
    ("PROMOTION_BLACK_MIRROR", None),
    ("PROMOTION_CROWN_OF_AKHARIEN", Some("BUILDING_CROWN_OF_AKHARIEN")),
    ("PROMOTION_CROWN_OF_COMMAND", None),
    ("PROMOTION_DRAGONS_HORDE", Some("BUILDING_THE_DRAGONS_HORDE")),
    ("PROMOTION_EMPTY_BIER", None),
    ("PROMOTION_GELA", None),
    ("PROMOTION_GODSLAYER", None),
    ("PROMOTION_GOLDEN_HAMMER", None),
    ("PROMOTION_INFERNAL_GRIMOIRE", Some("BUILDING_INFERNAL_GRIMOIRE")),
    ("PROMOTION_NETHER_BLADE", None),
    ("PROMOTION_ORTHUSS_AXE", None),
    ("PROMOTION_PIECES_OF_BARNAXUS", None),
    ("PROMOTION_SCORCHED_STAFF", None),
    ("PROMOTION_STAFF_OF_SOULS", None),
    ("PROMOTION_SYLIVENS_PERFECT_LYRE", Some("BUILDING_SYLIVENS_PERFECT_LYRE")),
    ("PROMOTION_WAR", None),
];

/// Triggers the rules set off themselves, whenever their own cause happens: neither their
/// preconditions nor "once" is asked of them.
const RULES_TRIGGERS: [&str; 10] = [
    "EVENTTRIGGER_EXPLORE_LAIR_PORTAL",
    "EVENTTRIGGER_EXPLORE_LAIR_DEPTHS",
    "EVENTTRIGGER_EXPLORE_LAIR_DWARF_VS_LIZARDMEN",
    "EVENTTRIGGER_MAGNADINE_HIRE_UNITS",
    "EVENTTRIGGER_HYBOREMS_WHISPER",
    "EVENTTRIGGER_LETUM_FRIGUS",
    "EVENTTRIGGER_SAILORS_DIRGE_DEFEATED",
    "EVENTTRIGGER_GODSLAYER",
    "EVENTTRIGGER_TRAIT_INSANE",
    "EVENTTRIGGER_TRAIT_ADAPTIVE",
];

/// The tables above looked up in the game's data.
struct Rules {
    arrive_once: Vec<(CivilizationType, LeaderHeadType)>,
    made_again: BTreeSet<UnitClassType>,
    one_object: Vec<(PromotionType, Option<BuildingType>)>,
    rules_triggers: BTreeSet<EventTriggerType>,
    world_units: Vec<UnitClassType>,
    world_wonders: Vec<BuildingClassType>,
}

impl Rules {
    fn new(d: &GameData) -> Rules {
        let mut made_again: BTreeSet<UnitClassType> = MADE_AGAIN.iter().filter_map(|n| d.ty::<UnitClassType>(n)).collect();
        for u in d.units.keys() {
            let info = &d.units[u];
            // (Equipment lies on the ground and is held in turn: `one_object` counts it.)
            if info.abandon || info.equipment_promotion.is_some() {
                made_again.extend(info.unit_class_type);
            }
        }
        for r in d.religions.keys() {
            made_again.extend(d.religions[r].religion_hero1);
            made_again.extend(d.religions[r].religion_hero2);
        }
        Rules {
            arrive_once: ARRIVE_ONCE.iter().filter_map(|&(c, l)| Some((d.ty::<CivilizationType>(c)?, d.ty::<LeaderHeadType>(l)?))).collect(),
            made_again,
            one_object: ONE_OBJECT.iter().filter_map(|&(p, b)| Some((d.ty::<PromotionType>(p)?, b.and_then(|b| d.ty::<BuildingType>(b))))).collect(),
            rules_triggers: RULES_TRIGGERS.iter().filter_map(|n| d.ty::<EventTriggerType>(n)).collect(),
            world_units: d.unit_classes.keys().filter(|&k| is_world_unit_class(d, k)).collect(),
            world_wonders: d.building_classes.keys().filter(|&k| is_world_wonder_class(d, k)).collect(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The state remembered from one check to the next.

struct PlayerWas {
    alive: bool,
    ever_alive: bool,
    state_religion: Option<ReligionType>,
    triggers: Vec<EventTriggerType>,
    /// Per trigger, the preconditions the player did not meet ([`trigger_unmet`]).
    trigger_unmet: Vec<u8>,
    /// The id its next firing of a trigger takes.
    next_triggered: u32,
}

struct CityWas {
    owner: PlayerId,
    /// Its founder's civilization.
    civ: Option<CivilizationType>,
    /// Buildings and units in its queue, each with what it lacked then.
    buildings: Vec<(BuildingType, Vec<String>)>,
    units: Vec<(UnitType, Vec<String>)>,
    real: IdxVec<BuildingType, i32>,
}

struct Snapshot {
    turn: i32,
    next_unit: UnitId,
    units: BTreeMap<UnitId, (UnitType, PlayerId)>,
    /// `abandon` units whose owner did not hold their religion or civic.
    faithless: BTreeSet<UnitId>,
    /// World unit classes with a unit alive or a hero recovering, and the types of the dead
    /// Resurrection can bring back.
    world_present: BTreeSet<UnitClassType>,
    raisable: BTreeSet<UnitType>,
    cities: BTreeMap<CityId, CityWas>,
    players: Vec<PlayerWas>,
    religion_founded: IdxVec<ReligionType, i32>,
    projects: IdxVec<ProjectType, i32>,
    event_triggered: IdxVec<EventTriggerType, bool>,
    doom: Doom,
    reached: bool,
    began: Option<i32>,
    hyborem_done: bool,
    counter: i32,
    max_counter: i32,
    /// The game has been won (or ended without a winner).
    decided: bool,
    /// The living teams that are vassals.
    vassals: BTreeSet<TeamId>,
}

impl Snapshot {
    fn take(g: &Game, rules: &Rules) -> Snapshot {
        let d = g.d;
        let mut units = BTreeMap::new();
        let mut faithless = BTreeSet::new();
        for (u, unit) in g.units.iter() {
            units.insert(u, (unit.unit_type, unit.owner));
            if !keeps_faith(g, u) {
                faithless.insert(u);
            }
        }
        let mut cities = BTreeMap::new();
        for (c, city) in g.cities.iter() {
            let mut was = CityWas { owner: city.owner, civ: city.civ, buildings: Vec::new(), units: Vec::new(), real: city.num_real_building.clone() };
            for o in &city.order_queue {
                if o.order_type == OrderType::ORDER_CONSTRUCT {
                    if let Some(b) = opt_from_i32::<BuildingType>(o.data1) {
                        was.buildings.push((b, building_unmet(g, c, b)));
                    }
                } else if o.order_type == OrderType::ORDER_TRAIN {
                    if let Some(t) = opt_from_i32::<UnitType>(o.data1) {
                        was.units.push((t, unit_unmet(g, c, t)));
                    }
                }
            }
            cities.insert(c, was);
        }
        let players = g
            .player_ids()
            .map(|p| {
                let pl = &g.players[p];
                PlayerWas {
                    alive: pl.alive,
                    ever_alive: pl.ever_alive,
                    state_religion: g.player_get_state_religion(p),
                    triggers: pl.triggers_fired.clone(),
                    trigger_unmet: d.event_triggers.keys().map(|t| trigger_unmet(g, p, t)).collect(),
                    next_triggered: pl.next_triggered_id,
                }
            })
            .collect();
        Snapshot {
            turn: g.game_turn(),
            next_unit: g.units.next_id(),
            units,
            faithless,
            world_present: world_present(g, rules),
            raisable: g.player_ids().flat_map(|p| g.players[p].fallen.iter().map(|r| r.unit_type)).collect(),
            cities,
            players,
            religion_founded: g.religion_game_turn_founded.clone(),
            projects: g.project_created_count.clone(),
            event_triggered: g.event_triggered.clone(),
            doom: g.doom.clone(),
            reached: g.armageddon.reached,
            began: g.armageddon.began,
            hyborem_done: g.armageddon.hyborem_done,
            counter: g.global_counter,
            max_counter: g.max_global_counter,
            decided: g.victory.is_some(),
            vassals: g.team_ids().filter(|&t| g.team_is_alive(t) && g.team_is_a_vassal(t)).collect(),
        }
    }
}

/// The world unit classes with a permanent unit alive or a hero recovering from its death. One
/// killed and waiting to be removed counts: a unit captured or converted is such a unit and a new
/// one for a moment, and it was never gone.
fn world_present(g: &Game, rules: &Rules) -> BTreeSet<UnitClassType> {
    let d = g.d;
    let mut out = BTreeSet::new();
    for (_, unit) in g.units.iter() {
        if unit.duration == 0 && !unit.battle_summon {
            out.extend(d.units[unit.unit_type].unit_class_type);
        }
    }
    for p in g.player_ids() {
        for r in &g.players[p].recovering {
            out.extend(d.units[r.unit_type].unit_class_type);
        }
    }
    out.retain(|k| rules.world_units.contains(k));
    out
}

/// Unit `u` is neither a summon, an illusion (`duration`), a battle's summon nor already killed
/// and waiting to be removed.
fn is_permanent(g: &Game, u: UnitId) -> bool {
    let unit = &g.units[u];
    unit.duration == 0 && !unit.battle_summon && !unit.death_delay
}

// ---------------------------------------------------------------------------------------------
// What a building, a unit or a trigger lacks, read from the data and the state (not from the
// rules' own `can` functions, which would agree with themselves).

/// What `building` lacks in city `c`. Not judged: the limits of its class (`national-wonder`,
/// `world-wonder`), its place (coast, river, landmass), the counts of other buildings, and the
/// building's own Python-side requirement.
fn building_unmet(g: &Game, c: CityId, building: BuildingType) -> Vec<String> {
    let d = g.d;
    let info = &d.buildings[building];
    let city = &g.cities[c];
    let owner = city.owner;
    let team = g.players[owner].team;
    let mut why = Vec::new();
    let mut techs: Vec<TechType> = info.prereq_and_tech.into_iter().collect();
    techs.extend(info.prereq_and_techs.iter().flatten().copied());
    techs.extend(info.special_building_type.and_then(|s| d.special_buildings[s].tech_prereq));
    for t in techs {
        if !g.teams[team].has_tech[t] {
            why.push(format!("needs {}", d.type_name(t)));
        }
    }
    let state = g.player_get_state_religion(owner);
    if info.state_religion.is_some_and(|r| state != Some(r)) {
        why.push(format!("needs the state religion {}", name(d, info.state_religion)));
    }
    if info.is_state_religion && !state.is_some_and(|r| city.has_religion[r]) {
        why.push("needs the state religion in the city".to_string());
    }
    if info.prereq_religion.is_some_and(|r| !city.has_religion[r]) {
        why.push(format!("needs {} in the city", name(d, info.prereq_religion)));
    }
    if info.holy_city.is_some_and(|r| !g.city_is_holy_city(c, r)) {
        why.push(format!("needs the holy city of {}", name(d, info.holy_city)));
    }
    if info.prereq_and_bonus.is_some_and(|b| !g.city_has_bonus(c, b)) {
        why.push(format!("needs {}", name(d, info.prereq_and_bonus)));
    }
    let any: Vec<BonusType> = info.prereq_or_bonuses.iter().flatten().copied().collect();
    let have = any.iter().filter(|&&b| g.city_has_bonus(c, b)).count() as i32;
    if !any.is_empty() && have < info.prereq_or_bonuses_needed {
        why.push(format!("needs {} of its resources, has {have}", info.prereq_or_bonuses_needed));
    }
    if info.prereq_trait.is_some_and(|t| !g.city_has_trait(c, t)) {
        why.push(format!("needs {}", name(d, info.prereq_trait)));
    }
    let civ = g.city_civilization_type(c);
    if info.prereq_civ.is_some_and(|v| v != civ) {
        why.push(format!("needs {}", name(d, info.prereq_civ)));
    }
    for &k in &info.exclusive_with {
        if g.city_is_has_building_class(c, k) {
            why.push(format!("cannot stand with {}", d.type_name(k)));
        }
    }
    for k in d.building_classes.keys() {
        if info.building_class_needed_in_city[k] {
            if let Some(b) = d.civ_building(civ, k) {
                if g.city_num_building(c, b) == 0 {
                    why.push(format!("needs {} in the city", d.type_name(b)));
                }
            }
        }
    }
    if let Some(k) = info.building_class_type {
        if d.civ_building(civ, k) != Some(building) {
            why.push(format!("is not {}'s building of its class", d.type_name(civ)));
        }
    }
    why
}

/// What `unit` lacks to be trained in city `c`. Not judged: the limits of its class
/// (`world-unit`, `national-unit`), the training building (`prereq_building_class`: cities share
/// their training sources), the upgrades that replace it, and its Python-side requirement.
fn unit_unmet(g: &Game, c: CityId, unit: UnitType) -> Vec<String> {
    let d = g.d;
    let info = &d.units[unit];
    let city = &g.cities[c];
    let owner = city.owner;
    let team = g.players[owner].team;
    let mut why = Vec::new();
    let mut techs: Vec<TechType> = info.prereq_and_tech.into_iter().collect();
    techs.extend(info.prereq_and_techs.iter().copied());
    for t in techs {
        if !g.teams[team].has_tech[t] {
            why.push(format!("needs {}", d.type_name(t)));
        }
    }
    if info.min_level > 0 {
        why.push(format!("needs level {}: it is only upgraded to", info.min_level));
    }
    if info.state_religion.is_some_and(|r| g.player_get_state_religion(owner) != Some(r)) {
        why.push(format!("needs the state religion {}", name(d, info.state_religion)));
    }
    if info.prereq_religion.is_some_and(|r| !city.has_religion[r]) {
        why.push(format!("needs {} in the city", name(d, info.prereq_religion)));
    }
    if info.holy_city.is_some_and(|r| !g.city_is_holy_city(c, r)) {
        why.push(format!("needs the holy city of {}", name(d, info.holy_city)));
    }
    why.extend(unit_resources_unmet(g, c, unit));
    if info.prereq_civic.is_some_and(|v| !g.players[owner].civics.iter().any(|&have| have == Some(v))) {
        why.push(format!("needs {}", name(d, info.prereq_civic)));
    }
    if info.prereq_alignment.is_some_and(|a| g.players[owner].alignment != Some(a)) {
        why.push(format!("needs {}", name(d, info.prereq_alignment)));
    }
    // (Golems of the Earthmother waives the counter of the Mithril Golem.)
    if g.get_global_counter() < info.prereq_global_counter && !g.player_earthmother_golem(owner, unit) {
        why.push(format!("needs the Armageddon Counter at {}", info.prereq_global_counter));
    }
    // (Barbarian cities train without the building; a civic or trait waives special buildings.)
    if let Some(b) = info.prereq_building {
        let waived = g.player_is_barbarian(owner) || d.buildings[b].special_building_type.is_some_and(|s| g.player_is_special_building_not_required(owner, s));
        if !waived && g.city_num_building(c, b) == 0 {
            why.push(format!("needs {} in the city", d.type_name(b)));
        }
    }
    // The Gilded Legion's city trains the units of the civilization it chose.
    if g.city_legion_unit_civ(c, unit).is_none() {
        let civ = g.city_civilization_type(c);
        if info.prereq_civ.is_some_and(|v| v != civ) {
            why.push(format!("needs {}", name(d, info.prereq_civ)));
        }
        if let Some(k) = info.unit_class_type {
            let own = d.civ_unit(civ, k) == Some(unit) || g.player_get_civilization_type(owner).is_some_and(|v| d.civ_unit(v, k) == Some(unit));
            if !own {
                why.push(format!("is not {}'s unit of its class", d.type_name(civ)));
            }
        }
    }
    why
}

/// The resources `unit` lacks in city `c`: the part of [`unit_unmet`] that a trained unit's
/// telemetry line answers for the moment of training.
fn unit_resources_unmet(g: &Game, c: CityId, unit: UnitType) -> Vec<String> {
    let d = g.d;
    let info = &d.units[unit];
    let mut why = Vec::new();
    if info.prereq_and_bonus.is_some_and(|b| !g.city_has_bonus(c, b)) {
        why.push(format!("needs {}", name(d, info.prereq_and_bonus)));
    }
    if !info.prereq_or_bonuses.is_empty() && !info.prereq_or_bonuses.iter().any(|&b| g.city_has_bonus(c, b)) {
        why.push("needs one of its resources".to_string());
    }
    // A building that trains units of its own (the Beast Market) asks its own resource.
    if let Some(b) = g.city_train_unit_entry(c, unit).and_then(|e| e.bonus) {
        if !g.city_has_bonus(c, b) {
            why.push(format!("needs {}", d.type_name(b)));
        }
    }
    why
}

/// Whether unit `u`'s owner (a lent unit's lender) has the civic and state religion without which
/// an `abandon` unit leaves (`unit_do_turn`; the barbarians and illusions are exempt, and anarchy excuses the
/// civic).
fn keeps_faith(g: &Game, u: UnitId) -> bool {
    let unit = &g.units[u];
    let info = &g.d.units[unit.unit_type];
    if !info.abandon || unit.death_delay || g.unit_is_barbarian(u) || unit.has_promotion[g.d.t::<PromotionType>("PROMOTION_ILLUSION")] {
        return true;
    }
    // (A lent unit answers to its lender, docs/CRUSADE.md, "Lending".)
    let owner = unit.lent.as_ref().map_or(unit.owner, |l| l.lender);
    let civic = info.prereq_civic.map_or(true, |v| g.player_is_anarchy(owner) || g.players[owner].civics.iter().any(|&have| have == Some(v)));
    let religion = info.state_religion.map_or(true, |r| g.player_get_state_religion(owner) == Some(r));
    civic && religion
}

/// The names of the bits of [`trigger_unmet`].
const TRIGGER_NEEDS: [&str; 8] = ["its technologies", "being still in its time (it holds an obsoleting technology)", "its civic", "its alignment", "its trait", "its leader", "the Armageddon Counter", "an earlier event"];

/// What player `p` lacks for random event trigger `t`, a bit each ([`TRIGGER_NEEDS`]). Not judged:
/// the counts of cities, units, buildings and tiles, the treasury, attitudes, and the trigger's
/// Python-side condition.
fn trigger_unmet(g: &Game, p: PlayerId, t: EventTriggerType) -> u8 {
    let info = &g.d.event_triggers[t];
    let pl = &g.players[p];
    let has = |x: TechType| g.teams[pl.team].has_tech[x];
    let unmet = [
        !info.prereq_and_techs.iter().all(|&x| has(x)) || (!info.prereq_or_techs.is_empty() && !info.prereq_or_techs.iter().any(|&x| has(x))),
        info.obsolete_techs.iter().any(|&x| has(x)),
        info.civic.is_some_and(|v| !pl.civics.iter().any(|&have| have == Some(v))),
        info.prereq_alignment.is_some_and(|a| pl.alignment != Some(a)),
        info.prereq_trait.is_some_and(|x| !pl.traits[x]),
        info.prereq_leader.is_some_and(|l| g.player_get_leader_type(p) != Some(l)),
        // (The highest the counter has been: it may have fallen since the trigger fired.)
        g.get_max_global_counter() < info.prereq_global_counter,
        info.prereq_events.iter().any(|e| !pl.events_occured.contains_key(e)),
    ];
    unmet.iter().enumerate().filter(|(_, x)| **x).fold(0u8, |bits, (i, _)| bits | (1 << i))
}

fn trigger_needs(bits: u8) -> String {
    TRIGGER_NEEDS.iter().enumerate().filter(|(i, _)| (bits >> *i) & 1 == 1).map(|(_, n)| *n).collect::<Vec<_>>().join(", ")
}

/// The type name of an optional id (`NONE` without one).
fn name<T: InfoId>(d: &GameData, x: Option<T>) -> &str {
    x.map_or("NONE", |x| d.type_name(x))
}

/// Player `p` for a message: its slot and civilization.
fn who(g: &Game, p: PlayerId) -> String {
    format!("player {} ({})", p.0, name(g.d, g.player_get_civilization_type(p)))
}

/// The reasons in both lists.
fn both(before: &[String], now: &[String]) -> Vec<String> {
    before.iter().filter(|x| now.contains(x)).cloned().collect()
}

// ---------------------------------------------------------------------------------------------
// The checks.

/// What a check found, and what it looked at.
struct Found {
    turn: i32,
    list: Vec<Violation>,
    coverage: BTreeMap<&'static str, u64>,
}

impl Found {
    fn add(&mut self, kind: &'static str, player: Option<PlayerId>, detail: String) {
        self.list.push(Violation { kind, turn: self.turn, player, detail });
    }

    fn count(&mut self, what: &'static str, n: usize) {
        *self.coverage.entry(what).or_insert(0) += n as u64;
    }
}

/// The checks that need the turn before (the module comment).
pub struct History {
    rules: Rules,
    prev: Snapshot,
    /// World unit classes ever seen alive.
    world_seen: BTreeSet<UnitClassType>,
    coverage: BTreeMap<&'static str, u64>,
}

impl History {
    /// Starts watching `g`, as it is now.
    pub fn new(g: &Game) -> History {
        let rules = Rules::new(g.d);
        let prev = Snapshot::take(g, &rules);
        let world_seen = prev.world_present.clone();
        History { rules, prev, world_seen, coverage: BTreeMap::new() }
    }

    /// The game turn of the last look.
    pub fn turn(&self) -> i32 {
        self.prev.turn
    }

    /// How many things of each sort were judged, and how many were passed over (`skipped: ...`).
    pub fn coverage(&self) -> &BTreeMap<&'static str, u64> {
        &self.coverage
    }

    /// Checks `g` against the look before, once a game turn. `actions`: the telemetry's `cast`,
    /// `project` and `trained` lines since then ([`ActionTap`]); without them spells and the
    /// requirements of projects and units are not judged.
    pub fn observe(&mut self, g: &Game, actions: &[String]) -> Vec<Violation> {
        let mut f = Found { turn: g.game_turn(), list: Vec::new(), coverage: std::mem::take(&mut self.coverage) };
        let now = Snapshot::take(g, &self.rules);
        players_and_leaders(g, &self.rules, &self.prev, &mut f);
        dead_own_nothing(g, &self.prev, &mut f);
        class_counts(g, &mut f);
        ranges(g, &mut f);
        world_units(g, &self.rules, &self.prev, &self.world_seen, &mut f);
        equipment(g, &self.rules, &mut f);
        wonders_and_projects(g, &self.rules, &self.prev, &mut f);
        buildings_completed(g, &self.prev, &mut f);
        units_trained(g, &self.prev, actions, &mut f);
        abandoned_units(g, &self.prev, &now, &mut f);
        religions(g, &self.prev, &mut f);
        armageddon(g, &self.prev, &mut f);
        vassal_winner(g, &self.prev, &mut f);
        triggers(g, &self.rules, &self.prev, &now, &mut f);
        spell_records(g, &mut f);
        for line in actions {
            action(g, &self.prev, line, &mut f);
        }
        f.count("turns", 1);
        self.world_seen.extend(now.world_present.iter().copied());
        self.prev = now;
        self.coverage = f.coverage;
        f.list
    }
}

/// `unique-civ`: the Infernals and the Mercurians arrive once a game, whatever brings them (the
/// Armageddon Counter, the Mercurian Gate); reported when the second comes.
/// `unique-leader`: a player added during the game never takes a leader some player has or had.
///
/// One second arrival is a rule: Carcosa rises for the Infernals, "created if none" live
/// (docs/ARMAGEDDON_ENDING.md), so it brings new ones where the first have been destroyed.
fn players_and_leaders(g: &Game, rules: &Rules, prev: &Snapshot, f: &mut Found) {
    let d = g.d;
    let is_new = |p: PlayerId| g.players[p].ever_alive && !prev.players.get(p.idx()).is_some_and(|was| was.ever_alive);
    let carcosa_rose = prev.began.is_none() && g.armageddon.began.is_some();
    for &(civ, leader) in &rules.arrive_once {
        let came: Vec<PlayerId> = g
            .player_ids()
            .filter(|&p| {
                let pl = &g.players[p];
                pl.ever_alive && pl.parent.is_none() && g.player_get_civilization_type(p) == Some(civ) && g.player_get_leader_type(p) == Some(leader)
            })
            .collect();
        let (new, old): (Vec<PlayerId>, Vec<PlayerId>) = came.iter().copied().partition(|&p| is_new(p));
        if new.is_empty() || came.len() < 2 {
            continue;
        }
        if carcosa_rose && new.len() == 1 && old.iter().all(|p| !prev.players[p.idx()].alive) {
            f.count("skipped: Carcosa's Infernals, the first being gone", 1);
        } else {
            let slots: Vec<String> = came.iter().map(|p| format!("{}{}", p.0, if g.players[*p].alive { "" } else { " (dead)" })).collect();
            f.add("unique-civ", None, format!("{} arrived {} times: players {}", d.type_name(civ), came.len(), slots.join(", ")));
        }
    }
    for p in g.player_ids() {
        // (A crusade's Host slot is led by a general of the crusade, not by a civilization's
        // leader of its own.)
        if !is_new(p) || g.player_is_host_slot(p) || g.player_is_barbarian(p) {
            continue;
        }
        f.count("players added", 1);
        let Some(leader) = g.player_get_leader_type(p) else { continue };
        // (Reported above.)
        if rules.arrive_once.iter().any(|&(_, l)| l == leader) {
            continue;
        }
        for q in g.player_ids() {
            if q != p && g.players[q].ever_alive && !g.player_is_host_slot(q) && g.player_get_leader_type(q) == Some(leader) {
                f.add("unique-leader", Some(p), format!("{} is led by {}, as {} is or was", who(g, p), d.type_name(leader), who(g, q)));
            }
        }
    }
}

/// `dead-player`: a player that is not alive has no unit, city, army, deal or tile. Tiles and
/// armies are asked only of one that was dead at the look before too: the map lets go of a dead
/// player's tiles in the turn that follows its death (its armies go at the death itself).
fn dead_own_nothing(g: &Game, prev: &Snapshot, f: &mut Found) {
    let n = g.num_players();
    let mut tiles = vec![0usize; n];
    for plot in g.map.plots.iter() {
        if let Some(p) = plot.owner {
            tiles[p.idx()] += 1;
        }
    }
    let mut deals = vec![0usize; n];
    for (_, deal) in g.deals.iter() {
        deals[deal.first_player.idx()] += 1;
        deals[deal.second_player.idx()] += 1;
    }
    for p in g.player_ids() {
        let pl = &g.players[p];
        if pl.alive {
            continue;
        }
        let long_dead = prev.players.get(p.idx()).is_some_and(|was| !was.alive);
        for (what, count, at_once) in
            [("units", pl.units.len(), true), ("cities", pl.cities.len(), true), ("deals", deals[p.idx()], true), ("armies", pl.armies.len(), false), ("tiles", tiles[p.idx()], false)]
        {
            if count > 0 && (at_once || long_dead) {
                f.add("dead-player", Some(p), format!("{} is dead and has {count} {what}", who(g, p)));
            }
        }
    }
}

/// `class-count`: the players' and teams' counts of units and buildings by class, which the class
/// limits read, equal a recount.
fn class_counts(g: &Game, f: &mut Found) {
    let d = g.d;
    let n = g.num_players();
    let mut units = vec![vec![0i32; d.unit_classes.len()]; n];
    for (_, unit) in g.units.iter() {
        if let Some(k) = d.units[unit.unit_type].unit_class_type {
            units[unit.owner.idx()][k.idx()] += 1;
        }
    }
    let mut buildings = vec![vec![0i32; d.building_classes.len()]; n];
    for (c, city) in g.cities.iter() {
        for b in d.buildings.keys() {
            if let Some(k) = d.buildings[b].building_class_type {
                buildings[city.owner.idx()][k.idx()] += g.city_num_building(c, b);
            }
        }
    }
    for p in g.player_ids() {
        let pl = &g.players[p];
        for k in d.unit_classes.keys() {
            let (have, want) = (pl.unit_class_count[k], units[p.idx()][k.idx()]);
            if have != want {
                f.add("class-count", Some(p), format!("{} counts {have} of {}, has {want}", who(g, p), d.type_name(k)));
            }
        }
        for k in d.building_classes.keys() {
            let (have, want) = (pl.building_class_count[k], buildings[p.idx()][k.idx()]);
            if have != want {
                f.add("class-count", Some(p), format!("{} counts {have} of {}, has {want}", who(g, p), d.type_name(k)));
            }
        }
    }
    for t in g.team_ids() {
        let members: Vec<usize> = g.player_ids().filter(|&p| g.players[p].team == t).map(|p| p.idx()).collect();
        // (A permanent alliance leaves the joined team without players, its counts as they were.)
        if members.is_empty() {
            continue;
        }
        for k in d.unit_classes.keys() {
            let (have, want) = (g.teams[t].unit_class_count[k], members.iter().map(|&p| units[p][k.idx()]).sum::<i32>());
            if have != want {
                f.add("class-count", None, format!("team {} counts {have} of {}, its players have {want}", t.0, d.type_name(k)));
            }
        }
        for k in d.building_classes.keys() {
            let (have, want) = (g.teams[t].building_class_count[k], members.iter().map(|&p| buildings[p][k.idx()]).sum::<i32>());
            if have != want {
                f.add("class-count", None, format!("team {} counts {have} of {}, its players have {want}", t.0, d.type_name(k)));
            }
        }
    }
}

/// `range`: counts are not negative and quantities are within their bounds. (A player's
/// building, unit and project counts are recounted by `class-count` and `project`.)
fn ranges(g: &Game, f: &mut Found) {
    let d = g.d;
    if !(0..=g.global_counter_limit).contains(&g.global_counter) {
        f.add("range", None, format!("the Armageddon Counter is {} of {}", g.global_counter, g.global_counter_limit));
    }
    for p in g.player_ids() {
        let pl = &g.players[p];
        let mut bad = |what: &str, v: i32| {
            if v < 0 {
                f.add("range", Some(p), format!("{} has {what} {v}", who(g, p)));
            }
        };
        bad("gold", pl.gold);
        bad("golden age turns", pl.golden_age_turns);
        bad("anarchy turns", pl.anarchy_turns);
        bad("strike turns", pl.strike_turns);
        bad("land", pl.total_land);
        for k in d.unit_classes.keys() {
            bad(d.type_name(k), pl.unit_class_making[k]);
        }
        for k in d.building_classes.keys() {
            bad(d.type_name(k), pl.building_class_making[k]);
        }
        for r in d.religions.keys() {
            bad(d.type_name(r), pl.has_religion_count[r]);
        }
        for i in d.improvements.keys() {
            bad(d.type_name(i), pl.improvement_count[i]);
        }
    }
    let most = d.defines.city_max_num_buildings;
    for (_, city) in g.cities.iter() {
        let mut bad = |what: &str, v: i32| f.add("range", Some(city.owner), format!("the city {} of player {} has {what} {v}", city.name, city.owner.0));
        if city.population < 1 {
            bad("population", city.population);
        }
        if city.food < 0 {
            bad("food", city.food);
        }
        if city.happiness_timer < 0 {
            bad("a happiness timer of", city.happiness_timer);
        }
        if city.occupation_timer < 0 {
            bad("an occupation timer of", city.occupation_timer);
        }
        if let Some((q, &v)) = city.culture.iter_enumerated().find(|(_, v)| **v < 0) {
            bad(&format!("culture of player {}", q.0), v);
        }
        for s in d.specialists.keys() {
            if city.specialist_count[s] < 0 || city.free_specialist_count[s] < 0 {
                bad(d.type_name(s), city.specialist_count[s].min(city.free_specialist_count[s]));
            }
        }
        for b in d.buildings.keys() {
            let v = city.num_real_building[b];
            if !(0..=most).contains(&v) {
                bad(d.type_name(b), v);
            }
            if city.num_free_building[b] < 0 {
                bad(d.type_name(b), city.num_free_building[b]);
            }
            if city.building_production[b] < 0 {
                bad(&format!("production on {}", d.type_name(b)), city.building_production[b]);
            }
        }
        for u in d.units.keys() {
            if city.unit_production[u] < 0 {
                bad(&format!("production on {}", d.type_name(u)), city.unit_production[u]);
            }
        }
    }
    let hp = d.defines.max_hit_points;
    for (_, unit) in g.units.iter() {
        let mut bad = |what: &str, v: i32| f.add("range", Some(unit.owner), format!("a {} of player {} has {what} {v}", d.type_name(unit.unit_type), unit.owner.0));
        // (Full damage on a unit alive is `check`'s; a killed unit waits to be removed with it.)
        if unit.damage < 0 || (unit.damage > hp && !unit.death_delay) {
            bad("damage", unit.damage);
        }
        if unit.level < 1 {
            bad("level", unit.level);
        }
        if unit.experience < 0 {
            bad("experience", unit.experience);
        }
        if unit.moves < 0 {
            bad("moves", unit.moves);
        }
        if unit.duration < 0 {
            bad("duration", unit.duration);
        }
        if unit.wounds < 0 {
            bad("wounds", unit.wounds);
        }
        if unit.cargo < 0 {
            bad("cargo", unit.cargo);
        }
    }
}

/// `world-unit`: a world unit is one at a time, the heroes recovering from their death counted.
/// `world-unit-again`: one that was gone (not alive, not recovering at the look before) does not
/// come back, but for the classes the rules make again and the dead of Resurrection. Not
/// judged by the class's created count, which a unit that deserts leaves again.
fn world_units(g: &Game, rules: &Rules, prev: &Snapshot, seen: &BTreeSet<UnitClassType>, f: &mut Found) {
    let d = g.d;
    let mut alive: BTreeMap<UnitClassType, Vec<String>> = BTreeMap::new();
    for (u, unit) in g.units.iter() {
        let Some(k) = d.units[unit.unit_type].unit_class_type else { continue };
        if !rules.world_units.contains(&k) || !is_permanent(g, u) {
            continue;
        }
        alive.entry(k).or_default().push(format!("{} of player {}", d.type_name(unit.unit_type), unit.owner.0));
        if u < prev.next_unit {
            continue;
        }
        f.count("world units created", 1);
        if !seen.contains(&k) || prev.world_present.contains(&k) || prev.raisable.contains(&unit.unit_type) {
            continue;
        }
        if rules.made_again.contains(&k) {
            f.count("skipped: world units the rules make again", 1);
            continue;
        }
        f.add("world-unit-again", Some(unit.owner), format!("{} was gone and is made again for player {}", d.type_name(unit.unit_type), unit.owner.0));
    }
    for p in g.player_ids() {
        for r in &g.players[p].recovering {
            if let Some(k) = d.units[r.unit_type].unit_class_type.filter(|k| rules.world_units.contains(k)) {
                alive.entry(k).or_default().push(format!("{} of player {} (recovering)", d.type_name(r.unit_type), p.0));
            }
        }
    }
    for (k, list) in alive {
        // (Two of an equipment class that is a world class is `equipment`'s to say.)
        let equipment = d.units.keys().any(|u| d.units[u].unit_class_type == Some(k) && d.units[u].equipment_promotion.is_some());
        if !equipment && list.len() as i32 > d.unit_classes[k].max_global_instances {
            f.add("world-unit", None, format!("{} of {}: {}", list.len(), d.type_name(k), list.join(", ")));
        }
    }
}

/// `equipment`: a piece of equipment that is one object is in one place: held by a unit, on the
/// ground, or a building. (An illusion's copy goes with it and is not counted, nor is what a unit
/// killed and waiting to be removed had: a taken item is the taker's and the dead item's.)
fn equipment(g: &Game, rules: &Rules, f: &mut Found) {
    let d = g.d;
    for &(promotion, building) in &rules.one_object {
        let mut at: Vec<String> = Vec::new();
        for (u, unit) in g.units.iter() {
            if !is_permanent(g, u) {
                continue;
            }
            if unit.has_promotion[promotion] {
                at.push(format!("held by {} of player {}", d.type_name(unit.unit_type), unit.owner.0));
            } else if d.units[unit.unit_type].equipment_promotion == Some(promotion) {
                at.push(format!("on the ground, player {}'s", unit.owner.0));
            }
        }
        if let Some(b) = building {
            for (_, city) in g.cities.iter() {
                if city.num_real_building[b] > 0 {
                    at.push(format!("the building in {} of player {}", city.name, city.owner.0));
                }
            }
        }
        if at.len() > 1 {
            f.add("equipment", None, format!("{} of {}: {}", at.len(), d.type_name(promotion), at.join("; ")));
        }
    }
}

/// `world-wonder`: one of each world wonder stands. `project`: a project is completed no more
/// than its limit, in the world and by a team, and a completion is not taken back.
fn wonders_and_projects(g: &Game, rules: &Rules, prev: &Snapshot, f: &mut Found) {
    let d = g.d;
    for b in d.buildings.keys() {
        let Some(k) = d.buildings[b].building_class_type.filter(|k| rules.world_wonders.contains(k)) else { continue };
        let at: Vec<String> = g.cities.iter().filter(|(_, city)| city.num_real_building[b] > 0).map(|(_, city)| format!("{} of player {}", city.name, city.owner.0)).collect();
        if at.len() as i32 > d.building_classes[k].max_global_instances {
            f.add("world-wonder", None, format!("{} of {}: {}", at.len(), d.type_name(b), at.join(", ")));
        }
    }
    for x in d.projects.keys() {
        let info = &d.projects[x];
        let made = g.project_created_count[x];
        if info.max_global_instances != -1 && made > info.max_global_instances {
            f.add("project", None, format!("{} was completed {made} times of {}", d.type_name(x), info.max_global_instances));
        }
        if made < prev.projects[x] {
            f.add("project", None, format!("the completions of {} fell from {} to {made}", d.type_name(x), prev.projects[x]));
        }
        for t in g.team_ids() {
            let (count, making) = (g.teams[t].project_count[x], g.teams[t].project_making[x]);
            if info.max_team_instances != -1 && count > info.max_team_instances {
                f.add("project", None, format!("team {} completed {} {count} times of {}", t.0, d.type_name(x), info.max_team_instances));
            }
            if count < 0 || making < 0 {
                f.add("range", None, format!("team {} counts {count} of {}, {making} under way", t.0, d.type_name(x)));
            }
        }
    }
}

/// `building-unmet`: a building completed from a city's queue had what it needs
/// ([`building_unmet`]). `national-wonder`: a new national wonder is within its owner's limit.
/// Buildings that come without an order (events, spells, cards, captures) are not judged by the
/// first: the rules give them without the requirements.
fn buildings_completed(g: &Game, prev: &Snapshot, f: &mut Found) {
    let d = g.d;
    for (&c, was) in &prev.cities {
        let Some(city) = g.cities.get(c).filter(|city| city.owner == was.owner) else { continue };
        for b in d.buildings.keys() {
            if city.num_real_building[b] <= was.real[b] {
                continue;
            }
            match was.buildings.iter().find(|(x, _)| *x == b) {
                Some((_, before)) => {
                    f.count("buildings completed from an order", 1);
                    let why = both(before, &building_unmet(g, c, b));
                    if !why.is_empty() {
                        f.add("building-unmet", Some(city.owner), format!("the city {} of {} completed {}, which {}", city.name, who(g, city.owner), d.type_name(b), why.join(", ")));
                    }
                }
                None => f.count("skipped: buildings not in the queue the turn before", 1),
            }
            let Some(k) = d.buildings[b].building_class_type else { continue };
            let info = &d.building_classes[k];
            if info.no_limit || info.max_player_instances <= 0 {
                continue;
            }
            // Those that stood in this player's cities the turn before and still do: one captured
            // or traded for in between is not a second one built.
            let others = prev
                .cities
                .iter()
                .filter(|&(&o, w)| o != c && w.owner == was.owner && w.real[b] > 0 && g.cities.get(o).is_some_and(|x| x.owner == was.owner && x.num_real_building[b] > 0))
                .count() as i32;
            f.count("national wonders completed", 1);
            if others + 1 > info.max_player_instances + info.extra_player_instances {
                f.add("national-wonder", Some(city.owner), format!("{} has {} of {}, the new one in {}", who(g, city.owner), others + 1, d.type_name(b), city.name));
            }
        }
    }
}

/// `unit-unmet`: a unit trained from a city's queue had what it needs ([`unit_unmet`]): the
/// technology, resource, religion, alignment, civic, counter, and that it is the civilization's.
/// `national-unit`: units of a class with a hard limit are not made beyond it. The first judges
/// the telemetry's `trained` lines (`actions`), which name the city and say whether the resources
/// were there at that moment; units that come otherwise (events, spells, cards, captures,
/// upgrades) have none.
fn units_trained(g: &Game, prev: &Snapshot, actions: &[String], f: &mut Found) {
    let d = g.d;
    // The new units by owner and type.
    let mut new: BTreeSet<(PlayerId, UnitType)> = BTreeSet::new();
    for (u, unit) in g.units.iter() {
        if u >= prev.next_unit && is_permanent(g, u) {
            new.insert((unit.owner, unit.unit_type));
        }
    }
    for line in actions.iter().filter(|l| text(l, "e") == Some("trained")) {
        let Some(p) = number(line, "p").and_then(|p| g.player_ids().find(|q| q.0 as i64 == p)) else { continue };
        let Some(c) = number(line, "city").and_then(|c| u32::try_from(c).ok()).map(CityId) else { continue };
        let Some(t) = text(line, "unit").and_then(|n| d.ty::<UnitType>(n)) else { continue };
        // What it lacked in that city's queue at the look before, if it was there and the city is
        // still this player's.
        let before = prev
            .cities
            .get(&c)
            .filter(|was| was.owner == p && g.cities.get(c).is_some_and(|city| city.owner == p))
            .and_then(|was| was.units.iter().find(|(x, _)| *x == t));
        let Some((_, before)) = before else {
            f.count("skipped: units not in a queue the turn before", 1);
            continue;
        };
        f.count("units trained from an order", 1);
        let mut why = both(before, &unit_unmet(g, c, t));
        if number(line, "res") == Some(1) {
            let resources = unit_resources_unmet(g, c, t);
            why.retain(|w| !resources.contains(w));
        }
        if !why.is_empty() {
            f.add("unit-unmet", Some(p), format!("{} trained {} in {}, which {}", who(g, p), d.type_name(t), g.cities[c].name, why.join(", ")));
        }
    }
    let mut classes: BTreeSet<(PlayerId, UnitClassType)> = BTreeSet::new();
    for &(p, t) in &new {
        classes.extend(d.units[t].unit_class_type.map(|k| (p, k)));
    }
    for (p, k) in classes {
        let info = &d.unit_classes[k];
        if !info.hard_limit || info.max_player_instances <= 0 {
            continue;
        }
        let of_class = |t: UnitType| d.units[t].unit_class_type == Some(k);
        // A captured, betraying or converted unit passes the limit: one of another owner is gone,
        // or a crusade lent one.
        let passed = prev.units.iter().any(|(&u, &(t, owner))| owner != p && of_class(t) && !g.units.contains(u))
            || g.units.iter().any(|(u, unit)| u >= prev.next_unit && unit.owner == p && of_class(unit.unit_type) && unit.lent.is_some());
        if passed {
            f.count("skipped: national units that changed hands", 1);
            continue;
        }
        f.count("national units made", 1);
        // (Units it held already, that have become its by a loan or a card, are not made.)
        let held = g.units.iter().filter(|(u, unit)| unit.owner == p && of_class(unit.unit_type) && is_permanent(g, *u) && (*u >= prev.next_unit || prev.units.get(u).is_some_and(|&(_, o)| o == p))).count() as i32;
        if held > info.max_player_instances {
            f.add("national-unit", Some(p), format!("{} has {held} of {}, the limit is {}", who(g, p), d.type_name(k), info.max_player_instances));
        }
    }
}

/// `abandon`: a unit that leaves an owner without its state religion or civic is gone after a
/// whole turn without them.
fn abandoned_units(g: &Game, prev: &Snapshot, now: &Snapshot, f: &mut Found) {
    for &u in now.faithless.intersection(&prev.faithless) {
        let unit = &g.units[u];
        // (Under a new owner it has had no turn yet.)
        if prev.units.get(&u).is_some_and(|&(_, owner)| owner == unit.owner) {
            f.add("abandon", Some(unit.owner), format!("{} keeps {} without its state religion or civic", who(g, unit.owner), g.d.type_name(unit.unit_type)));
        }
    }
}

/// `religion`: a religion is founded once (its founding turn, once set, stays), on a turn of the
/// game that was played, and no city follows one that nobody founded.
fn religions(g: &Game, prev: &Snapshot, f: &mut Found) {
    let d = g.d;
    for r in d.religions.keys() {
        let (was, now) = (prev.religion_founded[r], g.religion_game_turn_founded[r]);
        if was != -1 && now != was {
            f.add("religion", None, format!("{} was founded on turn {was} and again on turn {now}", d.type_name(r)));
        }
        if was == -1 && now != -1 {
            f.count("religions founded", 1);
            if now < prev.turn || now > g.game_turn() {
                f.add("religion", None, format!("{} has the founding turn {now}, set between turns {} and {}", d.type_name(r), prev.turn, g.game_turn()));
            }
        }
        // (A missionary's first spread founds it by `religion_slot_taken` alone.)
        if now == -1 && !g.religion_slot_taken[r] {
            if let Some((_, city)) = g.cities.iter().find(|(_, city)| city.has_religion[r]) {
                f.add("religion", Some(city.owner), format!("the city {} of player {} follows {}, which nobody founded", city.name, city.owner.0, d.type_name(r)));
            }
        }
    }
}

/// `armageddon`: the counter's effects happen once and stay: an event keeps its card and its site, a
/// started one does not wait again and an ended one keeps its result, each card stage is dealt to one
/// slot, no event starts below its threshold, Hyborem's summoning and the ending are not undone, and
/// the counter stands still once it has reached 100.
fn armageddon(g: &Game, prev: &Snapshot, f: &mut Found) {
    let counter = g.get_max_global_counter();
    if prev.doom.dealt && (!g.doom.dealt || g.doom.slots.len() != prev.doom.slots.len()) {
        f.add("armageddon", None, format!("the deck was dealt again: {} slots, {} before", g.doom.slots.len(), prev.doom.slots.len()));
    }
    let mut dealt: BTreeSet<&(String, u8)> = BTreeSet::new();
    for (i, s) in g.doom.slots.iter().enumerate() {
        let card = s.card.as_ref().map_or("no card", |(k, _)| k.as_str());
        if s.card.as_ref().is_some_and(|x| !dealt.insert(x)) {
            f.add("armageddon", None, format!("{card} is dealt to two slots at the same stage, one at {}", s.threshold));
        }
        if s.running() && (s.site.is_none() || s.ends.is_none()) {
            f.add("armageddon", None, format!("{card} at {} runs without a site or an end", s.threshold));
        }
        let Some(was) = prev.doom.slots.get(i).filter(|_| prev.doom.dealt) else { continue };
        if s.card != was.card || s.site != was.site {
            f.add("armageddon", None, format!("the event at {} is no longer the same: {card}", s.threshold));
        }
        if (was.ended() && s.state != was.state) || (was.running() && s.state == DoomState::Waiting) {
            f.add("armageddon", None, format!("{card} at {} went from {:?} to {:?}", s.threshold, was.state, s.state));
        }
        if was.state == DoomState::Waiting && s.state != DoomState::Waiting {
            f.count("Armageddon events started", 1);
            if counter < s.threshold {
                f.add("armageddon", None, format!("{card} started at {} and the counter never passed {counter}", s.threshold));
            }
        }
        if s.ended() && !was.ended() && s.card.is_some() {
            f.count(if s.state == DoomState::Cleansed { "Armageddon events cleansed" } else { "Armageddon events failed" }, 1);
        }
    }
    let a = &g.armageddon;
    if prev.began.is_some() && a.began != prev.began {
        f.add("armageddon", None, format!("the ending began on turn {:?} and then {:?}", prev.began, a.began));
    }
    if prev.reached && g.global_counter != prev.counter {
        f.add("armageddon", None, format!("the counter moved from {} to {} after it reached 100", prev.counter, g.global_counter));
    }
    if prev.hyborem_done && !a.hyborem_done {
        f.add("armageddon", None, "Hyborem's summoning was undone".to_string());
    }
    if g.max_global_counter < prev.max_counter {
        f.add("armageddon", None, format!("the counter's highest value fell from {} to {}", prev.max_counter, g.max_global_counter));
    }
}

/// `vassal-winner`: a team that is a vassal does not win (docs/VASSALS.md, section 6.1). Judged at
/// the first look after the victory only, since a winner may become a vassal in the turns played
/// after it; and of a team that was a vassal at the look before too, since the victory is tested
/// in the middle of a turn and the vassalage may have followed it.
fn vassal_winner(g: &Game, prev: &Snapshot, f: &mut Found) {
    if prev.decided || g.victory.is_none() {
        return;
    }
    f.count("victories", 1);
    for &w in &g.winners {
        if prev.vassals.contains(&w) && g.team_is_a_vassal(w) {
            f.add("vassal-winner", None, format!("vassal team {} won the game", w.0));
        }
    }
}

/// `trigger-twice`: an event trigger that does not recur fires once for a player, and once a game
/// when it is global. `trigger-unmet`: a trigger fires for a player who meets its preconditions
/// ([`trigger_unmet`]); a global or team trigger marks other players too, one of whom must.
fn triggers(g: &Game, rules: &Rules, prev: &Snapshot, now: &Snapshot, f: &mut Found) {
    let d = g.d;
    // The players newly marked, by trigger.
    let mut marked: BTreeMap<EventTriggerType, Vec<PlayerId>> = BTreeMap::new();
    for p in g.player_ids() {
        let Some(was) = prev.players.get(p.idx()).filter(|was| was.alive) else { continue };
        for &t in &g.players[p].triggers_fired {
            if !was.triggers.contains(&t) {
                marked.entry(t).or_default().push(p);
            }
        }
        // A second firing leaves no new mark; it shows in an event set by a firing since the look
        // before (its id tells: an event may also be set late, by a firing long ago).
        for (&e, data) in &g.players[p].events_occured {
            let t = data.trigger;
            let again = data.player == p && data.id.0 >= was.next_triggered && was.triggers.contains(&t);
            if again && !d.event_triggers[t].recurring && !rules.rules_triggers.contains(&t) {
                f.add("trigger-twice", Some(p), format!("{} fired again for {}, setting {}", d.type_name(t), who(g, p), d.type_name(e)));
            }
        }
    }
    for (t, list) in marked {
        if rules.rules_triggers.contains(&t) {
            f.count("skipped: triggers the rules set off", 1);
            continue;
        }
        f.count("event triggers fired", 1);
        let info = &d.event_triggers[t];
        if info.global && !info.recurring && prev.event_triggered[t] {
            f.add("trigger-twice", list.first().copied(), format!("{} is once a game and fired again, for {}", d.type_name(t), who(g, list[0])));
        }
        let lacks: Vec<(PlayerId, u8)> = list.iter().map(|&p| (p, prev.players[p.idx()].trigger_unmet[t.idx()] & now.players[p.idx()].trigger_unmet[t.idx()])).collect();
        if (info.global || info.team) && lacks.iter().any(|&(_, bits)| bits == 0) {
            continue;
        }
        for (p, bits) in lacks {
            if bits != 0 {
                f.add("trigger-unmet", Some(p), format!("{} fired for {} without {}", d.type_name(t), who(g, p), trigger_needs(bits)));
            }
        }
    }
}

/// `once-spell`: a card's world spell (`once`) is cast once a game by a team (two teams that both
/// cast it and then join by a permanent alliance would show here). `world-spell`: a civilization's
/// world spell is cast no more often than its ritual was completed.
fn spell_records(g: &Game, f: &mut Found) {
    let d = g.d;
    let mut cast: BTreeMap<(TeamId, SpellType), i32> = BTreeMap::new();
    for p in g.player_ids() {
        let pl = &g.players[p];
        for &s in &pl.once_spells {
            *cast.entry((pl.team, s)).or_insert(0) += 1;
        }
        if pl.world_spell_casts > pl.world_ritual_completions {
            f.add("world-spell", Some(p), format!("{} cast its world spell {} times and completed the ritual {} times", who(g, p), pl.world_spell_casts, pl.world_ritual_completions));
        }
    }
    for ((t, s), n) in cast {
        if n > 1 {
            f.add("once-spell", None, format!("team {} cast {} {n} times", t.0, d.type_name(s)));
        }
    }
}

/// `cast-unmet`: a spell was cast by a unit and an empire that may cast it: its unit, civilization,
/// technology, state religion and level. `project-unmet`: a project was completed by an empire with
/// its technology and civilization (but for a world ritual, a Tolerant leader's city goes by its
/// founder's). `line` is a telemetry event; other events are ignored.
fn action(g: &Game, prev: &Snapshot, line: &str, f: &mut Found) {
    let d = g.d;
    let Some(p) = number(line, "p").and_then(|p| g.player_ids().find(|q| q.0 as i64 == p)) else { return };
    let team = g.players[p].team;
    let civ = g.player_get_civilization_type(p);
    let mut why: Vec<String> = Vec::new();
    match text(line, "e") {
        Some("project") => {
            let Some(x) = text(line, "project").and_then(|n| d.ty::<ProjectType>(n)) else { return };
            let info = &d.projects[x];
            f.count("projects completed", 1);
            if info.tech_prereq.is_some_and(|t| !g.teams[team].has_tech[t]) {
                why.push(format!("without {}", name(d, info.tech_prereq)));
            }
            if info.prereq_civilization.is_some() {
                // A Tolerant leader's city makes its founder's projects, but a world ritual is its
                // owner's. (The project's effects can have removed the city since.)
                let founder = number(line, "city")
                    .filter(|_| g.players[p].assimilation && !info.world_ritual)
                    .and_then(|c| u32::try_from(c).ok())
                    .map(CityId)
                    .and_then(|c| g.cities.get(c).map(|city| city.civ).or_else(|| prev.cities.get(&c).map(|was| was.civ)))
                    .flatten();
                if founder.or(civ) != info.prereq_civilization {
                    let whose = if founder.is_some() { "its city's founder is not" } else { "is not" };
                    why.push(format!("{whose} {}", name(d, info.prereq_civilization)));
                }
            }
            if !why.is_empty() {
                f.add("project-unmet", Some(p), format!("{} completed {}: {}", who(g, p), d.type_name(x), why.join(", ")));
            }
        }
        Some("cast") => {
            let Some(s) = text(line, "spell").and_then(|n| d.ty::<SpellType>(n)) else { return };
            let info = &d.spells[s];
            // A spell another spell's effect casts, and a battle spell an item casts each turn on
            // the map, are given by their cause.
            if text(line, "reason") == Some("nested") || info.battle_only {
                f.count("skipped: spells cast by an effect", 1);
                return;
            }
            f.count("spells cast", 1);
            if info.civilization_prereq.is_some() && info.civilization_prereq != civ {
                why.push(format!("is not {}", name(d, info.civilization_prereq)));
            }
            if info.tech_prereq.is_some_and(|t| !g.teams[team].has_tech[t]) {
                why.push(format!("without {}", name(d, info.tech_prereq)));
            }
            if let Some(r) = info.state_religion_prereq {
                let before = prev.players.get(p.idx()).and_then(|was| was.state_religion);
                if before != Some(r) && g.player_get_state_religion(p) != Some(r) {
                    why.push(format!("without the state religion {}", d.type_name(r)));
                }
            }
            if info.global && g.is_option(GameOptionType::GAMEOPTION_NO_WORLD_SPELLS) {
                why.push("with world spells off".to_string());
            }
            // An empire's spell has a unit only to stand for it.
            if let Some(t) = text(line, "unit").and_then(|n| d.ty::<UnitType>(n)).filter(|_| !info.global && !info.once && !info.world_action) {
                let unit = &d.units[t];
                if (info.unit_prereq.is_some() && info.unit_prereq != Some(t))
                    || (info.unit_class_prereq.is_some() && info.unit_class_prereq != unit.unit_class_type)
                    || (info.unit_combat_prereq.is_some() && info.unit_combat_prereq != unit.unit_combat_type)
                {
                    why.push(format!("by {}, which it is not for", d.type_name(t)));
                }
                if number(line, "lvl").is_some_and(|l| l < info.caster_min_level as i64) {
                    why.push(format!("below level {}", info.caster_min_level));
                }
            }
            if !why.is_empty() {
                f.add("cast-unmet", Some(p), format!("{} cast {}: {}", who(g, p), d.type_name(s), why.join(", ")));
            }
        }
        _ => {}
    }
}

/// The text of `key` in a telemetry line (type names: nothing in them is escaped).
fn text<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (_, rest) = line.split_once(&format!("\"{key}\":\""))?;
    rest.split_once('"').map(|(v, _)| v)
}

/// The integer of `key` in a telemetry line.
fn number(line: &str, key: &str) -> Option<i64> {
    let (_, rest) = line.split_once(&format!("\"{key}\":"))?;
    let end = rest.find(|ch: char| ch != '-' && !ch.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

// ---------------------------------------------------------------------------------------------
// The actions, from the telemetry.

/// Collects the telemetry's event lines that [`History::observe`] judges: give
/// [`ActionTap::sink`] to `Telemetry::new` before the game starts, and [`ActionTap::drain`] it at
/// each look.
#[derive(Clone, Default)]
pub struct ActionTap(Arc<Mutex<Vec<u8>>>);

impl ActionTap {
    pub fn sink(&self) -> Box<dyn Write + Send> {
        Box::new(TapWriter(self.0.clone()))
    }

    /// The `cast`, `project` and `trained` lines written since the last call.
    pub fn drain(&self) -> Vec<String> {
        let mut buf = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let whole = buf.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        let bytes: Vec<u8> = buf.drain(..whole).collect();
        let written = String::from_utf8_lossy(&bytes);
        let lines: Vec<String> = written.lines().filter(|l| matches!(text(l, "e"), Some("cast" | "project" | "trained"))).map(str::to_string).collect();
        lines
    }
}

struct TapWriter(Arc<Mutex<Vec<u8>>>);

impl Write for TapWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// The collector.

/// One violation, however often it was seen.
struct Find {
    first: Violation,
    last_turn: i32,
    times: u64,
}

/// The violations of one game, each once: two with the same kind, player and text but for the
/// numbers in it (a unit's id, a count) are one, kept with the first text and turn, the last turn
/// and how often it was seen.
pub struct Audit {
    game: String,
    /// Panic at the first violation instead of collecting.
    strict: bool,
    tap: ActionTap,
    history: Option<History>,
    finds: BTreeMap<(&'static str, Option<PlayerId>, String), Find>,
}

impl Audit {
    /// `game`: what identifies the game in the output (its settings' arguments).
    pub fn new(game: &str, strict: bool) -> Audit {
        Audit { game: game.to_string(), strict, tap: ActionTap::default(), history: None, finds: BTreeMap::new() }
    }

    /// The telemetry sink of the game to watch.
    pub fn sink(&self) -> Box<dyn Write + Send> {
        self.tap.sink()
    }

    pub fn strict(&self) -> bool {
        self.strict
    }

    /// The game is set up (`game_init`): watch from here.
    pub fn begin(&mut self, g: &Game) {
        self.tap.drain();
        self.history = Some(History::new(g));
    }

    /// Looks at the game after a turn; with `state` also at the cross-checks of
    /// [`crate::check`], when collecting (a strict runner calls `check` itself).
    pub fn look(&mut self, g: &Game, state: bool) {
        let mut list = Vec::new();
        if let Some(h) = self.history.as_mut().filter(|h| h.turn() != g.game_turn()) {
            list = h.observe(g, &self.tap.drain());
        }
        if self.strict {
            if let Some(v) = list.first() {
                panic!("invariant: {}: {} (turn {})", v.kind, v.detail, v.turn);
            }
            return;
        }
        if state {
            list.extend(violations(g));
        }
        for v in list {
            self.add(v);
        }
    }

    /// The game panicked on `turn`: listed with its violations.
    pub fn add_panic(&mut self, turn: i32, message: &str, location: &str) {
        self.add(Violation { kind: "panic", turn, player: None, detail: format!("{} at {location}", message.replace('\n', " / ")) });
    }

    fn add(&mut self, v: Violation) {
        let turn = v.turn;
        let find = self.finds.entry((v.kind, v.player, shape(&v.detail))).or_insert_with(|| Find { first: v, last_turn: turn, times: 0 });
        find.last_turn = turn;
        find.times += 1;
    }

    /// One JSON object per violation, by kind, player and text.
    pub fn violation_lines(&self) -> Vec<String> {
        self.finds
            .values()
            .map(|x| {
                Obj::new()
                    .s("kind", x.first.kind)
                    .i("turn", x.first.turn as i64)
                    .opt("player", x.first.player.map(|p| p.0 as i64))
                    .s("detail", &x.first.detail)
                    .i("last_turn", x.last_turn as i64)
                    .i("times", x.times as i64)
                    .s("game", &self.game)
                    .end()
            })
            .collect()
    }

    /// One JSON object with what was judged and what was passed over.
    pub fn coverage_line(&self) -> String {
        let mut o = Obj::new();
        for (&k, &n) in self.history.iter().flat_map(|h| h.coverage()) {
            o = o.i(k, n as i64);
        }
        Obj::new().s("kind", "coverage").raw("counts", &o.end()).i("violations", self.finds.len() as i64).s("game", &self.game).end()
    }
}

/// `detail` with each number replaced by `#`, but for the digits of a type name (`COMBAT1`).
fn shape(detail: &str) -> String {
    let mut out = String::with_capacity(detail.len());
    let mut before = ' ';
    let mut inside = false;
    for ch in detail.chars() {
        if ch.is_ascii_digit() && (inside || !(before.is_ascii_alphanumeric() || before == '_')) {
            if !inside {
                out.push('#');
            }
            inside = true;
        } else {
            inside = false;
            out.push(ch);
        }
        before = ch;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_core::setup::GameSetup;
    use ffh_core::telemetry::Telemetry;

    fn game() -> Game {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
        setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
        let mut g = Game::new(d, setup);
        g.game_init();
        g
    }

    fn kinds(list: &[Violation]) -> Vec<&'static str> {
        list.iter().map(|v| v.kind).collect()
    }

    /// No rule fires City Split, so its firing is judged and not passed over (F1740); a lair's
    /// portal is the rules' own.
    #[test]
    fn a_trigger_no_rule_fires_is_judged() {
        for (name, judged, skipped) in [("EVENTTRIGGER_CITY_SPLIT", 1, 0), ("EVENTTRIGGER_EXPLORE_LAIR_PORTAL", 0, 1)] {
            let mut g = game();
            let mut h = History::new(&g);
            g.players[PlayerId(0)].triggers_fired.push(g.d.t::<EventTriggerType>(name));
            h.observe(&g, &[]);
            let count = |what: &str| h.coverage().get(what).copied().unwrap_or(0);
            assert_eq!((count("event triggers fired"), count("skipped: triggers the rules set off")), (judged, skipped), "{name}");
        }
    }

    #[test]
    fn the_infernals_arrive_once() {
        let mut g = game();
        let mut h = History::new(&g);
        g.infernals_new_player();
        assert!(!kinds(&h.observe(&g, &[])).contains(&"unique-civ"));
        g.infernals_new_player();
        assert!(kinds(&h.observe(&g, &[])).contains(&"unique-civ"));
    }

    /// Carcosa rises for new Infernals where the first are destroyed, and not beside living ones.
    #[test]
    fn carcosa_brings_the_infernals_back() {
        for first_alive in [false, true] {
            let mut g = game();
            let first = g.infernals_new_player();
            g.players[first].alive = first_alive;
            let mut h = History::new(&g);
            g.infernals_new_player();
            g.armageddon.began = Some(g.game_turn());
            assert_eq!(kinds(&h.observe(&g, &[])).contains(&"unique-civ"), first_alive);
        }
    }

    #[test]
    fn a_world_unit_is_one_at_a_time() {
        let mut g = game();
        let mut h = History::new(&g);
        let orthus = g.d.t::<UnitType>("UNIT_ORTHUS");
        let (x, y) = {
            let unit = &g.units[g.players[PlayerId(0)].units[0]];
            (unit.x, unit.y)
        };
        g.player_init_unit(PlayerId(0), orthus, x, y, None, None);
        assert!(!kinds(&h.observe(&g, &[])).contains(&"world-unit"));
        g.player_init_unit(PlayerId(0), orthus, x, y, None, None);
        let found = kinds(&h.observe(&g, &[]));
        assert!(found.contains(&"world-unit") && found.contains(&"equipment"), "{found:?}");
    }

    #[test]
    fn an_item_taken_from_the_ground_is_one() {
        let mut g = game();
        let d = g.d;
        let athame = d.t::<PromotionType>("PROMOTION_ATHAME");
        let item = d.units.keys().find(|&u| d.units[u].equipment_promotion == Some(athame)).expect("the Athame's unit");
        let taker = g.players[PlayerId(0)].units[0];
        let (x, y) = (g.units[taker].x, g.units[taker].y);
        let lying = g.player_init_unit(PlayerId(0), item, x, y, None, None);
        let mut h = History::new(&g);
        g.units[taker].has_promotion[athame] = true;
        assert!(kinds(&h.observe(&g, &[])).contains(&"equipment"));
        g.unit_kill(lying, true, None);
        assert!(!kinds(&h.observe(&g, &[])).contains(&"equipment"));
    }

    #[test]
    fn a_founding_turn_stays_and_a_played_card_stays_played() {
        let mut g = game();
        let r = g.d.religions.keys().next().unwrap();
        g.religion_game_turn_founded[r] = g.game_turn();
        g.religion_slot_taken[r] = true;
        g.armageddon.hyborem_done = true;
        let mut h = History::new(&g);
        g.religion_game_turn_founded[r] = g.game_turn() + 1;
        g.armageddon.hyborem_done = false;
        let found = kinds(&h.observe(&g, &[]));
        assert!(found.contains(&"religion") && found.contains(&"armageddon"), "{found:?}");
    }

    /// A game played on after its victory may make the winner a vassal, at once or later.
    #[test]
    fn a_winner_may_become_a_vassal_later() {
        for looked_between in [true, false] {
            let mut g = game();
            let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
            let mut h = History::new(&g);
            g.set_winners(vec![t1], VictoryType(0));
            g.game_state = GameStateType::GAMESTATE_EXTENDED;
            if looked_between {
                assert!(!kinds(&h.observe(&g, &[])).contains(&"vassal-winner"));
            }
            g.team_assign_vassal(t0, t1, false);
            assert!(g.team_is_a_vassal(t1));
            let state = violations(&g);
            assert!(!state.iter().any(|v| v.detail.contains("won the game")), "{state:?}");
            assert!(!kinds(&h.observe(&g, &[])).contains(&"vassal-winner"));
        }
    }

    /// Every winner is judged, not only the first, and once.
    #[test]
    fn a_vassal_does_not_win() {
        let mut g = game();
        let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
        g.team_assign_vassal(t0, t1, false);
        let mut h = History::new(&g);
        g.set_winners(vec![t0, t1], VictoryType(0));
        let found: Vec<String> = h.observe(&g, &[]).into_iter().filter(|v| v.kind == "vassal-winner").map(|v| v.detail).collect();
        assert_eq!(found, [format!("vassal team {} won the game", t1.0)]);
        assert!(!kinds(&h.observe(&g, &[])).contains(&"vassal-winner"));
    }

    #[test]
    fn a_spell_of_another_civilization_is_not_cast() {
        let g = game();
        let d = g.d;
        let mine = g.player_get_civilization_type(PlayerId(0));
        let s = d.spells.keys().find(|&s| {
            let info = &d.spells[s];
            info.civilization_prereq.is_some() && info.civilization_prereq != mine && !info.battle_only
        });
        let spell = d.type_name(s.expect("a civilization's spell"));
        let mut h = History::new(&g);
        let line = |reason: &str| format!("{{\"t\":3,\"e\":\"cast\",\"p\":0,\"spell\":\"{spell}\",\"unit\":\"UNIT_WARRIOR\",\"lvl\":1,\"reason\":\"{reason}\"}}");
        assert!(kinds(&h.observe(&g, &[line("command")])).contains(&"cast-unmet"));
        assert!(!kinds(&h.observe(&g, &[line("nested")])).contains(&"cast-unmet"));
        assert_eq!(h.coverage().get("spells cast"), Some(&1));
    }

    /// A Tolerant leader's city makes its founder's projects and no other civilization's, not even
    /// its owner's; a world ritual is its owner's in every city. The telemetry names the city.
    #[test]
    fn a_tolerant_leaders_city_makes_only_its_founders_projects() {
        let d = ffh_data::global();
        let civ = |name: &str| d.t::<CivilizationType>(name);
        let (elohim, khazad, sheaim) = (civ("CIVILIZATION_ELOHIM"), civ("CIVILIZATION_KHAZAD"), civ("CIVILIZATION_SHEAIM"));
        let p = PlayerId(0);
        // Whether completing `project` in a city founded by `founder` is reported.
        let judged = |tolerant: bool, founder: CivilizationType, project: &str| {
            let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
            setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
            setup.players[0].civ = Some(elohim);
            setup.players[0].leader = d.leader_heads.keys().find(|&l| d.civilizations[elohim].leaders[l]);
            let mut g = Game::new(d, setup);
            g.game_init();
            let first = &g.units[g.players[p].units[0]];
            let (x, y) = (first.x, first.y);
            let c = g.player_init_city(p, x, y, true, true);
            g.players[p].assimilation = tolerant;
            g.cities[c].civ = Some(founder);
            let pr = d.t::<ProjectType>(project);
            if let Some(tech) = d.projects[pr].tech_prereq {
                let team = g.players[p].team;
                g.team_set_has_tech(team, tech, true, Some(p), false, false);
            }
            let tap = ActionTap::default();
            g.telemetry = Telemetry::new(Some(tap.sink()));
            let mut h = History::new(&g);
            g.city_push_order(c, OrderType::ORDER_CREATE, pr.idx() as i32, -1, false, false, true, true);
            let last = g.cities[c].order_queue.len() as i32 - 1;
            g.city_pop_order(c, last, true, false);
            let lines = tap.drain();
            let found = kinds(&h.observe(&g, &lines)).contains(&"project-unmet");
            assert_eq!(h.coverage().get("projects completed"), Some(&1), "{lines:?}");
            found
        };
        let (elegy, hallowing) = ("PROJECT_ELEGY_OF_THE_SHEAIM", "PROJECT_HALLOWING_OF_THE_ELOHIM");
        assert!(!judged(true, sheaim, elegy), "its founder's");
        assert!(judged(true, khazad, elegy), "neither its founder's nor its owner's");
        assert!(judged(true, khazad, hallowing), "its owner's, in a city another civilization founded");
        assert!(!judged(true, elohim, hallowing));
        assert!(judged(false, sheaim, elegy), "no Tolerant leader");
        assert!(!judged(false, sheaim, hallowing), "no Tolerant leader");
        assert!(judged(true, khazad, "PROJECT_RITUAL_THE_DELVE"), "a world ritual of its founder's");
        assert!(!judged(true, khazad, "PROJECT_RITUAL_SANCTUARY"), "its owner's world ritual");
    }

    #[test]
    fn the_tap_keeps_whole_lines_of_casts_projects_and_training() {
        let tap = ActionTap::default();
        let mut w = tap.sink();
        write!(w, "{}\n{}\n{}", r#"{"t":1,"e":"cast","p":0}"#, r#"{"t":1,"e":"died","p":0}"#, r#"{"t":1,"e":"pro"#).unwrap();
        assert_eq!(tap.drain(), [r#"{"t":1,"e":"cast","p":0}"#]);
        write!(w, "{}\n", r#"ject","p":2}"#).unwrap();
        assert_eq!(tap.drain(), [r#"{"t":1,"e":"project","p":2}"#]);
        write!(w, "{}\n", r#"{"t":2,"e":"trained","p":0,"city":3}"#).unwrap();
        assert_eq!(tap.drain(), [r#"{"t":2,"e":"trained","p":0,"city":3}"#]);
    }

    /// A unit that a city's order did not make (an event, the muster pool in another city) says
    /// nothing of that order; the telemetry's line names the city, and has the resource's word.
    #[test]
    fn a_unit_made_elsewhere_is_not_blamed_on_a_queue() {
        let mut g = game();
        let golem = g.d.t::<UnitType>("UNIT_IRON_GOLEM");
        let first = &g.units[g.players[PlayerId(0)].units[0]];
        let (x, y) = (first.x, first.y);
        let c = g.player_init_city(PlayerId(0), x, y, true, true);
        g.city_push_order(c, OrderType::ORDER_TRAIN, golem.idx() as i32, -1, false, false, true, true);
        assert!(unit_unmet(&g, c, golem).contains(&"needs one of its resources".to_string()));

        let mut h = History::new(&g);
        g.player_init_unit(PlayerId(0), golem, x, y, None, None);
        assert!(!kinds(&h.observe(&g, &[])).contains(&"unit-unmet"));

        let mut judged = |city: u32, res: i32| {
            let line = format!("{{\"t\":1,\"e\":\"trained\",\"p\":0,\"city\":{city},\"unit\":\"UNIT_IRON_GOLEM\",\"res\":{res}}}");
            h.observe(&g, &[line]).into_iter().filter(|v| v.kind == "unit-unmet").map(|v| v.detail).collect::<Vec<_>>()
        };
        let without = judged(c.0, 0);
        assert!(without.len() == 1 && without[0].contains("needs one of its resources"), "{without:?}");
        // (Its other requirements are still judged.)
        let with = judged(c.0, 1);
        assert!(with.len() == 1 && !with[0].contains("resources"), "{with:?}");
        assert!(judged(c.0 + 1, 0).is_empty(), "a city without the order");
    }

    #[test]
    fn violations_that_differ_in_numbers_are_one() {
        assert_eq!(shape("unit UnitId(532) of player 12 has PROMOTION_COMBAT1 -4"), "unit UnitId(#) of player # has PROMOTION_COMBAT1 -#");
        let mut a = Audit::new("--seed 1", false);
        for turn in [3, 4] {
            a.add(Violation { kind: "range", turn, player: None, detail: format!("a count is -{turn}") });
        }
        let lines = a.violation_lines();
        assert_eq!(lines, [r#"{"kind":"range","turn":3,"player":null,"detail":"a count is -3","last_turn":4,"times":2,"game":"--seed 1"}"#]);
    }
}
