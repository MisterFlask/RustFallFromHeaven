//! Wellspring, Ardor, Arena Battle, Blaze, both Call Blizzards, Call Form, Consume Soul, both
//! Convert Cities, and the Bear's Create Den.

use ffh_core::ffh::spell_unmet::SpellUnmet;
use ffh_core::ffh::world_ritual_spells::small::wellspring_choice;
use ffh_core::structs::SpellTarget;
use ffh_core::unit::{NoEffect, SpellRefusal};
use ffh_core::{CityId, Game, PlayerId, PlotIdx, UnitId};
use ffh_data::*;

use crate::world::{world, US};

const THEM: PlayerId = PlayerId(1);

fn at(g: &Game, x: i32, y: i32) -> PlotIdx {
    g.map.plot_xy(x, y).expect("a plot of the map")
}

fn unit(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    g.player_init_unit(p, t, x, y, None, None)
}

fn refusal(g: &Game, u: UnitId, spell: &str) -> Option<SpellRefusal> {
    g.unit_cast_refusal(u, g.d.t::<SpellType>(spell), false)
}

/// `u` can cast `spell`, and does; the cast is its one of the turn, and takes no movement and no gold.
fn cast(g: &mut Game, u: UnitId, spell: &str) {
    let s = g.d.t::<SpellType>(spell);
    assert_eq!(g.unit_cast_refusal(u, s, false), None, "{spell}");
    let (moves, gold) = (g.units[u].moves, g.players[US].gold);
    g.unit_cast(u, s);
    assert_eq!(g.players[US].gold, gold, "{spell} is free");
    if g.units.contains(u) {
        assert!(g.units[u].has_casted, "{spell}: the turn's cast");
        assert_eq!(g.units[u].moves, moves, "{spell} takes no movement");
    }
}

/// `u` is gone, or goes with the next delayed deaths.
fn gone(g: &mut Game, u: UnitId) -> bool {
    if g.units.contains(u) {
        g.unit_do_delayed_death(u);
    }
    !g.units.contains(u)
}

/// The living units of `p` of type `name`.
fn units_of(g: &Game, p: PlayerId, name: &str) -> Vec<UnitId> {
    let t = g.d.t::<UnitType>(name);
    g.players[p].units.iter().copied().filter(|&u| g.units[u].unit_type == t && !g.units[u].death_delay).collect()
}

fn build(g: &mut Game, c: CityId, building: &str) {
    let b = g.d.t::<BuildingType>(building);
    g.city_set_num_real_building(c, b, 1);
}

/// What `world_ritual_spells/small/tests.rs` does not look at: the mana counts at once, without
/// the technology of its sphere.
#[test]
fn a_wellspring_counts_without_the_spheres_technology() {
    let (mut g, c) = world("CIVILIZATION_AMURITES");
    let d = g.d;
    let s = d.t::<SpellType>("SPELL_WELLSPRING");
    let fire = d.t::<BonusType>("BONUS_MANA_FIRE");
    let q = at(&g, 6, 5);
    assert_eq!(g.map.plots[q].owner, Some(US));
    let target = SpellTarget::Choice(wellspring_choice(d, q, fire));
    assert!(!g.player_place(US, s, target), "no ritual completed");
    assert_eq!(g.map.plots[q].bonus_type, None);
    g.player_grant_world_ritual_pending(US).expect("the Amurites' ritual");
    let team = g.players[US].team;
    // (The ritual needs Knowledge of the Ether, as fire mana does.)
    let ether = d.t::<TechType>("TECH_KNOWLEDGE_OF_THE_ETHER");
    g.team_set_has_tech(team, ether, true, Some(US), false, false);
    let tech = d.bonuses[fire].tech_free.expect("the sphere's technology");
    assert!(!g.team_is_has_tech(team, Some(tech)));
    let before = g.player_get_num_available_bonuses(US, fire);
    let (gold, cities) = (g.players[US].gold, g.players[US].cities.clone());
    assert!(g.player_place(US, s, target));
    assert_eq!(g.map.plots[q].bonus_type, Some(fire));
    assert_eq!(g.map.plots[q].improvement_type, Some(d.t::<ImprovementType>("IMPROVEMENT_MANA_FIRE")));
    assert_eq!(g.player_get_num_available_bonuses(US, fire), before + 1);
    assert_eq!((g.players[US].gold, &g.players[US].cities), (gold, &cities));
    assert_eq!(cities, [c]);
}

/// Puts the Grigori's ritual in `c`'s queue and completes it, as a turn's production would.
fn complete_ardor(g: &mut Game, c: CityId) {
    let ritual = g.d.t::<ProjectType>("PROJECT_RITUAL_ARDOR");
    assert!(g.city_can_create(c, ritual, false, false));
    g.city_push_order(c, OrderType::ORDER_CREATE, ritual.idx() as i32, -1, false, false, false, false);
    let missing = g.city_production_needed(c) - g.city_production(c);
    g.city_add_turn_production(c, missing);
    g.city_pop_order(c, 0, true, false);
}

/// Ardor waits for the first Great Person, then sets the count to 0: the next one costs what the
/// first did.
#[test]
fn ardor_resets_the_great_people() {
    let (mut g, c) = world("CIVILIZATION_GRIGORI");
    let d = g.d;
    let ritual = d.t::<ProjectType>("PROJECT_RITUAL_ARDOR");
    let warrior = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let prophet = d.t::<UnitType>("UNIT_PROPHET");
    let first = g.player_great_people_threshold(US, false);
    complete_ardor(&mut g, c);
    assert!(g.player_world_ritual_pending(US, ritual), "no Great Person yet: it waits");
    assert_eq!(refusal(&g, warrior, "SPELL_ARDOR"), Some(SpellRefusal::Requirement(SpellUnmet::NoGreatPersonYet)));
    assert!(!g.player_fire_world_spell(US, Some(c)));
    assert!(!g.units[warrior].has_casted);
    for _ in 0..2 {
        g.player_create_great_people(US, prophet, true, false, 5, 5);
    }
    assert_eq!(g.players[US].great_people_created, 2);
    assert!(g.player_great_people_threshold(US, false) > first);
    let (gold, units, theirs) = (g.players[US].gold, g.players[US].units.clone(), g.player_great_people_threshold(THEM, false));
    assert!(g.player_fire_world_spell(US, None));
    assert_eq!(g.players[US].great_people_created, 0);
    assert_eq!(g.player_great_people_threshold(US, false), first);
    assert!(!g.player_world_ritual_pending(US, ritual), "the completion is spent");
    assert_eq!(g.players[US].world_spell_casts, 1);
    assert_eq!((g.players[US].gold, &g.players[US].units), (gold, &units));
    assert_eq!(g.player_great_people_threshold(THEM, false), theirs);
    // With a Great Person born, the completion itself brings it.
    g.player_create_great_people(US, prophet, true, false, 5, 5);
    complete_ardor(&mut g, c);
    assert_eq!((g.players[US].great_people_created, g.players[US].world_spell_casts), (0, 2));
    assert_eq!(g.player_great_people_threshold(US, false), first);
}

/// Arena Battle: the unit dies, or comes out with 1 to 6 experience and 25% damage, a Slave as a
/// Warrior; the city is happier for 3 turns either way.
#[test]
fn arena_battle_kills_or_teaches() {
    let (mut g, c) = world("CIVILIZATION_BALSERAPHS");
    let d = g.d;
    let bystander = unit(&mut g, US, "UNIT_AXEMAN", 5, 5);
    let scout = unit(&mut g, US, "UNIT_SCOUT", 5, 5);
    let arena = d.t::<BuildingType>("BUILDING_ARENA");
    assert_eq!(refusal(&g, scout, "SPELL_ARENA_BATTLE"), Some(SpellRefusal::Building(arena)));
    build(&mut g, c, "BUILDING_ARENA");
    let adept = unit(&mut g, US, "UNIT_ADEPT", 5, 5);
    assert!(matches!(refusal(&g, adept, "SPELL_ARENA_BATTLE"), Some(SpellRefusal::Requirement(SpellUnmet::OnlyCombatOrClass(..)))));
    let slave_class = d.t::<UnitClassType>("UNITCLASS_SLAVE");
    for name in ["UNIT_WARRIOR", "UNIT_SCOUT", "UNIT_SLAVE"] {
        let (mut died, mut lived) = (0, 0);
        while (died == 0 || lived == 0) && died + lived < 40 {
            // One fresh and one badly hurt before.
            let u = unit(&mut g, US, name, 5, 5);
            let slave = g.unit_get_unit_class_type(u) == slave_class;
            g.unit_set_damage(u, if (died + lived) % 2 == 0 { 0 } else { 60 }, None);
            let (xp, moves) = (g.units[u].experience, g.units[u].moves);
            let before = g.players[US].units.clone();
            g.cities[c].happiness_timer = 0;
            let content = g.city_happy_level(c);
            cast(&mut g, u, "SPELL_ARENA_BATTLE");
            assert_eq!(g.cities[c].happiness_timer, 3, "{name}");
            let happy = g.city_happy_level(c);
            g.cities[c].happiness_timer = 0;
            assert_eq!(happy, g.city_happy_level(c) + 1, "{name}");
            assert!(happy > content);
            let new: Vec<UnitId> = g.players[US].units.iter().copied().filter(|w| !before.contains(w)).collect();
            let survivor = if slave { new.first().copied() } else { Some(u).filter(|&u| !g.units[u].death_delay) };
            assert_eq!(new.len(), usize::from(slave && survivor.is_some()), "{name}");
            if slave {
                assert!(g.units[u].death_delay, "the Slave is gone either way");
            }
            let Some(w) = survivor else {
                assert!(gone(&mut g, u));
                died += 1;
                continue;
            };
            lived += 1;
            let gained = g.units[w].experience - xp;
            assert!((1..=6).contains(&gained), "{name}: {gained}");
            assert_eq!(g.units[w].damage, 25, "{name}");
            assert_eq!(g.units[w].moves, moves);
            assert_eq!(g.unit_plot(w), g.city_plot(c));
            if slave {
                assert_eq!(g.units[w].unit_type, d.t::<UnitType>("UNIT_WARRIOR"));
                assert!(gone(&mut g, u));
            }
            assert_eq!(refusal(&g, w, "SPELL_ARENA_BATTLE"), Some(SpellRefusal::HasCast), "{name}: once a turn");
            g.unit_kill(w, false, None);
        }
        assert!(died > 0 && lived > 0, "{name}: {died} died, {lived} lived");
    }
    let b = &g.units[bystander];
    assert_eq!((b.damage, b.experience, b.has_casted), (0, 0, false), "no other unit fights");
    // Three turns, no more.
    g.cities[c].happiness_timer = 3;
    for left in [2, 1, 0] {
        g.city_do_turn(c);
        assert_eq!(g.cities[c].happiness_timer, left);
    }
}

/// Blaze puts Smoke, the fire's start, on every tile its help names, and on no other.
#[test]
fn blaze_burns_the_casters_tile() {
    let (mut g, _) = world("CIVILIZATION_SHEAIM");
    let d = g.d;
    let (q, beside) = (at(&g, 9, 5), at(&g, 10, 5));
    let adept = unit(&mut g, US, "UNIT_ADEPT", 9, 5);
    let smoke = d.t::<ImprovementType>("IMPROVEMENT_SMOKE");
    let fire1 = d.t::<PromotionType>("PROMOTION_FIRE1");
    let forest = d.t::<FeatureType>("FEATURE_FOREST");
    g.plot_set_feature_type(beside, Some(forest));
    g.plot_set_feature_type(q, Some(forest));
    assert_eq!(refusal(&g, adept, "SPELL_BLAZE"), Some(SpellRefusal::Promotion(fire1)));
    g.unit_set_has_promotion(adept, fire1, true);
    let nothing = Some(SpellRefusal::NoEffect(NoEffect::Improvement(smoke)));
    for (terrain, feature, burns) in [
        ("TERRAIN_GRASS", "FEATURE_FOREST", true),
        ("TERRAIN_GRASS", "FEATURE_FOREST_NEW", true),
        ("TERRAIN_PLAINS", "FEATURE_FOREST_BURNT", true),
        ("TERRAIN_GRASS", "FEATURE_FOREST_ANCIENT", true),
        ("TERRAIN_GRASS", "FEATURE_JUNGLE", true),
        ("TERRAIN_DESERT", "FEATURE_SCRUB", true),
        ("TERRAIN_DESERT", "FEATURE_FLOOD_PLAINS", true),
        ("TERRAIN_BURNING_SANDS", "FEATURE_OBSIDIAN_PLAINS", true),
        ("TERRAIN_TUNDRA", "FEATURE_FOREST", true),
        ("TERRAIN_TUNDRA", "FEATURE_FOREST_NEW", false),
        ("TERRAIN_TUNDRA", "FEATURE_FOREST_BURNT", false),
        ("TERRAIN_TUNDRA", "FEATURE_FOREST_ANCIENT", false),
        ("TERRAIN_DESERT", "FEATURE_OASIS", false),
        // In flames already (F1934).
        ("TERRAIN_GRASS", "FEATURE_FLAMES", false),
    ] {
        let (t, f) = (d.t::<TerrainType>(terrain), d.t::<FeatureType>(feature));
        g.plot_set_improvement_type(q, None);
        g.plot_set_feature_type(q, None);
        g.plot_set_terrain_type(q, t, false);
        g.units[adept].has_casted = false;
        assert_eq!(refusal(&g, adept, "SPELL_BLAZE"), nothing, "{terrain}: nothing to burn");
        g.plot_set_feature_type(q, Some(f));
        if !burns {
            assert_eq!(refusal(&g, adept, "SPELL_BLAZE"), nothing, "{feature} on {terrain}");
            continue;
        }
        cast(&mut g, adept, "SPELL_BLAZE");
        let plot = &g.map.plots[q];
        assert_eq!((plot.improvement_type, plot.feature_type, plot.terrain_type), (Some(smoke), Some(f), Some(t)), "{feature} on {terrain}");
        assert_eq!(g.units[adept].damage, 0);
        assert_eq!(refusal(&g, adept, "SPELL_BLAZE"), Some(SpellRefusal::HasCast));
    }
    assert_eq!(g.map.plots[beside].improvement_type, None, "the caster's tile alone");
    // Neither over an improvement nor over mana.
    g.units[adept].has_casted = false;
    g.plot_set_improvement_type(q, None);
    g.plot_set_feature_type(q, None);
    g.plot_set_terrain_type(q, d.t::<TerrainType>("TERRAIN_GRASS"), false);
    g.plot_set_feature_type(q, Some(forest));
    g.plot_set_improvement_type(q, Some(d.t::<ImprovementType>("IMPROVEMENT_FARM")));
    assert_eq!(refusal(&g, adept, "SPELL_BLAZE"), nothing);
    g.plot_set_improvement_type(q, None);
    assert_eq!(refusal(&g, adept, "SPELL_BLAZE"), None);
    g.plot_set_bonus_type(q, Some(d.t::<BonusType>("BONUS_MANA_FIRE")));
    assert_eq!(refusal(&g, adept, "SPELL_BLAZE"), nothing);
}

/// Both Call Blizzards: the storm moves onto the caster's tile, freezes it and takes its feature;
/// it hurts who enters it without Winterborn.
#[test]
fn call_blizzard_moves_the_storm_onto_the_caster() {
    for (priest, spell) in [("UNIT_PRIEST_OF_WINTER", "SPELL_CALL_BLIZZARD"), ("UNIT_HIGH_PRIEST_OF_WINTER", "SPELL_CALL_BLIZZARD_HIGH_PRIEST")] {
        let (mut g, _) = world("CIVILIZATION_ILLIANS");
        let d = g.d;
        let blizzard = d.t::<FeatureType>("FEATURE_BLIZZARD");
        let [forest, ancient] = ["FEATURE_FOREST", "FEATURE_FOREST_ANCIENT"].map(|f| d.t::<FeatureType>(f));
        let grass = d.t::<TerrainType>("TERRAIN_GRASS");
        let (q, from, far) = (at(&g, 8, 5), at(&g, 9, 5), at(&g, 10, 5));
        let u = unit(&mut g, US, priest, 8, 5);
        let warrior = unit(&mut g, US, "UNIT_WARRIOR", 8, 7);
        assert!(matches!(refusal(&g, warrior, spell), Some(SpellRefusal::UnitClass(_))));
        for (before, after) in [
            ("TERRAIN_GRASS", "TERRAIN_TUNDRA"),
            ("TERRAIN_PLAINS", "TERRAIN_TUNDRA"),
            ("TERRAIN_DESERT", "TERRAIN_TUNDRA"),
            ("TERRAIN_TUNDRA", "TERRAIN_TUNDRA"),
            ("TERRAIN_SNOW", "TERRAIN_SNOW"),
            ("TERRAIN_MARSH", "TERRAIN_MARSH"),
        ] {
            g.units[u].has_casted = false;
            g.plot_set_feature_type(q, None);
            g.plot_set_terrain_type(q, d.t::<TerrainType>(before), false);
            g.plot_set_feature_type(from, None);
            g.plot_set_feature_type(far, Some(blizzard));
            let none_near = Some(SpellRefusal::Requirement(SpellUnmet::NoFeatureWithin(blizzard, 1)));
            assert_eq!(refusal(&g, u, spell), none_near, "two tiles away");
            g.plot_set_feature_type(far, None);
            g.plot_set_feature_type(from, Some(blizzard));
            g.plot_set_feature_type(q, Some(ancient));
            assert_eq!(refusal(&g, u, spell), Some(SpellRefusal::Requirement(SpellUnmet::FeatureHere(ancient))));
            g.plot_set_feature_type(q, Some(forest));
            cast(&mut g, u, spell);
            assert_eq!(g.map.plots[q].feature_type, Some(blizzard), "{before}: the forest is gone");
            assert_eq!(g.map.plots[q].terrain_type, Some(d.t::<TerrainType>(after)), "{before}");
            assert_eq!((g.map.plots[from].feature_type, g.map.plots[from].terrain_type), (None, Some(grass)), "it left its tile as it was");
            assert_eq!(g.map.plot_ids().filter(|&p| g.map.plots[p].feature_type == Some(blizzard)).count(), 1, "moved, not copied");
            assert_eq!(g.units[u].damage, 0);
        }
        g.units[u].has_casted = false;
        assert_eq!(refusal(&g, u, spell), Some(SpellRefusal::Requirement(SpellUnmet::FeatureHere(blizzard))));
        // Who enters it.
        let winterborn = d.t::<PromotionType>("PROMOTION_WINTERBORN");
        for (born, hurt, most) in [(false, 0, 18), (false, 45, 50), (true, 0, 0)] {
            g.unit_set_has_promotion(warrior, winterborn, born);
            let mut worst = 0;
            for _ in 0..40 {
                g.unit_set_xy(warrior, 8, 7, false);
                g.unit_set_damage(warrior, hurt, None);
                g.unit_set_xy(warrior, 8, 5, false);
                worst = worst.max(g.units[warrior].damage);
                assert!((hurt..=most).contains(&g.units[warrior].damage), "Winterborn {born}: {}", g.units[warrior].damage);
            }
            assert_eq!(worst > hurt, !born);
        }
    }
}

/// Call Form: the Divided Soul comes to its Severed Soul, which is spent.
#[test]
fn call_form_brings_the_divided_soul() {
    let (mut g, _) = world("CIVILIZATION_SIDAR");
    let d = g.d;
    let sever = |g: &mut Game, body: UnitId| -> UnitId {
        let before = units_of(g, US, "UNIT_SEVERED_SOUL");
        cast(g, body, "SPELL_SEVER");
        let new: Vec<UnitId> = units_of(g, US, "UNIT_SEVERED_SOUL").into_iter().filter(|u| !before.contains(u)).collect();
        assert_eq!(new.len(), 1);
        assert_eq!(g.units[new[0]].summoner, Some(body));
        new[0]
    };
    let body = unit(&mut g, US, "UNIT_DIVIDED_SOUL", 8, 5);
    let other = unit(&mut g, US, "UNIT_DIVIDED_SOUL", 8, 5);
    let soul = sever(&mut g, body);
    let cannot = Some(SpellRefusal::Requirement(SpellUnmet::SummonerCannotEnter));
    assert_eq!(refusal(&g, soul, "SPELL_CALL_FORM"), cannot, "it is there already");
    let peak = at(&g, 2, 2);
    g.plot_set_plot_type(peak, PlotType::PLOT_PEAK, false);
    g.unit_set_xy(soul, 2, 2, false);
    assert_eq!(refusal(&g, soul, "SPELL_CALL_FORM"), cannot, "a peak");
    g.unit_set_xy(soul, 2, 7, false);
    let moves = g.units[body].moves;
    cast(&mut g, soul, "SPELL_CALL_FORM");
    assert_eq!((g.units[body].x, g.units[body].y), (2, 7));
    assert_eq!((g.units[body].moves, g.units[body].damage), (moves, 0));
    assert!(!g.units[body].death_delay);
    assert!(gone(&mut g, soul), "the Severed Soul is spent");
    assert!(g.units.contains(body));
    assert_eq!((g.units[other].x, g.units[other].y), (8, 5), "its own body alone");
    // Without its body it calls nobody.
    let soul = sever(&mut g, other);
    g.unit_set_xy(soul, 2, 6, false);
    assert_eq!(g.unit_cast_refusal(soul, d.t::<SpellType>("SPELL_CALL_FORM"), false), None);
    g.unit_kill(other, false, None);
    assert_eq!(refusal(&g, soul, "SPELL_CALL_FORM"), Some(SpellRefusal::Requirement(SpellUnmet::NoSummoner)));
}

/// Consume Soul: a citizen for the turn's cast; it needs a cast to give back and a citizen to spare.
#[test]
fn consume_soul_gives_the_cast_back_for_a_citizen() {
    let (mut g, c) = world("CIVILIZATION_SHEAIM");
    let spell = "SPELL_CONSUME_SOUL";
    g.city_set_population(c, 3);
    let eater = unit(&mut g, US, "UNIT_EATER_OF_DREAMS", 5, 5);
    let mage = unit(&mut g, US, "UNIT_MAGE", 5, 5);
    g.units[mage].has_casted = true;
    assert_eq!(refusal(&g, eater, spell), Some(SpellRefusal::NotCast));
    assert!(matches!(refusal(&g, mage, spell), Some(SpellRefusal::Unit(_))));
    let (moves, gold) = (g.units[eater].moves, g.players[US].gold);
    for left in [2, 1] {
        g.units[eater].has_casted = true;
        assert_eq!(refusal(&g, eater, spell), None);
        g.unit_cast(eater, g.d.t::<SpellType>(spell));
        assert_eq!(g.cities[c].population, left);
        assert!(!g.units[eater].has_casted, "it can cast again");
        assert_eq!((g.units[eater].moves, g.units[eater].damage, g.players[US].gold), (moves, 0, gold));
        assert!(g.units[mage].has_casted, "the caster alone");
    }
    g.units[eater].has_casted = true;
    assert_eq!(refusal(&g, eater, spell), Some(SpellRefusal::Population(1)), "the last citizen stays");
    g.unit_set_xy(eater, 9, 5, false);
    assert!(refusal(&g, eater, spell).is_some(), "in a city only");
}

/// Basium takes the city of the Mercurian Gate, whole, and no other. (Under One City Challenge:
/// `one_city_challenge_bars_a_human_from_converted_cities` in ffh/spells_a.rs.)
#[test]
fn basium_converts_the_city_of_the_gate() {
    let (mut g, ours) = world("CIVILIZATION_MERCURIANS");
    let d = g.d;
    let spell = "SPELL_CONVERT_CITY_BASIUM";
    let capital = g.player_init_city(THEM, 9, 1, true, true);
    let target = g.player_init_city(THEM, 9, 5, true, true);
    g.city_set_population(target, 4);
    let plot = g.city_plot(target);
    let basium = unit(&mut g, US, "UNIT_BASIUM", 9, 5);
    let gate = d.t::<BuildingType>("BUILDING_MERCURIAN_GATE");
    assert_eq!(g.map.plots[plot].plot_city, Some(target), "his arrival takes nothing");
    assert_eq!(refusal(&g, basium, spell), Some(SpellRefusal::Building(gate)));
    build(&mut g, target, "BUILDING_MERCURIAN_GATE");
    let (mine, theirs) = (g.city_culture(target, US), g.city_culture(target, THEM));
    cast(&mut g, basium, spell);
    let now = g.map.plots[plot].plot_city.expect("the city stands");
    assert_eq!((g.cities[now].owner, g.cities[now].population), (US, 4));
    assert_eq!((g.city_culture(now, US), g.city_culture(now, THEM)), (mine + 300, theirs));
    assert_eq!((g.players[US].cities.len(), &g.players[THEM].cities), (2, &vec![capital]));
    assert!(g.players[US].cities.contains(&ours));
    assert!(g.units.contains(basium) && !g.units[basium].death_delay && g.units[basium].damage == 0);
    // Not a city of his own owner.
    build(&mut g, now, "BUILDING_MERCURIAN_GATE");
    g.units[basium].has_casted = false;
    assert_eq!(refusal(&g, basium, spell), Some(SpellRefusal::Requirement(SpellUnmet::InOwnCity)));
}

/// Rantine takes a barbarian city none of whose units is stronger than he is, and lives. (A
/// stronghold consumes him: `rantine_is_consumed_by_a_stronghold_but_not_by_a_plain_city` in
/// deck/mod.rs.)
#[test]
fn rantine_converts_a_barbarian_city() {
    let (mut g, ours) = world("CIVILIZATION_CLAN_OF_EMBERS");
    let spell = "SPELL_CONVERT_CITY_RANTINE";
    let barbarian = g.barbarian_player();
    let (team, wild) = (g.players[US].team, g.players[barbarian].team);
    // At peace with the barbarians, as the Clan is.
    g.teams[team].at_war[wild] = false;
    g.teams[wild].at_war[team] = false;
    let foreign = g.player_init_city(THEM, 9, 1, true, true);
    let target = g.player_init_city(barbarian, 9, 5, true, true);
    g.city_set_population(target, 3);
    let plot = g.city_plot(target);
    let rantine = unit(&mut g, US, "UNIT_RANTINE", 5, 5);
    let unmet = |r: SpellUnmet| Some(SpellRefusal::Requirement(r));
    assert_eq!(refusal(&g, rantine, spell), unmet(SpellUnmet::InOwnCity));
    g.unit_set_xy(rantine, 9, 1, false);
    assert_eq!(refusal(&g, rantine, spell), unmet(SpellUnmet::NotBarbarianCity));
    assert_eq!(g.cities[foreign].owner, THEM);
    g.unit_set_xy(rantine, 9, 5, false);
    assert_eq!(g.map.plots[plot].plot_city, Some(target), "his arrival takes nothing");
    let bear = unit(&mut g, barbarian, "UNIT_BEAR", 9, 5);
    assert!(g.unit_rating(bear) > g.unit_rating(rantine));
    assert_eq!(refusal(&g, rantine, spell), unmet(SpellUnmet::StrongerBarbarianOnPlot));
    // One of ours may be as strong as it likes.
    unit(&mut g, US, "UNIT_BASIUM", 9, 5);
    for u in g.map.plots[plot].units.clone() {
        if g.units.contains(u) && g.units[u].owner == barbarian && g.unit_rating(u) > g.unit_rating(rantine) {
            g.unit_kill(u, false, None);
        }
    }
    cast(&mut g, rantine, spell);
    let now = g.map.plots[plot].plot_city.expect("the city stands");
    assert_eq!((g.cities[now].owner, g.cities[now].population), (US, 3));
    assert_eq!((g.players[US].cities.len(), g.players[barbarian].cities.len()), (2, 0));
    assert!(g.players[US].cities.contains(&ours));
    assert_eq!(g.players[THEM].cities, [foreign]);
    assert!(g.units.contains(rantine) && !g.units[rantine].death_delay && g.units[rantine].damage == 0);
}

/// Create Den: a Bear Den, and a barbarian Bear in the place of ours; a Polar Bear founds the same.
#[test]
fn create_den_gives_the_bear_to_the_wild() {
    for name in ["UNIT_BEAR", "UNIT_POLAR_BEAR"] {
        let (mut g, _) = world("CIVILIZATION_LJOSALFAR");
        let d = g.d;
        let spell = "SPELL_CREATE_DEN_BEAR";
        let den = d.t::<ImprovementType>("IMPROVEMENT_BEAR_DEN");
        let tundra = d.t::<TerrainType>("TERRAIN_TUNDRA");
        let q = at(&g, 9, 2);
        assert!(!g.plot_is_owned(q));
        let bear = unit(&mut g, US, name, 9, 2);
        let unmet = |r: SpellUnmet| Some(SpellRefusal::Requirement(r));
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::CannotHaveImprovement(den)), "grassland");
        g.plot_set_terrain_type(q, tundra, false);
        assert_eq!(refusal(&g, bear, spell), None);
        g.unit_set_damage(bear, 1, None);
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::CasterDamaged));
        g.unit_set_damage(bear, 0, None);
        g.plot_set_owner(q, Some(US), false, false);
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::PlotOwned));
        g.plot_set_owner(q, None, false, false);
        let company = unit(&mut g, US, "UNIT_WARRIOR", 9, 2);
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::NotAloneOnPlot));
        g.unit_kill(company, false, None);
        let fort = d.t::<ImprovementType>("IMPROVEMENT_FORT");
        g.plot_set_improvement_type(q, Some(fort));
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::ImprovementHere(fort)));
        g.plot_set_improvement_type(q, None);
        let near = at(&g, 9, 6);
        g.plot_set_improvement_type(near, Some(den));
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::ImprovementWithin(den, 4)));
        g.plot_set_improvement_type(near, None);
        g.plot_set_improvement_type(at(&g, 9, 7), Some(den));
        g.setup.options[GameOptionType::GAMEOPTION_NO_LAIRS] = true;
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::GameOption(GameOptionType::GAMEOPTION_NO_LAIRS)));
        g.setup.options[GameOptionType::GAMEOPTION_NO_LAIRS] = false;
        // The bear steps aside for the wild one: it needs one free tile beside it (F1935).
        let around: Vec<PlotIdx> = (8..=10).flat_map(|x| (1..=3).map(move |y| (x, y))).filter(|&xy| xy != (9, 2)).map(|(x, y)| at(&g, x, y)).collect();
        for &p in &around {
            g.plot_set_plot_type(p, PlotType::PLOT_PEAK, false);
        }
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::NoClearPlotBeside));
        g.plot_set_plot_type(around[0], PlotType::PLOT_LAND, false);
        assert_eq!(refusal(&g, bear, spell), None, "one free tile");
        let company = unit(&mut g, US, "UNIT_WARRIOR", 8, 1);
        assert_eq!(refusal(&g, bear, spell), unmet(SpellUnmet::NoClearPlotBeside), "a unit stands there");
        g.unit_kill(company, false, None);

        cast(&mut g, bear, spell);
        assert!(gone(&mut g, bear), "we lose it");
        assert!(units_of(&g, US, name).is_empty());
        let plot = &g.map.plots[q];
        assert_eq!((plot.improvement_type, plot.owner, plot.terrain_type), (Some(den), None, Some(tundra)));
        assert_eq!(g.plot_lair_spawn_unit(q), Some(d.t::<UnitType>("UNIT_BEAR")), "it spawns Bears");
        let wild = units_of(&g, g.barbarian_player(), "UNIT_BEAR");
        assert_eq!(wild.len(), 1);
        assert_eq!(g.map.plots[q].units, wild, "on its den, alone");
        assert_eq!(g.units[wild[0]].damage, 0);
    }
}
