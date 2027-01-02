//! The Armageddon ending and the lifeboats (docs/ARMAGEDDON_ENDING.md). Each test builds its
//! civilizations by hand (cities on the best free sites of a generated map, no starting units),
//! sets the counter, and asks the rules.

use ffh_core::city::refusal::PyCreateRefusal;
use ffh_core::armageddon::{LifeboatKind, RazeOwnRefusal};
use ffh_core::ffh::cards::world;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const BANNOR: (&str, &str) = ("CIVILIZATION_BANNOR", "LEADER_SABATHIEL");
const ELVES: (&str, &str) = ("CIVILIZATION_LJOSALFAR", "LEADER_ARENDEL");
const SHEAIM: (&str, &str) = ("CIVILIZATION_SHEAIM", "LEADER_TEBRYN");
const ELOHIM: (&str, &str) = ("CIVILIZATION_ELOHIM", "LEADER_EINION");

/// A game of `civs` (civilization, leader), no barbarian spawns, no starting units, each with
/// `n` cities; past the turns in which no victory is tested.
fn game(civs: &[(&str, &str)], n: usize) -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, civs.len(), "WORLDSIZE_SMALL", 11);
    for (slot, (civ, leader)) in civs.iter().enumerate() {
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
    for i in 0..civs.len() {
        cities(&mut g, PlayerId(i as u8), n);
    }
    g.elapsed_game_turns = 20;
    g.setup.game_turn = 20;
    g
}

fn cities(g: &mut Game, p: PlayerId, n: usize) -> Vec<CityId> {
    let mut out = Vec::new();
    for _ in 0..n {
        let taken: Vec<PlotIdx> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
        let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).collect();
        let site = world::best_sites(g, &land, 1, None, &taken)[0];
        let (x, y) = g.map.xy(site);
        out.push(g.player_init_city(p, x, y, true, true));
    }
    out
}

/// A copy of the game to take another way.
fn fork(g: &Game) -> Game {
    Game::load(g.d, &g.save()).expect("reload")
}

fn set_score(g: &mut Game, p: u8, score: i32) {
    let t = team(g, p);
    g.team_score[t] = score;
}

/// Turns the block of plots into sea (before any city stands there).
fn flood(g: &mut Game, xs: std::ops::RangeInclusive<i32>, ys: std::ops::RangeInclusive<i32>) {
    let d = g.d;
    let (coast, ocean) = (d.t::<TerrainType>("TERRAIN_COAST"), d.t::<TerrainType>("TERRAIN_OCEAN"));
    for x in xs.clone() {
        for y in ys.clone() {
            let q = g.map.plot_xy(x, y).expect("on the map");
            g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
            let edge = x == *xs.start() || x == *xs.end() || y == *ys.start() || y == *ys.end();
            g.plot_set_terrain_type(q, if edge { coast } else { ocean }, false);
        }
    }
    g.map_recalculate_areas();
}

fn capital_plot(g: &Game, p: u8) -> PlotIdx {
    g.city_plot(g.player_get_capital_city(PlayerId(p)).unwrap())
}

fn team(g: &Game, p: u8) -> TeamId {
    g.players[PlayerId(p)].team
}

/// The counter reaches 100 and the ending begins.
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

/// The timer runs out.
fn run_out(g: &mut Game) {
    g.setup.game_turn = g.armageddon.began.unwrap() + g.armageddon.timer;
    g.elapsed_game_turns = g.setup.game_turn;
}

fn victory(g: &Game, name: &str) -> Option<VictoryType> {
    Some(g.d.t::<VictoryType>(name))
}

/// The living Infernals' player.
fn infernals(g: &Game) -> PlayerId {
    g.infernal_player().expect("the Infernals are alive")
}

#[test]
fn at_100_the_timer_starts_carcosa_rises_and_the_counter_stops() {
    // A map with a sea: the test map's own water is ten lake tiles.
    let mut g = game(&[BANNOR, ELVES], 0);
    flood(&mut g, 20..=34, 10..=24);
    for p in 0..2 {
        cities(&mut g, PlayerId(p), 2);
    }
    assert!(g.lifeboats_standing().is_empty());
    // The timer is a sixth of the doom clock, and the turn limit the two together (100 and 700
    // at Normal speed, where the clock is 600).
    let clock = g.doom_clock_turns();
    assert_eq!((g.armageddon_timer_turns(), g.armageddon_turn_limit()), (clock / 6, clock + clock / 6));
    assert_eq!(ffh_core::deck::doom::CLOCK_TURNS / ffh_core::armageddon::TIMER_DIVISOR, 100);
    let water_before = g.map.plot_ids().filter(|&q| g.plot_is_water(q)).count();
    begin(&mut g);
    assert_eq!(g.armageddon.began, Some(20));
    assert_eq!(g.armageddon_turns_left(), Some(clock / 6));

    let c = carcosa(&g);
    assert_eq!(g.cities[c].name, "Carcosa");
    let infernal = g.d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
    assert_eq!(g.player_get_civilization_type(g.cities[c].owner), Some(infernal), "the Infernals hold it");
    assert!(g.cities[c].population > 1, "it is not razed when taken");
    let plot = g.city_plot(c);
    assert!(g.map.plots[plot].units.len() >= ffh_core::armageddon::CARCOSA_GARRISON);
    assert!(g.city_is_lifeboat(c));
    assert_eq!(g.lifeboats_standing().len(), 1);
    assert_eq!(g.lifeboat_holder(plot), Some(g.players[g.cities[c].owner].team));
    assert!(g.mortal_winners().is_empty(), "the Infernals' lifeboat wins nobody the mortal victory");

    // It rose from the sea, with land around it, joined to a landmass by bridges ships may enter.
    assert!(g.map.plot_ids().filter(|&q| g.plot_is_water(q)).count() < water_before);
    assert!(!g.armageddon.bridges.is_empty());
    for &b in &g.armageddon.bridges {
        assert!(!g.plot_is_water(b));
        assert!(g.plot_is_raised_bridge(b));
    }
    assert!(!g.plot_is_raised_bridge(plot));
    // A ship beside a bridge may enter it; other land it may not.
    let d = g.d;
    let (bridge, sea) = g
        .armageddon
        .bridges
        .iter()
        .find_map(|&b| {
            let (bx, by) = g.map.xy(b);
            (0..DirectionType::NUM).find_map(|i| g.plot_direction(bx, by, DirectionType::from_usize(i)).filter(|&q| g.plot_is_water(q))).map(|q| (b, q))
        })
        .expect("a bridge beside water");
    let (qx, qy) = g.map.xy(sea);
    let ship = g.player_init_unit(PlayerId(0), d.t::<UnitType>("UNIT_GALLEY"), qx, qy, None, None);
    assert!(g.unit_can_move_into(ship, bridge, false, false, false));
    assert!(!g.unit_can_move_into(ship, capital_plot(&g, 0), false, false, false));
    let capital = g.city_plot(g.player_get_capital_city(PlayerId(0)).unwrap());
    assert_eq!(g.map.plots[plot].area, g.map.plots[capital].area, "a land army can walk there");
    // Everyone sees it.
    for p in 0..2 {
        assert!(g.map.plots[plot].revealed[team(&g, p)]);
    }

    // Irreversible: nothing moves the counter now.
    g.change_global_counter(-50);
    assert_eq!(g.get_global_counter(), 100);
    g.doom_clock_tick();
    assert_eq!(g.get_global_counter(), 100);
    // And it begins once.
    let n = g.cities.ids().len();
    g.armageddon_do_turn();
    assert_eq!(g.cities.ids().len(), n);
}

#[test]
fn carcosa_can_never_be_razed_traded_or_given_away() {
    let mut g = game(&[SHEAIM, BANNOR], 2);
    begin(&mut g);
    let c = carcosa(&g);
    // The Infernals hold it and cannot raze it, nor anyone who takes it.
    let h = infernals(&g);
    assert_eq!(g.cities[c].owner, h);
    assert_eq!(g.player_raze_own_refusal(h, c), Some(RazeOwnRefusal::Carcosa));
    assert!(!g.player_could_raze_conquest(PlayerId(0), c));
    // The Sheaim take it.
    let p = PlayerId(0);
    g.player_acquire_city(p, c, false, true, true);
    let c = carcosa(&g);
    assert_eq!(g.cities[c].owner, p);
    // Not on the last turn of the timer either.
    g.setup.game_turn = g.armageddon.began.unwrap() + g.armageddon.timer - 1;
    assert!(!g.player_can_raze(p, c));
    assert!(!g.player_could_raze_conquest(PlayerId(1), c));
    assert!(!g.city_is_auto_raze(c));
    assert_eq!(g.player_raze_own_refusal(p, c), Some(RazeOwnRefusal::Carcosa));
    assert!(!g.player_raze_own(p, c));
    // Not traded, given back or packed up.
    let item = ffh_core::structs::TradeData { item_type: TradeableItem::TRADE_CITIES, data: c.0 as i32, offering: false, hidden: false };
    assert!(!g.player_can_trade_item(p, PlayerId(1), &item, false));
    assert_eq!(g.city_liberation_player(c, false), None);
    assert!(g.city_pack_up_refusal(c).is_some());
    // Nor sunk.
    let plot = g.city_plot(c);
    g.plot_set_plot_type(plot, PlotType::PLOT_OCEAN, true);
    assert!(!g.plot_is_water(plot) && g.cities.contains(c));
}

#[test]
fn whoever_holds_a_lifeboat_when_the_timer_runs_out_wins() {
    let mut g = game(&[BANNOR, ELVES, SHEAIM], 2);
    begin(&mut g);
    let c = carcosa(&g);
    g.player_acquire_city(PlayerId(1), c, false, true, true);
    // Not before the timer runs out.
    g.test_victory();
    assert_eq!(g.victory, None);
    run_out(&mut g);
    assert_eq!(g.mortal_winners(), vec![team(&g, 1)]);
    g.test_victory();
    assert_eq!(g.victory, victory(&g, "VICTORY_MORTAL"));
    assert_eq!(g.winners, vec![team(&g, 1)]);
    assert_eq!(g.winner, Some(team(&g, 1)));
}

#[test]
fn several_holders_win_together_and_nobody_wins_with_no_holder() {
    let mut g = game(&[BANNOR, ELVES, SHEAIM], 2);
    let d = g.d;
    // The Tower of Mastery's city is a lifeboat site before 100, and a lifeboat after.
    let tower = d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY");
    let tower_city = g.players[PlayerId(0)].cities[1];
    let before = g.get_global_counter();
    g.armageddon_building_built(tower_city, tower);
    assert_eq!(g.get_global_counter(), before);
    assert!(g.city_is_lifeboat_site(tower_city) && !g.city_is_lifeboat(tower_city));
    begin(&mut g);
    assert!(g.city_is_lifeboat(tower_city));
    assert_eq!(g.lifeboats_standing().len(), 2);

    // The Infernals hold Carcosa, the Bannor the Tower's city. The Elves take Carcosa: both win.
    let mut nobody = fork(&g);
    let c = carcosa(&g);
    g.player_acquire_city(PlayerId(1), c, false, true, true);
    run_out(&mut g);
    g.test_victory();
    assert_eq!(g.winners, vec![team(&g, 0), team(&g, 1)]);

    // The Tower's city razed, Carcosa still the Infernals': no mortal holds a lifeboat, so the
    // demonic side wins (the Infernals and the Sheaim).
    let p = nobody.cities[tower_city].owner;
    nobody.player_disband(p, tower_city);
    assert_eq!(nobody.lifeboats_standing().len(), 1);
    run_out(&mut nobody);
    nobody.test_victory();
    assert_eq!(nobody.victory, victory(&nobody, "VICTORY_DEMONIC"));
    let h = infernals(&nobody);
    let mut demons = vec![team(&nobody, 2), nobody.players[h].team];
    demons.sort();
    assert_eq!(nobody.winners, demons);
    assert_ne!(nobody.game_state, GameStateType::GAMESTATE_ON);
}

#[test]
fn a_vassal_never_wins_and_its_lifeboat_is_its_masters() {
    let mut g = game(&[BANNOR, ELVES, SHEAIM], 2);
    begin(&mut g);
    let c = carcosa(&g);
    g.player_acquire_city(PlayerId(1), c, false, true, true);
    let (master, vassal) = (team(&g, 0), team(&g, 1));
    g.team_assign_vassal(master, vassal, false);
    assert!(g.team_is_a_vassal(vassal), "the oath holds at 100");
    assert_eq!(g.lifeboat_holder(g.city_plot(carcosa(&g))), Some(master));
    run_out(&mut g);
    g.test_victory();
    assert_eq!(g.winners, vec![master]);
}

#[test]
fn the_infernals_lifeboat_never_counts_for_a_master() {
    let mut g = game(&[BANNOR, ELVES], 2);
    begin(&mut g);
    let h = infernals(&g);
    let (master, vassal) = (team(&g, 0), g.players[h].team);
    g.team_assign_vassal(master, vassal, false);
    assert!(g.team_is_a_vassal(vassal));
    assert_eq!(g.lifeboat_holder(g.city_plot(carcosa(&g))), Some(vassal));
    assert!(g.mortal_winners().is_empty());
}

/// Carcosa changes hands only by conquest: its conqueror can neither form a vassal of it nor give it
/// to one, and nobody forms a vassal of it later. An Infernal vassal's lifeboat counts for no master.
#[test]
fn no_vassal_is_formed_of_carcosa_or_given_it() {
    use ffh_core::controller::{CaptureVassalOffer, CaptureVassalRefusal};
    use ffh_core::player::turn::FormVassalRefusal;
    let mut g = game(&[BANNOR, ELVES], 4);
    begin(&mut g);
    let p = PlayerId(0);
    let c = carcosa(&g);
    let plot = g.city_plot(c);
    let h = infernals(&g);
    assert_eq!(g.player_capture_vassal_refusal(p, c), Some(CaptureVassalRefusal::Carcosa));
    let q = g.player_conquered_city_question(p, c);
    assert_eq!(q.form_vassal, CaptureVassalOffer::Refused(CaptureVassalRefusal::Carcosa));
    assert!(q.give_to.is_empty());
    // With an Infernal Dominion to give it to, no more so.
    let infernal = g.player_get_civilization_type(h).unwrap();
    let leader = ffh_core::ffh::cards::sundering::faction_leader(&g, infernal, &[]).expect("a free leader");
    let v = g.add_player(leader, infernal);
    let (x, y) = g.map.plot_ids().map(|q| g.map.xy(q)).find(|&(x, y)| g.player_can_found(p, x, y, false)).expect("a site");
    g.player_init_city(v, x, y, true, true);
    let (master, vassal) = (team(&g, 0), g.players[v].team);
    g.team_assign_vassal(master, vassal, false);
    g.team_make_dominion(master, vassal);
    assert_eq!(g.team_dominions_of_civ(master, infernal, Some(h)), [v]);
    assert!(g.player_conquered_city_dominions(p, c).is_empty());
    // Taken, it stays its conqueror's, who cannot part with it either.
    g.player_acquire_city(p, c, true, false, true);
    let c = g.map.plots[plot].plot_city.unwrap();
    assert_eq!((g.cities[c].owner, g.lifeboat_holder(plot)), (p, Some(master)));
    let capital = g.player_get_capital_city(p);
    let mut cities: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&o| o != c && Some(o) != capital).take(2).collect();
    cities.push(c);
    assert_eq!(g.player_form_vassal_refusal(p, &cities), Some(FormVassalRefusal::Carcosa));
    assert_eq!(g.player_transfer_city_to_vassal_refusal(p, v, c), Some("Carcosa cannot be given away."));
    assert_eq!(g.player_transfer_city_to_vassal_refusal(p, v, cities[0]), None);
}

#[test]
fn the_most_cultured_city_is_locked_at_100() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let d = g.d;
    // The floor is Influential, a tenth of Legendary.
    let floor = d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL);
    assert_eq!(d.culture_levels[floor].base.type_, "CULTURELEVEL_INFLUENTIAL");
    let at = g.culture_threshold(floor);
    let (a, b) = (g.players[PlayerId(0)].cities[0], g.players[PlayerId(1)].cities[0]);
    for (c, culture) in [(a, at), (b, at + 1)] {
        let owner = g.cities[c].owner;
        g.city_set_culture(c, owner, culture, true, true);
        assert_eq!(g.cities[c].culture_level, Some(floor));
    }
    begin(&mut g);
    let locked: Vec<PlotIdx> = g.armageddon.lifeboats.iter().filter(|l| l.kind == LifeboatKind::Culture).map(|l| l.plot).collect();
    assert_eq!(locked, vec![g.city_plot(b)]);
    // It never passes on: not when another overtakes it, not when it is razed.
    let owner = g.cities[a].owner;
    g.city_set_culture(a, owner, 200_000, true, true);
    assert!(!g.city_is_lifeboat(a));
    let owner = g.cities[b].owner;
    g.player_disband(owner, b);
    assert!(!g.city_is_lifeboat(a));
    assert!(g.armageddon.lifeboats.iter().all(|l| l.kind != LifeboatKind::Culture || l.razed));
}

#[test]
fn no_city_below_the_floor_is_the_culture_lifeboat() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let floor = g.d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL);
    let below = g.culture_threshold(floor) - 1;
    let a = g.players[PlayerId(0)].cities[0];
    let owner = g.cities[a].owner;
    g.city_set_culture(a, owner, below, true, true);
    begin(&mut g);
    assert!(g.armageddon.lifeboats.iter().all(|l| l.kind != LifeboatKind::Culture));
    assert!(!g.city_is_lifeboat(a));
}

#[test]
fn the_most_cultured_city_before_100_is_the_one_100_would_lock() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let d = g.d;
    assert_eq!(g.most_cultured_city(), None, "no city is at the floor");
    let level = d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL);
    let floor = g.culture_threshold(level);
    let (a, b) = (g.players[PlayerId(0)].cities[0], g.players[PlayerId(1)].cities[0]);
    for (c, culture) in [(a, floor + 100), (b, floor + 500)] {
        let owner = g.cities[c].owner;
        g.city_set_culture(c, owner, culture, true, true);
        g.city_set_culture_level(c, Some(level), true);
    }
    assert_eq!(g.most_cultured_city(), Some(b));
    begin(&mut g);
    assert!(g.city_is_lifeboat(b));
}

#[test]
fn a_players_towers_and_altar_stage_are_counted_from_its_buildings() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let d = g.d;
    let (bannor, elves) = (PlayerId(0), PlayerId(1));
    let towers = ffh_core::armageddon::mastery_towers(d);
    assert_eq!(towers.len(), 4, "the four lesser towers");
    assert_eq!(ffh_core::armageddon::mastery_towers_needed(d), 2, "the Tower of Mastery needs two of them");
    assert_eq!(ffh_core::armageddon::altar_stages(d).len(), 3);
    assert!(g.player_mastery_towers(bannor).is_empty());
    assert_eq!(g.player_altar_stage(bannor), None);

    let city = g.players[bannor].cities[0];
    for name in ["BUILDING_TOWER_OF_DIVINATION", "BUILDING_TOWER_OF_NECROMANCY"] {
        g.city_set_num_real_building(city, d.t::<BuildingType>(name), 1);
    }
    let have: Vec<&str> = g.player_mastery_towers(bannor).iter().map(|&bc| d.building_classes[bc].base.type_.as_str()).collect();
    assert_eq!(have, ["BUILDINGCLASS_TOWER_OF_DIVINATION", "BUILDINGCLASS_TOWER_OF_NECROMANCY"]);
    assert!(g.player_mastery_towers(elves).is_empty(), "another player's towers are not counted");

    // The altar: the stage standing (a later stage replaces the one before it).
    let city = g.players[elves].cities[0];
    g.city_set_num_real_building(city, d.t::<BuildingType>("BUILDING_ALTAR_OF_THE_LUONNOTAR"), 1);
    assert_eq!(g.player_altar_stage(elves), Some(1));
    g.city_set_num_real_building(city, d.t::<BuildingType>("BUILDING_ALTAR_OF_THE_LUONNOTAR"), 0);
    g.city_set_num_real_building(city, d.t::<BuildingType>("BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED"), 1);
    assert_eq!(g.player_altar_stage(elves), Some(2));
    assert_eq!(g.player_altar_stage(bannor), None);
}

#[test]
fn the_demonic_side_wins_when_no_mortal_holds_a_lifeboat_at_the_end() {
    let mut g = game(&[BANNOR, ELVES, SHEAIM], 2);
    begin(&mut g);
    // Hyborem came at 25: the Infernals are the demonic side with the Sheaim.
    let hyborem = infernals(&g);
    let mut demons = vec![team(&g, 2), g.players[hyborem].team];
    demons.sort();
    assert_eq!(g.demonic_winners(), demons);
    let sides = g.player_sides(PlayerId(2));
    assert!(!sides.mortal && sides.demonic, "the Sheaim win only the demonic way");
    let sides = g.player_sides(PlayerId(0));
    assert!(sides.mortal && !sides.demonic);

    // Nothing before the timer runs out, though no mortal holds a lifeboat.
    g.test_victory();
    assert_eq!(g.victory, None);
    let mut taken = fork(&g);
    let mut none_left = fork(&g);
    run_out(&mut g);
    g.test_victory();
    assert_eq!(g.victory, victory(&g, "VICTORY_DEMONIC"));
    assert_eq!(g.winners, demons);

    // A mortal holds Carcosa when the timer runs out: the mortal victory, and the demons lose.
    let c = carcosa(&taken);
    taken.player_acquire_city(PlayerId(0), c, false, true, true);
    run_out(&mut taken);
    taken.test_victory();
    assert_eq!(taken.victory, victory(&taken, "VICTORY_MORTAL"));
    assert_eq!(taken.winners, vec![team(&taken, 0)]);

    // With no civilization of the demonic side alive (Carcosa in the barbarians' hands), nobody
    // wins.
    let c = carcosa(&none_left);
    let barbarian = none_left.barbarian_player();
    none_left.player_acquire_city(barbarian, c, false, true, true);
    for p in [PlayerId(2), hyborem] {
        for c in none_left.players[p].cities.clone() {
            none_left.city_kill(c, true);
        }
        none_left.player_set_alive(p, false);
    }
    run_out(&mut none_left);
    none_left.test_victory();
    assert_eq!(none_left.victory, victory(&none_left, "VICTORY_DEMONIC"));
    assert!(none_left.winners.is_empty());
}

/// The Sheaim win only the demonic way: Carcosa in their hands is a mortal victory for nobody, and
/// the demonic side wins together. Hyborem's Contract, which would give them nothing, is barred.
#[test]
fn the_sheaim_win_only_with_the_demonic_side() {
    let mut g = game(&[BANNOR, SHEAIM], 2);
    let d = g.d;
    let p = PlayerId(1);
    begin(&mut g);
    let contract = g.contract_project().expect("Hyborem's Contract");
    let home = g.players[p].cities[0];
    let sheaim = d.t::<CivilizationType>("CIVILIZATION_SHEAIM");
    assert_eq!(g.py_create_refusal(home, contract, false, false), Some(PyCreateRefusal::Civilization(sheaim)));
    let bannor = g.players[PlayerId(0)].cities[0];
    assert_ne!(g.py_create_refusal(bannor, contract, false, false), Some(PyCreateRefusal::Civilization(sheaim)));
    let c = carcosa(&g);
    g.player_acquire_city(p, c, false, true, true);
    assert!(g.mortal_winners().is_empty());
    let mut demons = vec![team(&g, 1), g.players[infernals(&g)].team];
    demons.sort();
    run_out(&mut g);
    g.test_victory();
    assert_eq!(g.victory, victory(&g, "VICTORY_DEMONIC"));
    assert_eq!(g.winners, demons);
}

/// The Infernals know the world's techs again as Carcosa rises, and its legion arrives: three squads, and
/// another every tenth of the timer while they hold the city.
#[test]
fn the_infernals_get_the_worlds_techs_and_a_legion_at_carcosa() {
    let mut g = game(&[BANNOR, ELVES], 2);
    g.armageddon.hyborem_done = true;
    g.armageddon_summon_hyborem();
    let h = infernals(&g);
    let late = g.d.t::<TechType>("TECH_IRON_WORKING");
    assert!(!g.team_is_has_tech(g.players[h].team, Some(late)));
    for p in [0, 1] {
        let t = team(&g, p);
        g.team_set_has_tech(t, late, true, Some(PlayerId(p)), false, false);
    }
    let beast = g.d.t::<UnitType>("UNIT_PIT_BEAST");
    let beasts = |g: &Game, p: PlayerId| g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == beast).count();
    begin(&mut g);
    assert!(g.team_is_has_tech(g.players[h].team, Some(late)));
    assert_eq!(beasts(&g, h), 3);
    // They pay nothing for their units while they hold it.
    assert!(g.player_army_is_free(h) && !g.player_army_is_free(PlayerId(0)));
    assert_eq!(g.player_calculate_unit_cost(h) + g.player_calculate_unit_supply(h), 0);
    let began = g.armageddon.began.unwrap();
    let mut turn = |g: &mut Game, after: i32| {
        g.setup.game_turn = began + after;
        g.armageddon_do_turn();
        beasts(g, h)
    };
    let every = g.legion_turns();
    assert_eq!(turn(&mut g, 0), 3);
    assert_eq!(turn(&mut g, every - 1), 3);
    assert_eq!(turn(&mut g, every), 4);
    // Taken from them, Carcosa calls nothing, for anybody.
    let c = carcosa(&g);
    let bannor = PlayerId(0);
    g.player_acquire_city(bannor, c, true, false, true);
    let c = carcosa(&g);
    assert_eq!(g.cities[c].owner, bannor);
    assert!(!g.player_army_is_free(h));
    let before = beasts(&g, h);
    assert_eq!(turn(&mut g, 2 * every), before);
    assert_eq!(beasts(&g, bannor), 0);
}

#[test]
fn with_no_infernals_alive_at_100_new_ones_are_given_carcosa() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let infernal = g.d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
    let count = |g: &Game| g.player_ids().filter(|&p| g.players[p].alive && g.player_get_civilization_type(p) == Some(infernal)).count();
    // Hyborem's arrival at 25 already passed (as if the Infernals came and were destroyed).
    g.armageddon.hyborem_done = true;
    assert_eq!(count(&g), 0);
    begin(&mut g);
    assert_eq!(count(&g), 1);
    let c = carcosa(&g);
    let h = g.cities[c].owner;
    assert_eq!(g.player_get_civilization_type(h), Some(infernal));
    assert!(g.players[h].alive);
    assert_eq!(g.players[h].cities, vec![c]);
    assert!(g.map.plots[g.city_plot(c)].units.len() >= ffh_core::armageddon::CARCOSA_GARRISON);

    // With the Infernals alive, they are given it: no second Infernal civilization.
    let mut g = game(&[BANNOR, ELVES], 2);
    begin(&mut g);
    assert_eq!(count(&g), 1);
    assert_eq!(g.cities[carcosa(&g)].owner, infernals(&g));
}

/// The Mercurians share their team's victory: a side that wins only the demonic way cannot call them.
#[test]
fn the_demonic_side_cannot_build_the_mercurian_gate() {
    use ffh_core::city::refusal::PyConstructRefusal;
    let mut g = game(&[SHEAIM, BANNOR], 2);
    let d = g.d;
    let gate = d.t::<BuildingType>("BUILDING_MERCURIAN_GATE");
    let refusal = |g: &Game, p: i32| g.py_construct_refusal(g.players[PlayerId(p as _)].cities[1], gate, false, false, false);
    assert_eq!(refusal(&g, 0), Some(PyConstructRefusal::DemonicSide));
    assert_eq!(refusal(&g, 1), None);
    // Hyborem's Contract puts its civilization on that side.
    let t = team(&g, 1);
    g.team_change_project_count(t, d.t::<ProjectType>("PROJECT_HYBOREMS_CONTRACT"), 1);
    assert_eq!(refusal(&g, 1), Some(PyConstructRefusal::DemonicSide));
}

/// The owner's ruling, 2027-01-01: a side that wins only the demonic way builds no lifeboat wonder.
#[test]
fn the_demonic_side_cannot_build_a_lifeboat_wonder() {
    use ffh_core::city::refusal::PyConstructRefusal;
    let mut g = game(&[SHEAIM, BANNOR], 2);
    let d = g.d;
    let wonders: Vec<BuildingType> = d.buildings.keys().filter(|&b| d.buildings[b].lifeboat).collect();
    assert_eq!(wonders.len(), 2, "the Tower of Mastery and the final Altar");
    let refusal = |g: &Game, p: i32, b: BuildingType| g.py_construct_refusal(g.players[PlayerId(p as _)].cities[1], b, false, false, false);
    for &b in &wonders {
        assert_eq!(refusal(&g, 0, b), Some(PyConstructRefusal::DemonicSide));
        assert_eq!(refusal(&g, 1, b), None);
    }
    // The lesser towers are no lifeboats.
    assert_eq!(refusal(&g, 0, d.t("BUILDING_TOWER_OF_NECROMANCY")), None);
    let t = team(&g, 1);
    g.team_change_project_count(t, d.t::<ProjectType>("PROJECT_HYBOREMS_CONTRACT"), 1);
    for &b in &wonders {
        assert_eq!(refusal(&g, 1, b), Some(PyConstructRefusal::DemonicSide));
    }
}

/// The culture lifeboat passes over the demonic side's cities.
#[test]
fn the_demonic_sides_cities_are_never_the_culture_lifeboat() {
    let mut g = game(&[SHEAIM, BANNOR], 2);
    let floor = g.d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL);
    let at = g.culture_threshold(floor);
    let (sheaim, bannor) = (g.players[PlayerId(0)].cities[0], g.players[PlayerId(1)].cities[0]);
    g.city_set_culture(sheaim, PlayerId(0), at * 3, true, true);
    assert_eq!(g.most_cultured_city(), None);
    g.city_set_culture(bannor, PlayerId(1), at, true, true);
    assert_eq!(g.most_cultured_city(), Some(bannor));
    begin(&mut g);
    assert!(g.city_is_lifeboat(bannor) && !g.city_is_lifeboat(sheaim));
}

/// A lifeboat's city comes to the demonic side by conquest alone.
#[test]
fn the_demonic_side_gets_a_lifeboat_only_by_conquest() {
    use ffh_core::armageddon::LIFEBOAT_BY_CONQUEST;
    use ffh_core::controller::CaptureVassalRefusal;
    let (bannor, sheaim, elves) = (PlayerId(0), PlayerId(1), PlayerId(2));
    let mut g = game(&[BANNOR, SHEAIM, ELVES], 3);
    let d = g.d;
    let c = g.players[bannor].cities[1];
    let plot = g.city_plot(c);
    for p in [sheaim, elves] {
        let (a, b) = (g.players[bannor].team, g.players[p].team);
        g.team_meet(a, b, false);
    }
    let item = ffh_core::structs::TradeData { item_type: TradeableItem::TRADE_CITIES, data: c.0 as i32, offering: false, hidden: false };
    let traded = |g: &Game, to: PlayerId| g.player_can_trade_item(bannor, to, &item, false);
    assert!(traded(&g, sheaim) && traded(&g, elves));
    // By culture: the city and its tile are all `to`'s, and it has revolted often enough.
    let revolt = |g: &Game, to: PlayerId| {
        let mut g = fork(g);
        g.plot_set_culture(plot, to, 1_000_000, true, true);
        g.plot_set_culture(plot, bannor, 0, true, true);
        g.map.plots[plot].culture_range_cities[to][CultureLevelType(0)] = 1;
        g.cities[c].num_revolts[to] = 100;
        for _ in 0..500 {
            let Some(now) = g.map.plots[plot].plot_city.filter(|&now| g.cities[now].owner == bannor) else { break };
            let left = g.cities[now].occupation_timer;
            g.city_change_occupation_timer(now, -left);
            g.plot_do_culture(plot);
        }
        g.cities[g.map.plots[plot].plot_city.unwrap()].owner
    };
    assert_eq!(revolt(&g, sheaim), sheaim);

    g.armageddon_building_built(c, d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY"));
    assert!(g.player_barred_from_lifeboat(sheaim, c) && !g.player_barred_from_lifeboat(elves, c));
    assert!(!traded(&g, sheaim) && traded(&g, elves));
    assert_eq!(revolt(&g, sheaim), bannor);
    assert_eq!(revolt(&g, elves), elves);
    // Most of its culture is the Sheaim's: it is not returned to them.
    g.cities[c].culture[sheaim] = 10_000_000;
    assert_ne!(g.city_liberation_player(c, false), Some(sheaim));
    // Nor given to a vassal of that side.
    let (master, vassal) = (team(&g, 0), team(&g, 1));
    g.team_assign_vassal(master, vassal, false);
    assert!(g.team_is_a_vassal(vassal));
    assert_eq!(g.player_transfer_city_to_vassal_refusal(bannor, sheaim, c), Some(LIFEBOAT_BY_CONQUEST));
    assert_eq!(g.player_transfer_city_to_vassal_refusal(bannor, sheaim, g.players[bannor].cities[2]), None);

    // (A city that never grew is razed when taken.)
    g.cities[c].highest_population = 5;
    // Conquest takes it; whoever takes it back can form no Sheaim vassal of it.
    g.player_acquire_city(sheaim, c, true, false, true);
    let c = g.map.plots[plot].plot_city.unwrap();
    assert_eq!(g.cities[c].owner, sheaim);
    assert!(g.city_is_lifeboat_site(c));
    g.cities[c].culture[bannor] = 0;
    g.cities[c].culture[sheaim] = 1_000_000;
    assert_eq!(g.player_capture_vassal_refusal(elves, c), Some(CaptureVassalRefusal::Lifeboat));
}

/// A civilization of the demonic side that conquered a lifeboat keeps it: it passes to no new or
/// other civilization of that side.
#[test]
fn a_conquered_lifeboat_passes_to_no_other_demonic_civilization() {
    use ffh_core::ffh::cards::new_civs_2::usurper_cities;
    use ffh_core::player::turn::FormVassalRefusal;
    let (sheaim, bannor) = (PlayerId(0), PlayerId(1));
    let mut g = game(&[SHEAIM, BANNOR], 9);
    let d = g.d;
    let cities = g.players[sheaim].cities.clone();
    // The leader drawn for a vassal of theirs is of their own civilization.
    assert!(g.player_forms_demonic_vassal(sheaim));
    let secede = usurper_cities(&g, sheaim);
    let c = secede[0];
    let mut three = vec![c];
    three.extend(cities.iter().copied().filter(|&o| o != c && !g.city_is_capital(o)).take(2));
    assert_eq!(g.player_form_vassal_refusal(sheaim, &three), None);

    g.armageddon_building_built(c, d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY"));
    assert!(g.city_is_lifeboat_site(c));
    assert_eq!(g.player_form_vassal_refusal(sheaim, &three), Some(FormVassalRefusal::Lifeboat));
    assert_eq!(g.player_form_vassal(sheaim, &three), None);
    let left = usurper_cities(&g, sheaim);
    assert!(!left.contains(&c) && left.len() == secede.len());

    // The Bannor's own lifeboat secedes from them as any city does.
    let b = usurper_cities(&g, bannor)[0];
    g.armageddon_building_built(b, d.t::<BuildingType>("BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL"));
    assert!(usurper_cities(&g, bannor).contains(&b));
}

#[test]
fn hyborems_contract_is_the_demonic_side_only_and_razes_its_own_cities() {
    let mut g = game(&[BANNOR, ELVES], 3);
    let d = g.d;
    let p = PlayerId(0);
    let c = g.players[p].cities[1];
    assert_eq!(g.player_raze_own_refusal(p, c), Some(RazeOwnRefusal::NotDemonic));
    let contract = d.t::<ProjectType>("PROJECT_HYBOREMS_CONTRACT");
    // Not without the Ashen Veil and the Infernals.
    assert!(!g.city_can_create(c, contract, false, false));
    let t = team(&g, 0);
    g.team_change_project_count(t, contract, 1);
    assert!(g.team_has_contract(t));
    let sides = g.player_sides(p);
    assert!(!sides.mortal && sides.demonic);
    assert_eq!(g.player_raze_own_refusal(p, c), None);
    let n = g.players[p].num_cities();
    assert!(g.player_raze_own(p, c));
    assert_eq!(g.players[p].num_cities(), n - 1);

    // It holds a lifeboat when the timer runs out, and does not win by it.
    begin(&mut g);
    let carcosa_city = carcosa(&g);
    g.player_acquire_city(p, carcosa_city, false, true, true);
    run_out(&mut g);
    assert!(g.mortal_winners().is_empty());
}

#[test]
fn hyborem_arrives_at_25_and_only_then() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let d = g.d;
    let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
    let infernals = |g: &Game| g.player_ids().filter(|&p| g.players[p].alive && g.player_get_civilization_type(p) == Some(infernal)).count();
    g.global_counter = g.global_counter_limit * 24 / 100;
    assert!(g.get_global_counter() < 25);
    g.armageddon_do_turn();
    assert_eq!(infernals(&g), 0);
    // The first to learn the Infernal Pact does not bring them.
    let first = team(&g, 0);
    g.team_set_has_tech(first, d.t::<TechType>("TECH_INFERNAL_PACT"), true, Some(PlayerId(0)), true, false);
    assert_eq!(infernals(&g), 0);
    g.global_counter = (g.global_counter_limit * 25 + 99) / 100;
    assert_eq!(g.get_global_counter(), 25);
    g.armageddon_do_turn();
    assert_eq!(infernals(&g), 1);
    let h = g.player_ids().find(|&p| g.player_get_civilization_type(p) == Some(infernal)).unwrap();
    let sides = g.player_sides(h);
    assert!(!sides.mortal && sides.demonic);
    assert!(!g.players[h].units.is_empty());
    assert!(g.team_is_has_tech(g.players[h].team, Some(d.t::<TechType>("TECH_GUILDS"))), "they know Guilds");
    assert!(g.team_is_has_tech(g.players[h].team, Some(d.t::<TechType>("TECH_SAILING"))), "they know Sailing");
    // Once.
    g.armageddon_do_turn();
    assert_eq!(infernals(&g), 1);
    assert!(!g.armageddon_began());
}

/// The Infernals arrive where a city can stand, so their Settlers can found one; with no
/// such plot left they still arrive.
/// The land farthest from every capital is often the ice at a pole, where no city can stand: they came there in most
/// games and founded none.
#[test]
fn the_infernals_never_arrive_on_sea_ice() {
    let site = |g: &mut Game| {
        g.armageddon.hyborem_done = true;
        g.armageddon_summon_hyborem();
        let h = infernals(g);
        let settler = g.d.t::<UnitType>("UNIT_SETTLER");
        let u = g.players[h].units.iter().copied().find(|&u| g.units[u].unit_type == settler).unwrap();
        (g.unit_plot(u), g.unit_can_found(u, g.unit_plot(u), false))
    };
    let (first, _) = site(&mut game(&[BANNOR, ELVES], 2));
    let mut g = game(&[BANNOR, ELVES], 2);
    g.map.plots[first].sea_ice = true;
    let (second, can_found) = site(&mut g);
    assert_ne!(first, second);
    assert!(can_found);
}

#[test]
fn the_infernals_arrive_where_they_can_found_a_city() {
    let d = ffh_data::global();
    // A permanent improvement: no city there, but the plot is open.
    let block = |g: &mut Game, keep: Option<PlotIdx>| {
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if !g.plot_is_water(q) && Some(q) != keep {
                g.map.plots[q].improvement_type = Some(d.t::<ImprovementType>("IMPROVEMENT_MONSTER_SKELETON"));
            }
        }
    };
    let g = game(&[BANNOR, ELVES], 2);

    let mut one = fork(&g);
    let site = one.map.plot_ids().find(|&q| world::free_site(&one, q, None)).expect("a free site");
    block(&mut one, Some(site));
    one.armageddon_summon_hyborem();
    let hyborem = infernals(&one);
    let settler = d.t::<UnitType>("UNIT_SETTLER");
    let settlers: Vec<UnitId> = one.players[hyborem].units.iter().copied().filter(|&u| one.units[u].unit_type == settler).collect();
    assert_eq!(settlers.len(), 2);
    for u in settlers {
        assert_eq!(one.unit_plot(u), site);
        assert!(one.unit_can_found(u, site, false), "{:?}", one.unit_found_refusal(u, site, false));
    }

    let mut none = fork(&g);
    block(&mut none, None);
    none.armageddon_summon_hyborem();
    assert!(!none.players[infernals(&none)].units.is_empty(), "they come all the same");
}

#[test]
fn averting_it_the_elohim_and_the_highest_score_win_at_the_turn_limit_the_highest_score_alone() {
    let mut g = game(&[BANNOR, ELVES, ELOHIM], 2);
    assert_eq!(g.max_turns(), g.armageddon_turn_limit(), "the doom clock's turns and the timer's");
    set_score(&mut g, 0, 500);
    set_score(&mut g, 1, 900);
    set_score(&mut g, 2, 100);
    assert_eq!(g.averted_winners(), vec![team(&g, 1), team(&g, 2)], "the highest score, and the Elohim whatever theirs");
    set_score(&mut g, 2, 1000);
    assert_eq!(g.averted_winners(), vec![team(&g, 1), team(&g, 2)], "the Elohim's own score takes nobody's place");
    assert_eq!(g.limit_winners(), vec![team(&g, 2)], "theirs is the highest");
    set_score(&mut g, 2, 100);
    assert_eq!(g.limit_winners(), vec![team(&g, 1)]);

    let mut no_elohim = game(&[BANNOR, ELVES, SHEAIM], 2);
    set_score(&mut no_elohim, 0, 500);
    set_score(&mut no_elohim, 1, 900);
    set_score(&mut no_elohim, 2, 100);
    assert_eq!(no_elohim.averted_winners(), vec![team(&no_elohim, 1)]);
    // A vassal never wins: the next score does.
    let (master, vassal) = (team(&no_elohim, 2), team(&no_elohim, 1));
    no_elohim.team_assign_vassal(master, vassal, false);
    assert_eq!(no_elohim.averted_winners(), vec![team(&no_elohim, 0)]);
    assert_eq!(no_elohim.limit_winners(), vec![team(&no_elohim, 0)]);
}

#[test]
fn after_100_only_conquest_is_left_of_the_other_victories() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let d = g.d;
    let conquest = d.t::<VictoryType>("VICTORY_CONQUEST");
    // No cultural victory, before 100 or after (docs/ARMAGEDDON_ENDING.md).
    assert!(d.ty::<VictoryType>("VICTORY_CULTURAL").is_none());
    assert!(d.victories.iter().all(|v| v.city_culture.is_none() && v.num_culture_cities == 0));
    begin(&mut g);
    // Every other civilization a vassal, the Infernals who hold Carcosa too: conquest, timer or not.
    assert!(!g.test_victory_team(conquest, team(&g, 0)).0);
    let (master, vassal) = (team(&g, 0), team(&g, 1));
    g.team_assign_vassal(master, vassal, false);
    assert!(!g.test_victory_team(conquest, team(&g, 0)).0, "the Infernals stand");
    let infernal_team = g.players[infernals(&g)].team;
    g.team_assign_vassal(master, infernal_team, false);
    assert!(g.test_victory_team(conquest, team(&g, 0)).0);
    g.test_victory();
    assert_eq!((g.victory, g.winners.clone()), (Some(conquest), vec![master]));
}

#[test]
fn the_ending_survives_a_save() {
    let mut g = game(&[BANNOR, SHEAIM], 2);
    let tower = g.d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY");
    let c = g.players[PlayerId(0)].cities[0];
    g.armageddon_building_built(c, tower);
    begin(&mut g);
    let loaded = Game::load(g.d, &g.save()).expect("reload");
    assert_eq!(loaded.armageddon, g.armageddon);
    assert_eq!(loaded.winners, g.winners);
}


#[test]
fn with_no_sea_to_rise_from_carcosa_takes_unowned_land() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let land_before = g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).count();
    let owned: Vec<bool> = g.map.plot_ids().map(|q| g.map.plots[q].owner.is_some()).collect();
    begin(&mut g);
    let c = carcosa(&g);
    let plot = g.city_plot(c);
    assert!(!owned[plot.idx()], "unowned land before it rose");
    assert!(g.armageddon.bridges.is_empty());
    assert_eq!(g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).count(), land_before);
    assert!(g.city_is_lifeboat(c));
}

/// Carcosa's garrison is an ordinary unit a living civilization can train, not the strongest
/// unit that ever walked the world (a Horseman loosed by an Armageddon card, a hero).
#[test]
fn carcosas_garrison_is_an_ordinary_trainable_unit() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let d = g.d;
    g.best_land_unit = Some(d.t::<UnitType>("UNIT_WRATH"));
    begin(&mut g);
    let unit = g.carcosa_garrison_unit().expect("a garrison unit");
    let info = &d.units[unit];
    assert_ne!(unit, d.t::<UnitType>("UNIT_WRATH"));
    assert!(info.production_cost > 0 && info.defense_rating() > 0, "{}", info.base.type_);
    assert!(!ffh_core::utils::is_limited_unit_class(d, info.unit_class_type.unwrap()), "{}", info.base.type_);
    assert!(g.civ_player_ids().any(|p| g.player_can_train(p, unit, false, false, false)), "{}", info.base.type_);

    // With every tech known, still nothing of a civilization that is not in the game (the Dawn Knights' knight).
    let mut all = game(&[BANNOR, ELVES], 2);
    for p in all.civ_player_ids().collect::<Vec<_>>() {
        let team = all.players[p].team;
        for t in d.techs.keys().filter(|&t| d.techs[t].research_cost > 0) {
            all.team_set_has_tech(team, t, true, Some(p), false, false);
        }
    }
    let best = all.carcosa_garrison_unit().expect("a garrison unit");
    assert!(all.civ_player_ids().any(|p| all.players[p].alive && all.player_offers_unit(p, best)), "{} belongs to nobody here", d.units[best].base.type_);

    let c = carcosa(&g);
    let garrison: Vec<UnitType> = g.map.plots[g.city_plot(c)].units.iter().map(|&u| g.units[u].unit_type).collect();
    assert!(garrison.iter().filter(|&&u| u == unit).count() >= ffh_core::armageddon::CARCOSA_GARRISON, "{garrison:?}");
}

#[test]
fn the_scorched_host_is_the_demonic_side_only_and_razes_its_own_cities() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let d = g.d;
    let at = g.city_plot(g.players[PlayerId(0)].cities[0]);
    ffh_core::ffh::cards::new_civs_2::fire_scorched_host(&mut g, at).expect("it descends");
    let civ = d.t::<CivilizationType>("CIVILIZATION_SCORCHED_HOST");
    let host = g.player_ids().find(|&p| g.players[p].alive && g.player_get_civilization_type(p) == Some(civ)).expect("Scorched Host alive");

    // Demonic-only victory: cannot win by holding a lifeboat, wins when no mortal holds one.
    let sides = g.player_sides(host);
    assert!(!sides.mortal && sides.demonic, "Scorched Host is demonic-only");
    assert!(g.demonic_winners().contains(&g.players[host].team));

    begin(&mut g);
    let mut raze_game = fork(&g);

    // Holding Carcosa when the timer runs out does not grant a mortal victory.
    let carcosa_city = carcosa(&g);
    g.player_acquire_city(host, carcosa_city, false, true, true);
    run_out(&mut g);
    assert!(g.mortal_winners().is_empty(), "Scorched Host cannot win the mortal victory");

    // It can raze its own cities, never Carcosa; and holding it at the end, it wins the demonic
    // victory (no mortal holds a lifeboat).
    let carcosa_city = carcosa(&raze_game);
    raze_game.player_acquire_city(host, carcosa_city, false, true, true);
    let carcosa_city = carcosa(&raze_game);
    assert_eq!(raze_game.player_raze_own_refusal(host, carcosa_city), Some(RazeOwnRefusal::Carcosa));
    let other = raze_game.players[host].cities.iter().copied().find(|&c| c != carcosa_city).expect("another city");
    assert_eq!(raze_game.player_raze_own_refusal(host, other), None);
    run_out(&mut raze_game);
    raze_game.test_victory();
    assert_eq!(raze_game.victory, victory(&raze_game, "VICTORY_DEMONIC"));
    assert!(raze_game.winners.contains(&raze_game.players[host].team));
}


// ---------------------------------------------------------------- the lifeboats within reach
// (docs/ARMAGEDDON_ENDING.md, "The lifeboats within reach")

#[test]
fn a_lesser_tower_needs_two_of_its_four_manas_and_divination_three() {
    use ffh_core::city::refusal::ConstructRefusal;
    let mut g = game(&[BANNOR, ELVES], 1);
    let d = g.d;
    let p = PlayerId(0);
    let c = g.players[p].cities[0];
    let team = g.players[p].team;
    for (name, tech, need) in [
        ("BUILDING_TOWER_OF_NECROMANCY", "TECH_NECROMANCY", 2),
        ("BUILDING_TOWER_OF_ALTERATION", "TECH_ALTERATION", 2),
        ("BUILDING_TOWER_OF_THE_ELEMENTS", "TECH_ELEMENTALISM", 2),
        ("BUILDING_TOWER_OF_DIVINATION", "TECH_DIVINATION", 3),
    ] {
        let tower = d.t::<BuildingType>(name);
        assert_eq!((d.buildings[tower].prereq_or_bonuses_needed, d.buildings[tower].production_cost), (need, 800), "{name}");
        g.team_set_has_tech(team, d.t::<TechType>(tech), true, Some(p), false, false);
        let spheres: Vec<BonusType> = d.buildings[tower].prereq_or_bonuses.iter().flatten().copied().collect();
        assert_eq!(spheres.len(), 4, "{name}");
        // Start from none of its spheres (a palace gives some).
        let palace: Vec<(BonusType, i32)> = spheres.iter().map(|&s| (s, g.city_num_bonuses(c, s))).filter(|&(_, n)| n > 0).collect();
        for &(s, n) in &palace {
            g.city_change_free_bonus(c, s, -n);
        }
        // Whichever they are, `need` of the four, and no fewer.
        for skip in 0..spheres.len() {
            let order: Vec<BonusType> = spheres.iter().cycle().skip(skip).take(need as usize).copied().collect();
            for (have, &s) in order.iter().enumerate() {
                assert_eq!(g.city_construct_refusal(c, tower, false, false, false), Some(ConstructRefusal::OrBonus { have: have as i32, need }), "{name}");
                g.city_change_free_bonus(c, s, 1);
            }
            assert_eq!(g.city_construct_refusal(c, tower, false, false, false), None, "{name}");
            for &s in &order {
                g.city_change_free_bonus(c, s, -1);
            }
        }
        // Two of one mana are one sphere.
        g.city_change_free_bonus(c, spheres[0], 2);
        assert_eq!(g.city_construct_refusal(c, tower, false, false, false), Some(ConstructRefusal::OrBonus { have: 1, need }), "{name}");
        g.city_change_free_bonus(c, spheres[0], -2);
        for &(s, n) in &palace {
            g.city_change_free_bonus(c, s, n);
        }
    }
    // The Tower of Mastery: Arcane Lore and 1,200 hammers at Normal, no mana of its own.
    let mastery = &d.buildings[d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY")];
    assert_eq!((mastery.prereq_and_tech, mastery.production_cost), (Some(d.t::<TechType>("TECH_ARCANE_LORE")), 1200));
    assert!(mastery.prereq_or_bonuses.iter().all(|b| b.is_none()));
}

#[test]
fn the_tower_of_mastery_needs_any_two_lesser_towers() {
    use ffh_core::city::refusal::{ConstructRefusal, PlayerConstructRefusal};
    let d = game(&[BANNOR, ELVES], 1).d;
    let mastery = d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY");
    let lesser: Vec<BuildingType> = ffh_core::armageddon::mastery_towers(d).iter().map(|&bc| d.building_classes[bc].default_building_index.unwrap()).collect();
    assert_eq!(lesser.len(), 4);
    // Every pair of the four.
    for i in 0..lesser.len() {
        for j in i + 1..lesser.len() {
            let mut g = game(&[BANNOR, ELVES], 1);
            let p = PlayerId(0);
            let c = g.players[p].cities[0];
            let team = g.players[p].team;
            g.team_set_has_tech(team, d.t::<TechType>("TECH_ARCANE_LORE"), true, Some(p), false, false);
            let refused = |g: &Game, have: i32| {
                assert_eq!(g.city_construct_refusal(c, mastery, false, false, false), Some(ConstructRefusal::Player(PlayerConstructRefusal::AnyBuildingClasses { have, need: 2 })));
            };
            refused(&g, 0);
            g.city_set_num_real_building(c, lesser[i], 1);
            refused(&g, 1);
            g.city_set_num_real_building(c, lesser[j], 1);
            assert_eq!(g.city_construct_refusal(c, mastery, false, false, false), None, "{i} and {j}");
            // Another player's towers do not count.
            let other = g.players[PlayerId(1)].cities[0];
            let other_team = g.players[PlayerId(1)].team;
            g.team_set_has_tech(other_team, d.t::<TechType>("TECH_ARCANE_LORE"), true, Some(PlayerId(1)), false, false);
            assert_eq!(g.city_construct_refusal(other, mastery, false, false, false), Some(ConstructRefusal::Player(PlayerConstructRefusal::AnyBuildingClasses { have: 0, need: 2 })));
        }
    }
}

#[test]
fn the_tower_of_the_elements_gives_a_guardian_of_each_element() {
    let mut g = game(&[BANNOR, ELVES], 1);
    let d = g.d;
    let p = PlayerId(0);
    let c = g.players[p].cities[0];
    let tower = d.t::<BuildingType>("BUILDING_TOWER_OF_THE_ELEMENTS");
    let (held, strong) = (d.t::<PromotionType>("PROMOTION_HELD"), d.t::<PromotionType>("PROMOTION_STRONG"));
    let guardians = |g: &Game| -> Vec<UnitId> {
        let elementals: Vec<UnitType> = ffh_core::ffh::events::TOWER_OF_THE_ELEMENTS_GUARDIANS.iter().map(|n| d.t::<UnitType>(n)).collect();
        g.players[p].units.iter().copied().filter(|&u| elementals.contains(&g.units[u].unit_type)).collect()
    };
    assert!(guardians(&g).is_empty());
    g.city_set_num_real_building(c, tower, 1);
    g.ev_building_built(c, tower);
    // One of each of the four, in the city, Held and Strong.
    let units = guardians(&g);
    let mut types: Vec<&str> = units.iter().map(|&u| d.units[g.units[u].unit_type].base.type_.as_str()).collect();
    types.sort_unstable();
    assert_eq!(types, ["UNIT_AIR_ELEMENTAL", "UNIT_EARTH_ELEMENTAL", "UNIT_FIRE_ELEMENTAL", "UNIT_WATER_ELEMENTAL"]);
    for &u in &units {
        assert_eq!((g.units[u].x, g.units[u].y), (g.cities[c].x, g.cities[c].y));
        assert!(g.units[u].has_promotion[held] && g.units[u].has_promotion[strong], "{:?}", d.units[g.units[u].unit_type].base.type_);
    }
}

#[test]
fn the_altar_has_two_prophet_stages_and_the_final() {
    let mut g = game(&[BANNOR, ELVES], 1);
    let d = g.d;
    let b = |n: &str| d.t::<BuildingType>(n);
    let class = |n: &str| d.t::<BuildingClassType>(n);
    let (first, second, last) = (b("BUILDING_ALTAR_OF_THE_LUONNOTAR"), b("BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED"), b("BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL"));
    for gone in ["ANOINTED", "BLESSED", "DIVINE", "EXALTED"] {
        assert!(d.ty::<BuildingType>(&format!("BUILDING_ALTAR_OF_THE_LUONNOTAR_{gone}")).is_none(), "{gone}");
    }
    // A Great Prophet makes the first two; the final one is built.
    let prophet = &d.units[d.t::<UnitType>("UNIT_PROPHET")];
    assert!(prophet.buildings[first] && prophet.buildings[second] && !prophet.buildings[last]);
    assert!(d.buildings[first].production_cost < 0 && d.buildings[second].production_cost < 0);
    assert!(d.buildings[second].building_class_needed_in_city[class("BUILDINGCLASS_ALTAR_OF_THE_LUONNOTAR")]);
    assert!(d.buildings[last].building_class_needed_in_city[class("BUILDINGCLASS_ALTAR_OF_THE_LUONNOTAR_CONSECRATED")]);
    assert_eq!((d.buildings[last].prereq_and_tech, d.buildings[last].production_cost), (Some(d.t::<TechType>("TECH_RIGHTEOUSNESS")), 1200));
    assert!(d.buildings[last].lifeboat);

    // Each stage replaces the one before, and the final one makes its city a lifeboat site.
    let p = PlayerId(0);
    let c = g.players[p].cities[0];
    g.city_set_num_real_building(c, first, 1);
    g.city_set_num_real_building(c, second, 1);
    g.ev_building_built(c, second);
    assert_eq!((g.city_num_building(c, first), g.city_num_building(c, second)), (0, 1));
    // An earlier stage is refused once a later one stands.
    assert!(g.city_construct_refusal(c, first, false, false, true).is_some());
    let team = g.players[p].team;
    g.team_set_has_tech(team, d.t::<TechType>("TECH_RIGHTEOUSNESS"), true, Some(p), false, false);
    assert_eq!(g.city_construct_refusal(c, last, false, false, false), None);
    let before = g.get_global_counter();
    g.city_set_num_real_building(c, last, 1);
    g.ev_building_built(c, last);
    assert_eq!((g.city_num_building(c, second), g.city_num_building(c, last)), (0, 1));
    assert_eq!(g.get_global_counter(), before);
    assert!(g.city_is_lifeboat_site(c));
}

#[test]
fn the_tower_of_mastery_gives_one_of_every_mana_sphere() {
    let mut g = game(&[BANNOR, ELVES], 1);
    let d = g.d;
    let p = PlayerId(0);
    let c = g.players[p].cities[0];
    let tower = d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY");
    assert!(d.buildings[tower].free_mana_spheres && d.buildings[tower].never_capture);
    let spheres: Vec<BonusType> = ffh_core::mana::mana_nodes(d).into_iter().map(|(b, _)| b).collect();
    // The 17 spheres with a node: every sphere a lesser tower asks for and Metamagic, not Ice.
    assert_eq!(spheres.len(), 17);
    assert!(!spheres.contains(&d.t::<BonusType>("BONUS_MANA_ICE")));
    let before: Vec<i32> = spheres.iter().map(|&s| g.city_num_bonuses(c, s)).collect();
    assert!(before.iter().any(|&n| n == 0), "the Bannor do not start with every sphere");
    g.city_set_num_real_building(c, tower, 1);
    let with: Vec<i32> = spheres.iter().map(|&s| g.city_num_bonuses(c, s)).collect();
    assert_eq!(with, before.iter().map(|n| n + 1).collect::<Vec<_>>());
    assert!(spheres.iter().all(|&s| g.player_has_bonus(p, s)));
    // Gone with the Tower (a captured Tower is destroyed).
    g.city_set_num_real_building(c, tower, 0);
    assert_eq!(spheres.iter().map(|&s| g.city_num_bonuses(c, s)).collect::<Vec<_>>(), before);
}

/// The Elegy and the Hallowing move the failing seal closest to breaking: neither is made with no
/// seal failing, nor once the counter has reached 100, and no Hallowing gives a seal more turns than
/// it starts with.
#[test]
fn the_seal_rituals_move_the_failing_seal_closest_to_breaking() {
    use ffh_core::city::refusal::{CreateRefusal, PyCreateRefusal};
    use ffh_core::deck::doom::DoomState;
    let mut g = game(&[SHEAIM, ELOHIM], 2);
    let d = g.d;
    let rituals = [(0, "PROJECT_ELEGY_OF_THE_SHEAIM"), (1, "PROJECT_HALLOWING_OF_THE_ELOHIM")];
    for (p, name) in rituals {
        let t = team(&g, p);
        let project = d.t::<ProjectType>(name);
        g.team_set_has_tech(t, d.projects[project].tech_prereq.expect("a tech"), true, Some(PlayerId(p)), false, false);
        let c = g.players[PlayerId(p)].cities[0];
        assert_eq!(g.city_create_refusal(c, project, false, false), Some(CreateRefusal::Py(PyCreateRefusal::NoFailingSeal)), "{name}");
        assert_eq!(g.city_create_refusal(c, project, false, true), None, "{name}: listed");
    }

    let (run, now) = (g.doom_event_turns(), g.game_turn());
    let slots: Vec<usize> = (0..g.doom.slots.len()).filter(|&i| g.doom.slots[i].ordinary()).take(2).collect();
    let (late, soon) = (slots[0], slots[1]);
    for (i, left) in [(late, run), (soon, run - 2)] {
        g.doom.slots[i].state = DoomState::Running;
        g.doom.slots[i].ends = Some(now + left - 1);
    }
    let complete = |g: &mut Game, (p, name): (u8, &str)| {
        let c = g.players[PlayerId(p)].cities[0];
        let project = d.t::<ProjectType>(name);
        assert_eq!(g.city_create_refusal(c, project, false, false), None, "{name}");
        let before = g.global_counter;
        g.city_push_order(c, OrderType::ORDER_CREATE, project.idx() as i32, -1, false, false, true, true);
        let last = g.cities[c].order_queue.len() as i32 - 1;
        g.city_pop_order(c, last, true, false);
        assert_eq!(g.global_counter, before, "{name}: the counter stays");
        (g.doom_turns_left(late).unwrap(), g.doom_turns_left(soon).unwrap())
    };
    let step = g.project_seal_turns(d.t(rituals[1].1));
    assert_eq!(step, run / 3);
    assert_eq!(g.project_seal_turns(d.t(rituals[0].1)), -step);
    assert_eq!(complete(&mut g, rituals[1]), (run, run), "no more than it starts with");
    g.doom.slots[soon].ends = Some(now + step + 1);
    assert_eq!(complete(&mut g, rituals[0]), (run, 2));
    assert_eq!(complete(&mut g, rituals[1]), (run, 2 + step));
    g.doom.slots[soon].ends = Some(now + 1);
    assert_eq!(complete(&mut g, rituals[0]), (run, 1), "at the end of this turn at the soonest");

    let mut without = fork(&g);
    without.setup.options[GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER] = true;
    let c = without.players[PlayerId(0)].cities[0];
    let option = PyCreateRefusal::GameOption(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER);
    assert_eq!(without.city_create_refusal(c, d.t(rituals[0].1), false, false), Some(CreateRefusal::Py(option)));

    g.armageddon.reached = true;
    for (p, name) in rituals {
        let c = g.players[PlayerId(p)].cities[0];
        assert_eq!(g.city_create_refusal(c, d.t(name), false, false), Some(CreateRefusal::Py(PyCreateRefusal::CounterAtLimit)), "{name}");
    }
}

/// The clock alone moves the counter: it reaches each threshold on its turn, and 100 at the clock's end.
#[test]
fn the_turns_until_a_threshold_are_the_clocks() {
    let mut g = game(&[BANNOR, ELVES], 1);
    let clock = g.doom_clock_turns();
    assert_eq!((g.global_counter, g.doom_turns_until(0), g.doom_turns_until(100)), (0, 0, clock));
    for (option, turns) in [(false, clock), (true, (clock + 1) / 2)] {
        g.setup.options[GameOptionType::GAMEOPTION_DOUBLE_GLOBAL_COUNTER] = option;
        assert_eq!(g.doom_turns_until(100), turns);
    }
    g.global_counter = g.global_counter_limit;
    assert_eq!(g.doom_turns_until(100), 0);
}

/// Without the Armageddon counter, Hyborem's Contract gives no victory: it is not made (the entity
/// audit, F1834).
#[test]
fn hyborems_contract_is_refused_without_the_counter() {
    use ffh_core::city::refusal::{CreateRefusal, PyCreateRefusal};
    let mut g = game(&[SHEAIM, ("CIVILIZATION_INFERNAL", "LEADER_HYBOREM"), BANNOR], 2);
    let d = g.d;
    let p = PlayerId(2);
    g.player_set_last_state_religion(p, Some(d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL")));
    let c = g.players[p].cities[0];
    // The Contract needs the Infernal Pact.
    let contract = d.t::<ProjectType>("PROJECT_HYBOREMS_CONTRACT");
    let pact = d.t::<TechType>("TECH_INFERNAL_PACT");
    assert_eq!(d.projects[contract].tech_prereq, Some(pact));
    assert!(!g.city_can_create(c, contract, false, false));
    let t = team(&g, 2);
    g.team_set_has_tech(t, pact, true, Some(p), false, false);
    let option = GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER;
    g.setup.options[option] = false;
    assert_eq!(g.city_create_refusal(c, contract, false, false), None);
    g.setup.options[option] = true;
    assert_eq!(g.city_create_refusal(c, contract, false, false), Some(CreateRefusal::Py(PyCreateRefusal::GameOption(option))));
}

// ---------------------------------------------------------------------- the Endless Winter

/// The Illians (player 0), the Elves and the Sheaim, two cities each; the Illians' capital
/// completes the Ascension.
fn winter_game() -> (Game, CityId, UnitId) {
    let mut g = game(&[("CIVILIZATION_ILLIANS", "LEADER_AURIC"), ELVES, SHEAIM], 2);
    let throne = g.player_get_capital_city(PlayerId(0)).unwrap();
    let ascension = g.d.t::<ProjectType>("PROJECT_ASCENSION");
    let before = g.get_global_counter();
    g.ev_project_built(throne, ascension);
    assert_eq!(g.get_global_counter(), before);
    let w = g.winter().expect("the winter began").clone();
    assert_eq!(w.plot, g.city_plot(throne));
    assert_eq!(g.units[w.auric].unit_type, g.d.t::<UnitType>("UNIT_AURIC_ASCENDED"));
    for p in 1..3 {
        assert!(g.map.plots[w.plot].revealed[team(&g, p)], "everyone sees where");
    }
    (g, throne, w.auric)
}

/// Any one of Religious Law, Mithril Working, and Sorcery lets the Illians create the Ascension.
#[test]
fn each_of_three_techs_allows_the_ascension() {
    use ffh_core::city::refusal::{CreateRefusal, PlayerCreateRefusal};
    let p = PlayerId(0);
    let mut g = game(&[("CIVILIZATION_ILLIANS", "LEADER_AURIC"), ELVES], 1);
    let c = g.player_get_capital_city(p).unwrap();
    let ascension = g.d.t::<ProjectType>("PROJECT_ASCENSION");
    let t = team(&g, 0);
    let routes = ["TECH_RELIGIOUS_LAW", "TECH_MITHRIL_WORKING", "TECH_SORCERY"].map(|name| g.d.t::<TechType>(name));
    assert_eq!(g.d.projects[ascension].techs().collect::<Vec<_>>(), routes);
    let set = |g: &mut Game, tech: TechType, has: bool| g.team_set_has_tech(t, tech, has, Some(p), false, false);
    for tech in routes {
        set(&mut g, tech, false);
    }
    assert_eq!(g.city_create_refusal(c, ascension, false, false), Some(CreateRefusal::Player(PlayerCreateRefusal::AnyTech(ascension))));
    for tech in routes {
        set(&mut g, tech, true);
        assert_eq!(g.city_create_refusal(c, ascension, false, false), None, "{}", g.d.type_name(tech));
        set(&mut g, tech, false);
    }
}

/// Runs the timer out; the winners and the victory.
fn outcome(g: &mut Game) -> (Vec<TeamId>, Option<VictoryType>) {
    run_out(g);
    g.test_victory();
    (g.winners.clone(), g.victory)
}

#[test]
fn the_endless_winter_wins_alone() {
    let (mut g, throne, _) = winter_game();
    begin(&mut g);
    // The Elves hold Carcosa, and lose all the same; so do the Infernals and the Sheaim.
    let c = carcosa(&g);
    g.player_acquire_city(PlayerId(1), c, false, true, true);
    assert_eq!(g.mortal_winners(), vec![team(&g, 1)]);
    assert!(!g.city_is_lifeboat(throne), "his city is no lifeboat");
    assert_eq!(outcome(&mut g), (vec![team(&g, 0)], victory(&g, "VICTORY_WINTER")));
}

#[test]
fn the_endless_winter_needs_the_city_at_the_end_and_can_win_it_back() {
    let (mut g, throne, auric) = winter_game();
    begin(&mut g);
    let plot = g.city_plot(throne);
    // Auric fights elsewhere: his city is taken with him alive (at size 1 it would be destroyed).
    g.city_set_population(throne, 5);
    let away = g.city_plot(g.players[PlayerId(0)].cities[1]);
    let (x, y) = g.map.xy(away);
    g.unit_set_xy(auric, x, y, false);
    g.player_acquire_city(PlayerId(1), throne, true, false, true);
    assert!(g.winter().is_some() && g.winter_holder().is_none());
    let mut lost = fork(&g);
    let ended = outcome(&mut lost);
    assert_eq!(ended.1, victory(&lost, "VICTORY_DEMONIC"));
    // Won back.
    let c = g.map.plots[plot].plot_city.unwrap();
    g.player_acquire_city(PlayerId(0), c, true, false, true);
    assert_eq!(outcome(&mut g), (vec![team(&g, 0)], victory(&g, "VICTORY_WINTER")));
}

#[test]
fn aurics_death_or_his_citys_destruction_ends_the_winter_for_good() {
    let (g, throne, auric) = winter_game();
    let mut dead = fork(&g);
    dead.unit_kill(auric, false, None);
    assert!(dead.winter().is_none() && dead.winter_holder().is_none());
    // An ordinary lifeboat still wins for his civilization.
    begin(&mut dead);
    let c = carcosa(&dead);
    dead.player_acquire_city(PlayerId(0), c, false, true, true);
    assert_eq!(outcome(&mut dead), (vec![team(&dead, 0)], victory(&dead, "VICTORY_MORTAL")));

    let mut razed = fork(&g);
    razed.player_disband(PlayerId(0), throne);
    assert!(razed.units.contains(auric) && razed.winter().is_none());
}

#[test]
fn a_vassals_winter_does_not_win() {
    let (mut g, _, _) = winter_game();
    begin(&mut g);
    let (master, vassal) = (team(&g, 1), team(&g, 0));
    g.team_assign_vassal(master, vassal, false);
    assert!(g.team_is_a_vassal(vassal) && g.winter().is_some());
    assert_eq!(g.winter_holder(), None);
    assert_eq!(outcome(&mut g).1, victory(&g, "VICTORY_DEMONIC"));
}

// ---------------------------------------------------------------------- the time to answer

/// Armageddon under way with `left` turns to go.
fn with_left(g: &mut Game, left: i32) {
    g.setup.game_turn = g.armageddon.began.unwrap() + g.armageddon.timer - left;
    g.elapsed_game_turns = g.setup.game_turn;
    assert_eq!(g.armageddon_turns_left(), Some(left));
}

/// A lifeboat wonder or the Ascension completed late puts the timer back up to 30% of its length,
/// once for each wonder of a player; one completed with more turns left, or by a civilization that
/// cannot win by it, changes nothing.
#[test]
fn a_late_lifeboat_puts_the_timer_back_up() {
    let mut g = game(&[("CIVILIZATION_ILLIANS", "LEADER_AURIC"), ELVES, ("CIVILIZATION_INFERNAL", "LEADER_HYBOREM")], 2);
    let d = g.d;
    let (tower, altar) = (d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY"), d.t::<BuildingType>("BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL"));
    let city = |g: &Game, p: u8| g.players[PlayerId(p)].cities[0];
    // Before 100: nothing to put back.
    let c = city(&g, 1);
    g.armageddon_building_built(c, altar);
    assert!(g.armageddon.respites.is_empty());
    begin(&mut g);
    let floor = g.armageddon_respite_turns();
    assert_eq!(floor, g.armageddon_timer_turns() * 30 / 100);

    with_left(&mut g, floor);
    g.armageddon_building_built(c, tower);
    assert_eq!(g.armageddon_turns_left(), Some(floor), "enough turns left");
    assert!(g.armageddon.respites.is_empty());

    with_left(&mut g, 1);
    let demons = city(&g, 2);
    g.armageddon_building_built(demons, tower);
    assert_eq!(g.armageddon_turns_left(), Some(1), "the Infernals cannot win by a lifeboat");
    g.armageddon_building_built(c, tower);
    assert_eq!(g.armageddon_turns_left(), Some(floor));
    g.test_victory();
    assert!(g.victory.is_none());
    assert_eq!(fork(&g).armageddon, g.armageddon);

    // Razed and rebuilt: not again. The other wonder: once. The Ascension: its winter has a clock of its own.
    with_left(&mut g, 2);
    g.armageddon_building_built(c, tower);
    assert_eq!(g.armageddon_turns_left(), Some(2));
    g.armageddon_building_built(c, altar);
    assert_eq!(g.armageddon_turns_left(), Some(floor));
    with_left(&mut g, 3);
    let throne = city(&g, 0);
    g.ev_project_built(throne, d.t::<ProjectType>("PROJECT_ASCENSION"));
    assert_eq!(g.armageddon_turns_left(), Some(3));
    assert_eq!(g.winter_turns_left(), Some(g.winter_turns()));
}

#[test]
fn from_75_everyone_sees_the_most_cultured_city() {
    let mut g = game(&[BANNOR, ELVES], 2);
    let level = g.d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL);
    let culture = g.culture_threshold(level);
    let c = g.players[PlayerId(1)].cities[0];
    g.city_set_culture(c, PlayerId(1), culture, true, true);
    let (plot, us) = (g.city_plot(c), team(&g, 0));
    g.map.plots[plot].revealed[us] = false;
    for (counter, seen) in [(70, false), (80, true)] {
        g.global_counter = g.global_counter_limit * counter / 100;
        assert_eq!(g.get_global_counter() >= ffh_core::armageddon::CULTURE_SHOWN_COUNTER, seen);
        g.armageddon_do_turn();
        assert_eq!(g.map.plots[plot].revealed[us], seen, "at {counter}");
    }
}

/// Player `p` follows the Octopus Overlords and knows their technologies, and `n` seals are corrupted.
fn overlords(g: &mut Game, p: u8, n: usize) -> ProjectType {
    let d = g.d;
    let p = PlayerId(p);
    g.players[p].last_state_religion = Some(d.t::<ReligionType>("RELIGION_OCTOPUS_OVERLORDS"));
    let t = g.players[p].team;
    for tech in ["TECH_MESSAGE_FROM_THE_DEEP", "TECH_MIND_STAPLING"] {
        g.team_set_has_tech(t, d.t::<TechType>(tech), true, Some(p), false, false);
    }
    for (i, s) in g.doom.slots.iter_mut().enumerate() {
        s.corrupted = i < n;
    }
    g.carcosa_ritual().expect("the ritual")
}

fn raising_refusal(g: &Game, p: u8) -> Option<PyCreateRefusal> {
    let c = g.player_get_capital_city(PlayerId(p)).unwrap();
    g.py_create_refusal(c, g.carcosa_ritual().unwrap(), false, false)
}

/// City `c` completes `project` through its queue.
fn complete(g: &mut Game, c: CityId, project: ProjectType) {
    g.cities[c].order_queue.clear();
    let order = ffh_core::structs::OrderData { order_type: OrderType::ORDER_CREATE, data1: project.i(), data2: -1, save: false, empire: false, muster: None };
    g.cities[c].order_queue.push(order);
    let t = g.cities[c].owner;
    let t = g.players[t].team;
    g.teams[t].project_making[project] += 1;
    g.city_pop_order(c, 0, true, false);
}

/// Carcosa raised by player 0 through its city's queue.
fn raised(civs: &[(&str, &str)], corrupted: usize) -> (Game, CityId) {
    let mut g = game(civs, 1);
    let ritual = overlords(&mut g, 0, corrupted);
    let c = g.player_get_capital_city(PlayerId(0)).unwrap();
    assert!(g.city_can_create(c, ritual, false, false), "{:?}", g.city_create_refusal(c, ritual, false, false));
    complete(&mut g, c, ritual);
    let carcosa = carcosa(&g);
    (g, carcosa)
}

#[test]
fn the_raising_of_carcosa_needs_the_overlords_and_two_corrupted_seals() {
    let d = ffh_data::global();
    let mut g = game(&[BANNOR, SHEAIM, ELVES], 1);
    let ritual = overlords(&mut g, 0, 1);
    assert_eq!(d.projects[ritual].production_cost, 1200);
    assert_eq!(raising_refusal(&g, 0), Some(PyCreateRefusal::CorruptedSeals { have: 1, need: 2 }));
    let c = g.player_get_capital_city(PlayerId(0)).unwrap();
    assert!(g.city_can_create(c, ritual, false, true), "listed while only seals are missing");
    // Whoever corrupted them.
    for s in g.doom.slots.iter_mut().take(2) {
        s.corrupted = true;
        s.by = Some(PlayerId(2));
    }
    assert_eq!(raising_refusal(&g, 0), None);
    let overlords_religion = d.t::<ReligionType>("RELIGION_OCTOPUS_OVERLORDS");
    assert_eq!(raising_refusal(&g, 2), Some(PyCreateRefusal::StateReligion(overlords_religion)));
    overlords(&mut g, 1, 2);
    assert!(matches!(raising_refusal(&g, 1), Some(PyCreateRefusal::Civilization(_))), "the Sheaim win only the demonic way");
    // The holder of Hyborem's Contract, and a vassal.
    let mut h = fork(&g);
    let (t, contract) = (team(&h, 0), h.contract_project().unwrap());
    h.teams[t].project_count[contract] = 1;
    assert_eq!(raising_refusal(&h, 0), Some(PyCreateRefusal::DemonicSide));
    let mut h = fork(&g);
    let (t, master) = (team(&h, 0), team(&h, 2));
    h.team_set_vassal(t, master, true, false);
    assert_eq!(raising_refusal(&h, 0), Some(PyCreateRefusal::Vassal));
    // Once Carcosa has risen.
    begin(&mut g);
    assert_eq!(raising_refusal(&g, 0), Some(PyCreateRefusal::CarcosaRisen));
}

#[test]
fn the_raising_gives_carcosa_to_its_owner_with_stygian_guards() {
    for (corrupted, guards) in [(2, 4), (3, 6), (5, 10)] {
        let (mut g, c) = raised(&[BANNOR, ELVES], corrupted);
        let p = PlayerId(0);
        assert_eq!(g.cities[c].owner, p);
        let guard = g.d.t::<UnitType>("UNIT_STYGIAN_GUARD");
        let plot = g.city_plot(c);
        assert_eq!(g.map.plots[plot].units.iter().filter(|&&u| g.units[u].unit_type == guard).count(), guards);
        assert!(g.armageddon.carcosa_raised && g.carcosa_risen() && g.infernal_player().is_none());
        assert!(g.city_raze_protected(c) && !g.city_is_lifeboat(c) && g.city_is_lifeboat_site(c));
        assert!(g.team_ids().filter(|&t| g.team_is_alive(t)).all(|t| g.map.plots[plot].revealed[t]));
        // It costs nothing, and the other cities no more than without it.
        let capital = g.player_get_capital_city(p).unwrap();
        assert!(g.cities[c].maintenance == 0 && g.cities[capital].maintenance > 0);
        let n = g.players[p].num_cities() - 1;
        assert_eq!(g.city_calculate_num_cities_maintenance_times100(capital), g.player_num_cities_maintenance_times100(p, g.cities[capital].population, n));
        // Armageddon: a lifeboat, and its holder wins.
        begin(&mut g);
        assert!(g.city_is_lifeboat(c));
        run_out(&mut g);
        g.test_victory();
        assert!(g.victory == victory(&g, "VICTORY_MORTAL") && g.mortal_winners().contains(&team(&g, 0)));
    }
}

#[test]
fn the_raising_leaves_the_armageddon_counter_alone() {
    let mut g = game(&[BANNOR, ELVES], 1);
    let ritual = overlords(&mut g, 0, 2);
    let c = g.player_get_capital_city(PlayerId(0)).unwrap();
    let before = g.global_counter;
    complete(&mut g, c, ritual);
    assert_eq!(g.global_counter, before);
}

#[test]
fn at_100_carcosa_does_not_rise_twice_and_the_legion_comes_to_the_infernals() {
    // The Infernals live, never came, or came and were destroyed.
    for (came, alive) in [(true, true), (false, false), (true, false)] {
        let (mut g, c) = raised(&[BANNOR, ELVES], 2);
        let mut first_ones = None;
        if came {
            g.armageddon_summon_hyborem();
            let p = infernals(&g);
            first_ones = Some(p);
            if alive {
                cities(&mut g, p, 1);
            } else {
                for u in g.players[p].units.clone() {
                    if g.units.contains(u) {
                        g.unit_kill(u, false, None);
                    }
                }
                g.player_set_alive(p, false);
            }
        }
        begin(&mut g);
        assert_eq!(g.armageddon.lifeboats.iter().filter(|l| l.kind == LifeboatKind::Carcosa).count(), 1);
        assert_eq!(g.cities[c].owner, PlayerId(0));
        let p = infernals(&g);
        assert_eq!(first_ones == Some(p), alive);
        let hyborem = g.d.t::<UnitType>("UNIT_HYBOREM");
        assert_eq!(g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == hyborem).count(), usize::from(alive || !came), "one Hyborem a game");
        // (One in each squad.)
        let beast = g.d.t::<UnitType>("UNIT_PIT_BEAST");
        let squads = |g: &Game| g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == beast).copied().collect::<Vec<_>>();
        let first = squads(&g);
        assert_eq!(first.len(), 3);
        assert!(g.player_army_is_free(p) && !g.player_army_is_free(PlayerId(0)));
        if !alive {
            assert!(g.players[p].cities.is_empty(), "the first squads beside their host");
            cities(&mut g, p, 1);
        }
        let home = g.city_plot(g.players[p].cities[0]);
        assert!(!alive || first.iter().all(|&u| g.unit_plot(u) == home));
        // And another squad there as the timer runs.
        g.setup.game_turn = g.armageddon.began.unwrap() + g.legion_turns();
        g.armageddon_do_turn();
        let all = squads(&g);
        assert_eq!(all.len(), 4);
        assert!(all.iter().filter(|u| !first.contains(u)).all(|&u| g.unit_plot(u) == home));
    }
}
