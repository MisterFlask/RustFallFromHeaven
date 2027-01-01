//! The AI and the Armageddon ending (`ending.rs`; docs/ARMAGEDDON_ENDING.md): each test builds
//! its civilizations by hand (cities on the best free sites of a generated map), brings the
//! counter to 100, and asks what a civilization would do. No turn is played.

use ffh_ai::ending::{self, Stance};
use ffh_ai::victory::{self, Goal};
use ffh_core::armageddon::LifeboatKind;
use ffh_core::ffh::cards::world;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::structs::TradeData;
use ffh_data::*;

const CIVS: [(&str, &str); 3] = [("CIVILIZATION_BANNOR", "LEADER_SABATHIEL"), ("CIVILIZATION_LJOSALFAR", "LEADER_ARENDEL"), ("CIVILIZATION_SHEAIM", "LEADER_TEBRYN")];
const BANNOR: PlayerId = PlayerId(0);
const ELVES: PlayerId = PlayerId(1);
const SHEAIM: PlayerId = PlayerId(2);

/// The three civilizations with two cities each, no barbarian spawns, no starting units.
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
    g.elapsed_game_turns = 20;
    g.setup.game_turn = 20;
    g
}

/// The counter reaches 100: Armageddon begins, Carcosa rises, Hyborem comes.
fn begin(g: &mut Game) {
    g.global_counter = g.global_counter_limit;
    // The events all failed: nothing averts it.
    g.doom_end_quietly(ffh_core::deck::doom::DoomState::Failed);
    g.armageddon_do_turn();
    assert!(g.armageddon_began());
}

fn carcosa(g: &Game) -> CityId {
    let l = g.armageddon.lifeboats.iter().find(|l| l.kind == LifeboatKind::Carcosa).expect("Carcosa rose");
    g.map.plots[l.plot].plot_city.expect("Carcosa stands")
}

/// Carcosa changes hands (its id with it).
fn give_carcosa(g: &mut Game, p: PlayerId) -> CityId {
    let c = carcosa(g);
    g.player_acquire_city(p, c, false, true, true);
    carcosa(g)
}

/// The Infernals, who came when the counter passed 25: Carcosa is theirs when it rises.
fn infernals(g: &Game) -> PlayerId {
    g.infernal_player().expect("Hyborem came")
}

/// A second lifeboat: the Elves' capital, legendary when the counter reaches 100.
fn legendary_capital(g: &mut Game) -> CityId {
    let capital = g.players[ELVES].capital_city.unwrap();
    let legendary = g.culture_threshold(g.d.t::<CultureLevelType>("CULTURELEVEL_LEGENDARY"));
    g.city_set_culture(capital, ELVES, legendary, true, true);
    capital
}

#[test]
fn nothing_before_the_counter_reaches_100() {
    let g = game();
    for p in [BANNOR, ELVES, SHEAIM] {
        assert_eq!(ending::stance(&g, p), Stance::None);
        assert!(ending::targets(&g, p).is_empty() && ending::rival(&g, p).is_none() && !ending::musters(&g, p));
    }
    let c = g.players[BANNOR].cities[0];
    assert_eq!((ending::guard(&g, c), ending::city_bonus(&g, ELVES, c), ending::raze_captured(&g, ELVES, c)), (0, 0, None));
}

#[test]
fn everyone_seeks_carcosa_from_the_infernals() {
    let mut g = game();
    begin(&mut g);
    let c = carcosa(&g);
    let h = infernals(&g);
    assert_eq!(g.cities[c].owner, h);
    for p in [BANNOR, ELVES] {
        assert_eq!(ending::stance(&g, p), Stance::Seek, "{p:?}");
        assert_eq!(ending::targets(&g, p), vec![c]);
        assert!(ending::musters(&g, p), "it builds an army for the lifeboat");
        assert!(ending::city_bonus(&g, p, c) > 0);
        // The Infernals are the civilization to go to war with.
        assert_eq!(ending::rival(&g, p), Some(h));
    }
    // The Sheaim are on the Infernals' side, and leave Carcosa to them.
    assert_eq!(ending::stance(&g, SHEAIM), Stance::Destroy);
    assert!(ending::targets(&g, SHEAIM).is_empty());
    // The Infernals win only if no mortal holds a lifeboat: they guard Carcosa, which they cannot
    // raze, and have nothing else to take.
    assert_eq!(ending::stance(&g, h), Stance::Destroy);
    assert!(ending::targets(&g, h).is_empty());
    assert!(ending::guard(&g, c) > 0);
    // An ordinary city is nobody's target.
    let other = g.players[BANNOR].cities[0];
    assert_eq!(ending::city_bonus(&g, ELVES, other), 0);
    // The timer is the time the planner has left.
    assert_eq!(victory::turns_left(&g), g.armageddon_turns_left().unwrap());
}

#[test]
fn the_holder_keeps_its_lifeboat_and_the_others_come_for_it() {
    let mut g = game();
    begin(&mut g);
    let c = give_carcosa(&mut g, BANNOR);
    assert_eq!(ending::stance(&g, BANNOR), Stance::Hold);
    assert!(ending::targets(&g, BANNOR).is_empty() && !ending::musters(&g, BANNOR));
    assert!(ending::guard(&g, c) > 0, "the lifeboat keeps more defenders");
    assert_eq!(ending::guard(&g, g.players[BANNOR].cities[0]), 0);
    // Holding it until the timer runs out is the holder's victory plan.
    let plan = victory::plan(&g, BANNOR);
    assert_eq!(plan.goal(), Some(Goal::Lifeboat));
    assert_eq!(plan.rival, None);
    // The others still seek it, and its holder is the rival their plans name.
    // (The Sheaim want it out of mortal hands, not for themselves.)
    for (p, stance) in [(ELVES, Stance::Seek), (SHEAIM, Stance::Destroy)] {
        assert_eq!(ending::stance(&g, p), stance);
        assert_eq!(ending::rival(&g, p), Some(BANNOR));
        let plan = victory::plan(&g, p);
        assert_eq!(plan.rival.map(|(q, r)| (q, r.goal)), Some((BANNOR, Goal::Lifeboat)));
        assert_eq!(victory::rival_team(&g, &plan), Some(g.players[BANNOR].team));
    }
    // The Sheaim lose while it stands: they make no peace with its holder. A seeker may.
    let bannor = g.players[BANNOR].team;
    assert!(ending::no_peace(&g, SHEAIM, bannor) && !ending::no_peace(&g, ELVES, bannor));
    // The Infernals, Carcosa lost, with a city of their own (Hyborem arrives with settlers) come
    // for it.
    let h = infernals(&g);
    let taken: Vec<PlotIdx> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
    let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && g.map.plots[q].owner.is_none()).collect();
    let site = world::best_sites(&g, &land, 1, None, &taken)[0];
    let (x, y) = g.map.xy(site);
    g.player_init_city(h, x, y, true, true);
    assert_eq!(ending::targets(&g, h), vec![c]);
    assert_eq!(ending::rival(&g, h), Some(BANNOR));
}

/// The Sheaim go to war with the owners of all the lifeboats at once, the Infernals with one; a seeker does not.
#[test]
fn the_sheaim_fight_every_lifeboats_owner_at_once() {
    let mut g = game();
    legendary_capital(&mut g);
    begin(&mut g);
    let team = |g: &Game, p: PlayerId| g.players[p].team;
    let (h, elves) = (infernals(&g), team(&g, ELVES));
    g.team_meet(team(&g, h), elves, false);
    assert_eq!(ending::stance(&g, h), Stance::Destroy);
    assert_eq!(ending::wars_now(&g, h), vec![elves]);
    // Another owner waits for the end of that war.
    let built = g.players[BANNOR].cities[0];
    let plot = g.city_plot(built);
    g.armageddon.lifeboats.push(ffh_core::armageddon::Lifeboat { kind: LifeboatKind::Culture, building: None, plot, razed: false });
    g.team_meet(team(&g, h), team(&g, BANNOR), false);
    assert_eq!(ending::wars_now(&g, h).len(), 1);
    let first = ending::wars_now(&g, h)[0];
    g.team_declare_war(team(&g, h), first, false, None);
    assert!(ending::wars_now(&g, h).is_empty());
    g.armageddon.lifeboats.pop();
    // No peace with the owner, nor with its master, whose peace would be the owner's too.
    assert!(ending::no_peace(&g, h, elves) && !ending::no_peace(&g, h, team(&g, SHEAIM)));
    let master = team(&g, SHEAIM);
    g.teams[elves].vassal[master] = true;
    assert!(ending::no_peace(&g, h, team(&g, SHEAIM)));
    g.teams[elves].vassal[master] = false;
    give_carcosa(&mut g, BANNOR);
    let (bannor, elves, sheaim) = (team(&g, BANNOR), team(&g, ELVES), team(&g, SHEAIM));
    assert!(ending::wars_now(&g, SHEAIM).is_empty(), "not met yet");
    for t in [bannor, elves] {
        g.team_meet(sheaim, t, false);
    }
    assert_eq!(ending::wars_now(&g, SHEAIM), vec![bannor, elves]);
    assert!(ending::wars_now(&g, ELVES).is_empty());
    g.team_declare_war(sheaim, elves, false, None);
    assert_eq!(ending::wars_now(&g, SHEAIM), vec![bannor]);
}

#[test]
fn a_captured_lifeboat_is_kept_by_mortals_and_razed_by_the_demonic_side() {
    let mut g = game();
    let capital = legendary_capital(&mut g);
    begin(&mut g);
    assert!(g.city_is_lifeboat(capital));
    let h = infernals(&g);
    assert_eq!(ending::raze_captured(&g, BANNOR, capital), Some(false));
    assert_eq!(ending::raze_captured(&g, SHEAIM, capital), Some(true));
    assert_eq!(ending::raze_captured(&g, h, capital), Some(true));
    // Carcosa cannot be razed: the demonic side keeps it.
    let c = give_carcosa(&mut g, BANNOR);
    assert_eq!(ending::raze_captured(&g, h, c), Some(false));
    assert!(!ffh_ai::diplomacy::raze_conquered_city(&g, h, c));
    // Another city is the usual question.
    assert_eq!(ending::raze_captured(&g, h, g.players[BANNOR].cities[0]), None);
}

#[test]
fn the_demonic_side_razes_the_lifeboats_it_holds_once_none_is_left_to_take() {
    let mut g = game();
    let capital = legendary_capital(&mut g);
    begin(&mut g);
    let h = infernals(&g);
    let c = carcosa(&g);
    assert_eq!(ending::stance(&g, h), Stance::Destroy);
    // The Elves' lifeboat is still theirs: the Infernals' own lifeboats wait.
    assert_eq!(ending::targets(&g, h), vec![capital]);
    // The Infernals take it: nothing is left to take, and they raze it; Carcosa stays.
    g.player_acquire_city(h, capital, false, true, true);
    let capital = g.players[h].cities.iter().copied().find(|&x| x != c).expect("the captured lifeboat");
    assert!(ending::targets(&g, h).is_empty());
    ending::raze_own(&mut g, h);
    assert!(!g.cities.contains(capital), "the captured lifeboat is razed");
    assert!(g.cities.contains(c) && g.city_is_lifeboat(c), "Carcosa cannot be razed");
    assert_eq!(g.lifeboats_standing().len(), 1);
}

/// The Bannor's capital is where Auric ascended (the fixture: any civilization's may be).
fn winter(g: &mut Game) -> CityId {
    let c = g.players[BANNOR].capital_city.unwrap();
    g.ev_project_built(c, g.d.t::<ProjectType>("PROJECT_ASCENSION"));
    assert_eq!(g.winter_city(), Some(c));
    c
}

#[test]
fn the_endless_winter_is_everyones_first_target() {
    let mut g = game();
    let throne = winter(&mut g);
    // From the Ascension on, before Armageddon: its clock is its own.
    assert_eq!(ending::targets(&g, ELVES), vec![throne]);
    assert_eq!((ending::stance(&g, BANNOR), ending::stance(&g, ELVES)), (Stance::Hold, Stance::None));
    assert!(ending::guard(&g, throne) > 0);
    begin(&mut g);
    let c = give_carcosa(&mut g, ELVES);
    assert_eq!(ending::stance(&g, BANNOR), Stance::Hold);
    assert!(ending::targets(&g, BANNOR).is_empty());
    assert_eq!(victory::plan(&g, BANNOR).goal(), Some(Goal::Lifeboat));
    assert!(ending::guard(&g, throne) > ending::guard(&g, c));
    // The lifeboat's holder keeps it and wants the throne taken all the same.
    assert_eq!(ending::stance(&g, ELVES), Stance::Hold);
    assert_eq!(ending::targets(&g, ELVES), vec![throne]);
    assert!(ending::musters(&g, ELVES));
    for p in [SHEAIM, infernals(&g)] {
        if g.players[p].cities.is_empty() {
            continue;
        }
        assert_eq!(ending::targets(&g, p), vec![throne, c]);
        assert!(ending::city_bonus(&g, p, throne) > ending::city_bonus(&g, p, c));
    }
    // Taken, it is razed, but by Auric's own civilization.
    for p in [ELVES, SHEAIM, infernals(&g)] {
        assert_eq!(ending::raze_captured(&g, p, throne), Some(true));
    }
    assert_eq!(ending::raze_captured(&g, BANNOR, throne), Some(false));
    // Lost with Auric alive, it is his civilization's to win back, and nobody else's concern.
    g.city_set_population(throne, 5);
    g.player_acquire_city(SHEAIM, throne, true, false, true);
    let throne = g.winter_city().unwrap();
    assert_eq!(ending::targets(&g, BANNOR), vec![throne, c]);
    assert!(ending::targets(&g, ELVES).is_empty());
    // Auric dead, the usual ending.
    let auric = g.winter().unwrap().auric;
    g.unit_kill(auric, false, None);
    assert_eq!(ending::targets(&g, BANNOR), vec![c]);
}

/// Enemies who can reach the Endless Winter's holder make peace to go after it.
#[test]
fn enemies_make_peace_to_stop_the_endless_winter() {
    let mut g = game();
    winter(&mut g);
    begin(&mut g);
    let (bannor, elves, sheaim) = (g.players[BANNOR].team, g.players[ELVES].team, g.players[SHEAIM].team);
    let near = |g: &Game, p: PlayerId| ending::truce(g, p, if p == ELVES { sheaim } else { elves });
    // (The fixture's map decides who reaches the Bannor over land.)
    let reach: Vec<PlayerId> = [ELVES, SHEAIM].into_iter().filter(|&p| near(&g, p)).collect();
    assert!(!reach.is_empty(), "the fixture: somebody reaches the holder");
    for p in reach {
        assert_eq!(ending::rival(&g, p), Some(BANNOR));
        assert!(!ending::truce(&g, p, bannor), "no peace with the holder");
    }
    assert!(ending::no_peace(&g, ELVES, bannor) && ending::no_peace(&g, SHEAIM, bannor));
    assert!(!ending::no_peace(&g, ELVES, sheaim) && !ending::no_peace(&g, BANNOR, elves));
    assert!(!ending::truce(&g, BANNOR, elves), "the holder wants none for this");
}

/// So do the enemies of a lifeboat's holder, when one of them fights it; the holder does not.
#[test]
fn enemies_make_peace_to_take_a_lifeboat() {
    let mut g = game();
    begin(&mut g);
    give_carcosa(&mut g, BANNOR);
    let (bannor, elves, sheaim) = (g.players[BANNOR].team, g.players[ELVES].team, g.players[SHEAIM].team);
    g.team_declare_war(elves, bannor, false, None);
    assert_eq!(ending::rival(&g, ELVES), Some(BANNOR));
    assert!(ending::truce(&g, ELVES, sheaim), "a war beside the one for the lifeboat");
    assert!(!ending::truce(&g, ELVES, bannor), "no peace with the holder for this");
    assert!(!ending::truce(&g, BANNOR, sheaim), "the holder has nothing to take");
}

/// Peace takes two: a civilization that wants it for the lifeboat's sake also accepts it when offered,
/// though it is winning the other war.
#[test]
fn a_winner_accepts_peace_to_take_a_lifeboat() {
    let mut g = game();
    begin(&mut g);
    give_carcosa(&mut g, BANNOR);
    let (bannor, elves, sheaim) = (g.players[BANNOR].team, g.players[ELVES].team, g.players[SHEAIM].team);
    g.team_declare_war(elves, sheaim, false, None);
    g.teams[elves].ai_at_war_counter[sheaim] = 20;
    g.players[ELVES].power = 100_000;
    let treaty = [TradeData { item_type: TradeableItem::TRADE_PEACE_TREATY, data: 0, offering: false, hidden: false }];
    let accepts = |g: &Game| ffh_ai::diplomacy::consider_offer(g, ELVES, SHEAIM, &treaty, &treaty);
    let began = g.armageddon.began.take();
    assert!(!accepts(&g), "winning, and no ending yet");
    g.armageddon.began = began;
    g.team_declare_war(elves, bannor, false, None);
    assert!(ending::truce(&g, ELVES, sheaim));
    assert!(accepts(&g));
}

/// The master of a lifeboat's holder is no other enemy: peace with it would end the war for the lifeboat.
#[test]
fn no_truce_with_the_holders_master() {
    let mut g = game();
    begin(&mut g);
    give_carcosa(&mut g, BANNOR);
    let (bannor, elves, sheaim) = (g.players[BANNOR].team, g.players[ELVES].team, g.players[SHEAIM].team);
    g.team_declare_war(elves, bannor, false, None);
    assert!(ending::truce(&g, ELVES, sheaim));
    g.teams[bannor].vassal[sheaim] = true;
    assert_eq!(ending::rival(&g, ELVES), Some(BANNOR));
    assert!(!ending::truce(&g, ELVES, sheaim));
}

/// An enemy that holds a lifeboat too is no distraction from the nearer holder.
#[test]
fn two_holders_are_two_targets() {
    let mut g = game();
    legendary_capital(&mut g);
    begin(&mut g);
    give_carcosa(&mut g, SHEAIM);
    let (bannor, elves, sheaim) = (g.players[BANNOR].team, g.players[ELVES].team, g.players[SHEAIM].team);
    assert_eq!(ending::targets(&g, BANNOR).len(), 2);
    g.team_declare_war(bannor, elves, false, None);
    g.team_declare_war(bannor, sheaim, false, None);
    assert!(!ending::truce(&g, BANNOR, elves) && !ending::truce(&g, BANNOR, sheaim));
}

/// City `c` has production in `order`, first in its queue.
fn begin_build(g: &mut Game, c: CityId, order: OrderType, data: i32) {
    g.city_clear_order_queue(c);
    g.city_push_order(c, order, data, -1, false, false, false, true);
    g.city_add_turn_production(c, 10);
    assert!(g.city_ending_ritual(c).is_some());
}

#[test]
fn a_lifeboat_wonder_under_way_is_a_target_after_the_standing_ones() {
    let mut g = game();
    let tower = g.d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY");
    let c = g.players[ELVES].cities[0];
    begin_build(&mut g, c, OrderType::ORDER_CONSTRUCT, tower.i());
    assert!(ending::targets(&g, BANNOR).is_empty(), "not before 100");
    begin(&mut g);
    let boat = carcosa(&g);
    let h = infernals(&g);
    assert_eq!(ending::targets(&g, BANNOR), vec![boat, c]);
    assert!(ending::city_bonus(&g, BANNOR, boat) > ending::city_bonus(&g, BANNOR, c) && ending::city_bonus(&g, BANNOR, c) > 0);
    assert_eq!(ending::rival(&g, BANNOR), Some(h), "the lifeboat that stands first");
    assert_eq!(ending::targets(&g, h), vec![c], "the demonic side stops it");
    assert_eq!(ending::targets(&g, ELVES), vec![boat]);
    // Whoever holds a lifeboat leaves another's alone: both win.
    give_carcosa(&mut g, BANNOR);
    assert!(ending::targets(&g, BANNOR).is_empty());
}

#[test]
fn ascension_under_way_is_everyones_target() {
    let mut g = game();
    let ascension = g.d.t::<ProjectType>("PROJECT_ASCENSION");
    let c = g.players[ELVES].cities[0];
    begin_build(&mut g, c, OrderType::ORDER_CREATE, ascension.i());
    begin(&mut g);
    assert_eq!(ending::targets(&g, infernals(&g)), vec![c]);
    give_carcosa(&mut g, BANNOR);
    assert_eq!(ending::stance(&g, BANNOR), Stance::Hold);
    for p in [BANNOR, SHEAIM] {
        assert!(ending::targets(&g, p).contains(&c), "{p:?}");
        assert!(ending::city_bonus(&g, p, c) > 0);
    }
    assert_eq!(ending::rival(&g, BANNOR), Some(ELVES));
}

/// The Infernals' army costs nothing while they hold Carcosa: one more soldier is free, however far
/// past the soldiers' allowance they are. With Carcosa lost he is not.
#[test]
fn the_infernals_price_no_soldier_while_they_hold_carcosa() {
    use ffh_ai::economy::{can_afford_unit, field_soldier_cost_x100, marginal_unit_cost_x100};
    let mut g = game();
    begin(&mut g);
    let h = infernals(&g);
    let at = g.city_plot(carcosa(&g));
    let (x, y) = g.map.xy(at);
    let beast = g.d.t::<UnitType>("UNIT_PIT_BEAST");
    while g.player_soldier_tally(h).over < 10 {
        g.player_init_unit(h, beast, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
    }
    assert!(g.player_army_is_free(h));
    assert_eq!((field_soldier_cost_x100(&g, h), marginal_unit_cost_x100(&g, h, true)), (0, 0));
    assert!(can_afford_unit(&g, h, true, false));
    give_carcosa(&mut g, BANNOR);
    assert!(!g.player_army_is_free(h) && field_soldier_cost_x100(&g, h) > 0);
}

/// The demonic side declares on a lifeboat's owner whatever else it fights: a raid war with that owner
/// becomes a war, and a war with somebody else does not wait for its end.
#[test]
fn a_lifeboats_owner_is_declared_on_beside_another_war() {
    use ffh_ai::view::View;
    let team = |g: &Game, p: PlayerId| g.players[p].team;
    let begun = || {
        let mut g = game();
        legendary_capital(&mut g);
        begin(&mut g);
        let ours = team(&g, infernals(&g));
        for p in [ELVES, BANNOR] {
            g.team_meet(ours, team(&g, p), false);
        }
        g
    };
    // The Infernals in a raid war with the owner.
    let mut g = begun();
    let h = infernals(&g);
    let (ours, elves, bannor) = (team(&g, h), team(&g, ELVES), team(&g, BANNOR));
    g.team_declare_raid(ours, elves, true);
    assert!(g.team_in_raid_war(ours, elves));
    let v = View::new(&g, h);
    ffh_ai::diplomacy::manage(&mut g, &v);
    assert!(g.team_at_full_war(ours, elves), "the raid war becomes a war");
    assert!(ending::wars_now(&g, h).is_empty(), "once");
    // The Infernals at war with a civilization without one.
    let mut g = begun();
    g.team_declare_war(ours, bannor, false, None);
    let v = View::new(&g, h);
    ffh_ai::diplomacy::manage(&mut g, &v);
    assert!(g.team_at_full_war(ours, elves));
    // The Sheaim at war with one owner, when another lifeboat rises.
    let sheaim = team(&g, SHEAIM);
    for t in [elves, bannor] {
        g.team_meet(sheaim, t, false);
    }
    g.team_declare_war(sheaim, elves, false, None);
    give_carcosa(&mut g, BANNOR);
    let v = View::new(&g, SHEAIM);
    ffh_ai::diplomacy::manage(&mut g, &v);
    assert!(g.team_at_full_war(sheaim, bannor) && g.team_at_full_war(sheaim, elves));
}

/// A human is told what peace would lose the AI: the lifeboat its side holds, or the Endless Winter.
#[test]
fn the_refusal_of_peace_names_its_reason() {
    for winter_runs in [false, true] {
        let mut g = game();
        if winter_runs {
            winter(&mut g);
        } else {
            begin(&mut g);
            give_carcosa(&mut g, BANNOR);
        }
        let (bannor, sheaim) = (g.players[BANNOR].team, g.players[SHEAIM].team);
        g.team_meet(sheaim, bannor, false);
        g.team_declare_war(sheaim, bannor, false, None);
        g.teams[sheaim].ai_at_war_counter[bannor] = 20;
        assert!(ending::no_peace(&g, SHEAIM, bannor));
        let treaty = [TradeData { item_type: TradeableItem::TRADE_PEACE_TREATY, data: 0, offering: false, hidden: false }];
        let v = ffh_ai::diplomacy::judge_offer(&g, SHEAIM, BANNOR, &treaty, &treaty, false);
        let want = if winter_runs { "no peace while the Endless Winter would win you the game" } else { "no peace while your side holds a lifeboat" };
        assert_eq!((v.accept, v.why.as_deref()), (false, Some(want)));
    }
}

/// A human that is about to win by its lifeboat is offered no peace for sale.
#[test]
fn a_rival_is_sold_no_peace() {
    use ffh_core::controller::Controller;
    use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
    #[derive(Default)]
    struct Asked(AtomicUsize);
    impl Controller for Asked {
        fn consider_offer(&self, _: &Game, _: PlayerId, _: PlayerId, _: &[TradeData], _: &[TradeData]) -> bool {
            self.0.fetch_add(1, Ordering::Relaxed);
            false
        }
    }
    let mut g = game();
    begin(&mut g);
    give_carcosa(&mut g, BANNOR);
    let asked = Arc::new(Asked::default());
    g.controllers[BANNOR] = asked.clone();
    g.players[BANNOR].human = true;
    let (bannor, elves) = (g.players[BANNOR].team, g.players[ELVES].team);
    g.team_meet(elves, bannor, false);
    g.team_declare_war(elves, bannor, false, None);
    for (a, b) in [(elves, bannor), (bannor, elves)] {
        g.teams[a].ai_at_war_counter[b] = 12;
    }
    g.players[BANNOR].power = 10_000;
    g.players[ELVES].power = 15_000;
    assert_eq!(victory::rival_team(&g, &victory::plan(&g, ELVES)), Some(bannor));
    let v = ffh_ai::view::View::new(&g, ELVES);
    for turn in 20..220 {
        g.setup.game_turn = turn;
        ffh_ai::offers::to_humans(&mut g, &v);
    }
    assert_eq!(asked.0.load(Ordering::Relaxed), 0);
}
