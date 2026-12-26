//! The starting squad (`start_squads`, docs/START.md): every playable civilization starts with one
//! squad of tier-1 units of its own (the field squad; the capital's guards are its home defence);
//! FFH2's free Warriors stand in it.

use ffh_data::*;

fn d() -> &'static GameData {
    global()
}

fn uct(name: &str) -> UnitClassType {
    d().t(name)
}

fn civ(name: &str) -> &'static CivilizationInfo {
    &d().civilizations[d().t::<CivilizationType>(name)]
}

/// The civilizations a game starts with: playable, not the random pick.
fn starting_civs() -> Vec<CivilizationType> {
    let random = d().t::<CivilizationType>("CIVILIZATION_RANDOM");
    d().civilizations.keys().filter(|&c| c != random && d().civilizations[c].playable).collect()
}

#[test]
fn every_playable_civilization_has_one_squad_it_can_field() {
    let warrior = uct("UNITCLASS_WARRIOR");
    let militia = uct("UNITCLASS_MILITIA");
    let civs = starting_civs();
    assert_eq!(civs.len(), 19, "the playable civilizations");
    for c in civs {
        let info = &d().civilizations[c];
        let name = &info.base.type_;
        assert_eq!(info.start_squads.len(), 1, "{name}: one squad");
        for squad in &info.start_squads {
            let mut filled = 0;
            for &k in squad {
                let unit = d().civ_unit(c, k).unwrap_or_else(|| panic!("{name}: lacks {}", d().unit_classes[k].base.type_));
                assert_eq!(d().units[unit].tier, 1, "{name}: {} is tier 1", d().units[unit].base.type_);
                filled += 1 + d().units[unit].large as i32;
            }
            let places = d().defines.engagement_squad_places_base + info.squad_places_change;
            assert_eq!(filled, places, "{name}: {filled} places");
            assert!(squad.iter().filter(|&&k| k == militia).count() >= 2, "{name}: Militia for the front");
        }
        assert_eq!(info.civilization_free_units_class[warrior], 0, "{name}: no free Warrior beside the squads");
    }
}

#[test]
fn the_kits() {
    let (m, sl, ap, no, sc) = (uct("UNITCLASS_MILITIA"), uct("UNITCLASS_SLINGER"), uct("UNITCLASS_APPRENTICE"), uct("UNITCLASS_NOVICE"), uct("UNITCLASS_SCOUT"));
    let field = vec![m, m, sl];
    for name in ["LUCHUIRP", "KURIOTATES", "SIDAR", "LANUN", "BALSERAPHS", "CALABIM", "ILLIANS", "LJOSALFAR", "GRIGORI", "KHAZAD"] {
        assert_eq!(civ(&format!("CIVILIZATION_{name}")).start_squads, vec![field.clone()], "{name}");
    }
    let kits = [
        // Their squads hold one fewer.
        ("DOVIELLO", vec![m, m]),
        ("BANNOR", vec![m, m, no]),
        ("ELOHIM", vec![m, m, no]),
        ("MALAKIM", vec![m, m, no]),
        ("AMURITES", vec![m, m, ap]),
        ("SHEAIM", vec![m, m, ap]),
        ("HIPPUS", vec![m, m, sc]),
        ("CLAN_OF_EMBERS", vec![m, m, sc]),
        ("SVARTALFAR", vec![m, m, sc]),
    ];
    for (name, a) in kits {
        assert_eq!(civ(&format!("CIVILIZATION_{name}")).start_squads, vec![a], "{name}");
    }
    // Each class is the civilization's own unit.
    let w = uct("UNITCLASS_WARRIOR");
    let unit = |c: &str, k| d().type_name(d().civ_unit(d().t::<CivilizationType>(c), k).unwrap()).to_string();
    assert_eq!(unit("CIVILIZATION_DOVIELLO", w), "UNIT_BEASTMAN");
    assert_eq!(unit("CIVILIZATION_CALABIM", w), "UNIT_BLOODPET");
    assert_eq!(unit("CIVILIZATION_CLAN_OF_EMBERS", sc), "UNIT_GOBLIN");
    assert_eq!(unit("CIVILIZATION_MALAKIM", no), "UNIT_LIGHTBRINGER");
    assert_eq!(unit("CIVILIZATION_BANNOR", m), "UNIT_MILITIA");
    // What stays free beside them.
    assert_eq!(civ("CIVILIZATION_MALAKIM").civilization_free_units_class[no], 1);
    assert_eq!(civ("CIVILIZATION_DOVIELLO").civilization_free_units_class[uct("UNITCLASS_LUCIAN")], 1);
    assert_eq!(civ("CIVILIZATION_LJOSALFAR").civilization_free_units_class[sc], 2);
}

#[test]
fn who_has_none() {
    for name in ["CIVILIZATION_MERCURIANS", "CIVILIZATION_INFERNAL", "CIVILIZATION_BARBARIAN", "CIVILIZATION_RANDOM"] {
        assert!(civ(name).start_squads.is_empty(), "{name}");
    }
    // The two that arrive during a game can also be seated at its start (`ffh stats --civ`, the
    // audit's games): without a Settler they are dead from turn 1.
    for name in ["CIVILIZATION_MERCURIANS", "CIVILIZATION_INFERNAL"] {
        assert_eq!(civ(name).civilization_free_units_class[uct("UNITCLASS_SETTLER")], 1, "{name}");
    }
    // No civilization that is not playable (the cards' civilizations among them) has any.
    for c in d().civilizations.keys() {
        let info = &d().civilizations[c];
        if !info.playable {
            assert!(info.start_squads.is_empty(), "{}", info.base.type_);
        }
    }
}

#[test]
fn the_upkeep_allowance_covers_the_squad() {
    // FFH2's 4, +3 for the three units of the squad.
    assert_eq!(d().defines.initial_base_free_units, 7);
}
