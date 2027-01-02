//! CvGameUtils.py rules callbacks. FFH2 0.41 enables (python_callback_defines.jsonc):
//! USE_CANNOT_DO_CIVIC, USE_CANNOT_CONSTRUCT, USE_CANNOT_RESEARCH,
//! USE_GET_BUILDING_COST_MOD, USE_CAN_BUILD, USE_CANNOT_TRAIN, USE_ON_UNIT_CREATED.
//! The DLL also calls some CvGameUtils functions unconditionally; those whose FFH2
//! Python contains rules logic are ported here too: doCityCaptureGold,
//! getExperienceNeeded, cannotCreate, calculateScore, isVictoryTest. All remaining
//! hooks are disabled or return "use default" in FFH2, so the C++ default behaviour
//! applies and they are not called.
//!
//! AI-only branches (`if not pPlayer.isHuman(): ...` build restrictions in cannotTrain,
//! cannotConstruct, cannotCreate, cannotResearch, canBuild) are AI policy, not rules:
//! they are omitted here and left to the new AI (docs/PORTING.md, "Changes from FFH2").
//!
//! NOTE: Python 2 `/` on ints is floor division; use `py_div` for faithful results.

use crate::city::refusal::{PyConstructRefusal, PyCreateRefusal, PyTrainRefusal};
use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

impl Game {
    /// `cannotDoCivic(ePlayer, eCivic)`: FFH2 always returns False.
    pub fn py_cannot_do_civic(&self, _p: PlayerId, _civic: CivicType) -> bool {
        false
    }

    /// `cannotConstruct(pCity, eBuilding, bContinue, bTestVisible, bIgnoreCost)`:
    /// [`Game::py_construct_refusal`] is some.
    pub fn py_cannot_construct(&self, c: CityId, building: BuildingType, continue_: bool, test_visible: bool, ignore_cost: bool) -> bool {
        self.py_construct_refusal(c, building, continue_, test_visible, ignore_cost).is_some()
    }

    /// The trait of player `p` that bars it from `building` in every city: Agnostic, from the six
    /// religions' temples.
    pub fn building_barring_trait(&self, p: PlayerId, building: BuildingType) -> Option<TraitType> {
        let d = self.d;
        let agnostic = d.ty::<TraitType>("TRAIT_AGNOSTIC").filter(|&tr| self.players[p].traits[tr])?;
        [
            "BUILDING_TEMPLE_OF_LEAVES",
            "BUILDING_TEMPLE_OF_KILMORPH",
            "BUILDING_TEMPLE_OF_THE_EMPYREAN",
            "BUILDING_TEMPLE_OF_THE_OVERLORDS",
            "BUILDING_TEMPLE_OF_THE_VEIL",
            "BUILDING_TEMPLE_OF_THE_ORDER",
        ]
        .into_iter()
        .any(|name| d.ty::<BuildingType>(name) == Some(building))
        .then_some(agnostic)
    }

    /// Why `cannotConstruct` refuses `building` in city `c` (its first refusing check), `None`
    /// when it does not.
    pub fn py_construct_refusal(&self, c: CityId, building: BuildingType, _continue: bool, _test_visible: bool, _ignore_cost: bool) -> Option<PyConstructRefusal> {
        let d = self.d;
        let owner = self.cities[c].owner;
        let player = &self.players[owner];
        let t = |name: &str| d.ty::<BuildingType>(name) == Some(building);
        if let Some(agnostic) = self.building_barring_trait(owner, building) {
            return Some(PyConstructRefusal::Trait(agnostic));
        }
        let crusade = d.ty::<CivicType>("CIVIC_CRUSADE");
        let cultural_values = d.ty::<CivicOptionType>("CIVICOPTION_CULTURAL_VALUES");
        if let (Some(cv), Some(cr)) = (cultural_values, crusade) {
            if player.civics[cv] == Some(cr) {
                for name in [
                    "BUILDING_ELDER_COUNCIL",
                    "BUILDING_MARKET",
                    "BUILDING_MONUMENT",
                    "BUILDING_MONEYCHANGER",
                    "BUILDING_THEATRE",
                    "BUILDING_AQUEDUCT",
                    "BUILDING_PUBLIC_BATHS",
                    "BUILDING_HERBALIST",
                    "BUILDING_CARNIVAL",
                    "BUILDING_COURTHOUSE",
                    "BUILDING_GAMBLING_HOUSE",
                    "BUILDING_GRANARY",
                    "BUILDING_SMOKEHOUSE",
                    "BUILDING_LIBRARY",
                    "BUILDING_HARBOR",
                    "BUILDING_ALCHEMY_LAB",
                    "BUILDING_BREWERY",
                ] {
                    if t(name) {
                        return Some(PyConstructRefusal::UnderCivic(cr));
                    }
                }
            }
        }
        if t("BUILDING_SHRINE_OF_THE_CHAMPION") {
            let hero = self.cf_get_hero(owner);
            let hero = match hero {
                None => return Some(PyConstructRefusal::NoHero),
                Some(h) => h,
            };
            if !self.is_unit_class_maxed_out(hero, 0) {
                return Some(PyConstructRefusal::HeroNotCreated(hero));
            }
            // (A hero recovering from its death is not dead: unit/fallen.rs.)
            if self.player_hero_class_alive(owner, hero) {
                return Some(PyConstructRefusal::HeroAlive(hero));
            }
        }
        if t("BUILDING_MERCURIAN_GATE") {
            if let Some(veil) = d.ty::<ReligionType>("RELIGION_THE_ASHEN_VEIL") {
                if self.player_get_state_religion(owner) == Some(veil) {
                    return Some(PyConstructRefusal::StateReligion(veil));
                }
            }
            // The Mercurians share their team's victory: not for a side that wins only the demonic
            // way (the Infernals, the Republic of Ash, the Sheaim, Hyborem's Contract).
            if self.team_sides(player.team).demonic {
                return Some(PyConstructRefusal::DemonicSide);
            }
            if self.city_is_capital(c) {
                return Some(PyConstructRefusal::Capital);
            }
            // AI-only branch (evil AIs may not build it) omitted: AI policy.
        }
        // A lifeboat wonder wins nothing for a civilization that wins only the demonic way: it may
        // take one, not build one (the owner's ruling, 2027-01-01).
        if d.buildings[building].lifeboat && self.player_demonic_only(owner) {
            return Some(PyConstructRefusal::DemonicSide);
        }
        let altars: Vec<Option<BuildingType>> = [
            "BUILDING_ALTAR_OF_THE_LUONNOTAR",
            "BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED",
            "BUILDING_ALTAR_OF_THE_LUONNOTAR_FINAL",
        ]
        .iter()
        .map(|n| d.ty::<BuildingType>(n))
        .collect();
        if let Some(i) = altars.iter().position(|a| *a == Some(building)) {
            if let Some(evil) = player.alignment.filter(|&a| Some(a) == d.ty::<AlignmentType>("ALIGNMENT_EVIL")) {
                return Some(PyConstructRefusal::Alignment(evil));
            }
            // Each altar stage is blocked once a later stage exists.
            for later in altars.iter().skip(i + 1).flatten() {
                if self.player_count_num_buildings(owner, *later) > 0 {
                    return Some(PyConstructRefusal::LaterStage(*later));
                }
            }
        }
        if t("BUILDING_SMUGGLERS_PORT") && !self.player_is_smuggling_ring(owner) {
            return Some(PyConstructRefusal::SmugglingRing);
        }
        None
    }

    /// `cannotResearch(ePlayer, eTech, bTrade)`. AI-only branches (religion techs disliked by
    /// the leader, Stirrups for some civs) are omitted (AI policy). Scenario hooks are out of scope.
    pub fn py_cannot_research(&self, p: PlayerId, tech: TechType, _trade: bool) -> bool {
        let d = self.d;
        let player = &self.players[p];
        let is = |name: &str| d.ty::<TechType>(name) == Some(tech);
        let agnostic = d.ty::<TraitType>("TRAIT_AGNOSTIC").map_or(false, |tr| player.traits[tr]);
        let opt = |name: &str| d.ty::<GameOptionType>(name).map_or(false, |o| self.is_option(o));
        let religion_techs: [(&str, Option<&str>); 7] = [
            ("TECH_ORDERS_FROM_HEAVEN", Some("GAMEOPTION_NO_RELIGION_1")),
            ("TECH_WAY_OF_THE_EARTHMOTHER", Some("GAMEOPTION_NO_RELIGION_3")),
            ("TECH_WAY_OF_THE_FORESTS", Some("GAMEOPTION_NO_RELIGION_0")),
            ("TECH_MESSAGE_FROM_THE_DEEP", Some("GAMEOPTION_NO_RELIGION_2")),
            ("TECH_CORRUPTION_OF_SPIRIT", Some("GAMEOPTION_NO_RELIGION_4")),
            ("TECH_HONOR", None),
            ("TECH_DECEPTION", None),
        ];
        for (tname, option) in religion_techs {
            if is(tname) {
                if let Some(o) = option {
                    if opt(o) {
                        return true;
                    }
                }
                if agnostic {
                    return true;
                }
            }
        }
        if is("TECH_SEAFARING") && self.player_get_civilization_type(p) != d.ty::<CivilizationType>("CIVILIZATION_LANUN") {
            return true;
        }
        false
    }

    /// `getBuildingCostMod(ePlayer, iCityID, eBuilding)`: percent of the building's normal cost, -1 =
    /// no override. Changed from FFH2 (docs/PORTING.md): its Python returned a quarter of the
    /// Gambling House's cost, 50, which the caller read as a percentage too.
    pub fn py_get_building_cost_mod(&self, p: PlayerId, _c: CityId, building: BuildingType) -> i32 {
        if self.d.ty::<BuildingType>("BUILDING_GAMBLING_HOUSE") == Some(building) && self.player_is_gambling_ring(p) {
            return 25;
        }
        -1
    }

    /// `canBuild(pPlot, iBuild, iTestVisible, iPlayer)`: FFH2's body only restricts AI players
    /// (AI policy, omitted), so it always answers -1 ("use default").
    pub fn py_can_build(&self, _plot: PlotIdx, _build: BuildType, _test_visible: bool, _p: PlayerId) -> i32 {
        -1
    }

    /// `cannotTrain(pCity, eUnit, bContinue, bTestVisible, bIgnoreCost, bIgnoreUpgrades)`:
    /// [`Game::py_train_refusal`] is some.
    pub fn py_cannot_train(&self, c: CityId, unit: UnitType, continue_: bool, test_visible: bool, ignore_cost: bool, ignore_upgrades: bool) -> bool {
        self.py_train_refusal(c, unit, continue_, test_visible, ignore_cost, ignore_upgrades).is_some()
    }

    /// Why `cannotTrain` refuses `unit` in city `c` (its first refusing check), `None` when it
    /// does not. The large AI-only block (scout/settler/worker/adept limits, Airship,
    /// Lightbringer, ...) is omitted (AI policy).
    pub fn py_train_refusal(&self, c: CityId, unit: UnitType, _continue: bool, _test_visible: bool, _ignore_cost: bool, _ignore_upgrades: bool) -> Option<PyTrainRefusal> {
        let d = self.d;
        let owner = self.cities[c].owner;
        let is = |name: &str| d.ty::<UnitType>(name) == Some(unit);
        if is("UNIT_BEAST_OF_AGARES") && self.cities[c].population <= 5 {
            return Some(PyTrainRefusal::Population { have: self.cities[c].population, need: 6 });
        }
        if let (Some(cv), Some(cr)) = (d.ty::<CivicOptionType>("CIVICOPTION_CULTURAL_VALUES"), d.ty::<CivicType>("CIVIC_CRUSADE")) {
            if self.players[owner].civics[cv] == Some(cr) && (is("UNIT_WORKER") || is("UNIT_SETTLER") || is("UNIT_WORKBOAT")) {
                return Some(PyTrainRefusal::UnderCivic(cr));
            }
        }
        self.unit_barring_option(unit).map(PyTrainRefusal::GameOption)
    }

    /// The game option that bars `unit` for the whole game: no Acheron, no Duin Halfmorn.
    pub fn unit_barring_option(&self, unit: UnitType) -> Option<GameOptionType> {
        let d = self.d;
        [("UNIT_ACHERON", "GAMEOPTION_NO_ACHERON"), ("UNIT_DUIN", "GAMEOPTION_NO_DUIN")]
            .into_iter()
            .find(|&(name, _)| d.ty::<UnitType>(name) == Some(unit))
            .and_then(|(_, option)| d.ty::<GameOptionType>(option))
            .filter(|&o| self.is_option(o))
    }

    /// `doCityCaptureGold(pOldCity)` (always called by `CvPlayer::acquireCity`).
    pub fn py_do_city_capture_gold(&mut self, old_city: CityId) -> i32 {
        let df = &self.d.defines;
        let (base, per_pop, rand1, rand2, max_turns) =
            (df.base_capture_gold, df.capture_gold_per_population, df.capture_gold_rand1, df.capture_gold_rand2, df.capture_gold_max_turns);
        let mut gold = base;
        gold += self.cities[old_city].population * per_pop;
        gold += self.soren_rand_num(rand1, "Capture Gold 1");
        gold += self.soren_rand_num(rand2, "Capture Gold 2");
        if max_turns > 0 {
            let turns = (self.game_turn() - self.cities[old_city].game_turn_acquired).clamp(0, max_turns);
            gold *= turns;
            gold = py_div(gold, max_turns);
        }
        gold
    }

    /// `getExperienceNeeded(iLevel, iOwner)` (always called by `CvUnit::experienceNeeded`).
    pub fn py_get_experience_needed(&self, level: i32, owner: PlayerId) -> i32 {
        let mut needed = level * level + 1;
        let modifier = self.players[owner].level_experience_modifier;
        if modifier != 0 {
            needed += py_div(needed * modifier + 99, 100);
        }
        needed
    }

    /// `cannotCreate(pCity, eProject, bContinue, bTestVisible)` (always called by `CvCity::canCreate`):
    /// [`Game::py_create_refusal`] is some.
    pub fn py_cannot_create(&self, c: CityId, project: ProjectType, continue_: bool, test_visible: bool) -> bool {
        self.py_create_refusal(c, project, continue_, test_visible).is_some()
    }

    /// Does a script bar `project` from the cities of civilization `civ` (its own
    /// `prereq_civilization` apart)? Genesis from the Illians; Hyborem's Contract from the
    /// Infernals and the Sheaim, who are on the demonic side already; the Raising of Carcosa from
    /// those who win only the demonic way.
    pub fn project_barred_to(&self, project: ProjectType, civ: CivilizationType) -> bool {
        let d = self.d;
        if self.carcosa_ritual() == Some(project) && self.civ_demonic_only(civ) {
            return true;
        }
        [
            ("PROJECT_GENESIS", "CIVILIZATION_ILLIANS"),
            ("PROJECT_HYBOREMS_CONTRACT", "CIVILIZATION_INFERNAL"),
            ("PROJECT_HYBOREMS_CONTRACT", "CIVILIZATION_SHEAIM"),
        ]
        .into_iter()
        .any(|(p, c)| d.ty::<ProjectType>(p) == Some(project) && d.ty::<CivilizationType>(c) == Some(civ))
    }

    /// The game option that bars `project` for the whole game: without the Armageddon counter, the
    /// rituals that do nothing then. Hyborem's Contract gives only its side of the ending, which
    /// never comes; the Elegy and the Hallowing only move a failing seal; no seal is ever corrupted for the
    /// Raising of Carcosa.
    pub fn project_barring_option(&self, project: ProjectType) -> Option<GameOptionType> {
        let option = GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER;
        let barred = self.is_option(option)
            && ["PROJECT_HYBOREMS_CONTRACT", "PROJECT_ELEGY_OF_THE_SHEAIM", "PROJECT_HALLOWING_OF_THE_ELOHIM", crate::armageddon::CARCOSA_RITUAL]
                .into_iter()
                .any(|name| self.d.ty::<ProjectType>(name) == Some(project));
        barred.then_some(option)
    }

    /// Why `cannotCreate` refuses `project` in city `c` (its first refusing check), `None` when
    /// it does not. AI-only branches (Purge the Unfaithful, Samhain, early-game production limits)
    /// are omitted.
    pub fn py_create_refusal(&self, c: CityId, project: ProjectType, _continue: bool, test_visible: bool) -> Option<PyCreateRefusal> {
        let d = self.d;
        let owner = self.cities[c].owner;
        let is = |name: &str| d.ty::<ProjectType>(name) == Some(project);
        if is("PROJECT_PURGE_THE_UNFAITHFUL") && self.player_get_state_religion(owner).is_none() {
            return Some(PyCreateRefusal::NoStateReligion);
        }
        if let Some(barred) = self.player_get_civilization_type(owner).filter(|&c| self.project_barred_to(project, c)) {
            return Some(PyCreateRefusal::Civilization(barred));
        }
        if let Some(option) = self.project_barring_option(project) {
            return Some(PyCreateRefusal::GameOption(option));
        }
        // One City Challenge: a human with a city may not cast its spell (`req_hyborems_whisper`).
        if is("PROJECT_RITUAL_HYBOREMS_WHISPER") && self.player_barred_from_cities(owner) {
            return Some(PyCreateRefusal::GameOption(GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE));
        }
        // Hyborem's Contract (docs/ARMAGEDDON_ENDING.md): the Ashen Veil as state religion, the
        // Infernals alive (not for the Infernals or the Sheaim: `project_barred_to`).
        if is("PROJECT_HYBOREMS_CONTRACT") {
            let infernal = d.ty::<CivilizationType>("CIVILIZATION_INFERNAL");
            if let Some(veil) = d.ty::<ReligionType>("RELIGION_THE_ASHEN_VEIL") {
                if self.player_get_state_religion(owner) != Some(veil) {
                    return Some(PyCreateRefusal::StateReligion(veil));
                }
            }
            // (A crusade's Host has its target's civilization type, but is not the Infernals.)
            if !self.civ_player_ids().any(|q| {
                self.players[q].alive && !self.player_is_crusade_host(q) && infernal.is_some() && self.player_get_civilization_type(q) == infernal
            }) {
                return Some(PyCreateRefusal::NoInfernals);
            }
        }
        // The Raising of Carcosa (docs/ARMAGEDDON_ENDING.md): a follower of the Overlords that can win
        // by a lifeboat, enough corrupted seals, and Carcosa not risen. (Listed while only seals are missing.)
        if self.carcosa_ritual() == Some(project) {
            if self.carcosa_risen() {
                return Some(PyCreateRefusal::CarcosaRisen);
            }
            if let Some(overlords) = d.ty::<ReligionType>(crate::deck::doom::CORRUPTION_RELIGION) {
                if self.player_get_state_religion(owner) != Some(overlords) {
                    return Some(PyCreateRefusal::StateReligion(overlords));
                }
            }
            if self.player_demonic_only(owner) {
                return Some(PyCreateRefusal::DemonicSide);
            }
            if self.team_is_a_vassal(self.players[owner].team) {
                return Some(PyCreateRefusal::Vassal);
            }
            let (have, need) = (self.doom_corrupted(), crate::armageddon::CORRUPTED_SEALS_NEEDED);
            if have < need && !test_visible {
                return Some(PyCreateRefusal::CorruptedSeals { have, need });
            }
        }
        // This game's: the rituals that move a failing seal. (Listed while only the seal is missing.)
        if d.projects[project].seal_turns != 0 {
            if self.armageddon.reached {
                return Some(PyCreateRefusal::CounterAtLimit);
            }
            if !test_visible && self.doom_next_to_break().is_none() {
                return Some(PyCreateRefusal::NoFailingSeal);
            }
        }
        // Cards: the Weather Engine, the Tidecall of Danalin (docs/CARDS.md): not while the city
        // holds the ritual's charge; the Tidecall in coastal cities only.
        if let Some(r) = crate::ffh::cards::world_spells_2::create_refusal(self, c, project) {
            return Some(r);
        }
        // This game's world rituals (docs/CARDS.md): one city at a time, one charge held, not
        // under the option without world spells; Birthright Regained (which undoes one doubling
        // of the ritual's cost) once the ritual has been completed.
        if let Some(r) = crate::ffh::world_rituals::create_refusal(self, c, project, test_visible) {
            return Some(r);
        }
        // The world rituals' own conditions (The Tithe needs a named rival).
        crate::ffh::world_ritual_spells::create_refusal(self, c, project, test_visible)
    }

    /// `calculateScore(ePlayer, False, False)`: FFH2's score, now only the legacy score
    /// (`player_legacy_score`); the game score is score v2 (`Game::world_scores`). The final and
    /// victory variants (`bFinal`/`bVictory`) only fed the Hall of Fame and replays, which are
    /// not ported, and are dropped.
    pub fn py_calculate_score(&self, p: PlayerId) -> i32 {
        let df = &self.d.defines;
        let pop = self.score_component(self.player_get_pop_score(p, true), self.max_population, df.score_population_factor);
        let land = self.score_component(self.player_get_land_score(p, true), self.max_land, df.score_land_factor);
        let tech = self.score_component(self.players[p].tech_score, self.max_tech, df.score_tech_factor);
        let wonders = self.score_component(self.players[p].wonders_score, self.max_wonders, df.score_wonder_factor);
        pop + land + wonders + tech
    }

    /// `CvUtil.getScoreComponent(iRawScore, iInitial, iMax, iFactor, bExponential, False, False)`
    /// (`iInitial` and `bExponential` only matter for a final victory score).
    fn score_component(&self, raw: i32, max: i32, factor: i32) -> i32 {
        if self.estimate_end_turn == 0 {
            return 0;
        }
        let df = &self.d.defines;
        let free = py_div(df.score_free_percent * max, 100);
        if free + max != 0 {
            py_div(factor * (raw + free), free + max)
        } else {
            factor
        }
    }

    /// `isVictoryTest()` (always called by `CvGame::testVictory`).
    pub fn py_is_victory_test(&self) -> bool {
        self.elapsed_game_turns > 10
    }
}

/// Python 2 integer division (floor), for faithful ports of Python arithmetic.
#[inline]
pub fn py_div(a: i32, b: i32) -> i32 {
    let q = a / b;
    if (a % b != 0) && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

#[cfg(test)]
mod tests {
    use super::py_div;

    #[test]
    fn floor_division() {
        assert_eq!(py_div(7, 2), 3);
        assert_eq!(py_div(-7, 2), -4);
        assert_eq!(py_div(7, -2), -4);
        assert_eq!(py_div(-150, 100), -2);
        assert_eq!(py_div(-200, 100), -2);
    }
}
