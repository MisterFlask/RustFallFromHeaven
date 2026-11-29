//! Spellcasting (`magic.rs`): constructed, deterministic scenarios on a small hand-made map --
//! an archmage next to an enemy city casts Snowfall before our stack attacks it (a Fire or Air
//! mage keeps its Fireball or Maelstrom, battle spells, for the battle), an adept that knows
//! Enchanted Blade and Haste blesses its stack rather than hasting it at the end of a quiet turn,
//! a fresh summon attacks only a fight it has a chance in unless it is about to expire and covers
//! no one, Donal recruits once in a big city, a sphere's technology is valued by our deposits and
//! Govannon teaches his spheres; a Fireball missile does nothing to a Fire Elemental, and the
//! barrage softens the stack at our gates before our units move, the force estimate counts a
//! Mage's damage spells, and a besieged city gets its Wall of Stone.
//! They fix no unit's stats, only what the spells are for.

use std::sync::Arc;

use ffh_ai::magic;
use ffh_ai::view::View;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// One block of grassland (x 2..=17, y 3..=8) in an ocean, revealed to both players: a fresh
/// two-player AI game whose starting units are gone.
fn one_landmass_game(seed: u32) -> Game {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", seed));
    g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    g.map_script = Arc::new(FractalMapScript::default());
    let ai = ffh_ai::ai_controller();
    for p in g.player_ids() {
        g.controllers[p] = ai.clone();
    }
    g.autorun = true;
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (w, h) = (20, 12);
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: w, grid_h: h, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    let coast = d.t::<TerrainType>("TERRAIN_COAST");
    for p in g.map.plot_ids() {
        let (x, y) = g.map.xy(p);
        let land = (3..=8).contains(&y) && (2..=17).contains(&x);
        g.plot_set_plot_type(p, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(p, if land { grass } else { coast }, false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    for t in g.team_ids() {
        for p in g.map.plot_ids() {
            g.plot_set_revealed(p, t, true, false, None, false);
        }
    }
    g.update_plot_groups();
    g
}

fn give(g: &mut Game, u: UnitId, names: &[&str]) {
    for name in names {
        let pr = g.d.t::<PromotionType>(name);
        g.unit_set_has_promotion(u, pr, true);
    }
}

#[test]
fn a_mage_softens_the_city_before_the_strike() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(11);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        // FFH_AI_MAGIC_OFF names our civilization: nothing to test.
        return;
    }
    g.player_found(us, 4, 5);
    g.player_found(them, 12, 5);
    let target = g.players[them].capital_city.expect("the enemy founded a city");
    let tp = g.city_plot(target);
    for _ in 0..2 {
        g.player_init_unit(them, d.t::<UnitType>("UNIT_ARCHER"), 12, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
    }
    // Our stack next to the city: an archmage of the Ice sphere and two axemen about to attack.
    let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHMAGE"), 11, 5, Some(UnitAIType::UNITAI_MAGE), None);
    give(&mut g, mage, &["PROMOTION_ICE1", "PROMOTION_ICE2", "PROMOTION_ICE3"]);
    let axes: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), 11, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    assert!(g.at_war(ut, tt));
    let snowfall = d.t::<SpellType>("SPELL_SNOWFALL");
    assert!(g.unit_can_cast(mage, snowfall, false), "the archmage can cast Snowfall next to the city");
    assert!(magic::attack_value(&g, mage, snowfall, tp, &axes) > 0, "a Snowfall on the defenders is worth casting");
    let hp_before: i32 = g.map.plots[tp].units.iter().map(|&t| g.unit_curr_hit_points(t)).sum();
    let defenders_before = g.map.plots[tp].units.len();
    let v = View::new(&g, us);
    magic::before_attack(&mut g, &v, tp, &axes);
    assert!(g.units[mage].has_casted, "the mage cast before the strike");
    let hp_after: i32 = g.map.plots[tp].units.iter().map(|&t| g.unit_curr_hit_points(t)).sum();
    assert!(
        hp_after < hp_before || g.map.plots[tp].units.len() < defenders_before,
        "the Snowfall hurt the defenders ({hp_before} -> {hp_after} hit points)"
    );
}

/// Fire II's Fireball and Air II's Maelstrom are battle spells (docs/ENGAGEMENTS.md): a mage casts
/// them in its battles, never on the map, and still marches with the army.
#[test]
fn a_fire_mage_keeps_its_fireball_for_the_battle() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(11);
    let us = PlayerId(0);
    g.player_found(us, 4, 5);
    let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_MAGE"), 5, 5, Some(UnitAIType::UNITAI_MAGE), None);
    give(&mut g, mage, &["PROMOTION_FIRE1", "PROMOTION_FIRE2"]);
    let fireball = d.t::<SpellType>("SPELL_FIREBALL");
    assert!(!g.unit_can_cast(mage, fireball, true), "Fireball is not cast on the map");
    assert_eq!(g.unit_engage_spell(mage), Some(fireball), "its spell in a battle");
    assert!(magic::combat_caster(&g, mage) && magic::damage_caster(&g, mage));
    // Air II's Maelstrom likewise.
    give(&mut g, mage, &["PROMOTION_AIR1", "PROMOTION_AIR2"]);
    let maelstrom = d.t::<SpellType>("SPELL_MAELSTROM");
    assert!(!g.unit_can_cast(mage, maelstrom, true), "Maelstrom is not cast on the map");
    assert_eq!(g.unit_engage_spell(mage), Some(maelstrom), "its spell in a battle: the stronger one");
}

#[test]
fn an_adept_blesses_its_stack_rather_than_hasting_it() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(12);
    let us = PlayerId(0);
    if !magic::enabled(&g, us) {
        return;
    }
    g.player_found(us, 4, 5);
    // An adept that knows Enchanted Blade and Haste, with three axemen, in our city; no enemy
    // anywhere near.
    let adept = g.player_init_unit(us, d.t::<UnitType>("UNIT_ADEPT"), 4, 5, Some(UnitAIType::UNITAI_MAGE), None);
    give(&mut g, adept, &["PROMOTION_ENCHANTMENT1", "PROMOTION_BODY1"]);
    let axes: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), 4, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
    let blade = d.t::<SpellType>("SPELL_ENCHANTED_BLADE");
    let haste = d.t::<SpellType>("SPELL_HASTE");
    assert!(g.unit_can_cast(adept, blade, false) && g.unit_can_cast(adept, haste, false));
    let v = View::new(&g, us);
    let (spell, _) = magic::choose_turn_spell(&g, &v, adept).expect("the adept casts something");
    assert_eq!(d.spells[spell].base.type_, "SPELL_ENCHANTED_BLADE", "a lasting blessing for the stack, not a move it will not use");
    magic::cast(&mut g, adept, spell, "test", 0);
    let eb = d.t::<PromotionType>("PROMOTION_ENCHANTED_BLADE");
    assert!(axes.iter().all(|&a| g.units[a].has_promotion[eb]), "every axeman on the plot is blessed");
    // Next quiet turn: nothing worth casting by what it does (Haste is gone before our units
    // would use it; `casting::end_turn` then leaves the cast to FfH's own choice).
    g.units[adept].has_casted = false;
    let v = View::new(&g, us);
    let next = magic::choose_turn_spell(&g, &v, adept);
    assert!(next.map_or(true, |(s, _)| s != haste), "Haste is worth nothing at the end of a quiet turn");
}

#[test]
fn a_summon_attacks_only_at_fair_odds() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(13);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        return;
    }
    g.player_found(us, 3, 5);
    g.player_found(them, 16, 5);
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    // Two enemies in the open, well apart: a Champion and a Warrior.
    let champion = g.player_init_unit(them, d.t::<UnitType>("UNIT_CHAMPION"), 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    let warrior = g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 12, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    // Fresh summons of ours in suicide mode, as the end of the turn makes them: a Puppet next to
    // the Champion (Loki's puppets threw themselves at a Spectre every turn and left him to it),
    // an Earth Elemental next to the Warrior.
    let newest = g.players[us].units.iter().copied().max();
    let summon = |g: &mut Game, name: &str, x: i32| {
        let n = g.player_init_unit(us, d.t::<UnitType>(name), x, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.units[n].ai_suicide_summon = true;
        n
    };
    let puppet = summon(&mut g, "UNIT_PUPPET", 7);
    summon(&mut g, "UNIT_EARTH_ELEMENTAL", 11);
    let v = View::new(&g, us);
    ffh_ai::casting::summons_attack(&mut g, &v, newest);
    assert!(g.units.contains(puppet) && !g.units[puppet].made_attack, "the Puppet stays out of a fight it cannot win");
    assert_eq!(g.units[champion].damage, 0);
    assert!(!g.units.contains(warrior) || g.units[warrior].damage > 0, "the Earth Elemental attacks the Warrior");
}

#[test]
fn a_summon_with_two_moves_reaches_an_enemy_two_plots_away() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(14);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        return;
    }
    g.player_found(us, 3, 5);
    g.player_found(them, 16, 5);
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    let warrior = g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    g.units[warrior].damage = 60;
    // A fresh Spectre (two moves) two plots away, nothing next to it.
    let newest = g.players[us].units.iter().copied().max();
    let spectre = g.player_init_unit(us, d.t::<UnitType>("UNIT_SPECTRE"), 7, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    g.units[spectre].ai_suicide_summon = true;
    let v = View::new(&g, us);
    let at = g.unit_plot(warrior);
    ffh_ai::casting::summons_attack(&mut g, &v, newest);
    // A battle at the Warrior's plot, whatever its outcome (the dice change with the data).
    assert!(g.battle_reports.iter().any(|r| r.plot == at), "the Spectre walked up to the Warrior and attacked");

    // The barbarians' summons attack only next to them (with this reach they took more cities).
    let barbarian = g.barbarian_player();
    assert!(g.at_war(g.players[barbarian].team, ut));
    let axeman = g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), 14, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    g.units[axeman].damage = 60;
    let newest = g.players[barbarian].units.iter().copied().max();
    let barbarian_spectre = g.player_init_unit(barbarian, d.t::<UnitType>("UNIT_SPECTRE"), 14, 7, Some(UnitAIType::UNITAI_ATTACK), None);
    g.units[barbarian_spectre].ai_suicide_summon = true;
    // (Its orders run in the barbarians' turn.)
    g.players[us].turn_active = false;
    g.players[barbarian].turn_active = true;
    let v = View::new(&g, barbarian);
    ffh_ai::casting::summons_attack(&mut g, &v, newest);
    assert!(g.units.contains(axeman) && g.units[axeman].damage == 60, "the barbarian Spectre stays out of reach");
}

#[test]
fn donal_recruits_once_in_a_big_city() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(14);
    let us = PlayerId(0);
    if !magic::enabled(&g, us) {
        return;
    }
    g.player_found(us, 4, 5);
    g.player_found(us, 10, 5);
    let (big, small) = (g.players[us].cities[0], g.players[us].cities[1]);
    g.city_set_population(big, 9);
    g.city_set_population(small, 2);
    let recruit = d.t::<SpellType>("SPELL_RECRUIT");
    let donal = |g: &mut Game, x: i32| g.player_init_unit(us, d.t::<UnitType>("UNIT_DONAL"), x, 5, Some(UnitAIType::UNITAI_HERO), None);
    // In the small city: a single recruit, while the big city gives four.
    let elsewhere = donal(&mut g, 10);
    assert!(g.unit_can_cast(elsewhere, recruit, false), "Donal recruits in any city of ours");
    let v = View::new(&g, us);
    assert!(magic::turn_value(&g, &v, elsewhere, recruit).unwrap_or(0) <= 0, "not for one recruit");
    // In the big city: population 9 / 3 + 1 = 4 units, once.
    let home = donal(&mut g, 4);
    let v = View::new(&g, us);
    let (spell, value) = magic::choose_turn_spell(&g, &v, home).expect("Donal casts something");
    assert_eq!(spell, recruit, "the recruits beat Donal's other spells (value {value})");
    let before = g.players[us].units.len();
    magic::cast(&mut g, home, spell, "test", value);
    assert_eq!(g.players[us].units.len(), before + 4, "four recruits");
    g.units[home].has_casted = false;
    assert!(!g.unit_can_cast(home, recruit, false), "the Recruiter promotion is spent");
}

/// A temporary summon on its last turn throws itself at a fight it cannot win,
/// unless it is its stack's cover: an enemy can strike the plot next turn and the units it stands
/// with defend worse than it does.
#[test]
fn a_summon_on_its_last_turn_spends_itself_unless_it_is_cover() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(16);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        // FFH_AI_MAGIC_OFF names our civilization: nothing to test.
        return;
    }
    g.player_found(us, 3, 5);
    g.player_found(them, 16, 5);
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    let champion = g.player_init_unit(them, d.t::<UnitType>("UNIT_CHAMPION"), 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    let summon = |g: &mut Game, x: i32| {
        let n = g.player_init_unit(us, d.t::<UnitType>("UNIT_PUPPET"), x, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.units[n].ai_suicide_summon = true;
        g.units[n].duration = 1;
        n
    };
    // Next to the Champion with a Settler to shield: it stays and defends.
    let newest = g.players[us].units.iter().copied().max();
    let guard = summon(&mut g, 7);
    g.player_init_unit(us, d.t::<UnitType>("UNIT_SETTLER"), 7, 5, Some(UnitAIType::UNITAI_SETTLE), None);
    let v = View::new(&g, us);
    ffh_ai::casting::summons_attack(&mut g, &v, newest);
    assert!(g.units.contains(guard) && !g.units[guard].made_attack, "the Puppet covers the Settler");
    // Alone on the other side of the Champion: it attacks whatever the odds.
    let newest = g.players[us].units.iter().copied().max();
    let alone = summon(&mut g, 9);
    let v = View::new(&g, us);
    ffh_ai::casting::summons_attack(&mut g, &v, newest);
    let fought = !g.units.contains(alone) || g.units[alone].made_attack || g.units[alone].damage > 0 || g.units[champion].damage > 0;
    assert!(fought, "the Puppet spends itself on the Champion");
}

/// A sphere's technology is worth what our deposits of its spheres would give once they count: an
/// owned deposit (outside every city's radius too) makes it worth something, until its mana
/// counts (the technology known, or a node on it); a technology of spheres we own none of is worth
/// nothing for mana.
#[test]
fn sphere_technology_is_valued_for_the_deposits_we_own() {
    let mut g = one_landmass_game(17);
    let d = g.d;
    let us = PlayerId(0);
    g.player_found(us, 5, 5);
    let team = g.players[us].team;
    let q = g.map.plot_xy(6, 6).unwrap();
    let elementalism = d.t::<TechType>("TECH_ELEMENTALISM");
    let divination = d.t::<TechType>("TECH_DIVINATION");
    let earth = d.t::<BonusType>("BONUS_MANA_EARTH");
    let life = d.t::<BonusType>("BONUS_MANA_LIFE");
    assert_eq!(d.bonuses[earth].tech_free, Some(elementalism));
    assert_eq!(d.bonuses[life].tech_free, Some(divination));
    assert_eq!(ffh_ai::mana::tech_value(&g, us, elementalism), 0, "no deposit");
    g.plot_set_bonus_type(q, Some(earth));
    assert_eq!(g.map.plots[q].owner, Some(us));
    assert!(g.plot_land_mana(q).is_none(), "it waits for Elementalism");
    assert_eq!(ffh_ai::mana::waiting_deposits(&g, us), vec![(q, earth)]);
    let one = ffh_ai::mana::tech_value(&g, us, elementalism);
    assert!(one > 0);
    assert_eq!(ffh_ai::mana::tech_value(&g, us, divination), 0, "none of its spheres");
    // A second Earth deposit, on a plot of ours outside the city's radius: worth no less.
    let far = g.map.plot_xy(9, 5).unwrap();
    g.plot_set_owner(far, Some(us), true, true);
    g.plot_set_bonus_type(far, Some(earth));
    assert_eq!(g.map.plots[far].owner, Some(us));
    assert!(ffh_ai::mana::tech_value(&g, us, elementalism) >= one);
    g.plot_set_bonus_type(far, None);
    // The mana counts: the technology is worth nothing more for it.
    let node = ffh_core::mana::mana_nodes(d).into_iter().find(|&(b, _)| b == earth).unwrap().1;
    g.plot_set_improvement_type(q, Some(node));
    assert_eq!(g.plot_land_mana(q), Some(earth), "a node counts without the technology");
    assert_eq!(ffh_ai::mana::tech_value(&g, us, elementalism), 0);
    g.plot_set_improvement_type(q, None);
    assert!(ffh_ai::mana::tech_value(&g, us, elementalism) > 0);
    g.team_set_has_tech(team, d.t::<TechType>("TECH_KNOWLEDGE_OF_THE_ETHER"), true, Some(us), false, false);
    g.team_set_has_tech(team, elementalism, true, Some(us), false, false);
    assert_eq!(g.plot_land_mana(q), Some(earth));
    assert!(g.player_has_bonus(us, earth));
    assert!(ffh_ai::mana::waiting_deposits(&g, us).is_empty());
    // The Life deposit waits for Divination, and only it.
    g.plot_set_bonus_type(q, Some(life));
    assert_eq!(ffh_ai::mana::tech_value(&g, us, elementalism), 0);
    assert!(ffh_ai::mana::tech_value(&g, us, divination) > 0);
}

/// Govannon teaches his first-level spheres to the units he stands with.
#[test]
fn govannon_teaches_his_spheres_to_the_garrison() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(19);
    let us = PlayerId(0);
    g.player_found(us, 5, 5);
    let warriors: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None)).collect();
    let gov = g.player_init_unit(us, d.t::<UnitType>("UNIT_GOVANNON"), 5, 5, Some(UnitAIType::UNITAI_HERO), None);
    give(&mut g, gov, &["PROMOTION_ENCHANTMENT1"]);
    let here = g.unit_plot(gov);
    assert!(magic::teach_value(&g, gov, here) >= 3 * 40, "Enchanted Blade for three warriors");
    let grp = g.units[gov].group.unwrap();
    let mut v = View::new(&g, us);
    assert!(ffh_ai::casters::govannon(&mut g, &mut v, grp, gov));
    let ench = d.t::<PromotionType>("PROMOTION_ENCHANTMENT1");
    assert!(warriors.iter().all(|&w| g.units[w].has_promotion[ench]), "every warrior learned Enchantment I");
    assert_eq!(magic::teach_value(&g, gov, here), 0, "nothing left to teach here");
}

#[test]
fn an_apprentice_stays_home_and_casters_step_only_beside_our_units() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(17);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        // FFH_AI_MAGIC_OFF names our civilization: nothing to test.
        return;
    }
    g.player_found(us, 4, 5);
    g.player_found(them, 16, 5);
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    // An Adept is an apprentice until it is a Mage, also at the Mage's level (it still casts an
    // Adept's spells); a Mage is not.
    let adept = g.player_init_unit(us, d.t::<UnitType>("UNIT_ADEPT"), 4, 5, Some(UnitAIType::UNITAI_MAGE), None);
    let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_MAGE"), 4, 5, Some(UnitAIType::UNITAI_MAGE), None);
    assert!(magic::apprentice(&g, adept));
    assert!(!magic::apprentice(&g, mage));
    g.units[adept].level = d.units[d.t::<UnitType>("UNIT_MAGE")].min_level;
    assert!(magic::apprentice(&g, adept), "an Adept at the Mage's level waits for the upgrade at home");
    // An enemy Champion two plots east of our city, seen by a Scout of ours beside it (too weak
    // to escort a Mage): the plots around the city are in danger. The Mage heading east stays in
    // the city until a soldier of ours stands on the way.
    g.player_init_unit(us, d.t::<UnitType>("UNIT_SCOUT"), 5, 4, Some(UnitAIType::UNITAI_EXPLORE), None);
    g.player_init_unit(them, d.t::<UnitType>("UNIT_CHAMPION"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    let east = g.map.plot_xy(12, 5).unwrap();
    let next = g.map.plot_xy(5, 5).unwrap();
    let here = g.unit_plot(mage);
    let mut v = View::new(&g, us);
    assert!(v.danger_at(next) > 0, "the Champion threatens the plot east of the city");
    assert!(!magic::sheltered(&g, &v, mage, next));
    assert_eq!(magic::safe_step(&g, &mut v, mage, east), Some(here), "the Mage waits in the city");
    g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    let mut v = View::new(&g, us);
    assert!(magic::sheltered(&g, &v, mage, next));
    assert_eq!(magic::safe_step(&g, &mut v, mage, east), Some(next), "the Mage steps beside the Axeman");
}

#[test]
fn a_fireball_does_nothing_to_a_fire_elemental() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(17);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        // FFH_AI_MAGIC_OFF names our civilization: nothing to test.
        return;
    }
    g.player_found(us, 3, 5);
    g.player_found(them, 16, 5);
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    // A Fire Elemental in the open: immune to fire, and a Fireball missile (Wonder summons one;
    // Fire II's Fireball is a battle spell) is all fire.
    let elemental = g.player_init_unit(them, d.t::<UnitType>("UNIT_FIRE_ELEMENTAL"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    let ep = g.unit_plot(elemental);
    assert_eq!(magic::summon_fight(&g, us, d.t::<UnitType>("UNIT_FIREBALL"), ep), None, "a Fireball cannot fight a Fire Elemental");
    // A Warrior instead: the Fireball takes hit points from it.
    g.unit_kill(elemental, false, None);
    let warrior = g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    let wp = g.unit_plot(warrior);
    assert!(magic::summon_fight(&g, us, d.t::<UnitType>("UNIT_FIREBALL"), wp).is_some_and(|(_, hp)| hp > 0));
}

#[test]
fn the_barrage_softens_the_stack_at_our_gates_before_our_units_move() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(19);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        // FFH_AI_MAGIC_OFF names our civilization: nothing to test.
        return;
    }
    g.player_found(us, 4, 5);
    g.player_found(them, 16, 5);
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    // Our city archmage of the Ice sphere, and three enemy Warriors at the gates.
    let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHMAGE"), 4, 5, Some(UnitAIType::UNITAI_MAGE), None);
    give(&mut g, mage, &["PROMOTION_ICE1", "PROMOTION_ICE2", "PROMOTION_ICE3"]);
    g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
    let warriors: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
    let hp = |g: &Game| warriors.iter().filter(|&&w| g.units.contains(w)).map(|&w| g.unit_curr_hit_points(w)).sum::<i32>();
    let before = hp(&g);
    let v = View::new(&g, us);
    if magic::choose_turn_spell(&g, &v, mage).map_or(true, |(s, _)| d.spells[s].base.type_ != "SPELL_SNOWFALL") {
        // A civilization whose mage prefers a spell of its own (the Balseraphs' puppets): it
        // keeps it for the end of the turn.
        return;
    }
    ffh_ai::casting::barrage(&mut g, &v);
    assert!(g.units[mage].has_casted, "the mage casts at the start of the turn");
    assert!(hp(&g) < before, "the Snowfall hurt the Warriors before our units move ({before} -> {})", hp(&g));
}

#[test]
fn the_force_estimate_counts_the_mages_damage_spells() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(20);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        return;
    }
    g.player_found(us, 4, 5);
    g.player_found(them, 12, 5);
    let target = g.players[them].capital_city.expect("the enemy founded a city");
    let tp = g.city_plot(target);
    let defs: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 12, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None)).collect();
    let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_MAGE"), 11, 5, Some(UnitAIType::UNITAI_WARWIZARD), None);
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    // Without a damage sphere the mage softens nothing, nor with Fire II or Air II (Fireball and
    // Maelstrom are battle spells); with Ice III its Snowfall takes hit points.
    assert_eq!(magic::planned_soften(&g, tp, &defs, &[mage]).iter().sum::<i32>(), 0);
    give(&mut g, mage, &["PROMOTION_FIRE1", "PROMOTION_FIRE2", "PROMOTION_AIR1", "PROMOTION_AIR2"]);
    assert_eq!(magic::planned_soften(&g, tp, &defs, &[mage]).iter().sum::<i32>(), 0);
    give(&mut g, mage, &["PROMOTION_ICE1", "PROMOTION_ICE2", "PROMOTION_ICE3"]);
    let soften = magic::planned_soften(&g, tp, &defs, &[mage, mage]);
    assert_eq!(soften.len(), defs.len());
    assert!(soften.iter().sum::<i32>() > 0, "the Snowfall's damage counts: {soften:?}");
    // A caster counts once, however often it is listed.
    assert_eq!(soften, magic::planned_soften(&g, tp, &defs, &[mage]));
}

#[test]
fn a_besieged_city_gets_its_wall_of_stone() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(21);
    let (us, them) = (PlayerId(0), PlayerId(1));
    if !magic::enabled(&g, us) {
        // FFH_AI_MAGIC_OFF names our civilization: nothing to test.
        return;
    }
    g.player_found(us, 4, 5);
    g.player_found(them, 16, 5);
    let wall = d.t::<SpellType>("SPELL_WALL_OF_STONE");
    let adept = g.player_init_unit(us, d.t::<UnitType>("UNIT_ADEPT"), 4, 5, Some(UnitAIType::UNITAI_MAGE), None);
    give(&mut g, adept, &["PROMOTION_EARTH1"]);
    g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHER"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
    assert!(g.unit_can_cast(adept, wall, false));
    let quiet = magic::turn_value(&g, &View::new(&g, us), adept, wall).expect("Wall of Stone is understood");
    // An enemy stack at the gates.
    let (ut, tt) = (g.players[us].team, g.players[them].team);
    g.team_declare_war(ut, tt, true, None);
    for _ in 0..3 {
        g.player_init_unit(them, d.t::<UnitType>("UNIT_AXEMAN"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
    }
    let besieged = magic::turn_value(&g, &View::new(&g, us), adept, wall).expect("Wall of Stone is understood");
    assert!(besieged > quiet && besieged >= 15, "the wall is worth more under threat ({quiet} -> {besieged})");
}

#[test]
fn a_mage_hastes_its_marching_stack_unless_a_catapult_holds_it_back() {
    let d = ffh_data::global();
    let mut g = one_landmass_game(22);
    let us = PlayerId(0);
    if !magic::enabled(&g, us) {
        // FFH_AI_MAGIC_OFF names our civilization: nothing to test.
        return;
    }
    g.player_found(us, 3, 5);
    let stack = |g: &mut Game, x: i32, siege: bool| {
        let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_MAGE"), x, 5, Some(UnitAIType::UNITAI_WARWIZARD), None);
        give(g, mage, &["PROMOTION_BODY1"]);
        let grp = g.units[mage].group.expect("a group");
        let mut units = vec![mage];
        for _ in 0..3 {
            units.push(g.player_init_unit(us, d.t::<UnitType>("UNIT_AXEMAN"), x, 5, Some(UnitAIType::UNITAI_ATTACK), None));
        }
        if siege {
            units.push(g.player_init_unit(us, d.t::<UnitType>("UNIT_CATAPULT"), x, 5, Some(UnitAIType::UNITAI_ATTACK_CITY), None));
        }
        for &o in &units[1..] {
            g.unit_join_group(o, Some(grp), false);
        }
        (grp, units)
    };
    let (grp, units) = stack(&mut g, 8, false);
    let pace = |g: &Game, units: &[UnitId]| units.iter().map(|&o| g.unit_moves_left(o)).min().unwrap();
    let before = pace(&g, &units);
    let v = View::new(&g, us);
    assert!(magic::haste_march(&mut g, &v, grp), "the mage hastes its stack");
    assert!(pace(&g, &units) > before, "the stack moves farther this turn");
    let (grp2, units2) = stack(&mut g, 12, true);
    let before2 = pace(&g, &units2);
    let v = View::new(&g, us);
    assert!(!magic::haste_march(&mut g, &v, grp2), "a catapult, which Haste does not reach, holds the stack back");
    assert_eq!(pace(&g, &units2), before2);
}
