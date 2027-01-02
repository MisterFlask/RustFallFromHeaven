//! Vassal control, commerce tribute, automatic resource flow, palace mana protection,
//! diplomatic blob rules, and military readiness (docs/VASSALS.md, section 6).
//! The two kinds of vassal, Dominions and Tributaries: `crate::dominion`.
//!
//! A vassal is permanently AI-controlled with no path to victory and conducts no independent
//! diplomacy with third parties (the master and its vassals form one diplomatic blob).
//!
//! The master directs each vassal with two coarse levers:
//! - **Mandate** (`VassalMandate`): `Economy` (trim excess field soldiers),
//!   `Steady` (normal peacetime force), or `Mobilize` (build up to a wartime field force even
//!   during peace). A Tributary pays 10% commerce tribute, but 0% under `Mobilize`.
//! - **War / Raid participation & Waypoint**: whether the vassal conducts offensive operations in
//!   wars of conquest (`vassal_war_offense`, default true) and raids in raid wars
//!   (`vassal_raid_offense`, default false), plus an optional map waypoint (`Assault`, `Defend`,
//!   `Support`, or `Raid`).
//!
//! Spare resources and spare non-palace mana flow automatically from each vassal to its master;
//! palace-provided mana is never tradeable and never flows to a master.

use crate::army::ArmyDomain;
use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// Commerce tribute percent paid by a Tributary that is not on a military buildup (`Economy` or
/// `Steady`). One on `Mobilize` pays 0%; a Dominion pays none (`crate::dominion`).
pub const VASSAL_TRIBUTE_PERCENT: i32 = 10;

/// A vassal's standing economic/military mandate, set by its master.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum VassalMandate {
    /// Trim excess field soldiers to garrisons and focus economy.
    Economy = 0,
    /// Maintain a normal peacetime standing force.
    #[default]
    Steady = 1,
    /// Build up a wartime field force even during peace; a Tributary pays no tribute.
    Mobilize = 2,
}

impl VassalMandate {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Economy),
            1 => Some(Self::Steady),
            2 => Some(Self::Mobilize),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Economy => "Economy",
            Self::Steady => "Steady",
            Self::Mobilize => "Mobilize",
        }
    }

    /// Commerce tribute percent a Tributary pays its master under this mandate.
    pub fn tribute_percent(self) -> i32 {
        match self {
            Self::Economy | Self::Steady => VASSAL_TRIBUTE_PERCENT,
            Self::Mobilize => 0,
        }
    }
}

/// Where a vassal's field armies should operate, set by its master.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum VassalWaypoint {
    /// No specific target: defend home territory or follow normal AI war targets when permitted.
    #[default]
    None,
    /// Assault or siege an enemy city (during a war of conquest when `vassal_war_offense` is on).
    Assault(CityId),
    /// Defend or relieve a friendly or vassal city.
    Defend(CityId),
    /// Shadow and support one of the master's land armies.
    Support(ArmyId),
    /// Raid an enemy city's territory (during a raid war when `vassal_raid_offense` is on).
    Raid(CityId),
}

/// High-level readiness and economic weight of a vassal's military.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VassalReadiness {
    /// Field force is still below its mandate's target and building up.
    Unready,
    /// Field force matches its mandate's target within a sustainable economy.
    Ready,
    /// Military upkeep weighs heavily on the vassal's economy, or excess soldiers remain to trim.
    Overweight,
}

impl VassalReadiness {
    pub fn name(self) -> &'static str {
        match self {
            Self::Unready => "Unready",
            Self::Ready => "Ready",
            Self::Overweight => "Overweight",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Unready => "unready",
            Self::Ready => "ready",
            Self::Overweight => "overweight",
        }
    }
}

/// Snapshot of a vassal's military readiness and economic weight (pure read, shared by UI and AI).
#[derive(Clone, Debug)]
pub struct VassalMilitaryStatus {
    pub field_soldiers: i32,
    pub target_soldiers: i32,
    pub readiness: VassalReadiness,
    pub unit_cost: i32,
    pub gross_commerce: i32,
    pub research_pct: i32,
    pub status_line: String,
    pub calc: Vec<String>,
}

/// Formats an x100 commerce value cleanly (e.g., `840` -> `"8.4"`, `800` -> `"8"`, `-50` -> `"-0.5"`).
pub fn format_x100(v: i32) -> String {
    let sign = if v < 0 { "-" } else { "" };
    let abs = v.abs();
    let whole = abs / 100;
    let tenths = (abs % 100) / 10;
    if tenths == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{tenths}")
    }
}

impl Game {
    // ------------------------------------------------------------------ bloc helpers

    /// Living master team of team `t`, if `t` is a vassal.
    pub fn team_master(&self, t: TeamId) -> Option<TeamId> {
        self.team_ids().find(|&m| m != t && self.team_is_alive(m) && self.teams[t].vassal[m])
    }

    /// Diplomatic bloc leader of team `t`: its living master if it is a vassal, else `t`.
    #[inline]
    pub fn team_bloc_leader(&self, t: TeamId) -> TeamId {
        self.team_master(t).unwrap_or(t)
    }

    /// Whether team `t` has at least one living vassal team.
    pub fn team_has_vassals(&self, t: TeamId) -> bool {
        self.team_ids().any(|v| v != t && self.team_is_alive(v) && self.teams[v].vassal[t])
    }

    /// Whether teams `a` and `b` belong to the same diplomatic bloc (same team, master/vassal, or
    /// sibling vassals of the same master).
    #[inline]
    pub fn team_same_bloc(&self, a: TeamId, b: TeamId) -> bool {
        self.team_bloc_leader(a) == self.team_bloc_leader(b)
    }

    /// First living player on team `t`.
    pub fn team_leader_player(&self, t: TeamId) -> Option<PlayerId> {
        self.player_ids().find(|&p| self.players[p].alive && self.players[p].team == t)
    }

    /// Living master player (leader of the master team) of vassal player `p`, if any.
    pub fn player_master(&self, p: PlayerId) -> Option<PlayerId> {
        let master_team = self.team_master(self.players[p].team)?;
        self.team_leader_player(master_team)
    }

    /// Living vassal players of `p`'s team, in player id order. Empty if `p` is itself a vassal.
    pub fn player_vassals(&self, p: PlayerId) -> Vec<PlayerId> {
        let t = self.players[p].team;
        if self.team_is_a_vassal(t) {
            return Vec::new();
        }
        self.player_ids()
            .filter(|&v| {
                let vt = self.players[v].team;
                v != p && vt != t && self.players[v].alive && self.teams[vt].vassal[t]
            })
            .collect()
    }

    /// Whether `master` is a living master of living vassal `vassal`.
    pub fn player_is_master_of(&self, master: PlayerId, vassal: PlayerId) -> bool {
        if !self.players[master].alive || !self.players[vassal].alive {
            return false;
        }
        let mt = self.players[master].team;
        let vt = self.players[vassal].team;
        vt != mt && self.teams[vt].vassal[mt]
    }

    // ------------------------------------------------------------------ palace mana

    /// Whether `bonus` is a mana sphere (`BONUSCLASS_MANA`).
    pub fn bonus_is_mana(&self, bonus: BonusType) -> bool {
        let Some(cls) = self.d.bonuses[bonus].bonus_class_type else { return false };
        self.d.ty::<BonusClassType>("BONUSCLASS_MANA") == Some(cls)
    }

    /// Whether `bonus` is raw mana (`BONUSCLASS_RAWMANA`).
    pub fn bonus_is_raw_mana(&self, bonus: BonusType) -> bool {
        let Some(cls) = self.d.bonuses[bonus].bonus_class_type else { return false };
        self.d.ty::<BonusClassType>("BONUSCLASS_RAWMANA") == Some(cls)
    }

    /// Copies of mana sphere `bonus` supplied to player `p` by active palace (`capital`) buildings.
    /// Palace mana is tied to civilization identity: it is never tradeable and never flows to a
    /// master.
    pub fn player_palace_mana_bonuses(&self, p: PlayerId, bonus: BonusType) -> i32 {
        if !self.bonus_is_mana(bonus) {
            return 0;
        }
        let mut total = 0;
        for &c in &self.players[p].cities {
            if !self.cities.contains(c) {
                continue;
            }
            for b in self.d.buildings.keys() {
                let info = &self.d.buildings[b];
                if !info.capital || self.city_num_active_building(c, b) <= 0 {
                    continue;
                }
                let n = self.num_free_bonuses(b);
                if n <= 0 {
                    continue;
                }
                if info.free_bonus == Some(bonus) {
                    total += n;
                }
                if info.free_bonus2 == Some(bonus) {
                    total += n;
                }
                if info.free_bonus3 == Some(bonus) {
                    total += n;
                }
            }
        }
        total
    }

    // ------------------------------------------------------------------ automatic resource flow

    /// Reconciles automatic spare resource and spare non-palace mana flow from every living vassal
    /// to its master (`Player::vassal_bonus_to` and `Player::vassal_bonus_sent`).
    ///
    /// Safe to call at any time (plot-group updates, vassalage changes, turn boundaries, player
    /// death): uses `player_change_bonus_export` / `player_change_bonus_import` deltas so it never
    /// interferes with trade deals or caravan cargo.
    pub fn vassals_sync_resources(&mut self) {
        let n_bonuses = self.d.bonuses.len();
        let raw_mana_cls = self.d.ty::<BonusClassType>("BONUSCLASS_RAWMANA");

        for v in self.player_ids() {
            let desired_master = if self.players[v].alive
                && self.team_is_a_vassal(self.players[v].team)
                && self.player_get_capital_city(v).is_some()
            {
                self.player_master(v).filter(|&m| self.players[m].alive && self.player_get_capital_city(m).is_some())
            } else {
                None
            };

            let old_master = self.players[v].vassal_bonus_to;
            if old_master != desired_master {
                if let Some(om) = old_master {
                    for bi in 0..n_bonuses {
                        let b = BonusType::from_usize(bi);
                        let sent = self.players[v].vassal_bonus_sent[b];
                        if sent != 0 {
                            self.players[v].vassal_bonus_sent[b] = 0;
                            self.player_change_bonus_export(v, b, -sent);
                            self.player_change_bonus_import(om, b, -sent);
                        }
                    }
                }
                self.players[v].vassal_bonus_to = desired_master;
            }

            let Some(m) = desired_master else {
                continue;
            };
            let vt = self.players[v].team;
            let mt = self.players[m].team;

            for bi in 0..n_bonuses {
                let b = BonusType::from_usize(bi);
                let prev = self.players[v].vassal_bonus_sent[b];
                let desired = if self.d.bonuses[b].bonus_class_type == raw_mana_cls
                    || self.team_is_bonus_obsolete(vt, b)
                    || self.team_is_bonus_obsolete(mt, b)
                {
                    0
                } else {
                    // Available before our own automatic vassal export, excluding imports.
                    let own_total = self.player_get_num_available_bonuses(v, b) + prev - self.players[v].bonus_import[b];
                    let palace_mana = self.player_palace_mana_bonuses(v, b);
                    let non_palace = (own_total - palace_mana).max(0);
                    // Keep 1 copy for the vassal; pass every spare non-palace copy to the master.
                    (own_total - 1).max(0).min(non_palace)
                };
                let delta = desired - prev;
                if delta != 0 {
                    self.players[v].vassal_bonus_sent[b] = desired;
                    self.player_change_bonus_export(v, b, delta);
                    self.player_change_bonus_import(m, b, delta);
                }
            }
        }
    }

    /// Bonuses currently flowing automatically from vassal `v` to its master.
    pub fn player_vassal_resources_sent(&self, v: PlayerId) -> Vec<(BonusType, i32)> {
        self.d
            .bonuses
            .keys()
            .filter_map(|b| {
                let n = self.players[v].vassal_bonus_sent[b];
                (n > 0).then_some((b, n))
            })
            .collect()
    }

    /// Aggregated bonuses currently flowing automatically from all living vassals to master `m`.
    pub fn player_vassal_resources_received(&self, m: PlayerId) -> Vec<(BonusType, i32)> {
        let mut counts = IdxVec::from_elem(0, self.d.bonuses.len());
        for v in self.player_ids() {
            if self.players[v].vassal_bonus_to == Some(m) {
                for b in self.d.bonuses.keys() {
                    counts[b] += self.players[v].vassal_bonus_sent[b];
                }
            }
        }
        self.d
            .bonuses
            .keys()
            .filter_map(|b| (counts[b] > 0).then_some((b, counts[b])))
            .collect()
    }

    // ------------------------------------------------------------------ commerce tribute

    /// Commerce tribute percent paid by player `v` to its master (`10` under Economy/Steady, `0`
    /// under Mobilize, for a Dominion, or when not a living vassal).
    pub fn player_vassal_tribute_percent(&self, v: PlayerId) -> i32 {
        if !self.players[v].alive || self.players[v].disable_research > 0 {
            return 0;
        }
        let t = self.players[v].team;
        if !self.team_is_a_vassal(t) || self.player_is_dominion(v) {
            return 0;
        }
        self.teams[t].vassal_mandate.tribute_percent()
    }

    /// Commerce (x100) of type `commerce` (`GOLD` or `RESEARCH`) deducted from vassal `v` as
    /// tribute to its master.
    pub fn player_vassal_tribute_out_x100(&self, v: PlayerId, commerce: CommerceType) -> i32 {
        if commerce != CommerceType::COMMERCE_GOLD && commerce != CommerceType::COMMERCE_RESEARCH {
            return 0;
        }
        let pct = self.player_vassal_tribute_percent(v);
        if pct <= 0 {
            return 0;
        }
        let raw = self.players[v].commerce_rate[commerce.idx()].max(0);
        (raw * pct) / 100
    }

    /// Total commerce (x100) paid by vassal `v` to its master per turn (gold + research parts).
    pub fn player_vassal_tribute_total_sent_x100(&self, v: PlayerId) -> i32 {
        self.player_vassal_tribute_out_x100(v, CommerceType::COMMERCE_GOLD)
            + self.player_vassal_tribute_out_x100(v, CommerceType::COMMERCE_RESEARCH)
    }

    /// Total commerce (x100) received by master `m` from all living vassals per turn.
    pub fn player_vassal_tribute_total_received_x100(&self, m: PlayerId) -> i32 {
        if !self.players[m].alive || self.players[m].disable_research > 0 {
            return 0;
        }
        let mt = self.players[m].team;
        if self.team_is_a_vassal(mt) || self.team_leader_player(mt) != Some(m) {
            return 0;
        }
        self.player_ids()
            .filter(|&v| {
                let vt = self.players[v].team;
                v != m && vt != mt && self.players[v].alive && self.teams[vt].vassal[mt]
            })
            .map(|v| self.player_vassal_tribute_total_sent_x100(v))
            .sum()
    }

    /// Commerce (x100) of type `commerce` (`GOLD` or `RESEARCH`) received by master `m` from its
    /// vassals, split at empire level by `m`'s research slider (with the remainder to gold so no
    /// tribute is lost to non-empire commerce types).
    pub fn player_vassal_tribute_in_x100(&self, m: PlayerId, commerce: CommerceType) -> i32 {
        if commerce != CommerceType::COMMERCE_GOLD && commerce != CommerceType::COMMERCE_RESEARCH {
            return 0;
        }
        let total = self.player_vassal_tribute_total_received_x100(m);
        if total <= 0 {
            return 0;
        }
        let res_pct = self.players[m].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()].clamp(0, 100);
        let res = (total * res_pct) / 100;
        if commerce == CommerceType::COMMERCE_RESEARCH {
            res
        } else {
            total - res
        }
    }

    /// Tooltip calculation lines for Tributary `v`'s tribute payment.
    pub fn player_vassal_single_tribute_calc(&self, v: PlayerId) -> Vec<String> {
        let vt = self.players[v].team;
        let mandate = self.teams[vt].vassal_mandate;
        let pct = mandate.tribute_percent();
        let gross_x100 = self.players[v].commerce_rate[CommerceType::COMMERCE_GOLD.idx()].max(0)
            + self.players[v].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()].max(0);
        let sent_x100 = self.player_vassal_tribute_total_sent_x100(v);
        if pct == 0 {
            vec![
                format!("Mandate: {} (0% commerce tribute).", mandate.name()),
                format!("Vassal commerce: {} per turn (kept for military buildup).", format_x100(gross_x100)),
            ]
        } else {
            vec![
                format!("Mandate: {} ({pct}% commerce tribute).", mandate.name()),
                format!("Tribute: {} × {pct}% = {} commerce per turn.", format_x100(gross_x100), format_x100(sent_x100)),
            ]
        }
    }

    /// Tooltip calculation lines for master `m`'s total commerce tribute from its Tributaries.
    pub fn player_vassal_tribute_calc(&self, m: PlayerId) -> Vec<String> {
        let vassals: Vec<PlayerId> = self.player_vassals(m).into_iter().filter(|&v| !self.player_is_dominion(v)).collect();
        if vassals.is_empty() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        for v in vassals {
            let name = self.player_get_name(v);
            let mandate = self.teams[self.players[v].team].vassal_mandate;
            let pct = mandate.tribute_percent();
            let sent = self.player_vassal_tribute_total_sent_x100(v);
            lines.push(format!("{name} ({}, {pct}%): +{} commerce per turn.", mandate.name(), format_x100(sent)));
        }
        let total = self.player_vassal_tribute_total_received_x100(m);
        let res_pct = self.players[m].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()].clamp(0, 100);
        let gold_pct = 100 - res_pct;
        let res = self.player_vassal_tribute_in_x100(m, CommerceType::COMMERCE_RESEARCH);
        let gold = self.player_vassal_tribute_in_x100(m, CommerceType::COMMERCE_GOLD);
        lines.push(format!(
            "Total: +{} commerce per turn ({res_pct}% research: +{}, {gold_pct}% gold: +{}).",
            format_x100(total),
            format_x100(res),
            format_x100(gold),
        ));
        lines
    }

    // ------------------------------------------------------------------ master commands

    /// Sets vassal `vassal`'s standing mandate (never refused by the vassal).
    pub fn player_set_vassal_mandate(&mut self, master: PlayerId, vassal: PlayerId, mandate: VassalMandate) -> Result<(), &'static str> {
        if !self.player_is_master_of(master, vassal) {
            return Err("That civilization is not your vassal.");
        }
        let vt = self.players[vassal].team;
        self.teams[vt].vassal_mandate = mandate;
        Ok(())
    }

    /// Sets whether vassal `vassal` conducts offensive operations in wars of conquest.
    pub fn player_set_vassal_war_offense(&mut self, master: PlayerId, vassal: PlayerId, allow: bool) -> Result<(), &'static str> {
        if !self.player_is_master_of(master, vassal) {
            return Err("That civilization is not your vassal.");
        }
        let vt = self.players[vassal].team;
        self.teams[vt].vassal_war_offense = allow;
        Ok(())
    }

    /// Sets whether vassal `vassal` conducts offensive raids in raid wars.
    pub fn player_set_vassal_raid_offense(&mut self, master: PlayerId, vassal: PlayerId, allow: bool) -> Result<(), &'static str> {
        if !self.player_is_master_of(master, vassal) {
            return Err("That civilization is not your vassal.");
        }
        let vt = self.players[vassal].team;
        self.teams[vt].vassal_raid_offense = allow;
        Ok(())
    }

    /// Validates waypoint `wp` for `vassal` under `master`.
    pub fn player_vassal_waypoint_refusal(&self, master: PlayerId, vassal: PlayerId, wp: VassalWaypoint) -> Option<&'static str> {
        if !self.player_is_master_of(master, vassal) {
            return Some("That civilization is not your vassal.");
        }
        let mt = self.players[master].team;
        match wp {
            VassalWaypoint::None => None,
            VassalWaypoint::Assault(c) | VassalWaypoint::Raid(c) => {
                if !self.cities.contains(c) {
                    return Some("That city no longer exists.");
                }
                let owner_team = self.players[self.cities[c].owner].team;
                if self.team_same_bloc(mt, owner_team) {
                    return Some("Cannot target a city in your own bloc.");
                }
                None
            }
            VassalWaypoint::Defend(c) => {
                if !self.cities.contains(c) {
                    return Some("That city no longer exists.");
                }
                let owner_team = self.players[self.cities[c].owner].team;
                if !self.team_same_bloc(mt, owner_team) {
                    return Some("Can only defend a city in your own bloc.");
                }
                None
            }
            VassalWaypoint::Support(a) => {
                if !self.armies.contains(a) || self.armies[a].disband_to.is_some() {
                    return Some("That group no longer exists.");
                }
                if self.armies[a].owner != master {
                    return Some("Can only support one of your own groups.");
                }
                if self.armies[a].domain != ArmyDomain::Land {
                    return Some("Cannot support a fleet.");
                }
                None
            }
        }
    }

    /// Sets vassal `vassal`'s map waypoint.
    pub fn player_set_vassal_waypoint(&mut self, master: PlayerId, vassal: PlayerId, wp: VassalWaypoint) -> Result<(), &'static str> {
        if let Some(why) = self.player_vassal_waypoint_refusal(master, vassal, wp) {
            return Err(why);
        }
        let vt = self.players[vassal].team;
        self.teams[vt].vassal_waypoint = wp;
        Ok(())
    }

    /// Clears any vassal waypoint whose target no longer exists or is no longer valid for its kind.
    pub fn vassals_clean_waypoints(&mut self) {
        for t in self.team_ids() {
            let wp = self.teams[t].vassal_waypoint;
            if wp == VassalWaypoint::None {
                continue;
            }
            let Some(mt) = self.team_master(t) else {
                self.teams[t].vassal_waypoint = VassalWaypoint::None;
                continue;
            };
            let valid = match wp {
                VassalWaypoint::None => true,
                VassalWaypoint::Assault(c) | VassalWaypoint::Raid(c) => {
                    self.cities.contains(c) && !self.team_same_bloc(mt, self.players[self.cities[c].owner].team)
                }
                VassalWaypoint::Defend(c) => {
                    self.cities.contains(c) && self.team_same_bloc(mt, self.players[self.cities[c].owner].team)
                }
                VassalWaypoint::Support(a) => {
                    self.armies.contains(a)
                        && self.armies[a].disband_to.is_none()
                        && self.players[self.armies[a].owner].team == mt
                        && self.armies[a].domain == ArmyDomain::Land
                }
            };
            if !valid {
                self.teams[t].vassal_waypoint = VassalWaypoint::None;
            }
        }
    }

    /// Why `master` cannot transfer `city` to `vassal`, or `None` when allowed.
    pub fn player_transfer_city_to_vassal_refusal(&self, master: PlayerId, vassal: PlayerId, city: CityId) -> Option<&'static str> {
        if !self.player_is_master_of(master, vassal) {
            return Some("That civilization is not your vassal.");
        }
        if !self.cities.contains(city) || self.cities[city].owner != master {
            return Some("That city is not yours.");
        }
        if self.player_get_capital_city(master) == Some(city) {
            return Some("The capital cannot be given.");
        }
        if self.city_raze_protected(city) {
            return Some("Carcosa cannot be given away.");
        }
        if self.player_barred_from_lifeboat(vassal, city) {
            return Some(crate::armageddon::LIFEBOAT_BY_CONQUEST);
        }
        None
    }

    /// Transfers non-capital `city` of `master` intact to its living `vassal`. Master's units stay
    /// the master's; city culture passes to the vassal.
    pub fn player_transfer_city_to_vassal(&mut self, master: PlayerId, vassal: PlayerId, city: CityId) -> Result<(), &'static str> {
        if let Some(why) = self.player_transfer_city_to_vassal_refusal(master, vassal, city) {
            return Err(why);
        }
        let name = self.d.text.name(&self.cities[city].name).to_string();
        let at = (self.cities[city].x, self.cities[city].y);
        self.city_pass_intact(master, vassal, city, master);
        self.vassals_sync_resources();
        self.vassals_clean_waypoints();
        let turn = self.game_turn();
        let vname = self.player_get_name(vassal);
        let vciv = self.player_get_civilization_short_description(vassal);
        self.log.msg_at(turn, Some(master), at, || format!("{name} passes to {vname} of the {vciv}, your vassal."));
        Ok(())
    }

    // ------------------------------------------------------------------ military readiness

    /// Target number of field soldiers (beyond city garrison squads) for vassal `v` under its
    /// current mandate.
    pub fn player_vassal_field_target(&self, v: PlayerId) -> i32 {
        let n_cities = self.players[v].cities.len() as i32;
        if n_cities <= 0 {
            return 0;
        }
        let mandate = self.teams[self.players[v].team].vassal_mandate;
        let mil_flavor = match (self.players[v].personality_type, self.d.ty::<FlavorType>("FLAVOR_MILITARY")) {
            (Some(l), Some(f)) => self.d.leader_heads[l].flavor_value[f],
            _ => 0,
        };
        let steady = (n_cities * (2 + mil_flavor / 5) / 2 + 1).max(2);
        match mandate {
            VassalMandate::Economy => 0,
            VassalMandate::Steady => steady,
            VassalMandate::Mobilize => (steady * 2).max(n_cities * 2 + 2),
        }
    }

    /// Current number of field soldiers (soldiers beyond the free city garrison squad per city).
    pub fn player_vassal_field_soldiers(&self, v: PlayerId) -> i32 {
        let tally = self.player_soldier_tally(v);
        (tally.soldiers - tally.garrison_free).max(0)
    }

    /// Full military readiness and economic weight readout for vassal `v`.
    pub fn player_vassal_military_status(&self, v: PlayerId) -> VassalMilitaryStatus {
        let vt = self.players[v].team;
        let mandate = self.teams[vt].vassal_mandate;
        let paid_soldiers = self.player_vassal_field_soldiers(v);
        let target_soldiers = self.player_vassal_field_target(v);
        // Soldiers without upkeep are no part of its army's cost, but they fight.
        let field_soldiers = paid_soldiers + self.players[v].units.iter().filter(|&&u| self.unit_is_army_unit(u) && self.unit_has_no_upkeep(u) && self.unit_garrison_city(u).is_none()).count() as i32;

        let inflation = self.player_calculate_inflation_rate(v).max(0);
        let raw_unit_cost = self.player_calculate_unit_cost(v) + self.player_calculate_unit_supply(v);
        let unit_cost = raw_unit_cost * (100 + inflation) / 100;
        let gross_commerce = self.player_get_commerce_rate(v, CommerceType::COMMERCE_GOLD)
            + self.player_get_commerce_rate(v, CommerceType::COMMERCE_RESEARCH);
        let total_costs = self.player_calculate_inflated_costs(v);
        // Sustainable research share (%) before gold deals, bounded 0..100.
        let research_pct = if gross_commerce > 0 {
            (((gross_commerce - total_costs) * 100) / gross_commerce).clamp(0, 100)
        } else {
            0
        };

        let unit_share_pct = if gross_commerce > 0 { (unit_cost * 100) / gross_commerce } else { 0 };
        let overweight_by_budget = paid_soldiers > 0 && (unit_share_pct >= 35 || (research_pct < 35 && unit_cost >= 6));
        let overweight_by_mandate = match mandate {
            VassalMandate::Economy => paid_soldiers > 2,
            VassalMandate::Steady => paid_soldiers > target_soldiers + 4 && unit_cost > 0,
            VassalMandate::Mobilize => false,
        };

        let readiness = if overweight_by_budget || overweight_by_mandate {
            VassalReadiness::Overweight
        } else if mandate != VassalMandate::Economy && field_soldiers * 4 < target_soldiers * 3 && field_soldiers + 1 < target_soldiers {
            VassalReadiness::Unready
        } else {
            VassalReadiness::Ready
        };

        // Largest land army summary for the 1-line status.
        let largest_army = self.players[v]
            .armies
            .iter()
            .copied()
            .filter(|&a| self.armies.contains(a) && self.armies[a].domain == ArmyDomain::Land)
            .map(|a| (self.army_units(a).len() as i32, a))
            .max_by_key(|&(n, a)| (n, std::cmp::Reverse(a)));

        let status_line = match readiness {
            VassalReadiness::Overweight if mandate == VassalMandate::Economy => {
                format!("Trimming excess field units ({paid_soldiers} field soldiers).")
            }
            VassalReadiness::Overweight => {
                format!("Heavy military upkeep ({unit_cost} gold per turn; {unit_share_pct}% of commerce). Ready to fight or stand down.")
            }
            VassalReadiness::Unready => {
                format!("Building up ({field_soldiers} of {target_soldiers} field soldiers).")
            }
            VassalReadiness::Ready => {
                if let Some((n, a)) = largest_army.filter(|&(n, _)| n > 0) {
                    let loc = self.army_plot(a).and_then(|q| self.nearest_city_label(q));
                    match loc {
                        Some(where_str) => format!("Main group: {n} units {where_str}."),
                        None => format!("Main group: {n} units on the map."),
                    }
                } else if mandate == VassalMandate::Economy {
                    "Garrisons only; focused on economy.".to_string()
                } else {
                    format!("Steady ({field_soldiers} field soldiers).")
                }
            }
        };

        let mut calc = vec![
            format!("Mandate: {}. Field soldiers: {field_soldiers} (target: {target_soldiers}).", mandate.name()),
            format!("Unit upkeep: {unit_cost} gold per turn ({unit_share_pct}% of {gross_commerce} commerce)."),
            format!("Sustainable research share: {research_pct}%."),
        ];
        match readiness {
            VassalReadiness::Overweight if mandate == VassalMandate::Economy => {
                calc.push("Overweight: Economy mandate targets 0 field soldiers; excess units will be trimmed at peace.".to_string());
            }
            VassalReadiness::Overweight => {
                calc.push("Overweight: unit upkeep is heavy for this economy (fight now or switch to Steady/Economy).".to_string());
            }
            VassalReadiness::Unready => {
                calc.push("Unready: below 75% of target field strength; still training.".to_string());
            }
            VassalReadiness::Ready => {
                calc.push("Ready: force matches mandate within a sustainable economy.".to_string());
            }
        }

        VassalMilitaryStatus {
            field_soldiers,
            target_soldiers,
            readiness,
            unit_cost,
            gross_commerce,
            research_pct,
            status_line,
            calc,
        }
    }

    /// Short human-readable location label for plot `q` (`in Vallus` / `near Vallus`), no tile
    /// coordinates.
    fn nearest_city_label(&self, q: PlotIdx) -> Option<String> {
        if let Some(c) = self.map.plots[q].plot_city {
            if self.cities.contains(c) {
                return Some(format!("in {}", self.d.text.name(&self.cities[c].name)));
            }
        }
        let (x, y) = self.map.xy(q);
        let best = self
            .cities
            .ids()
            .into_iter()
            .map(|c| {
                let d = self.plot_distance(x, y, self.cities[c].x, self.cities[c].y);
                (d, c)
            })
            .min_by_key(|&(d, c)| (d, c));
        best.filter(|&(d, _)| d <= 8).map(|(_, c)| format!("near {}", self.d.text.name(&self.cities[c].name)))
    }
}
