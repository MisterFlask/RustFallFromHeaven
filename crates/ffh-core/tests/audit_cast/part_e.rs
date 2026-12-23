//! Great-person cards' spells that need a scene of their own: cities to take, ruins, hills, builds
//! under way. What the older tests check in full is not repeated here: the Hill Clans' production
//! and their pact without vassal states (`cards_new_civs_2.rs`), a Cairn's defence in a battle
//! (`engagement/more_cards_tests.rs`), a caravan's save (`cards_map_rules.rs`).

use ffh_core::ffh::cards::map_rules::UNPACK_RANGE;
use ffh_core::ffh::cards::new_civs_2 as nc;
use ffh_core::ffh::cards::world as cards;
use ffh_core::ffh::cards::world_spells as ws;
use ffh_core::map::{Map, MapInitData};
use ffh_core::structs::SpellTarget;
use ffh_core::utils::{is_world_unit_class, is_world_wonder_class};
use ffh_core::{CityId, Game, GameSetup, PlayerId, PlotIdx, UnitId};
use ffh_data::*;

use crate::world::{world, US};

const THEM: PlayerId = PlayerId(1);

/// A 40x16 grassland without a city or a unit: player 0 the Bannor, player 1 the Ljosalfar; every
/// plot revealed to both; they have not met.
fn wide() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    for (slot, name) in ["CIVILIZATION_BANNOR", "CIVILIZATION_LJOSALFAR"].into_iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.units.ids() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 16, ..Default::default() }, np, nt);
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, d.t::<TerrainType>("TERRAIN_GRASS"), false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    reveal(&mut g);
    g
}

fn reveal(g: &mut Game) {
    for t in g.team_ids() {
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, t, true, false, None, false);
        }
    }
}

fn meet(g: &mut Game) {
    let (a, b) = (g.players[US].team, g.players[THEM].team);
    g.team_meet(a, b, false);
}

fn at_war(g: &Game) -> bool {
    g.at_war(g.players[US].team, g.players[THEM].team)
}

fn war(g: &mut Game) {
    let (a, b) = (g.players[US].team, g.players[THEM].team);
    g.team_declare_war(a, b, false, None);
    assert!(at_war(g));
}

fn teach(g: &mut Game, tech: TechType) {
    let team = g.players[US].team;
    if !g.team_is_has_tech(team, Some(tech)) {
        g.team_set_has_tech(team, tech, true, Some(US), false, false);
    }
}

/// Our team knows the card of `spell`.
fn learn(g: &mut Game, spell: &str) -> SpellType {
    let s = g.d.t::<SpellType>(spell);
    let card = g.d.spells[s].tech_prereq.expect("a card's spell");
    teach(g, card);
    s
}

fn plot(g: &Game, x: i32, y: i32) -> PlotIdx {
    g.map.plot_xy(x, y).expect("on the map")
}

fn unit(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    g.player_init_unit(p, t, x, y, None, None)
}

fn build(g: &mut Game, c: CityId, name: &str) -> BuildingType {
    let b = g.d.t::<BuildingType>(name);
    g.city_set_num_real_building(c, b, 1);
    b
}

fn city_at(g: &Game, x: i32, y: i32) -> Option<CityId> {
    g.map.plots[plot(g, x, y)].plot_city
}

/// Every unit that died with delay gone (a sacrificed caster, a unit that changed hands), as at the
/// end of the order.
fn flush(g: &mut Game) {
    for u in g.units.ids() {
        if g.units.contains(u) {
            g.unit_do_delayed_death(u);
        }
    }
}

/// What a cast by any unit leaves alone: the caster's place, moves and health, and our gold.
#[derive(Debug, PartialEq)]
struct Caster {
    at: PlotIdx,
    moves: i32,
    damage: i32,
    gold: i32,
}

fn caster(g: &Game, u: UnitId) -> Caster {
    assert!(g.units.contains(u) && !g.units[u].death_delay, "the caster lives");
    Caster { at: g.unit_plot(u), moves: g.unit_moves_left(u), damage: g.units[u].damage, gold: g.players[US].gold }
}

/// After a card's world spell: the caster has cast this turn, the spell is spent for good.
fn spent(g: &mut Game, u: UnitId, spell: SpellType) {
    assert!(g.units[u].has_casted, "its cast of the turn");
    assert_eq!(g.players[US].once_spells.iter().filter(|&&s| s == spell).count(), 1);
    g.units[u].has_casted = false;
    assert!(!g.unit_can_cast(u, spell, false), "once a game");
}

#[test]
fn cultural_annexation_takes_one_city_and_keeps_the_peace() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    reveal(&mut g);
    meet(&mut g);
    // Their capital 3 tiles from our borders (x and y 4..=6), a city as near, a city farther off.
    let capital = g.player_init_city(THEM, 9, 5, true, true);
    let near = g.player_init_city(THEM, 5, 9, true, true);
    let far = g.player_init_city(THEM, 11, 0, true, true);
    assert!(g.city_is_capital(capital));
    let granary = build(&mut g, near, "BUILDING_GRANARY");
    g.city_set_population(near, 4);
    let u = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let spell = g.d.t::<SpellType>("SPELL_CULTURAL_ANNEXATION");
    let q = g.city_plot(near);
    for c in [capital, near, far] {
        let q = g.city_plot(c);
        for p in g.player_ids() {
            g.map.plots[q].culture[p] = 0;
        }
        g.map.plots[q].culture[THEM] = 70;
        g.map.plots[q].culture[US] = 30;
    }
    let target = SpellTarget::City(near);
    assert!(!g.unit_can_cast_at(u, spell, target), "without the card");
    learn(&mut g, "SPELL_CULTURAL_ANNEXATION");
    g.map.plots[q].culture[US] = 29;
    assert!(g.unit_spell_targets(u, spell).is_empty(), "less than 30%, a capital, more than 3 tiles away");
    g.map.plots[q].culture[US] = 30;
    assert_eq!(g.unit_spell_targets(u, spell), vec![target], "30% is enough");
    assert!(g.unit_can_cast_at(u, spell, target));

    let before = caster(&g, u);
    let their_gold = g.players[THEM].gold;
    g.unit_cast_at(u, spell, target);
    let c = city_at(&g, 5, 9).expect("the city stands");
    assert_eq!(g.cities[c].owner, US);
    assert_eq!(g.cities[c].population, 4);
    assert_eq!(g.city_num_building(c, granary), 1, "with its buildings");
    assert_eq!(g.players[THEM].cities, vec![capital, far], "the others stay");
    assert!(!at_war(&g), "no war");
    assert_eq!(g.players[THEM].ai_attitude_extra[US], ws::CITY_TAKEN_ATTITUDE);
    assert_eq!(g.players[THEM].gold, their_gold);
    assert_eq!(caster(&g, u), before);
    spent(&mut g, u, spell);
}

/// A barbarian city can be annexed; one that is a stronghold cannot.
#[test]
fn cultural_annexation_takes_a_barbarian_city_but_no_stronghold() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    reveal(&mut g);
    let barbarians = g.barbarian_player();
    // (The barbarians' first city is their capital: it is the far one.)
    g.player_init_city(barbarians, 11, 0, true, true);
    let c = g.player_init_city(barbarians, 9, 5, true, true);
    let u = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let spell = learn(&mut g, "SPELL_CULTURAL_ANNEXATION");
    let q = g.city_plot(c);
    g.map.plots[q].culture[US] = 10_000;
    g.map.plots[q].culture[barbarians] = 0;
    let target = SpellTarget::City(c);
    g.cities[c].wonder = Some(g.d.t::<TechType>("TECH_CARD_GILDED_LEGION"));
    assert!(g.city_is_stronghold(c));
    assert!(!g.unit_can_cast_at(u, spell, target), "a stronghold");
    g.cities[c].wonder = None;
    assert!(g.unit_can_cast_at(u, spell, target));
    g.unit_cast_at(u, spell, target);
    assert_eq!(city_at(&g, 9, 5).map(|c| g.cities[c].owner), Some(US));
}

#[test]
fn sing_the_stones_raises_every_ruin_near_the_borders() {
    let (mut g, home) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    meet(&mut g);
    let ruins = d.t::<ImprovementType>("IMPROVEMENT_CITY_RUINS");
    let u = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let spell = learn(&mut g, "SPELL_SING_THE_STONES");
    assert!(!g.unit_can_cast(u, spell, false), "no ruins");
    let ours = [plot(&g, 9, 5), plot(&g, 5, 9)];
    let far = plot(&g, 11, 0);
    g.plot_set_improvement_type(ours[0], Some(ruins));
    let team = g.players[US].team;
    g.plot_set_revealed(ours[0], team, false, false, None, false);
    assert!(!g.unit_can_cast(u, spell, false), "ruins we have not seen");
    g.plot_set_revealed(ours[0], team, true, false, None, false);
    assert!(g.unit_can_cast(u, spell, false));
    // An enemy on the ruins, in sight of a scout of ours.
    unit(&mut g, US, "UNIT_SCOUT", 8, 6);
    let enemy = unit(&mut g, THEM, "UNIT_WARRIOR", 9, 5);
    war(&mut g);
    assert!(!g.unit_can_cast(u, spell, false), "an enemy unit on them");
    g.unit_kill(enemy, false, None);
    reveal(&mut g);
    g.plot_set_improvement_type(ours[1], Some(ruins));
    g.plot_set_improvement_type(far, Some(ruins));
    assert!(g.unit_can_cast(u, spell, false));

    let before = caster(&g, u);
    let home_population = g.cities[home].population;
    g.unit_cast(u, spell);
    for q in ours {
        let c = g.map.plots[q].plot_city.expect("a city on the ruins");
        assert_eq!((g.cities[c].owner, g.cities[c].population), (US, 3));
        assert_ne!(g.map.plots[q].improvement_type, Some(ruins));
    }
    assert_eq!(g.players[US].cities.len(), 3);
    assert_eq!(g.cities[home].population, home_population);
    assert!(g.map.plots[far].plot_city.is_none(), "more than 3 tiles from the borders");
    assert_eq!(g.map.plots[far].improvement_type, Some(ruins));
    assert_eq!(caster(&g, u), before);
    spent(&mut g, u, spell);
}

#[test]
fn the_usurpers_crown_takes_a_third_of_the_cities_with_buildings_and_garrisons() {
    let mut g = wide();
    let d = g.d;
    g.player_init_city(US, 2, 8, true, true);
    let u = unit(&mut g, US, "UNIT_WARRIOR", 2, 8);
    let spell = learn(&mut g, "SPELL_USURPERS_CROWN");
    // The capital first; by distance from it the last three are the farthest.
    let sites = [(10, 8), (14, 8), (14, 3), (18, 8), (18, 3), (22, 8), (22, 3), (26, 8), (26, 3)];
    for (x, y) in &sites[..7] {
        g.player_init_city(THEM, *x, *y, true, true);
    }
    meet(&mut g);
    assert!(g.unit_spell_targets(u, spell).is_empty(), "seven cities");
    for (x, y) in &sites[7..] {
        g.player_init_city(THEM, *x, *y, true, true);
    }
    let target = SpellTarget::Player(THEM);
    assert_eq!(g.unit_spell_targets(u, spell), vec![target]);
    let (seceding, staying) = (&sites[6..], &sites[..6]);
    let granary = {
        let c = city_at(&g, 26, 8).unwrap();
        g.city_set_population(c, 5);
        build(&mut g, c, "BUILDING_GRANARY")
    };
    unit(&mut g, THEM, "UNIT_WARRIOR", 26, 8);
    let home_guard = unit(&mut g, THEM, "UNIT_WARRIOR", 10, 8);
    let hero = nc::usurper_unit(&g, THEM).expect("a melee unit");
    assert_eq!(d.units[hero].unit_combat_type, d.ty::<UnitCombatType>("UNITCOMBAT_MELEE"));
    assert!(g.unit_can_cast_at(u, spell, target));

    let before = caster(&g, u);
    let their_gold = g.players[THEM].gold;
    let np = cards::next_player(&g);
    g.unit_cast_at(u, spell, target);
    // (The garrison is made anew as the Usurper's: the old units die at the end of the order.)
    flush(&mut g);
    assert!(g.players[np].alive);
    assert_eq!(g.player_get_civilization_type(np), g.player_get_civilization_type(THEM));
    assert_eq!(g.player_get_leader_type(np), Some(d.t::<LeaderHeadType>("LEADER_USURPER")));
    for &(x, y) in seceding {
        assert_eq!(city_at(&g, x, y).map(|c| g.cities[c].owner), Some(np), "({x}, {y}) secedes");
    }
    for &(x, y) in staying {
        assert_eq!(city_at(&g, x, y).map(|c| g.cities[c].owner), Some(THEM), "({x}, {y}) stays");
    }
    let c = city_at(&g, 26, 8).unwrap();
    assert_eq!(g.city_num_building(c, granary), 1, "with its buildings");
    assert_eq!(g.cities[c].population, 5);
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let garrison: Vec<PlayerId> = g.map.plots[plot(&g, 26, 8)].units.iter().filter(|&&v| g.units[v].unit_type == warrior && !g.unit_is_hero(v)).map(|&v| g.units[v].owner).collect();
    assert_eq!(garrison, vec![np], "with its garrison");
    assert_eq!(g.units[home_guard].owner, THEM);
    let heroes: Vec<UnitId> = g.players[np].units.iter().copied().filter(|&v| g.unit_is_hero(v)).collect();
    assert_eq!(heroes.len(), 1);
    assert_eq!(g.units[heroes[0]].unit_type, hero, "the best melee unit");
    assert_eq!(g.players[np].ai_attitude_extra[US], nc::ATTITUDE);
    assert_eq!(g.players[np].ai_attitude_extra[THEM], nc::USURPER_GRUDGE);
    assert!(!at_war(&g));
    assert_eq!(g.players[THEM].gold, their_gold);
    assert_eq!(g.players[US].cities.len(), 1);
    assert_eq!(caster(&g, u), before);
    spent(&mut g, u, spell);
}

#[test]
fn raise_the_cairn_makes_a_permanent_cairn_of_the_golem() {
    let (mut g, _) = world("CIVILIZATION_LUCHUIRP");
    let d = g.d;
    meet(&mut g);
    teach(&mut g, d.t("TECH_MINING"));
    let spell = d.t::<SpellType>("SPELL_RAISE_THE_CAIRN");
    let cairn = d.t::<ImprovementType>("IMPROVEMENT_CAIRN");
    let mine = d.t::<BuildType>("BUILD_MINE");
    // One hill of nobody's, one of ours.
    for (x, y, owner) in [(9, 5, None), (6, 5, Some(US))] {
        let q = plot(&g, x, y);
        assert_eq!(g.map.plots[q].owner, owner);
        let golem = unit(&mut g, US, "UNIT_CAIRN_GOLEM", x, y);
        let friend = unit(&mut g, US, "UNIT_WARRIOR", x, y);
        assert!(!g.unit_can_cast(golem, spell, false), "flat land");
        g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
        assert!(!g.unit_can_cast(friend, spell, false), "the golem's only");
        g.plot_set_improvement_type(q, Some(d.t("IMPROVEMENT_MINE")));
        assert!(!g.unit_can_cast(golem, spell, false), "an improvement");
        g.plot_set_improvement_type(q, None);
        g.plot_set_bonus_type(q, Some(d.t("BONUS_MANA")));
        assert!(!g.unit_can_cast(golem, spell, false), "mana");
        g.plot_set_bonus_type(q, None);
        if owner.is_none() {
            g.map.plots[q].owner = Some(THEM);
            assert!(!g.unit_can_cast(golem, spell, false), "another's hill");
            g.map.plots[q].owner = None;
            assert!(g.player_can_found(US, x, y, false));
        } else {
            assert!(g.plot_can_build(q, mine, US, false));
        }
        assert!(g.unit_can_cast(golem, spell, false));

        let before = caster(&g, friend);
        let sight = g.unit_visibility_range(friend);
        g.unit_cast(golem, spell);
        flush(&mut g);
        assert_eq!(g.map.plots[q].improvement_type, Some(cairn));
        assert!(!g.units.contains(golem), "the golem is used up");
        assert_eq!(g.unit_visibility_range(friend), sight + 2);
        assert!(!g.units[friend].has_casted);
        assert_eq!(caster(&g, friend), before);
        assert!(!g.plot_can_build(q, mine, US, false), "no other improvement");
        assert!(!g.player_can_found(US, x, y, false), "no city");
    }
}

/// Two cities of theirs next to our Charge at (8, 5), the second with one guard more.
fn charge() -> (Game, UnitId, [CityId; 2]) {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    reveal(&mut g);
    meet(&mut g);
    let a = g.player_init_city(THEM, 9, 4, true, true);
    let b = g.player_init_city(THEM, 9, 6, true, true);
    for c in [a, b] {
        g.city_fill_guards(c);
    }
    let guard = g.city_guard_type(b);
    g.player_init_unit(THEM, guard, 9, 6, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
    let card = g.d.t::<TechType>("TECH_CARD_POWDER_CHARGE");
    teach(&mut g, card);
    let u = unit(&mut g, US, "UNIT_POWDER_CHARGE", 8, 5);
    (g, u, [a, b])
}

#[test]
fn detonate_kills_the_guards_of_the_best_guarded_city() {
    let (mut g, u, [a, b]) = charge();
    let spell = g.d.t::<SpellType>("SPELL_POWDER_CHARGE");
    let soldier = unit(&mut g, THEM, "UNIT_AXEMAN", 9, 6);
    let bystander = unit(&mut g, US, "UNIT_WARRIOR", 8, 5);
    let guards = (g.city_guard_units(a).len(), g.city_guard_units(b).len());
    assert!(guards.0 > 0 && guards.1 == guards.0 + 1, "{guards:?}");
    assert!(!g.unit_can_cast(u, spell, false), "at peace");
    war(&mut g);
    assert!(!g.unit_can_cast(bystander, spell, false), "the Charge's only");
    assert!(g.unit_can_cast(u, spell, false));
    let before = caster(&g, bystander);
    let population = g.cities[b].population;
    g.unit_cast(u, spell);
    flush(&mut g);
    assert!(g.city_guard_units(b).is_empty(), "every guard of the city with the most");
    assert_eq!(g.city_guard_units(a).len(), guards.0, "the other city's live");
    assert!(g.units.contains(soldier) && g.units[soldier].damage == 0, "no guard: untouched");
    assert_eq!((g.cities[b].owner, g.cities[b].population), (THEM, population), "no battle");
    assert!(!g.units.contains(u), "the Charge is used up");
    assert_eq!(caster(&g, bystander), before);
}

#[test]
fn detonate_wants_a_full_war_and_works_on_the_barbarians() {
    let (mut g, u, _) = charge();
    let spell = g.d.t::<SpellType>("SPELL_POWDER_CHARGE");
    let (t0, t1) = (g.players[US].team, g.players[THEM].team);
    assert!(g.team_can_declare_raid(t0, t1));
    g.team_declare_raid(t0, t1, false);
    assert!(g.team_in_raid_war(t0, t1));
    assert!(!g.unit_can_cast(u, spell, false), "a raid war");

    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let barbarians = g.barbarian_player();
    let team = g.players[barbarians].team;
    if !g.at_war(t0, team) {
        g.team_declare_war(t0, team, false, None);
    }
    let c = g.player_init_city(barbarians, 9, 5, true, true);
    g.city_fill_guards(c);
    assert!(!g.city_guard_units(c).is_empty());
    let u = unit(&mut g, US, "UNIT_POWDER_CHARGE", 8, 5);
    assert!(g.unit_can_cast(u, spell, false));
    g.unit_cast(u, spell);
    flush(&mut g);
    assert!(g.city_guard_units(c).is_empty() && !g.units.contains(u));
}

#[test]
fn the_hill_clans_wake_on_the_hills_nearest_the_capital() {
    let mut g = wide();
    let d = g.d;
    g.player_init_city(US, 4, 7, true, true);
    let u = unit(&mut g, US, "UNIT_WARRIOR", 4, 7);
    let spell = learn(&mut g, "SPELL_WAKE_THE_HILL_CLANS");
    let hills = |g: &mut Game, x0: i32| {
        for x in x0..x0 + 5 {
            for y in 5..10 {
                let q = plot(g, x, y);
                g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
            }
        }
    };
    assert!(!g.unit_can_cast(u, spell, false), "no hills");
    hills(&mut g, 28);
    hills(&mut g, 12);
    assert!(g.unit_can_cast(u, spell, false));

    let before = caster(&g, u);
    let np = cards::next_player(&g);
    g.unit_cast(u, spell);
    assert!(g.players[np].alive);
    assert_eq!(g.player_get_civilization_type(np), Some(d.t::<CivilizationType>("CIVILIZATION_HILL_CLANS")));
    let cities = g.players[np].cities.clone();
    assert_eq!(cities.len(), 2);
    let (giant, thrumm) = (d.t::<UnitType>("UNIT_CLAN_GIANT"), d.t::<UnitType>("UNIT_THRUMM"));
    let palisade = d.t::<BuildingType>("BUILDING_PALISADE");
    let count = |g: &Game, c: CityId, t: UnitType| g.map.plots[g.city_plot(c)].units.iter().filter(|&&v| g.units[v].owner == np && g.units[v].unit_type == t).count();
    for (i, &c) in cities.iter().enumerate() {
        let q = g.city_plot(c);
        let (x, y) = g.map.xy(q);
        assert!((12..17).contains(&x) && (5..10).contains(&y), "on the nearer hills, not at ({x}, {y})");
        assert!(g.plot_is_hills(q));
        assert_eq!(g.city_num_building(c, palisade), 1);
        assert_eq!(count(&g, c, giant), 2, "two Hill Giants each");
        assert_eq!(count(&g, c, thrumm), usize::from(i == 0), "Thrumm in the first");
    }
    let hero = g.players[np].units.iter().copied().find(|&v| g.units[v].unit_type == thrumm).unwrap();
    assert!(g.unit_is_hero(hero));
    let (ours, theirs) = (g.players[US].team, g.players[np].team);
    assert!(g.teams[theirs].vassal[ours], "our vassal");
    assert!(!g.teams[theirs].defensive_pact[ours], "the pact is for a game without vassals");
    assert_eq!(g.players[US].cities.len(), 1);
    assert_eq!(caster(&g, u), before);
    spent(&mut g, u, spell);
}

#[test]
fn a_city_packs_up_and_unpacks_twelve_tiles_away() {
    let mut g = wide();
    let d = g.d;
    let (pack, unpack) = (d.t::<SpellType>("SPELL_PACK_UP"), d.t::<SpellType>("SPELL_UNPACK"));
    let capital = g.player_init_city(US, 4, 8, true, true);
    let c = g.player_init_city(US, 12, 8, true, true);
    let u = unit(&mut g, US, "UNIT_WARRIOR", 12, 8);
    let in_capital = unit(&mut g, US, "UNIT_WARRIOR", 4, 8);
    g.city_set_population(c, 6);
    let granary = build(&mut g, c, "BUILDING_GRANARY");
    g.city_set_culture_times100(c, US, 5_000_000, true, false);
    let name = g.cities[c].name.clone();
    assert!(!g.unit_can_cast(u, pack, false), "no Wheeled City");
    let wheels = build(&mut g, c, "BUILDING_WHEELED_CITY");
    build(&mut g, capital, "BUILDING_WHEELED_CITY");
    assert!(!g.unit_can_cast(in_capital, pack, false), "the capital");
    g.city_set_num_real_building(capital, wheels, 0);
    let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
    g.set_holy_city(order, Some(c), false);
    assert!(!g.unit_can_cast(u, pack, false), "a holy city");
    g.set_holy_city(order, None, false);
    assert!(g.unit_can_cast(u, pack, false));

    let before = caster(&g, u);
    g.unit_cast(u, pack);
    let q = plot(&g, 12, 8);
    assert!(g.map.plots[q].plot_city.is_none(), "the city is gone");
    assert_eq!(g.map.plots[q].improvement_type, None, "and leaves no ruins");
    assert_eq!(g.players[US].cities, vec![capital]);
    assert_eq!(caster(&g, u), before);
    let caravan = d.t::<UnitType>("UNIT_CITY_CARAVAN");
    let v = *g.map.plots[q].units.iter().find(|&&v| g.units[v].unit_type == caravan).expect("a City Caravan on its tile");
    assert_eq!(g.units[v].owner, US);
    let carried = g.units[v].packed_city.as_ref().expect("it carries the city");
    assert_eq!(carried.population, 6);
    for b in [granary, wheels] {
        assert!(carried.buildings.iter().any(|x| x.building == b && x.count == 1));
    }

    assert!(!g.unit_can_cast(u, unpack, false), "the caravan's only");
    g.unit_set_xy(v, 6, 8, false);
    assert!(!g.unit_can_cast(v, unpack, false), "too near another city");
    g.unit_set_xy(v, 12 + UNPACK_RANGE + 1, 8, false);
    assert!(!g.unit_can_cast(v, unpack, false), "13 tiles away");
    g.unit_set_xy(v, 12 + UNPACK_RANGE, 8, false);
    assert!(g.unit_can_cast(v, unpack, false));
    let gold = g.players[US].gold;
    g.unit_cast(v, unpack);
    flush(&mut g);
    let c = city_at(&g, 24, 8).expect("the city is refounded");
    assert_eq!((g.cities[c].owner, g.cities[c].population), (US, 6));
    assert_eq!(g.cities[c].name, name);
    for b in [granary, wheels] {
        assert_eq!(g.city_num_building(c, b), 1, "with its buildings");
    }
    assert!(g.cities[c].culture[US] < 5_000_000, "its culture is lost");
    assert!(!g.units.contains(v), "the caravan is used up");
    assert_eq!(g.players[US].gold, gold);
    assert_eq!(g.players[US].cities.len(), 2);
}

/// The first world wonder city `c` can build, once we know its tech, that the Bazaar may buy.
fn wonder_to_build(g: &mut Game, c: CityId) -> BuildingType {
    let d = g.d;
    let wonders: Vec<BuildingType> = d
        .buildings
        .keys()
        .filter(|&b| d.buildings[b].production_cost > 0 && d.buildings[b].building_class_type.is_some_and(|k| is_world_wonder_class(d, k) && !ws::is_victory_wonder(d, k)))
        .collect();
    for b in wonders {
        if let Some(t) = d.buildings[b].prereq_and_tech {
            teach(g, t);
        }
        if g.city_can_construct(c, b, false, false, false) {
            return b;
        }
    }
    panic!("no world wonder to build");
}

#[test]
fn the_bazaar_completes_a_wonder_for_three_gold_a_hammer() {
    let (mut g, c) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let other = g.player_init_city(US, 9, 5, true, true);
    let u = unit(&mut g, US, "UNIT_WARRIOR", 7, 7);
    let spell = learn(&mut g, "SPELL_BAZAAR_OF_WONDERS");
    let granary = d.t::<BuildingType>("BUILDING_GRANARY");
    teach(&mut g, d.t("TECH_AGRICULTURE"));
    for x in [c, other] {
        g.city_push_order(x, OrderType::ORDER_CONSTRUCT, granary.i(), -1, false, false, false, true);
    }
    g.players[US].gold = 100_000;
    assert!(!g.unit_can_cast(u, spell, false), "no city builds a wonder");
    for name in ["BUILDING_TOWER_OF_MASTERY", "BUILDING_TOWER_OF_DIVINATION", "BUILDING_ALTAR_OF_THE_LUONNOTAR"] {
        let b = d.t::<BuildingType>(name);
        g.city_push_order(c, OrderType::ORDER_CONSTRUCT, b.i(), -1, false, false, false, true);
        assert_eq!(g.city_production_building(c), Some(b));
        assert!(!g.unit_can_cast(u, spell, false), "{name} is not for sale");
        g.city_pop_order(c, 0, false, false);
    }
    assert_eq!(g.city_production_building(c), Some(granary));
    let wonder = wonder_to_build(&mut g, c);
    g.city_push_order(c, OrderType::ORDER_CONSTRUCT, wonder.i(), -1, false, false, false, false);
    g.cities[c].building_production[wonder] = 30;
    let price = 3 * (g.city_production_needed(c) - 30);
    let target = SpellTarget::City(c);
    g.players[US].gold = price - 1;
    assert!(!g.unit_can_cast(u, spell, false), "a gold short");
    g.players[US].gold = price;
    assert_eq!(g.unit_spell_targets(u, spell), vec![target]);
    assert!(g.spell_target_label(u, spell, target).ends_with(&format!("Price: {price} gold")));

    let before = caster(&g, u);
    g.unit_cast_at(u, spell, target);
    assert_eq!(g.city_num_building(c, wonder), 1, "completed at once");
    assert_eq!(caster(&g, u), Caster { gold: 0, ..before });
    for x in [c, other] {
        assert_eq!(g.city_production_building(x), Some(granary), "the other builds go on");
        assert_eq!((g.city_num_building(x, granary), g.cities[x].building_production[granary]), (0, 0));
    }
    spent(&mut g, u, spell);
}

#[test]
fn the_gilded_legion_chooses_one_civilization_for_its_city() {
    let mut g = wide();
    let d = g.d;
    let c = g.player_init_city(US, 5, 5, true, true);
    let other = g.player_init_city(US, 12, 5, true, true);
    g.player_init_city(THEM, 20, 5, true, true);
    let u = unit(&mut g, US, "UNIT_AXEMAN", 5, 5);
    let outside = unit(&mut g, US, "UNIT_AXEMAN", 12, 5);
    let spell = learn(&mut g, "SPELL_GILDED_LEGION");
    let ljosalfar = d.t::<CivilizationType>("CIVILIZATION_LJOSALFAR");
    // The Ljosalfar's own unit of the Axeman's class, with its prerequisites but the tech.
    let swordsman = d.t::<UnitType>("UNIT_SWORDSMAN");
    let class = d.units[swordsman].unit_class_type.unwrap();
    assert_eq!(d.civ_unit(ljosalfar, class), Some(swordsman));
    let tech = d.units[swordsman].prereq_and_tech.expect("a tech");
    let team = g.players[US].team;
    g.team_set_has_tech(team, tech, false, None, false, false);
    build(&mut g, c, "BUILDING_TRAINING_YARD");
    meet(&mut g);
    assert!(!g.unit_can_cast(u, spell, false), "no Gilded Legion Hall");
    build(&mut g, c, "BUILDING_GILDED_LEGION");
    assert!(!g.unit_can_cast(outside, spell, false), "in the city with it only");
    let target = SpellTarget::Player(THEM);
    let theirs = g.players[THEM].team;
    g.teams[team].has_met[theirs] = false;
    assert!(!g.unit_can_cast(u, spell, false), "nobody met");
    g.teams[team].has_met[theirs] = true;
    assert_eq!(g.unit_spell_targets(u, spell), vec![target]);
    assert!(g.unit_can_cast_at(u, spell, target));
    assert!(!g.city_offers_unit(c, swordsman));

    let before = caster(&g, u);
    g.unit_cast_at(u, spell, target);
    assert_eq!(g.cities[c].legion_civ, Some(ljosalfar));
    assert_eq!(g.cities[other].legion_civ, None);
    for class in d.unit_classes.keys() {
        let Some(t) = d.civ_unit(ljosalfar, class) else { continue };
        // The Polar Bear's class names it, but the unit is of the Bear's class (as in FFH2).
        if d.units[t].unit_class_type != Some(class) {
            continue;
        }
        if is_world_unit_class(d, class) {
            assert_eq!(g.city_legion_unit_civ(c, t), None, "no world unit");
        } else {
            assert!(g.city_offers_unit(c, t), "its unit of each class: {}", d.units[t].base.type_);
        }
    }
    assert!(!g.city_offers_unit(other, swordsman), "this city only");
    assert!(!g.city_can_train(c, swordsman, false, false, false, false), "its own prerequisites: {tech:?}");
    teach(&mut g, tech);
    assert!(g.city_can_train(c, swordsman, false, false, false, false), "{:?}", g.city_train_refusal(c, swordsman, false, false, false, false));
    assert_eq!(g.city_production_needed_unit(c, swordsman), g.player_get_production_needed_unit(US, swordsman) * 150 / 100);
    assert_eq!(caster(&g, u), before);
    assert!(!g.unit_can_cast_at(u, spell, target), "the choice is made once");
}

#[test]
fn the_grand_order_completes_what_ten_turns_can() {
    let mut g = wide();
    let d = g.d;
    let cities: Vec<CityId> = [4, 10, 16, 22, 28].into_iter().map(|x| g.player_init_city(US, x, 5, true, true)).collect();
    let [trains, builds, long, wonders, rites] = cities[..] else { unreachable!() };
    let u = unit(&mut g, US, "UNIT_WARRIOR", 7, 9);
    let spell = learn(&mut g, "SPELL_GRAND_ORDER");
    // Axemen for the city whose build takes long.
    teach(&mut g, d.t("TECH_BRONZE_WORKING"));
    build(&mut g, long, "BUILDING_TRAINING_YARD");
    for &c in &cities {
        g.cities[c].base_yield_rate[YieldType::YIELD_PRODUCTION.idx()] = 1;
    }
    // A world wonder and a ritual, a turn short each, count for nothing.
    let wonder = wonder_to_build(&mut g, wonders);
    g.city_push_order(wonders, OrderType::ORDER_CONSTRUCT, wonder.i(), -1, false, false, false, false);
    let ritual = d.projects.keys().find(|&x| d.projects[x].production_cost > 0 && !d.projects[x].world_ritual).expect("a ritual");
    g.city_push_order(rites, OrderType::ORDER_CREATE, ritual.i(), -1, false, false, false, true);
    assert_eq!(g.city_production_project(rites), Some(ritual));
    let wonder_production = g.city_production_needed(wonders) - 1;
    g.cities[wonders].building_production[wonder] = wonder_production;
    let ritual_production = g.city_production_needed(rites) - 1;
    g.cities[rites].project_production[ritual] = ritual_production;
    assert!(!g.unit_can_cast(u, spell, false), "no unit or plain building under way");
    // A Warrior and a Granary a hammer short; the dearest unit from nothing.
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    g.city_push_order(trains, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, false, true);
    g.cities[trains].unit_production[warrior] = g.city_production_needed(trains) - 1;
    let granary = d.t::<BuildingType>("BUILDING_GRANARY");
    teach(&mut g, d.t("TECH_AGRICULTURE"));
    g.city_push_order(builds, OrderType::ORDER_CONSTRUCT, granary.i(), -1, false, false, false, false);
    g.cities[builds].building_production[granary] = g.city_production_needed(builds) - 1;
    let dear = d
        .units
        .keys()
        .filter(|&t| g.city_can_train(long, t, false, false, false, false) && !g.city_is_food_production_unit(long, t))
        .max_by_key(|&t| (g.city_production_needed_unit(long, t), std::cmp::Reverse(t)))
        .expect("a unit to train");
    g.city_push_order(long, OrderType::ORDER_TRAIN, dear.i(), -1, false, false, false, false);
    let turn = g.city_current_production_difference(long, false, false);
    assert!(turn > 0 && g.city_production_needed(long) > 10 * turn, "more than 10 turns");
    assert!(g.unit_can_cast(u, spell, false));

    let before = caster(&g, u);
    let units = g.players[US].units.len();
    g.unit_cast(u, spell);
    assert_eq!(g.players[US].units.len(), units + 1, "one unit trained");
    assert!(g.map.plots[g.city_plot(trains)].units.iter().any(|&v| g.units[v].unit_type == warrior), "the Warrior");
    assert_eq!(g.city_num_building(builds, granary), 1);
    assert_eq!(g.city_production_unit(long), Some(dear), "still under way");
    assert_eq!(g.cities[long].unit_production[dear], 10 * turn, "10 turns of production");
    assert_eq!(g.city_num_building(wonders, wonder), 0);
    assert_eq!(g.cities[wonders].building_production[wonder], wonder_production, "no wonder");
    assert_eq!(g.city_production_project(rites), Some(ritual));
    assert_eq!(g.cities[rites].project_production[ritual], ritual_production, "no ritual");
    assert_eq!(caster(&g, u), before);
    spent(&mut g, u, spell);
}
