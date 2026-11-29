//! Workers under the governed civics (this game's own rule, not FFH2's; docs/EMPIRE.md, section 6).
//!
//! A *worker* is a unit whose own builds improve the land or the sea (`UnitInfo::worker`: the
//! Worker, the Mud Golem, the Pioneer, the Work Boat; not the Slave, not a caster). The workers'
//! automations (`AUTOMATE_BUILD`, `NETWORK`, `CITY`) are any player's choice, as in FFH2.
//!
//! Under a civic with `governed` (City States, Aristocracy) every worker of its player is automated
//! ([`Game::player_workers_automated`]) and its owner cannot take it off: adopting such a civic
//! automates every worker at once, with one message ([`Game::player_automate_workers`]; the turn's
//! sync that re-automates a worker says nothing); a worker
//! gained while it lasts is automated when gained ([`Game::unit_automate_if_locked`], from
//! `player_init_unit`); an order to such a worker by its owner is refused
//! ([`Game::unit_worker_order_refusal`]: `City States: workers are automated.`). Leaving the civic
//! changes no worker: each stays automated until its owner gives it an order.

use ffh_data::*;

use crate::game::Game;
use crate::ids::*;

impl Game {
    /// Whether unit `u` is a worker (`UnitInfo::worker`).
    pub fn unit_is_worker(&self, u: UnitId) -> bool {
        self.d.units[self.units[u].unit_type].worker
    }

    /// The civic under which every worker of player `p` is automated and cannot be taken off it
    /// (its governing civic: City States, Aristocracy), if any.
    pub fn player_workers_automated(&self, p: PlayerId) -> Option<CivicType> {
        self.player_governing_civic(p)
    }

    /// The text of the rule for player `p` under `civic`: `City States: workers are automated.`
    pub fn workers_automated_text(&self, civic: CivicType) -> String {
        format!("{}: workers are automated.", self.d.text.name(&self.d.civics[civic].base.description))
    }

    /// Why unit `u`'s owner may give it no order (else `None`): a worker of a player under a
    /// governed civic (docs/EMPIRE.md, 6.1). Not a check of the automation's own moves.
    pub fn unit_worker_order_refusal(&self, u: UnitId) -> Option<String> {
        if !self.units.contains(u) || !self.unit_is_worker(u) {
            return None;
        }
        self.player_workers_automated(self.units[u].owner).map(|civic| self.workers_automated_text(civic))
    }

    /// Whether unit `u` is held by the governed civics' rule: a worker of a player under one.
    pub fn unit_is_worker_locked(&self, u: UnitId) -> bool {
        self.units.contains(u) && self.unit_is_worker(u) && self.player_workers_automated(self.units[u].owner).is_some()
    }

    /// Whether unit `u`'s group is automated (any of the automations; `SelectionGroup::automate_type`).
    fn unit_group_automate_set(&self, u: UnitId) -> bool {
        self.units[u].group.is_some_and(|g| self.groups.contains(g) && self.groups[g].automate_type.is_some())
    }

    /// Worker `u` held by the governed civics' rule ([`Game::unit_is_worker_locked`]) and not
    /// automated is automated (`AUTOMATE_BUILD`), out of a group that holds other units first.
    /// Whether it changed anything.
    pub fn unit_automate_if_locked(&mut self, u: UnitId) -> bool {
        if !self.unit_is_worker_locked(u) || self.unit_is_dead(u) || self.unit_group_automate_set(u) {
            return false;
        }
        let shared = self.units[u].group.is_some_and(|g| self.groups.contains(g) && self.groups[g].units.len() > 1);
        if shared || self.units[u].group.is_none() {
            self.unit_join_group(u, None, true);
        }
        let Some(g) = self.units[u].group.filter(|&g| self.groups.contains(g)) else { return false };
        self.group_set_automate_type(g, Some(AutomateType::AUTOMATE_BUILD));
        true
    }

    /// Under a governed civic, every worker of player `p` that is not automated is automated
    /// ([`Game::unit_automate_if_locked`]); `announce` (the civic adopted: `player_set_civics`)
    /// with one message when any was (`City States: workers are automated.`). Also called, silent,
    /// in its turn (`player_governance_sync`).
    pub fn player_automate_workers(&mut self, p: PlayerId, announce: bool) {
        let Some(civic) = self.player_workers_automated(p) else { return };
        let mut changed = 0;
        for u in self.players[p].units.clone() {
            if self.units.contains(u) && self.unit_automate_if_locked(u) {
                changed += 1;
            }
        }
        if announce && changed > 0 {
            let turn = self.game_turn();
            let text = self.workers_automated_text(civic);
            self.log.msg(turn, Some(p), || text);
        }
    }
}
