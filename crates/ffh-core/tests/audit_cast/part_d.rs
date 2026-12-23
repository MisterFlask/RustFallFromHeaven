//! Revelation, Scorch, Sirona's Touch, breaking a Spellstaff, Steal, Teach Spellcasting, The Delve,
//! Vitalize, Whiteout, and Worldbreak; and of Steer the Storm the tiles its owner has not seen (the
//! rest of it is in `src/ffh/world_ritual_spells/lanun_khazad/tests.rs`).

use crate::world::{world, US};
use ffh_core::ffh::spell_unmet::SpellUnmet;
use ffh_core::structs::{AreaEffect, AreaEffectKind, SpellTarget};
use ffh_core::unit::SpellRefusal;
use ffh_core::{CityId, Game, PlayerId, PlotIdx, UnitId};
use ffh_data::*;

const THEM: PlayerId = PlayerId(1);

/// [`world`] with its player human, and a city of player 1, met and at peace, at (10, 8).
fn scene(civ: &str) -> (Game, CityId, CityId) {
    let (mut g, ours) = world(civ);
    g.players[US].human = true;
    let theirs = g.player_init_city(THEM, 10, 8, true, true);
    let (a, b) = (g.players[US].team, g.players[THEM].team);
    g.team_meet(a, b, false);
    assert!(!at_war(&g));
    (g, ours, theirs)
}

fn at_war(g: &Game) -> bool {
    g.at_war(g.players[US].team, g.players[THEM].team)
}

fn unit(g: &mut Game, p: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    g.player_init_unit(p, t, x, y, None, None)
}

fn plot(g: &Game, x: i32, y: i32) -> PlotIdx {
    g.map.plot_xy(x, y).expect("on the map")
}

fn spell(g: &Game, name: &str) -> SpellType {
    g.d.t::<SpellType>(name)
}

fn has(g: &Game, u: UnitId, name: &str) -> bool {
    g.units[u].has_promotion[g.d.t::<PromotionType>(name)]
}

fn give(g: &mut Game, u: UnitId, names: &[&str]) {
    for name in names {
        let promotion = g.d.t::<PromotionType>(name);
        g.unit_set_has_promotion(u, promotion, true);
        assert!(g.units[u].has_promotion[promotion], "{name}");
    }
}

fn set_terrain(g: &mut Game, at: PlotIdx, name: &str) {
    let t = g.d.t::<TerrainType>(name);
    g.plot_set_terrain_type(at, t, false);
}

fn is_terrain(g: &Game, at: PlotIdx, name: &str) -> bool {
    g.map.plots[at].terrain_type == Some(g.d.t::<TerrainType>(name))
}

/// Refused by the spell's own requirement?
fn unmet(g: &Game, u: UnitId, s: SpellType) -> Option<SpellUnmet> {
    match g.unit_cast_refusal(u, s, false) {
        Some(SpellRefusal::Requirement(r)) => Some(r),
        _ => None,
    }
}

/// Casts `name`, a spell that takes the caster's cast of the turn and nothing else: it can be cast
/// once, for no gold, and the caster keeps its place and its moves.
fn cast_once(g: &mut Game, u: UnitId, name: &str) {
    let s = spell(g, name);
    assert_eq!(g.unit_cast_refusal(u, s, false), None, "{name}");
    let owner = g.units[u].owner;
    let before = (g.players[owner].gold, g.units[u].x, g.units[u].y, g.units[u].moves);
    g.unit_cast(u, s);
    assert_eq!((g.players[owner].gold, g.units[u].x, g.units[u].y, g.units[u].moves), before, "{name}");
    assert!(g.units[u].has_casted, "{name}");
    assert_eq!(g.unit_cast_refusal(u, s, false), Some(SpellRefusal::HasCast), "{name}");
}

#[test]
fn revelation_uncovers_and_dispels_within_three_tiles() {
    const VEILS: [&str; 3] = ["PROMOTION_HIDDEN", "PROMOTION_INVISIBLE", "PROMOTION_HIDDEN_NATIONALITY"];
    for war in [false, true] {
        let (mut g, _, _) = scene("CIVILIZATION_MALAKIM");
        if war {
            let (a, b) = (g.players[US].team, g.players[THEM].team);
            g.team_declare_war(a, b, false, None);
        }
        let priest = unit(&mut g, US, "UNIT_PRIEST_OF_THE_EMPYREAN", 3, 2);
        give(&mut g, priest, &["PROMOTION_CHANNELING2", "PROMOTION_DIVINE"]);
        g.units[priest].religion = Some(g.d.t::<ReligionType>("RELIGION_THE_EMPYREAN"));
        let s = spell(&g, "SPELL_REVELATION");

        // Our own, and theirs 4 tiles away, are not looked for.
        let ours = unit(&mut g, US, "UNIT_WARRIOR", 2, 3);
        give(&mut g, ours, &VEILS);
        let our_illusion = unit(&mut g, US, "UNIT_WARRIOR", 2, 3);
        give(&mut g, our_illusion, &["PROMOTION_ILLUSION"]);
        let far = unit(&mut g, THEM, "UNIT_WARRIOR", 7, 2);
        give(&mut g, far, &VEILS);
        let far_illusion = unit(&mut g, THEM, "UNIT_WARRIOR", 7, 2);
        give(&mut g, far_illusion, &["PROMOTION_ILLUSION"]);
        assert!(matches!(unmet(&g, priest, s), Some(SpellUnmet::Missing(_))), "nobody to reveal");

        let veiled: Vec<UnitId> = VEILS
            .iter()
            .zip([(0, 2), (3, 5), (6, 0)])
            .map(|(&veil, (x, y))| {
                let u = unit(&mut g, THEM, "UNIT_WARRIOR", x, y);
                give(&mut g, u, &[veil]);
                u
            })
            .collect();
        let illusions: Vec<UnitId> = [(1, 1), (1, 1), (4, 2)]
            .into_iter()
            .map(|(x, y)| {
                let u = unit(&mut g, THEM, "UNIT_WARRIOR", x, y);
                give(&mut g, u, &["PROMOTION_ILLUSION"]);
                u
            })
            .collect();
        // Its dispelling: the good effects of an enemy, the bad ones of anybody else.
        let blessed = unit(&mut g, THEM, "UNIT_WARRIOR", 0, 5);
        give(&mut g, blessed, &["PROMOTION_BLESSED"]);
        let charmed = unit(&mut g, US, "UNIT_WARRIOR", 3, 3);
        give(&mut g, charmed, &["PROMOTION_CHARMED", "PROMOTION_BLESSED"]);

        cast_once(&mut g, priest, "SPELL_REVELATION");
        for (&u, veil) in veiled.iter().zip(VEILS) {
            assert!(!has(&g, u, veil), "{veil}, war {war}");
            assert!(!g.units[u].death_delay && g.units[u].damage == 0, "{veil}: revealed, not hurt");
        }
        for &u in &illusions {
            assert!(!g.units.contains(u) || g.units[u].death_delay, "an illusion is destroyed, war {war}");
        }
        for u in [ours, far] {
            assert!(VEILS.iter().all(|veil| has(&g, u, veil)), "war {war}");
        }
        for u in [our_illusion, far_illusion] {
            assert!(!g.units[u].death_delay);
        }
        assert_eq!(has(&g, blessed, "PROMOTION_BLESSED"), !war, "a good effect is dispelled from an enemy");
        assert!(!has(&g, charmed, "PROMOTION_CHARMED") && has(&g, charmed, "PROMOTION_BLESSED"));
        assert_eq!(at_war(&g), war, "it starts no war");
    }
}

/// Two invisible enemies on the priest's own tile, at war: each is revealed, and leaves the tile at
/// once; with peaks all around there is nowhere to go, and each is destroyed (F1942).
#[test]
fn revelation_reveals_every_enemy_on_the_priests_tile() {
    for room in [true, false] {
        let (mut g, _, _) = scene("CIVILIZATION_MALAKIM");
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.team_declare_war(a, b, false, None);
        let priest = unit(&mut g, US, "UNIT_PRIEST_OF_THE_EMPYREAN", 3, 2);
        give(&mut g, priest, &["PROMOTION_CHANNELING2", "PROMOTION_DIVINE"]);
        g.units[priest].religion = Some(g.d.t::<ReligionType>("RELIGION_THE_EMPYREAN"));
        let here = plot(&g, 3, 2);
        let spies = [0, 1].map(|_| {
            let u = unit(&mut g, THEM, "UNIT_WARRIOR", 1, 2);
            give(&mut g, u, &["PROMOTION_INVISIBLE"]);
            g.unit_set_xy(u, 3, 2, false);
            u
        });
        assert_eq!(g.map.plots[here].units.len(), 3, "unseen, they share the tile");
        if !room {
            for (x, y) in (2..=4).flat_map(|x| (1..=3).map(move |y| (x, y))).filter(|&xy| xy != (3, 2)) {
                let p = plot(&g, x, y);
                g.plot_set_plot_type(p, PlotType::PLOT_PEAK, false);
            }
        }
        cast_once(&mut g, priest, "SPELL_REVELATION");
        assert_eq!(g.map.plots[here].units, [priest], "room {room}");
        for u in spies {
            if room {
                assert!(!has(&g, u, "PROMOTION_INVISIBLE"), "revealed");
                assert_eq!(g.units[u].damage, 0);
            } else {
                assert!(!g.units.contains(u), "nowhere to go");
            }
        }
    }
}

/// The same crash without a spell: a pillage takes Hidden, which reveals a raider that shares the
/// tile with an enemy and has nowhere to go (found with F1942).
#[test]
fn a_hidden_raider_revealed_by_its_pillage_can_be_destroyed() {
    let (mut g, _, _) = scene("CIVILIZATION_MALAKIM");
    let (a, b) = (g.players[US].team, g.players[THEM].team);
    g.team_declare_war(a, b, false, None);
    let here = plot(&g, 3, 2);
    let road = g.d.t::<RouteType>("ROUTE_ROAD");
    g.plot_set_route_type(here, Some(road), false);
    let guard = unit(&mut g, THEM, "UNIT_WARRIOR", 3, 2);
    let raider = unit(&mut g, US, "UNIT_WARRIOR", 1, 2);
    give(&mut g, raider, &["PROMOTION_HIDDEN"]);
    g.unit_set_xy(raider, 3, 2, false);
    for (x, y) in (2..=4).flat_map(|x| (1..=3).map(move |y| (x, y))).filter(|&xy| xy != (3, 2)) {
        let p = plot(&g, x, y);
        g.plot_set_plot_type(p, PlotType::PLOT_PEAK, false);
    }
    assert!(g.unit_pillage(raider));
    assert_eq!(g.map.plots[here].route_type, None);
    assert!(!g.units.contains(raider), "nowhere to go");
    assert_eq!(g.map.plots[here].units, [guard]);
}

#[test]
fn scorch_turns_each_of_its_terrains() {
    let (mut g, _, _) = scene("CIVILIZATION_MALAKIM");
    let adept = unit(&mut g, US, "UNIT_ADEPT", 2, 2);
    give(&mut g, adept, &["PROMOTION_CHANNELING1", "PROMOTION_SUN1"]);
    let (at, beside) = (plot(&g, 2, 2), plot(&g, 3, 2));
    let s = spell(&g, "SPELL_SCORCH");
    assert!(matches!(unmet(&g, adept, s), Some(SpellUnmet::Terrain(..))), "grassland");
    set_terrain(&mut g, beside, "TERRAIN_PLAINS");
    let turns = [
        ("TERRAIN_PLAINS", "TERRAIN_DESERT"),
        ("TERRAIN_FIELDS_OF_PERDITION", "TERRAIN_BURNING_SANDS"),
        ("TERRAIN_SNOW", "TERRAIN_TUNDRA"),
    ];
    // On nobody's land, on our own, and last on theirs, which starts a war.
    for owner in [None, Some(US), Some(THEM)] {
        g.plot_set_owner(at, owner, false, false);
        for (from, to) in turns {
            set_terrain(&mut g, at, from);
            g.units[adept].has_casted = false;
            cast_once(&mut g, adept, "SPELL_SCORCH");
            assert!(is_terrain(&g, at, to), "{from} to {to}");
            assert_eq!(at_war(&g), owner == Some(THEM), "{owner:?}");
        }
    }
    assert!(is_terrain(&g, beside, "TERRAIN_PLAINS"), "the caster's tile only");
}

#[test]
fn sironas_touch_heals_one_living_unit_a_turn() {
    let (mut g, city, _) = scene("CIVILIZATION_ELOHIM");
    let s = spell(&g, "SPELL_SIRONAS_TOUCH");
    let hurt = unit(&mut g, US, "UNIT_WARRIOR", 2, 2);
    let other = unit(&mut g, US, "UNIT_WARRIOR", 2, 2);
    let undead = unit(&mut g, US, "UNIT_SKELETON", 2, 2);
    for u in [hurt, other, undead] {
        g.units[u].damage = 40;
    }
    let shrine = g.d.t::<BuildingType>("BUILDING_SHRINE_OF_SIRONA");
    assert!(matches!(g.unit_cast_refusal(hurt, s, false), Some(SpellRefusal::BuildingOwned(_))));
    g.city_set_num_real_building(city, shrine, 1);
    g.players[US].feat_accomplished[FeatType::FEAT_HEAL_UNIT_PER_TURN] = false;
    // The Shrine's city gives the turn's heal.
    for turn in 1..=2 {
        assert_eq!(unmet(&g, hurt, s), Some(SpellUnmet::BuildingOncePerTurn(shrine)));
        g.ev_city_do_turn(city, US);
        assert_eq!(g.unit_cast_refusal(undead, s, false), Some(SpellRefusal::NotAlive));
        let (gold, moves) = (g.players[US].gold, g.units[hurt].moves);
        // It neither needs the unit's own cast of the turn nor takes it.
        g.units[hurt].has_casted = turn == 2;
        assert_eq!(g.unit_cast_refusal(hurt, s, false), None);
        g.unit_cast(hurt, s);
        assert_eq!(g.units[hurt].damage, 40 - 15 * turn);
        assert_eq!((g.players[US].gold, g.units[hurt].moves, g.units[hurt].has_casted), (gold, moves, turn == 2));
        assert_eq!(g.units[other].damage, 40, "the unit it is used on only");
        assert_eq!(unmet(&g, other, s), Some(SpellUnmet::BuildingOncePerTurn(shrine)), "one unit a turn");
    }
    g.ev_city_do_turn(city, US);
    g.units[hurt].damage = 0;
    assert_eq!(unmet(&g, hurt, s), Some(SpellUnmet::CasterUndamaged));
    g.units[hurt].damage = 10;
    g.unit_cast(hurt, s);
    assert_eq!(g.units[hurt].damage, 0, "never below no damage");
}

#[test]
fn a_broken_spellstaff_gives_the_cast_back() {
    let (mut g, _, _) = scene("CIVILIZATION_AMURITES");
    let s = spell(&g, "SPELL_SPELLSTAFF");
    let mage = unit(&mut g, US, "UNIT_MAGE", 2, 2);
    let friend = unit(&mut g, US, "UNIT_MAGE", 2, 2);
    let staff = g.d.t::<PromotionType>("PROMOTION_SPELLSTAFF");
    g.units[mage].has_casted = true;
    g.unit_set_has_promotion(mage, staff, false);
    assert_eq!(g.unit_cast_refusal(mage, s, false), Some(SpellRefusal::Promotion(staff)));
    for u in [mage, friend] {
        give(&mut g, u, &["PROMOTION_SPELLSTAFF"]);
        g.units[u].has_casted = true;
    }
    g.units[mage].has_casted = false;
    assert_eq!(g.unit_cast_refusal(mage, s, false), Some(SpellRefusal::NotCast), "nothing to give back");
    g.units[mage].has_casted = true;
    g.units[mage].duration = 3;
    assert_eq!(g.unit_cast_refusal(mage, s, false), Some(SpellRefusal::Duration), "a summoned mage");
    g.units[mage].duration = 0;

    assert_eq!(g.unit_cast_refusal(mage, s, false), None);
    let (gold, moves) = (g.players[US].gold, g.units[mage].moves);
    g.unit_cast(mage, s);
    assert!(!g.units[mage].has_casted, "it can cast again");
    assert!(!g.units[mage].has_promotion[staff], "the staff is gone");
    assert_eq!((g.players[US].gold, g.units[mage].moves), (gold, moves));
    assert!(g.units[friend].has_promotion[staff] && g.units[friend].has_casted, "the caster's only");
}

/// [`scene`] with a scout of ours at `(x, y)`, a follower of our state religion, the Council of Esus;
/// `draws` draws of the game's dice taken.
fn thief_at(x: i32, y: i32, draws: i32) -> (Game, CityId, UnitId) {
    let (mut g, _, theirs) = scene("CIVILIZATION_SVARTALFAR");
    for _ in 0..draws {
        g.soren_rand_num(100, "test");
    }
    let esus = g.d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
    g.player_change_state_religion_count(US, 1);
    g.player_set_last_state_religion(US, Some(esus));
    let thief = unit(&mut g, US, "UNIT_SCOUT", x, y);
    g.units[thief].religion = Some(esus);
    (g, theirs, thief)
}

/// Each item is either taken or starts a war with its owner; one the thief has is left.
#[test]
fn steal_takes_every_item_or_starts_a_war() {
    const ITEMS: [&str; 3] = ["PROMOTION_HEALING_SALVE", "PROMOTION_JADE_TORC", "PROMOTION_ROD_OF_WINDS"];
    let (mut clean, mut caught) = (0, 0);
    for draws in 0..60 {
        let (mut g, _, thief) = thief_at(2, 2, draws);
        let s = spell(&g, "SPELL_STEAL");
        let first = unit(&mut g, THEM, "UNIT_WARRIOR", 2, 2);
        let second = unit(&mut g, THEM, "UNIT_WARRIOR", 2, 2);
        let ours = unit(&mut g, US, "UNIT_WARRIOR", 2, 2);
        let beside = unit(&mut g, THEM, "UNIT_WARRIOR", 3, 2);
        give(&mut g, ours, &["PROMOTION_CROWN_OF_AKHARIEN"]);
        give(&mut g, beside, &["PROMOTION_CROWN_OF_AKHARIEN"]);
        assert!(matches!(unmet(&g, thief, s), Some(SpellUnmet::Missing(_))), "our own items, and those of another tile");
        give(&mut g, first, &ITEMS[..2]);
        give(&mut g, second, &[ITEMS[0], ITEMS[2]]);
        cast_steal(&mut g, thief);
        let taken = ITEMS.iter().filter(|item| has(&g, thief, item)).count();
        if at_war(&g) {
            caught += 1;
            // (Of the two salves one can have been taken after the other started the war.)
            let left = [first, second].iter().filter(|&&u| g.units.contains(u)).map(|&u| ITEMS.iter().filter(|item| has(&g, u, item)).count()).sum::<usize>();
            assert!(taken + left <= 4 && left > 0, "the item that started the war was not taken");
        } else {
            clean += 1;
            assert_eq!(taken, 3, "every item");
            assert!(!has(&g, first, ITEMS[1]) && !has(&g, second, ITEMS[2]));
            assert!(has(&g, first, ITEMS[0]) != has(&g, second, ITEMS[0]), "the second salve is left");
        }
        assert!(has(&g, ours, "PROMOTION_CROWN_OF_AKHARIEN") && !has(&g, thief, "PROMOTION_CROWN_OF_AKHARIEN"));
        if clean > 0 && caught > 0 {
            return;
        }
    }
    panic!("{clean} thefts, {caught} wars");
}

/// Casts Steal. (The war it can start moves the thief off the tile.)
fn cast_steal(g: &mut Game, thief: UnitId) {
    let s = spell(g, "SPELL_STEAL");
    assert_eq!(g.unit_cast_refusal(thief, s, false), None);
    let gold = g.players[US].gold;
    g.unit_cast(thief, s);
    assert_eq!(g.players[US].gold, gold);
    assert!(g.units[thief].has_casted);
    assert_eq!(g.units[thief].moves, 0);
}

#[test]
fn steal_takes_the_equipment_of_a_city() {
    let (mut clean, mut caught) = (0, 0);
    for draws in 0..60 {
        let (mut g, city, thief) = thief_at(10, 8, draws);
        let s = spell(&g, "SPELL_STEAL");
        assert!(matches!(unmet(&g, thief, s), Some(SpellUnmet::Missing(_))), "nothing in the city");
        let (crown, granary) = (g.d.t::<BuildingType>("BUILDING_CROWN_OF_AKHARIEN"), g.d.t::<BuildingType>("BUILDING_GRANARY"));
        g.city_set_num_real_building(city, crown, 1);
        g.city_set_num_real_building(city, granary, 1);
        // Only of its own religion's state.
        let esus = g.d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
        g.players[US].last_state_religion = None;
        assert_eq!(g.unit_cast_refusal(thief, s, false), Some(SpellRefusal::StateReligion(esus)));
        g.players[US].last_state_religion = Some(esus);
        cast_steal(&mut g, thief);
        let taken = !at_war(&g);
        assert_eq!(has(&g, thief, "PROMOTION_CROWN_OF_AKHARIEN"), taken);
        assert_eq!(g.cities[city].num_real_building[crown] == 0, taken);
        assert_eq!(g.cities[city].num_real_building[granary], 1, "no other building");
        assert_eq!(g.cities[city].owner, THEM);
        if taken {
            clean += 1;
        } else {
            caught += 1;
        }
        if clean > 0 && caught > 0 {
            return;
        }
    }
    panic!("{clean} thefts, {caught} wars");
}

#[test]
fn the_storm_is_steered_only_to_water_its_owner_has_seen() {
    let (mut g, _, _) = scene("CIVILIZATION_LANUN");
    let s = spell(&g, "SPELL_STEER_THE_STORM");
    let row: Vec<PlotIdx> = (0..5).map(|x| plot(&g, x, 0)).collect();
    for &at in &row {
        g.plot_set_plot_type(at, PlotType::PLOT_OCEAN, false);
        set_terrain(&mut g, at, "TERRAIN_COAST");
    }
    let pilot = unit(&mut g, US, "UNIT_WARRIOR", 2, 3);
    let (team, turn) = (g.players[US].team, g.game_turn());
    for &at in &row {
        g.map.plots[at].revealed[team] = at != row[3];
    }
    g.area_effects.push(AreaEffect { kind: AreaEffectKind::RagingSeas, owner: US, plot: row[2], radius: 2, until: turn + 15, moved: -1 });
    assert_eq!(g.unit_spell_targets(pilot, s), [row[0], row[1], row[4]].map(SpellTarget::Plot).to_vec());
    assert!(!g.unit_can_cast_at(pilot, s, SpellTarget::Plot(row[3])), "not seen");
    let gold = g.players[US].gold;
    g.unit_cast_at(pilot, s, SpellTarget::Plot(row[4]));
    assert_eq!((g.area_effects[0].plot, g.players[US].gold), (row[4], gold));
}

#[test]
fn govannon_teaches_the_living_of_his_tile() {
    let (mut g, _, _) = scene("CIVILIZATION_AMURITES");
    let s = spell(&g, "SPELL_TEACH_SPELLCASTING");
    let govannon = unit(&mut g, US, "UNIT_GOVANNON", 2, 2);
    let warrior = unit(&mut g, US, "UNIT_WARRIOR", 2, 2);
    let scout = unit(&mut g, US, "UNIT_SCOUT", 2, 2);
    let others = [
        unit(&mut g, US, "UNIT_WOLF", 2, 2),
        unit(&mut g, US, "UNIT_HAWK", 2, 2),
        unit(&mut g, US, "UNIT_SKELETON", 2, 2),
        unit(&mut g, THEM, "UNIT_WARRIOR", 2, 2),
        unit(&mut g, US, "UNIT_WARRIOR", 3, 2),
    ];
    let taught = ["PROMOTION_FIRE1", "PROMOTION_SUN1"];
    for name in ["PROMOTION_FIRE1", "PROMOTION_SUN1", "PROMOTION_FIRE2"] {
        let promotion = g.d.t::<PromotionType>(name);
        g.unit_set_has_promotion(govannon, promotion, false);
    }
    assert!(matches!(unmet(&g, govannon, s), Some(SpellUnmet::Missing(_))), "he knows no sphere");
    give(&mut g, govannon, &["PROMOTION_FIRE1", "PROMOTION_SUN1", "PROMOTION_FIRE2"]);
    give(&mut g, scout, &["PROMOTION_FIRE1"]);
    cast_once(&mut g, govannon, "SPELL_TEACH_SPELLCASTING");
    for u in [warrior, scout] {
        assert!(taught.iter().all(|sphere| has(&g, u, sphere)));
        assert!(has(&g, u, "PROMOTION_CHANNELING1"), "what casting them takes");
        assert!(!has(&g, u, "PROMOTION_FIRE2") && !has(&g, u, "PROMOTION_WATER1"), "rank 1 of what he knows");
        assert!(!g.units[u].has_casted && g.units[u].moves == 0);
    }
    for u in others {
        assert!(taught.iter().all(|sphere| !has(&g, u, sphere)), "an animal, a bird, an undead, another player's, another tile's");
    }
    g.units[govannon].has_casted = false;
    assert!(matches!(unmet(&g, govannon, s), Some(SpellUnmet::Missing(_))), "nobody left to teach");
}

/// (Which hills it takes and refuses: `the_delve_joins_two_hills_of_the_caster_within_ten_plots`, in
/// `src/ffh/world_ritual_spells/lanun_khazad/tests.rs`.)
#[test]
fn the_delve_spends_the_ritual_and_the_cast() {
    let (mut g, _, _) = scene("CIVILIZATION_KHAZAD");
    let s = spell(&g, "SPELL_THE_DELVE");
    let (team, mining) = (g.players[US].team, g.d.t::<TechType>("TECH_MINING"));
    g.team_set_has_tech(team, mining, true, Some(US), false, false);
    let (from, to) = (plot(&g, 2, 2), plot(&g, 9, 2));
    for at in [from, to] {
        g.plot_set_plot_type(at, PlotType::PLOT_HILLS, false);
        g.plot_set_owner(at, Some(US), false, false);
    }
    let warrior = unit(&mut g, US, "UNIT_WARRIOR", 2, 2);
    let flat = unit(&mut g, US, "UNIT_WARRIOR", 3, 2);
    g.players[US].world_ritual_pending = None;
    assert!(matches!(g.unit_cast_refusal(warrior, s, false), Some(SpellRefusal::RitualCharge(_))));
    let ritual = g.player_grant_world_ritual_pending(US).expect("the Khazad's ritual");
    assert_eq!(g.d.spells[s].ritual_charge, Some(ritual));
    assert!(matches!(unmet(&g, flat, s), Some(SpellUnmet::Missing(_))), "not from flat land");
    assert_eq!(g.unit_spell_targets(warrior, s), vec![SpellTarget::Plot(to)]);
    assert!(g.unit_can_cast_at(warrior, s, SpellTarget::Plot(to)));
    let (gold, casts) = (g.players[US].gold, g.players[US].world_spell_casts);
    g.unit_cast_at(warrior, s, SpellTarget::Plot(to));
    assert_eq!(g.delves, vec![(from, to)]);
    assert_eq!((g.plot_delve_end(from), g.plot_delve_end(to)), (Some(to), Some(from)));
    assert!(!g.player_world_ritual_pending(US, ritual), "the ritual is spent");
    assert_eq!((g.players[US].gold, g.players[US].world_spell_casts), (gold, casts + 1));
    assert!(g.units[warrior].has_casted && !g.units[flat].has_casted);
    assert_eq!((g.units[warrior].moves, g.unit_plot(warrior)), (0, from));
}

#[test]
fn vitalize_betters_each_of_its_terrains() {
    let (mut g, _, _) = scene("CIVILIZATION_LJOSALFAR");
    let s = spell(&g, "SPELL_VITALIZE");
    let druid = unit(&mut g, US, "UNIT_ADEPT", 2, 2);
    give(&mut g, druid, &["PROMOTION_NATURE3"]);
    let (at, beside) = (plot(&g, 2, 2), plot(&g, 3, 2));
    set_terrain(&mut g, beside, "TERRAIN_TUNDRA");
    set_terrain(&mut g, at, "TERRAIN_PLAINS");
    for owner in [None, Some(THEM)] {
        g.plot_set_owner(at, owner, false, false);
        assert_eq!(g.unit_cast_refusal(druid, s, false), Some(SpellRefusal::Borders));
    }
    g.plot_set_owner(at, Some(US), false, false);
    let scrub = g.d.t::<FeatureType>("FEATURE_SCRUB");
    for (from, to) in [
        ("TERRAIN_SNOW", "TERRAIN_TUNDRA"),
        ("TERRAIN_TUNDRA", "TERRAIN_PLAINS"),
        ("TERRAIN_DESERT", "TERRAIN_PLAINS"),
        ("TERRAIN_PLAINS", "TERRAIN_GRASS"),
    ] {
        set_terrain(&mut g, at, from);
        if from == "TERRAIN_DESERT" {
            g.plot_set_feature_type(at, Some(scrub));
            assert_eq!(g.map.plots[at].feature_type, Some(scrub));
        }
        g.units[druid].has_casted = false;
        cast_once(&mut g, druid, "SPELL_VITALIZE");
        assert!(is_terrain(&g, at, to), "{from} to {to}");
        assert_eq!(g.map.plots[at].feature_type, None, "{from}");
    }
    assert!(is_terrain(&g, beside, "TERRAIN_TUNDRA"), "the caster's tile only");
    g.units[druid].has_casted = false;
    assert!(matches!(unmet(&g, druid, s), Some(SpellUnmet::TerrainHere(_))), "grassland");
}

#[test]
fn whiteout_hides_the_assassin_on_snow() {
    let (mut g, _, _) = scene("CIVILIZATION_ILLIANS");
    let s = spell(&g, "SPELL_WHITEOUT");
    let assassin = unit(&mut g, US, "UNIT_ASSASSIN", 2, 2);
    let friend = unit(&mut g, US, "UNIT_ASSASSIN", 2, 2);
    let at = plot(&g, 2, 2);
    set_terrain(&mut g, at, "TERRAIN_TUNDRA");
    assert!(matches!(unmet(&g, assassin, s), Some(SpellUnmet::Terrain(..))), "tundra");
    set_terrain(&mut g, at, "TERRAIN_SNOW");
    assert!(!has(&g, assassin, "PROMOTION_HIDDEN"));
    cast_once(&mut g, assassin, "SPELL_WHITEOUT");
    assert!(has(&g, assassin, "PROMOTION_HIDDEN"));
    let them = g.players[THEM].team;
    assert!(g.unit_is_invisible(assassin, them, true) && !g.unit_is_invisible(friend, them, true));
    assert!(!has(&g, friend, "PROMOTION_HIDDEN") && !g.units[friend].has_casted, "the caster only");
    g.units[assassin].has_casted = false;
    assert!(matches!(unmet(&g, assassin, s), Some(SpellUnmet::CasterHas(_))), "hidden already");
}

/// Worldbreak at a counter of 40: fires in the cities of others, damage to the units in them, and
/// flames in forests outside our borders; nothing of ours. Its rolls are thrown until each has come.
#[test]
fn worldbreak_ravages_all_lands_but_its_casters() {
    let (mut g, ours, theirs) = scene("CIVILIZATION_SHEAIM");
    let d = g.d;
    let s = spell(&g, "SPELL_WORLDBREAK");
    let caster = unit(&mut g, US, "UNIT_WARRIOR", 5, 5);
    let ritual = g.player_grant_world_ritual_pending(US).expect("the Sheaim's ritual");
    assert_eq!(d.spells[s].ritual_charge, Some(ritual));
    let none = g.get_global_counter();
    g.change_global_counter(-g.global_counter);
    assert_eq!(g.get_global_counter(), 0, "from {none}");
    assert_eq!(unmet(&g, caster, s), Some(SpellUnmet::ArmageddonCounterZero));
    assert!(!g.player_fire_world_spell(US, None));
    assert!(g.player_world_ritual_pending(US, ritual), "it stays pending");

    let limit = g.global_counter_limit;
    g.change_global_counter(limit * 40 / 100);
    let counter = g.get_global_counter();
    assert!((30..50).contains(&counter), "{counter}");
    let buildings = ["BUILDING_ELDER_COUNCIL", "BUILDING_GRANARY", "BUILDING_MARKET", "BUILDING_LIBRARY", "BUILDING_HERBALIST", "BUILDING_SMOKEHOUSE"].map(|b| d.t::<BuildingType>(b));
    let forest = d.t::<FeatureType>("FEATURE_FOREST");
    let smoke = d.t::<ImprovementType>("IMPROVEMENT_SMOKE");
    let (own, foreign, wild) = (plot(&g, 4, 4), plot(&g, 9, 8), plot(&g, 0, 0));
    for (at, owner) in [(own, Some(US)), (foreign, Some(THEM)), (wild, None)] {
        g.plot_set_owner(at, owner, false, false);
        g.plot_set_feature_type(at, Some(forest));
        assert_eq!((g.map.plots[at].feature_type, g.map.plots[at].improvement_type), (Some(forest), None));
    }
    let victim = unit(&mut g, THEM, "UNIT_WARRIOR", 10, 8);
    // (Whatever civilization the setup drew, no race of its own that resists fire.)
    g.unit_set_race(victim, None);
    let stands = |g: &Game, c: CityId| buildings.iter().filter(|&&b| g.cities[c].num_real_building[b] > 0).count();
    let (mut fires, mut wounds) = (0, 0);
    for _ in 0..1000 {
        for b in buildings {
            for c in [ours, theirs] {
                if g.cities[c].num_real_building[b] == 0 {
                    g.city_set_num_real_building(c, b, 1);
                }
            }
        }
        // (Two draws below the counter: no unit dies in one cast.)
        for u in g.map.plots[g.city_plot(theirs)].units.clone() {
            g.units[u].damage = 0;
        }
        g.player_grant_world_ritual_pending(US);
        g.units[caster].has_casted = false;
        let gold = (g.players[US].gold, g.players[THEM].gold);
        assert_eq!(g.unit_cast_refusal(caster, s, false), None);
        // An untargeted world spell takes effect when its ritual is done.
        assert!(g.player_fire_world_spell(US, None));
        assert!(!g.player_world_ritual_pending(US, ritual), "the ritual is spent");
        assert_eq!((g.players[US].gold, g.players[THEM].gold), gold);
        assert_eq!(g.get_global_counter(), counter);
        assert_eq!((g.units[caster].damage, g.units[caster].moves, g.units[caster].has_casted), (0, 0, true));
        assert_eq!(stands(&g, ours), buildings.len(), "our city does not burn");
        assert_eq!(g.map.plots[own].improvement_type, None, "nor our forest");
        assert!(!at_war(&g));
        assert!(g.units[victim].damage < 2 * counter, "by the counter");
        fires += (stands(&g, theirs) < buildings.len()) as i32;
        wounds += (g.units[victim].damage > 0) as i32;
        let burnt = [foreign, wild].iter().all(|&at| g.map.plots[at].improvement_type == Some(smoke));
        if fires > 0 && wounds > 0 && burnt {
            return;
        }
    }
    panic!("{fires} fires, {wounds} wounds, {:?}", [foreign, wild].map(|at| g.map.plots[at].improvement_type));
}
