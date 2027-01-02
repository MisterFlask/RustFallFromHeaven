//! Exercises the same logged and quiet resolver used by the game.
use super::*;
use crate::training::{Archetype::*, Mutation};
use Side::{Attacker as Us, Defender as Them};

fn trained(mut f: Fighter, primary: crate::training::Archetype) -> Fighter {
    f.skills.primary = Some(primary);
    f.skills.magic = 40;
    f
}

fn strikes(mut f: Fighter, kind: K, n: i32) -> Fighter {
    f.actions = [row(kind, n); ROWS];
    f
}

fn idle(side: Side, lane: u8, r: u8) -> Fighter {
    strikes(frontline(side, lane, r), K::None, 0)
}

fn fight(fighters: Vec<Fighter>) -> Outcome {
    let b = one_round(battle(OPEN, fighters));
    let log = play(&b, &mut rigged(sure));
    let quiet = resolve_quiet(&b, &mut rigged(sure));
    assert_eq!(quiet.fighters, log.fighters);
    assert_eq!(quiet.kills, log.kills);
    log
}

#[test]
fn frostbite_hurts_accuracy_at_once_and_speed_next_pass_regardless_of_who_acted() {
    // Miss roll 20 hits at 90 accuracy but misses at 75. A faster victim lands
    // its first blow and becomes slower. A slower victim misses both blows.
    for (speed, first_hit) in [(6, true), (3, false)] {
        let ice = trained(frontline(Us, 0, 0), Ice);
        let mut foe = frontline(Them, 0, 0);
        foe.speed = speed;
        let b = one_round(battle(OPEN, vec![ice, foe]));
        let out = play(
            &b,
            &mut rigged(|label, n| if label == "Engagement miss" { 20 } else { sure(label, n) }),
        );
        assert_eq!(out.fighters[1].speed, speed - 4);
        assert_eq!(out.fighters[1].taken, 2 * EVEN);
        assert_eq!(out.fighters[0].taken, if first_hit { EVEN } else { 0 });
        assert_eq!(out.events.iter().filter(|e| e.note == Some(Note::Frostbite)).count(), 1);
        assert_eq!(out.events[2].actor, 0);
    }
}

#[test]
fn summons_spend_the_wizards_actions_even_with_two_bodies_and_a_mutation() {
    for count in [1, 2] {
        let mut wizard = trained(strikes(frontline(Us, 0, 2), K::Spell, 2), Ice);
        wizard.tag = 31;
        wizard.skills.mutation = Some(Mutation::Venom);
        let mut army = vec![wizard, idle(Them, 0, 0)];
        for i in 0..count {
            let mut pet = strikes(frontline(Us, i, 0), K::Strike, 5);
            pet.skills.commander = Some(31);
            pet.speed = 999;
            army.push(pet);
        }
        let out = fight(army);
        assert_eq!(out.events.len(), 2 * count as usize + 1);
        for i in 0..count {
            assert_eq!(out.events.iter().filter(|e| e.actor == i as u16 + 2).count(), 2);
        }
        assert_eq!(out.fighters[1].speed, 0);
        let by_wizard: Vec<_> = out.events.iter().filter(|e| e.actor == 0).collect();
        assert_eq!(by_wizard.len(), 1);
        assert_eq!(by_wizard[0].note, Some(Note::Mutation));
    }
}

#[test]
fn commands_end_when_the_wizard_dies_and_attacks_resume_when_the_summon_dies() {
    let mut wizard = strikes(frontline(Us, 0, 2), K::Spell, 2);
    wizard.tag = 9;
    let mut pet = frontline(Us, 0, 0);
    pet.skills.commander = Some(9);
    let mut foe = strikes(frontline(Them, 0, 0), K::Strike, 1);
    foe.speed = 20;
    let result = fight(vec![wizard.clone(), hurt(pet.clone(), 100), foe.clone()]);
    assert_eq!(result.events.iter().map(|e| e.actor).collect::<Vec<_>>(), [2, 0, 0]);
    let result = fight(vec![hurt(wizard, 100), pet, strikes(foe, K::Shoot, 1)]);
    assert_eq!(result.events.len(), 1);
    assert_eq!(result.fighters[1].dealt, 0);
}

#[test]
fn healing_consumes_the_same_command() {
    let mut wizard = strikes(frontline(Us, 0, 2), K::Spell, 1);
    wizard.tag = 9;
    wizard.heal_spell = Some(HealSpell {
        id: 1,
        pct: 100,
        pattern: AttackPattern::Single,
    });
    let mut pet = hurt(frontline(Us, 0, 0), 100);
    pet.skills.commander = Some(9);
    let result = fight(vec![wizard, pet, idle(Them, 0, 0)]);
    assert_eq!(result.events.len(), 1);
    assert_eq!(result.events[0].kind, K::Heal);
    assert!(result.fighters[1].was_healed > 0);
}

#[test]
fn a_mutation_strikes_once_without_replacing_the_normal_attack() {
    for &m in Mutation::ALL {
        let mut wizard = frontline(Us, 0, 0);
        wizard.skills.mutation = Some(m);
        let out = fight(vec![wizard, idle(Them, 0, 0)]);
        let extra: Vec<_> = out.events.iter().filter(|e| e.note == Some(Note::Mutation)).collect();
        assert_eq!(extra.len(), 1, "{m:?}");
        assert!(extra[0].hits[0].dmg > 0);
        assert_eq!(out.events.iter().filter(|e| e.note.is_none()).count(), 2);
    }
}

#[test]
fn melee_shoves_and_ranged_or_mounted_pulls_swap_full_lanes_once_and_respect_anchors() {
    for (skill, kind, target) in [
        (Mauler, K::Strike, 1),
        (Harpoonist, K::Shoot, 2),
        (Abductor, K::Charge, 2),
        (Water, K::Spell, 2),
    ] {
        let unit = trained(strikes(frontline(Us, 0, 0), kind, 2), skill);
        let out = fight(vec![unit.clone(), idle(Them, 0, 0), idle(Them, 0, 2)]);
        assert_eq!(out.events[0].target, Some(target));
        // Only the two hunters reach into the middle row for someone to pull.
        let middle = fight(vec![unit.clone(), idle(Them, 0, 0), idle(Them, 0, 1)]);
        if matches!(skill, Harpoonist | Abductor) {
            assert_eq!(middle.fighters[2].row, 0);
        } else if skill == Water {
            assert_eq!(middle.fighters[2].row, 1);
        }
        assert_eq!(out.fighters[1].row, 2);
        assert_eq!(out.fighters[2].row, 0);
        assert_eq!(out.events.iter().filter(|e| e.knocked.is_some()).count(), 1);
        assert_eq!(out.events[0].knocked.unwrap().swap, Some(3 - target));
        for anchor in [Earth, Bulwark] {
            let out = fight(vec![unit.clone(), trained(idle(Them, 0, 0), anchor), idle(Them, 0, 2)]);
            assert!(out.events.iter().all(|e| e.knocked.is_none()));
        }
    }
}

#[test]
fn bramblehide_retaliates_per_hit_including_secondary_hits_without_reflecting_itself() {
    for k in [K::Strike, K::Shoot, K::Spell] {
        let mut hitter = trained(strikes(frontline(Us, 0, 0), k, 2), Nature);
        let out = fight(vec![hitter.clone(), trained(idle(Them, 0, 0), Nature)]);
        assert_eq!(out.fighters[0].taken, 800);
        assert_eq!(out.events.iter().filter(|e| e.note == Some(Note::Bramblehide)).count(), 2);
        hitter.skills.poison_resist = 100;
        let out = fight(vec![hitter, trained(idle(Them, 0, 0), Nature)]);
        assert_eq!(out.fighters[0].taken, 0);
    }
    let mut hitter = strikes(frontline(Us, 0, 0), K::Strike, 1);
    hitter.patterns = [AttackPattern::Cleave; ROWS];
    let out = fight(vec![hitter, idle(Them, 0, 0), trained(idle(Them, 1, 0), Nature)]);
    assert!(out.events[0].hits[1].splash);
    assert_eq!(out.fighters[0].taken, 400);
}

#[test]
fn deaths_door_protects_only_the_wizard_through_one_pass() {
    let life = trained(hurt(idle(Them, 0, 0), 500), Life);
    let one = strikes(frontline(Us, 0, 0), K::Strike, 1);
    let two = strikes(frontline(Us, 1, 0), K::Strike, 1);
    let out = fight(vec![one.clone(), two.clone(), life.clone()]);
    assert_eq!(out.fighters[2].hp, 100);
    let out = fight(vec![strikes(one, K::Strike, 2), two, life]);
    assert_eq!(out.kills.len(), 1);
    assert!(out.events.iter().any(|e| e.pass == 2 && e.hits[0].killed));
}

#[test]
fn physical_guard_spell_guard_and_damage_cap_are_different() {
    for (skill, kind, hits) in [(Duelist, K::Strike, 1), (Duelist, K::Spell, 2), (Mind, K::Spell, 1)] {
        let fighters = vec![strikes(frontline(Us, 0, 0), kind, 2), trained(idle(Them, 0, 0), skill)];
        let b = one_round(battle(OPEN, fighters.clone()));
        let out = play(
            &b,
            &mut rigged(|label, n| if label == "Duelist dodge" { 0 } else { sure(label, n) }),
        );
        assert_eq!(out.events.iter().filter(|e| !e.hits[0].miss).count(), hits);
        if skill == Duelist && kind == K::Strike {
            assert_eq!(fight(fighters).fighters[1].taken, 2 * EVEN, "an accurate hit can pass both rolls");
        }
    }
    let mut giant = strikes(frontline(Us, 0, 0), K::Spell, 1);
    giant.spell.power = 400;
    let out = fight(vec![giant, trained(idle(Them, 0, 0), Juggernaut)]);
    assert_eq!(out.fighters[1].taken, 3000);
}

#[test]
fn offensive_passives_change_the_damage_of_only_their_owner() {
    for (skill, dmg) in [(Fire, 2500), (Enchantment, 2400), (Fusillade, EVEN), (Sun, 2600)] {
        let unit = trained(strikes(frontline(Us, 0, 0), K::Strike, 1), skill);
        let mut victim = idle(Them, 0, 0);
        victim.evasion = 50;
        let out = fight(vec![unit, strikes(frontline(Us, 1, 0), K::Strike, 1), victim]);
        assert_eq!(out.dealt(0, 2), dmg, "{skill:?}");
        assert_eq!(out.dealt(1, 2), EVEN);
        if skill == Fire {
            assert_eq!(out.events.last().unwrap().note, Some(Note::Ignition));
        }
    }
}

#[test]
fn air_wins_only_the_opening_and_law_prevents_chaos_crits() {
    let mut wizard = trained(frontline(Us, 0, 0), Air);
    wizard.speed = 1;
    let out = fight(vec![wizard, frontline(Them, 0, 0)]);
    assert_eq!(out.events.iter().map(|e| e.actor).collect::<Vec<_>>(), [0, 1, 1, 0]);
    for immune in [false, true] {
        let mut mage = trained(strikes(frontline(Us, 0, 0), K::Spell, 1), Chaos);
        mage.crit = 15;
        let target = if immune { trained(idle(Them, 0, 0), Law) } else { idle(Them, 0, 0) };
        let b = one_round(battle(OPEN, vec![mage, target]));
        let out = play(&b, &mut rigged(|_, _| 0));
        assert_eq!(out.events[0].hits[0].crit, !immune);
    }
}

#[test]
fn an_abductor_seeks_the_rear_but_a_pikeman_can_intercept_the_charge() {
    let unit = trained(strikes(flanker(Us, 0, 0), K::Charge, 1), Abductor);
    let weak = hurt(idle(Them, 0, 0), 100);
    let rear = idle(Them, 1, 2);
    let out = fight(vec![unit.clone(), weak, rear.clone()]);
    assert_eq!(out.events[0].target, Some(2));
    assert_eq!(out.fighters[2].row, 0);
    let mut pike = idle(Them, 1, 0);
    pike.anti_flank = true;
    let out = fight(vec![unit, pike, rear]);
    assert_eq!(out.events[0].target, Some(1));
    assert_eq!(out.fighters[2].row, 2);
}

#[test]
fn witch_hunters_seek_arcane_targets_and_marksmen_bypass_evasion() {
    let mut witch = trained(strikes(frontline(Us, 0, 0), K::Strike, 1), WitchHunter);
    witch.prefer = 2;
    witch.skills.hunt = 2;
    let mut mage = idle(Them, 0, 1);
    mage.class_bit = 2;
    let out = fight(vec![witch, idle(Them, 0, 0), mage, idle(Them, 0, 2)]);
    assert_eq!(out.events[0].target, Some(2));
    let mut duelist = idle(Them, 0, 0);
    duelist.evasion = 90;
    let marksman = trained(strikes(frontline(Us, 0, 1), K::Shoot, 1), Marksman);
    let b = one_round(battle(OPEN, vec![marksman, duelist]));
    let out = play(
        &b,
        &mut rigged(|label, n| if label == "Engagement miss" { 50 } else { sure(label, n) }),
    );
    assert!(!out.events[0].hits[0].miss);
}

/// Its type's own prey (an Assassin's disciples) gives a Witch Hunter no reach: arcane units first,
/// in any row, then the prey its action can reach.
#[test]
fn a_witch_hunter_goes_for_its_own_prey_only_in_reach() {
    let mut witch = trained(strikes(frontline(Us, 0, 0), K::Strike, 1), WitchHunter);
    witch.skills.hunt = 2;
    witch.prefer = 2 | 4;
    let priest = |lane, row| {
        let mut x = idle(Them, lane, row);
        x.class_bit = 4;
        x
    };
    let mut mage = idle(Them, 1, 2);
    mage.class_bit = 2;
    let out = fight(vec![witch.clone(), priest(0, 0), mage]);
    assert_eq!(out.events[0].target, Some(2), "the arcane unit in the rear");
    let out = fight(vec![witch.clone(), idle(Them, 0, 0), priest(1, 0)]);
    assert_eq!(out.events[0].target, Some(2), "the disciple in reach");
    let out = fight(vec![witch, idle(Them, 0, 0), priest(0, 2)]);
    assert_eq!(out.events[0].target, Some(1), "not the one behind the front");
}

#[test]
fn resonance_counts_distinct_allied_spheres_only_and_conviction_sets_a_floor() {
    let sphere = |lane, a| {
        let mut x = trained(idle(Us, lane, 0), a);
        x.skills.sphere = true;
        x
    };
    let mut meta = strikes(sphere(0, Metamagic), K::Spell, 1);
    meta.spell.power = 100;
    let mut victim = trained(idle(Them, 0, 0), Ice);
    victim.skills.sphere = true;
    let out = fight(vec![meta, sphere(1, Air), sphere(2, Air), sphere(3, Life), victim]);
    assert_eq!(out.dealt(0, 4), EVEN * 120 / 100);
    let unit = trained(strikes(frontline(Us, 0, 0), K::Strike, 1), Spirit);
    let b = one_round(battle(OPEN, vec![unit, idle(Them, 0, 0)]));
    let out = play(
        &b,
        &mut rigged(|label, n| if label == "Engagement hit" { 0 } else { sure(label, n) }),
    );
    assert_eq!(out.dealt(0, 1), EVEN);
}

#[test]
fn reaper_berserker_and_death_have_distinct_damage_conditions() {
    for (skill, hp, t_hp, expected) in [
        (Reaper, 12000, 5900, 2400),
        (Reaper, 12000, 6000, 2000),
        (Berserker, 9000, 12000, 3000),
        (Berserker, 1200, 12000, 4000),
    ] {
        let unit = trained(strikes(hurt(frontline(Us, 0, 0), hp), K::Strike, 1), skill);
        let out = fight(vec![unit, hurt(idle(Them, 0, 0), t_hp)]);
        assert_eq!(out.dealt(0, 1), expected);
    }
    let out = fight(vec![
        trained(frontline(Us, 0, 0), Death),
        hurt(idle(Them, 0, 0), 500),
        idle(Them, 0, 1),
    ]);
    assert_eq!(out.dealt(0, 1), 500);
    assert_eq!(out.dealt(0, 2), 2200);
}

#[test]
fn a_bulwark_covers_only_the_ally_behind_it_until_it_falls_or_is_pierced() {
    let taken = |guard_lane, pierce| {
        let mut bow = strikes(frontline(Us, 0, 1), K::Shoot, 1);
        bow.pierce = pierce;
        let out = fight(vec![bow, trained(idle(Them, guard_lane, 0), Bulwark), idle(Them, 0, 2)]);
        out.fighters[2].taken
    };
    assert_eq!(taken(0, false), EVEN - 300);
    assert_eq!(taken(1, false), EVEN, "another lane");
    assert_eq!(taken(0, true), EVEN, "a Breacher's answer");
}

#[test]
fn a_duelist_parries_melee_and_not_missiles() {
    // A roll below the miss chance misses: 10 (20 for a shot), and 12 more against a parry.
    for (kind, roll, missed) in [(K::Strike, 15, true), (K::Stab, 15, true), (K::Shoot, 25, false)] {
        let b = one_round(battle(OPEN, vec![strikes(frontline(Us, 0, 0), kind, 1), trained(idle(Them, 0, 0), Duelist)]));
        let out = play(&b, &mut rigged(|label, n| if label == "Engagement miss" { roll } else { sure(label, n) }));
        assert_eq!(out.events[0].hits[0].miss, missed, "{kind:?}");
    }
}

#[test]
fn a_skirmisher_spoils_the_aim_of_each_enemy_it_hits_once() {
    let fast = |lane| {
        let mut x = trained(strikes(frontline(Us, lane, 0), K::Strike, 1), Skirmisher);
        x.speed = 9;
        x
    };
    // Two of them on one enemy: its miss chance is 10 + 35, not 80.
    for (roll, missed) in [(50, false), (30, true)] {
        let b = one_round(battle(OPEN, vec![fast(0), fast(1), strikes(frontline(Them, 0, 0), K::Strike, 1)]));
        let mut n = 0;
        let out = play(
            &b,
            &mut rigged(|label, k| {
                if label != "Engagement miss" {
                    return sure(label, k);
                }
                n += 1;
                if n > 2 { roll } else { 99 }
            }),
        );
        assert_eq!(out.events[2].actor, 2);
        assert_eq!(out.events[2].hits[0].miss, missed);
        assert_eq!(out.events.iter().filter(|e| e.note == Some(Note::Harassed)).count(), 1);
    }
}

#[test]
fn a_harpoonist_exposes_its_catch_and_an_abductor_silences_it() {
    let mut hook = trained(strikes(frontline(Us, 0, 1), K::Shoot, 1), Harpoonist);
    hook.speed = 9;
    let out = fight(vec![hook, strikes(frontline(Us, 0, 0), K::Strike, 1), idle(Them, 0, 2)]);
    assert_eq!(out.dealt(0, 2), EVEN, "the pull itself gains nothing");
    assert_eq!(out.dealt(1, 2), EVEN * 110 / 100);
    let mut thief = trained(strikes(frontline(Us, 0, 0), K::Strike, 2), Abductor);
    thief.speed = 9;
    let out = fight(vec![thief, idle(Them, 0, 0), strikes(frontline(Them, 0, 2), K::Shoot, 2)]);
    assert_eq!(out.events[0].note, Some(Note::Seized));
    assert_eq!(out.events[0].hits[0].dmg, EVEN * 60 / 100);
    let theirs: Vec<_> = out.events.iter().filter(|e| e.actor == 2).collect();
    assert_eq!(theirs.iter().map(|e| e.note == Some(Note::Skipped)).collect::<Vec<_>>(), [true, false]);
}

#[test]
fn a_reaper_strikes_again_on_its_first_kill_only_and_never_with_a_second_charge() {
    let weak = |lane| hurt(idle(Them, lane, 0), 100);
    let out = fight(vec![trained(strikes(flanker(Us, 1, 0), K::Charge, 1), Reaper), weak(0), weak(1), weak(2)]);
    assert_eq!(out.events.iter().map(|e| e.kind).collect::<Vec<_>>(), [K::Charge, K::Strike]);
    assert_eq!(out.kills.len(), 2);
}

#[test]
fn a_fallen_burster_burns_the_enemy_front_row_only_and_can_set_off_another() {
    let bomb = |side, lane, hp| {
        let mut x = hurt(idle(side, lane, 0), hp);
        x.death_burst = 800;
        x
    };
    let killer = strikes(frontline(Us, 0, 0), K::Strike, 1);
    let mut proof = idle(Us, 1, 0);
    proof.skills.fire_resist = 100;
    // Its own side and the row behind the front are not burned.
    let out = fight(vec![killer.clone(), proof, idle(Us, 0, 1), bomb(Them, 0, 1), idle(Them, 1, 0)]);
    assert_eq!(out.fighters.iter().map(|x| x.taken).collect::<Vec<_>>(), [800, 0, 0, 1, 0]);
    assert_eq!(out.events.iter().filter(|e| e.note == Some(Note::Burst)).count(), 1);
    // One that falls to the fire explodes in its turn, and a dead front row takes nothing.
    let out = fight(vec![killer.clone(), bomb(Us, 1, 500), bomb(Them, 0, 1), idle(Them, 1, 0)]);
    assert_eq!(out.fighters.iter().map(|x| x.taken).collect::<Vec<_>>(), [800, 500, 1, 800]);
    assert_eq!(out.kills.len(), 2);
}

#[test]
fn widow_feeds_on_prior_poison_or_a_living_opponent_hit_by_venom_this_battle() {
    let mut widow = strikes(frontline(Us, 0, 0), K::Strike, 2);
    widow.skills.widow = true;
    widow.skills.venomous = true;
    let mut prey = idle(Them, 0, 0);
    prey.skills.living = true;
    // Her first bite enables her second, but never empowers itself.
    let out = fight(vec![widow.clone(), prey.clone()]);
    assert_eq!(out.dealt(0, 1), EVEN + EVEN * 3 / 2);
    prey.skills.poisoned = true;
    assert_eq!(fight(vec![widow.clone(), prey.clone()]).dealt(0, 1), EVEN * 3);
    prey.skills.poison_resist = 100;
    assert_eq!(fight(vec![widow.clone(), prey.clone()]).dealt(0, 1), EVEN * 2);
    prey.skills.poison_resist = 0;
    prey.skills.living = false;
    assert_eq!(fight(vec![widow, prey]).dealt(0, 1), EVEN * 2);
}

fn guard(side: Side, lane: u8, r: u8) -> Fighter {
    let mut f = idle(side, lane, r);
    f.bodyguard = true;
    f
}

/// One archer that shoots `n` times before anyone else.
fn archer(n: i32) -> Fighter {
    let mut f = strikes(frontline(Us, 0, 0), K::Shoot, n);
    f.speed = 20;
    f
}

fn guards(out: &crate::Outcome) -> Vec<(FighterIdx, Option<FighterIdx>)> {
    out.events.iter().flat_map(|e| &e.hits).map(|h| (h.target, h.guarded)).collect()
}

#[test]
fn a_bodyguard_takes_a_killing_hit_for_the_ally_behind_it() {
    // The hit is worked out against the bodyguard: its armor counts.
    let mut b = guard(Them, 0, 0);
    b.armor = 500;
    let mut ally = hurt(idle(Them, 0, 1), 1500);
    ally.withdraw_pct = 100;
    let out = fight(vec![archer(1), ally.clone(), b.clone()]);
    let hit = &out.events[0].hits[0];
    assert_eq!((out.events[0].target, hit.target, hit.guarded), (Some(1), 2, Some(1)));
    assert_eq!(out.fighters[1].fate, Fate::Standing, "no withdrawal is rolled for the ally");
    assert_eq!(out.fighters[1].hp, 1500);
    assert_eq!((hit.dmg, out.fighters[2].taken), (EVEN - 500, EVEN - 500));
    assert_eq!(out.dealt(0, 2), hit.dmg);

    // Across an empty cell too.
    let out = fight(vec![archer(1), hurt(idle(Them, 0, 2), 1500), b.clone()]);
    assert_eq!(guards(&out), [(2, Some(1))]);

    // A hit the ally survives is its own, however low it leaves it.
    let out = fight(vec![archer(1), hurt(idle(Them, 0, 1), EVEN + 1), b]);
    assert_eq!((out.fighters[1].hp, out.fighters[2].taken), (1, 0));
}

#[test]
fn a_bodyguard_does_not_guard_beside_ahead_or_past_another_unit() {
    for b in [guard(Them, 1, 0), guard(Them, 1, 1)] {
        let out = fight(vec![archer(1), hurt(idle(Them, 0, 1), EVEN), b]);
        assert_eq!(guards(&out), [(1, None)]);
    }
    let mut striker = strikes(frontline(Us, 0, 0), K::Strike, 1);
    striker.speed = 20;
    let out = fight(vec![striker, hurt(idle(Them, 0, 0), 1500), guard(Them, 0, 1)]);
    assert_eq!(guards(&out), [(1, None)]);
    let out = fight(vec![archer(1), hurt(idle(Them, 0, 2), 1500), guard(Them, 0, 0), idle(Them, 0, 1)]);
    assert_eq!(guards(&out), [(1, None)], "another unit stands between them");
}

#[test]
fn a_bodyguard_guards_once_a_battle_and_can_die_of_it() {
    let ally = hurt(idle(Them, 0, 2), 1500);
    let out = fight(vec![archer(2), ally.clone(), guard(Them, 0, 0)]);
    assert_eq!(guards(&out), [(2, Some(1)), (1, None)]);
    assert!(matches!(out.fighters[1].fate, Fate::Fell { by: 0, .. }), "the second killing hit lands");

    // It falls to a hit that kills it: the bodyguard ahead of it takes only hits aimed at it.
    let out = fight(vec![archer(1), ally, hurt(guard(Them, 0, 1), 2000), guard(Them, 0, 0)]);
    assert_eq!(guards(&out), [(2, Some(1))]);
    assert!(matches!(out.fighters[2].fate, Fate::Fell { by: 0, .. }));
    assert_eq!((out.fighters[1].hp, out.fighters[3].taken, out.kills.len()), (1500, 0, 1));

    // Bodyguards guard each other.
    let out = fight(vec![archer(1), hurt(guard(Them, 0, 1), 1500), guard(Them, 0, 0)]);
    assert_eq!(guards(&out), [(2, Some(1))]);
}

#[test]
fn a_bodyguard_takes_the_hits_of_a_pattern_and_leaves_what_a_career_stops() {
    // Death's Door stops the killing hit itself: the bodyguard keeps its own for later.
    let life = trained(hurt(idle(Them, 0, 1), 1500), Life);
    let out = fight(vec![archer(1), life, guard(Them, 0, 0)]);
    assert_eq!((out.fighters[1].hp, out.fighters[2].taken), (100, 0));

    // A Volley's extra hit that would kill is passed on as its target's is.
    let mut volley = archer(1);
    volley.patterns = [crate::AttackPattern::Volley; ROWS];
    let doomed = |lane| hurt(idle(Them, lane, 1), 100);
    let out = fight(vec![volley, doomed(0), doomed(1), guard(Them, 0, 0), guard(Them, 1, 0)]);
    let hits = &out.events[0].hits;
    assert_eq!(hits.iter().filter(|h| h.guarded.is_some()).count(), 2, "{hits:?}");
    assert!(hits[1].splash && out.fighters[1..3].iter().all(|x| x.hp == 100), "{hits:?}");
}
