//! Engagement slots: how many places each side of an engagement commits.
//!
//! Every battle is one squad against one squad (docs/ENGAGEMENTS.md, "Squads"): each side has
//! `ENGAGEMENT_SQUAD_PLACES` (5) places on a grid of 3 rows by 3 lanes, whatever the ground (the
//! owner's decision, 2026-11-21: frontage is gone; the ground's own rules tell the grounds apart,
//! `formation::Ground`).
//!
//! [`Slots`] carries each side's count in the battle log's form ([`SideSlots`]).

use super::formation::Side;
use super::report::SideSlots;
use super::stats::HitCtx;
use crate::game::Game;

/// Each side's slots in an engagement (plan 5.1): `[attacker, defender]` with their reasons
/// (the battle log's [`SideSlots`]). The defender has no river slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slots {
    pub sides: [SideSlots; 2],
}

impl Slots {
    /// The attacker's ordinary slots (any unit fills them).
    #[inline]
    pub fn att(&self) -> i32 {
        self.sides[0].total
    }

    /// The attacker's river slots: only units that cross rivers freely (`bRiver`) fill them (Q9).
    #[inline]
    pub fn att_river(&self) -> i32 {
        self.sides[0].river_only
    }

    /// The defender's slots.
    #[inline]
    pub fn def(&self) -> i32 {
        self.sides[1].total
    }

    /// The most units side `side` commits: its ordinary and river slots.
    #[inline]
    pub fn max(&self, side: Side) -> i32 {
        let s = &self.sides[side.index()];
        s.total + s.river_only
    }

    /// The side's ordinary slots: at most this many of its units without `bRiver`.
    #[inline]
    pub fn ordinary(&self, side: Side) -> i32 {
        self.sides[side.index()].total
    }

    /// These slots with the defender's side holding `places`: the squad that defends decides it
    /// ([`Game::engage_def_slots`]).
    pub fn with_defender(mut self, places: i32) -> Slots {
        self.sides[Side::Defender.index()] = SideSlots { base: places, changes: Vec::new(), total: places, river_only: 0 };
        self
    }
}

impl Game {
    /// The maximum slots of a squad: `ENGAGEMENT_SQUAD_PLACES` a side.
    pub fn engage_squad_slots(&self) -> Slots {
        let n = self.d.defines.engagement_squad_places;
        let side = SideSlots { base: n, changes: Vec::new(), total: n, river_only: 0 };
        Slots { sides: [side.clone(), side] }
    }

    /// The slots of player `p`'s squad (both sides set to `p`'s squad size). An attack starts
    /// from the attacker's; the defender's side is set once its squad is known
    /// ([`Game::engage_def_slots`]).
    pub fn engage_squad_slots_of(&self, p: crate::ids::PlayerId) -> Slots {
        let n = self.player_squad_places(p);
        let side = SideSlots { base: n, changes: Vec::new(), total: n, river_only: 0 };
        Slots { sides: [side.clone(), side] }
    }

    /// `slots` with the defender's side set to the squad places of `owner`, the owner of the
    /// squad that defends. A tile can hold units of several players (allies, a friend's units in
    /// a city), each with its own squad size: the side is its squad's owner's, whoever the first
    /// unit there belongs to.
    pub fn engage_def_slots(&self, slots: &Slots, owner: crate::ids::PlayerId) -> Slots {
        slots.clone().with_defender(self.player_squad_places(owner))
    }

    /// Each side's slots for an attack on `ctx.to` (module comment): a squad's.
    pub fn engage_slots(&self, _ctx: &HitCtx) -> Slots {
        self.engage_squad_slots()
    }
}
