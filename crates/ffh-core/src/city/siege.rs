//! Investment and garrison hunger (docs/SIEGES.md; the owner's siege design).
//!
//! An invested city (no open harbour) counts `City::siege_turns` at its owner's turn start:
//! from 1 to `SIEGE_HUNGER_TURNS` every unit in it is hungry (no healing); above, it starves:
//! each unit loses `STARVATION_DAMAGE_PERCENT` of its full HP a turn, never below
//! `STARVATION_FLOOR_PERCENT`, and deals `STARVATION_DAMAGE_DEALT_PERCENT` damage in battles
//! (the engagement's pre-battle hook).
use ffh_data::*;
use crate::{game::Game, ids::*};

/// An invested city's hunger state ([`Game::city_siege_state`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiegeState {
    /// Its counter is 0.
    Fed,
    /// Turn `turn` of the `of` (`SIEGE_HUNGER_TURNS`) turns of Hunger: no healing.
    Hunger { turn: i32, of: i32 },
    /// Counted for more turns than Hunger lasts.
    Starvation,
}

impl Game {
    fn unit_investment_soldier(&self, u: UnitId) -> bool {
        self.units.contains(u) && !self.unit_is_dead(u)
            && self.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
            && self.unit_can_fight(u) && !self.d.units[self.units[u].unit_type].animal
    }

    /// Soldiers physically defending the city, including visiting armies of its team.
    pub fn city_investment_garrison(&self, c: CityId) -> Vec<UnitId> {
        let team = self.city_team(c);
        self.map.plots[self.city_plot(c)].units.iter().copied()
            .filter(|&u| self.unit_investment_soldier(u) && !self.unit_is_cargo(u) && self.unit_get_team(u) == team).collect()
    }

    /// Visible land soldiers at war on adjacent land. Animals and bombard-only sieges do not invest.
    pub fn city_investment_besiegers(&self, c: CityId) -> Vec<UnitId> {
        let team = self.city_team(c);
        self.city_besiegers(c).into_iter().filter(|&u| self.unit_investment_soldier(u) && !self.unit_is_cargo(u)
            && self.teams[team].at_war[self.unit_get_team(u)]
            && self.plot_is_visible(self.unit_plot(u), team)).collect()
    }

    pub fn city_investment_required(&self, c: CityId) -> usize {
        self.city_investment_garrison(c).len().div_ceil(2).max(3)
    }

    pub fn city_is_invested(&self, c: CityId) -> bool {
        self.city_investment_besiegers(c).len() >= self.city_investment_required(c)
    }

    /// Whether the investment counts a turn of Hunger: invested, and the harbour not open.
    pub fn city_siege_counts(&self, c: CityId) -> bool {
        self.city_is_invested(c) && self.city_harbour(c) != crate::seas::Harbour::Open
    }

    pub fn city_siege_state(&self, c: CityId) -> SiegeState {
        self.siege_state(self.cities[c].siege_turns)
    }

    /// The Hunger/Starvation thresholds for a siege counter of `n`.
    pub fn siege_state(&self, n: i32) -> SiegeState {
        let of = self.d.defines.siege_hunger_turns;
        if n <= 0 {
            SiegeState::Fed
        } else if n <= of {
            SiegeState::Hunger { turn: n, of }
        } else {
            SiegeState::Starvation
        }
    }

    /// Whether unit `u` stands in a city whose siege counter runs (hungry or starving): it does
    /// not heal. Never a city guard (docs/SIEGES.md: its healing follows the siege test,
    /// `unit_heal_rate`).
    pub fn unit_is_siege_hungry(&self, u: UnitId) -> bool {
        self.units.contains(u) && !self.unit_is_city_guard(u) && self.unit_plot_opt(u).is_some_and(|p| self.plot_siege_turns(p) > 0)
    }

    /// Whether unit `u` is starving in an invested city: it deals `STARVATION_DAMAGE_DEALT_PERCENT`
    /// damage in battles and loses HP at its owner's turn. Never a city guard (docs/SIEGES.md).
    pub fn unit_is_starving(&self, u: UnitId) -> bool {
        self.units.contains(u) && !self.unit_is_city_guard(u) && self.unit_plot_opt(u).is_some_and(|p| self.siege_state(self.plot_siege_turns(p)) == SiegeState::Starvation)
    }

    /// The invested city holding unit `u` (docs/SIEGES.md, "Armies held in an invested city"): a land unit of a land army,
    /// not cargo, standing in an invested city of its team. Until the investment ends it moves
    /// out of the city only to attack (a sally); rules effects (routs, bumps, spells) still
    /// move it.
    pub fn unit_siege_hold(&self, u: UnitId) -> Option<CityId> {
        if !self.units.contains(u) || !self.unit_siege_holdable(u) {
            return None;
        }
        let plot = self.unit_plot_opt(u)?;
        let c = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c))?;
        (self.city_team(c) == self.unit_get_team(u) && self.city_is_invested(c)).then_some(c)
    }

    /// Whether unit `u` is one a siege can hold: a land unit of a land army, not cargo.
    fn unit_siege_holdable(&self, u: UnitId) -> bool {
        self.units[u].army.is_some_and(|a| self.armies.contains(a) && self.armies[a].domain == crate::army::ArmyDomain::Land)
            && self.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
            && !self.unit_is_cargo(u)
    }

    /// The invested city holding a unit of group `g` ([`Game::unit_siege_hold`]). The city and
    /// its investment are tested once, only for a group in a city of its team with such a unit.
    pub fn group_siege_hold(&self, g: GroupId) -> Option<CityId> {
        let group = self.groups.get(g)?;
        let plot = self.group_plot(g)?;
        let c = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c))?;
        let team = self.city_team(c);
        let held = group.units.iter().any(|&u| self.units.contains(u) && self.unit_get_team(u) == team && self.unit_siege_holdable(u));
        (held && self.city_is_invested(c)).then_some(c)
    }

    /// Counter on a unit's city plot. Every unit there is affected; Sentinels are not units.
    pub fn plot_siege_turns(&self, plot: PlotIdx) -> i32 {
        self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c))
            .map_or(0, |c| self.cities[c].siege_turns)
    }

    /// The same investment test with a selection hypothetically standing at `to`. Pure.
    pub fn city_invested_after_move(&self, c: CityId, units: &[UnitId], to: PlotIdx) -> bool {
        let team = self.city_team(c);
        let city_plot = self.city_plot(c);
        let (cx, cy) = self.map.xy(city_plot);
        let (tx, ty) = self.map.xy(to);
        let adjacent = self.plot_distance(cx, cy, tx, ty) == 1 && !self.plot_is_water(to);
        let mut besiegers = self.city_investment_besiegers(c).into_iter().filter(|u| !units.contains(u)).count();
        let mut defenders = self.city_investment_garrison(c).into_iter().filter(|u| !units.contains(u)).count();
        for &u in units {
            if !self.unit_investment_soldier(u) { continue; }
            let ut = self.unit_get_team(u);
            if to == city_plot && ut == team { defenders += 1; }
            // (docs/RAIDS.md, section 13: no besieger in a raid war.)
            if adjacent && self.teams[team].at_war[ut] && !self.team_in_raid_war(team, ut) && !self.unit_is_invisible_in_plot(u, team, Some(to), false) {
                // The city sees its adjacent plots; a moving unit brings no hidden information.
                besiegers += 1;
            }
        }
        besiegers >= defenders.div_ceil(2).max(3)
    }

    /// The owner's turn starts: count investment, pause once when relieved, clear on the second.
    pub fn player_update_city_sieges(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            let before = self.cities[c].siege_turns;
            if self.city_siege_counts(c) {
                self.cities[c].siege_turns = before.saturating_add(1);
                self.cities[c].siege_relief_turns = 0;
            } else if before > 0 {
                self.cities[c].siege_relief_turns += 1;
                if self.cities[c].siege_relief_turns >= 2 {
                    self.cities[c].siege_turns = 0;
                    self.cities[c].siege_relief_turns = 0;
                }
            } else {
                self.cities[c].siege_relief_turns = 0;
            }
            let after = self.cities[c].siege_turns;
            let hunger = self.d.defines.siege_hunger_turns;
            let text = if before == 0 && after > 0 {
                Some(format!("Hunger: turn 1 of {hunger}. No healing."))
            } else if after == hunger + 1 && after > before {
                Some(format!("Starvation: -{}% HP a turn (to {}%), {:+}% damage dealt.", self.d.defines.starvation_damage_percent, self.d.defines.starvation_floor_percent, self.d.defines.starvation_damage_dealt_percent))
            } else if before > 0 && after == 0 {
                Some("Siege hunger cleared after two relieved turns.".into())
            } else { None };
            if let Some(text) = text {
                let name = self.d.text.name(&self.cities[c].name).to_owned();
                let at = self.map.xy(self.city_plot(c));
                self.log.msg_at(self.game_turn(), Some(p), at, || format!("{name}: {text}"));
            }
        }
    }

    /// Starvation's HP loss for `p`'s units in its starving cities: `STARVATION_DAMAGE_PERCENT`
    /// of full HP, never below `STARVATION_FLOOR_PERCENT` of it (a unit below loses nothing).
    /// Never kills.
    pub fn player_siege_starve_units(&mut self, p: PlayerId) {
        let d = &self.d.defines;
        let (loss_pct, floor_pct) = (d.starvation_damage_percent.max(0), d.starvation_floor_percent.clamp(1, 100));
        for u in self.players[p].units.clone() {
            if !self.unit_is_starving(u) { continue; }
            let max = self.unit_max_hit_points(u);
            let limit = max - (max * floor_pct + 99) / 100;
            let damage = self.units[u].damage;
            let loss = (max * loss_pct / 100).min(limit - damage);
            if loss > 0 {
                self.unit_change_damage(u, loss, None);
            }
        }
    }
}
