//! Casus belli and a war's standing (`ffh_core::casus_belli`): the standings a declaration gives
//! both sides and those its cascade draws in, the raided side's casus belli and its expiry, the
//! war weariness each standing accrues, wars nobody chose, saves; on situations built by hand on
//! a flat map (no test here relies on how a seeded game goes).

use ffh_core::casus_belli::{CasusBelli, CasusBelliCause, WarStanding};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::raid_war::WarKind;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const RAIDED: WarStanding = WarStanding::Justified(CasusBelliCause::Raided);

/// Four players (no barbarians) on one flat block of grassland (x 1..=38, y 2..=9) in an ocean,
/// revealed to all, all met and at peace, the starting units gone; each has a city: player 0 on
/// (5, 5), 1 on (14, 5), 2 on (24, 5), 3 on (34, 5); with more players, the others on y = 8.
struct World {
    g: Game,
    t: Vec<TeamId>,
}

fn world() -> World {
    world_n(4)
}

fn world_n(n: usize) -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, n, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    // (The Raiders trait's bigger raids have their own test.)
    let raiders = d.t::<ffh_data::TraitType>("TRAIT_RAIDERS");
    for p in g.player_ids() {
        if g.players[p].traits[raiders] {
            g.player_set_has_trait(p, raiders, false);
        }
    }
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 12, ..Default::default() }, np, nt);
    let (grass, coast) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<TerrainType>("TERRAIN_COAST"));
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let land = (2..=9).contains(&y) && (1..=38).contains(&x);
        g.plot_set_plot_type(q, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(q, if land { grass } else { coast }, false);
    }
    g.map_recalculate_areas();
    for t in g.team_ids() {
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, t, true, false, None, false);
        }
    }
    g.update_plot_groups();
    let p: Vec<PlayerId> = (0..n as u8).map(PlayerId).collect();
    let t: Vec<TeamId> = p.iter().map(|&p| g.players[p].team).collect();
    for a in 0..n {
        for b in a + 1..n {
            g.team_meet(t[a], t[b], false);
        }
    }
    g.players[p[0]].turn_active = true;
    for (i, (x, y)) in [(5, 5), (14, 5), (24, 5), (34, 5), (9, 8), (29, 8)].into_iter().take(n).enumerate() {
        g.player_init_city(p[i], x, y, true, true);
    }
    World { g, t }
}

impl World {
    fn standing(&self, a: usize, b: usize) -> WarStanding {
        self.g.team_war_standing(self.t[a], self.t[b])
    }

    fn cb(&self, a: usize, b: usize) -> Option<CasusBelli> {
        self.g.team_casus_belli(self.t[a], self.t[b])
    }

    fn kind(&self, a: usize, b: usize) -> WarKind {
        self.g.team_war_kind(self.t[a], self.t[b])
    }

    fn raid(&mut self, a: usize, b: usize) {
        let (ta, tb) = (self.t[a], self.t[b]);
        assert!(self.g.team_can_declare_raid(ta, tb));
        self.g.team_declare_raid(ta, tb, false);
    }

    fn war(&mut self, a: usize, b: usize) {
        let (ta, tb) = (self.t[a], self.t[b]);
        assert!(self.g.team_can_declare_war(ta, tb), "{:?}", self.g.team_declare_war_refusal(ta, tb));
        self.g.team_declare_war(ta, tb, false, None);
    }

    /// The four-team case: team 1 is team 0's vassal, team 3 team 2's defensive-pact partner.
    fn blocs() -> World {
        let mut w = world();
        let t = w.t.clone();
        w.g.team_set_vassal(t[1], t[0], true, false);
        w.g.team_set_defensive_pact(t[2], t[3], true);
        w.g.team_set_defensive_pact(t[3], t[2], true);
        w
    }
}

/// Today's weariness from fighting on `plot` (`team_change_war_weariness_at_plot`'s formula).
fn todays(g: &Game, t: TeamId, other: TeamId, plot: PlotIdx, factor: i32) -> i32 {
    let (ours, theirs) = (g.plot_count_friendly_culture(plot, t), g.plot_count_friendly_culture(plot, other));
    let ratio = if ours + theirs != 0 { 100 * theirs / (ours + theirs) } else { 100 };
    ratio * factor
}

#[test]
fn the_defines_are_the_designs() {
    let d = &world().g.d.defines;
    assert_eq!((d.war_weariness_justified_percent, d.casus_belli_raid_turns), (50, 20));
}

#[test]
fn an_unprovoked_declarer_accrues_todays_weariness_and_the_defender_less() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.war(0, 1);
    assert_eq!((w.standing(0, 1), w.standing(1, 0)), (WarStanding::Unprovoked, WarStanding::Defending));
    assert_eq!((w.g.team_war_weariness_percent(t0, t1), w.g.team_war_weariness_percent(t1, t0)), (100, 50));
    // On land of each side's culture.
    for (x, y) in [(5, 5), (14, 5), (9, 5)] {
        let plot = w.g.map.plot_xy(x, y).unwrap();
        let factor = w.g.d.defines.ww_unit_killed_attacking;
        let (b0, b1) = (w.g.teams[t0].war_weariness[t1], w.g.teams[t1].war_weariness[t0]);
        let (e0, e1) = (todays(&w.g, t0, t1, plot, factor), todays(&w.g, t1, t0, plot, factor));
        w.g.team_change_war_weariness_at_plot(t0, t1, plot, factor);
        w.g.team_change_war_weariness_at_plot(t1, t0, plot, factor);
        assert_eq!(w.g.teams[t0].war_weariness[t1] - b0, e0, "the declarer: today's amount");
        assert_eq!(w.g.teams[t1].war_weariness[t0] - b1, e1 * 50 / 100, "the defender: the define's percent");
    }
    // A negative change is not scaled.
    let before = w.g.teams[t1].war_weariness[t0];
    w.g.team_change_war_weariness(t1, t0, -100);
    assert_eq!(w.g.teams[t1].war_weariness[t0], before - 100);
}

#[test]
fn a_raid_war_accrues_none() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.raid(0, 1);
    w.g.team_change_war_weariness(t0, t1, 300);
    w.g.team_change_war_weariness(t1, t0, 300);
    assert_eq!((w.g.teams[t0].war_weariness[t1], w.g.teams[t1].war_weariness[t0]), (0, 0));
    assert_eq!((w.standing(0, 1), w.standing(1, 0)), (WarStanding::None, WarStanding::None));
}

#[test]
fn a_raid_war_gives_the_raided_a_casus_belli() {
    let mut w = world();
    w.raid(0, 1);
    assert_eq!(w.cb(1, 0), Some(CasusBelli { cause: CasusBelliCause::Raided, until: None }));
    assert_eq!(w.cb(0, 1), None);
    assert_eq!(w.g.team_declare_war_standing(w.t[1], w.t[0]), RAIDED);
    assert_eq!(w.g.team_declare_war_standing(w.t[0], w.t[1]), WarStanding::Unprovoked);
}

#[test]
fn a_raided_team_that_declares_war_is_justified() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.raid(0, 1);
    w.war(1, 0);
    assert_eq!(w.kind(0, 1), WarKind::War);
    assert_eq!((w.standing(1, 0), w.standing(0, 1)), (RAIDED, WarStanding::Defending));
    assert_eq!((w.g.team_war_weariness_percent(t0, t1), w.g.team_war_weariness_percent(t1, t0)), (50, 50));
    // The casus belli is used.
    assert_eq!((w.cb(1, 0), w.cb(0, 1)), (None, None));
}

#[test]
fn a_raider_that_declares_war_is_unprovoked() {
    let mut w = world();
    w.raid(0, 1);
    w.war(0, 1);
    assert_eq!((w.standing(0, 1), w.standing(1, 0)), (WarStanding::Unprovoked, WarStanding::Defending));
    assert_eq!((w.cb(1, 0), w.cb(0, 1)), (None, None));
}

#[test]
fn the_cap_crossed_by_the_raider_is_unprovoked_and_by_the_raided_justified() {
    let army = |w: &mut World, owner: u8, x: i32| {
        for y in [4, 5, 6] {
            let ty = w.g.d.t::<UnitType>("UNIT_WARRIOR");
            let u = w.g.player_init_unit(PlayerId(owner), ty, x, y, None, None);
            w.g.army_form(PlayerId(owner), &[u]).expect("an army");
        }
        w.g.player_army_sync(PlayerId(owner));
    };
    // The raider: three squads on the raided land, next to its city.
    let mut w = world();
    w.raid(0, 1);
    army(&mut w, 0, 15);
    assert_eq!(w.g.team_raid_squads_abroad(w.t[0], w.t[1]), 3);
    w.g.player_raid_war_cap(PlayerId(0));
    assert_eq!(w.kind(0, 1), WarKind::War);
    assert_eq!((w.standing(0, 1), w.standing(1, 0)), (WarStanding::Unprovoked, WarStanding::Defending));
    // The raided side, on the raider's land.
    let mut w = world();
    w.raid(0, 1);
    army(&mut w, 1, 6);
    assert_eq!(w.g.team_raid_squads_abroad(w.t[1], w.t[0]), 3);
    w.g.player_raid_war_cap(PlayerId(1));
    assert_eq!(w.kind(0, 1), WarKind::War);
    assert_eq!((w.standing(1, 0), w.standing(0, 1)), (RAIDED, WarStanding::Defending));
}

#[test]
fn the_cascade_keeps_the_sides() {
    let mut w = World::blocs();
    w.war(0, 2);
    for a in [0, 1] {
        for b in [2, 3] {
            assert_eq!(w.kind(a, b), WarKind::War, "{a} / {b}");
            assert_eq!(w.standing(a, b), WarStanding::Unprovoked, "{a} against {b}");
            assert_eq!(w.standing(b, a), WarStanding::Defending, "{b} against {a}");
        }
    }
    assert_eq!((w.kind(0, 1), w.kind(2, 3)), (WarKind::Peace, WarKind::Peace));
}

#[test]
fn the_cascade_of_a_raid_gives_the_raided_side_its_casus_belli_and_an_escalation_its_standing() {
    let mut w = World::blocs();
    w.raid(0, 2);
    for a in [0, 1] {
        for b in [2, 3] {
            assert_eq!(w.kind(a, b), WarKind::Raid, "{a} / {b}");
            assert_eq!(w.cb(b, a).map(|c| c.cause), Some(CasusBelliCause::Raided), "{b} against {a}");
            assert_eq!(w.cb(a, b), None, "{a} against {b}");
            assert_eq!((w.standing(a, b), w.standing(b, a)), (WarStanding::None, WarStanding::None));
        }
    }
    // Team 2 escalates: its side's pairs that become wars are justified, team 0's defending.
    w.war(2, 0);
    let wars: Vec<(usize, usize)> = [(0, 2), (1, 2), (0, 3), (1, 3)].into_iter().filter(|&(a, b)| w.kind(a, b) == WarKind::War).collect();
    assert!(wars.contains(&(0, 2)) && wars.contains(&(1, 2)), "{wars:?}");
    for (a, b) in wars {
        assert_eq!((w.standing(b, a), w.standing(a, b)), (RAIDED, WarStanding::Defending), "{b} against {a}");
        assert_eq!((w.cb(b, a), w.cb(a, b)), (None, None));
    }
    // A pair still in its raid war keeps its casus belli and no standing.
    for (a, b) in [(0, 3), (1, 3)] {
        if w.kind(a, b) == WarKind::Raid {
            assert!(w.cb(b, a).is_some());
            assert_eq!(w.standing(b, a), WarStanding::None);
        }
    }
}

#[test]
fn the_casus_belli_holds_20_turns_after_the_quiet_end() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.raid(0, 1);
    for _ in 0..w.g.d.defines.raid_war_quiet_turns {
        w.g.team_raid_war_quiet_step(t0);
    }
    assert_eq!(w.kind(0, 1), WarKind::Peace);
    let end = w.g.game_turn();
    assert_eq!(w.cb(1, 0), Some(CasusBelli { cause: CasusBelliCause::Raided, until: Some(end + 20) }));
    assert_eq!(w.cb(0, 1), None);
    w.g.set_game_turn(end + 20);
    assert!(w.cb(1, 0).is_some(), "the 20th turn");
    w.g.set_game_turn(end + 21);
    assert_eq!(w.cb(1, 0), None, "not on the 21st");
    // A war declared within it (after the truce) is justified, after it unprovoked.
    w.g.set_game_turn(end + 15);
    assert!(!w.g.team_has_truce(t1, t0));
    w.war(1, 0);
    assert_eq!((w.standing(1, 0), w.standing(0, 1)), (RAIDED, WarStanding::Defending));

    let mut w = world();
    w.raid(0, 1);
    for _ in 0..w.g.d.defines.raid_war_quiet_turns {
        w.g.team_raid_war_quiet_step(w.t[0]);
    }
    let end = w.g.game_turn();
    w.g.set_game_turn(end + 21);
    w.war(1, 0);
    assert_eq!((w.standing(1, 0), w.standing(0, 1)), (WarStanding::Unprovoked, WarStanding::Defending));
}

#[test]
fn the_casus_belli_holds_20_turns_after_a_peace_treaty() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.raid(0, 1);
    w.g.team_make_peace(t0, t1, false);
    let end = w.g.game_turn();
    assert_eq!(w.cb(1, 0), Some(CasusBelli { cause: CasusBelliCause::Raided, until: Some(end + 20) }));
    w.g.set_game_turn(end + 20);
    assert!(w.cb(1, 0).is_some());
    w.war(1, 0);
    assert_eq!(w.standing(1, 0), RAIDED);

    let mut w = world();
    w.raid(0, 1);
    w.g.team_make_peace(w.t[0], w.t[1], false);
    let end = w.g.game_turn();
    w.g.set_game_turn(end + 21);
    assert_eq!(w.cb(1, 0), None);
    w.war(1, 0);
    assert_eq!(w.standing(1, 0), WarStanding::Unprovoked);
}

#[test]
fn a_war_of_conquest_uses_both_casus_belli_and_peace_clears_the_standings() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    // Each holds one against the other (by hand).
    let cb = Some(CasusBelli { cause: CasusBelliCause::Raided, until: None });
    w.g.teams[t0].casus_belli[t1] = cb;
    w.g.teams[t1].casus_belli[t0] = cb;
    w.war(0, 1);
    assert_eq!(w.standing(0, 1), RAIDED);
    assert_eq!((w.g.teams[t0].casus_belli[t1], w.g.teams[t1].casus_belli[t0]), (None, None));
    w.g.team_make_peace(t0, t1, false);
    assert_eq!((w.standing(0, 1), w.standing(1, 0)), (WarStanding::None, WarStanding::None));
    assert_eq!((w.cb(0, 1), w.cb(1, 0)), (None, None));
}

#[test]
fn a_war_nobody_chose_has_no_standing() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    w.g.team_declare_war_unattributed(t0, t1, false, None);
    assert_eq!(w.kind(0, 1), WarKind::War);
    assert_eq!((w.standing(0, 1), w.standing(1, 0)), (WarStanding::None, WarStanding::None));
    assert_eq!((w.g.team_war_weariness_percent(t0, t1), w.g.team_war_weariness_percent(t1, t0)), (100, 100));
}

#[test]
fn a_new_vassal_takes_its_masters_standing() {
    let mut w = world();
    w.war(0, 2);
    // Team 1 becomes team 2's vassal: it joins its master's war, defending.
    w.g.team_set_vassal(w.t[1], w.t[2], true, false);
    assert_eq!(w.kind(1, 0), WarKind::War);
    assert_eq!((w.standing(1, 0), w.standing(0, 1)), (WarStanding::Defending, WarStanding::Unprovoked));
}

#[test]
fn a_save_keeps_the_standings_and_the_casus_belli() {
    let mut w = world();
    w.raid(0, 1);
    w.war(2, 3);
    let h = Game::load(w.g.d, &w.g.save()).expect("a save of this build");
    assert_eq!(h.team_casus_belli(w.t[1], w.t[0]), w.cb(1, 0));
    assert!(h.team_casus_belli(w.t[1], w.t[0]).is_some());
    assert_eq!(h.team_war_standing(w.t[2], w.t[3]), WarStanding::Unprovoked);
    assert_eq!(h.team_war_standing(w.t[3], w.t[2]), WarStanding::Defending);
    assert!(h.save() == w.g.save());
}

/// Teams `a` and `b` in a defensive pact (the flags, both ways).
fn pact(w: &mut World, a: usize, b: usize) {
    let (ta, tb) = (w.t[a], w.t[b]);
    w.g.team_set_defensive_pact(ta, tb, true);
    w.g.team_set_defensive_pact(tb, ta, true);
}

#[test]
fn a_pact_partner_answers_a_declaration_only_without_a_casus_belli() {
    // Without: team 3, team 1's partner, is brought in, and the preview says so.
    let mut w = world();
    pact(&mut w, 1, 3);
    assert!(w.g.team_wars_after_declaring(w.t[0], w.t[1])[w.t[3]]);
    w.war(0, 1);
    assert_eq!(w.kind(3, 0), WarKind::War);
    assert_eq!((w.standing(3, 0), w.standing(0, 3)), (WarStanding::Defending, WarStanding::Unprovoked));
    // With one (team 1 raided team 0, the raid war ended): team 3 stays at peace.
    for ended in [true, false] {
        let mut w = world();
        pact(&mut w, 1, 3);
        w.raid(1, 0);
        if ended {
            w.g.team_make_peace(w.t[1], w.t[0], false);
        }
        assert!(w.cb(0, 1).is_some());
        let preview = w.g.team_wars_after_declaring(w.t[0], w.t[1]);
        assert!(preview[w.t[1]] && !preview[w.t[3]], "ended {ended}");
        w.war(0, 1);
        assert_eq!(w.kind(0, 1), WarKind::War);
        assert_eq!(w.kind(3, 0), WarKind::Peace, "ended {ended}");
    }
}

#[test]
fn a_raided_team_that_declares_war_brings_in_no_pact_partner_and_a_raider_does() {
    // X = 0 raids Y = 1; X's partner Q = 2, Y's partner R = 3.
    // (Q's pact is signed after the raid: declaring cancels the declarer's pacts.)
    let setup = || {
        let mut w = world();
        pact(&mut w, 1, 3);
        w.raid(0, 1);
        pact(&mut w, 0, 2);
        w
    };
    let mut w = setup();
    // (the raid itself brought in R as a raid war: the raider held no casus belli)
    assert_eq!(w.kind(3, 0), WarKind::Raid);
    w.war(1, 0);
    assert_eq!(w.kind(1, 0), WarKind::War);
    assert_eq!(w.kind(2, 1), WarKind::Peace, "Q is not brought in");
    // The mirror: X turns the raid into a war, with no casus belli: R is at war with X.
    let mut w = setup();
    w.war(0, 1);
    assert_eq!(w.kind(3, 0), WarKind::War, "R is brought in");
    assert_eq!((w.standing(3, 0), w.standing(0, 3)), (WarStanding::Defending, WarStanding::Unprovoked));
}

#[test]
fn a_raid_declared_with_a_casus_belli_brings_in_no_pact_partner() {
    // Without one: the partner enters as a raid war, as before.
    let mut w = world();
    pact(&mut w, 1, 3);
    w.raid(0, 1);
    assert_eq!(w.kind(3, 0), WarKind::Raid);
    // With one: team 0 was raided by team 1 and the raid war ended (truce passed).
    let mut w = world();
    pact(&mut w, 1, 3);
    w.raid(1, 0);
    w.g.team_make_peace(w.t[1], w.t[0], false);
    assert!(w.cb(0, 1).is_some());
    assert!(!w.g.team_wars_after_declaring(w.t[0], w.t[1])[w.t[3]]);
    w.raid(0, 1);
    assert_eq!(w.kind(0, 1), WarKind::Raid);
    assert_eq!(w.kind(3, 0), WarKind::Peace);
}

/// A defensive pact between players `a` and `b`: the flags and the deal that records them (as a
/// signed pact leaves them; no tech is needed here).
fn pact_deal(w: &mut World, a: u8, b: u8) {
    let d = w.g.deals.insert_with(|id| ffh_core::deal::Deal::new(id, PlayerId(a), PlayerId(b)));
    let dp = vec![ffh_core::utils::set_trade_item(TradeableItem::TRADE_DEFENSIVE_PACT, 1)];
    w.g.deals[d].first_trades = dp.clone();
    w.g.deals[d].second_trades = dp;
    pact(w, a as usize, b as usize);
}

fn has_pact(w: &World, a: usize, b: usize) -> bool {
    w.g.teams[w.t[a]].defensive_pact[w.t[b]] && w.g.teams[w.t[b]].defensive_pact[w.t[a]]
}

// D = 0, T = 1, P = 2 (T's partner), Q = 3 (D's partner), S = 4 (P's partner), C = 5.

#[test]
fn without_a_casus_belli_the_declarer_loses_its_pacts_and_the_target_keeps_its_own() {
    let mut w = world_n(6);
    pact_deal(&mut w, 0, 3);
    pact_deal(&mut w, 1, 2);
    pact_deal(&mut w, 2, 4);
    let preview = w.g.team_wars_after_declaring(w.t[0], w.t[1]);
    w.war(0, 1);
    assert!(!has_pact(&w, 0, 3), "D's pact with Q is gone");
    assert!(has_pact(&w, 1, 2), "T's pact with P holds");
    assert!(has_pact(&w, 2, 4), "P's pact with S holds");
    assert_eq!(w.kind(2, 0), WarKind::War, "P joins against D");
    for o in 0..6 {
        if o != 4 {
            assert_eq!(w.kind(4, o), WarKind::Peace, "S is at peace with {o}: no chain");
        }
    }
    assert_eq!(w.kind(3, 1), WarKind::Peace, "Q is not brought in");
    let after: Vec<bool> = (0..6).map(|i| w.g.teams[w.t[0]].at_war[w.t[i]]).collect();
    assert_eq!((0..6).map(|i| preview[w.t[i]]).collect::<Vec<_>>(), after, "the preview agrees");
}

#[test]
fn with_a_casus_belli_the_declarer_keeps_its_pacts_and_no_partner_joins() {
    let mut w = world_n(6);
    // T raided D; the raid war ended; the pacts are signed after.
    w.raid(1, 0);
    w.g.team_make_peace(w.t[1], w.t[0], false);
    assert!(w.cb(0, 1).is_some());
    pact_deal(&mut w, 0, 3);
    pact_deal(&mut w, 1, 2);
    pact_deal(&mut w, 2, 4);
    let preview = w.g.team_wars_after_declaring(w.t[0], w.t[1]);
    w.war(0, 1);
    assert_eq!(w.standing(0, 1), RAIDED);
    assert!(has_pact(&w, 0, 3), "D's pact with Q holds");
    assert!(has_pact(&w, 1, 2), "T's pact with P holds");
    assert_eq!(w.kind(2, 0), WarKind::Peace, "P stays at peace with D");
    let after: Vec<bool> = (0..6).map(|i| w.g.teams[w.t[0]].at_war[w.t[i]]).collect();
    assert_eq!((0..6).map(|i| preview[w.t[i]]).collect::<Vec<_>>(), after, "the preview agrees");

    // C declares on T without one: the surviving pact brings P in against C.
    assert!(w.g.team_wars_after_declaring(w.t[5], w.t[1])[w.t[2]]);
    w.war(5, 1);
    assert_eq!(w.kind(2, 5), WarKind::War, "P joins against C");
    assert!(has_pact(&w, 1, 2), "and the pact still holds");
    assert_eq!(w.kind(2, 0), WarKind::Peace);
}

#[test]
fn a_pact_between_the_two_does_not_survive_their_war() {
    for with_cb in [false, true] {
        let mut w = world();
        if with_cb {
            w.raid(1, 0);
            w.g.team_make_peace(w.t[1], w.t[0], false);
        }
        pact_deal(&mut w, 0, 1);
        w.war(0, 1);
        assert!(!w.g.teams[w.t[0]].defensive_pact[w.t[1]] && !w.g.teams[w.t[1]].defensive_pact[w.t[0]], "with a casus belli {with_cb}");
    }
}

/// T = 1 raids D = 0; the raid war ends quietly; after the truce, within the 20 turns, D declares
/// a raid on T: a reprisal. T's pact partner is team 2 (signed after T's raid).
fn reprisal() -> World {
    let mut w = world();
    w.raid(1, 0);
    for _ in 0..w.g.d.defines.raid_war_quiet_turns {
        w.g.team_raid_war_quiet_step(w.t[1]);
    }
    assert_eq!(w.kind(0, 1), WarKind::Peace);
    let end = w.g.game_turn();
    pact_deal(&mut w, 1, 2);
    w.g.set_game_turn(end + w.g.d.defines.raid_war_truce_turns + 1);
    assert!(w.cb(0, 1).is_some());
    w.raid(0, 1);
    w
}

#[test]
fn a_raid_declared_with_a_casus_belli_is_a_reprisal() {
    let w = reprisal();
    assert_eq!(w.kind(0, 1), WarKind::Raid);
    assert_eq!(w.cb(0, 1), Some(CasusBelli { cause: CasusBelliCause::Raided, until: None }), "D still holds it");
    assert_eq!(w.cb(1, 0), None, "T gains none");
    assert_eq!(w.kind(2, 0), WarKind::Peace, "no pact partner of T joined");
    assert!(has_pact(&w, 1, 2));

    // T declares war: unprovoked, D defending.
    let mut a = reprisal();
    a.war(1, 0);
    assert_eq!((a.standing(1, 0), a.standing(0, 1)), (WarStanding::Unprovoked, WarStanding::Defending));
    // D declares war: justified.
    let mut b = reprisal();
    b.war(0, 1);
    assert_eq!((b.standing(0, 1), b.standing(1, 0)), (RAIDED, WarStanding::Defending));

    // The reprisal's own quiet end: D's holds 20 more turns.
    let mut c = reprisal();
    for _ in 0..c.g.d.defines.raid_war_quiet_turns {
        c.g.team_raid_war_quiet_step(c.t[0]);
    }
    assert_eq!(c.kind(0, 1), WarKind::Peace);
    let end = c.g.game_turn();
    assert_eq!(c.cb(0, 1), Some(CasusBelli { cause: CasusBelliCause::Raided, until: Some(end + 20) }));
    assert_eq!(c.cb(1, 0), None);
}

#[test]
fn a_reprisal_leaves_what_the_target_holds() {
    let mut w = world();
    let (t0, t1) = (w.t[0], w.t[1]);
    // Each holds one against the other (by hand); team 0 raids.
    let held = Some(CasusBelli { cause: CasusBelliCause::Raided, until: Some(w.g.game_turn() + 5) });
    w.g.teams[t0].casus_belli[t1] = held;
    w.g.teams[t1].casus_belli[t0] = held;
    w.raid(0, 1);
    assert_eq!(w.g.teams[t1].casus_belli[t0], held, "left as it is");
    assert_eq!(w.cb(0, 1), Some(CasusBelli { cause: CasusBelliCause::Raided, until: None }));
}
