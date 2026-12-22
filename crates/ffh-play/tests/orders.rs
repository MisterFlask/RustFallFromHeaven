//! Orders to a selection of several armies, groups and units (docs/ARMIES.md, "Orders to several"):
//! each party goes itself and stays what it was, one attack order is one battle, and merging never
//! ends an army.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::command::{self, Command, Ctx, EngageBy, Plan};
use ffh_play::json::Json;
use ffh_play::selection;
use ffh_play::view::{self, Viewer};

const H: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

struct World {
    g: Game,
    at: (i32, i32),
    /// Three land plots without units next to `at`.
    next: Vec<(i32, i32)>,
}

impl World {
    fn units(&mut self, what: &str, n: usize) -> Vec<UnitId> {
        let t = self.g.d.t::<UnitType>(what);
        (0..n).map(|_| self.g.player_init_unit(H, t, self.at.0, self.at.1, None, None)).collect()
    }

    /// A group of `n` warriors on `at`.
    fn group(&mut self, n: usize) -> ArmyId {
        let ids = self.units("UNIT_WARRIOR", n);
        let a = self.g.army_form(H, &ids).expect("a group");
        self.g.player_army_sync(H);
        a
    }

    /// An army of `n` warriors on `at`.
    fn army(&mut self, n: usize) -> ArmyId {
        let a = self.group(n);
        self.g.army_commission(H, a).expect("an army");
        a
    }

    /// A hero who stands alone.
    fn hero(&mut self) -> UnitId {
        let u = self.units("UNIT_WARRIOR", 1)[0];
        let hero = self.g.d.t::<PromotionType>("PROMOTION_HERO");
        self.g.unit_set_has_promotion(u, hero, true);
        self.g.unit_join_group(u, None, false);
        self.g.player_army_sync(H);
        assert!(self.g.unit_army_domain(u).is_none(), "heroes serve in no army");
        u
    }

    fn all(&self, armies: &[ArmyId]) -> Vec<UnitId> {
        armies.iter().flat_map(|&a| self.g.army_units(a)).collect()
    }

    fn run(&mut self, cmd: &Command) {
        match command::validate(&self.g, H, cmd, &Ctx { events: &[] }) {
            Ok(Plan::Apply(a)) => {
                command::apply(&mut self.g, H, &a);
                self.g.player_army_sync(H);
            }
            other => panic!("{cmd:?}: {other:?}"),
        }
    }

    fn go(&mut self, units: &[UnitId], to: (i32, i32)) {
        self.run(&Command::Move { units: units.to_vec(), x: to.0, y: to.1, append: false, declare_war: None, confirm_end_siege: false });
    }

    fn place(&self, u: UnitId) -> (i32, i32) {
        (self.g.units[u].x, self.g.units[u].y)
    }

    fn is_army(&self, a: ArmyId, n: usize) -> bool {
        self.g.armies.contains(a) && self.g.armies[a].commissioned && self.g.army_units(a).len() == n
    }

    fn is_group(&self, a: ArmyId, n: usize) -> bool {
        self.g.armies.contains(a) && !self.g.armies[a].commissioned && self.g.army_units(a).len() == n
    }

    /// `n` enemy units `what` on `at`, at war with the human.
    fn foes(&mut self, what: &str, at: (i32, i32), n: usize) {
        let (us, them) = (self.g.players[H].team, self.g.players[FOE].team);
        self.g.team_meet(us, them, false);
        self.g.team_declare_war(us, them, false, None);
        let t = self.g.d.t::<UnitType>(what);
        for _ in 0..n {
            self.g.player_init_unit(FOE, t, at.0, at.1, None, None);
        }
    }

    fn foes_left(&self, at: (i32, i32)) -> usize {
        self.g.players[FOE].units.iter().filter(|&&u| (self.g.units[u].x, self.g.units[u].y) == at).count()
    }

    fn actions(&self, units: &[UnitId], action: &str) -> Vec<Json> {
        let acts = view::units::actions(&Viewer::new(&self.g, H, false), units);
        acts.into_iter().filter(|j| j.get("army").and_then(Json::as_str) == Some(action)).collect()
    }

    fn press(&mut self, a: &Json) {
        let cmd = Command::from_json(self.g.d, a.get("cmd").expect("a command")).expect("decodes");
        self.run(&cmd);
    }
}

/// A duel map under Military State with the starting units gone, on open land with room to move.
fn world() -> World {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let u = g.players[H].units[0];
    let (x, y) = (g.units[u].x, g.units[u].y);
    for p in [H, FOE] {
        for u in g.players[p].units.clone() {
            g.unit_kill(u, false, None);
        }
    }
    let ms = d.t::<CivicType>("CIVIC_MILITARY_STATE");
    if let Some(tech) = d.civics[ms].tech_prereq {
        let t = g.players[H].team;
        g.team_set_has_tech(t, tech, true, Some(H), false, false);
    }
    g.player_set_civics(H, d.civics[ms].civic_option_type.unwrap(), Some(ms));
    let free = |g: &Game, (x, y): (i32, i32)| {
        g.map.plot_xy(x, y).is_some_and(|q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none() && g.map.plots[q].units.is_empty())
    };
    let ring = |(x, y): (i32, i32)| (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy))).filter(move |&p| p != (x, y));
    let (at, next) = (0..=4)
        .flat_map(|r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (x + dx, y + dy))))
        .filter(|&p| free(&g, p))
        .find_map(|p| {
            let next: Vec<_> = ring(p).filter(|&q| free(&g, q)).collect();
            (next.len() >= 3).then_some((p, next))
        })
        .expect("open land near the start");
    World { g, at, next }
}

#[test]
fn an_army_and_a_group_ordered_together_arrive_as_they_were() {
    let mut w = world();
    let (army, group) = (w.army(6), w.group(4));
    let units = w.all(&[army, group]);
    w.go(&units, w.next[0]);
    assert!(w.is_army(army, 6) && w.is_group(group, 4));
    assert!(units.iter().all(|&u| w.place(u) == w.next[0]), "all went");
    ffh_harness::check::check(&w.g);
}

#[test]
fn two_armies_ordered_together_stay_two() {
    let mut w = world();
    let (a, b) = (w.army(6), w.army(3));
    let units = w.all(&[a, b]);
    w.go(&units, w.next[0]);
    assert!(w.is_army(a, 6) && w.is_army(b, 3));
}

#[test]
fn some_of_a_group_leave_as_a_group_of_their_own_beside_the_army() {
    let mut w = world();
    let (army, group) = (w.army(6), w.group(4));
    let some = w.g.army_units(group)[..2].to_vec();
    let mut units = w.g.army_units(army);
    units.extend(&some);
    w.go(&units, w.next[0]);
    assert!(w.is_army(army, 6), "the squad did not join the army");
    assert!(w.is_group(group, 2), "the others stay a group");
    let own = w.g.units[some[0]].army.expect("a group of their own");
    assert!(own != group && own != army && w.is_group(own, 2));
    assert!(w.g.army_units(group).iter().all(|&u| w.place(u) == w.at));
}

#[test]
fn a_hero_selected_with_an_army_goes_with_it() {
    let mut w = world();
    let (group, army) = (w.group(3), w.army(5));
    let hero = w.hero();
    let mut units = vec![hero];
    units.extend(w.all(&[group, army]));
    w.go(&units, w.next[0]);
    assert!(w.is_army(army, 5) && w.is_group(group, 3));
    assert_eq!(w.place(hero), w.next[0]);
    assert_eq!(w.g.units[hero].group, w.g.armies[army].group, "the hero moves with the army");
}

#[test]
fn every_order_goes_to_each_of_them() {
    let mut w = world();
    let (army, group) = (w.army(6), w.group(4));
    let units = w.all(&[army, group]);
    w.run(&Command::Mission {
        units: units.clone(),
        mission: MissionType::MISSION_FORTIFY,
        data1: -1,
        data2: -1,
        flags: 0,
        append: false,
        declare_war: None,
        confirm_end_siege: false,
    });
    assert!(w.is_army(army, 6) && w.is_group(group, 4));
    for a in [army, group] {
        let grp = w.g.armies[a].group.unwrap();
        assert_ne!(w.g.groups[grp].activity_type, ActivityType::ACTIVITY_AWAKE, "{a:?} has its order");
    }
}

#[test]
fn an_attack_order_is_one_battle_and_the_others_wait_while_enemies_stand() {
    let mut w = world();
    let (army, group) = (w.army(5), w.group(1));
    let to = w.next[0];
    w.foes("UNIT_CHAMPION", to, 12);
    let units = w.all(&[group, army]);
    let parties = selection::parties(&w.g, H, &units);
    assert_eq!(parties.len(), 2);
    let plot = w.g.map.plot_xy(to.0, to.1).unwrap();
    let first = selection::attacking_party(&w.g, H, &parties, plot);
    assert!(parties[first].contains(&w.g.army_units(army)[0]), "the strongest squad is the army's");
    let before = w.g.battle_reports.len();
    w.go(&units, to);
    assert_eq!(w.g.battle_reports.len(), before + 1, "one order, one battle");
    assert!(w.foes_left(to) > 0, "the champions hold");
    assert!(w.all(&[group]).iter().all(|&u| w.place(u) == w.at), "the others wait");
}

#[test]
fn the_others_follow_an_attack_that_clears_the_tile() {
    for engage in [false, true] {
        let mut w = world();
        let (army, group) = (w.army(5), w.group(2));
        let to = w.next[0];
        w.foes("UNIT_SCOUT", to, 1);
        let units = w.all(&[group, army]);
        if engage {
            w.run(&Command::Engage { by: EngageBy::Units(units), to, squad: None, declare_war: None });
        } else {
            w.go(&units, to);
        }
        assert_eq!(w.g.battle_reports.len(), 1);
        assert_eq!(w.foes_left(to), 0, "five warriors beat a scout");
        assert!(w.g.armies[army].commissioned && w.is_group(group, 2));
        assert!(w.all(&[group]).iter().all(|&u| w.place(u) == to), "the group follows (engage: {engage})");
    }
}

#[test]
fn attacking_with_a_mixed_selection_merges_nothing() {
    let mut w = world();
    let (army, group) = (w.army(5), w.group(3));
    let to = w.next[0];
    w.foes("UNIT_CHAMPION", to, 12);
    let units = w.all(&[army, group]);
    w.run(&Command::Engage { by: EngageBy::Units(units), to, squad: None, declare_war: None });
    assert_eq!(w.g.battle_reports.len(), 1);
    for (a, u) in [(army, true), (group, false)] {
        assert!(!w.g.armies.contains(a) || w.g.armies[a].commissioned == u);
    }
    assert!(w.is_group(group, 3) && w.all(&[group]).iter().all(|&u| w.place(u) == w.at), "the group did not fight and is as it was");
}

#[test]
fn merging_keeps_the_army_whichever_is_selected() {
    for army_selected in [true, false] {
        let mut w = world();
        // The group is the older one.
        let (group, army) = (w.group(4), w.army(6));
        let units = w.g.army_units(if army_selected { army } else { group });
        assert!(w.actions(&units, "join").is_empty(), "one button");
        let merge = w.actions(&units, "merge");
        assert_eq!(merge.len(), 1, "{merge:?}");
        w.press(&merge[0]);
        assert!(w.is_army(army, 10), "army selected: {army_selected}");
        assert!(!w.g.armies.contains(group));
        ffh_harness::check::check(&w.g);
    }
}

#[test]
fn an_army_told_to_join_a_group_takes_it_in() {
    let mut w = world();
    let (group, army) = (w.group(4), w.army(6));
    let units = w.g.army_units(army);
    w.run(&Command::ArmyJoin { units, army: group });
    assert!(w.is_army(army, 10));
    // Some of an army are transferred, and the army stays.
    let other = w.group(2);
    let some = w.g.army_units(army)[..3].to_vec();
    w.run(&Command::ArmyJoin { units: some, army: other });
    assert!(w.is_army(army, 7) && w.is_group(other, 5));
}
