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
}

impl Game {
    /// The maximum slots of a squad: `ENGAGEMENT_SQUAD_PLACES` a side.
    pub fn engage_squad_slots(&self) -> Slots {
        let n = self.d.defines.engagement_squad_places;
        let side = SideSlots { base: n, changes: Vec::new(), total: n, river_only: 0 };
        Slots { sides: [side.clone(), side] }
    }

    /// The slots of player `p`'s squad (both sides set to `p`'s squad size).
    pub fn engage_squad_slots_of(&self, p: crate::ids::PlayerId) -> Slots {
        let n = self.player_squad_places(p);
        let side = SideSlots { base: n, changes: Vec::new(), total: n, river_only: 0 };
        Slots { sides: [side.clone(), side] }
    }

    /// Each side's slots for an attacker `att` and optional defender `def` (each side takes its
    /// owner's squad size).
    pub fn engage_squad_slots_for(&self, att: crate::ids::PlayerId, def: Option<crate::ids::PlayerId>) -> Slots {
        let na = self.player_squad_places(att);
        let nd = def.map_or(self.d.defines.engagement_squad_places, |d| self.player_squad_places(d));
        Slots {
            sides: [
                SideSlots { base: na, changes: Vec::new(), total: na, river_only: 0 },
                SideSlots { base: nd, changes: Vec::new(), total: nd, river_only: 0 },
            ],
        }
    }

    /// Each side's slots for an attack on `ctx.to` (module comment): a squad's.
    pub fn engage_slots(&self, _ctx: &HitCtx) -> Slots {
        self.engage_squad_slots()
    }
}
