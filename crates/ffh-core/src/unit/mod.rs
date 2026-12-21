//! Port of `CvUnit` (CvUnit.h / CvUnit.cpp): the [`Unit`] struct, the C++ `CombatDetails`
//! struct and the `CvUnit::reset` defaults ([`Unit::new`]).
//!
//! `Unit` has one field per gameplay data member of `CvUnit` (C++ declaration order) plus the
//! `CvUnitAI` bookkeeping that rules code reads and writes (`ai_*` fields). Trivial C++
//! accessors (`getDamage()`, `isMadeAttack()`, `setDuration()`, ...) are plain field access;
//! everything with logic is an `impl Game` method `unit_*(u: UnitId, ..)` in one of the topic
//! files below. `docs/porting/unit.md` maps every CvUnit.cpp function (with line ranges) to its
//! Rust file, method or field.

/// Records a strength term in a [`TermLog`]: `$value` (as added to the modifier) goes to the
/// `CombatDetails` field `$field` and, when non-zero and a source is given, to the term list as
/// `$src`. Evaluates to the value.
macro_rules! term {
    ($log:expr, $field:ident, $value:expr, $src:expr) => {{
        let value: i32 = $value;
        $log.record(value, |det| det.$field = value, || $src)
    }};
    ($log:expr, $field:ident, $value:expr) => {{
        let value: i32 = $value;
        $log.set(|det| det.$field = value);
        value
    }};
}
pub(crate) use term;

mod actions;
mod auras;
mod combat;
#[cfg(test)]
mod duel_reference;
mod ffh;
pub use ffh::{CreateBuildingRefusal, CreateUnitRefusal, NoEffect, SpellRefusal, SummonHow};
pub mod order_refusal;
pub use order_refusal::*;
mod identity;
pub use identity::UnitSex;
mod lifecycle;
pub use lifecycle::UnitEventRefusal;
mod missions;
mod movement;
mod promotions;
pub mod training;
pub mod fallen;

use crate::defs::{GROUPFLAG_NONE, INVALID_PLOT_COORD};
use crate::engagement::report::{Term, TermSource};
use crate::engagement::stats::HitCtx;
use crate::engagement::Side;
use crate::ids::*;
use ffh_data::*;

pub(crate) use combat::{apply_combat_modifier, attack_move_cost, Declared, DefStrikeHit, DefStrikeRoll, KillCreate, UnitOverlay, WonEffect, WonMode};

/// Which strength [`Game::unit_combat_terms`](crate::game::Game::unit_combat_terms) computes.
#[derive(Copy, Clone, Debug)]
pub enum StrMode<'a> {
    /// Today's duel strength (C++ `CvUnit::maxCombatStr`), in the call configurations of
    /// `unit_max_combat_str`: `plot` is its `plot` argument (the opponent is its `attacker`).
    Duel { plot: Option<PlotIdx> },
    /// An engagement's attack A of the unit, on side `side`, hitting the opponent (plan 4.2).
    EngageAttack { ctx: &'a HitCtx, side: Side },
    /// An engagement's defence Dv of the unit, on side `side`, hit by the opponent.
    EngageDefense { ctx: &'a HitCtx, side: Side },
}

/// The terms of a combat strength (`unit_combat_terms`): the base strength x100 (typed strength
/// scaled by the opponent's resistances; under engagements times the role's percent) and the
/// summed percentage modifier applied to it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct CombatTerms {
    pub base: i32,
    pub modifier: i32,
}

impl CombatTerms {
    /// The strength x100: the modifier applied to the base (positive multiplies, negative
    /// divides), at least 1. The duel's `maxCombatStr` and an engagement's A and Dv.
    #[inline]
    pub fn strength(self) -> i32 {
        1.max(apply_combat_modifier(self.base, self.modifier))
    }
}

/// Where `unit_combat_terms` records the terms of a strength besides summing them: the duel's
/// [`CombatDetails`] fields, and the term list of an engagement's breakdown (the battle log's A
/// and Dv parts). Both optional; with neither, nothing is recorded.
pub(crate) struct TermLog<'a> {
    pub details: Option<&'a mut CombatDetails>,
    pub terms: Option<&'a mut Vec<Term>>,
}

impl<'a> TermLog<'a> {
    /// Records nothing.
    pub fn none() -> TermLog<'a> {
        TermLog { details: None, terms: None }
    }

    /// C++ `maxCombatStr`'s reset of the details at its start.
    pub fn reset(&mut self, g: &crate::game::Game, u: UnitId) {
        if let Some(det) = self.details.as_deref_mut() {
            *det = CombatDetails {
                owner: Some(g.units[u].owner),
                visual_owner: Some(g.unit_get_visual_owner(u, None)),
                unit_name: g.unit_get_name(u),
                ..CombatDetails::default()
            };
        }
    }

    #[inline]
    pub fn set(&mut self, set: impl FnOnce(&mut CombatDetails)) {
        if let Some(det) = self.details.as_deref_mut() {
            set(det);
        }
    }

    /// Adds a term to the list when it is not 0; returns it.
    #[inline]
    pub fn push(&mut self, value: i32, src: impl FnOnce() -> TermSource) -> i32 {
        if value != 0 {
            if let Some(terms) = self.terms.as_deref_mut() {
                terms.push(Term { src: src(), pct: value });
            }
        }
        value
    }

    #[inline]
    pub fn record(&mut self, value: i32, set: impl FnOnce(&mut CombatDetails), src: impl FnOnce() -> TermSource) -> i32 {
        self.set(set);
        self.push(value, src)
    }

    /// Whether a term list is kept (the breakdown is wanted).
    #[inline]
    pub fn listing(&self) -> bool {
        self.terms.is_some()
    }
}

/// C++ `CombatDetails` (CvUnit.h): the breakdown `maxCombatStr` fills in for combat logs and
/// odds displays (`Option<&mut CombatDetails>` where C++ passes `CombatDetails*`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CombatDetails {
    pub extra_combat_percent: i32,
    pub animal_combat_modifier_ta: i32,
    pub ai_animal_combat_modifier_ta: i32,
    pub animal_combat_modifier_aa: i32,
    pub ai_animal_combat_modifier_aa: i32,
    pub barbarian_combat_modifier_tb: i32,
    pub ai_barbarian_combat_modifier_tb: i32,
    pub barbarian_combat_modifier_ab: i32,
    pub ai_barbarian_combat_modifier_ab: i32,
    pub plot_defense_modifier: i32,
    pub fortify_modifier: i32,
    pub city_defense_modifier: i32,
    pub hills_attack_modifier: i32,
    pub hills_defense_modifier: i32,
    pub feature_attack_modifier: i32,
    pub feature_defense_modifier: i32,
    pub terrain_attack_modifier: i32,
    pub terrain_defense_modifier: i32,
    pub city_attack_modifier: i32,
    pub domain_defense_modifier: i32,
    pub city_barbarian_defense_modifier: i32,
    pub class_defense_modifier: i32,
    pub class_attack_modifier: i32,
    pub combat_modifier_t: i32,
    pub combat_modifier_a: i32,
    pub domain_modifier_a: i32,
    pub domain_modifier_t: i32,
    pub animal_combat_modifier_a: i32,
    pub animal_combat_modifier_t: i32,
    pub river_attack_modifier: i32,
    pub amphib_attack_modifier: i32,
    pub kamikaze_modifier: i32,
    pub modifier_total: i32,
    pub base_combat_str: i32,
    pub combat: i32,
    pub max_combat_str: i32,
    pub curr_hit_points: i32,
    pub max_hit_points: i32,
    pub curr_combat_str: i32,
    /// C++ `eOwner`.
    pub owner: Option<PlayerId>,
    /// C++ `eVisualOwner`.
    pub visual_owner: Option<PlayerId>,
    /// C++ `sUnitName`.
    pub unit_name: String,
}

/// The `int&` out-params of C++ `CvUnit::getDefenderCombatValues`, returned by
/// `Game::unit_get_defender_combat_values`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct DefenderCombatValues {
    /// C++ `iTheirOdds`: the defender's odds per round out of `COMBAT_DIE_SIDES`.
    pub their_odds: i32,
    /// C++ `iTheirStrength`: the defender's current combat strength.
    pub their_strength: i32,
    /// C++ `iOurDamage`: damage the attacker takes per lost round.
    pub our_damage: i32,
    /// C++ `iTheirDamage`: damage the defender takes per lost round.
    pub their_damage: i32,
}

/// The `CvUnitInfo` values that C++ `CvUnit::reset` copies into a new unit (each one is 0 /
/// none in C++ when `eUnit == NO_UNIT`).
#[derive(Clone, Debug, Default)]
pub struct UnitResetInfo {
    /// `getCargoSpace()` -> `m_iCargoCapacity`.
    pub cargo_space: i32,
    /// `getDefensiveStrikeChance()` -> `m_iDefensiveStrikeChance`.
    pub defensive_strike_chance: i32,
    /// `getDefensiveStrikeDamage()` -> `m_iDefensiveStrikeDamage`.
    pub defensive_strike_damage: i32,
    /// `isHiddenNationality()` -> `m_iHiddenNationality` (0/1).
    pub hidden_nationality: bool,
    /// `isIgnoreBuildingDefense()` -> `m_iIgnoreBuildingDefense` (0/1).
    pub ignore_building_defense: bool,
    /// `isImmortal()` -> `m_iImmortal` (0/1).
    pub immortal: bool,
    /// `isImmuneToDefensiveStrike()` -> `m_iImmuneToDefensiveStrike` (0/1).
    pub immune_to_defensive_strike: bool,
    /// `getCombatLimit()` -> `m_iCombatLimit`.
    pub combat_limit: i32,
    /// `getGoldFromCombat()` -> `m_iGoldFromCombat`.
    pub gold_from_combat: i32,
    /// `getInvisibleType()` -> `m_iInvisibleType`.
    pub invisible_type: Option<InvisibleType>,
    /// `getDamageTypeCombat(i)` -> `m_paiDamageTypeCombat[i]` (entries missing here read as 0).
    pub damage_type_attack: IdxVec<DamageType, i32>,
}

impl UnitResetInfo {
    /// Reads the values `CvUnit::reset` takes from `m_pUnitInfo` (CvUnit.cpp:335-536, the
    /// `(NO_UNIT != m_eUnitType) ? m_pUnitInfo->getX() : 0` members). `m_iGroupSize` (formation
    /// size) is graphics and not ported.
    pub fn from_info(info: &UnitInfo) -> UnitResetInfo {
        UnitResetInfo {
            cargo_space: info.cargo_space,
            defensive_strike_chance: info.defensive_strike_chance,
            defensive_strike_damage: info.defensive_strike_damage,
            hidden_nationality: info.hidden_nationality,
            ignore_building_defense: info.ignore_building_defense,
            immortal: info.immortal,
            immune_to_defensive_strike: info.immune_to_defensive_strike,
            combat_limit: info.combat_limit,
            gold_from_combat: info.gold_from_combat,
            invisible_type: info.invisible_type,
            damage_type_attack: info.damage_type_attack.clone(),
        }
    }
}

/// C++ `CvUnit` plus the `CvUnitAI` members used by rules code.
///
/// Field docs name the C++ member and the trivial C++ accessors that map to the field.
/// Counters named after a flag (`fear`, `flying`, `immortal`, ...) are FfH "number of sources"
/// counts; the flag is `!= 0` (see the `unit_is_*` methods).
#[derive(Clone, Debug)]
pub struct Unit {
    /// C++ `m_iID` (`getID`): this unit's key in `Game::units`.
    pub id: UnitId,
    /// C++ `m_iGroupID` (`getGroupID`, `getGroup`); `None` = `FFreeList::INVALID_INDEX`.
    pub group: Option<GroupId>,
    /// C++ `m_iX` (`getX`); `INVALID_PLOT_COORD` while off the map.
    pub x: i32,
    /// C++ `m_iY` (`getY`); `INVALID_PLOT_COORD` while off the map.
    pub y: i32,
    /// C++ `m_iLastMoveTurn` (`getLastMoveTurn`, `setLastMoveTurn`): game turn slice of the last move.
    pub last_move_turn: i32,
    /// C++ `m_iReconX` (see `unit_get_recon_plot`).
    pub recon_x: i32,
    /// C++ `m_iReconY`.
    pub recon_y: i32,
    /// C++ `m_iGameTurnCreated` (`getGameTurnCreated`, `setGameTurnCreated`).
    pub game_turn_created: i32,
    /// C++ `m_iDamage` (`getDamage`; set through `unit_set_damage` / `unit_change_damage`).
    pub damage: i32,
    /// C++ `m_iMoves` (`getMoves`, `setMoves`): movement points used, in `MOVE_DENOMINATOR` units.
    pub moves: i32,
    /// C++ `m_iExperience` (`getExperience`; set through `unit_set_experience`).
    pub experience: i32,
    /// C++ `m_iLevel` (`getLevel`; set through `unit_set_level`).
    pub level: i32,
    /// C++ `m_iCargo` (`getCargo`): number of units carried.
    pub cargo: i32,
    /// C++ `m_iCargoCapacity` (`cargoSpace`).
    pub cargo_capacity: i32,
    /// C++ `m_iAttackPlotX` (see `unit_get_attack_plot`).
    pub attack_plot_x: i32,
    /// C++ `m_iAttackPlotY`.
    pub attack_plot_y: i32,
    /// C++ `m_iCombatTimer` (`getCombatTimer`, `setCombatTimer`).
    pub combat_timer: i32,
    /// C++ `m_iCombatFirstStrikes` (`getCombatFirstStrikes`, `setCombatFirstStrikes`).
    pub combat_first_strikes: i32,
    /// C++ `m_iFortifyTurns` (`getFortifyTurns`; set through `unit_set_fortify_turns`).
    pub fortify_turns: i32,
    /// C++ `m_iBlitzCount` (`getBlitzCount`).
    pub blitz_count: i32,
    /// C++ `m_iAmphibCount` (`getAmphibCount`).
    pub amphib_count: i32,
    /// C++ `m_iRiverCount` (`getRiverCount`).
    pub river_count: i32,
    /// C++ `m_iEnemyRouteCount` (`getEnemyRouteCount`).
    pub enemy_route_count: i32,
    /// C++ `m_iAlwaysHealCount` (`getAlwaysHealCount`).
    pub always_heal_count: i32,
    /// C++ `m_iHillsDoubleMoveCount` (`getHillsDoubleMoveCount`).
    pub hills_double_move_count: i32,
    /// C++ `m_iImmuneToFirstStrikesCount` (`getImmuneToFirstStrikesCount`).
    pub immune_to_first_strikes_count: i32,
    /// C++ `m_iExtraVisibilityRange` (`getExtraVisibilityRange`).
    pub extra_visibility_range: i32,
    /// C++ `m_iExtraMoves` (`getExtraMoves`).
    pub trained_specialty: Option<u8>,
    pub extra_moves: i32,
    /// C++ `m_iExtraMoveDiscount` (`getExtraMoveDiscount`).
    pub extra_move_discount: i32,
    /// C++ `m_iExtraAirRange` (`getExtraAirRange`).
    pub extra_air_range: i32,
    /// C++ `m_iExtraIntercept` (`getExtraIntercept`).
    pub extra_intercept: i32,
    /// C++ `m_iExtraEvasion` (`getExtraEvasion`).
    pub extra_evasion: i32,
    /// C++ `m_iExtraFirstStrikes` (`getExtraFirstStrikes`).
    pub extra_first_strikes: i32,
    /// C++ `m_iExtraChanceFirstStrikes` (`getExtraChanceFirstStrikes`).
    pub extra_chance_first_strikes: i32,
    /// C++ `m_iExtraWithdrawal` (`getExtraWithdrawal`).
    pub extra_withdrawal: i32,
    /// C++ `m_iExtraCollateralDamage` (`getExtraCollateralDamage`).
    pub extra_collateral_damage: i32,
    /// C++ `m_iExtraBombardRate` (`getExtraBombardRate`).
    pub extra_bombard_rate: i32,
    /// C++ `m_iExtraEnemyHeal` (`getExtraEnemyHeal`).
    pub extra_enemy_heal: i32,
    /// C++ `m_iExtraNeutralHeal` (`getExtraNeutralHeal`).
    pub extra_neutral_heal: i32,
    /// C++ `m_iExtraFriendlyHeal` (`getExtraFriendlyHeal`).
    pub extra_friendly_heal: i32,
    /// C++ `m_iSameTileHeal` (`getSameTileHeal`).
    pub same_tile_heal: i32,
    /// C++ `m_iAdjacentTileHeal` (`getAdjacentTileHeal`).
    pub adjacent_tile_heal: i32,
    /// C++ `m_iExtraCombatPercent` (FfH `getExtraCombatPercent` adds the in-borders bonus:
    /// `unit_get_extra_combat_percent`).
    pub extra_combat_percent: i32,
    /// C++ `m_iExtraCityAttackPercent` (`getExtraCityAttackPercent`).
    pub extra_city_attack_percent: i32,
    /// C++ `m_iExtraCityDefensePercent` (`getExtraCityDefensePercent`).
    pub extra_city_defense_percent: i32,
    /// C++ `m_iExtraHillsAttackPercent` (`getExtraHillsAttackPercent`).
    pub extra_hills_attack_percent: i32,
    /// C++ `m_iExtraHillsDefensePercent` (`getExtraHillsDefensePercent`).
    pub extra_hills_defense_percent: i32,
    /// C++ `m_iRevoltProtection` (`getRevoltProtection`).
    pub revolt_protection: i32,
    /// C++ `m_iCollateralDamageProtection` (`getCollateralDamageProtection`).
    pub collateral_damage_protection: i32,
    /// C++ `m_iPillageChange` (`getPillageChange`).
    pub pillage_change: i32,
    /// C++ `m_iUpgradeDiscount` (`getUpgradeDiscount`).
    pub upgrade_discount: i32,
    /// C++ `m_iExperiencePercent` (`getExperiencePercent`).
    pub experience_percent: i32,
    /// C++ `m_iKamikazePercent` (`getKamikazePercent`).
    pub kamikaze_percent: i32,
    /// C++ `m_iImmobileTimer` (FfH `getImmobileTimer()` is 999 while held: `unit_get_immobile_timer`).
    pub immobile_timer: i32,
    /// C++ `m_bMadeAttack` (`isMadeAttack`, `setMadeAttack`).
    pub made_attack: bool,
    /// C++ `m_bMadeInterception` (`isMadeInterception`, `setMadeInterception`).
    pub made_interception: bool,
    /// C++ `m_bPromotionReady` (`isPromotionReady`; set through `unit_set_promotion_ready`).
    pub promotion_ready: bool,
    /// C++ `m_bDeathDelay` (`isDelayedDeath`, `startDelayedDeath`).
    pub death_delay: bool,
    /// C++ `m_bBlockading` (`isBlockading`; set through `unit_set_blockading`).
    pub blockading: bool,
    /// C++ `m_bAirCombat` (`isAirCombat`; set by `unit_set_attack_plot`).
    pub air_combat: bool,

    // ---- FfH (Kael) ----
    /// C++ `m_bFleeWithdrawl` (`isFleeWithdrawl`, `setFleeWithdrawl`).
    pub flee_withdrawl: bool,
    /// C++ `m_bHasCasted` (`isHasCasted`, `setHasCasted`).
    pub has_casted: bool,
    /// C++ `m_bIgnoreHide` (`isIgnoreHide`, `setIgnoreHide`).
    pub ignore_hide: bool,
    /// C++ `m_bTerraformer` (`isTerraformer`; set by `unit_update_terraformer`).
    pub terraformer: bool,
    /// C++ `m_iAlive`: number of "not alive" sources; `isAlive()` is `alive == 0`.
    pub alive: i32,
    /// C++ `m_iAIControl` (`isAIControl`): FfH promotion counter (the unit cannot be grouped and
    /// is moved by the AI even for human owners). A `CvUnit` member, not `CvUnitAI` state.
    pub ai_control: i32,
    /// C++ `m_iBoarding` (`isBoarding`).
    pub boarding: i32,
    /// C++ `m_iDefensiveStrikeChance` (`getDefensiveStrikeChance`).
    pub defensive_strike_chance: i32,
    /// C++ `m_iDefensiveStrikeDamage` (`getDefensiveStrikeDamage`).
    pub defensive_strike_damage: i32,
    /// C++ `m_iDoubleFortifyBonus` (`isDoubleFortifyBonus`).
    pub double_fortify_bonus: i32,
    /// C++ `m_iFear` (`isFear`).
    pub fear: i32,
    /// C++ `m_iFlying` (`isFlying`).
    pub flying: i32,
    /// C++ `m_iHeld` (`isHeld`).
    pub held: i32,
    /// C++ `m_iHiddenNationality` (`isHiddenNationality` also looks at the transport).
    pub hidden_nationality: i32,
    /// C++ `m_iIgnoreBuildingDefense` (`ignoreBuildingDefense` also checks the unit info).
    pub ignore_building_defense: i32,
    /// C++ `m_iImmortal` (`isImmortal`).
    pub immortal: i32,
    /// C++ `m_iImmuneToCapture` (`isImmuneToCapture`).
    pub immune_to_capture: i32,
    /// C++ `m_iImmuneToDefensiveStrike` (`isImmuneToDefensiveStrike`).
    pub immune_to_defensive_strike: i32,
    /// C++ `m_iImmuneToFear` (`isImmuneToFear`: also true when not alive).
    pub immune_to_fear: i32,
    /// C++ `m_iImmuneToMagic` (`isImmuneToMagic`).
    pub immune_to_magic: i32,
    /// C++ `m_iInvisible` (`isInvisibleFromPromotion`).
    pub invisible: i32,
    /// C++ `m_iOnlyDefensive` (`isOnlyDefensive` also checks the unit info).
    pub only_defensive: i32,
    /// C++ `m_iSeeInvisible` (`isSeeInvisible`).
    pub see_invisible: i32,
    /// C++ `m_iSummoner` (`getSummoner`, `setSummoner`): the unit that summoned this one
    /// (C++ stores the summoner's per-player id, -1 = none).
    pub summoner: Option<UnitId>,
    /// C++ `m_iTargetWeakestUnit` (`isTargetWeakestUnit`).
    pub target_weakest_unit: i32,
    /// C++ `m_iTargetWeakestUnitCounter` (`isTargetWeakestUnitCounter`).
    pub target_weakest_unit_counter: i32,
    /// C++ `m_iTwincast` (`isTwincast`).
    pub twincast: i32,
    /// C++ `m_iWaterWalking` (`isWaterWalking`).
    pub water_walking: i32,
    /// C++ `m_iBetterDefenderThanPercent` (`getBetterDefenderThanPercent`).
    pub better_defender_than_percent: i32,
    /// C++ `m_iCombatHealPercent` (`getCombatHealPercent`).
    pub combat_heal_percent: i32,
    /// C++ `m_iCombatLimit` (`combatLimit`; recomputed by `unit_calc_combat_limit`).
    pub combat_limit: i32,
    /// C++ `m_iCombatPercentInBorders` (`getCombatPercentInBorders`).
    pub combat_percent_in_borders: i32,
    /// C++ `m_iCombatPercentGlobalCounter` (`getCombatPercentGlobalCounter`).
    pub combat_percent_global_counter: i32,
    /// C++ `m_iDelayedSpell` (`getDelayedSpell`, `setDelayedSpell`).
    pub delayed_spell: Option<SpellType>,
    /// This game's: the target of a targeted delayed spell (Resurrection's choice), cast at it
    /// when the immobile timer runs out (`unit_set_immobile_timer`).
    pub delayed_spell_target: Option<crate::structs::SpellTarget>,
    /// This game's: the Sea Ice plot this ship is breaking (the Break ice order,
    /// `ffh::world_ritual_spells::illians`); it thaws when the immobile timer runs out.
    pub breaking_ice: Option<PlotIdx>,
    /// C++ `m_iDuration` (`getDuration`, `setDuration`): turns left for summons (0 = permanent).
    pub duration: i32,
    /// C++ `m_iFreePromotionPick` (`getFreePromotionPick`).
    pub free_promotion_pick: i32,
    /// C++ `m_iGoldFromCombat` (`getGoldFromCombat`).
    pub gold_from_combat: i32,
    /// C++ `m_iInvisibleType` (`setInvisibleType`; `getInvisibleType()` has FfH logic:
    /// `unit_get_invisible_type`).
    pub invisible_type: Option<InvisibleType>,
    /// C++ `m_iRace` (`getRace`; set through `unit_set_race`): the race promotion.
    pub race: Option<PromotionType>,
    /// C++ `m_iReligion` (`getReligion`, `setReligion`).
    pub religion: Option<ReligionType>,
    /// C++ `m_iResist` (`getResist`, `setResist`).
    pub resist: i32,
    /// C++ `m_iResistModify` (`getResistModify`, `setResistModify`).
    pub resist_modify: i32,
    /// C++ `m_iScenarioCounter` (`getScenarioCounter`, `setScenarioCounter`): free counter for
    /// scenario Python, -1 by default.
    pub scenario_counter: i32,
    /// C++ `m_iSpellCasterXP` (`getSpellCasterXP()` is 0 unless the unit info has bFreeXP).
    pub spell_caster_xp: i32,
    /// C++ `m_iSpellDamageModify` (`getSpellDamageModify`).
    pub spell_damage_modify: i32,
    /// C++ `m_iTotalDamageTypeCombat` (`getTotalDamageTypeCombat`): sum of `damage_type_attack`.
    pub total_damage_type_attack: i32,
    /// C++ `m_iWorkRateModify` (`getWorkRateModify`).
    pub work_rate_modify: i32,
    /// C++ `m_paiBonusAffinity` (`getBonusAffinity`).
    pub bonus_affinity: IdxVec<BonusType, i32>,
    /// C++ `m_paiBonusAffinityAmount`: strength currently granted by each bonus affinity.
    pub bonus_affinity_amount: IdxVec<BonusType, i32>,
    /// C++ `m_paiDamageTypeCombat` (`getDamageTypeCombat`).
    pub damage_type_attack: IdxVec<DamageType, i32>,
    /// C++ `m_paiDamageTypeResist` (raw; `getDamageTypeResist` clamps: `unit_get_damage_type_resist`).
    pub damage_type_resist: IdxVec<DamageType, i32>,

    // ---- Sephi: automatic spell casting ----
    /// C++ `m_iAutoSpellCast` (`getAutoSpellCast`, `setAutoSpellCast`).
    pub auto_spell_cast: Option<SpellType>,

    /// C++ `m_eOwner` (`getOwner`, `getOwnerINLINE`).
    pub owner: PlayerId,
    /// C++ `m_eCapturingPlayer` (`getCapturingPlayer`; set through `unit_set_capturing_player`).
    pub capturing_player: Option<PlayerId>,
    /// C++ `m_eUnitType` (`getUnitType`; `getUnitInfo()` is `d.units[unit_type]`).
    pub unit_type: UnitType,
    /// C++ `m_eLeaderUnitType` (`getLeaderUnitType`, `setLeaderUnitType`): the great general
    /// that led this unit.
    pub leader_unit_type: Option<UnitType>,
    /// C++ `m_combatUnit` (`getCombatUnit`; set through `unit_set_combat_unit`).
    pub combat_unit: Option<UnitId>,
    /// C++ `m_transportUnit` (`getTransportUnit`; set through `unit_set_transport_unit`).
    pub transport_unit: Option<UnitId>,
    /// C++ `m_aiExtraDomainModifier` (`getExtraDomainModifier`), indexed by `DomainType::idx()`.
    pub extra_domain_modifier: [i32; DomainType::NUM],
    /// C++ `m_szName` (`getNameNoDesc`; set through `unit_set_name`).
    pub name: String,
    pub sex: UnitSex,
    /// C++ `m_szScriptData` (`getScriptData`, `setScriptData`).
    pub script_data: String,
    /// C++ `m_pabHasPromotion` (`isHasPromotion`; set through `unit_set_has_promotion`).
    pub has_promotion: IdxVec<PromotionType, bool>,
    /// C++ `m_paiTerrainDoubleMoveCount` (`getTerrainDoubleMoveCount`).
    pub terrain_double_move_count: IdxVec<TerrainType, i32>,
    /// C++ `m_paiFeatureDoubleMoveCount` (`getFeatureDoubleMoveCount`).
    pub feature_double_move_count: IdxVec<FeatureType, i32>,
    /// C++ `m_paiExtraTerrainAttackPercent` (`getExtraTerrainAttackPercent`).
    pub extra_terrain_attack_percent: IdxVec<TerrainType, i32>,
    /// C++ `m_paiExtraTerrainDefensePercent` (`getExtraTerrainDefensePercent`).
    pub extra_terrain_defense_percent: IdxVec<TerrainType, i32>,
    /// C++ `m_paiExtraFeatureAttackPercent` (`getExtraFeatureAttackPercent`).
    pub extra_feature_attack_percent: IdxVec<FeatureType, i32>,
    /// C++ `m_paiExtraFeatureDefensePercent` (`getExtraFeatureDefensePercent`).
    pub extra_feature_defense_percent: IdxVec<FeatureType, i32>,
    /// C++ `m_paiExtraUnitCombatModifier` (`getExtraUnitCombatModifier`).
    pub extra_unit_combat_modifier: IdxVec<UnitCombatType, i32>,

    // ---- CvUnitAI bookkeeping read/written by rules code ----
    /// C++ `CvUnitAI::m_iBirthmark` (`AI_getBirthmark`): drawn from the sync rand in `AI_init`.
    pub ai_birthmark: i32,
    /// C++ `CvUnitAI::m_eUnitAIType` (`AI_getUnitAIType`; set through `unit_ai_set_unit_ai_type`).
    /// `None` (NO_UNITAI) between `reset` and `AI_init`; `setXY` relies on that during `init`.
    pub ai_type: Option<UnitAIType>,
    /// C++ `CvUnitAI::m_iGroupflag` (`AI_getGroupflag`, `AI_setGroupflag`): Better AI GROUPFLAG_*.
    pub ai_groupflag: i32,
    /// C++ `CvUnitAI::m_iOriginX` (see `unit_ai_get_origin_plot`), -1 = none.
    pub ai_origin_x: i32,
    /// C++ `CvUnitAI::m_iOriginY`, -1 = none.
    pub ai_origin_y: i32,
    /// C++ `CvUnitAI::m_bSuicideSummon` (`isSuicideSummon`, `setSuicideSummon`).
    pub ai_suicide_summon: bool,
    /// C++ `CvUnitAI::m_bAllowedPermDefense` (`changeAllowedPermDefense`, exposed to Python).
    pub ai_allowed_perm_defense: bool,
    /// C++ `CvUnitAI::m_bAllowedPatrol` (`changeAllowedPatrol`, exposed to Python).
    pub ai_allowed_patrol: bool,
    /// C++ `CvUnitAI::m_bAllowedExplore` (`changeAllowedExplore`, exposed to Python).
    pub ai_allowed_explore: bool,
    // ---- This game's own rules (not FFH2's) ----
    /// The army it is in (docs/ARMIES.md); `None` for a unit in a garrison or outside armies.
    pub army: Option<ArmyId>,
    /// On its way to this waypoint (docs/ARMIES.md, `army/waypoint.rs`): under an ordinary go-to,
    /// in no army and no garrison until it arrives; any order of its owner's ends it.
    pub waypoint: Option<crate::army::Waypoint>,
    /// The squad it stands in and its cell there (`row * 3 + lane`; docs/ENGAGEMENTS.md,
    /// "Squads"; settled by `player_squad_sync`).
    pub squad: Option<SquadId>,
    pub squad_cell: u8,
    /// The battles it fought (attacking or defending, not sitting out) in game turn `fought_turn`
    /// (-1: none yet; `Game::unit_fought_this_turn`): a commissioned army deals its battle squad
    /// from the units that fought the fewest (docs/MUSTER.md, section 7).
    pub fought_turn: i32,
    pub fought: i32,
    // ---- This game's own: engagement combat (docs/ENGAGEMENTS.md) ----
    /// Its own changes to its battle stats (docs/UNIT_STATS.md), by `StatType::idx`: points
    /// (`stat_flat`) and percentages (`stat_pct`), from its promotions' `stat_changes` and every
    /// other change of its attack and defence (`unit_change_attack_points`,
    /// `unit_change_defense_points`, `unit_change_extra_combat_percent`,
    /// `unit_change_spell_damage_modify`: Python effects, affinities). A ship's points add to its
    /// strength (ten a strength point) in the naval duel.
    pub stat_flat: [i32; StatType::NUM],
    pub stat_pct: [i32; StatType::NUM],
    /// Attacks made this turn (engagements, bombards, missile strikes); reset with `made_attack`
    /// in the unit's turn. Blitz allows one more (plan 5.2).
    pub attacks_made: i32,
    /// Not in C++: its assault this turn (docs/ENGAGEMENTS.md, "Assault"; `engagement/assault.rs`):
    /// the plot of the city it attacked and the battles it has fought against it this turn. Set
    /// after each battle it fought as an attacker against a city and lived; reset with
    /// `attacks_made`, and when the city falls to its attack.
    pub assault: Option<(PlotIdx, i32)>,
    /// The game turn of its last post-battle medic heal (-1: never): one a turn (Q12).
    pub battle_heal_turn: i32,
    /// Battle XP below a whole point, in hundredths (0..100): a kill's XP is shared equally by
    /// its side's units in hundredths (docs/SIEGES.md, "XP").
    pub xp_carry: i32,
    /// Not in C++: on a crusade Host's unit, who lent it and its contribution value
    /// (docs/CRUSADE.md).
    pub lent: Option<crate::crusade::LentRecord>,
    /// Not in C++: on a City Caravan, the city it carries (docs/CARDS.md, Wheeled City).
    pub packed_city: Option<crate::ffh::cards::map_rules::PackedCity>,
    /// Not in C++: a caster's summon called into a battle (docs/ENGAGEMENTS.md, "Summons"): it
    /// exists only during that battle's engagement, and no pool or defence picks it.
    pub battle_summon: bool,
    // ---- This game's own: the sea (docs/NAVAL.md, section 3) ----
    /// Wear: the starts of its owner's turns a warship has spent outside a port city of its team
    /// in a row (0 in port; `Game::player_update_sea`).
    pub sea_turns: i32,
    /// Its plot was out of its team's range at sea at the last start of its owner's turn (a sea
    /// unit or a unit in boats): the attrition message is given on the first such turn only.
    pub sea_out_of_range: bool,
    // ---- This game's own: the sea, phase 2 (docs/NAVAL.md, section 4) ----
    /// It intercepted this turn (4.4 point 4); cleared at its owner's turn start.
    pub intercepted: bool,
    /// It fired into a battle on the coast this turn (4.7); cleared at its owner's turn start.
    pub shore_fired: bool,
    /// Not in C++: stacks of Reinforced (Ritual: Upgrade, the Luchuirp's): +10% maximum HP each
    /// in a battle (`unit_engage_max_hp`). Kept by a conversion only to another golem.
    pub reinforced: i32,
    /// Not in C++: a hero's Wounds, one for each time it died and returned (`unit/fallen.rs`):
    /// `PROMOTION_WOUNDED`'s stat changes apply this many times while it holds it.
    pub wounds: i32,
    /// This game's trade (docs/TRADE.md): the route this unit is a caravan of. Set only by the
    /// trade rules (`trade.rs`); a unit in a route takes no order.
    pub route: Option<RouteId>,
    /// Not in C++: the promotions an aura gave it at its owner's last turn start
    /// (`Game::player_sync_auras`), which the next sync takes back when no caster gives them.
    pub aura_promotions: Vec<PromotionType>,
    /// Not in C++: the summon spell its owner bound to this caster (docs/ENGAGEMENTS.md,
    /// "Summons"); `None`: its strongest (`Game::unit_bound_summon`).
    pub bound_summon: Option<SpellType>,
    /// Not in C++: its owner released its summon; it calls none until one is bound again.
    pub summon_released: bool,
    /// Not in C++: its summon fell in a battle; it is back at its owner's next turn.
    pub summon_lost: bool,
}

impl Unit {
    /// C++ `CvUnit::reset(iID, eUnit, eOwner, false)` followed by `CvUnitAI::AI_reset()`: a unit
    /// with every member at its default, the per-type arrays sized from the game data and the
    /// `CvUnitInfo`-derived members taken from `info`.
    pub fn new(id: UnitId, unit_type: UnitType, owner: PlayerId, d: &GameData, info: &UnitResetInfo) -> Unit {
        let mut unit = Unit::reset_members(id, unit_type, owner, info);
        // C++ `if (!bConstructorCall)`: allocate and fill the per-type arrays.
        unit.damage_type_attack =
            IdxVec::from_fn(d.damages.len(), |i| info.damage_type_attack.get(i).copied().unwrap_or(0));
        unit.damage_type_resist = IdxVec::from_elem(0, d.damages.len());
        unit.total_damage_type_attack = unit.damage_type_attack.iter().sum();
        unit.bonus_affinity = IdxVec::from_elem(0, d.bonuses.len());
        unit.bonus_affinity_amount = IdxVec::from_elem(0, d.bonuses.len());
        unit.has_promotion = IdxVec::from_elem(false, d.promotions.len());
        unit.terrain_double_move_count = IdxVec::from_elem(0, d.terrains.len());
        unit.extra_terrain_attack_percent = IdxVec::from_elem(0, d.terrains.len());
        unit.extra_terrain_defense_percent = IdxVec::from_elem(0, d.terrains.len());
        unit.feature_double_move_count = IdxVec::from_elem(0, d.features.len());
        unit.extra_feature_attack_percent = IdxVec::from_elem(0, d.features.len());
        unit.extra_feature_defense_percent = IdxVec::from_elem(0, d.features.len());
        unit.extra_unit_combat_modifier = IdxVec::from_elem(0, d.unit_combats.len());
        unit
    }

    /// The scalar part of `CvUnit::reset` (everything outside the `!bConstructorCall` blocks) and
    /// `CvUnitAI::AI_reset(NO_UNITAI)`. Per-type arrays are left empty.
    fn reset_members(id: UnitId, unit_type: UnitType, owner: PlayerId, info: &UnitResetInfo) -> Unit {
        Unit {
            id,
            group: None,
            x: INVALID_PLOT_COORD,
            y: INVALID_PLOT_COORD,
            last_move_turn: 0,
            recon_x: INVALID_PLOT_COORD,
            recon_y: INVALID_PLOT_COORD,
            game_turn_created: 0,
            damage: 0,
            moves: 0,
            experience: 0,
            level: 1,
            cargo: 0,
            cargo_capacity: info.cargo_space,
            attack_plot_x: INVALID_PLOT_COORD,
            attack_plot_y: INVALID_PLOT_COORD,
            combat_timer: 0,
            combat_first_strikes: 0,
            fortify_turns: 0,
            blitz_count: 0,
            amphib_count: 0,
            river_count: 0,
            enemy_route_count: 0,
            always_heal_count: 0,
            hills_double_move_count: 0,
            immune_to_first_strikes_count: 0,
            extra_visibility_range: 0,
            trained_specialty: None,
            extra_moves: 0,
            extra_move_discount: 0,
            extra_air_range: 0,
            extra_intercept: 0,
            extra_evasion: 0,
            extra_first_strikes: 0,
            extra_chance_first_strikes: 0,
            extra_withdrawal: 0,
            extra_collateral_damage: 0,
            extra_bombard_rate: 0,
            extra_enemy_heal: 0,
            extra_neutral_heal: 0,
            extra_friendly_heal: 0,
            same_tile_heal: 0,
            adjacent_tile_heal: 0,
            extra_combat_percent: 0,
            extra_city_attack_percent: 0,
            extra_city_defense_percent: 0,
            extra_hills_attack_percent: 0,
            extra_hills_defense_percent: 0,
            revolt_protection: 0,
            collateral_damage_protection: 0,
            pillage_change: 0,
            upgrade_discount: 0,
            experience_percent: 0,
            kamikaze_percent: 0,
            immobile_timer: 0,
            made_attack: false,
            made_interception: false,
            promotion_ready: false,
            death_delay: false,
            blockading: false,
            air_combat: false,
            flee_withdrawl: false,
            has_casted: false,
            ignore_hide: false,
            terraformer: false,
            alive: 0,
            ai_control: 0,
            boarding: 0,
            defensive_strike_chance: info.defensive_strike_chance,
            defensive_strike_damage: info.defensive_strike_damage,
            double_fortify_bonus: 0,
            fear: 0,
            flying: 0,
            held: 0,
            hidden_nationality: info.hidden_nationality as i32,
            ignore_building_defense: info.ignore_building_defense as i32,
            immortal: info.immortal as i32,
            immune_to_capture: 0,
            immune_to_defensive_strike: info.immune_to_defensive_strike as i32,
            immune_to_fear: 0,
            immune_to_magic: 0,
            invisible: 0,
            only_defensive: 0,
            see_invisible: 0,
            summoner: None,
            target_weakest_unit: 0,
            target_weakest_unit_counter: 0,
            twincast: 0,
            water_walking: 0,
            better_defender_than_percent: 100,
            combat_heal_percent: 0,
            combat_limit: info.combat_limit,
            combat_percent_in_borders: 0,
            combat_percent_global_counter: 0,
            delayed_spell: None,
            delayed_spell_target: None,
            breaking_ice: None,
            duration: 0,
            free_promotion_pick: 0,
            gold_from_combat: info.gold_from_combat,
            invisible_type: info.invisible_type,
            race: None,
            religion: None,
            resist: 0,
            resist_modify: 0,
            scenario_counter: -1,
            spell_caster_xp: 0,
            spell_damage_modify: 0,
            total_damage_type_attack: 0,
            work_rate_modify: 0,
            bonus_affinity: IdxVec::new(),
            bonus_affinity_amount: IdxVec::new(),
            damage_type_attack: IdxVec::new(),
            damage_type_resist: IdxVec::new(),
            auto_spell_cast: None,
            owner,
            capturing_player: None,
            unit_type,
            leader_unit_type: None,
            combat_unit: None,
            transport_unit: None,
            extra_domain_modifier: [0; DomainType::NUM],
            name: String::new(),
            sex: UnitSex::Unspecified,
            script_data: String::new(),
            has_promotion: IdxVec::new(),
            terrain_double_move_count: IdxVec::new(),
            feature_double_move_count: IdxVec::new(),
            extra_terrain_attack_percent: IdxVec::new(),
            extra_terrain_defense_percent: IdxVec::new(),
            extra_feature_attack_percent: IdxVec::new(),
            extra_feature_defense_percent: IdxVec::new(),
            extra_unit_combat_modifier: IdxVec::new(),
            ai_birthmark: 0,
            ai_type: None,
            ai_groupflag: GROUPFLAG_NONE,
            ai_origin_x: -1,
            ai_origin_y: -1,
            ai_suicide_summon: false,
            ai_allowed_perm_defense: true,
            ai_allowed_patrol: true,
            ai_allowed_explore: true,
            army: None,
            waypoint: None,
            squad: None,
            squad_cell: 0,
            fought_turn: -1,
            fought: 0,
            stat_flat: [0; StatType::NUM],
            stat_pct: [0; StatType::NUM],
            attacks_made: 0,
            assault: None,
            battle_heal_turn: -1,
            xp_carry: 0,
            lent: None,
            packed_city: None,
            battle_summon: false,
            sea_turns: 0,
            sea_out_of_range: false,
            intercepted: false,
            shore_fired: false,
            reinforced: 0,
            wounds: 0,
            route: None,
            aura_promotions: Vec::new(),
            bound_summon: None,
            summon_released: false,
            summon_lost: false,
        }
    }
}

impl Default for Unit {
    /// C++ `CvUnit::CvUnit()`: `reset(0, NO_UNIT, NO_PLAYER, true)` (no per-type arrays) and
    /// `CvUnitAI::AI_reset()`. Type and owner index 0 stand in for NO_UNIT / NO_PLAYER; use
    /// [`Unit::new`] for real units (C++ `init` always resets first).
    fn default() -> Unit {
        let mut unit = Unit::reset_members(UnitId(0), UnitType(0), PlayerId(0), &UnitResetInfo::default());
        // C++ quirk: with NO_UNIT the constructor leaves `m_iInvisibleType = 0` (not NO_INVISIBLE).
        unit.invisible_type = Some(InvisibleType(0));
        unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_defaults() {
        let d = ffh_data::global();
        let mut info = UnitResetInfo {
            cargo_space: 2,
            combat_limit: 100,
            immortal: true,
            ..Default::default()
        };
        info.damage_type_attack = IdxVec::from_elem(0, d.damages.len());
        info.damage_type_attack[DamageType::DAMAGE_FIRE] = 20;
        let unit = Unit::new(UnitId(7), UnitType(3), PlayerId(1), d, &info);
        assert_eq!(unit.id, UnitId(7));
        assert_eq!((unit.x, unit.y), (INVALID_PLOT_COORD, INVALID_PLOT_COORD));
        assert_eq!(unit.level, 1);
        assert_eq!(unit.cargo_capacity, 2);
        assert_eq!(unit.immortal, 1);
        assert_eq!(unit.better_defender_than_percent, 100);
        assert_eq!(unit.scenario_counter, -1);
        assert_eq!(unit.total_damage_type_attack, 20);
        assert_eq!(unit.has_promotion.len(), d.promotions.len());
        assert_eq!(unit.terrain_double_move_count.len(), d.terrains.len());
        assert_eq!(unit.extra_feature_defense_percent.len(), d.features.len());
        assert_eq!(unit.extra_unit_combat_modifier.len(), d.unit_combats.len());
        assert_eq!(unit.bonus_affinity_amount.len(), d.bonuses.len());
        assert_eq!(unit.damage_type_resist.len(), d.damages.len());
        assert_eq!(unit.ai_type, None);
        assert_eq!(unit.ai_groupflag, GROUPFLAG_NONE);
        assert!(unit.ai_allowed_perm_defense && unit.ai_allowed_patrol && unit.ai_allowed_explore);

        let blank = Unit::default();
        assert!(blank.has_promotion.is_empty());
        assert_eq!(blank.invisible_type, Some(InvisibleType(0)));
    }

    #[test]
    fn reset_info_from_unit_info() {
        let d = ffh_data::global();
        let info = |name: &str| UnitResetInfo::from_info(&d.units[d.t::<UnitType>(name)]);

        // units.jsonc values.
        let archer = info("UNIT_ARCHER_SCORPION_CLAN");
        assert_eq!(archer.combat_limit, 100);
        assert_eq!((archer.defensive_strike_chance, archer.defensive_strike_damage), (20, 10));
        assert_eq!(archer.invisible_type, None);
        assert!(!archer.immortal && !archer.hidden_nationality);
        assert_eq!(archer.damage_type_attack[DamageType::DAMAGE_POISON], 10);
        assert_eq!(archer.damage_type_attack.iter().sum::<i32>(), 10);

        let pirate = info("UNIT_PIRATE");
        assert_eq!((pirate.cargo_space, pirate.gold_from_combat), (1, 3));

        let shadowrider = info("UNIT_SHADOWRIDER");
        assert!(shadowrider.ignore_building_defense && shadowrider.immune_to_defensive_strike);

        let brigit = info("UNIT_BRIGIT");
        assert!(brigit.immortal);
        assert_eq!(brigit.damage_type_attack[DamageType::DAMAGE_HOLY], 30);

        // `reset` copies them into the new unit.
        let t = d.t::<UnitType>("UNIT_BRIGIT");
        let unit = Unit::new(UnitId(1), t, PlayerId(0), d, &brigit);
        assert_eq!((unit.immortal, unit.total_damage_type_attack), (1, 30));
    }
}
