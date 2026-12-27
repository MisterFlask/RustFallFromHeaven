//! The two career choices through the ordinary commands, the unit life cycle and data.
mod military;

use ffh_core::engagement::{HitCtx, Side};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;
use military::*;

fn grant_mana(w: &mut World, sphere: &str, n: i32) {
    let b = w.g.d.t::<BonusType>(&format!("BONUS_MANA_{sphere}"));
    w.g.city_change_free_bonus(w.home, b, n);
    assert!(w.g.player_has_bonus(P0, b));
}

fn level(g: &mut Game, u: UnitId, to: i32) {
    let xp = g.py_get_experience_needed(to - 1, P0);
    g.unit_set_experience(u, xp, -1);
    g.unit_test_promotion_ready(u);
    assert_eq!(g.units[u].level, to);
}

fn pick(g: &mut Game, u: UnitId, p: PromotionType) {
    assert!(g.unit_training_options(u).contains(&p), "missing {}", g.d.type_name(p));
    assert!(g.unit_can_promote(u, Some(p), None));
    let old = g.units[u].level;
    g.unit_promote(u, Some(p), None);
    assert_eq!(g.units[u].level, old);
    assert!(g.units[u].has_promotion[p]);
}

/// A ship keeps the old menu, but learns no rank of Channeling: no sphere's higher ranks are open to
/// it (the help's "Available To"). Nor Barrage, which needs collateral damage.
#[test]
fn a_ship_can_pick_no_rank_of_a_sphere() {
    let d = ffh_data::global();
    let naval = d.t::<UnitCombatType>("UNITCOMBAT_NAVAL");
    let open = |name: &str| ffh_core::unit::training::promotion_pick_combats(d, d.t::<PromotionType>(name)).contains(&naval);
    for name in ["PROMOTION_LAW2", "PROMOTION_LAW3", "PROMOTION_LIFE2", "PROMOTION_FIRE3", "PROMOTION_BARRAGE1"] {
        assert!(!open(name), "{name}");
    }
    assert!(open("PROMOTION_COMBAT1") && open("PROMOTION_FLANKING1"));
}

#[test]
fn two_choices_are_stable_authoritative_and_grant_growth_retroactively() {
    let mut w = world();
    let u = w.unit("UNIT_WARRIOR", 10, 6);
    let d = w.g.d;
    assert!(w.g.unit_uses_training(u));
    assert!(w.g.unit_training_options(u).is_empty());
    level(&mut w.g, u, 2);
    let before = w.g.save();
    let roles = w.g.unit_training_options(u);
    assert_eq!(roles.len(), 3);
    assert!(roles
        .iter()
        .all(|&p| matches!(d.promotions[p].training, Some(Training::Primary(_)))));
    assert_eq!(roles, w.g.unit_training_options(u));
    assert_eq!(before, w.g.save(), "opening a menu must not advance game RNG");
    let mut g = Game::load(d, &before).unwrap();
    assert_eq!(roles, g.unit_training_options(u));
    for p in d.promotions.keys() {
        assert_eq!(g.unit_can_promote(u, Some(p), None), roles.contains(&p), "{}", d.type_name(p));
    }
    let chosen = roles[0];
    let old_pct = g.units[u].stat_pct;
    level(&mut g, u, 6);
    assert_eq!(g.unit_training_options(u), roles);
    pick(&mut g, u, chosen);
    let specialties = g.unit_training_options(u);
    assert_eq!(specialties.len(), 3);
    assert!(specialties
        .iter()
        .all(|&p| matches!(d.promotions[p].training, Some(Training::Specialty(_)))));
    assert!(!g.unit_can_promote(u, Some(roles[1]), None));
    pick(&mut g, u, specialties[0]);
    assert!(g.unit_training_options(u).is_empty());
    assert!(!g.units[u].promotion_ready);
    level(&mut g, u, 10);
    for s in StatType::ALL {
        let info = &d.promotions[chosen];
        let i = s.idx();
        assert_eq!(
            g.units[u].stat_pct[i],
            old_pct[i] + info.stat_changes[i].percent + 9 * info.growth[i].percent
        );
    }
    let pct = g.units[u].stat_pct;
    let flat = g.units[u].stat_flat;
    g.unit_test_promotion_ready(u);
    g.unit_set_level(u, 7);
    g.unit_set_level(u, 10);
    assert_eq!((g.units[u].stat_pct, g.units[u].stat_flat), (pct, flat));
    assert!(!g.units[u].promotion_ready);
    assert!(g.unit_training_options(u).is_empty());
    let loaded = Game::load(d, &g.save()).unwrap();
    assert_eq!(loaded.unit_career(u), g.unit_career(u));
    assert_eq!(loaded.units[u].stat_pct, pct);
}

#[test]
fn pre_training_saves_are_rejected_before_reading_the_new_battle_layout() {
    use ffh_core::save::{LoadError, FORMAT_VERSION};
    let w = world();
    let mut save = w.g.save();
    for version in [93u32, 94] {
        save[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(matches!(
            Game::load(w.g.d, &save),
            Err(LoadError::UnsupportedVersion { found, supported: FORMAT_VERSION }) if found == version
        ));
    }
}

#[test]
fn independent_drafts_have_no_duplicates_and_cover_each_regular_class() {
    let mut w = world();
    for name in [
        "UNIT_WARRIOR",
        "UNIT_HUNTER",
        "UNIT_HORSEMAN",
        "UNIT_ARCHER",
        "UNIT_CATAPULT",
        "UNIT_PRIEST_OF_LEAVES",
    ] {
        let u = w.unit(name, 10, 6);
        level(&mut w.g, u, 3);
        let mut all = Vec::new();
        for seed in 0..50 {
            w.g.units[u].ai_birthmark = seed;
            let opts = w.g.unit_training_options(u);
            assert_eq!(opts.len(), 3, "{name}");
            assert!(opts[0] != opts[1] && opts[1] != opts[2] && opts[0] != opts[2]);
            all.extend(opts);
        }
        all.sort_unstable();
        all.dedup();
        // (A siege engine has the three ranged archetypes, and always chooses among them.)
        assert_eq!(all.len() > 3, name != "UNIT_CATAPULT", "{name} needs a real draft");
        let p = w.g.unit_training_options(u)[0];
        pick(&mut w.g, u, p);
        assert_eq!(w.g.unit_training_options(u).len(), 3);
    }
}

#[test]
fn two_spheres_from_all_owned_mana_keep_their_ranks_and_one_mutation_on_upgrade() {
    let mut w = world();
    let d = w.g.d;
    for sphere in ["ICE", "CHAOS", "BODY", "EARTH", "WATER"] {
        grant_mana(&mut w, sphere, 4);
    }
    let u = w.unit("UNIT_ADEPT", 10, 6);
    let choices = w.g.unit_training_options(u);
    assert!(choices.len() >= 5, "{choices:?}");
    let promo = |key| d.t::<PromotionType>(key);
    assert!(
        !w.g.units[u].has_promotion[promo("PROMOTION_CHAOS1")],
        "duplicate nodes should not grant spheres"
    );
    pick(&mut w.g, u, promo("PROMOTION_PRIMARY_ICE"));
    assert!(w.g.units[u].has_promotion[promo("PROMOTION_ICE1")]);
    assert!(!w.g.units[u].has_promotion[promo("PROMOTION_ICE2")]);
    level(&mut w.g, u, 3);
    assert!(!w.g.unit_can_promote(u, Some(promo("PROMOTION_SECONDARY_ICE")), None));
    assert_eq!(w.g.unit_training_options(u).len(), choices.len() - 1);
    let before = w.g.units[u].stat_flat;
    pick(&mut w.g, u, promo("PROMOTION_SECONDARY_CHAOS"));
    assert_eq!(before, w.g.units[u].stat_flat, "no passive from secondary");
    assert!(w.g.unit_career(u).mutation.is_none());
    let mage = w.unit("UNIT_MAGE", 10, 6);
    w.g.unit_convert(mage, u);
    assert_eq!(w.g.unit_career(mage).archetype(d), Some(Archetype::Ice));
    for key in ["PROMOTION_CHAOS2", "PROMOTION_ICE2"] {
        assert!(w.g.units[mage].has_promotion[promo(key)]);
    }
    let m = w.g.unit_career(mage).mutation.expect("Chaos II grants a mutation");
    let mut g = Game::load(d, &w.g.save()).unwrap();
    let arch = g.player_init_unit(P0, d.t::<UnitType>("UNIT_ARCHMAGE"), 10, 6, None, None);
    g.unit_convert(arch, mage);
    for key in ["PROMOTION_CHAOS3", "PROMOTION_ICE3"] {
        assert!(g.units[arch].has_promotion[promo(key)], "{key}");
    }
    assert_eq!(g.unit_career(arch).mutation, Some(m));
    assert_eq!(
        d.training_promotions
            .iter()
            .filter(|&&p| g.units[arch].has_promotion[p] && matches!(d.promotions[p].training, Some(Training::Mutation(_))))
            .count(),
        1
    );
    assert!(!g.units[arch].promotion_ready);
    assert!(g.unit_training_options(arch).is_empty());
}

#[test]
fn incompatible_primary_reopens_only_that_slot_and_replaces_its_growth() {
    for (src, dst, lost) in [
        ("UNIT_WARRIOR", "UNIT_ARCHER", "PROMOTION_ARCHETYPE_MAULER"),
        ("UNIT_DISCIPLE_THE_ORDER", "UNIT_CRUSADER", "PROMOTION_ARCHETYPE_PHYSICIAN"),
    ] {
        let mut w = world();
        let u = w.unit(src, 10, 6);
        let d = w.g.d;
        let p = d.t::<PromotionType>(lost);
        level(&mut w.g, u, 6);
        assert!(w.g.training_fits_type(w.g.units[u].unit_type, p));
        w.g.unit_set_has_promotion(u, p, true);
        let specialty = w.g.unit_training_options(u)[0];
        pick(&mut w.g, u, specialty);
        let next = w.unit(dst, 10, 6);
        let base = w.g.units[next].stat_pct;
        w.g.unit_convert(next, u);
        assert!(w.g.units[next].promotion_ready);
        assert_eq!(w.g.unit_career(next).primary, None);
        assert_eq!(w.g.unit_career(next).secondary, Some(specialty));
        let draft = w.g.unit_promotion_options(next);
        assert_eq!(draft.len(), 3);
        assert!(!draft.contains(&p));
        let mut g = Game::load(d, &w.g.save()).unwrap();
        assert_eq!(g.unit_promotion_options(next), draft);
        pick(&mut g, next, draft[0]);
        assert_eq!(g.unit_career(next).secondary, Some(specialty));
        assert!(g.unit_training_options(next).is_empty());
        for i in 0..base.len() {
            let bonus = |p: PromotionType| d.promotions[p].stat_changes[i].percent + 5 * d.promotions[p].growth[i].percent;
            assert_eq!(g.units[next].stat_pct[i], base[i] + bonus(specialty) + bonus(draft[0]));
        }
    }
}

/// The creatures with a role of their own start with it, grow by it from the first level, and choose
/// only a specialty; no other unit is offered a role.
#[test]
fn a_fixed_role_takes_the_place_of_the_archetype() {
    use Archetype::*;
    let mut w = world();
    let d = w.g.d;
    for (unit, role, rule) in [
        ("UNIT_CHAOS_MARAUDER", "RAVAGER", Berserker),
        ("UNIT_REVELERS", "ENTICER", Abductor),
        ("UNIT_SUCCUBUS", "TEMPTRESS", Own),
        ("UNIT_TAR_DEMON", "LIVING_WALL", Bulwark),
        ("UNIT_MANTICORE", "MAN_EATER", Reaper),
        ("UNIT_MINOTAUR", "GORER", Mauler),
        ("UNIT_PYRE_ZOMBIE", "LIVING_PYRE", Own),
        ("UNIT_FLAGBEARER", "STANDARD_BEARER", Bulwark),
        ("UNIT_GRIGORI_MEDIC", "FIELD_SURGEON", Physician),
        ("UNIT_DISEASED_CORPSE", "PLAGUE_BEARER", Own),
        ("UNIT_DROWN", "DROWNER", Abductor),
        ("UNIT_MIMIC", "SHAPE_THIEF", Own),
        ("UNIT_ANGEL_OF_DEATH", "EXECUTIONER", Reaper),
        ("UNIT_HERALD_OF_AGARES", "DREAD_HERALD", Own),
        ("UNIT_WEREWOLF", "CURSEBEARER", Reaper),
        ("UNIT_RAVENOUS_WEREWOLF", "CURSEBEARER", Reaper),
        ("UNIT_GREATER_WEREWOLF", "CURSEBEARER", Reaper),
        ("UNIT_ABASHI", "CITY_BURNER", Breacher),
        ("UNIT_ACHERON", "COLOSSUS", Juggernaut),
        ("UNIT_DRIFA", "CITY_BURNER", Breacher),
        ("UNIT_EURABATRES", "CITY_BURNER", Breacher),
        ("UNIT_SYLVARITH", "CITY_BURNER", Breacher),
        ("UNIT_BEAST_OF_AGARES", "COLOSSUS", Juggernaut),
        ("UNIT_HILL_GIANT", "BRUTE", Mauler),
        ("UNIT_CLAN_GIANT", "BRUTE", Mauler),
        ("UNIT_THRUMM", "BRUTE", Mauler),
        ("UNIT_BEAR", "BRUTE", Mauler),
        ("UNIT_POLAR_BEAR", "BRUTE", Mauler),
        ("UNIT_GORILLA", "BRUTE", Mauler),
        ("UNIT_ELEPHANT", "BRUTE", Mauler),
        ("UNIT_WOLF", "PACK_HUNTER", Reaper),
        ("UNIT_WOLF_PACK", "PACK_HUNTER", Reaper),
        ("UNIT_LION", "PACK_HUNTER", Reaper),
        ("UNIT_LION_PRIDE", "PACK_HUNTER", Reaper),
        ("UNIT_TIGER", "PACK_HUNTER", Reaper),
        ("UNIT_BABY_SPIDER", "VENOMOUS", Skirmisher),
        ("UNIT_GIANT_SPIDER", "VENOMOUS", Skirmisher),
        ("UNIT_SCORPION", "VENOMOUS", Skirmisher),
        ("UNIT_BROOD_SPIDER", "VENOMOUS", Skirmisher),
        ("UNIT_SPIDER_QUEEN", "VENOMOUS", Skirmisher),
        ("UNIT_GRIFFON", "RAPTOR", Duelist),
        ("UNIT_DUIN", "CURSEBEARER", Reaper),
        ("UNIT_ALAZKAN", "NIGHTBLADE", Reaper),
        ("UNIT_ARS", "SOUL_REAPER", Reaper),
        ("UNIT_ARTHENDAIN", "CHAIN_BOLT", Harpoonist),
        ("UNIT_BAMBUR", "RUNESMITH", Breacher),
        ("UNIT_BARNAXUS", "LIVING_ENGINE", Juggernaut),
        ("UNIT_BASIUM", "AVENGER", Berserker),
        ("UNIT_BRIGIT", "GUARDIAN_FLAME", Bulwark),
        ("UNIT_BUBOES", "WARBRINGER", Berserker),
        ("UNIT_CHALID", "SUN_PROPHET", Physician),
        ("UNIT_DONAL", "CRUSADE_CAPTAIN", Bulwark),
        ("UNIT_GILDEN", "MASTER_ARCHER", Marksman),
        ("UNIT_GUYBRUSH", "SWASHBUCKLER", Duelist),
        ("UNIT_HERNE", "HUNT_LORD", Skirmisher),
        ("UNIT_HYBOREM", "SOUL_TAKER", Abductor),
        ("UNIT_IRA", "FURY", Berserker),
        ("UNIT_KITHRA", "FOREST_LANCER", Duelist),
        ("UNIT_LOSHA", "BLOOD_HUNTER", Reaper),
        ("UNIT_LUCIAN", "FROSTFANG", Berserker),
        ("UNIT_MAGNADINE", "RAIDER_LORD", Reaper),
        ("UNIT_MARDERO", "DARK_PROPHET", Physician),
        ("UNIT_MAROS", "STONE_WALL", Bulwark),
        ("UNIT_MESHABBER", "ARCHDEMON", Juggernaut),
        ("UNIT_ORTHUS", "WARLORD", Mauler),
        ("UNIT_RANTINE", "CHIEFTAIN", Duelist),
        ("UNIT_RATHUS", "GHOST_BLADE", WitchHunter),
        ("UNIT_ROSIER", "OATHBREAKER", Breacher),
        ("UNIT_SAVEROUS", "WRECKER", Mauler),
        ("UNIT_SPHENER", "ARCHANGEL", Physician),
        ("UNIT_STEPHANOS", "CONQUEROR", Breacher),
        ("UNIT_TEUTORIX", "SIEGEBREAKER", Breacher),
        ("UNIT_TUMTUM", "BOAR_CHARGER", Mauler),
        ("UNIT_VALIN", "KNIGHT_CHAMPION", Duelist),
        ("UNIT_WAR_MACHINE", "SIEGE_BEAST", Breacher),
        ("UNIT_WILBOMAN", "AVALANCHE", Mauler),
        ("UNIT_WRATH", "WRATH_UNBOUND", Berserker),
        ("UNIT_YERSINIA", "PESTILENCE", Skirmisher),
        ("UNIT_YVAIN", "FOREST_LORD", Physician),
        ("UNIT_CAPTAIN_GENERAL", "CONDOTTIERE", Reaper),
        ("UNIT_SARIEL", "FALLEN_FLAME", Berserker),
        ("UNIT_ERLKING", "WILD_HUNTSMAN", Abductor),
        ("UNIT_GRAND_MASTER", "GRAND_MARSHAL", Bulwark),
        ("UNIT_SLITHERKING", "SERPENT_KING", WitchHunter),
        ("UNIT_DAWNBRINGER", "LANTERN_BEARER", Marksman),
        ("UNIT_WHISPERER", "MADDENER", Own),
    ] {
        let u = w.unit(unit, 10, 6);
        let p = d.t::<PromotionType>(&format!("PROMOTION_ROLE_{role}"));
        assert_eq!(w.g.unit_career(u).primary, Some(p), "{unit}");
        assert_eq!(w.g.unit_career(u).archetype(d), Some(rule));
        let base = w.g.units[u].stat_pct;
        level(&mut w.g, u, 2);
        assert!(!w.g.units[u].promotion_ready, "{unit}: no archetype to choose");
        for i in 0..base.len() {
            assert_eq!(w.g.units[u].stat_pct[i], base[i] + d.promotions[p].growth[i].percent);
        }
        level(&mut w.g, u, 3);
        let offers = w.g.unit_training_options(u);
        assert!(offers.len() == 3 && offers.iter().all(|&o| matches!(d.promotions[o].training, Some(Training::Specialty(_)))));
        // No other type fits the role.
        assert!(d.units.keys().filter(|&t| w.g.training_fits_type(t, p)).all(|t| d.units[t].free_promotions[p]));
    }
    // A trained Warrior becomes a Pyre Zombie: its archetype gives way to the role.
    let warrior = w.unit("UNIT_WARRIOR", 10, 6);
    level(&mut w.g, warrior, 2);
    let mauler = w.g.unit_training_options(warrior)[0];
    pick(&mut w.g, warrior, mauler);
    let zombie = w.unit("UNIT_PYRE_ZOMBIE", 10, 6);
    w.g.unit_convert(zombie, warrior);
    assert_eq!(w.g.unit_career(zombie).primary, Some(d.t("PROMOTION_ROLE_LIVING_PYRE")));
    assert!(!w.g.units[zombie].has_promotion[mauler] && !w.g.units[zombie].promotion_ready);
    // And a Pyre Zombie that becomes a Champion chooses at level 2, with no pick for its role.
    let green = w.unit("UNIT_PYRE_ZOMBIE", 10, 6);
    let champion = w.unit("UNIT_CHAMPION", 10, 6);
    w.g.unit_convert(champion, green);
    assert_eq!((w.g.unit_career(champion).primary, w.g.units[champion].free_promotion_pick), (None, 0));
}

#[test]
fn healers_draft_no_career_that_only_attacks() {
    let mut w = world();
    let d = w.g.d;
    for (unit, heals) in [("UNIT_DISCIPLE_THE_ORDER", true), ("UNIT_PRIEST_OF_LEAVES", true), ("UNIT_CRUSADER", false)] {
        let u = w.unit(unit, 10, 6);
        let fits = |p: &str| w.g.training_fits_type(w.g.units[u].unit_type, d.t(p));
        assert_eq!(fits("PROMOTION_ARCHETYPE_PHYSICIAN"), heals, "{unit}");
        assert_eq!(fits("PROMOTION_ARCHETYPE_PIKEMAN"), !heals, "{unit}");
        assert_eq!(fits("PROMOTION_ARCHETYPE_WITCH_HUNTER"), !heals, "{unit}");
    }
}

#[test]
fn legal_primary_survives_a_change_of_class_even_outside_the_new_draft() {
    let mut w = world();
    let u = w.unit("UNIT_WARRIOR", 10, 6);
    let next = w.unit("UNIT_ARCHER", 10, 6);
    let p = w.g.d.t::<PromotionType>("PROMOTION_ARCHETYPE_WITCH_HUNTER");
    level(&mut w.g, u, 2);
    level(&mut w.g, next, 2);
    let seed = (0..100).find(|&i| {
        w.g.units[next].ai_birthmark = i;
        !w.g.unit_training_options(next).contains(&p)
    }).unwrap();
    w.g.units[u].ai_birthmark = seed;
    w.g.unit_set_has_promotion(u, p, true);
    w.g.unit_convert(next, u);
    assert_eq!(w.g.unit_career(next).primary, Some(p));
    assert!(w.g.unit_training_options(next).is_empty());
}

#[test]
fn a_disciple_upgrading_to_a_mage_keeps_veterancy_and_gets_two_spheres() {
    let mut w = world();
    let d = w.g.d;
    for s in ["FIRE", "ICE"] {
        grant_mana(&mut w, s, 1);
    }
    let disciple = w.unit("UNIT_DISCIPLE_THE_ASHEN_VEIL", 10, 6);
    level(&mut w.g, disciple, 5);
    for _ in 0..2 {
        let p = w.g.unit_training_options(disciple)[0];
        pick(&mut w.g, disciple, p);
    }
    let old = w.g.unit_career(disciple);
    let mage = w.unit("UNIT_MAGE", 10, 6);
    let magic = StatType::Magic.idx();
    let base_magic = w.g.units[mage].stat_pct[magic];
    w.g.unit_convert(mage, disciple);
    assert_eq!(w.g.units[mage].level, 5);
    assert!(w.g.units[mage].promotion_ready);
    assert!(!w.g.units[mage].has_promotion[old.primary.unwrap()]);
    assert!(!w.g.units[mage].has_promotion[old.secondary.unwrap()]);
    assert!(w.g.units[mage].has_promotion[d.t::<PromotionType>("PROMOTION_MEDIC1")]);
    let ice = d.t::<PromotionType>("PROMOTION_PRIMARY_ICE");
    pick(&mut w.g, mage, ice);
    pick(&mut w.g, mage, d.t("PROMOTION_SECONDARY_FIRE"));
    for s in ["PROMOTION_FIRE2", "PROMOTION_ICE2"] {
        assert!(w.g.units[mage].has_promotion[d.t::<PromotionType>(s)]);
    }
    assert_eq!(
        w.g.units[mage].stat_pct[magic],
        base_magic + 4 * d.promotions[ice].growth[magic].percent
    );
}

#[test]
fn a_veteran_witch_hunter_still_beats_a_novice_duelist_in_a_melee_duel() {
    use ffh_core::engagement::{ForecastSight, ForecastTurn};
    let mut w = world();
    let g = &mut w.g;
    let d = g.d;
    let enemy = PlayerId(1);
    g.team_declare_war(g.players[P0].team, g.players[enemy].team, false, None);
    let ty = d.t::<UnitType>("UNIT_WARRIOR");
    let veteran = g.player_init_unit(P0, ty, 10, 6, None, None);
    let novice = g.player_init_unit(enemy, ty, 11, 6, None, None);
    for (u, p) in [
        (veteran, "PROMOTION_ARCHETYPE_WITCH_HUNTER"),
        (novice, "PROMOTION_ARCHETYPE_DUELIST"),
    ] {
        g.unit_set_level(u, 2);
        g.unit_set_has_promotion(u, d.t(p), true);
    }
    let chance = |g: &Game| {
        g.engage_forecast_if(
            &[veteran],
            g.unit_plot(veteran),
            g.unit_plot(novice),
            &[],
            512,
            ForecastSight::Defender,
            ForecastTurn::Now,
        )
        .unwrap()
        .won_permille
    };
    let peer = chance(g);
    g.unit_set_level(veteran, 10);
    let experienced = chance(g);
    assert!(
        peer < 500 && experienced >= 800,
        "Witch Hunter win rate per mille at Lv. 2/10: {peer}/{experienced}"
    );
}

#[test]
fn specialties_apply_only_in_the_named_matchup() {
    let mut w = world();
    let u = w.unit("UNIT_WARRIOR", 10, 6);
    let t = w.unit("UNIT_WARRIOR", 11, 6);
    let ctx = HitCtx::new(w.g.unit_plot(u), w.g.unit_plot(t));
    let dmg = |g: &Game| g.engage_hit(u, t, Side::Attacker, &ctx).pct;
    let base = dmg(&w.g);
    w.g.unit_set_has_promotion(u, w.g.d.t::<PromotionType>("PROMOTION_SPECIALTY_VETERAN_HUNTER"), true);
    assert_eq!(dmg(&w.g), base);
    w.g.unit_set_level(t, 2);
    assert_eq!(dmg(&w.g), base * 130 / 100);
    w.g.unit_set_level(u, 3);
    assert_eq!(dmg(&w.g), base);
}

#[test]
fn one_battle_effect_per_sphere_tier_including_summons_and_mutation() {
    let d = ffh_data::global();
    let mut n = 0;
    for &p in &d.training_promotions {
        let Some(Training::Sphere(a, first)) = d.promotions[p].training else {
            continue;
        };
        n += 1;
        let bonus = d.promotions[first].bonus_prereq.unwrap();
        let ranks = ffh_core::ffh::events::adept_mana_promotions(d, bonus).unwrap();
        assert_eq!(ranks[0], first);
        assert_eq!(d.promotions[ranks[0]].promotion_next_level, Some(ranks[1]));
        assert_eq!(d.promotions[ranks[1]].promotion_next_level, Some(ranks[2]));
        assert_eq!(
            d.training_promotions
                .iter()
                .filter(|&&s| d.promotions[s].training == Some(Training::SecondSphere(a, first)))
                .count(),
            1
        );
        for rank in ranks {
            let effects: Vec<_> = d
                .spells
                .keys()
                .filter(|&s| {
                    let x = &d.spells[s];
                    (x.promotion_prereq1 == Some(rank) || x.promotion_prereq2 == Some(rank))
                        && (x.battle_summon || d.battle_spells.contains(&s))
                        && !x.taught_only
                        && !x.wonder_outcome
                })
                .map(|s| d.type_name(s))
                .collect();
            let mutations = usize::from(d.type_name(rank) == "PROMOTION_CHAOS2");
            assert!(effects.len() + mutations <= 1, "{}: {effects:?}", d.type_name(rank));
        }
    }
    assert_eq!(n, 18);
}

#[test]
fn channeling_grants_advance_both_spheres_and_mutation_never_rerolls() {
    let mut w = world();
    for sphere in ["AIR", "CHAOS"] {
        grant_mana(&mut w, sphere, 1);
    }
    let d = w.g.d;
    let u = w.unit("UNIT_ADEPT", 10, 6);
    level(&mut w.g, u, 3);
    pick(&mut w.g, u, d.t("PROMOTION_PRIMARY_CHAOS"));
    pick(&mut w.g, u, d.t("PROMOTION_SECONDARY_AIR"));
    w.g.unit_set_has_promotion(u, d.t("PROMOTION_CHANNELING2"), true);
    let m = w.g.unit_career(u).mutation.expect("Chaos II");
    assert!(w.g.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_AIR2")]);
    w.g.unit_set_has_promotion(u, d.t("PROMOTION_CHAOS2"), false);
    w.g.unit_set_has_promotion(u, d.t("PROMOTION_CHAOS2"), true);
    assert_eq!(w.g.unit_career(u).mutation, Some(m));
}

#[test]
fn explicit_card_unlocks_preserve_two_career_slots_and_do_not_grant_levels() {
    let mut w = world();
    let u = w.unit("UNIT_WARRIOR", 10, 6);
    let d = w.g.d;
    let card = d.t::<PromotionType>("PROMOTION_SPELLSWORD_GRAVE_TOUCH");
    level(&mut w.g, u, 4);
    for _ in 0..2 {
        let choice = w.g.unit_training_options(u)[0];
        pick(&mut w.g, u, choice);
    }
    let role = w.g.unit_career(u);
    assert!(!w.g.unit_can_promote(u, Some(card), None));
    let team = w.g.players[P0].team;
    w.g.team_set_has_tech(team, d.t("TECH_CARD_SPELLSWORD"), true, Some(P0), false, false);
    w.g.unit_test_promotion_ready(u);
    assert!(w.g.units[u].promotion_ready);
    assert!(w.g.unit_can_promote(u, Some(card), None));
    w.g.unit_promote(u, Some(card), None);
    assert!(w.g.units[u].has_promotion[card]);
    assert!(w.g.unit_promotion_options(u).is_empty());
    assert_eq!(w.g.unit_career(u), role);
    assert_eq!(w.g.units[u].level, 4);
    w.g.team_set_has_tech(team, d.t("TECH_CARD_HOMUNCULUS_VATS"), true, Some(P0), false, false);
    let homunculus = w.unit("UNIT_HOMUNCULUS", 10, 6);
    let chill = Some(d.t::<PromotionType>("PROMOTION_HOMUNCULUS_CHILL"));
    let combat = Some(d.t::<PromotionType>("PROMOTION_COMBAT1"));
    assert!(w.g.unit_can_promote(homunculus, chill, None));
    // Its first choice is its spell; holding it, it levels through the old menu.
    assert!(!w.g.unit_can_promote(homunculus, combat, None), "its spell first");
    // The turn's test leaves the free pick open, with too little experience for a level.
    assert!(w.g.units[homunculus].experience < w.g.unit_experience_needed(homunculus));
    w.g.unit_test_promotion_ready(homunculus);
    assert!(w.g.units[homunculus].promotion_ready);
    let level = w.g.units[homunculus].level;
    w.g.unit_promote(homunculus, chill, None);
    assert!(w.g.units[homunculus].has_promotion[chill.unwrap()]);
    let h = &w.g.units[homunculus];
    assert_eq!((h.free_promotion_pick, h.level, h.promotion_ready), (0, level, false));
    w.g.unit_set_promotion_ready(homunculus, true);
    assert!(w.g.unit_can_promote(homunculus, combat, None));
}

#[test]
fn summons_cap_at_two_even_if_twincast_and_summoner_coincide() {
    let mut w = world();
    let u = w.unit("UNIT_MAGE", 10, 6);
    let d = w.g.d;
    let trait_id = d.traits.keys().find(|&t| d.traits[t].summon_multiplier == 2).unwrap();
    w.g.players[P0].traits[trait_id] = true;
    w.g.unit_set_has_promotion(u, d.t("PROMOTION_TWINCAST"), true);
    w.g.unit_set_has_promotion(u, d.t("PROMOTION_DEATH2"), true);
    assert_eq!(w.g.unit_summon_count(u), 4);
    assert_eq!(w.g.unit_battle_summons(u).len(), 2);
    assert_eq!(w.g.unit_summon_places(u), 2);
}

/// The Halo's revival follows a heal, so only a disciple that heals in battle is offered it.
#[test]
fn the_halo_is_offered_only_to_a_disciple_that_heals_in_battle() {
    let mut w = world();
    let d = w.g.d;
    let halo = d.t::<PromotionType>("PROMOTION_HALO");
    let team = w.g.players[P0].team;
    w.g.team_set_has_tech(team, d.t("TECH_CARD_HALO"), true, Some(P0), false, false);
    for (name, heals) in [("UNIT_CRUSADER", false), ("UNIT_PRIEST_OF_THE_ORDER", true)] {
        let u = w.unit(name, 10, 6);
        level(&mut w.g, u, 4);
        for _ in 0..2 {
            let choice = w.g.unit_training_options(u)[0];
            pick(&mut w.g, u, choice);
        }
        assert_eq!(w.g.unit_promotion_options(u).contains(&halo), heals, "{name}");
        assert_eq!(w.g.unit_can_promote(u, Some(halo), None), heals, "{name}");
    }
}

/// A missionary that upgrades into a unit that spreads no religion takes the reserve's unit AI (a
/// caster its own), and keeps it and its group through the conversion.
#[test]
fn an_upgraded_missionary_is_no_missionary() {
    let mut w = world();
    let missionary = Some(UnitAIType::UNITAI_MISSIONARY);
    for (from, to, want) in [
        ("UNIT_DISCIPLE_THE_ORDER", "UNIT_PRIEST_OF_THE_ORDER", UnitAIType::UNITAI_RESERVE),
        ("UNIT_DISCIPLE_THE_ASHEN_VEIL", "UNIT_MAGE", UnitAIType::UNITAI_MAGE),
    ] {
        let (from, to) = (w.ty(from), w.ty(to));
        let old = w.g.player_init_unit(P0, from, 10, 6, missionary, None);
        assert_eq!(w.g.units[old].ai_type, missionary);
        let ai = w.g.unit_upgraded_ai_type(old, to);
        assert_eq!(ai, Some(want));
        let new = w.g.player_init_unit(P0, to, 10, 6, ai, None);
        let group = w.g.units[old].group;
        w.g.unit_join_group(new, group, true);
        w.g.unit_convert(new, old);
        assert_eq!(w.g.units[new].ai_type, Some(want));
        assert_eq!(w.g.units[new].group, group);
        // One made again as the same type stays a missionary.
        let old = w.g.player_init_unit(P0, from, 10, 6, missionary, None);
        let same = w.g.player_init_unit(P0, from, 10, 6, Some(UnitAIType::UNITAI_RESERVE), None);
        w.g.unit_convert(same, old);
        assert_eq!(w.g.units[same].ai_type, missionary);
    }
}

/// A unit made again (another owner, Resurrection) does not get its type's free pick a second time.
#[test]
fn a_unit_made_again_has_no_second_free_pick() {
    let mut w = world();
    let d = w.g.d;
    let team = w.g.players[P0].team;
    w.g.team_set_has_tech(team, d.t("TECH_CARD_HOMUNCULUS_VATS"), true, Some(P0), false, false);
    let combat = Some(d.t::<PromotionType>("PROMOTION_COMBAT1"));
    // One that has not chosen keeps its pick; one that has, has none.
    for chosen in [false, true] {
        let old = w.unit("UNIT_HOMUNCULUS", 10, 6);
        if chosen {
            w.g.unit_promote(old, Some(d.t("PROMOTION_HOMUNCULUS_CHILL")), None);
        }
        let new = w.unit("UNIT_HOMUNCULUS", 10, 6);
        w.g.unit_convert(new, old);
        let n = &w.g.units[new];
        assert_eq!((n.free_promotion_pick, n.promotion_ready), if chosen { (0, false) } else { (1, true) });
        assert!(!w.g.unit_can_promote(new, combat, None));
    }
    // An Adept with its sphere, killed and resurrected.
    grant_mana(&mut w, "FIRE", 1);
    grant_mana(&mut w, "AIR", 1);
    let adept = w.unit("UNIT_ADEPT", 10, 6);
    pick(&mut w.g, adept, d.t("PROMOTION_PRIMARY_FIRE"));
    assert_eq!(w.g.units[adept].free_promotion_pick, 0);
    let ty = w.g.units[adept].unit_type;
    w.g.unit_set_damage(adept, d.defines.max_hit_points, Some(PlayerId(1)));
    if w.g.units.contains(adept) {
        w.g.unit_do_delayed_death(adept);
    }
    let caster = w.unit("UNIT_MAGE", 10, 6);
    assert!(w.g.resurrect_fallen(caster, adept.0 as i32));
    let back = w.g.players[P0].units.iter().copied().find(|&u| w.g.units[u].unit_type == ty).expect("it is back");
    assert!(w.g.unit_career(back).primary.is_some());
    assert_eq!(w.g.units[back].free_promotion_pick, 0);
    assert!(w.g.unit_training_options(back).is_empty(), "its second sphere waits for level 3");
}

/// A Wonder's promotion needs both training choices, which a caster without a career never makes.
#[test]
fn a_caster_without_a_career_takes_no_wonder_promotion() {
    let mut w = world();
    let d = w.g.d;
    let team = w.g.players[P0].team;
    for tech in ["TECH_CARD_HOMUNCULUS_VATS", "TECH_CARD_EVOKER", "TECH_CARD_ABJURER"] {
        w.g.team_set_has_tech(team, d.t(tech), true, Some(P0), false, false);
    }
    let homunculus = w.unit("UNIT_HOMUNCULUS", 10, 6);
    w.g.unit_promote(homunculus, Some(d.t("PROMOTION_HOMUNCULUS_CHILL")), None);
    let illusionist = w.unit("UNIT_HOST_ILLUSIONIST", 10, 6);
    for u in [homunculus, illusionist] {
        assert!(!w.g.unit_uses_training(u));
        w.g.unit_set_level(u, 4);
        w.g.unit_set_promotion_ready(u, true);
        for name in ["PROMOTION_EVOKER", "PROMOTION_ABJURER"] {
            assert!(!w.g.unit_can_promote(u, Some(d.t(name)), None), "{name}");
        }
        assert!(w.g.unit_can_promote(u, Some(d.t("PROMOTION_COMBAT1")), None), "the old menu stays");
    }
}

/// The Airship, a land unit of the ships' class, levels through the ships' menu: no career lists it.
#[test]
fn an_airship_picks_from_the_ships_menu() {
    let mut w = world();
    let d = w.g.d;
    let airship = w.unit("UNIT_AIRSHIP", 10, 6);
    assert!(!w.g.unit_uses_training(airship));
    let xp = w.g.unit_experience_needed(airship);
    w.g.unit_set_experience(airship, xp, -1);
    w.g.unit_test_promotion_ready(airship);
    assert!(w.g.units[airship].promotion_ready);
    let combat = d.t::<PromotionType>("PROMOTION_COMBAT1");
    let level = w.g.units[airship].level;
    w.g.unit_promote(airship, Some(combat), None);
    assert!(w.g.units[airship].has_promotion[combat]);
    assert_eq!(w.g.units[airship].level, level + 1);
}
