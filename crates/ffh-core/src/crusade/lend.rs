//! Lending units to a Host, contribution credit, and the rules hooks that keep the books
//! (docs/CRUSADE.md, "Pledging and lending", "Contribution").
//!
//! - **Lending** hands units over where they stand: each becomes the Host's (`initUnit` +
//!   `convert`, keeping its name, experience, level and promotions) and remembers its lender and
//!   its strength at handover ([`LentRecord`] on the unit); the Host learns the lender's map. Lent
//!   units cannot be recalled.
//! - **No war by lending** (the owner, 2026-12-24): the lender stays at peace with the target.
//!   Each team its units fight (a battle, a shot, a bombardment, a pillage, a city taken) holds a
//!   casus belli against it (`Game::team_lent_units_fought`, casus_belli.rs).
//! - **Sight**: what a lent unit sees, its lender's team sees too, beside its Host
//!   (`Game::plot_change_adjacent_sight`; the record is set through `Game::crusade_set_lent`).
//! - **Credit**: a lent unit adds its handover strength to its lender's contribution on its first
//!   kill of an enemy of the crusade or its death, whichever comes first, once.
//! - **Captured cities**: a defended victim's own cities return to it as soon as the Host takes
//!   them; a loan general's captures go to the borrower.
//! - **Heroes**: a lent immortal unit that dies escapes home to its lender (its usual rebirth, in
//!   the lender's capital), not back to the Host.

use super::*;

/// Why a loan of units was refused.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LendError {
    NoSuchCrusade,
    Dissolving,
    /// The lender is dead, is a Host, or is on the target's team (or is its vassal).
    NotAllowed,
    /// A loan general takes units only from its lenders, within their agreed terms.
    NotALoanLender,
    /// The unit is not the lender's or cannot be lent.
    NotLendable(UnitId),
    NoUnits,
}

impl Game {
    /// Can `p` lend to crusade `id` at all?
    pub fn crusade_can_lend(&self, id: CrusadeId, p: PlayerId) -> Result<(), LendError> {
        let idx = self.crusade_index(id).ok_or(LendError::NoSuchCrusade)?;
        let c = &self.crusades[idx];
        if c.dissolving {
            return Err(LendError::Dissolving);
        }
        let team = self.players[p].team;
        if !self.players[p].alive || self.player_is_crusade_host(p) || self.player_is_barbarian(p) || self.crusade_is_enemy_team(idx, team) {
            return Err(LendError::NotAllowed);
        }
        if self.teams[c.target].vassal[team] || self.teams[team].vassal[c.target] {
            return Err(LendError::NotAllowed);
        }
        if let CrusadeKind::Loan { .. } = c.kind {
            // A loan general serves only the lenders of agreed loans (`loan_agree`).
            if !c.lenders.iter().any(|l| l.player == p && l.term_end >= self.game_turn()) {
                return Err(LendError::NotALoanLender);
            }
        }
        Ok(())
    }

    /// Lend `units` (all `p`'s) to crusade `id`. All or nothing; returns the strength handed over.
    pub fn crusade_lend(&mut self, id: CrusadeId, p: PlayerId, units: &[UnitId]) -> Result<i32, LendError> {
        self.crusade_can_lend(id, p)?;
        if units.is_empty() {
            return Err(LendError::NoUnits);
        }
        for &u in units {
            if !self.units.contains(u) || self.units[u].owner != p || !self.crusade_unit_lendable(u) {
                return Err(LendError::NotLendable(u));
            }
        }
        let idx = self.crusade_index(id).expect("checked");
        let turn = self.game_turn();
        let team = self.players[p].team;
        self.crusade_grant_passage(idx, team);

        // The Host knows what its lenders know (the map they have revealed).
        let host_team = self.players[self.crusades[idx].host].team;
        if self.crusades[idx].lenders.iter().all(|l| l.player != p || l.units == 0) {
            for plot in self.map.plot_ids() {
                if self.map.plots[plot].revealed[team] && !self.map.plots[plot].revealed[host_team] {
                    self.plot_set_revealed(plot, host_team, true, false, None, false);
                }
            }
        }
        if !self.crusades[idx].lenders.iter().any(|l| l.player == p) {
            self.crusades[idx].lenders.push(Lender {
                player: p,
                delivered: 0,
                units: 0,
                credit: 0,
                first_credit_turn: -1,
                first_lend_turn: turn,
                term_end: -1,
                credits: Vec::new(),
                deals: Vec::new(),
            });
        }
        let mut total = 0;
        for &u in units {
            if !self.units.contains(u) {
                continue;
            }
            let strength = self.crusade_unit_force(u);
            self.crusade_transfer_to_host(idx, p, u, strength);
            total += strength;
        }
        let lender = self.crusades[idx].lenders.iter_mut().find(|l| l.player == p).expect("lender entry");
        lender.delivered += total;
        lender.units += units.len() as i32;
        self.crusades[idx].had_units = true;
        // The lender's armies follow the units that left (docs/ARMIES.md, "The army sync"): a loan
        // is agreed in the borrower's turn, not the lender's, so nothing else settles them before
        // the lender's next turn. An army that gave every unit is gone and its muster ended.
        self.player_army_sync(p);
        let n = units.len();
        self.log.msg(turn, Some(p), || format!("Crusade {}: lent {} unit{} (force {})", id.0, n, if n == 1 { "" } else { "s" }, force_text(total)));
        Ok(total)
    }

    /// Unit `u` of `lender` becomes the Host's, where it stands.
    fn crusade_transfer_to_host(&mut self, idx: usize, lender: PlayerId, u: UnitId, strength: i32) -> UnitId {
        let host = self.crusades[idx].host;
        let id = self.crusades[idx].id;
        let new = self.crusade_change_owner(u, host, None);
        let turn = self.game_turn();
        self.crusade_set_lent(new, Some(LentRecord { crusade: id, lender, strength, turn, credited: false, engaged: false }));
        new
    }

    /// Set or clear unit `u`'s loan record, with its lender's sight around it.
    pub(crate) fn crusade_set_lent(&mut self, u: UnitId, lent: Option<LentRecord>) {
        self.crusade_lender_sight(u, false);
        self.units[u].lent = lent;
        self.crusade_lender_sight(u, true);
    }

    /// Put on or take off what the lender of `u` (if it is lent, and on the map) sees through it.
    pub(crate) fn crusade_lender_sight(&mut self, u: UnitId, increment: bool) {
        let Some(team) = self.unit_lender_team(u) else { return };
        let Some(plot) = self.unit_plot_opt(u).filter(|&p| self.map.plots[p].units.contains(&u)) else { return };
        let range = self.unit_visibility_range(u);
        self.plot_change_team_sight(plot, team, range, increment, Some(u), true);
    }

    /// The team that lent `u`, or that called out the horde it is in, when it is not its owner's: it
    /// sees what `u` sees.
    pub(crate) fn unit_lender_team(&self, u: UnitId) -> Option<TeamId> {
        let lender = match self.units[u].lent.as_ref() {
            Some(r) => r.lender,
            None => self.hordes[self.horde_of_host(self.units[u].owner)?].summoner,
        };
        Some(self.players[lender].team).filter(|&t| t != self.unit_get_team(u))
    }

    /// Unit `u` fought team `t`: if it is lent, `t` holds a casus belli against its lender.
    pub(crate) fn crusade_on_fought(&mut self, u: UnitId, t: TeamId) {
        if let Some(lender) = self.units[u].lent.as_ref().map(|r| r.lender) {
            self.team_lent_units_fought(t, lender);
        }
    }

    /// Unit `u` changes owner to `to` where it stands, or at `at` (`initUnit` + `convert`, the
    /// experience kept exactly); the old unit is gone at once. Returns the new unit.
    pub(crate) fn crusade_change_owner(&mut self, u: UnitId, to: PlayerId, at: Option<(i32, i32)>) -> UnitId {
        let (unit_type, ai) = (self.units[u].unit_type, self.units[u].ai_type);
        let (x, y) = at.unwrap_or((self.units[u].x, self.units[u].y));
        let experience = self.units[u].experience;
        // The record moves explicitly (see `crusade_on_convert`); the old unit must not be
        // credited for "dying" here.
        self.crusade_set_lent(u, None);
        let new = self.player_init_unit(to, unit_type, x, y, ai, None);
        self.unit_convert(new, u);
        self.unit_set_experience(new, experience, -1);
        if self.units.contains(u) {
            self.unit_kill(u, false, None);
        }
        new
    }

    /// `CvUnit::convert` hook: a Host unit converted into another of the Host's (an upgrade, an
    /// FfH transformation) keeps its record.
    pub(crate) fn crusade_on_convert(&mut self, new: UnitId, from: UnitId) {
        if self.units[from].lent.is_some() && self.units[new].owner == self.units[from].owner {
            let lent = self.units[from].lent.clone();
            self.crusade_set_lent(from, None);
            self.crusade_set_lent(new, lent);
        }
    }

    /// Credit lent unit `u`'s handover strength to its lender (once).
    fn crusade_credit(&mut self, u: UnitId) {
        let Some(rec) = self.units[u].lent.clone() else { return };
        if rec.credited {
            return;
        }
        let turn = self.game_turn();
        if let Some(r) = self.units[u].lent.as_mut() {
            r.credited = true;
        }
        self.crusade_mark_engaged(u);
        let Some(idx) = self.crusade_index(rec.crusade) else { return };
        if let Some(l) = self.crusades[idx].lenders.iter_mut().find(|l| l.player == rec.lender) {
            l.credit += rec.strength;
            if l.first_credit_turn < 0 {
                l.first_credit_turn = turn;
            }
            l.credits.push((rec.turn, rec.strength));
        }
    }

    /// Engagement measure: a lent unit fought (or died) within `engage_turns` of delivery.
    fn crusade_mark_engaged(&mut self, u: UnitId) {
        let Some(rec) = self.units[u].lent.clone() else { return };
        if rec.engaged {
            return;
        }
        if let Some(r) = self.units[u].lent.as_mut() {
            r.engaged = true;
        }
        let window = speed_turns(self, self.crusade_rules().engage_turns);
        if self.game_turn() - rec.turn <= window {
            if let Some(idx) = self.crusade_index(rec.crusade) {
                self.crusades[idx].engaged += rec.strength;
            }
        }
    }

    /// Combat hook (`CvUnit::updateCombat`, at the end of a fight): lent units fought; a lent
    /// winner that killed an enemy of its crusade is credited.
    pub(crate) fn crusade_on_combat(&mut self, attacker: UnitId, defender: UnitId, attacker_dead: bool, defender_dead: bool) {
        if self.crusades.is_empty() {
            return;
        }
        for (u, other, other_dead) in [(attacker, defender, defender_dead), (defender, attacker, attacker_dead)] {
            if !self.units.contains(u) {
                continue;
            }
            let Some(rec) = self.units[u].lent.clone() else { continue };
            self.crusade_mark_engaged(u);
            if !self.units.contains(other) {
                continue;
            }
            let other_team = self.unit_get_team(other);
            self.crusade_on_fought(u, other_team);
            if other_dead {
                if let Some(idx) = self.crusade_index(rec.crusade) {
                    if self.crusade_is_enemy_team(idx, other_team) {
                        self.crusade_credit(u);
                    }
                }
            }
        }
    }

    /// Engagement hook (docs/ENGAGEMENTS.md): the lent units among `fought` (the committed units of
    /// a formation battle that did not sit out, and whether each attacks) fought the other side's
    /// teams, as both units of a duel do ([`Game::crusade_on_combat`]); its kills go through
    /// `crusade_on_combat` one by one.
    pub(crate) fn crusade_on_engagement(&mut self, fought: &[(UnitId, bool)]) {
        if self.crusades.is_empty() {
            return;
        }
        for &(u, attacks) in fought {
            if !self.units.contains(u) || self.units[u].lent.is_none() {
                continue;
            }
            self.crusade_mark_engaged(u);
            let mut teams: Vec<TeamId> = fought.iter().filter(|&&(o, a)| a != attacks && self.units.contains(o)).map(|&(o, _)| self.unit_get_team(o)).collect();
            teams.sort();
            teams.dedup();
            for t in teams {
                self.crusade_on_fought(u, t);
            }
        }
    }

    /// `CvUnit::kill` hook: a lent unit's death is credited.
    pub(crate) fn crusade_on_unit_killed(&mut self, u: UnitId) {
        if self.units[u].lent.as_ref().is_some_and(|r| !r.credited) {
            self.crusade_credit(u);
        }
    }

    /// `CvUnit::kill` hook for an immortal unit: a lent hero escapes home to its lender (its
    /// usual rebirth, in the lender's capital). True if it did (the Host's unit is gone).
    pub(crate) fn crusade_hero_escape(&mut self, u: UnitId) -> bool {
        let Some(rec) = self.units[u].lent.clone() else { return false };
        let lender = rec.lender;
        if !self.players[lender].alive || self.player_get_capital_city(lender).is_none() {
            return false;
        }
        self.crusade_credit(u);
        self.units[u].death_delay = false;
        // Off 0 HP before it changes owner: the new unit takes over its damage, and one made at
        // 0 HP dies at once (and the old one, dead, would be remembered as a fallen hero).
        self.unit_set_damage(u, 75, None);
        let home = self.crusade_change_owner(u, lender, None);
        self.unit_do_immortal_rebirth(home);
        let turn = self.game_turn();
        self.log.msg(turn, Some(lender), || format!("Crusade {}: a lent hero escaped home", rec.crusade.0));
        true
    }

    /// `CvPlayer::acquireCity` hook (after the acquisition): the victim's cities return to it
    /// when the Host retakes them, a loan general's captures go to its borrower, and the victim's
    /// losses to the target are remembered (Recover).
    pub(crate) fn crusade_after_city_acquired(&mut self, old_owner: PlayerId, new_owner: PlayerId, plot: PlotIdx, conquest: bool) {
        if self.crusades.is_empty() {
            return;
        }
        let new_team = self.players[new_owner].team;
        for idx in 0..self.crusades.len() {
            let Some(victim) = self.crusades[idx].victim else { continue };
            if old_owner == victim && self.crusade_is_enemy_team(idx, new_team) && !self.crusades[idx].victim_plots.contains(&plot) {
                self.crusades[idx].victim_plots.push(plot);
            }
        }
        let Some(idx) = self.crusade_of_host(new_owner) else { return };
        if self.crusades[idx].dissolving || !conquest {
            return;
        }
        // Taking a city is fighting its owner, defended or not: the lent units at it did.
        let old_team = self.players[old_owner].team;
        for u in self.crusade_lent_units(idx, None) {
            if self.unit_plot_opt(u).is_some_and(|q| {
                let ((x, y), (cx, cy)) = (self.map.xy(q), self.map.xy(plot));
                self.plot_distance(x, y, cx, cy) <= 1
            }) {
                self.crusade_on_fought(u, old_team);
            }
        }
        let Some(c) = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.cities[c].owner == new_owner) else { return };
        let Some(victim) = self.crusades[idx].victim.filter(|&v| self.players[v].alive) else { return };
        let loan = matches!(self.crusades[idx].kind, CrusadeKind::Loan { .. });
        if loan || self.crusade_is_victim_city(idx, c) {
            // A hand-over (docs/SIEGES.md): the conquest's weak squad passes on.
            self.player_acquire_city_as(victim, c, false, true, true, crate::city::guards::OwnerChange::HandOver);
            let turn = self.game_turn();
            let id = self.crusades[idx].id;
            self.log.msg(turn, Some(victim), || format!("Crusade {}: a city taken by the Host was handed over", id.0));
        }
    }
}
