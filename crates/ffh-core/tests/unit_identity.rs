//! Unit cosmetics use the recruiting civilization and never affect the rules.
mod military;
use ffh_core::game::Game;
use ffh_core::ids::PlayerId;
use ffh_core::unit::UnitSex;
use military::*;
use std::collections::BTreeSet;

#[test]
fn every_real_civilization_has_two_distinct_single_name_lists() {
    let d = ffh_data::global();
    let mut pools = BTreeSet::new();
    for c in d.civilizations.keys() {
        let civ = &d.civilizations[c];
        if d.type_name(c) == "CIVILIZATION_RANDOM" {
            continue;
        }
        let mut seen = BTreeSet::new();
        for names in [&civ.male_names, &civ.female_names] {
            assert!(
                names.len() >= 24 && pools.insert(names),
                "{}",
                d.type_name(c)
            );
            assert!(
                names.windows(2).all(|w| w[0] < w[1]),
                "unsorted names in {}",
                d.type_name(c)
            );
            for name in names {
                assert!(
                    seen.insert(name) && !name.is_empty() && name.chars().all(char::is_alphabetic),
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn recruits_use_their_own_culture_and_keep_names_and_appearance_across_replacements() {
    let mut w = world();
    let mut seen = BTreeSet::new();
    let mut both = [false; 2];
    for i in 0..32 {
        let u = w.unit(
            ["UNIT_MILITIA", "UNIT_ARCHER", "UNIT_ADEPT", "UNIT_WORKER"][i % 4],
            10,
            6,
        );
        let unit = &w.g.units[u];
        let civ = &w.g.d.civilizations[w.g.unit_get_civilization_type(u)];
        let female = unit.sex == UnitSex::Female;
        both[female as usize] = true;
        assert_ne!(unit.sex, UnitSex::Unspecified);
        let pool = if female {
            &civ.female_names
        } else {
            &civ.male_names
        };
        assert!(pool.contains(&unit.name) && seen.insert(unit.name.clone()));
        assert_eq!(w.g.unit_appearance(u).sex, unit.sex);
    }
    assert_eq!(both, [true, true]);
    let old = w.unit("UNIT_WARRIOR", 10, 6);
    let name = w.g.units[old].name.clone();
    let sex = w.g.units[old].sex;
    let mut g = Game::load(w.g.d, &w.g.save()).unwrap();
    let new = g.player_init_unit(PlayerId(1), w.ty("UNIT_AXEMAN"), 12, 6, None, None);
    g.unit_convert(new, old);
    assert_eq!(g.units[new].name, name);
    assert_eq!(g.unit_appearance(new).sex, sex);
    assert_eq!(g.unit_get_name(new), format!("{name} (Axeman)"));
}

#[test]
fn a_fawn_keeps_her_identity_when_upgrading_to_a_satyr() {
    let mut w = world();
    let fawn = (0..32)
        .find_map(|_| {
            let u = w.unit("UNIT_FAWN", 10, 6);
            (w.g.units[u].sex == UnitSex::Female).then_some(u)
        })
        .expect("a female Fawn");
    let name = w.g.units[fawn].name.clone();
    let satyr = w.unit("UNIT_SATYR", 10, 6);
    assert_eq!(w.g.units[satyr].sex, UnitSex::Male);
    w.g.unit_convert(satyr, fawn);
    assert_eq!(w.g.units[satyr].name, name);
    assert_eq!(w.g.unit_appearance(satyr).sex, UnitSex::Female);
}

#[test]
fn a_captured_settler_keeps_the_original_identity_as_a_worker() {
    let mut w = world();
    let settler =
        w.g.player_init_unit(PlayerId(1), w.ty("UNIT_SETTLER"), 10, 6, None, None);
    let name = w.g.units[settler].name.clone();
    let sex = w.g.units[settler].sex;
    assert!(!name.is_empty());
    let captured = w.g.units.next_id();
    w.g.unit_set_capturing_player(settler, Some(P0));
    w.g.unit_kill(settler, false, None);
    let unit = &w.g.units[captured];
    assert_eq!(unit.owner, P0);
    assert_eq!(unit.unit_type, w.ty("UNIT_WORKER"));
    assert_eq!(unit.name, name);
    assert_eq!(unit.sex, sex);
}

#[test]
fn fixed_characters_animals_and_machines_keep_their_original_art_and_names() {
    let mut w = world();
    for key in [
        "UNIT_DONAL",
        "UNIT_BARNAXUS",
        "UNIT_WOLF",
        "UNIT_CATAPULT",
        "UNIT_MUD_GOLEM",
        "UNIT_SKELETON",
    ] {
        let u = w.unit(key, 10, 6);
        assert_eq!(w.g.units[u].sex, UnitSex::Unspecified, "{key}");
        assert!(w.g.units[u].name.is_empty(), "{key}");
    }
    for key in [
        "UNIT_TOWN_GUARD",
        "UNIT_HILL_GIANT",
        "UNIT_CLAN_GIANT",
        "UNIT_DJINN",
        "UNIT_WEREWOLF",
        "UNIT_CHARIOT",
    ] {
        let u = w.unit(key, 10, 6);
        assert_ne!(w.g.units[u].sex, UnitSex::Unspecified, "{key}");
        assert!(!w.g.units[u].name.is_empty(), "{key}");
    }
    let great = w.unit("UNIT_ARTIST", 10, 6);
    assert_eq!(w.g.units[great].sex, UnitSex::Unspecified);
    assert!(w.g.great_people_born.contains(&w.g.units[great].name));
}

#[test]
fn large_armies_exhaust_their_names_evenly_before_repeating() {
    let mut w = world();
    let mut counts = std::collections::BTreeMap::new();
    // The fixture's cities have their own named guards.
    for &id in &w.g.players[P0].units {
        let unit = &w.g.units[id];
        if unit.sex != UnitSex::Unspecified {
            *counts.entry(unit.name.clone()).or_insert(0) += 1;
        }
    }
    for _ in 0..240 {
        let u = w.unit("UNIT_MILITIA", 10, 6);
        let unit = &w.g.units[u];
        let civ = &w.g.d.civilizations[w.g.unit_get_civilization_type(u)];
        let pool = if unit.sex == UnitSex::Female {
            &civ.female_names
        } else {
            &civ.male_names
        };
        let least = pool
            .iter()
            .map(|n| counts.get(n).copied().unwrap_or(0))
            .min()
            .unwrap();
        let count = counts.entry(unit.name.clone()).or_insert(0);
        assert_eq!(*count, least, "{} was used too soon", unit.name);
        *count += 1;
    }
    assert!(counts.values().any(|&count| count > 1));
}

#[test]
fn named_roles_with_a_fixed_sex_still_get_a_single_given_name() {
    let mut w = world();
    for (key, sex) in [
        ("UNIT_SATYR", UnitSex::Male),
        ("UNIT_MOBIUS_WITCH", UnitSex::Female),
        ("UNIT_SUCCUBUS", UnitSex::Female),
        ("UNIT_VALKYRIE", UnitSex::Female),
        ("UNIT_COURTESAN", UnitSex::Female),
        ("UNIT_SON_OF_THE_INFERNO", UnitSex::Male),
    ] {
        let u = w.unit(key, 10, 6);
        assert_eq!(w.g.units[u].sex, sex, "{key}");
        assert_eq!(w.g.units[u].name.split_whitespace().count(), 1);
    }
}

#[test]
fn named_characters_from_projects_keep_their_original_names_and_figures() {
    let mut w = world();
    for (project, names) in [
        (
            "PROJECT_THE_WHITE_HAND",
            ["Dumannios", "Riuros", "Anagantios"],
        ),
        ("PROJECT_PACT_OF_THE_NILHORN", ["Larry", "Curly", "Moe"]),
    ] {
        let project = w.g.d.t::<ffh_data::ProjectType>(project);
        w.g.ev_project_built(w.home, project);
        for name in names {
            let character = w.g.units.iter().find(|(_, unit)| unit.name == name);
            let (_, unit) = character.unwrap_or_else(|| panic!("missing {name}"));
            assert_eq!(unit.sex, UnitSex::Unspecified);
        }
    }
}
