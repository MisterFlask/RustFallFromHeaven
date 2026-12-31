//! Casus belli and a war's standing (the owner, 2026-11-29: "if a raided civ declares a
//! war of conquest on the raiders, both civs are considered 'defending' for the sake of war
//! weariness; it's wars of conquest fought unprovoked that trigger war weariness specifically";
//! "We are basically saying that conquest wars with no casus belli get you war weariness, with
//! casus belli get you less (the defenders version)").
//!
//! - A **casus belli** is a reason for war a team holds against another (`Team::casus_belli`).
//!   `Raided` is held by each team of the side a raid war was declared on against
//!   each team of the declaring side. It holds while the raid war lasts, and
//!   `CASUS_BELLI_RAID_TURNS` turns after it ends without becoming a war (default). A war of
//!   conquest starting between the two uses it up (both sides' are cleared). A raid war declared
//!   by a team that holds a casus belli against its target is a reprisal (default): the
//!   declaring side holds that casus belli while the raid war lasts (and the same turns after),
//!   and the target's side gains none and keeps what it holds.
//!   `LentUnits` (the owner, 2026-12-24) is held against a lender of units (docs/CRUSADE.md) by
//!   each team they fight, and by its master, until `CASUS_BELLI_LENT_TURNS` turns after the last
//!   fight ([`Game::team_lent_units_fought`]).
//! - A war of conquest's **standing** (`Team::war_standing`) is set when it starts, for every pair
//!   the declaration puts at war: the declarer's side takes `Unprovoked`, or `Justified(cause)`
//!   when the declarer held a casus belli against its target; the target's side takes
//!   `Defending`. Every declaration with a named declarer is that team's (default): a player's,
//!   the AI's, a deal's, a card's, an event's, a vote's. Wars nobody chose (the always-war option,
//!   the barbarians' war) have no standing (`WarStanding::None`). A team that joins another's war
//!   outside a declaration (a new vassal, a merged team) takes its principal's standing against
//!   the enemy, and the enemy takes against it its standing against the principal (default).
//! - **War weariness**: a team accrues `WAR_WEARINESS_JUSTIFIED_PERCENT` (default) of it in a war
//!   it is `Justified` or `Defending` in, all of it otherwise (`team_change_war_weariness`).
//! - **Defensive pacts** (the owner, 2026-11-29: "Defensive pacts only trigger if the attacker
//!   lacks casus belli"): the root target's pact partners join a declaration only when the root
//!   declarer holds no live casus belli against it; with one, the declarer also keeps its own
//!   pacts, which it loses without one. A war no longer ends the target's pacts; no declaration
//!   of the cascade brings in anyone's partners or cancels anyone's pacts; raid wars follow the
//!   same rule (all of these details: default).
//! - **Deniable raids** (council.rs): a raid war declared without a casus belli by a follower of the
//!   Council of Esus gives the target's side none, brings in no partner and cancels no pact.

use crate::game::Game;
use crate::ids::*;
use crate::raid_war::WarKind;

/// Why a team holds a casus belli against another.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CasusBelliCause {
    /// The other team declared a raid war on this team's side.
    Raided,
    /// Units the other team lent to a crusade or an ally's war fought this team.
    LentUnits,
}

impl CasusBelliCause {
    pub fn name(self) -> &'static str {
        match self {
            CasusBelliCause::Raided => "raided",
            CasusBelliCause::LentUnits => "lent units",
        }
    }
}

/// A reason for war a team holds against another (`Team::casus_belli`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CasusBelli {
    pub cause: CasusBelliCause,
    /// The last game turn it holds on; `None`: while its cause lasts.
    pub until: Option<i32>,
}

/// A team's standing in its war of conquest with another (`Team::war_standing`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum WarStanding {
    /// No war of conquest between the two, or one nobody declared.
    #[default]
    None,
    /// This team's side declared it without a casus belli.
    Unprovoked,
    /// This team's side declared it with a casus belli.
    Justified(CasusBelliCause),
    /// It was declared on this team's side.
    Defending,
}

impl WarStanding {
    pub fn name(self) -> &'static str {
        match self {
            WarStanding::None => "none",
            WarStanding::Unprovoked => "unprovoked",
            WarStanding::Justified(_) => "justified",
            WarStanding::Defending => "defending",
        }
    }
}

/// What a declaration gives the pairs it puts at war, from the side of the declaration's first
/// argument (`team_declare_war_with(t, other, ..)`: `ours` for `t`, `theirs` for `other`). The
/// cascade flips it where the target's side is the one that declares (a pact partner of the
/// target declaring on the declarer), so the root declaration's sides are kept.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct WarCtx {
    /// The standing the first argument's side takes in a war of conquest.
    pub ours: WarStanding,
    /// The standing the other side takes.
    pub theirs: WarStanding,
    /// The casus belli the first argument's side holds after a raid war starts.
    pub ours_cb: Option<CasusBelli>,
    /// The casus belli the other side holds.
    pub theirs_cb: Option<CasusBelli>,
    /// Whether a raid war leaves what the first argument's side holds as it is (`ours_cb` unused).
    pub keep_ours_cb: bool,
    /// Whether a raid war leaves what the other side holds as it is (`theirs_cb` unused): a
    /// reprisal, a raid war declared with a casus belli, gives its target's side none and takes
    /// nothing from it (default).
    pub keep_theirs_cb: bool,
    /// Whether this declaration brings in the target's defensive-pact partners: only the root
    /// declaration (its target's partners, no one else's), and only when the root declarer held no
    /// live casus belli against its target (the owner, 2026-11-29: "Defensive pacts only trigger
    /// if the attacker lacks casus belli"). For raid wars too, and for a war nobody chose
    /// (default).
    pub pacts: bool,
    /// Whether the first argument loses its own defensive pacts by this declaration: only the root
    /// declarer, and only without a casus belli (both kinds of war); a war nobody chose and a
    /// joined war cancel none (default). A war no longer ends the target's pacts.
    pub cancel_own: bool,
}

impl WarCtx {
    /// A war nobody chose: no standing, no casus belli.
    pub const UNATTRIBUTED: WarCtx =
        WarCtx { ours: WarStanding::None, theirs: WarStanding::None, ours_cb: None, theirs_cb: None, keep_ours_cb: false, keep_theirs_cb: false, pacts: true, cancel_own: false };

    /// The other side's view (the cascade's pact partners declaring on the declarer).
    pub fn flipped(self) -> WarCtx {
        WarCtx {
            ours: self.theirs,
            theirs: self.ours,
            ours_cb: self.theirs_cb,
            theirs_cb: self.ours_cb,
            keep_ours_cb: self.keep_theirs_cb,
            keep_theirs_cb: self.keep_ours_cb,
            pacts: self.pacts,
            cancel_own: self.cancel_own,
        }
    }

    /// The context of a declaration of the cascade: the root's sides, no pact partner brought in,
    /// no pact cancelled.
    pub fn nested(self) -> WarCtx {
        WarCtx { pacts: false, cancel_own: false, ..self }
    }
}

impl Game {
    /// The casus belli team `t` holds against `other` now (`None` once the game turn is past its
    /// `until`).
    pub fn team_casus_belli(&self, t: TeamId, other: TeamId) -> Option<CasusBelli> {
        if t == other {
            return None;
        }
        let cb = self.teams[t].casus_belli[other]?;
        match cb.until {
            Some(u) if self.game_turn() > u => None,
            _ => Some(cb),
        }
    }

    /// Team `t`'s standing in its war of conquest with `other`.
    pub fn team_war_standing(&self, t: TeamId, other: TeamId) -> WarStanding {
        if t == other {
            WarStanding::None
        } else {
            self.teams[t].war_standing[other]
        }
    }

    /// The standing team `t` would get by declaring a war of conquest on `other` now:
    /// `Justified(cause)` when it holds a live casus belli against it, else `Unprovoked`.
    pub fn team_declare_war_standing(&self, t: TeamId, other: TeamId) -> WarStanding {
        match self.team_casus_belli(t, other) {
            Some(cb) => WarStanding::Justified(cb.cause),
            None => WarStanding::Unprovoked,
        }
    }

    /// The percent of war weariness team `t` accrues against `other` now: 100 when `Unprovoked`
    /// or with no standing, `WAR_WEARINESS_JUSTIFIED_PERCENT` when `Justified` or `Defending`.
    pub fn team_war_weariness_percent(&self, t: TeamId, other: TeamId) -> i32 {
        match self.team_war_standing(t, other) {
            WarStanding::None | WarStanding::Unprovoked => 100,
            WarStanding::Justified(_) | WarStanding::Defending => self.d.defines.war_weariness_justified_percent,
        }
    }

    /// The context of a declaration by team `t` on `other` (the root of its cascade), taken before
    /// anything changes. A war with the barbarians is nobody's choice.
    pub(crate) fn war_ctx_declared(&self, t: TeamId, other: TeamId, kind: WarKind) -> WarCtx {
        if self.team_is_barbarian(t) || self.team_is_barbarian(other) {
            return WarCtx::UNATTRIBUTED;
        }
        let pacts = self.team_pacts_answer(t, other);
        let none = WarCtx { pacts, cancel_own: pacts, ..WarCtx::UNATTRIBUTED };
        match (kind, self.team_casus_belli(t, other)) {
            // A reprisal (default): a raid war declared with a casus belli. The declarer's side
            // holds it while the raid war lasts (its cause kept); the target's side gains none and
            // keeps what it holds.
            (WarKind::Raid, Some(cb)) => WarCtx { ours_cb: Some(CasusBelli { cause: cb.cause, until: None }), keep_theirs_cb: true, ..none },
            // A deniable raid (council.rs): the target's side gains none and keeps what it holds, no
            // pact partner of its answers, and the declarer keeps its own pacts.
            (WarKind::Raid, None) if self.team_raid_is_deniable(t, other) => WarCtx { keep_theirs_cb: true, pacts: false, ..WarCtx::UNATTRIBUTED },
            // Without one: the target's side holds `Raided`; the declarer's side holds none (one
            // it held is dropped, default).
            (WarKind::Raid, None) => WarCtx { theirs_cb: Some(CasusBelli { cause: CasusBelliCause::Raided, until: None }), ..none },
            _ => WarCtx { ours: self.team_declare_war_standing(t, other), theirs: WarStanding::Defending, ..none },
        }
    }

    /// The context of team `joiner`'s entry into the war of `principal` with `enemy` outside a
    /// declaration (a new vassal, a merged team): from the joiner's side, the principal's standing
    /// and casus belli against the enemy and the enemy's against the principal (default).
    pub(crate) fn war_ctx_joined(&self, principal: TeamId, enemy: TeamId) -> WarCtx {
        let (p, e) = (&self.teams[principal], &self.teams[enemy]);
        // (a joined war brings in no pact partner and cancels no pact, default)
        WarCtx {
            ours: p.war_standing[enemy],
            theirs: e.war_standing[principal],
            ours_cb: p.casus_belli[enemy],
            theirs_cb: e.casus_belli[principal],
            pacts: false,
            cancel_own: false,
            ..WarCtx::UNATTRIBUTED
        }
    }

    /// Whether a declaration by team `t` on `other` brings in `other`'s defensive-pact partners
    /// (and costs `t` its own pacts): only when `t` holds no live casus belli against `other` (the
    /// owner, 2026-11-29: "Defensive pacts only trigger if the attacker lacks casus belli"; for a
    /// raid war too, and the cost of `t`'s own pacts with it: default).
    pub fn team_pacts_answer(&self, t: TeamId, other: TeamId) -> bool {
        self.team_casus_belli(t, other).is_none()
    }

    /// [`Game::team_pacts_answer`] for a declaration of `kind`: a deniable raid (council.rs) brings
    /// in nobody.
    pub fn team_pacts_answer_kind(&self, t: TeamId, other: TeamId, kind: WarKind) -> bool {
        self.team_pacts_answer(t, other) && !(kind == WarKind::Raid && self.team_raid_is_deniable(t, other))
    }

    /// Team `target`'s defensive power (`team_get_defensive_power`) as team `declarer` would meet
    /// it by declaring war on it now: its pact partners left out when they would not answer
    /// ([`Game::team_pacts_answer`]).
    pub fn team_defensive_power_against(&self, target: TeamId, declarer: TeamId) -> i32 {
        if self.team_pacts_answer(declarer, target) {
            return self.team_get_defensive_power(target);
        }
        let mut count = 0;
        for o in self.civ_team_ids() {
            if self.team_is_alive(o) && !self.team_is_a_vassal(o) && (target == o || self.teams[target].vassal[o]) {
                count += self.team_get_power(o, true);
            }
        }
        count
    }

    /// The standing team `t` takes against `other` in a war of conquest declared in `ctx` (from
    /// `t`'s side; none with the barbarians).
    pub(crate) fn war_ctx_standing(&self, t: TeamId, other: TeamId, ctx: WarCtx) -> WarStanding {
        if self.team_is_barbarian(t) || self.team_is_barbarian(other) {
            WarStanding::None
        } else {
            ctx.ours
        }
    }

    /// Teams `t` and `other` enter a war of conquest (a declaration, an escalation, a joined war):
    /// the standings of `ctx` (none with the barbarians), and the casus belli between them used.
    pub(crate) fn team_set_war_of_conquest(&mut self, t: TeamId, other: TeamId, ctx: WarCtx) {
        let unattributed = self.team_is_barbarian(t) || self.team_is_barbarian(other);
        let (a, b) = if unattributed { (WarStanding::None, WarStanding::None) } else { (ctx.ours, ctx.theirs) };
        self.teams[t].war_standing[other] = a;
        self.teams[other].war_standing[t] = b;
        self.teams[t].casus_belli[other] = None;
        self.teams[other].casus_belli[t] = None;
        self.capitulation_war_began(t, other);
    }

    /// Teams `t` and `other` enter a raid war: the casus belli of `ctx` (none with the
    /// barbarians); no standing.
    pub(crate) fn team_set_raid_war_casus_belli(&mut self, t: TeamId, other: TeamId, ctx: WarCtx) {
        let unattributed = self.team_is_barbarian(t) || self.team_is_barbarian(other);
        let (a, b) = if unattributed { (None, None) } else { (ctx.ours_cb, ctx.theirs_cb) };
        if unattributed || !ctx.keep_ours_cb {
            self.teams[t].casus_belli[other] = a;
        }
        if unattributed || !ctx.keep_theirs_cb {
            self.teams[other].casus_belli[t] = b;
        }
        self.teams[t].war_standing[other] = WarStanding::None;
        self.teams[other].war_standing[t] = WarStanding::None;
    }

    /// Peace between `t` and `other` (`team_make_peace_as`): both standings back to `None`; after
    /// a raid war, each casus belli that held while it lasted holds `CASUS_BELLI_RAID_TURNS` more
    /// turns (default).
    pub(crate) fn team_casus_belli_on_peace(&mut self, t: TeamId, other: TeamId, was_raid: bool) {
        self.teams[t].war_standing[other] = WarStanding::None;
        self.teams[other].war_standing[t] = WarStanding::None;
        if was_raid {
            let until = self.game_turn() + self.d.defines.casus_belli_raid_turns;
            for (a, b) in [(t, other), (other, t)] {
                if let Some(cb) = &mut self.teams[a].casus_belli[b] {
                    if cb.until.is_none() {
                        cb.until = Some(until);
                    }
                }
            }
        }
    }

    /// Units `lender` lent fought team `fought`: it and its master hold `LentUnits` against the
    /// lender's team until `CASUS_BELLI_LENT_TURNS` turns from now. One that holds as long already
    /// (a raid war's) stays; a team in a war of conquest with the lender has no use for one.
    pub(crate) fn team_lent_units_fought(&mut self, fought: TeamId, lender: PlayerId) {
        let us = self.players[lender].team;
        let master = self.team_bloc_leader(fought);
        if master == self.team_bloc_leader(us) {
            return;
        }
        let until = self.game_turn() + self.d.defines.casus_belli_lent_turns;
        for t in [Some(fought), (master != fought).then_some(master)].into_iter().flatten() {
            if self.team_is_barbarian(t) || self.team_is_crusade_host(t) || (self.at_war(t, us) && !self.team_in_raid_war(t, us)) {
                continue;
            }
            let held = self.team_casus_belli(t, us);
            if held.is_some_and(|cb| cb.until.is_none_or(|u| u >= until)) {
                continue;
            }
            // (it learns who lent them)
            self.team_meet(t, us, false);
            self.teams[t].casus_belli[us] = Some(CasusBelli { cause: CasusBelliCause::LentUnits, until: Some(until) });
            if held.is_some() {
                continue;
            }
            let turn = self.game_turn();
            let (them, lenders) = (self.raid_war_team_name(t), self.raid_war_team_name(us));
            for p in self.civ_player_ids().collect::<Vec<_>>() {
                if self.players[p].team == t {
                    self.log.msg(turn, Some(p), || format!("Casus belli against {lenders}: lent units (until turn {until})"));
                } else if self.players[p].team == us {
                    self.log.msg(turn, Some(p), || format!("{them}: casus belli against you: lent units (until turn {until})"));
                }
            }
        }
    }

    /// Team `t` is gone: its standings and casus belli are cleared both ways.
    pub(crate) fn team_clear_casus_belli(&mut self, t: TeamId) {
        for o in self.team_ids() {
            self.teams[t].war_standing[o] = WarStanding::None;
            self.teams[o].war_standing[t] = WarStanding::None;
            self.teams[t].casus_belli[o] = None;
            self.teams[o].casus_belli[t] = None;
        }
    }
}
