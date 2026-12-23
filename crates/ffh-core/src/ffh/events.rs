//! Event hooks: port of the rules parts of CvEventManager.py, called where the DLL
//! calls `CvEventReporter::getInstance().<event>(..)`.
//!
//! Call sites in ported rules code must call these at exactly the point the C++
//! calls the reporter (often before the object is destroyed). Handlers whose Python
//! is UI/logging only are empty by design (each says so).
//!
//! Porting notes:
//! - Scenarios are out of scope: every `CyGame().getWBMapScript()` branch (the
//!   ScenarioFunctions `sf.*` calls) takes the "not a scenario" path.
//! - UI-only Python is omitted: popups (wonder/tech/religion movies, Dawn of Man, the civics
//!   screen, `cf.addPopup`, `sf.addPopupWB`), `CyEngine` landmarks and effects,
//!   `CvTopCivs.turnChecker`, the `CvAdvisorUtils` nags and city advice, and `CvUtil.pyPrint`
//!   debug output. `CyInterface().addMessage` texts go to the game log (`ev_msg`).
//! - Human-only popup choice without an AI branch: after the Mercurian Gate and the Infernal
//!   Pact a human founder is offered control of the new player (`reassignPlayer`); there is
//!   no controller hook for it, so it is not ported.
//! - AI policy (docs/PORTING.md, "Changes from FFH2"): `cf.warScript` (onBeginPlayerTurn)
//!   and the Sephi UNITAI choice for AI-built adepts, devouts and priests of leaves
//!   (onUnitBuilt) are left to the new AI. AI bookkeeping applied to every player (player
//!   conquest mode, the unit group flag set by `CyUnit.startConquestMode`, the vampires'
//!   UNITAI) is ported as field writes / `AI_setUnitAIType`.
//! - `CvAdvisorUtils` feats (`unitBuiltFeats`, `buildingBuiltFeats`, `endTurnFeats`) set
//!   player feat flags; they are ported (`ev_*_feats`), only their popups are UI.
//! - Helpers from other Python modules with game-state effects are ported here:
//!   `cf.showUniqueImprovements` (reveals plots; not in custom.rs) and the Somnium card
//!   game's `cs.doTurn()` (memory decay, `ev_somnium_do_turn`).
//! - `PyPlayer(p).getUnitList()` (BtS PyHelpers) skips dead units (`ev_unit_list`);
//!   `getCityList()` is the owner's city list in order. Both are snapshots: a unit destroyed
//!   while its list is walked (Python would hold a dangling CyUnit) is skipped.
//! - Python `lList[getSorenRandNum(len(lList), s) - 1]` reads the last element on a roll of
//!   0 (`py_list_index`). Python 2 `/` on ints floors (`py_div`).
//! - `CyMap().plot(x, y)` is `self.map.plot_xy(x, y)`; `None` is the Python NULL plot.
//! - `pPlot.getUnit(i)` loops re-read the plot's unit list each step; an index past its end
//!   is a NULL CyUnit whose calls do nothing.


use crate::ffh::cards::new_civs_2;
use crate::ffh::game_utils::py_div;
use crate::controller::AiHook;
use crate::game::Game;
use crate::ids::*;
use crate::utils::{is_national_unit_class, is_national_wonder_class, is_world_unit_class};
use ffh_data::*;

/// C++ `GROUPFLAG_CONQUEST` (CvDefines.h, Better AI group flags): set by
/// `CyUnit::startConquestMode` (`AI_setGroupflag(GROUPFLAG_CONQUEST)`).
const GROUPFLAG_CONQUEST: i32 = 10;

/// Mana bonus -> (tier 1, tier 2, tier 3) promotions for new adepts
/// ([`adept_mana_promotions`]).
const ADEPT_MANA_PROMOTIONS: [(&str, &str, &str, &str); 18] = [
    ("BONUS_MANA_AIR", "PROMOTION_AIR1", "PROMOTION_AIR2", "PROMOTION_AIR3"),
    ("BONUS_MANA_BODY", "PROMOTION_BODY1", "PROMOTION_BODY2", "PROMOTION_BODY3"),
    ("BONUS_MANA_CHAOS", "PROMOTION_CHAOS1", "PROMOTION_CHAOS2", "PROMOTION_CHAOS3"),
    ("BONUS_MANA_DEATH", "PROMOTION_DEATH1", "PROMOTION_DEATH2", "PROMOTION_DEATH3"),
    ("BONUS_MANA_EARTH", "PROMOTION_EARTH1", "PROMOTION_EARTH2", "PROMOTION_EARTH3"),
    ("BONUS_MANA_ENCHANTMENT", "PROMOTION_ENCHANTMENT1", "PROMOTION_ENCHANTMENT2", "PROMOTION_ENCHANTMENT3"),
    ("BONUS_MANA_ENTROPY", "PROMOTION_ENTROPY1", "PROMOTION_ENTROPY2", "PROMOTION_ENTROPY3"),
    ("BONUS_MANA_FIRE", "PROMOTION_FIRE1", "PROMOTION_FIRE2", "PROMOTION_FIRE3"),
    ("BONUS_MANA_ICE", "PROMOTION_ICE1", "PROMOTION_ICE2", "PROMOTION_ICE3"),
    ("BONUS_MANA_LAW", "PROMOTION_LAW1", "PROMOTION_LAW2", "PROMOTION_LAW3"),
    ("BONUS_MANA_LIFE", "PROMOTION_LIFE1", "PROMOTION_LIFE2", "PROMOTION_LIFE3"),
    ("BONUS_MANA_METAMAGIC", "PROMOTION_METAMAGIC1", "PROMOTION_METAMAGIC2", "PROMOTION_METAMAGIC3"),
    ("BONUS_MANA_MIND", "PROMOTION_MIND1", "PROMOTION_MIND2", "PROMOTION_MIND3"),
    ("BONUS_MANA_NATURE", "PROMOTION_NATURE1", "PROMOTION_NATURE2", "PROMOTION_NATURE3"),
    ("BONUS_MANA_SHADOW", "PROMOTION_SHADOW1", "PROMOTION_SHADOW2", "PROMOTION_SHADOW3"),
    ("BONUS_MANA_SPIRIT", "PROMOTION_SPIRIT1", "PROMOTION_SPIRIT2", "PROMOTION_SPIRIT3"),
    ("BONUS_MANA_SUN", "PROMOTION_SUN1", "PROMOTION_SUN2", "PROMOTION_SUN3"),
    ("BONUS_MANA_WATER", "PROMOTION_WATER1", "PROMOTION_WATER2", "PROMOTION_WATER3"),
];

/// Arcane units may choose two distinct spheres from available mana.
pub const ADEPT_MANA_UNIT_COMBAT: &str = "UNITCOMBAT_ADEPT";

/// This game's Apprentice (docs/EARLY_UNITS.md, "Tier-1 roots"): of the Adept unit combat, but it
/// knows no sphere until its first Channeling promotion.
pub const APPRENTICE_UNIT_CLASS: &str = "UNITCLASS_APPRENTICE";

/// Is unit type `t` of the Apprentice's class ([`APPRENTICE_UNIT_CLASS`]).
pub fn is_apprentice_type(d: &GameData, t: UnitType) -> bool {
    let class = d.units[t].unit_class_type;
    class.is_some() && class == d.ty::<UnitClassType>(APPRENTICE_UNIT_CLASS)
}

/// The three ranks of the sphere unlocked by this mana.
pub fn adept_mana_promotions(d: &GameData, bonus: BonusType) -> Option<[PromotionType; 3]> {
    let name = &d.bonuses[bonus].base.type_;
    let &(_, a, b, c) = ADEPT_MANA_PROMOTIONS.iter().find(|e| e.0 == name)?;
    Some([d.ty::<PromotionType>(a)?, d.ty::<PromotionType>(b)?, d.ty::<PromotionType>(c)?])
}

/// onCityDoTurn, Planar Gate: the creature a Planar Gate city can summon for each building it
/// has (building, the creature's class, the creature).
pub const PLANAR_GATE_SUMMONS: [(&str, &str, &str); 7] = [
    ("BUILDING_GAMBLING_HOUSE", "UNITCLASS_REVELERS", "UNIT_REVELERS"),
    ("BUILDING_MAGE_GUILD", "UNITCLASS_MOBIUS_WITCH", "UNIT_MOBIUS_WITCH"),
    ("BUILDING_CARNIVAL", "UNITCLASS_CHAOS_MARAUDER", "UNIT_CHAOS_MARAUDER"),
    ("BUILDING_GROVE", "UNITCLASS_MANTICORE", "UNIT_MANTICORE"),
    ("BUILDING_PUBLIC_BATHS", "UNITCLASS_SUCCUBUS", "UNIT_SUCCUBUS"),
    ("BUILDING_OBSIDIAN_GATE", "UNITCLASS_MINOTAUR", "UNIT_MINOTAUR"),
    ("BUILDING_TEMPLE_OF_THE_VEIL", "UNITCLASS_TAR_DEMON", "UNIT_TAR_DEMON"),
];

/// onBuildingBuilt, Mercurian Gate: the units the Mercurians start with.
pub const MERCURIAN_GATE_UNITS: [&str; 10] = [
    "UNIT_BASIUM",
    "UNIT_SETTLER",
    "UNIT_ANGEL",
    "UNIT_ANGEL",
    "UNIT_ANGEL",
    "UNIT_ANGEL",
    "UNIT_ANGEL",
    "UNIT_ANGEL",
    "UNIT_WORKER",
    "UNIT_WORKER",
];

/// onCityBuilt / onCityAcquired: the buildings every Infernal city gets (an outpost: when it is raised).
const INFERNAL_CITY_BUILDINGS: [&str; 6] = [
    "BUILDING_ELDER_COUNCIL",
    "BUILDING_TRAINING_YARD",
    "BUILDING_OBSIDIAN_GATE",
    "BUILDING_FORGE",
    "BUILDING_MAGE_GUILD",
    "BUILDING_DEMONIC_CITIZENS",
];

/// onVictory: winner civilization -> trophy.
const VICTORY_CIV_TROPHIES: [(&str, &str); 21] = [
    ("CIVILIZATION_AMURITES", "TROPHY_VICTORY_AMURITES"),
    ("CIVILIZATION_BALSERAPHS", "TROPHY_VICTORY_BALSERAPHS"),
    ("CIVILIZATION_BANNOR", "TROPHY_VICTORY_BANNOR"),
    ("CIVILIZATION_CALABIM", "TROPHY_VICTORY_CALABIM"),
    ("CIVILIZATION_CLAN_OF_EMBERS", "TROPHY_VICTORY_CLAN_OF_EMBERS"),
    ("CIVILIZATION_DOVIELLO", "TROPHY_VICTORY_DOVIELLO"),
    ("CIVILIZATION_ELOHIM", "TROPHY_VICTORY_ELOHIM"),
    ("CIVILIZATION_GRIGORI", "TROPHY_VICTORY_GRIGORI"),
    ("CIVILIZATION_HIPPUS", "TROPHY_VICTORY_HIPPUS"),
    ("CIVILIZATION_ILLIANS", "TROPHY_VICTORY_ILLIANS"),
    ("CIVILIZATION_INFERNAL", "TROPHY_VICTORY_INFERNAL"),
    ("CIVILIZATION_KHAZAD", "TROPHY_VICTORY_KHAZAD"),
    ("CIVILIZATION_KURIOTATES", "TROPHY_VICTORY_KURIOTATES"),
    ("CIVILIZATION_LANUN", "TROPHY_VICTORY_LANUN"),
    ("CIVILIZATION_LJOSALFAR", "TROPHY_VICTORY_LJOSALFAR"),
    ("CIVILIZATION_LUCHUIRP", "TROPHY_VICTORY_LUCHUIRP"),
    ("CIVILIZATION_MALAKIM", "TROPHY_VICTORY_MALAKIM"),
    ("CIVILIZATION_MERCURIANS", "TROPHY_VICTORY_MERCURIANS"),
    ("CIVILIZATION_SHEAIM", "TROPHY_VICTORY_SHEAIM"),
    ("CIVILIZATION_SIDAR", "TROPHY_VICTORY_SIDAR"),
    ("CIVILIZATION_SVARTALFAR", "TROPHY_VICTORY_SVARTALFAR"),
];

/// onVictory: victory type -> trophy.
const VICTORY_TYPE_TROPHIES: [(&str, &str); 3] = [
    ("VICTORY_CONQUEST", "TROPHY_VICTORY_CONQUEST"),
    ("VICTORY_DOMINATION", "TROPHY_VICTORY_DOMINATION"),
    ("VICTORY_TIME", "TROPHY_VICTORY_TIME"),
];

/// The guardians the Tower of the Elements gives when completed: one of each element.
pub const TOWER_OF_THE_ELEMENTS_GUARDIANS: [&str; 4] = ["UNIT_AIR_ELEMENTAL", "UNIT_EARTH_ELEMENTAL", "UNIT_FIRE_ELEMENTAL", "UNIT_WATER_ELEMENTAL"];

/// The chance in percent that a barbarian Balor appears near the city that completes the Infernal
/// Grimoire (FFH2 rolls 0 to 20 of 100). The AI's value reads it (`ffh_ai::code_effects`).
pub const INFERNAL_GRIMOIRE_BALOR_PERCENT: i32 = 21;

impl Game {
    /// `onGameStart` (`gameStart`; FfH also calls it at the end of `regenerateMap`):
    /// GAMEOPTION_THAW temporary terrain, unique improvements revealed to human Elohim, the
    /// introduction trophy and Scorpion Clan archers on goblin forts.
    pub fn ev_game_start(&mut self) {
        let d = self.d;
        // Scenario: `sf.gameStart()`; otherwise the intro movie (UI).
        if self.is_option(GameOptionType::GAMEOPTION_THAW) {
            let desert = d.t::<TerrainType>("TERRAIN_DESERT");
            let grass = d.t::<TerrainType>("TERRAIN_GRASS");
            let plains = d.t::<TerrainType>("TERRAIN_PLAINS");
            let snow = d.t::<TerrainType>("TERRAIN_SNOW");
            let tundra = d.t::<TerrainType>("TERRAIN_TUNDRA");
            for plot in self.map.plot_ids() {
                if self.map.plots[plot].feature_type.is_none()
                    && self.map.plots[plot].improvement_type.is_none()
                    && !self.plot_is_water(plot)
                {
                    let terrain = self.map.plots[plot].terrain_type;
                    if terrain == Some(tundra) {
                        let timer = self.soren_rand_num(90, "Bob") + 10;
                        self.plot_set_temp_terrain_type(plot, snow, timer);
                    }
                    if terrain == Some(grass) {
                        let timer = self.soren_rand_num(90, "Bob") + 10;
                        self.plot_set_temp_terrain_type(plot, tundra, timer);
                    }
                    if terrain == Some(plains) {
                        let timer = self.soren_rand_num(90, "Bob") + 10;
                        self.plot_set_temp_terrain_type(plot, tundra, timer);
                    }
                    if terrain == Some(desert) {
                        let timer = self.soren_rand_num(90, "Bob") + 10;
                        self.plot_set_temp_terrain_type(plot, plains, timer);
                    }
                }
            }
        }

        let elohim = d.t::<CivilizationType>("CIVILIZATION_ELOHIM");
        for p in self.player_ids() {
            if self.players[p].alive && self.players[p].human && self.player_get_civilization_type(p) == Some(elohim) {
                self.ev_show_unique_improvements(p);
            }
        }

        if !self.is_network_multi_player() {
            let trophy = "TROPHY_FEAT_INTRODUCTION";
            if !self.is_has_trophy(trophy) {
                self.change_trophy_value(trophy, 1);
                // UI: sf.addPopupWB(TXT_KEY_FFH_INTRO).
            }
        }

        if !self.is_option(GameOptionType::GAMEOPTION_NO_BARBARIANS) {
            let goblin_fort = d.t::<ImprovementType>("IMPROVEMENT_GOBLIN_FORT");
            let archer = d.t::<UnitType>("UNIT_ARCHER_SCORPION_CLAN");
            let barbarian = self.barbarian_player();
            for plot in self.map.plot_ids() {
                if self.map.plots[plot].improvement_type == Some(goblin_fort) {
                    let (x, y) = self.map.xy(plot);
                    self.player_init_unit(barbarian, archer, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
                }
            }
        }

        // UI: Dawn of Man popups for humans at START_YEAR (or `setSoundSelectionReady`), PBEM
        // details popups, CvAdvisorUtils.resetNoLiberateCities().
    }

    /// `CvEventReporter::gameEnd` -> `onGameEnd`: logging only.
    pub fn ev_game_end(&mut self) {}

    /// `beginGameTurn` -> `onBeginGameTurn`: Orthus appears (75 turns on normal speed, scaled),
    /// hell terrain spreads (`doHellTerrain`), Somnium memories decay (`cs.doTurn`).
    pub fn ev_begin_game_turn(&mut self, game_turn: i32) {
        let d = self.d;
        let orthus_turn = 75;
        if !self.is_unit_class_maxed_out(d.t::<UnitClassType>("UNITCLASS_ORTHUS"), 0) && !self.is_option(GameOptionType::GAMEOPTION_NO_ORTHUS) {
            let mut orthus = false;
            let speed = self.game_speed_type();
            if speed == d.t::<GameSpeedType>("GAMESPEED_QUICK") && game_turn >= py_div(orthus_turn, 3) * 2 {
                orthus = true;
            }
            if speed == d.t::<GameSpeedType>("GAMESPEED_NORMAL") && game_turn >= orthus_turn {
                orthus = true;
            }
            if speed == d.t::<GameSpeedType>("GAMESPEED_EPIC") && game_turn >= py_div(orthus_turn * 3, 2) {
                orthus = true;
            }
            if speed == d.t::<GameSpeedType>("GAMESPEED_MARATHON") && game_turn >= orthus_turn * 3 {
                orthus = true;
            }
            if orthus {
                self.cf_add_unit(d.t::<UnitType>("UNIT_ORTHUS"));
                // UI: cf.addPopup(TXT_KEY_POPUP_ORTHUS_CREATION).
            }
        }

        if !self.is_option(GameOptionType::GAMEOPTION_NO_PLOT_COUNTER) {
            self.cf_do_hell_terrain();
        }

        // Scenario: sf.doTurn().

        // FfH Card Game: cs.doTurn()
        self.ev_somnium_do_turn();

        // UI: CvTopCivs.turnChecker(iGameTurn) (top civilizations screen).
    }

    /// `endGameTurn` -> `onEndGameTurn`: does nothing.
    pub fn ev_end_game_turn(&mut self, _game_turn: i32) {}

    /// `beginPlayerTurn` -> `onBeginPlayerTurn`: Crusade, Khazad/Luchuirp turns,
    /// Insane and Adaptive trait events, barbarians declare war on leading human barbarian-trait
    /// players.
    pub fn ev_begin_player_turn(&mut self, game_turn: i32, p: PlayerId) {
        let d = self.d;
        // AI: `if not pPlayer.isHuman(): cf.warScript(iPlayer)` (not in scenarios) -- AI war
        // policy, replaced by the new AI (docs/PORTING.md).
        if !self.players[p].human {
            self.ai_hook(p, AiHook::WarScript(p));
        }

        let cultural_values = d.t::<CivicOptionType>("CIVICOPTION_CULTURAL_VALUES");
        if self.players[p].civics[cultural_values] == Some(d.t::<CivicType>("CIVIC_CRUSADE")) {
            self.cf_do_crusade(p);
        }

        // (Not the Host of a crusade against them, which has their civilization type.)
        let civ = self.player_get_civilization_type(p).filter(|_| !self.player_is_crusade_host(p));
        if civ == Some(d.t::<CivilizationType>("CIVILIZATION_KHAZAD")) {
            self.cf_do_turn_khazad(p);
        }

        if civ == Some(d.t::<CivilizationType>("CIVILIZATION_LUCHUIRP")) {
            self.cf_do_turn_luchuirp(p);
        }

        // Better AI: Doviello `startConquestMode()` is commented out in the Python.

        if self.players[p].traits[d.t::<TraitType>("TRAIT_INSANE")] && self.soren_rand_num(1000, "Insane") < 20 {
            let trigger = d.t::<EventTriggerType>("EVENTTRIGGER_TRAIT_INSANE");
            // Python passes -1 (not INVALID_PLOT_COORD) for the plot coordinates.
            self.player_init_triggered_data(p, trigger, true, None, -1, -1, Some(p), None, None, None, None, None);
        }

        if self.players[p].traits[d.t::<TraitType>("TRAIT_ADAPTIVE")] {
            let mut cycle = 100;
            let speed = self.game_speed_type();
            if speed == d.t::<GameSpeedType>("GAMESPEED_QUICK") {
                cycle = 75;
            }
            if speed == d.t::<GameSpeedType>("GAMESPEED_EPIC") {
                cycle = 150;
            }
            if speed == d.t::<GameSpeedType>("GAMESPEED_MARATHON") {
                cycle = 300;
            }
            for i in 0..10 {
                if i * cycle - 5 == game_turn {
                    let trigger = d.t::<EventTriggerType>("EVENTTRIGGER_TRAIT_ADAPTIVE");
                    self.player_init_triggered_data(p, trigger, true, None, -1, -1, Some(p), None, None, None, None, None);
                }
            }
        }

        if self.players[p].human && self.players[p].traits[d.t::<TraitType>("TRAIT_BARBARIAN")] {
            let barbarian_team = self.players[self.barbarian_player()].team;
            let team = self.players[p].team;
            if !self.teams[barbarian_team].at_war[team] {
                let runner_up = self.rank_player[1];
                if 2 * self.player_score[p] >= 3 * self.player_score[runner_up] && game_turn >= 20 {
                    self.team_declare_war(barbarian_team, team, false, Some(WarPlanType::WARPLAN_TOTAL));
                    // FFH2's popup TXT_KEY_POPUP_BARBARIAN_DECLARE_WAR, as a message with the
                    // reason (`team_declare_war` logs no barbarian war; a truce refuses it).
                    if self.teams[barbarian_team].at_war[team] {
                        self.log.msg(game_turn, Some(p), || "The Barbarians declare war on you: your score is at least 1.5 times the second-ranked player's.".to_string());
                    }
                }
            }
        }
    }

    /// `endPlayerTurn` -> `onEndPlayerTurn`: advisor feats (`CvAdvisorUtils.endTurnFeats`).
    pub fn ev_end_player_turn(&mut self, _game_turn: i32, p: PlayerId) {
        // UI: on the first elapsed turn, humans who can change civics get the civics screen
        // (BUTTONPOPUP_CHANGECIVIC); CvAdvisorUtils.resetAdvisorNags().
        self.ev_end_turn_feats(p);
    }

    /// `firstContact` -> `onFirstContact`: logging only.
    pub fn ev_first_contact(&mut self, _team1: TeamId, _team2: TeamId) {}

    /// `combatResult` -> `onCombatResult`: logging only.
    pub fn ev_combat_result(&mut self, _winner: UnitId, _loser: UnitId) {}

    /// `improvementBuilt` -> `onImprovementBuilt`: the Ring of Carcer sets a minimum level and
    /// holds Brigit.
    pub fn ev_improvement_built(&mut self, improvement: ImprovementType, x: i32, y: i32) {
        let d = self.d;
        if d.improvements[improvement].unique {
            // UI: CyEngine().addLandmark(pPlot, description).
            if improvement == d.t::<ImprovementType>("IMPROVEMENT_RING_OF_CARCER") {
                if let Some(plot) = self.map.plot_xy(x, y) {
                    // `setMinLevel`: field (docs/porting/map.md).
                    self.map.plots[plot].min_level = 15;
                    let barbarian = self.barbarian_player();
                    let (px, py) = self.map.xy(plot);
                    let brigit = d.t::<UnitType>("UNIT_BRIGIT_HELD");
                    self.player_init_unit(barbarian, brigit, px, py, None, Some(DirectionType::DIRECTION_SOUTH));
                }
            }
        }
    }

    /// `improvementDestroyed` -> `onImprovementDestroyed`: the Ring of Carcer's minimum level is
    /// lifted; a destroyed Necrototem lowers the Armageddon counter by 2.
    pub fn ev_improvement_destroyed(&mut self, improvement: ImprovementType, _player: Option<PlayerId>, x: i32, y: i32) {
        let d = self.d;
        if d.improvements[improvement].unique {
            if let Some(plot) = self.map.plot_xy(x, y) {
                // UI: CyEngine().removeLandmark(pPlot).
                if improvement == d.t::<ImprovementType>("IMPROVEMENT_RING_OF_CARCER") {
                    self.map.plots[plot].min_level = -1;
                }
            }
        }

        if improvement == d.t::<ImprovementType>("IMPROVEMENT_NECROTOTEM") {
            self.change_global_counter(-2);
        }

        // Scenario: sf.onImprovementDestroyed(..).
    }

    /// `routeBuilt` -> `onRouteBuilt`: logging only.
    pub fn ev_route_built(&mut self, _route: RouteType, _x: i32, _y: i32) {}

    /// `plotRevealed` -> `onPlotRevealed`: does nothing.
    pub fn ev_plot_revealed(&mut self, _plot: PlotIdx, _team: TeamId) {}

    /// `plotFeatureRemoved` -> `onPlotFeatureRemoved`: does nothing.
    pub fn ev_plot_feature_removed(&mut self, _plot: PlotIdx, _feature: FeatureType, _city: Option<CityId>) {}

    /// The buildings of an Infernal city ([`INFERNAL_CITY_BUILDINGS`]), if `c` is one: founded,
    /// taken or raised from an outpost (`player_raise_outpost`). An outpost has no buildings, nor
    /// does a city the Host of a crusade against them holds.
    pub(crate) fn ev_infernal_city_buildings(&mut self, c: CityId) {
        let d = self.d;
        let owner = self.cities[c].owner;
        if self.cities[c].outpost
            || self.player_is_crusade_host(owner)
            || self.player_get_civilization_type(owner) != Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL"))
        {
            return;
        }
        for building in INFERNAL_CITY_BUILDINGS {
            self.city_set_num_real_building(c, d.t::<BuildingType>(building), 1);
        }
    }

    /// `cityBuilt` -> `onCityBuilt`: Infernal cities start with the Ashen Veil, 3 population and
    /// their demonic buildings; barbarian cities get an orc garrison.
    pub fn ev_city_built(&mut self, c: CityId) {
        let d = self.d;
        let p = self.cities[c].owner;

        if self.player_get_civilization_type(p) == Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL")) {
            self.city_set_has_religion(c, d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), true, true, true);
            self.city_set_population(c, 3);
        }
        self.ev_infernal_city_buildings(c);

        if self.player_get_civilization_type(p) == Some(d.t::<CivilizationType>("CIVILIZATION_BARBARIAN")) {
            let barbarian_team = self.players[self.barbarian_player()].team;
            let tech = |name: &str| Some(d.t::<TechType>(name));
            let (x, y) = (self.cities[c].x, self.cities[c].y);

            let mut unit = d.t::<UnitType>("UNIT_WARRIOR");
            if self.team_is_has_tech(barbarian_team, tech("TECH_BRONZE_WORKING")) {
                unit = d.t::<UnitType>("UNIT_AXEMAN");
            }
            if self.team_is_has_tech(barbarian_team, tech("TECH_IRON_WORKING")) {
                unit = d.t::<UnitType>("UNIT_OGRE");
            }
            let orc = d.t::<PromotionType>("PROMOTION_ORC");
            let new_unit = self.player_init_unit(p, unit, x, y, Some(UnitAIType::UNITAI_ATTACK), Some(DirectionType::DIRECTION_SOUTH));
            self.unit_set_has_promotion(new_unit, orc, true);

            let mut unit = d.t::<UnitType>("UNIT_ARCHER");
            if self.team_is_has_tech(barbarian_team, tech("TECH_BOWYERS")) {
                unit = d.t::<UnitType>("UNIT_LONGBOWMAN");
            }
            let defense = Some(UnitAIType::UNITAI_CITY_DEFENSE);
            let new_unit2 = self.player_init_unit(p, unit, x, y, defense, Some(DirectionType::DIRECTION_SOUTH));
            let new_unit3 = self.player_init_unit(p, unit, x, y, defense, Some(DirectionType::DIRECTION_SOUTH));
            self.unit_set_has_promotion(new_unit2, orc, true);
            self.unit_set_has_promotion(new_unit3, orc, true);
            if !self.team_is_has_tech(barbarian_team, tech("TECH_ARCHERY")) {
                let weak = d.t::<PromotionType>("PROMOTION_WEAK");
                self.unit_set_has_promotion(new_unit2, weak, true);
                self.unit_set_has_promotion(new_unit3, weak, true);
            }
        }

        // Scenario: sf.onCityBuilt(city). UI: city name popup for the active player.
    }

    /// `cityRazed` -> `onCityRazed` (city still exists when called): the dead rise according to
    /// the alignment of the city's founder (Manes for the Infernals, Angels for the Mercurians),
    /// and the Scorched Host raises Cinder Angels from the Pyre.
    pub fn ev_city_razed(&mut self, c: CityId, p: PlayerId) {
        let d = self.d;
        // `city.findHighestCulture()` is only used by the commented-out Partisans event.
        let angel = d.t::<UnitType>("UNIT_ANGEL");
        let manes = d.t::<UnitType>("UNIT_MANES");
        let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
        let mercurians = d.t::<CivilizationType>("CIVILIZATION_MERCURIANS");
        let original_owner = self.cities[c].original_owner;

        // Each `range(..)` is evaluated once, when its loop starts (a gifted Manes may grow a
        // city of the receiving player).
        if self.players[original_owner].alignment == Some(d.t::<AlignmentType>("ALIGNMENT_EVIL"))
            && self.player_get_civilization_type(original_owner) != Some(infernal)
        {
            for _ in 0..self.cities[c].population {
                let (plot, owner) = (self.city_plot(c), self.cities[c].owner);
                self.cf_gift_unit(manes, infernal, 0, Some(plot), Some(owner));
            }
        }

        if self.players[original_owner].alignment == Some(d.t::<AlignmentType>("ALIGNMENT_NEUTRAL")) {
            for _ in 0..py_div(self.cities[c].population, 4) + 1 {
                let (plot, owner) = (self.city_plot(c), self.cities[c].owner);
                self.cf_gift_unit(manes, infernal, 0, Some(plot), Some(owner));
                let (plot, owner) = (self.city_plot(c), self.cities[c].owner);
                self.cf_gift_unit(manes, infernal, 0, Some(plot), Some(owner));
                let (plot, owner) = (self.city_plot(c), self.cities[c].owner);
                self.cf_gift_unit(angel, mercurians, 0, Some(plot), Some(owner));
            }
        }

        if self.players[original_owner].alignment == Some(d.t::<AlignmentType>("ALIGNMENT_GOOD")) {
            for _ in 0..py_div(self.cities[c].population, 2) + 1 {
                let (plot, owner) = (self.city_plot(c), self.cities[c].owner);
                self.cf_gift_unit(angel, mercurians, 0, Some(plot), Some(owner));
            }
        }

        // Card: The Falling of the Wings (docs/CARDS.md): razed cities feed the Scorched Host's Pyre.
        new_civs_2::scorched_on_city_razed(self, c, p);

        // Scenario: sf.onCityRazed(city, iPlayer).
    }

    /// `cityAcquired` -> `onCityAcquired` (`c` is the new city): Infernal cities lose the
    /// Obsidian Gate and their Demonic Citizens when taken, given or sold, and a city whose new
    /// owner is not the Khazad its Dwarven Vault (changed from FFH2, docs/PORTING.md: a city that
    /// changed hands in peace kept both for good); Infernal conquerors convert the city (Ashen
    /// Veil, buildings).
    pub fn ev_city_acquired(&mut self, old_owner: PlayerId, p: PlayerId, c: CityId, _conquest: bool, trade: bool) {
        let d = self.d;
        let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");

        if self.player_get_civilization_type(old_owner) == Some(infernal) {
            self.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_OBSIDIAN_GATE"), 0);
            self.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_DEMONIC_CITIZENS"), 0);
        }
        if self.player_get_civilization_type(p) != Some(d.t::<CivilizationType>("CIVILIZATION_KHAZAD")) || self.player_is_crusade_host(p) {
            for (_, vault) in crate::ffh::custom::DWARVEN_VAULT_LEVELS {
                self.city_set_num_real_building(c, d.t::<BuildingType>(vault), 0);
            }
        }

        // (Not the Host of a crusade against the Infernals, which has their civilization type.)
        if self.player_get_civilization_type(p) == Some(infernal) && !self.player_is_crusade_host(p) {
            self.city_set_has_religion(c, d.t::<ReligionType>("RELIGION_THE_ORDER"), false, true, true);
            self.city_set_has_religion(c, d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), true, true, true);
            self.ev_infernal_city_buildings(c);
        } else if trade {
            // Traded cities skip `ev_city_acquired_and_kept`; purge religions here for the Scorched Host.
            new_civs_2::scorched_purge_city_religions(self, c);
        }

        // Scenario: sf.onCityAcquired(..).
    }

    /// `cityAcquiredAndKept` -> `onCityAcquiredAndKept`: the Scorched Host purges every religion
    /// from cities it keeps (razed conquests keep their holy-city status for `ev_city_razed`).
    pub fn ev_city_acquired_and_kept(&mut self, _p: PlayerId, c: CityId) {
        new_civs_2::scorched_purge_city_religions(self, c);
    }

    /// `cityLost` -> `onCityLost`: logging only.
    pub fn ev_city_lost(&mut self, _c: CityId) {}

    /// `cultureExpansion` -> `onCultureExpansion`: logging only.
    pub fn ev_culture_expansion(&mut self, _c: CityId, _p: PlayerId) {}

    /// `cityGrowth` -> `onCityGrowth`: logging only.
    pub fn ev_city_growth(&mut self, _c: CityId, _p: PlayerId) {}

    /// Whether `p`'s cities lose religion `r` at their next turn ([`Self::ev_city_do_turn`]): the
    /// Order in the Infernals', the Ashen Veil in the Mercurians', every one in the Scorched Host's.
    /// None in the cities of the Host of a crusade against one of them.
    pub fn player_cities_drop_religion(&self, p: PlayerId, r: ReligionType) -> bool {
        if self.player_is_crusade_host(p) {
            return false;
        }
        let d = self.d;
        let civ = self.player_get_civilization_type(p);
        let pair = |c: &str, religion: &str| civ == Some(d.t::<CivilizationType>(c)) && r == d.t::<ReligionType>(religion);
        pair("CIVILIZATION_INFERNAL", "RELIGION_THE_ORDER") || pair("CIVILIZATION_MERCURIANS", "RELIGION_THE_ASHEN_VEIL") || new_civs_2::is_scorched_host(self, p)
    }

    /// `cityDoTurn` -> `onCityDoTurn`: Citadel of Light, Hall of Mirrors, Eyes and Ears Network,
    /// Planar Gate, Infernal/Mercurian/Scorched Host religion purity, Shrine of Sirona, the Dragon's Horde.
    pub fn ev_city_do_turn(&mut self, c: CityId, _p: PlayerId) {
        let d = self.d;
        let plot = self.city_plot(c);
        // Python re-reads the player from the city: `iPlayer = pCity.getOwner()`.
        let p = self.cities[c].owner;

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_CITADEL_OF_LIGHT")] > 0 {
            self.ev_citadel_of_light(c, p);
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_HALL_OF_MIRRORS")] > 0 {
            self.ev_hall_of_mirrors(c, p);
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_EYES_AND_EARS_NETWORK")] > 0 {
            self.ev_eyes_and_ears_network(p);
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_PLANAR_GATE")] > 0 {
            self.ev_planar_gate(c, p, plot);
        }

        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        // (A crusade's Host has its target's civilization type, not its faith.)
        let civ = self.player_get_civilization_type(p).filter(|_| !self.player_is_crusade_host(p));
        if civ == Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL")) {
            if self.cities[c].has_religion[order] {
                self.city_set_has_religion(c, order, false, true, true);
            }
            if !self.cities[c].has_religion[veil] {
                self.city_set_has_religion(c, veil, true, true, true);
            }
        }

        if civ == Some(d.t::<CivilizationType>("CIVILIZATION_MERCURIANS")) && self.cities[c].has_religion[veil] {
            self.city_set_has_religion(c, veil, false, true, true);
        }

        // Card: The Falling of the Wings (docs/CARDS.md): Scorched Host cities purge every religion.
        new_civs_2::scorched_purge_city_religions(self, c);

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_SHRINE_OF_SIRONA")] > 0 {
            self.players[p].feat_accomplished[FeatType::FEAT_HEAL_UNIT_PER_TURN] = true;
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_THE_DRAGONS_HORDE")] > 0
            && self.player_is_barbarian(p) && self.soren_rand_num(100, "Bob") <= d.handicaps[self.handicap].lair_spawn_rate
        {
            let mut unit = d.t::<UnitType>("UNIT_DISCIPLE_OF_ACHERON");
            let team = self.players[p].team;
            if self.team_is_has_tech(team, Some(d.t::<TechType>("TECH_SORCERY"))) {
                unit = d.t::<UnitType>("UNIT_SON_OF_THE_INFERNO");
            }
            let (x, y) = self.map.xy(plot);
            self.player_init_unit(p, unit, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
        }

        // UI: CvAdvisorUtils.cityAdvise(pCity, iPlayer) (advisor popups for humans).
    }

    /// `cityBuildingUnit` -> `onCityBuildingUnit`: logging only.
    pub fn ev_city_building_unit(&mut self, _c: CityId, _unit: UnitType) {}

    /// `cityBuildingBuilding` -> `onCityBuildingBuilding`: logging only.
    pub fn ev_city_building_building(&mut self, _c: CityId, _building: BuildingType) {}

    /// `cityHurry` -> `onCityHurry`: does nothing.
    pub fn ev_city_hurry(&mut self, _c: CityId, _hurry: HurryType) {}

    /// `selectionGroupPushMission` -> `onSelectionGroupPushMission`: logging only.
    pub fn ev_selection_group_push_mission(&mut self, _g: GroupId, _mission: MissionType) {}

    /// `unitMove` -> `onUnitMove`: logging only.
    pub fn ev_unit_move(&mut self, _plot: PlotIdx, _u: UnitId, _old_plot: Option<PlotIdx>) {}

    /// `unitSetXY` -> `onUnitSetXY`: logging only.
    pub fn ev_unit_set_xy(&mut self, _plot: PlotIdx, _u: UnitId) {}

    /// `unitCreated` -> `onUnitCreated` (USE_ON_UNIT_CREATED_CALLBACK is enabled in FFH2):
    /// conquest mode for heroes, elementals and undead are strong with their tower. (FFH2 also put
    /// every Vampire on `UNITAI_FEASTING`.)
    pub fn ev_unit_created(&mut self, u: UnitId) {
        let d = self.d;
        let p = self.units[u].owner;

        // Conquest mode for heroes (`unit.startConquestMode()`).
        let unit_class = self.unit_get_unit_class_type(u);
        if unit_class == d.t::<UnitClassType>("UNITCLASS_DONAL") {
            self.units[u].ai_groupflag = GROUPFLAG_CONQUEST;
        }
        if unit_class == d.t::<UnitClassType>("UNITCLASS_DEMAGOG") {
            self.units[u].ai_groupflag = GROUPFLAG_CONQUEST;
        }
        if unit_class == d.t::<UnitClassType>("UNITCLASS_LOSHA") {
            self.units[u].ai_groupflag = GROUPFLAG_CONQUEST;
        }

        // Conquest mode for religion heroes.
        if self.players[p].conquest_mode {
            if let Some(favorite) = self.players[p].favorite_religion {
                let unit_class = Some(self.unit_get_unit_class_type(u));
                if unit_class == d.religions[favorite].religion_hero1 {
                    self.units[u].ai_groupflag = GROUPFLAG_CONQUEST;
                } else if unit_class == d.religions[favorite].religion_hero2 {
                    self.units[u].ai_groupflag = GROUPFLAG_CONQUEST;
                }
            }
        }

        // Mana unlocks domain choices. Extra nodes no longer grant a third sphere.
        let strong = d.t::<PromotionType>("PROMOTION_STRONG");
        if self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_ELEMENTAL")]
            && self.player_get_num_building(p, d.t::<BuildingType>("BUILDING_TOWER_OF_THE_ELEMENTS")) > 0
        {
            self.unit_set_has_promotion(u, strong, true);
        }

        if self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_UNDEAD")]
            && self.player_get_num_building(p, d.t::<BuildingType>("BUILDING_TOWER_OF_NECROMANCY")) > 0
        {
            self.unit_set_has_promotion(u, strong, true);
        }

        // Scenario: sf.onUnitCreated(unit).
    }

    /// `unitBuilt` -> `onUnitBuilt`: building effects on new units (Beast of Agares, Chancel of
    /// Guardians, Cave of Ancestors, golem workshops, Asylum, Acheron, Brewery, Demon's Altar,
    /// Warrens) and the advisor feats.
    pub fn ev_unit_built(&mut self, c: CityId, u: UnitId) {
        let d = self.d;
        if self.telemetry.on() {
            self.tel_built_unit(u);
        }
        // Card: The Patrian Awakening (docs/CARDS.md): the Patrians' casters start at level 3.
        crate::ffh::cards::new_civs::on_unit_built(self, c, u);
        // `pPlayer` is the unit's owner.
        let p = self.units[u].owner;
        let free_promotion_pick = self.units[u].free_promotion_pick;

        // AI: (Sephi) for AI players (not barbarians) the Python picks the UNITAI of new adepts
        // (UNITAI_TERRAFORMER up to a quota from the city count and Sorcery, else UNITAI_MAGE
        // or UNITAI_WARWIZARD by `AI_neededPermDefenseReserve`), Devouts and Priests of Leaves
        // (UNITAI_TERRAFORMER quotas): AI unit roles, left to the new AI (docs/PORTING.md).
        if !self.players[p].human && !self.player_is_barbarian(p) {
            self.ai_hook(p, AiHook::UnitBuilt(u));
        }

        let (x, y) = (self.cities[c].x, self.cities[c].y);

        if self.units[u].unit_type == d.t::<UnitType>("UNIT_BEAST_OF_AGARES") {
            if self.city_civilization_type(c) != d.t::<CivilizationType>("CIVILIZATION_INFERNAL") {
                let mut pop = self.cities[c].population - 4;
                if pop <= 1 {
                    pop = 1;
                }
                self.city_set_population(c, pop);
                self.city_set_occupation_timer(c, 4);
            }
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_CHANCEL_OF_GUARDIANS")] > 0
            && self.soren_rand_num(100, "Chancel of Guardians") < 20
        {
            self.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_DEFENSIVE"), true);
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_CAVE_OF_ANCESTORS")] > 0 {
            if self.unit_get_unit_combat_type(u) == Some(d.t::<UnitCombatType>("UNITCOMBAT_ADEPT")) {
                let mana = d.t::<BonusClassType>("BONUSCLASS_MANA");
                let mut i = 0;
                for bonus in d.bonuses.keys() {
                    if d.bonuses[bonus].bonus_class_type == Some(mana) && self.city_has_bonus(c, bonus) {
                        i += 1;
                    }
                }
                if i >= 1 {
                    self.unit_change_experience(u, i, -1, false, false, false);
                }
            }
        }

        if self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_GOLEM")] {
            const GOLEM_BUILDINGS: [(&str, &str); 3] = [
                ("BUILDING_BLASTING_WORKSHOP", "PROMOTION_FIRE2"),
                ("BUILDING_PALLENS_ENGINE", "PROMOTION_PERFECT_SIGHT"),
                ("BUILDING_ADULARIA_CHAMBER", "PROMOTION_HIDDEN"),
            ];
            for (building, promotion) in GOLEM_BUILDINGS {
                if self.cities[c].num_real_building[d.t::<BuildingType>(building)] > 0 {
                    self.unit_set_has_promotion(u, d.t::<PromotionType>(promotion), true);
                }
            }
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_ASYLUM")] > 0
            && self.unit_is_alive(u) && !is_world_unit_class(d, self.unit_get_unit_class_type(u)) && self.soren_rand_num(100, "Bob") <= 10
        {
            self.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_CRAZED"), true);
            self.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_ENRAGED"), true);
        }

        if self.units[u].unit_type == d.t::<UnitType>("UNIT_ACHERON") {
            self.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_HELD"), true);
            self.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_THE_DRAGONS_HORDE"), 1);
            let forest = d.t::<FeatureType>("FEATURE_FOREST");
            let jungle = d.t::<FeatureType>("FEATURE_JUNGLE");
            let flames = d.t::<FeatureType>("FEATURE_FLAMES");
            for xx in x - 1..x + 2 {
                for yy in y - 1..y + 2 {
                    // A NULL plot answers NO_FEATURE.
                    if let Some(plot) = self.map.plot_xy(xx, yy) {
                        let feature = self.map.plots[plot].feature_type;
                        if feature == Some(forest) || feature == Some(jungle) {
                            self.plot_set_feature_type(plot, Some(flames));
                        }
                    }
                }
            }
            // UI: cf.addPopup(TXT_KEY_POPUP_ACHERON_CREATION).
        }

        if self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_DWARF")]
            && self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_BREWERY")] > 0
        {
            self.unit_change_experience(u, 2, -1, false, false, false);
        }

        if self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_DEMON")]
            && self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_DEMONS_ALTAR")] > 0
        {
            self.unit_change_experience(u, 2, -1, false, false, false);
        }

        if self.units[u].free_promotion_pick < free_promotion_pick {
            let change = free_promotion_pick - self.units[u].free_promotion_pick;
            self.unit_change_free_promotion_pick(u, change);
        }

        if self.cities[c].num_real_building[d.t::<BuildingType>("BUILDING_WARRENS")] > 0 {
            let unit_type = self.units[u].unit_type;
            if warrens_copies(d, unit_type) {
                let new_unit = self.player_init_unit(p, unit_type, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
                // `CyCity::applyBuildEffects` forwards to `CvCity::addProductionExperience`.
                self.city_add_production_experience(c, new_unit, false);
            }
        }

        self.ev_unit_built_feats(c, u);
    }

    /// `unitKilled` -> `onUnitKilled` (unit still exists when called): Soul Forge production,
    /// Mokka's Cauldron, Manes and Angels rising, the Spirit Guide's experience, Acheron.
    pub fn ev_unit_killed(&mut self, u: UnitId, _attacker: Option<PlayerId>) {
        let d = self.d;
        let p = self.units[u].owner;

        // (Not in FFH2: a city guard's death, docs/SIEGES.md, makes no unit and feeds nothing.)
        if self.unit_is_alive(u) && !self.unit_is_immortal(u) && !self.unit_is_city_guard(u) {
            let (x, y) = (self.units[u].x, self.units[u].y);
            let soul_forge = d.t::<BuildingType>("BUILDING_SOUL_FORGE");
            for xx in x - 1..x + 2 {
                for yy in y - 1..y + 2 {
                    let Some(plot2) = self.map.plot_xy(xx, yy) else { continue };
                    if let Some(city) = self.map.plots[plot2].plot_city {
                        if self.cities[city].num_real_building[soul_forge] > 0 {
                            let production = self.units[u].experience + 10;
                            self.city_change_production(city, production);
                            let owner = self.cities[city].owner;
                            self.ev_msg(owner, "TXT_KEY_MESSAGE_SOUL_FORGE");
                        }
                    }
                }
            }

            if let Some(plot) = self.map.plot_xy(x, y) {
                if let Some(city) = self.map.plots[plot].plot_city {
                    if self.cities[city].num_real_building[d.t::<BuildingType>("BUILDING_MOKKAS_CAULDRON")] > 0
                        && self.cities[city].owner == self.units[u].owner
                    {
                        if let Some(unholy) = self.cf_get_unholy_version(u) {
                            let (cx, cy) = (self.cities[city].x, self.cities[city].y);
                            let new_unit = self.player_init_unit(p, unholy, cx, cy, None, Some(DirectionType::DIRECTION_SOUTH));
                            self.unit_set_has_promotion(new_unit, d.t::<PromotionType>("PROMOTION_DEMON"), true);
                            self.unit_set_damage(new_unit, 50, None);
                            self.unit_finish_moves(new_unit);
                            let turn = self.game_turn();
                            self.log.msg(turn, Some(p), || {
                                d.text.get("TXT_KEY_MESSAGE_MOKKAS_CAULDRON").replace("%s1_unit", d.text.name(&d.units[unholy].base.description))
                            });
                        }
                    }
                }
            }

            let religion = self.units[u].religion;
            let is_religion = |name: &str| religion == Some(d.t::<ReligionType>(name));
            if is_religion("RELIGION_COUNCIL_OF_ESUS")
                || is_religion("RELIGION_THE_ASHEN_VEIL")
                || is_religion("RELIGION_OCTOPUS_OVERLORDS")
                || self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_DEATH1")]
                || self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_ENTROPY1")]
            {
                let manes = d.t::<UnitType>("UNIT_MANES");
                let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
                let plot = self.unit_plot(u);
                self.cf_gift_unit(manes, infernal, 0, Some(plot), Some(p));
                let plot = self.unit_plot(u);
                self.cf_gift_unit(manes, infernal, 0, Some(plot), Some(p));
            }

            // (The Python tests the unit combat before the civilization; both are pure.)
            let mercurians = d.t::<CivilizationType>("CIVILIZATION_MERCURIANS");
            if is_religion("RELIGION_THE_EMPYREAN")
                || is_religion("RELIGION_THE_ORDER")
                || is_religion("RELIGION_RUNES_OF_KILMORPH")
                || (self.player_get_civilization_type(p) == Some(mercurians)
                    && !self.player_is_crusade_host(p)
                    && self.unit_get_unit_combat_type(u) != Some(d.t::<UnitCombatType>("UNITCOMBAT_ANIMAL")))
            {
                let angel = d.t::<UnitType>("UNIT_ANGEL");
                let (xp, plot) = (self.units[u].experience, self.unit_plot(u));
                self.cf_gift_unit(angel, mercurians, xp, Some(plot), Some(p));
            }

            if self.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_SPIRIT_GUIDE")] && self.units[u].experience > 0 {
                let mut candidates = Vec::new();
                for loop_unit in self.ev_unit_list(p) {
                    // (Changed from FFH2, docs/PORTING.md: never the dying unit itself, which a
                    // death without damage leaves in the list.)
                    if loop_unit != u
                        && self.unit_is_alive(loop_unit)
                        && !self.unit_is_only_defensive(loop_unit)
                        && !self.units[loop_unit].death_delay
                    {
                        candidates.push(loop_unit);
                    }
                }
                if !candidates.is_empty() {
                    let roll = self.soren_rand_num(candidates.len() as i32, "Spirit Guide");
                    let target = candidates[py_list_index(roll, candidates.len())];
                    let xp = py_div(self.units[u].experience, 2);
                    self.unit_change_experience(target, xp, -1, false, false, false);
                    self.unit_change_experience(u, xp * -1, -1, false, false, false);
                    self.ev_msg(p, "TXT_KEY_MESSAGE_SPIRIT_GUIDE");
                }
            }
        }

        if self.units[u].unit_type == d.t::<UnitType>("UNIT_ACHERON") {
            self.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_HELD"), false);
        }

        // Scenario: sf.onUnitKilled(unit, iAttacker). `CvUtil.pyPrint` of the kill (logging).
    }

    /// `unitLost` -> `onUnitLost`: logging only in the Python. This game's: golems lose the
    /// Empower a Barnaxus who is gone gave them.
    pub fn ev_unit_lost(&mut self, u: UnitId) {
        self.cf_barnaxus_lost(u);
    }

    /// `unitPromoted` -> `onUnitPromoted`: logging only.
    pub fn ev_unit_promoted(&mut self, _u: UnitId, _promotion: PromotionType) {}

    /// `unitPillage` -> `onUnitPillage`: the Scorched Host ignites Flames on pillaged tiles.
    pub fn ev_unit_pillage(&mut self, u: UnitId, _improvement: Option<ImprovementType>, _route: Option<RouteType>, _p: PlayerId) {
        new_civs_2::scorched_on_pillage(self, u);
    }

    /// `unitSpreadReligionAttempt` -> `onUnitSpreadReligionAttempt`: does nothing.
    pub fn ev_unit_spread_religion_attempt(&mut self, _u: UnitId, _religion: ReligionType, _success: bool) {}

    /// `unitGifted` -> `onUnitGifted`: does nothing.
    pub fn ev_unit_gifted(&mut self, _u: UnitId, _gifting_player: PlayerId, _plot: PlotIdx) {}

    /// `unitBuildImprovement` -> `onUnitBuildImprovement`: does nothing.
    pub fn ev_unit_build_improvement(&mut self, _u: UnitId, _build: BuildType, _finished: bool) {}

    /// `goodyReceived` -> `onGoodyReceived`: logging only.
    pub fn ev_goody_received(&mut self, _p: PlayerId, _plot: PlotIdx, _u: Option<UnitId>, _goody: GoodyType) {}

    /// `greatPersonBorn` -> `onGreatPersonBorn`: logging only.
    pub fn ev_great_person_born(&mut self, _u: UnitId, _p: PlayerId, _c: Option<CityId>) {}

    /// `buildingBuilt` -> `onBuildingBuilt`: FfH wonder effects (Infernal Grimoire, the Altar of
    /// the Luonnotar stages, Mercurian Gate, Tower of the Elements, Tower of Necromancy, Temple
    /// of the Hand, Grand Menagerie trophy) and the advisor feats.
    pub fn ev_building_built(&mut self, c: CityId, building: BuildingType) {
        let d = self.d;
        if self.telemetry.on() {
            self.tel_built_building(c, building);
        }
        let player = self.cities[c].owner;
        let plot = self.city_plot(c);
        // The Armageddon ending (docs/ARMAGEDDON_ENDING.md): the Tower of Mastery and the final
        // Altar of the Luonnotar raise the counter and make their city a lifeboat.
        self.armageddon_building_built(c, building);
        let is = |name: &str| building == d.t::<BuildingType>(name);

        // UI: wonder movie popup for the active player.

        // Card: the Second Sky (docs/CARDS.md, `reveals_sites`).
        if d.buildings[building].reveals_sites {
            let team = self.players[player].team;
            crate::ffh::cards::world_spells_2::team_reveal_sites(self, team);
        }

        if is("BUILDING_INFERNAL_GRIMOIRE") && self.soren_rand_num(100, "Bob") < INFERNAL_GRIMOIRE_BALOR_PERCENT {
            if let Some(plot2) = self.cf_find_clear_plot(None, plot) {
                let barbarian = self.barbarian_player();
                let (x2, y2) = self.map.xy(plot2);
                let balor = d.t::<UnitType>("UNIT_BALOR");
                self.player_init_unit(barbarian, balor, x2, y2, None, Some(DirectionType::DIRECTION_NORTH));
                self.ev_msg(player, "TXT_KEY_MESSAGE_INFERNAL_GRIMOIRE_BALOR");
                // UI: popup TXT_KEY_POPUP_INFERNAL_GRIMOIRE_BALOR for the active player.
            }
        }

        // Each altar stage replaces the previous one.
        const ALTAR_STAGES: [(&str, &str); 2] = [
            ("BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL", "BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED"),
            ("BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED", "BUILDING_ALTAR_OF_THE_LUONNOTAR"),
        ];
        for (stage, previous) in ALTAR_STAGES {
            if is(stage) {
                self.city_set_num_real_building(c, d.t::<BuildingType>(previous), 0);
            }
        }

        if is("BUILDING_MERCURIAN_GATE") {
            self.ev_mercurian_gate(player, plot);
        }

        if is("BUILDING_TOWER_OF_THE_ELEMENTS") {
            // One guardian of each element, Held in the city (FFH2: one of the four at random;
            // docs/PORTING.md, "The lifeboat wonders are within reach").
            let (x, y) = (self.cities[c].x, self.cities[c].y);
            for name in TOWER_OF_THE_ELEMENTS_GUARDIANS {
                let new_unit = self.player_init_unit(player, d.t::<UnitType>(name), x, y, None, Some(DirectionType::DIRECTION_SOUTH));
                self.unit_set_has_promotion(new_unit, d.t::<PromotionType>("PROMOTION_HELD"), true);
            }
            self.ev_msg(player, "TXT_KEY_MESSAGE_TOWER_OF_THE_ELEMENTS_SPAWN");
            let elemental = d.t::<PromotionType>("PROMOTION_ELEMENTAL");
            let strong = d.t::<PromotionType>("PROMOTION_STRONG");
            for unit in self.ev_unit_list(player) {
                if self.units[unit].has_promotion[elemental] {
                    self.unit_set_has_promotion(unit, strong, true);
                }
            }
        }

        if is("BUILDING_TOWER_OF_NECROMANCY") {
            let undead = d.t::<PromotionType>("PROMOTION_UNDEAD");
            let strong = d.t::<PromotionType>("PROMOTION_STRONG");
            for unit in self.ev_unit_list(player) {
                if self.units[unit].has_promotion[undead] {
                    self.unit_set_has_promotion(unit, strong, true);
                }
            }
        }

        if is("BUILDING_TEMPLE_OF_THE_HAND") {
            let snow = d.t::<TerrainType>("TERRAIN_SNOW");
            let flames = d.t::<FeatureType>("FEATURE_FLAMES");
            let flood_plains = d.t::<FeatureType>("FEATURE_FLOOD_PLAINS");
            let forest = d.t::<FeatureType>("FEATURE_FOREST");
            let jungle = d.t::<FeatureType>("FEATURE_JUNGLE");
            let scrub = d.t::<FeatureType>("FEATURE_SCRUB");
            let smoke = d.t::<ImprovementType>("IMPROVEMENT_SMOKE");
            let (x, y) = (self.cities[c].x, self.cities[c].y);
            for xx in x - 2..x + 3 {
                for yy in y - 2..y + 3 {
                    let Some(loop_plot) = self.map.plot_xy(xx, yy) else { continue };
                    if !self.plot_is_water(loop_plot) {
                        // Changed from FFH2 (docs/PORTING.md): the snow is for good. A temporary
                        // terrain would come back when its timer ends.
                        self.map.plots[loop_plot].real_terrain_type = None;
                        self.map.plots[loop_plot].temp_terrain_timer = 0;
                        self.plot_set_terrain_type(loop_plot, snow, true);
                        if self.map.plots[loop_plot].improvement_type == Some(smoke) {
                            self.plot_set_improvement_type(loop_plot, None);
                        }
                        // Read once; every test below sees the feature from before the changes.
                        let feature = self.map.plots[loop_plot].feature_type;
                        if feature == Some(forest) {
                            self.plot_set_feature_type(loop_plot, Some(forest));
                        }
                        if feature == Some(jungle) {
                            self.plot_set_feature_type(loop_plot, Some(forest));
                        }
                        if feature == Some(flames) {
                            self.plot_set_feature_type(loop_plot, None);
                        }
                        if feature == Some(flood_plains) {
                            self.plot_set_feature_type(loop_plot, None);
                        }
                        if feature == Some(scrub) {
                            self.plot_set_feature_type(loop_plot, None);
                        }
                    }
                }
            }
            // UI: EFFECT_SNOWFALL.
        }

        if is("BUILDING_GRAND_MENAGERIE") && self.players[player].human {
            // Not a scenario.
            let trophy = "TROPHY_FEAT_GRAND_MENAGERIE";
            if !self.is_has_trophy(trophy) {
                self.change_trophy_value(trophy, 1);
            }
        }

        self.ev_building_built_feats(c, building);
    }

    /// `projectBuilt` -> `onProjectBuilt`: the FfH rituals (Bane Divine, Genesis, Glory
    /// Everlasting, Rites of Oghma, Nature's Revolt, Blood of the Phoenix, Purge the Unfaithful,
    /// Birthright Regained, Samhain, The White Hand, The Deepening, Stir from Slumber, The Draw,
    /// Ascension, Pact of the Nilhorn).
    pub fn ev_project_built(&mut self, c: CityId, project: ProjectType) {
        let d = self.d;
        if self.telemetry.on() {
            self.tel_built_project(c, project);
        }
        let p = self.cities[c].owner;
        let is = |name: &str| project == d.t::<ProjectType>(name);
        let (x, y) = (self.cities[c].x, self.cities[c].y);

        // UI: wonder movie popup for the active player.

        // Cards: the Weather Engine, the Tidecall of Danalin, the Pillar of Dawn (docs/CARDS.md):
        // a ritual's charge, the Pillar's healing.
        crate::ffh::cards::world_spells_2::project_built(self, c, project);
        // World rituals (docs/CARDS.md): the count, the charge, the news.
        crate::ffh::world_rituals::project_built(self, c, project);
        // The world rituals that act at completion (The Tithe, Upgrade).
        crate::ffh::world_ritual_spells::project_built(self, c, project);

        if is("PROJECT_BANE_DIVINE") {
            let disciple = d.t::<UnitCombatType>("UNITCOMBAT_DISCIPLE");
            for loop_player in self.player_ids() {
                if self.players[loop_player].alive {
                    for unit in self.ev_unit_list(loop_player) {
                        if self.units.contains(unit) && self.unit_get_unit_combat_type(unit) == Some(disciple) {
                            self.unit_kill(unit, false, Some(p));
                        }
                    }
                }
            }
        }

        if is("PROJECT_GENESIS") {
            self.cf_genesis(p);
        }

        if is("PROJECT_GLORY_EVERLASTING") {
            let demon = d.t::<PromotionType>("PROMOTION_DEMON");
            let undead = d.t::<PromotionType>("PROMOTION_UNDEAD");
            for loop_player in self.player_ids() {
                if self.players[loop_player].alive {
                    for unit in self.ev_unit_list(loop_player) {
                        if self.units.contains(unit)
                            && (self.units[unit].has_promotion[demon] || self.units[unit].has_promotion[undead])
                        {
                            self.unit_kill(unit, false, Some(p));
                        }
                    }
                }
            }
        }

        if is("PROJECT_RITES_OF_OGHMA") {
            let mut i = 7;
            let world_size = self.setup.world_size;
            if world_size == d.t::<WorldSizeType>("WORLDSIZE_DUEL") {
                i -= 3;
            }
            if world_size == d.t::<WorldSizeType>("WORLDSIZE_TINY") {
                i -= 2;
            }
            if world_size == d.t::<WorldSizeType>("WORLDSIZE_SMALL") {
                i -= 1;
            }
            if world_size == d.t::<WorldSizeType>("WORLDSIZE_LARGE") {
                i += 1;
            }
            if world_size == d.t::<WorldSizeType>("WORLDSIZE_HUGE") {
                i += 3;
            }
            self.cf_add_bonus(d.t::<BonusType>("BONUS_MANA"), i);
        }

        if is("PROJECT_NATURES_REVOLT") {
            self.ev_natures_revolt();
        }

        if is("PROJECT_BLOOD_OF_THE_PHOENIX") {
            let immortal = d.t::<PromotionType>("PROMOTION_IMMORTAL");
            for unit in self.ev_unit_list(p) {
                // (A city guard is never reborn: `unit_kill_as`.)
                if self.unit_is_alive(unit) && !self.unit_is_city_guard(unit) {
                    self.unit_set_has_promotion(unit, immortal, true);
                }
            }
        }

        if is("PROJECT_PURGE_THE_UNFAITHFUL") {
            self.ev_purge_the_unfaithful(p, c);
        }

        // This game's (docs/CARDS.md, "World rituals"): FFH2 let the world spell be cast again;
        // here the world ritual's cost loses one doubling.
        if is("PROJECT_BIRTHRIGHT_REGAINED") {
            self.players[p].world_ritual_refunds += 1;
        }

        if is("PROJECT_SAMHAIN") {
            for city in self.ev_city_list(p) {
                // (The completing city's turn, whose growth and production are done, uses one.)
                self.city_change_happiness_timer(city, if city == c { 21 } else { 20 });
            }
            let count = self.count_civ_players_alive() + self.handicap.i() - 5;
            for _ in 0..count {
                self.cf_add_unit(d.t::<UnitType>("UNIT_FROSTLING"));
                self.cf_add_unit(d.t::<UnitType>("UNIT_FROSTLING"));
                self.cf_add_unit(d.t::<UnitType>("UNIT_FROSTLING_ARCHER"));
                self.cf_add_unit(d.t::<UnitType>("UNIT_FROSTLING_WOLF_RIDER"));
            }
            self.cf_add_unit(d.t::<UnitType>("UNIT_MOKKA"));
        }

        if is("PROJECT_THE_WHITE_HAND") {
            let priest = d.t::<UnitType>("UNIT_PRIEST_OF_WINTER");
            for name in ["Dumannios", "Riuros", "Anagantios"] {
                let new_unit = self.player_init_unit(p, priest, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
                self.units[new_unit].sex = crate::unit::UnitSex::Unspecified;
                self.unit_set_name(new_unit, name.to_string());
            }
        }

        if is("PROJECT_THE_DEEPENING") {
            self.ev_the_deepening();
        }

        if is("PROJECT_STIR_FROM_SLUMBER") {
            let drifa = d.t::<UnitType>("UNIT_DRIFA");
            self.player_init_unit(p, drifa, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
        }

        if is("PROJECT_THE_DRAW") {
            self.ev_the_draw(p);
        }

        if is("PROJECT_ASCENSION") {
            self.ev_ascension(p, x, y);
        }

        if is("PROJECT_PACT_OF_THE_NILHORN") {
            let giant = d.t::<UnitType>("UNIT_HILL_GIANT");
            let hidden_nationality = d.t::<PromotionType>("PROMOTION_HIDDEN_NATIONALITY");
            for name in ["Larry", "Curly", "Moe"] {
                let new_unit = self.player_init_unit(p, giant, x, y, None, Some(DirectionType::DIRECTION_NORTH));
                self.unit_set_has_promotion(new_unit, hidden_nationality, true);
                self.units[new_unit].sex = crate::unit::UnitSex::Unspecified;
                self.unit_set_name(new_unit, name.to_string());
            }
        }
    }

    /// `techAcquired` -> `onTechAcquired` (`p` may be None): conquest mode (Better AI) for
    /// civilizations and leaders reaching their key tech, religion disciples for religion
    /// techs, and Hyborem's arrival with the first Infernal Pact.
    pub fn ev_tech_acquired(&mut self, tech: TechType, _team: TeamId, p: Option<PlayerId>, _announce: bool) {
        let d = self.d;
        // UI: tech splash screen for the active player.

        if let Some(player) = p.filter(|&player| player != self.barbarian_player()) {
            self.ev_tech_conquest_mode(player, tech);

            if let Some((religion, unit)) = religion_tech_gift(d, tech) {
                if Some(religion) == self.players[player].favorite_religion {
                    // A NULL capital (CyCity) ignores `setHasReligion`.
                    if let Some(capital) = self.player_get_capital_city(player) {
                        self.city_set_has_religion(capital, religion, true, true, true);
                    }
                }
                // (Python's `giftUnit` gave one to every player of the learner's civilization.)
                if self.is_religion_founded(religion) && self.players[player].alive && self.players[player].num_cities() > 0 {
                    self.gift_unit_in_a_city(player, unit, 0);
                }
            }
        }

        let infernal_pact = d.t::<TechType>("TECH_INFERNAL_PACT");
        if tech == infernal_pact {
            if let Some(player) = p {
                let mut count = 0;
                for loop_team in self.team_ids() {
                    if self.team_is_has_tech(loop_team, Some(infernal_pact)) {
                        count += 1;
                    }
                }
                // This game's rule: Hyborem comes once. If the Infernals have ever been in the
                // game (the Armageddon counter's at 75, a card's), the Pact brings no second.
                if count == 1 && !self.infernals_ever() {
                    self.ev_infernal_pact(player);
                }
            }
        }

        // Scenario: sf.onTechAcquired(..).
    }

    /// `techSelected` -> `onTechSelected`: logging only.
    pub fn ev_tech_selected(&mut self, _tech: TechType, _p: PlayerId) {}

    /// `religionFounded` -> `onReligionFounded`: religion movie popup (UI) and scenario hook only.
    pub fn ev_religion_founded(&mut self, _religion: ReligionType, _p: PlayerId) {}

    /// `religionSpread` -> `onReligionSpread`: the Order spawns a Crusader (with Fanaticism) or a
    /// Disciple when it spreads to a city of an Order player.
    pub fn ev_religion_spread(&mut self, religion: ReligionType, p: PlayerId, c: CityId) {
        let d = self.d;
        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        if religion == order && self.game_turn() != self.start_turn {
            if self.player_get_state_religion(p) == Some(order) && self.cities[c].occupation_timer <= 0
                && self.soren_rand_num(100, "Order Spawn") < d.defines.order_spawn_chance
            {
                let team = self.players[p].team;
                let unit = if self.team_is_has_tech(team, Some(d.t::<TechType>("TECH_FANATICISM"))) {
                    self.ev_msg(p, "TXT_KEY_MESSAGE_ORDER_SPAWN_CRUSADER");
                    d.t::<UnitType>("UNIT_CRUSADER")
                } else {
                    self.ev_msg(p, "TXT_KEY_MESSAGE_ORDER_SPAWN_ACOLYTE");
                    d.t::<UnitType>("UNIT_DISCIPLE_THE_ORDER")
                };
                let (x, y) = (self.cities[c].x, self.cities[c].y);
                self.player_init_unit(p, unit, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
            }
        }
    }

    /// `religionRemove` -> `onReligionRemove`: logging only.
    pub fn ev_religion_remove(&mut self, _religion: ReligionType, _p: PlayerId, _c: CityId) {}

    /// `corporationFounded` -> `onCorporationFounded`: logging only.
    pub fn ev_corporation_founded(&mut self, _corp: CorporationType, _p: PlayerId) {}

    /// `corporationSpread` -> `onCorporationSpread`: logging only.
    pub fn ev_corporation_spread(&mut self, _corp: CorporationType, _p: PlayerId, _c: CityId) {}

    /// `corporationRemove` -> `onCorporationRemove`: logging only.
    pub fn ev_corporation_remove(&mut self, _corp: CorporationType, _p: PlayerId, _c: CityId) {}

    /// `goldenAge` -> `onGoldenAge`: logging only.
    pub fn ev_golden_age(&mut self, _p: PlayerId) {}

    /// `endGoldenAge` -> `onEndGoldenAge`: logging only.
    pub fn ev_end_golden_age(&mut self, _p: PlayerId) {}

    /// `changeWar` -> `onChangeWar`: logging only.
    pub fn ev_change_war(&mut self, _war: bool, _team: TeamId, _other: TeamId) {
        // Not in Python: a world ritual aimed at a rival ends with the war (The Tithe).
        crate::ffh::world_ritual_spells::check(self, None);
    }

    /// `setPlayerAlive` -> `onSetPlayerAlive`: a dying good player raises the Armageddon counter
    /// by 5, a dying evil player lowers it by 5 (from game year 5 on).
    pub fn ev_set_player_alive(&mut self, p: PlayerId, alive: bool) {
        let d = self.d;
        // Not in Python: a world ritual aimed at a dead rival ends (The Tithe).
        if !alive {
            crate::ffh::world_ritual_spells::check(self, None);
        }
        // `CvUtil.pyPrint` of the new alive status (logging).
        if !alive && self.game_turn_year() >= 5 {
            if self.players[p].alignment == Some(d.t::<AlignmentType>("ALIGNMENT_GOOD")) {
                self.change_global_counter(5);
            }
            if self.players[p].alignment == Some(d.t::<AlignmentType>("ALIGNMENT_EVIL")) {
                self.change_global_counter(-5);
            }
            // Scenario: sf.playerDefeated(pPlayer); otherwise the leader's defeat popup (UI).
        }
    }

    /// `playerChangeStateReligion` -> `onPlayerChangeStateReligion`: does nothing.
    pub fn ev_player_change_state_religion(&mut self, _p: PlayerId, _new: Option<ReligionType>, _old: Option<ReligionType>) {}

    /// `playerGoldTrade` -> `onPlayerGoldTrade`: does nothing.
    pub fn ev_player_gold_trade(&mut self, _from: PlayerId, _to: PlayerId, _amount: i32) {}

    /// `victory` -> `onVictory`: victory trophies for the winning team's human players.
    pub fn ev_victory(&mut self, winner: TeamId, victory: VictoryType) {
        let d = self.d;
        // Python: `if iVictory >= 0 and iVictory < gc.getNumVictoryInfos()` (always true here).
        for p in self.player_ids() {
            if self.players[p].alive && self.players[p].human && self.players[p].team == winner {
                // Not a scenario (sf.onVictory otherwise).
                let civ = self.player_get_civilization_type(p);
                for (civ_name, trophy) in VICTORY_CIV_TROPHIES {
                    if civ == Some(d.t::<CivilizationType>(civ_name)) {
                        self.change_trophy_value(trophy, 1);
                    }
                }
                for (victory_name, trophy) in VICTORY_TYPE_TROPHIES {
                    if victory == d.t::<VictoryType>(victory_name) {
                        self.change_trophy_value(trophy, 1);
                    }
                }
                if self.is_option(GameOptionType::GAMEOPTION_BARBARIAN_WORLD) {
                    self.change_trophy_value("TROPHY_VICTORY_BARBARIAN_WORLD", 1);
                }
                if self.is_option(GameOptionType::GAMEOPTION_CHALLENGE_CUT_LOSERS) {
                    self.change_trophy_value("TROPHY_VICTORY_FINAL_FIVE", 1);
                }
                if self.is_option(GameOptionType::GAMEOPTION_CHALLENGE_HIGH_TO_LOW) {
                    self.change_trophy_value("TROPHY_VICTORY_HIGH_TO_LOW", 1);
                }
                if self.is_option(GameOptionType::GAMEOPTION_CHALLENGE_INCREASING_DIFFICULTY) {
                    self.change_trophy_value("TROPHY_VICTORY_INCREASING_DIFFICULTY", 1);
                }
            }
        }
        // `CvUtil.pyPrint` of the victory (logging).
    }

    /// `vassalState` -> `onVassalState`: logging only.
    pub fn ev_vassal_state(&mut self, _master: TeamId, _vassal: TeamId, _is_vassal: bool) {}

    // ---------------------------------------------------------------------------------------
    // Parts of the handlers above, split out for readability (same order of effects)
    // ---------------------------------------------------------------------------------------

    /// onTechAcquired (Sephi, Better AI): `pPlayer.startConquestMode()` when a civilization or
    /// leader learns its key tech.
    fn ev_tech_conquest_mode(&mut self, p: PlayerId, tech: TechType) {
        let d = self.d;
        let civ = self.player_get_civilization_type(p);
        let leader = self.player_get_leader_type(p);
        let is_civ = |name: &str| civ == Some(d.t::<CivilizationType>(name));
        let is_leader = |name: &str| leader == Some(d.t::<LeaderHeadType>(name));
        let is_tech = |name: &str| tech == d.t::<TechType>(name);
        let mut start = false;

        if is_civ("CIVILIZATION_AMURITES") && is_tech("TECH_BOWYERS") {
            start = true;
        }
        if is_leader("LEADER_PERPENTACH") && is_tech("TECH_CONSTRUCTION") {
            start = true;
        }
        if is_leader("LEADER_KEELYN") && is_tech("TECH_IRON_WORKING") {
            start = true;
        }
        if is_civ("CIVILIZATION_BALSERAPHS") && is_tech("TECH_IRON_WORKING") {
            start = true;
        }
        if is_civ("CIVILIZATION_BANNOR") && is_tech("TECH_FANATICISM") {
            start = true;
        }
        // Alexis still starts with Moroi. Other Calabim wait for both Vampire prerequisites.
        if is_leader("LEADER_ALEXIS") {
            if is_tech("TECH_BRONZE_WORKING") {
                start = true;
            }
        } else if is_civ("CIVILIZATION_CALABIM") {
            let bronze = d.t::<TechType>("TECH_BRONZE_WORKING");
            let law = d.t::<TechType>("TECH_CODE_OF_LAWS");
            let team = self.players[p].team;
            if (tech == bronze && self.team_is_has_tech(team, Some(law))) || (tech == law && self.team_is_has_tech(team, Some(bronze))) {
                start = true;
            }
        }
        if is_civ("CIVILIZATION_CLAN_OF_EMBERS") && is_tech("TECH_MASONRY") {
            start = true;
        }
        if is_civ("CIVILIZATION_DOVIELLO") && is_tech("TECH_FESTIVALS") {
            start = true;
        }
        if is_civ("CIVILIZATION_ELOHIM") && is_tech("TECH_PRIESTHOOD") {
            start = true;
        }
        if is_civ("CIVILIZATION_GRIGORI") && is_tech("TECH_MEDICINE") {
            start = true;
        }
        if is_leader("LEADER_TASUNKE") {
            if is_tech("TECH_HORSEBACK_RIDING") {
                start = true;
            }
        } else if is_leader("LEADER_RHOANNA") && is_tech("TECH_STIRRUPS") {
            start = true;
        }
        const CIV_TECHS: [(&str, &str); 13] = [
            ("CIVILIZATION_HIPPUS", "TECH_STIRRUPS"),
            ("CIVILIZATION_ILLIANS", "TECH_IRON_WORKING"),
            ("CIVILIZATION_INFERNAL", "TECH_IRON_WORKING"),
            ("CIVILIZATION_KHAZAD", "TECH_IRON_WORKING"),
            ("CIVILIZATION_KURIOTATES", "TECH_STIRRUPS"),
            ("CIVILIZATION_LANUN", "TECH_IRON_WORKING"),
            ("CIVILIZATION_LJOSALFAR", "TECH_SORCERY"),
            ("CIVILIZATION_LUCHUIRP", "TECH_SORCERY"),
            ("CIVILIZATION_MALAKIM", "TECH_PRIESTHOOD"),
            ("CIVILIZATION_MERCURIANS", "TECH_IRON_WORKING"),
            ("CIVILIZATION_SHEAIM", "TECH_BRONZE_WORKING"),
            ("CIVILIZATION_SIDAR", "TECH_POISONS"),
            ("CIVILIZATION_SVARTALFAR", "TECH_SORCERY"),
        ];
        for (civ_name, tech_name) in CIV_TECHS {
            if is_civ(civ_name) && is_tech(tech_name) {
                start = true;
            }
        }

        if start {
            // `CvPlayer::startConquestMode`: `m_bConquestMode = true`.
            self.players[p].conquest_mode = true;
        }
    }

    /// onTechAcquired, first Infernal Pact: Hyborem's Infernals appear on the best empty land
    /// plot (random 0..500, plus area size, unowned area tiles, unowned plot and the founder's
    /// territory), of those where a city can stand (`world::free_site`, as the arrival at 75; of
    /// all only when there is none), share the founder's techs and wars, make peace with the barbarians.
    fn ev_infernal_pact(&mut self, p: PlayerId) {
        let mut plots: Vec<PlotIdx> = self.map.plot_ids().filter(|&q| crate::ffh::cards::world::free_site(self, q, None)).collect();
        if plots.is_empty() {
            let open = |q: PlotIdx| {
                !self.plot_is_water(q) && self.map.plots[q].units.is_empty() && self.map.plots[q].plot_city.is_none() && !self.plot_is_impassable(q)
            };
            plots = self.map.plot_ids().filter(|&q| open(q)).collect();
        }
        let mut best_plot = None;
        let mut best_value = -1;
        for plot in plots {
            let mut value = self.soren_rand_num(500, "Place Hyborem");
            value += self.ev_plot_area_num_tiles(plot) * 2;
            value += self.ev_plot_area_num_unowned_tiles(plot) * 10;
            if !self.plot_is_owned(plot) {
                value += 500;
            }
            if self.map.plots[plot].owner == Some(p) {
                value += 200;
            }
            if value > best_value {
                best_value = value;
                best_plot = Some(plot);
            }
        }

        let Some(best_plot) = best_plot else { return };
        self.infernals_arrive(Some(p), best_plot, true);
    }

    /// The Infernals arrive at `plot`, beside `patron` (the Infernal Pact's founder), as a new player (`add_player_advanced`), which
    /// this returns: Hyborem's civilization, which knows the patron's techs (not its cards:
    /// docs/CARDS.md), makes peace with the barbarians, joins the patron's wars and has +4
    /// attitude toward it, with Hyborem and his host. By the Pact (`pact`) they are played by the
    /// patron's controller and a human patron is offered control of them; otherwise by the new
    /// slot's own (the AI's).
    ///
    /// With no patron (docs/ARMAGEDDON_ENDING.md: Hyborem summoned by the counter) they know the
    /// world's techs (`world_techs`), join no war and are the AI's.
    pub fn infernals_arrive(&mut self, patron: Option<PlayerId>, plot: PlotIdx, pact: bool) -> PlayerId {
        let d = self.d;
        let best_plot = plot;
        let infernal_player = self.infernals_new_player(patron, pact);

        let (x, y) = self.map.xy(best_plot);
        let north = Some(DirectionType::DIRECTION_NORTH);
        let promotion = |name: &str| d.t::<PromotionType>(name);
        let units: [(&str, &[&str]); 12] = [
            ("UNIT_HYBOREM", &["PROMOTION_IMMORTAL"]),
            ("UNIT_LONGBOWMAN", &["PROMOTION_MOBILITY1"]),
            ("UNIT_LONGBOWMAN", &["PROMOTION_MOBILITY1"]),
            ("UNIT_CHAMPION", &["PROMOTION_IRON_WEAPONS", "PROMOTION_MOBILITY1"]),
            ("UNIT_CHAMPION", &["PROMOTION_IRON_WEAPONS", "PROMOTION_MOBILITY1"]),
            ("UNIT_WORKER", &["PROMOTION_DEMON"]),
            ("UNIT_IMP", &["PROMOTION_MOBILITY1"]),
            ("UNIT_MANES", &[]),
            ("UNIT_MANES", &[]),
            ("UNIT_MANES", &[]),
            ("UNIT_SETTLER", &["PROMOTION_STARTING_SETTLER", "PROMOTION_DEMON"]),
            ("UNIT_SETTLER", &["PROMOTION_STARTING_SETTLER", "PROMOTION_DEMON"]),
        ];
        for (i, (unit, promotions)) in units.into_iter().enumerate() {
            let new_unit = self.player_init_unit(infernal_player, d.t::<UnitType>(unit), x, y, None, north);
            for &name in promotions {
                self.unit_set_has_promotion(new_unit, promotion(name), true);
            }
            if i == 0 {
                // Hyborem: `newUnit1.setHasCasted(true)` (field).
                self.units[new_unit].has_casted = true;
            }
        }
        // `if gc.getPlayer(iPlayer).isHuman()`: the TXT_KEY_POPUP_CONTROL_INFERNAL popup, whose
        // `reassignPlayer` callback moves the human to the Infernals on "yes" (button 0).
        if let (true, Some(p)) = (pact, patron) {
            self.ev_offer_control(p, infernal_player);
        }
        infernal_player
    }

    /// The Infernals' new player, as they arrive ([`Self::infernals_arrive`]; also Carcosa's
    /// holder when no Infernals live, docs/ARMAGEDDON_ENDING.md): it knows its patron's techs, or
    /// the world's with no patron; makes peace with the barbarians; joins its patron's wars.
    pub fn infernals_new_player(&mut self, patron: Option<PlayerId>, pact: bool) -> PlayerId {
        let d = self.d;
        let world_techs = if patron.is_none() { crate::ffh::cards::world::world_techs(self) } else { Vec::new() };
        let hyborem = d.t::<LeaderHeadType>("LEADER_HYBOREM");
        let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
        let infernal_player = self.add_player_advanced(None, hyborem, infernal);
        if let (true, Some(p)) = (pact, patron) {
            // The new civilization is played by its creator's controller (one AI per side in head-to-head games; the same controller otherwise).
            self.controllers[infernal_player] = self.controllers[p].clone();
        }
        let founder_team = patron.map(|p| self.players[p].team);
        let infernal_team = self.players[infernal_player].team;
        for tech in d.techs.keys() {
            // Not in FFH2: a card stays its discoverer's (docs/CARDS.md).
            let known = match founder_team {
                Some(ft) => self.team_is_has_tech(ft, Some(tech)) && d.techs[tech].card.is_none(),
                None => world_techs.contains(&tech),
            };
            if known {
                self.team_set_has_tech(infernal_team, tech, true, Some(infernal_player), true, false);
            }
        }
        // Not in FFH2: whoever brings them, they know Guilds, whose unlimited specialists suit a
        // civilization that needs no food.
        self.team_set_has_tech(infernal_team, d.t::<TechType>("TECH_GUILDS"), true, Some(infernal_player), true, false);
        // Python quirk: `eFounderTeam.signOpenBorders(iFounderTeam)` and
        // `eInfernalTeam.signOpenBorders(iInfernalTeam)` sign with their own team, which
        // `CvTeam::signOpenBorders` ignores (`getID() != eTeam` test), so nothing is signed.
        let barbarian_team = self.players[self.barbarian_player()].team;
        self.team_make_peace(infernal_team, barbarian_team, true);
        for loop_team in self.team_ids() {
            if loop_team != barbarian_team
                && self.team_is_alive(loop_team)
                && founder_team.is_some_and(|ft| self.teams[ft].at_war[loop_team])
            {
                self.team_declare_war(infernal_team, loop_team, false, Some(WarPlanType::WARPLAN_LIMITED));
            }
        }
        if let Some(p) = patron {
            self.players[infernal_player].ai_attitude_extra[p] += 4;
        }
        // Card: The Falling of the Wings (docs/CARDS.md): -6 attitude between the Infernals and
        // the Scorched Host, when it is in play.
        new_civs_2::scorched_diplomacy(self, infernal_player);
        infernal_player
    }

    /// The human-only "take control" popup of the Infernal Pact and the Mercurian Gate
    /// (BUTTONPOPUP_PYTHON with `CvScreensInterface.reassignPlayer`): on "yes" (the controller's
    /// `take_control`), `reassignPlayerAdvanced(player, new, -1)`. C++ moves the human when the
    /// popup is answered; here at once, at the end of the event.
    fn ev_offer_control(&mut self, player: PlayerId, new: PlayerId) {
        if self.players[player].human && self.controller(player).take_control(self, player, new) {
            crate::player::turn::reassign_player_advanced(self, player, new, -1);
        }
    }

    /// onBuildingBuilt, Mercurian Gate: the city's units step aside and Basium's Mercurians join
    /// the builder's team in the city.
    fn ev_mercurian_gate(&mut self, player: PlayerId, plot: PlotIdx) {
        let d = self.d;
        let team = self.players[player].team;
        let Some(plot2) = self.cf_find_clear_plot(None, plot) else { return };
        let (x2, y2) = self.map.xy(plot2);
        let mut owners: Vec<PlayerId> = self.map.plots[plot].units.iter().map(|&u| self.units[u].owner).collect();
        owners.sort();
        owners.dedup();
        // `for i in range(pPlot.getNumUnits(), -1, -1): pPlot.getUnit(i).setXY(..)`.
        let num_units = self.map.plots[plot].units.len();
        for i in (0..=num_units).rev() {
            // (City guards, docs/SIEGES.md, are never moved.)
            if let Some(&unit) = self.map.plots[plot].units.get(i).filter(|&&u| !self.unit_is_city_guard(u)) {
                self.unit_set_xy(unit, x2, y2, true);
            }
        }
        // The armies follow (docs/ARMIES.md, "The army sync"): the city produces after its owner's
        // sync of the turn, so a muster here would outlast its army's stay.
        for p in owners {
            self.player_army_sync(p);
        }
        let basium = d.t::<LeaderHeadType>("LEADER_BASIUM");
        let mercurians = d.t::<CivilizationType>("CIVILIZATION_MERCURIANS");
        let mercurian_player = self.add_player_advanced(Some(team), basium, mercurians);
        // The new civilization is played by its creator's controller (one AI per side in head-to-head games; the same controller otherwise).
        self.controllers[mercurian_player] = self.controllers[player].clone();
        let (x, y) = self.map.xy(plot);

        for unit in MERCURIAN_GATE_UNITS {
            self.player_init_unit(mercurian_player, d.t::<UnitType>(unit), x, y, None, Some(DirectionType::DIRECTION_NORTH));
        }
        // Card: The Falling of the Wings (docs/CARDS.md): -6 attitude between the Mercurians and
        // the Scorched Host, when it is in play.
        new_civs_2::scorched_diplomacy(self, mercurian_player);
        // `if pPlayer.isHuman()`: the TXT_KEY_POPUP_CONTROL_MERCURIANS popup.
        self.ev_offer_control(player, mercurian_player);
    }

    /// onProjectBuilt, Nature's Revolt: barbarian units of the Worker, Scout (Goblins), Warrior,
    /// Hunter (Lizardmen) and Axeman classes each turn into three animals; every animal
    /// gets the heroic promotions.
    fn ev_natures_revolt(&mut self) {
        let d = self.d;
        let barbarian = self.barbarian_player();
        let axeman = d.t::<UnitClassType>("UNITCLASS_AXEMAN");
        let bear = d.t::<UnitType>("UNIT_BEAR");
        let heroic_defense = d.t::<PromotionType>("PROMOTION_HEROIC_DEFENSE");
        let heroic_defense2 = d.t::<PromotionType>("PROMOTION_HEROIC_DEFENSE2");
        let heroic_strength = d.t::<PromotionType>("PROMOTION_HEROIC_STRENGTH");
        let heroic_strength2 = d.t::<PromotionType>("PROMOTION_HEROIC_STRENGTH2");
        let hunter = d.t::<UnitClassType>("UNITCLASS_HUNTER");
        let lion = d.t::<UnitType>("UNIT_LION");
        let scout = d.t::<UnitClassType>("UNITCLASS_SCOUT");
        let tiger = d.t::<UnitType>("UNIT_TIGER");
        let warrior = d.t::<UnitClassType>("UNITCLASS_WARRIOR");
        let wolf = d.t::<UnitType>("UNIT_WOLF");
        let worker = d.t::<UnitClassType>("UNITCLASS_WORKER");
        for unit in self.ev_unit_list(barbarian) {
            if !self.units.contains(unit) {
                continue;
            }
            let unit_class = self.unit_get_unit_class_type(unit);
            let mut new_unit = None;
            if unit_class == worker {
                new_unit = Some(wolf);
            }
            if unit_class == scout {
                new_unit = Some(lion);
            }
            if unit_class == warrior {
                new_unit = Some(lion);
            }
            if unit_class == hunter {
                new_unit = Some(tiger);
            }
            if unit_class == axeman {
                new_unit = Some(bear);
            }
            if let Some(new_unit) = new_unit {
                let (x, y) = (self.units[unit].x, self.units[unit].y);
                for _ in 0..3 {
                    self.player_init_unit(barbarian, new_unit, x, y, None, Some(DirectionType::DIRECTION_NORTH));
                }
                self.unit_kill(unit, true, None);
            }
        }
        for loop_player in self.player_ids() {
            if self.players[loop_player].alive {
                for unit in self.ev_unit_list(loop_player) {
                    if self.unit_is_animal(unit) {
                        self.unit_set_has_promotion(unit, heroic_defense, true);
                        self.unit_set_has_promotion(unit, heroic_defense2, true);
                        self.unit_set_has_promotion(unit, heroic_strength, true);
                        self.unit_set_has_promotion(unit, heroic_strength2, true);
                    }
                }
            }
        }
    }

    /// onProjectBuilt, Purge the Unfaithful: every non-holy foreign religion (and its
    /// buildings) leaves the player's cities; the cities fall into disorder for a few turns (one more
    /// on the timer of `builder`, the city that completes it: the end of its turn uses one).
    fn ev_purge_the_unfaithful(&mut self, p: PlayerId, builder: CityId) {
        let d = self.d;
        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        for city in self.ev_city_list(p) {
            let mut rnd = self.soren_rand_num(2, "Bob");
            let state_belief = self.player_get_state_religion(p);
            if state_belief == Some(order) {
                rnd -= 1;
            }
            for target in d.religions.keys() {
                if state_belief != Some(target)
                    && self.cities[city].has_religion[target]
                    && !self.city_is_holy_city(city, target)
                {
                    self.city_set_has_religion(city, target, false, true, true);
                    rnd += 1;
                    for building in d.buildings.keys() {
                        if d.buildings[building].prereq_religion == Some(target) {
                            self.city_set_num_real_building(city, building, 0);
                        }
                    }
                }
            }
            // Added to an occupation that runs, as conquest and the events do, never in its place.
            if rnd > 0 {
                self.city_change_occupation_timer(city, if city == builder { rnd + 1 } else { rnd });
            }
        }
    }

    /// onProjectBuilt, The Deepening: a quarter of the land cools for a while (tundra -> snow,
    /// grass/marsh/plains -> tundra, desert -> plains); cold plots may get a blizzard.
    fn ev_the_deepening(&mut self) {
        let d = self.d;
        let desert = d.t::<TerrainType>("TERRAIN_DESERT");
        let grass = d.t::<TerrainType>("TERRAIN_GRASS");
        let marsh = d.t::<TerrainType>("TERRAIN_MARSH");
        let plains = d.t::<TerrainType>("TERRAIN_PLAINS");
        let snow = d.t::<TerrainType>("TERRAIN_SNOW");
        let tundra = d.t::<TerrainType>("TERRAIN_TUNDRA");
        let blizzard = d.t::<FeatureType>("FEATURE_BLIZZARD");
        let timer = 40 + self.game_speed_type().i() * 20;
        for plot in self.map.plot_ids() {
            let mut valid = false;
            if !self.plot_is_water(plot) && self.soren_rand_num(100, "The Deepening") < 25 {
                let terrain = self.map.plots[plot].terrain_type;
                if terrain == Some(snow) {
                    valid = true;
                }
                if terrain == Some(tundra) {
                    let turns = self.soren_rand_num(timer, "Bob") + 10;
                    self.plot_set_temp_terrain_type(plot, snow, turns);
                    valid = true;
                }
                if terrain == Some(grass) || terrain == Some(marsh) {
                    let turns = self.soren_rand_num(timer, "Bob") + 10;
                    self.plot_set_temp_terrain_type(plot, tundra, turns);
                    valid = true;
                }
                if terrain == Some(plains) {
                    let turns = self.soren_rand_num(timer, "Bob") + 10;
                    self.plot_set_temp_terrain_type(plot, tundra, turns);
                    valid = true;
                }
                if terrain == Some(desert) {
                    let turns = self.soren_rand_num(timer, "Bob") + 10;
                    self.plot_set_temp_terrain_type(plot, plains, turns);
                }
                if valid && self.soren_rand_num(750, "The Deepening") < 10 {
                    self.plot_set_feature_type(plot, Some(blizzard));
                }
            }
        }
    }

    /// onProjectBuilt, The Draw: no diplomacy with enemies, war on every other living
    /// non-vassal team (none where the game's options forbid new wars), the player's units at
    /// least half hurt and its cities halved.
    fn ev_the_draw(&mut self, p: PlayerId) {
        self.players[p].no_diplomacy_with_enemies += 1;
        let team = self.players[p].team;
        let barbarian_team = self.players[self.barbarian_player()].team;
        for loop_team in self.team_ids() {
            if self.options_bar_new_war() {
                break;
            }
            if loop_team != team && loop_team != barbarian_team && self.team_is_alive(loop_team) && !self.team_is_a_vassal(loop_team) {
                self.team_declare_war(team, loop_team, false, Some(WarPlanType::WARPLAN_LIMITED));
            }
        }
        for unit in self.ev_unit_list(p) {
            if !self.units.contains(unit) {
                continue;
            }
            let mut damage = self.units[unit].damage * 2;
            if damage > 99 {
                damage = 99;
            }
            if damage < 50 {
                damage = 50;
            }
            self.unit_set_damage(unit, damage, Some(p));
        }
        for city in self.ev_city_list(p) {
            let mut pop = py_div(self.cities[city].population, 2);
            if pop < 1 {
                pop = 1;
            }
            self.city_set_population(city, pop);
        }
    }

    /// onProjectBuilt, Ascension: Auric ascends; the strongest rival (random, humans first,
    /// better ranks first; none of the builder's bloc, whom it can never fight) receives the
    /// Godslayer (a human through the Godslayer event).
    fn ev_ascension(&mut self, p: PlayerId, x: i32, y: i32) {
        let d = self.d;
        let auric = d.t::<UnitType>("UNIT_AURIC_ASCENDED");
        self.player_init_unit(p, auric, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
        if self.players[p].human {
            let trophy = "TROPHY_FEAT_ASCENSION";
            if !self.is_has_trophy(trophy) {
                self.change_trophy_value(trophy, 1);
            }
        }

        // Not a scenario.
        let mut best_player = None;
        let mut best_value = 0;
        for loop_player in self.player_ids() {
            if self.players[loop_player].alive
                && !self.player_is_barbarian(loop_player)
                && !self.player_is_crusade_host(loop_player)
                && !self.team_same_bloc(self.players[loop_player].team, self.players[p].team)
            {
                let mut value = self.soren_rand_num(500, "Ascension");
                if self.players[loop_player].human {
                    value += 2000;
                }
                value += (20 - self.player_rank[loop_player]) * 50;
                if value > best_value {
                    best_value = value;
                    best_player = Some(loop_player);
                }
            }
        }
        if let Some(best_player) = best_player {
            let best_city = self.player_get_capital_city(best_player);
            if self.players[best_player].human {
                // A NULL capital (CyCity) answers -1 for its coordinates.
                let (cx, cy) = best_city.map_or((-1, -1), |city| (self.cities[city].x, self.cities[city].y));
                let trigger = d.t::<EventTriggerType>("EVENTTRIGGER_GODSLAYER");
                self.player_init_triggered_data(best_player, trigger, true, None, cx, cy, Some(best_player), None, None, None, None, None);
            } else if let Some(city) = best_city {
                // (Without a capital the Python would place the unit at (-1, -1); no unit here.)
                let (cx, cy) = (self.cities[city].x, self.cities[city].y);
                let godslayer = d.t::<UnitType>("EQUIPMENT_GODSLAYER");
                self.player_init_unit(best_player, godslayer, cx, cy, None, Some(DirectionType::DIRECTION_SOUTH));
            }
        }
    }

    /// onCityDoTurn, Citadel of Light: burns the strongest plot of enemy units (at war, no
    /// neutral units) within 2 plots; burning forest or jungle may catch fire.
    fn ev_citadel_of_light(&mut self, c: CityId, p: PlayerId) {
        if let Some(best_plot) = self.ev_citadel_target(c, p) {
            self.ev_citadel_burn(best_plot, 20, 40);
        }
    }

    /// The Citadel of Light's target: the strongest plot of enemy units within 2 plots.
    fn ev_citadel_target(&self, c: CityId, p: PlayerId) -> Option<PlotIdx> {
        let (x, y) = (self.cities[c].x, self.cities[c].y);
        let team = self.players[p].team;
        let mut best_value = 0;
        let mut best_plot = None;
        for xx in x - 2..x + 3 {
            for yy in y - 2..y + 3 {
                let mut neutral = false;
                let mut value = 0;
                let Some(loop_plot) = self.map.plot_xy(xx, yy) else { continue };
                if self.plot_is_visible_enemy_unit(loop_plot, p) {
                    for i in 0..self.map.plots[loop_plot].units.len() {
                        let unit = self.map.plots[loop_plot].units[i];
                        let unit_team = self.unit_get_team(unit);
                        if self.teams[team].at_war[unit_team] {
                            // FfH: 5 x strength; half its rating (docs/PORTING.md).
                            value += self.unit_rating(unit) / 2;
                        } else {
                            neutral = true;
                        }
                    }
                    if value > best_value && !neutral {
                        best_value = value;
                        best_plot = Some(loop_plot);
                    }
                }
            }
        }
        best_plot
    }

    /// The Citadel of Light burns `best_plot`: fire damage to every unit there, and burning
    /// forest or jungle may catch fire, except under a permanent improvement.
    fn ev_citadel_burn(&mut self, best_plot: PlotIdx, damage: i32, limit: i32) {
        let d = self.d;
        let fire = d.t::<DamageType>("DAMAGE_FIRE");
        let num_units = self.map.plots[best_plot].units.len();
        for i in 0..num_units {
            if let Some(&unit) = self.map.plots[best_plot].units.get(i) {
                // `pUnit.doDamageNoCaster(20, 40, DAMAGE_FIRE, False)` at Standard.
                self.unit_do_damage(unit, damage, limit, None, Some(fire), false);
            }
        }
        let feature = self.map.plots[best_plot].feature_type;
        if feature == Some(d.t::<FeatureType>("FEATURE_FOREST")) || feature == Some(d.t::<FeatureType>("FEATURE_JUNGLE")) {
            // (The Python tested the city's own plot, which has no improvement.)
            let valid = self.map.plots[best_plot].improvement_type.is_none_or(|i| !d.improvements[i].permanent);
            if valid && self.soren_rand_num(100, "Flames Spread") <= d.defines.flames_spread_chance {
                self.plot_set_improvement_type(best_plot, Some(d.t::<ImprovementType>("IMPROVEMENT_SMOKE")));
            }
        }
        // UI: EFFECT_PILLAR_OF_FIRE.
    }

    /// onCityDoTurn, Hall of Mirrors: an illusion copy of the last visible enemy unit next to the
    /// city (not an item lying there), without the items its type starts with, appears in the city
    /// for 3 turns (FFH2: 5 with the Summoner trait; the Summoner trait doubles a caster's summons
    /// instead).
    fn ev_hall_of_mirrors(&mut self, c: CityId, p: PlayerId) {
        let d = self.d;
        if self.soren_rand_num(100, "Hall of Mirrors") <= 100 {
            let mut copied = None;
            let (x, y) = (self.cities[c].x, self.cities[c].y);
            let team = self.players[p].team;
            let treasure = d.t::<UnitType>("EQUIPMENT_TREASURE");
            for xx in x - 1..x + 2 {
                for yy in y - 1..y + 2 {
                    let Some(loop_plot) = self.map.plot_xy(xx, yy) else { continue };
                    for &unit in &self.map.plots[loop_plot].units {
                        let unit_type = self.units[unit].unit_type;
                        if d.units[unit_type].equipment_promotion.is_none()
                            && unit_type != treasure
                            && self.unit_is_enemy_of(unit, team, false)
                            && self.unit_is_visible_to(unit, team)
                        {
                            copied = Some(unit);
                        }
                    }
                }
            }
            if let Some(copied) = copied {
                let unit_type = self.units[copied].unit_type;
                let new_unit = self.player_init_unit(p, unit_type, x, y, None, Some(DirectionType::DIRECTION_NORTH));
                self.unit_uncount_created(unit_type);
                // An illusion carries no real item, as with the Black Mirror (`spell_mirror`).
                for promotion in d.promotions.keys() {
                    if d.promotions[promotion].equipment && self.units[new_unit].has_promotion[promotion] {
                        self.unit_set_has_promotion(new_unit, promotion, false);
                    }
                }
                self.unit_set_has_promotion(new_unit, d.t::<PromotionType>("PROMOTION_ILLUSION"), true);
                // Nor is an immortal unit's copy reborn as a real unit in the capital.
                self.units[new_unit].immortal = 0;
                // `setDuration`: field (docs/porting/unit.md).
                // FFH2: 5 turns for a Summoner; this game's Summoner trait doubles a caster's
                // summons instead (docs/PORTING.md, "Balance"), which these copies are not.
                self.units[new_unit].duration = 3;
            }
        }
    }

    /// onCityDoTurn, Eyes and Ears Network: with open borders to at least three players, the
    /// team learns every tech (but a few) known to at least three of their teams.
    fn ev_eyes_and_ears_network(&mut self, p: PlayerId) {
        let d = self.d;
        let arete = d.t::<TechType>("TECH_ARETE");
        let hidden_paths = d.t::<TechType>("TECH_HIDDEN_PATHS");
        let infernal_pact = d.t::<TechType>("TECH_INFERNAL_PACT");
        let mind_stapling = d.t::<TechType>("TECH_MIND_STAPLING");
        let seafaring = d.t::<TechType>("TECH_SEAFARING");
        let team = self.players[p].team;
        // One entry per player (teammates repeat their team).
        let mut list_teams = Vec::new();
        for p2 in self.player_ids() {
            if self.players[p2].alive && p2 != p {
                let team2 = self.players[p2].team;
                if self.team_is_open_borders(team, team2) {
                    list_teams.push(team2);
                }
            }
        }
        if list_teams.len() >= 3 {
            for tech in d.techs.keys() {
                if tech != arete && tech != mind_stapling && tech != hidden_paths && tech != infernal_pact && tech != seafaring
                    && !self.team_is_has_tech(team, Some(tech))
                {
                    let count = list_teams.iter().filter(|&&t| self.team_is_has_tech(t, Some(tech))).count();
                    if count >= 3 {
                        self.team_set_has_tech(team, tech, true, Some(p), false, true);
                        self.ev_msg(p, "TXT_KEY_MESSAGE_EYES_AND_EARS_NETWORK_FREE_TECH");
                    }
                }
            }
        }
    }

    /// Planar Gate: per creature class, how many a player may have per Planar Gate, and the
    /// summon chance multiplier doubled; both rise with the Armageddon counter.
    pub fn planar_gate_limits(&self) -> (i32, i32) {
        let mut max = 1;
        // Python `iMult` (1, 1.5, 2, 2.5) doubled, so the chance test stays exact in integers:
        // `rand <= PLANAR_GATE_CHANCE * iMult` (an int against a float) is
        // `2 * rand <= PLANAR_GATE_CHANCE * (2 * iMult)`.
        let mut mult2 = 2;
        if self.get_global_counter() >= 50 {
            max = 2;
            mult2 = 3;
        }
        if self.get_global_counter() >= 75 {
            max = 3;
            mult2 = 4;
        }
        if self.get_global_counter() == 100 {
            max = 4;
            mult2 = 5;
        }
        (max, mult2)
    }

    /// onCityDoTurn, Planar Gate: a chance (rising with the Armageddon counter) to summon a
    /// creature matching one of the city's buildings, limited per Planar Gate.
    fn ev_planar_gate(&mut self, c: CityId, p: PlayerId, plot: PlotIdx) {
        let d = self.d;
        let (max, mult2) = self.planar_gate_limits();
        if 2 * self.soren_rand_num(10000, "Planar Gate") <= d.defines.planar_gate_chance * mult2 {
            let mut list_units = Vec::new();
            let gate = d.t::<BuildingType>("BUILDING_PLANAR_GATE");
            let max = max * self.players[p].cities.iter().map(|&o| self.cities[o].num_real_building[gate]).sum::<i32>();
            for (building, unit_class, unit) in PLANAR_GATE_SUMMONS {
                if self.city_num_building(c, d.t::<BuildingType>(building)) > 0
                    && self.players[p].unit_class_count[d.t::<UnitClassType>(unit_class)] < max
                {
                    list_units.push(d.t::<UnitType>(unit));
                }
            }
            if !list_units.is_empty() {
                let roll = self.soren_rand_num(list_units.len() as i32, "Planar Gate");
                let unit = list_units[roll as usize];
                let (x, y) = self.map.xy(plot);
                let new_unit = self.player_init_unit(p, unit, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
                self.ev_msg(p, "TXT_KEY_MESSAGE_PLANAR_GATE");
                if unit == d.t::<UnitType>("UNIT_MOBIUS_WITCH") {
                    const PROMOTIONS: [&str; 16] = [
                        "PROMOTION_AIR1",
                        "PROMOTION_BODY1",
                        "PROMOTION_CHAOS1",
                        "PROMOTION_DEATH1",
                        "PROMOTION_EARTH1",
                        "PROMOTION_ENCHANTMENT1",
                        "PROMOTION_ENTROPY1",
                        "PROMOTION_FIRE1",
                        "PROMOTION_LAW1",
                        "PROMOTION_LIFE1",
                        "PROMOTION_MIND1",
                        "PROMOTION_NATURE1",
                        "PROMOTION_SHADOW1",
                        "PROMOTION_SPIRIT1",
                        "PROMOTION_SUN1",
                        "PROMOTION_WATER1",
                    ];
                    self.unit_set_level(new_unit, 4);
                    self.unit_set_experience(new_unit, 14, -1);
                    for promotion in PROMOTIONS {
                        if self.soren_rand_num(10, "Bob") == 1 {
                            self.unit_set_has_promotion(new_unit, d.t::<PromotionType>(promotion), true);
                        }
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // Helpers (Python helper modules and Cy* wrapper behaviour not declared elsewhere)
    // ---------------------------------------------------------------------------------------

    /// `PyPlayer(iPlayer).getUnitList()` (BtS PyHelpers): the player's units in order,
    /// skipping dead ones (`isDead()`: damage at max hit points).
    fn ev_unit_list(&self, p: PlayerId) -> Vec<UnitId> {
        self.players[p].units.iter().copied().filter(|&u| !self.unit_is_dead(u)).collect()
    }

    /// `PyPlayer(iPlayer).getCityList()` (BtS PyHelpers): the player's cities in order.
    fn ev_city_list(&self, p: PlayerId) -> Vec<CityId> {
        self.players[p].cities.clone()
    }

    /// `pPlot.area().getNumTiles()`: the Python NULL area answers -1 (`CyArea`).
    fn ev_plot_area_num_tiles(&self, plot: PlotIdx) -> i32 {
        match self.map.plots[plot].area {
            Some(area) => self.map.areas[area].num_tiles,
            None => -1,
        }
    }

    /// `pPlot.area().getNumUnownedTiles()`: the Python NULL area answers -1 (`CyArea`).
    fn ev_plot_area_num_unowned_tiles(&self, plot: PlotIdx) -> i32 {
        match self.map.plots[plot].area {
            Some(area) => self.area_get_num_unowned_tiles(area),
            None => -1,
        }
    }

    /// `cf.showUniqueImprovements(iPlayer)` (CustomFunctions.py; not in custom.rs): reveals
    /// every plot with a unique improvement to the player's team
    /// (`pPlot.setRevealed(iTeam, True, False, NO_TEAM)`, which updates plot groups).
    fn ev_show_unique_improvements(&mut self, p: PlayerId) {
        let d = self.d;
        let team = self.players[p].team;
        for plot in self.map.plot_ids() {
            if let Some(improvement) = self.map.plots[plot].improvement_type {
                if d.improvements[improvement].unique {
                    self.plot_set_revealed(plot, team, true, false, None, true);
                }
            }
        }
    }

    /// `cs.doTurn()` (CvSomniumInterface.py, FfH card game): once an AI civ's Somnium delay
    /// toward a human civ has run out, its positive and negative Somnium memories of that
    /// human are cleared (`while count > 0: AI_changeMemoryCount(.., -1)`).
    fn ev_somnium_do_turn(&mut self) {
        let positive = MemoryType::MEMORY_SOMNIUM_POSITIVE;
        let negative = MemoryType::MEMORY_SOMNIUM_NEGATIVE;
        let delay = MemoryType::MEMORY_SOMNIUM_DELAY;
        for ai in self.civ_player_ids() {
            if self.players[ai].human {
                continue;
            }
            for human in self.civ_player_ids() {
                if !self.players[human].human {
                    continue;
                }
                let memory = &mut self.players[ai].ai_memory_count[human];
                if memory[delay] <= 0 {
                    if memory[positive] > 0 {
                        memory[positive] = 0;
                    }
                    if memory[negative] > 0 {
                        memory[negative] = 0;
                    }
                }
            }
        }
    }

    /// `CvAdvisorUtils.unitBuiltFeats(pCity, pUnit)`: the first archer, mounted, melee, siege,
    /// naval and adept unit feats (the adept feat uses FEAT_UNITCOMBAT_HELICOPTER). Popups: UI.
    fn ev_unit_built_feats(&mut self, c: CityId, u: UnitId) {
        let d = self.d;
        let owner = self.cities[c].owner;
        const FEATS: [(FeatType, &str); 6] = [
            (FeatType::FEAT_UNITCOMBAT_ARCHER, "UNITCOMBAT_ARCHER"),
            (FeatType::FEAT_UNITCOMBAT_MOUNTED, "UNITCOMBAT_MOUNTED"),
            (FeatType::FEAT_UNITCOMBAT_MELEE, "UNITCOMBAT_MELEE"),
            (FeatType::FEAT_UNITCOMBAT_SIEGE, "UNITCOMBAT_SIEGE"),
            (FeatType::FEAT_UNITCOMBAT_NAVAL, "UNITCOMBAT_NAVAL"),
            (FeatType::FEAT_UNITCOMBAT_HELICOPTER, "UNITCOMBAT_ADEPT"),
        ];
        for (feat, unit_combat) in FEATS {
            if !self.players[owner].feat_accomplished[feat]
                && self.unit_get_unit_combat_type(u) == Some(d.t::<UnitCombatType>(unit_combat))
            {
                self.players[owner].feat_accomplished[feat] = true;
            }
        }
    }

    /// `CvAdvisorUtils.buildingBuiltFeats(pCity, iBuildingType)`: the first national wonder
    /// feat. Popup: UI.
    fn ev_building_built_feats(&mut self, c: CityId, building: BuildingType) {
        let d = self.d;
        let owner = self.cities[c].owner;
        if !self.players[owner].feat_accomplished[FeatType::FEAT_NATIONAL_WONDER] {
            if let Some(building_class) = d.buildings[building].building_class_type {
                if is_national_wonder_class(d, building_class) {
                    self.players[owner].feat_accomplished[FeatType::FEAT_NATIONAL_WONDER] = true;
                }
            }
        }
    }

    /// `CvAdvisorUtils.endTurnFeats(iPlayer)`: trade route, copper, horse, luxury and food
    /// feats (FfH comments out the population feats). Popups: UI.
    fn ev_end_turn_feats(&mut self, p: PlayerId) {
        let d = self.d;
        if !self.players[p].feat_accomplished[FeatType::FEAT_TRADE_ROUTE] {
            for city in self.ev_city_list(p) {
                if !self.city_is_capital(city) && self.city_is_connected_to_capital(city, Some(p)) {
                    self.players[p].feat_accomplished[FeatType::FEAT_TRADE_ROUTE] = true;
                    break;
                }
            }
        }

        let Some(capital) = self.player_get_capital_city(p) else { return };

        for (feat, bonus) in [(FeatType::FEAT_COPPER_CONNECTED, "BONUS_COPPER"), (FeatType::FEAT_HORSE_CONNECTED, "BONUS_HORSE")] {
            if !self.players[p].feat_accomplished[feat] {
                if let Some(bonus) = d.ty::<BonusType>(bonus) {
                    if self.city_has_bonus(capital, bonus) {
                        self.players[p].feat_accomplished[feat] = true;
                    }
                }
            }
        }

        if !self.players[p].feat_accomplished[FeatType::FEAT_LUXURY_CONNECTED] {
            for bonus in d.bonuses.keys() {
                if d.bonuses[bonus].happiness > 0 && self.city_has_bonus(capital, bonus) {
                    self.players[p].feat_accomplished[FeatType::FEAT_LUXURY_CONNECTED] = true;
                    break;
                }
            }
        }

        if !self.players[p].feat_accomplished[FeatType::FEAT_FOOD_CONNECTED] {
            for bonus in d.bonuses.keys() {
                if d.bonuses[bonus].health > 0 && self.city_has_bonus(capital, bonus) {
                    self.players[p].feat_accomplished[FeatType::FEAT_FOOD_CONNECTED] = true;
                    break;
                }
            }
        }
    }

    /// Game-log stand-in for `CyInterface().addMessage(iPlayer, .., text(key), ..)` (UI).
    fn ev_msg(&mut self, p: PlayerId, key: &'static str) {
        let d = self.d;
        let turn = self.game_turn();
        self.log.msg(turn, Some(p), || d.text.get(key).to_string());
    }
}

/// Index read by Python `lList[roll - 1]` for a roll in `0..len`: a roll of 0 is index -1, the
/// last element.
fn py_list_index(roll: i32, len: usize) -> usize {
    (roll - 1).rem_euclid(len as i32) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::setup::GameSetup;

    /// A game whose first `n` slots hold freshly reset players (not `player_init`ed), alive on
    /// their own teams; the map is empty.
    fn game(n: usize) -> Game {
        let d = ffh_data::global();
        let setup = GameSetup::standard(d, n, "WORLDSIZE_DUEL", 7);
        let mut g = Game::new(d, setup);
        let (num_players, num_teams) = (g.num_players(), g.num_teams());
        for p in g.player_ids() {
            g.players[p] = Player::new(d, p, &g.setup.players[p.idx()], num_players, num_teams);
        }
        for i in 0..n {
            let p = PlayerId(i as u8);
            g.players[p].alive = true;
            g.players[p].ever_alive = true;
        }
        g
    }

    /// The barbarians end the Barbarian trait's peace with a leading human from turn 20, and the
    /// player is told why (the entity audit, F395).
    #[test]
    fn the_barbarians_say_why_they_end_the_traits_peace() {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
        setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_CLAN_OF_EMBERS"));
        setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_JONAS"));
        let mut g = Game::new(d, setup);
        g.game_init();
        let (p, q) = (PlayerId(0), PlayerId(1));
        g.players[p].human = true;
        let team = g.players[p].team;
        let barbarians = g.players[g.barbarian_player()].team;
        assert!(g.players[p].traits[d.t::<TraitType>("TRAIT_BARBARIAN")]);
        assert!(!g.teams[barbarians].at_war[team], "the trait starts at peace");
        g.rank_player[0] = p;
        g.rank_player[1] = q;
        g.player_score[p] = 300;
        g.player_score[q] = 200;
        g.log.enabled = true;
        g.log.entries.clear();
        let told = |g: &Game| g.log.entries.iter().filter(|e| e.player == Some(p.0) && e.text.starts_with("The Barbarians declare war on you")).count();
        g.ev_begin_player_turn(19, p);
        assert!(!g.teams[barbarians].at_war[team]);
        assert_eq!(told(&g), 0);
        g.ev_begin_player_turn(20, p);
        assert!(g.teams[barbarians].at_war[team]);
        assert_eq!(told(&g), 1);
        g.ev_begin_player_turn(21, p);
        assert_eq!(told(&g), 1, "told once");
    }

    /// A game begun on its generated map, player 0 with `n` cities, the capital first.
    fn game_with_cities(n: usize) -> (Game, Vec<CityId>) {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7));
        g.game_init();
        let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q)).collect();
        let mut cities: Vec<CityId> = Vec::new();
        for _ in 0..n {
            let taken: Vec<PlotIdx> = cities.iter().map(|&c| g.city_plot(c)).collect();
            let site = crate::ffh::cards::world::best_sites(&g, &land, 1, None, &taken)[0];
            let (x, y) = g.map.xy(site);
            cities.push(g.player_init_city(PlayerId(0), x, y, true, true));
        }
        (g, cities)
    }

    /// `player_cities_drop_religion` tells which religions a city's turn removes (the entity audit,
    /// F1713).
    #[test]
    fn a_citys_turn_removes_the_religions_its_civilization_drops() {
        for (civ, dropped) in [("CIVILIZATION_INFERNAL", 1), ("CIVILIZATION_MERCURIANS", 1), ("CIVILIZATION_SCORCHED_HOST", usize::MAX), ("CIVILIZATION_BANNOR", 0)] {
            let (mut g, cities) = game_with_cities(1);
            let (d, p, c) = (g.d, PlayerId(0), cities[0]);
            g.setup.players[0].civ = Some(d.t::<CivilizationType>(civ));
            for r in d.religions.keys() {
                g.city_set_has_religion(c, r, true, false, false);
            }
            g.ev_city_do_turn(c, p);
            for r in d.religions.keys() {
                assert_eq!(!g.cities[c].has_religion[r], g.player_cities_drop_religion(p, r), "{civ}");
            }
            let n = d.religions.keys().filter(|&r| g.player_cities_drop_religion(p, r)).count();
            assert_eq!(n, dropped.min(d.religions.len()), "{civ}");
        }
    }

    /// A city given away loses the buildings that mark its old civilization: the Khazad's Dwarven
    /// Vault, the Infernals' Demonic Citizens (the entity audit, F550).
    #[test]
    fn a_traded_city_loses_its_civilizations_marker() {
        for (civ, marker) in [("CIVILIZATION_KHAZAD", "BUILDING_DWARVEN_VAULT_OVERFLOWING"), ("CIVILIZATION_INFERNAL", "BUILDING_DEMONIC_CITIZENS")] {
            let (mut g, cities) = game_with_cities(2);
            let d = g.d;
            let marker = d.t::<BuildingType>(marker);
            let monument = d.t::<BuildingType>("BUILDING_MONUMENT");
            g.setup.players[0].civ = Some(d.t::<CivilizationType>(civ));
            g.setup.players[1].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
            let plot = g.city_plot(cities[1]);
            g.city_set_num_real_building(cities[1], marker, 1);
            g.city_set_num_real_building(cities[1], monument, 1);
            g.player_acquire_city(PlayerId(1), cities[1], false, true, true);
            let city = g.map.plots[plot].plot_city.expect("the city stands");
            assert_eq!(g.cities[city].owner, PlayerId(1));
            assert_eq!(g.cities[city].num_real_building[marker], 0, "{civ}");
            assert_eq!(g.cities[city].num_real_building[monument], 1, "its other buildings stay");
        }
    }

    /// The Temple of the Hand's snow ends a temporary terrain, also a temporary snow (the entity
    /// audit, F604).
    #[test]
    fn the_temple_of_the_hands_snow_is_for_good() {
        let (mut g, cities) = game_with_cities(1);
        let d = g.d;
        let plot = g.city_plot(cities[0]);
        let snow = d.t::<TerrainType>("TERRAIN_SNOW");
        for temporary in ["TERRAIN_TUNDRA", "TERRAIN_SNOW"] {
            g.plot_set_terrain_type(plot, d.t::<TerrainType>("TERRAIN_GRASS"), true);
            g.plot_set_temp_terrain_type(plot, d.t::<TerrainType>(temporary), 5);
            assert_eq!(g.map.plots[plot].temp_terrain_timer, 5);
            g.ev_building_built(cities[0], d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_HAND"));
            let tile = &g.map.plots[plot];
            assert_eq!((tile.terrain_type, tile.real_terrain_type, tile.temp_terrain_timer), (Some(snow), None, 0), "over {temporary}");
        }
    }

    /// A Spirit Guide that dies unwounded passes its experience to another unit, never to itself
    /// (the entity audit, F1074).
    #[test]
    fn a_spirit_guide_never_guides_itself() {
        let (mut g, _) = game_with_cities(0);
        let d = g.d;
        let p = PlayerId(0);
        let first = g.players[p].units[0];
        let (x, y) = (g.units[first].x, g.units[first].y);
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        let guide = g.player_init_unit(p, warrior, x, y, None, None);
        let heir = g.player_init_unit(p, warrior, x, y, None, None);
        for unit in g.players[p].units.clone() {
            if unit != guide && unit != heir && g.units.contains(unit) {
                g.unit_kill(unit, false, None);
            }
        }
        g.unit_set_has_promotion(guide, d.t::<PromotionType>("PROMOTION_SPIRIT_GUIDE"), true);
        // (The recipient is drawn: before the fix each round was even odds.)
        for _ in 0..16 {
            g.units[guide].experience = 20;
            g.units[heir].experience = 0;
            g.ev_unit_killed(guide, Some(PlayerId(1)));
            assert!(g.units[heir].experience > 0, "the other unit has it");
        }
    }

    #[test]
    fn python_list_index_wraps_roll_zero_to_last() {
        assert_eq!(py_list_index(0, 4), 3);
        assert_eq!(py_list_index(1, 4), 0);
        assert_eq!(py_list_index(3, 4), 2);
        assert_eq!(py_list_index(0, 1), 0);
    }

    #[test]
    fn somnium_memories_clear_once_the_delay_runs_out() {
        let mut g = game(3);
        let (ai, human, other_ai) = (PlayerId(0), PlayerId(1), PlayerId(2));
        g.players[human].human = true;
        let positive = MemoryType::MEMORY_SOMNIUM_POSITIVE;
        let negative = MemoryType::MEMORY_SOMNIUM_NEGATIVE;
        let delay = MemoryType::MEMORY_SOMNIUM_DELAY;
        g.players[ai].ai_memory_count[human][positive] = 2;
        g.players[ai].ai_memory_count[human][negative] = 1;
        g.players[ai].ai_memory_count[human][delay] = 1;
        g.players[other_ai].ai_memory_count[human][positive] = 3;
        // Memories of other AIs and a human's own memories are never touched.
        g.players[ai].ai_memory_count[other_ai][positive] = 4;
        g.players[human].ai_memory_count[ai][positive] = 5;

        g.ev_somnium_do_turn();
        assert_eq!(g.players[ai].ai_memory_count[human][positive], 2, "delay still running");
        assert_eq!(g.players[ai].ai_memory_count[human][negative], 1);
        assert_eq!(g.players[other_ai].ai_memory_count[human][positive], 0);

        g.players[ai].ai_memory_count[human][delay] = 0;
        g.ev_somnium_do_turn();
        assert_eq!(g.players[ai].ai_memory_count[human][positive], 0);
        assert_eq!(g.players[ai].ai_memory_count[human][negative], 0);
        assert_eq!(g.players[ai].ai_memory_count[other_ai][positive], 4);
        assert_eq!(g.players[human].ai_memory_count[ai][positive], 5);
    }

    #[test]
    fn coming_alive_leaves_the_armageddon_counter_alone() {
        let mut g = game(2);
        let d = g.d;
        let p = PlayerId(0);
        g.global_counter = 20;
        g.global_counter_limit = 100;
        g.players[p].alignment = Some(d.t::<AlignmentType>("ALIGNMENT_GOOD"));
        g.ev_set_player_alive(p, true);
        assert_eq!(g.global_counter, 20);
    }

    #[test]
    fn dying_players_move_the_armageddon_counter_by_alignment() {
        let mut g = game(2);
        let d = g.d;
        let p = PlayerId(0);
        g.global_counter = 20;
        g.global_counter_limit = 100;

        // Before game year 5 nothing happens.
        g.start_year = -100;
        assert!(g.game_turn_year() < 5);
        g.players[p].alignment = Some(d.t::<AlignmentType>("ALIGNMENT_GOOD"));
        g.ev_set_player_alive(p, false);
        assert_eq!(g.global_counter, 20);

        g.start_year = 100;
        assert!(g.game_turn_year() >= 5);
        g.ev_set_player_alive(p, false);
        assert_eq!(g.global_counter, 25);
        g.players[p].alignment = Some(d.t::<AlignmentType>("ALIGNMENT_EVIL"));
        g.ev_set_player_alive(p, false);
        assert_eq!(g.global_counter, 20);
        g.players[p].alignment = Some(d.t::<AlignmentType>("ALIGNMENT_NEUTRAL"));
        g.ev_set_player_alive(p, false);
        assert_eq!(g.global_counter, 20);
    }

    /// Purge the Unfaithful adds its disorder to a conquered city's: it never ends an occupation
    /// early (the entity audit, F1692).
    #[test]
    fn the_purge_adds_to_an_occupation() {
        let (mut g, cities) = game_with_cities(1);
        let (d, p, c) = (g.d, PlayerId(0), cities[0]);
        let foreign = d.t::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES");
        for r in d.religions.keys() {
            g.city_set_has_religion(c, r, r == foreign, false, false);
        }
        // (The first city of a religion is its holy city, which the Purge spares.)
        g.set_holy_city(foreign, None, false);
        assert_eq!(g.player_get_state_religion(p), None);
        g.city_set_occupation_timer(c, 8);
        g.ev_purge_the_unfaithful(p, c);
        assert!(!g.cities[c].has_religion[foreign]);
        // (1 or 2 turns, and the one its completion's own turn uses.)
        assert!((10..=11).contains(&g.cities[c].occupation_timer), "{}", g.cities[c].occupation_timer);
    }

    /// The city that completes the Purge has a turn more on its timer: the end of that turn uses one
    /// (the entity audit, F1889).
    #[test]
    fn the_purge_counts_its_builders_turn() {
        // The same draws, the first city's disorder with either city the builder.
        let first_city_timer = |builder: usize| {
            let (mut g, cities) = game_with_cities(2);
            let foreign = g.d.t::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES");
            for &c in &cities {
                g.city_set_has_religion(c, foreign, true, false, false);
            }
            g.set_holy_city(foreign, None, false);
            g.ev_purge_the_unfaithful(PlayerId(0), cities[builder]);
            g.cities[cities[0]].occupation_timer
        };
        let other = first_city_timer(1);
        assert!(other >= 1);
        assert_eq!(first_city_timer(0), other + 1);
    }

    /// Has a city complete what heads its queue in its own turn, its production in store.
    fn complete_in_its_turn(g: &mut Game, c: CityId, order: OrderType, data1: i32) {
        // (A human's city leaves its queue alone.)
        g.players[PlayerId(0)].human = true;
        g.city_clear_order_queue(c);
        g.city_push_order(c, order, data1, -1, false, false, false, false);
        let needed = g.city_production_needed(c);
        g.city_change_production(c, needed);
        g.city_do_turn(c);
    }

    /// The happiness of Samhain lasts 20 turns after the turn that completes it, in the completing
    /// city too (the entity audit, F1889).
    #[test]
    fn samhain_lasts_its_twenty_turns() {
        let (mut g, cities) = game_with_cities(2);
        let samhain = g.d.t::<ProjectType>("PROJECT_SAMHAIN");
        g.setup.players[0].civ = Some(g.d.t::<CivilizationType>("CIVILIZATION_ILLIANS"));
        assert!(g.city_can_create(cities[0], samhain, false, false));
        complete_in_its_turn(&mut g, cities[0], OrderType::ORDER_CREATE, samhain.i());
        assert_eq!([g.cities[cities[0]].happiness_timer, g.cities[cities[1]].happiness_timer], [20, 20]);
    }

    /// A city that trains a Beast of Agares is in revolt for the 4 turns that follow (the entity
    /// audit, F1889).
    #[test]
    fn a_beast_of_agares_costs_four_turns_of_revolt() {
        let (mut g, cities) = game_with_cities(1);
        let (d, p, c) = (g.d, PlayerId(0), cities[0]);
        g.setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_SHEAIM"));
        let beast = d.t::<UnitType>("UNIT_BEAST_OF_AGARES");
        let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        let team = g.players[p].team;
        g.team_set_has_tech(team, d.units[beast].prereq_and_tech.expect("a tech"), true, Some(p), false, false);
        g.player_set_last_state_religion(p, Some(veil));
        g.city_set_has_religion(c, veil, true, false, false);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_VEIL"), 1);
        g.city_set_population(c, 8);
        assert!(g.city_can_train(c, beast, false, false, false, false));
        complete_in_its_turn(&mut g, c, OrderType::ORDER_TRAIN, beast.i());
        assert!(g.units.iter().any(|(_, u)| u.unit_type == beast), "trained");
        assert_eq!(g.cities[c].occupation_timer, 4);
    }

    /// The Draw declares no war in a game whose options forbid new ones (the entity audit, F1861).
    #[test]
    fn the_draw_starts_no_war_the_options_forbid() {
        let fixed = [GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE, GameOptionType::GAMEOPTION_ALWAYS_PEACE];
        for option in [None, Some(fixed[0]), Some(fixed[1])] {
            let (mut g, _) = game_with_cities(1);
            if let Some(o) = option {
                g.setup.options[o] = true;
            }
            let (us, them) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
            assert!(!g.teams[us].at_war[them]);
            g.ev_the_draw(PlayerId(0));
            assert_eq!(g.teams[us].at_war[them], option.is_none(), "{option:?}");
            assert_eq!(g.players[PlayerId(0)].no_diplomacy_with_enemies, 1);
        }
    }

    #[test]
    fn destroyed_necrototem_lowers_the_armageddon_counter() {
        let mut g = game(2);
        let d = g.d;
        g.global_counter = 10;
        g.global_counter_limit = 100;
        g.ev_improvement_destroyed(d.t::<ImprovementType>("IMPROVEMENT_NECROTOTEM"), None, 0, 0);
        assert_eq!(g.global_counter, 8);
        g.ev_improvement_destroyed(d.t::<ImprovementType>("IMPROVEMENT_FARM"), None, 0, 0);
        assert_eq!(g.global_counter, 8);
    }

    #[test]
    fn introduction_trophy_is_awarded_once() {
        let mut g = game(2);
        g.ev_game_start();
        assert_eq!(g.trophy_value("TROPHY_FEAT_INTRODUCTION"), 1);
        g.ev_game_start();
        assert_eq!(g.trophy_value("TROPHY_FEAT_INTRODUCTION"), 1);
    }

}

/// The religion whose tech `tech` is, and the disciple a civilization that learns it receives once
/// that religion is founded (`ev_tech_acquired`; the founder's own comes with the founding). The
/// help of the tech and of the religion say it.
pub fn religion_tech_gift(d: &GameData, tech: TechType) -> Option<(ReligionType, UnitType)> {
    const RELIGION_TECHS: [(&str, &str, &str); 7] = [
        ("TECH_CORRUPTION_OF_SPIRIT", "UNIT_DISCIPLE_THE_ASHEN_VEIL", "RELIGION_THE_ASHEN_VEIL"),
        ("TECH_ORDERS_FROM_HEAVEN", "UNIT_DISCIPLE_THE_ORDER", "RELIGION_THE_ORDER"),
        ("TECH_WAY_OF_THE_FORESTS", "UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES", "RELIGION_FELLOWSHIP_OF_LEAVES"),
        ("TECH_WAY_OF_THE_EARTHMOTHER", "UNIT_DISCIPLE_RUNES_OF_KILMORPH", "RELIGION_RUNES_OF_KILMORPH"),
        ("TECH_MESSAGE_FROM_THE_DEEP", "UNIT_DISCIPLE_OCTOPUS_OVERLORDS", "RELIGION_OCTOPUS_OVERLORDS"),
        ("TECH_HONOR", "UNIT_DISCIPLE_EMPYREAN", "RELIGION_THE_EMPYREAN"),
        ("TECH_DECEPTION", "UNIT_NIGHTWATCH", "RELIGION_COUNCIL_OF_ESUS"),
    ];
    RELIGION_TECHS.iter().find(|(t, _, _)| d.t::<TechType>(t) == tech).map(|&(_, unit, religion)| (d.t::<ReligionType>(religion), d.t::<UnitType>(unit)))
}

/// The Warrens copy a unit of this type: not world, national, siege or naval combat units (a Work
/// Boat has no unit combat, so it is copied, as settlers and workers are).
pub(crate) fn warrens_copies(d: &GameData, unit_type: UnitType) -> bool {
    let info = &d.units[unit_type];
    let Some(unit_class) = info.unit_class_type else { return false };
    if is_world_unit_class(d, unit_class) || is_national_unit_class(d, unit_class) {
        return false;
    }
    let combat = info.unit_combat_type;
    if combat == d.ty::<UnitCombatType>("UNITCOMBAT_NAVAL") && combat.is_some() {
        return false;
    }
    !(combat == d.ty::<UnitCombatType>("UNITCOMBAT_SIEGE") && combat.is_some())
}
