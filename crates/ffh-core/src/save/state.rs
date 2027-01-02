//! [`Persist`] for every game-state type: ids and info-type indices, the CvStructs.h structs,
//! the game objects (`Unit`, `City`, `Player`, `Team`, `Plot`, `Area`, `PlotGroup`,
//! `SelectionGroup`, `Deal`), `Map`, `GameSetup` and the log. `Game` itself is in `mod.rs`;
//! `PathFinder` in `path_finder.rs`.
//!
//! Each struct is listed field by field in declaration order (`persist_struct!` destructures
//! it exhaustively): adding a field to one of these structs breaks the build here until the
//! field is added to its list (and `FORMAT_VERSION` is bumped).

use super::io::{persist_enum, persist_newtype, persist_struct};
use super::{LoadError, Persist, Reader, Writer};

use crate::area::Area;
use crate::city::City;
use crate::crusade::*;
use crate::deal::Deal;
use crate::deck::doom::{Doom, DoomSlot, DoomState, DoomTruce, SiteAct};
use crate::group::SelectionGroup;
use crate::ids::*;
use crate::log::{Audience, DoomNews, GameLog, LogEntry, LogMark, LogTag, RitualNews};
use crate::map::Map;
use crate::player::grand_plan::{GrandPlan, PlanOrder, Route as PlanRoute, Step as PlanStep};
use crate::player::Player;
use crate::plot::{Plot, Plots};
use crate::plot_group::PlotGroup;
use crate::rng::Rng;
use crate::setup::{GameSetup, PlayerSetup, SlotStatus, WildSlots};
use crate::structs::*;
use crate::team::Team;
use crate::unit::{Unit, UnitSex};
use ffh_data::*;

// ---- typed indices (ffh-data `define_idx!`, inner u16) and entity ids ----

persist_newtype!(
    ActivityType, AdvisorType, AlignmentType, AreaAIType, ArtStyleType, AttitudeType, AutomateType,
    BonusClassType, BonusType, BuildType, CalendarType,
    CardinalDirectionType, CitySizeType, CivicOptionType, CivicType, CivilizationType, ClimateType,
    CommandType, CommerceType, ContactType, ControlType, CorporationType, CultureLevelType,
    DamageType, DenialType, DiploCommentType, DiplomacyPowerType, DirectionType, DomainType,
    EmphasizeType, EspionageMissionType, EventTriggerType, EventType, FeatType,
    FeatureType, FlavorType, GameOptionType, GameSpeedType, GameStateType, GoodyType, HandicapType,
    HurryType, ImprovementType, InterfaceMessageType, InvisibleType, LeaderHeadType, MemoryType,
    MissionAIType, MissionType, MonthType, OrderType, PlayerOptionType, PlotType, ProbabilityType,
    ProcessType, ReligionType, RouteType, SeaLevelType, SeasonType,
    SpecialBuildingType, SpecialUnitType, SpecialistType, TaskType, TechType,
    TerrainType, TradeableItem, UnitAIType, UnitArtStyleType,
    UnitCombatType, VictoryType, VoteSourceType, VoteType, WarPlanType,
    WorldSizeType, YieldType, CityRoleType,
);

/// Format 103 took three spells out of the table. Apply that shift before later additions.
impl Persist for SpellType {
    fn write(&self, w: &mut Writer) {
        let i = super::io::type_index_before::<Self>(self.idx(), |v| w.before(v)) as i32;
        let old = if w.before(103) { super::spell_index_before_103(i) } else { i };
        SpellType::from_usize(old as usize).0.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let s = SpellType(Persist::read(r)?);
        let i = if r.before(103) { super::spell_index_since_103(s.i()) as usize } else { s.idx() };
        Ok(Self::from_usize(super::io::type_index_since::<Self>(i, |v| r.before(v))))
    }
}

/// Later formats added types before the cards', whose older numbers move up past them
/// (`io::types_added`).
macro_rules! persist_grown_type {
    ($($t:ident),*) => {$(
        impl Persist for $t {
            fn write(&self, w: &mut Writer) {
                $t::from_usize(super::io::type_index_before::<$t>(self.idx(), |v| w.before(v))).0.write(w);
            }
            fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
                let t = $t(Persist::read(r)?);
                Ok($t::from_usize(super::io::type_index_since::<$t>(t.idx(), |v| r.before(v))))
            }
        }
    )*};
}
persist_grown_type!(UnitType, UnitClassType, PromotionType, BuildingType, BuildingClassType, TraitType);

/// The capitals a player has had its golden age for, added by format 120: none in older saves.
impl Persist for crate::player::CapitalsClaimed {
    fn write(&self, w: &mut Writer) {
        if !w.before(120) {
            self.0.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Self(if r.before(120) { Vec::new() } else { Persist::read(r)? }))
    }
}

/// Whether a vassal is a Dominion, added by format 133 (`Game::found_old_dominions`).
impl Persist for crate::dominion::Dominion {
    fn write(&self, w: &mut Writer) {
        if !w.before(133) {
            self.0.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Self(if r.before(133) { false } else { Persist::read(r)? }))
    }
}

/// The Sidar's mist and Shades due, added by format 122: none in older saves.
impl Persist for crate::sidar::SidarState {
    fn write(&self, w: &mut Writer) {
        if !w.before(122) {
            let Self { mist_until, shades_due } = self;
            mist_until.write(w);
            shades_due.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        if r.before(122) {
            return Ok(Self::default());
        }
        Ok(Self { mist_until: Persist::read(r)?, shades_due: Persist::read(r)? })
    }
}

/// A city's settled Shades, added by format 122: older saves do not tell them from great people.
impl Persist for crate::sidar::SettledShades {
    fn write(&self, w: &mut Writer) {
        if !w.before(122) {
            self.0.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Self(if r.before(122) { Vec::new() } else { Persist::read(r)? }))
    }
}

/// Format 107 took a ritual out of the table: older numbers move down past it. Format 137 added one
/// before the cards'.
impl Persist for ProjectType {
    fn write(&self, w: &mut Writer) {
        let old = super::io::type_index_before::<Self>(self.idx(), |v| w.before(v));
        let old = if w.before(107) { super::project_index_before_107(old) } else { old };
        ProjectType::from_usize(old).0.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let p = ProjectType(Persist::read(r)?);
        let i = if r.before(107) { super::project_index_since_107(p.idx()) } else { p.idx() };
        Ok(ProjectType::from_usize(super::io::type_index_since::<Self>(i, |v| r.before(v))))
    }
}

/// The turn an effect ends, added by format 103: none in older saves.
impl Persist for crate::player::AmbushUntil {
    fn write(&self, w: &mut Writer) {
        if !w.before(103) {
            self.0.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Self(if r.before(103) { 0 } else { Persist::read(r)? }))
    }
}

/// A city's turn of betrayal, added by format 103: long past in older saves.
impl Persist for crate::council::BetrayalTurn {
    fn write(&self, w: &mut Writer) {
        if !w.before(103) {
            self.0.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Self(if r.before(103) { 0 } else { Persist::read(r)? }))
    }
}

/// A city's Planar Gate, added by format 106: empty and unset in older saves.
impl Persist for crate::ffh::planar_gate::PlanarGate {
    fn write(&self, w: &mut Writer) {
        if !w.before(106) {
            self.creature.write(w);
            self.charge.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        if r.before(106) {
            return Ok(Self::default());
        }
        Ok(Self { creature: Persist::read(r)?, charge: Persist::read(r)? })
    }
}

persist_enum!(ActionKind { 0 => None, 1 => Strike, 2 => Charge, 3 => Stab, 4 => Shoot, 5 => Spell, 6 => Bombard, 7 => Heal });
persist_struct!(RowActions { kind, count });

persist_newtype!(
    PlayerId, TeamId, UnitId, CityId, GroupId, AreaId, PlotGroupId, DealId, PlotIdx, TriggeredId, VoteId,
    PlayerVote, ArmyId, SeaId, SquadId, RouteId,
);

use crate::army::{Army, ArmyDomain, EscortTarget, Squad, SquadBody, Station, Waypoint};

// ---- trade (docs/TRADE.md) ----

use crate::trade::{CaravanSlot, Leg, Route, RouteRefusal};
persist_enum!(Leg { 0 => Out, 1 => Back });
persist_enum!(RouteRefusal {
    0 => NotACaravan, 1 => InRoute, 2 => NotInOwnCity, 3 => OriginOutpost, 4 => NoRouteFree, 5 => CoastalOnly,
    6 => OriginFull, 7 => SameCity, 8 => DestinationGone, 9 => NotRevealed, 10 => DestinationOutpost,
    11 => AtWar(p), 12 => NoOpenBorders(p), 13 => NoForeignTrade(p), 14 => NoPath, 15 => AlreadyLinked,
    16 => CargoNotBuilt, 17 => CargoDomestic, 18 => CargoNoCopy(b), 19 => CargoSame, 20 => NotInOrigin,
    21 => RouteGone,
});
persist_struct!(CaravanSlot { unit, reform_turns, bound, cargo, lost_turn, lost_to, pay_x100, delivering, premium });
persist_struct!(Route { id, owner, origin, destination, established, arrived, growth, slots, closed, closed_since, path, length, dest_pay_x100 });
persist_struct!(Army { id, owner, name, group, target_size, disband_to, formed_turn, domain, station, carried, commissioned, muster_picks, muster_progress, muster_since });
persist_struct!(Squad { id, owner, body, hand_set, fought_turn, fought, dealt });
impl Persist for SquadBody {
    fn write(&self, w: &mut Writer) {
        match *self {
            SquadBody::Army(a) => {
                0u8.write(w);
                a.write(w);
            }
            SquadBody::Garrison(c) => {
                1u8.write(w);
                c.write(w);
            }
            SquadBody::Loose => 2u8.write(w),
            SquadBody::Guard(c) => {
                3u8.write(w);
                c.write(w);
            }
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        match u8::read(r)? {
            0 => Ok(SquadBody::Army(ArmyId::read(r)?)),
            1 => Ok(SquadBody::Garrison(CityId::read(r)?)),
            2 => Ok(SquadBody::Loose),
            3 => Ok(SquadBody::Guard(CityId::read(r)?)),
            t => Err(LoadError::Corrupt(format!("squad body tag {t}"))),
        }
    }
}
impl Persist for Waypoint {
    fn write(&self, w: &mut Writer) {
        match self {
            Waypoint::Plot(q) => {
                0u8.write(w);
                q.write(w);
            }
            Waypoint::Army(a) => {
                1u8.write(w);
                a.write(w);
            }
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        match u8::read(r)? {
            0 => Ok(Waypoint::Plot(PlotIdx::read(r)?)),
            1 => Ok(Waypoint::Army(ArmyId::read(r)?)),
            t => Err(LoadError::Corrupt(format!("waypoint tag {t}"))),
        }
    }
}
impl Persist for ArmyDomain {
    fn write(&self, w: &mut Writer) {
        match self {
            ArmyDomain::Land => 0u8.write(w),
            ArmyDomain::Sea => 1u8.write(w),
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        match u8::read(r)? {
            0 => Ok(ArmyDomain::Land),
            1 => Ok(ArmyDomain::Sea),
            t => Err(LoadError::Corrupt(format!("army domain tag {t}"))),
        }
    }
}
impl Persist for Station {
    fn write(&self, w: &mut Writer) {
        match self {
            Station::None => 0u8.write(w),
            Station::Patrol(s) => {
                1u8.write(w);
                s.write(w);
            }
            Station::Escort(EscortTarget::Army(a)) => {
                2u8.write(w);
                a.write(w);
            }
            Station::Escort(EscortTarget::Group(g)) => {
                3u8.write(w);
                g.write(w);
            }
            Station::Raid(c) => {
                4u8.write(w);
                c.write(w);
            }
            Station::Escort(EscortTarget::Caravan(r, slot)) => {
                5u8.write(w);
                r.write(w);
                slot.write(w);
            }
            Station::Muster(c) => {
                6u8.write(w);
                c.write(w);
            }
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        match u8::read(r)? {
            0 => Ok(Station::None),
            1 => Ok(Station::Patrol(SeaId::read(r)?)),
            2 => Ok(Station::Escort(EscortTarget::Army(ArmyId::read(r)?))),
            3 => Ok(Station::Escort(EscortTarget::Group(GroupId::read(r)?))),
            4 => Ok(Station::Raid(CityId::read(r)?)),
            5 => {
                let route = RouteId::read(r)?;
                Ok(Station::Escort(EscortTarget::Caravan(route, u8::read(r)?)))
            }
            6 => Ok(Station::Muster(CityId::read(r)?)),
            t => Err(LoadError::Corrupt(format!("fleet station tag {t}"))),
        }
    }
}

// ---- CvStructs.h ----

persist_struct!(XYCoords { x, y });
persist_struct!(OrderData { order_type, data1, data2, save, empire, muster });
// Written by hand: format 123 alone lacks the Pillage mission.
impl Persist for MissionData {
    fn write(&self, w: &mut Writer) {
        let MissionData { mission_type, data1, data2, flags, push_turn } = self;
        let now = mission_type.idx();
        let lacks = w.before(124) && !w.before(123);
        MissionType::from_usize(now - usize::from(lacks && now > super::MISSION_NOT_IN_123.idx())).write(w);
        data1.write(w);
        data2.write(w);
        flags.write(w);
        push_turn.write(w);
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let mut mission_type: MissionType = Persist::read(r)?;
        if r.before(124) && !r.before(123) && mission_type.idx() >= super::MISSION_NOT_IN_123.idx() {
            mission_type = MissionType::from_usize(mission_type.idx() + 1);
        }
        Ok(MissionData { mission_type, data1: Persist::read(r)?, data2: Persist::read(r)?, flags: Persist::read(r)?, push_turn: Persist::read(r)? })
    }
}
persist_struct!(TradeData { item_type, data, offering, hidden });
persist_struct!(Tribute { other, turn, value, demand });
persist_struct!(EventTriggeredData {
    id, trigger, turn, player, city, plot_x, plot_y, unit, other_player, other_player_city, religion,
    corporation, building, text, global_text,
});
persist_struct!(EventPopup { triggered, launched });
persist_struct!(VoteSelectionSubData { vote, player, city, other_player, text });
persist_struct!(VoteSelectionData { id, vote_source, vote_options });
persist_struct!(VoteTriggeredData { id, vote_source, vote_option });
persist_struct!(PlotExtraYield { x, y, extra_yield });
persist_struct!(PlotExtraCost { x, y, cost });
persist_struct!(BuildingYieldChange { building_class, yield_type, change });
persist_struct!(BuildingCommerceChange { building_class, commerce_type, change });

// ---- RNG, setup, log ----

/// `CvRandom` is its seed (private field; `Rng::new` / `Rng::seed` round-trip it).
impl Persist for Rng {
    fn write(&self, w: &mut Writer) {
        self.seed().write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Rng::new(u32::read(r)?))
    }
}

impl Persist for SlotStatus {
    fn write(&self, w: &mut Writer) {
        w.u8(match self {
            SlotStatus::Open => 0,
            SlotStatus::Computer => 1,
            SlotStatus::Closed => 2,
            SlotStatus::Taken => 3,
        });
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(match r.u8()? {
            0 => SlotStatus::Open,
            1 => SlotStatus::Computer,
            2 => SlotStatus::Closed,
            3 => SlotStatus::Taken,
            b => return Err(LoadError::Corrupt(format!("slot status {b}"))),
        })
    }
}

persist_struct!(PlayerSetup { civ, leader, team, handicap, art_style, slot_status, human, leader_name, civ_description, host });
// Written by hand: a save from before format 117 has the barbarian slot alone (`Game::split_the_barbarians`).
impl Persist for WildSlots {
    fn write(&self, w: &mut Writer) {
        if w.before(117) {
            return;
        }
        let WildSlots { animals, devils, guardians } = self;
        animals.write(w);
        devils.write(w);
        guardians.write(w);
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        if r.before(117) {
            return Ok(WildSlots { animals: PlayerId(u8::MAX), devils: PlayerId(u8::MAX), guardians: PlayerId(u8::MAX) });
        }
        Ok(WildSlots { animals: Persist::read(r)?, devils: Persist::read(r)?, guardians: Persist::read(r)? })
    }
}
persist_struct!(GameSetup {
    world_size, climate, sea_level, game_speed, calendar, options, victories, game_turn, max_turns,
    target_score, max_city_elimination, sync_rand_seed, map_rand_seed,
    map_script, players, barbarian, wild, crusade,
});

// ---- crusades (docs/CRUSADE.md) ----

persist_newtype!(CrusadeId);
persist_struct!(CrusadeRules {
    term, pledge_deadline, obligation_percent, far_obligation_percent,
    muster_percent, recover_health_percent, recover_turns, engage_turns, city_pop_gold,
    city_building_percent, loan_max_turns,
});

impl Persist for CrusadeKind {
    fn write(&self, w: &mut Writer) {
        match self {
            CrusadeKind::Council(vs) => {
                w.u8(0);
                vs.write(w);
            }
            CrusadeKind::Loan { borrower } => {
                w.u8(1);
                borrower.write(w);
            }
            CrusadeKind::Direct => w.u8(2),
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(match r.u8()? {
            0 => CrusadeKind::Council(Persist::read(r)?),
            1 => CrusadeKind::Loan { borrower: Persist::read(r)? },
            2 => CrusadeKind::Direct,
            b => return Err(LoadError::Corrupt(format!("crusade kind {b}"))),
        })
    }
}

impl Persist for Objective {
    fn write(&self, w: &mut Writer) {
        match self {
            Objective::Term => w.u8(0),
            Objective::Capture(plots) => {
                w.u8(1);
                plots.write(w);
            }
            Objective::Recover => w.u8(2),
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(match r.u8()? {
            0 => Objective::Term,
            1 => Objective::Capture(Persist::read(r)?),
            2 => Objective::Recover,
            b => return Err(LoadError::Corrupt(format!("crusade objective {b}"))),
        })
    }
}

impl Persist for Pledge {
    fn write(&self, w: &mut Writer) {
        match self {
            Pledge::Refuse => w.u8(0),
            Pledge::Strength(s) => {
                w.u8(1);
                s.write(w);
            }
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(match r.u8()? {
            0 => Pledge::Refuse,
            1 => Pledge::Strength(Persist::read(r)?),
            b => return Err(LoadError::Corrupt(format!("pledge {b}"))),
        })
    }
}

impl Persist for HostState {
    fn write(&self, w: &mut Writer) {
        w.u8(match self {
            HostState::Muster => 0,
            HostState::March => 1,
            HostState::Engage => 2,
            HostState::Recover => 3,
        });
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(match r.u8()? {
            0 => HostState::Muster,
            1 => HostState::March,
            2 => HostState::Engage,
            3 => HostState::Recover,
            b => return Err(LoadError::Corrupt(format!("host state {b}"))),
        })
    }
}

impl Persist for Dissolution {
    fn write(&self, w: &mut Writer) {
        w.u8(match self {
            Dissolution::Objective => 0,
            Dissolution::Term => 1,
            Dissolution::NoUnits => 2,
            Dissolution::TargetGone => 3,
            Dissolution::LoansEnded => 4,
        });
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(match r.u8()? {
            0 => Dissolution::Objective,
            1 => Dissolution::Term,
            2 => Dissolution::NoUnits,
            3 => Dissolution::TargetGone,
            4 => Dissolution::LoansEnded,
            b => return Err(LoadError::Corrupt(format!("dissolution {b}"))),
        })
    }
}

persist_struct!(Call { player, obligation, answer, settled });
persist_struct!(Lender {
    player, delivered, units, credit, first_credit_turn, first_lend_turn, [before 105: bool] term_end, credits, deals,
});
persist_struct!(HostAi { state, since, rally, goal });
persist_struct!(Crusade {
    id, kind, host, target, victim, objective, start_turn, end_turn, deadline_turn, calls, lenders,
    victim_plots, had_units, dissolving, defend, engaged, ai,
});
persist_struct!(LentRecord { crusade, lender, strength, turn, credited, engaged });

use crate::unit::fallen::FallenUnit;
impl Persist for UnitSex {
    fn write(&self, w: &mut Writer) {
        if w.before(99) {
            return;
        }
        w.u8(match self {
            Self::Unspecified => 0,
            Self::Male => 1,
            Self::Female => 2,
        });
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        if r.version < 99 {
            return Ok(Self::Unspecified);
        }
        match r.u8()? {
            0 => Ok(Self::Unspecified),
            1 => Ok(Self::Male),
            2 => Ok(Self::Female),
            _ => Err(LoadError::Corrupt("invalid unit sex".into())),
        }
    }
}

persist_struct!(FallenUnit { id, unit_type, name, sex, ai_type, experience, level, promotions, religion, wounds, died, returns });
persist_struct!(LenderReport { player, called, obligation, refused, delivered, credit, late_credit, spoils, cities });
persist_struct!(CrusadeReport {
    id, kind, target, start_turn, end_turn, reason, pool, wealth, delivered, engaged, refusals, lenders,
});
use crate::horde::{Horde, HordeSquad};
persist_struct!(HordeSquad { units, target, end_turn });
persist_struct!(Horde { host, summoner, squads });
persist_enum!(Audience { 0 => Tools, 1 => Everyone, 2 => Players(players) });
persist_enum!(LogMark { 0 => Event, 1 => City, 2 => Loss, 3 => Kill, 4 => Retreat });
persist_enum!(RitualNews { 0 => Began, 1 => Abandoned, 2 => Completed });
persist_enum!(DoomNews { 0 => Started, 1 => Act, 2 => Cleansed, 3 => Failed });
persist_enum!(LogTag { 0 => None, 1 => Battle(report), 2 => Ritual(news), 3 => Doom(news) });
// `LogEntry::at` is presentation only and not saved (it reads back as `None`), so the entry is
// written by hand rather than with `persist_struct!`.
impl Persist for LogEntry {
    fn write(&self, w: &mut Writer) {
        let LogEntry { turn, player, text, at: _, audience, mark, tag } = self;
        turn.write(w);
        player.write(w);
        text.write(w);
        audience.write(w);
        mark.write(w);
        tag.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(LogEntry {
            turn: Persist::read(r)?,
            player: Persist::read(r)?,
            text: Persist::read(r)?,
            at: None,
            audience: Persist::read(r)?,
            mark: Persist::read(r)?,
            tag: Persist::read(r)?,
        })
    }
}
// `GameLog::diplo` is presentation only and not saved (as `LogEntry::at`).
impl Persist for GameLog {
    fn write(&self, w: &mut Writer) {
        let GameLog { enabled, entries, cap, diplo: _ } = self;
        enabled.write(w);
        entries.write(w);
        cap.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(GameLog { enabled: Persist::read(r)?, entries: Persist::read(r)?, cap: Persist::read(r)?, diplo: Vec::new() })
    }
}

// ---- game objects ----

persist_struct!(Unit {
    id, group, x, y, last_move_turn, recon_x, recon_y, game_turn_created, damage, moves, experience,
    level, cargo, cargo_capacity, attack_plot_x, attack_plot_y, combat_timer, [before 131: i32]
    fortify_turns, blitz_count, amphib_count, river_count, enemy_route_count, always_heal_count,
    hills_double_move_count, [before 131: i32] extra_visibility_range, trained_specialty, extra_moves,
    extra_move_discount, extra_air_range, extra_intercept, extra_evasion,
    [before 131: i32] [before 131: i32] extra_withdrawal, extra_collateral_damage, extra_bombard_rate,
    extra_enemy_heal, extra_neutral_heal, extra_friendly_heal, same_tile_heal, adjacent_tile_heal,
    extra_combat_percent, extra_city_attack_percent, extra_city_defense_percent,
    extra_hills_attack_percent, extra_hills_defense_percent, revolt_protection,
    collateral_damage_protection, [before 123: i32] upgrade_discount, experience_percent,
    kamikaze_percent, immobile_timer, made_attack, made_interception, promotion_ready,
    death_delay, blockading, air_combat, flee_withdrawl, has_casted, [before 103: bool] terraformer, alive,
    ai_control, boarding, [before 131: i32] [before 131: i32] double_fortify_bonus,
    fear, flying, held, [before 103: i32] ignore_building_defense, immortal, immune_to_capture,
    [before 131: i32] immune_to_fear, immune_to_magic, invisible, only_defensive,
    see_invisible, summoner, target_weakest_unit, target_weakest_unit_counter, twincast,
    water_walking, better_defender_than_percent, combat_heal_percent,
    combat_limit, combat_percent_in_borders, combat_percent_global_counter, delayed_spell, delayed_spell_target, breaking_ice, duration,
    free_promotion_pick, gold_from_combat, invisible_type, race, religion, resist, resist_modify,
    scenario_counter, spell_caster_xp, spell_damage_modify, total_damage_type_attack,
    work_rate_modify, bonus_affinity, bonus_affinity_amount, damage_type_attack, damage_type_resist,
    auto_spell_cast, owner, capturing_player, unit_type, leader_unit_type, combat_unit,
    transport_unit, extra_domain_modifier, name, sex, script_data, has_promotion,
    terrain_double_move_count, feature_double_move_count, extra_terrain_attack_percent,
    extra_terrain_defense_percent, extra_feature_attack_percent, extra_feature_defense_percent,
    extra_unit_combat_modifier, ai_birthmark, ai_type, ai_groupflag, ai_origin_x, ai_origin_y,
    ai_suicide_summon, ai_allowed_perm_defense, ai_allowed_patrol, ai_allowed_explore, army, waypoint,
    squad, squad_cell, fought_turn, fought, stat_flat, stat_pct, attacks_made, assault, battle_heal_turn, xp_carry, lent, packed_city,
    battle_summon, sea_turns, sea_out_of_range, intercepted, shore_fired, reinforced, wounds, route,
    aura_promotions, bound_summon, summon_released, summon_lost, [since 142] wonder_promotion_spent,
});

use crate::ffh::cards::map_rules::{PackedBuilding, PackedCity};
persist_struct!(PackedBuilding { building, count, original_owner, original_time });
persist_struct!(PackedCity { name, origin, population, buildings });

persist_enum!(DoomState { 0 => Waiting, 1 => Running, 2 => Cleansed, 3 => Failed });
persist_struct!(SiteAct { unit, defile, left });
persist_struct!(DoomTruce { units, player, until });

/// Format 116 made the cards events: `truces` and `leashed` are new.
impl Persist for Doom {
    fn write(&self, w: &mut Writer) {
        let Doom { dealt, slots, truces, leashed, slain } = self;
        dealt.write(w);
        slots.write(w);
        if !w.before(116) {
            truces.write(w);
            leashed.write(w);
        }
        if !w.before(140) {
            slain.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Doom {
            dealt: Persist::read(r)?,
            slots: Persist::read(r)?,
            truces: if r.before(116) { Vec::new() } else { Persist::read(r)? },
            leashed: if r.before(116) { Vec::new() } else { Persist::read(r)? },
            slain: if r.before(140) { Vec::new() } else { Persist::read(r)? },
        })
    }
}

/// Before format 116 a slot said only whether its card was revealed and had fired: one that had
/// reads as failed (`Game::deal_the_events` puts the deck right).
impl Persist for DoomSlot {
    fn write(&self, w: &mut Writer) {
        let DoomSlot { threshold, card, state, site, ends, by, units, guards, targets, until, holders, acts, corrupted, prophesied } = self;
        threshold.write(w);
        card.write(w);
        if w.before(116) {
            let fired = *state != DoomState::Waiting;
            fired.write(w);
            fired.write(w);
            targets.write(w);
            return;
        }
        state.write(w);
        site.write(w);
        ends.write(w);
        by.write(w);
        units.write(w);
        guards.write(w);
        targets.write(w);
        until.write(w);
        holders.write(w);
        acts.write(w);
        if !w.before(137) {
            corrupted.write(w);
        }
        if !w.before(140) {
            prophesied.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        let (threshold, card) = (Persist::read(r)?, Persist::read(r)?);
        if r.before(116) {
            let _revealed = bool::read(r)?;
            let state = if bool::read(r)? { DoomState::Failed } else { DoomState::Waiting };
            return Ok(DoomSlot { threshold, card, state, targets: Persist::read(r)?, ..Default::default() });
        }
        Ok(DoomSlot {
            threshold,
            card,
            state: Persist::read(r)?,
            site: Persist::read(r)?,
            ends: Persist::read(r)?,
            by: Persist::read(r)?,
            units: Persist::read(r)?,
            guards: Persist::read(r)?,
            targets: Persist::read(r)?,
            until: Persist::read(r)?,
            holders: Persist::read(r)?,
            acts: Persist::read(r)?,
            corrupted: if r.before(137) { false } else { Persist::read(r)? },
            prophesied: if r.before(140) { false } else { Persist::read(r)? },
        })
    }
}
use crate::armageddon::{Armageddon, Lifeboat, LifeboatKind, Winter};
use crate::ffh::wild_gate::{WildGate, WildGateKind};
persist_enum!(LifeboatKind { 0 => Carcosa, 1 => Wonder, 2 => Culture });
persist_struct!(Lifeboat { kind, building, plot, razed });

/// Format 116 added `ends` (`Game::deal_the_events` sets an older winter's).
impl Persist for Winter {
    fn write(&self, w: &mut Writer) {
        let Winter { auric, plot, ends, over } = self;
        auric.write(w);
        plot.write(w);
        if !w.before(116) {
            ends.write(w);
        }
        over.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Winter { auric: Persist::read(r)?, plot: Persist::read(r)?, ends: if r.before(116) { 0 } else { Persist::read(r)? }, over: Persist::read(r)? })
    }
}

/// Format 107 added `winter`, 108 `respites`, 116 `reached` (`Game::deal_the_events` sets an older
/// save's), 137 `carcosa_raised`: none in older saves.
impl Persist for Armageddon {
    fn write(&self, w: &mut Writer) {
        let Armageddon { lifeboats, reached, began, timer, bridges, hyborem_done, winter, respites, carcosa_raised } = self;
        lifeboats.write(w);
        began.write(w);
        timer.write(w);
        bridges.write(w);
        hyborem_done.write(w);
        if !w.before(107) {
            winter.write(w);
        }
        if !w.before(108) {
            respites.write(w);
        }
        if !w.before(116) {
            reached.write(w);
        }
        if !w.before(137) {
            carcosa_raised.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Armageddon {
            lifeboats: Persist::read(r)?,
            began: Persist::read(r)?,
            timer: Persist::read(r)?,
            bridges: Persist::read(r)?,
            hyborem_done: Persist::read(r)?,
            winter: if r.before(107) { None } else { Persist::read(r)? },
            respites: if r.before(108) { Vec::new() } else { Persist::read(r)? },
            reached: if r.before(116) { false } else { Persist::read(r)? },
            carcosa_raised: if r.before(137) { false } else { Persist::read(r)? },
        })
    }
}
persist_enum!(AreaEffectKind { 0 => Blizzard, 1 => Storm, 2 => Fog, 3 => PillarOfDawn, 4 => RagingSeas });
persist_enum!(WildGateKind { 0 => Seal, 1 => Cult });
persist_struct!(WildGate { kind, plot, owner, charge, units });
persist_struct!(AreaEffect { kind, owner, plot, radius, until, moved });
persist_enum!(SpellTarget { 0 => Plot(t), 1 => City(c), 2 => Unit(u), 3 => Player(p), 4 => Choice(i) });

persist_struct!(City {
    id, x, y, rally_x, rally_y, game_turn_founded, game_turn_acquired, population, highest_population,
    working_population, specialist_population, num_great_people, base_great_people_rate,
    great_people_rate_modifier, great_people_progress, num_world_wonders, num_team_wonders,
    num_national_wonders, num_buildings, government_center_count, maintenance, maintenance_modifier,
    war_weariness_modifier, hurry_anger_modifier, heal_rate, espionage_health_counter,
    fresh_water_good_health, fresh_water_bad_health,
    feature_good_health, feature_bad_health, building_good_health, building_bad_health,
    power_good_health, power_bad_health, bonus_good_health, bonus_bad_health, hurry_anger_timer,
    conscript_anger_timer, defy_resolution_anger_timer, happiness_timer, military_happiness_units,
    building_good_happiness, building_bad_happiness, extra_building_good_happiness,
    extra_building_bad_happiness, extra_building_good_health, extra_building_bad_health,
    feature_good_happiness, feature_bad_happiness, bonus_good_happiness, bonus_bad_happiness,
    religion_good_happiness, religion_bad_happiness, extra_happiness, extra_health,
    no_unhappiness_count, no_unhealthy_population_count, building_only_healthy_count, food,
    food_kept, max_food_kept_percent, overflow_production, feature_production,
    military_production_modifier, space_production_modifier, extra_trade_routes,
    trade_route_modifier, foreign_trade_route_modifier, building_defense, building_bombard_defense,
    free_experience, curr_airlift, max_airlift, air_modifier, air_unit_capacity, nuke_modifier,
    free_specialist, power_count, dirty_power_count, defense_damage, last_defense_damage,
    occupation_timer, culture_update_timer, specialist_free_experience,
    never_lost, bombarded, besieged_by_bombard, siege_turns, siege_relief_turns, guard_muster, guard_type_waits, betrayal_turn, drafted, airlift_targeted, we_love_the_king_day, citizens_automated,
    production_automated, plundered, owner, previous_owner, original_owner, culture_level,
    settlement, civ, legion_civ, mutate_chance, plot_radius, resist_magic, unhappy_production,
    sea_plot_yield, river_plot_yield, base_yield_rate, yield_rate_modifier,
    power_yield_rate_modifier, bonus_yield_rate_modifier, trade_yield, corporation_yield,
    extra_specialist_yield, commerce_rate, production_to_commerce_modifier, building_commerce,
    specialist_commerce, religion_commerce, corporation_commerce, commerce_rate_modifier,
    commerce_happiness_per, domain_free_experience, domain_production_modifier, culture,
    num_revolts, ever_owned, revealed, name, script_data,
    no_bonus, free_bonus, num_bonuses, num_corp_produced_bonuses, project_production,
    building_production, building_production_time, building_original_owner,
    building_original_time, unit_production, unit_production_time, great_people_unit_rate,
    great_people_unit_progress, specialist_count, max_specialist_count, force_specialist_count,
    free_specialist_count, improvement_free_specialists, religion_influence,
    state_religion_happiness, unit_combat_free_experience, free_promotion_count,
    num_real_building, num_free_building, working_plot, has_religion, has_corporation,
    order_queue, events_occured, building_yield_change, building_commerce_change,
    building_happy_change, building_health_change, ai_assign_work_dirty, ai_choose_production_dirty, ai_emphasize,
    ai_emphasize_avoid_growth_count, ai_emphasize_great_people_count, ai_emphasize_yield_count,
    ai_emphasize_commerce_count, ai_emphasize_avoid_angry_citizens_count,
    ai_emphasize_avoid_unhealthy_citizens_count, waypoint, direct_rule, role, role_overridden,
    specialty, specialty_class, specialty_mana, specialty_options, specialty_draft_turn,
    free_bonus_choices, muster_production, ritual_charges,
    outpost, lane_cut_turns, lane, sally, raid_percent, raid_turns, raid_stripped, wonder, planar_gate, shades,
});
use crate::raid::Sally;
persist_enum!(Sally { 0 => Never, 1 => Favoured, 2 => Always });
use crate::raid_war::RaidSide;
// (Per-team, so grown with a new player slot: a fresh entry is no raid war.)
impl crate::save::Persist for RaidSide {
    fn write(&self, w: &mut crate::save::Writer) {
        w.u8(match self {
            RaidSide::None => 0,
            RaidSide::Raider => 1,
            RaidSide::Raided => 2,
        });
    }
    fn read(r: &mut crate::save::Reader<'_>) -> Result<Self, crate::save::LoadError> {
        match r.u8()? {
            0 => Ok(RaidSide::None),
            1 => Ok(RaidSide::Raider),
            2 => Ok(RaidSide::Raided),
            b => Err(crate::save::LoadError::Corrupt(format!("RaidSide tag {b}"))),
        }
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(RaidSide::None)
    }
}

use crate::capitulation::{WarCapital, WarCapitals};
use crate::casus_belli::{CasusBelli, CasusBelliCause, WarStanding};
persist_enum!(CasusBelliCause { 0 => Raided, 1 => LentUnits });
persist_struct!(CasusBelli { cause, until });
// (Per-team, so grown with a new player slot: a fresh entry is no standing.)
impl crate::save::Persist for WarStanding {
    fn write(&self, w: &mut crate::save::Writer) {
        match self {
            WarStanding::None => w.u8(0),
            WarStanding::Unprovoked => w.u8(1),
            WarStanding::Justified(c) => {
                w.u8(2);
                crate::save::Persist::write(c, w);
            }
            WarStanding::Defending => w.u8(3),
        }
    }
    fn read(r: &mut crate::save::Reader<'_>) -> Result<Self, crate::save::LoadError> {
        match r.u8()? {
            0 => Ok(WarStanding::None),
            1 => Ok(WarStanding::Unprovoked),
            2 => Ok(WarStanding::Justified(crate::save::Persist::read(r)?)),
            3 => Ok(WarStanding::Defending),
            b => Err(crate::save::LoadError::Corrupt(format!("WarStanding tag {b}"))),
        }
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(WarStanding::None)
    }
}

use crate::vassals::{VassalMandate, VassalWaypoint};

impl Persist for VassalMandate {
    fn write(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn read(r: &mut Reader) -> Result<Self, LoadError> {
        VassalMandate::from_u8(r.u8()?).ok_or_else(|| LoadError::Corrupt("invalid VassalMandate".to_string()))
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(VassalMandate::Steady)
    }
}

impl Persist for VassalWaypoint {
    fn write(&self, w: &mut Writer) {
        match *self {
            VassalWaypoint::None => w.u8(0),
            VassalWaypoint::Assault(c) => {
                w.u8(1);
                c.write(w);
            }
            VassalWaypoint::Defend(c) => {
                w.u8(2);
                c.write(w);
            }
            VassalWaypoint::Support(a) => {
                w.u8(3);
                a.write(w);
            }
            VassalWaypoint::Raid(c) => {
                w.u8(4);
                c.write(w);
            }
        }
    }
    fn read(r: &mut Reader) -> Result<Self, LoadError> {
        match r.u8()? {
            0 => Ok(VassalWaypoint::None),
            1 => Ok(VassalWaypoint::Assault(CityId::read(r)?)),
            2 => Ok(VassalWaypoint::Defend(CityId::read(r)?)),
            3 => Ok(VassalWaypoint::Support(ArmyId::read(r)?)),
            4 => Ok(VassalWaypoint::Raid(CityId::read(r)?)),
            _ => Err(LoadError::Corrupt("invalid VassalWaypoint".to_string())),
        }
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(VassalWaypoint::None)
    }
}

const PLAN_ROUTES: [PlanRoute; 5] = [PlanRoute::None, PlanRoute::Domination, PlanRoute::BuildLifeboat, PlanRoute::SeizeLifeboat, PlanRoute::Doom];
// Written by hand: before format 139 there were two routes to the turn limit (tags 5 and 6), which
// read as none chosen.
impl Persist for PlanRoute {
    fn write(&self, w: &mut Writer) {
        w.u8(PLAN_ROUTES.iter().position(|r| r == self).expect("every route") as u8);
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        match r.u8()? {
            5 | 6 if r.before(139) => Ok(PlanRoute::None),
            b => PLAN_ROUTES.get(b as usize).copied().ok_or_else(|| LoadError::Corrupt(format!("PlanRoute tag {b}"))),
        }
    }
}
persist_enum!(PlanStep { 0 => BuildUp, 1 => Expand, 2 => Spike, 3 => Secure, 4 => Survive });
// Written by hand: a save from before format 115 holds no garrisons.
impl Persist for PlanOrder {
    fn write(&self, w: &mut Writer) {
        let PlanOrder { route, step, garrison } = self;
        route.write(w);
        step.write(w);
        if !w.before(115) {
            garrison.write(w);
        }
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(PlanOrder { route: Persist::read(r)?, step: Persist::read(r)?, garrison: if r.version < 115 { Vec::new() } else { Persist::read(r)? } })
    }
}
persist_struct!(WarCapital { enemy, plot, held, told });
// Written by hand: a save from before format 119 holds none.
impl Persist for WarCapitals {
    fn write(&self, w: &mut Writer) {
        if !w.before(119) {
            self.0.write(w);
        }
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(WarCapitals(if r.version < 119 { Vec::new() } else { Persist::read(r)? }))
    }
}
// Written by hand: a save from before format 101 holds no plan, one from before 114 no order.
impl Persist for GrandPlan {
    fn write(&self, w: &mut Writer) {
        if w.before(101) {
            return;
        }
        let GrandPlan { route, route_since, step, since, until, target, unit, goal, at_war, rest_until, order, order_ended } = self;
        route.write(w);
        route_since.write(w);
        step.write(w);
        since.write(w);
        until.write(w);
        target.write(w);
        unit.write(w);
        goal.write(w);
        at_war.write(w);
        rest_until.write(w);
        if w.before(114) {
            return;
        }
        order.write(w);
        order_ended.write(w);
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        if r.version < 101 {
            return Ok(GrandPlan::default());
        }
        Ok(GrandPlan {
            route: Persist::read(r)?,
            route_since: Persist::read(r)?,
            step: Persist::read(r)?,
            since: Persist::read(r)?,
            until: Persist::read(r)?,
            target: Persist::read(r)?,
            unit: Persist::read(r)?,
            goal: Persist::read(r)?,
            at_war: Persist::read(r)?,
            rest_until: Persist::read(r)?,
            order: if r.version < 114 { PlanOrder::default() } else { Persist::read(r)? },
            order_ended: if r.version < 114 { None } else { Persist::read(r)? },
        })
    }
}

persist_struct!(Player {
    id, personality_type, last_state_religion, parent, team, starting_x, starting_y,
    total_population, total_land, total_land_scored, gold, gold_per_turn,
    golden_age_turns, num_unit_golden_ages, strike_turns, anarchy_turns, max_anarchy_turns,
    anarchy_modifier, golden_age_modifier, global_hurry_modifier, great_people_created,
    great_generals_created, great_people_threshold_modifier, great_generals_threshold_modifier,
    great_people_rate_modifier, great_general_rate_modifier, domestic_great_general_rate_modifier,
    state_religion_great_people_rate_modifier, max_global_building_production_modifier,
    max_team_building_production_modifier, max_player_building_production_modifier,
    free_experience, feature_production_modifier, worker_speed_modifier,
    improvement_upgrade_rate_modifier, military_production_modifier, space_production_modifier,
    city_defense_modifier, num_nuke_units, num_outside_units, base_free_units,
    base_free_military_units, free_units_population_percent,
    free_military_units_population_percent, gold_per_unit, gold_per_military_unit, extra_unit_cost,
    num_military_units, happy_per_military_unit, [before 126: i32] conscript_count,
    max_conscript, highest_unit_level, overflow_research, no_unhealthy_population_count,
    exp_in_border_modifier, building_only_healthy_count, distance_maintenance_modifier,
    num_cities_maintenance_modifier, corporation_maintenance_modifier, total_maintenance,
    [before 128: i32] level_experience_modifier, extra_health, building_good_health,
    building_bad_health, extra_happiness, building_happiness, largest_city_happiness,
    war_weariness_percent_anger, war_weariness_modifier, free_specialist, no_foreign_trade_count,
    no_corporations_count, no_foreign_corporations_count, coastal_trade_routes, trade_routes,
    revolution_timer, conversion_timer, state_religion_count, no_non_state_religion_spread_count,
    state_religion_happiness, non_state_religion_happiness,
    state_religion_unit_production_modifier, state_religion_building_production_modifier,
    state_religion_free_experience, capital_city, cities_lost, wins_vs_barbs, assets, power,
    population_score, land_score, tech_score, wonders_score, combat_experience,
    pop_rush_hurry_count, inflation_modifier, alive, ever_alive, turn_active, auto_moves, end_turn,
    extended_game, founded_first_city, strike, human, conquest_mode, favorite_religion,
    tower_vic_flag, sum_sui_mode, adaptive, agnostic, assimilation, declaring_war, disable_human,
    ambush_in_own_lands, ambush_until, ignore_food, insane, see_invisible, sprawling, alignment, disable_production,
    disable_research, disable_spellcasting, discover_rand_modifier, enslavement_chance,
    free_xp_from_combat, heal_change, heal_change_enemy, max_cities, no_diplomacy_with_enemies,
    raid_gold_modifier, players_killed, real_player, resist_enemy_modify, resist_modify,
    sanctuary_timer, starting_gold, summon_duration, temp_player_timer, upgrade_cost_modifier,
    traits, specialist_type_extra_commerce, sea_plot_yield, yield_rate_modifier,
    capital_yield_rate_modifier, extra_yield_threshold, trade_yield_modifier, free_city_commerce,
    commerce_percent, commerce_rate, commerce_rate_modifier, capital_commerce_rate_modifier,
    state_religion_building_commerce, specialist_extra_commerce, commerce_flexible_count,
    gold_per_turn_by_player, feat_accomplished, options,
    script_data, bonus_export, bonus_import, land_mana, land_mana_attached, improvement_count, free_building_count,
    extra_building_happiness, extra_building_health, feature_happiness, unit_class_count,
    unit_class_making, building_class_count, building_class_making, hurry_count,
    special_building_not_required_count, has_civic_option_count, [before 128: Vec<i32>]
    has_religion_count, has_corporation_count, [before 128: Vec<i32>] specialist_valid_count,
    researching_tech, loyal_member, civics, specialist_extra_yield, improvement_yield_change,
    triggers_fired, group_cycle, research_queue, city_names, plot_groups, cities, units, groups,
    events_triggered, next_triggered_id, event_popups, events_occured, event_countdown,
    free_unit_combat_promotions, free_unit_class_promotions, votes, unit_extra_costs,
    score_history, economy_history, industry_history, agriculture_history, power_history,
    culture_history, ai_civic_timer, grand_plan, ai_religion_timer, ai_num_train_ai_units,
    ai_num_ai_units, ai_peacetime_trade_value, ai_peacetime_grant_value, ai_gold_traded_to,
    ai_attitude_extra, ai_first_contact, ai_memory_count,
    tributes, armies, army_count, muster_levy_percent, muster_pool,
    governor_priorities, once_spells, card_traits, alignment_attitude, inspired, inspired_window, inspired_before,
    world_ritual_completions, world_ritual_refunds, world_spell_casts, tithe_target,
    world_ritual_pending, recovering, fallen, [before 133: Option<PlayerId>] vassal_bonus_to, vassal_bonus_sent,
    capitals_claimed, sidar,
});

persist_struct!(Team {
    id, num_members, alive_count, ever_alive_count, num_cities, total_population, total_land,
    nuke_interception, extra_water_see_from_count, map_trading_count,
    gold_trading_count, open_borders_trading_count, defensive_pact_trading_count,
    permanent_alliance_trading_count, vassal_trading_count, bridge_building_count,
    irrigation_count, ignore_irrigation_count, water_work_count,
    enemy_war_weariness_modifier, river_trade_count, map_centering,
    capitulated, barbarian_ally, no_civic_anger, stolen_visibility_timer, war_weariness,
    tech_share_count, commerce_flexible_count, extra_moves, force_team_vote_eligibility_count,
    at_war, has_met, permanent_war_peace, open_borders, defensive_pact, force_peace, vassal,
    can_launch, route_change, project_count, project_making, unit_class_count,
    building_class_count, obsolete_building_count, research_progress, tech_count,
    terrain_trade_count, victory_countdown, has_tech,
    improvement_yield_change, revealed_bonuses, ai_worst_enemy,
    ai_war_plan_state_counter, ai_at_war_counter, ai_at_peace_counter, ai_has_met_counter,
    ai_open_borders_counter, ai_defensive_pact_counter, ai_share_war_counter, ai_war_success,
    ai_enemy_peacetime_trade_value, ai_enemy_peacetime_grant_value, ai_war_plan, truce_until, raid_war, raid_quiet,
    casus_belli, war_standing, war_capitals, dominion, vassal_mandate, vassal_war_offense, vassal_raid_offense, vassal_waypoint,
});

persist_struct!(Plot {
    x, y, area, ownership_duration, improvement_duration, upgrade_progress, force_unowned_timer,
    city_radius_count, river_id, min_original_start_dist, recon_count, river_crossing_count,
    starting_plot, hills, n_of_river, w_of_river, irrigated, potential_city_work, owner, plot_type,
    terrain_type, feature_type, bonus_type, improvement_type, route_type, river_ns_direction,
    river_we_direction, plot_city, working_city, working_city_override, yields, culture,
    found_value, player_city_radius_count, plot_group, visibility_count, stolen_visibility_count,
    blockaded_count, revealed_owner, river_crossing, revealed, revealed_improvement_type,
    revealed_route_type, script_data, build_progress, culture_range_cities,
    invisible_visibility_count, units, move_disabled_ai, move_disabled_human, build_disabled,
    found_disabled, python_active, min_level, plot_counter, portal_exit_x, portal_exit_y,
    temp_terrain_timer, real_terrain_type, grafted, sea, sea_ice,
});

/// The map's plots, saved as a `Vec<Plot>` (the same bytes).
impl Persist for Plots {
    fn write(&self, w: &mut Writer) {
        w.len(self.len());
        for p in self {
            p.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, LoadError> {
        Ok(Plots::from(Vec::<Plot>::read(r)?))
    }
    fn grow(&mut self, slots: &super::io::Slots) {
        for p in self.iter_mut() {
            p.grow(slots);
        }
    }
    fn fresh(_: Option<&Self>) -> Option<Self> {
        Some(Plots::default())
    }
}

persist_struct!(Area {
    id, num_tiles, num_owned_tiles, num_river_edges, num_units, num_cities, total_population,
    num_starting_plots, water, units_per_player, animals_per_player, cities_per_player,
    population_per_player, building_good_health, building_bad_health, building_happiness,
    free_specialist, power, best_found_value, num_revealed_tiles, clean_power_count,
    border_obstacle_count, area_ai_type, target_cities, yield_rate_modifier, num_train_ai_units,
    num_ai_units, num_bonuses, num_improvements,
});

persist_struct!(PlotGroup { id, owner, num_bonuses, plots });

persist_struct!(SelectionGroup {
    id, mission_timer, force_update, owner, activity_type, automate_type, units, mission_queue,
    last_plot_visible, last_plot_revealed, ai_mission_ai_x, ai_mission_ai_y, ai_force_separate,
    ai_mission_ai_type, ai_mission_ai_unit, ai_group_attack, ai_group_attack_x, ai_group_attack_y,
});

persist_struct!(Deal { id, initial_game_turn, first_player, second_player, first_trades, second_trades });

persist_struct!(Map {
    grid_width, grid_height, land_plots, owned_plots, top_latitude, bottom_latitude, next_river_id,
    wrap_x, wrap_y, num_bonus, num_bonus_on_land, plots, areas, pirate_cove_types, seas,
});

persist_struct!(Sea { name, plots, closed_to });
use crate::seas::Sea;
