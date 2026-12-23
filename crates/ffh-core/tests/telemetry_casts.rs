//! The telemetry's `cast_state` event (docs/TELEMETRY.md): a cast that changes something the
//! `cast_result` line does not count is recorded, and one that changes nothing is not. And its
//! `trained` event: the city that made a unit, and whether it had the unit's resources then.

use std::io::Write;
use std::sync::{Arc, Mutex};

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::telemetry::Telemetry;
use ffh_data::*;

const US: PlayerId = PlayerId(0);

#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<u8>>>);

impl Write for Events {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Events {
    /// The `cast_state` lines of `spell` so far.
    fn cast_states(&self, spell: &str) -> usize {
        let text = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        let name = format!("\"{spell}\"");
        text.lines().filter(|l| l.contains("\"e\":\"cast_state\"") && l.contains(&name)).count()
    }

    /// The `cast` lines of `spell` so far.
    fn casts(&self, spell: &str) -> Vec<String> {
        let text = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        let name = format!("\"{spell}\"");
        text.lines().filter(|l| l.contains("\"e\":\"cast\"") && l.contains(&name)).map(str::to_string).collect()
    }

    /// The `trained` lines so far.
    fn trained(&self) -> Vec<String> {
        let text = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        text.lines().filter(|l| l.contains("\"e\":\"trained\"")).map(str::to_string).collect()
    }
}

/// A duel game with the telemetry's events kept, and an empty land plot of it.
fn game() -> (Game, Events, PlotIdx) {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
    let events = Events::default();
    g.telemetry = Telemetry::new(Some(Box::new(events.clone())));
    g.game_init();
    let at = g
        .map
        .plot_ids()
        .find(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].units.is_empty())
        .expect("an empty land plot");
    (g, events, at)
}

fn unit(g: &mut Game, at: PlotIdx, name: &str) -> UnitId {
    let t = g.d.t::<UnitType>(name);
    let (x, y) = g.map.xy(at);
    g.player_init_unit(US, t, x, y, None, None)
}

#[test]
fn a_cast_that_fortifies_is_seen_once() {
    let (mut g, events, at) = game();
    let forest = g.d.t::<FeatureType>("FEATURE_FOREST");
    g.plot_set_feature_type(at, Some(forest));
    let caster = unit(&mut g, at, "UNIT_ADEPT");
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_NATURE1"] {
        let promotion = g.d.t::<PromotionType>(name);
        g.unit_set_has_promotion(caster, promotion, true);
    }
    let warrior = unit(&mut g, at, "UNIT_WARRIOR");
    for u in [caster, warrior] {
        g.unit_set_fortify_turns(u, 0);
    }
    let spell = g.d.t::<SpellType>("SPELL_TREETOP_DEFENCE");
    g.unit_cast(caster, spell);
    assert_eq!(g.units[warrior].fortify_turns, 5);
    assert_eq!(events.cast_states("SPELL_TREETOP_DEFENCE"), 1, "the units were fortified");
    // Every unit there is at 5 turns already: nothing changes.
    g.units[caster].has_casted = false;
    g.unit_cast(caster, spell);
    assert!(g.units[caster].has_casted);
    assert_eq!(events.cast_states("SPELL_TREETOP_DEFENCE"), 1, "a cast without effect stays one");
}

#[test]
fn a_familiars_bond_is_seen() {
    let (mut g, events, at) = game();
    let familiar = unit(&mut g, at, "UNIT_FAMILIAR");
    let mage = unit(&mut g, at, "UNIT_MAGE");
    let spell = g.d.t::<SpellType>("SPELL_BIND_FAMILIAR");
    g.unit_cast(familiar, spell);
    assert_eq!(g.units[familiar].summoner, Some(mage));
    assert_eq!(events.cast_states("SPELL_BIND_FAMILIAR"), 1);
}

#[test]
fn seeing_through_hidden_lands_is_seen() {
    let (mut g, events, at) = game();
    let warrior = unit(&mut g, at, "UNIT_WARRIOR");
    let spell = g.d.t::<SpellType>("SPELL_REVEAL");
    g.unit_cast(warrior, spell);
    assert!(g.units[warrior].ignore_hide);
    assert_eq!(events.cast_states("SPELL_REVEAL"), 1);
}

#[test]
fn cleaning_the_hell_counter_is_seen() {
    // Tundra has no hell form: Sanctify changes its counter alone.
    let (mut g, events, at) = game();
    let tundra = g.d.t::<TerrainType>("TERRAIN_TUNDRA");
    g.plot_set_terrain_type(at, tundra, true);
    g.plot_set_improvement_type(at, None);
    g.plot_set_owner(at, Some(US), false, false);
    let caster = unit(&mut g, at, "UNIT_ADEPT");
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_LIFE1"] {
        let promotion = g.d.t::<PromotionType>(name);
        g.unit_set_has_promotion(caster, promotion, true);
    }
    g.plot_change_plot_counter(at, 20);
    assert_eq!((g.map.plots[at].plot_counter, g.map.plots[at].terrain_type), (20, Some(tundra)));
    let spell = g.d.t::<SpellType>("SPELL_SANCTIFY");
    g.unit_cast(caster, spell);
    assert_eq!((g.map.plots[at].plot_counter, g.map.plots[at].terrain_type), (0, Some(tundra)));
    assert_eq!(events.cast_states("SPELL_SANCTIFY"), 1);
}

/// A world spell the player places, no unit casting it, is a cast too (the entity audit, F1915): the
/// audit's reports called the Wellspring never used.
#[test]
fn a_placed_world_spell_is_a_cast() {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let civ = d.t::<CivilizationType>("CIVILIZATION_AMURITES");
    setup.players[0].civ = Some(civ);
    setup.players[0].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    let mut g = Game::new(d, setup);
    let events = Events::default();
    g.telemetry = Telemetry::new(Some(Box::new(events.clone())));
    g.game_init();
    // A bare plot of ours to place it on.
    let at = g
        .map
        .plot_ids()
        .find(|&q| !g.map.plots[q].sea_ice && !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].units.is_empty())
        .expect("an empty land plot");
    g.plot_set_improvement_type(at, None);
    g.plot_set_bonus_type(at, None);
    g.plot_set_owner(at, Some(US), false, false);
    g.player_grant_world_ritual_pending(US).expect("the Amurites' ritual");
    let spell = d.t::<SpellType>("SPELL_WELLSPRING");
    let target = g.player_place_targets(US, spell).into_iter().next().expect("a target");
    assert!(events.casts("SPELL_WELLSPRING").is_empty());
    assert!(g.player_place(US, spell, target));
    let casts = events.casts("SPELL_WELLSPRING");
    assert_eq!(casts.len(), 1);
    assert!(casts[0].contains("\"reason\":\"placed\""), "{}", casts[0]);
    assert_eq!(events.cast_states("SPELL_WELLSPRING"), 1, "the node is its effect");
    assert!(!g.player_place(US, spell, target), "no charge left");
    assert_eq!(events.casts("SPELL_WELLSPRING").len(), 1, "a refused placement is no cast");
}

#[test]
fn a_trained_unit_names_its_city_and_its_resources() {
    let (mut g, events, at) = game();
    let (x, y) = g.map.xy(at);
    let c = g.player_init_city(US, x, y, true, true);
    let golem = g.d.t::<UnitType>("UNIT_IRON_GOLEM");
    let needs: Vec<BonusType> = g.d.units[golem].prereq_or_bonuses.iter().copied().collect();
    assert!(!needs.is_empty() && !needs.iter().any(|&b| g.city_has_bonus(c, b)));
    unit(&mut g, at, "UNIT_IRON_GOLEM");
    assert!(events.trained().is_empty(), "no city trained that one");
    for res in 0..2 {
        if res == 1 {
            g.city_change_num_bonuses(c, needs[0], 1);
            assert!(g.city_has_bonus(c, needs[0]));
        }
        g.city_push_order(c, OrderType::ORDER_TRAIN, golem.idx() as i32, -1, false, false, false, true);
        g.city_pop_order(c, 0, true, false);
        let lines = events.trained();
        assert_eq!(lines.len(), res + 1);
        let end = format!("\"p\":0,\"city\":{},\"unit\":\"UNIT_IRON_GOLEM\",\"res\":{res}}}", c.0);
        assert!(lines[res].ends_with(&end), "{}", lines[res]);
    }
}
