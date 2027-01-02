//! The battle cards' rules in the resolver (`magic.rs`), each on a small battle built by hand.

use super::*;
use crate::types::{ActionKind as K, BattleCharm, Presence};

/// A = Dv: an even hit.
const EQ: Pair = Pair { a: 400, dv: 400, ma: 400, md: 400, spell_pct: 100, pct: 100 };

fn row(kind: K, count: i32) -> RowActions {
    RowActions { kind, count }
}

fn at(mut f: Fighter, lane: u8, r: u8) -> Fighter {
    f.lane = lane;
    f.row = r;
    f
}

fn frontline(side: Side, lane: u8, r: u8) -> Fighter {
    at(Fighter::new(side, 120), lane, r)
}

fn caster(side: Side, lane: u8, r: u8) -> Fighter {
    let mut f = at(Fighter::new(side, 70), lane, r);
    f.speed = 3;
    f.actions = [row(K::Strike, 1), row(K::Spell, 1), row(K::Spell, 2)];
    f.spell = Spell::battle(1, 100, Some(AttackPattern::Single));
    f
}

fn archer(side: Side, lane: u8, r: u8) -> Fighter {
    let mut f = at(Fighter::new(side, 80), lane, r);
    f.actions = [row(K::Shoot, 1), row(K::Shoot, 2), row(K::Shoot, 2)];
    f.accuracy = 100;
    f
}

fn battle(fighters: Vec<Fighter>) -> Formation {
    Formation::new(Params::default(), Ground::default(), [3, 3], fighters, |_, _| EQ)
}

fn run(f: &Formation, seed: u32) -> Outcome {
    resolve(f, &mut crate::rng::Rng::new(seed))
}

/// Grounding (Gravity Well): the enemy's charges are strikes for the battle, unless its side has a
/// hex ward on the field.
#[test]
fn grounding_turns_the_enemy_charges_into_strikes() {
    let mut horse = frontline(Side::Attacker, 1, 0);
    horse.actions = [row(K::Charge, 2), row(K::Strike, 1), row(K::Strike, 1)];
    horse.flanker = true;
    horse.speed = 9;
    let mut well = caster(Side::Defender, 1, 2);
    well.magic.presence = Some(Presence::Grounding);
    let kinds = |fighters: Vec<Fighter>| -> Vec<K> { run(&battle(fighters), 3).events.iter().filter(|e| e.actor == 0).map(|e| e.kind).collect() };
    let def = frontline(Side::Defender, 1, 0);
    let plain = kinds(vec![horse.clone(), def.clone(), caster(Side::Defender, 1, 2)]);
    assert!(plain.contains(&K::Charge), "{plain:?}");
    let grounded = kinds(vec![horse.clone(), def.clone(), well.clone()]);
    assert!(!grounded.is_empty() && grounded.iter().all(|&k| k == K::Strike), "{grounded:?}");
    let mut abjurer = caster(Side::Attacker, 0, 2);
    abjurer.magic.hex_ward = true;
    let warded = kinds(vec![horse, abjurer, def, well]);
    assert!(warded.contains(&K::Charge), "a hex ward keeps the charge: {warded:?}");
}

/// Madness (the Whisperer): in the battle's first pass the enemy fighter with the highest A hits
/// its own side; from the second pass it hits its foes again.
#[test]
fn madness_turns_the_strongest_enemy_on_its_own_side() {
    let mut champ = frontline(Side::Attacker, 1, 0);
    champ.a = 900;
    champ.speed = 9;
    let ally = frontline(Side::Attacker, 0, 0);
    let mut whisperer = caster(Side::Defender, 1, 2);
    whisperer.magic.presence = Some(Presence::Madness);
    let def = frontline(Side::Defender, 1, 0);
    let out = run(&battle(vec![champ, ally, def, whisperer]), 5);
    let side_of = |t: FighterIdx| if t < 2 { Side::Attacker } else { Side::Defender };
    let hits: Vec<((u8, u8), Side)> = out.events.iter().filter(|e| e.actor == 0).filter_map(|e| e.hits.first().map(|h| ((e.round, e.pass), side_of(h.target)))).collect();
    assert_eq!(hits.first(), Some(&((1, 1), Side::Attacker)), "the first pass on its own side: {hits:?}");
    assert!(hits.iter().filter(|&&(p, _)| p == (1, 1)).all(|&(_, s)| s == Side::Attacker), "{hits:?}");
    assert!(hits.iter().any(|&(p, _)| p == (1, 2)), "it strikes in the second pass: {hits:?}");
    assert!(hits.iter().filter(|&&(p, _)| p != (1, 1)).all(|&(_, s)| s == Side::Defender), "then on its foes: {hits:?}");
}

/// The Abjurer: the enemy's hexes have no effect on its side, and the enemy side's charms end as
/// the battle's second pass starts.
#[test]
fn an_abjurer_wards_its_side_and_ends_the_enemy_charms() {
    let mut hexer = caster(Side::Attacker, 0, 2);
    hexer.speed = 9;
    hexer.charms = vec![(7, BattleCharm { enemy: true, whole_side: true, taken: 50, ..BattleCharm::default() }), (8, BattleCharm { whole_side: true, damage: 40, ..BattleCharm::default() })];
    let mut abjurer = caster(Side::Defender, 1, 2);
    abjurer.magic.hex_ward = true;
    abjurer.magic.end_charms = true;
    let f = battle(vec![hexer, frontline(Side::Attacker, 1, 0), abjurer, frontline(Side::Defender, 1, 0)]);
    let mut run = Run::new(&f, true);
    // The hex lands on no one; the charm lands on the hexer's side.
    run.charm(0, 7, f.fighters[0].charms[0].1, Event { round: 1, pass: 1, actor: 0, kind: K::Spell, spell: None, target: None, hits: vec![], heal: None, knocked: None, note: None, entered: vec![], charmed: vec![] });
    assert_eq!(run.s.taken_mod[2..], [0, 0], "warded");
    run.charm(0, 8, f.fighters[0].charms[1].1, Event { round: 1, pass: 2, actor: 0, kind: K::Spell, spell: None, target: None, hits: vec![], heal: None, knocked: None, note: None, entered: vec![], charmed: vec![] });
    assert_eq!(run.s.dmg_mod[..2], [40, 40]);
    run.magic_pass(1);
    assert_eq!(run.s.dmg_mod[..2], [40, 40], "the first pass");
    run.magic_pass(2);
    assert_eq!(run.s.dmg_mod[..2], [0, 0], "ended as the second pass starts");
    // In a battle: the charm cast as it opens gives the striker +40% in the first pass, not the
    // second.
    let mut charmer = caster(Side::Attacker, 0, 2);
    charmer.charms = vec![(8, BattleCharm { whole_side: true, damage: 40, ..BattleCharm::default() })];
    charmer.actions = [RowActions::default(); ROWS];
    let mut abjurer = caster(Side::Defender, 1, 2);
    abjurer.magic.end_charms = true;
    abjurer.actions = [RowActions::default(); ROWS];
    let mut target = frontline(Side::Defender, 1, 0);
    target.actions = [RowActions::default(); ROWS];
    let mut f = battle(vec![charmer, frontline(Side::Attacker, 1, 0), abjurer, target]);
    f.params.rounds = 1;
    // Every draw lands, nothing crits, r is 100.
    struct Sure;
    impl BattleRng for Sure {
        fn rand(&mut self, n: i32, label: &'static str) -> i32 {
            match label {
                "Engagement miss" | "Engagement crit" | "Engagement withdraw" => n - 1,
                "Engagement hit" | "Engagement heal" => n / 2,
                _ => 0,
            }
        }
    }
    let out = resolve(&f, &mut Sure);
    let strikes: Vec<(u8, i32)> = out.events.iter().filter(|e| e.actor == 1).map(|e| (e.pass, e.hits[0].dmg)).collect();
    assert_eq!(strikes, [(1, 2800), (2, 2000)]);
}

/// The Lullaby: each enemy fighter in the rear row skips its next action.
#[test]
fn the_lullaby_makes_the_rear_row_skip() {
    let mut lutist = caster(Side::Attacker, 0, 2);
    lutist.speed = 20;
    lutist.charms = vec![(9, BattleCharm { enemy: true, rear: true, skip: 1, ..BattleCharm::default() })];
    let f = battle(vec![lutist, frontline(Side::Attacker, 1, 0), frontline(Side::Defender, 1, 0), archer(Side::Defender, 1, 2)]);
    let out = run(&f, 2);
    let skipped: Vec<&Event> = out.events.iter().filter(|e| e.note == Some(Note::Skipped)).collect();
    assert_eq!(skipped.len(), 1, "{:?}", out.events);
    assert_eq!((skipped[0].actor, skipped[0].round), (3, 1), "the archer, in round 1");
}

/// A Spellsword casts its spell in place of its first strike each round, then strikes.
#[test]
fn a_spellsword_casts_in_place_of_its_first_action_each_round() {
    let mut sword = frontline(Side::Attacker, 1, 0);
    sword.speed = 9;
    sword.magic.strike_spell = true;
    sword.spell = Spell::battle(3, 120, Some(AttackPattern::Single));
    let f = battle(vec![sword, frontline(Side::Defender, 1, 0), archer(Side::Defender, 1, 2)]);
    let out = run(&f, 4);
    for r in 1..=out.rounds {
        let kinds: Vec<K> = out.events.iter().filter(|e| e.actor == 0 && e.round == r).map(|e| e.kind).collect();
        if kinds.is_empty() {
            continue;
        }
        assert_eq!(kinds.first(), Some(&K::Spell), "round {r}: {kinds:?}");
        assert!(kinds[1..].iter().all(|&k| k == K::Strike), "round {r}: {kinds:?}");
    }
    let spell = out.events.iter().find(|e| e.actor == 0 && e.kind == K::Spell).unwrap();
    assert_eq!((spell.spell, spell.target), (Some(3), Some(2)), "its spell, at the backmost");
}

/// Illusions: cast with the caster's first spell action into their free cells, they do not act,
/// a spell's hit kills one, and a side of illusions alone is down.
#[test]
fn illusions_enter_with_the_first_spell_and_die_to_a_spell() {
    let mut host = caster(Side::Attacker, 0, 2);
    host.speed = 20;
    host.magic.illusions = Some(IllusionSpell { id: 11, count: 2, hp: 60 });
    let mut fighters = vec![host, frontline(Side::Attacker, 1, 0), frontline(Side::Defender, 1, 0), caster(Side::Defender, 1, 2)];
    let casters = add_illusions(&mut fighters, [3, 3]);
    assert_eq!(casters, [0, 0]);
    assert_eq!(fighters.len(), 6);
    let cells: Vec<(u8, u8)> = fighters[4..].iter().map(|x| (x.lane, x.row)).collect();
    assert_eq!(cells, [(0, 0), (2, 0)], "the front row's free cells, the centre first");
    let f = battle(fighters);
    let out = run(&f, 8);
    let cast = out.events.iter().find(|e| !e.entered.is_empty()).expect("the illusions enter");
    assert_eq!((cast.actor, cast.spell, cast.round), (0, Some(11), 1));
    assert_eq!(cast.entered.iter().map(|x| (x.unit, x.lane, x.row, x.hp)).collect::<Vec<_>>(), [(4, 0, 0, 6000), (5, 2, 0, 6000)]);
    assert!(out.events.iter().all(|e| e.actor < 4), "illusions do not act");
    for e in out.events.iter().filter(|e| e.kind == K::Spell && e.actor == 3) {
        for h in e.hits.iter().filter(|h| h.target >= 4) {
            assert!(h.killed && h.dmg == 6000, "a spell's hit takes all its HP: {h:?}");
        }
    }
    // A side of illusions alone is down.
    let mut s = State::new(&f);
    s.mx.pending = vec![false; 6];
    for i in [0, 1] {
        s.alive[i] = false;
    }
    assert!(f.side_down(&s, Side::Attacker));
}

/// A familiar takes the first shot aimed at its caster, and only the first.
#[test]
fn a_familiar_takes_the_first_shot_at_its_caster() {
    let mut a = archer(Side::Attacker, 1, 2);
    a.speed = 9;
    let mut mage = caster(Side::Defender, 1, 2);
    mage.max_hp = 500;
    mage.hp = 50_000;
    // In front of its caster: no shot can reach it but the one it takes.
    let mut fam = at(Fighter::new(Side::Defender, 40), 1, 1);
    fam.actions = [RowActions::default(); ROWS];
    fam.magic.guards = Some(1);
    let f = battle(vec![a, mage, fam]);
    let out = run(&f, 6);
    let shots: Vec<FighterIdx> = out.events.iter().filter(|e| e.actor == 0 && e.kind == K::Shoot).filter_map(|e| e.target).collect();
    assert!(shots.len() >= 2, "{shots:?}");
    assert_eq!(shots[0], 2, "the familiar takes the first: {shots:?}");
    assert!(shots[1..].iter().all(|&t| t == 1), "then the caster: {shots:?}");
}

/// The Halo: its heal brings back the first fighter of its side to fall, at 25% HP, once; the kill
/// is undone.
#[test]
fn the_halo_brings_back_the_first_to_fall() {
    let mut killer = frontline(Side::Attacker, 1, 0);
    killer.speed = 9;
    let mut victim = frontline(Side::Defender, 1, 0);
    victim.hp = 100;
    let mut halo = at(Fighter::new(Side::Defender, 70), 1, 2);
    halo.actions = [row(K::Strike, 1), row(K::Heal, 1), row(K::Heal, 2)];
    halo.magic.revive = 25;
    let f = battle(vec![killer, victim, halo, frontline(Side::Defender, 0, 0)]);
    let out = run(&f, 1);
    let back = out.events.iter().find(|e| !e.entered.is_empty()).expect("a revive");
    assert_eq!((back.actor, back.kind), (2, K::Heal));
    assert_eq!(back.entered[0].unit, 1);
    assert_eq!(back.entered[0].hp, 120 * 25);
    assert_eq!(out.events.iter().filter(|e| !e.entered.is_empty()).count(), 1, "once");
    assert!(out.kills.iter().filter(|k| k.victim == 1).count() <= 1, "its first kill undone");
}

/// A Spellbreaker's hit ends the target's charms and its dispellable promotions' A for the
/// battle.
#[test]
fn a_spellbreakers_hit_dispels() {
    let mut breaker = frontline(Side::Attacker, 1, 0);
    breaker.magic.dispel = true;
    let mut buffed = frontline(Side::Defender, 1, 0);
    buffed.magic.bare = Some(Bare { a_pct: 50, dv_pct: 100, md_pct: 100, speed: -2 });
    let f = battle(vec![breaker, buffed]);
    let mut run = Run::new(&f, false);
    run.charm(1, 5, BattleCharm { damage: 30, ..BattleCharm::default() }, Event { round: 1, pass: 1, actor: 1, kind: K::Spell, spell: None, target: None, hits: vec![], heal: None, knocked: None, note: None, entered: vec![], charmed: vec![] });
    assert_eq!(run.s.dmg_mod[1], 30);
    let before = run.magic_hit_pct(1, 0, K::Strike);
    let speed = run.s.speed[1];
    run.round = 1;
    run.hit(0, 1, K::Strike, false, Extra::Target, 0, &mut crate::rng::Rng::new(1));
    assert!(run.s.mx.dispelled[1]);
    assert_eq!(run.s.dmg_mod[1], 0, "its charm ended");
    assert_eq!(run.s.speed[1], speed - 2);
    assert_eq!(before, 100);
    // Its A halved: 200 / (200 + 400) of 400 / 800, in percent.
    assert_eq!(run.magic_hit_pct(1, 0, K::Strike), 100i64 * 200 * 800 / (400 * 600));
}

/// Contingency's recall: a killing hit takes the fighter out of the battle, even a defender in a
/// city, with no roll.
#[test]
fn a_recall_leaves_in_place_of_the_kill() {
    let mut a = frontline(Side::Attacker, 1, 0);
    a.speed = 9;
    let mut mage = caster(Side::Defender, 1, 0);
    mage.hp = 100;
    mage.magic.recall = true;
    let ground = Ground { city: true, ..Ground::default() };
    let f = Formation::new(Params::default(), ground, [3, 3], vec![a, mage, frontline(Side::Defender, 0, 0)], |_, _| EQ);
    let out = run(&f, 9);
    assert!(matches!(out.fighters[1].fate, Fate::Withdrew { round: 1 }), "{:?}", out.fighters[1]);
    assert!(out.kills.iter().all(|k| k.victim != 1));
}

/// An opening cast (Contingency's strike): the fighter casts its damage spell before round 1.
#[test]
fn an_opening_cast_comes_before_the_first_round() {
    let mut mage = caster(Side::Defender, 1, 2);
    mage.magic.opening_cast = true;
    let f = battle(vec![frontline(Side::Attacker, 1, 0), frontline(Side::Defender, 1, 0), mage]);
    let out = run(&f, 3);
    let first = &out.events[0];
    assert_eq!((first.round, first.pass, first.actor, first.kind, first.spell), (0, 0, 2, K::Spell, Some(1)));
    assert_eq!(out.events.iter().filter(|e| e.round == 0).count(), 1);
}

/// An innate damage spell (a fighter that knows one but has no SPELL action): cast once, round 0,
/// at its own magic in place of the pair's, then never again; its rows are its own.
#[test]
fn an_innate_damage_spell_is_cast_once_as_the_battle_opens() {
    let mut bow = archer(Side::Attacker, 1, 2);
    bow.innate = Some(Innate::Damage(Spell::battle(5, 120, Some(AttackPattern::Single)).at_magic(200)));
    let f = battle(vec![bow, frontline(Side::Attacker, 1, 0), frontline(Side::Defender, 1, 0), archer(Side::Defender, 1, 2)]);
    let out = run(&f, 4);
    let casts: Vec<&Event> = out.events.iter().filter(|e| e.actor == 0 && e.kind == K::Spell).collect();
    assert_eq!(casts.len(), 1, "{:?}", out.events);
    let c = casts[0];
    assert_eq!((c.round, c.pass, c.spell), (0, 0, Some(5)));
    assert_eq!(out.events[0], *c, "the opening's first event");
    // Its magic (200) against the target's magic defence (400), not the pair's magic (400).
    let hit = &c.hits[0];
    assert_eq!(hit.expected, f.expected_magic(0, hit.target as usize, K::Spell, 0, 0, Extra::Target, 120, Some(200)));
    assert!(hit.expected < f.expected_at(0, hit.target as usize, K::Spell, 0, 0, Extra::Target, 120), "{hit:?}");
    // After the opening it shoots, as its rows say.
    assert!(out.events.iter().filter(|e| e.actor == 0 && e.round > 0).all(|e| e.kind == K::Shoot), "{:?}", out.events);
}

/// Both sides' innate damage spells fire at the opening, the faster first.
#[test]
fn both_sides_cast_their_innate_spells_the_faster_first() {
    let innate = Some(Innate::Damage(Spell::battle(5, 100, Some(AttackPattern::Single)).at_magic(300)));
    let mut att = archer(Side::Attacker, 1, 2);
    att.innate = innate;
    att.speed = 2;
    let mut def = archer(Side::Defender, 1, 2);
    def.innate = innate;
    def.speed = 6;
    let f = battle(vec![att, frontline(Side::Attacker, 1, 0), frontline(Side::Defender, 1, 0), def]);
    let out = run(&f, 2);
    let opening: Vec<(FighterIdx, K)> = out.events.iter().filter(|e| e.round == 0).map(|e| (e.actor, e.kind)).collect();
    assert_eq!(opening, [(3, K::Spell), (0, K::Spell)]);
}

/// An innate charm or hex is cast with the casters' charms (round 0, at no action), once.
#[test]
fn an_innate_charm_is_cast_with_the_charms() {
    let mut axe = frontline(Side::Attacker, 1, 0);
    axe.innate = Some(Innate::Charm(9, BattleCharm { whole_side: true, damage: 20, ..BattleCharm::default() }));
    let f = battle(vec![axe, frontline(Side::Attacker, 0, 0), frontline(Side::Defender, 1, 0)]);
    let out = run(&f, 6);
    let opening: Vec<&Event> = out.events.iter().filter(|e| e.round == 0).collect();
    assert_eq!(opening.len(), 1, "{:?}", out.events);
    assert_eq!((opening[0].actor, opening[0].kind, opening[0].spell), (0, K::Spell, Some(9)));
    assert_eq!(opening[0].charmed, [0, 1]);
    assert!(out.events.iter().filter(|e| e.actor == 0 && e.round > 0).all(|e| e.kind == K::Strike), "{:?}", out.events);
}

/// An innate heal heals the most hurt ally as the battle opens; with no ally hurt it does
/// nothing (no event, no draw).
#[test]
fn an_innate_heal_heals_the_most_hurt_ally_or_does_nothing() {
    let mut devout = frontline(Side::Defender, 1, 2);
    devout.innate = Some(Innate::Heal(HealSpell { id: 11, pct: 60, pattern: AttackPattern::Single }));
    let mut scratched = frontline(Side::Defender, 0, 0);
    scratched.hp = 11_000;
    let mut worst = frontline(Side::Defender, 1, 0);
    worst.hp = 5_000;
    let f = battle(vec![frontline(Side::Attacker, 1, 0), scratched.clone(), worst, devout.clone()]);
    let out = run(&f, 8);
    let opening: Vec<&Event> = out.events.iter().filter(|e| e.round == 0).collect();
    assert_eq!(opening.len(), 1, "{:?}", out.events);
    let e = opening[0];
    assert_eq!((e.actor, e.kind, e.spell, e.target), (3, K::Heal, Some(11), Some(2)));
    assert!(e.heal.is_some_and(|h| h.target == 2 && h.amount > 0), "{e:?}");
    assert!(out.fighters[3].healed > 0);
    // Nobody hurt: no event at the opening, and the battle draws as one without the heal.
    let whole = battle(vec![frontline(Side::Attacker, 1, 0), frontline(Side::Defender, 0, 0), devout]);
    let out = run(&whole, 8);
    assert!(out.events.iter().all(|e| e.round > 0), "{:?}", out.events);
    let mut plain = whole.clone();
    plain.fighters[2].innate = None;
    assert_eq!(run(&plain, 8).events, out.events);
}

/// A caster's own spell is unchanged: it has no innate spell, and its casts use the pair's magic.
#[test]
fn a_casters_spells_use_the_pairs_magic() {
    let f = battle(vec![frontline(Side::Attacker, 1, 0), caster(Side::Attacker, 1, 2), frontline(Side::Defender, 1, 0), archer(Side::Defender, 1, 2)]);
    let out = run(&f, 5);
    assert!(out.events.iter().all(|e| e.round > 0), "no opening without charms or innate spells");
    let hit = out.events.iter().find(|e| e.actor == 1 && e.kind == K::Spell).and_then(|e| e.hits.first()).unwrap();
    assert_eq!(hit.expected, f.expected_at(1, hit.target as usize, K::Spell, 1, 1, Extra::Target, 100));
}

/// Crazed: a wild attack goes at the nearest unit of the fighter's own side, as often as its
/// chance says; a fighter alone on its side, and one without the chance, never draws for it.
#[test]
fn a_crazed_fighter_sometimes_hits_the_nearest_of_its_side() {
    let wild = |chance: i32, allies: bool| {
        let mut lunatic = frontline(Side::Attacker, 1, 0);
        lunatic.kit.wild = chance;
        let mut v = vec![lunatic, frontline(Side::Defender, 1, 0)];
        if allies {
            v.push(frontline(Side::Attacker, 0, 0));
            v.push(frontline(Side::Attacker, 1, 2));
        }
        let f = battle(v);
        let (mut own, mut all) = (0, 0);
        for seed in 0..2000 {
            for e in run(&f, seed).events.iter().filter(|e| e.actor == 0 && !e.hits.is_empty() && matches!(e.kind, K::Strike)) {
                all += 1;
                if e.note == Some(Note::Wild) {
                    own += 1;
                    assert_ne!(e.hits[0].target, 1, "at its own side");
                }
            }
        }
        (own, all)
    };
    let (own, all) = wild(20, true);
    assert!((17..=23).contains(&(own * 100 / all)), "{own} of {all}");
    assert_eq!(wild(0, true).0, 0);
    assert_eq!(wild(100, false).0, 0, "alone on its side");
}
