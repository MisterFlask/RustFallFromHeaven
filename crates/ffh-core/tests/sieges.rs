//! Sieges (docs/SIEGES.md): investment, the garrison's Hunger and Starvation (no healing, the HP
//! loss and its floor, the battle penalty, relief, the open harbour, save) and armies held in an
//! invested city, on situations built by hand on a flat map.

use ffh_core::city::siege::SiegeState;
use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::engagement::{PreviewInput, WarTest};
use ffh_core::ffh::spell_unmet::SpellUnmet;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_core::unit::SpellRefusal;
use ffh_data::*;

/// A duel game (no barbarians) whose map is one flat block of grassland (x 1..=38, y 2..=9) in an
/// ocean, revealed to both teams, the teams met, the starting units gone, player 0's turn active;
/// player 0 has a city on (5, 5) that owns only its own plot, and no plot has a route.
struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
    city: CityId,
}

fn world() -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    g.log.enabled = true;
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
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_meet(t0, t1, false);
    g.players[p0].turn_active = true;
    let city = g.player_init_city(p0, 5, 5, true, true);
    let mut w = World { g, p0, p1, city };
    w.clear();
    w
}

impl World {
    fn at(&self, x: i32, y: i32) -> PlotIdx {
        self.g.map.plot_xy(x, y).expect("on the map")
    }

    /// Every plot without a city is nobody's and has no route.
    fn clear(&mut self) {
        for q in self.g.map.plot_ids() {
            if self.g.map.plots[q].plot_city.is_none() {
                self.g.plot_set_owner(q, None, false, false);
                self.g.plot_set_route_type(q, None, false);
            }
        }
    }

    fn unit(&mut self, owner: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
        let ty = self.g.d.t::<UnitType>(name);
        self.g.player_init_unit(owner, ty, x, y, None, None)
    }

    /// An army of `n` of `p`'s warriors on (x, y).
    fn army(&mut self, p: PlayerId, x: i32, y: i32, n: usize) -> ArmyId {
        let units: Vec<UnitId> = (0..n).map(|_| self.unit(p, "UNIT_WARRIOR", x, y)).collect();
        self.g.army_form(p, &units).expect("an army")
    }

    fn war(&mut self) {
        let (t0, t1) = (self.g.players[self.p0].team, self.g.players[self.p1].team);
        self.g.team_declare_war(t0, t1, false, None);
    }

    /// The start of player 0's turn as far as sieges go: the counter, then Starvation's HP loss.
    fn turn_start(&mut self) {
        self.g.player_update_city_sieges(self.p0);
        self.g.player_siege_starve_units(self.p0);
    }
}

#[test]
fn investment_requires_three_and_half_the_physical_garrison_without_animals() {
    let mut w = world();
    w.war();
    let a = w.army(w.p0, 5, 5, 7);
    assert_eq!(w.g.city_investment_garrison(w.city).len(), 7, "stationed armies count as defenders");
    let enemies: Vec<_> = (0..3).map(|_| w.unit(w.p1, "UNIT_WARRIOR", 6, 5)).collect();
    for _ in 0..3 { w.unit(w.p1, "UNIT_WOLF", 5, 4); }
    assert!(w.g.city_is_besieged(w.city), "the original one-enemy repair/healing test remains");
    assert_eq!(w.g.city_investment_besiegers(w.city).len(), 3);
    assert_eq!(w.g.city_investment_required(w.city), 4, "half of seven rounds up");
    assert!(!w.g.city_is_invested(w.city));
    let fourth = w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    assert!(w.g.city_is_invested(w.city));
    assert!(!w.g.city_invested_after_move(w.city, &[fourth], w.at(8, 5)));
    assert!(w.g.city_invested_after_move(w.city, &[enemies[0]], w.at(6, 6)));
    assert_eq!(w.g.army_units(a).len(), 7);
}

#[test]
fn siege_hunger_blocks_every_heal_then_starves_and_never_kills() {
    let mut w = world();
    w.war();
    let a = w.army(w.p0, 5, 5, 2);
    let warrior = w.g.army_units(a)[0];
    let worker = w.unit(w.p0, "UNIT_SETTLER", 5, 5);
    let hero = w.unit(w.p0, "UNIT_ADEPT", 5, 5);
    for _ in 0..3 { w.unit(w.p1, "UNIT_WARRIOR", 6, 5); }
    w.g.unit_set_damage(warrior, 20, None);
    for turn in 1..=2 {
        w.turn_start();
        assert_eq!(w.g.cities[w.city].siege_turns, turn);
        assert!(w.g.unit_is_siege_hungry(worker), "civilian units are hungry too");
        assert_eq!(w.g.unit_heal_rate(warrior, w.at(5, 5)), 0);
        w.g.unit_set_damage(warrior, 0, None);
        w.g.unit_change_damage(warrior, -10, None);
        assert_eq!(w.g.units[warrior].damage, 20, "spells and other direct heals cannot bypass Hunger");
        assert_eq!(w.g.units[worker].damage, 0, "Hunger itself does no damage");
    }
    w.turn_start();
    assert_eq!(w.g.city_siege_state(w.city), SiegeState::Starvation);
    assert_eq!(w.g.units[warrior].damage, 30, "one HP loss a turn");
    for u in [worker, hero] {
        assert!(w.g.unit_is_starving(u));
        assert_eq!(w.g.units[u].damage, w.g.unit_max_hit_points(u) / 10);
    }
    for _ in 0..20 { w.turn_start(); }
    let max = w.g.unit_max_hit_points(warrior);
    assert_eq!(w.g.units[warrior].damage, max - (max * 25 + 99) / 100);
    w.g.unit_set_damage(warrior, max - 1, None);
    w.turn_start();
    assert_eq!(w.g.units[warrior].damage, max - 1, "a unit already below the floor stays there");
}

#[test]
fn siege_counter_pauses_then_resets_after_two_consecutive_relieved_turns_and_is_saved() {
    let mut w = world();
    w.war();
    w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    let enemies: Vec<_> = (0..3).map(|_| w.unit(w.p1, "UNIT_WARRIOR", 6, 5)).collect();
    for _ in 0..3 { w.turn_start(); }
    w.g.unit_kill(enemies[0], false, None);
    w.turn_start();
    assert_eq!((w.g.cities[w.city].siege_turns, w.g.cities[w.city].siege_relief_turns), (3, 1));
    let saved = w.g.save();
    w.g = Game::load(w.g.d, &saved).unwrap();
    assert_eq!(w.g.save(), saved);
    w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    w.turn_start();
    assert_eq!((w.g.cities[w.city].siege_turns, w.g.cities[w.city].siege_relief_turns), (4, 0), "renewed investment cancels the relief streak");
    w.g.unit_kill(enemies[1], false, None);
    w.turn_start();
    w.turn_start();
    assert_eq!((w.g.cities[w.city].siege_turns, w.g.cities[w.city].siege_relief_turns), (0, 0));
}

#[test]
fn an_open_harbour_prevents_siege_hunger() {
    let mut w = world();
    let coast = w.g.d.t("TERRAIN_COAST");
    for y in 2..=4 {
        let water = w.at(5, y);
        w.g.plot_set_plot_type(water, PlotType::PLOT_OCEAN, false);
        w.g.plot_set_terrain_type(water, coast, false);
    }
    w.g.map_recalculate_areas();
    w.g.map_generate_seas();
    w.war();
    for _ in 0..3 { w.unit(w.p1, "UNIT_WARRIOR", 6, 5); }
    assert!(w.g.city_is_invested(w.city));
    assert_eq!(w.g.city_harbour(w.city), ffh_core::seas::Harbour::Open);
    for _ in 0..4 { w.turn_start(); }
    assert_eq!(w.g.cities[w.city].siege_turns, 0);
    let ship = w.unit(w.p1, "UNIT_FRIGATE", 5, 4);
    assert!(w.g.unit_plunder(ship));
    assert!(matches!(w.g.city_harbour(w.city), ffh_core::seas::Harbour::Blockaded(_)));
    w.turn_start();
    assert_eq!(w.g.cities[w.city].siege_turns, 1, "blockade removes the harbour's relief");
}

#[test]
fn a_starving_garrison_carries_its_battle_penalty_in_a_sally() {
    let mut w = world();
    let wall = w.g.d.t("BUILDING_PALISADE");
    w.g.city_set_num_real_building(w.city, wall, 1);
    let defenders: Vec<_> = (0..2).map(|_| w.unit(w.p0, "UNIT_WARRIOR", 5, 5)).collect();
    w.war();
    for _ in 0..3 { w.unit(w.p1, "UNIT_WARRIOR", 6, 5); }
    for _ in 0..3 { w.turn_start(); }
    let inp = PreviewInput { player: w.p0, from: w.at(5, 5), to: w.at(6, 5), squad: None, war: WarTest::AtWar };
    let preview = w.g.engage_preview(&inp).expect("sally forecast");
    assert!(!preview.starving.is_empty());
    assert!(preview.starving.iter().all(|&(u, pct)| defenders.contains(&u) && pct == -25));
    let inp = PreviewInput { player: w.p1, from: w.at(6, 5), to: w.at(5, 5), squad: None, war: WarTest::AtWar };
    let preview = w.g.engage_preview(&inp).expect("assault forecast");
    assert!(preview.starving.iter().all(|&(u, pct)| defenders.contains(&u) && pct == -25), "only physical garrison units receive the penalty");
}

#[test]
fn concealed_soldiers_do_not_invest_and_an_open_harbour_relief_still_takes_two_turns() {
    let mut w = world();
    w.war();
    let enemies: Vec<_> = (0..3).map(|_| w.unit(w.p1, "UNIT_WARRIOR", 6, 5)).collect();
    let team = w.g.players[w.p0].team;
    w.g.units[enemies[2]].invisible_type = Some(w.g.d.t("INVISIBLE_LAND"));
    assert!(w.g.unit_is_invisible(enemies[2], team, false));
    assert!(!w.g.city_is_invested(w.city));
    w.turn_start();
    assert_eq!(w.g.cities[w.city].siege_turns, 0);
    w.g.units[enemies[2]].invisible_type = None;
    for _ in 0..3 { w.turn_start(); }
    assert_eq!(w.g.cities[w.city].siege_turns, 3);
    let coast = w.g.d.t("TERRAIN_COAST");
    for y in 2..=4 {
        let q = w.at(5, y);
        w.g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
        w.g.plot_set_terrain_type(q, coast, false);
    }
    w.g.map_recalculate_areas();
    w.g.map_generate_seas();
    assert_eq!(w.g.city_harbour(w.city), ffh_core::seas::Harbour::Open);
    assert!(w.g.city_is_invested(w.city));
    w.turn_start();
    assert_eq!((w.g.cities[w.city].siege_turns, w.g.cities[w.city].siege_relief_turns), (3, 1));
    w.turn_start();
    assert_eq!(w.g.cities[w.city].siege_turns, 0);
}

#[test]
fn bombard_and_starvation_floors_stack_without_healing_the_garrison() {
    let mut w = world();
    w.war();
    let defender = w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    let bomber = w.unit(w.p1, "UNIT_CATAPULT", 6, 5);
    for _ in 0..2 { w.unit(w.p1, "UNIT_WARRIOR", 6, 5); }
    w.g.city_bombard_damage(w.city, bomber, 100);
    assert_eq!(w.g.units[defender].damage, 50);
    for _ in 0..3 { w.turn_start(); }
    assert_eq!(w.g.units[defender].damage, 60);
    w.g.city_bombard_damage(w.city, bomber, 100);
    assert_eq!(w.g.units[defender].damage, 60);
    for _ in 0..3 { w.turn_start(); }
    assert_eq!(w.g.units[defender].damage, 75);
}

#[test]
fn an_army_held_in_an_invested_city_leaves_only_to_attack() {
    let mut w = world();
    w.war();
    let a = w.army(w.p0, 5, 5, 2);
    let grp = w.g.units[w.g.army_units(a)[0]].group.expect("a group");
    for _ in 0..3 { w.unit(w.p1, "UNIT_WARRIOR", 6, 5); }
    assert!(w.g.city_is_invested(w.city));
    assert_eq!(w.g.group_siege_hold(grp), Some(w.city));
    let city = w.at(5, 5);
    assert!(w.g.group_find_path(grp, city, w.at(4, 5), 0).is_none(), "no step out of the city");
    assert!(w.g.group_find_path(grp, city, w.at(3, 5), 0).is_none());
    assert!(w.g.group_find_path(grp, city, w.at(6, 5), 0).is_some(), "an attack on the besiegers: a sally");
    // A unit in no army (a garrison) is not held.
    let lone = w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    assert_eq!(w.g.unit_siege_hold(lone), None);
    // A move order out of the city: it stays.
    w.g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, 4, 5, 0, false, true, None, None, None);
    assert_eq!(w.g.army_plot(a), Some(city), "held: no move out");
    // A move order onto the besiegers: a battle (a sally).
    w.g.players[w.p1].human = true;
    let before = w.g.battle_report_next;
    w.g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, 6, 5, MOVE_DIRECT_ATTACK, false, true, None, None, None);
    assert!(w.g.battle_reports.iter().any(|r| r.id >= before), "the sally is fought");
}

#[test]
fn the_hold_ends_when_the_siege_lifts() {
    let mut w = world();
    w.war();
    let a = w.army(w.p0, 5, 5, 2);
    let grp = w.g.units[w.g.army_units(a)[0]].group.expect("a group");
    let besiegers: Vec<UnitId> = (0..3).map(|_| w.unit(w.p1, "UNIT_WARRIOR", 6, 5)).collect();
    assert_eq!(w.g.group_siege_hold(grp), Some(w.city));
    w.g.unit_kill(besiegers[0], false, None);
    assert!(!w.g.city_is_invested(w.city), "two besiegers do not invest");
    assert_eq!(w.g.group_siege_hold(grp), None);
    assert!(w.g.group_find_path(grp, w.at(5, 5), w.at(4, 5), 0).is_some());
}

#[test]
fn an_immortal_killed_in_an_invested_city_is_reborn_with_its_health() {
    let mut w = world();
    let second = w.g.player_init_city(w.p0, 15, 5, true, true);
    let u = w.unit(w.p0, "UNIT_WARRIOR", 15, 5);
    let hurt = w.unit(w.p0, "UNIT_WARRIOR", 15, 5);
    w.g.unit_set_damage(hurt, 20, None);
    w.g.cities[second].siege_turns = 2;
    let immortal = w.g.d.t::<PromotionType>("PROMOTION_IMMORTAL");
    w.g.unit_set_has_promotion(u, immortal, true);
    let max = w.g.d.defines.max_hit_points;
    w.g.unit_set_damage(u, max, Some(w.p1));
    w.g.unit_do_delayed_death(u);
    assert!(w.g.units.contains(u), "reborn");
    assert_eq!((w.g.units[u].x, w.g.units[u].y), (5, 5), "in the capital");
    assert_eq!(w.g.units[u].damage, 75);
    // The living still do not heal there.
    w.g.unit_set_damage(hurt, 0, None);
    assert_eq!(w.g.units[hurt].damage, 20);
}

/// A spell that only heals is refused in an invested city, where nothing heals; one that also cures
/// is cast there for the cure.
#[test]
fn healing_spells_are_refused_in_an_invested_city() {
    let mut w = world();
    let (p0, city) = (w.p0, w.city);
    let d = w.g.d;
    let promotion = |name: &str| d.t::<PromotionType>(name);
    let spell = |name: &str| d.t::<SpellType>(name);
    let mut hurt = |promotions: &[&str]| {
        let u = w.unit(p0, "UNIT_WARRIOR", 5, 5);
        for name in promotions {
            w.g.unit_set_has_promotion(u, promotion(name), true);
        }
        w.g.units[u].damage = 40;
        u
    };
    let vampire = hurt(&["PROMOTION_VAMPIRE"]);
    let medic = hurt(&["PROMOTION_MEDIC3"]);
    let holder = hurt(&["PROMOTION_HEALING_SALVE"]);
    let smith = hurt(&["PROMOTION_ENCHANTMENT1", "PROMOTION_DWARF"]);
    hurt(&["PROMOTION_GOLEM"]);
    let pet = w.unit(p0, "UNIT_BLOODPET", 5, 5);
    w.g.city_set_num_real_building(city, d.t::<BuildingType>("BUILDING_SHRINE_OF_SIRONA"), 1);
    w.g.players[p0].feat_accomplished[FeatType::FEAT_HEAL_UNIT_PER_TURN] = true;
    let casts = [
        (vampire, spell("SPELL_FEED")),
        (medic, spell("SPELL_HEAL")),
        (holder, spell("SPELL_HEALING_SALVE")),
        (smith, spell("SPELL_REPAIR")),
        (medic, spell("SPELL_SIRONAS_TOUCH")),
    ];
    for (u, s) in casts {
        assert_eq!(w.g.unit_cast_refusal(u, s, false), None, "{}", d.spells[s].base.type_);
    }
    w.g.cities[city].siege_turns = 1;
    for (u, s) in casts {
        assert_eq!(w.g.unit_cast_refusal(u, s, false), Some(SpellRefusal::Requirement(SpellUnmet::NoHealingHere)), "{}", d.spells[s].base.type_);
    }
    assert!(w.g.units.contains(pet));
    // Poison is cured all the same.
    w.g.unit_set_has_promotion(holder, promotion("PROMOTION_POISONED"), true);
    assert!(w.g.unit_can_cast(holder, spell("SPELL_HEALING_SALVE"), false));
    assert!(w.g.unit_can_cast(medic, spell("SPELL_HEAL"), false));
    w.g.unit_cast(medic, spell("SPELL_HEAL"));
    assert!(!w.g.units[holder].has_promotion[promotion("PROMOTION_POISONED")]);
    assert_eq!(w.g.units[holder].damage, 40, "cured, not healed");
}
