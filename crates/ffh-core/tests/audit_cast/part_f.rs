//! Cards' spells: Oath of Fealty, Purchase Charter, Call of the Faithful, the Fey Court, Rite of the
//! Necropolis, Tidecall of Danalin, Astral Leap, Bind (the Familiar), the Mirror Gate, the
//! Plagiarist's Lens and Seal of Binding. The effects the cards' own tests check already
//! (`cards_new_civs.rs`, `cards_new_civs_2.rs`, `ffh/cards/world_spells.rs`) are not all repeated.

use crate::world::{world, US};
use ffh_core::ffh::cards::{new_civs_2, world as cards_world, world_spells, world_spells_2};
use ffh_core::structs::SpellTarget;
use ffh_core::{CityId, Game, PlayerId, PlotIdx, TeamId, UnitId};
use ffh_data::*;

const THEM: PlayerId = PlayerId(1);

fn plot(g: &Game, x: i32, y: i32) -> PlotIdx {
    g.map.plot_xy(x, y).expect("on the map")
}

fn unit(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    g.player_init_unit(p, t, x, y, None, None)
}

fn teams(g: &Game) -> (TeamId, TeamId) {
    (g.players[US].team, g.players[THEM].team)
}

/// `p`'s team learns the card of `spell`, which nobody may cast before.
fn learn(g: &mut Game, p: PlayerId, spell: &str) -> SpellType {
    let s = g.d.t::<SpellType>(spell);
    let card = g.d.spells[s].tech_prereq.expect("a card's spell");
    let team = g.players[p].team;
    assert!(!g.team_is_has_tech(team, Some(card)));
    g.team_set_has_tech(team, card, true, Some(p), false, false);
    s
}

/// `u` stands at `at` as it did, its moves left, and has cast this turn.
fn has_cast_in_place(g: &Game, u: UnitId, at: PlotIdx) {
    assert!(g.units.contains(u) && g.unit_plot(u) == at, "the caster stays");
    assert!(g.units[u].has_casted, "it has cast this turn");
    assert!(g.units[u].moves == 0 && g.unit_can_move(u), "its moves are left");
}

fn has_class(g: &Game, c: CityId, class: &str) -> bool {
    let class = g.d.t::<BuildingClassType>(class);
    g.d.buildings.keys().any(|b| g.d.buildings[b].building_class_type == Some(class) && g.city_num_building(c, b) > 0)
}

fn units_at(g: &Game, at: PlotIdx, name: &str) -> usize {
    let t = g.d.t::<UnitType>(name);
    g.map.plots[at].units.iter().filter(|&&u| g.units[u].unit_type == t).count()
}

#[test]
fn oath_of_fealty_ends_the_war_and_takes_no_city_or_unit() {
    let (mut g, home) = world("CIVILIZATION_BANNOR");
    let theirs = g.player_init_city(THEM, 10, 2, true, true);
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let other = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let soldier = unit(&mut g, THEM, "UNIT_WARRIOR", 10, 2);
    let spell = g.d.t::<SpellType>("SPELL_OATH_OF_FEALTY");
    let target = SpellTarget::Player(THEM);
    let (t0, t1) = teams(&g);
    g.team_meet(t0, t1, false);
    g.team_declare_war(t0, t1, false, None);
    g.players[US].power = 300;
    g.players[THEM].power = 100;
    assert!(!g.unit_can_cast_at(caster, spell, target), "without the card");
    learn(&mut g, US, "SPELL_OATH_OF_FEALTY");
    assert!(g.unit_can_cast(caster, spell, false));
    // Not a vassal, nor while we are one.
    g.teams[t1].vassal[t0] = true;
    assert!(!g.unit_can_cast(caster, spell, false), "a vassal is no target");
    g.teams[t1].vassal[t0] = false;
    g.teams[t0].vassal[t1] = true;
    assert!(!g.unit_can_cast(caster, spell, false), "we are a vassal");
    g.teams[t0].vassal[t1] = false;
    assert!(g.unit_can_cast_at(caster, spell, target));
    let gold = (g.players[US].gold, g.players[THEM].gold);
    g.unit_cast_at(caster, spell, target);
    assert!(g.teams[t1].vassal[t0] && g.teams[t1].capitulated);
    assert!(!g.at_war(t0, t1) && !g.at_war(t1, t0));
    assert_eq!((g.cities[theirs].owner, g.cities[home].owner), (THEM, US), "its cities stay its own");
    assert!(g.units.contains(soldier) && g.units[soldier].owner == THEM, "so do its units");
    assert_eq!((g.players[US].gold, g.players[THEM].gold), gold);
    has_cast_in_place(&g, caster, plot(&g, 5, 5));
    assert!(!g.units[other].has_casted);
    assert!(g.player_cast_once(US, spell));
}

#[test]
fn purchase_charter_refuses_what_its_help_excludes() {
    let (mut g, home) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let (t0, t1) = teams(&g);
    let capital = g.player_init_city(THEM, 10, 8, true, true);
    let small = g.player_init_city(THEM, 8, 5, true, true);
    let holy = g.player_init_city(THEM, 8, 2, true, true);
    let wonder = g.player_init_city(THEM, 11, 5, true, true);
    let far = g.player_init_city(THEM, 11, 0, true, true);
    let big = g.player_init_city(THEM, 6, 9, true, true);
    for c in [capital, small, holy, wonder, far] {
        g.city_set_population(c, 5);
    }
    g.city_set_population(big, 6);
    assert!(g.city_is_capital(capital));
    g.set_holy_city(d.t::<ReligionType>("RELIGION_THE_ORDER"), Some(holy), false);
    g.city_set_num_real_building(wonder, d.t::<BuildingType>("BUILDING_GREAT_LIBRARY"), 1);
    assert_eq!(g.cities[wonder].num_world_wonders, 1);
    let far_plot = g.city_plot(far);
    assert!(!cards_world::within_range_of_borders(&g, US, far_plot, 6));
    for q in g.map.plot_ids() {
        g.plot_set_revealed(q, t0, true, false, None, false);
    }
    // The price: 100 gold a citizen, 2 a hammer of a building's cost.
    let bare = world_spells::purchase_charter_price(&g, small);
    let granary = d.t::<BuildingType>("BUILDING_GRANARY");
    g.city_set_num_real_building(small, granary, 1);
    let price = world_spells::purchase_charter_price(&g, small);
    assert_eq!(price - bare, 2 * g.player_get_production_needed_building(THEM, granary));
    g.city_set_population(small, 4);
    assert_eq!(price - world_spells::purchase_charter_price(&g, small), 100);
    g.city_set_population(small, 5);

    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let spell = learn(&mut g, US, "SPELL_PURCHASE_CHARTER");
    g.players[US].gold = 100_000;
    for (a, b) in [(t0, t1), (t1, t0)] {
        g.teams[a].has_met[b] = false;
    }
    assert!(!g.unit_can_cast(caster, spell, false), "a civilization we have not met");
    for (a, b) in [(t0, t1), (t1, t0)] {
        g.teams[a].has_met[b] = true;
    }
    assert_eq!(g.unit_spell_targets(caster, spell), vec![SpellTarget::City(small)]);
    g.players[US].gold = price - 1;
    assert!(!g.unit_can_cast(caster, spell, false), "short of gold");
    g.players[US].gold = price;
    let their_gold = g.players[THEM].gold;
    let at = g.city_plot(small);
    assert!(g.unit_can_cast_at(caster, spell, SpellTarget::City(small)));
    g.unit_cast_at(caster, spell, SpellTarget::City(small));

    let bought = g.map.plots[at].plot_city.expect("the city stands");
    assert_eq!((g.cities[bought].owner, g.cities[bought].population), (US, 5));
    assert!(has_class(&g, bought, "BUILDINGCLASS_GRANARY"), "with its buildings");
    assert_eq!((g.players[US].gold, g.players[THEM].gold), (0, their_gold + price));
    assert_eq!(g.players[THEM].ai_attitude_extra[US] / 2, -2, "-2 attitude (the AI halves FFH's scale)");
    assert_eq!(g.players[US].ai_attitude_extra[THEM], 0);
    assert!(!g.at_war(t0, t1));
    for c in [capital, holy, wonder, far, big] {
        assert_eq!(g.cities[c].owner, THEM, "the other cities stay");
    }
    assert_eq!(g.cities[home].owner, US);
    has_cast_in_place(&g, caster, plot(&g, 5, 5));
    assert!(g.player_cast_once(US, spell));
}

#[test]
fn call_of_the_faithful_leaves_a_recovering_hero_and_prefers_our_holy_city() {
    // (Whether a hero is recovering, and whose the holy city is.)
    for (recovering, holy_ours) in [(true, true), (false, false)] {
        let (mut g, home) = world("CIVILIZATION_BANNOR");
        let d = g.d;
        let second = g.player_init_city(US, 9, 7, true, true);
        let foreign = g.player_init_city(THEM, 1, 1, true, true);
        let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
        let spell = learn(&mut g, US, "SPELL_CALL_OF_THE_FAITHFUL");
        assert!(!g.unit_can_cast(caster, spell, false), "no state religion");
        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        g.set_holy_city(order, Some(if holy_ours { second } else { foreign }), false);
        g.player_change_state_religion_count(US, 1);
        g.player_set_last_state_religion(US, Some(order));
        let (valin, sphener) = (d.t::<UnitType>("UNIT_VALIN"), d.t::<UnitType>("UNIT_SPHENER"));
        if recovering {
            let dying = unit(&mut g, US, "UNIT_VALIN", 5, 5);
            g.unit_set_damage(dying, d.defines.max_hit_points, Some(THEM));
            if g.units.contains(dying) {
                g.unit_do_delayed_death(dying);
            }
            assert!(!g.units.contains(dying) && g.players[US].recovering.len() == 1);
        }
        assert!(!g.player_can_train(US, sphener, false, false, false), "we lack its tech");
        let before = g.players[US].units.clone();
        let gold = g.players[US].gold;
        assert!(g.unit_can_cast(caster, spell, false));
        g.unit_cast(caster, spell);
        let came: Vec<UnitId> = g.players[US].units.iter().copied().filter(|u| !before.contains(u)).collect();
        let types: Vec<UnitType> = came.iter().map(|&u| g.units[u].unit_type).collect();
        assert_eq!(types, if recovering { vec![sphener] } else { vec![valin, sphener] });
        let to = g.city_plot(if holy_ours { second } else { home });
        assert!(came.iter().all(|&u| g.unit_plot(u) == to), "in our holy city, else the capital");
        assert_eq!(g.players[US].gold, gold);
        has_cast_in_place(&g, caster, plot(&g, 5, 5));
        assert!(g.player_cast_once(US, spell) && !g.unit_can_cast(caster, spell, false));
    }
}

#[test]
fn call_of_the_faithful_needs_a_missing_hero() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let order = g.d.t::<ReligionType>("RELIGION_THE_ORDER");
    g.player_change_state_religion_count(US, 1);
    g.player_set_last_state_religion(US, Some(order));
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let spell = learn(&mut g, US, "SPELL_CALL_OF_THE_FAITHFUL");
    unit(&mut g, US, "UNIT_VALIN", 5, 5);
    assert!(g.unit_can_cast(caster, spell, false), "Sphener is missing");
    unit(&mut g, THEM, "UNIT_SPHENER", 10, 8);
    assert!(!g.unit_can_cast(caster, spell, false), "both live, one with another player");
}

#[test]
fn the_fey_court_signs_a_pact_where_it_cannot_be_a_vassal() {
    // Under No Vassal States, and while its founder is a vassal itself.
    for no_vassals in [true, false] {
        let (mut g, home) = world("CIVILIZATION_BANNOR");
        let d = g.d;
        let forest = d.t::<FeatureType>("FEATURE_FOREST");
        let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
        let spell = learn(&mut g, US, "SPELL_FEY_COURT");
        let (t0, t1) = teams(&g);
        g.player_init_city(THEM, 1, 1, true, true);
        g.team_meet(t0, t1, false);
        let mut wood: Vec<PlotIdx> = Vec::new();
        for y in 0..10 {
            for x in 9..12 {
                wood.push(plot(&g, x, y));
            }
        }
        for &q in &wood[..11] {
            g.plot_set_feature_type(q, Some(forest));
        }
        assert!(!g.unit_can_cast(caster, spell, false), "11 forest plots");
        for &q in &wood[11..] {
            g.plot_set_feature_type(q, Some(forest));
        }
        if no_vassals {
            g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = true;
        } else {
            g.team_assign_vassal(t1, t0, false);
            assert!(g.team_is_a_vassal(t0));
        }
        let gold = g.players[US].gold;
        let ours = g.players[US].units.clone();
        let np = cards_world::next_player(&g);
        assert!(g.unit_can_cast(caster, spell, false));
        g.unit_cast(caster, spell);

        let nt = g.players[np].team;
        assert_eq!(g.player_get_civilization_type(np), d.ty::<CivilizationType>("CIVILIZATION_FEY_COURT"));
        assert!(!g.teams[nt].vassal[t0]);
        assert!(g.team_is_open_borders(t0, nt) && g.team_is_open_borders(nt, t0), "open borders");
        assert!(g.teams[t0].defensive_pact[nt] && g.teams[nt].defensive_pact[t0], "a defensive pact");
        assert_eq!(g.player_get_state_religion(np), d.ty::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES"));
        let cities = g.players[np].cities.clone();
        assert_eq!(cities.len(), 2);
        for &c in &cities {
            let at = g.city_plot(c);
            assert!(wood.contains(&at), "in the forest");
            for name in ["UNIT_SATYR", "UNIT_FAWN", "UNIT_TREANT"] {
                assert_eq!(units_at(&g, at, name), 1, "{name}");
            }
        }
        assert_eq!(units_at(&g, g.city_plot(cities[0]), "UNIT_ERLKING"), 1);
        assert_eq!((g.players[US].gold, &g.players[US].units), (gold, &ours));
        assert_eq!(g.cities[home].owner, US);
        has_cast_in_place(&g, caster, plot(&g, 5, 5));
        assert!(!g.unit_can_cast(caster, spell, false) && g.player_cast_once(US, spell));
    }
}

#[test]
fn the_necropolis_rises_on_our_ruins_too_but_on_nobody_elses() {
    let (mut g, home) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let ruins = d.t::<ImprovementType>("IMPROVEMENT_CITY_RUINS");
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let spell = learn(&mut g, US, "SPELL_RITE_OF_THE_NECROPOLIS");
    let near = [plot(&g, 9, 5), plot(&g, 1, 5), plot(&g, 5, 1)];
    let far = plot(&g, 10, 9);
    for q in near {
        g.plot_set_improvement_type(q, Some(ruins));
    }
    g.plot_set_owner(near[0], Some(US), false, false);
    g.plot_set_owner(near[2], Some(THEM), false, false);
    assert!(!g.unit_can_cast(caster, spell, false), "one of the three is another player's");
    g.plot_set_owner(near[2], None, false, false);
    g.plot_set_improvement_type(far, Some(ruins));
    let gold = g.players[US].gold;
    let ours = g.players[US].units.clone();
    let np = cards_world::next_player(&g);
    assert!(g.unit_can_cast(caster, spell, false));
    g.unit_cast(caster, spell);

    assert_eq!(g.player_get_civilization_type(np), d.ty::<CivilizationType>("CIVILIZATION_NECROPOLIS"));
    let cities = g.players[np].cities.clone();
    assert_eq!(cities.len(), 3);
    for q in near {
        let c = g.map.plots[q].plot_city.expect("a city on the ruin");
        assert_eq!((g.cities[c].owner, g.cities[c].population), (np, 2));
        assert!(has_class(&g, c, "BUILDINGCLASS_WALLS"));
        assert_eq!(units_at(&g, q, "UNIT_PYRE_ZOMBIE"), 2);
        assert!(g.map.plots[q].improvement_type.is_none());
    }
    assert!(g.map.plots[far].plot_city.is_none() && g.map.plots[far].improvement_type == Some(ruins), "the farthest stays");
    assert_eq!(units_at(&g, g.city_plot(cities[0]), "UNIT_LICH_PRINCE"), 1);
    assert_eq!(g.players[np].ai_attitude_extra[US] / 2, 2, "+2 attitude toward its founder");
    assert_eq!(g.players[np].alignment_attitude[AlignmentType::ALIGNMENT_GOOD] / 2, -2);
    assert_eq!(new_civs_2::NECROPOLIS_RUINS, near.len());
    assert!(g.players[np].ignore_food);
    assert_eq!((g.players[US].gold, &g.players[US].units), (gold, &ours));
    assert_eq!(g.cities[home].owner, US);
    has_cast_in_place(&g, caster, plot(&g, 5, 5));
    assert!(!g.unit_can_cast(caster, spell, false) && g.player_cast_once(US, spell));
}

#[test]
fn the_tidecall_takes_all_that_was_on_the_tile_and_spares_the_fixed_ones() {
    let (mut g, city) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let team = g.players[US].team;
    let coast = d.t::<TerrainType>("TERRAIN_COAST");
    // The sea from x 8; the shore is x 7, 2 tiles from the city.
    for q in g.map.plot_ids() {
        if g.map.xy(q).0 >= 8 {
            g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
            g.plot_set_terrain_type(q, coast, false);
        }
    }
    let shore = plot(&g, 7, 5);
    let hill = plot(&g, 7, 4);
    let node = plot(&g, 7, 6);
    let unique = plot(&g, 7, 7);
    let far = plot(&g, 7, 9);
    let inland = plot(&g, 6, 5);
    g.plot_set_plot_type(hill, PlotType::PLOT_HILLS, false);
    g.map_recalculate_areas();
    g.update_plot_groups();
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let other = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let soldier = unit(&mut g, US, "UNIT_WARRIOR", 7, 5);
    let guest = unit(&mut g, THEM, "UNIT_WARRIOR", 7, 5);
    for q in [hill, node, unique, far] {
        let (x, y) = g.map.xy(q);
        unit(&mut g, US, "UNIT_SCOUT", x, y);
    }
    g.plot_set_improvement_type(node, d.ty::<ImprovementType>("IMPROVEMENT_MANA_AIR"));
    g.plot_set_improvement_type(unique, d.ty::<ImprovementType>("IMPROVEMENT_POOL_OF_TEARS"));
    g.plot_set_improvement_type(shore, d.ty::<ImprovementType>("IMPROVEMENT_COTTAGE"));
    g.plot_set_feature_type(shore, d.ty::<FeatureType>("FEATURE_FOREST"));
    g.plot_set_bonus_type(shore, d.ty::<BonusType>("BONUS_COW"));
    g.plot_set_route_type(shore, d.ty::<RouteType>("ROUTE_ROAD"), false);
    let there = &g.map.plots[shore];
    assert!(there.improvement_type.is_some() && there.feature_type.is_some() && there.bonus_type.is_some() && there.route_type.is_some());

    let spell = learn(&mut g, US, "SPELL_TIDECALL_OF_DANALIN");
    let target = SpellTarget::Plot(shore);
    assert!(!g.unit_can_cast_at(caster, spell, target), "no ritual completed here");
    world_spells_2::project_built(&mut g, city, d.t::<ProjectType>("PROJECT_TIDECALL_OF_DANALIN"));
    assert!(!g.unit_can_cast_at(soldier, spell, target), "not from outside the city");
    let targets = g.unit_spell_targets(caster, spell);
    assert!(targets.contains(&target));
    for (q, why) in [(hill, "a hill"), (node, "a mana node"), (unique, "a unique feature"), (far, "out of range"), (inland, "not by the water"), (g.city_plot(city), "a city")] {
        assert!(!targets.contains(&SpellTarget::Plot(q)), "{why}");
    }
    for &t in &targets {
        assert!(matches!(t, SpellTarget::Plot(q) if g.plot_is_visible(q, team)), "a tile we see");
    }
    let gold = g.players[US].gold;
    assert!(g.unit_can_cast_at(caster, spell, target));
    g.unit_cast_at(caster, spell, target);

    assert!(g.plot_is_water(shore));
    let now = &g.map.plots[shore];
    assert_eq!(now.terrain_type, Some(coast));
    assert!(now.improvement_type.is_none() && now.feature_type.is_none() && now.bonus_type.is_none() && now.route_type.is_none());
    assert!(now.units.is_empty());
    for u in [soldier, guest] {
        assert!(g.units.contains(u), "nobody drowns");
        let (x, y) = g.map.xy(g.unit_plot(u));
        assert!(!g.plot_is_water(g.unit_plot(u)) && g.plot_distance(7, 5, x, y) == 1, "to the nearest land");
    }
    assert!(!g.plot_is_water(node) && g.map.plots[node].improvement_type.is_some(), "its neighbours stay");
    assert!(g.cities[city].ritual_charges.is_empty(), "the ritual is spent");
    assert!(!g.unit_can_cast(other, spell, false));
    assert_eq!(g.players[US].gold, gold);
    has_cast_in_place(&g, caster, plot(&g, 5, 5));
}

#[test]
fn astral_leap_leaves_held_units_and_other_cities_units() {
    let (mut g, home) = world("CIVILIZATION_BANNOR");
    let second = g.player_init_city(US, 1, 1, true, true);
    let foreign = g.player_init_city(THEM, 10, 8, true, true);
    let (t0, t1) = teams(&g);
    g.team_meet(t0, t1, false);
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let friend = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let held = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let elsewhere = unit(&mut g, US, "UNIT_WARRIOR", 1, 1);
    let scout = unit(&mut g, US, "UNIT_SCOUT", 10, 3);
    unit(&mut g, US, "UNIT_SCOUT", 9, 8);
    g.unit_set_immobile_timer(held, 3);
    let spell = learn(&mut g, US, "SPELL_ASTRAL_LEAP");
    let to = plot(&g, 10, 4);
    let target = SpellTarget::Plot(to);
    let their_plot = g.city_plot(foreign);
    assert!(g.plot_is_visible(to, t0) && g.plot_is_visible(their_plot, t0));
    assert!(!g.unit_can_cast_at(scout, spell, target), "not from outside a city of ours");
    assert!(!g.unit_can_cast_at(held, spell, target), "a held unit casts nothing");
    assert!(!g.unit_can_cast_at(caster, spell, SpellTarget::Plot(their_plot)), "a city of another team");
    let gold = g.players[US].gold;
    assert!(g.unit_can_cast_at(caster, spell, target));
    g.unit_cast_at(caster, spell, target);
    for u in [caster, friend] {
        assert_eq!(g.unit_plot(u), to);
        assert_eq!(g.unit_moves_left(u), 0, "no moves left");
    }
    assert!(g.units[caster].has_casted && !g.units[friend].has_casted);
    assert_eq!(g.unit_plot(held), g.city_plot(home), "held units stay");
    assert_eq!(g.unit_plot(elsewhere), g.city_plot(second));
    assert_eq!(g.unit_plot(scout), plot(&g, 10, 3));
    assert!(!g.at_war(t0, t1), "not an attack");
    assert_eq!(g.players[US].gold, gold);
    assert!(g.player_cast_once(US, spell) && !g.unit_can_cast_at(elsewhere, spell, target));
}

#[test]
fn familiars_bind_to_the_free_casters_by_level() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let spell = g.d.t::<SpellType>("SPELL_BIND_FAMILIAR");
    let adept = unit(&mut g, US, "UNIT_ADEPT", 8, 8);
    let mage = unit(&mut g, US, "UNIT_MAGE", 8, 8);
    let warrior = unit(&mut g, US, "UNIT_WARRIOR", 8, 8);
    let foreign = unit(&mut g, THEM, "UNIT_MAGE", 8, 8);
    for (u, level) in [(adept, 2), (mage, 4), (warrior, 6), (foreign, 9)] {
        g.units[u].level = level;
    }
    let f: Vec<UnitId> = (0..3).map(|_| unit(&mut g, US, "UNIT_FAMILIAR", 8, 8)).collect();
    assert!(!g.unit_can_cast(mage, spell, false), "only a Familiar binds");
    let at = plot(&g, 8, 8);
    for (k, bound) in [(0, mage), (1, adept)] {
        assert!(g.unit_can_cast(f[k], spell, false));
        g.unit_cast(f[k], spell);
        assert_eq!(g.units[f[k]].summoner, Some(bound));
        assert!(!g.units[f[k]].has_casted && g.units[f[k]].moves == 0 && g.unit_plot(f[k]) == at);
        assert!(!g.unit_can_cast(f[k], spell, false), "its caster is on its tile");
    }
    assert!(!g.unit_can_cast(f[2], spell, false), "every caster of ours is held");
    // 1 XP a turn, to its own caster, while they share the tile.
    let xp = |g: &Game| [mage, adept, warrior, foreign].map(|u| g.units[u].experience);
    let before = xp(&g);
    g.unit_do_turn(f[0]);
    assert_eq!(xp(&g), [before[0] + 1, before[1], before[2], before[3]]);
    g.unit_set_xy(mage, 8, 7, false);
    g.unit_do_turn(f[0]);
    assert_eq!(xp(&g), [before[0] + 1, before[1], before[2], before[3]], "nothing apart");
    assert!(!g.unit_can_cast(f[0], spell, false), "the Adept is held");
    let late = unit(&mut g, US, "UNIT_MAGE", 8, 8);
    assert!(g.unit_can_cast(f[0], spell, false), "its own caster is away");
    g.unit_cast(f[0], spell);
    assert_eq!((g.units[f[0]].summoner, g.units[f[1]].summoner), (Some(late), Some(adept)));
}

#[test]
fn the_mirror_gate_takes_one_land_unit_between_two_gates() {
    let (mut g, home) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    g.plot_set_plot_type(plot(&g, 6, 6), PlotType::PLOT_OCEAN, false);
    g.plot_set_terrain_type(plot(&g, 6, 6), d.t::<TerrainType>("TERRAIN_COAST"), false);
    g.map_recalculate_areas();
    let second = g.player_init_city(US, 9, 7, true, true);
    g.player_init_city(US, 1, 1, true, true);
    let walker = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let stays = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let ship = unit(&mut g, US, "UNIT_GALLEY", 5, 5);
    let field = unit(&mut g, US, "UNIT_WARRIOR", 4, 4);
    let spell = learn(&mut g, US, "SPELL_MIRROR_COLONY");
    let step = d.t::<SpellType>("SPELL_MIRROR_GATE");
    assert!(spell != step && !g.unit_can_cast(walker, step, false), "no gate here");
    let gate = d.t::<BuildingType>("BUILDING_MIRROR_GATE");
    g.city_set_num_real_building(home, gate, 1);
    assert!(!g.unit_can_cast(walker, step, false), "no other gate");
    g.city_set_num_real_building(second, gate, 1);
    let (there, back) = (SpellTarget::City(second), SpellTarget::City(home));
    assert_eq!(g.unit_spell_targets(walker, step), vec![there], "not the city without a gate");
    assert!(!g.unit_can_cast(ship, step, false), "land units only");
    assert!(!g.unit_can_cast(field, step, false), "from the city only");
    // Not to a city with an enemy unit in it (a guest there whose civilization is at war with us).
    unit(&mut g, THEM, "UNIT_WARRIOR", 9, 7);
    let (t0, t1) = teams(&g);
    for war in [true, false] {
        g.teams[t0].at_war[t1] = war;
        g.teams[t1].at_war[t0] = war;
        assert_eq!(g.unit_can_cast_at(walker, step, there), !war, "at war: {war}");
    }
    let gold = g.players[US].gold;
    assert!(g.unit_can_cast_at(walker, step, there));
    g.unit_cast_at(walker, step, there);
    assert_eq!(g.unit_plot(walker), g.city_plot(second));
    assert_eq!(g.unit_moves_left(walker), 0, "its moves are spent");
    assert!(g.units[walker].has_casted && !g.unit_can_cast_at(walker, step, back), "one cast a turn");
    has_not_moved(&g, stays, plot(&g, 5, 5));
    has_not_moved(&g, ship, plot(&g, 5, 5));
    assert_eq!(g.players[US].gold, gold);
    // Not once a game: another unit goes, and the first comes back on its next turn.
    assert!(g.unit_can_cast_at(stays, step, there));
    g.unit_do_turn(walker);
    assert!(g.unit_can_cast_at(walker, step, back));
    g.unit_cast_at(walker, step, back);
    assert_eq!(g.unit_plot(walker), g.city_plot(home));
}

fn has_not_moved(g: &Game, u: UnitId, at: PlotIdx) {
    assert!(g.units.contains(u) && g.unit_plot(u) == at && !g.units[u].has_casted && g.units[u].moves == 0);
}

#[test]
fn the_plagiarists_lens_copies_the_chosen_card_alone() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let (t0, t1) = teams(&g);
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let spell = learn(&mut g, US, "SPELL_PLAGIARISTS_LENS");
    let mut cards = [d.t::<TechType>("TECH_CARD_ASTRAL_LEAP"), d.t::<TechType>("TECH_CARD_SEAL_OF_BINDING")];
    cards.sort();
    // (A tech that is no card, which they know and we lack, is not offered.)
    let plain = d.t::<TechType>("TECH_SMELTING");
    for t in cards.into_iter().chain([plain]) {
        g.team_set_has_tech(t1, t, true, Some(THEM), false, false);
    }
    assert!(!g.team_is_has_tech(t0, Some(plain)));
    for (a, b) in [(t0, t1), (t1, t0)] {
        g.teams[a].has_met[b] = false;
    }
    assert!(!g.unit_can_cast(caster, spell, false), "a civilization we have not met");
    for (a, b) in [(t0, t1), (t1, t0)] {
        g.teams[a].has_met[b] = true;
    }
    let choices = cards.map(|t| SpellTarget::Choice(t.idx() as i32));
    assert_eq!(g.unit_spell_targets(caster, spell), choices.to_vec());
    let gold = g.players[US].gold;
    assert!(g.unit_can_cast_at(caster, spell, choices[1]));
    g.unit_cast_at(caster, spell, choices[1]);
    assert!(g.team_is_has_tech(t0, Some(cards[1])) && !g.team_is_has_tech(t0, Some(cards[0])) && !g.team_is_has_tech(t0, Some(plain)));
    assert!(g.team_is_has_tech(t1, Some(cards[1])), "a copy: they keep it");
    assert_eq!(g.players[THEM].ai_attitude_extra[US] / 2, -1, "-1 attitude (the AI halves FFH's scale)");
    assert_eq!(g.players[US].ai_attitude_extra[THEM], 0);
    assert_eq!(g.players[US].gold, gold);
    has_cast_in_place(&g, caster, plot(&g, 5, 5));
    assert!(g.player_cast_once(US, spell) && !g.unit_can_cast_at(caster, spell, choices[0]));
}

#[test]
fn seal_of_binding_holds_its_target_on_nineteen_of_its_turns() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let (t0, t1) = teams(&g);
    let hero_promotion = d.t::<PromotionType>("PROMOTION_HERO");
    let barbarian = g.barbarian_player();
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 6, 5);
    unit(&mut g, US, "UNIT_SCOUT", 8, 4);
    let wild = unit(&mut g, barbarian, "UNIT_AXEMAN", 8, 5);
    let hero = unit(&mut g, THEM, "UNIT_AXEMAN", 7, 5);
    // A world unit that is no hero.
    let world_unit = unit(&mut g, THEM, "UNIT_VALIN", 7, 6);
    let plain = unit(&mut g, THEM, "UNIT_AXEMAN", 7, 4);
    for (u, is_hero) in [(wild, true), (hero, true), (world_unit, false)] {
        g.unit_set_has_promotion(u, hero_promotion, is_hero);
    }
    // Out of sight.
    let hidden = unit(&mut g, THEM, "UNIT_AXEMAN", 0, 0);
    g.unit_set_has_promotion(hidden, hero_promotion, true);
    g.team_meet(t0, t1, false);
    let spell = learn(&mut g, US, "SPELL_SEAL_OF_BINDING");
    assert_eq!(g.unit_spell_targets(caster, spell), vec![SpellTarget::Unit(wild)], "at peace: the barbarians' alone");
    g.team_declare_war(t0, t1, false, None);
    let targets = g.unit_spell_targets(caster, spell);
    for u in [wild, hero, world_unit] {
        assert!(targets.contains(&SpellTarget::Unit(u)));
    }
    assert_eq!(targets.len(), 3, "not a plain unit, nor one out of sight");
    let any = learn(&mut g, THEM, "SPELL_MAMMONS_BARGAIN");
    assert!(g.unit_can_move(hero) && g.unit_can_attack(hero) && g.unit_can_cast(hero, any, false));

    let gold = g.players[US].gold;
    assert!(g.unit_can_cast_at(caster, spell, SpellTarget::Unit(hero)));
    g.unit_cast_at(caster, spell, SpellTarget::Unit(hero));
    for turn in 1..=19 {
        g.unit_do_turn(hero);
        assert!(!g.unit_can_move(hero) && !g.unit_can_attack(hero) && !g.unit_can_cast(hero, any, false), "its turn {turn}");
        assert!(g.unit_can_defend(hero, None), "it still defends");
    }
    g.unit_do_turn(hero);
    assert!(g.unit_can_move(hero) && g.unit_can_attack(hero) && g.unit_can_cast(hero, any, false), "free on its 20th");
    for u in [wild, world_unit, plain, hidden] {
        assert_eq!(g.unit_get_immobile_timer(u), 0, "one unit only");
    }
    assert_eq!(g.players[US].gold, gold);
    has_cast_in_place(&g, caster, plot(&g, 6, 5));
    assert!(g.player_cast_once(US, spell));
    g.unit_do_turn(caster);
    assert!(!g.unit_can_cast_at(caster, spell, SpellTarget::Unit(wild)), "once a game");
}
