//! The perk traits (docs/ROLLED_PERKS.md): 42 trait rows kept in the data with nothing that applies
//! them since Houses were removed (2026-11-28); never selectable and never a leader's own trait.

use ffh_data::*;

fn d() -> &'static GameData {
    global()
}

const FAMILIES: [&str; 14] = [
    "HORSEMASTERS",
    "SHIELDWALL",
    "MARKSMEN",
    "BATTLE_MAGES",
    "DRILLMASTERS",
    "SHIPWRIGHTS",
    "FREEHOLDERS",
    "PATRONS",
    "SCHOLARS",
    "MERCHANTS",
    "SMITHS",
    "MASTER_BUILDERS",
    "RITUALISTS",
    "LUMINARIES",
];

#[test]
fn fourteen_families_of_three_tiers_none_a_leader_trait() {
    let d = d();
    let perks: Vec<TraitType> = d.traits.keys().filter(|&t| d.traits[t].is_perk()).collect();
    assert_eq!(perks.len(), 42);
    for family in FAMILIES {
        for tier in 1..=3 {
            let name = format!("TRAIT_PERK_{family}_{tier}");
            let t = d.t::<TraitType>(&name);
            let info = &d.traits[t];
            assert_eq!(info.house_perk_tier, tier, "{name}");
            assert_eq!(info.house_perk_family, family, "{name}");
            assert!(!info.selectable, "{name}");
            assert_eq!(info.max_anarchy, -1, "{name}: 0 would mean no anarchy");
            assert_ne!(d.text.get(&info.base.description), info.base.description, "{name} has a name");
        }
    }
    for t in perks {
        assert!(d.leader_heads.iter().all(|l| !l.has_trait[t] && l.permanent_trait != Some(t)), "{}", d.type_name(t));
        assert!(d.civilizations.iter().all(|c| c.civ_trait != Some(t)), "{}", d.type_name(t));
    }
    for t in d.traits.keys().filter(|&t| !d.traits[t].is_perk()) {
        assert!(d.traits[t].house_perk_family.is_empty(), "{}", d.type_name(t));
    }
    assert!(d.warnings.is_empty(), "{:?}", d.warnings);
}
