//! City guards (docs/SIEGES.md): the guard types, the buildings that set a city's guard type, the
//! defines.

use ffh_data::*;

fn d() -> &'static GameData {
    global()
}

fn unit(name: &str) -> UnitType {
    d().t(name)
}

fn building(name: &str) -> &'static BuildingInfo {
    &d().buildings[d().t::<BuildingType>(name)]
}

#[test]
fn the_guard_types_and_their_ranks() {
    let ranks = [
        ("UNIT_TOWN_GUARD", 1),
        ("UNIT_PALISADE_GUARD", 2),
        ("UNIT_PALACE_GUARD", 3),
        ("UNIT_WALL_GUARD", 4),
        ("UNIT_TREANT_GUARD", 5),
    ];
    for (name, rank) in ranks {
        let info = &d().units[unit(name)];
        assert_eq!(info.city_guard, rank, "{name}");
        assert_eq!(info.domain_type, Some(DomainType::DOMAIN_IMMOBILE), "{name}");
        assert_eq!(info.moves, 0, "{name}");
        assert!(info.only_defensive && info.no_defensive_bonus && info.no_experience, "{name}");
        assert_eq!(info.default_unit_ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE), "{name}");
        assert!(info.production_cost < 0, "{name}: never trained");
        assert!(!info.military_support && !info.military_happiness, "{name}");
        assert_eq!((info.power_value, info.asset_value, info.culture_garrison_value), (0, 0, 0), "{name}");
        assert_eq!((info.xp_value_attack, info.xp_value_defense), (0, 0), "{name}");
    }
    // Exactly one default type; every other unit is no guard.
    assert_eq!(d().default_guard_unit, Some(unit("UNIT_TOWN_GUARD")));
    assert_eq!(d().units.iter().filter(|u| u.city_guard > 0).count(), 5);
    let palace = &d().units[unit("UNIT_PALACE_GUARD")];
    assert_eq!(d().text.name(&palace.base.description), "Palace Guard");
    assert_eq!(palace.stats, Some([60, 35, 35, 0, 28, 90, 0, 10, 4]));
    let treant = &d().units[unit("UNIT_TREANT_GUARD")];
    assert_eq!(treant.unit_combat_type, None);
    assert_eq!(d().text.name(&treant.base.description), "Treant Guard");
}

#[test]
fn the_wall_buildings_set_the_guard_type() {
    let cases = [
        ("BUILDING_PALISADE", "UNIT_PALISADE_GUARD"),
        ("BUILDING_PALACE_BANNOR", "UNIT_PALACE_GUARD"),
        ("BUILDING_PALACE_AMURITES", "UNIT_PALACE_GUARD"),
        ("BUILDING_WALLS", "UNIT_WALL_GUARD"),
        ("BUILDING_WALL_OF_STONE", "UNIT_WALL_GUARD"),
        ("BUILDING_LIVING_WALLS", "UNIT_TREANT_GUARD"),
        ("BUILDING_FREE_CITY_CHARTER", "UNIT_WALL_GUARD"),
    ];
    for (b, u) in cases {
        assert_eq!(building(b).guard_unit, Some(unit(u)), "{b}");
    }
    // Every Palace inherits UNIT_PALACE_GUARD from the Palace class's default building.
    let palace_class = d().t::<BuildingClassType>("BUILDINGCLASS_PALACE");
    for b in d().buildings.keys().filter(|&b| d().buildings[b].building_class_type == Some(palace_class)) {
        assert_eq!(d().buildings[b].guard_unit, Some(unit("UNIT_PALACE_GUARD")), "{}", d().buildings[b].base.type_);
    }
    // Every tier variant inherits its Standard building's.
    for tier in ["LESSER", "FINE", "GRAND", "LEGENDARY"] {
        assert_eq!(building(&format!("BUILDING_PALISADE_{tier}")).guard_unit, Some(unit("UNIT_PALISADE_GUARD")), "{tier}");
        assert_eq!(building(&format!("BUILDING_WALLS_{tier}")).guard_unit, Some(unit("UNIT_WALL_GUARD")), "{tier}");
    }
    // Every guard_unit is a guard type.
    for &b in &d().guard_unit_buildings {
        let u = d().buildings[b].guard_unit.unwrap();
        assert!(d().units[u].city_guard > 0, "{}", d().buildings[b].base.type_);
    }
    // Guard buildings are the Palaces and the wall buildings above.
    let mut names: Vec<&str> = d().guard_unit_buildings.iter().map(|&b| d().buildings[b].base.type_.as_str()).collect();
    names.sort();
    assert!(
        names.iter().all(|n| {
            n.starts_with("BUILDING_PALISADE")
                || n.starts_with("BUILDING_WALLS")
                || n.starts_with("BUILDING_PALACE_")
                || ["BUILDING_WALL_OF_STONE", "BUILDING_LIVING_WALLS", "BUILDING_FREE_CITY_CHARTER"].contains(n)
        }),
        "{names:?}"
    );
}

#[test]
fn the_tiers_and_the_muster() {
    let legendary_walls = building("BUILDING_WALLS_LEGENDARY");
    assert_eq!((legendary_walls.defense_modifier, legendary_walls.bombard_defense_modifier), (60, 60));
    assert_eq!(building("BUILDING_PALISADE_LEGENDARY").guard_muster_change, 50);
    assert_eq!(building("BUILDING_FREE_CITY_CHARTER").guard_muster_change, 50);
    assert_eq!(building("BUILDING_FREE_CITY_CHARTER").defender_defense, 50);
    let mut muster: Vec<&str> = d().guard_muster_buildings.iter().map(|&b| d().buildings[b].base.type_.as_str()).collect();
    muster.sort();
    assert_eq!(muster, ["BUILDING_FREE_CITY_CHARTER", "BUILDING_PALISADE_LEGENDARY"]);
}

#[test]
fn the_defines() {
    let x = &d().defines;
    assert_eq!((x.city_guards, x.guard_muster_percent), (5, 50));
    // The owner's decision of 2026-12-06: a mustered guard comes weak, a conquered city's squad
    // extremely weak (docs/SIEGES.md).
    assert_eq!((x.guard_muster_hp_percent, x.guard_conquest_hp_percent), (25, 10));
    assert!(0 < x.guard_conquest_hp_percent && x.guard_conquest_hp_percent < x.guard_muster_hp_percent && x.guard_muster_hp_percent < 100);
    assert!(x.city_guards <= x.engagement_squad_places);
    assert_eq!((x.engagement_squad_places_base, x.engagement_squad_places), (3, 5));
    assert_eq!((x.barbarian_band_size, x.barbarian_band_turns, x.barbarian_band_max), (3, 40, 5));
    assert_eq!(x.initial_base_free_units, 7);
}
