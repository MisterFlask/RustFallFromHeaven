//! Spot checks for the unit-related info tables (port of CvUnitInfo, CvUnitClassInfo,
//! CvPromotionInfo, CvSpellInfo, CvBuildInfo, CvSpecialUnitInfo, CvAutomateInfo, CvCommandInfo,
//! CvMissionInfo). Expected values were read off data/json/.

use ffh_data::*;

fn data() -> &'static GameData {
    ffh_data::global()
}

fn unit(name: &str) -> &'static UnitInfo {
    let d = data();
    &d.units[d.t::<UnitType>(name)]
}

fn promo(name: &str) -> &'static PromotionInfo {
    let d = data();
    &d.promotions[d.t::<PromotionType>(name)]
}

fn spell(name: &str) -> &'static SpellInfo {
    let d = data();
    &d.spells[d.t::<SpellType>(name)]
}

/// Indices set to `true` in a bool array, as sorted type names.
fn set_names<I: InfoId>(v: &IdxVec<I, bool>) -> Vec<&'static str> {
    let d = data();
    let mut names: Vec<&str> = v.iter_enumerated().filter(|(_, b)| **b).map(|(i, _)| d.type_name(i)).collect();
    names.sort_unstable();
    names
}

#[test]
fn loads_without_warnings() {
    let d = data();
    for w in &d.warnings {
        eprintln!("warning: {w}");
    }
    assert!(d.warnings.is_empty(), "{} data warnings (printed above)", d.warnings.len());
}

#[test]
fn table_sizes() {
    let d = data();
    // The game's own entries: the great-person cards' files add theirs (docs/CARDS.md).
    let own = |n: usize, table: &str| n - card_entry_count(table);
    // 326 and 248, and the Caravan and its class (docs/TRADE.md), and the tier-1 roots, the
    // Slinger, the Mystic and the Mender, with their classes, less FFH2's
    // UNITCLASS_LIGHTBRINGER (docs/EARLY_UNITS.md, "Tier-1 roots"). (Skirmisher and Colonist were
    // removed.) The four base city guards (Town, Palisade, Palace, Wall) and the Militia and their
    // classes in, the Sentinel and its class out (docs/SIEGES.md, docs/START.md).
    // The Clan's Goblin Slinger, Archer, Brawler (with its class), and Chariot (docs/PORTING.md).
    assert_eq!(own(d.units.len(), "units"), 338);
    assert_eq!(own(d.unit_classes.len(), "unit_classes"), 256);
    // 261 and this game's PROMOTION_SPIRIT_GUIDE2 (the retired building tiers') and
    // PROMOTION_SUMMONERS_BOND (the Summoner trait's, since removed: the trait doubles summons), less Extension I and II (docs/ENGAGEMENTS.md,
    // "Summons"), and this game's PROMOTION_WOUNDED (a hero's Wounds, docs/PORTING.md), and the
    // three caravan guards (docs/TRADE.md), the Doviello's Pack-Hardened, the Illians'
    // Winter's Wrath, the Adventurer's Mettle, and the
    // Goblin race (docs/PORTING.md).
    // Two career choices, the seven fixed roles, 18 primary/secondary sphere pairs and eight Chaos II mutations.
    assert_eq!(d.training_promotions.len(), 15 + 7 + 15 + 2 * 18 + 66);
    assert_eq!(own(d.promotions.len(), "promotions"), 268 + d.training_promotions.len());
    // 267 and this game's SPELL_FIREBALL_BARGE, 40 sphere spells in battle and Wonder's 10
    // outcomes (docs/ENGAGEMENTS.md, "Battle spells").
    // (Less Mother Lode, River of Blood, Wild Hunt, Gifts of Nantosuelta and Arcane Lacuna, and
    // this game's Steer the Storm, The Delve, Enter the Delve, Name the Tithe, The Cull and
    // Wellspring: docs/PORTING.md, "Changes from FFH2".)
    // (Stasis became Frozen Passage. This game's Icebreak spell became the ships' Break ice
    // order, not a spell. Mask, Declare Nationality and Reveal went with Hidden Nationality.)
    assert_eq!(own(d.spells.len(), "spells"), 316);
    // 35 less the 17 mana node builds (docs/PORTING.md, "Changes from FFH2").
    assert_eq!(own(d.builds.len(), "builds"), 18);
    assert_eq!(d.special_units.len(), 3);
    assert_eq!(d.missions.len(), MissionType::NUM);
    assert_eq!(d.commands.len(), CommandType::NUM);
    assert_eq!(d.automates.len(), AutomateType::NUM);
}

#[test]
fn dense_arrays_are_sized_by_their_key_table() {
    let d = data();
    for u in d.units.iter() {
        assert_eq!(u.free_promotions.len(), d.promotions.len());
        assert_eq!(u.unit_ai_type.len(), UnitAIType::NUM);
        assert_eq!(u.domain_modifier.len(), DomainType::NUM);
        assert_eq!(u.upgrade_unit_class.len(), d.unit_classes.len());
        assert_eq!(u.builds.len(), d.builds.len());
        assert_eq!(u.terrain_passable_tech.len(), d.terrains.len());
        assert_eq!(u.feature_impassable.len(), d.features.len());
        assert_eq!(u.flavor_value.len(), d.reg.count::<FlavorType>());
        assert_eq!(u.damage_type_attack.len(), DamageType::NUM);
        // C++ fixed arrays of NUM_UNIT_AND_TECH_PREREQS / NUM_UNIT_PREREQ_OR_BONUSES slots.
        assert!(u.prereq_and_techs.len() <= d.defines.num_unit_and_tech_prereqs as usize);
        assert!(u.prereq_or_bonuses.len() <= d.defines.num_unit_prereq_or_bonuses as usize);
    }
    for p in d.promotions.iter() {
        assert_eq!(p.unit_combat.len(), d.unit_combats.len());
        assert_eq!(p.damage_type_resist.len(), DamageType::NUM);
        assert_eq!(p.bonus_affinity.len(), d.bonuses.len());
    }
    for b in d.builds.iter() {
        assert_eq!(b.feature_tech.len(), d.features.len());
        assert_eq!(b.feature_remove.len(), d.features.len());
    }
}

#[test]
fn every_unit_has_a_class_and_domain() {
    let d = data();
    for (i, u) in d.units.iter_enumerated() {
        assert!(u.unit_class_type.is_some(), "{} has no unit class", d.type_name(i));
        assert!(u.domain_type.is_some(), "{} has no domain", d.type_name(i));
    }
}

#[test]
fn warrior() {
    let d = data();
    let u = unit("UNIT_WARRIOR");
    assert_eq!(u.base.type_, "UNIT_WARRIOR");
    assert_eq!(u.base.description, "TXT_KEY_UNIT_WARRIOR");
    assert_eq!(u.unit_class_type, Some(d.t::<UnitClassType>("UNITCLASS_WARRIOR")));
    assert_eq!(u.unit_combat_type, Some(d.t::<UnitCombatType>("UNITCOMBAT_MELEE")));
    assert_eq!(u.domain_type, Some(DomainType::DOMAIN_LAND));
    assert_eq!(u.default_unit_ai_type, Some(UnitAIType::UNITAI_ATTACK));
    // A land unit has no strength: it fights with its stat sheet (docs/UNIT_STATS.md).
    assert_eq!((u.strength, u.strength_defense), (0, 0));
    assert_eq!(u.attack_rating(), u.stats.unwrap()[StatType::Attack.idx()]);
    assert_eq!(u.production_cost, 20);
    assert_eq!(u.moves, 1);
    assert_eq!(u.city_defense_modifier, 25);
    assert_eq!(u.combat_limit, 100);
    assert_eq!(u.min_area_size, -1);
    assert_eq!(u.nuke_range, -1);
    assert_eq!(u.tier, 1);
    assert_eq!(u.weapon_tier, 1);
    assert_eq!(u.prereq_and_tech, None);
    assert!(u.prereq_and_techs.is_empty());
    assert!(u.military_happiness && u.pillage && !u.found);
    assert_eq!(set_names(&u.upgrade_unit_class), ["UNITCLASS_ARCHER", "UNITCLASS_AXEMAN"]);
    assert_eq!(set_names(&u.unit_ai_type), ["UNITAI_ATTACK", "UNITAI_PILLAGE"]);
    assert!(u.see_invisible_types.is_empty());
    assert!(u.unit_names.is_empty());
}

#[test]
fn chariot_prereqs_and_modifiers() {
    let d = data();
    let u = unit("UNIT_CHARIOT");
    assert_eq!(u.unit_combat_type, Some(d.t::<UnitCombatType>("UNITCOMBAT_MOUNTED")));
    assert_eq!(u.prereq_and_tech, Some(d.t::<TechType>("TECH_TRADE")));
    assert_eq!(u.prereq_and_techs, vec![d.t::<TechType>("TECH_CONSTRUCTION")]);
    // <PrereqBonuses> lists BONUS_HORSE, BONUS_NIGHTMARE, NONE, NONE: the NONE slots are dropped.
    assert_eq!(
        u.prereq_or_bonuses,
        vec![d.t::<BonusType>("BONUS_HORSE"), d.t::<BonusType>("BONUS_NIGHTMARE")]
    );
    assert_eq!(u.prereq_and_bonus, None);
    assert_eq!(u.prereq_building, Some(d.t::<BuildingType>("BUILDING_SIEGE_WORKSHOP")));
    assert_eq!(u.production_cost, 100); // FFH2: 120 (this game's, docs/UNIT_ROLES.md)
    assert_eq!(u.moves, 3);
    assert_eq!(u.withdrawal_probability, 25);
    assert!(u.no_defensive_bonus);
    assert_eq!(u.feature_attack_modifier[d.t::<FeatureType>("FEATURE_FOREST")], -25);
    assert_eq!(u.feature_attack_modifier[d.t::<FeatureType>("FEATURE_JUNGLE")], -25);
    assert_eq!(u.feature_attack_modifier[d.t::<FeatureType>("FEATURE_FOREST_ANCIENT")], 0);
    assert_eq!(set_names(&u.upgrade_unit_class), ["UNITCLASS_KNIGHT"]);
}

#[test]
fn angel_of_death_ffh_fields() {
    let d = data();
    let u = unit("UNIT_ANGEL_OF_DEATH");
    assert_eq!(u.prereq_civ, Some(d.t::<CivilizationType>("CIVILIZATION_MERCURIANS")));
    assert_eq!(u.py_post_combat_won, "postCombatReducePopulation(pCaster,pOpponent)");
    assert_eq!(u.py_post_combat_lost, "");
    assert_eq!(u.see_invisible_types, vec![d.t::<InvisibleType>("INVISIBLE_ANIMAL")]);
    assert_eq!(
        set_names(&u.free_promotions),
        ["PROMOTION_ANGEL", "PROMOTION_INVISIBLE", "PROMOTION_MARKSMAN", "PROMOTION_ROLE_EXECUTIONER", "PROMOTION_VILE_TOUCH"]
    );
    assert_eq!(u.damage_type_attack[DamageType::DAMAGE_HOLY], 30);
    assert_eq!(u.damage_type_attack[DamageType::DAMAGE_FIRE], 0);
    assert_eq!(u.min_level, 4);
    assert_eq!(u.first_strikes, 1);
    assert!(u.first_strike_immune && u.rival_territory);
}

#[test]
fn air_elemental_create_from_combat() {
    let d = data();
    let u = unit("UNIT_AIR_ELEMENTAL");
    assert_eq!(u.unit_create_from_combat, Some(d.t::<UnitType>("UNIT_LIGHTNING_ELEMENTAL")));
    assert_eq!(u.unit_create_from_combat_chance, 100);
    assert_eq!(u.unit_convert_from_combat, None);
    assert_eq!(u.bonus_affinity[d.t::<BonusType>("BONUS_MANA_AIR")], 10);
    assert_eq!(u.damage_type_attack[DamageType::DAMAGE_LIGHTNING], 20);
    assert_eq!(u.production_cost, -1);
    assert_eq!(u.culture_garrison_value, 6);
    assert_eq!(u.power_value, 20);
    assert!(u.free_promotions[d.t::<PromotionType>("PROMOTION_FLYING")]);
}

#[test]
fn galley_and_settler() {
    let d = data();
    let g = unit("UNIT_GALLEY");
    assert_eq!(g.domain_type, Some(DomainType::DOMAIN_SEA));
    assert_eq!(g.prereq_and_tech, Some(d.t::<TechType>("TECH_SAILING")));
    assert!(g.mech_unit);
    // Range at sea replaces its ocean ban (docs/NAVAL.md, 3.1).
    assert!(!g.terrain_impassable[d.t::<TerrainType>("TERRAIN_OCEAN")]);
    assert!(!g.terrain_impassable[d.t::<TerrainType>("TERRAIN_COAST")]);
    assert_eq!(g.domain_cargo, Some(DomainType::DOMAIN_LAND));
    assert_eq!(g.special_cargo, None);
    assert_eq!(g.cargo_space, 0);
    assert_eq!(g.min_area_size, 20);

    let s = unit("UNIT_SETTLER");
    assert_eq!(s.production_traits[d.t::<TraitType>("TRAIT_EXPANSIVE")], 100);
    assert!(s.food_production && s.found && s.only_defensive);
    assert_eq!(s.unit_capture_class_type, Some(d.t::<UnitClassType>("UNITCLASS_WORKER")));
    assert_eq!(s.default_unit_ai_type, Some(UnitAIType::UNITAI_SETTLE));
    assert_eq!(s.advanced_start_cost_increase, 50);
}

#[test]
fn great_artist() {
    let d = data();
    let u = unit("UNIT_ARTIST");
    assert_eq!(u.unit_names.len(), 20);
    assert_eq!(u.unit_names[0], "TXT_KEY_UNIT_ARTIST_1");
    assert_eq!(u.unit_names[19], "TXT_KEY_UNIT_ARTIST_20");
    assert_eq!(u.special_unit_type, Some(d.t::<SpecialUnitType>("SPECIALUNIT_PEOPLE")));
    assert_eq!(set_names(&u.great_peoples), ["SPECIALIST_GREAT_ARTIST"]);
    assert_eq!(set_names(&u.buildings), ["BUILDING_SONG_OF_AUTUMN"]);
    assert_eq!(u.flavor_value[d.t::<FlavorType>("FLAVOR_CULTURE")], 3);
    assert_eq!(u.flavor_value[d.t::<FlavorType>("FLAVOR_GROWTH")], 2);
    assert_eq!(u.flavor_value[d.t::<FlavorType>("FLAVOR_SCIENCE")], 1);
    assert_eq!(u.flavor_value[d.t::<FlavorType>("FLAVOR_MILITARY")], 0);
    assert_eq!(u.base_discover, 1000);
    assert_eq!(u.discover_multiplier, 2);
    assert_eq!(u.great_work_culture, 4000);
    assert!(u.golden_age);
}

#[test]
fn misc_ffh_unit_references() {
    let d = data();
    assert_eq!(unit("UNIT_BALOR").upgrade_civ, Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL")));
    assert_eq!(unit("UNIT_CHALID").diplo_vote_type, Some(d.t::<VoteSourceType>("DIPLOVOTE_OVERCOUNCIL")));
    assert_eq!(unit("UNIT_BABY_SPIDER").unit_convert_from_combat, Some(d.t::<UnitType>("UNIT_GIANT_SPIDER")));
    assert_eq!(unit("UNIT_DRUID").prereq_alignment, Some(AlignmentType::ALIGNMENT_NEUTRAL));
    assert_eq!(unit("EQUIPMENT_ATHAME").equipment_promotion, Some(d.t::<PromotionType>("PROMOTION_ATHAME")));
    assert_eq!(unit("EQUIPMENT_ATHAME").unit_capture_class_type, Some(d.t::<UnitClassType>("EQUIPMENTCLASS_ATHAME")));
    assert!(unit("UNIT_ASSASSIN").ai_block_patrol);
    assert!(!unit("UNIT_WARRIOR").ai_block_patrol);
    assert_eq!(unit("UNIT_ACHERON").py_post_combat_lost, "postCombatAcheron(pCaster,pOpponent)");
}

/// This game's tier-1 roots of the archer, arcane and disciple lines (docs/EARLY_UNITS.md,
/// "Tier-1 roots"): Slinger ungated, Mystic at Elder Council, Mender (and Lightbringer) at
/// Herbalist; their sheets, upgrades, Militia, what the Mystic and the Mender do not have, the
/// Lightbringer as the Malakim's Mender, and who cannot train them.
#[test]
fn tier_1_roots() {
    let d = data();
    let class = |n: &str| d.t::<UnitClassType>(n);
    let bclass = |n: &str| d.t::<BuildingClassType>(n);
    let civ = |n: &str| d.t::<CivilizationType>(n);
    let ut = |n: &str| d.t::<UnitType>(n);
    // (unit, class, display name, unit combat, cost, building class prereq, sheet: HP, ATK, DEF, MAG, MDEF, ACC, EVA, CRIT, SPD, upgrades)
    let roots: [(&str, &str, &str, &str, i32, Option<&str>, [i32; 9], &[&str]); 3] = [
        ("UNIT_SLINGER", "UNITCLASS_SLINGER", "Slinger", "UNITCOMBAT_ARCHER", 20, None, [40, 25, 20, 0, 18, 95, 5, 10, 4], &["UNITCLASS_ARCHER"]),
        (
            "UNIT_APPRENTICE",
            "UNITCLASS_APPRENTICE",
            "Mystic",
            "UNITCOMBAT_ADEPT",
            30,
            Some("BUILDINGCLASS_ELDER_COUNCIL"),
            [35, 30, 15, 33, 37, 90, 5, 5, 5],
            &["UNITCLASS_ADEPT"],
        ),
        (
            "UNIT_NOVICE",
            "UNITCLASS_NOVICE",
            "Mender",
            "UNITCOMBAT_DISCIPLE",
            30,
            Some("BUILDINGCLASS_HERBALIST"),
            [35, 20, 10, 0, 25, 90, 5, 5, 3],
            &[
                "UNITCLASS_DISCIPLE_EMPYREAN",
                "UNITCLASS_DISCIPLE_FELLOWSHIP_OF_LEAVES",
                "UNITCLASS_DISCIPLE_OCTOPUS_OVERLORDS",
                "UNITCLASS_DISCIPLE_RUNES_OF_KILMORPH",
                "UNITCLASS_DISCIPLE_THE_ASHEN_VEIL",
                "UNITCLASS_DISCIPLE_THE_ORDER",
            ],
        ),
    ];
    for (name, cls, display_name, combat, cost, building_cls, sheet, upgrades) in roots {
        let u = unit(name);
        assert_eq!(d.text.name(&u.base.description), display_name, "{name}");
        assert_eq!(u.unit_class_type, Some(class(cls)), "{name}");
        assert_eq!(d.unit_classes[class(cls)].default_unit_index, Some(ut(name)), "{name}");
        assert_eq!(d.unit_classes[class(cls)].max_player_instances, -1, "{name}");
        assert_eq!(u.unit_combat_type, Some(d.t::<UnitCombatType>(combat)), "{name}");
        assert_eq!((u.tier, u.production_cost, u.moves), (1, cost, 1), "{name}");
        assert_eq!(u.stats, Some(sheet), "{name}");
        assert_eq!(set_names(&u.upgrade_unit_class), upgrades, "{name}");
        assert!(u.prereq_and_tech.is_none() && u.prereq_and_techs.is_empty(), "{name}: no tech");
        assert_eq!((u.prereq_building, u.prereq_building_class), (None, building_cls.map(bclass)), "{name}: building prereq");
        assert_eq!((u.prereq_and_bonus, u.prereq_or_bonuses.len()), (None, 0), "{name}: no resource");
        assert_eq!((u.prereq_religion, u.state_religion, u.prereq_civ), (None, None, None), "{name}");
        assert!(set_names(&u.free_promotions).is_empty(), "{name}: no free promotion");
        assert!(!u.free_xp && u.free_promotion_pick == 0, "{name}");
        assert!(set_names(&u.builds).is_empty(), "{name}: builds nothing");
    }
    // The Militia: starting-squad-only (never trained), strength 2, upgrades to Warrior.
    let militia = unit("UNIT_MILITIA");
    assert_eq!(d.text.name(&militia.base.description), "Militia");
    assert_eq!(militia.unit_class_type, Some(class("UNITCLASS_MILITIA")));
    assert_eq!(militia.unit_combat_type, Some(d.t::<UnitCombatType>("UNITCOMBAT_MELEE")));
    assert_eq!((militia.tier, militia.production_cost, militia.moves, militia.city_guard), (1, -1, 1, 0));
    assert_eq!(militia.stats, Some([60, 20, 20, 0, 15, 90, 0, 10, 4]));
    assert_eq!(set_names(&militia.upgrade_unit_class), ["UNITCLASS_WARRIOR"]);
    // The Slinger has none of the Archer's extras.
    let slinger = unit("UNIT_SLINGER");
    assert_eq!((slinger.first_strikes, slinger.city_defense_modifier, slinger.hills_defense_modifier, slinger.defensive_strike_chance), (0, 0, 0, 0));
    assert_eq!(slinger.default_unit_ai_type, unit("UNIT_ARCHER").default_unit_ai_type);
    // The Warrior keeps both its upgrades.
    assert_eq!(set_names(&unit("UNIT_WARRIOR").upgrade_unit_class), ["UNITCLASS_ARCHER", "UNITCLASS_AXEMAN"]);
    // The Mender serves no god: it spreads none.
    let novice = unit("UNIT_NOVICE");
    assert!(novice.religion_type.is_none() && novice.religion_spreads.iter().all(|&n| n == 0));
    // The Lightbringer is the Malakim's Mender (FFH2's UNITCLASS_LIGHTBRINGER is gone), with its
    // Herbalist prereq, Sentry, upgrades and place among their free units.
    assert!(d.ty::<UnitClassType>("UNITCLASS_LIGHTBRINGER").is_none());
    let lb = unit("UNIT_LIGHTBRINGER");
    assert_eq!((lb.unit_class_type, lb.production_cost, lb.heal_percent), (Some(class("UNITCLASS_NOVICE")), 30, Some(45)));
    assert_eq!(lb.prereq_building_class, Some(bclass("BUILDINGCLASS_HERBALIST")));
    assert!(lb.free_promotions[d.t::<PromotionType>("PROMOTION_SENTRY")]);
    assert_eq!(lb.upgrade_unit_class, novice.upgrade_unit_class);
    let malakim = civ("CIVILIZATION_MALAKIM");
    assert_eq!(d.civ_unit(malakim, class("UNITCLASS_NOVICE")), Some(ut("UNIT_LIGHTBRINGER")));
    assert_eq!(d.civilizations[malakim].civilization_free_units_class[class("UNITCLASS_NOVICE")], 1);
    // Who trains what: every playable civilization all three, but the Grigori (agnostic) no
    // Mender; the Mercurians (no Warrior, no Scout) none; the barbarians only the Slinger.
    let all = ["UNITCLASS_SLINGER", "UNITCLASS_APPRENTICE", "UNITCLASS_NOVICE"];
    let playable: Vec<CivilizationType> = d.civilizations.keys().filter(|&c| d.civilizations[c].playable).collect();
    assert!(playable.len() >= 20);
    for &c in &playable {
        for cls in all {
            let want = !(cls == "UNITCLASS_NOVICE" && c == civ("CIVILIZATION_GRIGORI"));
            assert_eq!(d.civ_unit(c, class(cls)).is_some(), want, "{} {cls}", d.civilizations[c].base.type_);
        }
    }
    for cls in all {
        assert_eq!(d.civ_unit(civ("CIVILIZATION_MERCURIANS"), class(cls)), None, "{cls}");
    }
    let barbarian = civ("CIVILIZATION_BARBARIAN");
    assert_eq!(d.civ_unit(barbarian, class("UNITCLASS_SLINGER")), Some(ut("UNIT_SLINGER")));
    assert_eq!((d.civ_unit(barbarian, class("UNITCLASS_APPRENTICE")), d.civ_unit(barbarian, class("UNITCLASS_NOVICE"))), (None, None));
    // The Khazad's and the Luchuirp's Slinger upgrades to their Archer, the Dwarven Slinger.
    for name in ["CIVILIZATION_KHAZAD", "CIVILIZATION_LUCHUIRP"] {
        assert_eq!(d.civ_unit(civ(name), class("UNITCLASS_SLINGER")), Some(ut("UNIT_SLINGER")), "{name}");
        assert_eq!(d.civ_unit(civ(name), class("UNITCLASS_ARCHER")), Some(ut("UNIT_DWARVEN_SLINGER")), "{name}");
    }
    // Create Puppet (the Balseraphs' casters) needs Channeling, which the Mystic never has.
    assert_eq!(spell("SPELL_CREATE_PUPPET").promotion_prereq1, Some(d.t::<PromotionType>("PROMOTION_CHANNELING1")));
    // Squad size techs: Warfare (+1, no Bronze Working prereq) and Military Strategy (+1, mid-game
    // cost 1400).
    let warfare = d.t::<TechType>("TECH_WARFARE");
    let mil_strat = d.t::<TechType>("TECH_MILITARY_STRATEGY");
    assert_eq!(d.techs[warfare].squad_places_change, 1);
    assert!(d.techs[warfare].prereq_and_techs.is_empty());
    assert_eq!(d.techs[warfare].prereq_or_techs, vec![d.t::<TechType>("TECH_EDUCATION")]);
    assert_eq!(d.techs[mil_strat].squad_places_change, 1);
    assert_eq!(d.techs[mil_strat].research_cost, 1400);
}

#[test]
fn unit_classes() {
    let d = data();
    let herne = &d.unit_classes[d.t::<UnitClassType>("UNITCLASS_HERNE")];
    assert_eq!(herne.max_global_instances, 1);
    assert_eq!(herne.max_team_instances, -1);
    assert_eq!(herne.max_player_instances, -1);
    assert_eq!(herne.instance_cost_modifier, 0);
    assert_eq!(herne.default_unit_index, Some(d.t::<UnitType>("UNIT_HERNE")));
    let ira = &d.unit_classes[d.t::<UnitClassType>("UNITCLASS_IRA")];
    assert_eq!(ira.max_player_instances, 4);
    // Every default unit belongs to the class that names it, except one FFH2 0.41 data quirk:
    // UNITCLASS_POLAR_BEAR's DefaultUnit is UNIT_POLAR_BEAR, whose <Class> is UNITCLASS_BEAR.
    let mismatched: Vec<&str> = d
        .unit_classes
        .iter_enumerated()
        .filter(|(c, info)| matches!(info.default_unit_index, Some(u) if d.units[u].unit_class_type != Some(*c)))
        .map(|(c, _)| d.type_name(c))
        .collect();
    assert_eq!(mismatched, ["UNITCLASS_POLAR_BEAR"]);
    assert_eq!(unit("UNIT_POLAR_BEAR").unit_class_type, Some(d.t::<UnitClassType>("UNITCLASS_BEAR")));
}

#[test]
fn promotions() {
    let d = data();
    let c1 = promo("PROMOTION_COMBAT1");
    // Its stat changes (docs/UNIT_STATS.md): attack, defence and magic defence 20%, magic 10%; its
    // spells outside battles +5 damage.
    let pct = |s: StatType| c1.stat_changes[s.idx()].percent;
    assert_eq!((pct(StatType::Attack), pct(StatType::Defense), pct(StatType::MagicDefense), pct(StatType::Magic)), (20, 20, 20, 10));
    assert_eq!((c1.combat_percent(), c1.combat_percent_defense(), c1.spell_damage_modify), (20, 20, 5));
    assert!(c1.mutation);
    assert_eq!(c1.promotion_summon_perk, Some(d.t::<PromotionType>("PROMOTION_EMPOWER1")));
    assert_eq!(c1.promotion_next_level, Some(d.t::<PromotionType>("PROMOTION_COMBAT2")));
    assert_eq!(c1.prereq_promotion, None);
    assert!(c1.unit_combat[d.t::<UnitCombatType>("UNITCOMBAT_MELEE")]);
    assert!(c1.unit_combat[d.t::<UnitCombatType>("UNITCOMBAT_SIEGE")]);
    assert_eq!(set_names(&c1.unit_combat).len(), 10);

    let fear = promo("PROMOTION_FEAR");
    assert_eq!(fear.prereq_promotion, Some(d.t::<PromotionType>("PROMOTION_COMBAT5")));
    assert_eq!(fear.prereq_or_promotion1, Some(d.t::<PromotionType>("PROMOTION_DEMON")));
    assert_eq!(fear.prereq_or_promotion2, Some(d.t::<PromotionType>("PROMOTION_UNDEAD")));
    assert_eq!(fear.promotion_prereq_or3, Some(d.t::<PromotionType>("PROMOTION_NIGHTMARE")));
    assert_eq!(fear.promotion_prereq_or4, None);
    assert!(fear.fear);
    assert_eq!(fear.ai_weight, 100);

    let slay = promo("PROMOTION_DEMON_SLAYING");
    assert_eq!(slay.promotion_combat_type, Some(d.t::<PromotionType>("PROMOTION_DEMON")));
    assert_eq!(slay.promotion_combat_mod, 40);
    assert_eq!(slay.tech_prereq, Some(d.t::<TechType>("TECH_WAY_OF_THE_WISE")));

    let wood = promo("PROMOTION_WOODSMAN1");
    assert_eq!(wood.feature_attack_percent[d.t::<FeatureType>("FEATURE_FOREST")], 30);
    assert_eq!(wood.feature_defense_percent[d.t::<FeatureType>("FEATURE_JUNGLE")], 30);
    assert_eq!(wood.terrain_defense_percent[d.t::<TerrainType>("TERRAIN_GRASS")], 0);

    let medic = promo("PROMOTION_MEDIC1");
    assert_eq!(medic.same_tile_heal_change, 10);
    assert_eq!(medic.tech_prereq, Some(d.t::<TechType>("TECH_NEVER")));

    let hero = promo("PROMOTION_HERO");
    // (No free XP a turn: a dead hero returns, docs/PORTING.md, "Changes from FFH2".)
    assert_eq!(hero.free_xp_per_turn, 0);
    assert_eq!(hero.min_level, -1);
    assert_eq!(hero.resist_magic, 20);

    assert_eq!(promo("PROMOTION_FIRE2").promotion_prereq_and, Some(d.t::<PromotionType>("PROMOTION_CHANNELING2")));
    assert_eq!(promo("PROMOTION_BOARDING").capture_unit_combat, Some(d.t::<UnitCombatType>("UNITCOMBAT_NAVAL")));

    // Crown of Brilliance is a battle spell: nothing gives its promotion, which only keeps its
    // index for saved games.
    let crown = promo("PROMOTION_CROWN_OF_BRILLANCE");
    assert!(crown.py_per_turn.is_empty() && crown.expire_chance == 0 && !crown.dispellable && !crown.see_invisible);
    let spell_crown = spell("SPELL_CROWN_OF_BRILLANCE");
    assert!(spell_crown.battle_only && spell_crown.add_promotion_type1.is_none() && spell_crown.py_requirement.is_empty());

    // No FFH2 promotion sets bLeader, so no promotion is forced graphical-only by it.
    assert!(d.promotions.iter().all(|p| !p.leader));
}

#[test]
fn spells() {
    let d = data();
    let s = spell("SPELL_RAISE_SKELETON");
    assert_eq!(s.promotion_prereq1, Some(d.t::<PromotionType>("PROMOTION_DEATH1")));
    assert_eq!(s.promotion_prereq2, Some(d.t::<PromotionType>("PROMOTION_CHANNELING1")));
    assert_eq!(s.create_unit_type, Some(d.t::<UnitType>("UNIT_SKELETON")));
    assert_eq!(s.create_unit_num, 1);
    assert!(s.permanent_unit_create && s.allow_ai && s.has_casted);
    assert_eq!(s.py_result, "spellRaiseSkeleton(pCaster)");
    assert_eq!(s.py_requirement, "");

    let b = spell("SPELL_CALL_BLIZZARD");
    assert_eq!(b.unit_class_prereq, Some(d.t::<UnitClassType>("UNITCLASS_PRIEST_OF_WINTER")));
    assert_eq!(b.py_result, "spellCallBlizzard(pCaster)");
    assert_eq!(b.py_requirement, "reqCallBlizzard(pCaster)");
    assert_eq!(b.ai_weight, 50);

    let c = spell("SPELL_CONTAGION");
    assert_eq!(c.unit_class_prereq, Some(d.t::<UnitClassType>("UNITCLASS_MARY")));
    assert_eq!(c.range, 1);
    assert_eq!(c.damage, 10);
    assert_eq!(c.damage_limit, 40);
    assert_eq!(c.damage_type, Some(DamageType::DAMAGE_DEATH));
    assert_eq!(c.add_promotion_type1, Some(d.t::<PromotionType>("PROMOTION_PLAGUED")));
    assert!(c.causes_war && c.resistable && c.immune_team && c.immune_not_alive);
    assert!(!c.immune_enemy);

    let k = spell("SPELL_FOUND_TEMPLE_OF_KILMORPH");
    assert_eq!(k.create_building_type, Some(d.t::<BuildingType>("BUILDING_TEMPLE_OF_KILMORPH")));
    assert_eq!(k.spread_religion, Some(d.t::<ReligionType>("RELIGION_RUNES_OF_KILMORPH")));
    assert!(k.sacrifice_caster && k.in_city_only && k.ability);
    assert!(k.base.graphical_only);

    let f = spell("SPELL_ADD_TO_FREAK_SHOW_DWARF");
    assert_eq!(f.civilization_prereq, Some(d.t::<CivilizationType>("CIVILIZATION_BALSERAPHS")));
    assert_eq!(f.create_building_type, Some(d.t::<BuildingType>("BUILDING_DWARF_CAGE")));
    assert!(f.ignore_has_casted && f.in_borders_only);
    assert_eq!(f.ai_weight, 30);

    assert_eq!(spell("SPELL_ARENA_BATTLE").building_prereq, Some(d.t::<BuildingType>("BUILDING_ARENA")));
    let h = spell("SPELL_HASTE");
    assert_eq!(h.add_promotion_type1, Some(d.t::<PromotionType>("PROMOTION_HASTED")));
    assert_eq!(h.remove_promotion_type1, Some(d.t::<PromotionType>("PROMOTION_SLOW")));
    assert_eq!(spell("SPELL_ADD_TO_CITY").change_population, 1);
}

#[test]
fn builds_feature_structs() {
    let d = data();
    let farm = &d.builds[d.t::<BuildType>("BUILD_FARM")];
    assert_eq!(farm.tech_prereq, Some(d.t::<TechType>("TECH_AGRICULTURE")));
    assert_eq!(farm.time, 500);
    assert_eq!(farm.cost, 0);
    assert!(!farm.kill);
    assert_eq!(farm.improvement, Some(d.t::<ImprovementType>("IMPROVEMENT_FARM")));
    assert_eq!(farm.route, None);
    let jungle = d.t::<FeatureType>("FEATURE_JUNGLE");
    let forest = d.t::<FeatureType>("FEATURE_FOREST");
    let ancient = d.t::<FeatureType>("FEATURE_FOREST_ANCIENT");
    assert_eq!(farm.feature_tech[jungle], Some(d.t::<TechType>("TECH_BRONZE_WORKING")));
    assert_eq!(farm.feature_time[jungle], 400);
    assert_eq!(farm.feature_production[jungle], 0);
    assert!(farm.feature_remove[jungle]);
    assert_eq!(farm.feature_tech[forest], Some(d.t::<TechType>("TECH_MINING")));
    assert_eq!(farm.feature_time[forest], 250);
    assert_eq!(farm.feature_production[forest], 20);
    assert_eq!(farm.feature_time[ancient], 500);
    assert_eq!(farm.feature_production[ancient], 30);
    // Features without a <FeatureStruct> keep the SetFeatureStruct defaults.
    let flood = d.t::<FeatureType>("FEATURE_FLOOD_PLAINS");
    assert_eq!(farm.feature_tech[flood], None);
    assert_eq!(farm.feature_time[flood], 0);
    assert!(!farm.feature_remove[flood]);

    let road = &d.builds[d.t::<BuildType>("BUILD_ROAD")];
    assert_eq!(road.route, Some(d.t::<RouteType>("ROUTE_ROAD")));
    assert_eq!(road.improvement, None);
    assert_eq!(road.time, 200);
    assert_eq!(road.tech_prereq, None);
    assert!(road.feature_tech.iter().all(|t| t.is_none()));
    let camp = &d.builds[d.t::<BuildType>("BUILD_CAMP")];
    assert_eq!(camp.tech_prereq, Some(d.t::<TechType>("TECH_EXPLORATION")));

    assert!(d.builds[d.t::<BuildType>("BUILD_FISHING_BOATS")].kill);
}

#[test]
fn missions_commands_automates() {
    let d = data();
    let mv = &d.missions[MissionType::MISSION_MOVE_TO];
    assert_eq!(mv.base.type_, "MISSION_MOVE_TO");
    assert_eq!(mv.time, 4);
    assert!(mv.target && !mv.build && !mv.visible);
    let build = &d.missions[MissionType::MISSION_BUILD];
    assert!(build.build);
    assert_eq!(build.time, 0);
    let pillage = &d.missions[MissionType::MISSION_PILLAGE];
    assert_eq!(pillage.time, 10);
    assert!(pillage.visible);

    assert!(d.commands[CommandType::COMMAND_UPGRADE].all);
    assert!(!d.commands[CommandType::COMMAND_PROMOTION].all);
    let del = &d.commands[CommandType::COMMAND_DELETE];
    assert!(del.confirm_command && del.visible);
    // The entry inside the nested <CommandInfos> container keeps its enum slot.
    assert_eq!(d.commands[CommandType::COMMAND_AUTOMATE_SPELL].base.type_, "COMMAND_AUTOMATE_SPELL");
    assert!(d.commands.iter().all(|c| c.automate.is_none()));

    for (i, a) in d.automates.iter_enumerated() {
        assert_eq!(a.command, Some(CommandType::COMMAND_AUTOMATE));
        assert_eq!(a.automate, Some(i), "automate entries are in AutomateTypes order");
        assert!(a.visible);
        assert_eq!(a.base.type_, "", "automates.jsonc has no <Type>");
    }
    assert_eq!(d.automates[AutomateType::AUTOMATE_TERRAFORMING].base.description, "TXT_KEY_ACTION_AUTOMATE_TERRAFORMING");
}

#[test]
fn special_units() {
    let d = data();
    let spell_unit = &d.special_units[d.t::<SpecialUnitType>("SPECIALUNIT_SPELL")];
    assert!(spell_unit.valid && spell_unit.city_load);
    let people = &d.special_units[d.t::<SpecialUnitType>("SPECIALUNIT_PEOPLE")];
    assert!(people.valid && !people.city_load);
    // C++ quirk: the XML's <CarrierUnitAIs> is never read (C++ looks for <CarrierUnitAITypes>).
    for s in d.special_units.iter() {
        assert_eq!(s.carrier_unit_ai_type.len(), UnitAIType::NUM);
        assert!(s.carrier_unit_ai_type.iter().all(|b| !b));
        assert!(s.production_traits.iter().all(|v| *v == 0));
    }
}

/// No city trains a unit with a minimum level: one with a cost must be another unit's upgrade.
#[test]
fn a_unit_with_a_minimum_level_is_an_upgrade() {
    let d = data();
    for u in d.units.iter().filter(|u| u.min_level > 0 && u.production_cost > 0) {
        let class = u.unit_class_type.expect("a class");
        assert!(d.units.iter().any(|v| v.upgrade_unit_class[class]), "{}: no unit upgrades to it", u.base.type_);
    }
}

/// The Scorpion Clan's units are given, never trained: a cost would let one be bought out and
/// disbanded for lack of gold as a trained unit is.
#[test]
fn the_scorpion_clans_units_have_no_cost() {
    let d = data();
    let clan: Vec<&UnitInfo> = d.units.iter().filter(|u| u.base.type_.ends_with("_SCORPION_CLAN")).collect();
    assert!(clan.iter().any(|u| u.base.type_ == "UNIT_CHARIOT_SCORPION_CLAN"));
    for u in clan {
        assert_eq!(u.production_cost, -1, "{}", u.base.type_);
    }
}
