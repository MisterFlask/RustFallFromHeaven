//! Sanity tests on the AI's value functions, without a game (docs/AUDIT.md, check 10). A value
//! function that is wrong for one civilization, one city or one field shows it when the entity's
//! data is changed under it: the same constructed game is valued with the data as they are and
//! with patched copies (`GameData::load_patched`), and the two values are compared.
//!
//! - `P1`: an entity with its effects taken away is worth nothing (no more than its cost terms).
//! - `P2`: a stronger effect is never worth less, a stronger drawback never more; taking a
//!   beneficial flag away never raises the value.
//! - `P3`: two entities with the same effects are worth the same.
//! - `P4`: an effect the city or civilization cannot use adds nothing (sea yields without a sea,
//!   a resource's happiness without the resource, food to a civilization that eats none).
//! - `P5`: more of what an entity needs (hammers, commerce, resources, citizens, a religion)
//!   never lowers its value.
//! - `USE`: an effect that can be used is worth something: a civic with unlimited specialists in
//!   a big city of a civilization that ignores food.
//! - `KEYS`: every key of the tables is classified in [`KEYS`], so a new effect is not skipped.
//!
//! Each finding is a line `property table entity field`; the known ones are in `sanity_allow.txt`
//! with a reason each. `FFH_SANITY_PRINT=1` (with `--nocapture`) prints every finding with its
//! situations and values, what was skipped, and the fields that changed no value anywhere.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::EventTriggeredData;
use ffh_data::jsonc::{self, Value};
use ffh_data::*;

use crate::decision_log as dlog;
use crate::production::Role;
use crate::view::View;

use Kind::*;

/// What a key of a data entry is to its value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// An effect its owner wants: more of it (or having it) must not lower the value.
    Good,
    /// An effect its owner does not want: more of it must not raise the value.
    Bad,
    /// An effect its owner wants whose numbers have no direction or the other one (a unit's cost
    /// inside `train_units`, the gold a hammer costs in `unit_rush_gold`): only taken away.
    Fixed,
    /// An effect without a direction a test could follow (it depends on the target, or gives and
    /// takes): stripped by `P1`, never stepped.
    Other,
    /// No effect: cost, prerequisites, text, art, upkeep, when it applies.
    Keep,
}

/// Every key of the valued tables. (A unit's key that is not here is not stepped: the unit values
/// are strength, moves and the like.)
const KEYS: &[(&str, Kind, &str)] = &[
    ("civics", Good, "ai_weight attitude_share_mod building_happiness_changes building_production_modifier guild_buildings guild_building_commerces guild_building_yields ritual_production_modifier wonder_production_modifier capital_commerce_modifiers capital_yield_modifiers city_food city_happiness coastal_trade_routes commerce_modifiers enslavement_chance extra_health feature_happiness_changes free_experience free_specialist free_units_population_percent great_people_rate_modifier happy_per_military_unit improvement_yield_changes largest_city_happiness max_conscript military_production_modifier soldier_support_per_city specialist_extra_commerces specialist_slots state_religion_free_experience state_religion_great_people_rate_modifier state_religion_happiness state_religion_unit_production_modifier trade_routes worker_speed_modifier commissions hurrys no_war_weariness shared_training specialist_valids"),
    ("civics", Bad, "distance_maintenance_modifier growth_food_modifier num_cities_maintenance_modifier unit_combat_cost_modifiers unit_cost_modifier war_weariness_modifier no_foreign_trade"),
    ("civics", Fixed, "unit_rush_gold"),
    ("civics", Other, "civic_percent_anger food_consumption_per_population governed no_diplomacy_with_enemies no_non_state_religion_spread state_religion"),
    ("civics", Keep, "anarchy_length block_alignment button civic_option_type civilopedia description hidden prereq_civilization prereq_religion prereq_war strategy tech_prereq type upkeep we_love_the_king"),
    ("buildings", Good, "ai_weight airlift all_city_defense apply_free_promotion_on_move area_happiness area_health blocks_enemy_ships bombard_defense bonus_happiness_changes bonus_health_changes bonus_yield_modifiers border_stops_enemies coastal_trade_routes commerce_changes commerce_happinesses commerce_modifiers conquest_keeps_all defender_defense defense domain_free_experiences domain_production_modifiers doom_sight extra_free_promotion food_kept foreign_trade_route_modifier free_bonus free_bonus2 free_bonus3 free_bonus_choices free_building free_mana_spheres free_promotion free_promotion_choices free_promotion_pick free_specialist_counts free_techs free_unit_classes global_counter_commerces global_experience global_happiness global_health global_population_change global_religion_commerce global_resist_modify global_sea_plot_yield_changes global_trade_routes golden_age great_people_rate_change great_people_rate_modifier guard_muster_change guard_ranged_resist guard_unit happiness heal_rate_change health ambush_in_own_lands hold_melee_passes last_stand_damage military_production_modifier naval_capture_percent never_lost_damage no_civic_anger no_unhappiness no_unhealthy_population num_free_bonuses obsolete_safe_commerce_changes plot_radius pre_battle_damage rebirth_promotion rebirth_range religion_changes remove_promotion resist_magic reveals_sites sea_plot_yield_changes see_invisible specialist_commerce_changes specialist_counts specialist_extra_commerces specialist_yield_changes state_religion_commerces trade_route_modifier trade_routes unhappy_production unit_combat_free_experiences worker_speed_modifier yield_changes yield_modifiers"),
    ("buildings", Bad, "global_resist_enemy_modify global_war_weariness_modifier legion_cost_percent maintenance_modifier war_weariness_modifier"),
    ("buildings", Fixed, "train_units"),
    ("buildings", Other, "free_unit_turns global_space_production_modifier government_center great_people_unit_class lifeboat modify_global_counter"),
    ("buildings", Keep, "advanced_start_cost asset bonus bonus_production_modifiers building_class building_class_neededs capital center_in_city cities_prereq civilopedia commerce_change_double_times commerce_change_original_owners conquest_prob cost description equipment exclusive_with flavors graphical_only help holy_city hurry_cost_modifier level_prereq min_area_size never_capture nuke_immune power_value prereq_bonuses prereq_bonuses_needed prereq_building_classes prereq_building_classes_any prereq_building_classes_any_needed prereq_civ prereq_religion prereq_tech prereq_trait production_traits religion_type requires_caster river special_building_type state_religion strategy team_share type water"),
    ("promotions", Good, "adjacent_tile_heal_change ai_weight ambush always_heal amphib anti_flank armor armor_piercing attack_damage_type battle_damage_vs_summons battle_dispel battle_end_charms battle_hex_ward battle_presence battle_revive battle_shield battle_spell battle_spell_pattern battle_spell_power blitz boarding bombard_rate_change bonus_affinities cargo_change chance_first_strikes_change city_attack city_defense collateral_damage_change collateral_damage_protection combat_capture_percent combat_heal_percent combat_percent_global_counter combat_percent_in_borders damage_type_attacks damage_type_resists damage_vs damage_vs_guards defensive_strike_chance defensive_strike_damage double_fortify_bonus enemy_heal_change enemy_route experience_percent fear feature_attacks feature_defenses feature_double_moves first_melee_pattern first_strikes_change flying free_xp_from_combat friendly_heal_change gold_from_combat growth heal_behind hills_defense hills_double_move ignore_building_defense immortal immune_to_capture immune_to_defensive_strike immune_to_fear immune_to_first_strikes immune_to_magic invisible move_discount_change moves_change naval_damage_vs neutral_heal_change opening_cast promotion_combat_mod resist_magic resist_vs river same_tile_heal_change see_invisible spell_caster_xp spell_damage_modify stat_changes strike_spell target_weakest_unit target_weakest_unit_counter terrain_attacks terrain_defenses terrain_double_moves twincast unit_combat_mods visibility_change water_walking withdrawal_change work_rate_modify"),
    ("promotions", Bad, "battle_wild_percent betrayal_chance caster_resist_modify"),
    ("promotions", Other, "ai_control battle_damage_only battle_front_caster better_defender_than_percent capture_unit_combat combat_limit death_recall expire_chance false_colours held modify_global_counter modify_global_counter_on_combat not_alive only_defensive promotion_combat_apply promotion_combat_type promotion_immune1 promotion_immune2 promotion_summon_perk py_per_turn role soldier_percent training"),
    ("promotions", Keep, "bonus_prereq button civilopedia description dispellable equipment graphical_only help min_level mutation prereq_alive promotion_next_level promotion_prereq promotion_prereq_and promotion_prereq_or1 promotion_prereq_or2 promotion_prereq_or3 race removed_by_casting removed_by_combat removed_when_healed secondary sphere state_religion_prereq tech_prereq type unit_classes unit_combats validate"),
    ("spells", Good, "ai_weight ai_weight_city ai_weight_war battle_heal battle_power battle_pattern change_population create_unit_num damage damage_limit dispel immobile_turns range spread_religion"),
    ("spells", Bad, "cost delay resist_modify"),
    ("spells", Fixed, "battle_illusions battle_wonder create_building_type create_improvement_type permanent_unit_create"),
    ("spells", Other, "add_promotion_type1 add_promotion_type2 aura battle_charm convert_unit_type copy_casters_promotions create_feature_type create_unit_promotion create_unit_type damage_type place_on_charge py_result remove_has_casted remove_promotion_type1 remove_promotion_type2 remove_promotion_type3 ritual_charge sacrifice_caster"),
    ("spells", Keep, "ability adjacent_to_water_only allow_ai allow_automate_terrain battle_only buff_caster_only building_class_owned_prereq building_prereq button cast_from_selection caster_min_level caster_must_be_alive caster_no_duration causes_war civilization_prereq civilopedia description display_when_disabled feature_or_prereq1 feature_or_prereq2 global graphical_only has_casted help ignore_has_casted immune_enemy immune_flying immune_neutral immune_not_alive immune_team improvement_prereq in_borders_only in_city_only once prereq_slave_trade promotion_in_stack_prereq promotion_prereq1 promotion_prereq2 py_requirement py_target_label py_targets religion_prereq resistable state_religion_prereq target taught_only tech_prereq type unit_class_prereq unit_combat_prereq unit_in_stack_prereq unit_prereq wonder_only world_action"),
    ("techs", Good, "ai_weight bridge_building commerce_flexible defensive_pact_trading domain_extra_moves extra_water_see_from feature_production_modifier first_free_unit_class forest_paths gold_trading happiness health irrigation map_trading map_visible open_borders_trading peak_movement permanent_alliance_trading river_trade sea_range_change squad_places_change strait_crossing terrain_trades trade_routes vassal_trading water_work"),
    ("techs", Keep, "advanced_start_cost advisor ai_trade_modifier and_pre_reqs asset band button card_alignment card_block_alignment card_religion card_suit civilopedia cost description disable flavors goody_tech help or_pre_reqs power preferred_alignment prereq_religion repeat strategy type water"),
    ("improvements", Good, "acts_as_city canal carries_irrigation city_heal_tech claim_range clear_gold defense_modifier engagement_defense field happiness heal_rate_change improvement_upgrade irrigated_yield_change land_bridge range range_defense_modifier river_side_yield_change route_yield_changes tech_research_bonus tech_research_percent tech_yield_changes visibility_change yield_changes"),
    ("improvements", Bad, "engagement_attacker_first_round_percent upgrade_time"),
    ("improvements", Other, "bonus_convert den_guards enemy_city_adjacent feature_upgrade goody improvement_pillage pillage_gold python_at_range python_on_move spawn_unit_type"),
    ("improvements", Keep, "advanced_start_cost appearance_probability bonus_type_structs civilopedia description feature_makes_valids fresh_water_makes_valid goody_range graphical_only help hills_makes_valid min_city_distance outside_borders permanent prereq_civilization prereq_nature_yields requires_feature requires_flatlands requires_irrigation requires_peak requires_route terrain_makes_valids tiles_per_goody type unique water"),
    ("events", Good, "ai_value attitude_modifier bonus_change building_change building_extra_commerces building_extra_happies building_extra_healths building_extra_yields convert_own_cities culture espionage_points food food_percent free_specialist_counts gold golden_age happy health improvement_change num_free_units our_attitude_modifier plot_extra_yields population_change random_gold route_change tech_percent unit_class_promotions unit_combat_promotions unit_experience"),
    ("events", Bad, "declare_war disband_unit hurry_anger inflation_mod max_pillage min_pillage revolt_turns tech_cost_percent unit_immobile_turns"),
    ("events", Other, "additional_events bonus_gift bonus_type building_class convert_other_cities feature_change feature_type global_counter gold_to_player happy_turns improvement_type python_callback route_type unit_class unit_promotion"),
    ("events", Keep, "button clear_events description max_num_religions pick_city pick_other_player_city prereq_alignment prereq_bonus prereq_civilization prereq_religion prereq_state_religion prereq_tech python_can_do python_help quest tech_flavors tech_min_turns_left type unit_name world_news_texts"),
    ("traits", Good, "commerce_changes commerce_modifiers great_people_rate_modifier happiness health max_global_building_production_modifier max_player_building_production_modifier max_team_building_production_modifier raid_gold_modifier starting_gold summon_multiplier free_promotions gold_from_kill mana_tile_commerce capital_golden_age_civilizations"),
    ("traits", Fixed, "unit_rush_gold"),
    ("traits", Bad, "city_perk_level_change level_experience_modifier upgrade_cost_modifier upkeep_modifier"),
    ("traits", Other, "adaptive agnostic assimilation barbarian_ally extra_yield_thresholds ignore_food insane first_city_specialists max_anarchy max_cities raid_war_squads sprawling starting_unit_class"),
    ("traits", Keep, "description free_promotion_unit_combats house_commerce_modifier house_distance_maintenance_modifier house_free_experience house_great_people_rate_modifier house_num_cities_maintenance_modifier house_perk_family house_perk_tier house_requires_coastal house_ritual_production_modifier house_unit_combat_free_experience house_unit_combat_free_promotions house_unit_combat_production_modifier house_wonder_production_modifier house_yield_modifier selectable short_description type"),
    ("religions", Good, "free_units global_religion_commerces holy_city_commerces spread_factor state_religion_commerces religion_hero1 religion_hero2 religion_tech1 religion_tech2 free_unit_class"),
    ("religions", Other, "global_counter_found global_counter_spread sneak_attack update_sight deniable_raids betrayal"),
    ("religions", Keep, "adjective alignment alignment_best alignment_worst button civilopedia description hidden tech_prereq type"),
    ("projects", Good, "ai_weight"),
    ("projects", Other, "modify_global_counter world_ritual"),
    ("projects", Keep, "alternative_techs anyone_prereq_project bonus_production_modifiers button civilopedia cost description help max_global_instances max_team_instances prereq_civilization prereq_global_counter repeat_cost_percent strategy tech_prereq type"),
    ("units", Good, "ai_weight armor bombard_range bombard_rate cargo chance_first_strikes city_attack city_defense collateral_damage collateral_damage_limit collateral_damage_max_units damage_type_attacks damage_vs damage_vs_guards damage_vs_large defensive_strike_chance defensive_strike_damage first_strikes free_promotion_pick heal_percent hills_defense moves resist_vs stats strength strength_defense tier unit_combat_mods weapon_tier withdrawal_prob work_rate"),
];

fn kind_of(table: &str, key: &str) -> Option<Kind> {
    KEYS.iter().find(|(t, _, keys)| *t == table && keys.split(' ').any(|k| k == key)).map(|&(_, kind, _)| kind)
}

/// The tables with a value function, by the name of their data file.
const TABLES: [&str; 11] = ["buildings", "civics", "events", "improvements", "projects", "promotions", "religions", "spells", "techs", "traits", "units"];

// ----------------------------------------------------------------------------
// The data files
// ----------------------------------------------------------------------------

/// The data directory, each file read from the disk once. The texts are left out: no value reads
/// them, and they are a third of a loaded copy.
struct Files {
    dir: PathBuf,
    read: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl DataSource for Files {
    fn read(&self, rel: &str) -> Result<Vec<u8>, String> {
        if rel.starts_with("text/") {
            return Ok(Vec::new());
        }
        if let Some(bytes) = self.read.borrow().get(rel) {
            return Ok(bytes.clone());
        }
        let bytes = dir_source(&self.dir).read(rel)?;
        self.read.borrow_mut().insert(rel.to_string(), bytes.clone());
        Ok(bytes)
    }

    fn list_dir(&self, rel: &str) -> Vec<String> {
        dir_source(&self.dir).list_dir(rel)
    }
}

/// An entry as the files have it: its type and its keys.
struct Row {
    name: String,
    keys: Vec<(String, Value)>,
}

impl Row {
    fn get(&self, key: &str) -> Option<&Value> {
        self.keys.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Has `key`, with a value that does something.
    fn has(&self, key: &str) -> bool {
        self.get(key).is_some_and(is_effect)
    }
}

type Rows = BTreeMap<&'static str, Vec<Row>>;

/// The rows of [`TABLES`], the cards' after the table's own, as the loader merges them: a row's
/// place is its index in the typed table.
fn read_rows(files: &Files, d: &GameData) -> Rows {
    let doc = |rel: &str| -> Value {
        let bytes = files.read(rel).unwrap_or_else(|e| panic!("{e}"));
        jsonc::parse(&String::from_utf8_lossy(&bytes)).unwrap_or_else(|e| panic!("{rel}: {e:?}"))
    };
    let mut docs: Vec<(String, Value)> = TABLES.iter().map(|t| (t.to_string(), doc(&format!("json/{t}.jsonc")))).collect();
    let mut cards: Vec<String> = files.list_dir("json/cards").into_iter().filter(|n| n.ends_with(".jsonc")).collect();
    cards.sort();
    for name in cards {
        if let Value::Obj(tables) = doc(&format!("json/cards/{name}")) {
            docs.extend(tables);
        }
    }
    let mut out = Rows::new();
    for table in TABLES {
        let mut rows = Vec::new();
        for (_, list) in docs.iter().filter(|(t, _)| t == table) {
            for entry in list.as_arr().unwrap_or(&[]) {
                let name = entry.get("type").and_then(Value::as_str).unwrap_or("").to_string();
                assert_eq!(d.reg.entry(&name).map(|e| e.index as usize), Some(rows.len()), "{table}: {name} is not where the loader puts it");
                rows.push(Row { name, keys: entry.as_obj().unwrap_or(&[]).to_vec() });
            }
        }
        out.insert(table, rows);
    }
    out
}

/// A value that does something: not zero, false, empty or `NONE`.
fn is_effect(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) | Value::Int(0) => false,
        Value::Float(f) => *f != 0.0,
        Value::Str(s) => !s.is_empty() && s != "NONE",
        Value::Arr(items) => items.iter().any(is_effect),
        Value::Obj(members) => members.iter().any(|(_, x)| is_effect(x)),
        _ => true,
    }
}

/// Holds a number other than zero.
fn has_number(v: &Value) -> bool {
    match v {
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::Arr(items) => items.iter().any(has_number),
        Value::Obj(members) => members.iter().any(|(_, x)| has_number(x)),
        _ => false,
    }
}

/// `v` with every number in it that is not zero raised by half its size, at least 1 (-20 becomes
/// -10: a drawback made smaller, or a saving).
fn raised(v: &Value) -> Value {
    match v {
        Value::Int(i) if *i != 0 => Value::Int(i + (i.abs() / 2).max(1)),
        Value::Float(f) => Value::Float(f + f.abs() / 2.0),
        Value::Arr(items) => Value::Arr(items.iter().map(raised).collect()),
        Value::Obj(members) => Value::Obj(members.iter().map(|(k, x)| (k.clone(), raised(x))).collect()),
        other => other.clone(),
    }
}

/// `old` with `more` added: numbers and lists of numbers are summed; `None` when `old` holds
/// something else already.
fn added(old: Option<&Value>, more: &Value) -> Option<Value> {
    let Some(old) = old.filter(|v| is_effect(v)) else { return Some(more.clone()) };
    match (old, more) {
        (Value::Int(a), Value::Int(b)) => Some(Value::Int(a + b)),
        (Value::Arr(a), Value::Arr(b)) => {
            let sum = |i: usize| -> Option<Value> {
                let at = |list: &[Value]| list.get(i).map_or(Some(0), Value::as_i64);
                Some(Value::Int(at(a)? + at(b)?))
            };
            (0..a.len().max(b.len())).map(sum).collect::<Option<Vec<Value>>>().map(Value::Arr)
        }
        _ => None,
    }
}

/// The data with `patches` made. A game holds its data for the process's lifetime, so a copy is
/// never freed (about 10 MB each, some 20 to 40 copies).
fn patched(files: &Files, patches: &[Patch]) -> &'static GameData {
    let d = GameData::load_patched(files, patches).unwrap_or_else(|e| panic!("{e}"));
    Box::leak(Box::new(d))
}

// ----------------------------------------------------------------------------
// The situations
// ----------------------------------------------------------------------------

const US: PlayerId = PlayerId(0);
const THEM: PlayerId = PlayerId(1);

/// A constructed game, valued for player 0.
struct Sit {
    name: String,
    g: Game,
    view: View,
    cities: Vec<CityId>,
    /// One unit of each kind that picks promotions.
    units: Vec<UnitId>,
    /// The spells these casters can cast where they stand.
    casters: Vec<UnitId>,
    casts: BTreeSet<(UnitId, usize)>,
    /// The plots around the first city.
    plots: Vec<PlotIdx>,
    /// The event whose options are valued: in the first city, with a unit and a neighbour.
    event: EventTriggeredData,
    /// Some city's plots reach water.
    sea: bool,
    late: bool,
    /// Also reads the unit roles and the projects, which are slow to value.
    roles: bool,
}

struct Setup {
    civ: &'static str,
    /// All techs but the dearest known, two cities of 8, buildings, a state religion, casters;
    /// otherwise the first techs and a city of 3 (1 where food is ignored).
    late: bool,
    coast: bool,
    war: bool,
    roles: bool,
}

/// An ordinary civilization in several states, and every civilization with a rule of its own
/// (Infernals eat nothing, Kuriotates' settlements and wide cities, Khazad vaults, Sidar shades,
/// Illians' ice, agnostic Grigori, Bannor, Calabim vampires).
const SETUPS: [Setup; 13] = [
    Setup { civ: "ELOHIM", late: false, coast: false, war: false, roles: false },
    Setup { civ: "ELOHIM", late: true, coast: false, war: false, roles: true },
    Setup { civ: "ELOHIM", late: true, coast: true, war: false, roles: true },
    Setup { civ: "ELOHIM", late: true, coast: false, war: true, roles: false },
    Setup { civ: "INFERNAL", late: false, coast: false, war: false, roles: false },
    Setup { civ: "INFERNAL", late: true, coast: false, war: false, roles: false },
    Setup { civ: "KURIOTATES", late: true, coast: false, war: false, roles: false },
    Setup { civ: "KHAZAD", late: true, coast: false, war: false, roles: false },
    Setup { civ: "SIDAR", late: true, coast: false, war: false, roles: false },
    Setup { civ: "ILLIANS", late: true, coast: false, war: false, roles: false },
    Setup { civ: "GRIGORI", late: true, coast: false, war: false, roles: false },
    Setup { civ: "BANNOR", late: true, coast: false, war: true, roles: false },
    Setup { civ: "CALABIM", late: true, coast: false, war: false, roles: false },
];

const EARLY_TECHS: [&str; 5] = ["TECH_AGRICULTURE", "TECH_ANCIENT_CHANTS", "TECH_CRAFTING", "TECH_EXPLORATION", "TECH_MINING"];
/// The late state knows every tech up to this cost (Guilds is 3200) that is no card.
const LATE_COST: i32 = 3600;

fn situation(setup: &Setup) -> Sit {
    let civ = format!("CIVILIZATION_{}", setup.civ);
    let mut g = crate::testkit::one_landmass_game_with(43, &[civ.as_str(), "CIVILIZATION_HIPPUS"]);
    let d = g.d;
    let (ours, theirs) = (g.players[US].team, g.players[THEM].team);

    // Land: hills, forests, resources.
    let at = |g: &Game, x: i32, y: i32| g.map.plot_xy(x, y).expect("a plot of the map");
    for (x, y) in [(7, 6), (5, 4), (12, 5)] {
        let q = at(&g, x, y);
        g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
    }
    for (x, y) in [(5, 6), (7, 4), (12, 7)] {
        let q = at(&g, x, y);
        g.plot_set_feature_type(q, d.ty::<FeatureType>("FEATURE_FOREST"));
    }
    for (x, y, bonus) in [(6, 4, "BONUS_CORN"), (7, 5, "BONUS_GEMS"), (6, 7, "BONUS_COW"), (5, 4, "BONUS_COPPER")] {
        let q = at(&g, x, y);
        g.plot_set_bonus_type(q, d.ty::<BonusType>(bonus));
    }

    let known: Vec<TechType> = if setup.late {
        d.techs.keys().filter(|&t| d.techs[t].card.is_none() && !d.techs[t].disable && !d.techs[t].repeat && (0..=LATE_COST).contains(&d.techs[t].research_cost)).collect()
    } else {
        EARLY_TECHS.iter().filter_map(|t| d.ty::<TechType>(t)).collect()
    };
    for t in known {
        g.team_set_has_tech(ours, t, true, Some(US), false, false);
    }

    // Cities: (6, 5) has no water next to it, (11, 3) is on the coast.
    let mut cities = Vec::new();
    if setup.coast {
        cities.push(g.player_init_city(US, 11, 3, true, true));
    }
    cities.push(g.player_init_city(US, 6, 5, true, true));
    if setup.late && !setup.coast {
        cities.push(g.player_init_city(US, 11, 6, true, true));
    }
    g.player_init_city(THEM, 16, 6, true, true);
    g.team_meet(ours, theirs, false);
    for (x, y, improvement) in [(6, 4, "IMPROVEMENT_FARM"), (5, 5, "IMPROVEMENT_COTTAGE"), (7, 6, "IMPROVEMENT_MINE")] {
        let q = at(&g, x, y);
        g.plot_set_improvement_type(q, d.ty::<ImprovementType>(improvement));
    }
    // A civilization that ignores food: early, one citizen, whose first growth more food would
    // bring soonest if it counted (`P4`); late, no specialist slots, so that
    // no specialist is allowed but by a civic (`USE`).
    let no_eater = g.players[US].ignore_food;
    let buildings: &[&str] = if no_eater { &["BUILDING_MONUMENT"] } else { &["BUILDING_MONUMENT", "BUILDING_ELDER_COUNCIL", "BUILDING_MARKET"] };
    for &c in &cities {
        g.city_set_population(c, if setup.late { 8 } else if no_eater { 1 } else { 3 });
        if setup.late {
            for &name in buildings {
                if let Some(b) = d.ty::<BuildingType>(name) {
                    g.city_set_num_real_building(c, b, 1);
                }
            }
            for name in ["BONUS_COPPER", "BONUS_GEMS", "BONUS_MANA_FIRE"] {
                if let Some(b) = d.ty::<BonusType>(name) {
                    g.city_change_num_bonuses(c, b, 1);
                }
            }
        }
    }
    if setup.late && !g.players[US].agnostic {
        let religion = d.t::<ReligionType>(if g.players[US].ignore_food { "RELIGION_THE_ASHEN_VEIL" } else { "RELIGION_RUNES_OF_KILMORPH" });
        g.city_set_has_religion(cities[0], religion, true, false, false);
        g.player_set_last_state_religion(US, Some(religion));
    }
    g.players[US].gold = 200;
    for &c in &cities {
        g.city_assign_working_plots(c);
        set_room(&mut g, c, 1, 1);
    }

    // Units, in the first city.
    let (x, y) = (g.cities[cities[0]].x, g.cities[cities[0]].y);
    let mut kinds = vec!["UNIT_WARRIOR", "UNIT_ARCHER", "UNIT_HORSEMAN", "UNIT_CATAPULT", "UNIT_ADEPT"];
    if setup.coast {
        kinds.push("UNIT_GALLEY");
    }
    let mut units = Vec::new();
    for name in kinds {
        units.push(g.player_init_unit(US, d.t::<UnitType>(name), x, y, None, None));
    }
    let mut casters = Vec::new();
    if setup.late {
        // A mage who knows every sphere's first two steps.
        let mage = g.player_init_unit(US, d.t::<UnitType>("UNIT_MAGE"), x, y, None, None);
        let first: Vec<PromotionType> = d.promotions.keys().filter(|&pr| d.promotions[pr].bonus_prereq.is_some()).collect();
        let second: Vec<PromotionType> = d.promotions.keys().filter(|&pr| d.promotions[pr].promotion_prereq_and.is_some() && d.promotions[pr].prereq_promotion.is_some_and(|q| first.contains(&q))).collect();
        for pr in ["PROMOTION_CHANNELING1", "PROMOTION_CHANNELING2"].iter().filter_map(|n| d.ty::<PromotionType>(n)).chain(first).chain(second) {
            g.unit_set_has_promotion(mage, pr, true);
        }
        casters.push(units[4]);
        casters.push(mage);
    }
    if setup.war {
        g.team_declare_war(ours, theirs, false, None);
        for ux in [8, 9] {
            g.player_init_unit(THEM, d.t::<UnitType>("UNIT_WARRIOR"), ux, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
    }
    g.update_plot_groups();

    let around = |g: &Game, c: CityId| -> Vec<PlotIdx> { (0..g.city_num_city_plots(c).max(0) as usize).filter_map(|i| g.city_index_plot(c, i)).collect() };
    let sea = cities.iter().any(|&c| around(&g, c).into_iter().any(|q| g.plot_is_water(q)));
    let home = g.city_plot(cities[0]);
    let plots = around(&g, cities[0]).into_iter().filter(|&q| q != home).collect();
    let mut casts = BTreeSet::new();
    for &u in &casters {
        casts.extend(d.spells.keys().filter(|&s| g.unit_can_cast(u, s, false)).map(|s| (u, s.idx())));
    }
    let event = EventTriggeredData {
        id: TriggeredId(0),
        trigger: EventTriggerType::from_usize(0),
        turn: g.game_turn(),
        player: US,
        city: Some(cities[0]),
        plot_x: x,
        plot_y: y,
        unit: Some(units[0]),
        other_player: Some(THEM),
        other_player_city: None,
        religion: None,
        corporation: None,
        building: None,
        text: String::new(),
        global_text: String::new(),
    };
    let view = View::new(&g, US);
    let name = format!("{}{}{}{}", setup.civ, if setup.late { ", late" } else { ", early" }, if setup.coast { ", coast" } else { "" }, if setup.war { ", war" } else { "" });
    Sit { name, g, view, cities, units, casters, casts, plots, event, sea, late: setup.late, roles: setup.roles }
}

/// The citizens city `c` can take before it is unhappy, and before it is unhealthy.
fn room(g: &Game, c: CityId) -> (i32, i32) {
    (g.city_happy_level(c) - g.city_unhappy_level(c, 0), g.city_good_health(c) - g.city_bad_health(c, false, 0))
}

fn set_room(g: &mut Game, c: CityId, happy: i32, health: i32) {
    let now = room(g, c);
    g.city_change_extra_happiness(c, happy - now.0);
    g.city_change_extra_health(c, health - now.1);
}

fn always(_: &Sit) -> bool {
    true
}

fn ignores_food(s: &Sit) -> bool {
    s.g.players[US].ignore_food
}

fn no_sea(s: &Sit) -> bool {
    !s.sea
}

fn no_state_religion(s: &Sit) -> bool {
    s.g.player_get_state_religion(US).is_none()
}

/// A big city that makes less food than its citizens would eat if its civilization did not ignore
/// food.
fn big_no_eater(s: &Sit) -> bool {
    ignores_food(s) && s.late
}

// ----------------------------------------------------------------------------
// The values
// ----------------------------------------------------------------------------

/// The roles a city trains a unit for, with the decision log's names (`Role::name`).
const ROLES: [(Role, &str); 14] = [
    (Role::Defense, "defense"),
    (Role::Attack, "attack"),
    (Role::Worker, "worker"),
    (Role::Settler, "settler"),
    (Role::Hero, "hero"),
    (Role::Mage, "mage"),
    (Role::Priest, "priest"),
    (Role::Explore, "explore"),
    (Role::Siege, "siege"),
    (Role::CityAttack, "city_attack"),
    (Role::SeaWorker, "sea_worker"),
    (Role::Transport, "transport"),
    (Role::SeaExplore, "sea_explore"),
    (Role::SeaHero, "sea_hero"),
];

/// The values the chooser `ask` compared, by option, read from the decision log.
fn logged(kind: &'static str, slot: &'static str, ask: impl FnOnce()) -> BTreeMap<String, i64> {
    dlog::enable();
    dlog::reset();
    ask();
    dlog::close(kind, slot, "sanity");
    let text = dlog::json().unwrap_or_default();
    dlog::reset();
    dlog::disable();
    let doc = jsonc::parse(&text).unwrap_or_else(|e| panic!("the decision log's JSON: {e:?}"));
    let mut out = BTreeMap::new();
    for stats in doc.get("kinds").and_then(Value::as_arr).unwrap_or(&[]) {
        let is = |key: &str, want: &str| stats.get(key).and_then(Value::as_str) == Some(want);
        if !is("kind", kind) || !is("slot", slot) {
            continue;
        }
        for o in stats.get("options").and_then(Value::as_arr).unwrap_or(&[]) {
            let number = |key: &str| o.get(key).and_then(Value::as_i64);
            if let (Some(name), Some(max), Some(1..)) = (o.get("name").and_then(Value::as_str), number("max"), number("valued")) {
                out.insert(name.to_string(), max);
            }
        }
    }
    out
}

/// What the AI finds the entries `ids` of `table` worth in situation `s`, with the data its game
/// holds now: for each entry one value per city, unit or plot ([`label`] names them), `None`
/// where the AI never asks.
fn worths(s: &Sit, table: &str, ids: &[usize]) -> Vec<Vec<Option<i64>>> {
    let g = &s.g;
    let d = g.d;
    match table {
        "buildings" => ids.iter().map(|&i| s.cities.iter().map(|&c| Some(i64::from(crate::production::building_value(g, c, BuildingType::from_usize(i), 0)))).collect()).collect(),
        "civics" => ids.iter().map(|&i| vec![Some(i64::from(crate::empire::civic_value(g, US, CivicType::from_usize(i))))]).collect(),
        "events" => ids.iter().map(|&i| vec![Some(crate::events::event_worth(g, US, &s.event, EventType::from_usize(i)))]).collect(),
        "improvements" => ids
            .iter()
            .map(|&i| {
                let imp = ImprovementType::from_usize(i);
                let build = d.builds.keys().find(|&b| d.builds[b].improvement == Some(imp));
                let team = g.players[US].team;
                s.plots.iter().map(|&q| build.filter(|_| g.plot_can_have_improvement(q, imp, Some(team), false)).map(|b| i64::from(crate::workers::build_worth(g, &s.view, US, q, b)))).collect()
            })
            .collect(),
        "projects" => {
            let found: Vec<BTreeMap<String, i64>> = if s.roles { s.cities.iter().map(|&c| logged("project", "", || crate::production::compare_projects(g, c))).collect() } else { Vec::new() };
            ids.iter().map(|&i| found.iter().map(|m| m.get(&d.projects[ProjectType::from_usize(i)].base.type_).copied()).collect()).collect()
        }
        "promotions" => ids
            .iter()
            .map(|&i| {
                let pr = PromotionType::from_usize(i);
                let value = |u: UnitId| {
                    let fits = g.unit_get_unit_combat_type(u).is_some_and(|k| d.promotions[pr].unit_combat[k]);
                    (fits && !g.units[u].has_promotion[pr]).then(|| i64::from(crate::ext::promotion_value(g, u, pr, crate::units::promotion_value(g, u, pr))))
                };
                s.units.iter().map(|&u| value(u)).collect()
            })
            .collect(),
        "religions" => ids.iter().map(|&i| vec![Some(i64::from(crate::empire::religion_value(g, US, ReligionType::from_usize(i))))]).collect(),
        "spells" => ids
            .iter()
            .map(|&i| {
                let spell = SpellType::from_usize(i);
                let cast = |u: UnitId| {
                    s.casts.contains(&(u, i)).then(|| {
                        let value = crate::magic::turn_value(g, &s.view, u, spell).unwrap_or_else(|| crate::casting::ffh_value(g, u, spell));
                        i64::from(crate::ext::spell_value(g, u, spell, value))
                    })
                };
                std::iter::once(Some(i64::from(crate::magic::spell_worth(d, spell)))).chain(s.casters.iter().map(|&u| cast(u))).collect()
            })
            .collect(),
        "techs" => {
            let team = g.players[US].team;
            let techs: Vec<TechType> = ids.iter().map(|&i| TechType::from_usize(i)).collect();
            let values = crate::research::tech_worths(g, US, &techs);
            techs.iter().zip(values).map(|(&t, v)| vec![(!g.team_is_has_tech(team, Some(t))).then_some(i64::from(v))]).collect()
        }
        "traits" => ids
            .iter()
            .map(|&i| {
                let tr = TraitType::from_usize(i);
                vec![(!d.traits[tr].is_perk()).then(|| crate::events::trait_value(g, US, tr))]
            })
            .collect(),
        "units" => {
            let found: Vec<BTreeMap<String, i64>> = if s.roles {
                ROLES
                    .iter()
                    .map(|&(role, name)| {
                        logged("unit", name, || {
                            let _ = crate::production::best_unit(g, s.cities[0], role);
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            ids.iter()
                .map(|&i| {
                    let ut = UnitType::from_usize(i);
                    let info = &d.units[ut];
                    let mut v = vec![Some(i64::from(crate::view::type_attack_power(d, ut))), Some(i64::from(crate::view::type_defense_power(d, ut))), Some(crate::production::type_city_defense(d, info))];
                    v.extend(found.iter().map(|m| m.get(&info.base.type_).copied()));
                    v
                })
                .collect()
        }
        other => panic!("no value function for {other}"),
    }
}

/// What the `k`th value of an entry of `table` is a value to.
fn label(s: &Sit, table: &str, k: usize) -> String {
    let unit = |u: UnitId| s.g.d.units[s.g.units[u].unit_type].base.type_.clone();
    match table {
        "buildings" | "projects" => format!("city {}", k + 1),
        "promotions" => unit(s.units[k]),
        "improvements" => format!("plot {:?}", s.g.map.xy(s.plots[k])),
        "spells" if k == 0 => "a caster to come".to_string(),
        "spells" => format!("cast by {}", unit(s.casters[k - 1])),
        "units" => match k {
            0 => "attack power".to_string(),
            1 => "defence power".to_string(),
            2 => "city defence".to_string(),
            _ => format!("role {}", ROLES[k - 3].1),
        },
        _ => "the player".to_string(),
    }
}

// ----------------------------------------------------------------------------
// The checks
// ----------------------------------------------------------------------------

/// The findings: `property table entity field` and where each shows.
#[derive(Default)]
struct Findings(BTreeMap<String, Vec<String>>);

impl Findings {
    fn add(&mut self, prop: &str, table: &str, entity: &str, field: &str, detail: String) {
        self.0.entry(format!("{prop} {table} {entity} {field}")).or_default().push(detail);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Expect {
    NotFall,
    NotRise,
    /// Falls: what is taken away was of use.
    Fall,
}

impl Expect {
    fn holds(self, was: i64, now: i64) -> bool {
        match self {
            Expect::NotFall => now >= was,
            Expect::NotRise => now <= was,
            Expect::Fall => now < was,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Expect::NotFall => "must not fall",
            Expect::NotRise => "must not rise",
            Expect::Fall => "must fall",
        }
    }
}

/// One changed key of one entry, and what its value must do.
struct Probe {
    prop: &'static str,
    table: &'static str,
    id: usize,
    entity: String,
    field: String,
    /// What the change is, in words.
    change: String,
    patch: Patch,
    expect: Expect,
    when: fn(&Sit) -> bool,
}

/// `P2`: every number of every beneficial or harmful key raised, every beneficial flag taken away.
fn step_probes(rows: &Rows, findings: &mut Findings, skipped: &mut BTreeSet<String>) -> Vec<Probe> {
    let mut out = Vec::new();
    for table in TABLES {
        for (id, row) in rows[table].iter().enumerate() {
            for (key, v) in &row.keys {
                let kind = kind_of(table, key);
                if kind.is_none() && table != "units" {
                    findings.add("KEYS", table, "*", key, format!("{} has it and KEYS does not say what it is", row.name));
                }
                if !is_effect(v) {
                    continue;
                }
                let good = match kind {
                    Some(Good | Fixed) => true,
                    Some(Bad) => false,
                    Some(Other) | None => {
                        skipped.insert(format!("{table}.{key}"));
                        continue;
                    }
                    Some(Keep) => continue,
                };
                let step = has_number(v) && kind != Some(Fixed);
                let (change, patch, more) = if step { ("raised".to_string(), Patch::set(table, &row.name, key, raised(v)), good) } else { ("taken away".to_string(), Patch::remove(table, &row.name, key), !good) };
                let expect = if more { Expect::NotFall } else { Expect::NotRise };
                out.push(Probe { prop: "P2", table, id, entity: row.name.clone(), field: key.clone(), change, patch, expect, when: always });
            }
        }
    }
    out
}

/// An effect no city or civilization of the situations `when` picks can use, given to `carriers`
/// entries of `table` that `takes` accepts.
struct Useless {
    table: &'static str,
    field: &'static str,
    /// What the finding is called: the field and what is missing.
    name: &'static str,
    value: &'static str,
    carriers: usize,
    takes: fn(&Row) -> bool,
    when: fn(&Sit) -> bool,
}

/// An ordinary building: it has a price and no civilization of its own.
fn plain_building(r: &Row) -> bool {
    r.get("cost").and_then(Value::as_i64).is_some_and(|c| c > 0) && !r.has("prereq_civ")
}

fn plain_civic(r: &Row) -> bool {
    !r.has("hidden")
}

fn gold_event(r: &Row) -> bool {
    r.has("gold")
}

fn worked_improvement(r: &Row) -> bool {
    matches!(r.name.as_str(), "IMPROVEMENT_COTTAGE" | "IMPROVEMENT_MINE" | "IMPROVEMENT_WORKSHOP")
}

/// A fighter's promotion that no caster, priest or ship can take.
fn fighters_only(r: &Row) -> bool {
    let takes = |k: &str| r.get("unit_combats").and_then(|v| v.get(k)).is_some();
    takes("UNITCOMBAT_MELEE") && !takes("UNITCOMBAT_ADEPT") && !takes("UNITCOMBAT_DISCIPLE") && !takes("UNITCOMBAT_NAVAL")
}

fn any_trait(r: &Row) -> bool {
    !r.has("house_perk_tier")
}

const USELESS: &[Useless] = &[
    Useless { table: "buildings", field: "yield_changes", name: "food_to_no_eater", value: "[3, 0, 0]", carriers: 2, takes: plain_building, when: ignores_food },
    Useless { table: "buildings", field: "yield_modifiers", name: "food_percent_to_no_eater", value: "[50, 0, 0]", carriers: 2, takes: plain_building, when: ignores_food },
    Useless { table: "buildings", field: "food_kept", name: "food_kept_to_no_eater", value: "30", carriers: 2, takes: plain_building, when: ignores_food },
    Useless { table: "buildings", field: "health", name: "health_to_no_eater", value: "3", carriers: 2, takes: plain_building, when: ignores_food },
    Useless { table: "buildings", field: "sea_plot_yield_changes", name: "sea_yields_without_sea", value: "[2, 2, 2]", carriers: 2, takes: plain_building, when: no_sea },
    Useless { table: "buildings", field: "coastal_trade_routes", name: "coastal_routes_without_coast", value: "2", carriers: 2, takes: plain_building, when: no_sea },
    Useless { table: "buildings", field: "domain_free_experiences", name: "ship_experience_without_sea", value: "{\"DOMAIN_SEA\": 4}", carriers: 2, takes: plain_building, when: no_sea },
    Useless { table: "buildings", field: "domain_production_modifiers", name: "ship_hammers_without_sea", value: "{\"DOMAIN_SEA\": 50}", carriers: 2, takes: plain_building, when: no_sea },
    Useless { table: "buildings", field: "bonus_happiness_changes", name: "happiness_of_a_resource_not_owned", value: "{\"BONUS_WHALE\": 3}", carriers: 2, takes: plain_building, when: always },
    Useless { table: "buildings", field: "bonus_health_changes", name: "health_of_a_resource_not_owned", value: "{\"BONUS_BANANA\": 3}", carriers: 2, takes: plain_building, when: always },
    Useless { table: "buildings", field: "bonus_yield_modifiers", name: "yield_of_a_resource_not_owned", value: "[{\"bonus_type\": \"BONUS_WHALE\", \"yield_modifiers\": [0, 50, 50]}]", carriers: 2, takes: plain_building, when: always },
    Useless { table: "buildings", field: "state_religion_commerces", name: "state_religion_commerce_without_one", value: "[5, 5, 5]", carriers: 2, takes: plain_building, when: no_state_religion },
    Useless { table: "civics", field: "state_religion_happiness", name: "religion_happiness_without_one", value: "3", carriers: 4, takes: plain_civic, when: no_state_religion },
    Useless { table: "civics", field: "state_religion_unit_production_modifier", name: "religion_units_without_one", value: "50", carriers: 4, takes: plain_civic, when: no_state_religion },
    Useless { table: "civics", field: "state_religion_free_experience", name: "religion_experience_without_one", value: "5", carriers: 4, takes: plain_civic, when: no_state_religion },
    Useless { table: "civics", field: "coastal_trade_routes", name: "coastal_routes_without_coast", value: "2", carriers: 4, takes: plain_civic, when: no_sea },
    Useless { table: "civics", field: "extra_health", name: "health_to_no_eater", value: "3", carriers: 4, takes: plain_civic, when: ignores_food },
    Useless { table: "civics", field: "building_happiness_changes", name: "happiness_of_a_building_not_owned", value: "{\"BUILDINGCLASS_TEMPLE_OF_LEAVES\": 3}", carriers: 4, takes: plain_civic, when: always },
    Useless { table: "civics", field: "feature_happiness_changes", name: "happiness_of_a_feature_not_there", value: "{\"FEATURE_JUNGLE\": 2}", carriers: 4, takes: plain_civic, when: always },
    Useless { table: "civics", field: "improvement_yield_changes", name: "sea_improvement_without_sea", value: "[{\"improvement_type\": \"IMPROVEMENT_FISHING_BOATS\", \"improvement_yields\": [2, 2, 2]}]", carriers: 4, takes: plain_civic, when: no_sea },
    Useless { table: "civics", field: "improvement_yield_changes", name: "farm_food_to_no_eater", value: "[{\"improvement_type\": \"IMPROVEMENT_FARM\", \"improvement_yields\": [3, 0, 0]}, {\"improvement_type\": \"IMPROVEMENT_COTTAGE\", \"improvement_yields\": [3, 0, 0]}, {\"improvement_type\": \"IMPROVEMENT_MINE\", \"improvement_yields\": [3, 0, 0]}]", carriers: 4, takes: plain_civic, when: ignores_food },
    Useless { table: "events", field: "food", name: "food_to_no_eater", value: "50", carriers: 3, takes: gold_event, when: ignores_food },
    Useless { table: "events", field: "health", name: "health_to_no_eater", value: "3", carriers: 3, takes: gold_event, when: ignores_food },
    Useless { table: "improvements", field: "yield_changes", name: "food_to_no_eater", value: "[3, 0, 0]", carriers: 3, takes: worked_improvement, when: ignores_food },
    Useless { table: "promotions", field: "spell_damage_modify", name: "spell_damage_to_no_caster", value: "50", carriers: 2, takes: fighters_only, when: always },
    Useless { table: "promotions", field: "caster_resist_modify", name: "spell_strength_to_no_caster", value: "-50", carriers: 2, takes: fighters_only, when: always },
    Useless { table: "promotions", field: "spell_caster_xp", name: "spell_experience_to_no_caster", value: "50", carriers: 2, takes: fighters_only, when: always },
    Useless { table: "promotions", field: "work_rate_modify", name: "work_rate_to_no_worker", value: "50", carriers: 2, takes: fighters_only, when: always },
    Useless { table: "promotions", field: "cargo_change", name: "cargo_to_no_ship", value: "2", carriers: 2, takes: fighters_only, when: always },
    Useless { table: "promotions", field: "bonus_affinities", name: "affinity_to_a_resource_not_owned", value: "{\"BONUS_NIGHTMARE\": 10}", carriers: 2, takes: fighters_only, when: always },
    Useless { table: "techs", field: "health", name: "health_to_no_eater", value: "3", carriers: 3, takes: |r| r.has("card_suit"), when: ignores_food },
    Useless { table: "traits", field: "health", name: "health_to_no_eater", value: "3", carriers: 3, takes: any_trait, when: ignores_food },
];

/// `P4`: each effect of [`USELESS`] on a few entries. A table's entries are taken in turn, so that
/// different effects land on different ones.
fn useless_probes(rows: &Rows) -> Vec<Probe> {
    let mut out = Vec::new();
    let mut next: BTreeMap<&str, usize> = BTreeMap::new();
    for u in USELESS {
        let more = jsonc::parse(u.value).unwrap_or_else(|e| panic!("{}: {e:?}", u.value));
        let list = &rows[u.table];
        let start = next.entry(u.table).or_insert(0);
        let mut given = 0;
        for k in 0..list.len() {
            let id = (*start + k) % list.len();
            let row = &list[id];
            if !(u.takes)(row) {
                continue;
            }
            let Some(value) = added(row.get(u.field), &more) else { continue };
            let change = format!("given {} {}", u.field, u.value);
            out.push(Probe { prop: "P4", table: u.table, id, entity: row.name.clone(), field: u.name.to_string(), change, patch: Patch::set(u.table, &row.name, u.field, value), expect: Expect::NotRise, when: u.when });
            given += 1;
            if given == u.carriers {
                *start = (id + 1) % list.len();
                break;
            }
        }
        assert!(given > 0, "nothing in {} can take {}", u.table, u.name);
    }
    out
}

/// `USE`: the civics that make specialists unlimited, in a city of 8 on plain land whose
/// civilization ignores food: the specialists are better jobs than most of its plots. Not the
/// civics that also give a free specialist (Liberty): the kinds they allow raise what the free one
/// is worth, so their value falls whether or not the unlimited jobs count.
fn use_probes(rows: &Rows) -> Vec<Probe> {
    let field = "specialist_valids";
    let civics = rows["civics"].iter().enumerate().filter(|(_, r)| r.has(field) && !r.has("free_specialist"));
    civics.map(|(id, row)| Probe { prop: "USE", table: "civics", id, entity: row.name.clone(), field: field.to_string(), change: "taken away".to_string(), patch: Patch::remove("civics", &row.name, field), expect: Expect::Fall, when: big_no_eater }).collect()
}

/// The probes `which` in as few loads as possible: a load changes one key of an entry, and with
/// `alone` one entry of a table.
fn batches(probes: &[Probe], which: &[usize], alone: bool) -> Vec<Vec<usize>> {
    let mut count: BTreeMap<(&str, usize), usize> = BTreeMap::new();
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &i in which {
        let n = count.entry((probes[i].table, if alone { 0 } else { probes[i].id })).or_insert(0);
        if out.len() == *n {
            out.push(Vec::new());
        }
        out[*n].push(i);
        *n += 1;
    }
    out
}

/// Everything's value in every situation with the data as they are.
type Base = Vec<BTreeMap<&'static str, Vec<Vec<Option<i64>>>>>;

/// Values the entries of `batch` with their changes made, and returns the probes that fail with
/// where they do. `moved` gets each field whose change changed some value.
fn run(files: &Files, sits: &mut [Sit], base: &Base, probes: &[Probe], batch: &[usize], moved: &mut BTreeSet<(&'static str, String)>) -> BTreeMap<usize, Vec<String>> {
    let patches: Vec<Patch> = batch.iter().map(|&i| probes[i].patch.clone()).collect();
    let d = patched(files, &patches);
    let mut failed: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (s, before) in sits.iter_mut().zip(base) {
        let real = std::mem::replace(&mut s.g.d, d);
        for table in TABLES {
            let mine: Vec<usize> = batch.iter().copied().filter(|&i| probes[i].table == table && (probes[i].when)(s)).collect();
            if mine.is_empty() {
                continue;
            }
            let ids: Vec<usize> = mine.iter().map(|&i| probes[i].id).collect();
            for (&i, now) in mine.iter().zip(worths(s, table, &ids)) {
                let probe = &probes[i];
                for (k, (was, now)) in before[table][probe.id].iter().zip(now).enumerate() {
                    let (Some(was), Some(now)) = (*was, now) else { continue };
                    if was != now {
                        moved.insert((probe.table, probe.field.clone()));
                    }
                    if !probe.expect.holds(was, now) {
                        failed.entry(i).or_default().push(format!("{}, {}: {} -> {} ({}: {})", s.name, label(s, table, k), was, now, probe.change, probe.expect.words()));
                    }
                }
            }
        }
        s.g.d = real;
    }
    failed
}

/// The most loads that confirm failures one change at a time.
const CONFIRM_LOADS: usize = 40;

/// The favourite the player's leader has among the entries of `table`, which adds to its value
/// whatever it does.
fn favourite(s: &Sit, table: &str, id: usize) -> bool {
    let d = s.g.d;
    let Some(leader) = s.g.players[US].personality_type.map(|l| &d.leader_heads[l]) else { return false };
    match table {
        "civics" => leader.favorite_civic == Some(CivicType::from_usize(id)),
        "buildings" => {
            let b = BuildingType::from_usize(id);
            let class = d.buildings[b].building_class_type;
            leader.favorite_wonder == Some(b) || class.is_some() && (leader.favorite_early_wonder == class || leader.favorite_late_wonder == class)
        }
        _ => false,
    }
}

/// A building of the player's own civilization: `civs::building_value` gives it a floor from its
/// price, whatever it does.
fn own_building(s: &Sit, id: usize) -> bool {
    let d = s.g.d;
    let b = BuildingType::from_usize(id);
    let (Some(class), Some(civ)) = (d.buildings[b].building_class_type, s.g.player_get_civilization_type(US)) else { return false };
    d.civ_building(civ, class) == Some(b) && d.building_classes[class].default_building_index != Some(b)
}

/// What entry `id` of `table` is worth to the `k`th city or unit by code written for it by name
/// (`code_effects`, `ext`) and, for a promotion, by the spells it opens (judged as spells) and the
/// 1 it is always worth. 0 for the other tables.
fn coded(s: &Sit, table: &str, id: usize, k: usize) -> i64 {
    let g = &s.g;
    match table {
        "buildings" => {
            let (c, b) = (s.cities[k], BuildingType::from_usize(id));
            let v = crate::code_effects::building_value(g, c, b, 0) + crate::ext::building_terms(g, c, b, 0);
            i64::from(crate::ext::building_value(g, c, b, v.max(0)))
        }
        "promotions" => {
            let (u, pr) = (s.units[k], PromotionType::from_usize(id));
            i64::from(crate::ext::promotion_value(g, u, pr, crate::magic::promotion_value(g, u, pr).max(1)))
        }
        _ => 0,
    }
}

/// Trait keys whose reader takes a missing one for 0, which is the strongest effect (0 turns of
/// anarchy) and not none: `P1` sets them to the -1 that means no limit.
const NO_LIMIT: [&str; 2] = ["max_anarchy", "max_cities"];

/// The tables `P1` strips. (A tech is worth what it unlocks, a unit is its statistics, a project
/// is valued by its weight only, a religion by no field of its own.)
const STRIPPED: [&str; 7] = ["buildings", "civics", "events", "improvements", "promotions", "spells", "traits"];

/// `P1`: every effect of every entry taken away at once; nothing is worth more than what is left.
/// Left: upkeep and price, and [`coded`]. The finding's last word is `favourite` for the leader's
/// favourite, `battle_only` for a battle spell, `scripted` for a spell with an effect in code, and
/// `all` for the rest.
fn stripped(files: &Files, rows: &Rows, sits: &mut [Sit], findings: &mut Findings) {
    let mut patches = Vec::new();
    for table in STRIPPED {
        for row in &rows[table] {
            let limit = |k: &str| table == "traits" && NO_LIMIT.contains(&k);
            patches.extend(row.keys.iter().filter(|(k, _)| !limit(k) && kind_of(table, k).is_some_and(|kind| kind != Keep)).map(|(k, _)| Patch::remove(table, &row.name, k)));
            if table == "traits" {
                patches.extend(NO_LIMIT.iter().map(|k| Patch::set(table, &row.name, k, Value::Int(-1))));
            }
        }
    }
    let d = patched(files, &patches);
    for s in sits.iter_mut() {
        let real = std::mem::replace(&mut s.g.d, d);
        for table in STRIPPED {
            let all: Vec<usize> = (0..rows[table].len()).collect();
            for (id, values) in worths(s, table, &all).into_iter().enumerate() {
                if table == "buildings" && (own_building(s, id) || rows[table][id].has("prereq_civ")) {
                    continue;
                }
                let row = &rows[table][id];
                let field = if favourite(s, table, id) {
                    "favourite"
                } else if table == "spells" && row.has("battle_only") {
                    "battle_only"
                } else if table == "spells" && row.has("py_result") {
                    "scripted"
                } else {
                    "all"
                };
                for (k, value) in values.into_iter().enumerate() {
                    let Some(value) = value else { continue };
                    // An improvement on a resource is worth the resource it connects.
                    if table == "improvements" && s.g.map.plots[s.plots[k]].bonus_type.is_some() {
                        continue;
                    }
                    let left = coded(s, table, id, k);
                    if value > left {
                        findings.add("P1", table, &row.name, field, format!("{}, {}: worth {value} without its effects (at most {left})", s.name, label(s, table, k)));
                    }
                }
            }
        }
        s.g.d = real;
    }
}

/// The keys that say on what or for whom an entry's effects work, where its value reads them: two
/// entries that differ in one do not have the same effects.
fn scope(table: &str) -> &'static [&'static str] {
    match table {
        "civics" => &["upkeep"],
        "events" => &["pick_city", "pick_other_player_city", "clear_events", "tech_flavors", "tech_min_turns_left"],
        "spells" => &["ability", "allow_ai", "battle_only", "buff_caster_only", "global", "wonder_only"],
        _ => &[],
    }
}

/// `P3`: the entries of a table with the same effects are worth the same in the same place. Techs
/// differ by what they unlock, improvements by where they may stand, and the training promotions
/// by a preference of their own; a pair that code values apart by name ([`coded`]) is left out.
/// Returns how many pairs had values to compare.
fn same_effects(rows: &Rows, sits: &[Sit], base: &Base, findings: &mut Findings) -> usize {
    let d = ffh_data::global();
    let mut pairs = 0;
    for table in ["buildings", "civics", "events", "promotions", "spells", "traits"] {
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (id, row) in rows[table].iter().enumerate() {
            if row.has("training") || row.has("prereq_civ") {
                continue;
            }
            let mut effects: Vec<&(String, Value)> = row.keys.iter().filter(|(k, v)| is_effect(v) && kind_of(table, k).is_some_and(|kind| kind != Keep)).collect();
            if effects.is_empty() {
                continue;
            }
            effects.sort_by(|a, b| a.0.cmp(&b.0));
            let on: Vec<Option<&Value>> = scope(table).iter().map(|k| row.get(k)).collect();
            // (An Industrious leader values a wonder more than an ordinary building.)
            let wonder = table == "buildings" && d.buildings[BuildingType::from_usize(id)].building_class_type.is_some_and(|k| ffh_core::utils::is_limited_wonder_class(d, k));
            groups.entry(format!("{effects:?} {on:?} {wonder}")).or_default().push(id);
        }
        for group in groups.values() {
            let a = group[0];
            for &b in &group[1..] {
                let mut compared = false;
                for (s, values) in sits.iter().zip(base) {
                    if favourite(s, table, a) != favourite(s, table, b) || table == "buildings" && (own_building(s, a) || own_building(s, b)) {
                        continue;
                    }
                    for (k, pair) in values[table][a].iter().zip(&values[table][b]).enumerate() {
                        if let (Some(x), Some(y)) = pair {
                            compared = true;
                            if x != y && coded(s, table, a, k) == coded(s, table, b, k) {
                                findings.add("P3", table, &rows[table][a].name, &rows[table][b].name, format!("{}, {}: {x} and {y} for the same effects", s.name, label(s, table, k)));
                            }
                        }
                    }
                }
                pairs += usize::from(compared);
            }
        }
    }
    pairs
}

/// The entries of `table` with one of `keys`.
fn having(rows: &Rows, table: &str, keys: &[&str]) -> Vec<usize> {
    rows[table].iter().enumerate().filter(|(_, r)| keys.iter().any(|k| r.has(k))).map(|(i, _)| i).collect()
}

/// The entries `ids` of `table` before and after `change`, which gives the player more of `need`:
/// none may fall. The room for happiness and health is held, since what is needed may use it up.
fn more_of(s: &mut Sit, rows: &Rows, table: &'static str, ids: &[usize], need: &str, change: &dyn Fn(&mut Game, &[CityId]), findings: &mut Findings) {
    let before = worths(s, table, ids);
    let rooms: Vec<(i32, i32)> = s.cities.iter().map(|&c| room(&s.g, c)).collect();
    change(&mut s.g, &s.cities);
    for (&c, r) in s.cities.iter().zip(rooms) {
        set_room(&mut s.g, c, r.0, r.1);
    }
    let after = worths(s, table, ids);
    for ((&id, was), now) in ids.iter().zip(before).zip(after) {
        for (k, pair) in was.into_iter().zip(now).enumerate() {
            if let (Some(was), Some(now)) = pair {
                if now < was {
                    findings.add("P5", table, &rows[table][id].name, need, format!("{}, {}: {was} -> {now} with more of what it needs", s.name, label(s, table, k)));
                }
            }
        }
    }
}

/// `P5`, on two situations of its own (its changes stay). Returns how many entries it valued.
fn needs(rows: &Rows, findings: &mut Findings) -> usize {
    let d = ffh_data::global();
    let mut valued = 0;
    let mut late = situation(&Setup { civ: "ELOHIM", late: true, coast: false, war: false, roles: false });

    let ids = having(rows, "buildings", &["yield_modifiers", "military_production_modifier", "unit_combat_free_experiences", "free_promotion", "extra_free_promotion"]);
    valued += ids.len();
    more_of(&mut late, rows, "buildings", &ids, "hammers", &|g, cities| cities.iter().for_each(|&c| g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 10)), findings);

    let ids = having(rows, "buildings", &["commerce_modifiers"]);
    valued += ids.len();
    more_of(&mut late, rows, "buildings", &ids, "commerce", &|g, cities| cities.iter().for_each(|&c| g.city_change_base_yield_rate(c, YieldType::YIELD_COMMERCE, 20)), findings);

    let keys = ["bonus_happiness_changes", "bonus_health_changes"];
    let ids = having(rows, "buildings", &keys);
    valued += ids.len();
    let mut resources: Vec<BonusType> = Vec::new();
    for &id in &ids {
        for key in keys {
            let members = rows["buildings"][id].get(key).and_then(Value::as_obj).unwrap_or(&[]);
            resources.extend(members.iter().filter_map(|(name, _)| d.ty::<BonusType>(name)));
        }
    }
    resources.sort();
    resources.dedup();
    more_of(&mut late, rows, "buildings", &ids, "resources", &|g, cities| cities.iter().for_each(|&c| resources.iter().for_each(|&b| g.city_change_num_bonuses(c, b, 1))), findings);

    let ids = having(rows, "buildings", &["specialist_counts", "great_people_rate_modifier"]);
    valued += ids.len();
    let grow = |g: &mut Game, cities: &[CityId]| {
        for &c in cities {
            let pop = g.cities[c].population;
            g.city_set_population(c, pop + 2);
        }
    };
    more_of(&mut late, rows, "buildings", &ids, "citizens", &grow, findings);

    // Religions: in a city, then the state's.
    let mut early = situation(&Setup { civ: "ELOHIM", late: false, coast: false, war: false, roles: false });
    for r in d.religions.keys() {
        valued += 1;
        more_of(&mut early, rows, "religions", &[r.idx()], "a_city_with_it", &|g, cities| g.city_set_has_religion(cities[0], r, true, false, false), findings);
    }
    let kilmorph = d.t::<ReligionType>("RELIGION_RUNES_OF_KILMORPH");
    let ids = having(rows, "civics", &["state_religion_happiness", "state_religion_unit_production_modifier", "state_religion_free_experience", "state_religion_great_people_rate_modifier"]);
    valued += ids.len();
    more_of(&mut early, rows, "civics", &ids, "a_state_religion", &|g, _| g.player_set_last_state_religion(US, Some(kilmorph)), findings);
    valued
}

// ----------------------------------------------------------------------------
// The allowlist and the test
// ----------------------------------------------------------------------------

/// A known finding: `property table entity field | reason`; a word may end in `*` for anything.
struct Allowed {
    line: &'static str,
    words: Vec<&'static str>,
}

impl Allowed {
    fn covers(&self, finding: &str) -> bool {
        let mut parts = finding.split(' ');
        let all = self.words.iter().all(|w| {
            parts.next().is_some_and(|p| match w.strip_suffix('*') {
                Some(start) => p.starts_with(start),
                None => p == *w,
            })
        });
        all && parts.next().is_none()
    }
}

fn allowlist() -> Vec<Allowed> {
    let mut out = Vec::new();
    for line in include_str!("sanity_allow.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (what, reason) = line.split_once('|').unwrap_or((line, ""));
        assert!(!reason.trim().is_empty(), "sanity_allow.txt: no reason in: {line}");
        let words: Vec<&str> = what.split_whitespace().collect();
        assert_eq!(words.len(), 4, "sanity_allow.txt: not `property table entity field | reason`: {line}");
        out.push(Allowed { line, words });
    }
    out
}

/// The most findings of one cause that are listed one by one.
const ONE_BY_ONE: usize = 4;

/// `new` by cause: the same property, table and field (for `P3`, whose field is the other entry,
/// the same first entry), each with the allowlist words that cover it.
fn by_cause<'a>(new: &[&'a String]) -> BTreeMap<String, Vec<&'a str>> {
    let mut out: BTreeMap<String, Vec<&'a str>> = BTreeMap::new();
    for &f in new {
        let w: Vec<&str> = f.split(' ').collect();
        let cause = if w[0] == "P3" { format!("P3 {} {} *", w[1], w[2]) } else { format!("{} {} * {}", w[0], w[1], w[3]) };
        out.entry(cause).or_default().push(f.as_str());
    }
    out
}

/// The value functions behave: the findings are exactly those of `sanity_allow.txt`.
#[test]
fn value_functions_are_sane() {
    let real = ffh_data::global();
    let files = Files { dir: default_data_dir(), read: RefCell::new(BTreeMap::new()) };
    let rows = read_rows(&files, real);
    let mut sits: Vec<Sit> = SETUPS.iter().map(situation).collect();
    for s in &sits {
        assert_eq!(ignores_food(s), s.name.starts_with("INFERNAL"), "{}: who ignores food", s.name);
    }
    assert!(sits.iter().any(|s| no_sea(s) && s.late) && sits.iter().any(|s| s.sea), "cities with and without the sea");
    assert!(sits.iter().any(no_state_religion) && sits.iter().any(|s| !no_state_religion(s)), "with and without a state religion");

    // The data as they are, first: the tables the AI builds once per process (`values`, the
    // civilizations' own units, ...) come from the real data, for the other tests as well.
    let _ = crate::values::values(real);
    let base: Base = sits.iter().map(|s| TABLES.iter().map(|&t| (t, worths(s, t, &(0..rows[t].len()).collect::<Vec<_>>()))).collect()).collect();

    let mut findings = Findings::default();
    let mut skipped = BTreeSet::new();
    let mut probes = step_probes(&rows, &mut findings, &mut skipped);
    probes.extend(useless_probes(&rows));
    probes.extend(use_probes(&rows));

    // Many entries change in one load; what fails is loaded again with little else changed, since
    // the value of one entry may read another's data.
    let mut moved = BTreeSet::new();
    let every: Vec<usize> = (0..probes.len()).collect();
    let mut suspects: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut loads = 1;
    for batch in batches(&probes, &every, false) {
        loads += 1;
        suspects.extend(run(&files, &mut sits, &base, &probes, &batch, &mut moved));
    }
    let list: Vec<usize> = suspects.keys().copied().collect();
    let mut unconfirmed = 0;
    for (n, batch) in batches(&probes, &list, true).into_iter().enumerate() {
        let failed = if n < CONFIRM_LOADS {
            loads += 1;
            run(&files, &mut sits, &base, &probes, &batch, &mut BTreeSet::new())
        } else {
            unconfirmed += batch.len();
            batch.iter().map(|i| (*i, suspects[i].iter().map(|x| format!("{x} [not confirmed alone]")).collect())).collect()
        };
        for (i, details) in failed {
            let p = &probes[i];
            for detail in details {
                findings.add(p.prop, p.table, &p.entity, &p.field, detail);
            }
        }
    }

    stripped(&files, &rows, &mut sits, &mut findings);
    let pairs = same_effects(&rows, &sits, &base, &mut findings);
    let needed = needs(&rows, &mut findings);

    // The report.
    let allowed = allowlist();
    let print = std::env::var("FFH_SANITY_PRINT").is_ok_and(|v| !v.is_empty());
    let new: Vec<&String> = findings.0.keys().filter(|f| !allowed.iter().any(|a| a.covers(f))).collect();
    let stale: Vec<&str> = allowed.iter().filter(|a| !findings.0.keys().any(|f| a.covers(f))).map(|a| a.line).collect();
    let show = |f: &str| {
        let details = &findings.0[f];
        println!("{f}  ({} values)", details.len());
        for d in details.iter().take(if print { 6 } else { 2 }) {
            println!("    {d}");
        }
    };
    if print {
        println!("== every finding ({})", findings.0.len());
        findings.0.keys().for_each(|f| show(f));
        println!("== checked");
        println!("{} situations: {}", sits.len(), sits.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join("; "));
        println!("skipped by P1 and P3: buildings of one civilization (`prereq_civ`, or its own form of a class); by P1: improvements on a resource; by USE: civics with a free specialist");
        println!("{} changed keys (P2, P4, USE) in {loads} loads, {} suspects, {unconfirmed} not confirmed alone; {pairs} pairs with the same effects (P3); {needed} entries given more of what they need (P5)", probes.len(), suspects.len());
        for (table, list) in &rows {
            let valued = (0..list.len()).filter(|&id| base.iter().any(|b| b[table][id].iter().any(Option::is_some))).count();
            println!("{table}: {} entries, {valued} valued in some situation", list.len());
        }
        println!("== effects with no direction, stripped by P1 but not stepped");
        println!("{}", skipped.iter().map(String::as_str).collect::<Vec<_>>().join(" "));
        println!("== effects whose change moved no value in any situation (the AI does not see them, or not here)");
        let stepped: BTreeSet<(&'static str, String)> = probes.iter().filter(|p| p.prop == "P2").map(|p| (p.table, p.field.clone())).collect();
        for table in TABLES {
            let blind: Vec<&str> = stepped.iter().filter(|x| x.0 == table && !moved.contains(*x)).map(|x| x.1.as_str()).collect();
            if !blind.is_empty() {
                println!("{table}: {}", blind.join(" "));
            }
        }
    }
    if !new.is_empty() {
        let causes = by_cause(&new);
        println!("== findings not in sanity_allow.txt ({} of {} causes); to keep one, add its line with a reason", new.len(), causes.len());
        for (cause, list) in &causes {
            println!("-- {cause}: {}", list.len());
            list.iter().take(if print { list.len() } else { ONE_BY_ONE }).for_each(|f| show(f));
        }
        println!("== the same, as allowlist lines (one for a cause with more than {ONE_BY_ONE} findings; it covers later entries too)");
        for (cause, list) in &causes {
            if list.len() > ONE_BY_ONE {
                println!("{cause} | UNTRIAGED: {} entries", list.len());
            } else {
                list.iter().for_each(|f| println!("{f} | UNTRIAGED:"));
            }
        }
    }
    if !stale.is_empty() {
        println!("== lines of sanity_allow.txt that match nothing now; remove them");
        stale.iter().for_each(|l| println!("{l}"));
    }
    assert!(new.is_empty() && stale.is_empty(), "{} findings not in sanity_allow.txt, {} lines in it that match nothing (see above)", new.len(), stale.len());
}
