//! City guards (docs/SIEGES.md; the owner's decision, 2026-11-30): every city has a squad of
//! guards, real units of a type set by its wall building, that never leave it.

use crate::game::Game;
use crate::ids::*;

impl Game {
    /// Whether unit `u` is a city guard (its type's `city_guard` rank is above 0).
    pub fn unit_is_city_guard(&self, u: UnitId) -> bool {
        self.d.units[self.units[u].unit_type].city_guard > 0
    }

    /// City `c`'s living guards: its owner's guard units on its plot, in plot order.
    pub fn city_guard_units(&self, c: CityId) -> Vec<UnitId> {
        let owner = self.cities[c].owner;
        self.map.plots[self.city_plot(c)]
            .units
            .iter()
            .copied()
            .filter(|&u| self.units.contains(u) && self.units[u].owner == owner && self.unit_is_city_guard(u) && !self.unit_is_dead(u))
            .collect()
    }

    /// The city guard `u` stands for: the city on its plot, when it is its owner's.
    pub fn unit_guard_city(&self, u: UnitId) -> Option<CityId> {
        if !self.unit_is_city_guard(u) {
            return None;
        }
        let plot = self.unit_plot_opt(u)?;
        self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == self.units[u].owner)
    }

    /// The percent city `c`'s defence grows its guards' max HP, defence and magic defence by:
    /// its total defence (buildings, culture, the player's modifier, range defence), never
    /// below 0.
    pub fn city_guard_defense(&self, c: CityId) -> i32 {
        self.city_total_defense(c, false).max(0)
    }
}
