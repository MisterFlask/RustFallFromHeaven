//! Paid city drafts. Revolts, liberations and barbarian defenders still use the best
//! trainable conscript without regard to population or the owner's draft allowance.

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

#[derive(Clone, Copy, Debug)]
pub struct DraftChoice {
    pub unit: UnitType,
    pub population: i32,
    pub minimum: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftRefusal {
    Disorder,
    AlreadyDrafted,
    Limit,
    Culture(i32),
    Outpost,
    NoUnit,
    Population(i32),
    InvalidUnit,
}

/// A city's offers, in automatic selection order. Unaffordable units remain visible.
pub struct Draft {
    pub limit: i32,
    pub specialty: bool,
    pub anger: i32,
    pub turns: i32,
    pub choices: Vec<DraftChoice>,
    population: i32,
    blocked: Option<DraftRefusal>,
}

impl Draft {
    pub fn select(&self, requested: Option<UnitType>) -> Result<DraftChoice, DraftRefusal> {
        if let Some(reason) = self.blocked {
            return Err(reason);
        }
        let mut minimum = None;
        for &choice in &self.choices {
            if requested.is_some_and(|unit| unit != choice.unit) {
                continue;
            }
            if self.population >= choice.minimum {
                return Ok(choice);
            }
            minimum = Some(choice.minimum.min(minimum.unwrap_or(i32::MAX)));
        }
        Err(match minimum {
            Some(n) => DraftRefusal::Population(n),
            None if self.choices.is_empty() => DraftRefusal::NoUnit,
            None => DraftRefusal::InvalidUnit,
        })
    }
}

impl Game {
    /// A Host borrows the target's civilization, never its powers. Assimilation changes
    /// the local unit list, not the owner's draft rules.
    pub fn player_has_bannor_draft(&self, p: PlayerId) -> bool {
        !self.player_is_host_slot(p) && self.player_get_civilization_type(p) == Some(self.d.t::<CivilizationType>("CIVILIZATION_BANNOR"))
    }

    pub fn player_crusade_draft(&self, p: PlayerId) -> bool {
        self.player_has_bannor_draft(p) && self.player_is_civic(p, self.d.t::<CivicType>("CIVIC_CRUSADE"))
    }

    /// Keep the saved civic allowance separate so old saves and mid-turn civic changes
    /// both work. Scale each allowance independently, with at least one innate draft.
    pub fn player_draft_limit(&self, p: PlayerId) -> i32 {
        let innate = if self.player_has_bannor_draft(p) {
            self.world_size_draft_limit(if self.player_crusade_draft(p) { 3 } else { 1 }).max(1)
        } else {
            0
        };
        self.players[p].max_conscript + innate
    }

    /// Per active timer interval. Crusade adds no intervals and leaves old anger to expire.
    pub fn player_draft_anger(&self, p: PlayerId) -> i32 {
        if self.player_has_bannor_draft(p) { 2 } else { self.d.defines.conscript_pop_anger }
    }

    /// The population a draft leaves in city `c` at the least; its perk's own draft may leave
    /// fewer than a civic's.
    fn draft_floor(&self, c: CityId) -> i32 {
        let p = self.cities[c].owner;
        let floor = if self.player_crusade_draft(p) { 2 } else if self.player_has_bannor_draft(p) { 3 } else { self.d.defines.conscript_min_city_population };
        if self.city_specialty_draft_ready(c) { floor.min(crate::city::specialties::PERK_DRAFT_FLOOR) } else { floor }
    }

    fn conscript_units(&self, c: CityId) -> impl Iterator<Item = UnitType> + '_ {
        let civ = self.city_civilization_type(c);
        self.d.unit_classes.keys().filter_map(move |class| self.d.civ_unit(civ, class))
            .filter(move |&u| self.d.units[u].conscription_value > 0 && self.city_can_train(c, u, false, false, false, false))
    }

    /// Highest conscription value, first class on ties.
    pub fn city_conscript_unit(&self, c: CityId) -> Option<UnitType> {
        self.conscript_units(c).min_by_key(|&u| -self.d.units[u].conscription_value)
    }

    fn draft_cost(&self, unit: UnitType) -> i32 {
        let per_cost = self.d.defines.conscript_population_per_cost;
        if per_cost == 0 { 0 } else { (self.d.units[unit].production_cost / per_cost).max(1) }
    }

    /// Price of the automatic paid draft, including the Bannor fallback. When no
    /// unit is affordable, quote the cheapest offer so the minimum is attainable.
    pub fn city_conscript_population(&self, c: CityId) -> i32 {
        let choices = self.draft_choices(c);
        choices.iter().find(|x| x.minimum <= self.cities[c].population)
            .or_else(|| choices.iter().min_by_key(|x| x.population))
            .map_or(0, |x| x.population)
    }

    pub fn city_conscript_min_city_population(&self, c: CityId) -> i32 {
        self.draft_floor(c) + self.city_conscript_population(c)
    }

    pub fn city_flat_conscript_anger_length(&self, _c: CityId) -> i32 {
        (self.d.defines.conscript_anger_divisor * self.d.game_speeds[self.game_speed_type()].hurry_conscript_anger_percent / 100).max(1)
    }

    fn draft_choices(&self, c: CityId) -> Vec<DraftChoice> {
        let p = self.cities[c].owner;
        let floor = self.draft_floor(c).max(1);
        let choice = |unit| {
            let population = self.draft_cost(unit);
            DraftChoice { unit, population, minimum: floor + population }
        };
        if !self.player_has_bannor_draft(p) {
            return self.city_conscript_unit(c).into_iter().map(choice).collect();
        }
        let mut choices: Vec<_> = self.conscript_units(c).map(choice).collect();
        choices.sort_by_key(|x| -self.d.units[x.unit].conscription_value);
        choices
    }

    pub fn city_draft(&self, c: CityId) -> Draft {
        let city = &self.cities[c];
        let p = city.owner;
        let limit = self.player_draft_limit(p);
        let specialty = self.city_specialty_draft_ready(c);
        let anger = if specialty || self.player_crusade_draft(p) { 0 } else { self.player_draft_anger(p) };
        let turns = if anger == 0 { 0 } else { self.city_flat_conscript_anger_length(c) };
        let blocked = if self.city_is_disorder(c) {
            Some(DraftRefusal::Disorder)
        } else if city.drafted {
            Some(DraftRefusal::AlreadyDrafted)
        } else if !specialty && self.players[p].conscript_count >= limit {
            Some(DraftRefusal::Limit)
        } else if city.outpost {
            Some(DraftRefusal::Outpost)
        } else {
            let culture = self.plot_calculate_team_culture_percent(self.city_plot(c), self.city_team(c));
            (culture < self.d.defines.conscript_min_culture_percent).then_some(DraftRefusal::Culture(culture))
        };
        let choices = if blocked.is_none() { self.draft_choices(c) } else { Vec::new() };
        Draft { limit, specialty, anger, turns, choices, population: city.population, blocked }
    }

    pub fn city_can_conscript(&self, c: CityId) -> bool {
        self.city_draft(c).select(None).is_ok()
    }

    pub fn city_init_conscripted_unit(&mut self, c: CityId) -> Option<UnitId> {
        let unit = self.city_conscript_unit(c)?;
        Some(self.spawn_conscript(c, unit))
    }

    fn spawn_conscript(&mut self, c: CityId, unit_type: UnitType) -> UnitId {
        let city = &self.cities[c];
        let unit = self.player_init_unit(city.owner, unit_type, city.x, city.y, None, None);
        self.city_add_production_experience(c, unit, true);
        self.units[unit].moves = 0;
        unit
    }

    pub fn city_conscript(&mut self, c: CityId) {
        self.city_draft_unit(c, None);
    }

    /// Validate before payment and spawn the exact unit priced, even if spending
    /// population changes what the city can train.
    pub fn city_draft_unit(&mut self, c: CityId, requested: Option<UnitType>) -> Option<UnitId> {
        let draft = self.city_draft(c);
        let choice = draft.select(requested).ok()?;
        self.city_change_population(c, -choice.population);
        self.city_change_conscript_anger_timer(c, draft.turns);
        self.cities[c].drafted = true;
        let owner = self.cities[c].owner;
        if draft.specialty {
            self.cities[c].specialty_draft_turn = self.game_turn();
        } else {
            self.players[owner].conscript_count += 1;
        }
        Some(self.spawn_conscript(c, choice.unit))
    }
}
