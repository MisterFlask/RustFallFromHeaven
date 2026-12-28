//! Fixed mana spheres: generation, land mana (no node to build), discoveries and Dispel Magic.

use ffh_core::mana::{is_mana, mana_nodes};
use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::unit::order_refusal::ImprovementRefusal;
use ffh_core::{Game, GameSetup, PlayerId};
use ffh_data::*;

fn generated(seed: u32) -> Game {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", seed));
    g.map_script = std::sync::Arc::new(FractalMapScript::default());
    g.game_init();
    g
}

/// A 12x10 grassland with player 0's city at (5, 5) and no unit; no technology granted.
fn bare_world() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.map_script = std::sync::Arc::new(FractalMapScript::default());
    g.game_init();
    for u in g.units.iter().map(|(u, _)| u).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    g.map = Map::new(g.d, &MapInitData { grid_w: 12, grid_h: 10, ..Default::default() }, g.num_players(), g.num_teams());
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, g.d.t::<TerrainType>("TERRAIN_GRASS"), false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let c = g.player_init_city(PlayerId(0), 5, 5, true, true);
    // A palace gives its civilization's mana (free bonuses): cleared, so the counts below are
    // the land's alone whatever the civilization.
    for b in g.d.bonuses.keys() {
        let free = g.cities[c].free_bonus[b];
        if free != 0 && is_mana(g.d, b) {
            g.city_change_free_bonus(c, b, -free);
        }
    }
    g
}

/// `bare_world` with every technology granted to player 0's team.
fn world() -> Game {
    let mut g = bare_world();
    let team = g.players[PlayerId(0)].team;
    for t in g.d.techs.keys() {
        if !g.d.techs[t].disable {
            g.team_set_has_tech(team, t, true, Some(PlayerId(0)), false, false);
        }
    }
    g
}

fn tech(g: &Game, name: &str) -> TechType {
    g.d.t::<TechType>(name)
}

fn learn(g: &mut Game, p: PlayerId, t: TechType) {
    let team = g.players[p].team;
    g.team_set_has_tech(team, t, true, Some(p), false, false);
}

fn learn_named(g: &mut Game, p: PlayerId, name: &str) {
    let t = tech(g, name);
    learn(g, p, t);
}

/// A plot of player 0's next to its city, owned by it.
fn owned_plot(g: &Game, x: i32, y: i32) -> ffh_core::PlotIdx {
    let q = g.map.plot_xy(x, y).unwrap();
    assert_eq!(g.map.plots[q].owner, Some(PlayerId(0)), "the plot ({x}, {y}) is player 0's");
    assert!(g.map.plots[q].route_type.is_none() && g.map.plots[q].improvement_type.is_none());
    q
}

/// The harness invariant, here: every player's land mana tally equals a recount of its plots.
fn assert_tally(g: &Game) {
    for p in g.player_ids() {
        for b in g.d.bonuses.keys() {
            let want = g.map.plot_ids().filter(|&q| g.map.plots[q].owner == Some(p) && g.plot_land_mana(q) == Some(b)).count() as i32;
            assert_eq!(g.players[p].land_mana[b], want, "player {}'s land mana of {}", p.0, g.d.bonuses[b].base.type_);
        }
    }
}

#[test]
fn generated_mana_is_typed_and_unimproved() {
    for seed in [1, 7, 21] {
        let g = generated(seed);
        let nodes = mana_nodes(g.d);
        let raw = g.d.t::<BonusType>("BONUS_MANA");
        assert_eq!(g.map.num_bonus[raw], 0);
        for q in g.map.plot_ids() {
            assert_ne!(g.map.plots[q].bonus_type, Some(raw));
            if let Some(b) = g.map.plots[q].bonus_type.filter(|&b| is_mana(g.d, b)) {
                assert!(nodes.iter().any(|&(mana, _)| mana == b) || b == g.d.t::<BonusType>("BONUS_MANA_ICE"));
                if let Some(i) = g.map.plots[q].improvement_type {
                    assert!(!nodes.iter().any(|&(_, node)| node == i), "ordinary resources start unimproved");
                }
            }
        }
        assert_tally(&g);
    }
    let (a, b) = (generated(7), generated(7));
    assert!(a.map.plot_ids().all(|q| a.map.plots[q].bonus_type == b.map.plots[q].bonus_type));
}

/// The Arcane trait's commerce: on every tile of its player with mana, with no technology and no
/// node; nobody else's, and on no other resource's.
#[test]
fn arcane_mana_tiles_give_commerce() {
    let mut g = bare_world();
    let (d, p) = (g.d, PlayerId(0));
    let arcane = d.t::<TraitType>("TRAIT_ARCANE");
    g.player_set_has_trait(p, arcane, false);
    let (mana, plain) = (owned_plot(&g, 6, 5), owned_plot(&g, 4, 5));
    let gold = d.t::<BonusType>("BONUS_GOLD");
    g.plot_set_bonus_type(mana, Some(d.t::<BonusType>("BONUS_MANA_AIR")));
    g.plot_set_bonus_type(plain, Some(gold));
    let commerce = |g: &Game| [mana, plain].map(|q| g.map.plots[q].yields[YieldType::YIELD_COMMERCE.idx()]);
    let before = commerce(&g);
    g.player_set_has_trait(p, arcane, true);
    assert_eq!(commerce(&g), [before[0] + 4, before[1]]);
    // Its mana still waits for its technology.
    assert_eq!(g.plot_land_mana(mana), None);
    // Mana found later, and mana lost.
    g.plot_set_bonus_type(mana, None);
    assert_eq!(commerce(&g)[0], before[0]);
    g.plot_set_bonus_type(mana, Some(d.t::<BonusType>("BONUS_MANA_LIFE")));
    assert_eq!(commerce(&g)[0], before[0] + 4);
    g.player_set_has_trait(p, arcane, false);
    assert_eq!(commerce(&g), before);
}

#[test]
fn every_sphere_has_its_technology() {
    let d = ffh_data::global();
    let want = [
        ("AIR", "TECH_ELEMENTALISM"),
        ("EARTH", "TECH_ELEMENTALISM"),
        ("FIRE", "TECH_ELEMENTALISM"),
        ("WATER", "TECH_ELEMENTALISM"),
        ("BODY", "TECH_ALTERATION"),
        ("ENCHANTMENT", "TECH_ALTERATION"),
        ("NATURE", "TECH_ALTERATION"),
        ("CHAOS", "TECH_NECROMANCY"),
        ("DEATH", "TECH_NECROMANCY"),
        ("ENTROPY", "TECH_NECROMANCY"),
        ("SHADOW", "TECH_NECROMANCY"),
        ("LAW", "TECH_DIVINATION"),
        ("LIFE", "TECH_DIVINATION"),
        ("MIND", "TECH_DIVINATION"),
        ("SPIRIT", "TECH_DIVINATION"),
        ("SUN", "TECH_DIVINATION"),
        ("METAMAGIC", "TECH_SORCERY"),
    ];
    let nodes = mana_nodes(d);
    assert_eq!(nodes.len(), 17);
    for (sphere, t) in want {
        let bonus = d.t::<BonusType>(&format!("BONUS_MANA_{sphere}"));
        assert_eq!(d.bonuses[bonus].tech_free, Some(d.t::<TechType>(t)), "{sphere}");
        let node = d.t::<ImprovementType>(&format!("IMPROVEMENT_MANA_{sphere}"));
        assert!(nodes.contains(&(bonus, node)), "{sphere}'s node");
        assert!(d.improvements[node].permanent, "{sphere}'s node is permanent");
        assert!(d.improvements[node].bonus_convert.is_none());
    }
    for &(bonus, _) in &nodes {
        assert!(d.bonuses[bonus].tech_free.is_some());
    }
    for none in ["BONUS_MANA", "BONUS_MANA_ICE"] {
        assert!(d.bonuses[d.t::<BonusType>(none)].tech_free.is_none(), "{none}");
    }
    assert!(d.bonuses.keys().filter(|&b| d.bonuses[b].tech_free.is_some()).all(|b| nodes.iter().any(|&(m, _)| m == b)));
}

#[test]
fn no_unit_builds_a_node() {
    let d = ffh_data::global();
    let nodes = mana_nodes(d);
    let node_builds: Vec<BuildType> =
        d.builds.keys().filter(|&b| d.builds[b].improvement.is_some_and(|i| nodes.iter().any(|&(_, n)| n == i))).collect();
    assert!(node_builds.is_empty(), "builds that make a node: {node_builds:?}");
    assert!(d.ty::<BuildType>("BUILD_MANA_LIFE").is_none());
    for u in d.units.keys() {
        for b in d.builds.keys() {
            if d.units[u].builds[b] {
                let imp = d.builds[b].improvement;
                assert!(!imp.is_some_and(|i| nodes.iter().any(|&(_, n)| n == i)), "{} builds a node", d.units[u].base.type_);
            }
        }
    }
}

#[test]
fn a_sphere_counts_unimproved_from_its_technology_for_the_plots_owner() {
    let mut g = bare_world();
    let d = g.d;
    let (p, o) = (PlayerId(0), PlayerId(1));
    let air = d.t::<BonusType>("BONUS_MANA_AIR");
    let elementalism = tech(&g, "TECH_ELEMENTALISM");
    let team = g.players[p].team;
    assert!(!g.team_is_has_tech(team, Some(elementalism)));
    let q = owned_plot(&g, 6, 5);
    g.plot_set_bonus_type(q, Some(air));
    assert_eq!(g.player_get_num_available_bonuses(p, air), 0, "before the sphere's technology");
    assert_tally(&g);

    learn(&mut g, p, elementalism);
    assert_eq!(g.plot_land_mana(q), Some(air));
    assert_eq!(g.players[p].land_mana[air], 1);
    assert_eq!(g.player_get_num_available_bonuses(p, air), 1, "no route, no improvement");
    assert!(g.player_has_bonus(p, air));
    assert_tally(&g);

    // The tally and the count survive a save.
    let saved = Game::load(d, &g.save()).unwrap();
    assert_eq!(saved.players[p].land_mana[air], 1);
    assert_eq!(saved.player_get_num_available_bonuses(p, air), 1);
    assert_tally(&saved);

    // No owner: no mana.
    g.plot_set_owner(q, None, false, true);
    assert_eq!(g.player_get_num_available_bonuses(p, air), 0);
    assert_eq!(g.players[p].land_mana[air], 0);
    assert_tally(&g);

    // Another owner: its mana, once its team knows the technology.
    g.player_init_city(o, 1, 1, true, true);
    g.plot_set_owner(q, Some(o), false, true);
    assert_eq!(g.player_get_num_available_bonuses(p, air), 0);
    assert_eq!(g.players[o].land_mana[air], 0);
    assert_tally(&g);
    learn(&mut g, o, elementalism);
    assert_eq!(g.players[o].land_mana[air], 1);
    assert_eq!(g.player_get_num_available_bonuses(o, air), 1);
    assert_eq!(g.player_get_num_available_bonuses(p, air), 0);
    assert_tally(&g);

    // Back to the first owner.
    g.plot_set_owner(q, Some(p), false, true);
    assert_eq!(g.player_get_num_available_bonuses(p, air), 1);
    assert_eq!(g.player_get_num_available_bonuses(o, air), 0);
    assert_tally(&g);
}

#[test]
fn fire_and_death_also_need_knowledge_of_the_ether() {
    let mut g = bare_world();
    let d = g.d;
    let p = PlayerId(0);
    let ether = tech(&g, "TECH_KNOWLEDGE_OF_THE_ETHER");
    let team = g.players[p].team;
    assert!(!g.team_is_has_tech(team, Some(ether)));
    let fire = d.t::<BonusType>("BONUS_MANA_FIRE");
    let death = d.t::<BonusType>("BONUS_MANA_DEATH");
    let (qf, qd) = (owned_plot(&g, 6, 5), owned_plot(&g, 4, 5));
    g.plot_set_bonus_type(qf, Some(fire));
    g.plot_set_bonus_type(qd, Some(death));
    learn_named(&mut g, p, "TECH_ELEMENTALISM");
    learn_named(&mut g, p, "TECH_NECROMANCY");
    assert_eq!(g.player_get_num_available_bonuses(p, fire), 0, "the sphere's technology alone");
    assert_eq!(g.player_get_num_available_bonuses(p, death), 0);
    assert_tally(&g);
    learn(&mut g, p, ether);
    assert_eq!(g.player_get_num_available_bonuses(p, fire), 1);
    assert_eq!(g.player_get_num_available_bonuses(p, death), 1);
    assert_tally(&g);
}

#[test]
fn two_deposits_of_one_sphere_count_two() {
    let mut g = world();
    let d = g.d;
    let p = PlayerId(0);
    let earth = d.t::<BonusType>("BONUS_MANA_EARTH");
    let (a, b) = (owned_plot(&g, 6, 5), owned_plot(&g, 4, 5));
    g.plot_set_bonus_type(a, Some(earth));
    assert_eq!(g.player_get_num_available_bonuses(p, earth), 1);
    g.plot_set_bonus_type(b, Some(earth));
    assert_eq!(g.players[p].land_mana[earth], 2);
    assert_eq!(g.player_get_num_available_bonuses(p, earth), 2);
    assert_tally(&g);
    g.plot_set_bonus_type(a, None);
    assert_eq!(g.player_get_num_available_bonuses(p, earth), 1);
    assert_tally(&g);
}

#[test]
fn a_mana_plot_takes_no_worker_improvement_but_takes_a_route() {
    let mut g = world();
    let d = g.d;
    let p = PlayerId(0);
    let team = g.players[p].team;
    let air = d.t::<BonusType>("BONUS_MANA_AIR");
    let q = owned_plot(&g, 6, 5);
    g.plot_set_bonus_type(q, Some(air));
    for name in ["IMPROVEMENT_FARM", "IMPROVEMENT_MINE", "IMPROVEMENT_COTTAGE"] {
        let imp = d.t::<ImprovementType>(name);
        assert!(!g.plot_can_have_improvement(q, imp, Some(team), false), "{name}");
        assert_eq!(g.plot_improvement_refusal(q, imp, Some(team), false), Some(ImprovementRefusal::Mana(air)), "{name}");
    }
    for b in d.builds.keys() {
        if d.builds[b].improvement.is_some() {
            assert!(!g.plot_can_build(q, b, p, false), "{} on a mana plot", d.builds[b].base.type_);
        }
    }
    let node = d.t::<ImprovementType>("IMPROVEMENT_MANA_AIR");
    assert!(g.plot_can_have_improvement(q, node, Some(team), false), "the mana's own node may stand there");
    let road = d.t::<BuildType>("BUILD_ROAD");
    assert!(g.plot_can_build(q, road, p, false), "a route can be built on a mana plot");

    // An improvement already on a plot that later gains mana stays.
    let r = owned_plot(&g, 4, 5);
    let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
    g.plot_set_improvement_type(r, Some(farm));
    g.plot_set_bonus_type(r, Some(air));
    assert_eq!(g.map.plots[r].improvement_type, Some(farm));
    assert_eq!(g.player_get_num_available_bonuses(p, air), 2);
    assert_tally(&g);
}

#[test]
fn a_node_counts_without_the_spheres_technology() {
    let mut g = bare_world();
    let d = g.d;
    let p = PlayerId(0);
    let team = g.players[p].team;
    let water = d.t::<BonusType>("BONUS_MANA_WATER");
    let fire = d.t::<BonusType>("BONUS_MANA_FIRE");
    assert!(!g.team_is_has_tech(team, Some(tech(&g, "TECH_ELEMENTALISM"))));
    let (qw, qf) = (owned_plot(&g, 6, 5), owned_plot(&g, 4, 5));
    g.plot_set_bonus_type(qw, Some(water));
    g.plot_set_improvement_type(qw, Some(d.t::<ImprovementType>("IMPROVEMENT_MANA_WATER")));
    assert_eq!(g.player_get_num_available_bonuses(p, water), 1);
    assert_tally(&g);

    g.plot_set_bonus_type(qf, Some(fire));
    g.plot_set_improvement_type(qf, Some(d.t::<ImprovementType>("IMPROVEMENT_MANA_FIRE")));
    assert_eq!(g.player_get_num_available_bonuses(p, fire), 0, "Fire needs Knowledge of the Ether");
    learn_named(&mut g, p, "TECH_KNOWLEDGE_OF_THE_ETHER");
    assert_eq!(g.player_get_num_available_bonuses(p, fire), 1);
    assert_tally(&g);

    // The node removed: the mana no longer counts without the technology.
    g.plot_set_improvement_type(qw, None);
    assert_eq!(g.player_get_num_available_bonuses(p, water), 0);
    assert_tally(&g);
}

#[test]
fn a_deposit_with_its_technology_node_and_road_counts_once() {
    let mut g = world();
    let d = g.d;
    let p = PlayerId(0);
    let life = d.t::<BonusType>("BONUS_MANA_LIFE");
    let q = owned_plot(&g, 6, 5);
    g.plot_set_bonus_type(q, Some(life));
    assert_eq!(g.player_get_num_available_bonuses(p, life), 1);
    g.plot_set_improvement_type(q, Some(d.t::<ImprovementType>("IMPROVEMENT_MANA_LIFE")));
    assert_eq!(g.player_get_num_available_bonuses(p, life), 1);
    g.plot_set_route_type(q, Some(d.t::<RouteType>("ROUTE_ROAD")), true);
    let city = g.players[p].cities[0];
    assert_eq!(g.plot_get_plot_group(q, p), g.plot_get_plot_group(g.city_plot(city), p), "the road joins the capital");
    assert_eq!(g.player_get_num_available_bonuses(p, life), 1, "counted once");
    assert_eq!(g.players[p].land_mana[life], 1);
    assert_tally(&g);
}

#[test]
fn the_mana_moves_with_the_capital() {
    let mut g = world();
    let d = g.d;
    let p = PlayerId(0);
    let mind = d.t::<BonusType>("BONUS_MANA_MIND");
    let q = owned_plot(&g, 6, 5);
    g.plot_set_bonus_type(q, Some(mind));
    assert_eq!(g.player_get_num_available_bonuses(p, mind), 1);
    let first = g.players[p].cities[0];
    let second = g.player_init_city(p, 1, 1, true, true);
    let (pa, pb) = (g.city_plot(first), g.city_plot(second));
    assert_ne!(g.plot_get_plot_group(pa, p), g.plot_get_plot_group(pb, p), "the two cities are in different plot groups");
    assert_eq!(g.player_get_capital_city(p), Some(first));

    g.player_set_capital_city(p, Some(second));
    assert_eq!(g.player_get_capital_city(p), Some(second));
    assert_eq!(g.player_get_num_available_bonuses(p, mind), 1);
    assert!(g.city_has_bonus(second, mind));
    assert!(!g.city_has_bonus(first, mind), "the old capital's plot group no longer has it");
    assert_tally(&g);

    let r = owned_plot(&g, 4, 5);
    g.plot_set_bonus_type(r, Some(mind));
    assert_eq!(g.player_get_num_available_bonuses(p, mind), 2);
    assert_tally(&g);

    g.player_set_capital_city(p, Some(first));
    assert_eq!(g.player_get_num_available_bonuses(p, mind), 2);
    assert!(!g.city_has_bonus(second, mind));
    assert_tally(&g);
}

#[test]
fn discoveries_are_random_typed_resources_and_do_not_reroll_existing_nodes() {
    let mut g = world();
    let raw = g.d.t::<BonusType>("BONUS_MANA");
    let plots: Vec<_> = g.map.plot_ids().filter(|&q| g.map.plots[q].plot_city.is_none()).collect();
    let mut types = std::collections::BTreeSet::new();
    for &q in &plots {
        g.plot_set_bonus_type(q, Some(raw));
        let b = g.map.plots[q].bonus_type.unwrap();
        assert!(is_mana(g.d, b));
        types.insert(b);
        g.plot_set_bonus_type(q, Some(raw));
        assert_eq!(g.map.plots[q].bonus_type, Some(b));
    }
    assert!(types.len() > 1, "new nodes draw different spheres");
    assert_tally(&g);
    let saved = Game::load(g.d, &g.save()).unwrap();
    assert!(plots.iter().all(|&q| saved.map.plots[q].bonus_type == g.map.plots[q].bonus_type));
    assert_tally(&saved);
}

#[test]
fn dispel_removes_unit_promotions_without_resetting_mana() {
    let mut g = world();
    let d = g.d;
    let p = PlayerId(0);
    let q = g.map.plot_xy(6, 5).unwrap();
    let earth = d.t::<BonusType>("BONUS_MANA_EARTH");
    let node = d.t::<ImprovementType>("IMPROVEMENT_MANA_EARTH");
    g.plot_set_bonus_type(q, Some(earth));
    g.plot_set_improvement_type(q, Some(node));
    let mage = g.player_init_unit(p, d.t::<UnitType>("UNIT_MAGE"), 6, 5, None, None);
    g.unit_set_has_promotion(mage, d.t::<PromotionType>("PROMOTION_METAMAGIC2"), true);
    let spell = d.t::<SpellType>("SPELL_DISPEL_MAGIC");
    assert!(!g.unit_can_cast(mage, spell, false), "a mana node alone is not a Dispel target");
    let withered = d.t::<PromotionType>("PROMOTION_WITHERED");
    let warrior = g.player_init_unit(p, d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, None, None);
    g.unit_set_has_promotion(warrior, withered, true);
    assert!(g.unit_can_cast(mage, spell, false));
    g.unit_cast(mage, spell);
    assert!(!g.units[warrior].has_promotion[withered]);
    assert_eq!(g.map.plots[q].bonus_type, Some(earth));
    assert_eq!(g.map.plots[q].improvement_type, Some(node));
    assert!(d.ty::<SpellType>("SPELL_MANA_GRAFT").is_none());
    assert!(d.ty::<TechType>("TECH_CARD_MANA_GRAFTING").is_none());
}
