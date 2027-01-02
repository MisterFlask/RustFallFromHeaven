//! Heroes return after they die, Wounded; Resurrection brings back another dead unit (this game's
//! rules, not FFH2's: `unit/fallen.rs`, docs/PORTING.md, "Changes from FFH2").

mod military;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::structs::SpellTarget;
use ffh_core::unit::fallen::{HERO_RECOVERY_TURNS, HERO_RETURN_DAMAGE, RESURRECTION_TURNS};
use ffh_data::*;

/// A small map after `game_init`, the starting units gone, player 0 (the Bannor) with one city
/// (its capital) and every tech.
fn game() -> (Game, PlayerId, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 7);
    setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    setup.players[1].civ = Some(d.t::<CivilizationType>("CIVILIZATION_ELOHIM"));
    setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_SABATHIEL"));
    setup.players[1].leader = Some(d.t::<LeaderHeadType>("LEADER_EINION"));
    let mut g = Game::new(d, setup);
    g.game_init();
    let p0 = PlayerId(0);
    for u in g.players[p0].units.clone() {
        g.unit_kill(u, false, None);
    }
    let q = g.map.plot_ids().find(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].owner.is_none()).expect("land");
    let (x, y) = g.map.xy(q);
    let c = g.player_init_city(p0, x, y, true, true);
    let team = g.players[p0].team;
    for t in d.techs.keys() {
        g.team_set_has_tech(team, t, true, Some(p0), false, false);
    }
    (g, p0, c)
}

fn add(g: &mut Game, p: PlayerId, c: CityId, unit: &str) -> UnitId {
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let t = g.d.t::<UnitType>(unit);
    g.player_init_unit(p, t, x, y, None, None)
}

/// Kills `u` by harm: its HP to 0, then its delayed death.
fn kill_by_harm(g: &mut Game, u: UnitId) {
    g.unit_set_damage(u, g.d.defines.max_hit_points, Some(PlayerId(1)));
    if g.units.contains(u) {
        g.unit_do_delayed_death(u);
    }
    assert!(!g.units.contains(u));
}

fn heroes_of(g: &Game, p: PlayerId, t: UnitType) -> Vec<UnitId> {
    g.players[p].units.iter().copied().filter(|&u| g.units[u].unit_type == t).collect()
}

#[test]
fn a_dead_hero_returns_to_the_capital_wounded_with_its_promotions() {
    let (mut g, p, c) = game();
    let d = g.d;
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    let t = g.units[donal].unit_type;
    let combat1 = d.t::<PromotionType>("PROMOTION_COMBAT1");
    g.unit_set_has_promotion(donal, combat1, true);
    g.unit_set_experience(donal, 30, -1);
    g.unit_set_level(donal, 4);
    let attack_pct = g.units[donal].stat_pct[StatType::Attack.idx()];
    let start = g.game_turn();

    kill_by_harm(&mut g, donal);
    assert_eq!(g.players[p].recovering.len(), 1);
    assert!(g.players[p].fallen.is_empty(), "a hero is not Resurrection's");
    let back = g.players[p].recovering[0].returns;
    assert_eq!(back, start + ffh_core::crusade::speed_turns(&g, HERO_RECOVERY_TURNS));
    assert!(g.hero_class_alive(d.units[t].unit_class_type.unwrap()), "recovering counts as alive");

    // Not before its turn.
    g.set_game_turn(back - 1);
    g.player_do_fallen(p);
    assert!(heroes_of(&g, p, t).is_empty());
    g.set_game_turn(back);
    g.player_do_fallen(p);
    let back_units = heroes_of(&g, p, t);
    assert_eq!(back_units.len(), 1);
    let u = back_units[0];
    assert!(g.players[p].recovering.is_empty());
    assert_eq!((g.units[u].x, g.units[u].y), (g.cities[c].x, g.cities[c].y), "in the capital");
    assert!(g.units[u].has_promotion[combat1]);
    assert_eq!(g.units[u].level, 4);
    assert_eq!(g.units[u].experience, 30);
    assert_eq!(g.units[u].damage, HERO_RETURN_DAMAGE);
    assert_eq!(g.units[u].wounds, 1);
    let wounded = d.t::<PromotionType>("PROMOTION_WOUNDED");
    assert!(g.units[u].has_promotion[wounded]);
    let wound = d.promotions[wounded].stat_changes[StatType::Attack.idx()].percent;
    assert!(wound < 0);
    assert_eq!(g.units[u].stat_pct[StatType::Attack.idx()], attack_pct + wound);

    // A second death: two Wounds, each counted.
    kill_by_harm(&mut g, u);
    let back = g.players[p].recovering[0].returns;
    g.set_game_turn(back);
    g.player_do_fallen(p);
    let u = heroes_of(&g, p, t)[0];
    assert_eq!(g.units[u].wounds, 2);
    assert_eq!(g.units[u].stat_pct[StatType::Attack.idx()], attack_pct + 2 * wound);

    // Losing the promotion heals them all.
    g.unit_set_has_promotion(u, wounded, false);
    assert_eq!(g.units[u].wounds, 0);
    assert_eq!(g.units[u].stat_pct[StatType::Attack.idx()], attack_pct);
}

#[test]
fn a_hero_removed_another_way_is_not_remembered() {
    let (mut g, p, c) = game();
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    g.unit_kill(donal, false, None);
    assert!(g.players[p].recovering.is_empty());
    assert!(g.players[p].fallen.is_empty());
}

#[test]
fn a_hero_gains_no_experience_by_waiting() {
    let (mut g, p, c) = game();
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    let xp = g.units[donal].experience;
    for _ in 0..5 {
        g.unit_do_turn(donal);
    }
    assert_eq!(g.units[donal].experience, xp);
}

#[test]
fn resurrection_brings_back_a_chosen_dead_unit_within_its_reach() {
    let (mut g, p, c) = game();
    let d = g.d;
    let champion = add(&mut g, p, c, "UNIT_CHAMPION");
    let combat1 = d.t::<PromotionType>("PROMOTION_COMBAT1");
    g.unit_set_has_promotion(champion, combat1, true);
    g.unit_set_experience(champion, 12, -1);
    g.unit_set_level(champion, 3);
    let t = g.units[champion].unit_type;
    let start = g.game_turn();
    let name = g.units[champion].name.clone();
    let sex = g.units[champion].sex;
    assert!(!name.is_empty());
    kill_by_harm(&mut g, champion);
    g = Game::load(d, &g.save()).unwrap();
    assert_eq!(g.players[p].fallen.len(), 1);

    // A Life III caster offers it as Resurrection's choice.
    let caster = add(&mut g, p, c, "UNIT_ADEPT");
    g.unit_set_has_promotion(caster, d.t::<PromotionType>("PROMOTION_LIFE3"), true);
    let spell = d.t::<SpellType>("SPELL_RESSURECTION");
    let targets = g.unit_spell_targets(caster, spell);
    assert_eq!(targets, vec![SpellTarget::Choice(champion.0 as i32)]);
    assert!(g.resurrect_fallen(caster, champion.0 as i32));
    let back: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&u| g.units[u].unit_type == t).collect();
    assert_eq!(back.len(), 1);
    assert_eq!(g.units[back[0]].name, name);
    assert_eq!(g.units[back[0]].sex, sex);
    assert!(g.units[back[0]].has_promotion[combat1]);
    assert_eq!((g.units[back[0]].level, g.units[back[0]].experience), (3, 12));
    assert!(g.players[p].fallen.is_empty());
    assert!(g.unit_spell_targets(caster, spell).is_empty(), "nothing left to bring back");

    // Out of reach after RESURRECTION_TURNS.
    kill_by_harm(&mut g, back[0]);
    let reach = ffh_core::crusade::speed_turns(&g, RESURRECTION_TURNS);
    g.set_game_turn(start + reach);
    g.player_do_fallen(p);
    assert_eq!(g.players[p].fallen.len(), 1);
    g.set_game_turn(start + reach + 1);
    g.player_do_fallen(p);
    assert!(g.players[p].fallen.is_empty());
}

#[test]
fn the_dead_survive_a_save() {
    let (mut g, p, c) = game();
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    kill_by_harm(&mut g, donal);
    let warrior = add(&mut g, p, c, "UNIT_WARRIOR");
    kill_by_harm(&mut g, warrior);
    let bytes = g.save();
    let h = Game::load(g.d, &bytes).expect("load");
    assert_eq!(h.players[p].recovering, g.players[p].recovering);
    assert_eq!(h.players[p].fallen, g.players[p].fallen);
}

/// How many of the item `item` there are: units that hold it, and `EQUIPMENT_*` units on the ground.
fn items(g: &Game, item: &str) -> usize {
    let pr = g.d.t::<PromotionType>(&format!("PROMOTION_{item}"));
    let unit = g.d.t::<UnitType>(&format!("EQUIPMENT_{item}"));
    g.players.iter().flat_map(|pl| pl.units.iter()).filter(|&&u| g.units[u].has_promotion[pr] || g.units[u].unit_type == unit).count()
}

#[test]
fn a_returning_hero_does_not_bring_a_second_item() {
    let (mut g, p, c) = game();
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    let t = g.units[donal].unit_type;
    let bier = g.d.t::<PromotionType>("PROMOTION_EMPTY_BIER");
    assert!(g.units[donal].has_promotion[bier]);
    kill_by_harm(&mut g, donal);
    assert_eq!(items(&g, "EMPTY_BIER"), 1, "it lies where he fell");
    let back = g.players[p].recovering[0].returns;
    g.set_game_turn(back);
    g.player_do_fallen(p);
    let u = heroes_of(&g, p, t)[0];
    assert!(!g.units[u].has_promotion[bier]);
    assert_eq!(items(&g, "EMPTY_BIER"), 1);
}

#[test]
fn a_hero_made_again_for_another_owner_has_only_the_items_it_held() {
    let (mut g, p, c) = game();
    let bier = g.d.t::<PromotionType>("PROMOTION_EMPTY_BIER");
    // It lost its item: none.
    let old = add(&mut g, p, c, "UNIT_DONAL");
    g.unit_set_has_promotion(old, bier, false);
    let new = add(&mut g, p, c, "UNIT_DONAL");
    g.unit_convert(new, old);
    assert!(!g.units[new].has_promotion[bier]);
    // It holds it: it moves over.
    let old = add(&mut g, p, c, "UNIT_DONAL");
    let new = add(&mut g, p, c, "UNIT_DONAL");
    g.unit_convert(new, old);
    assert!(g.units[new].has_promotion[bier]);
    assert!(!g.units[old].has_promotion[bier]);
}

#[test]
fn a_destroyed_civilizations_dead_are_gone() {
    let (mut g, p, c) = game();
    let chalid = add(&mut g, p, c, "UNIT_CHALID");
    let class = g.d.units[g.units[chalid].unit_type].unit_class_type.unwrap();
    kill_by_harm(&mut g, chalid);
    let warrior = add(&mut g, p, c, "UNIT_WARRIOR");
    kill_by_harm(&mut g, warrior);
    assert!(g.hero_class_alive(class), "recovering counts as alive");
    assert_eq!(g.players[p].fallen.len(), 1);
    g.players[p].turn_active = false;
    g.player_set_alive(p, false);
    assert!(g.players[p].recovering.is_empty());
    assert!(g.players[p].fallen.is_empty());
    assert!(!g.hero_class_alive(class));
}

#[test]
fn a_unit_chosen_in_time_returns_though_its_turns_run_out_during_the_spell() {
    let (mut g, p, c) = game();
    let d = g.d;
    let champion = add(&mut g, p, c, "UNIT_CHAMPION");
    let t = g.units[champion].unit_type;
    let start = g.game_turn();
    kill_by_harm(&mut g, champion);
    let reach = ffh_core::crusade::speed_turns(&g, RESURRECTION_TURNS);
    g.set_game_turn(start + reach);
    g.player_do_fallen(p);
    let caster = add(&mut g, p, c, "UNIT_ADEPT");
    g.unit_set_has_promotion(caster, d.t::<PromotionType>("PROMOTION_LIFE3"), true);
    g.unit_cast_at(caster, d.t::<SpellType>("SPELL_RESSURECTION"), SpellTarget::Choice(champion.0 as i32));
    assert!(g.units[caster].delayed_spell.is_some(), "the spell takes its turns");
    g.set_game_turn(start + reach + 1);
    g.player_do_fallen(p);
    assert_eq!(g.players[p].fallen.len(), 1, "it is being resurrected");
    let left = g.unit_get_immobile_timer(caster);
    g.unit_change_immobile_timer(caster, -left);
    assert_eq!(heroes_of(&g, p, t).len(), 1, "it is back");
    assert!(g.players[p].fallen.is_empty());
}

/// The mutations unit `u` holds.
fn mutations(g: &Game, u: UnitId) -> Vec<PromotionType> {
    g.d.promotions.keys().filter(|&p| g.d.promotions[p].mutation && g.units[u].has_promotion[p]).collect()
}

/// A mutated unit made again has the mutations it had, not new ones: a hero that was mutated in its
/// life, a Freak that is born so.
#[test]
fn a_mutated_unit_returns_without_new_mutations() {
    let (mut g, p, c) = game();
    let d = g.d;
    let mutated = d.t::<PromotionType>("PROMOTION_MUTATED");
    let mut donal = add(&mut g, p, c, "UNIT_DONAL");
    let t = g.units[donal].unit_type;
    g.units[donal].has_promotion[mutated] = true;
    let had = mutations(&g, donal);
    for _ in 0..4 {
        kill_by_harm(&mut g, donal);
        let back = g.players[p].recovering[0].returns;
        g.set_game_turn(back);
        g.player_do_fallen(p);
        donal = heroes_of(&g, p, t)[0];
        assert!(g.units[donal].has_promotion[mutated]);
        assert_eq!(mutations(&g, donal), had);
    }
    for _ in 0..4 {
        let freak = add(&mut g, p, c, "UNIT_FREAK");
        let t = g.units[freak].unit_type;
        let had = mutations(&g, freak);
        kill_by_harm(&mut g, freak);
        let caster = add(&mut g, p, c, "UNIT_ADEPT");
        assert!(g.resurrect_fallen(caster, freak.0 as i32));
        let back = heroes_of(&g, p, t)[0];
        assert!(g.units[back].has_promotion[mutated]);
        assert!(mutations(&g, back).iter().all(|m| had.contains(m)), "no new mutation");
        g.unit_kill(back, false, None);
    }
}

/// A Corrupted player's units are mutated as they are made, once: an upgrade, a change of owner or a
/// return from the dead brings no new mutations, and mutates no veteran from before the trait.
#[test]
fn a_corrupted_players_unit_is_mutated_only_as_it_is_made() {
    let (mut g, p, c) = game();
    let d = g.d;
    let mutated = d.t::<PromotionType>("PROMOTION_MUTATED");
    let veteran = add(&mut g, p, c, "UNIT_WARRIOR");
    let mut donal = add(&mut g, p, c, "UNIT_DONAL");
    let hero = g.units[donal].unit_type;
    g.player_set_has_trait(p, d.t::<TraitType>("TRAIT_CORRUPTED"), true);
    assert!(mutations(&g, veteran).is_empty() && !g.units[veteran].has_promotion[mutated]);
    let drawn = (0..20).filter(|_| {
        let made = add(&mut g, p, c, "UNIT_WARRIOR");
        let some = !mutations(&g, made).is_empty();
        g.unit_kill(made, false, None);
        some
    });
    assert!(drawn.count() > 0, "the units made draw mutations");
    for _ in 0..6 {
        for from in [veteran, add(&mut g, p, c, "UNIT_WARRIOR")] {
            let (had, was) = (mutations(&g, from), g.units[from].has_promotion[mutated]);
            assert_eq!(was, from != veteran);
            for name in ["UNIT_WARRIOR", "UNIT_AXEMAN"] {
                let to = add(&mut g, p, c, name);
                assert!(g.units[to].has_promotion[mutated]);
                g.unit_convert(to, from);
                assert_eq!((mutations(&g, to), g.units[to].has_promotion[mutated]), (had.clone(), was), "{name}");
                g.units[from].death_delay = false;
                g.unit_kill(to, false, None);
            }
        }
        kill_by_harm(&mut g, donal);
        let back = g.players[p].recovering[0].returns;
        g.set_game_turn(back);
        g.player_do_fallen(p);
        donal = heroes_of(&g, p, hero)[0];
        assert!(mutations(&g, donal).is_empty() && !g.units[donal].has_promotion[mutated], "the hero as he was");
    }
}

/// A unit immortal by its type and by the promotion is replaced, not doubled, when it is made
/// again.
#[test]
fn a_twice_immortal_unit_is_not_reborn_beside_its_replacement() {
    let (mut g, p, c) = game();
    let old = add(&mut g, p, c, "UNIT_IMMORTAL");
    g.unit_set_has_promotion(old, g.d.t::<PromotionType>("PROMOTION_IMMORTAL"), true);
    assert_eq!(g.units[old].immortal, 2);
    let new = add(&mut g, p, c, "UNIT_IMMORTAL");
    g.unit_convert(new, old);
    g.unit_do_delayed_death(old);
    assert!(!g.units.contains(old), "the replaced unit is gone");
    assert!(g.units.contains(new) && g.unit_is_immortal(new));
}

/// A unit made for a number of turns is gone when they run out, though its type (and a promotion)
/// makes it immortal.
#[test]
fn an_immortal_unit_whose_time_runs_out_is_not_reborn() {
    let (mut g, p, c) = game();
    for promoted in [false, true] {
        let u = add(&mut g, p, c, "UNIT_IMMORTAL");
        if promoted {
            g.unit_set_has_promotion(u, g.d.t::<PromotionType>("PROMOTION_IMMORTAL"), true);
        }
        g.units[u].duration = 1;
        g.unit_do_turn(u);
        if g.units.contains(u) {
            g.unit_do_delayed_death(u);
        }
        assert!(!g.units.contains(u), "promoted {promoted}");
    }
}

/// A sacrifice and a disbanding are final, also for an immortal unit: it came back in the capital, to
/// be sacrificed on the Demons' Altar again.
#[test]
fn an_immortal_unit_sacrificed_or_disbanded_is_not_reborn() {
    let (mut g, p, c) = game();
    let altar = g.d.t::<SpellType>("SPELL_SACRIFICE_ALTAR");
    for sacrificed in [true, false] {
        let u = add(&mut g, p, c, "UNIT_IMMORTAL");
        assert!(g.unit_is_immortal(u) && g.player_get_capital_city(p) == Some(c));
        if sacrificed {
            g.unit_cast(u, altar);
        } else {
            g.unit_scrap(u);
        }
        assert!(g.units[u].death_delay);
        g.unit_do_delayed_death(u);
        assert!(!g.units.contains(u), "sacrificed: {sacrificed}");
    }
    // Recruit uses up a Great Commander for good too.
    let u = add(&mut g, p, c, "UNIT_COMMANDER");
    g.unit_set_has_promotion(u, g.d.t::<PromotionType>("PROMOTION_IMMORTAL"), true);
    assert!(g.unit_is_immortal(u));
    g.unit_cast(u, g.d.t::<SpellType>("SPELL_RECRUIT"));
    assert!(g.units[u].death_delay);
    g.unit_do_delayed_death(u);
    assert!(!g.units.contains(u), "a Great Commander after Recruit");
}

/// A unit used up by its own order (a mission, a Great Commander that joins a unit, two Wolves that
/// form a pack) or gone for want of money or faith is gone for good, also after Blood of the Phoenix:
/// it came back in the capital, to be used again (the entity audit, F1872 and F1873).
#[test]
fn an_immortal_unit_used_up_disbanded_or_deserting_is_not_reborn() {
    let (mut g, p, c) = game();
    let d = g.d;
    let immortal = d.t::<PromotionType>("PROMOTION_IMMORTAL");
    assert_eq!(g.player_get_capital_city(p), Some(c));
    let blessed = |g: &mut Game, unit: &str| {
        let u = add(g, p, c, unit);
        g.unit_set_has_promotion(u, immortal, true);
        assert!(g.unit_is_immortal(u), "{unit}");
        u
    };
    // (`unit_kill` with a delay leaves the unit on the map until its delayed death.)
    let gone = |g: &mut Game, u: UnitId, what: &str| {
        if g.units.contains(u) {
            assert!(g.units[u].death_delay, "{what}");
            g.unit_do_delayed_death(u);
        }
        assert!(!g.units.contains(u), "{what}");
    };

    let prophet = blessed(&mut g, "UNIT_PROPHET");
    assert!(g.unit_join(prophet, Some(d.t::<SpecialistType>("SPECIALIST_GREAT_PRIEST"))));
    gone(&mut g, prophet, "a Great Prophet settled in a city");

    let soldier = add(&mut g, p, c, "UNIT_CHAMPION");
    let commander = blessed(&mut g, "UNIT_COMMANDER");
    g.unit_cast(soldier, d.t::<SpellType>("SPELL_COMMANDER_JOIN"));
    gone(&mut g, commander, "a Great Commander that joined a unit");

    let wolves = [blessed(&mut g, "UNIT_WOLF"), blessed(&mut g, "UNIT_WOLF")];
    g.unit_cast(wolves[0], d.t::<SpellType>("SPELL_FORM_WOLF_PACK"));
    for wolf in wolves {
        gone(&mut g, wolf, "a Wolf of a new pack");
    }

    // (No Aristocracy: a Royal Guard deserts at its turn.)
    let guard = blessed(&mut g, "UNIT_ROYAL_GUARD");
    assert!(!g.unit_type_stays_with(g.units[guard].unit_type, p));
    g.unit_do_turn(guard);
    gone(&mut g, guard, "a deserter");

    // Out of gold, with two Immortals (immortal by their type) to choose from.
    for u in g.players[p].units.clone() {
        if g.units.contains(u) {
            g.units[u].immortal = 0;
            g.unit_kill(u, false, None);
        }
    }
    let two = [add(&mut g, p, c, "UNIT_IMMORTAL"), add(&mut g, p, c, "UNIT_IMMORTAL")];
    g.player_disband_unit(p, true);
    assert_eq!(two.iter().filter(|&&u| g.units.contains(u)).count(), 1, "one is disbanded");
}

/// The next turn on which player `p`'s first recovering hero is due.
fn heroes_return(g: &mut Game, p: PlayerId) {
    let back = g.players[p].recovering[0].returns;
    g.set_game_turn(back);
    g.player_do_fallen(p);
}

/// Recruit takes Donal's Recruiter, which only a demon or undead he defeats gives back: neither his
/// return from death nor a change of owner does.
#[test]
fn a_hero_made_again_does_not_get_back_what_it_used_up() {
    let (mut g, p, c) = game();
    let recruiter = g.d.t::<PromotionType>("PROMOTION_RECRUITER");
    for held in [false, true] {
        let old = add(&mut g, p, c, "UNIT_DONAL");
        let t = g.units[old].unit_type;
        assert!(g.units[old].has_promotion[recruiter]);
        g.unit_set_has_promotion(old, recruiter, held);
        let donal = add(&mut g, p, c, "UNIT_DONAL");
        g.unit_convert(donal, old);
        g.unit_do_delayed_death(old);
        assert_eq!(g.units[donal].has_promotion[recruiter], held, "another owner's");
        kill_by_harm(&mut g, donal);
        heroes_return(&mut g, p);
        let back = heroes_of(&g, p, t)[0];
        assert_eq!(g.units[back].has_promotion[recruiter], held, "back from death");
        g.unit_kill(back, false, None);
    }
}

/// A hero's Wounds stay when it is made again (an upgrade, a loan, another owner).
#[test]
fn a_converted_hero_keeps_its_wounds() {
    let (mut g, p, c) = game();
    let old = add(&mut g, p, c, "UNIT_DONAL");
    g.unit_set_wounds(old, 3);
    let pct = g.units[old].stat_pct;
    let new = add(&mut g, p, c, "UNIT_DONAL");
    g.unit_convert(new, old);
    assert_eq!(g.units[new].wounds, 3);
    assert_eq!(g.units[new].stat_pct, pct);
    kill_by_harm(&mut g, new);
    assert_eq!(g.players[p].recovering[0].wounds, 3);
}

/// A world unit counts once among the units ever made, however often it returns from death: once it
/// abandons its civilization, it can be trained again.
#[test]
fn a_returned_hero_that_deserts_can_be_trained_again() {
    let (mut g, p, c) = game();
    let valin = add(&mut g, p, c, "UNIT_VALIN");
    let t = g.units[valin].unit_type;
    let class = g.d.units[t].unit_class_type.unwrap();
    assert_eq!(g.unit_class_created_count[class], 1);
    kill_by_harm(&mut g, valin);
    heroes_return(&mut g, p);
    let back = heroes_of(&g, p, t)[0];
    assert_eq!((g.unit_class_created_count[class], g.unit_created_count[t]), (1, 1));
    // Without the Order he leaves.
    assert_eq!(g.player_get_state_religion(p), None);
    g.unit_do_turn(back);
    assert!(!g.units.contains(back) || g.units[back].death_delay);
    assert_eq!((g.unit_class_created_count[class], g.unit_created_count[t]), (0, 0));
}

/// A Freak that changes owner keeps its mutations and rolls no new ones.
#[test]
fn a_mutated_unit_changes_owner_without_new_mutations() {
    let (mut g, p, c) = game();
    for _ in 0..8 {
        let old = add(&mut g, p, c, "UNIT_FREAK");
        let had = mutations(&g, old);
        let new = add(&mut g, p, c, "UNIT_FREAK");
        g.unit_convert(new, old);
        assert!(mutations(&g, new).iter().all(|m| had.contains(m)), "no new mutation");
    }
}

/// A city's guard is mustered anew by its city, never resurrected.
#[test]
fn a_fallen_city_guard_is_not_remembered() {
    let (mut g, p, c) = game();
    let guard = add(&mut g, p, c, "UNIT_TOWN_GUARD");
    assert!(g.unit_is_city_guard(guard));
    kill_by_harm(&mut g, guard);
    assert!(g.players[p].fallen.is_empty());
}

/// A ship returns where it can sail: a hero to a coastal city, and not to an inland capital (it
/// waits when no city is on the sea); one resurrected only by a caster in a coastal city.
#[test]
fn a_dead_ship_returns_to_the_coast() {
    let mut w = military::world();
    let p = military::P0;
    let d = w.g.d;
    let (home, port) = (w.home, w.port);
    assert_eq!(w.g.player_get_capital_city(p), Some(home));
    let (hero, ship) = (d.t::<UnitType>("UNIT_BLACK_WIND"), d.t::<UnitType>("UNIT_FRIGATE"));
    assert_eq!(w.g.player_hero_return_city(p, d.t::<UnitType>("UNIT_DONAL")), Some(home));
    let sunk = w.unit("UNIT_BLACK_WIND", 5, 1);
    kill_by_harm(&mut w.g, sunk);
    heroes_return(&mut w.g, p);
    let back = heroes_of(&w.g, p, hero)[0];
    assert_eq!((w.g.units[back].x, w.g.units[back].y), (5, 2), "in the port, not the inland capital");

    let sunk = w.unit("UNIT_FRIGATE", 5, 1);
    kill_by_harm(&mut w.g, sunk);
    let id = sunk.0 as i32;
    let inland = w.unit("UNIT_ADEPT", 3, 6);
    assert!(w.g.resurrection_candidates(inland).is_empty());
    assert!(!w.g.resurrect_fallen(inland, id));
    assert_eq!(w.g.players[p].fallen.len(), 1, "it is not lost");
    let coastal = w.unit("UNIT_ADEPT", 5, 2);
    assert_eq!(w.g.resurrection_candidates(coastal).len(), 1);
    assert!(w.g.resurrect_fallen(coastal, id));
    let frigate = heroes_of(&w.g, p, ship)[0];
    assert_eq!((w.g.units[frigate].x, w.g.units[frigate].y), (5, 2));

    // No city on the sea: the hero waits.
    kill_by_harm(&mut w.g, back);
    w.g.city_kill(port, true);
    assert_eq!(w.g.player_hero_return_city(p, hero), None);
    heroes_return(&mut w.g, p);
    assert_eq!(w.g.players[p].recovering.len(), 1);
    assert!(heroes_of(&w.g, p, hero).is_empty());
}

/// What an aura gave a unit ends with it: a recon hero that dies under Poisoned Blade returns without
/// it, and with the one it has of its own.
#[test]
fn a_dead_hero_does_not_keep_an_auras_promotion() {
    let (mut g, p, c) = game();
    let blade = g.d.t::<PromotionType>("PROMOTION_POISONED_BLADE");
    let adept = add(&mut g, p, c, "UNIT_ADEPT");
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_CHANNELING2", "PROMOTION_NATURE1", "PROMOTION_NATURE2"] {
        g.unit_set_has_promotion(adept, g.d.t::<PromotionType>(name), true);
    }
    let mut hero = add(&mut g, p, c, "UNIT_ALAZKAN");
    let t = g.units[hero].unit_type;
    for own in [false, true] {
        if own {
            g.unit_set_has_promotion(hero, blade, true);
        }
        g.player_sync_auras(p);
        assert!(g.units[hero].has_promotion[blade]);
        assert_eq!(g.units[hero].aura_promotions.contains(&blade), !own);
        kill_by_harm(&mut g, hero);
        heroes_return(&mut g, p);
        hero = heroes_of(&g, p, t)[0];
        assert_eq!(g.units[hero].has_promotion[blade], own, "its own: {own}");
    }
}

/// What the client's achievements read: a human's hero killed by harm, and a city lost within 10
/// turns of its founding. A hero used up, another unit, a city handed over and an AI's losses are not.
#[test]
fn a_humans_lost_hero_and_lost_new_city_are_remembered() {
    const HERO: &str = "TROPHY_FEAT_HERO_LOST";
    const CITY: &str = "TROPHY_FEAT_NEW_CITY_LOST";
    let (mut g, p, c) = game();
    let warrior = add(&mut g, p, c, "UNIT_WARRIOR");
    kill_by_harm(&mut g, warrior);
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    kill_by_harm(&mut g, donal);
    assert!(!g.is_has_trophy(HERO), "an AI's hero");
    g.players[p].human = true;
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    g.unit_kill(donal, false, None);
    let warrior = add(&mut g, p, c, "UNIT_WARRIOR");
    kill_by_harm(&mut g, warrior);
    assert!(!g.is_has_trophy(HERO), "disbanded; no hero");
    let donal = add(&mut g, p, c, "UNIT_DONAL");
    kill_by_harm(&mut g, donal);
    assert!(g.is_has_trophy(HERO));

    for (age, trade, lost) in [(11, false, false), (10, true, false), (10, false, true)] {
        let (mut g, p, c) = game();
        g.players[p].human = true;
        let turn = g.cities[c].game_turn_founded + age;
        g.set_game_turn(turn);
        g.player_acquire_city(PlayerId(1), c, !trade, trade, true);
        assert_eq!(g.is_has_trophy(CITY), lost, "age {age}, trade {trade}");
    }
}
