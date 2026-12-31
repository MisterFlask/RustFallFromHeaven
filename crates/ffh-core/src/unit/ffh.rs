//! FfH2 additions to CvUnit: spells (`canCast`, `cast`, ...), summons, damage types and
//! resistances, immortality, weapons, bonus affinity, betrayal, terraformers and the FfH status
//! counters (`isFlying`, `changeFear`, ...).
//!
//! `docs/porting/unit.md` lists the C++ functions in this file with their CvUnit.cpp line
//! ranges; all of them are ported (`CvUnit::chooseSpell` is AI and lives in ffh-ai).
//!
//! Spell effects (`cast*`) walk the units of each plot around the caster the way the C++ walks
//! the live `CLinkList` (see [`PlotUnitWalk`]) and re-read the caster's position for every plot
//! (C++ `plotXY(plot()->getX_INLINE(), plot()->getY_INLINE(), i, j)`): an effect can move the
//! caster (losing `PROMOTION_HIDDEN` next to an enemy withdraws it). When an effect deletes the
//! caster or the unit being processed, the C++ keeps using the deleted object (undefined
//! behaviour); the port stops using it there.

use crate::defs::*;
use crate::controller::AiHook;
use crate::game::Game;
use crate::ids::*;
use crate::unit::{strength_percent, Unit};
use ffh_data::*;

/// The parts of a unit's force (`Game::unit_force`), read once so that the force and its
/// calculation (`Game::unit_force_calc`) cannot drift.
struct ForceParts {
    /// `Game::unit_rating`, above 0.
    rating: i32,
    /// 100 + the unit's general combat bonus, at least 10.
    bonus_pct: i32,
    /// 100 + the city's defence for a guard of a city (`Game::unit_guard_growth`: a battle grows
    /// its HP and defence by it, docs/SIEGES.md); 100 for any other unit.
    city_pct: i32,
    hp: i32,
    max_hp: i32,
}

impl ForceParts {
    fn force(&self) -> i32 {
        self.rating * self.bonus_pct / 10 * self.city_pct / 100 * self.hp / self.max_hp
    }
}

/// Why a unit cannot cast a spell (`Game::unit_cast_refusal`), a check of C++ `CvUnit::canCast`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellRefusal {
    /// Held in place for this many turns.
    Immobile(i32),
    /// No casting in boats.
    InBoats,
    /// A city guard casts nothing (docs/SIEGES.md).
    CityGuard,
    /// Cast in a formation battle only (a battle spell, a battle summon).
    BattleOnly,
    /// An aura: never cast, its effect is on the caster's tile at each turn's start.
    Aura,
    /// Cast only as an outcome of Wonder (a sphere buff a battle charm replaced).
    WonderOnly,
    /// The caster needs this promotion.
    Promotion(PromotionType),
    /// Only a unit of this class casts it.
    UnitClass(UnitClassType),
    /// Only this unit casts it.
    Unit(UnitType),
    /// Only a unit of this combat type casts it.
    UnitCombat(UnitCombatType),
    /// Cast in a city with this building.
    Building(BuildingType),
    /// The player needs a building of this class.
    BuildingOwned(BuildingClassType),
    /// Only this civilization casts it.
    Civilization(CivilizationType),
    /// Cast in a city with this corporation.
    Corporation(CorporationType),
    /// Cast on this improvement.
    Improvement(ImprovementType),
    /// The caster must follow this religion.
    UnitReligion(ReligionType),
    /// It requires this state religion.
    StateReligion(ReligionType),
    /// It requires this tech.
    Tech(TechType),
    /// The caster is a unit of this type already.
    AlreadyConverted(UnitType),
    /// World spells are off in this game.
    NoWorldSpells,
    /// Cast once a game, and cast already.
    CastOnce,
    /// The player places it; no unit casts it.
    Placed,
    /// It spends a charge of this ritual, and none is held.
    RitualCharge(ProjectType),
    /// It requires the slave trade.
    SlaveTrade,
    /// An equipment unit casts only its own spells.
    Equipment,
    /// The caster must be at least this level.
    Level(i32),
    /// The caster must be alive.
    NotAlive,
    /// The caster must not be a temporary unit (or, to refresh, be one).
    Duration,
    /// The player's spellcasting is disabled.
    Disabled,
    /// Another unit of the stack must have this promotion (and the caster not).
    PromotionInStack(PromotionType),
    /// Another unit of this type must be in the stack (and the caster not one).
    UnitInStack(UnitType),
    /// Cast on one of these features.
    Feature(FeatureType, Option<FeatureType>),
    /// The caster has cast this turn.
    HasCast,
    /// Cast next to water.
    Water,
    /// Cast in the player's borders.
    Borders,
    /// Cast in a city.
    City,
    /// The city must have more than this population.
    Population(i32),
    /// The outpost is at its maximum population already ([`Game::city_outpost_full`]).
    OutpostFull,
    /// It costs this much gold.
    Gold(i32),
    /// It refreshes a caster that has cast this turn, and this one has not.
    NotCast,
    /// The summon cannot be made here ([`Game::unit_create_unit_refusal`]).
    CreateUnit(CreateUnitRefusal),
    /// The building cannot be made here ([`Game::unit_create_building_refusal`]).
    CreateBuilding(CreateBuildingRefusal),
    /// The spell's own requirement (its Python `req*`) is not met: the check that failed.
    Requirement(crate::ffh::spell_unmet::SpellUnmet),
    /// No valid target.
    NoTarget,
    /// None of the spell's effects applies here.
    NoEffect(NoEffect),
}

impl SpellRefusal {
    /// This game's: whether the refusal is of the moment, not of the place or of the unit: the
    /// immobile timer, the turn's cast, the gold, the player's disabled spellcasting, and a
    /// spell's own requirement that refused for this turn only (the caster has attacked, its
    /// commander or its equipment's holder has cast, the storm has moved, no technology is
    /// being researched). `CannotMove` is not one: its only source tests the unit type's moves. The unit panel lists a spell refused only for such a reason, disabled
    /// ([`Game::unit_cast_refusal_fresh`]), and hides one refused for any other.
    pub fn is_momentary(self) -> bool {
        use crate::ffh::spell_unmet::SpellUnmet;
        match self {
            SpellRefusal::Immobile(_) | SpellRefusal::HasCast | SpellRefusal::Gold(_) | SpellRefusal::Disabled => true,
            SpellRefusal::Requirement(r) => matches!(r, SpellUnmet::HasAttacked | SpellUnmet::CommanderHasCast | SpellUnmet::HolderHasCast | SpellUnmet::StormMoved | SpellUnmet::NoResearch),
            SpellRefusal::InBoats
            | SpellRefusal::CityGuard
            | SpellRefusal::BattleOnly
            | SpellRefusal::Aura
            | SpellRefusal::WonderOnly
            | SpellRefusal::Promotion(_)
            | SpellRefusal::UnitClass(_)
            | SpellRefusal::Unit(_)
            | SpellRefusal::UnitCombat(_)
            | SpellRefusal::Building(_)
            | SpellRefusal::BuildingOwned(_)
            | SpellRefusal::Civilization(_)
            | SpellRefusal::Corporation(_)
            | SpellRefusal::Improvement(_)
            | SpellRefusal::UnitReligion(_)
            | SpellRefusal::StateReligion(_)
            | SpellRefusal::Tech(_)
            | SpellRefusal::AlreadyConverted(_)
            | SpellRefusal::NoWorldSpells
            | SpellRefusal::CastOnce
            | SpellRefusal::Placed
            | SpellRefusal::RitualCharge(_)
            | SpellRefusal::SlaveTrade
            | SpellRefusal::Equipment
            | SpellRefusal::Level(_)
            | SpellRefusal::NotAlive
            | SpellRefusal::Duration
            | SpellRefusal::PromotionInStack(_)
            | SpellRefusal::UnitInStack(_)
            | SpellRefusal::Feature(..)
            | SpellRefusal::Water
            | SpellRefusal::Borders
            | SpellRefusal::City
            | SpellRefusal::Population(_)
            | SpellRefusal::OutpostFull
            | SpellRefusal::NotCast
            | SpellRefusal::CreateUnit(_)
            | SpellRefusal::CreateBuilding(_)
            | SpellRefusal::NoTarget
            | SpellRefusal::NoEffect(_) => false,
        }
    }
}

/// The mode of the cast gate (`Game::unit_cast_refusal_with`).
#[derive(Clone, Copy)]
struct CastCheck {
    /// C++ `bTestVisible`: a spell with `display_when_disabled` passes once its prerequisites do.
    test_visible: bool,
    /// A targeted spell needs a valid target.
    with_targets: bool,
    /// The checks of the moment are left out ([`Game::unit_cast_refusal_fresh`]).
    fresh: bool,
}

/// Why a spell cannot create its unit here (`Game::unit_create_unit_refusal`), a check of C++
/// `CvUnit::canCreateUnit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateUnitRefusal {
    /// A temporary unit does not create a unit of its own type.
    OwnKind,
    /// An enemy unit is visible on the plot.
    VisibleEnemy,
    /// The permanent summons are at their limit.
    PermanentLimit,
}

/// Why a spell cannot create its building here (`Game::unit_create_building_refusal`), a check
/// of C++ `CvUnit::canCreateBuilding`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateBuildingRefusal {
    /// Not in a city.
    NotInCity,
    /// The city has the building (at some tier) already.
    HasBuilding(BuildingType),
}

/// Which of a spell's effects did not apply ([`SpellRefusal::NoEffect`]): the effects whose
/// own gate refused (`unit_can_add_promotion`, ...), named when there is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoEffect {
    /// The spell has no effect that a gate checks, and none other.
    Nothing,
    /// No unit can gain the spell's promotion (its first).
    AddPromotion(PromotionType),
    /// No unit has the promotion the spell removes (its first).
    RemovePromotion(PromotionType),
    /// The spell's feature cannot be placed here.
    Feature(FeatureType),
    /// The spell's improvement cannot be placed here.
    Improvement(ImprovementType),
    /// The spell's religion cannot spread here.
    SpreadReligion(ReligionType),
    /// Nothing to dispel.
    Dispel,
    /// No unit to hold in place.
    Immobile,
    /// No unit to push.
    Push,
    /// Several effects, none of which applies.
    Several,
}

/// C++ `CvPlot::getPlotCity()` (`getCity(IDInfo)`: NULL for a deleted city).
fn live_plot_city(g: &Game, p: PlotIdx) -> Option<CityId> {
    g.map.plots[p].plot_city.filter(|&c| g.cities.contains(c))
}

/// C++ `CvUnit::getGroup()`: NULL without a group or when the group was deleted.
fn live_group(g: &Game, u: UnitId) -> Option<GroupId> {
    g.units[u].group.filter(|&grp| g.groups.contains(grp))
}

/// C++ `plot()->getX_INLINE(), plot()->getY_INLINE()` of a spell caster, read anew for every plot
/// of a spell's range. `None` once the caster was deleted or left the map (C++ would dereference
/// a deleted unit or a NULL plot); the spell effect stops there.
fn caster_xy(g: &Game, u: UnitId) -> Option<(i32, i32)> {
    if !g.units.contains(u) {
        return None;
    }
    let unit = &g.units[u];
    if unit.x == INVALID_PLOT_COORD || unit.y == INVALID_PLOT_COORD {
        return None;
    }
    Some((unit.x, unit.y))
}

/// C++ `isHasPromotion((PromotionTypes)GC.getDefineINT(..))`: C++ would read out of bounds for a
/// -1 define; here such a promotion is never held.
fn has_promotion_define(g: &Game, u: UnitId, define: i32) -> bool {
    opt_from_i32::<PromotionType>(define).map_or(false, |p| g.units[u].has_promotion[p])
}

/// A C++ walk over a plot's live unit list that fetches the next node before using the current
/// unit, while the loop body may move, kill or create units:
///
/// ```text
/// pUnitNode = pPlot->headUnitNode();
/// while (pUnitNode != NULL)
/// {
///     pLoopUnit = ::getUnit(pUnitNode->m_data);
///     pUnitNode = pPlot->nextUnitNode(pUnitNode);
///     ...
/// }
/// ```
///
/// Units that join the plot after the fetched node (`CvPlot::addUnit` keeps the unit-cycle
/// order) are visited; units that leave the plot before their turn are not. If the fetched node
/// itself leaves the plot meanwhile, C++ follows a deleted node (undefined behaviour); the walk
/// then resumes at the first unit after it (in the list it was fetched from) still on the plot.
struct PlotUnitWalk {
    plot: PlotIdx,
    /// C++ `pUnitNode`: the unit to visit next.
    next: Option<UnitId>,
    /// The plot's unit list when `next` was fetched.
    list: Vec<UnitId>,
}

impl PlotUnitWalk {
    fn new(g: &Game, plot: PlotIdx) -> PlotUnitWalk {
        let list = g.map.plots[plot].units.clone();
        PlotUnitWalk { plot, next: list.first().copied(), list }
    }

    /// The next unit to visit (C++ `pLoopUnit`); fetches the one after it (`nextUnitNode`).
    fn next_unit(&mut self, g: &Game) -> Option<UnitId> {
        let units = &g.map.plots[self.plot].units;
        let mut current = self.next?;
        if !units.contains(&current) {
            let i = self.list.iter().position(|&x| x == current)?;
            current = self.list[i + 1..].iter().copied().find(|x| units.contains(x))?;
        }
        let i = units.iter().position(|&x| x == current)?;
        self.next = units.get(i + 1).copied();
        self.list = units.clone();
        Some(current)
    }
}

impl Game {
    /// C++ `CvUnit::canSpellAutomate` (CvUnit.cpp:3827-3915).
    /// Sephi: human-only automatic spell casting (COMMAND_AUTOMATE_SPELL). C++ non-const;
    /// changes nothing.
    pub fn unit_can_spell_automate(&self, u: UnitId, spell: SpellType) -> bool {
        let d = self.d;
        let info = &d.spells[spell];
        let unit = &self.units[u];
        let owner = unit.owner;

        if !self.players[owner].human {
            return false;
        }

        if !info.allow_auto {
            return false;
        }

        if self.players[owner].disable_spellcasting > 0 {
            return false;
        }

        if let Some(current_spell) = unit.auto_spell_cast {
            return spell == current_spell;
        }
        let mut valid = true;
        // C++ quirk: the promotion prereqs are tested without a NO_PROMOTION check (an
        // out-of-bounds read for -1); a missing prereq counts as not held here. (No FfH2 spell
        // has bAllowAuto, so this is never reached with the shipped XML.)
        if !info.promotion_prereq1.map_or(false, |p| unit.has_promotion[p]) {
            valid = false;
        }
        if !info.promotion_prereq2.map_or(false, |p| unit.has_promotion[p]) {
            valid = false;
        }

        if let Some(unit_prereq) = info.unit_prereq {
            if unit.unit_type != unit_prereq {
                valid = false;
            }
        }

        if let Some(unit_class_prereq) = info.unit_class_prereq {
            if self.unit_get_unit_class_type(u) != unit_class_prereq {
                valid = false;
            }
        }

        if let Some(civilization_prereq) = info.civilization_prereq {
            if self.unit_get_civilization_type(u) != civilization_prereq {
                valid = false;
            }
        }

        if let Some(building_class) = info.building_class_owned_prereq {
            if self.players[owner].building_class_count[building_class] == 0 {
                valid = false;
            }
        }

        if let Some(religion_prereq) = info.religion_prereq {
            if unit.religion != Some(religion_prereq) {
                valid = false;
            }
        }

        if let Some(state_religion_prereq) = info.state_religion_prereq {
            // C++ quirk: compares the unit's religion, not the owner's state religion (canCast
            // checks the state religion).
            if unit.religion != Some(state_religion_prereq) {
                valid = false;
            }
        }

        valid
    }

    /// C++ `CvUnit::canCast` (CvUnit.cpp:13675-14101).
    /// C++ non-const; changes nothing (the FfH `req*` Python requirement functions have no side
    /// effects). The spell's `PyRequirement` goes through `crate::ffh`.
    pub fn unit_can_cast(&self, u: UnitId, spell: SpellType, test_visible: bool) -> bool {
        self.unit_cast_refusal_with(u, spell, CastCheck { test_visible, with_targets: true, fresh: false }).is_none()
    }

    /// This game's: [`Self::unit_can_cast`] without asking a targeted spell (`SpellInfo::target`)
    /// whether it has a valid target: for a caller that lists the targets itself
    /// (`unit_spell_targets`), once rather than for every unit it tries.
    pub fn unit_can_cast_untargeted(&self, u: UnitId, spell: SpellType, test_visible: bool) -> bool {
        self.unit_cast_refusal_with(u, spell, CastCheck { test_visible, with_targets: false, fresh: false }).is_none()
    }

    /// What casting `spell` costs player `p` in gold: its cost, and for a spell that converts its
    /// caster (the Doviello's upgrades, Drown) with the player's upgrade cost modifier, as an
    /// upgrade's price.
    pub fn player_spell_gold_cost(&self, p: PlayerId, spell: SpellType) -> i32 {
        let info = &self.d.spells[spell];
        let modifier = if info.convert_unit_type.is_some() { self.players[p].upgrade_cost_modifier } else { 0 };
        info.cost + info.cost * modifier / 100
    }

    /// Why unit `u` cannot cast `spell` ([`Self::unit_can_cast`]): the first check of C++
    /// `CvUnit::canCast` that fails, in its order; `None` when it can.
    pub fn unit_cast_refusal(&self, u: UnitId, spell: SpellType, test_visible: bool) -> Option<SpellRefusal> {
        self.unit_cast_refusal_with(u, spell, CastCheck { test_visible, with_targets: true, fresh: false })
    }

    /// This game's: why unit `u` could not cast `spell` where it stands even if it were fresh
    /// (the unit panel lists a spell only where this is `None` or momentary,
    /// [`SpellRefusal::is_momentary`]). The full gate ([`Self::unit_cast_refusal`] without
    /// `test_visible`, targets required) with the checks of the moment left out: the immobile
    /// timer, the turn's cast, the gold and the player's disabled spellcasting. A spell's own
    /// requirement can still refuse for the moment (has attacked, its commander has cast:
    /// [`SpellRefusal::is_momentary`]); for a targeted spell its targets are then asked all the
    /// same, and none gives [`SpellRefusal::NoTarget`].
    pub fn unit_cast_refusal_fresh(&self, u: UnitId, spell: SpellType) -> Option<SpellRefusal> {
        self.unit_cast_refusal_with(u, spell, CastCheck { test_visible: false, with_targets: true, fresh: true })
    }

    /// This game's: does unit `u`, in the city, keep the building `spell` creates (`requires_caster`:
    /// Wall of Stone, Hope, Inspiration, Unyielding Order)? It knows the spell, whatever keeps it
    /// from casting this turn (an immobile timer, its owner's spellcasting disabled).
    pub fn unit_keeps_building(&self, u: UnitId, spell: SpellType) -> bool {
        self.unit_cast_refusal_with(u, spell, CastCheck { test_visible: true, with_targets: true, fresh: true }).is_none()
    }

    fn unit_cast_refusal_with(&self, u: UnitId, spell: SpellType, check: CastCheck) -> Option<SpellRefusal> {
        let CastCheck { test_visible, with_targets, fresh } = check;
        let d = self.d;
        let info = &d.spells[spell];
        let unit = &self.units[u];
        let owner = unit.owner;
        // C++ `CvPlot* pPlot = plot();`, dereferenced (unchecked) only by the tests that need it.
        let unit_plot = self.unit_plot_opt(u);
        let plot = || unit_plot.expect("CvUnit::canCast: unit is not on the map");

        if !fresh && self.unit_get_immobile_timer(u) > 0 {
            return Some(SpellRefusal::Immobile(self.unit_get_immobile_timer(u)));
        }
        // This game's (docs/NAVAL.md, 3.2): no casting in boats.
        if self.unit_is_in_boats(u) {
            return Some(SpellRefusal::InBoats);
        }
        // City guards (docs/SIEGES.md) take no orders, a spell's among them.
        if self.unit_is_city_guard(u) {
            return Some(SpellRefusal::CityGuard);
        }
        // This game's: a battle-only spell (Fireball) is its caster's spell in a formation battle,
        // never cast on the map (docs/ENGAGEMENTS.md).
        if info.battle_only {
            return Some(SpellRefusal::BattleOnly);
        }
        // This game's: a battle summon (a temporary summon spell) calls its unit into its caster's
        // battles only (docs/ENGAGEMENTS.md, "Summons").
        if info.battle_summon {
            return Some(SpellRefusal::BattleOnly);
        }
        // This game's (docs/PORTING.md, "Spells without micromanagement"): an aura is never cast
        // (`Game::player_sync_auras`), and a sphere buff a battle charm replaced is the map
        // Wonder's only.
        if info.aura {
            return Some(SpellRefusal::Aura);
        }
        if info.wonder_outcome {
            return Some(SpellRefusal::WonderOnly);
        }
        // Change from FFH2: C++ refuses a spell without `bAllowAI` to every AI player. That is AI
        // policy, applied by the AIs themselves (ffh-ai casts such a spell only where it has logic
        // for it; docs/PORTING.md, "Changes from FFH2"), so the rule is the same for every player.
        if let Some(promotion) = info.promotion_prereq1 {
            if !unit.has_promotion[promotion] {
                return Some(SpellRefusal::Promotion(promotion));
            }
        }
        if let Some(promotion) = info.promotion_prereq2 {
            if !unit.has_promotion[promotion] {
                return Some(SpellRefusal::Promotion(promotion));
            }
        }
        if let Some(unit_class_prereq) = info.unit_class_prereq {
            if self.unit_get_unit_class_type(u) != unit_class_prereq {
                return Some(SpellRefusal::UnitClass(unit_class_prereq));
            }
        }
        if let Some(unit_prereq) = info.unit_prereq {
            if unit.unit_type != unit_prereq {
                return Some(SpellRefusal::Unit(unit_prereq));
            }
        }
        if let Some(unit_combat_prereq) = info.unit_combat_prereq {
            if self.unit_get_unit_combat_type(u) != Some(unit_combat_prereq) {
                return Some(SpellRefusal::UnitCombat(unit_combat_prereq));
            }
        }
        if let Some(building_prereq) = info.building_prereq {
            if !self.plot_is_city(plot(), false, None) {
                return Some(SpellRefusal::Building(building_prereq));
            }
            if let Some(city) = live_plot_city(self, plot()) {
                if self.city_num_building(city, building_prereq) == 0 {
                    return Some(SpellRefusal::Building(building_prereq));
                }
            }
        }
        if let Some(building_class) = info.building_class_owned_prereq {
            if self.players[owner].building_class_count[building_class] == 0 {
                return Some(SpellRefusal::BuildingOwned(building_class));
            }
        }
        if let Some(civilization_prereq) = info.civilization_prereq {
            if self.unit_get_civilization_type(u) != civilization_prereq {
                return Some(SpellRefusal::Civilization(civilization_prereq));
            }
        }
        if let Some(corporation_prereq) = info.corporation_prereq {
            if !self.plot_is_city(plot(), false, None) {
                return Some(SpellRefusal::Corporation(corporation_prereq));
            }
            if let Some(city) = live_plot_city(self, plot()) {
                if !self.cities[city].has_corporation[corporation_prereq] {
                    return Some(SpellRefusal::Corporation(corporation_prereq));
                }
            }
        }
        if let Some(improvement_prereq) = info.improvement_prereq {
            if self.map.plots[plot()].improvement_type != Some(improvement_prereq) {
                return Some(SpellRefusal::Improvement(improvement_prereq));
            }
        }
        if let Some(religion_prereq) = info.religion_prereq {
            if unit.religion != Some(religion_prereq) {
                return Some(SpellRefusal::UnitReligion(religion_prereq));
            }
        }
        if let Some(state_religion_prereq) = info.state_religion_prereq {
            if self.player_get_state_religion(owner) != Some(state_religion_prereq) {
                return Some(SpellRefusal::StateReligion(state_religion_prereq));
            }
        }
        if let Some(tech_prereq) = info.tech_prereq {
            if !self.team_is_has_tech(self.unit_get_team(u), Some(tech_prereq)) {
                return Some(SpellRefusal::Tech(tech_prereq));
            }
        }
        if let Some(convert_unit_type) = info.convert_unit_type {
            if unit.unit_type == convert_unit_type {
                return Some(SpellRefusal::AlreadyConverted(convert_unit_type));
            }
        }
        // This game's (docs/CARDS.md, "World rituals"): a world spell is no longer once a game;
        // it spends a charge of its ritual (`ritual_charge`, below).
        if info.global && self.is_option(GameOptionType::GAMEOPTION_NO_WORLD_SPELLS) {
            return Some(SpellRefusal::NoWorldSpells);
        }
        // This game's: a card's world spell is cast once a game by the team that knows the card,
        // with its own flag (docs/CARDS.md), never the civilization's world spell.
        if info.once && self.player_cast_once(owner, spell) {
            return Some(SpellRefusal::CastOnce);
        }
        // This game's (docs/CARDS.md, `ritual_charge`): a ritual's spell is cast from a city of its
        // owner holding a charge of the ritual; a world spell by any unit of an owner holding one.
        // A world spell the player places (`place_on_charge`: Wellspring) is never a unit's
        // cast: `Game::player_place`.
        if info.place_on_charge {
            return Some(SpellRefusal::Placed);
        }
        if let Some(ritual) = info.ritual_charge {
            if !self.unit_has_ritual_charge(u, ritual) {
                return Some(SpellRefusal::RitualCharge(ritual));
            }
        }
        if info.prereq_slave_trade && !self.player_is_slave_trade(owner) {
            return Some(SpellRefusal::SlaveTrade);
        }
        if d.units[unit.unit_type].equipment_promotion.is_some() {
            // C++ compares `getUnitClassPrereq()` (-1 when unset) with the unit's class.
            if info.unit_class_prereq != Some(self.unit_get_unit_class_type(u)) {
                return Some(SpellRefusal::Equipment);
            }
        }
        if info.caster_min_level != 0 && unit.level < info.caster_min_level {
            return Some(SpellRefusal::Level(info.caster_min_level));
        }
        if info.caster_must_be_alive && !self.unit_is_alive(u) {
            return Some(SpellRefusal::NotAlive);
        }
        if info.caster_no_duration && unit.duration != 0 {
            return Some(SpellRefusal::Duration);
        }
        if !fresh && self.players[owner].disable_spellcasting > 0 && !info.ability {
            return Some(SpellRefusal::Disabled);
        }
        if let Some(promotion) = info.promotion_in_stack_prereq {
            if unit.has_promotion[promotion] {
                return Some(SpellRefusal::PromotionInStack(promotion));
            }
            let mut valid = false;
            for &loop_unit in &self.map.plots[plot()].units {
                if self.units[loop_unit].has_promotion[promotion] && owner == self.units[loop_unit].owner {
                    valid = true;
                }
            }
            if !valid {
                return Some(SpellRefusal::PromotionInStack(promotion));
            }
        }
        if let Some(unit_in_stack) = info.unit_in_stack_prereq {
            if unit.unit_type == unit_in_stack {
                return Some(SpellRefusal::UnitInStack(unit_in_stack));
            }
            let mut valid = false;
            for &loop_unit in &self.map.plots[plot()].units {
                let other = &self.units[loop_unit];
                if other.unit_type == unit_in_stack && owner == other.owner && !other.death_delay {
                    valid = true;
                }
            }
            if !valid {
                return Some(SpellRefusal::UnitInStack(unit_in_stack));
            }
        }
        if test_visible && info.display_when_disabled {
            return None;
        }
        if let Some(feature_prereq1) = info.feature_or_prereq1 {
            let feature = self.map.plots[plot()].feature_type;
            if feature != Some(feature_prereq1) && (info.feature_or_prereq2.is_none() || feature != info.feature_or_prereq2) {
                return Some(SpellRefusal::Feature(feature_prereq1, info.feature_or_prereq2));
            }
        }
        if !fresh && !info.ignore_has_casted && unit.has_casted {
            return Some(SpellRefusal::HasCast);
        }
        if info.adjacent_to_water_only && !self.plot_is_adjacent_to_water(plot()) {
            return Some(SpellRefusal::Water);
        }
        if info.in_borders_only && self.map.plots[plot()].owner != Some(owner) {
            return Some(SpellRefusal::Borders);
        }
        if info.in_city_only && !self.plot_is_city(plot(), false, None) {
            return Some(SpellRefusal::City);
        }
        if info.change_population != 0 {
            if !self.plot_is_city(plot(), false, None) {
                return Some(SpellRefusal::City);
            }
            if let Some(city) = live_plot_city(self, plot()) {
                if self.cities[city].population <= -info.change_population {
                    return Some(SpellRefusal::Population(-info.change_population));
                }
                // This game's: a full outpost gains nobody (`city_set_population`).
                if info.change_population > 0 && self.city_outpost_full(city) {
                    return Some(SpellRefusal::OutpostFull);
                }
            }
        }
        let cost = self.unit_spell_gold_cost(u, spell);
        if cost != 0 && !fresh && self.players[owner].gold < cost {
            return Some(SpellRefusal::Gold(cost));
        }
        if info.remove_has_casted {
            if !unit.has_casted {
                return Some(SpellRefusal::NotCast);
            }
            if unit.duration > 0 {
                return Some(SpellRefusal::Duration);
            }
        }
        if info.create_unit_type.is_some() {
            if let Some(r) = self.unit_create_unit_refusal(u, spell) {
                return Some(SpellRefusal::CreateUnit(r));
            }
        }
        if info.create_building_type.is_some() {
            if let Some(r) = self.unit_create_building_refusal(u, spell) {
                return Some(SpellRefusal::CreateBuilding(r));
            }
        }
        // This game's: a targeted spell needs a valid target (docs/DECKS.md, "Remote targeting").
        if info.target.is_some() {
            let mut unmet = None;
            if !info.py_requirement.is_empty() {
                if let Some(r) = self.py_cast_unmet(u, spell) {
                    // (Fresh: a momentary requirement waits on the targets.)
                    if !(fresh && SpellRefusal::Requirement(r).is_momentary()) {
                        return Some(SpellRefusal::Requirement(r));
                    }
                    unmet = Some(SpellRefusal::Requirement(r));
                }
            }
            if with_targets && self.unit_spell_targets(u, spell).is_empty() {
                return Some(SpellRefusal::NoTarget);
            }
            return unmet;
        }
        if !info.py_requirement.is_empty() {
            // Python `canCast(pCaster, eSpell)` decides alone once the XML prereqs pass.
            return self.py_cast_unmet(u, spell).map(SpellRefusal::Requirement);
        }
        if info.remove_has_casted && unit.has_casted {
            return None;
        }
        if info.add_promotion_type1.is_some() && self.unit_can_add_promotion(u, spell) {
            return None;
        }
        if info.remove_promotion_type1.is_some() && self.unit_can_remove_promotion(u, spell) {
            return None;
        }
        if info.convert_unit_type.is_some() {
            return None;
        }
        if info.create_feature_type.is_some() && self.unit_can_create_feature(u, spell) {
            return None;
        }
        if info.create_improvement_type.is_some() && self.unit_can_create_improvement(u, spell) {
            return None;
        }
        if info.spread_religion.is_some() && self.unit_can_spread_religion(u, spell) {
            return None;
        }
        if info.create_building_type.is_some() {
            return None;
        }
        if info.create_unit_type.is_some() {
            return None;
        }
        if info.damage != 0 {
            return None;
        }
        if info.dispel && self.unit_can_dispel(u, spell) {
            return None;
        }
        if info.immobile_turns > 0 && self.unit_can_immobile(u, spell) {
            return None;
        }
        if info.push && self.unit_can_push(u, spell) {
            return None;
        }
        if info.change_population > 0 {
            return None;
        }
        // A spell that pays its caster (Sell a Slave) has an effect: the gold.
        if info.cost < 0 {
            return None;
        }
        if !info.py_result.is_empty() {
            return None;
        }
        // Every effect of the spell has a gate (the effects without one returned above), and
        // every gate refused: name the effect when there is one.
        let gated = [
            info.add_promotion_type1.map(NoEffect::AddPromotion),
            info.remove_promotion_type1.map(NoEffect::RemovePromotion),
            info.create_feature_type.map(NoEffect::Feature),
            info.create_improvement_type.map(NoEffect::Improvement),
            info.spread_religion.map(NoEffect::SpreadReligion),
            info.dispel.then_some(NoEffect::Dispel),
            (info.immobile_turns > 0).then_some(NoEffect::Immobile),
            info.push.then_some(NoEffect::Push),
        ];
        let mut effects = gated.into_iter().flatten();
        Some(SpellRefusal::NoEffect(match (effects.next(), effects.next()) {
            (None, _) => NoEffect::Nothing,
            (Some(one), None) => one,
            (Some(_), Some(_)) => NoEffect::Several,
        }))
    }

    /// C++ `CvUnit::canCreateUnit` (CvUnit.cpp:14103-14140).
    pub fn unit_can_create_unit(&self, u: UnitId, spell: SpellType) -> bool {
        self.unit_create_unit_refusal(u, spell).is_none()
    }

    /// Why unit `u` cannot create the unit of `spell` ([`Self::unit_can_create_unit`]): the
    /// first check that fails; `None` when it can.
    pub fn unit_create_unit_refusal(&self, u: UnitId, spell: SpellType) -> Option<CreateUnitRefusal> {
        let d = self.d;
        let info = &d.spells[spell];
        let unit = &self.units[u];
        let owner = unit.owner;

        // to prevent summons summoning spinlocks
        if unit.duration > 0 && info.create_unit_type == Some(unit.unit_type) {
            return Some(CreateUnitRefusal::OwnKind);
        }
        // keeps invisible units from CtDing summoning on top of enemies
        if self.plot_is_visible_enemy_unit(self.unit_plot(u), owner) {
            return Some(CreateUnitRefusal::VisibleEnemy);
        }
        if info.permanent_unit_create {
            let mut count = 0;
            for &loop_unit in &self.players[owner].units {
                let other = &self.units[loop_unit];
                if info.promotion_prereq1.map_or(true, |p| other.has_promotion[p])
                    && info.promotion_prereq2.map_or(true, |p| other.has_promotion[p])
                    && info.religion_prereq.map_or(true, |r| other.religion == Some(r))
                {
                    count += 1;
                }
            }
            // C++ reads `GC.getUnitInfo(NO_UNIT)` (out of bounds) for a spell that creates no
            // unit; canCast only asks for spells that do.
            if let Some(create_unit_type) = info.create_unit_type {
                let unit_class = d.units[create_unit_type].unit_class_type.expect("CvUnitInfo without a unit class");
                if count <= self.players[owner].unit_class_count[unit_class] {
                    return Some(CreateUnitRefusal::PermanentLimit);
                }
            }
        }
        None
    }

    /// C++ `CvUnit::canAddPromotion` (CvUnit.cpp:14142-14234).
    /// C++ non-const; changes nothing.
    pub fn unit_can_add_promotion(&self, u: UnitId, spell: SpellType) -> bool {
        let d = self.d;
        let info = &d.spells[spell];
        let promotions = [info.add_promotion_type1, info.add_promotion_type2, info.add_promotion_type3];
        if info.buff_caster_only {
            for promotion in promotions.into_iter().flatten() {
                if !self.units[u].has_promotion[promotion] {
                    return true;
                }
            }
            return false;
        }
        let (x, y) = self.map.xy(self.unit_plot(u));
        let range = info.range;
        for i in -range..=range {
            for j in -range..=range {
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                for &loop_unit in &self.map.plots[loop_plot].units {
                    if !self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        for promotion in promotions.into_iter().flatten() {
                            if let Some(unit_combat) = self.unit_get_unit_combat_type(loop_unit) {
                                if d.promotions[promotion].unit_combat[unit_combat] && !self.units[loop_unit].has_promotion[promotion] {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
        }
        false
    }

    /// C++ `CvUnit::canCreateBuilding` (CvUnit.cpp:14236-14247).
    pub fn unit_can_create_building(&self, u: UnitId, spell: SpellType) -> bool {
        self.unit_create_building_refusal(u, spell).is_none()
    }

    /// Why unit `u` cannot create the building of `spell` ([`Self::unit_can_create_building`]):
    /// the first check that fails; `None` when it can.
    pub fn unit_create_building_refusal(&self, u: UnitId, spell: SpellType) -> Option<CreateBuildingRefusal> {
        let plot = self.unit_plot(u);
        if !self.plot_is_city(plot, false, None) {
            return Some(CreateBuildingRefusal::NotInCity);
        }
        // C++ reads `getNumBuilding(NO_BUILDING)` (out of bounds) for a spell that creates no
        // building; canCast and cast only ask for spells that do.
        if let (Some(city), Some(building)) = (live_plot_city(self, plot), self.d.spells[spell].create_building_type) {
            if self.city_num_building(city, building) > 0 {
                return Some(CreateBuildingRefusal::HasBuilding(building));
            }
        }
        None
    }

    /// C++ `CvUnit::canCreateFeature` (CvUnit.cpp:14249-14271).
    pub fn unit_can_create_feature(&self, u: UnitId, spell: SpellType) -> bool {
        let d = self.d;
        let feature = d.spells[spell].create_feature_type;
        let plot = self.unit_plot(u);
        if self.plot_is_city(plot, false, None) {
            return false;
        }
        if !self.plot_can_have_feature(plot, feature) {
            return false;
        }
        if self.map.plots[plot].feature_type.is_some() {
            return false;
        }
        if self.map.plots[plot].improvement_type.is_some() {
            let civilization = self.unit_get_civilization_type(u);
            // C++ reads `isMaintainFeatures(NO_FEATURE)` (out of bounds) for a spell that creates
            // no feature; canCast and cast only ask for spells that do.
            if !feature.map_or(false, |f| d.civilizations[civilization].maintain_features[f]) {
                return false;
            }
        }
        true
    }

    /// C++ `CvUnit::canCreateImprovement` (CvUnit.cpp:14273-14288).
    pub fn unit_can_create_improvement(&self, u: UnitId, spell: SpellType) -> bool {
        let plot = self.unit_plot(u);
        if self.plot_is_city(plot, false, None) {
            return false;
        }
        // C++ passes `NO_IMPROVEMENT` to `canHaveImprovement` (out-of-bounds reads) for a spell
        // that creates no improvement; canCast and cast only ask for spells that do.
        let Some(improvement) = self.d.spells[spell].create_improvement_type else {
            return false;
        };
        if !self.plot_can_have_improvement(plot, improvement, None, false) {
            return false;
        }
        if self.map.plots[plot].improvement_type.is_some() {
            return false;
        }
        // Not in FFH2: Smoke on a plot in Flames, which it only turns into (Blaze), does nothing.
        let becomes = self.d.improvements[improvement].feature_upgrade;
        if becomes.is_some() && self.map.plots[plot].feature_type == becomes {
            return false;
        }
        true
    }

    /// C++ `CvUnit::canDispel` (CvUnit.cpp:14290-14330).
    /// C++ non-const; changes nothing.
    pub fn unit_can_dispel(&self, u: UnitId, spell: SpellType) -> bool {
        let d = self.d;
        let range = d.spells[spell].range;
        let team = self.unit_get_team(u);
        let (x, y) = self.map.xy(self.unit_plot(u));
        for i in -range..=range {
            for j in -range..=range {
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                for &loop_unit in &self.map.plots[loop_plot].units {
                    if !self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        for promotion in d.promotions.keys() {
                            if self.units[loop_unit].has_promotion[promotion] {
                                let promotion_info = &d.promotions[promotion];
                                if promotion_info.dispellable {
                                    if (promotion_info.ai_weight < 0 && self.unit_get_team(loop_unit) == team)
                                        || (promotion_info.ai_weight > 0 && self.unit_is_enemy(loop_unit, Some(team), None))
                                    {
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        false
    }

    /// C++ `CvUnit::canImmobile` (CvUnit.cpp:14332-14359).
    /// C++ non-const; changes nothing.
    pub fn unit_can_immobile(&self, u: UnitId, spell: SpellType) -> bool {
        // As `unit_cast_immobile`: not the caster's own plot, nor a unit held already (C++ counted both).
        let range = self.d.spells[spell].range;
        let (x, y) = self.map.xy(self.unit_plot(u));
        for i in -range..=range {
            for j in -range..=range {
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                if self.map.xy(loop_plot) == (x, y) {
                    continue;
                }
                for &loop_unit in &self.map.plots[loop_plot].units {
                    if !self.unit_is_immune_to_spell(loop_unit, u, spell) && self.unit_get_immobile_timer(loop_unit) == 0 {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// C++ `CvUnit::canPush` (CvUnit.cpp:14361-14391).
    /// C++ non-const; changes nothing.
    pub fn unit_can_push(&self, u: UnitId, spell: SpellType) -> bool {
        // C++ quirk: the caster's own plot counts here although `castPush` skips it.
        let range = self.d.spells[spell].range;
        let (x, y) = self.map.xy(self.unit_plot(u));
        for i in -range..=range {
            for j in -range..=range {
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                if !self.plot_is_city(loop_plot, false, None) {
                    for &loop_unit in &self.map.plots[loop_plot].units {
                        if !self.unit_is_immune_to_spell(loop_unit, u, spell) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// C++ `CvUnit::canRemovePromotion` (CvUnit.cpp:14393-14482).
    /// C++ non-const; changes nothing.
    pub fn unit_can_remove_promotion(&self, u: UnitId, spell: SpellType) -> bool {
        let d = self.d;
        let info = &d.spells[spell];
        let promotions = [info.remove_promotion_type1, info.remove_promotion_type2, info.remove_promotion_type3];
        let plot = self.unit_plot(u);
        if info.buff_caster_only {
            for promotion in promotions.into_iter().flatten() {
                if self.units[u].has_promotion[promotion] {
                    return true;
                }
            }
            return false;
        }
        let (x, y) = self.map.xy(plot);
        let range = info.range;
        for i in -range..=range {
            for j in -range..=range {
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                for &loop_unit in &self.map.plots[loop_plot].units {
                    if !self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        for promotion in promotions.into_iter().flatten() {
                            if self.units[loop_unit].has_promotion[promotion] {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    /// C++ `CvUnit::canSpreadReligion` (CvUnit.cpp:14484-14501).
    pub fn unit_can_spread_religion(&self, u: UnitId, spell: SpellType) -> bool {
        let Some(religion) = self.d.spells[spell].spread_religion else {
            return false;
        };
        let Some(city) = live_plot_city(self, self.unit_plot(u)) else {
            return false;
        };
        if self.cities[city].has_religion[religion] {
            return false;
        }
        true
    }

    /// C++ `CvUnit::cast` (CvUnit.cpp:14503-14675).
    /// Runs the spell's `PyResult` through `crate::ffh` and the built-in effects below.
    pub fn unit_cast(&mut self, u: UnitId, spell: SpellType) {
        if !self.telemetry.on() {
            return self.unit_cast_inner(u, spell);
        }
        let snap = self.tel_cast_begin(u, spell);
        self.tel_ctx_push("spell");
        self.unit_cast_inner(u, spell);
        self.tel_ctx_pop();
        self.tel_cast_end(snap);
    }

    /// This game's: the valid targets of a targeted spell (`SpellInfo::target`) for caster `u`,
    /// from its `py_targets`; empty for a spell without one.
    pub fn unit_spell_targets(&self, u: UnitId, spell: SpellType) -> Vec<crate::structs::SpellTarget> {
        if self.d.spells[spell].target.is_none() {
            return Vec::new();
        }
        self.py_spell_targets(u, spell)
    }

    /// This game's: can `u` cast the targeted spell at `target` now?
    pub fn unit_can_cast_at(&self, u: UnitId, spell: SpellType, target: crate::structs::SpellTarget) -> bool {
        self.unit_can_cast_untargeted(u, spell, false) && self.unit_spell_targets(u, spell).contains(&target)
    }

    /// This game's: casts a targeted spell at `target` (its result reads `spell_target`). The
    /// caller checks `unit_can_cast_at`.
    pub fn unit_cast_at(&mut self, u: UnitId, spell: SpellType, target: crate::structs::SpellTarget) {
        self.with_spell_target(Some(target), |g| g.unit_cast(u, spell));
    }

    /// This game's: target `target` of spell `spell` cast by `caster`, named for people: a plot's
    /// terrain (and feature) with its coordinates, a city's name, a unit's name and level, a
    /// player's name, or a choice's name from the spell's `py_target_label` ("Option n" without
    /// one). For the other kinds, the label callback may add to the name (`Name: Price: 450 gold`).
    pub fn spell_target_label(&self, caster: UnitId, spell: SpellType, target: crate::structs::SpellTarget) -> String {
        use crate::structs::SpellTarget;
        let d = self.d;
        let text = |key: &str| d.text.name(key).to_string();
        let name = match target {
            SpellTarget::Plot(p) => {
                let plot = &self.map.plots[p];
                let (x, y) = self.map.xy(p);
                // This game's Sea Ice is named for itself, not for its snow.
                let mut s = if plot.sea_ice { text("TXT_KEY_SEA_ICE") } else { plot.terrain_type.map_or_else(String::new, |t| text(&d.terrains[t].base.description)) };
                if let Some(f) = plot.feature_type {
                    s.push_str(", ");
                    s.push_str(&text(&d.features[f].base.description));
                }
                format!("{s} ({x}, {y})")
            }
            SpellTarget::City(c) => self.cities.get(c).map_or_else(|| format!("City {}", c.0), |city| text(&city.name)),
            SpellTarget::Unit(t) => match self.units.get(t) {
                Some(unit) => {
                    // Keep the unit type visible in a list of recruits.
                    let name = if unit.name.is_empty() {
                        text(&d.units[unit.unit_type].base.description)
                    } else if unit.sex != super::UnitSex::Unspecified {
                        self.unit_get_name(t)
                    } else {
                        text(&unit.name)
                    };
                    let whose = if self.units.get(caster).is_some_and(|c| c.owner == unit.owner) { String::new() } else { format!(" ({})", text(&self.player_get_name(unit.owner))) };
                    format!("{name}, level {}{whose}", unit.level)
                }
                None => format!("Unit {}", t.0),
            },
            SpellTarget::Player(p) => text(&self.player_get_name(p)),
            SpellTarget::Choice(i) => return self.py_spell_target_label(caster, spell, target).unwrap_or_else(|| format!("Option {i}")),
        };
        // The spell's label callback may add to the target's name (a city's price).
        match self.py_spell_target_label(caster, spell, target) {
            Some(extra) if !extra.is_empty() => format!("{name}: {extra}"),
            _ => name,
        }
    }

    /// The plot a choice target `choice` of `spell` is on, for a choice spell whose choices are
    /// plots with an option each (Wellspring: a plot and a mana type); `None` for the others. The
    /// client picks the plot on the map, then the option.
    pub fn spell_choice_plot(&self, spell: SpellType, choice: i32) -> Option<PlotIdx> {
        let call = crate::ffh::pycall::PyCall::parse(&self.d.spells[spell].py_targets)?;
        match call.name.as_str() {
            "targetsWellspring" => crate::ffh::world_ritual_spells::small::wellspring_decode(self, choice).map(|(q, _)| q),
            _ => None,
        }
    }

    /// Whether `p`'s team has cast the card world spell `spell` (`SpellInfo::once`): a card is its
    /// team's (`team_set_has_tech`), so its world spell is cast once a game by the team, whichever
    /// member casts it (each caster's own record is `Player::once_spells`).
    pub fn player_cast_once(&self, p: PlayerId, spell: SpellType) -> bool {
        let team = self.players[p].team;
        self.player_ids().any(|q| self.players[q].team == team && self.players[q].once_spells.contains(&spell))
    }

    fn unit_cast_inner(&mut self, u: UnitId, spell: SpellType) {
        let d = self.d;
        let info = &d.spells[spell];
        // A targeted spell is cast only at a target (`unit_cast_at`).
        if info.target.is_some() && self.spell_target.is_none() {
            return;
        }

        if info.has_casted {
            self.units[u].has_casted = true;
        }
        // This game's: an empire's action (`world_action`: Steer the Storm) is not the unit's
        // cast, so it keeps its Hidden.
        for promotion in d.promotions.keys() {
            if !info.world_action && self.units[u].has_promotion[promotion] && d.promotions[promotion].removed_by_casting {
                self.unit_set_has_promotion(u, promotion, false);
                // Losing PROMOTION_HIDDEN next to an enemy withdraws the caster, or deletes it
                // when no plot is free (C++ then reads the deleted unit).
                if !self.units.contains(u) {
                    return;
                }
            }
        }
        if info.once {
            let owner = self.units[u].owner;
            self.players[owner].once_spells.push(spell);
            let turn = self.game_turn();
            self.log.msg(turn, Some(owner), || format!("Card spell: {}", d.text.name(&info.base.description)));
        }
        // This game's (docs/CARDS.md, `ritual_charge`): the cast spends the city's charge.
        if let Some(ritual) = info.ritual_charge {
            self.unit_spend_ritual_charge(u, ritual);
        }
        if info.global {
            let owner = self.units[u].owner;
            self.players[owner].world_spell_casts += 1;
            // UI: TXT_KEY_MESSAGE_GLOBAL_SPELL to every alive civ player.
            let turn = self.game_turn();
            self.log.msg(turn, Some(owner), || format!("World spell: {}", d.text.name(&info.base.description)));
        }
        let miscast_chance = info.miscast_chance + d.units[self.units[u].unit_type].miscast_chance;
        if miscast_chance > 0 && self.soren_rand_num(100, "Miscast") < miscast_chance {
            if !info.py_miscast.is_empty() {
                self.py_miscast(u, spell);
            }
            // UI: TXT_KEY_MESSAGE_SPELL_MISCAST, selection buttons.
            let turn = self.game_turn();
            let owner = self.units.get(u).map(|unit| unit.owner);
            self.log.msg(turn, owner, || format!("Miscast: {}", d.text.name(&info.base.description)));
            return;
        }
        // A delayed spell is cast again by `setImmobileTimer` when the timer runs out; that cast
        // repeats everything above (removed-by-casting promotions, a new "Miscast" roll).
        if info.delay > 0 {
            if self.units[u].delayed_spell.is_none() {
                // A targeted spell keeps its target for the cast at the end of the delay.
                self.units[u].delayed_spell_target = self.spell_target;
                self.unit_change_immobile_timer(u, info.delay);
                self.units[u].delayed_spell = Some(spell);
                // UI: selection buttons, cycle selection counter.
                return;
            }
            self.units[u].delayed_spell = None;
            self.units[u].delayed_spell_target = None;
        }
        if info.create_unit_type.is_some() {
            let unit_num = info.create_unit_num * self.unit_summon_count(u);
            for _ in 0..unit_num {
                if !self.units.contains(u) {
                    return;
                }
                self.unit_cast_create_unit(u, spell);
            }
        }
        if info.add_promotion_type1.is_some() {
            self.unit_cast_add_promotion(u, spell);
        }
        if !self.units.contains(u) {
            return;
        }
        if info.remove_promotion_type1.is_some() {
            self.unit_cast_remove_promotion(u, spell);
        }
        if !self.units.contains(u) {
            return;
        }
        if info.convert_unit_type.is_some() {
            // Kills the caster with delay: it stays on its plot until `doDelayedDeath`.
            self.unit_cast_convert_unit(u, spell);
        }
        if let Some(building) = info.create_building_type {
            if self.unit_can_create_building(u, spell) {
                if let Some(city) = live_plot_city(self, self.unit_plot(u)) {
                    // C++ `setNumRealBuilding(eBuilding, true)`.
                    self.city_set_num_real_building(city, building, 1);
                }
            }
        }
        if let Some(feature) = info.create_feature_type {
            if self.unit_can_create_feature(u, spell) {
                let plot = self.unit_plot(u);
                // C++ `setFeatureType(eFeature, -1)` (-1: a random art variety).
                self.plot_set_feature_type(plot, Some(feature));
            }
        }
        if let Some(improvement) = info.create_improvement_type {
            if self.unit_can_create_improvement(u, spell) {
                let plot = self.unit_plot(u);
                self.plot_set_improvement_type(plot, Some(improvement));
            }
        }
        if let Some(religion) = info.spread_religion {
            if self.unit_can_spread_religion(u, spell) {
                if let Some(city) = live_plot_city(self, self.unit_plot(u)) {
                    self.city_set_has_religion(city, religion, true, true, true);
                }
            }
        }
        if info.damage != 0 {
            self.unit_cast_damage(u, spell);
        }
        if info.immobile_turns != 0 {
            self.unit_cast_immobile(u, spell);
        }
        if info.push {
            self.unit_cast_push(u, spell);
        }
        if !self.units.contains(u) {
            return;
        }
        if info.remove_has_casted && self.units[u].duration == 0 {
            self.units[u].has_casted = false;
        }
        // `changeGold(-1 * iCost)`
        let owner = self.units[u].owner;
        let cost = self.unit_spell_gold_cost(u, spell);
        self.players[owner].gold -= cost;
        if info.change_population != 0 {
            // C++ dereferences `plot()->getPlotCity()` unchecked (canCast requires a city for
            // these spells); without a city nothing happens here.
            if let Some(city) = live_plot_city(self, self.unit_plot(u)) {
                self.city_change_population(city, info.change_population);
            }
        }
        if info.dispel {
            self.unit_cast_dispel(u, spell);
        }
        if !self.units.contains(u) {
            return;
        }
        // UI: when a human watches the plot, the spell effect (its angle comes from the async
        // rand), sound and message.
        if !info.py_result.is_empty() {
            self.py_cast(u, spell);
        }
        // UI: selection buttons.
        if info.sacrifice_caster {
            if !self.units.contains(u) {
                return;
            }
            // This game's: the sacrifice is final, however many times the unit is immortal.
            self.units[u].immortal = 0;
            self.unit_kill(u, true, None);
        }
    }

    /// C++ `CvUnit::castAddPromotion` (CvUnit.cpp:14677-14793).
    pub fn unit_cast_add_promotion(&mut self, u: UnitId, spell: SpellType) {
        let d = self.d;
        let info = &d.spells[spell];
        let promotions = [info.add_promotion_type1, info.add_promotion_type2, info.add_promotion_type3];
        if info.buff_caster_only {
            for promotion in promotions.into_iter().flatten() {
                if !self.units.contains(u) {
                    return;
                }
                self.unit_set_has_promotion(u, promotion, true);
            }
            return;
        }
        let range = info.range;
        let resistable = info.resistable;
        for i in -range..=range {
            for j in -range..=range {
                let Some((x, y)) = caster_xy(self, u) else {
                    return;
                };
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                let mut walk = PlotUnitWalk::new(self, loop_plot);
                while let Some(loop_unit) = walk.next_unit(self) {
                    if !self.units.contains(u) {
                        return;
                    }
                    if self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        continue;
                    }
                    if resistable && self.unit_is_resisted(loop_unit, u, spell) {
                        continue;
                    }
                    for promotion in promotions.into_iter().flatten() {
                        if !self.units.contains(loop_unit) {
                            break;
                        }
                        if let Some(unit_combat) = self.unit_get_unit_combat_type(loop_unit) {
                            if d.promotions[promotion].unit_combat[unit_combat] {
                                self.unit_set_has_promotion(loop_unit, promotion, true);
                            }
                        }
                    }
                }
            }
        }
    }

    /// C++ `CvUnit::castDamage` (CvUnit.cpp:14795-14838).
    pub fn unit_cast_damage(&mut self, u: UnitId, spell: SpellType) {
        let info = &self.d.spells[spell];
        let resistable = info.resistable;
        let damage = info.damage;
        let damage_limit = info.damage_limit;
        let damage_type = info.damage_type;
        let range = info.range;
        for i in -range..=range {
            for j in -range..=range {
                let Some((x, y)) = caster_xy(self, u) else {
                    return;
                };
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                // Not the caster's own plot.
                if self.map.xy(loop_plot) == (x, y) {
                    continue;
                }
                let mut walk = PlotUnitWalk::new(self, loop_plot);
                while let Some(loop_unit) = walk.next_unit(self) {
                    if !self.units.contains(u) {
                        return;
                    }
                    if self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        continue;
                    }
                    if resistable && self.unit_is_resisted(loop_unit, u, spell) {
                        continue;
                    }
                    let amount = (damage / 2) + self.soren_rand_num(damage, "doDamage");
                    self.unit_do_damage(loop_unit, amount, damage_limit, Some(u), damage_type, true);
                }
            }
        }
    }

    /// C++ `CvUnit::castDispel` (CvUnit.cpp:14840-14893).
    pub fn unit_cast_dispel(&mut self, u: UnitId, spell: SpellType) {
        let d = self.d;
        let info = &d.spells[spell];
        let resistable = info.resistable;
        let range = info.range;
        for i in -range..=range {
            for j in -range..=range {
                let Some((x, y)) = caster_xy(self, u) else {
                    return;
                };
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                let mut walk = PlotUnitWalk::new(self, loop_plot);
                while let Some(loop_unit) = walk.next_unit(self) {
                    if !self.units.contains(u) {
                        return;
                    }
                    if self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        continue;
                    }
                    let team = self.unit_get_team(u);
                    // Enemies lose their good dispellable promotions, everyone else the bad ones.
                    let enemy = self.unit_is_enemy(loop_unit, Some(team), None);
                    if enemy && resistable && self.unit_is_resisted(loop_unit, u, spell) {
                        continue;
                    }
                    for promotion in d.promotions.keys() {
                        let promotion_info = &d.promotions[promotion];
                        let dispel = if enemy { promotion_info.ai_weight > 0 } else { promotion_info.ai_weight < 0 };
                        if promotion_info.dispellable && dispel {
                            if !self.units.contains(loop_unit) {
                                break;
                            }
                            self.unit_set_has_promotion(loop_unit, promotion, false);
                        }
                    }
                }
            }
        }
    }

    /// C++ `CvUnit::castImmobile` (CvUnit.cpp:14895-14940).
    pub fn unit_cast_immobile(&mut self, u: UnitId, spell: SpellType) {
        let info = &self.d.spells[spell];
        let resistable = info.resistable;
        let immobile_turns = info.immobile_turns;
        let range = info.range;
        for i in -range..=range {
            for j in -range..=range {
                let Some((x, y)) = caster_xy(self, u) else {
                    return;
                };
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                // Not the caster's own plot.
                if self.map.xy(loop_plot) == (x, y) {
                    continue;
                }
                let mut walk = PlotUnitWalk::new(self, loop_plot);
                while let Some(loop_unit) = walk.next_unit(self) {
                    if !self.units.contains(u) {
                        return;
                    }
                    if self.unit_is_immune_to_spell(loop_unit, u, spell) || self.unit_get_immobile_timer(loop_unit) != 0 {
                        continue;
                    }
                    if resistable && self.unit_is_resisted(loop_unit, u, spell) {
                        continue;
                    }
                    self.unit_change_immobile_timer(loop_unit, immobile_turns);
                    // UI: TXT_KEY_MESSAGE_SPELL_IMMOBILE to both owners.
                }
            }
        }
    }

    /// C++ `CvUnit::castPush` (CvUnit.cpp:14942-14998).
    pub fn unit_cast_push(&mut self, u: UnitId, spell: SpellType) {
        let info = &self.d.spells[spell];
        let resistable = info.resistable;
        let range = info.range;
        for i in -range..=range {
            for j in -range..=range {
                let Some((x, y)) = caster_xy(self, u) else {
                    return;
                };
                // (C++ also computes an unused `iPushY`.)
                let loop_plot = self.plot_xy(x, y, i, j);
                let push_plot = self.plot_xy(x, y, i * 2, j * 2);
                // C++ quirk: `pLoopPlot->isCity()` runs before the NULL check, so the C++ crashes
                // when the range leaves the map; here such a plot is skipped. (No FfH2 spell pushes.)
                let Some(loop_plot) = loop_plot else {
                    continue;
                };
                if self.plot_is_city(loop_plot, false, None) {
                    continue;
                }
                let Some(push_plot) = push_plot else {
                    continue;
                };
                // Not the caster's own plot.
                if self.map.xy(loop_plot) == (x, y) {
                    continue;
                }
                let (push_x, push_y) = self.map.xy(push_plot);
                let mut walk = PlotUnitWalk::new(self, loop_plot);
                while let Some(loop_unit) = walk.next_unit(self) {
                    if !self.units.contains(u) {
                        return;
                    }
                    if !self.unit_can_move_into(loop_unit, push_plot, false, false, false) {
                        continue;
                    }
                    if self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        continue;
                    }
                    if resistable && self.unit_is_resisted(loop_unit, u, spell) {
                        continue;
                    }
                    // C++ `setXY(.., false, true, true)`: alone (not with its group).
                    self.unit_set_xy(loop_unit, push_x, push_y, false);
                    // UI: TXT_KEY_MESSAGE_SPELL_PUSH to both owners.
                }
            }
        }
    }

    /// C++ `CvUnit::castRemovePromotion` (CvUnit.cpp:15000-15080).
    pub fn unit_cast_remove_promotion(&mut self, u: UnitId, spell: SpellType) {
        let info = &self.d.spells[spell];
        let promotions = [info.remove_promotion_type1, info.remove_promotion_type2, info.remove_promotion_type3];
        if info.buff_caster_only {
            for promotion in promotions.into_iter().flatten() {
                if !self.units.contains(u) {
                    return;
                }
                self.unit_set_has_promotion(u, promotion, false);
            }
            return;
        }
        let range = info.range;
        let resistable = info.resistable;
        for i in -range..=range {
            for j in -range..=range {
                let Some((x, y)) = caster_xy(self, u) else {
                    return;
                };
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                let mut walk = PlotUnitWalk::new(self, loop_plot);
                while let Some(loop_unit) = walk.next_unit(self) {
                    if !self.units.contains(u) {
                        return;
                    }
                    if self.unit_is_immune_to_spell(loop_unit, u, spell) {
                        continue;
                    }
                    if resistable && self.unit_is_resisted(loop_unit, u, spell) {
                        continue;
                    }
                    for promotion in promotions.into_iter().flatten() {
                        // Losing invisibility can withdraw or delete the unit.
                        if !self.units.contains(loop_unit) {
                            break;
                        }
                        self.unit_set_has_promotion(loop_unit, promotion, false);
                    }
                }
            }
        }
    }

    /// C++ `CvUnit::castConvertUnit` (CvUnit.cpp:15082-15088).
    pub fn unit_cast_convert_unit(&mut self, u: UnitId, spell: SpellType) {
        // C++ `initUnit((UnitTypes)getConvertUnitType(), ..)`: only called for spells that convert.
        let Some(convert_unit_type) = self.d.spells[spell].convert_unit_type else {
            return;
        };
        // City guards (docs/SIEGES.md): their type follows their city's walls.
        if self.unit_is_city_guard(u) {
            return;
        }
        let unit = &self.units[u];
        let (owner, x, y, unit_ai) = (unit.owner, unit.x, unit.y, unit.ai_type);
        let new_unit = self.player_init_unit(owner, convert_unit_type, x, y, unit_ai, None);
        self.unit_convert(new_unit, u);
        self.unit_change_immobile_timer(new_unit, 1);
    }

    /// C++ `CvUnit::castCreateUnit` (CvUnit.cpp:15090-15175).
    /// In AI "summon suicide mode" the summon is flagged (`ai_suicide_summon`, groupflag); the C++
    /// then runs its `AI_update` at once, which is AI and omitted here (`Controller` has no hook
    /// for it).
    pub fn unit_cast_create_unit(&mut self, u: UnitId, spell: SpellType) {
        let info = &self.d.spells[spell];
        // C++ `initUnit((UnitTypes)getCreateUnitType(), ..)`: only called for spells that summon.
        let Some(create_unit_type) = info.create_unit_type else {
            return;
        };
        let how = SummonHow {
            permanent: info.permanent_unit_create,
            copy_casters_promotions: info.copy_casters_promotions,
            ability: info.ability,
            promotion: info.create_unit_promotion,
        };
        self.unit_summon(u, create_unit_type, how);
    }

    /// The body of `CvUnit::castCreateUnit`: unit `u` summons a `create_unit_type` as a spell
    /// with the fields `how` would (Wonder's Fireball calls it without a spell: Fire II's Fireball
    /// is a battle spell, docs/ENGAGEMENTS.md).
    pub fn unit_summon(&mut self, u: UnitId, create_unit_type: UnitType, how: SummonHow) {
        let owner = self.units[u].owner;
        let summon = self.unit_init_summon(u, create_unit_type, how);
        self.unit_do_turn(summon);
        if !self.units.contains(summon) || !self.units.contains(u) {
            return;
        }
        if !self.unit_is_human(u) {
            // BETTER AI (Better use of Summons) Sephi
            if self.players[owner].sum_sui_mode {
                if self.unit_can_move(summon) {
                    self.units[summon].ai_groupflag = GROUPFLAG_NONE;
                    self.units[summon].ai_suicide_summon = true;
                    // AI: `pUnit->AI_update()` (the summon acts at once).
                    self.ai_hook(owner, AiHook::UnitUpdate(summon));
                }
            } else if self.units[summon].unit_type.i() == self.d.defines.unit_fireball && self.unit_bombard(summon) {
                return;
            }
            if self.units[summon].duration > 0 && self.units[summon].moves > 0 {
                let group = live_group(self, u);
                self.unit_join_group(summon, group, true);
            }
        }
    }

    /// Unit `u`'s summon of a `create_unit_type` as a spell with the fields `how` would summon it,
    /// on `u`'s plot ([`Game::unit_summon`]'s first part; a battle's summons are made here too,
    /// docs/ENGAGEMENTS.md, "Summons"): the unit, its summoner, its duration (a temporary one) or
    /// its immobile turns (a permanent one), the caster's summon perks (or, copying them, its
    /// promotions), the spell's promotion and the owner's traits' summon promotions.
    pub fn unit_init_summon(&mut self, u: UnitId, create_unit_type: UnitType, how: SummonHow) -> UnitId {
        let d = self.d;
        let unit = &self.units[u];
        let (owner, x, y) = (unit.owner, unit.x, unit.y);
        let summon = self.player_init_unit(owner, create_unit_type, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
        self.units[summon].summoner = Some(u);
        if how.permanent {
            self.unit_change_immobile_timer(summon, 2);
        } else {
            self.unit_change_duration(summon, 2);
            if opt_to_i32(self.unit_get_special_unit_type(summon)) != d.defines.specialunit_spell {
                let summon_duration = self.players[owner].summon_duration;
                self.unit_change_duration(summon, summon_duration);
            }
            if self.plot_is_outside_borders_of(self.unit_plot(summon), self.unit_get_team(summon)) {
                // `changeNumOutsideUnits(-1)`: summons do not count as units outside the borders
                // (undoing the count `setXY` made; C++ tests only the plot's team, so a summon
                // in a vassal's land lowered the count for good).
                self.players[owner].num_outside_units += -1;
            }
        }
        for promotion in d.promotions.keys() {
            if self.units[u].has_promotion[promotion] {
                if how.copy_casters_promotions {
                    let promotion_info = &d.promotions[promotion];
                    // Commands borrow offensive passives once. A copy never acquires its
                    // caster’s career, defensive passives, growth or Chaos mutation. Nor Mutated,
                    // which would mutate the copy anew in every battle (docs/PORTING.md).
                    if promotion_info.training.is_none()
                        && !promotion_info.equipment
                        && !promotion_info.race
                        && promotion.i() != d.defines.great_commander_promotion
                        && promotion.i() != d.defines.mutated_promotion
                    {
                        self.unit_set_has_promotion(summon, promotion, true);
                    }
                }
                // BUGFfH (Denev 2009/10/08): summoning abilities that are not spells (e.g. Hire
                // Goblin) do not pass the summoner's perks on.
                else if !how.ability {
                    if let Some(perk) = d.promotions[promotion].promotion_summon_perk {
                        self.unit_set_has_promotion(summon, perk, true);
                    }
                }
            }
        }
        if let Some(promotion) = how.promotion {
            self.unit_set_has_promotion(summon, promotion, true);
        }
        summon
    }

    /// This game's: how many units caster `u` makes for each unit a summon spell makes (a map
    /// summon's `create_unit_num`, a battle summon's one before its command cap): doubled by Twincast and multiplied by
    /// its owner's traits' `summon_multiplier` (the Summoner trait's 2; the owner's decision,
    /// 2026-12-08, in place of Summoner's Bond).
    pub fn unit_summon_count(&self, u: UnitId) -> i32 {
        let d = self.d;
        let owner = self.units[u].owner;
        let mut n = 1 + self.unit_is_twincast(u) as i32;
        for t in d.traits.keys() {
            if self.players[owner].traits[t] && d.traits[t].summon_multiplier > 1 {
                n *= d.traits[t].summon_multiplier;
            }
        }
        n
    }

    /// C++ `CvUnit::isImmuneToSpell` (CvUnit.cpp:15197-15245).
    pub fn unit_is_immune_to_spell(&self, u: UnitId, caster: UnitId, spell: SpellType) -> bool {
        let info = &self.d.spells[spell];
        if self.unit_is_immune_to_magic(u) && !info.ability {
            return true;
        }
        let caster_team = self.unit_get_team(caster);
        if info.immune_team && self.unit_get_team(u) == caster_team {
            return true;
        }
        if info.immune_neutral && self.unit_get_team(u) != caster_team && !self.unit_is_enemy(u, Some(caster_team), None) {
            return true;
        }
        if info.immune_enemy && self.unit_is_enemy(u, Some(caster_team), None) {
            return true;
        }
        if info.immune_flying && self.unit_is_flying(u) {
            return true;
        }
        if info.immune_not_alive && !self.unit_is_alive(u) {
            return true;
        }
        false
    }

    /// C++ `CvUnit::changeDuration` (CvUnit.cpp:15267-15270).
    pub fn unit_change_duration(&mut self, u: UnitId, change: i32) {
        // C++ `setDuration(getDuration() + iChange)`.
        self.units[u].duration += change;
    }

    /// C++ `CvUnit::isAlive` (CvUnit.cpp:15282-15285).
    pub fn unit_is_alive(&self, u: UnitId) -> bool {
        // `alive` counts "not alive" sources (mechanical units, undead promotions, ...).
        self.units[u].alive == 0
    }

    /// C++ `CvUnit::changeAlive` (CvUnit.cpp:15287-15293).
    pub fn unit_change_alive(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].alive += change;
        }
    }

    /// C++ `CvUnit::isAIControl` (CvUnit.cpp:15295-15298).
    /// This game's: never a unit that cannot attack, defensive only or of attack 0 (the AI's block
    /// does nothing with one). Asked here, not taken off the count, which goes down with the promotion.
    pub fn unit_is_ai_control(&self, u: UnitId) -> bool {
        self.units[u].ai_control > 0 && !self.unit_is_only_defensive(u) && self.unit_attack_rating(u) > 0
    }

    /// C++ `CvUnit::changeAIControl` (CvUnit.cpp:15300-15306).
    pub fn unit_change_ai_control(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].ai_control += change;
        }
    }

    /// C++ `CvUnit::isBoarding` (CvUnit.cpp:15308-15311).
    pub fn unit_is_boarding(&self, u: UnitId) -> bool {
        self.units[u].boarding != 0
    }

    /// C++ `CvUnit::changeBoarding` (CvUnit.cpp:15313-15319).
    pub fn unit_change_boarding(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].boarding += change;
        }
    }

    /// C++ `CvUnit::changeDefensiveStrikeChance` (CvUnit.cpp:15326-15332).
    pub fn unit_change_defensive_strike_chance(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].defensive_strike_chance += change;
        }
    }

    /// C++ `CvUnit::changeDefensiveStrikeDamage` (CvUnit.cpp:15339-15345).
    pub fn unit_change_defensive_strike_damage(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].defensive_strike_damage += change;
        }
    }

    /// C++ `CvUnit::isDoubleFortifyBonus` (CvUnit.cpp:15347-15350).
    pub fn unit_is_double_fortify_bonus(&self, u: UnitId) -> bool {
        self.units[u].double_fortify_bonus != 0
    }

    /// C++ `CvUnit::changeDoubleFortifyBonus` (CvUnit.cpp:15352-15358).
    pub fn unit_change_double_fortify_bonus(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].double_fortify_bonus += change;
        }
    }

    /// C++ `CvUnit::isFear` (CvUnit.cpp:15360-15363).
    pub fn unit_is_fear(&self, u: UnitId) -> bool {
        self.units[u].fear != 0
    }

    /// C++ `CvUnit::changeFear` (CvUnit.cpp:15365-15371).
    pub fn unit_change_fear(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].fear += change;
        }
    }

    /// C++ `CvUnit::isFlying` (CvUnit.cpp:15373-15376).
    pub fn unit_is_flying(&self, u: UnitId) -> bool {
        self.units[u].flying != 0
    }

    /// C++ `CvUnit::changeFlying` (CvUnit.cpp:15378-15384).
    pub fn unit_change_flying(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            // Its sight on water depends on it (docs/NAVAL.md, 3.2).
            self.unit_resight(u, |g| g.units[u].flying += change);
        }
    }

    /// C++ `CvUnit::isHeld` (CvUnit.cpp:15386-15389).
    pub fn unit_is_held(&self, u: UnitId) -> bool {
        self.units[u].held != 0
    }

    /// C++ `CvUnit::changeHeld` (CvUnit.cpp:15391-15397).
    pub fn unit_change_held(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].held += change;
        }
    }

    /// A wild animal: an animal of the barbarians'. It is hostile to every civilization, those at
    /// peace with the barbarians included, takes no captives and stands in no group.
    pub fn unit_is_wild_animal(&self, u: UnitId) -> bool {
        self.unit_is_animal(u) && self.unit_is_barbarian(u)
    }

    /// C++ `CvUnit::changeIgnoreBuildingDefense` (CvUnit.cpp:15429-15435).
    pub fn unit_change_ignore_building_defense(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].ignore_building_defense += change;
        }
    }

    /// C++ `CvUnit::isImmortal` (CvUnit.cpp:15437-15440).
    pub fn unit_is_immortal(&self, u: UnitId) -> bool {
        self.units[u].immortal != 0
    }

    /// C++ `CvUnit::changeImmortal` (CvUnit.cpp:15442-15452).
    pub fn unit_change_immortal(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            let unit = &mut self.units[u];
            unit.immortal += change;
            if unit.immortal < 0 {
                unit.immortal = 0;
            }
        }
    }

    /// C++ `CvUnit::isImmuneToCapture` (CvUnit.cpp:15454-15457).
    pub fn unit_is_immune_to_capture(&self, u: UnitId) -> bool {
        // This game's trade (docs/TRADE.md, 4.3): a caravan of a route is never captured.
        // City guards (docs/SIEGES.md) are never captured or converted.
        self.units[u].immune_to_capture != 0 || self.units[u].route.is_some() || self.unit_is_city_guard(u)
    }

    /// C++ `CvUnit::changeImmuneToCapture` (CvUnit.cpp:15459-15465).
    pub fn unit_change_immune_to_capture(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].immune_to_capture += change;
        }
    }

    /// C++ `CvUnit::isImmuneToDefensiveStrike` (CvUnit.cpp:15467-15470).
    pub fn unit_is_immune_to_defensive_strike(&self, u: UnitId) -> bool {
        self.units[u].immune_to_defensive_strike != 0
    }

    /// C++ `CvUnit::changeImmuneToDefensiveStrike` (CvUnit.cpp:15472-15478).
    pub fn unit_change_immune_to_defensive_strike(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].immune_to_defensive_strike += change;
        }
    }

    /// C++ `CvUnit::isImmuneToFear` (CvUnit.cpp:15480-15487).
    pub fn unit_is_immune_to_fear(&self, u: UnitId) -> bool {
        // FfH: units that are not alive are immune to fear.
        if !self.unit_is_alive(u) {
            return true;
        }
        self.units[u].immune_to_fear != 0
    }

    /// C++ `CvUnit::changeImmuneToFear` (CvUnit.cpp:15489-15495).
    pub fn unit_change_immune_to_fear(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].immune_to_fear += change;
        }
    }

    /// C++ `CvUnit::isImmuneToMagic` (CvUnit.cpp:15497-15500).
    pub fn unit_is_immune_to_magic(&self, u: UnitId) -> bool {
        self.units[u].immune_to_magic != 0
    }

    /// C++ `CvUnit::changeImmuneToMagic` (CvUnit.cpp:15502-15508).
    pub fn unit_change_immune_to_magic(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].immune_to_magic += change;
        }
    }

    /// C++ `CvUnit::isInvisibleFromPromotion` (CvUnit.cpp:15510-15513).
    pub fn unit_is_invisible_from_promotion(&self, u: UnitId) -> bool {
        self.units[u].invisible != 0
    }

    /// C++ `CvUnit::changeInvisibleFromPromotion` (CvUnit.cpp:15515-15528).
    /// Becoming visible next to enemies withdraws the unit (`withdrawlToNearestValidPlot(true)`).
    pub fn unit_change_invisible_from_promotion(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].invisible += change;
            if !self.unit_is_invisible_from_promotion(u) {
                // C++ dereferences `plot()` here.
                let plot = self.unit_plot(u);
                if self.plot_is_visible_enemy_unit_for_unit(plot, u) && self.unit_get_domain_type(u) != DomainType::DOMAIN_IMMOBILE {
                    // Kills the unit (without delay) when no plot around is free.
                    self.unit_withdrawl_to_nearest_valid_plot(u, true);
                }
            }
        }
    }

    /// C++ `CvUnit::isSeeInvisible` (CvUnit.cpp:15530-15533).
    pub fn unit_is_see_invisible(&self, u: UnitId) -> bool {
        self.units[u].see_invisible != 0
    }

    /// C++ `CvUnit::changeSeeInvisible` (CvUnit.cpp:15535-15541). Not in C++: a unit on the map has
    /// its sight taken off its plot before and put back after (as
    /// `unit_change_extra_visibility_range` does), since `plot_change_adjacent_sight` counts it by
    /// what the unit sees at the time.
    pub fn unit_change_see_invisible(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            let plot = self.unit_plot_opt(u).filter(|&p| self.map.plots[p].units.contains(&u));
            let Some(plot) = plot else {
                self.units[u].see_invisible += change;
                return;
            };
            let team = self.unit_get_team(u);
            let range = self.unit_visibility_range(u);
            self.plot_change_adjacent_sight(plot, team, range, false, Some(u), true);
            self.units[u].see_invisible += change;
            self.plot_change_adjacent_sight(plot, team, range, true, Some(u), true);
        }
    }

    /// C++ `CvUnit::changeOnlyDefensive` (CvUnit.cpp:15543-15549).
    pub fn unit_change_only_defensive(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].only_defensive += change;
        }
    }

    /// C++ `CvUnit::isTargetWeakestUnit` (CvUnit.cpp:15551-15554).
    pub fn unit_is_target_weakest_unit(&self, u: UnitId) -> bool {
        self.units[u].target_weakest_unit != 0
    }

    /// C++ `CvUnit::changeTargetWeakestUnit` (CvUnit.cpp:15556-15562).
    pub fn unit_change_target_weakest_unit(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].target_weakest_unit += change;
        }
    }

    /// C++ `CvUnit::isTargetWeakestUnitCounter` (CvUnit.cpp:15564-15567).
    pub fn unit_is_target_weakest_unit_counter(&self, u: UnitId) -> bool {
        self.units[u].target_weakest_unit_counter != 0
    }

    /// C++ `CvUnit::changeTargetWeakestUnitCounter` (CvUnit.cpp:15569-15575).
    pub fn unit_change_target_weakest_unit_counter(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].target_weakest_unit_counter += change;
        }
    }

    /// C++ `CvUnit::isTwincast` (CvUnit.cpp:15577-15580).
    pub fn unit_is_twincast(&self, u: UnitId) -> bool {
        self.units[u].twincast != 0
    }

    /// C++ `CvUnit::changeTwincast` (CvUnit.cpp:15582-15588).
    pub fn unit_change_twincast(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].twincast += change;
        }
    }

    /// C++ `CvUnit::isWaterWalking` (CvUnit.cpp:15590-15593).
    pub fn unit_is_water_walking(&self, u: UnitId) -> bool {
        self.units[u].water_walking != 0
    }

    /// C++ `CvUnit::changeWaterWalking` (CvUnit.cpp:15595-15601).
    pub fn unit_change_water_walking(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            // Its sight on water depends on it (docs/NAVAL.md, 3.2).
            self.unit_resight(u, |g| g.units[u].water_walking += change);
        }
    }

    /// C++ `CvUnit::changeBetterDefenderThanPercent` (CvUnit.cpp:15608-15614).
    pub fn unit_change_better_defender_than_percent(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].better_defender_than_percent += change;
        }
    }

    /// C++ `CvUnit::changeCombatHealPercent` (CvUnit.cpp:15621-15627).
    pub fn unit_change_combat_heal_percent(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].combat_heal_percent += change;
        }
    }

    /// C++ `CvUnit::calcCombatLimit` (CvUnit.cpp:15629-15648).
    /// `combat_limit` = min(unit info `iCombatLimit`, every non-zero promotion `iCombatLimit` the
    /// unit has).
    pub fn unit_calc_combat_limit(&mut self, u: UnitId) {
        let d = self.d;
        let mut best_value = d.units[self.units[u].unit_type].combat_limit;
        for promotion in d.promotions.keys() {
            if self.units[u].has_promotion[promotion] {
                let value = d.promotions[promotion].combat_limit;
                if value != 0 && value < best_value {
                    best_value = value;
                }
            }
        }
        self.units[u].combat_limit = best_value;
    }

    /// C++ `CvUnit::changeCombatPercentInBorders` (CvUnit.cpp:15655-15662).
    pub fn unit_change_combat_percent_in_borders(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].combat_percent_in_borders += change;
        }
    }

    /// C++ `CvUnit::changeCombatPercentGlobalCounter` (CvUnit.cpp:15669-15676).
    pub fn unit_change_combat_percent_global_counter(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].combat_percent_global_counter += change;
        }
    }

    /// C++ `CvUnit::changeFreePromotionPick` (CvUnit.cpp:15683-15689).
    pub fn unit_change_free_promotion_pick(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].free_promotion_pick += change;
        }
    }

    /// C++ `CvUnit::changeGoldFromCombat` (CvUnit.cpp:15696-15702).
    pub fn unit_change_gold_from_combat(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].gold_from_combat += change;
        }
    }

    /// C++ `CvUnit::mutate` (CvUnit.cpp:15709-15722).
    pub fn unit_mutate(&mut self, u: UnitId) {
        let d = self.d;
        let mutation_chance = d.defines.mutation_chance;
        for promotion in d.promotions.keys() {
            if d.promotions[promotion].mutation && self.soren_rand_num(100, "Mutation") <= mutation_chance {
                self.unit_give_own_promotion(u, promotion);
            }
        }
    }

    /// C++ `CvUnit::getWithdrawlProbDefensive` (CvUnit.cpp:15724-15732).
    pub fn unit_get_withdrawl_prob_defensive(&self, u: UnitId) -> i32 {
        // This game's (docs/NAVAL.md, 3.2): no withdrawal in boats.
        if self.unit_get_immobile_timer(u) > 0 || self.unit_is_in_boats(u) {
            return 0;
        }
        let unit = &self.units[u];
        std::cmp::max(0, self.d.units[unit.unit_type].withdrawl_prob_defensive + unit.extra_withdrawal)
    }

    /// C++ `CvUnit::setRace` (CvUnit.cpp:15744-15751).
    /// Removes the old race promotion first (`setHasPromotion(old, false)`).
    pub fn unit_set_race(&mut self, u: UnitId, race: Option<PromotionType>) {
        if let Some(old_race) = self.units[u].race {
            self.unit_set_has_promotion(u, old_race, false);
        }
        self.units[u].race = race;
    }

    /// C++ `CvUnit::changeResist` (CvUnit.cpp:15773-15776).
    pub fn unit_change_resist(&mut self, u: UnitId, change: i32) {
        // C++ `setResist(getResist() + iChange)`.
        self.units[u].resist += change;
    }

    /// C++ `CvUnit::changeResistModify` (CvUnit.cpp:15788-15791).
    pub fn unit_change_resist_modify(&mut self, u: UnitId, change: i32) {
        // C++ `setResistModify(getResistModify() + iChange)`.
        self.units[u].resist_modify += change;
    }

    /// C++ `CvUnit::getSpellCasterXP` (CvUnit.cpp:15803-15810).
    /// 0 unless the unit info has `bFreeXP`; else the `spell_caster_xp` field.
    pub fn unit_get_spell_caster_xp(&self, u: UnitId) -> i32 {
        let unit = &self.units[u];
        if !self.d.units[unit.unit_type].free_xp {
            return 0;
        }
        unit.spell_caster_xp
    }

    /// C++ `CvUnit::changeSpellCasterXP` (CvUnit.cpp:15812-15818).
    pub fn unit_change_spell_caster_xp(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].spell_caster_xp += change;
        }
    }

    /// C++ `CvUnit::changeSpellDamageModify` (CvUnit.cpp:15825-15831).
    pub fn unit_change_spell_damage_modify(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].spell_damage_modify += change;
            self.units[u].stat_pct[StatType::Magic.idx()] += change;
        }
    }

    /// C++ `CvUnit::changeWorkRateModify` (CvUnit.cpp:15848-15854).
    pub fn unit_change_work_rate_modify(&mut self, u: UnitId, change: i32) {
        if change != 0 {
            self.units[u].work_rate_modify += change;
        }
    }

    /// C++ `CvUnit::isResisted` (CvUnit.cpp:15856-15866).
    /// C++ is `const` but draws the "is Resisted" sync rand, hence `&mut self`.
    pub fn unit_is_resisted(&mut self, u: UnitId, caster: UnitId, spell: SpellType) -> bool {
        if self.soren_rand_num(100, "is Resisted") <= self.unit_get_resist_chance(u, caster, spell) {
            // UI: TXT_KEY_MESSAGE_SPELL_RESISTED to both owners, AS3D_RESIST sound.
            return true;
        }
        false
    }

    /// C++ `CvUnit::getResistChance` (CvUnit.cpp:15868-15895).
    pub fn unit_get_resist_chance(&self, u: UnitId, caster: UnitId, spell: SpellType) -> i32 {
        let d = self.d;
        if self.unit_is_immune_to_spell(u, caster, spell) {
            return 100;
        }
        let unit = &self.units[u];
        let caster_unit = &self.units[caster];
        let mut resist = d.defines.spell_resist_chance_base;
        resist += unit.level * 5;
        resist += unit.resist;
        resist += caster_unit.resist_modify;
        resist += d.spells[spell].resist_modify;
        resist += self.players[unit.owner].resist_modify;
        resist += self.players[caster_unit.owner].resist_enemy_modify;
        let plot = self.unit_plot(u);
        if self.plot_is_city(plot, false, None) {
            resist += 10;
            if let Some(city) = live_plot_city(self, plot) {
                resist += self.cities[city].resist_magic;
            }
        }
        if resist >= d.defines.spell_resist_chance_max {
            resist = d.defines.spell_resist_chance_max;
        }
        if resist <= d.defines.spell_resist_chance_min {
            resist = d.defines.spell_resist_chance_min;
        }
        resist
    }

    /// The unit's attack or defence before typed points (docs/UNIT_STATS.md, "Ratings"): its
    /// type's sheet value (a ship's strength x10) plus its own points (`stat_flat`).
    pub(crate) fn unit_own_rating(&self, u: UnitId, s: StatType) -> i32 {
        let unit = &self.units[u];
        let info = &self.d.units[unit.unit_type];
        let base = match info.stats {
            Some(sheet) => sheet[s.idx()],
            None => 10 * if s == StatType::Attack { info.strength } else { info.strength_defense },
        };
        base + unit.stat_flat[s.idx()]
    }

    /// The unit's attack rating (docs/UNIT_STATS.md, "Ratings"): its type's sheet attack (a ship's
    /// strength x10) plus its own points and its typed attack points, at least 0. No percentage
    /// and no situational modifier: what FfH's base strength (`baseCombatStr`) was, on the
    /// sheet's scale (ten a strength point).
    pub fn unit_attack_rating(&self, u: UnitId) -> i32 {
        (self.unit_own_rating(u, StatType::Attack) + self.units[u].total_damage_type_attack).max(0)
    }

    /// The unit's defence rating: as [`Self::unit_attack_rating`], with its defence (FfH's
    /// `baseCombatStrDefense`, which counts the typed points too).
    pub fn unit_defense_rating(&self, u: UnitId) -> i32 {
        (self.unit_own_rating(u, StatType::Defense) + self.units[u].total_damage_type_attack).max(0)
    }

    /// The power unit `u` adds to its owner's and its area's: its type's `power_value`, by what its
    /// promotions, race and growth make of its HP, attack and defence ([`Unit::stat_pct`]).
    /// Every change of those goes through [`Self::unit_change_stats`], which keeps the totals.
    pub fn unit_power(&self, u: UnitId) -> i32 {
        let unit = &self.units[u];
        self.d.units[unit.unit_type].power_value * strength_percent(&unit.stat_pct) / 100
    }

    /// The power a new unit of type `unit` would add to player `p`'s: [`Self::unit_power`] with the
    /// promotions it starts with ([`Self::player_new_unit_stats`]).
    pub fn player_unit_power(&self, p: PlayerId, unit: UnitType) -> i32 {
        self.d.units[unit].power_value * strength_percent(&self.player_new_unit_stats(p, unit)) / 100
    }

    /// The stat percentages a new unit of type `unit` of player `p` starts with: its type's promotions,
    /// its civilization's and its leader's traits'.
    pub fn player_new_unit_stats(&self, p: PlayerId, unit: UnitType) -> [i32; StatType::NUM] {
        let d = self.d;
        let info = &d.units[unit];
        let mut has: Vec<PromotionType> = d.promotions.keys().filter(|&pr| info.free_promotions[pr]).collect();
        if let Some(civ) = self.player_get_civilization_type(p) {
            has.extend(d.civilizations[civ].fighter_promotion.filter(|_| d.civ_fighter(civ, unit)));
        }
        if let Some(combat) = info.unit_combat_type.filter(|_| !info.no_promotions) {
            for t in d.traits.keys().filter(|&t| self.players[p].traits[t] && d.traits[t].free_promotion_unit_combat[combat]) {
                has.extend(d.promotions.keys().filter(|&pr| d.traits[t].free_promotion[pr]));
            }
        }
        has.sort();
        has.dedup();
        let mut stats = [0; StatType::NUM];
        for pr in has {
            for s in StatType::ALL {
                stats[s.idx()] += d.promotions[pr].stat_changes[s.idx()].percent;
            }
        }
        stats
    }

    /// Changes unit `u`'s stats by `change`, and its owner's and its area's power with them.
    pub(crate) fn unit_change_stats(&mut self, u: UnitId, change: impl FnOnce(&mut Unit)) {
        let before = self.unit_power(u);
        change(&mut self.units[u]);
        let more = self.unit_power(u) - before;
        if more == 0 {
            return;
        }
        let owner = self.units[u].owner;
        self.players[owner].power += more;
        // (The area counts the units on its plots' lists.)
        if let Some(p) = self.unit_plot_opt(u).filter(|&p| self.map.plots[p].units.contains(&u)) {
            if let Some(area) = self.map.plots[p].area {
                self.map.areas[area].power[owner] += more;
            }
        }
    }

    /// The unit's rating: the higher of its attack and defence ratings. The number rules compare
    /// units' might by (the strongest, the weakest first, the Fear check); never shown.
    pub fn unit_rating(&self, u: UnitId) -> i32 {
        self.unit_attack_rating(u).max(self.unit_defense_rating(u))
    }

    /// The parts of unit `u`'s force ([`Self::unit_force`]); `None` for a unit with no rating.
    fn unit_force_parts(&self, u: UnitId) -> Option<ForceParts> {
        let rating = self.unit_rating(u);
        if rating <= 0 {
            return None;
        }
        let unit = &self.units[u];
        let max_hp = self.d.defines.max_hit_points.max(1);
        Some(ForceParts { rating, bonus_pct: (100 + unit.extra_combat_percent).max(10), city_pct: 100 + self.unit_guard_growth(u), hp: (max_hp - unit.damage).clamp(0, max_hp), max_hp })
    }

    /// The unit's force (docs/UNIT_STATS.md, "Ratings"): its rating with its general combat bonus,
    /// x 10, scaled by its health (an Axeman at full health: 400; shown /10); a city's guard also
    /// with its city's defence, which grows it in a battle (docs/SIEGES.md). 0 for a unit with
    /// no rating. Crusades and loans record it; the map's stack tags show its sum.
    pub fn unit_force(&self, u: UnitId) -> i32 {
        self.unit_force_parts(u).map_or(0, |f| f.force())
    }

    /// The calculation of [`Self::unit_force`] for people (/10, rounded as the force is shown), a
    /// line: `Base 40 × 110% combat bonus × 82% health = 36.` (the base: the higher of its base
    /// ATK and DEF, as the Force keyword's reminder says; a city's guard: `Base 30 × 125% city
    /// defence = 38.`). A factor of 100% is left out; empty for
    /// a unit with no rating, and for one with no factor (its force is its base: nothing to
    /// calculate).
    pub fn unit_force_calc(&self, u: UnitId) -> Vec<String> {
        let Some(f) = self.unit_force_parts(u) else { return Vec::new() };
        let mut factors = String::new();
        if f.bonus_pct != 100 {
            factors += &format!(" × {}% combat bonus", f.bonus_pct);
        }
        if f.city_pct != 100 {
            factors += &format!(" × {}% city defence", f.city_pct);
        }
        if f.hp != f.max_hp {
            factors += &format!(" × {}% health", f.hp * 100 / f.max_hp);
        }
        if factors.is_empty() {
            return Vec::new();
        }
        vec![format!("Base {}{factors} = {}.", f.rating, (f.force() + 5) / 10)]
    }

    /// Changes the unit's own attack points (Python effects, affinities; C++
    /// `changeBaseCombatStr`, in strength points there).
    pub fn unit_change_attack_points(&mut self, u: UnitId, change: i32) {
        self.units[u].stat_flat[StatType::Attack.idx()] += change;
    }

    /// Changes the unit's own defence points (C++ `changeBaseCombatStrDefense`).
    pub fn unit_change_defense_points(&mut self, u: UnitId, change: i32) {
        self.units[u].stat_flat[StatType::Defense.idx()] += change;
    }

    /// C++ `CvUnit::getExtraSpellMove` (CvUnit.cpp:16090-16104).
    /// Only used by AI code (`chooseSpell`, CvUnitAI); a pure query.
    pub fn unit_get_extra_spell_move(&self, u: UnitId) -> i32 {
        let d = self.d;
        let mut count = 0;
        for promotion in d.promotions.keys() {
            if self.units[u].has_promotion[promotion] {
                if let Some(perk) = d.promotions[promotion].promotion_summon_perk {
                    count += d.promotions[perk].moves_change;
                }
            }
        }
        count
    }

    /// The percentage of a spell's damage of `damage_type` that `u` resists
    /// ([`Game::unit_do_damage`]; at 100 or more it takes none).
    pub(crate) fn unit_spell_damage_resist(&self, u: UnitId, damage_type: Option<DamageType>) -> i32 {
        // FfH: 2 x its defence strength; its defence rating / 5 (docs/PORTING.md).
        let mut resist = self.unit_defense_rating(u) / 5;
        resist += self.units[u].level * 2;
        if let Some(city) = live_plot_city(self, self.unit_plot(u)) {
            resist += self.city_defense_modifier(city, false) / 4;
        }
        if let Some(damage_type) = damage_type {
            resist += self.unit_get_damage_type_resist(u, damage_type);
        }
        resist
    }

    /// The team that `attacker`'s spell damage to `u` declares war on (also asked before a cast,
    /// `ffh/cast_war.rs`): `u`'s, if it stands on its own land and the game's options allow
    /// a new war. GAMECHANGE (Sephi): was on any team difference.
    pub(crate) fn spell_damage_war(&self, attacker: UnitId, u: UnitId) -> Option<TeamId> {
        if self.options_bar_new_war() {
            return None;
        }
        let team = self.unit_get_team(u);
        let attacker_team = self.unit_get_team(attacker);
        (self.plot_get_team(self.unit_plot(u)) == Some(team)
            && !self.teams[team].vassal[attacker_team]
            && !self.teams[attacker_team].vassal[team]
            && team != attacker_team
            && !self.teams[attacker_team].permanent_war_peace[team])
            .then_some(team)
    }

    /// C++ `CvUnit::doDamage` (CvUnit.cpp:16106-16204).
    /// C++ `iDmgType` -1 = no damage type.
    pub fn unit_do_damage(
        &mut self,
        u: UnitId,
        damage: i32,
        damage_limit: i32,
        attacker: Option<UnitId>,
        damage_type: Option<DamageType>,
        start_war: bool,
    ) {
        // prevents some pyre zombie caused CtD's 05/23/2010
        if self.units[u].death_delay {
            return;
        }
        let mut damage = damage;

        let resist = self.unit_spell_damage_resist(u, damage_type);
        if let Some(attacker) = attacker {
            // (-1 = no damage type counts as not physical.)
            if damage_type != Some(DamageType::DAMAGE_PHYSICAL) {
                damage += self.units[attacker].spell_damage_modify;
            }
        }
        if resist < 100 {
            // Binary `+`: the left draw first.
            damage = self.soren_rand_num(damage, "Damage") + self.soren_rand_num(damage, "Damage");
            damage = damage * (100 - resist) / 100;

            if damage + self.units[u].damage > damage_limit {
                damage = damage_limit - self.units[u].damage;
            }
            if damage > 0 {
                // UI: TXT_KEY_MESSAGE_KILLED_BY / TXT_KEY_MESSAGE_DAMAGED_BY to the owner (and the
                // attacker's owner).
                if let Some(attacker) = attacker {
                    let attacker_owner = self.units[attacker].owner;
                    // `changeDamage` kills a dead unit (`kill(true, ..)`). (C++ then killed it
                    // again, reporting `unitKilled` twice: twice the Manes, Angels and other
                    // death gifts.)
                    self.unit_change_damage(u, damage, Some(attacker_owner));
                    if !self.units.contains(u) || !self.units.contains(attacker) {
                        return;
                    }
                    if start_war {
                        if let Some(team) = self.spell_damage_war(attacker, u) {
                            let attacker_team = self.unit_get_team(attacker);
                            self.team_declare_war(attacker_team, team, false, Some(WarPlanType::WARPLAN_TOTAL));
                        }
                    }
                } else {
                    // (Killed once, as above.)
                    self.unit_change_damage(u, damage, None);
                }
            }
        }
    }

    /// [`Game::unit_do_damage`] to every unit that stands on `plot` as it begins. Walks a copy: the
    /// cargo of a unit that dies leaves the plot at once, and so do the attacker's side's units
    /// when the damage starts a war. Stops when the attacker is no more.
    pub fn plot_do_damage(&mut self, plot: PlotIdx, damage: i32, damage_limit: i32, attacker: Option<UnitId>, damage_type: Option<DamageType>, start_war: bool) {
        for u in self.map.plots[plot].units.clone() {
            if attacker.is_some_and(|a| !self.units.contains(a)) {
                return;
            }
            if self.units.contains(u) {
                self.unit_do_damage(u, damage, damage_limit, attacker, damage_type, start_war);
            }
        }
    }

    /// C++ `CvUnit::doEscape` (CvUnit.cpp:16261-16267).
    pub fn unit_do_escape(&mut self, u: UnitId) {
        let owner = self.units[u].owner;
        if let Some(capital) = self.player_get_capital_city(owner) {
            let (x, y) = (self.cities[capital].x, self.cities[capital].y);
            // C++ `setXY(.., false, true, true)`: alone (not with its group).
            self.unit_set_xy(u, x, y, false);
        }
    }

    /// C++ `CvUnit::doImmortalRebirth` (CvUnit.cpp:16269-16304).
    /// Ends with `pushMission(MISSION_HEAL)` for AI units (Better AI bookkeeping in rules code).
    pub fn unit_do_immortal_rebirth(&mut self, u: UnitId) {
        let d = self.d;
        // C++ `joinGroup(NULL)` (default bRejoin = true).
        self.unit_join_group(u, None, true);
        self.unit_set_damage(u, 75, None);
        let mut from_promotion = false;
        for promotion in d.promotions.keys() {
            if self.units[u].has_promotion[promotion] && d.promotions[promotion].immortal {
                self.unit_set_has_promotion(u, promotion, false);
                from_promotion = true;
                break;
            }
        }
        if !from_promotion {
            self.unit_change_immortal(u, -1);
        }
        self.unit_do_escape(u);
        // BETTER AI (Immortal Units heal) Sephi
        if !self.unit_is_human(u) {
            // C++ `getGroup()->pushMission(MISSION_HEAL)` with the default arguments.
            if let Some(group) = live_group(self, u) {
                self.group_push_mission(group, MissionType::MISSION_HEAL, -1, -1, 0, false, false, None, None, None);
            }
        }
    }

    /// C++ `CvUnit::setWeapons` (CvUnit.cpp:16562-16617).
    pub fn unit_set_weapons(&mut self, u: UnitId) {
        let d = self.d;
        let tier1 = d.defines.weapon_promotion_tier1;
        if tier1 == -1 {
            return;
        }
        let plot = self.unit_plot(u);
        if !self.plot_is_city(plot, false, None) {
            return;
        }
        let Some(city) = live_plot_city(self, plot) else {
            return;
        };
        if self.cities[city].owner != self.units[u].owner {
            return;
        }
        // C++ would index out of bounds with a -1 tier define; such a promotion is never held or
        // given and such a bonus never present here.
        let city_has_bonus = |g: &Game, define: i32| opt_from_i32::<BonusType>(define).map_or(false, |b| g.city_has_bonus(city, b));
        let set_promotion = |g: &mut Game, define: i32, value: bool| {
            if let Some(promotion) = opt_from_i32::<PromotionType>(define) {
                g.unit_set_has_promotion(u, promotion, value);
            }
        };
        let tier2 = d.defines.weapon_promotion_tier2;
        let tier3 = d.defines.weapon_promotion_tier3;
        let weapon_tier = d.units[self.units[u].unit_type].weapon_tier;
        if !has_promotion_define(self, u, tier3) {
            if city_has_bonus(self, d.defines.weapon_req_bonus_tier3) && weapon_tier >= 3 {
                set_promotion(self, tier3, true);
                // UI: TXT_KEY_MESSAGE_WEAPONS_MITHRIL.
                set_promotion(self, tier2, false);
                set_promotion(self, tier1, false);
            } else if !has_promotion_define(self, u, tier2) {
                if city_has_bonus(self, d.defines.weapon_req_bonus_tier2) && weapon_tier >= 2 {
                    set_promotion(self, tier2, true);
                    // UI: TXT_KEY_MESSAGE_WEAPONS_IRON.
                    set_promotion(self, tier1, false);
                } else if !has_promotion_define(self, u, tier1) && city_has_bonus(self, d.defines.weapon_req_bonus_tier1) && weapon_tier >= 1 {
                    // UI: TXT_KEY_MESSAGE_WEAPONS_BRONZE.
                    set_promotion(self, tier1, true);
                }
            }
        }
    }

    /// Not in C++: takes the lower weapon promotions of a unit that holds a better one (a unit has
    /// one weapon type). For what gives a weapon promotion to a unit that may have its city's.
    pub fn unit_keep_best_weapons(&mut self, u: UnitId) {
        let df = &self.d.defines;
        let mut better = false;
        for tier in [df.weapon_promotion_tier3, df.weapon_promotion_tier2, df.weapon_promotion_tier1] {
            if !has_promotion_define(self, u, tier) {
                continue;
            }
            if better {
                if let Some(promotion) = opt_from_i32::<PromotionType>(tier) {
                    self.unit_set_has_promotion(u, promotion, false);
                }
            }
            better = true;
        }
    }

    /// C++ `CvUnit::changeBonusAffinity` (CvUnit.cpp:16619-16626).
    pub fn unit_change_bonus_affinity(&mut self, u: UnitId, bonus: BonusType, change: i32) {
        if change != 0 {
            self.units[u].bonus_affinity[bonus] += change;
        }
        // C++ updates even when nothing changed.
        self.unit_update_bonus_affinity(u, bonus);
    }

    /// C++ `CvUnit::updateBonusAffinity` (CvUnit.cpp:16633-16648).
    pub fn unit_update_bonus_affinity(&mut self, u: UnitId, bonus: BonusType) {
        // Optimization (same result): with no affinity and no amount applied the update adds
        // 0 * count - 0. Plot groups call this for every unit of the owner on every bonus change,
        // and the count (`getNumAvailableBonuses`, via the vote source membership) is costly.
        if self.units[u].bonus_affinity[bonus] == 0 && self.units[u].bonus_affinity_amount[bonus] == 0 {
            return;
        }
        let owner = self.units[u].owner;
        let new_amount = self.player_get_num_available_bonuses(owner, bonus) * self.units[u].bonus_affinity[bonus];
        let old_amount = self.units[u].bonus_affinity_amount[bonus];
        match self.d.bonuses[bonus].damage_type {
            None => {
                self.unit_change_attack_points(u, new_amount - old_amount);
                self.unit_change_defense_points(u, new_amount - old_amount);
            }
            Some(damage_type) => {
                let unit = &mut self.units[u];
                unit.damage_type_attack[damage_type] += new_amount - old_amount;
                unit.total_damage_type_attack += new_amount - old_amount;
            }
        }
        let unit = &mut self.units[u];
        unit.bonus_affinity_amount[bonus] = new_amount;
    }

    /// C++ `CvUnit::changeDamageTypeCombat` (CvUnit.cpp:16650-16657).
    pub fn unit_change_damage_type_attack(&mut self, u: UnitId, damage_type: DamageType, change: i32) {
        if change != 0 {
            let unit = &mut self.units[u];
            unit.damage_type_attack[damage_type] += change;
            unit.total_damage_type_attack += change;
        }
    }

    /// C++ `CvUnit::getDamageTypeResist` (CvUnit.cpp:16669-16681).
    pub fn unit_get_damage_type_resist(&self, u: UnitId, damage_type: DamageType) -> i32 {
        // Clamped to [-100, 100].
        let i = self.units[u].damage_type_resist[damage_type];
        if i <= -100 {
            return -100;
        }
        if i >= 100 {
            return 100;
        }
        i
    }

    /// C++ `CvUnit::changeDamageTypeResist` (CvUnit.cpp:16683-16689).
    pub fn unit_change_damage_type_resist(&mut self, u: UnitId, damage_type: DamageType, change: i32) {
        if change != 0 {
            self.units[u].damage_type_resist[damage_type] += change;
        }
    }

    /// C++ `CvUnit::countUnitsWithinRange` (CvUnit.cpp:16691-16726).
    /// C++ non-const; changes nothing.
    pub fn unit_count_units_within_range(&self, u: UnitId, range: i32, enemy: bool, neutral: bool, team: bool) -> i32 {
        let our_team = self.unit_get_team(u);
        let (x, y) = self.map.xy(self.unit_plot(u));
        let mut count = 0;
        for i in -range..=range {
            for j in -range..=range {
                let Some(loop_plot) = self.plot_xy(x, y, i, j) else {
                    continue;
                };
                for &loop_unit in &self.map.plots[loop_plot].units {
                    let loop_team = self.unit_get_team(loop_unit);
                    if team && loop_team == our_team {
                        count += 1;
                    }
                    if enemy && self.at_war(loop_team, our_team) {
                        count += 1;
                    }
                    if neutral && loop_team != our_team && !self.at_war(loop_team, our_team) {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// C++ `CvUnit::betray` (CvUnit.cpp:16765-16781).
    pub fn unit_betray(&mut self, u: UnitId, player: PlayerId) {
        if self.units[u].owner == player {
            return;
        }
        if let Some(new_plot) = self.unit_get_open_plot(u) {
            let (x, y) = self.map.xy(new_plot);
            let (unit_type, unit_ai) = (self.units[u].unit_type, self.units[u].ai_type);
            let new_unit = self.player_init_unit(player, unit_type, x, y, unit_ai, None);
            self.unit_convert(new_unit, u);
            if self.units[new_unit].duration > 0 {
                self.units[new_unit].duration = 0;
            }
        }
    }

    /// C++ `CvUnit::updateTerraformer` (CvUnit.cpp:16783-16798).
    /// `terraformer` = can cast any spell with `bAllowAutomateTerrain`.
    pub fn unit_update_terraformer(&mut self, u: UnitId) {
        let d = self.d;
        self.units[u].terraformer = false;
        for spell in d.spells.keys() {
            if d.spells[spell].allow_automate_terrain && self.unit_can_cast(u, spell, false) {
                self.units[u].terraformer = true;
                return;
            }
        }
    }
}

/// How a summon is made (`CvUnit::castCreateUnit`'s spell fields; [`Game::unit_summon`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct SummonHow {
    /// `bPermanentUnitCreate`: no duration (immobile two turns).
    pub permanent: bool,
    /// `bCopyCastersPromotions`.
    pub copy_casters_promotions: bool,
    /// `bAbility`: the caster's summon perks are not passed on.
    pub ability: bool,
    /// `CreateUnitPromotion`.
    pub promotion: Option<PromotionType>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Map, MapInitData};
    use crate::player::Player;
    use crate::setup::GameSetup;
    use crate::unit::{Unit, UnitResetInfo};

    const W: i32 = 6;
    const H: i32 = 4;

    /// A game on a 6x4 map (one land area) with real `Player` objects (not `player_init`ed).
    fn test_game() -> Game {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7));
        let (num_players, num_teams) = (g.num_players(), g.num_teams());
        g.map = Map::new(d, &MapInitData { grid_w: W, grid_h: H, ..Default::default() }, num_players, num_teams);
        let area = g.map_add_area(false);
        for p in g.map.plot_ids() {
            g.map.plots[p].area = Some(area);
            // Land (a land unit on water is in boats: docs/NAVAL.md).
            g.map.plots[p].plot_type = PlotType::PLOT_LAND;
        }
        for p in g.player_ids() {
            g.players[p] = Player::new(d, p, &g.setup.players[p.idx()], num_players, num_teams);
        }
        g
    }

    /// C++ `CvPlayer::addUnit` + `reset`, placed on the plot's unit list directly (no `init` /
    /// `setXY`).
    fn add_unit(g: &mut Game, owner: PlayerId, unit_type: &str, x: i32, y: i32) -> UnitId {
        let d = g.d;
        let t = d.t::<UnitType>(unit_type);
        let id = g.units.next_id();
        let u = g.player_add_unit(owner, Unit::new(id, t, owner, d, &UnitResetInfo::from_info(&d.units[t])));
        g.units[u].x = x;
        g.units[u].y = y;
        let plot = g.map.plot_idx(x, y).unwrap();
        g.map.plots[plot].units.push(u);
        u
    }

    /// The fresh cast gate leaves out the checks of the moment only, and they do not mask a
    /// refusal of the place: a Khazad melee unit's Create Battering Ram (a forest, Engineering).
    #[test]
    fn fresh_cast_gate_skips_only_the_moment() {
        let mut g = test_game();
        let d = g.d;
        let p0 = PlayerId(0);
        g.setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_KHAZAD"));
        let team = g.players[p0].team;
        g.teams[team].has_tech[d.t::<TechType>("TECH_ENGINEERING")] = true;
        let ram = d.t::<SpellType>("SPELL_CREATE_BATTERING_RAM");
        let forest = d.t::<FeatureType>("FEATURE_FOREST");
        let u = add_unit(&mut g, p0, "UNIT_AXEMAN", 1, 1);
        let plot = g.map.plot_idx(1, 1).unwrap();

        // Off the forest: the place refuses, fresh or not; the flag lets `test_visible` pass.
        let off = Some(SpellRefusal::Feature(forest, None));
        assert_eq!(g.unit_cast_refusal(u, ram, false), off);
        assert_eq!(g.unit_cast_refusal_fresh(u, ram), off);
        assert!(g.unit_can_cast(u, ram, true));
        // Held in place off the forest: the full gate names the timer, the fresh one the place.
        g.units[u].immobile_timer = 2;
        assert_eq!(g.unit_cast_refusal(u, ram, false), Some(SpellRefusal::Immobile(2)));
        assert_eq!(g.unit_cast_refusal_fresh(u, ram), off);

        // On the forest: refused only for the moment, then castable.
        g.map.plots[plot].feature_type = Some(forest);
        assert_eq!(g.unit_cast_refusal(u, ram, false), Some(SpellRefusal::Immobile(2)));
        assert_eq!(g.unit_cast_refusal_fresh(u, ram), None);
        g.units[u].immobile_timer = 0;
        g.units[u].has_casted = true;
        assert_eq!(g.unit_cast_refusal(u, ram, false), Some(SpellRefusal::HasCast));
        assert_eq!(g.unit_cast_refusal_fresh(u, ram), None);
        g.units[u].has_casted = false;
        assert_eq!(g.unit_cast_refusal(u, ram, false), None);
        assert_eq!(g.unit_cast_refusal_fresh(u, ram), None);

        // A prerequisite of the unit is never left out.
        g.teams[team].has_tech[d.t::<TechType>("TECH_ENGINEERING")] = false;
        assert_eq!(g.unit_cast_refusal_fresh(u, ram), Some(SpellRefusal::Tech(d.t::<TechType>("TECH_ENGINEERING"))));
    }

    /// A holding spell needs a unit it can hold: off the caster's plot, and not held already.
    #[test]
    fn a_holding_spell_needs_a_unit_to_hold() {
        let mut g = test_game();
        let spores = g.d.t::<SpellType>("SPELL_SPORES");
        let myconid = add_unit(&mut g, PlayerId(0), "UNIT_MYCONID", 1, 1);
        add_unit(&mut g, PlayerId(1), "UNIT_WARRIOR", 1, 1);
        assert!(!g.unit_can_immobile(myconid, spores), "beside him on his own plot");
        let enemy = add_unit(&mut g, PlayerId(1), "UNIT_WARRIOR", 2, 1);
        assert!(g.unit_can_immobile(myconid, spores));
        g.units[enemy].immobile_timer = 1;
        assert!(!g.unit_can_immobile(myconid, spores), "held already");
        g.units[enemy].immobile_timer = 0;
        g.units[enemy].held = 1;
        assert!(!g.unit_can_immobile(myconid, spores), "held for good");
    }

    /// Which refusals are of the moment.
    #[test]
    fn momentary_refusals() {
        use crate::ffh::spell_unmet::SpellUnmet;
        let d = ffh_data::global();
        for r in [SpellRefusal::Immobile(1), SpellRefusal::HasCast, SpellRefusal::Gold(50), SpellRefusal::Disabled, SpellRefusal::Requirement(SpellUnmet::HasAttacked), SpellRefusal::Requirement(SpellUnmet::CommanderHasCast), SpellRefusal::Requirement(SpellUnmet::HolderHasCast), SpellRefusal::Requirement(SpellUnmet::StormMoved), SpellRefusal::Requirement(SpellUnmet::NoResearch)] {
            assert!(r.is_momentary(), "{r:?}");
        }
        for r in [
            SpellRefusal::NoTarget,
            SpellRefusal::City,
            SpellRefusal::Borders,
            SpellRefusal::Water,
            SpellRefusal::NotCast,
            SpellRefusal::OutpostFull,
            SpellRefusal::Feature(d.t::<FeatureType>("FEATURE_FOREST"), None),
            SpellRefusal::Promotion(d.t::<PromotionType>("PROMOTION_LIFE3")),
            SpellRefusal::NoEffect(NoEffect::Nothing),
            SpellRefusal::Requirement(SpellUnmet::NotInCity),
            SpellRefusal::Requirement(SpellUnmet::CannotMove),
            SpellRefusal::Requirement(SpellUnmet::CasterHas(d.t::<PromotionType>("PROMOTION_HIDDEN"))),
        ] {
            assert!(!r.is_momentary(), "{r:?}");
        }
    }

    #[test]
    fn plot_unit_walk_follows_the_live_list() {
        let mut g = test_game();
        let plot = g.map.plot_idx(1, 1).unwrap();
        let [a, b, c, d, e, f] = [1, 2, 3, 4, 5, 6].map(UnitId);
        g.map.plots[plot].units = vec![a, b, c, d];

        let mut walk = PlotUnitWalk::new(&g, plot);
        assert_eq!(walk.next_unit(&g), Some(a));
        // The current unit leaves: the walk goes on with the node fetched before.
        g.map.plots[plot].units.retain(|&x| x != a);
        assert_eq!(walk.next_unit(&g), Some(b));
        // A unit inserted before the fetched node is not visited, one appended later is; a unit
        // that leaves before its turn is skipped.
        g.map.plots[plot].units = vec![b, e, c, d, f];
        g.map.plots[plot].units.retain(|&x| x != d);
        assert_eq!(walk.next_unit(&g), Some(c));
        assert_eq!(walk.next_unit(&g), Some(f));
        assert_eq!(walk.next_unit(&g), None);

        // The fetched node itself leaves (C++: a deleted node): resume after it.
        g.map.plots[plot].units = vec![a, b, c, d];
        let mut walk = PlotUnitWalk::new(&g, plot);
        assert_eq!(walk.next_unit(&g), Some(a));
        g.map.plots[plot].units.retain(|&x| x != b);
        assert_eq!(walk.next_unit(&g), Some(c));
        g.map.plots[plot].units.retain(|&x| x != d);
        assert_eq!(walk.next_unit(&g), None);
    }

    #[test]
    fn resist_chance_sums_and_clamps() {
        let mut g = test_game();
        let d = g.d;
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let caster = add_unit(&mut g, p0, "UNIT_ADEPT", 1, 1);
        let target = add_unit(&mut g, p1, "UNIT_WARRIOR", 2, 1);
        // SPELL_RAGE: only units that are not alive are immune.
        let rage = d.t::<SpellType>("SPELL_RAGE");
        assert_eq!(d.spells[rage].resist_modify, 0);

        // Base 20 + level 1 * 5.
        assert_eq!(g.unit_get_resist_chance(target, caster, rage), 25);
        g.units[target].level = 3;
        g.units[target].resist = 10;
        g.units[caster].resist_modify = -5;
        g.players[p1].resist_modify = 7;
        g.players[p0].resist_enemy_modify = -2;
        assert_eq!(g.unit_get_resist_chance(target, caster, rage), 20 + 15 + 10 - 5 + 7 - 2);

        g.units[target].resist = 500;
        assert_eq!(g.unit_get_resist_chance(target, caster, rage), d.defines.spell_resist_chance_max);
        g.units[target].resist = -500;
        assert_eq!(g.unit_get_resist_chance(target, caster, rage), d.defines.spell_resist_chance_min);

        // Immune units always resist.
        g.unit_change_alive(target, 1);
        assert!(g.unit_is_immune_to_spell(target, caster, rage));
        assert_eq!(g.unit_get_resist_chance(target, caster, rage), 100);

        // `isResisted` draws one "is Resisted" number and compares with `<=`.
        let mut rand = g.soren_rand.clone();
        let roll = rand.get_i(100, "is Resisted");
        g.unit_change_alive(target, -1);
        g.units[target].resist = 0;
        let chance = g.unit_get_resist_chance(target, caster, rage);
        assert_eq!(g.unit_is_resisted(target, caster, rage), roll <= chance);
        assert_eq!(g.soren_rand.seed(), rand.seed());
    }

    #[test]
    fn unit_force_and_its_calculation() {
        let mut g = test_game();
        let p0 = PlayerId(0);
        // The formula `crusade_unit_force` held before `unit_force` took it over.
        let before = |g: &Game, u: UnitId| {
            let base = g.unit_rating(u);
            if base <= 0 {
                return 0;
            }
            let unit = &g.units[u];
            let max_hp = g.d.defines.max_hit_points.max(1);
            let hp = (max_hp - unit.damage).clamp(0, max_hp);
            base * (100 + unit.extra_combat_percent).max(10) / 10 * hp / max_hp
        };
        // The final number of a calc line (`... = 36.`).
        let shown = |line: &str| line.rsplit(' ').next().unwrap().trim_end_matches('.').parse::<i32>().unwrap();
        let axe = add_unit(&mut g, p0, "UNIT_AXEMAN", 1, 1);
        let rating = g.unit_rating(axe);
        assert!(rating > 0);
        for (bonus, damage) in [(0, 0), (0, 18), (10, 0), (10, 18), (25, 37)] {
            g.units[axe].extra_combat_percent = bonus;
            g.units[axe].damage = damage;
            let force = g.unit_force(axe);
            assert_eq!(force, before(&g, axe), "bonus {bonus}, damage {damage}");
            assert_eq!(g.crusade_unit_force(axe), force);
            let calc = g.unit_force_calc(axe);
            if bonus == 0 && damage == 0 {
                // No factor: the force is the base, and there is nothing to calculate.
                assert!(calc.is_empty(), "{calc:?}");
                assert_eq!(force, rating * 10);
                continue;
            }
            assert_eq!(calc.len(), 1);
            assert!(calc[0].starts_with(&format!("Base {rating} ×")), "{}", calc[0]);
            assert_eq!(calc[0].contains("combat bonus"), bonus != 0, "{}", calc[0]);
            assert_eq!(calc[0].contains("health"), damage != 0, "{}", calc[0]);
            // The line ends on the force as it is shown: /10, rounded.
            assert_eq!(shown(&calc[0]), (force + 5) / 10, "{}", calc[0]);
        }
        g.units[axe].extra_combat_percent = 10;
        g.units[axe].damage = 18;
        assert_eq!(g.unit_force_calc(axe), vec![format!("Base {rating} × 110% combat bonus × 82% health = {}.", (g.unit_force(axe) + 5) / 10)]);

        // A unit with no rating has no force and no calculation.
        let settler = add_unit(&mut g, p0, "UNIT_SETTLER", 2, 1);
        assert_eq!(g.unit_rating(settler), 0);
        assert_eq!(g.unit_force(settler), 0);
        assert!(g.unit_force_calc(settler).is_empty());
    }

    #[test]
    fn count_units_within_range_by_relation() {
        let mut g = test_game();
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let u = add_unit(&mut g, p0, "UNIT_WARRIOR", 2, 1);
        add_unit(&mut g, p0, "UNIT_WARRIOR", 2, 1);
        add_unit(&mut g, p1, "UNIT_WARRIOR", 3, 2);
        add_unit(&mut g, p1, "UNIT_WARRIOR", 5, 3);

        // The unit counts itself among its team.
        assert_eq!(g.unit_count_units_within_range(u, 1, false, false, true), 2);
        assert_eq!(g.unit_count_units_within_range(u, 1, false, true, false), 1);
        assert_eq!(g.unit_count_units_within_range(u, 1, true, false, false), 0);
        assert_eq!(g.unit_count_units_within_range(u, 0, true, true, true), 2);

        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.teams[t0].at_war[t1] = true;
        g.teams[t1].at_war[t0] = true;
        assert_eq!(g.unit_count_units_within_range(u, 1, true, true, false), 1);
        assert_eq!(g.unit_count_units_within_range(u, 3, true, false, false), 2);
        assert_eq!(g.unit_count_units_within_range(u, 3, true, true, true), 4);
    }

    #[test]
    fn promotion_derived_values() {
        let mut g = test_game();
        let d = g.d;
        let u = add_unit(&mut g, PlayerId(0), "UNIT_ADEPT", 1, 1);
        let promotion = |name: &str| d.t::<PromotionType>(name);

        // calcCombatLimit: the smallest non-zero limit among the unit and its promotions.
        assert_eq!(g.units[u].combat_limit, 100);
        g.units[u].has_promotion[promotion("PROMOTION_ILLUSION")] = true;
        g.unit_calc_combat_limit(u);
        assert_eq!(g.units[u].combat_limit, 90);
        g.units[u].has_promotion[promotion("PROMOTION_ILLUSION")] = false;
        g.unit_calc_combat_limit(u);
        assert_eq!(g.units[u].combat_limit, 100);

        // getExtraSpellMove: the moves of the summon perks (none since Extension I and II went).
        assert_eq!(g.unit_get_extra_spell_move(u), 0);

        // getSpellCasterXP: only for bFreeXP units.
        g.unit_change_spell_caster_xp(u, 12);
        assert_eq!(g.unit_get_spell_caster_xp(u), 12);
        let warrior = add_unit(&mut g, PlayerId(0), "UNIT_WARRIOR", 1, 1);
        g.unit_change_spell_caster_xp(warrior, 12);
        assert_eq!(g.unit_get_spell_caster_xp(warrior), 0);

        // getWithdrawlProbDefensive: never negative, 0 while immobile.
        g.units[warrior].extra_withdrawal = 15;
        let base = d.units[g.units[warrior].unit_type].withdrawl_prob_defensive;
        assert_eq!(g.unit_get_withdrawl_prob_defensive(warrior), (base + 15).max(0));
        g.units[warrior].extra_withdrawal = -1000;
        assert_eq!(g.unit_get_withdrawl_prob_defensive(warrior), 0);
        g.units[warrior].extra_withdrawal = 15;
        g.units[warrior].immobile_timer = 1;
        assert_eq!(g.unit_get_withdrawl_prob_defensive(warrior), 0);
    }
}
