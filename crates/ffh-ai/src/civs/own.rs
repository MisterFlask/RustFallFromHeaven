//! A civilization's own content, read from the data: the units, buildings and rituals no other
//! civilization has, and the units that cast its own spells (the owner's rule: civilizations use
//! their unique mechanics whether or not it pays, CLAUDE.md "AI changes").
//!
//! - **Research** ([`own_tech`], the plan's step after the hand-written beelines,
//!   `tech_plan::ORDER`): the own content nearest in research, one piece at a time, up to
//!   [`RESEARCH_TURNS`] away. The score of a unique unit's tech (`civs::unique_unit_tech_value`)
//!   counts only once the tech can be researched, so it never led down a path of several techs.
//! - **Buildings** ([`building_floor`]): an own building is worth at least what pays its cost back
//!   in [`PAYBACK_TURNS`]. By the generic estimate, 7 of them were never built in 47 games with the
//!   tech in hand: Tailor, Jeweler, Cave of Ancestors, Chancel of Guardians... (docs/AI_LOG.md,
//!   2026-12-22).
//! - **Rituals** ([`first_ritual`]): the Sheaim's Elegy and the Elohim's Hallowing, once a game.
//! - **Casters** ([`own_caster`]): one unit of a shared type that casts an own spell (the Illians'
//!   Assassin: Whiteout).

use std::sync::OnceLock;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// Own content further away than this many turns of research is no goal yet: the economy's techs
/// come first (`tech_plan::Step::Economy2Rest`). Ad hoc.
const RESEARCH_TURNS: i64 = 40;

/// Turns in which an own building is taken to pay its cost back, at least. Ad hoc.
const PAYBACK_TURNS: i32 = 30;
/// The most turns a city spends on one, or on an [`own_caster`] (as on a building that trains better
/// soldiers, `production::enabler_building`); twice as long on the empire's first of a kind.
const BUILD_TURNS: i32 = 20;
/// One hammer a turn on `production::building_value`'s scale.
const HAMMER: i32 = 150;

/// The buildings only `civ` can build: its `PrereqCiv` buildings and its own building of a class
/// other civilizations build another of (the Dwarven Smithy, the Governor's Manor), without its
/// palace. Built once from the game data.
pub fn unique_buildings(d: &GameData, civ: CivilizationType) -> &'static [BuildingType] {
    static TABLE: OnceLock<Vec<Vec<BuildingType>>> = OnceLock::new();
    &TABLE.get_or_init(|| {
        let playable: Vec<CivilizationType> = d.civilizations.keys().filter(|&c| d.civilizations[c].ai_playable).collect();
        let builds = |c: CivilizationType, b: BuildingType| {
            let info = &d.buildings[b];
            info.prereq_civ.map_or(true, |pc| pc == c) && info.building_class_type.is_some_and(|bc| d.civ_building(c, bc) == Some(b))
        };
        d.civilizations
            .keys()
            .map(|civ| {
                d.buildings
                    .keys()
                    .filter(|&b| d.buildings[b].production_cost > 0 && !d.buildings[b].capital && builds(civ, b) && !playable.iter().any(|&o| o != civ && builds(o, b)))
                    .collect()
            })
            .collect()
    })[civ.idx()]
}

/// The least an own building of player `p`'s civilization is worth ([`PAYBACK_TURNS`]) when the
/// estimate `value` is lower, in a city `c` that finishes it within [`BUILD_TURNS`]; one the
/// estimate finds harmful (a loss above a hammer a turn: a Governor's Manor in an unhappy city)
/// keeps its value, and so does everything in a human player's cities, whose governors build for
/// the city's good. (Without the limit, small Sheaim cities built a Planar Gate, 300 hammers then, for
/// 30 turns instead of a Library; with 20 turns for the first too, 6 of 15 Sheaim had a gate.)
pub fn building_floor(g: &Game, c: CityId, b: BuildingType, value: i32) -> i32 {
    let p = g.cities[c].owner;
    let floor = g.d.buildings[b].production_cost * HAMMER / PAYBACK_TURNS;
    if value >= floor || value <= -HAMMER || g.players[p].human {
        return value;
    }
    let own = g.player_get_civilization_type(p).is_some_and(|civ| unique_buildings(g.d, civ).contains(&b));
    let class = g.d.buildings[b].building_class_type;
    let first = || !g.players[p].cities.iter().any(|&o| o != c && (g.city_num_building(o, b) > 0 || class.is_some_and(|k| crate::production::queues_building_class(g, o, k))));
    let turns = if own { g.city_production_turns_left_building(c, b, 0) } else { return value };
    if turns <= BUILD_TURNS || turns <= 2 * BUILD_TURNS && first() { floor } else { value }
}

/// Is `info` a common attacker (no hero, no siege engine)?
fn attacker(d: &GameData, info: &UnitInfo) -> bool {
    let attacks = info.unit_ai_type[UnitAIType::UNITAI_ATTACK] || info.unit_ai_type[UnitAIType::UNITAI_ATTACK_CITY];
    attacks && info.domain_type == Some(DomainType::DOMAIN_LAND) && !crate::production::is_hero(d, info) && !crate::production::siege_engine(info)
}

/// A unit type's power in the field and against cities, as production measures the two roles.
fn attack_powers(d: &GameData, u: UnitType) -> [i64; 2] {
    [crate::production::attack_role_power(d, u), crate::production::city_attack_role_power(d, u)]
}

/// The best [`attack_powers`] among the [`attacker`]s a city of `p` can train now, each role's by
/// itself.
fn best_attack(g: &Game, p: PlayerId) -> [i64; 2] {
    let mut best = [0i64; 2];
    for u in g.d.units.keys() {
        let powers = attack_powers(g.d, u);
        let better = powers.iter().zip(&best).any(|(v, b)| v > b);
        if better && attacker(g.d, &g.d.units[u]) && g.players[p].cities.iter().any(|&c| g.city_can_train(c, u, false, false, false, false)) {
            best = [best[0].max(powers[0]), best[1].max(powers[1])];
        }
    }
    best
}

/// The unit type that casts `spell`, if the spell is `civ`'s own and the unit is trainable and none
/// of its unique units.
fn shared_caster(d: &GameData, civ: CivilizationType, spell: &SpellInfo) -> Option<UnitType> {
    if !spell.allow_ai || spell.civilization_prereq != Some(civ) {
        return None;
    }
    let u = d.civ_unit(civ, spell.unit_class_prereq?)?;
    (d.units[u].production_cost > 0 && !super::unique_units(d, civ).contains(&u)).then_some(u)
}

/// The [`shared_caster`] city `c` trains, as an army unit, when its owner has none and trains none:
/// by its power alone it is not chosen (the Assassin's -50% against cities, at war). Attackers only,
/// and no spell that converts its caster (the Doviello's upgrades: each cast would ask for another).
/// None under threat, while broke, or if it takes more than [`BUILD_TURNS`].
pub fn own_caster(g: &Game, c: CityId, threat: i32) -> Option<crate::production::Choice> {
    let d = g.d;
    let p = g.cities[c].owner;
    let civ = g.player_get_civilization_type(p)?;
    if threat > 0 {
        return None;
    }
    let u = d.spells.iter().filter(|s| s.convert_unit_type.is_none()).filter_map(|s| shared_caster(d, civ, s).map(|u| (s, u))).find_map(|(s, u)| {
        let info = &d.units[u];
        let wanted = attacker(d, info)
            && s.tech_prereq.is_none_or(|t| g.team_is_has_tech(g.players[p].team, Some(t)))
            && info.unit_class_type.is_some_and(|class| g.player_get_unit_class_count_plus_making(p, class) == 0);
        let can = wanted && g.city_offers_unit(c, u) && g.city_can_train(c, u, false, false, false, false) && g.city_production_turns_left_unit(c, u, 0) <= BUILD_TURNS;
        can.then_some(u)
    })?;
    let afford = !crate::production::financial_trouble(g, p) && crate::economy::can_afford_unit(g, p, true, crate::production::civ_enemies_at_war(g, p));
    afford.then_some(crate::production::Choice::Train(u, UnitAIType::UNITAI_ATTACK))
}

/// What each piece of `p`'s own content that it could use needs: its techs, a unit's with its
/// building's. Religious units count under their religion only, upgrades only with a veteran to
/// upgrade (`research::can_field`), and attackers only if they hit harder than what we can train, in
/// the field or against cities ([`best_attack`]), by a third if they need a building we have not:
/// production builds it for no less (`production::enabler_building`). (By any gain, 6 of 16 Khazad
/// learned Priesthood for their Druid and 3 Animal Mastery for their Myconid, and none trained one.)
/// A shared unit that casts one of the civilization's own spells counts as one of its units (the
/// Illians' Assassin: Whiteout), with the spell's tech and its building's. The Kuriotates' Airship is
/// left out: no AI code uses it (`civs::unused_carrier`).
fn needs(g: &Game, p: PlayerId) -> Vec<Vec<TechType>> {
    let d = g.d;
    let Some(civ) = g.player_get_civilization_type(p) else { return Vec::new() };
    let mut out: Vec<Vec<TechType>> = Vec::new();
    let best = best_attack(g, p);
    let piece = |u: UnitType, more: Vec<TechType>| -> Option<Vec<TechType>> {
        let info = &d.units[u];
        let facility = crate::production::unit_building(d, civ, info);
        let housed = facility.and_then(|b| d.buildings[b].building_class_type).is_none_or(|bc| g.players[p].cities.iter().any(|&c| g.city_is_has_building_class(c, bc)));
        let bar = if housed { 100 } else { 133 };
        if attacker(d, info) && attack_powers(d, u).iter().zip(&best).all(|(v, b)| v * 100 <= b * bar) {
            return None;
        }
        if info.prereq_religion.is_some_and(|r| g.player_get_state_religion(p) != Some(r)) {
            return None;
        }
        let mut techs = super::unit_techs(d, info);
        techs.extend(more);
        crate::research::can_field(g, p, u, &techs).then_some(techs)
    };
    let own = super::unique_units(d, civ);
    out.extend(own.iter().filter(|&&u| !super::unused_carrier(&d.units[u])).filter_map(|&u| piece(u, Vec::new())));
    for spell in d.spells.iter() {
        let Some(u) = shared_caster(d, civ, spell) else { continue };
        // (Its building's techs too, also of a building asked for by class: the Hunting Lodge's.)
        let facility = crate::production::unit_building(d, civ, &d.units[u]).and_then(|b| d.buildings[b].prereq_and_tech);
        out.extend(piece(u, spell.tech_prereq.into_iter().chain(facility).collect()));
    }
    for &b in unique_buildings(d, civ) {
        out.push(d.buildings[b].prereq_and_tech.into_iter().chain(d.buildings[b].prereq_and_techs.iter().flatten().copied()).collect());
    }
    for pr in d.projects.keys() {
        // (Any one of its techs will do: a piece for each, and none once one is known.)
        if d.projects[pr].prereq_civilization == Some(civ) && !g.team_has_project_tech(g.players[p].team, pr) {
            out.extend(d.projects[pr].techs().map(|t| vec![t]));
        }
    }
    out
}

/// The next tech toward player `p`'s own content: of the piece the least research away (its techs
/// together, `tech_plan::path`), up to [`RESEARCH_TURNS`] at its research rate now, the nearest
/// tech. One piece at a time, so the economy's techs keep the plan's second place
/// (`tech_plan::Step::Economy2Rest`): with all the pieces ahead of them, the civilizations with
/// the most late units (Doviello, Khazad, Clan of Embers) knew 2 to 5 techs fewer at turn 200.
pub fn own_tech(g: &Game, p: PlayerId) -> Option<TechType> {
    let team = g.players[p].team;
    let left = |t: TechType| crate::tech_plan::path(g, p, t).map(|path| path.techs);
    let mut best: Option<(i64, TechType)> = None;
    for mut techs in needs(g, p) {
        techs.retain(|&t| !g.team_is_has_tech(team, Some(t)));
        let Some(paths) = techs.iter().map(|&t| left(t)).collect::<Option<Vec<_>>>() else { continue };
        let cost = |path: &[TechType]| path.iter().map(|&t| crate::tech_plan::effective_left(g, p, t)).sum::<i64>();
        let mut all: Vec<TechType> = paths.iter().flatten().copied().collect();
        all.sort();
        all.dedup();
        let Some((_, first)) = techs.iter().zip(&paths).map(|(&t, path)| (cost(path), t)).min() else { continue };
        let piece = (cost(&all), first);
        if best.map_or(true, |b| piece < b) {
            best = Some(piece);
        }
    }
    let reach = crate::tech_plan::base_rate(g, p) as i64 * RESEARCH_TURNS;
    best.filter(|&(cost, _)| cost <= reach).map(|(_, t)| t)
}

/// Most turns our best city spends on [`first_ritual`].
const RITUAL_TURNS: i32 = 30;

/// The civilization's ritual `name` that moves a failing seal (the Elegy, the Hallowing:
/// `ProjectInfo::seal_turns`), by [`ritual`], at most one for each seal that has started to fail:
/// it must be done before the seal breaks by itself and move it by at least half of what it can. Not
/// for a seal that a unit of ours stands at: ending it there is better, and pays.
pub fn seal_ritual(g: &Game, c: CityId, name: &str) -> Option<crate::production::Choice> {
    let pr = g.d.ty::<ProjectType>(name)?;
    let i = g.doom_next_to_break()?;
    if g.doom.slots[i].holders.contains(&g.cities[c].owner) {
        return None;
    }
    let most = g.doom.slots.iter().filter(|s| s.ordinary() && s.state != ffh_core::deck::doom::DoomState::Waiting).count();
    let choice = ritual(g, c, name, most as i32)?;
    let left = g.doom_turns_left(i)? - g.city_production_turns_left_project(c, pr, 0);
    let change = g.project_seal_turns(pr);
    let moved = if change > 0 { (g.doom_event_turns() - left).min(change) } else { left.min(-change) };
    (left > 0 && moved * 2 >= change.abs()).then_some(choice)
}

/// The ritual project `name` once a game ([`ritual`]).
pub fn first_ritual(g: &Game, c: CityId, name: &str) -> Option<crate::production::Choice> {
    ritual(g, c, name, 1)
}

/// The ritual project `name`, one at a time and `most` a game, though it has no weight for
/// the generic AI (`production::best_project`): in the most productive of our cities that can make
/// it (a Tolerant leader's captured city makes its founder's), at peace, not in danger of falling,
/// not broke, within [`RITUAL_TURNS`].
fn ritual(g: &Game, c: CityId, name: &str, most: i32) -> Option<crate::production::Choice> {
    let p = g.cities[c].owner;
    let team = g.players[p].team;
    let pr = g.d.ty::<ProjectType>(name)?;
    if g.teams[team].project_making[pr] > 0 || g.teams[team].project_count[pr] >= most {
        return None;
    }
    if super::world_spell::war_or_preparing(g, p) || crate::production::financial_trouble(g, p) {
        return None;
    }
    let able = g.players[p].cities.iter().copied().filter(|&o| g.city_can_create(o, pr, false, false));
    let best = able.max_by_key(|&o| (g.city_yield_rate(o, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(o)));
    let can = best == Some(c) && g.city_production_turns_left_project(c, pr, 0) <= RITUAL_TURNS;
    (can && !crate::world_rituals::in_danger(g, c)).then_some(crate::production::Choice::Create(pr))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game_with;

    fn names(civ: &str) -> Vec<&'static str> {
        let d = ffh_data::global();
        unique_buildings(d, d.t::<CivilizationType>(civ)).iter().map(|&b| d.buildings[b].base.type_.as_str()).collect()
    }

    /// A civilization's own buildings are its `PrereqCiv` ones and its version of a common class.
    #[test]
    fn unique_buildings_are_the_civilizations_own() {
        let kuriotates = names("CIVILIZATION_KURIOTATES");
        assert!(kuriotates.contains(&"BUILDING_TAILOR") && kuriotates.contains(&"BUILDING_JEWELER"), "{kuriotates:?}");
        assert!(names("CIVILIZATION_KHAZAD").contains(&"BUILDING_DWARVEN_SMITHY"));
        assert!(names("CIVILIZATION_CALABIM").contains(&"BUILDING_GOVERNORS_MANOR"));
        for b in ["BUILDING_GRANARY", "BUILDING_PALACE_KURIOTATES", "BUILDING_FREAK_SHOW"] {
            assert!(!kuriotates.contains(&b), "{b}");
        }
    }

    /// An own building the estimate finds worthless is still worth building, a harmful one is not,
    /// a common building keeps its value, and so does everything of a human player.
    #[test]
    fn own_buildings_have_a_floor() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_SHEAIM", "CIVILIZATION_MALAKIM"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_found(us, 4, 5);
        g.player_found(them, 12, 5);
        let (c, theirs) = (g.players[us].cities[0], g.players[them].cities[0]);
        let gate = d.t::<BuildingType>("BUILDING_PLANAR_GATE");
        let floor = d.buildings[gate].production_cost * HAMMER / PAYBACK_TURNS;
        g.players[us].human = false;
        // A poor city: the gate takes it long.
        let poor = 3 - g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
        g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, poor);
        let turns = g.city_production_turns_left_building(c, gate, 0);
        assert!(turns > BUILD_TURNS && turns <= 2 * BUILD_TURNS, "{turns}");
        assert_eq!(building_floor(&g, c, gate, 0), floor, "the empire's first");
        g.player_found(us, 7, 8);
        let second = g.players[us].cities[1];
        g.city_set_num_real_building(second, gate, 1);
        assert_eq!(building_floor(&g, c, gate, 0), 0, "too long a build for the second");
        g.city_change_free_specialist_count(c, d.t::<SpecialistType>("SPECIALIST_GREAT_ENGINEER"), 10);
        assert!(g.city_production_turns_left_building(c, gate, 0) <= BUILD_TURNS);
        assert_eq!(building_floor(&g, c, gate, 0), floor);
        assert_eq!(building_floor(&g, c, gate, floor + 1), floor + 1);
        assert_eq!(building_floor(&g, c, gate, -HAMMER), -HAMMER);
        assert_eq!(building_floor(&g, c, d.t::<BuildingType>("BUILDING_GRANARY"), 0), 0);
        assert_eq!(building_floor(&g, theirs, gate, 0), 0, "another civilization's");
        g.players[us].human = true;
        assert_eq!(building_floor(&g, c, gate, 0), 0);
    }

    /// A Tolerant leader's captured city, which makes its founder's projects, does not keep the
    /// Hallowing from our own city, though it is the more productive.
    #[test]
    fn a_captured_city_does_not_keep_the_ritual_from_ours() {
        let (mut g, home, captured) = crate::testkit::tolerant_game(38, "CIVILIZATION_LJOSALFAR");
        let (d, p) = (g.d, PlayerId(0));
        let name = "PROJECT_HALLOWING_OF_THE_ELOHIM";
        let pr = d.t::<ProjectType>(name);
        g.team_set_has_tech(g.players[p].team, d.t::<TechType>("TECH_WAY_OF_THE_WISE"), true, Some(p), false, false);
        let site = g.city_plot(home);
        let seal = g.doom_put("DOOM_BLIGHT", 0, site);
        g.doom.slots[seal].state = ffh_core::deck::doom::DoomState::Running;
        g.doom.slots[seal].ends = Some(g.game_turn() + g.doom_event_turns() - 1);
        g.players[p].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 100;
        g.city_change_base_yield_rate(home, YieldType::YIELD_PRODUCTION, 100);
        g.city_change_base_yield_rate(captured, YieldType::YIELD_PRODUCTION, 300);
        assert!(g.city_yield_rate(captured, YieldType::YIELD_PRODUCTION) > g.city_yield_rate(home, YieldType::YIELD_PRODUCTION));
        assert!(g.city_can_create(home, pr, false, false) && !g.city_can_create(captured, pr, false, false));
        assert_eq!(first_ritual(&g, captured, name), None);
        assert_eq!(first_ritual(&g, home, name), Some(crate::production::Choice::Create(pr)));
    }

    /// The Hallowing for a seal that fails, in time and worth it: one a seal, not with none failing,
    /// nor for one that has all its turns left when it is done, nor where a unit of ours stands.
    #[test]
    fn the_hallowing_is_made_in_time_for_a_failing_seal() {
        use ffh_core::deck::doom::DoomState;
        let (mut g, home, _) = crate::testkit::tolerant_game(38, "CIVILIZATION_LJOSALFAR");
        let (d, p) = (g.d, PlayerId(0));
        let name = "PROJECT_HALLOWING_OF_THE_ELOHIM";
        let pr = d.t::<ProjectType>(name);
        let team = g.players[p].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_WAY_OF_THE_WISE"), true, Some(p), false, false);
        g.players[p].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 100;
        g.city_change_base_yield_rate(home, YieldType::YIELD_PRODUCTION, 1000);
        assert_eq!(seal_ritual(&g, home, name), None, "no seal fails");
        let i = g.doom_put("DOOM_BLIGHT", 0, g.city_plot(home));
        g.doom.slots[i].state = DoomState::Running;
        let build = g.city_production_turns_left_project(home, pr, 0);
        let (run, now) = (g.doom_event_turns(), g.game_turn());
        assert!(build < run / 2, "the fixture: {build} turns");
        let create = Some(crate::production::Choice::Create(pr));
        for (left, want) in [(build, None), (build + 1, create), (build + run, None)] {
            g.doom.slots[i].ends = Some(now + left - 1);
            assert_eq!(seal_ritual(&g, home, name), want, "{left} turns left, {build} to build");
        }
        g.doom.slots[i].ends = Some(now + build);
        g.doom.slots[i].holders = vec![p];
        assert_eq!(seal_ritual(&g, home, name), None, "our unit is at the site");
        g.doom.slots[i].holders.clear();
        g.teams[team].project_count[pr] = 1;
        assert_eq!(seal_ritual(&g, home, name), None, "one for each seal");
    }

    /// No civilization's own content waits for a tech few games reach (docs/PORTING.md, "A
    /// civilization's own content needs no late tech").
    #[test]
    fn own_content_needs_no_late_tech() {
        let d = ffh_data::global();
        let late: Vec<TechType> = [
            "WARHORSES", "MACHINERY", "BLASTING_POWDER", "RAGE", "DIVINE_ESSENCE", "MITHRIL_WORKING", "MITHRIL_WEAPONS", "COMMUNE_WITH_NATURE", "STRENGTH_OF_WILL", "THEOLOGY", "OMNISCIENCE",
            "MALEVOLENT_DESIGNS",
        ]
        .iter()
        .map(|t| d.t::<TechType>(&format!("TECH_{t}")))
        .collect();
        let mut waiting: Vec<String> = Vec::new();
        for civ in d.civilizations.keys().filter(|&c| d.civilizations[c].ai_playable) {
            let units = super::super::unique_units(d, civ).iter().filter(|&&u| d.units[u].prereq_religion.is_none()).map(|&u| (d.type_name(u), super::super::unit_techs(d, &d.units[u])));
            let projects = d.projects.keys().filter(|&pr| d.projects[pr].prereq_civilization == Some(civ)).map(|pr| {
                // (Any one of its techs will do: a late one is no wait beside one that is not.)
                let techs: Vec<TechType> = d.projects[pr].techs().collect();
                (d.type_name(pr), if techs.iter().all(|t| late.contains(t)) { techs } else { Vec::new() })
            });
            let buildings = unique_buildings(d, civ).iter().map(|&b| (d.type_name(b), d.buildings[b].prereq_and_tech.into_iter().collect()));
            for (name, techs) in units.chain(projects).chain(buildings) {
                waiting.extend(techs.iter().filter(|t| late.contains(t)).map(|&t| format!("{}: {name} needs {}", d.type_name(civ), d.type_name(t))));
            }
        }
        assert!(waiting.is_empty(), "{waiting:#?}");
    }

    /// The Illians' own spell, Whiteout, is cast by the Assassin every civilization trains: its tech
    /// is own content for them and for no one else.
    #[test]
    fn the_caster_of_an_own_spell_is_own_content() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_ILLIANS", "CIVILIZATION_BANNOR"]);
        let poisons = d.t::<TechType>("TECH_POISONS");
        for (p, x, own) in [(PlayerId(0), 4, true), (PlayerId(1), 12, false)] {
            g.player_found(p, x, 5);
            assert!(!g.team_is_has_tech(g.players[p].team, Some(poisons)));
            assert_eq!(needs(&g, p).iter().any(|techs| techs.contains(&poisons)), own, "{p:?}");
        }
    }

    /// At war an Illian city trains one Assassin for Whiteout, though its power against cities
    /// is low; one at a time, never under threat. No other civilization does, nor do the Doviello for
    /// the spells that convert their Warriors.
    #[test]
    fn one_caster_of_an_own_spell_is_trained() {
        use crate::production::Choice;
        let d = ffh_data::global();
        let (us, them) = (PlayerId(0), PlayerId(1));
        let assassin = d.t::<UnitType>("UNIT_ASSASSIN");
        for (civ, own) in [("CIVILIZATION_ILLIANS", true), ("CIVILIZATION_BANNOR", false), ("CIVILIZATION_DOVIELLO", false)] {
            let mut g = one_landmass_game_with(5, &[civ, "CIVILIZATION_MALAKIM"]);
            let c = g.player_init_city(us, 4, 5, true, true);
            g.player_init_city(them, 14, 5, true, true);
            let (t0, t1) = (g.players[us].team, g.players[them].team);
            for name in ["TECH_BRONZE_WORKING", "TECH_HUNTING", "TECH_POISONS"] {
                g.team_set_has_tech(t0, d.t::<TechType>(name), true, Some(us), false, false);
            }
            g.team_meet(t0, t1, false);
            g.team_declare_war(t0, t1, false, None);
            g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_HUNTING_LODGE"), 1);
            g.city_set_population(c, 3);
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 30);
            g.players[us].gold_per_turn = 1000;
            assert!(crate::production::civ_enemies_at_war(&g, us));
            assert!(g.city_can_train(c, assassin, false, false, false, false), "{civ}: the fixture");
            let train = own.then_some(Choice::Train(assassin, UnitAIType::UNITAI_ATTACK));
            assert_eq!(own_caster(&g, c, 0), train, "{civ}");
            if !own {
                continue;
            }
            assert_eq!(super::super::production(&crate::Ai::new(), &g, c, 0), train, "the hook asks for it");
            assert_eq!(own_caster(&g, c, 1), None, "under threat");
            let class = d.units[assassin].unit_class_type.unwrap();
            g.players[us].unit_class_making[class] = 1;
            assert_eq!(own_caster(&g, c, 0), None, "one in production");
            g.players[us].unit_class_making[class] = 0;
            g.player_init_unit(us, assassin, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            assert_eq!(own_caster(&g, c, 0), None, "one alive");
        }
    }

    /// No research goes toward the Kuriotates' Airship, which no AI code loads or flies (the entity
    /// audit, F1912): Astronomy was worth 7500 for it.
    #[test]
    fn the_airship_is_no_research_goal() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_KURIOTATES"]);
        let us = PlayerId(0);
        g.player_found(us, 4, 5);
        // Everything known but Astronomy, iron, and a research rate that reaches it.
        let astronomy = d.t::<TechType>("TECH_ASTRONOMY");
        for t in d.techs.keys().filter(|&t| t != astronomy) {
            g.team_set_has_tech(g.players[us].team, t, true, Some(us), false, false);
        }
        let c = g.players[us].cities[0];
        g.city_change_num_bonuses(c, d.t::<BonusType>("BONUS_IRON"), 1);
        g.city_set_population(c, 20);
        g.city_change_free_specialist_count(c, d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"), 60);
        let reach = g.player_calculate_research_rate(us, None) as i64 * RESEARCH_TURNS;
        assert!(crate::tech_plan::effective_left(&g, us, astronomy) <= reach, "the fixture: within reach");
        let airship = d.t::<UnitType>("UNIT_AIRSHIP");
        let techs = super::super::unit_techs(d, &d.units[airship]);
        assert!(techs.contains(&astronomy) && crate::research::can_field(&g, us, airship, &techs), "the rules allow it");
        assert_eq!(own_tech(&g, us), None);
        assert_eq!(super::super::unique_unit_tech_value(&g, us, astronomy), 0);
        // The Airship alone is left out of the units research goes toward.
        for civ in d.civilizations.keys().filter(|&k| d.civilizations[k].ai_playable) {
            for &u in super::super::unique_units(d, civ) {
                assert_eq!(super::super::unused_carrier(&d.units[u]), u == airship, "{}", d.type_name(u));
            }
        }
    }

    /// The goal is the nearest tech of the nearest own content, and none beyond reach; an attacker
    /// no better than one we can train is no goal.
    #[test]
    fn the_nearest_own_content_is_the_goal() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(5, &["CIVILIZATION_KURIOTATES", "CIVILIZATION_KHAZAD"]);
        let us = PlayerId(0);
        g.player_found(us, 4, 5);
        let tech = |name: &str| d.t::<TechType>(name);
        let far = tech("TECH_RELIGIOUS_LAW");
        assert_ne!(own_tech(&g, us), Some(far), "the dragon is out of reach on the first turns");
        // Everything known but Religious Law, at a research rate that reaches it: Eurabatres.
        for t in d.techs.keys().filter(|&t| t != far) {
            g.team_set_has_tech(g.players[us].team, t, true, Some(us), false, false);
        }
        let c = g.players[us].cities[0];
        assert_eq!(own_tech(&g, us), None, "out of reach at the first city's research");
        g.city_set_population(c, 20);
        g.city_change_free_specialist_count(c, d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"), 40);
        assert_eq!(own_tech(&g, us), Some(far));

        // The Khazad's Hornguard hits harder than their Druid.
        let them = PlayerId(1);
        g.player_found(them, 12, 5);
        let c = g.players[them].cities[0];
        for name in ["TECH_IRON_WORKING", "TECH_HORSEBACK_RIDING"] {
            for t in crate::tech_plan::path(&g, them, tech(name)).unwrap().techs {
                g.team_set_has_tech(g.players[them].team, t, true, Some(them), false, false);
            }
        }
        let hornguard = d.t::<UnitType>("UNIT_HORNGUARD");
        let weaker = best_attack(&g, them);
        let hornguards = attack_powers(d, hornguard);
        assert!(weaker[0] < hornguards[0] && weaker[1] < hornguards[1]);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_STABLE"), 1);
        assert_eq!(best_attack(&g, them), hornguards);
        let wants = |g: &Game, name: &str| needs(g, them).iter().any(|techs| techs.contains(&tech(name)));
        assert!(!wants(&g, "TECH_PRIESTHOOD"));
        // The Myconid's attack (140) is above the Hornguard's (132), but by its withdrawal and
        // against cities the Hornguard is better in both roles, and production trains it: no goal,
        // even with a Grove. Without the Stable the Myconid is one.
        assert!(!wants(&g, "TECH_ANIMAL_MASTERY"));
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_GROVE"), 1);
        assert!(!wants(&g, "TECH_ANIMAL_MASTERY"));
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_STABLE"), 0);
        assert!(wants(&g, "TECH_ANIMAL_MASTERY"));
    }
}
