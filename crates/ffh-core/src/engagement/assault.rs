//! Assaults (the owner's decision, 2026-11-29; docs/ENGAGEMENTS.md): a battle is one round, and
//! one battle never takes a defended city, so the attacker may press on at a city.
//!
//! **The rule.** A unit that fought as an attacker in a battle against a plot with a city, and
//! lives, may attack that city again in the same turn, at no movement cost and whatever movement
//! it has left, up to `ENGAGEMENT_ASSAULT_BATTLES` battles against that city a turn (the first one
//! counted; [`Game::engage_assault_battles`]). Each later battle is an ordinary engagement through
//! the ordinary entry, except that:
//! - only the first battle of a unit's assault costs its attack (`attacks_made`, `made_attack`)
//!   and its attack's movement (`apply.rs`, step 8); a later one costs neither and needs no
//!   movement left ([`Game::unit_assault_left`], read by `unit_can_engage` and
//!   `unit_can_move_into`'s attack gate). Its attack is spent for every other plot (Blitz aside);
//!   a unit that fought the most battles against a city this turn attacks it no more that turn,
//!   Blitz or not ([`Game::unit_assault_spent`]);
//! - the city's buildings strike the attackers before the assault's first battle only: a squad
//!   with a unit in a later battle of its assault there is not struck
//!   (`Game::engage_arms_opening`).
//!
//! The assault ends when the city falls to the attack, when the unit has fought its battles, when
//! it dies, or with the turn (`Unit::assault` is reset with `attacks_made`). A sally's guard, a
//! battle in the fields, a forced attack (`unit_attack`: Taunt, events) and a battle on a plot
//! without a city neither start nor continue one.
//!
//! State: `Unit::assault`, the city's plot and the battles fought there this turn.

use crate::game::Game;
use crate::ids::*;

use super::pick::WarTest;

impl Game {
    /// The most battles an assault fights against one city a turn (`ENGAGEMENT_ASSAULT_BATTLES`,
    /// at least 1).
    pub fn engage_assault_battles(&self) -> i32 {
        self.d.defines.engagement_assault_battles.max(1)
    }

    /// The battles unit `u` has fought against the city on `to` this turn in its assault (0: none).
    pub fn unit_assault_count(&self, u: UnitId, to: PlotIdx) -> i32 {
        match self.units[u].assault {
            Some((at, n)) if at == to => n,
            _ => 0,
        }
    }

    /// Whether unit `u` has a later battle of its assault left against the city on `to`: it fought
    /// one there this turn, fewer than [`Game::engage_assault_battles`], and the plot still holds a
    /// city. Such a battle costs no attack and no movement, and needs no movement left.
    pub fn unit_assault_left(&self, u: UnitId, to: PlotIdx) -> bool {
        let n = self.unit_assault_count(u, to);
        n >= 1 && n < self.engage_assault_battles() && self.map.plots[to].plot_city.is_some_and(|c| self.cities.contains(c))
    }

    /// Whether unit `u` has fought all the battles an assault allows against the city on `to` this
    /// turn: it attacks it no more this turn (Blitz or not).
    pub fn unit_assault_spent(&self, u: UnitId, to: PlotIdx) -> bool {
        self.unit_assault_count(u, to) >= self.engage_assault_battles()
    }

    /// Which battle of its assault an attack on `to` by `units` would be (1 for a first attack;
    /// 1 + the most battles any of them has fought there this turn), `None` when `to` holds no
    /// city.
    pub fn engage_assault_battle(&self, units: &[UnitId], to: PlotIdx) -> Option<i32> {
        self.map.plots[to].plot_city.filter(|&c| self.cities.contains(c))?;
        Some(1 + units.iter().filter(|&&u| self.units.contains(u)).map(|&u| self.unit_assault_count(u, to)).max().unwrap_or(0))
    }

    /// Whether some of `units` (an attacking squad after its battle) may attack the city on `to`
    /// again this turn in their assault: alive, a battle of it left, able to attack it, and the
    /// city still held by an enemy and defended (a defender to meet or its standing Sentinels).
    pub fn engage_press_on(&self, p: PlayerId, units: &[UnitId], to: PlotIdx) -> bool {
        let live: Vec<UnitId> = units.iter().copied().filter(|&u| self.units.contains(u) && !self.unit_is_dead(u) && self.unit_assault_left(u, to)).collect();
        let able: Vec<UnitId> = live.into_iter().filter(|&u| self.unit_can_engage(u, to, WarTest::AtWar)).collect();
        if able.is_empty() {
            return false;
        }
        !self.engage_defenders(to, p, &able, WarTest::AtWar).is_empty() || self.plot_has_enemy_sentinels(to, self.players[p].team)
    }
}

#[cfg(test)]
#[path = "assault_tests.rs"]
mod tests;
