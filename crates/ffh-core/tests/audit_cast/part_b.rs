//! Create Den (lion), Dispel Magic, Disrupt, Domination, Drown, Enter the Delve, Feed, Form Wolf Pack,
//! Gift Vampirism, Hastur's Razor and Healing Salve.

use ffh_core::ffh::spell_unmet::{Sought, SpellUnmet};
use ffh_core::unit::SpellRefusal;
use ffh_core::{Game, PlayerId, PlotIdx, UnitId};
use ffh_data::*;

use crate::world::{world, US};

const THEM: PlayerId = PlayerId(1);

fn at(g: &Game, x: i32, y: i32) -> PlotIdx {
    g.map.plot_xy(x, y).expect("a plot of the map")
}

fn add(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    g.player_init_unit(p, t, x, y, None, None)
}

/// Gives `u` the promotions `names`, and checks that it has them.
fn give(g: &mut Game, u: UnitId, names: &[&str]) {
    for name in names {
        g.unit_set_has_promotion(u, g.d.t::<PromotionType>(name), true);
        assert!(has(g, u, name), "{name}");
    }
}

fn has(g: &Game, u: UnitId, name: &str) -> bool {
    g.units[u].has_promotion[g.d.t::<PromotionType>(name)]
}

/// The units of type `name` player `p` has.
fn units_of(g: &Game, p: PlayerId, name: &str) -> Vec<UnitId> {
    let t = g.d.t::<UnitType>(name);
    g.players[p].units.iter().copied().filter(|&u| g.units[u].unit_type == t).collect()
}

fn refusal(g: &Game, u: UnitId, spell: &str) -> Option<SpellRefusal> {
    g.unit_cast_refusal(u, g.d.t::<SpellType>(spell), false)
}

/// The requirement of `spell` that refuses `u`.
fn unmet(g: &Game, u: UnitId, spell: &str) -> SpellUnmet {
    match refusal(g, u, spell) {
        Some(SpellRefusal::Requirement(r)) => r,
        other => panic!("{spell}: {other:?}"),
    }
}

/// Orders `u` to cast `spell`, which it can, as a player's command does; then the units used up go.
fn order(g: &mut Game, u: UnitId, spell: &str) {
    assert_eq!(refusal(g, u, spell), None, "{spell}");
    let s = g.d.t::<SpellType>(spell);
    g.unit_do_command(u, CommandType::COMMAND_CAST, s.idx() as i32, -1);
    for v in g.units.iter().map(|(v, _)| v).collect::<Vec<_>>() {
        if g.units.contains(v) {
            g.unit_do_delayed_death(v);
        }
    }
}

/// `u` has cast this turn, and the cast took none of its movement.
fn cast_once(g: &Game, u: UnitId, spell: &str) {
    assert!(g.units[u].has_casted, "{spell}: the turn's cast is spent");
    assert_eq!(g.units[u].moves, 0, "{spell}: it takes no movement");
}

fn war(g: &mut Game) {
    let (us, them) = (g.players[US].team, g.players[THEM].team);
    g.team_meet(us, them, false);
    g.team_declare_war(us, them, false, None);
    assert!(g.teams[us].at_war[them]);
}

#[test]
fn create_den_turns_a_lion_pride_into_a_den_and_a_barbarian_lion() {
    let spell = "SPELL_CREATE_DEN_LION";
    let (mut g, c) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let den = d.t::<ImprovementType>("IMPROVEMENT_LION_DEN");
    let q = at(&g, 10, 1);
    let pride = add(&mut g, US, "UNIT_LION_PRIDE", 10, 1);
    assert!(!g.plot_is_owned(q));

    // Flat Plains only.
    let plains = d.t::<TerrainType>("TERRAIN_PLAINS");
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::CannotHaveImprovement(den), "grassland");
    g.plot_set_terrain_type(q, plains, false);
    g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::CannotHaveImprovement(den), "a hill");
    g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
    assert_eq!(refusal(&g, pride, spell), None);
    // Undamaged, alone, on an unowned tile without an improvement, no den within 4 tiles, and lairs.
    g.units[pride].damage = 1;
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::CasterDamaged);
    g.units[pride].damage = 0;
    let other = add(&mut g, US, "UNIT_WARRIOR", 10, 1);
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::NotAloneOnPlot);
    g.unit_kill(other, false, None);
    g.plot_set_owner(q, Some(US), false, false);
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::PlotOwned);
    g.plot_set_owner(q, None, false, false);
    let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
    g.plot_set_improvement_type(q, Some(farm));
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::ImprovementHere(farm));
    g.plot_set_improvement_type(q, None);
    let near = at(&g, 6, 1);
    g.plot_set_improvement_type(near, Some(den));
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::ImprovementWithin(den, 4));
    g.plot_set_improvement_type(near, None);
    let far = at(&g, 5, 1);
    g.plot_set_improvement_type(far, Some(den));
    g.setup.options[GameOptionType::GAMEOPTION_NO_LAIRS] = true;
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::GameOption(GameOptionType::GAMEOPTION_NO_LAIRS));
    g.setup.options[GameOptionType::GAMEOPTION_NO_LAIRS] = false;

    // A tile beside the Pride that it can step to (F1935).
    let around: Vec<PlotIdx> = (9..=11).flat_map(|x| (0..=2).map(move |y| (x, y))).filter(|&xy| xy != (10, 1)).map(|(x, y)| at(&g, x, y)).collect();
    for &p in &around {
        g.plot_set_plot_type(p, PlotType::PLOT_PEAK, false);
    }
    assert_eq!(unmet(&g, pride, spell), SpellUnmet::NoClearPlotBeside);
    for &p in &around {
        g.plot_set_plot_type(p, PlotType::PLOT_LAND, false);
    }

    // (A den 5 tiles away is no obstacle.)
    let gold = g.players[US].gold;
    let barbarian = g.barbarian_player();
    let before = units_of(&g, barbarian, "UNIT_LION");
    order(&mut g, pride, spell);
    assert_eq!(g.map.plots[q].improvement_type, Some(den));
    assert_eq!(d.improvements[den].spawn_unit_type, Some(d.t::<UnitType>("UNIT_LION")), "it spawns Lions");
    assert!(!g.units.contains(pride), "the Pride is lost");
    assert!(units_of(&g, US, "UNIT_LION_PRIDE").is_empty() && units_of(&g, US, "UNIT_LION").is_empty());
    let lions: Vec<UnitId> = units_of(&g, barbarian, "UNIT_LION").into_iter().filter(|u| !before.contains(u)).collect();
    assert_eq!(lions.len(), 1);
    assert_eq!(g.map.plots[q].units, lions, "it holds the den");
    assert_eq!(g.units[lions[0]].damage, 0);
    assert_eq!(g.players[US].gold, gold);
    assert_eq!(g.cities[c].owner, US);
}

#[test]
fn dispel_magic_strips_the_enemys_blessings_and_our_curses_within_two_tiles() {
    let spell = "SPELL_DISPEL_MAGIC";
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    war(&mut g);
    let mage = add(&mut g, US, "UNIT_MAGE", 8, 2);
    let far = add(&mut g, THEM, "UNIT_WARRIOR", 11, 2);
    give(&mut g, far, &["PROMOTION_BLESSED"]);
    let metamagic2 = g.d.t::<PromotionType>("PROMOTION_METAMAGIC2");
    g.unit_set_has_promotion(mage, metamagic2, false);
    assert_eq!(refusal(&g, mage, spell), Some(SpellRefusal::Promotion(metamagic2)));
    give(&mut g, mage, &["PROMOTION_METAMAGIC2"]);
    let nothing = SpellUnmet::Missing(Sought::Dispellable(2));
    assert_eq!(unmet(&g, mage, spell), nothing, "three tiles away");

    // What the cast must leave alone gives no reason to cast it either.
    let ours = add(&mut g, US, "UNIT_WARRIOR", 10, 2);
    give(&mut g, ours, &["PROMOTION_BLESSED", "PROMOTION_POISONED"]);
    let immune = add(&mut g, THEM, "UNIT_WARRIOR", 8, 4);
    give(&mut g, immune, &["PROMOTION_BLESSED", "PROMOTION_MAGIC_IMMUNE"]);
    let enemy = add(&mut g, THEM, "UNIT_WARRIOR", 8, 3);
    give(&mut g, enemy, &["PROMOTION_WITHERED"]);
    assert_eq!(unmet(&g, mage, spell), nothing);

    give(&mut g, enemy, &["PROMOTION_BLESSED"]);
    give(&mut g, ours, &["PROMOTION_WITHERED"]);
    let gold = g.players[US].gold;
    order(&mut g, mage, spell);
    assert!(!has(&g, ours, "PROMOTION_WITHERED"), "our curse is lifted, two tiles away");
    assert!(has(&g, ours, "PROMOTION_BLESSED"), "our blessing stays");
    assert!(has(&g, ours, "PROMOTION_POISONED"), "not dispellable");
    assert!(!has(&g, enemy, "PROMOTION_BLESSED"), "the enemy's blessing is gone");
    assert!(has(&g, enemy, "PROMOTION_WITHERED"), "its curse stays");
    assert!(has(&g, immune, "PROMOTION_BLESSED"), "immune to magic");
    assert!(has(&g, far, "PROMOTION_BLESSED"), "out of range");
    assert!(has(&g, mage, "PROMOTION_METAMAGIC2"));
    cast_once(&g, mage, spell);
    assert_eq!(refusal(&g, mage, spell), Some(SpellRefusal::HasCast));
    assert_eq!(g.players[US].gold, gold);
}

/// (tests/disrupt.rs has the conversion, No City Flipping and One City Challenge.)
#[test]
fn disrupt_angers_the_city_and_takes_up_to_two_culture() {
    let spell = "SPELL_DISRUPT";
    let (mut g, home) = world("CIVILIZATION_BALSERAPHS");
    let at_home = add(&mut g, US, "UNIT_LOKI", 5, 5);
    assert_eq!(unmet(&g, at_home, spell), SpellUnmet::InTeamCity);
    let outside = add(&mut g, US, "UNIT_LOKI", 5, 8);
    assert_eq!(refusal(&g, outside, spell), Some(SpellRefusal::City));
    let warrior = add(&mut g, US, "UNIT_WARRIOR", 5, 8);
    assert_eq!(refusal(&g, warrior, spell), Some(SpellRefusal::UnitClass(g.d.t::<UnitClassType>("UNITCLASS_LOKI"))));

    let c = g.player_init_city(THEM, 10, 8, true, true);
    g.city_change_culture(c, THEM, 1000, true, true);
    let loki = add(&mut g, US, "UNIT_LOKI", 10, 8);
    let (home_anger, home_culture) = (g.cities[home].hurry_anger_timer, g.city_culture(home, US));
    let mut losses = Vec::new();
    for _ in 0..60 {
        g.units[loki].has_casted = false;
        let (anger, culture) = (g.cities[c].hurry_anger_timer, g.city_culture(c, THEM));
        order(&mut g, loki, spell);
        cast_once(&g, loki, spell);
        assert_eq!(g.cities[c].hurry_anger_timer, anger + 2);
        losses.push(culture - g.city_culture(c, THEM));
        assert_eq!(g.cities[c].owner, THEM, "it has culture left");
    }
    losses.sort();
    losses.dedup();
    assert_eq!(losses, [0, 1, 2]);
    assert_eq!(refusal(&g, loki, spell), Some(SpellRefusal::HasCast));
    assert_eq!((g.cities[home].hurry_anger_timer, g.city_culture(home, US)), (home_anger, home_culture));
}

#[test]
fn disrupt_never_converts_a_stronghold() {
    let (mut g, _) = world("CIVILIZATION_BALSERAPHS");
    let barbarian = g.barbarian_player();
    let (us, them) = (g.players[US].team, g.players[barbarian].team);
    // (At peace, so that Loki enters the city.)
    g.teams[us].at_war[them] = false;
    g.teams[them].at_war[us] = false;
    let c = g.player_init_city(barbarian, 10, 8, true, true);
    g.cities[c].wonder = Some(g.d.t::<TechType>("TECH_CARD_MOUNTAINEERING"));
    assert!(g.city_is_stronghold(c));
    let culture = g.city_culture(c, barbarian);
    g.city_change_culture(c, barbarian, -culture, true, true);
    assert_eq!(g.city_culture(c, barbarian), 0);
    let loki = add(&mut g, US, "UNIT_LOKI", 10, 8);
    assert!(g.cities.contains(c) && g.cities[c].owner == barbarian, "Loki took nothing by coming");
    let anger = g.cities[c].hurry_anger_timer;
    order(&mut g, loki, "SPELL_DISRUPT");
    assert!(g.cities.contains(c), "the same city");
    assert_eq!(g.cities[c].owner, barbarian);
    assert_eq!(g.cities[c].hurry_anger_timer, anger + 2);
}

#[test]
fn domination_takes_an_enemy_or_costs_the_caster_mind_iii() {
    let spell = "SPELL_DOMINATION";
    let (mut taken, mut resisted) = (false, false);
    for draws in 0..200 {
        if taken && resisted {
            break;
        }
        let (mut g, _) = world("CIVILIZATION_BANNOR");
        g.players[US].human = true;
        let mind3 = g.d.t::<PromotionType>("PROMOTION_MIND3");
        let caster = add(&mut g, US, "UNIT_WARRIOR", 9, 2);
        give(&mut g, caster, &["PROMOTION_MIND3"]);
        let friend = add(&mut g, US, "UNIT_WARRIOR", 8, 2);
        let target = add(&mut g, THEM, "UNIT_WARRIOR", 10, 2);
        let nobody = SpellUnmet::Missing(Sought::Resistible(1, 95));
        assert_eq!(unmet(&g, caster, spell), nobody, "at peace");
        g.unit_kill(target, false, None);
        war(&mut g);
        let far = add(&mut g, THEM, "UNIT_WARRIOR", 11, 2);
        let undead = add(&mut g, THEM, "UNIT_WARRIOR", 10, 1);
        give(&mut g, undead, &["PROMOTION_DEMON"]);
        assert_eq!(unmet(&g, caster, spell), nobody, "two tiles away, or not living");

        let target = add(&mut g, THEM, "UNIT_WARRIOR", 10, 2);
        g.unit_set_level(target, 2);
        g.units[target].damage = 30;
        for _ in 0..draws {
            g.soren_rand_num(100, "test");
        }
        let gold = g.players[US].gold;
        let ours = units_of(&g, US, "UNIT_WARRIOR");
        order(&mut g, caster, spell);
        cast_once(&g, caster, spell);
        let new: Vec<UnitId> = units_of(&g, US, "UNIT_WARRIOR").into_iter().filter(|u| !ours.contains(u)).collect();
        if g.units.contains(target) {
            resisted = true;
            assert!(new.is_empty());
            assert_eq!((g.units[target].owner, g.units[target].damage), (THEM, 30));
            assert!(!has(&g, caster, "PROMOTION_MIND3"), "the caster loses Mind III");
            g.units[caster].has_casted = false;
            assert_eq!(refusal(&g, caster, spell), Some(SpellRefusal::Promotion(mind3)));
            let confusion = g.d.t::<SpellType>("SPELL_CONFUSION");
            assert_eq!(g.d.spells[confusion].promotion_prereq1, Some(mind3), "nor Confusion");
        } else {
            taken = true;
            assert_eq!(new.len(), 1, "the target is ours");
            let unit = &g.units[new[0]];
            assert_eq!((unit.level, unit.damage), (2, 30), "the same unit");
            assert_eq!(g.unit_get_immobile_timer(new[0]), 1, "held until our next turn");
            assert_eq!(g.unit_plot(new[0]), at(&g, 9, 2), "with the caster");
            assert!(has(&g, caster, "PROMOTION_MIND3"));
            assert_eq!(refusal(&g, caster, spell), Some(SpellRefusal::HasCast));
        }
        for u in [far, undead] {
            assert!(g.units.contains(u) && g.units[u].owner == THEM);
        }
        assert!(g.units.contains(friend) && g.units[friend].owner == US);
        assert_eq!(g.players[US].gold, gold);
    }
    assert!(taken && resisted);
}

#[test]
fn drown_turns_a_warrior_a_beastman_or_a_bloodpet_into_a_drown() {
    let spell = "SPELL_DROWN";
    let (mut g, c) = world("CIVILIZATION_LANUN");
    let d = g.d;
    g.players[US].upgrade_cost_modifier = 0;
    g.players[US].gold = 1000;
    let bystander = add(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let casters = ["UNIT_WARRIOR", "UNIT_BEASTMAN", "UNIT_BLOODPET"].map(|name| add(&mut g, US, name, 5, 5));
    let first = casters[0];
    let temple = d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_OVERLORDS");
    let overlords = d.t::<ReligionType>("RELIGION_OCTOPUS_OVERLORDS");
    assert_eq!(refusal(&g, first, spell), Some(SpellRefusal::Building(temple)));
    g.city_set_num_real_building(c, temple, 1);
    assert_eq!(refusal(&g, first, spell), Some(SpellRefusal::StateReligion(overlords)));
    if !g.player_is_state_religion(US) {
        g.player_change_state_religion_count(US, 1);
    }
    g.player_set_last_state_religion(US, Some(overlords));
    let outside = add(&mut g, US, "UNIT_WARRIOR", 9, 8);
    assert_eq!(refusal(&g, outside, spell), Some(SpellRefusal::Building(temple)), "not in the city");
    let archer = add(&mut g, US, "UNIT_ARCHER", 5, 5);
    assert_eq!(refusal(&g, archer, spell), Some(SpellRefusal::UnitClass(d.t::<UnitClassType>("UNITCLASS_WARRIOR"))));
    g.players[US].gold = 59;
    assert_eq!(refusal(&g, first, spell), Some(SpellRefusal::Gold(60)));

    let population = g.cities[c].population;
    for (i, u) in casters.into_iter().enumerate() {
        // (An Ingenuity leader's conversions cost half, as its upgrades do.)
        let price = if i == 2 { 30 } else { 60 };
        g.players[US].upgrade_cost_modifier = if i == 2 { -50 } else { 0 };
        g.players[US].gold = 100;
        g.units[u].damage = 10;
        g.unit_set_level(u, 3);
        let drowns = units_of(&g, US, "UNIT_DROWN");
        order(&mut g, u, spell);
        assert!(!g.units.contains(u), "the caster is the Drown now");
        let new: Vec<UnitId> = units_of(&g, US, "UNIT_DROWN").into_iter().filter(|v| !drowns.contains(v)).collect();
        assert_eq!(new.len(), 1);
        let drown = new[0];
        assert_eq!(g.unit_plot(drown), at(&g, 5, 5));
        assert_eq!((g.units[drown].level, g.units[drown].damage), (3, 10), "the same unit");
        assert_eq!(g.unit_get_immobile_timer(drown), 1, "held until our next turn");
        assert!(has(&g, drown, "PROMOTION_UNDEAD") && has(&g, drown, "PROMOTION_WATER_WALKING"));
        cast_once(&g, drown, spell);
        assert_eq!(g.players[US].gold, 100 - price);
    }
    for u in [bystander, archer, outside] {
        assert!(g.units.contains(u), "no other unit changes");
    }
    assert_eq!(g.cities[c].population, population);
    assert_eq!(g.city_num_building(c, temple), 1);
}

/// (ffh/world_ritual_spells/lanun_khazad/tests.rs has the enemy at the other end, closed borders and
/// a unit that has moved.)
#[test]
fn entering_the_delve_is_not_the_turns_cast() {
    let spell = "SPELL_ENTER_THE_DELVE";
    let (mut g, _) = world("CIVILIZATION_KHAZAD");
    let (a, b) = (at(&g, 1, 1), at(&g, 10, 8));
    for q in [a, b] {
        g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
    }
    let travellers = [add(&mut g, US, "UNIT_WARRIOR", 1, 1), add(&mut g, US, "UNIT_WARRIOR", 1, 1)];
    let nowhere = SpellUnmet::Missing(Sought::DelveEnd);
    assert_eq!(unmet(&g, travellers[0], spell), nowhere, "no tunnel");
    g.delves.push((a, b));
    // One that has cast travels too.
    g.units[travellers[1]].has_casted = true;
    let gold = g.players[US].gold;
    for (i, u) in travellers.into_iter().enumerate() {
        order(&mut g, u, spell);
        assert_eq!(g.unit_plot(u), b);
        assert_eq!(g.units[u].moves, g.unit_max_moves(u), "its turn is over");
        assert_eq!(g.units[u].has_casted, i == 1, "it uses no cast");
        assert_eq!(unmet(&g, u, spell), nowhere, "without its moves");
        assert_eq!(g.map.plots[a].units.len(), 1 - i, "it travels alone");
    }
    assert_eq!(g.players[US].gold, gold);
}

#[test]
fn feed_sacrifices_the_lowest_bloodpet_of_the_tile_and_heals_20() {
    let spell = "SPELL_FEED";
    let (mut g, _) = world("CIVILIZATION_CALABIM");
    g.players[US].human = true;
    let bloodpet = g.d.t::<UnitType>("UNIT_BLOODPET");
    let vampire = add(&mut g, US, "UNIT_VAMPIRE", 9, 2);
    let away = add(&mut g, US, "UNIT_BLOODPET", 10, 2);
    g.units[vampire].damage = 50;
    assert_eq!(refusal(&g, vampire, spell), Some(SpellRefusal::UnitInStack(bloodpet)), "none on the tile");
    let veteran = add(&mut g, US, "UNIT_BLOODPET", 9, 2);
    let novice = add(&mut g, US, "UNIT_BLOODPET", 9, 2);
    let warrior = add(&mut g, US, "UNIT_WARRIOR", 9, 2);
    g.units[warrior].damage = 40;
    g.unit_set_level(veteran, 3);
    g.unit_set_level(novice, 2);
    g.unit_set_level(away, 1);
    g.units[vampire].damage = 0;
    assert_eq!(unmet(&g, vampire, spell), SpellUnmet::CasterUndamaged);

    g.units[vampire].damage = 50;
    let gold = g.players[US].gold;
    order(&mut g, vampire, spell);
    assert_eq!(g.units[vampire].damage, 30);
    assert!(!g.units.contains(novice), "the lowest level goes");
    assert!(g.units.contains(veteran) && g.units.contains(away));
    assert_eq!(g.units[warrior].damage, 40, "the caster alone heals");
    cast_once(&g, vampire, spell);
    assert_eq!(refusal(&g, vampire, spell), Some(SpellRefusal::HasCast));

    // Next turn: no more than it lacks.
    g.units[vampire].has_casted = false;
    g.units[vampire].damage = 5;
    order(&mut g, vampire, spell);
    assert_eq!(g.units[vampire].damage, 0);
    assert!(!g.units.contains(veteran) && g.units.contains(away));
    assert_eq!(g.players[US].gold, gold);
}

#[test]
fn two_wolves_of_the_tile_form_a_wolf_pack() {
    let spell = "SPELL_FORM_WOLF_PACK";
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let strangers = [add(&mut g, US, "UNIT_WOLF", 9, 2), add(&mut g, US, "UNIT_WOLF", 9, 2)];
    let only = g.d.t::<CivilizationType>("CIVILIZATION_DOVIELLO");
    assert_eq!(refusal(&g, strangers[0], spell), Some(SpellRefusal::Civilization(only)));

    let (mut g, _) = world("CIVILIZATION_DOVIELLO");
    let wolf = add(&mut g, US, "UNIT_WOLF", 9, 2);
    let away = add(&mut g, US, "UNIT_WOLF", 10, 2);
    let warrior = add(&mut g, US, "UNIT_WARRIOR", 9, 2);
    let two = SpellUnmet::Missing(Sought::Units(g.d.t::<UnitType>("UNIT_WOLF"), 2));
    assert_eq!(unmet(&g, wolf, spell), two, "one on the tile");
    let mate = add(&mut g, US, "UNIT_WOLF", 9, 2);
    g.unit_set_experience(wolf, 3, -1);
    g.unit_set_experience(mate, 4, -1);
    let gold = g.players[US].gold;
    order(&mut g, wolf, spell);
    assert!(!g.units.contains(wolf) && !g.units.contains(mate), "both are used up");
    let packs = units_of(&g, US, "UNIT_WOLF_PACK");
    assert_eq!(packs.len(), 1);
    assert_eq!(g.unit_plot(packs[0]), at(&g, 9, 2));
    assert_eq!(g.units[packs[0]].experience, 7, "their experience together");
    assert!(g.units.contains(away) && g.units.contains(warrior));
    assert_eq!(g.players[US].gold, gold);
}

#[test]
fn gift_vampirism_reaches_our_worthy_living_units_of_the_tile() {
    let spell = "SPELL_GIFT_VAMPIRISM";
    let (mut g, _) = world("CIVILIZATION_CALABIM");
    let vampire = add(&mut g, US, "UNIT_VAMPIRE", 9, 2);
    let leveled = |g: &mut Game, p: PlayerId, name: &str, x: i32, level: i32| {
        let u = add(g, p, name, x, 2);
        g.unit_set_level(u, level);
        assert!(!has(g, u, "PROMOTION_VAMPIRE"));
        u
    };
    let demon = leveled(&mut g, US, "UNIT_WARRIOR", 9, 6);
    give(&mut g, demon, &["PROMOTION_DEMON"]);
    let unworthy = [
        demon,
        leveled(&mut g, US, "UNIT_WARRIOR", 9, 5),
        leveled(&mut g, US, "UNIT_MOROI", 9, 3),
        leveled(&mut g, US, "UNIT_WARRIOR", 10, 6),
        leveled(&mut g, THEM, "UNIT_WARRIOR", 9, 6),
    ];
    let candidate = Sought::VampirismCandidate(g.d.t::<PromotionType>("PROMOTION_VAMPIRE"), g.d.t::<UnitType>("UNIT_MOROI"));
    assert_eq!(unmet(&g, vampire, spell), SpellUnmet::Missing(candidate));

    let worthy = [leveled(&mut g, US, "UNIT_WARRIOR", 9, 6), leveled(&mut g, US, "UNIT_MOROI", 9, 4)];
    assert_eq!(
        refusal(&g, worthy[0], spell),
        Some(SpellRefusal::Promotion(g.d.t::<PromotionType>("PROMOTION_VAMPIRE"))),
        "only a vampire gives it"
    );
    let gold = g.players[US].gold;
    order(&mut g, vampire, spell);
    for u in worthy {
        assert!(has(&g, u, "PROMOTION_VAMPIRE"));
        assert!(!g.units[u].has_casted);
    }
    for u in unworthy {
        assert!(!has(&g, u, "PROMOTION_VAMPIRE"));
    }
    assert!(has(&g, vampire, "PROMOTION_VAMPIRE"), "the caster keeps its own");
    cast_once(&g, vampire, spell);
    // Nobody is left to give it to.
    g.units[vampire].has_casted = false;
    assert_eq!(unmet(&g, vampire, spell), SpellUnmet::Missing(candidate));
    assert_eq!(g.players[US].gold, gold);
}

#[test]
fn hasturs_razor_deals_the_damage_out_anew_within_a_tile() {
    let spell = "SPELL_HASTURS_RAZOR";
    let (mut g, _) = world("CIVILIZATION_LANUN");
    g.players[US].human = true;
    war(&mut g);
    let hemah = add(&mut g, US, "UNIT_HEMAH", 8, 2);
    let ours = add(&mut g, US, "UNIT_WARRIOR", 7, 1);
    let mate = add(&mut g, US, "UNIT_WARRIOR", 8, 2);
    let enemy = add(&mut g, THEM, "UNIT_WARRIOR", 9, 3);
    let far = add(&mut g, THEM, "UNIT_WARRIOR", 10, 2);
    g.units[far].damage = 45;
    assert_eq!(unmet(&g, hemah, spell), SpellUnmet::Missing(Sought::Damaged(1)), "two tiles away");

    let gold = g.players[US].gold;
    let dealt = [(hemah, 0), (ours, 60), (mate, 25), (enemy, 0)];
    let mut seen = vec![Vec::new(); dealt.len()];
    for _ in 0..100 {
        for (u, damage) in dealt {
            g.units[u].damage = damage;
        }
        g.units[hemah].has_casted = false;
        order(&mut g, hemah, spell);
        cast_once(&g, hemah, spell);
        for (i, (u, _)) in dealt.into_iter().enumerate() {
            seen[i].push(g.units[u].damage);
        }
        assert_eq!(g.units[far].damage, 45, "out of range");
    }
    // Each unit, friend or enemy, draws one of the damages there were.
    for mut damages in seen {
        damages.sort();
        damages.dedup();
        assert_eq!(damages, [0, 25, 60]);
    }
    assert_eq!(refusal(&g, hemah, spell), Some(SpellRefusal::HasCast));
    assert_eq!(g.players[US].gold, gold);
}

#[test]
fn a_healing_salve_heals_and_cures_its_holder_and_is_used_up() {
    let spell = "SPELL_HEALING_SALVE";
    let ailments = ["PROMOTION_DISEASED", "PROMOTION_PLAGUED", "PROMOTION_POISONED", "PROMOTION_WITHERED"];
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    g.players[US].human = true;
    let holder = add(&mut g, US, "UNIT_WARRIOR", 9, 2);
    let mate = add(&mut g, US, "UNIT_WARRIOR", 9, 2);
    g.units[holder].damage = 70;
    g.units[mate].damage = 70;
    let salve = g.d.t::<PromotionType>("PROMOTION_HEALING_SALVE");
    assert_eq!(refusal(&g, holder, spell), Some(SpellRefusal::Promotion(salve)));
    give(&mut g, holder, &["PROMOTION_HEALING_SALVE", "PROMOTION_BLESSED"]);
    for u in [holder, mate] {
        give(&mut g, u, &ailments);
    }
    g.units[holder].damage = 0;
    assert_eq!(unmet(&g, holder, spell), SpellUnmet::CasterUndamaged);

    g.units[holder].damage = 70;
    let gold = g.players[US].gold;
    order(&mut g, holder, spell);
    assert_eq!(g.units[holder].damage, 0);
    assert!(ailments.iter().all(|name| !has(&g, holder, name)));
    assert!(has(&g, holder, "PROMOTION_BLESSED"), "the rest stays");
    assert!(!g.units[holder].has_promotion[salve], "used up");
    cast_once(&g, holder, spell);
    assert_eq!(g.units[mate].damage, 70, "its holder alone");
    assert!(ailments.iter().all(|name| has(&g, mate, name)));
    assert_eq!(g.players[US].gold, gold);
}
