//! Battle squads of a commissioned army (docs/MUSTER.md, section 7; `army/squad.rs`,
//! `engagement/squads.rs`): one squad dealt from its units at each reading, each kind's share of
//! auto-sort's first squad, the freshest and healthiest first; its record; the squad commands'
//! refusal; the defender's rule; the preview and the battle; the units' battle counts; the raid
//! war's count by places; saves. Situations built by hand (`Army::commissioned` set directly).

use std::collections::{BTreeMap, BTreeSet};

use ffh_core::army::{SquadBody, SquadDest, SQUADS_DEALT};
use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::engagement::formation::kind_pick_order;
use ffh_core::engagement::{HitCtx, PreviewInput, Side};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// A duel map, players 0 and 1 at war (both AI), `from` and `to` two flat grassland plots side by
/// side with no feature, improvement or river crossing.
struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
    from: PlotIdx,
    to: PlotIdx,
}

fn world() -> World {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let flat = |g: &Game, p: PlotIdx| {
        let plot = &g.map.plots[p];
        !g.plot_is_water(p)
            && !g.plot_is_peak(p)
            && !g.plot_is_hills(p)
            && plot.units.is_empty()
            && plot.owner.is_none()
            && plot.feature_type.is_none()
            && plot.improvement_type.is_none()
            && g.plot_defense_modifier(p, None, false) == 0
    };
    let (from, to) = g
        .map
        .plot_ids()
        .filter(|&p| flat(&g, p))
        .find_map(|p| {
            let (x, y) = g.map.xy(p);
            let q = g.map.plot_xy(x + 1, y)?;
            (flat(&g, q) && !g.plot_is_river_crossing(p, Some(DirectionType::DIRECTION_EAST))).then_some((p, q))
        })
        .expect("two flat plots side by side");
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    g.map.plots[from].terrain_type = Some(grass);
    g.map.plots[to].terrain_type = Some(grass);
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    for t in [t0, t1] {
        for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
            g.team_set_has_tech(t, d.t::<TechType>(tech), true, None, false, false);
        }
    }
    g.team_declare_war(t0, t1, false, None);
    World { g, p0, p1, from, to }
}

impl World {
    fn units(&mut self, owner: PlayerId, name: &str, at: PlotIdx, n: usize) -> Vec<UnitId> {
        let (x, y) = self.g.map.xy(at);
        let ty = self.g.d.t::<UnitType>(name);
        let us = (0..n).map(|_| self.g.player_init_unit(owner, ty, x, y, None, None)).collect();
        self.g.player_army_sync(owner);
        us
    }

    /// An army of `spec` (unit type, count) of `owner` on `at`, commissioned when `commissioned`.
    fn army(&mut self, owner: PlayerId, at: PlotIdx, spec: &[(&str, usize)], commissioned: bool) -> (ArmyId, Vec<UnitId>) {
        let mut all = Vec::new();
        for &(name, n) in spec {
            all.extend(self.units(owner, name, at, n));
        }
        let a = self.g.army_form(owner, &all).expect("an army");
        self.commission(a, commissioned);
        (a, all)
    }

    fn commission(&mut self, a: ArmyId, on: bool) {
        self.g.armies[a].commissioned = on;
        let owner = self.g.armies[a].owner;
        self.g.player_army_sync(owner);
    }

    /// The units of army `a`'s squads on `at`, each squad in cell order.
    fn squads_of(&self, a: ArmyId, at: PlotIdx) -> Vec<Vec<UnitId>> {
        let p = self.g.armies[a].owner;
        self.g.squad_layouts_at(p, at).into_iter().filter(|l| l.body == SquadBody::Army(a)).map(|l| l.units().into_iter().map(|(u, _)| u).collect()).collect()
    }

    /// The squad dealt for commissioned army `a` on `at` now.
    fn dealt(&self, a: ArmyId, at: PlotIdx) -> Vec<UnitId> {
        let sq = self.squads_of(a, at);
        assert_eq!(sq.len(), 1, "a commissioned army has one squad: {sq:?}");
        sq.into_iter().next().unwrap()
    }

    fn places(&self, units: &[UnitId]) -> i32 {
        units.iter().map(|&u| self.g.unit_squad_places(u)).sum()
    }

    /// Unit `u`'s class in auto-sort's order (guards first, then the kinds' order).
    fn class(&self, u: UnitId) -> (bool, i32) {
        let kind = self.g.unit_engage_kind(u);
        let guard = matches!(kind, ActionKind::Strike | ActionKind::Charge);
        (!guard, kind_pick_order(kind, self.g.unit_engage_anti_flank(u)))
    }

    fn classes(&self, units: &[UnitId]) -> BTreeMap<(bool, i32), usize> {
        let mut out = BTreeMap::new();
        for &u in units {
            *out.entry(self.class(u)).or_insert(0) += 1;
        }
        out
    }

    fn fought(&mut self, units: &[UnitId]) {
        for &u in units {
            self.g.unit_note_battle(u);
        }
    }
}

/// A large unit type that serves in armies (the first in the data).
fn large_unit(g: &Game) -> &'static str {
    let d = g.d;
    let t = d.units.keys().find(|&t| d.units[t].large && g.unit_type_is_army_unit(t)).expect("a large army unit");
    d.type_name(t)
}

const MIXED: &[(&str, usize)] = &[("UNIT_AXEMAN", 4), ("UNIT_ARCHER", 4), ("UNIT_HORSEMAN", 2), ("UNIT_WARRIOR", 2)];

/// A commissioned army of 12 mixed units has one squad of 5 places with a guard in its front row;
/// its other units stand in none. The squad's share of each kind is auto-sort's first squad's.
#[test]
fn one_squad_is_dealt_with_auto_sorts_share() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, MIXED, false);
    // The same army auto-sorted, in a copy of the game.
    let mut g2 = Game::load(w.g.d, &w.g.save()).expect("a save of this build");
    g2.squad_auto_sort_body(p0, from, SquadBody::Army(a)).expect("sorted");
    let first: Vec<UnitId> = g2.squad_layouts_at(p0, from).into_iter().find(|l| l.body == SquadBody::Army(a)).expect("its squads").units().into_iter().map(|(u, _)| u).collect();
    w.commission(a, true);
    let layouts = w.g.squad_layouts_at(p0, from);
    assert_eq!(layouts.len(), 1, "{layouts:?}");
    let l = &layouts[0];
    assert_eq!((l.body, l.hand_set), (SquadBody::Army(a), false));
    let dealt: Vec<UnitId> = l.units().into_iter().map(|(u, _)| u).collect();
    assert_eq!(w.places(&dealt), 5);
    let axemen = &all[..4];
    assert!(l.units().iter().any(|&(u, c)| axemen.contains(&u) && c / 3 == 0), "a guard in front: {:?}", l.units());
    // Each kind's share of auto-sort's first squad (here 4 of its 12 places), the place left
    // over to the freshest unit.
    let (mine, theirs) = (w.classes(&dealt), w.classes(&first));
    assert!(theirs.iter().all(|(c, &n)| mine.get(c).copied().unwrap_or(0) >= n), "{mine:?} {theirs:?}");
    assert_eq!(mine.values().sum::<usize>() - theirs.values().sum::<usize>(), 5 - first.len(), "{mine:?} {theirs:?}");
    // After the sync: the dealt units hold the record, the others nothing.
    let record = l.squad.expect("the record");
    assert!(w.g.squads[record].dealt && !w.g.squads[record].hand_set);
    for &u in &all {
        assert_eq!(w.g.units[u].squad, dealt.contains(&u).then_some(record), "{u:?}");
    }
    // Only the army's units of this battle are dealt.
    let some: Vec<UnitId> = all[4..].to_vec();
    let among = w.g.squad_layouts_among(p0, from, Some(&some));
    assert_eq!(among.len(), 1);
    assert!(among[0].units().iter().all(|(u, _)| some.contains(u)));
}

/// Four deals of a 20-place army, each counting a battle for its squad, use every unit once.
#[test]
fn four_deals_use_every_unit_once() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, &[("UNIT_AXEMAN", 8), ("UNIT_ARCHER", 8), ("UNIT_HORSEMAN", 4)], true);
    let mut seen: BTreeSet<UnitId> = BTreeSet::new();
    for _ in 0..4 {
        let d = w.dealt(a, from);
        assert_eq!(w.places(&d), 5);
        for &u in &d {
            assert!(seen.insert(u), "{u:?} dealt twice");
        }
        w.fought(&d);
    }
    assert_eq!(seen.len(), all.len());
}

/// Among equally fresh units the healthiest are dealt; a unit that fought is dealt after them.
#[test]
fn the_healthiest_are_dealt() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, &[("UNIT_AXEMAN", 10)], true);
    for (i, &u) in all.iter().enumerate() {
        w.g.units[u].damage = (10 - i as i32) * 5;
    }
    let d: BTreeSet<UnitId> = w.dealt(a, from).into_iter().collect();
    assert_eq!(d, all[5..].iter().copied().collect());
    // The healthiest has fought: the next healthiest takes its place.
    w.fought(&[all[9]]);
    let d: BTreeSet<UnitId> = w.dealt(a, from).into_iter().collect();
    assert_eq!(d, all[4..9].iter().copied().collect());
}

/// Large units fill two places: two of four large units are dealt, then the other two.
#[test]
fn large_units_fill_two_places() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, &[(large_unit(&w.g), 4), ("UNIT_WARRIOR", 1)], true);
    assert_eq!(w.places(&all[..4]), 8, "large units are large");
    let first = w.dealt(a, from);
    assert!(w.places(&first) <= 5);
    assert_eq!(first.iter().filter(|u| all[..4].contains(u)).count(), 2, "{first:?}");
    w.fought(&first);
    let second = w.dealt(a, from);
    assert!(w.places(&second) <= 5);
    let golems: BTreeSet<UnitId> = first.iter().chain(&second).copied().filter(|u| all[..4].contains(u)).collect();
    assert_eq!(golems.len(), 4, "the other two large units");
}

fn military_state(w: &mut World) {
    let civic = w.g.d.t::<CivicType>("CIVIC_MILITARY_STATE");
    let option = w.g.d.civics[civic].civic_option_type.unwrap();
    w.g.player_set_civics(w.p0, option, Some(civic));
    w.g.player_army_sync(w.p0);
    assert!(w.g.player_commission_civic(w.p0).is_some());
}

/// Heroes keep their own orders even when they arrive beside an army. Either a front-line
/// soldier or one outside the current deal can be assigned and arranged by hand.
#[test]
fn gilden_and_his_escorts_stand_apart_from_the_automatic_army() {
    let mut w = world();
    let (p, at) = (w.p0, w.from);
    let (a, soldiers) = w.army(p, at, &[("UNIT_WARRIOR", 7)], false);
    military_state(&mut w);
    assert!(w.g.army_squads_dealt(a));
    let hero = w.units(p, "UNIT_GILDEN", at, 1)[0];
    let s = w.g.units[hero].squad.unwrap();
    let dest = SquadDest::Squad(s);
    assert!(w.g.squads[s].hand_set && !w.g.squads[s].dealt);
    assert!(!w.dealt(a, at).contains(&hero));
    let first = w.dealt(a, at)[0];
    let other = *soldiers.iter().find(|&&u| w.g.units[u].squad.is_none()).unwrap();
    w.g.squad_move(p, hero, dest, Some(7)).unwrap();
    w.g.squad_move(p, first, dest, Some(0)).unwrap();
    w.g.squad_move_check(p, other, dest, Some(1)).unwrap();
    w.g.squad_move(p, other, dest, Some(1)).unwrap();
    w.g.squad_move(p, other, dest, Some(0)).unwrap();
    assert_eq!(w.g.units[first].squad_cell, 1);
    assert_eq!(w.g.units[other].squad_cell, 0);
    assert!(w.g.squad_set_auto(p, s).is_err());
    assert!(w.g.squad_auto_sort(p, &[s]).is_err());
    assert_eq!(w.g.army_units(a), soldiers);
    let mut everyone = soldiers.clone();
    everyone.push(hero);
    for _ in 0..3 {
        let dealt = w.dealt(a, at);
        assert_eq!(dealt.len(), 5);
        assert!([hero, first, other].iter().all(|u| !dealt.contains(u)));
        w.fought(&dealt);
        w.g.player_army_sync(p);
        let field = w.g.engage_field_squads(at, &everyone, Side::Defender, &HitCtx::at(at));
        assert_eq!(field.len(), 2);
        assert_eq!(w.g.engage_field_squad_battles(&field, &everyone), 2, "no double counting the escorts");
        let own = field.iter().find(|l| l.squad == Some(s)).unwrap();
        assert_eq!(own.units(), [other, first, hero]);
        assert_eq!(w.g.units[hero].squad_cell, 7);
    }
    let mut loaded = Game::load(w.g.d, &w.g.save()).unwrap();
    loaded.player_army_sync(p);
    assert_eq!(loaded.squad_layouts_at(p, at), w.g.squad_layouts_at(p, at));
    w.g.squad_move(p, first, SquadDest::New, None).unwrap();
    assert_eq!(w.g.units[first].army, Some(a));
    assert!(w.dealt(a, at).contains(&first));
    assert!(w.g.squad_move(p, first, SquadDest::New, None).is_err(), "no free-standing manual escort");
    assert_eq!(w.g.units[other].squad, Some(s));
    w.g.unit_kill(hero, false, None);
    w.g.player_army_sync(p);
    assert!(!w.g.squads.contains(s));
    assert!(w.dealt(a, at).contains(&other));
}

/// A real attack uses the cells shown in the preview, even when an army on the
/// same tile could have supplied a stronger automatic line.
#[test]
fn gildens_companions_fight_in_the_chosen_cells() {
    let mut w = world();
    let (p, enemy, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p].human = true;
    let (_, troops) = w.army(p, from, &[("UNIT_AXEMAN", 6), ("UNIT_ARCHER", 2)], false);
    military_state(&mut w);
    let hero = w.units(p, "UNIT_GILDEN", from, 1)[0];
    let s = w.g.units[hero].squad.unwrap();
    w.units(enemy, "UNIT_WARRIOR", to, 3);
    let party = [(hero, 7), (troops[0], 0), (troops[1], 2)];
    for (u, cell) in party {
        w.g.squad_move(p, u, SquadDest::Squad(s), Some(cell)).unwrap();
    }
    let mut input = PreviewInput::new(p, from, to);
    input.squad = Some(s);
    let pv = w.g.engage_preview(&input).unwrap();
    assert_eq!(pv.squads.len(), 2);
    assert_eq!(pv.squads[pv.squad].squad, Some(s));
    let expected = BTreeMap::from(party);
    assert_eq!(pv.formation.iter().map(|f| (f.unit, 3 * f.row + f.lane)).collect::<BTreeMap<_, _>>(), expected);
    let before = w.g.battle_report_next;
    let grp = w.g.units[hero].group.unwrap();
    for &(u, _) in &party[1..] {
        w.g.unit_join_group(u, Some(grp), true);
    }
    let (x, y) = w.g.map.xy(to);
    w.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, Some(s)).expect("hero attack");
    let report = w.g.battle_reports.iter().find(|r| r.id >= before).unwrap();
    let log = report.log.as_ref().unwrap();
    let fought: BTreeMap<_, _> = log.fighters.iter().filter(|f| f.side == Side::Attacker)
        .filter_map(|f| f.place.map(|(lane, row)| (f.unit, 3 * row + lane))).collect();
    assert_eq!(fought, expected);
}

/// Ordinary move orders and the battle plan agree about the selected force,
/// even when another force on the same tile would win the default ranking.
#[test]
fn quick_attacks_use_the_selected_army_or_hero() {
    for send_hero in [false, true] {
        let mut w = world();
        let (p, enemy, from, to) = (w.p0, w.p1, w.from, w.to);
        w.g.players[p].human = true;
        let (army, soldiers) = w.army(p, from, &[("UNIT_AXEMAN", if send_hero { 6 } else { 2 })], false);
        military_state(&mut w);
        let hero = w.units(p, "UNIT_GILDEN", from, 1)[0];
        let escort = soldiers[0];
        let sid = w.g.units[hero].squad.unwrap();
        w.g.squad_move(p, escort, SquadDest::Squad(sid), Some(0)).unwrap();
        w.units(enemy, "UNIT_WARRIOR", to, 3);
        let party = w.g.units[hero].group.unwrap();
        w.g.unit_join_group(escort, Some(party), true);
        w.g.player_army_sync(p);
        assert_eq!(w.g.units[soldiers[1]].army, Some(army));
        let expected = if send_hero { vec![hero, escort] } else { vec![soldiers[1]] };
        let pv = w.g.engage_preview(&PreviewInput::new(p, from, to)).unwrap();
        assert!(pv.formation.iter().all(|place| !expected.contains(&place.unit)), "the default must be the other force");
        let group = w.g.units[expected[0]].group.unwrap();
        let (x, y) = w.g.map.xy(to);
        let before = w.g.battle_report_next;
        w.g.groups[group].last_plot_visible = true;
        assert!(w.g.group_attack(group, x, y, MOVE_DIRECT_ATTACK).0);
        let report = w.g.battle_reports.iter().find(|r| r.id >= before).unwrap();
        let log = report.log.as_ref().unwrap();
        let fighters: BTreeSet<_> = log.fighters.iter().filter(|f| f.side == Side::Attacker && f.place.is_some()).map(|f| f.unit).collect();
        assert_eq!(fighters, expected.into_iter().collect());
    }
}

/// Under Military State only an army's squads are the game's. A garrison's and a plain group's
/// start Auto and can be arranged by hand, as without the civic.
#[test]
fn under_military_state_only_an_armys_squads_are_automatic() {
    let mut w = world();
    let (p, at) = (w.p0, w.from);
    let (x, y) = w.g.map.xy(at);
    w.g.player_init_city(p, x, y, true, true);
    let (army, soldiers) = w.army(p, at, &[("UNIT_AXEMAN", 3)], false);
    military_state(&mut w);
    assert!(w.g.army_squads_dealt(army));
    let members = w.units(p, "UNIT_WARRIOR", at, 3);
    let (group, free) = w.army(p, at, &[("UNIT_ARCHER", 2)], false);
    assert!(!w.g.army_squads_dealt(group));
    for of in [&members, &free] {
        let old = w.g.units[of[0]].squad.unwrap();
        assert!(!w.g.squads[old].hand_set && !w.g.squads[old].dealt, "Auto until arranged");
        w.g.squad_move(p, of[0], SquadDest::Squad(old), Some(8)).unwrap();
        assert!(w.g.squads[old].hand_set);
        w.g.squad_move(p, of[0], SquadDest::New, None).unwrap();
        let own = w.g.units[of[0]].squad.unwrap();
        assert_ne!(own, old);
        // The hand-set squads last through a sync and a save.
        let loaded = Game::load(w.g.d, &w.g.save()).unwrap();
        assert_eq!(loaded.squad_layouts_at(p, at), w.g.squad_layouts_at(p, at));
        assert!(loaded.squads[old].hand_set && loaded.squads[own].hand_set);
        w.g.squad_auto_sort(p, &[old, own]).unwrap();
        assert!(!w.g.squads[w.g.units[of[0]].squad.unwrap()].hand_set);
    }
    // The army's soldiers take no such order, and no other soldier enters its squad.
    let record = soldiers.iter().find_map(|&u| w.g.units[u].squad).unwrap();
    let plain = w.g.units[free[0]].squad.unwrap();
    assert!(w.g.squad_move(p, soldiers[0], SquadDest::New, None).is_err());
    assert!(w.g.squad_move(p, soldiers[0], SquadDest::Squad(plain), None).is_err());
    assert!(w.g.squad_move(p, free[0], SquadDest::Squad(record), None).is_err());
    assert!(w.g.squad_set_auto(p, record).is_err());
    // The civic's end changes nothing for the group.
    w.g.squad_move(p, free[0], SquadDest::Squad(plain), Some(8)).unwrap();
    let civic = w.g.player_commission_civic(p).unwrap();
    w.g.player_set_civics(p, w.g.d.civics[civic].civic_option_type.unwrap(), None);
    w.g.player_army_sync(p);
    assert_eq!((w.g.units[free[0]].squad, w.g.units[free[0]].squad_cell), (Some(plain), 8));
}

/// A hero takes companions from any body on the tile, under the civic too; each goes back to its
/// own body when the hero marches away.
#[test]
fn a_hero_takes_companions_from_a_garrison_and_a_group() {
    let mut w = world();
    let (p, at) = (w.p0, w.from);
    let (x, y) = w.g.map.xy(at);
    w.g.player_init_city(p, x, y, true, true);
    military_state(&mut w);
    let members = w.units(p, "UNIT_WARRIOR", at, 3);
    let (_, free) = w.army(p, at, &[("UNIT_ARCHER", 2)], false);
    let hero = w.units(p, "UNIT_GILDEN", at, 1)[0];
    let second = w.units(p, "UNIT_DONAL", at, 1)[0];
    let s = w.g.units[hero].squad.unwrap();
    let t = w.g.units[second].squad.unwrap();
    assert_ne!(s, t);
    for u in [members[0], free[0]] {
        w.g.squad_move(p, u, SquadDest::Squad(s), None).unwrap();
        assert_eq!(w.g.units[u].squad, Some(s));
    }
    assert_eq!(w.g.unit_garrison_city(members[0]), w.g.map.plots[at].plot_city);
    w.g.squad_move(p, members[0], SquadDest::Squad(t), None).unwrap();
    let (x, y) = w.g.map.xy(w.to);
    w.g.unit_set_xy(second, x, y, false);
    w.g.player_army_sync(p);
    assert_ne!(w.g.units[members[0]].squad, Some(t));
    assert!(w.g.squad_move(p, members[0], SquadDest::Squad(w.g.units[second].squad.unwrap()), None).is_err());
    assert_eq!(w.g.units[free[0]].squad, Some(s));
}

#[test]
fn a_hero_squad_respects_places_ownership_and_the_grid() {
    let mut w = world();
    let (p, at) = (w.p0, w.from);
    military_state(&mut w);
    let hero = w.units(p, "UNIT_GILDEN", at, 1)[0];
    let s = w.g.units[hero].squad.unwrap();
    let dest = SquadDest::Squad(s);
    let large = w.units(p, large_unit(&w.g), at, 1)[0];
    let soldiers = w.units(p, "UNIT_WARRIOR", at, 3);
    let worker = w.units(p, "UNIT_WORKER", at, 1)[0];
    w.g.squad_move(p, hero, dest, Some(7)).unwrap();
    assert!(w.g.squad_move(p, large, dest, Some(2)).is_err(), "no wrapping a row");
    assert!(w.g.squad_move(p, worker, dest, None).is_err());
    assert!(w.g.squad_move(w.p1, soldiers[0], dest, None).is_err());
    w.g.squad_move(p, large, dest, Some(0)).unwrap();
    w.g.squad_move(p, soldiers[0], dest, Some(2)).unwrap();
    w.g.squad_move(p, soldiers[1], dest, Some(4)).unwrap();
    let before = w.g.save();
    for cell in [None, Some(1), Some(5), Some(7), Some(9)] {
        let reason = w.g.squad_move_check(p, soldiers[2], dest, cell).unwrap_err();
        assert_eq!(w.g.squad_move(p, soldiers[2], dest, cell), Err(reason));
    }
    assert_eq!(w.g.save(), before, "refusal cannot transfer or reshuffle a soldier");
}

/// As a defender beside a squad that has not fought, a dealt squad whose units fought waits: the
/// garrison's squad fights first.
#[test]
fn a_fresh_garrison_squad_defends_before_a_dealt_squad_that_fought() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p1].human = true;
    let (x, y) = w.g.map.xy(to);
    w.g.player_init_city(p1, x, y, true, true);
    let warriors = w.units(p1, "UNIT_WARRIOR", to, 2);
    assert!(matches!(w.g.unit_squad_body(warriors[0]), SquadBody::Garrison(_)));
    let (_, army) = w.army(p1, to, &[("UNIT_AXEMAN", 6)], true);
    w.fought(&army);
    let x1 = w.units(p0, "UNIT_WARRIOR", from, 1);
    let before = w.g.battle_report_next;
    let grp = w.g.units[x1[0]].group.expect("a group");
    w.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, None).expect("an attack");
    let r = w.g.battle_reports.iter().find(|r| r.id >= before).expect("a battle");
    let log = r.log.as_ref().expect("a human's battle is logged");
    let defenders: Vec<UnitId> = log.fighters.iter().filter(|f| f.side == Side::Defender && f.place.is_some()).map(|f| f.unit).collect();
    assert!(!defenders.is_empty() && defenders.iter().all(|u| warriors.contains(u)), "{defenders:?}");
}

/// `engage_field_squads` fields the dealt squad and forms no loose squads of the army's reserve.
#[test]
fn the_reserve_forms_no_squads_in_a_battle() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, MIXED, true);
    let squads = w.g.engage_field_squads(from, &all, Side::Defender, &HitCtx::at(from));
    assert_eq!(squads.len(), 1, "{squads:?}");
    assert_eq!(squads[0].body, SquadBody::Army(a));
    assert_eq!(w.places(&squads[0].units()), 5);
    // Its count in the defender's rule: its unit that fought most.
    let one = squads[0].units()[0];
    w.fought(&[one, one]);
    let squads = w.g.engage_field_squads(from, &all, Side::Defender, &HitCtx::at(from));
    assert!(!squads[0].units().contains(&one));
    w.fought(&squads[0].units()[..1]);
    assert_eq!(w.g.engage_squad_fought(&squads[0]), 1);
    // A sally's battles against it: its places / 5 squads.
    assert_eq!(w.g.engage_field_squad_battles(&squads, &all), 3);
}

/// The attack preview shows the squad the battle then fights, and after the battle the next deal
/// takes the units that have not fought.
#[test]
fn the_preview_and_the_battle_agree() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p0].human = true;
    let (a, _) = w.army(p0, from, &[("UNIT_AXEMAN", 6), ("UNIT_ARCHER", 4)], true);
    w.units(p1, "UNIT_WARRIOR", to, 3);
    let pv = w.g.engage_preview(&PreviewInput::new(p0, from, to)).expect("a preview");
    let planned: BTreeSet<UnitId> = pv.formation.iter().map(|p| p.unit).collect();
    let dealt: BTreeSet<UnitId> = w.dealt(a, from).into_iter().collect();
    assert_eq!(planned, dealt);
    assert_eq!(pv.squads.len(), 1);
    let before = w.g.battle_report_next;
    let grp = w.g.armies[a].group.expect("its group");
    let (x, y) = w.g.map.xy(to);
    w.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, pv.squads[pv.squad].squad).expect("the attack");
    let r = w.g.battle_reports.iter().find(|r| r.id >= before).expect("an engagement");
    let log = r.log.as_ref().expect("a human's battle is logged");
    let fought: BTreeSet<UnitId> = log.fighters.iter().filter(|f| f.side == Side::Attacker && f.place.is_some()).map(|f| f.unit).collect();
    assert_eq!(fought, planned);
    // Each unit that fought counts it; the next deal takes the others.
    let alive: Vec<UnitId> = fought.iter().copied().filter(|&u| w.g.units.contains(u)).collect();
    assert!(alive.iter().all(|&u| w.g.unit_fought_this_turn(u) == 1));
    if w.g.armies.contains(a) {
        let at = w.g.army_plot(a).expect("on the map");
        let next = w.dealt(a, at);
        assert!(next.iter().all(|u| !fought.contains(u)), "{next:?}");
    }
}

/// The squad commands refuse a commissioned army's squad and units; auto-sort's bodies never list
/// it.
#[test]
fn the_squad_commands_refuse() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, MIXED, true);
    let record = w.g.units[w.dealt(a, from)[0]].squad.expect("the record");
    let (_, other) = w.army(p0, from, &[("UNIT_WARRIOR", 2)], false);
    assert_eq!(w.g.squad_move(p0, all[0], SquadDest::New, None), Err(SQUADS_DEALT));
    assert_eq!(w.g.squad_move(p0, other[0], SquadDest::Squad(record), None), Err(SQUADS_DEALT));
    assert_eq!(w.g.squad_set_auto(p0, record), Err(SQUADS_DEALT));
    let theirs = w.g.units[other[0]].squad.expect("a squad");
    assert_eq!(w.g.squad_auto_sort(p0, &[theirs, record]), Err(SQUADS_DEALT));
    assert!(w.g.squad_bodies_to_sort(p0).iter().all(|&(_, b)| b != SquadBody::Army(a)));
    // Joining the army stays possible.
    w.g.squad_rehome(p0, other[0], SquadBody::Army(a)).expect("a join");
    assert_eq!(w.g.units[other[0]].army, Some(a));
}

/// Commissioning removes the army's squads; taking the commission back gives it ordinary squads
/// at the next sync, and its record is gone.
#[test]
fn commissioning_and_decommissioning_resquad() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, MIXED, false);
    let old: Vec<SquadId> = w.g.squad_layouts_at(p0, from).iter().filter_map(|l| l.squad).collect();
    assert!(old.len() >= 3);
    w.commission(a, true);
    assert!(old.iter().all(|&s| !w.g.squads.contains(s)), "its old squads go");
    let of: Vec<SquadId> = w.g.squads.iter().filter(|(_, s)| s.body == SquadBody::Army(a)).map(|(id, _)| id).collect();
    assert_eq!(of.len(), 1);
    assert!(w.g.squads[of[0]].dealt);
    w.commission(a, false);
    assert!(!w.g.squads.contains(of[0]), "the record goes with the commission");
    let sq = w.squads_of(a, from);
    assert!(sq.len() >= 3);
    assert_eq!(sq.iter().map(|s| s.len()).sum::<usize>(), all.len());
    for &u in &all {
        let s = w.g.units[u].squad.expect("in a squad");
        assert!(!w.g.squads[s].dealt && w.g.squads[s].body == SquadBody::Army(a));
    }
}

/// A unit's battles count for its game turn only.
#[test]
fn battle_counts_reset_with_the_game_turn() {
    let mut w = world();
    let u = w.units(w.p0, "UNIT_WARRIOR", w.from, 1)[0];
    assert_eq!(w.g.unit_fought_this_turn(u), 0);
    w.fought(&[u, u]);
    assert_eq!(w.g.unit_fought_this_turn(u), 2);
    let t = w.g.game_turn();
    w.g.set_game_turn(t + 1);
    assert_eq!(w.g.unit_fought_this_turn(u), 0);
    w.fought(&[u]);
    assert_eq!(w.g.unit_fought_this_turn(u), 1);
}

/// A raid war counts a commissioned army's units by their places: three large units (large) are two
/// squads, one when they count as units.
#[test]
fn the_raid_war_counts_places() {
    let mut w = world();
    let (p0, p1, to) = (w.p0, w.p1, w.to);
    w.g.map.plots[to].owner = Some(p1);
    let (a, _) = w.army(p0, to, &[(large_unit(&w.g), 3)], false);
    let (t0, t1) = (w.g.players[p0].team, w.g.players[p1].team);
    assert_eq!(w.g.team_raid_squads_abroad(t0, t1), 1);
    w.commission(a, true);
    assert_eq!(w.g.team_raid_squads_abroad(t0, t1), 2);
}

/// Saved and loaded: the record, the units' battle counts and the deal.
#[test]
fn a_save_keeps_the_deal() {
    let mut w = world();
    let (p0, from) = (w.p0, w.from);
    let (a, all) = w.army(p0, from, MIXED, true);
    let d = w.dealt(a, from);
    w.fought(&d);
    w.g.player_army_sync(p0);
    let g2 = Game::load(w.g.d, &w.g.save()).expect("a save of this build");
    assert_eq!(g2.squad_layouts_at(p0, from), w.g.squad_layouts_at(p0, from));
    for &u in &all {
        assert_eq!((g2.units[u].fought_turn, g2.units[u].fought, g2.units[u].squad), (w.g.units[u].fought_turn, w.g.units[u].fought, w.g.units[u].squad));
    }
    assert_eq!(g2.squads.iter().filter(|(_, s)| s.dealt).count(), 1);
    assert!(g2.armies[a].commissioned);
}
