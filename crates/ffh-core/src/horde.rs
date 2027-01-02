//! The Horde: what the Clan of Embers' world spell For the Horde calls out (this game's own; the
//! owner's design, 2026-12-26; docs/CRUSADE.md, "The Horde"). FFH2's spell turned half the world's
//! barbarian orcs into the caster's units; this one gives the caster no unit at all.
//!
//! - **Squads.** A squad of the Clan's goblins and orcs gathers in each of the caster's cities that
//!   has another civilization's city on its landmass ([`Game::horde_can_muster`]): as many units as a
//!   barbarian band of the turn, `HORDE_SQUAD_MIN` to 5 ([`Game::horde_squad_size`]).
//! - **Targets.** Each squad draws a civilization of its own among those it can reach. The caster
//!   chooses none, commands none, and sees what the squads see ([`Game::unit_lender_team`]).
//! - **The host.** The squads belong to a player of their own, in a Host slot as a crusade's
//!   ([`crate::crusade::host`]): no diplomacy, techs, economy or score; at war only with the blocs its
//!   squads were sent against, with passage everywhere else, and at peace with the caster and the
//!   barbarians, whatever stands between those two.
//! - **Spoils.** A city a squad takes becomes a barbarian city at once.
//! - **The end.** A squad lasts `HORDE_TURNS` turns (scaled by the game speed) and disperses. One
//!   whose civilization is gone, or has joined the caster's bloc, draws another. With no squad left
//!   the host's slot is free again.
//! - **Blame.** Each civilization a squad is sent against remembers it of the caster (a memory that
//!   fades), and gets no casus belli.

use crate::crusade::speed_turns;
use crate::game::Game;
use crate::ids::*;
use crate::log::Audience;
use crate::utils::{is_national_unit_class, is_world_unit_class};
use ffh_data::*;

/// The turns a squad lasts at Normal speed.
pub const HORDE_TURNS: i32 = 30;
/// The smallest squad.
pub const HORDE_SQUAD_MIN: i32 = 3;

/// One squad of a horde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HordeSquad {
    pub units: Vec<UnitId>,
    /// The civilization it was sent against.
    pub target: PlayerId,
    /// The last turn it fights.
    pub end_turn: i32,
}

/// The horde one player has called out: a host player and its squads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Horde {
    pub host: PlayerId,
    pub summoner: PlayerId,
    pub squads: Vec<HordeSquad>,
}

impl Game {
    /// The horde whose host is `p`.
    #[inline]
    pub fn horde_of_host(&self, p: PlayerId) -> Option<usize> {
        self.hordes.iter().position(|h| h.host == p)
    }

    /// The horde whose host is on team `t`.
    #[inline]
    pub fn horde_of_host_team(&self, t: TeamId) -> Option<usize> {
        self.hordes.iter().position(|h| self.players[h.host].team == t)
    }

    /// Whether a squad of horde `idx` was sent against `t` or its bloc (never the summoner's).
    pub fn horde_fights(&self, idx: usize, t: TeamId) -> bool {
        let h = &self.hordes[idx];
        !self.team_same_bloc(t, self.players[h.summoner].team) && h.squads.iter().any(|s| self.team_same_bloc(t, self.players[s.target].team))
    }

    /// The civilizations a squad of `summoner` standing on landmass `area` can be sent against: the
    /// living players outside the summoner's bloc with a city on it, in player order.
    pub fn horde_targets(&self, summoner: PlayerId, area: Option<AreaId>) -> Vec<PlayerId> {
        let team = self.players[summoner].team;
        self.civ_player_ids()
            .filter(|&q| {
                self.players[q].alive
                    && !self.player_is_crusade_host(q)
                    && !self.team_same_bloc(self.players[q].team, team)
                    && self.players[q].cities.iter().any(|&c| self.cities.contains(c) && self.map.plots[self.city_plot(c)].area == area)
            })
            .collect()
    }

    /// The cities of `p` a squad gathers in: those with another civilization on their landmass.
    pub fn horde_muster_cities(&self, p: PlayerId) -> Vec<CityId> {
        self.players[p].cities.iter().copied().filter(|&c| self.cities.contains(c) && !self.horde_targets(p, self.map.plots[self.city_plot(c)].area).is_empty()).collect()
    }

    /// The option of this game that bars every new war, and with it the Horde's.
    pub fn horde_barred_by(&self) -> Option<GameOptionType> {
        [GameOptionType::GAMEOPTION_ALWAYS_PEACE, GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE].into_iter().find(|&o| self.is_option(o))
    }

    /// Whether a horde called by `p` now would have a squad.
    pub fn horde_can_muster(&self, p: PlayerId) -> bool {
        self.horde_barred_by().is_none() && !self.horde_muster_cities(p).is_empty()
    }

    /// The units of a squad called now: a barbarian band's ([`Game::barbarian_band_size`]), at least
    /// [`HORDE_SQUAD_MIN`].
    pub fn horde_squad_size(&self) -> i32 {
        self.barbarian_band_size().max(HORDE_SQUAD_MIN).min(self.squad_places().max(1))
    }

    /// The unit types of a squad of `n` called by `p`, the front row first: `p`'s best orc foot and
    /// its best goblin in turn, then its best goblin that fights from the back rows. A kind it has
    /// none of leaves its places to the others; empty with none at all.
    pub fn horde_squad_types(&self, p: PlayerId, n: i32) -> Vec<UnitType> {
        let d = self.d;
        let Some(civ) = self.player_get_civilization_type(p) else { return Vec::new() };
        let goblin = d.t::<PromotionType>("PROMOTION_GOBLIN");
        let melee = d.t::<UnitCombatType>("UNITCOMBAT_MELEE");
        let best = |fits: &dyn Fn(UnitType) -> bool| {
            d.unit_classes
                .keys()
                .filter(|&k| !is_world_unit_class(d, k) && !is_national_unit_class(d, k))
                .filter_map(|k| d.civ_unit(civ, k))
                .filter(|&t| self.unit_type_is_army_unit(t) && !d.units[t].only_defensive && fits(t) && self.player_can_train(p, t, false, false, false))
                .max_by_key(|&t| (d.units[t].attack_rating() + d.units[t].defense_rating(), std::cmp::Reverse(t)))
        };
        let front = |t: UnitType| d.engage_row_order(t)[0] == 0;
        let race = |t: UnitType| d.promotions.keys().find(|&pr| d.promotions[pr].race && d.units[t].free_promotions[pr]);
        let orc = best(&|t| race(t).is_none() && front(t) && d.units[t].unit_combat_type == Some(melee) && !d.units[t].no_promotions && d.units[t].prereq_civ.is_none_or(|c| c == civ));
        let foot = best(&|t| race(t) == Some(goblin) && front(t));
        let back = best(&|t| race(t) == Some(goblin) && !front(t)).or(foot);
        let (front_n, back_n) = crate::game::barbarian_bands::barbarian_band_rows(n);
        let mut types = Vec::new();
        for i in 0..front_n {
            types.extend(if i % 2 == 0 { orc.or(foot) } else { foot.or(orc) });
        }
        for _ in 0..back_n {
            types.extend(back.or(orc));
        }
        types
    }

    /// For the Horde, cast by `p`: a squad for each of its cities that can send one. A horde of its
    /// still out grows by them.
    pub fn horde_call(&mut self, p: PlayerId) {
        let cities = self.horde_muster_cities(p);
        let types = self.horde_squad_types(p, self.horde_squad_size());
        if cities.is_empty() || types.is_empty() {
            return;
        }
        let idx = match self.hordes.iter().position(|h| h.summoner == p) {
            Some(i) => i,
            None => {
                let host = self.crusade_host_slot();
                let civ = self.player_get_civilization_type(p).expect("a caster without a civilization");
                self.crusade_activate_host_as(host, civ, "The Horde".to_string());
                self.hordes.push(Horde { host, summoner: p, squads: Vec::new() });
                let i = self.hordes.len() - 1;
                // It knows the lands its caller knows.
                let (from, to) = (self.players[p].team, self.players[host].team);
                for plot in self.map.plot_ids() {
                    if self.map.plots[plot].revealed[from] && !self.map.plots[plot].revealed[to] {
                        self.plot_set_revealed(plot, to, true, false, None, false);
                    }
                }
                i
            }
        };
        let host = self.hordes[idx].host;
        let end_turn = self.game_turn() + speed_turns(self, HORDE_TURNS);
        // The targets first, and the wars and the passage they need; then the units.
        let first = self.hordes[idx].squads.len();
        let mut plots = Vec::new();
        for &c in &cities {
            let plot = self.city_plot(c);
            let Some(target) = self.horde_draw_target(p, self.map.plots[plot].area) else { continue };
            plots.push(plot);
            self.hordes[idx].squads.push(HordeSquad { units: Vec::new(), target, end_turn });
        }
        self.horde_sync_wars(idx);
        for (i, &plot) in plots.iter().enumerate() {
            let units = self.band_of(host, plot, &types);
            self.hordes[idx].squads[first + i].units = units;
        }
        let sent: Vec<PlayerId> = self.hordes[idx].squads[first..].iter().map(|s| s.target).collect();
        self.horde_report(p, &sent);
    }

    /// A civilization drawn for a squad on landmass `area` ([`Game::horde_targets`]).
    fn horde_draw_target(&mut self, summoner: PlayerId, area: Option<AreaId>) -> Option<PlayerId> {
        let targets = self.horde_targets(summoner, area);
        if targets.is_empty() {
            return None;
        }
        let i = self.soren_rand_num(targets.len() as i32, "Horde Target");
        Some(targets[i as usize])
    }

    /// Tell the caster and those its squads (`sent`, a target each) go against; each of these
    /// remembers it of the caster, once.
    fn horde_report(&mut self, summoner: PlayerId, sent: &[PlayerId]) {
        let turn = self.game_turn();
        let mut targets = sent.to_vec();
        targets.sort();
        targets.dedup();
        let count = |t: PlayerId| sent.iter().filter(|&&q| q == t).count();
        let name = |g: &Game, q: PlayerId| g.player_nation_named(q);
        let lines: Vec<String> = targets.iter().map(|&t| format!("{} against {}", count(t), name(self, t))).collect();
        self.log.msg_to(turn, Audience::Players(vec![summoner]), || format!("Squads of the Horde set out: {}.", lines.join(", ")));
        for t in targets {
            let (n, caller) = (count(t), name(self, summoner));
            self.log.msg_to(turn, Audience::Players(vec![t]), || format!("{} called out the Horde: {n} {} against you.", crate::log::capital(&caller), if n == 1 { "squad marches" } else { "squads march" }));
            let team = self.players[t].team;
            for q in self.civ_player_ids().filter(|&q| self.players[q].alive && self.players[q].team == team).collect::<Vec<_>>() {
                self.player_add_memory(q, summoner, MemoryType::MEMORY_EVENT_BAD_TO_US);
            }
        }
    }

    /// The host of horde `idx` is at war with the blocs its squads were sent against, and has passage
    /// through every other land.
    fn horde_sync_wars(&mut self, idx: usize) {
        let host = self.players[self.hordes[idx].host].team;
        let teams: Vec<TeamId> = self.civ_team_ids().filter(|&t| t != host && self.team_is_alive(t) && !self.team_is_crusade_host(t)).collect();
        for &t in &teams {
            if self.horde_fights(idx, t) {
                if !self.at_war(host, t) {
                    for (a, b) in [(host, t), (t, host)] {
                        if self.team_is_open_borders(a, b) {
                            self.team_set_open_borders(a, b, false);
                        }
                    }
                    self.crusade_set_host_war(host, t);
                }
            } else if self.at_war(host, t) {
                self.team_make_peace(host, t, true);
            }
        }
        for &t in &teams {
            if !self.at_war(host, t) {
                self.host_grant_passage(host, t);
            }
        }
    }

    /// `CvGame::doTurn` hook: every horde's turn (module comment).
    pub(crate) fn horde_do_turn(&mut self) {
        let turn = self.game_turn();
        for host in self.hordes.iter().map(|h| h.host).collect::<Vec<_>>() {
            let Some(idx) = self.horde_of_host(host) else { continue };
            let summoner = self.hordes[idx].summoner;
            self.horde_sort_units(idx);
            let mut drawn = Vec::new();
            for i in 0..self.hordes[idx].squads.len() {
                let squad = self.hordes[idx].squads[i].clone();
                let Some(&lead) = squad.units.first() else { continue };
                let area = self.unit_plot_opt(lead).and_then(|q| self.map.plots[q].area);
                let mut over = turn > squad.end_turn;
                if !over && !self.horde_targets(summoner, area).contains(&squad.target) {
                    match self.horde_draw_target(summoner, area) {
                        Some(t) => {
                            self.hordes[idx].squads[i].target = t;
                            drawn.push(t);
                        }
                        None => over = true,
                    }
                }
                if over {
                    for u in squad.units {
                        if self.units.contains(u) {
                            self.unit_kill(u, false, None);
                        }
                    }
                    self.hordes[idx].squads[i].units.clear();
                }
            }
            self.hordes[idx].squads.retain(|s| !s.units.is_empty());
            if !drawn.is_empty() {
                self.horde_report(summoner, &drawn);
            }
            self.horde_sync_wars(idx);
            if self.hordes[idx].squads.is_empty() {
                self.crusade_free_host(host);
                self.hordes.remove(idx);
            }
        }
    }

    /// The squads of horde `idx` hold its host's living units: the dead leave them; a unit the host
    /// came by otherwise joins the squad it stands with (a unit turned into another), or is let go
    /// (a captive).
    fn horde_sort_units(&mut self, idx: usize) {
        let host = self.hordes[idx].host;
        let living = |g: &Game, u: UnitId| g.units.contains(u) && g.units[u].owner == host && !g.units[u].death_delay && g.unit_plot_opt(u).is_some();
        for i in 0..self.hordes[idx].squads.len() {
            let mut units = std::mem::take(&mut self.hordes[idx].squads[i].units);
            units.retain(|&u| living(self, u));
            self.hordes[idx].squads[i].units = units;
        }
        for u in self.players[host].units.clone() {
            if !living(self, u) || self.hordes[idx].squads.iter().any(|s| s.units.contains(&u)) {
                continue;
            }
            let plot = self.unit_plot(u);
            let beside = |g: &Game| g.hordes[idx].squads.iter().position(|s| s.units.iter().any(|&o| g.unit_plot(o) == plot));
            match beside(self).filter(|_| self.unit_type_is_army_unit(self.units[u].unit_type)) {
                Some(i) => self.hordes[idx].squads[i].units.push(u),
                None => self.unit_kill(u, false, None),
            }
        }
    }

    /// `acquireCity` hook: a city the host of a horde, the Animals, the Devils or the Seal Guardians
    /// took passes to the Barbarians at once, who alone of the wild hold cities.
    pub(crate) fn horde_after_city_acquired(&mut self, new_owner: PlayerId, plot: PlotIdx) {
        let wild = self.player_is_barbarian(new_owner) && new_owner != self.barbarian_player();
        if !wild && self.horde_of_host(new_owner).is_none() {
            return;
        }
        if let Some(c) = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == new_owner) {
            let barbarian = self.barbarian_player();
            self.player_acquire_city_as(barbarian, c, false, true, true, crate::city::guards::OwnerChange::HandOver);
        }
    }
}
