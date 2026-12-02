//! This game's tier-1 roots (docs/EARLY_UNITS.md, "Tier-1 roots"): an Apprentice knows no sphere
//! and casts only the magic bolt in a battle; an Novice upgrades to a Disciple only where its
//! owner could train that Disciple (its religion's tech and the religion in the city). Situations
//! built by hand on a duel map.

use ffh_core::ffh::events::is_apprentice_type;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// A duel game with no barbarians, the starting units gone; player 0 has a city on its first
/// unit's plot and plenty of gold.
fn world() -> (Game, PlayerId, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    let p0 = PlayerId(0);
    let start = g.players[p0].units.first().copied().expect("a starting unit");
    let (x, y) = (g.units[start].x, g.units[start].y);
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let city = g.player_init_city(p0, x, y, true, true);
    g.players[p0].gold = 100_000;
    g.players[p0].turn_active = true;
    (g, p0, city)
}

fn unit_in(g: &mut Game, p: PlayerId, c: CityId, name: &str) -> UnitId {
    let ty = g.d.t::<UnitType>(name);
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    g.player_init_unit(p, ty, x, y, None, None)
}

#[test]
fn an_apprentice_knows_no_sphere() {
    let (mut g, p0, c) = world();
    let d = g.d;
    let apprentice = unit_in(&mut g, p0, c, "UNIT_APPRENTICE");
    let adept = unit_in(&mut g, p0, c, "UNIT_ADEPT");
    assert!(is_apprentice_type(d, g.units[apprentice].unit_type));
    assert!(!is_apprentice_type(d, g.units[adept].unit_type));
    let channeling = d.t::<PromotionType>("PROMOTION_CHANNELING1");
    assert!(g.units[adept].has_promotion[channeling]);
    assert!(!g.units[apprentice].has_promotion[channeling]);
    // No sphere promotion, and none it could take: every one needs Channeling.
    let spheres: Vec<PromotionType> = d.promotions.keys().filter(|&pr| d.promotions[pr].promotion_prereq_and == Some(channeling) || d.promotions[pr].prereq_promotion == Some(channeling)).collect();
    assert!(spheres.len() >= 15, "{}", spheres.len());
    for &pr in &spheres {
        assert!(!g.units[apprentice].has_promotion[pr], "{}", d.type_name(pr));
        assert!(!g.unit_can_acquire_promotion(apprentice, pr), "{}", d.type_name(pr));
    }
    // In a battle it casts the magic bolt: no damage spell, heal, charm or summon.
    let spells = g.unit_battle_spells(apprentice);
    assert_eq!((spells.attack, spells.heal, spells.charms.len()), (None, None, 0));
    assert!(g.unit_battle_summons(apprentice).is_empty());
    // No experience each turn.
    let xp = g.units[apprentice].experience;
    g.unit_do_turn(apprentice);
    assert_eq!(g.units[apprentice].experience, xp);
}

#[test]
fn an_novice_upgrades_to_a_disciple_its_owner_could_train() {
    let (mut g, p0, c) = world();
    let d = g.d;
    let novice = unit_in(&mut g, p0, c, "UNIT_NOVICE");
    let disciple = d.t::<UnitType>("UNIT_DISCIPLE_EMPYREAN");
    let religion = d.t::<ReligionType>("RELIGION_THE_EMPYREAN");
    let tech = d.units[disciple].prereq_and_tech.expect("the Disciple's tech");
    assert!(!g.unit_can_upgrade(novice, Some(disciple), false), "no religion tech");
    let team = g.players[p0].team;
    g.team_set_has_tech(team, tech, true, Some(p0), false, false);
    if let Some(b) = d.units[disciple].prereq_building {
        g.city_set_num_real_building(c, b, 1);
    }
    assert!(!g.unit_can_upgrade(novice, Some(disciple), false), "the religion is not in the city");
    g.city_set_has_religion(c, religion, true, false, false);
    assert!(g.unit_can_upgrade(novice, Some(disciple), false), "{:?}", g.unit_upgrade_refusal(novice, Some(disciple), false));
    // Never to another class's unit.
    assert!(!g.unit_can_upgrade(novice, Some(d.t::<UnitType>("UNIT_ADEPT")), false));
}

#[test]
fn mystic_needs_elder_council_mender_needs_herbalist_slinger_ungated_and_militia_upgrades() {
    let (mut g, p0, c) = world();
    let d = g.d;
    let slinger = d.t::<UnitType>("UNIT_SLINGER");
    let mystic = d.t::<UnitType>("UNIT_APPRENTICE");
    let mender = d.t::<UnitType>("UNIT_NOVICE");
    let militia_ty = d.t::<UnitType>("UNIT_MILITIA");
    let warrior = d.civ_unit(g.player_get_civilization_type(p0).unwrap(), d.t::<UnitClassType>("UNITCLASS_WARRIOR")).unwrap();
    // Slinger is trainable immediately; Mystic and Mender wait for Elder Council and Herbalist.
    assert!(g.city_can_train(c, slinger, false, false, false, false));
    assert!(!g.city_can_train(c, mystic, false, false, false, false));
    assert!(!g.city_can_train(c, mender, false, false, false, false));
    assert!(!g.city_can_train(c, militia_ty, false, false, false, false));
    // Add Elder Council -> Mystic unlocked; add Herbalist -> Mender unlocked.
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_ELDER_COUNCIL"), 1);
    assert!(g.city_can_train(c, mystic, false, false, false, false));
    assert!(!g.city_can_train(c, mender, false, false, false, false));
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_HERBALIST"), 1);
    assert!(g.city_can_train(c, mender, false, false, false, false));
    // Militia cannot be trained, and upgrades to the civ's Warrior.
    let militia = unit_in(&mut g, p0, c, "UNIT_MILITIA");
    assert!(g.unit_can_upgrade(militia, Some(warrior), false), "{:?}", g.unit_upgrade_refusal(militia, Some(warrior), false));
}
