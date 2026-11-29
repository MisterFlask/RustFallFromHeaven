//! A captured city held for a vassal (docs/VASSALS.md, section 5; the owner's rule): a conqueror
//! either takes a captured city for itself, or holds it for a vassal of the old owner's
//! civilization, to which it passes when the war concludes. A held city keeps its population and
//! buildings, makes nothing while held, and passes at its holder's turn step
//! ([`Game::player_do_held_cities`]). A city may also be given at once to an existing vassal of
//! the old owner's civilization.
//!
//! Here: the question a conqueror is asked before the conquest's losses
//! ([`Game::player_conquered_city_question`]), the hold rule, the held state and its queries, the
//! hand-over and an intact city transfer ([`Game::city_pass_intact`]).

use std::collections::BTreeMap;

use crate::controller::{ConqueredCityQuestion, HoldOffer, HoldRefusal, KeepLosses};
use crate::ffh::cards::sundering;
use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// Why a held city does not produce, build, hurry or draft (docs/VASSALS.md, section 5.3).
pub const HELD_MAKES_NOTHING: &str = "A held city makes nothing.";
/// Why a held city has no governor (`player_check_city_governed`).
pub const HELD_NO_GOVERNOR: &str = "A held city has no governor.";
/// Why a held city is not traded, given or made a vassal of.
pub const HELD_CANNOT_BE_GIVEN: &str = "A held city cannot be given.";
/// Why a held city is not razed or disbanded.
pub const HELD_CANNOT_BE_RAZED: &str = "A held city cannot be razed.";

/// The names of `cities`, joined: `A`, `A and B`, `A, B and C`.
fn join_names(g: &Game, cities: &[CityId]) -> String {
    let names: Vec<String> = cities.iter().map(|&c| g.d.text.name(&g.cities[c].name).to_string()).collect();
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n => format!("{} and {}", names[..n - 1].join(", "), names[n - 1]),
    }
}

/// The short name of civilization `civ` (`Bannor`).
fn civ_short(d: &GameData, civ: CivilizationType) -> String {
    d.text.name(&d.civilizations[civ].short_description_key).to_string()
}

/// The adjective of civilization `civ` (`Bannor`).
fn civ_adjective(d: &GameData, civ: CivilizationType) -> String {
    d.text.name(&d.civilizations[civ].adjective_key).to_string()
}

impl Game {
    // ------------------------------------------------------------------ the question

    /// [`Self::city_is_auto_raze`] of city `c` once player `p` has conquered it: One City
    /// Challenge reads the conqueror, not the old owner.
    pub fn player_conquest_is_auto_raze(&self, p: PlayerId, c: CityId) -> bool {
        if !self.is_option(GameOptionType::GAMEOPTION_NO_CITY_RAZING) && (self.cities[c].highest_population == 1 || self.max_city_elimination() > 0) {
            return true;
        }
        self.is_option(GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE) && self.players[p].human
    }

    /// [`Self::player_can_raze`] of city `c` once player `p` has conquered it (the city keeps its
    /// culture through the conquest, so the culture test reads the same).
    pub fn player_could_raze_conquest(&self, p: PlayerId, c: CityId) -> bool {
        if self.player_conquest_is_auto_raze(p, c) {
            return true;
        }
        !self.is_option(GameOptionType::GAMEOPTION_NO_CITY_RAZING)
            && self.city_calculate_team_culture_percent(c, self.players[p].team) < self.d.defines.razing_cultural_percent_threshold
    }

    /// The player a conqueror `p` may return city `c` to (C++ `launchRazeCityPopup`'s gift
    /// button): its liberation player once `p` owns it, when that player is `p`'s teammate, has
    /// open borders with `p` or is `p`'s vassal.
    pub fn player_conquered_city_gift_to(&self, p: PlayerId, c: CityId) -> Option<PlayerId> {
        let team = self.players[p].team;
        self.city_liberation_player_as(c, p, true).filter(|&h| {
            let h_team = self.players[h].team;
            h != p && (team == h_team || self.team_is_open_borders(team, h_team) || self.teams[h_team].vassal[team])
        })
    }

    /// Why player `p`, conquering city `c` (still its old owner's), may not hold it for a vassal
    /// of the old owner's civilization: the first check that fails, in this order; `None` when
    /// Hold is offered. The first four hide the option ([`HoldRefusal::shown`]).
    pub fn player_hold_city_refusal(&self, p: PlayerId, c: CityId) -> Option<HoldRefusal> {
        let o = self.cities[c].owner;
        if self.is_option(GameOptionType::GAMEOPTION_NO_VASSAL_STATES) {
            return Some(HoldRefusal::Off);
        }
        let civ = self.player_get_civilization_type(o).filter(|_| !self.player_is_barbarian(o));
        let Some(civ) = civ else { return Some(HoldRefusal::NoCivilization) };
        if self.player_is_crusade_host(p) {
            return Some(HoldRefusal::CrusadeHost);
        }
        let team = self.players[p].team;
        if self.city_find_highest_culture(c).is_some_and(|h| self.players[h].team == team) {
            return Some(HoldRefusal::Recapture);
        }
        if self.team_is_a_vassal(team) {
            return Some(HoldRefusal::AVassal);
        }
        if sundering::faction_leader(self, civ, &[]).is_none() {
            return Some(HoldRefusal::NoLeader(civ));
        }
        None
    }

    /// Whether Hold is offered to `p` for city `c` ([`Self::player_hold_city_refusal`]).
    pub fn player_hold_city_offer(&self, p: PlayerId, c: CityId) -> HoldOffer {
        match self.player_hold_city_refusal(p, c) {
            None => HoldOffer::Offered,
            Some(r) if r.shown() => HoldOffer::Refused(r),
            Some(_) => HoldOffer::Hidden,
        }
    }

    /// The vassals `p` may give city `c` to at its conquest: each living vassal of `p`'s team of
    /// the old owner's civilization, in player order (none for a crusade Host, or when the old
    /// owner is the barbarians or has no civilization).
    pub fn player_hold_city_vassals(&self, p: PlayerId, c: CityId) -> Vec<PlayerId> {
        let o = self.cities[c].owner;
        if self.player_is_crusade_host(p) || self.player_is_barbarian(o) {
            return Vec::new();
        }
        let Some(civ) = self.player_get_civilization_type(o) else { return Vec::new() };
        let team = self.players[p].team;
        self.civ_player_ids()
            .filter(|&q| {
                let pl = &self.players[q];
                q != o && q != p && pl.alive && pl.team != team && self.teams[pl.team].vassal[team] && self.player_get_civilization_type(q) == Some(civ)
            })
            .collect()
    }

    /// What Keep (or Return) costs city `c` when `p` conquers it: a citizen (not below 1), each
    /// building with its chance to be kept, the buildings no capture keeps, the occupation turns.
    /// A recapture and the Hall of Judgment's holder lose nothing but the `never_capture` ones.
    pub fn player_conquest_keep_losses(&self, p: PlayerId, c: CityId) -> KeepLosses {
        let d = self.d;
        let team = self.players[p].team;
        let city = &self.cities[c];
        let recapture = self.city_find_highest_culture(c).is_some_and(|h| self.players[h].team == team);
        let intact = recapture || self.player_conquest_keeps_all(p);
        let population = if intact || city.population <= 1 { 0 } else { 1 };
        let mut out = KeepLosses { population, ..KeepLosses::default() };
        for b in d.buildings.keys() {
            if city.num_real_building[b] <= 0 {
                continue;
            }
            if d.buildings[b].never_capture {
                out.never_capture.push(b);
            } else if !intact && d.buildings[b].conquest_probability < 100 {
                out.at_risk.push((b, d.buildings[b].conquest_probability.max(0)));
            }
        }
        let percent = self.city_calculate_team_culture_percent(c, team);
        if percent < d.defines.occupation_culture_percent_threshold {
            let pop = city.population - population;
            out.occupation_turns = ((d.defines.base_occupation_turns + (pop * d.defines.occupation_turns_population_percent) / 100) * (100 - percent)) / 100;
        }
        out
    }

    /// The question player `p` is asked about city `c` it is conquering
    /// (`Controller::conquered_city_choice`), for the city as it stands (still its old owner's).
    pub fn player_conquered_city_question(&self, p: PlayerId, c: CityId) -> ConqueredCityQuestion {
        ConqueredCityQuestion {
            can_raze: self.player_could_raze_conquest(p, c),
            gift_to: self.player_conquered_city_gift_to(p, c),
            hold: self.player_hold_city_offer(p, c),
            give_to: self.player_hold_city_vassals(p, c),
            keep_losses: self.player_conquest_keep_losses(p, c),
        }
    }

    // ------------------------------------------------------------------ the held state

    /// Why held city `c` produces, builds, hurries and drafts nothing ([`HELD_MAKES_NOTHING`]);
    /// `None` when it is not held.
    pub fn city_held_refusal(&self, c: CityId) -> Option<&'static str> {
        self.city_is_held(c).then_some(HELD_MAKES_NOTHING)
    }

    /// Is city `c` held for a vassal?
    pub fn city_is_held(&self, c: CityId) -> bool {
        self.cities.get(c).is_some_and(|city| city.held)
    }

    /// The previous owner a held city `c` waits for and its civilization; `None` when `c` is not
    /// held.
    pub fn city_held_for(&self, c: CityId) -> Option<(PlayerId, Option<CivilizationType>)> {
        if !self.city_is_held(c) {
            return None;
        }
        let o = self.cities[c].previous_owner?;
        Some((o, self.player_get_civilization_type(o)))
    }

    /// Is the war that holds city `c` still on: its previous owner alive, at war with its holder's
    /// team, and not its holder's vassal? `false` when `c` is not held.
    pub fn city_held_war_on(&self, c: CityId) -> bool {
        let Some((o, _)) = self.city_held_for(c) else { return false };
        let (team, o_team) = (self.city_team(c), self.players[o].team);
        self.players[o].alive && self.at_war(team, o_team) && !self.teams[o_team].vassal[team]
    }

    /// Sets city `c` held or not, with what the change of its disorder recomputes (as the
    /// occupation timer's setter does), its yields and its commerce.
    pub(crate) fn city_set_held(&mut self, c: CityId, held: bool) {
        if self.cities[c].held == held {
            return;
        }
        self.cities[c].held = held;
        self.city_update_corporation(c);
        self.city_update_maintenance(c);
        self.city_update_culture_level(c, true);
        self.cities[c].ai_assign_work_dirty = true;
        self.city_update_yield(c);
        self.city_update_commerces(c);
    }

    // ------------------------------------------------------------------ passing a city intact

    /// The plots of city `c`'s radius that no other city works: where a held city, which works
    /// none (it has no culture level), would work (docs/VASSALS.md, section 5.6).
    pub(crate) fn city_free_radius_plots(&self, c: CityId) -> Vec<PlotIdx> {
        (0..crate::defs::NUM_CITY_PLOTS)
            .filter_map(|i| self.city_index_plot(c, i))
            .filter(|&q| self.map.plots[q].working_city.is_none_or(|w| w == c || !self.cities.contains(w)))
            .collect()
    }

    /// City `c` of `holder` passes to `to` as a trade passes a city (no population lost, no
    /// building rolled). The culture of `culture_from` in it, on its plot and on the plots it
    /// works (`working_city`) or would work (its radius' plots no other city works) becomes `to`'s, and `culture_from`'s there becomes 0; `holder`'s own
    /// culture on those plots and on the 8 around it stays (a trade would clear it). Returns the
    /// new city.
    pub(crate) fn city_pass_intact(&mut self, holder: PlayerId, to: PlayerId, c: CityId, culture_from: PlayerId) -> Option<CityId> {
        let plot = self.city_plot(c);
        let (cx, cy) = self.map.xy(plot);
        let radius = self.city_free_radius_plots(c);
        let mut cultures: Vec<(PlotIdx, i32)> = Vec::new();
        let mut keep: Vec<(PlotIdx, i32)> = Vec::new();
        for q in self.map.plot_ids() {
            let transfer = q == plot || self.map.plots[q].working_city == Some(c) || radius.contains(&q);
            if transfer {
                cultures.push((q, self.map.plots[q].culture[culture_from]));
            }
            let (x, y) = self.map.xy(q);
            if transfer || self.plot_distance(cx, cy, x, y) <= 1 {
                keep.push((q, self.map.plots[q].culture[holder]));
            }
        }
        let city_culture = self.cities[c].culture[culture_from];
        self.player_acquire_city(to, c, false, true, false);
        let new_city = self.map.plots[plot].plot_city.filter(|&n| self.cities.contains(n) && self.cities[n].owner == to);
        if let Some(n) = new_city {
            self.city_set_culture_times100(n, to, city_culture, false, false);
            if culture_from != to {
                self.city_set_culture_times100(n, culture_from, 0, false, false);
            }
        }
        for &(q, culture) in &cultures {
            self.plot_set_culture(q, to, culture, true, false);
            if culture_from != to {
                self.plot_set_culture(q, culture_from, 0, true, false);
            }
        }
        if holder != culture_from && holder != to {
            for &(q, culture) in &keep {
                self.plot_set_culture(q, holder, culture, true, false);
            }
        }
        self.update_plot_groups();
        new_city
    }

    /// Conqueror `p` gives city `c`, just conquered intact, to its vassal `v` (of the old owner
    /// `old_owner`'s civilization): it passes at once ([`Self::city_pass_intact`]) with the old
    /// owner's culture.
    pub(crate) fn player_give_conquered_city(&mut self, p: PlayerId, v: PlayerId, c: CityId, old_owner: PlayerId) {
        if self.log.enabled {
            let turn = self.game_turn();
            let (name, leader, civ) = (join_names(self, &[c]), self.player_get_name(v), self.player_get_civilization_short_description(v));
            let at = (self.cities[c].x, self.cities[c].y);
            self.log.msg_marked(turn, Some(p), at, crate::log::LogMark::City, crate::log::LogTag::None, || format!("{name} passes to {leader} of the {civ}, your vassal."));
        }
        self.tel_held(p, "given", 1, 0);
        self.city_pass_intact(p, v, c, old_owner);
    }

    /// Conqueror `p` holds city `c`, just conquered intact, for a vassal of its previous owner's
    /// civilization.
    pub(crate) fn player_hold_conquered_city(&mut self, p: PlayerId, c: CityId) {
        self.city_set_held(c, true);
        self.tel_held(p, "held", 1, 0);
        if self.log.enabled {
            let turn = self.game_turn();
            let civ = self.cities[c].previous_owner.and_then(|o| self.player_get_civilization_type(o));
            let adjective = civ.map(|civ| civ_adjective(self.d, civ)).unwrap_or_default();
            let name = join_names(self, &[c]);
            let at = (self.cities[c].x, self.cities[c].y);
            let to = self.audience_where(|q| q == p || self.city_is_revealed(c, self.players[q].team, false));
            self.log.msg_to_at(turn, to, at, crate::log::LogMark::City, || format!("{name} is held for a {adjective} vassal."));
        }
    }

    // ------------------------------------------------------------------ the hand-over

    /// The hand-over of player `p`'s held cities, at its turn step (before its cities' turn;
    /// docs/VASSALS.md, section 5). Grouped by previous owner `o`, in player order:
    /// - `p`'s team is a vassal: every held city stops being held and stays `p`'s;
    /// - `o` is alive and its team is the vassal of `p`'s team: the cities pass back to `o`;
    /// - `o` is dead, or `p`'s team is not at war with `o`'s: the cities pass to one new vassal of
    ///   `o`'s civilization under a free leader of it (the Sundering's chooser); with none free
    ///   they stop being held and stay `p`'s;
    /// - else the war goes on and they wait.
    pub fn player_do_held_cities(&mut self, p: PlayerId) {
        let held: Vec<CityId> = self.players[p].cities.iter().copied().filter(|&c| self.cities[c].held).collect();
        if held.is_empty() {
            return;
        }
        let d = self.d;
        let turn = self.game_turn();
        let team = self.players[p].team;
        if self.team_is_a_vassal(team) {
            let names = join_names(self, &held);
            let verb = if held.len() == 1 { "stays" } else { "stay" };
            let at = (self.cities[held[0]].x, self.cities[held[0]].y);
            self.log.msg_marked(turn, Some(p), at, crate::log::LogMark::City, crate::log::LogTag::None, || format!("You are a vassal: {names} {verb} yours."));
            for &c in &held {
                self.player_release_held_city(p, c, "released_vassal");
            }
            return;
        }
        let mut by_owner: BTreeMap<PlayerId, Vec<CityId>> = BTreeMap::new();
        for &c in &held {
            match self.cities[c].previous_owner {
                Some(o) => by_owner.entry(o).or_default().push(c),
                // Not expected (a held city is a conquest, with its previous owner); released.
                None => self.player_release_held_city(p, c, "released_no_leader"),
            }
        }
        let mut taken: Vec<LeaderHeadType> = Vec::new();
        for (o, cities) in by_owner {
            let cities: Vec<CityId> = cities.into_iter().filter(|&c| self.cities.contains(c) && self.cities[c].owner == p && self.cities[c].held).collect();
            if cities.is_empty() {
                continue;
            }
            let o_team = self.players[o].team;
            let civ = self.player_get_civilization_type(o);
            let civ_name = civ.map(|civ| civ_short(d, civ)).unwrap_or_default();
            let names = join_names(self, &cities);
            let plural = cities.len() > 1;
            let at = (self.cities[cities[0]].x, self.cities[cities[0]].y);
            let (mark, tag) = (crate::log::LogMark::City, crate::log::LogTag::None);
            if self.players[o].alive && self.teams[o_team].vassal[team] {
                let verb = if plural { "pass" } else { "passes" };
                self.log.msg_marked(turn, Some(p), at, mark, tag, || format!("The {civ_name} are your vassal: {names} {verb} back to them."));
                for &c in &cities {
                    let turns = turn - self.cities[c].game_turn_acquired;
                    self.tel_held(p, "passed_back", 1, turns);
                    self.city_pass_intact(p, o, c, o);
                }
            } else if !self.players[o].alive || !self.at_war(team, o_team) {
                let leader = civ.and_then(|civ| sundering::choose_faction_leader(self, civ, &taken));
                let (Some(civ), Some(leader)) = (civ, leader) else {
                    let verb = if plural { "stay" } else { "stays" };
                    self.log.msg_marked(turn, Some(p), at, mark, tag, || format!("No leader of the {civ_name} is free: {names} {verb} yours."));
                    for &c in &cities {
                        self.player_release_held_city(p, c, "released_no_leader");
                    }
                    continue;
                };
                taken.push(leader);
                let verb = if plural { "pass" } else { "passes" };
                let leader_name = d.text.name(&d.leader_heads[leader].base.description).to_string();
                self.log.msg_marked(turn, Some(p), at, mark, tag, || format!("The war with the {civ_name} is over: {names} {verb} to {leader_name} of the {civ_name}, your vassal."));
                for &c in &cities {
                    let turns = turn - self.cities[c].game_turn_acquired;
                    self.tel_held(p, "passed_new", 1, turns);
                }
                self.tel_held(p, "vassals_formed", 1, 0);
                self.player_found_vassal(p, civ, leader, &cities, o_team, o, false, "formed_held");
            }
        }
    }

    /// Held city `c` of `p` stops being held and stays `p`'s, intact; `why` is the telemetry key.
    fn player_release_held_city(&mut self, p: PlayerId, c: CityId, why: &'static str) {
        let turns = self.game_turn() - self.cities[c].game_turn_acquired;
        self.tel_held(p, why, 1, turns);
        self.city_set_held(c, false);
        self.city_governance_acquired(c);
    }
}
