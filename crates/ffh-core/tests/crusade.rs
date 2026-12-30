//! Crusade scenario tests (docs/CRUSADE.md, "Tests and acceptance criteria"): the rules of
//! crusades and allied loans on a constructed map, with scripted controllers. Every test is
//! deterministic (fixed seed, fixed choices); combat odds are made one-sided where a fight decides
//! the scenario.

use std::sync::{Arc, Mutex};

use ffh_core::army::Station;
use ffh_core::casus_belli::{CasusBelli, CasusBelliCause};
use ffh_core::controller::Controller;
use ffh_core::crusade::loan::{LoanAnswer, LoanMission, LoanProposal, LoanTerms};
use ffh_core::crusade::{CrusadeId, CrusadeKind, Dissolution, Objective, Pledge};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::setup::SetupOptions;
use ffh_data::*;

/// Scripted decisions: pledges, draft picks (recorded), loans.
#[derive(Default)]
struct Script {
    pledge: Option<Pledge>,
    /// Draft: pick these cities (by plot) in order when offered, then stop; `None` = default.
    picks: Option<Vec<(i32, i32)>>,
    /// (player, budget) of every draft question, in order.
    asked: Mutex<Vec<(PlayerId, i32)>>,
    accept_loans: bool,
}

impl Controller for Script {
    fn crusade_pledge(&self, _g: &Game, _p: PlayerId, _c: CrusadeId) -> Option<Pledge> {
        self.pledge
    }

    fn crusade_draft_pick(&self, g: &Game, p: PlayerId, _c: CrusadeId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
        self.asked.lock().unwrap().push((p, budget));
        match &self.picks {
            None => offered.iter().filter(|&&(_, v)| v <= budget).max_by_key(|&&(c, v)| (v, std::cmp::Reverse(c))).map(|&(c, _)| c),
            Some(list) => list.iter().find_map(|&(x, y)| offered.iter().find(|&&(c, _)| (g.cities[c].x, g.cities[c].y) == (x, y)).map(|&(c, _)| c)),
        }
    }

    fn consider_loan(&self, _g: &Game, _p: PlayerId, _proposal: &LoanProposal) -> LoanAnswer {
        if self.accept_loans {
            LoanAnswer::Accept
        } else {
            LoanAnswer::Refuse
        }
    }
}

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const T: PlayerId = PlayerId(2);
const C: PlayerId = PlayerId(3);

/// Four civs (A, B and C lend, T is the target) on a flat 30x14 grassland, every team meeting
/// every other, cities: A at (3, 4), B at (3, 10), C at (12, 12), T at (24, 4) and (24, 10).
/// No barbarians.
fn game(script: Arc<Script>) -> Game {
    let d = ffh_data::global();
    let mut o = SetupOptions::new(d, 4, "WORLDSIZE_DUEL", 17);
    o.options.push(GameOptionType::GAMEOPTION_NO_BARBARIANS);
    o.options.push(GameOptionType::GAMEOPTION_NO_EVENTS);
    let mut g = Game::new_with_options(d, &o);
    g.map_script = Arc::new(FractalMapScript::default());
    for p in g.player_ids() {
        g.controllers[p] = script.clone();
    }
    g.autorun = true;
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (w, h) = (30, 14);
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: w, grid_h: h, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for p in g.map.plot_ids() {
        g.plot_set_plot_type(p, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(p, grass, false);
    }
    g.map_recalculate_areas();
    for t in g.team_ids() {
        for p in g.map.plot_ids() {
            g.plot_set_revealed(p, t, true, false, None, false);
        }
    }
    g.update_plot_groups();
    for a in [A, B, T, C] {
        for b in [A, B, T, C] {
            if a != b {
                let (ta, tb) = (g.players[a].team, g.players[b].team);
                g.team_meet(ta, tb, false);
            }
        }
    }
    g.player_found(A, 3, 4);
    g.player_found(B, 3, 10);
    g.player_found(T, 24, 4);
    g.player_found(T, 24, 10);
    g.player_found(C, 12, 12);
    assert_eq!(g.players[T].cities.len(), 2, "target founded two cities");
    // (size-1 cities are razed when captured)
    for c in g.cities.ids() {
        g.city_set_population(c, 3);
        // (The crusade counts the lenders' units and takes weakly held cities: the cities'
        // guards, docs/SIEGES.md, are removed.)
        g.city_remove_guards(c);
    }
    g
}

fn unit(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    g.player_init_unit(p, t, x, y, Some(UnitAIType::UNITAI_ATTACK), None)
}

fn call(g: &mut Game, called: &[PlayerId]) -> CrusadeId {
    let target = g.players[T].team;
    g.crusade_call(CrusadeKind::Direct, target, None, Objective::Term, 30, 5, called).expect("the crusade is called")
}

fn host_of(g: &Game, id: CrusadeId) -> PlayerId {
    g.crusade(id).unwrap().host
}

fn lender_credit(g: &Game, id: CrusadeId, p: PlayerId) -> i32 {
    let idx = g.crusade_index(id).unwrap();
    g.crusade_lender(idx, p).map_or(0, |l| l.credit)
}

#[test]
fn lending_transfers_ownership_records_the_lender_removes_upkeep_and_declares_no_war() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    assert!(g.player_is_host_slot(host) && g.players[host].alive);
    let (ta, tt) = (g.players[A].team, g.players[T].team);
    assert!(!g.at_war(ta, tt));
    assert!(g.at_war(g.players[host].team, tt), "the Host is at war with the target");

    let units: Vec<UnitId> = (0..4).map(|_| unit(&mut g, A, "UNIT_WARRIOR", 3, 4)).collect();
    let strength: i32 = units.iter().map(|&u| g.crusade_unit_force(u)).sum();
    let lender_units = g.players[A].units.len();
    let lent = g.crusade_lend(id, A, &units).expect("A can lend");
    assert_eq!(lent, strength);
    assert_eq!(g.players[A].units.len(), lender_units - 4, "the units left the lender");
    let served = g.crusade_lent_units(g.crusade_index(id).unwrap(), Some(A));
    assert_eq!(served.len(), 4, "the Host owns them");
    for &u in &served {
        let rec = g.units[u].lent.as_ref().unwrap();
        assert_eq!(rec.lender, A);
        assert_eq!(g.units[u].owner, host);
        assert!(!rec.credited);
    }
    assert_eq!(served.iter().map(|&u| g.units[u].lent.as_ref().unwrap().strength).sum::<i32>(), strength, "handover strength recorded");
    assert_eq!(g.player_calculate_inflated_costs(host), 0, "Host units cost no one anything");
    assert!(!g.at_war(ta, tt), "lending declares no war");
    assert_eq!(g.team_casus_belli(tt, ta), None, "nor gives a casus belli before the units fight");
    // The lender's own war is its own to end.
    let peace = ffh_core::utils::set_trade_item(TradeableItem::TRADE_PEACE_TREATY, 0);
    assert!(g.player_can_trade_item(A, T, &peace, false));
}

fn lent_cb(g: &Game) -> Option<CasusBelli> {
    Some(CasusBelli { cause: CasusBelliCause::LentUnits, until: Some(g.game_turn() + g.d.defines.casus_belli_lent_turns) })
}

/// Whoever the lent units fight holds a casus belli against their lender alone, renewed by each
/// fight; the lender stays at peace.
#[test]
fn a_team_the_lent_units_fight_gains_a_casus_belli_against_the_lender() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A, B]);
    let u = unit(&mut g, A, "UNIT_CHAMPION", 10, 4);
    let idle = unit(&mut g, B, "UNIT_WARRIOR", 3, 10);
    g.crusade_lend(id, A, &[u]).unwrap();
    g.crusade_lend(id, B, &[idle]).unwrap();
    let host = host_of(&g, id);
    let hu = *g.players[host].units.iter().find(|&&x| g.units[x].lent.as_ref().unwrap().lender == A).unwrap();
    let [ta, tb, tt] = [A, B, T].map(|p| g.players[p].team);
    for (i, x) in [11, 12].into_iter().enumerate() {
        g.set_game_turn(g.game_turn() + 3 * i as i32);
        let e = unit(&mut g, T, "UNIT_WARRIOR", x, 4);
        g.units[e].damage = 95;
        let plot = g.map.plot_idx(x, 4).unwrap();
        g.units[hu].moves = 0;
        g.units[hu].made_attack = false;
        g.unit_attack(hu, plot);
        assert_eq!(g.team_casus_belli(tt, ta), lent_cb(&g), "fight {i}");
    }
    assert!(!g.at_war(ta, tt));
    assert_eq!(g.team_casus_belli(ta, tt), None, "the lender holds none");
    assert_eq!(g.team_casus_belli(tt, tb), None, "B's units fought nobody");
    let until = g.team_casus_belli(tt, ta).unwrap().until.unwrap();
    g.crusade_dissolve(id, Dissolution::Term);
    assert!(g.team_casus_belli(tt, ta).is_some(), "it outlasts the crusade");
    g.set_game_turn(until + 1);
    assert_eq!(g.team_casus_belli(tt, ta), None);
}

/// A vassal declares no war of its own: its master holds the casus belli as well.
#[test]
fn the_master_of_a_vassal_the_lent_units_fight_holds_the_casus_belli_too() {
    let mut g = game(Arc::new(Script::default()));
    let [ta, tc, tt] = [A, C, T].map(|p| g.players[p].team);
    g.team_set_vassal(tc, tt, true, false);
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_CHAMPION", 10, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let hu = g.players[host_of(&g, id)].units[0];
    let e = unit(&mut g, C, "UNIT_WARRIOR", 11, 4);
    g.units[e].damage = 95;
    let plot = g.map.plot_idx(11, 4).unwrap();
    g.unit_attack(hu, plot);
    assert_eq!(g.team_casus_belli(tc, ta), lent_cb(&g));
    assert_eq!(g.team_casus_belli(tt, ta), lent_cb(&g));
}

/// Taking a city is fighting its owner, though nobody stood in it.
#[test]
fn an_undefended_city_taken_by_lent_units_gives_its_owner_a_casus_belli() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 23, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let hu = g.players[host_of(&g, id)].units[0];
    let plot = g.map.plot_idx(24, 4).unwrap();
    for d in g.map.plots[plot].units.clone() {
        g.unit_kill(d, false, None);
    }
    g.unit_set_xy(hu, 24, 4, false);
    assert_ne!(g.cities[g.map.plots[plot].plot_city.unwrap()].owner, T);
    assert_eq!(g.team_casus_belli(g.players[T].team, g.players[A].team), lent_cb(&g));
}

/// The lender sees what its lent units see, as their Host does, and no more once they are back.
#[test]
fn the_lender_sees_what_its_lent_units_see() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    let (ta, tb) = (g.players[A].team, g.players[B].team);
    let counts = |g: &Game, t: TeamId| g.map.plot_ids().map(|p| g.map.plots[p].visibility_count[t]).collect::<Vec<_>>();
    let (before, others) = (counts(&g, ta), counts(&g, tb));
    g.crusade_lend(id, A, &[u]).unwrap();
    assert_eq!(counts(&g, ta), before, "the same sight from the same plot");
    let host = host_of(&g, id);
    let (th, hu) = (g.players[host].team, g.players[host].units[0]);
    let there = g.map.plot_idx(18, 4).unwrap();
    assert!(!g.plot_is_visible(there, ta));
    g.unit_set_xy(hu, 18, 4, false);
    for p in g.map.plot_ids() {
        if g.map.plots[p].visibility_count[th] > 0 {
            assert!(g.plot_is_visible(p, ta), "the lender sees plot {p:?}");
        }
    }
    assert!(g.plot_is_visible(there, ta));
    assert_eq!(counts(&g, tb), others, "nobody else does");
    // Farther sight, gained while it serves, is the lender's too.
    g.unit_change_extra_visibility_range(hu, 1);
    assert!(g.plot_is_visible(g.map.plot_idx(20, 4).unwrap(), ta));
    g.unit_change_extra_visibility_range(hu, -1);
    let bytes = g.save();
    assert_eq!(counts(&Game::load(g.d, &bytes).unwrap(), ta), counts(&g, ta));
    g.crusade_dissolve(id, Dissolution::Term);
    assert_eq!(counts(&g, ta), before, "home again, the sight it had");

    // One killed in service takes its sight with it.
    let id = call(&mut g, &[A]);
    let u = g.players[A].units[0];
    g.crusade_lend(id, A, &[u]).unwrap();
    let hu = g.players[host_of(&g, id)].units[0];
    g.unit_set_xy(hu, 18, 4, false);
    assert!(g.plot_is_visible(there, ta));
    g.unit_kill(hu, false, Some(T));
    assert!(!g.plot_is_visible(there, ta));
    assert!(counts(&g, ta).iter().all(|&n| n >= 0));
}

/// A Host makes no peace: a war with it alone is none the Peace spell ends.
#[test]
fn peace_is_not_cast_against_a_host_alone() {
    let mut g = game(Arc::new(Script::default()));
    let corlindale = unit(&mut g, T, "UNIT_CORLINDALE", 24, 4);
    let spell = g.d.t::<SpellType>("SPELL_PEACE");
    let id = call(&mut g, &[A, B]);
    let (host, target) = (g.players[host_of(&g, id)].team, g.players[T].team);
    assert!(g.at_war(target, host));
    assert!(g.team_wars_peace_ends(target).is_empty());
    assert!(!g.unit_can_cast(corlindale, spell, false), "it would die for nothing");
    let c = g.players[C].team;
    g.team_declare_war(c, target, false, None);
    assert_eq!(g.team_wars_peace_ends(target), vec![c]);
    assert!(g.unit_can_cast(corlindale, spell, false));
}

/// Lending settles the lender's armies at once (a loan is agreed in the borrower's turn, so
/// nothing else would before the lender's next turn): an army that gave every unit is gone, its
/// muster ended and its picks withdrawn; an army that gave some musters on with the rest.
#[test]
fn lending_settles_the_lenders_armies_and_their_musters() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A, B]);
    let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
    let city = g.players[A].cities[0];
    let whole: Vec<UnitId> = (0..2).map(|_| unit(&mut g, A, "UNIT_WARRIOR", 3, 4)).collect();
    let part: Vec<UnitId> = (0..3).map(|_| unit(&mut g, A, "UNIT_WARRIOR", 3, 4)).collect();
    let gone = g.army_form(A, &whole).expect("an army");
    let kept = g.army_form(A, &part).expect("another army");
    g.army_muster(A, gone, &[warrior], None).expect("it musters");
    g.army_muster(A, kept, &[warrior], None).expect("it musters");
    assert_eq!((g.armies[gone].station, g.armies[kept].station), (Station::Muster(city), Station::Muster(city)));
    let picks = |g: &Game, a: ArmyId| g.cities[city].order_queue.iter().filter(|o| o.muster == Some(a)).count();
    assert_eq!((picks(&g, gone), picks(&g, kept)), (1, 1));
    // Every unit of the first army and one of the second are lent.
    let lent: Vec<UnitId> = whole.iter().copied().chain([part[0]]).collect();
    g.crusade_lend(id, A, &lent).expect("A can lend");
    assert!(!g.armies.contains(gone), "an army that gave every unit is gone");
    assert_eq!(picks(&g, gone), 0, "its picks are withdrawn");
    assert_eq!(g.army_muster_city(kept), Some(city), "the other army musters on");
    assert_eq!(g.army_units(kept), part[1..].to_vec());
    assert_eq!(picks(&g, kept), 1);
    ffh_harness::check::check(&g);
}

/// A vassal that lends gives the Host passage through its whole bloc: its master's open borders
/// with the Host agree with its own, both ways (docs/VASSALS.md, 6.1).
#[test]
fn a_vassals_passage_for_the_host_is_its_masters_too() {
    let mut g = game(Arc::new(Script::default()));
    let (ta, tb, tt) = (g.players[A].team, g.players[B].team, g.players[T].team);
    g.team_set_vassal(ta, tb, true, false);
    // (A vassal fights its master's wars and declares none of its own.)
    g.team_declare_war(tb, tt, false, None);
    assert!(g.at_war(ta, tt));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    g.crusade_lend(id, A, &[u]).expect("the vassal can lend");
    let host = g.players[host_of(&g, id)].team;
    for t in [ta, tb] {
        assert!(g.team_is_open_borders(t, host), "team {} is open to the Host", t.0);
        assert!(g.team_is_open_borders(host, t), "the Host is open to team {}", t.0);
    }
}

#[test]
fn a_civ_under_a_peace_treaty_with_the_target_can_lend() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let (ta, tt) = (g.players[A].team, g.players[T].team);
    g.teams[ta].force_peace[tt] = true; // a peace treaty in force
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    g.crusade_lend(id, A, &[u]).expect("lending declares no war");
    assert!(g.players[A].units.is_empty());
    assert!(!g.at_war(ta, tt));
}

#[test]
fn a_host_takes_a_new_slot_after_the_barbarians_and_a_later_crusade_reuses_a_freed_one() {
    let mut g = game(Arc::new(Script::default()));
    let (n, barbarian) = (g.num_players(), g.barbarian_player());
    let first = call(&mut g, &[A]);
    let host = host_of(&g, first);
    assert_eq!(host, PlayerId(n as u8), "a new slot, after the barbarians'");
    assert_eq!((g.num_players(), g.num_teams()), (n + 1, n + 1));
    assert_eq!(g.barbarian_player(), barbarian);
    assert_eq!(g.turn_order().last(), Some(g.guardian_player()), "the wild factions still move last");
    let second = call(&mut g, &[B]);
    assert_eq!(host_of(&g, second), PlayerId(n as u8 + 1), "a running crusade keeps its Host: the next adds a slot");
    g.crusade_dissolve(first, Dissolution::Term);
    assert!(!g.players[host].alive);
    let third = call(&mut g, &[A]);
    assert_eq!(host_of(&g, third), host, "a freed Host slot is reused");
    assert_eq!(g.num_players(), n + 2);
}

#[test]
fn a_lent_unit_that_never_fights_earns_nothing_and_returns_at_dissolution() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    let name = g.units[u].name.clone();
    g.crusade_lend(id, A, &[u]).unwrap();
    assert_eq!(lender_credit(&g, id, A), 0);
    let host = host_of(&g, id);
    g.crusade_dissolve(id, Dissolution::Term);
    assert!(g.crusade(id).is_none());
    assert!(!g.players[host].alive, "the Host is deleted");
    let report = g.crusade_reports.last().unwrap();
    assert_eq!(report.lenders.iter().find(|r| r.player == A).unwrap().credit, 0);
    assert_eq!(g.players[A].units.len(), 1, "the unit came home");
    let back = g.players[A].units[0];
    assert_eq!(g.units[back].name, name);
    assert!(g.units[back].lent.is_none());
}

#[test]
fn a_first_kill_credits_the_handover_strength_once() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_CHAMPION", 10, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let host = host_of(&g, id);
    let hu = g.players[host].units[0];
    let strength = g.units[hu].lent.as_ref().unwrap().strength;
    for (i, x) in [11, 12].into_iter().enumerate() {
        let e = unit(&mut g, T, "UNIT_WARRIOR", x, 4);
        g.units[e].damage = 95;
        let plot = g.map.plot_idx(x, 4).unwrap();
        g.units[hu].moves = 10 * g.d.defines.move_denominator;
        g.units[hu].made_attack = false;
        g.unit_attack(hu, plot);
        assert!(g.units.contains(hu), "the champion won fight {i}");
        assert!(!g.units.contains(e) || g.units[e].death_delay, "the warrior died");
        assert_eq!(lender_credit(&g, id, A), strength, "credited once, after fight {i}");
        assert!(g.units[hu].lent.as_ref().unwrap().credited);
    }
}

#[test]
fn a_unit_that_dies_without_killing_is_credited() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 10, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let host = host_of(&g, id);
    let hu = g.players[host].units[0];
    let strength = g.units[hu].lent.as_ref().unwrap().strength;
    g.unit_kill(hu, false, Some(T));
    assert_eq!(lender_credit(&g, id, A), strength);
}

#[test]
fn bandwagon_late_big_lender_ranks_below_the_early_lender_that_fought() {
    let script = Arc::new(Script { picks: Some(vec![]), ..Default::default() });
    let mut g = game(script.clone());
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    // A lends 10 units early; all fight (and fall).
    let a_units: Vec<UnitId> = (0..10).map(|_| unit(&mut g, A, "UNIT_WARRIOR", 3, 4)).collect();
    g.crusade_lend(id, A, &a_units).unwrap();
    for u in g.crusade_lent_units(g.crusade_index(id).unwrap(), Some(A)) {
        g.unit_kill(u, false, Some(T));
    }
    // B lends 20 units on the last turn; 2 get kills.
    let b_units: Vec<UnitId> = (0..20).map(|_| unit(&mut g, B, "UNIT_WARRIOR", 10, 10)).collect();
    g.crusade_lend(id, B, &b_units).unwrap();
    let b_served = g.crusade_lent_units(g.crusade_index(id).unwrap(), Some(B));
    for (k, &hu) in b_served.iter().take(2).enumerate() {
        let x = 11 + k as i32;
        let e = unit(&mut g, T, "UNIT_WARRIOR", x, 10);
        g.units[e].damage = 99;
        g.units[hu].x = 10;
        g.unit_attack(hu, g.map.plot_idx(x, 10).unwrap());
    }
    assert!(g.players[host].units.len() >= 18);
    let (ca, cb) = (lender_credit(&g, id, A), lender_credit(&g, id, B));
    assert!(ca > cb && cb > 0, "A {ca} > B {cb}");
    g.players[host].gold = 300; // sacked wealth to share
    g.crusade_dissolve(id, Dissolution::Term);
    let asked = script.asked.lock().unwrap().clone();
    assert_eq!(asked.first().map(|a| a.0), None, "no city to draft (only wealth)");
    let report = g.crusade_reports.last().unwrap();
    let ra = report.lenders.iter().find(|r| r.player == A).unwrap();
    let rb = report.lenders.iter().find(|r| r.player == B).unwrap();
    assert!(ra.spoils > rb.spoils, "A ranks first: {} > {}", ra.spoils, rb.spoils);
    assert_eq!(ra.spoils + rb.spoils, 300);
}

/// Hand both target cities to the Host (as if captured), for the draft tests.
fn host_takes_target_cities(g: &mut Game, host: PlayerId) {
    for c in g.players[T].cities.clone() {
        g.player_acquire_city(host, c, false, true, true);
    }
    assert_eq!(g.players[host].cities.len(), 2);
}

fn credit_both(g: &mut Game, id: CrusadeId, a_n: usize, b_n: usize) {
    let a: Vec<UnitId> = (0..a_n).map(|_| unit(g, A, "UNIT_WARRIOR", 3, 4)).collect();
    let b: Vec<UnitId> = (0..b_n).map(|_| unit(g, B, "UNIT_WARRIOR", 3, 10)).collect();
    g.crusade_lend(id, A, &a).unwrap();
    g.crusade_lend(id, B, &b).unwrap();
    let idx = g.crusade_index(id).unwrap();
    for u in g.crusade_lent_units(idx, None) {
        g.unit_kill(u, false, Some(T));
    }
}

#[test]
fn budgets_sum_to_the_pool_and_the_top_contributor_drafts_first() {
    let script = Arc::new(Script::default());
    let mut g = game(script.clone());
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    credit_both(&mut g, id, 2, 6); // B contributes three times A
    host_takes_target_cities(&mut g, host);
    g.players[host].gold = 101;
    let values: i32 = g.players[host].cities.iter().map(|&c| g.crusade_city_value(c)).sum();
    let pool = values + 101;
    let budgets = ffh_core::crusade::dissolve::split_by_weight(pool as i64, &[6, 2]);
    assert_eq!(budgets.iter().sum::<i64>(), pool as i64, "budgets sum to the pool value");
    g.crusade_dissolve(id, Dissolution::Term);
    let asked = script.asked.lock().unwrap().clone();
    assert_eq!(asked[0], (B, budgets[0] as i32), "the top contributor drafts first, with its whole share");
    let report = g.crusade_reports.last().unwrap();
    assert_eq!(report.pool, pool);
    let total: i32 = report.lenders.iter().map(|r| r.spoils).sum();
    assert_eq!(total, pool, "every gold of the pool is shared (no city unclaimed)");
}

#[test]
fn overdraw_debits_the_lender_and_credits_the_wealth_pool() {
    // A (small share) takes the far bigger city: it pays the difference into the pool, which B
    // then draws on as wealth.
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    credit_both(&mut g, id, 1, 1);
    host_takes_target_cities(&mut g, host);
    // Make (24, 4) much bigger than (24, 10).
    let big = g.players[host].cities.iter().copied().find(|&c| g.cities[c].y == 4).unwrap();
    g.city_set_population(big, 10);
    let small = g.players[host].cities.iter().copied().find(|&c| g.cities[c].y == 10).unwrap();
    let (vb, vs) = (g.crusade_city_value(big), g.crusade_city_value(small));
    let pool = vb + vs; // no sacked gold
    let budgets = ffh_core::crusade::dissolve::split_by_weight(pool as i64, &[1, 1]);
    let over = vb - budgets[0] as i32;
    assert!(over > 0, "the big city exceeds A's budget");
    let script = Arc::new(Script { picks: Some(vec![(24, 4)]), ..Default::default() });
    g.controllers[A] = script.clone();
    g.controllers[B] = Arc::new(Script { picks: Some(vec![]), ..Default::default() });
    g.players[A].gold = 5000;
    g.players[B].gold = 0;
    g.crusade_dissolve(id, Dissolution::Term);
    assert_eq!(g.players[A].gold, 5000 - over, "A paid the overdraw from its treasury");
    // B took no city: its budget is paid from the wealth pool, which holds only the overdraw
    // (the small city went unclaimed), so B gets the overdraw, pro rata of its unspent budget.
    assert_eq!(g.players[B].gold, over.min(budgets[1] as i32), "the overdraw went into the pool");
    assert!(g.map.plots[g.map.plot_idx(24, 4).unwrap()].plot_city.is_some_and(|c| g.cities[c].owner == A));
}

#[test]
fn unspent_budgets_are_paid_from_wealth_pro_rata_when_short() {
    let mut g = game(Arc::new(Script { picks: Some(vec![]), ..Default::default() }));
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    credit_both(&mut g, id, 1, 3);
    host_takes_target_cities(&mut g, host);
    g.players[host].gold = 400;
    let (ga, gb) = (g.players[A].gold, g.players[B].gold);
    g.crusade_dissolve(id, Dissolution::Term);
    // Nobody drafted a city: budgets sum to the pool (cities + 400) but only 400 is wealth.
    let (pa, pb) = (g.players[A].gold - ga, g.players[B].gold - gb);
    assert_eq!(pa + pb, 400, "the whole wealth is paid out");
    assert_eq!(pb, 300, "pro rata of the unspent budgets (3:1)");
    // Unclaimed cities with no victim go free as independent cities.
    let barb = g.barbarian_player();
    assert_eq!(g.players[barb].cities.len(), 2);
}

/// Hurt every guard of the Host's cities by two thirds of its HP; returns each city's tile (a city
/// passed on is a new city) with the damage its guards took.
fn hurt_host_guards(g: &mut Game, host: PlayerId) -> Vec<((i32, i32), i32)> {
    let mut hurt = Vec::new();
    for c in g.players[host].cities.clone() {
        let guards = g.city_guard_units(c);
        assert!(!guards.is_empty());
        let d = g.unit_max_hit_points(guards[0]) * 2 / 3;
        for u in guards {
            g.unit_set_damage(u, d, None);
        }
        hurt.push(((g.cities[c].x, g.cities[c].y), d));
    }
    hurt
}

/// The cities a dissolution passes on are hand-overs (docs/SIEGES.md): each keeps its squad as it
/// stood, hurt guards and all, and no guard is made (a flip would give a whole squad). Returns
/// their new owners.
fn assert_guards_kept(g: &Game, hurt: &[((i32, i32), i32)], host: PlayerId) -> Vec<PlayerId> {
    let mut owners = Vec::new();
    for &((x, y), d) in hurt {
        let c = g.map.plots[g.map.plot_idx(x, y).unwrap()].plot_city.expect("the city stands");
        assert_ne!(g.cities[c].owner, host, "the city was passed on");
        let guards = g.city_guard_units(c);
        assert!(!guards.is_empty(), "the squad passed on");
        assert!(guards.iter().all(|&u| g.units[u].damage == d), "each guard keeps its damage");
        owners.push(g.cities[c].owner);
    }
    owners
}

#[test]
fn a_dissolutions_drafted_and_unclaimed_cities_keep_their_guards_as_they_stood() {
    // Drafted (the default picks) and unclaimed (no picks: to the barbarians, there is no victim).
    for picks in [None, Some(vec![])] {
        let drafted = picks.is_none();
        let mut g = game(Arc::new(Script { picks, ..Default::default() }));
        let id = call(&mut g, &[A, B]);
        let host = host_of(&g, id);
        credit_both(&mut g, id, 2, 6);
        host_takes_target_cities(&mut g, host);
        if drafted {
            g.players[host].gold = 101; // as in the budgets test: every city is drafted
        }
        let hurt = hurt_host_guards(&mut g, host);
        g.crusade_dissolve(id, Dissolution::Term);
        let owners = assert_guards_kept(&g, &hurt, host);
        if drafted {
            assert!(owners.iter().all(|&o| o == A || o == B), "drafted by the lenders: {owners:?}");
        } else {
            assert!(owners.iter().all(|&o| o == g.barbarian_player()), "unclaimed: {owners:?}");
        }
    }
}

#[test]
fn a_loans_spoils_keep_their_guards_as_they_stood() {
    let (mut g, _) = loan_game();
    unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    let s = g.crusade_unit_force(g.players[A].units[0]);
    let id = propose(&mut g, A, s, 20);
    let host = host_of(&g, id);
    host_takes_target_cities(&mut g, host);
    let hurt = hurt_host_guards(&mut g, host);
    g.crusade_dissolve(id, Dissolution::Term);
    let owners = assert_guards_kept(&g, &hurt, host);
    assert!(owners.iter().all(|&o| o == B), "the borrower has the spoils");
}

#[test]
fn a_victims_recaptured_city_returns_at_once_and_never_enters_the_pool() {
    let mut g = game(Arc::new(Script { picks: Some(vec![]), ..Default::default() }));
    // B is the victim: T took B's city.
    let bc = g.players[B].cities[0];
    g.player_acquire_city(T, bc, true, false, true);
    let target = g.players[T].team;
    let id = g.crusade_call(CrusadeKind::Direct, target, Some(B), Objective::Recover, 30, 5, &[A]).unwrap();
    let host = host_of(&g, id);
    // (the Recover list is filled as the target takes victim cities; the city was taken before
    // the call, so its original owner identifies it)
    let u = unit(&mut g, A, "UNIT_WARRIOR", 4, 10);
    g.crusade_lend(id, A, &[u]).unwrap();
    let hu = g.players[host].units[0];
    for d in g.map.plots[g.map.plot_idx(3, 10).unwrap()].units.clone() {
        g.unit_kill(d, false, None);
    }
    g.unit_set_xy(hu, 3, 10, false);
    let city = g.map.plots[g.map.plot_idx(3, 10).unwrap()].plot_city.unwrap();
    assert_eq!(g.cities[city].owner, B, "returned to the victim at once");
    // Its guards (docs/SIEGES.md): a city just conquered, handed on, has the conquest's squad.
    let weak = (g.d.defines.max_hit_points * g.d.defines.guard_conquest_hp_percent / 100).max(1);
    let guards = g.city_guard_units(city);
    assert_eq!(guards.len() as i32, g.city_guard_cap(city));
    assert!(guards.iter().all(|&u| g.unit_curr_hit_points(u) == weak), "the conquest's weak guards");
    assert!(g.players[host].cities.is_empty());
    g.crusade_dissolve(id, Dissolution::Objective);
    assert_eq!(g.crusade_reports.last().unwrap().pool, 0, "never entered the pool");
}

#[test]
fn dissolution_fires_on_objective_term_and_last_unit() {
    let target_city = |g: &Game| g.players[T].cities[0];
    // Objective: the listed city is taken.
    let mut g = game(Arc::new(Script::default()));
    let tc = target_city(&g);
    let plot = g.city_plot(tc);
    let target = g.players[T].team;
    let id = g.crusade_call(CrusadeKind::Direct, target, None, Objective::Capture(vec![plot]), 30, 5, &[A]).unwrap();
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let host = host_of(&g, id);
    assert_eq!(g.crusade_dissolution_due(g.crusade_index(id).unwrap()), None);
    g.player_acquire_city(host, tc, true, false, true);
    assert_eq!(g.crusade_dissolution_due(g.crusade_index(id).unwrap()), Some(Dissolution::Objective));
    g.crusade_do_turn();
    assert!(g.crusade(id).is_none());
    assert_eq!(g.crusade_reports.last().unwrap().reason, Dissolution::Objective);

    // Term.
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let end = g.crusade(id).unwrap().end_turn;
    g.set_game_turn(end + 1);
    g.crusade_do_turn();
    assert_eq!(g.crusade_reports.last().unwrap().reason, Dissolution::Term);

    // Last unit lost.
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let host = host_of(&g, id);
    let hu = g.players[host].units[0];
    g.unit_kill(hu, false, Some(T));
    g.crusade_do_turn();
    assert_eq!(g.crusade_reports.last().unwrap().reason, Dissolution::NoUnits);
    assert!(!g.players[host].alive);
}

/// A unit made in an enemy's city takes it, so a lent one must not stand in another team's; and a
/// caravan has no part in a war.
#[test]
fn a_caravan_and_a_unit_in_another_teams_city_cannot_be_lent() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let caravan = unit(&mut g, A, "UNIT_CARAVAN", 3, 4);
    let guest = unit(&mut g, A, "UNIT_WARRIOR", 3, 10);
    let home = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    assert!(g.unit_plot_opt(guest).is_some_and(|p| g.map.plots[p].plot_city.is_some_and(|c| g.cities[c].owner == B)), "a guest in B's city");
    assert!(!g.crusade_unit_lendable(caravan));
    assert!(!g.crusade_unit_lendable(guest));
    assert!(g.crusade_lend(id, A, &[guest]).is_err());
    assert!(g.crusade_unit_lendable(home), "its own city is no bar");
    g.crusade_lend(id, A, &[home]).unwrap();
}

/// A Host unit with no lender dies when the crusade ends and drops its item, which must not stay
/// with the Host: the next crusade reuses the slot.
#[test]
fn an_item_dropped_as_a_crusade_ends_lies_on_the_ground() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let host = host_of(&g, id);
    let hu = unit(&mut g, host, "UNIT_WARRIOR", 14, 6);
    let item = g.d.t::<UnitType>("EQUIPMENT_ATHAME");
    let held = g.d.units[item].equipment_promotion.expect("the item's promotion");
    g.unit_set_has_promotion(hu, held, true);
    g.crusade_dissolve(id, Dissolution::Term);
    assert!(g.players[host].units.is_empty(), "nothing stays the Host's");
    let plot = g.map.plot_idx(14, 6).unwrap();
    let lying: Vec<UnitId> = g.map.plots[plot].units.clone();
    assert_eq!(lying.len(), 1);
    assert_eq!((g.units[lying[0]].unit_type, g.units[lying[0]].owner), (item, g.barbarian_player()));
    call(&mut g, &[A]);
    assert!(g.map.plot_ids().all(|p| g.map.plots[p].units.iter().all(|&u| g.units.contains(u))), "no plot lists a unit that is gone");
}

#[test]
fn survivors_and_heroes_return_home_with_their_promotions() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 20, 4);
    let promo = g.d.t::<PromotionType>("PROMOTION_COMBAT1");
    g.crusade_lend(id, A, &[u]).unwrap();
    let host = host_of(&g, id);
    let hu = g.players[host].units[0];
    g.unit_set_has_promotion(hu, promo, true); // earned inside the Host
    g.units[hu].experience = 7;
    // A hero (immortal: the usual escape rule): dies mid-crusade and escapes home.
    let hero = g.d.t::<UnitType>("UNIT_CHAMPION");
    let h = g.player_init_unit(A, hero, 3, 4, Some(UnitAIType::UNITAI_ATTACK), None);
    let immortal = g.d.t::<PromotionType>("PROMOTION_IMMORTAL");
    g.unit_set_has_promotion(h, immortal, true);
    g.crusade_lend(id, A, &[h]).unwrap();
    let hh = *g.players[host].units.iter().find(|&&x| g.units[x].unit_type == hero).unwrap();
    g.unit_kill(hh, false, Some(T));
    let home_hero = *g.players[A].units.iter().find(|&&x| g.units[x].unit_type == hero).expect("the hero escaped to its lender");
    assert!(g.units[home_hero].lent.is_none());
    let capital = g.players[A].capital_city.unwrap();
    assert_eq!((g.units[home_hero].x, g.units[home_hero].y), (g.cities[capital].x, g.cities[capital].y), "reborn in the lender's capital");

    g.crusade_dissolve(id, Dissolution::Term);
    let back = *g.players[A].units.iter().find(|&&x| g.units[x].unit_type == g.d.t::<UnitType>("UNIT_WARRIOR")).unwrap();
    assert!(g.units[back].has_promotion[promo], "kept the promotion earned in the Host");
    assert_eq!(g.units[back].experience, 7);
    assert_eq!((g.units[back].x, g.units[back].y), (3, 4), "placed in the lender's nearest city");
}

#[test]
fn a_lent_hero_killed_by_harm_escapes_home_alive() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    let hero = g.d.t::<UnitType>("UNIT_CHAMPION");
    let h = unit(&mut g, A, "UNIT_CHAMPION", 3, 4);
    let immortal = g.d.t::<PromotionType>("PROMOTION_IMMORTAL");
    g.unit_set_has_promotion(h, immortal, true);
    g.crusade_lend(id, A, &[u, h]).unwrap();
    let host = host_of(&g, id);
    let hh = *g.players[host].units.iter().find(|&&x| g.units[x].unit_type == hero).unwrap();
    g.unit_set_has_promotion(hh, g.d.t::<PromotionType>("PROMOTION_HERO"), true);
    g.unit_set_damage(hh, g.d.defines.max_hit_points, Some(T));
    g.unit_do_delayed_death(hh);
    assert!(!g.units.contains(hh));
    let home = *g.players[A].units.iter().find(|&&x| g.units[x].unit_type == hero).expect("the hero escaped to its lender");
    assert!(!g.units[home].death_delay, "it is not dying again");
    assert_eq!(g.units[home].damage, 75);
    assert!(g.players[host].recovering.is_empty(), "and the Host remembers no second one");
}

#[test]
fn refusing_or_ignoring_a_council_call_costs_standing() {
    let mut g = game(Arc::new(Script { pledge: Some(Pledge::Refuse), ..Default::default() }));
    let vs = VoteSourceType(0);
    for p in [A, B] {
        g.players[p].loyal_member[vs] = true;
    }
    g.controllers[B] = Arc::new(Script::default()); // B never answers
    let target = g.players[T].team;
    let id = g.crusade_call(CrusadeKind::Council(vs), target, None, Objective::Term, 30, 3, &[A, B]).unwrap();
    let anger_before: i32 = g.players[A].cities.iter().map(|&c| g.cities[c].defy_resolution_anger_timer).sum();
    let deadline = g.crusade(id).unwrap().deadline_turn;
    g.set_game_turn(deadline);
    g.crusade_do_turn();
    for p in [A, B] {
        assert!(!g.players[p].loyal_member[vs], "player {p:?} lost its loyal standing");
        let anger: i32 = g.players[p].cities.iter().map(|&c| g.cities[c].defy_resolution_anger_timer).sum();
        assert!(anger > anger_before, "player {p:?} has defiance anger");
    }
}

// ---- allied loans ----

fn loan_game() -> (Game, Arc<Script>) {
    let script = Arc::new(Script { accept_loans: true, ..Default::default() });
    let mut g = game(script.clone());
    let (tb, tt) = (g.players[B].team, g.players[T].team);
    g.team_declare_war(tb, tt, false, None); // B is at war with T and borrows
    g.players[B].gold = 1000;
    (g, script)
}

fn propose(g: &mut Game, lender: PlayerId, strength: i32, duration: i32) -> CrusadeId {
    let target = g.players[T].team;
    let terms = LoanTerms { lender, borrower: B, target, mission: LoanMission::Attack, strength, duration };
    let p = LoanProposal { terms, from: B, lender_gives: vec![], borrower_gives: vec![] };
    let (answer, id) = g.loan_propose(&p).expect("valid loan");
    assert_eq!(answer, LoanAnswer::Accept);
    id.expect("loan made")
}

#[test]
fn an_accepted_loan_moves_units_to_a_general_at_war_with_the_target_and_leaves_the_lender_at_peace() {
    let (mut g, _) = loan_game();
    for _ in 0..3 {
        unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    }
    let one = g.crusade_unit_force(g.players[A].units[0]);
    let id = propose(&mut g, A, 2 * one, 5);
    let host = host_of(&g, id);
    let (ta, tt) = (g.players[A].team, g.players[T].team);
    assert!(g.at_war(g.players[host].team, tt), "the general fights the target");
    assert!(!g.at_war(ta, tt), "the lender is not");
    assert_eq!(g.players[host].units.len(), 2, "the agreed strength was lent");
    assert_eq!(g.players[A].units.len(), 1);
}

#[test]
fn loan_survivors_return_home_with_promotions_when_the_term_ends() {
    let (mut g, _) = loan_game();
    unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    let s = g.crusade_unit_force(g.players[A].units[0]);
    let id = propose(&mut g, A, s, 4);
    let host = host_of(&g, id);
    let hu = g.players[host].units[0];
    let promo = g.d.t::<PromotionType>("PROMOTION_COMBAT1");
    g.unit_set_has_promotion(hu, promo, true);
    let end = g.crusade(id).unwrap().lenders[0].term_end;
    for turn in g.game_turn() + 1..=end + 1 {
        g.set_game_turn(turn);
        g.crusade_do_turn();
    }
    assert!(g.crusade(id).is_none(), "the general dissolved when its only loan ended");
    let back = g.players[A].units[0];
    assert!(g.units[back].has_promotion[promo]);
}

#[test]
fn two_allies_lending_against_the_same_target_share_one_general() {
    let (mut g, _) = loan_game();
    unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    unit(&mut g, C, "UNIT_WARRIOR", 12, 12);
    let s = g.crusade_unit_force(g.players[A].units[0]);
    let id1 = propose(&mut g, A, s, 5);
    let id2 = propose(&mut g, C, s, 8);
    assert_eq!(id1, id2, "one general per borrower and target");
    let host = host_of(&g, id1);
    assert_eq!(g.players[host].units.len(), 2, "both allies' units serve under it");
    assert_eq!(g.crusades.len(), 1);
    // Each lender's units leave when its own term ends.
    let end_a = g.crusade(id1).unwrap().lenders.iter().find(|l| l.player == A).unwrap().term_end;
    g.set_game_turn(end_a + 1);
    g.crusade_do_turn();
    assert!(g.crusade(id1).is_some(), "C's loan still runs");
    assert_eq!(g.players[A].units.len(), 1, "A's unit went home");
    assert_eq!(g.players[host].units.len(), 1);
}

#[test]
fn the_borrower_making_peace_ends_the_loan_early() {
    let (mut g, _) = loan_game();
    unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    let s = g.crusade_unit_force(g.players[A].units[0]);
    let id = propose(&mut g, A, s, 20);
    let (tb, tt) = (g.players[B].team, g.players[T].team);
    g.team_make_peace(tb, tt, true);
    g.crusade_do_turn();
    assert!(g.crusade(id).is_none());
    assert_eq!(g.crusade_reports.last().unwrap().reason, Dissolution::LoansEnded);
    assert_eq!(g.players[A].units.len(), 1, "the units went home");
}

#[test]
fn cities_the_general_captures_go_to_the_borrower() {
    let (mut g, _) = loan_game();
    unit(&mut g, A, "UNIT_WARRIOR", 20, 4);
    let s = g.crusade_unit_force(g.players[A].units[0]);
    let id = propose(&mut g, A, s, 20);
    let host = host_of(&g, id);
    let hu = g.players[host].units[0];
    let plot = g.map.plot_idx(24, 4).unwrap();
    for d in g.map.plots[plot].units.clone() {
        g.unit_kill(d, false, None);
    }
    g.unit_set_xy(hu, 24, 4, false);
    let city = g.map.plots[plot].plot_city.unwrap();
    assert_eq!(g.cities[city].owner, B);
}

#[test]
fn a_saved_game_keeps_the_crusade() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A, B]);
    let u = unit(&mut g, A, "UNIT_WARRIOR", 3, 4);
    g.crusade_lend(id, A, &[u]).unwrap();
    let bytes = g.save();
    let h = Game::load(g.d, &bytes).expect("loads");
    assert_eq!(h.crusades, g.crusades);
    assert_eq!(h.save(), bytes);
    let host = host_of(&h, id);
    assert!(h.units[h.players[host].units[0]].lent.is_some());
}

#[test]
fn a_passed_council_war_resolution_calls_members_to_dedicate_instead_of_declaring() {
    let mut g = game(Arc::new(Script::default()));
    let d = g.d;
    let over = d.t::<VoteSourceType>("DIPLOVOTE_OVERCOUNCIL");
    let civic = d.vote_sources[over].civic.expect("the Overcouncil has a civic");
    let option = d.civics[civic].civic_option_type.unwrap();
    for p in [A, B, T] {
        g.player_set_civics(p, option, Some(civic));
        assert!(g.player_is_voting_member(p, over));
    }
    let war = d.t::<VoteType>("VOTE_FORCE_WAR");
    let data = ffh_core::structs::VoteTriggeredData {
        id: VoteId(1),
        vote_source: over,
        vote_option: ffh_core::structs::VoteSelectionSubData { vote: war, player: Some(T), city: None, other_player: None, text: String::new() },
    };
    g.process_vote(&data, 1);
    assert_eq!(g.crusades.len(), 1, "the resolution called a crusade");
    let c = &g.crusades[0];
    assert_eq!(c.kind, CrusadeKind::Council(over));
    assert_eq!(c.target, g.players[T].team);
    let called: Vec<PlayerId> = c.calls.iter().map(|c| c.player).collect();
    assert_eq!(called, vec![A, B], "the members other than the target are called");
    assert!(c.calls.iter().all(|c| c.obligation > 0 || g.crusade_military_strength(c.player) == 0));
    let tt = g.players[T].team;
    assert!(!g.at_war(g.players[A].team, tt) && !g.at_war(g.players[B].team, tt), "nobody declared: they dedicate forces or defy");
}

/// The council's ballot names what its war resolution does (the entity audit, F535).
#[test]
fn the_councils_war_resolution_is_offered_as_a_crusade() {
    let mut g = game(Arc::new(Script::default()));
    let d = g.d;
    let over = d.t::<VoteSourceType>("DIPLOVOTE_OVERCOUNCIL");
    let civic = d.vote_sources[over].civic.expect("the Overcouncil has a civic");
    let option = d.civics[civic].civic_option_type.unwrap();
    for p in [A, B] {
        g.player_set_civics(p, option, Some(civic));
        g.players[p].loyal_member[over] = true;
        assert!(g.player_is_full_member(p, over));
    }
    // A non-member can be named once it is at war with a member.
    let (ta, tt) = (g.players[A].team, g.players[T].team);
    g.teams[ta].at_war[tt] = true;
    g.teams[tt].at_war[ta] = true;
    let id = g.add_vote_selection(over).expect("there are resolutions to choose");
    let war = d.t::<VoteType>("VOTE_FORCE_WAR");
    let options = &g.vote_selection(id).unwrap().vote_options;
    let named = options.iter().find(|o| o.vote == war && o.player == Some(T)).expect("the war resolution against T");
    assert!(named.text.starts_with("Call a crusade against "), "{}", named.text);
}

#[test]
fn a_crusade_called_between_turns_does_not_start_the_hosts_turn_out_of_order() {
    let mut g = game(Arc::new(Script::default()));
    // (as at the start of a game turn, when the council votes are counted)
    for p in g.player_ids() {
        if g.players[p].turn_active {
            g.player_set_turn_active(p, false, false);
        }
    }
    assert_eq!(g.num_game_turn_active, 0);
    let id = call(&mut g, &[A]);
    let host = host_of(&g, id);
    assert!(!g.players[host].turn_active, "the Host waits for its slot");
    assert_eq!(g.num_game_turn_active, 0);
}

/// A loan is priced like any trade: an ongoing payment (here gold per turn) runs as long as the
/// loan -- its deal ends with the loan -- and a payment cancelled ends the loan early.
#[test]
fn a_loans_ongoing_payment_runs_as_long_as_the_loan() {
    let (mut g, _) = loan_game();
    let d = g.d;
    let tech = d.techs.keys().find(|&t| d.techs[t].gold_trading).expect("a gold-trading tech");
    for p in [A, B] {
        let t = g.players[p].team;
        g.team_set_has_tech(t, tech, true, None, false, false);
    }
    let target = g.players[T].team;
    let gpt = ffh_core::structs::TradeData { item_type: TradeableItem::TRADE_GOLD_PER_TURN, data: 2, offering: false, hidden: false };
    let loan = |g: &mut Game| {
        unit(g, A, "UNIT_WARRIOR", 3, 4);
        let one = g.crusade_unit_force(*g.players[A].units.last().unwrap());
        let terms = LoanTerms { lender: A, borrower: B, target, mission: LoanMission::Attack, strength: one, duration: 4 };
        let p = LoanProposal { terms, from: B, lender_gives: vec![], borrower_gives: vec![gpt.clone()] };
        let (answer, id) = g.loan_propose(&p).expect("valid loan");
        assert_eq!(answer, LoanAnswer::Accept);
        let id = id.expect("loan made");
        let deals = g.crusade(id).unwrap().lenders[0].deals.clone();
        assert_eq!(deals.len(), 1, "the gold per turn stands as a deal tied to the loan");
        assert!(g.deals.contains(deals[0]));
        (id, deals[0])
    };

    // The term runs out: the payment stops with the loan.
    let (id, deal) = loan(&mut g);
    let end = g.crusade(id).unwrap().lenders[0].term_end;
    for turn in g.game_turn() + 1..=end + 1 {
        g.set_game_turn(turn);
        g.crusade_do_turn();
    }
    assert!(g.crusade(id).is_none(), "the loan ended");
    assert!(!g.deals.contains(deal), "its payment ended with it");

    // The payment cancelled: the loan ends early, the units go home.
    let (id, deal) = loan(&mut g);
    let host = host_of(&g, id);
    assert_eq!(g.players[host].units.len(), 1);
    g.deal_kill(deal, true);
    let turn = g.game_turn() + 1;
    g.set_game_turn(turn);
    g.crusade_do_turn();
    assert!(g.crusade(id).is_none_or(|c| c.lenders.iter().all(|l| l.term_end < turn)), "the loan ended early");
    assert!(g.players[host].units.is_empty() || !g.players[host].alive, "its units went home");
}

/// Ascension gives the Godslayer to a civilization, never to a crusade's Host (F1698).
#[test]
fn ascension_arms_a_rival_not_the_host() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    // The Host's rank would win every draw.
    for p in [A, B, T, C] {
        g.players[p].human = false;
        g.player_rank[p] = 19;
    }
    g.player_rank[host] = 0;
    let capital = g.player_get_capital_city(C).expect("C has a capital");
    let ascension = g.d.t::<ProjectType>("PROJECT_ASCENSION");
    g.ev_project_built(capital, ascension);
    let godslayer = g.d.t::<UnitType>("EQUIPMENT_GODSLAYER");
    let owners: Vec<PlayerId> = g.units.iter().filter(|(_, u)| u.unit_type == godslayer).map(|(_, u)| u.owner).collect();
    assert_eq!(owners.len(), 1, "a rival has it");
    assert!([A, B, T].contains(&owners[0]));
}

/// Auric Ascended lent to a crusade and back is still the Auric of the Endless Winter, and still
/// his lender's.
#[test]
fn a_lent_auric_keeps_the_endless_winter() {
    let mut g = game(Arc::new(Script::default()));
    let id = call(&mut g, &[A]);
    let host = host_of(&g, id);
    let capital = g.player_get_capital_city(A).expect("A has a capital");
    g.ev_project_built(capital, g.d.t::<ProjectType>("PROJECT_ASCENSION"));
    let team = Some(g.players[A].team);
    let auric = g.winter().expect("the winter began").auric;
    assert_eq!(g.winter_holder(), team);
    g.crusade_lend(id, A, &[auric]).unwrap();
    let lent = g.winter().expect("he lives").auric;
    assert_eq!((g.units[lent].owner, g.winter_player()), (host, Some(A)));
    assert_eq!(g.winter_holder(), team);
    g.unit_kill(lent, false, None);
    assert!(g.winter().is_none());
}

/// Ascension's Godslayer goes to a rival who can fight Auric: never to the builder's vassal, its
/// master or its fellow vassal, whatever their rank.
#[test]
fn ascension_arms_nobody_of_the_builders_bloc() {
    for builder in [C, B] {
        let mut g = game(Arc::new(Script::default()));
        let master = g.players[C].team;
        for vassal in [A, B] {
            let t = g.players[vassal].team;
            g.team_set_vassal(t, master, true, false);
        }
        // The bloc's rank would win every draw.
        for p in [A, B, T, C] {
            g.players[p].human = false;
            g.player_rank[p] = 0;
        }
        g.player_rank[T] = 19;
        let capital = g.player_get_capital_city(builder).expect("the builder has a capital");
        let ascension = g.d.t::<ProjectType>("PROJECT_ASCENSION");
        g.ev_project_built(capital, ascension);
        let godslayer = g.d.t::<UnitType>("EQUIPMENT_GODSLAYER");
        let owners: Vec<PlayerId> = g.units.iter().filter(|(_, u)| u.unit_type == godslayer).map(|(_, u)| u.owner).collect();
        assert_eq!(owners, vec![T], "built by {builder:?}");
    }
}

/// A unit that abandons a civilization without its state religion answers to its lender's, not the
/// Host's, and counts once among the units ever made, wherever it goes.
#[test]
fn a_lent_unit_keeps_faith_with_its_lender() {
    let mut g = game(Arc::new(Script::default()));
    let order = g.d.t::<ReligionType>("RELIGION_THE_ORDER");
    g.player_set_last_state_religion(A, Some(order));
    assert_eq!(g.player_get_state_religion(A), Some(order));
    let id = call(&mut g, &[A]);
    let valin = unit(&mut g, A, "UNIT_VALIN", 3, 4);
    let class = g.d.units[g.units[valin].unit_type].unit_class_type.unwrap();
    g.crusade_lend(id, A, &[valin]).unwrap();
    let host = host_of(&g, id);
    assert_ne!(g.player_get_state_religion(host), Some(order));
    let lent = g.players[host].units[0];
    assert_eq!(g.unit_class_created_count[class], 1);
    g.unit_do_turn(lent);
    assert!(g.units.contains(lent) && !g.units[lent].death_delay, "he stays");
    // His lender leaves the Order: so does he, and he can be trained again.
    g.player_set_last_state_religion(A, None);
    g.unit_do_turn(lent);
    assert!(!g.units.contains(lent) || g.units[lent].death_delay, "he leaves");
    assert_eq!(g.unit_class_created_count[class], 0);
}

/// A Host has its target's civilization type but is no civilization of its own: it has no world
/// ritual, no Gilded Legion chooses it, and Name the Tithe does not name it (the entity audit,
/// F1866, F1868, F1869).
#[test]
fn a_host_is_no_civilization_to_list_or_choose() {
    use ffh_core::ffh::world_ritual_spells::small::tithe_target_ok;
    let mut g = game(Arc::new(Script::default()));
    let calabim = g.d.t::<CivilizationType>("CIVILIZATION_CALABIM");
    g.setup.players[T.idx()].civ = Some(calabim);
    g.setup.players[A.idx()].civ = Some(g.d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    assert!(g.players[host].alive && g.player_get_civilization_type(host) == Some(calabim));
    let (ta, tt, th) = (g.players[A].team, g.players[T].team, g.players[host].team);
    g.team_meet(ta, th, false);

    let rituals: Vec<PlayerId> = g.world_rituals().iter().map(|r| r.player).collect();
    assert!(rituals.contains(&T) && !rituals.contains(&host), "{rituals:?}");
    let choices = g.legion_civ_choices(A);
    assert!(choices.contains(&T) && !choices.contains(&host), "{choices:?}");
    assert!(g.teams[tt].at_war[th] && g.teams[tt].has_met[th]);
    assert!(!tithe_target_ok(&g, T, host));
    assert!(tithe_target_ok(&g, T, A), "a rival it may declare war on");
}

/// What the rules give the Infernals never goes to the Host of a crusade against them: Hellfire's
/// Champions, units gifted to the civilization, Carcosa (the entity audit, F1870).
#[test]
fn what_is_the_infernals_is_not_their_crusaders() {
    let mut g = game(Arc::new(Script::default()));
    let d = g.d;
    let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
    for p in [A, B, C] {
        g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    }
    g.setup.players[T.idx()].civ = Some(infernal);
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    assert!(host > T && g.player_get_civilization_type(host) == Some(infernal), "the later slot");
    assert_eq!(g.infernal_player(), Some(T));
    assert_eq!(g.cf_get_civilization(infernal), Some(T));
    let (tt, th) = (g.players[T].team, g.players[host].team);
    let demons = g.demonic_winners();
    assert!(demons.contains(&tt) && !demons.contains(&th), "a Host wins no ending: {demons:?}");

    let champion = d.t::<UnitType>("UNIT_CHAMPION");
    let site = g.map.plot_ids().find(|&q| ffh_core::ffh::cards::world::free_site(&g, q, None)).expect("a free tile");
    // Hellfire, left to fail (2% of the tiles each time); its own guards, demons of the barbarians, aside.
    for _ in 0..20 {
        let i = g.doom_put("DOOM_HELLFIRE", 0, site);
        g.doom_start(i);
        for u in g.doom.slots[i].guards.clone() {
            g.unit_kill(u, false, None);
        }
        g.doom.slots[i].ends = Some(g.game_turn());
        g.doom_do_turn();
    }
    let owners: Vec<PlayerId> = g.units.iter().filter(|(_, u)| u.unit_type == champion).map(|(_, u)| u.owner).collect();
    assert!(!owners.is_empty() && owners.iter().all(|&p| p == T), "{owners:?}");

    // The Host holds their cities: a unit meant for the Infernals is not its.
    host_takes_target_cities(&mut g, host);
    let before = g.players[host].units.len();
    g.cf_gift_unit(champion, infernal, 0, None, None);
    assert_eq!(g.players[host].units.len(), before);
    // No Infernals left but their crusaders: none.
    g.setup.players[T.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    assert!(g.players[host].alive);
    assert_eq!(g.infernal_player(), None);
    assert_eq!(g.cf_get_civilization(infernal), None);
    // So Hyborem's Contract has nobody to make it with.
    g.player_set_last_state_religion(A, Some(d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL")));
    let (home, contract) = (g.players[A].cities[0], g.contract_project().expect("Hyborem's Contract"));
    assert_eq!(g.py_create_refusal(home, contract, false, false), Some(ffh_core::city::refusal::PyCreateRefusal::NoInfernals));
}

/// No event names a crusade's Host, and it is counted among no civilizations: not in the share that
/// knows a technology, nor among the cities that shame a civilization out of its civic (the entity
/// audit, F1899, F1907).
#[test]
fn events_and_shares_of_the_civilizations_pass_over_a_host() {
    let mut g = game(Arc::new(Script::default()));
    let d = g.d;
    let (ta, tb) = (g.players[A].team, g.players[B].team);
    let tech = d.t::<TechType>("TECH_SORCERY");
    for p in [B, C] {
        g.teams[g.players[p].team].has_tech[tech] = true;
    }
    let republic = d.t::<CivicType>("CIVIC_REPUBLIC");
    let government = d.civics[republic].civic_option_type.unwrap();
    g.players[B].civics[government] = Some(republic);
    let known = g.player_research_modifier_parts(A, tech).known_by_others;
    assert_eq!(known, d.defines.tech_cost_total_known_team_modifier * 2 / 4, "two of four know it");
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    let th = g.players[host].team;
    g.team_meet(ta, th, false);
    g.team_meet(tb, th, false);
    assert_eq!(g.player_research_modifier_parts(A, tech).known_by_others, known, "the Host is not a fifth");

    // Switch Civilizations wants an AI player at peace, Great Mediator one at war.
    let switch = d.t::<EventTriggerType>("EVENTTRIGGER_SWITCH_CIVS");
    g.players[C].human = false;
    assert!(g.player_can_trigger(C, switch, A, None), "a civilization");
    assert!(!g.player_can_trigger(host, switch, A, None), "its crusaders");
    let mediator = d.t::<EventTriggerType>("EVENTTRIGGER_GREAT_MEDIATOR");
    assert!(g.teams[th].at_war[g.players[T].team]);
    assert!(!g.player_can_trigger(host, mediator, T, None));

    // The Host takes the target's two cities: B's city, a republic, is one of the two that others hold.
    host_takes_target_cities(&mut g, host);
    let anger = d.civics[republic].civic_percent_anger;
    assert!(anger > 0);
    assert_eq!(g.player_get_civic_percent_anger(A, republic, false), anger / 2, "half of the others' cities");
}

/// The Host of a crusade against the Scorched Host, the Infernals or the Mercurians has their
/// civilization type and none of their powers: the cities it takes keep their religions and gain no
/// demonic building, and its kills raise no Cinder Angel (the entity audit, F1902).
#[test]
fn a_host_has_none_of_its_targets_powers() {
    use ffh_core::ffh::cards::new_civs_2 as nc;
    let d = ffh_data::global();
    let (order, veil) = (d.t::<ReligionType>("RELIGION_THE_ORDER"), d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
    for (civ, faith) in [("CIVILIZATION_SCORCHED_HOST", order), ("CIVILIZATION_INFERNAL", order), ("CIVILIZATION_MERCURIANS", veil)] {
        let mut g = game(Arc::new(Script::default()));
        for p in [A, B, C] {
            g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
        }
        g.setup.players[T.idx()].civ = Some(d.t::<CivilizationType>(civ));
        let id = call(&mut g, &[A, B]);
        let host = host_of(&g, id);
        assert_eq!(g.player_get_civilization_type(host), g.player_get_civilization_type(T));
        assert_eq!(nc::is_scorched_host(&g, T), civ == "CIVILIZATION_SCORCHED_HOST");
        assert!(!nc::is_scorched_host(&g, host), "{civ}");
        assert!(g.player_cities_drop_religion(T, faith), "{civ}");
        assert!(!g.player_cities_drop_religion(host, faith), "{civ}");
        for c in g.players[T].cities.clone() {
            g.city_set_has_religion(c, faith, true, false, false);
        }
        host_takes_target_cities(&mut g, host);
        for c in g.players[host].cities.clone() {
            g.ev_city_do_turn(c, host);
            assert!(g.cities[c].has_religion[faith], "{civ}: the city keeps its faith");
            assert_eq!(g.cities[c].has_religion[veil], faith == veil, "{civ}: and gains none");
            assert_eq!(g.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_DEMONIC_CITIZENS")], 0, "{civ}");
        }
        if civ == "CIVILIZATION_SCORCHED_HOST" {
            let demon = unit(&mut g, C, "UNIT_WARRIOR", 12, 12);
            g.unit_set_has_promotion(demon, d.t::<PromotionType>("PROMOTION_DEMON"), true);
            let (theirs, crusader) = (unit(&mut g, T, "UNIT_WARRIOR", 20, 7), unit(&mut g, host, "UNIT_WARRIOR", 18, 7));
            assert_eq!(nc::scorched_battle_pyre(&g, [(theirs, demon)].into_iter()), [(T, 1)]);
            assert!(nc::scorched_battle_pyre(&g, [(crusader, demon)].into_iter()).is_empty(), "no Pyre for the crusaders");
        }
    }
}

/// The Host of a crusade against the Khazad keeps no Dwarven Vault: the cities it takes lose
/// theirs, and its turn brings none (the entity audit, F1902).
#[test]
fn a_host_keeps_no_dwarven_vault() {
    let mut g = game(Arc::new(Script::default()));
    let d = g.d;
    for p in [A, B, C] {
        g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    }
    g.setup.players[T.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_KHAZAD"));
    let vaults = |g: &Game, p: PlayerId| -> i32 {
        let levels = ffh_core::ffh::custom::DWARVEN_VAULT_LEVELS;
        g.players[p].cities.iter().map(|&c| levels.iter().map(|&(_, name)| g.cities[c].num_real_building[d.t::<BuildingType>(name)]).sum::<i32>()).sum()
    };
    let id = call(&mut g, &[A, B]);
    let host = host_of(&g, id);
    let turn = g.game_turn();
    g.ev_begin_player_turn(turn, T);
    assert_eq!(vaults(&g, T), 2, "one in each city of the Khazad");
    host_takes_target_cities(&mut g, host);
    assert_eq!(vaults(&g, host), 0);
    g.ev_begin_player_turn(turn, host);
    assert_eq!(vaults(&g, host), 0);
}
