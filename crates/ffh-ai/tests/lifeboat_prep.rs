//! The AI prepares a lifeboat of its own (`victory.rs`, "A lifeboat of our own";
//! docs/ARMAGEDDON_ENDING.md): the Tower of Mastery, the Altar of the Luonnotar, the most
//! cultured city. Each test builds its civilizations by hand (two cities each on the best free
//! sites of a generated map) and asks what a civilization would do. No turn is played.

use ffh_ai::production::Choice;
use ffh_ai::victory::{self, Goal};
use ffh_core::ffh::cards::world;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::player::grand_plan::Route;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const CIVS: [(&str, &str); 3] = [("CIVILIZATION_BANNOR", "LEADER_SABATHIEL"), ("CIVILIZATION_LJOSALFAR", "LEADER_ARENDEL"), ("CIVILIZATION_SHEAIM", "LEADER_TEBRYN")];
const BANNOR: PlayerId = PlayerId(0);
const ELVES: PlayerId = PlayerId(1);
const SHEAIM: PlayerId = PlayerId(2);

/// The three civilizations with two cities each, no barbarian spawns, no starting units, at a
/// turn late enough for every civilization to plan (`victory::start_turn`).
fn game() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, CIVS.len(), "WORLDSIZE_SMALL", 11);
    for (slot, (civ, leader)) in CIVS.iter().enumerate() {
        setup.players[slot].civ = Some(d.t::<CivilizationType>(civ));
        setup.players[slot].leader = Some(d.t::<LeaderHeadType>(leader));
    }
    let mut g = Game::new(d, setup);
    g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    for i in 0..CIVS.len() {
        for _ in 0..2 {
            let taken: Vec<PlotIdx> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
            let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).collect();
            let site = world::best_sites(&g, &land, 1, None, &taken)[0];
            let (x, y) = g.map.xy(site);
            g.player_init_city(PlayerId(i as u8), x, y, true, true);
        }
    }
    let turn = victory::start_turn(&g) + 10;
    g.elapsed_game_turns = turn;
    g.setup.game_turn = turn;
    assert!(victory::active(&g, BANNOR), "every civilization plans by turn {turn}");
    g
}

fn give_techs(g: &mut Game, p: PlayerId, techs: &[&str]) {
    let team = g.players[p].team;
    for t in techs {
        g.team_set_has_tech(team, g.d.t::<TechType>(t), true, Some(p), false, false);
    }
}

fn building(g: &Game, name: &str) -> BuildingType {
    g.d.t::<BuildingType>(name)
}

/// All but one hammer of `b` is in city `c` already: what is left takes a turn.
fn nearly_built(g: &mut Game, c: CityId, b: BuildingType) {
    let p = g.cities[c].owner;
    g.cities[c].building_production[b] = g.player_get_production_needed_building(p, b) - 1;
}

const LESSER: [&str; 4] = ["BUILDING_TOWER_OF_ALTERATION", "BUILDING_TOWER_OF_DIVINATION", "BUILDING_TOWER_OF_NECROMANCY", "BUILDING_TOWER_OF_THE_ELEMENTS"];
const TOWER_TECHS: [&str; 5] = ["TECH_ARCANE_LORE", "TECH_ALTERATION", "TECH_DIVINATION", "TECH_NECROMANCY", "TECH_ELEMENTALISM"];

#[test]
fn the_tower_is_built_with_the_two_lesser_towers_whose_spheres_we_have() {
    let mut g = game();
    let capital = g.player_get_capital_city(BANNOR).unwrap();
    give_techs(&mut g, BANNOR, &TOWER_TECHS);
    let mastery = building(&g, "BUILDING_TOWER_OF_MASTERY");
    let lesser: Vec<BuildingType> = LESSER.iter().map(|n| building(&g, n)).collect();
    for b in lesser.iter().copied().chain([mastery]).collect::<Vec<_>>() {
        nearly_built(&mut g, capital, b);
    }
    let spheres = |g: &Game, b: BuildingType| -> Vec<BonusType> { g.d.buildings[b].prereq_or_bonuses.iter().flatten().copied().collect() };
    // Without the palace's mana: none of any tower's spheres.
    for &b in &lesser {
        for s in spheres(&g, b) {
            let have = g.city_num_bonuses(capital, s);
            g.city_change_free_bonus(capital, s, -have);
        }
    }

    // The Tower of Mastery needs two lesser towers, each two of its four spheres (the Tower of
    // Divination three): no Tower while the two nearest lack one no deposit of ours can give.
    let st = victory::tower_state(&g, BANNOR).expect("the Bannor can build the towers");
    assert_eq!(st.missing.len(), 3, "two lesser towers and the Tower of Mastery: {:?}", st.missing);
    assert_eq!(st.mana.len(), 4, "two spheres for each of two towers: {:?}", st.mana);
    assert_eq!(victory::tower_eta(&g, BANNOR), None);
    assert_ne!(victory::plan_ours(&g, BANNOR).goal(), Some(Goal::Tower));

    // Three of Divination's spheres and one of the Elements': those two towers are the nearest,
    // one sphere short.
    let (divination, elements) = (building(&g, "BUILDING_TOWER_OF_DIVINATION"), building(&g, "BUILDING_TOWER_OF_THE_ELEMENTS"));
    let (of_divination, of_elements) = (spheres(&g, divination), spheres(&g, elements));
    for &s in of_divination[..3].iter().chain([&of_elements[0]]) {
        g.city_change_free_bonus(capital, s, 1);
    }
    let st = victory::tower_state(&g, BANNOR).unwrap();
    assert_eq!(st.missing, [divination, elements, mastery]);
    assert_eq!(st.mana.len(), 1, "{:?}", st.mana);
    assert!(of_elements.contains(&st.mana[0]));
    assert_eq!(victory::tower_eta(&g, BANNOR), None);

    // The sphere it lacked: the Tower is the goal, and those two towers are built.
    g.city_change_free_bonus(capital, st.mana[0], 1);
    let st = victory::tower_state(&g, BANNOR).unwrap();
    assert!(st.mana.is_empty());
    assert_eq!(st.missing, [divination, elements, mastery]);
    assert!(victory::tower_eta(&g, BANNOR).is_some());
    assert_eq!(victory::plan_ours(&g, BANNOR).goal(), Some(Goal::Tower));
    let builds = |g: &Game| g.players[BANNOR].cities.iter().filter_map(|&c| victory::production(g, c, false)).collect::<Vec<_>>();
    let first = builds(&g);
    assert!(!first.is_empty() && first.iter().all(|ch| matches!(ch, Choice::Construct(b) if [divination, elements].contains(b))), "the two lesser towers first: {first:?}");

    // The two lesser towers stand: the Tower of Mastery, in one city.
    for b in [divination, elements] {
        g.city_set_num_real_building(capital, b, 1);
    }
    assert_eq!(victory::tower_state(&g, BANNOR).unwrap().missing, [mastery]);
    let then = builds(&g);
    assert!(matches!(then[..], [Choice::Construct(b)] if b == mastery), "the Tower of Mastery in one city: {then:?}");

    // It stands: one lifeboat is enough, and its city keeps two more defenders.
    g.city_set_num_real_building(capital, mastery, 1);
    g.armageddon_building_built(capital, mastery);
    assert!(g.city_is_lifeboat_site(capital), "the Tower's city is a lifeboat site");
    assert!(victory::has_lifeboat(&g, BANNOR));
    assert!(victory::prep_races(&g, BANNOR).is_empty());
    assert_eq!(victory::guard(&g, capital), 2);
}

/// The two lesser towers stand and nothing is in the Tower of Mastery yet: it is begun, so an
/// estimate of up to half again the turns left keeps it the goal, and one city builds it.
#[test]
fn a_tower_with_its_lesser_towers_built_is_begun() {
    let mut g = game();
    let capital = g.player_get_capital_city(BANNOR).unwrap();
    give_techs(&mut g, BANNOR, &TOWER_TECHS);
    let mastery = building(&g, "BUILDING_TOWER_OF_MASTERY");
    for name in ["BUILDING_TOWER_OF_DIVINATION", "BUILDING_TOWER_OF_THE_ELEMENTS"] {
        let b = building(&g, name);
        g.city_set_num_real_building(capital, b, 1);
    }
    assert_eq!(victory::tower_state(&g, BANNOR).unwrap().missing, [mastery]);
    assert!(g.players[BANNOR].cities.iter().all(|&c| g.cities[c].building_production[mastery] == 0));
    assert!(victory::tower_begun(&g, BANNOR));

    // (A route that goes for a lifeboat first, and a counter halfway: some 100 turns left.)
    g.players[BANNOR].grand_plan.route = Route::BuildLifeboat;
    g.global_counter = g.global_counter_limit / 2;
    let left = victory::prep_turns(&g);
    // The capital's production at which the estimate lies between the turns left and half again as
    // many (less the margin of 5 the planner keeps).
    let found = (1..=400).rev().any(|hammers| {
        let now = g.city_yield_rate(capital, YieldType::YIELD_PRODUCTION);
        g.city_change_base_yield_rate(capital, YieldType::YIELD_PRODUCTION, hammers - now);
        victory::tower_eta(&g, BANNOR).is_some_and(|eta| eta > left && eta * 2 <= (left - 5) * 3)
    });
    assert!(found, "no production gives an estimate a little over the {left} turns left");
    assert_eq!(victory::plan_ours(&g, BANNOR).goal(), Some(Goal::Tower));
    let builds: Vec<Choice> = g.players[BANNOR].cities.iter().filter_map(|&c| victory::production(&g, c, false)).collect();
    assert!(matches!(builds[..], [Choice::Construct(b)] if b == mastery), "{builds:?}");
}

#[test]
fn a_great_prophet_makes_the_altars_stages_and_the_final_altar_is_built() {
    let mut g = game();
    let d = g.d;
    let prophet = d.t::<UnitType>("UNIT_PROPHET");
    let capital = g.player_get_capital_city(BANNOR).unwrap();
    let (x, y) = (g.cities[capital].x, g.cities[capital].y);
    let u = g.player_init_unit(BANNOR, prophet, x, y, None, None);
    let altar = building(&g, "BUILDING_ALTAR_OF_THE_LUONNOTAR");
    let consecrated = building(&g, "BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED");
    let last = building(&g, "BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL");

    // The first stage in the capital, else in the other city; the second where the Altar stands, once Priesthood is
    // known (the Consecrated altar's tech).
    let other = g.players[BANNOR].cities.iter().copied().find(|&c| c != capital).unwrap();
    assert_eq!(victory::altar_work(&g, BANNOR, u), [(capital, altar), (other, altar)]);
    g.city_set_num_real_building(capital, altar, 1);
    assert!(victory::altar_work(&g, BANNOR, u).is_empty());
    give_techs(&mut g, BANNOR, &["TECH_PRIESTHOOD"]);
    assert_eq!(victory::altar_work(&g, BANNOR, u), [(capital, consecrated)]);

    // An evil civilization builds no Altar.
    let sheaim_capital = g.player_get_capital_city(SHEAIM).unwrap();
    let (sx, sy) = (g.cities[sheaim_capital].x, g.cities[sheaim_capital].y);
    let su = g.player_init_unit(SHEAIM, prophet, sx, sy, None, None);
    assert!(victory::altar_work(&g, SHEAIM, su).is_empty());

    // The Consecrated altar stands: no stage is a prophet's any more, and the final altar is
    // the goal once its tech and hammers are within reach.
    g.city_set_num_real_building(capital, altar, 0);
    g.city_set_num_real_building(capital, consecrated, 1);
    assert!(victory::altar_work(&g, BANNOR, u).is_empty());
    give_techs(&mut g, BANNOR, &["TECH_RIGHTEOUSNESS"]);
    nearly_built(&mut g, capital, last);
    assert!(victory::altar_eta(&g, BANNOR).is_some());
    assert_eq!(victory::plan_ours(&g, BANNOR).goal(), Some(Goal::Altar));
    assert!(matches!(victory::production(&g, capital, false), Some(Choice::Construct(b)) if b == last));
    assert_eq!(victory::guard(&g, capital), 2);
}

#[test]
fn the_most_cultured_city_is_bid_for_until_the_counter_reaches_100() {
    let mut g = game();
    let d = g.d;
    let floor = g.culture_threshold(d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL));
    // Nobody is near Influential.
    for p in [BANNOR, ELVES, SHEAIM] {
        assert_eq!(victory::culture_bid(&g, p), None, "{p:?}");
    }

    // The Elves' capital is Influential and far ahead: theirs without effort, and their goal.
    let capital = g.player_get_capital_city(ELVES).unwrap();
    g.city_set_culture(capital, ELVES, floor, true, true);
    assert_eq!(victory::culture_bid(&g, ELVES), Some(victory::CultureBid { city: capital, build: false, slider: 0, techs: Vec::new() }));
    assert_eq!(victory::plan_ours(&g, ELVES).goal(), Some(Goal::Culture));
    assert_eq!(victory::culture_slider(&g, ELVES), 0);
    assert!(!victory::culture_city(&g, capital), "nothing to build for it");
    assert_eq!(victory::guard(&g, capital), if victory::turns_to_100_likely(&g) <= victory::threat_horizon(&g) + 30 { 2 } else { 0 });
    assert_eq!(victory::culture_bid(&g, BANNOR), None, "the Bannor cannot catch up");

    // A little short of it at today's rate: production turned to culture and the culture slider
    // make it up, once Drama is known -- researched first, and no slider is set before.
    let drama = d.t::<TechType>("TECH_DRAMA");
    // (Drama is a turn of research away: its prerequisites known, all but a beaker of it done.)
    let team = g.players[ELVES].team;
    for t in victory::tech_path(&g, team, &[drama]) {
        if t != drama {
            g.team_set_has_tech(team, t, true, Some(ELVES), false, false);
        }
    }
    g.team_set_research_progress(team, drama, g.team_get_research_cost(team, drama) - 1, ELVES);
    let short = (1..floor).rev().find(|&c| {
        g.city_set_culture(capital, ELVES, c, true, true);
        victory::culture_bid(&g, ELVES).map_or(true, |b| b.build)
    });
    let bid = victory::culture_bid(&g, ELVES).expect("a culture short enough to need the effort, not out of reach");
    assert!(bid.build && bid.techs.contains(&drama), "at {short:?} culture: {bid:?}");
    let plan = victory::plan_ours(&g, ELVES);
    assert_eq!(plan.goal(), Some(Goal::Culture));
    assert!(victory::goal_techs(&g, ELVES, &plan).contains(&drama));
    assert_eq!(ffh_ai::research::choose(&g, ELVES), Some(drama), "Drama is researched first");
    assert_eq!(victory::culture_slider(&g, ELVES), 0, "no culture slider before Drama");
    give_techs(&mut g, ELVES, &["TECH_DRAMA"]);
    let bid = victory::culture_bid(&g, ELVES).expect("still within reach with Drama known");
    assert!(bid.techs.is_empty());
    assert_eq!(victory::culture_slider(&g, ELVES), bid.slider);
    g.city_set_culture(capital, ELVES, floor, true, true);

    // A city of the Sheaim twice as cultured is no rival: they can have no culture lifeboat.
    let demonic = g.player_get_capital_city(SHEAIM).unwrap();
    g.city_set_culture(demonic, SHEAIM, floor * 2, true, true);
    assert!(victory::culture_bid(&g, ELVES).is_some_and(|b| !b.build), "still free");
    assert_eq!(victory::culture_bid(&g, SHEAIM), None, "the Sheaim cannot win by a lifeboat");
    // The Bannor's is one: the Elves' is the lifeboat only with effort, or not at all.
    let rival = g.player_get_capital_city(BANNOR).unwrap();
    g.city_set_culture(rival, BANNOR, floor * 2, true, true);
    assert!(victory::culture_bid(&g, ELVES).map_or(true, |b| b.build), "no free bid behind a rival");

    // The counter at 100: the city is locked, nothing to bid for.
    g.global_counter = g.global_counter_limit;
    // The events all failed: nothing averts it.
    g.doom_end_quietly(ffh_core::deck::doom::DoomState::Failed);
    g.armageddon_do_turn();
    assert!(g.armageddon_began());
    for p in [BANNOR, ELVES, SHEAIM] {
        assert_eq!(victory::culture_bid(&g, p), None, "{p:?}");
    }
}

/// A culture bid under way stays while its estimate is a little under the mark that would start one
/// (the slider itself moves the estimate), and ends when it falls well below.
#[test]
fn a_culture_bid_under_way_is_kept() {
    let mut g = game();
    let capital = g.player_get_capital_city(ELVES).unwrap();
    let floor = g.culture_threshold(g.d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL));
    give_techs(&mut g, ELVES, &["TECH_DRAMA"]);
    let under = (1..floor).rev().find(|&c| {
        g.city_set_culture(capital, ELVES, c, true, true);
        victory::culture_bid(&g, ELVES).is_none()
    });
    let under = under.expect("a culture too low for a bid");
    g.player_set_commerce_percent(ELVES, CommerceType::COMMERCE_CULTURE, 40);
    assert_eq!(victory::culture_bid(&g, ELVES).map(|b| (b.city, b.slider)), Some((capital, 40)), "at {under} of {floor}");
    g.city_set_culture(capital, ELVES, under / 2, true, true);
    assert_eq!(victory::culture_bid(&g, ELVES), None, "far below the mark");
}

/// Of two players that may both bid, one does, and whether the other's culture slider is up or down
/// changes nothing for the first: they do not take turns in starting and giving up a bid.
#[test]
fn two_players_do_not_take_turns_at_the_culture_bid() {
    let mut g = game();
    for (p, commerce) in [(ELVES, 60), (BANNOR, 100)] {
        give_techs(&mut g, p, &["TECH_DRAMA"]);
        let c = g.player_get_capital_city(p).unwrap();
        g.city_change_base_yield_rate(c, YieldType::YIELD_COMMERCE, commerce);
    }
    let bids = |g: &Game| [ELVES, BANNOR].map(|p| victory::culture_bid(g, p).is_some());
    let down = bids(&g);
    assert_eq!(down, [false, true], "the better one");
    g.player_set_commerce_percent(BANNOR, CommerceType::COMMERCE_CULTURE, 40);
    assert_eq!(bids(&g), down, "its slider up");
}

/// A culture bid is due when we count on the counter reaching 100, not at the end of the doom clock;
/// a Tower under way that stands a little later keeps the plan.
#[test]
fn a_culture_bid_does_not_take_the_plan_from_a_tower() {
    let mut g = game();
    let capital = g.player_get_capital_city(BANNOR).unwrap();
    give_techs(&mut g, BANNOR, &TOWER_TECHS);
    for name in ["BUILDING_TOWER_OF_DIVINATION", "BUILDING_TOWER_OF_THE_ELEMENTS"] {
        let b = building(&g, name);
        g.city_set_num_real_building(capital, b, 1);
    }
    g.players[BANNOR].grand_plan.route = Route::BuildLifeboat;
    g.global_counter = g.global_counter_limit / 2;
    let (likely, clock) = (victory::turns_to_100_likely(&g), victory::turns_to_100(&g));
    let found = (1..=400).rev().any(|hammers| {
        let now = g.city_yield_rate(capital, YieldType::YIELD_PRODUCTION);
        g.city_change_base_yield_rate(capital, YieldType::YIELD_PRODUCTION, hammers - now);
        victory::tower_eta(&g, BANNOR).is_some_and(|eta| eta > likely && eta < clock && eta <= victory::prep_turns(&g) - 5)
    });
    assert!(found, "no production gives a Tower between {likely} and {clock} turns away");
    let floor = g.culture_threshold(g.d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL));
    g.city_set_culture(capital, BANNOR, floor, true, true);
    let bid = victory::prep_races(&g, BANNOR).into_iter().find(|r| r.goal == Goal::Culture).expect("a culture bid");
    assert_eq!(bid.eta, likely);
    assert_eq!(victory::plan_ours(&g, BANNOR).goal(), Some(Goal::Tower));
}

/// A Great Bard goes to the culture bid's city, but one on an island with no way there is left to
/// his other uses (`units::great_person`).
#[test]
fn a_bard_without_a_way_to_the_bids_city_is_left_to_other_uses() {
    let mut g = game();
    let d = g.d;
    let capital = g.player_get_capital_city(ELVES).unwrap();
    let floor = g.culture_threshold(d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL));
    g.city_set_culture(capital, ELVES, floor, true, true);
    g.players[ELVES].turn_active = true;
    let great_work = |g: &mut Game, x: i32, y: i32| {
        let bard = g.player_init_unit(ELVES, g.d.t::<UnitType>("UNIT_ARTIST"), x, y, Some(UnitAIType::UNITAI_ARTIST), None);
        let grp = g.units[bard].group.unwrap();
        let mut v = ffh_ai::view::View::new(g, ELVES);
        victory::great_work(g, &mut v, grp, bard)
    };

    // An island of one plot, away from every city.
    let around = |g: &Game, q: PlotIdx| -> Vec<PlotIdx> {
        let (x, y) = g.map.xy(q);
        (0..DirectionType::NUM).filter_map(|i| g.plot_direction(x, y, DirectionType::from_usize(i))).collect()
    };
    let cities: Vec<(i32, i32)> = g.cities.ids().into_iter().map(|c| (g.cities[c].x, g.cities[c].y)).collect();
    let far = |g: &Game, q: PlotIdx| {
        let (x, y) = g.map.xy(q);
        cities.iter().all(|&(cx, cy)| g.plot_distance(x, y, cx, cy) > 4)
    };
    let island = g.map.plot_ids().find(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && around(&g, q).len() == 8 && far(&g, q)).expect("land away from the cities");
    for q in around(&g, island) {
        g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    assert_eq!(victory::plan_ours(&g, ELVES).goal(), Some(Goal::Culture));

    let (x, y) = g.map.xy(island);
    assert!(!great_work(&mut g, x, y), "no way to the capital");
    let (x, y) = (g.cities[capital].x, g.cities[capital].y);
    assert!(great_work(&mut g, x, y), "in the capital he performs it");
}

#[test]
fn the_demonic_side_prepares_no_lifeboat() {
    let mut g = game();
    for p in [BANNOR, ELVES] {
        assert!(victory::can_prepare(&g, p), "{p:?} can win by holding a lifeboat");
    }
    assert!(!victory::can_prepare(&g, SHEAIM), "the Sheaim win only the demonic way");
    // Hyborem comes when the counter passes 25.
    g.global_counter = g.global_counter_limit;
    g.armageddon_do_turn();
    let infernals = g.infernal_player().expect("Hyborem came");
    assert!(!victory::can_prepare(&g, infernals));
    assert!(victory::prep_races(&g, infernals).is_empty());
}
