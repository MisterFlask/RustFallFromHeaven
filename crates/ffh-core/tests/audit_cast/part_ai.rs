//! Commanders, ship crews, Earthquake, Hellfire, hired units, Rob Graveyard, the Council of Esus,
//! equipment taken from another unit, and the Doviello's Beastmen.

use ffh_core::ids::*;
use ffh_core::Game;
use ffh_data::*;

use crate::world::{world, US};

const THEM: PlayerId = PlayerId(1);

/// [`world`], with player 0 a human (the AI's own limits are asked apart) with 1000 gold.
fn human_world(civ: &str) -> (Game, CityId) {
    let (mut g, c) = world(civ);
    g.players[US].human = true;
    g.players[US].gold = 1000;
    (g, c)
}

fn at(g: &Game, x: i32, y: i32) -> PlotIdx {
    g.map.plot_xy(x, y).expect("a tile of the map")
}

fn put(g: &mut Game, p: PlayerId, unit: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(unit);
    g.player_init_unit(p, t, x, y, None, None)
}

fn promo(g: &Game, name: &str) -> PromotionType {
    g.d.t::<PromotionType>(name)
}

fn has(g: &Game, u: UnitId, name: &str) -> bool {
    g.units[u].has_promotion[promo(g, name)]
}

fn give(g: &mut Game, u: UnitId, name: &str) {
    let p = promo(g, name);
    g.unit_set_has_promotion(u, p, true);
}

fn improve(g: &mut Game, x: i32, y: i32, name: &str) {
    let (q, i) = (at(g, x, y), g.d.t::<ImprovementType>(name));
    g.plot_set_improvement_type(q, Some(i));
}

/// The living units but the city guards, which follow their city's buildings.
fn units(g: &Game) -> Vec<UnitId> {
    g.units.ids().into_iter().filter(|&u| !g.unit_is_city_guard(u)).collect()
}

/// The player's order: the spell command on the unit's button.
fn order(g: &mut Game, u: UnitId, spell: &str) {
    let s = g.d.t::<SpellType>(spell);
    g.unit_do_command(u, CommandType::COMMAND_CAST, s.idx() as i32, -1);
}

/// `u` casts `spell` by the player's order. It can; it has then cast this turn, where it stood and
/// with the moves it had; the `gone` units are gone, and no other unit is, has cast or has moved.
/// Returns the new units and the gold it cost.
fn cast(g: &mut Game, u: UnitId, spell: &str, gone: &[UnitId]) -> (Vec<UnitId>, i32) {
    let s = g.d.t::<SpellType>(spell);
    assert_eq!(g.unit_cast_refusal(u, s, false), None, "{spell}");
    assert!(g.unit_can_do_command(u, CommandType::COMMAND_CAST, s.idx() as i32, -1, false, true), "{spell}");
    let gold = g.players[US].gold;
    let state = |g: &Game, x: UnitId| (g.units[x].owner, g.units[x].unit_type, g.units[x].moves, g.units[x].x, g.units[x].y, g.units[x].damage);
    let before: Vec<_> = units(g).into_iter().map(|x| (x, g.units[x].has_casted, state(g, x))).collect();
    order(g, u, spell);
    for &(x, casted, old) in &before {
        if gone.contains(&x) {
            assert!(!g.units.contains(x), "{spell}: a unit it uses up is still there");
            continue;
        }
        assert!(g.units.contains(x), "{spell}: a unit is gone");
        assert_eq!(state(g, x), old, "{spell}: a unit changed");
        assert_eq!(g.units[x].has_casted, casted || x == u, "{spell}: who has cast");
    }
    let new = units(g).into_iter().filter(|x| before.iter().all(|b| b.0 != *x)).collect();
    (new, gold - g.players[US].gold)
}

/// `u` cannot cast `spell`, and the order changes nothing.
fn refused(g: &mut Game, u: UnitId, spell: &str, why: &str) {
    let s = g.d.t::<SpellType>(spell);
    assert!(!g.unit_can_cast(u, s, false), "{spell}: {why}");
    let before = (g.players[US].gold, g.units[u].has_casted, units(g));
    order(g, u, spell);
    assert_eq!((g.players[US].gold, g.units[u].has_casted, units(g)), before, "{spell}: {why}");
}

#[test]
fn a_great_commander_joins_a_unit() {
    for (spell, commander) in [("SPELL_COMMANDER_JOIN", "UNIT_COMMANDER"), ("SPELL_COMMANDER_JOIN_DECIUS", "UNIT_DECIUS")] {
        let (mut g, _) = human_world("CIVILIZATION_BANNOR");
        let soldier = put(&mut g, US, "UNIT_CHAMPION", 9, 8);
        let friend = put(&mut g, US, "UNIT_CHAMPION", 9, 8);
        refused(&mut g, soldier, spell, "no commander");
        let joins = put(&mut g, US, commander, 9, 8);
        // One that has cast this turn joins nobody; nor does one join a temporary summon.
        g.units[joins].has_casted = true;
        refused(&mut g, soldier, spell, "the commander has cast");
        g.units[joins].has_casted = false;
        g.units[soldier].duration = 2;
        refused(&mut g, soldier, spell, "a temporary summon");
        g.units[soldier].duration = 0;
        // An AI keeps the commander for a unit rated above 50 (a Champion: 60; a Warrior: 30).
        let weak = put(&mut g, US, "UNIT_WARRIOR", 9, 8);
        g.players[US].human = false;
        refused(&mut g, weak, spell, "an AI's weak unit");
        assert!(g.unit_can_cast(soldier, g.d.t::<SpellType>(spell), false), "{spell}: an AI's Champion");
        g.players[US].human = true;
        let (attack, defense) = (g.unit_attack_rating(soldier), g.unit_defense_rating(soldier));
        assert_eq!(cast(&mut g, soldier, spell, &[joins]), (vec![], 0));
        assert!(has(&g, soldier, "PROMOTION_GREAT_COMMANDER"));
        assert_eq!((g.unit_attack_rating(soldier), g.unit_defense_rating(soldier)), (attack + 10, defense + 10));
        assert!(!has(&g, friend, "PROMOTION_GREAT_COMMANDER"), "only the caster");
        // A second commander finds the place taken, also next turn.
        put(&mut g, US, commander, 9, 8);
        g.units[soldier].has_casted = false;
        refused(&mut g, soldier, spell, "it has a commander");
    }
}

/// A Frigate's crews and the Airship's, one after the other, each in the place of the last.
#[test]
fn a_ship_changes_its_crew_in_a_city() {
    let (mut g, _) = human_world("CIVILIZATION_LANUN");
    for y in 4..=6 {
        let q = at(&g, 4, y);
        g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, true);
    }
    let ship = put(&mut g, US, "UNIT_FRIGATE", 5, 5);
    let other = put(&mut g, US, "UNIT_FRIGATE", 5, 5);
    let at_sea = put(&mut g, US, "UNIT_FRIGATE", 4, 5);
    // Attack and defence ratings (a strength point of a ship is 10), moves, and cargo space.
    let numbers = |g: &Game, u: UnitId| [g.unit_attack_rating(u), g.unit_defense_rating(u), g.unit_base_moves(u), g.units[u].cargo_capacity];
    let change = |base: [i32; 4], by: [i32; 4]| [base[0] + by[0], base[1] + by[1], base[2] + by[2], base[3] + by[3]];
    let crews = ["PROMOTION_BUCCANEERS", "PROMOTION_LONGSHOREMEN", "PROMOTION_SKELETON_CREW"];
    let crew = |g: &Game, u: UnitId| crews.iter().copied().filter(|c| has(g, u, c)).collect::<Vec<_>>();
    let base = numbers(&g, ship);
    refused(&mut g, ship, "SPELL_CREW_NORMAL_CREW", "it has a normal crew");
    for spell in ["SPELL_CREW_BUCCANEERS", "SPELL_CREW_LONGSHOREMEN"] {
        refused(&mut g, at_sea, spell, "outside a city");
    }
    // From each other crew to each crew.
    for (spell, new, by) in [
        ("SPELL_CREW_BUCCANEERS", Some("PROMOTION_BUCCANEERS"), [10, 10, -1, 0]),
        ("SPELL_CREW_LONGSHOREMEN", Some("PROMOTION_LONGSHOREMEN"), [0, 0, 1, -1]),
        ("SPELL_CREW_NORMAL_CREW", None, [0, 0, 0, 0]),
    ] {
        for old in crews {
            if Some(old) == new {
                continue;
            }
            let ship = put(&mut g, US, "UNIT_FRIGATE", 5, 5);
            give(&mut g, ship, old);
            assert_eq!(cast(&mut g, ship, spell, &[]), (vec![], 0));
            assert_eq!(crew(&g, ship), new.into_iter().collect::<Vec<_>>(), "{spell} after {old}");
            assert_eq!(numbers(&g, ship), change(base, by), "{spell} after {old}");
            g.units[ship].has_casted = false;
            refused(&mut g, ship, spell, "the same crew again");
        }
    }
    // A crew is a turn's cast.
    cast(&mut g, ship, "SPELL_CREW_BUCCANEERS", &[]);
    assert_eq!(numbers(&g, ship), change(base, [10, 10, -1, 0]));
    refused(&mut g, ship, "SPELL_CREW_LONGSHOREMEN", "it has cast this turn");
    assert_eq!((crew(&g, other), numbers(&g, other)), (vec![], base), "another ship");
    let soldier = put(&mut g, US, "UNIT_WARRIOR", 5, 5);
    refused(&mut g, soldier, "SPELL_CREW_BUCCANEERS", "not a ship");

    let airship = put(&mut g, US, "UNIT_AIRSHIP", 5, 5);
    let base = numbers(&g, airship);
    cast(&mut g, airship, "SPELL_CREW_BUCCANEERS", &[]);
    assert_eq!(numbers(&g, airship), change(base, [10, 10, -1, 0]));
    g.units[airship].has_casted = false;
    cast(&mut g, airship, "SPELL_CREW_LONGSHOREMEN", &[]);
    assert_eq!(numbers(&g, airship), change(base, [0, 0, 1, -1]));
}

#[test]
fn an_earthquake_shakes_the_tiles_beside_it() {
    const SPELL: &str = "SPELL_EARTHQUAKE";
    let (mut g, ours) = human_world("CIVILIZATION_KHAZAD");
    let d = g.d;
    let theirs = g.player_init_city(THEM, 9, 5, true, true);
    let walls = d.t::<BuildingType>("BUILDING_WALLS");
    for c in [ours, theirs] {
        g.city_set_num_real_building(c, walls, 1);
    }
    let (us, them) = (g.players[US].team, g.players[THEM].team);
    g.team_meet(us, them, false);
    g.teams[us].at_war[them] = false;
    g.teams[them].at_war[us] = false;
    improve(&mut g, 8, 4, "IMPROVEMENT_FARM");
    improve(&mut g, 7, 4, "IMPROVEMENT_GOBLIN_FORT");
    improve(&mut g, 11, 8, "IMPROVEMENT_FARM");
    let priest = put(&mut g, US, "UNIT_HIGH_PRIEST_OF_KILMORPH", 8, 5);
    let ours_beside = put(&mut g, US, "UNIT_WARRIOR", 7, 5);
    let theirs_beside = put(&mut g, THEM, "UNIT_WARRIOR", 8, 6);
    let flying = put(&mut g, US, "UNIT_WARRIOR", 7, 6);
    give(&mut g, flying, "PROMOTION_FLYING");
    let away = put(&mut g, US, "UNIT_WARRIOR", 6, 5);
    for u in [priest, ours_beside, theirs_beside, flying, away] {
        g.unit_set_fortify_turns(u, 3);
        assert_eq!(g.units[u].fortify_turns, 3);
    }
    let religion = g.units[priest].religion.take();
    refused(&mut g, priest, SPELL, "not of the Runes of Kilmorph");
    g.units[priest].religion = religion;
    let divine = promo(&g, "PROMOTION_DIVINE");
    g.unit_set_has_promotion(priest, divine, false);
    refused(&mut g, priest, SPELL, "no Divine");
    g.unit_set_has_promotion(priest, divine, true);
    // An AI holds it back from the land of a player it is at peace with.
    g.players[US].human = false;
    refused(&mut g, priest, SPELL, "an AI at peace");
    g.players[US].human = true;

    let population = (g.cities[ours].population, g.cities[theirs].population);
    assert_eq!(cast(&mut g, priest, SPELL, &[]), (vec![], 0));
    assert!(g.teams[us].at_war[them] && g.teams[them].at_war[us], "it starts a war");
    for u in [priest, ours_beside, theirs_beside] {
        assert_eq!(g.units[u].fortify_turns, 0, "within 1 tile");
    }
    for u in [flying, away] {
        assert_eq!(g.units[u].fortify_turns, 3, "flying, or 2 tiles away");
    }
    // What a cast has a chance to destroy falls to one of many casts.
    let farm = at(&g, 8, 4);
    let mut casts = 1;
    while g.map.plots[farm].improvement_type.is_some() || g.cities[theirs].num_real_building[walls] > 0 {
        assert!(casts < 1000, "a farm or walls beside it never fall");
        g.units[priest].has_casted = false;
        order(&mut g, priest, SPELL);
        casts += 1;
    }
    assert_eq!(g.map.plots[at(&g, 7, 4)].improvement_type, Some(d.t::<ImprovementType>("IMPROVEMENT_GOBLIN_FORT")), "a permanent one stays");
    assert_eq!(g.map.plots[at(&g, 11, 8)].improvement_type, Some(d.t::<ImprovementType>("IMPROVEMENT_FARM")), "3 tiles away");
    assert_eq!(g.cities[ours].num_real_building[walls], 1, "a city 3 tiles away");
    assert_eq!((g.cities[ours].population, g.cities[theirs].population), population);
}

#[test]
fn hellfire_is_the_infernals_and_needs_room() {
    const SPELL: &str = "SPELL_HELLFIRE";
    let (mut g, _) = human_world("CIVILIZATION_INFERNAL");
    let d = g.d;
    let hellfire = d.t::<ImprovementType>("IMPROVEMENT_HELLFIRE");
    let priest = put(&mut g, US, "UNIT_HIGH_PRIEST_OF_THE_VEIL", 9, 8);
    // Not in a city, over an improvement, on an Oasis or on mana.
    let inside = put(&mut g, US, "UNIT_HIGH_PRIEST_OF_THE_VEIL", 5, 5);
    refused(&mut g, inside, SPELL, "in a city");
    let here = at(&g, 9, 8);
    improve(&mut g, 9, 8, "IMPROVEMENT_FARM");
    refused(&mut g, priest, SPELL, "a farm");
    g.plot_set_improvement_type(here, None);
    g.plot_set_feature_type(here, Some(d.t::<FeatureType>("FEATURE_OASIS")));
    refused(&mut g, priest, SPELL, "an Oasis");
    g.plot_set_feature_type(here, None);
    g.plot_set_bonus_type(here, Some(d.t::<BonusType>("BONUS_MANA_FIRE")));
    refused(&mut g, priest, SPELL, "mana");
    g.plot_set_bonus_type(here, None);
    // Another civilization's Profane has the promotions and the religion, but not the spell.
    let infernal = g.setup.players[0].civ;
    g.setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    refused(&mut g, priest, SPELL, "not Infernal");
    g.setup.players[0].civ = infernal;
    // An AI burns none of its own land; a human may.
    g.plot_set_owner(here, Some(US), false, false);
    g.players[US].human = false;
    refused(&mut g, priest, SPELL, "an AI on its own land");
    g.players[US].human = true;

    assert_eq!(cast(&mut g, priest, SPELL, &[]), (vec![], 0));
    let made: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| g.map.plots[q].improvement_type == Some(hellfire)).collect();
    assert_eq!(made, vec![here], "one Hellfire, on its tile");
    g.units[priest].has_casted = false;
    refused(&mut g, priest, SPELL, "on a Hellfire");
    let near = put(&mut g, US, "UNIT_HIGH_PRIEST_OF_THE_VEIL", 9, 6);
    refused(&mut g, near, SPELL, "a Hellfire 2 tiles away");
    let far = put(&mut g, US, "UNIT_HIGH_PRIEST_OF_THE_VEIL", 9, 5);
    cast(&mut g, far, SPELL, &[]);
    assert_eq!(g.map.plots[at(&g, 9, 5)].improvement_type, Some(hellfire), "3 tiles away");
}

#[test]
fn a_goblin_fort_hires_out_the_scorpion_clan() {
    for (spell, unit, tech, cost) in [
        ("SPELL_HIRE_GOBLIN", "UNIT_GOBLIN_SCORPION_CLAN", None, 30),
        ("SPELL_HIRE_ARCHER", "UNIT_ARCHER_SCORPION_CLAN", Some("TECH_ARCHERY"), 60),
        ("SPELL_HIRE_WOLF_RIDER", "UNIT_WOLF_RIDER_SCORPION_CLAN", Some("TECH_HORSEBACK_RIDING"), 60),
        ("SPELL_HIRE_CHARIOT", "UNIT_CHARIOT_SCORPION_CLAN", Some("TECH_TRADE"), 120),
    ] {
        let (mut g, _) = human_world("CIVILIZATION_BANNOR");
        let d = g.d;
        let (us, barbarians) = (g.players[US].team, g.players[g.barbarian_player()].team);
        let war = |g: &mut Game, war: bool| {
            g.teams[us].at_war[barbarians] = war;
            g.teams[barbarians].at_war[us] = war;
        };
        war(&mut g, false);
        let buyer = put(&mut g, US, "UNIT_WARRIOR", 9, 8);
        if let Some(tech) = tech {
            let tech = d.t::<TechType>(tech);
            g.team_set_has_tech(us, tech, false, Some(US), false, false);
            improve(&mut g, 9, 8, "IMPROVEMENT_GOBLIN_FORT");
            refused(&mut g, buyer, spell, "without its technology");
            let q = at(&g, 9, 8);
            g.plot_set_improvement_type(q, None);
            g.team_set_has_tech(us, tech, true, Some(US), false, false);
        }
        refused(&mut g, buyer, spell, "no Goblin Fort");
        improve(&mut g, 9, 8, "IMPROVEMENT_GOBLIN_FORT");
        war(&mut g, true);
        refused(&mut g, buyer, spell, "at war with the barbarians");
        war(&mut g, false);
        g.players[US].gold = cost - 1;
        refused(&mut g, buyer, spell, "too little gold");
        g.players[US].gold = cost;
        let (new, paid) = cast(&mut g, buyer, spell, &[]);
        assert_eq!((new.len(), paid), (1, cost), "{spell}");
        let hired = &g.units[new[0]];
        assert_eq!((hired.unit_type, hired.owner, hired.x, hired.y), (d.t::<UnitType>(unit), US, 9, 8));
        assert_eq!(g.map.plots[at(&g, 9, 8)].improvement_type, Some(d.t::<ImprovementType>("IMPROVEMENT_GOBLIN_FORT")), "the fort stays");
        g.players[US].gold = 1000;
        refused(&mut g, buyer, spell, "it has cast this turn");
    }
}

#[test]
fn the_guild_of_the_nine_hires_a_mercenary() {
    const SPELL: &str = "SPELL_RECRUIT_MERCENARY";
    for (civ, unit) in [("CIVILIZATION_BANNOR", "UNIT_MERCENARY"), ("CIVILIZATION_HIPPUS", "UNIT_MERCENARY_MOUNTED")] {
        let (mut g, c) = human_world(civ);
        let d = g.d;
        let buyers = [put(&mut g, US, "UNIT_WARRIOR", 5, 5), put(&mut g, US, "UNIT_MAGNADINE", 5, 5)];
        let outside = put(&mut g, US, "UNIT_WARRIOR", 5, 6);
        refused(&mut g, buyers[0], SPELL, "no Guild of the Nine");
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_GUILD_OF_THE_NINE"), 1);
        refused(&mut g, outside, SPELL, "outside the city");
        g.players[US].gold = 179;
        refused(&mut g, buyers[0], SPELL, "too little gold");
        g.players[US].gold = 1000;
        for (buyer, loyal) in [(buyers[0], false), (buyers[1], true)] {
            let (new, paid) = cast(&mut g, buyer, SPELL, &[]);
            assert_eq!((new.len(), paid), (1, 180), "{civ}");
            let hired = new[0];
            assert_eq!((g.units[hired].unit_type, g.units[hired].owner, g.units[hired].x, g.units[hired].y), (d.t::<UnitType>(unit), US, 5, 5));
            assert!(!g.unit_can_move(hired) && g.units[hired].has_casted, "it cannot act this turn");
            assert_eq!(has(&g, hired, "PROMOTION_LOYALTY"), loyal, "Magnadine's are loyal");
            refused(&mut g, buyer, SPELL, "it has cast this turn");
        }
        // An AI hires only with an enemy beside the city.
        g.units[buyers[0]].has_casted = false;
        g.players[US].human = false;
        refused(&mut g, buyers[0], SPELL, "an AI with no enemy near");
    }
}

/// Each robbery takes the Graveyard and raises the counter by 1, and brings gold, undead or a
/// technology; robbing on until gold and undead have both come, whatever the rolls.
#[test]
fn a_robbed_grave_is_gone_and_holds_something() {
    const SPELL: &str = "SPELL_ROB_GRAVE";
    let (mut g, _) = human_world("CIVILIZATION_BANNOR");
    let d = g.d;
    let robber = put(&mut g, US, "UNIT_WARRIOR", 9, 8);
    let grave = at(&g, 9, 8);
    refused(&mut g, robber, SPELL, "no Graveyard");
    let undead = [d.t::<UnitClassType>("UNITCLASS_SKELETON"), d.t::<UnitClassType>("UNITCLASS_SPECTRE")];
    let team = g.players[US].team;
    let techs = |g: &Game| d.techs.keys().filter(|&t| g.team_is_has_tech(team, Some(t))).count();
    let (mut gold_found, mut undead_found) = (false, false);
    for n in 0.. {
        if gold_found && undead_found {
            break;
        }
        assert!(n < 1000, "gold {gold_found}, undead {undead_found}");
        improve(&mut g, 9, 8, "IMPROVEMENT_GRAVEYARD");
        g.units[robber].has_casted = false;
        g.global_counter = 0;
        let known = techs(&g);
        let (new, paid) = cast(&mut g, robber, SPELL, &[]);
        assert_eq!(g.map.plots[grave].improvement_type, None, "the Graveyard is gone");
        let (gold, learned) = (-paid, techs(&g) - known);
        if learned == 0 {
            // (A technology can found a religion, which may move the counter too.)
            assert_eq!(g.global_counter, 1, "the Armageddon Counter");
        }
        let risen: Vec<UnitId> = new.into_iter().filter(|&u| g.units[u].owner == g.barbarian_player()).collect();
        let kinds = [gold > 0, !risen.is_empty(), learned > 0];
        assert_eq!(kinds.iter().filter(|&&k| k).count(), 1, "one find: gold {gold}, {} undead, {learned} technologies", risen.len());
        for u in risen {
            assert!(undead.contains(&g.unit_get_unit_class_type(u)));
            assert!((g.units[u].x - 9).abs() <= 1 && (g.units[u].y - 8).abs() <= 1, "beside the grave");
            undead_found = true;
            g.unit_kill(u, false, None);
        }
        gold_found |= gold > 0;
    }
    // An AI of good alignment robs no grave.
    improve(&mut g, 9, 8, "IMPROVEMENT_GRAVEYARD");
    g.units[robber].has_casted = false;
    g.players[US].human = false;
    g.players[US].alignment = Some(d.t::<AlignmentType>("ALIGNMENT_GOOD"));
    refused(&mut g, robber, SPELL, "a good AI");
}

#[test]
fn the_council_of_esus_spreads_for_gold() {
    const SPELL: &str = "SPELL_SPREAD_THE_COUNCIL_OF_ESUS";
    let (mut g, c) = human_world("CIVILIZATION_SVARTALFAR");
    let d = g.d;
    let esus = d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
    let elsewhere = g.player_init_city(US, 10, 8, true, true);
    let agent = put(&mut g, US, "UNIT_WARRIOR", 5, 5);
    g.units[agent].religion = None;
    refused(&mut g, agent, SPELL, "not of the Council of Esus");
    g.units[agent].religion = Some(esus);
    let outside = put(&mut g, US, "UNIT_WARRIOR", 5, 6);
    g.units[outside].religion = Some(esus);
    refused(&mut g, outside, SPELL, "outside a city");
    g.players[US].gold = 24;
    refused(&mut g, agent, SPELL, "too little gold");
    g.players[US].gold = 25;
    g.players[US].human = false;
    refused(&mut g, agent, SPELL, "an AI of another state religion");
    g.players[US].human = true;
    let others = |g: &Game| d.religions.keys().filter(|&r| r != esus && g.cities[c].has_religion[r]).count();
    let had = others(&g);
    assert!(!g.cities[c].has_religion[esus]);
    assert_eq!(cast(&mut g, agent, SPELL, &[]), (vec![], 25));
    assert!(g.cities[c].has_religion[esus]);
    assert_eq!(others(&g), had, "the city's other religions");
    assert!(!g.cities[elsewhere].has_religion[esus], "another city");
    g.units[agent].has_casted = false;
    g.players[US].gold = 1000;
    refused(&mut g, agent, SPELL, "the city has the religion");
}

/// Every spell that takes an item from another unit of the stack, one rule for all.
#[test]
fn a_unit_takes_an_item_from_another() {
    let (mut g, _) = human_world("CIVILIZATION_BANNOR");
    let d = g.d;
    let takes: Vec<(SpellType, PromotionType)> =
        d.spells.keys().filter(|&s| d.spells[s].py_result.starts_with("spellTakeEquipmentPromotion(")).map(|s| (s, d.spells[s].promotion_in_stack_prereq.expect("its item"))).collect();
    assert_eq!(takes.len(), 23);
    for (s, item) in takes {
        let spell = d.spells[s].base.type_.as_str();
        // The item is the one the spell is named for.
        assert_eq!(spell.strip_prefix("SPELL_TAKE_").and_then(|x| x.strip_suffix("_PROMOTION")), d.promotions[item].base.type_.strip_prefix("PROMOTION_"));
        let taker = put(&mut g, US, "UNIT_WARRIOR", 9, 8);
        let friend = put(&mut g, US, "UNIT_WARRIOR", 9, 8);
        let away = put(&mut g, US, "UNIT_WARRIOR", 8, 8);
        g.unit_set_has_promotion(away, item, true);
        refused(&mut g, taker, spell, "the item is on another tile");
        let holder = put(&mut g, US, "UNIT_WARRIOR", 9, 8);
        g.unit_set_has_promotion(holder, item, true);
        g.units[holder].has_casted = true;
        refused(&mut g, taker, spell, "its holder has cast");
        g.units[holder].has_casted = false;
        let catapult = put(&mut g, US, "UNIT_CATAPULT", 9, 8);
        refused(&mut g, catapult, spell, "a siege engine");
        let own: Vec<PromotionType> = d.promotions.keys().filter(|&p| g.units[taker].has_promotion[p]).collect();
        let kept: Vec<PromotionType> = d.promotions.keys().filter(|&p| p != item && g.units[holder].has_promotion[p]).collect();

        assert_eq!(cast(&mut g, taker, spell, &[]), (vec![], 0));
        let held = |u: UnitId| g.units[u].has_promotion[item];
        assert_eq!([held(taker), held(holder), held(friend), held(away)], [true, false, false, true], "{spell}");
        assert!(d.promotions.keys().all(|p| g.units[taker].has_promotion[p] == (p == item || own.contains(&p))), "{spell}: the taker's other promotions");
        assert!(d.promotions.keys().all(|p| g.units[holder].has_promotion[p] == kept.contains(&p)), "{spell}: the holder's other promotions");
        g.units[taker].has_casted = false;
        g.unit_set_has_promotion(holder, item, true);
        refused(&mut g, taker, spell, "it has one");

        // An AI hands an item only to a much stronger unit.
        g.unit_set_has_promotion(taker, item, false);
        g.players[US].human = false;
        refused(&mut g, taker, spell, "an AI's unit no stronger than the holder");
        let hero = put(&mut g, US, "UNIT_MAGNADINE", 9, 8);
        cast(&mut g, hero, spell, &[]);
        assert!(g.units[hero].has_promotion[item] && !g.units[holder].has_promotion[item], "{spell}: an AI's hero");
        g.players[US].human = true;
        // (An item falls to the ground with its bearer.)
        for u in [taker, friend, away, holder, catapult, hero] {
            g.unit_set_has_promotion(u, item, false);
            g.unit_kill(u, false, None);
        }
    }
    // Barnaxus keeps his own Pieces.
    let taker = put(&mut g, US, "UNIT_WARRIOR", 9, 8);
    let barnaxus = put(&mut g, US, "UNIT_BARNAXUS", 9, 8);
    assert!(has(&g, barnaxus, "PROMOTION_PIECES_OF_BARNAXUS"));
    refused(&mut g, taker, "SPELL_TAKE_PIECES_OF_BARNAXUS_PROMOTION", "a living Barnaxus");
}

#[test]
fn a_doviello_worker_or_slave_becomes_a_beastman() {
    for (spell, from) in [("SPELL_UPGRADE_DOVIELLO_WARRIOR", "UNIT_WORKER"), ("SPELL_UPGRADE_DOVIELLO_WARRIOR_SLAVE", "UNIT_SLAVE")] {
        // (An Ingenuity leader, such as Mahala, pays half.)
        for (modifier, cost) in [(0, 25), (-50, 13)] {
            let (mut g, _) = human_world("CIVILIZATION_DOVIELLO");
            let d = g.d;
            g.players[US].upgrade_cost_modifier = modifier;
            let caster = put(&mut g, US, from, 9, 8);
            let friend = put(&mut g, US, from, 9, 8);
            let soldier = put(&mut g, US, "UNIT_CHAMPION", 9, 8);
            refused(&mut g, soldier, spell, "neither");
            g.players[US].gold = cost - 1;
            refused(&mut g, caster, spell, "too little gold");
            g.players[US].gold = 1000;
            let doviello = g.setup.players[0].civ;
            g.setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
            refused(&mut g, caster, spell, "not Doviello");
            g.setup.players[0].civ = doviello;
            g.players[US].human = false;
            refused(&mut g, caster, spell, "an AI at peace");
            g.players[US].human = true;

            let (new, paid) = cast(&mut g, caster, spell, &[caster]);
            assert_eq!((new.len(), paid), (1, cost), "{spell}");
            let made = &g.units[new[0]];
            assert_eq!((made.unit_type, made.owner, made.x, made.y), (d.t::<UnitType>("UNIT_BEASTMAN"), US, 9, 8));
            assert!(!g.unit_can_move(new[0]), "it cannot act this turn");
            assert_eq!(g.units[friend].unit_type, d.t::<UnitType>(from));
        }
    }
}
