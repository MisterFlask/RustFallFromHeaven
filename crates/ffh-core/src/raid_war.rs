//! The raid war (docs/RAIDS.md, section 13; the owner's design, 2026-11-28): a limited war. A
//! raid war is a war with a flag: `Team::at_war` is true both ways and everything that reads it
//! behaves as in a war, except
//!
//! - no city of the other side is attacked, bombarded, struck from range, besieged or entered
//!   (`unit_can_move_into`, `unit_attack`, `unit_air_strike_target`, `city_is_bombardable`,
//!   `unit_is_besieger`, `city_investment_besiegers`; no city changes hands);
//! - at most `RAID_WAR_SQUADS` squads of each side stand on the other side's land at the end of
//!   one of its players' turns; more makes it a war declared by that side;
//! - pillage is refused on the other side's land;
//! - no war weariness accrues;
//! - it ends by peace, or by itself after `RAID_WAR_QUIET_TURNS` quiet turns, with a truce of
//!   `RAID_WAR_TRUCE_TURNS`.
//!
//! The rules keep refusing these orders while it is a raid war (the AI reads the refusals). For a
//! player's order the client asks instead (docs/RAIDS.md, 13.14): `unit_pillage_asks_war` and
//! `unit_bombard_asks_war` say when the raid war alone refuses a pillage or a bombard, and on
//! whom a declaration of war would let it go through; the move or attack onto a city asks the
//! same way (`plot_raid_war_city`).
//!
//! The state is `Team::raid_war` (which side) and `Team::raid_quiet` (the quiet turns), both
//! kept the same on the two teams. Declaring is `team_declare_raid` (the cascade keeps the kind);
//! `team_declare_war` on a raid war escalates it (`team_diplomacy.rs`).

use std::collections::BTreeMap;

use crate::game::Game;
use crate::ids::*;
use crate::team::diplomacy::WarRefusal;

/// The side of a raid war a team is on with another (`Team::raid_war`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum RaidSide {
    /// No raid war: a war is a war of conquest, or there is none.
    #[default]
    None,
    /// The side that declared it.
    Raider,
    /// The side it was declared on.
    Raided,
}

impl RaidSide {
    /// The other team's side.
    pub fn other(self) -> RaidSide {
        match self {
            RaidSide::None => RaidSide::None,
            RaidSide::Raider => RaidSide::Raided,
            RaidSide::Raided => RaidSide::Raider,
        }
    }
}

/// The kind of war between two teams ([`Game::team_war_kind`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WarKind {
    Peace,
    /// A war of conquest.
    War,
    /// A raid war.
    Raid,
}

impl WarKind {
    pub fn name(self) -> &'static str {
        match self {
            WarKind::Peace => "peace",
            WarKind::War => "war",
            WarKind::Raid => "raid",
        }
    }
}

/// How a raid war ended (telemetry `raid_war_end`, docs/TELEMETRY.md).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RaidWarEnd {
    /// A peace treaty (`team_make_peace`): a deal, a vote, a card, a vassal's master's peace.
    Peace,
    /// `RAID_WAR_QUIET_TURNS` turns with no squad of either side on the other's land.
    Quiet,
    /// A side had more than `RAID_WAR_SQUADS` squads on the other's land at a turn's end.
    Cap,
    /// A declaration of war (`team_declare_war`) on the raid war, or one its cascade brought in.
    Declared,
    /// A side was eliminated.
    Eliminated,
}

impl RaidWarEnd {
    pub fn name(self) -> &'static str {
        match self {
            RaidWarEnd::Peace => "peace",
            RaidWarEnd::Quiet => "quiet",
            RaidWarEnd::Cap => "cap",
            RaidWarEnd::Declared => "declared",
            RaidWarEnd::Eliminated => "eliminated",
        }
    }
}

/// The refusal of an attack, an engagement, a bombardment or a ranged strike on a city of the
/// other side of a raid war.
pub const RAID_NO_CITY: &str = "A raid attacks no city.";
/// The refusal of a pillage on the other side's land in a raid war.
pub const RAID_NO_PILLAGE: &str = "A raid pillages nothing.";

impl Game {
    /// The kind of war between teams `t` and `other`: peace, a war of conquest, or a raid war.
    pub fn team_war_kind(&self, t: TeamId, other: TeamId) -> WarKind {
        if t == other || !self.teams[t].at_war[other] {
            WarKind::Peace
        } else if self.teams[t].raid_war[other] != RaidSide::None {
            WarKind::Raid
        } else {
            WarKind::War
        }
    }

    /// Whether teams `t` and `other` are in a raid war.
    pub fn team_in_raid_war(&self, t: TeamId, other: TeamId) -> bool {
        t != other && self.teams[t].raid_war[other] != RaidSide::None
    }

    /// Whether teams `t` and `other` are at war, a raid war left out (a war of conquest).
    pub fn team_at_full_war(&self, t: TeamId, other: TeamId) -> bool {
        self.team_war_kind(t, other) == WarKind::War
    }

    /// The side of its raid war with `other` team `t` is on (`RaidSide::None`: none).
    pub fn team_raid_side(&self, t: TeamId, other: TeamId) -> RaidSide {
        if t == other {
            RaidSide::None
        } else {
            self.teams[t].raid_war[other]
        }
    }

    /// The city on `plot` whose owner's team is in a raid war with team `team`, if there is one:
    /// a city no unit of `team` attacks, bombards, strikes from range, besieges or enters.
    pub fn plot_raid_war_city(&self, plot: PlotIdx, team: TeamId) -> Option<CityId> {
        let c = self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c))?;
        self.team_in_raid_war(team, self.city_team(c)).then_some(c)
    }

    /// Whether unit `u`'s owner is in a raid war with
    /// the owner of the city on `plot` (docs/RAIDS.md, section 13: the city is not attacked,
    /// entered, bombarded, struck from range or besieged by it).
    pub fn unit_raid_war_city_at(&self, u: UnitId, plot: PlotIdx) -> bool {
        let team = self.players[self.units[u].owner].team;
        self.plot_raid_war_city(plot, team).is_some()
    }

    /// Why unit `u` may not attack or engage `plot`, bombard it or strike it from range for the
    /// raid war: `Some(RAID_NO_CITY)` when it holds a city of the other side of a raid war.
    pub fn unit_raid_war_attack_refusal(&self, u: UnitId, plot: PlotIdx) -> Option<&'static str> {
        self.unit_raid_war_city_at(u, plot).then_some(RAID_NO_CITY)
    }

    /// Why unit `u` may not pillage `plot` for the raid war: `Some(RAID_NO_PILLAGE)` when the plot
    /// is owned by a player whose team is in a raid war with `u`'s owner's.
    pub fn unit_raid_war_pillage_refusal(&self, u: UnitId, plot: PlotIdx) -> Option<&'static str> {
        let team = self.players[self.units[u].owner].team;
        let owner = self.map.plots[plot].owner?;
        self.team_in_raid_war(team, self.players[owner].team).then_some(RAID_NO_PILLAGE)
    }

    /// Why team `t` cannot declare a raid war on `other`: the declaration gate
    /// ([`Game::team_declare_war_refusal`]), and `WarRefusal::AtWar` when the two are at war
    /// already, in either kind.
    pub fn team_declare_raid_refusal(&self, t: TeamId, other: TeamId) -> Option<WarRefusal> {
        if t != other && self.teams[t].at_war[other] {
            return Some(WarRefusal::AtWar);
        }
        self.team_declare_war_refusal(t, other)
    }

    /// Whether team `t` can declare a raid war on `other` ([`Game::team_declare_raid_refusal`]).
    pub fn team_can_declare_raid(&self, t: TeamId, other: TeamId) -> bool {
        self.team_declare_raid_refusal(t, other).is_none()
    }

    /// Team `t` declares a raid war on `other`: everything `team_declare_war` does, under the raid
    /// flag, `t` the raider. The teams the declaration drags in (the target's defensive-pact
    /// partners, both sides' vassals and masters) enter as raid wars too. A no-op when the two
    /// are at war already (callers test [`Game::team_can_declare_raid`] first).
    pub fn team_declare_raid(&mut self, t: TeamId, other: TeamId, new_diplo: bool) {
        self.team_declare_war_as(t, other, new_diplo, None, WarKind::Raid, RaidWarEnd::Declared);
    }

    /// Sets the raid war state of the pair (`side` for `t`, its other side for `other`; `None`
    /// clears it), the quiet counter back to 0.
    pub(crate) fn team_set_raid_side(&mut self, t: TeamId, other: TeamId, side: RaidSide) {
        self.teams[t].raid_war[other] = side;
        self.teams[other].raid_war[t] = side.other();
        self.teams[t].raid_quiet[other] = 0;
        self.teams[other].raid_quiet[t] = 0;
    }

    /// The squads of team `t`'s players standing on land plots owned by a player of team
    /// `other` (docs/RAIDS.md, section 13.5: the cap). On each such plot, each player's units that
    /// stand in squads count `ENGAGEMENT_SQUAD_PLACES` (5) to a squad, `ceil(n / 5)`, whatever
    /// armies or groups they are in, summed over the plots and the team's players. Civilians stand
    /// in no squad; ships and their cargo do not count (land plots only, no carried unit).
    pub fn team_raid_squads_abroad(&self, t: TeamId, other: TeamId) -> i32 {
        if t == other {
            return 0;
        }
        let mut on: BTreeMap<(PlayerId, PlotIdx), i32> = BTreeMap::new();
        for p in self.player_ids() {
            if !self.players[p].alive || self.players[p].team != t {
                continue;
            }
            for &u in &self.players[p].units {
                // (A Caravan is a civilian here, though it may fight: docs/TRADE.md.)
                if !self.units.contains(u) || !self.unit_in_squads(u) || self.unit_is_caravan(u) {
                    continue;
                }
                let Some(plot) = self.unit_plot_opt(u) else { continue };
                let Some(owner) = self.map.plots[plot].owner else { continue };
                if self.players[owner].team == other && !self.plot_is_water(plot) {
                    // A commissioned army's unit counts its places (docs/MUSTER.md, section 7).
                    let n = if self.units[u].army.is_some_and(|a| self.army_squads_dealt(a)) { self.unit_squad_places(u) } else { 1 };
                    *on.entry((p, plot)).or_insert(0) += n;
                }
            }
        }
        on.iter()
            .map(|(&(p, _), &n)| {
                let places = self.player_squad_places(p).max(1);
                (n + places - 1) / places
            })
            .sum()
    }

    /// Squads of team `t`'s whole diplomatic bloc (its bloc leader and all living vassals)
    /// standing on land owned by any team in `other`'s diplomatic bloc.
    pub fn team_bloc_raid_squads_abroad(&self, t: TeamId, other: TeamId) -> i32 {
        let us = self.team_bloc_leader(t);
        let them = self.team_bloc_leader(other);
        if us == them {
            return 0;
        }
        let our_teams: Vec<TeamId> = self.team_ids().filter(|&o| o == us || (self.team_is_alive(o) && self.teams[o].vassal[us])).collect();
        let their_teams: Vec<TeamId> = self.team_ids().filter(|&o| o == them || (self.team_is_alive(o) && self.teams[o].vassal[them])).collect();
        let mut total = 0;
        for &a in &our_teams {
            for &b in &their_teams {
                total += self.team_raid_squads_abroad(a, b);
            }
        }
        total
    }

    /// The squads team `t`'s bloc may have on a raid enemy's land at the end of a turn before the
    /// raid war becomes a war: `RAID_WAR_SQUADS`, and the most a trait of a player of the bloc's
    /// leading team adds (Raiders: 2).
    pub fn team_raid_war_squads(&self, t: TeamId) -> i32 {
        let t = self.team_bloc_leader(t);
        let more = |p: PlayerId| self.d.traits.keys().filter(|&x| self.players[p].traits[x]).map(|x| self.d.traits[x].raid_war_squads).sum::<i32>();
        let players = self.player_ids().filter(|&p| self.players[p].alive && self.players[p].team == t);
        self.d.defines.raid_war_squads + players.map(more).max().unwrap_or(0)
    }

    /// The teams whose raid war with player `p`'s team ending `p`'s turn now would turn into a
    /// war: more than [`Game::team_raid_war_squads`] of its bloc's squads stand on the enemy bloc's land (for
    /// an end-turn question). Vassals never escalate raid wars on their own; only the bloc leader
    /// checks and escalates against non-vassal rival bloc leaders. Each with that count.
    pub fn player_raid_wars_over_cap(&self, p: PlayerId) -> Vec<(TeamId, i32)> {
        let t = self.players[p].team;
        if self.team_is_a_vassal(t) {
            return Vec::new();
        }
        let cap = self.team_raid_war_squads(t);
        let mut out = Vec::new();
        for o in self.team_ids() {
            if self.team_in_raid_war(t, o) && self.team_is_alive(o) && !self.team_is_a_vassal(o) {
                let n = self.team_bloc_raid_squads_abroad(t, o);
                if n > cap {
                    out.push((o, n));
                }
            }
        }
        out
    }

    /// Whether a warship of team `t` is on Patrol in a sea team `other` has a port on: it keeps their
    /// raid war going as a squad on `other`'s land does.
    pub fn team_raid_patrols(&self, t: TeamId, other: TeamId) -> bool {
        self.sea_ids().any(|s| self.sea_patrollers(s).iter().any(|&u| self.unit_get_team(u) == t) && !self.sea_ports(s, other).is_empty())
    }

    /// Whether team `t` presses its raid war with `other` now: a squad on its land or a ship on
    /// Patrol in a sea of its ports.
    pub fn team_raid_presses(&self, t: TeamId, other: TeamId) -> bool {
        self.team_raid_squads_abroad(t, other) > 0 || self.team_raid_patrols(t, other)
    }

    /// The quiet turns left before the raid war between `t` and `other` ends by itself (`None`:
    /// no raid war). The counter rises once a game turn neither side presses the war
    /// ([`Game::team_raid_presses`]) and returns to 0 otherwise.
    pub fn team_raid_quiet_turns_left(&self, t: TeamId, other: TeamId) -> Option<i32> {
        self.team_in_raid_war(t, other).then(|| (self.d.defines.raid_war_quiet_turns - self.teams[t].raid_quiet[other]).max(0))
    }

    /// The cap, at the end of player `p`'s turn (in `player_do_turn`): each raid war of its team
    /// with more of the team's squads than [`Game::team_raid_war_squads`] on the other side's land becomes a
    /// war declared by the team (`team_declare_war`), with a message to both.
    pub fn player_raid_war_cap(&mut self, p: PlayerId) {
        let t = self.players[p].team;
        for (o, n) in self.player_raid_wars_over_cap(p) {
            if !self.team_in_raid_war(t, o) {
                continue; // escalated meanwhile by the cascade of another
            }
            let cap = self.team_raid_war_squads(t);
            let (us, them) = (self.raid_war_team_name(t), self.raid_war_team_name(o));
            let turn = self.game_turn();
            let to = self.raid_war_audience(t, o);
            self.log.msg_to(turn, to, || format!("The {us} have {n} squads on the land of the {them} (a raid allows {cap}). The raid war is now a war."));
            let plan = self.teams[t].ai_war_plan[o];
            self.team_declare_war_as(t, o, false, plan, WarKind::War, RaidWarEnd::Cap);
        }
    }

    /// The quiet end, once a game turn (in `team_do_turn`, for the raid wars team `t` is the
    /// raider of, between teams that are no vassals: a vassal's raid war ends with its master's).
    /// With no squad of either side's teams (each team and its vassals) on the other's land and no
    /// ship of theirs on Patrol in a sea of the other's ports the counter rises, else it returns to 0; at `RAID_WAR_QUIET_TURNS` the two make peace and a
    /// truce holds for `RAID_WAR_TRUCE_TURNS`. A raid war with an eliminated team ends.
    pub fn team_raid_war_quiet_step(&mut self, t: TeamId) {
        for o in self.team_ids() {
            // (A raid war whose raider is gone ends at the raided side's step.)
            if self.teams[t].raid_war[o] == RaidSide::Raided && !self.team_is_alive(o) {
                if self.telemetry.on() {
                    self.tel_raid_war_end(t, o, RaidWarEnd::Eliminated);
                }
                self.team_set_raid_side(t, o, RaidSide::None);
                self.team_set_raid_war_casus_belli(t, o, crate::casus_belli::WarCtx::UNATTRIBUTED);
                continue;
            }
            if self.teams[t].raid_war[o] != RaidSide::Raider {
                continue;
            }
            if !self.team_is_alive(o) {
                if self.telemetry.on() {
                    self.tel_raid_war_end(t, o, RaidWarEnd::Eliminated);
                }
                self.team_set_raid_side(t, o, RaidSide::None);
                self.team_set_raid_war_casus_belli(t, o, crate::casus_belli::WarCtx::UNATTRIBUTED);
                continue;
            }
            if self.team_is_a_vassal(t) || self.team_is_a_vassal(o) {
                continue;
            }
            let (bloc_t, bloc_o) = (self.raid_war_bloc(t), self.raid_war_bloc(o));
            let mut busy = false;
            for &a in &bloc_t {
                for &b in &bloc_o {
                    if self.team_in_raid_war(a, b) && (self.team_raid_presses(a, b) || self.team_raid_presses(b, a)) {
                        busy = true;
                    }
                }
            }
            let quiet = if busy { 0 } else { self.teams[t].raid_quiet[o] + 1 };
            for &a in &bloc_t {
                for &b in &bloc_o {
                    if self.team_in_raid_war(a, b) {
                        self.teams[a].raid_quiet[b] = quiet;
                        self.teams[b].raid_quiet[a] = quiet;
                    }
                }
            }
            if quiet >= self.d.defines.raid_war_quiet_turns {
                let (us, them) = (self.raid_war_team_name(t), self.raid_war_team_name(o));
                let truce = self.d.defines.raid_war_truce_turns;
                let turn = self.game_turn();
                let to = self.audience_met_both(t, o);
                self.log.msg_to(turn, to, || format!("The raid war between the {us} and the {them} ends: no squad on the other's land and no patrol off its ports for {quiet} turns. Truce for {truce} turns."));
                self.team_make_peace_as(t, o, true, RaidWarEnd::Quiet);
                let until = self.game_turn() + truce;
                for &a in &bloc_t {
                    for &b in &bloc_o {
                        self.teams[a].truce_until[b] = self.teams[a].truce_until[b].max(until);
                        self.teams[b].truce_until[a] = self.teams[b].truce_until[a].max(until);
                    }
                }
            }
        }
    }

    /// The raid wars of team `t`, eliminated (its last player gone: an absorption into a puppet,
    /// a conquest), end: their state clears (telemetry `eliminated`); the war flags stay, as a dead
    /// team's do.
    pub(crate) fn team_end_raid_wars(&mut self, t: TeamId) {
        for o in self.team_ids() {
            if self.team_in_raid_war(t, o) {
                if self.telemetry.on() {
                    self.tel_raid_war_end(t, o, RaidWarEnd::Eliminated);
                }
                self.team_set_raid_side(t, o, RaidSide::None);
            }
        }
    }

    /// Team `t` and its alive vassals, in team order.
    fn raid_war_bloc(&self, t: TeamId) -> Vec<TeamId> {
        self.team_ids().filter(|&o| o == t || (self.team_is_alive(o) && self.teams[o].vassal[t])).collect()
    }

    /// The name of team `t` in the raid war's messages: its leader's civilization (plural, as
    /// `the Bannor`).
    pub fn raid_war_team_name(&self, t: TeamId) -> String {
        match self.team_get_leader_id(t) {
            Some(p) => self.player_get_civilization_short_description(p),
            None => format!("team {}", t.0),
        }
    }

    /// The players a raid war's message goes to: those of both teams.
    fn raid_war_audience(&self, t: TeamId, o: TeamId) -> crate::log::Audience {
        self.audience_where(|p| self.players[p].team == t || self.players[p].team == o)
    }
}
