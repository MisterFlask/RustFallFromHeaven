//! The prizes and economies of the three Armageddon civilizations. Birth and the
//! original Pyre rules live in new_civs_2. All ongoing bonuses derive from buildings,
//! trade routes or units in play, including after loading a game.
use std::collections::BTreeSet;

use super::new_civs_2::is_scorched_host;
use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

pub const PYRAMIDS: [&str; 3] = ["BUILDING_PYRAMID_DAWN", "BUILDING_PYRAMID_ZENITH", "BUILDING_PYRAMID_DUSK"];
pub const SILK_GROWTH: i32 = 20;
pub const SILK_PAY: i32 = 100;

/// A temporary pattern belongs to the Court's live trade network. It is never
/// inherited by an upgrade, a change of owner or a returning hero.
pub(crate) fn pattern_bonus(d: &GameData, promotion: PromotionType) -> bool {
    matches!(d.promotions[promotion].base.type_.as_str(), "PROMOTION_SILK_ROADS" | "PROMOTION_COURT_FINERY")
}

/// Extra knowledge at birth, shared with the civilization pages. Maps the
/// Rangers to the same technology as their unit definition.
pub fn starting_techs(d: &GameData, civ: CivilizationType) -> Vec<TechType> {
    match d.civilizations[civ].base.type_.as_str() {
        "CIVILIZATION_SCALED_KINGDOM" => {
            let mut techs = vec![d.t("TECH_BRONZE_WORKING"), d.t("TECH_PRIESTHOOD")];
            techs.extend(d.units[d.t::<UnitType>("UNIT_LIZARDMAN_RANGER")].prereq_and_tech);
            techs
        }
        "CIVILIZATION_BROOD" => vec![d.t("TECH_CARTOGRAPHY"), d.t("TECH_CALENDAR"), d.t("TECH_HUNTING"), d.t("TECH_POISONS")],
        "CIVILIZATION_SCORCHED_HOST" => vec![d.t("TECH_BLASTING_POWDER")],
        _ => Vec::new(),
    }
}

impl Game {
    pub fn holds_pyramid(&self, p: PlayerId, pyramid: &str) -> bool {
        self.d
            .ty::<BuildingType>(pyramid)
            .and_then(|b| self.d.buildings[b].building_class_type)
            .is_some_and(|bc| self.players[p].building_class_count.get(bc).is_some_and(|&n| n > 0))
    }

    pub fn second_sun(&self, p: PlayerId) -> bool {
        self.player_get_civilization_type(p)
            .is_some_and(|c| self.d.civilizations[c].base.type_ == "CIVILIZATION_SCALED_KINGDOM")
            && !self.player_is_host_slot(p)
            && PYRAMIDS.iter().all(|b| self.holds_pyramid(p, b))
    }

    /// The Long Night caches tile yields, including those outside the cities' radii.
    pub(crate) fn pyramid_changed(&mut self, p: PlayerId) {
        if self.doom_night_strikes(None) {
            for q in self.map.plot_ids() {
                if self.map.plots[q].owner == Some(p) {
                    self.plot_update_yield(q);
                }
            }
        }
    }

    pub(crate) fn entomb_slitherking(&mut self, u: UnitId) {
        if self.d.units[self.units[u].unit_type].base.type_ != "UNIT_SLITHERKING" || self.units[u].duration > 0 {
            return;
        }
        let p = self.units[u].lent.as_ref().map_or(self.units[u].owner, |l| l.lender);
        if let Some(c) = self.player_get_capital_city(p) {
            self.city_set_num_real_building(c, self.d.t("BUILDING_TOMB_LIVING_KING"), 1);
        }
    }

    pub fn is_silk_court(&self, p: PlayerId) -> bool {
        self.player_get_civilization_type(p)
            .is_some_and(|c| self.d.civilizations[c].base.type_ == "CIVILIZATION_BROOD")
            && !self.player_is_host_slot(p)
    }

    /// The Court pays only on international routes. Both directions qualify.
    pub fn silk_trade_bonus(&self, owner: PlayerId, dest: CityId) -> i32 {
        let other = self.cities[dest].owner;
        if owner != other && (self.is_silk_court(owner) || self.is_silk_court(other)) {
            SILK_PAY
        } else {
            0
        }
    }

    /// Foreign endpoint, whichever side established the route. City transfers keep
    /// inbound routes, so read both current owners. A city in transit may be absent.
    pub fn silk_partner(&self, origin: CityId, destination: CityId) -> Option<CityId> {
        let from = self.cities.get(origin)?.owner;
        let to = self.cities.get(destination)?.owner;
        match (self.is_silk_court(from), self.is_silk_court(to)) {
            (true, false) => Some(destination),
            (false, true) => Some(origin),
            _ => None,
        }
    }

    /// A trading partner gets its House of Silk while at least one route qualifies.
    pub fn silk_customer_city(&self, r: RouteId) -> Option<CityId> {
        let route = &self.routes[r];
        if !route.arrived || !route.is_open() || route.growth < SILK_GROWTH || route.slots.iter().all(|s| s.unit.is_none()) {
            return None;
        }
        self.silk_partner(route.origin, route.destination)
    }

    pub fn silk_customers(&self, p: PlayerId) -> usize {
        if !self.is_silk_court(p) {
            return 0;
        }
        self.routes
            .iter()
            .filter_map(|(r, route)| {
                let city = self.silk_customer_city(r)?;
                (route.owner == p || self.cities[route.destination].owner == p).then_some(self.cities[city].owner)
            })
            .collect::<BTreeSet<_>>()
            .len()
    }

    /// Called at the same boundaries as cargo and pay (including raids, wars and
    /// dissolution). A free building handles happiness, commerce and training. The
    /// underlying trade route is the only source of entitlement.
    pub(crate) fn refresh_silk_houses(&mut self) {
        let Some(house) = self.d.ty::<BuildingType>("BUILDING_HOUSE_OF_SILK") else {
            return;
        };
        let class = self.d.buildings[house].building_class_type.unwrap();
        let courts: Vec<_> = self.civ_player_ids().filter(|&p| self.is_silk_court(p)).collect();
        if courts.is_empty() {
            return;
        }
        let customers: BTreeSet<_> = self.routes.iter().filter_map(|(r, _)| self.silk_customer_city(r)).collect();
        for p in self.civ_player_ids() {
            if self.players[p].cities.is_empty() {
                continue;
            }
            if self.players[p].building_class_count[class] == 0 && !customers.iter().any(|&c| self.cities[c].owner == p) {
                continue;
            }
            for c in self.players[p].cities.clone() {
                if !self.cities.contains(c) {
                    continue;
                }
                let want = i32::from(customers.contains(&c));
                if self.cities[c].num_free_building[house] != want {
                    self.city_set_num_free_building(c, house, want);
                    let name = self.d.text.name(&self.cities[c].name);
                    let turn = self.game_turn();
                    let at = self.map.xy(self.city_plot(c));
                    self.log.msg_at(turn, Some(p), at, || {
                        format!("{} in {name}.", if want == 1 { "House of Silk opens" } else { "House of Silk closes" })
                    });
                }
            }
        }
        // A city may disappear with its House already removed. The route list
        // is authoritative even when no surviving city's buildings changed.
        for p in courts {
            self.refresh_pattern_book(p);
        }
    }

    fn dress_court_unit(&mut self, u: UnitId, customers: usize) {
        if self.unit_get_domain_type(u) != DomainType::DOMAIN_LAND || self.d.units[self.units[u].unit_type].attack_rating() <= 0 {
            return;
        }
        if matches!(
            self.d.units[self.units[u].unit_type].base.type_.as_str(),
            "UNIT_BROOD_SPIDER" | "UNIT_SPIDER_QUEEN" | "UNIT_SEAMSTRESS" | "UNIT_BLACK_WIDOW" | "UNIT_GIANT_SPIDER" | "UNIT_BABY_SPIDER"
        ) {
            self.unit_set_has_promotion(u, self.d.t("PROMOTION_SILK_ROADS"), customers >= 3);
        }
        // The Court's temporary clothing must never remove a permanent foreign mantle.
        let permanent = self.units[u].has_promotion[self.d.t::<PromotionType>("PROMOTION_SILK_MANTLE")];
        self.unit_set_has_promotion(u, self.d.t("PROMOTION_COURT_FINERY"), customers >= 5 && !permanent);
    }

    pub(crate) fn court_recruit(&mut self, u: UnitId) {
        let p = self.units[u].owner;
        if self.is_silk_court(p) {
            self.dress_court_unit(u, self.silk_customers(p));
        }
    }

    fn refresh_pattern_book(&mut self, p: PlayerId) {
        let count = self.silk_customers(p);
        if count > 0 {
            if let Some(c) = self.player_get_capital_city(p) {
                let atelier = self.d.t("BUILDING_SILK_ATELIER");
                if self.city_num_building(c, atelier) == 0 {
                    self.city_set_num_real_building(c, atelier, 1);
                }
            }
        }
        for u in self.players[p].units.clone() {
            if self.units.contains(u) {
                self.dress_court_unit(u, count);
            }
        }
    }

    pub(crate) fn court_turn(&mut self, p: PlayerId) {
        if !self.is_silk_court(p) {
            return;
        }
        let Some(c) = self.player_get_capital_city(p) else { return };
        let age = self.game_turn() - self.cities[c].game_turn_founded;
        if age > 0 && age % crate::crusade::speed_turns(self, 10) == 0 && self.silk_customers(p) >= 4 {
            let (x, y) = self.map.xy(self.city_plot(c));
            self.player_init_unit(p, self.d.t("UNIT_BLACK_WIDOW"), x, y, None, None);
        }
    }

    pub fn ash_ordnance(&self, t: UnitType) -> bool {
        matches!(
            self.d.units[t].base.type_.as_str(),
            "UNIT_NATIONAL_GUARD" | "UNIT_FUSILIER" | "UNIT_GRENADIER" | "UNIT_VOLTIGEUR" | "UNIT_OLD_GUARD" | "UNIT_PEOPLES_CANNON"
        )
    }

    pub fn armory_trains(&self, c: CityId, t: UnitType) -> bool {
        self.ash_ordnance(t) && self.city_num_active_building(c, self.d.t("BUILDING_NATIONAL_ARMORY")) > 0
    }

    /// Heroes start in a squad of their own, which Auto leaves alone. Assign
    /// Sariel a file of infantry once, using ordinary companion orders. Large
    /// Sariel takes two places, so a three-place squad only has room for the Fusilier.
    pub(crate) fn sariel_escort(&mut self, hero: UnitId) {
        use crate::army::{SquadDest, SQUAD_LANES};
        let p = self.units[hero].owner;
        self.player_squad_sync(p);
        let Some(s) = self.units[hero].squad else { return };
        for (row, name) in [(1, "UNIT_FUSILIER"), (2, "UNIT_NATIONAL_GUARD")] {
            let ty = self.d.t::<UnitType>(name);
            let Some(u) = self.players[p].units.iter().copied().find(|&u| self.units[u].unit_type == ty) else { continue };
            let cell = row * SQUAD_LANES + SQUAD_LANES / 2;
            if self.squad_move(p, u, SquadDest::Squad(s), Some(cell)).is_err() {
                break;
            }
        }
    }

    /// Each kill helps an enemy study the gun. Never complete the tech, sidestep
    /// prerequisites, or take away research already above the cap.
    pub(crate) fn study_captured_guns(&mut self, killer: UnitId, victim: UnitId) {
        let p = self.units[killer].owner;
        let v = &self.units[victim];
        if !self.ash_ordnance(v.unit_type)
            || !is_scorched_host(self, v.owner)
            || self.player_is_barbarian(p)
            || self.player_is_crusade_host(p)
            || v.duration > 0
            || v.summoner.is_some()
            || self.unit_is_immortal(victim)
        {
            return;
        }
        let team = self.players[p].team;
        let tech = self.d.t("TECH_BLASTING_POWDER");
        if team == self.players[v.owner].team || self.teams[team].has_tech[tech] {
            return;
        }
        let cost = self.team_get_research_cost(team, tech);
        let gain = ((cost + 19) / 20).min(cost * 3 / 4 - self.team_get_research_progress(team, Some(tech)));
        if gain > 0 {
            self.team_change_research_progress(team, tech, gain, p);
            let turn = self.game_turn();
            self.log.msg(turn, Some(p), || {
                format!("Captured Republican firearms give {gain} research toward Blasting Powder.")
            });
        }
    }

    /// Only a first occupation the Republic actually keeps. The caller snapshots
    /// religion before the purge and reads population after conquest losses.
    pub(crate) fn ash_levy(&mut self, p: PlayerId, c: CityId, religions: usize, holy: bool) {
        if !self.cities.contains(c) || self.cities[c].owner != p || !is_scorched_host(self, p) {
            return;
        }
        let (x, y) = self.map.xy(self.city_plot(c));
        let infantry = ((self.cities[c].population + 1) / 2).min(5) as usize;
        for (name, n) in [
            ("UNIT_NATIONAL_GUARD", infantry),
            ("UNIT_VOLTIGEUR", religions.min(3)),
            ("UNIT_PEOPLES_CANNON", usize::from(holy)),
        ] {
            for _ in 0..n {
                let u = self.player_init_unit(p, self.d.t(name), x, y, None, None);
                self.unit_finish_moves(u);
            }
        }
        let city = self.d.text.name(&self.cities[c].name);
        let turn = self.game_turn();
        self.log.msg_at(turn, Some(p), (x, y), || {
            let count = infantry + religions.min(3) + usize::from(holy);
            let noun = if count == 1 { "soldier" } else { "soldiers" };
            format!("Levée en masse in {city} recruits {count} {noun}.")
        });
    }
}
