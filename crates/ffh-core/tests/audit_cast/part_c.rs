//! Hyborem's Whisper, Impersonate Leader, Inquisition, Kidnap, Mask, Pirate Cove, Potion of
//! Restoration, Promote Settlement, Release from Cage, Repair, and Resurrection.

use crate::world::{world, US};
use ffh_core::ffh::spell_unmet::{Sought, SpellUnmet};
use ffh_core::structs::SpellTarget;
use ffh_core::unit::SpellRefusal;
use ffh_core::{CityId, Game, PlayerId, PlotIdx, SlotStatus, UnitId};
use ffh_data::*;

const THEM: PlayerId = PlayerId(1);

fn unit(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    let u = g.player_init_unit(p, t, x, y, None, None);
    assert_eq!((g.units[u].x, g.units[u].y), (x, y), "{name}");
    u
}

fn plot(g: &Game, x: i32, y: i32) -> PlotIdx {
    g.map.plot_xy(x, y).expect("on the map")
}

fn give(g: &mut Game, u: UnitId, name: &str) {
    let promotion = g.d.t::<PromotionType>(name);
    g.unit_set_has_promotion(u, promotion, true);
    assert!(g.units[u].has_promotion[promotion], "{name}");
}

fn has(g: &Game, u: UnitId, name: &str) -> bool {
    g.units[u].has_promotion[g.d.t::<PromotionType>(name)]
}

fn learn(g: &mut Game, name: &str) {
    let (team, tech) = (g.players[US].team, g.d.t::<TechType>(name));
    g.team_set_has_tech(team, tech, true, Some(US), false, false);
}

fn meet(g: &mut Game) {
    let (a, b) = (g.players[US].team, g.players[THEM].team);
    g.team_meet(a, b, false);
}

fn at_war(g: &Game) -> bool {
    g.at_war(g.players[US].team, g.players[THEM].team)
}

fn refusal(g: &Game, u: UnitId, name: &str) -> Option<SpellRefusal> {
    g.unit_cast_refusal(u, g.d.t::<SpellType>(name), false)
}

fn unmet(g: &Game, u: UnitId, name: &str) -> Option<SpellUnmet> {
    match refusal(g, u, name) {
        Some(SpellRefusal::Requirement(r)) => Some(r),
        _ => None,
    }
}

/// Orders `u` to cast `name`, which nothing refuses. It costs no gold; a caster that is still
/// there keeps its moves.
fn cast(g: &mut Game, u: UnitId, name: &str) {
    assert_eq!(refusal(g, u, name), None, "{name}");
    let owner = g.units[u].owner;
    let (gold, moves) = (g.players[owner].gold, g.units[u].moves);
    let s = g.d.t::<SpellType>(name);
    g.unit_do_command(u, CommandType::COMMAND_CAST, s.idx() as i32, -1);
    assert_eq!(g.players[owner].gold, gold, "{name}");
    if g.units.contains(u) {
        assert_eq!(g.units[u].moves, moves, "{name}");
    }
}

/// The units of type `name` of player `p`.
fn units_of(g: &Game, p: PlayerId, name: &str) -> Vec<UnitId> {
    let t = g.d.t::<UnitType>(name);
    g.players[p].units.iter().copied().filter(|&u| g.units[u].unit_type == t).collect()
}

#[test]
fn hyborems_whisper_takes_the_best_ashen_veil_city() {
    const WHISPER: &str = "SPELL_HYBOREMS_WHISPER";
    let (mut g, ours) = world("CIVILIZATION_INFERNAL");
    let veil = g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
    // Their capital, the largest, is not taken.
    let mut theirs = Vec::new();
    for (x, y, population) in [(1, 1, 12), (9, 1, 8), (1, 8, 6), (10, 8, 4)] {
        let c = g.player_init_city(THEM, x, y, true, true);
        g.city_set_population(c, population);
        theirs.push(c);
    }
    assert!(g.city_is_capital(theirs[0]));
    for &c in &theirs[..3] {
        g.city_set_has_religion(c, veil, true, false, false);
    }
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    assert_ne!(refusal(&g, caster, WHISPER), None, "the technology is missing");
    learn(&mut g, "TECH_WAY_OF_THE_WICKED");
    let ritual = g.player_grant_world_ritual_pending(US);
    assert_eq!(ritual, Some(g.d.t::<ProjectType>("PROJECT_RITUAL_HYBOREMS_WHISPER")));
    assert!(matches!(unmet(&g, caster, WHISPER), Some(SpellUnmet::Missing(Sought::ReligionCities(3, _, _)))), "two cities and a capital");
    g.city_set_has_religion(theirs[3], veil, true, false, false);
    g.players[US].world_ritual_pending = None;
    assert!(matches!(refusal(&g, caster, WHISPER), Some(SpellRefusal::RitualCharge(_))));
    g.players[US].world_ritual_pending = ritual;
    assert_eq!(g.cf_get_ashen_veil_city(1), Some(theirs[1]));

    let casts = g.players[US].world_spell_casts;
    cast(&mut g, caster, WHISPER);
    let taken = g.map.plots[plot(&g, 9, 1)].plot_city.expect("the city stands");
    assert_eq!(g.cities[taken].owner, US);
    assert!(g.cities[taken].has_religion[veil]);
    assert_eq!(g.players[US].cities.len(), 2);
    assert!(g.players[US].cities.contains(&ours));
    for c in [theirs[0], theirs[2], theirs[3]] {
        assert_eq!(g.cities[c].owner, THEM);
    }
    assert!(g.units[caster].has_casted);
    assert_eq!(g.players[US].world_spell_casts, casts + 1);
    assert_eq!(g.players[US].world_ritual_pending, None, "the charge is spent");
}

#[test]
fn impersonate_leader_swaps_the_players_for_5_to_14_turns() {
    const IMPERSONATE: &str = "SPELL_IMPERSONATE_LEADER";
    let (mut g, ours) = world("CIVILIZATION_BALSERAPHS");
    g.setup.players[0].human = true;
    g.setup.players[0].slot_status = SlotStatus::Taken;
    g.player_update_human(US);
    let theirs = g.player_init_city(THEM, 10, 8, true, true);
    meet(&mut g);
    let guard = unit(&mut g, THEM, "UNIT_WARRIOR", 10, 8);
    assert!(g.unit_can_scrap(guard));
    let home = unit(&mut g, US, "UNIT_GIBBON", 5, 5);
    assert_eq!(unmet(&g, home, IMPERSONATE), Some(SpellUnmet::InOwnCity));
    g.unit_kill(home, false, None);

    let gibbon = unit(&mut g, US, "UNIT_GIBBON", 10, 8);
    g.players[THEM].human = true;
    assert_eq!(unmet(&g, gibbon, IMPERSONATE), Some(SpellUnmet::CityOwnerHuman));
    g.players[THEM].human = false;
    assert!(g.player_can_contact(THEM, US));
    let recovering = g.players[US].recovering.len();
    cast(&mut g, gibbon, IMPERSONATE);
    assert!(!g.units.contains(gibbon), "the caster is used up");
    assert_eq!(g.players[US].recovering.len(), recovering, "for good");
    assert!(g.players[THEM].human && !g.players[US].human);
    assert_eq!(g.players[THEM].real_player, Some(US));
    let timer = g.players[THEM].temp_player_timer;
    assert!((5..=14).contains(&timer), "{timer}");
    assert!(!g.unit_can_scrap(guard), "a borrowed civilization's units are not disbanded");
    assert!(!g.player_can_contact(THEM, US), "nor has it diplomacy");
    assert_eq!((g.cities[ours].owner, g.cities[theirs].owner, g.units[guard].owner), (US, THEM, THEM));
    assert!(!at_war(&g));
}

#[test]
fn inquisition_removes_the_other_religions_and_their_temples_after_3_turns() {
    const INQUISITION: &str = "SPELL_INQUISITION";
    // The state religion, the religions it removes, and the turns of anger it adds.
    let cases: [(&str, &[&str], std::ops::RangeInclusive<i32>); 2] = [
        ("RELIGION_RUNES_OF_KILMORPH", &["RELIGION_FELLOWSHIP_OF_LEAVES", "RELIGION_OCTOPUS_OVERLORDS"], 2..=5),
        ("RELIGION_THE_ORDER", &["RELIGION_FELLOWSHIP_OF_LEAVES"], 0..=3),
    ];
    let temple = |g: &Game, r: ReligionType| {
        let name = [
            ("RELIGION_RUNES_OF_KILMORPH", "BUILDING_TEMPLE_OF_KILMORPH"),
            ("RELIGION_FELLOWSHIP_OF_LEAVES", "BUILDING_TEMPLE_OF_LEAVES"),
            ("RELIGION_OCTOPUS_OVERLORDS", "BUILDING_TEMPLE_OF_THE_OVERLORDS"),
            ("RELIGION_THE_ORDER", "BUILDING_TEMPLE_OF_THE_ORDER"),
            ("RELIGION_THE_EMPYREAN", "BUILDING_TEMPLE_OF_THE_EMPYREAN"),
        ];
        let (_, b) = name.iter().find(|(n, _)| g.d.t::<ReligionType>(n) == r).expect("a temple");
        g.d.t::<BuildingType>(b)
    };
    for (state, removed, anger) in cases {
        for draws in 0..4 {
            let (mut g, c) = world("CIVILIZATION_BANNOR");
            for _ in 0..draws {
                g.soren_rand_num(100, "another draw");
            }
            let state = g.d.t::<ReligionType>(state);
            let removed: Vec<ReligionType> = removed.iter().map(|r| g.d.t::<ReligionType>(r)).collect();
            let holy = g.d.t::<ReligionType>("RELIGION_THE_EMPYREAN");
            let other = g.player_init_city(US, 1, 1, true, true);
            // The first city with a religion is its holy city.
            for &r in removed.iter().chain([&state]) {
                g.city_set_has_religion(other, r, true, false, false);
                assert!(g.city_is_holy_city(other, r));
            }
            for &r in [holy, state].iter().chain(&removed) {
                g.city_set_has_religion(c, r, true, false, false);
                let b = temple(&g, r);
                g.city_set_num_real_building(c, b, 1);
            }
            assert!(g.city_is_holy_city(c, holy));
            let monument = g.d.t::<BuildingType>("BUILDING_MONUMENT");
            g.city_set_num_real_building(c, monument, 1);
            g.player_change_state_religion_count(US, 1);
            g.player_set_last_state_religion(US, Some(state));
            assert_eq!(g.player_get_state_religion(US), Some(state));

            let priest = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
            assert!(matches!(refusal(&g, priest, INQUISITION), Some(SpellRefusal::Promotion(_))));
            give(&mut g, priest, "PROMOTION_INQUISITOR");
            let idle = unit(&mut g, US, "UNIT_WARRIOR", 1, 1);
            give(&mut g, idle, "PROMOTION_INQUISITOR");
            assert_eq!(unmet(&g, idle, INQUISITION), Some(SpellUnmet::Missing(Sought::ReligionToRemove)), "only holy ones");
            // Theirs has no state religion.
            g.player_init_city(THEM, 10, 8, true, true);
            let abroad = unit(&mut g, US, "UNIT_WARRIOR", 10, 8);
            give(&mut g, abroad, "PROMOTION_INQUISITOR");
            assert_eq!(unmet(&g, abroad, INQUISITION), Some(SpellUnmet::StateReligionDiffers));

            let before = g.cities[c].hurry_anger_timer;
            let other_before = g.cities[other].hurry_anger_timer;
            cast(&mut g, priest, INQUISITION);
            for left in [3, 2, 1] {
                assert_eq!(g.unit_get_immobile_timer(priest), left);
                assert!(removed.iter().all(|&r| g.cities[c].has_religion[r]), "not yet");
                g.unit_do_turn(priest);
            }
            assert_eq!((g.unit_get_immobile_timer(priest), g.units[priest].delayed_spell), (0, None));
            assert!(g.units[priest].has_casted);
            for &r in &removed {
                assert!(!g.cities[c].has_religion[r]);
                assert_eq!(g.cities[c].num_real_building[temple(&g, r)], 0);
                assert!(g.cities[other].has_religion[r], "another city keeps it");
            }
            for r in [holy, state] {
                assert!(g.cities[c].has_religion[r]);
                assert_eq!(g.cities[c].num_real_building[temple(&g, r)], 1);
            }
            assert_eq!(g.cities[c].num_real_building[monument], 1);
            let gained = g.cities[c].hurry_anger_timer - before;
            assert!(anger.contains(&gained), "{gained}");
            assert_eq!(g.cities[other].hurry_anger_timer, other_before);
        }
    }
}

#[test]
fn kidnap_takes_a_great_person_or_starts_a_war() {
    const KIDNAP: &str = "SPELL_KIDNAP";
    let (mut g, _) = world("CIVILIZATION_SVARTALFAR");
    let theirs = g.player_init_city(THEM, 10, 8, true, true);
    meet(&mut g);
    assert!(!at_war(&g));
    let merchant = g.d.t::<SpecialistType>("SPECIALIST_GREAT_MERCHANT");
    let home = unit(&mut g, US, "UNIT_RANGER", 5, 5);
    assert_eq!(unmet(&g, home, KIDNAP), Some(SpellUnmet::InTeamCity));
    g.unit_kill(home, false, None);
    let ranger = unit(&mut g, US, "UNIT_RANGER", 10, 8);
    assert_eq!(unmet(&g, ranger, KIDNAP), Some(SpellUnmet::Missing(Sought::SettledGreatPerson)));
    let settled = g.cities[theirs].free_specialist_count[merchant];
    g.city_change_free_specialist_count(theirs, merchant, 2);
    let start = g.save();

    let (mut taken, mut sent_home, mut killed) = (0, 0, 0);
    for draws in 0..200 {
        let mut g = Game::load(g.d, &start).unwrap();
        for _ in 0..draws {
            g.soren_rand_num(100, "another draw");
        }
        cast(&mut g, ranger, KIDNAP);
        let left = g.cities[theirs].free_specialist_count[merchant] - settled;
        let merchants = units_of(&g, US, "UNIT_MERCHANT");
        if left == 1 {
            taken += 1;
            assert_eq!(merchants.len(), 1);
            assert_eq!((g.units[merchants[0]].x, g.units[merchants[0]].y), (10, 8));
            assert_eq!((g.units[ranger].x, g.units[ranger].y), (10, 8));
            assert!(g.units[ranger].has_casted);
            assert!(!at_war(&g), "unnoticed");
        } else {
            assert_eq!(left, 2);
            assert!(merchants.is_empty());
            assert!(at_war(&g), "a failure is an act of war");
            if g.units.contains(ranger) {
                sent_home += 1;
                assert_eq!((g.units[ranger].x, g.units[ranger].y), (5, 5), "in the capital");
                assert!(g.units[ranger].has_casted);
            } else {
                killed += 1;
            }
        }
        assert_eq!(g.cities[theirs].owner, THEM);
        if taken > 0 && sent_home > 0 && killed > 0 {
            break;
        }
    }
    assert!(taken > 0 && sent_home > 0 && killed > 0, "{taken} {sent_home} {killed}");
}

/// A Hunter at (3, 3) that can cast Mask.
fn masker() -> (Game, UnitId) {
    let (mut g, _) = world("CIVILIZATION_SVARTALFAR");
    learn(&mut g, "TECH_DECEPTION");
    let hunter = unit(&mut g, US, "UNIT_HUNTER", 3, 3);
    g.units[hunter].religion = Some(g.d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS"));
    (g, hunter)
}

#[test]
fn mask_hides_the_casters_nationality() {
    const MASK: &str = "SPELL_MASK";
    let (mut g, hunter) = masker();
    let friend = unit(&mut g, US, "UNIT_HUNTER", 3, 3);
    assert!(matches!(refusal(&g, friend, MASK), Some(SpellRefusal::UnitReligion(_))));
    let group = g.units[friend].group;
    g.unit_join_group(hunter, group, true);
    assert_eq!(unmet(&g, hunter, MASK), Some(SpellUnmet::InGroup));
    g.unit_join_group(hunter, None, true);

    assert!(!g.unit_is_hidden_nationality(hunter));
    cast(&mut g, hunter, MASK);
    assert!(has(&g, hunter, "PROMOTION_HIDDEN_NATIONALITY") && g.unit_is_hidden_nationality(hunter));
    assert!(!has(&g, friend, "PROMOTION_HIDDEN_NATIONALITY"), "the caster only");
    assert!(g.units[hunter].has_casted);
    assert!(!g.units[friend].has_casted);
    g.units[hunter].has_casted = false;
    assert_eq!(unmet(&g, hunter, MASK), Some(SpellUnmet::HiddenNationality));
}

#[test]
fn a_potion_of_restoration_gives_the_cast_back_once() {
    const POTION: &str = "SPELL_POTION_OF_RESTORATION";
    const HELD: &str = "PROMOTION_POTION_OF_RESTORATION";
    let (mut g, hunter) = masker();
    let friend = unit(&mut g, US, "UNIT_HUNTER", 3, 3);
    give(&mut g, friend, HELD);
    g.units[friend].has_casted = true;
    assert!(matches!(refusal(&g, hunter, POTION), Some(SpellRefusal::Promotion(_))));
    give(&mut g, hunter, HELD);
    assert_eq!(refusal(&g, hunter, POTION), Some(SpellRefusal::NotCast));
    cast(&mut g, hunter, "SPELL_MASK");
    assert!(g.units[hunter].has_casted);

    cast(&mut g, hunter, POTION);
    assert!(!g.units[hunter].has_casted, "it can cast again");
    assert!(!has(&g, hunter, HELD), "the potion is drunk");
    assert!(has(&g, friend, HELD) && g.units[friend].has_casted, "the caster only");
    assert!(matches!(refusal(&g, hunter, POTION), Some(SpellRefusal::Promotion(_))));

    // A temporary unit drinks nothing.
    g.units[friend].duration = 3;
    assert_eq!(refusal(&g, friend, POTION), Some(SpellRefusal::Duration));
}

#[test]
fn a_work_boat_becomes_a_pirate_cove() {
    const COVE: &str = "SPELL_PIRATE_COVE";
    let (mut g, _) = world("CIVILIZATION_LANUN");
    let coast = g.d.t::<TerrainType>("TERRAIN_COAST");
    for x in 0..12 {
        for y in 0..3 {
            let q = plot(&g, x, y);
            g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
            g.plot_set_terrain_type(q, coast, false);
        }
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let cove = g.d.t::<ImprovementType>("IMPROVEMENT_PIRATE_COVE");
    let boat = unit(&mut g, US, "UNIT_WORKBOAT", 2, 1);
    let (here, near, far) = (plot(&g, 2, 1), plot(&g, 4, 1), plot(&g, 5, 1));
    g.plot_set_owner(here, None, false, false);
    assert_eq!(unmet(&g, boat, COVE), Some(SpellUnmet::NotInOwnBorders));
    for q in [here, near, far] {
        g.plot_set_owner(q, Some(US), false, false);
    }
    cast(&mut g, boat, COVE);
    assert_eq!(g.map.plots[here].improvement_type, Some(cove));
    assert_eq!(g.map.plots[here].owner, Some(US));
    assert!(!g.units.contains(boat), "the boat is used up");
    assert_eq!(g.map.plot_ids().filter(|&q| g.map.plots[q].improvement_type == Some(cove)).count(), 1);

    let second = unit(&mut g, US, "UNIT_WORKBOAT", 4, 1);
    assert_eq!(unmet(&g, second, COVE), Some(SpellUnmet::ImprovementWithin(cove, 2)));
    let third = unit(&mut g, US, "UNIT_WORKBOAT", 5, 1);
    assert_eq!(refusal(&g, third, COVE), None, "3 tiles away");
}

#[test]
fn promote_settlement_makes_a_full_city_up_to_the_limit() {
    const PROMOTE: &str = "SPELL_PROMOTE_SETTLEMENT";
    let (mut g, capital) = world("CIVILIZATION_KURIOTATES");
    g.players[US].max_cities = 1;
    let (a, b): (CityId, CityId) = (g.player_init_city(US, 9, 5, true, true), g.player_init_city(US, 1, 1, true, true));
    assert!(!g.cities[capital].settlement && g.cities[a].settlement && g.cities[b].settlement);
    let settlement_radius = g.cities[b].plot_radius;
    assert!(settlement_radius < 3);
    let mayor = unit(&mut g, US, "UNIT_WARRIOR", 9, 5);
    assert_eq!(unmet(&g, mayor, PROMOTE), Some(SpellUnmet::CityLimit(1)));
    g.players[US].max_cities = 2;
    let at_home = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    assert_eq!(unmet(&g, at_home, PROMOTE), Some(SpellUnmet::NotInSettlement));

    cast(&mut g, mayor, PROMOTE);
    assert!(!g.cities[a].settlement);
    assert_eq!((g.cities[a].plot_radius, g.city_num_city_plots(a)), (3, 37));
    assert_eq!(g.player_full_cities(US, None), 2);
    assert!(g.units[mayor].has_casted);
    assert!(g.cities[b].settlement);
    assert_eq!(g.cities[b].plot_radius, settlement_radius);
    let last = unit(&mut g, US, "UNIT_WARRIOR", 1, 1);
    assert_eq!(unmet(&g, last, PROMOTE), Some(SpellUnmet::CityLimit(2)));
}

#[test]
fn release_from_cage_frees_all_but_enemies_and_removes_the_cage() {
    const RELEASE: &str = "SPELL_RELEASE_FROM_CAGE";
    for war in [false, true] {
        let (mut g, _) = world("CIVILIZATION_BANNOR");
        meet(&mut g);
        let cage = g.d.t::<ImprovementType>("IMPROVEMENT_CAGE");
        let here = plot(&g, 2, 2);
        let rescuer = unit(&mut g, US, "UNIT_WARRIOR", 2, 2);
        assert_eq!(refusal(&g, rescuer, RELEASE), Some(SpellRefusal::Improvement(cage)));
        g.plot_set_improvement_type(here, Some(cage));
        let ours = unit(&mut g, US, "UNIT_WARRIOR", 2, 2);
        let theirs = unit(&mut g, THEM, "UNIT_WARRIOR", 2, 2);
        let elsewhere = unit(&mut g, US, "UNIT_WARRIOR", 2, 4);
        for u in [ours, theirs, elsewhere] {
            give(&mut g, u, "PROMOTION_HELD");
            assert!(g.unit_is_held(u));
        }
        // (Set by hand: a declaration could part the units.)
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.teams[a].at_war[b] = war;
        g.teams[b].at_war[a] = war;
        assert_eq!(at_war(&g), war);
        assert_ne!(refusal(&g, ours, RELEASE), None, "a Held unit casts nothing");

        cast(&mut g, rescuer, RELEASE);
        assert_eq!(g.map.plots[here].improvement_type, None);
        assert!(!g.unit_is_held(ours) && !has(&g, ours, "PROMOTION_HELD"));
        assert_eq!(g.unit_is_held(theirs), war);
        assert!(g.unit_is_held(elsewhere));
        assert!(g.units[rescuer].has_casted);
        assert!(!g.units[ours].has_casted);
    }
}

#[test]
fn repair_mends_golems_ships_and_siege_engines_by_20() {
    const REPAIR: &str = "SPELL_REPAIR";
    let (mut g, _) = world("CIVILIZATION_LUCHUIRP");
    // The city is a port.
    let sea = plot(&g, 6, 5);
    let coast = g.d.t::<TerrainType>("TERRAIN_COAST");
    g.plot_set_plot_type(sea, PlotType::PLOT_OCEAN, false);
    g.plot_set_terrain_type(sea, coast, false);
    g.map_recalculate_areas();
    let adept = unit(&mut g, US, "UNIT_ADEPT", 5, 5);
    for promotion in ["PROMOTION_DWARF", "PROMOTION_ENCHANTMENT1"] {
        give(&mut g, adept, promotion);
    }
    let golem = unit(&mut g, US, "UNIT_WOOD_GOLEM", 5, 5);
    let ship = unit(&mut g, US, "UNIT_GALLEY", 5, 5);
    let engine = unit(&mut g, US, "UNIT_CATAPULT", 5, 5);
    let warrior = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let far = unit(&mut g, US, "UNIT_WOOD_GOLEM", 4, 5);
    g.unit_set_damage(warrior, 50, None);
    g.unit_set_damage(far, 50, None);
    assert!(matches!(unmet(&g, adept, REPAIR), Some(SpellUnmet::Missing(Sought::RepairTarget(..)))), "none is damaged");
    g.unit_set_damage(golem, 50, None);
    g.unit_set_damage(ship, 30, None);
    g.unit_set_damage(engine, 10, None);

    cast(&mut g, adept, REPAIR);
    let damage = [golem, ship, engine, warrior, far].map(|u| g.units[u].damage);
    assert_eq!(damage, [30, 10, 0, 50, 50]);
    assert!(g.units[adept].has_casted);
    assert_eq!(refusal(&g, adept, REPAIR), Some(SpellRefusal::HasCast));

    let man = unit(&mut g, US, "UNIT_ADEPT", 5, 5);
    g.unit_set_has_promotion(man, g.d.t::<PromotionType>("PROMOTION_DWARF"), false);
    give(&mut g, man, "PROMOTION_ENCHANTMENT1");
    assert!(matches!(refusal(&g, man, REPAIR), Some(SpellRefusal::Promotion(_))), "dwarves only");
}

#[test]
fn resurrection_returns_the_chosen_dead_unit_after_7_turns() {
    const RESURRECTION: &str = "SPELL_RESSURECTION";
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let caster = unit(&mut g, US, "UNIT_ADEPT", 3, 3);
    assert!(matches!(refusal(&g, caster, RESURRECTION), Some(SpellRefusal::Promotion(_))));
    give(&mut g, caster, "PROMOTION_LIFE3");
    assert_eq!(refusal(&g, caster, RESURRECTION), Some(SpellRefusal::NoTarget));

    let champion = unit(&mut g, US, "UNIT_CHAMPION", 5, 5);
    give(&mut g, champion, "PROMOTION_COMBAT1");
    g.unit_set_experience(champion, 12, -1);
    g.unit_set_level(champion, 3);
    let warrior = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    for u in [warrior, champion] {
        g.unit_set_damage(u, g.d.defines.max_hit_points, Some(THEM));
        if g.units.contains(u) {
            g.unit_do_delayed_death(u);
        }
        assert!(!g.units.contains(u));
    }
    let s = g.d.t::<SpellType>(RESURRECTION);
    let choice = SpellTarget::Choice(champion.0 as i32);
    assert_eq!(g.unit_spell_targets(caster, s).len(), 2);
    assert!(g.unit_can_cast_at(caster, s, choice));

    let gold = g.players[US].gold;
    let moves = g.units[caster].moves;
    g.unit_cast_at(caster, s, choice);
    assert!(g.units[caster].has_casted);
    assert_eq!((g.units[caster].moves, g.players[US].gold), (moves, gold));
    for left in (1..=7).rev() {
        assert_eq!(g.unit_get_immobile_timer(caster), left);
        assert!(units_of(&g, US, "UNIT_CHAMPION").is_empty(), "not yet");
        g.unit_do_turn(caster);
    }
    assert_eq!((g.unit_get_immobile_timer(caster), g.units[caster].delayed_spell), (0, None));
    assert_eq!((g.units[caster].x, g.units[caster].y), (3, 3));
    let back = units_of(&g, US, "UNIT_CHAMPION");
    assert_eq!(back.len(), 1);
    let back = back[0];
    assert_eq!((g.units[back].x, g.units[back].y), (3, 3), "on the caster's tile");
    assert!(has(&g, back, "PROMOTION_COMBAT1"));
    assert_eq!((g.units[back].level, g.units[back].experience), (3, 12));
    assert!(units_of(&g, US, "UNIT_WARRIOR").is_empty(), "the chosen one only");
    assert_eq!(g.players[US].fallen.len(), 1);
    assert_eq!(g.players[US].gold, gold);
}
