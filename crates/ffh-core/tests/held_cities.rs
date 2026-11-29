//! A captured city held for a vassal (docs/VASSALS.md, section 5): the question asked before the
//! conquest's losses, Hold and its refusals, the held city, the hand-over at the holder's turn
//! step in each of its cases, the gift to an existing vassal, and saving; on situations built by
//! hand (no test here relies on how a seeded game goes).

use std::sync::{Arc, Mutex};

use ffh_core::controller::{ConqueredCityChoice, ConqueredCityQuestion, Controller, HoldOffer, HoldRefusal};
use ffh_core::ffh::cards::sundering;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::player::turn::FormVassalRefusal;
use ffh_core::setup::GameSetup;
use ffh_core::utils::set_trade_item;
use ffh_data::*;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

/// What the conqueror's controller saw when it was asked: the city's owner, population and
/// buildings, and the question.
#[derive(Clone, Debug)]
struct Seen {
    owner: PlayerId,
    population: i32,
    buildings: i32,
    question: ConqueredCityQuestion,
}

/// A conqueror that answers every conquered city with `answer` and records what it saw.
struct Asker {
    answer: Mutex<ConqueredCityChoice>,
    seen: Mutex<Vec<Seen>>,
}

impl Controller for Asker {
    fn conquered_city_choice(&self, g: &Game, _p: PlayerId, c: CityId, q: &ConqueredCityQuestion) -> ConqueredCityChoice {
        let city = &g.cities[c];
        let buildings = g.d.buildings.keys().map(|b| city.num_real_building[b]).sum();
        self.seen.lock().unwrap().push(Seen { owner: city.owner, population: city.population, buildings, question: q.clone() });
        *self.answer.lock().unwrap()
    }
}

struct World {
    g: Game,
    asker: Arc<Asker>,
    /// Player 1's capital and the city player 0 takes from it.
    p1_capital: CityId,
    target: CityId,
    /// Player 2's capital and a second city.
    p2_cities: [CityId; 2],
}

/// Three players on one grassland landmass, met, no barbarians: player 0 (one city, the
/// conqueror, answering through [`Asker`]), player 1 (its capital and a city of size 5 with a
/// library, a granary and a market, culture of its own in it), player 2 (two cities). Player 0
/// is at war with player 1.
fn world(answer: ConqueredCityChoice) -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 3, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 60, grid_h: 16, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    let (t0, t1, t2) = (g.players[P0].team, g.players[P1].team, g.players[P2].team);
    g.team_meet(t0, t1, false);
    g.team_meet(t0, t2, false);
    g.team_meet(t1, t2, false);
    g.player_init_city(P0, 3, 7, true, true);
    let p1_capital = g.player_init_city(P1, 18, 7, true, true);
    let target = g.player_init_city(P1, 24, 7, true, true);
    let p2_cities = [g.player_init_city(P2, 40, 7, true, true), g.player_init_city(P2, 46, 7, true, true)];
    for c in [p1_capital, target, p2_cities[0], p2_cities[1]] {
        g.city_set_population(c, 5);
        let owner = g.cities[c].owner;
        g.city_set_culture_times100(c, owner, 5000, true, false);
        for name in ["BUILDINGCLASS_LIBRARY", "BUILDINGCLASS_GRANARY", "BUILDINGCLASS_MARKET"] {
            let civ = g.player_get_civilization_type(owner).unwrap();
            if let Some(b) = d.civ_building(civ, d.t::<BuildingClassType>(name)) {
                g.city_set_num_real_building(c, b, 1);
            }
        }
    }
    g.team_declare_war(t0, t1, false, None);
    let asker = Arc::new(Asker { answer: Mutex::new(answer), seen: Mutex::new(Vec::new()) });
    g.controllers[P0] = asker.clone();
    g.log.enabled = true;
    World { g, asker, p1_capital, target, p2_cities }
}

/// Every building of a city, counted.
fn buildings(g: &Game, c: CityId) -> i32 {
    g.d.buildings.keys().map(|b| g.cities[c].num_real_building[b]).sum()
}

/// The city on the plot of `c` (a city changing hands is a new city object).
fn city_at(g: &Game, plot: PlotIdx) -> CityId {
    g.map.plots[plot].plot_city.expect("a city stands")
}

/// Player `p` takes city `c` by conquest; the new city.
fn conquer(g: &mut Game, p: PlayerId, c: CityId) -> CityId {
    let plot = g.city_plot(c);
    g.player_acquire_city(p, c, true, false, true);
    city_at(g, plot)
}

/// Every leader that could rule a new civilization of `civ` is put in play (a player slot each,
/// counted as having lived), so no leader is free.
fn exhaust_leaders(g: &mut Game, civ: CivilizationType) {
    let mut n = 0;
    while let Some(l) = sundering::faction_leader(g, civ, &[]) {
        let q = g.add_player(l, civ);
        g.players[q].ever_alive = true;
        n += 1;
        assert!(n < 200, "the leaders never run out");
    }
}

fn last_message(g: &Game, p: PlayerId) -> String {
    g.log.entries.iter().rev().find(|e| e.player == Some(p.0)).map(|e| e.text.clone()).unwrap_or_default()
}

#[test]
fn the_question_comes_before_the_losses() {
    let mut w = world(ConqueredCityChoice::Keep);
    let full = buildings(&w.g, w.target);
    assert!(full >= 3);
    let c = conquer(&mut w.g, P0, w.target);
    let seen = w.asker.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "asked once");
    assert_eq!(seen[0].owner, P1, "about the city as it stands, still its old owner's");
    assert_eq!(seen[0].population, 5);
    assert_eq!(seen[0].buildings, full);
    assert_eq!(seen[0].question.hold, HoldOffer::Offered);
    assert_eq!(seen[0].question.keep_losses.population, 1);
    assert!(seen[0].question.keep_losses.at_risk.len() >= 3, "{:?}", seen[0].question.keep_losses);
    assert!(seen[0].question.keep_losses.occupation_turns > 0);
    // Keep: the conquest's losses.
    assert_eq!(w.g.cities[c].owner, P0);
    assert_eq!(w.g.cities[c].population, 4);
    assert!(!w.g.cities[c].held);
    assert!(w.g.city_is_occupation(c));
}

#[test]
fn a_held_city_keeps_everything_and_makes_nothing() {
    let mut w = world(ConqueredCityChoice::Hold);
    let full = buildings(&w.g, w.target);
    let c = conquer(&mut w.g, P0, w.target);
    let g = &mut w.g;
    assert_eq!(g.cities[c].owner, P0);
    assert!(g.cities[c].held && g.city_is_held(c));
    assert_eq!(g.cities[c].population, 5, "no population lost");
    assert_eq!(buildings(g, c), full, "every capturable building kept");
    assert!(!g.city_is_occupation(c), "no occupation turns");
    assert!(g.city_is_disorder(c));
    assert_eq!(g.city_production(c), 0);
    assert_eq!(g.city_food_difference(c, true), 0);
    for k in 0..CommerceType::NUM {
        assert_eq!(g.city_commerce_rate(c, CommerceType::from_usize(k)), 0);
    }
    assert!(!g.city_is_governed(c), "no governor");
    let civ1 = g.player_get_civilization_type(P1);
    assert_eq!(g.city_held_for(c), Some((P1, civ1)));
    assert!(g.city_held_war_on(c));
    let adjective = g.d.text.name(&g.d.civilizations[civ1.unwrap()].adjective_key).to_string();
    let name = g.d.text.name(&g.cities[c].name).to_string();
    assert!(g.log.entries.iter().any(|e| e.text == format!("{name} is held for a {adjective} vassal.")));
    // It cannot be traded, razed, disbanded, given or made a vassal of.
    assert!(!g.player_can_trade_item(P0, P2, &set_trade_item(TradeableItem::TRADE_CITIES, c.0 as i32), false));
    assert!(!g.player_can_raze(P0, c));
    g.city_do_task(c, TaskType::TASK_DISBAND, -1, -1, false, false, false, false);
    g.city_do_task(c, TaskType::TASK_GIFT, P2.0 as i32, -1, false, false, false, false);
    assert!(g.cities.contains(c) && g.cities[c].owner == P0);
    // Its production is never chosen.
    g.city_choose_production(c, None, None, None, false, false);
    assert!(g.cities[c].order_queue.is_empty());
}

#[test]
fn a_held_city_is_refused_to_form_vassal() {
    let mut w = world(ConqueredCityChoice::Hold);
    let g = &mut w.g;
    // Player 0 gets three more cities, then holds the target.
    let mine: Vec<CityId> = [7, 10, 13].iter().map(|&x| g.player_init_city(P0, x, 3, true, true)).collect();
    let c = conquer(g, P0, w.target);
    assert_eq!(g.player_form_vassal_refusal(P0, &[mine[0], mine[1], mine[2]]), None);
    assert_eq!(g.player_form_vassal_refusal(P0, &[mine[0], mine[1], c]), Some(FormVassalRefusal::Held));
    assert_eq!(g.player_form_vassal(P0, &[mine[0], mine[1], c]), None);
}

#[test]
fn hold_refusals_and_hidden_cases() {
    let d = ffh_data::global();
    // No Vassal States: hidden.
    let mut w = world(ConqueredCityChoice::Hold);
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = true;
    assert_eq!(w.g.player_hold_city_refusal(P0, w.target), Some(HoldRefusal::Off));
    assert_eq!(w.g.player_hold_city_offer(P0, w.target), HoldOffer::Hidden);
    let c = conquer(&mut w.g, P0, w.target);
    assert!(!w.g.cities[c].held, "Hold not offered: kept");
    assert_eq!(w.g.cities[c].population, 4);

    // A recapture: hidden.
    let mut w = world(ConqueredCityChoice::Hold);
    w.g.city_set_culture_times100(w.target, P0, 900_000, true, false);
    assert_eq!(w.g.player_hold_city_refusal(P0, w.target), Some(HoldRefusal::Recapture));

    // A vassal holds no city for a vassal: shown, refused.
    let mut w = world(ConqueredCityChoice::Hold);
    let (t0, t2) = (w.g.players[P0].team, w.g.players[P2].team);
    w.g.team_assign_vassal(t2, t0, false);
    assert_eq!(w.g.player_hold_city_refusal(P0, w.target), Some(HoldRefusal::AVassal));
    assert_eq!(w.g.player_hold_city_offer(P0, w.target), HoldOffer::Refused(HoldRefusal::AVassal));
    assert_eq!(HoldRefusal::AVassal.text(d), "A vassal cannot hold a city for a vassal.");

    // No leader of the old owner's civilization free: shown, refused.
    let mut w = world(ConqueredCityChoice::Hold);
    let civ1 = w.g.player_get_civilization_type(P1).unwrap();
    exhaust_leaders(&mut w.g, civ1);
    assert_eq!(w.g.player_hold_city_refusal(P0, w.target), Some(HoldRefusal::NoLeader(civ1)));
    let short = d.text.name(&d.civilizations[civ1].short_description_key).to_string();
    assert_eq!(HoldRefusal::NoLeader(civ1).text(d), format!("No leader of the {short} is free to rule it."));
    let c = conquer(&mut w.g, P0, w.target);
    assert!(!w.g.cities[c].held, "refused: kept");
    let seen = w.asker.seen.lock().unwrap().clone();
    assert!(seen.is_empty(), "an AI is asked only when Hold is offered or a vassal could take the city");

    // The barbarians: hidden.
    let mut w = world(ConqueredCityChoice::Hold);
    let barb = w.g.barbarian_player();
    let bc = w.g.player_init_city(barb, 32, 12, true, true);
    assert_eq!(w.g.player_hold_city_refusal(P0, bc), Some(HoldRefusal::NoCivilization));
}

#[test]
fn a_held_city_taken_again_is_an_ordinary_capture() {
    let mut w = world(ConqueredCityChoice::Hold);
    let plot = w.g.city_plot(w.target);
    let c = conquer(&mut w.g, P0, w.target);
    assert!(w.g.cities[c].held);
    // Player 1 takes it back (its controller keeps it).
    let back = conquer(&mut w.g, P1, c);
    assert_eq!(w.g.cities[back].owner, P1);
    assert!(!w.g.cities[back].held, "the flag never carries over");
    assert_eq!(city_at(&w.g, plot), back);
}

/// Peace, then the holder's turn step: one new vassal of the old owner's civilization under a free
/// leader of it, permanent, with every held city taken from that owner, intact, the old owner's
/// culture moved and its techs.
#[test]
fn peace_passes_the_held_cities_to_one_new_vassal() {
    let mut w = world(ConqueredCityChoice::Hold);
    let d = w.g.d;
    let (t0, t1) = (w.g.players[P0].team, w.g.players[P1].team);
    // A tech of player 1's team that player 0's lacks, and one of player 0's that player 1's lacks.
    let lacks = |g: &Game, t: TeamId| d.techs.keys().find(|&x| !g.teams[t].has_tech[x]).unwrap();
    let theirs = d.techs.keys().find(|&x| !w.g.teams[t0].has_tech[x] && !w.g.teams[t1].has_tech[x]).unwrap();
    w.g.team_set_has_tech(t1, theirs, true, Some(P1), false, false);
    let ours = lacks(&w.g, t1);
    w.g.team_set_has_tech(t0, ours, true, Some(P0), false, false);
    // A second city of player 1, also held.
    let second = w.g.player_init_city(P1, 30, 7, true, true);
    w.g.city_set_population(second, 3);
    let plots = [w.g.city_plot(w.target), w.g.city_plot(second)];
    let built: Vec<BuildingType> = d.buildings.keys().filter(|&x| w.g.cities[w.target].num_real_building[x] > 0).collect();
    let culture_before = w.g.cities[w.target].culture[P1];
    let plot_culture_before = w.g.map.plots[plots[0]].culture[P1];
    assert!(culture_before > 0 && plot_culture_before > 0);
    let a = conquer(&mut w.g, P0, w.target);
    let b = conquer(&mut w.g, P0, second);
    assert!(w.g.cities[a].held && w.g.cities[b].held);
    let civ1 = w.g.player_get_civilization_type(P1).unwrap();
    let leader1 = w.g.player_get_leader_type(P1).unwrap();
    // The war goes on: they wait.
    let before = w.g.num_players();
    w.g.player_do_held_cities(P0);
    assert_eq!(w.g.num_players(), before);
    assert!(w.g.cities[a].held);

    w.g.team_make_peace(t0, t1, false);
    assert!(!w.g.city_held_war_on(a));
    let worked: Vec<PlotIdx> = w.g.map.plot_ids().filter(|&q| q != plots[0] && w.g.map.plots[q].working_city == Some(a)).collect();
    let near_before: Vec<(PlotIdx, i32)> = worked.iter().map(|&q| (q, w.g.map.plots[q].culture[P1])).collect();
    // A held city works no plot (it has no culture level): the plots of its radius count.
    assert!(worked.is_empty() && near_before.is_empty());
    let ring: Vec<(PlotIdx, i32)> = (1..9).filter_map(|i| w.g.city_index_plot(a, i)).map(|q| (q, w.g.map.plots[q].culture[P1])).filter(|&(_, c)| c > 0).collect();
    assert!(!ring.is_empty(), "the old owner has culture around the city");
    w.g.player_do_turn(P0);
    assert_eq!(w.g.num_players(), before + 1, "one new vassal");
    let v = PlayerId((before) as u8);
    let vt = w.g.players[v].team;
    assert_eq!(w.g.player_get_civilization_type(v), Some(civ1), "of the old owner's civilization");
    assert_ne!(w.g.player_get_leader_type(v), Some(leader1), "under another leader");
    assert!(w.g.teams[vt].vassal[t0], "the holder's vassal");
    let deal = w.g.deals.ids().into_iter().find(|&dl| w.g.deal_is_vassal_deal(dl) && w.g.players[w.g.deals[dl].second_player].team == vt).expect("the vassal deal");
    assert!(!w.g.deal_is_cancelable(deal, Some(v)) && !w.g.deal_is_cancelable(deal, Some(P0)), "permanent");
    assert_eq!(w.g.players[v].parent, Some(P0));
    for plot in plots {
        let c = city_at(&w.g, plot);
        assert_eq!(w.g.cities[c].owner, v);
        assert!(!w.g.cities[c].held);
    }
    assert_eq!(w.g.players[v].cities.len(), 2);
    let na = city_at(&w.g, plots[0]);
    assert_eq!(w.g.cities[na].population, 5, "intact");
    // Every building it had (the new civilization's first city also gets its palace).
    assert!(built.iter().all(|&x| w.g.cities[na].num_real_building[x] > 0));
    assert_eq!(w.g.cities[na].culture[v], culture_before, "the old owner's culture is the vassal's");
    assert_eq!(w.g.cities[na].culture[P1], 0);
    assert_eq!(w.g.map.plots[plots[0]].culture[v], plot_culture_before);
    assert_eq!(w.g.map.plots[plots[0]].culture[P1], 0);
    for &(q, c) in &ring {
        assert_eq!((w.g.map.plots[q].culture[v], w.g.map.plots[q].culture[P1]), (c, 0), "the plots around move too");
    }
    assert!(w.g.team_is_has_tech(vt, Some(theirs)), "the old owner's techs");
    assert!(!w.g.team_is_has_tech(vt, Some(ours)), "not the holder's");
    // The holder's units stay the holder's.
    let leader_name = d.text.name(&d.leader_heads[w.g.player_get_leader_type(v).unwrap()].base.description).to_string();
    let short = d.text.name(&d.civilizations[civ1].short_description_key).to_string();
    let names = format!("{} and {}", d.text.name(&w.g.cities[na].name), d.text.name(&w.g.cities[city_at(&w.g, plots[1])].name));
    assert!(
        w.g.log.entries.iter().any(|e| e.player == Some(P0.0) && e.text == format!("The war with the {short} is over: {names} pass to {leader_name} of the {short}, your vassal.")),
        "{}",
        last_message(&w.g, P0)
    );
}

#[test]
fn the_holders_units_stay_its_own() {
    let mut w = world(ConqueredCityChoice::Hold);
    let warrior = w.g.d.t::<UnitType>("UNIT_WARRIOR");
    let plot = w.g.city_plot(w.target);
    let c = conquer(&mut w.g, P0, w.target);
    let (x, y) = (w.g.cities[c].x, w.g.cities[c].y);
    let guard = w.g.player_init_unit(P0, warrior, x, y, None, None);
    let (t0, t1) = (w.g.players[P0].team, w.g.players[P1].team);
    w.g.team_make_peace(t0, t1, false);
    w.g.player_do_held_cities(P0);
    assert_ne!(w.g.cities[city_at(&w.g, plot)].owner, P0);
    assert!(w.g.units.contains(guard) && w.g.units[guard].owner == P0 && !w.g.units[guard].death_delay);
}

#[test]
fn two_previous_owners_give_two_vassals() {
    let mut w = world(ConqueredCityChoice::Hold);
    let (t0, t1, t2) = (w.g.players[P0].team, w.g.players[P1].team, w.g.players[P2].team);
    w.g.team_declare_war(t0, t2, false, None);
    let a = conquer(&mut w.g, P0, w.target);
    let b = conquer(&mut w.g, P0, w.p2_cities[1]);
    assert!(w.g.cities[a].held && w.g.cities[b].held);
    w.g.team_make_peace(t0, t1, false);
    w.g.team_make_peace(t0, t2, false);
    let before = w.g.num_players();
    w.g.player_do_held_cities(P0);
    assert_eq!(w.g.num_players(), before + 2);
    let (v1, v2) = (PlayerId(before as u8), PlayerId(before as u8 + 1));
    assert_eq!(w.g.player_get_civilization_type(v1), w.g.player_get_civilization_type(P1), "in player order of the old owners");
    assert_eq!(w.g.player_get_civilization_type(v2), w.g.player_get_civilization_type(P2));
    assert_ne!(w.g.player_get_leader_type(v1), w.g.player_get_leader_type(v2));
}

#[test]
fn the_old_owner_eliminated_the_vassal_forms() {
    let mut w = world(ConqueredCityChoice::Hold);
    let plot = w.g.city_plot(w.target);
    let culture_before = w.g.cities[w.target].culture[P1];
    conquer(&mut w.g, P0, w.target);
    // Its capital is taken and kept: player 1 is gone.
    *w.asker.answer.lock().unwrap() = ConqueredCityChoice::Keep;
    conquer(&mut w.g, P0, w.p1_capital);
    w.g.player_verify_alive(P1);
    assert!(!w.g.players[P1].alive);
    let civ1 = w.g.player_get_civilization_type(P1);
    let before = w.g.num_players();
    w.g.player_do_held_cities(P0);
    assert_eq!(w.g.num_players(), before + 1);
    let v = PlayerId(before as u8);
    assert_eq!(w.g.player_get_civilization_type(v), civ1);
    let c = city_at(&w.g, plot);
    assert_eq!(w.g.cities[c].owner, v);
    assert_eq!(w.g.cities[c].population, 5);
    assert_eq!(w.g.cities[c].culture[v], culture_before);
}

#[test]
fn the_old_owner_capitulates_the_cities_pass_back() {
    let mut w = world(ConqueredCityChoice::Hold);
    let plot = w.g.city_plot(w.target);
    conquer(&mut w.g, P0, w.target);
    let (t0, t1) = (w.g.players[P0].team, w.g.players[P1].team);
    w.g.team_assign_vassal(t0, t1, true);
    let before = w.g.num_players();
    w.g.player_do_held_cities(P0);
    assert_eq!(w.g.num_players(), before, "no new vassal");
    let c = city_at(&w.g, plot);
    assert_eq!(w.g.cities[c].owner, P1, "back to its old owner");
    assert_eq!(w.g.cities[c].population, 5);
    assert!(!w.g.cities[c].held);
    let short = w.g.player_get_civilization_short_description(P1);
    let name = w.g.d.text.name(&w.g.cities[c].name).to_string();
    assert_eq!(last_message(&w.g, P0), format!("The {short} are your vassal: {name} passes back to them."));
}

#[test]
fn no_leader_free_at_the_hand_over_the_cities_stay() {
    let mut w = world(ConqueredCityChoice::Hold);
    let c = conquer(&mut w.g, P0, w.target);
    let civ1 = w.g.player_get_civilization_type(P1).unwrap();
    exhaust_leaders(&mut w.g, civ1);
    let (t0, t1) = (w.g.players[P0].team, w.g.players[P1].team);
    w.g.team_make_peace(t0, t1, false);
    let before = w.g.num_players();
    w.g.player_do_held_cities(P0);
    assert_eq!(w.g.num_players(), before);
    assert_eq!(w.g.cities[c].owner, P0);
    assert!(!w.g.cities[c].held);
    assert!(!w.g.city_is_disorder(c));
    assert_eq!(w.g.cities[c].population, 5);
    let short = w.g.d.text.name(&w.g.d.civilizations[civ1].short_description_key).to_string();
    let name = w.g.d.text.name(&w.g.cities[c].name).to_string();
    assert_eq!(last_message(&w.g, P0), format!("No leader of the {short} is free: {name} stays yours."));
}

#[test]
fn the_holder_becomes_a_vassal_the_cities_stay() {
    let mut w = world(ConqueredCityChoice::Hold);
    let c = conquer(&mut w.g, P0, w.target);
    let (t0, t2) = (w.g.players[P0].team, w.g.players[P2].team);
    w.g.team_assign_vassal(t2, t0, false);
    w.g.player_do_held_cities(P0);
    assert_eq!(w.g.cities[c].owner, P0);
    assert!(!w.g.cities[c].held);
    assert_eq!(w.g.cities[c].population, 5);
}

#[test]
fn a_city_given_to_an_existing_vassal_passes_at_once_intact() {
    let mut w = world(ConqueredCityChoice::Keep);
    let civ1 = w.g.player_get_civilization_type(P1).unwrap();
    let l = sundering::faction_leader(&w.g, civ1, &[]).expect("a free leader");
    let v = w.g.add_player(l, civ1);
    w.g.player_init_city(v, 10, 12, true, true);
    let (t0, vt) = (w.g.players[P0].team, w.g.players[v].team);
    w.g.team_meet(t0, vt, false);
    w.g.team_assign_vassal(t0, vt, false);
    assert!(w.g.players[v].alive && w.g.teams[vt].vassal[t0]);
    let q = w.g.player_conquered_city_question(P0, w.target);
    assert_eq!(q.give_to, vec![v]);
    *w.asker.answer.lock().unwrap() = ConqueredCityChoice::GiveTo(v);
    let full = buildings(&w.g, w.target);
    let culture_before = w.g.cities[w.target].culture[P1];
    let c = conquer(&mut w.g, P0, w.target);
    assert_eq!(w.g.cities[c].owner, v, "passed at once");
    assert!(!w.g.cities[c].held);
    assert_eq!(w.g.cities[c].population, 5);
    assert_eq!(buildings(&w.g, c), full);
    assert_eq!(w.g.cities[c].culture[v], culture_before);
    assert_eq!(w.g.cities[c].culture[P1], 0);
    assert!(!w.g.city_is_occupation(c));
    let name = w.g.d.text.name(&w.g.cities[c].name).to_string();
    let (leader, short) = (w.g.player_get_name(v), w.g.player_get_civilization_short_description(v));
    assert_eq!(last_message(&w.g, P0), format!("{name} passes to {leader} of the {short}, your vassal."));
}

#[test]
fn save_and_load_keep_held() {
    let mut w = world(ConqueredCityChoice::Hold);
    let c = conquer(&mut w.g, P0, w.target);
    let bytes = w.g.save();
    let h = Game::load(w.g.d, &bytes).expect("loads");
    assert!(h.cities[c].held);
    assert!(h.city_is_disorder(c));
}
