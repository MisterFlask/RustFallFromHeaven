//! City guards (docs/SIEGES.md): every city's squad of guard units, on situations built by hand
//! on a flat map: founding, the type its buildings set, the type change, the muster (siege, open
//! harbour, occupation), a change of owner and razing, what a guard cannot do or be, upkeep, the
//! no-defender anger, Starvation and healing, the barbarians' density counts, the guard squad and
//! a save.

use ffh_core::army::{SquadBody, SquadDest};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_core::unit::order_refusal::{LoadRefusal, ScrapRefusal, UpgradeRefusal};
use ffh_data::*;

/// A duel game (no barbarians) whose map is one flat block of grassland (x 1..=38, y 2..=9) in an
/// ocean, revealed to both teams, the teams met, the starting units gone, player 0's turn active;
/// player 0 has a city on (5, 5).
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
    World { g, p0, p1, city }
}

impl World {
    fn unit(&mut self, owner: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
        let ty = self.g.d.t::<UnitType>(name);
        self.g.player_init_unit(owner, ty, x, y, None, None)
    }

    fn war(&mut self) {
        let (t0, t1) = (self.g.players[self.p0].team, self.g.players[self.p1].team);
        self.g.team_declare_war(t0, t1, false, None);
    }

    /// Gives city `c` building `name` (its Standard tier).
    fn build(&mut self, c: CityId, name: &str) -> BuildingType {
        let b = self.g.d.t::<BuildingType>(name);
        if let Some(class) = self.g.d.buildings[b].building_class_type {
            self.g.cities[c].building_tiers[class] = BuildingTierType::STANDARD;
        }
        self.g.city_set_num_real_building(c, b, 1);
        b
    }

    fn guards(&self) -> Vec<UnitId> {
        self.g.city_guard_units(self.city)
    }

    fn types(&self) -> Vec<&'static str> {
        let d = self.g.d;
        self.guards().iter().map(|&u| d.units[self.g.units[u].unit_type].base.type_.as_str()).collect()
    }

    fn full(&self) -> usize {
        self.g.city_guard_cap(self.city) as usize
    }
}

#[test]
fn a_founded_city_has_its_guard_squad_in_one_sleeping_group() {
    let mut w = world();
    // Capital (first city founded): has a Palace, so Palace Guards (size 3 at base squad size).
    let guards = w.guards();
    assert_eq!(guards.len(), 3);
    assert_eq!(w.types(), vec!["UNIT_PALACE_GUARD"; 3]);
    let group = w.g.units[guards[0]].group.expect("a group");
    for &u in &guards {
        let unit = &w.g.units[u];
        assert_eq!(unit.damage, 0);
        assert_eq!(unit.group, Some(group), "one group");
        assert_eq!(unit.ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE));
        assert_eq!(unit.experience, 0);
        assert_eq!(w.g.unit_guard_city(u), Some(w.city));
    }
    assert_eq!(w.g.groups[group].units.len(), 3, "guards only");
    assert_eq!(w.g.groups[group].activity_type, ActivityType::ACTIVITY_SLEEP);
    assert_eq!(w.g.cities[w.city].guard_muster, 0);
    assert_eq!(w.g.player_num_city_guards(w.p0), 3);
    // A second (non-capital) city has no Palace, so Town Guards.
    let c2 = w.g.player_init_city(w.p0, 12, 5, true, true);
    let g2 = w.g.city_guard_units(c2);
    assert_eq!(g2.len(), 3);
    let town = w.g.d.t::<UnitType>("UNIT_TOWN_GUARD");
    assert!(g2.iter().all(|&u| w.g.units[u].unit_type == town));
    assert_eq!(w.g.player_num_city_guards(w.p0), 6);
}

#[test]
fn each_wall_building_sets_the_guard_type() {
    let mut w = world();
    // Use a non-capital city for the full Town -> Palisade -> Walls progression.
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    let types_of = |w: &World, city: CityId| -> Vec<&'static str> {
        let d = w.g.d;
        w.g.city_guard_units(city).iter().map(|&u| d.units[w.g.units[u].unit_type].base.type_.as_str()).collect()
    };
    assert_eq!(types_of(&w, c), vec!["UNIT_TOWN_GUARD"; 3]);
    w.build(c, "BUILDING_PALISADE");
    assert_eq!(types_of(&w, c), vec!["UNIT_PALISADE_GUARD"; 3]);
    let walls = w.build(c, "BUILDING_WALLS");
    assert_eq!(types_of(&w, c), vec!["UNIT_WALL_GUARD"; 3], "the highest rank wins");
    w.g.city_set_num_real_building(c, walls, 0);
    assert_eq!(types_of(&w, c), vec!["UNIT_PALISADE_GUARD"; 3], "a wall lost: back to the Palisade's");
    // Capital: Palace Guard (rank 3) beats Palisade Guard (rank 2), yields to Wall Guard (rank 4).
    let cap = w.city;
    assert_eq!(types_of(&w, cap), vec!["UNIT_PALACE_GUARD"; 3]);
    w.build(cap, "BUILDING_PALISADE");
    assert_eq!(types_of(&w, cap), vec!["UNIT_PALACE_GUARD"; 3], "Palace Guard outranks Palisade Guard");
    w.build(cap, "BUILDING_WALLS");
    assert_eq!(types_of(&w, cap), vec!["UNIT_WALL_GUARD"; 3], "Walls outrank Palace Guard");
    let c2 = w.g.player_init_city(w.p0, 16, 5, true, true);
    w.build(c2, "BUILDING_WALL_OF_STONE");
    assert_eq!(w.g.city_guard_type(c2), w.g.d.t::<UnitType>("UNIT_WALL_GUARD"));
    w.build(c2, "BUILDING_LIVING_WALLS");
    assert_eq!(w.g.city_guard_type(c2), w.g.d.t::<UnitType>("UNIT_TREANT_GUARD"));
    assert!(w.g.city_guard_units(c2).iter().all(|&u| w.g.units[u].unit_type == w.g.d.t::<UnitType>("UNIT_TREANT_GUARD")));
    // A tier variant gives its Standard building's guards.
    let c3 = w.g.player_init_city(w.p0, 20, 5, true, true);
    let walls_std = w.g.d.t::<BuildingType>("BUILDING_WALLS");
    let class = w.g.d.buildings[walls_std].building_class_type.unwrap();
    w.g.cities[c3].building_tiers[class] = w.g.d.t::<BuildingTierType>("BUILDINGTIER_LEGENDARY");
    let legendary = w.g.city_building_variant(c3, walls_std);
    assert_ne!(legendary, walls_std);
    w.g.city_set_num_real_building(c3, legendary, 1);
    assert_eq!(w.g.city_guard_type(c3), w.g.d.t::<UnitType>("UNIT_WALL_GUARD"));
}

#[test]
fn guard_cap_scales_with_squad_size_techs() {
    let mut w = world();
    let team = w.g.players[w.p0].team;
    let c = w.city;
    assert_eq!(w.g.player_squad_places(w.p0), 3);
    assert_eq!(w.g.city_guard_cap(c), 3);
    assert_eq!(w.guards().len(), 3);
    // Warfare: squad size 4 -> city guard cap 4 -> musters the 4th guard in 2 turns.
    let warfare = w.g.d.t::<TechType>("TECH_WARFARE");
    w.g.team_set_has_tech(team, warfare, true, Some(w.p0), false, false);
    assert_eq!(w.g.player_squad_places(w.p0), 4);
    assert_eq!(w.g.city_guard_cap(c), 4);
    w.g.city_do_guards(c);
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (3, 50));
    w.g.city_do_guards(c);
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (4, 0));
    // Military Strategy: squad size 5 -> city guard cap 5 -> newly founded city starts with 5.
    let mil_strat = w.g.d.t::<TechType>("TECH_MILITARY_STRATEGY");
    w.g.team_set_has_tech(team, mil_strat, true, Some(w.p0), false, false);
    assert_eq!(w.g.player_squad_places(w.p0), 5);
    assert_eq!(w.g.city_guard_cap(c), 5);
    let c2 = w.g.player_init_city(w.p0, 12, 5, true, true);
    assert_eq!(w.g.city_guard_units(c2).len(), 5);
}

#[test]
fn a_type_change_keeps_each_guards_damage_and_waits_out_a_siege() {
    let mut w = world();
    // Use a non-capital city so Palisade changes Town Guard -> Palisade Guard.
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    let guards_of = |w: &World| w.g.city_guard_units(c);
    let types_of = |w: &World| -> Vec<&'static str> {
        let d = w.g.d;
        guards_of(w).iter().map(|&u| d.units[w.g.units[u].unit_type].base.type_.as_str()).collect()
    };
    let hurt = guards_of(&w)[0];
    w.g.units[hurt].damage = 30;
    w.war();
    let enemy = w.unit(w.p1, "UNIT_WARRIOR", 13, 5);
    assert!(w.g.city_is_besieged(c));
    w.build(c, "BUILDING_PALISADE");
    assert_eq!(types_of(&w), vec!["UNIT_TOWN_GUARD"; 3], "besieged: the old guards stay");
    assert!(w.g.cities[c].guard_type_waits);
    w.g.city_do_guards(c);
    assert_eq!(types_of(&w), vec!["UNIT_TOWN_GUARD"; 3], "still besieged at its turn");
    w.g.unit_kill(enemy, false, None);
    assert!(!w.g.city_is_besieged(c));
    w.g.city_do_guards(c);
    assert_eq!(types_of(&w), vec!["UNIT_PALISADE_GUARD"; 3], "the first turn not besieged");
    assert!(!w.g.cities[c].guard_type_waits);
    let mut damages: Vec<i32> = guards_of(&w).iter().map(|&u| w.g.units[u].damage).collect();
    damages.sort();
    assert_eq!(damages, vec![0, 0, 30], "each keeps its damage");
    assert!(!w.g.units.contains(hurt), "the old unit is gone");
    // One group still, asleep.
    let group = w.g.units[guards_of(&w)[0]].group.unwrap();
    assert!(guards_of(&w).iter().all(|&u| w.g.units[u].group == Some(group)));
    assert_eq!(w.g.groups[group].units.len(), 3);
    assert_eq!(w.g.groups[group].activity_type, ActivityType::ACTIVITY_SLEEP);
}

#[test]
fn the_muster_makes_a_guard_every_two_turns_and_stops_under_siege() {
    let mut w = world();
    let c = w.city;
    for u in w.guards().into_iter().take(2) {
        w.g.unit_remove_quietly(u);
    }
    assert_eq!(w.guards().len(), 1);
    let mut counts = Vec::new();
    for _ in 0..5 {
        w.g.city_do_guards(c);
        counts.push((w.guards().len(), w.g.cities[c].guard_muster));
    }
    assert_eq!(counts, vec![(1, 50), (2, 0), (2, 50), (3, 0), (3, 0)]);
    // Besieged (no harbour): nothing.
    w.g.unit_remove_quietly(w.guards()[0]);
    w.war();
    let enemy = w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    for _ in 0..3 {
        w.g.city_do_guards(c);
    }
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (2, 0));
    w.g.unit_kill(enemy, false, None);
    // A Legendary Palisade: a guard every turn.
    let pal = w.g.d.t::<BuildingType>("BUILDING_PALISADE");
    let class = w.g.d.buildings[pal].building_class_type.unwrap();
    w.g.cities[c].building_tiers[class] = w.g.d.t::<BuildingTierType>("BUILDINGTIER_LEGENDARY");
    let legendary = w.g.city_building_variant(c, pal);
    w.g.city_set_num_real_building(c, legendary, 1);
    assert_eq!(w.g.city_guard_muster_change(c), 50);
    w.g.city_do_guards(c);
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (3, 0));
}

#[test]
fn a_besieged_port_with_its_harbour_open_musters_at_half_rate() {
    let mut w = world();
    let north: Vec<PlotIdx> = (0..=39).flat_map(|x| (0..=1).map(move |y| (x, y))).map(|(x, y)| w.g.map.plot_xy(x, y).unwrap()).collect();
    w.g.map_cut_sea("North", &north);
    let port = w.g.player_init_city(w.p0, 10, 2, true, true);
    assert_eq!(w.g.city_harbour(port), ffh_core::seas::Harbour::Open);
    for u in w.g.city_guard_units(port).into_iter().take(1) {
        w.g.unit_remove_quietly(u);
    }
    w.war();
    w.unit(w.p1, "UNIT_WARRIOR", 11, 2);
    assert!(w.g.city_is_besieged(port));
    w.g.city_do_guards(port);
    let half = w.g.d.defines.guard_muster_percent * w.g.d.defines.port_siege_heal_percent / 100;
    assert_eq!(w.g.cities[port].guard_muster, half);
}

#[test]
fn an_occupied_city_musters_none() {
    let mut w = world();
    let c = w.city;
    w.g.unit_remove_quietly(w.guards()[0]);
    w.g.city_set_occupation_timer(c, 3);
    assert!(w.g.city_is_occupation(c));
    for _ in 0..4 {
        w.g.city_do_guards(c);
    }
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (2, 0));
}

/// The old owner's guards are gone without any kill effect; the new owner's city has none.
fn check_changed_hands(w: &World, plot: PlotIdx, old: PlayerId, new: PlayerId, units_new_before: usize, fallen_before: usize) -> CityId {
    let c = w.g.map.plots[plot].plot_city.expect("the city stands");
    assert_eq!(w.g.cities[c].owner, new);
    assert!(w.g.city_guard_units(c).is_empty(), "none for the new owner");
    assert_eq!(w.g.cities[c].guard_muster, 0);
    assert_eq!(w.g.player_num_city_guards(old), 0);
    assert!(w.g.map.plots[plot].units.iter().all(|&u| !w.g.unit_is_city_guard(u)));
    assert_eq!(w.g.players[new].units.len(), units_new_before, "nothing captured");
    assert_eq!(w.g.players[old].fallen.len(), fallen_before, "no fallen record");
    c
}

#[test]
fn conquest_trade_and_flip_leave_no_guards_and_the_new_owner_musters() {
    for how in ["conquest", "trade", "flip"] {
        let mut w = world();
        let c = w.city;
        w.g.city_set_population(c, 5);
        let plot = w.g.city_plot(c);
        let (units_before, fallen_before) = (w.g.players[w.p1].units.len(), w.g.players[w.p0].fallen.len());
        if how == "conquest" {
            w.war();
        }
        w.g.player_acquire_city(w.p1, c, how == "conquest", how == "trade", true);
        let new = check_changed_hands(&w, plot, w.p0, w.p1, units_before, fallen_before);
        w.g.city_set_occupation_timer(new, 0);
        w.g.city_do_guards(new);
        w.g.city_do_guards(new);
        let guards = w.g.city_guard_units(new);
        assert_eq!(guards.len(), 1, "{how}: the new owner musters");
        assert_eq!(w.g.units[guards[0]].owner, w.p1);
    }
}

#[test]
fn a_razed_city_leaves_no_guards() {
    let mut w = world();
    let plot = w.g.city_plot(w.city);
    let fallen = w.g.players[w.p0].fallen.len();
    w.g.city_kill(w.city, true);
    assert_eq!(w.g.player_num_city_guards(w.p0), 0);
    assert!(w.g.map.plots[plot].units.is_empty());
    assert_eq!(w.g.players[w.p0].fallen.len(), fallen);
}

#[test]
fn a_guard_does_nothing_but_stand() {
    let mut w = world();
    let d = w.g.d;
    let g0 = w.guards()[0];
    w.g.units[g0].moves = 0;
    assert!(!w.g.unit_can_move(g0), "never moves");
    w.g.units[g0].extra_moves = 2;
    assert!(!w.g.unit_can_move(g0), "not even with moves");
    assert_eq!(w.g.unit_scrap_refusal(g0), Some(ScrapRefusal::CityGuard));
    assert!(!w.g.unit_can_scrap(g0));
    w.g.players[w.p0].gold = 10_000;
    for t in d.units.keys() {
        assert!(!w.g.unit_can_upgrade(g0, Some(t), false));
    }
    assert_eq!(w.g.unit_upgrade_refusal(g0, Some(d.t::<UnitType>("UNIT_WARRIOR")), false), Some(UpgradeRefusal::CityGuard));
    let other = w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    assert_eq!(w.g.unit_load_unit_refusal(g0, other, w.g.unit_plot(g0)), Some(LoadRefusal::CityGuard));
    // Army and garrison.
    assert!(!w.g.unit_is_army_unit(g0));
    assert_eq!(w.g.unit_garrison_city(g0), None);
    assert!(w.g.army_form(w.p0, &[g0, other]).is_err());
    assert!(!w.g.city_garrison_units(w.city).contains(&g0));
    // Groups: no other unit joins the guards' group, no guard another group.
    let gg = w.g.units[g0].group.unwrap();
    let og = w.g.units[other].group.unwrap();
    assert!(!w.g.unit_can_join_group(other, w.g.unit_plot(other), gg));
    assert!(!w.g.unit_can_join_group(g0, w.g.unit_plot(g0), og));
    // Missions and commands.
    assert!(!w.g.group_can_start_mission(gg, MissionType::MISSION_FORTIFY, -1, -1, None, false));
    assert!(!w.g.unit_can_do_command(g0, CommandType::COMMAND_DELETE, -1, -1, false, false));
    // Capture.
    assert!(w.g.unit_is_immune_to_capture(g0));
    // No crusade loan.
    assert!(!w.g.crusade_unit_lendable(g0));
}

#[test]
fn domination_never_takes_a_guard() {
    let mut w = world();
    let d = w.g.d;
    w.war();
    w.g.players[w.p1].human = true; // the human's resist limit (95)
    let caster = w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    w.g.unit_set_has_promotion(caster, d.t::<PromotionType>("PROMOTION_MIND3"), true);
    let spell = d.t::<SpellType>("SPELL_DOMINATION");
    assert!(!w.g.unit_can_cast(caster, spell, false), "guards only: no target");
    w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    assert!(w.g.unit_can_cast(caster, spell, false), "a soldier is a target");
}

#[test]
fn upkeep_is_the_same_with_and_without_guards() {
    let mut w = world();
    for _ in 0..60 {
        w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    }
    let with = w.g.player_calculate_unit_cost_breakdown(w.p0);
    for u in w.guards() {
        w.g.unit_remove_quietly(u);
    }
    let without = w.g.player_calculate_unit_cost_breakdown(w.p0);
    assert_eq!(with.cost, without.cost);
    assert_eq!(with.paid_units, without.paid_units);
    assert!(with.paid_units > 0, "the test pays for some units");
}

#[test]
fn a_city_with_a_guard_has_no_no_defender_anger() {
    let mut w = world();
    assert_eq!(w.g.cities[w.city].military_happiness_units, 0);
    assert_eq!(w.g.city_no_military_percent_anger(w.city), 0);
    for u in w.guards() {
        w.g.unit_remove_quietly(u);
    }
    assert_eq!(w.g.city_no_military_percent_anger(w.city), w.g.d.defines.no_military_percent_anger);
}

#[test]
fn guards_do_not_starve_and_heal_nothing_under_siege() {
    let mut w = world();
    let c = w.city;
    let g0 = w.guards()[0];
    let soldier = w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    w.g.cities[c].siege_turns = w.g.d.defines.siege_hunger_turns + 1;
    assert!(!w.g.unit_is_starving(g0));
    assert!(w.g.unit_is_starving(soldier));
    w.g.player_siege_starve_units(w.p0);
    assert_eq!(w.g.units[g0].damage, 0, "no Starvation damage");
    assert!(w.g.units[soldier].damage > 0);
    // Healing: the siege test, not the counter.
    w.g.units[g0].damage = 50;
    let plot = w.g.city_plot(c);
    assert!(w.g.unit_heal_rate(g0, plot) > 0, "not besieged: heals in its city whatever the counter");
    w.war();
    w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    assert!(w.g.city_is_besieged(c));
    assert_eq!(w.g.unit_heal_rate(g0, plot), 0);
}

#[test]
fn the_barbarians_density_counts_leave_their_cities_guards_out() {
    let mut w = world();
    let barbarian = w.g.barbarian_player();
    let plot = w.g.map.plot_xy(20, 5).unwrap();
    let area = w.g.map.plots[plot].area.unwrap();
    let before = w.g.map.areas[area].units_per_player[barbarian];
    let c = w.g.player_init_city(barbarian, 20, 5, true, true);
    assert_eq!(w.g.city_guard_units(c).len(), w.full());
    assert_eq!(w.g.map.areas[area].units_per_player[barbarian], before + w.full() as i32);
    assert_eq!(w.g.map.areas[area].units_per_player[barbarian] - w.g.area_city_guards(area, barbarian), before);
}

#[test]
fn the_guard_squad_holds_the_guards_only() {
    let mut w = world();
    let p0 = w.p0;
    let plot = w.g.city_plot(w.city);
    let hero = w.unit(p0, "UNIT_DONAL", 5, 5);
    w.g.player_army_sync(p0);
    let layouts = w.g.squad_layouts_at(p0, plot);
    let guard_squads: Vec<_> = layouts.iter().filter(|l| l.body == SquadBody::Guard(w.city)).collect();
    assert_eq!(guard_squads.len(), 1, "one guard squad");
    assert!(!guard_squads[0].hand_set, "Auto");
    assert_eq!(guard_squads[0].units().len(), w.full());
    let s = guard_squads[0].squad.expect("synced");
    assert!(w.g.squad_move(p0, hero, SquadDest::Squad(s), None).is_err(), "a hero cannot enter it");
    let g0 = w.guards()[0];
    assert!(w.g.squad_move(p0, g0, SquadDest::New, None).is_err(), "a guard stays in it");
    assert!(w.g.squad_rehome(p0, g0, SquadBody::Garrison(w.city)).is_err());
    assert!(w.g.squad_auto_sort(p0, &[s]).is_ok());
    assert!(w.g.squad_bodies_to_sort(p0).iter().all(|&(_, b)| !matches!(b, SquadBody::Guard(_))));
    assert_eq!(w.g.unit_squad_body(g0), SquadBody::Guard(w.city));
    assert_eq!(w.g.units[g0].squad, Some(s));
    // Never in the sally force.
    assert!(w.g.city_sally_squads(w.city).iter().all(|f| f.body != SquadBody::Guard(w.city)));
}

#[test]
fn a_save_keeps_the_guards_their_squad_and_the_muster() {
    let mut w = world();
    w.g.unit_remove_quietly(w.guards()[0]);
    w.g.city_do_guards(w.city);
    w.g.player_army_sync(w.p0);
    let g2 = Game::load(w.g.d, &w.g.save()).expect("a save of this build");
    assert_eq!(g2.cities[w.city].guard_muster, 50);
    assert_eq!(g2.city_guard_units(w.city), w.guards());
    for u in w.guards() {
        assert_eq!(g2.units[u].squad, w.g.units[u].squad);
        assert_eq!(g2.units[u].group, w.g.units[u].group);
    }
    let s = w.g.units[w.guards()[0]].squad.unwrap();
    assert_eq!(g2.squads[s].body, SquadBody::Guard(w.city));
}

#[test]
fn a_dying_player_leaves_no_guard_to_the_barbarians() {
    let mut w = world();
    let barbarian = w.g.barbarian_player();
    let before = w.g.players[barbarian].units.len();
    w.g.player_kill_units(w.p0);
    assert_eq!(w.g.player_num_city_guards(w.p0), 0);
    assert_eq!(w.g.players[barbarian].units.len(), before, "none betrayed");
}

/// A guard's Force counts its city's defence, which grows it in a battle (the map's stack tag and
/// the Threat line read it), and its calculation says so.
#[test]
fn a_guards_force_counts_its_citys_defence() {
    let mut w = world();
    let c = w.city;
    let town = w.guards()[0];
    assert_eq!(w.g.city_guard_defense(c), 0);
    assert_eq!(w.g.unit_force(town), w.g.unit_rating(town) * 10);
    assert!(w.g.unit_force_calc(town).is_empty());
    w.build(c, "BUILDING_WALLS");
    let guard = w.guards()[0];
    let (def, rating) = (w.g.city_guard_defense(c), w.g.unit_rating(guard));
    assert!(def > 0);
    assert_eq!(w.g.unit_force(guard), rating * 10 * (100 + def) / 100);
    assert_eq!(w.g.unit_force_calc(guard), vec![format!("Base {rating} × {}% city defence = {}.", 100 + def, (w.g.unit_force(guard) + 5) / 10)]);
    // A soldier in the same city: no such factor.
    let axe = w.unit(w.p0, "UNIT_AXEMAN", 5, 5);
    assert_eq!(w.g.unit_force(axe), w.g.unit_rating(axe) * 10);
}
