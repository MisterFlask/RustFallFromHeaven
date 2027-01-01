//! Commissions (this game's own rules; docs/MUSTER.md, sections 5 and 8): what the military civic
//! (a civic with `commissions`: Military State) gives.
//!
//! Rules as built:
//!
//! - **The cap** ([`Game::player_commission_cap`]): `COMMISSION_BASE` plus 1 for every
//!   `COMMISSION_CITIES` cities of the player; 0 without the civic. Losing cities removes no
//!   commission; none is given at or over the cap.
//! - **Giving and taking back** ([`Game::army_commission`], [`Game::army_decommission`]): at will,
//!   at no cost, to a land army (not a fleet, not a disbanding army, not a crusade's Host's).
//!   Either ends the army's muster under way, of either kind (a pool muster's picks and progress
//!   are dropped); giving one then picks the army's pending promotions. No size refusal.
//! - **Adopting the civic** ([`Game::player_set_civics`] compares before and after): the player's
//!   largest land armies of two or more units, by places then the older (`formed_turn`, then id),
//!   are commissioned up to the cap: `Military State: 3 armies commissioned.` **Leaving it**:
//!   every commission dropped (their pool musters ended): `Military State left: 3 commissions
//!   ended.` In the turn processing a player without the civic holds none (dropped silently).
//! - The army's squads follow at once (`player_squad_sync`): a commissioned army holds one dealt
//!   record (docs/MUSTER.md, section 7), an army whose commission ended ordinary squads.
//! - A commissioned army merged away is gone with its flag; the army that survives keeps its own;
//!   an army split off is not commissioned.
//! - **Automatic promotion** ([`Game::player_commission_promotions`], at the end of every army
//!   sync, when a commission is given and after the pool delivers): a soldier of a commissioned
//!   army that is not an arcane caster (`UNITCOMBAT_ADEPT`) nor a hero takes, while it is
//!   promotion-ready, its owner's controller's choice (`Controller::choose_promotion`) if it can,
//!   else the first career choice of its draft, or for a unit of the old menu the first promotion it
//!   can take in id order (a card promotion is only its controller's choice). A promotion that
//!   becomes ready does not stop its group's automation, clear its missions or wake it.

use std::sync::OnceLock;

use ffh_data::*;

use super::{ArmyDomain, MusterResult};
use crate::game::Game;
use crate::ids::*;

/// `UNITCOMBAT_ADEPT` (looked up once).
fn adept_unit_combat(d: &GameData) -> Option<UnitCombatType> {
    static ADEPT: OnceLock<Option<UnitCombatType>> = OnceLock::new();
    *ADEPT.get_or_init(|| d.ty::<UnitCombatType>("UNITCOMBAT_ADEPT"))
}

impl Game {
    /// Player `p`'s civic that gives commissions (`CivicInfo::commissions`), if any; never the
    /// barbarians'.
    pub fn player_commission_civic(&self, p: PlayerId) -> Option<CivicType> {
        if self.player_is_barbarian(p) {
            return None;
        }
        self.players[p].civics.iter().flatten().copied().find(|&civic| self.d.civics[civic].commissions)
    }

    /// How many commissions player `p` may hold: 0 without the civic, else `COMMISSION_BASE +
    /// cities / COMMISSION_CITIES`.
    pub fn player_commission_cap(&self, p: PlayerId) -> i32 {
        if self.player_commission_civic(p).is_none() {
            return 0;
        }
        self.commission_cap_under_civic(p)
    }

    /// The cap player `p` has, or would have, under the civic.
    fn commission_cap_under_civic(&self, p: PlayerId) -> i32 {
        let d = &self.d.defines;
        d.commission_base + self.players[p].cities.len() as i32 / d.commission_cities.max(1)
    }

    /// The armies of player `p` that adopting the civic commissions, in order: its land armies of
    /// two or more units that are not disbanding, the largest first (by places), then the older
    /// (`formed_turn`, then id). None for a crusade's Host.
    pub fn player_commission_candidates(&self, p: PlayerId) -> Vec<ArmyId> {
        if self.player_is_barbarian(p) || self.player_is_crusade_host(p) {
            return Vec::new();
        }
        let mut armies: Vec<(i32, i32, ArmyId)> = self.players[p]
            .armies
            .iter()
            .copied()
            .filter(|&a| self.armies.get(a).is_some_and(|ar| ar.domain == ArmyDomain::Land && ar.disband_to.is_none()) && self.army_units(a).len() >= 2)
            .map(|a| (-self.army_units(a).iter().map(|&u| self.unit_squad_places(u)).sum::<i32>(), self.armies[a].formed_turn, a))
            .collect();
        armies.sort();
        armies.into_iter().map(|(_, _, a)| a).collect()
    }

    /// How many armies player `p` would have commissioned by adopting the civic now (for the
    /// civics preview): its candidates up to the cap; 0 while it holds the civic.
    pub fn player_commissions_on_adoption(&self, p: PlayerId) -> i32 {
        if self.player_commission_civic(p).is_some() {
            return 0;
        }
        (self.player_commission_candidates(p).len() as i32).min(self.commission_cap_under_civic(p))
    }

    /// The cap's calculation for a tooltip: `Armies: 2 + 7 cities / 3 = 4.` (empty without
    /// the civic).
    pub fn player_commission_cap_calc(&self, p: PlayerId) -> Vec<String> {
        if self.player_commission_civic(p).is_none() {
            return Vec::new();
        }
        let d = &self.d.defines;
        let cities = self.players[p].cities.len();
        let noun = if cities == 1 { "city" } else { "cities" };
        vec![format!("Armies: {} + {cities} {noun} / {} = {}.", d.commission_base, d.commission_cities.max(1), self.player_commission_cap(p))]
    }

    /// Player `p`'s armies (under Military State).
    pub fn player_commissions(&self, p: PlayerId) -> i32 {
        self.players[p].armies.iter().filter(|&&a| self.armies.get(a).is_some_and(|ar| ar.commissioned)).count() as i32
    }

    /// The name of a civic that allows forming armies (for the refusal without one).
    fn commission_civic_name(&self) -> String {
        match self.d.civics.keys().find(|&c| self.d.civics[c].commissions) {
            Some(c) => self.d.text.name(&self.d.civics[c].base.description).to_string(),
            None => "a military civic".to_string(),
        }
    }

    /// Why group `a` cannot form an army now; `None` if it can.
    pub fn army_commission_refusal(&self, a: ArmyId) -> Option<String> {
        let Some(army) = self.armies.get(a) else { return Some("No such group.".into()) };
        let p = army.owner;
        if self.player_commission_civic(p).is_none() {
            return Some(format!("Requires {}.", self.commission_civic_name()));
        }
        if army.domain != ArmyDomain::Land {
            return Some("A fleet cannot form an army.".into());
        }
        if army.disband_to.is_some() {
            return Some("The group is disbanding.".into());
        }
        if self.player_is_crusade_host(p) {
            return Some("A crusade's Host cannot form an army.".into());
        }
        if army.commissioned {
            return Some("Already an army.".into());
        }
        let (used, cap) = (self.player_commissions(p), self.player_commission_cap(p));
        if used >= cap {
            return Some(format!("Armies: {used} of {cap} in use."));
        }
        None
    }

    /// Player `p` forms an army from group `a` ([`Game::army_commission_refusal`]): its muster
    /// under way ends, then its pending promotions are picked.
    pub fn army_commission(&mut self, p: PlayerId, a: ArmyId) -> MusterResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("No such group.".into());
        }
        if let Some(why) = self.army_commission_refusal(a) {
            return Err(why);
        }
        self.army_commission_set(a, true);
        let (turn, at, name) = (self.game_turn(), self.army_xy(a), self.armies[a].name.clone());
        self.log.msg_at(turn, Some(p), at, || format!("{name} formed."));
        self.player_commission_promotions(p);
        Ok(())
    }

    /// Player `p` dissolves army `a` back into a group: its muster from the pool under way ends
    /// (its picks and progress dropped).
    pub fn army_decommission(&mut self, p: PlayerId, a: ArmyId) -> MusterResult {
        if !self.armies.contains(a) || self.armies[a].owner != p {
            return Err("No such army.".into());
        }
        if !self.armies[a].commissioned {
            return Err("Not an army.".into());
        }
        let (turn, at, name) = (self.game_turn(), self.army_xy(a), self.armies[a].name.clone());
        self.army_commission_set(a, false);
        self.log.msg_at(turn, Some(p), at, || format!("{name} dissolved."));
        Ok(())
    }

    /// Group `a` becomes an army (`on`) or back into a group: its muster under way ends
    /// first, and a default `"Nth Group"` / `"Nth Army"` name updates to match (custom names stay).
    fn army_commission_set(&mut self, a: ArmyId, on: bool) {
        if self.armies[a].commissioned == on {
            return;
        }
        self.army_muster_end(a, if on { "formed into an army" } else { "army dissolved" });
        self.armies[a].commissioned = on;
        let p = self.armies[a].owner;
        if on && Self::is_default_ordinal_name(&self.armies[a].name, "Group") {
            self.armies[a].name = self.next_ordinal_name(p, "Army");
        } else if !on && Self::is_default_ordinal_name(&self.armies[a].name, "Army") {
            self.armies[a].name = self.next_ordinal_name(p, "Group");
        }
        self.tel_commission(p, if on { "given" } else { "ended" });
        self.player_muster_update_levy(p);
        // Its squads follow (squad.rs): the army's one dealt record, or ordinary squads again.
        self.player_squad_sync(p);
    }

    /// Player `p`'s civics changed (`player_set_civics`): `had` whether it held the military
    /// civic before. Gained: its largest land groups of two or more units form armies up to
    /// the cap. Lost: every army is dissolved back into a group. Each with one message.
    pub(crate) fn player_commission_civic_changed(&mut self, p: PlayerId, had: bool) {
        let has = self.player_commission_civic(p).is_some();
        if had == has {
            return;
        }
        let civic = self.commission_civic_name();
        let turn = self.game_turn();
        if has {
            let mut given = 0;
            for a in self.player_commission_candidates(p) {
                if self.army_commission_refusal(a).is_none() {
                    self.army_commission_set(a, true);
                    given += 1;
                }
            }
            self.player_commission_promotions(p);
            if given > 0 {
                let noun = if given == 1 { "army" } else { "armies" };
                self.log.msg(turn, Some(p), || format!("{civic}: {given} {noun} formed."));
            }
        } else {
            let ended = self.player_drop_commissions(p);
            if ended > 0 {
                let noun = if ended == 1 { "army" } else { "armies" };
                self.log.msg(turn, Some(p), || format!("{civic} left: {ended} {noun} dissolved."));
            }
        }
    }

    /// Every commission of player `p` is dropped; returns how many.
    fn player_drop_commissions(&mut self, p: PlayerId) -> i32 {
        let mut ended = 0;
        for a in self.players[p].armies.clone() {
            if self.armies.get(a).is_some_and(|ar| ar.commissioned) {
                self.army_commission_set(a, false);
                ended += 1;
            }
        }
        ended
    }

    /// Player `p`'s turn processing: without the civic it holds no commission (dropped
    /// silently); none is added here.
    pub fn player_commission_turn(&mut self, p: PlayerId) {
        if self.player_commission_civic(p).is_none() {
            self.player_drop_commissions(p);
        }
    }

    // ---------------------------------------------------------------------------------------
    // Automatic promotion (docs/MUSTER.md, section 8)
    // ---------------------------------------------------------------------------------------

    /// Whether unit `u`'s promotions are picked by the rules: its army is commissioned, and it is
    /// not an arcane caster (`UNITCOMBAT_ADEPT`) nor a hero.
    pub fn unit_promotion_is_automatic(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        if !unit.army.is_some_and(|a| self.armies.get(a).is_some_and(|ar| ar.commissioned)) {
            return false;
        }
        if adept_unit_combat(self.d).is_some_and(|adept| self.unit_get_unit_combat_type(u) == Some(adept)) {
            return false;
        }
        !self.unit_is_hero(u)
    }

    /// The soldiers of player `p`'s commissioned armies whose promotions are automatic take their
    /// pending promotions: while promotion-ready (at most 20 times), its controller's choice if
    /// the unit can take it, else the first career choice in the unit's deterministic draft (never a
    /// card promotion, which can do a unit harm: an Evoker loses its heal).
    pub fn player_commission_promotions(&mut self, p: PlayerId) {
        if !self.players[p].armies.iter().any(|&a| self.armies.get(a).is_some_and(|ar| ar.commissioned)) {
            return;
        }
        for u in self.players[p].units.clone() {
            if !self.units.contains(u) || !self.units[u].promotion_ready || !self.unit_promotion_is_automatic(u) {
                continue;
            }
            for _ in 0..20 {
                if !self.units.contains(u) || !self.units[u].promotion_ready {
                    break;
                }
                let chosen = self.controller(p).choose_promotion(self, u).filter(|&pr| self.unit_can_promote(u, Some(pr), None));
                let Some(promotion) = chosen.or_else(|| {
                    if self.unit_uses_training(u) {
                        // (A card promotion its controller leaves is not taken for it.)
                        self.unit_promotion_options(u).into_iter().find(|&pr| self.d.promotions[pr].training.is_some())
                    } else {
                        self.d.promotions.keys().find(|&pr| self.unit_can_promote(u, Some(pr), None))
                    }
                }) else { break };
                self.unit_promote(u, Some(promotion), None);
            }
        }
    }
}
