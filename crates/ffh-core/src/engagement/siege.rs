//! Sieges (docs/SIEGES.md; the owner's design, 2026-11-04) and the bombard on a city.
//!
//! **Siege.** A city is besieged while a plot next to it holds a land unit at war with its owner
//! that can fight and that its team sees ([`Game::city_is_besieged`]): a pure test of the map,
//! nothing saved. A besieged city's units get no heal from the city (`unit_heal_rate`); a port
//! whose harbour is open (docs/NAVAL.md, 4.5) gets `PORT_SIEGE_HEAL_PERCENT` of it.
//!
//! **Bombard** ([`Game::city_bombard_damage`]): a bombard hits every guard of the city (its rate,
//! less the walls' bombard defence and the city's `guard_ranged_resist`, in percent of its max HP;
//! it can kill a guard) and every land unit at war with the bomber on the city's plot (half the
//! rate, less its collateral protection, never below `SIEGE_BOMBARD_FLOOR_PERCENT` of its HP).
//! The city's guards are its guard units (`city/guards.rs`); in a battle they are ordinary
//! defenders, their HP, defence and magic defence grown by the city's defence (`stats.rs`).

use ffh_data::*;

use crate::game::Game;
use crate::ids::*;

impl Game {
    /// Card: the Free City Charter (docs/CARDS.md). The percent more defence city `c` gives the
    /// units fighting in it: the most any of its buildings gives (`defender_defense`).
    pub fn city_defender_defense(&self, c: CityId) -> i32 {
        static WITH: std::sync::OnceLock<Vec<BuildingType>> = std::sync::OnceLock::new();
        let d = self.d;
        let with = WITH.get_or_init(|| d.buildings.keys().filter(|&b| d.buildings[b].defender_defense != 0).collect());
        with.iter().filter(|&&b| self.city_num_building(c, b) > 0).map(|&b| d.buildings[b].defender_defense).max().unwrap_or(0)
    }

    /// The units besieging city `c` (module comment): on a plot next to it, on land, at war with
    /// its owner, able to fight, seen by its team. In plot order.
    pub fn city_besiegers(&self, c: CityId) -> Vec<UnitId> {
        let ct = self.city_team(c);
        let plot = self.city_plot(c);
        let (x, y) = self.map.xy(plot);
        let mut out = Vec::new();
        for i in 0..DirectionType::NUM {
            let Some(lp) = self.plot_direction(x, y, DirectionType::from_usize(i)) else { continue };
            if self.plot_is_water(lp) {
                continue;
            }
            for &u in &self.map.plots[lp].units {
                if self.unit_is_besieger(u, c, ct, lp) {
                    out.push(u);
                }
            }
        }
        out
    }

    /// (A unit of an army holding a Raid order on city `c` is dispersed: no besieger of it,
    /// docs/RAIDS.md, section 3. Nor is a unit whose owner is in a raid war with the city's:
    /// section 13.)
    fn unit_is_besieger(&self, u: UnitId, c: CityId, ct: TeamId, at: PlotIdx) -> bool {
        self.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
            && self.unit_raid_city(u) != Some(c)
            && !self.unit_is_dead(u)
            && self.unit_can_fight(u)
            && self.unit_is_enemy(u, Some(ct), Some(at))
            && !self.team_in_raid_war(self.players[self.units[u].owner].team, ct)
            && !self.unit_is_invisible(u, ct, false)
    }

    /// Whether city `c` is besieged (module comment), or a unit that besieges by bombard (the
    /// Siege Colossus card, docs/CARDS.md) bombarded it since its owner's last turn.
    pub fn city_is_besieged(&self, c: CityId) -> bool {
        if self.cities[c].besieged_by_bombard {
            return true;
        }
        let ct = self.city_team(c);
        let plot = self.city_plot(c);
        let (x, y) = self.map.xy(plot);
        (0..DirectionType::NUM).any(|i| {
            self.plot_direction(x, y, DirectionType::from_usize(i))
                .is_some_and(|lp| !self.plot_is_water(lp) && self.map.plots[lp].units.iter().any(|&u| self.unit_is_besieger(u, c, ct, lp)))
        })
    }

    /// The soldiers a bombard by `u` hits in city `c` (module comment): land units on the city's
    /// plot at war with it, in plot order.
    pub fn city_bombard_soldiers(&self, c: CityId, u: UnitId) -> Vec<UnitId> {
        let plot = self.city_plot(c);
        let team = self.unit_get_team(u);
        self.map.plots[plot]
            .units
            .iter()
            .copied()
            .filter(|&d| self.unit_get_domain_type(d) == DomainType::DOMAIN_LAND && !self.unit_is_dead(d) && self.unit_is_enemy(d, Some(team), Some(plot)))
            .collect()
    }

    /// The damage a soldier takes from a bombard of `pct` percent (module comment): half of it,
    /// less its collateral protection, never below the floor; `0` when it is at the floor.
    pub fn bombard_soldier_damage(&self, d: UnitId, pct: i32) -> i32 {
        let floor_damage = 100 - self.d.defines.siege_bombard_floor_percent.clamp(0, 100);
        let protection = self.units[d].collateral_damage_protection.clamp(0, 100);
        let dmg = pct / 2 * (100 - protection) / 100;
        let now = self.units[d].damage;
        (now + dmg).min(floor_damage.max(now)) - now
    }

    /// The damage percent a guard of city `c` takes from a bombard of `pct` percent (module
    /// comment): less the city's `guard_ranged_resist`.
    pub fn city_guard_bombard_pct(&self, c: CityId, pct: i32) -> i32 {
        pct.max(0) * (100 - self.city_guard_ranged_resist(c)) / 100
    }

    /// Whether a bombard on city `c` by `u` would hurt anything: a guard living, or a soldier
    /// above the floor.
    pub fn city_bombard_hurts(&self, c: CityId, u: UnitId) -> bool {
        !self.city_guard_units(c).is_empty() || self.city_bombard_soldiers(c, u).iter().any(|&d| self.bombard_soldier_damage(d, 100) > 0)
    }

    /// A bombard of `pct` percent on city `c` by `u` (module comment): every guard takes its share
    /// of its max HP (and may die: a death by the bomber's owner, with no capture and no XP), every
    /// soldier its share. Returns the guards hit and the soldiers hurt.
    pub fn city_bombard_damage(&mut self, c: CityId, u: UnitId, pct: i32) -> (i32, i32) {
        let owner = self.units[u].owner;
        let mut guards = 0;
        // Card: Arcane Fortress (docs/CARDS.md): the guards may resist bombards.
        let guard_pct = self.city_guard_bombard_pct(c, pct);
        for g in self.city_guard_units(c) {
            guards += 1;
            if guard_pct > 0 && self.units.contains(g) {
                self.unit_change_damage(g, guard_pct, Some(owner));
            }
        }
        let mut soldiers = 0;
        for d in self.city_bombard_soldiers(c, u) {
            let dmg = self.bombard_soldier_damage(d, pct.max(0));
            if dmg > 0 {
                self.unit_change_damage(d, dmg, Some(owner));
                soldiers += 1;
            }
        }
        (guards, soldiers)
    }
}

#[cfg(test)]
#[path = "siege_tests.rs"]
mod tests;
