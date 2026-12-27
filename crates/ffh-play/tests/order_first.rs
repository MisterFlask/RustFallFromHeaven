//! The queue's ↑ through the human's command layer (`order_first`, docs/HUMAN.md; ffh-core's
//! `Game::city_order_first`): the order itself moves to the front of the city's own orders, with
//! no question whether the city could order it now, its production and the others' kept, a ritual
//! passed over losing its own as with `push_order`; lead orders keep their place, and an index
//! that no longer holds the order named is refused.

use ffh_core::city::refusal::TrainRefusal;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::command::{self, CmdErr, Command, Ctx, Plan};

const H: PlayerId = PlayerId(0);

/// A duel after `game_init`, player 0's capital founded where its settler stood, its queue empty.
fn game() -> (Game, CityId) {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
    g.game_init();
    let settler = g.players[H].units.iter().copied().find(|&u| g.d.units[g.units[u].unit_type].found).expect("a settler");
    let (x, y) = (g.units[settler].x, g.units[settler].y);
    g.unit_kill(settler, false, None);
    let c = g.player_init_city(H, x, y, true, true);
    g.player_army_sync(H);
    g.city_clear_order_queue(c);
    (g, c)
}

/// Queues an order of the city's own at the end, whatever the city can make.
fn queue(g: &mut Game, c: CityId, order: OrderType, data: i32) {
    g.city_push_order(c, order, data, -1, false, false, true, true);
}

fn orders(g: &Game, c: CityId) -> Vec<(OrderType, i32)> {
    g.cities[c].order_queue.iter().map(|o| (o.order_type, o.data1)).collect()
}

fn first(g: &mut Game, c: CityId, index: i32, (order, data): (OrderType, i32)) -> Result<(), CmdErr> {
    match command::validate(g, H, &Command::OrderFirst { city: c, index, order, data }, &Ctx { events: &[] })? {
        Plan::Apply(a) => {
            command::apply(g, H, &a);
            Ok(())
        }
        other => panic!("{other:?}"),
    }
}

fn refused(r: Result<(), CmdErr>) -> String {
    match r {
        Err(CmdErr::Cannot(s)) => s,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

const TRAIN: OrderType = OrderType::ORDER_TRAIN;
const CONSTRUCT: OrderType = OrderType::ORDER_CONSTRUCT;

/// A unit the city no longer trains (its upgrades have all become available since it was queued)
/// moves like any other order, where `push_order` would refuse it. No production is lost, and the
/// turn's check then upgrades the order as it would have where it stood.
#[test]
fn an_order_the_city_could_not_give_again_moves_with_its_production() {
    let (mut g, c) = game();
    let d = g.d;
    // Every technology and training building: a unit of the city's whose upgrades are all there.
    let team = g.players[H].team;
    for t in d.techs.keys() {
        g.teams[team].has_tech[t] = true;
    }
    let training: Vec<BuildingType> = d.units.keys().filter_map(|u| d.units[u].prereq_building).collect();
    for b in training {
        g.city_set_num_real_building(c, b, 1);
    }
    let outdated = |g: &Game, u: UnitType| matches!(g.city_train_refusal(c, u, false, false, false, false), Some(TrainRefusal::Upgrade(_)));
    let u = d.units.keys().find(|&u| g.city_offers_unit(c, u) && outdated(&g, u)).expect("a unit whose upgrades the city trains");
    let unit = (TRAIN, u.idx() as i32);
    let monument = (CONSTRUCT, d.t::<BuildingType>("BUILDING_MONUMENT").idx() as i32);
    let council = (CONSTRUCT, d.t::<BuildingType>("BUILDING_ELDER_COUNCIL").idx() as i32);
    g.city_clear_order_queue(c);
    for (o, x) in [monument, council, unit] {
        queue(&mut g, c, o, x);
    }
    let stored = BuildingType::from_usize(monument.1 as usize);
    g.cities[c].unit_production[u] = 7;
    g.cities[c].building_production[stored] = 5;
    let push = Command::PushOrder { city: c, order: TRAIN, data: unit.1, alt: false, shift: false, ctrl: true };
    assert!(command::validate(&g, H, &push, &Ctx { events: &[] }).is_err());
    let making = g.players[H].unit_class_making.clone();

    first(&mut g, c, 2, unit).unwrap();
    assert_eq!(orders(&g, c), [unit, monument, council]);
    assert_eq!((g.cities[c].unit_production[u], g.cities[c].building_production[stored]), (7, 5));
    assert_eq!(g.players[H].unit_class_making, making);

    let upgrade = g.city_all_upgrades_available(c, u, 0).unwrap();
    g.city_do_check_production(c);
    assert_eq!(orders(&g, c)[0], (TRAIN, upgrade.idx() as i32));
    assert_eq!(g.cities[c].unit_production[upgrade], 7);
}

/// The index and the order named must agree (the click may be on a queue drawn before the last
/// change); the first order and one past the end do not move. A refusal changes nothing.
#[test]
fn a_stale_index_and_the_first_order_are_refused() {
    let (mut g, c) = game();
    let d = g.d;
    let of = |b: &str| (CONSTRUCT, d.t::<BuildingType>(b).idx() as i32);
    let [a, b, x] = ["BUILDING_MONUMENT", "BUILDING_ELDER_COUNCIL", "BUILDING_TRAINING_YARD"].map(of);
    for (o, t) in [a, b, x] {
        queue(&mut g, c, o, t);
    }
    first(&mut g, c, 2, x).unwrap();
    assert_eq!(orders(&g, c), [x, a, b]);
    // The same click again: index 2 is another order now.
    assert_eq!(refused(first(&mut g, c, 2, x)), "The queue has changed.");
    assert_eq!(refused(first(&mut g, c, 3, x)), "The queue has changed.");
    assert_eq!(refused(first(&mut g, c, -1, x)), "The queue has changed.");
    assert_eq!(refused(first(&mut g, c, 0, x)), "The order is already first.");
    assert_eq!(orders(&g, c), [x, a, b]);
}

/// A ritual under way at the head loses its production when an order passes it, as with
/// `push_order`, and its plot is no longer lit.
#[test]
fn a_ritual_passed_over_loses_its_production() {
    let (mut g, c) = game();
    let ritual = g.player_world_ritual(H).expect("a world ritual");
    let r = (OrderType::ORDER_CREATE, ritual.idx() as i32);
    let unit = (TRAIN, g.d.t::<UnitType>("UNIT_WARRIOR").idx() as i32);
    queue(&mut g, c, r.0, r.1);
    queue(&mut g, c, unit.0, unit.1);
    g.cities[c].project_production[ritual] = 30;
    assert_eq!(g.city_ritual_in_progress(c), Some(ffh_core::ffh::rituals::Ritual::Project(ritual)));
    let plot = g.city_plot(c);
    assert!(g.ritual_sight.iter().any(|(p, _)| *p == plot));

    first(&mut g, c, 1, unit).unwrap();
    assert_eq!(orders(&g, c), [unit, r]);
    assert_eq!(g.cities[c].project_production[ritual], 0);
    assert!(g.ritual_sight.iter().all(|(p, _)| *p != plot));
    // Back in front: nothing to lose, and the plot is lit again.
    first(&mut g, c, 1, r).unwrap();
    assert_eq!(orders(&g, c), [r, unit]);
    assert!(g.ritual_sight.iter().any(|(p, _)| *p == plot));
}

/// Lead orders (a muster's picks here) stay ahead: an own order goes right behind them, and they do
/// not move themselves. A governed city's queue is its governor's.
#[test]
fn lead_orders_and_a_governor_keep_precedence() {
    let (mut g, c) = game();
    let d = g.d;
    let w = d.t::<UnitType>("UNIT_WARRIOR");
    let unit = (TRAIN, w.idx() as i32);
    let of = |b: &str| (CONSTRUCT, d.t::<BuildingType>(b).idx() as i32);
    let [a, b] = ["BUILDING_MONUMENT", "BUILDING_ELDER_COUNCIL"].map(of);
    let plot = g.city_plot(c);
    let army = g.players[H].armies.iter().copied().find(|&a| !g.army_is_fleet(a) && g.army_plot(a) == Some(plot)).expect("an army in the city");
    for (o, t) in [a, b] {
        queue(&mut g, c, o, t);
    }
    g.army_muster(H, army, &[w, w], None).unwrap();
    assert_eq!(orders(&g, c), [unit, unit, a, b]);
    first(&mut g, c, 3, b).unwrap();
    assert_eq!(orders(&g, c), [unit, unit, b, a]);
    assert_eq!(refused(first(&mut g, c, 2, b)), "The order is already first.");
    assert_eq!(refused(first(&mut g, c, 1, unit)), "A lead order keeps its place.");
    assert_eq!(orders(&g, c), [unit, unit, b, a]);

    let (mut g, c) = game();
    for (o, t) in [a, b] {
        queue(&mut g, c, o, t);
    }
    g.cities[c].direct_rule = false;
    assert_eq!(refused(first(&mut g, c, 1, b)), "A governed city's order of production is its governor's.");
}

/// A process at the head stops when an order passes it, and starts when it is put first.
#[test]
fn a_process_runs_only_at_the_head() {
    let (mut g, c) = game();
    let process = g.d.processes.keys().next().expect("a process");
    let p = (OrderType::ORDER_MAINTAIN, process.idx() as i32);
    let unit = (TRAIN, g.d.t::<UnitType>("UNIT_WARRIOR").idx() as i32);
    let idle = g.cities[c].production_to_commerce_modifier;
    queue(&mut g, c, p.0, p.1);
    queue(&mut g, c, unit.0, unit.1);
    let running = g.cities[c].production_to_commerce_modifier;
    assert_ne!(running, idle);
    first(&mut g, c, 1, unit).unwrap();
    assert_eq!(g.cities[c].production_to_commerce_modifier, idle);
    first(&mut g, c, 1, p).unwrap();
    assert_eq!(g.cities[c].production_to_commerce_modifier, running);
}
