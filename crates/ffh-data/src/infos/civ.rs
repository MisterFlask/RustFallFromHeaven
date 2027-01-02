//! Info classes: TraitInfo, CivilizationInfo, LeaderHeadInfo.
//! Port of `CvTraitInfo::read`, `CvCivilizationInfo::read` (+ `readPass2`) and
//! `CvLeaderHeadInfo::read` in CvInfos.cpp.
//!
//! Not ported (graphics/audio/UI only): civilization `DefaultPlayerColor`, `ArtDefineTag`,
//! `ArtStyleType`, `UnitArtStyleType` and selection/action sounds; leader `ArtDefineTag`
//! and the four diplomacy music lists.

use crate::enums::*;
use crate::idx::IdxVec;
use crate::infos::{BuildingClassInfo, InfoBase};
use crate::registry::{InfoId, Rd};

/// C++ `CvTraitInfo` (traits.jsonc)
#[derive(Debug, Clone, Default)]
pub struct TraitInfo {
    pub base: InfoBase,
    /// C++ `getShortDescription()` (text key).
    pub short_description: String,
    pub health: i32,
    pub happiness: i32,
    pub max_anarchy: i32,
    pub maintenance_modifier: i32,
    pub level_experience_modifier: i32,
    pub great_people_rate_modifier: i32,
    pub great_general_rate_modifier: i32,
    pub domestic_great_general_rate_modifier: i32,
    pub max_global_building_production_modifier: i32,
    pub max_team_building_production_modifier: i32,
    pub max_player_building_production_modifier: i32,
    // ---- FfH ----
    pub adaptive: bool,
    pub agnostic: bool,
    pub assimilation: bool,
    pub barbarian_ally: bool,
    pub ignore_food: bool,
    pub insane: bool,
    /// This game's (Corrupted): every unit made for its player has the Mutated promotion, and so
    /// draws its mutations.
    pub mutates_units: bool,
    /// This game's (Prophesied Heroes): the happiness of each city for each seal its player restored as a
    /// follower of the Order.
    pub seal_happiness: i32,
    /// This game's (Corrupted): happiness in each of its player's cities while this is its state religion
    /// (`Game::player_faith_happiness`).
    pub faith_happiness: IdxVec<ReligionType, i32>,
    pub selectable: bool,
    pub sprawling: bool,
    /// C++ `getFreeXPFromCombat()`.
    pub free_xp_from_combat: i32,
    /// -1 = no limit. 0 if the tag is absent: the constructor's -1 is overwritten by
    /// `GetChildXmlValByName`'s default (every FFH2 trait sets the tag).
    pub max_cities: i32,
    pub raid_gold_modifier: i32,
    pub starting_gold: i32,
    pub summon_duration: i32,
    pub upgrade_cost_modifier: i32,
    // ---- arrays ----
    pub extra_yield_threshold: [i32; YieldType::NUM],
    pub trade_yield_modifier: [i32; YieldType::NUM],
    pub commerce_change: [i32; CommerceType::NUM],
    pub commerce_modifier: [i32; CommerceType::NUM],
    /// C++ `isFreePromotion(i)`.
    pub free_promotion: IdxVec<PromotionType, bool>,
    /// C++ `isFreePromotionUnitCombat(i)`: unit combats that receive [`Self::free_promotion`].
    pub free_promotion_unit_combat: IdxVec<UnitCombatType, bool>,
    /// This game's: its leader's casters summon this many times the units of each summon (the
    /// Summoner trait's 2; `Game::unit_summon_count`). 0 or 1: no change.
    pub summon_multiplier: i32,
    /// This game's (docs/CARDS.md, the Condottieri Free State): its player buys the production of
    /// units at this many gold per hammer left, whatever its civics (`unit_rush_gold`, also a
    /// civic's: Gold Standard; 0: no).
    pub unit_rush_gold: i32,
    /// This game's: its player gains this much gold for each enemy unit that is no animal its units
    /// kill (the Raiders trait's 3; `Game::player_gold_from_kill`).
    pub gold_from_kill: i32,
    /// This game's: this many more squads of its team may stand on the enemy's land in a raid war
    /// (the Raiders trait's 2, over `RAID_WAR_SQUADS`; `Game::team_raid_war_squads`).
    pub raid_war_squads: i32,
    /// This game's: added to the culture level its player's cities choose their city perk at (the
    /// Organized trait's -1; `Game::player_perk_culture_level`).
    pub city_perk_level_change: i32,
    /// This game's: commerce its player's tiles with mana give on top of their own (the Arcane
    /// trait's 4; `Game::player_mana_tile_commerce`).
    pub mana_tile_commerce: i32,
    /// This game's: a unit its player starts the game with, on the starting plot (the Arcane trait's
    /// Adept; `Game::player_init_trait_units`).
    pub starting_unit_class: Option<UnitClassType>,
    /// This game's: free specialists of random kinds in the first city its player founds, for good
    /// (the Philosophical trait's 1; `Game::city_give_first_specialists`).
    pub first_city_specialists: i32,
    /// This game's: its player gains a golden age for conquering the capital of one of these
    /// civilizations, once a game for each (the Exile trait; `Game::player_capital_golden_age`).
    pub capital_golden_age_civilizations: IdxVec<CivilizationType, bool>,
    // ---- The perk traits (docs/ROLLED_PERKS.md): kept in the data, applied by nothing since
    // Houses were removed (2026-11-28); read only for a perk ----
    /// 1 to 3 for a perk trait (`TRAIT_PERK_<FAMILY>_<tier>`), 0 for an ordinary trait. A perk
    /// is never a leader's own trait and never selectable.
    pub house_perk_tier: i32,
    /// The perk's family (`"HORSEMASTERS"`); empty for an ordinary trait.
    pub house_perk_family: String,
    /// The perk needs a coastal city.
    pub house_requires_coastal: bool,
    /// Percent, by yield, in a city.
    pub house_yield_modifier: [i32; YieldType::NUM],
    /// Percent, by commerce, in a city.
    pub house_commerce_modifier: [i32; CommerceType::NUM],
    /// Percent of a city's great people rate.
    pub house_great_people_rate_modifier: i32,
    /// Percent of a city's distance maintenance (-100 removes it).
    pub house_distance_maintenance_modifier: i32,
    /// Percent of a city's city-count maintenance (-100 removes it).
    pub house_num_cities_maintenance_modifier: i32,
    /// Experience for every unit trained in a city that takes experience.
    pub house_free_experience: i32,
    /// Experience for a unit of that combat trained in a city.
    pub house_unit_combat_free_experience: IdxVec<UnitCombatType, i32>,
    /// The promotions, in order, a unit of that combat trained in a city is given (as a
    /// building's free promotions are).
    pub house_unit_combat_free_promotions: IdxVec<UnitCombatType, Vec<PromotionType>>,
    /// Percent of the production of a unit of that combat in a city.
    pub house_unit_combat_production_modifier: IdxVec<UnitCombatType, i32>,
    /// Percent of the production of world and national wonders in a city.
    pub house_wonder_production_modifier: i32,
    /// Percent of the production of rituals (projects) in a city.
    pub house_ritual_production_modifier: i32,
}

impl TraitInfo {
    /// A perk trait (docs/ROLLED_PERKS.md), not an ordinary trait.
    pub fn is_perk(&self) -> bool {
        self.house_perk_tier > 0
    }
}

/// C++ `CvTraitInfo::read`.
pub fn read_trait(rd: &Rd) -> TraitInfo {
    TraitInfo {
        base: InfoBase::read(rd),
        short_description: rd.string("short_description"),
        health: rd.int("health"),
        happiness: rd.int("happiness"),
        max_anarchy: rd.int("max_anarchy"),
        maintenance_modifier: rd.int("maintenance_modifier"),
        level_experience_modifier: rd.int("level_experience_modifier"),
        great_people_rate_modifier: rd.int("great_people_rate_modifier"),
        great_general_rate_modifier: rd.int("great_general_rate_modifier"),
        domestic_great_general_rate_modifier: rd.int("domestic_great_general_rate_modifier"),
        max_global_building_production_modifier: rd.int("max_global_building_production_modifier"),
        max_team_building_production_modifier: rd.int("max_team_building_production_modifier"),
        max_player_building_production_modifier: rd.int("max_player_building_production_modifier"),
        adaptive: rd.bool("adaptive"),
        agnostic: rd.bool("agnostic"),
        assimilation: rd.bool("assimilation"),
        barbarian_ally: rd.bool("barbarian_ally"),
        ignore_food: rd.bool("ignore_food"),
        insane: rd.bool("insane"),
        mutates_units: rd.bool("mutates_units"),
        seal_happiness: rd.int("seal_happiness"),
        faith_happiness: rd.pairs_int("faith_happiness", 0),
        selectable: rd.bool("selectable"),
        sprawling: rd.bool("sprawling"),
        free_xp_from_combat: rd.int("free_xp_from_combat"),
        max_cities: rd.int("max_cities"),
        raid_gold_modifier: rd.int("raid_gold_modifier"),
        starting_gold: rd.int("starting_gold"),
        summon_duration: rd.int("summon_duration"),
        upgrade_cost_modifier: rd.int("upgrade_cost_modifier"),
        extra_yield_threshold: rd.yields("extra_yield_thresholds"),
        trade_yield_modifier: rd.yields("trade_yield_modifiers"),
        commerce_change: rd.commerces("commerce_changes"),
        commerce_modifier: rd.commerces("commerce_modifiers"),
        free_promotion: rd.pairs_bool("free_promotions"),
        free_promotion_unit_combat: rd.pairs_bool("free_promotion_unit_combats"),
        summon_multiplier: rd.int("summon_multiplier"),
        unit_rush_gold: rd.int("unit_rush_gold"),
        gold_from_kill: rd.int("gold_from_kill"),
        raid_war_squads: rd.int("raid_war_squads"),
        city_perk_level_change: rd.int("city_perk_level_change"),
        mana_tile_commerce: rd.int("mana_tile_commerce"),
        starting_unit_class: rd.rf("starting_unit_class"),
        first_city_specialists: rd.int("first_city_specialists"),
        capital_golden_age_civilizations: rd.pairs_bool("capital_golden_age_civilizations"),
        house_perk_tier: rd.int("house_perk_tier"),
        house_perk_family: rd.string("house_perk_family"),
        house_requires_coastal: rd.bool("house_requires_coastal"),
        house_yield_modifier: rd.yields("house_yield_modifier"),
        house_commerce_modifier: rd.commerces("house_commerce_modifier"),
        house_great_people_rate_modifier: rd.int("house_great_people_rate_modifier"),
        house_distance_maintenance_modifier: rd.int("house_distance_maintenance_modifier"),
        house_num_cities_maintenance_modifier: rd.int("house_num_cities_maintenance_modifier"),
        house_free_experience: rd.int("house_free_experience"),
        house_unit_combat_free_experience: rd.pairs_int("house_unit_combat_free_experience", 0),
        house_unit_combat_free_promotions: rd.pairs_ref_list("house_unit_combat_free_promotions"),
        house_unit_combat_production_modifier: rd.pairs_int("house_unit_combat_production_modifier", 0),
        house_wonder_production_modifier: rd.int("house_wonder_production_modifier"),
        house_ritual_production_modifier: rd.int("house_ritual_production_modifier"),
    }
}

/// C++ `CvCivilizationInfo` (civilizations.jsonc)
///
/// Civ-specific buildings/units: C++ fills `m_piCivilizationBuildings`/`m_piCivilizationUnits`
/// with every class's default (`InitBuildingDefaults`/`InitUnitDefaults`, i.e.
/// `getDefaultBuildingIndex()`/`getDefaultUnitIndex()`) and then applies the `<Buildings>`/
/// `<Units>` entries. Readers here cannot see other tables, so only the overrides are
/// stored ([`Self::civilization_building_overrides`], [`Self::civilization_unit_overrides`])
/// and the default is resolved at query time by [`Self::civilization_buildings`] /
/// [`Self::civilization_units`], which return exactly what the C++ getters return.
#[derive(Debug, Clone, Default)]
pub struct CivilizationInfo {
    pub base: InfoBase,
    /// C++ `getShortDescriptionKey()` (text key).
    pub short_description_key: String,
    /// C++ `getAdjectiveKey()` (text key).
    pub adjective_key: String,
    /// This game's: its people, plural, without an article (`Hippians`; text key).
    pub people_key: String,
    /// This game's: its name takes "the" in a sentence (`the Kuriotate`).
    pub article: bool,
    /// C++ `isPlayable()` as read. FfH: the getter also returns false for a
    /// `bGraphicalOnly` civ once the game is fully initialized.
    pub playable: bool,
    /// C++ `isAIPlayable()` as read (same FfH graphical-only rule as [`Self::playable`]).
    pub ai_playable: bool,
    /// C++ `getCityNames(i)` (`getNumCityNames()` is the length).
    pub city_names: Vec<String>,
    /// Single given names for new humanoid units, in alphabetical order.
    pub male_names: Vec<String>,
    pub female_names: Vec<String>,
    /// `<Buildings>` as read, per building class: `None` = the class default applies,
    /// `Some(b)` = this civ's override (`Some(None)` = `NONE`, the civ cannot build the
    /// class). If `<Buildings>` is absent C++ leaves the array NULL and the getter returns
    /// -1 for every class, stored as `Some(None)` everywhere. Use
    /// [`Self::civilization_buildings`].
    pub civilization_building_overrides: IdxVec<BuildingClassType, Option<Option<BuildingType>>>,
    /// `<Units>` as read, per unit class; same encoding as
    /// [`Self::civilization_building_overrides`]. Use [`Self::civilization_units`].
    pub civilization_unit_overrides: IdxVec<UnitClassType, Option<Option<UnitType>>>,
    /// C++ `getCivilizationFreeUnitsClass(i)`: starting units per class (`<FreeUnitClasses>`).
    pub civilization_free_units_class: IdxVec<UnitClassType, i32>,
    /// The squads every player of this civilization starts with (`start_squads`; not in FFH2,
    /// docs/START.md): each a list of unit classes (up to `ENGAGEMENT_SQUAD_PLACES` places), created
    /// with the attack AI (the field squad; one a civilization: the capital's guards are its home
    /// defence). A class resolves to the civilization's own unit (`civ_unit`); one it lacks is
    /// skipped.
    pub start_squads: Vec<Vec<UnitClassType>>,
    /// C++ `isCivilizationFreeBuildingClass(i)` (`<FreeBuildingClasses>`).
    pub civilization_free_building_class: IdxVec<BuildingClassType, bool>,
    /// C++ `isCivilizationFreeTechs(i)` (`<FreeTechs>`).
    pub civilization_free_techs: IdxVec<TechType, bool>,
    /// C++ `isCivilizationDisableTechs(i)` (`<DisableTechs>`).
    pub civilization_disable_techs: IdxVec<TechType, bool>,
    /// C++ `getCivilizationInitialCivics(i)`, per civic option (positional `<InitialCivics>`).
    /// C++ quirk: when the tag is present, slots it does not list hold 0 (the first civic),
    /// not `NO_CIVIC`; when it is absent, every slot is -1 (`None`).
    pub civilization_initial_civics: IdxVec<CivicOptionType, Option<CivicType>>,
    /// C++ `isLeaders(i)`.
    pub leaders: IdxVec<LeaderHeadType, bool>,
    // ---- FfH ----
    pub civ_trait: Option<TraitType>,
    /// C++ `getDefaultRace()`: race promotion given to the civ's units.
    pub default_race: Option<PromotionType>,
    pub hero: Option<UnitType>,
    /// This game's (docs/CARDS.md): the promotion every land unit of the civilization gets when it
    /// is created (`unit_promotion`; the new civilizations' own rules).
    pub unit_promotion: Option<PromotionType>,
    /// This game's (docs/ENGAGEMENTS.md, "Squads"): places its squads hold more (the Doviello -1).
    pub squad_places_change: i32,
    /// This game's: the promotion each of its fighters gets when it is created (the Doviello's
    /// Pack-Hardened). A fighter is a land unit with an attack or a defence, a world unit only when
    /// it is the civilization's own ([`crate::GameData::civ_fighter`]).
    pub fighter_promotion: Option<PromotionType>,
    /// This game's: percent more production its fighters cost.
    pub fighter_cost_percent: i32,
    /// This game's: research it gains, in percent of the gold it takes from raids and captured
    /// cities (the Doviello; docs/RAIDS.md, section 5).
    pub plunder_research_percent: i32,
    /// This game's (`ffh_core::sidar`): its units become Hidden as a turn starts in its borders (the
    /// Sidar).
    pub fades: bool,
    /// This game's (`ffh_core::sidar`): the level from which its killed living units come back as
    /// Shades (the Sidar; 0: none do).
    pub shade_level: i32,
    /// This game's (docs/PORTING.md, "The Amurites' casters study"): research a turn in a city of its own
    /// for each Channeling rank of the Adept units standing there (`Game::city_caster_research`).
    pub caster_research: i32,
    /// This game's (docs/CARDS.md, Wake the Hill Clans): the yields its plots on hills give more
    /// (`hills_yield_change`).
    pub hills_yield_change: [i32; YieldType::NUM],
    /// C++ `isMaintainFeatures(i)`.
    pub maintain_features: IdxVec<FeatureType, bool>,
    /// This game's (docs/NAVAL.md, 3.2): water plots a turn its units in boats enter beyond
    /// `EMBARKED_MOVES` (`embarked_moves_change`; the Lanun +1).
    pub embarked_moves_change: i32,
    /// This game's (docs/MAPGEN.md): the biome the civilization is at home in on the Marches map
    /// (`home_biome`: `GRASSLAND`, `PLAINS`, `WOODLAND`, `JUNGLE`, `DESERT`, `TUNDRA`, `SNOW`,
    /// `HIGHLAND` or `MARSH`; "" = no preference).
    pub home_biome: String,
    /// This game's (docs/MAPGEN.md): the civilization wants its homeland on the sea (`home_coast`).
    pub home_coast: bool,
    // ---- Better AI ----
    /// C++ `getBestDefender1()`; `UNITCLASS_ARCHER` when the tag is absent.
    pub best_defender1: Option<UnitClassType>,
    /// C++ `getBestDefender2()`; `UNITCLASS_LONGBOWMAN` when the tag is absent.
    pub best_defender2: Option<UnitClassType>,
    /// C++ `getBestDefender3()`; `UNITCLASS_ARQUEBUS` when the tag is absent.
    pub best_defender3: Option<UnitClassType>,
    /// C++ `getBestPatrol1()`; `UNITCLASS_HUNTER` when the tag is absent.
    pub best_patrol1: Option<UnitClassType>,
    /// C++ `getBestPatrol2()`; `UNITCLASS_RANGER` when the tag is absent.
    pub best_patrol2: Option<UnitClassType>,
    /// C++ `getBestPatrol3()`; no default.
    pub best_patrol3: Option<UnitClassType>,
    /// C++ `getDerivativeCiv()` (read in `readPass2`).
    pub derivative_civ: Option<CivilizationType>,
}

impl CivilizationInfo {
    /// C++ `getCivilizationBuildings(eClass)`: this civ's building for a class (`None` =
    /// cannot build it). `classes` is the building class table (`data.building_classes`).
    pub fn civilization_buildings(
        &self,
        class: BuildingClassType,
        classes: &IdxVec<BuildingClassType, BuildingClassInfo>,
    ) -> Option<BuildingType> {
        match self.civilization_building_overrides[class] {
            Some(b) => b,
            None => classes[class].default_building_index,
        }
    }

    /// C++ `getCivilizationUnits(eClass)`: this civ's unit for a class (`None` = cannot
    /// train it). `default_unit` must be the class's `UnitClassInfo` default unit
    /// (C++ `getDefaultUnitIndex()`).
    pub fn civilization_units(&self, class: UnitClassType, default_unit: Option<UnitType>) -> Option<UnitType> {
        self.civilization_unit_overrides[class].unwrap_or(default_unit)
    }
}

/// C++ `CvCivilizationInfo::read` + `readPass2`.
pub fn read_civilization(rd: &Rd) -> CivilizationInfo {
    CivilizationInfo {
        base: InfoBase::read(rd),
        short_description_key: rd.string("short_description"),
        adjective_key: rd.string("adjective"),
        people_key: rd.string("people"),
        article: rd.bool("article"),
        playable: rd.bool("playable"),
        ai_playable: rd.bool("ai_playable"),
        city_names: rd.string_list("cities"),
        male_names: rd.string_list("male_names"),
        female_names: rd.string_list("female_names"),
        civilization_building_overrides: class_overrides(rd, "buildings"),
        civilization_unit_overrides: class_overrides(rd, "units"),
        civilization_free_units_class: rd.pairs_int("free_unit_classes", 0),
        start_squads: start_squads(rd),
        civilization_free_building_class: rd.pairs_bool("free_building_classes"),
        civilization_free_techs: rd.pairs_bool("free_techs"),
        civilization_disable_techs: rd.pairs_bool("disable_techs"),
        civilization_initial_civics: initial_civics(rd),
        leaders: rd.pairs_bool("leaders"),
        civ_trait: rd.rf("civ_trait"),
        default_race: rd.rf("default_race"),
        hero: rd.rf("hero"),
        unit_promotion: rd.rf("unit_promotion"),
        squad_places_change: rd.int("squad_places_change"),
        fighter_promotion: rd.rf("fighter_promotion"),
        fighter_cost_percent: rd.int("fighter_cost_percent"),
        plunder_research_percent: rd.int("plunder_research_percent"),
        fades: rd.bool("fades"),
        shade_level: rd.int("shade_level"),
        caster_research: rd.int("caster_research"),
        hills_yield_change: rd.yields("hills_yield_change"),
        maintain_features: rd.pairs_bool("maintain_features"),
        embarked_moves_change: rd.int("embarked_moves_change"),
        home_biome: rd.string("home_biome"),
        home_coast: rd.bool("home_coast"),
        best_defender1: rf_or(rd, "e_best_defender1", "UNITCLASS_ARCHER"),
        best_defender2: rf_or(rd, "e_best_defender2", "UNITCLASS_LONGBOWMAN"),
        best_defender3: rf_or(rd, "e_best_defender3", "UNITCLASS_ARQUEBUS"),
        best_patrol1: rf_or(rd, "e_best_patrol1", "UNITCLASS_HUNTER"),
        best_patrol2: rf_or(rd, "e_best_patrol2", "UNITCLASS_RANGER"),
        best_patrol3: rd.rf("e_best_patrol3"),
        // readPass2
        derivative_civ: rd.rf("derivative_civ"),
    }
}

/// `GetChildXmlValByName(szTextVal, tag, def); GC.getInfoTypeForString(szTextVal)`:
/// a type reference whose name defaults to `def` when the tag is absent.
fn rf_or<T: InfoId>(rd: &Rd, tag: &str, def: &str) -> Option<T> {
    rd.resolve(&rd.string_or(tag, def))
}

/// The `<Buildings>`/`<Units>` loops of `CvCivilizationInfo::read`: each entry's first
/// child names a class and its second child the civ's type for it (`NONE` = none). See
/// [`CivilizationInfo::civilization_building_overrides`] for the encoding.
fn class_overrides<K: InfoId, V: InfoId>(rd: &Rd, tag: &str) -> IdxVec<K, Option<Option<V>>> {
    let n = rd.reg().count::<K>();
    let Some(list) = rd.child(tag) else {
        // No list: the C++ array stays NULL and the getter returns -1 for every class.
        return IdxVec::from_elem(Some(None), n);
    };
    // InitBuildingDefaults / InitUnitDefaults: every class starts at its default.
    let mut out = IdxVec::from_elem(None, n);
    for entry in list.children() {
        let mut it = entry.children();
        let Some(class) = it.next() else { continue };
        if let Some(k) = list.resolve::<K>(class.text()) {
            // GetNextXmlVal: a missing value element reads as "" -> -1.
            out[k] = Some(it.next().and_then(|v| list.resolve::<V>(v.text())));
        }
    }
    out
}

/// `start_squads`: a list of squads, each a list of unit class names (an unknown name warns).
fn start_squads(rd: &Rd) -> Vec<Vec<UnitClassType>> {
    let Some(list) = rd.child("start_squads") else {
        return Vec::new();
    };
    list.children().map(|squad| squad.children().filter_map(|c| squad.resolve::<UnitClassType>(c.text())).collect()).collect()
}

/// The `<InitialCivics>` read of `CvCivilizationInfo::read`: positional, one civic per
/// civic option.
fn initial_civics(rd: &Rd) -> IdxVec<CivicOptionType, Option<CivicType>> {
    let n = rd.reg().count::<CivicOptionType>();
    let Some(list) = rd.child("initial_civics") else {
        return IdxVec::from_elem(None, n);
    };
    // C++ quirk: InitList(.., GC.getNumCivicOptionInfos()) fills 0 (the first civic).
    let mut out = IdxVec::from_elem(Some(CivicType(0)), n);
    for (i, c) in list.children().enumerate() {
        if i >= n {
            rd.cx.warn(format!("<InitialCivics> has more than {n} entries"));
            break;
        }
        out.raw[i] = list.resolve::<CivicType>(c.text());
    }
    out
}

/// C++ `CvLeaderHeadInfo` (leader_heads.jsonc): leader personality,
/// mostly AI weights. Defaults noted below are the C++ values used when the tag is absent.
#[derive(Debug, Clone, Default)]
pub struct LeaderHeadInfo {
    pub base: InfoBase,
    pub wonder_construct_rand: i32,
    pub base_attitude: i32,
    pub base_peace_weight: i32,
    pub peace_weight_rand: i32,
    pub warmonger_respect: i32,
    pub espionage_weight: i32,
    pub refuse_to_talk_war_threshold: i32,
    pub no_tech_trade_threshold: i32,
    pub tech_trade_known_percent: i32,
    pub max_gold_trade_percent: i32,
    pub max_gold_per_turn_trade_percent: i32,
    /// Default 50.
    pub max_war_rand: i32,
    pub max_war_nearby_power_ratio: i32,
    pub max_war_distant_power_ratio: i32,
    pub max_war_min_adjacent_land_percent: i32,
    pub limited_war_rand: i32,
    pub limited_war_power_ratio: i32,
    pub dogpile_war_rand: i32,
    pub make_peace_rand: i32,
    pub declare_war_trade_rand: i32,
    pub demand_rebuked_sneak_prob: i32,
    pub demand_rebuked_war_prob: i32,
    pub raze_city_prob: i32,
    /// Default 25.
    pub build_unit_prob: i32,
    pub base_attack_odds_change: i32,
    pub attack_odds_change_rand: i32,
    pub worse_rank_difference_attitude_change: i32,
    pub better_rank_difference_attitude_change: i32,
    pub close_borders_attitude_change: i32,
    pub lost_war_attitude_change: i32,
    /// Default 10.
    pub at_war_attitude_divisor: i32,
    pub at_war_attitude_change_limit: i32,
    /// Default 10.
    pub at_peace_attitude_divisor: i32,
    /// Default 5.
    pub at_peace_attitude_change_limit: i32,
    pub same_religion_attitude_change: i32,
    /// Default 30.
    pub same_religion_attitude_divisor: i32,
    /// Default 5.
    pub same_religion_attitude_change_limit: i32,
    pub different_religion_attitude_change: i32,
    /// Default -30.
    pub different_religion_attitude_divisor: i32,
    /// Default -5.
    pub different_religion_attitude_change_limit: i32,
    /// Default 30.
    pub bonus_trade_attitude_divisor: i32,
    /// Default 1.
    pub bonus_trade_attitude_change_limit: i32,
    /// Default 30.
    pub open_borders_attitude_divisor: i32,
    /// Default 1.
    pub open_borders_attitude_change_limit: i32,
    /// Default 50.
    pub defensive_pact_attitude_divisor: i32,
    /// Default 2.
    pub defensive_pact_attitude_change_limit: i32,
    /// Default 2.
    pub share_war_attitude_change: i32,
    /// Default 10.
    pub share_war_attitude_divisor: i32,
    /// Default 2.
    pub share_war_attitude_change_limit: i32,
    pub demand_tribute_attitude_threshold: Option<AttitudeType>,
    pub no_give_help_attitude_threshold: Option<AttitudeType>,
    pub tech_refuse_attitude_threshold: Option<AttitudeType>,
    pub strategic_bonus_refuse_attitude_threshold: Option<AttitudeType>,
    pub happiness_bonus_refuse_attitude_threshold: Option<AttitudeType>,
    pub health_bonus_refuse_attitude_threshold: Option<AttitudeType>,
    pub map_refuse_attitude_threshold: Option<AttitudeType>,
    pub declare_war_refuse_attitude_threshold: Option<AttitudeType>,
    pub declare_war_them_refuse_attitude_threshold: Option<AttitudeType>,
    pub stop_trading_refuse_attitude_threshold: Option<AttitudeType>,
    pub stop_trading_them_refuse_attitude_threshold: Option<AttitudeType>,
    pub adopt_civic_refuse_attitude_threshold: Option<AttitudeType>,
    pub convert_religion_refuse_attitude_threshold: Option<AttitudeType>,
    pub open_borders_refuse_attitude_threshold: Option<AttitudeType>,
    pub defensive_pact_refuse_attitude_threshold: Option<AttitudeType>,
    pub permanent_alliance_refuse_attitude_threshold: Option<AttitudeType>,
    pub vassal_refuse_attitude_threshold: Option<AttitudeType>,
    pub vassal_power_modifier: i32,
    pub freedom_appreciation: i32,
    pub favorite_religion: Option<ReligionType>,
    /// This game's own (The Sundering, docs/CARDS.md section 4): a minor leader of this
    /// civilization, which no civilization lists and no game starts with. The Sundering may
    /// give a new faction of this civilization its minor leader.
    pub minor_leader_of: Option<CivilizationType>,
    /// Preferred over major and legacy minor leaders for a breakaway faction of
    /// `minor_leader_of`. Defaults to false; this does not make a leader selectable at setup.
    pub preferred_breakaway: bool,
    // ---- arrays ----
    /// C++ `hasTrait(i)`.
    pub has_trait: IdxVec<TraitType, bool>,
    /// The leader's own traits in their authored order (the `traits` object's keys set to true, in
    /// file order; a civilization's traits are not listed).
    pub traits: Vec<TraitType>,
    pub flavor_value: IdxVec<FlavorType, i32>,
    pub contact_rand: IdxVec<ContactType, i32>,
    pub contact_delay: IdxVec<ContactType, i32>,
    /// C++ `getMemoryDecayRand(i)`, XML `<MemoryDecays>`.
    pub memory_decay_rand: IdxVec<MemoryType, i32>,
    pub memory_attitude_percent: IdxVec<MemoryType, i32>,
    pub no_war_attitude_prob: IdxVec<AttitudeType, i32>,
    pub unit_ai_weight_modifier: IdxVec<UnitAIType, i32>,
    pub improvement_weight_modifier: IdxVec<ImprovementType, i32>,
    // ---- FfH ----
    pub female: bool,
    pub alignment: Option<AlignmentType>,
    pub attitude_bad_bonus: i32,
    pub attitude_from_females: i32,
    pub attitude_from_males: i32,
    pub attitude_to_females: i32,
    pub attitude_to_males: i32,
    pub somnium_aggressiveness: i32,
    pub favorite_tech: Option<TechType>,
    pub favorite_unit_combat: Option<UnitCombatType>,
    pub favorite_wonder: Option<BuildingType>,
    pub permanent_trait: Option<TraitType>,
    pub religion_weight_modifier: IdxVec<ReligionType, i32>,
    // ---- Better AI ----
    pub altar_victory: bool,
    pub arcane_tower_victory: bool,
    pub culture_victory: bool,
    pub religion_victory: bool,
    pub religion_opportunist: bool,
    /// C++ `getAIPatrolGroupSize()`; default 100.
    pub ai_patrol_group_size: i32,
    /// C++ `getAIPatrolGroupMage()`; default 100.
    pub ai_patrol_group_mage: i32,
    /// C++ `getAIValueDefense()`; default 100.
    pub ai_value_defense: i32,
    /// C++ `getAIValueMage()`; default 100.
    pub ai_value_mage: i32,
    /// Default 100.
    pub economy_tech_value: i32,
    /// XML `<iFavoriteEarlyReligion>` (a type name despite the `i` prefix).
    pub favorite_early_religion: Option<ReligionType>,
    pub favorite_early_mil_tech: Option<TechType>,
    pub favorite_early_tech1: Option<TechType>,
    pub favorite_early_tech2: Option<TechType>,
    pub favorite_early_tech3: Option<TechType>,
    /// A building class (Python `CvGameUtils`). FfH's data named a building for two leaders, whose
    /// index C++ then read as an unrelated class; any other type warns here.
    pub favorite_early_wonder: Option<BuildingClassType>,
    pub favorite_late_wonder: Option<BuildingClassType>,
}

/// C++ `CvLeaderHeadInfo::read`.
pub fn read_leader_head(rd: &Rd) -> LeaderHeadInfo {
    LeaderHeadInfo {
        base: InfoBase::read(rd),
        wonder_construct_rand: rd.int("wonder_construct_rand"),
        base_attitude: rd.int("base_attitude"),
        base_peace_weight: rd.int("base_peace_weight"),
        peace_weight_rand: rd.int("peace_weight_rand"),
        warmonger_respect: rd.int("warmonger_respect"),
        espionage_weight: rd.int("espionage_weight"),
        refuse_to_talk_war_threshold: rd.int("refuse_to_talk_war_threshold"),
        no_tech_trade_threshold: rd.int("no_tech_trade_threshold"),
        tech_trade_known_percent: rd.int("tech_trade_known_percent"),
        max_gold_trade_percent: rd.int("max_gold_trade_percent"),
        max_gold_per_turn_trade_percent: rd.int("max_gold_per_turn_trade_percent"),
        max_war_rand: rd.int_or("max_war_rand", 50),
        max_war_nearby_power_ratio: rd.int("max_war_nearby_power_ratio"),
        max_war_distant_power_ratio: rd.int("max_war_distant_power_ratio"),
        max_war_min_adjacent_land_percent: rd.int("max_war_min_adjacent_land_percent"),
        limited_war_rand: rd.int("limited_war_rand"),
        limited_war_power_ratio: rd.int("limited_war_power_ratio"),
        dogpile_war_rand: rd.int("dogpile_war_rand"),
        make_peace_rand: rd.int("make_peace_rand"),
        declare_war_trade_rand: rd.int("declare_war_trade_rand"),
        demand_rebuked_sneak_prob: rd.int("demand_rebuked_sneak_prob"),
        demand_rebuked_war_prob: rd.int("demand_rebuked_war_prob"),
        raze_city_prob: rd.int("raze_city_prob"),
        build_unit_prob: rd.int_or("build_unit_prob", 25),
        base_attack_odds_change: rd.int("base_attack_odds_change"),
        attack_odds_change_rand: rd.int("attack_odds_change_rand"),
        worse_rank_difference_attitude_change: rd.int("worse_rank_difference_attitude_change"),
        better_rank_difference_attitude_change: rd.int("better_rank_difference_attitude_change"),
        close_borders_attitude_change: rd.int("close_borders_attitude_change"),
        lost_war_attitude_change: rd.int("lost_war_attitude_change"),
        at_war_attitude_divisor: rd.int_or("at_war_attitude_divisor", 10),
        at_war_attitude_change_limit: rd.int("at_war_attitude_change_limit"),
        at_peace_attitude_divisor: rd.int_or("at_peace_attitude_divisor", 10),
        at_peace_attitude_change_limit: rd.int_or("at_peace_attitude_change_limit", 5),
        same_religion_attitude_change: rd.int("same_religion_attitude_change"),
        same_religion_attitude_divisor: rd.int_or("same_religion_attitude_divisor", 30),
        same_religion_attitude_change_limit: rd.int_or("same_religion_attitude_change_limit", 5),
        different_religion_attitude_change: rd.int("different_religion_attitude_change"),
        different_religion_attitude_divisor: rd.int_or("different_religion_attitude_divisor", -30),
        different_religion_attitude_change_limit: rd.int_or("different_religion_attitude_change_limit", -5),
        bonus_trade_attitude_divisor: rd.int_or("bonus_trade_attitude_divisor", 30),
        bonus_trade_attitude_change_limit: rd.int_or("bonus_trade_attitude_change_limit", 1),
        open_borders_attitude_divisor: rd.int_or("open_borders_attitude_divisor", 30),
        open_borders_attitude_change_limit: rd.int_or("open_borders_attitude_change_limit", 1),
        defensive_pact_attitude_divisor: rd.int_or("defensive_pact_attitude_divisor", 50),
        defensive_pact_attitude_change_limit: rd.int_or("defensive_pact_attitude_change_limit", 2),
        share_war_attitude_change: rd.int_or("share_war_attitude_change", 2),
        share_war_attitude_divisor: rd.int_or("share_war_attitude_divisor", 10),
        share_war_attitude_change_limit: rd.int_or("share_war_attitude_change_limit", 2),
        vassal_power_modifier: rd.int("vassal_power_modifier"),
        freedom_appreciation: rd.int("freedom_appreciation"),
        demand_tribute_attitude_threshold: rd.rf("demand_tribute_attitude_threshold"),
        no_give_help_attitude_threshold: rd.rf("no_give_help_attitude_threshold"),
        tech_refuse_attitude_threshold: rd.rf("tech_refuse_attitude_threshold"),
        strategic_bonus_refuse_attitude_threshold: rd.rf("strategic_bonus_refuse_attitude_threshold"),
        happiness_bonus_refuse_attitude_threshold: rd.rf("happiness_bonus_refuse_attitude_threshold"),
        health_bonus_refuse_attitude_threshold: rd.rf("health_bonus_refuse_attitude_threshold"),
        map_refuse_attitude_threshold: rd.rf("map_refuse_attitude_threshold"),
        declare_war_refuse_attitude_threshold: rd.rf("declare_war_refuse_attitude_threshold"),
        declare_war_them_refuse_attitude_threshold: rd.rf("declare_war_them_refuse_attitude_threshold"),
        stop_trading_refuse_attitude_threshold: rd.rf("stop_trading_refuse_attitude_threshold"),
        stop_trading_them_refuse_attitude_threshold: rd.rf("stop_trading_them_refuse_attitude_threshold"),
        adopt_civic_refuse_attitude_threshold: rd.rf("adopt_civic_refuse_attitude_threshold"),
        convert_religion_refuse_attitude_threshold: rd.rf("convert_religion_refuse_attitude_threshold"),
        open_borders_refuse_attitude_threshold: rd.rf("open_borders_refuse_attitude_threshold"),
        defensive_pact_refuse_attitude_threshold: rd.rf("defensive_pact_refuse_attitude_threshold"),
        permanent_alliance_refuse_attitude_threshold: rd.rf("permanent_alliance_refuse_attitude_threshold"),
        vassal_refuse_attitude_threshold: rd.rf("vassal_refuse_attitude_threshold"),
        favorite_religion: rd.rf("favorite_religion"),
        minor_leader_of: rd.rf("minor_leader_of"),
        preferred_breakaway: rd.bool("preferred_breakaway"),
        has_trait: rd.pairs_bool("traits"),
        traits: rd.pairs_true_list("traits"),
        flavor_value: rd.pairs_int("flavors", 0),
        contact_rand: rd.pairs_int("contact_rands", 0),
        contact_delay: rd.pairs_int("contact_delays", 0),
        memory_decay_rand: rd.pairs_int("memory_decays", 0),
        memory_attitude_percent: rd.pairs_int("memory_attitude_percents", 0),
        no_war_attitude_prob: rd.pairs_int("no_war_attitude_probs", 0),
        unit_ai_weight_modifier: rd.pairs_int("unit_ai_weight_modifiers", 0),
        improvement_weight_modifier: rd.pairs_int("improvement_weight_modifiers", 0),
        female: rd.bool("female"),
        alignment: rd.rf("alignment"),
        attitude_bad_bonus: rd.int("attitude_bad_bonus"),
        attitude_from_females: rd.int("attitude_from_females"),
        attitude_from_males: rd.int("attitude_from_males"),
        attitude_to_females: rd.int("attitude_to_females"),
        attitude_to_males: rd.int("attitude_to_males"),
        somnium_aggressiveness: rd.int("somnium_aggressiveness"),
        favorite_tech: rd.rf("favorite_tech"),
        favorite_unit_combat: rd.rf("favorite_unit_combat"),
        favorite_wonder: rd.rf("favorite_wonder"),
        permanent_trait: rd.rf("permanent_trait"),
        altar_victory: rd.bool("altar_victory"),
        arcane_tower_victory: rd.bool("arcane_tower_victory"),
        culture_victory: rd.bool("culture_victory"),
        religion_victory: rd.bool("religion_victory"),
        religion_opportunist: rd.bool("religion_opportunist"),
        ai_patrol_group_mage: rd.int_or("ai_patrol_group_mage", 100),
        ai_patrol_group_size: rd.int_or("ai_patrol_group_size", 100),
        ai_value_defense: rd.int_or("ai_value_defense", 100),
        ai_value_mage: rd.int_or("ai_value_mage", 100),
        economy_tech_value: rd.int_or("economy_tech_value", 100),
        favorite_early_religion: rd.rf("favorite_early_religion"),
        favorite_early_mil_tech: rd.rf("favorite_early_mil_tech"),
        favorite_early_tech1: rd.rf("favorite_early_tech1"),
        favorite_early_tech2: rd.rf("favorite_early_tech2"),
        favorite_early_tech3: rd.rf("favorite_early_tech3"),
        favorite_early_wonder: rd.rf("favorite_early_wonder"),
        favorite_late_wonder: rd.rf("favorite_late_wonder"),
        religion_weight_modifier: rd.pairs_int("religion_weight_modifiers", 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Ctx, Registry};

    fn registry() -> Registry {
        let mut reg = Registry::new();
        let classes: [(&'static str, &[&str]); 8] = [
            ("BuildingClassInfo", &["BUILDINGCLASS_A", "BUILDINGCLASS_B"]),
            ("BuildingInfo", &["BUILDING_A", "BUILDING_B2"]),
            ("UnitClassInfo", &["UNITCLASS_ARCHER", "UNITCLASS_LONGBOWMAN", "UNITCLASS_ARQUEBUS", "UNITCLASS_HUNTER", "UNITCLASS_RANGER"]),
            ("UnitInfo", &["UNIT_X"]),
            ("CivicOptionInfo", &["CIVICOPTION_1", "CIVICOPTION_2", "CIVICOPTION_3"]),
            ("CivicInfo", &["CIVIC_A", "CIVIC_B"]),
            ("AttitudeInfo", &["ATTITUDE_FURIOUS", "ATTITUDE_ANNOYED"]),
            ("CivilizationInfo", &["CIVILIZATION_T"]),
        ];
        for (class, names) in classes {
            reg.register_class(class, names.iter().map(|s| s.to_string()).collect());
        }
        reg
    }

    /// Runs a reader on `json` against [`registry`]; returns the result and the warnings.
    fn read<T>(json: &str, f: fn(&Rd) -> T) -> (T, Vec<String>) {
        let reg = registry();
        let value = crate::jsonc::parse(json).expect("test json");
        let cx = Ctx::new(&reg, "test.jsonc");
        let v = f(&Rd::new(&value, &cx));
        (v, cx.warnings.into_inner())
    }

    fn classes() -> IdxVec<BuildingClassType, BuildingClassInfo> {
        IdxVec::from_vec(vec![
            BuildingClassInfo { default_building_index: Some(BuildingType(0)), ..Default::default() },
            BuildingClassInfo { default_building_index: Some(BuildingType(1)), ..Default::default() },
        ])
    }

    #[test]
    fn civ_without_lists_gets_cxx_null_array_values() {
        let (c, w) = read(r#"{"type": "CIVILIZATION_T"}"#, read_civilization);
        assert!(w.is_empty(), "{w:?}");
        // No "buildings"/"units": C++ arrays stay NULL -> -1 for every class, no defaults.
        assert!(c.civilization_building_overrides.iter().all(|o| *o == Some(None)));
        assert_eq!(c.civilization_buildings(BuildingClassType(0), &classes()), None);
        assert_eq!(c.civilization_unit_overrides.len(), 5);
        assert_eq!(c.civilization_units(UnitClassType(3), Some(UnitType(0))), None);
        // No "initial_civics": -1 for every option.
        assert_eq!(c.civilization_initial_civics.raw, vec![None, None, None]);
        // Better AI string defaults.
        assert_eq!(c.best_defender1, Some(UnitClassType(0)));
        assert_eq!(c.best_defender2, Some(UnitClassType(1)));
        assert_eq!(c.best_defender3, Some(UnitClassType(2)));
        assert_eq!(c.best_patrol1, Some(UnitClassType(3)));
        assert_eq!(c.best_patrol2, Some(UnitClassType(4)));
        assert_eq!(c.best_patrol3, None);
        assert!(c.city_names.is_empty() && !c.playable);
    }

    #[test]
    fn civ_overrides_defaults_and_initial_civics_quirk() {
        let json = r#"{
            "buildings": [["BUILDINGCLASS_B", "NONE"]],
            "units": [["UNITCLASS_HUNTER", "UNIT_X"], ["UNITCLASS_RANGER"]],
            "initial_civics": ["CIVIC_B", "NONE"],
            "cities": ["TXT_A", "TXT_B"],
            "e_best_defender1": "UNITCLASS_RANGER",
            "e_best_patrol3": "UNITCLASS_HUNTER"
        }"#;
        let (c, w) = read(json, read_civilization);
        assert!(w.is_empty(), "{w:?}");
        let classes = classes();
        // Class A untouched -> class default; class B explicitly NONE.
        assert_eq!(c.civilization_building_overrides.raw, vec![None, Some(None)]);
        assert_eq!(c.civilization_buildings(BuildingClassType(0), &classes), Some(BuildingType(0)));
        assert_eq!(c.civilization_buildings(BuildingClassType(1), &classes), None);
        // HUNTER -> UNIT_X; RANGER without a value -> -1; ARCHER -> default.
        assert_eq!(c.civilization_unit_overrides[UnitClassType(3)], Some(Some(UnitType(0))));
        assert_eq!(c.civilization_unit_overrides[UnitClassType(4)], Some(None));
        assert_eq!(c.civilization_units(UnitClassType(0), Some(UnitType(0))), Some(UnitType(0)));
        assert_eq!(c.civilization_units(UnitClassType(4), Some(UnitType(0))), None);
        // C++ quirk: the unlisted third slot holds civic 0, not NO_CIVIC.
        assert_eq!(c.civilization_initial_civics.raw, vec![Some(CivicType(1)), None, Some(CivicType(0))]);
        assert_eq!(c.city_names, vec!["TXT_A", "TXT_B"]);
        assert_eq!(c.best_defender1, Some(UnitClassType(4)));
        assert_eq!(c.best_patrol3, Some(UnitClassType(3)));
    }

    #[test]
    fn trait_max_cities_defaults_to_zero_not_minus_one() {
        let (t, w) = read(r#"{"type": "TRAIT_T"}"#, read_trait);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(t.max_cities, 0);
        assert_eq!(t.commerce_change, [0; 4]);
        let (t, _) = read(r#"{"max_cities": -1}"#, read_trait);
        assert_eq!(t.max_cities, -1);
    }

    #[test]
    fn leader_head_defaults() {
        let (l, w) = read(r#"{"type": "LEADER_T"}"#, read_leader_head);
        assert!(w.is_empty(), "{w:?}");
        let got = [
            l.max_war_rand, l.build_unit_prob, l.at_war_attitude_divisor, l.at_peace_attitude_divisor,
            l.at_peace_attitude_change_limit, l.same_religion_attitude_divisor, l.same_religion_attitude_change_limit,
            l.different_religion_attitude_divisor, l.different_religion_attitude_change_limit,
            l.bonus_trade_attitude_divisor, l.bonus_trade_attitude_change_limit, l.open_borders_attitude_divisor,
            l.open_borders_attitude_change_limit, l.defensive_pact_attitude_divisor,
            l.defensive_pact_attitude_change_limit, l.share_war_attitude_change, l.share_war_attitude_divisor,
            l.share_war_attitude_change_limit, l.ai_patrol_group_size, l.ai_patrol_group_mage,
            l.ai_value_defense, l.ai_value_mage, l.economy_tech_value,
        ];
        let want = [50, 25, 10, 10, 5, 30, 5, -30, -5, 30, 1, 30, 1, 50, 2, 2, 10, 2, 100, 100, 100, 100, 100];
        assert_eq!(got, want);
        assert_eq!((l.wonder_construct_rand, l.raze_city_prob, l.at_war_attitude_change_limit), (0, 0, 0));
        assert_eq!(l.demand_tribute_attitude_threshold, None);
        assert_eq!(l.alignment, None);
        assert_eq!(l.favorite_late_wonder, None);
    }

    #[test]
    fn leader_favorite_wonders_are_building_classes() {
        let json = r#"{
            "favorite_early_wonder": "BUILDINGCLASS_B",
            "favorite_late_wonder": "BUILDING_B2",
            "tech_refuse_attitude_threshold": "ATTITUDE_ANNOYED"
        }"#;
        let (l, w) = read(json, read_leader_head);
        // A building is no building class: it warns, and names none.
        assert_eq!(w.len(), 1, "{w:?}");
        assert_eq!(l.favorite_early_wonder, Some(BuildingClassType(1)));
        assert_eq!(l.favorite_late_wonder, None);
        assert_eq!(l.tech_refuse_attitude_threshold, Some(AttitudeType(1)));
        let (l, w) = read(r#"{"favorite_late_wonder": "BUILDING_NOPE"}"#, read_leader_head);
        assert_eq!(l.favorite_late_wonder, None);
        assert_eq!(w.len(), 1, "unknown names still warn: {w:?}");
    }
}
