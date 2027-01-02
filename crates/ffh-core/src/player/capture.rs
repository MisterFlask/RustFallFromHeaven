//! A captured city and the Dominions of the old owner's civilization (docs/VASSALS.md, section 5;
//! the owner's rules of 2026-11-28): a conqueror keeps, razes or returns a city it takes, gives it
//! to a Dominion of its own of the old owner's civilization, or forms a new such Dominion of it at
//! once (a puppet state).
//!
//! Here: the question a conqueror is asked before the conquest's losses
//! ([`Game::player_conquered_city_question`]), the Form rule, the intact city transfer
//! ([`Game::city_pass_intact`]), and the gift and the form at a capture.

use crate::city::guards::OwnerChange;
use crate::controller::{CaptureVassalOffer, CaptureVassalRefusal, ConqueredCityQuestion, KeepLosses};
use crate::ffh::cards::sundering;
use crate::game::Game;
use crate::ids::*;
use crate::log::{LogMark, LogTag};
use crate::utils::is_world_wonder_class;
use ffh_data::*;

/// The short name of civilization `civ` (`Bannor`).
fn civ_short(d: &GameData, civ: CivilizationType) -> String {
    d.text.name(&d.civilizations[civ].short_description_key).to_string()
}

impl Game {
    // ------------------------------------------------------------------ the question

    /// [`Self::city_is_auto_raze`] of city `c` once player `p` has conquered it: One City
    /// Challenge reads the conqueror, not the old owner.
    pub fn player_conquest_is_auto_raze(&self, p: PlayerId, c: CityId) -> bool {
        // Carcosa can never be razed (docs/ARMAGEDDON_ENDING.md).
        if self.city_raze_protected(c) {
            return false;
        }
        if !self.is_option(GameOptionType::GAMEOPTION_NO_CITY_RAZING) && (self.cities[c].highest_population == 1 || self.max_city_elimination() > 0) {
            return true;
        }
        self.is_option(GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE) && self.players[p].human
    }

    /// [`Self::player_can_raze`] of city `c` once player `p` has conquered it (the city keeps its
    /// culture through the conquest, so the culture test reads the same).
    pub fn player_could_raze_conquest(&self, p: PlayerId, c: CityId) -> bool {
        if self.city_raze_protected(c) {
            return false;
        }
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

    /// The living Dominions of team `master` of civilization `civ`, in player order (`not`: a player
    /// left out, the old owner itself).
    pub fn team_dominions_of_civ(&self, master: TeamId, civ: CivilizationType, not: Option<PlayerId>) -> Vec<PlayerId> {
        self.civ_player_ids()
            .filter(|&q| {
                let pl = &self.players[q];
                Some(q) != not && pl.alive && pl.team != master && self.team_dominion_master(pl.team) == Some(master) && self.player_get_civilization_type(q) == Some(civ)
            })
            .collect()
    }

    /// Why player `p`, conquering city `c` (still its old owner's), may not form a new vassal of
    /// the old owner's civilization of it: the first check that fails, in this order; `None` when
    /// Form a Dominion is offered. The first four and `HasDominion` hide the option ([`CaptureVassalRefusal::shown`]).
    pub fn player_capture_vassal_refusal(&self, p: PlayerId, c: CityId) -> Option<CaptureVassalRefusal> {
        let o = self.cities[c].owner;
        if self.is_option(GameOptionType::GAMEOPTION_NO_VASSAL_STATES) {
            return Some(CaptureVassalRefusal::Off);
        }
        let civ = self.player_get_civilization_type(o).filter(|_| !self.player_is_barbarian(o));
        let Some(civ) = civ else { return Some(CaptureVassalRefusal::NoCivilization) };
        if self.player_is_crusade_host(p) {
            return Some(CaptureVassalRefusal::CrusadeHost);
        }
        let team = self.players[p].team;
        if self.city_find_highest_culture(c).is_some_and(|h| self.players[h].team == team) {
            return Some(CaptureVassalRefusal::Recapture);
        }
        // Neither formed nor given (`player_conquered_city_dominions`): docs/ARMAGEDDON_ENDING.md.
        if self.city_raze_protected(c) {
            return Some(CaptureVassalRefusal::Carcosa);
        }
        // (The new vassal would be given it: it conquered nothing.)
        if self.city_is_lifeboat_site(c) && self.civ_demonic_only(civ) {
            return Some(CaptureVassalRefusal::Lifeboat);
        }
        // (default: with a Dominion of that civilization, Give is the option: fewer, larger Dominions.)
        if !self.team_dominions_of_civ(team, civ, Some(o)).is_empty() {
            return Some(CaptureVassalRefusal::HasDominion);
        }
        if self.team_is_a_vassal(team) {
            return Some(CaptureVassalRefusal::AVassal);
        }
        if sundering::faction_leader(self, civ, &[]).is_none() {
            return Some(CaptureVassalRefusal::NoLeader(civ));
        }
        None
    }

    /// Whether Form a Dominion is offered to `p` for city `c` ([`Self::player_capture_vassal_refusal`]).
    pub fn player_capture_vassal_offer(&self, p: PlayerId, c: CityId) -> CaptureVassalOffer {
        match self.player_capture_vassal_refusal(p, c) {
            None => CaptureVassalOffer::Offered,
            Some(r) if r.shown() => CaptureVassalOffer::Refused(r),
            Some(_) => CaptureVassalOffer::Hidden,
        }
    }

    /// The Dominions `p` may give city `c` to at its conquest: each living Dominion of `p`'s team of
    /// the old owner's civilization, in player order (none for a crusade Host, for Carcosa, for a
    /// lifeboat and a vassal that wins only the demonic way, or when the old owner is the barbarians or has no civilization).
    pub fn player_conquered_city_dominions(&self, p: PlayerId, c: CityId) -> Vec<PlayerId> {
        let o = self.cities[c].owner;
        if self.player_is_crusade_host(p) || self.player_is_barbarian(o) || self.city_raze_protected(c) {
            return Vec::new();
        }
        let Some(civ) = self.player_get_civilization_type(o) else { return Vec::new() };
        self.team_dominions_of_civ(self.players[p].team, civ, Some(o)).into_iter().filter(|&q| q != p && !self.player_barred_from_lifeboat(q, c)).collect()
    }

    /// The building that `building` becomes in a city `p` acquires whose version of a class is
    /// `city_civ`'s ([`Self::city_civilization_type`]); `None` when there is none, and it is lost.
    /// Changed from FFH2 (docs/PORTING.md): the version the city could build (C++: always the
    /// owner's), else the owner's; a world wonder stays itself, and the palace is the owner's,
    /// which `player_find_new_capital` looks for.
    pub(crate) fn player_acquired_building_version(&self, p: PlayerId, city_civ: CivilizationType, building: BuildingType) -> Option<BuildingType> {
        let d = self.d;
        let class = d.buildings[building].building_class_type.expect("building without a building class");
        if is_world_wonder_class(d, class) {
            return Some(building);
        }
        let ours = self.player_get_civilization_type(p).and_then(|civ| d.civ_building(civ, class));
        if opt_from_i32(d.defines.capital_buildingclass) == Some(class) {
            return ours;
        }
        d.civ_building(city_civ, class).or(ours)
    }

    /// What Keep (or Return) costs city `c` when `p` conquers it: a citizen (not below 1), each
    /// building with its chance to be kept, the buildings no capture keeps, those `p`'s
    /// civilization has no version of ([`Self::player_acquired_building_version`]), the occupation
    /// turns. A recapture and the Hall of Judgment's holder lose nothing but the last two kinds. A
    /// stronghold's own Wonder building always survives (docs/CARDS.md), so it is never named.
    pub fn player_conquest_keep_losses(&self, p: PlayerId, c: CityId) -> KeepLosses {
        let d = self.d;
        let team = self.players[p].team;
        let city = &self.cities[c];
        let recapture = self.city_find_highest_culture(c).is_some_and(|h| self.players[h].team == team);
        let intact = recapture || self.player_conquest_keeps_all(p);
        let population = if intact || city.population <= 1 { 0 } else { 1 };
        let wonder = city.wonder.and_then(|w| crate::deck::wonder_building(d, w));
        let mut out = KeepLosses { population, ..KeepLosses::default() };
        // Whose versions the city has once it is `p`'s: `city_civilization_type`, with the founder
        // `player_acquire_city` gives it (`p`'s own civilization for a barbarian city).
        let founder = city.civ.filter(|&civ| opt_from_i32(d.defines.barbarian_civilization) != Some(civ) && self.players[p].assimilation);
        let city_civ = founder.or_else(|| self.player_get_civilization_type(p));
        for b in d.buildings.keys() {
            if city.num_real_building[b] <= 0 || wonder == Some(b) {
                continue;
            }
            if d.buildings[b].never_capture {
                out.never_capture.push(b);
            } else if city_civ.is_some_and(|civ| self.player_acquired_building_version(p, civ, b).is_none()) {
                out.no_version.push(b);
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
            form_vassal: self.player_capture_vassal_offer(p, c),
            give_to: self.player_conquered_city_dominions(p, c),
            keep_losses: self.player_conquest_keep_losses(p, c),
        }
    }

    // ------------------------------------------------------------------ passing a city intact

    /// The plots of city `c`'s radius that no other city works.
    pub(crate) fn city_free_radius_plots(&self, c: CityId) -> Vec<PlotIdx> {
        (0..crate::defs::NUM_CITY_PLOTS)
            .filter_map(|i| self.city_index_plot(c, i))
            .filter(|&q| self.map.plots[q].working_city.is_none_or(|w| w == c || !self.cities.contains(w)))
            .collect()
    }

    /// City `c` of `holder` passes to `to` as a trade passes a city (no population lost, no
    /// building rolled). The culture of `culture_from` in it, on its plot and on the plots of its
    /// radius it works or that no other city works becomes `to`'s, and `culture_from`'s there
    /// becomes 0; `holder`'s own culture on those plots and on the 8 around it stays (a trade
    /// would clear it). A hand-over (docs/SIEGES.md): its guard squad passes on as it stood.
    /// Returns the new city.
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
        self.player_acquire_city_as(to, c, false, true, false, OwnerChange::HandOver);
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

    // ------------------------------------------------------------------ at a capture

    /// Conqueror `p` gives city `c`, just conquered intact, to its Dominion `v` (of the old owner
    /// `old_owner`'s civilization): it passes at once ([`Self::city_pass_intact`]) with the old
    /// owner's culture and the conquest's weak guards (a hand-over, docs/SIEGES.md).
    pub(crate) fn player_give_conquered_city(&mut self, p: PlayerId, v: PlayerId, c: CityId, old_owner: PlayerId) {
        if self.log.enabled {
            let turn = self.game_turn();
            let (name, leader, civ) = (self.d.text.name(&self.cities[c].name).to_string(), self.player_get_name(v), self.player_get_civilization_short_description(v));
            let at = (self.cities[c].x, self.cities[c].y);
            self.log.msg_marked(turn, Some(p), at, LogMark::City, LogTag::None, || format!("{name} passes to {leader} of the {civ}, your Dominion."));
        }
        self.tel_vassal_count(p, "given", 1);
        self.city_pass_intact(p, v, c, old_owner);
    }

    /// Conqueror `p` forms a new vassal of the old owner `old_owner`'s civilization of city `c`,
    /// just conquered intact (docs/VASSALS.md, 5.2): [`Self::player_found_vassal`] under a leader
    /// by the Sundering's chooser, with `p`'s techs (a Dominion) and the old owner's culture;
    /// `p`'s units stay its own; the conquest's weak guards pass on (a hand-over,
    /// docs/SIEGES.md). The new player, or `None` when no leader is free any more (the city stays
    /// `p`'s).
    pub(crate) fn player_form_capture_vassal(&mut self, p: PlayerId, c: CityId, old_owner: PlayerId) -> Option<PlayerId> {
        let d = self.d;
        let civ = self.player_get_civilization_type(old_owner)?;
        let leader = sundering::choose_faction_leader(self, civ, &[])?;
        let name = d.text.name(&self.cities[c].name).to_string();
        let at = (self.cities[c].x, self.cities[c].y);
        let v = self.player_found_vassal(p, civ, leader, &[c], old_owner, false, "formed_capture");
        // The rule's own check (the harness's invariant; docs/VASSALS.md 5.8).
        assert!(
            self.teams[self.players[v].team].vassal[self.players[p].team] && self.player_get_civilization_type(v) == Some(civ),
            "a vassal formed at a capture is the conqueror's, of the old owner's civilization"
        );
        if self.log.enabled {
            let turn = self.game_turn();
            let (leader_name, civ_name) = (d.text.name(&d.leader_heads[leader].base.description).to_string(), civ_short(d, civ));
            self.log.msg_marked(turn, Some(p), at, LogMark::City, LogTag::None, || format!("{name} passes to {leader_name} of the {civ_name}, your new Dominion."));
        }
        Some(v)
    }
}
