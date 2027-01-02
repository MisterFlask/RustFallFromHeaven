//! Dominions and Tributaries: the two kinds of vassal (docs/VASSALS.md, section 1; the owner's
//! design, 2027-01-02).
//!
//! - A **Dominion** was founded by its master: formed of the master's own cities or of a city it
//!   captured, or born of its card. It and its master have **one tech tree**, the master's: what
//!   either learns both know, and the Dominion chooses no research. The research its own slider
//!   makes is part of its master's research rate ([`Game::player_dominions_research`]); its gold
//!   stays its own, and it pays no tribute.
//! - A **Tributary** was a civilization of its own: a capitulation or a vassal agreement. It keeps
//!   its techs, chooses its research and pays the commerce tribute (`crate::vassals`).
//!
//! The one tree is kept two ways. `Team::has_tech`, read everywhere, is mirrored from the master to
//! each Dominion (`team_set_has_tech`); costs, progress, the current research, what can be
//! researched and the research modifier are read from the master ([`Game::team_tech_root`]). A
//! stronghold's Wonder is its holder's alone.

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// Is a vassal team a Dominion (`Team::dominion`)?
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Dominion(pub bool);

impl Game {
    /// The living master of Dominion `t`; `None` for a Tributary or no vassal.
    pub fn team_dominion_master(&self, t: TeamId) -> Option<TeamId> {
        if self.teams[t].dominion.0 { self.team_master(t) } else { None }
    }

    /// The team whose tech tree `t` has: a Dominion's master, else `t`.
    pub fn team_tech_root(&self, t: TeamId) -> TeamId {
        self.team_dominion_master(t).unwrap_or(t)
    }

    /// The player whose research `p`'s is: the leader of a Dominion's master, else `p`.
    pub fn player_tech_root(&self, p: PlayerId) -> PlayerId {
        self.team_dominion_master(self.players[p].team).and_then(|m| self.team_leader_player(m)).unwrap_or(p)
    }

    /// Whether `p` is a Dominion.
    pub fn player_is_dominion(&self, p: PlayerId) -> bool {
        self.team_dominion_master(self.players[p].team).is_some()
    }

    /// The living Dominions of team `master`, in team order.
    pub fn team_dominions(&self, master: TeamId) -> Vec<TeamId> {
        self.team_ids().filter(|&t| t != master && self.teams[t].dominion.0 && self.team_is_alive(t) && self.teams[t].vassal[master]).collect()
    }

    /// Makes `vassal`, a vassal `master` has just founded, its Dominion: it has the master's techs
    /// and no research queue from now on.
    pub fn team_make_dominion(&mut self, master: TeamId, vassal: TeamId) {
        if !self.teams[vassal].vassal[master] {
            return;
        }
        for p in self.player_ids() {
            if self.players[p].team == vassal {
                self.player_clear_research_queue(p);
                self.players[p].overflow_research = 0;
                self.players[p].inspired.clear();
            }
        }
        self.team_sync_dominion(master, vassal);
        self.teams[vassal].dominion.0 = true;
    }

    /// Team `to` gets every tech `from` knows and loses every other, but the Wonders.
    pub(crate) fn team_sync_dominion(&mut self, from: TeamId, to: TeamId) {
        for tech in self.d.techs.keys() {
            if self.d.techs[tech].card.is_none() {
                self.team_sync_dominion_tech(from, to, tech);
            }
        }
    }

    pub(crate) fn team_sync_dominion_tech(&mut self, from: TeamId, to: TeamId, tech: TechType) {
        let known = self.teams[from].has_tech[tech];
        if self.teams[to].has_tech[tech] != known {
            // Its leader, living or (a new player's first techs) not yet.
            let leader = self.team_leader_player(to).or_else(|| self.player_ids().find(|&p| self.players[p].team == to));
            self.team_set_own_tech(to, tech, known, leader, false, false);
        }
    }

    /// The research Dominion `v` adds to its master's research of `tech` (`None`: the current one)
    /// each turn, with the master's research modifier; 0 for any other player.
    pub fn player_dominion_research(&self, v: PlayerId, tech: Option<TechType>) -> i32 {
        if !self.players[v].alive || !self.player_is_dominion(v) || self.players[self.player_tech_root(v)].disable_research > 0 {
            return 0;
        }
        self.player_calculate_base_net_research(v, tech).max(0)
    }

    /// What `p`'s Dominions add to its research of `tech` each turn. A team's goes to its leader.
    pub fn player_dominions_research(&self, p: PlayerId, tech: Option<TechType>) -> i32 {
        let team = self.players[p].team;
        if !self.team_ids().any(|t| self.teams[t].dominion.0) || self.team_leader_player(team) != Some(p) {
            return 0;
        }
        self.player_ids().filter(|&v| self.team_dominion_master(self.players[v].team) == Some(team)).map(|v| self.player_dominion_research(v, tech)).sum()
    }

    /// Tooltip calculation lines of [`Self::player_dominion_research`] for Dominion `v`.
    pub fn player_dominion_research_calc(&self, v: PlayerId) -> Vec<String> {
        let slider = self.players[v].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()];
        let made = self.player_get_commerce_rate(v, CommerceType::COMMERCE_RESEARCH);
        let mut lines = vec![format!("Research from its cities, at its {slider}% research slider: {made}.")];
        let modifier = self.player_calculate_research_modifier(v, self.player_get_current_research(v));
        if modifier != 100 {
            lines.push(format!("Your research modifier on the current technology: {modifier}%."));
        }
        lines.push(format!("Added to your research: +{} per turn.", self.player_dominion_research(v, None)));
        lines
    }

    /// Before format 133 every vassal was of one kind: each vassal its master founded (its parent)
    /// becomes a Dominion. It gets its master's techs and loses the others, so that no load gives
    /// the master a tech.
    pub(crate) fn found_old_dominions(&mut self) {
        for p in self.player_ids() {
            let Some(parent) = self.players[p].parent.filter(|_| self.players[p].alive) else { continue };
            let (team, master) = (self.players[p].team, self.players[parent].team);
            if team != master && self.teams[team].vassal[master] && !self.teams[team].capitulated && self.team_is_alive(master) {
                self.team_make_dominion(master, team);
            }
        }
    }
}
