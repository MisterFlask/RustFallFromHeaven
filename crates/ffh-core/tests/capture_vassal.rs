//! A captured city and the vassals of the old owner's civilization (docs/VASSALS.md, section 5):
//! the question asked before the conquest's losses, Form a vassal and its hidden and refused cases,
//! Give, a capitulation into a puppet and one without, and saving; on situations built by hand (no
//! test here relies on how a seeded game goes).

use std::sync::{Arc, Mutex};

use ffh_core::controller::{CaptureVassalOffer, CaptureVassalRefusal, ConqueredCityChoice, ConqueredCityQuestion, Controller};
use ffh_core::ffh::cards::sundering;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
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
    world_of(answer, &[])
}

/// [`world`] with the first players' civilizations, each under a leader of its own.
fn world_of(answer: ConqueredCityChoice, civs: &[&str]) -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 3, "WORLDSIZE_SMALL", 5);
    for (slot, name) in civs.iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    }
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

/// City `c`'s guards (docs/SIEGES.md): its owner's full squad, each guard with `percent` of its
/// HP (a conquest's `GUARD_CONQUEST_HP_PERCENT`, 100 after a peaceful change).
fn assert_guards(g: &Game, c: CityId, percent: i32) {
    let guards = g.city_guard_units(c);
    assert_eq!(guards.len() as i32, g.city_guard_cap(c), "the full squad");
    let hp = (g.d.defines.max_hit_points * percent / 100).max(1);
    for &u in &guards {
        assert_eq!((g.units[u].owner, g.unit_curr_hit_points(u)), (g.cities[c].owner, hp));
    }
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
    assert_eq!(seen[0].question.form_vassal, CaptureVassalOffer::Offered);
    assert_eq!(seen[0].question.keep_losses.population, 1);
    assert!(seen[0].question.keep_losses.at_risk.len() >= 3, "{:?}", seen[0].question.keep_losses);
    assert!(seen[0].question.keep_losses.occupation_turns > 0);
    // Keep: the conquest's losses.
    assert_eq!(w.g.cities[c].owner, P0);
    assert_eq!(w.g.cities[c].population, 4);
    assert!(w.g.city_is_occupation(c));
}

/// The Hippus take an Amurite city with an Alchemy Lab, of which they have no version: Keep always
/// loses it, a recapture too, and the question says so instead of a chance; Form keeps it for the
/// new vassal (the entity audit, F1762).
#[test]
fn a_building_the_conqueror_has_no_version_of() {
    let d = ffh_data::global();
    let lab = d.t::<BuildingType>("BUILDING_ALCHEMY_LAB");
    let staged = |answer: ConqueredCityChoice| {
        let mut w = world_of(answer, &["CIVILIZATION_HIPPUS", "CIVILIZATION_AMURITES", "CIVILIZATION_KHAZAD"]);
        w.g.players[P0].assimilation = false;
        w.g.city_set_num_real_building(w.target, lab, 1);
        w
    };
    let mut w = staged(ConqueredCityChoice::Keep);
    let losses = w.g.player_conquest_keep_losses(P0, w.target);
    assert_eq!(losses.no_version, [lab]);
    assert!(!losses.at_risk.is_empty() && losses.at_risk.iter().all(|&(b, _)| b != lab), "{losses:?}");
    let c = conquer(&mut w.g, P0, w.target);
    assert_eq!((w.g.cities[c].owner, w.g.cities[c].num_real_building[lab]), (P0, 0));

    let mut w = staged(ConqueredCityChoice::Keep);
    w.g.city_set_culture_times100(w.target, P0, 900_000, true, false);
    let losses = w.g.player_conquest_keep_losses(P0, w.target);
    assert_eq!((losses.population, losses.at_risk.len()), (0, 0), "a recapture");
    assert_eq!(losses.no_version, [lab]);
    // A Tolerant leader's city keeps its founder's.
    w.g.players[P0].assimilation = true;
    assert!(w.g.player_conquest_keep_losses(P0, w.target).no_version.is_empty());

    let mut w = staged(ConqueredCityChoice::FormVassal);
    let c = conquer(&mut w.g, P0, w.target);
    assert_ne!(w.g.cities[c].owner, P0, "passed on");
    assert_eq!(w.g.cities[c].num_real_building[lab], 1, "nothing is lost");
}

/// Form: the city passes at once, intact, to a new permanent vassal of the old owner's
/// civilization under a free leader of it, with the old owner's techs and culture; the
/// conqueror's units stay its own.
#[test]
fn form_passes_the_city_at_once_to_a_new_vassal() {
    let mut w = world(ConqueredCityChoice::FormVassal);
    let d = w.g.d;
    let (t0, t1) = (w.g.players[P0].team, w.g.players[P1].team);
    let theirs = d.techs.keys().find(|&x| !w.g.teams[t0].has_tech[x] && !w.g.teams[t1].has_tech[x]).unwrap();
    w.g.team_set_has_tech(t1, theirs, true, Some(P1), false, false);
    let ours = d.techs.keys().find(|&x| !w.g.teams[t1].has_tech[x]).unwrap();
    w.g.team_set_has_tech(t0, ours, true, Some(P0), false, false);
    let plot = w.g.city_plot(w.target);
    let ring: Vec<(PlotIdx, i32)> = (1..9).filter_map(|i| w.g.city_index_plot(w.target, i)).map(|q| (q, w.g.map.plots[q].culture[P1])).filter(|&(_, c)| c > 0).collect();
    assert!(!ring.is_empty(), "the old owner has culture around the city");
    let built: Vec<BuildingType> = d.buildings.keys().filter(|&x| w.g.cities[w.target].num_real_building[x] > 0).collect();
    let culture_before = w.g.cities[w.target].culture[P1];
    let plot_culture_before = w.g.map.plots[plot].culture[P1];
    let civ1 = w.g.player_get_civilization_type(P1).unwrap();
    let leader1 = w.g.player_get_leader_type(P1).unwrap();
    let before = w.g.num_players();
    // The conqueror's warrior walks in: the conquest.
    let (x, y) = w.g.map.xy(plot);
    let warrior = w.g.player_init_unit(P0, d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None);
    if w.g.cities.contains(w.target) {
        conquer(&mut w.g, P0, w.target);
    }
    assert_eq!(w.g.num_players(), before + 1, "a new vassal");
    let v = PlayerId(before as u8);
    let vt = w.g.players[v].team;
    let c = city_at(&w.g, plot);
    assert_eq!(w.g.cities[c].owner, v, "passed at once");
    assert_eq!(w.g.player_get_civilization_type(v), Some(civ1));
    assert_ne!(w.g.player_get_leader_type(v), Some(leader1));
    assert!(w.g.teams[vt].vassal[t0], "the conqueror's vassal");
    let deal = w.g.deals.ids().into_iter().find(|&dl| w.g.deal_is_vassal_deal(dl) && w.g.players[w.g.deals[dl].second_player].team == vt).expect("the vassal deal");
    assert!(!w.g.deal_is_cancelable(deal, Some(v)), "permanent");
    assert!(w.g.teams[vt].at_war[t1], "it joins its master's war");
    assert_eq!(w.g.cities[c].population, 5, "intact");
    assert!(built.iter().all(|&b| w.g.cities[c].num_real_building[b] > 0));
    assert!(!w.g.city_is_occupation(c));
    assert_eq!(w.g.cities[c].culture[v], culture_before);
    assert_eq!(w.g.cities[c].culture[P1], 0);
    assert_eq!(w.g.map.plots[plot].culture[v], plot_culture_before);
    for &(q, cu) in &ring {
        assert_eq!((w.g.map.plots[q].culture[v], w.g.map.plots[q].culture[P1]), (cu, 0), "the land's culture too");
    }
    assert!(w.g.team_is_has_tech(vt, Some(theirs)), "the old owner's techs");
    assert!(!w.g.team_is_has_tech(vt, Some(ours)), "not the conqueror's");
    assert!(w.g.units.contains(warrior) && w.g.units[warrior].owner == P0 && !w.g.units[warrior].death_delay, "the conqueror's units stay");
    // A city just conquered, handed on: the conquest's weak guards, the new vassal's.
    assert_guards(&w.g, c, d.defines.guard_conquest_hp_percent);
    assert_eq!(w.g.player_num_city_guards(P0), w.g.city_guard_cap(w.g.players[P0].cities[0]), "the conqueror's own city's only");
    let name = d.text.name(&w.g.cities[c].name).to_string();
    let leader_name = d.text.name(&d.leader_heads[w.g.player_get_leader_type(v).unwrap()].base.description).to_string();
    let short = d.text.name(&d.civilizations[civ1].short_description_key).to_string();
    assert_eq!(last_message(&w.g, P0), format!("{name} passes to {leader_name} of the {short}, your new vassal."));
}

#[test]
fn form_hidden_and_refused() {
    let d = ffh_data::global();
    // No Vassal States: hidden; kept.
    let mut w = world(ConqueredCityChoice::FormVassal);
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = true;
    assert_eq!(w.g.player_capture_vassal_refusal(P0, w.target), Some(CaptureVassalRefusal::Off));
    assert_eq!(w.g.player_capture_vassal_offer(P0, w.target), CaptureVassalOffer::Hidden);
    let c = conquer(&mut w.g, P0, w.target);
    assert_eq!(w.g.cities[c].owner, P0);
    assert_eq!(w.g.cities[c].population, 4);

    // A recapture: hidden.
    let mut w = world(ConqueredCityChoice::FormVassal);
    w.g.city_set_culture_times100(w.target, P0, 900_000, true, false);
    assert_eq!(w.g.player_capture_vassal_refusal(P0, w.target), Some(CaptureVassalRefusal::Recapture));

    // The barbarians: hidden.
    let mut w = world(ConqueredCityChoice::FormVassal);
    let barb = w.g.barbarian_player();
    let bc = w.g.player_init_city(barb, 32, 12, true, true);
    assert_eq!(w.g.player_capture_vassal_refusal(P0, bc), Some(CaptureVassalRefusal::NoCivilization));

    // A vassal forms no vassal: shown, refused.
    let mut w = world(ConqueredCityChoice::FormVassal);
    let (t0, t2) = (w.g.players[P0].team, w.g.players[P2].team);
    w.g.team_assign_vassal(t2, t0, false);
    assert_eq!(w.g.player_capture_vassal_offer(P0, w.target), CaptureVassalOffer::Refused(CaptureVassalRefusal::AVassal));
    assert_eq!(CaptureVassalRefusal::AVassal.text(d), "A vassal cannot form a vassal.");

    // No leader free: shown, refused; an AI is not asked, and keeps.
    let mut w = world(ConqueredCityChoice::FormVassal);
    let civ1 = w.g.player_get_civilization_type(P1).unwrap();
    exhaust_leaders(&mut w.g, civ1);
    assert_eq!(w.g.player_capture_vassal_refusal(P0, w.target), Some(CaptureVassalRefusal::NoLeader(civ1)));
    let short = d.text.name(&d.civilizations[civ1].short_description_key).to_string();
    assert_eq!(CaptureVassalRefusal::NoLeader(civ1).text(d), format!("No leader of the {short} is free to rule it."));
    let c = conquer(&mut w.g, P0, w.target);
    assert_eq!(w.g.cities[c].owner, P0);
    assert!(w.asker.seen.lock().unwrap().is_empty());
}

/// A vassal of that civilization already: Form is not offered, Give is.
#[test]
fn with_a_vassal_of_that_civilization_give_is_the_option() {
    let mut w = world(ConqueredCityChoice::Keep);
    let civ1 = w.g.player_get_civilization_type(P1).unwrap();
    let l = sundering::faction_leader(&w.g, civ1, &[]).expect("a free leader");
    let v = w.g.add_player(l, civ1);
    w.g.player_init_city(v, 10, 12, true, true);
    let (t0, vt) = (w.g.players[P0].team, w.g.players[v].team);
    w.g.team_meet(t0, vt, false);
    w.g.team_assign_vassal(t0, vt, false);
    assert_eq!(w.g.player_capture_vassal_refusal(P0, w.target), Some(CaptureVassalRefusal::HasVassal));
    let q = w.g.player_conquered_city_question(P0, w.target);
    assert_eq!(q.form_vassal, CaptureVassalOffer::Hidden);
    assert_eq!(q.give_to, vec![v]);
    *w.asker.answer.lock().unwrap() = ConqueredCityChoice::GiveTo(v);
    let full = buildings(&w.g, w.target);
    let culture_before = w.g.cities[w.target].culture[P1];
    let c = conquer(&mut w.g, P0, w.target);
    assert_eq!(w.g.cities[c].owner, v, "passed at once");
    assert_eq!(w.g.cities[c].population, 5);
    assert_eq!(buildings(&w.g, c), full);
    assert_eq!(w.g.cities[c].culture[v], culture_before);
    assert_eq!(w.g.cities[c].culture[P1], 0);
    assert_guards(&w.g, c, w.g.d.defines.guard_conquest_hp_percent);
    let name = w.g.d.text.name(&w.g.cities[c].name).to_string();
    let (leader, short) = (w.g.player_get_name(v), w.g.player_get_civilization_short_description(v));
    assert_eq!(last_message(&w.g, P0), format!("{name} passes to {leader} of the {short}, your vassal."));
}

/// Player 1 capitulates to player 0, whose vassal (formed at a capture) is of its civilization:
/// every city passes, intact, to the puppet, with the techs and the land units in them; player 1
/// is gone, no deal of it is left, its war is over.
#[test]
fn a_capitulation_passes_to_the_puppet() {
    let mut w = world(ConqueredCityChoice::FormVassal);
    let d = w.g.d;
    conquer(&mut w.g, P0, w.target);
    let v = PlayerId((w.g.num_players() - 1) as u8);
    let (t0, t1, vt) = (w.g.players[P0].team, w.g.players[P1].team, w.g.players[v].team);
    assert!(w.g.teams[vt].vassal[t0]);
    // Player 1: its capital, a second city, a tech the puppet lacks, a warrior in its capital and
    // one in the field.
    let second = w.g.player_init_city(P1, 30, 7, true, true);
    w.g.city_set_population(second, 3);
    let tech = d.techs.keys().find(|&x| !w.g.teams[t1].has_tech[x] && !w.g.teams[vt].has_tech[x]).unwrap();
    w.g.team_set_has_tech(t1, tech, true, Some(P1), false, false);
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let (cx, cy) = (w.g.cities[w.p1_capital].x, w.g.cities[w.p1_capital].y);
    w.g.player_init_unit(P1, warrior, cx, cy, None, None);
    let field = w.g.player_init_unit(P1, warrior, 20, 12, None, None);
    let plots = [w.g.city_plot(w.p1_capital), w.g.city_plot(second)];
    let puppet_units = w.g.players[v].units.len();
    let puppet_cities = w.g.players[v].cities.len();
    assert_eq!(w.g.player_capitulation_puppet(P1, t0), Some(v));
    let item = set_trade_item(TradeableItem::TRADE_SURRENDER, 0);
    w.g.implement_deal(P1, P0, &[item], &[], true);
    assert!(!w.g.players[P1].alive, "eliminated");
    assert_eq!(w.g.players[P1].absorbed_by, Some(v));
    assert!(!w.g.team_is_alive(t1));
    for plot in plots {
        assert_eq!(w.g.cities[city_at(&w.g, plot)].owner, v);
    }
    assert_eq!(w.g.players[v].cities.len(), puppet_cities + 2);
    assert_eq!(w.g.cities[city_at(&w.g, plots[0])].population, 5, "intact");
    assert!(w.g.team_is_has_tech(vt, Some(tech)), "its techs");
    assert!(w.g.players[v].units.len() > puppet_units, "the land units in its cities pass");
    assert!(!w.g.units.contains(field) || w.g.units[field].death_delay, "the rest are lost");
    assert!(!w.g.deals.ids().into_iter().any(|dl| w.g.deals[dl].first_player == P1 || w.g.deals[dl].second_player == P1), "no deal of it left");
    assert!(w.g.teams[vt].vassal[t0], "the puppet stays the vassal");
    for plot in plots {
        assert_guards(&w.g, city_at(&w.g, plot), 100);
    }
    let short = w.g.player_get_civilization_short_description(v);
    let name = w.g.player_get_name(v);
    assert_eq!(last_message(&w.g, P0), format!("The {short} capitulate: their cities pass to {name} of the {short}, your vassal."));
}

/// The Wonders of an absorbed civilization come with the cities that house them, and are announced
/// (the entity audit, F1847).
#[test]
fn a_capitulations_wonders_come_with_their_cities() {
    let mut w = world(ConqueredCityChoice::FormVassal);
    conquer(&mut w.g, P0, w.target);
    let v = PlayerId((w.g.num_players() - 1) as u8);
    let (t1, vt) = (w.g.players[P1].team, w.g.players[v].team);
    let wonder = w.g.d.t::<TechType>("TECH_CARD_MOUNTAINEERING");
    w.g.cities[w.p1_capital].wonder = Some(wonder);
    w.g.team_sync_wonder(t1, wonder, Some(P1), "a stronghold", None);
    assert!(w.g.teams[t1].has_tech[wonder] && !w.g.teams[vt].has_tech[wonder]);
    let item = set_trade_item(TradeableItem::TRADE_SURRENDER, 0);
    w.g.implement_deal(P1, P0, &[item], &[], true);
    assert!(w.g.teams[vt].has_tech[wonder]);
    assert!(w.g.log.entries.iter().any(|e| e.player == Some(v.0) && e.text.starts_with("Wonder gained with ")), "the puppet is told");
}

/// Without a puppet, a capitulation makes a vassal as before.
#[test]
fn a_capitulation_without_a_puppet_is_as_before() {
    let mut w = world(ConqueredCityChoice::Keep);
    let (t0, t1) = (w.g.players[P0].team, w.g.players[P1].team);
    assert_eq!(w.g.player_capitulation_puppet(P1, t0), None);
    let item = set_trade_item(TradeableItem::TRADE_SURRENDER, 0);
    w.g.implement_deal(P1, P0, &[item], &[], true);
    assert!(w.g.players[P1].alive);
    assert!(w.g.teams[t1].vassal[t0]);
    assert_eq!(w.g.players[P1].absorbed_by, None);
    assert_eq!(w.g.cities[w.target].owner, P1);
}

#[test]
fn save_and_load_keep_the_absorption() {
    let mut w = world(ConqueredCityChoice::FormVassal);
    conquer(&mut w.g, P0, w.target);
    let v = PlayerId((w.g.num_players() - 1) as u8);
    let item = set_trade_item(TradeableItem::TRADE_SURRENDER, 0);
    w.g.implement_deal(P1, P0, &[item], &[], true);
    let bytes = w.g.save();
    let h = Game::load(w.g.d, &bytes).expect("loads");
    assert_eq!(h.players[P1].absorbed_by, Some(v));
    assert_eq!(h.players[v].cities.len(), w.g.players[v].cities.len());
}

/// The raid war (docs/RAIDS.md, 13.3): a vassal formed at a capture while its master is in a raid
/// war with a third team joins it as a raid war; the harness's invariants hold.
#[test]
fn a_vassal_formed_at_a_capture_joins_its_masters_raid_war_as_one() {
    let mut w = world(ConqueredCityChoice::FormVassal);
    let (t0, t2) = (w.g.players[P0].team, w.g.players[P2].team);
    w.g.team_declare_raid(t0, t2, false);
    conquer(&mut w.g, P0, w.target);
    let v = PlayerId((w.g.num_players() - 1) as u8);
    let vt = w.g.players[v].team;
    assert!(w.g.teams[vt].vassal[t0]);
    assert_eq!(w.g.team_war_kind(vt, t2), ffh_core::raid_war::WarKind::Raid);
    ffh_harness::check::check(&w.g);
}

/// A civilization absorbed into a puppet (docs/VASSALS.md, 5.4) while in a raid war leaves no raid
/// war state behind (docs/RAIDS.md, 13.8); the harness's invariants hold.
#[test]
fn a_civilization_absorbed_in_a_raid_war_leaves_no_raid_state() {
    let mut w = world(ConqueredCityChoice::FormVassal);
    conquer(&mut w.g, P0, w.target);
    let (t0, t1, t2) = (w.g.players[P0].team, w.g.players[P1].team, w.g.players[P2].team);
    w.g.team_declare_raid(t1, t2, false);
    assert!(w.g.team_in_raid_war(t1, t2));
    let item = set_trade_item(TradeableItem::TRADE_SURRENDER, 0);
    w.g.implement_deal(P1, P0, &[item], &[], true);
    assert!(!w.g.players[P1].alive, "absorbed");
    for t in w.g.team_ids() {
        assert!(!w.g.team_in_raid_war(t1, t) && !w.g.team_in_raid_war(t, t1));
    }
    let _ = t0;
    ffh_harness::check::check(&w.g);
}
